export const studentCount = 500;
export const password = "benchmark-only-2026";
export const accounts = Array.from({ length: studentCount + 1 }, (_, index) => {
  const name = String(index).padStart(3, "0");
  const username = index === 0 ? "benchadmin" : "student" + name;
  return {
    username,
    password,
    displayName: index === 0 ? "Benchmark Admin" : "Student " + name,
    email: username + "@example.test",
  };
});
