//! haro-hub: the Rust server that serves one device (0018, 0024).
//!
//! Usage: `haro-hub [config.toml]` (default `hub.toml`, override with `HARO_HUB_CONFIG`).
//! See `hub.example.toml`.

use haro_hub::Hub;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                tracing_subscriber::EnvFilter::new("haro_hub=info,haro=info,warn")
            }),
        )
        .init();

    let path = std::env::args()
        .nth(1)
        .or_else(|| std::env::var("HARO_HUB_CONFIG").ok())
        .unwrap_or_else(|| "hub.toml".to_owned());

    let hub = Hub::from_path(&path)?;
    let listener = hub.bind(&hub.settings().listen).await?;
    tracing::info!(config = %path, "haro-hub starting");
    // When a registry is configured, it owns the device list (0030). Failure to reach it is not fatal.
    let _heartbeat = haro_hub::heartbeat::spawn(hub.clone());
    hub.serve(listener).await
}
