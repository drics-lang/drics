"""Shared test data."""

from shop.catalog import Product
from shop.orders import Order, parse_item, split_list


def test_catalog() -> list[Product]:
    return [
        Product("KB-01", "Keyboard", "hardware", 4999),
        Product("CB-02", "USB cable", "accessories", 599),
        Product("ST-05", "Sticker pack", "accessories", 250),
        Product("BK-04", "Drics handbook", "books", 3500),
    ]


def test_stock() -> dict[str, int]:
    return {"KB-01": 5, "CB-02": 20, "ST-05": 40, "BK-04": 2}


def order(order_id: str, items: str, codes: str) -> Order:
    lines = []
    for i in split_list(items):
        try:
            lines.append(parse_item(i))
        except ValueError:
            pass
    return Order(order_id, "test", lines, split_list(codes))
