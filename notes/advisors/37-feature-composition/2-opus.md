# Round 37: Opus 5.5

**My verdict:** (a′), with one change, plus a dependency rule split into two kinds of feature.

- **The change to (a′):** extras' batch reads take **identities**, not page parameters, so the same read serves every list. The client makes two round trips per page view: the base list, then one batch of all the installed extras on one snapshot.
- **The dependency rule:** "extras point to the base" holds for features that **annotate** (tags, reactions, bookmarks, unread). It fails for features that **filter or gate** (audiences, groups, roster, trash, locks). Those belong in a shared base with a trivial default, not as extras.

## 1. Which option, and what it costs

**Plain (a) pays per request, and the requests come in two waves.**

- Each extra's read needs the base's item ids, so the client fetches the base first, then the extras. That is two network round trips whichever variant is used.
- With five extras, a page view becomes six HTTP requests. Each pays the parsing in hyper, routing, the JSON decode of 20 ids and the encode of the answer; the session line; a read lock and the release check. My guess is 0.15 to 0.3 ms per request. The lookups themselves don't add cost: they move out of today's 3.6 ms feed.
- **CPU:** roughly +0.75 to 1.5 ms per page view, or +20 to 40%.
- **At 1 client:** about 3.6 ms plus one network round trip plus about 0.5 ms. The extras run in parallel, though HTTP/1.1 browsers cap at six connections.
- **At 100 clients on one core:** if feed views dominate, page views per second drop by roughly that CPU ratio, and p99 grows with the queue.
- **Where it really hurts:** the second round trip on real networks (20 to 100 ms on mobile), not the server's CPU. Plain (a) also reads each extra on a different snapshot.

**(a′) fixes the cost that grows with the number of extras:** one HTTP request, one session cookie, one read job, one snapshot. Extra CPU over today: about one request's overhead (+5 to 10%). The second round trip remains.

**Why not avoid the second round trip?** Two ways, both rejected:

- **Extras keyed by page parameters** (`tagsForLatest(limit, after)`): one round trip on one snapshot, but every extra then needs a read for every list. That is the per-combination growth the lead designer excluded.
- **References inside a batch** (fill this entry's input from that entry's answer): a small query language in the transport. Don't build it unless measurement shows the second round trip matters for a real client. A frontend can render the base fields first and fill in the extras.

**What to measure on the forum:** make Tags, Unread and Locking separate reads keyed by ids, then compare (1) today's combined feed; (2) the base feed alone; (3) the base plus *k* separate requests; (4) the base plus one batch. At 1 and 100 clients, on one core, report server CPU per page view, page views per second, p50 and p99 page-view latency including the client's wait between the two waves (with 0, 20 and 80 ms RTT injected in the client harness), and how often an extra answers for an id the base no longer has.

## 2. The batch call (minimal)

- **The call:** `POST /api/batch` with `[{"address": "/tags/for-items", "input": {…}}, …]`. At most 16 entries, under the existing body limit.
- **What may be batched:** only requests the HTTP contract serves, and only those the build proves can't write. A write, an unknown address, or too many entries refuses the **whole** batch with `BadInput` before anything runs.
- **How it runs:** every entry is its own read flow with its own session line; all entries run on **one read snapshot** (one acquisition of the read lock, inside one parallel-read job); one watermark, the snapshot's sequence, governs the release of the whole answer.
- **How answers come back:** HTTP 200 with an array in the same order. Each element is exactly the single-request envelope (answer, `error`, or `fault` with its trace id). One entry's error doesn't affect the others.
- **Sessions and cookies:** cookie-bound inputs are bound for each entry as for a single request. If any entry answers `Unauthorized`, the cookie-clearing rule applies once.
- **Request keys:** none, since reads ignore them. **Logs:** one line per entry, plus one for the batch.
- **The client:** `client.batch({ tags: c => c.tags.forItems({ items }), unread: c => c.unread.forItems({ items }) })` returns a typed object of results, each the same discriminated union a single call returns.

## 3. Does the dependency rule hold?

**Annotating extras: yes.** An extra reacts to base events in its own file; the base never names it. An extra that reads two bases has one file per pair (`tags/forum.composition`, `tags/course.composition`).

**Gates need a reaction that fails.** Locking must refuse a reply to a locked thread: `when Posting.reply … where Locking.isLocked(conversation)` followed by `fail Locked` lets the extra veto a base action without the base naming it (to be confirmed in the language). The base request's error codes then depend on which features are installed, which is fine because the flow tree and `client.ts` are generated per app.

**Filters do not fit as extras.** Who may see a thread (audiences, groups, roster) and whether an item is intact (trash, moderation) decide *which rows the base list returns*, so it must happen on the server inside the base read. Make visibility a base concept, `Audiencing`, whose default is "everyone", shared by the forum and the course parts; groups and roster *write into* it through reactions and are never read by the base. Trash hides items through a base action (Conversing hiding a node) rather than the base reading Trashing.

**Counts that depend on extras:** the base counts only base state. If trash should lower `replyCount`, trash must change base state, not be read. A count that depends only on an extra ("reactions: 12") is that extra's own read.

**The inbox fed by several families:** keep Notifying as a base concept that extras write into through reactions, storing a rendered summary or a link at creation so the inbox needs no reads from each family.

## 4. Help from the checker and the `.app` file, without more syntax

- **A feature is a directory** (`forum/`, `tags/`, `unread/`) holding its compositions plus an app fragment declaring its instances; the app is the set of directories present. Removing a feature means deleting its directory: a convention for which files the app reads, no new syntax.
- **The checker derives the feature graph** from the names each file uses. It refuses base-to-extra references (`forum/feed.composition:11 names Tagging, owned by feature tags; the base must not name its extras`) and reports missing dependencies by feature (`tags/forum.composition needs feature forum (Posting): add it, or remove this file`).
- **Generated manifest:** a `features` constant in `client.ts`, so a frontend can render conditionally.
- **A test for each supported subset:** build the minimal forum, the course part only, and everything, and run each one's tests.
