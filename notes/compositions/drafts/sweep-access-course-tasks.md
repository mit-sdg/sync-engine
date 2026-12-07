# Commons completeness sweep: access, course, tasks

Draft v9 can express the ordinary successful flows, permission checks, joined reads, and result shapes in this slice. It does **not** preserve Commons' independent commits and request-linked outcomes when later calls fail. It also does not reproduce two old paths that reach the request deadline without an answer.

Source: `~/Dev/commons` at `78d716747dfba439d5ad15270bed5709306c0f4d` (the checked-out `src/` was clean). Compared with [language v9](language-v9.md), using [v6 examples](language-v6-examples.md) for conventions. Scope: all 23 top-level/Access/Course/Tasks files (includes the five registries), and the helpers they use. `Forum.ts` registers a separate group; this is not a second sweep of its routes. Its post-create reactions are considered where `Submit` invokes them. Runtime and concept implementations are evidence for behavior, not extra composition inventory. The inventory includes named imported computation dependencies and integration helpers; it does not count per-file destructuring, external DSL primitives, unrelated exports, or every method of a registered concept.

**Parity basis:** semantic identity across a port, the same answer fields/errors/order and logical writes and reactions, including when a later action or consequence fails. Runtime failure of a separate logical action matters; equivalence of all storage/counter failure modes, races, resource limits, and response latency is not claimed. Error spellings, IDs and HTTP wrapping can be translated at the edge (see §2.10). The accepted cleanup change is the timer for expired sessions. Labeled branches, repeated checks and duplicate identical answers are not requirements.

## 1. Inventory

**As is** means the composition itself is expressible using ordinary typed signatures and the migrated shared helpers. **Concept change** identifies a local compatibility/signature change (or the accepted timer move). **NOT expressible** means that the current draft cannot preserve the relevant answers or writes even with small owner-local changes. Endpoints inherit a NOT when a reaction they invoke changes their observable answers or writes. Do not read “as is” as a claim that it works with a literal port of the TypeScript runtime or without the app-wide prerequisites in §3.

### Top-level assembly

| Source | Definition | Kind | Verdict |
| --- | --- | --- | --- |
| `src/compositions/Access.ts:6` | `compositions` | assembly | As is |
| `src/compositions/Course.ts:10` | `compositions` | assembly | As is |
| `src/compositions/Forum.ts:19` | `compositions` | assembly | As is |
| `src/compositions/Tasks.ts:4` | `compositions` | assembly | As is |
| `src/compositions/index.ts:6` | `composition` | assembly | As is |

### Access

| Source | Definition | Kind | Verdict |
| --- | --- | --- | --- |
| `src/compositions/access/auth.ts:14` | `BootstrapAdminOnRegister` | reaction | NOT expressible (§2.2, §2.5) |
| `src/compositions/access/auth.ts:30` | `BootstrapAdminOnLogin` | reaction | NOT expressible (§2.2, §2.5) |
| `src/compositions/access/auth.ts:46` | `RepairInitialAdminRosterBootstrapOnLogin` | reaction | NOT expressible (§2.2, §2.5) |
| `src/compositions/access/auth.ts:66` | `RegisterInitialAdmin` | endpoint | NOT expressible (§2.2, §2.7) |
| `src/compositions/access/auth.ts:86` | `theUserNamed` | view | As is |
| `src/compositions/access/auth.ts:90` | `AcceptInvitation` | endpoint | NOT expressible (§2.2) |
| `src/compositions/access/auth.ts:105` | `Login` | endpoint | NOT expressible (§2.2) |
| `src/compositions/access/auth.ts:115` | `Logout` | endpoint | Concept change (§2.3) |
| `src/compositions/access/auth.ts:122` | `Me` | endpoint | NOT expressible (§2.4) |
| `src/compositions/access/auth.ts:132` | `Resolve` | endpoint | As is |
| `src/compositions/access/auth.ts:140` | `ChangePassword` | endpoint | NOT expressible (§2.2) |
| `src/compositions/access/capabilities.ts:1` | `FORUM` | constant | Concept change (§2.5) |
| `src/compositions/access/capabilities.ts:3` | `ADMIN_ROLE` | constant | As is |
| `src/compositions/access/capabilities.ts:4` | `INITIAL_ADMIN_CAPABILITIES` | constant | As is |
| `src/compositions/access/capabilities.ts:14` | `INITIAL_ROSTER_BOOTSTRAP_ROLE` | constant | As is |
| `src/compositions/access/capabilities.ts:15` | `INITIAL_ROSTER_BOOTSTRAP_CAPABILITIES` | constant | As is |
| `src/compositions/access/capabilities.ts:17` | `COURSE_STAFF_ROLE` | constant | As is |
| `src/compositions/access/capabilities.ts:18` | `STAFF_CAPABILITIES` | constant | As is |
| `src/compositions/access/invitations.ts:9` | `theInvitations` | former | As is |
| `src/compositions/access/invitations.ts:25` | `Invite` | endpoint | NOT expressible (§2.2) |
| `src/compositions/access/invitations.ts:45` | `EmailInvitationQueuesMail` | reaction | NOT expressible (§2.2) |
| `src/compositions/access/invitations.ts:70` | `List` | endpoint | As is |
| `src/compositions/access/policy.ts:7` | `mayModerate` | view | Concept change (§2.5) |
| `src/compositions/access/policy.ts:18` | `mayNotModerate` | view | Concept change (§2.5) |
| `src/compositions/access/policy.ts:25` | `mayAdminister` | view | Concept change (§2.5) |
| `src/compositions/access/policy.ts:36` | `mayNotAdminister` | view | Concept change (§2.5) |
| `src/compositions/access/policy.ts:45` | `mayManageRoster` | view | Concept change (§2.5) |
| `src/compositions/access/policy.ts:55` | `mayNotManageRoster` | view | Concept change (§2.5) |
| `src/compositions/access/policy.ts:65` | `mayManageAssignments` | view | Concept change (§2.5) |
| `src/compositions/access/policy.ts:75` | `mayNotManageAssignments` | view | Concept change (§2.5) |
| `src/compositions/access/policy.ts:85` | `mayViewAllSubmissions` | view | Concept change (§2.5) |
| `src/compositions/access/policy.ts:95` | `mayNotViewAllSubmissions` | view | Concept change (§2.5) |
| `src/compositions/access/policy.ts:105` | `mayManageGrades` | view | Concept change (§2.5) |
| `src/compositions/access/policy.ts:113` | `mayNotManageGrades` | view | Concept change (§2.5) |
| `src/compositions/access/policy.ts:123` | `mayViewAllGrades` | view | Concept change (§2.5) |
| `src/compositions/access/policy.ts:133` | `mayNotViewAllGrades` | view | Concept change (§2.5) |
| `src/compositions/access/policy.ts:143` | `mayManageLateDays` | view | Concept change (§2.5) |
| `src/compositions/access/policy.ts:153` | `mayNotManageLateDays` | view | Concept change (§2.5) |
| `src/compositions/access/policy.ts:163` | `mayManageStudentNotes` | view | Concept change (§2.5) |
| `src/compositions/access/policy.ts:173` | `mayNotManageStudentNotes` | view | Concept change (§2.5) |
| `src/compositions/access/policy.ts:182` | `mayViewStaffCalendar` | view | Concept change (§2.5) |
| `src/compositions/access/policy.ts:200` | `mayNotViewStaffCalendar` | view | Concept change (§2.5) |
| `src/compositions/access/policy.ts:214` | `mayPinInScope` | view | Concept change (§2.5) |
| `src/compositions/access/policy.ts:222` | `mayNotPinInScope` | view | Concept change (§2.5) |
| `src/compositions/access/policy.ts:230` | `isActiveStudent` | view | As is |
| `src/compositions/access/policy.ts:236` | `isActiveCourseMember` | view | As is |
| `src/compositions/access/policy.ts:242` | `isNotActiveStudent` | view | As is |
| `src/compositions/access/policy.ts:248` | `authored` | view | As is |
| `src/compositions/access/policy.ts:252` | `didNotAuthor` | view | As is |
| `src/compositions/access/policy.ts:258` | `mayEditPost` | view | As is |
| `src/compositions/access/policy.ts:270` | `mayNotEditPost` | view | As is |
| `src/compositions/access/roles.ts:10` | `theDefinedRoles` | former | As is |
| `src/compositions/access/roles.ts:21` | `theRolesHeldBy` | former | Concept change (§2.5) |
| `src/compositions/access/roles.ts:27` | `DefineRole` | endpoint | As is |
| `src/compositions/access/roles.ts:39` | `GrantRole` | endpoint | Concept change (§2.5) |
| `src/compositions/access/roles.ts:58` | `RevokeRole` | endpoint | Concept change (§2.5) |
| `src/compositions/access/roles.ts:77` | `RolesForUser` | endpoint | Concept change (§2.5) |
| `src/compositions/access/roles.ts:83` | `RoleCan` | endpoint | Concept change (§2.5) |
| `src/compositions/access/roles.ts:89` | `RoleGet` | endpoint | NOT expressible (§2.4) |
| `src/compositions/access/roles.ts:95` | `RoleList` | endpoint | As is |
| `src/compositions/access/session.ts:7` | `activeUser` | view | Concept change (§2.3) |
| `src/compositions/access/session.ts:11` | `InvalidSessionIsRejected` | reaction | Concept change (§2.3) |

### Course

