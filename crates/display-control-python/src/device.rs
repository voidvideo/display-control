use crate::error::python_error;
use display_control::{
    jvc::{Catalog, Firmware, JvcProjector as RustProjector},
    CommandEvidence, DisplayBackend, PowerState, PowerTarget, Support,
};
use pyo3::{exceptions::PyValueError, prelude::*};
use std::sync::Arc;
use tokio::sync::Mutex;

/// A ready async display; use await JvcProjector.open(endpoint).
#[pyclass(name = "JvcProjector", module = "display_control._native")]
pub(crate) struct PythonProjector {
    device: Arc<Mutex<RustProjector>>,
}
#[pymethods]
impl PythonProjector {
    #[staticmethod]
    fn open<'py>(py: Python<'py>, address: String) -> PyResult<Bound<'py, PyAny>> {
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let projector = RustProjector::open(address).await.map_err(python_error)?;
            Ok(Self {
                device: Arc::new(Mutex::new(projector)),
            })
        })
    }
    fn information<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let device = self.device.clone();
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let guard = device.lock().await;
            let info = guard.information().map_err(python_error)?;
            Python::attach(|py| {
                let result = pyo3::types::PyDict::new(py);
                result.set_item("identity", info.identity())?;
                result.set_item(
                    "catalog",
                    match info.catalog() {
                        Catalog::Commands2015 => "commands2015",
                        Catalog::Commands2018 => "commands2018",
                        Catalog::Commands2024 => "commands2024",
                        Catalog::Commands2025 => "commands2025",
                        Catalog::Unknown => "unknown",
                    },
                )?;
                let (status, raw) = match info.firmware() {
                    Firmware::Available { raw } => ("available", Some(raw.as_str())),
                    Firmware::DeferredUntilPowerOn => ("deferred_until_power_on", None),
                };
                result.set_item("firmware_status", status)?;
                result.set_item("firmware_raw", raw)?;
                result.set_item(
                    "power_on_sequence_support",
                    match info.power_on_sequence_support() {
                        Support::Supported => "supported",
                        Support::Unsupported => "unsupported",
                        Support::Unknown => "unknown",
                    },
                )?;
                Ok(result.unbind())
            })
        })
    }
    fn refresh_information<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let device = self.device.clone();
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            device
                .lock()
                .await
                .refresh_information()
                .await
                .map_err(python_error)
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
