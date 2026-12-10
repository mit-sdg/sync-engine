mod common;

use composition::{Checking, Kind};

fn check(text: &str) -> Checking {
    let reading = composition::read(text);
    assert!(reading.diagnostics.is_empty(), "{:#?}", reading.diagnostics);
    let (app, schemas) = common::blog(true);
    composition::check(&[reading.composition], &app, &schemas)
}

fn conditions(result: &Checking) -> Vec<usize> {
    result
        .diagnostics
        .iter()
        .filter(|entry| entry.diagnostic.kind == Kind::ConditionNotFound)
        .map(|entry| entry.diagnostic.at.line)
        .collect()
}

fn notes(result: &Checking) -> Vec<&str> {
    result
        .composition
        .as_ref()
        .unwrap_or_else(|| panic!("{:#?}", result.diagnostics))
        .flow_tree
        .lines()
        .filter(|line| line.contains("without a test of"))
        .map(str::trim)
        .collect()
}

#[test]
fn writes_from_an_earlier_reaction_case_expire_members() {
    let result = check(
        r#"reaction ChecksEach
  when Posting.create()
  where each row in Probing.entries()
  then
    if Probing.isKnown(row.entry)
      Probing.hide(row.entry)
"#,
    );
    assert_eq!(conditions(&result), [5]);
}

#[test]
fn writes_from_earlier_cases_with_two_each_facts_expire_members() {
    let result = check(
        r#"reaction Inspect
  when Topics.create()
  where
    each row in Probing.entries()
    each repeat in Topics.categories()
  then
    if Probing.isKnown(row.entry)
      Probing.remove(row.entry)

request run()
  Topics.create("go")
  answer ()
"#,
    );
    assert_eq!(conditions(&result), [7]);
    assert!(notes(&result).is_empty());
}

#[test]
fn cascade_counts_distinct_sites_of_the_same_action() {
    let result = check(
        r#"reaction Starts
  when Posting.create(author)
  then
    Sessioning.start(subject: author)
    Sessioning.start(subject: author)

request run(author: Accounting.User)
  Posting.create(author, body: "x")
  answer ()
"#,
    );
    assert!(result.diagnostics.is_empty(), "{:#?}", result.diagnostics);
    assert_eq!(
        notes(&result),
        [
            "author reaches Posting.create (author) without a test of Accounting.Users [1:8:3], and 2 calls in the reactions it sets off"
        ]
    );
}

#[test]
fn first_keeps_the_picked_rows_membership() {
    let result = check(
        r#"request choose()
  row = first(Probing.entries()) otherwise Empty
  check Probing.isKnown(row.entry) otherwise Unknown
  answer ()
"#,
    );
    assert!(result.diagnostics.is_empty(), "{:#?}", result.diagnostics);
}

#[test]
fn for_each_filter_runs_before_writes_and_body_may_have_already_run() {
    let result = check(
        r#"request checkFiltered()
  for each row in Probing.entries() where Probing.isKnown(row.entry)
    if Probing.isKnown(row.entry)
      Probing.hide(row.entry)
  answer ()
"#,
    );
    assert_eq!(conditions(&result), [3]);
}

#[test]
fn a_named_lookup_proves_membership_when_present() {
    let result = check(
        r#"view known(post: Posting.Post)
  details = Posting.postDetails(post) otherwise none
  exists details

request run(post: Posting.Post, category: Topics.Category)
  check known(post) otherwise Unknown
  Topics.add(category, item: post)
  answer ()
"#,
    );
    assert!(result.diagnostics.is_empty(), "{:#?}", result.diagnostics);
    assert!(notes(&result).is_empty());
}

