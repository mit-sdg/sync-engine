# Cold read of the `concept` crate docs

These findings follow reading order. Paths are relative to `crates/concept/`.
I read the writing guide after the first pass. Findings that break the guide are marked **[guide]**.

## README.md

1. **README.md:4**: "With a readable header, you get two views of the file."
   - Why it lost me: I haven't seen a `.concept` file yet, so I don't know what a header is or what makes it readable.
   - What I needed: one sentence, or a short example, showing that the header is the `concept Name [Params]` line.

2. **README.md:6–9 (table)**: there's no sentence before the table that says what it compares. In the Editor row, "The name starts at line 13, column 29" doesn't say which name. The example it uses is the code block at line 38, which comes 30 lines later. The Code generator row also defines *stage* inside a table cell.
   - Why it lost me: I couldn't check "line 13, column 29" against anything. Only reference.md:40 told me it's `Published`. "View" and "Caller" also read like two names for the same split.
   - What I needed: the example file before the table, or the table pointing to it, and the name of the identifier.

3. **README.md:11**: "uses repairs to keep checking".
   - Why it lost me: this is the first use of *repair*, and nothing defines it here.
   - What I needed: a few words on what a repair is, for example a one-line edit the reader assumes.

4. **README.md:14 (two-views.svg)**:
   - The diagram is placed before its source code. Lines 10–13 make sense only after you see the misindented `a Status` in the code block below it.
   - The orange `→` on line 13 isn't explained. I worked out that it's the indentation fix only by matching it with `13:1 IndentedTooLittle`.
   - `Draft Notes` and `Published Notes` have no kind label, while the other boxes say "set" and "parameter set". That would have been a good place to show the word *stage*.
   - `author` has no type, while `title` and `status` do. Only the arrow on the right edge implies that its type is Authors.
   - The arrow from `Notes` in the source goes to the "Notes" row, but the labels don't say that this row is a set with fields.
   - **[guide]** The guide lists arrows (`→`) as a formatting tell.

5. **README.md:16–17**: "If two repairs of the same kind give a line different meanings, the reader reports it as unreadable."
   - Why it lost me: I had to read it twice. Repairs have "kinds" now, and a repair can "give meanings". The README hasn't shown either idea. It's a detail of how the reader works, placed in the overview.
   - What I needed: this detail left to how-it-reads.md, or an example.

6. **README.md:18**: "An editor can still use the partial schema."
   - Why it lost me: *partial schema* isn't defined. I couldn't tell whether "partial" means after an unreadable line or always when there are errors.
   - What I needed: what is missing from a partial schema. reference.md:25 answers this much later.

7. **README.md:16–19**: the paragraph jumps from ambiguous repairs, to editors, to "without a readable header", with no links between the ideas.

8. **README.md:23–24**: "For code generation, require a schema and no errors. In a sibling binary crate…"
   - Why it lost me: the first sentence states a rule for using the result, and the second starts the setup steps. I didn't know yet that the program below is the thing that applies the rule.

9. **README.md:31–32**: "Use `cargo run` to see the two diagnostics above."
   - Why it lost me: "above" points to the picture, which is far above the code block. The program's output isn't shown, so I can't compare.
   - What I needed: the expected stderr output. how-it-reads.md:208 shows it only for a variant.

10. **README.md:72**: "Align `a Status` with `a Title`."
    - Why it lost me: nothing tells me that `a Status` is misindented except the `→` in the picture. In the Rust string it's easy to miss.
    - What I needed: a sentence that names the two mistakes in the sample, the typo and the indentation.

11. **README.md:79–84**: "For example, the checker validates the refusal code `NotADraft`…"
    - Why it lost me: *checker* and *refusal code* are new terms, and the example is detached from the link sentence before it.

12. **README.md:86–87**: "The API reference shows what survives an error."
    - Why it lost me: that's an odd one-line description of a whole reference page.

13. **README.md:91–92**: "Rust 1.100" and "The parser's stack guard needs a C compiler."
    - Why it lost me: there's no context for what the stack guard is. That's fine for a dev note, but it's a small bump.

