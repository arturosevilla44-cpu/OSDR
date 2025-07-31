mod tracing_instrumentation;

use std::hash::DefaultHasher;
use std::hash::Hash;
use std::hash::Hasher;
use std::ops::Deref;
use std::ops::DerefMut;
use std::sync::Arc;

use diesel::ConnectionError;
use diesel::ConnectionResult;
use diesel::sql_query;
use diesel_async::AsyncConnection;
use diesel_async::AsyncPgConnection;
use diesel_async::RunQueryDsl;
use diesel_async::pooled_connection::AsyncDieselConnectionManager;
use diesel_async::pooled_connection::ManagerConfig;
use diesel_async::pooled_connection::deadpool::Object;
use diesel_async::pooled_connection::deadpool::Pool;
use diesel_async::scoped_futures::ScopedBoxFuture;
use futures::Future;
use futures::future::BoxFuture;
use futures_util::FutureExt as _;
use openssl::ssl::SslConnector;
use openssl::ssl::SslMethod;
use openssl::ssl::SslVerifyMode;
use tracing::trace;
use url::Url;

use tokio::sync::Mutex;
use tokio::sync::OwnedRwLockWriteGuard;
use tokio::sync::RwLock;

use crate::DatabaseError;
use crate::DatabaseOperationError;

pub type DbConnectionConfig = AsyncDieselConnectionManager<AsyncPgConnection>;

static TEMPLATE_CREATION_MUTEX: Mutex<()> = Mutex::const_new(());

fn get_migrations() -> (diesel_async_migrations::EmbeddedMigrations, String) {
    let migrations = diesel_async_migrations::embed_migrations!();
    let mut hash_data = vec![];

    for diesel_async_migrations::EmbeddedMigration { name, up, down } in migrations.migrations {
        hash_data.push((name, up, down))
    }

    let mut hasher = DefaultHasher::new();
    hash_data.hash(&mut hasher);
    let hash = format!("{}", hasher.finish());

    (migrations, hash)
}

#[derive(Clone)]
pub struct DbConnection {
    inner: Arc<RwLock<Object<AsyncPgConnection>>>,
}

pub struct WriteHandle {
    guard: OwnedRwLockWriteGuard<Object<AsyncPgConnection>>,
}

impl DbConnection {
    pub fn new(inner: Arc<RwLock<Object<AsyncPgConnection>>>) -> Self {
        Self { inner }
    }

    pub async fn write(&self) -> WriteHandle {
        WriteHandle {
            guard: self.inner.clone().write_owned().await,
        }
    }

    // Implementation of this function is taking a strong inspiration from
    // https://docs.rs/diesel/2.1.6/src/diesel/connection/transaction_manager.rs.html#50-71
    // Sadly, this function is private so we can't use it.
    //
    // :WARNING: If you ever need to modify this function, please take a look at the
    // original `diesel` function, they probably do it right more than us.
    pub async fn transaction<'a, R, E, F>(&self, callback: F) -> std::result::Result<R, E>
    where
        F: FnOnce(Self) -> ScopedBoxFuture<'a, 'a, std::result::Result<R, E>> + Send + 'a,
        E: From<DatabaseError> + Send + 'a,
        R: Send + 'a,
    {
        use diesel_async::TransactionManager as _;

        type TxManager = <AsyncPgConnection as AsyncConnection>::TransactionManager;

        {
            let mut handle = self.write().await;
            TxManager::begin_transaction(handle.deref_mut())
                .await
                .map_err(DatabaseError)?;
        }

        match callback(self.clone()).await {
            Ok(result) => {
                let mut handle = self.write().await;
                TxManager::commit_transaction(handle.deref_mut())
                    .await
                    .map_err(DatabaseError)?;
                Ok(result)
            }
            Err(callback_error) => {
                let mut handle = self.write().await;
                match TxManager::rollback_transaction(handle.deref_mut()).await {
                    Ok(()) | Err(diesel::result::Error::BrokenTransactionManager) => {
                        Err(callback_error)
                    }
                    Err(rollback_error) => Err(E::from(DatabaseError(rollback_error))),
                }
            }
        }
    }

    pub async fn rollback_transaction(&self) -> Result<(), DatabaseError> {
        use diesel_async::TransactionManager as _;

        let mut handle = self.write().await;
        <AsyncPgConnection as AsyncConnection>::TransactionManager::rollback_transaction(
            handle.deref_mut(),
        )
        .await
        .map_err(DatabaseError)
    }
}

