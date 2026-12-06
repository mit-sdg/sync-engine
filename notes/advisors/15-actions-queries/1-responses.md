# Actions and queries, round 1: responses

Responses to `1-brief.md`, saved verbatim.

---

## GPT-6.2 Astra

**A. Allow implicit output names under the same rule as inputs.** `status (Item) : (Status)` reads well; `(status: Status)` adds nothing. Prefer `publish (Item) : (publishedAt: Time)` because `publishedAt` tells a caller which time it receives. Require names where inference would be ambiguous: `(Time, Time)` is invalid; `(startedAt: Time, finishedAt: Time)` is clear. Treat inferred and explicit names alike as part of the public signature.

**B. Use `refuses NotADraft when the item is not a draft` (option 2).** `NotADraft` is a stable identifier, not an optional gloss on the prose. Putting it first makes the outcomes easy to scan and gives the reader a clear boundary: everything after `when` is prose, not an engine-checked predicate. Use `NotADraft` verbatim in Rust and on the wire. Scope the code to the action: a client or reaction identifies `Publishing.publish` and `NotADraft`, never the message text.

**Issues to settle before generation:**

- **A refusal rolls back the flow. What can react to it?** If `archive` refuses and its reaction writes an audit entry in the same transaction, the entry disappears too. I’d return the refusing action and code to the caller after rollback. If refusal reactions are needed, define them as starting a *new* flow after rollback; until then, don’t promise same-flow recovery.
- **`status (Item) : (Status)` promises more than the state does.** `[Item]` is an outside identity; not every such identity has been drafted. Write `status (Item) : optional (Status)` unless the query genuinely returns a status for every input. Keep `optional (Status)` (no row) distinct from `(status: optional Status)` (one row with a possibly absent field).
- **Creation needs an ownership rule, not special action syntax.** `draft (Item)` can admit a caller-supplied identity. For a concept that owns its identities, `create () : (Item)` is a sufficient signature; its implementation needs a supported way to obtain a fresh identity. Don’t imply that declaring an output mints one. Likewise, parameterized queries already fit, and `initialize ()` needs no new syntax unless the engine promises to call it automatically.
- **Check generated names, not just source names.** A query `published` yields the Rust row type `Published`; that name could already belong to a state type. Give generated rows and refusal enums dedicated namespaces or diagnose collisions at the declaration. Preserve a single output’s field name in client and reaction interfaces even when Rust returns a bare value.
- **Test effects separately from state promises.** A `publish` implementation that returns a `Time` but leaves the item a draft can satisfy both its Rust signature and the state checks. Test that successful publication changes the status and that its returned `publishedAt` equals the stored value. Also test that refusal leaves the state unchanged. That closes a real gap without introducing an effect language.

---

## Opus 5.5

# Advice: how actions and queries are written

## A. Implicit output names

Keep one rule everywhere: names are optional, as in SSF fields and inputs. `a Time` as a state field has the same weakness as `: (Time)`, and SSF already accepts it. A special rule only for outputs adds another thing to learn and gains little. The examples should name outputs when the type alone doesn't say what the value is.

Add two checks:
- **Two parts with the same implicit name are an error.** For example, `move (Item, Item)` gives two parts called `item`. The message should ask for names: `(from: Item, to: Item)`.
- **Implicit and explicit names collide the same way.** `(Item, item: Tag)` is also an error.

## B. How a refusal is written

Use option (2): `refuses NotADraft when the item is not a draft`.

- **The code matters most, so put it first.** Clients and reactions match on it, and renaming it breaks them. With the code first, the codes line up down the page, and a reader looking for `NotADraft` finds it without reading the prose.
- **Trailing parentheses can be ambiguous.** Prose can contain parentheses itself, as in `refuses when the item (a post) is not a draft (NotADraft)`. The grammar would then rely on "the last parenthesised word", which is fragile.
- **The SSF analogy is weak.** In `a set of People (Person)`, the parentheses give another name for the same thing. A refusal code is a different thing from its message.
- **Casing: `NotADraft`.** Uppercase words already mean values in SSF (classification values), and lowercase means names (fields, actions, queries). A refusal code is a value of the outcome, so uppercase fits, and it matches the Rust variant. Codes with spaces would bring back the joined-words rule for no gain.

