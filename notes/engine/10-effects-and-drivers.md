# Effects and timers: drivers

A concept records work for the outside world as rows. Those rows commit
or roll back with the flow that records them. A driver runs outside the
app's flows, performs the work, and reports the outcome through ordinary
requests. Tasks uses drivers to deliver task reminders and send mail.

## Which transport serves which request

HTTP and drivers each list the requests they serve. The Rust HTTP
contract exposes routes and determines which requests appear in the
generated client. Each driver registers the addresses it can deliver.
Startup rejects unknown addresses, overlapping exposure, and any request
with no transport unless it is marked test-only. A test-only request
cannot also be exposed. An unexposed HTTP path returns 404.

## Running drivers

A driver finds work with read-only requests and changes state with write
requests. It sends through the same bounded queues as HTTP and waits
for the reply to become durable. A full queue makes the driver wait.
The durable rows hold the backlog, and Tasks reads candidates in
limited pages.

A driver samples the durable sequence before looking for work. It then
waits for a later durable change to a concept it watches, a deadline, a
local notification, or shutdown. This catches a change that lands
between the query and the wait. The wait uses the app's clock for
deadlines. Mail sender completions can notify the mail driver directly.

Tasks logs a request fault with its trace id and logs unexpected
reply codes. It backs off after failures and can keep processing other
items when one item keeps failing. A driver panic stops the server.

During shutdown, drivers stop admitting new work. In-flight sends may
still report through the writer during the bounded join. The server
then drains the queues and finishes the journal, even if a provider
call is still blocked. A claim left in Attempting can be reclaimed
after its lease.

## Delivery guarantees

The Tasks Mailing concept holds rendered mail. Its stages are
Queued, Attempting, Sent, and Failed. The `MailReminder` reaction calls
`Mailing.enqueue` when a task's reminder is due, the task is open, and its
assignee has an email address. A read of eligible messages finds
candidates. The `mail claim` write moves an
eligible row to Attempting and returns the rendered message and attempt
details. A sender waits for that claim to become durable before calling
the provider. A claim
competing with an unexpired lease is refused. An Attempting row can be
claimed again after 60 seconds and a failed send is eligible for retry
after 60 seconds.

The provider key contains the store id, message identity, and enqueue
generation. Attempts within one generation use the same key, so a
provider that deduplicates absorbs a resend. A provider without
deduplication can deliver a duplicate, for example if it accepts a
send and the app stops before recording success. The Tasks file
provider publishes one file per key and logs each attempt.

Enqueuing the same key while its row is Queued updates that generation's
content. Enqueuing while it is Attempting, Failed, or Sent starts a new
generation. The action refuses with `MailGenerationExhausted` if it
cannot increment the generation. An in-flight sender can still deliver
the earlier generation, but its report cannot change the replacement.
A success report applies to the current generation even if a later
attempt of it is in flight. A failure report must match both the
generation and the attempt. Repeated or stale reports can answer
success without changing state.

Tasks uses eight mail senders by default. Each claims, sends, and
reports through ordinary requests. Group commit can batch concurrent
claims and reports. The provider receives a 10-second deadline and is
responsible for enforcing it. A blocking call holds its sender until
it returns. Other senders can continue.

## Time

`Timing [Subject]` keeps a seq of jobs, unique by subject and topic.
`schedule` appends a job or replaces its scheduled time in place.
`cancel` removes it. `due` checks the flow's time, then removes a due
job and answers its subject and topic. If a stale wakeup targets a
cancelled or rescheduled job, the request can answer `JobNotFound`
or `JobNotDue`.

`nextDue()` gives the earliest scheduled time. `dueBy(limit, after)`
returns a page of jobs due at the flow's time, earliest first. Ties
follow the Jobs seq. The Tasks timing driver delivers each job through
`timing due`, whose reactions perform the work in the same flow.
Jobs that become due during downtime remain eligible on restart. Tasks
checks session expiry on access and removes expired sessions at startup.

## Restoring a backup

The restored journal retains the store id and allocator state at the
backup point. Later identities can be issued again. A provider can
deduplicate a new message against a delivery already made under that
key. A restored pending message can also be sent again. Restore the
journal and provider state from the same stopped point, or use a fresh
provider scope and account for sends made since the backup.

## Open questions

- A provider where duplicate delivery is unacceptable may need a concept
  stage for a send whose outcome is unknown.
- Consider sharing Timing and the Tasks driver loop and retry machinery
  when several apps need them.
