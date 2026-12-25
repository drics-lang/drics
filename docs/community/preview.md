# The private preview: invitation, setup and known gaps (draft)

**Draft, not sent.** For Phase 1 (docs/community/README.md): Hardik invites 5–10 people he trusts,
about January 4–5, 2027, once 0.9.26 has had 7 clean days on the quality clocks
(docs/gates/preview-freeze.md). He sends the invitation himself; nothing here is published or sent
by an agent. Dates and numbers in brackets are filled in on the day from the real results.

---

## The invitation

> Subject: Try Drics before anyone else?
>
> I'm building Drics, a programming language for people and AI agents working together, and
> I'd like you to be one of the first [5–10] people to try it, before the public beta at the end
> of January.
>
> What makes it different: every function says what it may do (read files, use the network,
> run programs), the compiler checks it, and you can run a program with only the permissions
> you grant. Mistakes come with a fix the tool can apply. Programs run on an interpreter or
> compile to native code at about Go's speed.
>
> What I'm asking: an hour or two in the next [two weeks]. Install it, write something small
> you'd normally write in Python or Go, and tell me what confused you, what broke and what you
> liked. Issues and pull requests on GitHub are welcome; so is a plain message.
>
> Start here: https://github.com/drics-lang/drics, and this page: [link to this file on GitHub].
>
> Please don't post about it publicly until the beta. Thank you!

## Setup

You need git, a Rust toolchain (1.97 or later) and, for `drics build`, a C compiler (`cc`). Linux
x86-64 is the tier-1 platform; Windows builds in CI; macOS is untested (a report is welcome).

```sh
git clone https://github.com/drics-lang/drics.git && cd drics
git checkout [the 0.9.26 commit]
cargo build --release
./target/release/drics run examples/hello.drc
./target/release/drics test examples/shop.drc
```

Put `target/release/drics` on your PATH. For your editor, `drics lsp` is a language server; for an
AI agent, `drics mcp` is an MCP server and [docs/guide/drics-for-models.md](../guide/drics-for-models.md)
is the page to give it.

## What to try (pick any)

1. **Write a small tool you know**: a log filter, a CSV report, a word counter. Then run it with
   `drics run FILE --allow Io` and see what it asks for.
2. **Read an error on purpose**: `drics check examples/mistakes.drc`, then `drics fix --dry-run`.
3. **Give it to an AI agent**: ask Claude or another model to write a Drics program using the
   guide for models, and report where it went wrong.
4. **Build it natively**: `drics build FILE -o app && ./app`, and compare the time with `drics run`.
5. **Record and replay**: `drics run FILE --record t.json`, then `drics replay FILE t.json --check`.

## How to report

- A bug or a confusing message: a GitHub issue with the smallest program that shows it, the
  command, and what you expected.
- An idea or a question: GitHub Discussions [once enabled], or a message to Hardik.
- A fix: a pull request. Sign your commits (`git commit -s`) and say if an AI tool helped
  (CONTRIBUTING.md).

## Known gaps (said up front)

- **It's a 0.9 prototype.** The language is frozen until 1.0, but details may still change before
  1.0, and there's no package registry yet (path and git dependencies work).
- **Interpreter speed:** `drics run` is about Python's speed ([1.17]× CPython's time over 20
  programs), slower on call-heavy code. A faster interpreter is planned for the beta (RFC 0014).
  Native code (`drics build`) is about Go's speed ([1.09]× Go's time).
- **Ordered maps:** `Map` keeps keys sorted, so a program that does little but map lookups runs at
  about [2.4]× Go natively. An insertion-ordered `std.hashmap` follows right after the preview
  starts (RFC 0013).
- **Platforms:** Linux x86-64 first. Windows is checked in CI; macOS has not been tested.
- **No editor syntax highlighting yet** (a starter issue); `drics lsp` gives errors and hover.
