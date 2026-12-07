use std::{any::TypeId, collections::BTreeMap};

use crate::{Origin, Ref};

use super::{BadInput, Shape, Value, Wire};

/// Stable origin names and the kinds allowed by the current wire shape.
#[derive(Clone, Default)]
pub struct WireCx {
    names: BTreeMap<String, Ref>,
    canonical: BTreeMap<Ref, String>,
    kinds: BTreeMap<TypeId, Vec<Ref>>,
    #[cfg(debug_assertions)]
    compare: bool,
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
        let origins = names
            .iter()
            .map(|name| {
                self.names
                    .get(*name)
                    .copied()
                    .ok_or(BadInput::InvalidIdentity)
            })
            .collect::<Result<_, _>>()?;
        self.kinds.insert(TypeId::of::<T>(), origins);
        Ok(())
    }

    /// Decodes with the kind registered for a generated identity type.
    pub fn decode_kind<T: 'static>(&self, value: &Value) -> Result<Ref, BadInput> {
        let allowed = self
            .kinds
            .get(&TypeId::of::<T>())
            .map_or(&[][..], Vec::as_slice);
        self.decode_with(value, |origin| allowed.contains(&origin))
    }

    /// Encodes a named identity, or returns null if it is unissued or unregistered.
    pub fn encode_identity(&self, id: Ref) -> Value {
        if id.is_unissued() {
            return Value::Null;
        }
        #[cfg(debug_assertions)]
        if self.compare {
            return Value::String(format!("{}.{}~{}", id.namespace, id.origin, id.number));
        }
        let origin = Ref::unissued(id.namespace, id.origin);
        self.canonical.get(&origin).map_or(Value::Null, |name| {
            Value::String(format!("{name}~{}", id.number))
        })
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
        let (name, number) = text.rsplit_once('~').ok_or(BadInput::InvalidIdentity)?;
        if number.starts_with('0') || !number.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(BadInput::InvalidIdentity);
        }
        let number = number
            .parse::<u64>()
            .map_err(|_| BadInput::InvalidIdentity)?;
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
        cx.encode_identity(*self)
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
