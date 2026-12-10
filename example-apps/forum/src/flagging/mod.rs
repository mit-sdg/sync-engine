pub mod values;

include!(concat!(env!("OUT_DIR"), "/flagging.rs"));

use std::{cmp::Reverse, collections::HashMap};

use values::Reason;

/// Reports and their moderation stages.
pub struct Flagging;

impl Actions for Flagging {
    fn flag(
        &self,
        tx: &mut Tx<'_>,
        reporter: User,
        target: Target,
        reason: Reason,
    ) -> Result<FlagId, FlagRefusal> {
        let at = tx.now();
        let mut flags = tx.flags();
        if flags
            .find_open_by_reporter_and_target(&reporter, &target)
            .is_some()
        {
            return Err(FlagRefusal::FlagAlreadyExists);
        }
        Ok(flags.append(Flag {
            reporter,
            target,
            reason,
            created_at: at,
            stage: FlagStage::Open,
        }))
    }

    fn uphold(&self, tx: &mut Tx<'_>, target: Target) -> Result<(), UpholdRefusal> {
        settle(tx, target, FlagStage::Upheld).ok_or(UpholdRefusal::NoOpenFlags)
    }

    fn dismiss(&self, tx: &mut Tx<'_>, target: Target) -> Result<(), DismissRefusal> {
        settle(tx, target, FlagStage::Dismissed).ok_or(DismissRefusal::NoOpenFlags)
    }

    fn clear_target(&self, tx: &mut Tx<'_>, target: Target) {
        let mut flags = tx.flags();
        let ids: Vec<_> = flags.by_target(target).collect();
        for id in ids {
            let _ = flags.remove(id);
        }
    }
}

impl Queries for Flagging {
    fn get_open_targets(&self, tx: &ReadTx<'_>) -> Vec<GetOpenTargetsRow> {
        let flags = tx.flags();
        let mut positions = HashMap::new();
        let mut rows: Vec<GetOpenTargetsRow> = Vec::new();
        for flag in flags
            .iter()
            .filter_map(|id| flags.get(id))
            .filter(|flag| flag.stage().kind() == Stage::Open)
        {
            let target = *flag.target();
            let index = *positions.entry(target).or_insert_with(|| {
                rows.push(GetOpenTargetsRow {
                    target,
                    count: values::Count(0),
                });
                rows.len() - 1
            });
            rows[index].count.0 += 1;
        }
        rows.sort_by_key(|row| Reverse(row.count));
        rows
    }

    fn get_flags(&self, tx: &ReadTx<'_>, target: Target) -> Vec<GetFlagsRow> {
        let flags = tx.flags();
        flags
            .iter()
            .filter_map(|flag| {
                let row = flags.get(flag)?;
                (*row.target() == target).then(|| GetFlagsRow {
                    flag,
                    reporter: *row.reporter(),
                    reason: row.reason().clone(),
                    stage: row.stage().kind(),
                    created_at: *row.created_at(),
                })
            })
            .collect()
    }
}

fn settle(tx: &mut Tx<'_>, target: Target, stage: FlagStage) -> Option<()> {
    let mut flags = tx.flags();
    let open: Vec<_> = flags
        .by_target(target)
        .filter(|&id| {
            flags
                .get(id)
                .is_some_and(|row| row.stage().kind() == Stage::Open)
        })
        .collect();
    if open.is_empty() {
        return None;
    }
    for id in open {
        flags.set_stage(id, stage.clone());
    }
    Some(())
}
