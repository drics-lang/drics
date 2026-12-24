import unittest

from shop.audit import batch_events
from shop.checkout import place_order, process_orders
from shop.report import money, render_report
from tests.helpers import order, test_catalog, test_stock


class CheckoutTest(unittest.TestCase):
    def test_placing_an_order(self):
        r, left = place_order(test_catalog(), test_stock(), order("A1", "KB-01x1;CB-02x3", "SAVE10"), 800)
        self.assertEqual((r.subtotal, r.discount, r.tax, r.total), (6796, 679, 489, 6606))
        self.assertEqual((left["KB-01"], left["CB-02"]), (4, 17))
        with self.assertRaisesRegex(ValueError, "^not enough BK-04: have 2, need 3$"):
            place_order(test_catalog(), test_stock(), order("A2", "BK-04x3", ""), 800)
        with self.assertRaisesRegex(ValueError, "^unknown SKU ZZ-01$"):
            place_order(test_catalog(), test_stock(), order("A3", "ZZ-01x1", ""), 800)

    def test_a_batch_is_all_or_nothing_per_order(self):
        os_ = [order("A1", "BK-04x1", ""), order("A2", "KB-01x1;BK-04x5", ""), order("A3", "BK-04x1", "")]
        b = process_orders(test_catalog(), test_stock(), os_, 800)
        self.assertEqual(len(b.receipts), 2)
        self.assertEqual(b.rejected, [("A2", "not enough BK-04: have 1, need 5")])
        self.assertEqual((b.stock["BK-04"], b.stock["KB-01"]), (0, 5))
        self.assertEqual(batch_events(os_, b), ["ORDER A1 test 3780", "REJECT A2 not enough BK-04: have 1, need 5",
                                                "ORDER A3 test 3780"])

    def test_report(self):
        os_ = [order("A1", "KB-01x1;CB-02x3", "SAVE10"), order("A2", "BK-04x9", "")]
        b = process_orders(test_catalog(), test_stock(), os_, 800)
        text = render_report(b, 3)
        self.assertIn("Orders: 1 accepted, 1 rejected\n", text)
        self.assertIn("Revenue: $66.06 (tax $4.89, discounts $6.79)\n", text)
        self.assertIn("Units sold:\n  CB-02: 3\n  KB-01: 1\n", text)
        self.assertIn("Low stock:\n  BK-04: 2\n", text)
        self.assertEqual(money(5), "$0.05")
        self.assertEqual(money(123456), "$1234.56")


if __name__ == "__main__":
    unittest.main()
