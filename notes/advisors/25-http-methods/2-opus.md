# Advisor answer, round 25: HTTP methods other than POST

## 1. Pick: A (POST only) for now

If a real need for GET appears, add it with C (opt-in in the API contract), carrying the input as one JSON parameter (see question 2).

**Yes, there are good reasons to allow only POST:**

- **One codec.** Every input shape, including rows, lists, and absent versus `null`, goes through a single decoder that is already tested by the 411 fixture steps over HTTP. A query-string codec would be a second decoder for the same inputs, with its own edge cases: an empty list versus an absent key, `null`, repeated keys, URL length limits.
- **GET gains almost nothing today.**
  - Every answer is `no-store`, so HTTP caching is off.
  - Frontends call through the typed `client.ts`, so URL shape is invisible to them.
  - The links users share point to frontend pages, not API addresses.
- **Nothing can flip.** A client's contract doesn't depend on a build-time analysis.

**Why not the others:**

- **B** is clever, but the public API would change as a side effect. Adding a write path deep inside a handler would silently remove a GET that an external tool or bookmark relies on. A snapshot diff shows the change, but it doesn't stop it.
- **D** puts HTTP into the language, which breaks the transport-neutral decision.
- **E** needs naming magic (`delete…` means `DELETE`) or per-request path templates. That is a lot of design for no gain for a typed client.

**Main risk of A:** people using `curl`, outside integrators, and browser devtools find POST-for-reads unidiomatic, and reads can't be cached by a CDN. Both are cheap to fix later with C, without touching the language.

**The real payoff of "may write" is elsewhere.** It is performance, not HTTP verbs. Later, read-only requests could bypass the writer queue and run concurrently on a read snapshot. Keep the analysis for that.

## 2. If GET is allowed

**Spelling:** `GET /api/posts/get?input=<percent-encoded JSON>`. That is the exact same JSON the POST body would carry, through the same decoder. This is how tRPC handles its queries.

- Every input shape fits, including rows and absent versus `null`, so the "does it fit a query string" check goes away.
- There is no second codec.
- Extra rules:
  - an omitted `input` means `{}`;
  - any other query key is `BadInput`;
  - a URL over the limit (about 8 KB) answers 414.

**Field-by-field spelling, if readable URLs become a must:**

| Input | Spelling |
|---|---|
| Identities | `Posting.Posts~17` as is |
| Integers and times | decimal milliseconds |
| Booleans | `true` / `false` only |
| Text | UTF-8, percent-encoded |
| Lists and sets | repeated keys |
| Optional inputs | key omitted |

  - Requests with any of the following stay POST only:
    - a list that may be empty (empty is indistinguishable from absent);
    - an input whose `null` differs from absent;
    - a row.
  - A repeated scalar key is `BadInput`.

  I'd avoid this form: it is a second codec for cosmetic URLs.

**Generated client:** it calls GET for the opted-in requests. Otherwise the GET path has no real user and rots. Everything else stays POST.

**Caching:**

- Keep `no-store` for anything that reads the session.
- For a read-only request with no session, nothing now.
- Later, once persistence exists, use a weak `ETag` from the store's commit version plus a `304` checked before the flow runs. That saves both computing the answer and sending it, but only for public reads, and only if a CDN or browser cache is actually in the path.

## 3. Other methods and path parameters

- **`OPTIONS`:** already required for CORS preflight. A JSON POST triggers one, so it belongs to CORS, not to this question. Answer it only for configured origins.
- **`HEAD`:** not for the API. Optionally answer it on the health endpoints, since some load balancers use it.
- **Every other method:** answer `405` with an `Allow` header (`POST`, plus `GET` where opted in).
- **`PUT`, `PATCH`, `DELETE`, path parameters:** not now. Identities in a path segment already work with `~`. If this is ever wanted, it goes in the transport's API contract (a builder mapping from address to path template), never in a composition.

**Keeping the language transport-neutral:** compositions keep only the name and `at "address"`. Every HTTP decision (method, path template, caching) lives in the Rust API contract. That contract is checked against registry facts the build computes ("may write", input shape) and fails at startup or build time when a choice is invalid. Use the analysis as a check, never as a trigger.

## 4. One line

If GET is ever added, carry the input as a single JSON `input` query parameter through the existing decoder rather than spelling each field. None of the options does that, and it removes the second codec and the "does it fit a query string" rule entirely.
