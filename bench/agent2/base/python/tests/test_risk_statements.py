import unittest

from shop import billing, checkout, inventory, risk, statements
from tests import helpers


class RiskTest(unittest.TestCase):
    def setUp(self):
        self.ctx = helpers.context()
        self.stock = inventory.parse_stock(helpers.STOCK)

    def placed(self, o):
        return checkout.place(self.ctx, o, self.stock).receipt

    def test_no_rules(self):
        o = helpers.order("A", "ann", [("KB-01", 1)])
        r = self.placed(o)
        self.assertEqual(risk.score(self.ctx, o, r), 0)
        self.assertIsNone(risk.held(self.ctx, o, r))
        self.assertEqual(risk.explain(self.ctx, o, r), "no risk rules met")

    def test_rules_add_up(self):
        o = helpers.order("A", "eve", [("ST-05", 20)], ["SAVE10", "TENOFF", "HW15", "CABLES"], "express")
        r = self.placed(o)
        self.assertEqual(risk.score(self.ctx, o, r), 75)
        self.assertEqual(risk.held(self.ctx, o, r), "held for review (score 75)")
        self.assertEqual(risk.explain(self.ctx, o, r), "express abroad +30, many codes +20, bulk line +25")
        self.assertEqual(risk.risk_event("A", 75), "HOLD A 75")

    def test_large_basic_order(self):
        o = helpers.order("A", "cat", [("KB-01", 7)])
        r = self.placed(o)
        self.assertEqual(risk.rules(self.ctx, o, r), [(40, "large basic order")])
        self.assertIsNone(risk.held(self.ctx, o, r))

    def test_zone_name(self):
        self.assertEqual(risk.zone_name(self.ctx, "NY"), "east")
        self.assertEqual(risk.zone_name(self.ctx, "XX"), "intl")


class StatementTest(unittest.TestCase):
    def test_statements(self):
        ctx = helpers.context()
        stock = inventory.parse_stock(helpers.STOCK)
        rs = [checkout.place(ctx, helpers.order(f"A{i}", c, [("CB-02", 1)]), stock).receipt
              for i, c in enumerate(["cat", "ann", "cat"])]
        sts = statements.statements(billing.invoices(rs, 1))
        self.assertEqual([(s.customer_name, s.invoices) for s in sts], [("Ann Ames", 1), ("Cat Cole", 2)])
        self.assertEqual(sts[1].total, 2 * rs[0].total)
        self.assertEqual(sts[0].latest_day, 30)
        out = statements.section(billing.invoices(rs, 1), "USD")
        self.assertEqual(out[0], "Statements: 2")
        self.assertTrue(out[2].startswith("  Cat Cole   2 invoices "))


if __name__ == "__main__":
    unittest.main()
