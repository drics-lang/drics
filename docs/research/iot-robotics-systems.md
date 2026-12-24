# Research: IoT, embedded, robotics and systems programming (December 2026)

*Research summary for [RFC 0004](../../rfcs/0004-embedded-and-realtime.md) (embedded and real-time) and
[RFC 0005](../../rfcs/0005-ffi-and-robotics.md) (FFI and robotics). It covers the state of each language
and technique in late 2026, where each language wins, and what Drics would need in order to rank first.
Drics today is an interpreter prototype (0.3). Every Drics claim below is about the design after
Phase 7 of [PLAN.md](../PLAN.md), not about the current code.*

**Note on sources:** many sources in this area are written by vendors (AdaCore, AbsInt, Ferrous Systems,
Qt, Perforce). Their claims are marked as vendor claims. Where search results conflicted, the conflict is
stated rather than resolved.

## 1. State of the art

### Embedded Rust

- **embedded-hal 1.0** (January 2024) is stable, and its maintainers say there are no plans for a 2.0. Async traits
  live in a separate crate, `embedded-hal-async`, so every driver interface exists twice: once
  blocking and once async.
- **Embassy** is an async executor and set of HALs for bare metal. It builds on stable Rust 1.75 and later, and its HALs
  implement the embedded-hal traits. **esp-hal 1.0** (October 2025) is the first Rust SDK supported by a chip
  vendor. It stabilised GPIO, UART, SPI, I2C and async.
- **RTIC** uses the Stack Resource Policy (SRP). Resources get static priority ceilings, computed at
  compile time and enforced with BASEPRI or interrupt masking. All tasks share a single stack, there is no
  allocator, and deadlock freedom is guaranteed at compile time. RTIC rejects an `await` while a resource
  is held, because it would break SRP's last-in, first-out order. It is built from attribute macros.
- **Safety qualification:** Ferrocene is a qualified Rust toolchain. Sources differ on the level.
  The project README says ISO 26262 ASIL D and IEC 61508 SIL 4, while a newer press release says
  SIL 3. In December 2025 a subset of `core` was certified to IEC 61508 SIL 2, and Ferrocene 26.02 added
  ISO 26262 ASIL B for that subset. This is the first certified Rust standard library subset.
- **Weaknesses that matter for Drics:**
  - `no_std` applies to a whole crate, not to one function.
  - "This function does not allocate, block or panic" cannot be stated in the type system.
  - String formatting makes embedded binaries large (a known cost).
  - The size option `opt-level = "z"` has had a miscompilation advisory on Cortex-M.

### C and C++

- C remains the language of vendor SDKs, RTOSes (FreeRTOS, Zephyr, NuttX) and certification. **MISRA C:2025**
  (March 2025) has 225 guidelines covering C90 to C18. **MISRA C++:2023** covers C++17 and absorbs the
  AUTOSAR C++ guidelines.
- **C++26** was approved in March 2026, by 114 votes to 12 with 3 abstentions. It includes **contracts** (P2900), a hardened standard library
  and erroneous behaviour for uninitialised variables. **Safety profiles did not make it** and are targeted at
  C++29. Compiler support for contracts is uneven.
- ROS 2's main client library, `rclcpp`, is C++. Its default executor is documented as not deterministic.

### Ada and SPARK

- SPARK proves the **absence of run-time errors** (overflow, out-of-range access) and conformance to specifications. NVIDIA
  uses SPARK in its most critical firmware components, and chose Ada and SPARK to reach the highest
  ISO 26262 level for DriveOS. This comes from vendor case studies. NVIDIA has also published its process.
  SPARK supports **incremental adoption**: proved modules can call Ada, C or assembly.
- SPARK's `Global` and `Depends` contracts, which state the data a subprogram reads and writes, are the closest prior art to
  Drics's effects. They describe data flow, not hardware or allocation, and they have no
  polymorphism over function arguments.

### MicroPython, TinyGo and Zig

- **MicroPython** releases steadily: v1.26 in 2025 added STM32N6 and ESP32-C2, v1.27 added ESP32-C5, ESP32-P4 and STM32U5, and v1.28 came out in April 2026.
  It wins on a REPL on the device and on beginners, and loses on speed, determinism and memory use.
- **TinyGo 0.41** (April 2026) added Wi-Fi on ESP32 and Go 1.26 support. It brings Go's simplicity, with a
  garbage collector.
