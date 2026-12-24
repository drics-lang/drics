import re
import sys

EMAIL = re.compile(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}")
ORDER = re.compile(r"\bORD-[0-9]{4}-[0-9]{6}\b", re.ASCII)
AMOUNT = re.compile(r"\$[0-9]+(\.[0-9]{2})?")


def main(path):
    try:
        with open(path, encoding="utf-8") as f:
            text = f.read()
    except OSError as e:
        print(e, file=sys.stderr)
        return 1
    emails = sorted({m.lower() for m in EMAIL.findall(text)}, key=lambda s: s.encode())
    orders = []
    for m in ORDER.finditer(text):
        if m.group(0) not in orders:
            orders.append(m.group(0))
    cents = 0
    for m in AMOUNT.finditer(text):
        whole, _, frac = m.group(0)[1:].partition(".")
        cents += int(whole) * 100 + (int(frac) if frac else 0)
    print(f"emails: {len(emails)}")
    for e in emails:
        print(e)
    print(f"orders: {len(orders)}")
    for o in orders:
        print(o)
    print(f"total: ${cents // 100}.{cents % 100:02d}")
    return 0


sys.exit(main(sys.argv[1]))
