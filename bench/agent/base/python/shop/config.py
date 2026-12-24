"""Settings from environment variables. The only module that reads the environment."""

from __future__ import annotations

import os
from dataclasses import dataclass, replace

from shop.csvtext import parse_int


@dataclass(frozen=True)
class Config:
    data_dir: str = "data"                  # SHOP_DATA_DIR
    audit_path: str = "audit/audit.log"     # SHOP_AUDIT_PATH
    tax_bps: int = 800                      # SHOP_TAX_BPS, tax rate in basis points (800 = 8%)
    low_stock: int = 3                      # SHOP_LOW_STOCK, report SKUs with fewer units than this


def default_config() -> Config:
    """The configuration when no variable is set. Pure."""
    return Config()


def parse_setting(name: str, text: str, maximum: int) -> int:
    """A whole number setting from 0 to ``maximum``; ``name`` is the variable, for the message.

    Pure. Raises ValueError if the text is not a whole number in range.
    """
    t = text.strip()
    n = parse_int(t)
    if n is None:
        raise ValueError(f"{name} must be a whole number, got '{t}'")
    if n < 0 or n > maximum:
        raise ValueError(f"{name} must be from 0 to {maximum}, got '{t}'")
    return n


def config_from(data_dir: str | None, audit_path: str | None, tax_bps: str | None,
                low_stock: str | None) -> Config:
    """The configuration from the raw values of the variables (None = not set).

    Pure. Raises ValueError for a bad number.
    """
    cfg = default_config()
    if data_dir is not None:
        cfg = replace(cfg, data_dir=data_dir)
    if audit_path is not None:
        cfg = replace(cfg, audit_path=audit_path)
    if tax_bps is not None:
        cfg = replace(cfg, tax_bps=parse_setting("SHOP_TAX_BPS", tax_bps, 10000))
    if low_stock is not None:
        cfg = replace(cfg, low_stock=parse_setting("SHOP_LOW_STOCK", low_stock, 1000000))
    return cfg


def load_config() -> Config:
    """Read the configuration from the environment. Reads os.environ; raises ValueError."""
    env = os.environ
    return config_from(env.get("SHOP_DATA_DIR"), env.get("SHOP_AUDIT_PATH"),
                       env.get("SHOP_TAX_BPS"), env.get("SHOP_LOW_STOCK"))
