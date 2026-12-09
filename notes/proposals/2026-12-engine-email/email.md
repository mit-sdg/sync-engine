Subject: The new engine: what changed, and a few things to discuss

Attachment: engine-examples.txt

Hi Daniel and Eagon,

Thanks for the feedback at the meeting. Here's the engine again in writing, with
the questions that came up.

First, why a new engine. We needed four things the current one makes hard:
performance, transactions, easier concepts and compositions, and less
machinery. Opening the latest-threads feed in commons is 946 MongoDB
operations on main (9,909 on the version I ported), and at 100 users commons
serves about 17 requests a second on one core. In commons each action commits on
its own, so a request that fails halfway can leave its earlier writes behind.
Implementing a concept means a TypeScript class that manages its own MongoDB
collections, and a request is several syncs over Requesting tied together by
request ids. And there's machinery we don't need: stored request records,
frames, the pluralizer and aliases, primitive types, and triggers no app uses.

So I took a stab at all four. Commons' forum now runs on the new engine with the
same frontend: 410 of commons' 411 fixture steps give the same answers (the one
that differs is a bug in the fixture), and it serves about 500 requests a second
on one core. The rest of this email is what changed and what it means.


1. SSF, and what each part becomes in the engine

The idea behind all of it is that the engine now owns the concept state and
checks it at every commit, so each declaration has to mean exactly one thing.
You already saw the list in my SSF email; here is what each part turns into.

There are no primitives. Every type that isn't a set, a subset, or a parameter
is a value type, and the concept's implementation defines it. Take
Authenticating from the forum:

  a set of Users with
    a unique Username
    a PasswordVerifier
    an Email

From this the build generates a few things you never write yourself. It gives
you an opaque UserId type, so you can't mix it up with a post id; on the wire
it is spelled Authenticating.Users~12. It generates the row (username,
passwordVerifier, email) and a table for it in the engine's store, while the
concept object itself holds no data. Because the username is unique, it
generates an index-backed lookup find_by_username that returns at most one
user. Rows are read through read-only views and changed only through generated
setters such as set_password_verifier, so indexes and checks stay right.

It also generates one trait for the actions and one for the queries, with the
parameter types from the spec. Each action's "refuses X when ..." lines become
an enum of exactly those codes, so an action can't refuse with anything else.
Queries only get read access, so a query that tries to write won't compile.

What you write by hand is small. You define the value types: Username and Email
are text, Password hides itself in logs and turns into an scrypt verifier, and
PasswordVerifier checks its scrypt parameters when it is loaded. Equality is
also yours, so if names should compare ignoring case, the Name type says so.
Then you write the bodies of the actions and queries, using the generated
table.

The engine provides storage and identities, the indexes, the commit checks, the
transaction around each request, the time and randomness a flow uses (so flows
replay the same way in tests), and the encoding of rows and identities for HTTP
and the journal. A value type you define says how it's written; most are just
text. The "Rule:" lines stay prose, and nothing checks them. In Authenticating,
the scrypt rule is kept by the PasswordVerifier code.

Here is what the rest of the list means for the engine. A classification like
"a Stage is Open, Upheld, or Dismissed" means each flag is in exactly one stage.
It becomes an enum, and moving a flag is one write; a stage can have its own
fields, and they go away when the flag leaves it. With seq, the order is state,
so the engine keeps the order of a seq and never keeps a hidden order for a
set.

Singletons are set by the startup flow, which runs before any request. If
startup leaves one unset, the app doesn't start. Identities are picked by the
engine, never change, and are never reused, and an identity is never a
credential: credentials are values (Sessioning has a unique Token).

At every commit the engine checks five promises for what the request touched:

  1. a set holds everything of its type that the state mentions
  2. required fields are present
  3. a subset-typed field holds a member of that subset
  4. containment holds
  5. uniqueness holds

If one breaks, the whole request rolls back with an error that names the
declaration. The engine never repairs anything on its own.


2. Who owns an invariant like uniqueness?

In the forum's Flagging:

  a set of Open Flags with
    unique reporter and target

The action owns it. flag() looks for an open flag from the same reporter on
the same target, using the generated lookup, and refuses with
FlagAlreadyExists if it finds one.

The engine doesn't make anything unique. It does two things with the line: it
keeps the index behind that lookup, and at each commit it checks that no two
open flags share a reporter and target. If they ever do, the whole request
rolls back and the client gets an internal error with a trace id. So it works
like a database constraint, a safety net for bugs, and in the forum it never
fires. It also covers actions written later: one that reopened a flag without
checking would be caught.

The question you raised is fair: the refusal line already says this, so the
state line repeats it, and it puts policy into the state. What the state line
buys is that one line covers every action, including future ones, it's the only
form an engine can check since action specs are prose, and it gives the lookup
its shape (at most one flag).

I see three options. We can move promises like unique out of "state" into their
own section, stated as properties the actions keep and the engine checks (that's
where I lean). We could have the checker require every action that can create
or reopen an open flag to declare a refusal for the key. Or we could derive
invariants from formal action specs and prove them, which is the most
interesting one and the furthest away.


3. Exclusive and non-exclusive subsets

A classification means exactly one. When a member can be in several at once,
use plain subsets, and mix the two when part is exclusive:

  a set of Tickets with
    a Stage is Open, Resolved, or Closed    (exactly one)
  a set of Escalated Tickets with           (any combination of these)
    an escalatedBy User
  a set of Pinned Tickets

