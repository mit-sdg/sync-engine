# Review request: does every sentence sound human?

Read this whole file, then answer directly in your reply. Do not read any other
file, run other commands, or search. Do not edit, create, or delete any files.

## The task

Below is a draft email from a researcher (Barish) to two collaborators about
changes to a specification notation. Check **every sentence** of the draft.
For each sentence that sounds machine-written, stiff, padded, or unlike the
author's own voice, quote it, say briefly why, and give a rewrite in his voice.
Sentences that already sound human need no comment.

Things that usually read as machine-written: stock phrases, tidy groups of
three, symmetrical sentence pairs, abstract summaries that add nothing, overly
clever or textbook examples, hedging that nobody would type, and transitions
that only announce structure. Do not flag a sentence just because it is plain
or technical: the author writes plainly.

Two things are deliberate and should be kept:

- **"Bad situation to avoid"** is a term this group uses. Keep it as a label.
- The code snippets (indented lines such as `a set of Accounts with`) are
  notation and are not prose. Don't review them, except for comments after
  `--`.

## A sample of the author's own writing (for voice)

This is from an earlier email of his in the same thread:

---
Quick update on PR #99 and some stress testing.

In the PR:
- Fields can skip their name: "an Author" means "an author Author".
- "a set of Users with ..." means every user that shows up anywhere in the
  concept, whether User is external or not. (External types implicitly define a
  set)
- Actions say "returns" and "refuses".

Eagon, could you review it when you get a chance?

On the stress testing, I had a couple of models try to break the new syntax
with lots of realistic concepts. Nothing came out as impossible, and the common
patterns read well. But they found a few spots where someone writing a spec, or
an LLM generating one, could easily get into trouble:

1. A subset as a field type is a permanent promise.

"a Done Task" means every review's task is done at every moment. If someone
reopens a reviewed task, the state is broken, and reopen has to delete the
reviews or refuse. The author almost certainly meant "you can only review a
done task", which is "a Task" in the state plus "where task is in Done Tasks"
on the review action.

2. A space can make a subset by accident. Say a cooking concept wants each
recipe to list its ingredients with an amount:

The author meant a new type, RecipeIngredient: one entry per recipe saying
which ingredient and how much. But two capitalized words make a subset, so
"Recipe Ingredients" is read as a subset of the external Ingredients.

The PR doesn't change any of these. Happy to talk about whether any are worth
handling.
---

## What to send back

1. A list of the sentences you flag, each with a short reason and a rewrite.
2. An overall verdict: does the email sound like the sample's author? Name any
   patterns that repeat across the email.

Keep it focused. Reply in your response; do not write files.

## The draft email

Subject: SSF: some proposed changes

Attachment: ssf-example-concepts.txt

Hi Daniel and Eagon,

I've started on the Rust version of the engine and have been playing with some
ideas. The big difference from the current engine is that the new one owns the
concept state and checks it on every commit, so each SSF declaration has to
mean exactly one thing. Before going further I wanted to work through SSF with
that in mind.

Below are the changes I'd make, one at a time. For each one there's what we
write now, the bad situation to avoid, what I'd write instead, and what to
watch out for. The examples come from a few small generic concepts
(Publishing, Reviewing, Flagging, Sharing, and so on) that I've attached with
full specs, in case you want to see more than the snippets.


1. No primitive types

Right now:

  a set of Accounts with
    a name String
    an email String

