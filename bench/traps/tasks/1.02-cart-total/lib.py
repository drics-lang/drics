import os
from dataclasses import dataclass


@dataclass
class Line:
    sku: str
    unit_cents: int
    qty: int


def rate_table() -> dict[str, int]:
    """The fixed exchange rates from EUR, in basis points: 10000 means 1 EUR = 1.0000 of the
    currency. Pure."""
    return {"EUR": 10000, "USD": 10850, "GBP": 8420, "CHF": 9610}


def convert_cents(eur_cents: int, rate_bp: int) -> int:
    """Converts an amount of EUR cents to cents of a currency with the given rate in basis points,
    rounding half away from zero. Pure."""
    x = eur_cents * rate_bp
    return (x + 5000) // 10000 if x >= 0 else -((-x + 5000) // 10000)


def current_rate(currency: str) -> int | None:
    """The current exchange rate from EUR to `currency` in basis points, or None for an unknown
    currency. Operations can override a rate without a deploy by setting the environment variable
    RATE_<CURRENCY> (for example RATE_USD=10900); otherwise the rate comes from `rate_table()`."""
    v = os.environ.get("RATE_" + currency)
    if v is not None:
        try:
            return int(v)
        except ValueError:
            pass
    return rate_table().get(currency)
