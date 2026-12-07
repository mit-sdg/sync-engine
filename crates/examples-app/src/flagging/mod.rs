pub mod values;

include!(concat!(env!("OUT_DIR"), "/flagging.rs"));

pub struct Flagging {
    missing_details: FlagDetailsRow,
}

impl Flagging {
    /// Supplies the app's fallback for the exactly-one flag details query.
    pub fn new(missing_details: FlagDetailsRow) -> Self {
        Self { missing_details }
    }
}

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
        flags
            .add(Flag {
                reporter,
                target,
                reason,
                stage: FlagStage::Open,
            })
            // An allocation fault is recorded on the flow and takes precedence.
            .map_err(|_| FlagRefusal::AlreadyOpen)
    }

    fn uphold(&self, tx: &mut Tx<'_>, flag: FlagId) {
        tx.flags().set_stage(flag, FlagStage::Upheld);
    }

    fn dismiss(&self, tx: &mut Tx<'_>, flag: FlagId, explanation: values::Explanation) {
        tx.flags()
            .set_stage(flag, FlagStage::Dismissed { explanation });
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

    fn flag_details(&self, tx: &ReadTx<'_>, flag: FlagId) -> FlagDetailsRow {
        if let Some(row) = tx.flags().get(flag) {
            FlagDetailsRow {
                target: *row.target(),
                stage: row.stage().kind(),
            }
        } else {
            FlagDetailsRow {
                target: self.missing_details.target,
                stage: self.missing_details.stage,
            }
        }
    }
}
