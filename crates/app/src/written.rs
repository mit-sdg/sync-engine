use crate::Name;

pub(crate) struct App {
    pub name: Option<Name>,
    pub instances: Vec<Instance>,
}

pub(crate) struct Instance {
    pub concept: Name,
    pub alias: Option<Name>,
    // A malformed line can still name an instance.
    pub bindings: Option<Vec<Binding>>,
}

impl Instance {
    pub fn name(&self) -> &Name {
        self.alias.as_ref().unwrap_or(&self.concept)
    }
}

pub(crate) struct Binding {
    pub parameter: Name,
    pub types: Vec<QualifiedType>,
}

pub(crate) struct QualifiedType {
    pub instance: Name,
    pub member: Name,
}
