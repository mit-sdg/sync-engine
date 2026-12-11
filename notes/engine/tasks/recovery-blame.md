# Task: recovery names the record that broke a promise

Recovery checks each record's identities and order edits as it replays.
Row values and the other promises are checked over the final state: in
`StateBuilder::finish` (`crates/engine/src/persistence/state.rs`) and when
the loaded state is decoded and checked by the app. A failure there is
reported at the replay base (`History::into_state` in
`crates/persistence/src/recovery.rs`), not at the record that caused it.
For example, a log whose last record clears a required singleton fails
naming the snapshot it started from.

## What to build

- **Track writes during replay.** For each row and singleton, recovery
  remembers the last record that wrote it: its location, the same
  `JournalLocation` replay errors use. Keep it beside the row in the builder,
  not in a second map keyed by row, so the cost stays one small value per row.
- **Name that record in final-state failures.** When a check finds a problem
  with a row or singleton, the error names the last record that wrote it. A
  row nothing in the log touched came from the snapshot or checkpoint, so its
  error names that.
  - This covers the checks in `finish`, decoding a row value, and the commit
    promises checked over the loaded state: references, required fields,
    subset-typed fields, and uniqueness.
  - A uniqueness collision names the later of the two records.
- **Keep the rest.** Checks stay over the final state, as now, and their
  messages keep their wording apart from the location. No format change.

## Tests

- A log whose last record clears a required singleton fails naming that
  record.
- A log where record 2 leaves a dangling reference and record 3 is
  unrelated names record 2.
- A malformed row value written at record 2 and unchanged afterwards names
  record 2.
- A failure in a row untouched since the snapshot names the snapshot.
- Recovery time on the forum's largest test store stays within noise; report
  it.

## Rules and done means

Follow `AGENTS.md` and `notes/engine/code-guidelines.md`. No new dependencies.
Don't commit, push, or edit `notes/`. Workspace tests three runs in a row,
clippy with `-D warnings`, `fmt --check`, docs; no benchmarks. Report what you
built, net lines, and every check that now names a record.
