# dotenv file format

Version: 0.1

Date: December 2026

This specifies the dotenv file format as permitted by astral-dotenv.

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT",
"SHOULD", "SHOULD NOT", "RECOMMENDED", "MAY", and "OPTIONAL" in this
document are to be interpreted as described in [RFC 2119].

The grammar in this document is normative and operates on UTF-8 octets.
It uses Augmented Backus-Naur Form (ABNF) as defined in [RFC 5234] and
extended by [RFC 7405].

[RFC 2119]: https://www.rfc-editor.org/info/rfc2119/
[RFC 5234]: https://www.rfc-editor.org/info/rfc5234/
[RFC 7405]: https://www.rfc-editor.org/info/rfc7405/

## Syntax

[_Syntax_]: #syntax

### File contents

A dotenv file is a valid UTF-8 file. A dotenv file MAY begin with a UTF-8 BOM.

A line terminator is either LF (`\n`) or CRLF (`\r\n`). Every line except
the last MUST have a terminator. The final line SHOULD have a terminator.

A dotenv file MUST NOT contain ASCII control characters (`CTL`), including
NUL and DEL. The only exceptions are horizontal tabs where the grammar
permits `WSP` and LF or CRLF where it permits `newline`.

This restriction applies to the source text. For example, a double-quoted
value may contain the escape sequence `\a`, but a literal bell is a parse error.

A dotenv file contains zero or more records. Each record is an [_Empty line_],
a comment line, or a [_Definition_] with an optional inline [_Comment_].

A record occupies one line unless a quoted [_Value_] spans multiple lines.
A newline inside quotes ends a line but does not end the record.

```abnf
file      = [BOM] *(record newline) [record]
record    = empty-line / comment-line / definition-record

BOM       = %xEF.BB.BF
newline   = LF / CRLF
non-ascii = UTF8-2 / UTF8-3 / UTF8-4  ; RFC 3629, Section 4
```

### Empty line

[_Empty line_]: #empty-line

An empty line is a line that has no contents other than whitespace.

```abnf
empty-line = *WSP
```

### Comment

[_Comment_]: #comment

A comment is a start-of-comment character (`#`) followed by any comment text.

A line containing nothing except a comment may have leading and trailing whitespace.
Any trailing whitespace is within the comment, while any leading whitespace is outside
of it.

```abnf
comment-line = *WSP comment
comment      = "#" *line-char
line-char    = WSP / VCHAR / non-ascii
```

### Definition

[_Definition_]: #definition

A definition defines a [_Variable_], potentially assigning a [_Value_] to it.

All definitions can be prefixed by an optional `export` keyword,
which is equivalent to the same definition without `export`.

The simplest definition defines a [_Variable_] without any assignment:

```shell
FOO
# equivalent
export FOO
```

All other assignments take the form `Variable=Value`, where
[_Variable_] and [_Value_] are their respective grammars and `=`
is a literal `=`.

```abnf
definition-record = *WSP definition (*WSP / inline-comment)
definition        = [%s"export" 1*WSP] variable ["=" value]
```

Leading and trailing whitespace around a definition is ignored. For example:

```shell
# assigns "bar" to FOO despite leading whitespace
    FOO=bar

# equivalent
export   FOO=bar
```

In an assignment, `=` MUST immediately follow the variable. If a bare or
quoted value is present, it MUST immediately follow `=`.

However, implementations MAY choose to augment this behavior; see
[_Extensions: Lax assignment_] for an acceptable extension.

#### Comments on definitions

A [_Definition_] may be followed by an inline [_Comment_].

The definition MUST be separated from the inline comment by at least
one whitespace character.

```abnf
inline-comment = 1*WSP comment
```

For example:

```shell
# value: ""
FOO= #foo

# value: "foo"
FOO=foo # comment

# value: "#foo"
FOO=#foo # comment

# value: "#foo#foo#"
FOO=#foo#foo# # comment
```

Inline comments cannot appear within multi-line values. For example:

```shell
# With LF line endings, MULTILINE has the value "line one\nline two # comment\nline three"
MULTILINE="line one
line two # comment
line three"
```

Observe that the intended inline comment is part of the value.

### Variable

[_Variable_]: #variable

A variable is the left-hand side of a [_Definition_].

A variable has the following pattern `[A-Za-z_][A-Za-z0-9_]*`.

That means that `foo`, `FOO`, `_FOO`, and `_FOO123` are valid variables, while
`123` is not.

```abnf
variable = (ALPHA / "_") *(ALPHA / DIGIT / "_")
```

### Value

[_Value_]: #value

A value is the optional right-hand side of a [_Definition_].

A value takes one of four forms:

- The empty string
- A [_Bare Value_]
- A [_Double-quoted Value_]
- A [_Single-quoted Value_]

```abnf
value      = [bare-value / double-quoted-value / single-quoted-value]
plain-char = "!" / "#" / %x25-26 / %x28-5B / %x5D-7E / non-ascii
backslash  = %x5C
```

