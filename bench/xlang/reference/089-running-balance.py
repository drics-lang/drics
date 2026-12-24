from dataclasses import dataclass


@dataclass
class Deposit:
    amount: int


@dataclass
class Withdraw:
    amount: int


@dataclass
class Fee:
    pass


Txn = Deposit | Withdraw | Fee


def running_balance(start: int, txns: list[Txn]) -> list[int]:
    bal = start
    out: list[int] = []
    for i, t in enumerate(txns, 1):
        if isinstance(t, Fee):
            nxt = bal - 25
        else:
            if t.amount <= 0:
                raise ValueError(f"bad amount at txn {i}")
            if isinstance(t, Deposit):
                nxt = bal + t.amount
            else:
                nxt = bal - t.amount - (25 if t.amount > 1000 else 0)
        if nxt < 0:
            raise ValueError(f"overdraft at txn {i}")
        bal = nxt
        out.append(bal)
    return out
