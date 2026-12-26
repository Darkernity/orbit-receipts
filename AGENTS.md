# Working with Orbit Receipts

Use a local Rust toolchain with the `wasm32v1-none` target, Stellar CLI 30.1.0
and a native linker. Run from the checkout root. Run Cargo commands one at a
time on shared machines.

```sh
export CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1
cargo fmt --check
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings
stellar contract build --locked
```

Only use freshly generated Stellar Testnet accounts for integration work. Keep
keys outside this checkout. Never print seed phrases or private keys. The
contract takes amounts in integer base units. Preserve the payer's authorization
on every write, the original asset and parties, and the mutual exclusion of
release and refund. Check returned records, events and balances together.
