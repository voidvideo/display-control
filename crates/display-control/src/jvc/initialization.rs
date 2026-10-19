//! Read-only acquisition. Partial results are never published as a ready handle.
use super::{
    information::{DeviceInformation, Firmware},
    transport,
};
use crate::{
    jvc_codec::{decode_firmware, decode_identity, Request},
    PowerState, Result,
};
use std::{net::SocketAddr, time::Duration};

pub(super) async fn acquire(address: SocketAddr, deadline: Duration) -> Result<DeviceInformation> {
    let identity =
        decode_identity(&transport::exchange(address, deadline, Request::Identity).await?)?;
    let info = DeviceInformation::new(identity, Firmware::DeferredUntilPowerOn);
    let power =
        info.decode_power(&transport::exchange(address, deadline, Request::Power).await?)?;
    let firmware = match power {
        PowerState::On => Firmware::Available {
            raw: decode_firmware(
                &transport::exchange(address, deadline, Request::Firmware).await?,
            )?,
        },
        PowerState::Standby | PowerState::Cooling | PowerState::Warming | PowerState::Fault => {
            Firmware::DeferredUntilPowerOn
        }
    };
    Ok(DeviceInformation::new(info.identity().to_owned(), firmware))
}
