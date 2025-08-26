use crate::client::Migration as TargetMigration;
use fga::client::Client;
use fga::client::ConnectionSettings;
use fga::client::tuples::RawTuple;
use fga::compile_model;
use fga::model::AsUser;
use fga::model::Relation;
use fga::model::Tuple;

const MIGRATIONS_MODEL: &'static str = include_str!("../migrations_model.fga");

#[derive(Debug, Clone)]
pub struct MigrationSettings {
    pub connection_settings: ConnectionSettings,
    pub migration_store: String,
    pub authorization_store: String,
    pub migrations_folder: String,
}

#[derive(fga::Type, fga::User, derive_more::FromStr, Debug, Clone, PartialEq, Eq, Hash)]
struct Migration(pub String);

#[derive(fga::Type, fga::Object, derive_more::FromStr, Debug, Clone, PartialEq, Eq, Hash)]
struct Model(pub String);

impl AsUser for Migration {
    type User = Migration;

    fn fga_user(&self) -> String {
        self.0.to_string()
    }
}

// fga::relations! {
//     Model {
//         apply: Migration
//     }
// }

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

pub async fn run_migrations(
    settings: MigrationSettings,
    target_migration: TargetMigration,
) -> anyhow::Result<Client, &'static str> {
    let migration_name = match target_migration {
        TargetMigration::Latest => get_latest_migration(&settings.migrations_folder)?,
        TargetMigration::Number(migration_number) => {
            get_migration(&settings.migrations_folder, migration_number)?
        }
    };
    migrate(settings, &migration_name)
        .await
        .map_err(|_err| "Migration failed")
}

fn get_latest_migration(migrations_directory: &str) -> anyhow::Result<String, &'static str> {
    let migration_names = std::fs::read_dir::<&str>(migrations_directory).unwrap();
    migration_names
        .map(|dir_entry| dir_entry.unwrap())
        .into_iter()
        .max_by(|a, b| {
            get_migration_number(&a.file_name().display().to_string())
                .cmp(&get_migration_number(&b.file_name().display().to_string()))
        })
        .map(|val| val.path().display().to_string())
        .ok_or("Invalid migration")
}

fn get_migration(
    migrations_folder: &str,
    migration_number: usize,
) -> anyhow::Result<String, &'static str> {
    let migration_names = std::fs::read_dir::<&str>(migrations_folder).unwrap();
    migration_names
        .map(|dir_entry| dir_entry.unwrap())
        .into_iter()
        .filter(|migration| {
            migration
                .file_name()
                .display()
                .to_string()
                .split_once("_")
                .unwrap()
                .0
                .parse::<usize>()
                .unwrap()
                == migration_number
        })
        .map(|dir_entry| dir_entry.path().display().to_string())
        .next()
        .ok_or("Invalid migration")
    // .next().ok_or(Err("Invalid migration").into())
}

fn get_migration_number(migration_name: &str) -> usize {
    migration_name
        .split_once("_")
        .expect("Invalid migration name: {migration_name}")
        .0
        .parse()
        .expect("Invalid migration number")
}

