//! Stable serde output models shared with the CLI.
//!
//! Field presence follows SPEC §7.1, §8.4, §9.2, §9.5 and §9.6: fields that
//! are defined as "absent means omitted" are skipped when `None`; fields that
//! are defined as nullable are always serialized.

pub mod envelope;
pub mod identify;
pub mod meta;

pub use envelope::{Envelope, Issue, Status, SCHEMA_VERSION};
pub use identify::{IdentifyData, IdentifyItem};
pub use meta::{
    CameraOutput, ExifOutput, ExposureOutput, GpsOutput, MetaData, MetaItem, MetadataOutput,
    PresenceOutput, TextOutput,
};
