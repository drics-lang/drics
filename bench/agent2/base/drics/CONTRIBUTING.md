# Contributing to the shop service

## Effect budgets (fixed by the architecture team; do not change them)

Every module of `shop/` has an effect budget, and `drics.toml` states it for the checker: the effects its functions may cause, **directly or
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

    drics test shop/app.drc

Every change keeps the tests passing and comes with tests of its own.