## C. Problems with 1–5

1. **Faults have no way out of the generated traits.** `fn draft(tx, item)` returns `()`, and `status` returns `Status`. If an accessor finds a broken promise, or an item is missing, the code can't report it without panicking, which the guidelines forbid. Every trait method needs a fault channel. Either:
   - `fn publish(..) -> Outcome<values::Time, PublishRefusal>`, with `enum Outcome<T, R> { Done(T), Refused(R), Fault(Fault) }`, or
   - `Result<Result<T, R>, Fault>`, so `?` works on the accessors.

   I'd choose the nested `Result` for `?`.

2. **The `status` query is wrong for an unknown item.** "Exactly one row" can't be met for an item that was never drafted. Queries have no refusals, so `status (Item)` should return `: optional (Status)`. State the rule: queries never refuse, and absence is written `optional`.

3. **`draft` is missing a refusal.** Calling `draft` on an item that is already Published either resets it silently or faults on uniqueness. It should say `refuses AlreadyKnown when the item is already in the concept`. The proposal's own example shows how easy this is to forget.

4. **"publishedAt is now" needs a source of time.** If the implementation reads the clock, the core does input/output and replays aren't deterministic. Have the engine fix the time once per flow and expose it as `tx.now()`. Then every action in a flow sees the same "now".

5. **Actions that create a member.** A parameter (`[Item]`) holds identities from outside, so the concept must never mint one. A concept that owns its set, such as `a set of Posts`, needs a create action like `create () : (Post)`, backed by `tx.new_post()` in the generated code. Decide now that minting is only allowed for owned sets. The checker can then reject a "create" that returns a parameter type with no input.

6. **The generated struct name collides.** `pub struct Published` reuses the name of the classification value and subset `Published`. Whether or not the state codegen produces that name today, it will confuse readers. Name row structs after the query plus a suffix, for example `PublishedRow`.

7. **The order of `many` results is unspecified.** `Vec<Published>` needs a defined order to meet the "deterministic output" guideline. Declare that rows come in the order the implementation returns them, and that accessors iterate sets in insertion order. Then nothing depends on hash order.

8. **A single-column `many` should be `Vec<Item>`, not a one-field struct.** This follows the same "a single output is the value itself" rule.

9. **Refusals are per action.** Two actions can both declare `NotPublished`. Each action gets its own Rust enum, but the client and the reactions see the same code. That's fine; say so explicitly.

## Risks

- **Prose drifts from the code.** Behavior text and refusal messages are unchecked, so the code can stop matching them. The message is also what a client shows. Decide now whether the spec's text is the user-facing message or only documentation. I'd make it a developer-facing default only.
- **Refusals without data** will soon meet pressure like "which field was wrong?". Keep the code stable and add data later as an optional payload, not a new code.
- **Leaving checkable conditions for later** is right. Reserve `where` so the prose can't take it now.
- **Associated functions without `self`** leave no room for per-concept configuration later. That's acceptable under "only decided syntax", but adding `&self` later will touch every implementation.
- **Startup actions and optional inputs:** `optional X` inputs are already covered. Leave startup actions undesigned for now.

---

## Gemini 4 Neon

### A. Implicit output names

**Allow implicit names on outputs using the same rule as inputs and state fields, and forbid duplicate names within a tuple.**

One uniform rule (`(Type)` means `(type: Type)`) avoids stutter like `status (Item) : (status: Status)` or `create (Title) : (post: Post)`, while the duplicate-name check forces explicit names whenever two outputs share a type (`(start: Time, end: Time)`). Naming generic value types (`publishedAt: Time` rather than `Time`) belongs in style guidance, not a syntax special case.

---

### B. Refusal syntax and casing

**Use option (2) with `PascalCase` codes:**

