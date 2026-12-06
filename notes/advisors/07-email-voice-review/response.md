# GPT-6.2 Sol: voice review of the SSF email

---

Mostly, yes. The email sounds most like Barish when it follows a concrete failure through to the result: Ari can be trusted and verified without belonging to `Trusted Verified Users`, and an old comment could attach to a new post if an identity were reused. The voice drifts when the draft previews its own structure, introduces a caveat with a stock phrase, or sums up a rule in more abstract language than the example just used.

### Opening

- “Before going further I wanted to work through SSF with that in mind.” The closing phrase makes the motivation vague. **Rewrite:** “I wanted to try the SSF changes before I got much further with the engine.”
- “Below are the changes I'd make, one at a time.” The numbered headings already tell readers this. **Rewrite:** Cut it.
- “For each one there's what we write now, the bad situation to avoid, what I'd write instead, and what to watch out for.” It reads like an outline of the email. **Rewrite:** Cut it and keep the labels in the sections.
- “The examples come from a few small generic concepts (Publishing, Reviewing, Flagging, Sharing, and so on) that I've attached with full specs, in case you want to see more than the snippets.” The parenthetical and the explanation for attaching the file slow down a simple note. **Rewrite:** “I attached the full specs for the examples.”

### 1. No primitive types

- “A name that isn't a set, a subset, or a parameter is a value type, and the implementation decides what it is.” The second “it is” could refer to what the name means or how the value is represented. **Rewrite:** “If a name doesn't refer to a set, a subset, or a parameter, it's a value type. The implementation defines that type.”
- “Inside one concept, one name is one type, so a startedAt Time and an expiresAt Time can be compared.” “One name is one type” sounds like a slogan. **Rewrite:** “`startedAt Time` and `expiresAt Time` use the same `Time` type within the concept, so you can compare them.”
- “One thing to watch: a typo like "a Emial" quietly becomes a new type.” The example is in his voice. The repeated lead-in is what makes it feel templated. **Rewrite:** “If you type `a Emial`, you've declared a new type.”

### 2. Plurals

- “I'd make the member type the set name minus "s", and have you write anything else out:” “Have you write” sounds like an instruction to the recipients, and “anything else” leaves the rule vague. **Rewrite:** “I'd drop a final `s` to get the member type. If that gives you the wrong name, write the member type in parentheses.”
- “No pluralizer, no irregular words, no alias.” The three-part cadence feels composed, and “no irregular words” sounds like a restriction on names. **Rewrite:** “That gets rid of the pluralizer and aliases.”
- “The tool never changes your words, so this works in any language.” It repeats the benefit in broader terms and glosses over the final-`s` rule. **Rewrite:** “You can give the member type explicitly in any language.”
- “The downside is that irregular words, and every non-English name, need the long form.” The downside framing is generic, and “every” goes beyond what the suffix rule says. **Rewrite:** “You need the long form whenever dropping the `s` gives the wrong name.”
- “I have an open question about that at the end.” It points ahead without adding anything. **Rewrite:** Cut it.

### 3. One qualifier per subset

- “I'd make a subset always one qualifier plus its top-level set, and write the nesting as a sentence (from Vouching):” “Make a subset always” is awkward, and “write the nesting” is more abstract than the example. **Rewrite:** “I'd give each subset one qualifier and use the top-level set's name. In Vouching, you'd say separately that trusted users have to be verified.”
- “The engine checks it.” The next sentence already shows what checking it means. **Rewrite:** Cut it.
- “The sentence only constrains its subject, and the qualifier rule goes away.” “Constrains its subject” reads like reference documentation, and “the qualifier rule” could mean the new one. **Rewrite:** “`Trusted` requires `Verified`. Once we write that relationship out, we can drop the ban on reusing qualifiers.”
- “One thing to watch: "a Trusted User is Verified" can read like "trusting someone verifies them".” The misunderstanding is worth keeping. The stock opener can go. **Rewrite:** “Someone might read `a Trusted User is Verified` and expect trusting a user to verify them.”

### 4. Enums become classifications

- “Bad situation to avoid: the status is said twice, once as a field and once as a subset condition.” “The status is said twice” is stiff. **Rewrite:** “Bad situation to avoid: you declare the status field, then have to say again that a published item has status `PUBLISHED`.”
- “The status line does three things.” It announces the count before the explanation. **Rewrite:** Cut it.
- “It's a field (each item has exactly one status), it's a type that actions and queries can use (status: Status), and each value names a subset (Draft Items, Published Items, Archived Items).” The parallel clauses and three parentheticals make readers unpack too much at once. **Rewrite:** “Each item has one status. Actions and queries can use `Status` as a type, and each status gives you a subset like `Published Items`.”
- “All of an item's fields are in one place, and "one status at a time" can't be broken.” The first claim is hard to square with fields declared on subsets. The second is vague after the concrete publish example. **Rewrite:** “When you change an item from `Draft` to `Published`, it leaves `Draft Items`.”
- “One thing to watch: a stage's fields leave with the stage.” “Fields leave with the stage” is less direct than the sentence about archiving that follows. **Rewrite:** Cut it and start with “If an item is archived, its publishedAt goes away.”

### 5. Singletons

