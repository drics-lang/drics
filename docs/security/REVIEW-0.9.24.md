# Internal security review of the sandbox: Net, Proc, File and Env (0.9.24)

**Status: internal review.** RFC 0011, Section 14 (the hardening stage, listed there as 0.9.19)
asks for an *external* review of the Net and Proc sandbox code. This document is not that review.
It was done by an AI agent working inside the project, on December 24, 2026, against the 0.9.24
tree, and it stands in for the external review until one is done. **The external review remains
Hardik's item** (docs/APPROVALS.md). Everything this review fixed is security code, so it is
trusted base: the fixes are listed in Section 4 for Hardik to read in full.

Scope: `src/sandbox.rs` (the grants, `--allow`, the static check, path resolution), the run-time
checks in `src/interp.rs` (`Interp::allow`), `src/stdhttp.rs` (the client), `src/stdtcp.rs` and
`src/stdserve.rs` (connecting and listening), `src/stdproc.rs`, `src/stdfs.rs`, the `Env`
built-ins, and the journal's redaction (`src/journal.rs` and the `journal_*` functions of each
module). Threat model: the one of RFC 0011, Section 11, and RFC 0007: a Drics program, perhaps
written by a model, runs under `--allow` and must not do anything outside its grants; other
processes on the machine may race it. The sandbox is still **not an OS sandbox** (README,
[effects.sandbox.limits]): a granted child process, and anything outside Drics, is not confined.

Line numbers are those of the 0.9.24 tree when this was written.

## 1. The grant paths and their checks

### 1.1 Reading `--allow`

| What | Where | Check |
|---|---|---|
| `--allow` values, comma separated, each `EFFECT` or `EFFECT:SCOPE` | `src/sandbox.rs:184` `Grants::parse` | unknown effect: E444 with "did you mean"; an effect that cannot be narrowed (`Io:x`): E444; an empty scope: E444 |
| `File.read:PATH`, `File.write:PATH` | `src/sandbox.rs:184` (the `access` branch) | a path is required; kept apart in `narrow` |
| `Net:HOST`, `Net:HOST:PORT`, `Net:[V6]:PORT` | `src/sandbox.rs:128` `net_scope` | the host goes through `stdurl::parse_host` (`src/stdurl.rs:233`), the URL parser's own host rules, so a grant and a URL name a host the same way (`Net:0x7f.1` is `127.0.0.1`); port 1 to 65535, digits only |
| `Net.listen:PORT`, `Net.listen:ADDR:PORT` | `src/stdtcp.rs:200` `listen_scope` | an IP address or `localhost`, never a name; IPv6 only in brackets |
| `Proc:PROGRAM` | `src/stdproc.rs:162` `grant_program` | an absolute path to an executable file, or a bare name found on the absolute entries of `PATH` **when the grants are read**; a relative path or a NUL is refused |
| `Env:KEY` | `src/sandbox.rs:465` `allows_env` | exact key, case-sensitive |

### 1.2 Before the run (static layer)

| Check | Where |
|---|---|
| Every effect `main` (or each test) needs is granted, with the call path: E440 | `src/sandbox.rs:1121` `check` |
| Literal paths of every `File` built-in against the grants for their access: E442 | `src/sandbox.rs:1227`, through `Grants::allows_file_op` since 0.9.24 |
| `drics test` without `--allow` or `--fakes` denies `Net` (and `Proc`): E440 | `src/sandbox.rs:1466` `test_net_denials` |

### 1.3 While the run goes (dynamic layer, R015)

Every effectful built-in goes through `Interp::effect_call` (`src/interp.rs:2856`), which asks
`Interp::allow` (`src/interp.rs:1090`) before it acts, in a live run, a recording, a replay and
under `--fakes` alike.

