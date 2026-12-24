# Tools

You can read and edit files. The only commands you can run are `drics` commands (Bash commands
that start with `drics`; every other command is refused). The `drics` on your PATH is 0.9.0:

    drics check shop/app.drc [--json]       check types, effects and every module's effect budget,
                                            for the whole program; --json gives exact fixes
    drics test shop/suite.drc               check, then run the tests of every module (all but app)
                                            and of the suite
    drics test shop/suite.drc --props       also generate inputs for pure functions with
                                            requires/ensures and check the contracts
    drics run shop/app.drc [--allow EFFECTS]
                                            run the job: it reads data/ and appends to audit/ in this
                                            folder; --allow grants only the listed effects
    drics run shop/app.drc --record T.json  run, and record every effect call to a trace
    drics replay shop/app.drc T.json [--check | --diff]
                                            run again, answering every effect from the trace
    drics capabilities shop/app.drc         the effects main and each test need, with call paths,
                                            and one row per module: its budget and what it declares
    drics fix shop/app.drc [--dry-run]      apply the checker's safe fixes (never widens a budget)
    drics fmt FILE                          format a file

The environment variables SHOP_* are not set.
