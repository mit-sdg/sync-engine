use std::{any::TypeId, collections::BTreeMap};

use crate::{Origin, Ref};

use super::{BadInput, Value, Wire};

/// Stable origin names and the kinds allowed by the current wire shape.
#[derive(Clone, Default)]
pub struct WireCx {
    names: BTreeMap<String, Ref>,
    canonical: BTreeMap<Ref, String>,
    kinds: BTreeMap<TypeId, Vec<Origin>>,
}

impl WireCx {
    /// Registers the first name as canonical and later names as aliases.
    pub fn register_origin(&mut self, name: &str, origin: Origin) -> Result<(), BadInput> {
        if name.is_empty()
            || name.contains(|c: char| c == '/' || c.is_whitespace() || c.is_control())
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

    /// Sets the allowed origins for an identity type in this context.
    pub fn set_kind<T: 'static>(&mut self, origins: &[Origin]) {
        self.kinds.insert(TypeId::of::<T>(), origins.to_vec());
    }

    /// Decodes with the kind registered for a generated identity type.
    pub fn decode_kind<T: 'static>(&self, value: &Value) -> Result<Ref, BadInput> {
        let allowed = self
            .kinds
            .get(&TypeId::of::<T>())
            .map_or(&[][..], Vec::as_slice);
        self.decode_identity(value, allowed)
    }

    /// Encodes a named identity, or returns null if it is unissued or unregistered.
    pub fn encode_identity(&self, id: Ref) -> Value {
        if id.is_unissued() {
            return Value::Null;
        }
        let origin = Ref::unissued(id.namespace, id.origin);
        self.canonical.get(&origin).map_or(Value::Null, |name| {
            Value::String(format!("{name}/{}", id.number))
        })
    }

    /// Checks the allowed origins, without checking allocation or membership.
    pub fn decode_identity(&self, value: &Value, allowed: &[Origin]) -> Result<Ref, BadInput> {
        let Value::String(text) = value else {
            return Err(BadInput::InvalidIdentity);
        };
        let (name, number) = text.split_once('/').ok_or(BadInput::InvalidIdentity)?;
        if number.starts_with('0') || !number.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(BadInput::InvalidIdentity);
        }
        let number = number
            .parse::<u64>()
            .map_err(|_| BadInput::InvalidIdentity)?;
        let origin = *self.names.get(name).ok_or(BadInput::InvalidIdentity)?;
        if !allowed.iter().any(|o| o.unissued() == origin) {
            return Err(BadInput::WrongIdentityKind);
        }
        Ok(Ref { number, ..origin })
    }
}

impl Wire for Ref {
    fn encode(&self, cx: &WireCx) -> Value {
        cx.encode_identity(*self)
    }

    fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput> {
        cx.decode_kind::<Self>(value)
    }
}
