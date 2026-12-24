# RFC 0007: AI-native tooling: MCP server, agent skill, `drics fix`, effect sandboxes, grammars

- **Status:** draft
- **Area:** tooling, language (one effect-inference change), process (benchmark metric)
- **Edition:** no. One proposal (section 5.2, inferring a function literal's effects) accepts programs
  that are rejected today; nothing that is accepted today changes meaning.

## Summary

Drics's main goal is to be easy for AI to write (PLAN 1, PRODUCTION 8). DricsBench shows the language
is already learnable from the README alone: Haiku, Sonnet and Opus pass 40/40 easy tasks and 13–15 of 15
hard ones on the first attempt (bench/RESULTS.md). This RFC turns that into tooling an agent can use
directly, and makes the language's distinctive part, effects, into a safety feature for running code an
agent wrote:

1. **`drics mcp`**, a Model Context Protocol server inside the toolchain.
2. **An agent skill** shipped with every toolchain release and tested in CI.
3. **`drics fix`**, which applies machine-readable fixes, checks again, and rolls back anything that
   does not help.
4. **Effect sandboxes**: `drics run --allow Io,File.read=data/` runs untrusted code with only the
   effects granted, rejected *before it starts* if it needs more.
5. **A minimal-token syntax review**, measured on the three G0 programs, and a new benchmark metric:
   tokens to a passing program.
6. **Grammar files** for constrained decoding, generated from the parser and tested against it.
7. **"Explain this effect error"**: the call chain, the reason, and ranked fixes.
8. Two additions that follow from the above: **`drics context`**, a signatures-only view of a module
   for an agent's context window, and **property tests from contracts**.

## Motivation

- **The loop is the product.** A 2026 study of coding agents across Python, Java, Rust and OCaml finds
  that token cost varies sharply by language, consistently across models, and that the cost comes from
  failed compiles, unnecessary revisions, and agents distrusting the provided tests and detouring through
  Python (arXiv 2607.22807). What matters is not the size of a correct file but the tokens spent reaching
  one.
- **Better errors measurably help agents.** A 2026 study finds that more detailed type-error messages
  improve an agent's repair rate, and that type errors help more than failing tests (arXiv 2606.01522).
  Giving an agent a compiler cut syntax and undefined-reference errors by 75% and 87% in another
  (arXiv 2601.12146). Drics's diagnostics already have codes and fixes; this RFC makes the fixes
  applicable.
- **Today's `--json` fix is prose.** `drics check --json` prints `"fix": "add \`uses Io\` to the
  signature of fn \`greet\`"`. A person can follow that; a tool cannot apply it. Editors (LSP code
  actions) and agents both need a text edit.
- **Sandboxing generated code is unsolved at the language level.** Current practice is a microVM
  (Firecracker), gVisor or WebAssembly with WASI's deny-by-default capabilities. Each isolates a
  process, but none can tell you *before running* that a generated script will try to use the network.
  Drics's effect system can, statically, from the signature of `main` (CORE_CALCULUS.md, theorem 3).
- **The one hard-tier trap was an effect rule.** Both hard-tier first-attempt failures with a language
  cause were a function literal that called `env_var` without `uses Env` (task 050). RESULTS.md records
  this as a pending decision. Section 5.2 answers it.

## Design

### 1. `drics mcp`: a Model Context Protocol server

`drics mcp` speaks MCP (revision 2025-11-25) over standard input and output, from the same binary and
version as the compiler, so the server can never disagree with the checker. It holds the incremental
query engine of PLAN 5, so repeated `check` calls on an edited file are fast.

**Tools**

| Tool | Input | Output | Annotations |
|---|---|---|---|
| `check` | `files` or `source` | diagnostics in the JSON of section 3, with edits | read-only |
| `fix` | `file`, optional `codes`, `dry_run` | a unified diff, and the diagnostics before and after | not read-only |
| `run` | `source` or `file`, `allow` (grants), `limits` | stdout, stderr, exit status, the effects actually used | read-only when `allow` grants no `File` write and no `Net` |
| `test` | `path`, optional `filter` | per test: pass, fail with both sides of `expect`, or error code | read-only |
| `explain` | an error code, or a diagnostic | the explanation of section 7 | read-only |
| `effects` | a function name | its effect set and, for each effect, the call chain to the primitive | read-only |
| `context` | a module | the signatures-only view of section 8 | read-only |
| `lookup` | a name, such as `List.sort_by` or `E025` | the signature, effect and Reference paragraph | read-only |

**Resources**: `drics://reference/{chapter}` (the Reference), `drics://errors/{code}`, and
`drics://grammar/{format}` (section 6). **Prompts**: none; workflow advice belongs in the skill.

`run` through MCP is always sandboxed (section 4). Its default grant is `Io` only, captured into the
result, so an agent can try code with no further setup and no risk.

### 2. The agent skill

The toolchain ships `skills/drics/` in the Agent Skills format (agentskills.io):

```
skills/drics/
  SKILL.md              ~200 lines: when to use, the workflow, the rules that differ from Rust and Python
  references/README.md  the language guide (today's README), loaded only when needed
  references/errors.md  every error code, its meaning and its fix
```

- `drics skill install` copies it into the project for whichever agents are configured
  (`.claude/skills/drics/`, and the equivalent folders for other tools). The skill's version is the
  toolchain's version, so the two cannot drift.
- **The body is measured, not guessed.** Its "rules that differ" section lists exactly the traps
  DricsBench has found, in order of how often models hit them: `${x}` interpolation (run 1), `uses` on
  function literals (run 3, unless 5.2 is accepted), `and`/`or`/`not`, a line starting with `-`, `(` or
  `[` begins a statement, no `len` on `Str` once review L7 lands, and `match` must be exhaustive.
- **The workflow** it teaches: write; `drics check --json`; `drics fix`; `drics test`; read the error
  code's explanation before changing a signature.
- **CI tests the skill.** Every Drics code block in `SKILL.md` and its references must pass
  `drics check`, and blocks marked `// error: E003` must fail with exactly that code. A skill that
  teaches wrong syntax fails the build.
- **DricsBench runs with and without the skill**, so its value is measured.

### 3. `drics fix` and machine-readable fixes

**The JSON grows a `fixes` field.** `fix` (the prose) stays for compatibility.

```json
{
  "code": "E003",
  "message": "fn `greet` calls `print`, which uses effect `Io`, but fn `greet` does not declare it",
  "file": "examples/mistakes.drc", "line": 11, "column": 5,
  "fix": "add `uses Io` to the signature of fn `greet`",
  "fixes": [
    {
      "title": "add `uses Io` to fn `greet`",
      "applicability": "machine",
      "edits": [{ "file": "examples/mistakes.drc",
                  "start": { "line": 10, "column": 21 }, "end": { "line": 10, "column": 21 },
                  "text": " uses Io" }]
    }
  ]
}
```

- **`applicability`** is `machine` (always correct, applied by `drics fix`), `likely` (a "did you mean",
  applied only with `--likely`), or `manual` (advice; no edits). This follows rustc's
  `MachineApplicable` levels, which agents and editors already understand.
- Positions count characters, as Drics's indexes do, and the server converts them to UTF-16 for LSP.
  The same `fixes` become LSP code actions with `diagnostics` set, so the editor and the agent apply
  the same edit.

**`drics fix` is transactional:**

1. Check. Collect the `machine` fixes (and `likely` ones with `--likely`), at most one per diagnostic.
2. Apply them to an in-memory copy, and check again.
3. Keep the result only if the number of errors went down and no new error code appeared. Otherwise
   apply the fixes one at a time and keep each one that helps.
4. Repeat until nothing changes, at most 5 rounds. Print a diff (`--dry-run` prints and writes nothing).

So `drics fix` can never make a file worse, and an agent can run it blindly after every edit. It applies
only edits that the checker generates; it never asks a model.

**Which fixes are `machine` today:** E003 (add the effect, transitively up the chain, listing every
signature changed), E004 (add `mut`), L007 (`&&` to `and`), W005 (`{x}` to `${x}`), W001 and W002 (remove
the unused or repeated effect). E001, E005, E014 and E015 "did you mean" fixes are `likely`. E009 (a
missing `match` arm) is `manual`: the checker can name the arm, but not the value it should produce.

### 4. Effect sandboxes for AI-generated code

```sh
drics run --allow Io agent_script.drc
drics run --allow Io,File.read=data/,Net=api.example.com agent_script.drc
drics run --policy sandbox.toml agent_script.drc
```

**Static check first.** Before anything runs, the checker computes the effects of `main` (and of every
`test` when running tests). If they are not within the grant, nothing runs, and the error says why:

```
error[E440]: this program needs `Net`, which this run does not grant
  --> agent_script.drc:4:1
   |
 4 | fn main() uses Io, Net {
   |                    ^^^ `Net` is used by: main → fetch_rates (line 9) → http_get (line 14)
   = granted: Io
   = fix: re-run with `--allow Io,Net`, or remove the call at line 14
```

This is effect safety (CORE_CALCULUS.md, theorem 3) used as a policy: a program whose `main` type-checks
with effects `ε` performs no operation outside `ε`. Unlike a container, the answer comes before the code
runs, and names the line.

**Attenuated capabilities.** A grant can be narrower than an effect. `File.read=data/` grants a `File`
capability (an implicit capability parameter, review L2) whose operations refuse paths outside `data/`.
Because `read_file` and `write_file` already return `Result`, a refused operation returns
`Err("denied: /etc/passwd is outside the granted path data/")`. No new run-time error is needed, and a
program written for errors handles denial too. Literal paths and hosts outside the grant are reported
statically (E442, E443).

**What is never granted.** `Unsafe` and `Python.embedded()` cannot be granted to a sandboxed run
(**E441**); `Python.isolated(...)` can, with its own grants (RFC 0006).

**Limits.** `--limits time=10s,memory=256MB,steps=50M` bounds the interpreter. Exceeding one stops the
program with a run-time error; that code is outside this RFC's E400–E499 range, and Hardik allocates it.

**Defense in depth.** The effect check is the first wall, not the only one. Until CORE_CALCULUS.md
theorem 6 is proved in Lean and the interpreter has been fuzzed and audited, `drics run --allow` also
runs the program in an OS sandbox derived from the same grants: Landlock rules from `File` grants, no
network namespace unless `Net` is granted, seccomp for the rest. On the Wasm target the same grants become
WASI preopened directories and socket permissions. One policy, written once in effect terms, drives every
layer.

**Policy file:**

```toml
# sandbox.toml
allow = ["Io", "Clock"]
file.read = ["data/"]
file.write = ["out/"]
net = ["api.example.com:443"]
limits = { time = "10s", memory = "256MB" }
```

Unknown keys and effects are **E444**, with a "did you mean".

**Why this matters beyond agents.** "A sandboxed language for AI-written tools" is the fallback niche
named in PRODUCTION.md section 12. This feature is that niche, and it is useful from 1.0.

### 5. Minimal-token syntax review

#### 5.1 Measurements

There was no tokenizer available offline in this session. The numbers below use a **lexical proxy**:
identifiers, numbers and whole string literals count 1, each operator or bracket counts 1, and each
non-empty line adds 1. BPE token counts differ, but the *relative* savings of a rewrite track the proxy.
The scripts are not committed; they should become `bench/tokens.py` using a real tokenizer.

| Rewrite | Example | Proxy tokens saved | Occurrences in the 3 G0 programs (2,656 lines, about 21,200 proxy tokens) | Total saved |
|---|---|---|---|---|
| Infer a literal's parameter and return types (RFC 0001, already planned) | `fn(r: Request) -> Int { r.bytes }` to `fn(r) { r.bytes }` | 4 | about 45 literals | about 180 |
| `map_err` + `?` | a 4-line `match` with `Err(e) => return Err(...)` to `.map_err(fn(e) { ... })?` | 12 | 17 | about 200 |
| `ok_or` + `?` | a 4-line `match` with `None => return Err(...)` to `.ok_or("missing")?` | 15 | 7 | about 105 |
| Field shorthand `R { a, b }` | `Stats { count: count, total: total }` to `Stats { count, total }` | 2 per field | 56 fields | about 110 |
| `Option.map` | `match o { Some(r) => Some(r.time), None => None }` to `o.map(fn(r) { r.time })` | 5 | 2 | about 10 |
| Infer a literal's effects (5.2) | `fn(n: Str) -> Option<Str> uses Env { env_var(n) }` to `fn(n) { env_var(n) }` | 3 beyond the types | 3 | about 10 |
| **All** | | | | **about 615, 2.9%** |

**What this shows.** In one measured program, Drics was about 12% larger than Python (396 against 353
Claude tokens) and smaller than Rust (427) and Go (518). The rewrites above close about a quarter of the
gap to Python. The rest is signatures: parameter types, `uses` and contracts. Those are the documentation
that people, agents and the checker all read, and RFC 0001 deliberately keeps them. **Drics should not
try to match Python's tokens per file.** It should beat every language on tokens to a passing program,
which is where agents spend their tokens.

#### 5.2 Decisions proposed

| Change | Decision | Why |
|---|---|---|
| Literal parameter and return types inferred | **Accept** (RFC 0001) | already planned |
| `map_err`, `ok_or`, `Option.map`, `Result.map` | **Accept** (standard library) | asked for by all three G0 programs; one obvious way to adapt an error |
| Field shorthand `R { a, b }` | **Accept** | asked for in G0; Rust, JavaScript and Swift users expect it |
| **Infer the effects of a function literal with no `uses` clause** | **Accept, with a rule** | see below |
| Indentation instead of braces | Reject | fewer tokens, but whitespace breaks in copy, paste, diffs and partial edits, which agents do constantly; tokenizers merge runs of spaces, so the saving is smaller than it looks |
| Optional types in signatures | Reject | signatures are the spec (RFC 0001) |
| `&&`, `\|\|`, `!` | Reject | the same token count as `and`, `or`, `not`; the words were chosen for one way (L007 already teaches the switch) |
| Shorter keywords (`req` for `requires`) | Reject | common English words are single tokens already; abbreviations cost accuracy |

**Inferring a literal's effects.** Today a function literal's effects must be written (`fn(n: Str) ->
Option<Str> uses Env { env_var(n) }`), and models expect them to be inferred (task 050). Proposed rule:

- A function literal **with** a `uses` clause has exactly those effects, as today.
- A function literal **without** one gets the effects of its body, inferred, exactly as rule (Lam) in
  CORE_CALCULUS.md already states: `Γ, x:τ₁ ⊢ t : τ₂ ! ε` gives `τ₁ →ε τ₂`. **The core calculus does not
  change**; only the surface language stops requiring the annotation.
- Effects stay visible: the enclosing named function must still declare them (E003), and the expected
  type at a call still bounds them (E025). A literal can never do more than the signature around it says.

#### 5.3 New benchmark metric: tokens to green

DricsBench adds, per task and model: **total tokens (prompt and output, across every feedback round)
until the hidden tests pass**, and the same for the Python, Go and Rust versions of the task. That is the
number PLAN 8's "within 10% of Go or Rust" should be measured in, and the one the syntax decisions above
should be judged by.

### 6. Grammar files for constrained decoding

The toolchain ships, at `drics grammar --format lark|gbnf|ebnf` and as the `drics://grammar/...`
resource:

- **Lark** (for Python tooling and llguidance-style engines), **GBNF** (for llama.cpp) and **EBNF** for
  the Reference.
- They are **generated** from one grammar description that the parser is tested against, so they cannot
  drift. CI parses every example, every DricsBench reference and every G0 program with each exported
  grammar, and fuzzes: random token sequences must be accepted by the grammar whenever the parser accepts
  them.
- **Honest limit:** Drics's line rules (a line starting with `-`, `(` or `[` begins a statement, except
  inside brackets) and `${...}` inside strings need lexer modes. The exported grammars encode them with
  contextual terminals where the format allows, and otherwise **over-approximate**: they accept a few
  programs the parser rejects, never the reverse. Constrained decoding then prevents syntax errors, and
  the checker does the rest.
