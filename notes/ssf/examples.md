# SSF examples

These are the complete concepts behind the examples in
[introduction.md](introduction.md). Each one is accepted by the checker and
compiles to Rust. Authenticating, Sessioning, Flagging, Bookmarking, and
Tagging are adapted from the forum; Tasking, Noting, and Grading were written
for the proposal.

Actions read the current time from the engine (the time of the request, the
same for every action in it) and take a `Time` as input only when someone
chooses it, like a task's `dueAt`.

## Authenticating

```text
concept Authenticating

purpose
  Let people register with a username and a password, and later prove who
  they are.

principle
  Nadia registers as "nadia" with a password. Later she authenticates with the
  same username and password and is recognized as the same user. A wrong
  password and a username nobody has are refused the same way, so the answer
  doesn't reveal whether the account exists.

state
  a set of Users with
    a unique Username
    a PasswordVerifier

actions
  register(Username, Password) : (User)
    Adds a user whose verifier is derived from the password.
    refuses UsernameInvalidLength when the username isn't 3 to 32 characters
    refuses UsernameInvalidChars when the username doesn't start with an ASCII letter or has characters other than ASCII letters, digits, hyphens, and underscores
    refuses PasswordInvalidLength when the password isn't 8 to 128 characters
    refuses UsernameTaken when a user already has the username

  authenticate(Username, Password) : (User)
    Answers the user whose verifier matches the password.
    refuses InvalidCredentials when no user has the username or the password doesn't match

  changePassword(User, current: Password, replacement: Password)
    Replaces the user's verifier with one derived from the replacement password.
    refuses InvalidCredentials when the current password doesn't match
    refuses PasswordInvalidLength when the replacement password isn't 8 to 128 characters

queries
  getUsername(User) : (Username)
    Answers the user's username.

  getByUsername(Username) : optional (User)
    Answers the user with the username, or no row if there is none.
```

## Sessioning

```text
concept Sessioning [User]

purpose
  Keep a user signed in for a while after they authenticate.

principle
  Maya starts a session and receives a token. Until the session's lifetime
  runs out, the token identifies her; after that, or once she ends the
  session, it identifies nobody.

state
  a set of Sessions with
    a User
    a unique TokenHash
    an expiresAt Time

  a Limits with
    a sessionLifetime Duration

actions
  start(User) : (Session, Token, expiresAt: Time)
    Adds a session for a new random token, storing only the token's hash, expiring one session lifetime after the current time.

  end(Token)
    Removes the session with the token.
    refuses SessionNotFound when no session has the token

  expire(Session)
    Removes a session whose expiry has passed.
    refuses SessionNotExpired when the current time is before the session's expiry

  setLifetime(sessionLifetime: Duration)
    Sets the lifetime of sessions started from now on.

queries
  getUser(Token) : optional (User)
    Answers the session's user while the session exists and hasn't expired.

  getExpired() : many (Session)
    Answers the sessions whose expiry has passed.
```

## Tasking

```text
concept Tasking [Assignee]

purpose
  Track work that someone has to finish by a deadline.

principle
  Ana adds a task due Friday and assigns it to Bo. Bo finishes it on Thursday,
  so it shows as done on Thursday, before its deadline; finishing it again is
  refused. An open task can also be canceled instead.

state
  a seq of Tasks with
    a Title
    an optional Assignee
    a dueAt Time
    a Stage that is Open, Done, or Canceled

  a set of Done Tasks with
    a doneAt Time

actions
  add(Title, dueAt: Time) : (Task)
    Appends an open task with no assignee.

  assign(Task, Assignee)
    Sets the assignee of an open task.
    refuses NotOpen when the task is done or canceled

  finish(Task)
    Moves an open task to Done, recording the current time as doneAt.
    refuses NotOpen when the task is done or canceled

  cancel(Task)
    Moves an open task to Canceled.
    refuses NotOpen when the task is done or canceled

queries
  getTasks() : many (Task, stage: Stage)
    Answers every task with its stage, in order.

  getTask(Task) : (Title, assignee: optional Assignee, dueAt: Time, stage: Stage)
    Answers the task's details.

  getDoneAt(Task) : optional (doneAt: Time)
    Answers when the task was done, or no row if it isn't done.
```

## Noting

```text
concept Noting [Author, Subject]

purpose
  Keep notes about a subject, and choose which ones the subject can see.

principle
  Ana writes a note about Bo, resolves it, and discloses it, so Bo can now
  read it. Whether a note is resolved and whether it's disclosed don't depend
  on each other, and undisclosing hides it again. Ana pins one note so it
  shows first.

state
  a set of Notes with
    an Author
    a Subject
    a Body
    a Status that is Open, Resolved, or Archived

  a set of Disclosed Notes

  an optional Pinned Note

actions
  write(Author, Subject, Body) : (Note)
    Adds an open note that isn't disclosed.

  resolve(Note)
    Moves an open note to Resolved.
    refuses NotOpen when the note is resolved or archived

  archive(Note)
    Moves the note to Archived.
    refuses AlreadyArchived when the note is archived

  disclose(Note)
    Lets the subject see the note.
    refuses AlreadyDisclosed when the note is disclosed

  undisclose(Note)
    Hides the note from the subject again.
    refuses NotDisclosed when the note isn't disclosed

  pin(Note)
    Makes the note the pinned one, in place of any other.

  unpin()
    Leaves no note pinned.

queries
  getNotes(Subject) : many (Note, Author, Body, status: Status)
    Answers every note about the subject.

  getDisclosed(Subject) : many (Note, Body)
    Answers the subject's disclosed notes, leaving out archived ones.

  getPinned() : optional (Note)
    Answers the pinned note, if any.
```

