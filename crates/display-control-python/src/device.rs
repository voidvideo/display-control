use crate::error::python_error;
use display_control::{
    jvc::{Authentication, Catalog, Firmware, JvcProjector as RustProjector, SettingValue},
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
    #[pyo3(signature = (address, *, password=None, authentication=None))]
    fn open<'py>(
        py: Python<'py>,
        address: String,
        password: Option<String>,
        authentication: Option<&str>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let authentication = match (password, authentication) {
            (Some(value), None | Some("sha256")) => {
                Authentication::sha256(&value).map_err(python_error)?
            }
            (Some(value), Some("padded")) => {
                Authentication::padded(&value).map_err(python_error)?
            }
            (None, None | Some("none")) => Authentication::none(),
            _ => {
                return Err(PyValueError::new_err(
                    "use sha256 or padded with a password, or none without a password",
                ))
            }
        };
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let projector = RustProjector::open_authenticated(
                address,
                authentication,
                std::time::Duration::from_secs(5),
            )
            .await
            .map_err(python_error)?;
            Ok(Self {
                device: Arc::new(Mutex::new(projector)),
            })
        })
    }

    #[staticmethod]
    fn open_serial<'py>(py: Python<'py>, port: String) -> PyResult<Bound<'py, PyAny>> {
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let projector = RustProjector::open_serial(port, std::time::Duration::from_secs(5))
                .await
                .map_err(python_error)?;
            Ok(Self {
                device: Arc::new(Mutex::new(projector)),
            })
        })
    }
    fn commands<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let device = self.device.clone();
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let value = device.lock().await.commands().map_err(python_error)?;
            super::json_value(&value)
        })
    }
    fn query_setting<'py>(&self, py: Python<'py>, setting: String) -> PyResult<Bound<'py, PyAny>> {
        let device = self.device.clone();
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let value = device
                .lock()
                .await
                .query_setting(&setting)
                .await
                .map_err(python_error)?;
            super::json_value(&value)
        })
    }
    #[pyo3(signature = (setting, value, *, verify=false))]
    fn set_setting<'py>(
        &self,
        py: Python<'py>,
        setting: String,
        value: &Bound<'py, PyAny>,
        verify: bool,
    ) -> PyResult<Bound<'py, PyAny>> {
        let value = if value.is_instance_of::<pyo3::types::PyBool>() {
            return Err(PyValueError::new_err(
                "use an explicit choice, not a boolean",
            ));
        } else if let Ok(number) = value.extract::<i16>() {
            SettingValue::Number(number)
        } else if let Ok(choice) = value.extract::<String>() {
            SettingValue::Choice(choice)
        } else {
            return Err(PyValueError::new_err(
                "value must be a choice string or signed 16-bit integer",
            ));
        };
        let device = self.device.clone();
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let mut device = device.lock().await;
            let receipt = if verify {
                device.set_setting_verified(&setting, value).await
            } else {
                device.set_setting(&setting, value).await
            }
            .map_err(python_error)?;
            super::json_value(&receipt)
        })
    }

    fn send_remote_code<'py>(&self, py: Python<'py>, code: u16) -> PyResult<Bound<'py, PyAny>> {
        let device = self.device.clone();
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            super::json_value(
                &device
                    .lock()
                    .await
                    .send_remote_code(code)
                    .await
                    .map_err(python_error)?,
            )
        })
    }
    fn query_gamma<'py>(&self, py: Python<'py>, channel: &str) -> PyResult<Bound<'py, PyAny>> {
        let channel = gamma_channel(channel)?;
        let device = self.device.clone();
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            Ok(device
                .lock()
                .await
                .query_gamma(channel)
                .await
                .map_err(python_error)?
                .to_vec())
        })
    }
    fn set_gamma<'py>(
        &self,
        py: Python<'py>,
        channel: &str,
        values: Vec<u16>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = gamma_channel(channel)?;
        let table: [u16; 256] = values
            .try_into()
            .map_err(|_| PyValueError::new_err("gamma requires exactly 256 entries"))?;
        let device = self.device.clone();
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            super::json_value(
                &device
                    .lock()
                    .await
                    .set_gamma(channel, &table)
                    .await
                    .map_err(python_error)?,
            )
        })
    }
    fn query_alignment<'py>(&self, py: Python<'py>, channel: &str) -> PyResult<Bound<'py, PyAny>> {
        let channel = alignment_channel(channel)?;
        let device = self.device.clone();
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            Ok(device
                .lock()
                .await
                .query_alignment(channel)
                .await
                .map_err(python_error)?
                .to_vec())
        })
    }
    fn set_alignment<'py>(
        &self,
        py: Python<'py>,
        channel: &str,
        values: Vec<u8>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = alignment_channel(channel)?;
        let block: [u8; 256] = values
            .try_into()
            .map_err(|_| PyValueError::new_err("alignment requires exactly 256 bytes"))?;
        let device = self.device.clone();
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            super::json_value(
                &device
                    .lock()
                    .await
                    .set_alignment(channel, &block)
                    .await
                    .map_err(python_error)?,
            )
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
                        Catalog::Commands2021 => "commands2021",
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

fn gamma_channel(value: &str) -> PyResult<display_control::jvc::GammaChannel> {
    use display_control::jvc::GammaChannel;
    match value {
        "red" => Ok(GammaChannel::Red),
        "green" => Ok(GammaChannel::Green),
        "blue" => Ok(GammaChannel::Blue),
        _ => Err(PyValueError::new_err(
            "gamma channel must be red, green or blue",
        )),
    }
}
fn alignment_channel(value: &str) -> PyResult<display_control::jvc::AlignmentChannel> {
    use display_control::jvc::AlignmentChannel;
    match value {
        "red" => Ok(AlignmentChannel::Red),
        "blue" => Ok(AlignmentChannel::Blue),
        _ => Err(PyValueError::new_err(
            "alignment channel must be red or blue",
        )),
    }
}