- **Beyond syntax (experimental).** Type-constrained decoding prevents most compile errors, since type
  failures are about 94% of them in the TypeScript study (arXiv 2504.09246). Drics can offer a cheap
  version through the MCP server: `complete(prefix)` returns the names and methods that are valid at the
  cursor, from the incremental checker. In a sandboxed run it can also exclude every function whose effect
  is not granted, so a decoder generating a script for `--allow Io` cannot even emit `read_file`. A grant
  becomes a decoding constraint.

### 7. "Explain this effect error"

Effect errors are the ones that are new to most people and models, so they get the most help. Every E003,
E025 and E440 includes:

1. **The chain**: from the function being checked to the primitive that needs the effect, with lines.
2. **The reason**, in one line, so an agent understands the rule instead of fighting it: "Drics shows
   every effect in the signature, so callers can see that `load` reads files."
3. **Ranked fixes**, each a `fixes` entry: (a) add the effect up the chain, naming every signature that
   changes (`machine`); (b) move the effectful call to the caller and pass the value in, keeping the
   function pure (`manual`, with a sketch); (c) in a test, provide a fake with `with` (`manual`).

```
error[E003]: fn `summary` calls `load_rates`, which uses effect `File`, but fn `summary` does not declare it
  --> report.drc:22:15
   |
22 |     let rates = load_rates("rates.csv")?
   |                 ^^^^^^^^^^ uses `File`: load_rates (line 40) → read_file
   = why: Drics shows every effect in the signature, so callers of `summary` can see it reads files
   = fix 1 (machine): add `uses File` to `summary`, and to its caller `main`, which already has it: 1 signature changes
   = fix 2: keep `summary` pure: take `rates: Map<Str, Float>` as a parameter and call `load_rates` in `main`
```

