from dataclasses import dataclass


@dataclass
class Txn:
    kind: str
    src: str
    dst: str
    cents: int


def apply_txns(balances: dict[str, int], txns: list[Txn]) -> dict[str, int]:
    b = dict(balances)
    for k, t in enumerate(txns, 1):
        takes = t.kind in ("withdraw", "transfer")
        gives = t.kind in ("deposit", "transfer")
        if not takes and not gives:
            raise ValueError(f"txn {k}: unknown kind {t.kind}")
        if t.cents <= 0:
            raise ValueError(f"txn {k}: amount must be positive")
        if takes and t.src not in b:
            raise ValueError(f"txn {k}: unknown account {t.src}")
        if gives and t.dst not in b:
            raise ValueError(f"txn {k}: unknown account {t.dst}")
        if t.kind == "transfer" and t.src == t.dst:
            raise ValueError(f"txn {k}: same account")
        if takes:
            if b[t.src] < t.cents:
                raise ValueError(f"txn {k}: insufficient funds in {t.src}")
            b[t.src] -= t.cents
        if gives:
            b[t.dst] += t.cents
    return b
