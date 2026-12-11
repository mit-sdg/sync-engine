use super::*;

pub(super) const NOW: u64 = 10;

pub(super) struct Step {
    pub(super) at: u64,
    pub(super) address: &'static str,
    pub(super) input: Value,
    pub(super) answer: Value,
    pub(super) status: u16,
}

pub(super) fn script() -> Vec<Step> {
    let user = "Authenticating.Users~1";
    let first = "Tasking.Tasks~1";
    let second = "Tasking.Tasks~2";
    let third = "Tasking.Tasks~3";
    let tag = "Tagging.Tags~1";
    let session = "02".repeat(32);
    let mut steps = Vec::new();
    let mut at = NOW;
    let mut step = |address, input, answer, status| {
        steps.push(Step {
            at,
            address,
            input,
            answer,
            status,
        });
        at += 1;
    };
    step("/auth/register", credentials(), json!({"user":user}), 200);
    step(
        "/auth/login",
        credentials(),
        json!({"user":user, "session":session, "expiresAt":86_400_011}),
        200,
    );
    step(
        "/auth/me",
        json!({"session":session}),
        json!({"user":user,"username":USERNAME,"email":null}),
        200,
    );
    step(
        "/auth/setEmail",
        json!({"session":session,"email":"alice@example.test"}),
        json!({"user":user}),
        200,
    );
    step(
        "/tasks/add",
        json!({"session":session,"title":"Read <notes>","dueAt":40}),
        json!({"task":first}),
        200,
    );
    step(
        "/tasks/add",
        json!({"session":session,"title":"Review budget","dueAt":40}),
        json!({"task":second}),
        200,
    );
    step(
        "/tasks/add",
        json!({"session":session,"title":"Book room","dueAt":40}),
        json!({"task":third}),
        200,
    );
    step(
        "/tasks/assign",
        json!({"session":session,"task":first,"assignee":user}),
        json!({"task":first}),
        200,
    );
    step(
        "/tasks/moveBefore",
        json!({"session":session,"task":third,"before":first}),
        json!({"task":third}),
        200,
    );
    step(
        "/tasks/list",
        json!({"after":third,"limit":1}),
        json!({"tasks":[{"task":first,"stage":"Open"}]}),
        200,
    );
    step(
        "/tasks/list",
        json!({"after":"Tasking.Tasks~999"}),
        json!({"tasks":[]}),
        200,
    );
    step(
        "/tags/create",
        json!({"session":session,"name":"urgent"}),
        json!({"tag":tag}),
        200,
    );
    step(
        "/tags/add",
        json!({"session":session,"task":first,"tag":tag}),
        json!({"task":first}),
        200,
    );
    step(
        "/tags/forTask",
        json!({"task":first}),
        json!({"tags":[{"tag":tag,"name":"urgent"}]}),
        200,
    );
    step(
        "/tags/tasks",
        json!({"tag":tag}),
        json!({"tasks":[first]}),
        200,
    );
    step(
        "/tags/remove",
        json!({"session":session,"task":first,"tag":tag}),
        json!({"task":first}),
        200,
    );
    step(
        "/bookmarks/save",
        json!({"session":session,"task":first}),
        json!({"bookmark":"Bookmarking.Bookmarks~1"}),
        200,
    );
    step(
        "/bookmarks/list",
        json!({"session":session}),
        json!({"saved":[{"item":first,"savedAt":26}]}),
        200,
    );
    step(
        "/bookmarks/unsave",
        json!({"session":session,"task":first}),
        json!({"task":first}),
        200,
    );
    step(
        "/flags/raise",
        json!({"session":session,"task":second,"reason":"Duplicate"}),
        json!({"flag":"Flagging.Flags~1"}),
        200,
    );
    step(
        "/flags/open",
        json!({}),
        json!({"targets":[{"target":second,"count":1}]}),
        200,
    );
    step(
        "/flags/uphold",
        json!({"session":session,"task":second}),
        json!({"task":second}),
        200,
    );
    step(
        "/flags/raise",
        json!({"session":session,"task":third,"reason":"Wrong board"}),
        json!({"flag":"Flagging.Flags~2"}),
        200,
    );
    step(
        "/flags/dismiss",
        json!({"session":session,"task":third}),
        json!({"task":third}),
        200,
    );
    step(
        "/tasks/finish",
        json!({"session":session,"task":second}),
        json!({"task":second}),
        200,
    );
    step(
        "/tasks/cancel",
        json!({"session":session,"task":third}),
        json!({"task":third}),
        200,
    );
    step(
        "/tasks/get",
        json!({"task":second}),
        json!({"title":"Review budget","assignee":null,"dueAt":40,"stage":"Done","doneAt":34}),
        200,
    );
    step(
        "/tasks/get",
        json!({"task":"Tasking.Tasks~999"}),
        json!({"error":"TaskNotFound"}),
        404,
    );
    step("timing next", json!({}), json!({"scheduledFor":40}), 200);
    step(
        "timing pending",
        json!({"limit":10}),
        json!({"jobs":[]}),
        200,
    );
    step(
        "timing pending",
        json!({"limit":10}),
        json!({"jobs":["Timing.Jobs~1"]}),
        200,
    );
    step(
        "timing due",
        json!({"job":"Timing.Jobs~1"}),
        json!({"job":"Timing.Jobs~1"}),
        200,
    );
    step(
        "mail pending",
        json!({"limit":10}),
        json!({"messages":["Mailing.Messages~1"]}),
        200,
    );
    step(
        "mail claim",
        json!({"message":"Mailing.Messages~1"}),
        json!({
            "generation":1,"attempts":1,"recipient":"alice@example.test",
            "subject":"Task due: Read <notes>","text":"Your task is due: Read <notes>",
            "html":"<p>Your task is due: Read &lt;notes&gt;</p>"
        }),
        200,
    );
    step(
        "mail sent",
        json!({"message":"Mailing.Messages~1","generation":1}),
        json!({"message":"Mailing.Messages~1"}),
        200,
    );
    step("mail next", json!({}), json!({"retryAt":null}), 200);
    step(
        "/auth/logout",
        json!({"session":session}),
        json!({"ok":true}),
        200,
    );
    step(
        "/auth/me",
        json!({"session":session}),
        json!({"error":"Unauthorized"}),
        401,
    );
    steps
}
