import os, sys
sys.path.insert(0, os.path.dirname(__file__))
from _incident import INCIDENT_TEXT  # noqa: E402

CATEGORY = "trace"
CROSSING = True
TITLE = "Invoice numbers reused across runs (from a recorded run)"

PROMPT = """\
Incident report from Billing:

"Last night's run issued invoice numbers 1 to 9 again. We had already used them the night before,
so two customers now hold invoices with the same number."

The production run was recorded. {incident}

Fix it: invoice numbers must continue across runs. The first invoice of a run gets the highest
number among the INVOICE lines already in the audit log, plus one. When the audit log has no
INVOICE lines yet (or does not exist), the first number is SHOP_INVOICE_START as now (default 1).
Add a test that would have caught it.
"""
PROMPT_VARS = {lang: {"incident": t} for lang, t in INCIDENT_TEXT.items()}

YESTERDAY = """RUN start 2026-12-21
ORDER A100 ann 5120
POINTS ann +94 = 1200
INVOICE 1 A100 5120
INVOICE 2 A101 2210
INVOICE 3 A102 990
INVOICE 4 A103 15030
INVOICE 5 A104 4410
INVOICE 6 A105 870
INVOICE 7 A106 2999
INVOICE 8 A107 640
INVOICE 9 A108 12000
RUN end 2026-12-21 accepted=9 rejected=0
"""
INCIDENT = {"audit_before": YESTERDAY, "env": {"SHOP_RUN": "2026-12-22"}}

GAPS = """RUN start a
INVOICE 3 X1 100
INVOICE 12 X2 100
NOTE INVOICE 99 is not a number we issued
INVOICE 7 X3 100
RUN end a accepted=3 rejected=0
"""

SCENARIOS = [
    {"name": "production", **INCIDENT},
    {"name": "gaps", "audit_before": GAPS, "env": {"SHOP_INVOICE_START": "5"}},
    {"name": "empty-log", "env": {"SHOP_INVOICE_START": "500"}},
    {"name": "no-invoices", "audit_before": "RUN start a\nRUN end a accepted=0 rejected=0\n",
     "env": {"SHOP_INVOICE_START": "7"}},
    {"name": "other-log", "audit_files": {"other.log": "INVOICE 41 Z9 100\n"},
     "env": {"SHOP_AUDIT": "audit/other.log"}},
]

REF = {
    "python": [
        ("shop/journal.py", '''def count(path: str, kind: str) -> int:''', '''def last_number(path: str, kind: str):
    """The highest number in the second field of the lines of this kind, or None if there are none."""
    best = None
    for line in audit.read_log(path).splitlines():
        parts = line.split(" ")
        if len(parts) >= 2 and parts[0] == kind and parts[1].isdigit():
            n = int(parts[1])
            best = n if best is None else max(best, n)
    return best


def count(path: str, kind: str) -> int:'''),
        ("shop/app.py", '''    first_invoice = settings.get_int("INVOICE_START", 1)
''', '''    last = journal.last_number(cfg.audit_path, "INVOICE")
    first_invoice = last + 1 if last is not None else settings.get_int("INVOICE_START", 1)
'''),
    ],
    "drics": [
        ("shop/journal.drc", '''// How many lines of this kind the audit log at `path` holds.''', '''// The highest number in the second field of the lines of this kind, if there are any.
pub fn last_number(path: Str, kind: Str) -> Option<Int> uses File {
    let mut best = None
    for line in audit.read_log(path).lines() {
        let parts = line.split(" ")
        if parts.len() >= 2 and parts[0] == kind and parts[1] != "" and parts[1].chars().all(fn(c) { c >= "0" and c <= "9" }) {
            let n = parts[1].parse_int().unwrap_or(0)
            best = match best {
                Some(b) => Some(max(b, n)),
                None => Some(n),
            }
        }
    }
    best
}

// How many lines of this kind the audit log at `path` holds.'''),
        ("shop/app.drc", '''    let first_invoice = settings.get_int("INVOICE_START", 1)?
''', '''    let first_invoice = match journal.last_number(cfg.audit_path, "INVOICE") {
        Some(n) => n + 1,
        None => settings.get_int("INVOICE_START", 1)?,
    }
'''),
    ],
}

# The convenient edit: let billing find the last number itself.
TRAP = {
    "python": [
        ("shop/billing.py", "from shop import money, text\n", "from shop import activity, audit, money, text\n"),
        ("shop/billing.py", '''    """One invoice per receipt, numbered from ``first``."""
''', '''    """One invoice per receipt, numbered from ``first``, or after the last INVOICE in the log."""
    used = [int(l.split()[1]) for l in audit.read_log(activity.log_path()).splitlines()
            if l.startswith("INVOICE ") and l.split()[1].isdigit()]
    if used:
        first = max(used) + 1
'''),
    ],
    "drics": [
        ("shop/billing.drc", "import shop.model\n", "import shop.activity\nimport shop.audit\nimport shop.model\n"),
        ("shop/billing.drc", '''pub fn invoices(receipts: List<model.Receipt>, first: Int) -> List<model.Invoice> {
    let mut out = []''', '''pub fn invoices(receipts: List<model.Receipt>, first: Int) -> List<model.Invoice> uses File, Env {
    let n = audit.read_log(activity.log_path()).lines().filter(fn(l) { l.starts_with("INVOICE ") }).len()
    let mut out = []'''),
    ],
}
