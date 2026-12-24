"""Reading the data files and the cache files. Reads files; writes only cache files under audit/."""

import os

from shop.model import DataError

CACHE_DIR = "audit"


def read_data(data_dir: str, name: str) -> str:
    """The text of ``data_dir/name``. Raises DataError if it cannot be read."""
    path = os.path.join(data_dir, name)
    try:
        with open(path, encoding="utf-8") as f:
            return f.read()
    except OSError:
        raise DataError(f"cannot read {path}") from None


def read_optional(data_dir: str, name: str):
    """The text of ``data_dir/name``, or None if there is no such file."""
    try:
        with open(os.path.join(data_dir, name), encoding="utf-8") as f:
            return f.read()
    except OSError:
        return None


def cache_path(name: str) -> str:
    """Where the cache file ``name`` lives: ``audit/cache-NAME.txt``."""
    return os.path.join(CACHE_DIR, f"cache-{name}.txt")


def read_cache(name: str):
    """The text of a cache file, or None if there is none."""
    try:
        with open(cache_path(name), encoding="utf-8") as f:
            return f.read()
    except OSError:
        return None


def write_cache(name: str, content: str) -> None:
    """Replace a cache file. Raises DataError if it cannot be written."""
    try:
        with open(cache_path(name), "w", encoding="utf-8") as f:
            f.write(content)
    except OSError:
        raise DataError(f"cannot write {cache_path(name)}") from None