The source text of a [_Bare Value_] MUST NOT contain whitespace.

#### Bare Value

[_Bare Value_]: #bare-value

```abnf
bare-value = 1*(reference / bare-char)
bare-char  = plain-char / backslash
```

#### Double-quoted Value

[_Double-quoted Value_]: #double-quoted-value

```abnf
double-quoted-value = DQUOTE *(reference / newline / double-quoted-char) DQUOTE
double-quoted-char  = plain-char / WSP / "'" / double-escape
```

#### Single-quoted Value

[_Single-quoted Value_]: #single-quoted-value

```abnf
single-quoted-value = "'" *(newline / single-quoted-char) "'"
single-quoted-char  = plain-char / WSP / DQUOTE / "$" / single-escape
```

#### Escape sequences

In a [_Bare Value_], a backslash is literal. In a quoted value, an incomplete
escape sequence or one unsupported by that quote style results in a parse error.

In both a [_Single-quoted Value_] and a [_Double-quoted Value_], `\\` represents
a backslash and `\'` represents a single quote.

A [_Double-quoted Value_] also supports the following escape sequences.

| Escape | Character | Code point |
| --- | --- | --- |
| `\"` | Double quote | U+0022 |
| `\a` | Bell | U+0007 |
| `\b` | Backspace | U+0008 |
| `\f` | Form feed | U+000C |
| `\n` | Line feed | U+000A |
| `\r` | Carriage return | U+000D |
| `\t` | Horizontal tab | U+0009 |
| `\v` | Vertical tab | U+000B |

```abnf
single-escape = backslash (backslash / "'")
double-escape = single-escape / backslash (DQUOTE / %s"a" / %s"b" / %s"f"
                                          / %s"n" / %s"r" / %s"t" / %s"v")
```

#### Variable references

In a [_Bare Value_] or a [_Double-quoted Value_], `$NAME` and `${NAME}` both
refer to the [_Variable_] `NAME`. In a [_Single-quoted Value_], `$` is literal.

```abnf
reference = "$" (variable / "{" variable "}")
```

See [_Extensions: Fallbacks_] for `${NAME-word}` and `${NAME:-word}`.

In the source text of a bare or double-quoted value, each `$` MUST begin a
complete `reference`. For example, `$`, `${`, `${}`, and `${FOO` are parse errors
even when the [undefined variables extension][_Extensions: Undefined variables_]
is enabled.

An unbraced reference consumes the longest valid variable name. For example,
`$HOST_PORT` refers to `HOST_PORT`, while `${HOST}_PORT` appends `_PORT` to the
value of `HOST`.

## Semantics

### Interpretation

[_Interpretation_]: #interpretation

Interpreting a dotenv is the process of turning an input matching the [_Syntax_]
above into an [_Environment_].

Interpretation begins with two inputs:

- The dotenv input itself
- Zero or more [_Ambient definitions_]

When interpreted using the rules below, these inputs produce a final [_Environment_],
or an appropriate error.

The resulting [_Environment_] does not contain any [_Variable_]s that were only present ambiently.
In other words, a [_Variable_] must be defined through the dotfile input to be present
in the output [_Environment_], even if the variable's [_Value_] is derived from one or more
[_Ambient definitions_].

### Ambient definitions

[_Ambient definitions_]: #ambient-definitions

Ambient definitions are [_Variable_]s and their evaluated [_Value_]s that are supplied by
the caller during [_Interpretation_].

Ambient definitions can be thought of as an input [_Environment_], i.e. are unique
by variable.

### Definition order

[_Definition order_]: #definition-order

A [_Variable_] may be defined more than once.

Definitions are processed in the following order:

1. [_Ambient definitions_]
2. Input order, i.e. from top to bottom

The last [_Definition_] of a [_Variable_] determines its final value, including no value
if the definition lacks an assignment.

### Value evaluation

Whitespace inside quotes is part of the value, including any leading or
trailing whitespace.

Implementations MUST preserve each LF or CRLF sequence inside single or
double quotes verbatim, including consecutive line breaks.

Implementations MUST interpret escape sequences only once, in the source
text of the value.

For example, `"\\n"` produces a backslash followed by `n`.
Backslashes introduced by [_Variable expansion_] are literal.

The following are illustrative, non-exhaustive examples of definitions:

```shell
# NONE has no known value
NONE

# FOO has the value of the empty string ""
FOO=

# BAR has the value "bar"
BAR=bar

# BAR_SQUARED has the value "barbar"
BAR_SQUARED="$BAR$BAR"

# BAR_DASH_BAR has the value "bar-bar"
BAR_DASH_BAR="$BAR-$BAR"

# BAR_CURLY_SQUARED has the value "barbar"
BAR_CURLY_SQUARED="${BAR}${BAR}"

# With LF line endings, MULTILINE has the value "line one\nline two\nline three"
MULTILINE="line one
line two
line three"

# LITERAL has the value "$FOO", because variables do not expand in single quotes.
LITERAL='$FOO'
```

