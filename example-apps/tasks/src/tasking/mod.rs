pub mod values;

include!(concat!(env!("OUT_DIR"), "/tasking.rs"));

use values::{Count, Time, Title};

pub struct Tasking;

impl Actions for Tasking {
    fn add(&self, tx: &mut Tx<'_>, title: Title, due_at: Time) -> TaskId {
        tx.tasks().append(Task {
            title,
            assignee: None,
            due_at,
            stage: TaskStage::Open,
        })
    }

    fn assign(
        &self,
        tx: &mut Tx<'_>,
        task: TaskId,
        assignee: Assignee,
    ) -> Result<(), AssignRefusal> {
        let mut tasks = tx.tasks();
        if !is_open(&tasks, task) {
            return Err(AssignRefusal::NotOpen);
        }
        tasks.set_assignee(task, Some(assignee));
        Ok(())
    }

    fn finish(&self, tx: &mut Tx<'_>, task: TaskId) -> Result<(), FinishRefusal> {
        let done_at = tx.now();
        let mut tasks = tx.tasks();
        if !is_open(&tasks, task) {
            return Err(FinishRefusal::NotOpen);
        }
        tasks.set_stage(task, TaskStage::Done { done_at });
        Ok(())
    }

    fn cancel(&self, tx: &mut Tx<'_>, task: TaskId) -> Result<(), CancelRefusal> {
        let mut tasks = tx.tasks();
        if !is_open(&tasks, task) {
            return Err(CancelRefusal::NotOpen);
        }
        tasks.set_stage(task, TaskStage::Canceled);
        Ok(())
    }

    fn move_before(&self, tx: &mut Tx<'_>, task: TaskId, before: TaskId) {
        let _ = tx.tasks().move_before(task, before);
    }
}

impl Queries for Tasking {
    fn get_tasks(
        &self,
        tx: &ReadTx<'_>,
        limit: Option<Count>,
        after: Option<TaskView<'_>>,
    ) -> Vec<GetTasksRow> {
        let tasks = tx.tasks();
        let mut ids = tasks.iter();
        if let Some(after) = after {
            ids.find(|&task| task == after.id());
        }
        ids.take(limit.map_or(usize::MAX, |limit| limit.0))
            .filter_map(|task| {
                Some(GetTasksRow {
                    task,
                    stage: tasks.get(task)?.stage().kind(),
                })
            })
            .collect()
    }

    fn get_task(&self, _: &ReadTx<'_>, task: TaskView<'_>) -> GetTaskRow {
        GetTaskRow {
            title: task.title().clone(),
            assignee: *task.assignee(),
            due_at: *task.due_at(),
            stage: task.stage().kind(),
        }
    }

    fn get_done_at(&self, _: &ReadTx<'_>, task: TaskView<'_>) -> Option<Time> {
        match task.stage() {
            TaskStage::Done { done_at } => Some(*done_at),
            _ => None,
        }
    }
}

fn is_open(tasks: &TasksTx<'_>, task: TaskId) -> bool {
    tasks
        .get(task)
        .is_some_and(|row| row.stage().kind() == Stage::Open)
}
