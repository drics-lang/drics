"""Cents: rounding by basis points, formatting, even splits.

All amounts are whole cents and never negative. Pure functions only.
"""


def bps_of(amount: int, bps: int) -> int:
    """``amount * bps / 10000``, rounded half up. 1 bps is 0.01%."""
    assert amount >= 0 and bps >= 0
    return (amount * bps + 5000) // 10000


def pct_of(amount: int, pct: int) -> int:
    """``pct`` percent of ``amount``, rounded half up."""
    return bps_of(amount, pct * 100)


def share(total: int, part: int, whole: int) -> int:
    """The share of ``total`` that ``part`` is of ``whole``, rounded down. 0 if ``whole`` is 0."""
    assert total >= 0 and part >= 0 and whole >= 0
    if whole == 0:
        return 0
    return total * part // whole


def split_even(total: int, n: int) -> list:
    """``total`` in ``n`` parts that differ by at most one cent, larger parts first."""
    assert total >= 0 and n > 0
    base, rest = total // n, total % n
    return [base + 1 if i < rest else base for i in range(n)]


def fmt(cents: int) -> str:
    """``1234`` as ``"12.34"``; ``-5`` as ``"-0.05"``."""
    sign = "-" if cents < 0 else ""
    c = abs(cents)
    frac = c % 100
    return f"{sign}{c // 100}.{'0' if frac < 10 else ''}{frac}"


def fmt_cur(cents: int, currency: str) -> str:
    """``fmt`` with the currency code in front: ``"USD 12.34"``."""
    return f"{currency} {fmt(cents)}"


def clamp(x: int, lo: int, hi: int) -> int:
    """``x`` limited to ``lo..hi``."""
    return max(lo, min(x, hi))
