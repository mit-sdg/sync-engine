# Names, files, and crates

**Decided with the lead designer on 2026-12-07.**

"Sync" no longer names anything in the language (synchronizations became
reactions, requests, and views), so the repository drops it everywhere except
the product name, which may change later.

| Kind of file | Holds | Read by |
| --- | --- | --- |
| `Posting.concept` | one concept: purpose, principle, state, actions, queries | the `concept` crate (formerly `spec`) |
| `Blog.app` | the app's header and the concepts it uses, with their parameters | the `app` crate |
| `*.composition` | reactions, requests, views, computations, constants | the `composition` crate |

The `.app` file is separate so an app can be read without its compositions
(for example, by a tool that builds compositions visually).

| Crate | Purpose |
| --- | --- |
| `source` | what all three readers share: positions, the layout reader (two or four spaces, `--` comments), diagnostics and how they print |
| `concept` | reads and checks `.concept` files into a concept schema |
| `app` | reads and checks the `.app` file, given the concept schemas |
| `composition` | reads and checks `.composition` files, given the app and the concept schemas |
| `codegen` | generates Rust from the checked concepts and app |
| `engine` | runs flows; registers and runs compositions |
| `codegen-tests` | the test application for generated code (formerly `examples`, before that `examples-app`) |

Each crate is like a concept: one purpose, its own data types, one public
entry point, no reaching into another crate's internals; they exchange plain
data, and the build step is the one place that wires them together. The
engine's own runtime features (Requesting, `after` runs, startup, later
timing) are written as built-in concepts with `.concept` specifications,
using the same store, promises, and persistence as any concept.

**Requests are transport-neutral:** a request is shorthand for the built-in
Requesting concept; transports (HTTP, a command line, WebSockets) are
separate drivers.

**Commons modeling** (for the port): the forum is a typed identity (a
Hosting concept); course records use typed identities; task lists store their
members as users; closed sets of strings become classifications.

**Where files live** (decided 2026-12-07): test data shared by the crates'
tests goes under `fixtures/` (`fixtures/concepts/{examples,bad}`,
`fixtures/apps/{examples,bad}`, `fixtures/compositions/{examples,bad,grammar,commons}`);
an example app is a crate under `example-apps/`, with its source beside it
(`example-apps/forum/app/`: `Forum.app`, `concepts/`, `compositions/`);
`crates/` holds only the engine's own crates (decided 2026-12-07, the lead
designer); the crate that compiles and runs generated code for the example
concepts and the Blog app is test infrastructure, `crates/codegen-tests`
(renamed from `examples`, 2026-12-07). The repository's root keeps only the README, the workspace files,
`crates/`, `example-apps/`, `fixtures/`, and `notes/`, so users do not land on
test data first.
