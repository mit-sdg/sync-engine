import { accounts } from "./accounts.ts";

const [root, output] = Bun.argv.slice(2);
const { constructConceptFloor } = await import(root + "/src/assembly/concept-floor.ts");
const { assembleCommons } = await import(root + "/src/assembly/application.ts");
const { FORUM, ADMIN_ROLE, INITIAL_ADMIN_CAPABILITIES } = await import(
  root + "/src/compositions/access/capabilities.ts"
);

const floor = await constructConceptFloor(process.env.MONGODB_URI);
try {
  const { Authenticating, Profiling, Roling } = assembleCommons(floor.instances).concepts;
  const users = [];
  for (const [index, account] of accounts.entries()) {
    const { username, password, email, displayName } = account;
    const { user } = await Authenticating.register({ username, password, email });
    await Profiling.createProfile({ user, displayName, email });
    if (index === 0) {
      const { role } = await Roling.ensureRole({
        name: ADMIN_ROLE,
        capabilities: INITIAL_ADMIN_CAPABILITIES,
      });
      await Roling.ensureGrant({ user, context: FORUM, role });
    }
    users.push(user);
  }
  await Bun.write(output, users.join("\n") + "\n");
  console.log("Commons accounts seeded:", users.length);
} finally {
  await floor.close();
}
