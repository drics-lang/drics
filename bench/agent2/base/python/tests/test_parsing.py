import unittest

from shop import catalog, inventory, orders, shipping, tax, text
from shop.model import DataError, Line
from tests import helpers


class TextTest(unittest.TestCase):
    def test_data_lines_skip_header_blank_and_comments(self):
        src = "a,b\n1,2\n\n# note\n 3,4 \n"
        self.assertEqual(text.data_lines(src), ["1,2", "3,4"])

    def test_fields_trims_and_counts(self):
        self.assertEqual(text.fields(" a , b ,c", 3, "x"), ["a", "b", "c"])
        with self.assertRaises(DataError) as e:
            text.fields("a,b", 3, "x")
        self.assertEqual(str(e.exception), "x: expected 3 fields, got 2: a,b")

    def test_nat(self):
        self.assertEqual(text.nat("007", "n"), 7)
        for bad in ("", "-1", "+1", " 1", "1.5", "x"):
            with self.assertRaises(DataError):
                text.nat(bad, "n")

    def test_yes_no(self):
        self.assertTrue(text.yes_no("yes", "e"))
        self.assertFalse(text.yes_no("no", "e"))
        with self.assertRaises(DataError):
            text.yes_no("Y", "e")

    def test_split_list_and_padding(self):
        self.assertEqual(text.split_list(" a; ;b ;", ";"), ["a", "b"])
        self.assertEqual(text.pad_left("7", 3), "  7")
        self.assertEqual(text.pad_right("ab", 4), "ab  ")
        self.assertEqual(text.pad_right("abcdef", 4), "abcdef")

    def test_checksum_changes_with_text(self):
        self.assertEqual(text.checksum(""), 0)
        self.assertNotEqual(text.checksum("ab"), text.checksum("ba"))


class CatalogTest(unittest.TestCase):
    def test_parse_catalog(self):
        cat = catalog.parse_catalog(helpers.CATALOG)
        self.assertEqual(len(cat), 5)
        self.assertEqual(cat["KB-01"].price, 4999)
        self.assertEqual(cat["ST-05"].tax_class, "reduced")
        self.assertEqual(catalog.skus_in(cat, "hardware"), ["KB-01", "MS-03"])

    def test_duplicate_sku(self):
        with self.assertRaises(DataError) as e:
            catalog.parse_catalog(helpers.CATALOG + "KB-01,Again,hardware,1,1,std\n")
        self.assertEqual(str(e.exception), "catalog: duplicate sku KB-01")

    def test_parse_customers(self):
        cs = catalog.parse_customers(helpers.CUSTOMERS)
        self.assertEqual(cs["ann"].tier, "gold")
        self.assertTrue(cs["fay"].exempt)
        self.assertIsNone(catalog.find_customer(cs, "zed"))

    def test_bad_tier(self):
        with self.assertRaises(DataError) as e:
            catalog.parse_customers("h\nx,X,platinum,NY,no\n")
        self.assertEqual(str(e.exception), "customers: unknown tier platinum for x")


class StockTest(unittest.TestCase):
    def test_reserve_all_or_nothing(self):
        stock = inventory.parse_stock(helpers.STOCK)
        left = inventory.reserve(stock, [Line("KB-01", 2), Line("KB-01", 1), Line("BK-07", 2)])
        self.assertEqual(left["KB-01"].units, 7)
        self.assertEqual(left["BK-07"].units, 0)
        self.assertEqual(stock["KB-01"].units, 10)

    def test_reserve_short(self):
        from shop.model import Rejected
        stock = inventory.parse_stock(helpers.STOCK)
        with self.assertRaises(Rejected) as e:
            inventory.reserve(stock, [Line("CB-02", 1), Line("BK-07", 3)])
        self.assertEqual(e.exception.reason, "out of stock: BK-07 (have 2, need 3)")
        with self.assertRaises(Rejected) as e:
            inventory.reserve(stock, [Line("ZZ-99", 1)])
        self.assertEqual(e.exception.reason, "out of stock: ZZ-99 (have 0, need 1)")

    def test_low_stock(self):
        stock = inventory.parse_stock(helpers.STOCK)
        self.assertEqual([i.sku for i in inventory.low_stock(stock)], ["MS-03"])
        self.assertEqual(inventory.total_units(stock), 157)


class OrdersTest(unittest.TestCase):
    def test_parse_orders(self):
        src = "h\nA1,ann,KB-01x2;CB-02x1,save10; TENOFF,standard\nA2,ben,BK-07x1,,pickup\n"
        os_ = orders.parse_orders(src)
        self.assertEqual([o.id for o in os_], ["A1", "A2"])
        self.assertEqual(os_[0].lines, (Line("KB-01", 2), Line("CB-02", 1)))
        self.assertEqual(os_[0].codes, ("save10", "TENOFF"))
        self.assertEqual(os_[1].codes, ())

    def test_bad_item(self):
        for bad in ("KB-01", "KB-01x0", "x2", "KB-01x-1"):
            with self.assertRaises(DataError) as e:
                orders.parse_orders(f"h\nA1,ann,{bad},,standard\n")
            self.assertEqual(str(e.exception), f'order A1: bad item "{bad}"')

    def test_bad_ship_and_duplicates(self):
        with self.assertRaises(DataError):
            orders.parse_orders("h\nA1,ann,KB-01x1,,drone\n")
        with self.assertRaises(DataError):
            orders.parse_orders("h\nA1,ann,KB-01x1,,pickup\nA1,ann,KB-01x1,,pickup\n")

    def test_merge_lines(self):
        merged = orders.merge_lines([Line("B", 1), Line("A", 2), Line("B", 3)])
        self.assertEqual(merged, (Line("B", 4), Line("A", 2)))


class TablesTest(unittest.TestCase):
    def test_rates(self):
        rates = tax.parse_rates(helpers.RATES)
        self.assertEqual(tax.rate_for(rates, "NY", "std"), 888)
        self.assertEqual(tax.rate_for(rates, "EU", "std"), 500)
        self.assertEqual(tax.rate_for(rates, "EU", "reduced"), 0)
        with self.assertRaises(DataError):
            tax.parse_rates(helpers.RATES + "NY,std,1\n")

    def test_zones_round_trip(self):
        zones = shipping.parse_zones(helpers.ZONES)
        self.assertEqual(shipping.parse_zones(shipping.encode_table(zones)), zones)
        self.assertEqual(shipping.zone_for(zones, "TX").zone, "intl")


if __name__ == "__main__":
    unittest.main()
