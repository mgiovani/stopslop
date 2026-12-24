def fetch_user(user_id):
    # Simulate the response # expect: SLOP050
    return {"id": user_id}


def save(user):
    # Replace with your actual database call # expect: SLOP050
    return user

def opener():
    # Simulating a slow disk # expect: SLOP050
    wait()
    # Here you would call the billing API # expect: SLOP050
    # More fields can be added here # expect: SLOP050
    wait()
    # Simulate the condition
    simulate_condition()
    # Example usage can be added here # expect: SLOP051
# expect-line: 16 SLOP050
