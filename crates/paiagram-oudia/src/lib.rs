// SPDX-License-Identifier: MPL-2.0
#![doc = include_str!("../README.md")]
#![cfg_attr(docsrs, feature(doc_cfg))]

pub use ecow::EcoString;
pub use time::Time;

mod ast;
mod diagram;
mod display_settings;
mod ir;
mod time;
mod timetable;
pub mod versions;

pub use ast::*;
pub use diagram::*;
pub use display_settings::*;
pub use ir::*;
pub use time::*;
pub use timetable::*;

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
