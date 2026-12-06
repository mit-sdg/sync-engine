//! Each SSF line form.

mod common;

use common::{FIRST_STATE_LINE, read_state, with_state};
use spec::Kind;
use spec::written::{
    Classification, Collection, Count, Declaration, Field, FieldKind, Member, Name, TopLevel,
};

fn texts(names: &[Name]) -> Vec<&str> {
    names.iter().map(|name| name.text.as_str()).collect()
}

fn declarations(state: &[TopLevel]) -> Vec<&Declaration> {
    state
        .iter()
        .filter_map(|top| match top {
            TopLevel::Declaration(declaration) => Some(declaration),
            _ => None,
        })
        .collect()
}

fn fields(declaration: &Declaration) -> Vec<&Field> {
    declaration
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Field(field) => Some(field),
            _ => None,
        })
        .collect()
}

fn classification(declaration: &Declaration) -> &Classification {
    declaration
        .members
        .iter()
        .find_map(|member| match member {
            Member::Classification(classification) => Some(classification),
            _ => None,
        })
        .expect("a classification")
}

#[test]
fn a_declaration_is_a_count_and_a_name() {
    let (state, kinds) = read_state(&[
        "a set of Items with",
        "  a Title",
        "a seq of Reviews with",
        "  a Rating",
        "an optional Featured Item",
        "a Limits with",
        "  a sessionLifetime Duration",
        "a set of Categories (Category) with",
        "  a unique Name",
    ]);
    assert_eq!(kinds, vec![]);
    let declarations = declarations(&state);
    let counts: Vec<Count> = declarations
        .iter()
        .map(|declaration| declaration.count)
        .collect();
    assert_eq!(
        counts,
        vec![
            Count::Set,
            Count::Seq,
            Count::Optional,
            Count::One,
            Count::Set
        ]
    );
    assert_eq!(texts(&declarations[2].words), vec!["Featured", "Item"]);
    assert_eq!(
        declarations[4]
            .singular
            .as_ref()
            .map(|name| name.text.as_str()),
        Some("Category")
    );
}

#[test]
fn a_field_names_its_type_and_may_name_itself() {
    let (state, kinds) = read_state(&[
        "a set of Accounts with",
        "  a Title",
        "  a publishedAt Time",
        "  an optional unique Phone",
        "  a sponsor Verified User",
        "a set of Users",
        "a set of Verified Users",
    ]);
    assert_eq!(kinds, vec![]);
    let fields = fields(declarations(&state)[0]);
    assert!(fields[0].name.is_none());
    assert_eq!(
        fields[1].name.as_ref().map(|name| name.text.as_str()),
        Some("publishedAt")
    );
    assert!(fields[2].optional && fields[2].unique);
    assert_eq!(
        fields[3].name.as_ref().map(|name| name.text.as_str()),
        Some("sponsor")
    );
    let FieldKind::Value { words } = &fields[3].kind else {
        panic!("expected a value field")
    };
    assert_eq!(texts(words), vec!["Verified", "User"]);
}

#[test]
fn a_collection_field_is_a_set_or_seq_and_may_have_fields() {
    let (state, kinds) = read_state(&[
        "a set of Wholes with",
        "  a set of Tags",
        "  an items seq of Item",
        "  a set of Parts with",
        "    an Amount",
    ]);
    assert_eq!(kinds, vec![]);
    let fields = fields(declarations(&state)[0]);
    let collections: Vec<Collection> = fields
        .iter()
        .filter_map(|field| match &field.kind {
            FieldKind::Collection { collection, .. } => Some(*collection),
            FieldKind::Value { .. } => None,
        })
        .collect();
    assert_eq!(
        collections,
        vec![Collection::Set, Collection::Seq, Collection::Set]
    );
    assert!(fields[2].with);
    assert_eq!(fields[2].members.len(), 1);
}

#[test]
fn a_classification_lists_its_values() {
    let (state, kinds) = read_state(&[
        "a set of Items with",
        "  a Status is Draft, Published, or Archived",
        "a set of Shares with",
        "  a Kind is Direct or Group",
        "a set of Reports with",
        "  an optional workflow Outcome is Upheld or Dismissed",
    ]);
    assert_eq!(kinds, vec![]);
    let declarations = declarations(&state);
    assert_eq!(
        texts(&classification(declarations[0]).values),
        vec!["Draft", "Published", "Archived"]
    );
    assert_eq!(
        texts(&classification(declarations[1]).values),
        vec!["Direct", "Group"]
    );
    let outcome = classification(declarations[2]);
    assert!(outcome.optional);
    assert_eq!(
        outcome.name.as_ref().map(|name| name.text.as_str()),
        Some("workflow")
    );
}

