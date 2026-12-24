import unittest

from shop import checkout, inventory, loyalty, returns
from shop.model import DataError
from tests import helpers

RETURNS = """ref,customer,sku,qty,reason
R1,ann,KB-01,2,unwanted
R2,ben,MS-03,1,damaged
R3,zed,MS-03,1,late
R4,ann,NO-1,1,late
R5,ann,MS-03,1,bored
"""


class LoyaltyTest(unittest.TestCase):
    def test_parse_and_leaders(self):
        b = loyalty.parse_points("customer,points\nann,10\nben,30\ncat,10\n")
        self.assertEqual(loyalty.leaders(b, 2), [("ben", 30), ("ann", 10)])
        self.assertEqual(loyalty.add(b, "zed", 5)["zed"], 5)
        self.assertNotIn("zed", b)
        with self.assertRaises(DataError):
            loyalty.parse_points("h\nann,1\nann,2\n")

    def test_earned(self):
        ctx = helpers.context()
        stock = inventory.parse_stock(helpers.STOCK)
        gold = checkout.place(ctx, helpers.order("A", "ann", [("KB-01", 1)], ["TENOFF"]), stock).receipt
        self.assertEqual(loyalty.earned(gold), (4499 - 1000) // 100 * 2)
        basic = checkout.place(ctx, helpers.order("B", "cat", [("CB-02", 1)]), stock).receipt
        self.assertEqual(loyalty.earned(basic), 7)
        self.assertEqual(loyalty.points_event("cat", 7, 17), "POINTS cat +7 = 17")


class ReturnsTest(unittest.TestCase):
    def setUp(self):
        self.ctx = helpers.context()
        self.rets = returns.parse_returns(RETURNS)

    def test_checks(self):
        self.assertEqual([returns.check(self.ctx, r) for r in self.rets],
                         [None, None, "unknown customer zed", "unknown product NO-1", "unknown reason bored"])

    def test_refund_and_restock(self):
        stock = inventory.parse_stock(helpers.STOCK)
        rf = returns.refund(self.ctx, self.rets[0])
        self.assertEqual(rf.amount, 2 * 4499)
        self.assertEqual(returns.restock(stock, rf)["KB-01"].units, 12)
        dmg = returns.refund(self.ctx, self.rets[1])
        self.assertFalse(dmg.restock)
        self.assertEqual(returns.restock(stock, dmg)["MS-03"].units, 5)
        self.assertEqual(returns.refund_event(rf), "REFUND R1 ann KB-01 2 8998")

    def test_zero_qty(self):
        with self.assertRaises(DataError):
            returns.parse_returns("h\nR1,ann,KB-01,0,late\n")


if __name__ == "__main__":
    unittest.main()