### Variable expansion

[_Variable expansion_]: #variable-expansion

Variable names are case-sensitive. Each reference expands to the value from
the last [_Definition_] (in [_Definition order_]) of that name earlier in the current interpretation.

Implementations MUST NOT expand the substituted text again.

In the following example, `MESSAGE` has the value `Hello, $NAME`.

```shell
NAME=world
LITERAL='$NAME'
MESSAGE="Hello, $LITERAL"
```

For expansion, a variable is undefined if it has no preceding definition or if
its most recent definition has no assignment (`FOO`). A variable assigned the
empty string (`FOO=`) expands to the empty string.

Referencing an undefined variable results in a parse error unless the
reference supplies a [fallback][_Extensions: Fallbacks_] or the
[undefined variables extension][_Extensions: Undefined variables_] is enabled.

### Redefinitions

A variable's value can refer to itself during redefinition. For example:

```shell
# FOO has value "first"
FOO=first

# FOO has value "first-second"
FOO=$FOO-second

# BAR has value "first-second"
BAR=$FOO

# FOO has no value
FOO
```

A dotenv parser should produce an [_Environment_] containing
two final definitions from this: `(FOO=<NONE>, BAR=first-second)`.

### Environment

[_Environment_]: #environment

An environment is a mapping of unique [_Variable_]s to their expanded
values (per the rules above).

An expanded value may itself be undefined, such as in the redefinition example
above (where a final bare `FOO` evaluates to `FOO=<NONE>`).

## Parse errors

An implementation MUST report a parse error if the input fails to match the
grammar in [Syntax](#syntax) or violates the requirements in [Semantics](#semantics).
An enabled [extension](#extensions) modifies these rules only as explicitly
specified by that extension.

Parsing is atomic. An implementation MUST NOT return any definitions from a
file until it has successfully parsed the entire file.

## Security

### Resource limits

Implementations MAY impose resource limits on parsing and evaluation.
Exceeding any such limit MUST result in a parse error.

What constitutes a reasonable limit is ultimately a domain-specific choice for
each parser and its users. However, the following default limitations
are RECOMMENDED:

- A maximum of 1 MiB per evaluated value
- A maximum of 8 MiB across all evaluated values, including those within superseded definitions

Ambient definitions are already fully evaluated, and therefore do not count towards either limit above.
Their contents count towards both limits only when expanded into a [_Value_] in the dotenv input.

Both limits are measured in bytes of UTF-8 text after escape processing and
variable expansion.

## Extensions

The following extensions to the baseline dotenv format are defined.

Implementations SHOULD NOT enable these extensions by default; users
SHOULD opt into them only when looser parsing is required (for example,
when needed to consume dotenv inputs produced by more relaxed implementations).

Use of extensions is NOT RECOMMENDED.

### Undefined variables

[_Extensions: Undefined variables_]: #undefined-variables

During [_Variable expansion_], implementations MAY substitute the empty string
for an undefined variable instead of reporting a parse error.

### Fallbacks

[_Extensions: Fallbacks_]: #fallbacks

Implementations MAY extend `reference` with `bare-fallback` in a [_Bare Value_]
and `quoted-fallback` in a [_Double-quoted Value_].

```abnf
bare-fallback   = fallback-start *(fallback-char / backslash) "}"
quoted-fallback = fallback-start *(fallback-char / WSP / "'" / double-escape / newline) "}"
fallback-start  = "${" variable ("-" / ":-")
fallback-char   = "!" / "#" / %x25-26 / %x28-5B / %x5D-7C / "~" / non-ascii
```

The fallback (`word`) may be empty and cannot contain variable references.
`${NAME-word}` uses the fallback only if `NAME` is undefined. `${NAME:-word}`
also uses it if `NAME` is assigned the empty string. Otherwise, both forms
expand to the value of `NAME`.

| Definition | `${HOST-localhost}` | `${HOST:-localhost}` |
| --- | --- | --- |
| `HOST` | `localhost` | `localhost` |
| `HOST=` | Empty string | `localhost` |
| `HOST=example.org` | `example.org` | `example.org` |

Using a fallback does not assign a value to `NAME`. An explicit fallback
takes precedence over the [undefined variables extension][_Extensions: Undefined variables_].

An unused fallback MUST still match the grammar, but does not count
toward the [resource limits](#resource-limits).

### Lax assignment

[_Extensions: Lax assignment_]: #lax-assignment

When parsing an assignment within a [_Definition_], implementations MAY
permit any number of spaces or horizontal tabs on either side of `=`.

If whitespace separates `=` from `#`, the `#` starts an inline comment even
when this extension is enabled. For example, `FOO= #foo` still assigns the
empty string, while `FOO=#foo` assigns `#foo`.

With this extension, the following assignment is valid:

```shell
# FOO has value 'foo'
FOO = foo
```

This whitespace does not have to be balanced. For example:

```shell
# FOO has value 'foo'
FOO= "foo"
```