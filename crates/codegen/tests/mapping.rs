use concept::Severity;

fn generate(source: &str) -> String {
    let reading = concept::read(source);
    assert!(
        reading
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != Severity::Error),
        "{:?}",
        reading.diagnostics
    );
    codegen::generate(&reading.schema.unwrap())
}

#[test]
fn only_the_field_that_defines_stages_uses_the_stage_enum() {
    let rust = generate(
        r#"concept Publishing

purpose
  Track publication.

principle
  A draft can be published.

state
  a set of Posts with
    a prior Status
    a workflow Status that is Draft or Published
  a set of Published Posts with
    a publishedAt Time

actions
  act ()
"#,
    );
    assert!(rust.contains(r#"prior: Status => required("prior"),"#));
    assert!(rust.contains(r#"workflow: PostStatus => required("workflow"),"#));
}

#[test]
fn rust_names_handle_keywords_and_snake_case_collisions() {
    let rust = generate(
        r#"concept Type [Self]

purpose
  Test Rust names.

principle
  Nothing happens.

state
  a set of Posts with
    a Self
    a type Time
    an abstract Time
    a final Time
    an override Time
    a nəşrVaxtı Time
    a nəşr_vaxtı Time
    a aͺCode Time

actions
  act ()
"#,
    );
    for line in [
        "::engine::wire_identity!(pub _Self);",
        "_self: _Self => required(",
        "r#type: values::Time => required(",
        "r#abstract: values::Time => required(",
        "r#final: values::Time => required(",
        "r#override: values::Time => required(",
        "nəşr_vaxtı: values::Time => required(",
        "nəşr_vaxtı_field: values::Time => required(",
        "_37a_",
    ] {
        assert!(rust.contains(line), "missing {line:?} in {rust}");
    }
}

#[test]
fn plain_locals_do_not_capture_state_handles_or_stage_fields() {
    let rust = generate(
        r#"concept PlainNames [Output]

purpose
  Test generated local names.

principle
  Select outputs and complete tasks.

state
  a set of Outputs
  a set of Picked Outputs
  an optional Members_0
  an optional Store
  a set of Row (Entry) with
    an optional Code
  a set of Done Row with
    a value Code
    unique code and value
  a set of Tasks with
    a Status that is Done or Todo
  a set of Done Tasks with
    an optional facts Entry
    an edit seq of Code

actions
  act ()
"#,
    );
    for line in [
        "pub fn new(store: &mut engine::Store)",
        "store: store_field,",
        "members_0: members_0_field,",
        "::subset(store, members_0,",
        "move |row, flow, id, facts|",
        "let base = row_field.get(flow, id);",
        "engine::KeyPart::new(&row.value)",
        "TaskStatus::Done { facts: field_",
        "{ edit: field, .. }",
    ] {
        assert!(rust.contains(line), "missing {line:?} in {rust}");
    }
    assert!(!rust.contains("__"), "{rust}");
}

#[test]
fn initial_contains_only_required_singletons_with_required_values() {
    let rust = generate(
        r#"concept Setup

purpose
  Keep configuration.

principle
  Empty defaults need no input.

state
  a Limits with
    a Code
  a Defaults with
    an optional Code
    a set of Codes
  a Initial with
    a Code
  an optional Override with
    a Code

actions
  act ()
"#,
    );
    assert!(
        rust.contains("pub struct Initial {\npub limits: Limits,\npub initial: InitialType,\n}"),
        "{rust}"
    );
    assert!(rust.contains("let initial_field = engine::Required::<InitialType>::new"));
    assert!(rust.contains("initial.initial"));
    assert!(rust.contains("pub fn get(&self) -> DefaultsView<'_>"));
}

#[test]
fn signatures_use_checked_parts_and_keep_state_names() {
    let rust = generate(
        r#"concept Signatures [Actor]

purpose
  Test generated signatures.

principle
  An actor can move a post.

state
  a set of Posts with
    a Status that is Draft or Published
    an id Stamp
  a set of Tokens
  a MoveOutput with
    a Status
  a SearchRow with
    a Status

actions
  move (tx: Actor, type: optional Status, posts: seq of Post) : (post: Post, notedAt: Stamp)
    Moves a post.
    More prose is not a doc comment.
    refuses NotReady when the post is not ready
    refuses NotFound
  list_options () : (chosen: set of Actor, Status)

queries
  search () : many (Post, notedAt: Stamp)
    Finds posts.
  exact () : (status: optional Status)
  maybe () : optional (status: optional Status)
  all () : many (Post)
  inspect (Post, Token, actor: optional Actor, posts: set of Post) : (Status)
"#,
    );
    for line in [
        "use super::values;",
        "pub struct MoveOutput {",
        "pub struct MoveOutputType {",
        "pub struct ListOptionsOutput {",
        "post: PostId => required(",
        "noted_at: values::Stamp => required(",
        "chosen: ::std::vec::Vec<Actor> => required_set(",
        "pub enum MoveRefusal {\n/// the post is not ready\nNotReady,\nNotFound,",
        "/// Moves a post.\nfn r#move(&self, tx_field: &mut Tx<'_>, tx: Actor, r#type: ::std::option::Option<Status>, posts: ::std::vec::Vec<PostId>) -> Result<MoveOutputType, MoveRefusal>;",
        "pub struct SearchRow {",
        "pub struct SearchRowType {",
        "/// Finds posts.\nfn search(&self, tx: &ReadTx<'_>) -> ::std::vec::Vec<SearchRowType>;",
        "fn exact(&self, tx: &ReadTx<'_>) -> ::std::option::Option<Status>;",
        "fn maybe(&self, tx: &ReadTx<'_>) -> ::std::option::Option<::std::option::Option<Status>>;",
        "fn all(&self, tx: &ReadTx<'_>) -> ::std::vec::Vec<PostId>;",
        "fn inspect(&self, tx: &ReadTx<'_>, post: PostView<'_>, token: TokenView<'_>, actor: ::std::option::Option<Actor>, posts: ::std::vec::Vec<PostId>) -> Status;",
        "pub fn id(&self) -> PostId",
        "pub fn id_field(&self) -> &'a values::Stamp",
        "pub fn id(&self) -> TokenId",
    ] {
        assert!(rust.contains(line), "missing {line:?} in {rust}");
    }
    assert!(!rust.contains("More prose"));
}
