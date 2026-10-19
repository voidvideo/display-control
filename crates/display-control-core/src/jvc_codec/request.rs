use super::{encode_power_target, QUERY_POWER};
use crate::{Error, PowerTarget, Result};

/// Operations understood by the current codec. Identification is read-only.
pub enum Request {
    Power,
    SetPower(PowerTarget),
    Identity,
    Firmware,
    Binary {
        code: [u8; 2],
        payload: Option<Vec<u8>>,
        length: usize,
    },
    Command {
        code: [u8; 2],
        parameter: Vec<u8>,
        data: Option<Vec<u8>>,
        limit: usize,
    },
}
impl Request {
    pub fn frame(&self) -> Vec<u8> {
        match self {
            Self::Power => QUERY_POWER.to_vec(),
            Self::SetPower(target) => encode_power_target(*target).to_vec(),
            Self::Identity => b"?\x89\x01MD\n".to_vec(),
            Self::Firmware => b"?\x89\x01IFSV\n".to_vec(),
            Self::Binary { code, payload, .. } => vec![
                if payload.is_some() { b'!' } else { b'?' },
                0x89,
                1,
                code[0],
                code[1],
                b'\n',
            ],
            Self::Command {
                code,
                parameter,
                data,
                ..
            } => {
                let mut bytes = vec![if data.is_some() { b'!' } else { b'?' }, 0x89, 1];
                bytes.extend_from_slice(code);
                bytes.extend_from_slice(parameter);
                if let Some(data) = data {
                    bytes.extend_from_slice(data);
                }
                bytes.push(b'\n');
                bytes
            }
        }
    }
    pub fn code(&self) -> [u8; 2] {
        match self {
            Self::Power | Self::SetPower(_) => *b"PW",
            Self::Identity => *b"MD",
            Self::Firmware => *b"IF",
            Self::Command { code, .. } | Self::Binary { code, .. } => *code,
        }
    }
    pub fn response_limit(&self) -> Option<usize> {
        match self {
            Self::SetPower(_) | Self::Binary { .. } => None,
            Self::Power => Some(1),
            Self::Identity => Some(64),
            Self::Firmware => Some(6),
            Self::Command { data, limit, .. } => {
                if data.is_some() {
                    None
                } else {
                    Some(*limit)
                }
            }
        }
    }
}

pub fn decode_identity(payload: &[u8]) -> Result<String> {
    decode_ascii(payload, "identity")
}
pub fn decode_firmware(payload: &[u8]) -> Result<String> {
    if payload.len() != 6 {
        return Err(Error::MalformedResponse {
            reason: "firmware must contain six ASCII bytes".into(),
        });
    }
    decode_ascii(payload, "firmware")
}
fn decode_ascii(payload: &[u8], field: &str) -> Result<String> {
    if payload.is_empty() || !payload.iter().all(|byte| (0x20..=0x7e).contains(byte)) {
        return Err(Error::MalformedResponse {
            reason: format!("invalid {field} ASCII payload"),
        });
    }
    String::from_utf8(payload.to_vec()).map_err(|_| Error::MalformedResponse {
        reason: format!("invalid {field}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn metadata_preserves_raw_values_and_rejects_invalid_payloads() -> Result<()> {
        assert_eq!(decode_identity(b"FUTURE FAMILY")?, "FUTURE FAMILY");
        assert_eq!(decode_firmware(b"1234  ")?, "1234  ");
        assert!(decode_identity(b"").is_err());
        assert!(decode_identity(b"bad\x01id").is_err());
        assert!(decode_firmware(b"12345").is_err());
        assert!(decode_firmware(b"1234567").is_err());
        Ok(())
    }
}
