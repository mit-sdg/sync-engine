//! Transactional delivery of generated reaction payloads.

use crate::{
    Code, Failure, Fault, Flow, Key, Relations, Store, Table, TableOrder, TableSource, TraceId,
    wire::{Value, Wire, WireCx},
};

use super::{Exit, Traces, request_end, traces::RETAINED_FAULTS};

pub(crate) const PENDING_AFTER: &str = "$after.pending";

crate::wire_fields! {
    /// Historical details of a failed after run.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct FailedAfter {
        reaction: String => required("reaction"),
        payload: Value => required("payload"),
        error: String => required("error"),
        now: u64 => required("now"),
        seed: u64 => required("seed"),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AfterOutcome {
    Blocked {
        reaction: &'static str,
        run: u64,
        fault: Fault,
    },
    Done {
        reaction: &'static str,
        watermark: u64,
    },
    Failed {
        reaction: &'static str,
        watermark: u64,
        trace: TraceId,
        now: u64,
        seed: u64,
    },
}

/// Pending and failed reaction payloads in their delivery order.
pub struct AfterQueue<T> {
    pending: Table<T>,
    failed: Table<FailedAfter>,
}

impl<T: Clone + Send + Sync + 'static> AfterQueue<T> {
    pub fn new(store: &mut Store) -> Result<Self, Fault> {
        const PENDING: Key = Key::new("Pending after runs");
        const FAILED: Key = Key::new("Failed after runs");
        let relations = Relations::new(store, &[PENDING, FAILED]);
        Ok(Self {
            pending: Table::new(
                store,
                relations,
                PENDING,
                TableOrder::Seq,
                TableSource::Owned,
                |_, _, _, _| {},
            )?,
            failed: Table::new(
                store,
                relations,
                FAILED,
                TableOrder::Seq,
                TableSource::Parameter,
                |_, _, _, _| {},
            )?,
        })
    }

    pub fn persist(&self, store: &mut Store, wire: &mut WireCx) -> Result<(), Fault>
    where
        T: Wire + PartialEq,
    {
        let origin = self
            .pending
            .origin()
            .ok_or_else(|| Fault::execution("after queue origin"))?;
        wire.register_origin(PENDING_AFTER, origin)
            .map_err(|_| Fault::execution("after queue origin"))?;
        self.pending.persist(store, PENDING_AFTER);
        self.failed.persist(store, "$after.failed");
        Ok(())
    }

    pub fn describe(
        schema: &mut crate::persistence::SchemaDescription,
        payloads: Vec<crate::persistence::AfterPayload>,
    ) {
        use crate::persistence::{Block, BlockKind, Collection, Row};

        schema.after_payloads = payloads;

        schema
            .parameters
            .push(("$after.Run".into(), vec![PENDING_AFTER.into()]));
        for (name, kind) in [
            (PENDING_AFTER, BlockKind::Owned(Collection::Seq)),
            (
                "$after.failed",
                BlockKind::Parameter {
                    collection: Collection::Seq,
                    parameter: "$after.Run".into(),
                },
            ),
        ] {
            schema.blocks.push(Block {
                name: name.into(),
                kind,
                row: Row::default(),
            });
        }
    }

    pub fn enqueue(&self, flow: &mut Flow<'static>, run: T) -> bool {
        self.pending.tx(flow).add(run);
        !flow.faulted()
    }

    pub fn has_pending(&self, store: &Store) -> bool {
        store
            .read(0, |flow| {
                Ok::<_, Code>(self.pending.read(flow).iter().next().is_some())
            })
            .unwrap_or(false)
    }

    pub fn pending(&self, store: &Store) -> Result<Vec<T>, Fault> {
        snapshot(self.pending, store)
    }

    pub fn failed(&self, store: &Store) -> Result<Vec<FailedAfter>, Fault> {
        snapshot(self.failed, store)
    }

    pub fn drain(
        &self,
        store: &mut Store,
        traces: &Traces,
        (now, seed): (u64, u64),
        wire: &WireCx,
        name: fn(&T) -> &'static str,
        run: impl FnMut(&mut Flow<'static>, &T) -> Result<(), Exit>,
    ) -> Vec<AfterOutcome>
    where
        T: Wire,
    {
        self.drain_with(store, traces, |_| Some((now, seed)), wire, name, run)
    }

    pub fn drain_with(
        &self,
        store: &mut Store,
        traces: &Traces,
        mut next: impl FnMut(&mut Store) -> Option<(u64, u64)>,
        wire: &WireCx,
        name: fn(&T) -> &'static str,
        mut run: impl FnMut(&mut Flow<'static>, &T) -> Result<(), Exit>,
    ) -> Vec<AfterOutcome>
    where
        T: Wire,
    {
        let mut outcomes = Vec::new();
        loop {
            let pending = store.read(0, |flow| {
                let pending = self.pending.read(flow);
                Ok::<_, Code>(
                    pending
                        .iter()
                        .next()
                        .and_then(|id| pending.get(id).cloned().map(|payload| (id, payload))),
                )
            });
            let Ok(Some((id, payload))) = pending else {
                break;
            };
            let Some((now, seed)) = next(store) else {
                break;
            };
            let now = store.read_now(now);
            let reaction = name(&payload);
            let before = store.sequences().committed;
            let result = store.named_flow(reaction, now, seed, |flow| {
                let result = run(flow, &payload);
                request_end(flow, result)?;
                self.pending.tx(flow).remove(id);
                Ok(())
            });
            match result {
                Ok(()) => outcomes.push(AfterOutcome::Done {
                    reaction,
                    watermark: store.sequences().committed,
                }),
                Err(error) => {
                    let fault = flow_fault(error);
                    let error = fault.to_string();
                    let trace = traces.record(fault, now, seed);
                    outcomes.push(AfterOutcome::Failed {
                        reaction,
                        watermark: before,
                        trace,
                        now,
                        seed,
                    });
                    if let Some(fault) = store.stopped() {
                        outcomes.push(AfterOutcome::Blocked {
                            reaction,
                            run: id.number,
                            fault: fault.clone(),
                        });
                        break;
                    }
                    let stored = store.stored_wire(wire);
                    let encoded = payload.encode(&stored);
                    let payload = encoded
                        .field("payload")
                        .ok()
                        .flatten()
                        .cloned()
                        .unwrap_or(encoded);
                    if stored.invalid_encoding().is_some() {
                        let fault = Fault::execution("encode failed after run");
                        traces.record(fault.clone(), now, seed);
                        outcomes.push(AfterOutcome::Blocked {
                            reaction,
                            run: id.number,
                            fault,
                        });
                        break;
                    }
                    let archived = store.named_flow(reaction, now, seed, |flow| {
                        let mut failed = self.failed.tx(flow);
                        let oldest = failed.iter().next();
                        if let Some(oldest) = oldest
                            && failed.iter().count() == RETAINED_FAULTS
                        {
                            failed.remove(oldest);
                        }
                        failed.set(
                            id,
                            FailedAfter {
                                reaction: reaction.into(),
                                payload,
                                error,
                                now,
                                seed,
                            },
                        );
                        self.pending.tx(flow).remove(id);
                        Ok::<_, Code>(())
                    });
                    if let Err(error) = archived {
                        let fault = flow_fault(error);
                        traces.record(fault.clone(), now, seed);
                        outcomes.push(AfterOutcome::Blocked {
                            reaction,
                            run: id.number,
                            fault,
                        });
                        break;
                    }
                }
            }
        }
        outcomes
    }
}

fn snapshot<T: Clone + Send + Sync + 'static>(
    table: Table<T>,
    store: &Store,
) -> Result<Vec<T>, Fault> {
    store
        .read(0, |flow| {
            let rows = table.read(flow);
            Ok(rows.iter().filter_map(|id| rows.get(id).cloned()).collect())
        })
        .map_err(flow_fault)
}

fn flow_fault(error: Failure<Code>) -> Fault {
    match error {
        Failure::Fault(fault) => fault,
        Failure::Refused(code) => Fault::execution(code),
    }
}
