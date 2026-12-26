# Running and integrating Orbit Receipts

Work from the repository root. All network examples use **Stellar Testnet**.
The demo creates its own accounts. Never supply a secret key, seed phrase,
personal wallet or mainnet account.

## Setup and commands

Install Python 3.10+ and the [official Stellar CLI 30.1.0 release](https://github.com/stellar/stellar-cli/releases/tag/v30.1.0)
for your OS and architecture. Put the extracted `stellar` executable on PATH.
Check with `stellar --version` and `python3 --version`.

| Goal | Command | Network effect |
|---|---|---|
| Run the published demo | `python3 scripts/demo.py` | Funds two new accounts and sends three invocations. |
| Verify existing evidence | `python3 scripts/demo.py --verify` | Fetches the Wasm and simulates reads with public addresses. No funding or signing. |
| Run your own build | `python3 scripts/demo.py --deploy` | Funds new accounts, deploys the local Wasm to Testnet and runs the demo. |
| Save JSON output | `python3 scripts/demo.py > receipt.json` | Runs the live demo once. Progress and transaction links stay on stderr. |

There are no required project environment variables. The demo uses a private
temporary directory under `TMPDIR` when set, otherwise the OS temp directory.
It gives the CLI its own home, config directory and working directory, ignores
ambient `STELLAR_*` settings, and deletes the temporary identities on exit.
Use a writable private temp directory outside the checkout. A fresh run has a
new payer. Never use these disposable keys to hold assets.

The live modes require internet access to Stellar Testnet and Friendbot.
If funding fails, try the read-only check. If a transaction times out, first
look up the printed payer and transaction hash on Testnet. Each new demo run
creates a different job key. A stopped run can leave a pending Testnet deposit
whose temporary identity has been removed.

## Contract calls

One deployment binds one trusted token at construction. This deployment uses
the native XLM Stellar Asset Contract. The following arguments exclude `Env`.
Every successful payment call returns the full record.

| Method | Arguments in order | Rule |
|---|---|---|
| `create_payment` | `payer: Address`, `job_id: Symbol`, `payee: Address`, `amount: i128`, `memo: String` | Payer signs all terms and the token transfer. |
| `release` | `payer: Address`, `job_id: Symbol`, `artifact_hash: BytesN<32>` | Stored payer approves the exact digest while pending. |
| `refund` | `payer: Address`, `job_id: Symbol` | Stored payer cancels while pending. |
| `get_record` | `payer: Address`, `job_id: Symbol` | Public. An unknown key returns `null`. |
| `token` | None | Public. Returns the bound token address. |

- Choose one stable `job_id` per payer and logical job, matching
  `[A-Za-z0-9_]{1,32}`. The memo can be empty or up to 128 bytes. Both fields
  are public. The payer, payee and book must be distinct.
- Use integer base units. One native XLM equals 10,000,000 stroops. The CLI
  represents the `i128` amount as a decimal string in JSON. Do not use floats.
- Hash the original output bytes with SHA-256, including any final newline.
  Pass the 64 hex digits as `--artifact-hash`. The contract checks the signature,
  state and nonzero digest. The payer verifies the file off-chain.
- The event topics are `[action, payer, payee, job_id]`, where `action` is
  `deposited`, `released` or `refunded`. The data is the full record. Subscribe
  using the book's contract ID to distinguish receipts from token transfers.
- For a lost response, query the **same** payer and job ID. Compare the payee,
  token, amount and memo before trusting an existing receipt. Reconcile a
  transaction of unknown status before retrying. A duplicate never overwrites
  an existing record. The two terminal states exclude any further settlement.

[The public read commands](EVIDENCE.md#check-the-receipts) need no signing key.
Replace the public payer and job ID there to inspect a new demo run.
`--send=no` runs a simulation. The live demo deliberately uses `--send=yes`
for its final lookup to give the reviewer a transaction hash.

## Errors and storage

| Contract code | Meaning |
|---|---|
| 1 / 2 | Amount is not positive, or the parties are invalid. |
| 3 / 4 | Empty job ID, or memo exceeds 128 bytes. |
| 5 / 6 | Job already exists, or settlement targeted a missing job. |
| 7 / 8 | Job already settled, or the submitted digest is all zeroes. |
| 9 / 10 | Transfer changed balances by the wrong amount, or constructor received an invalid token address. |

Soroban also reports authorization failures and errors from the token contract.
The constructor checks for a deployed executable. Its operator must still choose
a trustworthy token implementing the transfer and balance interface. The demo
checks the bound token address before depositing.

Each record has its own persistent key. Writes request up to 1,500,000 ledgers
of lifetime for the book and the affected record when less than half remains,
subject to the network limit. Reads do not renew storage. Allow for archival
and Testnet resets when retaining evidence.

## Local development

Install [Rust with rustup and the Wasm target](https://developers.stellar.org/docs/build/smart-contracts/getting-started/setup)
and a native linker such as GCC with libc development files on Linux. Use Rust
1.91 or newer for SDK 30.1.0. Rust 1.100.1 and CLI 30.1.0 produced the published
Wasm. Keep `Cargo.lock` in version control. Run builds serially on shared hosts.

```sh
rustup target add wasm32v1-none
rustup component add rustfmt clippy
export CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1
cargo fmt --check
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings
python3 -m unittest discover -s scripts -p 'test_*.py'
stellar contract build --locked
```

The release artifact is `target/wasm32v1-none/release/orbit_receipts.wasm`.
Compare its SHA-256 with [EVIDENCE.md](EVIDENCE.md) when using the same tools.
The Rust tests use Soroban testutils and a test Stellar Asset Contract. The
Python tests use local files and mocks. Run a live demo separately to exercise
real signing and settlement. Keep private configuration and generated files
out of Git.