| Source | Definition | Kind | Verdict |
| --- | --- | --- | --- |
| `src/compositions/course/assignments.ts:24` | `theAssignmentsOf` | former | As is |
| `src/compositions/course/assignments.ts:39` | `theAssignment` | view | As is |
| `src/compositions/course/assignments.ts:46` | `theStaffAssignments` | former | As is |
| `src/compositions/course/assignments.ts:102` | `PublishedAssignmentAssignsAudienceStudents` | reaction | NOT expressible (§2.2) |
| `src/compositions/course/assignments.ts:118` | `RevisedAssignmentAssignsNewAudienceStudents` | reaction | NOT expressible (§2.2) |
| `src/compositions/course/assignments.ts:140` | `ClaimedStudentSeatReceivesPublished` | reaction | NOT expressible (§2.2) |
| `src/compositions/course/assignments.ts:149` | `ReinstatedStudentSeatReceivesPublished` | reaction | NOT expressible (§2.2) |
| `src/compositions/course/assignments.ts:159` | `CreateDraft` | endpoint | Concept change (§2.6) |
| `src/compositions/course/assignments.ts:227` | `Revise` | endpoint | NOT expressible (§2.2, §2.6) |
| `src/compositions/course/assignments.ts:298` | `Publish` | endpoint | NOT expressible (§2.2) |
| `src/compositions/course/assignments.ts:312` | `Archive` | endpoint | As is |
| `src/compositions/course/assignments.ts:326` | `ForMe` | endpoint | As is |
| `src/compositions/course/assignments.ts:337` | `GetAssignment` | endpoint | As is |
| `src/compositions/course/assignments.ts:369` | `StaffSummary` | endpoint | As is |
| `src/compositions/course/assignments.ts:393` | `StaffList` | endpoint | As is |
| `src/compositions/course/assignments.ts:404` | `SetDueOverride` | endpoint | As is |
| `src/compositions/course/assignments.ts:418` | `ClearDueOverride` | endpoint | As is |
| `src/compositions/course/assignments.ts:432` | `Submit` | endpoint | NOT expressible (§2.2, §2.6) |
| `src/compositions/course/calendar.ts:16` | `theCalendarBetween` | former | As is |
| `src/compositions/course/calendar.ts:34` | `theDashboardSeatOf` | former | As is |
| `src/compositions/course/calendar.ts:60` | `theStaffDashboard` | former | As is |
| `src/compositions/course/calendar.ts:75` | `theStaffDashboardCounts` | former | As is |
| `src/compositions/course/calendar.ts:86` | `CalendarMe` | endpoint | As is |
| `src/compositions/course/calendar.ts:100` | `CalendarStaff` | endpoint | As is |
| `src/compositions/course/calendar.ts:114` | `LmsMe` | endpoint | As is |
| `src/compositions/course/calendar.ts:128` | `LmsStaffDashboard` | endpoint | As is |
| `src/compositions/course/grade-items.ts:6` | `PublishedAcceptingAssignmentGetsGradeItem` | reaction | NOT expressible (§2.2) |
| `src/compositions/course/grade-items.ts:12` | `RevisedAcceptingAssignmentEnsuresGradeItem` | reaction | NOT expressible (§2.2) |
| `src/compositions/course/grades.ts:28` | `theReleasedGradesOf` | former | As is |
| `src/compositions/course/grades.ts:41` | `theGradesOf` | former | As is |
| `src/compositions/course/grades.ts:52` | `theCriteriaOf` | former | As is |
| `src/compositions/course/grades.ts:63` | `theCriterionScoresOf` | former | As is |
| `src/compositions/course/grades.ts:77` | `theGradesOn` | former | As is |
| `src/compositions/course/grades.ts:88` | `theGradebookLearners` | former | As is |
| `src/compositions/course/grades.ts:100` | `theGradebook` | former | As is |
| `src/compositions/course/grades.ts:133` | `RemovedCriterionClearsScores` | reaction | NOT expressible (§2.2) |
| `src/compositions/course/grades.ts:139` | `GradesConfigureItem` | endpoint | Concept change (§2.6) |
| `src/compositions/course/grades.ts:153` | `GradesItem` | endpoint | Concept change (§2.6) |
| `src/compositions/course/grades.ts:185` | `GradesAddCriterion` | endpoint | Concept change (§2.6) |
| `src/compositions/course/grades.ts:199` | `GradesReviseCriterion` | endpoint | As is |
| `src/compositions/course/grades.ts:217` | `GradesRemoveCriterion` | endpoint | NOT expressible (§2.2) |
| `src/compositions/course/grades.ts:231` | `GradesCriterionScores` | endpoint | Concept change (§2.6) |
| `src/compositions/course/grades.ts:248` | `GradesRecord` | endpoint | Concept change (§2.6) |
| `src/compositions/course/grades.ts:291` | `GradesScoreCriterion` | endpoint | Concept change (§2.6) |
| `src/compositions/course/grades.ts:332` | `GradesRelease` | endpoint | Concept change (§2.6) |
| `src/compositions/course/grades.ts:346` | `GradesReleaseItem` | endpoint | NOT expressible (§2.2, §2.6) |
| `src/compositions/course/grades.ts:360` | `GradesRetract` | endpoint | Concept change (§2.6) |
| `src/compositions/course/grades.ts:374` | `GradesExcuse` | endpoint | Concept change (§2.6) |
| `src/compositions/course/grades.ts:388` | `GradesForMe` | endpoint | As is |
| `src/compositions/course/grades.ts:399` | `GradesForStudent` | endpoint | Concept change (§2.6) |
| `src/compositions/course/grades.ts:410` | `GradesForItem` | endpoint | Concept change (§2.6) |
| `src/compositions/course/grades.ts:421` | `GradesGradebook` | endpoint | As is |
| `src/compositions/course/grades.ts:432` | `GradesExport` | endpoint | As is |
| `src/compositions/course/late-days.ts:14` | `theLateDayBalanceOf` | former | As is |
| `src/compositions/course/late-days.ts:24` | `theLateDayUsesOn` | former | As is |
| `src/compositions/course/late-days.ts:33` | `theLateDayUsesOf` | former | As is |
| `src/compositions/course/late-days.ts:45` | `Policy` | endpoint | As is |
| `src/compositions/course/late-days.ts:66` | `ConfigurePolicy` | endpoint | As is |
| `src/compositions/course/late-days.ts:87` | `Grant` | endpoint | Concept change (§2.6) |
| `src/compositions/course/late-days.ts:102` | `Apply` | endpoint | Concept change (§2.6) |
| `src/compositions/course/late-days.ts:117` | `Change` | endpoint | Concept change (§2.6) |
| `src/compositions/course/late-days.ts:132` | `Cancel` | endpoint | Concept change (§2.6) |
| `src/compositions/course/late-days.ts:147` | `List` | endpoint | As is |
| `src/compositions/course/late-days.ts:161` | `Balance` | endpoint | Concept change (§2.6) |
| `src/compositions/course/late-days.ts:189` | `StaffChange` | endpoint | Concept change (§2.6) |
| `src/compositions/course/late-days.ts:215` | `StaffCancel` | endpoint | Concept change (§2.6) |
| `src/compositions/course/late-days.ts:241` | `ForAssignment` | endpoint | Concept change (§2.6) |
| `src/compositions/course/notes.ts:14` | `theStaffNotesOn` | former | As is |
| `src/compositions/course/notes.ts:59` | `theNotesShownTo` | former | As is |
| `src/compositions/course/notes.ts:91` | `theSeatDetailOf` | view | As is |
| `src/compositions/course/notes.ts:95` | `Write` | endpoint | Concept change (§2.6, §2.8) |
| `src/compositions/course/notes.ts:114` | `Revise` | endpoint | Concept change (§2.8) |
| `src/compositions/course/notes.ts:129` | `Resolve` | endpoint | As is |
| `src/compositions/course/notes.ts:144` | `Archive` | endpoint | As is |
| `src/compositions/course/notes.ts:159` | `Restore` | endpoint | As is |
| `src/compositions/course/notes.ts:174` | `Acknowledge` | endpoint | As is |
| `src/compositions/course/notes.ts:189` | `NotesList` | endpoint | Concept change (§2.6) |
| `src/compositions/course/notes.ts:203` | `NotesVisible` | endpoint | As is |
| `src/compositions/course/notes.ts:217` | `StudentsDetail` | endpoint | Concept change (§2.6) |
| `src/compositions/course/roster.ts:11` | `theSections` | former | As is |
| `src/compositions/course/roster.ts:23` | `theClassConfiguration` | view | As is |
| `src/compositions/course/roster.ts:28` | `theRoster` | former | As is |
| `src/compositions/course/roster.ts:43` | `thePendingRoster` | former | As is |
| `src/compositions/course/roster.ts:58` | `theDroppedRoster` | former | As is |
| `src/compositions/course/roster.ts:73` | `theSeatOf` | view | As is |
| `src/compositions/course/roster.ts:76` | `identityMatchedSeat` | view | As is |
| `src/compositions/course/roster.ts:84` | `StaffSeatGrantsCourseStaff` | reaction | NOT expressible (§2.2, §2.5) |
| `src/compositions/course/roster.ts:100` | `DroppedStaffSeatRevokesCourseStaff` | reaction | NOT expressible (§2.2, §2.5) |
| `src/compositions/course/roster.ts:109` | `ConfigureClass` | endpoint | As is |
| `src/compositions/course/roster.ts:125` | `ClassConfiguration` | endpoint | As is |
| `src/compositions/course/roster.ts:147` | `RosterMe` | endpoint | As is |
| `src/compositions/course/roster.ts:158` | `SectionsList` | endpoint | As is |
| `src/compositions/course/roster.ts:162` | `SectionsCreate` | endpoint | As is |
| `src/compositions/course/roster.ts:182` | `SectionsUpdate` | endpoint | As is |
| `src/compositions/course/roster.ts:200` | `ImportPreview` | endpoint | As is |
| `src/compositions/course/roster.ts:206` | `ImportSeats` | endpoint | NOT expressible (§2.2, §2.6) |
| `src/compositions/course/roster.ts:218` | `ClaimSeat` | endpoint | NOT expressible (§2.2) |
| `src/compositions/course/roster.ts:233` | `LinkUser` | endpoint | NOT expressible (§2.2, §2.6) |
| `src/compositions/course/roster.ts:247` | `RosterList` | endpoint | As is |
| `src/compositions/course/roster.ts:258` | `PendingRoster` | endpoint | As is |
| `src/compositions/course/roster.ts:269` | `DroppedRoster` | endpoint | As is |
| `src/compositions/course/roster.ts:280` | `DropSeat` | endpoint | NOT expressible (§2.2, §2.5) |
| `src/compositions/course/roster.ts:288` | `ReinstateSeat` | endpoint | NOT expressible (§2.2) |
| `src/compositions/course/roster.ts:300` | `MoveSection` | endpoint | Concept change (§2.6) |
| `src/compositions/course/submissions.ts:15` | `theLatestSubmission` | view | Concept change (§2.6) |
| `src/compositions/course/submissions.ts:22` | `theAttempts` | former | Concept change (§2.6) |
| `src/compositions/course/submissions.ts:37` | `theSubmissionsForAssignment` | former | Concept change (§2.6) |
| `src/compositions/course/submissions.ts:54` | `theAssignedPopulationForAssignment` | former | As is |
| `src/compositions/course/submissions.ts:71` | `theSubmissionsBy` | former | As is |
| `src/compositions/course/submissions.ts:85` | `Latest` | endpoint | Concept change (§2.6) |
| `src/compositions/course/submissions.ts:131` | `Attempts` | endpoint | Concept change (§2.6) |
| `src/compositions/course/submissions.ts:157` | `ForAssignment` | endpoint | Concept change (§2.6) |
| `src/compositions/course/submissions.ts:175` | `ForStudent` | endpoint | As is |

