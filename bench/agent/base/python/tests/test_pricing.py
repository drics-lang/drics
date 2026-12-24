import unittest

from shop.discounts import total_discount
from shop.pricing import price_line, subtotal, tax
from tests.helpers import test_catalog


class PricingTest(unittest.TestCase):
    def test_pricing_and_tax(self):
        l = price_line(test_catalog()[0], 2)
        self.assertEqual(l.total, 9998)
        self.assertEqual(tax(10000, 800), 800)
        self.assertEqual(tax(1, 5000), 1)
        self.assertEqual(tax(1, 4999), 0)

    def test_discounts(self):
        lines = [price_line(test_catalog()[2], 8), price_line(test_catalog()[1], 1)]
        self.assertEqual(subtotal(lines), 2599)
        self.assertEqual(total_discount(lines, ["SAVE10"]), 259)
        self.assertEqual(total_discount(lines, ["STICKERS"]), 500)
        self.assertEqual(total_discount(lines, ["STICKERS", "SAVE10"]), 500 + 209)
        self.assertEqual(total_discount(lines, ["TENOFF", "TENOFF", "TENOFF"]), 2599)
        with self.assertRaisesRegex(ValueError, "^unknown discount code nope$"):
            total_discount(lines, ["nope"])


if __name__ == "__main__":
    unittest.main()
