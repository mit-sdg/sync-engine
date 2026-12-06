# Advisory brief 1b: singletons, revised

This is a follow-up to brief 1 (singletons), in the same conversation. All the
background from brief 1 still applies. Do not read any other file, run other
commands, or search. This is analysis only: do not edit, create, or delete any
files, and do not write code. Answer directly in your reply.

---

## Why the question is back

All three advisors recommended option C: `a Terms with …` means exactly one,
`an optional Terms with …` means zero or one, and a plain singleton is allowed
only when nothing in it is required.

The lead designer then objected. Many singletons are absent only before the
application is set up, and are always present afterwards. Writing `optional`
for them is misleading, because readers take `optional` to mean "can come and
go".

A follow-up case shaped the revision. A deployment value is loaded by a
separate concept and copied in by a reaction:

```text
concept Configuring        ← reads deployment settings (an outside-world concept)
concept Banking            ← has a Terms with an Allowance and a PerItemLimit
```

```text
when Configuring.load() -> (allowance, perItemLimit)
then Banking.setTerms(allowance, perItemLimit)
```

(The composition syntax is only illustrative.)

## The revised design

### Meaning in SSF

- `a Terms with …` means **exactly one in every state a request can observe**,
  from the end of startup onward.
- `an optional Terms with …` means it **may be absent at any time**. It is
  used when absence is a real, meaningful state, such as "no grading policy
  has been marked final yet", which can also be undone later.
- The earlier rule "a plain singleton is allowed only when nothing in it is
  required" is dropped. Plain singletons are always allowed.

### Startup is a flow

1. When the engine starts, it runs a **startup flow** before serving any
   request. The flow is triggered by an engine event that reactions can
   respond to. There are two events:
   - `installed` fires once, on the very first start, when the store is empty.
     It is for defaults and one-time setup, and never overwrites values edited
     later.
   - `started` fires on every start. It is for deployment settings that should
     take effect on each redeploy.
2. The startup flow is one transaction, like every flow. Inside it, Terms may
   be missing for a while; only the committed state is checked.
3. **At commit, every plain singleton must exist,** with its required fields.
   This is the ordinary "required fields are present" promise. If nothing set
   Terms, startup fails and the server does not open:

   ```text
   startup committed without Banking's Terms, which must always exist.
     Set it during startup, for example with a reaction to Application.started.
   ```

4. After startup, every flow sees Terms. Generated Rust reads it directly, with
   no optional value to unwrap.

If code in the startup flow reads Terms before anything has set it, that is a
fault, and the startup flow rolls back with an error naming the singleton.

### Two ways to supply the first value

| Where the first value comes from | How |
| --- | --- |
| deployment, through another concept | a startup reaction calls `Banking.setTerms(…)` |
| the concept itself, as its own default | the Rust implementation supplies a starting value, stored on the very first start before the startup flow runs |

An example of the second:

```rust
impl banking::Initial for Banking {
    fn terms(&self) -> Terms {
        Terms { allowance: Days(0), per_item_limit: Days(5) }
    }
}
```

A starting value written in SSF is still rejected. SSF has no literals, since
value types are opaque.

### Examples

```text
a Terms with                      ← exactly one after startup
  an Allowance
  a PerItemLimit

a Window with                     ← exactly one; the implementation says it starts Closed
  a Status is Open or Closed

an optional Final with            ← genuinely absent until a policy is marked final
  a Policy

a Blocklist with                  ← exactly one; starts with an empty set; needs no starting value
  a set of Words
```

The rule of thumb for authors: is there ever a moment, after startup, when the
concept runs without it? If yes, write `optional`. If no, write a plain
singleton, and supply its first value during startup.

---

## What to send back

1. Is this better or worse than option C, and why?
2. Risks and failure cases. Be concrete. For example:
   - what happens on restarts, or when a new plain singleton is added to a
     concept in an application that is already running;
   - testing;
   - concept independence (a concept's state promise now depends on the
     application's startup reactions);
   - the two events, `installed` and `started`.
3. What you would change or simplify.

Keep the answer under about 600 words. Reply in your response; do not write
files.
