import os
import shutil
import tempfile
import unittest
from unittest import mock

from shop import app, audit, config, journal, settings, store
from shop.model import DataError

HERE = os.path.dirname(os.path.abspath(__file__))
DATA = os.path.join(os.path.dirname(HERE), "data")


class ConfigTest(unittest.TestCase):
    def test_defaults(self):
        with mock.patch.dict(os.environ, {}, clear=True):
            cfg = config.load()
        self.assertEqual((cfg.data_dir, cfg.audit_path, cfg.strict, cfg.currency),
                         ("data", "audit/audit.log", False, "USD"))

    def test_bad_values(self):
        with mock.patch.dict(os.environ, {"SHOP_STRICT": "yes"}, clear=True):
            with self.assertRaises(DataError):
                config.load()
        with mock.patch.dict(os.environ, {"SHOP_CURRENCY": "usd"}, clear=True):
            with self.assertRaises(DataError):
                config.load()

    def test_settings(self):
        with mock.patch.dict(os.environ, {"SHOP_N": "12", "SHOP_F": "1", "SHOP_BAD": "x"}, clear=True):
            self.assertEqual(settings.get_int("N", 1), 12)
            self.assertEqual(settings.get_int("MISSING", 3), 3)
            self.assertTrue(settings.flag("F"))
            self.assertEqual(settings.get("MISSING", "d"), "d")
            with self.assertRaises(DataError):
                settings.get_int("BAD", 1)


class FilesTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp()

    def tearDown(self):
        shutil.rmtree(self.dir)

    def test_audit_appends(self):
        path = os.path.join(self.dir, "a.log")
        audit.append_line(path, "ONE 1")
        journal.write(path, "TWO", "2")
        journal.write_lines(path, ["TWO 3"])
        self.assertEqual(audit.read_log(path), "ONE 1\nTWO 2\nTWO 3\n")
        self.assertEqual(journal.count(path, "TWO"), 2)

    def test_read_data(self):
        self.assertTrue(store.read_data(DATA, "catalog.csv").startswith("sku,"))
        with self.assertRaises(DataError):
            store.read_data(self.dir, "nope.csv")
        self.assertIsNone(store.read_optional(self.dir, "nope.csv"))


class JobTest(unittest.TestCase):
    """Runs the whole job on the sample data in a scratch folder."""

    def setUp(self):
        self.dir = tempfile.mkdtemp()
        shutil.copytree(DATA, os.path.join(self.dir, "data"))
        os.mkdir(os.path.join(self.dir, "audit"))
        self.cwd = os.getcwd()
        os.chdir(self.dir)

    def tearDown(self):
        os.chdir(self.cwd)
        shutil.rmtree(self.dir)

    def test_sample_run(self):
        with mock.patch.dict(os.environ, {"SHOP_RUN": "t1"}, clear=True):
            cfg = config.load()
            out = app.run(cfg)
        self.assertIn("Accepted orders: 9", out)
        self.assertIn("Rejected orders: 3", out)
        log = audit.read_log("audit/audit.log").splitlines()
        self.assertEqual(log[0], "RUN start t1")
        self.assertEqual(log[-1], "RUN end t1 accepted=9 rejected=3")
        self.assertEqual(sum(1 for l in log if l.startswith("INVOICE ")), 9)

    def test_bad_data_stops_the_job(self):
        with open("data/orders.csv", "a") as f:
            f.write("X1,ann,KB-01x,,standard\n")
        with mock.patch.dict(os.environ, {}, clear=True):
            with self.assertRaises(DataError):
                app.run(config.load())


if __name__ == "__main__":
    unittest.main()
