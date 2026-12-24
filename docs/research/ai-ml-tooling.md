# Research: AI and ML, data work, and code written by AI agents

*December 22, 2026. Background for [RFC 0006](../../rfcs/0006-python-interop-and-tensors.md) (Python
interop, tensors, differentiation, reproducibility) and [RFC 0007](../../rfcs/0007-ai-native-tooling.md)
(AI-native tooling). Sources were found by web search on this date. Where a claim comes from a blog or a
vendor, it says so; where a source could not be confirmed, it is marked.*

## 1. Findings

### 1.1 Python: dominant, and its pain points

- **Free threading is real but not default.** Python 3.14 (October 2025) made the free-threaded build
  officially supported (PEP 779, phase II), as a separate `python3.14t` binary. Reported single-thread cost
  is about 5–10%. Extension support is uneven, and loading one extension that does not declare support
  turns the GIL back on for the whole process (nanobind's documentation says so explicitly). Making it the
  default is a future phase, not confirmed for 3.15.
- **Packaging is consolidating.** PEP 751 (`pylock.toml`, accepted March 2025) standardises a lock file
  with hashes. uv can export and install it but keeps its own `uv.lock` as primary; pip 26.1 added
  experimental `pip lock` (community forum reports).
- **Typing of tensors is still mostly run time.** jaxtyping writes shapes as strings
  (`Float[Tensor, "batch channels"]`) and checks them at run time through typeguard or beartype; static
  checkers see only the base type. Pyrefly presented **experimental** static tensor-shape typing for PyTorch
  in June 2026: symbolic dimensions, equality by normalising arithmetic (no SAT solver), op shapes from a
  small DSL, nanoGPT ported. It has no runtime story, no NumPy support yet, and does not discuss
  broadcasting.
- **Compile and export.** `torch.compile` falls back to eager Python at a *graph break*; `torch.export`
  and AOT compilation error out instead, because a Python-free artifact has no interpreter to fall back to.
  The documented tool is `torch._dynamo.explain`, which lists breaks and their reasons at run time.
- **Reproducibility takes many switches.** PyTorch's note needs `manual_seed`, `use_deterministic_algorithms`,
  cuDNN flags, `CUBLAS_WORKSPACE_CONFIG` and DataLoader seeding, and still does not guarantee identical
  results across releases or platforms. JAX makes randomness explicit with splittable, counter-based keys,
  and its documentation still has to say "never reuse keys".
- **Notebooks.** A 2019 study of 863,878 GitHub notebooks with valid execution orders found 24% re-ran and
  4% reproduced their results (as cited by marimo). marimo answers with reactive, dataflow notebooks stored
  as plain Python files; Thoughtworks' radar is positive but still cautions against productionising
  notebooks.
- **Data frames.** Polars has a lazy engine with predicate and projection pushdown; pandas remains far more
  used. Sources agree that Python callbacks (UDFs) inside Polars throw away much of the optimiser's
  advantage, because an opaque callback cannot be analysed. Benchmark numbers in blogs vary too much to
  quote.

### 1.2 The challengers

- **Mojo** reached 1.0 and open-sourced its compiler in 2026 (PLAN.md sources). Calling Python from Mojo
  uses the unmodified CPython interpreter, and every function that touches Python must be marked `raises`.
  Calling Mojo from Python works through `PythonModuleBuilder` and is still labelled beta. Mojo's focus is
  kernels and AI performance, not effects or safety of the surrounding application.
- **Julia** has the strongest scientific ecosystem outside Python and source-level differentiation
  (Enzyme, which differentiates LLVM IR after optimisation; Reactant for compilation). Community threads
  in 2025–2026 still report "time to first gradient" and compile-time problems, and a 2026 discussion of a
  Wired article concludes Python's ecosystem is too robust to dislodge.
- **Swift for TensorFlow** was archived in February 2021. Its differentiation work moved into the Swift
  compiler, where it is still experimental behind `import _Differentiation` (a 2025 status update says
  leaving experimental needs adoption beyond one company). No official post-mortem was found. The
  project's own design documents stressed reuse of the TensorFlow ecosystem and admitted deployment goals
  were unmet at launch; the common reading, not confirmed by an official source, is that it asked
  researchers to leave Python. **Lesson for Drics:** do not ask researchers to move; own deployment.
- **Typed-tensor research languages.** Dex makes indices typed (an index comes from a finite index type,
  not a plain integer), which rules out out-of-bounds access by construction. Hasktorch's typed API lifts
  shapes, dtypes and devices to type-level lists, and has a gradually typed variant for shapes known only at
  run time. Both prove static shapes are possible; both show the cost in error messages and type-level
  machinery.

### 1.3 Interop technology

- **PyO3** (Rust) supports free-threaded CPython since 0.23 and assumes thread-safe modules since 0.28.
  **nanobind** (C++) supports it since 2.2 with an opt-in flag. maturin's free-threaded stable ABI
  (`abi3t`) is in progress. Lesson: a binding generator that releases the GIL around pure code, and
  declares free-threading support, is now table stakes.
- **DLPack** is the standard zero-copy tensor exchange (general knowledge; not re-checked in this session).
  **The Arrow C Data Interface** is the equivalent for columns (general knowledge).

### 1.4 Code written by AI

- **Low-resource languages are harder for models.** MultiPL-E (HumanEval and MBPP translated to 18 more
  languages) shows large gaps between Python, Java and JavaScript and languages such as OCaml and Racket.
  MultiPL-T closed part of the gap by generating test-validated training data. A 2026 paper evaluates
  "no-resource" languages (Gleam, MoonBit) that MultiPL-E does not cover.
- **Token cost depends on the language, and on the loop.** A 2026 study of coding agents in Python, Java,
  Rust and OCaml finds token cost varies sharply by language, consistently across five models; the causes
  are failed compiles, unnecessary revisions of passing code, distrust of provided tests, and detours
  through Python. Smaller studies show formatting whitespace costs tokens, and that a grammar designed for
  models (SimPy) saves about 9–14% of tokens on code tokenizers.
- **Better errors help agents.** A 2026 study on an ML-style language found more detailed type-error
  messages generally improve agents' repairs, and that type errors help more than test failures alone.
  Another found a compiler in the loop cut syntax errors by 75% and undefined references by 87%. A study
  of *human novices* found LLM-rewritten error messages were not faster to fix in 5 of 6 tasks, so "more
  text" is not automatically better: structured, located, actionable is the target.
- **Constrained decoding.** XGrammar (byte-level pushdown automata for context-free grammars) makes
  grammar-constrained generation nearly free; XGrammar-2 targets dynamic, agentic structures.
  Type-constrained decoding (ICLR 2025) found about 94% of compile errors in its TypeScript evaluation were
  type errors, so syntax constraints alone miss most of them; it builds prefix automata from type inference.
  TyFlow argues constraints should also teach the model type reasoning. llguidance is cited from general
  knowledge.
- **Agent interfaces.** MCP's current dated revision is 2025-11-25 (tools, resources, experimental tasks).
  The Agent Skills format (`SKILL.md` with YAML front matter, progressive disclosure, under 500 lines
  recommended) is an open standard now maintained under the Linux Foundation; its specification has no
  security section. LSP 3.17 added pull diagnostics; 3.18 is current, and secondary sources say it adds a
  tag for LLM-generated code actions (not checked against the specification text).
- **Sandboxing.** Current practice for untrusted generated code is microVMs (Firecracker, Kata), gVisor,
  or WebAssembly with WASI's deny-by-default capabilities, with default-deny network egress (vendor blogs;
  treat rankings as opinion). All of them isolate a process; none tells you before running what the code
  will try to do.

