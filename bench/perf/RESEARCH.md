# Interpreter speed: techniques that fit Drics

A short survey for the Drics prototype, a tree-walking interpreter in Rust (`src/interp.rs`) with
value semantics, copy-on-write `List`, `Map` and `Heap` values behind `Arc`, run-time checks (overflow,
bounds, R006 type checks at function boundaries, R012 effects) and a planned typed IR with an LLVM
backend (docs/PLAN.md). Each technique says what it is, who uses it, and how well it fits here. The
profile that decided the order is in [RESULTS.md](RESULTS.md).

## Techniques

| Technique | What it does | Who uses it | Fit for Drics |
|---|---|---|---|
| **Resolve variables to slots** | A pass before running gives each variable a frame index, so a read is an array access, not a name lookup. | CPython (`LOAD_FAST`), Lua (registers), QuickJS (`get_loc`), every compiler | High, and the checker already knows every binding. The interpreter instead kept a `Vec<HashMap<String, Var>>` and hashed (SipHash) the name at every read, in every scope; that was 25 to 50% of the time. 0.9.2 does the cheap half: a flat list of `(&str, Var)` per call, searched from the end, with names borrowed from the AST. Real slots need indexes stored with the AST, which belongs in the IR. |
| **No clones on reads** | Read a variable, field or receiver by reference; copy only what escapes. | Every fast interpreter; Rust's borrow model makes it natural | High. `p.x` copied the whole record and `s.len()` the whole string. 0.9.2 reads variables and field chains in place when the rest of the expression cannot change them. |
| **Reference counting and copy-on-write** | Share a value until it is changed; change in place when the count is 1. | Swift, Koka's Perceus, CPython (counts), QuickJS (counts plus a cycle collector) | Already used for `List`, `Map`, `Heap`. 0.9.2 extends it to records, variants and `BigInt`, which also shrinks every `Value` from 80 to 32 bytes. Perceus's reuse analysis is the next step, in the IR. |
| **Interned strings** | Each distinct name is stored once and compared by pointer or by a small integer. | QuickJS (atoms), Lua (all short strings interned), CPython (identifiers) | Medium. Field names and record names are now shared per type (`RecordShape`), which is interning for the hottest case. Interning every identifier means changing the AST's `String`s; better done when the IR is built. |
| **Inline caches for dispatch** | Remember at each call or field site what was found last time. | CPython 3.11+ (specialized `LOAD_ATTR`, `CALL`), V8, LuaJIT | Medium. Drics has static types, so most dispatch can be resolved before running instead of cached at run time: the IR should carry the resolved callee, field index and method. |
| **Do once per function, not per call** | Compute effect sets, type checks and messages once. | Common practice | High and cheap. Each call built its effect list, cloned the parameter types and formatted an error-message string that was almost never shown. 0.9.2 computes fixed effect sets once and builds messages only on failure. |
| **A bytecode VM, register or stack** | Compile the tree to a compact array of instructions run by one loop. Register VMs need fewer, larger instructions. | CPython (stack), Lua 5.0+ (register), QuickJS (stack) | High, as the next big step. Shi et al. measured register VMs at 1.15 to 1.48 times faster than stack VMs, depending on dispatch. Lua 5's paper describes the register design and its compact closures. For Drics the bytecode should be lowered from the planned IR, so that the IR interpreter and the VM are the same thing (PLAN's "one reference semantics"). |
| **Superinstructions and specialization** | Fuse common instruction pairs into one; rewrite generic instructions into type-specific ones as they run. | CPython 3.11 to 3.14 (PEP 659 quickening, superinstructions), Ertl and Gregg's work on Forth and Java VMs | Medium. With static types Drics can pick `ADD_INT` at compile time, with no warm-up and no deoptimization. Superinstructions come after a VM exists. |
| **NaN-boxing or small values** | Fit a value in one machine word: a double, or a tagged pointer or small int. | LuaJIT, JavaScriptCore, SpiderMonkey; QuickJS only on 32-bit | Low for now. A `Value` is now 32 bytes (a tag and three words). NaN-boxing would make it 8, but every `List<Int>` would still be boxed values. Typed lists (`Vec<i64>` for `List<Int>`) give more and fit static types better. |
| **Native code** | Compile to machine code. | PLAN.md: Cranelift for debug builds, LLVM for release | The real target. The interpreter should be good enough for tests and scripts, not compete with it. |

