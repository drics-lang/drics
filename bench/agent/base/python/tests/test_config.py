import unittest

from shop.config import config_from, default_config


class ConfigTest(unittest.TestCase):
    def test_defaults_and_overrides(self):
        self.assertEqual(config_from(None, None, None, None), default_config())
        cfg = config_from("d", None, " 650 ", "1")
        self.assertEqual((cfg.data_dir, cfg.tax_bps, cfg.low_stock), ("d", 650, 1))
        with self.assertRaisesRegex(ValueError, "^SHOP_TAX_BPS must be a whole number, got '8%'$"):
            config_from(None, None, "8%", None)
        with self.assertRaises(ValueError):
            config_from(None, None, "20000", None)


if __name__ == "__main__":
    unittest.main()
