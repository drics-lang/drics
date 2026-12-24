# Security advisory process

*Draft, December 23, 2026. A PRODUCTION.md Section 14 item: "SECURITY.md, private vulnerability
reporting and a tested advisory process in place". [SECURITY.md](../../SECURITY.md) is the public
policy; this page is the runbook behind it. The test of the runbook is at the end. Items marked
**Proposed** need Hardik's approval.*

Roles. **Hardik** owns every step: he reads the reports, decides severity and disclosure, approves the
fix (security is in the trusted base, AGENTS.md) and makes the release. **Agents** reproduce, bisect,
draft the fix, the test and the advisory, and review each other's work. An agent never gets the
inbox, signing keys or account access (PRODUCTION §11.4).

## Steps

### 1. Intake (day 0)

1. Hardik receives the report at `security@<domain>`, or, once the repository is public, through
   GitHub private vulnerability reporting.
2. He replies within 3 days to acknowledge it (SECURITY.md).
3. He opens a **private case** for it:
   - **Today (no git):** a directory outside the shared working tree, for example
     `~/drics-private/CASE-N/`, holding the report, the reproduction and the draft fix. Other agents
     work in the shared tree, so nothing about the case goes there until it is disclosed.
     **Proposed.**
   - **With GitHub:** a draft GitHub Security Advisory and its temporary private fork.
4. He gives an agent only what it needs: the report and the reproduction, not his reply thread.

### 2. Triage (by day 7)

1. **Reproduce** with the released binary, not a debug build. Write the smallest `.drc` program and
   the command, with its exact `--allow` grants.
2. **Find the affected versions:**
   - **Today:** run the reproduction against every archived release binary (`bench/*/bin/drics-*`,
     `bench/timers/bin/`) and against the current build.
   - **With git:** `git bisect` between release tags.
3. **Severity** (**Proposed** scale):

   | Severity | Meaning in Drics |
   |---|---|
   | Critical | Untrusted code gets out of the sandbox with no help from the user: an escape through `drics mcp`, or memory unsafety in the native runtime reachable from a program that checks |
   | High | A narrow grant can be escaped, or the run-time check misses an undeclared effect, given a setup an attacker can arrange (a file tree, a trace, an input) |
   | Medium | A static guarantee is broken but the run-time check still stops it (F-07 was one: R006 stopped the leak); a crash or hang of the toolchain on hostile input |
   | Low | A hardening gap with no known way to exploit it |

4. **Variant search:** look for the same mistake in other places, such as the same function, other
   grants, both engines and native code.
5. Tell the reporter the result and the planned dates.

### 3. Fix

1. Write the smallest fix, and a regression test named after the attack
   (`a_broken_link_cannot_lead_a_write_out_of_a_grant`).
2. Run the gates in AGENTS.md (`cargo fmt --check`, clippy, `cargo test`, the shop example) and
   `python3 -I bench/stage_check.py`.
3. **Independent review:** a separate agent session gets the diff and the report, but not the
   author's reasoning (PRODUCTION §11.3).
4. Hardik reads the fix in full and approves it.
5. **The approval record.** While the case is private, the record stays in the case directory. When
   the advisory is published, it goes into [APPROVALS.md](../APPROVALS.md) with Hardik's words.
   **Proposed.**
6. If the fix rejects code that used to check, write the migration note. COMPATIBILITY.md Section 2
   explains why a security fix may ship without a lint one release ahead.

### 4. Advisory

Draft the advisory from the template below, and send it to the reporter to check. Then get a CVE:
request it through the GitHub advisory. Until the repository exists, the advisory has a Drics ID only
(SECURITY.md).

### 5. Release and disclosure (same day)

1. Release the next 0.9.x patch (after 1.0: the current stable release and the LTS release).
2. **Today:** build on the tier-1 machine, archive the binary with its `SHA256SUMS` outside the
   repository, and publish both. **With CI:** a reproducible build, signed, with SLSA provenance and
   an SBOM (PRODUCTION §6.2).
3. Publish the advisory in `docs/security/advisories/DRICS-YYYY-NNNN.md`, in the release notes and as
   a GitHub advisory. Later, also in `drics audit`'s advisory file (RFC 0012).
4. Tell the reporter and the pilot users.

### 6. Afterwards (within 14 days)

- Add the class of bug to the fuzzers or property tests, if they could have caught it.
- Update SECURITY.md's scope if the report showed a gap in it.
- Write a short note on how the bug got in. Keep it blameless: say which gate missed it.

## Advisory template

```markdown
# DRICS-YYYY-NNNN: <one-line summary>

- Severity: <Critical | High | Medium | Low>
- Affected: <versions>    Fixed in: <version>    CVE: <id or "none">
- Component: <sandbox | effect checker | drics mcp | native runtime | std.X | toolchain>
- Reported by: <name or "found internally">    Published: <date>

## Impact
<who is affected, under which grants or commands, and what an attacker gains>

## Details
<the mechanism, at the level a user needs; the reproduction once fixed>

## Fix
<what changed; any code that now fails to check, and its `drics fix` or manual fix>

## Workarounds
<what to do before upgrading>

## Timeline
<report, triage, fix, release dates>
```

---

## Tabletop test, December 23, 2026

