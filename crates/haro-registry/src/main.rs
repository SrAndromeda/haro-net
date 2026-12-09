//! haro-registry: device → hub mapping, hub config, admin panel.
//!
//! Skeleton. Next: enrollment, device → hub lookup, hub heartbeat (protocol `docs/protocol/device.md` §2,
//! decisions 0029 and 0030).

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    tracing::info!("haro-registry starting");

    Ok(())
}
