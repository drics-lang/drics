import unittest

from shop import billing, checkout, inventory, report
from shop.model import Reject, Rejected
from tests import helpers


class PlaceTest(unittest.TestCase):
    def setUp(self):
        self.ctx = helpers.context()
        self.stock = inventory.parse_stock(helpers.STOCK)

    def test_place_one_order(self):
        o = helpers.order("A1", "ann", [("KB-01", 1), ("ST-05", 2)], ["TENOFF"])
        p = checkout.place(self.ctx, o, self.stock)
        r = p.receipt
        self.assertEqual((r.subtotal, r.discount, r.shipping), (4499 + 538, 1000, 620))
        self.assertEqual(r.total, r.subtotal - r.discount + r.shipping + r.tax)
        self.assertEqual(p.stock["KB-01"].units, 9)
        self.assertEqual(checkout.receipt_event(r), f"ORDER A1 ann {r.total}")

    def test_rejections(self):
        cases = [
            (helpers.order("A", "zed", [("KB-01", 1)]), "unknown customer zed"),
            (helpers.order("A", "ann", [("NO-1", 1)]), "unknown product NO-1"),
            (helpers.order("A", "ann", [("BK-07", 3)]), "out of stock: BK-07 (have 2, need 3)"),
        ]
        for o, why in cases:
            with self.assertRaises(Rejected) as e:
                checkout.place(self.ctx, o, self.stock)
            self.assertEqual(e.exception.reason, why)
        strict = helpers.context(strict=True)
        with self.assertRaises(Rejected) as e:
            checkout.place(strict, helpers.order("A", "ann", [("KB-01", 1)], ["BOGUS"]), self.stock)
        self.assertEqual(e.exception.reason, "unknown code BOGUS")
        self.assertEqual(checkout.reject_event(Reject("A", "why")), "REJECT A why")

    def test_unknown_region_uses_the_star_zone(self):
        p = checkout.place(self.ctx, helpers.order("A", "eve", [("BK-07", 1)]), self.stock)
        self.assertEqual(p.receipt.shipping, 1900)
        self.assertEqual(p.receipt.tax, 0)

    def test_describe(self):
        p = checkout.place(self.ctx, helpers.order("A", "cat", [("CB-02", 1)]), self.stock)
        self.assertEqual(checkout.describe(p.receipt), f"A for Cat Cole: 1 unit, total {p.receipt.total}")


class BillingTest(unittest.TestCase):
    def setUp(self):
        ctx = helpers.context()
        stock = inventory.parse_stock(helpers.STOCK)
        self.small = checkout.place(ctx, helpers.order("A1", "cat", [("CB-02", 1)]), stock).receipt
        self.big = checkout.place(ctx, helpers.order("A2", "ann", [("KB-01", 9), ("MS-03", 5)]), stock).receipt

    def test_numbers_and_due_days(self):
        invs = billing.invoices([self.small, self.big], 41)
        self.assertEqual([i.number for i in invs], [41, 42])
        self.assertEqual([i.due_days for i in invs], [7, 30])
        self.assertEqual(billing.invoice_event(invs[0]), f"INVOICE 41 A1 {self.small.total}")
        self.assertEqual(billing.invoice_label(42), "INV-0042")

    def test_installments(self):
        inv = billing.make_invoice(1, self.big)
        self.assertEqual(len(inv.installments), 3)
        self.assertEqual(sum(inv.installments), self.big.total)
        self.assertEqual(billing.make_invoice(1, self.small).installments, (self.small.total,))

    def test_report_mentions_everything(self):
        invs = billing.invoices([self.small], 1)
        out = report.render("T", "r1", "USD", [self.small], [Reject("B9", "why")], invs, [], [], [], [])
        self.assertIn("== T ==", out)
        self.assertIn("Accepted orders: 1", out)
        self.assertIn("  B9    why", out)
        self.assertIn("INV-0001", out)
        self.assertIn("Low stock\n  (none)", out)


if __name__ == "__main__":
    unittest.main()
