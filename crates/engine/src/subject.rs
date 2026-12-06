use std::fmt;

use crate::Ref;

/// A declaration's index within one generated concept.
pub type Scope = usize;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Root {
    Member(Ref),
    Row(Scope, Ref),
    Singleton(Scope),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Subject {
    root: Root,
    pairs: Vec<(Scope, usize, String)>,
}

impl Subject {
    pub fn member(id: Ref) -> Self {
        Self {
            root: Root::Member(id),
            pairs: vec![],
        }
    }

    pub fn row(scope: Scope, id: Ref) -> Self {
        Self {
            root: Root::Row(scope, id),
            pairs: vec![],
        }
    }

    pub fn singleton(scope: Scope) -> Self {
        Self {
            root: Root::Singleton(scope),
            pairs: vec![],
        }
    }

    pub fn pair(&self, scope: Scope, position: usize, element: impl fmt::Debug) -> Self {
        let mut subject = self.clone();
        subject
            .pairs
            .push((scope, position, format!("{element:?}")));
        subject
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

impl fmt::Display for Subject {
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
