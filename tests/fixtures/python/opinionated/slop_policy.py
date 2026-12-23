"""Module docstring."""  # expect: OPN001


def load(path):
    """Load it."""  # expect: OPN001
    # expect: OPN002 the retry budget resets here because upstream drops idle sockets
    return path
