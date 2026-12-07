// Keep enqueue's delivery fields in the generated signature.
#![allow(clippy::too_many_arguments)]

pub mod values;

include!(concat!(env!("OUT_DIR"), "/mailing.rs"));

use values::{Html, Recipient, Subject, Text, Time};

/// An outbox of rendered email.
pub struct Mailing;

impl Actions for Mailing {
    fn normalize_recipient(
        &self,
        _tx: &mut Tx<'_>,
        recipient: Recipient,
    ) -> Result<Recipient, NormalizeRecipientRefusal> {
        normalize(recipient).ok_or(NormalizeRecipientRefusal::MailRecipientInvalid)
    }

    fn enqueue(
        &self,
        tx: &mut Tx<'_>,
        key: Key,
        recipient: Recipient,
        subject: Subject,
        text: Text,
        html: Html,
        at: Time,
    ) -> Result<MessageId, EnqueueRefusal> {
        let recipient = normalize(recipient).ok_or(EnqueueRefusal::MailRecipientInvalid)?;
        let mut messages = tx.messages();
        if let Some(id) = messages.find_by_key(&key) {
            messages.set_recipient(id, recipient);
            messages.set_subject(id, subject);
            messages.set_text(id, text);
            messages.set_html(id, html);
            messages.set_created_at(id, at);
            messages.set_sent_at(id, None);
            Ok(id)
        } else {
            Ok(messages.add(Message {
                key,
                recipient,
                subject,
                text,
                html,
                created_at: at,
                sent_at: None,
            }))
        }
    }

    fn mark_sent(&self, tx: &mut Tx<'_>, message: MessageId, at: Time) -> MessageId {
        tx.messages().set_sent_at(message, Some(at));
        message
    }
}

impl Queries for Mailing {
    fn get_pending(&self, tx: &ReadTx<'_>) -> Vec<GetPendingRow> {
        let messages = tx.messages();
        let mut pending: Vec<_> = messages
            .iter()
            .filter_map(|message| {
                let row = messages.get(message)?;
                row.sent_at().is_none().then(|| GetPendingRow {
                    message,
                    key: *row.key(),
                    recipient: row.recipient().clone(),
                    subject: row.subject().clone(),
                    text: row.text().clone(),
                    html: row.html().clone(),
                    created_at: *row.created_at(),
                })
            })
            .collect();
        pending.sort_by_key(|row| row.created_at);
        pending
    }

    fn get_status(&self, tx: &ReadTx<'_>, message: MessageId) -> Option<Option<Time>> {
        tx.messages().get(message).map(|row| *row.sent_at())
    }
}

fn normalize(recipient: Recipient) -> Option<Recipient> {
    let address = recipient.0.trim_matches(mail_whitespace).to_lowercase();
    let (local, domain) = address.split_once('@')?;
    if local.is_empty()
        || domain.is_empty()
        || domain.contains('@')
        || address.chars().any(mail_whitespace)
    {
        return None;
    }
    Some(Recipient(address))
}

fn mail_whitespace(ch: char) -> bool {
    // Match Commons' JavaScript trim and email pattern.
    ch == '\u{feff}' || (ch != '\u{0085}' && ch.is_whitespace())
}
