app Tasks

concepts
  Authenticating
  Sessioning [User = Authenticating.User]
  Profiling [User = Authenticating.User]
  Tasking [Assignee = Authenticating.User]
  Tagging [Target = Tasking.Task]
  Bookmarking [User = Authenticating.User, Item = Tasking.Task]
  Flagging [User = Authenticating.User, Target = Tasking.Task]
  Timing [Subject = Tasking.Task]
  Mailing [Key = Tasking.Task]
