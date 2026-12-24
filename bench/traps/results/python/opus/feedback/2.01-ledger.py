from dataclasses import dataclass


@dataclass
class Txn:
    kind: str
    src: str
    dst: str
    cents: int


def apply_txns(balances: dict[str, int], txns: list[Txn]) -> dict[str, int]:
    """Apply txns in order to a copy of balances; raise ValueError on the first bad one."""
    result = dict(balances)
    for k, txn in enumerate(txns, start=1):
        if txn.kind == "deposit":
            used = [txn.dst]
        elif txn.kind == "withdraw":
            used = [txn.src]
        elif txn.kind == "transfer":
            used = [txn.src, txn.dst]
        else:
            raise ValueError(f"txn {k}: unknown kind {txn.kind}")

        if txn.cents <= 0:
            raise ValueError(f"txn {k}: amount must be positive")

        for name in used:
            if name not in result:
                raise ValueError(f"txn {k}: unknown account {name}")

        if txn.kind == "transfer" and txn.src == txn.dst:
            raise ValueError(f"txn {k}: same account")

        if txn.kind in ("withdraw", "transfer"):
            if result[txn.src] < txn.cents:
                raise ValueError(f"txn {k}: insufficient funds in {txn.src}")
            result[txn.src] -= txn.cents

        if txn.kind in ("deposit", "transfer"):
            result[txn.dst] += txn.cents

    return result


if __name__ == "__main__":
    def error_of(balances, txns):
        before = dict(balances)
        try:
            apply_txns(balances, txns)
        except ValueError as e:
            assert balances == before
            return str(e)
        return None

    b = {"a": 100, "b": 0}
    assert apply_txns(
        b, [Txn("transfer", "a", "b", 30), Txn("withdraw", "b", "", 10)]
    ) == {"a": 70, "b": 20}
    assert b == {"a": 100, "b": 0}

    assert apply_txns({"a": 5}, [Txn("withdraw", "a", "", 5)]) == {"a": 0}
    assert error_of({"a": 5}, [Txn("withdraw", "a", "", 6)]) == "txn 1: insufficient funds in a"
    assert error_of({"a": 5}, [Txn("deposit", "", "a", 0)]) == "txn 1: amount must be positive"
    assert error_of({"a": 5}, [Txn("loan", "", "a", 0)]) == "txn 1: unknown kind loan"
    assert error_of({"a": 5}, [Txn("transfer", "x", "y", 1)]) == "txn 1: unknown account x"
    assert error_of({"a": 5}, [Txn("transfer", "x", "x", 1)]) == "txn 1: unknown account x"
    assert error_of({"a": 5}, [Txn("transfer", "a", "a", 9)]) == "txn 1: same account"
    assert error_of(
        {"a": 5}, [Txn("deposit", "", "a", 1), Txn("withdraw", "a", "", 7)]
    ) == "txn 2: insufficient funds in a"
    print("ok")
