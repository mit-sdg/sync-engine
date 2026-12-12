# composition

A *concept* is a part of an app with its own data and operations.
An app can have several `.composition` files. They describe how the
generated app calls concept operations to answer requests from a
client, the *caller*.

Use the Rust function `composition::read` to check one file's syntax.
Use `composition::check` to check calls across files and find out
which error codes the app can return to the caller.

## Notebook

In Notebook, an example app, a writer supplies a name and the text of a
post. This is `draft.composition`. The `--` comments number the lines
so you can copy the file as shown.

```text
request draft(name, body) at "/draft"               --  1
  author = authorFor(name) otherwise UnknownAuthor  --  2
  post = Posting.create(author, body)               --  3
  answer (post)                                     --  4
                                                    --  5
reaction PrepareDraft                               --  6
  when Posting.create() : (post)                    --  7
  then                                              --  8
    Publishing.draft(item: post)                    --  9
      on AlreadyKnown: fail DraftExists             -- 10
                                                    -- 11
view authorFor(name) : optional (author)            -- 12
  author = Accounting.user(name)                    -- 13
```

The three lines at the left margin start *declarations*. The first defines
a *request*, a sequence of steps the caller can ask the app to run.
The address for `draft` is `/draft`.

Line 2 looks up the author by name. It calls `authorFor`, a *view*.
A view is a named read. On line 13 the view calls `Accounting.user`,
a *query* that reads data from the
[Accounting](../../fixtures/concepts/examples/Accounting.concept) concept.

A *row* is one record. Each named value in it is a *field*.
The view's `optional (author)` on line 12 means zero or one row
with one required field, `author`. If the query finds no user, the
view returns no row and `otherwise UnknownAuthor` ends the request.

An *action* can change data. Line 3 calls the
[Posting](../../fixtures/concepts/examples/Posting.concept) action
`create` with `author` and `body`. It returns a value that identifies
the new post.

A *reaction* runs in response to an event. Its *trigger* on line 7
matches a successful call to `Posting.create`. In
`when Posting.create() : (post)`, the empty `()` means the reaction
ignores both inputs. The `(post)` after the colon binds the output
to the local name `post` in the reaction.

The app runs `PrepareDraft` before the request continues to line 4.
On line 9 the reaction passes `post` to
[Publishing](../../fixtures/concepts/examples/Publishing.concept)
as the `item` to mark as a draft.

A *flow* groups work that commits or rolls back together. The request
and its `when` reaction share one flow. If `Publishing.draft` succeeds,
line 4 answers with `post` and the app commits both changes.

An action can decline a call with a *refusal*. If Publishing already
contains the item, `Publishing.draft` can return the refusal code
`AlreadyKnown`. Line 10 handles that refusal by ending the request
with the error code `DraftExists`. The app rolls back the whole flow,
including the new post.

Before line 2, the app decodes the caller's inputs. If decoding
fails, the app returns `BadInput` without running any request steps.

The picture starts after decoding succeeds. It traces the request on
the left, the reaction in the middle and the result on the right.
Follow blue for success or orange for an error. Line 8 (`then`)
introduces the step on line 9.

