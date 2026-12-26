# RFC 0006: Python interop, shape-checked tensors, differentiation and reproducible randomness

- **Status:** draft. **Staging, December 26, 2026:** 1.0 covers every field (PLAN.md, "The 1.0
  scope"), so every stage below is 1.0 work, in small 0.9.x steps, in the order given; the tasks are
  track L of docs/TASKS.md.
- **Area:** language, standard library, runtime
- **Edition:** no. Everything here is new syntax or new built-ins; no existing program changes meaning.
  Two built-in effect labels are added (`Python`, `Accel`), which is a trusted-base change (see
  "Conflicts with recorded decisions").

## Summary

Make Drics the best language to **ship** machine learning, while Python stays the language where
models are researched. Five parts, each usable alone:

1. **Calling Python** through a new `Python` effect, so every call into NumPy, PyTorch or pandas is
   visible in signatures, can be denied by a package manifest, and can be run in an isolated, sandboxed
   Python worker.
2. **Exporting Drics to Python** as an ordinary wheel, with contracts checked at the boundary, typed
   `.pyi` stubs, and pure functions that run without holding the GIL.
3. **`Tensor<F32, [B, N]>`**, a built-in tensor type whose shapes are checked by the compiler, with
   dimension variables introduced the same way effect variables are.
4. **Automatic differentiation** with `grad`, which accepts only pure functions. Purity is also what
   lets the compiler capture a whole model as one graph, with no "graph breaks".
5. **Reproducibility**: randomness comes from explicit `Key` values derived from a seed, the `Random`
   effect is the only source of entropy, and an *effect journal* records every effect result so a
   training run can be replayed.

This is Phase 6 of [PLAN.md](../docs/PLAN.md) (interop first, then tensors; all of it 1.0). It depends on
[RFC 0001](0001-static-types.md) (static types and generics) and on the C FFI of Phase 2.

## Motivation

### Where ML code breaks in production today

The research in [docs/research/ai-ml-tooling.md](../docs/research/ai-ml-tooling.md) finds the same
four failures again and again:

1. **Shape errors at run time.** In Python a `[B, 28, 28]` tensor passed where `[B, 784]` was expected
   fails deep inside a library, often only on a GPU, often hours into a run. jaxtyping writes shapes as
   strings and checks them at run time; Pyrefly's experimental tensor-shape typing (June 2026) is the
   first serious static checker for PyTorch, and is still experimental, PyTorch-only, and without a
   runtime story. Hasktorch and Dex check shapes statically, but in research languages.
2. **Graph breaks.** `torch.compile` silently falls back to eager Python at any untraceable line;
   `torch.export` and AOTInductor, the paths to Python-free deployment, simply fail. The cause is always
   the same: a side effect, or dynamic Python, in the middle of model code.
3. **Irreproducible runs.** PyTorch's own reproducibility note says that seeding, `use_deterministic_algorithms`,
   cuDNN flags, a cuBLAS environment variable and DataLoader worker seeds are all needed, and that even then
   results are not guaranteed across releases or platforms. JAX solved the randomness half with explicit,
   splittable keys, but its docs still have to warn "never reuse keys".
4. **Python in the serving path.** Shipping a model means shipping an interpreter, its packages, and the
   GIL. Free-threaded Python is officially supported in 3.14 but is a separate build, costs about 5–10%
   single-threaded, and is unevenly supported by extensions.

Each of these is a problem Drics's existing design already almost solves: effects say what is pure,
value semantics make records of parameters into plain data, and the capability model (CORE_CALCULUS.md,
the `with` rule) gives fakes and sandboxing. This RFC connects them to ML.

### What Drics will not try to do

Replace PyTorch, JAX or the Python research workflow. Swift for TensorFlow is the warning: it had
first-class differentiation in the compiler and a Python bridge, and was archived in 2021, largely because
researchers would have had to leave the Python ecosystem to use it. Drics's bet is the opposite: research
stays in Python, and Drics is the best place for the code *around* the model, and the model once it is
trained.

## Design

### 1. Calling Python: the `Python` effect

#### The primitive layer

Five built-ins, all with effect `Python`, are the whole primitive interface:

| Function | Result |
|---|---|
| `py_import(module: Str)` | `Result<PyObj, PyError>` |
| `py_value(x)` | `Result<PyObj, PyError>`: converts a Drics value (see the table below) |
| `obj.attr(name: Str)` | `Result<PyObj, PyError>` |
| `obj.call(args: List<PyObj>)`, `obj.call_kw(args, kwargs: Map<Str, PyObj>)` | `Result<PyObj, PyError>` |
| `obj.decode()` | `Result<T, PyError>`, where `T` is the expected type (RFC 0001 inference) |

```drics
fn median(xs: List<Float>) -> Result<Float, PyError> uses Python {
    let np = py_import("numpy")?
    let arr = py_value(xs)?
    np.attr("median")?.call([arr])?.decode()      // expected type Float, from the signature
}
```

- A Python exception becomes `Err(PyError)`. `PyError` is a record: `kind: Str` (the exception class),
  `message: Str`, `traceback: List<Str>`. There are no Drics exceptions, so nothing else is possible.
- Every operation that touches the interpreter needs `uses Python`, including `py_value` and `decode`.
  Forgetting it is the existing E003, with its existing fix.

#### Typed bindings, the normal way to call Python

People and AI agents should not write `attr("median")?.call(...)` by hand. `drics py bind numpy`
reads the package's type stubs (`.pyi`, PEP 484 annotations) and writes an ordinary Drics module:

```drics
// bindings/numpy.drc: generated by `drics py bind numpy`; edit freely, it is plain Drics
pub fn median(a: List<Float>) -> Result<Float, PyError> uses Python {
    py_import("numpy")?.attr("median")?.call([py_value(a)?])?.decode()
}
```

Because bindings are generated *source*, not a hidden layer, an agent can read exactly what a call does,
and the checker treats them like any other code. Python types the generator cannot map become `PyObj`.

#### Values at the boundary

Drics values are copied, so Python can never change a Drics variable. Python objects that come back are
**handles**, not values:

| Drics | Python | Back with `decode()` |
|---|---|---|
| `Int`, `Float`, `Bool`, `Str` | `int`, `float`, `bool`, `str` | checked: a Python `int` too large for `Int` is `Err` |
| `List<T>` | `list` | each element decoded |
| `Map<K, V>` | `dict` | keys and values decoded |
| record `type` | `dict` with the field names | missing or extra keys are `Err`, naming the field |
| `Tensor<D, S>` | NumPy array or `torch.Tensor`, through DLPack | dtype and shape checked: `Err` on mismatch |
| `PyObj` | the object itself | — |

`PyObj` is an opaque reference to mutable foreign state, so the value rules do not hold for it:

- It is not `Eq`, not `Key`, and not `Send` (it cannot cross tasks).
- It cannot appear in a contract, a record field of an exported type, or a `Map` key.

Each misuse is **E401**, whose fix is the right `decode()`.

**Zero-copy tensors.** A tensor passed to Python is shared without copying only when this call is its
last use. Perceus reference counting already knows this (the count is 1 and the value is dead afterwards),
so the buffer is *moved*, and Python's later writes cannot be seen by any Drics variable. Otherwise it is
copied. Inbound tensors are copied, except read-only NumPy arrays (`writeable=False`), which are wrapped.
Zero-copy views of writable foreign buffers are possible only through `py_view`, which needs
`uses Unsafe`.

#### Where Python runs: two providers

`Python` is a stateful effect: its capability is a handle to an interpreter, one hidden pointer
(PLAN 4.2). The capability comes from one of two providers, chosen with the existing `with` form:

```drics
fn main() uses Io, Python {
    // `main` receives the embedded interpreter only if drics.toml allows it (else E400).
    print(stats("data/prices.csv"))
}

test "stats on a small file" uses Io {
    // An isolated worker, allowed to read only data/; no network, no other files.
    with Python = Python.isolated(allow: [File.read("data/")]) {
        expect stats("data/small.csv").is_ok()
    }
}
```

| Provider | Where Python runs | What Python code can do | Latent effects (`eff(p)` in the `with` rule) |
|---|---|---|---|
| `Python.embedded()` | in the Drics process | anything | every label: treated like `Unsafe` |
| `Python.isolated(allow: [...])` | a worker process under an OS sandbox (Landlock and seccomp on Linux, sandbox profiles on macOS, job objects on Windows) | only the granted effects | exactly the granted effects |

The isolated worker exchanges values over shared memory; tensors move through a shared-memory buffer on
the CPU and through CUDA IPC handles on the GPU. This makes Python calls **sandboxable**: a preprocessing
script written by someone else, or by an AI agent, can call pandas with no network and one directory.

**Effect rules.**

1. `Python` is a built-in effect label. It is not inferred and not subsumed by any other label.
2. A package that uses `Python` must list it in its manifest, and the application must allow
   it, exactly as for `Unsafe` (PLAN 4.2, "library sandboxing"). Otherwise **E400**.
3. Under `with Python = p in t`, the effect of the whole expression is `(ε \ {Python}) ∪ ε_p ∪ eff(p)`,
   the existing (With) rule in CORE_CALCULUS.md. `eff(Python.embedded())` is the set of all
   user-visible labels, including `Unsafe`; `eff(Python.isolated(allow: G))` is `G`.
4. The capability is per task. `scope` children get it only through an explicit `with`, because a GIL
   build serialises all Python calls anyway. On a free-threaded interpreter (3.14t) the embedded
   capability is `Send`.

### 2. Exporting Drics to Python

```drics
#[python]
pub fn normalize(xs: Tensor<F32, [N]>) -> Tensor<F32, [N]>
    requires xs.all_finite()
    requires xs.std() > 0.0       // a float literal takes the expected float type, here F32
{
    (xs - xs.mean()) / xs.std()
}
```

`drics build --python` produces a wheel through the C ABI FFI (Phase 2), using CPython's stable ABI
(`abi3`), and the free-threaded stable ABI when it is final. The wheel contains a generated `.pyi` stub:

```python
def normalize(xs: Float32[Tensor, "N"]) -> Float32[Tensor, "N"]: ...
```

The stubs use jaxtyping's annotation syntax, so Python users get shape checking in their own tools
without installing anything from Drics.

| Drics side | What a Python caller sees |
|---|---|
| `requires` | Always checked at the boundary, in every build profile, since Python callers are untrusted (review L8). A failure raises `drics.ContractError`, a `ValueError`, quoting the clause. |
| Shapes | All dimension variables are bound once per call: two arguments with `N` must agree, or `drics.ShapeError` is raised. |
| `Result<T, E>` | Returns `T`, or raises `drics.Error` carrying `E` converted to Python. |
| A pure function | Runs with the thread detached from the interpreter (no GIL held), so Python threads run Drics code in parallel even on GIL builds. |
| `uses File, Net, ...` | The module lists its effects in `module.__drics_effects__`. Calls get capabilities from a Python context manager, `with drics.grant(file=["data/"]):`; outside one, effectful functions raise `drics.EffectDenied`. |

A Python user therefore learns from the stub alone that `normalize` cannot touch files or the network,
which no Python extension can promise today.

### 3. `Tensor<D, S>`: shapes in the type

`Tensor<D, S>` is a built-in type. `D` is an element type: `F16`, `BF16`, `F32`, `F64`, `I32`, `I64`,
`Bool`. (`F16` and `BF16` exist only as tensor element types, not as scalar types, to keep PLAN 4.1's
scalar set unchanged.) `S` is a **shape**, a list of dimensions in `[...]`:

| Dimension | Meaning | Example |
|---|---|---|
| An integer literal | known size | `[28, 28]` |
| An uppercase name | a dimension variable | `[B, N]` |
| `+` and `*` of the above | dimension arithmetic | `[B, H * W]`, `[A + C, N]` |
| `_` | a size known only at run time | `[_, 784]` |

Dimension variables follow the rule Drics already has for effect variables (E023): **a parameter's type
introduces them, and a return type may use only variables some parameter introduced** (**E406**
otherwise). They are a separate namespace from types, so `B` in a shape never means a type `B`. Nothing is
declared in `<...>`:

```drics
type Mlp {
    w1: Tensor<F32, [784, 128]>
    b1: Tensor<F32, [128]>
    w2: Tensor<F32, [128, 10]>
    b2: Tensor<F32, [10]>
}

// Pure: no `uses`. B is introduced by `x` and used in the result.
fn forward(m: Mlp, x: Tensor<F32, [B, 784]>) -> Tensor<F32, [B, 10]> {
    let h = (x.matmul(m.w1) + m.b1).relu()    // [B, 128] + [128]: suffix broadcast
    h.matmul(m.w2) + m.b2
}

fn loss(m: Mlp, x: Tensor<F32, [B, 784]>, labels: Tensor<I64, [B]>) -> F32 {
    forward(m, x).log_softmax().nll(labels).mean()
}
```

**Shape rules.**

- `a.matmul(b)` needs `a: [.., K]` and `b: [K, M]` with the same `K`, or **E404**, which names both
  dimensions and suggests `.transpose()` when the swapped shape would fit.
- **Elementwise `+ - * /`** on two tensors need equal shapes, or the right operand's shape must be a
  *suffix* of the left's (`[B, N] + [N]`), the bias-add case. A scalar of the element type also works.
  Nothing else broadcasts implicitly: stretching a size-1 dimension needs `.expand([B, N])`. Implicit
  NumPy broadcasting is one of the commonest silent ML bugs, and the language has no implicit conversions
  (**E413**, with the `.expand` fix). These operators are built in for `Tensor`, as they are for `Int` and
  `Str`; the rule "no operator overloading" is about user-defined types, and is unchanged.
- **Equality of dimensions** is decided by normalising both sides to a sum of products and comparing
  them, as Pyrefly does. No SMT solver is needed. When equality depends on something the normaliser
  cannot see, such as divisibility in `reshape([B, N / 2])`, the result is **E412**, and the fix is a
  run-time check (below).
- **Element types never convert implicitly**: `F32` plus `F64` is **E407**, with the fix `.to_f32()`.
  A float *literal* such as `0.05` takes the expected float type (`F32` here), as RFC 0001 does for the
  element type of `[]`; a float *variable* never does.
- **Other shape mismatches** are **E403**: `expected Tensor<F32, [B, 784]>, found Tensor<F32, [B, 28, 28]>`,
  with the fix `.reshape([B, 784])` when the element counts are provably equal.

**Run-time sizes.** Data loaded from a file has sizes known only when the program runs:

```drics
fn classify_file(m: Mlp, path: Str) -> Result<Tensor<I64, [_]>, Str> uses File {
    let raw: Tensor<F32, [_, _]> = load_npy(path)?
    let x = raw.expect_shape([_, 784])?        // Err(ShapeError) if the second size is not 784
    Ok(forward(m, x).argmax(1))
}
```

Each `_` becomes a fresh, unknown dimension when a value is created. Two unknown dimensions are never
assumed equal: adding a `[_, 784]` tensor to another `[_, 784]` tensor from a different file is **E405**,
whose fix is `b.expect_shape(a.shape())?`. `expect_shape` is the only way to turn a run-time fact into a
type-level one, and it returns `Result`, so the check is visible and cannot be forgotten.

Rank-polymorphic code, such as one function for any number of leading dimensions, is limited to the
built-in operations in this RFC, which use `..` internally. User-written `..` shapes are an open
question.

### 4. Automatic differentiation

```drics
fn grad<T: Diff>(f: Fn(T) -> F32) -> Fn(T) -> T
fn value_and_grad<T: Diff>(f: Fn(T) -> F32) -> Fn(T) -> Grad<T>    // Grad<T> { value: F32, grad: T }
```

- `Diff` is a new built-in bound, added to RFC 0001's fixed set (`Eq`, `Ord`, `Key`). It covers `F32`,
  `F64`, `Float`, floating-point tensors, and records, `List`s and enums whose fields are all `Diff`.
  Because Drics has value semantics, a record of parameters such as `Mlp` already is what JAX calls a
  "pytree": the gradient of a loss over `Mlp` is another `Mlp`.
- **The function must be pure.** Its type is `Fn(T) -> F32` with no `uses e`, so passing a function
  with any effect is a type error (**E408**), which names the effect and the line that causes it. The
  differentiator never has to reason about a `print` or a file write in the middle of a loss.
- Control flow is allowed: `if`, `match`, `for` and recursion are differentiated along the path taken.
- A non-differentiable operation on the path from the input to the result, such as `argmax` or
  `.to_int()`, is **E409**, pointing at the operation. The fixes are `stop_gradient(x)` or a custom
  derivative: `#[derivative(softplus_vjp)] fn softplus(x: F32) -> F32 { ... }`.
- `Diff` values support `a.add_scaled(b, s)` (every leaf `a + s * b`), which is all an optimizer step
  needs:

```drics
fn train_step(m: Mlp, x: Tensor<F32, [B, 784]>, y: Tensor<I64, [B]>, lr: F32) -> Mlp {
    let dloss = grad(fn(p: Mlp) -> F32 { loss(p, x, y) })    // the literal captures copies of x and y
    m.add_scaled(dloss(m), -lr)
}
```

**Implementation.** Reverse mode by source transformation on the Drics IR, in the style of Enzyme,
which differentiates after optimisation. The prototype interpreter can use a tape. Forward mode
(`jvp`) and higher-order derivatives come later.

### 5. Accelerators: purity means "one whole graph"

```drics
fn accelerate<A, B>(f: Fn(A) -> B) -> Fn(A) -> B uses Accel
```

`accelerate` compiles a **pure** function into one device program, through MLIR or LLVM's NVPTX and
AMDGPU targets (PLAN 4.8), and returns a function whose calls need the `Accel` effect. Its argument type
has no `uses e`, so passing a function with an effect is a type error, and that is the point. In PyTorch,
a side effect inside a model is a *graph break* found at run time or at export. In Drics it is
**E410** at check time, pointing at the line:

```
error[E410]: `accelerate` needs a pure function, but `forward_logged` uses `Io`
  --> model.drc:31:5
   |
31 |     print("batch ${x.dim(0)}")
   |     ^^^^^ this call uses `Io`
   = why: a device program cannot print; in PyTorch this would be a graph break
   = fix: move the `print` to the caller, outside `accelerate`
```

`Accel` is a stateful effect whose capability names a device: `with Accel = Accel.cuda(0) { ... }`,
`Accel.metal()`, or `Accel.cpu()` for tests. `Accel.cuda(0, deterministic: true)` selects only
deterministic kernels, at a speed cost.

**Effect rules.** `Accel` is a built-in label. `eff(Accel.cuda(n))` is `{Accel}` only. Device code
cannot perform any other effect, because the function compiled was pure.

### 6. Reproducibility

**Keys, not global state.** Random numbers come from `Key` values, pure and splittable, as in JAX:

```drics
fn init_mlp(k: Key) -> Mlp {
    Mlp {
        w1: Tensor.normal(k.fold_in(1), 0.0, 0.05),    // shapes come from the expected field types
        b1: Tensor.zeros(),
        w2: Tensor.normal(k.fold_in(2), 0.0, 0.05),
        b2: Tensor.zeros(),
    }
}
```

- `Key.from(seed: Int)`, `k.fold_in(i: Int) -> Key`, `k.split(n: Int) -> List<Key>`, and the samplers
  (`Tensor.normal(k, ...)`, `Tensor.uniform`, `k.int_below(n)`, `dropout(k, x, p)`) are all **pure**:
  the same key gives the same numbers, on every backend.
- Using one `Key` variable for two random draws in one function is **E411** ("`k` was already used at
  line 12; derive a new key with `k.fold_in(2)`"). This turns JAX's documented "never reuse keys"
  hazard into a check. The check is local and conservative: it tracks named `Key` variables, and indexed
  keys `ks[i]` with literal indexes.
- **`Random`** (already in PLAN 4.2's effect list) is needed only to get entropy:
  `random_seed() -> Int uses Random`. A test replaces it with `with Random = Random.fixed(42)`, which
  makes a whole program deterministic with no change to its code.

**The effect journal.** Every way a Drics program can see the outside world is an effect operation
(CORE_CALCULUS.md, theorem 3), so the runtime can record them:

```sh
drics run --record runs/0412.journal train.drc      # records every effect result
drics replay runs/0412.journal                      # runs again, feeding the recorded results back
drics replay runs/0412.journal --check              # stops at the first effect that differs
```

The journal stores the result of each `Random`, `Clock` and `Env` operation; for `File` reads it stores
a content hash, plus the content when it is small (large inputs are referenced by hash, so a missing or
changed dataset is reported, not silently used). Replaying a training run gives the same seeds, the same
data order and the same clock readings. Bitwise-equal *results* also need deterministic kernels
(`Accel.cuda(0, deterministic: true)`) and the same hardware and toolchain; the journal records all
three and `--check` reports a mismatch. Python calls are journaled only when each result is decoded to
a Drics value at the call; a `PyObj` result makes the run non-replayable, and `--record` says so.

### 7. Shipping a Python-trained model with no Python

This is where Drics can be first. Three paths, in the order they become available:

| Path | How | Python at run time? | Available |
|---|---|---|---|
| A. Call PyTorch | the `Python` effect, embedded | yes | 1.0, stage 2 |
| B. Load a compiled artifact | AOTInductor's shared library, or ONNX Runtime, through the C FFI (`uses Unsafe`, wrapped once in a reviewed library) | no | 1.0, stage 3 |
| C. Import the graph | `drics model import model.pt2` reads a `torch.export` program and writes **Drics source**: a `Params` record, a pure `forward` with typed shapes taken from the export's dynamic-shape specification, and a `weights.safetensors` file | no | 1.0, stage 4 |

Path C is the long-term answer. The imported model is ordinary, readable, shape-checked Drics, compiled
by the same compiler, so a reviewer (or an agent) can read the model's code, and `accelerate` can compile
it whole. Operators outside the importer's set are reported by name, and path B remains the fallback.

A complete inference service, where only the edge touches the network:

```drics
import model.resnet          // generated by `drics model import`

type Request { pixels: List<Float> }
type Reply { label: Int, score: Float }

// Pure. It cannot log, read files or call out; an auditor can stop reading here.
fn predict(p: resnet.Params, req: Request) -> Result<Reply, ShapeError> {
    let flat: Tensor<F32, [_]> = Tensor.from_list(req.pixels)
    let x = flat.expect_shape([3 * 224 * 224])?.reshape([1, 3, 224, 224])
    let probs = resnet.forward(p, x).softmax()          // Tensor<F32, [1, 1000]>
    let best = probs.argmax(1).at([0])                  // I64, which is Int
    Ok(Reply { label: best, score: probs.at([0, best]).to_float() })
}

fn main() uses Io, File, Net, Accel {
    let params = resnet.load("weights.safetensors")?      // File
    let fast = accelerate(fn(r: Request) -> Result<Reply, ShapeError> { predict(params, r) })
    serve_json(8080, fast)                                  // Net; `serve_json` comes from std's HTTP library
}
```

Why this beats a Python service in production, point by point:

- **No interpreter, no GIL, no dependency tree**: one static binary (PLAN A6), fast cold starts, small
  images.
- **No collector pauses**: reference counting with deferred freeing (review K5) keeps tail latency
  steady.
- **Shapes are checked where requests enter**: `expect_shape` (and `requires` on exported functions)
  rejects a bad request with an error value instead of crashing a worker.
- **Auditable**: the signatures prove that the model and preprocessing code cannot reach the network or
  the disk; library sandboxing (CORE_CALCULUS.md, theorem 6) extends that to every dependency.
- **Reproducible**: the training run that produced the weights can be replayed from its journal.
- **Written well by AI agents**: DricsBench shows models write Drics reliably from the README alone,
  and the errors above each carry a fix.

### 8. Data frames (sketch; a separate RFC)

A typed frame is a frame of records, `Frame<Item>`, stored as Arrow columns and exchanged with Polars and
pandas through the Arrow C Data Interface with no copy. Column names are record fields, so a typo is the
existing E005 at check time. `frame.filter(fn(r) { r.price > 10 })` takes a *pure* function, which is what
lets the query planner push filters and projections down, as Polars' lazy engine does: a pure literal can
be analysed, an arbitrary callback cannot. This sketch is here only to show the design generalises; it
needs its own RFC.

### New error codes (E400–E439)

| Code | Message | Fix |
|---|---|---|
| E400 | package `{pkg}` uses `Python`, but the application does not allow it | add `python = "allow"` for `{pkg}` in `drics.toml`, or provide `Python.isolated(...)` with `with` |
| E401 | a `PyObj` cannot be used here: `{reason}` (compared, used as a key, sent to a task, used in a contract or exported type) | decode it first: `let x: {T} = obj.decode()?` |
| E402 | `#[python]` function `{name}` has a parameter or result of type `{type}`, which has no Python form | use a record, `List`, `Map`, `Tensor` or scalar; function values cannot cross |
| E403 | expected `Tensor<{D}, {S1}>`, found `Tensor<{D}, {S2}>` | `.reshape({S1})` when the sizes provably match; otherwise `.expect_shape({S1})?` |
| E404 | `matmul` inner dimensions differ: `{K1}` and `{K2}` | `.transpose()` when that makes them match |
| E405 | the run-time sizes of `{a}` and `{b}` are not known to be equal | `let b = b.expect_shape(a.shape())?` |
| E406 | dimension `{X}` appears in the result but no parameter's shape introduces it | add it to a parameter's shape, or use `_` |
| E407 | element types differ: `{D1}` and `{D2}` | `.to_{d}()` on one side |
| E408 | `grad` needs a pure function, but `{f}` uses `{effect}` at line {n} | move the effect outside the function being differentiated |
| E409 | the gradient flows through `{op}` at line {n}, which has no derivative | `stop_gradient(...)`, or `#[derivative(...)]` |
| E410 | `accelerate` needs a pure function, but `{f}` uses `{effect}` at line {n} | move the effect to the caller |
| E411 | key `{k}` was already used at line {n} | derive a new one: `{k}.fold_in({i})` |
| E412 | cannot show that `{dim1}` equals `{dim2}` | `.expect_shape(...)?` to check it when the program runs |
| E413 | shapes `{S1}` and `{S2}` do not broadcast: only equal shapes, or a suffix such as `[B, N] + [N]` | `.expand({S})` to stretch a size-1 dimension |

E414–E439 are reserved for this RFC's follow-ups (data frames, `..` shapes).

## Implementation plan

1. **After RFC 0001**: shapes as types in the checker only, behind `--unstable tensors`, with a small CPU
   tensor in the interpreter (matmul, elementwise, reductions, reshape). Test it with new DricsBench
   tasks before building anything else (see Checklist, AI).
2. **Stage 2 (1.0)**: the `Python` effect with the embedded provider on top of the C FFI; `drics py bind`;
   `#[python]` export; `Key` and `Random.fixed`; the effect journal (it needs only the interpreter).
3. **Stage 3 (1.0)**: the isolated provider on Linux first; path B (AOTInductor or ONNX Runtime via FFI).
4. **Phase 6, stage 4 (1.0)**: `grad` on the Drics IR; `accelerate` through MLIR; `drics model import`.

## Checklist (all required before acceptance)

- [x] **Principles:** Python calls, broadcasting, run-time shape checks and randomness are all visible in
  the code; one way to call Python (generated bindings over five primitives); a signature still tells
  you everything a function can touch; every new error has a fix.
- [ ] **Reference:** chapters `python.md` and `tensors.md` to draft.
- [ ] **Proof:** CORE_CALCULUS.md gains the labels `Python` and `Accel`, the latent-effect sets of their
  providers, and a statement that `grad` and `accelerate` preserve effect safety (their argument has
  effect `∅`). The dimension normaliser needs a soundness test, not a Lean proof, at first.
- [ ] **AI:** new DricsBench tasks: a shape-checked MLP forward pass, a fix-the-shape-error task, a
  replayable training loop, and a pandas call through a binding. Target: pass@1 within 10% of the same
  tasks in Python with jaxtyping.
- [x] **Compatibility:** no existing code changes meaning.
- [ ] **Cost:** shape normalisation is linear in the shape size; measure check time on a 2,000-line model
  file. Run-time cost of `requires` at the Python boundary, measured per call.
- [ ] **Security:** `Python.embedded()` is full authority and is gated like `Unsafe`; `Python.isolated`
  relies on an OS sandbox, which needs an external review before it is advertised as a security boundary.

## Alternatives

- **Python as `Unsafe`, with no new label.** Simpler, and consistent with review A2. Rejected because it
  cannot express the isolated provider: an `Unsafe` call can never be sandboxed, a Python worker can.
  `Python.embedded()` is still treated exactly like `Unsafe` by manifests.
- **String shapes, as in jaxtyping.** Familiar to Python users, but strings are not checked by the
  compiler. Drics uses jaxtyping's syntax only in the `.pyi` stubs it generates.
- **Full dependent types for shapes (Dex, Idris).** More expressive, but the error messages and the
  inference are hard for people and for models. Normalised arithmetic with `expect_shape` covers the
  common cases; anything else becomes a run-time check, by name.
- **NumPy broadcasting.** It is what everyone knows, but it turns a missing dimension into a silently
  wrong result. Suffix broadcasting covers bias and per-feature scaling; `.expand` covers the rest.
- **A global random generator with a seed.** It is what PyTorch does, and its reproducibility note shows
  the cost. Rejected.
- **Differentiation as a library (tape) only.** Easier, and the prototype will use one, but a tape cannot
  give check-time errors such as E408 and E409, and is slower.
- **Building a Drics ML framework to replace PyTorch.** Rejected: this is the Swift for TensorFlow
  mistake. Drics imports and serves models; it does not ask researchers to move.
- **Do nothing.** Drics could still call ML libraries through the C FFI, but without shapes, purity
  checks or a Python story it would have no reason to be chosen for ML.

## Conflicts with recorded decisions

1. **New effect labels.** PLAN 4.2 and CORE_CALCULUS.md list eight user-visible labels. This RFC adds
   `Python` and `Accel`. Trusted base: Hardik decides.
2. **Review A2** says foreign code is behind `Unsafe`. This RFC keeps that for embedded Python but adds a
   second, sandboxable provider. It refines A2 rather than reversing it.
3. **PLAN 4.8**: "each [field-specific feature] is added only when its field's phase starts". Step 1 of
   the implementation plan prototypes shape checking in the checker before Phase 6, behind an unstable
   flag, because it is cheap and DricsBench can test it early. If Hardik prefers to keep the rule
   strictly, step 1 waits, and the rest of the RFC is unchanged.
4. **RFC 0001** fixes the bounds at `Eq`, `Ord`, `Key`. This adds `Diff`, still built in, with no
   user-defined traits.
5. **PLAN 4.1** scalar types: `F16` and `BF16` are added as tensor element types only.

## Open questions

1. Is `Accel` worth a label, or should `accelerate` return a plain pure function and choose the device
   from the runtime? (A label keeps "where it runs" visible; plain purity is simpler.)
2. Integer tensors: are all operations overflow-checked (PLAN 4.1), or only in the `debug` profile?
3. Should user code be allowed rank-polymorphic shapes (`[.., N]`)?
4. The isolated worker on macOS and Windows: which sandbox APIs, and are they strong enough?
5. Should the effect journal also become the way tests record and replay `Net` (golden HTTP fixtures)?

## Sources

See [docs/research/ai-ml-tooling.md](../docs/research/ai-ml-tooling.md) for every source used here.