`drics explain E003` prints the long form: the rule, a wrong and a right example, and links to the
Reference. Fix 2 matters most for agents: models over-add effects, and a pure core with effects at the
edge is the design Drics wants.

### 8. Two more agent features

**`drics context`: the signature is the spec.** It prints a module's types, enums, and function
signatures with their `uses`, `requires` and `ensures`, without bodies. Measured with the same proxy on
the G0 programs:

| Program | Full source | Signatures only | Ratio |
|---|---|---|---|
| loglens (725 lines) | 5,591 | 1,079 | 19% |
| todo (920 lines) | 7,343 | 1,394 | 19% |
| rules (1,011 lines) | 8,290 | 1,500 | 18% |

An agent working on one function can load every other module's interface for under a fifth of the
tokens, and, because effects and contracts are in the signatures, it loses little: it knows what each
function touches and promises. No mainstream language gives this much in a signature.

**Property tests from contracts.** `drics test --props` generates inputs that satisfy a function's
`requires`, calls it, and checks its `ensures`, then shrinks any failure to a minimal case. Contracts are
pure (E006), so this is always safe to run. It answers the agent behaviour seen in arXiv 2607.22807,
where agents distrust provided tests and invent their own inputs: here the inputs come from the
specification, and a counterexample is a fact, not a guess.

