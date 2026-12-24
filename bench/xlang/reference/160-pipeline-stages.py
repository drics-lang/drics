from typing import Callable


def run_stages(items: list[str], stage_count: int, stage: Callable[[int, str], str], max_failures: int) -> list[str]:
    assert stage_count >= 0 and max_failures >= 1
    vals = list(items)
    failed = [None] * len(items)
    nfail = 0
    for k in range(stage_count):
        for i in range(len(vals)):
            if failed[i] is not None:
                continue
            try:
                vals[i] = stage(k, vals[i])
            except ValueError as e:
                failed[i] = (k, str(e))
                nfail += 1
                if nfail == max_failures:
                    raise ValueError(f"aborted at stage {k} on item {i}: {e}")
    return [f"ok {v}" if f is None else f"failed at stage {f[0]}: {f[1]}" for v, f in zip(vals, failed)]
