# Error recovery: design (revision 2, approved)

**Status:** approved by the lead designer on 2026-12-06; being built in steps (`tasks/recovery-*.md`). Revised after design advice from GPT-6.2
Astra and GPT-6.2 Sol (`../advisors/11-recovery-design/`). Replaces the
recovery rules that grew one case at a time in `layout.rs`, `state.rs`, and
`check/`.

## Priority (updated 2026-12-06)

After the redesign and two review rounds, the lead designer set the priority:
**every mistake is reported, valid files read correctly, and the code stays
clean and easy to understand.** Extra messages after a mistake are
acceptable. "One mistake, one message" stays the aim, but no longer justifies
more recovery code; simplifications that remove recovery code at the cost of
a few extra messages are welcome.

**What changed after the priority was set (round 6).** The follow-on
suppression machinery (`needs` and `declares` on problems, failed bindings,
`recover/names.rs`) was removed: measured over about 1,000 ordinary mistakes,
line repair already prevented the cascades it was for. A wrap is joined only
when the whole classification parses. The mistakes test now checks that every
mistake gets at least one message, at its line or its opener, and that clear
repairs keep the schema. The sections below describe the design as built
before that; where they mention failed bindings or the resolver's failure
states, those are gone.

## The goal

When a `.concept` file has mistakes:

1. **One mistake, one message,** on the line that has the mistake (or, for a
   missing piece, on the line that needs it).
2. **No hidden mistakes.** An unrelated mistake still gets its own message in
   the same run, even when it uses the same words.
3. **The best reading.** The file is recovered as the author most likely
   meant it, so an editor still gets a useful schema.

## Why the current recovery keeps failing

A probe applied one ordinary mistake to one state line of each example
concept (425 files). 40 gave extra messages, and fixing the cases reviewers
reported, one by one, did not change that number.

| Mistake | Files | Extra messages |
| --- | ---: | ---: |
| keyword typo (`wiht`, `sett`, `fo`, `si`, `uniqe`, `optinal`, `adn`, `sqe`) | 82 | 0 |
| missing `or`, tab instead of spaces | 64 | 0 |
| a line indented one level too little | 39 | 19 (+4 reported only elsewhere) |
| junk at the end of a line (`a Reporter !`) | 61 | 6 |
| a type name in lowercase (`a set of flags with`) | 57 | 5 |
| a line indented one or two spaces too far | 122 | 10 |

Two kinds of damage, each handled by scattered patches:

- **Structure:** a line at the wrong depth changes which block later lines
  belong to. Recovery is a set of local guesses, one per reported case.
- **Names:** a line that cannot be read leaves names undeclared. Suppression is
  a word list consulted at about eight sites, each matching differently, and
  it is both too narrow (`flags` vs `Flags`) and too broad (with
  `a label Text !` broken, an unrelated `unique text` is silenced).

## The principle: the fewest corrections, at two levels

Recovery chooses the reading that needs the **fewest corrections**, first
within a line, then across lines. Each correction is one message. Everything
downstream then works on a normal, valid-looking reading, so most cascades
cannot happen at all.

### Level 1: repairing a line

A state line that does not parse is tried with **one small edit** to its
words, in the position it was written:

- a word replaced by a keyword it is one letter from, or in the wrong case
  (`wiht` → `with`, `Set` → `set`);
- the first letter of a name changed in case (`flags` → `Flags`,
  `Title` → `title` in a field-name slot);
- one word removed (`a Reporter !` → `a Reporter`);
- `or` / `and` inserted before the last item of a list.

Edits are tried in rank order, and only the first rank with any parsing edit
counts: (1) fixing a keyword's spelling or case, or a name's first-letter
case; (2) inserting `or` / `and`; (3) removing one word. So `a set of Notes
wiht` is `with` (rank 1), not `a set of Notes` (rank 3): an edit that keeps
every word wins.

If the edits that parse (in that rank) all mean the same thing, that reading
is used **provisionally**: the line keeps its one error
message, whose hint names the edit ("did you mean `with`?"), and everything
else treats it as written correctly. The hints that today only suggest a fix
become the fix the reader uses.

If no edit parses, or the edits disagree, the line stays unrecognized. The
names that the parsing edits would declare become **failed bindings** (see
Names below). If no edit parses, the line declares nothing, and the
declarations inside its block have no owner, so they bind nothing either.

### Level 2: choosing the block structure

Each line now has a form (from its own parse or its repair), so the state
reader knows facts about it:

| Fact | Meaning |
| --- | --- |
| `top` / `member` | The form is valid directly under `state` / inside a block. |
| `opens` | It ends in `with`: lines must be indented under it. |
| `can_open` | A declaration or set field: it could take `with`. |
| `leaf` | It can never have lines under it (value field, classification, `unique` line, `Rule:` line, containment sentence). |