impl Deref for WriteHandle {
    type Target = AsyncPgConnection;

    fn deref(&self) -> &Self::Target {
        self.guard.deref()
    }
}

impl DerefMut for WriteHandle {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.guard.deref_mut()
    }
}

/// Wrapper for connection pooling with support for test connections on `cfg(test)`
///
/// # Testing pool
///
/// In test mode, the [Pool::get](Pool::<AsyncPgConnection>::get) function will always return the same connection that has
/// been setup to drop all modification once the test ends.
/// Since this connection will not commit any changes to the database, we ensure the isolation of each test.
///
/// A new pool is expected to be initialized for each test, see `DbConnectionPoolV2::for_tests`.
#[derive(Clone)]
pub struct DbConnectionPoolV2 {
    pool: Arc<Pool<AsyncPgConnection>>,
    // keep below TODO: check
    #[cfg(any(test, feature = "testing"))]
    osrd_pool: Arc<Pool<AsyncPgConnection>>,
    #[cfg(any(test, feature = "testing"))]
    test_db_name: String,
}

#[cfg(any(test, feature = "testing"))]
impl Default for DbConnectionPoolV2 {
    fn default() -> Self {
        Self::for_tests()
    }
}

#[derive(Debug, thiserror::Error)]
#[error("an error occurred while building the database pool: '{0}'")]
pub struct DatabasePoolBuildError(#[from] diesel_async::pooled_connection::deadpool::BuildError);

#[derive(Debug, thiserror::Error)]
#[error("an error occurred while getting a connection from the database pool: '{0}'")]
pub struct DatabasePoolError(#[from] diesel_async::pooled_connection::deadpool::PoolError);

impl DbConnectionPoolV2 {
    async fn db_exists(url: &str) -> bool {
        match AsyncPgConnection::establish(url).await {
            Ok(_) => true,
            Err(ConnectionError::CouldntSetupConfiguration(
                diesel::result::Error::DatabaseError(_, err),
            )) if err.message().ends_with("does not exist") => false,
            Err(_) => panic!("Couldn't connect to database"),
        }
    }

    async fn template_creation(osrd_conn: DbConnection) -> Result<String, DatabaseOperationError> {
        // Prevents other tests from interfering during template creation and avoids conflicts
        let _lock = TEMPLATE_CREATION_MUTEX.lock().await;
        let (migrations, hash) = get_migrations();
        let template_name = format!("osrd_template_{hash}");

        let template_url: Url = format!("postgresql://postgres:password@localhost/{template_name}")
            .parse()
            .unwrap();

        if !Self::db_exists(template_url.as_str()).await {
            match diesel::sql_query(format!("CREATE DATABASE {template_name} WITH OWNER osrd"))
                .execute(&mut osrd_conn.write().await)
                .await
            {
                Ok(_) => {
                    let template_pool = create_connection_pool(template_url, 1)?;
                    let mut conn = template_pool.get().await?;

                    let sql_content = include_str!("../sql/init_test_db.sql");
                    for query in sql_content.split(';') {
                        let query = query.trim();
                        if !query.is_empty() {
                            diesel::sql_query(query).execute(&mut conn).await?;
                        }
                    }
                }
                Err(e) if e.to_string().contains("already exists") => (),
                Err(e) => return Err(e.into()),
            }
        };

        let template_url: Url = format!("postgresql://osrd:password@localhost/{template_name}")
            .parse()
            .unwrap();
        let template_pool = create_connection_pool(template_url, 1)?;
        let mut conn = template_pool.get().await?;

        migrations.run_pending_migrations(&mut conn).await?;
        Ok(template_name)
    }

    pub async fn create_test_database(
        osrd_conn: DbConnection,
        db_name: String,
    ) -> Result<(String, String), DatabaseOperationError> {
        let template_name = Self::template_creation(osrd_conn.clone()).await?;

        diesel::sql_query(format!(
            "CREATE DATABASE {db_name} WITH TEMPLATE {template_name} OWNER osrd"
        ))
        .execute(&mut osrd_conn.write().await)
        .await
        .unwrap();
        let test_database_url = format!("postgresql://osrd:password@localhost/{db_name}");

        Ok((db_name, test_database_url))
    }

    /// Get inner pool for retro compatibility
    pub fn pool_v1(&self) -> Arc<Pool<AsyncPgConnection>> {
        self.pool.clone()
    }

    /// Creates a connection pool with the given settings
    ///
    /// In a testing environment, you should use `DbConnectionPoolV2::for_tests` instead.
    pub async fn try_initialize(url: Url, max_size: usize) -> Result<Self, DatabasePoolBuildError> {
        let pool = create_connection_pool(url, max_size)?.into();
        #[cfg(any(test, feature = "testing"))]
        let pool = Self {
            pool,
            osrd_pool: create_connection_pool(
                "postgresql://postgres:password@localhost/osrd"
                    .parse()
                    .unwrap(),
                1,
            )?
            .into(),
            test_db_name: "default".to_string(),
        };
        #[cfg(not(any(test, feature = "testing")))]
        let pool = Self { pool };
        Ok(pool)
    }

    /// Get a connection from the pool
    ///
    /// This function behaves differently in test mode.
    ///
    /// # Production mode
    ///
    /// In production mode, this function will just return a connection from the pool, which may
    /// hold several opened. This function is intended to be a drop-in replacement for the
    /// `deadpool`'s `get` function.
    /// ```
    pub async fn get(&self) -> Result<DbConnection, DatabasePoolError> {
        use diesel_async::AsyncConnection as _;

        let mut connection = self.pool.get().await?;
        connection.set_instrumentation(tracing_instrumentation::TracingInstrumentation::default());
        Ok(DbConnection::new(Arc::new(RwLock::new(connection))))
    }

    /// Gets a test connection from the pool synchronously, failing if the connection is not available
    ///
    /// In unit tests, this is the preferred way to get a connection
    ///
    /// See [DbConnectionPoolV2::get] for more information on how connections should be used
    /// in tests.
    #[cfg(any(test, feature = "testing"))]
    pub fn get_ok(&self) -> DbConnection {
        futures::executor::block_on(self.get()).expect("Failed to get test connection")
    }

    /// Returns an infinite iterator of futures resolving to connections acquired from the pool
    ///
    /// Meant to be used in conjunction with `zip` in order to instantiate a bunch of tasks to spawn.
    ///
    /// # Example
    ///
    /// ```
    /// # trait DoSomething: Sized {
    /// #   async fn do_something(self, conn: &mut database::DbConnection) -> Result<(), database::db_connection_pool::DatabasePoolError> {
    /// #     // Do something with the connection
    /// #     Ok(())
    /// #   }
    /// # }
    /// # impl DoSomething for u8 {}
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync + 'static>> {
    /// #   let items = vec![0_u8; 2];
    /// #   #[cfg(not(any(test, feature = "testing")))]
    /// #   let pool = {
    /// #       let url = "postgresql://postgres:password@localhost/osrd".parse().unwrap();
    /// #       futures::executor::block_on(database::DbConnectionPoolV2::try_initialize(url, 1)).unwrap()
    /// #   };
    /// #   #[cfg(any(test, feature = "testing"))]
    /// #   let pool = database::DbConnectionPoolV2::for_tests();
    /// #   let operations =
    /// #       items.into_iter()
    /// #           .zip(pool.iter_conn())
    /// #           .map(|(item, conn)| async move {
    /// #               let mut conn = conn.await?; // note the await here
    /// #               item.do_something(&mut conn).await
    /// #           });
    /// #   let results = futures::future::try_join_all(operations).await?;
    /// #   // you may acquire a new connection afterwards
    /// #   Ok(())
    /// # }
    /// ```
    pub fn iter_conn(
        &self,
    ) -> impl Iterator<Item = impl Future<Output = Result<DbConnection, DatabasePoolError>> + '_>
    {
        std::iter::repeat_with(|| self.get())
    }

    #[cfg(any(test, feature = "testing"))]
    async fn new_test(test_name: String) -> Self {
        let osrd_pool: Arc<Pool<AsyncPgConnection>> = create_connection_pool(
            "postgresql://postgres:password@localhost/osrd"
                .parse()
                .unwrap(),
            1,
        )
        .unwrap()
        .into();
        let osrd_conn = osrd_pool.get().await.unwrap();
        let osrd_conn = DbConnection::new(Arc::new(RwLock::new(osrd_conn)));
        let (test_db_name, test_db_url) = Self::create_test_database(osrd_conn, test_name)
            .await
            .unwrap();
        let url = Url::parse(&test_db_url).expect("Failed to parse postgresql url");
        tracing::info!(%url, "Using test database URL");
        let pool = create_connection_pool(url, 2).unwrap().into();
        Self {
            pool,
            osrd_pool,
            test_db_name,
        }
    }

    /// Create a connection pool for testing purposes.
    #[cfg(any(test, feature = "testing"))]
    pub fn for_tests() -> Self {
        let uuid_str = uuid::Uuid::new_v4().to_string().replace('-', "_");
        let test_name = format!("test_{uuid_str}");
        futures::executor::block_on(Self::new_test(test_name))
    }
}

#[cfg(any(test, feature = "testing"))]
impl Drop for DbConnectionPoolV2 {
    fn drop(&mut self) {
        use tokio::sync::oneshot::error::TryRecvError;

        let name = self.test_db_name.clone();
        let osrd_pool = self.osrd_pool.clone();
        let (tx, mut rx) = tokio::sync::oneshot::channel::<Result<(), ()>>();
        tokio::spawn(async move {
            let mut conn = osrd_pool.get().await.expect("Failed to get connection");
            // close all opened connections to ensure we can drop the database
            diesel::sql_query(format!(
                "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = '{name}'"
            ))
            .execute(&mut conn)
            .await
            .expect("Failed to terminate connections");
            diesel::sql_query(format!("DROP DATABASE IF EXISTS {name}"))
                .execute(&mut conn)
                .await
                .expect("Failed to drop database");
            tx.send(Ok(())).unwrap();
        });
        // can't block the executor thread, must wait for tokio to run the task to completeness
        while let Err(TryRecvError::Empty) = rx.try_recv() {}
    }
}

#[derive(Debug, thiserror::Error)]
#[error("could not ping the database: '{0}'")]
pub struct PingError(#[from] diesel::result::Error);

pub async fn ping_database(conn: &mut DbConnection) -> Result<(), PingError> {
    sql_query("SELECT 1")
        .execute(conn.write().await.deref_mut())
        .await?;
    trace!("Database ping successful");
    Ok(())
}

pub(crate) fn create_connection_pool(
    url: Url,
    max_size: usize,
) -> Result<Pool<AsyncPgConnection>, DatabasePoolBuildError> {
    let mut manager_config = ManagerConfig::default();
    manager_config.custom_setup = Box::new(establish_connection);
    let manager = DbConnectionConfig::new_with_config(url, manager_config);
    Ok(Pool::builder(manager).max_size(max_size).build()?)
}

fn establish_connection(config: &str) -> BoxFuture<'_, ConnectionResult<AsyncPgConnection>> {
    let fut = async {
        let mut connector_builder = SslConnector::builder(SslMethod::tls()).unwrap();
        connector_builder.set_verify(SslVerifyMode::NONE);
        let tls = postgres_openssl::MakeTlsConnector::new(connector_builder.build());
        let (client, conn) = tokio_postgres::connect(config, tls)
            .await
            .map_err(|e| ConnectionError::BadConnection(e.to_string()))?;
        // The connection object performs the actual communication with the database,
        // so spawn it off to run on its own.
        tokio::spawn(async move {
            if let Err(e) = conn.await {
                tracing::error!("connection error: {}", e);
            }
        });
        AsyncPgConnection::try_from(client).await
    };
    fut.boxed()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn test_name() {
        let uuid_str = uuid::Uuid::new_v4().to_string().replace('-', "_");
        let test_name = format!("test_{uuid_str}");
        let db = DbConnectionPoolV2::new_test(test_name).await;
        dbg!(&db.pool.status());
    }
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn test_name_bis() {
        let uuid_str = uuid::Uuid::new_v4().to_string().replace('-', "_");
        let test_name = format!("test_{uuid_str}");
        let db = DbConnectionPoolV2::new_test(test_name).await;
        dbg!(&db.pool.status());
    }
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn test_name_ter() {
        let uuid_str = uuid::Uuid::new_v4().to_string().replace('-', "_");
        let test_name = format!("test_{uuid_str}");
        let db = DbConnectionPoolV2::new_test(test_name).await;
        dbg!(&db.pool.status());
    }
}