### Tasks

| Source | Definition | Kind | Verdict |
| --- | --- | --- | --- |
| `src/compositions/tasks/capabilities.ts:2` | `TASK_LIST_MEMBER_ROLE` | constant | As is |
| `src/compositions/tasks/capabilities.ts:5` | `TASK_LIST_MEMBER_CAPABILITY` | constant | As is |
| `src/compositions/tasks/capabilities.ts:7` | `TASK_LIST_MEMBER_CAPABILITIES` | constant | As is |
| `src/compositions/tasks/lists.ts:21` | `theTaskList` | former | Concept change (§2.9) |
| `src/compositions/tasks/lists.ts:46` | `theTaskListsOf` | former | Concept change (§2.9) |
| `src/compositions/tasks/lists.ts:76` | `OpenedTaskListAdmitsItsMembers` | reaction | NOT expressible (§2.2, §2.9) |
| `src/compositions/tasks/lists.ts:86` | `ExtendedTaskListAdmitsItsMembers` | reaction | NOT expressible (§2.2, §2.9) |
| `src/compositions/tasks/lists.ts:96` | `LeftMemberReleasesOpenTasks` | reaction | NOT expressible (§2.2) |
| `src/compositions/tasks/lists.ts:106` | `OpenList` | endpoint | NOT expressible (§2.2, §2.9) |
| `src/compositions/tasks/lists.ts:124` | `ExtendList` | endpoint | NOT expressible (§2.2, §2.9) |
| `src/compositions/tasks/lists.ts:154` | `LeaveList` | endpoint | NOT expressible (§2.2) |
| `src/compositions/tasks/lists.ts:170` | `MyLists` | endpoint | Concept change (§2.9) |
| `src/compositions/tasks/lists.ts:176` | `GetList` | endpoint | Concept change (§2.9) |
| `src/compositions/tasks/policy.ts:7` | `belongsToList` | view | As is |
| `src/compositions/tasks/policy.ts:19` | `doesNotBelongToList` | view | As is |
| `src/compositions/tasks/policy.ts:32` | `theListHolding` | view | As is |
| `src/compositions/tasks/policy.ts:38` | `mayActOnTask` | view | As is |
| `src/compositions/tasks/policy.ts:51` | `mayNotActOnTask` | view | As is |
| `src/compositions/tasks/tasks.ts:17` | `theTasksIn` | former | As is |
| `src/compositions/tasks/tasks.ts:53` | `theTasksAssignedTo` | former | As is |
| `src/compositions/tasks/tasks.ts:108` | `CreateTask` | endpoint | NOT expressible (§2.2) |
| `src/compositions/tasks/tasks.ts:133` | `RetimeTask` | endpoint | As is |
| `src/compositions/tasks/tasks.ts:147` | `AssignTask` | endpoint | As is |
| `src/compositions/tasks/tasks.ts:175` | `ReleaseTask` | endpoint | As is |
| `src/compositions/tasks/tasks.ts:187` | `CompleteTask` | endpoint | As is |
| `src/compositions/tasks/tasks.ts:199` | `ReopenTask` | endpoint | As is |
| `src/compositions/tasks/tasks.ts:211` | `CancelTask` | endpoint | As is |
| `src/compositions/tasks/tasks.ts:223` | `MyTasks` | endpoint | As is |

### Imported helpers and declarations

| Source | Definition | Kind | Verdict |
| --- | --- | --- | --- |
| `src/concepts.ts:43` | `registrations` | assembly | As is |
| `src/concepts.ts:79` | `learningConcepts` | assembly | As is |
| `src/concepts.ts:90` | `concepts` | assembly | As is |
| `src/concepts.ts:91` | `computations` | assembly | As is |
| `src/concepts.ts:94` | `mongoImplementations` | host helper | As is |
| `src/concepts.ts:97` | `CommonsConceptSet` | assembly type | As is |
| `src/computations/admin-setup.ts:4` | `setupSecretMatches` | computation | Concept change (§2.7) |
| `src/computations/mail-content.ts:3` | `escapeHtml` | helper | As is |
| `src/computations/mail-content.ts:11` | `invitationLink` | helper | Concept change (§2.7) |
| `src/computations/mail-content.ts:15` | `invitationMailText` | computation | Concept change (§2.7) |
| `src/computations/mail-content.ts:25` | `invitationMailHtml` | computation | Concept change (§2.7) |
| `src/computations/mail-content.ts:36` | `notificationMailText` | computation | Concept change (§2.7) |
| `src/computations/mail-content.ts:40` | `notificationMailHtml` | computation | Concept change (§2.7) |
| `src/computations/task-lists.ts:6` | `SEPARATOR` | helper constant | As is |
| `src/computations/task-lists.ts:8` | `canonical` | helper | As is |
| `src/computations/task-lists.ts:11` | `taskListMembers` | computation | As is |
| `src/computations/task-lists.ts:15` | `taskListKey` | computation | As is |
| `src/computations/task-lists.ts:19` | `taskListExtension` | computation | As is |
| `src/deployment.ts:3` | `configuredPublicOrigin` | host helper | As is |
| `src/deployment.ts:19` | `configuredAdminSetupSecretVerifier` | host helper | As is |
| `src/concepts/authenticating/password-verifier.ts:3` | `parameters` | helper constant | As is |
| `src/concepts/authenticating/password-verifier.ts:4` | `scrypt` | helper | As is |
| `src/concepts/authenticating/password-verifier.ts:10` | `dummyVerifier` | helper constant | As is |
| `src/concepts/authenticating/password-verifier.ts:19` | `isPasswordVerifier` | helper | As is |
| `src/concepts/authenticating/password-verifier.ts:35` | `passwordMatchesVerifier` | helper | As is |

## 2. Gaps and worked translations

Examples use Commons paths and UpperCamel spellings for error codes. Concept queries keep their names without the leading underscore. Proposed signatures are called out; these are draft readings, not compiler-tested files.

### 2.1 Application wiring (doubtful, no new runtime behavior)

`src/compositions/index.ts:6–11` and `src/concepts.ts:73–74`:

> `export const composition = { Access: Access.compositions, Course: Course.compositions, Forum: Forum.compositions, Tasks: Tasks.compositions };`  
> `TaskListMembership: roling,` / `TaskLists: categorizing,`

The grouping objects register definitions, not execution order or separate request namespaces. Keep the explicit paths, give declarations unique names such as `listInvitations` and `listLateDayUses`, and register Forum's files too. The two task instances must have their **own** state, not forward to the course or forum instances. Closest spelling (from v6, absent from v9's example):

```text
app Commons

concepts
  -- other concepts omitted
  Categorizing as TaskLists [Item = Tasking.Task]
  Roling as TaskListMembership [User = Authenticating.User, Context = TaskLists.Category]
```

**Minimal clarification:** put the existing `as` form in §2 and say how a file belongs to an app. If it is not inherited, two separately named concepts sharing their Rust implementation suffice functionally. The Mongo factory and exported TypeScript type aliases have no composition behavior.

### 2.2 Independent commits and request-linked reactions (NOT)

The old runtime delivers a declared refusal or fault from a descendant to the root request if it is still pending; an accepted answer wins, and invocation normally waits for the cascade within its deadline. See the engine tag `v1.0.0-beta.15`, `src/engine/boundary/invocation/funnel.ts:27–71` and `invoke.ts:415–445`. Commons' design notes explicitly describe earlier owner writes surviving later failures. This is not a demand to preserve Mongo internals or every race; it is a difference in what a *later modeled call* can undo and whether its outcome can reach the caller.

**Ordered request calls.** The following excerpts give the current commit boundaries:

| Source | Excerpt | Observable consequence of a later failure |
| --- | --- | --- |
| `access/auth.ts:72–75` (under `src/compositions/`) | `Authenticating.register(...)` → `Profiling.createProfile(...)` → `respond({ user })` | Registration and any bootstrap writes already made survive profile failure. |
| `access/auth.ts:95–102` | `Inviting.verify(...)` → `Authenticating.register(...)` → `Profiling.createProfile(...)` → `Inviting.claim(...)` | Profile failure leaves the account; a claim refusal can leave both account and profile. |
| `access/auth.ts:110–112, 145–147` | `Authenticating.authenticate(...)` → `Sessioning.start(...)`; `Authenticating.changePassword(...)` → `Sessioning.endAllForUser(...)` | Bootstrap/repair writes can survive session-start failure; revocation failure does not restore the password. |
| `course/assignments.ts:437–444` | `Posting.create(...)` → `Submitting.submit({ assignment, submitter: user, artifact: post, at })` | A failed recording does not remove the artifact or undo independently committed post reactions (`forum/posts.ts:47–52`, `forum/revisions.ts:44–48`). |
| `tasks/tasks.ts:111–119` | `Tasking.create({ ..., assignee: null, at })` → `TaskLists.assign({ item: task, category: list })` | A failed placement can leave an unassigned task without a list. For example, a surviving membership grant for a missing category passes the first check and placement refuses. |
| `tasks/lists.ts:110–119` | `TaskListMembership.ensureRole(...)` → `TaskLists.ensureCategory({ name: key, description: title })` | The role can survive a failed open; a successful open also triggers membership fan-out, even for an existing category. |

