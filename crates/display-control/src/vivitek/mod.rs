//! Vivitek DH4665Z-BK control over its native TCP/Telnet protocol.
mod transport;

use crate::{
    vivitek_codec::{self, Request},
    CommandEvidence, CommandReceipt, DisplayBackend, Error, PowerState, PowerTarget, Result,
    Transmission,
};
use serde::Serialize;
use std::{net::SocketAddr, time::Duration};
use tokio::net::ToSocketAddrs;

pub use crate::vivitek_codec::{
    ColorTemperature, DisplayMode, Gamma, Input, LightMode, ProjectorId, SystemStatus,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeviceInformation {
    model: &'static str,
    firmware: String,
    projector_id: u8,
}

impl DeviceInformation {
    pub const fn model(&self) -> &'static str {
        self.model
    }

    pub fn firmware(&self) -> &str {
        &self.firmware
    }

    pub const fn projector_id(&self) -> u8 {
        self.projector_id
    }
}

/// A logical handle for one Vivitek DH4665Z-BK.
///
/// Each operation uses one TCP connection to port 23. A failed or cancelled
/// operation invalidates the handle, and no command is retried automatically.
pub struct VivitekProjector {
    address: SocketAddr,
    id: ProjectorId,
    deadline: Duration,
    information: DeviceInformation,
    invalid: bool,
}

impl VivitekProjector {
    pub async fn open(endpoint: impl ToSocketAddrs) -> Result<Self> {
        Self::open_with_id(endpoint, ProjectorId::default(), Duration::from_secs(5)).await
    }

    pub async fn open_with_id(
        endpoint: impl ToSocketAddrs,
        id: ProjectorId,
        deadline: Duration,
    ) -> Result<Self> {
        if deadline.is_zero() {
            return Err(Error::InvalidArgument("timeout must be positive".into()));
        }
        if id.value() == 99 {
            return Err(Error::InvalidArgument(
                "broadcast projector ID 99 cannot create a device handle".into(),
            ));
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
        let frame = Request::Firmware.frame(id)?;
        let firmware =
            vivitek_codec::decode_text(&transport::exchange(address, deadline, &frame).await?)?;
        Ok(Self {
            address,
            id,
            deadline,
            information: DeviceInformation {
                model: "DH4665Z-BK",
                firmware,
                projector_id: id.value(),
            },
            invalid: false,
        })
    }

    pub fn information(&self) -> Result<&DeviceInformation> {
        self.check_valid()?;
        Ok(&self.information)
    }

    pub async fn refresh_information(&mut self) -> Result<()> {
        let response = self.exchange(Request::Firmware).await?;
        self.information.firmware = vivitek_codec::decode_text(&response)?;
        self.invalid = false;
        Ok(())
    }

    pub async fn query_system_status(&mut self) -> Result<SystemStatus> {
        let response = self.exchange(Request::SystemStatus).await?;
        let value = vivitek_codec::decode_system_status(&response)?;
        self.invalid = false;
        Ok(value)
    }

    pub async fn query_brightness(&mut self) -> Result<u8> {
        self.query_percent(Request::Brightness, "brightness").await
    }

    pub async fn set_brightness(&mut self, value: u8) -> Result<CommandReceipt> {
        self.set(Request::SetBrightness(value)).await
    }

    pub async fn query_contrast(&mut self) -> Result<u8> {
        self.query_percent(Request::Contrast, "contrast").await
    }

    pub async fn set_contrast(&mut self, value: u8) -> Result<CommandReceipt> {
        self.set(Request::SetContrast(value)).await
    }

    pub async fn query_color_temperature(&mut self) -> Result<ColorTemperature> {
        let response = self.exchange(Request::ColorTemperature).await?;
        let value = vivitek_codec::decode_color_temperature(&response)?;
        self.invalid = false;
        Ok(value)
    }

    pub async fn set_color_temperature(
        &mut self,
        value: ColorTemperature,
    ) -> Result<CommandReceipt> {
        self.set(Request::SetColorTemperature(value)).await
    }

    pub async fn query_gamma(&mut self) -> Result<Gamma> {
        let response = self.exchange(Request::Gamma).await?;
        let value = vivitek_codec::decode_gamma(&response)?;
        self.invalid = false;
        Ok(value)
    }

    pub async fn set_gamma(&mut self, value: Gamma) -> Result<CommandReceipt> {
        self.set(Request::SetGamma(value)).await
    }

    pub async fn query_display_mode(&mut self) -> Result<DisplayMode> {
        let response = self.exchange(Request::DisplayMode).await?;
        let value = vivitek_codec::decode_display_mode(&response)?;
        self.invalid = false;
        Ok(value)
    }

    pub async fn set_display_mode(&mut self, value: DisplayMode) -> Result<CommandReceipt> {
        self.set(Request::SetDisplayMode(value)).await
    }

    pub async fn query_input(&mut self) -> Result<Input> {
        let response = self.exchange(Request::CurrentInput).await?;
        let value = vivitek_codec::decode_input(&response)?;
        self.invalid = false;
        Ok(value)
    }

    pub async fn select_input(&mut self, value: Input) -> Result<CommandReceipt> {
        self.set(Request::SelectInput(value)).await
    }

    pub async fn query_light_mode(&mut self) -> Result<LightMode> {
        let response = self.exchange(Request::LightMode).await?;
        let value = vivitek_codec::decode_light_mode(&response)?;
        self.invalid = false;
        Ok(value)
    }

    /// Select a light mode. Selecting `Custom` uses the percentage already
    /// stored by the projector; the vendor protocol does not document a command
    /// that changes the Custom Light percentage.
    pub async fn set_light_mode(&mut self, value: LightMode) -> Result<CommandReceipt> {
        self.set(Request::SetLightMode(value)).await
    }

    async fn query_percent(&mut self, request: Request, name: &str) -> Result<u8> {
        let response = self.exchange(request).await?;
        let value = vivitek_codec::decode_number(&response)?;
        if value > 100 {
            return Err(Error::MalformedResponse {
                reason: format!("Vivitek {name} response is outside 0..=100"),
            });
        }
        self.invalid = false;
        u8::try_from(value).map_err(|_| Error::MalformedResponse {
            reason: format!("Vivitek {name} response cannot be represented as u8"),
        })
    }

    async fn set(&mut self, request: Request) -> Result<CommandReceipt> {
        let response = self.exchange(request).await?;
        vivitek_codec::decode_ack(&response)?;
        self.invalid = false;
        Ok(CommandReceipt::new(CommandEvidence::Acknowledged))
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
        let frame = request.frame(self.id)?;
        self.invalid = true;
        transport::exchange(self.address, self.deadline, &frame).await
    }
}

impl DisplayBackend for VivitekProjector {
    async fn query_power_state(&mut self) -> Result<PowerState> {
        let response = self.exchange(Request::SystemStatus).await?;
        let state = vivitek_codec::decode_system_status(&response)?.power_state()?;
        self.invalid = false;
        Ok(state)
    }

    async fn set_power(&mut self, target: PowerTarget) -> Result<CommandReceipt> {
        self.set(Request::SetPower(target)).await
    }

    async fn close(&mut self) -> Result<()> {
        self.invalid = true;
        Ok(())
    }
}
