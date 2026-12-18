# promql-parser 0.11.2, patched

The `PromQL` parser the metrics store's queries are read with: GreptimeTeam's
[promql-parser](https://github.com/GreptimeTeam/promql-parser) 0.11.2, as published on
crates.io (upstream commit `40862d0f8ae79ba9b02bbabc87fe66f711d2a9f3`), under its
Apache-2.0 licence in `LICENSE`. The workspace's `Cargo.toml` and `fuzz/Cargo.toml` take it
in place of the published crate through `[patch.crates-io]`.

## What differs from the published crate

1. `cfgrammar`, `lrlex` and `lrpar` are on 0.15 in place of 0.14.2, in `[dependencies]` and
   `[build-dependencies]`. 0.15 serialises the generated grammar with `wincode`, so
   `bincode` (RUSTSEC-2025-0141) is not in the graph. `build.rs` and the grammar are
   unchanged.
2. `chrono` (RUSTSEC-2026-0543) is not a dependency. Its one use outside the tests,
   `EvalStmt`'s `Display` in `src/parser/ast.rs`, writes its times with `jiff` in the form
   `chrono`'s `to_rfc3339` wrote them: UTC as `+00:00`, and 0, 3, 6 or 9 fractional digits,
   the fewest that hold the time.
3. The crate's tests, examples and their manifest entries are left out: the inline
   `#[cfg(test)] mod tests` of each file, `tests/` and `examples/`. With them, three files
   are longer than the line cap allows.
4. So `src/parser/ast.rs` is within the line cap, two runs of it are moved unchanged into
   child modules and taken back into `ast` by `use`: from `VectorSelector` to the end of
   `impl Prettier for Expr` into `src/parser/ast/expr.rs`, and the `check_ast` functions into
   `src/parser/ast/check.rs`.

The published crate's own suite (128 unit, 2 integration and 5 doc tests) passes on it
with changes 1, 2 and 4 applied.

## Taking a newer release

Unpack the release, apply the four changes again, and run its suite before its tests are
left out.
