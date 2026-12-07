# dotenv file format

This specifies the dotenv file format as permitted by astral-dotenv.

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT",
"SHOULD", "SHOULD NOT", "RECOMMENDED", "MAY", and "OPTIONAL" in this
document are to be interpreted as described in [RFC 2119].

[RFC 2119]: https://www.rfc-editor.org/info/rfc2119/

## File contents

A dotenv file is a valid UTF-8 file. A dotenv file MAY begin with a UTF-8 BOM.

A dotenv file is a sequence of zero or more lines, each terminated by either a LF (`\n`) or a CRLF
(`\r\n`) sequence.

The final line in a dotenv file SHOULD end with a proper line terminator,
but is not required to.

Every line in a dotenv file is either an [_Empty line_], a [_Comment_], or part of a [_Definition_]
made of a [_Variable_] and a [_Value_].

```abnf
file      = [BOM] *(line newline) [line]
line      = empty-line / comment-line / definition [inline-comment]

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

A comment is a a start-of-comment character (`#`) followed by any comment text.

A line containing nothing except a comment may have leading and trailing whitespace
 Any trailing whitespace is within the comment, while any leading whitespace is outside
 of it.

```abnf
comment-line = *WSP comment
comment      = "#" *line-char
line-char    = bare-char / WSP / DQUOTE / "'" / "$"
```

### Variable

[_Variable_]: #variable

A variable is the left-hand side of a [_Definition_].

A variable has the following pattern `[A-Za-z_][A-Za-z0-9_]*`.

In other words, a variable is contains one or more alphanumeric or underscore
characters, and must start with an alphabetic or underscore character.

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
value = [bare-value / double-quoted-value / single-quoted-value]
```

#### Bare Value

[_Bare Value_]: #bare-value

```abnf
bare-value = 1*(reference / bare-char)
bare-char  = %x00-08 / %x0B-0C / %x0E-1F / "!" / "#" / %x25-26 / %x28-7F
           / non-ascii
```

#### Double-quoted Value

[_Double-quoted Value_]: #double-quoted-value

```abnf
double-quoted-value = DQUOTE *(reference / newline / double-quoted-char) DQUOTE
double-quoted-char  = bare-char / WSP / "'"
```

#### Single-quoted Value

[_Single-quoted Value_]: #single-quoted-value

```abnf
single-quoted-value = "'" *(newline / single-quoted-char) "'"
single-quoted-char  = bare-char / WSP / DQUOTE / "$"
```

#### Variable expansion

[_Variable expansion_]: #variable-expansion

In a [_Bare Value_] or a [_Double-quoted Value_], `$NAME` and `${NAME}` both
refer to the [_Variable_] `NAME`. In a [_Single-quoted Value_], `$` is literal.

```abnf
reference = "$" (variable / "{" variable "}")
```

An unbraced reference consumes the longest valid variable name. For example,
`$HOST_PORT` refers to `HOST_PORT`, while `${HOST}_PORT` appends `_PORT` to the
value of `HOST`.

Variable names are case-sensitive. Each reference expands to the value from
the last [_Definition_] of that name earlier in the same file. Implementations
MUST NOT expand the substituted text again.

In the following example, `MESSAGE` has the value `Hello, $NAME`.

```shell
NAME=world
LITERAL='$NAME'
MESSAGE="Hello, $LITERAL"
```

For expansion, a variable is undefined if it has no preceding definition or if
its most recent definition has no assignment (`FOO`). A variable assigned the
empty string (`FOO=`) expands to the empty string.

Referencing an undefined variable results in a parse error. However,
implementations MAY choose to augment this behavior: see
[_Extensions: Undefined variables_] for an acceptable extension.

### Definition

[_Definition_]: #definition

A definition defines a [_Variable_], potentially assigning a [_Value_] to it.

The simplest definition defines a [_Value_] without any assignment:

```shell
FOO
```

All other assignments take the form `Variable=Value`, where
[_Variable_] and [_Value_] are their respective grammars and `=`
is a literal `=`.

```abnf
definition = variable ["=" value]
```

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

# MULTILINE has the value "line one\nline two\nline three"
MULTILINE="line one
line two
line three"

# LITERAL has the value "$FOO", because variables do not expand in single quotes.
LITERAL='$FOO'
```

#### Comments on definitions

A [_Definition_] may be followed by an inline [_Comment_].

An inline comment MUST be separated from the [_Definition_]'s body by at least one space.

```abnf
inline-comment = 1*SP comment
```

For example:

```shell
# value: "foo"
FOO=foo # comment

# value: "#foo"
FOO=#foo # comment

# value: "#foo#foo#"
FOO=#foo#foo# # comment
```

Inline comments cannot appear within multi-line values. For example:

```shell
# value: "line one\nline two # comment\nline three"
MULTILINE="line one
line two # comment
line three"
```

Observe that the intended inline comment is within the value.

## Extensions

### Undefined variables

[_Extensions: Undefined variables_]: #undefined-variables

During [_Variable expansion_], implementations MAY substitute the empty string
for an undefined variable instead of reporting a parse error.
