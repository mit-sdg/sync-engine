use engine::{
    Reply, Time,
    wire::{Value, Wire},
};
use tasks::{generated::*, tasking::values::Title};

fn app() -> App {
    tasks::start(1, 0, |bytes| {
        bytes.fill(2);
        Ok(())
    })
    .unwrap()
}

const _: fn() = || {
    fn send_sync<T: Send + Sync>() {}
    send_sync::<App>();
};

#[test]
fn generated_calls_check_origins_and_members_before_applying_actions() {
    let mut app = app();
    let task = app
        .without_reactions(2, 0, |direct| {
            direct.tasking.add(Title("A task".into()), Time(100))
        })
        .unwrap();
    assert_eq!(
        task.encode(app.wire()),
        Value::String("Tasking.Tasks~1".into())
    );

    let missing =
        TaskingTaskId::decode(&Value::String("Tasking.Tasks~999".into()), app.wire()).unwrap();
    assert!(matches!(
        app.get_task(2, 0, GetTaskInput { task: missing }),
        Reply::Failed("TaskNotFound")
    ));
    let input = Value::Object(vec![(
        "task".into(),
        Value::String("Authenticating.Users~1".into()),
    )]);
    assert_eq!(
        app.dispatch("/tasks/get", 2, 0, &input),
        Some(Reply::Failed("BadInput"))
    );

    let before = missing;
    assert_eq!(
        app.without_reactions(2, 0, |direct| direct.tasking.move_before(task, before)),
        Err(engine::Failure::Refused("BeforeNotFound"))
    );
    let Reply::Answered(list) = app.list_tasks(
        2,
        0,
        ListTasksInput {
            limit: None,
            after: None,
        },
    ) else {
        panic!("expected task list");
    };
    assert_eq!(list.tasks[0].task, task);
}

#[test]
fn finishing_a_task_uses_the_flow_clock_and_cancels_its_reminder() {
    let mut app = app();
    let token = app
        .without_reactions(20, 0, |direct| {
            let user = direct.authenticating.register(
                tasks::authenticating::values::Username("alice".into()),
                tasks::authenticating::values::Password("password123".into()),
            )?;
            Ok(direct.sessioning.start(user)?.token)
        })
        .unwrap();
    let Reply::Answered(added) = app.add_task(
        19,
        0,
        AddTaskInput {
            session: token.clone(),
            title: Title("Prepare notes".into()),
            due_at: Time(100),
        },
    ) else {
        panic!("expected task to be added");
    };
    let Reply::Answered(timer) = app.next_timer(19, 0, NextTimerInput {}) else {
        panic!("expected next timer");
    };
    assert_eq!(timer.scheduled_for, Some(Time(100)));
    let input = FinishTaskInput {
        session: token,
        task: added.task,
    };
    assert!(matches!(
        app.finish_task(19, 0, input.clone()),
        Reply::Answered(_)
    ));
    assert!(matches!(
        app.finish_task(19, 0, input),
        Reply::Failed("NotOpen")
    ));
    let Reply::Answered(task) = app.get_task(19, 0, GetTaskInput { task: added.task }) else {
        panic!("expected finished task");
    };
    assert_eq!(task.done_at, Some(Time(20)));
    let Reply::Answered(timer) = app.next_timer(19, 0, NextTimerInput {}) else {
        panic!("expected timer query to succeed");
    };
    assert_eq!(timer.scheduled_for, None);
}

#[test]
fn request_wire_shapes_match_the_snapshot() {
    use std::{fmt::Write, fs, path::Path};

    let mut snapshot = String::new();
    for address in ["/tasks/moveBefore", "/tasks/list", "/tasks/get"] {
        let request = REQUESTS
            .iter()
            .find(|request| request.address == address)
            .unwrap();
        writeln!(
            snapshot,
            "{} at {}\n  errors: {:?}\n  input: {:?}\n  answer: {:?}\n  writes: {}",
            request.name,
            request.address,
            request.errors,
            request.input,
            request.answer,
            request.writes(),
        )
        .unwrap();
    }
    let expected = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/request-shapes.txt");
    if std::env::var_os("UPDATE_EXPECTED").is_some() {
        fs::write(expected, snapshot).unwrap();
    } else {
        assert_eq!(snapshot, fs::read_to_string(expected).unwrap());
    }
}