```text
refuses NotADraft when the item is not a draft
```

- **Code first** keeps the stable contract (enum variant, client code, reaction target) aligned down the left edge and avoids parsing ambiguity if prose wraps or contains parentheticals (`when the item is not a draft (or already archived)`).
- **Future-proofing:** when refusals later gain payloads or checkable conditions, code-first extends cleanly (`refuses AlreadyPublished (at: Time) where item is Published`), whereas option (1) would produce nested parentheses (`(... (AlreadyPublished (at: Time)))`).
- **`PascalCase`** matches SSF's existing lexical rule—uppercase for types and classification variants (`InReview`), lowercase for fields and actions—and maps 1:1 to Rust enum variants with zero translation. Multi-word spaced codes (`Not A Draft`) fight both `InReview` and the surrounding prose.

---

### C. Problems and gaps in 1–5

1. **Contradiction: reacting to a refusal vs. rolling back the flow.**
   Point 2 says reactions match on refusal codes *and* that a refusal rolls back the flow. If a flow is one transaction and a refusal rolls back the entire transaction, a reaction to that refusal cannot commit inside it. Decide now whether a refusal: (a) rolls back only the refusing action (savepoint), (b) aborts the flow and triggers a fresh follow-up flow, or (c) is only returned to the caller (never reacted to).

2. **Total queries break on external parameters.**
   In the example, `status (Item) : (Status)` generates `fn status(tx: &ReadTx<'_>, item: Item) -> Status`. Because `Item` is an external parameter, a caller can pass an `Item` that was never drafted. With no refusal channel and a non-optional return, the Rust implementation can only panic (causing a fault) or fabricate a status. This should be `status (Item) : optional (Status)`, and the spec should state explicitly that queries are total (no refusals).

3. **No `&self` or capability seam for clocks and external inputs.**
   `publish` says `publishedAt is now`, yet `fn publish(tx: &mut Tx<'_>, item: Item)` takes no `&self` and no `Time` input. Static trait methods push implementations toward `SystemTime::now()`, breaking deterministic testing and replay. Either pass `now: Time` explicitly in the action signature (cleanest for pure concepts), add `&self` to `Actions`/`Queries`, or provide capabilities through `tx`.

4. **Generated struct name collisions and invisible output names.**
   `published () : many (Item, publishedAt: Time)` generates `pub struct Published`, which collides conceptually (and potentially in scope) with the `Published` subset/variant in the same concept. Suffix generated structs (`PublishedRow`, `PublishOutput`). Also note: unwrapping single outputs to bare `values::Time` erases `publishedAt` from the Rust signature; if reactions or JSON clients bind by output name, the Rust codegen must still preserve that name at the boundary.

5. **Owned identity creation and `set of X` trait bounds.**
   - For concept-owned sets (e.g., `create (Body) : (Comment)`), clarify whether `tx` mints the new identity (`tx.create_comment()`), since the caller cannot supply it.
   - Allowing `set of X` on value types (`set of Title`) requires opaque value types to implement `Ord` (for deterministic `BTreeSet`s rather than `HashSet`). State that constraint up front.
   - Confirm whether single-field unwrapping also applies to `optional (Item)` -> `Option<Item>` and `many (Item)` -> `Vec<Item>`, and forbid `: optional (...)` on action outputs (use refusals or field-level `optional X`).

---

### Risks

- **Conflating spec prose with client error messages:** `the item is not a draft` is developer-facing condition text, not safe or localizable UI copy. Treat the code (`NotADraft`) as the wire contract and the prose as documentation/diagnostics.
- **Single-to-multi output churn:** Adding a second output to an action flips its Rust return type from `Result<Time, E>` to `Result<PublishOutput, E>`, breaking callers/implementations unless single outputs also use a struct (a deliberate ergonomics vs. stability trade-off).
- **Partial writes before refusal:** If a Rust action mutates `tx` and then returns `Err(NotADraft)`, the engine must guarantee `tx` is discarded rather than committed.
