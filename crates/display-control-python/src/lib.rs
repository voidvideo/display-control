mod device;
mod error;
use device::PythonProjector;
use error::DisplayControlError;
// Python boundary. Protocol code belongs in the shared Rust implementation.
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
    module.add_function(wrap_pyfunction!(discover_jvc, module)?)?;
    module.add_function(wrap_pyfunction!(serial_ports, module)?)?;
    module.add(
        "DisplayControlError",
        module.py().get_type::<DisplayControlError>(),
    )?;
    Ok(())
}

fn json_value(value: &impl serde::Serialize) -> PyResult<Py<PyAny>> {
    let text = serde_json::to_string(value)
        .map_err(|e| pyo3::exceptions::PyValueError::new_err(e.to_string()))?;
    Python::attach(|py| Ok(py.import("json")?.call_method1("loads", (text,))?.unbind()))
}
#[pyfunction]
fn serial_ports() -> PyResult<Py<PyAny>> {
    json_value(&display_control::jvc::serial::serial_ports().map_err(error::python_error)?)
}
#[pyfunction]
#[pyo3(signature = (local_address, seconds=3.0))]
fn discover_jvc<'py>(
    py: Python<'py>,
    local_address: String,
    seconds: f64,
) -> PyResult<Bound<'py, PyAny>> {
    let address = local_address
        .parse::<std::net::Ipv4Addr>()
        .map_err(|e| pyo3::exceptions::PyValueError::new_err(e.to_string()))?;
    let window = std::time::Duration::try_from_secs_f64(seconds)
        .map_err(|e| pyo3::exceptions::PyValueError::new_err(e.to_string()))?;
    pyo3_async_runtimes::tokio::future_into_py(py, async move {
        json_value(
            &display_control::jvc::discovery::discover(address, window)
                .await
                .map_err(error::python_error)?,
        )
    })
}