#[test]
fn later_list_elements_can_invalidate_a_member_via_reactions() {
    let result = check(
        r#"reaction DropEarlier
  when Probing.add() : (entry)
  where
    each row in Probing.entries()
    row.entry is not entry
  then Probing.remove(row.entry)

request run(entry: Probing.Entry)
  row = Probing.entry(entry) otherwise Missing
  entries = [row.entry, Probing.entry(Probing.add(email: none).entry).entry]
  for each saved in entries
    if exists saved and Probing.isKnown(saved)
      fail Found
  answer ()
"#,
    );
    assert_eq!(conditions(&result), [12]);
}

#[test]
fn a_reaction_cycle_keeps_condition_warning_candidates() {
    let result = check(
        r#"reaction AWriter
  when Publishing.archive()
  then Probing.add(email: none)

reaction ZForward
  when Publishing.archive() or Topics.create()
  where each row in Probing.entries()
  then
    if Probing.isKnown(row.entry)
      Topics.rename(category: Topics.create("z"), name: "q")
"#,
    );
    assert!(result.composition.is_none());
    assert!(
        result
            .diagnostics
            .iter()
            .any(|entry| entry.diagnostic.kind == Kind::ReactionCycle)
    );
    assert_eq!(conditions(&result), [9]);
}

#[test]
fn view_callers_do_not_prove_the_bodys_membership() {
    let result = check(
        r#"view known(entry: Probing.Entry)
  Probing.isKnown(entry)

request r(entry: Probing.Entry)
  row = Probing.entry(entry) otherwise UnknownEntry
  check known(row.entry) otherwise UnknownEntry
  answer ()
"#,
    );
    assert_eq!(conditions(&result), [2, 6]);
    assert!(notes(&result).is_empty());
}

#[test]
fn a_view_called_with_a_known_member_still_reports_its_condition() {
    let result = check(
        r#"view okay(entry: Probing.Entry)
  Probing.isKnown(entry)

request run(entry: Probing.Entry)
  row = Probing.entry(entry) otherwise Missing
  check okay(row.entry) otherwise Missing
  answer ()
"#,
    );
    assert_eq!(conditions(&result), [2, 6]);
    assert!(notes(&result).is_empty());
}

#[test]
fn an_unchecked_input_gets_one_note_without_a_cascade() {
    let result = check(
        r#"request r(post: Posting.Post, category: Topics.Category)
  Topics.add(category, item: post)
  answer ()
"#,
    );
    assert_eq!(
        notes(&result),
        ["post reaches Topics.add (item) without a test of Posting.Posts [1:2:3]"]
    );
}

#[test]
fn view_kind_exclusions_do_not_narrow_the_checkers_type() {
    let result = check(
        r#"view isPost(target: Flagging.Target)
  target is a Posting.Post

request r(reporter: Accounting.User, target: Flagging.Target)
  check reporter in Accounting.Users otherwise Nope
  check isPost(target) and exists Posting.postDetails(target) otherwise Nope
  Flagging.flag(reporter, target, reason: "x")
  answer ()
"#,
    );
    assert!(result.composition.is_none());
    assert_eq!(
        result
            .diagnostics
            .iter()
            .map(|entry| entry.diagnostic.kind)
            .collect::<Vec<_>>(),
        [Kind::TypeMismatch]
    );
}

#[test]
fn each_kind_can_be_proven_by_a_different_alternative() {
    let result = check(
        r#"view either(target: Flagging.Target)
  (target is a Posting.Post and exists Posting.postDetails(target)) or (target is an Announcements.Post and exists Announcements.postDetails(target))

request r(reporter: Accounting.User, target: Flagging.Target)
  check reporter in Accounting.Users and either(target) otherwise Nope
  Flagging.flag(reporter, target, reason: "x")
  answer ()
"#,
    );
    assert!(result.diagnostics.is_empty(), "{:#?}", result.diagnostics);
    assert!(notes(&result).is_empty());
}

