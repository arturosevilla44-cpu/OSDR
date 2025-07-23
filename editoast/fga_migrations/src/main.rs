use fga::client::ConnectionSettings;
use fga_migrations;

use fga_migrations::client::ApplyArgs;
use fga_migrations::client::Client;
use fga_migrations::client::Commands;
use fga_migrations::client::Migration;
use fga_migrations::migration::run_migrations;

use clap::Parser;
use fga_migrations::migration::MigrationSettings;

#[tokio::main]
async fn main() {
    match run().await {
        Ok(_) => (),
        Err(error) => {
            println!("{error}");
            // todo!("Add telemetry") // TODO PR
        }
    }
}

async fn run() -> anyhow::Result<(), &'static str> {
    let client = Client::parse();
    match client.command {
        Commands::Apply(ApplyArgs { target_migration }) => {
            let settings = ConnectionSettings::new(
                client.openfga_url.host().unwrap().to_string(),
                client.openfga_url.port().unwrap(),
                fga::client::Limits {
                    max_checks_per_batch_check: client.tuple_reads,
                    max_tuples_per_write: client.tuple_writes,
                },
            );
            let migration_settings = MigrationSettings {
                connection_settings: settings,
                migration_store: client.migrations_store,
                authorization_store: client.authorization_store,
                migrations_folder: client.migrations_folder,
            };
            run_migrations(migration_settings, Migration::from(target_migration)).await?;
            Ok(())
        }
    }
}
