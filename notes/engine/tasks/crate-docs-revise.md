# Task: revise one crate's docs after a cold read

A cold reader (a newcomer who read your crate's docs top to bottom without
the code) wrote findings: every place it got lost or slowed down. Fix them.

- **Address every finding,** or say in your report why one needs no change.
- **Keep everything `crate-docs.md` asks for:**
  - one example carried through;
  - introduce before use;
  - a sentence before every table and picture;
  - output shown;
  - one name per thing;
  - current state only.
- **Follow `notes/writing-guide.md`,** and run its two-pass checklist again.
- **Contradictions:** check each against the current code and make the text
  true. Report real code problems instead of papering over them.
- **Pictures:** don't edit them. List any picture changes the findings call
  for.
- **Where:** the same shared worktree, build directory, and scratch as before.
  Change only your crate's docs.
- **Git:** don't commit or push.
- **Checks:**
  - every relative link resolves;
  - `cargo test -p <crate>` passes;
  - `cargo doc -p <crate> --no-deps` builds.
- **Report:** the findings fixed, the ones not fixed and why, the picture
  changes needed, and any code problems.
