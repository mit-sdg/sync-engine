# Advisor responses: singletons

Responses to `ssf-01-singletons.md`, saved verbatim from each advisor's final reply.

---

## Opus 5.5

**Recommendation: Option C.** Mark a singleton that can be absent with `optional`, the same way fields are marked.

1. **Recommendation and reasoning**

   - **It is consistent with fields.** `optional` already means "may be absent." Using it for singletons adds no keyword and no new rule. Promise 2 ("required means present") then covers singletons as written, so a singleton can no longer promise something that is false at startup.
   - **It matches what readers expect.** Elsewhere in SSF, a bare `a X` means X is there. Under B, `a Terms` would quietly mean "maybe," while `a Learner` inside a set means "always." C keeps one meaning for `a`.
   - **A plain singleton is still useful.** It is the right form for concept-wide containers: a `Blocklist` holding a set, a `Settings` whose entries are each optional, or a queue as a `seq`. These exist from the start and are never "missing" in any useful sense.
   - **The generated Rust is clear.** For `an optional Terms`, reading returns `Option<&Terms>`, and setting takes a complete `Terms` value. Because of that, the allowance and the limit must arrive together, and the type system enforces it. A clear operation removes it. For a plain singleton, reading returns `&Settings` with no `Option` to unwrap, and there is no create or delete.
   - **It replaces prose with a checked declaration.** The three `Rule:` lines in the real application ("absent until set") become declarations the engine checks.

2. **Risks and failure cases**

   - **A required classification blocks a plain singleton.**
     ```text
     a Policy with
       a Mode is Strict or Lenient     ← error under C
     ```
     The author has two ways out. One is `an optional Mode is …` plus a prose rule like "unset means Lenient," which is a default in disguise. The other is making the whole `Policy` optional. Either way, the pressure toward defaults (D) comes back. The error message needs to say exactly this: "`Policy` has required `mode`; write `an optional Policy`, or make `mode` optional."
   - **Partial setup needs two levels of `optional`.** Suppose the application sets the allowance first and the limit later:
     ```text
     an optional Terms with
       an Allowance
       an optional PerItemLimit
     ```
     This is correct but harder to read: Rust returns `Option<&Terms>` whose `per_item_limit` is itself an `Option`. In practice, partial setup is often a sign the fields belong in separate singletons.
   - **English can mislead.** "An optional Terms" can be misread as "users may opt out of the terms." Documentation can handle this, but it is a real misreading.
   - **Odd combinations.** A classification on a singleton creates subsets like `Strict Policies` that hold at most one member. This is harmless, but you may want to forbid using a singleton as the type of another declaration's field.

3. **What I would reject**

   - **A:** Its promise is false at startup, which is the problem we started with. Authors would keep writing `Rule:` lines to explain the gap.
   - **B:** It makes `a` mean one thing for fields and another for singletons. It also gives up "exactly one" even where it holds: `Settings` would read as `Option<&Settings>` although it always exists, so every caller unwraps something that cannot be absent.
   - **D:** This is the strongest objection of the four. SSF value types are opaque and there are no primitives, so a literal `allowance 0` has no meaning in SSF. Rust decides what an `Allowance` is. Defaults would require a literal syntax for every type, which grows the language a lot. If startup values are needed, they belong in Rust code or in an action.

4. **Options the brief missed**

   - **E: decide from the fields.** "Exactly one" if nothing inside is required, otherwise "at most one," with no keyword. I would reject this. Adding one required field to `Settings` would silently change its meaning and change the Rust type from `&Settings` to `Option<&Settings>`. Under C, the same edit produces a clear error instead.
   - **F: top-level fields.** Treat the concept itself as the singleton, so `an optional allowance Days` is written at the top level with no wrapper. This reduces the language by one construct. But it loses the grouping that lets the allowance and the limit be set together, and it mixes concept-wide fields in with set declarations. I would keep wrappers. It is still worth telling the SSF designers, since it is the most minimal option.
   - **G: values supplied by the application.** If the terms really come from deployment rather than from an action, they are not state. They would be closer to a value parameter on the concept, like `[Learner]`. That is out of scope here, but it shows that some singletons people write as "absent until set" are really configuration.

---

## GPT-6.2 Astra

---

**Choose C.** Read `a Terms` as exactly one and `an optional Terms` as zero or one. That gives `optional` the same meaning at both levels. In Banking, the terms can be absent, but whenever they exist, both the allowance and the per-item limit are required. A reader can see that promise in the declaration, and the engine can check it at commit.

For a plain singleton, the precise test should be **whether empty field values satisfy the declaration at startup**. A plain `Blocklist` can start with an empty set of words. Its reader always gets a blocklist, and an action can add the first word without first creating the blocklist. A plain `Terms` with a required `Allowance` should produce a specification error naming `Terms.allowance`. The engine can determine that before the application runs. Generated Rust then follows the declared cardinality: reading `Blocklist` yields `Blocklist`, and reading optional `Terms` yields `Option<Terms>`. Once the caller has `Terms`, it can read its allowance directly.