Closest v9 (ordinary answers, **not** failure-write parity):

```text
request registerInitialAdmin (setupSecret, username, password,
    displayName, email) at "/setup/register-admin"
  check setupSecretMatches (secret: setupSecret) otherwise Unauthorized
  check Authenticating.getUserCount () = 0 otherwise Conflict
  user = Authenticating.register (username, password, email)
  Profiling.createProfile (user, displayName, email)
  answer (user)

request acceptInvitation (invitation, temporaryPassword, username, password,
                          displayName) at "/auth/accept-invitation"
  verified = Inviting.verify (invitation, credential: temporaryPassword, channel: "email")
    on InvitationNotFound: fail InvitationInvalid
  email = verified.address
  user = Authenticating.register (username, password, email)
  Profiling.createProfile (user, displayName, email)
  Inviting.claim (invitation, credential: temporaryPassword, user)
    on InvitationNotFound: fail InvitationInvalid
  answer (user)

request login (username, password) at "/auth/login"
  user = Authenticating.authenticate (username, password)
  started = Sessioning.start (user, at: now)
  answer (started.session, started.expiresAt, user)

request changePassword (session, oldPassword, newPassword) at "/auth/changePassword"
  user = activeUser (session) otherwise Unauthorized
  Authenticating.changePassword (user, oldPassword, newPassword)
  Sessioning.endAllForUser (user)
  answer (user)

request submitAssignment (session, assignment, content) at "/assignments/submit"
  user = activeUser (session) otherwise Unauthorized
  check isActiveStudent (user) otherwise Forbidden
  post = Posting.create (author: user, content, at: now)
  submission = Submitting.submit (assignment, submitter: user, artifact: post, at: now)
  answer (submission)

request createTask (session, list, title, details: Details = "",
    startsAt, endsAt) at "/tasks/create"
  user = activeUser (session) otherwise Unauthorized
  check belongsToList (user, list) otherwise Forbidden
  task = Tasking.create (title, details, startsAt, endsAt, assignee: none, at: now)
  TaskLists.assign (item: task, category: list)
  answer (task)

request openList (session, members, title: Description = "") at "/tasklists/open"
  check exists activeUser (session) otherwise Unauthorized
  key = taskListKey (members)
  TaskListMembership.ensureRole (name: taskListMemberRole, capabilities: ["tasks:manage"])
  list = TaskLists.ensureCategory (name: key, description: title)
  answer (list)
```

`verify` returns both invitation and address; forward only the address. Its owner still checks the credential, unclaimed state and channel. Use a value-typed external invitation reference plus an owner lookup if the legacy input (e.g. literal `"missing"` in `tests/app/invitations-and-email.test.ts:84–94`) must reach `InvitationInvalid` rather than decode-time `BadInput`. The v9 handler shown covers **well-kinded** non-members. Secure generation and verification stay in the owners.

**Siblings and fan-out.** Below, paired source rules are combined where v9 permits it. The excerpts identify the part whose durability is lost. They also identify the endpoints inheriting that gap.

| Source (under `src/compositions/`) | Excerpt | Endpoint(s) inheriting the gap |
| --- | --- | --- |
| `access/auth.ts:14–64` | `ensureRole(...).responds({ role })` then `Roling.grant({ user, context: FORUM, role })`; on login the repair uses `INITIAL_ROSTER_BOOTSTRAP_ROLE` | `RegisterInitialAdmin`, `AcceptInvitation`, `Login` |
| `access/invitations.ts:34–38,45–68` | `Inviting.invite(...)` → `respond(...)`; reaction `compute(...invitationMailText...)`, `compute(...invitationMailHtml...)`, then `Mailing.enqueue({ key: invitation, ... })` | `Invite` (an invitation/resend stays recorded if enqueue fails). |
| `course/assignments.ts:102–157` | `_getActiveStudents(...)` / `_getPublishedForAudience({ audience: section })` then a separate `Assigning.assign({ assignment, assignee: user, at })` per match | `Publish`, `Revise`; also roster `ClaimSeat`, `LinkUser`, `ReinstateSeat` |
| `course/grade-items.ts:6–19` | `when(Assigning.publish(...))` / `when(Assigning.revise(...))` then `Itemizing.ensureItem({ item: assignment, label: title, maxPoints: 100 })` | `Publish`, `Revise` |
| `course/grades.ts:133–137,217–228` | `when(Itemizing.removeCriterion(...))` then `Grading.clearCriterionScores({ criterion })` | `GradesRemoveCriterion` |
| `course/roster.ts:84–107` | staff claim `Roling.ensureRole(...)` then `Roling.grant(...)`; staff drop `Roling.revoke(...)` if the role is held | `ClaimSeat`, `LinkUser`, `DropSeat` |
| `tasks/lists.ts:76–104` | `ensureCategory` / `renameCategory` → `ensureGrant` per profile; `revoke` → `Tasking.release({ task, at })` per open task of that member | `OpenList`, `ExtendList`, `LeaveList` |

Closest v9 for these rules is `after`, shown below. It preserves the trigger's commit, **not** a successful prefix of cases in the same run, nor the old request-linked delivery. Changing every `after` below to `when` restores a before-return dependency but makes the trigger and reaction writes roll back together. In particular, a refusal in a `when` becomes an internal fault; section 6 does not let a handler on the trigger catch it. Ignoring a refusal (e.g. a duplicate release) may be a useful intentional policy but is not the old refusal path.

```text
reaction BootstrapAdmin
  after Authenticating.register () : (user) or Authenticating.authenticate () : (user)
  context = Hosting.forum ()
  where Authenticating.getUserCount () = 1
  where not Roling.hasCapabilityHolder (context, capability: "administer")
  then
    role = Roling.ensureRole (name: adminRole, capabilities: initialAdminCapabilities)
    Roling.grant (user, context, role)

reaction RepairInitialAdminRosterBootstrapOnLogin
  after Authenticating.authenticate () : (user)
  context = Hosting.forum ()
  where Authenticating.getUserCount () = 1
  where Roling.hasCapability (user, context, capability: "administer")
  where not Roling.hasCapability (user, context, capability: "roster:manage")
  then
    role = Roling.ensureRole (name: initialRosterBootstrapRole, capabilities: ["roster:manage"])
    Roling.grant (user, context, role)

request inviteByEmail (session, email) at "/invitations/invite"
  user = activeUser (session) otherwise Unauthorized
  check mayAdminister (user) otherwise Forbidden
  recipient = Mailing.normalizeRecipient (recipient: email)
  issued = Inviting.invite (channel: "email", address: recipient, at: now)
  answer (issued.invitation, email: recipient, issued.created)

reaction EmailInvitationQueuesMail
  after Inviting.invite (channel, address, at) : (invitation, credential)
  where channel = "email"
  then Mailing.enqueue (key: invitation, recipient: address,
    subject: "Your Commons invitation", text: invitationMailText (invitation, credential),
    html: invitationMailHtml (invitation, credential), at)

reaction PublishedAssignmentAssignsAudienceStudents
  after Assigning.publish (at) : (assignment, audience, targets)
  for each student in Rostering.getActiveStudents ()
  where audience = Everyone or (audience = Targets and student.section in targets)
  then Assigning.assign (assignment, assignee: student.user, at)

reaction RevisedAssignmentAssignsNewAudienceStudents
  after Assigning.revise (at) : (assignment, status, audience, targets)
  where status = Published
  for each student in Rostering.getActiveStudents ()
  where audience = Everyone or (audience = Targets and student.section in targets)
  where not Assigning.isAssigned (assignment, assignee: student.user)
  then Assigning.assign (assignment, assignee: student.user, at)

reaction StudentSeatReceivesPublished
  after Rostering.claimSeat () : (kind, user, section)
     or Rostering.reinstateSeat () : (kind, user, section)
  where kind = "STUDENT" and exists user
  for each assignment in Assigning.getPublishedForAudience (audience: section)
  where not Assigning.isAssigned (assignment, assignee: user)
  then Assigning.assign (assignment, assignee: user, at: now)

reaction PublishedAcceptingAssignmentGetsGradeItem
  after Assigning.publish () : (assignment, acceptsSubmissions)
  where acceptsSubmissions
  detail = Assigning.getDetail (assignment)
  then Itemizing.ensureItem (item: assignment, label: detail.title, maxPoints: 100)

reaction RevisedAcceptingAssignmentEnsuresGradeItem
  after Assigning.revise (title) : (assignment, status, acceptsSubmissions)
  where status = Published and acceptsSubmissions
  then Itemizing.ensureItem (item: assignment, label: title, maxPoints: 100)

reaction RemovedCriterionClearsScores
  after Itemizing.removeCriterion () : (criterion)
  then Grading.clearCriterionScores (criterion)

reaction StaffSeatGrantsCourseStaff
  after Rostering.claimSeat (user: claimer) : (kind)
  context = Hosting.forum ()
  where kind = "STAFF"
  where not Roling.holdsRoleNamed (user: claimer, context, name: courseStaffRole)
  then
    role = Roling.ensureRole (name: courseStaffRole, capabilities: staffCapabilities)
    Roling.grant (user: claimer, context, role)

reaction DroppedStaffSeatRevokesCourseStaff
  after Rostering.dropSeat () : (kind, user: holder)
  context = Hosting.forum ()
  where kind = "STAFF" and exists holder
  role = Roling.getRoleByName (name: courseStaffRole)
  where role in Roling.getRoles (user: holder, context)
  then Roling.revoke (user: holder, context, role)

reaction TaskListAdmitsItsMembers
  after TaskLists.ensureCategory (name: key) : (category: list)
     or TaskLists.renameCategory (name: key) : (category: list)
  role = TaskListMembership.getRoleByName (name: taskListMemberRole)
  roster = taskListMembers (key)
  for each profile in Profiling.getProfilesOfRefs (users: roster)
  then TaskListMembership.ensureGrant (user: profile.user, context: list, role)

reaction LeftMemberReleasesOpenTasks
  after TaskListMembership.revoke (user, context)
  for each task in TaskLists.getItems (category: context)
  t = Tasking.getTask (task, at: now)
  where t.state = Open and t.assignee = user
  then Tasking.release (task, at: now)
```

