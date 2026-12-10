# Task: session tokens stored only as hashes

Decided by the lead designer on 2026-12-10 (`notes/ssf/discussion.md`, item
2). The forum's Sessioning stores each session's token as plain text, so a
journal, snapshot, or backup holds live credentials.

## The design

- Sessioning's state holds `a unique TokenHash`, not the token. `Token` stays
  the credential type: `start` makes a fresh random token, stores its hash,
  and returns the token once; `end(Token)` and `getUser(Token)` hash the token
  they're given and look it up by `TokenHash`. The token is never stored or
  logged.
- The hash is SHA-256 (already in the dependency tree); tokens are random and
  long enough that a slow password hash isn't needed. Equality of
  `TokenHash` is byte equality.
- Existing stores migrate: a step turns each stored token into its hash (a
  pure function, so it may run twice).

## Done means

Follow `AGENTS.md` and `notes/engine/code-guidelines.md`. No new dependencies.
Don't commit, push, or edit `notes/`. No legacy code. Tests show: a journal
and a snapshot contain no token; signing in, using, and ending a session work
as before; an old store migrates and its sessions keep working with their old
tokens. Workspace tests, clippy with `-D warnings`, `fmt --check`, docs,
persistence and crash tests five runs in a row. If you benchmark, do it only
when nothing else heavy runs. Report what changed and the per-request cost of
hashing.
