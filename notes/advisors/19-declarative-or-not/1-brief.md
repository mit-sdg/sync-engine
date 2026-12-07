# Advisor round: should the composition language stay declarative?

Answer directly from this brief. Do not read other files, run commands, or
browse.

## Context

sync-engine builds applications out of **concepts**: small, independent
pieces of behavior, each with a state, actions (which may refuse with a
declared code, such as `NotADraft`), and queries. Concepts never call each
other. A **composition** connects them: reactions ("when this action happens
in one concept, do that in another"), requests from clients, and reads for
clients. Compositions are written in a text language and **compiled to
Rust** (decided); every request runs as one transaction (a flow) across
concepts. Concepts are written in Rust against generated interfaces.

An earlier version of the framework had a **declarative** composition
language, embedded in TypeScript. A real application (a course forum) uses
it heavily: 184 request handlers, 41 reactions, 55 reusable conditions
("views"), 75 response shapes ("formers"). Its model: every piece is a rule
`when <action happened> where <conditions> then <actions>`. Rules are
independent and unordered; a request handler is lowered to several sibling
rules on a request action, one per outcome (success, forbidden, not found),
with disjoint conditions; a name used twice must be equal (unification); a
multi-step handler is lowered to rules chained on each step's completion.

**When this was taught at MIT, students often could not understand what was
going on.** Likely causes: request plumbing visible in the rules (request
IDs, step rules); variables declared up front and bound somewhere later;
implicit equality between repeated names; outcomes written as pairs of
opposite conditions (`mayManage` / `mayNotManage`, 95 times) with no
"otherwise", so a request with no matching rule hangs; TypeScript builder
syntax; several words for similar ideas.

The lead designer wants a text language modeled on that one, but much easier
to read and write, and asks the basic question: **should it stay
declarative?**

## Four tasks in three styles

The concepts: Posting (owns posts, with an author), Publishing (draft,
publish, archive; `publish` may refuse `NotADraft`), Reviewing (reviews of
posts, pins), Flagging (flags on posts or comments), Sessioning (who is
signed in). Syntax below is illustrative only.

**T1, a request:** publish a post; only its author may; answer the
publication time.
**T2, a reaction:** when a flag on a post is upheld, archive the post.
**T3, a cascade over rows:** when a post is archived, unpin all its reviews.
**T4, a read:** the feed: published posts with their author and title.

### Style D: declarative rules (the earlier model, cleaned up)

```text
rule PublishOwnPost
  when request publish (session, post)
  where Sessioning.current (session) : (user)
        Posting.get (post) : (author)
        author = user
  then Publishing.publish (item: post) : (publishedAt)
       answer (publishedAt)

rule PublishOthersPost
  when request publish (session, post)
  where Sessioning.current (session) : (user)
        Posting.get (post) : (author)
        author != user
  then answer error Forbidden

rule AnswerNotADraft
  when Publishing.publish (item) refuses NotADraft   -- inside a request
  then answer error NotADraft

rule ArchiveUpheldPosts
  when Flagging.uphold (flag)
  where Flagging.flagDetails (flag) : (target)
        target is Posting.Post
  then Publishing.archive (item: target)

rule UnpinReviewsOfArchived            -- fires once per matching row
  when Publishing.archive (item)
  where Reviewing.reviews (item) : (review)
  then Reviewing.unpin (review)

view feed : many (post, author, title)
  Publishing.published () : (item: post)
  Posting.get (post) : (author, title)
```

### Style I: imperative handlers (no rules)

Everything is explicit code in handlers; there are no reactions, so a
cascade is called where the action is called.

```text
request publish (session, post)
  user = Sessioning.current (session)
  if Posting.get (post).author != user
    fail Forbidden
  publishedAt = Publishing.publish (item: post)   -- a refusal fails the request with its code
  return publishedAt

request uphold (session, flag)
  ...permission check...
  Flagging.uphold (flag)
  target = Flagging.flagDetails (flag).target
  if target is Posting.Post
    archivePost (target)

function archivePost (post)
  Publishing.archive (item: post)
  for review in Reviewing.reviews (post)
    Reviewing.unpin (review)

read feed
  for post in Publishing.published ()
    p = Posting.get (post)
    yield (post, p.author, p.title)
```

### Style H: hybrid (declarative triggers, step-by-step bodies)

Reactions stay independent rules attached to actions, so a cascade is
written once and fires wherever the action happens; but each request and
each reaction body reads top to bottom, with an explicit "otherwise", and no
implicit equality. Reads are declarative shapes.

```text
request publish (session, post)
  user = Sessioning.current (session)
  check Posting.get (post).author = user, otherwise Forbidden
  Publishing.publish (item: post) : (publishedAt)   -- a refusal answers its code
  answer (publishedAt)

reaction ArchiveUpheldPosts
  when Flagging.uphold (flag)
  target = Flagging.flagDetails (flag).target
  check target is Posting.Post
  Publishing.archive (item: target)

reaction UnpinReviewsOfArchived
  when Publishing.archive (item)
  for each review in Reviewing.reviews (item)
    Reviewing.unpin (review)

read feed : many (post, author, title)
  each Publishing.published () : (item: post)
    Posting.get (post) : (author, title)
```

## Questions

1. **Readability and writability for students** new to concept design: which
   style (or which mix) would they understand and write correctly most often,
   and why? Which of the likely causes above does each style fix or keep?
2. **What each style costs the engine and the design:** knowing statically
   what an action can trigger (for checking cycles and explaining a flow);
   planning and batching reads; running flows in parallel later; determinism
   (order of independent reactions); keeping concepts independent and
   cascades written once.
3. **Refusals and errors:** how a refused action, a failed check, and a
   request's answer fit each style.
4. Anything the declarative model gives that must be kept, and anything that
   must go, whatever the style.

## What to send back

Your recommendation (a style or a precise mix), with T1–T4 written the way
you would want them, and the risks. Under about 900 words.
