import heapq


def assign_rooms(meetings: list[list[int]]) -> list[int]:
    for m in meetings:
        assert len(m) == 2 and 0 <= m[0] < m[1]
    order = sorted(range(len(meetings)), key=lambda i: (meetings[i][0], i))
    free, busy, rooms = [], [], 0
    out = [0] * len(meetings)
    for i in order:
        s, e = meetings[i]
        while busy and busy[0][0] <= s:
            heapq.heappush(free, heapq.heappop(busy)[1])
        if free:
            r = heapq.heappop(free)
        else:
            r = rooms
            rooms += 1
        out[i] = r
        heapq.heappush(busy, (e, r))
    return out


def rooms_needed(meetings: list[list[int]]) -> int:
    rooms = assign_rooms(meetings)
    return max(rooms) + 1 if rooms else 0
