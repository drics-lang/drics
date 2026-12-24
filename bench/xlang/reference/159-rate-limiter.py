import time


def rate_limit(times: list[int], limit: int, window: int) -> list[bool]:
    assert limit >= 1 and window >= 1
    for i in range(1, len(times)):
        if times[i] < times[i - 1]:
            raise ValueError(f"time goes backwards at index {i}")
    allowed = []
    head = 0
    out = []
    for t in times:
        while head < len(allowed) and allowed[head] <= t - window:
            head += 1
        if len(allowed) - head < limit:
            allowed.append(t)
            out.append(True)
        else:
            out.append(False)
    return out


def check_quota(history: list[int], limit: int, window: int) -> bool:
    assert limit >= 1 and window >= 1
    now = time.time_ns() // 1_000_000
    for i in range(1, len(history)):
        if history[i] < history[i - 1]:
            raise ValueError(f"history not sorted at index {i}")
    if any(u > now for u in history):
        raise ValueError("history in the future")
    return sum(1 for u in history if now - window < u <= now) < limit
