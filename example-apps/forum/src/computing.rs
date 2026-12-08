use crate::{
    authenticating::values::{Email, Password, PasswordVerifier, Username},
    formatting::values::Source,
    mailing::values::{Html, Recipient},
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

    fn notification_mail_text(
        &self,
        _: &engine::wire::WireCx,
        _: crate::generated::NotifyingNotificationId,
    ) -> String {
        format!(
            "You have a new Commons notification. Sign in to view it.\n\n{}/notifications",
            self.public_origin
        )
    }

    fn notification_mail_html(
        &self,
        _: &engine::wire::WireCx,
        _: crate::generated::NotifyingNotificationId,
    ) -> Html {
        let origin = self
            .public_origin
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&#39;");
        Html(format!(
            "<p>You have a new Commons notification. Sign in to view it.</p><p><a href=\"{origin}/notifications\">View notifications</a></p>"
        ))
    }

    fn linked_posts(
        &self,
        wire: &engine::wire::WireCx,
        content: Content,
    ) -> Vec<crate::generated::PostingPostId> {
        references(&content.0)
            .filter_map(|text| decode_identity(wire, text))
            .collect()
    }

    fn user_reference(
        &self,
        wire: &engine::wire::WireCx,
        reference: crate::authenticating::values::Ref,
    ) -> Vec<crate::generated::AuthenticatingUserId> {
        decode_identity(wire, &reference.0).into_iter().collect()
    }

    fn role_reference(
        &self,
        wire: &engine::wire::WireCx,
        reference: crate::roling::values::Name,
    ) -> Vec<crate::generated::RolingRoleId> {
        decode_identity(wire, &reference.0).into_iter().collect()
    }

    fn formatting_source(&self, content: Content) -> Source {
        Source(content.0)
    }
}

impl crate::generated::CodeViews for Computing {}

fn decode_identity<T: engine::wire::Wire>(wire: &engine::wire::WireCx, text: &str) -> Option<T> {
    T::decode(&engine::wire::Value::String(text.into()), wire).ok()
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
