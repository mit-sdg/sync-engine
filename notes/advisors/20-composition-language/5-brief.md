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

**Send back:** anything that must change (with a snippet), should-change
items, your view on the open point, and **Verdict: HAPPY** or **NOT HAPPY**.
Under about 700 words.
