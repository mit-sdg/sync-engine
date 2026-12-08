use std::{fs, path::Path, process::Command};

fn expected(path: &Path, actual: &str) {
    if std::env::var_os("UPDATE_EXPECTED").is_some() {
        fs::write(path, actual).unwrap();
    } else {
        assert_eq!(
            actual,
            fs::read_to_string(path).unwrap(),
            "{}",
            path.display()
        );
    }
}

#[test]
fn the_example_app_and_flow_tree_match_the_snapshots() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let directory = fixtures.join("compositions/examples/blog");
    let rust = codegen::app_file(
        &fixtures.join("concepts/examples"),
        &fixtures.join("apps/examples/Blog.app"),
        &directory,
        |_| {},
    )
    .unwrap();
    expected(&directory.join("app.rs.expected"), &rust);

    let output = Command::new(env!("CARGO_BIN_EXE_codegen"))
        .arg("flow-tree")
        .arg(&directory)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    expected(
        &directory.join("flow-tree.txt"),
        &String::from_utf8(output.stdout).unwrap(),
    );
}

#[test]
fn generated_after_runs_use_the_engine_queue() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let source = codegen::app_file(
        &fixtures.join("concepts/examples"),
        &fixtures.join("apps/examples/Blog.app"),
        &fixtures.join("compositions/examples/blog"),
        |_| {},
    )
    .unwrap();
    assert!(source.contains("self.after.drain_with("));
    assert!(source.contains("self.after.pending(&self.store)"));
    assert!(!source.contains("let archived ="));
}

#[test]
fn an_app_without_an_after_queue_preserves_literal_text() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let rust = codegen::app_file(
        &fixtures.join("concepts/examples"),
        &fixtures.join("apps/examples/Blog.app"),
        &fixtures.join("compositions/examples/blog-no-after"),
        |_| {},
    )
    .unwrap();
    assert!(rust.contains(r#""before, after: &self.after""#));
    assert!(!rust.contains("struct AfterQueue"));
}

#[test]
fn a_request_declaration_connects_its_typed_method_to_the_registry() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let rust = codegen::app_file(
        &fixtures.join("concepts/examples"),
        &fixtures.join("apps/examples/Blog.app"),
        &fixtures.join("compositions/examples/blog"),
        |_| {},
    )
    .unwrap();
    assert!(rust.contains("pub fn end(&self, now: u64, seed: u64, input: EndInput)"));
    assert_eq!(rust.matches("fn request_end(").count(), 1);
    assert!(
        rust.contains(
            "app.run_read_request(now, seed, input, request_end, runtime::encode_answer)"
        )
    );
}

#[test]
fn recent_posts_streams_input_rows_and_moves_its_own_fields() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let rust = codegen::app_file(
        &fixtures.join("concepts/examples"),
        &fixtures.join("apps/examples/Blog.app"),
        &fixtures.join("compositions/examples/blog"),
        |_| {},
    )
    .unwrap();
    let (_, rest) = rust.split_once("fn view_recent_posts(").unwrap();
    let (view, _) = rest.split_once("\n    }").unwrap();
    assert!(view.contains(".into_iter()"));
    assert!(!view.contains(".collect::<Vec<_>>()"));
    assert!(!view.contains("owned(&details)") && !view.contains("(details).clone()"));
    assert!(view.contains("view_categories_for("));
    assert!(!view.contains("CategoryRow {"));
    assert!(rust.contains("Result<Vec<TopicPageRow>, NotFound>"));
    assert!(rust.contains("siblings.run(flow,"));
    let (_, rest) = rust.split_once("fn posting_call_create(").unwrap();
    let (create, _) = rest.split_once("\n    }").unwrap();
    assert!(create.contains("AfterRun::AfterZZContinues { body }"));
    assert!(rust.contains(
        "::engine::Request::write(\n                    \"register\",\n                    \"register\""
    ));
    assert!(!rust.contains("#[allow(unused_variables)]"));
}

#[test]
fn a_computation_with_an_identity_input_receives_the_app_wire_context() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let rust = codegen::app_file(
        &fixtures.join("concepts/examples"),
        &fixtures.join("apps/examples/Blog.app"),
        &fixtures.join("compositions/examples/blog-no-after"),
        |_| {},
    )
    .unwrap();
    assert!(rust.contains("fn post_link(&self, wire: &WireCx, post: PostingPostId) -> String;"));
    assert!(rust.contains("Computations::post_link(&cx.concepts.computing, cx.wire,"));
}
