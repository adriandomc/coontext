# Security policy

## Supported versions

Coontext is currently in pre-1.0 development. Only the latest release on the
`main` branch receives security updates. There is no LTS branch.

| Version  | Supported          |
|----------|--------------------|
| `0.1.x`  | :white_check_mark: |
| `< 0.1`  | :x:                |

Once the project reaches `1.0.0` this table will be updated to reflect a
proper support window.

## Reporting a vulnerability

**Please do not open public GitHub issues for security vulnerabilities.**

If you believe you have found a security vulnerability in Coontext, report
it privately via one of these channels:

1. **GitHub private security advisory** (preferred) —
   [open a draft advisory](https://github.com/adriandomc/coontext/security/advisories/new).
   This routes directly to the maintainers and creates a private discussion
   thread.
2. **Email** — `adriandomc@gmail.com` with the subject line
   `[coontext-security] <short title>`. PGP encryption is welcome but not
   required.

When reporting, please include:

- A clear description of the vulnerability and its impact.
- Steps to reproduce, ideally with a minimal proof of concept.
- The version (or commit hash) of Coontext you tested against.
- Your operating system and version.
- Whether you intend to disclose the issue publicly, and on what timeline.

## What to expect

| Step | Timeline |
|---|---|
| Initial acknowledgment | Within **72 hours** of receipt. |
| Triage and severity assessment | Within **7 days**. |
| Fix or mitigation in `main` | Within **30 days** for critical issues, longer for lower-severity bugs depending on scope. |
| Public disclosure | Coordinated with the reporter, typically after a fixed release is available. |

We follow a [coordinated disclosure](https://en.wikipedia.org/wiki/Coordinated_vulnerability_disclosure)
model. Reporters are credited in the release notes (and the security
advisory) unless they prefer to remain anonymous.

## Scope

In scope:

- The Coontext binary and its source code in this repository.
- The build, release, and CI workflows under `.github/workflows/`.
- Any first-party scripts under `scripts/`.

Out of scope:

- Third-party dependencies (please report those upstream — we use
  [`cargo-audit`](https://github.com/rustsec/rustsec) and
  [`cargo-deny`](https://github.com/EmbarkStudios/cargo-deny) to track them
  via [RustSec](https://rustsec.org/)).
- The Rust toolchain itself, GitHub Actions runners, or other infrastructure
  Coontext relies on.
- Vulnerabilities that require attacker-controlled local code execution to
  begin with (we assume the user trusts the binary they ran).
- Issues affecting forks or modifications of Coontext that aren't present in
  the upstream code.

## Hardening already in place

The following protections are baked into the codebase and verified by CI:

- **No telemetry / no network access** — Coontext is fully offline. The
  binary makes no outbound connections, has no analytics SDK, and has no
  crash-reporting service. Telemetry crates (`sentry`, `sentry-core`,
  `rollbar`, `bugsnag`) are banned at the supply-chain level via
  `cargo-deny`.
- **Filename sanitization** — `normalize_filename` rejects path traversal
  (`.`, `..`, leading `.`), control characters, Unicode bidi-override
  characters (the [Trojan Source](https://trojansource.codes/) attack class),
  trailing dots, and Windows reserved names.
- **Markdown rewrite safety** — `rename_file` walks markdown via
  `pulldown_cmark`'s offset iterator and only rewrites image references
  **outside** fenced code blocks and inline code spans, so user content
  inside code blocks is preserved verbatim.
- **Secure temp directories** — screenshot temp files go through
  `tempfile::Builder::new().tempdir()`, which uses `mkdtemp(3)` (mode `0700`
  on Unix) — not the world-readable `std::env::temp_dir()`.
- **Corrupt-config recovery** — if `config.json` or `recent.json` fails to
  parse, it's renamed to `.bak` and defaults are used instead of silently
  overwriting the user's settings.
- **Static application security testing** — every push and PR runs:
  - [`cargo-audit`](https://github.com/rustsec/rustsec) (RustSec advisory DB)
  - [`cargo-deny`](https://github.com/EmbarkStudios/cargo-deny) (licenses,
    bans, sources)
  - [`OSV-Scanner`](https://github.com/google/osv-scanner) (Google's OSV DB,
    additional CVE coverage)
  - [`CodeQL`](https://codeql.github.com/) (static analysis for the project's
    language set)
  - `cargo clippy --all-targets -- -D warnings` (treats lints as errors)

## Acknowledgments

Security researchers who have responsibly disclosed vulnerabilities are
listed here, with their permission:

_(none yet — be the first!)_
