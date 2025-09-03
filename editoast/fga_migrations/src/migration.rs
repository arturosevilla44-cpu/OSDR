use crate::client::Migration as TargetMigration;
use fga::client::Client;
use fga::client::ConnectionSettings;
use fga::client::InitializationError;
use fga::client::QueryError;
use fga::compile_model;
use fga::model::AsUser;
use fga::model::Relation;
use fga::model::Tuple;

const MIGRATIONS_MODEL: &'static str = include_str!("../migrations_model.fga");

// TODO PR remove the extra migrations before merging
#[cfg(not(test))]
const OPENFGA_MIGRATIONS: [(&'static str, &'static str); 3] = [
    (
        "initial_model",
        include_str!("../migrations/1_initial_model.fga"),
    ),
    (
        "intermediate_model",
        include_str!("../migrations/2_intermediate_model.fga"),
    ),
    (
        "latest_model",
        include_str!("../migrations/3_latest_model.fga"),
    ),
];

#[cfg(test)]
const OPENFGA_MIGRATIONS: [(&'static str, &'static str); 3] = [
    (
        "inital_migration",
        include_str!("../tests/migrations/1_initial_model.fga"),
    ),
    (
        "intermediate_model",
        include_str!("../tests/migrations/2_intermediate_model.fga"),
    ),
    (
        "latest_model",
        include_str!("../tests/migrations/3_latest_model.fga"),
    ),
];

#[derive(Debug, Clone)]
pub struct MigrationSettings {
    pub connection_settings: ConnectionSettings,
    pub migration_store: String,
    pub authorization_store: String,
    pub migrations_folder: String,
}

#[derive(fga::Type, fga::User, derive_more::FromStr, Debug, Clone, PartialEq, Eq, Hash)]
struct Migration(pub i64);

#[derive(fga::Type, fga::Object, derive_more::FromStr, Debug, Clone, PartialEq, Eq, Hash)]
struct Model(pub String);

impl AsUser for Migration {
    type User = Migration;

    fn fga_user(&self) -> String {
        format!("migration:{}", self.0.to_string())
    }
}

#[derive(Debug)]
struct ApplyRelation {}

impl Relation for ApplyRelation {
    const NAME: &'static str = "apply";
    type User = Migration;
    type Object = Model;
}

impl Model {
    pub const fn apply() -> impl fga::model::Relation<User = Migration, Object = Model> {
        ApplyRelation {}
    }
}

