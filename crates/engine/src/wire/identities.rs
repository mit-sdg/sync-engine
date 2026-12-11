use std::{
    any::TypeId,
    collections::BTreeMap,
    fmt::Write,
    sync::{Mutex, PoisonError},
};

use crate::{Origin, Ref, identity::parse_identity};

use super::{BadInput, Shape, Value, Wire};

type Kinds = BTreeMap<TypeId, Vec<Ref>>;

/// Stable origin names and the kinds allowed by the current wire shape.
#[derive(Default)]
pub struct WireCx {
    names: BTreeMap<String, Ref>,
    canonical: BTreeMap<Ref, String>,
    kinds: Kinds,
    stored_kinds: BTreeMap<String, Kinds>,
    stored_scope: Option<String>,
    counter_limits: Option<BTreeMap<Ref, u64>>,
    invalid: Option<Mutex<Option<BadInput>>>,
    #[cfg(debug_assertions)]
    compare: bool,
}

impl Clone for WireCx {
    fn clone(&self) -> Self {
        Self {
            names: self.names.clone(),
            canonical: self.canonical.clone(),
            kinds: self.kinds.clone(),
            stored_kinds: self.stored_kinds.clone(),
            stored_scope: self.stored_scope.clone(),
            counter_limits: self.counter_limits.clone(),
            invalid: self.invalid.as_ref().map(|invalid| {
                Mutex::new(
                    invalid
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .clone(),
                )
            }),
            #[cfg(debug_assertions)]
            compare: self.compare,
        }
    }
}

impl WireCx {
    /// Registers the first name as canonical and later names as aliases.
    pub fn register_origin(&mut self, name: &str, origin: Origin) -> Result<(), BadInput> {
        if name.is_empty()
            || name
                .contains(|c: char| matches!(c, '/' | '~') || c.is_whitespace() || c.is_control())
        {
            return Err(BadInput::InvalidOriginName(name.into()));
        }
        let origin = origin.unissued();
        if let Some(&previous) = self.names.get(name) {
            return if previous == origin {
                Ok(())
            } else {
                Err(BadInput::OriginNameConflict(name.into()))
            };
        }
        self.names.insert(name.into(), origin);
        self.canonical.entry(origin).or_insert_with(|| name.into());
        Ok(())
    }

    /// Checks whether an identity has a particular app origin.
    pub fn is_origin(&self, id: Ref, name: &str) -> bool {
        !id.is_unissued() && self.names.get(name) == Some(&Ref::unissued(id.namespace, id.origin))
    }