| Effect | Where | Check |
|---|---|---|
| any | `src/interp.rs:1090` | the effect is granted at all |
| `Proc` | `src/interp.rs:1141` then `src/stdproc.rs:226` `check` | the program: the path its `Proc:` grant fixed, else R015 (`src/stdproc.rs:180` `program_path`); NUL in the program, an argument, an env name or value, or the directory: R710; `=` in an env name: R710; the working directory (`dir`, or the current one) inside a `File` grant for reading **and** writing; `inherit_path` needs `Env:PATH` |
| `Net`, `tcp.connect` | `src/interp.rs:1156` | host and port against the `Net:` grants (`src/sandbox.rs:489` `allows_net`, `:158` `host_covers`: a domain covers its subdomains, an IP only itself) |
| `Net`, `http.send` and `send_all` | `src/interp.rs:1172`, then per hop `src/stdhttp.rs:453` `check_hop` | the grant (`:477` `check_grant`, before any DNS lookup); plain `http` only to a host a grant names exactly (R708, `src/sandbox.rs:502` `names_host`); every resolved address against the SSRF rule (`src/stdhttp.rs:501` `check_addresses`, `:120` `forbidden`), R703, unless a `Net:HOST:PORT` grant names exactly that IP literal (or `localhost` for loopback, `src/sandbox.rs:511`); connect only to the addresses checked |
| `Net`, redirects | `src/stdhttp.rs:350` `send` | at most 5 (`:47`); every hop re-checked by `check_hop`; https to http refused (R706, `:401`); credential headers dropped when the host or port changes (`:415`) |
| `Net.listen` | `src/stdtcp.rs:257` `check_listen` | an address that is not loopback needs a `Net.listen:ADDR:PORT` grant naming it (R711, even without `--allow`); under `--allow` a `Net.listen:` grant must cover it (`src/sandbox.rs:518`) |
| `File` | `src/interp.rs:1192` | each path argument for its access (`src/sandbox.rs:56` `file_access`), resolved (`:665` `resolve`: `.`, `..` after following the links before it, erratum E39, and broken links followed to what they would create); since 0.9.24 the calls that act on a link itself are checked where the link is too (`:75` `acts_on_entry`, `:86` `entry_location`, `:404` `allows_file_op`); `fs.temp_dir` needs writing in the temporary directory, and reads `TMPDIR` only with `Env` or `Env:TMPDIR` (`src/stdfs.rs:166`) |
| `Env` | `src/interp.rs:1264`, `:3450` | `env_var(k)` needs `Env:k`; `env_vars()` gives only the granted keys; `cwd()` needs the whole of `Env`; `time.local_zone()` needs `Env:TZ` and, without `TZ` set, the whole of `Env` |

### 1.4 What a child process gets (`src/stdproc.rs:388` `run`)

- `execve` of the resolved path with the arguments as a list: no shell (`src/stdproc.rs:405`).
- `env_clear()`, then exactly `env`, plus `PATH` only with `inherit_path` (`:406` to `:417`).
- Its own process group (`:426`), so a timeout, an output over the cap and (since 0.9.24) the end of
  the call kill what it started (`:309` `kill_group`, `:505`).
- Pipes for stdin, stdout and stderr; each output capped (16 MiB by default, 1 GiB at most, R709);
  timeout 30 s by default, a day at most.

### 1.5 The journal

| Secret | Where | How it is kept |
|---|---|---|
| `random.token`, `crypto.password_hash` results | `src/journal.rs:246`, `:291` | `{"$redacted":"sha256:..."}`; the password `withheld` (`:232`) |
| `authorization`, `proxy-authorization`, `cookie`, `set-cookie` header values (client requests and responses, server requests and replies) | `src/stdhttp.rs:52`, `:1140`; `src/stdserve.rs:965`, `:986` | SHA-256 |
| a URL with user info | `src/stdhttp.rs:1159` | the whole URL as its SHA-256 |
| `proc.run`: `secret` values, env values of secret-looking names, arguments, stdin and output holding one | `src/stdproc.rs:640`, `:668`, `:712`, `:68` | SHA-256; `secret` itself withheld |

A replay or `--fakes` that needs a redacted result stops with R700; a recording that redacted
something warns with W701.

## 2. Threats tried, and the result

"Probe" means a program or script run by hand under `target/secreview/` (deleted afterwards); "test"
names the regression or existing test that covers it, all run on both engines where a program is
involved.