#[test]
fn a_negated_kind_test_in_a_view_excludes_the_post_origin() {
    let result = check(
        r#"view notPost(target: Flagging.Target)
  not (target is a Posting.Post)

request r(reporter: Accounting.User, target: Flagging.Target)
  check reporter in Accounting.Users and notPost(target) otherwise Nope
  Flagging.flag(reporter, target, reason: "x")
  answer ()
"#,
    );
    assert_eq!(
        notes(&result),
        ["target reaches Flagging.flag (target) without a test of Announcements.Posts [1:6:3]"]
    );
}

#[test]
fn view_parameters_have_no_alias_form() {
    let reading = composition::read(
        r#"view readable(post as p: Posting.Post)
  exists Posting.postDetails(p)

request r(post: Posting.Post, category: Topics.Category)
  check readable(post) otherwise Nope
  Topics.add(category, item: post)
  answer ()
"#,
    );
    assert_eq!(reading.diagnostics[0].kind, Kind::Declaration);
}

#[test]
fn an_answer_expression_requires_a_field_name() {
    let result = check("request time()\n  answer (now)\n");
    assert_eq!(result.diagnostics.len(), 1);
    let diagnostic = &result.diagnostics[0].diagnostic;
    assert_eq!(diagnostic.kind, Kind::UnnamedAnswerField);
    assert!(
        diagnostic
            .hint
            .as_ref()
            .unwrap()
            .contains("answer (time: now)")
    );
    assert!(
        check("request time()\n  answer (time: now)\n")
            .diagnostics
            .is_empty()
    );
}

#[test]
fn a_reaction_can_trust_its_own_lookup_but_not_after_an_earlier_sibling_writes() {
    let result = check(
        r#"reaction AWrite
  when Topics.create()
  then Probing.add(email: none)

reaction ZRead
  when Topics.create()
  where
    each row in Probing.entries()
    Probing.isKnown(row.entry)
  then
    if Probing.isKnown(row.entry)
      fail Saved

reaction DirectRead
  when Posting.create()
  where each row in Probing.entries()
  then
    if Probing.isKnown(row.entry)
      fail Saved
"#,
    );
    assert_eq!(conditions(&result), [11]);
    assert!(notes(&result).is_empty());
}

#[test]
fn later_arguments_can_invalidate_members_collected_by_earlier_arguments() {
    let result = check(
        r#"request pair(entry: Probing.Entry)
  item = Probing.lookup(items: [entry]) otherwise Missing
  Pairing.pair(item, email: Probing.emailOf(Probing.add(email: none).entry))
  answer ()
"#,
    );
    assert!(result.diagnostics.is_empty(), "{:#?}", result.diagnostics);
    assert_eq!(
        notes(&result),
        ["entry reaches Pairing.pair (item) without a test of Probing.Entries [1:3:3]"]
    );
}

#[test]
fn trigger_inputs_lose_membership_when_the_trigger_writes_that_concept() {
    let result = check(
        r#"reaction Forward
  when Probing.stash(items)
  then
    for each item in items
      EntrySessions.start(subject: item)

request stash(entry: Probing.Entry)
  item = Probing.lookup(items: [entry]) otherwise Missing
  Probing.stash(items: [item])
  EntrySessions.start(subject: item)
  answer ()
"#,
    );
    assert!(result.diagnostics.is_empty(), "{:#?}", result.diagnostics);
    assert_eq!(
        notes(&result),
        ["entry reaches EntrySessions.start (subject) without a test of Probing.Entries [1:5:7]"]
    );
}

#[test]
fn after_reactions_drop_membership_but_keep_the_client_origin() {
    let result = check(
        r#"reaction StartWhen
  when Pairing.pair(item)
  then EntrySessions.start(subject: item)

reaction StartAfter
  after Pairing.pair(item)
  then EntrySessions.start(subject: item)

request pair(entry: Probing.Entry)
  item = Probing.lookup(items: [entry]) otherwise Missing
  Pairing.pair(item, email: none)
  answer ()
"#,
    );
    assert!(result.diagnostics.is_empty(), "{:#?}", result.diagnostics);
    assert_eq!(
        notes(&result),
        ["entry reaches EntrySessions.start (subject) without a test of Probing.Entries [1:7:8]"]
    );
}

