import unittest

from shop import discounts, money, pricing, shipping, tax
from shop.model import Customer, Line, Rejected
from tests import helpers


class MoneyTest(unittest.TestCase):
    def test_bps_rounds_half_up(self):
        self.assertEqual(money.bps_of(10000, 888), 888)
        self.assertEqual(money.bps_of(50, 1000), 5)
        self.assertEqual(money.bps_of(5, 1000), 1)      # 0.5 -> 1
        self.assertEqual(money.bps_of(4, 1000), 0)      # 0.4 -> 0
        self.assertEqual(money.pct_of(4999, 10), 500)

    def test_fmt(self):
        self.assertEqual(money.fmt(0), "0.00")
        self.assertEqual(money.fmt(5), "0.05")
        self.assertEqual(money.fmt(123456), "1234.56")
        self.assertEqual(money.fmt(-5), "-0.05")
        self.assertEqual(money.fmt_cur(250, "EUR"), "EUR 2.50")

    def test_split_even(self):
        self.assertEqual(money.split_even(100, 3), [34, 33, 33])
        self.assertEqual(sum(money.split_even(99999, 7)), 99999)
        self.assertEqual(money.share(100, 1, 3), 33)
        self.assertEqual(money.share(100, 1, 0), 0)


class PricingTest(unittest.TestCase):
    def setUp(self):
        self.ctx = helpers.context()

    def test_tier_and_bulk(self):
        kb = self.ctx.catalog["KB-01"]
        self.assertEqual(pricing.unit_price(kb, "basic", 1), 4999)
        self.assertEqual(pricing.unit_price(kb, "gold", 1), 4499)
        self.assertEqual(pricing.unit_price(kb, "silver", 1), 4749)
        self.assertEqual(pricing.unit_price(kb, "gold", 10), 4364)

    def test_price_lines(self):
        lines = pricing.price_lines(self.ctx.catalog, [Line("KB-01", 2), Line("CB-02", 1)], "basic")
        self.assertEqual(pricing.subtotal(lines), 2 * 4999 + 799)
        self.assertEqual(pricing.total_weight(lines), 1860)
        with self.assertRaises(Rejected) as e:
            pricing.price_lines(self.ctx.catalog, [Line("NO-1", 1)], "basic")
        self.assertEqual(e.exception.reason, "unknown product NO-1")


class DiscountTest(unittest.TestCase):
    def setUp(self):
        self.ctx = helpers.context()

    def priced(self, items, tier="basic"):
        return pricing.price_lines(self.ctx.catalog, [Line(s, q) for s, q in items], tier)

    def test_codes_apply_in_order(self):
        lines = self.priced([("KB-01", 2)])
        o = helpers.order("A", "cat", [("KB-01", 2)], ["save10", "TENOFF"])
        self.assertEqual(discounts.apply(o, lines, False), 1000 + 1000)
        o = helpers.order("A", "cat", [("KB-01", 2)], ["TENOFF", "SAVE10"])
        self.assertEqual(discounts.apply(o, lines, False), 1000 + 900)

    def test_buy_get_and_category(self):
        lines = self.priced([("CB-02", 7), ("KB-01", 1)])
        self.assertEqual(discounts.apply(helpers.order("A", "cat", [], ["CABLES"]), lines, False), 2 * 799)
        self.assertEqual(discounts.apply(helpers.order("A", "cat", [], ["HW15"]), lines, False), 750)

    def test_duplicates_count_once_and_unknown_codes(self):
        lines = self.priced([("KB-01", 1)])
        self.assertEqual(discounts.apply(helpers.order("A", "cat", [], ["TENOFF", "tenoff"]), lines, False), 1000)
        self.assertEqual(discounts.apply(helpers.order("A", "cat", [], ["NOPE"]), lines, False), 0)
        with self.assertRaises(Rejected) as e:
            discounts.apply(helpers.order("A", "cat", [], ["TENOFF", "NOPE"]), lines, True)
        self.assertEqual(e.exception.reason, "unknown code NOPE")

    def test_discount_never_exceeds_the_goods(self):
        lines = self.priced([("ST-05", 1)])
        self.assertEqual(discounts.apply(helpers.order("A", "cat", [], ["TENOFF"]), lines, False), 299)

    def test_free_shipping(self):
        self.assertTrue(discounts.free_shipping(["shipfree"]))
        self.assertFalse(discounts.free_shipping(["SAVE10"]))


class TaxAndShippingTest(unittest.TestCase):
    def setUp(self):
        self.ctx = helpers.context()

    def test_tax_per_class_with_discount(self):
        ann = self.ctx.customers["ann"]
        lines = pricing.price_lines(self.ctx.catalog, [Line("KB-01", 1), Line("ST-05", 2)], ann.tier)
        # std 4499, reduced 2 * 269 = 538; discount 1000 shared: reduced 106, std 894
        self.assertEqual(tax.discount_shares(tax.class_totals(lines), 1000), {"reduced": 106, "std": 894})
        self.assertEqual(tax.order_tax(self.ctx.rates, ann, lines, 1000, 620),
                         money.bps_of(538 - 106, 400) + money.bps_of(4499 - 894, 888) + money.bps_of(620, 888))

    def test_exempt(self):
        fay = self.ctx.customers["fay"]
        lines = pricing.price_lines(self.ctx.catalog, [Line("KB-01", 1)], fay.tier)
        self.assertEqual(tax.order_tax(self.ctx.rates, fay, lines, 0, 500), 0)
        c = Customer("x", "X", "basic", "NY", False)
        self.assertEqual(tax.order_tax(self.ctx.rates, c, lines, 0, 0), 422)

    def test_shipping_costs(self):
        ny = shipping.zone_for(self.ctx.zones, "NY")
        self.assertEqual(shipping.cost(ny, 1000, "standard", 5000, False), 620)
        self.assertEqual(shipping.cost(ny, 1001, "standard", 5000, False), 740)
        self.assertEqual(shipping.cost(ny, 1001, "express", 5000, False), 1480)
        self.assertEqual(shipping.cost(ny, 1001, "pickup", 5000, False), 0)
        self.assertEqual(shipping.cost(ny, 1001, "standard", 10000, False), 0)
        self.assertEqual(shipping.cost(ny, 1001, "standard", 50, True), 0)
        self.assertEqual(shipping.cost(ny, 1001, "express", 50000, True), 1480)


if __name__ == "__main__":
    unittest.main()
