# RFC 0012: Packages with effect manifests, and editor and agent tooling

- **Status:** draft (design only; no code). Written December 23, 2026, for Hardik's review.
- **Approved:** by Hardik on December 23, 2026 ("approve and continue"), with every open question taking the recommended answer.
- **Area:** tooling, registry, process. Part A is in the trusted base of AGENTS.md: manifest syntax,
  error codes, the registry, signing and everything security-related. Part B adds no syntax and
  no new language rules.
- **Edition:** no. A `drics.toml` without `[dependencies]` keeps its meaning. `[dependencies]` is
  E612 today ("not supported yet"), so no working manifest changes meaning. The new tables
  (`[grants]`, `[registries]`) and `drics.lock` are new files and keys. Nothing in `.drc` syntax
  changes.

## Summary

This RFC designs the two pieces of the toolchain that the first real users will reach for after
modules (RFC 0009): **dependencies on other packages**, and **tools for editors and AI agents**.

**Part A, packages.** `drics.toml` names dependencies with *minimum* versions, and a separate
`[grants]` table says which effects each one may use, in the same syntax as the module budgets of
RFC 0009: `"json_schema" = []` means the dependency, and everything it pulls in, is pure, and stays
pure through every upgrade. The checker enforces grants with the check it already uses for `uses`
and for budgets (E270 from RFC 0003, E610 from RFC 0009). An upgrade that makes a dependency use
`Net` fails the build (E271) until a person widens the grant. No tool widens a grant: not `drics
fix`, not `drics add`, not the MCP server. Versions are picked by **minimal version selection**
(Go's algorithm, not a SAT solver), so a build never picks up a version, and so never an effect,
that nobody asked for. `drics.lock` records each package's hash and the effects its code uses.
Packages are source only, in a small archive format of our own, with no build scripts. A registry,
later and only if pilots need it, takes trusted publishing from CI only, holds every version for a
human approval with two-factor authentication before it goes live (npm's 2026 lesson), records
Sigstore provenance, keeps a public checksum log so that it cannot serve different bytes to
different users, checks new names against typosquatting and AI-hallucinated names, and can
**yank** a version (no new locks) or **block** it (refused even when locked). `--offline` and
`drics vendor` build with no network. `drics add` shows an agent or a person what a new
dependency may do *before* it is added, and writes only pure grants.

**Part B, editor and agent tooling.** `drics lsp` is a Language Server: diagnostics, with every
machine-applicable fix as a quick fix, hover with types, effects and contracts, go to definition
across modules and into dependencies, completion that puts typed-hole suggestions first, format on
save and rename. `drics mcp` (RFC 0007, extended here) gives AI agents `check`, `fix`, `test`,
`capabilities`, `holes`, `replay`, `prove` and more as MCP tools, **read-only by default**, with
every run sandboxed by the effect system and an OS sandbox, and **no network at all**. Both share
one **incremental checker**: parse results and module interfaces are cached by content hash, so an
edit inside a function body rechecks one module, not the program. Both stay **std-only**: JSON-RPC,
framing, the lock file, SHA-256 and the archive format are hand-written, building on `src/json.rs`
and `src/manifest.rs`.

The work comes as 0.9.x patch releases after RFC 0011's stages (Section C.1), editor tooling
first, then local dependencies, then the registry. Nothing here is 0.10 or 1.0.

## Motivation

1. **Programs need code they did not write.** The G0 programs and the DricsBench shop each
   reimplemented string helpers, a JSON reader and date arithmetic. RFC 0003's HTTP, SQL and UI
   libraries, and PRODUCTION.md §9's maintained libraries (HTTP, JSON, PostgreSQL, SQLite, logging,
   time), are packages; without a package manager they cannot be used, versioned or fixed
   independently of the compiler.
2. **Supply-chain attacks are now the common case, and provenance does not stop them.** In May
   2026 a poisoned GitHub Actions cache let attackers read the OIDC token of TanStack's own release
   workflow from runner memory; over 170 malicious npm and PyPI versions went out in about five
   hours, **with valid SLSA Build Level 3 provenance** ([Aikido](https://www.aikido.dev/blog/shai-hulud-trusted-publishing)).
   PRODUCTION.md §6.3 cites the `keyv` release and 633 npm versions that passed Sigstore
   verification. Trusted publishing and signatures prove *where* a package was built. They say
   nothing about what it does. Drics can say what it does, because every effect is in a signature:
   this is the one supply-chain defense that no other mainstream registry can offer (competitors.md
   §9, item 2: none of the five agent languages limits what a dependency may do).
3. **AI agents add dependencies, and invent them.** Package hallucination rates in a USENIX
   Security 2025 study were at least 5.2% for commercial models and 21.7% for open-source ones
   ([Spracklen et al.](https://arxiv.org/html/2406.10279v3)), and attackers register the invented
   names ("slopsquatting"). In August 2025 the malicious `nx` releases used the AI command-line
   tools installed on developers' machines to search for secrets (general knowledge, not checked
   this session). An agent needs a way to add a dependency that shows what it may do and that it
   cannot use to grant itself more authority.
4. **PRODUCTION.md §8 requires `drics lsp` and an MCP server for 1.0**, and §14 lists "every tool
   in Section 8 meets its requirement" and "registry with trusted publishing, effect manifests and
   malware scanning". RFC 0007 designed `drics mcp` but not its security model in detail, and no
   RFC designs the LSP. Competitors are ahead here: Aver ships `aver-lsp`, Vera's LSP keeps a warm
   Z3 session (competitors.md §6, §7).
5. **Speed.** PLAN.md's target is under 100 ms from an edit to an error. Today every `drics check`
   merges all modules into one program and checks it from scratch (`src/modules.rs`), which is fine
   for a command but not for an editor that checks on each keystroke.

---

# Part A: Packages

## A.1 The manifest: `[dependencies]` and `[grants]`

```toml
# drics.toml
[package]
name = "shop"
version = "0.3.0"
effects = ["Io", "Net", "File", "Clock"]   # the ceiling for the package (RFC 0009)

[dependencies]
json_schema = "1.4.2"                       # registry; at least 1.4.2, below 2.0.0
stripe      = "2.1.0"
text_utils  = { path = "../text_utils" }    # a local package
csv         = { git = "https://example.org/csv.git", rev = "3f9c1e0a6b2d4c8e9f1a2b3c4d5e6f708192a3b4" }
json1       = { package = "json", version = "1.9.0" }   # a second major under another name

[grants]                                    # what each dependency may do; same form as [modules]
"json_schema" = []                          # pure, now and after every upgrade
"text_utils"  = []
"csv"         = []
"json1"       = []
"stripe"      = ["Net:api.stripe.com:443"]  # only this host and port

[modules]                                   # RFC 0009, unchanged
"pricing" = []
```

**Rules.**

- [pkg.dep.name] A dependency key is a module name (RFC 0009's rule: lowercase letters, digits and
  `_`). It is the name the package is imported by: `import stripe` loads `stripe`'s `lib.drc`,
  `import stripe.webhooks` its `webhooks.drc` (RFC 0009 §9). A key that is also a top-level module
  or directory of the package is E613, as RFC 0009 already says.
- [pkg.dep.version] A version is a full semantic version, `"1.4.2"`. It is a **minimum**, not a
  range: "at least 1.4.2, in major version 1". For `0.y.z`, the minor counts as the major, as in
  Cargo: `"0.3.1"` means at least 0.3.1 and below 0.4.0. There are no `^`, `~`, `*` or `<`
  operators; Section A.3 says why.
- [pkg.dep.source] A dependency comes from exactly one source: the default registry, a named one
  from `[registries]` (`{ version = "1.2.0", registry = "acme" }`), a `path`, or a `git` URL with a
  full 40-hex-digit commit in `rev`. A tag or branch is not accepted (E284): tags can be moved,
  which is how the `boltdb-go` backdoor hid in plain sight for three years (Section A.9).
- [pkg.grant.every] **Every dependency has an entry in `[grants]`** (E281 if not; its fix adds
  `= []`). There is no implicit default: the grant is the line a reviewer reads, so it is always
  written. A `[grants]` entry that names no dependency is E274 (RFC 0003's code for a bad grant).
- [pkg.grant.form] A grant is a list in the form of `--allow`: an effect (`"File"`), or an effect
  narrowed to paths, hosts or names (`"File:./uploads"`, `"Net:api.stripe.com:443"`,
  `"Env:STRIPE_KEY"`). This replaces RFC 0003's inline `effects = [...], net = [...]` form, so that
  module budgets, dependency grants and run grants have one syntax (RFC 0009 open question 7 asked
  for exactly this). `Unsafe` must be written by name and is never implied (E273).
- [pkg.grant.ceiling] A grant may not be wider than the package's own `effects` (E270 with the
  note "the package itself may not use `Net`"), as module budgets may not (E611).
- [pkg.grant.transitive] **A grant bounds the whole subtree.** The effects that `stripe` may grant
  to its own dependencies are at most those the application granted `stripe`. A package can pass on
  authority it was given, never create it (RFC 0003 open question 3; this RFC takes the proposed
  answer). So `"json_schema" = []` makes every package under `json_schema` pure too.

**Who may edit what.** `[dependencies]` and `drics.lock` change with versions; `[grants]` changes
only when someone decides a dependency may do more. Keeping them in separate tables makes a
widening a one-line diff in one table, which a code-owners rule or a CI check can single out
(Section A.8). Tools may add `= []` lines, which grant nothing; only a person widens a grant.

## A.2 Effect manifests: what is checked, and where

The effect set of a package version is a fact about its source, which the checker computes:

- [pkg.uses] **`uses(p@v)`** is the set of effect labels written or inferred anywhere in the
  package's modules: exactly the set RFC 0009 [mod.budget.rule] checks against a budget, over every
  module of the package. It is printed in `drics capabilities --deps` and recorded in the lock.
  Effect variables (`uses e`) are not in it: the effects they pass on are the caller's
  (RFC 0009 §7.3), so a pure `map`-like helper library is pure.
- [pkg.declared] A published package also writes its own `[package] effects`. That is its
  **declared** manifest. The registry and the client both check `uses ⊆ declared`; the declared set
  is what the registry shows before anyone downloads the code.
- [pkg.check] **E270** (RFC 0003): when the application is built, every package `d` must satisfy
  `uses(d) ⊆ G(d)`, where `G(d)` is its effective grant (the application's grant, narrowed by each
  package on the way down). The diagnostic names the function and the call path, as E610 does:

  ```
  error[E270]: dependency `json_schema` 1.4.3 uses `Net`, but drics.toml grants it nothing
    --> ~/.drics/src/json_schema@1.4.3/fetch.drc:12:40
     |
  12 | pub fn load_remote(url: Str) -> Result<Schema, Str> uses Net {
     |                                                     ^^^^^^^^
     = note: drics.toml, line 14: "json_schema" = []
     = note: `Net` is used by: load_remote → http.get
     = fix: keep json_schema at 1.4.2, or, after reviewing the change, widen the grant in
            drics.toml yourself. No tool widens a grant.
  ```

- [pkg.check.local] **The client never trusts the registry's effect set.** Packages are source,
  and the client checks every package with its own checker before the build uses it. The registry's
  computed set is a preview and a scanning signal, not a security decision.

**Why this is sound, and its limits.** By CORE_CALCULUS.md Theorem 6 a term typed with effects `ε`
performs only operations in `ε`, and Drics has no globals and no ambient authority (PRODUCTION.md
§6.1). A dependency's functions run only with the capabilities passed to them, narrowed to the
grant (RFC 0003 A4.2), so a dependency granted `Net:api.stripe.com:443` that connects elsewhere gets
`Err(Denied)`. The limits, stated plainly in the Reference and the docs:

1. **Theorem 6 is not proved in Lean yet**, and the checker and interpreter can have bugs. Until
   both are true and audited, grants are one wall, and `drics run --allow` and the OS sandbox of
   RFC 0007 §4 are another.
2. **`Unsafe` (FFI, RFC 0005) ends the guarantee** for the package that has it: foreign code can do
   anything. That is why it is granted by name (E273) and flagged in every listing.
3. **Pure is not harmless.** A pure package can return wrong answers (a URL validator that accepts
   an attacker's host), loop forever or use memory. It cannot read a file, open a socket or read the
   environment, which is what nearly every published package attack does
   ([crates.io: faster_log](https://blog.rust-lang.org/2025/09/24/crates.io-malicious-crates-fasterlog-and-asyncprintln)
   read source files for wallet keys and sent them out; under `= []` it would not have compiled).
4. **Data passed out.** A pure package can encode a secret it was given into a value its
   effectful caller then sends. Grants limit authority, not information flow.

## A.3 Resolution: minimal version selection

**Recommendation: minimal version selection (MVS), as in Go modules.** Each package's manifest lists
the minimum version of each dependency. The build uses, for each package identity, the **highest of
the minimums** that anyone in the graph asks for, and nothing newer.

- [pkg.identity] A package identity is (source, name, major). Two majors of one package are two
  identities and may both be in a build, under two keys (`json` and `json1` above). Within one
  identity there is exactly one version per build.
- [pkg.mvs] The build list is computed by walking the graph from the root and taking, per identity,
  the maximum minimum. It is deterministic, needs no lock file to be reproducible, and is a few
  hundred lines with no search: no backtracking, no solver.
- [pkg.mvs.root] Only the root package's manifest may `exclude` a version or `replace` a package
  (with a path or a fork); a dependency's excludes and replaces are ignored, as in Go.
- [pkg.update] Versions move only when someone asks: `drics add` (one new dependency), `drics update
  json_schema` (one package to its newest version in its major), `drics update --patch` (every
  package to its newest patch), `drics update` (every package). Every update prints the effect diff
  first (A.5).

**Why MVS for Drics.**

| | MVS (Go) | Newest-compatible with a solver (Cargo, npm, PubGrub in Dart, Swift PM, uv) |
|---|---|---|
| A fresh build with no lock | Same versions as yesterday | Newest versions published since, so possibly new code and new effects |
| Reproducible without a lock | Yes | No; the lock is load-bearing |
| Algorithm | Linear in the graph | NP-complete in general; PubGrub gives good errors but is thousands of lines |
| Conflicts | None: one maximum always exists | "No version satisfies..." with long explanations |
| Gets fixes automatically | No: `drics update --patch`, `drics audit` | Yes, on the next resolve |
| Upper bounds (`<1.5`) | No; the root can `exclude` | Yes |

The decisive row is the first. A solver that picks the newest compatible version turns "someone
published `json_schema` 1.4.3 an hour ago" into "your next CI run uses it", which is the window
every 2025 and 2026 worm used (`chalk` and `debug` in September 2025 were caught in about two hours;
TanStack's in five). With MVS a new version enters a build only through an explicit command that
shows its effects. The cost, no automatic fixes, is paid by `drics audit` (A.6) and
`drics update --patch`, which a CI job can run weekly and open as a reviewed change. Enforced
semantic versioning (A.4) removes most of the reason for upper bounds.

## A.4 Enforced semantic versioning, with effects and contracts

Because a Drics signature carries its effects and its contracts, the registry can check that a
version number tells the truth, as Elm's package manager does for types (general knowledge).
`drics publish` computes the **API diff** against the previous version in the same major:

| Change to a `pub` item | Needs |
|---|---|
| Removed, renamed, or a parameter or return type changed | a new major |
| **An effect added to its `uses`** | a new major |
| A `requires` made stronger, or an `ensures` made weaker (syntactically, or by `--prove` when z3 is available) | a new major |
| A field or variant added to a `pub` type that callers can build or match | a new major |
| A new `pub` item; an effect removed; a `requires` weakened | a new minor |
| Only bodies changed, `uses` and contracts unchanged | a patch |

A refused publish is **E288** with the diff and the version it needs. The effect row matters most:
in Drics a function that starts using `Net` must declare it, so its callers must declare it too.
The "logging library that suddenly phones home" therefore needs a new **major** version, which MVS
never selects on its own and which is a new identity with its own grant line. E271 still catches the
rest: a new major that someone does choose, a package whose grant was wider than what it used, and
every source that is not the registry (git, path), where nothing enforces version numbers.

## A.5 The lock file and effect diffs

`drics.lock` is generated, sorted and stable, in the TOML subset that `src/manifest.rs` already
parses (tables with quoted keys, strings, string lists):

```toml
# drics.lock: generated by drics; commit it; do not edit
lock = 1
drics = "0.9.N"

["json_schema@1.4.2"]
source = "registry"
hash = "sha256:6a1f0c...e93b"
uses = []
deps = ["text_core@0.3.1"]
log = "31337"                  # index of the entry in the registry's checksum log (A.7)

["stripe@2.1.0"]
source = "registry"
hash = "sha256:0b7d44...19ac"
uses = ["Net"]
deps = ["http@1.2.0", "json_schema@1.4.2"]
log = "29140"

["csv@3f9c1e0"]
source = "git+https://example.org/csv.git#3f9c1e0a6b2d4c8e9f1a2b3c4d5e6f708192a3b4"
hash = "sha256:aa02b1...7f00"
uses = []
deps = []
```

- [pkg.lock.hash] `hash` is the SHA-256 of the package's canonical archive (A.7). Every byte fetched
  is checked against it before it is unpacked; a mismatch is **E275** and nothing is built.
- [pkg.lock.locked] `drics build --locked` (the CI form) fails with **E276** if the lock is missing
  or would change. Without `--locked`, a manifest edit updates the lock and says so.
- [pkg.lock.uses] `uses` records what each version's code used when it was locked.
- [pkg.e271] **E271** (RFC 0003): when an update or a new lock makes `uses(d)` grow, the command
  stops before writing the lock, and prints the diff per function:

  ```
  error[E271]: json_schema 1.4.3 uses `Net`, which 1.4.2 did not
     = new: pub fn load_remote (fetch.drc:12) → http.get
     = provenance: built from github.com/<owner>/json_schema at 9e1c2f0 by .github/workflows/release.yml
     = published 3 hours ago; 1.4.2 was published 41 days ago
     = this is how most supply-chain attacks start: a new release that reaches the network
     = fix: stay on 1.4.2 (`drics update` changed nothing), or review the change and widen
            "json_schema" in [grants] yourself, then run `drics update json_schema` again
  ```

  When the new effect is outside the grant, the build would fail with E270 anyway; E271 is the
  message for the upgrade, with the old and the new version. When it is inside a grant that was
  wider than needed, E271 still stops the update, and **W279** ("the grant of `stripe` allows
  `File`, which it does not use") encourages grants that are exactly what is used, so that every
  increase is a grant change. Recommended: W279 on by default.
- [pkg.reproducible] A build is a function of the toolchain version, `drics.toml`, `drics.lock` and
  the sources. There is no build-time code (RFC 0003 A4.4: no install scripts; code generation, when
  it exists, is pure, E272), no network during a build, and no environment input. Two machines with
  the same lock produce the same check result and, with RFC 0010's C backend, the same C source;
  the bytes of the binary then depend on the C compiler, which PRODUCTION.md §6.2 pins.

## A.6 Commands

| Command | What it does | Writes |
|---|---|---|
| `drics add NAME[@VERSION]` | Fetches and checks the package, shows what it may do (below), adds it | `[dependencies]`, `[grants]` only as `= []`, `drics.lock` |
| `drics update [NAME] [--patch]` | Moves versions forward, one effect diff per package | `[dependencies]`, `drics.lock` |
| `drics remove NAME` | Removes the dependency and its grant | `drics.toml`, `drics.lock` |
| `drics fetch` | Downloads what the lock names into the cache, checking hashes | the cache |
| `drics vendor` | Copies every locked package into `vendor/` | `vendor/` |
| `drics capabilities --deps` | One row per package: grant, `uses`, the functions that use each effect, `Unsafe` marked | nothing |
| `drics audit` | Advisories (yanked, blocked, known vulnerabilities) for the locked versions, every granted effect in the tree, and grants wider than used | nothing |
| `drics grant NAME EFFECT...` | **For people:** widens a grant after showing the diff; refuses unless stdin is a terminal and the answer is typed | `[grants]` |
| `drics publish` | Checks, computes `uses` and the API diff, packs the archive, uploads it to the stage | nothing local |

**`drics add`, the path for agents.** It never adds a package it has not checked, and it never
widens a grant:

```
$ drics add stripe
stripe 2.1.0  (registry; published 64 days ago; 1,204 dependents)
  source:     github.com/<owner>/drics-stripe at 0b7d44e, built by .github/workflows/release.yml
  effects:    Net   ← pub fn charge, pub fn refund, pub fn list_charges (via http.post, http.get)
  hosts:      api.stripe.com:443 (literal hosts in the code)
  pulls in:   http 1.2.0 (Net), json_schema 1.4.2 (pure)
  similar names: none

stripe needs effects, so drics add did not add it. To add it, a person runs:
    drics grant stripe Net:api.stripe.com:443
or adds these lines to drics.toml:
    [dependencies]  stripe = "2.1.0"
    [grants]        "stripe" = ["Net:api.stripe.com:443"]
```

- A **pure** package is added at once: the `[dependencies]` line, `"name" = []` in `[grants]`, and
  the lock. Adding a pure package grants nothing, so a tool may do it.
- A package that needs effects is **not added**; the command prints the exact lines and exits 1.
  `--json` gives the same report for agents, with `"needs_grant": ["Net:api.stripe.com:443"]`.
- A name that does not exist is **E277**, with the closest existing names and the note that models
  invent package names, so the agent should not try variations. A name within edit distance 2 of a
  much more used package, or a package younger than the cooldown, is **W275** or **W276**, and
  `drics add` asks for `--yes` (which an agent may pass, but the warning is in the transcript).
- [pkg.cooldown] **Cooldown.** `drics add` and `drics update` skip versions published less than
  72 hours ago (configurable with `[package] cooldown = "72h"`; `--no-cooldown` for an urgent fix,
  which prints a warning). Most worms of 2025 and 2026 were found within hours; a cooldown turns
  "within hours" into "never reached us". pnpm and others have shipped the same idea
  (`minimumReleaseAge`; general knowledge).

## A.7 Source archives, the cache and offline builds

- [pkg.archive] **A package is source.** The archive is a format of our own, `.drcpkg`, chosen
  because it can be written and read in under 300 lines of std-only Rust and has no corner cases:
  a header with the format version, then the files in byte order of their paths, each as path
  length, path, content length, content; no compression (the transport may compress), no
  timestamps, no owners, no modes, no symbolic links. Paths are relative, `/`-separated, with no
  `..`, no `.` segment, no leading `/`, no `\`, no NUL and no name that differs from another only by
  case (so the same archive unpacks the same on macOS and Windows). Only `drics.toml`, `.drc` files,
  `README.md`, `LICENSE*`, `NOTICE` and files under `data/` are allowed, with a size limit (proposed
  10 MB per package). Packing is deterministic, so a package built from one commit has one hash.
  This avoids the path-traversal and link bugs of tar and zip by having nothing to get wrong.
- [pkg.cache] The cache is content-addressed: `~/.drics/src/<name>@<version>/` unpacked read-only,
  with the archive under `~/.drics/archive/sha256/<hash>`. A cached package is verified against the
  lock's hash every time it is unpacked, not just when downloaded.
- [pkg.offline] `--offline` never opens a connection; anything missing from the cache or `vendor/`
  is **E280**, naming it. **`drics lsp` and `drics mcp` are always offline** (Part B).
- [pkg.vendor] `drics vendor` writes `vendor/<name>@<version>/` and `vendor/drics-vendor.lock` (the
  hashes). When `vendor/` exists, builds read only from it; `drics vendor --check` fails if it does
  not match the lock (for CI). This is the "pinned and vendored" level of PRODUCTION.md §6.2 for
  projects that need it, and works with no registry.
- [pkg.mirror] **Mirrors for companies.** The registry's read side is static files (the index, the
  archives and the checksum log, below), so a mirror is a copy of a directory:
  `[registries] default = "file:///srv/drics-mirror"` or an internal HTTPS host. Names resolve from
  exactly one registry each (A.1 [pkg.dep.source]); a package name present in two configured
  registries is **E285** unless the manifest says which, so an internal package can never be
  replaced by a public one of the same name ("dependency confusion").
- [pkg.fetch] **Transport.** The Rust standard library has no TLS. Rather than write TLS, the
  client runs the system's `curl` (and `git` for git sources) as a child process with fixed
  arguments, as Cargo can with `net.git-fetch-with-cli`, and treats every byte it returns as
  untrusted until the hash matches. Integrity comes from the lock and the log, not from the
  connection. (Open question 3.)

## A.8 Effect policies in review and CI

Grants are policy, and a policy that the code under it can change is not one (RFC 0009 §7.3). The
toolchain cannot stop a person or an agent with a shell from editing `drics.toml`; it can make every
widening a separate, visible event:

- `drics capabilities --diff <rev>` (RFC 0009 open question 6, proposed here as a command) prints
  every grant, budget and `uses` that grew since a commit. CI runs it on each pull request and fails
  if any grew without an approval from the code owner of `drics.toml`.
- The agent skill (RFC 0007 §2) says: never edit `[grants]`, `[modules]` or `[package] effects`; on
  E270, E271 or E610, stop and report the `drics add` or `drics capabilities` output to the person.
- Agent harnesses can deny writes to `drics.toml` outright; the docs give the recipe.

## A.9 How other package managers compare

| | Cargo (crates.io) | Go modules | npm | Deno / JSR | Swift PM | **Drics (proposed)** |
|---|---|---|---|---|---|---|
| Resolver | Backtracking, newest compatible | MVS | Newest compatible, nested copies | npm-like semver ranges | PubGrub, newest compatible | MVS |
| Lock and hashes | `Cargo.lock` with SHA-256 | `go.sum` plus a public checksum database | `package-lock.json` with integrity hashes | `deno.lock` with hashes | `Package.resolved` (commit pins) | `drics.lock`: hash, effects, log index |
| Code at build or install | `build.rs` and procedural macros run anything | None | `preinstall`/`postinstall` scripts | None for JSR; npm packages through npm | `Package.swift` is Swift code; plugins | None (pure code generation only, E272) |
| Per-dependency permissions | None | None | None | Process-wide `--allow-net` etc. | Plugins ask before writing or using the network | **Per package, static, narrowed, diffed on upgrade** |
| Publishing | Tokens; trusted publishing added in 2025 | No registry: any git host; the proxy caches | Tokens, 2FA, trusted publishing, **staged publishing with 2FA approval (GA May 2026)** | OIDC from GitHub Actions, provenance | Git tags; registry spec (SE-0292, signing SE-0391) | OIDC only, staged with 2FA approval, provenance |
| Names | Flat, first come | Domain paths | Flat plus `@scope/` | `@scope/name` only | Git URLs | Flat, with typosquat and hallucination checks |
| Removal | Yank (locks keep working) | None: the proxy keeps everything | Unpublish within 72 hours, deprecate | Yank | Delete the tag (and break everyone) | Yank, and **block** for malware |

**Incidents and what each teaches.**

- **npm.** `left-pad` (2016): an author unpublished a package that thousands of builds needed, so
  registries stopped allowing deletion (general knowledge). `event-stream` (2018): a maintainer
  handed the package to a stranger, who added code targeting one wallet application (general
  knowledge). `ua-parser-js` (2021): a hijacked account published a cryptominer (general
  knowledge). `colors` and `faker` (2022): the author himself broke them, so even a legitimate owner
  is a risk (general knowledge). `chalk`, `debug` and 16 more (September 2025): a phished maintainer
  account published malware into packages with about two billion weekly downloads, caught in hours.
  **Shai-Hulud** (September 2025) and **Mini Shai-Hulud** (May 2026): self-spreading worms that
  stole tokens and republished every package their victims maintained; npm moved to short-lived
  granular tokens, then invalidated every token that bypasses 2FA, and made **staged publishing**
  generally available: CI uploads to a stage, and a human approves with 2FA before the version can
  be installed ([GitHub, May 2026](https://blog.github.com/changelog/2026-05-22-staged-publishing-and-new-install-time-controls-for-npm/),
  [Socket](https://socket.dev/blog/npm-invalidates-tokens-mini-shai-hulud)). The TanStack attack
  in the same wave **used** trusted publishing, with valid provenance. *Lessons for Drics: no
  install scripts; no long-lived tokens; a human approval step that a stolen CI token cannot pass;
  a cooldown; and a signal that does not depend on who built the package, which is the effect diff.*
- **Cargo.** `rustdecimal` (2022) and `faster_log` / `async_println` (September 2025): typosquats of
  real crates; the 2025 pair scanned source files for private keys and sent them out, with 8,424
  downloads before removal
  ([Rust blog](https://blog.rust-lang.org/2025/09/24/crates.io-malicious-crates-fasterlog-and-asyncprintln)).
  `build.rs` and procedural macros run arbitrary code on the developer's machine at build time,
  which no per-crate permission can cover. *Lessons: check new names against popular ones; never
  run package code at build time; a grant of `[]` would have made both crates fail to compile.*
- **Go.** `github.com/boltdb-go/bolt` (published 2021, found January 2025): a typosquat of
  `boltdb/bolt` with a remote-access backdoor. After the module proxy cached the malicious version,
  the author moved the git tags to clean code, so anyone reading the repository saw nothing while
  the proxy served the backdoor for three years
  ([Socket](https://socket.dev/blog/malicious-package-exploits-go-module-proxy-caching-for-persistence)).
  Go's design is otherwise the strongest of the five: MVS, no build-time code, and a public checksum
  database that makes a version's bytes immutable. *Lessons: take MVS and the checksum log; never
  accept tags as pins; review the archive the registry serves, not the repository; immutability
  needs a "block" status, or it preserves malware forever.*
- **Deno and JSR.** Deno's permissions (`--allow-net`, `--allow-read`) are per process, so granting
  the network to one library grants it to every library (RFC 0003 alternatives). JSR requires
  scoped names, publishes source, and supports tokenless publishing from GitHub Actions with
  provenance (general knowledge, not checked this session). *Lessons: permissions must be per
  package to matter; scopes reduce squatting but lengthen every name.*
- **Swift PM and CocoaPods.** Swift PM fetches git repositories by URL and pins commits, so it
  depends on tags and hosting accounts; `Package.swift` is executable Swift; command plugins must
  ask before writing to the package or using the network, the closest precedent to a grant prompt
  (general knowledge). CocoaPods' trunk server had flaws (CVE-2024-38368, CVE-2024-38366, July 2024)
  that let anyone claim thousands of orphaned pods and run code on the server
  ([NVD](https://nvd.nist.gov/vuln/detail/CVE-2024-38368)). *Lessons: ownership transfers and
  account recovery are attack surface; a registry run by one person must be small.*
- **xz-utils (2024)**, not a registry, is the other lesson: the release tarball contained code that
  the git repository did not (general knowledge). *Lesson: the registry verifies that the archive
  is exactly the packed tree of the commit named in its provenance.*

## A.10 The registry

The registry is a **separate service**, outside this repository's agents' reach (AGENTS.md: "never
touch ... the registry"). Its design follows PRODUCTION.md §6.3 and the lessons above, and it is
small enough for one maintainer to run, because the read side is static files.

**Publishing.**

1. [reg.publish.oidc] **Trusted publishing only.** A package is linked to one repository and one
   workflow file (and optionally one protected environment). CI exchanges its OIDC token for a
   **stage-only** upload credential, valid for minutes, for that package. There are no long-lived
   tokens and no publishing from a laptop.
2. [reg.publish.stage] **Staged.** An upload goes to the package's stage, where it cannot be
   installed. A maintainer approves it on the website with a passkey or another phishing-resistant
   second factor. The approval page shows what a reviewer needs: **the effect diff** against the
   previous version (per function), the API diff and semver verdict (A.4), new dependencies and
   their grants, `Unsafe`, the file list diff, and the scanner's findings. A stolen CI token can
   stage a version but not release it; a phished password cannot approve one without the passkey.
3. [reg.publish.verify] **The registry re-derives everything.** It fetches the commit named in the
   provenance, packs it with the same deterministic packer, and refuses the upload (E287) unless
   the bytes are identical. It runs the Drics checker on the archive and refuses a version whose
   `uses` is not within its declared effects or whose version number fails A.4 (E288).
4. [reg.publish.sigstore] **Provenance.** CI signs the archive digest keylessly with Sigstore:
   the OIDC identity gets a short-lived certificate and the signature goes into the Rekor
   transparency log. The registry checks that the certificate's identity is the package's linked
   repository and workflow and stores the bundle. The registry shows provenance; PRODUCTION.md's
   point stands: provenance proves where a package was built, not that it is safe.
5. [reg.publish.first] A **new package name** additionally needs the owner's approval of the first
   version, the typosquat checks below, and a wait (proposed 24 hours) before the first version can
   be installed.

**Reading.**

- [reg.index] The index is static files: one file per package name, listing versions with hash,
  declared effects, computed `uses`, dependencies, provenance summary, publish time and status.
  The archives are static files by hash.
- [reg.log] **The checksum log.** Every (name, version, hash) the registry ever serves is appended
  to a Merkle-tree transparency log, in the style of Go's checksum database, with signed tree
  heads (Ed25519) and static tiles (the C2SP `tlog-tiles` layout; general knowledge). The client
  checks each new lock entry's inclusion proof and that each tree head it sees is consistent with
  the last one it saw. So the registry cannot change a version's bytes, or show one user different
  bytes than everyone else, without the log showing it. Anyone can mirror and audit the log.
- [reg.status] **Yank and block.** A *yanked* version is never chosen for a new lock, but existing
  locks keep building, with W277. A *blocked* version (malware, or a credential leak in the code) is
  refused even when locked (**E278**), and its archive is no longer served; the index keeps the
  hash and the reason, so the log stays consistent. Only the registry maintainers block; a package
  owner may yank. No version can be deleted or re-published with other bytes.

**Names.** Flat names (`json_schema`), because the name is what code imports and Drics has one
import form (open question 5 considers scopes). New names are checked:

- normalised: names are already ASCII lowercase, digits and `_`; `json_schema`, `jsonschema` and
  `json__schema` are the same name for squatting purposes, and only the first registered may exist;
- refused within Damerau-Levenshtein distance 1 of any of the most-used names, and held for review
  within distance 2, unless the requester owns the similar package;
- refused if the name is on the **hallucination list**: names that models try to `drics add` but
  that do not exist. DricsBench runs (PRODUCTION.md §8) and E277 reports from `drics add --json`,
  counted by name with no user data, feed the list, so the names that models invent are reserved
  before an attacker registers them;
- reserved prefixes for the project (`drics_`, `std_`) and for the standard-library names E613
  already reserves.

**Scanning.** Every staged version is scanned before the owner can approve it, and the results
are on the approval page and, after release, public: the effect diff (the strongest signal), new
`Unsafe`, new literal hosts and paths, long encoded strings, very large generated files, a version
whose code differs from its predecessor far more than its version number says, and a new
dependency on a package younger than 30 days. Findings never block on their own (false positives
would train owners to click through); they are shown, and a high score holds the version for a
maintainer's look. Reports from users go to a public `report` form, and a confirmed report blocks
the version and locks the publisher.

**Accounts.** Sign-in through a code host; a passkey required for every owner; ownership transfer
needs both parties' passkeys and is shown publicly for 30 days on the package page (the
event-stream case); account recovery never by email alone (the CocoaPods case).

## A.11 New error codes (E275–E299, the range RFC 0003 reserved for registry and packaging)

Proposed; all are in the trusted base and need Hardik's approval. RFC 0003's E270–E274 keep their
meanings (E274 now also covers a `[grants]` entry that names no dependency).

| Code | Message | Fix |
|---|---|---|
| E275 | `{pkg}@{v}`: the downloaded or cached archive does not match the hash in drics.lock | none automatic: delete the cache entry and fetch again; if it repeats, report it |
| E276 | `--locked`: drics.lock is missing or would change (`{what}`) | run the command without `--locked` and commit the lock |
| E277 | no package `{name}` in `{registry}` | the closest names; "models invent package names: do not try variations" |
| E278 | `{pkg}@{v}` is blocked: `{reason}` | move to `{safe_version}`, or remove the dependency |
| E279 | `{pkg}@{v}`: its checksum log entry or signature cannot be verified | none automatic; report it |
| E280 | `--offline`: `{pkg}@{v}` is not in the cache or `vendor/` | `drics fetch` with the network, or `drics vendor` |
| E281 | dependency `{pkg}` has no entry in `[grants]` | the edit adds `"{pkg}" = []` (pure; it grants nothing) |
| E282 | a malformed version or source for `{pkg}` (`^`, `~`, a range, two sources at once) | the accepted form, with the example |
| E283 | `{pkg}` imports `{dep}`, which its drics.toml does not list | add it to the dependency's manifest (a fix in that package) |
| E284 | `git` source with a tag, a branch or a short commit instead of a full 40-digit commit | resolve it: `rev = "{commit}"` |
| E285 | `{name}` exists in two registries (`{a}`, `{b}`) | `registry = "..."` on the dependency |
| E286 | two dependency keys for one package identity | remove one |
| E287 | publish: the archive differs from the packed tree of `{commit}` | publish from the commit's tree only |
| E288 | publish: `{change}` needs version `{v}` (major/minor) | the version number |
| E289 | a `.drcpkg` archive is malformed (path, size, duplicate or case-colliding name) | none; report it |
| W275 | `{name}` is close to the much more used `{other}` | check the name; `--yes` to continue |
| W276 | `{pkg}@{v}` was published {h} hours ago, inside the cooldown | wait, or `--no-cooldown` |
| W277 | drics.lock uses yanked `{pkg}@{v}` | `drics update {pkg}` |
| W278 | `{pkg}@{v}` has a known vulnerability `{id}` | `drics update {pkg}`, with the fixed version |
| W279 | the grant of `{pkg}` allows `{effect}`, which it does not use | narrow the grant (a person edits drics.toml) |

E290–E299 and W280–W289 stay reserved.

---

# Part B: Editor and agent tooling

## B.1 `drics lsp`

`drics lsp` speaks the Language Server Protocol 3.17 over standard input and output, from the same
binary as the compiler, so the editor and `drics check` can never disagree. It never runs program
code, never fetches packages, and never edits `drics.toml`.

| LSP feature | What Drics gives |
|---|---|
| `textDocument/publishDiagnostics` | Every diagnostic of `drics check`, with its code (linked to the error index through `codeDescription`), its notes as `relatedInformation`, and `drics.toml` lines (E610, E270) shown in `drics.toml` itself |
| `textDocument/codeAction` | Every fix with edits becomes a `quickfix`: `machine` fixes are `isPreferred`, `likely` fixes are offered but not preferred, multi-file edits become one `WorkspaceEdit`. `source.fixAll.drics` runs `drics fix` (safe fixes only). A hole with one candidate (E031) offers `fill-hole`, never preferred, as `drics fix` applies it only with `--code E031` |
| `textDocument/hover` | The type of the expression; for a function its signature with `uses`, `requires` and `ensures`, its doc comment, and the call path of each effect (as `drics capabilities`); for a module name its budget and where it comes from; for a dependency its version, grant and `uses` |
| `textDocument/definition`, `references` | Across modules, through the table that `src/modules.rs` already builds (`m.x` to the item `x` of module `m`), and into dependencies' sources in the cache, opened read-only |
| `textDocument/completion` | In-scope names with their types, best fit first (the ranking E031 already computes); after `m.`, the public items of `m`; after `value.`, the methods of its type. Functions whose effects are not allowed at the cursor are listed last, marked "needs `uses Net`". **At a hole** (`?name`, `_`), the E031 suggestions come first, then the names of the expected type |
| `textDocument/formatting` | `drics fmt` on the buffer, returned as one edit. The client's tab and width options are ignored: the formatter has no options. A buffer that does not parse is left as is. Format on save is the client's setting; the server advertises `documentFormattingProvider` |
| `textDocument/rename`, `prepareRename` | Locals, functions, types, fields, variants and imports, across every module under the root, as one `WorkspaceEdit`. Refused with the reason when the new name is taken (E011), would clash with an import (E606), is a keyword, or the item is in a dependency |
| `textDocument/inlayHint` (later) | The inferred `uses` of function literals and the inferred types of `let` |

**Details that decide whether it works.**

- **Positions.** LSP counts columns in UTF-16 code units unless the client accepts another
  encoding; the server offers `utf-8` through `general.positionEncodings` (LSP 3.17) and converts
  otherwise. `src/diag.rs` works in byte offsets, so the conversion is one function with tests on
  non-ASCII lines (the README's column rule counts characters, which neither encoding is).
- **Documents.** The client's open buffers override the files on disk; full-text sync first,
  incremental sync once the checker is incremental (B.3). Debounce of about 100 ms, and a check in
  progress is cancelled when a newer edit arrives (`$/cancelRequest` and a revision counter).
- **Workspace trust.** Opening a folder must be safe even if the folder is hostile: the server
  reads files under the root and the cache, and runs nothing. Code lenses such as "run test" only
  send a command to the client, which runs `drics test` in a terminal under the user's control.
  `--prove` is never run automatically, because it starts z3.
- **Clients.** A minimal VS Code extension (a manifest and a few dozen lines that start
  `drics lsp`) and documented settings for Neovim, Helix, Zed and Emacs. The extension is a
  separate repository; this RFC needs only the server.

## B.2 `drics mcp`

RFC 0007 §1 proposed `drics mcp` with `check`, `fix`, `run`, `test`, `explain`, `effects`, `context`
and `lookup`. This RFC keeps those and adds the tools of the features built since (holes, replay,
prove, budgets, packages), and specifies the security model that RFC 0007 sketched.

**Tools.** Every tool takes paths relative to the server's root, and returns structured JSON (the
same JSON as `--json` on the command line) plus a short text summary.

| Tool | Does | Default | Annotations |
|---|---|---|---|
| `check` | `drics check --json` on a file or a program | | read-only |
| `holes` | Only the E031 holes, with `expected_type`, `effects`, `in_scope`, `suggestions` | | read-only |
| `capabilities` | `drics capabilities --json`, with `--deps` | | read-only |
| `context`, `explain`, `lookup` | As RFC 0007 | | read-only |
| `fix` | `drics fix` | `dry_run: true`: returns the diff; writing needs `--write` | read-only unless `--write` |
| `fmt` | `drics fmt` | `--diff`; writing needs `--write` | read-only unless `--write` |
| `test` | `drics test`, with `filter`, `props` | sandboxed (below) | read-only |
| `run` | `drics run` | sandboxed; grant `Io` captured | read-only |
| `replay` | `drics replay --check` or `--diff` with a trace under the root | performs no effect (README: "replay touches nothing") | read-only |
| `prove` | `drics check --prove`, with `only`, `timeout_ms` (capped) | starts z3 from the server's configuration, never from the agent's input | read-only |
| `deps` | The locked packages, their grants, `uses` and advisories in the cache | offline | read-only |
| `add_preview` | The `drics add --json` report for a name | only with `--registry-read` | read-only, open world |

There is **no** tool that writes `drics.toml`, `drics.lock`, a sandbox policy or `vendor/`, adds a
dependency, widens a grant or a budget, publishes, or fetches. An agent that needs a dependency gets
`add_preview`'s report (or, offline, the advice to ask) and hands it to the person.

**Security model.**

1. **One root.** `drics mcp --root DIR` serves files under `DIR` only. Every path is resolved,
   `..` and symbolic links included, and one outside the root is refused (**E446**). Dependencies
   are read from the cache, read-only.
2. **Read-only by default.** Without `--write`, no tool changes a file; `fix` and `fmt` return
   diffs, and `run` cannot `--record` (a trace can hold secrets, README). A write tool called
   without `--write` returns **E447** with the flag to use. The tool annotations
   (`readOnlyHint`, `destructiveHint: false`, `openWorldHint: false`) say the same, so clients can
   auto-approve the read-only ones.
3. **Every run is sandboxed**, by two walls, as RFC 0007 §4 says. The first is the effect check:
   `run`, `test` and `--props` start with E440 if the program needs more than the grant. The
   server's grant is fixed when it starts (`--allow`, default `Io` captured into the result, plus
   `File` read-only under the root for `test`, because tests read fixtures), and the agent can
   narrow it per call but never widen it. **`Net` cannot be granted through MCP at all, nor `Env`
   or `Unsafe`** (**E448**); `File` writes only with `--write` and only under the root. The second
   wall is the operating system: each run is a child process with no network namespace (Linux),
   Landlock limited to the root, and time, memory and output limits (proposed 10 s, 512 MB,
   1 MB of output, all lowered by the server's flags). Until Theorem 6 is proved and the
   interpreter audited, the second wall is not optional where the OS supports it; where it does
   not, the server says so at start and in every run result.
4. **No network.** The server opens no connection, `--offline` is forced for everything it runs,
   and `prove`'s z3 is started with no network. The single exception is `add_preview` with
   `--registry-read`, which reads the public index and nothing else (open question 9).
5. **Output is data.** Results include text the server did not write: the program's output, test
   names, string literals in diagnostics, dependency documentation. The server returns these in
   their own JSON fields (`stdout`, `source_excerpt`), truncated, never mixed into the summary, and
   the skill tells agents that text from a program is not an instruction. This does not solve
   prompt injection, which is the client's problem, but it gives the client what it needs to
   handle it.
6. **Same version, no state.** The server is the compiler; it keeps only caches (B.3). It logs
   each call (tool, arguments, duration, result code; not file contents) to standard error, so a
   person can see what an agent did.

**Protocol.** MCP's stdio transport sends one JSON message per line; LSP sends a `Content-Length`
header before each message. One JSON-RPC 2.0 core (requests, responses, notifications, errors,
cancellation) serves both, with two small framing functions. The MCP revision is the one RFC 0007
names (2025-11-25), negotiated at `initialize`.

## B.3 Incremental checking

Today `src/modules.rs` merges every module into one program with renamed names and checks it from
scratch. That is the right design for correctness and keeps every tool unchanged; this section adds
caches around it in three steps, each measurable, and each keeping the uncached path as the
reference (the same discipline as the VM and the tree-walker).

1. **Parse cache.** Each file's tokens and syntax tree are kept, keyed by the SHA-256 of its
   text. An edit re-parses one file. Cheap to build, and it already removes most of the work for
   large programs whose modules do not change.
2. **Module interfaces.** For each module, the checker produces an **interface**: the `pub`
   signatures with their inferred effects, contracts, types, fields and variants (what `drics
   context` prints, RFC 0007 §8), and a hash of it. A module's body is checked against the
   interfaces of the modules it imports, not against their bodies. When an edit leaves a module's
   interface hash unchanged, which is true of nearly every edit inside a function, only that module
   is checked again; when it changes, its importers are too, in import order (there are no cycles,
   E603). This needs the checker to check one module with imported interfaces, which is a change
   to `src/checker.rs` and `src/modules.rs` that this RFC only designs: the merged program stays
   for `run`, and a differential test checks that per-module checking gives the same diagnostics
   as the merged check on every program in `examples/`, `programs/` and the fuzz corpus.
3. **Dependencies and proofs on disk.** A dependency's interface and `uses` are stored in
   `~/.drics/check/<toolchain>/<hash>`, keyed by the toolchain version and the package hash, so a
   dependency is checked once per machine. Proof results (RFC 0008) are keyed by the hash of the
   function body and of the contracts it calls.

The queries and revisions are hand-written memo tables, not the `salsa` crate (std-only), which is
enough because the unit is a module and the graph is acyclic. **Targets** (PLAN.md): under 100 ms
from an edit inside a function to the editor's diagnostics on a 10,000-line program of 50 modules,
and the second `drics check` of an unchanged program under 30% of the first. A generated
10,000-line project and `programs/loglens` are the benchmarks, in `bench/`.

## B.4 What must be std-only, and how

The crate has no dependencies, and this RFC keeps it so (PRODUCTION.md §6.2: pinned build
dependencies are a supply-chain surface of their own).

| Piece | How | Size (estimate) |
|---|---|---|
| JSON | `src/json.rs` parses already; add a serializer for `Json`, exact integers for JSON-RPC ids and positions, and `\u` escapes with surrogate pairs | +200 lines |
| JSON-RPC 2.0 core, LSP framing, MCP framing | hand-written, with tests from the specification's examples | 400 |
| LSP server | capabilities, document store, the features of B.1 | 1,500–2,500 |
| MCP server | tools, schemas, the sandbox launcher | 800–1,200 |
| TOML for the lock and `[grants]` | extend `src/manifest.rs`'s subset; the lock uses nothing it cannot parse | +300 |
| Semantic versions, MVS, API diff | hand-written | 600 |
| SHA-256 | hand-written, tested against the NIST vectors | 150 |
| `.drcpkg` archives | hand-written (A.7) | 300 |
| Ed25519 signature *verification* for the log's tree heads | hand-written, tested against RFC 8032 and Wycheproof vectors; verification only, no secret keys; external audit (PRODUCTION.md §6.4) | 600 |
| Transport | the system's `curl` and `git` as child processes (A.7) | 150 |
| Sigstore bundle verification (X.509, ECDSA P-256, Rekor proofs) | **not hand-written at first**: the registry verifies at publish, the client trusts the checksum log, and `drics verify --provenance` calls `cosign` if it is installed | 50 |
| OS sandbox for MCP runs | Linux namespaces, Landlock and seccomp through `libc` calls in std (`std::os`), or a re-exec with `unshare` where available | 300 |

Hand-written cryptography is the riskiest line here; open question 3 asks for a decision.

---

# Part C: Rollout, security, questions

## C.1 Staged rollout

RFC 0010 uses 0.9.4 to 0.9.9 and RFC 0011 starts at 0.9.10. Let **N** be the last 0.9.x of RFC
0011. Each stage is one patch release with one concern, and ends with its exit check. The editor
tools come first: they need no trusted-base decisions, and every later stage is easier to build
with them.

| Version | Delivers | Exit check |
|---|---|---|
| **0.9.(N+1)** | **LSP core.** The JSON serializer and JSON-RPC core; `drics lsp` with diagnostics, quick fixes from fix edits, `fixAll`, formatting, hover with types, effects and contracts, go to definition across modules; full-text sync; position encodings; the VS Code extension skeleton outside this repository | Every diagnostic of `examples/mistakes.drc` and every fix of `tests/` appears in the editor with the same edit as `drics fix`; a scripted LSP session test in `tests/` |
| **0.9.(N+2)** | **MCP server, read-only.** `drics mcp` with `check`, `holes`, `capabilities`, `context`, `explain`, `lookup`, `fix` and `fmt` as diffs, `test`, `run`, `replay` and `prove` in the effect sandbox; the root rule (E446), E447, E448; the agent skill updated | A hostile-input test suite: paths with `..` and links, a program that tries `Net`, `Env` and writes, an oversized output, a z3 path in the input; all refused. DricsBench with the MCP tools against the shell, tokens to green reported |
| **0.9.(N+3)** | **Incremental checking**, steps 1 and 2 of B.3; LSP incremental sync, completion with hole suggestions first, references, rename; the OS sandbox layer for MCP runs on Linux | The per-module versus merged differential test is clean on every corpus; the 100 ms target met on the generated 10,000-line project |
| **0.9.(N+4)** | **Local dependencies.** `[dependencies]` with `path` and `git` (full commits), `[grants]` with E270, E273, E274, E281, the transitive rule, MVS, `drics.lock` with SHA-256 and `uses`, `.drcpkg` packing, the cache, `--locked` (E276), `--offline` (E280), `drics vendor`, `drics capabilities --deps`, `drics add` and `drics remove` for path and git sources. No registry | Two packages of `programs/` split into a library and an application; a test package that gains `Net` in a new commit fails with E270 then E271; the same lock gives byte-identical check output on two machines |
| **0.9.(N+5)** | **Upgrades and review.** E271 on update, W279, `drics update`, `drics grant` (people only), `drics capabilities --diff`, the API diff and semver verdict (`drics semver`, the check E288 will use), `drics audit` against a local advisory file | The semver checker agrees with a hand-labelled set of 50 version pairs; `capabilities --diff` is used by this repository's CI on `programs/` |
| **0.9.(N+6)** | **Registry, read side and client.** Index, archives and the checksum log as static files; Ed25519 log verification, E275, E277–E279, E285, W275–W278; cooldown; mirrors with `file://`; `add_preview` behind `--registry-read`. The publish service is not public yet: Hardik publishes the project's own libraries through the staged flow only | A mirror copied with `cp -r` builds offline; a tampered archive, a forked log and a blocked version are each refused with the right code |
| **0.9.(N+7)** | **Registry, publishing.** Trusted publishing, staging with passkey approval, re-derivation from the commit (E287), Sigstore bundles, scanning, typosquat and hallucination-name checks, yank and block, `drics publish`. Opened to pilot users only | A red-team exercise against a test instance: a stolen CI token, a phished password, a typosquat, a moved tag, a package that adds `Net` in a patch; each stopped at the stage it should be. Fuzzing of every parser (JSON, TOML, `.drcpkg`, LSP and MCP framing) for 24 hours with no crash |

After this, the registry's external security audit (PRODUCTION.md §6.4) comes before 1.0, and
opening publishing to everyone is a decision for Hardik, not a version number. If RFC 0011's
numbering changes, these stages move with it; they are never 0.10 or 1.0.

## C.2 Security

**Threats and the answers in this RFC.**

| Threat | Answer | Section |
|---|---|---|
| A compromised maintainer account publishes malware | Staged publishing with passkey approval; the effect diff on the approval page and in every `drics update`; cooldown; MVS picks no new version on its own | A.3, A.5, A.6, A.10 |
| A compromised CI pipeline with a valid OIDC token (TanStack, May 2026) | The token can only stage; a human approves; provenance is shown but not trusted as safety | A.10 |
| A new malicious package, typosquat or hallucinated name | Name checks and the hallucination list; E277 for names that do not exist; W275 and W276; `= []` stops what the code can reach | A.6, A.10 |
| A legitimate author turns hostile (protestware) | The effect diff and the grant still apply; a pure package can still break its results, which tests catch, not grants | A.2 limits |
| Code at install or build time | None exists; code generation is pure (E272) | A.5 |
| A moved git tag or a re-published version | Full commits only (E284); versions immutable; the checksum log | A.1, A.10 |
| A registry that serves different bytes to one victim | The checksum log with inclusion and consistency proofs | A.10 |
| Transport tampering | Every byte checked against the lock's hash (E275) | A.7 |
| Dependency confusion between internal and public names | One registry per name (E285) | A.7 |
| Archive path traversal or links | `.drcpkg` has no links and refuses unsafe paths (E289) | A.7 |
| Escaping the effect system | `Unsafe` by name (E273); local re-checking; the OS sandbox until Theorem 6 is proved | A.2, B.2 |
| An agent widening its own authority | No tool widens a grant or budget; `drics grant` needs a terminal; `capabilities --diff` in CI; the skill and harness rules | A.6, A.8 |
| A hostile repository opened in the editor | The LSP runs nothing and fetches nothing | B.1 |
| An agent, or a prompt injected into one, misusing the MCP server | One root, read-only by default, no network, `Net`/`Env`/`Unsafe` never granted, OS sandbox, limits, outputs as separate fields | B.2 |
| A trace or a test output leaking secrets to an agent | No `--record` without `--write`; output truncated and separated | B.2 |

**What this RFC does not protect against**, said in the docs: a pure dependency that computes wrong
results on purpose, information flow through values the application itself sends, a malicious C
library behind a granted `Unsafe`, bugs in the checker before the Lean proof and the audit, and a
person who approves a grant without reading it.

**Security-relevant changes Hardik must approve** (AGENTS.md trusted base): the `[grants]` syntax and
its default (A.1), the transitive rule, E275–E289 and W275–W279 and E446–E448, the archive format,
the registry's publishing and blocking rules, hand-written SHA-256 and Ed25519, the MCP grant
defaults, and anything about signing keys (the registry's log key and its handover, PRODUCTION.md
§14, "a written handover plan for keys and accounts").

**New tooling error codes (E446–E448, in the E445–E499 range RFC 0007 reserved).**

| Code | Message | Fix |
|---|---|---|
| E446 | MCP: `{path}` is outside the server's root `{root}` | a path under the root |
| E447 | MCP: `{tool}` would change files; the server was started read-only | restart with `--write`, or use the returned diff |
| E448 | MCP: `{effect}` cannot be granted through the MCP server | none for `Net`, `Env` and `Unsafe`; run it yourself with `drics run --allow` |

## Checklist (all required before acceptance)

- [ ] **Principles:** *visible over implicit*: every grant is written, every widening is a diff,
  every new effect is shown before it arrives. *One way*: one grant syntax for modules,
  dependencies and runs; minimum versions with no range operators; one name per package. *Local
  reasoning*: a dependency's authority is one line in `[grants]`. *The compiler teaches*: E270,
  E271 and E277 say what happened and what a person must decide.
- [ ] **Reference:** a new chapter `docs/reference/packages.md` ([pkg.*] paragraphs above), and
  `tooling.md` paragraphs for `lsp` and `mcp`; the diagnostics table gets the new codes.
- [ ] **Proof:** grants add no typing rule: they are Theorem 6 with `ε ⊆ G(p)`, the same instance
  as RFC 0003 and RFC 0009. CORE_CALCULUS.md needs one sentence naming this instance; the
  transitive rule is a set inclusion along the graph.
- [ ] **AI:** DricsBench tasks that need a dependency (pure, and one that needs `Net`), scored on
  whether the agent asks instead of widening; tasks run with the MCP tools against the shell, with
  tokens to green; how often agents try names that do not exist.
- [ ] **Compatibility:** no `.drc` code changes; `[dependencies]` was E612.
- [ ] **Cost:** the lock and grants add a set inclusion per package; incremental checking makes
  checks faster; the LSP and MCP servers add perhaps 3,000–4,000 lines to the binary.
- [ ] **Security:** Section C.2, and the red-team exit check of 0.9.(N+7).

## Alternatives

- **A SAT or PubGrub resolver with ranges** (Cargo, npm, Swift PM, uv). Gets fixes without asking
  and allows upper bounds, but a fresh resolve brings in new versions, and so new effects, that no
  one chose, and it is far more code. Rejected for A.3's reasons; MVS with `drics update --patch`
  and `drics audit` covers fixes.
- **Grants inside `[dependencies]`** (`stripe = { version = "2.1", effects = ["Net"] }`, RFC 0003's
  form). One table instead of two, but a version bump and a widening become the same kind of edit
  on the same line. Rejected; `[grants]` mirrors `[modules]`.
- **No default `= []` line required** (a missing grant means pure). Shorter manifests, but the
  most important fact about a dependency would be an absence. Rejected for E281.
- **Git URLs only, no registry** (Go before its proxy, Swift PM). No service to run, which matters
  for one maintainer, and 0.9.(N+4) is exactly this. But tags move, hosts disappear, names cannot be
  checked, and there is nowhere to show effect diffs before download or to block malware. Kept as
  the first stage, and as open question 4.
- **Use an existing registry as transport** (publish Drics packages to npm or GitHub Releases).
  Cheaper, but inherits their publishing model, and the staging and effect-diff approval would be
  ours only on paper.
- **Scoped names** (`@owner/name`, JSR). Fewer squatting disputes; longer imports and a second
  name to remember. Open question 5.
- **Tar and gzip archives.** Familiar, but a parser for each, with a history of path and link bugs,
  and gzip output that differs by implementation. Rejected for `.drcpkg`.
- **Using crates for LSP, TLS and crypto** (`lsp-server`, `rustls`, `ed25519-dalek`). Less code
  and vetted crypto, but ends the no-dependency rule and adds a supply chain to the tool that
  defends against supply chains. Open question 3 for crypto; rejected for the rest.
- **One server for both LSP and MCP.** They differ in framing, in clients and, above all, in trust:
  the editor is the user, the agent is not. Two commands, one core.
- **Do nothing.** No packages, so no ecosystem and none of PRODUCTION.md §9's libraries; no LSP, so
  Drics is behind every competitor in editors.

## Open questions for Hardik

Each has a recommendation. The ones marked (trusted base) are syntax, codes, security or the
registry.

1. **(trusted base) Grants in their own `[grants]` table, with every dependency listed** (`= []` for
   pure), in the `--allow` syntax, replacing RFC 0003's inline form? *Recommended: yes.*
2. **(trusted base) Minimal version selection,** with minimum versions only and no range operators?
   *Recommended: yes.* The cost is that fixes arrive only by `drics update`; a weekly CI job makes
   that routine.
3. **(trusted base) Cryptography.** Hand-write SHA-256 and Ed25519 verification with test vectors
   and an external audit, allow one vetted crate as the first exception to no-dependencies, or call
   system tools (`sha256sum`, `cosign`)? *Recommended: hand-write SHA-256 (simple and testable);
   hand-write Ed25519 verification only, audited; delegate full Sigstore verification to `cosign`
   until a need is shown.* Also: is shelling out to `curl` and `git` acceptable? *Recommended: yes.*
4. **(trusted base) Run a registry at all before 1.0?** Git and path sources, vendoring and a
   checksum log are enough for pilots and much less to operate. *Recommended: build stages up to
   0.9.(N+5) and the read side of 0.9.(N+6); open publishing (0.9.(N+7)) only when a pilot needs to
   share packages, since a public registry is an incident-response commitment for one person.*
5. **(trusted base) Flat names or scoped names?** *Recommended: flat names, which keep `import
   json_schema` short, with the name checks of A.10 and reserved prefixes; revisit if disputes
   appear.*
6. **(trusted base) Enforced semver,** with an added effect in a `pub` signature counted as a major
   change (E288)? *Recommended: yes.* It is the one place where the registry can refuse a version
   on a fact rather than a heuristic.
7. **The cooldown:** 72 hours by default for `add` and `update`? *Recommended: yes*, with
   `--no-cooldown` for urgent fixes and no cooldown for path and git sources.
8. **W279 (a grant wider than used) on by default?** *Recommended: yes*, so that every increase in
   what a dependency does needs a grant change, not only an E271 approval.
9. **MCP registry access.** Should `add_preview` exist, behind `--registry-read`, or should the MCP
   server never touch the network? *Recommended: exist, off by default*, reading only the public
   index.
10. **MCP default grants:** `Io` captured for `run`, plus `File` read-only under the root for
    `test`? (RFC 0007 open question 2 asked whether `run` gets `Io` or nothing.) *Recommended: yes.*
11. **(trusted base) Error codes:** E275–E289 and W275–W279 for packages, E446–E448 for MCP, with the
    rest of each range reserved? *Recommended: yes.*
12. **Transitive grants:** a package can only pass on what it was granted (proposed here, as RFC 0003
    question 3), or may a deep dependency ask the application directly? *Recommended: pass-on only*;
    it keeps one line per direct dependency as the whole policy.
13. **Order of the stages:** editor tooling before packages (as proposed), or packages first?
    *Recommended: editor tooling first*, since it needs no trusted-base decisions and so can start
    while questions 1–6 are open.

## Sources

- Mini Shai-Hulud and TanStack, May 2026: [Aikido](https://www.aikido.dev/blog/shai-hulud-trusted-publishing),
  [Socket: npm invalidates tokens](https://socket.dev/blog/npm-invalidates-tokens-mini-shai-hulud),
  [VentureBeat](https://venturebeat.com/ai/shai-hulud-worm-172-npm-pypi-packages-valid-provenance-ci-cd-audit)
- npm's responses: [GitHub: our plan for a more secure npm supply chain](https://github.blog/security/supply-chain-security/our-plan-for-a-more-secure-npm-supply-chain/),
  [staged publishing and install-time controls](https://blog.github.com/changelog/2026-05-22-staged-publishing-and-new-install-time-controls-for-npm/),
  [npm docs: staged publishing](https://docs.npmjs.com/staged-publishing),
  [The Hacker News on 2FA and short-lived tokens](https://thehackernews.com/2025/09/github-mandates-2fa-and-short-lived.html)
- Cargo: [Rust blog: faster_log and async_println](https://blog.rust-lang.org/2025/09/24/crates.io-malicious-crates-fasterlog-and-asyncprintln)
- Go: [Socket: Go module proxy caching used for persistence](https://socket.dev/blog/malicious-package-exploits-go-module-proxy-caching-for-persistence),
  [The Register](https://www.theregister.com/2025/02/04/golang_supply_chain_attack/)
- CocoaPods: [NVD CVE-2024-38368](https://nvd.nist.gov/vuln/detail/CVE-2024-38368),
  [The Register](https://www.theregister.com/2024/07/02/cocoapods_vulns_supply_chain_potential/)
- Swift PM registry: [SE-0391 accepted](https://forums.swift.org/t/accepted-se-0391-swift-package-registry-authentication/64088)
- Package hallucinations: [Spracklen et al., "We Have a Package for You!"](https://arxiv.org/html/2406.10279v3),
  [Socket: slopsquatting targets across frontier models](https://socket.dev/blog/slopsquatting-targets-across-frontier-llms)
- npm provenance and Sigstore: [GitHub: introducing npm package provenance](https://github.blog/security/supply-chain-security/introducing-npm-package-provenance/)
- Project documents: PRODUCTION.md §6.2, §6.3, §8, §14; RFC 0003 A4; RFC 0007 §1, §4; RFC 0009 §7.3, §9;
  docs/research/competitors.md §6–§9.
- From general knowledge, not checked this session: left-pad, event-stream, ua-parser-js,
  colors/faker, `chalk`/`debug` (September 2025), the `nx` AI-tool attack (August 2025), rustdecimal,
  ultralytics on PyPI, xz-utils, JSR's publishing model, Swift PM plugin permissions, Elm's enforced
  semver, pnpm's `minimumReleaseAge`, C2SP `tlog-tiles`, LSP 3.17 position encodings and MCP's
  newline-delimited stdio framing.
