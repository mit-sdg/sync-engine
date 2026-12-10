pub mod values;

include!(concat!(env!("OUT_DIR"), "/reacting.rs"));

use std::collections::{HashMap, hash_map::Entry};

use engine::Ref;
use values::{Boolean, Kind};

/// Named responses to targets.
pub struct Reacting;

impl Actions for Reacting {
    fn react(
        &self,
        tx: &mut Tx<'_>,
        reactor: Person,
        target: Target,
        kind: Kind,
    ) -> Result<ReactionId, ReactRefusal> {
        let at = tx.now();
        let mut reactions = tx.reactions();
        if reactions
            .find_by_reactor_and_target_and_kind(&reactor, &target, &kind)
            .is_some()
        {
            return Err(ReactRefusal::ReactionAlreadyExists);
        }
        Ok(reactions.add(Reaction {
            reactor,
            target,
            kind,
            reacted_at: at,
        }))
    }

    fn unreact(
        &self,
        tx: &mut Tx<'_>,
        reactor: Person,
        target: Target,
        kind: Kind,
    ) -> Result<(), UnreactRefusal> {
        let mut reactions = tx.reactions();
        let id = reactions
            .find_by_reactor_and_target_and_kind(&reactor, &target, &kind)
            .ok_or(UnreactRefusal::ReactionNotFound)?;
        let _ = reactions.remove(id);
        Ok(())
    }

    fn clear_target(&self, tx: &mut Tx<'_>, target: Target) {
        let mut reactions = tx.reactions();
        let ids: Vec<_> = reactions.by_target(target).collect();
        for id in ids {
            let _ = reactions.remove(id);
        }
    }
}

impl Queries for Reacting {
    fn get_reactions_for_target(
        &self,
        tx: &ReadTx<'_>,
        target: Target,
    ) -> Vec<GetReactionsForTargetRow> {
        let reactions = tx.reactions();
        in_creation_order(reactions.by_target(target))
            .into_iter()
            .filter_map(|reaction| {
                let row = reactions.get(reaction)?;
                Some(GetReactionsForTargetRow {
                    reaction,
                    reactor: *row.reactor(),
                    kind: row.kind().clone(),
                })
            })
            .collect()
    }

    fn get_reactions_by_user(
        &self,
        tx: &ReadTx<'_>,
        reactor: Person,
    ) -> Vec<GetReactionsByUserRow> {
        let reactions = tx.reactions();
        in_creation_order(reactions.by_reactor(reactor))
            .into_iter()
            .filter_map(|reaction| {
                let row = reactions.get(reaction)?;
                Some(GetReactionsByUserRow {
                    reaction,
                    target: *row.target(),
                    kind: row.kind().clone(),
                })
            })
            .collect()
    }

    fn count_by_kind(&self, tx: &ReadTx<'_>, target: Target) -> Vec<CountByKindRow> {
        let reactions = tx.reactions();
        let mut positions: HashMap<&Kind, usize> = HashMap::new();
        let mut rows: Vec<CountByKindRow> = Vec::new();
        for row in in_creation_order(reactions.by_target(target))
            .into_iter()
            .filter_map(|id| reactions.get(id))
        {
            let kind = row.kind();
            match positions.entry(kind) {
                Entry::Occupied(entry) => rows[*entry.get()].count.0 += 1,
                Entry::Vacant(entry) => {
                    entry.insert(rows.len());
                    rows.push(CountByKindRow {
                        kind: kind.clone(),
                        count: values::Count(1),
                    });
                }
            }
        }
        rows
    }

    fn has_reacted(&self, tx: &ReadTx<'_>, reactor: Person, target: Target, kind: Kind) -> Boolean {
        Boolean(
            tx.reactions()
                .find_by_reactor_and_target_and_kind(&reactor, &target, &kind)
                .is_some(),
        )
    }
}

fn in_creation_order(ids: impl Iterator<Item = ReactionId>) -> Vec<ReactionId> {
    let mut ids: Vec<_> = ids.collect();
    ids.sort_unstable_by_key(|&id| Ref::from(id));
    ids
}
