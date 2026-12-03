// SPDX-License-Identifier: MPL-2.0
#![doc = include_str!("../README.md")]

pub use encoding_rs::SHIFT_JIS;
pub use smallvec;
pub use time::Time;

pub mod ast;
pub mod ir;
pub mod time;
pub mod timetable;

pub use petgraph;

use crate::ast::ObjectBody;
use crate::ir::ParseIrError;
pub use crate::ir::Root;

/// Parse a UTF-8 encoded Oud string slice to a [`Root`] intermediate representation.
///
/// This function only accepts UTF-8 inputs. If you need to process Shift-JIS encoded `.oud` files,
/// you may use [`SHIFT_JIS`] to convert the string to UTF-8 first.
pub fn parse_oud_to_ir<'src>(input: &'src str) -> Result<Root<'src>, ParseIrError> {
    let obj = ObjectBody::try_from(input)?;
    Root::try_from(obj.as_slice())
}
