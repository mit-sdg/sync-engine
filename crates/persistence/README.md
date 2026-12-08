# persistence

`persistence` saves an engine application's writing flows in a local data
directory on Unix. It holds an exclusive lock while the application owns
the journal. The crate is early and unpublished.

## Open a journal

Call `persistence::open(directory)` and pass the returned
`Box<dyn engine::persistence::Journal + Send>` to the generated
`App::start`. The parent directory must already exist. A new data
directory is created with owner-only permissions. Startup restores committed
state, checks the application's promises, and publishes any startup
changes. Request a snapshot with `app.checkpoint()?` between flows.

Run the read-only command against a store that has started at least once.

```sh
cargo run -q -p persistence -- verify ./data --expect 1
cargo run -q -p persistence -- dump ./data --until 1
```

After a store's first commit, `verify` prints
`Recoverable through sequence 1`. Use `log ./data` for one JSON object per
retained writing flow, including the sequence, request, time, and trace.
Use `dump ./data` for the latest recoverable state.

A copied directory can end during an append. The command reports a
damaged tail or fallback snapshot on stderr. A recoverable prefix exits
successfully. Gaps, missing successor segments, and mixed store IDs cause
verification to fail. Verification can establish the copied prefix.
A later commit or file absent from the whole copy leaves no evidence of
its existence. Pass an independently recorded sequence to `--expect`
to make a shorter copy fail verification. Verification also checks
stored identity counters and sequence orders. The app checks its
promises at startup. Keep backups private because they contain application state.

## Format and development

- [Format version 2](FORMAT.md)
- [Persistence design](../../notes/engine/08-persistence.md)
- `cargo test -p persistence` runs the disk, crash, corruption, and command tests. Put Bun on `PATH` for the independent format reader.
- `cargo test -p forum wire_replay` exercises the Commons fixtures with the file journal.