## 2. Where each language wins today

Judgment from the findings above, not a measurement. "1st" means the default choice in 2026; "strong" a
serious option; "weak" possible but rarely chosen; "—" not a fit. Rattle, a research preview Rust dialect
for verified code, is included because it is the closest design to Drics's contracts.

| Area | Python | Mojo | Julia | Rust | Go | C++ | Swift | Rattle | Drics 0.3 |
|---|---|---|---|---|---|---|---|---|---|
| ML research and prototyping | **1st** | weak | strong (science) | weak | — | weak | — | — | — |
| GPU kernels | strong (Triton) | strong | strong | weak | — | **1st** (CUDA) | weak | — | — |
| Training at scale | **1st** (PyTorch, JAX) | weak | weak | weak | — | strong (inside frameworks) | — | — | — |
| ML deployment and inference serving | strong | strong | weak | strong | strong (around models) | **1st** | strong (Apple devices) | — | — |
| Data frames and pipelines | **1st** (pandas, Polars) | weak | strong | strong (Polars core) | weak | weak | — | — | — |
| Notebooks and exploration | **1st** | weak | strong (Pluto) | — | — | — | weak | — | — |
| Reproducibility of runs | weak (many switches) | weak | weak | strong | strong | weak | weak | — | strong (no globals, explicit effects) |
| AI models write it correctly | **1st** | weak (new) | weak | strong | strong | strong | strong | weak (new) | strong on small and medium tasks (DricsBench 40/40, tier 2 13–15/15) |
| Tokens per correct file | **1st** | strong | strong | weak | weak | weak | strong | weak | strong (between Python and Rust) |
| Errors an agent can act on | weak | strong | weak | **1st** (rustc fixes) | strong | weak | strong | strong | strong (codes and fixes, prose only) |
| Running untrusted generated code | weak | weak | weak | weak | weak | — | weak | — | strong in design (effects), not yet built |
| Verified, contract-checked code | weak | — | — | strong (Verus, Kani) | — | — | — | **1st** (research) | strong (run-time contracts) |

