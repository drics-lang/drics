# RFC 0003: Web, UI and package capabilities: one codebase for server, browser and mobile

- **Status:** draft. **Staging, December 26, 2026:** 1.0 covers every field (PLAN.md, "The 1.0
  scope"), so Parts A, B and C are all 1.0 work, in small 0.9.x steps, in that order. The web steps are
  in docs/research/full-stack.md, Section 8, and the tasks in docs/TASKS.md (tracks B, W and M).
- **Area:** language, standard library, tooling, registry
- **Edition:** no. Nothing existing changes meaning. The RFC adds a built-in bound (`Wire`), an
  attribute (`#[server]`), standard-library modules (`http`, `sql`, `ui`), manifest fields and error codes.

## Summary

This RFC uses the one thing that only Drics has among mainstream-style languages, **effects in every
signature, implemented as capabilities**, to fix four problems that every web stack has today:

1. **Typed, effect-checked HTTP servers** (1.0, Phase 3). Routes are checked against their handlers at
   compile time, and the server's signature lists everything any route can touch. `drics effects`
   prints, for each route, the effects it uses ("`POST /orders`: `Db`, `Net`").
2. **Package capabilities** (1.0, Phase 3). A dependency cannot use `Net`, `File`, `Env` or `Unsafe` unless
   the application grants it, a grant can be narrowed to hosts or paths, and an upgrade that adds an
   effect fails the build. This is the supply-chain defense in PLAN 4.2, made precise.
3. **Targets are capability sets** (1.0, Phase 4). Each target (server, web, iOS, Android, WASI) provides
   a set of effects. A function that uses `Db` cannot be compiled for the browser, and the error says so
   (E234). The same source tree therefore serves backend, browser and mobile, and the compiler, not
   folder conventions, decides what runs where.
4. **A UI model where views are pure because the effect system proves it** (1.0, Phases 4 and 5). It is
   the Elm architecture: `view(model) -> View<Msg>` is pure, `update(model, msg)` is pure and returns
   commands as values, and only commands run effects. Pure views give state-preserving hot reload, time
   travel, server-side rendering and deterministic UI tests without extra machinery, and value
   semantics with reference counting gives change detection in O(1) per subtree.

`#[server]` functions join the two: a function marked `#[server]` runs on the server, and calling it from
browser or mobile code compiles to a typed request. Its `requires` contracts run on **both** sides: in the
client for instant form feedback, and on the server as the security check.

All three parts are 1.0 (the decision of December 26, 2026, which supersedes review A4's staging),
built in order: Part A (HTTP, SQL, package capabilities), then Part B (Wasm, `#[server]`, the `ui`
layer on the web, Phase 4), then Part C (`ui` on mobile, Phase 5). Part C starts once Part B's
reference app (Crew) runs, so the mobile design is checked against a web app people use.

## Motivation

- **Supply-chain attacks are the largest real-world security problem of web stacks.** In September 2025
  the self-replicating npm worm "Shai-Hulud" compromised hundreds of packages through stolen tokens and
  install scripts, and a second wave followed in November 2025. In every case the payload needed network
  or file access that the package had no reason to have. Node's permission model is per-process, not per
  package, and its documentation says it is not a security boundary against code it runs. LavaMoat and
  Capslock bolt per-package policy onto JavaScript and Go from the outside. Drics can check it in the
  type system.
- **Server code that runs in the browser by accident.** React Server Components blur where code runs;
  React2Shell (CVE-2025-55182, December 2025, CVSS 10.0) was remote code execution through the
  protocol between them. Full-stack frameworks rely on file names and `"use server"` strings to separate
  the two. Drics's effects already say which code needs a database.
- **Routes and handlers drift.** In Go, Express and most frameworks, `"/users/:id"` is a string, and the
  handler parses `id` by hand. A typo is a 404 or a runtime error.
- **UI frameworks keep reinventing purity.** React asks that components be pure and adds a compiler to
  memoize them; SwiftUI and Compose recompose on state changes; Elm and Lustre enforce purity by language
  design. Drics enforces it with the effect checker it already has.
- **Validation is written twice.** Form validation in TypeScript, then again in the server's language.

What is awkward today, even in a language with types:

```typescript
// TypeScript: nothing stops this view from calling fetch, and nothing ties ":id" to the handler.
app.get("/users/:id", async (req, res) => {
  const user = await db.find(Number(req.params.idd));   // typo: undefined, at run time
  res.json(user);
});
```

## Design, Part A (1.0): HTTP servers, SQL and package capabilities

### A1. Handlers and typed routes

The `http` module provides `Router`, `Request`, `Response` and `serve`. A handler is an ordinary function.
Its parameters are filled by name from the route pattern, the query string and the body:

```drics
import http

type User { id: Int, name: Str, email: Str }
type NewUser { name: Str, email: Str }

fn get_user(id: Int) -> Result<User, HttpError> uses Db {
    users.find(id)?.ok_or(not_found("no user ${id}"))
}

fn create_user(body: NewUser) -> Result<User, HttpError> uses Db
    requires body.name.char_count() > 0
    requires body.email.contains("@")
{
    users.insert(body)
}

fn routes() -> Router<HttpError> uses Db {
    Router()
        .get("/users/:id", get_user)        // `:id` is checked against `get_user`'s `id: Int`
        .post("/users", create_user)        // `body` is decoded from JSON into `NewUser`
}

fn main() -> Result<Unit, NetError> uses Net, Db, Io {
    print("listening on 8080")
    http.serve(routes(), port: 8080)
}
```

Rules:

- **Route patterns are literals.** The first argument of `get`, `post`, `put`, `patch` and `delete` must be
  a string literal, which the compiler parses. Path parameters are written `:name` (not `{name}`, which
  warning W005 would flag). Each `:name` must match a handler parameter of a type that parses from text
  (`Int`, `Str`, `Bool`, fixed-width integers, enums without payloads), or it is E231. Other parameters:
  `body: T` is decoded from the request body (`T: Wire`), `query: T` from the query string, `req: Request`
  gives the raw request.
- **Return types.** A handler returns a `Wire` type (sent as JSON with status 200), a `Response`, or a
  `Result` of either, whose `Err` is converted to a response through `impl From<E> for HttpError`.
- **Contracts are input validation.** A handler's `requires` are checked on every request, in every build
  profile, because a handler is a public boundary (review L8). A broken `requires` becomes a **400**
  response with the contract's text, instead of an abort (R001). This is the only place a broken contract
  does not stop the program, and it is the reason handlers are the right place for validation.
- **Conflicts.** Two routes that match the same requests (`/users/:id` and `/users/:name`) are E232.
- **Typed links.** `http.url(get_user, id: 42)` builds `"/users/42"` and is checked against the route
  (E239), so links cannot drift from routes.

### A2. The server's effects are the union of its routes

`Router` methods take handlers through effect variables, exactly like `map` (review L1):

```drics
fn get<H>(r: Router<E>, pattern: Str, handler: H) -> Router<E> uses e      // H: a handler with effects e
fn serve<E>(r: Router<E>, port: Int) -> Result<Unit, NetError> uses Net, e
```

So `routes()` above must declare `uses Db`, and `main` must declare `Db`. If a new route sends email, the
change shows up in `main`'s signature in code review. `drics effects routes` prints the effects per route:

```
GET  /users/:id   Db
POST /users       Db
```

This lets a security review ask "which endpoints can make outgoing network calls?" and get a precise
answer from the compiler.

**Per-request tasks.** Each request runs in its own task, in a server scope (RFC 0002). When a client
disconnects or a deadline passes, the request's capabilities are revoked, so its database queries and
outgoing calls return `Err(Cancelled)` and stop. Concurrency is bounded by default (a configurable limit
of in-flight requests), so overload queues instead of exhausting memory.

**Observability without instrumentation.** Every `Net`, `Db` and `File` operation goes through a capability
that the runtime provides, so the runtime can record an OpenTelemetry span for each, with the calling
function's name and the route, and propagate trace context with the capability, as cancellation is. No
eBPF, no agents and no monkey-patching. Tracing is enabled in the manifest, not in code, and costs nothing
when disabled.

### A3. SQL and HTML injection are type errors

```drics
fn find_by_email(email: Str) -> Result<Option<User>, DbError> uses Db {
    db.query_one("select id, name, email from users where email = ?", [email])
}

fn bad(email: Str) -> Result<Option<User>, DbError> uses Db {
    db.query_one("select * from users where email = '" + email + "'", [])    // E238
}
```

- The query argument of every `sql` function must be a **string literal**. Values are bound as
  parameters. A built `Str` is E238. A query that really is dynamic is built with `sql.Query` methods
  (`.where_eq("email", email)`), which bind parameters.
- Text in a view (Part B) is always escaped. Raw HTML is the type `TrustedHtml`, produced only by the
  sanitizer or by `raw_html(s)`, which needs `uses Unsafe`. Passing a `Str` where HTML is expected is E237.
- Column types are checked against `User`'s fields when the database schema is available at build time
  (`drics db pull`); otherwise at the first query, with error `R` codes from the SQL client. Compile-time
  schema checking is open question 4.

### A4. Package capabilities

The package manifest names the effects each dependency may use. A dependency with no `effects` is pure.

```toml
# drics.toml
[package]
name = "shop"
effects = ["Io", "Net", "Db", "Clock", "Task"]     # what the application itself may use

[dependencies]
json_schema = "1.4"                                  # pure: no effects at all
stripe = { version = "2.1", effects = ["Net"], net = ["api.stripe.com:443"] }
image_resize = { version = "0.9", effects = ["File"], file = ["./uploads"] }
sqlite = { version = "3.2", effects = ["File", "Unsafe"] }   # FFI must be granted by name (review A2)
```

How it is enforced:

1. **Static check (E270).** When a dependency is compiled, every exported function's effects must be in
   its grant. Transitive dependencies are checked against their own grants, and a package can only grant
   its dependencies effects it has itself. A dependency that needs `Unsafe` must be granted it explicitly (E273).
2. **Attenuated capabilities.** Effects are implicit capability parameters (review L2). When the
   application calls into `stripe`, the compiler passes a `Net` capability **narrowed to the grant**:
   it can connect to `api.stripe.com:443` and nothing else. A connection elsewhere returns
   `Err(NetError.Denied)`. The same applies to `file = [...]` paths and to `env = [...]` variable names.
   This needs no runtime sandbox, because the capability is the only way to reach the network.
3. **Effect diffs on upgrade (E271).** The lock file records each package's effect set. If an upgrade adds
   an effect (a patch release of `json_schema` that suddenly uses `Net`), the build fails and names it:

   ```
   error[E271]: json_schema 1.4.3 uses `Net`, but 1.4.2 was pure
      = this is how most supply-chain attacks start: a new release that phones home
      = fix: if this is expected, run `drics grant json_schema Net` and review the diff
   ```

4. **No install scripts.** Packages are source (review A6), and there is no `postinstall`. Build-time
   code generation, when it exists, must be pure (E272): it receives the inputs as values and returns the
   generated source.
5. **Registry side.** The registry shows each version's effect set, and `drics audit` lists every
   granted effect in the dependency tree.

**Why only an effect-tracked language can do this well.** Node, Deno and the JVM grant permissions to
the whole process, so one trusted dependency's access is every dependency's access. LavaMoat and
Capslock reconstruct per-package authority by analysis or runtime wrapping, and both can be bypassed
through ambient globals. Drics has no globals and no ambient authority (CORE_CALCULUS.md, Theorem 6),
so the check is sound by construction, and it is the same check that already enforces `uses`.

## Design, Part B (1.0, Phase 4): targets, Wasm, `#[server]` and the UI model

### B1. Targets are capability sets

Each build target provides a fixed set of effects. Code compiled for a target may use only those.

| Effect | `server` (native, 1.0) | `wasi` (WASI 0.3 component) | `web` (browser Wasm) | `ios`, `android` |
|---|---|---|---|---|
| `Io` | console | console | browser console | system log |
| `Net` | sockets, HTTP | `wasi:http` | `fetch`, WebSocket | sockets, HTTP |
| `File` | file system | `wasi:filesystem` (pre-opened dirs) | origin-private file system | app sandbox |
| `Db` | SQL client | through `wasi` imports | **no** | SQLite on device |
| `Clock`, `Random`, `Task` | yes | yes | yes | yes |
| `Env` | yes | yes | **no** | **no** |
| `Unsafe` | C FFI | **no** | JavaScript bridge | C, Swift, Kotlin bridges |

```
error[E234]: `load_orders` uses `Db`, which the `web` target does not provide
  --> app/orders.drc:12:5
   = `load_orders` is called from `view_orders` (app/ui.drc:40), which is compiled for `web`
   = fix: mark `load_orders` with `#[server]` to call it over the network, or move the call into a server route
```

- `drics build --target web` compiles only what the browser entry point reaches, and E234 reports the
  first call chain that reaches an unavailable effect.
- **WASI components.** On `wasi`, each effect maps to the component imports it needs, so a component's
  imports are exactly its effects: a pure package compiles to a component with no imports. Suspending
  functions (`Wait`, RFC 0002) export as WASI 0.3 `async func`, and channels map to `stream<T>`.
- **Browser Wasm.** Core Wasm through LLVM with a generated JavaScript bridge (PLAN 2.2, review A1). JSPI
  where the browser has it, the `Wait` state-machine transform otherwise (review K1). JavaScript libraries
  are called through `extern "js"` declarations behind `Unsafe`, like C (review A2).

### B2. `#[server]` functions

```drics
#[server]
fn save_todo(t: NewTodo) -> Result<Todo, AppError> uses Db
    requires t.title.trim().char_count() > 0
    requires t.title.char_count() <= 200
{
    todos.insert(t)
}
```

- On the server target, `save_todo` is a normal function, plus an automatically registered route
  (`POST /_rpc/save_todo`, versioned by a hash of its signature).
- On `web`, `ios` and `android`, the compiler generates a client stub with the **same name and types**,
  whose effects are `Net` instead of the body's effects. The body, and everything only it reaches, is not
  compiled into the client.
- Every parameter and the result must be `Wire` (E233). The error type must have
  `impl From<RpcError>` so that network failures fit in it (E235).
- **Contracts run twice.** The client stub checks `requires` before sending, and returns `Err` without a
  request, so a form shows the error at once. The server checks them again, because the client is
  untrusted. One contract, written once, does both jobs.

### B3. `Wire`: the shared types

**December 26, 2026: `Wire` is `Data`.** The `Data` bound of 0.9.11 (Reference [types.bound.data])
already is this bound: auto-derived for records and enums whose fields are `Data`, not for functions or
opaque values, with one JSON encoding fixed by `std.json` (fields in declared order, enums as `"Tag"` or
`{"Tag": payload}`, a missing `Option` key read as `None`, unknown keys ignored), and E105 naming the
field that breaks it. So Drics keeps the one name `Data`, and where this RFC says `Wire` or E233, read
`Data` and E105. What is left of this section is the binary RPC encoding and its hash (Part B).

`Wire` joins the built-in bounds of RFC 0001 (`Eq`, `Ord`, `Key`). It is auto-derived: a record or enum is
`Wire` if every field is `Wire`. Function types, `Shared<T>`, `Chan<T>`, `Scope` and capability types are
not. `Wire` values have one JSON encoding, fixed by the language (field names as written; enums as
`{"Variant": payload}`), and one binary encoding for RPC. Adding a field of type `Option<T>` is a
compatible change; anything else changes the RPC hash, so an old client gets a clear version error instead
of corrupt data.

### B4. The UI model: pure views, pure updates, commands as values

```drics
import ui

type Todo { id: Int, title: Str, done: Bool }
type Model { todos: List<Todo>, draft: Str, error: Option<Str> }

enum Msg {
    Typed(Str),
    Add,
    Toggle(Int),
    Saved(Result<Todo, AppError>),
}

fn init() -> Model { Model { todos: [], draft: "", error: None } }

// Pure: the type `Fn(Model) -> View<Msg>` that `ui.app` expects has no `uses` (E025, E230).
fn view(m: Model) -> View<Msg> {
    ui.column([
        ui.row([
            ui.text_input(value: m.draft, on_input: Typed, label: "New task"),
            ui.button("Add", on_press: Add),
        ]),
        ui.list(m.todos, key: fn(t: Todo) -> Int { t.id }, item: view_todo),
        match m.error {
            Some(e) => ui.text(e, style: ui.Error),
            None => ui.empty(),
        },
    ])
}

fn view_todo(t: Todo) -> View<Msg> {
    ui.checkbox(t.title, checked: t.done, on_change: fn(b: Bool) -> Msg { Toggle(t.id) })
}

// Pure too. Effects are returned as commands, not performed.
fn update(m: Model, msg: Msg) -> Step<Model, Msg> {
    match msg {
        Typed(s) => ui.stay(Model { draft: s, ..m }),
        Add => ui.run(Model { draft: "", ..m },
                      ui.call(save_todo, NewTodo { title: m.draft }, Saved)),
        Toggle(id) => ui.stay(Model { todos: m.todos.map(fn(t: Todo) -> Todo {
                          if t.id == id { Todo { done: not t.done, ..t } } else { t }
                      }), ..m }),
        Saved(Ok(t)) => ui.stay(Model { todos: m.todos.push(t), error: None, ..m }),
        Saved(Err(e)) => ui.stay(Model { error: Some(e.message()), ..m }),
    }
}

fn main() uses Net, Clock {
    ui.app(init, update, view)
}

test "adding a todo clears the draft and sends one command" {
    let s = update(Model { draft: "milk", ..init() }, Add)
    expect s.model.draft == ""
    expect s.commands.len() == 1
}
```

(The `..m` record-update form is a dependency: the G0 programs asked for field shorthand, and it is
assumed here; see open question 6.)

Rules:

- `ui.app(init, update, view)` takes `view: Fn(M) -> View<Msg>` and `update: Fn(M, Msg) -> Step<M, Msg>`,
  both pure. A view that calls `print` or `fetch` is rejected by the existing effect rules (E003 in its
  body, or E025 where it is passed). E230 is the same check with a UI-specific message and fix
  ("return a command from `update` instead").
- **Commands.** `ui.call(f, arg, to_msg)` builds a `Cmd<Msg>` from a **named** function `f`. The
  checker records `f`'s effects on the command, and `ui.app`'s own `uses` must cover them (E003, as for any
  call). The runtime runs commands as tasks (RFC 0002) and feeds their results back as messages. Imperative
  view operations (focus, scroll, clipboard) are runtime-provided commands such as `ui.focus("title")`.
- **Lists need keys** (`key:`), or it is E236, because keyless lists are the most common cause of wrong
  state in reconciled UIs.
- **`View<Msg>` is platform-neutral:** `column`, `row`, `stack`, `text`, `button`, `text_input`,
  `checkbox`, `list`, `image`, `scroll`, `link`, plus a style record. Web-only elements live in `ui.html`
  and are available only on the `web` target (E234 covers modules too).

What purity buys, with no extra feature:

1. **Change detection in O(1) per subtree.** The model is a value under reference counting with sharing
   (PLAN 4.4). If `m.todos` is the same shared object as last time, `ui.list` over it produced the same
   view, so the runtime skips it by pointer comparison. That is React's `memo`, Solid's signals and
   Compose's skipping, derived from value semantics instead of written by hand.
2. **Compiled templates.** Because `view` is pure, the compiler can split each view into its static
   structure and the expressions that depend on the model, and generate direct DOM updates for the
   dynamic parts, as Svelte and Solid do, without a virtual DOM diff for static parts.
3. **State-preserving hot reload.** The model is a `Wire` value. On a code change, the runtime keeps the
   model, swaps `view` and `update` (Cranelift in debug builds, PLAN 5), and renders again. If the
   `Model` type changed, the developer gets a prompt to write `fn migrate(old: OldModel) -> Model`, or
   the app restarts from `init`.
4. **Time travel and replay.** The message log plus `init` reproduces any state. A bug report can carry
   the log, and `drics replay` reruns it.
5. **Three ways to run the same app.** `--target web` runs `update` and `view` in the browser. `--mode
   server-driven` runs them on the server and sends view patches over a WebSocket, as Phoenix LiveView
   does, for apps that must keep logic server-side. `--target ios` and `--target android` run them
   natively (Part C). The source does not change; E234 says when a mode cannot provide an effect.
6. **Server-side rendering** is calling `view(init())` on the server, which is safe because it is pure.

### B5. Mobile (Part C, Phase 5)

PLAN 4.7 left two options open: map `View` to SwiftUI and Jetpack Compose, or draw everything with an own
renderer as Flutter does. This RFC recommends a **host shell with native widgets**:

- `update` and `view` compile with LLVM into a native library (no VM and no JIT, which iOS forbids).
- The runtime diffs views and sends a compact list of patch operations through the C ABI (review A2) to a
  small generated host: a SwiftUI shell on iOS and a Compose shell on Android, which apply them to real
  native controls. This is how React Native's renderer works, without JavaScript.
- Native look, accessibility and text input come from the platform for free, which Flutter must reimplement
  and Compose Multiplatform added only recently on iOS.
- Before Part C exists, mobile apps use generated Swift and Kotlin bindings for shared logic, as PLAN 4.7
  already plans (the Kotlin Multiplatform approach).

### Effect rules

- **Targets (B1).** For a target `t` with label set `L(t)`, every function compiled for `t` must have
  inferred effects within `L(t) ∪ {Panic, Div, Wait}` (E234). In the core this is the existing check
  `ε ⊆ E` with `E = L(t)`, applied to the entry point.
- **`#[server]` (B2).** For a client target, a `#[server]` function `f : τ →ε σ` is replaced by a stub
  `f' : τ →{Net} σ`. The body of `f` is type-checked once, against the server target.
- **Package grants (A4).** Package `p` with grant `G(p)` must have every exported function's effects in
  `G(p)`. This is Theorem 6 of CORE_CALCULUS.md with `E = G(p)`. Attenuation does not change typing; it
  changes which capability value is passed, and its operations may return `Denied`, which the model's
  arbitrary results already allow.
- **UI.** No new rule. Purity of `view` and `update` is the existing check that a function without `uses`
  is pure, and the existing E025 for function values.

### New error codes

| Code | Message | Fix |
|---|---|---|
| E230 | a view or update function cannot use `{effect}`: it must be pure | return a command from `update` with `ui.call(...)` |
| E231 | the route `{pattern}` has `:{name}`, but `{handler}` has no parameter `{name}` (or it cannot be parsed from text) | add `{name}: Int` to `{handler}`, or rename the segment |
| E232 | the routes `{a}` and `{b}` match the same requests | make one pattern more specific, or remove one |
| E233 | `{type}` is not `Wire`, so it cannot cross the network: it contains `{field}: {field_type}` | remove the field, or convert it to plain data |
| E234 | `{name}` uses `{effect}`, which the `{target}` target does not provide (or: module `{m}` is not available on `{target}`) | mark the function `#[server]`, or move the call to server code |
| E235 | `#[server]` function `{name}` returns `Result<_, {E}>`, and `{E}` cannot hold a network error | add `impl From<RpcError> for {E}` (generated) |
| E236 | `ui.list` over `{type}` needs a `key:` that identifies each item | `key: fn(x: {type}) -> Int { x.id }` |
| E237 | a `Str` cannot be used as HTML; text is always escaped | pass it as text, or sanitize it into `TrustedHtml` |
| E238 | the SQL query must be a string literal; values go in the parameter list | `db.query("... where email = ?", [email])` |
| E239 | `http.url({handler}, ...)` does not match its route `{pattern}` | the expected arguments, from the route |
| E270 | dependency `{pkg}` uses `{effect}` in `{function}`, but `drics.toml` does not grant it | grant it: `{pkg} = { version = ..., effects = ["{effect}"] }`, or choose another package |
| E271 | `{pkg}` {new_version} uses `{effect}`, which {old_version} did not | review the change, then `drics grant {pkg} {effect}` |
| E272 | build-time code in `{pkg}` uses `{effect}`; code generation must be pure | pass the input as a value |
| E273 | `{pkg}` calls foreign code (`Unsafe`), which must be granted by name | `effects = ["Unsafe"]`, after reviewing the package |
| E274 | the grant `{grant}` in `drics.toml` names an unknown package, effect, host or path pattern | the closest valid name |

E240 to E269 are reserved for later web and UI features, and E275 to E299 for registry and packaging.

## Checklist (all required before acceptance)

- [x] **Principles:** one way to write a route, a view and a command; effects visible per route and per
  package; purity is checked, not hoped for; every error has a fix.
- [ ] **Reference:** chapters `http.md`, `packages.md`, `targets.md` and `ui.md`.
- [ ] **Proof:** target and package checks are instances of Theorem 6; the `#[server]` stub substitution
  needs a short lemma (the client's effect safety holds with the stub's `{Net}`).
- [ ] **AI:** DricsBench web tier: a CRUD API with validation, a paginated query, a form with
  `#[server]`, a todo UI, a package grant fix from E270. Typed routes and pure views should raise the
  feedback-run rate, because every mistake in them is a check-time error.
- [x] **Compatibility:** nothing existing changes.
- [ ] **Cost:** route checking is linear in the number of routes. Capability attenuation adds one check
  per connection, not per byte. Measure the Wasm size of a todo app (target: under 150 KB compressed,
  without the runtime's optional parts).
- [x] **Security:** this RFC adds the package boundary and closes SQL and HTML injection by type. The
  attack surface it adds is the RPC endpoint, which only accepts `Wire` values and re-checks contracts.

## Alternatives

- **A `server { ... }` block syntax** (PLAN 4.7 and 4.8 mention "`server` blocks"). A router built from
  functions needs no grammar, composes with effect variables, and is the form models already know from
  Express, Go and Axum. This RFC proposes replacing "`server` blocks" with `Router` values.
- **Signals (Solid, Leptos, the TC39 proposal) instead of the Elm architecture.** Signals give
  fine-grained updates, but they are mutable cells read implicitly, which breaks "visible over implicit"
  and value semantics. The TC39 proposal is still early. Reference-counted sharing gives most of the same
  skipping with pure functions.
- **Components with local state (React, SwiftUI `@State`, Compose `remember`).** Convenient, but hides
  state in the framework and makes views impure. Rejected for 1.0. Nested `Model`/`Msg` pairs cover
  reusable components, as in Elm and Lustre.
- **An own renderer for mobile (Flutter, Compose Multiplatform on iOS).** Pixel-identical on every
  platform, but reimplements accessibility, text input and the native look. Kept as the fallback if the
  host-shell approach cannot meet animation targets.
- **Process-level permissions (Node `--permission`, Deno).** Simple, but they cannot tell one dependency
  from another. Rejected as insufficient, though `drics run --deny Net` is useful as an extra layer.
- **Tagged-template SQL (`sql"... ${x}"`).** Readable, but needs a special string form, and the
  literal-plus-parameters rule needs none.
- **Do nothing.** Then 1.0 has no HTTP server and no answer to supply-chain attacks, which are the two
  things a backend team asks about first.

## Open questions

1. Should a broken handler `requires` produce a 400 response (as proposed) or a 422? Should `ensures` on a
   handler ever be checked in release builds?
2. Attenuation granularity: hosts and ports for `Net`, path prefixes for `File`, names for `Env`. Is that
   enough, or are HTTP methods and URL paths needed for `Net`?
3. Should transitive dependencies be able to request effects that the application must approve, or is a
   package only allowed to pass on what it was granted (as proposed)?
4. Compile-time SQL checking against a schema (as `sqlx` does) is valuable but needs a database or a
   saved schema at build time. Is `drics db pull` acceptable in the build?
5. The fixed effect table per target (B1): should `Db` exist on `web` as IndexedDB, or is that a
   different effect?
6. Record update syntax (`Model { draft: s, ..m }`) is used above and is not yet in the language; it needs its
   own small RFC.
7. How are reusable UI components with their own `Msg` composed: an explicit `ui.map(child_view, ToParent)`
   as in Elm, or something lighter?