## docs/how-it-reads.md

14. **how-it-reads.md:1–5**: there's no opening sentence on what the page covers or what order it follows. The first paragraph uses *with*, *signature*, *level*, and "syntax line" before the example file at line 17.
    - What I needed: the file first, then the rules that point into it.

15. **how-it-reads.md:7–8**: "The first indented syntax line normally sets it."
    - Why it lost me: "normally" hides an exception that's never given. *Syntax line* is never defined. I guessed it means a line that isn't prose or a comment.

16. **how-it-reads.md:10–12**: "Follow the section order below. Any section can be empty. Only `queries` can be absent."
    - Why it lost me: this conflicts with reference.md:56 ("A missing section and an empty section both give an empty vector" for actions) and with how-it-reads.md:223 (`MissingSection`). I couldn't tell whether "can be absent" means "absent without an error".
    - What I needed: "absent sections other than `queries` are errors".

17. **how-it-reads.md:14–15, 24**: the rule that `--` stays part of prose is shown at line 24, but no sentence points it out. I first read line 24 as a comment.

18. **how-it-reads.md:30–33**: the example uses *classification*, *key*, and *stage* as labels without explaining them. *Stage* was defined only in a README table cell. Line 33 also puts a left-margin comment inside `state` before an indented line, which looks like the margin rule from line 10 in action, but nothing says so.

19. **how-it-reads.md:17–45 vs README**: this is a second Publishing file. It's different from the README one, with `unique`, `Published Notes`, `queries`, and correct spelling. Later text says "line 10 of Publishing", "line 12", and "README example", and I had to keep track of which file each line number refers to.
    - What I needed: a sentence saying how the "complete Publishing file" differs from the README sample.

20. **how-it-reads.md:58**: "separate declarations"
    - Why it lost me: *declaration* is used as a term but never defined. Is it a top-level state line?

21. **how-it-reads.md:66–77**: "all three slips give the same error" comes before the table that lists the slips. The table column "Edit (in order)" is unclear. Is it the order the reader tries, or the order of steps? The table has no sentence saying that each row is a separate variant of line 10.

22. **how-it-reads.md:79–81**: "The reader stops at the first kind of edit that works."
    - Why it lost me: the order of edit kinds (spelling/case, then insert, then remove) only becomes clear in the picture at line 99, after the next example. I had to read the paragraph twice.

23. **how-it-reads.md:83–92**: "Insert `a unique optional Title` before `a Title` on line 12. Now the two removals disagree."
    - Why it lost me: I wasn't told why this line is wrong in the first place, namely that modifier order is `optional unique`. I only found out from the error message three lines later. Also, "before `a Title` on line 12" means the new line *becomes* line 12, which matches the `12:5` diagnostic, but that took a moment.
    - What I needed: the modifier order rule first.

24. **how-it-reads.md:99 (line-repair.svg)**:
    - The picture comes after both examples it explains, so it reads as a recap.
    - The dots aren't explained. Is each one a candidate edit? Why are there 17 insertions in the first column and 27 in the second?
    - The row label "spelling or case" doesn't match the table, which says "Fix the spelling".
    - The `=` and `≠` symbols sit between columns, so `≠` looks like it compares column 2 with column 3.

25. **how-it-reads.md:101–126 ("When does a line need an edit?")**: the section mixes four topics: continuation lines, which edit targets apply at which depth, the definition of a spelling fix, a table of "other edits", and signatures/refusals.
    - Why it lost me: the heading's question isn't answered directly. "Other edits" means other than spelling, but the spelling definition is two sentences earlier, inside a paragraph about depth. *Wrapped classification* and "dropping the group" (*group* is undefined) appear without context.

26. **how-it-reads.md:130–134 (indentation section and picture)**:
    - The source for this example is never written in the text. Only the picture shows it (`a Title` and `unique` under `state`).
    - The diagnostic is `12:1`, while README has `13:1` for a different misindentation. Both are called the Publishing example.
    - In the "as written" tree, line 11 `an Author` sits under Notes while 12 and 13 don't, so I had to infer the source indentation from the tree.

