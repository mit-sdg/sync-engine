Subject: SSF: some proposed changes

Attachment: ssf-example-concepts.txt

Hi Daniel and Eagon,

I've started on the Rust version of the engine and have been playing with some
ideas. The big difference from the current engine is that the new one owns the
concept state and checks it on every commit, so each SSF declaration has to
mean exactly one thing. I wanted to sort out the SSF changes before I got much
further with the engine.

The examples come from a few small generic concepts. I attached their full
specs.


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

If a name doesn't refer to a set, a subset, or a parameter, it's a value type,
and the implementation defines that type. The types block goes away too:
parameters are in the header, and enums are covered in point 4. A startedAt
Time and an expiresAt Time use the same Time type, so you can compare them.

If you type "a Emial", you've declared a new type. The build catches it, since
every value type has to be defined, and the checker can warn when a name is
close to another one.


2. Plurals

Right now the pluralizer matches "Posts" to "Post", and we use an alias when it
gets a word wrong.

Bad situation to avoid: the pluralizer gets Syllabus wrong ("Syllabuses"), and
for an external type an alias doesn't help. Next to "external Syllabus",
"a set of Syllabi" quietly becomes a new type.

I'd drop a final "s" to get the member type. If that gives the wrong name,
write the member type in parentheses:

  a set of Categories (Category) with
    a unique Name

That gets rid of the pluralizer and aliases. You need the long form whenever
dropping the "s" gives the wrong name, which happens a lot outside English.
More on that in the open questions.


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

I'd give each subset one qualifier on its top-level set. In Vouching, you'd say
separately that trusted users have to be verified:

  a set of Verified Users with
    a verifiedOn Time
  a set of Trusted Users

  a Trusted User is Verified

Trusting someone who isn't verified fails, and so does revoking verification
from someone who's trusted. It doesn't say every verified user is trusted. Once
the relationship is written out, we can drop the ban on reusing qualifiers. The
checker would also warn when a qualifier is the name of another set or a
parameter, which catches the "Recipe Ingredients" accident.

Someone might read "a Trusted User is Verified" and expect trusting a user to
verify them. It doesn't do anything by itself, so the error has to make that
clear.


4. Enums become classifications

Right now:

  types
    Status is DRAFT or PUBLISHED or ARCHIVED
  state
    a set of Items with
      a status Status
    a set of Published Items where status is PUBLISHED with
      a publishedAt DateTime

Bad situation to avoid: you declare the status field, then have to say again
that a published item is one whose status is PUBLISHED. We also talked about
replacing enums with plain subsets, but then nothing stops an item from being
in both Draft Items and Published Items. Say publish adds the item to Published
Items and forgets to take it out of Draft Items. Nothing complains.

I'd write (from Publishing):

  a set of Items with
    a Status is Draft, Published, or Archived
  a set of Published Items with
    a publishedAt Time

Each item has one status. Actions and queries can use Status as a type, and
each value gives you a subset like Published Items. "a set of Published Items
with" adds fields that only published items have, so publishedAt doesn't have
to be optional on every item. When you change an item from Draft to Published,
it leaves Draft Items; there's nothing to forget. "an optional Outcome is
Upheld or Dismissed" means at most one.

It also handles "exactly one of two fields", which until now could only be a
Rule line (from Sharing):

  a set of Shares with
    an Item
    a Kind is Direct or Group
  a set of Direct Shares with
    a Person
  a set of Group Shares with
    a Circle

If an item is archived, its publishedAt goes away with the Published stage. If
"first published on" should survive, it belongs on the item itself.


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

  a Limits with                  -- exactly one once startup finishes
    a sessionLifetime Duration

  an optional Featured Item      -- at most one; there may be no featured item

Singleton subsets stay, so "an optional Featured Item" works. At the top level
you can put "a set of", "a seq of", "an optional", or "a" in front of either a
set or a subset.

If the app starts without setting Limits, startup fails and the error tells you
what's missing. And if the featured item is deleted, it quietly stops being
featured. If deleting it should be blocked instead, use a singleton that holds
a reference: "an optional Frontpage with an Item".


6. Sequences

Right now seq doesn't say whether the order is arrival order or something the
actions arrange, or whether a member can show up twice.

Bad situation to avoid: queries say "in arrival order" in prose, with nothing
in the state behind it, and some specs quietly depend on whatever order the
storage happens to keep a set in.

