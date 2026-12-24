ONES = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
        "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"]
TENS = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"]


def below_thousand(n: int) -> str:
    if n < 20:
        return ONES[n]
    if n < 100:
        return TENS[n // 10] + ("-" + ONES[n % 10] if n % 10 else "")
    rest = n % 100
    return ONES[n // 100] + " hundred" + (" " + below_thousand(rest) if rest else "")


def number_to_words(n: int) -> str:
    assert 0 <= n <= 999999
    if n < 1000:
        return below_thousand(n)
    rest = n % 1000
    return below_thousand(n // 1000) + " thousand" + (" " + below_thousand(rest) if rest else "")
