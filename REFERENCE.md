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

### Empty line

[_Empty line_]: #empty-line

An empty line is a line that has no contents other than whitespace.

### Comment

[_Comment_]: #comment

A comment is a a start-of-comment character (`#`) followed by any comment text.

A line containing nothing except a comment may have leading and trailing whitespace
 Any trailing whitespace is within the comment, while any leading whitespace is outside
 of it.

### Variable

[_Variable_]: #variable

A variable is the left-hand side of a [_Definition_].

A variable has the following pattern `[A-Za-z_]][A-Za-z0-9_]*`.

In other words, a variable is contains one or more alphanumeric or underscore
characters, and must start with an alphabetic or underscore character.

That means that `foo`, `FOO`, `_FOO`, and `_FOO123` are valid variables, while
`123` is not.

### Value

[_Value_]: #value

A value is the optional right-hand side of a [_Definition_].

A value takes one of four forms:

- The empty string
- A [_Bare Value_]
- A [_Double-quoted Value_]
- A [_Single-quoted Value_]

#### Bare Value

[_Bare Value_]: #bare-value

#### Double-quoted Value

[_Double-quoted Value_]: #double-quoted-value

#### Single-quoted Value

[_Single-quoted Value_]: #single-quoted-value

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

The following are illustrative, non-exhaustive examples of definitions:

```shell
# NONE has no known value
NONE

# FOO has the value of the empty string ""
FOO=

# BAR has the value "bar"
BAR=bar

# BAR_SQUARED has the value "barbar"
BAR_SQUARED="$bar$bar"

# BAR_DASH_BAR has the value "bar-bar"
BAR_DASH_BAR="$bar-$bar"

# BAR_CURLY_SQUARED has the value "barbar"
BAR_CURLY_SQUARED="${bar}${bar}"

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

By default, referencing an undefined variable within a value results in a parse error.
For example, the following is invalid because `BAR` is not defined yet, so `FOO` cannot
reference `BAR`:

```shell
FOO=foo$BAR
BAR=bar
```

However, implementations MAY choose to allow this behavior by allowing
undefined variables expand to the empty string instead.
