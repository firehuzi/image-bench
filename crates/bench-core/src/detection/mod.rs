//! Magic-number and container detection.

pub mod format;
pub mod magic;

pub use format::{Confidence, Detection, Format};
pub use magic::detect;
