from dataclasses import dataclass


@dataclass
class Row:
    team: str
    played: int
    won: int
    drawn: int
    lost: int
    scored: int
    conceded: int
    points: int


def _score(w):
    a, dash, b = w.partition("-")
    ok = lambda s: 1 <= len(s) <= 2 and all("0" <= c <= "9" for c in s)
    return (int(a), int(b)) if dash and ok(a) and ok(b) else None


def standings(results: str) -> list[Row]:
    rows: dict[str, Row] = {}
    matches = []
    for n, line in enumerate(results.split("\n"), 1):
        if line.strip(" ") == "":
            continue
        words = line.split()
        idx = [i for i, w in enumerate(words) if _score(w) is not None]
        if len(idx) != 1 or idx[0] == 0 or idx[0] == len(words) - 1:
            raise ValueError(f"line {n}: bad result")
        i = idx[0]
        home, away = " ".join(words[:i]), " ".join(words[i + 1:])
        g1, g2 = _score(words[i])
        if home == away:
            raise ValueError(f"line {n}: team plays itself")
        matches.append((home, away, g1, g2))
        for t, f, a in ((home, g1, g2), (away, g2, g1)):
            r = rows.setdefault(t, Row(t, 0, 0, 0, 0, 0, 0, 0))
            r.played += 1
            r.scored += f
            r.conceded += a
            if f > a:
                r.won += 1
                r.points += 3
            elif f == a:
                r.drawn += 1
                r.points += 1
            else:
                r.lost += 1
    base = lambda r: (-r.points, -(r.scored - r.conceded), -r.scored)
    groups: dict[tuple, set] = {}
    for r in rows.values():
        groups.setdefault(base(r), set()).add(r.team)
    h2h = {t: 0 for t in rows}
    for h, a, g1, g2 in matches:
        if base(rows[h]) == base(rows[a]):
            if g1 > g2:
                h2h[h] += 3
            elif g1 == g2:
                h2h[h] += 1
                h2h[a] += 1
            else:
                h2h[a] += 3
    return sorted(rows.values(), key=lambda r: base(r) + (-h2h[r.team], r.team))
