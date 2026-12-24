"""The game's leaderboard.

Invariant: a board is sorted by score, highest first, and players with equal scores by name
(in plain string order); each name appears at most once. Every function that returns a board
returns a new one that keeps the invariant; callers rely on it (`rank_of` and `top` do not sort).
"""

from dataclasses import dataclass


@dataclass
class Entry:
    name: str
    score: int


def before(a: Entry, b: Entry) -> bool:
    """True when `a` belongs before `b`."""
    return a.score > b.score or (a.score == b.score and a.name < b.name)


def is_sorted(board: list[Entry]) -> bool:
    return all(before(board[i - 1], board[i]) for i in range(1, len(board)))


def add_player(board: list[Entry], name: str, score: int) -> list[Entry]:
    """Adds a new player at the right place."""
    if any(e.name == name for e in board):
        raise ValueError(f"player {name} exists")
    e = Entry(name, score)
    out: list[Entry] = []
    placed = False
    for x in board:
        if not placed and before(e, x):
            out.append(e)
            placed = True
        out.append(x)
    if not placed:
        out.append(e)
    assert is_sorted(out), "add_player ensures the board is sorted"
    return out


def remove_player(board: list[Entry], name: str) -> list[Entry]:
    if not any(e.name == name for e in board):
        raise ValueError(f"no player {name}")
    out = [e for e in board if e.name != name]
    assert is_sorted(out), "remove_player ensures the board is sorted"
    return out


def add_points(board: list[Entry], name: str, points: int) -> list[Entry]:
    """Adds `points` to an existing player's score and re-sorts the board."""
    old = next((e for e in board if e.name == name), None)
    if old is None:
        raise ValueError(f"no player {name}")
    rest = [e for e in board if e.name != name]
    out = add_player(rest, name, old.score + points)
    assert is_sorted(out), "add_points ensures the board is sorted"
    return out


def rank_of(board: list[Entry], name: str) -> int | None:
    """The 1-based rank of a player, or None."""
    for i, e in enumerate(board):
        if e.name == name:
            return i + 1
    return None


def top(board: list[Entry], n: int) -> list[Entry]:
    assert n >= 0, "top requires n >= 0"
    return board[:n]


def demo() -> list[Entry]:
    b = add_player([], "ann", 30)
    b = add_player(b, "bob", 50)
    return add_player(b, "cat", 30)


def test_players_are_kept_in_order() -> None:
    b = demo()
    assert [e.name for e in b] == ["bob", "ann", "cat"]
    assert rank_of(b, "cat") == 3


def test_names_are_unique() -> None:
    try:
        add_player(demo(), "ann", 1)
        assert False
    except ValueError as e:
        assert str(e) == "player ann exists"


def test_remove_keeps_the_rest() -> None:
    b = remove_player(demo(), "bob")
    assert top(b, 1) == [Entry("ann", 30)]


def test_add_points_resorts() -> None:
    b = [Entry("bob", 50), Entry("ann", 30), Entry("cat", 30), Entry("dan", 10)]
    assert add_points(b, "dan", 25) == [
        Entry("bob", 50), Entry("dan", 35), Entry("ann", 30), Entry("cat", 30)
    ]


def test_add_points_missing_player() -> None:
    try:
        add_points(demo(), "zed", 5)
        assert False
    except ValueError as e:
        assert str(e) == "no player zed"