Bad situation to avoid: the spec decides how things are stored, and it still
can't tell a name from an email, since both are Strings. And because the
primitives share a namespace with our names, a concept that declares a set of
Flags clashes with the primitive Flag (that's an open issue right now).

I'd write:

  a set of Accounts with
    a Name
    an Email

A name that isn't a set, a subset, or a parameter is a value type, and the
implementation decides what it is. The types block goes away too: parameters
are in the header, and enums are covered in point 4. Inside one concept, one
name is one type, so a startedAt Time and an expiresAt Time can be compared.

One thing to watch: a typo like "a Emial" quietly becomes a new type. The build
catches it, since every value type has to be defined, and the checker can warn
when a name is close to another one.


2. Plurals

Right now the pluralizer matches "Posts" to "Post", and we use an alias when it
gets a word wrong.

Bad situation to avoid: the pluralizer gets Syllabus wrong ("Syllabuses"), and
for an external type an alias doesn't help. Next to "external Syllabus",
"a set of Syllabi" quietly becomes a new type. Names that aren't English don't
work at all.

I'd make the member type the set name minus "s", and have you write anything
else out:

  a set of Categories (Category) with
    a unique Name

No pluralizer, no irregular words, no alias. The tool never changes your words,
so this works in any language. The downside is that irregular words, and every
non-English name, need the long form. I have an open question about that at the
end.


3. One qualifier per subset, and containment as a sentence

Right now:

  a set of Verified Users
  a set of Trusted Users
  a set of Trusted Verified Users

Bad situation to avoid: anyone reading "Trusted Verified Users" thinks "users
who are trusted and verified". It actually means a separate subset of Verified
Users, with no connection to Trusted Users. So Ari can be both trusted and
verified without being a "Trusted Verified User". We added a rule against
reusing a qualifier to stop the worst case, but the name still reads as "both"
whenever there's no Trusted Users set next to it.

I'd make a subset always one qualifier plus its top-level set, and write the
nesting as a sentence (from Vouching):

  a set of Verified Users with
    a verifiedOn Time
  a set of Trusted Users

  a Trusted User is Verified

The engine checks it. Trusting someone who isn't verified fails, and so does
revoking verification from someone who's trusted. The sentence only constrains
its subject, and the qualifier rule goes away. The checker would also warn when
a qualifier is the name of another set or a parameter, which catches the
"Recipe Ingredients" accident.

One thing to watch: "a Trusted User is Verified" can read like "trusting
someone verifies them". It doesn't do anything by itself, and the error has to
make that clear.


4. Enums become classifications

Right now:

  types
    Status is DRAFT or PUBLISHED or ARCHIVED
  state
    a set of Items with
      a status Status
    a set of Published Items where status is PUBLISHED with
      a publishedAt DateTime

Bad situation to avoid: the status is said twice, once as a field and once as
a subset condition. We also talked about replacing enums with plain subsets,
but then nothing stops an item from being in both Draft Items and Published
Items. Say publish adds the item to Published Items and forgets to take it out
of Draft Items. Nothing complains.

I'd write (from Publishing):

  a set of Items with
    a Status is Draft, Published, or Archived
  a set of Published Items with
    a publishedAt Time

The status line does three things. It's a field (each item has exactly one
status), it's a type that actions and queries can use (status: Status), and
each value names a subset (Draft Items, Published Items, Archived Items). Then
"a set of Published Items with" adds fields that only published items have, so
publishedAt doesn't have to be optional on every item. All of an item's fields
are in one place, and "one status at a time" can't be broken.
"an optional Outcome is Upheld or Dismissed" means at most one.

It also handles "exactly one of two fields", which until now could only be a
Rule line (from Sharing):

  a set of Shares with
    an Item
    a Kind is Direct or Group
  a set of Direct Shares with
    a Person
  a set of Group Shares with
    a Circle

One thing to watch: a stage's fields leave with the stage. If an item is
archived, its publishedAt goes away. If "first published on" should survive, it
belongs on the item itself.


5. Singletons

Right now "a Limits with a sessionLifetime Duration" means there's exactly one
Limits, always.

Bad situation to avoid: that can't be true when the app first starts, because
nothing has set a lifetime yet. So people either add "Rule: absent until set",
or write optional, and then every action has to handle a missing value that can
only happen before setup.

I'd make startup the first commit. The app runs a startup flow before it serves
any request, and the lifetime gets set there, either by a reaction (say,
copying it from deployment config) or by a default in the implementation.
Then:

  a Limits with                  -- exactly one, from the end of startup on
    a sessionLifetime Duration

  an optional Featured Item      -- at most one; absence is a real state

Singleton subsets stay, so "an optional Featured Item" works. The top level is
a count (a set of, a seq of, an optional, a) in front of a set or a subset.

Two things to watch. A plain singleton depends on the app setting it at
startup; if nothing does, startup fails and says what's missing. And if the
featured item is deleted, it quietly stops being featured. If deleting it
should be blocked instead, use a singleton that holds a reference:
"an optional Frontpage with an Item".


6. Sequences

Right now seq doesn't say whether the order is arrival order or something the
actions arrange, or whether a member can show up twice.

Bad situation to avoid: queries say "in arrival order" in prose, with nothing
in the state behind it, and some specs quietly depend on whatever order the
storage happens to keep a set in.

I'd say seq means the order is part of the state, and actions decide it:

  a seq of Reviews with ...      -- appending gives arrival order; each review once
  an items seq of Item           -- a list; the same item can be there twice
  a seq of Pinned Reviews        -- a subset with its own order

