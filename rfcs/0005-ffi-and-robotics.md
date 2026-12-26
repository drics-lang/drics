# RFC 0005: Effect-checked C interface, ROS 2 interop and robotics safety

- **Status:** draft. **Staging, December 26, 2026:** 1.0 covers every field (PLAN.md, "The 1.0
  scope"), so the phases this RFC names are all 1.0 work, in small 0.9.x steps; the tasks are track
  R of docs/TASKS.md.
- **Area:** language, standard library, tooling
- **Edition:** no. Everything here is new: foreign declarations, `unsafe` blocks, three effect
  labels, and an extension of `with`.

## Summary

This RFC makes foreign code and the physical world first-class parts of Drics's effect system.

1. **A C interface in which every foreign function declares its effects.** `extern "C"` functions must say
   `uses Unsafe` plus whatever they really do (`File`, `Net`, `I2c`, ...). An `unsafe "reason" { }` block
   removes only `Unsafe`, so a safe wrapper's signature keeps showing the foreign code's real effects.
   `Unsafe` is then tracked **per package**: the application must allow every package that
   discharges it. This changes REVIEW A2 (Section 2).
2. **Binding generation** from C headers (`drics bind c`), CMSIS-SVD register files (`drics bind svd`)
   and ROS interface files (`drics bind ros`), and header generation for exported Drics functions.
3. **ROS 2 interop** through the `rcl` C API, as `rclc` and `rclrs` already do. It comes with generated
   message types that carry SI units, a `Ros` effect, a deterministic executor, micro-ROS on
   microcontrollers, and `ros2_control` controllers checked as `#[realtime]`.
4. **Robotics features built on effects:**
   - `Sense` and `Actuate` labels, so a signature shows whether code can move the robot.
   - Actuator command types with invariants as a safety envelope, and a constant safe state.
   - **Deterministic simulation, replay and fault injection**, obtained by providing `Clock`, `Sense` and
     `Actuate` with fake capability values. This is the existing test-fake mechanism (REVIEW L2), not
     algebraic handlers.

## Motivation

- **Robotics runs on C and C++.** Every vendor SDK, every RTOS and ROS 2 itself expose a C ABI. Drics is
  useless in robotics without one (REVIEW A2 called the missing interface a blocker).
- **The usual foreign interface breaks effect tracking.** In Rust, a safe wrapper around a C call
  shows nothing of what the C code does. If Drics's wrappers did the same, the promise that a signature
  shows everything a function touches would end at the first C library. The fix is to make the foreign
  declaration carry the claim, and to make `unsafe` remove only `Unsafe`.
- **Robot code cannot be replayed today.** A C++ `rclcpp` callback can read the wall clock, a global, a
  random number generator or a file, and nothing in its type says so. Deterministic simulation of ROS 2
  is an active research topic (for example RSLCPP, 2026), and the default executor is documented as not
  deterministic. In Drics, a function whose effects are `Clock, Sense, Actuate` can be run against
  recorded values, and the effect-safety theorem says that nothing else can leak in.
- **Unit bugs and actuator limits are checked by convention.** REP-103 tells ROS developers to use SI
  units, but every message field is a plain `float64`. Drics's generator can put the units in the types
  (RFC 0004, Section 9).

## Design

### 1. Foreign declarations

```drics
extern "C" from "sqlite3" {
    type Sqlite3                                            // opaque: only `Ptr<Sqlite3>` exists
    fn sqlite3_open(path: CStr, db: Out<Ptr<Sqlite3>>) -> CInt uses File, Unsafe
    fn sqlite3_close(db: Ptr<Sqlite3>) -> CInt uses File, Unsafe
    fn sqlite3_libversion() -> CStr uses Unsafe
}
```

- Every `extern` function has a `uses` clause that contains `Unsafe`. Without one it is **E340**. The other
  labels are the author's **claim** about what the C code does. The compiler cannot check the claim, so
  `drics audit` lists every claim with the package that makes it.
- **Types allowed at the boundary:**
  - `I8`–`U64`, `F32`, `F64`, `CInt`, `CLong` and `CSize` (aliases for the target's C types), and `CBool`.
  - `CStr` (a NUL-terminated borrowed pointer), `Ptr<T>`, `Out<T>` (an out-parameter), and `Bytes` as a borrowed `(ptr, len)` pair.
  - `#[repr(C)]` records, and enums with explicit integer values.
  - `CFn` callback types (below).
  - Anything else (`Str`, `List`, `Map`, closures, records without `#[repr(C)]`) is **E341**. The fix
    names the boundary type to use: `CStr.from(s)` for a `Str`, `Bytes` for a list of bytes.
- **Everything you can do with a `Ptr` is `Unsafe`:** reading or writing through it, offsetting it, and
  converting it to a Drics value. There is no pointer arithmetic outside `unsafe`.
- **Callbacks:** `CFn(CInt) -> CInt uses Io` is the type of a C function pointer.
  - Only a top-level Drics function, with no captures, can be passed as one.
  - Its effects must be within the declared ones, or the error is **E344**. A closure is also **E344**,
    with the fix "pass the state as a `Ptr` user-data argument".
  - A panic inside a callback aborts the process (REVIEW K3), so no unwinding crosses into C.
- **Memory:** a Drics value passed as `Bytes` or `CStr` is borrowed for the duration of the call.
  Ownership that C keeps after the call needs an explicit `CBox.leak(v)` and `CBox.reclaim(p)`, both `Unsafe`.

### 2. `unsafe` blocks and per-package `Unsafe`

```drics
pub type Db { handle: Ptr<Sqlite3> }

pub fn open(path: Str) -> Result<Db, Str> uses File {
    let mut handle: Ptr<Sqlite3> = Ptr.null()
    let rc = unsafe "sqlite3_open copies `path` and writes a valid handle or NULL" {
        sqlite3_open(CStr.from(path), Out(inout handle))
    }
    if rc != 0 { return Err("cannot open ${path}") }
    Ok(Db { handle: handle })
}
```

- `unsafe "reason" { t }` has the effects of `t` **minus `Unsafe` and nothing else**, so `open`
  declares `File`, which is the truth about what it does. A block without a reason string is **E342**.
  The reasons are listed by `drics audit`, which follows the kernel's practice of writing a `SAFETY:` comment on every
  `unsafe` block, but checked by the compiler.
- **Only packages whose manifest says `unsafe = true` may contain `unsafe` blocks** (E343). The application
  must allow each such dependency by name:

  ```toml
  [dependencies]
  sqlite = { version = "1", allow = ["Unsafe", "File"] }
  ```

  Using a dependency that discharges `Unsafe` without listing it in `allow` is **E351**.
- **Change to REVIEW A2.** A2 says that "any function or package that calls foreign code declares
  `uses Unsafe`". Followed literally, every function above a SQLite call would say `uses Unsafe`, and the
  label would stop meaning anything. This RFC keeps A2's intent, that the application explicitly allows
  foreign code, at the package level, and keeps function signatures precise. This needs Hardik's approval.

### 3. Exporting Drics to C

```drics
#[export(c)]
pub fn nd_filter_step(state: Ptr<Filter>, sample: F32) -> F32 uses Unsafe { ... }
```

`drics build --emit-header` writes a C header, as `cbindgen` does for Rust. An exported function may not
have effect variables or non-boundary types, which is **E346**. Its effects are written in the header as a comment.
When C calls it, the runtime provides the real capabilities, as it does for `main`. This is how a
Drics controller becomes a `ros2_control` plugin, a Python extension, or a library inside a C firmware
project.

### 4. Binding generation

| Command | Input | Output |
|---|---|---|
| `drics bind c foo.h` | C headers, parsed with the Clang that ships with the LLVM backend (the approach of `bindgen` and Zig's `translate-c`) | `foo.sys`: raw `extern` declarations, each `uses Unsafe` only, plus `foo.bind.toml` |
| `drics bind svd chip.svd` | CMSIS-SVD register descriptions from chip vendors | a board package with typed registers and peripheral handles (RFC 0004, Section 1) |
| `drics bind ros msgs/` | `.msg`, `.srv`, `.action` and IDL files | Drics types with units, and serialisation (Section 5) |

**`foo.bind.toml` is where the effects live.** It is plain data, one entry per C function, so a person or an
AI agent can fill it in and review it:

```toml
[fn.sqlite3_open]
effects = ["File"]
wrap = "result"          # status code plus out-parameter becomes Result<Ptr<Sqlite3>, CInt>
path = "cstr"            # parameter `path` is generated as a Drics `Str` converted to `CStr`

[fn.sqlite3_close]
effects = ["File"]
pair = "sqlite3_open"    # generate a #[unique] handle type that calls this when dropped
```

From it, `drics bind` generates **safe wrappers**:
- `(ptr, len)` becomes `Bytes`;
- status code plus out-parameter becomes `Result`;
- `const char*` becomes `Str`, copied;
- an `init`/`free` pair becomes a `#[unique]` type that frees on drop.

The header's hash is stored in the generated file. A changed header makes the build fail with **E345** until the
bindings are regenerated, so the effect claims are reviewed again.

**SVD to effects.** The board generator maps peripheral groups to hardware labels (`GPIOA` to `Gpio`,
`I2C1` to `I2c`, `TIM3` to `Timer` or `Pwm`) and generates typed fields with the access modes from the
SVD file. A read-only field has no setter, and a write-1-to-clear field has a `clear()` method. Register access is the
only `unsafe` code in a board package.

### 5. ROS 2

**Layering.** Drics binds the `rcl` C library and the ROS middleware interface, as `rclc` (C) and
`rclrs` (Rust, release 0.8 in 2026) do, rather than the C++ `rclcpp`. The binding package `ros2` is one
of the few packages that discharge `Unsafe`. Everything above it is safe Drics.

**The `Ros` effect.** It covers publishing, subscribing, services, actions, parameters and the ROS graph.
DDS uses the network, but a node package that says `effects = ["Ros"]` cannot open arbitrary sockets or
files, because the network access happens inside the allowed `ros2` package. That is a sandbox
that no ROS 2 client library offers today: a third-party node that can talk on the ROS graph but cannot
reach the internet.

**Generated messages carry units.** For the standard interfaces, the generator applies REP-103 (SI units):

```drics
// Generated from geometry_msgs/msg/Twist.msg
pub type Twist { linear: Vector3<m/s>, angular: Vector3<rad/s> }

// Generated from sensor_msgs/msg/LaserScan.msg (abridged)
pub type LaserScan {
    header: Header
    angle_min: F32<rad>, angle_max: F32<rad>, angle_increment: F32<rad>
    range_min: F32<m>, range_max: F32<m>
    ranges: List<F32<m>>
}
```

For custom messages, a field comment `# unit: m/s` sets the unit. An invalid unit there is **E350**. Fields
without a unit comment are plain numbers.

**A node:**

```drics
import ros2.{Node, Publisher, Executor, RosError}
import msgs.geometry.Twist
import msgs.sensor.LaserScan

fn on_scan(scan: LaserScan, cmd: Publisher<Twist>) -> Result<Unit, RosError> uses Ros {
    let nearest = scan.ranges.fold(scan.range_max, fn(a: F32<m>, b: F32<m>) -> F32<m> { min(a, b) })
    let speed = if nearest < 0.5<m> { 0.0<m/s> } else { 0.3<m/s> }
    cmd.publish(Twist.forward(speed))
}

// Set-up functions of the `ros2` package return `Result<T, Str>`, so `main` needs no conversions.
fn main() -> Result<Unit, Str> uses Ros, Io {
    let node = Node.new("guard")?
    let cmd = node.publisher<Twist>("/cmd_vel")?
    let scans = node.subscribe<LaserScan>("/scan")?
    let on_msg = fn(s: LaserScan) -> Result<Unit, RosError> uses Ros { on_scan(s, cmd) }
    let exec = Executor.static_order([scans.handler(on_msg)])   // an Err from a callback is logged
    exec.spin()
}
```

- `Publisher<T>` is a handle value. Copying it copies a reference to the same publisher, like a file
  descriptor.
- **`Executor.static_order`** runs ready callbacks in a fixed order that the user gives, as the `rclc`
  executor does. It is the default because it can be replayed. `Executor.threaded(n)` exists for
  throughput, and it is not replayable.
- **Lifecycle nodes** are an enum of states with exhaustive `match`, so a transition that is not handled is a
  compile error (E009).
- **Microcontrollers:** the same API, compiled for a freestanding target against micro-ROS (`rclc` and
  Micro XRCE-DDS) or, on Zephyr, against a native DDS. The `firmware` item of RFC 0004 then drives the
  executor from `every` entries.
- **`ros2_control`:** `drics bind ros2-control` generates a thin C++ shim for `pluginlib`, which is the one
  piece that must be C++, around an exported Drics controller. The controller's `update` must be
  `#[realtime]`. That turns the community rule "everything reachable from `update()` must be
  allocation-free, lock-free and bounded", which is tested today with malloc hooks, into a compile-time
  check (E300, E301, E302).
- **Recording:** the `Replay` provider reads rosbag2 MCAP files (Section 6.4).

### 6. Robotics features

#### 6.1 `Sense` and `Actuate`

| Label | Meaning | Typical providers |
|---|---|---|
| `Sense` | reading the physical world, through any transport | drivers (over `I2c`, `Adc`, ...), ROS subscriptions, a simulator, a replay file |
| `Actuate` | commanding anything that moves or releases energy: motors, servos, heaters, valves, lasers | motor drivers (over `Pwm`, `Can`), ROS publishers to controllers, a simulator, a recorder |

The hardware labels of RFC 0004 say **how** a driver reaches a device. `Sense` and `Actuate` say **what the
control code does to the world**, whatever the transport. Control logic should name only these two, so
that the same function runs on the robot, in simulation and in replay.

```drics
#[realtime]
fn guard_step(limits: Limits) -> Result<F32<m/s>, SenseError> uses Sense, Actuate {
    let gap = read_sensor(Lidar.front)?                       // F32<m>
    let speed = if gap < limits.stop_gap { 0.0<m/s> } else { limits.cruise }
    actuate(Drive.wheels, WheelCmd { left: speed, right: speed })
    Ok(speed)
}
```

`Actuate` is an **allow-listed label**, like `Unsafe`. A dependency that needs it must be allowed by name
in the application's manifest (E351). A path planner, a perception model or a logging library cannot
command a motor, even through a callback, because effect variables carry `Actuate` to the caller, and
the caller must declare it.

#### 6.2 Safety envelopes on actuators

An actuator accepts only a command type that has a **type invariant** (PLAN 4.3). Using a type without one
is **E347**:

```drics
type WheelCmd {
    left: F32<m/s>
    right: F32<m/s>
} invariant left.abs() <= 1.5<m/s> and right.abs() <= 1.5<m/s>

const STOP: WheelCmd = WheelCmd { left: 0.0<m/s>, right: 0.0<m/s> }

fn make_drive(pwm: own MotorPair) -> Actuator<WheelCmd> {
    Actuator.new(pwm, safe: STOP, watchdog: 50<ms>)
}
```

- **Building a value that breaks the invariant stops the program** (a `Panic`). Under `#[never_panics]`
  the compiler must prove that it cannot happen (RFC 0004, E314 machinery). Under `proved` (PLAN 4.6) it is
  proved with SMT. So the envelope holds by construction for every command that reaches the motor.
- **The safe state must be a constant** that satisfies the invariant, checked at compile time (**E348**).
  The runtime sends it on panic, on a deadline miss (RFC 0004, Section 6), and when no command has
  arrived within `watchdog`.
- **Rate limits and other properties that need state** are written as an ordinary `#[never_panics]`
  limiter with `ensures` clauses, which the actuator applies to every command. This is the Simplex
  pattern: a small, checked monitor around a complex controller.

  ```drics
  #[never_panics]
  fn limit_accel(prev: WheelCmd, next: WheelCmd, dt: F32<s>) -> WheelCmd
      requires dt > 0.0<s>
      ensures (result.left - prev.left).abs() <= MAX_ACCEL * dt
  { ... }
  ```

#### 6.3 Deterministic testing by providing effects

Tests already provide fakes with `with Label = value` (PLAN 4.2). This RFC makes two extensions:

1. **One value may provide several labels**, so a simulator that provides both what the robot senses
   and what it does stays one consistent world: `with Clock, Sense, Actuate = ...`.
2. **`inout` providers**, so the test can inspect the provider's state after the block. Value semantics
   would otherwise leave the original copy unchanged.

```drics
test "stops before the wall" {
    let mut world = SimWorld.corridor(length: 3.0<m>, start_gap: 2.0<m>)
    with Clock, Sense, Actuate = inout world {
        for _ in range(0, 2000) {                   // 2,000 steps of 1 ms, in virtual time
            guard_step(Limits.default())?
            sleep(1<ms>)                            // the provided Clock advances the simulated world
        }
    }
    expect world.min_gap_seen() > 0.2<m>
}
```

Inside the block, `world` is reached only through the effects it provides. Naming it directly there would
alias an `inout` value, which the ownership rules of PLAN 4.4 forbid. The test runs as fast as the CPU allows, with no ROS, no hardware and no wall clock. It gives the same
result on every run.

#### 6.4 Replay, flight recording and fault injection

- **Recording in the field:** `Record.wrap(provider, ring: 64<KiB>)` passes every `Sense` and `Clock` result through
  and keeps the last ones in a ring buffer, written out in MCAP format on panic or on demand.
  Only effect results are recorded, never internal state, because the effect-safety theorem says that
  effect results are the only inputs a `Sense, Clock` function has.
- **Replay on a laptop:** `with Clock, Sense = Replay.open("incident-0412.mcap")`, with
  `Actuate = Expect.from(...)`, reruns the control code and compares every command it issues with the
  recorded ones. Replay is exact for the same compiled code. Across architectures, floating-point
  results can differ, so `drics replay` reports the first divergence rather than assuming none.
- **Fault injection:** `Faults.wrap(world, dropout: 0.05, noise: 0.01<m>, clock_jitter: 200<us>)` inside a
  property test that tries thousands of seeds and keeps the failing seed. Safety contracts
  (`ensures`, invariants) are checked on every step.

**`#[deterministic]`** marks a function whose behaviour depends only on its arguments and the results of
its provided effects. It may not:
- reach `Random` unless the test provides a seeded generator;
- use `Net`;
- reach an `unsafe` block in a package not marked `deterministic = true` in its manifest.

Breaking any of these is **E349**, which names the path. Tests that use `Replay` require it.

### 7. Effect rules

These are the changes to CORE_CALCULUS.md (trusted base, so Hardik must approve them):

1. **Labels.** Add `Sense`, `Actuate` and `Ros`. `Unsafe` already exists in the model.
2. **Discharge:**

   ```
             Γ ⊢ t : τ ! ε        the package may discharge Unsafe
   (Unsafe) ─────────────────────────────────────────────────────
             Γ ⊢ unsafe t : τ ! ε \ {Unsafe}
   ```

3. **Several labels from one provider.** `with ℓ₁, …, ℓₙ = p in t` has the effects
   `(ε \ {ℓ₁, …, ℓₙ}) ∪ ε_p ∪ eff(p)`. With `inout p`, the provider is a mutable location, which needs
   mutation in the model. Mutation is listed in Section 5 as out of scope, so this part of the proof waits for it.
4. **Theorem 6 (sandboxing) is restated:** it holds for every package that does not discharge `Unsafe`. A
   package that does is trusted, and so it is named in the application's `allow` list. This is the same
   trust boundary that A2 intended, made precise.
5. **New Theorem 8 (determinism).** If `t` has effects `ε`, contains no discharge of `Unsafe` from a
   non-deterministic package, and every label in `ε` is provided by a deterministic provider, then every
   run of `t` produces the same trace and result. It follows from Theorem 3 (effect safety), the absence of
   global variables, and value semantics.

### New error codes

| Code | Message | Fix |
|---|---|---|
| E340 | foreign function `{name}` must declare its effects, including `Unsafe` | `uses Unsafe` plus the effects that the C code has |
| E341 | `{type}` cannot cross the C boundary | `CStr.from(s)`, `Bytes`, `Ptr<T>`, or `#[repr(C)]` on the record |
| E342 | an `unsafe` block needs a reason | `unsafe "why this is sound" { ... }` |
| E343 | package `{pkg}` contains `unsafe` but its manifest does not say `unsafe = true` | add it, which makes every user of the package allow it |
| E344 | callback `{fn}` may use `{effect}`, which the C callback type `{type}` does not declare (or it is a closure) | add the effect to the `CFn` type, or pass state through a user-data `Ptr` |
| E345 | bindings for `{header}` are out of date | `drics bind c {header}` |
| E346 | `{fn}` cannot be exported to C: `{reason}` (effect variable, or non-boundary type) | — |
| E347 | `{type}` is used as an actuator command but has no `invariant` | add an invariant that states its safe range |
| E348 | the safe state of actuator `{a}` must be a constant that satisfies `{type}`'s invariant | — |
| E349 | `#[deterministic]` function `{fn}` reaches `{source}`, which cannot be replayed | provide the effect in the test, or remove the attribute |
| E350 | unknown unit `{u}` in a `# unit:` comment in `{file}` | "did you mean" among `core.units` |
| E351 | dependency `{pkg}` uses `{label}`, which the application does not allow | add `{label}` to the dependency's `allow` list |

E352–E369 are reserved for this RFC's follow-ups.

## Checklist (all required before acceptance)

- [x] **Principles:** a foreign call's effects are visible in the declaration, in the wrapper's signature
  and in the manifest. Fakes, simulation and replay are one mechanism (providers). Every error has a fix.
- [ ] **Reference:** new chapters `ffi.md` and `robotics.md`, and changes to `effects.md` and `tests.md`.
- [ ] **Proof:** rule *Unsafe*, the multi-label *With*, the restated Theorem 6, and Theorem 8. The
  `inout` provider waits for mutation in the model.
- [ ] **AI:** DricsBench tasks that write a binding config for a small C header, a ROS node, and a
  simulation test that finds a seeded bug. Compare with the same tasks in `rclcpp`, `rclpy` and `rclrs`.
- [x] **Compatibility:** nothing existing changes.
- [ ] **Cost:** recording adds one copy per effect result, only where `Record.wrap` is used. Bindings
  add no run-time cost beyond the C call.
- [ ] **Security:** effect claims on foreign functions are trusted, so `drics audit` must show them, and
  registry review should flag packages that newly discharge `Unsafe`. As defence in depth, `drics run --enforce` could
  apply the application's effect set as an operating-system sandbox (for example, no file-system access
  when nothing declares `File`) where the OS supports it.

## Implementation plan

1. **Now, in the prototype:** `with Label = value` providers in tests, including several labels from one value,
   for `Clock` and `Env`. This tests the replay idea on today's interpreter.
2. **Phase 2:** `extern "C"`, boundary types, `unsafe "reason"` blocks, manifests with `allow`
   (E340–E345, E351), and `drics bind c` for one real library (SQLite).
3. **Phase 3:** `#[export(c)]` and headers (E346).
4. **Phase 7:** `ros2`, `drics bind ros` with units, `Sense` and `Actuate`, actuator envelopes
   (E347, E348), `Record`, `Replay`, `Faults`, `#[deterministic]` (E349), micro-ROS, and the `ros2_control` shim.

## Alternatives

- **Rust's model, in which `unsafe` removes everything.** It is simpler, but a safe wrapper's signature
  would say nothing, and the main promise of Drics ends at the first C call. Rejected.
- **A2 as written (`Unsafe` everywhere above a foreign call).** It is honest, but it makes `Unsafe` appear on
  almost every signature in a program that uses one C library. Rejected in favour of per-package trust.
- **Checking effect claims by analysing the C code.** It cannot be done in general, because the C code may
  issue system calls through other libraries. An operating-system sandbox (`--enforce`) is the practical
  check.
- **Binding `rclcpp` instead of `rcl`.** It has more features, but C++ has no stable ABI and its templates
  cannot be bound. `rclc` and `rclrs` show that `rcl` is enough.
- **Algebraic effect handlers for simulation.** They are more powerful, since they can resume
  continuations, but PLAN 2.2 keeps them out of scope. Capability providers already give fakes, recording
  and replay, because replay only needs to substitute values, not control flow.
- **One `Hw` label instead of `Sense` and `Actuate`.** It would lose the distinction that matters most in
  robotics, between code that can only observe and code that can move the robot.
- **Do nothing.** There would be no robotics, no use of C libraries, and REVIEW A2 would stay unresolved.

## Open questions

1. Should claimed effects in `.bind.toml` that an AI agent writes be marked for human review, for example with
   `reviewed = false` until a person signs them off?
2. Multi-threaded executors: is replay possible by recording the order in which callbacks run, or is
   `static_order` the only replayable executor?
3. Should `Sense` and `Actuate` be parameterised by device (`Actuate(Drive)`), so a function can be limited to
   one actuator? That is more precise, but it brings in indexed effects, which the core calculus does not have.
4. Is `Ros` a separate label, or is it `Net` restricted by the manifest? It is separate here, so that "can use
   the ROS graph but not the internet" can be stated.
5. How should ROS 2 parameters, which are dynamic and set at run time, map onto Drics's static types?
