from dataclasses import dataclass


@dataclass
class Txn:
    kind: str
    src: str
    dst: str
    cents: int


def apply_txns(balances: dict[str, int], txns: list[Txn]) -> dict[str, int]:
    result = dict(balances)  # work on a copy; caller's dict is never changed
    for k, t in enumerate(txns, 1):
        if t.kind not in ("deposit", "withdraw", "transfer"):
            raise ValueError(f"txn {k}: unknown kind {t.kind}")
        if t.cents <= 0:
            raise ValueError(f"txn {k}: amount must be positive")

        if t.kind == "deposit":
            if t.dst not in result:
                raise ValueError(f"txn {k}: unknown account {t.dst}")
            result[t.dst] += t.cents

        elif t.kind == "withdraw":
            if t.src not in result:
                raise ValueError(f"txn {k}: unknown account {t.src}")
            if result[t.src] < t.cents:
                raise ValueError(f"txn {k}: insufficient funds in {t.src}")
            result[t.src] -= t.cents

        else:  # transfer
            if t.src not in result:
                raise ValueError(f"txn {k}: unknown account {t.src}")
            if t.dst not in result:
                raise ValueError(f"txn {k}: unknown account {t.dst}")
            if t.src == t.dst:
                raise ValueError(f"txn {k}: same account")
            if result[t.src] < t.cents:
                raise ValueError(f"txn {k}: insufficient funds in {t.src}")
            result[t.src] -= t.cents
            result[t.dst] += t.cents

    return result


if __name__ == "__main__":
    def raises(fn, msg):
        try:
            fn()
        except ValueError as e:
            return str(e) == msg
        return False

    b = {"a": 100, "b": 0}
    assert apply_txns(b, [Txn("transfer", "a", "b", 30), Txn("withdraw", "b", "", 10)]) == {"a": 70, "b": 20}
    assert b == {"a": 100, "b": 0}

    b = {"a": 5}
    assert raises(lambda: apply_txns(b, [Txn("withdraw", "a", "", 6)]), "txn 1: insufficient funds in a")

    b = {"a": 5}
    assert raises(lambda: apply_txns(b, [Txn("deposit", "", "a", 0)]), "txn 1: amount must be positive")

    b = {"a": 5}
    assert apply_txns(b, [Txn("withdraw", "a", "", 5)]) == {"a": 0}

    b = {"a": 5}
    assert raises(lambda: apply_txns(b, [Txn("transfer", "a", "a", 1)]), "txn 1: same account")

    b = {"a": 5}
    assert raises(lambda: apply_txns(b, [Txn("bogus", "a", "a", 1)]), "txn 1: unknown kind bogus")

    b = {"a": 5}
    assert raises(lambda: apply_txns(b, [Txn("deposit", "", "a", 1), Txn("withdraw", "a", "", 7)]),
                  "txn 2: insufficient funds in a")

    print("all tests passed")