### New error codes (E440–E499)

| Code | Message | Fix |
|---|---|---|
| E440 | this program needs `{effect}`, which this run does not grant | the chain to the use; `--allow ...,{effect}`, or remove the use |
| E441 | `{effect}` cannot be granted to a sandboxed run | none for `Unsafe`; use `Python.isolated(...)` instead of embedded Python |
| E442 | the path `{path}` at line {n} is outside the granted `File` paths `{grants}` | change the path, or grant it |
| E443 | the host `{host}` at line {n} is outside the granted `Net` hosts `{grants}` | change the host, or grant it |
| E444 | the sandbox policy has an unknown key or effect `{name}` | "did you mean ...?" |

E445–E499 are reserved for tooling follow-ups.

## Implementation plan

1. **Now (prototype 0.3, small):** the `fixes` field with `applicability` and edits for the `machine`
   fixes listed in section 3; `drics fix`; `drics run --allow` with the static check (E440, E441, E444)
   on the interpreter, which already knows effects; `drics context`.
2. **Next:** `drics mcp` with `check`, `fix`, `run`, `test`, `explain`; the skill and its CI test; the
   grammar exporter; tokens-to-green in DricsBench, with a real tokenizer.
3. **With RFC 0001:** inferred literal effects (5.2); `effects` and `complete` in the MCP server;
   attenuated capabilities (E442, E443); `--props`.
