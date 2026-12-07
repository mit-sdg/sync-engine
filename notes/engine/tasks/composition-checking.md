# Task: the `composition` crate, step 2: checking

Decided: `notes/compositions/02-language.md` (the specification; this step
implements its rules) and `notes/engine/06-running-compositions.md` (what the
checked model must give code generation). Read `AGENTS.md` and the crate's
README as step 1 left it.

Step 1 reads `.composition` files into a written model. This step turns the
written model, the checked app (`app` crate), and the concept schemas
(`concept` crate) into a **checked model**, kept separate from what was
written, with diagnostics. Flow analysis across reactions (the trigger graph,
cycles, order warnings, the flow tree) is step 3; leave a clean place for it.

## What to check

1. **Names:** instances (from the app), their actions and queries (from the
   schemas), views, computations, constants, variables; requests in their own
   namespace; a name bound once per body; locals of `each` / `for each` and
   nested fields; contextual keywords.
2. **Calls:** arguments by part name, bare names and `c.item` passing to the
   same-named part, one unlabelled argument for a one-part call; required
   versus optional parts; results (a value, a row, a list), taking rows
   apart, `.field` access; a several-column action output never answered or
   passed whole.
3. **Types:** identity kinds from the app's bindings (a parameter filled by
   one type or an `or` list), `is a` narrowing, `x in Concept.Set` (top-level
   owned sets, matching member type); value types matched across concepts by
   name flow (decided: values crossing concepts are inferred; the Rust build
   checks representations); classification values resolved by the expected
   type; ordering only on types that can be ordered (record the requirement
   for the build).
4. **Missing values** (section 3): maybe-missing tracking through lookups,
   fields, `otherwise none`, `none`, optional parts and columns;
   `is`/`in`/conditions false; `is not`, ordering, and `not` rejected on a
   maybe-missing value, with `and`/`or` narrowing left to right; `exists` /
   `no` only on calls that may find nothing; `x is none` rejected.
5. **Steps and exits:** every request path ends in exactly one `answer`,
   `fail`, or `commit error`; `check` and `otherwise Code` only in requests;
   answers of one request have one type (`email: none` taking its type from
   the other answer); handlers name a refusal the called action declares (or
   a generated `<Part>NotFound`) and sit under a step with one action call;
   `ignore` never leaves a used output unbound; `for each … where` filters at
   loop start.
6. **Reactions:** triggers (`when`, `after`, `or` with the same names and
   types, `when started` alone), `where` facts (names that must exist, `each`,
   conditions), `then` steps; a reaction never answers.
7. **Views:** header fields (with `optional`), every field bound, `include`
   naming fields, total `: (fields)` views, nested fields, `order by` /
   `limit` / `offset` last, views written in code (`reads`).
8. **Wire shapes:** each request's input and answer types and its error codes
   (its own and the refusals it lets through), as code generation needs them.

Every rule gets a stable diagnostic kind and a message with a hint in the
crate's messages module.

## Test files

- `compositions/examples/blog/`: compositions over `apps/examples/Blog.app`
  and the example concepts, exercising every rule; they check with no
  diagnostics.
- `compositions/bad/`: one line per checking diagnostic kind, with
  `.expected` snapshots.
- Rust tests for the checked model's shape through the public entry point.

## Rules

Follow `AGENTS.md`. Dependencies: `source`, `concept`, `app`, `pest`. Do not
commit, push, or edit `notes/`. Where the specification is ambiguous, choose
the reading closest to its examples, list it, and keep going.

## Done means

`~/.cargo/bin/cargo test --workspace`, `clippy --all-targets -- -D
warnings`, `fmt --check`, `cargo doc --workspace --no-deps` pass with no
warnings.

## Report back

The checked model's types, the diagnostic kinds, line counts, every
ambiguity and how you read it, and judgment calls.