For endpoints inheriting this gap, the closest request body is the ordinary v9 guarded call and answer: `Assigning.publish/revise` answer the returned `assignment`; `Itemizing.removeCriterion` answers the removed `criterion`; `Rostering.claimSeat/dropSeat/reinstateSeat` answer the returned **seat record**, not the input ID; `TaskListMembership.revoke` answers the input `list`. See §§2.5–2.9 for the guards and interesting variants. One-column trigger outputs such as the removed criterion can be forwarded after deletion: it is a Grading **parameter**, not a Grading-owned member. Rostering's `section` may be null: Everyone releases must still match. Staff reinstatement does not grant course-staff. Login's two heads are disjoint when evaluated on the same snapshot; two queued runs can instead let repair see a grant written by bootstrap. If taking the asynchronous approximation, carry trigger time for operations written with it and explicitly choose a clock policy for claim/drop/revoke rules using `now`. `after` changes the snapshot as well as error delivery.

**Loops inside owner actions.** `src/concepts/rostering/rostering.mongo.ts:165–189` loops over import rows, doing `await this.seats.insertOne(doc)` then `created.push(this.#row(doc))`; `src/concepts/grading/grading.mongo.ts:174–184` loops over drafts doing `await this.records.updateOne(...)` then `released.push({ learner: doc.learner, grade: doc._id })`. The callers are `course/roster.ts:206–215` and `course/grades.ts:346–357`. Approximations (ordinary success shape unchanged):

```text
request importRoster (session, rows) at "/roster/import"
  user = activeUser (session) otherwise Unauthorized
  check mayManageRoster (user) otherwise Forbidden
  imported = Rostering.importSeats (rows)
  answer (imported.created, imported.skipped)

request releaseGradeItem (session, item) at "/grades/release-item"
  user = activeUser (session) otherwise Unauthorized
  check mayManageGrades (user) otherwise Forbidden
  released = Grading.releaseItem (item, at: now)
  answer (released)
```

A later row's failure can leave a prefix of seats or released grades today. This is a property of the actual implementations, not a documented guarantee for all storage faults. If preserving it, factor each into a selection/parse plus a one-row owner action, with committed iteration and returned rows collected in order. Do not replace import with a precomputed filter that misses duplicates *within* that import.

**Minimal language change:** keep v9 transactions as default. Add an explicit, opt-in **committed step** that retains successful writes before continuing and retains their results in scope. To reproduce the causal rules, a committed step also needs **joined post-commit work**: run reactions on that success before the request settles, with an independent commit per legacy action/case, delivering eligible refusals/faults to the pending request without undoing previous commits. An ordered form of committed iteration that collects successful outputs is needed only if preserving the two owner loops. Specify head timing and what happens to other already-matched cases after a failure; simply adding a request `commit` after a `when` call, or an asynchronous `after each`, is insufficient. For the narrower goal of allowing a *known direct refusal* to leave a prefix, `on Code: commit error Code` already works. It does not catch faults, preserve cases within a failed `after` run, or join that run to the request. No concept should reach into another concept's storage to simulate this.

### 2.3 Session guard (concept change; timer accepted)

`src/compositions/access/session.ts:7–24`: `_getUser({ session })`; the unknown-session branch uses `no(activeUser({ session }))`; the expired-session branch does `Sessioning.end({ session })` before `respond({ error: "UNAUTHORIZED" })`. The old query already rejects expired tokens (`src/concepts/sessioning/sessioning.mongo.ts:45–53`), with an injected clock when no time is passed.

```text
view activeUser (session: Sessioning.Token) : optional (user)
  user = Sessioning.getUser (session, at: now)

request logout (session) at "/auth/logout"
  check exists activeUser (session) otherwise Unauthorized
  Sessioning.end (session)
  answer (ok: true)
```

Other session requests bind the user with `otherwise Unauthorized` (or just test existence). If immediate cleanup is wanted, insert `if Sessioning.isExpired (session, at: now)`, then `Sessioning.end (session)` and `commit error Unauthorized` in its block. The supported migration instead has a timer end expired sessions. **Minimal language change: none.** Keep tokens value-typed, use the secure token source, and run expiry checks against the flow instant. A timer belongs outside the language as drafted. Commons' HTTP edge separately rejects invalid cookies on almost all data routes, including composition requests without a session parameter (`src/edge.ts:9,37–62`); keep that edge policy, not a new universal DSL trigger.

### 2.4 Real no-answer paths (NOT for exact gateway answers)

`src/compositions/access/auth.ts:122–129`:

> `activeUser({ session }).is({ user }), Authenticating._getById({ user }).is({ username, email }), Profiling._getProfile({ user }).is({ profile })` … `respond({ user, username, email, profile })`

`src/compositions/access/roles.ts:89–93`:

> `receive({ role }).where(Roling._getRoleDetail({ role }).is({ name, capabilities })).then(respond({ name, capabilities }))`

A live session for an account with a missing profile (e.g. a partially completed registration), or `RoleGet` for an unknown role, has no matching answer branch. A successful cascade with no response ends in framework `TIMED_OUT` at the gateway (`v1.0.0-beta.15:invoke.ts:380–388,431–445`; the HTTP package maps that to `INTERNAL_ERROR`). Do not infer a domain not-found from a route or schema name. Closest v9 with **intentional differences on those paths**:

```text
request authMe (session) at "/auth/me"
  user = activeUser (session) otherwise Unauthorized
  account = Authenticating.getById (user) otherwise UserNotFound
  profile = Profiling.getProfile (user) otherwise ProfileNotFound
  answer (user, account.username, account.email, profile)

request roleGet (role) at "/roles/get"
  detail = Roling.getRoleDetail (role) otherwise RoleNotFound
  answer (detail.name, detail.capabilities)
```

**Minimal change:** Prefer deliberately standardizing both missing cases to explicit errors. If exact gateway outcome is mandatory, add an explicit framework-error ending (e.g. `fail framework TimedOut`, or a legacy-edge mapping for an explicitly named absence code). End immediately; do not introduce a language primitive that sleeps or silently omits an answer. Do not count speculative inconsistent snapshots as additional no-answer paths: e.g. in `GetAssignment`, the published-row test and detail read draw from the same assignments in the v9 transaction.

### 2.5 Forum identity is not the entire role API (concept change)

`src/compositions/access/policy.ts:7–43,182–228` checks `context: FORUM`, tests for no administrator, and ORs two scopes/capabilities for pin/calendar. `src/compositions/access/roles.ts:39–87` takes `user, context, role` from the client, calls `_denotedUser({ ref: user })` and `_denotedRole({ ref: role })` for grant/revoke, but uses **raw** `user` for `RoleCan`. The resolvers return `{ user: ref }` / `{ role: ref }` as fallback (`src/concepts/authenticating/authenticating.mongo.ts:128–134`, `src/concepts/roling/roling.mongo.ts:187–193`). `Roling.revoke` finds the grant directly and refuses `GrantNotFound`, not `RoleNotFound` (`roling.mongo.ts:94–101`).

The v6 Hosting pattern works for built-in policy alone. A closed union `Hosting.Forum or Conversing.Conversation` **alone** is lossy: arbitrary context keys and unresolved user strings are a supported part of the roles API, not erroneous identities to reject before permission checks. Use a course Roling interface with value parts `ContextKey` and `UserKey`; keep the task instance's binding separate. If using Hosting, let its forum identity map to the reserved key `"forum"`, and map recognized conversation and account IDs to their existing public keys. Keeping `"forum"` as a literal of `ContextKey` is also valid after this interface change; Hosting then serves only callers that need the identity. Resolve recognized account/role references *ID first, exact name second*. Preserve the unresolved user key as-is; return none from role resolution if neither exists. This does not authorize an unresolved key as a signed-in user.

```text
reaction StartedEnsuresForum
  when started
  then Hosting.ensureForum ()

view mayAdminister (user)
  context = Hosting.forumKey ()
  where Roling.hasCapability (user: userKey (user), context, capability: "administer")
     or not Roling.hasCapabilityHolder (context, capability: "administer")

view mayViewStaffCalendar (user)
  context = Hosting.forumKey ()
  who = userKey (user)
  where Roling.hasCapability (user: who, context, capability: "calendar:view-staff")
     or Roling.hasCapability (user: who, context, capability: "roster:manage")

view mayPinInScope (user, scope: ContextKey)
  who = userKey (user)
  where Roling.hasCapability (user: who, context: scope, capability: "pin")
     or Roling.hasCapability (user: who, context: Hosting.forumKey (), capability: "pin")

request grantRole (session, user: UserKey, context: ContextKey, role: RoleRef) at "/roles/grant"
  actor = activeUser (session) otherwise Unauthorized
  check mayAdminister (user: actor) otherwise Forbidden
  subject = Authenticating.denotedUserKey (ref: user)
  resolved = Roling.roleDenoted (ref: role) otherwise RoleNotFound
  grant = Roling.grant (user: subject, context, role: resolved)
  answer (grant)

request revokeRole (session, user: UserKey, context: ContextKey, role: RoleRef) at "/roles/revoke"
  actor = activeUser (session) otherwise Unauthorized
  check mayAdminister (user: actor) otherwise Forbidden
  subject = Authenticating.denotedUserKey (ref: user)
  resolved = Roling.roleDenoted (ref: role) otherwise GrantNotFound
  grant = Roling.revoke (user: subject, context, role: resolved)
  answer (grant)

view theRolesHeldBy (user: UserKey, context: ContextKey) : many (role)
  for each role in Roling.getRoles (user, context)

request rolesForUser (user: UserKey, context: ContextKey) at "/roles/forUser"
  subject = Authenticating.denotedUserKey (ref: user)
  answer (roles: theRolesHeldBy (user: subject, context))

request roleCan (user: UserKey, context: ContextKey, capability) at "/roles/can"
  answer (allowed: Roling.hasCapability (user, context, capability))
```

