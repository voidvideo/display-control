//! Explicit connection choices; authentication is never probed or retried.
use crate::{Error, Result};
use sha2::{Digest, Sha256};
use std::net::SocketAddr;

/// Authentication bytes are deliberately excluded from Debug and serialization.
#[derive(Clone)]
pub struct Authentication(Vec<u8>);
impl Authentication {
    pub fn none() -> Self {
        Self(b"PJREQ".to_vec())
    }
    /// JVC 2021 LAN v1.1: plaintext ASCII password, NUL-padded to ten bytes.
    pub fn padded(password: &str) -> Result<Self> {
        if !(8..=10).contains(&password.len())
            || !password.bytes().all(|b| (0x20..=0x7e).contains(&b))
        {
            return Err(Error::InvalidArgument(
                "password must contain 8–10 printable ASCII characters".into(),
            ));
        }
        let mut bytes = b"PJREQ_".to_vec();
        bytes.extend_from_slice(password.as_bytes());
        bytes.resize(16, 0);
        Ok(Self(bytes))
    }
    /// JVC 2024 LAN specification: SHA-256(password + "JVCKWPJ"), lowercase hex.
    /// Passwords are 8–10 printable ASCII bytes. No implicit padding is added.
    pub fn sha256(password: &str) -> Result<Self> {
        if !(8..=10).contains(&password.len())
            || !password.bytes().all(|b| (0x21..=0x7e).contains(&b))
        {
            return Err(Error::InvalidArgument(
                "password must contain 8–10 printable non-space ASCII characters".into(),
            ));
        }
        let hash = Sha256::digest([password.as_bytes(), b"JVCKWPJ"].concat());
        Ok(Self(format!("PJREQ_{hash:x}").into_bytes()))
    }
    pub(super) fn bytes(&self) -> &[u8] {
        &self.0
    }
}
impl Default for Authentication {
    fn default() -> Self {
        Self::none()
    }
}

pub(super) enum Connection {
    Tcp {
        address: SocketAddr,
        authentication: Authentication,
    },
    #[cfg(feature = "serial")]
    Serial { port: String },
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn padded_password_rejects_invalid_inputs() {
        for password in ["short", "12345678901", "1234567\0", "1234567é", "1234567\n"] {
            assert!(Authentication::padded(password).is_err());
        }
    }
}