**Two risks matter.** First, `an optional Settings with an optional Banner` admits both absent settings and present settings with no banner. If those states mean the same thing to the concept, plain `a Settings` expresses the intent better. Second, “at most one” says nothing about history. Optional `Terms` may be absent again after having been set. If an existing grant always needs terms, the action that clears them must refuse while grants remain, or the specification needs a checked constraint expressing that dependency. A prose rule alone gives no enforcement.

**I would reject A, B, and D for this engine.** A leaves Banking without a valid initial state. B handles Banking concisely, but makes even a plain blocklist optional and gives the author no way to promise it always exists. D can work when there is a genuine default. Here, choosing zero as an allowance makes a policy decision that “terms have not been set” deliberately leaves open. Defaults would also require a way to denote values of opaque types. C reuses an existing word and needs only a startup validity check.

**A missing option is atomic initialization.** An application could supply an allowance and limit in a required creation transaction, with the concept becoming available only after that transaction commits. Then plain `Terms` could have required fields and exist in every observable state. I would reserve that lifecycle change for a concept that must be configured before its first request. The Banking example explicitly needs absence to be an ordinary state, which C already expresses.

---

## Gemini 4 Neon

### 1. Recommendation: Option C (`optional` on singletons)

Use `optional` on top-level singletons just as on fields: `an optional Terms with …` means 0..1 (absent until set), while `a Settings with …` means exactly 1 and is valid only when every field in it can start empty (optional fields, sets, or sequences).

Why this fits SSF best:

- **Zero new keywords, full uniformity.** Top-level declarations obey the exact same cardinality rule as fields: `a` = 1, `an optional` = 0..1, `a set of` / `a seq of` = 0..n.
- **Honest specifications.** `an optional Terms with an Allowance / a PerItemLimit` tells any reader—without a prose `Rule:` line—that `Terms` may be absent, and when present both fields exist atomically. All three `Rule:` lines in the existing application disappear.
- **Clean generated Rust.** `an optional Terms` maps to `Option<Terms>` (with required fields inside); `a Settings` maps directly to `Settings`, avoiding awkward `Option<Settings>` unwrapping and two distinct "empty" states (`None` vs. `Some` with all fields `None`).
- **Clear role for plain singletons.** A plain singleton groups concept-wide independent optional settings or collections that exist from startup.
- **Fail-fast checking.** Rejecting `a Terms with an Allowance` at spec-check time catches unsatisfiable initial states immediately rather than failing at commit time.

---

### 2. Risks and failure cases of Option C

**1. Concept-wide classifications (state machines) get a phantom third state.**

```text
concept Enrolling [Learner]

a Window with
  a Status is Open or Closed
```

Option C rejects this because `Status` is required and the engine cannot choose `Open` or `Closed` at startup. The author must write `an optional Window with a Status is Open or Closed` (or `an optional Status`), introducing an unwanted `None` state that every action must handle even when the concept should simply start `Closed`.

**2. Evolution cliff on plain singletons.**

```text
a Settings with
  an optional RetentionDays
  an optional Banner
  a TimeZone              ← now a spec error
```

Adding one required field forces flipping `a Settings` to `an optional Settings`. That ripples through every Rust call site reading `retention_days` or `banner`, and prevents setting `Banner` before `TimeZone` is configured.

**3. Minor friction.** Plain singletons make redundant wrappers tempting (e.g., `a Blocklist with a set of Words` instead of top-level `a set of Blocked Words`). Also, `an optional Terms` permits unsetting `Terms` later unless actions forbid it—acceptable, since permanence is behavioral, not structural, though worth noting.

---

### 3. What to reject, and why

- **Option A (keep "exactly one"):** Unsound under empty initial state. Any flow touching the concept before `Terms` is populated fails commit, or generated Rust must silently diverge from the spec (`Option<Terms>` or runtime panics).
- **Option B (singletons always mean 0..1):** Breaks SSF's core reading rule. In `a Terms with / an Allowance`, `a` means 0..1 on line 1 and 1 on line 2. It misleads readers and forces double-optionality (`Option<Settings>` containing `Option<Banner>`) and boilerplate lazy-creation code for always-present containers.
- **Option D (default values in SSF):** Contradicts SSF's opaque value types and lack of built-in primitives—writing `allowance 0` would require adding primitive types and literals (or Rust escape hatches) to a minimal notation. Worse, many required fields (`Allowance`, `CourseStart Time`, or parameter types like `Learner`) have no legitimate default; defaults invite fake sentinel values.

---

### 4. Options the brief missed

- **Concept initialization (startup contract):** Require concepts with non-empty plain singletons to be instantiated via a startup action or Rust-provided initial values before normal flows run. Then `a Terms with an Allowance` truly means "exactly one, always" without adding literals to SSF. *Tradeoff:* adds lifecycle machinery and does not fit settings configured later via UI at runtime.
- **Bare top-level optional fields (no wrapper):** SSF already allows top-level `a set of Words`. Allowing top-level `an optional RetentionDays` eliminates dummy plain-singleton wrappers (`a Settings`), reserving `an optional Terms with …` strictly for atomic all-or-nothing groups.
- **Initial stage for classifications only:** Unlike opaque value types, classification labels are already SSF symbols. Allowing an initial value on a classification (e.g., marking `Closed` as initial) would resolve the `Window` failure case under Option C without introducing primitives or literals.
