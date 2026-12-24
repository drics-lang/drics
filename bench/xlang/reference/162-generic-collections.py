from dataclasses import dataclass
from typing import Callable


@dataclass
class Sale:
    region: str
    product: str
    units: int
    price: int


def group_totals(sales: list[Sale], key: Callable[[Sale], str], amount: Callable[[Sale], int]) -> dict[str, int]:
    out: dict[str, int] = {}
    for s in sales:
        k = key(s)
        out[k] = out.get(k, 0) + amount(s)
    return out


def _ranked(totals):
    return sorted(totals.items(), key=lambda kv: (-kv[1], kv[0]))


def top_n(totals: dict[str, int], n: int) -> list[str]:
    assert n >= 0
    return [f"{k}={v}" for k, v in _ranked(totals)[:n]]


def sales_report(sales: list[Sale], key: Callable[[Sale], str], amount: Callable[[Sale], int], n: int) -> list[str]:
    assert n >= 0
    totals = group_totals(sales, key, amount)
    out = top_n(totals, n)
    rest = _ranked(totals)[n:]
    if rest:
        out.append(f"others={sum(v for _, v in rest)} groups={len(rest)}")
    out.append(f"total={sum(totals.values())}")
    return out
