use std::collections::HashMap;

use super::Types;
use crate::{
    checked::*,
    flow::walk::{VisitMut, declarations_mut},
};

pub(super) fn composition(
    types: &Types,
    mut declarations: Vec<Declaration>,
    mut ordering: Vec<Ordering>,
) -> Composition {
    let mut table = Table {
        types,
        known: HashMap::new(),
        mapped: HashMap::new(),
        rows: Vec::new(),
    };
    declarations_mut(&mut declarations, &mut table);
    for requirement in &mut ordering {
        table.ty(&mut requirement.ty);
    }
    Composition {
        declarations,
        types: table.rows,
        ordering,
        graph: TriggerGraph::default(),
        flow_tree: String::new(),
    }
}

struct Table<'a> {
    types: &'a Types,
    known: HashMap<Type, TypeId>,
    mapped: HashMap<TypeId, TypeId>,
    rows: Vec<Type>,
}

impl Table<'_> {
    fn ty(&mut self, id: &mut TypeId) {
        let source = self.types.root(*id);
        if let Some(&mapped) = self.mapped.get(&source) {
            *id = mapped;
            return;
        }
        let mut ty = self.types.get(source).cloned().unwrap_or(Type::Unit);
        match &mut ty {
            Type::List { element, .. } => self.value(element),
            Type::Row { fields, .. } => {
                for field in fields {
                    self.value(&mut field.value);
                }
            }
            _ => {}
        }
        let mapped = *self.known.entry(ty.clone()).or_insert_with(|| {
            let id = TypeId(self.rows.len());
            self.rows.push(ty);
            id
        });
        self.mapped.insert(source, mapped);
        *id = mapped;
    }
}

impl VisitMut for Table<'_> {
    fn value(&mut self, value: &mut Value) {
        self.ty(&mut value.ty);
    }
}