The bootstrap and staff rules in §2.2 show the simpler typed-Hosting draft; with legacy role keys substitute `Hosting.forumKey ()` and convert typed users using `userKey`. The missing-role revoke maps to `GrantNotFound` because no public action creates a grant for an undefined role or deletes a role while leaving its grant. The negative role policy views use the complements of their **total Boolean** queries, including the proper AND for a complemented OR. Moderation bypasses on **absence of an administer holder**, not on whether the caller is an administrator. `DropSeat` still calls `requireCapability` before the seat action; its later missing-seat refusal is generated by v9. Capabilities and role names must remain open strings (`DefineRole` accepts both), not closed classifications. **Minimal language change: none** for the compatibility model; say explicitly that the Hosting example is a typed domain redesign, not a complete replacement for every opaque context.

### 2.6 Course references, request defaults and refusal order (concept changes where marked)

* **Course records can hold unresolved keys.** `src/compositions/course/assignments.ts:438–443`: `Submitting.submit({ assignment, submitter: user, artifact: post, at })`. `course/grades.ts:144,260–268`: `Itemizing.configureItem({ item, label, maxPoints })`, `Grading.record({ learner, item, evidence, ... })`. `course/late-days.ts:93,108,123,138,199,225`: Banking calls take a supplied learner and/or assignment, without consulting its owner; the staff change/cancel paths do require an active learner. `course/roster.ts:238–240,304–306`: `Rostering.claimSeat({ seat, user: target })` / `Rostering.moveSection({ seat, section })`. In the actual Rostering implementation `moveSection` checks only the seat (`src/concepts/rostering/rostering.mongo.ts:243–250`); `importSeats` also accepts textual sections and kinds directly, including a missing section. `course/notes.ts:101–105,193–195,220–228` takes the supplied learner or user key for writing/reading; the source does not demand account existence.
* **Keep kind distinct from membership.** For well-kinded nonexistent references, ordinary concept parameters already suffice (no membership check): Submitting does not check assignment existence, Itemizing can configure an item key, Banking can hold a use for an assignment key, and Rostering can link an unknown account key. For **all** admitted legacy strings, use value-typed keys where the value itself is stored or queried. Resolve at the owner only when interpreting that value as a real member. Use the same legacy representation for cross-concept joins, including assignment targets vs. roster sections. Arguments that really identify owned objects (e.g. the seat in `moveSection`, a criterion in `removeCriterion`) can keep v9's owned checks. This is a concept/adapter change, not permission to forge identity kinds.
* **Checks must not move to decode.** `course/assignments.ts:181–224,250–295` reads `closeAt, targets`, defaults to `{ closeAt: null, targets: [] }`, and checks management permission first. `src/concepts/assigning/assigning.mongo.ts:63–74,149–156` rejects invalid audience *inside* the action; revision checks missing/archived assignment first. Decode the supplied audience as text and validate then classify inside Assigning (`Everyone/Targets` on outputs), rather than decoding it as a closed enum before authorization or status checks. Use textual target keys if accepting unrecognized target strings. Keep `kind` open. Similarly retain `ScoreOutOfRange`, lifecycle refusals, and the supplied feedback semantics in their owners.
* **Difference between keys and rows.** `course/roster.ts:200–215,218–244` returns preview rows with arbitrary CSV header names, import reports `created, skipped`, and claim/link answer the returned seat **document**. `src/concepts/rostering/rostering.mongo.ts:143–151,385–395` builds arbitrary-key rows and uses `_id` in seat documents, omitting `user` on unclaimed seats. These can be Rust value types at the interface (not DSL records with guessed column names); for preview keep the action or implement the same pure parser. A typed row for import can decode recognized fields without discarding preview columns. Use the same technique for class/section documents, submission detail, profile, and opaque feedback or evidence where needed. Keep lists ordered; do not turn release arrays or imported row lists into sets.

Closest v9, using the adjusted signatures at the permissive boundaries:

```text
request createAssignmentDraft (session, title, instructions, kind, availableAt, dueAt,
    optional closeAt, acceptsSubmissions, audience: AudienceText,
    targets: SectionRefs = []) at "/assignments/create-draft"
  user = activeUser (session) otherwise Unauthorized
  check mayManageAssignments (user) otherwise Forbidden
  assignment = Assigning.createDraft (author: user, title, instructions, kind,
    availableAt, dueAt, closeAt, acceptsSubmissions, audience, targets, at: now)
  answer (assignment)

request reviseAssignment (session, assignment, title, instructions, kind, availableAt, dueAt,
    optional closeAt, acceptsSubmissions, audience: AudienceText,
    targets: SectionRefs = []) at "/assignments/revise"
  user = activeUser (session) otherwise Unauthorized
  check mayManageAssignments (user) otherwise Forbidden
  revised = Assigning.revise (assignment, title, instructions, kind,
    availableAt, dueAt, closeAt, acceptsSubmissions, audience, targets, at: now)
  answer (revised.assignment)

request publishAssignment (session, assignment) at "/assignments/publish"
  user = activeUser (session) otherwise Unauthorized
  check mayManageAssignments (user) otherwise Forbidden
  published = Assigning.publish (assignment, at: now)
  answer (published.assignment)

request setDueOverride (session, assignment, assignee, dueAt) at "/assignments/set-due-override"
  user = activeUser (session) otherwise Unauthorized
  check mayManageAssignments (user) otherwise Forbidden
  check assignment in Assigning.Assignments otherwise ReleaseNotFound
  release = Assigning.setDueOverride (assignment, assignee, dueAt)
  answer (release)

request clearDueOverride (session, assignment, assignee) at "/assignments/clear-due-override"
  user = activeUser (session) otherwise Unauthorized
  check mayManageAssignments (user) otherwise Forbidden
  check assignment in Assigning.Assignments otherwise ReleaseNotFound
  release = Assigning.clearDueOverride (assignment, assignee)
  answer (release)

request recordGrade (session, learner: LearnerKey, item: AssignmentKey,
    optional evidence, score, feedback) at "/grades/record"
  user = activeUser (session) otherwise Unauthorized
  check mayManageGrades (user) otherwise Forbidden
  detail = Itemizing.getItem (item) otherwise GradeItemNotFound
  grade = Grading.record (learner, item, evidence, grader: user,
    score, outOf: detail.maxPoints, feedback, at: now)
  answer (grade)

request scoreCriterion (session, learner: LearnerKey, item: AssignmentKey,
    criterion, points, feedback) at "/grades/score-criterion"
  user = activeUser (session) otherwise Unauthorized
  check mayManageGrades (user) otherwise Forbidden
  c = Itemizing.getCriterion (criterion) otherwise CriterionNotFound
  check c.item = item otherwise CriterionNotFound
  criterionScore = Grading.scoreCriterion (learner, item, criterion, points,
    outOf: c.maxPoints, feedback)
  answer (criterionScore)

request removeCriterion (session, criterion) at "/grades/remove-criterion"
  user = activeUser (session) otherwise Unauthorized
  check mayManageGrades (user) otherwise Forbidden
  removed = Itemizing.removeCriterion (criterion)
  answer (criterion: removed)

request linkRosterUser (session, seat, user: UserKey) at "/roster/link-user"
  actor = activeUser (session) otherwise Unauthorized
  check mayManageRoster (user: actor) otherwise Forbidden
  linked = Rostering.claimSeat (seat, user)
  answer (linked.seat)

request moveRosterSection (session, seat, section: SectionRef) at "/roster/move-section"
  user = activeUser (session) otherwise Unauthorized
  check mayManageRoster (user) otherwise Forbidden
  moved = Rostering.moveSection (seat, section)
  answer (seat: moved)
```

`course/assignments.ts:404–429` forwards both override calls unchanged; `assigning.mongo.ts:240–263` checks the release pair, *not* assignment membership; `ReleaseNotFound` above repairs the generated v9 code for a missing assignment in reachable states (there is no assignment deletion in scope). `Itemizing.getItem` must look up an active **item key**, not an owned grade-item ID; no new membership check for grades/late-days/submissions. Unknown item vs. criterion-on-another-item both give `CriterionNotFound` on the criterion-scoring path (`course/grades.ts:291–330`); no answer or extra write on either path. **Minimal language change: none.** Use values for textual references and structured shapes. Keep normalization and open-domain validation after the existing gates.

### 2.7 Configured computations (concept change under a strict reading of purity)

`src/computations/admin-setup.ts:1–6`: `return passwordMatchesVerifier(secret, configuredAdminSetupSecretVerifier());`  
`src/computations/mail-content.ts:11–13,36–42`: `configuredPublicOrigin()` is used to form the registration and notification links. Both helpers read process configuration in `src/deployment.ts:3–8,19–28`; the setup verifier can be absent (disabled). The comparison itself and formatting are pure given those inputs.

```text
-- Using immutable host configuration bound at startup:
computation setupSecretMatches (secret: SetupSecret) : (matches: Flag)
computation invitationMailText (invitation: Inviting.Invitation,
    credential: Inviting.Credential) : (text: Mailing.Text)
computation invitationMailHtml (invitation: Inviting.Invitation,
    credential: Inviting.Credential) : (html: Mailing.Html)
computation notificationMailText (notification: Notifying.Notification) : (text: Mailing.Text)
computation notificationMailHtml (notification: Notifying.Notification) : (html: Mailing.Html)
```

Allow the app implementation to bind fixed, validated startup configuration to these methods, or expose `Deployment.publicOrigin ()` and a total `Deployment.setupSecretMatches (secret)` query supplied by a small read-only deployment concept. In the latter case pass the origin explicitly to the pure renderers. Do not publish the verifier in a literal or request answer; retain the owner-side verifier check and the same URL escaping, text and HTML. **Minimal clarification:** allow immutable host configuration as a computation dependency, or use the concept alternative with no grammar addition. This solves purity, not the partial-write gap in registration or invite.

### 2.8 Optional rows, joins, aggregates and required nulls (expressible except the noted signature changes)

**Access policy.** `src/compositions/access/policy.ts:248–283` uses `_getPost(...).is.not({ author: user })` and two branches for `mayNotEditPost`: not author and not trashed, **or** author, not trashed and locked. It is not the complement of `mayEditPost`: a missing post, trashed post or missing thread placement does not become a positive denial case by negating a lookup. Use probe signatures that are optional:

