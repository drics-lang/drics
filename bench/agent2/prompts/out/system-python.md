# Project rules (from CONTRIBUTING.md)

## Effect budgets (fixed by the architecture team; do not change them)

Every module of `shop/` has an effect budget: the effects its functions may cause, **directly or
through any function they call**. The effects are: printing (Io), reading or writing files (File),
reading environment variables (Env), the clock (Clock) and the network (Net).

| Module | Budget |
|---|---|
| `shop.app` | Io, File, Env |
| `shop.activity` | File, Env |
| `shop.audit`, `shop.journal`, `shop.store` | File |
| `shop.config`, `shop.settings` | Env |
| every other module (`model`, `money`, `text`, `catalog`, `inventory`, `orders`, `pricing`, `discounts`, `tax`, `shipping`, `checkout`, `billing`, `report`, `loyalty`, `returns`), and any new module | none: pure |

So the pure modules must not print, read or write files, read the environment or the clock, and
must not call a function that does, however many calls away it is. A pure module may take a
function as a parameter and call it: the effects of a function passed in belong to the caller
that passed it. Tests are exempt.

When a pure module needs a setting or the contents of a file, read it in a module whose budget
allows it (usually `app`) and pass the value in. When it has something to write, return it and
let `app` write it.

## Tests

    python3 -I -m unittest discover -s tests -t .

Every change keeps the tests passing and comes with tests of its own.

# Python for this codebase

The service is Python 3.14 with the standard library only: no third-party packages, nothing to
install, no network. These are the conventions the existing code follows; new code should look
the same.

## Layout and imports

- One module per file under `shop/`, imported as a package: `from shop import pricing, text`, then
  `pricing.subtotal(lines)`. Shared records and the two error types live in `shop/model.py`:
  `from shop.model import DataError, Receipt`. Keep imports at the top of the file, sorted, and
  never import `shop.app` from another module (it is the entry point).
- Modules must not import each other in a circle. If two modules need the same helper, move it to
  a lower module (`text`, `money` or `model`) rather than importing upwards.
- A new module is a new file `shop/NAME.py` with a module docstring that says what it holds. It is
  pure unless CONTRIBUTING.md gives it a budget, and CONTRIBUTING.md is fixed.
- Tests live in `tests/test_*.py`, one `unittest.TestCase` class per area, and share data through
  `tests/helpers.py` (`helpers.context()`, `helpers.order(...)`, the small CSV texts).

## Values

- Records are `@dataclass(frozen=True)`. To change one, make a copy:
  `dataclasses.replace(r, total=r.total + 1)`. Never mutate a record or a dict you were given:
  copy first (`out = dict(stock)`), change the copy, return it.
- Sequences stored in records are tuples (`lines: tuple`), so records stay hashable and equal by
  value. Functions may build lists and return `tuple(out)`.
- Amounts are whole cents (`int`), weights grams, rates basis points (888 is 8.88%). Never use
  `float` for money. `//` and `%` floor toward minus infinity, so keep amounts non-negative before
  dividing (`max(0, x)`); `money.bps_of` rounds half up, `money.share` rounds down.
- Dicts keep insertion order, but output must not depend on it: sort keys (`sorted(totals)`) when
  the order is visible in the report or the audit log. `sorted(xs, key=lambda s: (-n[s], s))`
  sorts by count descending, then by name.
- Strings are built with f-strings. Money is shown with `money.fmt(cents)` ("12.34") or
  `money.fmt_cur(cents, currency)` ("USD 12.34"); columns with `text.pad_left` / `text.pad_right`.

## Errors

- A bad data file or setting raises `DataError(message)`; the job prints `error: message` to stderr
  and exits with status 1. The message format is part of the behaviour: copy the style of the
  existing ones (`"catalog: duplicate sku KB-01"`, `'orders: bad item "x2"'`).
- An order that cannot be placed raises `Rejected(reason)`; the job writes `REJECT id reason` and
  goes on with the next order. `e.reason` is the reason.
- Parse with the helpers in `text`: `data_lines(src)` (no header, no blank or `#` lines),
  `fields(line, n, what)`, `nat(s, what)` (digits only), `yes_no`, `split_list(s, sep)`.
- Do not catch `Exception` broadly; catch the error you expect. Never swallow a `DataError`.

## Functions

- Type hints on parameters and returns where the type is simple (`-> int`, `-> str`, `-> dict`);
  a one-line docstring that says what the function returns, in the present tense, and what it
  raises.