## How the reference interpreters get their speed

- **CPython 3.11+** is a stack bytecode VM. PEP 659 added a *specializing adaptive interpreter*:
  instructions that run often are "quickened" into specialized forms (for example `LOAD_ATTR` into
  `LOAD_ATTR_INSTANCE_VALUE`) with inline caches next to the bytecode, falling back when a guess
  fails. Python 3.11 was about 1.25 times faster than 3.10 on its benchmarks; 3.12 and later emit
  superinstructions at compile time, and 3.13 and 3.14 add an experimental JIT. Locals are slots in the
  frame (`LOAD_FAST`), and frames are allocated in a contiguous per-thread stack, not on the heap.
- **Lua 5.x** moved from a stack VM to a register VM in 5.0. Its paper reports fewer instructions and
  faster runs. Instructions are 32 bits with operands for registers and constants. Tables have an
  array part and a hash part. All short strings are interned, so comparing names is a pointer compare.
  Closures use upvalues that point at the stack until the function returns.
- **QuickJS** compiles straight to stack bytecode with no parse tree, then optimizes the bytecode.
  It uses reference counting with a cycle collector, atoms (interned strings) for property names, and
  shapes for objects. Its value is a struct of a tag and a union, 128 bits on 64-bit machines. NaN-boxing
  is used only on 32-bit machines.

## What this means for Drics

1. In the tree-walker (done in 0.9.2): no hashing on variable reads, no copies on reads, no work per
   call that could be done once, `O(log n)` maps, small values. These are low-risk and keep
   `interp.rs` the reference semantics.
2. Next: lower the checked AST to the Drics IR (PLAN.md section 6) with variables as slots, callees,
   fields and methods resolved, and Int arithmetic specialized by type. Interpret that IR as a register
   VM. This is the step that closes most of the gap with CPython, and it is also the input the
   Cranelift and LLVM backends need.
3. Then: typed lists (`List<Int>` as `Vec<i64>`), Perceus reuse, and superinstructions found by
   profiling the VM.

## Sources

- [PEP 659: Specializing Adaptive Interpreter](https://peps.python.org/pep-0659/) (Mark Shannon), and
  LWN's account of the later changes, [PyCon: The Python JIT and specialization](https://lwn.net/SubscriberLink/930705/4bbe9c26d7884277/).
- R. Ierusalimschy, L. H. de Figueiredo, W. Celes, [The Implementation of Lua 5.0](https://www.lua.org/doc/jucs05.pdf),
  Journal of Universal Computer Science 11(7), 2005.
- Y. Shi, K. Casey, M. A. Ertl, D. Gregg, [Virtual Machine Showdown: Stack Versus Registers](https://usenix.org/legacy/events/vee05/full_papers/p153-yunhe.pdf),
  VEE 2005; journal version in ACM TACO 4(4), 2008.
- [QuickJS internals](https://quickjs-ng.github.io/quickjs/developer-guide/internals) (quickjs-ng) and
  F. Bellard's [QuickJS documentation](https://www.bellard.org/quickjs/quickjs.pdf).
- [Perceus: Garbage Free Reference Counting with Reuse](https://www.microsoft.com/en-us/research/publication/perceus-garbage-free-reference-counting-with-reuse/)
  (already cited in docs/PLAN.md).
- Cited from general knowledge, not checked this session: M. A. Ertl and D. Gregg's papers on
  superinstructions and dispatch, the NaN-boxing designs of LuaJIT and JavaScriptCore, and
  R. Nystrom's *Crafting Interpreters* (chapter "Optimization").