- **Zig** is still on the 0.15 line, before 1.0. Its strengths are a bundled C/C++ cross-compiler (`zig cc`) and
  freestanding targets without a separate toolchain. MicroZig provides embedded support. Drics's
  plan already copies the bundled-linker idea (REVIEW A6). Many 2026 blog posts about Zig in embedded work
  make figures that could not be verified, so they are not used here.

### Robotics: ROS 2

- **rclrs** (Rust) reached 0.8 in September 2026. A FOSDEM 2026 talk presents it as a complete pipeline:
  code generation, colcon integration and the client library. Users still report missing features and builds from source.
- **micro-ROS** runs ROS 2 on microcontrollers with Micro XRCE-DDS and an agent on Linux, on FreeRTOS,
  Zephyr and NuttX. In 2026 there is also native ROS 2 on Zephyr with Cyclone DDS, without the agent.
- **Determinism:**
  - The `rclc` executor offers a fixed, user-defined order of execution.
  - Research in 2025 and 2026 on deterministic ROS 2 executors and deterministic simulation (RSLCPP) shows that the need is real and not yet met.
  - A 2026 survey covers custom ROS 2 schedulers.
- **ros2_control:** controllers run a read, update, write loop. Published real-time guidelines require everything
  reachable from `update()` to be "allocation-free, lock-free, and bounded in execution time". This is checked
  in tests with malloc hooks (`EXPECT_NO_MALLOC`), not by the compiler. That is a third-party guideline,
  not official ros2_control documentation.

### Real-time scheduling and WCET

- **Static WCET analysis** (aiT is the industry reference) works on the binary. It runs value, cache and
  pipeline analysis, then path analysis. **Loop bounds** are its known weakness: only simple loops are found
  automatically, and the rest need annotations written outside the code.
  - Use of the tool can be qualified under ISO 26262 and DO-178C.
  - A master's thesis that the vendor cites reports bounds 16% above the measured worst case on average (a vendor-cited figure).
- Measurement-based timing is in general unsound. It is still the only practical option on cores with
  complex caches and pipelines.

### Memory without a garbage collector

| Approach | Example | Lesson for Drics |
|---|---|---|
| Ownership and borrowing | Rust | Precise and fast, but lifetimes are the main source of friction (PLAN 2.1) |
| Mutable value semantics | Hylo (formerly Val) | `let`, `inout` and `sink` conventions without lifetimes. Hylo is still a research project with no known production use |
| Generational references and regions | Vale | Run-time checks that opt-in regions remove. Development appears to be paused (secondary source) |
| Reference counting with reuse | Koka (Perceus) | Drics's default (PLAN 4.4). Not suitable inside interrupt handlers |
| Static pools and fixed buffers | C, `heapless` in Rust, SPARK | What firmware does today. RFC 0004 makes `Pool`, `BoundedList` and arenas the standard |

### Units of measure

F# checks units of measure at compile time and **erases** them, so they cost nothing at run time and cannot be
inspected while the program runs. No mainstream systems language has them built in. Rust has library crates,
and C and C++ have nothing in the standard.

### Safety standards

- **ISO 26262** (automotive), **IEC 61508** (industrial) and **DO-178C** (avionics) require qualified
  tools, traceability from requirements to code and tests, and analysis of timing and memory use.
- **DO-333** is the DO-178C supplement for formal methods. It lets proofs replace some testing objectives, and
  supplements cannot be used on their own. Sources give different mappings between the DO and ED supplement numbers.
- **Certification takes years and money.** Ferrocene shows that it is possible for a new language
  toolchain, but it took Rust about ten years to get there.

### AI and embedded code

- EmbedBench (ICSE 2026) tests models on Arduino, ESP32 and Raspberry Pi Pico tasks, including circuit
  design, using simulation.
- A February 2026 study of LLM-generated IoT code finds that zero-shot prompting has clear limits for code
  that depends on hardware.
- Both studies find that code which looks correct often fails on real hardware.

## 2. Where each language wins today

This is a judgement from the sources above. **1** is the leader in late 2026. A dash means that the
language is not a serious option in that area.

