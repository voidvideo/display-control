//! Acquired metadata and documented catalog differences, independent of sockets.
use crate::{jvc_codec::decode_power_response, Error, PowerState, Result, Support};
use serde::Serialize;

/// Source catalog, not a caller-selected retail model or negotiated API version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Catalog {
    Commands2015,
    Commands2018,
    Commands2021,
    Commands2024,
    Commands2025,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Firmware {
    Available {
        raw: String,
    },
    /// No firmware request was sent because the projector was not on.
    DeferredUntilPowerOn,
}

/// Snapshot acquired by open/refresh. Never a cache of live power state.
#[derive(Debug, Clone, Serialize)]
pub struct DeviceInformation {
    identity: String,
    catalog: Catalog,
    firmware: Firmware,
}
impl DeviceInformation {
    pub(super) fn new(identity: String, firmware: Firmware) -> Self {
        let catalog = match identity.as_str() {
            "ILAFPJ -- XHP1" | "ILAFPJ -- XHP2" | "ILAFPJ -- XHP3" => Catalog::Commands2015,
            "ILAFPJ -- A2B1" | "ILAFPJ -- A2B2" | "ILAFPJ -- A2B3" | "ILAFPJ -- B2A1"
            | "ILAFPJ -- B2A2" | "ILAFPJ -- B2A3" => Catalog::Commands2018,
            "ILAFPJ -- B5A1" | "ILAFPJ -- B5A2" | "ILAFPJ -- B5A3" | "ILAFPJ -- B5B1" => {
                Catalog::Commands2021
            }
            "ILAFPJ -- D8A1" | "ILAFPJ -- D8A2" => Catalog::Commands2024,
            "ILAFPJ -- B8A1" | "ILAFPJ -- B8A2" => Catalog::Commands2025,
            _ => Catalog::Unknown,
        };
        Self {
            identity,
            catalog,
            firmware,
        }
    }
    pub fn identity(&self) -> &str {
        &self.identity
    }
    pub fn catalog(&self) -> Catalog {
        self.catalog
    }
    pub fn firmware(&self) -> &Firmware {
        &self.firmware
    }
    /// Evidence for interpreting power value 3 as the power-on sequence.
    pub fn power_on_sequence_support(&self) -> Support {
        match self.catalog {
            Catalog::Commands2015 | Catalog::Commands2018 | Catalog::Commands2021 => {
                Support::Unsupported
            }
            Catalog::Commands2024 | Catalog::Commands2025 => Support::Supported,
            Catalog::Unknown => Support::Unknown,
        }
    }
    pub(super) fn decode_power(&self, payload: &[u8]) -> Result<PowerState> {
        if payload.len() != 1 {
            return Err(Error::MalformedResponse {
                reason: "power response must contain one byte".into(),
            });
        }
        if payload[0] == b'3' && self.power_on_sequence_support() == Support::Supported {
            return Ok(PowerState::Warming);
        }
        decode_power_response([b'@', 0x89, 1, b'P', b'W', payload[0], b'\n'])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_identity_controls_only_documented_semantics() -> Result<()> {
        for identity in ["ILAFPJ -- B8A1", "ILAFPJ -- D8A2"] {
            let info = DeviceInformation::new(identity.into(), Firmware::DeferredUntilPowerOn);
            assert_eq!(info.decode_power(b"3")?, PowerState::Warming);
        }
        for identity in ["ILAFPJ -- XHP3", "FUTURE FAMILY", "PREFIX ILAFPJ -- B8A1"] {
            let info = DeviceInformation::new(identity.into(), Firmware::DeferredUntilPowerOn);
            assert!(matches!(
                info.decode_power(b"3"),
                Err(Error::UnknownProtocolValue { value: 51 })
            ));
            assert_eq!(info.decode_power(b"1")?, PowerState::On);
        }
        Ok(())
    }
}
