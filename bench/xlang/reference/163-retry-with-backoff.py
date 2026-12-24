from dataclasses import dataclass
from typing import Callable


@dataclass
class Policy:
    max_attempts: int
    base_delay: int
    max_delay: int
    budget: int


def retry_calls(call: Callable[[int], str], policy: Policy) -> list[str]:
    assert policy.max_attempts >= 1 and policy.base_delay >= 0 and policy.max_delay >= 0 and policy.budget >= 0
    log = []
    waited = 0
    d = policy.base_delay
    k = 1
    while True:
        try:
            v = call(k)
        except ValueError as e:
            m = str(e)
            if m.startswith("fatal:"):
                raise ValueError(f"fatal at attempt {k}: {m}")
            if k == policy.max_attempts:
                raise ValueError(f"gave up after {k} attempts: {m}")
            delay = min(d, policy.max_delay)
            if waited + delay > policy.budget:
                raise ValueError(f"budget exceeded at attempt {k}: {m}")
            log.append(f"attempt {k}: failed {m}, retry in {delay} ms")
            waited += delay
            if d < policy.max_delay:
                d *= 2
            k += 1
            continue
        log.append(f"attempt {k}: ok {v}")
        log.append(f"waited {waited} ms")
        return log
