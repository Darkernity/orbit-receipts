# Orbit Receipts

An agent pays for one job on Stellar Testnet. A service provider can look up the
deposit, the payer's release or refund, and the SHA-256 of the output the payer
accepted. The contract keys each receipt by payer and job ID, so retrying an
existing ID cannot debit the payer again.

## How to run

Local contract tests require Rust, Cargo and a native linker. To build the
contract, add the Wasm target and install Stellar CLI 30.1.0.

```sh
rustup target add wasm32v1-none
cargo test --locked -j 1
CARGO_BUILD_JOBS=1 stellar contract build --locked
```

The live demo and evidence are pending deployment. This is a Testnet prototype.
The payer may refund before release. The service provider relies on the payer's
approval. No oracle judges the output, and all job metadata is public.
