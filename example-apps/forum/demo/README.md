# Commons forum demo

This temporary loopback demo runs Commons' Next.js frontend against the Rust forum. Run it from the repository root.

```sh
example-apps/forum/demo/run.sh
```

Open **http://localhost:3100** once the launcher prints the logins. Use `maya` for moderation and `lina` for a student account with a populated inbox and saved posts. `noah` and `samira` are additional students. All four use `CommonsDemo2026!`. Use the printed `localhost` URL so the browser accepts the secure session cookie.

Start with **What makes a bus stop feel welcoming?** to show replies and reactions, or open **Welcome to the design studio** to see the seeded pin inside that discussion. Use Maya to demonstrate moderation or to show display names across the forum.

The launcher needs the read-only Commons checkout at `~/Dev/commons`, Cargo at `~/.cargo/bin/cargo`, and Node 24 and Bun at `~/.local/node-v24.19.0/bin`. The first run installs both Commons packages from their Bun lockfiles and may download dependencies and fonts. Each launch gets a fresh store and logs under `/mnt/dev-temporary/sync-engine/scratch/demo/run.*`. Stop a foreground run with Ctrl-C. Start it again for a clean seed.

## Compatibility

The shim reads the Rust client's generated route and response shapes. It serializes time as ISO dates, converts pin priority to a number, lowercases flag stages, and maps transport statuses to Commons' error categories. For roles and pins it resolves the `forum` context or scope to the Rust forum identity, and resolves role names where Rust requires an identity. The browser carries Rust's `__Host-forum` cookie through the same-origin Next.js rewrite. The shim passes Rust identities through unchanged.

Rust exposes initial administrator setup, but has no HTTP route to register students. The launcher uses the benchmark's account bootstrap approach to provision the fresh store and then uses forum HTTP routes to seed discussions, categories, tags, pins, replies, reactions, bookmarks, and notifications.

## Demo limits

| Commons surface | Behavior in the demo |
| --- | --- |
| Peer profiles and author names | A student can open their own profile. Rust restricts other profiles to callers with roster-management access, which Maya has. Other authors can appear as “Someone” in student views. |
| Mentions | Typed `@username` mentions work. The suggestion picker has no results because Rust's search depends on course seats. |
| Course seats | The shim checks the session with Rust and returns a null seat for the frontend's signed-in roster probe. The **Join the course** card remains visible and seat claiming is unavailable. |
| Assignments, grades, calendar, notes, and staff | `/assignments`, `/assignments/[assignment]`, `/grades`, `/calendar`, `/notes`, and `/staff` including assignments, calendar, gradebook, late days, roster, and student detail have no backing course APIs. This includes submissions, seat claiming, and course dashboard data. |
| Tasks | Task lists, task detail, membership, task editing, and task assignment under `/tasks` have no backing APIs. |
| Invitations and registration | Invitation management in `/admin` and invitation acceptance at `/register` are unavailable. The seeded store already has an administrator and the launcher disables interactive setup at `/setup`. |
| Email | In-app notifications work. Rust queues email without delivering it. |
| Pins on the discussion list | Commons displays pins within the discussion. Its home feed does not display the forum-wide pin. |
