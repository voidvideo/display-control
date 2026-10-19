use std::future::Future;

use crate::{CommandReceipt, PowerState, PowerTarget, Result};

/// Initial typed backend boundary for the first power-control slice.
///
/// This is statically dispatched. Dynamic editor operations are not implemented.
/// A logical handle owns its transport lifecycle; a method call does not imply
/// a persistent socket. Implementations serialize exchanges through `&mut self`.
///
/// ```compile_fail
/// use display_control_core::{DisplayBackend, PowerState};
/// async fn invalid_request(device: &mut impl DisplayBackend) {
///     device.set_power(PowerState::Warming).await;
/// }
/// ```
pub trait DisplayBackend: Send {
    /// Query fresh device state; never substitute cached state on failure.
    fn query_power_state(&mut self) -> impl Future<Output = Result<PowerState>> + Send;

    /// Request a target. The receipt describes evidence, not guaranteed readiness.
    fn set_power(
        &mut self,
        target: PowerTarget,
    ) -> impl Future<Output = Result<CommandReceipt>> + Send;

    /// Release the logical session without issuing a device power command.
    fn close(&mut self) -> impl Future<Output = Result<()>> + Send;
}
