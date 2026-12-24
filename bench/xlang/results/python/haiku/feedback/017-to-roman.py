def _roman_table() -> tuple:
    return (
        (1000, "M"), (900, "CM"), (500, "D"), (400, "CD"),
        (100, "C"), (90, "XC"), (50, "L"), (40, "XL"),
        (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I"),
    )


def to_roman(n: int) -> str:  # raises ValueError on error
    if isinstance(n, bool) or not isinstance(n, int) or not (1 <= n <= 3999):
        raise ValueError("out of range")

    parts = []
    remaining = n
    for value, symbol in _roman_table():
        count, remaining = divmod(remaining, value)
        parts.append(symbol * count)
    return "".join(parts)


if __name__ == "__main__":
    import unittest

    class TestToRoman(unittest.TestCase):
        def test_examples(self):
            self.assertEqual(to_roman(1), "I")
            self.assertEqual(to_roman(4), "IV")
            self.assertEqual(to_roman(9), "IX")

        def test_edges(self):
            self.assertEqual(to_roman(3999), "MMMCMXCIX")
            self.assertEqual(to_roman(1994), "MCMXCIV")
            self.assertEqual(to_roman(2024), "MMXXIV")
            self.assertEqual(to_roman(40), "XL")
            self.assertEqual(to_roman(90), "XC")
            self.assertEqual(to_roman(400), "CD")
            self.assertEqual(to_roman(900), "CM")
            self.assertEqual(to_roman(58), "LVIII")

        def test_out_of_range(self):
            for bad in (0, -1, 4000, 10**6):
                with self.assertRaises(ValueError) as ctx:
                    to_roman(bad)
                self.assertEqual(str(ctx.exception), "out of range")

        def test_non_int(self):
            for bad in (True, 3.0, "5", None):
                with self.assertRaises(ValueError) as ctx:
                    to_roman(bad)
                self.assertEqual(str(ctx.exception), "out of range")

    unittest.main()
