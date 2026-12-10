pub mod values;

include!(concat!(env!("OUT_DIR"), "/locking.rs"));

use values::Boolean;

/// Locks on individual targets.
pub struct Locking;

impl Actions for Locking {
    fn lock(&self, tx: &mut Tx<'_>, target: Target) -> Result<(), LockRefusal> {
        let at = tx.now();
        let mut locks = tx.locks();
        if locks.find_by_target(&target).is_some() {
            return Err(LockRefusal::TargetAlreadyLocked);
        }
        locks.append(Lock {
            target,
            locked_at: at,
        });
        Ok(())
    }

    fn unlock(&self, tx: &mut Tx<'_>, target: Target) -> Result<(), UnlockRefusal> {
        let mut locks = tx.locks();
        let id = locks
            .find_by_target(&target)
            .ok_or(UnlockRefusal::TargetNotLocked)?;
        let _ = locks.remove(id);
        Ok(())
    }
}

impl Queries for Locking {
    fn is_locked(&self, tx: &ReadTx<'_>, target: Target) -> Boolean {
        Boolean(tx.locks().find_by_target(&target).is_some())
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
