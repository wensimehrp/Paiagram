// SPDX-License-Identifier: MPL-2.0
//! Module for querying [`Ast`] and [`ObjectBody`].
use super::{Ast, ObjectBody};

/// How to query [`Ast`] and [`ObjectBody`].
pub trait QueryOud<'a, 'ast: 'a>: Sized {
    /// Given the key, return an iterator of all items with the same key.
    /// The method can be chained, e.g.
    /// `ObjectBody::query_all("Rosen").query_all("Eki").query_all("Ekimei")`.
    ///
    /// To filter [`Ast::Object`] or [`Ast::Pair`], use methods
    /// [`Iterator::filter_map`] and either [`Ast::object`] or [`Ast::pair`],
    /// e.g. `Ast::query_all("Rosen").filter_map(Ast::object)`
    fn query_all(self, key: &'a str) -> impl Iterator<Item = &'a Ast<'ast>> + 'a;
}

impl<'a, 'ast: 'a> QueryOud<'a, 'ast> for &'a ObjectBody<'ast> {
    fn query_all(self, key: &'a str) -> impl Iterator<Item = &'a Ast<'ast>> + 'a {
        self.0.iter().filter(move |node| node.key() == key)
    }
}

impl<'a, 'ast: 'a> QueryOud<'a, 'ast> for &'a Ast<'ast> {
    fn query_all(self, key: &'a str) -> impl Iterator<Item = &'a Ast<'ast>> + 'a {
        let slice = match self {
            Ast::Object(_, _, vals) => vals.0.as_slice(),
            _ => &[],
        };
        slice.iter().filter(move |node| node.key() == key)
    }
}

impl<'a, 'ast: 'a, I> QueryOud<'a, 'ast> for I
where
    I: Iterator<Item = &'a Ast<'ast>> + 'a,
{
    fn query_all(self, key: &'a str) -> impl Iterator<Item = &'a Ast<'ast>> + 'a {
        self.flat_map(move |node| node.query_all(key))
    }
}