| Area | C | C++ | Rust | Ada/SPARK | Zig | MicroPython | TinyGo | Python | Leader and why |
|---|---|---|---|---|---|---|---|---|---|
| Hobby and maker IoT | 2 | 3 (Arduino) | 4 | – | – | **1** | 5 | – | MicroPython: REPL on the device, no build step |
| Professional microcontroller firmware | **1** | 3 | 2 | 4 | 5 | – | 6 | – | C: vendor SDKs, every RTOS, every engineer. Rust is rising fast |
| Connected IoT (networking, OTA, security) | **1** | 3 | 2 | – | 5 | 4 | 6 | – | C (Zephyr, ESP-IDF). Rust has the best safety story for network parsers |
| Hard real-time control | **1** | 3 | 2 | **1** | 5 | – | – | – | C and Ada tie: tools and history. RTIC gives Rust compile-time guarantees |
| Certified safety-critical | **1** | 3 | 4 | 2 | – | – | – | – | C with MISRA. SPARK for the highest assurance. Ferrocene is entering |
| ROS 2 application nodes | 3 | **1** | 4 | – | – | – | – | 2 | C++ `rclcpp` and Python `rclpy`. Rust's `rclrs` is maturing |
| Robot control loops (`ros2_control`) | 3 | **1** | 2 | 4 | – | – | – | – | C++: the framework is C++ |
| Systems programming (drivers, OS, system tools) | **1** | 3 | 2 | 5 | 4 | – | – | – | C. Rust is in the Linux kernel and growing |
| Cross-compilation and toolchain | 4 | 5 | 2 | 6 | **1** | 3 | 3 | – | Zig: one download cross-compiles C and Zig |
| Binary size on microcontrollers | **1** | 3 | 2 | 4 | **1** | – | 5 | – | C and Zig: no runtime, no hidden formatting |
| Simulation, replay and deterministic tests | 3 | 2 | 2 | 3 | 3 | 4 | 4 | **1** | Python for simulators and tooling. Nobody makes the robot code itself replayable |
| AI writing correct embedded code | 2 | 3 | 4 | 6 | 5 | **1** | 6 | – | Most training data, simplest code. All are weak on real hardware |

## 3. What would make Drics rank first, area by area

| Area | Design choices that would make Drics first | Honest note |
|---|---|---|
| Hobby and maker IoT | A simulator board, so that `drics run --board sim` works before hardware arrives. Errors with fixes in plain language, and drivers whose `uses` tell beginners what they touch. | **MicroPython is likely to stay first.** It has a REPL on the device and no compile step. Drics could rank second, or first for makers who use AI agents, if the agent loop on the simulator is good. |
| Professional microcontroller firmware | Effects on drivers (`uses I2c`), `#[no_alloc]` and `#[realtime]` per function, a `firmware` item with compile-time ceilings and stack size, small binaries with deferred formatting, and boards generated from SVD files. | Needs vendor buy-in or very good generated HALs. C's installed base will not move quickly. "First for new projects" is realistic, "first overall" is not, for years. |
| Connected IoT | Bounds and overflow checked by default, parsers in `#[never_panics]`, `Radio` and `Flash` labels in manifests (a sensor library cannot open the radio), and arenas for packet buffers. | TLS and protocol stacks will be C libraries for a long time, used through RFC 0005. |
| Hard real-time control | Loop bounds from `requires`, `#[wcet]` and `#[stack]`, schedulability checked from the `firmware` item (E320), SRP locks, and deadline monitors. | Static WCET works only on simple cores. On Cortex-M7 and Cortex-A it is measurement, as for everyone. Ada and C have decades of qualified tools. |
| Certified safety-critical | `#[never_panics]` proofs (absence of run-time errors), `proved` contracts with SMT, a Lean model of the effect rules as qualification evidence, requirement IDs on contracts, and one reference interpreter for the IR. | **Drics cannot be first here for many years.** Certification needs a qualified compiler, a certified library and an organisation behind it. The realistic goal is to be the easiest language to *prove* things in, and to qualify later. |
| ROS 2 application nodes | Messages with units, the `Ros` label (graph access without the internet), an executor with a fixed order by default, lifecycle states as enums, and AI-friendly errors. | C++ and Python dominate tutorials and packages. Drics can win the nodes where a bug is expensive, not the prototyping. |
| Robot control loops | `Sense` and `Actuate`, actuator envelopes with invariants and a constant safe state, a `ros2_control` shim with `update` checked as `#[realtime]`, and Simplex-style limiters with `ensures`. | The framework stays C++. Drics plugs in through a generated shim. |
| Systems programming | `Unsafe` per package with audited reasons, a C interface whose effects stay visible, and `#[unique]` handles. | Rust has the momentum, for example in the Linux kernel. Kernels are not a Drics 1.0 goal (PLAN non-goals). |
| Cross-compilation and toolchain | One download with LLD, target headers, board packages and `drics flash` (REVIEW A6). | Zig and Drics can tie. Drics has no C compiler of its own, and that is not planned. |
| Binary size | No formatting code on the device, no unwinding, `core` only, and size per function in CI. | Reference counting and checks cost bytes. Drics matches Rust, and beats it on formatting. |
| Simulation, replay and deterministic tests | **Drics's strongest area.** Providers for `Clock`, `Sense` and `Actuate`, flight recording to MCAP, exact replay, fault injection with property tests, and `#[deterministic]` (E349), backed by a determinism theorem. | Needs simulator bindings (Gazebo and others) through the C interface. The language feature is unique, but the ecosystem is not there yet. |
| AI writing correct embedded code | Errors in JSON with fixes, signatures that show hardware, allocation and blocking, unit errors before flashing, a simulator board for the agent loop, and an embedded tier in DricsBench. | It must be measured, not assumed. The G0 results (100% on tier 1) are for general tasks, and embedded is harder (EmbedBench). |

