use std::{
    any::Any,
    hash::{DefaultHasher, Hash, Hasher},
    rc::Rc,
};

/// A named membership index or unique key within a concept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key(&'static str);

impl Key {
    pub const fn new(declaration: &'static str) -> Self {
        Self(declaration)
    }

    pub(crate) fn declaration(self) -> &'static str {
        self.0
    }
}

/// A typed component of a unique key.
#[derive(Clone)]
pub struct KeyPart {
    value: Rc<dyn Any>,
    hash: u64,
    equals: fn(&dyn Any, &dyn Any) -> bool,
}

impl KeyPart {
    pub fn new<T: Clone + Eq + Hash + 'static>(value: &T) -> Self {
        let mut hash = DefaultHasher::new();
        value.hash(&mut hash);
        Self {
            value: Rc::new(value.clone()),
            hash: hash.finish(),
            equals: |left, right| left.downcast_ref::<T>() == right.downcast_ref::<T>(),
        }
    }
}

impl PartialEq for KeyPart {
    fn eq(&self, other: &Self) -> bool {
        (self.equals)(&*self.value, &*other.value)
    }
}
impl Eq for KeyPart {}
impl Hash for KeyPart {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.hash.hash(state);
    }
}
