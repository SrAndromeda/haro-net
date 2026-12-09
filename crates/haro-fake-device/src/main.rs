//! `haro-fake-device`: test the hub without an ESP32.
//!
//! ```sh
//! cargo run -p haro-fake-device -- --url ws://127.0.0.1:8787/device \
//!   --device-id haro-a1b2c3 --psk <64 hex> --seconds 5 --tone 440
//! ```

use fake_device::{Options, Source};

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .init();

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut options = Options::new("ws://127.0.0.1:8787/device", "haro-a1b2c3", &[0u8; 32]);
    options.seconds = 3.0;

    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        let mut next = |what: &str| -> anyhow::Result<String> {
            i += 1;
            args.get(i)
                .cloned()
                .ok_or_else(|| anyhow::anyhow!("{what} needs a value"))
        };
        match arg {
            "--url" => options.url = next("--url")?,
            "--device-id" => options.device_id = next("--device-id")?,
            "--psk" => {
                let value = next("--psk")?;
                options.psk = hex::decode(value.trim())?;
            }
            "--seconds" => options.seconds = next("--seconds")?.parse()?,
            "--tone" => {
                options.source = Source::Tone {
                    hz: next("--tone")?.parse()?,
                }
            }
            "--wav" => {
                options.source = Source::Wav {
                    path: next("--wav")?,
                }
            }
            "--silence" => options.source = Source::Silence,
            "--state" => options.send_state = true,
            "--help" | "-h" => {
                println!(
                    "usage: haro-fake-device [--url URL] [--device-id ID] [--psk HEX]\n\
                     \x20        [--seconds N] [--tone HZ | --wav FILE | --silence] [--state]"
                );
                return Ok(());
            }
            other => anyhow::bail!("unknown argument {other}"),
        }
        i += 1;
    }

    let report = runtime.block_on(fake_device::run(options))?;
    println!(
        "{}",
        serde_json::json!({
            "hub_id": report.hub_id,
            "session": report.session,
            "name": report.name,
            "room": report.room,
            "sample_rate": report.sample_rate,
            "frames_sent": report.frames_sent,
            "frames_received": report.frames_received,
            "bytes_received": report.bytes_received,
            "events": report.events,
            "first_frame_discontinuity": report.first_frame_discontinuity,
        })
    );
    Ok(())
}
