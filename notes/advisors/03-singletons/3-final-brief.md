# Advisory brief 1c: singletons, final check

This is a short follow-up to briefs 1 and 1b, in the same conversation. Do not
read any other file, run other commands, or search. This is analysis only: do
not edit, create, or delete any files, and do not write code. Answer directly
in your reply.

The three advisors' answers to brief 1b were combined into the version below.
Where the advisors disagreed, the choice made is marked.

## Final version

### Meaning in SSF

- `a Terms with …` means **exactly one in every committed state**. An empty
  store is never a committed state, because startup is the first commit.
- `an optional Terms with …` means absence is a real state that the concept's
  actions must handle. Use it for values that a person enters later, through
  the running application. The concept genuinely runs without them until
  then.
- **Rule of thumb for authors:** is there ever a moment, after startup, when
  the concept runs without it? If yes, write `optional`. If no, write a plain
  singleton, and supply its first value during startup.

### Engine and compositions (recorded alongside SSF, not part of it)

1. **Startup is a flow, run on every start** before any request is served. It
   is triggered by a `started` event that reactions respond to. `started`
   means deployment owns the value: on each restart it overwrites edits, and if
   the deployment source fails, the server does not open. Startup reactions
   follow the normal, deterministic flow order.
2. **Starting values are filled per singleton.** At the beginning of each
   startup flow, inside its transaction, any plain singleton that is missing
   and has a starting value from the Rust implementation gets that value. This
   covers the first install, a singleton added in a new version, and a newly
   added concept. Changing a starting value in code does not change stored
   data.
3. **There is no `installed` event for now.** *(The advisors disagreed: two
   advised dropping it and one advised keeping it with a defined order.)* With
   per-singleton starting values, its only remaining use is "seed once from
   deployment, then editable". If a real application needs that, a
   per-concept "this concept's state was just created" event can be added
   later.
4. **Plain singletons cannot be cleared.** Generated Rust offers set and
   replace only. So the "must exist" check can fail only at startup, never in
   a request.
5. **Tests run the same startup check.** The test harness takes starting
   values up front, with no back door for seeding state directly.
6. **The startup error says what to do:**

   ```text
   Startup rolled back: Banking's Terms is missing.
     Actions that set it: Banking.setTerms.
     Set it from a reaction to "started", or give Terms a starting value.
   ```

   A read before anything has set the singleton is a fault. Its error names
   the reader and the singleton.

### Left open

- Writing a classification's starting value in the specification, so that
  "Window starts Closed" is visible to readers. Classification values are
  already SSF words, so this needs no literals.
- Several processes during a rolling deploy.

## What to send back

One of: **accept**, **accept with a change** (say which), or **reject** (say
why). Then name any remaining concern you consider serious. Keep it under 200
words.
