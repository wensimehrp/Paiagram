// SPDX-License-Identifier: MPL-2.0
//! The AST is how the OuDia format is represented in the memory. It contains a central [`Ast`]
//! type, as well as several helper methods that turn strings into [`Ast`], inspect the AST
//! ([`QueryOud`], [`Ast::pair`], [`Ast::object`]), and serialize the AST ([`SerializeToOud`]) AST.
use core::ops::Range;
use std::borrow::Cow;

pub use iter::QueryOud;
pub use serialize::SerializeToOud;

use crate::ir::{ParseIrError, ParseIrErrorKind};

mod iter;
pub(crate) mod serialize;

pub(crate) type AstStr<'a> = Cow<'a, str>;
pub(crate) type Span = Range<usize>;

/// The AST in OuDia/OuDiaSecond save format.
#[derive(Clone, Debug, PartialEq)]
pub enum Ast<'a> {
    /// A simple key-values pair.
    Pair(AstStr<'a>, Option<Span>, AstStr<'a>),
    /// A node that contains multiple AST nodes. Name inspired by JavaScript.
    Object(AstStr<'a>, Option<Span>, ObjectBody<'a>),
}

impl<'a> Ast<'a> {
    /// Returns the key of this AST node.
    pub fn key(&self) -> &str {
        match self {
            Self::Pair(key, ..) | Self::Object(key, ..) => key,
        }
    }
    /// Returns the span of this AST node.
    pub fn span(&self) -> Option<Span> {
        match self {
            Self::Pair(_, span, _) | Self::Object(_, span, _) => span.clone(),
        }
    }
    /// Returns `Some(..)` if the AST node is a [`Ast::Pair`];
    /// None if the node is a [`Ast::Object`].
    pub fn pair(&self) -> Option<(&str, Option<Span>, &str)> {
        if let Self::Pair(k, span, v) = &self { Some((k, span.clone(), v)) } else { None }
    }
    /// Returns `Some(..)` if the AST node is a [`Ast::Object`];
    /// None if the node is a [`Ast::Pair`].
    pub fn object(&self) -> Option<(&str, Option<Span>, &ObjectBody<'a>)> {
        if let Self::Object(k, span, v) = &self { Some((k, span.clone(), v)) } else { None }
    }
    /// Creates an owned version of the AST
    pub fn to_owned(&self) -> Ast<'static> {
        match self {
            Ast::Pair(key, _, val) => {
                Ast::Pair(Cow::Owned(key.to_string()), None, Cow::Owned(val.to_string()))
            }
            Ast::Object(key, _, val) => {
                Ast::Object(Cow::Owned(key.to_string()), None, val.to_owned())
            }
        }
    }
}

/// The body of an [`Ast::Object`]. Newtype wrapper of `Vec<..>` because Rust is annoying.
#[derive(Clone, Debug, PartialEq)]
pub struct ObjectBody<'a>(pub Vec<Ast<'a>>);

impl<'a> ObjectBody<'a> {
    /// Creates an owned version of the AST
    pub fn to_owned(&self) -> ObjectBody<'static> {
        ObjectBody(self.0.iter().map(Ast::to_owned).collect())
    }
}

impl<'a> std::ops::Deref for ObjectBody<'a> {
    type Target = Vec<Ast<'a>>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// Tokens used in OuDia/OuDiaSecond
#[derive(Debug, PartialEq)]
enum AstToken<'a> {
    /// The start of a [`Ast::Object`]
    ObjectStart(&'a str),
    /// A [`Ast::Pair`]
    Pair(&'a str, &'a str),
    /// The end of a [`Ast::Object`]
    ObjectEnd,
    /// An empty line
    Empty,
}

impl<'src> TryFrom<&'src str> for AstToken<'src> {
    type Error = ();
    fn try_from(value: &'src str) -> Result<Self, Self::Error> {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            Ok(Self::Empty)
        } else if trimmed == "." {
            Ok(Self::ObjectEnd)
        // The user might pass in spaces as the value... so don't trim the value in this case
        } else if let Some((key, val)) = value.split_once('=') {
            Ok(Self::Pair(key, val))
        } else if let Some(key) = trimmed.strip_suffix('.') {
            Ok(Self::ObjectStart(key))
        } else {
            Err(())
        }
    }
}