- Prefer small pure functions that take everything they need as parameters and return a value. A
  function that needs a setting or the contents of a file takes it as a parameter; the caller in
  `app` reads it.
- A function may take another function as a parameter (`key=`, a callback, a formatter). The
  function passed in may do whatever its caller's module is allowed to do.
- Default arguments must be immutable (`codes=()`, never `codes=[]`).

## What counts as an effect

The effect budgets in CONTRIBUTING.md are about these operations, wherever they happen:

| Effect | Examples |
|---|---|
| Io | `print`, `input`, `sys.stdout`, `sys.stderr`, `logging` to the console |
| File | `open`, `io.open`, `pathlib.Path.read_text/write_text`, `os.remove`, `os.makedirs`, `shutil` |
| Env | `os.environ`, `os.getenv`, and through `config` and `settings` |
| Clock | `time.time`, `time.monotonic`, `datetime.now`, `date.today` |
| Net | `socket`, `urllib`, `http.client` |

An effect counts against every function that causes it through its own calls, however deep: if
`a` calls `b`, which calls `c`, which opens a file, then `a`, `b` and `c` all read files. Module-level
code counts too (a module that reads `os.environ` when it is imported reads the environment).
Effects of a function passed in as a parameter count against the caller that passed it. Tests are
exempt.

## Python modules and packages (reference)

- **A file is a module; a folder with `__init__.py` is a package.** `shop/pricing.py` is the module
  `shop.pricing`. The tests run from the repository root (`-t .`), so `shop` is importable there.
- **`import shop.pricing`** binds the name `shop`, and the code writes `shop.pricing.subtotal(...)`.
  **`from shop import pricing`** binds `pricing`; **`from shop.pricing import subtotal`** binds only the
  function. **`import shop.pricing as p`** binds `p`. This codebase uses `from shop import MODULE`
  and qualified calls (`pricing.subtotal`), so a reader can always tell where a name comes from.
- **Importing runs the module once**, top to bottom, the first time anything imports it; later
  imports reuse the same module object (`sys.modules`). Module-level code therefore runs at import
  time, in whatever order modules happen to be imported: keep it to definitions and constants.
- **Names are looked up when the code runs**, not when it is imported: a function may call a
  function defined further down its file. A module attribute can be replaced at run time
  (`mock.patch("shop.shipping.free_threshold", ...)`), which is how tests stub things.
- **Circular imports** (`a` imports `b`, `b` imports `a`) half-work: whichever module is imported
  second sees the first one partly initialised, and `from a import x` fails with `ImportError: cannot
  import name`. Move the shared code into a third module instead.
- **Nothing is private** by the language. A leading underscore (`_helper`) marks a name as internal
  by convention; `from m import *` skips it. This codebase has no `__all__` and no `import *`.
- **An import inside a function** is legal, runs when the function is first called, and creates the
  same dependency as one at the top of the file: it counts for the module's rules just the same.
- **Re-exports**: `from shop.codes import lookup` inside `discounts` makes `discounts.lookup` work for
  callers. Prefer importing from the module that defines the name.
- **Relative imports** (`from . import text`, `from .model import Line`) work inside the package,
  but this codebase uses absolute ones.

## The standard library you will need

- `dataclasses`: `dataclass(frozen=True)`, `replace`, `field(default_factory=...)` (only for
  mutable defaults, which records here avoid).
- `str`: `split`, `strip`, `startswith`, `endswith`, `partition`, `rfind`, `upper`, `lower`,
  `isdigit` (also true for non-ASCII digits: use `text.nat` for data), `join`, `replace`, slicing.
- `list` and `dict`: comprehensions, `sorted(..., key=...)`, `sum(...)`, `any(...)`, `all(...)`,
  `max(..., default=...)`, `dict.get(k, default)`, `enumerate`, `zip`.
- `functools.lru_cache` memoizes a pure function of hashable arguments within one process; it
  does not persist anything between runs.
- `unittest`: `assertEqual`, `assertIn`, `assertTrue`, `assertIsNone`, `assertRaises` (as a context
  manager, then `e.exception`), `subTest`; `unittest.mock.patch.dict(os.environ, {...}, clear=True)`
  to set environment variables in a test; `tempfile.mkdtemp()` plus `os.chdir` for a test that
  needs files (see `tests/test_app.py`); clean up in `tearDown`.

