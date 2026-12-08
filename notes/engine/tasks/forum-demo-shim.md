# Task: commons' frontend on the new forum, for a demo

The lead designer demos tomorrow afternoon. Goal: **commons' own Next.js
frontend, unchanged, running against the new forum**, through a temporary
shim that translates the few wire differences. This is demo tooling, not a
product: small, clearly marked temporary, and honest about what does not
work.

## What to build

1. **Run commons' frontend unchanged** from a copy (commons is read-only at
   `~/Dev/commons`; copy it to `/mnt/dev-temporary/sync-engine/scratch/demo/`,
   install with Bun; another worker is setting up a commons copy for a
   benchmark under `scratch/bench/` and may already have dependencies you
   can reuse by copying). Read how the frontend reaches its backend
   (`frontend/src/lib/api.ts`, `src/client.ts`, `BACKEND_ORIGIN`, the `/api`
   base path, the session cookie).
2. **A shim** (one small Bun script, `example-apps/forum/demo/shim.ts`)
   between the frontend and the forum server that translates only what
   differs, driven by the forum's generated route and shape information
   (`example-apps/forum/client.ts` has the routes and shapes) rather than
   guesses: error codes to commons' public categories and spelling (by the
   transport's status: 400 `INVALID_REQUEST`, 401 `UNAUTHORIZED`, 403
   `FORBIDDEN`, 404 `NOT_FOUND`, 409 `CONFLICT`, 500 `INTERNAL_ERROR`), times
   (milliseconds to what the frontend expects), classification spelling
   (`Upheld` and so on), the forum context sent as the text `"forum"` (to
   the forum's identity), a role by name, the session cookie's name if the
   frontend depends on it. Identities pass through (`Posting.Posts~17` is
   safe in page paths). Anything it cannot translate is listed.
3. **Demo data:** a seed (reuse the benchmark's seed tool if it exists in
   `example-apps/forum/bench/`, or a small one) with a few readable users
   (an admin, a few students with known passwords), threads with replies,
   reactions, a pinned thread, tags, notifications: enough for a lively
   forum page.
4. **One command** (`example-apps/forum/demo/run.sh`) that starts the forum
   server on a fresh data directory (`FORUM_CREATE_STORE=1`), seeds it,
   starts the shim and the frontend, and prints the URL and the logins.

## Check it

Drive the main forum paths in a browser-like way (Playwright through Bun or
Node if available, otherwise scripted HTTP through the frontend's server):
sign in, the thread list, open a thread, reply, react, bookmark, the
notifications inbox, a profile, moderation as admin (trash, lock, pin), sign
out. Report what works, with screenshots if a browser is available, and
every page or action that does not (LMS pages will not; say which).

## Rules

Don't change commons' sources, the forum's compositions, or the engine (the
shim adapts at the edge). Don't commit or edit `notes/`. Scratch, copies,
and data under `/mnt/dev-temporary/sync-engine/scratch/demo/`.
