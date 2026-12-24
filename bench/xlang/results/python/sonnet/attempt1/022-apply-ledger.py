from dataclasses import dataclass


@dataclass
class Txn:
    kind: str
    amount: int


def apply_ledger(balance: int, txns: list[Txn]) -> int:  # raises ValueError on error
    for number, txn in enumerate(txns, start=1):
        if txn.kind not in ("deposit", "withdraw"):
            raise ValueError(f"txn {number}: unknown kind {txn.kind}")
        if txn.amount <= 0:
            raise ValueError(f"txn {number}: bad amount")
        if txn.kind == "deposit":
            balance += txn.amount
        else:
            if txn.amount > balance:
                raise ValueError(f"txn {number}: insufficient funds")
            balance -= txn.amount
    return balance
