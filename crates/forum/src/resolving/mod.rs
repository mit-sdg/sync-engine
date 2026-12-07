pub mod values;

include!(concat!(env!("OUT_DIR"), "/resolving.rs"));

use values::{Boolean, Time};

/// Accepted answers keyed by question.
pub struct Resolving;

impl Actions for Resolving {
    fn accept(
        &self,
        tx: &mut Tx<'_>,
        question: Question,
        answer: Answer,
        by: User,
        at: Time,
    ) -> Question {
        let mut resolutions = tx.resolutions();
        if let Some(id) = resolutions.find_by_question(&question) {
            resolutions.set_answer(id, answer);
            resolutions.set_resolved_by(id, by);
            resolutions.set_resolved_at(id, at);
        } else {
            resolutions.append(Resolution {
                question,
                answer,
                resolved_by: by,
                resolved_at: at,
            });
        }
        question
    }

    fn clear(&self, tx: &mut Tx<'_>, question: Question) -> Result<Question, ClearRefusal> {
        let mut resolutions = tx.resolutions();
        let id = resolutions
            .find_by_question(&question)
            .ok_or(ClearRefusal::ResolutionNotFound)?;
        let _ = resolutions.remove(id);
        Ok(question)
    }
}

impl Queries for Resolving {
    fn is_resolved(&self, tx: &ReadTx<'_>, question: Question) -> Boolean {
        tx.resolutions().find_by_question(&question).is_some()
    }

    fn get_resolution(&self, tx: &ReadTx<'_>, question: Question) -> Option<GetResolutionRow> {
        let resolutions = tx.resolutions();
        let row = resolutions.get(resolutions.find_by_question(&question)?)?;
        Some(GetResolutionRow {
            answer: *row.answer(),
            resolved_by: *row.resolved_by(),
            resolved_at: *row.resolved_at(),
        })
    }

    fn get_questions_answered(&self, tx: &ReadTx<'_>, answer: Answer) -> Vec<Question> {
        let resolutions = tx.resolutions();
        resolutions
            .by_answer(answer)
            .filter_map(|id| resolutions.get(id).map(|row| *row.question()))
            .collect()
    }
}
