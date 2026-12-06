# Sequences

## The idea

A `set` is a bag of members with no order. A `seq` is members lined up in a
row, and the row is part of the state. Actions decide where in the row things
go.

## Example: comments in the order they arrive

```text
concept Commenting [Target, Author, Content]

a seq of Comments with
  a Target
  an Author
  a Content
```

`add` puts the new comment at the end of the row. `retract` takes one out.

| Step | Action | The row of Comments |
| --- | --- | --- |
| 1 | Ari comments "Great post" on post P (c1) | c1 |
| 2 | Bo comments "Agreed" on P (c2) | c1, c2 |
| 3 | Ari comments "Thanks" on post Q (c3) | c1, c2, c3 |
| 4 | Ari retracts c1 | c2, c3 |

The query "comments on P" walks the row in order and keeps the ones on P:

- after step 3: **c1, c2**
- after step 4: **c2**

Today's specification promises "answers in arrival order" in prose. Here the
promise comes from the state: actions only add at the end, so the row is the
arrival order.

## Example: an order people arrange

```text
concept Quizzing [Question]

a set of Quizzes with
  a questions seq of Question
```

The row belongs to each quiz. The actions are `add` (at the end),
`move … before …`, and `remove`.

| Step | Action | Quiz 1's questions |
| --- | --- | --- |
| 1 | add easy | easy |
| 2 | add medium | easy, medium |
| 3 | add hard | easy, medium, hard |
| 4 | move hard before easy | hard, easy, medium |
| 5 | remove easy | hard, medium |

Arrival order and arranged order are not two kinds of `seq`. They are two ways
actions use one row.

## Repeats

| Kind | Example | Can a member appear twice? |
| --- | --- | --- |
| Top-level seq | `a seq of Comments` | **No.** It is the set of comments, lined up. A comment exists or it does not. |
| Field seq | `a questions seq of Question` | **Yes.** It is a list attached to each quiz, like a list on paper. |

After step 5 above, "add hard" again gives **hard, medium, hard**. If Quizzing
should not allow a question twice, its `add` action refuses when the question
is already there. The row itself does not forbid it.

**Confirmed later: a field seq may repeat.** An advisor proposed making every
`seq` an ordered set, so that a field seq could not repeat either. That would
give "a quiz lists no question twice" with no new syntax. It was rejected:
lists that genuinely repeat, such as a playlist or a history of scores, would
then need entries with their own identity. A list with no repeats is enforced
by its actions for now (see [Open questions](../open-questions.md)).

## A subset can be a seq

```text
concept Pinning [Item]

a seq of Pinned Items
```

`Items` is the implicit set of the parameter `Item`. `Pinned Items` is the
subset that is pinned, with its own order:

| Step | Action | Pinned Items |
| --- | --- | --- |
| 1 | pin A | A |
| 2 | pin B | A, B |
| 3 | pin C | A, B, C |
| 4 | move C to the top | C, A, B |
| 5 | unpin A | C, B |

Today a subset cannot be a seq, so Pinning cannot say this. It now can.

## Sets have no order, and none is hidden

```text
a set of Tags with
  a Name
```

- A read that wants tags alphabetically sorts them by name.
- A read that wants "newest first" cannot have it: nothing in the state
  records when a tag arrived.
- If newest first matters, the concept says so, with `a seq of Tags` or with a
  field such as `a createdAt Time`.

The engine does not give every set a free arrival order. Order is information
in the state, so the specification shows it. Commons orders about 30 sets by
arrival without saying so in State. Under this rule, those specifications
would say `seq`.

## Engine side

**Storing the row.** The engine does not store "1st, 2nd, 3rd". Each member
gets a hidden tag, chosen so there is always room between two tags:

```text
A = 10, B = 20, C = 30

move C to the top           →  C = 5      (only C changes)
insert X between A and B    →  X = 15     (only X is written)
```

- A position such as "third in the row" is worked out when reading, by
  counting.
- Storing 1, 2, 3 would mean that putting something at the top rewrites every
  row: thousands of writes on a long thread, for one comment.

**Two people adding at the same moment.** If adding at the end meant "look at
the last tag and add 10", two simultaneous flows would read the same last tag,
and one would have to start over. So adding at the end does not look at the
tail. The engine hands out the tag when each flow commits, in commit order.

- Simultaneous comments never conflict.
- Arrival order is exactly commit order.

**Reading.** The engine keeps each row sorted by tag, so these are fast:

- the comments on P, in order;
- the first pin;
- the question after this one.

**In Rust,** concept code says what it means. The method names are
illustrative:

```rust
tx.comments().append(...);
tx.quiz_questions(quiz).move_before(hard, easy);
tx.pinned_items().remove(a);
```
