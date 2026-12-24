# RFC 0000: <title>

- **Status:** draft | discussion | final comment period | accepted | rejected
- **Area:** language | standard library | tooling | runtime | registry | process
- **Edition:** does this need a new edition? (yes or no, and why)

## Summary

One paragraph: what changes, for whom.

## Motivation

The problem, with real code that is awkward or impossible today. Link to DricsBench tasks or pilot
feedback if they show the problem.

## Design

The change, precisely enough to write the Reference paragraphs from it. Include:

- Syntax, with examples of correct and incorrect code.
- The new or changed error codes, each with its message and fix.
- Effects: does this change what any function can do, or how effects are inferred?

## Checklist (all required before acceptance)

- [ ] **Principles:** visible over implicit, one way, local reasoning, the compiler teaches.
- [ ] **Reference:** the paragraphs to add or change are drafted.
- [ ] **Proof:** if this touches the typing or effect rules, the change to CORE_CALCULUS.md and its Lean proof plan.
- [ ] **AI:** DricsBench tasks that use the feature, and the pass rate before and after with a prototype.
- [ ] **Compatibility:** does any existing code break? If so, the edition and the `drics fix` migration.
- [ ] **Cost:** compile time, run time and binary size impact.
- [ ] **Security:** can this be used to escape the effect system or the sandbox?

## Alternatives

What else was considered, and why this design is better. "Do nothing" is always an alternative.

## Open questions

What must be answered before the final comment period.
