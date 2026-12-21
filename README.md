# astral-dotenv

astral-dotenv is a high-performance, conservative "dotenv" (i.e. "envfile" or  `.env`) parser.

## What's a dotenv?

"dotenv" refers to a family of un(-der)specified formats that are widely used during application
development. For example, it's common for development teams to have `.env` or `dev.env` or similar
file that contains one or more environment variables that the application expects as runtime state.

A typical dotenv file resembles POSIX sh syntax, and has one or more lines that look like this:

```shell
FOO=bar
```

These lines set the variable on the left-hand side (`FOO`) to the value on the right hand side (`bar`).

See [REFERENCE.md] for a full grammar reference, including some permissive extensions for common
dotenv file variants.

[REFERENCE.md]: ./REFERENCE.md

See [dotenv-limbo](./dotenv-limbo/) to test a parser against this grammar
or compare its results with other implementations.

## Usage

Unlike some dotenv parsers, astral-dotenv does not provide a "one-shot" API for setting
the current process's environment based on the input. Users must explicitly do this
(see [caveats](#caveats)) _or_ explicitly spawn a child process with the new environment.

```rust
use astral_dotenv::{Env, ParseOptions, Value, parse};

fn main() -> Result<(), astral_dotenv::ParseError> {
    let data = "HOST=localhost\nURL=https://$HOST\nTOKEN\nEMPTY=\n";
    let env = parse(data, &Env::default(), ParseOptions::default())?;

    for (var, value) in &env {
        match value {
            Value::Assigned(value) => println!("{var}={value}"),
            Value::Unassigned => println!("{var}"),
        }
    }

    Ok(())
}
```

See the API documentation for more usage examples, including non-default
policy settings that can control the parser.

### Caveats

astral-dotenv never modifies the current process's environment, because doing so is [unsafe]
on many platforms. Users are **strongly encouraged** to avoid doing so in their own code as well.

[unsafe]: https://doc.rust-lang.org/std/env/fn.set_var.html#safety

<div align="center">
  <a target="_blank" href="https://astral.sh" style="background:none">
    <img src="https://raw.githubusercontent.com/astral-sh/uv/main/assets/svg/Astral.svg" alt="Made by Astral">
  </a>
</div>
