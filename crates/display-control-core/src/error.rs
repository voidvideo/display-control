use serde::Serialize;

/// What is known about transmission when an exchange fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Transmission {
    NotAttempted,
    MayHaveOccurred,
    Completed,
}

/// Failures preserve their category and, for transport errors, original cause.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid argument: {0}")]
    InvalidArgument(String),
    #[error("unsupported operation: {0}")]
    UnsupportedOperation(String),
    #[error("unsupported transport: {0}")]
    UnsupportedTransport(String),
    #[error("device is busy or unavailable")]
    DeviceUnavailable,
    #[error("setting {setting} was acknowledged but readback differs: expected {expected}, observed {observed}")]
    VerificationFailed {
        setting: String,
        expected: String,
        observed: String,
    },
    #[error("authentication rejected")]
    Authentication,
    #[error("device rejected command: {code}")]
    DeviceRejected { code: String },
    #[error("exchange timed out ({transmission:?})")]
    Timeout { transmission: Transmission },
    #[error("transport failed ({transmission:?}): {source}")]
    Transport {
        transmission: Transmission,
        #[source]
        source: std::io::Error,
    },
    #[error("malformed response: {reason}")]
    MalformedResponse { reason: String },
    #[error("unknown protocol value: {value}")]
    UnknownProtocolValue { value: u32 },
    #[error("session is invalid; close it and explicitly establish a new session")]
    InvalidSession,
}

pub type Result<T> = std::result::Result<T, Error>;
