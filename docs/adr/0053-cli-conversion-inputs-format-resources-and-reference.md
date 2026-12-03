# 0053. CLI conversion inputs: format, resources and reference documents

- Status: Accepted
- Date: 2026-12-03

## Context

`from-markdown`, `from-html` and `from-json` share options; the library reads no image file without a resource directory.

## Decision

- The output format comes from `--format`, never from the output file's extension.
- `from-markdown` infers its source format from the hidden `--from`, else `.html`/`.htm` → HTML and `.json` → editor JSON, else Markdown, as it did before the dedicated subcommands existed.
- Images resolve against `--resource-path`, else the source file's directory (standard input: the current directory).
- A reference document is only read, so irregularities Word tolerates are set aside unless `--strict-package` asks for the guarded refusal.

## Consequences

Old invocations keep working; references from real templates open.

## Code

- `crates/docrs-cli/src/commands.rs`: `markdown_input_format`, `convert`, `open_reference`

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs-cli/src/commands.rs`

```
/// The format `from-markdown` reads: what the hidden `--from` names, else
/// HTML for an .html/.htm file and the rich-text editor JSON for a .json file, as before
/// `from-html` and `from-json` existed, else Markdown.
```

```
// The library reads no image file without a directory; the
// command reads them beside the source file (standard input: the
// current directory).
```

```
/// Open a Markdown reference document. It is only read, so irregularities
/// Word tolerates are set aside unless `strict` asks for the guarded refusal.
```

`crates/docrs-cli/tests/cli.rs`

```
// The fixture whose ZIP directory entries hold empty compressed
// streams: refused by the guarded reader, set aside for a reference.
```

```
// The command decides the format, not the file name.
```
