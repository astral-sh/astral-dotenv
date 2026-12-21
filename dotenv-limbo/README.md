# dotenv-limbo

dotenv-limbo is a differential/conformance suite for
evaluating the correctness and/or resilience of various dotenv parsers.

The tests within dotenv-limbo are based on astral-dotenv's own [REFERENCE.md](../REFERENCE.md).

See the test cases under [cases/](./cases/) for specific behaviors under test.

## Running a harness

Run these commands from `dotenv-limbo/` with [uv](https://docs.astral.sh/uv/)
and Cargo. Both Python scripts have uv lockfiles.

```sh
cargo build --manifest-path harness/rust/Cargo.toml
rust=harness/rust/target/debug/dotenv-limbo-rust

mkdir -p results
uv run --locked limbo.py run --check -o results/astral-dotenv.json -- "$rust" astral-dotenv
uv run --locked limbo.py run -o results/dotenv.json -- "$rust" dotenv
uv run --locked limbo.py run -o results/dotenvy.json -- "$rust" dotenvy
uv run --locked limbo.py run -o results/python-dotenv.json -- uv run --locked harness/python-dotenv.py
```

The runner writes one JSON report to stdout, or to a file with `-o`.
Each entry in `results` records the expected result, the parser's response
and the outcome for a testcase ID. For example, to inspect how dotenvy
handles a NUL in a value, run

```sh
uv run --locked limbo.py run -- "$rust" dotenvy | jq '.results.S040'
```

The `standard` group covers `S` cases with default limits. The `limits` group
covers `S` cases with custom limits. The `extensions` group covers `X` cases.
Only astral-dotenv can apply all of these settings. The other bundled
harnesses parse each input with their defaults. A match on a limit case
can mean that the parser rejected the syntax before reaching the limit.

To check for regressions after changing a parser, rebuild its harness and
compare against a saved report from the same harness.

```sh
uv run --locked limbo.py run --baseline results/dotenvy.json -o results/current.json -- "$rust" dotenvy
```

With `--baseline`, the report includes a `changes` map keyed by testcase ID.
Each change has a `before` and `after` outcome. A missing case on either side
is represented by `null`. The runner exits with status 1 if a previously
passing case now fails or is skipped.
With `--check`, any mismatch or skip produces status 1. Otherwise, a completed
run exits with status 0. Invalid testcases, harness errors and timeouts produce
status 2. The timeout applies to the whole command and defaults to 30 seconds.

## Writing a harness

Like [x509-limbo](https://github.com/C2SP/x509-limbo/tree/main/harness),
dotenv-limbo runs an external command and exchanges JSON over stdin and stdout.
The command can take arguments. The runner resolves the executable on `PATH`
and starts it with an empty environment so that expansion cannot pick up
variables from the caller.

Use `compile` to inspect the input or to exercise a harness directly.
Both `compile` and `run` accept `--cases DIR` to select a different corpus.

```sh
uv run --locked limbo.py compile | ./my-harness
uv run --locked limbo.py run -- ./my-harness
```

A harness reads one UTF-8 JSON object. For example, the following suite
supplies the bytes `A\nB=\n` and a single invalid UTF-8 byte.

```json
{
  "version": 1,
  "testcases": [
    {"id": "S001", "input_base64": "QQpCPQo=", "extensions": [], "max_value_bytes": 0},
    {"id": "S002", "input_base64": "/w==", "extensions": []}
  ]
}
```

Decode `input_base64` before parsing. Each testcase supplies an independent
input and an array of extension names. A testcase can also specify
`max_value_bytes` or `max_total_bytes`. An omitted limit uses the default.

Write one UTF-8 JSON object to stdout. Give the harness a stable name and
return exactly one result per ID, in any order.

```json
{
  "version": 1,
  "harness": "my-parser",
  "results": [
    {"id": "S001", "values": {"A": null, "B": ""}},
    {"id": "S002", "error": "invalid UTF-8"}
  ]
}
```

Each result contains an `id` and one of the following fields.

- `values` contains the final definitions. Use `null` for an unassigned
  variable and a string for an assigned one. The runner compares the entire map.
- `error` contains a nonempty diagnostic when the parser rejects the input.
  Any parse error matches `expected = "FAILURE"`. If the parser warns and
  returns definitions, report the definitions.
- `skipped` contains a nonempty reason for skipping the testcase.

Log to stderr and exit successfully even if the parser rejects an input.
Exit nonzero if the harness itself fails. See the [Rust](harness/rust/src/main.rs)
and [Python](harness/python-dotenv.py) harnesses for complete examples.

## Testcase format

dotenv-limbo uses a testcase format that's inspired by
tree-sitter's plain text tests.

Every test is a single `.txt` file whose name is
of the form:

```
TCID-short-slug-desc.txt
```

where:

- `TCID` is a testcase ID of the form `[SX]NNN`, e.g. `S001` or `X001`. The `S` prefix is used for "standards" conforming tests
  while the `X` prefix is used for extensions to the standard.
- `short-slug-desc` is a short-but-useful slug for remembering what the test measures. For example, `leading-space-before-definition`.

Each testcase file has two sections:

- A TOML frontmatter, containing some testcase metadata, including the expected result
- A dotenv body to parse

For example, this is what a testcase might look like:

```text
+++
description = """
Ensures that multi-line double-quoted strings preserve their internal newline.
"""

[ambient]
HOME = "/tmp"

[expected]
FOO = "foo"
NEWLINE = "new\nline"
MOTTO = "/tmp sweet /tmp"
+++

FOO=foo
NEWLINE="new
line"
MOTTO="$HOME sweet $HOME"
```

The optional `[ambient]` table supplies ambient definitions for evaluation.
If omitted, the ambient environment is empty.

In both `[ambient]` and `[expected]`, `FOO = { unassigned = true }` corresponds to `FOO` in the
dotenv body, while `FOO = ""` corresponds to `FOO=`.

To record a failure instead, use a scalar `expected = "FAILURE"` before any tables.

`X` testcases list the extensions they require in the frontmatter, e.g.
`extensions = ["lax-assignment", "undefined-variables"]`.

Any testcase can override the default [resource limits](../REFERENCE.md#resource-limits)
by setting `max_value_bytes` or `max_total_bytes` in the frontmatter.

Some testcases can't be represented as valid UTF-8. In that case, the testcase
should indicate `base64 = true` and provide its contents as a single base64
encoded blob.