**Realistic summary:** Drics could be first in **simulation, replay and deterministic testing**, in
**AI-assisted embedded development**, and among new projects in **robot control code** and **real-time firmware**.
These are the areas where checking effects turns conventions into compile-time guarantees. It is not
realistic for Drics to be first in **certified safety-critical** code (qualification takes years), in **hobby IoT**
(the MicroPython REPL), or in **kernels and systems programming** (C and Rust have the momentum, and kernels are
a PLAN non-goal). Averaged over all these areas, Drics could plausibly rank in the top two for new
projects after Phase 7. That would depend on the measured targets of Phase 7 (a 1 kHz loop, a ROS 2 node) and on
an embedded DricsBench tier.

## 4. Why an effect-tracked language beats C and Rust here

1. **Embedded rules are properties of the call graph:**
   - "never allocates in the interrupt handler";
   - "the sensor library never writes flash";
   - "the planner can't move the motors";
   - "the controller reads the clock only through the injected clock".

   C checks them by review, and Rust by convention, crate-level flags or tests. Effect inference checks them
   exactly and transitively, including through callbacks (effect variables), which neither language can do.
2. **The same mechanism gives fakes, simulation and replay.** Effects are capability parameters, so
   providing a different `Clock` or `Sense` is ordinary code. In C or C++, any function can call
   `clock_gettime` directly, and replay is never complete.
3. **Contracts double as the inputs for analysis tools.** `requires n <= 64` is a precondition, a loop bound for
   WCET and an SMT fact for the overflow proofs, all written once in Drics syntax.
4. **AI agents get signal before hardware.** A model that writes `heater.set_duty(...)` inside a
   `#[realtime]` function that allocates gets E300 with the call path and a fix, rather than a board that
   occasionally misses its deadline.

## 5. The ideas that matter most for Drics's ranking

1. **Effects for hardware and the physical world** (`I2c`, `Gpio`, ..., `Sense`, `Actuate`), allowed per
   package in the manifest. This is the feature nobody else has, and it gives both safety (the planner cannot
   actuate) and protection against malicious or careless dependencies.
2. **Inferred `Alloc` and `Block` with `#[no_alloc]` and `#[realtime]`.** This makes the most widely shared
   real-time rule a compile-time check, and it can be prototyped in today's interpreter.
3. **Deterministic simulation and replay through providers**, with a determinism theorem. This is Drics's
   clearest path to first place in robotics.
4. **Units of measure in the types, generated into ROS messages from REP-103.** This prevents a whole class
   of robotics bugs at zero run-time cost, and it is useful for servers too.
5. **The `firmware` item with the effect-driven suspend transform:** Embassy's static async and RTIC's SRP
   analysis, without macros or `async`, with schedulability and stack checked at compile time.

Contracts as WCET and overflow-proof inputs (`#[never_panics]`, E314) is a close sixth, and is the path
towards SPARK-level assurance.

## 6. Points that conflict with existing decisions

These are proposed changes, listed for Hardik's review. Both RFCs repeat them.

