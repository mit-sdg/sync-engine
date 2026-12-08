# Journal format version 1

The writer takes the exclusive operating-system lock on `LOCK` before
reading the journal. It holds the lock until the journal is dropped.
New journal files use mode 0600, subject to the process umask.

## Files and frames

| Name | Contents |
| --- | --- |
| `log-N` | Header followed by commit frames starting at sequence N. The active segment can be empty after its header. |
| `snap-N` | Header and one snapshot frame at sequence N, the latest commit included in the snapshot. |
| `LOCK` | Lock file. |
| `.pending` | Unpublished staging file. Readers ignore it. |

Sequence numbers start at 1 and use unpadded decimal in file names.
Every header, commit, and snapshot is a frame.

| Bytes | Field |
| --- | --- |
| 0–3 | Payload size in bytes, unsigned little-endian 32-bit integer |
| 4–7 | CRC32C, unsigned little-endian 32-bit integer |
| 8–15 | Sequence, unsigned little-endian 64-bit integer |
| 16 onward | Strict UTF-8 wire JSON payload |

CRC32C covers the length, sequence, and payload in that order. A header
uses the sequence in its file name. The header JSON has `version` (1),
`kind` (`log` or `snapshot`), `store` (16 random bytes as 32 hexadecimal
digits), and `schema`. The schema names concepts, value normalizations,
parameters, blocks, fields, value types, and uniqueness constraints.

A commit carries `request`, `time`, `trace`, and `changes`. Each change
names its `block` and has one target. `counter` stores the latest identity
number. `id` targets a row. `singleton` targets a singleton. The latter
two carry an optional `value` whose absence removes the stored entry.
`order` lists the identities in a sequence. A snapshot carries `trace`
and `state`, with state using the same change representation.
Journal metadata uses plain integers through the JavaScript safe
integer limit and decimal strings for larger unsigned values.

## Example commit

```json
{"request":"add","time":101,"trace":0,"changes":[{"block":"Example.Items","counter":1}]}
```

At sequence 1, the 88-byte payload gives a CRC32C of `0xfac6b46f`.

```text
58 00 00 00 6f b4 c6 fa 01 00 00 00 00 00 00 00
7b 22 72 65 71 75 65 73 74 22 3a 22 61 64 64 22
2c 22 74 69 6d 65 22 3a 31 30 31 2c 22 74 72 61
63 65 22 3a 30 2c 22 63 68 61 6e 67 65 73 22 3a
5b 7b 22 62 6c 6f 63 6b 22 3a 22 45 78 61 6d 70
6c 65 2e 49 74 65 6d 73 22 2c 22 63 6f 75 6e 74
65 72 22 3a 31 7d 5d 7d
```

## Publication and recovery

The first log is published with the complete creation and startup record.
An ordinary append syncs data before the app releases its answer. On an
I/O failure the journal stops accepting writes. A commit that received
no answer can still be present after restart.

The writer syncs staged data, renames it into place, and syncs the
directory. It publishes the empty successor segment before its snapshot.
A schema transition first publishes a segment whose initial commit also
contains a complete `checkpoint` in the new schema. That commit is the
replay boundary if the schema transition's snapshot is damaged. A normal
checkpoint uses the current sequence and creates no commit.

Recovery checks the retained files and uses the newest valid snapshot or a
later schema transition checkpoint. The writer truncates and syncs a
damaged final frame in the active segment. The reader refuses an invalid
sequence or payload whose checksum passes. CRC detects damage but cannot
tell whether a checksum-bad final frame was torn before acknowledgement
or suffered later storage corruption. Crash durability assumes the local
filesystem and device honor sync requests.

Pruning retains the newest and previous usable snapshots and the log after
the previous snapshot. The first snapshot also retains the creation log
for fallback. Point-in-time dumps are limited to the recoverable retained
history.
