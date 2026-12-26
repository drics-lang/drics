# Research: building and deploying full-stack apps (late 2026), and what Drics should do

*December 26, 2026. Background for [RFC 0003](../../rfcs/0003-web-and-ui.md) (web, UI and package
capabilities) and for the 1.0 scope in [PLAN.md](../PLAN.md), Section 1. It does not repeat
[backend-web-mobile.md](backend-web-mobile.md) (concurrency, Wasm and the Component Model, UI models,
the npm worms of 2025); it adds what that file left out: the day-to-day problems of full-stack work,
the cost of deploying it, and a ranked list of small steps. Claims with a link were found in web
searches this session. Numbers from vendors are marked "(vendor claim)". Where sources disagree, the
disagreement is stated, not resolved. Most sources on developer pain are blogs and forum posts, not
studies; they are used to find the recurring complaints, not to measure them.*

## 1. Summary

A full-stack app in late 2026 is usually two programs (a browser bundle and a server) in one or two
languages, joined by an API layer, a schema-validation library, an ORM with its own migration tool, an
auth library, a bundler, a meta-framework, and a container or serverless deployment. Each joint is a
place where types drift, a security check is forgotten, or a dependency can be hijacked.

The recurring complaints, in order of how often the sources raise them:

1. **Complexity at the client/server boundary.** State of JS 2025 says meta-frameworks "straddle the gap
   between client and server, which leads to a lot of complex issues"; Next.js App Router complaints
   center on caching and on `"use client"` / `"use server"` boundaries.
2. **The same type and validation written two or three times** (TypeScript type, Zod schema, database
   schema, OpenAPI document), with codegen or inference to keep them in step.
3. **Security holes at the joints**: server actions that are public endpoints without auth checks,
   middleware bypasses, secrets shipped in client bundles, SSRF in framework internals, and a steady
   stream of npm worms in 2026.
4. **Deployment cost and cold starts**: large runtimes and images, sleeping free tiers, 10 ms CPU limits
   at the edge.
5. **Churn**, which hurts people and AI models alike: Remix dropped React, Lucia was deprecated, Auth.js
   went into maintenance, Next.js reversed its caching defaults.

Drics already has three answers no mainstream stack has together: effects in every signature
(capabilities), contracts, and a native single binary. Section 7 turns them into 20 concrete proposals.
The ranking in Section 8 says: **do the server-rendered web first** (typed routes, `Wire` types, safe
HTML, SQLite with migrations, sessions, forms), because one maintainer can ship it in about eight small
releases and it already makes a useful full-stack app; then add the browser Wasm target and
`#[server]` functions from RFC 0003 Part B; then mobile.

## 2. Pain points of full-stack work

### 2.1 Duplicated types and validation, and the API glue between them

