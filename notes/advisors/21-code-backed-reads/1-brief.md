# Advisor round: reads written in code (an escape hatch)

You reviewed the composition language until all three of you were happy with
v9 (`notes/compositions/drafts/language-v9.md`). Today it has two ways into
the host language (Rust):

- **Computations:** pure functions declared with a full signature and
  implemented in code (`computation notificationMail (kind: Notifying.Kind,
  subject: Notifying.Subject) : (text: Mailing.Text)`); no state, no actions,
  never missing. Called like views.
- **Concepts:** any logic over a concept's own state lives in its actions and
  queries, which are code.

**The question.** Should there also be a way to write a *read across several
concepts* in code, for reads too algorithmic for views (a graph walk of
unknown depth over two concepts, a ranking with complex scoring, a diff
between two concepts' data)? The lead designer wants to make sure the
language never ends up unable to do something an application needs, wants
the language **as small as possible**, would be fine if computations can
cover it, and does **not** want the word "Rust" in the language.

**Evidence.** In commons, all 11 uses of `compute` call pure functions (mail
text, task-list keys, a setup-secret check). The earlier language's escape
hatch for custom reads (`custom`) has 0 uses. So commons needs none of this
today; the question is future applications.

**Options** (or better ones):

- **A. Computations only, a little wider:** a computation may take lists and
  rows as inputs and return many rows; a view gathers the data declaratively
  and passes it in. No state access from code. Recursion of unknown depth
  over one concept is that concept's query.
- **B. Views implemented in code:** a view declared with its signature and the
  concepts it reads, with no body, implemented in code with read-only access
  to exactly those concepts (`view relayLegs (relay) : many (leg, runner,
  distance) reads Relaying, Rostering`, or `extern view …`, or another
  spelling).
- **C. One escape hatch:** computations that may optionally declare `reads
  Concept, …`, getting read-only access to those concepts; no separate
  code-backed view.
- **D. Something else.**

**What to weigh:** whether each option can do everything an application may
need (what can A *not* do?); the number of forms and keywords; keeping the
static picture (what a read touches, for read planning, the order checks, and
parallel flows later); never calling actions from code; testability; how it
reads to a student; consistency with the rest of v9.

**Send back:** your recommendation, the exact syntax with one example
(declaration and use), what it cannot do, and risks. Under about 600 words.
