# Round 37: an app made of features you pick, and answers that combine them

Answer only, no edits. You may read the repository at
/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon (branch rust-engine): the composition language
(`notes/compositions/02-language.md`), the forum app (`example-apps/forum`: `app/Forum.app`,
`app/compositions/`, `app/concepts/`), its benchmark results (`example-apps/forum/bench/results.md`),
and the HTTP transport (`notes/engine/07-http-transport.md`). An inventory of the Commons app that
this is about is at `/mnt/dev-temporary/sync-engine/scratch/commons-features/inventory.md`.

## The goal

Commons (55 concepts; course, forum, live-session, and task parts) should become a set of features
that whoever installs it picks: only a simple forum, or the course part without the forum, with
forum extras (tags, reactions, bookmarks, unread tracking, moderation, ...) each optional. Setting
one up should mean editing the `.app` file and removing composition files, with the checker naming
anything missing. Every concept will be redesigned before it's ported.

The rule we intend: dependencies point from extras to the base, never back. Each composition file
belongs to one feature; an extra reacts to its base's events in its own file (Tags removes a
deleted post's tags in its own `tags/forum.composition`); the base never names its extras. Commons
breaks this everywhere today: post deletion reaches into tags, bookmarks, pins, and locks, and the
feed reads tags, categories, locks, trash, groups, and roster.

## The question: answers that combine features

The forum's feed shows each thread with its tags, category, lock and resolution state, reply count,
participants, and unread state. If tags, unread tracking, and so on are optional features, how does
their data reach the client without the base naming them? The lead designer rules out a request per
combination of features and a language construct that lets a feature add fields to another
feature's answer: both add richness we don't want. That leaves:

- **(a) Each extra serves its own data.** The base feed answers base fields; each installed extra
  offers a batch read ("tags for these items"), and the client combines them. No language change.
  The worry is performance: a page view becomes one request per installed extra, each paying HTTP
  parsing, a session check, and a read transaction, and the reads see different snapshots.
- **(a′) The same, with a batch call in the transport.** The client sends several reads in one HTTP
  request; they run on one read snapshot and answer together. One round trip and one consistent
  snapshot; no language change, a small transport addition, and the generated client exposes it.
- **(d)** Anything better we haven't thought of that keeps features independent and the language
  as it is.

For scale: on one core, the forum serves about 400–500 mixed requests per second at 100 clients
(about 2 ms of server CPU per request); the first page of 20 threads of the latest feed takes 3.6 ms
p50 at one client, the inbox 1.4 ms.

## Please answer

1. Which of (a), (a′), (d), and why? Estimate the performance cost of (a) against today's single
   feed answer: per page view, server CPU, latency at 1 and 100 clients, and where it would hurt.
   What would you measure on the forum to settle it, concretely?
2. If (a′): what exactly is the batch call (which requests may be batched, how answers and errors
   come back, how it interacts with sessions, request keys, parallel reads, and the client)? Keep
   it minimal.
3. Does the dependency rule hold up? Where will it be hard: deletion and cleanup across features,
   access rules (who may see a thread depends on audiences, groups, roster), counts in the base
   that depend on extras, the inbox fed by several families?
4. Anything in the composition language or the `.app` file that would make removing a feature
   easier and safer without adding richness (for example, how the checker reports what's missing).