## Flagging

```text
concept Flagging [User, Target]

purpose
  Let people report a concern about a target, and let a moderator settle all
  open concerns about it at once.

principle
  Sam reports a post as spam, and Rita flags the same post for another reason,
  so the post has two open flags. Sam can't flag the post again while his flag
  is open. A moderator dismisses the post's flags, so Sam can report it again.

state
  a seq of Flags with
    a reporter User
    a Target
    a Reason
    a createdAt Time
    a Stage that is Open, Upheld, or Dismissed

  a set of Open Flags with
    unique reporter and target

actions
  flag(reporter: User, Target, Reason) : (Flag)
    Appends an open flag, recording the current time as createdAt.
    refuses FlagAlreadyExists when the reporter already has an open flag on the target

  uphold(Target)
    Moves every open flag on the target to Upheld.
    refuses NoOpenFlags when the target has no open flags

  dismiss(Target)
    Moves every open flag on the target to Dismissed.
    refuses NoOpenFlags when the target has no open flags

  clearTarget(Target)
    Deletes every flag on the target, open or not.

queries
  getOpenTargets() : many (Target, Count)
    Answers the targets with open flags, most flags first, ties in the order their first open flag was made.

  getFlags(Target) : many (Flag, reporter: User, Reason, stage: Stage, createdAt: Time)
    Answers all of the target's flags in the order they were made.
```

## Tagging

```text
concept Tagging [Target]

purpose
  Keep a shared set of named tags, and apply them to targets or take them off.

principle
  Ken creates an urgent tag and applies it to a report; applying it again is
  refused. He takes it off the report. Deleting a tag takes it off every
  target, and clearing a target takes all its tags off.

state
  a seq of Tags with
    a unique Name

  a set of Targets with
    an applied seq of Tag

  Rule: a target's tags stand in the order they were applied, without repetitions.

actions
  createTag(Name) : (Tag)
    Adds a tag with the name, after the existing ones.
    refuses TagAlreadyExists when a tag already has the name

  addTag(Target, Tag)
    Applies the tag to the target, after the tags it already has.
    refuses TagAlreadyApplied when the tag is already applied to the target

  removeTag(Target, Tag)
    Takes the tag off the target.
    refuses TagNotApplied when the tag isn't applied to the target

  deleteTag(Tag)
    Takes the tag off every target and deletes it.

  clearTarget(Target)
    Takes all of the target's tags off.

queries
  getTags(Target) : many (Tag, Name)
    Answers the target's tags in the order they were applied.

  getTargets(Tag) : many (Target)
    Answers the targets the tag is applied to, in no particular order.

  getByName(Name) : optional (Tag)
    Answers the tag with the name, or no row if there is none.
```

## Bookmarking

```text
concept Bookmarking [User, Item]

purpose
  Let a user keep a private list of items to come back to.

principle
  Ada saves a post and then another, and her list shows the newer one first.
  Saving the first post again is refused. Bob's bookmarks are separate from
  Ada's. When an item goes away, clearing it removes it from everyone's list.

state
  a set of Bookmarks with
    a User
    an Item
    a savedAt Time
    unique user and item

actions
  save(User, Item) : (Bookmark)
    Adds a bookmark, recording the current time as savedAt.
    refuses BookmarkAlreadyExists when the user already saved the item

  unsave(User, Item)
    Deletes the bookmark.
    refuses BookmarkNotFound when the user hasn't saved the item

  clearItem(Item)
    Deletes every bookmark of the item.

queries
  getSaved(User) : many (Item, savedAt: Time)
    Answers the user's bookmarks, newest first; bookmarks saved at the same time come in no particular order.

  isSaved(User, Item) : (saved: Boolean)
    Answers whether the user has saved the item.
```

## Grading

```text
concept Grading [Learner, Item, Criterion]

purpose
  Record each learner's grade on an item, broken down by criteria.

principle
  A grader drafts Bo's grade on the essay, scores 8 for structure and 6 for
  evidence, and releases it, so Bo sees both scores and when they were
  released. A released grade can't be scored until it's reopened.

state
  a set of Grades with
    a Learner
    an Item
    a Stage that is Draft, Released, or Excused
    a set of Criteria (Criterion) with
      a Score
    unique learner and item

  a set of Released Grades with
    a releasedAt Time

actions
  draft(Learner, Item) : (Grade)
    Adds a draft grade with no scores.
    refuses GradeExists when the learner already has a grade on the item

  score(Grade, Criterion, Score)
    Sets the score for the criterion on a draft grade.
    refuses NotDraft when the grade isn't a draft

  release(Grade)
    Moves a draft grade to Released, recording the current time as releasedAt.
    refuses NotDraft when the grade isn't a draft

  excuse(Grade)
    Moves a draft grade to Excused.
    refuses NotDraft when the grade isn't a draft

  reopen(Grade)
    Moves a released or excused grade back to Draft.
    refuses AlreadyDraft when the grade is a draft

queries
  getGrade(Learner, Item) : optional (Grade, stage: Stage)
    Answers the learner's grade on the item, if any.

  getScores(Grade) : many (Criterion, Score)
    Answers the grade's score for each criterion.

  getReleasedAt(Grade) : optional (releasedAt: Time)
    Answers when the grade was released, or no row if it isn't released.
```
