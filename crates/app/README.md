# app

A concept is a part of an application with its own data and operations.
An instance is one use of a concept with its own state.
A [`.app` file](../../notes/compositions/01-application-file.md) lists
the instances and the types they supply. The Rust function `app::read`
checks the names and types in that file.

## Blog

In Blog, users can flag posts and announcements. This seven-line file
is the input for the examples below. Count the blank line as line 2.

```text
app Blog

concepts
  Accounting
  Posting [Author = Accounting.User]
  Flagging [Reporter = Accounting.User, Target = Posting.Post or Announcements.Post]
  Posting as Announcements [Author = Accounting.User]
```

Each indented line declares an instance. A parameter names a type the
app supplies to a concept. A binding fills a parameter with one or more
types. For example, [Posting](../../fixtures/concepts/examples/Posting.concept)
declares the parameter `Author` in its header, `concept Posting [Author]`.
The binding on line 5 fills `Author` with `Accounting.User`.

Before the dot, [Accounting](../../fixtures/concepts/examples/Accounting.concept)
names the instance that supplies the type. It owns the set `Users`.
After the dot, `User` names the member type, the type of one member of
a set or sequence. Each post's author must be a user.

The [concept reader](../concept/README.md) (`concept::read`) checks each
`.concept` file and records its data and operations in a schema. For
`a set of Users`, it drops the final `s` to get `User`. An
[explicit singular](../../notes/ssf/reference.md#names) in parentheses
takes precedence and is required when the name has no final `s`.
The app reader looks up the member type in the schema.

Blog uses Posting twice. Line 5 keeps the name `Posting`. On line 7,
`as` names the second instance `Announcements`. Each owns a separate set
called `Posts` with member type `Post`.

[Flagging](../../fixtures/concepts/examples/Flagging.concept) declares
`concept Flagging [Reporter, Target]` and owns the set `Flags` with member
type `Flag`. On line 6, `Reporter` takes the same user type as `Author`.
The word `or` lets each flag target one post from either instance of
Posting. The reader collects all instance names before checking bindings,
so line 6 can use `Announcements.Post` before line 7 declares `Announcements`.

The picture shows which instances share users and which own posts.
Each set holds a box for its member type. Each arrow runs from a
parameter to the member type that fills it. The arrow from `Reporter`
runs across the top to `User`.

![Blog's four instances. Accounting owns the set Users with member type User. Posting and Announcements each own a set Posts with member type Post. Flagging owns the set Flags with member type Flag. The Author parameters of Posting and Announcements and the Reporter parameter of Flagging point to User. Target splits at or into one arrow to the Post of Posting and one to the Post of Announcements.](docs/images/blog-instances.svg)

## What the reader returns

`concept::read` returns the schema in `reading.schema` if it recognizes
the header. Fix any errors before using the schema because it can be
incomplete.

Pass the `.app` text and a map of checked schemas to `app::read`.
Use `schema.concept` as the key in a
`std::collections::HashMap<String, concept::schema::Schema>`.
Both Posting instances use the same key, so Blog needs three schemas
for four instances. The app reader does no file I/O.

`app::read` returns an `app::Reading`. A diagnostic describes a problem
and gives its position. The app reader reports only errors. The concept
reader can also report warnings.

- On success, `reading.app` holds `Some(app)` and `reading.diagnostics`
  is empty. The checked `App` keeps instances, bindings and member types
  in source order.
- On error, `reading.app` is `None`. The reader lists the errors in
  `reading.diagnostics` in source order, each with a suggested fix.

Each `Name` stores its spelling in `text` and its position in `at`.
A `Binding` holds the parameter name and one `OwnedType` per member
type. The reader copies the name of the set or sequence from the schema
into `OwnedType.set`. For `Accounting.User` that field holds `Users`.

## Checking Blog

The [workspace](../../README.md) requires Rust 1.100 and a C compiler.
The `pest` parser uses native code to check the remaining stack space.

1. Create the directory `crates/app/examples` in this workspace.
2. Copy the [seven lines under Blog](#blog) into `crates/app/examples/Blog.app`.
3. Put this program in `crates/app/examples/read_blog.rs`.

If a concept file has errors or warnings, the program prints them
and returns from `main` before checking Blog. Otherwise it prints the
app errors or the bindings. It exits with status 0 even on errors.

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

For the *Set name as target* variant, replace line 6 of the seven-line
`Blog.app` with this line.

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
the member type. The hint mentions a top-level set. The reader also
accepts the member type of a sequence the instance owns directly under
`state`, as in [*Ordered posts*](docs/how-it-reads.md#which-types-can-fill-a-parameter).

## How the build uses the checked app

You only need `concept` and `app` to check Blog. When you generate Rust,
the [code generator](../codegen/README.md) also checks compositions,
which describe how instances work together. It passes the compositions,
checked app and schemas to [`composition::check`](../composition/README.md)
to check calls to the instances.

## Further reading

[How the app reader checks bindings](docs/how-it-reads.md) explains how
the reader resolves names and which errors it reports together.

The [ten-line Blog fixture](../../fixtures/apps/examples/Blog.app) also
needs schemas for Publishing, Sessioning and Categorizing.

## Development

These workspace commands check the reader and build its Rust API documentation.

| Command | What to check |
| --- | --- |
| `cargo test -p app` | The [reader tests](tests/read.rs) pass and the [messages](tests/messages.rs) match the [expected diagnostics](../../fixtures/apps/bad/). |
| `cargo doc -p app --no-deps` | Cargo generates `doc/app/index.html` in the target directory. |
