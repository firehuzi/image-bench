//! Bounded reading and resource limits.
//!
//! Every parser must read through [`BoundedReader`]; no parser may open files
//! directly or allocate from unvalidated lengths.

pub mod bounded;
pub mod limits;

pub use bounded::BoundedReader;
pub use limits::Limits;