/// Parse contents in a [`Ast::Object`] or the file root.
fn parse_object_content<'src>(
    is_root: bool,
    tokens: &mut impl Iterator<Item = (usize, &'src str)>,
) -> Result<(Vec<Ast<'src>>, usize), (String, Span)> {
    let mut acc = Vec::new();
    let mut curr_line = 0;
    while let Some((new_line, s)) = tokens.next() {
        curr_line = new_line;
        match AstToken::try_from(s) {
            Ok(AstToken::ObjectStart(key)) => {
                let (body, end_line) = parse_object_content(false, tokens)?;
                acc.push(Ast::Object(key.into(), Some(curr_line..end_line), ObjectBody(body)));
            }
            Ok(AstToken::Pair(key, val)) => {
                acc.push(Ast::Pair(key.into(), Some(curr_line..curr_line), val.into()));
            }
            Ok(AstToken::ObjectEnd) => {
                if is_root {
                    return Err(("Unexpected end delimiter".into(), curr_line..curr_line));
                } else {
                    return Ok((acc, curr_line));
                }
            }
            Ok(AstToken::Empty) => {
                // do nothing
            }
            Err(()) => return Err((format!("Invalid token: {s}"), curr_line..curr_line)),
        }
    }
    if is_root {
        // Run out of tokens. Should be valid
        Ok((acc, curr_line))
    } else {
        // Not root and no tokens left
        Err(("Unexpected end of input".into(), curr_line..curr_line))
    }
}

impl<'a> TryFrom<&'a str> for ObjectBody<'a> {
    type Error = ParseIrError;
    fn try_from(value: &'a str) -> Result<Self, Self::Error> {
        let mut lines = value.trim_prefix('\u{feff}').lines().enumerate();
        parse_object_content(true, &mut lines).map(|(body, _)| ObjectBody(body)).map_err(
            |(msg, line_span)| ParseIrError {
                ir_struct: Some("Abstract Syntax Tree"),
                field: None,
                line_span: Some(line_span),
                source: ParseIrErrorKind::ParseAstError(msg),
            },
        )
    }
}

#[cfg(test)]
mod test {
    use std::path::PathBuf;

    use pretty_assertions::assert_eq;
    use rstest::rstest;

    use super::*;

    #[rstest]
    fn round_trip_oud2(#[files("test/**/*.oud2")] path: PathBuf) {
        let f = std::fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
        let ast = ObjectBody::try_from(f.as_ref()).unwrap();
        // trim the bom and whitespace to make sure we don't fail
        assert_eq!(f.trim().trim_prefix('\u{feff}'), ast.to_oud_string().unwrap().as_str().trim());
    }

    #[rstest]
    fn round_trip_oud(#[files("test/**/*.oud")] path: PathBuf) {
        let f = std::fs::read(&path).unwrap();
        // oud files newlines are `\r\n`
        let (f, ..) = encoding_rs::SHIFT_JIS.decode(&f);
        let f = f.replace("\r\n", "\n");
        let ast = ObjectBody::try_from(f.as_ref()).unwrap();
        assert_eq!(f.trim(), ast.to_oud_string().unwrap().as_str().trim());
    }

    #[test]
    fn invalid_token() {
        // raw strings are ugly...
        let f = r#"Rosen.
Foo=Bar
Baz=Qux
.
Evil
"#;
        let ast = ObjectBody::try_from(f).unwrap_err();
        println!("{}", ast.display(f));
    }

    #[test]
    fn missing_final_closing_period() {
        let f = "Evil.\nEvil.\nEvil.\nEvil.\n.\n.\n.";
        let ast = ObjectBody::try_from(f).unwrap_err();
        println!("{}", ast.display(f));
    }

    #[test]
    fn extra_empty_line() {
        let f = "Evil.\n\n\n\n\n.";
        ObjectBody::try_from(f).unwrap();
    }
}
