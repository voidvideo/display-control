use clap::{Parser, Subcommand};
use display_control::{jvc::JvcProjector, DisplayBackend, PowerTarget};
use std::process::ExitCode;

#[derive(Parser)]
#[command(version, about = "Display control; JVC D-ILA power commands")]
struct Args {
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    /// Print implementation metadata, not discovered devices.
    Backends,
    /// Execute one JVC power exchange. No automatic retries.
    Jvc {
        /// IP or hostname and port, for example 192.168.1.20:20554.
        #[arg(long)]
        address: String,
        #[command(subcommand)]
        action: Action,
    },
}
#[derive(Subcommand)]
enum Action {
    #[command(name = "power-state")]
    State,
    /// Open and print acquired device information.
    Info,
    #[command(name = "power-on")]
    On,
    #[command(name = "power-standby")]
    Standby,
}
fn main() -> ExitCode {
    match run(Args::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
fn run(args: Args) -> Result<(), Box<dyn std::error::Error>> {
    let value = match args.command {
        Command::Backends => serde_json::to_value(display_control::backend_catalog())?,
        Command::Jvc { address, action } => tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(async {
                let mut device = JvcProjector::open(address).await?;
                match action {
                    Action::Info => Ok(serde_json::to_value(device.information()?)?),
                    Action::State => Ok::<_, Box<dyn std::error::Error>>(serde_json::to_value(
                        device.query_power_state().await?,
                    )?),
                    Action::On => Ok(serde_json::to_value(
                        device.set_power(PowerTarget::On).await?,
                    )?),
                    Action::Standby => Ok(serde_json::to_value(
                        device.set_power(PowerTarget::Standby).await?,
                    )?),
                }
            })?,
    };
    serde_json::to_writer_pretty(std::io::stdout().lock(), &value)?;
    println!();
    Ok(())
}
