pub mod values;

include!(concat!(env!("OUT_DIR"), "/notifying.rs"));

use std::cmp::Reverse;

use engine::Ref;
use values::{Boolean, Count, Kind};

/// An inbox of notifications for each recipient.
pub struct Notifying;

impl Actions for Notifying {
    fn notify(
        &self,
        tx: &mut Tx<'_>,
        recipient: Person,
        kind: Kind,
        subject: Subject,
        link: Option<Link>,
    ) -> NotificationId {
        let at = tx.now();
        let id = tx.notifications().add(Notification {
            recipient,
            kind,
            subject,
            link,
            created_at: at,
        });
        tx.unread_notifications().add(id);
        id
    }

    fn mark_read(
        &self,
        tx: &mut Tx<'_>,
        notification: NotificationId,
        recipient: Person,
    ) -> Result<(), MarkReadRefusal> {
        if !belongs_to(tx, notification, recipient) {
            return Err(MarkReadRefusal::NotificationNotFound);
        }
        let _ = tx.unread_notifications().remove(notification);
        Ok(())
    }

    fn mark_all_read(&self, tx: &mut Tx<'_>, recipient: Person) {
        let ids: Vec<_> = tx.notifications().by_recipient(recipient).collect();
        let mut unread = tx.unread_notifications();
        for id in ids {
            let _ = unread.remove(id);
        }
    }

    fn dismiss(
        &self,
        tx: &mut Tx<'_>,
        notification: NotificationId,
        recipient: Person,
    ) -> Result<(), DismissRefusal> {
        if !belongs_to(tx, notification, recipient) {
            return Err(DismissRefusal::NotificationNotFound);
        }
        let _ = tx.notifications().remove(notification);
        Ok(())
    }

    fn clear_subject(&self, tx: &mut Tx<'_>, subject: Subject) {
        let mut notifications = tx.notifications();
        let ids: Vec<_> = notifications.by_subject(subject).collect();
        for id in ids {
            let _ = notifications.remove(id);
        }
    }
}

impl Queries for Notifying {
    fn get_inbox(&self, tx: &ReadTx<'_>, recipient: Person) -> Vec<GetInboxRow> {
        let notifications = tx.notifications();
        let unread = tx.unread_notifications();
        let mut rows: Vec<_> = notifications
            .by_recipient(recipient)
            .filter_map(|notification| {
                let row = notifications.get(notification)?;
                Some(GetInboxRow {
                    notification,
                    kind: row.kind().clone(),
                    subject: *row.subject(),
                    link: *row.link(),
                    created_at: *row.created_at(),
                    read: Boolean(!unread.contains(notification)),
                })
            })
            .collect();
        rows.sort_unstable_by_key(|row| Reverse((row.created_at, Ref::from(row.notification))));
        rows
    }

    fn get_notification(
        &self,
        tx: &ReadTx<'_>,
        notification: NotificationId,
        recipient: Person,
    ) -> Option<GetNotificationRow> {
        let notifications = tx.notifications();
        let row = notifications.get(notification)?;
        (*row.recipient() == recipient).then(|| GetNotificationRow {
            subject: *row.subject(),
            link: *row.link(),
        })
    }

    fn get_unread(&self, tx: &ReadTx<'_>, recipient: Person) -> Vec<GetUnreadRow> {
        let notifications = tx.notifications();
        let unread = tx.unread_notifications();
        let mut rows: Vec<_> = notifications
            .by_recipient(recipient)
            .filter(|id| unread.contains(*id))
            .filter_map(|notification| {
                let row = notifications.get(notification)?;
                Some(GetUnreadRow {
                    notification,
                    subject: *row.subject(),
                    link: *row.link(),
                })
            })
            .collect();
        rows.sort_unstable_by_key(|row| Ref::from(row.notification));
        rows
    }

    fn has_for(&self, tx: &ReadTx<'_>, user: Person, subject: Subject) -> Boolean {
        let notifications = tx.notifications();
        Boolean(
            notifications
                .by_recipient(user)
                .filter_map(|id| notifications.get(id))
                .any(|row| *row.subject() == subject),
        )
    }

    fn get_unread_count(&self, tx: &ReadTx<'_>, recipient: Person) -> Count {
        let unread = tx.unread_notifications();
        Count(
            tx.notifications()
                .by_recipient(recipient)
                .filter(|id| unread.contains(*id))
                .count(),
        )
    }
}

fn belongs_to(tx: &mut Tx<'_>, notification: NotificationId, recipient: Person) -> bool {
    // Direct trait calls also hide missing notifications.
    tx.notifications()
        .get(notification)
        .is_some_and(|row| *row.recipient() == recipient)
}