#[derive(Debug, thiserror::Error)]
pub enum MigrationError {
    #[error(
        "Invalid migration number `{migration_number:?}`: there are only {total_migrations:?} migrations"
    )]
    InvalidMigrationNumber {
        migration_number: usize,
        total_migrations: usize,
    },
    #[error(transparent)]
    InitializationError(#[from] InitializationError),
    #[error(transparent)]
    QueryError(#[from] QueryError),
}

pub async fn run_migrations(
    settings: MigrationSettings,
    target_migration: TargetMigration,
) -> anyhow::Result<Client, MigrationError> {
    // Retrieve the new DSL model definition
    let migration_number = match target_migration {
        TargetMigration::Latest => OPENFGA_MIGRATIONS.len() - 1,
        TargetMigration::Number(migration_number) => migration_number,
    };
    if OPENFGA_MIGRATIONS.len() <= migration_number {
        Err(MigrationError::InvalidMigrationNumber {
            migration_number,
            total_migrations: OPENFGA_MIGRATIONS.len(),
        })?;
    }
    let migration_model_dsl = OPENFGA_MIGRATIONS[migration_number].1;

    // Get clients to the authorization and migration stores, create the stores if needed
    let mut client_authorization_store = Client::try_store_or_create(
        &settings.authorization_store,
        settings.connection_settings.clone(),
        None,
    )
    .await?;
    let migrations_store_model = compile_model(MIGRATIONS_MODEL);
    let client_migrations_store = Client::try_store_or_create(
        &settings.migration_store,
        settings.connection_settings.clone(),
        Some(migrations_store_model),
    )
    .await?;

    // Make the hash of the new DSL model
    let new_model_hash = blake3::hash(migration_model_dsl.to_string().as_bytes()).to_string();
    let migration_model = Model(new_model_hash);

    // Remove existing migration tuples or exit if the target migration is already applied
    for migration_number in 0..OPENFGA_MIGRATIONS.len() {
        let migration = Migration(migration_number as i64);
        let query = Model::apply().query_objects(migration);
        let related_models = client_migrations_store.list_objects(query).await?;
        match related_models.as_slice() {
            [] => { /* No tuples to remove */ }
            [singleton] => {
                if singleton == &migration_model {
                    println!("Nothing to do: already up to date with the target migration");
                    return Ok(client_authorization_store);
                };
                let tuple_to_remove: Tuple<ApplyRelation, Migration> = Tuple {
                    user: Migration(migration_number as i64),
                    object: singleton,
                };
                client_migrations_store
                    .delete_tuples(&[tuple_to_remove])
                    .await
                    .unwrap();
            }
            [_, _, ..] => {
                panic!(
                    "inconsistent migrations store state: several tuples found for the migration `{}`",
                    migration_number
                )
            }
        }
    }
    println!("Applying migration");

    // Build the JSON payload of the HTTP request POST authorization model
    let new_model = compile_model(migration_model_dsl);

    // Add the new model to Editoast OpenFGA store
    client_authorization_store
        .update_authorization_model(&new_model)
        .await
        .unwrap();

    // Make the tuple of the new migration
    let migration = Migration(migration_number as i64);
    let migration_tuple = Model::apply().tuple(&migration, &migration_model);

    // Persist the new DSL model hash in a migration tuple
    client_migrations_store
        .write_tuples(&[migration_tuple])
        .await
        .unwrap();
    Ok(client_authorization_store)
}

#[cfg(any(test, feature = "test_utilities"))]
pub mod test_utilities {
    use crate::migration::MigrationSettings;

    pub fn migration_settings(
        authz_store: &str,
        migrations_store: &str,
        migrations_folder: Option<String>,
    ) -> MigrationSettings {
        let migrations_folder = migrations_folder.unwrap_or(
            std::env::var("MIGRATION_DIRECTORY").unwrap_or("./tests/migrations".to_string()),
        );
        MigrationSettings {
            connection_settings: fga::test_utilities::connection_settings(),
            migration_store: migrations_store.to_string(),
            authorization_store: authz_store.to_string(),
            migrations_folder,
        }
    }

    /// Setup two stores for authorization and migrations. Return a client to each store and a
    /// compatible [crate::migration::MigrationSettings].
    ///
    /// Note: the stores are created empty: they don't have any model yet when returned.
    #[macro_export]
    macro_rules! setup_stores {
        () => {{
            let client_migrations = fga::test_client!("migrations");
            let client_authz = fga::test_client!("authz");
            let migration_settings = $crate::migration::test_utilities::migration_settings(
                &client_authz.store.name,
                &client_migrations.store.name,
                None,
            );
            (migration_settings, client_authz, client_migrations)
        }};
        ($migrations_folder:literal) => {{
            let client_migrations = fga::test_client!("migrations");
            let client_authz = fga::test_client!("authz");
            let migration_settings = $crate::migration::test_utilities::migration_settings(
                &client_authz.store.name,
                &client_migrations.store.name,
                Some($migrations_folder.to_string()),
            );
            (migration_settings, client_authz, client_migrations)
        }};
    }
}

#[cfg(test)]
mod tests {
    use super::Migration;
    use super::run_migrations;
    use crate::client::Migration as TargetMigration;
    use crate::migration::Model;
    use crate::migration::OPENFGA_MIGRATIONS;
    use crate::setup_stores;
    use fga::Client;
    use fga::client::InitializationError;
    use fga::client::UserList;

    use fga::model::Relation;
    use fga::test_utilities::connection_settings;

    use super::MigrationError;
    use super::MigrationSettings;

    pub fn get_latest_model(store_id: &str) -> String {
        use std::process::Command;
        // requires https://github.com/openfga/cli
        let store_arg = format!("--store-id={store_id}");
        println!("store: {store_arg}");
        let output = Command::new("fga")
            .arg("model")
            .arg("get")
            .arg(store_arg)
            .output()
            .expect(
                "should work if `fga` CLI installed and in $PATH? https://github.com/openfga/cli",
            )
            .stdout;
        String::from_utf8(output).unwrap()
    }

    /// Run a migration and then verify that the migration and authorization store are up to date
    /// with the expected migration. The function panics if the expected and actual states don't
    /// match.
    async fn check_migration_run(
        migration_settings: MigrationSettings,
        client_authz: Client,
        client_migrations: Client,
        target_migration: TargetMigration,
        expected_migration: usize,
    ) {
        run_migrations(migration_settings.clone(), target_migration)
            .await
            .expect("Migration run failed");

        // Check that the authorization store is up to date with the latest model
        let expected_model = OPENFGA_MIGRATIONS[expected_migration].1;
        let latest_model = get_latest_model(&client_authz.store.id);
        assert_eq!(latest_model, expected_model);

        // Check that the migration store's migration tuple is up to date:
        let target_migration = Migration((expected_migration) as i64);
        let query = Model::apply().query_objects(target_migration);
        let tuple_models = client_migrations
            .list_objects(query)
            .await
            .expect("Call to list-objects endpoint failed");

        assert_eq!(tuple_models.len(), 1);

        let tuple_model = tuple_models.get(0).unwrap();

        let expected_model_hash = blake3::hash(expected_model.to_string().as_bytes()).to_string();
        assert_eq!(
            tuple_model.0,
            format!("{expected_model_hash}"),
            "The migration tuple model hash should match the hash made from the latest migration model DSL",
        );

        let query_users = Model::apply().query_users(tuple_model);
        let UserList {
            users: tuple_migrations,
            public_access,
        } = client_migrations
            .list_users(query_users)
            .await
            .expect("Call to list-users endpoint failed");
        assert_eq!(
            tuple_migrations.len(),
            1,
            "there should only be one user related to the latest model object"
        );
        assert_eq!(
            public_access, None,
            "There should be no granted public access on migration tuples"
        );
        let tuple_migration = tuple_migrations.get(0).unwrap();
        assert_eq!(
            tuple_migration,
            &Migration((expected_migration) as i64),
            "The migration tuple should point to the expected migration number"
        );
    }

    #[tokio::test]
    async fn migrate_latest() {
        let (migration_settings, client_authz, client_migrations) = setup_stores!();
        check_migration_run(
            migration_settings,
            client_authz,
            client_migrations,
            TargetMigration::Latest,
            OPENFGA_MIGRATIONS.len() - 1,
        )
        .await;
    }

    #[tokio::test]
    async fn migrate_pinned() {
        let (migration_settings, client_authz, client_migrations) = setup_stores!();
        check_migration_run(
            migration_settings,
            client_authz,
            client_migrations,
            TargetMigration::Number(1),
            1,
        )
        .await;
    }

    #[tokio::test]
    #[ignore]
    async fn migrate_on_current_model() {
        // Calling a migration when the model is up to date does nothing
        todo!(
            "Check that the migration run exits immediately without applying again the same migration"
        );
    }

    #[tokio::test]
    async fn successive_migration_calls() {
        // Repeatedly running migrations should succeed.
        // Note: this test checks the correct deletion of the migration tuples, which is not
        // covered by the other tests since they only run a single migration from a blank state
        // in which there aren't any already existing migration tuples in the migrations store.
        let (migration_settings, client_authz, client_migrations) = setup_stores!();
        check_migration_run(
            migration_settings.clone(),
            client_authz.clone(),
            client_migrations.clone(),
            TargetMigration::Number(1),
            1,
        )
        .await;
        check_migration_run(
            migration_settings.clone(),
            client_authz.clone(),
            client_migrations.clone(),
            TargetMigration::Latest,
            OPENFGA_MIGRATIONS.len() - 1,
        )
        .await;
        check_migration_run(
            migration_settings.clone(),
            client_authz.clone(),
            client_migrations.clone(),
            TargetMigration::Latest,
            OPENFGA_MIGRATIONS.len() - 1,
        )
        .await;
        check_migration_run(
            migration_settings.clone(),
            client_authz.clone(),
            client_migrations.clone(),
            TargetMigration::Number(0),
            0,
        )
        .await;
    }

    #[tokio::test]
    async fn invalid_migration() {
        // Trying to apply a migration that does not exist fails
        let new_authorization_store = uuid::Uuid::new_v4().to_string();
        let new_migration_store = uuid::Uuid::new_v4().to_string();
        let connection_settings = connection_settings();
        let migration_settings = MigrationSettings {
            connection_settings: connection_settings.clone(),
            migration_store: new_migration_store.clone(),
            authorization_store: new_authorization_store.clone(),
            migrations_folder: std::env::var("MIGRATION_DIRECTORY")
                .unwrap_or("./tests/migrations".to_string()),
        };
        let invalid_migration_target = usize::MAX;

        // The migration run fails with the correct error
        if let Err(MigrationError::InvalidMigrationNumber {
            migration_number,
            total_migrations,
        }) = run_migrations(
            migration_settings,
            TargetMigration::Number(invalid_migration_target),
        )
        .await
        {
            assert_eq!(migration_number, invalid_migration_target);
            assert_eq!(total_migrations, OPENFGA_MIGRATIONS.len());
        } else {
            panic!("Expected an invalid migration number error");
        }

        // The migration and authorization stores were not created
        match (
            Client::try_with_store(new_migration_store, connection_settings.clone()).await,
            Client::try_with_store(new_authorization_store, connection_settings.clone()).await,
        ) {
            (Err(InitializationError::NotFound(_)), Err(InitializationError::NotFound(_))) => (),
            _ => panic!("The migration and authorization stores should not have been created"),
        }
    }

    #[tokio::test]
    async fn create_stores() {
        // Running a migration should create the migration and authz stores if they don't exist
        let authz_store = uuid::Uuid::new_v4().to_string();
        let migration_store = uuid::Uuid::new_v4().to_string();
        let migration_settings = MigrationSettings {
            connection_settings: connection_settings(),
            migration_store: migration_store.clone(),
            authorization_store: authz_store.clone(),
            migrations_folder: std::env::var("MIGRATION_DIRECTORY")
                .unwrap_or("./tests/migrations".to_string()),
        };
        let client = Client::default();
        assert!(client.find_store(&authz_store).await.unwrap().is_none());
        assert!(client.find_store(&migration_store).await.unwrap().is_none());
        run_migrations(migration_settings.clone(), TargetMigration::Latest)
            .await
            .expect("Migration run failed");
        assert!(client.find_store(&authz_store).await.unwrap().is_some());
        assert!(client.find_store(&migration_store).await.unwrap().is_some());
    }
}
