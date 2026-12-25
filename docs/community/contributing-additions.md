# Additions to CONTRIBUTING.md (draft)

**Draft, not in effect** (see [README.md](README.md)). These two sections go into CONTRIBUTING.md
once approved.

## Sign your commits (DCO)

Every commit must end with a line

    Signed-off-by: Your Name <you@example.com>

(`git commit -s` adds it). It certifies the [Developer Certificate of Origin](https://developercertificate.org/):
that you wrote the change or have the right to submit it under the project's license (Apache 2.0).
There is no contributor licence agreement to sign. A check on each pull request looks for the line.

## AI-assisted contributions

Drics is itself built with AI agents, and AI-assisted pull requests are welcome, on these terms:

- **You are responsible for it.** You have read every line, you understand it, and you can answer
  review questions about it. "The AI wrote it" is not an answer.
- **You ran the checks** in "Build and test" above, and the pull request says what you ran.
- **Say so.** Mention in the pull request that an AI assistant helped, and which parts.
- **Small and focused,** like any pull request: one concern, with tests. Large generated changes
  with no issue or RFC behind them are closed.
- Agents follow [AGENTS.md](../../AGENTS.md), which applies to your assistant too.