27. **how-it-reads.md:136–137**: "The key needs a collection. Only `Notes` can hold it, and both fields must be in scope."
    - Why it lost me: I had to read it twice. *Collection* and *in scope* are new, and the sentence is the cost argument stated before the cost section.

28. **how-it-reads.md:139–140**: "For consecutive lines that move the same distance…"
    - Why it lost me: this is the definition of a *run*, given here without the name. The name appears only at line 259.

29. **how-it-reads.md:148–154**: the code block has no sentence saying what it shows: a key placed before its fields, and no error.

30. **how-it-reads.md:167–174**: "A field can restrict a reference to a subset."
    - Why it lost me: *reference* and *subset* haven't been introduced. The table header says "What it can refer to", but the table's third row gives an error kind instead of an answer.

31. **how-it-reads.md:187–198**: "Each input or output takes one type word."
    - Why it lost me: *type word* is undefined. `SubsetPartType` appears as a comment with no hint that it's a diagnostic `Kind`, and the first two sections didn't use that convention.

32. **how-it-reads.md:202–205**: "The reader finds indentation errors before the checker resolves names. It sorts diagnostics…"
    - Why it lost me: I couldn't tell why finding order matters if the output is sorted anyway. The instruction to replace `a Title` follows without a transition.

33. **how-it-reads.md:216–223**: "The reader keeps the first ordinary error per physical line."
    - Why it lost me: *ordinary* and *physical line* are undefined. "Missing sections count separately" is clear only after the table. The first table row (a tab in indentation gives `TabInIndentation`) seems to contradict line 6 ("one tab" per level is allowed). Presumably it means mixing tabs into a space-indented file, but the page doesn't say so.

34. **how-it-reads.md:228**: "Changing the reader". The audience switches from users to contributors with no transition sentence.

35. **how-it-reads.md:249–257**: the placement cost table comes before the cost rules table, so the costs 2, 4, and 1 can't be checked when you first read them.
    - "Leave both directly under `state` | 2 | `unique` needs a collection." I couldn't see why leaving `a Title` as a singleton is free.
    - "give the singleton children without `with`" was hard to parse.

36. **how-it-reads.md:260–261**: "A child supports its opener's placement, so moving an intact block costs more."
    - Why it lost me: I read it twice. The reason (the cost-2 row in the next table) isn't linked to this sentence.

37. **how-it-reads.md:278–281**: *Seq field* and `SeqFieldBlock` are used here for the first time. "checks the block locally" isn't explained.

38. **how-it-reads.md:285–288**: the paragraph on the stack of enclosing blocks is dense. This is the reader's algorithm (dynamic programming over stacks), but it isn't named and has no picture.

## docs/reference.md

39. **reference.md:12–20**: the table's second row says `conceptt` is "repair with an error" and returns `Some`. how-it-reads.md:223 lists `conceptt` under `MalformedHeader`, and README.md:19 says that without a readable header you get only diagnostics. I couldn't tell whether "readable" includes "repairable".

40. **reference.md:25–27**: "Without an `Archived Notes` subset, the checker drops `archivedNote` from the fields and keeps it in the unique key."
    - Why it lost me: I read it twice. It's a striking claim (the key names a field that doesn't exist) with no reason, and the only evidence is a link to a test file.

41. **reference.md:40**: "even after the reader moves the line."
    - Why it lost me: this finally names `Published` at 13:29 (see finding 2), but "moves" means the indentation fix, and nothing links the two.

42. **reference.md:46–49**: there's no transition into the `Name`/`Text` details. "`purpose` and `principle` point to their headings" makes me guess what "point to" means (their `Text` position?).

43. **reference.md:51–57**: the table has no sentence explaining its rows. "at either level" means top level and member level, which I had to infer.