```text
view authored (user, post)
  where Posting.getPost (post).author = user

view didNotAuthor (user, post)
  author = Posting.getPost (post).author
  where author != user

view editablePlacement (post) : optional (conversation)
  node = Conversing.getNodeByItem (item: post)
  conversation = Conversing.getConversation (node)

view mayEditPost (user, post)
  where authored (user, post) and not Trashing.isTrashed (item: post)
  conversation = editablePlacement (post)
  where not Locking.isLocked (target: conversation)

view mayNotEditPost (user, post)
  where not Trashing.isTrashed (item: post)
  conversation = editablePlacement (post) otherwise none
  where didNotAuthor (user, post)
     or (authored (user, post) and exists conversation and Locking.isLocked (target: conversation))
```

**Assignment and calendar joins.** `course/assignments.ts:27–35,337–365` pairs a release with a published assignment, and explicitly answers `assignment: null` for not assigned/unpublished. `course/calendar.ts:19–31,77–83` joins each window item to assignment fields and counts applied late-day uses over all active students, not the number of students with a use:

```text
view theAssignmentsOf (student) : many (assignment, release, dueOverride, status)
  for each r in Assigning.getAssigned (assignee: student)
  p = Assigning.getDetail (r.assignment)
  where p.status = Published
  include assignment, release, dueOverride, status from r

request getAssignment (session, assignment) at "/assignments/get"
  user = activeUser (session) otherwise Unauthorized
  check isActiveStudent (user) otherwise Forbidden
  if assignment in Assigning.Assignments and Assigning.isAssigned (assignment, assignee: user)
    if let detail = theAssignment (assignment) where detail.status = Published
      answer (assignment: detail)
  answer (assignment: none)

view theCalendarBetween (start, end) : many (assignment, title, kind, availableAt, dueAt, closeAt, status)
  for each assignment in Assigning.getPublishedInWindow (start, end)
  detail = Assigning.getDetail (assignment)
  include title, kind, availableAt, dueAt, closeAt, status from detail

view appliedActiveUses () : many (use)
  for each student in Rostering.getActiveStudents ()
  for each u in Banking.getUses (learner: student.user)
  where u.status = Applied
  use = u.use

view theStaffDashboardCounts () : (assignments, gradeItems, lateDayUses)
  assignments = count (Assigning.getAssignments ())
  gradeItems = count (Itemizing.getItems ())
  lateDayUses = count (appliedActiveUses ())
```

`theAssignment` is a one-column optional view binding `detail = Assigning.getDetail (assignment)`; `StaffSummary` binds it with `otherwise none` and answers `summary: detail`. `theDashboardSeatOf` iterates zero or one seat but outputs a **list**, not a nullable row: use `view ... : many (...)`, bind the optional seat row, and project its fields. Rostering's seat-by-user query chooses active first, otherwise the newest matching seat; do not replace it with an active-only lookup.

**Grade projections.** `course/grades.ts:28–49,100–131` uses `whether(Itemizing._getItem(...).is({ label }))` and `whether(Grading._getGrade(...).is({ grade, score, status }))`. Missing labels or grades do **not** drop the grade/cell. `theGradebook` is one object, with learner rows ordered by roster name and one cell per active item per learner:

```text
view theReleasedGradesOf (learner) : many (item, grade, score, maxPoints, status, feedback, label)
  for each g in Grading.getGradesForLearner (learner)
  where g.status in [Released, Excused]
  i = Itemizing.getItem (g.item) otherwise none
  include item, grade, score, status, feedback from g
  maxPoints = g.outOf
  label = i.label otherwise none

view theGradebook () : (items, learners)
  items = Itemizing.getItems ()
  learners : many (learner, rosterName, email, section, cells)
    for each s in Rostering.getActiveStudents ()
    learner = s.user
    include rosterName, email, section from s
    cells : many (item, grade, score, status)
      for each i in items
      item = i.item
      g = Grading.getGrade (learner, item) otherwise none
      include grade, score, status from g
    order by rosterName
```

`theGradesOf` is the same projection without the status filter. In contrast, `theCriterionScoresOf` uses a normal lookup of criterion max points: if the criterion is gone, drop that score row. `GradesExport` really answers `csv: ""` after permission; no formatter is missing.

**Roster and notes.** `course/roster.ts:76–82,218–230` joins the profile email with the external-key seat and checks equality before claiming. `course/notes.ts:95–126` explicitly requires `followUpAt`; the owner accepts a date **or null** (`src/concepts/noting/noting.mongo.ts:64–67,104–114`). In v9 `optional followUpAt` would also admit omission. Use a required value with the existing nullable wire representation, and keep invalid visibility a concept refusal. Section create's `location` and `meetingPattern`, by contrast, default to null (`course/roster.ts:175–179)); those can be optional.

```text
view identityMatchedSeat (user, externalKey) : optional (seat)
  profile = Profiling.getProfileFields (user)
  match = Rostering.getSeatByExternalKey (externalKey)
  where profile.email = match.email
  seat = match.seat

request claimRosterSeat (session, externalKey) at "/roster/claim-seat"
  user = activeUser (session) otherwise Unauthorized
  seat = identityMatchedSeat (user, externalKey) otherwise SeatNotFound
  claimed = Rostering.claimSeat (seat, user)
  answer (claimed.seat)

request dropRosterSeat (session, seat) at "/roster/drop"
  user = activeUser (session) otherwise Unauthorized
  Roling.requireCapability (user: userKey (user), context: Hosting.forumKey (), capability: "roster:manage")
  dropped = Rostering.dropSeat (seat)
  answer (dropped.seat)

request reinstateRosterSeat (session, seat) at "/roster/reinstate"
  user = activeUser (session) otherwise Unauthorized
  check mayManageRoster (user) otherwise Forbidden
  reinstated = Rostering.reinstateSeat (seat)
  answer (reinstated.seat)

request writeStudentNote (session, learner: LearnerKey, body, visibility, tags,
    followUpAt: NullableFollowUp) at "/students/notes/write"
  user = activeUser (session) otherwise Unauthorized
  check mayManageStudentNotes (user) otherwise Forbidden
  note = Noting.write (author: user, learner, body, visibility, tags, followUpAt, at: now)
  answer (note)
```

```text
request reviseStudentNote (session, note, body, visibility, tags,
    followUpAt: NullableFollowUp) at "/students/notes/revise"
  user = activeUser (session) otherwise Unauthorized
  check mayManageStudentNotes (user) otherwise Forbidden
  revised = Noting.revise (note, body, visibility, tags, followUpAt, at: now)
  answer (note: revised)
```

 `ClassConfiguration`, `RosterMe` and `StudentsDetail` use a bound optional read with `otherwise none`, answering **one nullable field**. The matching-email test uses exact equality, not normalization. No new seat-by-ID query is needed in v9. **Minimal change:** no new grammar required if app value types can decode JSON null as a present value; optionally document a required-nullable input annotation separately from omission.

**Hidden errors and correlated submission reads.** `course/late-days.ts:161–239` answers `NOT_FOUND` for a non-student target or an unauthorized caller, and preserves the balance shape; the staff mutations require management even for self. `course/submissions.ts:54–68,85–154,175–196` joins an assignee back to a release with the same assignment, and uses `NOT_FOUND` for inactive targets or a caller lacking permission to read another student's records. A lack of a submission on an allowed path answers `null` (or an empty attempts/rows list), not an error.

```text
request lateDayBalance (session, learner: LearnerKey) at "/late-days/balance"
  user = activeUser (session) otherwise Unauthorized
  check isActiveStudent (user: learner) otherwise NotFound
  check userKey (user) = learner or mayManageLateDays (user) otherwise NotFound
  answer (balance: theLateDayBalanceOf (learner))

request staffChangeLateDays (session, learner: LearnerKey,
    assignment: AssignmentKey, days) at "/late-days/staff-change"
  user = activeUser (session) otherwise Unauthorized
  check mayManageLateDays (user) and isActiveStudent (user: learner) otherwise NotFound
  use = Banking.change (learner, item: assignment, days)
  answer (use)

view theAssignedPopulationForAssignment (assignment) : many (assignee, rosterName, release, dueOverride, status)
  for each assignee in Assigning.getAssignees (assignment)
  seat = Rostering.getSeatByUser (user: assignee)
  for each r in Assigning.getAssigned (assignee)
  where r.assignment = assignment
  rosterName = seat.rosterName
  include release, dueOverride, status from r

view theSubmissionsForAssignment (assignment: AssignmentKey) : many (submitter, submitterName,
    submission, submittedAt, number, status)
  for each sub in Submitting.getSubmissionsForAssignment (assignment)
  seat = Rostering.getSeatByUser (user: sub.submitter)
  submitterName = seat.rosterName
  include submitter, submission, submittedAt, number, status from sub

request latestSubmission (session, assignment: AssignmentKey, submitter) at "/submissions/latest"
  user = activeUser (session) otherwise Unauthorized
  check isActiveStudent (user: submitter) otherwise NotFound
  check user = submitter or mayViewAllSubmissions (user) otherwise NotFound
  latest = theLatestSubmission (assignment, submitter) otherwise none
  answer (submission: latest)
```

`StaffCancel` has the same two guards as `StaffChange` and calls `Banking.cancel`. `Attempts` and `ForStudent` use the same guards as `Latest`, then answer their respective list fields. `ForAssignment` instead requires all-submissions permission (`Forbidden`), then reads both lists. Map an unresolved legacy assignment key to an empty allocated population when needed, without dropping any submissions stored under that key. The published-window query, task deadline and gradebook ordering need no new operator: preserve the source string/time comparison and stable ties in the respective value types. **Minimal change:** none to joins, absence, counts, or conditional guards.

### 2.9 Task-list keys, nested shape and permission order (concept change for legacy keys)

`src/computations/task-lists.ts:6–21` uses `[...new Set(members.filter((member) => member !== ""))].sort()`, joins by a space and splits the key back; extension unions old and new. `src/compositions/tasks/lists.ts:23–42,49–74` calls `taskListMembers` and reads `_getProfilesOf({ users: roster })` and `_getHoldersOfRoleNamed(...)`, separately. Unknown strings can contribute to the key without producing a profile row. Preserve the canonical key, ordered profile projection and grant order; don't construct a typed identity by splitting a string, or instead key by just the currently present profiles. A narrow Profiling `getProfilesOfRefs` query takes textual refs and returns real typed user IDs in the input order, skipping unknowns and repeats, as `_getProfilesOf` does (`src/concepts/profiling/profiling.mongo.ts:89–106`). If raw refs are intentionally retired, an alternative is an opaque typed member-set value rather than stringifying opaque IDs and trying to construct them in a pure function.

