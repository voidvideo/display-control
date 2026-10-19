//! JVC D-ILA API. Open acquires information once; commands use fresh sockets.
mod information;
mod initialization;
mod transport;
use crate::{
    jvc_codec::Request, CommandEvidence, CommandReceipt, DisplayBackend, Error, PowerState,
    PowerTarget, Result, Transmission,
};
pub use information::{Catalog, DeviceInformation, Firmware};
use std::{net::SocketAddr, time::Duration};
use tokio::net::ToSocketAddrs;

/// Ready logical display handle, created only after read-only acquisition succeeds.
/// Dropping a failed/cancelled operation invalidates the handle, without replay.
pub struct JvcProjector {
    address: SocketAddr,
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
        let information = initialization::acquire(address, deadline).await?;
        Ok(Self {
            address,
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
        self.information = initialization::acquire(self.address, self.deadline).await?;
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
        transport::exchange(self.address, self.deadline, request).await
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