Two separate exclusive dimensions are two classifications on the same set (a
Stage and a Priority). A sentence like "an Upheld Ticket is Reviewed" says one
subset lies inside another. What sentences can't say is "these two never
overlap", and that is exactly what a classification is for. Commons' Flagging used
three plain subsets, so nothing in the spec stopped a flag from being Upheld
and Dismissed at once. That's why the proposal uses a classification there.

You also pointed out that "a Stage is Open, Upheld, or Dismissed" is broken
English when you read the block aloud. I'd change it to "a Stage that is Open,
Upheld, or Dismissed" ("a set of Flags with ... a Stage that is Open, Upheld, or
Dismissed"). It also works for "an optional Outcome that is Upheld or Dismissed".


4. How much SSF does, and where we might be overdoing it

Here is what the forum's 23 concepts actually use: value types everywhere,
unique keys 21 times, seq 13 times, classifications twice, named subsets twice,
one singleton, and 27 Rule lines (which are prose). Containment sentences,
fields on a set field, and stages inside stages are never used.

So I'd hold back on the three the forum never needed (containment sentences,
fields on a set field, nested stages): keep them in the notes, but out of SSF
until an app needs one. And the uniqueness question above is the same kind of
question: whether promises belong in the state at all.


5. The composition language: still declarative?

Partly, and on purpose. What a reaction responds to is declarative: "when"
names the action and "where" decides, looking at the state right after it,
whether and for which rows the reaction applies. Views (reads across concepts)
are declarative too. What a request or a reaction then does is a list of steps.

A reaction from the forum:

  reaction ReplyNotifiesWatchers
    when Conversing.reply(item, parent, at)
    where
      conversation = Conversing.getConversation(parent)
      replyAuthor = Posting.getPost(item).author
      parentItem = Conversing.getItem(parent)
      parentAuthor = Posting.getPost(parentItem).author
      each subscriber in Subscribing.getSubscribers(conversation)
      subscriber is not replyAuthor and subscriber is not parentAuthor
      isNotMentionedIn(user: subscriber, post: item)
    then Notifying.notify(recipient: subscriber, kind: "followed_reply",
                          subject: item, link: item, at)

and a request:

  request login(username, password) at "/auth/login"
    user = Authenticating.authenticate(username, password)
    (session, expiresAt) = Sessioning.start(user)
    answer (session, expiresAt, user)

The steps are not ordinary code: no mutable variables, no while, no recursion,
and every effect is a concept action. The build checks that every path ends in
an answer.

We gain a few things over the current language. A request reads top to bottom,
so "why was this refused?" is answered in one place; before, it was spread over
several syncs, and which error won depended on an implicit order. Each request
and the reactions it triggers are one transaction. The forum's compositions
went from 2,068 lines to 731.

More is checked at build time too: identity types between concepts, error
codes, missing answers, and every identity from the client that reaches a
concept without a membership test (listed for review). The build still writes
out the whole graph, like generated.md did: Forum.flow lists what every request
and reaction calls, in order, what each can write, and which errors each can
answer.

What we lose is that you can't attach behavior to the inside of a request by
writing another sync that matches its events. Cross-cutting behavior has to go
through reactions on concept actions, and the visible gap is app-wide rules like
"every read needs a signed-in user": today each request checks it. We also lose
the triggers no app used (before an action, on a refusal, after a flow settles),
though they can come back if someone has a case.

If keeping "everything is syncs" matters, we could treat the step syntax as
shorthand and have the build also write out the equivalent when/where/then
syncs, the way generated.md did.


6. Engine semantics

A request runs as one flow: its steps, the actions they call, and every
reaction those actions trigger, depth first. The flow is one transaction.

It ends one of four ways. It can answer. It can be refused (a check or an
action says no), in which case everything rolls back and the client gets the
code. It can end with "commit error Code", where the writes so far are kept and
the client gets the code with "committed": true. Or it can fault (a bug or a
broken promise), so everything rolls back and the client gets an internal
error with a trace id. A reaction can handle a refusal of its own call; that
call is rolled back to just before it.

"after" reactions run after the commit, each in its own flow, at most once. A
failed one is recorded with its trace and never retried.

As for what's stored, state lives in memory. Every committed flow appends its
change set (the rows it changed) to a journal on disk, and a snapshot is taken
every 64 MB of log or once a day. We record changes, not the requests, so
replaying needs no app code and a bug fix can't rewrite history. On startup the
engine loads the newest snapshot, replays the journal, and checks every
promise.

An answer is released only after every write it could have seen is on disk, so
a crash loses only writes nobody was told about. One disk sync covers a batch of
writes.

One writer runs flows that write, and requests that only read run in parallel.
A request the build marks read-only can't write; it wouldn't compile.


Open questions

- Where should promises like uniqueness live: in the state, in their own
  section, or derived from the actions?
- "a Stage that is ..." or something else?
- Should app-wide rules (sign-in) be written once for the app?
- Do we want the generated when/where/then syncs, to keep the old reading?

The code and notes are on the rust-engine branch. The attachment has the full
Authenticating example (spec, generated interface, implementation), Flagging,
and the reaction and request above.

-Barish
