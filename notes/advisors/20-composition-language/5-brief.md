# Advisor round 20, round 5: the composition language, v10

You were all HAPPY with v9. Since then the lead designer made syntax
decisions, the board chose views written in code (round 21), the 32 examples
were redone, and two agents swept all of commons against v9 (371
compositions: none blocked; the only systematic difference is that flows are
transactions, which the lead designer confirmed: commons' partial writes after
a failure are dropped on purpose). v10 folds all of it in.

**Read:** `notes/compositions/drafts/language-v10.md` (section 12 lists every
change from v9) and `notes/compositions/drafts/language-v10-examples.md`
(the 32 examples in v10, with a closing section on gaps and on where v10
reads worse than v9). Paths are under
`/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/`.

**The main changes to judge:**

1. **Syntax, from the lead designer** (students found the head confusing: why
   both `name = …` and `where`, and where does a `for each` line's scope
   end?): a reaction has `when` / `where` / `then` sections; everything that
   decides whether and for which cases it applies is in `where` (names that
   must exist, `each`, conditions); a view's body is a `where` section without
   the keyword; `each` describes cases, `for each` is a loop in steps and
   always opens a block; `=` only names; `is` / `is not` compare; `is a` /
   `is an` checks a kind; `if post = …` replaces `if let`; a name and its
   parentheses are written together (`Posting.post(post).author`), keywords
   keep their space.
2. **Views written in code:** `reads Concept, …` in place of the body
   (section 7).
3. **From the examples and the sweep:** generated not-found codes named after
   the part; contextual keywords; a call with a missing argument finds nothing
   in declarative sections; nested one-row fields; `include` never drops a
   case; startup configuration for computations; and the rest of section 12.

One open point from the examples: in a view body, a bare condition line such
as `intact(c.item)` stands among naming lines without a `where` in front, and
can look like a call made for its effect until a reader learns that views
never act. Keep it bare, or mark conditions in view bodies?

**A second open point, asked by the lead designer: `each` and `for each`.**
v10 has two spellings of "one per row": `each x in <list>` in a `where`
section or a view body (a fact that describes cases, no block; 12 of the 13
per-row uses in the examples), and `for each x in <list>` in steps (a loop
that opens a block; requests need it, for example a bulk import) and in
inline lists (`count(for each p in posts where … select …)`). Options:

- (a) keep both, as in v10;
- (b) one word, `each`, everywhere: in `where` and views it describes cases;
  in steps it opens a block; in an expression it builds a list
  (`count(each p in posts where …)`);
- (c) one word, `for each`, everywhere (a `for each` line in `where` with no
  block, as in v9, which the lead designer found confusing);
- (d) something else.

Which reads most clearly to a student, and why?

**Send back:** anything that must change (with a snippet), should-change
items, your view on both open points, and **Verdict: HAPPY** or **NOT
HAPPY**. Under about 800 words.
