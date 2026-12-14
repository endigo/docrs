# 0060. CI, release, workspace dependencies and build profiles

- Status: Accepted
- Date: 2026-12-03

## Context

GitHub Actions build, test and publish the crates and npm packages.

Workspace-wide settings in Cargo.toml and repository attributes encode measured or required choices.

## Decision

- Actions are pinned by commit SHA with the version in a trailing comment the dependency update bot moves together; the Rust toolchain action publishes no releases and is moved by hand.
- the WebAssembly bindings generator-cli is built from crates.io at the Cargo.lock version (checksums verified, nothing else to update).
- The PDF checker is installed on CI and its absence fails tests there.
- Clippy runs per crate as well, because workspace feature unification hides code only a feature uses.
- The Node matrix is the oldest versions the packages' engines allow plus newer LTS lines; the smoke matrix follows serverless platform runtimes.
- Release: a version tag starts it; trusted publishing (OIDC) unless a token secret is set; a manual run builds only; each publish job skips what the registry already has so a failed release can be rerun; `docrs-wasm` is published before `pdfrs-wasm` (a new npm name needs a token or a manual first publish); release notes are cut from a dated CHANGELOG section; release blockers are `TODO(release)` markers, npm `private` and an undated section; the CLI's library dependency and the tag must equal the workspace version.
- Dependency updates come as one grouped PR per ecosystem weekly, gated by CI including MSRV.
- Release scripts: `tools/release/version.sh [TAG]` prints the workspace version after checking the CLI's library dependency and the tag agree; `changelog.sh VERSION` fails unless `CHANGELOG.md` has a dated `## VERSION (YYYY-MM-DD)` section, which the release notes are cut from; `ready.sh VERSION` lists what still blocks a release (`TODO(release)` markers, npm `private`, no dated section).

### Workspace dependency, MSRV and build-profile choices

- MSRV 1.88 (the SHA-2 crate 0.11 needs it); `tools/release/check.sh` checks with it.
- Published crates take compatible updates; Cargo.lock pins the tested set, which `cargo install --locked` uses.
- Exactly one font-reading crate version in Cargo.lock: layout measures variable fonts with it and the font-subsetting crate embeds with it, so advances agree only with one copy; the font-reading crate minor versions move only with the font-subsetting crate (tested by `one_skrifa_measures_and_embeds`).
- `profile.dist` builds the release workflow's CLI binaries with fat LTO and one codegen unit: 21–26% smaller on macOS and Linux and 8% on Windows, for up to three more minutes per target (measured on 1.2.2, #302); `profile.release` stays as it is for local and CI test builds, and `cargo install` from crates.io uses it, since workspace profiles are not published.
- `profile.wasm` (LTO, cdylib only); `profile.wasm-pdf` uses opt-level "s" to keep the PDF package under its 4.06 MB budget (raised from 3.9 MB for ligatures, then from 3.95 MB to 4 MB and to 4.05 MB for the 1.3.0 colour emoji work, #314, and to 4.06 MB for the cell-style resolution of #325, which left it at 4,055,308 bytes; 4.09 MB at 3 before ligatures), at the cost of speed; its JavaScript bindings and the font-subsetting crate are built at "z", which saves about 13 KB at no measured speed cost.
- Test builds use opt-level 1: parity and property suites parse thousands of packages.
- The docrs package excludes `tests/` (they need the root fixture corpus); `test-support` must never be enabled in releases.
- Text is checked out with LF everywhere and fixtures are binary (`-text`), since tests compare bytes and hashes.

## Consequences

Releases are reproducible and rerunnable; pins stay current without manual edits.

Size and compatibility budgets are explicit; breaking one is a decision, not an accident.

## Code

- `.github/workflows/ci.yml`, `.github/workflows/release.yml`, `.github/actions/wasm-pack/action.yml`, `.github/dependabot.yml`
- `tools/release/changelog.sh`, `ready.sh`, `version.sh`, `check.sh`
- `Cargo.toml` (`rust-version`, `[workspace.dependencies]`, `[profile.dist]`, `[profile.wasm]`, `[profile.wasm-pdf]`, `[profile.test]`)
- `crates/docrs/Cargo.toml` (`exclude`, `[features]`)
- `.gitattributes`, `.github/dependabot.yml`
- `crates/docrs/tests/layout.rs`: `one_skrifa_measures_and_embeds`
