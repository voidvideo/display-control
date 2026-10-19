//! Read-only acquisition. Partial results are never published as a ready handle.
use super::{
    connection::Connection,
    information::{DeviceInformation, Firmware},
    transport,
};
use crate::{
    jvc_codec::{decode_firmware, decode_identity, Request},
    PowerState, Result,
};
use std::time::Duration;

pub(super) async fn acquire(
    connection: &Connection,
    deadline: Duration,
) -> Result<DeviceInformation> {
    let identity =
        decode_identity(&transport::exchange(connection, deadline, Request::Identity).await?)?;
    let info = DeviceInformation::new(identity, Firmware::DeferredUntilPowerOn);
    let power =
        info.decode_power(&transport::exchange(connection, deadline, Request::Power).await?)?;
    let firmware = match power {
        PowerState::On => Firmware::Available {
            raw: decode_firmware(
                &transport::exchange(connection, deadline, Request::Firmware).await?,
            )?,
        },
        PowerState::Standby | PowerState::Cooling | PowerState::Warming | PowerState::Fault => {
            Firmware::DeferredUntilPowerOn
        }
    };
    Ok(DeviceInformation::new(info.identity().to_owned(), firmware))
}
