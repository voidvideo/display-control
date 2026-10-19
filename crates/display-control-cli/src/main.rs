use clap::{Parser, Subcommand, ValueEnum};
use display_control::{
    jvc::{self, Authentication, JvcProjector, SettingValue},
    DisplayBackend, PowerTarget,
};
use std::{net::Ipv4Addr, path::PathBuf, process::ExitCode, time::Duration};

#[derive(Parser)]
#[command(version, about = "Display control; JVC D-ILA")]
struct Args {
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    /// Print implementation metadata, not discovered devices.
    Backends,
    /// Enumerate serial adapters without sending commands.
    SerialPorts,
    /// Send an SDDP search on one selected local interface.
    Discover {
        #[arg(long)]
        local_address: Ipv4Addr,
        #[arg(long, default_value_t = 3)]
        seconds: u64,
    },
    /// Open the display, acquire information, then execute one action. No retries.
    Jvc {
        #[arg(long, required_unless_present = "serial", conflicts_with = "serial")]
        address: Option<String>,
        /// RS-232 port at 19200 baud, 8N1, no flow control.
        #[arg(long, conflicts_with = "password_file")]
        serial: Option<String>,
        /// Password file (one optional final newline); SHA-256 unless --authentication is specified.
        #[arg(long, requires = "address")]
        password_file: Option<PathBuf>,
        #[arg(long, value_enum, requires = "password_file")]
        authentication: Option<PasswordAuthentication>,
        #[command(subcommand)]
        action: Action,
    },
}
#[derive(Clone, Copy, ValueEnum)]
enum PasswordAuthentication {
    Sha256,
    Padded,
}
#[derive(Clone, Copy, ValueEnum)]
enum Color {
    Red,
    Green,
    Blue,
}
impl Color {
    fn gamma(self) -> jvc::GammaChannel {
        match self {
            Self::Red => jvc::GammaChannel::Red,
            Self::Green => jvc::GammaChannel::Green,
            Self::Blue => jvc::GammaChannel::Blue,
        }
    }
}
#[derive(Clone, Copy, ValueEnum)]
enum AlignmentColor {
    Red,
    Blue,
}
impl AlignmentColor {
    fn channel(self) -> jvc::AlignmentChannel {
        match self {
            Self::Red => jvc::AlignmentChannel::Red,
            Self::Blue => jvc::AlignmentChannel::Blue,
        }
    }
}
#[derive(Subcommand)]
enum Action {
    /// Pass through a four-digit vendor remote code, for example 732E.
    Remote {
        code: String,
    },
    GammaGet {
        channel: Color,
    },
    /// Write 256 u16 entries from a JSON array to the selected custom gamma bank.
    GammaSet {
        channel: Color,
        file: PathBuf,
    },
    AlignmentGet {
        channel: AlignmentColor,
    },
    /// Write a 256-byte JSON array, preserving the reserved tail from a read.
    AlignmentSet {
        channel: AlignmentColor,
        file: PathBuf,
    },
    #[command(name = "power-state")]
    State,
    Info,
    #[command(name = "power-on")]
    On,
    #[command(name = "power-standby")]
    Standby,
    /// List the acquired catalog's named controls and valid choices.
    Commands,
    Get {
        setting: String,
    },
    /// Set an enumerated choice, using an ID from commands.
    Set {
        setting: String,
        value: String,
        #[arg(long)]
        verify: bool,
    },
    /// Set a signed numeric value; device-specific adjustment limits still apply.
    SetNumber {
        setting: String,
        value: i16,
        #[arg(long)]
        verify: bool,
    },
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
    let value = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            match args.command {
                Command::Backends => Ok(serde_json::to_value(display_control::backend_catalog())?),
                Command::SerialPorts => Ok(serde_json::to_value(jvc::serial::serial_ports()?)?),
                Command::Discover {
                    local_address,
                    seconds,
                } => Ok(serde_json::to_value(
                    jvc::discovery::discover(local_address, Duration::from_secs(seconds)).await?,
                )?),
                Command::Jvc {
                    address,
                    serial,
                    password_file,
                    authentication,
                    action,
                } => {
                    let mut device = match (address, serial) {
                        (Some(address), None) => {
                            let auth = match password_file {
                                Some(path) => {
                                    let password = std::fs::read_to_string(path)?;
                                    let password = password
                                        .strip_suffix("\r\n")
                                        .or_else(|| password.strip_suffix('\n'))
                                        .unwrap_or(&password);
                                    match authentication.unwrap_or(PasswordAuthentication::Sha256) {
                                        PasswordAuthentication::Sha256 => {
                                            Authentication::sha256(password)?
                                        }
                                        PasswordAuthentication::Padded => {
                                            Authentication::padded(password)?
                                        }
                                    }
                                }
                                None => Authentication::none(),
                            };
                            JvcProjector::open_authenticated(address, auth, Duration::from_secs(5))
                                .await?
                        }
                        (None, Some(port)) => {
                            JvcProjector::open_serial(port, Duration::from_secs(5)).await?
                        }
                        (Some(_), Some(_)) | (None, None) => {
                            return Err("select exactly one endpoint".into())
                        }
                    };
                    match action {
                        Action::Remote { code } => {
                            if code.len() != 4 || !code.bytes().all(|b| b.is_ascii_hexdigit()) {
                                return Err(
                                    "remote code must contain four hexadecimal digits".into()
                                );
                            }
                            Ok(serde_json::to_value(
                                device
                                    .send_remote_code(u16::from_str_radix(&code, 16)?)
                                    .await?,
                            )?)
                        }
                        Action::GammaGet { channel } => Ok(serde_json::to_value(
                            device.query_gamma(channel.gamma()).await?.as_slice(),
                        )?),
                        Action::GammaSet { channel, file } => {
                            let values: Vec<u16> =
                                serde_json::from_reader(std::fs::File::open(file)?)?;
                            let table: [u16; 256] = values
                                .try_into()
                                .map_err(|_| "gamma requires 256 entries")?;
                            Ok(serde_json::to_value(
                                device.set_gamma(channel.gamma(), &table).await?,
                            )?)
                        }
                        Action::AlignmentGet { channel } => Ok(serde_json::to_value(
                            device.query_alignment(channel.channel()).await?.as_slice(),
                        )?),
                        Action::AlignmentSet { channel, file } => {
                            let values: Vec<u8> =
                                serde_json::from_reader(std::fs::File::open(file)?)?;
                            let block: [u8; 256] = values
                                .try_into()
                                .map_err(|_| "alignment requires 256 bytes")?;
                            Ok(serde_json::to_value(
                                device.set_alignment(channel.channel(), &block).await?,
                            )?)
                        }
                        Action::Info => Ok(serde_json::to_value(device.information()?)?),
                        Action::Commands => Ok(serde_json::to_value(device.commands()?)?),
                        Action::Get { setting } => {
                            Ok(serde_json::to_value(device.query_setting(&setting).await?)?)
                        }
                        Action::Set {
                            setting,
                            value,
                            verify,
                        } => {
                            let value = SettingValue::Choice(value);
                            let receipt = if verify {
                                device.set_setting_verified(&setting, value).await?
                            } else {
                                device.set_setting(&setting, value).await?
                            };
                            Ok(serde_json::to_value(receipt)?)
                        }
                        Action::SetNumber {
                            setting,
                            value,
                            verify,
                        } => {
                            let value = SettingValue::Number(value);
                            let receipt = if verify {
                                device.set_setting_verified(&setting, value).await?
                            } else {
                                device.set_setting(&setting, value).await?
                            };
                            Ok(serde_json::to_value(receipt)?)
                        }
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
                }
            }
        })?;
    serde_json::to_writer_pretty(std::io::stdout().lock(), &value)?;
    println!();
    Ok(())
}
