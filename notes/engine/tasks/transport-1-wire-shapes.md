# Task: transport step 1, identity spelling and wire shapes

Plan: `notes/engine/07-http-transport.md` (approved by the lead designer,
2026-12-07; read it all). This step prepares the engine and the generated
registry; the HTTP crate comes next.

## What to build

1. **Identity text `Origin.Name~17`.** The engine's one spelling changes
   from `Posting.Posts/17` to `Posting.Posts~17` (split at the last `~`;
   the existing kind and number checks stay; `/` is no longer accepted).
   Update everything that spells identities: engine wire tests, the Blog
   fixtures (`commons-resolve.json` and its harness), the forum's replay
   harness, concept tests, and the forum's `linkedPosts` computation (links
   in post content name identities in the new spelling).
2. **Wire shapes.** A small, data-only description of what a value looks
   like on the wire, in `engine::wire` (for example `Shape`): boolean,
   integer, decimal, text, time (milliseconds), an identity of one or more
   origin names, a classification with its values, a list, a set, an
   optional (absent key) and a nullable (`null`) field, and a row of named
   fields in order. `Wire` gains `fn shape() -> Shape` (no default): the
   engine's built-ins and every hand-written value type in the examples and
   the forum implement it, and the generator emits it for identities,
   classifications, rows, answers, and inputs.
3. **The registry describes each request:** besides `name`, `address`,
   and `errors`, its `input` shape, its `answer` shape, and whether it may
   **write** (it may call an action, directly, through a view, a handler, or
   the reactions it sets off, or record an `after` run), from the checked
   model and flow analysis. Requests that cannot write are what a later
   step may serve over `GET`.

## Tests

The shapes of a few Blog requests and of the forum's `/posts/edit` and
`/threads/forItem` as snapshots; `writes` true and false cases (a request
that only reads, one whose reaction writes); identity decoding rejects the
old `/` spelling; the forum replay still 410/411.

## Rules and done means

Follow `AGENTS.md`. No new dependencies. Don't commit or edit `notes/`.
Workspace tests, clippy with `-D warnings`, `fmt --check`, docs; snapshots
regenerated and reviewed.

## Report back

The `Shape` type and the new `Request` fields as written, a generated
example, line counts, judgment calls.
