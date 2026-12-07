// SPDX-License-Identifier: MPL-2.0
use std::io;
use std::num::NonZeroUsize;

use ecow::EcoString;

use super::Ast;

/// Serialize any OuDia/OuDiaSecond structs (e.g. [`crate::ir::Root`]) or the AST
/// ([`super::ObjectBody`] or [`Ast`].)
///
/// **Warning:** the serializer uses `\n` line delimiters instead of `\r\n` which is commonly used
/// in Windows.
///
/// **Warning:** Unless you're using [`crate::Root::to_oud_string`], which serializes the Root's
/// content to a [UTF-8] encoded [`String`], the serializer WILL NOT add a [BOM] to the output.
///
/// While OuDiaSecond accepts files using `\n` instead of `\r\n`, it may incorrectly interpret
/// files without the BOM as [Shift-JIS] and therefore corrupt the output. It is the caller's
/// responsibility to add the BOM to UTF-8 content before saving serialized contents to a file.
///
/// [UTF-8]: https://en.wikipedia.org/wiki/UTF-8
/// [BOM]: https://en.wikipedia.org/wiki/Byte_order_mark
/// [Shift-JIS]: https://en.wikipedia.org/wiki/Shift_JIS
///
/// ```
/// use std::io::Write;
///
/// use paiagram_oudia::*;
///
/// let root = Root {
///     file_format: FileFormat::OuDiaSecond1_18,
///     route: Route::new("Sample Route".into()),
///     display_settings: DisplaySettings::default(),
///     windows: None,
///     comment: None,
/// };
///
/// let mut buf: Vec<u8> = Vec::new();
/// // remember to add the byte order mark before you hand the file to
/// // other programs!
/// buf.write_all("\u{feff}".as_bytes()).unwrap();
/// root.serialize_oud_to(&mut buf).unwrap();
/// let first_string = String::from_utf8(buf).unwrap();
///
/// // this API in Root automatically adds the BOM
/// assert_eq!(first_string, root.to_oud_string().unwrap());
/// ```
pub trait SerializeToOud {
    /// Serialize the content given the buffer.
    /// The string will use `\n` line delimiter.
    fn serialize_oud_to(&self, buf: &mut impl io::Write) -> io::Result<()>;
    /// Serialize the content to a [`String`]
    /// The string will use `\n` line delimiter, and does NOT contain a [BOM].
    /// Check out [`crate::Root::to_oud_string`] for a version that provides the BOM.
    ///
    /// [BOM]: https://en.wikipedia.org/wiki/Byte_order_mark
    fn to_oud_string(&self) -> io::Result<String> {
        let mut buf: Vec<u8> = Vec::new();
        self.serialize_oud_to(&mut buf)?;
        String::from_utf8(buf).map_err(io::Error::other)
    }
    /// Serialize the content to a Shift-JIS encoded [`Vec<u8>`] vector.
    /// The string will use `\n` line delimiter.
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