    /// Checks a typed identity against this app's allowed origins.
    pub fn is_kind<T: Into<Ref> + 'static>(&self, id: T) -> bool {
        let id = id.into();
        !id.is_unissued()
            && self
                .kinds
                .get(&TypeId::of::<T>())
                .is_some_and(|origins| origins.contains(&Ref::unissued(id.namespace, id.origin)))
    }

    /// Sets the allowed origins for an identity type in this context.
    pub fn set_kind<T: 'static>(&mut self, origins: &[Origin]) {
        self.kinds.insert(
            TypeId::of::<T>(),
            origins.iter().map(|origin| origin.unissued()).collect(),
        );
    }

    /// Sets an app identity kind from its registered origin names.
    pub fn set_named_kind<T: 'static>(&mut self, names: &[&str]) -> Result<(), BadInput> {
        let origins = self.named_origins(names)?;
        self.kinds.insert(TypeId::of::<T>(), origins);
        Ok(())
    }

    /// Registers the concept identity kind used to decode stored rows of one instance.
    pub fn set_stored_kind<T: 'static>(
        &mut self,
        instance: &str,
        names: &[&str],
    ) -> Result<(), BadInput> {
        let origins = self.named_origins(names)?;
        self.stored_kinds
            .entry(instance.into())
            .or_default()
            .insert(TypeId::of::<T>(), origins);
        Ok(())
    }

    fn named_origins(&self, names: &[&str]) -> Result<Vec<Ref>, BadInput> {
        names
            .iter()
            .map(|name| {
                self.names
                    .get(*name)
                    .copied()
                    .ok_or(BadInput::InvalidIdentity)
            })
            .collect()
    }

    fn allowed<T: 'static>(&self) -> Option<&Vec<Ref>> {
        let kind = TypeId::of::<T>();
        self.stored_scope
            .as_ref()
            .and_then(|scope| self.stored_kinds.get(scope))
            .and_then(|kinds| kinds.get(&kind))
            .or_else(|| self.kinds.get(&kind))
    }

    pub(crate) fn stored_scope(&mut self, declaration: &str) {
        let scope = declaration.split_once('.').map(|(instance, _)| instance);
        if self.stored_scope.as_deref() != scope {
            self.stored_scope = scope.map(str::to_owned);
        }
    }

    /// Decodes with the kind registered for a generated identity type.
    pub fn decode_kind<T: 'static>(&self, value: &Value) -> Result<Ref, BadInput> {
        self.decode_with(value, |origin| {
            self.allowed::<T>()
                .is_some_and(|kinds| kinds.contains(&origin))
        })
    }

    /// Encodes a generated identity.
    pub fn encode_kind<T: 'static>(&self, id: Ref) -> Value {
        if self.invalid.is_some()
            && self
                .allowed::<T>()
                .is_none_or(|kinds| !kinds.contains(&Ref::unissued(id.namespace, id.origin)))
        {
            self.note_invalid(BadInput::WrongIdentityKind);
        }
        self.encode_identity(id)
    }

    /// Encodes a named identity, or returns null if it is unissued or unregistered.
    pub fn encode_identity(&self, id: Ref) -> Value {
        if id.is_unissued() {
            self.note_invalid(BadInput::InvalidIdentity);
            return Value::Null;
        }
        #[cfg(debug_assertions)]
        if self.compare {
            return Value::String(format!("{}.{}~{}", id.namespace, id.origin, id.number));
        }
        let origin = Ref::unissued(id.namespace, id.origin);
        if let Some(limits) = &self.counter_limits
            && limits.get(&origin).is_none_or(|last| id.number > *last)
        {
            self.note_invalid(BadInput::InvalidIdentity);
            return Value::Null;
        }
        self.canonical.get(&origin).map_or_else(
            || {
                self.note_invalid(BadInput::InvalidIdentity);
                Value::Null
            },
            |name| {
                let mut text =
                    String::with_capacity(name.len() + 1 + u64::MAX.ilog10() as usize + 1);
                text.push_str(name);
                text.push('~');
                let _ = write!(text, "{}", id.number);
                Value::String(text)
            },
        )
    }

    /// Checks the allowed origins, without checking allocation or membership.
    pub fn decode_identity(&self, value: &Value, allowed: &[Origin]) -> Result<Ref, BadInput> {
        self.decode_with(value, |origin| {
            allowed.iter().any(|o| o.unissued() == origin)
        })
    }

    fn decode_with(
        &self,
        value: &Value,
        allowed: impl FnOnce(Ref) -> bool,
    ) -> Result<Ref, BadInput> {
        let Value::String(text) = value else {
            return Err(BadInput::InvalidIdentity);
        };
        let (name, number) = parse_identity(text).ok_or(BadInput::InvalidIdentity)?;
        let origin = *self.names.get(name).ok_or(BadInput::InvalidIdentity)?;
        if !allowed(origin) {
            return Err(BadInput::WrongIdentityKind);
        }
        Ok(Ref { number, ..origin })
    }
}

impl Wire for Ref {
    fn shape() -> Shape {
        Shape::Identity(&[])
    }

    fn encode(&self, cx: &WireCx) -> Value {
        cx.encode_kind::<Self>(*self)
    }

    fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput> {
        cx.decode_kind::<Self>(value)
    }
}

#[cfg(debug_assertions)]
pub(crate) fn compare_value(value: &impl Wire) -> Value {
    value.encode(&WireCx {
        compare: true,
        ..WireCx::default()
    })
}

impl WireCx {
    pub(crate) fn for_persistence(&self) -> Self {
        Self {
            invalid: Some(Mutex::new(None)),
            ..self.clone()
        }
    }

    pub(crate) fn use_stored_name(&mut self, origin: Origin, name: &str) {
        let origin = origin.unissued();
        if self.names.get(name) == Some(&origin) {
            self.canonical.insert(origin, name.into());
        } else {
            self.canonical.remove(&origin);
        }
    }

    pub(crate) fn set_counter_limits(&mut self, limits: impl Iterator<Item = (Ref, u64)>) {
        self.counter_limits = Some(limits.collect());
    }

    pub(crate) fn is_persistence(&self) -> bool {
        self.invalid.is_some()
    }

    fn note_invalid(&self, error: BadInput) {
        if let Some(invalid) = &self.invalid {
            invalid
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get_or_insert(error);
        }
    }

    pub(crate) fn invalid_encoding(&self) -> Option<BadInput> {
        self.invalid.as_ref().and_then(|invalid| {
            invalid
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take()
        })
    }

    pub(crate) fn persisted_name(&self, id: Ref) -> Result<String, BadInput> {
        match self.encode_identity(id) {
            Value::String(name) => Ok(name),
            _ => Err(BadInput::InvalidIdentity),
        }
    }

    pub(crate) fn persisted_identity(&self, text: &str) -> Result<Ref, BadInput> {
        self.decode_with(&Value::String(text.into()), |_| true)
    }
}
