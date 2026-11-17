//! Runtime-independent display contracts. No device backend is implemented yet.
//!
//! Requests and observations are different types:
//! ```compile_fail
//! use display_control_core::{PowerState, PowerTarget};
//! let target: PowerTarget = PowerState::Warming;
//! ```
//! Identifiers cannot be interchanged:
//! ```compile_fail
//! use display_control_core::{InputId, PictureModeId};
//! let input = InputId::new("jvc:x30:hdmi1").unwrap();
//! let mode: PictureModeId = input;
//! ```

mod backend;
mod error;
mod id;
mod model;

pub use backend::DisplayBackend;
pub use error::{Error, Result, Transmission};
pub use id::{InputId, LensMemoryId, PictureModeId};
pub use model::*;

pub mod jvc_codec;
pub mod vivitek_codec;
