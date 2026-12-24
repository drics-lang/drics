# Lessons from Python for Drics

*December 24, 2026. From a review of the Wikipedia article on Python (paraphrased, not quoted)
and of this repository. Suggestions only: none is a decision until it is in docs/APPROVALS.md.*

## Ranked by impact

1. **Breaking changes only with an automatic migration.** Python 3.0 broke compatibility and the
   2.x line lived on for twelve years. Drics has the parts (docs/COMPATIBILITY.md: a Go-style
   promise, editions, `drics fix --edition`), but most rules there are still "Proposed". Approve
   them before 1.0, and make it a rule that every edition change ships with a `drics fix`
   migration, tested against the `examples` repository.
2. **Governance in writing.** Python had one decider for almost 30 years. A dispute ended that in
   2018, and an elected council took over in 2019. Drics has one decider (PRODUCTION.md §10) and no
   written plan for when he is unavailable. Write `GOVERNANCE.md`: how decisions are made, who
   holds keys and domains if he cannot act, and what would trigger a council. Give RFCs kinds, as
   PEPs have: language, process, informational.
3. **Fast by default.** Python's speed comes from outside the reference implementation (C
   extensions, PyPy, Cython), and its global interpreter lock limited threads for decades. Keep
   every semantic choice compilable (RFC 0010), make the native build the normal path before 1.0,
   publish the benchmark history, and rule out a global lock in the concurrency design (RFC 0002).
4. **One package tool, forever.** Python's standard library is a reason people adopt it, and its
   packaging tools (several of them, competing) are a common complaint. Ship one `drics` command
   with lock files and effect manifests (RFC 0012), and never bless a second.
5. **The wedge is AI.** Python spread through teaching, then science, then AI. Drics's counterpart is
   code written by AI agents: publish DricsBench, and present effects as the sandbox for generated
   code. Bring Python interop (RFC 0006) forward so the existing ecosystem can be used early.
6. **A short, quotable philosophy.** The Zen of Python is cited in every design argument, against
   new features too. Put the principles of docs/PLAN.md §3 on one page (`docs/PRINCIPLES.md`) that
   RFCs must cite, and add "Rejected ideas" to rfcs/0000-template.md.
7. **A dated support table.** Python publishes when each version stops getting fixes, about five
   years each, and companies plan by it. PRODUCTION.md §7 plans an LTS every fourth release; with one
   maintainer, keep **one** LTS alive at a time, with a few months' overlap, and publish the dates.
8. **A specification apart from the implementation.** Python has many implementations held together
   loosely. Keep docs/reference and its conformance suite separate from the interpreter, so the VM,
   the native build and a wasm build are all checked against the same tests.

## A Wikipedia article

Wikipedia keeps an article only about a subject that independent, reliable sources have already
covered in depth, and an article written by the project's own makers is a conflict of interest.
Python's article rests on books, papers and the press. Drics first needs independent coverage:
articles in the technical press, a peer-reviewed paper (the effect system or DricsBench), a talk
accepted by an outside programme committee, a book chapter by someone else, or a place in language
surveys. Until then: no article, and at most a Wikidata item.
