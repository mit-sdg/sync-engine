# Task: transport step 3, the generated `client.ts`

Plan: `notes/engine/07-http-transport.md` ("The TypeScript client"; read it
all). Builds on step 1 (each registry entry's input and answer `Shape`,
error codes) and step 2 (`transport-http` and its `Contract`).

## What to build

1. **`transport-http` writes `client.ts`** from an app's registry and its
   `Contract`: one self-contained TypeScript file with no imports and no npm
   dependencies.
   - For each request: its input type (cookie-bound inputs removed), its
     answer type (issued cookie fields removed), and its error codes as a
     string union (with `InternalError`); requests named by their address.
   - Types: a branded string per identity kind (from the origin names;
     a field accepting several kinds is a union), a branded `Millis` for
     times, classification values as string unions, rows as object types in
     field order, lists and sets as arrays, an omitted key as `field?: T`
     and `null` as `T | null`, kept apart.
   - A fetch client of about 100 lines: `call(address, input)` returning a
     discriminated result (`{ ok: true, value }` or `{ ok: false, error,
     committed?, trace? }`), plus one typed method per request; the base URL
     and `credentials` configurable; `Content-Type: application/json`; no
     retries; a network failure is its own result, not an exception.
   - Deterministic output (registry order); readable, formatted TypeScript.
2. **The forum's `client.ts` as a tracked snapshot** (`UPDATE_EXPECTED=1`
   refreshes it), and the Blog app's.

## Tests

- **`tsc --strict --noEmit`** (with `exactOptionalPropertyTypes`) over the
  generated file and a small usage file with `@ts-expect-error` cases: a
  wrong identity kind, an undeclared error code, a cookie-bound input passed
  by hand, a missing required input, `null` where only absence is allowed.
  Node 24 and Bun are installed on the development VM
  (`~/.local/node-v24.19.0/bin`); use the TypeScript compiler without adding
  it to the repository (for example `bunx tsc` or a pinned `npx`), and make
  the test fail loudly, not skip, when it cannot run.
- **The generated client against a live server:** start the Blog app with
  `transport-http` on `127.0.0.1:0` and run a short script (Bun) that logs
  in, calls a few requests, and checks an error code and a committed error.

## Rules and done means

Follow `AGENTS.md`. No new Rust dependencies. Don't commit or edit
`notes/`. Workspace tests, clippy with `-D warnings`, `fmt --check`, docs.

## Report back

A generated request's types and the client's `call` in full, line counts,
judgment calls.
