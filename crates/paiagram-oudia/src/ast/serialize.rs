// SPDX-License-Identifier: MPL-2.0
use std::io;
use std::num::NonZeroUsize;

use ecow::EcoString;

use super::Ast;

/// Serialize [`super::ObjectBody`] or [`Ast`].
pub trait SerializeToOud {
    /// Serialize the content given the buffer.
    fn serialize_oud_to(&self, buf: &mut impl io::Write) -> io::Result<()>;
    /// Serialize the content to a [`String`]
    fn to_oud_string(&self) -> io::Result<String> {
        let mut buf: Vec<u8> = Vec::new();
        self.serialize_oud_to(&mut buf)?;
        String::from_utf8(buf).map_err(io::Error::other)
    }
    /// Serialize the content to a Shift-JIS encoded [`Vec<u8>`] vector.
    fn to_shift_jis_string(&self) -> io::Result<Vec<u8>> {
        let s = self.to_oud_string()?;
        let (s, ..) = encoding_rs::SHIFT_JIS.encode(&s);
        Ok(s.to_vec())
    }
}

impl<'a> SerializeToOud for Ast<'a> {
    fn serialize_oud_to(&self, buf: &mut impl io::Write) -> io::Result<()> {
        match self {
            Self::Object(key, _, val) => {
                buf.write_all(key.as_bytes())?;
                buf.write_all(b".\n")?;
                val.serialize_oud_to(buf)?;
                buf.write_all(b".\n")?;
            }
            Self::Pair(key, _, val) => {
                buf.write_all(key.as_bytes())?;
                buf.write_all(b"=")?;
                buf.write_all(val.as_bytes())?;
                buf.write_all(b"\n")?;
            }
        }
        Ok(())
    }
}

impl<'a> SerializeToOud for [Ast<'a>] {
    fn serialize_oud_to(&self, buf: &mut impl io::Write) -> io::Result<()> {
        for v in self.iter() {
            SerializeToOud::serialize_oud_to(v, buf)?;
        }
        Ok(())
    }
}

impl SerializeToOud for bool {
    fn serialize_oud_to(&self, buf: &mut impl io::Write) -> io::Result<()> {
        buf.write_all(if *self { b"1" } else { b"0" })
    }
}

impl SerializeToOud for EcoString {
    fn serialize_oud_to(&self, buf: &mut impl io::Write) -> io::Result<()> {
        buf.write_all(self.as_bytes())
    }
}

impl SerializeToOud for usize {
    fn serialize_oud_to(&self, buf: &mut impl io::Write) -> io::Result<()> {
        write!(buf, "{}", *self)
    }
}

impl SerializeToOud for i32 {
    fn serialize_oud_to(&self, buf: &mut impl io::Write) -> io::Result<()> {
        write!(buf, "{}", *self)
    }
}

impl SerializeToOud for NonZeroUsize {
    fn serialize_oud_to(&self, buf: &mut impl io::Write) -> io::Result<()> {
        write!(buf, "{}", *self)
    }
}
