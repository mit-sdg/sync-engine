//! Transactional delivery of generated reaction payloads.

use crate::{
    Code, Failure, Fault, Flow, Key, Relations, Store, Table, TableOrder, TableSource, TraceId,
    wire::{BadInput, Shape, Value, Wire, WireCx},
};

use super::{Exit, Traces, request_end, traces::RETAINED_FAULTS};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailedAfter<T> {
    pub run: T,
    pub trace: TraceId,
}

impl<T: Wire> Wire for FailedAfter<T> {
    fn shape() -> Shape {
        Shape::Row(vec![("run", T::shape()), ("trace", TraceId::shape())])
    }

    fn encode(&self, wire: &WireCx) -> Value {
        crate::wire::object_from([
            ("run", self.run.encode(wire)),
            ("trace", self.trace.encode(wire)),
        ])
    }

    fn decode(value: &Value, wire: &WireCx) -> Result<Self, BadInput> {
        Ok(Self {
            run: T::decode(value.required_field("run")?, wire)?,
            trace: TraceId::decode(value.required_field("trace")?, wire)?,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AfterOutcome {
    Done {
        reaction: &'static str,
    },
    Failed {
        reaction: &'static str,
        trace: TraceId,
        now: u64,
        seed: u64,
    },
}

/// Pending and failed reaction payloads in their delivery order.
pub struct AfterQueue<T> {
    pending: Table<T>,
    failed: Table<FailedAfter<T>>,
}

impl<T: Clone + 'static> AfterQueue<T> {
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
        T: Wire,
    {
        let origin = self
            .pending
            .origin()
            .ok_or_else(|| Fault::execution("after queue origin"))?;
        wire.register_origin("$after.pending", origin)
            .map_err(|_| Fault::execution("after queue origin"))?;
        self.pending.persist(store, "$after.pending");
        self.failed.persist(store, "$after.failed");
        Ok(())
    }

    pub fn describe(schema: &mut crate::persistence::SchemaDescription) {
        use crate::persistence::{Block, BlockKind, Collection, Row};

        for (name, kind) in [
            ("$after.pending", BlockKind::Owned(Collection::Seq)),
            ("$after.failed", BlockKind::Parameter(Collection::Seq)),
        ] {
            schema.blocks.push(Block {
                name: name.into(),
                kind,
                row: Row::default(),
            });
        }
    }

    pub fn enqueue(&self, flow: &mut Flow, run: T) -> bool {
        self.pending.tx(flow).add(run);
        !flow.faulted()
    }

    pub fn pending(&self, store: &mut Store) -> Result<Vec<T>, Fault> {
        snapshot(self.pending, store)
    }

    pub fn failed(&self, store: &mut Store) -> Result<Vec<FailedAfter<T>>, Fault> {
        snapshot(self.failed, store)
    }

    pub fn drain(
        &self,
        store: &mut Store,
        traces: &mut Traces,
        now: u64,
        seed: u64,
        name: fn(&T) -> &'static str,
        run: impl FnMut(&mut Flow, &T) -> Result<(), Exit>,
    ) -> Vec<AfterOutcome> {
        self.drain_with(store, traces, || Some((now, seed)), name, run)
    }

    pub fn drain_with(
        &self,
        store: &mut Store,
        traces: &mut Traces,
        mut next: impl FnMut() -> Option<(u64, u64)>,
        name: fn(&T) -> &'static str,
        mut run: impl FnMut(&mut Flow, &T) -> Result<(), Exit>,
    ) -> Vec<AfterOutcome> {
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
            let Some((now, seed)) = next() else {
                break;
            };
            let reaction = name(&payload);
            let result = store.named_flow(reaction, now, seed, |flow| {
                let result = run(flow, &payload);
                request_end(flow, result)?;
                self.pending.tx(flow).remove(id);
                Ok(())
            });
            match result {
                Ok(()) => outcomes.push(AfterOutcome::Done { reaction }),
                Err(error) => {
                    let trace = traces.record(flow_fault(error), now, seed);
                    outcomes.push(AfterOutcome::Failed {
                        reaction,
                        trace,
                        now,
                        seed,
                    });
                    if store.stopped().is_some() {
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
                                run: payload,
                                trace,
                            },
                        );
                        self.pending.tx(flow).remove(id);
                        Ok::<_, Code>(())
                    });
                    if let Err(error) = archived {
                        traces.record(flow_fault(error), now, seed);
                        break;
                    }
                }
            }
        }
        outcomes
    }
}

fn snapshot<T: Clone + 'static>(table: Table<T>, store: &mut Store) -> Result<Vec<T>, Fault> {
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
