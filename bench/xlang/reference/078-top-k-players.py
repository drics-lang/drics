from dataclasses import dataclass


@dataclass
class Score:
    name: str
    points: int
    time: int


def top_k(scores: list[Score], k: int) -> list[str]:
    best: dict[str, tuple[int, int]] = {}
    for s in scores:
        key = (-s.points, s.time)
        if s.name not in best or key < best[s.name]:
            best[s.name] = key
    ranked = sorted(best.items(), key=lambda kv: (kv[1][0], kv[1][1], kv[0]))
    return [name for name, _ in ranked[:k]]
