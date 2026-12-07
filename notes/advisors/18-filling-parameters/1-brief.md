# Advisor round: how an application fills a concept's parameters

Answer directly from this brief. Do not read other files, run commands, or
browse.

## Context

sync-engine builds applications out of **concepts**: small, independent
pieces of behavior, each with a state, actions, and queries, written in a
`.concept` specification. Concepts never refer to each other. When a concept
needs something from outside, it takes it as a **parameter**:

```text
concept Flagging [Reporter, Target]

state
  a set of Flags with
    a Reporter
    a Target
    a Reason
    a Stage is Open, Upheld, or Dismissed

actions
  flag (Reporter, Target, Reason) : (Flag)
    refuses AlreadyOpen when the reporter already has an open flag for the target
  uphold (Flag)
    refuses NotOpen when the flag is not open

queries
  flagDetails (Flag) : optional (Target, Stage)
```

Decided so far:

- **Identities.** Only a concept's own top-level sets create identities
  (Flagging creates `Flag`s; Posting would create `Post`s). An identity is
  opaque, never reused, never chosen by a caller, and **distinct across sets
  and concept instances**: it records which concept instance and which set
  created it (16 bytes: origin and number), so "post 5" and "comment 5"
  never collide. A parameter's members (`Target`) are identities that come
  from outside the concept. Outside identifiers (an email address, the ID an
  outside sign-in service gives) are **values**, not identities. Plain values
  (a title, a time) cross concepts by inference from compositions, with the
  build checking that their Rust representations match.
- **Generated Rust.** Each concept's Rust is generated from its
  specification. A parameter is a typed wrapper (`flagging::Target`) around
  an identity; an owned set's identity is `posting::PostId`. Concept code
  cannot mix them up.
- **Compositions** connect concepts (reactions: "when this action happens in
  one concept, call that action in another"; requests from clients; reads
  for clients). They are written in `.sync` files and **compiled** to Rust by
  the build, like concepts: no interpreter.
- **The application file** (decided): one file lists the concepts the app
  uses and fills their parameters, in the bracket form of the concept's own
  header. `as` uses a concept a second time, with its own state:

  ```text
  app Blog

  concepts
    Accounting
    Posting [Author = Accounting.User]
    Commenting [Author = Accounting.User, Target = Posting.Post]
    Publishing [Item = Posting.Post]
    Flagging [Reporter = Accounting.User, Target = Posting.Post]
    Sessioning [Subject = Accounting.User]
    Categorizing as Topics [Item = Posting.Post]
  ```

  Later pieces refer to concepts by these names (`Flagging.uphold`,
  `Topics.add`). A reaction looks roughly like this (syntax not designed
  yet):

  ```text
  when Flagging.uphold (flag)
  where Flagging.flagDetails (flag) : (target)
  then Publishing.archive (target)
  ```

## Evidence from a real application (counts, not a model to copy)

A large course-forum application has 33 concept instances of 31 concepts. Its
parameter bindings live in prose (`instantiate Notifying with Person is
Authenticating.User / Subject is Posting.Post / Link is Posting.Post`) and
are not enforced at run time. Two concepts are used twice under different
names (`Categorizing as TaskLists`). A few parameters take more than one kind
of thing: a lock applies to a post **or** a conversation; a role's context is
a conversation **or** the constant "forum".

## Question A: one parameter, several kinds of thing

An app wants people to flag both posts and comments. Options:

1. **Separate instances only.** `Flagging as PostFlags [Target =
   Posting.Post]` and `Flagging as CommentFlags [Target =
   Commenting.Comment]`. Each binding is exactly one type. But then there are
   two queues: what if the app needs **one common** flagging (one moderation
   queue, one rule "a reporter has one open flag per target", one query of
   open flags)?
2. **A list:** `Flagging [Target = Posting.Post or Commenting.Comment]`.
3. **Leave it open:** `Flagging [Reporter = Accounting.User, Target]` (see
   question B).
4. Something better, for example a shared concept that owns a common kind of
   thing that posts and comments both register with.

For each, consider: what the checker can catch (passing a user where a
target is expected); what a reaction does on the way back, when it gets a
`Target` from `flagDetails` and must archive a post or hide a comment (a
type test? how written?); the generated Rust (an enum? one wrapper with
conversions from several types?); and what clients see.

## Question B: a parameter left unbound

The lead designer suggests that a parameter may be left unbound,
`Sessioning [Subject]`, meaning "any identifier". Possible meanings:

1. **Any identity in the app:** any concept's identity can be passed (a
   user, a post), and nothing else.
2. **Any identifier, including outside ones:** also outside identifiers
   (values, such as an outside sign-in ID), so an app could start sessions
   for outside users without a concept that owns users.
3. An identity the app's Rust code supplies from outside (as tests do today
   with `Subject::bind(…)`), with no connection to other concepts.

Today's alternative is to require every parameter to be bound to a type a
concept in the app owns (an `Accounting` concept owns users and stores each
user's outside ID as a value).

For each, consider: what the checker and the build can still catch; how the
engine stores, compares, and indexes such a parameter (identities are 16
bytes today; outside identifiers are values of any representation); how it
crosses the wire to clients; and how it interacts with question A.

## What to send back

Your recommendation for A and B (they may share one answer), with the
application file and one reaction written out for the flagging example, the
generated Rust in a few lines, and the risks you see (later pieces:
reactions, requests, persistence, the wire protocol). Under about 700 words.
