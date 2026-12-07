use crate::Name;

/// A checked application.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    pub name: Name,
    pub instances: Vec<Instance>,
}

/// One use of a concept, with its own state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instance {
    pub name: Name,
    pub concept: Name,
    pub bindings: Vec<Binding>,
}

/// The owned types that fill one parameter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
    pub parameter: Name,
    pub types: Vec<OwnedType>,
}

/// A resolved member type of an instance's owned set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnedType {
    pub instance: Name,
    pub member: Name,
    /// The name of the set that the member belongs to.
    pub set: String,
}
