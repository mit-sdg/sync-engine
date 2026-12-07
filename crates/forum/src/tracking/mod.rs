pub mod values;

include!(concat!(env!("OUT_DIR"), "/tracking.rs"));

use values::Count;

/// Items registered in scopes and their readers' seen marks.
pub struct Tracking;

impl Actions for Tracking {
    fn register(&self, tx: &mut Tx<'_>, item: Item, scope: Scope) -> Result<Item, RegisterRefusal> {
        let mut registrations = tx.registrations();
        if registrations.find_by_item(&item).is_some() {
            return Err(RegisterRefusal::ItemAlreadyRegistered);
        }
        registrations.add(Registration { item, scope });
        Ok(item)
    }

    fn unregister(&self, tx: &mut Tx<'_>, item: Item) -> Item {
        if let Some(registration) = tx.registrations().find_by_item(&item) {
            let mut marks = tx.seen_marks();
            let ids: Vec<_> = marks.by_registration(registration).collect();
            for id in ids {
                let _ = marks.remove(id);
            }
            let _ = tx.registrations().remove(registration);
        }
        item
    }

    fn mark_seen(&self, tx: &mut Tx<'_>, user: User, item: Item) -> Result<Item, MarkSeenRefusal> {
        let registration = tx
            .registrations()
            .find_by_item(&item)
            .ok_or(MarkSeenRefusal::ItemNotRegistered)?;
        let mut marks = tx.seen_marks();
        if marks
            .find_by_user_and_registration(&user, &registration)
            .is_some()
        {
            return Err(MarkSeenRefusal::ItemAlreadySeen);
        }
        marks.add(SeenMark { user, registration });
        Ok(item)
    }

    fn mark_all_seen(&self, tx: &mut Tx<'_>, user: User, scope: Scope) -> User {
        let registrations: Vec<_> = tx.registrations().by_scope(scope).collect();
        let mut marks = tx.seen_marks();
        for registration in registrations {
            if marks
                .find_by_user_and_registration(&user, &registration)
                .is_none()
            {
                marks.add(SeenMark { user, registration });
            }
        }
        user
    }
}

impl Queries for Tracking {
    fn in_scope(&self, tx: &ReadTx<'_>, scope: Scope) -> Vec<Item> {
        let registrations = tx.registrations();
        registrations
            .by_scope(scope)
            .filter_map(|id| registrations.get(id))
            .map(|row| *row.item())
            .collect()
    }

    fn get_unread(&self, tx: &ReadTx<'_>, user: User, scope: Scope) -> Vec<Item> {
        let registrations = tx.registrations();
        unread_registrations(&registrations, &tx.seen_marks(), user, scope)
            .filter_map(|id| registrations.get(id))
            .map(|row| *row.item())
            .collect()
    }

    fn get_unread_count(&self, tx: &ReadTx<'_>, user: User, scope: Scope) -> Count {
        unread_registrations(&tx.registrations(), &tx.seen_marks(), user, scope).count()
    }
}

fn unread_registrations<'a>(
    registrations: &'a RegistrationsRead<'_>,
    marks: &'a SeenMarksRead<'_>,
    user: User,
    scope: Scope,
) -> impl Iterator<Item = RegistrationId> + 'a {
    registrations
        .by_scope(scope)
        .filter(move |id| marks.find_by_user_and_registration(&user, id).is_none())
}
