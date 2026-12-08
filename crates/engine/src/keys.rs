use std::{
    any::Any,
    fmt::{self, Debug},
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
};

/// A named membership index or unique key within a concept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key {
    declaration: &'static str,
    set_name: &'static str,
}

impl Key {
    pub const fn new(declaration: &'static str) -> Self {
        Self::within(declaration, declaration)
    }

    pub const fn within(declaration: &'static str, set_name: &'static str) -> Self {
        Self {
            declaration,
            set_name,
        }
    }

    pub(crate) fn declaration(self) -> &'static str {
        self.declaration
    }

    pub(crate) fn set_name(self) -> &'static str {
        self.set_name
    }
}

trait KeyValue: Any + Debug + Send + Sync {
    fn equals(&self, other: &dyn Any) -> bool;
}

impl<T: Any + Debug + Send + Sync + Eq> KeyValue for T {
    fn equals(&self, other: &dyn Any) -> bool {
        other.downcast_ref::<T>() == Some(self)
    }
}

/// A typed key component. Its value must be plain data that cannot change through shared references.
#[derive(Clone)]
pub struct KeyPart {
    value: Arc<dyn KeyValue>,
    hash: u64,
}

impl KeyPart {
    pub fn new<T: Clone + Eq + Hash + Debug + Send + Sync + 'static>(value: &T) -> Self {
        let mut hash = DefaultHasher::new();
        value.hash(&mut hash);
        Self {
            value: Arc::new(value.clone()),
            hash: hash.finish(),
        }
    }

    pub(crate) fn get<T: Clone + 'static>(&self) -> Option<T> {
        (&*self.value as &dyn Any).downcast_ref::<T>().cloned()
    }
}

impl Debug for KeyPart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Debug::fmt(&*self.value, f)
    }
}

impl PartialEq for KeyPart {
    fn eq(&self, other: &Self) -> bool {
        self.value.equals(&*other.value)
    }
}
impl Eq for KeyPart {}
impl Hash for KeyPart {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.hash.hash(state);
    }
}
