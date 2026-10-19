//! Runtime-independent power frames for the JVC D-ILA external-control protocol.
use crate::{Error, PowerState, PowerTarget, Result};

pub const POWER_ACK: [u8; 6] = [6, 0x89, 1, b'P', b'W', 10];
pub const QUERY_POWER: &[u8; 6] = b"?\x89\x01PW\n";

pub fn encode_power_target(target: PowerTarget) -> &'static [u8; 7] {
    match target {
        PowerTarget::On => b"!\x89\x01PW1\n",
        PowerTarget::Standby => b"!\x89\x01PW0\n",
    }
}

pub fn decode_power_response(reply: [u8; 7]) -> Result<PowerState> {
    if reply[..5] != *b"@\x89\x01PW" || reply[6] != b'\n' {
        return Err(Error::MalformedResponse {
            reason: "invalid power response frame".into(),
        });
    }
    match reply[5] {
        b'0' => Ok(PowerState::Standby),
        b'1' => Ok(PowerState::On),
        b'2' => Ok(PowerState::Cooling),
        b'4' => Ok(PowerState::Fault),
        // The vendor reference reserves 3; do not infer a warming state.
        value => Err(Error::UnknownProtocolValue {
            value: value.into(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_power_values_are_explicit() -> Result<()> {
        for (value, state) in [
            (b'0', PowerState::Standby),
            (b'1', PowerState::On),
            (b'2', PowerState::Cooling),
            (b'4', PowerState::Fault),
        ] {
            let mut reply = *b"@\x89\x01PW0\n";
            reply[5] = value;
            assert_eq!(decode_power_response(reply)?, state);
        }
        for value in [b'3', b'9', 0xff] {
            let mut reply = *b"@\x89\x01PW0\n";
            reply[5] = value;
            assert!(matches!(
                decode_power_response(reply),
                Err(Error::UnknownProtocolValue { .. })
            ));
        }
        Ok(())
    }
}
