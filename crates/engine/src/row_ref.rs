use std::fmt;

use crate::{Key, KeyPart, Ref};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Root {
    pub key: Key,
    pub id: Option<Ref>,
}

/// A row or pair named in a fault.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RowRef {
    pub(crate) root: Root,
    pairs: Vec<(Key, KeyPart)>,
}

impl RowRef {
    pub fn row(scope: Key, id: Ref) -> Self {
        Self {
            root: Root {
                key: Key::new(scope.set_name()),
                id: Some(id),
            },
            pairs: vec![],
        }
    }

    pub fn singleton(scope: Key) -> Self {
        Self {
            root: Root {
                key: scope,
                id: None,
            },
            pairs: vec![],
        }
    }

    pub fn pair(mut self, scope: Key, element: KeyPart) -> Self {
        self.pairs.push((scope, element));
        self
    }

    pub fn id(&self) -> Option<Ref> {
        self.root.id
    }

    pub(crate) fn element<T: Clone + 'static>(&self) -> Option<T> {
        self.pairs.last()?.1.get()
    }
}

impl fmt::Display for RowRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write(f, false)
    }
}

impl RowRef {
    pub(crate) fn label_collides(&self, other: &Self) -> bool {
        self.root.key == other.root.key
            && matches!((self.id(), other.id()), (Some(a), Some(b)) if a != b && a.number == b.number)
            && self.to_string() == other.to_string()
    }

    pub(crate) fn write(&self, f: &mut fmt::Formatter<'_>, distinguish: bool) -> fmt::Result {
        write!(f, "{}", self.root.key.declaration())?;
        if let Some(id) = self.id() {
            write!(f, "#{}", id.number)?;
            if distinguish {
                write!(f, " (store {}, origin {})", id.namespace, id.origin)?;
            }
        }
        for (_, element) in &self.pairs {
            write!(f, " / {element:?}")?;
        }
        Ok(())
    }
}
