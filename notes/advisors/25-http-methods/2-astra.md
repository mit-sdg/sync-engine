---

1. **Choose C. Keep POST for every request and opt individual requests into GET in the Rust HTTP contract.** A GET route is a public promise that following a link or prefetching it is safe. The build should reject the declaration if the request may write, including through a reaction or deferred run. That gives maintainers a build error if `getPost` later starts writing, while callers keep a stable method until the contract is deliberately changed. The main risk is treating read-only as sufficient for GET. Opt-in also lets the app author judge whether the inputs belong in a URL that may appear in browser history or access logs.

2. **Start with scalar query parameters.** For example, `GET /posts/get?post=Posting.Posts~17`. Validate GET eligibility against the public input shape after removing cookie-bound fields. Use the same scalar decoding and range checks as POST wherever their representations agree.

   | Input | Query spelling |
   |---|---|
   | Identity or classification | Use the canonical wire text, such as `Posting.Posts~17`, or the declared classification value. |
   | Integer or time | Use base-10 integer text. Times remain milliseconds. |
   | Boolean | Use `true` or `false`. |
   | Text | Use UTF-8 form-style query encoding. `q=` means empty text, and `%2B` means a literal plus sign. |
   | Optional scalar | Omit the key for absence. A present key carries its typed value. |
   | Explicit null, list, set, or row | Keep the request POST-only. This preserves distinctions such as an absent list versus an empty list without adding a second structured encoding. |

   Reject duplicate scalar keys, unknown keys, and attempts to supply a cookie-bound field in the URL as `BadInput`. The generated client should use GET for explicitly opted-in routes and POST for all others. Keep `Cache-Control: private, no-store` on every answer. Anonymous reads can still change over time, and an ETag adds little until there is a concrete revalidation use case.

3. **Keep method handling in the transport.** Support `OPTIONS` for configured CORS preflight and return `405` with an accurate `Allow` header for a known path called with an unsupported method. Defer `HEAD` until a caller needs it. Defer `PUT`, `PATCH`, `DELETE`, and path parameters as well. A request name and a may-write bit establish too little about resource identity, replacement, or idempotence to derive those methods correctly. Future explicit mappings can live in the same Rust builder without changing `.composition` syntax.

4. **Beyond the options:** Extend the GET eligibility check to the transport’s own effects. Reject routes configured to issue or clear a session cookie, including conditional clearing on an error, so a prefetched GET cannot change browser session state.
