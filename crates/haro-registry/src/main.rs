//! haro-registry: device → hub mapping, hub config, admin panel (0029, 0030).
//!
//! Usage: `haro-registry [config.toml]` (default `registry.toml`, override with `HARO_REGISTRY_CONFIG`).

use haro_registry::Registry;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                tracing_subscriber::EnvFilter::new("haro_registry=info,haro=info,warn")
            }),
        )
        .init();

    let path = std::env::args()
        .nth(1)
        .or_else(|| std::env::var("HARO_REGISTRY_CONFIG").ok())
        .unwrap_or_else(|| "registry.toml".to_owned());

    let registry = Registry::from_path(&path)?;
    let listen = registry.listen().to_owned();
    let listener = registry.bind(&listen).await?;
    tracing::info!(config = %path, "haro-registry starting");
    registry.serve(listener).await
}
