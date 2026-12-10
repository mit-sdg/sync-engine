# SSF: topics for further discussion

Gathered on 2026-12-10 from the early topic notes (`01-concepts.md` to
`13-rules-and-derived-values.md`, folded into [introduction.md](introduction.md)
and [reference.md](reference.md); git history keeps them). Each item is an open
question, a deferred idea, or an argument worth bringing back. Where I have a
recommendation, it says so.

## Two gaps in what's built

1. **Sets aren't shuffled in tests.** The early notes promised that "hidden
   order stays hidden: the test harness shuffles them", but nothing does. Set
   iteration is deterministic (in identity order), so concept code and tests
   can quietly depend on creation order, the hidden order the proposal says
   doesn't exist. *Recommendation:* iterate sets in a shuffled order in test
   builds, so such a dependency fails a test.
2. **Tokens are stored as plain text.** The early notes planned a secret value
   type stored only as a hash and never printed, with a separate rotatable
   "displayable code" for things like join codes. The forum's `Token` is a
   credential on the wire but stored as is. *Recommendation:* a secret value
   type that stores a hash, used by Sessioning.

## Classifications and choices

3. **Guidance for choices that aren't stages** (advisor round 2, never
   confirmed): choices that need different inputs become separate actions;
   choices that can be listed or renamed become a set with identities (`a set
   of Roles`); outside data is an opaque value type; a member's stage is a
   classification input. Also proposed: a warning when a classification input
   (`move(grade, to: Stage)`) can pick a stage whose required fields the action
   doesn't take as input.
4. **The alternative for stage fields.** The early notes argued against making
   actions clear a stage's fields themselves: the fields are part of being in
   the stage, and every transition would repeat the bookkeeping. The proposal
   now states the decision; the group may still raise the alternative.

## Singletons

5. **Rolling deploys and starting values.** A new process changing a starting
   value under an old one, or an old process restarting with old values. Now
   that starting values come from the generated `Initial` and an action can
   replace them, which wins after a restart?
6. **A starting state in the spec** ("the window starts Closed"). With no
   classifications on singletons, re-ask it as "a singleton's starting value
   written in the spec".
7. **A count limit on a subset** ("at most one Open Window"), deferred to
   `Rule:` lines; related to the deferred "uniqueness across several stages".
8. **A required singleton added in a later version** to an existing store:
   check that `Initial` or a declared migration fills it.

## Uniqueness

9. **Uniqueness over a whole collection** was dropped because `unique members`
   reads three ways, and adding it later breaks nothing; the advisors split 2–1
   (Opus and Astra wanted it). Worth a line in the proposal's "leaving out on
   purpose" list.
10. **A uniqueness constraint on a derived key** (a key computed from a display
    value). Mostly moot now that a value type's own equality decides, but
    still open for keys that are genuinely derived.

## Identities and the wire

11. **Temporary references for client-side creation.** The early notes said
    this "must be settled before the wire protocol is fixed"; request keys
    deferred it until a real offline client exists. Now that the wire is
    fixed, does that order still matter?
12. **Errors print the wire form, never internal counters,** and tests may want
    symbolic names for members. With in-order wire numbers, the original
    reason (hiding counts) is gone, but consistency remains.
13. **Credentials when identities were secret.** The early notes rejected
    128-bit random identities and a marker that makes a set's identities
    secret while the wire hid order. Now that it doesn't, a line in the
    Sessioning discussion would explain why a token is the answer.

## Sequences and collections

14. **A list without repeats, and fields on seq fields:** still deferred.
    "Make every seq an ordered set" was rejected (playlists and score histories
    repeat).
15. **Why `with` on a set field, and not a `per` keyword:** two `per` fields
    would be two independent maps (bread could have a unit for salt but no
    amount). A good argument the proposal dropped.
16. **How deep `with` blocks may nest:** "no fixed limit in principle", to be
    decided when a real concept needs it. What the checker does today isn't
    written down.
17. **A pull toward documents.** Deep nesting turns SSF into a document
    schema; the journal cost of entries inside a row (section 6) is now the
    concrete reason to keep it shallow.

## Rules and the future

18. **Alloy-style counterexamples** once action specs are formal: the
    proposal's Alloy comparison invites it.
19. **No formal subset of `Rule:` lines.** Considered and rejected; commons has
    270 `Rule:` lines across 55 specs. The group will ask "why not check
    rules?", and that number is the answer.
20. **Same name, same type, across the app.** Values crossing concepts used to
    match by Rust representation; now they match by name, so two concepts that
    both say `Content` share a type whether or not they mean the same thing.
    The group may want to discuss the trade-off.
21. **Transitions as state.** "A canceled task never reopens" stays with the
    actions; if transitions keep coming up, they might deserve a form of their
    own.
