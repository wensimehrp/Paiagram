// SPDX-License-Identifier: MPL-2.0
#![doc = include_str!("../README.md")]

pub use ecow::EcoString;
pub use time::Time;

pub mod ast;
pub mod diagram;
pub mod display_settings;
pub mod ir;
pub mod time;
pub mod timetable;

use crate::ast::ObjectBody;
use crate::ir::ParseIrError;
pub use crate::ir::Root;

/// Parse a UTF-8 encoded Oudia format string slice to a [`Root`] intermediate representation.
pub fn parse_utf8(input: &str) -> Result<Root, ParseIrError> {
    let obj = ObjectBody::try_from(input)?;
    Root::try_from(obj.as_slice())
}

/// Parse a Shift-JIS encoded Oudia format string slice to a [`Root`] intermediate representation.
pub fn parse_shift_jis(input: &[u8]) -> Result<Root, ParseIrError> {
    let (utf8, _, _) = encoding_rs::SHIFT_JIS.decode(input);
    parse_utf8(&utf8)
}