#[test]
fn distinct_keeps_membership_of_the_items() {
    let result = check(
        r#"request choose()
  for each row in distinct(Probing.entries()) where Probing.isKnown(row.entry)
    fail Found
  answer ()
"#,
    );
    assert!(result.diagnostics.is_empty(), "{:#?}", result.diagnostics);
}

#[test]
fn after_calls_count_below_the_first_unchecked_action() {
    let result = check(
        r#"reaction StartLater
  after Posting.create(author)
  then Sessioning.start(subject: author)

request run(author: Accounting.User)
  Posting.create(author, body: "x")
  Sessioning.start(subject: author)
  answer ()
"#,
    );
    assert!(result.diagnostics.is_empty(), "{:#?}", result.diagnostics);
    assert_eq!(
        notes(&result),
        [
            "author reaches Posting.create (author) without a test of Accounting.Users [1:6:3], and 1 call in the reactions it sets off"
        ]
    );
}

#[test]
fn a_loop_write_expires_membership_after_the_loop() {
    let result = check(
        r#"request run()
  row = first(Probing.entries()) otherwise Missing
  for each category in Topics.categories()
    Probing.add(email: none)
  check Probing.isKnown(row.entry) otherwise Missing
  answer ()
"#,
    );
    assert_eq!(conditions(&result), [5]);
    assert!(notes(&result).is_empty());
}

#[test]
fn sibling_writes_expire_an_explicit_membership_test() {
    let result = check(
        r#"request touch(entry: Probing.Entry)
  Probing.touch(entry)
  answer ()

reaction ARemove
  when Probing.touch(entry)
  then Probing.remove(entry)

reaction BCheck
  when Probing.touch(entry)
  where entry in Probing.Entries
  then
    if Probing.isKnown(entry)
      Pairing.pair(item: entry)
"#,
    );
    assert_eq!(conditions(&result), [13]);
    let tree = result.composition.unwrap().flow_tree;
    assert!(
        tree.contains("read Probing.isKnown\n              fault EntryNotFound"),
        "{tree}"
    );
}

#[test]
fn earlier_list_elements_expire_proofs_via_reactions() {
    let result = check(
        r#"reaction ClearsEntries
  when Probing.add()
  where each row in Probing.entries()
  then Probing.remove(row.entry)

request stale(entry: Probing.Entry)
  check entry in Probing.Entries otherwise Missing
  values = [Probing.add(email: none).entry is entry, not not Probing.isKnown(entry)]
  answer (values)
"#,
    );
    let request = result.composition.unwrap();
    assert!(
        request
            .flow_tree
            .contains("EntryNotFound: generated by Probing.isKnown")
    );
}

#[test]
fn an_unrelated_write_preserves_membership_for_conditions_and_replies() {
    let result = check(
        r#"request guarded(entry: Probing.Entry)
  check entry in Probing.Entries otherwise Missing
  Pairing.pair(item: entry)
  check Probing.isKnown(entry) otherwise Unknown
  answer ()
"#,
    );
    assert!(conditions(&result).is_empty());
    let tree = result.composition.unwrap().flow_tree;
    assert!(!tree.contains("EntryNotFound"), "{tree}");
}

#[test]
fn a_membership_test_applies_inside_a_later_argument() {
    let result = check(
        r#"request guarded(entry: Probing.Entry)
  check entry in Probing.Entries otherwise Missing
  Pairing.pair(item: entry, email: Probing.emailOf(entry))
  answer ()
"#,
    );
    let tree = result.composition.unwrap().flow_tree;
    assert!(!tree.contains("EntryNotFound"), "{tree}");
}