| Decision | Where | What the RFCs propose |
|---|---|---|
| "Any function or package that calls foreign code declares `uses Unsafe`" | REVIEW A2 | `unsafe "reason" { }` removes only `Unsafe`. `Unsafe` is then tracked per package, and the application must allow each such package (RFC 0005, Section 2). CORE Theorem 6 is restated to hold for packages that do not discharge it. |
| "Built-in effects only" (risk mitigation) | PLAN 7, 4.2 | Still built-in, but the set grows by 15 labels: 12 hardware, `Sense`, `Actuate`, `Ros`. |
| "Effects are taken from declarations, not inferred" | Reference [effects.propagate] | True for user-visible labels. The internal `Alloc` and `Block` are inferred, as `Panic` and `Div` already are in CORE_CALCULUS. |
| `#[realtime]` must not lock | PLAN 4.8 | SRP `lock` is allowed, because it is bounded and cannot deadlock. OS-thread locks are `Block`, and forbidden. |
| Units spelt `F64<Meters / Seconds>` | PLAN 4.8 | `F64<m/s>`, with literals `3.0<m>`, following F#. |
| Values are always copied | PLAN 4.4, README | `#[unique]` types, for hardware handles only, can be moved but not copied. |
| `own`, `borrow` and `inout` are Phase 8 optimisations | PLAN 4.4, 6 | They are needed in Phase 7, for drivers and providers. |
| No hexadecimal or binary literals, no bitwise operators | Reference [lex.int] | `0x…` and `0b…` literals; `& \| ^ << >>` on unsigned integers; `.bit_not()`. |
| `with Label = value` provides one label | PLAN 4.2, CORE rule *With* | One value may provide several labels, and may be `inout`. |
| A panic aborts the process | REVIEW K3 | On a microcontroller: the `on_panic` safe-state hook, then a reset, with the reason kept across the reset. |
| Embedded is Phase 7 (3.0) | PLAN 6 | The roadmap is unchanged. Three cheap front-end parts could come earlier: `#[no_alloc]` with E300 in the prototype, units with RFC 0001, and multi-label `with` providers. |

## Sources

