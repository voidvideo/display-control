//! JVC D-ILA public API for the documented PJREQ/PJACK protocol.
//!
//! `transport` owns per-exchange TCP
//! sockets, authentication, framing reads, and deadlines. Pure packet encoding
//! and decoding live in `display_control_core::jvc_codec`.
mod transport;

use crate::jvc_codec::{encode_power_target, QUERY_POWER};
use crate::{
    CommandEvidence, CommandReceipt, DisplayBackend, Error, PowerState, PowerTarget, Result,
};
use std::{net::SocketAddr, time::Duration};
use transport::ReplyKind;

/// Logical device handle. Each operation owns and closes a fresh TCP socket.
/// An interrupted or failed operation invalidates this handle. Construct a new
/// handle to explicitly attempt another operation; commands are never replayed.
pub struct JvcProjector {
    address: SocketAddr,
    deadline: Duration,
    invalid: bool,
}
impl JvcProjector {
    pub fn new(address: SocketAddr) -> Self {
        Self {
            address,
            deadline: Duration::from_secs(5),
            invalid: false,
        }
    }
    /// Set the connect and command-response deadlines. Authentication remains
    /// bounded by the vendor's shared five-second deadline.
    pub fn with_timeout(mut self, deadline: Duration) -> Result<Self> {
        if deadline.is_zero() {
            return Err(Error::InvalidArgument("timeout must be positive".into()));
        }
        self.deadline = deadline;
        Ok(self)
    }
    async fn exchange(&mut self, command: &[u8], reply: ReplyKind) -> Result<Option<PowerState>> {
        if self.invalid {
            return Err(Error::InvalidSession);
        }
        // Set before awaiting: dropping an in-flight future leaves this invalid.
        self.invalid = true;
        let result = transport::exchange(self.address, self.deadline, command, reply).await;
        if result.is_ok() {
            self.invalid = false;
        }
        result
    }
}
impl DisplayBackend for JvcProjector {
    async fn query_power_state(&mut self) -> Result<PowerState> {
        self.exchange(QUERY_POWER, ReplyKind::PowerState)
            .await?
            .ok_or_else(|| Error::MalformedResponse {
                reason: "missing power response".into(),
            })
    }
    async fn set_power(&mut self, target: PowerTarget) -> Result<CommandReceipt> {
        let command = encode_power_target(target);
        self.exchange(command, ReplyKind::Acknowledgment).await?;
        Ok(CommandReceipt::new(CommandEvidence::Acknowledged))
    }
    async fn close(&mut self) -> Result<()> {
        self.invalid = true;
        Ok(())
    }
}
