# Task: the forum's Tagging and Linking on their parameters' sets

Decided by the lead designer on 2026-12-10 (`notes/ssf/README.md`, "Decided
2026-12-10"; `notes/ssf/introduction.md`, section 6): data about one outside
member goes on the parameter's set, not a new identity keyed by `a unique
<Parameter>`. The forum has two such cases, and nothing uses their
identities (no action signature, composition, or `client.ts` mentions a
TagList or a LinkList):

```text
a seq of TagLists with          a set of LinkLists with
  a unique Target                 a unique Source
  an applied seq of Tag           a links seq of Target
```

## 1. The concepts

Rewrite them as `a set of Targets with an applied seq of Tag` (Tagging) and
`a set of Sources with a links seq of Target` (Linking), and update their
implementations. Their actions, queries, and the compositions keep their
signatures; the fixture replay still gives 410 of 411.

## 2. The migration

The stored schema changes, so add the next schema-history file and a step.
It needs one new operation, designed in `notes/engine/12-migrations.md`
("Moving rows into a parameter's set"): move each row of an owned set into
a parameter's set, keyed by one of the old row's fields, dropping the old
identities. Refuse it if any stored field can refer to the old set, and
treat two old rows with the same key as an error. Nothing is allocated.

## Tests that must pass

- A store written before this change (with tags and links on several
  targets and sources, and a removed list) migrates: each target keeps its
  tags in order, each source its links, and the fixture replay passes after
  migrating.
- The move is refused when the old set is referenced from a stored field,
  and when two old rows share a key, naming the block and identity.
- The existing migration, persistence, and crash tests, five runs in a row.

## Measure

The forum benchmark before and after at 1, 10, 50, and 100 clients on one
core (median of three); tag and link reads should not get slower. Benchmark
only when `pgrep -af 'cargo (test|build|clippy|doc)|bench'` shows nothing
else running.

## Rules and done means

Follow `AGENTS.md` and `notes/engine/code-guidelines.md`. No new
dependencies. Don't commit, push, or edit `notes/`. No legacy code.
Workspace tests, clippy with `-D warnings`, `fmt --check`, docs. Report what
changed, net lines, decisions you made, and the measurements.
