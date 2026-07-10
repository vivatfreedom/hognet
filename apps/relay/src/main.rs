use clap::Parser;
use hognet_relay::config::{RelayCli, RelayConfig, RelayLogConfig, RelayLogFormat};
use std::net::SocketAddr;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = RelayConfig::load_or_create(RelayCli::parse())
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidInput, error))?;
    init_tracing(&config.logs);

    let store =
        hognet_relay::store::sqlite::SqliteRelayStore::connect(&config.database_path).await?;
    let resolved = hognet_relay::resolve_startup_listener(&config, &store).await?;
    let app = hognet_relay::app_with_store(
        config.clone(),
        store.clone(),
        resolved.public_endpoints.clone(),
    )
    .await?;
    hognet_relay::cleanup::spawn_periodic(store, config.cleanup_interval);

    tracing::info!(
        bind_addr = %resolved.bind_addr,
        public_endpoints = ?resolved.public_endpoints,
        "starting HOGNET relay"
    );
    axum::serve(
        resolved.listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;

    Ok(())
}

fn init_tracing(logs: &RelayLogConfig) {
    let filter = EnvFilter::new(logs.filter_directive());

    match logs.format {
        RelayLogFormat::Text => tracing_subscriber::fmt().with_env_filter(filter).init(),
        RelayLogFormat::Json => tracing_subscriber::fmt()
            .json()
            .with_env_filter(filter)
            .init(),
    }
}