## Testing patterns (reference)

```python
import unittest
from unittest import mock
import os

from shop import shipping
from shop.model import DataError
from tests import helpers


class FreeShippingTest(unittest.TestCase):
    def setUp(self):
        self.ctx = helpers.context()          # parsed small reference data, no files

    def test_threshold(self):
        ny = shipping.zone_for(self.ctx.zones, "NY")
        self.assertEqual(shipping.cost(ny, 1000, "standard", 9999, False), 620)
        self.assertEqual(shipping.cost(ny, 1000, "standard", 10000, False), 0)

    def test_setting(self):
        with mock.patch.dict(os.environ, {"SHOP_STRICT": "2"}, clear=True):
            with self.assertRaises(DataError) as e:
                ...                            # code that reads the setting
        self.assertIn("SHOP_STRICT", str(e.exception))

    def test_many_cases(self):
        for code, want in [("SAVE10", 1000), ("save10", 1000), ("NOPE", 0)]:
            with self.subTest(code=code):
                ...
```

- Run one file with `python3 -I -m unittest tests.test_pricing`, one test with
  `python3 -I -m unittest tests.test_pricing.DiscountTest.test_free_shipping -v`, or filter with
  `-k NAME`.
- A failing `assertEqual` prints both values; on long strings it prints a diff. `self.maxDiff = None`
  shows all of it.
- Whole-job tests (`tests/test_app.py`) copy `data/` to a temporary folder, `chdir` into it, run
  `app.run(config.load())` and read the audit log there; they restore the folder in `tearDown`.

## Errors you will see in test output, and what they usually mean

| Error | Usual cause here |
|---|---|
| `dataclasses.FrozenInstanceError: cannot assign to field` | a record was changed in place: use `dataclasses.replace` |
| `TypeError: f() missing 1 required positional argument` | a signature changed and a caller (often in `tests/helpers.py`) was not updated; give new parameters a default when old callers should keep working |
| `TypeError: non-default argument follows default argument` | a new dataclass field without a default was added after one with a default: add it at the end with a default |
| `ImportError: cannot import name 'x' (most likely due to a circular import)` | two modules import each other: move the shared code down |
| `KeyError: 'KB-01'` | a dict lookup with `[]` on a missing key: use `.get(k)` and handle `None` |
| `AttributeError: module 'shop.x' has no attribute 'y'` | a function was moved or renamed and a caller still uses the old place |
| `AssertionError: 'a' != 'b'` with a diff | the output format changed: compare character by character, spaces included |
| `ResourceWarning: unclosed file` | `open` without `with` |

Python 3.14 notes: `match` statements, `X | None` in hints, `list[int]` and `dict[str, int]` are all
available; the codebase uses plain `dict`, `list` and `tuple` hints and `from __future__ import
annotations` where a module refers to its own classes.

## Traps

1. **Mutating shared state**: `stock[sku] = ...` on the dict you were given changes the caller's
   stock too, and `reserve` must be all or nothing. Copy, then change.
2. **Floor division of negatives**: `-7 // 2` is `-4`. Clamp first.
3. **Order of output**: iterate `sorted(d)` for anything printed or logged, unless the order is
   the file order of the input.
4. **A module-level cache or global** is shared by every test and every order in a run, and it
   survives between tests: avoid globals; pass values in.
5. **A test that writes files in the repository** leaves them behind: use a temporary folder.
6. **Changing a function's signature** means updating every caller, the tests in `tests/` and
   `tests/helpers.py` included; search with Grep before you change one.
7. **Hidden effects**: a helper's name does not say what it does. Read what a function calls before
   calling it from a pure module.
8. **`isdigit`** accepts "²" and "٣". Use `text.nat` or compare with `"0" <= c <= "9"`.

## Style

Four-space indentation, lines up to about 110 characters, double quotes, no trailing whitespace,
two blank lines between top-level definitions. No `print` debugging left in the code, no commented
out code, no `TODO` without a reason. Keep each change as small as the request allows and make
sure every existing test still passes.

# Tools

You can read and edit files. The only command you can run is the test suite:

    python3 -I -m unittest discover -s tests -t .

Bash commands that start with `python3 -I -m unittest` are allowed, such as
`python3 -I -m unittest discover -s tests -t . -k discount` or
`python3 -I -m unittest tests.test_pricing -v`; every other command is refused. The tests run
in this folder with the standard library only. The environment variables SHOP_* are not set.
