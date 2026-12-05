//! SVG and RAF have no parsed dimensions in V0.1.

use std::io::{Read, Seek};

use super::HeaderResult;
use crate::errors::BenchError;
use crate::reader::BoundedReader;

pub fn parse<R: Read + Seek>(
    _reader: &mut BoundedReader<R>,
) -> Result<HeaderResult, BenchError> {
    Ok(HeaderResult::empty())
}
