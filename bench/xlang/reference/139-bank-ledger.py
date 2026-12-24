from dataclasses import dataclass


@dataclass
class Account:
    balance: int
    limit: int


@dataclass
class Report:
    results: list[str]
    balances: list[str]


def _digits(s):
    return s != "" and all("0" <= c <= "9" for c in s)


def parse_amount(s: str) -> int:
    whole, dot, frac = s.partition(".")
    if not (_digits(whole) and len(whole) <= 9) or dot and not (len(frac) == 2 and _digits(frac)):
        raise ValueError(f"bad amount {s}")
    return int(whole) * 100 + (int(frac) if dot else 0)


SHAPE = {"open": 3, "deposit": 3, "withdraw": 3, "transfer": 4, "close": 2}


def apply_op(bank: dict[str, Account], op: str) -> dict[str, Account]:
    w = [x for x in op.split(" ") if x != ""]
    if not w or w[0] not in SHAPE or len(w) != SHAPE[w[0]]:
        raise ValueError("bad command")
    verb = w[0]
    amount = 0
    if verb != "close":
        amount = parse_amount(w[-1])
        if verb != "open" and amount == 0:
            raise ValueError(f"bad amount {w[-1]}")
    b = {k: Account(v.balance, v.limit) for k, v in bank.items()}
    if verb == "open":
        if w[1] in b:
            raise ValueError(f"account exists {w[1]}")
        b[w[1]] = Account(0, amount)
        return b
    names = w[1:3] if verb == "transfer" else w[1:2]
    for n in names:
        if n not in b:
            raise ValueError(f"unknown account {n}")
    if verb == "transfer" and w[1] == w[2]:
        raise ValueError("same account")
    a = b[w[1]]
    if verb == "close":
        if a.balance != 0:
            raise ValueError(f"balance not zero {w[1]}")
        del b[w[1]]
    elif verb == "deposit":
        a.balance += amount
    else:
        if a.balance - amount < -a.limit:
            raise ValueError(f"insufficient funds {w[1]}")
        a.balance -= amount
        if verb == "transfer":
            b[w[2]].balance += amount
    return b


def _money(c):
    sign = "-" if c < 0 else ""
    c = abs(c)
    return f"{sign}{c // 100}.{c % 100:02d}"


def run_ledger(ops: list[str]) -> Report:
    bank = {}
    results = []
    for op in ops:
        try:
            bank = apply_op(bank, op)
            results.append("ok")
        except ValueError as e:
            results.append(f"error: {e}")
    return Report(results, [f"{n} {_money(bank[n].balance)}" for n in sorted(bank)])
