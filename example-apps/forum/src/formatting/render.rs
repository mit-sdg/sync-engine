use std::sync::LazyLock;

use ammonia::{Builder, UrlRelative};
use pulldown_cmark::{
    CowStr, Event, LinkType, Options, Parser, Tag, TagEnd, TextMergeStream, html,
};

// Commons calls sanitize-html 2.17.6 with its default policy.
const ALLOWED_TAGS: &str = "\
    address article aside footer header h1 h2 h3 h4 h5 h6 hgroup main nav section
    blockquote dd div dl dt figcaption figure hr li menu ol p pre ul
    a abbr b bdi bdo br cite code data dfn em i kbd mark q rb rp rt rtc ruby
    s samp small span strong sub sup time u var wbr
    caption col colgroup table tbody td tfoot th thead tr";

static SANITIZER: LazyLock<Builder<'static>> = LazyLock::new(|| {
    let mut builder = Builder::new();
    builder
        .tags(ALLOWED_TAGS.split_ascii_whitespace().collect())
        // The default policy lists attributes for img but does not allow the tag.
        .tag_attributes([("a", ["href", "name", "target"].into())].into())
        .generic_attributes(Default::default())
        .clean_content_tags(["script", "style", "textarea", "option", "xmp"].into())
        .url_schemes(["http", "https", "ftp", "mailto", "tel"].into())
        .url_relative(UrlRelative::PassThrough)
        .link_rel(None)
        .strip_comments(true)
        .attribute_filter(|_, _, value| (!value.is_empty()).then_some(value.into()));
    builder
});

pub(super) fn html(source: &str) -> String {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let markdown = Parser::new_ext(source, options);
    let mut events = Vec::new();
    let mut unlinked_depth = 0;
    for event in TextMergeStream::new(markdown) {
        match event {
            Event::Start(Tag::Link { .. } | Tag::Image { .. } | Tag::CodeBlock(_)) => {
                unlinked_depth += 1;
            }
            Event::End(TagEnd::Link | TagEnd::Image | TagEnd::CodeBlock) => unlinked_depth -= 1,
            Event::Text(text) if unlinked_depth == 0 => {
                link_mentions(&mut events, text);
                continue;
            }
            _ => {}
        }
        events.push(event);
    }
    let mut rendered = String::new();
    html::push_html(&mut rendered, events.into_iter());
    SANITIZER.clean(&rendered).to_string()
}

fn link_mentions<'a>(events: &mut Vec<Event<'a>>, text: CowStr<'a>) {
    let mut end = 0;
    for (at, _) in text.match_indices('@') {
        if at > 0 && handle_byte(text.as_bytes()[at - 1]) {
            continue;
        }
        let tail = &text[at + 1..];
        let length = tail.bytes().take_while(|&byte| handle_byte(byte)).count();
        if length == 0 {
            continue;
        }
        if end < at {
            events.push(Event::Text(text[end..at].to_owned().into()));
        }
        end = at + 1 + length;
        events.push(Event::Start(Tag::Link {
            link_type: LinkType::Inline,
            dest_url: format!("/u/{}", &tail[..length]).into(),
            title: "".into(),
            id: "".into(),
        }));
        events.push(Event::Text(text[at..end].to_owned().into()));
        events.push(Event::End(TagEnd::Link));
    }
    if end == 0 {
        events.push(Event::Text(text));
    } else if end < text.len() {
        events.push(Event::Text(text[end..].to_owned().into()));
    }
}

fn handle_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}
