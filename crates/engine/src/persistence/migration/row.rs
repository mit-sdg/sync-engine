use std::{borrow::Cow, cell::Cell, ops::Deref};

use crate::wire::{Value, object};

use super::{Result, error};
use crate::persistence::{Field, Row as Description};

/// A name-keyed migration row.
pub struct Row<'a> {
    description: &'a Description,
    fields: Vec<(String, Value, Cell<bool>)>,
}

/// A stage field value, supplied by the step or transferred from an old row.
pub struct FieldValue<'a> {
    value: Cow<'a, Value>,
    used: Option<&'a Cell<bool>>,
}

impl From<Value> for FieldValue<'_> {
    fn from(value: Value) -> Self {
        Self {
            value: Cow::Owned(value),
            used: None,
        }
    }
}

impl Deref for FieldValue<'_> {
    type Target = Value;

    fn deref(&self) -> &Value {
        &self.value
    }
}

impl FieldValue<'_> {
    fn transfer(self) -> Value {
        if let Some(used) = self.used {
            used.set(true);
        }
        self.value.into_owned()
    }
}

macro_rules! value_from {
    ($($ty:ty => $value:expr),* $(,)?) => {$(
        impl From<$ty> for FieldValue<'_> {
            fn from(value: $ty) -> Self {
                Self::from($value(value))
            }
        }
    )*};
}

value_from! {
    i32 => |n| Value::Integer(i128::from(n)),
    u64 => |n| Value::Integer(i128::from(n)),
    bool => Value::Bool,
    String => Value::String,
    &str => |s: &str| Value::String(s.into()),
}

impl<'a> Row<'a> {
    pub(super) fn new(description: &'a Description) -> Self {
        Self {
            description,
            fields: Vec::new(),
        }
    }

    pub(super) fn read(description: &'a Description, value: Value) -> Result<Self> {
        let mut row = Self::new(description);
        match value {
            Value::Null if description.fields.is_empty() => {}
            Value::Object(fields) => {
                row.fields = fields
                    .into_iter()
                    .map(|(name, value)| (name, value, Cell::new(false)))
                    .collect();
            }
            _ => return Err(error("Expected a stored row")),
        }
        Ok(row)
    }

    /// Reads a present field without accounting for its transfer.
    pub fn get(&self, name: &str) -> Option<FieldValue<'_>> {
        let (_, value, used) = self.fields.iter().find(|(field, ..)| field == name)?;
        (!self.absent(name, value)).then_some(FieldValue {
            value: Cow::Borrowed(value),
            used: Some(used),
        })
    }

    /// Copies fields by name, including absent optional fields.
    pub fn copy<const N: usize>(&mut self, old: &Row<'_>, names: [&str; N]) -> Result<()> {
        for name in names {
            old.declared(name)?;
            self.declared(name)?;
            if let Some(value) = old.get(name) {
                self.set(name, value)?;
            }
        }
        Ok(())
    }

    /// Sets a field from a wire value.
    pub fn set<'value>(&mut self, name: &str, value: impl Into<FieldValue<'value>>) -> Result<()> {
        self.set_field(name, || value.into().transfer())
    }

    fn set_field(&mut self, name: &str, value: impl FnOnce() -> Value) -> Result<()> {
        self.declared(name)?;
        if self.fields.iter().any(|(field, ..)| field == name) {
            return Err(error(format!("Field {name} was set twice")));
        }
        self.fields.push((name.into(), value(), Cell::new(false)));
        Ok(())
    }

    /// Sets a classification stage and its fields.
    pub fn stage<const N: usize>(
        &mut self,
        name: &str,
        stage: &str,
        fields: [(&str, FieldValue<'_>); N],
    ) -> Result<()> {
        self.set_field(name, || {
            object(vec![
                ("kind", Value::String(stage.into())),
                (
                    "fields",
                    Value::Object(
                        fields
                            .into_iter()
                            .map(|(name, value)| (name.into(), value.transfer()))
                            .collect(),
                    ),
                ),
            ])
        })
    }

    /// Accounts for a field being intentionally removed.
    pub fn drop(&self, name: &str) -> Result<()> {
        self.declared(name)?;
        if let Some((_, _, used)) = self.fields.iter().find(|(field, ..)| field == name) {
            used.set(true);
        }
        Ok(())
    }

    fn declared(&self, name: &str) -> Result<&Field> {
        self.description
            .fields
            .iter()
            .find(|field| field.name == name)
            .ok_or_else(|| error(format!("Unknown field {name}")))
    }

    fn absent(&self, name: &str, value: &Value) -> bool {
        *value == Value::Null && self.declared(name).is_ok_and(|field| field.optional)
    }

    pub(super) fn check_used(&self) -> Result<()> {
        for (name, value, used) in &self.fields {
            if !used.get() && !self.absent(name, value) {
                return Err(error(format!(
                    "Old field {name} was neither copied nor dropped"
                )));
            }
        }
        Ok(())
    }

    pub(super) fn finish(self) -> Value {
        if self.description.fields.is_empty() {
            Value::Null
        } else {
            Value::Object(
                self.fields
                    .into_iter()
                    .map(|(name, value, _)| (name, value))
                    .collect(),
            )
        }
    }
}
