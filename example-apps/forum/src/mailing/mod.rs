// Keep enqueue's delivery fields in the generated signature.
#![allow(clippy::too_many_arguments)]

pub mod values;

include!(concat!(env!("OUT_DIR"), "/mailing.rs"));

use values::{Count, FailureReason, Generation, Html, Recipient, Subject, Text, Time};

const LEASE_MILLIS: u64 = 60_000;
const RETRY_MILLIS: u64 = 60_000;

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
    ) -> Result<MessageId, EnqueueRefusal> {
        let at = tx.now();
        let recipient = normalize(recipient).ok_or(EnqueueRefusal::MailRecipientInvalid)?;
        let mut messages = tx.messages();
        if let Some(id) = messages.find_by_key(&key) {
            if let Some(row) = messages.get(id)
                && !matches!(row.stage(), MessageStage::Queued)
            {
                let generation = row
                    .generation()
                    .checked_add(1)
                    .ok_or(EnqueueRefusal::MailGenerationExhausted)?;
                messages.set_generation(id, generation);
                messages.set_attempts(id, Count(0));
                messages.set_stage(id, MessageStage::Queued);
            }
            messages.set_recipient(id, recipient);
            messages.set_subject(id, subject);
            messages.set_text(id, text);
            messages.set_html(id, html);
            messages.set_created_at(id, at);
            Ok(id)
        } else {
            Ok(messages.add(Message {
                key,
                recipient,
                subject,
                text,
                html,
                created_at: at,
                generation: 1,
                attempts: Count(0),
                stage: MessageStage::Queued,
            }))
        }
    }

    fn claim(&self, tx: &mut Tx<'_>, message: MessageId) -> Result<ClaimOutput, ClaimRefusal> {
        let now = tx.now();
        let mut messages = tx.messages();
        let row = messages.get(message).ok_or(ClaimRefusal::NotClaimable)?;
        if ready_at(row.stage()).is_none_or(|ready| now < ready) {
            return Err(ClaimRefusal::NotClaimable);
        }
        let attempts = row
            .attempts()
            .0
            .checked_add(1)
            .map(Count)
            .ok_or(ClaimRefusal::NotClaimable)?;
        let answer = ClaimOutput {
            generation: *row.generation(),
            attempts,
            recipient: row.recipient().clone(),
            subject: row.subject().clone(),
            text: row.text().clone(),
            html: row.html().clone(),
        };
        messages.set_attempts(message, attempts);
        messages.set_stage(message, MessageStage::Attempting { attempted_at: now });
        Ok(answer)
    }

    fn mark_sent(&self, tx: &mut Tx<'_>, message: MessageId, generation: Generation) {
        let now = tx.now();
        let mut messages = tx.messages();
        if messages.get(message).is_some_and(|row| {
            *row.generation() == generation
                && matches!(
                    row.stage(),
                    MessageStage::Attempting { .. } | MessageStage::Failed { .. }
                )
        }) {
            messages.set_stage(message, MessageStage::Sent { sent_at: now });
        }
    }

    fn mark_failed(
        &self,
        tx: &mut Tx<'_>,
        message: MessageId,
        generation: Generation,
        attempts: Count,
        reason: FailureReason,
    ) {
        let retry_at = Time(tx.now().0.saturating_add(RETRY_MILLIS));
        let mut messages = tx.messages();
        if messages.get(message).is_some_and(|row| {
            *row.generation() == generation
                && *row.attempts() == attempts
                && matches!(row.stage(), MessageStage::Attempting { .. })
        }) {
            messages.set_stage(message, MessageStage::Failed { reason, retry_at });
        }
    }
}

impl Queries for Mailing {
    fn get_pending(
        &self,
        tx: &ReadTx<'_>,
        limit: Count,
        after: Option<MessageId>,
    ) -> Vec<MessageId> {
        let messages = tx.messages();
        let cursor = match after {
            Some(id) => {
                let Some(row) = messages.get(id) else {
                    return Vec::new();
                };
                Some((*row.created_at(), engine::Ref::from(id)))
            }
            None => None,
        };
        let now = tx.now();
        let candidates = messages
            .queued()
            .chain(messages.attempting())
            .chain(messages.failed())
            .filter_map(|message| {
                let row = messages.get(message)?;
                let order = (*row.created_at(), engine::Ref::from(message));
                (row.attempts().0 < usize::MAX
                    && cursor.is_none_or(|after| order > after)
                    && ready_at(row.stage()).is_some_and(|at| at <= now))
                .then_some(order)
            });
        crate::earliest(limit.0, candidates)
            .into_iter()
            .map(|(_, identity)| MessageId::from_ref(identity))
            .collect()
    }

    fn next_attempt(&self, tx: &ReadTx<'_>) -> Option<Time> {
        let messages = tx.messages();
        messages
            .queued()
            .chain(messages.attempting())
            .chain(messages.failed())
            .filter_map(|message| {
                let row = messages.get(message)?;
                (row.attempts().0 < usize::MAX).then_some(())?;
                ready_at(row.stage())
            })
            .min()
    }

    fn get_status(&self, tx: &ReadTx<'_>, message: MessageId) -> Option<Option<Time>> {
        let messages = tx.messages();
        Some(match messages.get(message)?.stage() {
            MessageStage::Sent { sent_at } => Some(*sent_at),
            _ => None,
        })
    }
}

fn ready_at(stage: &MessageStage) -> Option<Time> {
    match stage {
        MessageStage::Queued => Some(Time(0)),
        MessageStage::Attempting { attempted_at } => {
            attempted_at.0.checked_add(LEASE_MILLIS).map(Time)
        }
        MessageStage::Failed { retry_at, .. } => (retry_at.0 < u64::MAX).then_some(*retry_at),
        MessageStage::Sent { .. } => None,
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
