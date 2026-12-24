from dataclasses import dataclass


@dataclass
class Txn:
    kind: str
    amount: int


def apply_ledger(balance: int, txns: list[Txn]) -> int:
    for n, t in enumerate(txns, 1):
        if t.kind not in ("deposit", "withdraw"):
            raise ValueError(f"txn {n}: unknown kind {t.kind}")
        if t.amount <= 0:
            raise ValueError(f"txn {n}: bad amount")
        if t.kind == "withdraw":
            if t.amount > balance:
                raise ValueError(f"txn {n}: insufficient funds")
            balance -= t.amount
        else:
            balance += t.amount
    return balance
