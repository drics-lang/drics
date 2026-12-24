"""Single settings by name, with defaults, for code that needs one value. Reads the environment
through ``config``.
"""

from shop import config, text
from shop.model import DataError


def get(name: str, default: str) -> str:
    """The setting SHOP_<name>, or ``default``."""
    return config.or_default(name, default)


def get_int(name: str, default: int) -> int:
    """The setting SHOP_<name> as a whole number, or ``default``. Raises DataError if it is not one."""
    v = config.or_default(name, "")
    if v == "":
        return default
    try:
        return text.nat(v, "SHOP_" + name)
    except DataError:
        raise DataError(f"SHOP_{name} must be a whole number, got {v}") from None


def flag(name: str) -> bool:
    """Whether the setting SHOP_<name> is ``1``."""
    return config.or_default(name, "0") == "1"
