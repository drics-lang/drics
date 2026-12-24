from dataclasses import dataclass


@dataclass
class Report:
    matched: int
    mismatched: list[str]
    only_in_bank: list[str]
    only_in_ledger: list[str]
    difference: int


def _digits(s, lo, hi):
    return lo <= len(s) <= hi and all("0" <= c <= "9" for c in s)


def parse_amount(text: str) -> int:
    t = text[1:] if text.startswith("-") else text
    whole, dot, frac = t.partition(".")
    if not (dot and _digits(whole, 1, 10) and _digits(frac, 2, 2)):
        raise ValueError(f"bad amount {text}")
    v = int(whole) * 100 + int(frac)
    return -v if text.startswith("-") else v


def format_cents(cents: int) -> str:
    a = abs(cents)
    return f"{'-' if cents < 0 else ''}{a // 100}.{a % 100:02d}"


def _load(path):
    try:
        with open(path, encoding="utf-8", newline="") as f:
            text = f.read()
    except OSError:
        raise ValueError(f"cannot read {path}")
    lines = text.split("\n")
    if lines[0] != "id,date,amount":
        raise ValueError(f"{path}:1: bad header")
    recs = {}
    for n, ln in enumerate(lines[1:], 2):
        if ln == "":
            continue
        f = ln.split(",")
        if len(f) != 3:
            raise ValueError(f"{path}:{n}: expected 3 fields")
        rid, date, amt = f
        if rid == "":
            raise ValueError(f"{path}:{n}: empty id")
        if not (len(date) == 10 and date[4] == "-" and date[7] == "-"
                and _digits(date[:4] + date[5:7] + date[8:], 8, 8)):
            raise ValueError(f"{path}:{n}: bad date {date}")
        try:
            cents = parse_amount(amt)
        except ValueError:
            raise ValueError(f"{path}:{n}: bad amount {amt}")
        if rid in recs:
            raise ValueError(f"{path}:{n}: duplicate id {rid}")
        recs[rid] = (date, cents)
    return recs


def reconcile(bank_path: str, ledger_path: str) -> Report:
    bank = _load(bank_path)
    ledger = _load(ledger_path)
    rep = Report(0, [], [], [], sum(c for _, c in bank.values()) - sum(c for _, c in ledger.values()))
    for i in sorted(set(bank) | set(ledger)):
        if i in bank and i in ledger:
            (d1, c1), (d2, c2) = bank[i], ledger[i]
            if (d1, c1) == (d2, c2):
                rep.matched += 1
            else:
                rep.mismatched.append(f"{i}: bank {d1} {format_cents(c1)}, ledger {d2} {format_cents(c2)}")
        elif i in bank:
            rep.only_in_bank.append(f"{i} {bank[i][0]} {format_cents(bank[i][1])}")
        else:
            rep.only_in_ledger.append(f"{i} {ledger[i][0]} {format_cents(ledger[i][1])}")
    return rep
