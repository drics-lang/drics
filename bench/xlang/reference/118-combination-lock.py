from enum import Enum, auto


class LockState(Enum):
    LOCKED = auto()
    UNLOCKED = auto()
    ALARM = auto()


def lock_trace(code: list[int], keys: list[int]) -> list[LockState]:
    for i, k in enumerate(keys):
        if k < -1 or k > 9:
            raise ValueError(f"bad key at {i}")
    state = LockState.LOCKED
    buf: list[int] = []
    failures = 0
    out = []
    for k in keys:
        if state == LockState.LOCKED:
            if k == -1:
                buf = []
            else:
                buf.append(k)
                if len(buf) == len(code):
                    if buf == code:
                        state = LockState.UNLOCKED
                        failures = 0
                    else:
                        failures += 1
                        if failures == 3:
                            state = LockState.ALARM
                    buf = []
        elif state == LockState.UNLOCKED:
            if k == -1:
                state = LockState.LOCKED
                buf = []
        out.append(state)
    return out
