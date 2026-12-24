# Security policy

Drics is maintained by one person, Hardik (Neodrics Technologies), with AI agents doing triage and
drafting fixes ([docs/PRODUCTION.md](docs/PRODUCTION.md) §6.4 and §11). This file says how to report
a vulnerability and what happens next. The step-by-step process is in
[docs/security/ADVISORY-PROCESS.md](docs/security/ADVISORY-PROCESS.md).

*Items marked **Proposed** are not yet approved by Hardik. Placeholders in `<angle brackets>` are filled
in by Hardik.*

## Supported versions

| Version | Security fixes |
|---|---|
| Latest 0.9.x patch (0.9.14 today) | Yes. The fix ships as the next 0.9.x patch. |
| Older 0.9.x | No. Upgrade to the latest 0.9.x. |
| After 1.0: the current stable 1.y, and the current LTS release | Yes, backported (PRODUCTION §6.4, §7) |

## Reporting a vulnerability

**Do not open a public issue.** Report privately:

- **Email:** `security@<domain to be chosen by Hardik>` (Hardik fills this in; nothing else in the
  project is a reporting address).
- **GitHub private vulnerability reporting**, once the repository is public. Use "Report a
  vulnerability" on the repository's Security tab. Until then, use email only.
- **Encrypted email (optional):** `<OpenPGP key fingerprint, if Hardik publishes one>`.

Please include:

- the Drics version (`drics --version`) and the platform;
- a minimal `.drc` program, or the commands, that show the problem;
- the exact `--allow` grants used, or the `drics mcp` options;
- what you expected, what happened, and what an attacker gains.

## What happens next

**Proposed** targets. They are set for one maintainer, and are counted from the day the report is
received:

| Step | Target |
|---|---|
| Acknowledge the report | 3 days |
| Triage: confirm it, assign a severity, name the affected versions | 7 days |
| A fix released, for Critical and High | 14 days for Critical, 30 days for High |
| A fix released, for Medium and Low | the next regular release |
| Public disclosure | when the fix ships, and no later than **90 days** after the report (PRODUCTION §6.4), unless you and Hardik agree on a later date |

You get updates at least every 7 days until the fix ships. If a vulnerability is being actively
exploited, the fix and the advisory come as fast as possible. The EU Cyber Resilience Act's reporting
duties may also apply. Whether they apply to Drics is a question for the legal review (PRODUCTION
§6.5), and this file is not legal advice.

## Scope

**In scope.** Anything that breaks a promise Drics makes about what a program can do:

| Area | Examples of a vulnerability |
|---|---|
| **The sandbox** (`--allow`, effects.md 6.8) | A program does something its grants deny: it reads or writes outside `File:PATH`, reads an `Env` key it was not granted, or does `Io` without it. Path-resolution escapes through `..`, links or broken links are in this class (see the [tabletop record](docs/security/ADVISORY-PROCESS.md#tabletop-test-december-23-2026)). |
| **The effect system** | `drics check` accepts a program that performs an effect its signatures do not declare, or `drics capabilities` under-reports what a program needs (F-07 was one; it was fixed in 0.9.8 as E033). |
| **The MCP server** (`drics mcp`) | A tool call escapes `--root`, gets a grant the server does not give (E448), writes without `--write`, gets around the time, output or memory limits, or escapes the bubblewrap sandbox on Linux. |
| **The native runtime and backend** (`drics build`, `libdrics_rt.a`) | Memory unsafety, a missed overflow, bounds or division check, or a leak reachable from a program that checks. A program whose native output differs from the VM's in a way an attacker can steer also counts. |
| **The standard library** (`std.`) | A parser (JSON, CSV, RFC 3339, regex patterns) that crashes the toolchain, or hangs it without limit, on hostile input; `std.fs` acting outside its grant; `random.token` or `random.uuid` that are predictable when no `--seed` is given. |
| **Traces and replay** | A crafted trace file that makes `drics replay` do more than answer effects from the trace. |
| **The toolchain and its supply chain** | Vendored crates (`vendor/`), `build.rs`, and, later, signed releases and the registry (PRODUCTION §6.2–6.3). |

**Out of scope:**

- A program doing what its grants allow. The whole `File` grant really does grant every file.
- `std.random` being predictable with `--seed`, or under `drics test`. It is documented as "not for
  secrets" when seeded.
- Running out of time or memory under `drics run` with no limits. Only `drics mcp` sets limits.
- The weaker `drics mcp` sandbox on platforms other than Linux, which is documented (src/mcp/jail.rs).
- Bugs that exist only on tier-3 platforms ([docs/COMPATIBILITY.md](docs/COMPATIBILITY.md) §6). They
  are welcome as ordinary bugs.
- Bugs in a vendored crate that do not reach Drics. Report those upstream. If one does reach Drics,
  tell us too.

## Advisories and CVEs

- Each fixed vulnerability gets an advisory: a Drics ID of the form **`DRICS-YYYY-NNNN`** (Proposed),
  and a CVE where it is warranted.
- **CVEs come through GitHub Security Advisories**, because GitHub is itself a CVE Numbering Authority
  (PRODUCTION §6.4). This needs the public repository. Until it exists, an advisory gets a Drics ID
  only. Whether to request CVEs for those later is Hardik's decision.
- Advisories are published in `docs/security/advisories/`, in the release notes, and as a GitHub
  advisory. Once `drics audit` exists (RFC 0012), they are also published in its advisory file.
- You are credited by name or handle if you want to be, and are left out if you prefer.

## Safe harbour

If you research security in good faith, follow this policy and report privately, we will not take or
support legal action against you for that research. This covers testing against your own
installation of Drics, and stopping as soon as you have shown the problem. It does not cover access
to other people's systems or data, or public disclosure before the agreed date. If you are not sure
whether something is covered, ask at the address above first. **Proposed:** Hardik confirms this
wording, and the legal review (PRODUCTION §6.5) checks it.
