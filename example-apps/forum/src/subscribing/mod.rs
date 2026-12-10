pub mod values;

include!(concat!(env!("OUT_DIR"), "/subscribing.rs"));

use std::cmp::Reverse;

use engine::Ref;
use values::Boolean;

/// The targets a person follows.
pub struct Subscribing;

impl Actions for Subscribing {
    fn subscribe(
        &self,
        tx: &mut Tx<'_>,
        user: Person,
        target: Target,
    ) -> Result<SubscriptionId, SubscribeRefusal> {
        let at = tx.now();
        let mut subscriptions = tx.subscriptions();
        if subscriptions
            .find_by_user_and_target(&user, &target)
            .is_some()
        {
            return Err(SubscribeRefusal::AlreadySubscribed);
        }
        Ok(subscriptions.add(Subscription {
            user,
            target,
            subscribed_at: at,
        }))
    }

    fn unsubscribe(
        &self,
        tx: &mut Tx<'_>,
        user: Person,
        target: Target,
    ) -> Result<(), UnsubscribeRefusal> {
        let mut subscriptions = tx.subscriptions();
        let id = subscriptions
            .find_by_user_and_target(&user, &target)
            .ok_or(UnsubscribeRefusal::NotSubscribed)?;
        let _ = subscriptions.remove(id);
        Ok(())
    }

    fn clear_target(&self, tx: &mut Tx<'_>, target: Target) {
        let mut subscriptions = tx.subscriptions();
        let ids: Vec<_> = subscriptions.by_target(target).collect();
        for id in ids {
            let _ = subscriptions.remove(id);
        }
    }
}

impl Queries for Subscribing {
    fn get_subscription(
        &self,
        tx: &ReadTx<'_>,
        user: Person,
        target: Target,
    ) -> Option<SubscriptionId> {
        tx.subscriptions().find_by_user_and_target(&user, &target)
    }

    fn get_subscribers(&self, tx: &ReadTx<'_>, target: Target) -> Vec<Person> {
        let subscriptions = tx.subscriptions();
        let mut ids: Vec<_> = subscriptions.by_target(target).collect();
        ids.sort_unstable_by_key(|&id| Ref::from(id));
        ids.into_iter()
            .filter_map(|id| subscriptions.get(id))
            .map(|row| *row.user())
            .collect()
    }

    fn get_subscriptions(&self, tx: &ReadTx<'_>, user: Person) -> Vec<GetSubscriptionsRow> {
        let subscriptions = tx.subscriptions();
        let mut rows: Vec<_> = subscriptions
            .by_user(user)
            .filter_map(|id| {
                let row = subscriptions.get(id)?;
                Some((
                    id,
                    GetSubscriptionsRow {
                        target: *row.target(),
                        subscribed_at: *row.subscribed_at(),
                    },
                ))
            })
            .collect();
        rows.sort_unstable_by_key(|(id, row)| Reverse((row.subscribed_at, Ref::from(*id))));
        rows.into_iter().map(|(_, row)| row).collect()
    }

    fn is_subscribed(&self, tx: &ReadTx<'_>, user: Person, target: Target) -> Boolean {
        Boolean(
            tx.subscriptions()
                .find_by_user_and_target(&user, &target)
                .is_some(),
        )
    }
}
