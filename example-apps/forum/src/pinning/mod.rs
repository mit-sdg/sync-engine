pub mod values;

include!(concat!(env!("OUT_DIR"), "/pinning.rs"));

use values::{Boolean, Priority, Time, compare_priorities};

/// Prioritized pins within a scope.
pub struct Pinning;

impl Actions for Pinning {
    fn pin(
        &self,
        tx: &mut Tx<'_>,
        item: Item,
        scope: Scope,
        priority: Priority,
        at: Time,
    ) -> Result<PinId, PinRefusal> {
        let mut pins = tx.pins();
        if pins.find_by_item_and_scope(&item, &scope).is_some() {
            return Err(PinRefusal::ItemAlreadyPinned);
        }
        Ok(pins.append(Pin {
            item,
            scope,
            priority,
            pinned_at: at,
        }))
    }

    fn unpin(&self, tx: &mut Tx<'_>, item: Item, scope: Scope) -> Result<(), UnpinRefusal> {
        let mut pins = tx.pins();
        let pin = pins
            .find_by_item_and_scope(&item, &scope)
            .ok_or(UnpinRefusal::ItemNotPinned)?;
        let _ = pins.remove(pin);
        Ok(())
    }

    fn set_priority(
        &self,
        tx: &mut Tx<'_>,
        item: Item,
        scope: Scope,
        priority: Priority,
    ) -> Result<PinId, SetPriorityRefusal> {
        let mut pins = tx.pins();
        let pin = pins
            .find_by_item_and_scope(&item, &scope)
            .ok_or(SetPriorityRefusal::ItemNotPinned)?;
        pins.set_priority(pin, priority);
        Ok(pin)
    }

    fn clear_item(&self, tx: &mut Tx<'_>, item: Item) -> Item {
        let mut pins = tx.pins();
        let ids: Vec<_> = pins.by_item(item).collect();
        for id in ids {
            let _ = pins.remove(id);
        }
        item
    }
}

impl Queries for Pinning {
    fn get_pinned(&self, tx: &ReadTx<'_>, scope: Scope) -> Vec<GetPinnedRow> {
        let pins = tx.pins();
        let mut rows: Vec<_> = pins
            .by_scope(scope)
            .filter_map(|id| {
                let row = pins.get(id)?;
                Some(GetPinnedRow {
                    item: *row.item(),
                    priority: row.priority().clone(),
                })
            })
            .collect();
        // The index reads append-only pins oldest first; ties put newer pins first.
        rows.reverse();
        rows.sort_by(|a, b| compare_priorities(&b.priority, &a.priority));
        rows
    }

    fn pin_for(&self, tx: &ReadTx<'_>, item: Item, scope: Scope) -> Option<PinId> {
        tx.pins().find_by_item_and_scope(&item, &scope)
    }

    fn is_pinned(&self, tx: &ReadTx<'_>, item: Item, scope: Scope) -> Boolean {
        tx.pins().find_by_item_and_scope(&item, &scope).is_some()
    }
}