I'd say seq means the order is part of the state, and actions decide it:

  a seq of Reviews with ...      -- each review appears once; append to keep arrival order
  an items seq of Item           -- the same item can appear more than once
  a seq of Pinned Reviews        -- a subset with its own order

Sets have no order, and the engine doesn't keep a hidden one. If a spec relies
on arrival order, it uses seq and appends new members.


7. Fields on a set field

Right now there's no good way to say "an amount of each ingredient in each
recipe". The version from our thread:

  a set of Recipes with
    a set of Recipe Ingredients
  a set of Recipe Ingredients with
    an amount Number

Bad situation to avoid: this makes Recipe Ingredients a subset of Ingredients
by accident, so flour has one amount across every recipe. You could add a
RecipeIngredient type instead, but then you need an identity for each entry
and a unique line for the recipe and ingredient, and you have to clean up the
entries when you delete a recipe.

I'd allow a set field to have its own fields (from Composing):

  a set of Wholes with
    a set of Parts with
      an Amount

Each whole has an amount for each part it contains, and the same part can have
a different amount in another whole. It's the form you wrote in the mapping
discussion, Daniel. Fields belong to whatever their "with" is attached to.

Indentation matters now: an Amount on a top-level Parts set would be shared by
every whole. And here the whole owns the amounts, because they're inside
Wholes; delete the whole and its amounts go away. So the sentence in the
reference saying the side a relation is declared on "implies nothing about
storage, navigation, or ownership" would change.


8. Uniqueness

Right now "unique reporter and target" says a person can flag a post only
once, ever.

Bad situation to avoid: what a moderation concept usually means is at most one
open flag at a time, and today that can only be a Rule line. "Unique ignoring
case" can't be said either, and "a unique members set of Person" could mean
three different things.

I'd keep both forms and allow lists like "unique person, target, and kind". In
Flagging, putting unique on Open Flags checks only open flags:

  a set of Open Flags with
    unique reporter and target

So a person can have one open flag per target, and dismissed flags can pile
up. Equality comes from the value type, so "ignoring case" is the type's job.
I'd drop unique on a collection-valued field.

With "unique a, b, and c", two members can have the same a and b if both are
missing c.


9. Identities

Right now SSF doesn't say when an identity is created, or whether it can
change or be reused.

Bad situation to avoid: apps use a session's identity as the thing the client
sends to prove who it is. Then refreshing a session means changing an identity
that other concepts hold, and an identity that shows up in a log is a leaked
session. Nothing says identities aren't reused either. If a deleted post's
identity came back, its old comments would attach to the new post.

I'd say only an owned top-level set or seq creates identities, and a subset
shares its parent's. The engine picks the identity. It never changes, it's
distinct across sets, and it's never reused. You can't infer anything about the
member or its order from it, and you can't use it as a credential. Credentials
are values instead (from Sessioning):

  a set of Sessions with
    a Subject
    a unique Token

Refreshing gives a new token for the same session.

If you delete an item, a review in another concept can still hold its
identity. That's only safe because the identity is never reused. Cleaning up
the review is a reaction's job.


10. Collections stay as they are

A collection is never optional and never holds another collection.

Bad situation to avoid: confusing "not answered" with "answered none". In
Surveying, answering "none" is a response with nothing chosen, and not
answering is no response at all.


11. What the engine checks

Right now nothing checks any of this.

Bad situation to avoid: if Reviews hold "a Done Task" and someone reopens a
reviewed task, the state is broken and nobody notices.

At each commit, the engine checks the declarations the changes touch:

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

- Plurals and other languages. You get the short form when the set name is the
  member type plus "s". For Kitablar you'd write "a set of Kitablar (Kitab)",
  and plenty of German or Russian names work the same way. How should we
  handle those languages? Is the long form fine, or should a spec be able to
  say what language it's in and get that language's plural rule? I don't want
  to bring back the English pluralizer, but I wish "a set of Kitablar" could
  work on its own.
- Should you be able to write a classification's starting value in the spec,
  like "starts Closed"? Right now it would be a default in the implementation.
- Top-level fields without a wrapper ("an optional Banner" instead of
  "a Settings with ...")? I lean no.
- How deep can "with" blocks nest? I'd rather not pick a fixed limit.
- Fields on a seq field, and lists with no repeats. I'd come back to both once
  we decide how an action refers to a position in a sequence.

Let me know if any of that sounds off.

-Barish