An unrecognized line may have lines under it, whatever its last word
(decided after review round 9; this replaces the earlier guess from a final
`with`): they are read for syntax only, with no indentation message.

Wrapped classifications are recognized first, with the classification
grammar and each word's own position: a line plus the deeper lines that
complete it become one line. A wrap never absorbs a line that is a field or
`unique` line on its own.

A form **fits** a position when it is valid there given its parent's form:
top-level forms directly under `state`; member forms under a declaration or
set field; and `unique` lines (and the `unique` modifier) only under a
collection's block (a set or seq declaration, a subset of one, a set field),
never under a singleton.

The state reader then gives every line a depth so the result is a valid tree,
choosing the reading with the lowest **cost**, then the fewest moved lines,
then the smallest total move, then the structure as written:

| Correction | Cost | Message (at) |
| --- | ---: | --- |
| a run of consecutive lines moved by the same number of levels | 1 | "indented N level(s) too far/too little" (first line of the run) |
| the same, when the run starts with an opener whose block is intact as written (its next line is deeper) | 2 | same |
| an opener with nothing under it | 1 | `EmptyWith` (the opener) |
| a `can_open` line with lines under it but no `with` | 1 | `MissingWith` (the line) |
| a line whose form does not fit where it stands | 2 | its unrecognized-line message (the line) |

A run whose first line's indentation the layout reader already reported (a
tab, an odd number of spaces) costs 0: it already has its message. Moving an
intact block costs more because a complete declaration with its own block is
strong evidence it is where the author meant it; a misplaced form costs more
than a move because it loses the line's meaning.

Examples of the ranking (the probe's and the advisors' cases):

- `a set of Sessions with` pushed one level in under a singleton's block, its
  fields not: moving only `Sessions` back (1 line) beats moving its fields
  in, and beats `EmptyWith` plus a `unique` field under a singleton.
- a block pushed in as a whole, with a later line aligned with its opener:
  the run moves back; ties go to fewer moved lines, so the later line may join
  the inner block. One message either way.
- a field pulled out of the middle of a block, where `unique` lines follow:
  reading it as a singleton missing `with` would put the `unique` line under a
  singleton (a misfit, cost 2), so the field moves back in (cost 1).

Documented conventions where text cannot tell two histories apart:

- `a set of Items` followed by deeper lines: `MissingWith`.
- `a set of Tags with` followed, at the same depth, by a declaration that has
  its own block: it stays where it is; `EmptyWith`.
- `a set of Tags with` followed, at the same depth, by a line that can only be
  a member (`a unique Name`, `a title Text`): the line is moved into the
  block; one "indented too little" message.

The choice is exact: a small dynamic program over the lines, state = current
depth. Valid files take the zero-cost reading directly. A test compares it
with exhaustive search on short random inputs.

**The section boundary.** A state line pulled to column one is not a section
heading (it starts with `a`, `an`, `unique`, or `Rule:`), so the layout
reader keeps it in the current section, at depth 0, for the state reader to
place.

**Seq fields.** A `seq` field written with `with` keeps its block for checking
independent mistakes inside it; the only message is `SeqFieldBlock`.

### What it does with today's failures

| Written | Reading | Messages |
| --- | --- | --- |
| `a set of flags with` | `Flags` repaired; the set, its fields, and `Open Flags` all resolve | 1 |
| `a Reporter !` | repaired to `a Reporter`; `unique reporter and target` resolves | 1 |
| first field pulled out of its block | moved back in | 1 |
| a middle field pulled out | moved back in; later fields stay | 1 |
| `a set of Sessions with` pushed under a singleton block | moved back out; its fields stay its own | 1 |
| a whole block pushed in | moved back together | 1 |
| `unique a and b` pushed under the field before it | moved back | 1 |

### At most one error per line

After reading and checking, a line keeps only its **first** error (reading
errors come before checking errors), and a line with an error keeps no
warnings. A second, independent mistake on the same line shows up once the
first is fixed. This is what makes a repaired or misplaced line's own
consequences (a repaired classification whose values differ, a singleton
read from a misplaced field that collides with a type) stay one message.

## Names: one resolver, typed keys, failed bindings

Every name the checker resolves goes through one resolver in
`check/resolve.rs`, which answers `Found`, `Failed`, or `Missing`. Only
`Missing` gives an "unknown name" message.

- **Typed keys.** Set names, member types, classification types, and
  singletons are concept-wide; qualifiers are keyed by their set; field names
  by their block. A name in one namespace never silences another.
