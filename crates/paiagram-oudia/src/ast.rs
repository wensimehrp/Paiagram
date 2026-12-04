// SPDX-License-Identifier: MPL-2.0
//! The AST is how the OuDia format is represented in the memory. It contains a central [`Ast`]
//! type, as well as several helper methods that turn strings into [`Ast`], inspect the AST
//! ([`QueryOud`], [`Ast::pair`], [`Ast::object`]), and serialize the AST ([`SerializeToOud`]) AST.
use std::borrow::Cow;

pub use iter::QueryOud;
use logos::{Lexer, Logos, Span};
pub use serialize::SerializeToOud;
use smallvec::SmallVec;

use crate::ir::{ParseIrError, ParseIrErrorKind};

mod iter;
pub mod serialize;

pub(crate) type AstStr<'a> = Cow<'a, str>;

/// The AST in OuDia/OuDiaSecond save format.
#[derive(Clone, Debug, PartialEq)]
pub enum Ast<'a> {
    /// A simple key-values pair.
    Pair(AstStr<'a>, Option<Span>, SmallVec<AstStr<'a>, 1>),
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
    /// Returns `Some(..)` if the AST node is a [`Ast::Pair`];
    /// None if the node is a [`Ast::Object`].
    pub fn pair(&self) -> Option<(&AstStr<'a>, &SmallVec<AstStr<'a>, 1>)> {
        if let Self::Pair(k, _, v) = &self { Some((k, v)) } else { None }
    }
    /// Returns `Some(..)` if the AST node is a [`Ast::Object`];
    /// None if the node is a [`Ast::Pair`].
    pub fn object(&self) -> Option<(&AstStr<'a>, &ObjectBody<'a>)> {
        if let Self::Object(k, _, v) = &self { Some((k, v)) } else { None }
    }
    /// Creates an owned version of the AST
    pub fn to_owned(&self) -> Ast<'static> {
        match self {
            Ast::Pair(key, _, val) => Ast::Pair(
                Cow::Owned(key.to_string()),
                None,
                val.iter().map(ToString::to_string).map(Cow::Owned).collect(),
            ),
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
#[derive(Logos, Debug, PartialEq)]
#[logos(skip r"[ \r\f\t]+")]
enum AstToken<'a> {
    /// The start of a [`Ast::Object`]
    #[regex(r"[A-Za-z0-9_]+\.", |lex| lex.slice().trim().trim_suffix("."))]
    ObjectStart(&'a str),
    /// A [`Ast::Pair`]
    #[regex(r"[A-Za-z0-9_\.]+=[^\n]*", |lex| lex.slice().trim(), allow_greedy = true)]
    Pair(&'a str),
    /// The end of a [`Ast::Object`]
    #[token(".")]
    ObjectEnd,
    /// A literal linebreak
    #[token("\n")]
    Linebreak,
}

/// Parse contents in a [`Ast::Object`] or the file root.
fn parse_object_content<'source>(
    is_root: bool,
    lexer: &mut Lexer<'source, AstToken<'source>>,
) -> Result<(Vec<Ast<'source>>, Span), (String, Span)> {
    let mut acc = Vec::new();
    while let Some(token) = lexer.next() {
        let span = lexer.span();
        match token {
            Ok(AstToken::ObjectStart(key)) => {
                let (body, end_span) = parse_object_content(false, lexer)?;
                acc.push(Ast::Object(key.into(), Some(span.start..end_span.end), ObjectBody(body)));
            }
            Ok(AstToken::Pair(key_val)) => {
                // SAFETY: Pair always contain an equal sign
                let (key, val) = key_val.split_once('=').unwrap();
                acc.push(Ast::Pair(
                    key.into(),
                    Some(span.clone()),
                    val.split(",").map(Cow::from).collect(),
                ));
            }
            Ok(AstToken::ObjectEnd) => {
                if is_root {
                    return Err(("Unexpected end delimiter".into(), span));
                } else {
                    return Ok((acc, span));
                }
            }
            Ok(AstToken::Linebreak) => {
                // do nothing
            }
            Err(_) => return Err(("Unexpected token".into(), span)),
        }
    }
    if is_root {
        // Run out of tokens. Should be valid
        Ok((acc, lexer.span()))
    } else {
        // Not root and no tokens left
        Err(("Unexpected end of input".into(), lexer.span()))
    }
}

impl<'a> TryFrom<&'a str> for ObjectBody<'a> {
    type Error = ParseIrError;
    fn try_from(value: &'a str) -> Result<Self, Self::Error> {
        let mut lexer = Lexer::new(value.trim_prefix('\u{feff}'));
        parse_object_content(true, &mut lexer).map(|(body, _)| ObjectBody(body)).map_err(
            |(msg, span)| ParseIrError {
                ir_struct: Some("Abstract Syntax Tree"),
                field: None,
                span: Some(span.clone()),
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
    fn round_trip_oud2(#[files("test/*.oud2")] path: PathBuf) {
        let f = std::fs::read_to_string(&path).unwrap();
        let ast = ObjectBody::try_from(f.as_ref()).unwrap();
        assert_eq!(f, ast.to_oud_string().unwrap().as_str());
    }

    #[rstest]
    #[ignore = "Not passing because /r/n vs /n"]
    fn round_trip_oud(#[files("test/*.oud")] path: PathBuf) {
        let f = std::fs::read(&path).unwrap();
        let (f, ..) = encoding_rs::SHIFT_JIS.decode(&f);
        let ast = ObjectBody::try_from(f.as_ref()).unwrap();
        assert_eq!(f, ast.to_oud_string().unwrap().as_str());
    }
}
