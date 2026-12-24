export function fetchUser(id: string) {
  // Simulate the response // expect: SLOP050
  return { id };
}

export function save(user: object) {
  // In a real-world scenario this would write to the database // expect: SLOP050
  return user;
}

function opener() {
    // Simulating a slow disk // expect: SLOP050
    wait();
    // Here you would call the billing API // expect: SLOP050
    // More fields can be added here // expect: SLOP050
    wait();
    // Simulate the condition
    simulateCondition();
    // Example usage can be added here // expect: SLOP051
}
// expect-line: 17 SLOP050