| # | Threat | How it was tried | Result |
|---|---|---|---|
| T1 | `..` out of a `File` grant (`data/../outside`, `data/sub/../../x`) | existing test `every_fs_function_is_allowed_inside_its_grant_and_denied_outside` (tests/fs.rs), every function, both engines | **holds**: R015, and the fix never suggests a path with `..` |
| T2 | Symbolic links inside a grant pointing out (to a file, a directory, a file not there yet, and a `..` after a link, E39) | same test, plus `a_broken_link_cannot_lead_a_write_out_of_a_grant` | **holds** |
| T3 | A link *outside* a grant pointing *into* it, used with the calls that act on the link itself: `fs.remove`, `fs.remove_tree`, `fs.rename` (either path), `fs.stat`, `fs.exists` | probe: `outside/lnk -> data/f.txt`, `--allow File.write:data`, then `fs.remove(outside/lnk)` and `fs.rename(data/e.txt, outside/lnk)` | **gap G1, fixed**: the link outside was deleted, and the rename **replaced it with a regular file of the program's choosing**, outside the grant. Now R015 (and E442 for a literal path). Test `a_link_outside_a_grant_that_points_into_it_cannot_be_removed_or_replaced` (tests/fs.rs) |
| T4 | TOCTOU: a directory swapped for a link while `fs.walk` runs | test with a thread that swaps a subdirectory and a link to outside as fast as it can, 3,000 walks | **gap G3, fixed**: before the fix the walk listed `outside/secret.txt` within the first walks (the test fails on the old code, checked); now a subdirectory is opened, its device and inode compared with the checked entry, and listed through the open descriptor (`src/stdfs.rs:93`). Test `walk_never_lists_through_a_link_swapped_in_while_it_runs` (tests/fs.rs) |
| T5 | TOCTOU on `fs.remove_tree` | code reading: `std::fs::remove_dir_all` on Linux opens each level with `openat` and `O_NOFOLLOW` (the fix of CVE-2022-21658, in this toolchain's std) | **holds** |
| T6 | TOCTOU on the other `File` calls (a link planted between the grant check and the call) | code reading | **known limit**, unchanged: the check resolves the path, then the call opens it by path again. Only another process can win this race (Drics code cannot make links); it is the documented limit of [effects.sandbox.limits]. Closing it needs `openat` with `O_NOFOLLOW` per component, which std does not offer without `libc` (see Section 5) |
| T7 | DNS rebinding: a name that answers a public address, then loopback | existing test `dns_rebinding_cannot_swap_the_checked_address` (src/stdhttp/tests.rs) | **holds**: one resolution per hop, the connection goes to exactly the checked address; an answer with one private address is refused whole |
| T8 | Redirects: to a private address, to the metadata service, https to http, a loop, credentials to another host | existing tests `redirects_are_followed_checked_and_capped`, `a_redirect_from_https_to_http_is_refused`, tests/http.rs `redirects_are_checked_at_every_hop_and_capped` | **holds** |
| T9 | IPv4 spellings: `2130706433`, `0x7f.1`, `0x7f000001`, `017700000001`, `0177.0.0.1`, `127.1`, `127.0.1`, `127.0.0.1.`, `%31%32%37.0.0.1`, `0`, `2852039166` and `0xa9.0xfe.0xa9.0xfe` (169.254.169.254) | new test `every_spelling_of_an_internal_address_is_refused` (src/stdhttp/tests.rs), through the client with the whole of `Net` granted | **holds**: every spelling is normalized by the WHATWG host parser and refused (R703) before any connection |
| T10 | IPv6 forms: mapped `::ffff:127.0.0.1`, compatible `::127.0.0.1`, NAT64 `64:ff9b::169.254.169.254`, 6to4 `2002:a9fe:a9fe::1`, Teredo, unique-local, link-local, site-local, multicast, `::`, and the IPv4-translated (SIIT) form `::ffff:0:127.0.0.1` | existing `every_kind_of_internal_address_is_refused` plus the new test | **gap G4, fixed**: `::ffff:0:a.b.c.d` (RFC 2765 and 6145) was judged as a public IPv6 address; a SIIT translator on the path turns it into the IPv4 address inside. Now judged by that address (`src/stdhttp.rs:147`). All other forms **hold** |
| T11 | Link-local with a zone (`[fe80::1%25eth0]`, `[fe80::1%eth0]`) | new test | **holds**: not a valid URL host, refused before resolving or connecting |
| T12 | `localhost.` (trailing dot) to dodge the exact-name exemption | new test | **holds**: a different name, denied by the grant (or R703) |
| T13 | Listening on every interface by accident (`0.0.0.0`, `[::]`, `[::ffff:0.0.0.0]`) | existing tests in src/stdtcp.rs and tests/serve.rs, code reading of `check_listen` | **holds**: R711 unless a grant names the address; `Net` and `Net:HOST` never grant listening |
| T14 | argv injection: `;`, `$()`, backticks, quotes, newlines, NUL | existing test `arguments_reach_the_program_as_bytes_without_a_shell` (tests/proc.rs) | **holds**: bytes reach the child as they are; NUL is R710 |
| T15 | env injection: `=` in a name, NUL, the parent's environment leaking, `PATH` hijack (a `PATH` change after the grant, a file of the same name in the current directory, a relative `PATH` entry) | existing tests `the_child_gets_only_the_environment_it_is_given`, `bare_names_resolve_on_absolute_path_entries_once` | **holds** |
| T16 | A granted program turned into arbitrary code through what the program sets: `LD_PRELOAD` in `env`, or arguments such as `git -c core.pager=...`, `find -exec` | code reading | **by design, documented**: a `Proc:` grant trusts that program with any arguments and environment (RFC 0011, 11: the OS layer of RFC 0007 is "the real wall"). Not changed here; see Section 5 |
| T17 | Process group: a grandchild still running at the timeout | existing test `a_timeout_kills_the_program_and_what_it_started` | **holds** |
| T18 | Process group: a background grandchild that closed its output (`sleep 60 >/dev/null 2>&1 &`) after the program exited normally | probe: the grandchild outlived `proc.run` and the whole Drics run | **gap G2, fixed**: the group is now killed when the program has exited and its output ended (`src/stdproc.rs:505`). Test `a_background_process_that_closed_its_output_ends_with_the_call` (tests/proc.rs) |
| T19 | A process that leaves the group (`setsid`) | code reading | **known limit**, documented in `run`: the call ends after a second with what was read; the process lives on. Only an OS sandbox (cgroups, RFC 0007) can follow it |
| T20 | Signals to the child: SIGPIPE disposition, blocked signals, exit by a signal | probe: the child's `/proc/self/status` shows no ignored and no blocked signals; `kill -TERM $$` gives `code 143, signal Some(15)` | **holds** |
| T21 | Signals to Drics: Ctrl-C (SIGINT to Drics's process group) while a child runs | probe: `setsid drics run` of `proc.run("/bin/sleep", ["41"])`, then SIGINT to the group | **gap G5, open**: Drics dies, the child is in its own group, so it does not get the signal, and with Drics gone its timeout is no longer enforced; it runs to its end. Fixing it needs a signal handler or `PR_SET_PDEATHSIG`, which std cannot do without `unsafe` FFI or the `libc` crate (as `src/stdserve.rs` already notes for servers). A decision for Hardik, Section 5 |
| T22 | PID reuse in `kill_group` after the leader was reaped | code reading | **residual, accepted**: after the leader is reaped, a group id is free once no member lives; the kill then gets ESRCH, unless in the few microseconds between a new process took that PID and made itself a group leader. The window existed before for the grace kill, and G2's kill uses it too. A pidfd (needs `libc`) would close it |
| T23 | Secrets in traces: `authorization`, `cookie`, `set-cookie`, user info in a URL, `random.token`, `crypto.password_hash`, `proc.run` secrets and env names | existing tests `traces_keep_credentials_only_as_hashes`, `a_trace_records_and_replays_without_the_credentials`, `a_trace_records_and_replays_without_the_secrets` | **holds** for what RFC 0011, 3.4 lists |
| T24 | Secrets in traces that the RFC does not list: `x-api-key` and other custom API-key headers, `env_var("API_KEY")`, a token in a URL's query | code reading (`SECRET_HEADERS` has four names; `env_var` results are kept as they are) | **by decision, open**: RFC 0011, 3.4 lists the four headers and keeps `env_var` unredacted; open question 10 was answered "yes" for `proc.run` only (docs/APPROVALS.md, 0.9.20). Recorded as a pending decision, not changed (Section 5) |
| T25 | Resource exhaustion, client: body, head, header lines, redirects, parallel requests, time | existing tests `bodies_and_headers_have_limits`, `limits_and_timeouts`, `a_silent_server_times_out` | **holds**: 64 MiB body (R704), 64 KiB and 256 lines of head (R705), 5 redirects, 16 at a time in `send_all`, a timeout on every call |
| T26 | Resource exhaustion, server: request line, head, header count, body, chunk sizes, connections, keep-alive, slow clients | existing tests `each_limit_is_refused_with_its_status`, `connections_over_the_cap_get_503_at_once`, `a_slow_client_is_cut_off_after_the_read_timeout` (src/stdserve/tests.rs); the parser fuzz campaign of this release (`tests/parser_fuzz.rs`) | **holds**: 414, 431, 413, 400 for each limit (`src/stdserve.rs:61`, `:76`), 503 over `max_conns`, 408 after the read timeout. A slow-loris with `max_conns` connections still holds every slot for a read timeout: inherent to a thread per connection, bounded by the limits |
| T27 | Resource exhaustion, parsers: JSON depth, regex size, ReDoS | existing tests (`tests/std/redos.drc`, JSON depth 128 at `src/stdjson.rs:47`, regex 4,096 bytes and a compiled-size limit at `src/stdregex.rs:27`) and this release's fuzz campaign | **holds** |
| T28 | Resource exhaustion, processes: output, time | existing test `output_limits_stop_the_run` | **holds**: 16 MiB per stream by default (R709), 30 s by default |
| T29 | Resource exhaustion, files and memory: `read_file` of a huge file or `/dev/zero`, `read_stdin`, a list that grows forever | code reading | **known limit**, unchanged: there is no memory or time limit for the whole run yet; that is RFC 0007's `--limits`, not built (RFC 0011, 11) |
| T30 | The `--allow` parser on hostile input (unknown effects, empty scopes, ports out of range, unbalanced brackets, NUL, long input) | this release's parser fuzz campaign, `fuzz_the_allow_grant_parser` (tests/parser_fuzz.rs): 14.6 million inputs, the law that one value equals its items given one at a time, and determinism | **holds**: no panic, no hang, the laws held (Section 6) |

## 3. Summary

- 30 threats tried. 19 hold (T30 through the fuzz campaign); 4 gaps were found and fixed (G1 to
  G4); 1 gap is open (G5); 6 are known limits or recorded decisions (T6, T16, T19, T22, T24, T29).
- The parser fuzz campaign (Section 6) found three more faults, all in the HTTP client's response
  parser, one of them resource exhaustion (F3: chunked trailers had no total limit); all fixed with
  regression tests.
- The two serious findings were in `std.fs`: G1 let a sandboxed program **replace a file outside
  its `File` grant** through a link that pointed into the grant, and G3 let `fs.walk` list a
  directory outside its grant under a race. Both are fixed with tests.

## 4. The fixes (trusted base: for Hardik to read)

| Gap | Fix | Where | Test |
|---|---|---|---|
| **G1** links outside a grant removed or replaced | `fs.remove`, `fs.remove_tree`, `fs.rename` (both paths), `fs.stat` and `fs.exists` act on the directory entry itself, so its location (the parent resolved, then the last name, not followed) must be inside a grant too, besides what it leads to. Both checks must pass, so nothing that was denied before is now allowed. The message says "this call acts on the link itself", and the fix names the entry. Applies to R015 at run time and E442 for literal paths; no new code | `src/sandbox.rs:75` `acts_on_entry`, `:86` `entry_location`, `:404` `Grants::allows_file_op`, `:648` `describe_op_path`; used at `src/interp.rs:1210` and `src/sandbox.rs:1218` | tests/fs.rs `a_link_outside_a_grant_that_points_into_it_cannot_be_removed_or_replaced` |
| **G2** background grandchildren outlived `proc.run` | the process group is killed when the program has exited and its output has ended, as it already was on a timeout and when a process held the output open | `src/stdproc.rs:505` (and the module comment) | tests/proc.rs `a_background_process_that_closed_its_output_ends_with_the_call` |
| **G3** `fs.walk` followed a link swapped in for a directory | each directory of the walk, the root included, must be a directory and not a link when checked; on Linux it is then opened, its device and inode compared with the checked ones (else `Err("...: changed while it was walked")`), and listed through `/proc/self/fd/N` of the open descriptor. Elsewhere it falls back to listing by path (no `openat` in std) | `src/stdfs.rs:93` `names_nofollow` | tests/fs.rs `walk_never_lists_through_a_link_swapped_in_while_it_runs` |
| **G4** `::ffff:0:a.b.c.d` not judged by its IPv4 address | judged like `::ffff:a.b.c.d` | `src/stdhttp.rs:147` `forbidden_v6` | src/stdhttp/tests.rs `every_spelling_of_an_internal_address_is_refused` |

Behavior changes a user can see: G1 denies a remove, rename, stat or exists of a link whose own
entry is outside the grants (it was allowed if the link pointed inside); G2 kills background
processes a child left behind when the call returns (before, they kept running); G3 can make
`fs.walk` give `Err` for a directory that changed while it was walked; G4 refuses one more
address range.

## 5. Left open, for Hardik

1. **G5, signals to Drics do not reach a running child.** Options: (a) `PR_SET_PDEATHSIG` in a
   `pre_exec` hook through `unsafe` FFI to the C library std already links; (b) the `libc` crate
   (already vendored as a dependency of other crates) as a direct dependency, for `prctl`,
   `sigaction` and pidfds, which would also close T6 (`openat` with `O_NOFOLLOW`) and T22; (c) a
   watcher process per call. Recommended: (b), in one reviewed change, since it closes three items.
2. **Redaction beyond RFC 0011, 3.4** (T24): redact the values of request and response headers
   whose names look like secrets (`x-api-key`, `x-auth-token`, `api-key`: the `SECRET_NAMES` rule
   that `proc.run` already uses), and `env_var` results by the same rule (open question 10, which
   was answered for `proc.run` only).
3. **A granted program is trusted with any arguments and environment** (T16). Refusing
   `LD_PRELOAD`, `LD_LIBRARY_PATH` and `DYLD_*` in `env` would be cheap, but does not close the
   argument routes; the real answer is RFC 0007's OS layer for children.
4. **The external review** that RFC 0011, Section 14 asks for, of the Net and Proc code, with this
   document as its starting point.

## 6. The parser fuzz campaign (tests/parser_fuzz.rs)

Every parser of RFC 0011, Section 14's list and the `--allow` grant parser, fuzzed with
structure-aware mutations of valid seeds (byte flips, dictionary tokens of the format, deletions,
copies, long repetitions for depth and length, splices with the growing corpus of accepted inputs)
and random bytes, std only. Each input is checked for no panic (caught, with its place), no run-time
stop of the Drics code, no hang (a watchdog stops the run when one input passes 10 s), the same
output on the tree-walker and the VM (for std.json also on its Drics reference parser, which native
code runs), the same output in native code built with `-fsanitize=address,undefined` and run with
LeakSanitizer (json, csv and cli: the modules `drics build` takes), and the round-trip laws. The
laws: `decode(encode(v)) == v` (json untyped, pretty and typed; csv typed, compared as text so a
NaN cell is no false alarm; base64 both alphabets; hex), `parse(format(rows)) == rows` (csv),
`parse(format(u)) == u`, `query(encode_query(q)) == q` and `unescape(escape(s)) == s` (url),
`parse(format(t)) == t` (time), `"^" + escape(s) + "$"` matches `s` (regex), `decode(spell(o)) == o`
(cli), a request or response written back reads the same (http), a response reads the same whatever
the size of each read (1, 7, 64 bytes or all at once), and `--allow` values add up (one value equals
its items given one at a time).

The campaign ran on December 24, 2026, seed 1, 15 minutes per target on its own CPU (0 to 7), on
the release build of the final code. "Execs" counts each engine run (two per input, four for
json with the reference), each native run and each Rust call; "accepted" the inputs the parser took.

| Target | What | Inputs | Execs | Accepted | Native inputs (sanitized) | Findings |
|---|---|---|---|---|---|---|
| json | `json.decode` into `json.Value` and a record with every kind of field | 43,233 | 212,968 | 13,041 | 40,036 | 0 |
| csv | `csv.parse`, `csv.decode` into a record of cells | 114,983 | 341,710 | 78,872 | 111,744 | 0 |
| cli | `cli.decode` (tab-separated arguments) | 134,460 | 400,696 | 115,264 | 131,776 | 0 |
| url | `url.parse`, `query`, `path`, `unescape`, `escape` | 95,587 | 191,174 | 52,697 | n/a (E651) | 0 |
| time | `time.parse_rfc3339`, the input also as a `time.format` pattern | 603,592 | 1,207,184 | 5,643 | n/a (E651) | 0 |
| base64 | `decode`, `decode_url` | 302,341 | 604,682 | 32,804 | n/a (Bytes) | 0 |
| hex | `decode` | 199,643 | 399,286 | 38,651 | n/a (Bytes) | 0 |
| regex | `regex.new`, then `find_all`, `split`, `replace_all`; the escape law | 454,393 | 908,786 | 235,739 | n/a (E651) | 0 |
| http_request | the server's `read_request` over a loopback connection, pipelined | 4,449,707 | 4,449,707 | n/a | n/a | 0 |
| http_response | the client's `read_response`, at four read sizes | 10,695,201 | 10,695,201 | n/a | n/a | 0 |
| allow | `Grants::parse` | 14,637,718 | 14,637,718 | n/a | n/a | 0 |

Native inputs are fewer than inputs because an input with a NUL byte cannot be a process argument.

Findings of the first runs, before the fixes (each fixed in `src/stdhttp.rs`, with a regression test
in tests/parser_fuzz.rs):

| # | Target | Finding | Fix | Test |
|---|---|---|---|---|
| F1 | http_response | the answer depended on how the bytes arrived: a bad byte past `max_head` was "not HTTP/1.1" read at once and R705 ("larger than") read in pieces | only the first `max_head` + 1 bytes are parsed (`read_response`) | `regress_a_response_head_past_the_limit_is_refused_alike_however_it_arrives` |
| F2 | http_response | statuses `000` to `099` were taken (`HTTP/1.1 004` gave status 4) | refused as not HTTP/1.1 (RFC 9110, 15) | `regress_a_response_status_under_100_is_refused` |
| F3 | http_response | **resource exhaustion**: the trailers of a chunked response had no limit in all, only their unfinished line had; endless short trailer lines were read until the call's timeout, and 2.4 KB of trailers was taken read at once but refused read a byte at a time | the trailer section is at most `max_head` bytes, its empty line included (`read_chunked`) | `regress_the_trailers_of_a_chunked_response_are_limited_in_all` |

While the campaign was written, one more fault turned up by hand: `drics run app.drc -- --help`
printed drics' own usage, although its help says the words after `--` go to the program, so a
program using `std.cli` could not see `--help`. Fixed in `src/main.rs`, tested by
`std_cli_reads_the_arguments_of_drics_run_and_help_after_the_dashes_is_the_programs` (tests/std.rs).

Not found, and why it may still be there: no coverage feedback is used (std has none), so deep
states are reached only through the growing corpus; inputs are at most 16 KiB; the server is fuzzed
with one write and a closed connection, not with slow or partial writes; and the sanitizers see
only the native code of json, csv and cli (`drics_rt` itself is safe Rust, and the other modules
are refused by `drics build`). `cargo test` runs 120 inputs of each target; bench/timers/PARSER_FUZZ.md
says how to run it for longer, as a clock.
