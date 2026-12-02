use std::borrow::Cow;

pub use iter::QueryOud;
use logos::{Lexer, Logos, Span};
pub use serialize::SerializeToOud;
use smallvec2::SmallVec;
mod iter;
mod serialize;

/// The AST in OuDia/OuDiaSecond save format.
#[derive(Clone, Debug, PartialEq)]
pub enum Ast<'a> {
    /// A simple key-values pair.
    Pair(Cow<'a, str>, SmallVec<Cow<'a, str>, 1>),
    /// A node that contains multiple AST nodes. Name inspiried by JavaScript.
    Object(Cow<'a, str>, ObjectBody<'a>),
}

impl<'a> Ast<'a> {
    /// Returns the key of this AST node.
    pub fn key(&self) -> &str {
        match self {
            Self::Pair(key, _) | Self::Object(key, _) => key,
        }
    }
    /// Returns Some((&key, &vals)) if the AST node is a [`Ast::Pair`];
    /// None if the node is a [`Ast::Object`].
    pub fn pair(&self) -> Option<(&Cow<'a, str>, &SmallVec<Cow<'a, str>, 1>)> {
        if let Self::Pair(k, v) = &self { Some((k, v)) } else { None }
    }
    /// Returns Some((&key, &vals)) if the AST node is a [`Ast::Object`];
    /// None if the node is a [`Ast::Pair`].
    pub fn object(&self) -> Option<(&Cow<'a, str>, &ObjectBody<'a>)> {
        if let Self::Object(k, v) = &self { Some((k, v)) } else { None }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObjectBody<'a>(Vec<Ast<'a>>);

/// Tokens used in OuDia/OuDiaSecond
#[derive(Logos, Debug, PartialEq)]
#[logos(skip r"[ \r\f\t]+")]
enum AstToken<'a> {
    /// The start of a [`Ast::Object`]
    #[regex(r"[A-Za-z0-9_]+\.", |lex| lex.slice().trim_suffix("."))]
    ObjectStart(&'a str),
    #[regex(
        r"[A-Za-z0-9_\.]+=[^\n]*",
        |lex| lex.slice().trim().split_once("=").unwrap(),
        allow_greedy = true,
    )]
    /// A [`Ast::Pair`]
    Pair((&'a str, &'a str)),
    /// The end of a [`Ast::Object`]
    #[token(".")]
    ObjectEnd,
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

/// Parse contents in a [`Ast::Object`] or the file root.
fn parse_object_content<'source>(
    is_root: bool,
    lexer: &mut Lexer<'source, AstToken<'source>>,
) -> Result<Vec<Ast<'source>>, (String, Span)> {
    let mut acc = Vec::new();
    let span = lexer.span();
    while let Some(token) = lexer.next() {
        match token {
            Ok(AstToken::ObjectStart(key)) => {
                acc.push(Ast::Object(key.into(), ObjectBody(parse_object_content(false, lexer)?)));
            }
            Ok(AstToken::Pair((key, val))) => {
                acc.push(Ast::Pair(key.into(), val.split(",").map(Cow::from).collect()))
            }
            Ok(AstToken::ObjectEnd) => {
                if is_root {
                    return Err(("Unexpected end delimiter".into(), span));
                } else {
                    return Ok(acc);
                }
            }
            Ok(AstToken::Linebreak) => {
                // do nothing
            }
            Err(_) => return Err(("Unexpected token".into(), span)),
        }
    }
    if is_root {
        // run out of tokens. Should be valid
        Ok(acc)
    } else {
        // Not root and no tokens left
        Err(("Unexpected end of input".into(), span))
    }
}

impl<'a> TryFrom<&'a str> for ObjectBody<'a> {
    type Error = AstParseError<'a>;
    fn try_from(value: &'a str) -> Result<Self, Self::Error> {
        let mut lexer = Lexer::new(value.trim_prefix('\u{feff}'));
        parse_object_content(true, &mut lexer).map(ObjectBody).map_err(|(msg, span)| {
            AstParseError {
                msg,
                span: span.clone(),
                span_txt: &value[span.clone()],
                line: value[..span.start].matches('\n').count() + 1,
            }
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
        let ast = ObjectBody::try_from(f).unwrap();
        for node in ast.query_all("Rosen").query_all("Eki").query_all("Ekimei") {
            dbg!(node);
        }
        assert_eq!(f, ast.to_oud_string().unwrap().as_str());
    }
}
