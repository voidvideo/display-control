use display_control::{Error, Transmission};
use pyo3::{exceptions::PyException, prelude::*};
pyo3::create_exception!(_native, DisplayControlError, PyException);
pub(crate) fn python_error(error: Error) -> PyErr {
    let (kind, transmission) = match &error {
        Error::InvalidArgument(_) => ("invalid_argument", None),
        Error::UnsupportedOperation(_) => ("unsupported_operation", None),
        Error::UnsupportedTransport(_) => ("unsupported_transport", None),
        Error::DeviceUnavailable => ("device_unavailable", None),
        Error::VerificationFailed { .. } => ("verification_failed", None),
        Error::Authentication => ("authentication", None),
        Error::DeviceRejected { .. } => ("device_rejected", None),
        Error::Timeout { transmission } => ("timeout", Some(*transmission)),
        Error::Transport { transmission, .. } => ("transport", Some(*transmission)),
        Error::MalformedResponse { .. } => ("malformed_response", None),
        Error::UnknownProtocolValue { .. } => ("unknown_protocol_value", None),
        Error::InvalidSession => ("invalid_session", None),
    };
    let transmission = transmission.map(|value| match value {
        Transmission::NotAttempted => "not_attempted",
        Transmission::MayHaveOccurred => "may_have_occurred",
        Transmission::Completed => "completed",
    });
    Python::attach(|py| {
        let err = DisplayControlError::new_err(error.to_string());
        if let Err(attribute_error) = err
            .value(py)
            .setattr("kind", kind)
            .and_then(|()| err.value(py).setattr("transmission", transmission))
        {
            return attribute_error;
        }
        err
    })
}
