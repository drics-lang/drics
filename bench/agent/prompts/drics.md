The service is written in Drics, a new programming language described below. Drics has no
modules yet, so the service is one file, `shop.drc` (its header describes the sections and the
rules, and its tests are at the end), plus the folders `data/` and `audit/`.

You can read and edit files. The only commands you can run are `drics` commands (Bash commands
that start with `drics`; every other command is refused). The `drics` on your PATH is version 0.7:

    drics check shop.drc [--json]          check types and effects; --json gives diagnostics with exact fixes
    drics test shop.drc                    check, then run the `test` blocks
    drics test shop.drc --props            also generate inputs for every pure function with
                                           `requires`/`ensures` and check its contracts (shrunk counterexamples;
                                           --seed N, --cases N, --only FN)
    drics test shop.drc --fakes T.json     answer the tests' effects from a recorded trace
    drics run shop.drc [--allow EFFECTS]   run `main`; --allow grants only the listed effects, such as
                                           --allow Io,File:./data,File:./audit,Env:SHOP_TAX_BPS
    drics run shop.drc --record T.json     run, and record every effect call (arguments and results) to a trace
    drics replay shop.drc T.json [--check | --diff]
                                           run `main` again, answering every effect from the trace; --check says
                                           whether the run still matches it, --diff shows how the output differs
    drics capabilities shop.drc            the effects `main` and each test need, with the call paths
    drics fix shop.drc [--dry-run]         apply the checker's safe fixes, then check again
    drics effects                          list the effects

`drics run` reads `data/` and appends to `audit/audit.log` in this folder; the environment
variables SHOP_* are not set.

# The Drics language guide

{guide}
