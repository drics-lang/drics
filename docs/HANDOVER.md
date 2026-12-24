# Handover plan for keys and accounts (template)

*Template, December 23, 2026. A PRODUCTION.md Section 14 item ("a written handover plan for keys and
accounts"), and the response to the "one maintainer" risk in Section 13. Hardik fills in the parts in
`<angle brackets>` and keeps the filled-in copy **outside this repository**. This file lists what
exists and where it is kept. It never holds a secret.*

## Rules

1. **No secret is ever in the repository**: no key, password, token, recovery code or personal
   contact detail. This file only says *where* each one is kept.
2. Every secret is in **one password manager** that has an emergency-access or inheritance feature:
   `<password manager, chosen by Hardik>`.
3. One **sealed offline copy** (printed recovery codes and the password manager's emergency kit) is
   kept at `<a physical place, chosen by Hardik>`, and someone Hardik trusts knows it exists.
4. One or two **successors** are named: `<name(s), recorded only in the offline copy>`. They get
   access only through the emergency-access feature, after the waiting period Hardik sets.
5. Hardik checks this inventory **every 3 months**, at the checkpoint (PRODUCTION §11.6), and after
   any account change.

## Inventory

| Asset | Exists today? | Where the credential lives | Recovery path | Successor gets |
|---|---|---|---|---|
| Source code and history | Yes, as files on Hardik's machine; no git yet | (not a secret) | **Offsite backup:** `<where, and how often>` | The backup, and later the repository |
| Domain (for the website and `security@`) | Not chosen | password manager | registrar's account recovery | registrar login |
| Email for `security@<domain>` | No | password manager, plus its 2FA recovery codes in the offline copy | the mail provider's recovery | the inbox (it holds embargoed reports) |
| GitHub organization and repository | No | password manager; 2FA on a hardware key, with a backup key in the offline copy | GitHub recovery codes (offline copy) | owner role, added by Hardik or through GitHub's deceased-user process |
| Release signing | No. Planned as Sigstore keyless signing from CI (OIDC), so there is no long-lived key to hand over | none, if keyless | the CI identity | the CI workflow and the org |
| Any long-lived key, if one is ever made (for example an OpenPGP key for `security@`) | No | a hardware key, or the password manager; revocation certificate in the offline copy | the revocation certificate | a new key; the old one is revoked |
| Package registry (RFC 0012) | No | trusted publishing from CI only, so no tokens | the org | admin role |
| Trademark filing for "Drics" (Neodrics Technologies) | Not filed (docs/TRADEMARK_SEARCH.md) | the filing office's account: password manager | the company's legal papers | the company's representative |
| Neodrics Technologies (the legal entity) | `<yes/no; details offline>` | offline | `<legal contact, offline>` | per the company's own papers |
| AI model accounts and API keys (agents, DricsBench runs) | Yes | password manager. **Never** in `bench/` or any file in the tree | the provider's account recovery | a new key; the old one is revoked |
| Tool installs (Lean, z3, a C compiler) | Yes | (not secrets) | `proofs/lean-toolchain`, `Cargo.lock` and `vendor/` (the Rust toolchain is not pinned yet) | nothing to hand over |

## Steps for a successor

1. Get access through the password manager's emergency access, or through the offline copy.
2. **Secure the accounts first.** Change the passwords and the 2FA on email, GitHub and the domain,
   and revoke Hardik's API keys and any agent keys.
3. **Check the code is intact.** Restore from the offsite backup or the repository. Then run the
   gates in AGENTS.md and `python3 -I bench/stage_check.py`, and compare the result with the last row
   of `bench/HISTORY.md`.
4. **Read, in order:** `AGENTS.md`, `docs/PRODUCTION.md` (Sections 11 to 14), `docs/APPROVALS.md`
   (what was decided and what is pending), the latest `docs/gates/G*.md`, and `SECURITY.md`.
5. **Check the security inbox** for open reports, and keep their embargoes
   (`docs/security/ADVISORY-PROCESS.md`).
6. **Say who maintains Drics now.** Update `SECURITY.md`, this file's inventory and the repository's
   owners. Post a short notice to pilot users.
7. **Decide:** continue, narrow (PRODUCTION §12, kill criteria), or archive the repository read-only
   with a note. Archiving keeps the history public, under Apache 2.0.

## Filled-in copy

Last checked: `<date>`, by `<Hardik>`. Where the filled-in copy is kept: `<offline location>`.
