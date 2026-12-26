# RFC 0002: Concurrency through effects: colourless tasks, scopes, cancellation and supervision

- **Status:** draft. **Staging, December 26, 2026:** 1.0 covers every field (PLAN.md, "The 1.0
  scope"), so the phases this RFC names are all 1.0 work, in small 0.9.x steps; the tasks are track
  B of docs/TASKS.md.
- **Area:** language, standard library, runtime
- **Edition:** no. Every program that checks today keeps its meaning. This RFC adds one effect label
  (`Task`), one internal inferred label (`Wait`), standard-library types and five error codes.

## Summary

Drics gets concurrency **without `async`, without `await` and without function colouring**, and
without losing what the signature says. The compiler already knows which functions can wait,
because waiting only happens through effects (`Net`, `File`, `Db`, `Clock`, `Task`). This RFC makes
that knowledge an internal effect, `Wait`, which the programmer never writes and the compiler uses for
the web state-machine transform (review K1), for cancellation points, and to reject a lock held while
waiting.

On top of that:

1. **Structured concurrency only.** Tasks are spawned into a `Scope`, and `scope` returns only when all
   of its tasks have finished. A `Scope` or task `Handle` cannot escape (E200). There is no detached spawn.
2. **Pure parallelism is still pure.** A scope whose tasks are pure is pure, and gives the same result as
   running the tasks one after another. `par_map` needs no effect.
3. **Cancellation is capability revocation.** Each task receives its capabilities from its scope. When a
   scope is cancelled, its capabilities are revoked: the next `Net`, `File`, `Db`, `Clock.sleep` or
   `Task` operation returns `Err(Cancelled)`, which `?` propagates. This is Go's `context.Context`,
   passed automatically and impossible to forget, with no unwinding (review K3 stays as decided).
4. **Channels and actors** for communication. Only operations whose result depends on scheduling
   (channels, `select`, `race`, `cancel`) need the new effect `Task`.
5. **Supervision of results, not crashes.** A supervisor restarts a child that returns `Err`, with
   OTP-style strategies. Panics still abort the process in 1.0 (review K3). Because state is a value,
   a supervisor can restart a child from its **last good state**, not only from scratch.
6. **Deterministic simulation testing for free.** The scheduler, the clock and the network are
   capabilities, so a test can replace them: `test "..." with Task = Sim.seed(7) { ... }` runs every
   interleaving decision from a seed, and `drics test --sim 1000` explores 1,000 schedules.
7. **Data races are impossible** in safe code, as already decided (review K6): values are copied, function
   literals capture copies, and only `Send` values cross tasks.

This is Phase 3 of [PLAN.md](../docs/PLAN.md) ("lightweight tasks with guard-paged stacks, structured
concurrency, shared reference counts"). The typing parts can be prototyped in the interpreter, with tasks
run sequentially, before any native runtime exists.

## Motivation

Every mainstream answer to concurrency costs something that Drics's principles forbid.

- **Function colouring (Rust, TypeScript, Kotlin, Swift, Dart, Python).** `async` functions can only be
  awaited from `async` functions, so libraries ship two versions, and an AI must know which colour each
  function has. Rust adds `Send` bounds on futures, pinning, and cancellation by dropping a future at any
  `.await`, which the compiler cannot check ("cancel safety").
- **No colour but no structure (Go).** Goroutines are easy, but they leak: Go 1.26 added an experimental
  goroutine-leak profile, made generally available in 1.27, because leaks are common in production.
  Cancellation is a `ctx context.Context` parameter that every function must thread by hand, and that
  is easy to drop.
- **Isolation with a VM (Erlang, Elixir, Gleam).** Supervision trees are the best fault-tolerance story in
  the industry, but they rest on per-process heaps and a VM that Drics does not have (review K3).
- **Checked data races with friction (Swift 6).** Swift's strict concurrency finds races at compile time,
  but migrations took months and teams reach for `@unchecked Sendable` to make code compile.

Drics already has the pieces to do better: effects say which functions can wait, effect variables make
`spawn` and `scope` exactly as effectful as what they run, capabilities are values that can be revoked or
faked, and value semantics leaves almost nothing to race on.

### What goes wrong today

The prototype has no tasks. A program that must fetch two users has to do it in sequence:

```drics
fn load_pair(a: Int, b: Int) -> Result<Pair, NetError> uses Net {
    let first = fetch_user(a)?     // waits
    let second = fetch_user(b)?    // waits again, although it does not depend on `first`
    Ok(Pair { first: first, second: second })
}
```

## Design

### 1. Waiting is an internal effect: `Wait`

`Wait` joins `Panic` and `Div` as an **internal, inferred** label (CORE_CALCULUS.md, Section 1). It is
never written in `uses`. An operation has `Wait` when it can suspend the task:

| Operation | Visible effect | Also has `Wait` |
|---|---|---|
| `fetch`, socket and HTTP operations | `Net` | yes |
| `read_file`, `write_file` and the like | `File` | yes |
| database queries | `Db` | yes |
| `sleep(d)` | `Clock` | yes |
| `now_ms()` | `Clock` | no |
| `print`, `eprint` | `Io` | no (console output is treated as non-suspending) |
| `h.join()`, channel `send` and `recv`, `select` | `Task` (except `join`, which is pure) | yes |
| any call to a function whose inferred effects include `Wait` | its effects | yes |

What the compiler does with `Wait`:

- **Native targets:** nothing special. Tasks run M:N on reserved, guard-paged stacks (review K4), and a
  waiting operation parks the task.
- **Web without JSPI:** exactly the functions with `Wait` are turned into state machines (review K1).
  Pure code and code that only prints are never transformed and pay nothing.
- **Cancellation points** are exactly the operations with `Wait` (Section 4).
- **Locks:** holding a `Shared<T>` lock across an operation with `Wait` is error E202 (Section 6).
- **Contracts and `#[realtime]`** exclude `Wait`, as they exclude `Div` and `Panic`.

The programmer sees one rule: *a function that uses `Net`, `File`, `Db`, `Clock` or `Task` may wait.*
There are no coloured functions to choose between, and no second version of any library.

### 2. Scopes and tasks

The standard library module `task` provides:

```drics
fn scope<T>(body: Fn(Scope) -> T uses e) -> T uses e
fn try_scope<T, E>(body: Fn(Scope) -> Result<T, E> uses e) -> Result<T, E> uses e

// methods on Scope
fn spawn<T>(s: Scope, work: Fn() -> T uses e) -> Handle<T> uses e

// methods on Handle<T>
fn join<T>(h: Handle<T>) -> T                       // pure: waiting is not observable
fn cancel<T>(h: Handle<T>) uses Task
```

- `scope(body)` runs `body` with a fresh `Scope`, then waits for every task spawned into it, and only
  then returns `body`'s result. A task cannot outlive its scope.
- `try_scope(body)` is the fail-fast form. Each task spawned into it must return
  `Result<_, E>` (E204). The first task to return `Err` cancels its siblings, and `try_scope` returns
  that `Err` once they have all stopped.
- `s.spawn(work)` starts `work` as a new task. **Its effects are `work`'s effects**, through an effect
  variable, so spawning pure work is pure, and spawning `Db` work needs `uses Db`.
- `h.join()` waits for the task and returns its value. If the task panicked, the process has already
  aborted (review K3), so `join` never fails.

The example from the motivation:

```drics
fn load_pair(a: Int, b: Int) -> Result<Pair, NetError> uses Net {
    try_scope(fn(s: Scope) -> Result<Pair, NetError> uses Net {
        let first = s.spawn(fn() -> Result<User, NetError> uses Net { fetch_user(a) })
        let second = s.spawn(fn() -> Result<User, NetError> uses Net { fetch_user(b) })
        Ok(Pair { first: first.join()?, second: second.join()? })
    })
}
```

The function literals capture copies of `a` and `b` (README, "Closures copy"), so nothing is shared
between the tasks. The literals spell out their effects because the current rule requires it
(bench/RESULTS.md, run 3, task 050). If that rule changes to infer a literal's effects from its body,
the example shrinks to `s.spawn(fn() { fetch_user(a) })`; see open question 1.

**Pure parallelism:**

```drics
// No `uses`: this is a pure function, and it runs on every core.
fn par_map<T, U>(xs: List<T>, f: Fn(T) -> U) -> List<U> {
    scope(fn(s: Scope) -> List<U> {
        let handles = xs.map(fn(x: T) -> Handle<U> { s.spawn(fn() -> U { f(x) }) })
        handles.map(fn(h: Handle<U>) -> U { h.join() })
    })
}

test "par_map keeps order" {
    expect par_map([1, 2, 3], fn(x: Int) -> Int { x * 10 }) == [10, 20, 30]
}
```

The runtime may run the tasks of a pure scope in parallel, in sequence, or in batches (work stealing
with a cut-off for tiny tasks). The result is the same either way: that is Theorem 7 below.

### 3. Scoped values cannot escape: E200

`Scope` and `Handle<T>` are **scoped types**. A value of a scoped type may be:

- a local variable or a parameter;
- captured by a function literal that is passed directly to `spawn` on the same scope, or to `scope`'s
  body;
- stored in a local `List` that does not leave the function (as `handles` above).

It may not be returned from the scope's body, stored in a record or enum field, put in a `Map`, sent on a
channel, or captured by any other function literal. This is a syntactic check on the body of each
function, in the style of Effekt's second-class capabilities. It needs no lifetimes.

```drics
fn leak() -> Handle<Int> {
    scope(fn(s: Scope) -> Handle<Int> {
        s.spawn(fn() -> Int { 42 })        // E200
    })
}
```

```
error[E200]: a `Handle<Int>` cannot leave the scope it was spawned in
  --> leak.drc:3:9
   | the task would outlive `scope`, which waits for it
   = fix: return the value instead: `s.spawn(fn() -> Int { 42 }).join()`, and change the type to `Int`
```

### 4. Cancellation is capability revocation

Each effect is an implicit capability (review L2). When a task is spawned, it receives **child
capabilities** derived from its scope's capabilities. Cancelling a task, or a scope, **revokes** its
child capabilities, and everything spawned from them.

- An operation with `Wait` on a revoked capability returns `Err` with the standard error
  `Cancelled`, at once and without performing the operation.
- Every standard error type for a waiting operation has a `Cancelled` variant and an
  `impl From<Cancelled>`, so `?` propagates cancellation with no extra code (review L3).
- Operations without `Wait` (`print`, `now_ms`, pure code) are not interrupted. A long pure loop is not
  cancellable; it can call `task.checkpoint()?`, which needs `Task`.
- `sleep(d)` returns `Result<Unit, Cancelled>`.

Deadlines are cancellation on a timer:

```drics
fn timeout<T>(limit: Duration, work: Fn() -> T uses e) -> Result<T, Cancelled> uses Clock, e
fn race<T>(work: List<Fn() -> T uses e>) -> T uses Task, e     // first to finish wins; the rest are cancelled
```

```drics
fn price_with_fallback(sku: Str) -> Result<Int, NetError> uses Net, Clock {
    match timeout(millis(300), fn() -> Result<Int, NetError> uses Net { fetch_price(sku) }) {
        Ok(result) => result,
        Err(_) => Ok(cached_price(sku)),    // the slow request was cancelled and cleaned up
    }
}
```

Why this design:

- **No unwinding.** A cancelled task stops by returning `Err` through ordinary `?`. Review K3
  (panics abort; no unwinding in 1.0) is untouched.
- **Cannot be forgotten.** In Go, a function that does not take `ctx` cannot be cancelled. In Drics the
  cancellation token *is* the capability, so every function that can wait is cancellable.
- **Cancellation is visible in the types.** The `Err(Cancelled)` path is a normal `Result`, so exhaustive
  `match` and `?` already cover it. Rust's "dropped at any `.await`" problem does not exist: a task is
  only ever stopped at an operation that returns `Result`.
- **It is the same mechanism for requests.** In RFC 0003, an HTTP server runs each request in its own
  task. When the client disconnects, the request's capabilities are revoked, so its database query and
  outgoing calls stop.
- **The calculus needs no change for it.** CORE_CALCULUS.md already models `op_ℓ` as returning an
  arbitrary result of the right type; `Err(Cancelled)` is one of them.

### 5. Channels, `select` and the `Task` effect

Pure task trees are deterministic. Communication between running tasks is not: the order in which
messages arrive depends on scheduling. That is what the new effect `Task` marks.

```drics
fn channel<T>(capacity: Int) -> Chan<T>           requires capacity > 0
// methods on Chan<T>
fn send<T>(c: Chan<T>, value: T) -> Result<Unit, Closed> uses Task      // waits when full
fn recv<T>(c: Chan<T>) -> Option<T> uses Task                            // None once closed and empty
fn close<T>(c: Chan<T>) uses Task
```

- `Chan<T>` is a **handle**, like `Shared<T>`: copying it shares the channel. `T` must be `Send` (E201).
- All channels are **bounded**, so a fast producer waits instead of exhausting memory. There is no
  unbounded channel (one way).
- When the last copy of a channel's handle is dropped, reference counting closes it, deterministically.
- `select` waits on several channels:

```drics
fn pump(jobs: Chan<Job>, stop: Chan<Unit>) -> Result<Int, DbError> uses Task, Db {
    let mut done = 0
    while true {
        match select([jobs.on_recv(), stop.on_recv()]) {     // returns the index and value of the first ready arm
            Ready(0, Some(job)) => { save(job)?; done = done + 1 },
            _ => break,
        }
    }
    Ok(done)
}
```

`select` returns an enum, so the existing exhaustiveness check (E009) applies to it. Typed arms that
return different types per channel need generics over lists of channels, and are deferred (open
question 3).

**`Task` is the only new user-visible effect.** It is a capability like the others, which is what makes
deterministic simulation possible (Section 8).

### 6. Shared state, `Send` and E201, E202

Review K6 decided the rules: `Send` is auto-derived; a value is `Send` if it is immutable or a
`Shared<T>` with a lock; relaxed atomics need `Unsafe`. This RFC adds the checks that enforce them at
task boundaries:

- **E201:** a value that is not `Send` is captured by a function literal passed to `spawn`, or sent on a
  channel. In practice the only non-`Send` types are `Weak<T>`, foreign handles marked `!Send`, and
  types that contain them, because ordinary values are copied.
- **E202:** a `Shared<T>` lock is held across an operation with `Wait`. A lock held while waiting on the
  network is the classic cause of latency collapse and deadlock, and Rust programs hit it as
  "`MutexGuard` held across an `.await`". Drics knows every waiting operation from effects, so it
  rejects it outright.

```drics
fn bump(hits: Shared<Map<Str, Int>>, page: Str) -> Result<Unit, NetError> uses Net {
    hits.with_lock(fn(m: Map<Str, Int>) -> Map<Str, Int> uses Net {
        report(page)?                                   // E202
        m.insert(page, m.get(page).unwrap_or(0) + 1)
    })
}
```

```
error[E202]: `report` can wait (it uses `Net`), and it is called while the lock on `hits` is held
   = fix: move the call out of `with_lock`: call `report(page)?` before `hits.with_lock(...)`
```

`with_lock` takes a function from the old value to the new one, so a lock cannot be forgotten and
cannot be held after the function returns. Leveled locks against deadlock (PLAN 4.5, from Rattle) are
later work and get their own RFC.

### 7. Actors and supervision

An actor is a task that owns a state value and handles one message at a time. It is a library pattern,
not syntax, so it needs no new grammar:

```drics
enum CounterMsg {
    Add(Int),
    Get(Reply<Int>),           // Reply<T> is a one-shot channel back to the caller
}

// The handler is a plain function from state and message to the new state.
fn counter(state: Int, msg: CounterMsg) -> Result<Int, Str> uses Task {
    match msg {
        Add(n) => Ok(state + n),
        Get(reply) => { reply.send(state); Ok(state) },
    }
}

fn main() -> Result<Unit, ActorError> uses Io, Task {
    scope(fn(s: Scope) -> Result<Unit, ActorError> uses Io, Task {
        let c = actor.start(s, 0, counter)              // Addr<CounterMsg>
        c.send(Add(5))?
        let n = c.ask(fn(r: Reply<Int>) -> CounterMsg { Get(r) })?
        print("count: ${n}")
        c.stop()
        Ok(())
    })
}
```

- Because the handler is an ordinary function, it is tested with no runtime:
  `expect counter(1, Add(2)) == Ok(3)`.
- The state is a value, so nothing outside the actor can see or change it.

**Supervision.** A supervisor is an actor that starts children and restarts them by a policy:

```drics
fn run_workers() -> Result<Unit, SupervisorError> uses Net, Db, Task, Clock {
    supervise(Policy {
        strategy: OneForOne,               // or OneForAll, RestForOne, as in OTP
        max_restarts: 5,
        within: seconds(10),
        restart_from: LastGoodState,       // or Init
    }, [
        child("ingest", fn() -> Result<Unit, IngestError> uses Net, Task { ingest_loop() }),
        child("indexer", fn() -> Result<Unit, DbError> uses Db, Task { index_loop() }),
    ])
}
```

- A child **fails** when it returns `Err`. A supervisor never catches a panic: in 1.0 a panic aborts the
  process, and servers rely on process supervision (systemd, Kubernetes), as review K3 decided.
- **`restart_from: LastGoodState`** is new. An actor's state is an immutable value, and keeping the
  previous one costs one reference count, so a supervisor can restart a failed actor with the state it
  had before the message that failed, and drop that message to a dead-letter channel. In OTP a restart
  always loses state.
- Supervisors live in a `Scope`, so a supervision tree is also a structured-concurrency tree: stopping
  the top stops everything below it, and nothing leaks.

### 8. Deterministic simulation testing

Every source of non-determinism in a Drics program is a capability: `Task` (scheduling), `Clock`,
`Random`, `Net`, `File`, `Db`. The test fakes from review L2 can therefore replace all of them at once:

```drics
test "two writers never lose an update" with Task = Sim.seed(7), Clock = Sim.clock() uses Task, Clock {
    let total = Shared(0)
    scope(fn(s: Scope) uses Task {
        s.spawn(fn() uses Task { add_twice(total) })
        s.spawn(fn() uses Task { add_twice(total) })
    })
    expect total.read() == 4
}
```

- `Sim.seed(n)` is a scheduler that makes every interleaving choice, every `select` and every timer from a
  seed. A failure prints the seed, and rerunning with it reproduces the failure exactly.
- `drics test --sim 1000` runs each simulation test with 1,000 seeds, and reports the smallest failing seed.
- `Sim.clock()` is virtual time: `sleep(hours(1))` returns at once, in order with the other timers.
- `Sim.net()` can drop, delay and reorder messages.

This is the testing method that FoundationDB and TigerBeetle built by hand around one codebase. Drics
gets it from the effect system, for every program, because no code can reach the clock or the scheduler
except through a capability.

### Effect rules

New labels, in CORE_CALCULUS.md, Section 1:

```
labels  ℓ ::= ... | Task                     (user-visible)
              ... | Wait                     (internal, inferred, like Panic and Div)
```

New typing rules (sketch):

```
          Γ ⊢ body : Scope →ε T ! ε₁
(Scope)  ─────────────────────────────────────
          Γ ⊢ scope(body) : T ! ε₁ ∪ ε

          Γ ⊢ s : Scope    Γ ⊢ w : () →ε T ! ε₁    fv(w) ⊆ Send
(Spawn)  ─────────────────────────────────────────────────────────
          Γ ⊢ s.spawn(w) : Handle<T> ! ε₁ ∪ ε

          Γ ⊢ h : Handle<T> ! ε₁
(Join)   ──────────────────────────────
          Γ ⊢ h.join() : T ! ε₁ ∪ {Wait}

(Wait)   op_ℓ has Wait in its effect when ℓ ∈ {Net, File, Db, Task} or op is Clock.sleep
```

- A contract `P` must still have effect `∅`, which now also excludes `Wait`.
- The scoped-type restriction (E200) is a side condition on `Scope` and `Handle` that the core
  expresses as "values of these types are not first-class": they cannot appear in the result type of
  `scope`'s body.

New theorems, added to CORE_CALCULUS.md, Section 4:

7. **Deterministic parallelism.** If `scope(body)` type-checks with effect `ε ⊆ {Panic, Div, Wait}`, then
   it evaluates to the same value as `body` with every `s.spawn(w)` replaced by an immediate call
   `w()` and every `join` by the identity.
8. **Effect safety under concurrency.** Theorem 3 holds for every task: each operation performed by a
   task spawned with `w : () →ε T` is in `ε`. This needs a concurrent semantics (interleaving of task
   traces) in the model.
9. **No data races** (stated, proved in the memory model later): two tasks never access the same mutable
   location unless through one `Shared<T>` lock. It rests on value semantics and on `Send`, which the
   current core does not model (CORE_CALCULUS.md, Section 5, "out of scope").

### New error codes

| Code | Message | Fix |
|---|---|---|
| E200 | a `{type}` cannot leave the scope it was created in | return the joined value instead, or move the work into the scope |
| E201 | `{name}` has type `{type}`, which is not `Send`, so it cannot be shared with another task | copy the data into a plain value, or wrap it in `Shared(...)` |
| E202 | `{call}` can wait (it uses `{effect}`), and it runs while the lock on `{name}` is held | move the call before or after `with_lock` |
| E203 | the task's result is a `Result` and it is never used, so its error would be lost | `let r = h.join()?`, or use `try_scope` |
| E204 | every task in `try_scope` must return `Result<_, {E}>`; this one returns `{type}` | wrap the value in `Ok(...)`, or use `scope` |

E003 (missing effect) covers a missing `Task`, with the fix "add `uses Task`", and E025 covers an
effectful function passed where a pure one is expected, as today. Codes E205 to E229 are reserved for
later concurrency features (leveled locks, typed `select`).

## Implementation plan

1. **Prototype (interpreter, now):** add `Task` to `EFFECTS`; implement `scope`, `spawn` and `join` by
   running tasks in sequence when `join` or the end of the scope is reached; implement channels with a
   deterministic queue. This is enough to check the types, effects, E200 to E204, and the examples, and to
   write DricsBench tasks that use them.
2. **`Sim` scheduler in the interpreter:** a seeded scheduler that switches tasks at every `Wait`
   operation. This gives deterministic simulation testing before any native runtime.
3. **Phase 2 (native):** thread-local reference counts, and mark-on-send when a value crosses a task (K2).
4. **Phase 3 (1.0):** the M:N scheduler with guard-paged stacks (K4), revocable capabilities,
   `timeout`, `race`, `select`, actors and `supervise`.
5. **Phase 4 (web):** the `Wait`-driven state-machine transform, or JSPI where the browser has it.

## Checklist (all required before acceptance)

- [x] **Principles:** no keyword for async (one way); effects of `spawn` are visible through effect
  variables (visible over implicit); E200 is local to one function body (local reasoning); every new
  error has a fix (the compiler teaches).
- [ ] **Reference:** a new chapter, `concurrency.md`, with a paragraph per rule above.
- [ ] **Proof:** CORE_CALCULUS.md gains `Task` and `Wait`, the Scope, Spawn and Join rules, and theorems 7 and 8;
  theorem 9 waits for the memory model.
- [ ] **AI:** DricsBench tier 3 tasks: fan-out with `try_scope`, a timeout with a fallback, a bounded
  worker pool with a channel, a supervised actor. Measure pass@1 and the feedback rate.
- [x] **Compatibility:** nothing existing changes. `Task` was not a valid effect name before (E010).
- [ ] **Cost:** pure code pays nothing; native code pays a task switch per wait; web code pays a state
  machine only in `Wait` functions. Measure the state-machine transform's code size in Phase 4.
- [x] **Security:** no new way to escape effects. A task's effects are bounded by its function literal's
  type, and a capability cannot be stored in a global (there are none) or outlive its scope.

## Alternatives

- **`async`/`await` (Rust, TypeScript, Swift, Kotlin `suspend`).** Explicit suspension points are
  readable, but split every library in two and make AI models track colours. Rejected: effects already
  give the compiler the colour, so making the programmer write it again breaks "one way".
- **A user-visible `Async` effect.** Honest, but it becomes `uses Net, Async` on almost every server
  function, which is busywork, and every `Net` function is already known to wait. Rejected in favour of
  the internal `Wait`.
- **Unstructured `go f()` (Go).** Simple, and the source of goroutine leaks. Rejected: Drics's
  principle of local reasoning requires that a function's tasks finish before it returns.
- **Algebraic effect handlers for concurrency (OCaml 5, Koka, Effekt).** Powerful, and the most general
  way to write schedulers in a library. Handlers were ruled out of scope (PLAN 2.2, review L2). The
  capability design gives fakes and simulation without them.
- **Erlang-style process isolation now.** It would make supervision catch panics, but needs a heap per
  task or unwinding, which review K3 rejected for 1.0. Kept as a post-1.0 option, with supervision's API
  designed so that catching panics can be added without breaking code.
- **Cancellation by exception (Kotlin, Swift, Java).** Requires unwinding (K3) and hides an exit path.
  Rejected for capability revocation, which returns ordinary `Err` values.
- **Do nothing.** Then Drics has no answer for servers, which are the target of 1.0.

## Open questions

1. **Effects of function literals.** This RFC makes function literals very common (`spawn`, `scope`,
   `timeout`, `child`). bench/RESULTS.md (run 3, task 050) asks whether a literal without `uses` should get
   its effects from its body. This RFC recommends **yes** for literals passed directly as an argument to
   a parameter with an effect variable, because the enclosing function's `uses` still bounds them, and
   both models that failed task 050 expected exactly that.
2. Should `print` count as `Wait`? Console output can block on a full pipe. Treating it as non-waiting
   keeps logging out of the state-machine transform on the web.
3. Typed `select` over channels of different element types needs either generics over heterogeneous
   lists or a small syntax form. Which?
4. Should a scope's default be to cancel siblings when one task's `Result` is `Err` (making `try_scope`
   the only form), with `scope` reserved for pure tasks?
5. Default task stack size on 32-bit targets (review K4 assumed 64-bit address space).
6. Should the runtime expose a per-scope concurrency limit (`scope_limited(n, ...)`) for bounded
   fan-out, or is a channel-based pool enough?
