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

    fn notification_mail_text(&self, _: crate::generated::NotifyingNotificationId) -> String {
        format!(
            "You have a new Commons notification. Sign in to view it.\n\n{}/notifications",
            self.public_origin
        )
    }

    fn notification_mail_html(&self, _: crate::generated::NotifyingNotificationId) -> Html {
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

    fn formatting_source(&self, content: Content) -> Source {
        Source(content.0)
    }
}

impl crate::generated::CodeViews for Computing {}
