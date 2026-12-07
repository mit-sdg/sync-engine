use engine::Store;
use forum::formatting::{Actions, Formatting, Queries, State, Target, values::Source};

use super::{outside, run};

#[test]
fn setting_source_keeps_escaped_html_and_replaces_it_on_repeat() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [target] = outside(&mut store).map(Target::bind);
    run(&mut store, 0, |flow| {
        let first = Source("2 < 3 & 4 > 1".into());
        let output = Formatting.set_source(&mut state.tx(flow).unwrap(), target, first.clone());
        assert_eq!(output.target, target);
        assert_eq!(output.rendered.0, "<p>2 &lt; 3 &amp; 4 &gt; 1</p>\n");
        let read = state.read_tx(flow).unwrap();
        assert_eq!(
            Formatting.get_rendered(&read, target),
            Some(output.rendered)
        );
        assert_eq!(read.targets().get(target).unwrap().source(), &first);
    });
    run(&mut store, 0, |flow| {
        let second = Source("second draft".into());
        Formatting.set_source(&mut state.tx(flow).unwrap(), target, second.clone());
        let read = state.read_tx(flow).unwrap();
        assert_eq!(
            Formatting.get_rendered(&read, target).unwrap().0,
            "<p>second draft</p>\n"
        );
        assert_eq!(read.targets().get(target).unwrap().source(), &second);
    });
}

#[test]
fn clear_removes_the_formatting_and_is_idempotent() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [target] = outside(&mut store).map(Target::bind);
    run(&mut store, 0, |flow| {
        Formatting.set_source(&mut state.tx(flow).unwrap(), target, Source("draft".into()));
        for _ in 0..2 {
            assert_eq!(
                Formatting.clear(&mut state.tx(flow).unwrap(), target),
                target
            );
            assert!(
                Formatting
                    .get_rendered(&state.read_tx(flow).unwrap(), target)
                    .is_none()
            );
        }
    });
}

#[test]
fn rendering_links_standalone_mentions_but_not_code_and_escapes_raw_html() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [target] = outside(&mut store).map(Target::bind);
    let source =
        "thanks @noah_2, email x@noah, `@inline`\n\n```\n@code & <x>\n```\n\n<img src=x onerror=y>";
    const EXPECTED: &str = concat!(
        "<p>thanks <a href=\"/u/noah_2\">@noah_2</a>, email x@noah, <code>@inline</code></p>\n",
        "<pre><code>@code &amp; &lt;x&gt;\n</code></pre>\n",
        "<p>&lt;img src=x onerror=y&gt;</p>\n",
    );
    run(&mut store, 0, |flow| {
        let output =
            Formatting.set_source(&mut state.tx(flow).unwrap(), target, Source(source.into()));
        assert_eq!(output.rendered.0, EXPECTED);
    });
}
