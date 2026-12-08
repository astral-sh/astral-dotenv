# dotenv-limbo

dotenv-limbo checks dotenv parsers against the
[astral-dotenv specification](../REFERENCE.md).

Run `cargo test --test limbo` to check astral-dotenv against all the
[test cases](./cases/).

## Testcase format

Give each case a unique ID followed by a short description, as in
`S001-not-utf8.txt`. An ID consists of `S` for the standard grammar or
`X` for extensions, followed by three digits.

Enclose the TOML header in lines containing only `+++`. Leave one blank
line after the header. Everything after that blank line is the input,
including any leading whitespace and the final newline, if present.

Use `description` to explain the behavior under test. The `[expected]`
table lists all final definitions. A string gives the expanded value,
including `""` for an empty assignment. Use `{ unassigned = true }` for a
variable defined without an assignment.

```text
+++
description = "A newline inside double quotes is part of the value."

[expected]
FOO = { unassigned = true }
NEWLINE = "new\nline"
+++

FOO
NEWLINE="new
line"
```

For an input that must fail, use `expected = "FAILURE"` in place of the
table. For example, allowing whitespace around `=` still requires a
complete reference.

```text
+++
description = "Lax assignment preserves the reference grammar."
extensions = ["lax-assignment"]
expected = "FAILURE"
+++

FOO = $
```

In `X` cases, list the extensions to enable in `extensions`. The supported
names are `"lax-assignment"` and `"undefined-variables"`. Omit this field
in `S` cases.

To override the parser's default [resource limits](../REFERENCE.md#resource-limits),
set `max_value_bytes` or `max_total_bytes` in the header before any table.

For non-UTF-8 input or other cases that require exact bytes, set
`base64 = true` and put the standard base64 encoding of the input on a
single line. The line terminator after the encoded text is ignored.
