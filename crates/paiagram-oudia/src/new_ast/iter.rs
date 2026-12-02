use super::{Ast, ObjectBody};

pub trait QueryOud<'a, 'ast: 'a>: Sized {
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
            Ast::Object(_, vals) => vals.0.as_slice(),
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
