# app

`app` reads a `.app` file and checks it against the concept schemas you
supply. The file names each concept instance and fills every parameter
with the member type of an owned set, or a list of such types joined by
`or`. An `as` name gives an instance its own name and state. The crate does
not read compositions or generate Rust.

## Read an application

Pass the file text and a map of checked schemas keyed by concept name to
`app::read`. Obtain the schemas with `concept::read` and resolve concept
errors before passing them to the app reader. Write names exactly as they
appear in the supplied schemas, including any accents.

With the schemas for Accounting and Posting, this file reads with no
diagnostics:

```text
app Blog

concepts
  Accounting
  Posting [Author = Accounting.User]
```

The checked app contains two instances, `Accounting` and `Posting`, in
that order. Posting's `Author` binding points to the `User` member type of
Accounting's `Users` set. The names carry their positions in the app file.
Bindings and alternatives also stay in the order written.

`Reading.app` contains the checked application only if there are no errors.
`Reading.diagnostics` contains the errors in source order, each with a
stable kind, a position, and a hint. The reader performs no file I/O.

See the [application file design](../../notes/compositions/01-application-file.md)
for the binding rules.

## Tests

Run `cargo test -p app` to check the [Blog example](../../fixtures/apps/examples/Blog.app)
and [diagnostic snapshots](../../fixtures/apps/bad/).