- The usual TypeScript answer is tRPC (types inferred from the server, input validated by Zod) for
  internal TypeScript-only apps, and OpenAPI or GraphQL with codegen for anything else. Blog comparisons
  agree on the trade-off: tRPC needs no codegen but locks both ends to TypeScript; OpenAPI and GraphQL
  need a generation step and "easy to drift" manual types otherwise
  ([pockit](https://dev.to/pockit_tools/rest-vs-graphql-vs-trpc-vs-grpc-in-2026-the-definitive-guide-to-choosing-your-api-layer-1j8m),
  [Better Stack](https://betterstack.com/community/guides/scaling-nodejs/trpc-vs-graphql/)).
- SvelteKit's remote functions (`query`, `form`, `command`, `prerender`, experimental since Kit 2.27)
  **require** a Standard Schema validator or an explicit `'unchecked'` for any function that takes input
  ([SvelteKit docs](https://svelte.dev/docs/kit/remote-functions),
  [issue 14612](https://github.com/sveltejs/kit/issues/14612)). This is the field converging on the
  rule "a server function must validate its input", enforced by the framework.
- State of JS 2025's back-end page lists the difficulty of "typesafe, TypeScript-compatible APIs" as a
  pain point ([State of JS 2025, back-end](https://2025.stateofjs.com/el-GR/libraries/back-end-frameworks/)).

**What it means:** the type of a request body exists as a TypeScript type, a validation schema, a
database row type and often an OpenAPI schema. A language where one declaration is all four removes a
whole class of glue code and bugs.

### 2.2 The client/server boundary, hydration and caching

- Next.js App Router: the most cited problems are a four-level cache that was the "biggest source of
  confusion", defaults reversed in Next.js 15 after user reports, and confusion over which components run
  where ("`use client` hell")
  ([EdgeOne](https://pages.edgeone.ai/resources/nextjs-app-router-in-production),
  [PropelAuth](https://propelauth.com/post/nextjs-challenges),
  [Flightcontrol migration report](https://flightcontrol.dev/blog/nextjs-app-router-migration-the-good-bad-and-ugly)).
  Counterpoint: some developers report Next.js 15 "finally stopped fighting me"
  ([dev.to](https://dev.to/frankdotdev/nextjs-15-the-app-router-finally-stopped-fighting-me-4if1)).
- State of React 2025 found Next.js "widely used but not particularly beloved", and doubts over server
  components ([The Register](https://www.theregister.com/2026/02/17/react_survey_shows_tanstack_gains/)).
  A secondary summary of State of JS 2025's free-text answers lists React issues, "excessive complexity",
  performance, state management and choice overload as the top five struggles
  ([codercops](https://blog.codercops.com/blog/state-of-javascript-2025-survey-2026); not checked
  against the official data). The survey's response count is reported as 13,002 by one source and over
  25,000 by another ([InfoQ](https://www.infoq.com/news/2026/03/state-of-js-survey-2025),
  [Strapi](https://strapi.io/blog/state-of-javascript-2025-key-takeaways)).
- Hydration: server-rendered HTML must be re-run in the browser before it responds, which hurts
  Interaction to Next Paint. Islands (Astro) hydrate only interactive parts; resumability (Qwik) tries
  to skip replay entirely; both have critics (one 2026 post reports 400 kB of serialized JS for a small
  Qwik demo, an anecdote) ([patterns.dev](https://patterns.dev/vanilla/islands-architecture),
  [unlighthouse](https://unlighthouse.dev/learn-lighthouse/inp/hydration-issues),
  [Ryan Carniato](https://dev.to/ryansolid/islands-server-components-resumability-oh-my-319d)).

**What it means:** the boundary is decided by file names, string directives and caching heuristics. In
Drics the boundary can be decided by effects (RFC 0003, B1): code that uses `Db` cannot run in a browser.

### 2.3 State management and server state

- "State management" is in the top five front-end struggles (above). The 2026 answer for rich apps is a
  sync engine: Zero reached 1.0 in June 2026 ([InfoQ](https://infoq.com/news/2026/06/zero-version-1));
  ElectricSQL, PowerSync, InstantDB and others sync database subsets to the client
  ([Smashing Magazine](https://smashingmagazine.com/2026/05/architecture-local-first-web-development/),
  [Neon](https://neon.com/blog/comparing-local-first-frameworks-and-approaches)). One competitor's page
  says Electric's hosted cloud shut down in September 2026 after its team joined Databricks
  ([RxDB](https://rxdb.info/articles/alternatives/electricsql-alternative.html)); not confirmed from an
  Electric source.
- Most CRUD apps do not need a sync engine: server-rendered pages plus a few interactive parts (htmx,
  LiveView) keep state on the server, where it already is (Section 6).

### 2.4 Build tooling, configuration and churn

- A typical TypeScript full-stack app configures a bundler, TypeScript, a linter, a formatter, a test
  runner, a CSS pipeline and the meta-framework separately. One htmx case study reports an admin bundle
  falling from 800 KB to about 50 KB and a faster build after leaving a React SPA, with a slightly higher
  server p95 (single case study,
  [dev.to](https://dev.to/mahmut_gndzalp_c736ac4b/why-we-switched-from-react-to-htmx-in-production-a-200-site-case-study-5hgk)).
- Churn in 2025 and 2026: Remix 3 is a rebuild that leaves React, and Remix 2 apps are pointed to React
  Router 7 "framework mode" ([InfoQ](https://www.infoq.com/news/2025/08/remix-run-v3-drops-react),
  [Remix blog](https://remix.run/blog/wake-up-remix)); Lucia auth was deprecated and turned into a guide
  ([lucia-auth/lucia](https://github.com/lucia-auth/lucia)); Auth.js is now maintained by the Better
  Auth team ([announcement](https://github.com/nextauthjs/next-auth/discussions/13252)).
- Rust full-stack (Leptos, Dioxus) avoids JavaScript tooling but has long builds: one review says a full
  rebuild "breaks your concentration", and one Spanish-language post reports 90-minute production
  builds for Dioxus ([reintech](https://reintech.io/blog/leptos-vs-yew-vs-dioxus-rust-frontend-framework-comparison-2026),
  [ecosistemastartup](https://ecosistemastartup.com/dioxus-en-produccion-90-minutos-por-build-en-rust/));
  neither is a measurement.

### 2.5 Auth, sessions and CSRF

- Authentication is the part most often outsourced or copied: the Lucia author's conclusion was that a
  library was the wrong shape and that a guide to writing sessions is better
  ([lucia-auth/lucia](https://github.com/lucia-auth/lucia)). Hosted auth adds a per-user bill and a
  vendor in the login path (general knowledge).
- Next.js says every exported server action is a public HTTP endpoint that needs its own authorization
  check, even if nothing imports it; page-level auth does not protect it; full CSRF protection needs
  `allowedOrigins` ([Next.js data security](https://nextjs.org/docs/app/guides/data-security),
  [OWASP Next.js cheat sheet](https://cheatsheetseries.owasp.org/cheatsheets/Nextjs_Security_Cheat_Sheet.html),
  [Arcjet](https://dev.to/arcjet/nextjs-server-action-security)).

### 2.6 Database migrations

- Neither Prisma nor Drizzle has a `migrate down`; a rollback is a new forward migration. Prisma detects
  drift only with a shadow database, so only in development; Drizzle users report undetected drift from
  `push` and journal conflicts when several people generate migrations
  ([Prisma rollbacks](https://www.prisma.io/docs/orm/migrations/rollbacks-and-recovery.md),
  [Prisma troubleshooting](https://www.prisma.io/docs/orm/prisma-migrate/workflows/troubleshooting),
  [SitePoint](https://www.sitepoint.com/drizzle-prisma-migration-production-guide-team-decision/),
  [Liquibase post](https://javascript.plainenglish.io/drizzle-database-migrations-saved-by-liquibase-85287704f003)).
- Rails 8 went the other way: SQLite is a supported production database, and Solid Queue, Solid Cache
  and Solid Cable replace Redis with database tables, so one server holds the whole app; one guide runs
  it on one server for about 36 EUR a month
  ([AppSignal](https://blog.appsignal.com/2024/10/07/whats-new-in-ruby-on-rails-8.html),
  [Akita](https://akitaonrails.com/en/2026/02/20/sqlite-kamal-rails-deploy-without-drama-behind-the-m-akita-chronicles/),
  [Solid Queue](https://github.com/rails/solid_queue)). Solid Queue's own README says it is fastest on
  MySQL or PostgreSQL, so SQLite trades throughput for simplicity.

### 2.7 Forms, i18n, testing and CI

- **Forms** repeat the validation problem (2.1) and add error display per field. SvelteKit's `form`
  remote function returns field errors from the schema (above). (Little 2026 evidence beyond docs.)
- **i18n**: no strong 2026 sources found in this session. General knowledge: message keys are strings,
  missing keys are found at run time, and plural rules come from ICU libraries.
- **Testing**: a full-stack test typically needs a browser, a running server and a database. Next.js
  production guides list testing App Router code as a challenge
  ([EdgeOne](https://pages.edgeone.ai/resources/nextjs-app-router-in-production)).
- **Slow CI** comes from dependency installs, type-checking and bundling (general knowledge; TypeScript
  7's Go compiler is 8 to 12 times faster, per backend-web-mobile.md).

## 3. Deployment cost and complexity

| Factor | What the sources say | What makes it cheap |
|---|---|---|
| **Cold start** | Consistent ordering across sources: Rust and Go lowest, Node and Python middle, Java without SnapStart highest. Numbers vary widely: one 2026 post gives Rust 14 ms, Go 45 ms, Node 122 ms, Java 365 ms; another gives Go 112 ms, Rust 125 ms, Node 285 ms ([dev.to/aws](https://dev.to/aws/cold-starts-are-dead-5fod), [Reintech](https://reintech.io/blog/aws-lambda-performance-benchmarks-2026-nodejs-python-go-rust), [Wikipedia](https://en.wikipedia.org/wiki/AWS_Lambda)). No authoritative benchmark found | AOT native code, no VM or JIT warm-up, little work before `main` |
| **Wasm edge** | Spin on Akamai Functions starts in under 0.5 ms (vendor claim); vendors cite 100 to 500 ms for central serverless ([Akamai, Mar 2026](https://www.akamai.com/blog/developers/2026/mar/build-serverless-functions-zero-cold-starts-webassembly-spin), [Fermyon](https://fermyon.com/blog/introducing-wasm-functions), [Akamai, Nov 2026](https://www.akamai.com/blog/edge/2026/nov/akamai-functions-business-case-edge-native-serverless)) | A small Wasm component per request; WASI 0.3 is ratified (backend-web-mobile.md 2.3) |
| **Edge limits** | Cloudflare Workers free: 10 ms CPU per request, 128 MB per isolate (shared by JS heap and Wasm), 100,000 requests a day, 3 MB compressed Worker size; the docs disagree on whether compressed or uncompressed size counts ([limits](https://developers.cloudflare.com/workers/platform/limits/), [resource limits](https://developers.cloudflare.com/workers/writing-workers/resource-limits/)) | Little CPU per request, small Wasm, no large runtime in the bundle |
| **Image size** | Go on `scratch` or `distroless/static`: about 2 to 9 MB; Node on distroless: about 120 to 130 MB, plus `node_modules` ([oneuptime](https://oneuptime.com/blog/post/2026-02-08-how-to-choose-between-scratch-and-distroless-base-images/view), [iximiuz](https://labs.iximiuz.com/tutorials/gcr-distroless-container-images)). Pull-time effect claimed, not measured | One static binary, no interpreter, no package directory |
| **Cheap hosts** | Render keeps a free web service that sleeps after 15 minutes and takes about a minute to wake; Fly.io and Railway are trial credit or pay as you go, smallest machines around 2 to 7 USD a month by third-party counts ([Render](https://render.com/articles/platforms-with-a-real-free-tier-for-developers-in-2026), [flaviocopes, Sept 2026](https://flaviocopes.com/hosting-free-tiers/), [findstack](https://findstack.com/resources/railway-vs-render-vs-fly-io)). Sources disagree on Railway's free credit | Low idle memory (fits the smallest machine), fast wake from sleep, SQLite on a volume instead of a paid database |
| **Static vs server rendering** | Server-rendered HTML costs more server CPU than JSON; a single case study saw p95 rise from 180 to 220 ms after moving to htmx ([dev.to](https://dev.to/mahmut_gndzalp_c736ac4b/why-we-switched-from-react-to-htmx-in-production-a-200-site-case-study-5hgk), [Better Stack](https://betterstack.com/community/comparisons/htmx-vs-react/)) | Native-speed templating; static pages pre-rendered at build time and served from the same binary or a CDN |
| **Server-driven UI** | Blazor Server needs a live connection per user and cannot work offline ([Microsoft, via Elixir Forum](https://elixirforum.com/t/blazor-net-6-vs-phoenix/43800)); per-connection server memory is a known LiveView cost ([Elixir Forum](https://forum.elixirforum.com/t/the-costs-of-liveview/35874)) | Stateless request/response for most pages; connections only where real-time is needed |

**Takeaway.** The cheapest deployment in 2026 is one small native binary with an embedded SQLite file on
one small VM (the Rails 8 shape, without Ruby's memory cost), or a Wasm component at the edge. Drics
compiles through C, so both are reachable: native through the system C compiler with static linking, and
Wasm through clang's `wasm32` target ([RFC 0010](../../rfcs/0010-native-backend.md), Section 1.5).
Drics's own idle memory and binary size for an HTTP server must be measured before they are claimed.

## 4. Security problems of web stacks

| Problem | 2025 to 2026 evidence | Root cause |
|---|---|---|
| **Supply chain** | OWASP Top 10 2025 adds "Software Supply Chain Failures" as A03 ([OWASP](https://owasp.org/Top10/2025/0x00_2025-Introduction/)). 2026 npm campaigns: Mini Shai-Hulud (May, 373 versions in 169 packages, entry through a project's GitHub Actions pipeline), Red Hat namespace (June), AsyncAPI pipelines (July), a 400-package wave including Keyv and Cacheable (August), ChainDrop (868 to over 1,300 packages, counts differ by source); the worm's source code was published in May 2026 ([Unit 42](https://unit42.paloaltonetworks.com/monitoring-npm-supply-chain-attacks/), [The Hacker News](https://thehackernews.com/2026/04/self-propagating-supply-chain-worm.html), [The New Stack](https://thenewstack.io/npm-supply-chain-worm-attack/), [TechRadar](https://techradar.com/pro/security/new-chaindrop-worm-poisons-over-1-300-npm-packages-keyv-and-cacheable-among-those-hit)) | Every package has the process's full authority; install scripts; stolen publish tokens |
| **Server actions as hidden endpoints** | Next.js: CVE-2026-64643 (action IDs exposed, dispatch without checking the manifest), CVE-2026-64649 (SSRF in server actions on custom servers), and a May 2026 release with 13 advisories (DoS, middleware bypass, SSRF, cache poisoning, XSS) ([GitLab advisory](https://advisories.gitlab.com/npm/next/CVE-2026-64643/), [Netlify](https://www.netlify.com/changelog/2026-07-21-nextjs-security-vulnerabilities/), [Vercel](https://vercel.com/changelog/next-js-may-2026-security-release)). Severity labels differ between vendor pages | An endpoint is created by a directive; auth is the author's job in each function |
| **Middleware bypass** | CVE-2025-29927 (CVSS 9.1): an internal header skipped middleware, so auth checks there were skipped; self-hosted only ([JFrog](https://jfrog.com/blog/cve-2025-29927-next-js-authorization-bypass/)) | Auth in a separate layer from the handler it protects |
| **Secrets in client bundles** | A scan of about 5 million apps found over 42,000 tokens of 334 types in JavaScript bundles (vendor study, [BleepingComputer](https://www.bleepingcomputer.com/news/security/what-5-million-apps-revealed-about-secrets-in-javascript/amp/), [The Hacker News](https://thehackernews.com/2026/01/why-secrets-in-javascript-bundles-are.html)); `NEXT_PUBLIC_` variables are inlined at build time, and a server variable can still leak through a shared module ([Socket](https://socket.dev/npm/package/@snytch/nextjs)) | The build tool, not the type system, decides what reaches the browser |
| **Broken access control and SSRF** | A01 in OWASP 2025, which now absorbs SSRF ([The Register](https://www.theregister.com/2025/11/11/new_owasp_top_ten_broken/)) | Authorization is a convention; outgoing requests have no allow-list |
| **Injection (SQL, XSS)** | A05 in OWASP 2025, out of the top three for the first time ([heise](https://heise.de/-11098478)) | Mostly solved by parameterized queries and escaping templates, when used |
| **Error handling** | New A10 "Mishandling of Exceptional Conditions" (failing open) ([Qualys](https://blog.qualys.com/qualys-insights/2026/06/15/what-changed-in-owasp-top-10-2025-and-recommendations-for-each-category)) | Exceptions that skip checks; errors that leak details |

Drics already answers part of this: per-package effect grants and lock-file effect diffs (RFC 0012,
0.9.26: E270, E271), `Net` grants with HTTPS and SSRF defaults (0.9.19), `Net.listen` grants (0.9.21),
trace redaction (0.9.19), and no exceptions (errors are `Result`). Section 7 adds the web-specific parts.

## 5. AI-assisted development

- **Outdated and invented APIs.** A 2026 benchmark of 270 real API updates in eight Python libraries
  found omission (42.1%), old API usage (16.4%) and hallucinated APIs dominating failures
  ([arXiv 2604.09515](https://arxiv.org/html/2604.09515)). An industrial study found hallucination rates
  of about 13% for third-party library APIs and about 85% for project-specific APIs
  ([survey, arXiv 2504.20799](https://arxiv.org/pdf/2504.20799)). One vendor's test: a model without
  tools wrote old-API code for 24 of 47 changes (vendor claim,
  [Context7](https://context7.com/guides/why-ai-coding-agents-use-outdated-apis)).
- **Token cost depends on the language and on agent behaviour.** A 2026 study across Python, Java, Rust
  and OCaml found token cost varies by language, and that agents keep spending tokens after they have a
  passing solution ([arXiv 2607.22807](https://arxiv.org/pdf/2607.22807)); already in
  ai-ml-tooling.md and RFC 0007.
- **Hidden conventions are the worst case for a model.** File-based routing, `"use client"`, cache
  directives and framework-specific magic are not visible in the code a model reads; they live in docs
  that change by version (2.2, 2.4). A model writing Next.js must know which major version and which
  router it is in.

**What makes full-stack code cheap and reliable for an AI to write:**

1. Little boilerplate per feature (one declaration for a type, its validation and its wire format).
2. No hidden conventions: where code runs, what it can touch and which URL it serves are in the source.
3. A small, stable API that does not churn: the framework is in the standard library and versioned with
   the language, so a model's training data stays correct longer.
4. Every mistake is a check-time error with a machine-readable fix (RFC 0007), so a feedback loop
   converges in few tries.
5. Few files per feature: a route, its handler and its validation in one place.

## 6. What existing answers do well and badly

| Stack | Does well | Does badly |
|---|---|---|
| **Next.js / RSC** | Largest ecosystem; streaming SSR; server actions remove API glue; deploys to many hosts | Caching confusion, `"use client"`/`"use server"` boundaries, a CVSS 10.0 RCE in the RSC protocol (React2Shell, 2025) and many 2026 advisories; server actions are public endpoints by default (Sections 2.2, 4) |
| **Remix / React Router 7** | Web-standard forms, loaders and actions; progressive enhancement | Project split: Remix 3 leaves React, Remix 2 moves to React Router 7; RSC support still "unstable" ([Remix newsletter](https://remix.run/newsletter/45)) |
| **SvelteKit** | Small bundles; remote functions that must declare a validator | Remote functions still experimental |
| **Phoenix LiveView** | No API layer; state on the server; mature real-time ([pinggy](https://pinggy.io/amp/blog/html_over_websockets_web_moves_back_to_server/)) | A connection and memory per user; latency on every interaction; no offline; accessibility and polish lag, one forum view ([Elixir Forum](https://elixirforum.com/t/what-are-the-benefits-and-drawbacks-of-rendering-html-on-the-server-with-liveview-after-the-first-load/67043)); one public regret post ([swyx](https://swyx.io/liveview-mistake)) |
| **Blazor** | One language (C#) for both sides; per-component render mode (static SSR, server, Wasm, auto) since .NET 8 | Server mode needs a live connection and no offline; Wasm mode downloads a .NET runtime (around 2 MB, weak sources); AOT roughly doubles size ([Microsoft](https://learn.microsoft.com/en-us/aspnet/core/blazor/webassembly-build-tools-and-aot)) |
| **HTMX** | About 14 KB; server-rendered HTML; no client state; CRUD and admin apps fit well ([htmx essay](https://four.htmx.org/essays/when-to-use-hypermedia)) | More round trips; offline, optimistic updates and rich collaboration stay with client frameworks; no types across the boundary |
| **Leptos / Dioxus** | Server functions with the same signature on both sides; small Wasm (Leptos about 25 to 30 KB claimed); Dioxus for desktop and mobile | Rust compile times; macro-heavy APIs; ecosystem churn (Tokio announced a new framework, Topcoat, in July 2026 ([Tokio](https://tokio.rs/blog/2026-07-22-announcing-Topcoat))) |
| **Elm** | Pure views and updates; famously few run-time errors | Small ecosystem; slow release cadence; JavaScript interop only through ports (general knowledge) |
| **Kotlin Multiplatform** | Shares business logic with native UI; Google calls it stable for Android and iOS logic ([Android docs](https://developer.android.com/kmp)); Forbes shares about 90% of logic (vendor claim, [JetBrains](https://blog.jetbrains.com/kotlin/2026/04/helping-decision-makers-say-yes-to-kmp/)) | Teams must align releases of shared modules; the native bridge needs upkeep ([Kotlin docs](https://kotlinlang.org/docs/multiplatform/kmp-for-ios.html)); the server side is a separate concern |
| **Flutter** | One codebase, own renderer, hot reload (backend-web-mobile.md) | Web is the weak target (general knowledge; not re-checked this session); no shared server story |
| **Rails 8** | One server, SQLite, database-backed jobs/cache/websockets, Kamal deploys to any VPS: cheapest serious stack | Ruby's speed and memory; no types across the boundary; JavaScript still needed for rich UI |
| **Laravel** | Batteries included (auth, queues, migrations, mail); Livewire for server-driven UI (general knowledge) | Same shape as Rails: dynamic typing, PHP runtime per host |

**The lesson.** The stacks people praise for productivity (Rails, Laravel, Phoenix) are the ones that put
auth, migrations, jobs and HTML in one coherent box. The stacks people praise for safety (Elm, Leptos,
tRPC) are the ones where one type crosses the boundary. Nobody does both with a single small binary and
capability-checked dependencies. That is the gap for Drics.

## 7. What Drics should do

Status: **exists** (in Drics 0.9.26), **RFC 0003 A/B** (named part), **RFC 0012**, **RFC 0002**, or
**new** (needs an RFC or an addition to RFC 0003). Every new name goes inside a `std.` module, per
Hardik's prelude rule (AGENTS.md). Effort is relative: S (one 0.9.x step), M (two or three), L (a phase).

| # | Proposal | Pain points | Status | Value | Effort |
|---|---|---|---|---|---|
| P1 | **One type end to end: `Wire`.** A record or enum whose fields are `Wire` is automatically `Wire`, with one JSON encoding fixed by the language. The same declaration is the request body, the response, the form, the table row and the client type | 2.1, 5 | RFC 0003 B3 (move to Part A) | High | S |
| P2 | **Typed routes; `requires` on a handler is input validation (400 with the contract's text)**; `drics routes` lists every endpoint with its effects, including generated ones | 2.1, 4 (access control), 5 | RFC 0003 A1, A2; server exists since 0.9.21 | High | M |
| P3 | **Safe HTML by type: `std.html`.** A builder (functions, not a template language) where text is always escaped and raw HTML is `TrustedHtml`, made only by the sanitizer or with `Unsafe` (E237). Server-rendered first; the same values later feed the `ui` layer | 2.2, 4 (XSS) | RFC 0003 A3 (E237); the server-side builder is new | High | S |
| P4 | **Single binary: API + pages + static assets.** `std.http.static_dir("public")` embedded at build time (pure, so E272 holds), with content hashes for cache-busting and gzip/brotli done at build time | 3 | new | High | S |
| P5 | **Secure defaults in `std.http`**: Origin/`Sec-Fetch-Site` check on every non-GET (CSRF), `SameSite=Lax; HttpOnly; Secure` cookies, a strict default CSP and security headers, body-size and time limits; turning any off is visible in code | 2.5, 4 | new | High | S |
| P6 | **SQLite in the standard library, queries as literals.** Bundle the SQLite C amalgamation (public domain, fits the free-software rule) behind a `Db` effect; the query must be a string literal, values are parameters (E238); rows decode into `Wire` records | 2.6, 3, 4 (SQLi) | RFC 0003 A3 (E238); bundled SQLite is new | High | M |
| P7 | **Built-in migrations**: `migrations/0001_name.sql` files, applied in order by `drics db migrate` or at start-up, with checksums stored in a table; a changed applied file or an unknown database change is an error (drift check against the recorded schema, no shadow database); forward-only, as Prisma and Drizzle effectively are | 2.6 | new | High | S |
| P8 | **Sessions and auth in `std.auth`**: password hashing (Argon2id or scrypt, from `std.crypto` or a vetted C library), server-side sessions in SQLite, login rate limit; an authenticated handler takes a `user: Session` parameter, and the router refuses (compile error) a route that writes `Db` without either a `Session` parameter or an explicit `public` marker | 2.5, 4 | new (the "no accidental public write" rule needs Hardik's approval: it is a typing rule) | High | M |
| P9 | **`Secret<T>`**: a type that is not `Wire` (so E233 stops it reaching a client or a response), whose `Display` and trace output are redacted, and which comes only from `Env` or a secrets file | 4 (secrets in bundles) | new; builds on 0.9.19 redaction and RFC 0003 B1 (`Env` absent on `web`) | High | S |
| P10 | **Forms from types**: `std.form.decode<T: Wire>(req)` returns `T` or per-field errors from the `requires` clauses; `std.html.form_for` renders inputs and errors; progressive enhancement (works with no JavaScript) | 2.7, 2.1 | new; builds on P1, P2, P3 | High | S |
| P11 | **In-process HTTP test client**: `http.test(routes).post("/tasks", body)` with no socket, plus an in-memory SQLite per test; runs in `drics test -j` | 2.7 (testing, slow CI) | new; RFC 0002 deterministic simulation later | Medium | S |
| P12 | **Real-time with Server-Sent Events** (one direction, plain HTTP, works through proxies), before WebSockets | 2.3 | new | Medium | S |
| P13 | **Background jobs in the database** (the Solid Queue lesson): `std.jobs` stores jobs in SQLite, runs them in structured tasks, retries with back-off | 2.6, 3 | new; needs RFC 0002 tasks | Medium | M |
| P14 | **Deploy as one artifact**: `drics build --release --static` (musl), `drics package --oci` writes a `FROM scratch` image tarball with no Docker needed, plus a documented systemd unit and a one-VM guide; measure idle memory, start-up and binary size in CI | 3 | new | High | S to M |
| P15 | **Clients for other languages**: `drics routes --openapi` and `--typescript` generate an OpenAPI document and a typed TypeScript client from the routes and `Wire` types, so a Drics backend can serve an existing React, Next.js, Swift or Kotlin frontend today | 2.1, adoption | new (PLAN 4.7 already plans Swift and Kotlin bindings for logic) | High | M |
| P16 | **Wasm edge target**: `drics build --target wasi` produces a WASI 0.3 HTTP component whose imports are its effects; deploy to Spin/wasmtime or another WASI host | 3 | RFC 0003 B1; RFC 0010 1.5 | Medium | M to L |
| P17 | **Targets as capability sets and `#[server]` functions with contracts checked on both sides**, the browser Wasm target, and a stub generator that cannot include server-only code (E234); endpoints from `#[server]` appear in `drics routes` and follow P8's auth rule | 2.1, 2.2, 4 (server actions) | RFC 0003 B1, B2 | High | L |
| P18 | **Pure `ui` layer (Elm architecture)**, server-rendered first with P3, then hydrated by the Wasm target, then mapped to SwiftUI/Compose shells | 2.2, 2.3 | RFC 0003 B4, B5 | High | L |
| P19 | **Checked i18n**: message catalogs as Drics data; a missing key or a wrong placeholder is a compile error; plural rules from CLDR data compiled in | 2.7 | new | Medium | M |
| P20 | **One way, in the standard library, for AI**: `drics new web` creates one fixed layout (`main.drc`, `routes.drc`, `migrations/`, `public/`); the full-stack API lives in `std`, versioned with the language; `drics routes --json` and compact JSON diagnostics give agents the app's shape in few tokens; DricsBench gets a full-stack tier | 5, 2.4 | partly RFC 0007; RFC 0003 checklist names a DricsBench web tier | High | S |

### Notes on the proposals

- **Staging conflict.** RFC 0003 still stages Part B (Wasm, `#[server]`, `ui`) as "2.0, Phase 4", but
  PLAN Section 1 (December 26, 2026) makes Phases 4 and 5 part of 1.0. The RFC's staging text needs
  updating; this document assumes the PLAN decision.
- **Server-rendered HTML before Wasm.** P3, P4, P5 and P10 give Drics a useful web frontend (the
  htmx/Rails/LiveView shape) long before the browser Wasm target exists, with no JavaScript framework
  and no client state. A small optional script (P12's SSE and form enhancement) can be served as a
  static asset. This is the cheapest way to make "full-stack in Drics" true early, and the same
  `std.html` values become the server-side rendering of the `ui` layer later (P18).
- **P8's rule** ("a route that writes `Db` needs a `Session` or an explicit `public`") is the Drics answer
  to Next.js server actions being public by default. It is a typing rule on routes and therefore in the
  trusted base; it needs Hardik's approval and probably belongs in RFC 0003 A1 as an amendment.
- **P6 and the C toolchain.** Because Drics already compiles through C, bundling SQLite is linking one C
  file, not writing a database driver. It needs the `Unsafe`/FFI grant model (RFC 0003 A4, E273) inside
  `std`, and a fuzz and security review like the HTTP parser's (0.9.24).
- **PostgreSQL** is second: SQLite covers the reference app and one-VM deployment first; a
  PostgreSQL wire-protocol client over `std.tcp` follows, and it is in 1.0 (Hardik's decision of
  December 26, 2026; TASKS.md B22).
- **What not to build.** No ORM with its own query language, no GraphQL server, no CSS framework, no
  bundler, no sync engine in 1.0. Each has a large existing answer, and each would multiply the API
  surface an AI must learn.

## 8. Ranking and the order of 0.9.x steps

Ranked by value divided by effort for a one-maintainer project, with dependencies respected:

| Rank | Proposal | Why first |
|---|---|---|
| 1 | P1 `Wire` | Everything else (routes, forms, SQL rows, clients) builds on one shared type |
| 2 | P2 typed routes + `requires` → 400 | Uses the existing server; makes validation one declaration |
| 3 | P3 `std.html` + P5 secure defaults | Small, removes XSS and CSRF by default, and gives a frontend without Wasm |
| 4 | P4 single binary with assets | Small; makes "one file to deploy" true |
| 5 | P6 SQLite + literal SQL | The database the reference app and the cheap deployment need |
| 6 | P7 migrations | Small once P6 exists; removes a whole tool |
| 7 | P9 `Secret<T>` + P8 sessions | Auth is the most copied and most broken part of web apps |
| 8 | P10 forms + P11 test client | Turns the pieces into a productive loop |
| 9 | P14 deploy artifact | Proves the cost claims with measurements |
| 10 | P20 `drics new web` + DricsBench tier | Measures whether the above made AI cheaper |
| 11 | P15 OpenAPI/TypeScript clients | Lets existing frontends adopt a Drics backend |
| 12 | P12 SSE, P13 jobs | Real-time and background work for the reference app |
| 13 | P16 WASI edge | Needs the Wasm path of RFC 0010 |
| 14 | P17 targets + `#[server]` + browser Wasm | Large; the core of RFC 0003 Part B |
| 15 | P18 `ui` layer, then mobile shells | Largest; depends on P17 |
| 16 | P19 checked i18n | Valuable, independent, can slot in anywhere after P3 |

**Proposed step order** (one concern per release, each with tests, CHANGELOG lines and docs; version
numbers continue from 0.9.26, which is frozen, and 0.9.27, the `std.hashmap` merge after the preview):

| Version | Step | Proposals |
|---|---|---|
| 0.9.28 | ~~`Wire` derivation and the language-fixed JSON encoding (E233)~~ already there as the `Data` bound (0.9.11); approved December 26 and found done, so the steps below move up one | P1 |
| 0.9.29 | Typed routes (E231, E232), handler `requires` as 400, `drics routes` (text and `--json`) | P2, P20 (part) |
| 0.9.30 | `std.html` with escaping and `TrustedHtml` (E237); secure defaults (CSRF origin check, cookie flags, CSP, limits) | P3, P5 |
| 0.9.31 | Embedded static assets with hashes; `drics new web` layout | P4, P20 |
| 0.9.32 | Bundled SQLite behind `Db`; literal queries (E238); rows into `Wire` records | P6 |
| 0.9.33 | `drics db migrate`, checksums, drift check | P7 |
| 0.9.34 | `Secret<T>`; `std.auth` (password hashing, sessions) and the route auth rule (after approval) | P9, P8 |
| 0.9.35 | `std.form` and the in-process test client | P10, P11 |
| 0.9.36 | Static build and `drics package --oci`; CI measures binary size, idle memory, start-up | P14 |
| 0.9.37 | Reference app, server-rendered version, deployed; DricsBench full-stack tier | Section 9 |
| 0.9.38 | `drics routes --openapi` and `--typescript` | P15 |
| 0.9.39 | SSE; then `std.jobs` once RFC 0002 tasks land | P12, P13 |
| 0.9.40+ | WASI component target; then RFC 0003 Part B (targets, browser Wasm, `#[server]`, `ui`); then mobile shells; i18n where it fits | P16 to P19 |

Every step that adds an error code, a public name, a typing rule or a security default is in the trusted
base (AGENTS.md) and needs Hardik's approval before merge: in particular 0.9.28 (`Wire` is a built-in
bound), 0.9.29 and 0.9.34 (route typing rules), 0.9.30 (security defaults) and 0.9.32 (FFI in `std`).

## 9. Reference full-stack app: "Crew", a small team task tracker

A shop already exists as `examples/shop.drc`, but a real shop needs a payment provider, which is a paid
external service and hard to test for free. A team task tracker exercises the same parts (accounts, a
database, forms, lists) plus roles, real-time updates, background jobs, mobile and an AI feature, and it
can be deployed for free on one small VM or a free tier. It "makes sense": small teams use one, and it is
small enough to read in an afternoon.

**Version 1 (server-rendered, target 0.9.37):**

1. Sign up, log in, log out; passwords hashed; sessions in SQLite (P8).
2. Workspaces with members and two roles, owner and member; invite by link with an expiring token.
3. Projects and tasks: title, description, status (`Todo`, `Doing`, `Done`), assignee, due date, labels.
4. Task list with filters (status, assignee, label) and pagination; a task page with comments.
5. Forms with field errors from `requires` (title not empty, at most 200 characters; due date not in the
   past) (P10).
6. Activity log per project (who changed what), written in the same transaction as the change.
7. Live updates of the task list through SSE when another member changes a task (P12).
8. Daily digest email or webhook as a background job (P13; webhook first, since sending email needs a
   provider).
9. A JSON API for the same operations, with typed routes and a generated OpenAPI document and TypeScript
   client (P2, P15).
10. Migrations folder with at least three migrations, including one that adds a column to a table with
    data (P7).
11. Tests: handler tests through the in-process client, a migration test, and a test per security
    default (CSRF rejected, HTML escaped, unauthenticated write refused) (P11).
12. Deployment: one static binary with assets and SQLite on a volume; a `FROM scratch` image; published
    measurements (binary size, idle memory, requests per second, start-up time) (P14).
13. `drics effects` and `drics capabilities --deps` output checked into the repository, so a review shows
    which routes touch `Db` and `Net` and which dependencies have which effects.

**Version 2 (after RFC 0003 Part B):** the task board as a `ui` view compiled to Wasm, with drag and
drop; `#[server]` functions replacing the form posts, with the same `requires` checked in the browser;
offline reading of the last loaded board.

**Version 3 (after Part C, and the AI phase):** an iOS and Android app sharing the model, update and
`#[server]` stubs; an optional "summarize this project" feature that calls a model API through a
`Net` grant limited to one host, with a token budget, to exercise the few-tokens goal of PLAN Section 1.

**Success criteria for Crew v1:** under 2,000 lines of Drics including tests; no JavaScript written by
hand except an optional enhancement script under 5 KB; no dependency outside `std`; runs on the smallest
VM of a cheap host; an AI agent given the README and `drics new web` can add a feature (for example
"labels") with fewer feedback runs than the same task in a Next.js and Prisma baseline, measured on
DricsBench.

## 10. Open questions and conflicts

1. **RFC 0003 staging** says Part B is 2.0; PLAN Section 1 says all fields are 1.0. The RFC should be
   updated (Section 7 notes).
2. **The route auth rule (P8)** may be too strict for public forms (a contact form writes `Db` without a
   session). The explicit `public` marker handles it; whether the marker is an attribute or a router
   method (`.public_post(...)`) is open.
3. **HTML builder vs template syntax.** A builder needs no new syntax (the language is frozen) and is
   type-checked; templates are closer to what designers know. This document recommends the builder.
4. **SQLite only, or PostgreSQL in 1.0?** SQLite fits the cost goal; teams with existing PostgreSQL
   databases will ask for it. The PostgreSQL client could follow once a pilot user needs it.
5. **Numbers to measure, not claim:** Drics HTTP server idle memory, binary size, start-up time and
   requests per second, against Go and Node on the same VM. None appear in this document because none
   have been measured.
6. **Weak evidence in this document:** survey counts from secondary sources, htmx and Qwik anecdotes,
   Lambda cold-start figures, free-tier prices (which change monthly) and Blazor Wasm sizes. Re-check
   before quoting.

## Sources

**Surveys and developer experience**
- [State of JS 2025, meta-frameworks](https://2025.stateofjs.com/en-US/libraries/meta-frameworks/); [back-end frameworks](https://2025.stateofjs.com/el-GR/libraries/back-end-frameworks/); [InfoQ summary](https://www.infoq.com/news/2026/03/state-of-js-survey-2025); [Strapi summary](https://strapi.io/blog/state-of-javascript-2025-key-takeaways); [codercops summary](https://blog.codercops.com/blog/state-of-javascript-2025-survey-2026); [The Register on State of React 2025](https://www.theregister.com/2026/02/17/react_survey_shows_tanstack_gains/)
- Next.js App Router: [EdgeOne](https://pages.edgeone.ai/resources/nextjs-app-router-in-production); [PropelAuth](https://propelauth.com/post/nextjs-challenges); [Flightcontrol](https://flightcontrol.dev/blog/nextjs-app-router-migration-the-good-bad-and-ugly); [dev.to counterpoint](https://dev.to/frankdotdev/nextjs-15-the-app-router-finally-stopped-fighting-me-4if1)
- API layers: [pockit](https://dev.to/pockit_tools/rest-vs-graphql-vs-trpc-vs-grpc-in-2026-the-definitive-guide-to-choosing-your-api-layer-1j8m); [Better Stack, tRPC vs GraphQL](https://betterstack.com/community/guides/scaling-nodejs/trpc-vs-graphql/); [SvelteKit remote functions](https://svelte.dev/docs/kit/remote-functions); [SvelteKit issue 14612](https://github.com/sveltejs/kit/issues/14612)
- Hydration: [patterns.dev, islands](https://patterns.dev/vanilla/islands-architecture); [unlighthouse, hydration and INP](https://unlighthouse.dev/learn-lighthouse/inp/hydration-issues); [Ryan Carniato](https://dev.to/ryansolid/islands-server-components-resumability-oh-my-319d)
- Sync engines: [InfoQ, Zero 1.0](https://infoq.com/news/2026/06/zero-version-1); [Smashing Magazine](https://smashingmagazine.com/2026/05/architecture-local-first-web-development/); [Neon](https://neon.com/blog/comparing-local-first-frameworks-and-approaches); [RxDB (competitor page)](https://rxdb.info/articles/alternatives/electricsql-alternative.html)
- Churn: [InfoQ, Remix 3 drops React](https://www.infoq.com/news/2025/08/remix-run-v3-drops-react); [Wake up, Remix](https://remix.run/blog/wake-up-remix); [Remix newsletter 45](https://remix.run/newsletter/45); [Lucia](https://github.com/lucia-auth/lucia); [Auth.js joins Better Auth](https://github.com/nextauthjs/next-auth/discussions/13252); [Tokio, Topcoat](https://tokio.rs/blog/2026-07-22-announcing-Topcoat)
- Migrations: [Prisma rollbacks](https://www.prisma.io/docs/orm/migrations/rollbacks-and-recovery.md); [Prisma troubleshooting](https://www.prisma.io/docs/orm/prisma-migrate/workflows/troubleshooting); [SitePoint](https://www.sitepoint.com/drizzle-prisma-migration-production-guide-team-decision/); [Drizzle and Liquibase](https://javascript.plainenglish.io/drizzle-database-migrations-saved-by-liquibase-85287704f003)
- Rails 8: [AppSignal](https://blog.appsignal.com/2024/10/07/whats-new-in-ruby-on-rails-8.html); [Akita](https://akitaonrails.com/en/2026/02/20/sqlite-kamal-rails-deploy-without-drama-behind-the-m-akita-chronicles/); [Solid Queue](https://github.com/rails/solid_queue)

**Deployment**
- Cold starts: [dev.to/aws](https://dev.to/aws/cold-starts-are-dead-5fod); [Reintech](https://reintech.io/blog/aws-lambda-performance-benchmarks-2026-nodejs-python-go-rust); [Wikipedia, AWS Lambda](https://en.wikipedia.org/wiki/AWS_Lambda)
- Wasm edge (vendor claims): [Akamai, March 2026](https://www.akamai.com/blog/developers/2026/mar/build-serverless-functions-zero-cold-starts-webassembly-spin); [Fermyon](https://fermyon.com/blog/introducing-wasm-functions); [Akamai, November 2026](https://www.akamai.com/blog/edge/2026/nov/akamai-functions-business-case-edge-native-serverless)
- [Cloudflare Workers limits](https://developers.cloudflare.com/workers/platform/limits/); [resource limits](https://developers.cloudflare.com/workers/writing-workers/resource-limits/)
- Images: [oneuptime, scratch vs distroless](https://oneuptime.com/blog/post/2026-02-08-how-to-choose-between-scratch-and-distroless-base-images/view); [iximiuz](https://labs.iximiuz.com/tutorials/gcr-distroless-container-images)
- Hosting: [Render](https://render.com/articles/platforms-with-a-real-free-tier-for-developers-in-2026); [flaviocopes, free tiers](https://flaviocopes.com/hosting-free-tiers/); [findstack](https://findstack.com/resources/railway-vs-render-vs-fly-io)

**Security**
- [OWASP Top 10 2025](https://owasp.org/Top10/2025/0x00_2025-Introduction/); [Qualys](https://blog.qualys.com/qualys-insights/2026/06/15/what-changed-in-owasp-top-10-2025-and-recommendations-for-each-category); [The Register](https://www.theregister.com/2025/11/11/new_owasp_top_ten_broken/); [heise](https://heise.de/-11098478)
- npm 2026: [Unit 42](https://unit42.paloaltonetworks.com/monitoring-npm-supply-chain-attacks/); [The Hacker News](https://thehackernews.com/2026/04/self-propagating-supply-chain-worm.html); [The New Stack](https://thenewstack.io/npm-supply-chain-worm-attack/); [TechRadar, ChainDrop](https://techradar.com/pro/security/new-chaindrop-worm-poisons-over-1-300-npm-packages-keyv-and-cacheable-among-those-hit)
- Next.js: [data security guide](https://nextjs.org/docs/app/guides/data-security); [OWASP Next.js cheat sheet](https://cheatsheetseries.owasp.org/cheatsheets/Nextjs_Security_Cheat_Sheet.html); [Arcjet](https://dev.to/arcjet/nextjs-server-action-security); [CVE-2025-29927 (JFrog)](https://jfrog.com/blog/cve-2025-29927-next-js-authorization-bypass/); [CVE-2026-64643 (GitLab)](https://advisories.gitlab.com/npm/next/CVE-2026-64643/); [Netlify, July 2026](https://www.netlify.com/changelog/2026-07-21-nextjs-security-vulnerabilities/); [Vercel, May 2026](https://vercel.com/changelog/next-js-may-2026-security-release)
- Secrets: [BleepingComputer](https://www.bleepingcomputer.com/news/security/what-5-million-apps-revealed-about-secrets-in-javascript/amp/); [The Hacker News](https://thehackernews.com/2026/01/why-secrets-in-javascript-bundles-are.html); [Socket](https://socket.dev/npm/package/@snytch/nextjs)

**AI-assisted development**
- [API updates benchmark (arXiv 2604.09515)](https://arxiv.org/html/2604.09515); [code hallucination survey (arXiv 2504.20799)](https://arxiv.org/pdf/2504.20799); [Context7 (vendor)](https://context7.com/guides/why-ai-coding-agents-use-outdated-apis); [token cost across languages (arXiv 2607.22807)](https://arxiv.org/pdf/2607.22807)

**Frameworks**
- [htmx, when to use hypermedia](https://four.htmx.org/essays/when-to-use-hypermedia); [Better Stack, htmx vs React](https://betterstack.com/community/comparisons/htmx-vs-react/); [htmx case study](https://dev.to/mahmut_gndzalp_c736ac4b/why-we-switched-from-react-to-htmx-in-production-a-200-site-case-study-5hgk)
- LiveView and Blazor: [Elixir Forum, Blazor vs Phoenix](https://elixirforum.com/t/blazor-net-6-vs-phoenix/43800); [costs of LiveView](https://forum.elixirforum.com/t/the-costs-of-liveview/35874); [LiveView drawbacks thread](https://elixirforum.com/t/what-are-the-benefits-and-drawbacks-of-rendering-html-on-the-server-with-liveview-after-the-first-load/67043); [swyx](https://swyx.io/liveview-mistake); [pinggy](https://pinggy.io/amp/blog/html_over_websockets_web_moves_back_to_server/); [Blazor AOT docs](https://learn.microsoft.com/en-us/aspnet/core/blazor/webassembly-build-tools-and-aot)
- Rust: [reintech comparison](https://reintech.io/blog/leptos-vs-yew-vs-dioxus-rust-frontend-framework-comparison-2026); [Dioxus build-time report](https://ecosistemastartup.com/dioxus-en-produccion-90-minutos-por-build-en-rust/)
- Kotlin Multiplatform: [Android docs](https://developer.android.com/kmp); [JetBrains, April 2026](https://blog.jetbrains.com/kotlin/2026/04/helping-decision-makers-say-yes-to-kmp/); [KMP for iOS](https://kotlinlang.org/docs/multiplatform/kmp-for-ios.html)

**Drics's own documents**: [PLAN.md](../PLAN.md) Sections 1, 4.7, 4.8; [RFC 0003](../../rfcs/0003-web-and-ui.md);
[RFC 0010](../../rfcs/0010-native-backend.md); [RFC 0012](../../rfcs/0012-packages-and-editor-tooling.md);
[backend-web-mobile.md](backend-web-mobile.md); [ai-ml-tooling.md](ai-ml-tooling.md); [CHANGELOG.md](../../CHANGELOG.md).
