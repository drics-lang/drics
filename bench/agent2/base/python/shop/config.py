"""The job's settings, from SHOP_* environment variables. Reads the environment.

    SHOP_DATA      the data folder (default ``data``)
    SHOP_AUDIT     the audit log (default ``audit/audit.log``)
    SHOP_RUN       the run id printed in the report and the audit log (default ``local``)
    SHOP_STRICT    ``1`` rejects orders with unknown discount codes, ``0`` ignores the codes (default ``0``)
    SHOP_CURRENCY  three capital letters (default ``USD``)
    SHOP_TITLE     the report's title (default ``Nightly report``)
"""

from __future__ import annotations

import os
from dataclasses import dataclass

from shop.model import DataError


@dataclass(frozen=True)
class Config:
    data_dir: str
    audit_path: str
    run_id: str
    strict: bool
    currency: str
    title: str


def raw(name: str):
    """The value of the environment variable SHOP_<name>, or None. Reads the environment."""
    return os.environ.get("SHOP_" + name)


def or_default(name: str, default: str) -> str:
    """SHOP_<name>, or ``default`` when it is unset or empty. Reads the environment."""
    v = raw(name)
    return default if v is None or v.strip() == "" else v.strip()


def parse_strict(v: str) -> bool:
    """``0`` or ``1``. Raises DataError otherwise."""
    if v not in ("0", "1"):
        raise DataError(f"SHOP_STRICT must be 0 or 1, got {v}")
    return v == "1"


def parse_currency(v: str) -> str:
    """Three capital letters. Raises DataError otherwise."""
    if len(v) != 3 or any(not ("A" <= c <= "Z") for c in v):
        raise DataError(f"SHOP_CURRENCY must be three capital letters, got {v}")
    return v


def load() -> Config:
    """The settings of this run. Reads the environment; raises DataError on a bad value."""
    return Config(
        data_dir=or_default("DATA", "data"),
        audit_path=or_default("AUDIT", "audit/audit.log"),
        run_id=or_default("RUN", "local"),
        strict=parse_strict(or_default("STRICT", "0")),
        currency=parse_currency(or_default("CURRENCY", "USD")),
        title=or_default("TITLE", "Nightly report"),
    )
