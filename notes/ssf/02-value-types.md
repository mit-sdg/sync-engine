# Value types

## No primitives in SSF

SSF describes the *structure* of state: sets, sequences, singletons, subsets,
and fields that relate members to things. What kind of value a field holds is
not SSF's business.

Today SSF has five built-in primitives: `Number`, `String`, `Flag`, `Date`,
`DateTime`. They are removed. Besides keeping SSF purely structural, this ends
collisions such as `Flags` shadowing `Flag` (issue #107).

There is no Types block either.

## Value types are inferred

Any capitalized name in the state that is not a set, a subset, or a concept
parameter is a **value type**. Nothing declares it; it exists because it is
used.

```text
concept Posting [Author]

a set of Posts with
  an Author
  a Title
  a Body
  a PublishedAt
```

| Name | What it is | Why |
| --- | --- | --- |
| `Posts` / `Post` | an owned set | declared with `a set of` |
| `Author` | a parameter | listed in the concept header |
| `Title`, `Body`, `PublishedAt` | value types | used, but neither a set nor a parameter |

**A value type cannot take a name the concept already uses** (decided
2026-12-07). A new value type's name may not be a classification value, a
subset's qualifier, or a set's name. Each would give one word two meanings
in one concept, and the author almost always meant the other one:

```text
a set of Items with
  a Status is Draft, Published, or Archived
a set of Featured Items

actions
  submit (Draft)          ✗ Draft is a value of Status: take Item and refuse
  promote (Featured)      ✗ Featured names a subset: take Item and refuse
  remove (Items)          ✗ Items is a set: write Item
```

The plural stays correct wherever SSF expects a set's name (`a set of Items
with`, `Published Items`, an unnamed collection field `a set of Items`).
Where a type belongs (a field's type, a signature part, the element type of
a named collection), the type is written singular.

**Classification types are the exception.** A classification such as `a
Status is Open, Resolved, or Archived` ([Classifications](05-classifications.md)) lists its values in the
state, so its type is not opaque. The engine generates its Rust
representation, an enum.

## The implementation chooses the representation

The specification never says what a value *is*. The Rust implementation
decides:

```rust
pub type Title = String;
pub type Body = String;
pub type PublishedAt = sync::Instant;
```

A value type can be any Rust type the engine can store, including a struct.
That covers small structured values and opaque payloads (issue #9, gaps 2 and
4) without any SSF syntax:

```rust
pub struct GradePolicy {
    pub weights: Vec<Weight>,
    pub drop_lowest: u32,
}
```

## Engine side

- **Every value type must be defined.** The build lists the value types the
  specification uses and requires the implementation to define each one. A
  missing one is a compile error that names the type.
- **Abilities come from use.** If a query compares `PublishedAt` values, the
  build checks that the chosen Rust type can be ordered. If a field is
  `unique`, or is used to match rows, the type must support equality. The
  engine stores, compares, and encodes values through the chosen Rust type.
- **Checking compositions without compiling.** The checker reads
  specifications directly, so it can match type names immediately. Whether an
  operation such as `>` works on a type is known only after a build; the
  checker reuses what the last build learned.

## Typos

A misspelled set name quietly becomes a new value type:

```text
a set of Comments with
  a Target

a set of Reactions with
  a Coment          ← meant Comment
```

It is still caught:

- the build asks the implementation to define a type called `Coment`; and
- the checker warns when a value type's name is close to a set's name.

## Same name, same type, inside one concept

Within one concept, a type name means one type wherever it appears. When two
fields must share a type, write the type:

```text
a set of Meetings with
  a startsAt Time
  an endsAt Time
```

`startsAt` and `endsAt` are both `Time`, so they can be compared.

Written with implicit names instead, they would be two unrelated types:

```text
a set of Meetings with
  a StartsAt        ← type StartsAt
  an EndsAt         ← type EndsAt, unrelated to StartsAt
```

Implicit naming is a shorthand for when a field's name and its type are the
same word. It is not a way to share a type.

## Values crossing concepts

Values move between concepts in compositions. The rule is **inference from
compositions**. The composition syntax below is only illustrative; it has not
been designed yet:

```text
reaction NotifyOnPublish
  when Posting.publish(author, title) -> (post)
  then Notifying.notify(recipient: author, message: title)
```

Posting's `Title` flows into Notifying's `Message`. The checker concludes they
must be the same type. The build then checks that the two Rust representations
are identical. Nothing has to be declared.

What this catches and what it does not:

| Situation | Result |
| --- | --- |
| `Title` is `String`, `Message` is `String` | accepted |
| `Title` is `String`, `Message` is a struct | build error naming both types |
| `Title` passed where an `Email` is expected, both `String` | accepted: representations match even though meanings differ |

The last case is the cost of inference. If it turns out to matter in practice,
an application-level way to keep two types apart can be added later.

**Parameters are for genericity, not for sharing.** A parameter says "this
concept does not care what this is":

```text
concept Commenting [Target, Author, Content]
```

Commenting never looks inside a `Content`; the application decides what fills
it. Ordinary values that a concept does care about, such as a title or a time,
are value types and flow by inference.

**Time from the engine.** A composition can use the flow's instant, `now`. A
value type compared with `now` must use the engine's time type, and the build
checks that.

**Identities crossing concepts** are a separate question. An example is
Posting's `Post` filling Commenting's `Target`, which is an explicit binding
in `types.md` today. That will be settled with compositions.
