//! Runtime-independent commands for the Vivitek D4000 laser protocol.

use crate::{Error, PowerState, PowerTarget, Result};
use serde::{Deserialize, Serialize};

/// Projector address used by Vivitek native commands.
///
/// Values 0 through 98 identify one projector. Value 99 broadcasts a command.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectorId(u8);

impl ProjectorId {
    pub fn new(value: u8) -> Result<Self> {
        if value <= 99 {
            Ok(Self(value))
        } else {
            Err(Error::InvalidArgument(
                "Vivitek projector ID must be in 0..=99".into(),
            ))
        }
    }

    pub const fn value(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemStatus {
    Reset,
    Standby,
    Operation,
    Cooling,
}

impl SystemStatus {
    pub fn power_state(self) -> Result<PowerState> {
        match self {
            Self::Standby => Ok(PowerState::Standby),
            Self::Operation => Ok(PowerState::On),
            Self::Cooling => Ok(PowerState::Cooling),
            Self::Reset => Err(Error::UnknownProtocolValue { value: 0 }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorTemperature {
    Warm,
    Normal,
    Cold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gamma {
    Gamma18,
    Gamma20,
    Gamma22,
    Gamma24,
    BlackAndWhite,
    Linear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DisplayMode {
    Presentation,
    Bright,
    Game,
    Movie,
    Vivid,
    Tv,
    Srgb,
    DicomSimulation,
    User,
    User2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Input {
    Rgb,
    Dvi,
    Video,
    Hdmi1,
    Bnc,
    Hdmi2,
    Hdmi3Mhl,
    HdBaseT,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LightMode {
    Normal,
    Eco,
    EcoPlus,
    Dimming,
    ExtremeDimming,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    Firmware,
    SystemStatus,
    SetPower(PowerTarget),
    Brightness,
    SetBrightness(u8),
    Contrast,
    SetContrast(u8),
    ColorTemperature,
    SetColorTemperature(ColorTemperature),
    Gamma,
    SetGamma(Gamma),
    DisplayMode,
    SetDisplayMode(DisplayMode),
    CurrentInput,
    SelectInput(Input),
    LightMode,
    SetLightMode(LightMode),
}

impl Request {
    pub fn frame(self, id: ProjectorId) -> Result<Vec<u8>> {
        let body = match self {
            Self::Firmware => "G0008".into(),
            Self::SystemStatus => "G0007".into(),
            Self::SetPower(PowerTarget::On) => "S0001".into(),
            Self::SetPower(PowerTarget::Standby) => "S0002".into(),
            Self::Brightness => "G0101".into(),
            Self::SetBrightness(value) => {
                validate_percent("brightness", value)?;
                format!("S0101{value}")
            }
            Self::Contrast => "G0102".into(),
            Self::SetContrast(value) => {
                validate_percent("contrast", value)?;
                format!("S0102{value}")
            }
            Self::ColorTemperature => "G0106".into(),
            Self::SetColorTemperature(value) => format!("S0106{}", color_temperature(value)),
            Self::Gamma => "G0107".into(),
            Self::SetGamma(value) => format!("S0107{}", gamma(value)),
            Self::DisplayMode => "G0108".into(),
            Self::SetDisplayMode(value) => format!("S0108{}", display_mode(value)),
            Self::CurrentInput => "G0220".into(),
            Self::SelectInput(value) => format!("S02{}", input(value)),
            // The vendor table names this command 0319. Its adjacent hexadecimal
            // rendering says 0318, which conflicts with the ASCII command column.
            Self::LightMode => "G0319".into(),
            Self::SetLightMode(value) => format!("S0319{}", light_mode(value)),
        };
        Ok(format!("V{:02}{body}\r", id.value()).into_bytes())
    }
}

fn validate_percent(name: &str, value: u8) -> Result<()> {
    if value <= 100 {
        Ok(())
    } else {
        Err(Error::InvalidArgument(format!(
            "Vivitek {name} must be in 0..=100"
        )))
    }
}

const fn color_temperature(value: ColorTemperature) -> u8 {
    match value {
        ColorTemperature::Warm => 0,
        ColorTemperature::Normal => 1,
        ColorTemperature::Cold => 2,
    }
}

const fn gamma(value: Gamma) -> u8 {
    match value {
        Gamma::Gamma18 => 0,
        Gamma::Gamma20 => 1,
        Gamma::Gamma22 => 2,
        Gamma::Gamma24 => 3,
        Gamma::BlackAndWhite => 4,
        Gamma::Linear => 5,
    }
}

const fn display_mode(value: DisplayMode) -> u8 {
    match value {
        DisplayMode::Presentation => 0,
        DisplayMode::Bright => 1,
        DisplayMode::Game => 2,
        DisplayMode::Movie => 3,
        DisplayMode::Vivid => 4,
        DisplayMode::Tv => 5,
        DisplayMode::Srgb => 6,
        DisplayMode::DicomSimulation => 8,
        DisplayMode::User => 9,
        DisplayMode::User2 => 10,
    }
}

const fn input(value: Input) -> &'static str {
    match value {
        Input::Rgb => "01",
        Input::Dvi => "03",
        Input::Video => "04",
        Input::Hdmi1 => "06",
        Input::Bnc => "07",
        Input::Hdmi2 => "09",
        Input::Hdmi3Mhl => "12",
        Input::HdBaseT => "15",
    }
}

const fn light_mode(value: LightMode) -> u8 {
    match value {
        LightMode::Normal => 0,
        LightMode::Eco => 1,
        LightMode::EcoPlus => 2,
        LightMode::Dimming => 3,
        LightMode::ExtremeDimming => 4,
        LightMode::Custom => 5,
    }
}

pub fn decode_ack(reply: &[u8]) -> Result<()> {
    match reply {
        b"P" => Ok(()),
        b"F" => Err(Error::DeviceRejected { code: "F".into() }),
        _ => Err(malformed("expected P or F acknowledgment")),
    }
}

pub fn decode_text(reply: &[u8]) -> Result<String> {
    let value = value(reply)?;
    String::from_utf8(value.to_vec()).map_err(|_| malformed("response is not UTF-8"))
}

/// Decode a firmware-version response.
///
/// The D4000 manual specifies the usual `P<value>` reply, while firmware
/// `LX186-L95VV-P01` on a physical DH4665Z-BK/DH4661Z platform returns the
/// version as bare ASCII. Accept both forms for this command only.
pub fn decode_firmware(reply: &[u8]) -> Result<String> {
    let value = match reply.split_first() {
        Some((&b'P', value)) if !value.is_empty() => value,
        Some((&b'F', _)) => return Err(Error::DeviceRejected { code: "F".into() }),
        Some(_) => reply,
        None => return Err(malformed("firmware response is empty")),
    };
    if !value
        .iter()
        .all(|byte| byte.is_ascii_graphic() || *byte == b' ')
    {
        return Err(malformed("firmware response is not printable ASCII"));
    }
    String::from_utf8(value.to_vec()).map_err(|_| malformed("firmware response is not UTF-8"))
}

pub fn decode_number(reply: &[u8]) -> Result<u32> {
    let value = value(reply)?;
    let text =
        std::str::from_utf8(value).map_err(|_| malformed("numeric response is not ASCII"))?;
    text.parse()
        .map_err(|_| malformed("numeric response is not an unsigned integer"))
}

pub fn decode_system_status(reply: &[u8]) -> Result<SystemStatus> {
    match decode_number(reply)? {
        0 => Ok(SystemStatus::Reset),
        1 => Ok(SystemStatus::Standby),
        2 => Ok(SystemStatus::Operation),
        3 => Ok(SystemStatus::Cooling),
        value => Err(Error::UnknownProtocolValue { value }),
    }
}

pub fn decode_color_temperature(reply: &[u8]) -> Result<ColorTemperature> {
    match decode_number(reply)? {
        0 => Ok(ColorTemperature::Warm),
        1 => Ok(ColorTemperature::Normal),
        2 => Ok(ColorTemperature::Cold),
        value => Err(Error::UnknownProtocolValue { value }),
    }
}

pub fn decode_gamma(reply: &[u8]) -> Result<Gamma> {
    match decode_number(reply)? {
        0 => Ok(Gamma::Gamma18),
        1 => Ok(Gamma::Gamma20),
        2 => Ok(Gamma::Gamma22),
        3 => Ok(Gamma::Gamma24),
        4 => Ok(Gamma::BlackAndWhite),
        5 => Ok(Gamma::Linear),
        value => Err(Error::UnknownProtocolValue { value }),
    }
}

pub fn decode_display_mode(reply: &[u8]) -> Result<DisplayMode> {
    match decode_number(reply)? {
        0 => Ok(DisplayMode::Presentation),
        1 => Ok(DisplayMode::Bright),
        2 => Ok(DisplayMode::Game),
        3 => Ok(DisplayMode::Movie),
        4 => Ok(DisplayMode::Vivid),
        5 => Ok(DisplayMode::Tv),
        6 => Ok(DisplayMode::Srgb),
        8 => Ok(DisplayMode::DicomSimulation),
        9 => Ok(DisplayMode::User),
        10 => Ok(DisplayMode::User2),
        value => Err(Error::UnknownProtocolValue { value }),
    }
}

pub fn decode_input(reply: &[u8]) -> Result<Input> {
    match decode_number(reply)? {
        1 => Ok(Input::Rgb),
        3 => Ok(Input::Dvi),
        4 => Ok(Input::Video),
        6 => Ok(Input::Hdmi1),
        7 => Ok(Input::Bnc),
        9 => Ok(Input::Hdmi2),
        12 => Ok(Input::Hdmi3Mhl),
        15 => Ok(Input::HdBaseT),
        value => Err(Error::UnknownProtocolValue { value }),
    }
}

pub fn decode_light_mode(reply: &[u8]) -> Result<LightMode> {
    match decode_number(reply)? {
        0 => Ok(LightMode::Normal),
        1 => Ok(LightMode::Eco),
        2 => Ok(LightMode::EcoPlus),
        3 => Ok(LightMode::Dimming),
        4 => Ok(LightMode::ExtremeDimming),
        5 => Ok(LightMode::Custom),
        value => Err(Error::UnknownProtocolValue { value }),
    }
}

fn value(reply: &[u8]) -> Result<&[u8]> {
    match reply.split_first() {
        Some((&b'P', value)) if !value.is_empty() => Ok(value),
        Some((&b'F', _)) => Err(Error::DeviceRejected { code: "F".into() }),
        _ => Err(malformed("expected P followed by a value")),
    }
}

fn malformed(reason: &str) -> Error {
    Error::MalformedResponse {
        reason: reason.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_match_the_vendor_ascii_table() -> Result<()> {
        let id = ProjectorId::new(0)?;
        assert_eq!(Request::Firmware.frame(id)?, b"V00G0008\r");
        assert_eq!(Request::SetPower(PowerTarget::On).frame(id)?, b"V00S0001\r");
        assert_eq!(Request::SetBrightness(40).frame(id)?, b"V00S010140\r");
        assert_eq!(
            Request::SetDisplayMode(DisplayMode::Srgb).frame(id)?,
            b"V00S01086\r"
        );
        assert_eq!(
            Request::SetLightMode(LightMode::Custom).frame(id)?,
            b"V00S03195\r"
        );
        assert!(matches!(
            Request::SetContrast(101).frame(id),
            Err(Error::InvalidArgument(_))
        ));
        Ok(())
    }

    #[test]
    fn response_values_are_explicit() -> Result<()> {
        assert_eq!(decode_system_status(b"P2")?, SystemStatus::Operation);
        assert_eq!(decode_display_mode(b"P10")?, DisplayMode::User2);
        assert_eq!(decode_input(b"P12")?, Input::Hdmi3Mhl);
        assert_eq!(decode_light_mode(b"P5")?, LightMode::Custom);
        assert!(matches!(
            decode_light_mode(b"P6"),
            Err(Error::UnknownProtocolValue { value: 6 })
        ));
        assert!(matches!(
            decode_number(b"F"),
            Err(Error::DeviceRejected { .. })
        ));
        Ok(())
    }

    #[test]
    fn firmware_accepts_documented_and_hardware_observed_replies() -> Result<()> {
        assert_eq!(decode_firmware(b"P1.2.3")?, "1.2.3");
        assert_eq!(decode_firmware(b"LX186-L95VV-P01 ")?, "LX186-L95VV-P01 ");
        assert!(matches!(
            decode_firmware(b"F"),
            Err(Error::DeviceRejected { .. })
        ));
        assert!(matches!(
            decode_firmware(b"LX186\0"),
            Err(Error::MalformedResponse { .. })
        ));
        Ok(())
    }
}
