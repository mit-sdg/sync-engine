#[path = "../../../crates/codegen-tests/tests/support/persistence_rows.rs"]
mod persistence_rows;

use persistence_rows::round_trip;

#[test]
fn every_generated_row_type_round_trips_through_the_journal_codec() {
    {
        use tasks::authenticating::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<UserId>(&[origin]);
        };
        round_trip::<User>(kinds);
    }
    {
        use tasks::bookmarking::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<User>(&[origin]);
            wire.set_kind::<Item>(&[origin]);
            wire.set_kind::<BookmarkId>(&[origin]);
        };
        round_trip::<Bookmark>(kinds);
    }
    {
        use tasks::flagging::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<User>(&[origin]);
            wire.set_kind::<Target>(&[origin]);
            wire.set_kind::<FlagId>(&[origin]);
        };
        round_trip::<Flag>(kinds);
        round_trip::<FlagStage>(kinds);
    }
    {
        use tasks::mailing::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<Key>(&[origin]);
            wire.set_kind::<MessageId>(&[origin]);
        };
        round_trip::<Message>(kinds);
    }
    {
        use tasks::profiling::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<User>(&[origin]);
        };
        round_trip::<UserFields>(kinds);
    }
    {
        use tasks::sessioning::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<User>(&[origin]);
            wire.set_kind::<SessionId>(&[origin]);
        };
        round_trip::<Session>(kinds);
    }
    {
        use tasks::tagging::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<Target>(&[origin]);
            wire.set_kind::<TagId>(&[origin]);
        };
        round_trip::<Tag>(kinds);
        round_trip::<TargetFields>(kinds);
    }
    {
        use tasks::tasking::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| wire.set_kind::<Assignee>(&[origin]);
        round_trip::<Task>(kinds);
        round_trip::<TaskStage>(kinds);
    }
    {
        use tasks::timing::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| wire.set_kind::<Subject>(&[origin]);
        round_trip::<Job>(kinds);
    }
}
