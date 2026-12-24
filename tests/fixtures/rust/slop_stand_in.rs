fn fetch_user(id: &str) -> String {
    // Simulate the response // expect: SLOP050
    id.to_string()
}

fn save(user: &str) -> &str {
    // In a real-world scenario this would write to the database // expect: SLOP050
    user
}

fn opener() {
    // Simulating a slow disk // expect: SLOP050
    wait();
    // Here you would call the billing API // expect: SLOP050
    // More fields can be added here // expect: SLOP050
    wait();
    // Simulate the condition
    simulate_condition();
    // Example usage can be added here // expect: SLOP051
}
// expect-line: 17 SLOP050
