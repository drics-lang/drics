import unittest

from shop.catalog import parse_catalog
from shop.inventory import low_stock, parse_stock, reserve
from shop.orders import Line, parse_orders


class CatalogTest(unittest.TestCase):
    def test_catalog_parsing(self):
        c = parse_catalog("sku,name,category,price_cents\nKB-01, Keyboard ,hardware,4999\n\nCB-02,USB cable,accessories,599\n")
        self.assertEqual(len(c), 2)
        self.assertEqual(c[0].name, "Keyboard")
        self.assertEqual(c[1].price, 599)
        with self.assertRaises(ValueError):
            parse_catalog("h\nKB-01,Keyboard,hardware")
        with self.assertRaisesRegex(ValueError, "^catalog line 2: bad price 'abc'$"):
            parse_catalog("h\nKB-01,Keyboard,hardware,abc")
        with self.assertRaises(ValueError):
            parse_catalog("h\nA,a,x,1\nA,b,x,2")


class StockTest(unittest.TestCase):
    def test_stock_and_reservations(self):
        s = parse_stock("sku,qty\nKB-01,5\nCB-02,0\n")
        self.assertEqual(s["KB-01"], 5)
        after = reserve(s, "KB-01", 2)
        self.assertEqual(after["KB-01"], 3)
        self.assertEqual(s["KB-01"], 5)
        with self.assertRaisesRegex(ValueError, "^not enough KB-01: have 5, need 6$"):
            reserve(s, "KB-01", 6)
        with self.assertRaisesRegex(ValueError, "^not enough ZZ-99: have 0, need 1$"):
            reserve(s, "ZZ-99", 1)
        self.assertEqual(low_stock(s, 3), [("CB-02", 0)])


class OrdersTest(unittest.TestCase):
    def test_order_parsing(self):
        os_ = parse_orders("id,customer,items,codes\nA1,ann,KB-01x2;CB-02x1,SAVE10;TENOFF\nA2,bo,ST-05x3,\n")
        self.assertEqual(len(os_), 2)
        self.assertEqual(os_[0].lines, [Line("KB-01", 2), Line("CB-02", 1)])
        self.assertEqual(os_[0].codes, ["SAVE10", "TENOFF"])
        self.assertEqual(os_[1].codes, [])
        with self.assertRaises(ValueError):
            parse_orders("h\nA1,ann,KB-01xx,")


if __name__ == "__main__":
    unittest.main()
