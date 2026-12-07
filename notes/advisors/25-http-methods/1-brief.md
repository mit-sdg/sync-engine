# Advisory round 25: HTTP methods other than POST

You are one of three independent advisors on a Rust engine for concept design. Answer from
this brief alone; do not read files, run commands, or edit anything.

## Context

- The HTTP transport (round 24, approved) serves an app's **requests** (declared in
  `.composition` files, each with an address such as `at "/posts/get"`) as `POST` with a JSON
  body and a JSON answer. Requests are **transport-neutral** (decided): the language says nothing
  about HTTP; each transport decides how to carry a request. The transport works from a
  generated registry: for each request its name, address, error codes, its **input shape**
  and **answer shape** (typed: booleans, integers, text, milliseconds, identities such as
  `Posting.Posts~17`, classification values, lists, sets, rows; an absent key is distinct from
  `null`), and whether it **may write** (computed at build time: it may call an action, directly
  or through views, handlers, or the reactions it sets off, or record a deferred run). A request
  that cannot write only reads.
- Sessions are an `HttpOnly`, `SameSite=Strict` cookie bound to the `session` input; origin
  protection rejects a disallowed `Origin` header; every API answer has `Cache-Control: private,
  no-store`. A generated `client.ts` gives frontends typed calls.
- Commons' forum: 97 requests; many only read (get a post, list a thread, a profile, a feed).
- The lead designer asks: is there a reason to allow only `POST`, and would there be an elegant
  way to allow `GET` and the other methods?

## Options

- **A. POST only** (as approved). One body format for every input (nested rows, lists, absent
  versus `null`), no query-string encoding, nothing that can flip.
- **B. GET derived from the build.** Every request the build proves cannot write also answers
  `GET` at the same address, inputs in the query string, decoded by the registry's input
  shape; `POST` still works for every request. A request whose inputs do not fit a query string
  (rows, or an input whose `null` differs from absent) stays POST only. Nothing to declare. If
  a request starts writing, its `GET` disappears (the flow tree and the `client.ts` snapshot
  show the change in review).
- **C. GET by opt-in.** The app's API contract (a Rust builder, already holding the base path
  and the cookie binding) lists the requests served by `GET`; the build checks each cannot write
  and its inputs fit a query string.
- **D. A method in the language:** `request getPost(post) at GET "/posts/get"`.
- **E. Resource-style HTTP:** path templates (`at "/posts/{post}"`) and verbs (`DELETE` for a
  request named `deletePost`, `PUT`/`PATCH` for edits).

## Questions

1. Your pick, why, and the main risk.
2. If GET is allowed: how inputs are spelled in the query string (identities, integers,
   booleans, text, times, lists and sets, optional inputs; what to do with `null`), what the
   generated client does (does it call GET for read-only requests?), and caching (a read-only
   request with no session: anything beyond `no-store`, such as `ETag`, now or later?).
3. Anything about `HEAD`, `OPTIONS`, `PUT`, `PATCH`, `DELETE`, or path parameters worth doing
   now; and how to keep the language transport-neutral.
4. One line: anything you would decide differently from every option given.

Priorities: it must build and be correct; then performance; then minimal, clean, readable code;
a language as small as possible.
