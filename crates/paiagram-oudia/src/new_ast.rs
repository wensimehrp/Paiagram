use std::borrow::Cow;
use std::io;

use logos::{Lexer, Logos, Span};
use smallvec2::SmallVec;

/// The AST in OuDia/OuDiaSecond
#[derive(Clone, Debug, PartialEq)]
enum Ast<'a> {
    Pair(Cow<'a, str>, SmallVec<Cow<'a, str>, 1>),
    Struct(Cow<'a, str>, AstStruct<'a>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct AstStruct<'a>(Vec<Ast<'a>>);

/// Serialize [`AstStruct`] or [`Ast`].
pub trait SerializeToOud {
    /// Serialize the content given the buffer.
    fn serialize_oud_to(&self, buf: &mut impl io::Write) -> io::Result<()>;
    /// Serialize the content to a [`String`]
    fn to_oud_string(&self) -> io::Result<String> {
        let mut buf: Vec<u8> = Vec::new();
        self.serialize_oud_to(&mut buf)?;
        String::from_utf8(buf).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }
    /// Serialize the content and encode it as Shift-JIS. Note that this
    /// method returns a [`Vec<u8>`], since standard [`String`] only holds UTF-8
    /// encoded info.
    fn to_shift_jis_string(&self) -> io::Result<Vec<u8>> {
        use encoding_rs::SHIFT_JIS;
        let s = self.to_oud_string()?;
        let (data, ..) = SHIFT_JIS.encode(&s);
        Ok(data.to_vec())
    }
}

impl<'a> SerializeToOud for Ast<'a> {
    fn serialize_oud_to(&self, buf: &mut impl io::Write) -> io::Result<()> {
        match self {
            Self::Struct(key, val) => {
                buf.write_all(key.as_bytes())?;
                buf.write_all(b".\n")?;
                val.serialize_oud_to(buf)?;
                buf.write_all(b".\n")?;
            }
            Self::Pair(key, val) => {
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

impl<'a> SerializeToOud for AstStruct<'a> {
    fn serialize_oud_to(&self, buf: &mut impl io::Write) -> io::Result<()> {
        for v in &self.0 {
            SerializeToOud::serialize_oud_to(v, buf)?;
        }
        Ok(())
    }
}

/// Tokens used in OuDia/OuDiaSecond
#[derive(Logos, Debug, PartialEq)]
#[logos(skip r"[ \r\f\t]+")]
enum AstToken<'a> {
    /// The start of a [`Ast::Struct`]
    #[regex(r"[A-Za-z0-9_]+\.", |lex| lex.slice().trim_suffix("."))]
    StructStart(&'a str),
    #[regex(
        r"[A-Za-z0-9_\.]+=[^\n]*",
        |lex| lex.slice().trim().split_once("=").unwrap(),
        allow_greedy = true,
    )]
    /// A [`Ast::Pair`]
    Pair((&'a str, &'a str)),
    /// The end of a [`Ast::Struct`]
    #[token(".")]
    StructEnd,
    /// A literal linebreak
    #[token("\n")]
    Linebreak,
}

#[derive(Debug, Clone)]
pub struct AstParseError<'a> {
    msg: String,
    span: Span,
    line: usize,
    span_txt: &'a str,
}

fn parse_struct_content<'source>(
    lexer: &mut Lexer<'source, AstToken<'source>>,
) -> Result<Vec<Ast<'source>>, (String, Span)> {
    let mut acc = Vec::new();
    let span = lexer.span();
    while let Some(token) = lexer.next() {
        match token {
            Ok(AstToken::StructStart(key)) => {
                acc.push(Ast::Struct(key.into(), AstStruct(parse_struct_content(lexer)?)));
            }
            Ok(AstToken::Pair((key, val))) => {
                acc.push(Ast::Pair(key.into(), val.split(",").map(Cow::from).collect()))
            }
            Ok(AstToken::StructEnd) => return Ok(acc),
            Ok(AstToken::Linebreak) => {
                // do nothing
            }
            Err(_) => return Err(("Unexpected token".into(), span)),
        }
    }
    Ok(acc)
}

impl<'a> TryFrom<&'a str> for AstStruct<'a> {
    type Error = AstParseError<'a>;
    fn try_from(value: &'a str) -> Result<Self, Self::Error> {
        let mut lexer = Lexer::new(value.trim_prefix('\u{feff}'));
        parse_struct_content(&mut lexer).map(AstStruct).map_err(|(msg, span)| AstParseError {
            msg,
            span: span.clone(),
            span_txt: &value[span.clone()],
            line: value[..span.start].matches('\n').count() + 1,
        })
    }
}

#[cfg(test)]
mod test {
    use pretty_assertions::assert_eq;

    use super::*;
    #[test]
    fn round_trip() {
        let f = include_str!("../test/sample.oud2");
        let ast = AstStruct::try_from(f).unwrap();
        assert_eq!(f, ast.to_oud_string().unwrap().as_str());
    }
}
