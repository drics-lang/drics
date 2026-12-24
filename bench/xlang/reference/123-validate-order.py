from dataclasses import dataclass


@dataclass
class OrderLine:
    sku: str
    qty: int
    price: int


@dataclass
class Order:
    id: str
    customer: str
    lines: list[OrderLine]
    coupon: str


def validate_order(order: Order, stock: dict[str, int]) -> int:
    digits = order.id[4:]
    if not order.id.startswith("ORD-") or digits == "" or not all("0" <= c <= "9" for c in digits):
        raise ValueError("bad id")
    if order.customer.strip(" \t") == "":
        raise ValueError("missing customer")
    if not order.lines:
        raise ValueError("no lines")
    for n, line in enumerate(order.lines, 1):
        if line.qty < 1:
            raise ValueError(f"line {n}: bad quantity")
        if line.price < 0:
            raise ValueError(f"line {n}: bad price")
        if line.sku not in stock:
            raise ValueError(f"line {n}: unknown sku {line.sku}")
    wanted: dict[str, int] = {}
    for line in order.lines:
        wanted[line.sku] = wanted.get(line.sku, 0) + line.qty
    for sku, q in wanted.items():
        if q > stock[sku]:
            raise ValueError("not enough " + sku)
    subtotal = sum(line.qty * line.price for line in order.lines)
    if order.coupon == "":
        return subtotal
    if order.coupon == "SAVE10":
        return subtotal * 90 // 100
    if order.coupon == "FLAT500":
        if subtotal < 2000:
            raise ValueError("coupon not applicable")
        return subtotal - 500
    raise ValueError("bad coupon")
