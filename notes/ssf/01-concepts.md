# What a concept is

## User side

A concept is two files, side by side:

```text
concepts/commenting/
  Commenting.md    the specification
  commenting.rs    the implementation
```

- **The specification is the source of truth.** It says what the concept is:
  its purpose, its state, its actions, and its queries. People read it and
  write it.
- **The implementation is Rust.** It supplies what the specification does not
  say, such as how an action computes its result.

The current specification format is clunky in places. It will be redesigned
as its own piece.

## Engine side

- **At build time,** the engine reads the specification and generates the Rust
  types the implementation must use: inputs, outputs, refusal codes, and one
  type per state declaration. If the Rust disagrees with the specification, the
  build fails. The two cannot drift apart.
- **At startup,** it creates storage for each concept's state and registers
  its actions and queries by name.
- **At runtime,** it calls the Rust code inside the flow's transaction. That
  code can reach only its own concept's state. The engine records each call
  and its outcome, so reactions can match on them.
