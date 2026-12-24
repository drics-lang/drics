from dataclasses import dataclass


@dataclass
class Txn:
    kind: str
    src: str
    dst: str
    cents: int


def apply_txns(balances: dict[str, int], txns: list[Txn]) -> dict[str, int]:
    result = dict(balances)
    for k, t in enumerate(txns, 1):
        def fail(msg: str):
            raise ValueError(f"txn {k}: {msg}")

        if t.kind not in ("deposit", "withdraw", "transfer"):
            fail(f"unknown kind {t.kind}")
        if t.cents <= 0:
            fail("amount must be positive")

        uses_src = t.kind in ("withdraw", "transfer")
        uses_dst = t.kind in ("deposit", "transfer")

        if uses_src and t.src not in result:
            fail(f"unknown account {t.src}")
        if uses_dst and t.dst not in result:
            fail(f"unknown account {t.dst}")
        if t.kind == "transfer" and t.src == t.dst:
            fail("same account")
        if uses_src and result[t.src] < t.cents:
            fail(f"insufficient funds in {t.src}")

        if uses_src:
            result[t.src] -= t.cents
        if uses_dst:
            result[t.dst] += t.cents
    return result
