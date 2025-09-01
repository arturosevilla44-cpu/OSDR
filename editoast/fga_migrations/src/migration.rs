use crate::client::Migration as TargetMigration;
use fga::client::Client;
use fga::client::ConnectionSettings;
use fga::compile_model;
use fga::model::AsUser;
use fga::model::Object;
use fga::model::Relation;
use fga::model::Tuple;
use fga::model::User;

const MIGRATIONS_MODEL: &'static str = include_str!("../migrations_model.fga");

const OPENFGA_MIGRATIONS: [&'static str; 3] = [
    include_str!("../migrations/1_initial_model.fga"),
    include_str!("../migrations/2_latest_model.fga"),
    include_str!("../migrations/3_latest_model.fga"),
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
        self.0.to_string()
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

pub async fn run_migrations(
    settings: MigrationSettings,
    target_migration: TargetMigration,
) -> anyhow::Result<Client> {
    // Retrieve the new DSL model definition
    let migration_number = match target_migration {
        TargetMigration::Latest => OPENFGA_MIGRATIONS.len() - 1,
        TargetMigration::Number(migration_number) => migration_number,
    };
    assert!(
        migration_number < OPENFGA_MIGRATIONS.len(),
        "Invalid migration number `{}`: there are only {} migrations",
        migration_number,
        OPENFGA_MIGRATIONS.len(),
    );
    let migration_model = OPENFGA_MIGRATIONS[migration_number];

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

    // Build the JSON payload of the HTTP request POST authorization model
    let new_model = compile_model(migration_model);

    // Make the hash of the new DSL model
    let migration_model_hash = blake3::hash(new_model.to_string().as_bytes()).to_string();

    // Get existing migration tuples (there should only be one)

    // let migration_wildcard = Migration::wildcard();
    // let query = Model::apply().query_objects(migration_wildcard);
    // let existing_migration_objects = client_migrations_store.list_objects(query).await?;
    // if existing_migration_objects.len() > 1 {
    //     panic!("More than one migration tuple found in OpenFGA migrations store");
    // }
    let mut existing_migration_objects: Vec<Model> = vec![];
    // for i in 0..OPENFGA_MIGRATIONS.len() {
    //     let migration = Migration(i as i64);
    //     let query = Model::apply().query_objects(migration);
    //     let mut related_objects = client_migrations_store.list_objects(query).await?;
    //     existing_migration_objects.append(&mut related_objects);
    // }
    println!(
        "{} tuples found in the migrations store",
        existing_migration_objects.len()
    );

    // Check if the model is up to date (i.e. if the latest migration tuple targets that migration)
    if let Some(current_model) = existing_migration_objects.get(0) {
        let current_model_hash = current_model.fga_object();
        if current_model_hash == migration_model_hash {
            println!("Already up to date with the target migration");
            return Ok(client_authorization_store);
        }
        println!("Deleting previous migration tuples");
        // Delete the existing migration tuple (i.e. delete all existing migration tuples)
        let previous_migration_tuple: Tuple<ApplyRelation, Migration> = Tuple {
            user: Migration(migration_number as i64),
            object: current_model,
        };
        client_migrations_store
            .delete_tuples(&[previous_migration_tuple])
            .await
            .unwrap();
    }
    println!("Applying migration");

    // Add the new model to Editoast OpenFGA store
    client_authorization_store
        .update_authorization_model(&new_model)
        .await
        .unwrap();

    // Make the tuple of the new migration
    let migration = Migration(migration_number as i64);
    let new_model_hash = blake3::hash(migration_model.to_string().as_bytes()).to_string();
    let model = Model(new_model_hash);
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
        let target_migration = todo!();
        let model_tuples = client_migrations.list_objects(target_migration).await?;
        assert_eq!(model_tuples.len(), 1);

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