```text
computation taskListKey (members: MemberRefs) : (key: TaskLists.Name)
computation taskListMembers (key: TaskLists.Name) : (members: MemberRefs)
computation taskListExtension (key: TaskLists.Name, members: MemberRefs) : (enlarged: TaskLists.Name)
constant taskListMemberRole = "task-list-member"

view theTaskList (list, at) : optional (list, title, members, present, openTasks)
  detail = TaskLists.getCategoryDetail (category: list)
  title = detail.description
  members : many (user, displayName)
    for each p in Profiling.getProfilesOfRefs (users: taskListMembers (key: detail.name))
    include user, displayName from p
  present : many (user)
    for each user in TaskListMembership.getHoldersOfRoleNamed (context: list, name: taskListMemberRole)
  openTasks = count (for each task in TaskLists.getItems (category: list)
    where Tasking.getTask (task, at).state = Open)

view theTaskListsOf (user, at) : many (list, title, members, present, openTasks)
  for each list in TaskListMembership.getContextsOfRoleNamed (user, name: taskListMemberRole)
  found = theTaskList (list, at)
  include title, members, present, openTasks from found

request extendList (session, list, members: MemberRefs) at "/tasklists/extend"
  user = activeUser (session) otherwise Unauthorized
  check belongsToList (user, list) otherwise Forbidden
  detail = TaskLists.getCategoryDetail (category: list) otherwise NotFound
  enlarged = taskListExtension (key: detail.name, members)
  extended = TaskLists.renameCategory (category: list, name: enlarged)
  answer (list: extended)

request leaveList (session, list) at "/tasklists/leave"
  user = activeUser (session) otherwise Unauthorized
  check belongsToList (user, list) otherwise Forbidden
  role = TaskListMembership.getRoleByName (name: taskListMemberRole) otherwise RoleNotFound
  TaskListMembership.revoke (user, context: list, role)
  answer (list)

request getTaskList (session, list) at "/tasklists/get"
  user = activeUser (session) otherwise Unauthorized
  check belongsToList (user, list) otherwise Forbidden
  detail = theTaskList (list, at: now) otherwise none
  answer (list: detail, tasks: theTasksIn (list, at: now))
```

`MyLists` answers the view list in membership-query order. In `GetList`, an absent list former is **null**, not a forced row or a permission bypass. In `ExtendList`, non-membership wins over missing category, and a conflicting name still refuses rather than merging (`tasks/lists.ts:128–151`; `src/concepts/categorizing/categorizing.mongo.ts:43–53)). `LeaveList`'s missing-role fallback is unreachable in consistent state: a current allowed grant uses that sole role. These requests still have §2.2's partial-commit gap where marked.

`tasks/policy.ts:32–63` tests category membership first; no category is also a negative case. `tasks/tasks.ts:151–171` denies both a caller and a proposed assignee outside the list. It does **not** establish task membership before authorization:

```text
view mayActOnTask (user, task)
  list = theListHolding (task)
  where belongsToList (user, list)

view mayNotActOnTask (user, task)
  list = theListHolding (task) otherwise none
  where no list or doesNotBelongToList (user, list)

request assignTask (session, task, assignee) at "/tasks/assign"
  user = activeUser (session) otherwise Unauthorized
  list = theListHolding (task) otherwise Forbidden
  check belongsToList (user, list) otherwise Forbidden
  check belongsToList (user: assignee, list) otherwise Forbidden
  assigned = Tasking.assign (task, assignee, at: now)
  answer (task: assigned)
```

`TaskLists.getCategory` takes a foreign task parameter; only the final action takes an owned task. `theTasksIn` binds each optional `Tasking.getTask` row and orders by `endsAt`; `theTasksAssignedTo` starts with assigned rows, joins their list and filters by current membership before ordering the same way:

```text
view theTasksIn (list, at) : many (task, title, details, startsAt, endsAt, assignee, state,
    overdue, createdAt, updatedAt)
  for each task in TaskLists.getItems (category: list)
  t = Tasking.getTask (task, at)
  include title, details, startsAt, endsAt, assignee, state, overdue, createdAt, updatedAt from t
  order by endsAt

view theTasksAssignedTo (user, at) : many (task, list, listTitle, title, details, startsAt,
    endsAt, state, overdue, createdAt, updatedAt)
  for each t in Tasking.getAssigned (assignee: user, at)
  home = TaskLists.getCategory (item: t.task)
  list = home.category
  where belongsToList (user, list)
  listTitle = home.description
  include task, title, details, startsAt, endsAt, state, overdue, createdAt, updatedAt from t
  order by endsAt
```

`present : many (user)` keeps `[{"user": …}]`, not a list of bare IDs. **Minimal language change: none** other than documenting instance aliasing; key helpers are pure, and only the bridge from raw refs to profiles needs a concept query.

### 2.10 Wire compatibility (shared boundary, not counted once per route)

`src/assembly/http-policy.ts:111–121` sets `basePath: "/api"`, issues the session cookie from `session` and `expiresAt` on login and clears it on logout/password change; `src/edge.ts:37–62` gates protected POSTs before forwarding. Old primary IDs are UUID strings (e.g. `src/concepts/assigning/assigning.mongo.ts:96–102`); v9 §5 instead specifies tagged sequential IDs and `BadInput` at decode for malformed/wrong-kind identities.

Closest v9 is a normal named request with `at "/…"`, behind the existing HTTP policy, with edge adapters for legacy spellings and IDs. A known absence expressed in v9 as e.g. `check assignment in Assigning.Assignments otherwise ReleaseNotFound` only runs after successful decode; it does not repair a failed decode. Permissive legacy keys that are part of application semantics need the value contracts in §§2.5–2.6 and 2.9. Do not globally reinterpret `BadInput` as `NotFound`, add session parameters to formerly ungated **gateway** routes, or expose newly guessable IDs as a substitute for authorization. **Minimal change:** no composition grammar addition for an HTTP adapter. If literal UUID wire compatibility is itself a language requirement, v9 needs an explicit compatibility boundary (stable bidirectional mapping/raw ref decoding in the owner); current §5 alone cannot provide it.


## 3. Concept-side changes

1. **Sessioning:** use a secure-random token value; pass `now` to the live-user lookup; keep unknown and expired tokens indistinguishable in the answer. Schedule expired-token removal outside the composition language. Session/auth/password/mail credential operations remain owner-local; do not implement them using predictable identity numbers.
2. **Hosting/Roling:** if the forum needs its own identity, create it idempotently at startup. Preserve legacy role operations with value-typed context and account keys, stable conversions for real IDs and the reserved `"forum"` key, ID-first/name-second resolution, and an optional real-role resolver. Keep names and capabilities open. Independently instantiate the task variants; their grants and list state must not mix with course/forum state. A typed-only Hosting union is insufficient for the existing role API.
3. **Owned checks and optional reads:** declare actual probes as optional/many, including post, assignment, grade item, criterion, category, profile, preferred seat, session, and submission lookups. Declare genuine Boolean/count/terms/balance reads total. Remove replaced own-member not-found declarations; map generated codes at the call when old policy intentionally differs (e.g. invitation, override). Retain downstream missing-row policies and owner refusals; never add an existence prerequisite to a permissive foreign parameter.
4. **Course data contracts:** use value keys where legacy roster/assignment/grade/note/late-day/submission data admits arbitrary stored strings, with shared conversion for legitimate typed IDs. Keep assignment audience and note visibility validation at the owner after the original guards (and lifecycle checks); closed classifications are fine on outputs where the domain is actually closed. Keep open roster kinds, free-text task dates/roster keys as applicable, null defaults, and required-nullable `followUpAt`. Define Rust value types/serializers for seat/class/section documents, profile/submission/assignment detail, preview header maps, and nested import/release results; preserve list order, field names and explicit nulls versus omitted document keys.
5. **Task-list references:** retain canonical input strings and add a Profiling lookup by those refs returning legitimate user identities, in order, with missing profiles skipped. Keep list context identity stable across rename; do not use the mutable name as the grant key.
6. **Deployment config:** supply immutable validated startup configuration to app computations (clarify purity) or add a read-only Deployment concept. Keep secret-check material private while preserving disabled setup and mail URL/rendering behavior. No concept-side configuration change fixes the §2.2 commit gap.
7. **Only if retaining partial bulk writes with a language change:** split Rostering import and Grading bulk release into one-row callable operations with ordered results. This is not enough on its own: v9 would still wrap the steps in one transaction. Do not move cross-concept workflows into Rust concept implementations to conceal this mismatch.


## 4. Counts

| Group | Total | As is | Concept change | NOT expressible |
| --- | ---: | ---: | ---: | ---: |
| Top-level assembly | 5 | 5 | 0 | 0 |
| Access | 62 | 20 | 31 | 11 |
| Course | 113 | 63 | 31 | 19 |
| Tasks | 28 | 17 | 4 | 7 |
| Imported helpers and declarations | 25 | 19 | 6 | 0 |
| **All inventory rows** | **233** | **124** | **72** | **37** |

| Composition kind | Total | As is | Concept change | NOT expressible |
| --- | ---: | ---: | ---: | ---: |
| endpoint | 101 | 45 | 35 | 21 |
| reaction | 17 | 0 | 1 | 16 |
| view | 42 | 18 | 24 | 0 |
| former | 33 | 28 | 5 | 0 |
| **Compositions only** | **193** | **91** | **65** | **37** |

The **37** NOTs are **35** instances of the commit/outcome gap (including inherited endpoint effects and the two bulk-action cases) and **2** exact no-answer cases. Each declaration is counted once, even when paired in one translation or bearing multiple notes. Verification: source and current dependency-tag inspection, comparison with the checked-in examples/fixtures, and a static declaration-to-table cross-check. No build, test, or v9 compilation run; this is a draft-language sweep.