![Line 2 can end the request with UnknownAuthor. After line 3, the path runs the reaction's lines 7 and 9. If the call on line 9 refuses with AlreadyKnown, the handler on line 10 ends the request with DraftExists. Otherwise the request returns to line 4 and answers with post.](docs/images/request-paths.svg)

## What the checker needs

Posting needs an `Author` for each post. The app decides which
concept supplies that type. This is `Notebook.app`.

```text
app Notebook

concepts
  Accounting
  Posting [Author = Accounting.User]
  Publishing [Item = Posting.Post]
```

An *instance* is one use of a concept in the app. Notebook gives each
instance the same name as its concept. A *parameter* names a type the
app supplies to an instance. The brackets assign those types.

An operation's *signature* in its concept file lists its inputs and
any outputs. The checker uses the assignments in `Notebook.app` to
match the types across calls.

| Concept | Signature | Use in `draft.composition` |
| --- | --- | --- |
| Accounting | `user(Name) : optional (User)` | Line 13 takes a `Name` and returns an `Accounting.User` if it finds one. |
| Posting | `create(Author, Body) : (Post)` | With `Author = Accounting.User`, line 3 takes the user from `authorFor` and a `Body`. It returns a `Posting.Post`. |
| Publishing | `draft(Item)` | With `Item = Posting.Post`, line 9 accepts the new post. The action has no output. |

## What you get back

A *diagnostic* describes an error or warning and its position.
`composition::read` returns a `Reading`. Its `diagnostics` field lists
problems in source order. Its `composition` field holds the *written
composition*, the declarations the reader recognized with their source
positions.

A *schema* describes a concept's data and operations.
[`concept::read`](../concept/README.md) returns a schema for each valid
`.concept` file. Store the schemas in a `HashMap` keyed by concept name.
Pass the text of `Notebook.app` and the map to [`app::read`](../app/README.md).
On success, its `app` field holds the checked app, an `app::App`.

Once all the files read without errors, pass the written compositions
in file order, the checked app and the same map to `composition::check`.
It returns a `Checking` with diagnostics. Its `composition` field holds
a *checked program* only if checking finds no errors. Warnings alone
allow checking to succeed.

The checker infers `name: Name` by following `name` through `authorFor`
to the input of `Accounting.user`. It infers `body: Body` from the second
input of `Posting.create`. [`codegen`](../codegen/README.md) uses the checked
types and calls to generate Rust for the [engine](../engine/README.md).
You can inspect the possible paths through a request in the program's
*flow tree* without running the app.

## Check Notebook

First leave the missing author unhandled to see how the checker reports
the mistake. Then fix the request and print its flow tree.

### Create the example crate

Use Rust 1.100 and a C compiler. The parser's stack check depends on
`psm`, which builds native code. From the workspace root, run this
command. It creates a binary crate without printing anything on success.
The workspace's `crates/*` pattern includes it automatically. Cargo
adds `check-draft` to the workspace's `Cargo.lock` on the first build.

```sh
cargo new --quiet --bin --vcs none crates/check-draft
```

In `crates/check-draft/Cargo.toml`, add these lines under `[dependencies]`.

```toml
app = { path = "../app" }
composition = { path = "../composition" }
concept = { path = "../concept" }
```

### Set up the first run

Use paths relative to `crates/check-draft` for the remaining steps.

1. Save [Notebook.app](#what-the-checker-needs) as `src/Notebook.app`.
2. Save [draft.composition](#notebook) as `src/draft.composition`.
3. Replace line 2 with the line below. This variant is *Missing author*.

```text
  author = authorFor(name)                          --  2
```

### Print diagnostics and the flow tree

The program reads the three example concepts in the repository.
Both `concept` and `composition` re-export `source::Severity`, so one
`Severity::Error` test works for both readers.

For one file the reader returns each `Diagnostic` directly. The
checker wraps each diagnostic in a `CheckDiagnostic`. Its zero-based
`file` index identifies the file in the input list. The program prints
the file name and each diagnostic's `kind`, the stable name of the
problem.

Replace `src/main.rs` with this program.

```rust
use std::collections::HashMap;

use composition::Severity;

fn main() -> Result<(), &'static str> {
    let mut schemas = HashMap::new();
    for text in [
        include_str!("../../../fixtures/concepts/examples/Accounting.concept"),
        include_str!("../../../fixtures/concepts/examples/Posting.concept"),
        include_str!("../../../fixtures/concepts/examples/Publishing.concept"),
    ] {
        let reading = concept::read(text);
        if reading
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error)
        {
            return Err("Check the example concepts.");
        }
        let schema = reading.schema.ok_or("Missing concept schema")?;
        schemas.insert(schema.concept.clone(), schema);
    }
    let application = app::read(include_str!("Notebook.app"), &schemas);
    let app = application.app.ok_or("Check Notebook.app.")?;

    let files = ["draft.composition"];
    let reading = composition::read(include_str!("draft.composition"));
    for diagnostic in &reading.diagnostics {
        eprintln!("{} [{:?}] {diagnostic}", files[0], diagnostic.kind);
    }
    if reading
        .diagnostics
        .iter()
        .any(|d| d.severity == Severity::Error)
    {
        return Ok(());
    }

    let checking = composition::check(&[reading.composition], &app, &schemas);
    for item in checking.diagnostics {
        let diagnostic = item.diagnostic;
        eprintln!("{} [{:?}] {diagnostic}", files[item.file], diagnostic.kind);
    }
    if let Some(program) = checking.composition {
        print!("{}", program.flow_tree);
    }
    Ok(())
}
```

### Check the mistake

Run `cargo run --quiet` in `crates/check-draft`. The reader accepts
*Missing author*. The checker reports two errors. The program prints
them to standard error and writes nothing to standard output.
In the second message, “required part” means a required input.

```text
draft.composition [MissingOtherwise] 2:12: error: This step names a lookup without saying what happens when it is missing.
  Use `otherwise none`, `otherwise Code` in a request, or `if name = …`.
draft.composition [MissingArgument] 3:25: error: A possibly missing value cannot fill this required part in a step.
  Bind it with `otherwise Code` or test that it exists first.
```

`MissingOtherwise` points to `authorFor` at line 2, column 12. The
lookup can return no row. `MissingArgument` points to `author` at
line 3, column 25. `Posting.create` requires an author.

### Fix the request

Restore line 2 of `src/draft.composition` so a missing row ends the
request before the call.

```text
  author = authorFor(name) otherwise UnknownAuthor  --  2
```

Run `cargo run --quiet` again. The program prints the flow tree to
standard output and no diagnostics.

```text
-- Generated by sync-engine from the app's compositions. Do not edit.

request draft at "/draft"
  execute
    writes: Posting
    read authorFor
    lookup otherwise UnknownAuthor
    Posting.create writes Posting [1:3:10]
      when
        select PrepareDraft (all cases)
        execute PrepareDraft (then)
          writes: Publishing
          Publishing.draft writes Publishing [1:9:5]
            on AlreadyKnown: fail DraftExists
    answer
  answers with errors
    BadInput: request input decoding
    UnknownAuthor: written at 1:2:38
    DraftExists: written at 1:10:29
```

### Read the flow tree

The tree prints `file:line:column` with all three numbers starting at
1. For example, `[1:3:10]` points to `Posting.create` in the first file
(`files[0]`), line 3, column 10.

- `execute` starts the request's steps. `writes: Posting` lists the
  instances the request can change directly. `read authorFor` and
  `lookup otherwise UnknownAuthor` describe the lookup and its failure.
- Under `Posting.create`, `when` marks work the request waits for.
  A *case* here holds the local values for one run of a reaction's
  steps. `select PrepareDraft (all cases)` selects one case for each
  successful creation. Each case holds just `post`.
- `execute PrepareDraft (then)` runs the reaction's steps for each
  selected case. `writes: Publishing` belongs to the reaction.
  `[1:9:5]` locates the call that can change Publishing. The `on` line
  maps `AlreadyKnown` to `DraftExists`. On success, follow the indentation
  back to `answer` in the request.
- `answers with errors` lists possible error codes and their sources.
  The checker includes `BadInput` for every request. The two
  `written at` locations point to `UnknownAuthor` on line 2 and
  `DraftExists` on line 10.

## Further reading

[How the checker works](docs/how-it-checks.md) follows `draft.composition`
through type inference, missing values and reactions.
The [API reference](docs/reference.md) maps source text to Rust types
and fields. [How a flow runs](../../notes/compositions/02-language.md#9-how-a-flow-runs)
describes execution order and rollback in the generated app.

## Development

Use these commands at the workspace root to check the crate.

| Command | What to check |
| --- | --- |
| `cargo test -p composition` | All [tests](tests/) pass, including the [Commons gradebook and forum examples](../../fixtures/compositions/commons/) and [language examples](../../fixtures/compositions/examples/). |
| `cargo doc -p composition --no-deps` | Cargo generates `doc/composition/index.html` in the target directory. |

These commands replace the expected test output. Use them after a
deliberate change to the messages or the flow tree. Review the diff.

| Command | Files it rewrites |
| --- | --- |
| `UPDATE_EXPECTED=1 cargo test -p composition --test messages` | [Diagnostic snapshots](../../fixtures/compositions/bad/) |
| `UPDATE_EXPECTED=1 cargo test -p composition --test checked blog_files_check_together` | [Expected flow tree for the Blog app's requests, views and reactions](../../fixtures/compositions/examples/blog/flow-tree.expected) |
