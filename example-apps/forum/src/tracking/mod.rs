pub mod values;

include!(concat!(env!("OUT_DIR"), "/tracking.rs"));

use engine::Ref;
use values::Count;

/// Items registered in scopes and their readers' seen marks.
pub struct Tracking;

impl Actions for Tracking {
    fn register(&self, tx: &mut Tx<'_>, item: Item, scope: Scope) -> Result<(), RegisterRefusal> {
        let mut registrations = tx.registrations();
        if registrations.find_by_item(&item).is_some() {
            return Err(RegisterRefusal::ItemAlreadyRegistered);
        }
        registrations.add(Registration { item, scope });
        Ok(())
    }

    fn unregister(&self, tx: &mut Tx<'_>, item: Item) {
        if let Some(registration) = tx.registrations().find_by_item(&item) {
            let mut marks = tx.seen_marks();
            let ids: Vec<_> = marks.by_registration(registration).collect();
            for id in ids {
                let _ = marks.remove(id);
            }
            let _ = tx.registrations().remove(registration);
        }
    }

    fn mark_seen(&self, tx: &mut Tx<'_>, user: User, item: Item) -> Result<(), MarkSeenRefusal> {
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
        Ok(())
    }

    fn mark_all_seen(&self, tx: &mut Tx<'_>, user: User, scope: Scope) {
        let registrations = registration_order(tx.registrations().by_scope(scope));
        let mut marks = tx.seen_marks();
        for registration in registrations {
            if marks
                .find_by_user_and_registration(&user, &registration)
                .is_none()
            {
                marks.add(SeenMark { user, registration });
            }
        }
    }
}

impl Queries for Tracking {
    fn in_scope(&self, tx: &ReadTx<'_>, scope: Scope) -> Vec<Item> {
        let registrations = tx.registrations();
        registration_order(registrations.by_scope(scope))
            .into_iter()
            .filter_map(|id| registrations.get(id))
            .map(|row| *row.item())
            .collect()
    }

    fn get_unread(&self, tx: &ReadTx<'_>, user: User, scope: Scope) -> Vec<Item> {
        let registrations = tx.registrations();
        registration_order(unread_registrations(
            &registrations,
            &tx.seen_marks(),
            user,
            scope,
        ))
        .into_iter()
        .filter_map(|id| registrations.get(id))
        .map(|row| *row.item())
        .collect()
    }

    fn get_unread_count(&self, tx: &ReadTx<'_>, user: User, scope: Scope) -> Count {
        Count(unread_registrations(&tx.registrations(), &tx.seen_marks(), user, scope).count())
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

fn registration_order(ids: impl Iterator<Item = RegistrationId>) -> Vec<RegistrationId> {
    let mut ids: Vec<_> = ids.collect();
    ids.sort_unstable_by_key(|&id| Ref::from(id));
    ids
}
