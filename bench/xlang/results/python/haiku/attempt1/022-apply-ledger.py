from dataclasses import dataclass


@dataclass
class Txn:
    kind: str
    amount: int


def apply_ledger(balance: int, txns: list[Txn]) -> int:  # raises ValueError on error
    current = balance
    for n, txn in enumerate(txns, start=1):
        if txn.kind not in ("deposit", "withdraw"):
            raise ValueError(f"txn {n}: unknown kind {txn.kind}")
        if txn.amount <= 0:
            raise ValueError(f"txn {n}: bad amount")
        if txn.kind == "withdraw":
            if txn.amount > current:
                raise ValueError(f"txn {n}: insufficient funds")
            current -= txn.amount
        else:
            current += txn.amount
    return current


if __name__ == "__main__":
    assert apply_ledger(100, [Txn(kind="deposit", amount=50), Txn(kind="withdraw", amount=30)]) == 120
    assert apply_ledger(0, []) == 0

    try:
        apply_ledger(10, [Txn(kind="withdraw", amount=20)])
    except ValueError as e:
        assert str(e) == "txn 1: insufficient funds"
    else:
        raise AssertionError("expected ValueError")

    try:
        apply_ledger(10, [Txn(kind="transfer", amount=5)])
    except ValueError as e:
        assert str(e) == "txn 1: unknown kind transfer"
    else:
        raise AssertionError("expected ValueError")

    try:
        apply_ledger(10, [Txn(kind="deposit", amount=0)])
    except ValueError as e:
        assert str(e) == "txn 1: bad amount"
    else:
        raise AssertionError("expected ValueError")

    print("all tests passed")
