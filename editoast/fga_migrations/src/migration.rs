use std::sync::LazyLock;

use crate::client::CliParser;
use crate::client::Migration as TargetMigration;
use fga::client::Client;
use fga::client::ConnectionSettings;
use fga::client::InitializationError;
use fga::client::QueryError;
use fga::client::RequestFailure;
use fga::client::TooManyTuples;
use fga::compile_model;
use fga::model::Relation;
use indexmap::IndexMap;
use indexmap::indexmap;
use itertools::Either;
use sha1::Digest;
use sha1::Sha1;
use tracing::instrument;
use tracing::{debug, error, info, warn};
use url::Url;

const MIGRATIONS_MODEL: &'static str = include_str!("../migrations_model.fga");

#[cfg(not(test))]
const OPENFGA_MIGRATIONS: LazyLock<IndexMap<&'static str, &'static str>> = LazyLock::new(|| {
    // The migrations declaration order matches the order in which they will be applied
    indexmap! {
        "initial_model" => include_str!("../migrations/1_initial_model.fga"),
        "intermediate_model" => include_str!("../migrations/2_intermediate_model.fga"),
        "final_model" => include_str!("../migrations/3_latest_model.fga"),
    }
});

#[cfg(test)]
const OPENFGA_MIGRATIONS: LazyLock<IndexMap<&'static str, &'static str>> = LazyLock::new(|| {
    // The migrations declaration order matches the order in which they will be applied
    indexmap! {
        "initial_model" => include_str!("../tests/migrations/1_initial_model.fga"),
        "intermediate_model" => include_str!("../tests/migrations/2_intermediate_model.fga"),
        "final_model" => include_str!("../tests/migrations/3_latest_model.fga"),
    }
});

#[derive(Debug, Clone)]
pub struct Settings {
    pub migration_settings: MigrationSettings,
    pub telemetry: TelemetrySettings,
}

#[derive(Debug, Clone)]
pub struct MigrationSettings {
    pub connection_settings: ConnectionSettings,
    pub migration_store: String,
    pub authorization_store: String,
}

#[derive(Debug, Clone)]
pub struct TelemetrySettings {
    pub endpoint: Url,
}

impl From<&CliParser> for Settings {
    fn from(client: &CliParser) -> Self {
        let connection_settings = ConnectionSettings::new(
            client.openfga_url.host().unwrap().to_string(),
            client.openfga_url.port().unwrap(),
            fga::client::Limits {
                max_checks_per_batch_check: client.tuple_reads,
                max_tuples_per_write: client.tuple_writes,
            },
        );
        Settings {
            migration_settings: MigrationSettings {
                connection_settings,
                migration_store: client.migrations_store.clone(),
                authorization_store: client.authorization_store.clone(),
            },
            telemetry: TelemetrySettings {
                endpoint: url::Url::parse(&format!(
                    "{}:{}",
                    client.telemetry_backend_url, client.telemetry_backend_port
                ))
                .expect("Invalid url"),
            },
        }
    }
}

#[derive(fga::Type, fga::User, derive_more::FromStr, Debug, Clone, PartialEq, Eq, Hash)]
struct Migration(pub usize);

#[derive(fga::Type, fga::Object, derive_more::FromStr, Debug, Clone, PartialEq, Eq, Hash)]
struct Model(pub String);

fga::relations! {
    Model {
        apply: Migration
    }
}

