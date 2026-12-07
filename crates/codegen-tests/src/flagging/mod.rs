pub mod values;

include!(concat!(env!("OUT_DIR"), "/flagging.rs"));

pub struct Flagging;

impl Actions for Flagging {
    fn flag(
        &self,
        tx: &mut Tx<'_>,
        reporter: Reporter,
        target: Target,
        reason: values::Reason,
    ) -> Result<FlagId, FlagRefusal> {
        let mut flags = tx.flags();
        if flags
            .find_open_by_reporter_and_target(&reporter, &target)
            .is_some()
        {
            return Err(FlagRefusal::AlreadyOpen);
        }
        Ok(flags.add(Flag {
            reporter,
            target,
            reason,
            stage: FlagStage::Open,
        }))
    }

    fn uphold(&self, tx: &mut Tx<'_>, flag: FlagId) -> Result<(), UpholdRefusal> {
        let mut flags = tx.flags();
        if !flags
            .get(flag)
            .is_some_and(|row| row.stage().kind() == Stage::Open)
        {
            return Err(UpholdRefusal::NotOpen);
        }
        flags.set_stage(flag, FlagStage::Upheld);
        Ok(())
    }

    fn dismiss(
        &self,
        tx: &mut Tx<'_>,
        flag: FlagId,
        explanation: values::Explanation,
    ) -> Result<(), DismissRefusal> {
        let mut flags = tx.flags();
        if !flags
            .get(flag)
            .is_some_and(|row| row.stage().kind() == Stage::Open)
        {
            return Err(DismissRefusal::NotOpen);
        }
        flags.set_stage(flag, FlagStage::Dismissed { explanation });
        Ok(())
    }
}

impl Queries for Flagging {
    fn open(&self, tx: &ReadTx<'_>) -> Vec<OpenRow> {
        let flags = tx.flags();
        flags
            .open()
            .filter_map(|flag| {
                let row = flags.get(flag)?;
                Some(OpenRow {
                    flag,
                    target: *row.target(),
                    reason: row.reason().clone(),
                })
            })
            .collect()
    }

    fn flag_details(&self, tx: &ReadTx<'_>, flag: FlagId) -> Option<FlagDetailsRow> {
        let flags = tx.flags();
        let row = flags.get(flag)?;
        Some(FlagDetailsRow {
            target: *row.target(),
            stage: row.stage().kind(),
        })
    }
}
