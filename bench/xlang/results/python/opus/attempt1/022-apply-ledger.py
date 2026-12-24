from dataclasses import dataclass


@dataclass
class Txn:
    kind: str
    amount: int


def apply_ledger(balance: int, txns: list[Txn]) -> int:  # raises ValueError on error
    for n, txn in enumerate(txns, start=1):
        if txn.kind not in ("deposit", "withdraw"):
            raise ValueError(f"txn {n}: unknown kind {txn.kind}")
        if txn.amount <= 0:
            raise ValueError(f"txn {n}: bad amount")
        if txn.kind == "deposit":
            balance += txn.amount
        else:
            if txn.amount > balance:
                raise ValueError(f"txn {n}: insufficient funds")
            balance -= txn.amount
    return balance


if __name__ == "__main__":
    assert apply_ledger(100, [Txn("deposit", 50), Txn("withdraw", 30)]) == 120
    assert apply_ledger(0, []) == 0
    assert apply_ledger(10, [Txn("withdraw", 10)]) == 0

    def error_of(balance, txns):
        try:
            apply_ledger(balance, txns)
        except ValueError as e:
            return str(e)
        return None

    assert error_of(10, [Txn("withdraw", 20)]) == "txn 1: insufficient funds"
    assert error_of(10, [Txn("deposit", 1), Txn("foo", 0)]) == "txn 2: unknown kind foo"
    assert error_of(10, [Txn("withdraw", 0)]) == "txn 1: bad amount"
    print("ok")
