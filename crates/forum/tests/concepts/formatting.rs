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
fn rendering_links_standalone_mentions_but_not_code_and_removes_disallowed_html() {
    let source =
        "thanks @noah_2, email x@noah, `@inline`\n\n```\n@code & <x>\n```\n\n<img src=x onerror=y>";
    assert_eq!(
        rendered(source),
        concat!(
            "<p>thanks <a href=\"/u/noah_2\">@noah_2</a>, email x@noah, <code>@inline</code></p>\n",
            "<pre><code>@code &amp; &lt;x&gt;\n</code></pre>\n",
        ),
    );
}

#[test]
fn rendering_supports_headings_lists_and_emphasis() {
    assert_eq!(
        rendered("# Heading\n\n- *one*\n- **two**\n\n3. three\n4. four"),
        concat!(
            "<h1>Heading</h1>\n",
            "<ul>\n<li><em>one</em></li>\n<li><strong>two</strong></li>\n</ul>\n",
            "<ol>\n<li>three</li>\n<li>four</li>\n</ol>\n",
        ),
    );
}

#[test]
fn rendering_escapes_inline_fenced_and_indented_code() {
    assert_eq!(
        rendered("`` `@inline` ``\n\n~~~html\n<b>@fenced</b>\n~~~\n\n    @indented & <x>\n"),
        concat!(
            "<p><code>`@inline`</code></p>\n",
            "<pre><code>&lt;b&gt;@fenced&lt;/b&gt;\n</code></pre>\n",
            "<pre><code>@indented &amp; &lt;x&gt;\n</code></pre>\n",
        ),
    );
}

#[test]
fn rendering_keeps_allowed_links_without_rewriting_destinations() {
    for href in [
        "http://example.org",
        "https://example.org/@noah",
        "ftp://example.org",
        "mailto:a@example.org",
        "tel:123",
        "//example.org",
        "/forum",
        "./topic",
        "#section",
    ] {
        assert_eq!(
            rendered(&format!("[@label]({href} \"title\")")),
            format!("<p><a href=\"{href}\">@label</a></p>\n"),
        );
    }
    assert_eq!(
        rendered(
            r##"<a name="jump" target="_blank" href="#top" title="drop" rel="drop">jump</a>"##
        ),
        "<p><a name=\"jump\" target=\"_blank\" href=\"#top\">jump</a></p>\n",
    );
}

#[test]
fn rendering_removes_unsafe_links_and_html_but_keeps_allowed_markup() {
    assert_eq!(
        rendered(concat!(
            "<script>hidden script</script>\n<style>hidden style</style>\n",
            "<textarea>hidden text</textarea>\n<option>hidden option</option>\n<xmp>hidden raw</xmp>\n",
            "<div onclick=\"drop\" title=\"drop\">Keep <b>this</b>.",
            "<img src=x onerror=y><!-- hidden comment --></div>\n\n",
            "[script](javascript:unsafe) <a href=\"data:text/plain,no\">data</a> ",
            "<a href=\"bitcoin:wallet\">bitcoin</a> <a href=\"\">empty</a>",
        )),
        "\n\n\n\n\n<div>Keep <b>this</b>.</div>\n<p><a>script</a> <a>data</a> <a>bitcoin</a> <a>empty</a></p>\n",
    );
}

#[test]
fn rendering_parses_gfm_tables_strikethrough_and_tasks_before_sanitizing() {
    assert_eq!(
        rendered("| Header |\n| :----- |\n| ~~Old~~ |\n\n- [x] done\n- [ ] todo"),
        concat!(
            "<table><thead><tr><th>Header</th></tr></thead><tbody>\n",
            "<tr><td>Old</td></tr>\n</tbody></table>\n",
            "<ul>\n<li>\ndone</li>\n<li>\ntodo</li>\n</ul>\n",
        ),
    );
}

fn rendered(source: &str) -> String {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [target] = outside(&mut store).map(Target::bind);
    run(&mut store, 0, |flow| {
        Formatting
            .set_source(&mut state.tx(flow).unwrap(), target, Source(source.into()))
            .rendered
            .0
    })
}
