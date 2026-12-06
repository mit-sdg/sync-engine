use std::fmt;

use crate::{Key, Ref};

/// A row or pair named in a fault.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Root {
    Member(Ref),
    Row(Key, Ref),
    Singleton(Key),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RowRef {
    root: Root,
    pairs: Vec<(Key, usize, String)>,
}

impl RowRef {
    pub fn member(id: Ref) -> Self {
        Self {
            root: Root::Member(id),
            pairs: vec![],
        }
    }

    pub fn row(scope: Key, id: Ref) -> Self {
        Self {
            root: Root::Row(scope, id),
            pairs: vec![],
        }
    }

    pub fn singleton(scope: Key) -> Self {
        Self {
            root: Root::Singleton(scope),
            pairs: vec![],
        }
    }

    pub fn pair(&self, scope: Key, position: usize, element: impl fmt::Debug) -> Self {
        let mut row = self.clone();
        row.pairs.push((scope, position, format!("{element:?}")));
        row
    }

    pub(crate) fn key(&self) -> Option<Key> {
        match self.root {
            Root::Row(key, _) | Root::Singleton(key) => Some(key),
            Root::Member(_) => None,
        }
    }

    pub fn id(&self) -> Option<Ref> {
        match self.root {
            Root::Member(id) | Root::Row(_, id) => Some(id),
            Root::Singleton(_) => None,
        }
    }

    pub fn position(&self) -> Option<usize> {
        self.pairs.last().map(|(_, position, _)| *position)
    }
}

impl fmt::Display for RowRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(id) = self.id() {
            write!(f, "{id:?}")?;
        } else {
            write!(f, "singleton")?;
        }
        for (_, _, element) in &self.pairs {
            write!(f, " / {element}")?;
        }
        Ok(())
    }
}
