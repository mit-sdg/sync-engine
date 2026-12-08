#[path = "../../../crates/codegen-tests/tests/support/persistence_rows.rs"]
mod persistence_rows;

use persistence_rows::round_trip;

#[test]
fn every_generated_row_type_round_trips_through_the_journal_codec() {
    round_trip::<()>(|_, _| {});
    {
        use forum::authenticating::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<UserId>(&[origin]);
        };
        round_trip::<User>(kinds);
    }
    {
        use forum::bookmarking::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<User>(&[origin]);
            wire.set_kind::<Item>(&[origin]);
            wire.set_kind::<BookmarkId>(&[origin]);
        };
        round_trip::<Bookmark>(kinds);
    }
    {
        use forum::categorizing::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<Item>(&[origin]);
            wire.set_kind::<CategoryId>(&[origin]);
            wire.set_kind::<MembershipId>(&[origin]);
        };
        round_trip::<Category>(kinds);
        round_trip::<Membership>(kinds);
    }
    {
        use forum::conversing::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<Item>(&[origin]);
            wire.set_kind::<ConversationId>(&[origin]);
            wire.set_kind::<NodeId>(&[origin]);
        };
        round_trip::<Conversation>(kinds);
        round_trip::<Node>(kinds);
    }
    {
        use forum::flagging::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<User>(&[origin]);
            wire.set_kind::<Target>(&[origin]);
            wire.set_kind::<FlagId>(&[origin]);
        };
        round_trip::<Flag>(kinds);
        round_trip::<FlagStage>(kinds);
    }
    {
        use forum::formatting::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<Target>(&[origin]);
        };
        round_trip::<TargetFields>(kinds);
    }
    {
        use forum::linking::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<Source>(&[origin]);
            wire.set_kind::<Target>(&[origin]);
            wire.set_kind::<LinkListId>(&[origin]);
        };
        round_trip::<LinkList>(kinds);
    }
    {
        use forum::locking::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<Target>(&[origin]);
            wire.set_kind::<LockId>(&[origin]);
        };
        round_trip::<Lock>(kinds);
    }
    {
        use forum::mailing::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<Key>(&[origin]);
            wire.set_kind::<MessageId>(&[origin]);
        };
        round_trip::<Message>(kinds);
    }
    {
        use forum::notifying::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<Person>(&[origin]);
            wire.set_kind::<Subject>(&[origin]);
            wire.set_kind::<Link>(&[origin]);
            wire.set_kind::<NotificationId>(&[origin]);
        };
        round_trip::<Notification>(kinds);
    }
    {
        use forum::pinning::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<Item>(&[origin]);
            wire.set_kind::<Scope>(&[origin]);
            wire.set_kind::<PinId>(&[origin]);
        };
        round_trip::<Pin>(kinds);
    }
    {
        use forum::posting::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<Author>(&[origin]);
            wire.set_kind::<PostId>(&[origin]);
        };
        round_trip::<Post>(kinds);
    }
    {
        use forum::profiling::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<User>(&[origin]);
        };
        round_trip::<UserFields>(kinds);
    }
    {
        use forum::reacting::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<Person>(&[origin]);
            wire.set_kind::<Target>(&[origin]);
            wire.set_kind::<ReactionId>(&[origin]);
        };
        round_trip::<Reaction>(kinds);
    }
    {
        use forum::resolving::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<User>(&[origin]);
            wire.set_kind::<Question>(&[origin]);
            wire.set_kind::<Answer>(&[origin]);
            wire.set_kind::<ResolutionId>(&[origin]);
        };
        round_trip::<Resolution>(kinds);
    }
    {
        use forum::revising::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<Item>(&[origin]);
            wire.set_kind::<RevisionId>(&[origin]);
        };
        round_trip::<Revision>(kinds);
    }
    {
        use forum::roling::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<User>(&[origin]);
            wire.set_kind::<Context>(&[origin]);
            wire.set_kind::<RoleId>(&[origin]);
            wire.set_kind::<GrantId>(&[origin]);
        };
        round_trip::<Role>(kinds);
        round_trip::<Grant>(kinds);
    }
    {
        use forum::sessioning::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<User>(&[origin]);
            wire.set_kind::<SessionId>(&[origin]);
        };
        round_trip::<Session>(kinds);
    }
    {
        use forum::subscribing::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<Person>(&[origin]);
            wire.set_kind::<Target>(&[origin]);
            wire.set_kind::<SubscriptionId>(&[origin]);
        };
        round_trip::<Subscription>(kinds);
    }
    {
        use forum::tagging::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<Target>(&[origin]);
            wire.set_kind::<TagId>(&[origin]);
            wire.set_kind::<TagListId>(&[origin]);
        };
        round_trip::<Tag>(kinds);
        round_trip::<TagList>(kinds);
    }
    {
        use forum::tracking::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<User>(&[origin]);
            wire.set_kind::<Item>(&[origin]);
            wire.set_kind::<Scope>(&[origin]);
            wire.set_kind::<RegistrationId>(&[origin]);
            wire.set_kind::<SeenMarkId>(&[origin]);
        };
        round_trip::<Registration>(kinds);
        round_trip::<SeenMark>(kinds);
    }
    {
        use forum::trashing::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<User>(&[origin]);
            wire.set_kind::<Item>(&[origin]);
        };
        round_trip::<ItemFields>(kinds);
    }
}
