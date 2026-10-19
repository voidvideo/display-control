//! Python boundary. Protocol code belongs in the shared Rust implementation.
use display_control::BackendStatus;
use pyo3::prelude::*;

#[pyfunction]
fn backend_catalog() -> Vec<(&'static str, &'static str, &'static str)> {
    display_control::backend_catalog()
        .iter()
        .map(|backend| {
            let status = match backend.status {
                BackendStatus::Planned => "planned",
                BackendStatus::Implemented => "implemented",
            };
            (backend.id, backend.label, status)
        })
        .collect()
}

#[pymodule]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("__version__", env!("CARGO_PKG_VERSION"))?;
    module.add_function(wrap_pyfunction!(backend_catalog, module)?)?;
    module.add_class::<PythonProjector>()?;
    module.add(
        "DisplayControlError",
        module.py().get_type::<DisplayControlError>(),
    )?;
    Ok(())
}

use display_control::{
    jvc::JvcProjector as RustProjector, CommandEvidence, DisplayBackend, Error, PowerState,
    PowerTarget, Transmission,
};
use pyo3::exceptions::{PyException, PyValueError};
use std::sync::Arc;
use tokio::sync::Mutex;
pyo3::create_exception!(_native, DisplayControlError, PyException);

fn python_error(error: Error) -> PyErr {
    let (kind, transmission) = match &error {
        Error::InvalidArgument(_) => ("invalid_argument", None),
        Error::UnsupportedOperation(_) => ("unsupported_operation", None),
        Error::UnsupportedTransport(_) => ("unsupported_transport", None),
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

/// Async JVC power control. Construction performs no network I/O.
#[pyclass(name = "JvcProjector", module = "display_control._native")]
struct PythonProjector {
    device: Arc<Mutex<RustProjector>>,
}
#[pymethods]
impl PythonProjector {
    #[new]
    fn new(address: &str) -> PyResult<Self> {
        let address = address
            .parse()
            .map_err(|_| PyValueError::new_err("address must be numeric IP:port"))?;
        Ok(Self {
            device: Arc::new(Mutex::new(RustProjector::new(address))),
        })
    }
    fn query_power_state<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let device = self.device.clone();
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let state = device
                .lock()
                .await
                .query_power_state()
                .await
                .map_err(python_error)?;
            Ok(match state {
                PowerState::Standby => "standby",
                PowerState::On => "on",
                PowerState::Warming => "warming",
                PowerState::Cooling => "cooling",
                PowerState::Fault => "fault",
            })
        })
    }
    fn set_power<'py>(&self, py: Python<'py>, target: &str) -> PyResult<Bound<'py, PyAny>> {
        let target = match target {
            "on" => PowerTarget::On,
            "standby" => PowerTarget::Standby,
            _ => return Err(PyValueError::new_err("target must be on or standby")),
        };
        let device = self.device.clone();
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let receipt = device
                .lock()
                .await
                .set_power(target)
                .await
                .map_err(python_error)?;
            Ok(match receipt.evidence() {
                CommandEvidence::Sent => "sent",
                CommandEvidence::Acknowledged => "acknowledged",
                CommandEvidence::Confirmed => "confirmed",
            })
        })
    }
    fn close<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let device = self.device.clone();
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            device.lock().await.close().await.map_err(python_error)
        })
    }
}
