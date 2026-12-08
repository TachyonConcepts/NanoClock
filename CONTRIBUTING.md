# Contributing

Short version: make it faster without making it wrong.

## Making it faster

1. Run `cargo bench --bench speed` on main and keep the numbers.
2. Change things.
3. Run `cargo test`. The tests walk four million consecutive days and two
   million random timestamps against a second, independent algorithm, so a
   constant that is off by one will not go unnoticed.
4. Run `cargo bench --bench speed` again. Put both sets of numbers in the PR,
   with your CPU.

Criterion is noisy on laptops and in VMs. Anything under about 3% is weather.

## Adding a contender

Found a crate that does the same job? Add a `<name>_fields` and/or
`<name>_http` function to `benches/speed/contenders.rs`, add it to the
benchmark in `benches/speed/main.rs`, and to `tests/contenders.rs`, which
checks that everybody computes the same thing. If it wins, it goes into the
README table and I have homework.

## Before sending a PR

```sh
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```

CI runs these on Linux (x86_64, ARM and 32-bit), macOS and Windows, builds
for wasm and with Rust 1.85, and checks the public API against the last
release for breaking changes.

## License

Unless you say otherwise, anything you contribute is licensed as
MIT OR Apache-2.0, like the rest of the crate.
