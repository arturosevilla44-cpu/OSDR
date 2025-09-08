use fga::client::ConnectionSettings;
use fga_migrations;

use fga_migrations::client::ApplyArgs;
use fga_migrations::client::Client;
use fga_migrations::client::Commands;
use fga_migrations::client::Migration;
use fga_migrations::migration::MigrationSettings;
use fga_migrations::migration::run_migrations;

use fga_migrations::migration::TelemetrySettings;
use opentelemetry::trace::TracerProvider;
use opentelemetry_otlp::SpanExporter;
use opentelemetry_otlp::WithExportConfig;
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::propagation::TraceContextPropagator;
use opentelemetry_sdk::resource::EnvResourceDetector;
use opentelemetry_sdk::resource::SdkProvidedResourceDetector;
use opentelemetry_sdk::resource::TelemetryResourceDetector;
use opentelemetry_sdk::trace::SdkTracerProvider;
use tracing::info;
use tracing_subscriber::Layer;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

use clap::Parser;
use fga_migrations::migration::Settings;

fn setup_telemetry(endpoint: &str) {
    let exporter = SpanExporter::builder()
        .with_tonic()
        .with_endpoint(endpoint)
        .build()
        .expect("Failed to initialize otlp exporter");

    let resource = Resource::builder()
        .with_detectors(&[
            Box::new(SdkProvidedResourceDetector),
            Box::new(TelemetryResourceDetector),
            Box::new(EnvResourceDetector::new()),
        ])
        .build();

    let provider = SdkTracerProvider::builder()
        .with_resource(resource)
        .with_simple_exporter(exporter)
        .build();

    let otlp_tracer = provider.tracer(
        std::env::var("OTEL_SERVICE_NAME")
            .unwrap_or_else(|_| String::from("osrd-editoast-fga-migrations")),
    );

    let otlp_layer = tracing_opentelemetry::layer()
        .with_tracer(otlp_tracer)
        .boxed();

    let env_filter_layer = tracing_subscriber::EnvFilter::builder()
        .with_default_directive(tracing_subscriber::filter::LevelFilter::INFO.into())
        .from_env_lossy();

    let fmt_layer = tracing_subscriber::fmt::layer()
        .pretty()
        .with_file(true)
        .with_line_number(false)
        .boxed();

    tracing_subscriber::registry()
        .with(otlp_layer)
        .with(env_filter_layer)
        .with(fmt_layer)
        .init();

    info!("Tracing enabled with otlp");

    opentelemetry::global::set_text_map_propagator(TraceContextPropagator::new());
    opentelemetry::global::set_tracer_provider(provider);
}

#[tokio::main]
async fn main() {
    setup_telemetry("http://localhost:4317");
    match run().await {
        Ok(_) => (),
        Err(error) => {
            println!("{error}");
        }
    }
}

async fn run() -> anyhow::Result<()> {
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
            let migration_settings = Settings {
                migration_settings: MigrationSettings {
                    connection_settings: settings,
                    migration_store: client.migrations_store,
                    authorization_store: client.authorization_store,
                },
                telemetry: TelemetrySettings {
                    endpoint: url::Url::parse(&format!(
                        "{}:{}",
                        client.telemetry_backend_url, client.telemetry_backend_port
                    ))
                    .expect("Invalid telemetry settings"),
                },
            };
            run_migrations(migration_settings, Migration::from(target_migration)).await?;
            Ok(())
        }
    }
}
