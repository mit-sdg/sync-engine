pub mod values;

include!(concat!(env!("OUT_DIR"), "/locking.rs"));

use values::{Boolean, Time};

/// Locks on individual targets.
pub struct Locking;

impl Actions for Locking {
    fn lock(&self, tx: &mut Tx<'_>, target: Target, at: Time) -> Result<Target, LockRefusal> {
        let mut locks = tx.locks();
        if locks.find_by_target(&target).is_some() {
            return Err(LockRefusal::TargetAlreadyLocked);
        }
        locks.append(Lock {
            target,
            locked_at: at,
        });
        Ok(target)
    }

    fn unlock(&self, tx: &mut Tx<'_>, target: Target) -> Result<Target, UnlockRefusal> {
        let mut locks = tx.locks();
        let id = locks
            .find_by_target(&target)
            .ok_or(UnlockRefusal::TargetNotLocked)?;
        let _ = locks.remove(id);
        Ok(target)
    }
}

impl Queries for Locking {
    fn is_locked(&self, tx: &ReadTx<'_>, target: Target) -> Boolean {
        tx.locks().find_by_target(&target).is_some()
    }

    fn get_locked(&self, tx: &ReadTx<'_>) -> Vec<GetLockedRow> {
        let locks = tx.locks();
        locks
            .iter()
            .filter_map(|id| {
                let row = locks.get(id)?;
                Some(GetLockedRow {
                    target: *row.target(),
                    locked_at: *row.locked_at(),
                })
            })
            .collect()
    }
}
