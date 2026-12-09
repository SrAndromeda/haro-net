//! haro-hub: the Rust server that serves one device.
//!
//! Skeleton. Next: accept a device WebSocket, run the handshake (protocol §3) and loop back audio.

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    tracing::info!(proto = haro_proto::PROTO_VERSION, "haro-hub starting");

    Ok(())
}
