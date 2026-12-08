# Journal format version 3

A store is a directory of log segments and checkpoints. Each numbered file
starts with a header frame. All binary integers are unsigned and
little-endian. The unpublished version 1 format used a different frame
prefix and schema description. Version 2 lacked the identity source of
parameter blocks and the declaring field paths of unique keys. The reader
requires version 3.

## Files and frames

| Name | Contents |
| --- | --- |
| `log-N` | Log header and consecutive commit frames starting at sequence N. The active segment may contain only its header. |
| `snap-N` | Snapshot header and one snapshot frame, both at sequence N. |
| `LOCK` | Operating-system lock file. The writer locks it before reading and explicitly unlocks it when dropped. |
| `.pending` | Staging file. Readers ignore it. |

Sequence numbers start at 1. File names use unpadded decimal.

| Bytes | Field |
| --- | --- |
| 0–3 | Payload size as a 32-bit integer |
| 4–7 | CRC32C as a 32-bit integer |
| 8–15 | Sequence as a 64-bit integer |
| 16–19 | Bitwise complement of the payload size as a 32-bit integer |
| 20 onward | Exactly the declared number of UTF-8 JSON bytes |

CRC32C covers bytes 0–3, bytes 8–15, and the payload, in that order. Use
reflected polynomial `0x82f63b78`, initial state `0xffffffff`, and final
XOR `0xffffffff`. Check the complemented size before trusting the frame
extent.

The header frame uses the sequence in the file name. Its JSON object
has `version` (3), `kind` (`"log"` or `"snapshot"`), `store` (16 random
bytes rendered as 32 hexadecimal digits), and `schema`.

## JSON and values

Payloads use one UTF-8 JSON value with standard JSON whitespace. Object keys
are unique after unescaping. Strings follow JSON escaping and Unicode rules,
including paired surrogate escapes. Arrays and objects can nest at most 64
levels, counting the outermost container as one. Numbers in plain JSON
syntax are signed base-10 integers in the range
−9,007,199,254,740,991 through 9,007,199,254,740,991, without a fractional
part, exponent, plus sign, or leading zeroes.

Journal metadata integers are unsigned 64-bit values. They use the same
plain and tagged integer forms as stored values.

In stored values a singleton-key object `{"$decimal":"1.25"}` represents a
decimal variant with the given text. A singleton-key object
`{"$integer":"9007199254740992"}` represents a signed 128-bit integer
outside the plain JSON range, as canonical decimal text. An ordinary
object whose sole key is `$decimal`, `$integer`, or `$object` is wrapped
as `{"$object":{…}}`. The inner object's key is literal and its values
still use these rules. This preserves tagged values and ordinary JSON
objects even when their spellings coincide.

A wire identity is a string `origin~number`. The origin is the canonical
name of an allocating block. The number is a nonzero unsigned 64-bit
integer in unpadded decimal.

## Schema

The header's `schema` object contains these arrays in declaration order.

| Key | Entries |
| --- | --- |
| `concepts` | `[instanceName, conceptName]` |
| `normalizations` | `[instanceValueTypePath, version]`, such as `["Topics.Name",1]` |
| `parameters` | `[instanceParameterPath, [allowedOriginPath, …]]` |
| `containments` | `[subjectPath, targetSubsetPath]` |
| `blocks` | Block objects |

Normalization entries cover value types used by stored fields, including
collection elements, pair fields, and stage fields. Paths use dots between
an instance and a declaration or nested name. A containment endpoint that
names a stage uses the path of its defining field followed by the stage
name. A block is `{"name": path, "kind": kind, "row": row}`. The
`kind` tuple has one of these forms.

| Form | Meaning |
| --- | --- |
| `["owned", collection]` | Allocating set or sequence |
| `["parameter", [collection, parameterPath]]` | Set or sequence using the named parameter’s allowed origins |
| `["subset", collection]` | Subset with its own rows or membership |
| `["singleton", required]` | Singleton |
| `["singleton-subset", required]` | Singleton subset with one member identity when present |

A collection is `"set"` or `"seq"`. A `required` value is a boolean.

A row description is `{"fields":[field, …],"unique":[[declaringFieldPath, …], …]}`.
Each field has `name` (string), `optional` (boolean), and `atom` (tuple).
It may also have `collection`, `pair` (a row description on each
owner–element pair), or `stages` (an array of `[classificationValue, row]`
tuples). The containing field defines each listed stage, including nested stages. Omission means that the field has no such property.