## 3. What would make Drics first, area by area

| Area | Can Drics be first? | The design choices that would do it |
|---|---|---|
| **ML deployment and inference** | **Yes**: the main ML target | Import `torch.export` graphs as readable, shape-checked Drics (RFC 0006 path C); pure model code that `accelerate` compiles as one graph, with graph breaks as check-time E410; one static binary with no interpreter, no GIL and no collector pauses; `requires` and `expect_shape` at the request boundary; effects that prove the model cannot reach the network. |
| **Reproducibility** | **Yes** | Pure, splittable `Key`s with key reuse as an error (E411); `Random` as the only entropy; the effect journal (`--record`, `replay --check`), possible only because every outside interaction is an effect. No other mainstream language can journal *all* nondeterminism, because none tracks it. |
| **Running untrusted generated code** | **Yes**: this is the clearest lead | Static grant check before running (E440, with the call chain); attenuated capabilities that refuse by returning `Err`; the same grants driving the OS sandbox and WASI; grants as a decoding constraint (RFC 0007). |
| **Errors an agent can act on** | **Yes**, by passing rustc on applicability | Every fix as an edit with `machine`/`likely`/`manual`; transactional `drics fix`; effect errors with chain, reason and ranked fixes; MCP tools from the compiler binary. |
| **Tokens to a passing program** | **Likely**, if measured that way | Errors that fix in one round; `drics fix` with no model tokens; `drics context` (signatures at under a fifth of the source); contract-derived property tests so agents stop inventing inputs; the four small syntax additions in RFC 0007 (about 3%). |
| **AI models write it correctly** | **Possible** on agent tasks; not on raw pass@1 against Python | The skill, tested in CI; DricsBench against Python, Go and Rust on the same tasks; inferring literal effects (removing the one hard-tier trap); grammar files. Python's training-data lead cannot be overtaken by design; it can be made irrelevant by a short reference and a fast repair loop. |
| **Data pipelines** | **Possible** for production pipelines | Typed `Frame<Record>` over Arrow, with column typos as compile errors and pure filter literals the planner can push down (RFC 0006, section 8, to become its own RFC). Polars remains the engine underneath. |
| **Notebooks** | **No**, not first | A Drics notebook could be reactive by construction (cells are pure functions of earlier cells; effects shown per cell; the file is a module), which is what marimo retrofits onto Python. Worth a small prototype, but exploration will stay in Python. |
| **ML research and training at scale** | **No** | Python's libraries, papers, tutorials and model training data are the moat. Drics exports to Python (`#[python]`, jaxtyping-style stubs, pure functions without the GIL) and calls into it (`uses Python`). Success is being the best thing a Python researcher can *ship to*. |
| **GPU kernels** | **No**, not before Phase 8 | CUDA C++, Triton and Mojo own kernel writing. Drics compiles whole pure graphs; hand-written kernels come through FFI. |

## 4. The honest summary

Drics cannot be the best language for ML *research*, and should say so in its documentation, as PLAN
4.8 already does. It can be the best language for the three things around research that hurt most in
production: **shipping a trained model, reproducing a run, and running code an AI wrote**. All three come
from the same decision Drics has already made: every effect is visible and is a capability. Python
cannot retrofit that, because its libraries assume ambient authority; Rust and Go do not track effects;
Mojo and Julia aim at performance. That is the gap.

## Sources

