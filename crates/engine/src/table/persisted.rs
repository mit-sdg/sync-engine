use std::collections::BTreeSet;

use crate::{
    Store,
    persistence::{Change, Selection, Storage},
    wire::{BadInput, Value, Wire},
};

use super::{Entry, Table};

impl<T: Wire + 'static> Table<T> {
    /// Registers the table's stored rows, counter and sequence order.
    pub fn persist(self, store: &mut Store, name: &str) {
        let block = name.to_owned();
        store.register_storage(Storage::new(
            name,
            self.origin(),
            move |flow, wire, selection, out| {
                let rows = match selection {
                    Selection::All => flow.slot(self.rows).map_or_else(Vec::new, super::Rows::ids),
                    Selection::Written(_) => selection.rows(self.rows.index).collect::<Vec<_>>(),
                };
                for id in rows {
                    out.push(Change::Row {
                        block: block.clone(),
                        id: wire.persisted_name(id)?,
                        value: self.get(flow, id).map(|row| row.encode(wire)),
                    });
                }
                if let Some(order) = self.order
                    && selection.selected(order.index())
                {
                    out.push(Change::Order {
                        block: block.clone(),
                        members: order
                            .iter(flow)
                            .map(|id| wire.persisted_name(id))
                            .collect::<Result<_, _>>()?,
                    });
                }
                Ok(())
            },
            move |flow, wire, change| {
                match change {
                    Change::Row { id, value, .. } => {
                        let id = wire.persisted_identity(&id)?;
                        if let Some(origin) = self.origin()
                            && (id.origin != origin.unissued().origin
                                || id.namespace != origin.counter.namespace
                                || flow
                                    .slot(origin.counter)
                                    .is_none_or(|last| id.number > *last))
                        {
                            return Err(BadInput::InvalidIdentity);
                        }
                        let entry = value
                            .as_ref()
                            .map(|value: &Value| T::decode(value, wire))
                            .transpose()?;
                        self.put(flow, id, entry.map(Entry::Filled), false);
                        self.members.refresh(flow, id);
                    }
                    Change::Order { members, .. } => {
                        let order = self.order.ok_or(BadInput::Expected("a sequence"))?;
                        let members = members
                            .iter()
                            .map(|id| wire.persisted_identity(id))
                            .collect::<Result<Vec<_>, _>>()?;
                        let actual: BTreeSet<_> = members.iter().copied().collect();
                        let expected = flow.slot(self.rows).map_or_else(Vec::new, super::Rows::ids);
                        if actual.len() != members.len() || !actual.into_iter().eq(expected) {
                            return Err(BadInput::Expected(
                                "sequence order containing every member exactly once",
                            ));
                        }
                        order.restore(flow, members);
                    }
                    _ => return Err(BadInput::Expected("a table change")),
                }
                Ok(())
            },
        ));
    }
}
