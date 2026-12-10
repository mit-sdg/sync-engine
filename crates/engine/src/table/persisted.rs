use crate::{
    Flow, Ref, Store,
    persistence::{Change, OrderEdit, OrderMembership, Selection, Storage, check_permutation},
    wire::{BadInput, Value, Wire, WireCx},
};

use super::{Entry, Table};
use crate::sequence::Order;

impl<T: Wire + PartialEq + Send + Sync + 'static> Table<T> {
    /// Registers the table's stored rows, counter and sequence order.
    pub fn persist(self, store: &mut Store, name: &str) {
        let block = name.to_owned();
        let storage = Storage::new(
            name,
            self.rows.index,
            self.origin(),
            move |flow, wire, selection, out| {
                let writes = selection.writes(self.rows.index);
                let rows = match selection {
                    Selection::All | Selection::Create => {
                        flow.slot(self.rows).map_or_else(Vec::new, super::Rows::ids)
                    }
                    Selection::Written(_) => writes
                        .into_iter()
                        .flat_map(|writes| writes.rows.keys().copied())
                        .collect(),
                };
                if let (Selection::Create, Some(order)) = (selection, self.order) {
                    check_permutation(order.iter(flow), rows.iter().copied()).map_err(|_| {
                        BadInput::Expected("sequence order containing every member exactly once")
                    })?;
                }
                for id in rows {
                    out.push(Change::Row {
                        block: block.clone(),
                        id: self.stored_id(flow, wire, id)?,
                        value: self
                            .get(flow, id)
                            .map(|row| crate::wire::encode_stored(row, wire))
                            .transpose()?,
                    });
                }
                if let Some(order) = self.order {
                    if matches!(selection, Selection::All) {
                        out.push(Change::Order {
                            block: block.clone(),
                            members: order
                                .iter(flow)
                                .map(|id| wire.persisted_name(id))
                                .collect::<Result<_, _>>()?,
                        });
                    } else if writes.is_some() || selection.selected(order.index()) {
                        let edits = if matches!(selection, Selection::Create) {
                            order
                                .iter(flow)
                                .map(|id| {
                                    Ok(OrderEdit::Append {
                                        id: self.stored_id(flow, wire, id)?,
                                    })
                                })
                                .collect::<Result<_, BadInput>>()?
                        } else {
                            self.order_edits(flow, wire, selection, order)?
                        };
                        if !edits.is_empty() {
                            out.push(Change::OrderEdits {
                                block: block.clone(),
                                edits,
                            });
                        }
                    }
                }
                Ok(())
            },
            move |flow, wire, change| {
                match change {
                    Change::Row { id, value, .. } => {
                        let id = wire.persisted_identity(&id)?;
                        if let Some(origin) = self.origin()
                            && !origin.covers(flow, id)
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
                        order.restore(flow, members)?;
                    }
                    _ => return Err(BadInput::Expected("a table change")),
                }
                Ok(())
            },
        );
        store.register_storage(
            storage.with_table(self.order.map(Order::index), move |flow| {
                flow.slot(self.rows).is_none_or(super::Rows::is_empty)
            }),
        );
    }

    fn stored_id(self, flow: &Flow, wire: &WireCx, id: Ref) -> Result<String, BadInput> {
        if self.origin().is_some_and(|origin| !origin.covers(flow, id)) {
            return Err(BadInput::InvalidIdentity);
        }
        wire.persisted_name(id)
    }

    fn order_edits(
        self,
        flow: &Flow,
        wire: &WireCx,
        selection: &Selection,
        order: Order,
    ) -> Result<Vec<OrderEdit>, BadInput> {
        let rows = selection.writes(self.rows.index).map(|writes| &writes.rows);
        let edits = selection
            .writes(order.index())
            .map_or(&[][..], |writes| writes.edits.as_slice());
        let mut membership = OrderMembership::new();
        for (&id, &present) in rows.into_iter().flatten() {
            membership.track(id, || present);
        }
        for edit in edits {
            membership.edit(edit, || self.get(flow, *edit.id()).is_some())?;
        }
        membership
            .finish(|&id| self.get(flow, id).is_some())
            .map_err(|_| {
                BadInput::Expected("sequence edits matching the changed row membership")
            })?;
        let stored_id = |id| self.stored_id(flow, wire, id);
        edits
            .iter()
            .map(|&edit| {
                let id = stored_id(*edit.id())?;
                Ok(match edit {
                    OrderEdit::Append { .. } => OrderEdit::Append { id },
                    OrderEdit::Move { before, .. } => OrderEdit::Move {
                        id,
                        before: before.map(stored_id).transpose()?,
                    },
                    OrderEdit::Remove { .. } => OrderEdit::Remove { id },
                })
            })
            .collect()
    }
}
