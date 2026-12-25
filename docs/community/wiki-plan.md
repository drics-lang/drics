# The GitHub wiki: the plan

**Status: a plan, not started.** Nothing is created until Hardik approves it.

## What the wiki is for, and what it is not

The documentation stays in `docs/` of the drics repository, where CI runs every example, and is
published on the website. The wiki must not copy it: two copies drift, and only one is tested.

The wiki holds what the community writes and keeps up, which needs no review by CI:

| Page | What it holds |
|---|---|
| Home | One paragraph on Drics, then links: website, docs, roadmap board, starter issues, Discussions, and the pages below |
| FAQ | Short answers with links to the docs: why effects, why no null, how Drics compares, is it ready for production (no, not before 1.0) |
| Troubleshooting | Build and install problems by platform (Rust version, C compiler, Windows, macOS), each with its fix, collected from issues |
| Editor setup | VS Code, Neovim, Helix, Emacs, Zed with `drics lsp`, plus the TextMate grammar once issue #6 lands |
| Using Drics with AI agents | `drics mcp`, `drics check --json`, the guide for models, prompts that work |
| Projects using Drics | Programs and libraries people built, one line each, added by their authors |
| Glossary | Effect, grant, capability, edition, trace, replay, and so on, each linking to its reference paragraph |
| Release notes index | Links to each release's notes on the website, once releases exist |

## Who can edit

- **Restrict editing to collaborators** (Settings > General > Features > Wikis) until the public
  beta. Anyone can read it. Contributors propose changes in an issue or in Discussions.
- After the beta, Hardik decides whether to open editing to everyone. Open wikis get spam, and
  GitHub sends no review or notification for wiki edits.

## Rules for the pages

- Link to the docs; don't restate a rule from the reference.
- Every code sample names the Drics version it was tried with.
- No personal details and no secrets, as in the repository.
- Each page ends with "Last checked: date, version".

## Steps (after approval)

1. Turn on Wikis for `drics-lang/drics`, restricted to collaborators.
2. Write Home, FAQ, Troubleshooting, Editor setup and Glossary from the existing docs and issues.
3. Link the wiki from the README, the website's community page and CONTRIBUTING.md.
4. Add a roadmap task: review the wiki at each release.
