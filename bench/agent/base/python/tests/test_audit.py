import os
import unittest

from shop.audit import append_audit


class AuditTest(unittest.TestCase):
    def test_the_audit_log_is_appended_to(self):
        path = "audit/test-audit.log"
        with open(path, "w", encoding="utf-8") as f:
            f.write("")
        append_audit(path, ["A", "B"])
        append_audit(path, ["C"])
        with open(path, encoding="utf-8") as f:
            self.assertEqual(f.read(), "A\nB\nC\n")
        with self.assertRaises(ValueError):
            append_audit("elsewhere.log", ["x"])
        with open(path, "w", encoding="utf-8") as f:
            f.write("")


if __name__ == "__main__":
    unittest.main()