Embedded Rust:
- [embedded-hal v1.0 announcement](https://blog.rust-embedded.org/embedded-hal-v1)
- [Embassy README](https://cdn.jsdelivr.net/gh/embassy-rs/embassy@main/README.md)
- [esp-hal 1.0](https://developer.espressif.com/blog/2025/10/esp-hal-1/)
- [RTIC book](https://git.pfzetto.de/mirror/rtic/raw/branch/gh-pages/2/book/en/index.html)
- [RTIC thesis (Luleå)](https://www.diva-portal.org/smash/get/diva2:1530134/FULLTEXT01.pdf)
- [Embedded Rust book: speed vs size](https://docs.rust-embedded.org/book/unsorted/speed-vs-size.html)
- [cortex-m advisory: `opt-level = "z"` miscompilation](https://github.com/rust-embedded/cortex-m/discussions/503)
- [Formatting is unreasonably expensive for embedded Rust](https://dotat.at/:/3P5NB)

Safety-qualified Rust:
- [Ferrocene repository](https://www.github.com/ferrocene/ferrocene)
- [Ferrocene 26.02.0](https://ferrous-systems.com/blog/ferrocene-26-02-0/)
- [IEC 61508 SIL 2 certification of a core subset](https://www.businesswire.com/news/home/20251203818102/en)
- [The Register on the core library certification](https://www.theregister.com/2025/12/04/rust_core_library_partly_polished/)
- [Red Hat collaboration](https://www.redhat.com/en/about/press-releases/red-hat-and-ferrous-systems-collaborate-enable-safety-qualified-rust-red-hat-vehicle-operating-system)

C and C++:
- [MISRA C (Wikipedia)](https://en.wikipedia.org/wiki/MISRA_C)
- [MISRA C:2025 overview (Perforce)](https://www.perforce.com/blog/sca/misra-c-2025)
- [MISRA publications](https://misra.org.uk/publications)
- [C++26 approved (The Register)](https://theregister.com/2026/03/31/cplusplus26_approved/)
- [March 2026 ISO C++ trip report](https://herbsutter.com/2026/03/)
- [C++26 reflection, safety and async (InfoQ)](https://infoq.com/news/2026/04/cpp-26-reflection-safety-async)

Ada and SPARK:
- [NVIDIA adoption of SPARK (AdaCore case study)](https://www.adacore.com/uploads/case-studies/NVIDIA-Adoption-of-SPARK-Ushers-in-a-New-Era-in-Security-Critical-Software-Development.pdf)
- [Proving safety at scale (AdaCore blog)](https://blog.adacore.com/proving-safety-at-scale-spark-risc-v-and-nvidias-security-strategy)
- [SPARK Pro](https://www.adacore.com/sparkpro)

MicroPython, TinyGo and Zig:
- [MicroPython releases](https://github.com/micropython/micropython/releases)
- [MicroPython v1.27 (CNX Software)](https://www.cnx-software.com/2025/12/16/micropython-v1-27-adds-support-for-esp32-c5-esp32-p4-and-stm32u5-microcontrollers/)
- [MicroPython v1.28](https://melbournemicropythonmeetup.github.io/MicroPython-v1.28-Released/)
- [TinyGo 0.41](https://tinygo.org/blog/2026/tinygo-0-41-the-big-release/)
- [MicroZig (Zig Embedded Group)](https://github.com/ZigEmbeddedGroup)
- [Zig cross-compiling for STM32 (Ziggit)](https://ziggit.dev/t/cross-compiling-zig-and-c-with-cmake-for-stm32-embedded-systems/15575)

ROS 2:
- [rclrs 0.8.0 announcement](https://discourse.openrobotics.org/t/announcement-rclrs-0-8-0-release/58347)
- [FOSDEM 2026: introducing rclrs](https://fosdem.org/2026/events/attachments/J8ZLKG-introducing_rclrs_the_official_ros_2_client_library_for_rust/slides/266838/fosdem_20_yvdpxuz.pdf)
- [ros2_rust repository](https://www.github.com/ros2-rust/ros2_rust)
- [micro-ROS features and architecture](https://micro.ros.org/docs/overview/features)
- [Native ROS 2 on Zephyr with Cyclone DDS](https://discourse.openrobotics.org/t/native-ros-2-on-zephyr-with-cyclone-dds/58222)
- [rclc executor](https://docs.ros.org/en/jazzy/p/rclc/)
- [RSLCPP: deterministic simulations using ROS 2](https://arxiv.org/html/2601.07052)
- [Deterministic real-time ROS 2 with Rust (arXiv 2505.21323)](https://arxiv.org/html/2505.21323v2)
- [ROS 2 real-time survey (arXiv 2601.10722)](https://arxiv.org/pdf/2601.10722)
- [Realtime C++ guidelines for ros2_control controllers](https://docs.picknik.ai/api/pages/md-controllers-2-c-l-a-u-d-e/)
- [ros2_control controller manager](https://docs.ros.org/en/humble/p/controller_manager/doc/userdoc.html)

Timing, memory and units:
- [aiT WCET analyser](https://absint.com/ait)
- [Static timing analysis overview (TUHH)](https://www.tuhh.de/es/esd/research/wcc/motivation/timing-analysis)
- [aiT qualification (Springer)](https://link.springer.com/chapter/10.1007/978-3-030-47487-4_2)
- [Hylo](https://github.com/hylo-lang/hylo)
- [Vale: generational references](https://vale.dev/blog/generational-references)
- [Vale: zero-cost borrowing with regions](https://vale.dev/blog/zero-cost-borrowing-regions-overview)
- [F# units of measure (language reference)](https://learn.microsoft.com/uk-ua/dotnet/fsharp/language-reference/units-of-measure)
- [F# language specification: units of measure](https://fsharp.github.io/fslang-spec/units-of-measure)

Safety standards:
- [NASA DO-333 case studies](https://shemesh.larc.nasa.gov/fm/DO-333-case-studies.html)
- [FAA AC 20-115D](https://www.faa.gov/documentLibrary/media/Advisory_Circular/AC_20-115D.pdf)

C interface:
- [cbindgen](https://docs.rs/crate/cbindgen/latest)
- [Linux kernel Rust coding guidelines](https://docs.kernel.org/rust/coding-guidelines.html), on `SAFETY:` comments for `unsafe` blocks

AI and embedded code:
- [EmbedAgent and EmbedBench (ICSE 2026)](https://arxiv.org/abs/2506.11003)
- [LLMs for IoT code (Future Internet, 2026)](https://www.mdpi.com/1999-5903/18/2/94)

**Not verified:** REP-103 (ROS units conventions) and CMSIS-SVD are cited from general knowledge. The
version lines of Zig 0.15 and Hylo come from secondary sources.
