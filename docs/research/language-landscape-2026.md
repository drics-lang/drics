# Language landscape for LLM-written code (December 22, 2026)

## 1. Purpose and method

This file collects **published** evidence on how well LLMs write 14 languages, how many tokens they
cost, how big their ecosystems are, how fast they run and what safety and verification they offer.
The languages are Go, Rust, Python, TypeScript, Java, Kotlin, Swift and C#, plus six
verification-oriented or agent-first languages: Rattle, Truss, Vera, Aver, Vow and Sigil. None of them
was installed or run for this file.

- **Date:** everything was gathered on **2026-12-22** with web search, page fetches, and the public
  GitHub, crates.io, NuGet, Maven Central search, npm replicate and ecosyste.ms APIs. "Accessed
  2026-12-22" applies to every URL unless another date is given.
- **Numbers** carry their source and the date of publication (or of the run, or of access).
- **(inference)** marks my own judgement. Everything else is a fact from the linked source.
- **Benchmark caveat:** each benchmark uses different models, tasks, harnesses and dates. You cannot
  compare numbers *across* benchmarks. Within one benchmark, per-language gaps are often only a few
  problems wide.
- **Not reached:** the per-language figures that MultiPL-E, Aider polyglot and the AutoCodeBench
  leaderboard publish only as images (see section 3). Pages that refused automated fetches (mlq.ai,
  docs.ros.org) are not used as sources.

## 2. Summary table

Registry counts are from each registry's own API or page on 2026-12-22, except Go and Swift (third
party; see section 5.1). The benchmark headline is the most relevant published per-language number. The
benchmarks differ, so the headlines cannot be compared across rows.

| Language | Performance class | Main registry, packages (date) | Strongest areas (inference) | LLM benchmark headline |
|---|---|---|---|---|
| Go | native AOT with GC | proxy.golang.org, ~2.71M module paths (ecosyste.ms, 2026-12-22) | backend, cloud, CLI | SWE-bench Multilingual 30.95% (Claude 3.7 Sonnet, May 2025); AutoCodeBench Opus 4 37.2% |
| Rust | native AOT, no GC | crates.io, 419,921 crates (crates.io API, 2026-12-22) | systems, CLI, embedded, Wasm | SWE-bench Multilingual **58.14%, highest** (May 2025); AutoCodeBench Opus 4 38.7% |
| Python | interpreter (CPython; JIT experimental) | PyPI, 976,776 projects (pypi.org, 2026-12-22) | AI/ML, scripting, backend | Cheapest in tokens for all 5 models in Wu et al. (Jul–Oct 2026); MultiPL-E 92.7 (Qwen2.5-Coder-32B-Instruct) |
| TypeScript | transpiled to JS, then JIT (V8 and others) | npm, 4,759,789 documents (npm replicate API, 2026-12-22) | web frontend, backend, tooling | VeraBench 99.7% average over 9 models (2026); AutoCodeBench Opus 4 47.2% |
| Java | JIT VM (HotSpot); AOT with GraalVM Native Image | Maven Central, 661,801 group:artifact (search.maven.org, 2026-12-22) | enterprise backend, Android (legacy) | SWE-bench Multilingual 53.49% (May 2025); Multi-SWE-bench best 23.44% |
| Kotlin | JIT VM (JVM); native (Kotlin/Native); JS and Wasm | Maven Central (shared with Java) | Android, backend, multiplatform | AutoCodeBench Opus 4 72.5% (Aug 2025) |
| Swift | native AOT (LLVM), reference counting | Swift Package Index, 12,884 packages (SPI, 2026-12-22) | Apple platforms, mobile | AutoCodeBench Opus 4 50.0%, o3-high 59.0% (Aug 2025) |
| C# | JIT VM (CLR); AOT with NativeAOT | NuGet, 525,886 listed packages (NuGet search API, 2026-12-22) | enterprise backend, games (Unity), desktop | AutoCodeBench Opus 4 74.9%, DeepSeek-R1 75.4% (Aug 2025) |
| Rattle | native AOT, x86-64 Linux only, verified backend | none | verified systems code (research) | none from Anthropic; one unreviewed community run (Dec 19, 2026) |
| Truss | native (own backend) | own package model, prototype | verified packages (prototype) | none published |
| Vera | WebAssembly (wasmtime) | PyPI `veralang` 0.2.11 (compiler only) | contract-checked functions | VeraBench 98.7% average over 9 models (2026) |
| Aver | bytecode VM, Rust codegen, wasm-gc | `cargo install` | auditable effectful code | VeraBench 92.4% average over 5 models (2026) |
| Vow | native (Cranelift) | none | contract-verified functions | 40-task benchmark, **no results published** |
| Sigil (inerte) | transpiled to TypeScript (Node.js) | npm as transport | canonical generated code | 21.1% fewer tokens than TypeScript (own corpus) |

## 3. Benchmarks

### 3.1 MultiPL-E