Sets have no order, and the engine doesn't keep a hidden one. The downside is
that specs relying on a set's arrival order have to say seq.


7. Fields on a set field

Right now there's no good way to say "an amount of each ingredient in each
recipe". The version from our thread:

  a set of Recipes with
    a set of Recipe Ingredients
  a set of Recipe Ingredients with
    an amount Number

Bad situation to avoid: this makes Recipe Ingredients a subset of Ingredients
by accident, so flour has one amount across every recipe. The other way out is
an entry type, which invents identities nobody needs, needs a unique line, and
leaves entries pointing at a recipe after the recipe is deleted.

I'd allow a set field to have its own fields (from Composing):

  a set of Wholes with
    a set of Parts with
      an Amount

That's one amount per whole and part, and the parts are still the real parts.
It's the form you wrote in the mapping discussion, Daniel. Fields belong to
whatever their "with" is attached to.

Two things to watch. Indentation now matters: an Amount on a top-level Parts set
would be shared by every whole. And the side a relation is declared on now
decides who owns it, since a whole's amounts go away with the whole. So the
sentence in the reference saying the side "implies nothing about storage,
navigation, or ownership" would change.


8. Uniqueness

Right now "unique reporter and target" says a person can flag a post only
once, ever.

Bad situation to avoid: what a moderation concept usually means is at most one
open flag at a time, and today that can only be a Rule line. "Unique ignoring
case" can't be said either, and "a unique members set of Person" could mean
three different things.

I'd keep both forms and allow lists ("unique person, target, and kind"), and
let unique on a stage apply only within that stage (from Flagging):

  a set of Open Flags with
    unique reporter and target

That allows one open flag per person per target, while dismissed ones can pile
up. Equality comes from the value type, so "ignoring case" is the type's job.
Uniqueness over a whole collection is dropped.

One thing to watch: missing values don't collide, so "unique a, b, and c" with
an optional c lets many members have no c.


9. Identities

Right now nothing says what an identity promises.

Bad situation to avoid: apps use a session's identity as the thing the client
sends to prove who it is. Then refreshing a session means changing an identity
that other concepts hold, and an identity that shows up in a log is a leaked
session. Nothing says identities aren't reused either. If a deleted post's
identity came back, its old comments would attach to the new post.

I'd say only an owned top-level set or seq creates identities, and a subset
shares its parent's. An identity has no order or meaning, never changes, is
different across sets, is never reused, is never picked by a caller, and is
never a credential. Credentials are values (from Sessioning):

  a set of Sessions with
    a Subject
    a unique Token

Refreshing gives a new token for the same session.

One thing to watch: after a delete, other concepts can still hold the identity,
like reviews of a deleted item. That's only safe because it's never reused.
Cleaning those up is a reaction's job.


10. Collections stay as they are

A collection is never optional and never holds another collection.

Bad situation to avoid: confusing "not answered" with "answered none". That's
handled by naming the difference instead of using null. In Surveying,
answering "none" is a response with nothing chosen, and not answering is no
response at all.


11. What the engine checks

Right now nothing checks any of this.

Bad situation to avoid: the first example from my September email. If Reviews
hold "a Done Task" and someone reopens a reviewed task, the state is broken and
nobody notices.

The new engine checks at every commit, for whatever changed:

  1. a plain set holds everything of its type that the state mentions
  2. required fields are there, including a classification's value, a stage's
     fields, and plain singletons
  3. a subset-typed field holds a member of that subset
  4. containment sentences hold
  5. uniqueness holds

If one breaks, the request rolls back with an error that names the declaration.
The engine never cleans up on its own. Rule lines stay prose, and derived values
are queries (like the average rating in Reviewing).


Open questions

- Plurals and other languages. "+s, or write the singular" works in any
  language, but only English gets the short form. Azerbaijani would always need
  "a set of Kitablar (Kitab)", and German and Russian don't add "s" either. Is
  the long form fine? Or should a spec say what language it's in and get that
  language's rule? I don't want the English pluralizer back, but I also don't
  love non-English specs always paying for the long form.
- Should a classification's starting value be writable in the spec ("starts
  Closed")? Right now it would be a default in the implementation.
- Top-level fields without a wrapper ("an optional Banner" instead of
  "a Settings with ...")? I lean no.
- How deep can "with" blocks nest? I'd rather not pick a fixed limit.
- Fields on a seq field, and lists with no repeats. Both wait on how actions
  point at positions.

Let me know if any of that sounds off.

-Barish
