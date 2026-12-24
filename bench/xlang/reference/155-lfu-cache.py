import heapq


def _run(capacity, ops):
    assert capacity >= 1
    val, cnt, last = {}, {}, {}
    heap = []  # (count, last, key), stale entries skipped
    out = []
    for t, op in enumerate(ops):
        w = op.split()
        k = int(w[1])
        if w[0] == "get":
            if k not in val:
                out.append(-1)
                continue
            out.append(val[k])
            cnt[k] += 1
        else:
            if k in val:
                cnt[k] += 1
            else:
                if len(val) >= capacity:
                    while True:
                        c, l, old = heapq.heappop(heap)
                        if old in val and cnt[old] == c and last[old] == l:
                            break
                    del val[old], cnt[old], last[old]
                cnt[k] = 1
            val[k] = int(w[2])
        last[k] = t
        heapq.heappush(heap, (cnt[k], t, k))
    return out, sorted(val, key=lambda k: (cnt[k], last[k]))


def lfu_gets(capacity: int, ops: list[str]) -> list[int]:
    return _run(capacity, ops)[0]


def lfu_order(capacity: int, ops: list[str]) -> list[int]:
    return _run(capacity, ops)[1]