44. **reference.md:59–66**: "Check `Declaration.members` even when `with` is `false`. Only an explicit member type sets `singular`."
    - Why it lost me: these are instructions about fields I haven't seen yet. `a set of People (Person)` is a new non-Publishing example with no explanation of the parenthesis syntax. how-it-reads.md:122 shows it only as a repair.

45. **reference.md:85–92**: the text says `Set.owner`/`Set.declared`, but the columns say `Owner`/`Declared` (type names) and `Set.member`. The naming is mixed, and the variants `Concept`, `Parameter`, `Written`, and `Implicit` aren't explained in prose.

46. **reference.md:97–104**: the table has no sentence before it.
    - `singletons`: "One-word singleton declarations" is unclear. `Profile` is a new example.
    - `subsets`: "singleton slot" is undefined.
    - `value_types`: I read it twice. The visit order "set and seq blocks, singletons and subsets in that order" is hard to apply.

47. **reference.md:108–116 (state-as-sets.svg)**:
    - The picture sits between the sentence about `SubsetKind::Stage` and the code block that sentence introduces, which breaks the thread.
    - The picture introduces `Disclosed Notes` and `Pinned Note`, which appear in no example file. The page never declares them, so I couldn't tie them to syntax.
    - `title  Title` shows a type in grey but `status  Published` shows a value, which mixes types and values in one box.

48. **reference.md:126–128**: "Its keys can also name fields on the base set." "Its" could mean the subset's or `Subset.fields`'s.

49. **reference.md:142–153**: "keys from field modifiers": *field modifiers* (`a unique Slug`) haven't been introduced as a way to declare a key.

50. **reference.md:159**: "owner–element pair" was hard to picture.
    - **[guide]** It uses an em dash (en dash) as a connector.

51. **reference.md:189–191**: "omits queries with no usable outputs". *Usable* is undefined.

52. **reference.md:217–220**: "Write `an optional Title` on line 12 (warning on the key at line 14)."
    - Why it lost me: the README file has no key, and in the complete file line 12 is `a Title` and line 14 is `unique`, which is correct. But the table says "Publishing" without naming which file.

53. **reference.md:236–238**: "errors that suppress warnings and the `Kind::MissingSection` exception"
    - Why it lost me: this describes how-it-reads.md:216–223 differently. There, errors suppress warnings *on the same physical line* only.

## Writing-guide checks (other)

- The guide's main concern is one name per thing. The docs mix *reader*, *checker*, and *layout*. They mix *repair*, *edit*, *fix*, and *correction* (how-it-reads.md:62, 79, 115, 128, 263). They also mix *view* with *written concept* and *reading.concept*. I couldn't tell whether *correction* (indentation) and *repair* (line) are different mechanisms.
- Actor before action: mostly kept. Some "can" sentences have vague subjects, for example how-it-reads.md:5 "Indentation groups…".
- I saw no staged openers, no bold-label lists, and no recap closers.

## The five that matter most

1. **The examples come after the text that uses them, and there are two Publishing files** (findings 2, 4, 19, 26, 52). Line numbers and "the name" point at files the reader hasn't seen yet or can't tell apart. Show each file before you refer to it, and say which one each line number means.
2. **Terms are used before they're defined**: repair, stage, declaration, classification, key, type word, seq, singleton slot, partial schema, ordinary error (findings 3, 6, 18, 20, 30, 31, 33, 37, 46). The page never introduces the basic SSF vocabulary.
3. **The repair-ordering explanation is out of order** (findings 5, 21, 22, 24). The order of edit kinds, which the whole section depends on, appears only in a picture after the examples, and the picture's dots aren't explained.
4. **Statements seem to contradict each other**: absent and empty sections (16), tab indentation allowed versus `TabInIndentation` (33), the `conceptt` header "readable" or not (39), and error suppression scope (53).
5. **Tables and pictures have no lead-in sentence** (findings 2, 21, 35, 43, 46, 47). Many tables give the reader nothing to read them by. The indentation cost table also comes before the rules that produce its numbers.
