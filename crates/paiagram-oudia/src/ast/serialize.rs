// SPDX-License-Identifier: MPL-2.0
use std::io;

use super::Ast;

/// Serialize [`super::ObjectBody`] or [`Ast`].
pub trait SerializeToOud {
    /// Serialize the content given the buffer.
    fn serialize_oud_to(&self, buf: &mut impl io::Write) -> io::Result<()>;
    /// Serialize the content to a [`String`]
    fn to_oud_string(&self) -> io::Result<String> {
        let mut buf: Vec<u8> = Vec::new();
        self.serialize_oud_to(&mut buf)?;
        // SAFETY: AST string slices only store UTF-8
        Ok(unsafe { String::from_utf8_unchecked(buf) })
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
                if let Some((first, rest)) = val.split_first() {
                    buf.write_all(first.as_bytes())?;
                    for r in rest {
                        buf.write_all(b",")?;
                        buf.write_all(r.as_bytes())?;
                    }
                }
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
