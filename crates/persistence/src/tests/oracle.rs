use engine::{Store, wire::WireCx};

use super::*;

#[path = "../../../engine/tests/support/replay_oracle.rs"]
mod comparison;
use comparison::{Boundary, assert_matches, stored_snapshot};

pub(super) fn recovered_at(directory: &Path, boundary: &Boundary, snapshot: &Snapshot) {
    let (id, loaded) = read_store(directory).unwrap();
    compare(boundary, snapshot, id, loaded, "fresh load");
}

pub(super) fn store_boundary(store: &Store, schema: SchemaDescription, trace: TraceId) -> Boundary {
    let sequences = store.sequences();
    assert_eq!(sequences.committed, sequences.durable);
    Boundary {
        store: store.store_id().unwrap(),
        sequence: sequences.durable,
        now: store.committed_now(),
        trace,
        schema,
    }
}

pub(super) fn finish_store(
    dir: &Directory,
    store: Store,
    wire: &WireCx,
    schema: SchemaDescription,
    trace: TraceId,
) {
    let boundary = store_boundary(&store, schema, trace);
    let live = store.snapshot(wire).unwrap();
    drop(store);
    recovered_at(&dir.0, &boundary, &live);
}

pub(super) enum View {
    Prefix,
    Snapshot,
}

pub(super) fn rollover(
    journal: &FileJournal<impl FileLayer + Send>,
    sequence: u64,
    snapshot: &Snapshot,
    view: View,
) {
    let directory = &journal.directory;
    let id = journal.store_id().unwrap();
    let boundary = Boundary {
        store: id,
        sequence,
        now: sequence,
        trace: TraceId(sequence - 1),
        schema: schema(),
    };
    compare_boundary(directory, &boundary, snapshot, view);
}

pub(super) fn compare_boundary(
    directory: &Path,
    boundary: &Boundary,
    snapshot: &Snapshot,
    view: View,
) {
    let sequence = boundary.sequence;
    let mut files = catalog(directory).unwrap();
    let label = match view {
        View::Prefix => {
            files.snapshots.retain(|file| file.sequence < sequence);
            "fresh prefix replay"
        }
        View::Snapshot => {
            files.snapshots.retain(|file| file.sequence == sequence);
            assert_eq!(files.snapshots.len(), 1);
            "published snapshot"
        }
    };
    let history = recovery::scan(directory, &files, Scan::State { until: sequence }).unwrap();
    let id = history.id.unwrap();
    compare(
        boundary,
        snapshot,
        id,
        history.into_state().unwrap().unwrap(),
        label,
    );
}

fn compare(boundary: &Boundary, live: &Snapshot, id: StoreId, loaded: LoadedState, label: &str) {
    assert_eq!(*boundary, Boundary::loaded(id, &loaded), "{label} metadata");
    assert_matches(boundary, live, &stored_snapshot(&loaded), label);
}
