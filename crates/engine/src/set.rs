/// A set field's elements and pair fields, in insertion order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pairs<K, V>(Vec<(K, V)>);

impl<K, V> Default for Pairs<K, V> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<K: Eq, V> Pairs<K, V> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&mut self, key: K, value: V) -> Option<V> {
        if let Some(old) = self.get_mut(&key) {
            return Some(std::mem::replace(old, value));
        }
        self.0.push((key, value));
        None
    }

    pub fn remove(&mut self, key: &K) -> Option<V> {
        let index = self.0.iter().position(|(element, _)| element == key)?;
        Some(self.0.remove(index).1)
    }

    pub fn get(&self, key: &K) -> Option<&V> {
        self.iter()
            .find(|(element, _)| *element == key)
            .map(|(_, value)| value)
    }

    pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        self.0
            .iter_mut()
            .find(|(element, _)| element == key)
            .map(|(_, value)| value)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.0.iter().map(|(key, value)| (key, value))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Set<T>(Pairs<T, ()>);

impl<T> Default for Set<T> {
    fn default() -> Self {
        Self(Pairs::default())
    }
}

impl<T: Eq> Set<T> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, member: T) -> bool {
        self.0.set(member, ()).is_none()
    }
    pub fn remove(&mut self, member: &T) -> bool {
        self.0.remove(member).is_some()
    }
    pub fn contains(&self, member: &T) -> bool {
        self.0.get(member).is_some()
    }
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.0.iter().map(|(member, ())| member)
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