async fn migrate(settings: MigrationSettings, migration_name: &str) -> anyhow::Result<Client> {
    // Get clients to the authorization and migration stores, create the stores if needed
    let mut client_authorization_store = Client::try_store_or_create(
        &settings.authorization_store,
        settings.connection_settings.clone(),
        None,
    )
    .await?;
    let migrations_model = compile_model(MIGRATIONS_MODEL);
    let client_migrations_store = Client::try_store_or_create(
        &settings.migration_store,
        settings.connection_settings.clone(),
        Some(migrations_model),
    )
    .await?;

    // Retrieve the new DSL model definition
    let migration_dsl = std::fs::read_to_string(migration_name).unwrap();

    // Build the JSON payload of the HTTP request POST authorization model
    let new_model = compile_model(&migration_dsl);

    // Make the hash of the new DSL model
    let model_hash = blake3::hash(new_model.to_string().as_bytes());

    // Get existing migration tuples (there should only be one)
    // let existing_migration_tuples =
    //     client_migrations_store.tuples::<Relation<User = Migration, Object = Model>, Migration>().await.unwrap();
    let existing_migration_tuples = client_migrations_store
        .tuples::<ApplyRelation, Migration>()
        .await
        .unwrap();
    // Check if the state of the migrations store is correct
    if existing_migration_tuples.len() > 1 {
        panic!("More than one migration tuple found in OpenFGA migrations store");
    }

    // Check if the model is up to date (i.e. if the latest migration tuple targets that migration)
    if let Some(tuple) = existing_migration_tuples.get(0)
        && tuple.user.fga_user() == model_hash.to_string()
    {
        println!("Already up to date with the target migration");
        return Ok(client_authorization_store);
    }
    println!("Applying migration");

    // Add the new model to Editoast OpenFGA store
    let new_authorization_model_id = client_authorization_store
        .update_authorization_model(&new_model)
        .await
        .unwrap();

    // Delete the existing migration tuple (i.e. delete all existing migration tuples)
    client_migrations_store
        .delete_tuples(existing_migration_tuples.as_slice())
        .await
        .unwrap();

    // Make the tuple of the new migration
    let migration = Migration(model_hash.to_string());
    let model = Model(new_authorization_model_id);
    let migration_tuple = Model::apply().tuple(&migration, &model);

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
    use super::run_migrations;
    use super::{ApplyRelation, Migration};
    use crate::client::Migration as TargetMigration;
    use crate::setup_stores;
    use fga::Client;
    use fga::client::InitializationError;
    use fga::compile_model;
    use fga::model::Tuple;
    use fga::model::{AsUser, Object, Type};
    use fga::test_utilities::connection_settings;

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

    #[tokio::test]
    async fn migrate_latest() {
        let (migration_settings, client_authz, client_migrations) = setup_stores!();

        run_migrations(migration_settings.clone(), TargetMigration::Latest)
            .await
            .expect("Migration run failed");

        // Check that the authorization store is up to date with the latest model
        let expected_latest_model = std::fs::read_to_string(
            migration_settings.migrations_folder.clone() + "/" + "3_latest_model.fga",
        )
        .unwrap();
        let latest_model = get_latest_model(&client_authz.store.id);
        assert_eq!(latest_model, expected_latest_model);

        // Check that the migration store's migration tuple is up to date:
        let migration_tuples: Vec<Tuple<'_, ApplyRelation, Migration>> =
            client_migrations.tuples().await.unwrap();
        assert_eq!(migration_tuples.len(), 1);
        let migration_tuple = &migration_tuples[0];

        let expected_model = compile_model(include_str!("../tests/migrations/3_latest_model.fga"));
        let expected_model_hash = blake3::hash(expected_model.to_string().as_bytes()).to_string();
        assert_eq!(
            migration_tuple.user.fga_user(),
            format!("migration:{expected_model_hash}"),
            "Migration tuple not up to date with the latest model",
        );
        let model_id = client_authz
            .latest_authorization_model()
            .await
            .unwrap()
            .unwrap()
            .id;
        assert_eq!(
            format!("model:{model_id}"),
            migration_tuple.object.fga_object()
        );
    }

    #[tokio::test]
    async fn migrate_pinned() {
        // Running a migration by number should work
        let (migration_settings, client_authz, client_migrations) = setup_stores!();

        run_migrations(migration_settings.clone(), TargetMigration::Number(2))
            .await
            .expect("migration run failed");

        let expected_latest_model = std::fs::read_to_string(
            migration_settings.migrations_folder.clone() + "/" + "2_intermediate_model.fga",
        )
        .unwrap();
        let latest_model = get_latest_model(&client_authz.store.id);
        assert_eq!(latest_model, expected_latest_model);

        let migration_tuples = client_migrations
            .tuples::<ApplyRelation, Migration>()
            .await
            .unwrap();
        assert_eq!(migration_tuples.len(), 1);
        let migration_tuple = &migration_tuples[0];
        let expected_model =
            compile_model(include_str!("../tests/migrations/2_intermediate_model.fga"));
        let expected_model_hash = blake3::hash(expected_model.to_string().as_bytes()).to_string();
        assert_eq!(
            migration_tuple.user.fga_user(),
            format!("migration:{expected_model_hash}"),
            "Migration tuple not up to date with the latest model",
        );
    }

    #[tokio::test]
    #[ignore]
    async fn already_up_to_date() {
        // Green test, migrating on the latest model should work
        todo!()
    }

    #[tokio::test]
    #[ignore]
    async fn migrate_on_current_model() {
        // Calling a migration when the model is up to date does nothing
        todo!()
    }

    #[tokio::test]
    async fn invalid_migration() {
        // Trying to apply a migration that does not exist fails
        let authorization_store = uuid::Uuid::new_v4().to_string();
        let migration_store = uuid::Uuid::new_v4().to_string();
        let connection_settings = connection_settings();
        let migration_settings = MigrationSettings {
            connection_settings: connection_settings.clone(),
            migration_store: migration_store.clone(),
            authorization_store: authorization_store.clone(),
            migrations_folder: std::env::var("MIGRATION_DIRECTORY")
                .unwrap_or("./tests/migrations".to_string()),
        };
        // The migration fails
        assert!(
            run_migrations(migration_settings, TargetMigration::Number(usize::MAX))
                .await
                .is_err()
        );
        // The stores should not have been created
        match (
            Client::try_with_store(migration_store, connection_settings.clone()).await,
            Client::try_with_store(authorization_store, connection_settings.clone()).await,
        ) {
            (Err(InitializationError::NotFound(_)), Err(InitializationError::NotFound(_))) => (),
            _ => panic!("A store not found error should have happened"),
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
