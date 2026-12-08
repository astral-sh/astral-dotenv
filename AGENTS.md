- astral-dotenv is a fast, conservative envfile parser.

- The parser should be resilient to malformed and invalid inputs.

- Parser errors should be span-aware, i.e. should show where the parse failed
  in line, column terms.

- Direct runtime dependencies are limited to `memchr` and `indexmap`.

- All library and test code should be 100% safe Rust, with no use of `unsafe` whatsoever.

- All public APIs should be documented in a terse but useful manner, with appropriate cross-references.

- All library and test code should be written in idiomatic Rust. For example we should always use "parse, don't validate"
  to make invalid states unrepresentable.

- All library code should have 100% test coverage.

- Tests should be unique and valuable, i.e. not vacuous or duplicated against other tests.

- Tests whose behavior is described by the specification should be covered by dotenv-limbo testcases.

- Test behavior that can regress. Let Rust enforce ownership and trait bounds.

- Parametrized or table-driven tests should use `test_case`, and snapshot tests should use `insta`.

- Tests should use snapshots (via insta) where appropriate, instead of a bunch
  of asserts for expected state/structure. Snapshots must be inline. Do not use
  sidecar `.snap` files. Avoid assertions that duplicate snapshot expectations.

- All Rust should be written in a reader-friendly manner, meaning it should not be golfed or overly dense.
  Changes should preserve logical separations between functions and critical sections using whitespace.

- Documentation and comments should describe behavior and usage. Avoid prose
  semicolons, test and corpus counts, dated validation records, and benchmark logs.
  Prefer complete examples to API inventories in guides.
