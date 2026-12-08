#[path = "support/persistence_rows.rs"]
mod persistence_rows;

use persistence_rows::round_trip;

#[test]
fn every_generated_row_type_round_trips_through_the_journal_codec() {
    round_trip::<()>(|_, _| {});
    {
        use codegen_tests::accounting::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<UserId>(&[origin]);
        };
        round_trip::<User>(kinds);
    }
    {
        use codegen_tests::categorizing::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<Item>(&[origin]);
            wire.set_kind::<CategoryId>(&[origin]);
        };
        round_trip::<Category>(kinds);
    }
    {
        use codegen_tests::flagging::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<Reporter>(&[origin]);
            wire.set_kind::<Target>(&[origin]);
            wire.set_kind::<FlagId>(&[origin]);
        };
        round_trip::<Flag>(kinds);
        round_trip::<FlagStage>(kinds);
    }
    {
        use codegen_tests::posting::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<Author>(&[origin]);
            wire.set_kind::<PostId>(&[origin]);
        };
        round_trip::<Post>(kinds);
    }
    {
        use codegen_tests::publishing::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<Item>(&[origin]);
        };
        round_trip::<ItemFields>(kinds);
        round_trip::<ItemStatus>(kinds);
    }
    {
        use codegen_tests::sessioning::*;
        let kinds = |wire: &mut engine::wire::WireCx, origin| {
            wire.set_kind::<Subject>(&[origin]);
            wire.set_kind::<SessionId>(&[origin]);
        };
        round_trip::<Session>(kinds);
        round_trip::<Limits>(kinds);
    }
}