- `-- exactly one, from the end of startup on` is harder to read than it needs to be. **Rewrite:** `-- exactly one once startup finishes`
- `-- at most one; absence is a real state` makes a familiar case sound abstract. **Rewrite:** `-- at most one, and there may be no featured item`
- “The top level is a count (a set of, a seq of, an optional, a) in front of a set or a subset.” Calling all four forms “a count” obscures the syntax. **Rewrite:** “At the top level, use `a set of`, `a seq of`, `an optional`, or `a` with either a base type or a subset type.”
- “Two things to watch.” The count adds a transition without telling the reader anything. **Rewrite:** Cut it.
- “A plain singleton depends on the app setting it at startup; if nothing does, startup fails and says what's missing.” The first half states the dependency in the abstract before the second half makes it concrete. **Rewrite:** “If the app starts without setting `Limits`, startup fails and the error tells you what's missing.”

### 6. Sequences

- `-- appending gives arrival order; each review once` compresses two separate facts into a note you have to reread. **Rewrite:** `-- each review appears once. Append to keep arrival order.`
- `-- a list; the same item can be there twice` repeats what `seq` already signals. **Rewrite:** `-- the same item can appear more than once`
- “The downside is that specs relying on a set's arrival order have to say seq.” The stock framing is heavier than the change. **Rewrite:** “If a spec relies on arrival order, use `seq` and append new members.”

### 7. Fields on a set field

- “The other way out is an entry type, which invents identities nobody needs, needs a unique line, and leaves entries pointing at a recipe after the recipe is deleted.” The list sounds piled up, and the last clause is clearer as a consequence the author has to handle. **Rewrite:** “You could add a `RecipeIngredient` type, but then you need an ID for each entry and a `unique` line for the recipe and ingredient. You also have to clean up the entries when you delete a recipe.”
- “That's one amount per whole and part, and the parts are still the real parts.” “The real parts” makes the reader infer what stays the same. **Rewrite:** “Each whole has an amount for each part it contains. The same part can have a different amount in another whole.”
- “Two things to watch.” The indentation example can follow directly. **Rewrite:** Cut it.
- “And the side a relation is declared on now decides who owns it, since a whole's amounts go away with the whole.” The ownership point is clearest in the example. **Rewrite:** “Here the whole owns the amounts because they're fields on `Parts` inside `Wholes`. Delete the whole and its amounts go away.”

### 8. Uniqueness

- “I'd keep both forms and allow lists ("unique person, target, and kind"), and let unique on a stage apply only within that stage (from Flagging):” It crams two syntax decisions and an example attribution into one sentence. **Rewrite:** “I'd keep both forms and allow lists like `unique person, target, and kind`. In Flagging, putting `unique` on `Open Flags` checks only open flags.”
- “Uniqueness over a whole collection is dropped.” The passive phrasing sounds like a changelog and leaves the scope easy to misread. **Rewrite:** “I'd drop `unique` on a collection-valued field.”
- “One thing to watch: missing values don't collide, so "unique a, b, and c" with an optional c lets many members have no c.” The caveat label and “don't collide” delay the concrete rule. **Rewrite:** “With `unique a, b, and c`, two members can have the same `a` and `b` if both are missing `c`.”

### 9. Identities

- “Right now nothing says what an identity promises.” “What an identity promises” is abstract for an opening line. **Rewrite:** “Right now SSF doesn't say when an identity is created or whether it can change or be reused.”
- “An identity has no order or meaning, never changes, is different across sets, is never reused, is never picked by a caller, and is never a credential.” It reads like a requirements dump, and “is different across sets” takes a second pass. **Rewrite:** “The engine picks the ID. It stays the same, is unique across sets, and never gets reused. You can't infer anything about the member or its order from the ID, and you can't use it as a credential.”
- “One thing to watch: after a delete, other concepts can still hold the identity, like reviews of a deleted item.” “After a delete” is more mechanical than the example. **Rewrite:** “If you delete an item, a review in another concept can still hold its ID.”

### 10. Collections stay as they are

- “That's handled by naming the difference instead of using null.” “Naming the difference” is vague, and the Surveying example immediately spells it out. **Rewrite:** Cut it.

### 11. What the engine checks

- “Bad situation to avoid: the first example from my September email.” This sends readers back to the old email right before giving them the example. **Rewrite:** Merge it with the next sentence. “Bad situation to avoid: if Reviews hold `a Done Task` and someone reopens a reviewed task, the state is broken and nobody notices.”
- “The new engine checks at every commit, for whatever changed:” “For whatever changed” is awkward and could sound like it checks only the records directly edited. **Rewrite:** “At each commit, the engine checks the declarations affected by the changes.”

### Open questions

- “"+s, or write the singular" works in any language, but only English gets the short form.” The slogan and the English-only claim both distract from the actual rule. **Rewrite:** “You get the short form when the set name is the member type plus `s`.”
- “Azerbaijani would always need "a set of Kitablar (Kitab)", and German and Russian don't add "s" either.” The blanket claims sound less natural than the one concrete example. **Rewrite:** “For `Kitablar`, you'd write `a set of Kitablar (Kitab)`.”
- “I don't want the English pluralizer back, but I also don't love non-English specs always paying for the long form.” “Specs always paying” sounds polished and repeats the earlier overstatement. **Rewrite:** “I don't want to bring back the English pluralizer. I wish `a set of Kitablar` could work on its own.”
- “Should a classification's starting value be writable in the spec ("starts Closed")?” “Be writable” sounds like API terminology. **Rewrite:** “Should you be able to write `starts Closed` in the spec?”
- “Both wait on how actions point at positions.” The shorthand makes the dependency harder to follow. **Rewrite:** “I'd come back to both once we decide how an action refers to a position in a sequence.”
