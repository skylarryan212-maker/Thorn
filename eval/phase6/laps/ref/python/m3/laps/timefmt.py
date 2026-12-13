def clock(ms: int) -> str:
    """Format a lap time as m:ss.mmm."""
    minutes, rest = divmod(ms, 60_000)
    seconds, millis = divmod(rest, 1000)
    return f"{minutes}:{seconds:02}.{millis:03}"


def gap(ms: int) -> str:
    """Format a time difference as +s.mmm."""
    seconds, millis = divmod(ms, 1000)
    return f"+{seconds}.{millis:03}"
