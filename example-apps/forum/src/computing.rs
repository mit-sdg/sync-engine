use engine::wire::{Value, Wire, WireCx};

use crate::{
    authenticating::values::{Email, Password, PasswordVerifier, Username},
    formatting::values::Source,
    generated::{ConversingConversationId, PostingPostId},
    mailing::values::{Html, Recipient, Subject},
    notifying::values::Kind,
    posting::values::{Content, Handle},
};

/// Configuration and pure computations for the forum.
pub struct Computing {
    public_origin: String,
    setup_secret: Option<PasswordVerifier>,
}

impl Computing {
    pub fn new(public_origin: String, setup_secret: Option<PasswordVerifier>) -> Self {
        Self {
            public_origin,
            setup_secret,
        }
    }
}

impl crate::generated::Computations for Computing {
    fn setup_secret_matches(&self, secret: String) -> bool {
        Password(secret).matches(self.setup_secret.as_ref())
    }

    fn mail_recipient(&self, email: Email) -> Recipient {
        Recipient(email.0)
    }

    fn mention_handle(&self, username: Username) -> Handle {
        Handle(username.0)
    }

    fn mentioned_username(&self, handle: Handle) -> Username {
        Username(handle.0)
    }

    fn notification_discussion_title(&self, opening: Option<Content>) -> String {
        let Some(opening) = opening else {
            return "Discussion".into();
        };
        let line = opening
            .0
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty());
        let title = line
            .unwrap_or_default()
            .replace(['#', '>', '*', '_', '`'], "");
        if title.trim().is_empty() {
            return "(untitled)".into();
        }
        let title = title.replace(char::is_control, " ").replace('~', "");
        let title = title_link_labels(&title);
        let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
        if title.is_empty() {
            return "Discussion".into();
        }
        let mut length = 0;
        for (index, character) in title.char_indices() {
            length += character.len_utf16();
            if length > 159 {
                return format!("{}…", title[..index].trim_end());
            }
        }
        title
    }

    fn forum_notification_url(
        &self,
        wire: &WireCx,
        conversation: ConversingConversationId,
        post: PostingPostId,
    ) -> String {
        let origin = &self.public_origin;
        match (conversation.encode(wire), post.encode(wire)) {
            (Value::String(conversation), Value::String(post)) => {
                format!("{origin}/t/{conversation}#post-{post}")
            }
            _ => format!("{origin}/notifications"),
        }
    }

    fn notification_mail_subject(&self, kind: Kind, title: String) -> Subject {
        Subject(format!("{}: {title}", notification_event(&kind)))
    }

    fn notification_mail_text(&self, kind: Kind, title: String, url: String) -> String {
        format!(
            "{}.\n\nDiscussion: {title}\n\nSign in to view the details:\n{url}",
            notification_event(&kind)
        )
    }

    fn notification_mail_html(&self, kind: Kind, title: String, url: String) -> Html {
        let event = notification_event(&kind);
        let title = escape_html(&title);
        let url = escape_html(&url);
        Html(format!(
            "<p>{event}.</p><p>Discussion: <strong>{title}</strong></p><p><a href=\"{url}\">Sign in to view the details</a></p>"
        ))
    }

    fn linked_posts(
        &self,
        wire: &WireCx,
        content: Content,
    ) -> Vec<crate::generated::PostingPostId> {
        references(&content.0)
            .filter_map(|text| decode_identity(wire, text))
            .collect()
    }

    fn user_reference(
        &self,
        wire: &WireCx,
        reference: crate::authenticating::values::Ref,
    ) -> Vec<crate::generated::AuthenticatingUserId> {
        decode_identity(wire, &reference.0).into_iter().collect()
    }

    fn role_reference(
        &self,
        wire: &WireCx,
        reference: crate::roling::values::Name,
    ) -> Vec<crate::generated::RolingRoleId> {
        decode_identity(wire, &reference.0).into_iter().collect()
    }

    fn formatting_source(&self, content: Content) -> Source {
        Source(content.0)
    }
}

impl crate::generated::CodeViews for Computing {}

fn notification_event(kind: &Kind) -> &'static str {
    match kind.0.as_str() {
        "reply" => "New reply to your post",
        "followed_reply" => "New reply in a discussion you follow",
        "mention" => "You were mentioned in a discussion",
        "accepted" => "Your answer was accepted",
        _ => "New Commons notification",
    }
}

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn title_link_labels(mut line: &str) -> String {
    let mut title = String::new();
    let mut link_destination_can_end = true;
    while let Some((before, rest)) = line.split_once('[') {
        title.push_str(before);
        let Some((label, after)) = rest.split_once(']') else {
            title.push('[');
            line = rest;
            break;
        };
        if let Some(label) = label.strip_prefix('[').filter(|label| !label.is_empty())
            && let Some(rest) = after.strip_prefix(']')
        {
            title.push_str(label);
            line = rest;
            continue;
        }
        if link_destination_can_end
            && !label.is_empty()
            && let Some(destination) = after.strip_prefix('(')
        {
            if let Some((_, rest)) = destination.split_once(')') {
                title.push_str(label);
                line = rest;
                continue;
            }
            link_destination_can_end = false;
        }
        title.push('[');
        title.push_str(label);
        title.push(']');
        line = after;
    }
    title.push_str(line);
    title
}

fn decode_identity<T: Wire>(wire: &WireCx, text: &str) -> Option<T> {
    T::decode(&Value::String(text.into()), wire).ok()
}

fn references(mut text: &str) -> impl Iterator<Item = &str> {
    std::iter::from_fn(move || {
        loop {
            let (before, after) = text.split_once(']')?;
            text = after;
            if let Some((_, reference)) = before.split_once("[[")
                && !reference.is_empty()
                && let Some(rest) = after.strip_prefix(']')
            {
                text = rest;
                return Some(reference);
            }
        }
    })
}
