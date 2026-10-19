//! Public Rust entry point for display-control.
//!
//! JVC power control is available with the `tcp` feature.
//!
//! ```
//! use display_control::{backend_catalog, BackendStatus};
//! assert_eq!(backend_catalog()[0].status, BackendStatus::Implemented);
//! ```

pub use display_control_core::*;

/// Known development targets; not a list of discovered or supported devices.
pub fn backend_catalog() -> &'static [BackendInfo] {
    &[BackendInfo {
        id: "jvc",
        label: "JVC D-ILA",
        status: BackendStatus::Implemented,
    }]
}

#[cfg(feature = "tcp")]
pub mod jvc;
