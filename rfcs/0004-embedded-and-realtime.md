# RFC 0004: Embedded and real-time Drics

- **Status:** draft. **Staging, December 26, 2026:** 1.0 covers every field (PLAN.md, "The 1.0
  scope"), so the phases this RFC names are all 1.0 work, in small 0.9.x steps; the tasks are track
  I of docs/TASKS.md.
- **Area:** language, standard library, runtime
- **Edition:** no. Every addition is new syntax or a new attribute. No program that checks today changes
  meaning. Two lexical additions (hexadecimal and binary literals, bitwise operators) make some programs
  that are errors today valid.

## Summary

Drics gets a **freestanding profile** for microcontrollers and hard real-time code, built almost entirely
from machinery the language already has: effects, contracts and value semantics. These are the parts:

1. **Two internal effects, `Alloc` and `Block`,** are inferred like `Panic` and `Div`
   ([CORE_CALCULUS.md](../docs/CORE_CALCULUS.md), Section 2) and never written in `uses`. The guarantees
   `#[no_alloc]` and `#[realtime]` are effect constraints, in the same way as `#[total]` and `#[never_panics]`.
2. **Hardware access is a set of built-in effects:** `Gpio`, `Adc`, `Pwm`, `Timer`, `I2c`, `Spi`, `Uart`,
   `Can`, `Usb`, `Radio`, `Dma` and `Flash`. The signature of a driver shows which peripherals it touches.
   Raw register access is `Unsafe` (RFC 0005), and only a HAL package may use it.
3. **A `firmware` item** declares the resources, interrupts and periodic tasks. From it the compiler
   computes priority ceilings, as RTIC does, checks that the task set is schedulable, computes the
   worst-case stack, and rejects data races, all with no macros and no runtime locks.
4. **Timing contracts:** `#[wcet(2<ms>)]`, `#[stack(1<KiB>)]` and `deadline` on tasks. Loop bounds come
   from ordinary `requires` contracts.
5. **Units of measure** (`F32<m/s>`, `I32<mm>`) are checked at compile time and erased at run time, as in F#.
6. **Fixed-width integers with explicit overflow:** `+` stays checked. `wrapping_`, `saturating_` and
   `checked_` methods are the other choices. `#[never_panics]` makes the compiler prove that no operation
   overflows, as SPARK does for its absence-of-runtime-errors proofs.
7. **Memory without a collector or a heap:** `Array<T, N>`, `BoundedList<T, N>`, `BoundedStr<N>`,
   `Pool<T, N>`, and scoped arenas provided with `with Alloc = Arena.on(buf) { ... }`.
8. **Suspendable tasks without `async`:** a task that calls `sleep` is compiled into a state machine with
   a static size. This is the effect-driven transform from REVIEW K1, reused on bare metal, so the model is
   Embassy's without `async`/`await`.

It is the language half of PLAN Phase 7 ("Robotics and embedded"). RFC 0005 covers the C interface and
robotics.

## Motivation

### What embedded developers check today by hand, by convention or with external tools

| Property | C (with MISRA) | Rust (`no_std`, Embassy, RTIC) | Ada/SPARK | Drics (this RFC) |
|---|---|---|---|---|
| This function never allocates | Review; MISRA bans dynamic memory for the whole program | Crate-level `no_std`; not per function | `No_Allocators` restriction (whole partition) | `#[no_alloc]`, per function, checked through calls and callbacks |
| This function never blocks | Review | Not expressible | Ravenscar profile (whole program) | `#[realtime]` |
| This driver touches only I2C | Not visible | Not visible: `&mut self` hides it | `Global` aspects (data, not hardware) | `uses I2c` in the signature |
| No data race between interrupts | Review, `volatile` | RTIC macros or `critical_section` | Protected objects | Computed from the `firmware` item |
| No overflow | Static analysers | Debug panics, release wrap (by default) | Proved (AoRTE) | Checked by default; proved under `#[never_panics]` |
| Units of measure | Naming conventions | Newtype crates (`uom`) | Subtypes, no dimensional analysis | `F32<m/s>`, checked by the compiler |
| Loop bounds for WCET | External annotations for timing tools | Not expressible | Loop variants and annotations | `requires n <= 64` gives the bound |

Two facts from the research ([docs/research/iot-robotics-systems.md](../docs/research/iot-robotics-systems.md))
drive the design:

- **The no-allocation rule is a convention everywhere.** Real-time ROS 2 controller guidelines say that
  everything reachable from `update()` must be "allocation-free, lock-free, and bounded in execution
  time", and they check it with a malloc hook in tests (`EXPECT_NO_MALLOC`). It is a property of the call
  graph, which an effect system checks exactly.
- **AI models write plausible embedded code that fails on hardware** (EmbedBench, ICSE 2026). Errors that
  are visible in signatures, and caught before flashing, are worth more to an AI agent in embedded work
  than anywhere else, because the only other feedback is a board that does not work.

### Code that cannot be written today

```drics
// Today: Int only, no hex literals, no bit operations, no fixed-size buffers,
// and nothing that says the function is safe to call from an interrupt.
fn crc8(data: List<Int>) -> Int { ... }
```

## Design

### 1. Targets and library layers

This uses the `core` / `alloc` / `std` split from REVIEW K7 without change.

- A **freestanding target** (`thumbv7em-none`, `riscv32imc-none` and so on) links `core` only, unless the
  package lists `alloc` and supplies an allocator.
- `core` holds everything in this RFC: fixed-width integers, `Array`, `BoundedList`, `BoundedStr`,
  `Pool`, units, the hardware traits (`core.hw`), the `firmware` runtime, and `Clock` with `Instant` and
  `Duration`.
- **Board packages** (`board.nucleo_f411`, `board.rp2040`, `board.esp32c3`) give the pin map, the
  interrupt names, the memory map, the timing model (if any) and a `Peripherals` value. They are generated
  from vendor SVD files (RFC 0005, Section 4) and contain the only `unsafe` blocks.

### 2. Internal effects: `Alloc` and `Block`

Two labels join `Panic` and `Div` as **internal effects**. They are inferred from function bodies, never
written in `uses`, and appear in `drics doc` and in `--json` signatures.

| Label | Inferred for | Examples |
|---|---|---|
| `Alloc` | any operation that may allocate **or free** heap memory | `List` literals, `push` on a `List`, `+` on `Str`, interpolation into a `Str`, dropping the last reference to a heap value, `Shared.new` |
| `Block` | any operation that may wait for an unbounded time | `sleep`, waiting on a channel, blocking I/O, a `Shared` lock on a target with threads |

Freeing counts as `Alloc` because freeing a large structure takes time in proportion to its size
(REVIEW K5). Code with `#[no_alloc]` may read heap values passed in by `borrow`. It may not make them,
grow them or drop them.

**Inference.** Every top-level function already has a written signature. Internal effects are computed
bottom-up over the call graph, and mutually recursive groups take a fixpoint over the finite lattice of
label sets. This resolves the first open question of CORE_CALCULUS.md, Section 6, for internal labels.
Because packages are distributed as source (REVIEW A6), the compiler always sees the callee's body.

**Guarantees are constraints on the inferred set.** They follow `#[total]` and `#[never_panics]`:

| Attribute | Constraint on the effects ε of the body | Meaning |
|---|---|---|
| `#[no_alloc]` | `Alloc ∉ ε` | never touches the heap |
| `#[realtime]` | `ε ∩ {Alloc, Block, Div} = ∅`, and every loop has a static bound (Section 6) | bounded time, no heap, never waits |
| `#[never_panics]` (existing) | `Panic ∉ ε` | with this RFC, every arithmetic operation must be proved in range (Section 8) |

On a `pub` function, the attribute is a **promise**: removing it is a breaking change, and
`drics api-diff` reports it. Without the attribute, internal effects are inferred and may change between
versions. That is why a library that wants to be usable from interrupts writes `#[realtime]`.

**Function values.** Inside a `#[no_alloc]` or `#[realtime]` function, every parameter of function type
must satisfy the same constraint. This is checked at the call site, where the argument is known, so no new
syntax is needed:

```drics
#[realtime]
fn apply(samples: inout Array<I16, 64>, f: Fn(I16) -> I16) {
    for i in range(0, 64) { samples[i] = f(samples[i]) }
}

fn caller() {
    let mut s: Array<I16, 64> = Array.filled(0)
    apply(inout s, fn(x: I16) -> I16 { x.saturating_mul(2) })    // ok
    apply(inout s, fn(x: I16) -> I16 { log_list(x); x })         // E319
}
```

> **Note on `inout`.** `inout` parameters come from PLAN 4.4 (opt-in `own`, `borrow`, `inout`, following
> Hylo). This RFC needs `inout` and `borrow` in Phase 7 rather than Phase 8. The call-site spelling
> `inout s` is chosen here so that mutation is visible at the call, as required by the "visible over implicit"
> principle. RFC 0001's successor on ownership should confirm it.

### 3. Hardware effects

These labels are user-visible effects in `core.hw`, written in `uses` like `File` and `Net`:

| Label | Peripheral | Label | Peripheral |
|---|---|---|---|
| `Gpio` | digital pins | `Uart` | serial ports |
| `Adc` | analog inputs | `Can` | CAN and CAN FD |
| `Pwm` | PWM outputs, including motor drivers | `Usb` | USB device and host |
| `Timer` | hardware timers, input capture | `Radio` | Wi-Fi, BLE, LoRa, 802.15.4 |
| `I2c` | I2C buses | `Dma` | DMA channels |
| `Spi` | SPI buses | `Flash` | internal flash and EEPROM writes |

`Clock` (reading time, sleeping) is the existing effect. `Io` on a freestanding target is the debug
channel (Section 11).

**The effect says what kind of hardware a function touches. A value says which instance.** A peripheral
is a value of a `#[unique]` type (`I2cBus`, `Pin<Output>`, `PwmChannel`), passed explicitly:

```drics
type Bmp280 { addr: U8 }

/// Reads the raw 20-bit pressure value. Polled, so it is safe in `#[realtime]` code (Section 7).
#[realtime]
fn read_raw_pressure(bus: inout I2cBus, dev: Bmp280) -> Result<U32, I2cError> uses I2c {
    let mut buf: Array<U8, 3> = Array.filled(0x00)
    bus.write_read_polled(dev.addr, [0xF7], inout buf)?   // `[0xF7]` is an `Array<U8, 1>` here
    let msb = buf[0].to_u32()
    let lsb = buf[1].to_u32()
    let xlsb = buf[2].to_u32()
    Ok((msb << 12) | (lsb << 4) | (xlsb >> 4))
}
```

Both are needed. The value alone would hide hardware access inside callbacks and closures, and package
manifests could not say "this sensor driver may use `I2c` and nothing else". The effect alone could not
tell bus 0 from bus 1. The pair gives Drics its two guarantees: **a pure function cannot touch
hardware**, and **a function cannot touch a peripheral that it was not given**.

**Unique values.** A `#[unique]` type cannot be copied, so the usual rule that "values are copied" does not apply.
It can be moved (passed by value, after which the old name is unusable) or passed by `inout` or `borrow`.
Copying or using a value after a move is **E309**. This is the one exception to value semantics,
and it is limited to types that stand for a physical thing. Only `core.hw` and board packages may
declare `#[unique]` types in this RFC.

**Package manifests** (PLAN 4.2) list hardware effects like any other:

```toml
[package]
name = "bmp280"
effects = ["I2c"]          # the build fails if any function needs Gpio, Radio, Flash, ...
```

A dependency that claims to be a sensor driver and quietly writes to `Flash` or opens the `Radio` fails
to build. No embedded ecosystem has this today.

### 4. Literals and bit operations

Embedded code cannot be written without them. They are lexical changes, so the Reference gains:

- **Hexadecimal and binary integer literals:** `0xF7`, `0b1010_0000`. The type comes from the context, as
  for decimal literals (RFC 0001). A literal that does not fit the expected type is E101 with the range in
  the message.
- **Bitwise operators on unsigned fixed-width integers only:** `&`, `|`, `^`, `<<`, `>>`, and the method
  `.bit_not()`. There is no `~` prefix operator, because a second negation symbol next to `not` invites
  mistakes.
  - On a signed integer, a `Float` or a `Bool`, they are **E315**, with the fix "use `and` / `or`" for
    `Bool` and "convert with `.to_u32()`" for signed integers.
  - A shift by the width of the type or more is checked, as overflow is: it is `Panic`, or under
    `#[never_panics]` it must be proved in range (E314). `.wrapping_shl(n)` is the alternative.
  - `|` in a pattern (`"a" | "b" =>`) and `|` in an expression do not conflict, because patterns and expressions are
    parsed separately. `&&` and `||` remain L007.
- Registers are normally accessed through generated typed fields (RFC 0005, Section 4), not through bit
  operations.

### 5. The `firmware` item

There are no global variables in Drics, and that rule stays. An interrupt handler still needs state that
outlives one call. RTIC solves this with attribute macros. Drics solves it with one top-level item that
the compiler can read whole:

```drics
import board.nucleo_f411.{Peripherals, Interrupt}

firmware Thermostat on board.nucleo_f411 {
    resources(hw: Peripherals) {
        i2c: I2cBus = hw.i2c1.init(400<kHz>)
        sensor: Bmp280 = Bmp280 { addr: 0x76 }
        heater: PwmChannel = hw.tim3.ch1.pwm(1<kHz>)
        led: Pin<Output> = hw.pa5.output()
        pid: PidState = PidState.zero()
        target: Shared<F32<degC>> = Shared.new(21.0<degC>)
    }

    every 100<ms> priority 2 deadline 5<ms> =>
        control(inout i2c, sensor, inout pid, target, inout heater)
    interrupt EXTI13 priority 3 min_gap 50<ms> => on_button(target)
    task priority 1 => blink_forever(inout led)
    on_panic => heater_off(inout heater)
}
```

Rules:

- **Resources** are initialised once, in order, before interrupts are enabled. Their initialisers may
  allocate only if the package uses `alloc`.
- **Each entry is a call** whose arguments are resources or constants (E308 otherwise). So the compiler
  knows, for every resource, which handlers use it, at which priority, and in which mode (copy, `borrow`,
  `inout`, or `Shared`).
- **Ownership:** a resource passed `inout` to more than one entry is **E307**. The fix is either to give it
  one owner, or to make it `Shared<T>` and use `.lock(...)`. A resource passed by value is copied once
  per call, inside a critical section whose length is the size of the copy.
- **Locks are SRP ceilings.** `target.lock(fn(t: inout F32<degC>) { ... })` raises the interrupt
  priority to the resource's ceiling, which is the highest priority of any entry that uses it, computed at compile time.
  It cannot block and cannot deadlock (the Stack Resource Policy result that RTIC builds on), so `lock`
  is allowed in `#[realtime]` code. On a target with OS threads, `Shared.lock` may block and is `Block`.
- **Entries:**
  - `interrupt NAME priority P [min_gap T]` is a hardware interrupt. Its callee must be `#[realtime]`-compatible.
  - `every T priority P [deadline D]` is a periodic task driven by a hardware timer. Its callee must be `#[realtime]`-compatible.
  - `task priority P` is a long-running task that may suspend (Section 7).
  - `idle` runs when nothing else does. The default puts the core to sleep until the next interrupt.
  - `on_panic` is the safe-state hook (Section 10).
  - An unknown interrupt name, or one bound twice, is **E318**.
- **Entry callees are ordinary functions.** `control` is tested like any other function. The
  `firmware` item is the only place where scheduling is described.
- `firmware`, `resources`, `every`, `interrupt`, `task`, `idle`, `priority`, `deadline`, `min_gap` and
  `on_panic` are contextual words inside a `firmware` item. They are not keywords anywhere else.

```drics
#[realtime]
#[wcet(2<ms>)]
fn control(
    i2c: inout I2cBus, sensor: Bmp280, pid: inout PidState,
    target: Shared<F32<degC>>, heater: inout PwmChannel,
) uses I2c, Pwm {
    let goal = target.lock(fn(t: inout F32<degC>) -> F32<degC> { t })
    match read_temperature(inout i2c, sensor) {
        Ok(now) => heater.set_duty(pid.step(goal - now, 100<ms>)),
        Err(_) => heater.set_duty(Duty.zero()),         // fail safe: no reading, no heat
    }
}
```

### 6. Timing contracts: WCET, stack and deadlines

**Loop bounds come from code that already exists.** Under `#[realtime]`:

- `for i in range(a, b)` and `for x in xs` over an `Array<T, N>` or a `BoundedList<T, N>` are bounded:
  by `b - a`, or by `N`.
- `while` is **E302**, with the fix "rewrite as `for i in range(0, MAX) { if done { break } }`". There is
  no new loop syntax.
- A bound can be a parameter. `requires n <= 64` on the function makes the bound 64, so the contract is
  also the WCET annotation that timing tools need. Today aiT needs those bounds written in a separate file.
- Recursion is **E303**.

**`#[wcet(T)]`** states a worst-case execution time for the function on the package's target. It is checked
in one of two ways, and the build output says which:

1. **Static (`by = analysis`, the default where possible).** Board packages for simple in-order cores
   without caches (Cortex-M0/M0+/M3/M4 with zero-wait-state memory, small RISC-V cores) ship a timing model
   of cycles per instruction. The compiler sums the IR's worst path, using the loop bounds above, after
   register allocation. Exceeding the bound is **E305**, with the worst path in the message.
2. **Measured (`by = measure`).** On cores with caches or pipelines that cannot be modelled cheaply
   (Cortex-M7, Cortex-A, x86), `drics test --on-board` runs the function's tests with the cycle counter
   and records the maximum, plus a margin set in the manifest. This is honest about what it is: a
   measurement, not a bound.
   - `#[wcet]` with `by = analysis` on a target that has no timing model is **E306**, with the fix
     `#[wcet(2<ms>, by = measure)]`.
   - For certified work, the compiler exports its loop bounds and call graph in the annotation format of
     external tools.

**`#[stack(N)]`** bounds the worst-case stack of the function and everything it calls. Recursion, and calls
through function values whose possible targets are not all known, make this impossible to compute, and are
E303. Exceeding the budget is **E304**. The `firmware` item computes the whole program's stack as the sum
of the worst case at each priority level. Under SRP every task shares one stack, as in RTIC, and the
linker script is generated with that size.

**Schedulability.** From the `firmware` item the compiler knows the period or `min_gap`, the priority, and
(when every callee has `#[wcet]`) the WCET of every entry. It runs standard fixed-priority response-time
analysis, with blocking terms from the lock ceilings, and checks each `deadline`. A task set that cannot
meet its deadlines is **E320**, which names the task, its computed worst-case response time and
the entries that interfere with it. Without `#[wcet]` on every callee, the deadline is checked only at
run time.

**Run-time deadline monitor.** Each `every ... deadline D` entry arms a hardware compare channel. A miss
calls `on_panic` with `DeadlineMissed(task)`. In `debug` and `release` profiles the monitor is always on.

### 7. Suspendable tasks without `async`

REVIEW K1 decided that the compiler finds functions that can suspend from their effects, and turns exactly
those into state machines where there are no stack-switching threads. A microcontroller is such a target:

```drics
fn blink_forever(led: inout Pin<Output>) uses Gpio, Clock {
    while true {
        led.toggle()
        sleep(500<ms>)              // suspends this task; the core sleeps or runs other tasks
    }
}
```

- `task` entries may call functions that suspend (`Block` in their effects). `interrupt` and `every` entries may
  not, which is **E301**.
- Each task becomes one state machine whose size is computed at compile time, since recursion is
  forbidden in suspendable code (E303). The executor is static. It has no heap, and one queue entry per task.
- Drivers are written once. `bus.write_read` waits for the DMA-complete interrupt in a `task`, and in a
  `#[realtime]` context it is not available: there is `bus.write_read_polled` with a bounded spin and a
  `#[wcet]`. The `Block` effect tells the two apart, so this needs no second "async HAL", unlike Rust's
  `embedded-hal` and `embedded-hal-async`.

### 8. Fixed-width integers and overflow

This RFC relies on the integer types decided in REVIEW L4 (`I8`–`I64`, `U8`–`U64`, `F32`, `F64`), and on
their RFC for conversions. It adds the embedded rules:

| Operation | Behaviour | Effect |
|---|---|---|
| `a + b`, `-`, `*`, `/`, `%`, `<<` | checked: out of range stops the program | `Panic` |
| `a.wrapping_add(b)` and so on | wraps modulo 2ⁿ (CRCs, sequence numbers, timer ticks) | none |
| `a.saturating_add(b)` and so on | clamps (DSP, motor duty cycles) | none |
| `a.checked_add(b)` | `Option<T>` | none |
| `a.widening_mul(b)` | `U32 * U32 -> U64`, cannot overflow | none |

**Under `#[never_panics]`** every `+`, `-`, `*`, `/`, `%` and shift must be proved in range from the types,
the `requires` clauses, and range facts from `if` conditions, using interval analysis in the front end and
SMT for the `proved` profile later (PLAN 4.6). When the compiler cannot prove it, the error is **E314**.
The error gives three fixes as JSON edits: use `saturating_`, use `checked_` and handle `None`, or add the
`requires` clause that makes it true. This is SPARK's absence-of-runtime-errors guarantee, offered
one function at a time and with fixes that an AI agent can apply.

```drics
#[never_panics]
fn average(a: U16, b: U16) -> U16 {
    (a + b) / 2                  // E314: `a + b` can reach 131070, which does not fit in U16
}
```

**Fixed-point.** `Fix<I32, 16>` is a Q16.16 number. It is a library type in `core`, with explicit
rounding, because "no operator overloading" rules out a user-defined `*`:
`a.mul(b, Round.Nearest)`. Mixing two scales without `.rescale<...>()` is **E317**. Floats remain
available on chips that have an FPU.

### 9. Units of measure

Units follow F#: they are checked by the compiler and **erased**, so they cost nothing at run time.

```drics
import core.units.{m, s, rad, kHz, ms}

fn speed(distance: F32<m>, time: F32<s>) -> F32<m/s>
    requires time > 0.0<s>
{
    distance / time
}

fn wrong(d: F32<m>, t: F32<s>) -> F32<m> {
    d + t                        // E310: cannot add `F32<m>` and `F32<s>`
}
```

- **Unit expressions** inside `<...>` use `*`, `/` and integer powers `^`, as in `F32<m/s^2>` and
  `F32<kg*m/s^2>`. Base units are declared with `unit m`, and derived ones with `unit N = kg*m/s^2` or
  `unit km = 1000 m`. `core.units` has the SI units, plus `rad`, `deg`, `rpm`, `degC`, `percent` and the
  data units `B` and `KiB`.
- **Literals:** `3.0<m>`, `400<kHz>`. A `<` that directly follows a number literal, with no space, starts a
  unit. The formatter always puts spaces around comparison operators, so `x<3` is rewritten as `x < 3`.
  `3<x` with an unknown unit `x` is **E312** with the fix "write `3 < x`".
- **Rules:** `+`, `-` and comparisons need equal units (E310). `*` and `/` combine them. A value
  without units mixed with a value that has them is **E311**, with two fixes: give the plain value a unit
  (`* 1.0<m>`), or drop the unit explicitly (`.raw()`). Converting between units of the same dimension is
  explicit, `d.to<km>()`. Between different dimensions it is **E313**.
- **Radians are a base unit, not a plain number.** SI treats angles as dimensionless, but a
  degrees-and-radians mix-up is a classic robotics bug. So `sin` takes `F32<rad>`, and `deg` converts to
  `rad` explicitly.
- **Generic units:** `fn integrate<unit u>(x: F32<u>, dt: F32<s>) -> F32<u*s>`. Unit variables are
  declared with `unit` in the type parameter list, so they never look like type or effect variables.
- **Time is in units too:** `Duration` is `I64<ns>`, and `sleep(500<ms>)` and `every 100<ms>` take it.
  `now_ms() -> Int` stays for compatibility, and `now() -> Instant` is added.

### 10. Panics on a microcontroller

REVIEW K3 decided that a panic aborts the process. On a freestanding target, "the process" is the device:

1. The `on_panic` entry of the `firmware` item runs, with interrupts disabled. It is checked as
   `#[realtime]` and `#[never_panics]`, and it should put the actuators in a safe state.
2. The panic message and location are written to the debug channel (Section 11), and to a reserved RAM
   area that survives a reset.
3. The device resets. On the next boot, `Reset.reason()` returns `Panic(location)` or `DeadlineMissed(task)`.

### 11. Small binaries

- **No formatting in the binary.** On a freestanding target, `print` and string interpolation for
  `Io` compile to a format-string index plus raw arguments. The host tool (`drics monitor`) decodes them
  using the strings kept in the ELF file. This is the technique that `defmt` uses in Rust. In Drics it needs no
  macros, because interpolation is syntax. Formatting code is a known cause of large embedded Rust
  binaries.
- `core` has no unwinding (K3), and only the panic location and message index are stored.
- **Targets for the Phase 7 exit:** a blinky under 2 KiB of flash, and the thermostat above under 16 KiB,
  on Cortex-M4, measured in CI on every change, with the size reported per function.

### 12. Arenas and bounded collections

| Type | Storage | Behaviour when full |
|---|---|---|
| `Array<T, N>` | inline, fixed length | not applicable |
| `BoundedList<T, N>` | inline, length up to `N` | `push` returns `Result<Unit, Full>` |
| `BoundedStr<N>` | inline UTF-8, up to `N` bytes | `push_str` returns `Result` |
| `Pool<T, N>` | inline slots plus generation counters | `insert` returns `Result<Handle<T>, Full>` |

All of them are values: assigning one copies it, so they need no reference counting. `Pool` gives graphs and
linked structures with indices instead of references, the "arena with indices" that REVIEW L5 suggests
for cycles. A stale `Handle` returns `None` because of the generation counter (the idea behind Vale's
generational references, applied to indices).

**Scoped arenas use the existing capability mechanism.** `Alloc` is a label, so a block can provide it
(rule *With* in CORE_CALCULUS.md):

```drics
#[no_alloc]
fn parse_packet(raw: borrow Bytes) -> Result<Reading, ParseError> {
    let mut scratch: Array<U8, 512> = Array.filled(0)
    with Alloc = Arena.on(inout scratch) {
        let fields = raw.split(0x2C)          // allocates in `scratch`, not the heap
        Reading.from_fields(fields)
    }
}
```

The block's effects lose `Alloc`, so `parse_packet` is `#[no_alloc]`. The block's result must not refer to
arena memory. This is checked with a built-in bound `Inline`, which covers integers, floats, `Bool`, `Array`, the
`Bounded*` types, and records and enums made only of those. A result that is not `Inline` is **E316**,
with the fix "copy it into a `BoundedList` before the block ends". This gives regions without
lifetime annotations. The price is one copy at the boundary.

### New error codes

| Code | Message | Fix |
|---|---|---|
| E300 | `{fn}` is `#[no_alloc]` (or `#[realtime]`) but may allocate: `{path}` | the call path to the allocating operation, and the non-allocating alternative (`BoundedList`, `Array`, arena) |
| E301 | `{fn}` may block (`{op}`), which is not allowed in `{context}` | use the `_polled` variant, or move the call to a `task` entry |
| E302 | loop without a static bound in a `#[realtime]` function | `for i in range(0, MAX) { if done { break } }`, or add `requires n <= MAX` |
| E303 | recursion in `{fn}`, which must have a bounded stack | rewrite as a loop, or use an explicit `BoundedList` as a stack |
| E304 | worst-case stack of `{fn}` is `{n}` bytes, more than its budget of `{budget}` | the deepest call path, largest frame first |
| E305 | worst-case time of `{fn}` is `{t}`, more than its `#[wcet]` of `{bound}` | the worst path, with the cycles of each part |
| E306 | `#[wcet]` by analysis is not available: target `{target}` has no timing model | `#[wcet(T, by = measure)]` |
| E307 | resource `{r}` is changed by `{a}` and `{b}` | give it one owner, or make it `Shared<T>` and use `.lock` |
| E308 | `{arg}` in a `firmware` entry is not a resource or a constant | declare it in `resources` |
| E309 | `{name}` is a unique hardware value and was already moved (or is copied here) | pass it `inout` or `borrow` |
| E310 | cannot `{op}` `{t1}` and `{t2}`: the units differ | convert with `.to<{unit}>()` if they have the same dimension |
| E311 | `{t1}` has no unit but `{t2}` has unit `{u}` | `* 1.0<{u}>`, or `.raw()` to drop the unit |
| E312 | unknown unit `{u}` | "did you mean" among units in scope; for `3<x>`, "write `3 < x`" |
| E313 | cannot convert `{u1}` to `{u2}`: different dimensions (`{d1}` and `{d2}`) | — |
| E314 | `{expr}` may overflow `{type}` in `#[never_panics]` function `{fn}` | `saturating_…`, `checked_…`, or the `requires` clause that bounds it |
| E315 | `{op}` works only on unsigned integers, not `{type}` | `and`/`or` for `Bool`; `.to_u32()` for signed integers |
| E316 | the result of a `with Alloc = …` block refers to arena memory | copy it into an `Inline` type before the block ends |
| E317 | cannot combine `Fix<{a}>` and `Fix<{b}>` | `.rescale<...>()` |
| E318 | unknown interrupt `{name}` on `{board}` (or bound twice) | "did you mean" among the board's interrupts |
| E319 | function value passed to `{fn}` may `{effect}`, which `#[{attr}]` forbids | the effect's source in the function value |
| E320 | task set not schedulable: `{task}` can take `{r}`, more than its deadline `{d}` | the entries that interfere with it, and their WCETs |

E321–E339 are reserved for this RFC's follow-ups.

### Effect rules

These are the changes to CORE_CALCULUS.md (trusted base, so Hardik must approve them):

1. **Labels.** Add the user-visible labels `Gpio | Adc | Pwm | Timer | I2c | Spi | Uart | Can | Usb |
   Radio | Dma | Flash`, and the internal labels `Alloc | Block`.
2. **Internal labels are inferred**, as `Panic` and `Div` already are. The surface rule [effects.propagate]
   ("effects are taken from declarations, not inferred") stays true for user-visible labels. Internal labels are
   computed by a fixpoint over the call graph.
3. **Guarantees are constraints:** `#[no_alloc]` is `Alloc ∉ ε`, and `#[realtime]` is
   `ε ∩ {Alloc, Block, Div} = ∅`, plus the syntactic loop-bound rule.
4. **Rule *With* applies to `Alloc`.** `with Alloc = Arena.on(b) in t` has the effects
   `(ε \ {Alloc}) ∪ eff(Arena)`, and `eff(Arena) = ∅`. The extra side condition is that the result type is
   `Inline`.
5. **Theorem 3 (effect safety) covers the new labels with no change to the proof**, since they are ordinary labels.
   A new **Theorem 7 (no allocation)** follows from it: a well-typed term whose effects do not contain `Alloc`
   performs no allocator operation. For this to hold, every allocating primitive of the IR must be labelled
   `Alloc`, which is the same audit that Theorem 6 already needs.

## Checklist (all required before acceptance)

- [x] **Principles:** every guarantee is visible in the source (an attribute or a `uses` label). There is one
  way to write loops, locks and units. Handlers are ordinary functions that can be checked locally. Every
  new error has a fix.
- [ ] **Reference:** new chapters `embedded.md` (firmware, timing) and `units.md`, and changes to
  `lexical.md` (hexadecimal and binary literals, bitwise operators) and `effects.md` (internal labels).
- [ ] **Proof:** CORE_CALCULUS.md gains the labels, the constraint attributes, and Theorem 7. Units need
  their own small model (unification over an abelian group, as F# does), which is outside the effect calculus.
- [ ] **AI:** a new DricsBench tier "embedded" of 15 tasks (drivers, CRC, PID, ring buffers, unit
  conversions, a `firmware` item), run against a simulator board. It is measured against the same tasks in
  embedded Rust and C, and against EmbedBench-style tasks.
- [x] **Compatibility:** nothing that checks today changes. `0x…` literals and `&` were errors before.
- [ ] **Cost:** inferring internal effects is linear in the call graph. Computing WCET and stack is linear in
  IR size. Units add one unification per arithmetic operation. Binary size is measured in CI.
- [ ] **Security:** `#[unique]` and `Unsafe` HAL blocks must be audited. The question is whether a board package can lie
  about a peripheral's effect label. It can, which is why board packages that discharge `Unsafe` must be
  explicitly allowed (RFC 0005, Section 2).

## Implementation plan

1. **Now, in the prototype (before RFC 0001 lands):** infer `Alloc` for `List` and `Map` literals,
   `push`, `insert`, `+` on `Str` and interpolation, and add `#[no_alloc]` with E300. This exercises the
   internal-effect machinery on today's interpreter with no new types.
2. **With RFC 0001:** units of measure (E310–E313), and the fixed-width integers with hexadecimal and binary
   literals and bitwise operators (E314 in its run-time-check form, E315).
3. **Phase 2:** the IR labels `Alloc` and `Block` on primitives. Stack and WCET analysis on the IR for one board.
4. **Phase 7:** `firmware`, SRP ceilings, the static executor, board packages, `drics flash`, and
   `drics monitor`.

## Alternatives

- **Crate-level `no_std` (Rust).** It is coarse: one allocating helper anywhere excludes the whole crate,
  and the absence of allocation in one function is never stated. Rejected. Per-function constraints are
  cheap, given that effects are already tracked.
- **Making `Alloc` a user-visible effect written in `uses`.** It is more explicit, but almost every
  ordinary function allocates, so `uses Alloc` would appear on most signatures in server code. That would
  be the busywork that PLAN Section 7 warns about. Inferring it and promising its absence with an attribute keeps server code
  unchanged.
- **A whole-program Ravenscar-style profile (Ada).** It is simpler, but it forbids allocation in start-up code and in
  the non-real-time half of a mixed program. Rejected: Drics can be exact per function.
- **Attribute macros on handlers (RTIC).** Drics has no macros by design. The `firmware` item gives the
  same analysis, and its entries are plain calls that can be read and tested.
- **`async`/`await` (Embassy).** It colours functions and duplicates the HAL into a blocking version and an async
  version. The effect-driven transform gives the same state machines and static memory.
- **One `Hw` effect instead of twelve labels.** It is simpler, but it loses "this driver touches only
  I2C", which is the point of the feature. Twelve labels still form a fixed, small, built-in set.
- **Units as library newtypes (`uom` in Rust).** These work, but they give error messages about generic types
  instead of units, and each library invents its own. Units in the compiler give E310 with a fix.
- **Do nothing until Phase 7.** The prototype step (E300) costs little and tests the internal-effect idea
  early, and units are worth having for servers too. Rejected.

## Open questions

1. Should `Alloc` be split into "allocates" and "frees", so that code that drops a value passed in
   can be `#[no_alloc]` with a deferred free?
2. Temperature is affine: `degC + degC` is meaningless, but `degC - degC` is a temperature difference.
   Does Drics model affine units (`Point<degC>` and `Delta<K>`), or allow only kelvin in arithmetic?
3. Is `3.0<m>` (directly attached, as in F#) the right literal form, or `3.0 m`? Measure both on
   DricsBench before deciding.
4. Can `#[unique]` be opened to user types (file handles, sockets) after this RFC, or does it
   stay hardware-only?
5. Which timing model format do board packages ship, and who validates it against hardware?
6. Multicore microcontrollers (RP2040, ESP32-S3): does each core get its own `firmware` item, with
   `Shared<T>` the only link between them?