#[test]
fn transparent_view_outputs_only_trace_inputs_that_supply_them() {
    let result = check(
        r#"view firstEntry(left: Probing.Entry, right: Probing.Entry) : (chosen: Probing.Entry)
  chosen = left

request link(left: Probing.Entry, right: Probing.Entry)
  chosen = firstEntry(left, right)
  Pairing.pair(item: chosen)
  answer ()
"#,
    );
    assert_eq!(
        notes(&result),
        ["left reaches Pairing.pair (item) without a test of Probing.Entries [1:6:3]"]
    );
}

#[test]
fn writes_in_arguments_comparisons_and_short_circuit_paths_expire_membership() {
    let result = check(
        r#"request arguments(entry: Probing.Entry)
  check entry in Probing.Entries otherwise Missing
  Pairing.pair(item: Probing.add(email: none).entry, email: Probing.emailOf(entry))
  answer ()

request comparison(entry: Probing.Entry)
  check entry in Probing.Entries otherwise Missing
  matched = (Probing.add(email: none).entry is entry) is (not not Probing.isKnown(entry))
  answer (matched)

request conjunction(entry: Probing.Entry)
  matched = entry in Probing.Entries and (Probing.add(email: none).entry is entry) and Probing.isKnown(entry)
  answer (matched)

request disjunction(entry: Probing.Entry)
  matched = not (entry in Probing.Entries) or Probing.isKnown(entry)
  answer (matched)
"#,
    );
    assert!(result.diagnostics.is_empty(), "{:#?}", result.diagnostics);
    let program = result.composition.unwrap();
    for (declaration, expected) in program.declarations.iter().zip([true, true, true, false]) {
        let composition::checked::Body::Request(request) = &declaration.body else {
            panic!()
        };
        assert_eq!(
            request
                .errors
                .iter()
                .any(|error| error.code == "EntryNotFound"),
            expected,
            "{}",
            declaration.name
        );
    }
}

#[test]
fn checking_membership_preserves_a_deliberate_refusal_with_the_same_code() {
    let result = check(
        r#"request hide(entry: Probing.Entry)
  check entry in Probing.Entries otherwise Missing
  Probing.hide(entry)
  answer ()
"#,
    );
    let tree = result.composition.unwrap().flow_tree;
    assert!(
        tree.contains("EntryNotFound: Probing.hide refusal"),
        "{tree}"
    );
    assert!(!tree.contains("EntryNotFound: generated"), "{tree}");
}

#[test]
fn opaque_computations_can_forward_any_matching_input() {
    let result = check(
        r#"computation choose(left: Probing.Entry, right: Probing.Entry) : (chosen: Probing.Entry)

request link(left: Probing.Entry, right: Probing.Entry)
  chosen = choose(left, right)
  Pairing.pair(item: chosen)
  answer ()
"#,
    );
    assert_eq!(
        notes(&result),
        [
            "left reaches Pairing.pair (item) without a test of Probing.Entries [1:5:3]",
            "right reaches Pairing.pair (item) without a test of Probing.Entries [1:5:3]",
        ]
    );
}

#[test]
fn a_present_lookup_proves_the_argument_until_a_write_expires_it() {
    let result = check(
        r#"request present(entry: Probing.Entry)
  row = Probing.entry(entry) otherwise none
  if exists row
    check Probing.isKnown(entry) otherwise Unknown
  Probing.add(email: none)
  if exists row
    check Probing.isKnown(entry) otherwise Unknown
  answer ()
"#,
    );
    assert_eq!(conditions(&result), [7]);
}

#[test]
fn a_predicate_view_can_prove_membership_for_a_later_query() {
    let result = check(
        r#"view known(entry: Probing.Entry)
  entry in Probing.Entries

request guarded(entry: Probing.Entry)
  check known(entry) otherwise Missing
  check Probing.isKnown(entry) otherwise Unknown
  answer ()
"#,
    );
    assert!(result.diagnostics.is_empty(), "{:#?}", result.diagnostics);
    assert!(
        !result
            .composition
            .unwrap()
            .flow_tree
            .contains("EntryNotFound")
    );
}
