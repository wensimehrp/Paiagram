// SPDX-License-Identifier: MPL-2.0

use std::io;

use ecow::EcoString;

use crate::Time;
use crate::ast::SerializeToOud;
use crate::timetable::operation::ParseOperationError;

/// A deteriorated version of [`FromStr`]
pub(super) trait OpFieldType: Sized {
    fn parse_op_field(s: &str) -> Result<Self, ParseOperationError>;
    fn write_op_field(&self, buf: &mut impl io::Write) -> io::Result<()>;
}

impl OpFieldType for Time {
    fn parse_op_field(s: &str) -> Result<Self, ParseOperationError> {
        s.parse().map_err(Into::into)
    }
    fn write_op_field(&self, buf: &mut impl io::Write) -> io::Result<()> {
        SerializeToOud::serialize_oud_to(self, buf)
    }
}

impl OpFieldType for EcoString {
    fn parse_op_field(s: &str) -> Result<Self, ParseOperationError> {
        Ok(s.into())
    }
    fn write_op_field(&self, buf: &mut impl io::Write) -> io::Result<()> {
        buf.write_all(self.as_bytes())
    }
}

// Only used for block names
impl OpFieldType for Vec<EcoString> {
    fn parse_op_field(s: &str) -> Result<Self, ParseOperationError> {
        if s.is_empty() {
            return Ok(Vec::new());
        }
        Ok(s.split(';').map(EcoString::from).collect())
    }
    fn write_op_field(&self, buf: &mut impl io::Write) -> io::Result<()> {
        let Some((first, rest)) = self.split_first() else { return Ok(()) };
        buf.write_all(first.as_bytes())?;
        for s in rest {
            buf.write_all(b";")?;
            buf.write_all(s.as_bytes())?;
        }
        Ok(())
    }
}

impl OpFieldType for bool {
    fn parse_op_field(s: &str) -> Result<Self, ParseOperationError> {
        Ok(s != "0" && !s.is_empty())
    }
    fn write_op_field(&self, buf: &mut impl io::Write) -> io::Result<()> {
        buf.write_all(if *self { b"1" } else { b"" })
    }
}

impl OpFieldType for usize {
    fn parse_op_field(s: &str) -> Result<Self, ParseOperationError> {
        s.parse().map_err(Into::into)
    }
    fn write_op_field(&self, buf: &mut impl io::Write) -> io::Result<()> {
        write!(buf, "{self}")
    }
}

impl<T: OpFieldType> OpFieldType for Option<T> {
    fn parse_op_field(s: &str) -> Result<Self, ParseOperationError> {
        (!s.is_empty()).then(|| <T as OpFieldType>::parse_op_field(s)).transpose()
    }
    fn write_op_field(&self, buf: &mut impl io::Write) -> io::Result<()> {
        if let Some(inner) = self { inner.write_op_field(buf) } else { Ok(()) }
    }
}