- **Failed bindings** come only from declarations that could not be kept, and
  carry where they came from:
  - an unrecognized line's possible declarations (from its parsing edits),
    derived with the same naming rules as valid declarations;
  - a declaration the checker rejected (a missing singular, a reserved
    parameter name, a second set with the same member type, a subset of an
    unknown set);
  - anything declared inside a dropped block, and relationships it would
    have created (a broken classification on `Active Items` still links its
    stages to `Active Items`, so `unique tag` in `Ready Items` resolves);
  - a field whose type failed.
- **Matching is exact** (after NFC normalization). Case and plural repairs
  happen only at the damaged line (level 1), never at lookups.
- **Failures propagate.** A failed `Flags` makes `a set of Open Flags` a
  failed declaration, which makes `an Open Flag` a failed reference: one
  message in total.
- **Rejected blocks are still checked** for mistakes that do not depend on the
  rejected declaration (a field's own type, a `unique` line naming a field of
  the same block), so independent mistakes inside them are not hidden.

## The rule as a test

- **Mutations on tokens,** classified by what they produce in context (a typo
  that yields another valid name is not an error; junk after `Rule:` is
  prose). Kinds: the keyword typos, missing and extra `with`, missing
  `or`/`and`, junk at the end, a lowercase type, a capitalized field name,
  one or two spaces too far, two too little, a tab, a whole block shifted, a
  line pulled to column one, a broken classification continuation, a damaged
  explicit singular.
- **Oracle:** count every error, including two on one line. For a mistake with
  one clear location: exactly one error, there, of the expected kind. For an
  ambiguous mistake: at most one error, at a plausible repair site. For a
  repair with one clear meaning: the schema equals the original's.
- **Two mistakes:** the errors equal the union of each mistake's errors alone
  (kinds and positions), including pairs that share words in different
  scopes and pairs in the same block (`a label Text !` with an unrelated
  `unique text`).
- Small fixtures for relationships (stage inheritance, inherited `unique`
  lines) alongside the eleven examples.

## Code organization: core, recover, report (step 5)

Asked for by the lead designer (2026-12-06): handling mistakes must not make
the code for reading valid SSF harder to read, and what to do with errors and
warnings should be a separate, replaceable choice. After steps 3 and 4 land,
the crate is reorganized, with no change in behavior:

```text
core/      reads valid SSF: layout → line forms → blocks → checking → schema.
           Emits raw problems as plain facts ("`Flags` is not a known set
           name"), with no suppression, no guessing, no wording.

recover/   runs only when the core meets a problem:
           line.rs       one-word repairs of a broken line
           structure.rs  the block structure with the fewest corrections
           names.rs      names that failed because of an earlier mistake

report/    turns raw problems into diagnostics: which to show (one per
           mistake, one per line, none that an earlier failure explains),
           severity, and wording and hints (today's errors/).
```

- The core never sees a broken line or an inconsistent tree: a line that does
  not parse goes to `recover::line` and comes back repaired (plus a repair
  fact); inconsistent indentation goes to `recover::structure` and comes back
  as a corrected tree.
- The checker reports every unknown name it meets; `report` drops those an
  earlier failure explains. Suppression leaves the checker. Each raw problem
  carries `needs` (names it looked up and did not find) and `declares` (names
  the failed construct would have declared). In emission order, a problem
  whose `needs` are all failed is dropped, and every problem's `declares`
  become failed, which is how failure propagates. Then at most one error per
  line, then sorting.
- Different users of the crate can choose the report policy (an editor shows
  everything with hints; an engine build stops at the first error; tests can
  look at raw problems).
- Done means: the mistakes test, the snapshots, and the examples pass
  unchanged, and `core/` reads on its own as the description of valid SSF.

## What moves where

- **`layout.rs`:** the characters of indentation (tabs, odd spaces, non-space
  whitespace) and sections. No level or jump logic.
- **`grammar.rs` / `hints.rs`:** line forms in both positions, and the one-edit
  repairs (the hints become the repairs).
- **`state.rs` + `state/structure.rs`:** line facts, wraps, the ranked choice
  of depths, the tree, and one message per correction.
- **`check/resolve.rs`:** typed keys, `Found` / `Failed(origin)` / `Missing`,
  propagation. The rejected-word list and its matching rules go.
- **Guideline 12** becomes: the layout reader owns the characters of
  indentation and sections, the grammar owns line forms and their repairs,
  the state reader owns blocks, the checker owns names.
- **Messages:** `IndentationJump` and `UnexpectedIndent` become
  `IndentedTooFar`, plus `IndentedTooLittle`; unrecognized-line hints name the
  edit used.

**Size:** both advisors estimate about 100–400 more lines of source than
today's 3,440, for two small modules that replace the scattered recovery.
