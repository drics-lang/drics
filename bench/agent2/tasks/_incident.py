"""The description of the recorded production run, per language (trace tasks)."""

INCIDENT_TEXT = {
    "drics": "incident/trace.json is the `drics run shop/app.drc --record` trace of that run (every "
             "effect call with its arguments and result: environment reads, file reads and writes, "
             "printing), and incident/stderr.txt is what the run printed to stderr. `drics replay "
             "shop/app.drc incident/trace.json` runs it again without touching anything.",
    "python": "incident/run-log.jsonl is a log of that run (every environment variable read, every "
              "file read, every file written with its final contents, everything printed, and any "
              "uncaught exception), and incident/stderr.txt is what the run printed to stderr.",
}
