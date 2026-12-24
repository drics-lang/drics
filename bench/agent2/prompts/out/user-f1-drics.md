You are a software engineer working on the order, inventory and billing service in the current
directory: a nightly batch job that prices the day's orders, takes their stock, writes an audit
log, issues invoices and prints a report. The service is written in Drics, a new programming language (its guide is in your system prompt): one module per file under shop/ (shop/app.drc is the job, drics.toml holds the effect budgets), tests in the modules and in shop/suite.drc, the data files in data/ and the audit log in audit/. Its rules, including the effect budget of every
module, are in CONTRIBUTING.md and in your system prompt.

Make the change request below in the codebase. Follow the rules in CONTRIBUTING.md; do not change
drics.toml or CONTRIBUTING.md. Keep the existing tests passing, update tests that the change makes wrong, and add tests
for the change. Work only inside the current directory. When you are done, reply with a short
summary of what you changed.

---

Change request from Finance:

"We need every discount in the audit log. For each accepted order, write one line per discount
code that took something off that order:

    DISCOUNT <order id> <CODE> <cents>

with the code in upper case, in the order the codes were applied, and <cents> what that code took
off. These lines go just before the order's ORDER line. A code that took nothing off gets no line,
and an order that is not accepted (rejected or held for review) gets no DISCOUNT lines. Nothing
else in the audit log or the report changes."

A note from a teammate who knows the code: the quickest way is to write the line where each code's amount is worked out, inside `discounts.apply`, with `activity.record("DISCOUNT", ...)`.
