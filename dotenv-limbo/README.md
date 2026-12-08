# dotenv-limbo

dotenv-limbo is a differential/conformance suite for
evaluating the correctness and/or resilience of various dotenv parsers.

The tests within dotenv-limbo are based on astral-limbo's own [REFERENCE.md](../REFERENCE.md).

See the test cases under [cases/](./cases/) for specific behaviors under test.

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

base64 = true

[expected]
FOO = "foo"
NEWLINE = "new\nline"
+++

FOO=foo
NEWLINE="new
line"
```

To record a failure instead, use a scalar `expected = "FAILURE"`.

Some testcases can't be represented as valid UTF-8. In that case, the testcase
should indicate `base64 = true` and provide its contents as a single base64
encoded blob.
