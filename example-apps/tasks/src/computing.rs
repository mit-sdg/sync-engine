use crate::{
    generated::Computations,
    mailing::values::{Html, Recipient, Subject, Text},
    profiling::values::Email,
    tasking::values::Title,
};

pub struct Computing;

impl Computations for Computing {
    fn mail_recipient(&self, email: Email) -> Recipient {
        Recipient(email.0)
    }

    fn reminder_subject(&self, title: Title) -> Subject {
        Subject(format!("Task due: {}", title.0))
    }

    fn reminder_text(&self, title: Title) -> Text {
        format!("Your task is due: {}", title.0)
    }

    fn reminder_html(&self, title: Title) -> Html {
        let mut html = String::from("<p>Your task is due: ");
        for character in title.0.chars() {
            match character {
                '&' => html.push_str("&amp;"),
                '<' => html.push_str("&lt;"),
                '>' => html.push_str("&gt;"),
                _ => html.push(character),
            }
        }
        html.push_str("</p>");
        Html(html)
    }
}

impl crate::generated::CodeViews for Computing {}