The process was tested on a real past bug: **the broken-symlink escape**, fixed in 0.9.12. It is
recorded in APPROVALS.md, under "the broken-symlink escape fix in `sandbox::resolve`". The test was
to run steps 2 to 4 as if the bug had just been reported, write the advisory, and note where the
process failed. This run was done by an agent. Hardik should review this record.

### What was actually run

The reproduction, run on December 23, 2026 in a scratch directory under `/tmp`:

```sh
mkdir data outside
ln -s "$PWD/outside/new.txt" data/dangling     # a link that points out, to nothing yet
cat > w.drc <<'EOF'
fn main() uses Io, File {
    print(write_file("data/dangling", "written through the link"))
}
EOF
drics run w.drc --allow Io,File:./data ; ls outside
```

| Binary | Result |
|---|---|
| `bench/agent/bin/drics-0.7` | `Ok(())`, and `outside/new.txt` created: **affected** |
| `bench/multi/bin/drics-0.8.1` | **affected** |
| `bench/agent2/bin/drics-0.9.0` | **affected** |
| `bench/perf/bin/drics-0.9.8` | **affected** |
| `bench/timers/bin/drics-0.9.14` | `error[E442]: the path data/dangling (which leads to outside/new.txt) ... is outside the granted File paths ./data`; nothing created: **fixed** |
| `drics-0.9.14`, with the path passed at run time (`args()[0]`) | `error[R015]: write_file was denied ...`; nothing created: **fixed** |

The regression test is `a_broken_link_cannot_lead_a_write_out_of_a_grant` in `tests/fs.rs`, and the
fix is the broken-link branch of `resolve_at` in `src/sandbox.rs`.

### Problems the test found in the process

1. **Finding the affected versions is incomplete without git.** There are no archived binaries for
   0.6, or for 0.9.9 to 0.9.11. So "0.7 to 0.9.8, confirmed" is a fact, and "0.6 and 0.9.9 to
   0.9.11" is inferred. *Change:* archive every release binary with its checksum outside the
   repository, as `bench/timers/bin/` now does for 0.9.14, until git tags exist. **Proposed.**
2. **There was no private place for a case.** The fix was made in the shared tree and recorded in the
   public-to-be APPROVALS.md on the day it landed. With outside users, that would disclose the bug
   before the release. *Change:* step 1.3 and step 3.5 above.
3. **The severity scale did not exist.** It was written for this test (step 2.3).
4. **There was no CVE path.** Without a public repository there is no GitHub advisory, so the
   advisory below has no CVE. *Change:* none until the repository exists (Hardik's decision, in
   [G3.md](../gates/G3.md), "Needs Hardik").
5. **`drics mcp` was not checked.** It existed before 0.9.12, but this run did not test it.
   bubblewrap on Linux shows the server only its root, which should block this escape. That was not
   verified, so the advisory says "not checked".

### The advisory this would have produced

```markdown
# DRICS-2026-0001: a broken symbolic link inside a narrow File grant lets a program create files outside it

- Severity: High
- Affected: 0.7, 0.8.1, 0.9.0 and 0.9.8 confirmed; 0.6 and 0.9.9 to 0.9.11 presumed (no binary archived)
- Fixed in: 0.9.12    CVE: none (no public repository yet; would be requested through GitHub)
- Component: sandbox (path checks for `--allow File:PATH`)
- Reported by: found internally, during the std.fs work for 0.9.12    Published: (tabletop; not published)

## Impact
A program run with a narrow grant such as `--allow File:./data` could create a file at any path
that a broken symbolic link inside `./data` names. That includes paths outside the grant. An attacker
who can put a link into the granted directory can use this: a cloned repository, an unpacked
archive, or a directory that an AI agent was given. The attacker can then plant a new file anywhere
the user can write, such as a missing shell start-up file or `~/.ssh/authorized_keys`. Existing files
could not be overwritten this way, because a link to a file that exists was resolved correctly.
Runs without a narrow `File` grant are not affected, because the whole `File` grant already allows
every path. `drics mcp` was not checked.

## Details
The grant check resolved symbolic links with the operating system's `canonicalize`, which fails for
a link whose target does not exist. The check then judged the path as written (`data/dangling`,
inside the grant). The write followed the link and created `outside/new.txt`. Both the static check
(E442 for literal paths) and the run-time check (R015) used the same resolution, so both missed it.

## Fix
0.9.12 follows a broken link to what it names, with a limit on the number of links followed, and
judges that path instead (`src/sandbox.rs`, `resolve_at`). The write is now refused: E442 before the
run for a literal path, and R015 during the run otherwise. No program that stays inside its grant
changes behaviour. Regression test: `a_broken_link_cannot_lead_a_write_out_of_a_grant`.

## Workarounds
Upgrade to 0.9.12 or later. Before upgrading, do not give a narrow `File` grant on a directory that
may hold links you did not create. `find DIR -xtype l` lists the broken links in it.

## Timeline (as the process would have run it)
Day 0 report, and acknowledgement within 3 days. Day 1: reproduced on 0.9.11; affected versions
found from archived binaries. Day 2: fix, test, independent review and Hardik's approval. Day 2 or 3:
0.9.12 released and the advisory published.
```

**Result: the process works end to end on a real bug,** with the five changes above. Running steps 2
to 4 took one agent session. The same test can be run on F-07 (E033, 0.9.8; proofs/FINDINGS.md),
which would be rated Medium, because R006 stopped the leak at run time.
