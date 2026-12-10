pub mod values;

include!(concat!(env!("OUT_DIR"), "/timing.rs"));

use values::{Count, Time, Topic};

pub struct Timing;

impl Actions for Timing {
    fn schedule(&self, tx: &mut Tx<'_>, subject: Subject, topic: Topic, at: Time) -> JobId {
        let mut jobs = tx.jobs();
        if let Some(job) = jobs.find_by_subject_and_topic(&subject, &topic) {
            jobs.set_scheduled_for(job, at);
            job
        } else {
            jobs.append(Job {
                subject,
                topic,
                scheduled_for: at,
            })
        }
    }

    fn cancel(&self, tx: &mut Tx<'_>, job: JobId) -> Result<(), CancelRefusal> {
        tx.jobs().remove(job).ok_or(CancelRefusal::JobNotFound)?;
        Ok(())
    }

    fn due(&self, tx: &mut Tx<'_>, job: JobId) -> Result<DueOutput, DueRefusal> {
        let now = tx.now();
        let mut jobs = tx.jobs();
        let row = jobs.get(job).ok_or(DueRefusal::JobNotFound)?;
        if *row.scheduled_for() > now {
            return Err(DueRefusal::JobNotDue);
        }
        let answer = DueOutput {
            subject: *row.subject(),
            topic: row.topic().clone(),
        };
        let _ = jobs.remove(job);
        Ok(answer)
    }
}

impl Queries for Timing {
    fn next_due(&self, tx: &ReadTx<'_>) -> Option<Time> {
        let jobs = tx.jobs();
        jobs.iter()
            .filter_map(|job| Some(*jobs.get(job)?.scheduled_for()))
            .min()
    }

    fn due_by(&self, tx: &ReadTx<'_>, limit: Count, after: Option<JobId>) -> Vec<JobId> {
        let jobs = tx.jobs();
        let cursor = match after {
            Some(id) => {
                let Some(row) = jobs.get(id) else {
                    return Vec::new();
                };
                Some((id, *row.scheduled_for()))
            }
            None => None,
        };
        let now = tx.now();
        crate::earliest(limit.0, jobs.iter(), cursor, |id| {
            let at = *jobs.get(id)?.scheduled_for();
            (at <= now).then_some(at)
        })
    }
}
