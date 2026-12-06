use std::{
    any::Any,
    hash::{DefaultHasher, Hash, Hasher},
    rc::Rc,
};

/// A unique key can mix opaque values, identities, and classification values.
/// Hashes select buckets only; equality still compares typed stored values.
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
