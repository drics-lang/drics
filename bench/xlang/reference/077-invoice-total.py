from dataclasses import dataclass


@dataclass
class Line:
    sku: str
    qty: int
    unit_cents: int


def invoice_total(lines: list[Line], coupon: str) -> int:
    subtotal = 0
    for i, ln in enumerate(lines, 1):
        if ln.qty < 1:
            raise ValueError(f"line {i}: bad quantity")
        if ln.unit_cents < 0:
            raise ValueError(f"line {i}: bad price")
        t = ln.qty * ln.unit_cents
        if ln.qty >= 10:
            t = t * 9 // 10
        subtotal += t
    if coupon == "":
        return subtotal
    if coupon == "SAVE5":
        return subtotal - 500 if subtotal >= 5000 else subtotal
    if coupon == "HALF":
        return subtotal // 2
    raise ValueError(f"unknown coupon {coupon}")
