// SPDX-License-Identifier: MPL-2.0
#![doc = include_str!("../README.md")]

pub use time::Time;

pub mod ast;
pub mod ir;
pub mod time;
pub mod timetable;

pub use petgraph;

use crate::ast::ObjectBody;
use crate::ir::ParseIrError;
pub use crate::ir::Root;

/// Parse a UTF-8 encoded Oudia format string slice to a [`Root`] intermediate representation.
///
/// This function only accepts UTF-8 inputs. If you need to process Shift-JIS encoded `.oud` files,
/// you may use [`encoding-rs`] to convert the string to UTF-8 first. You can also use [`chardetng`]
/// to detect the encoding of a file.
///
/// [`encoding-rs`]: https://docs.rs/encoding_rs/latest/encoding_rs/
/// [`chardetng`]: https://docs.rs/chardetng/latest/chardetng/
pub fn parse_oud_to_ir<'src>(input: &'src str) -> Result<Root<'src>, ParseIrError> {
    let obj = ObjectBody::try_from(input)?;
    Root::try_from(obj.as_slice())
}
