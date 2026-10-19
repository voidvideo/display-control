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
    module.add(
        "DisplayControlError",
        module.py().get_type::<DisplayControlError>(),
    )?;
    Ok(())
}
