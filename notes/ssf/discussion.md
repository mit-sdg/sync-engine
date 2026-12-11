# SSF: topics for discussion

Open questions, ideas the proposal ([introduction.md](introduction.md)) leaves
out, and arguments worth bringing back. The finer rules are in
[reference.md](reference.md). Where I have a recommendation, it says so.

## The guiding principle

1. Keep the language minimal, with a few simple primitives, while making it
   pleasant to use. Extend a form the language already has before adding a
   keyword, and avoid arbitrary limits. The language never changes your words:
   keywords are fixed, and your names are never inflected (which is why there's
   no pluralizer).

## What `Rule:` lines are for

2. **Their job.** Should `Rule:` lines have one narrow job (a promise about the
   state that SSF can't express, kept by every action), or go? Both advisors
   chose the narrow job, with transition rules allowed
   ([round 35](../advisors/35-rule-lines/)); open with the lead designer.
3. **No formal subset of `Rule:` lines.** Commons has 270 of them across 55
   specs. That is the answer when the group asks "why not check rules?".
4. **Transitions as state.** "A canceled task never reopens" stays with the
   actions; if transitions keep coming up, they might deserve a form of their
   own.
5. **Alloy-style counterexamples** once action specs are formal: the
   proposal's Alloy comparison invites it.

## Promises SSF could add

The proposal's section 8 lists what SSF leaves to the actions. These are the
candidates for an extension. *Recommendation:* add one only when real concepts
keep needing it.

6. **A reference that must share an owner.** In `a set of ReadPositions with a
   User, a Room, a lastRead Message`, nothing stops the message from belonging
   to a different room. One of the two most common needs.
7. **Uniqueness across several stages** of one classification: at most one
   Held or Confirmed reservation per room and slot. The other common need;
   related, a count limit on a subset ("at most one Open Window").
8. **Uniqueness over a whole collection.** `unique members` reads three ways,
   and adding it later breaks nothing.
9. **A uniqueness constraint on a derived key** (a key computed from a display
   value), where the value type's own equality isn't the right key.
10. **Counts and quorums.** "Approved after two of three approvers sign" is up
    to an action deciding when to move a request to Approved. Since a stage's
    fields go away when a member leaves it, signatures that must outlive
    Pending belong outside that stage.
11. **Identities for computed things.** The occurrences of a recurring event
    have no identity until a concept stores them.

## More tempting mistakes

Found in commons; the proposal's section 9 has the main ones.

12. **Order that's only implied.** About 30 commons sets, and seven in the
    forum, were listed in arrival order without saying so. A set has no order
    to rely on; if the order matters, it's a `seq`.
13. **Exactly one of two fields.** `an optional User` and `an optional Group`
    with "Rule: exactly one" is a classification in disguise: `a Kind that is
    Personal or Shared`, with `a set of Personal Grants with a User` and `a set
    of Shared Grants with a Group`.
14. **A subset-typed field used as a precondition.** `a Review with a Done
    Task` promises the task stays Done for as long as the review exists, so
    reopening the task breaks the commit. If you meant "only review done
    tasks", write `a Task` and let the action refuse.

## Classifications and choices

15. **Guidance for choices that aren't stages** (not yet agreed): choices that
    need different inputs become separate actions; choices that can be listed
    or renamed become a set with identities (`a set of Roles`); outside data is
    an opaque value type; a member's stage is a classification input. Also
    proposed: a warning when a classification input (`move(grade, to: Stage)`)
    can pick a stage whose required fields the action doesn't take as input.
16. **Actions clearing stage fields themselves,** instead of the fields going
    away with the stage. Against it: the fields are part of being in the stage,
    and every transition would repeat the bookkeeping.

## Singletons

17. **Rolling deploys and starting values.** A new process changing a starting
    value under an old one, or an old process restarting with old values:
    starting values come from the generated `Initial` and an action can replace
    them, so which wins after a restart?
18. **A singleton's starting value written in the spec** ("the window starts
    Closed").
19. **A required singleton added in a later version** of an existing store:
    check that `Initial` or a declared migration fills it.

## Identities and the wire

20. **Temporary references for client-side creation,** for an offline client
    that creates members before the server has seen them. Request keys already
    make retries safe; this waits for a real offline client.
21. **Symbolic names for members in tests.** Errors print a member's wire form
    (`Concept.Set~N`); tests might read better with names.
22. **A displayable code beside a credential:** a value people can read and
    share (a join code), rotatable without touching the secret.

## Sequences and collections

23. **A list without repeats, and fields on seq fields.** The proposal's
    answer for now is a set with an index field. Not every seq can be an
    ordered set: playlists and score histories repeat.
24. **Why `with` on a set field, and not a `per` keyword:** two `per` fields
    would be two independent maps (bread could have a unit for salt but no
    amount).
25. **How deep `with` blocks may nest:** no limit is designed; decide when a
    real concept needs one.
26. **A pull toward documents.** Deep nesting turns SSF into a document schema;
    the journal cost of entries inside a row (proposal, section 6) is the
    concrete reason to keep it shallow.

## Names and types

27. **Same name, same type, across the app.** Values crossing concepts match by
    name, so two concepts that both say `Content` share a type whether or not
    they mean the same thing. The group may want to discuss the trade-off.
