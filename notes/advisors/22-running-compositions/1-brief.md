# Advisor round 22: how compositions run (generated Rust and the engine)

The composition language is decided (`notes/compositions/02-language.md`,
which you reviewed until happy). Now the implementation: how a checked app and
its compositions become Rust and run on the engine. My proposal is in
`notes/engine/06-running-compositions.md`; the engine and codegen as they are
today are in `crates/engine/` and `crates/codegen/` (READMEs first), and the
store decisions in `notes/engine/05-store.md`. Paths under
`/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/`.

Priorities: buildability (hard requirement), then performance, then minimal,
clean, readable code. The first goal is commons' forum running correctly,
checked against commons' golden wire fixtures.

Answer the five questions at the end of the note, and add anything that is
wrong or missing (concrete, with a snippet where it helps). End with
**Verdict: HAPPY** or **NOT HAPPY**. Under about 800 words. Read only; edit
nothing.