#[derive(Debug, thiserror::Error)]
pub enum MigrationError {
    #[error("Invalid migration name `{0}`")]
    InvalidMigrationName(String),
    #[error(transparent)]
    InitializationError(#[from] InitializationError),
    #[error(transparent)]
    QueryError(#[from] QueryError),
    #[error(transparent)]
    DeleteTuplesError(#[from] Either<RequestFailure, TooManyTuples>),
    #[error(transparent)]
    RequestFailure(#[from] RequestFailure),
}

#[instrument(name = "migration-run")]
pub async fn run_migrations(
    settings: Settings,
    target_migration: TargetMigration,
) -> anyhow::Result<Client, MigrationError> {
    // Retrieve the new DSL model definition
    let migration_number = match target_migration {
        TargetMigration::Latest => OPENFGA_MIGRATIONS.len() - 1,
        TargetMigration::Name(migration_name) => OPENFGA_MIGRATIONS
            .get_index_of(&migration_name.as_str())
            .ok_or(MigrationError::InvalidMigrationName(
                migration_name.to_string(),
            ))?,
    };
    let migration_model_dsl = OPENFGA_MIGRATIONS[migration_number];
    info!("Retrieved migration DSL model: {}", migration_model_dsl);

    // Get clients to the authorization and migration stores, create the stores if needed
    let mut client_authorization_store = Client::try_store_or_create(
        &settings.migration_settings.authorization_store,
        settings.migration_settings.connection_settings.clone(),
        None,
    )
    .await?;
    let migrations_store_model = compile_model(MIGRATIONS_MODEL);
    let client_migrations_store = Client::try_store_or_create(
        &settings.migration_settings.migration_store,
        settings.migration_settings.connection_settings.clone(),
        Some(migrations_store_model),
    )
    .await?;
    info!(
        store.migrations.id = client_migrations_store.store.id,
        store.authz.id = client_authorization_store.store.id,
        "Retrieved or created migration and authorization stores"
    );

    // Make the hash of the new DSL model
    let mut hasher = Sha1::new();
    hasher.update(migration_model_dsl);
    let new_model_hash = hasher.finalize();
    info!(migration.model.hash = format!("{new_model_hash:x}"));
    let new_model_hash = format!("{new_model_hash:x}");

    let migration_model = Model(new_model_hash);

    // Remove existing migration tuples or exit if the target migration is already applied
    for migration_number in 0..OPENFGA_MIGRATIONS.len() {
        let migration = Migration(migration_number);
        let query = Model::apply().query_objects(&migration);
        let related_models = client_migrations_store.list_objects(query).await?;
        match related_models.as_slice() {
            [] => { /* No tuples to remove */ }
            [singleton] => {
                info!(
                    migration.number = migration_number,
                    model = singleton.0,
                    "Found existing model for migration"
                );
                if singleton == &migration_model {
                    info!(
                        "Nothing to do: existing migration tuple matches the migration target model"
                    );
                    return Ok(client_authorization_store);
                };
                let migration_number = migration_number;
                let old_migration = Migration(migration_number);
                let tuple_to_remove = Model::apply().tuple(&old_migration, singleton);
                client_migrations_store
                    .delete_tuples(&[tuple_to_remove])
                    .await?;
                info!("Deleted existing migration tuple");
            }
            [_, _, ..] => {
                error!(
                    "inconsistent migrations store state: several tuples found for the migration `{}`",
                    migration_number
                );
                panic!()
            }
        }
    }
    info!("Applying target migration");

    // Build the JSON payload of the HTTP request POST authorization model
    let new_model = compile_model(migration_model_dsl);
    info!(openfga.post_stores_authorization_model.payload = new_model.to_string());

    // Add the new model to Editoast OpenFGA store
    client_authorization_store
        .update_authorization_model(&new_model)
        .await?;
    info!(
        model.id = client_authorization_store.authorization_model_id,
        "New model written to authorization store"
    );

    // Make the tuple of the new migration
    let migration = Migration(migration_number);
    let migration_tuple = Model::apply().tuple(&migration, &migration_model);

    // Persist the new DSL model hash in a migration tuple
    client_migrations_store
        .write_tuples(&[migration_tuple])
        .await?;
    info!("Migration tuple added to authorization store");
    Ok(client_authorization_store)
}

#[cfg(any(test, feature = "test_utilities"))]
pub mod test_utilities {
    use crate::migration::Settings;

    use super::TelemetrySettings;

    pub fn telemetry_settings() -> TelemetrySettings {
        let url =
            std::env::var("TELEMETRY_BACKEND_URL").unwrap_or_else(|_| "localhost".to_string());
        let port: u16 = std::env::var("TELEMETRY_BACKEND_PORT")
            .unwrap_or_else(|_| "4317".to_string())
            .parse()
            .expect("Invalid telemetry port");
        TelemetrySettings {
            endpoint: url::Url::parse(&format!("{}:{}", url, port))
                .expect("Invalid telemetry settings"),
        }
    }

    pub fn settings(authz_store: &str, migrations_store: &str) -> Settings {
        Settings {
            migration_settings: super::MigrationSettings {
                connection_settings: fga::test_utilities::connection_settings(),
                migration_store: migrations_store.to_string(),
                authorization_store: authz_store.to_string(),
            },
            telemetry: telemetry_settings(),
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
            let migration_settings = $crate::migration::test_utilities::settings(
                &client_authz.store.name,
                &client_migrations.store.name,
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
    use crate::migration::MigrationSettings;
    use crate::migration::Model;
    use crate::migration::OPENFGA_MIGRATIONS;
    use crate::migration::test_utilities::telemetry_settings;
    use crate::setup_stores;
    use fga::Client;
    use fga::client::InitializationError;
    use fga::client::UserList;
    use sha1::Digest;
    use sha1::Sha1;

    use fga::model::Relation;
    use fga::test_utilities::connection_settings;

    use super::MigrationError;
    use super::Settings;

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
        migration_settings: Settings,
        client_authz: Client,
        client_migrations: Client,
        target_migration: TargetMigration,
        expected_migration: usize,
    ) {
        run_migrations(migration_settings.clone(), target_migration)
            .await
            .expect("Migration run failed");

        // Check that the authorization store is up to date with the latest model
        let expected_model = OPENFGA_MIGRATIONS[expected_migration];
        let latest_model = get_latest_model(&client_authz.store.id);
        assert_eq!(latest_model, expected_model);

        // Check that the migration store's migration tuple is up to date:
        let target_migration = Migration(expected_migration);
        let query = Model::apply().query_objects(&target_migration);
        let tuple_models = client_migrations
            .list_objects(query)
            .await
            .expect("Call to list-objects endpoint failed");

        assert_eq!(tuple_models.len(), 1);

        let tuple_model = tuple_models.get(0).unwrap();

        let mut hasher = Sha1::new();
        hasher.update(expected_model);
        let expected_model_hash = hasher.finalize();
        let expected_model_hash = format!("{expected_model_hash:x}");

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
            &Migration(expected_migration),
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
            TargetMigration::Name("intermediate_model".to_string()),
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
            TargetMigration::Name("intermediate_model".to_string()),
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
            TargetMigration::Name("initial_model".to_string()),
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
        let migration_settings = Settings {
            migration_settings: MigrationSettings {
                connection_settings: connection_settings.clone(),
                migration_store: new_migration_store.clone(),
                authorization_store: new_authorization_store.clone(),
            },
            telemetry: telemetry_settings(),
        };
        let invalid_migration_target = uuid::Uuid::new_v4().to_string();

        // The migration run fails with the correct error
        if let Err(MigrationError::InvalidMigrationName(target)) = run_migrations(
            migration_settings,
            TargetMigration::Name(invalid_migration_target.clone()),
        )
        .await
        {
            assert_eq!(target, invalid_migration_target);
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
        let migration_settings = Settings {
            migration_settings: crate::migration::MigrationSettings {
                connection_settings: connection_settings(),
                migration_store: migration_store.clone(),
                authorization_store: authz_store.clone(),
            },
            telemetry: telemetry_settings(),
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