#[test]
fn a_classification_can_wrap_after_is_or_a_comma() {
    let (state, kinds) = read_state(&[
        "a set of Submissions with",
        "  a Stage is",
        "    Draft, Submitted, InReview,",
        "    Returned, or Accepted",
    ]);
    assert_eq!(kinds, vec![]);
    let values = &classification(declarations(&state)[0]).values;
    assert_eq!(
        texts(values),
        vec!["Draft", "Submitted", "InReview", "Returned", "Accepted"]
    );
}

#[test]
fn a_unique_line_lists_fields() {
    let (state, kinds) = read_state(&[
        "a set of Reactions with",
        "  a Person",
        "  a Target",
        "  a Kind is Like or Laugh",
        "  unique person and target",
        "  unique person, target, and kind",
        "  unique person, target and kind",
    ]);
    assert_eq!(kinds, vec![]);
    let lists: Vec<Vec<&str>> = declarations(&state)[0]
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Unique(unique) => Some(texts(&unique.fields)),
            _ => None,
        })
        .collect();
    assert_eq!(lists[0], vec!["person", "target"]);
    assert_eq!(lists[1], vec!["person", "target", "kind"]);
    assert_eq!(lists[2], vec!["person", "target", "kind"]);
}

#[test]
fn containment_and_rule_lines_sit_at_the_top_level() {
    let (state, kinds) = read_state(&[
        "a set of Trusted Users",
        "a Trusted User is Verified",
        "Rule: a list holds at most 100 items",
        "a set of Users",
        "a set of Verified Users",
    ]);
    assert_eq!(kinds, vec![]);
    let TopLevel::Containment(containment) = &state[1] else {
        panic!("expected containment")
    };
    assert_eq!(texts(&containment.subject), vec!["Trusted", "User"]);
    assert_eq!(containment.target.text, "Verified");
    let TopLevel::Rule(rule) = &state[2] else {
        panic!("expected a rule line")
    };
    assert_eq!(rule.text, "a list holds at most 100 items");
}

#[test]
fn names_may_be_in_any_cased_script() {
    let (_, kinds) = read_state(&[
        "a set of Kitablar (Kitab) with",
        "  a Başlıq",
        "  a müəllif Müəllif",
    ]);
    assert_eq!(kinds, vec![]);
}

#[test]
fn columns_count_characters_not_bytes() {
    let (state, _) = read_state(&["a set of Başlıqlar (Başlıq) with", "  a Mətn"]);
    let singular = declarations(&state)[0]
        .singular
        .clone()
        .expect("a singular");
    // "a set of Başlıqlar (" is 20 characters (24 bytes), after two spaces of indentation.
    assert_eq!(singular.at.line, FIRST_STATE_LINE);
    assert_eq!(singular.at.column, 23);
}

#[test]
fn a_block_needs_with_and_with_needs_a_block() {
    let (_, kinds) = read_state(&["a set of Items", "  a Title"]);
    assert_eq!(kinds, vec![Kind::MissingWith]);
    let (_, kinds) = read_state(&["a set of Items with"]);
    assert_eq!(kinds, vec![Kind::EmptyWith]);
}

#[test]
fn nothing_is_indented_under_a_classification_or_rule_line() {
    let (_, kinds) = read_state(&[
        "a set of Shares with",
        "  a Kind is Direct or Group",
        "    a Person",
    ]);
    assert_eq!(kinds, vec![Kind::UnexpectedIndent]);
}

#[test]
fn a_near_miss_keyword_gets_a_suggestion() {
    let reading = spec::read(&with_state(&["a set of Items wiht", "  a Title"]));
    let hint = reading.diagnostics[0].hint.clone().unwrap_or_default();
    assert_eq!(reading.diagnostics[0].kind, Kind::UnrecognizedLine);
    assert!(hint.contains("`with`"), "hint was: {hint}");

    let reading = spec::read(&with_state(&["a set of Items with", "  a sett of Tags"]));
    let hint = reading.diagnostics[0].hint.clone().unwrap_or_default();
    assert!(hint.contains("`set`"), "hint was: {hint}");
}

#[test]
fn a_classification_at_the_top_level_says_where_it_goes() {
    let reading = spec::read(&with_state(&["a Status is Draft, Published, or Archived"]));
    let hint = reading.diagnostics[0].hint.clone().unwrap_or_default();
    assert!(hint.contains("inside a set"), "hint was: {hint}");
}

#[test]
fn two_unrelated_mistakes_give_two_messages() {
    let reading = spec::read(&with_state(&[
        "a set of Items with",
        "  a Title !",
        "a set of Tags with",
        "  a sett of Tags",
    ]));
    let lines: Vec<usize> = reading
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.at.line)
        .collect();
    assert_eq!(lines, vec![FIRST_STATE_LINE + 1, FIRST_STATE_LINE + 3]);
}
