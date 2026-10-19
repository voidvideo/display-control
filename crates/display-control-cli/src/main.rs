use clap::{Parser, Subcommand};
use display_control::{jvc::JvcProjector, DisplayBackend, PowerTarget};
use std::{net::SocketAddr, process::ExitCode};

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
        /// Numeric IP and port, for example 192.168.1.20:20554.
        #[arg(long)]
        address: SocketAddr,
        #[command(subcommand)]
        action: Action,
    },
}
#[derive(Subcommand)]
enum Action {
    #[command(name = "power-state")]
    State,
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
        Command::Jvc { address, action } => {
            let mut device = JvcProjector::new(address);
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?
                .block_on(async {
                    match action {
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
                })?
        }
    };
    serde_json::to_writer_pretty(std::io::stdout().lock(), &value)?;
    println!();
    Ok(())
}
