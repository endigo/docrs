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

### Workspace dependency, MSRV and build-profile choices

- MSRV 1.88 (the SHA-2 crate 0.11 needs it); `tools/release/check.sh` checks with it.
- Published crates take compatible updates; Cargo.lock pins the tested set, which `cargo install --locked` uses.
- Exactly one font-reading crate version in Cargo.lock: layout measures variable fonts with it and the font-subsetting crate embeds with it, so advances agree only with one copy; the font-reading crate minor versions move only with the font-subsetting crate (tested by `one_skrifa_measures_and_embeds`).
- `profile.wasm` (LTO, cdylib only); `profile.wasm-pdf` uses opt-level "s" to keep the PDF package under its 3.9 MB budget (4.09 MB at 3), at the cost of speed.
- Test builds use opt-level 1: parity and property suites parse thousands of packages.
- The docrs package excludes `tests/` (they need the root fixture corpus); `test-support` must never be enabled in releases.
- Text is checked out with LF everywhere and fixtures are binary (`-text`), since tests compare bytes and hashes.

## Consequences

Releases are reproducible and rerunnable; pins stay current without manual edits.

Size and compatibility budgets are explicit; breaking one is a decision, not an accident.

## Code

- `.github/workflows/ci.yml`, `.github/workflows/release.yml`, `.github/actions/wasm-pack/action.yml`, `.github/dependabot.yml`
- `tools/release/changelog.sh`, `ready.sh`, `version.sh`, `check.sh`
- `Cargo.toml` (`rust-version`, `[workspace.dependencies]`, `[profile.wasm]`, `[profile.wasm-pdf]`, `[profile.test]`)
- `crates/docrs/Cargo.toml` (`exclude`, `[features]`)
- `.gitattributes`, `.github/dependabot.yml`
- `crates/docrs/tests/layout.rs`: `one_skrifa_measures_and_embeds`

## Source comments

The code comments this record replaces, as they read before they were deleted.

`.gitattributes`

```
# Check out text with LF everywhere; tests compare bytes and hashes.
```

```
# Fixtures are byte-for-byte test inputs, some hashed in MANIFEST.sha256.
```

`.github/actions/wasm-pack/action.yml`

```
# Built from crates.io rather than downloaded prebuilt: Cargo verifies
# every crate's checksum, and the version follows Cargo.lock with nothing
# else to update.
```

```
# The tests check pdfrs-wasm's PDF with an independent PDF checker, and fail without it on CI.
```

```
# Each package is tested as npm installs it from its tarball, and a
# TypeScript consumer compiles against its typings.
```

`.github/dependabot.yml`

```
# the dependency update bot keeps the pinned dependencies current.
#
# GitHub Actions are referenced by commit SHA with the version in a comment
# (`uses: owner/action@<sha> # vX.Y.Z`); the dependency update bot moves the SHA and the
# comment together. The composite action under .github/actions has its own
# entry because the workflow directory does not cover it. dtolnay/rust-toolchain
# publishes no releases (its refs are toolchain names such as `stable`), so
# the dependency update bot leaves that pin alone; move it by hand when needed.
#
# Cargo updates keep Cargo.lock fresh, which `cargo install --locked` and the
# release use; a requirement in a Cargo.toml only changes when a new version
# falls outside it. CI, including the MSRV job, gates every update.
#
# One grouped pull request per ecosystem, on Mondays.
```

`.github/workflows/ci.yml`

```
# The workspace build unifies features (tests enable `pdf`), so code
# that only a feature uses is checked without it here.
```

```
# The oldest Node versions the packages' engines allow, and the newer LTS lines.
```

```
# The tests check pdfrs-wasm's PDF with an independent PDF checker, and fail without it on CI.
```

```
# Serverless platforms run the latest minor of each of these.
```

`.github/workflows/release.yml`

```
# Publishes a version tag (v0.1.0): builds the CLI archives and the npm
# tarballs (docrs-wasm and pdfrs-wasm), publishes docrs and docrs-cli to
# crates.io and the tarballs to npm,
# then creates the GitHub release with the archives. Pushing the tag, or
# creating a release with a new tag on GitHub, starts it. Registry access is
# trusted publishing (OIDC) unless the CARGO_REGISTRY_TOKEN or NPM_TOKEN
# secret is set; RELEASING.md has the setup. A manual run builds only.
```

```
# Archives only; the staging folder docrs-VERSION-TARGET also matches docrs-*.*
```

```
# Each publish job skips what the registry already has, so a failed
# release can be rerun.
```

```
# The first publish of a new package name needs NPM_TOKEN or a
# publish by hand (RELEASING.md), so docrs-wasm goes first.
```

`Cargo.toml`

```
# the SHA-2 crate 0.11 needs 1.88; tools/release/check.sh checks with this toolchain.
```

```
# Published crates take compatible updates from the versions tested here;
# Cargo.lock pins exactly what was tested,
# and `cargo install --locked` uses it.
```

```
# The npm packages' builds (crates/docrs-wasm/build.sh). LTO needs the
# crate to be a cdylib only. docrs-wasm builds with "wasm". pdfrs-wasm
# builds with "wasm-pdf": opt-level "s" keeps the PDF engine under the
# 3.9 MB budget (4.09 MB at 3) at the cost of slower conversions.
```

```
# The parity and property suites parse thousands of packages; unoptimized
# builds make them needlessly slow.
```

`crates/docrs/Cargo.toml`

```
# The test suite needs the fixture corpus at the repository root.
```

```
# Test-only escape hatches (raw package mutation). Never enable in releases.
```

`tools/release/changelog.sh`

```
# Exit 1 unless CHANGELOG.md has a dated section for the version,
# "## VERSION (YYYY-MM-DD)", which the release notes are cut from
# (.github/workflows/release.yml):  tools/release/changelog.sh VERSION
```

`tools/release/ready.sh`

```
# List what still keeps a version from publishing, and exit 1 if anything
# does: TODO(release) markers, npm "private", no dated CHANGELOG section
# ("## VERSION (YYYY-MM-DD)"; tools/release/changelog.sh).
#   tools/release/ready.sh VERSION
```

`tools/release/version.sh`

```
# Print the release version (Cargo.toml [workspace.package]) after checking
# that the library dependency the CLI publishes with and, when given, a tag
# (v0.1.0) agree with it:  tools/release/version.sh [TAG]
```
