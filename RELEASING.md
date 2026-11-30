# Releasing

Four packages ship together at one version:

| Package | Registry | Built from |
| -- | -- | -- |
| `docrs` (library) | crates.io | `crates/docrs` |
| `docrs-cli` (binary `docrs`) | crates.io and GitHub release binaries | `crates/docrs-cli` |
| `docrs-wasm` (WebAssembly, Word) | npm | `crates/docrs-wasm` |
| `pdfrs-wasm` (WebAssembly, Word and PDF, experimental) | npm | `crates/docrs-wasm`, feature `pdf` |

`docrs-compat` (the oracle harness) and the `docrs-wasm` crate are not published.

A version tag publishes everything: `.github/workflows/release.yml` builds the CLI for Linux (x86_64, arm64), macOS (arm64, x86_64) and Windows (x86_64) and both npm tarballs. It then publishes both crates to crates.io and the tarballs to npm, and creates the GitHub release with the archives, the npm tarballs, `SHA256SUMS` and the changelog section (when the release already exists, it only uploads the files). Pushing the tag, or creating a release with a new tag on GitHub, starts it.

A version on crates.io or npm can't be replaced, only yanked or deprecated. Fix forward with a new version.

## Registry access

The publish jobs run in the GitHub environment `release`. Give it required reviewers (Settings → Environments) if you want to approve each publish.

**Trusted publishing** (no stored tokens) is the default. It needs each package to exist on its registry first, so it can be set up only after the first release:

- crates.io: on each of `docrs` and `docrs-cli`, Settings → Trusted Publishing → GitHub. Repository `endigo/docrs`, workflow `release.yml`, environment `release`.
- npm: on `docrs-wasm` and on `pdfrs-wasm`, each Settings → Trusted publishing → GitHub Actions. Same repository, workflow and environment. Allow `npm publish`, because new configurations otherwise allow only `npm stage publish`. npm marks a new trusted publisher "Pending validation" until its first successful publish, and expires it if none comes within 2 days. An expired one can be neither used nor edited: delete it and create a new one. So set up or re-create it no more than 2 days before the release that first uses it, and approve that run's publish jobs within the window. After the release, check that its status shows validated; a validated one does not expire.

**The first `pdfrs-wasm` publish** cannot use trusted publishing: npm configures it on a package that already exists. Publish that version with an `NPM_TOKEN` secret, or by hand from the run's `npm` artifact (`npm publish pdfrs-wasm-VERSION.tgz --access public`) and rerun the failed jobs; then set up trusted publishing on `pdfrs-wasm` too, shortly before the next release (see the 2-day window above). Without either, the publish job publishes `docrs-wasm` and fails at `pdfrs-wasm`.

**Tokens**, for the first release of a package, or instead of trusted publishing. Add them as secrets of the `release` environment. A set `CARGO_REGISTRY_TOKEN` takes precedence over trusted publishing; npm tries trusted publishing first and falls back to `NPM_TOKEN`:

- `CARGO_REGISTRY_TOKEN`: a crates.io API token (crates.io → Account Settings → API Tokens) with the publish-new and publish-update scopes.
- `NPM_TOKEN`: an npm granular access token with read and write access to packages and "bypass two-factor authentication" enabled. npm is phasing out direct publishing with such tokens. When it asks for a one-time password instead (`EOTP`), publish by hand from the run's `npm` artifact (`npm publish NAME-VERSION.tgz --access public`, with your 2FA code) and rerun the failed jobs; the workflow then skips npm.

After the first release, set up trusted publishing: on crates.io at any time, on npm no more than 2 days before the next release (see above). Delete each secret once a release has published without it.

## Each release

1. Set the version in `Cargo.toml`, in `[workspace.package]` and in the `docrs` workspace dependency next to it. `tools/release/version.sh` checks that the two agree. Both npm packages take the same version when `build.sh` builds them.
2. Date the version's section in `CHANGELOG.md`: `## VERSION (YYYY-MM-DD)`, which becomes the GitHub release notes. `tools/release/changelog.sh VERSION` checks for it, and `ready.sh` and `check.sh` fail without it (a `## Unreleased` heading would publish empty notes).
3. Run `tools/release/check.sh` (it needs the minimum Rust toolchain installed, wasm-bindgen-cli at the Cargo.lock version, Node.js 20.19 or newer within 20.x, or 22.12 or newer (the packages are ES modules that the tests also `require()`), and network access: `crates/docrs-wasm/test.sh` installs each tarball and TypeScript with npm) and expect, in order:
   - the version, with a matching `CHANGELOG.md` section;
   - format, clippy and all tests passing;
   - "checks with" the minimum Rust version;
   - both crates packaging (`cargo publish --dry-run`);
   - `docrs --version` showing the version;
   - both npm packages building and their tests passing;
   - finally "nothing; ready to publish (RELEASING.md)".

   The oracle parity gates need the oracle checkout at `.reference/paper-docx` and `.venv/` (and LibreOffice for the loader gate): `cargo run --release -p docrs-compat -- check --upstream-rev 3c0f9a5`.
4. Merge to `main`, then tag the merge commit and push the tag: `git tag vVERSION && git push origin vVERSION` (for 1.1.0: `git tag v1.1.0 && git push origin v1.1.0`). You can also create the release on GitHub with a new tag `vVERSION` on `main`.

The workflow refuses a tag that doesn't match the version, or a version with anything left open (`tools/release/ready.sh`). Each publish step skips what its registry already has, so a failed run can be rerun from the Actions tab.

## Patch release for an older line

When `main` has moved past a line that needs a fix (1.0.2, while `main` was heading for 1.1.0):

1. Branch `release/X.Y.x` from the line's last tag: `git switch -c release/1.0.x v1.0.1 && git push -u origin release/1.0.x`.
2. Open one pull request into `release/X.Y.x` with the fix, the version bump (step 1 above) and the dated `## X.Y.Z (YYYY-MM-DD)` section in `CHANGELOG.md`. Run `tools/release/check.sh` on it.
3. Tag `vX.Y.Z` on that pull request's merge commit in `release/X.Y.x` and push the tag. The workflow publishes it as for any version.
4. Make sure `main` carries the same fixes (cherry-picked or reimplemented) and the `X.Y.Z` section in `CHANGELOG.md`, below the section for the next version.

## Workflow dependencies

- Third-party actions are pinned to full commit SHAs, with the release tag in a trailing comment (`dtolnay/rust-toolchain` follows its `stable` branch, which installs the current stable Rust). To move one, resolve the new tag to its commit and replace both: `gh api repos/OWNER/REPO/git/ref/tags/TAG` gives the object; when its `type` is `tag` (an annotated tag), `gh api repos/OWNER/REPO/git/tags/SHA --jq .object.sha` gives the commit. A branch such as `stable` resolves with `git/ref/heads/BRANCH`. Run `actionlint` afterwards.
- wasm-bindgen-cli is built with `cargo install wasm-bindgen-cli --locked` at the version `Cargo.lock` pins (`.github/actions/wasm-pack`), so Cargo verifies it and a `wasm-bindgen` update needs no other change. `crates/docrs-wasm/build.sh` builds with `--locked`. The npm packages have no dependencies and no lockfile. `crates/docrs-wasm/test.sh` installs each tarball, and a pinned TypeScript, into a temporary consumer.
