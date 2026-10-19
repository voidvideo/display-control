//! JVC D-ILA API. Open acquires information once; commands use fresh sockets.
mod calibration;
mod commands;
mod connection;
pub use calibration::{AlignmentChannel, GammaChannel};
mod information;
pub use commands::{Choice, CommandDescriptor, Encoding, SettingValue};
pub use connection::Authentication;
use connection::Connection;
pub mod discovery;
mod initialization;
#[cfg(feature = "serial")]
pub mod serial;
mod transaction;
mod transport;
use crate::{
    jvc_codec::Request, CommandEvidence, CommandReceipt, DisplayBackend, Error, PowerState,
    PowerTarget, Result, Transmission,
};
pub use information::{Catalog, DeviceInformation, Firmware};
use std::time::Duration;
use tokio::net::ToSocketAddrs;

/// Ready logical display handle, created only after read-only acquisition succeeds.
/// Dropping a failed/cancelled operation invalidates the handle, without replay.
pub struct JvcProjector {
    connection: Connection,
    deadline: Duration,
    information: DeviceInformation,
    invalid: bool,
}
impl JvcProjector {
    /// Resolve an IP/hostname endpoint and acquire identity and available firmware.
    /// DNS uses its first returned address, without trying alternatives on failure.
    pub async fn open(endpoint: impl ToSocketAddrs) -> Result<Self> {
        Self::open_with_timeout(endpoint, Duration::from_secs(5)).await
    }
    pub async fn open_with_timeout(
        endpoint: impl ToSocketAddrs,
        deadline: Duration,
    ) -> Result<Self> {
        Self::open_authenticated(endpoint, Authentication::none(), deadline).await
    }
    /// Select the documented authentication scheme before identity acquisition.
    pub async fn open_authenticated(
        endpoint: impl ToSocketAddrs,
        authentication: Authentication,
        deadline: Duration,
    ) -> Result<Self> {
        if deadline.is_zero() {
            return Err(Error::InvalidArgument("timeout must be positive".into()));
        }
        let address = tokio::time::timeout(deadline, tokio::net::lookup_host(endpoint))
            .await
            .map_err(|_| Error::Timeout {
                transmission: Transmission::NotAttempted,
            })?
            .map_err(|source| Error::Transport {
                transmission: Transmission::NotAttempted,
                source,
            })?
            .next()
            .ok_or_else(|| Error::InvalidArgument("endpoint resolved to no addresses".into()))?;
        let connection = Connection::Tcp {
            address,
            authentication,
        };
        Self::open_connection(connection, deadline).await
    }
    #[cfg(feature = "serial")]
    /// Open JVC RS-232 at 19200 baud, 8N1, no flow control.
    pub async fn open_serial(port: impl Into<String>, deadline: Duration) -> Result<Self> {
        Self::open_connection(Connection::Serial { port: port.into() }, deadline).await
    }
    async fn open_connection(connection: Connection, deadline: Duration) -> Result<Self> {
        if deadline.is_zero() {
            return Err(Error::InvalidArgument("timeout must be positive".into()));
        }
        let information = initialization::acquire(&connection, deadline).await?;
        Ok(Self {
            connection,
            deadline,
            information,
            invalid: false,
        })
    }
    /// Local snapshot only. Invalid handles do not expose stale information.
    pub fn information(&self) -> Result<&DeviceInformation> {
        self.check_valid()?;
        Ok(&self.information)
    }
    /// Explicit read-only reacquisition, for example after firmware changes.
    pub async fn refresh_information(&mut self) -> Result<()> {
        self.check_valid()?;
        self.invalid = true;
        self.information = initialization::acquire(&self.connection, self.deadline).await?;
        self.invalid = false;
        Ok(())
    }
    fn check_valid(&self) -> Result<()> {
        if self.invalid {
            Err(Error::InvalidSession)
        } else {
            Ok(())
        }
    }
    async fn exchange(&mut self, request: Request) -> Result<Vec<u8>> {
        self.check_valid()?;
        self.invalid = true;
        transport::exchange(&self.connection, self.deadline, request).await
    }
}
impl DisplayBackend for JvcProjector {
    async fn query_power_state(&mut self) -> Result<PowerState> {
        let response = self.exchange(Request::Power).await?;
        let state = self.information.decode_power(&response)?;
        self.invalid = false;
        Ok(state)
    }
    async fn set_power(&mut self, target: PowerTarget) -> Result<CommandReceipt> {
        self.exchange(Request::SetPower(target)).await?;
        self.invalid = false;
        Ok(CommandReceipt::new(CommandEvidence::Acknowledged))
    }
    async fn close(&mut self) -> Result<()> {
        self.invalid = true;
        Ok(())
    }
}