4. **Phase 2 and later:** the OS sandbox layer; WASI grants on the Wasm target.

## Checklist (all required before acceptance)

- [x] **Principles:** the compiler teaches (fixes become edits, effect errors explain themselves); one
  way (one fix engine for the CLI, the MCP server and the editor); visible over implicit (inferred literal
  effects are still bounded by a written signature).
- [ ] **Reference:** `tooling.md` (fix applicability, sandbox grants); effects.md changes for 5.2.
- [ ] **Proof:** 5.2 needs none, since rule (Lam) already infers. Sandboxing relies on theorems 3, 5 and
  6, and attenuation needs a lemma that a narrowed capability performs a subset of the traces.
- [ ] **AI:** pass@1, feedback-run rate and tokens to green, with and without the skill, with and without
  `drics fix` in the loop; tier 2 task 050 before and after 5.2.
- [x] **Compatibility:** `fix` stays; `fixes` is added. 5.2 only accepts more programs.
- [ ] **Cost:** `drics fix` re-checks up to 5 times; measure on the G0 programs (target under 200 ms).
- [ ] **Security:** sandbox mode is security-critical. It needs a threat model, fuzzing of the grant
  checks, and an external review before it is described as a security boundary; until then the
  documentation says "defense in depth, with an OS sandbox".

