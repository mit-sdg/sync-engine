# Journal format version 6

The journal reader accepts only version 6. The [ordered list](README.md#an-ordered-list)
example stores a seq (an ordered collection) and two optional
singletons. Its [journal files](README.md#what-survives-a-restart)
show both ways to save the complete state at one sequence, as a
snapshot or a transition checkpoint in the log.

Each file header identifies the store and its schema. The schema
describes the data in blocks, one per stored declaration.

## Files and frames

Commit sequence numbers start at 1. File names use unpadded decimal.
Each numbered file starts with a header frame. A *frame* contains a
binary prefix and one JSON payload.

For a segment `log-N`, N is the first sequence. The reader compares
the header's schema with the previous segment's schema. If the scan
starts at `log-N`, it uses the snapshot at N−1 for the comparison, if
available. A difference requires a transition checkpoint as the first
record. Without either earlier schema the reader cannot detect a
change from the header alone.

The creation segment (`log-1`) and all closed segments (files the
writer has finished appending to) also require a first record.

The table lists the journal entries in the store directory.

| Name | Contents |
| --- | --- |
| `log-N` | Log header and consecutive commit frames starting at sequence N. Only the last segment can contain just a header, subject to the rules above. |
| `snap-N` | Snapshot header and one snapshot frame, both at sequence N. |
| `LOCK` | Operating-system lock file. The writer locks it before loading and unlocks it on drop. |
| `.pending` | Log staging file. |
| `.snapshot-pending` | Snapshot staging file. |
| `.migration-backup` | Staging directory for a migration backup. |
| `before-migration-N` | Independent copy of the source journal through sequence N. |

The reader sorts `log-` and `snap-` files by number. It rejects malformed
names with either prefix. It ignores staging files and backup directories
when scanning the store.

The prefix records the sequence and the last sequence the writer
has synced (the *synced-through sequence*). It occupies 28 bytes.
The payload can contain at most 4,294,967,295 bytes. The table gives
byte offsets from the start of the frame. All binary integers are
unsigned and little-endian.

| Bytes | Field |
| --- | --- |
| 0–3 | Payload size as a 32-bit integer |
| 4–7 | CRC32C as a 32-bit integer |
| 8–15 | Sequence as a 64-bit integer |
| 16–19 | Bitwise complement of the payload size as a 32-bit integer |
| 20–27 | Synced-through sequence as a 64-bit integer |
| 28 onward | Exactly the declared number of UTF-8 JSON bytes |

CRC32C covers bytes 0–3, bytes 8–15, bytes 20–27 and the payload, in
that order. Use reflected polynomial `0x82f63b78`, initial state
`0xffffffff` and final XOR `0xffffffff`. Check the complemented size
before using the frame length.

The header frame uses the sequence in the file name. Its JSON object
has `version` (6), `kind` (`"log"` or `"snapshot"`), `store` (16 random
bytes rendered as 32 hexadecimal digits), and `schema`. A log header at
N records N−1 as synced through. Both frames in `snap-N` record N. Each
appended commit records the sequence through which the journal was already
durable. Within a log segment, that value cannot decrease and must
stay below the commit's own sequence.

### Record 3 in bytes

In the [example directory](tests/fixtures/transition/), the header of
`log-2` occupies bytes 0–580. The transition checkpoint occupies bytes
581–951. Record 3 starts at byte 952. Its prefix has these five fields
in file order.

```text
20 01 00 00    payload size 288
1d 74 75 82    CRC32C 0x8275741d
03 00 00 00 00 00 00 00    sequence 3
df fe ff ff    complement of 288
02 00 00 00 00 00 00 00    synced through 2
```

Bytes 980–1267 contain the payload. The two order edits put `second`
before `first`.

```json
{"request":"add","time":3,"trace":2,"changes":[{"block":"Example.Items","counter":2},{"block":"Example.Items","id":"Example.Items~2","value":{"name":"second"}},{"block":"Example.Items","edits":[{"id":"Example.Items~2","append":true},{"id":"Example.Items~2","before":"Example.Items~1"}]}]}
```

## JSON and values

Payloads use one UTF-8 JSON value with standard JSON whitespace. Object keys
are unique after unescaping. Strings follow JSON escaping and Unicode rules,
including paired surrogate escapes. Arrays and objects can nest at most 64
levels, counting the outermost container as one. Numbers in plain JSON
syntax are signed base-10 integers in the range
−9,007,199,254,740,991 through 9,007,199,254,740,991, without a fractional
part, exponent, plus sign, or leading zeroes.

Tagged values use single-key objects. The object `{"$decimal":"1.25"}` represents
a decimal with the given text. A single-key object
`{"$integer":"9007199254740992"}` represents a signed 128-bit integer
outside the plain JSON range, as canonical decimal text.

Journal metadata integers are unsigned 64-bit values. They use the same
plain and tagged integer forms as stored values.

For an ordinary object whose sole key is `$decimal`, `$integer` or
`$object`, the writer wraps the object as `{"$object":{…}}`. The reader
treats the inner key literally and applies these rules to its value.

A *wire identity* is a string `origin~number`. The origin is the name
in the stored schema of the block that allocates the identity, such as
`Example.Items` in `Example.Items~1`. The number is a nonzero unsigned
64-bit integer in unpadded decimal.

## Schema

A [concept](../concept/README.md) defines data and operations. An
[app](../app/README.md) gives each use of a concept an instance name.
Paths join that name to a declaration or nested name with dots. In
`Example.Items`, both the instance and the concept are named `Example`.

A parameter names a type the app supplies. Its allowed origins are the
blocks that can allocate identities of that type. A normalization
version identifies the rules for converting values of a named type
to a standard form. An `after` reaction runs later with saved inputs.

The header's `schema` object uses these arrays. Each preserves the
order in the schema description.

| Key | Entries |
| --- | --- |
| `concepts` | `[instanceName, conceptName]` |
| `normalizations` | `[instanceValueTypePath, version]`, such as `["Example.Text",1]` |
| `parameters` | `[instanceParameterPath, [allowedOriginPath, …]]` |
| `blocks` | Block objects |
| `after` | `[reactionName, version, [[fieldName, type], …]]`. The writer omits the array when empty. |

The `Example.Items` block in the `log-2` header declares a seq that
allocates identities. Its row describes the fields of one member.
The required `name` field has type `Example.Text`.

```json
{"name":"Example.Items","kind":["owned","seq"],"row":{"fields":[{"name":"name","optional":false,"atom":["value","Example.Text"]}],"unique":[]}}
```

Each block has the form `{"name": path, "kind": kind, "row": row}`.
A set is an unordered collection. A subset selects members of another
collection. A singleton holds one instance if required and at most one
otherwise. The `kind` tuples use `"set"` or `"seq"` for `collection` and
a boolean for `required`.

| Form | Meaning |
| --- | --- |
| `["owned", collection]` | Set or seq that allocates identities |
| `["parameter", [collection, parameterPath]]` | Set or seq using the named parameter's allowed origins |
| `["subset", collection]` | Subset with its own rows or membership |
| `["singleton", required]` | Singleton |
| `["singleton-subset", required]` | Singleton subset with one member identity when present |

A row description is `{"fields":[field, …],"unique":[[declaringFieldPath, …], …]}`.
Each inner array in `unique` names fields that form a unique key.
Each field has `name` (string), `optional` (boolean), and `atom` (tuple).

A collection field adds `collection`. A set field can also have `pair`,
a row description for fields that belong to the combination of an
owner and one element of its set.

A classification restricts a field to named values. Each value selects
a subset called a stage. Only fields directly on a top-level set or
seq can define stages. The `stages` array contains
`[classificationValue, row]` tuples. A stage path appends the stage name
to the path of its defining field. The writer omits properties that do
not apply. Normalization entries cover stored value types, including
collection elements, pair fields and stage fields.

The `atom` tuple describes a single value or a collection element.

| Atom form | Meaning |
| --- | --- |
| `["value", instanceTypePath]` | Named value type, with its app-defined wire codec |
| `["identity", declarationPath]` | Member of the named declaration |
| `["classification", instanceTypePath, [valueName, …]]` | Named classification and its possible values |

The [code generator](../codegen/src/application/after.rs) encodes
whole `after` inputs, including nested rows and optional values.
The engine [checks pending inputs](../engine/src/persistence/schema/after.rs)
against the current reaction at startup. For this check the type
includes the normalization version of each named value and the allowed
origins of each identity.

A scalar or unit uses `"flag"`, `"instant"`, `"number"`, `"text"` or
`"unit"`. These tuples describe the other cases. An inner type uses
the same encoding recursively.

| Type | Form |
| --- | --- |
| Named value | `["value", name, normalizationVersion]` |
| Identity | `["identity", [originPath, …]]` with sorted origins |
| Classification | `["classification", concept, name, [valueName, …]]` |
| Collection | `["set", elementType]` or `["seq", elementType]` |
| Row | `["row", [[fieldName, type], …]]` |
| Optional | `["optional", type]` |

## Changes and row layouts

In the following layouts, `uint` denotes an unsigned 64-bit integer.
An ordinary commit is `{"request":string,"time":uint,"trace":uint,"changes":[change, …]}`.
A transition checkpoint carries `"checkpoint":[change, …]` in place
of `"changes"`. The commit's `time` is the flow time in milliseconds
since the Unix epoch. Its `trace` identifies the commit.

A snapshot is `{"trace":uint,"state":[change, …],"time":uint}`. It
stores the last trace and maximum committed time (`committed_now`).
Both kinds of checkpoint contain the complete state with counters,
current rows, singleton presence and seq orders.

In `snap-1`, the snapshot frame starts at byte 440, the offset in a
[checksum warning](docs/how-it-recovers.md#what-if-the-snapshot-is-damaged).
The binary prefix occupies bytes 440–467. The JSON payload below
occupies bytes 468–696. It omits `time`, so the reader uses zero.

```json
{"trace":0,"state":[{"block":"Example.Items","counter":1},{"block":"Example.Items","id":"Example.Items~1","value":{"name":"first"}},{"block":"Example.Items","order":["Example.Items~1"]},{"block":"Example.Flag","singleton":true}]}
```

In a change, `"singleton":true` identifies the target. The entry for
`Example.Flag` omits `value` because the flag is absent. At sequence 2
the checkpoint uses `"value":null` for the present flag because it has
no fields. In the [`dump` command's `state` object](docs/reference.md#dump),
`singleton` reports presence.

Every change has a string `block` and exactly one of these targets.

| Target | Meaning |
| --- | --- |
| `"counter":uint` | Latest allocated number in an owned block |
| `"id":identity` | Row identified by its wire identity |
| `"singleton":true` | Singleton or singleton subset |
| `"order":[identity, …]` | Entire seq order in a snapshot or transition checkpoint |
| `"edits":[edit, …]` | Order edits in an ordinary commit |

An order edit addresses one seq member by its wire identity. A move can name
an anchor, the member to place it before. The decoder checks both
identities against the allowed origins of the seq. Each edit specifies
one operation.

| Edit | Meaning |
| --- | --- |
| `{"id":identity,"append":true}` | Append an absent member |
| `{"id":identity,"before":identity}` | Move a present member before another present member |
| `{"id":identity,"before":null}` | Move a present member to the end |
| `{"id":identity,"remove":true}` | Remove a present member |

Ordinary commits preserve order edits in execution order, even if
the flow removes a member it just appended. The engine omits edits
the flow rolls back. The creation record appends each seq's final
members in order. The reader checks touched identities against row
membership when applying changes. At checkpoints and at the end of
replay it checks that each seq has one order containing each row
exactly once.

Only row and singleton changes can have a `value`. Omission removes the
row or clears the singleton. JSON `null` is the value of a present fieldless
row or singleton. A singleton subset has `[identity, row]` as its value,
where the row can be fieldless. A row with fields is an object keyed by
field name. A parameter row key must use an origin allowed by that parameter.

The reader treats an omitted optional field or a `null` field as absent.
For a present optional field, the writer uses its inner encoding.
If that encoding is `null` or a single-key `$some` object, the writer
wraps it as `{"$some": inner}`.
Collections are arrays. A collection with pair fields uses
`[element, pairRow]` entries. A classification without stages is a string.
A staged classification is `{"kind": classificationValue,"fields":{…}}`.
For a stage with no fields, `fields` is an empty object.

### Reserved blocks

The engine uses special row layouts for queued reactions and saved
request outcomes. Their block descriptions have empty field lists.

The reserved `$after.pending` seq carries row values
`{"reaction":name,"version":uint,"payload":{…}}`. The app decodes pending
runs against its current reactions. The reserved `$after.failed` seq
stores historical values `{"reaction":name,"payload":{…},"error":text,
"now":uint,"seed":uint}`. The historical payload is available without the
reaction's code. The unsigned `now` and `seed` use the stored-value
integer encoding. The failed rows use identities from `$after.pending`.

A client can send a secret [request key](../../notes/engine/11-request-keys.md)
with a write. On a matching retry the engine can return the saved
outcome without applying the write again.

The reserved owned set `$requesting.records` stores these outcomes.
Its rows are objects with `hash` and `fingerprint` (lowercase SHA-256 hex),
`issued` and `made` (unsigned milliseconds), and `outcome`. The outcome
is `{"answer":text}` for a wire JSON answer encoded as text or
`{"error":code}` for an error that keeps the changes. The [fingerprint](../engine/src/application/request_key.rs)
binds the secret request key, address and canonical decoded input.
The engine excludes the input field that carries the session token
when the server configures one.
The engine omits the raw key.

The optional singleton `$requesting.prunedThrough` stores the greatest
pruned issue time as an unsigned integer. A lookup miss at or below this
time stays expired across retention changes.

## Publication and recovery

The writer creates files with mode 0600 and directories with mode 0700,
subject to the process umask. To publish a file, the writer or
checkpointer syncs the staged file, renames it into place and syncs the
directory.

The creation record combines initial state and the first startup flow
in one commit. To close a segment at durable sequence N, the writer
publishes `log-(N+1)`. A background thread (the checkpointer) can then
replay the closed segments through N and publish `snap-N` while the
writer continues appending.

A schema change starts a new segment with a transition checkpoint
in its first record. The writer publishes this segment synchronously.
Before a [declared migration](docs/reference.md#journalmigration) the
writer also saves the source files in
`before-migration-N`, where N is the source sequence. Normal retention
leaves that directory intact.

The writer encodes each record before appending it. An encoding
failure faults the flow without writing a record. A log write or
sync failure stops the writer.

The HTTP server [holds replies](docs/how-it-recovers.md#when-can-the-app-answer)
until every commit the request could observe is durable. A commit
can survive even when the client receives no answer. Crash durability
requires the local file system and device to honor sync.

### Retention

Normal retention keeps the two newest checkpoints and the log needed
to replay from the older one. For a snapshot at N this log starts at
N+1. For a transition checkpoint at N it starts at N. Until a second
checkpoint exists, the writer keeps the creation log. To [repair from
live state](docs/reference.md#background-snapshot-failures), the writer
publishes a snapshot and retires the older checkpoints and logs.

### Replay

Writable recovery starts with the newest usable snapshot and scans
later segments in sequence order. Without a usable snapshot it scans
the retained log. A transition checkpoint replaces earlier state when
replay reaches it. A missing or damaged snapshot frame permits fallback
if enough history remains. A valid checksum with an invalid snapshot
payload, a sequence mismatch or trailing snapshot data stops recovery.

The reader checks for `log-(N+1)` before opening each `snap-N`, even
if that snapshot turns out to be damaged. A historical dump ending
at N does not require this segment.
The reader rejects gaps or overlaps between segments it scans, mixed
store identities and invalid records with valid checksums. It rejects
a transition checkpoint at sequence 1, after the first record of a
segment or when the preceding schema is available and unchanged.

### Damaged log suffix

A crash can damage any pages appended after the last completed sync.
Recovery follows frame lengths while the prefixes and checksums are
valid. Damage to a log header or any frame in a closed segment stops
recovery. So does damage to a [required first record](#files-and-frames).

Let k be the expected sequence at the first damaged frame eligible
for truncation in the final segment. The reader searches for later
frames starting one byte after the damaged frame's start. A candidate
needs a valid length check, a complete payload, a matching checksum,
a sequence greater than k and a synced-through sequence below its own
sequence. If any candidate records a sync through k or higher, the
reader refuses the store.

Otherwise the writer truncates the file at the start of the damaged
frame and syncs it. The writer reports the dropped range from k through
the highest candidate sequence, or k alone with no candidates. Read-only
inspection reports the recoverable prefix without changing files.
Damage to the last synced batch can resemble an interrupted append
when no later frame records that sync.

## Check the example files

Run the independent reader from the workspace root with Bun.

```sh
bun crates/persistence/tests/read-format.mjs crates/persistence/tests/fixtures/transition
```

The reader prints this JSON line. The [format test](tests/format.rs)
compares the output byte for byte with [expected.json](tests/fixtures/transition/expected.json)
and the Rust `dump` command.

```json
{"sequence":3,"state":{"Example.Items":{"counter":2,"rows":{"Example.Items~1":{"name":"first"},"Example.Items~2":{"name":"second"}},"order":["Example.Items~2","Example.Items~1"]},"Example.Flag":{"singleton":true,"value":null},"Example.Note":{"singleton":true,"value":{"text":"added"}}},"orderEdits":[{"sequence":1,"orderEdits":[{"block":"Example.Items","edits":[{"id":"Example.Items~1","append":true}]}]},{"sequence":3,"orderEdits":[{"block":"Example.Items","edits":[{"id":"Example.Items~2","append":true},{"id":"Example.Items~2","before":"Example.Items~1"}]}]}],"transitions":[{"sequence":2,"checkpoint":[{"block":"Example.Items","counter":1},{"block":"Example.Items","id":"Example.Items~1","value":{"name":"first"}},{"block":"Example.Items","order":["Example.Items~1"]},{"block":"Example.Flag","singleton":true,"value":null},{"block":"Example.Note","singleton":true,"value":{"text":"added"}}]}]}
```