**Python and its ecosystem**
- [Python 3.14 released with cautious free-threaded support (The Register)](https://www.theregister.com/2025/10/08/python_314_released_with_cautious/); [free-threading compatibility tracker](https://py-free-threading.github.io/tracking); [Python free-threading HOWTO](https://docs.python.org/id/3.14/howto/free-threading-python.html)
- [PEP 751: pylock.toml](https://peps.python.org/pep-0751/); [community adoption of pylock.toml](https://discuss.python.org/t/community-adoption-of-pylock-toml-pep-751/89778)
- [jaxtyping](https://github.com/patrick-kidger/jaxtyping); [Pyrefly: tensor shapes in the type system (June 2026)](https://pyrefly.org/blog/tensor-shapes-in-the-type-system/)
- [torch.compile FAQ (graph breaks)](https://docs.pytorch.org/docs/main/user_guide/torch_compiler/torch.compiler_faq.html); [torch.export](https://docs.pytorch.org/docs/main/user_guide/torch_compiler/export.html); [forum thread on AOT compile and graph breaks](https://discuss.pytorch.org/t/why-there-is-no-pytorch-aot-graph-tracer-for-both-graph-operations-and-bytecode/225591)
- [PyTorch reproducibility note](https://docs.pytorch.org/docs/stable/notes/randomness.html); [JAX pseudorandom numbers](https://docs.jax.dev/en/latest/random-numbers.html); [JAX PRNG design](https://jax.readthedocs.io/en/latest/jep/263-prng.html)
- [marimo: notebooks as dataflow graphs](https://marimo.io/blog/dataflow); [Thoughtworks radar on marimo](https://www.thoughtworks.com/radar/tools/marimo)
- [Polars vs pandas (Databricks)](https://www.databricks.com/blog/polars-vs-pandas); [Polars vs pandas in 2026 (Kanaries)](https://docs.kanaries.net/articles/polars-vs-pandas)

**Challengers and research languages**
- [Calling Python from Mojo](https://docs.modular.com/mojo/manual/python/python-from-mojo); [calling Mojo from Python](https://docs.modular.com/mojo/manual/python/mojo-from-python); Mojo 1.0 sources are in PLAN.md
- [Enzyme.jl](https://enzyme.mit.edu/julia/stable/); [Zygote vs JAX gradient thread](https://discourse.julialang.org/t/zygote-gradient-is-54000-times-slower-than-jax-gradient/125396); [Wired article discussion](https://discourse.julialang.org/t/wired-python-is-so-slow-can-julia-solve-the-two-language-problem/138165)
- [Swift for TensorFlow (archived)](https://github.com/tensorflow/swift); [InfoWorld on the shutdown](https://www.infoworld.com/article/3608151/swift-for-tensorflow-project-shuts-down.html); [S4TF paper](https://arxiv.org/abs/2102.13243); [Differentiable Swift](https://github.com/apple/swift/blob/main/docs/DifferentiableProgramming.md); [status update](https://forums.swift.org/t/status-update-on-the-differentiable-swift-language-feature/79805)
- [Dex: getting to the point (typed indices)](https://arxiv.org/abs/2104.05372); [Hasktorch typed tensors](https://hasktorch.github.io/tutorial/07-typed-tensors.html)

**Interop**
- [PyO3 free-threading guide](https://pyo3.rs/main/free-threading); [nanobind free-threaded Python](https://nanobind.readthedocs.io/en/latest/free_threaded.html)

**AI-written code**
- [MultiPL-E](https://arxiv.org/abs/2208.08227); [MultiPL-T](https://arxiv.org/abs/2308.09895); [no-resource languages (2026)](https://arxiv.org/abs/2606.16827); [survey of low-resource code generation](https://arxiv.org/abs/2410.03981)
- [Token cost of coding agents across languages (2026)](https://arxiv.org/abs/2607.22807); [SimPy: grammar for AI coders](https://arxiv.org/abs/2404.16333); [formatting and token cost](https://arxiv.org/abs/2508.13666); [Tokka-Bench](https://arxiv.org/abs/2610.08794)
- [Type-error detail and agent repair (2026)](https://arxiv.org/abs/2606.01522); [LLM agents with a compiler](https://arxiv.org/abs/2601.12146); [LLM-enhanced error messages for novices](https://arxiv.org/abs/2409.18661)
- [XGrammar](https://arxiv.org/abs/2411.15100); [XGrammar-2](https://arxiv.org/abs/2601.04426); [Type-constrained code generation](https://arxiv.org/abs/2504.09246); [TyFlow](https://arxiv.org/abs/2510.10216)
- [MCP specification 2025-11-25](https://modelcontextprotocol.io/specification/2025-11-25); [Agent Skills specification](https://agentskills.io/specification); [LSP 3.18 specification](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.18/specification)
- [AI agent sandboxing guide (2026)](https://manveerc.substack.com/p/ai-agent-sandboxing-guide); [How to sandbox AI agents (Northflank)](https://northflank.com/blog/how-to-sandbox-ai-agents)

**Drics's own evidence**: [bench/RESULTS.md](../../bench/RESULTS.md), [docs/gates/G0.md](../gates/G0.md), and
the token proxy measurements in RFC 0007, section 5 (lexical proxy; no tokenizer was available offline).
