use std::{collections::BTreeMap, io};

use engine::wire::{Value, object_from};
use transport_http::{DriverContext, RunError};

use crate::generated::App;

use super::{LoggedFault, answer, list, text};

const FIRST_DELAY: u64 = 100;
const MAX_DELAY: u64 = 5_000;

#[derive(Default)]
pub(super) struct Backoff {
    delay: u64,
    until: u64,
}

impl Backoff {
    pub(super) fn defer(&mut self, now: u64) -> u64 {
        self.delay = (self.delay * 2).clamp(FIRST_DELAY, MAX_DELAY);
        self.until = now.saturating_add(self.delay);
        self.until
    }

    pub(super) fn deadline(&self, now: u64) -> Option<u64> {
        (self.until > now).then_some(self.until)
    }
}

/// Retry delays for individual items in one driver.
#[derive(Default)]
pub struct Retry {
    items: BTreeMap<String, Backoff>,
}

pub(super) enum Attempt {
    Finished,
    Skipped,
    InFlight,
    Dispatched,
}

pub(super) struct Page {
    pub(super) address: &'static str,
    pub(super) rows: &'static str,
    pub(super) limit: usize,
}

impl Retry {
    pub(super) fn process(
        &mut self,
        context: &DriverContext<App>,
        page: Page,
        mut remaining: usize,
        mut attempt: impl FnMut(&Value) -> io::Result<Attempt>,
    ) -> io::Result<()> {
        let now = context.now()?;
        self.items
            .retain(|_, backoff| backoff.until.saturating_add(MAX_DELAY) > now);
        let mut after = Value::Null;
        loop {
            let input = object_from([
                ("limit", Value::Integer(page.limit as i128)),
                ("after", after.clone()),
            ]);
            let answer = answer(page.address, context.request(page.address, input)?)?;
            let items = list(&answer, page.rows)?;
            let mut anchor = None;
            for item in items {
                let key = text(item)?;
                let now = context.now()?;
                if self
                    .items
                    .get(key)
                    .and_then(|backoff| backoff.deadline(now))
                    .is_some()
                {
                    anchor = Some(item);
                    continue;
                }
                let result = attempt(item);
                match result {
                    Ok(Attempt::Dispatched | Attempt::InFlight) | Err(_) => anchor = Some(item),
                    _ => {}
                }
                if matches!(result, Ok(Attempt::Finished | Attempt::Dispatched)) {
                    remaining -= 1;
                }
                self.finish(context, key, result)?;
                if remaining == 0 {
                    return Ok(());
                }
            }
            // A delivered job may have removed its row. Use a deferred or in-flight item as the cursor.
            let Some(anchor) = anchor.filter(|&item| items.len() == page.limit && item != &after)
            else {
                return Ok(());
            };
            after = anchor.clone();
        }
    }

    pub(super) fn finish(
        &mut self,
        context: &DriverContext<App>,
        key: &str,
        result: io::Result<Attempt>,
    ) -> io::Result<()> {
        match result {
            Ok(Attempt::Finished | Attempt::Skipped) => {
                self.items.remove(key);
            }
            Ok(Attempt::InFlight | Attempt::Dispatched) => {}
            Err(error) if stopping(context, &error) => return Err(error),
            Err(error) => {
                log_error(context, error);
                self.items
                    .entry(key.into())
                    .or_default()
                    .defer(context.now()?);
            }
        }
        Ok(())
    }

    pub(super) fn next_deadline(&self, now: u64, next: Option<u64>) -> Option<u64> {
        let retry = self
            .items
            .values()
            .filter_map(|backoff| backoff.deadline(now))
            .min();
        // A faulted row can keep the work query's earliest time in the past.
        next.filter(|&at| at > now || retry.is_none())
            .into_iter()
            .chain(retry)
            .min()
    }
}

pub(super) fn stopping(context: &DriverContext<App>, error: &io::Error) -> bool {
    context.is_stopping()
        || error
            .get_ref()
            .and_then(|cause| cause.downcast_ref::<RunError>())
            == Some(&RunError::Stopped)
}

pub(super) fn log_error(context: &DriverContext<App>, error: io::Error) {
    if !error
        .get_ref()
        .is_some_and(|cause| cause.is::<LoggedFault>())
    {
        context.log_error(error);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_grows_and_stops_at_the_cap() {
        let mut backoff = Backoff::default();
        let mut now = 10;
        for delay in [100, 200, 400, 800, 1600, 3200, 5000, 5000] {
            assert_eq!(backoff.defer(now), now + delay);
            assert_eq!(backoff.deadline(now + delay - 1), Some(now + delay));
            now += delay;
            assert_eq!(backoff.deadline(now), None);
        }
    }
}
