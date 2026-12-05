//! Image Bench core: format detection and read-only metadata parsing.
//!
//! Phase 0 scaffold. The parsing modules are implemented in Phase 1-2
//! according to `docs/SPEC_V0.1.md`.

pub mod detection;
pub mod errors;
pub mod headers;
pub mod metadata;
pub mod models;
pub mod reader;

pub use errors::BenchError;

/// Version of the core crate, inherited from the workspace.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