## Alternatives

- **An LSP server only, no MCP.** Agents can drive LSP, but it is built for an editor's state and cursor;
  MCP tools such as `run` with grants and `effects` have no LSP equivalent. Both are planned; they share
  the query engine and the fixes.
- **A third, compact "agent" output format.** The text format is already short and has codes; JSON is
  for tools. A third format breaks "one way". Rejected.
- **Let a model write the fixes inside `drics fix`.** Non-deterministic, and it would hide model
  output inside a compiler command. Rejected; agents already have the model.
- **Sandboxing only through containers or microVMs.** Necessary for hostile code, and kept as a layer,
  but it cannot say before running what a program will do, or name the line.
- **Keep requiring `uses` on literals.** One more thing to write, and the only language trap of the hard
  tier. Rejected, given that the core rule already infers and the signature still bounds it.
- **Do nothing.** The agent story would rest on the README alone. It works today on small tasks; the
  research says the loop decides cost on large ones.

## Conflicts with recorded decisions

1. **5.2 changes a documented surface rule.** The README says a function literal's effects must be
   written. This RFC proposes inferring them when no `uses` is written. It is the decision RESULTS.md
   already asks for, it is an effect-rule change (trusted base), and Hardik decides.
2. **PRODUCTION.md 8** lists the MCP tools as `check`, `test`, `run` and `explain-error`. This RFC adds
   `fix`, `effects`, `context`, `lookup` and `complete`, and names the tool `explain`.
3. **The JSON diagnostic format** (`fix` as prose) is public output; adding `fixes` is additive, but
   it is still public tooling surface.

## Open questions

1. Should `drics fix` change signatures in *other* files (transitive `uses`), or stop at the file it was
   given?
2. Is the default MCP `run` grant `Io` only, or nothing?
3. Should the grant syntax be `File.read=data/` (as here) or the TOML policy only?
4. Which tokenizer does DricsBench report: one model's, or an average across providers?

## Sources

See [docs/research/ai-ml-tooling.md](../docs/research/ai-ml-tooling.md).
