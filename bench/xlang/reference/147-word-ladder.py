from dataclasses import dataclass


@dataclass
class Ladder:
    steps: int
    ways: int


def _diff1(a, b):
    return len(a) == len(b) and sum(x != y for x, y in zip(a, b)) == 1


def one_letter_moves(word: str, words: list[str]) -> list[str]:
    return sorted({w for w in words if _diff1(word, w)})


def ladder(start: str, goal: str, words: list[str]) -> Ladder:
    if start == goal:
        return Ladder(1, 1)
    pool = {w for w in words if len(w) == len(start)}
    if goal not in pool:
        return Ladder(0, 0)
    dist = {start: 1}
    ways = {start: 1}
    frontier = [start]
    while frontier and goal not in dist:
        nxt = []
        for u in frontier:
            for i in range(len(u)):
                for ch in "abcdefghijklmnopqrstuvwxyz":
                    if ch == u[i]:
                        continue
                    v = u[:i] + ch + u[i + 1:]
                    if v not in pool:
                        continue
                    if v not in dist:
                        dist[v] = dist[u] + 1
                        ways[v] = 0
                        nxt.append(v)
                    if dist[v] == dist[u] + 1:
                        ways[v] += ways[u]
        frontier = nxt
    if goal not in dist:
        return Ladder(0, 0)
    return Ladder(dist[goal], ways[goal])
