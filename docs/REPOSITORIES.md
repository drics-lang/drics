# Repositories: how the Drics project is laid out on GitHub

*Written December 24, 2026. Hardik approved the layout the same day ("continue as above suggested",
after the three-repository proposal); the open choices below are still his.*

The layout follows what mature language projects do, scaled down to one maintainer with AI agents:

- **CPython** (`python/cpython`) keeps the compiler, the standard library, the tests and the docs
  source (`Doc/`) together. Proposals (`python/peps`), the website, the contributor guide and the
  big benchmark suite (`pyperformance`) are separate repositories.
- **Rust** (`rust-lang/rust`) keeps the compiler, `library/` and `tests/` together. The book, the
  reference and Rust by Example are separate repositories, pinned into the main one so that each
  release ships matching docs. RFCs, the website, the blog, the playground and the registry are
  separate too.
- **Go, Zig and Gleam** are closer to our size. They keep almost everything in one repository, docs
  included, and split off only the website and the package or sample ecosystem.

What they share: **whatever must change in the same commit as the compiler stays with the compiler.**
Whatever has its own audience, its own release rhythm or a costly CI gets its own repository.

## The repositories

| Repository | What it holds | Why it is separate |
|---|---|---|
| `drics-lang/drics` | The language: `src/`, `tests/`, `examples/`, `programs/`, `docs/` (book, reference, api, migration, security, plans), `rfcs/`, `proofs/`, `bench/` (harness and sources), `scripts/`, `vendor/` | The source of truth. A language change, its test, its reference paragraph and its book example land in one commit, and CI checks them together (`check_reference.py`, `check_book.py`) |
| `drics-lang/website` (created Dec 24) | The website: the landing page, install page, blog and news, the playground page, and the **published docs** (book, reference, API) built from the tagged `docs/` of `drics`, one folder per version (`/0.9/`, `/latest/`) | A website edit or a blog post should not run the compiler's CI. It is published with GitHub Pages and has no versions of its own. Python's docs.python.org and Rust's doc.rust-lang.org are built this way, from the main repository's docs |
| `drics-lang/examples` (created Dec 24) | Sample projects for users: starter templates (`cli`, `web-service`, `data-tool`, `library`), complete apps with READMEs, and "how do I" recipes, each one a project with a `drics.toml` and tests | Users copy these and they grow without limit. Their CI builds and tests every project against the latest `drics`, so a change that breaks real code is seen there (the role Rust's crater plays) without slowing the main CI |

### What stays in `drics`, and why

- **`docs/`**, the source of the book, the reference and the API docs. Every code block is run by CI,
  so docs can never drift from the compiler. CPython, Go and Zig keep their docs in the main
  repository; Rust splits its book off but pins it to each release. Only the *rendered site* moves.
- **`programs/`**, the dogfood apps (`todo`, `csvq`, `jsonfmt`, `loglens`, `mdlint`, `rules`). Eight
  test files (`tests/engines.rs`, `fs.rs`, `language.rs`, `mcp.rs`, `modules.rs`, `props.rs`,
  `serve.rs`, `tooling.rs`) run them, and AGENTS.md forbids removing tests. `drics-examples` gets
  *new*, user-facing samples, written for reading and copying.
- **`examples/`**: the short files the README, AGENTS.md (`examples/shop.drc`) and CI use.
- **`rfcs/`**: with one decider, a separate repository adds a step and gives no permission benefit.
  Split it off (as Rust and Python did) when outside contributors start writing RFCs.
- **`proofs/`**: the Lean proofs check `docs/CORE_CALCULUS.md` and must change with it.
- **`bench/`**: the harness, task sources and results tables. Frozen binaries, clock logs and clock
  state are build output and are ignored. `bench/timers/logs/` and `bench/timers/state/` are listed
  in `.gitignore` but were committed before that rule, so they should be untracked
  (`git rm -r --cached`, the files stay on disk).

## The website's address

- `drics.github.io` cannot be had: the GitHub name `drics` belongs to an unrelated account
  (created 2017). `drics.org` is registered by someone else (its name servers are at one.com).
- **`https://drics.neodrics.com` is the address** (live since December 25, 2026), also at
  `https://drics.pages.dev`. `neodrics.com` is Hardik's, on Cloudflare: the record
  `CNAME drics -> drics.pages.dev` points the name at a **Cloudflare Pages** project, `drics`, with
  HTTPS from Cloudflare's certificate for `*.neodrics.com`. It costs nothing: the Pages free plan
  has no charge for a static site and needs no payment method.
- **Why Cloudflare and not GitHub Pages.** GitHub Pages was the first choice (the repository
  publishes from its `gh-pages` branch). On December 25 GitHub never started a Pages build for
  `drics-lang/website`, and connecting Cloudflare to GitHub showed why: the `neodrics` account is
  flagged by GitHub ("This account is flagged, and therefore cannot authorize a third party
  application"). Only Hardik can clear that, with GitHub Support. Until then the site is uploaded
  to Cloudflare by hand (the steps are in the website repository's README). Once the flag is
  cleared, either connect the Cloudflare project to the repository (a deploy on every push to
  `main`) or switch to GitHub Pages; the address stays the same.
- The repositories belong to the organization **`drics-lang`** (created December 24, 2026; GitHub
  Free, $0 budgets with usage blocked, no payment method; owned by `neodrics` and belonging to
  Neodrics Technologies), as `python` and `rust-lang` hold theirs.
- **What is published:** the website with the documentation, approved by Hardik on December 25
  ("make sure we deploy free"; "as a Product owner you can decied what to do and how"). No
  release, binary or announcement: those still wait for Hardik's own words (standing rule 6).

## Wikipedia

Wikipedia keeps an article only about a subject that **independent, reliable sources** have already
covered in depth (its "notability" rule). Articles written by the subject's own makers are a conflict
of interest, and new ones without such sources are usually deleted. Python's article cites books,
journals and the press. For Drics that means waiting for independent coverage: technical press,
conference talks accepted by others, papers or books by other people, wide use. Do not create it
ourselves; when the coverage exists, someone independent can write it, or a draft can go through
Wikipedia's "Articles for creation" review with the conflict of interest disclosed.

## Files and settings in `drics` (the CPython and Rust conventions)

| File | Status | Purpose |
|---|---|---|
| `README.md`, `LICENSE` (Apache 2.0), `NOTICE`, `SECURITY.md`, `AGENTS.md` | exist | |
| `CONTRIBUTING.md` | added | How to build, test and propose a change. Issues first, RFCs for language changes, the four checks from AGENTS.md |
| `CODE_OF_CONDUCT.md` | new, **Hardik's choice of text** | Contributor Covenant 2.1 is the common choice (used by Rust's and many others'). The reporting contact is Hardik's to fill in |
| `.github/CODEOWNERS` | added (`@neodrics`) | Every path is reviewed by the maintainer. The trusted base from AGENTS.md is listed explicitly: `docs/CORE_CALCULUS.md`, `src/builtins.rs`, `src/types.rs`, `.github/`, `tests/.test-count`, `proofs/` |
| `.github/ISSUE_TEMPLATE/` | added | Forms for bug reports, feature requests (which point to RFCs), and docs problems. `config.yml` sends security reports to private reporting |
| `.github/pull_request_template.md` | added | Which issue or RFC the change implements, the four checks, the trusted-base checklist |
| `.github/dependabot.yml` | proposed, **not added** | Would open PRs for crate and Actions updates. Crates are vendored and only Hardik adds them (standing rule 9), so this is for Hardik to decide |
| Branch protection on `main` | **Hardik, in GitHub settings** | PRs required, CI must pass, no force push, linear history |
| Tags `v0.9.25`, release branches `release/1.0` | later | No tag or release until Hardik says so (standing rule 6) |
| `CHANGELOG.md` | later | `docs/APPROVALS.md` and `bench/HISTORY.md` record changes today. When releases start, use a changelog with one fragment file per change (CPython's `Misc/NEWS.d/`, Gleam's `changelog/`), so parallel agents never conflict on one file |

## Things in the public repository that Hardik should look at

The repository is public. These are working notes, and some may not belong in public:

- `docs/TRADEMARK_SEARCH.md`: a trademark search before the filing. Consider moving it out of the
  public repository until the filing is made.
- `docs/HANDOFF.md`, `docs/HANDOVER.md`, `docs/MOVE.md`, `setup-new-laptop.sh`: notes for moving
  machines and handing over to agents.
- `bench/timers/logs/` and `bench/timers/state/`: live clock output, committed before `.gitignore`
  listed them.
- `vendor/`: 119 MB of vendored crates is already in history (pack size 33 MB). Keeping it serves the
  offline-build rule. Rust and CPython do not vendor in git, and `Cargo.lock` plus a vendored release
  tarball would do. That is Hardik's decision. Removing it from history later needs a rewrite of
  every commit.

## Order of work

1. Merge the two laptops' 0.9.25 work and push it (done December 24, 2026).
2. ~~Add the files above to `drics`, and untrack the clock logs and state.~~ Done December 24.
3. ~~Create the organization and the two repositories~~ Done December 24: `drics-lang/drics`
   (transferred), `drics-lang/examples`, `drics-lang/website`. Branch protection on `main` and
   two-factor authentication (needed before the organization can require it) are Hardik's.
4. Push the prepared skeletons. Fill `drics-examples` with four templates and the first apps, and
   build the website once the first tagged release exists.
