# app

A *concept* is a part of an application with its own data and operations.
An *instance* is one use of a concept with its own state.
A [`.app` file](../../notes/compositions/01-application-file.md) lists
the instances and says which types they share. The Rust function
`app::read` checks the names in the file and rejects shared types that
the named instances don't own.

## Blog

In this shorter version of the [Blog example](../../fixtures/apps/examples/Blog.app),
users can flag posts and announcements. Line numbers start at 1 with
`app Blog` and count the blank line as line 2.

```text
app Blog

concepts
  Accounting
  Posting [Author = Accounting.User]
  Flagging [Reporter = Accounting.User, Target = Posting.Post or Announcements.Post]
  Posting as Announcements [Author = Accounting.User]
```

Each indented line declares one instance, including any assignments in
brackets. Blog uses [Posting](../../fixtures/concepts/examples/Posting.concept)
twice. Line 5 keeps the name `Posting`. On line 7, `as` names the second
instance `Announcements`. Each instance owns a separate set called `Posts`.

A *parameter* names a type the app supplies to a concept. The concept
declares its parameters in its header, as in `concept Posting [Author]`.
A *binding* fills a parameter with one or more types.

Each type in a binding pairs an instance name with a *member type*,
the type of one member of a set or sequence.
[Accounting](../../fixtures/concepts/examples/Accounting.concept)
on line 4 owns the set `Users`. Its member type is `User`, so line 5
binds `Author` to `Accounting.User`. Each post's author must be a user.

[Flagging](../../fixtures/concepts/examples/Flagging.concept) declares
`concept Flagging [Reporter, Target]` and owns the set `Flags`. On line 6,
each flag has a user as its reporter. The word `or` lets its target be
one post from either instance of Posting.

The picture shows which instances share users and which own posts.
Each gray dot represents a set member. Each arrow runs from a parameter
to a set whose members can fill it. The arrow from `Reporter` runs
across the top to `Users`.

![Blog's four instances. The Author parameters of Posting and Announcements and the Reporter parameter of Flagging point to the Users of Accounting. Target splits at or into one arrow to the Posts of Posting and one to the Posts of Announcements.](docs/images/blog-instances.svg)

## What the reader returns

[`concept::read`](../concept/README.md) checks one `.concept` file and
returns its *schema* in `reading.schema` if it recognizes the header.
The schema describes the concept's data and operations. Fix any errors
before using the schema because it can be incomplete.

Pass the `.app` text and a map of checked schemas to `app::read`.
Use `schema.concept` as the key in a
`std::collections::HashMap<String, concept::schema::Schema>`.
Both Posting instances use the same key, so Blog needs three schemas
for four instances. The app reader does no file I/O.

`app::read` returns an `app::Reading`. A *diagnostic* describes a problem
and gives its position. The app reader reports only errors. The concept
reader can also report warnings.

- On success, `reading.app` holds `Some(app)` and `reading.diagnostics`
  is empty. The checked `App` keeps instances, bindings and member types
  in source order.
- On error, `reading.app` is `None`. The reader lists the errors in
  `reading.diagnostics` in source order, each with a suggested fix.

Each `Name` stores its spelling in `text` and its position in `at`.
A `Binding` holds the parameter name and one `OwnedType` per member
type. The reader looks up the set name in the schema and stores it
in `OwnedType.set`. For `Accounting.User` that field holds `Users`.

## Checking Blog

The [workspace](../../README.md) requires Rust 1.100 and a C compiler.
The `pest` parser uses native code to check the remaining stack space.

1. Create the directory `crates/app/examples` in this workspace.
2. Save [Blog](#blog) as `crates/app/examples/Blog.app`.
3. Put this program in `crates/app/examples/read_blog.rs`.

If a concept file has errors or warnings, this program prints them
and returns from `main` before checking Blog. For Blog it prints either
the app errors or the bindings. The program exits with status 0 even
when it reports errors.

```rust
use std::collections::HashMap;

fn main() {
    let mut schemas = HashMap::new();
    for text in [
        include_str!("../../../fixtures/concepts/examples/Accounting.concept"),
        include_str!("../../../fixtures/concepts/examples/Posting.concept"),
        include_str!("../../../fixtures/concepts/examples/Flagging.concept"),
    ] {
        let reading = concept::read(text);
        if !reading.diagnostics.is_empty() {
            for diagnostic in reading.diagnostics {
                eprintln!("{diagnostic}");
            }
            return;
        }
        let Some(schema) = reading.schema else { return };
        schemas.insert(schema.concept.clone(), schema);
    }

    let reading = app::read(include_str!("Blog.app"), &schemas);
    for diagnostic in reading.diagnostics {
        eprintln!("{diagnostic}");
    }
    let Some(app) = reading.app else { return };
    for instance in app.instances {
        for binding in instance.bindings {
            println!("{}.{}", instance.name.text, binding.parameter.text);
            for ty in binding.types {
                println!("  {}.{} (set {})", ty.instance.text, ty.member.text, ty.set);
            }
        }
    }
}
```

From the workspace root, run `cargo run --quiet -p app --example read_blog`.
On standard output, each heading names an instance and a parameter.
The indented lines list the member types that fill it. Accounting has
no parameters, so the first heading belongs to Posting.

```text
Posting.Author
  Accounting.User (set Users)
Flagging.Reporter
  Accounting.User (set Users)
Flagging.Target
  Posting.Post (set Posts)
  Announcements.Post (set Posts)
Announcements.Author
  Accounting.User (set Users)
```

### A set name in a binding

The italic labels in these docs name variants of [Blog](#blog).
They need not match the [test fixture names](../../fixtures/apps/bad/).
For *Set name as target*, replace line 6 of `Blog.app` with this line.

```text
  Flagging [Reporter = Accounting.User, Target = Posting.Post or Announcements.Posts]
```

Run `cargo run --quiet -p app --example read_blog` again. The program
prints one diagnostic to standard error and nothing to standard output.
Positions use `line:column`, both starting at 1. Here `6:80` points to
the first letter of `Posts` in `Announcements.Posts`.

```text
6:80: error: `Announcements.Posts` does not name a member type that `Announcements` owns.
  Use the member type of a top-level set the instance owns, as in `Posting.Post`.
```

Change `Announcements.Posts` back to `Announcements.Post` to supply
the member type.

## How the build uses the checked app

You only need `concept` and `app` to check Blog. When you generate Rust,
the [code generator](../codegen/README.md) also checks *compositions*,
which describe how instances work together. It passes the compositions,
checked app and schemas to [`composition::check`](../composition/README.md)
to check calls to the instances.

## Further reading

[How the app reader checks bindings](docs/how-it-reads.md) explains how
the reader resolves names and which errors it reports together.

## Development

These workspace commands check the reader and build its Rust API documentation.

| Command | What to check |
| --- | --- |
| `cargo test -p app` | The [reader tests](tests/read.rs) pass and the [messages](tests/messages.rs) match the [expected diagnostics](../../fixtures/apps/bad/). |
| `cargo doc -p app --no-deps` | Cargo generates `doc/app/index.html` in the target directory. |
