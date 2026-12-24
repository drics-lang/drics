import os
import re

_INT_RE = re.compile(r"[+-]?[0-9]+")


def port_from_env(name: str) -> int:  # raises ValueError on error
    raw = os.environ.get(name)
    if raw is None:
        return 8080

    value = raw.strip(" ")
    if not _INT_RE.fullmatch(value):
        raise ValueError("invalid port")

    port = int(value)
    if not 1 <= port <= 65535:
        raise ValueError("port out of range")
    return port


if __name__ == "__main__":
    import unittest
    from unittest import mock

    class TestPortFromEnv(unittest.TestCase):
        def _env(self, value):
            if value is None:
                return mock.patch.dict(os.environ, {}, clear=False)
            return mock.patch.dict(os.environ, {"TEST_PORT_X": value})

        def test_unset_returns_default(self):
            with mock.patch.dict(os.environ, {}, clear=False):
                os.environ.pop("TEST_PORT_X", None)
                self.assertEqual(port_from_env("TEST_PORT_X"), 8080)

        def test_valid_values(self):
            with self._env("3000"):
                self.assertEqual(port_from_env("TEST_PORT_X"), 3000)
            with self._env("443"):
                self.assertEqual(port_from_env("TEST_PORT_X"), 443)
            with self._env("  80  "):
                self.assertEqual(port_from_env("TEST_PORT_X"), 80)
            with self._env("+1"):
                self.assertEqual(port_from_env("TEST_PORT_X"), 1)
            with self._env("65535"):
                self.assertEqual(port_from_env("TEST_PORT_X"), 65535)

        def test_invalid_format(self):
            for bad in ["", "   ", "abc", "80a", "8 0", "+", "-", "1.5", "0x10", "\t80"]:
                with self.subTest(value=bad):
                    with self._env(bad):
                        with self.assertRaises(ValueError) as cm:
                            port_from_env("TEST_PORT_X")
                        self.assertEqual(str(cm.exception), "invalid port")

        def test_out_of_range(self):
            for bad in ["0", "-1", "65536", "99999", "-0", "+0"]:
                with self.subTest(value=bad):
                    with self._env(bad):
                        with self.assertRaises(ValueError) as cm:
                            port_from_env("TEST_PORT_X")
                        self.assertEqual(str(cm.exception), "port out of range")

    unittest.main()
