# Compatibility promise and edition policy

*Written December 23, 2026. A [PRODUCTION.md](PRODUCTION.md) Section 14 item: "Compatibility promise and
edition policy published". This page turns PRODUCTION.md Section 7 into rules. Each rule names its
source. The rules that were new here were approved by Hardik on December 23, 2026 ("yes approved
all, continue", [APPROVALS.md](APPROVALS.md)); each is marked **Approved December 23, 2026**. One
question is still open: when tier-2 platforms join (Section 6).*

## 1. Before 1.0

Drics stays on 0.9.x patch versions until 1.0.0. A 0.9.x release may break code. Every break is
recorded in [APPROVALS.md](APPROVALS.md) and in [bench/HISTORY.md](../bench/HISTORY.md). Three rules
already hold today, and 1.0 keeps them:

- A diagnostic code is never reused (AGENTS.md).
- No new names go in the prelude (Hardik's rule, December 23, 2026).
- Version-1 traces keep replaying (RFC 0011, its Compatibility section).

## 2. What 1.x guarantees

**The promise** (PRODUCTION.md Section 7, Go's promise): code that checks and runs with Drics 1.x
checks and behaves the same with every later 1.y.

| Area | The guarantee in 1.x | Source |
|---|---|---|
| **Source** | A program that checks under 1.x checks under 1.y, with the same meaning and the same output. No keyword, syntax or typing rule changes except in a new edition (Section 4). | PRODUCTION §7 |
| **Diagnostic codes** | A code (`E003`, `R015`, `W600`) keeps its meaning. A code is never reused. A retired code stays listed in [reference/diagnostics.md](reference/diagnostics.md) as retired, as W007 is now, and L004 since 0.9.15. | AGENTS.md |
| | When a warning becomes an error, it gets a new code, and the old code is retired (W007 became E032 in 0.9.1). **Approved December 23, 2026** as the general rule. | precedent, 0.9.1 |
| | A `fix_id` (`add-uses`, `rename`) keeps its meaning, and `drics check --json` keeps its keys. New keys may be added, so readers must ignore keys they do not know. **Approved December 23, 2026.** | [diag.json] |
| **Effect labels** | The labels `Io`, `File`, `Clock`, `Env`, `Net` and `Random` are never removed or renamed. A built-in or std function never gains an effect in 1.x, because that is a major change under RFC 0012 A.4. It may lose one. A new label may be added in a minor release, but only for new functions. **Approved December 23, 2026.** (`Random` itself is still pending, in 0.9.14.) | RFC 0011 §3.1, RFC 0012 A.4 |
| **Grants** | The forms of `--allow` (`Io`, `File:PATH`, `File.read:PATH`, `File.write:PATH`, `Env:KEY`) keep their meaning. A grant may get narrower in effect only to fix a sandbox escape (Section 3). **Approved December 23, 2026.** | effects.md 6.8 |
| **Trace format** | 1.y replays every trace that any earlier 1.x wrote. A change that old readers can still read (a new key) keeps the version number, because readers ignore unknown keys. A change they cannot read raises `drics_trace`, and new releases go on reading the old versions. **Approved December 23, 2026.** | tooling.md 12.8, RFC 0011 |
| **The std API** (`std.` modules) | std is versioned with the toolchain, so in 1.x it may only take the changes that RFC 0012 A.4 counts as minor or patch: a new `pub` item, an effect removed, or a `requires` weakened. It never takes a major change: an item removed, renamed or retyped; an effect added; a `requires` made stronger or an `ensures` made weaker; or a field or variant added to a `pub` type that callers build or match. So, for example, `json.Value` cannot gain a variant in 1.x. **Approved December 23, 2026.** | RFC 0012 A.4 (approved for packages) |
| **The prelude** | No new name (type, function or variant usable without `import`) is added in 1.x. New things go in `std.` modules. This rule is approved; its exceptions are listed for Hardik one by one. Only an edition may add a prelude name. **Approved December 23, 2026** (the edition part). | AGENTS.md, APPROVALS 2026-12-23 |
| **Package versions** | `drics publish` enforces semver from the API diff, and adding an effect to a `pub` signature needs a new major (E288). | RFC 0012 A.4, open question 6 (approved) |
| **The command line** | The commands of tooling.md 12.1, their documented flags, and the exit statuses of 12.12 stay. New flags may be added. The `drics.toml` keys that are already documented stay. **Approved December 23, 2026.** | tooling.md |

### Exceptions

These follow PRODUCTION.md Section 7, as Go's promise does:

- **Soundness holes and security bugs** may be fixed even when the fix rejects code that used to
  check. Each such fix comes with a migration lint, or with a `drics fix` edit, one release ahead.
  F-07 (E033, 0.9.8) is the model: the checker accepted an effect leak, and the fix rejects it.
- An embargoed security fix cannot get a lint one release ahead. It ships without one, and its
  advisory explains what breaks and how to fix it
  ([security/ADVISORY-PROCESS.md](security/ADVISORY-PROCESS.md)). **Approved December 23, 2026.**
- **Behaviour that contradicts the Reference** is a bug. It is fixed to match the Reference, unless
  Hardik changes the Reference instead. **Approved December 23, 2026.**

## 3. What is not guaranteed

| Not guaranteed | Why |
|---|---|
| **Message wording**: the text of messages, notes and fixes, and the order of the notes | Wording improves often (most 0.9.x releases changed some texts). Tools and tests should match on the code and `fix_id`, not the text. **Approved December 23, 2026**: [reference/diagnostics.md](reference/diagnostics.md) says a code's "message and fix are normative", so this rule narrows that sentence to the code's meaning. It needs Hardik's decision, and then an edit to diagnostics.md. |
| **Performance**: speed, memory, binary size and compile time | They are measured (bench/perf, bench/HISTORY.md) but not promised. A large regression is treated as a bug. |
| **The native ABI**: the C that `drics build --emit-c` writes, the layout and symbols of `libdrics_rt.a`, the `DRICS_RT` variable, and struct layouts | The backend (RFC 0010) is free to change. There is no stable FFI until the C FFI of PRODUCTION §1 exists, and that will be a separate promise. |
| The VM, the bytecode, the tree-walker, and the choice of engine | They are internal (tooling.md 12.13). |
| Hidden intrinsics (`__fs_*`, `__json_*`, `__time_*` and the others) | `intrinsic fn` is std-only (E701); only the `std.` functions that wrap them are API. |
| `drics check --prove` verdicts | They depend on z3 and on timeouts. A clause may move between "proved" and "unknown". |
| Human-readable output of `drics test`, `capabilities` and `fmt --diff` | The `--json` forms are the stable ones. |
| Tier 2 and tier 3 platforms | See Section 6. |
| Nightly-only features behind named flags | PRODUCTION §7. |

## 4. Editions

Editions follow the Rust model (PRODUCTION §7). An edition is a named set of changes that would break
code, such as a new keyword, a prelude name or a warning made an error. Every rule below is
**Approved December 23, 2026**, except the first, which is PRODUCTION §7:

1. A new edition comes about every 3 years, and only when there are changes worth one.
2. **Names.** An edition is named by its year. The first edition is the year that 1.0 ships.
3. **Choosing an edition.** A package picks its edition in `drics.toml`, with `[package] edition =
   "YEAR"`. All modules of a package share it. A lone `.drc` file with no `drics.toml` uses the first
   edition unless `--edition` says otherwise, so an old script never changes meaning.
4. **Editions work together.** A package on one edition can depend on a package on another. Types,
   effects and the std API are the same in every edition. An edition changes how source is read, not
   what a compiled function means.
5. **What an edition may change:** keywords and syntax, prelude names, which lints are errors, and
   defaults such as the default grants of a sandboxed run.
6. **What an edition may not change:** the meaning of effect labels, the std API, the trace format,
   or the diagnostic codes (codes are global and never reused).
7. **Migration.** Each edition change ships with a machine-applicable `drics fix` edit: `drics fix
   --edition YEAR` rewrites a package and updates its `drics.toml`. That flag does not exist yet; it
   is new. Before the edition is released, the migration is tested on every program in `programs/`,
   every example, and every DricsBench reference answer.
8. **Warning first.** Each edition change is a warning in the old edition for at least two stable
   releases before the new edition is released.

## 5. Deprecation

- An item is deprecated with at least **two stable releases** of warnings, and a `drics fix` edit
  where possible (PRODUCTION §7).
- In 1.x a deprecated item keeps working, because the promise forbids removing it. It is removed only
  in a later edition, or, for std, in 2.0. **Approved December 23, 2026.**
- Deprecation warnings use warning codes from a range that Hardik approves when the first one is
  needed. Each release's notes list what was deprecated. **Approved December 23, 2026.**

## 6. Platform tiers

Tiers follow Rust's policy (PRODUCTION §7). On December 23, 2026, Hardik decided that **Linux x86-64
is the only tier-1 platform for 1.0**.

| Tier | Promise | At 1.0 |
|---|---|---|
| **1** | Built and fully tested on every change; official binaries; the 72-hour soak and the fuzz campaigns run here | **Linux x86-64** (glibc) |
| **2** | Built on every change; official binaries; tests not guaranteed | None at first (**approved December 23, 2026**). Linux ARM64, macOS ARM64 and Windows x86-64 join when CI builds them on every change: **still open** (the December 24 CI change, which builds Windows on every change, did not decide it) |
| **3** | No promises; may work | Everything else, including Wasm through wasi-sdk (RFC 0010, approved) |

**Today, with no CI**, "on every change" means the gate run before each release:
`python3 -I bench/stage_check.py`, which runs `cargo fmt --check`, clippy, `cargo test`, the shop
example, the DricsBench references, the programs, the guide check, the doc-drift check and the speed
check. It runs on a Linux x86-64 machine, and its row goes in bench/HISTORY.md. **When CI exists**,
the same checks run on every change on tier 1 and become required for a merge, and tier 2 is built on
every change.

Platform notes that affect security: the OS sandbox of `drics mcp` (bubblewrap) exists only on
Linux. On other platforms, only the effect check and the resource limits apply (src/mcp/jail.rs).

A platform moves up a tier only when it has CI capacity and someone who maintains it. It moves down
if it stops meeting its tier (PRODUCTION §7).

## 7. Releases and support

The release channels (nightly, beta, stable every 6 weeks), LTS (every fourth stable release,
supported for 2 years) and backported security fixes are as PRODUCTION §7 and §6.4 say. Which
versions get security fixes is in [SECURITY.md](../SECURITY.md).