**What it measures:** HumanEval and MBPP translated into 18+ languages, one function per problem,
pass@k against unit tests ([paper, arXiv 2208.08227, 2022](https://arxiv.org/abs/2208.08227)). The
original paper reports results only as a figure (Figure 6). The text says Codex "performs best on
JavaScript and equally well on C++, Scala, and TypeScript" (as summarized from the
[paper](https://arxiv.org/pdf/2208.08227)).

**A recent table with text numbers:** Qwen2.5-Coder technical report, Table 17, "instruct format
MultiPL-E", pass@1 % ([arXiv 2409.12186](https://arxiv.org/html/2409.12186), 2024):

| Model | Python | Java | C++ | C# | TS | JS | PHP | Bash | Avg |
|---|---|---|---|---|---|---|---|---|---|
| DS-Coder-V2-Instruct | 90.2 | 82.3 | 84.8 | 82.3 | 83.0 | 84.5 | 79.5 | 52.5 | 79.9 |
| Qwen2.5-Coder-32B-Instruct | 92.7 | 80.4 | 79.5 | 82.9 | 86.8 | 85.7 | 78.9 | 48.1 | 79.4 |
| GPT-4o-2024-08-06 | 90.9 | 83.5 | 76.4 | 81.0 | 83.6 | 90.1 | 78.9 | 48.1 | 79.1 |

Go, Rust, Swift and Kotlin are not in that table. **(inference)** MultiPL-E is saturated for frontier
models and no longer separates languages. I found no 2026 MultiPL-E table with text numbers for
frontier models. One may be in the appendix of [UltraData-Code, arXiv 2610.23960](https://arxiv.org/pdf/2610.23960),
but I did not read it.

### 3.2 HumanEval-X

**What it measures:** 164 HumanEval problems written by hand in **5 languages**: Python, C++, Java,
JavaScript and Go, for 820 samples ([dataset card](https://huggingface.co/datasets/THUDM/humaneval-x);
[CodeGeeX paper, arXiv 2303.17568](https://arxiv.org/abs/2303.17568), Mar 2023, revised Jul 2024). The
abstract gives no per-language numbers. Rust, TypeScript, Kotlin, Swift and C# are not covered.
**(inference)** Outdated for comparing 2026 models.

### 3.3 Aider polyglot

**What it measures:** 225 hard Exercism exercises in **C++, Go, Java, JavaScript, Python and Rust**,
with code editing done through Aider ([leaderboard](https://aider.chat/docs/leaderboards/)). The
leaderboard reports one overall score per model, with no per-language breakdown. It was **last updated
November 20, 2025**, so it has no 2026 models. Top entries: gpt-5 (high) **88.0%** ($29.08),
gpt-5 (medium) 86.7%, o3-pro (high) 84.9%, gemini-2.5-pro-preview-06-05 83.1%, gpt-5 (low) 81.3%. Some
aggregators copy these numbers ([Epoch AI](https://epoch.ai/benchmarks/aider-polyglot),
[steel.dev, "updated 2026-06-08"](https://leaderboard.steel.dev/leaderboards/aider.md)).
**(inference)** It is not useful for per-language claims, and it is stale.

### 3.4 SWE-bench Multilingual

**What it measures:** 300 real GitHub issues across 9 languages, resolved by an agent in the real
repository ([swebench.com/multilingual](https://www.swebench.com/multilingual.html), released May 2025).
Tasks per group: C/C++ 42, Go 42, JS/TS 43, Ruby 44, PHP 43, Java 43, Rust 43. Baseline: SWE-agent with
Claude 3.7 Sonnet and a $2.50 cost limit resolved **42.67%** (63% on SWE-bench Verified). The
per-language resolve rates come from the page's Appendix B:

| Rust | Java | PHP | Ruby | JS/TS | Go | C/C++ |
|---|---|---|---|---|---|---|
| **58.14%** | 53.49% | 48.84% | 43.18% | 34.88% | 30.95% | 28.57% |

These are one model at one date (May 2025), about 43 tasks per language, so one task is about 2.3
points. Python, Kotlin, Swift and C# are not covered. The leaderboard URL
`swebench.com/multilingual-leaderboard.html` returned 404 on 2026-12-22.

### 3.5 Multi-SWE-bench (ByteDance)

**What it measures:** 1,632 issue-resolution tasks: Java 128, TypeScript 224, JavaScript 356, Go 428,
Rust 239, C 128, C++ 129 ([arXiv 2504.02605](https://arxiv.org/html/2504.02605v1), Apr 2025). Best
resolve rate per language (Table 4, all difficulty levels):

| Language | Best % | Model + agent |
|---|---|---|
| Java | 23.44 | Claude-3.7-Sonnet + MSWE-agent |
| Rust | 15.90 | Claude-3.7-Sonnet + MopenHands |
| C++ | 14.73 | Claude-3.7-Sonnet + MopenHands |
| TypeScript | 11.61 | Claude-3.5-Sonnet + MopenHands |
| C | 8.59 | Claude-3.7-Sonnet + MSWE-agent |
| Go | 7.48 | Claude-3.7-Sonnet + MopenHands |
| JavaScript | 5.06 | OpenAI-o1 + MagentLess |

Both SWE benchmarks put **Rust and Java above Go and JS/TS** for 2025 models. **(inference)** The
ordering may reflect repository and issue selection as much as the language.

### 3.6 AutoCodeBench (Tencent Hunyuan)

**What it measures:** 3,920 generated problems spread evenly over 20 languages (about 196 each),
pass@1 ([arXiv 2508.09101](https://arxiv.org/html/2508.09101v1), Aug 2025; ICLR 2026). A v2 leaderboard
exists ([autocodebench.github.io](https://autocodebench.github.io/leaderboard.html)), but only as images.
A filename suggests 2026-02-17 (inference). Paper Table 4, reasoning mode, pass@1 %. The values come from
the HTML text, and column alignment was not checked against the PDF:

| Model | Python | Go | Rust | TS | Java | Kotlin | Swift | C# |
|---|---|---|---|---|---|---|---|---|
| Claude Opus 4 (20250514) | 40.3 | 37.2 | 38.7 | 47.2 | 55.9 | 72.5 | 50.0 | 74.9 |
| o3-high (20250416) | 40.8 | 22.0 | 42.2 | 47.2 | 53.2 | 72.0 | 59.0 | 68.3 |
| Gemini 2.5 Pro | 40.3 | 37.2 | 24.6 | 41.7 | 53.2 | 72.0 | 49.5 | 70.9 |
| DeepSeek-R1-0528 | 38.8 | 38.7 | 37.2 | 41.2 | 52.7 | 70.0 | 55.0 | 75.4 |

AutoCodeBench-Lite (Table 5), Claude Opus 4: Python 56.9, Go 53.3, Rust 67.5, TS 75.8, Java 64.8,
Kotlin 71.4, Swift 54.7, C# 82.5. **(inference)** The problems were generated per language and are not
the same task translated, so these numbers measure each language's problem set as much as the
language. Python scoring lowest does not mean Python is the hardest language for models.

### 3.7 VeraBench (Vera's own benchmark)

**What it measures:** 60 problems in 5 tiers, pass@1, one run per model, Vera v0.1.8, with SKILL.md in
context ([github.com/aallan/vera-bench](https://github.com/aallan/vera-bench), 2026; last pushed
2026-09-22 per the GitHub API). The cross-language headline uses tiers 1–4.

| Model | Vera | Vera NL | Python | TypeScript |
|---|---|---|---|---|
| Claude Fable 5 | 100% | 97% | 97% | 97% |
| GPT-5.6 Sol (pro) | 100% | 90% | 95% | 100% |
| Claude Opus 5 | 100% | 95% | 95% | 100% |
| Claude Opus 4.8 | 93% | 93% | 98% | 100% |
| GPT-5.6 Sol | 98% | 92% | 95% | 100% |
| Kimi K3 | 100% | 92% | 100% | 100% |
| Claude Sonnet 5 | 97% | 87% | 98% | 100% |
| GPT-5.6 Terra | 100% | 92% | 95% | 100% |
| Kimi K2.6 | 100% | 93% | 97% | 100% |

Averages: Vera 98.7%, Python 96.7%, TypeScript 99.7%. On an unnamed five-model subset: Vera 98.2%,
AILANG 96.8%, **Aver 92.4%**, Python 97.0%. 6 of 539 compiled Vera programs passed their contracts but
were wrong (1.1%). The author's caveats: one problem is worth 1.7 points; TypeScript is at 100% for 8 of
9 models, so the benchmark is saturated; the Python gap may partly be a grader artifact (issue #121);
there were four refusals (Python and TypeScript, Fable 5 and Opus 5).

### 3.8 Newer agentic, multi-language studies (2026)

- **Wu, Anderson, Guha, "The Best Programming Language for Tokenmaxxing"** ([arXiv 2607.22807](https://arxiv.org/abs/2607.22807),
  v1 2026-07-24, v2 2026-10-21; [HTML](https://arxiv.org/html/2607.22807)). Coding agents with five
  models (Qwen3.6-35B-A3B, Gemma-4-26B-A4B, GLM-5.2, GPT-5.5, Claude-Sonnet-4.6) work in Python, Java,
  Rust and OCaml, with difficulty controlled. "Ever solved" rates (Table 17), for example: GPT-5.5
  Python 100%, Java 99%, Rust 98%, OCaml 97%; Sonnet 4.6 Python 92%, Java 96%, Rust 96%, OCaml 95%.
  Token results are in section 4. The abstract also says agents "repeatedly produce noncompiling
  solutions in unfamiliar languages" and "sidestep unfamiliar target languages by prototyping in Python".
- **Akita, "Are There Better Languages for Programming with LLMs?"** ([blog, 2026-10-11](https://akitaonrails.com/en/2026/10/11/are-there-better-languages-for-programming-with-llms/)).
  One ledger-engine task in 7 languages (Rust, Haskell, C#, Kotlin, TypeScript, Python, Ruby), 4 models
  (Kimi K3, GLM 5.3, Claude Opus 5.5, gpt-6 Sol), 112 attempts. Sol solved 28/28 and Opus 25/25 of the
  eligible attempts. Per language, correctness ranged from 1/4 to 4/4 "with no pattern across models". The
  author's conclusion: no language is better; the model matters more than the language. It is a blog,
  not peer-reviewed.
- **Kian-hdr agentic-coding-language-benchmark** ([GitHub](https://github.com/Kian-hdr/agentic-coding-language-benchmark),
  runs on 2026-10-26/27, plus a Rattle cohort on 2026-12-19). One agent (Codex, alias `gpt-6.1-sol`),
  languages TypeScript, Python, Go, Rust, Swift, Kotlin, MoonBit, BAML and Zerolang. All but Zerolang
  passed 221/221 final functional cases. Peak RSS, for example: Rust 2.2–2.6 MiB, Go 5.5–12.1 MiB,
  Kotlin/JVM 184–313 MiB. The author says it is "not a peer-reviewed study ... or universal language
  leaderboard". The Rattle cohort ran on a community Apple Silicon port and is covered in section 7.1.
- **Not read in full:** Multi-LCB ([ICLR 2026](https://proceedings.iclr.cc/paper_files/paper/2026/file/95afdae06ae8d4ef6f82406ca5b4972d-Paper-Conference.pdf);
  per a search snippet, it covers C#, Rust, Go and Kotlin but not Swift) and
  [Multi-SWT-Bench, arXiv 2609.34752](https://arxiv.org/pdf/2609.34752) (test generation). I did not
  verify their numbers, so none are given here.

**Headline across the benchmarks (inference):** with 2026 frontier models, every mainstream language
here is near the ceiling on function-level benchmarks (VeraBench, MultiPL-E). On repository-level
benchmarks, no single ordering holds across studies: Rust and Java led the 2025 SWE benchmarks, while
Go and JS/TS trailed. The 2026 agentic studies find the model matters more than the language. The
difference that does show up consistently is **token cost** (section 4).

## 4. Token efficiency

- **Agentic output tokens, relative to Python** (Wu et al., [arXiv 2607.22807](https://arxiv.org/html/2607.22807),
  Oct 2026; mixed-effects estimates controlled for difficulty; Tables 2 and 5): **Python is cheapest for
  all five models.**

  | Model | Java | Rust | OCaml |
  |---|---|---|---|
  | GPT-5.5 | 1.30× | 1.36× | 1.30× |
  | Claude-Sonnet-4.6 | 1.18× | 1.16× | 1.28× |
  | GLM-5.2 | 1.34× | 1.57× | 1.54× |
  | Qwen3.6-35B-A3B | 1.21× | 1.20× | 1.69× |
  | Gemma-4-26B-A4B | 0.85× (n.s.) | 1.07× (n.s.) | 1.44× |

- **Tokens per equivalent snippet** (Alderson, [blog, 2026-01-08](https://martinalderson.com/posts/which-programming-languages-are-most-token-efficient/)).
  RosettaCode tasks solved in all 19 compared languages, counted with the GPT-4 tokenizer port. There
  was a **2.6× gap** between C (least efficient) and Clojure (most efficient, about 109 tokens on
  average). Dynamic languages and type-inferred languages (Haskell, F#) were efficient; JavaScript was
  the most verbose of the dynamic languages. TypeScript was excluded for lack of tasks. Per-language
  figures are only in an image, so none are quoted for Go, Rust, Java, Kotlin, Swift or C#.
- **Whole-task agent tokens** (Akita, [2026-10-11](https://akitaonrails.com/en/2026/10/11/are-there-better-languages-for-programming-with-llms/)),
  Sol medians over 4 attempts: Python 138.2k, TypeScript 147.5k, Kotlin 170.6k, C# 171.6k, Haskell 184.7k,
  Ruby 185.6k, Rust 188.1k. On Opus 5.5, C# was cheapest (about 94k) and Ruby the most expensive (about
  205k). Fewer lines did not mean fewer tokens.
- **Sigil (inerte) vs TypeScript:** 21.1% fewer tokens overall on its own corpus (17.0% on
  algorithms) ([site](https://inerte.github.io/sigil/); as recorded in [competitors.md](competitors.md)).
  It has no correctness data.
- **Not found:** any published token comparison for Swift, Go or Kotlin under a frontier tokenizer, or
  for Rattle, Truss, Vera, Aver or Vow.

**(inference)** Snippet length (Alderson) and agent spend (Wu, Akita) disagree. Agents spend most of
their tokens on reasoning, retries and tests, not on the final code, so the cost of an agent run is
dominated by how many attempts it takes. That matches the project's own result that a tersely
specified language can still cost 2.5–3× Python
([PLAN-TO-RANK-1.md section 5](PLAN-TO-RANK-1.md)).

## 5. Ecosystems

### 5.1 Registry sizes (all accessed 2026-12-22)

| Registry | Count | Source | Notes |
|---|---|---|---|
| npm (JS/TS) | 4,759,789 documents | [replicate.npmjs.com](https://replicate.npmjs.com/) `doc_count` | includes deprecated and security placeholders (inference); ecosyste.ms: 6,256,025 ([API](https://packages.ecosyste.ms/api/v1/registries)); Sonatype: 5.59M components, 7.97T downloads in 2025 ([SSCR 2026](https://www.sonatype.com/state-of-the-software-supply-chain/2026/software-infrastructure-growth)) |
| Go modules | ~2,709,446 module paths | [ecosyste.ms](https://packages.ecosyste.ms/api/v1/registries) (proxy.golang.org) | counts every module path the proxy has seen, including forks (inference); pkg.go.dev publishes no total |
| PyPI | 976,776 projects | [pypi.org](https://pypi.org/) | 10.6M releases; Sonatype: 821.3k components, 805B downloads in 2025 |
| Maven Central (Java, Kotlin, Scala) | 661,801 group:artifact | [search.maven.org API](https://search.maven.org/solrsearch/select?q=*:*&rows=0&wt=json) | Sonatype: 808.6k components, 24.95M releases, 839B downloads in 2025; ecosyste.ms: 778,068 |
| NuGet (C#) | 525,886 listed packages | [NuGet search API](https://api-v2v3search-0.nuget.org/query?q=&take=0) `totalHits` | Sonatype: 760.1k components (includes unlisted, inference); ecosyste.ms: 905,362 |
| crates.io (Rust) | 419,921 crates | [crates.io API summary](https://crates.io/api/v1/summary) | 650.6B downloads all time |
| Swift Package Index | 12,884 packages | [swiftpackageindex.com](https://swiftpackageindex.com/) | an index of Git repositories, not a registry; ecosyste.ms: 15,143; CocoaPods 102,426 (ecosyste.ms) |

Counting methods differ (projects, components, module paths, listed packages). **(inference)** Order of
magnitude: npm and Go are in the millions; PyPI, Maven, NuGet and crates.io in the hundreds of
thousands; Swift's package index in the tens of thousands. Rattle, Truss, Vera, Aver, Vow and Sigil
have no public registry with third-party packages (section 7).

### 5.2 Maturity by area (inference, with supporting links)

"Strong" means a dominant, production framework exists; "usable" means production use with gaps;
"weak" means a community effort or niche.

| Area | Go | Rust | Python | TypeScript | Java | Kotlin | Swift | C# |
|---|---|---|---|---|---|---|---|---|
| Web frontend | weak | usable via Wasm ([Leptos](https://leptos.dev/)) | weak | **strong** ([React](https://react.dev/)) | weak | usable (Kotlin/JS, Wasm) | weak | usable ([Blazor](https://dotnet.microsoft.com/en-us/apps/aspnet/web-apps/blazor)) |
| Backend | **strong** | strong | strong | strong | **strong** ([Spring Boot](https://spring.io/projects/spring-boot)) | strong ([Ktor](https://ktor.io/), Spring) | usable ([Vapor](https://vapor.codes/)) | strong |
| Mobile | weak | weak | weak | usable (React Native) | usable (Android) | **strong** ([Android Kotlin-first](https://developer.android.com/kotlin/first), [KMP](https://www.kotlinlang.org/docs/multiplatform.html)) | **strong** (iOS) | usable ([.NET MAUI](https://learn.microsoft.com/en-us/dotnet/maui/what-is-maui)) |
| IoT / embedded | usable ([TinyGo](https://tinygo.org/)) | strong ([Embassy](https://embassy.dev/)) | usable ([MicroPython](https://micropython.org/)) | weak | weak | weak | early ([Embedded Swift](https://www.swift.org/get-started/embedded/)) | weak ([nanoFramework](https://nanoframework.net/)) |
| Robotics (ROS 2) | weak | community ([ros2_rust](https://github.com/ros2-rust/ros2_rust)) | **core** ([rclpy](https://github.com/ros2/rclpy)) | weak | community ([ros2_java](https://github.com/ros2-java/ros2_java)) | weak | weak | weak |
| AI / ML | weak | usable (inference) | **dominant** ([PyTorch](https://pytorch.org/)) | usable (SDKs, inference) | usable | weak | usable (Apple ML) | usable |
| Systems | usable (GC) | **strong** ([Rust for Linux](https://rust-for-linux.com/)) | weak | weak | weak | weak | usable | weak |

C++ remains the core ROS 2 language ([rclcpp](https://github.com/ros2/rclcpp)). For more detail by area,
see [backend-web-mobile.md](backend-web-mobile.md), [iot-robotics-systems.md](iot-robotics-systems.md),
[ai-ml-tooling.md](ai-ml-tooling.md) and [dotnet.md](dotnet.md).

## 6. The eight mainstream languages

Performance classes are from the official documentation linked in each section. The verification tools
are listed with links to their repositories or sites, all reachable on 2026-12-22.

### Go
- **Performance:** compiled ahead of time to native code, with a concurrent garbage collector
  ([GC guide](https://go.dev/doc/gc-guide)).
- **Safety:** memory-safe except through `unsafe` ([pkg unsafe](https://pkg.go.dev/unsafe)). Data races
  are possible and found at run time by the race detector ([docs](https://go.dev/doc/articles/race_detector)).
  `nil` is in the type system. Generics since 1.18 ([blog](https://go.dev/blog/go1.18)).
- **Verification:** [Gobra](https://github.com/viperproject/gobra) (Viper-based contracts). Dafny can
  compile to Go ([dafny.org](https://dafny.org/)).
- **LLM numbers:** SWE-bench Multilingual 30.95%; Multi-SWE-bench best 7.48%; AutoCodeBench Opus 4 37.2%
  (section 3). It is also in Aider polyglot and HumanEval-X, without per-language numbers in text.
- **Registry:** ~2.71M module paths (ecosyste.ms, 2026-12-22).

### Rust
- **Performance:** native AOT via LLVM, no GC.
- **Safety:** ownership and borrowing give memory and data-race safety in safe code; `unsafe` is
  explicit ([Rustonomicon](https://doc.rust-lang.org/nomicon/meet-safe-and-unsafe.html)). No null;
  `Option`/`Result`.
- **Verification (richest ecosystem of the eight):** [Kani](https://github.com/model-checking/kani)
  (bounded model checking), [Verus](https://github.com/verus-lang/verus) (SMT, Dafny-like proofs),
  [Prusti](https://github.com/viperproject/prusti-dev), [Creusot](https://github.com/creusot-rs/creusot),
  [Flux](https://github.com/flux-rs/flux) (refinement types), and the
  [verify-rust-std](https://model-checking.github.io/verify-rust-std/) challenge to verify the standard
  library.
- **LLM numbers:** SWE-bench Multilingual **58.14% (highest)**; Multi-SWE-bench 15.90%; AutoCodeBench Opus
  4 38.7%; agent tokens 1.07–1.57× Python (Wu et al.); the most tokens and the most lines in Akita's task
  (188.1k on Sol).
- **Registry:** 419,921 crates.

### Python
- **Performance:** interpreter (CPython). Free-threaded builds exist
  ([PEP 703](https://peps.python.org/pep-0703/), [how-to](https://docs.python.org/3/howto/free-threading-python.html)),
  and 3.13 added an experimental JIT ([What's new 3.13](https://docs.python.org/3/whatsnew/3.13.html)).
- **Safety:** memory-safe, dynamically typed; optional static checking with
  [mypy](https://mypy-lang.org/) and [Pyright](https://github.com/microsoft/pyright). `None` is not
  checked unless a type checker is used.
- **Verification:** [Nagini](https://github.com/marcoeilers/nagini) (Viper) and
  [CrossHair](https://github.com/pschanely/CrossHair) (SMT-based contract checking). Dafny compiles to
  Python.
- **LLM numbers:** **cheapest in agent tokens for all five models** (Wu et al. 2026); MultiPL-E 90–93
  (2024 table); VeraBench 96.7% average (9 models). It is not in SWE-bench Multilingual (which excludes
  Python by design).
- **Registry:** 976,776 projects.

### TypeScript
- **Performance:** type-checked, then emitted as JavaScript and run on JIT engines. Node.js can now run
  `.ts` by stripping types ([Node docs](https://nodejs.org/en/learn/typescript/run-natively)). The
  compiler is being ported to Go for speed ([announcement](https://devblogs.microsoft.com/typescript/typescript-native-port/),
  [typescript-go](https://github.com/microsoft/typescript-go)).
- **Safety:** JS memory safety; structural static types that are unsound by design; null safety with
  `strictNullChecks` ([tsconfig strict](https://www.typescriptlang.org/tsconfig/#strict)). There is no
  mainstream verifier. Dafny compiles to JavaScript.
- **LLM numbers:** VeraBench **99.7%** (100% for 8 of 9 models); MultiPL-E 83–87 (2024); Multi-SWE-bench
  11.61%; AutoCodeBench Opus 4 47.2%; Akita (Sol): fastest, 147.5k tokens.
- **Registry:** npm 4,759,789 documents.

### Java
- **Performance:** JIT VM (HotSpot). AOT with [GraalVM Native Image](https://www.graalvm.org/latest/reference-manual/native-image/).
  Virtual threads ([JEP 444](https://openjdk.org/jeps/444)).
- **Safety:** memory-safe, statically typed; `null` is not tracked by the type system.
- **Verification:** [OpenJML](https://www.openjml.org/) (JML contracts) and
  [KeY](https://www.key-project.org/). Dafny compiles to Java.
- **LLM numbers:** SWE-bench Multilingual 53.49%; **Multi-SWE-bench best language, 23.44%**; MultiPL-E
  80–84 (2024); AutoCodeBench Opus 4 55.9%; agent tokens 1.18–1.34× Python (Wu et al.).
- **Registry:** Maven Central, 661,801 artifacts.

### Kotlin
- **Performance:** JVM bytecode (JIT); [Kotlin/Native](https://kotlinlang.org/docs/native-overview.html)
  (LLVM AOT); JS and Wasm targets. Kotlin 2.0 brought the K2 compiler
  ([what's new](https://kotlinlang.org/docs/whatsnew20.html)).
- **Safety:** null safety in the type system ([docs](https://kotlinlang.org/docs/null-safety.html));
  experimental contracts that tell the compiler facts about functions, such as smart casts
  ([what's new 1.3](https://kotlinlang.org/docs/whatsnew13.html)). No dedicated verifier found.
- **LLM numbers:** AutoCodeBench Opus 4 72.5%, o3-high 72.0%; Akita (Sol): 170.6k tokens, the fewest
  lines (about 210). Not in either SWE benchmark.
- **Registry:** Maven Central (shared).

### Swift
- **Performance:** native AOT (LLVM), automatic reference counting.
- **Safety:** memory-safe by default
  ([memory safety](https://docs.swift.org/swift-book/documentation/the-swift-programming-language/memorysafety/));
  optionals; Swift 6 language mode checks data-race safety at compile time
  ([Swift 6 announcement](https://www.swift.org/blog/announcing-swift-6/),
  [concurrency](https://www.swift.org/documentation/concurrency/)).
- **Verification:** no mainstream verifier found (searched for Swift + Kani/Dafny/Verus-style tools).
- **LLM numbers:** AutoCodeBench Opus 4 50.0%, o3-high 59.0%; all 221/221 in the Kian-hdr run. Not in
  SWE-bench Multilingual, Multi-SWE-bench, Aider polyglot or HumanEval-X.
- **Registry:** Swift Package Index, 12,884 packages.

### C#
- **Performance:** JIT VM (CLR); AOT with [NativeAOT](https://learn.microsoft.com/en-us/dotnet/core/deploying/native-aot/).
- **Safety:** managed memory safety; `unsafe` blocks ([docs](https://learn.microsoft.com/en-us/dotnet/csharp/language-reference/unsafe-code));
  nullable reference types reported as warnings ([docs](https://learn.microsoft.com/en-us/dotnet/csharp/nullable-references)).
- **Verification:** Dafny compiles to C# (its original target, [dafny.org](https://dafny.org/)). The
  Code Contracts history is in [dotnet.md](dotnet.md).
- **LLM numbers:** **AutoCodeBench best of the eight** (Opus 4 74.9%, DeepSeek-R1 75.4%, Lite 82.5%);
  MultiPL-E 81–83 (2024); Akita: cheapest language on Opus 5.5 (about 94k tokens).
- **Registry:** NuGet, 525,886 listed packages.

## 7. New verification-oriented and agent-first languages

GitHub data comes from `api.github.com/repos/...`, accessed 2026-12-22.

| Project | Repo | Created | Stars | Latest version | Verification | LLM numbers |
|---|---|---|---|---|---|---|
| Rattle | [anthropics/rattle](https://github.com/anthropics/rattle) | 2026-12-17 | **30,886** | single "Initial release" commit, 2026-12-17 | dependent types (AnTT), proofs down to x86 bytes | none from Anthropic |
| Truss | [finiteloop/truss](https://github.com/finiteloop/truss) | 2026-11-30 | 945 | no release; package tags such as `truss/text/utf8-string@1.0.0` | own prover, certificates | none |
| Vera | [aallan/vera](https://github.com/aallan/vera) | 2026-02-22 | 431 | v0.2.11 (2026-12-10); PyPI `veralang` 0.2.11 | Z3, tiered | VeraBench, 9 models |
| Aver | [jasisz/aver](https://github.com/jasisz/aver) | 2026-02-24 | 79 | v0.40.0 (2026-12-22) | finite-domain laws, Lean export | VeraBench 92.4% (5 models) |
| Vow | [vow-lang/vow](https://github.com/vow-lang/vow) | 2026-02-25 | 10 | v0.11.0 (2026-10-11) | ESBMC bounded model checking | benchmark, no results |
| Sigil (inerte) | [inerte/sigil](https://github.com/inerte/sigil) | 2026-02-24 | 4 | — (last push 2026-08-16) | Z3 refinements and contracts | tokens only |
| Sigil (boldfield) | [boldfield/sigil](https://github.com/boldfield/sigil) | 2026-04-22 | 0 | — (last push 2026-08-07) | none | none |
| Veris | [CloudWide851/veris](https://github.com/CloudWide851/veris) | — | 3 | 0.1.2 | `expect`/`guard`, no solver named | none |

### 7.1 Rattle (Anthropic): **verified**

The claim "Anthropic's formally verified language, released December 17, 2026" is **confirmed by a
primary source**:

- **Publisher:** the repository is in the `anthropics` GitHub organization, "Copyright 2026 Anthropic
  PBC", Apache-2.0 ([repo](https://github.com/anthropics/rattle)). The GitHub API gives
  `created_at 2026-12-17T15:10:54Z` and one commit, "Initial release", dated 2026-12-17T18:59:25Z. It
  had 30,886 stars and 2,529 forks on 2026-12-22. Some press gives December 18 or 19 instead
  ([i10x.ai, 2026-12-19](https://i10x.ai/news/anthropic-rattle-verified-programming-language-three-parser-bugs)).
  The commit timestamp settles it as December 17 (UTC). I found **no anthropic.com announcement post**;
  the README is the primary source, and press quotes it
  ([The New Stack](https://thenewstack.io/anthropic-rattle-verified-language/),
  [HackerNoon](https://hackernoon.com/rattle-vs-rust-anthropics-new-programming-language-proves-code-correct-down-to-the-x86-bytes)).
- **What it is (README):** "Rust-like, dependently-typed". Functions carry `requires`/`ensures`
  contracts written in **AnTT**, Anthropic's own dependent type theory and proof assistant. The goal is
  "end-to-end verification of general-purpose programs, all the way down to their executable's bytes
  running on the target processor". It includes "memory safety by default". The repository also holds
  an x86 processor and Linux process model in Lean and AnTT.
- **Status:** "Research preview. Not maintained and not accepting contributions." "Not security
  audited". "AnTT and Rattle both have known holes ... Please do not use either for production use
  cases." "Rattle makes no guarantees for a program that's built without proofs" (the build can skip
  proofs with an `--unproved` flag, per [cryptobriefing](https://cryptobriefing.com/anthropic-rattle-rust-like-language-ai-verification/)).
- **Trusted base (README):** the front end from source to MIR is trusted, because the surface language
  has no defined semantics yet; AnTT itself is unverified and bootstraps through the Rust toolchain; the
  `rattle` executable statically links AnTT and musl; the x86/Linux model is "tested, not proved"
  against the real ones; C calls take their declared contract as an axiom.
- **Performance class:** native AOT. A "fully verified, self-hosted O3 backend that is competitive with
  LLVM O3"; **x86-64 Linux without glibc only**. Self-reported, "preliminary": the verified zlib
  decompresses "about 1.5x as fast as libdeflate" (42 held-out files on an AMD EPYC 9R45, per
  [i10x.ai](https://i10x.ai/news/anthropic-rattle-verified-programming-language-three-parser-bugs),
  citing The New Stack and The Decoder). A verified ray tracer is "competitive with industry ray
  tracers". The README calls "10x faster debug builds than Rust" and "<100ms" incremental rebuilds
  **goals**, not results.
- **LLM evidence:** **Anthropic publishes no benchmark of models writing Rattle.** The README says the
  design scales "with increasing model intelligence, where smarter models can assist with mechanizing
  the proofs". It ships two Agent Skills and cites a Lean proof of the Generalized Riemann Hypothesis
  made "with Claude" and translated to 1.4 GB of AnTT terms (not peer-reviewed). The only third-party
  run found: the Kian-hdr cohort (2026-12-19, one model, on a community Apple Silicon port, so not the
  official target). It reports Rattle passing "314/316 pilot checks, 221/221 final deep responses",
  "all 14 authorization proof ... checks", seven authoring turns in 18.85 minutes, and 3.0–3.4 MiB peak
  RSS, with "substantially more CPU than the historical Rust worker"
  ([repo](https://github.com/Kian-hdr/agentic-coding-language-benchmark)). It is not peer-reviewed.
- **First external finding:** on 2026-12-19, Modestas Valauskas published three programs that the
  verified parser wrongly rejects (an attribute before a char or string literal in a `match` arm;
  `trait Shown: spec {}`; `impl Copy for "x86-64-v3"`). These are gaps in the grammar specification,
  not broken proofs ([i10x.ai](https://i10x.ai/news/anthropic-rattle-verified-programming-language-three-parser-bugs)).
- **Ecosystem:** none (no package registry, "lacks a full standard library" per
  [cryptobriefing](https://cryptobriefing.com/anthropic-rattle-rust-like-language-ai-verification/)).

### 7.2 Truss
Confirmed ([repo](https://github.com/finiteloop/truss); details in [competitors.md section 1](competitors.md#1-truss)).
The repo was created 2026-11-30, and press dates the announcement to November 30 or early December
([AI Weekly](https://aiweekly.co/alerts/bret-taylor-open-sources-truss-a-programming-language-designed-around-agent),
[zeli.app](https://zeli.app/story/50733838.md)). It has 945 stars. The docs claim "no benchmarks, no
production users and no stability promise". **No LLM results published.** Its native backend and own
prover are described in competitors.md.

### 7.3 Vera
Confirmed. Latest release v0.2.11 (2026-12-10). It compiles to WebAssembly and proves contracts with Z3,
with a run-time fallback. VeraBench numbers are in section 3.7.

### 7.4 Aver
Confirmed. v0.40.0 (2026-12-22), 79 stars. Its VM, Rust and wasm-gc backends and Lean export are
described in competitors.md. VeraBench 92.4% on 5 models.

### 7.5 Vow
Confirmed. v0.11.0 (2026-10-11), 10 stars. Cranelift native code; ESBMC. A 40-task contract
benchmark modelled on Vericoding ([arXiv 2509.22908](https://arxiv.org/abs/2509.22908)), but **no Vow
results published**.

### 7.6 Sigil: name collision
At least three unrelated projects use the name: [inerte/sigil](https://github.com/inerte/sigil) (emits
TypeScript, Z3 refinements, token savings vs TypeScript), [boldfield/sigil](https://github.com/boldfield/sigil)
(Cranelift, algebraic effects, no contracts) and Daemoniorum's `sigil-parser` crate (yanked 1.0.0). See
[competitors.md section 3](competitors.md#3-sigil-two-projects-plus-a-third-with-the-name). None
publishes LLM correctness results. Both agent-first repositories have had no push since August 2026.

### 7.7 Other names to keep apart
- "Veris" is two different projects: [CloudWide851/veris](https://github.com/CloudWide851/veris) (a
  language prototype, Apache-2.0, C++ compiler, 0.1.2, 3 stars) and vighriday/Veris (an MCP
  verification layer, not a language) ([search result](https://dev.to/vighriday/i-built-a-workflow-aware-verification-layer-for-ai-coding-agents-open-source-mcp-native-10df)).
- "Vera" is not "Vero": [Vero (Berkeley RDI)](https://rdi.berkeley.edu/blog/vero) is about agents
  building verified repositories, not a language (from the search snippet only, not read).

**No source found as of 2026-12-22:** none of the six languages is missing. All six exist as described,
with the name-collision caveats for Sigil. What is missing is **LLM-writes-it evidence**. Only Vera
(and Aver, through VeraBench) has published multi-model numbers. Rattle, Truss, Vow and both Sigils
have none. Searches run: "Anthropic Rattle programming language formally verified"; "anthropic.com
Rattle research preview"; "Truss programming language Bret Taylor agents"; "Veris verification-first
programming language AI agents github"; the GitHub API for each repository; and the vera-bench README.

## 8. Implications for the project (all inference)

1. **The proof-first axis now has a heavyweight.** Rattle (Anthropic, 30.9k stars in 5 days) dwarfs
   Truss (945). The positioning "Truss proves what code computes; we control what code can do" should
   name Rattle too. Rattle is a research preview with no LLM numbers, x86-64 Linux only, no ecosystem,
   and Anthropic says not to use it in production. It is a signal of direction, not a product competitor
   today.
2. **Correctness does not separate languages; tokens and attempts do.** Every 2026 agentic study here
   finds the model matters more than the language. The one consistent difference is token cost, with
   Python cheapest. The project's own 2.5–3× Python figure is therefore the number to attack; a higher
   pass rate is not.
3. **Familiar syntax is the cheap bet.** Wu et al. find agents produce non-compiling code and fall
   back to Python in unfamiliar languages. This supports a Rust/Swift-like surface over novel syntax.
4. **The benchmarks to report against:** VeraBench (saturated, but it is where the agent-first
   languages compare), a token-normalized agentic benchmark in the style of Wu et al. (Python, Java,
   Rust, plus the project's language), and, later, an issue-level task set. MultiPL-E, HumanEval-X and
   Aider polyglot are saturated or stale.
5. **Ecosystem gap scale:** the smallest mainstream registry here (Swift Package Index, about 13k) is
   still far beyond any of the agent-first languages, none of which has a third-party registry.
   Interop stays the plan's main answer.

## 9. Stale facts corrected

Edits made on 2026-12-22 in [competitors.md](competitors.md) and [PLAN-TO-RANK-1.md](PLAN-TO-RANK-1.md):

**competitors.md**
1. The intro now notes that Rattle (Anthropic, 2026-12-17) is a new, larger verification-first entrant,
   with a pointer to this file. The five-language scope was otherwise kept.
2. The Drics reference paragraph: "prototype 0.4" and "Static types ... are being implemented now" are
   stale. Prototype 0.8.1 is current; static types shipped in 0.5 (source: PLAN-TO-RANK-1.md section 5).
   Both sentences now say "when this was written ... now" and "were being implemented then and shipped
   in prototype 0.5".
3. Truss inference: "945 stars ... more than every other project here combined" is still true of the
   five, but a note now says Rattle had 30,886 stars on 2026-12-22.
4. Vow status: "no version on the README" now adds the latest GitHub release, v0.11.0 (2026-10-11).
5. Aver status: "version 0.18 is mentioned" is now the latest release v0.40.0 (2026-12-22).
6. Vera status: "a 0.2.0 release is mentioned" is now the latest release v0.2.11 (2026-12-10) and PyPI
   `veralang` 0.2.11.
7. Section 7: a dated note says "Drics is a prototype interpreter. Most of its distinctive tooling exists
   only as RFC drafts" is stale. 0.6–0.8.1 shipped the sandbox, journal, property tests, `fmt`, typed
   holes and `--prove` tier 1 (source: PLAN-TO-RANK-1.md section 5).
8. Section 10, the risk "Truss gets the attention": a note says Rattle now holds most of the attention on
   the proof-first axis.

**PLAN-TO-RANK-1.md**
1. Section 2, "Running AI-written code safely": "in progress (0.6 ...)" is now "shipped in 0.6"
   (section 5 of the same file).
2. Section 2, "Reproducible runs and replay": "design only" is now "shipped in 0.7" (`--record`,
   `replay`, section 5).
3. Section 2, "Static checking of contracts": "run time only" is now "`--prove` tier 1 with z3 (0.8)";
   Rattle was added to the leaders.
4. Section 3, Truss: "open-sourced ... in December 2026" is now "repository created 2026-11-30". "The
   most visible competitor" now says Rattle has overtaken it.
5. Section 3: a Rattle bullet was added (anthropics/rattle, 2026-12-17, research preview), and "Apart
   from Truss, these are small" is now "Apart from Truss and Rattle".
6. Section 3, Veris: added the repository URL and facts (CloudWide851/veris, 0.1.2, C++, 3 stars).
7. Section 4, ideas 1 and 2: "in progress (0.6)" is now "done (0.6)" (section 5).

## 10. Sources (all accessed 2026-12-22)

**Benchmarks and studies:**
- https://arxiv.org/abs/2208.08227 (MultiPL-E)
- https://arxiv.org/html/2409.12186 (Qwen2.5-Coder, MultiPL-E table)
- https://huggingface.co/datasets/THUDM/humaneval-x
- https://arxiv.org/abs/2303.17568 (CodeGeeX / HumanEval-X)
- https://aider.chat/docs/leaderboards/
- https://epoch.ai/benchmarks/aider-polyglot
- https://leaderboard.steel.dev/leaderboards/aider.md
- https://www.swebench.com/multilingual.html
- https://arxiv.org/html/2504.02605v1 (Multi-SWE-bench)
- https://arxiv.org/html/2508.09101v1 (AutoCodeBench)
- https://autocodebench.github.io/leaderboard.html
- https://github.com/aallan/vera-bench
- https://arxiv.org/abs/2607.22807 and https://arxiv.org/html/2607.22807 (Wu, Anderson, Guha)
- https://martinalderson.com/posts/which-programming-languages-are-most-token-efficient/
- https://akitaonrails.com/en/2026/10/11/are-there-better-languages-for-programming-with-llms/
- https://github.com/Kian-hdr/agentic-coding-language-benchmark
- https://proceedings.iclr.cc/paper_files/paper/2026/file/95afdae06ae8d4ef6f82406ca5b4972d-Paper-Conference.pdf (Multi-LCB, not read in full)
- https://arxiv.org/pdf/2609.34752 (Multi-SWT-Bench, not read in full)
- https://arxiv.org/abs/2509.22908 (Vericoding)

**Registries:**
- https://crates.io/api/v1/summary
- https://pypi.org/
- https://replicate.npmjs.com/
- https://search.maven.org/solrsearch/select?q=*:*&rows=0&wt=json
- https://api-v2v3search-0.nuget.org/query?q=&take=0
- https://swiftpackageindex.com/
- https://packages.ecosyste.ms/api/v1/registries
- https://www.sonatype.com/state-of-the-software-supply-chain/2026/software-infrastructure-growth

**Rattle:**
- https://github.com/anthropics/rattle
- https://i10x.ai/news/anthropic-rattle-verified-programming-language-three-parser-bugs
- https://cryptobriefing.com/anthropic-rattle-rust-like-language-ai-verification/
- https://thenewstack.io/anthropic-rattle-verified-language/
- https://hackernoon.com/rattle-vs-rust-anthropics-new-programming-language-proves-code-correct-down-to-the-x86-bytes

**Agent-first languages:**
- https://github.com/finiteloop/truss
- https://aiweekly.co/alerts/bret-taylor-open-sources-truss-a-programming-language-designed-around-agent
- https://zeli.app/story/50733838.md
- https://github.com/aallan/vera
- https://github.com/jasisz/aver
- https://github.com/vow-lang/vow
- https://github.com/inerte/sigil
- https://inerte.github.io/sigil/
- https://github.com/boldfield/sigil
- https://github.com/CloudWide851/veris

**Language documentation and verification tools:** the URLs linked inline in sections 5.2 and 6 (go.dev,
doc.rust-lang.org, docs.python.org, peps.python.org, typescriptlang.org, nodejs.org, devblogs.microsoft.com,
graalvm.org, openjdk.org, kotlinlang.org, developer.android.com, swift.org, docs.swift.org,
learn.microsoft.com, dafny.org, and the GitHub repositories of Kani, Verus, Prusti, Creusot, Flux, Gobra,
Nagini, CrossHair, ros2_rust, ros2_java, rclcpp and rclpy; openjml.org; key-project.org). Every one returned
HTTP 200 on 2026-12-22.