| Atom form | Meaning |
| --- | --- |
| `["value", instanceTypePath]` | Named value type, with its app-defined wire codec |
| `["identity", declarationPath]` | Member of the named declaration |
| `["classification", instanceTypePath, [valueName, …]]` | Named classification and its possible values |

## Changes and row layouts

A commit is `{"request":string,"time":uint,"trace":uint,"changes":[change, …]}`.
A transition commit also has `"checkpoint":[change, …]`. A snapshot is
`{"trace":uint,"state":[change, …]}`. A snapshot or transition checkpoint
contains the complete state, with its counters, current rows, singleton
presence, and sequence orders. The checkpoint replaces all prior state and
already contains the transition commit's changes.

Every change has a string `block` and exactly one of these targets.

| Target | Meaning |
| --- | --- |
| `"counter":uint` | Latest allocated number in an owned block |
| `"id":identity` | Row identified by its wire identity |
| `"singleton":true` | Singleton or singleton subset |
| `"order":[identity, …]` | Entire sequence order, with each member exactly once |

A row or singleton change may have `value`. Omission removes the row or
clears the singleton. JSON `null` is the value of a **present** fieldless
row or singleton. A singleton subset has `[identity, row]` as its value,
where the row can be fieldless. A row with fields is an object keyed by
field name. A parameter row key must use an origin allowed by that parameter.

An optional field is absent when omitted or encoded as `null`. A present
value normally uses its inner encoding. When that encoding is `null` or
a singleton-key `$some` object, it is wrapped as `{"$some": inner}`.
Collections are arrays. A collection with pair fields uses
`[element, pairRow]` entries. A classification without stages is a string.
A staged classification is `{"kind": classificationValue,"fields":{…}}`.
For a stage with no fields, `fields` is an empty object.

The reserved `$after.pending` sequence carries row values
`{"reaction":name,"version":uint,"payload":{…}}`. The app decodes pending
runs against its current reactions. The reserved `$after.failed` sequence
stores historical values `{"reaction":name,"payload":{…},"error":text,
"now":uint,"seed":uint}`. The historical payload is available without the
reaction's code. The unsigned `now` and `seed` use the stored-value
integer encoding. The failed rows use identities from `$after.pending`.

## Publication and recovery

New files use mode 0600 and a newly created data directory uses 0700,
subject to the process umask. The writer syncs
staged data, renames the file into place, and syncs the directory. The first
log includes the complete creation and startup commit. For an ordinary
checkpoint at N, the writer publishes `log-(N+1)` before `snap-N`. A
schema transition has its own segment with a complete checkpoint in its
first commit. It counts as a checkpoint for retention.

Ordinary appends sync data before the app releases its answer. An encoding
failure writes nothing and rolls back the flow. An I/O failure stops writes. A commit can survive even when the client received
no answer. Crash durability requires the local filesystem and device to
honor sync requests.

Recovery selects the latest valid checkpoint and applies later commits in
sequence order. The writer retains the two newest checkpoint generations
and the log needed to replay from the older one. Until there is a second
checkpoint, it retains the creation log. Damaged snapshot frames permit
fallback to the preceding generation when its history is available.
Visible sequence gaps, missing snapshot successors, mixed store IDs, and
checksummed records with invalid payloads cause recovery to fail.

Recovery follows frame lengths while the prefixes and checksums are valid.
At the first damaged frame in the final log segment, recovery scans the
remaining bytes for a complete frame with a valid checksum and a later
sequence. A later frame or damage in an earlier segment causes recovery to
fail with the file name and offset. Otherwise, an incomplete, zero-filled,
or garbled tail is truncated from the first damaged frame. A writable open
reports the damage and syncs the truncation. Read-only inspection reports
the damage and leaves the file intact. Recovery assumes that synced data
survives a crash. CRC cannot distinguish damage to the last synced frame
from a torn append.

## Byte fixture

The fixture contains `log-1`, `snap-1`, and `log-2`. Sequence 1 creates an
owned item and a fieldless optional flag whose value is absent. Sequence 2
changes the schema, stores a present fieldless flag, and adds a singleton
with fields. The transition commit carries the full new state. The
expected decoded state is in `expected.json`. [Fixture](tests/fixtures/transition)

Run the independent reader with Bun.

```sh
bun crates/persistence/tests/read-format.mjs crates/persistence/tests/fixtures/transition
```
