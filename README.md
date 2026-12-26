# Orbit Receipts

**x402 moves the money. Orbit Receipts proves what was bought.**

![tests: 22+5 passing](https://img.shields.io/badge/tests-22%2B5%20passing-238636)
![Stellar: Testnet](https://img.shields.io/badge/Stellar-Testnet-2563eb)
![Soroban SDK: 30.1.0](https://img.shields.io/badge/Soroban%20SDK-30.1.0-7655ce)
[![license: MIT](https://img.shields.io/badge/license-MIT-535d6c)](LICENSE)

## For Judges: verify in 60 seconds

1. **[Open the read-only demo](https://darkernity.github.io/orbit-receipts/).**
   Compare `usage_0042` (Released, 1 XLM) with `usage_0043` (Refunded, 0.25 XLM).
   Only the released receipt has a file digest.
2. **Run the [Receipt Drill](#receipt-drill).** With Python 3.10+ and
   [Stellar CLI 30.1.0](https://github.com/stellar/stellar-cli/releases/tag/v30.1.0)
   on your PATH, run this from the repository root. Look for two
   `matched all fields` lines and `"verified": true`. No wallet or signing required.

   ```sh
   python3 scripts/demo.py --verify
   ```

3. **[Match the transaction hashes in EVIDENCE.md](EVIDENCE.md#transactions).**
   Open the Horizon links for each deposit and settlement. Compare the returned
   `hash` and `ledger` with the table and check that `successful` is `true`.

![Receipt Drill terminal recording](assets/demo-verify.gif)

## How it works

**A receipt book for agent payments on Stellar Testnet.** A buyer locks XLM
for a job, checks the delivered file and signs a release that includes the
file's SHA-256. A provider can see what was funded, what was paid and which
bytes the buyer accepted. If the buyer cancels, the refund stays on the record.

Imagine a billing agent asking a service to summarize API usage. Its worker
loses the response to a payment request. With the same payer and job ID, it can
look up the receipt before retrying. A second deposit with that key fails,
even if the first job has already settled.

[Inspect the live contract](https://lab.stellar.org/r/testnet/contract/CBBIDHUDXNAYPDC43BBL2LLQZ2VY5QOZYMKUNWWJGGTGPYKC6MF6Q6BY)
· [Check seven transactions and both outcomes](EVIDENCE.md)
· [Read the captured records](evidence/testnet.json)

```mermaid
flowchart LR
    P[Payer] --> C[create_payment] --> E[Contract escrow]
    E -->|Payer signs| R["release(artifact_hash)"] --> B[Payee]
    E -->|Payer signs| F[refund] --> P
    A[Anyone] -.-> G["get_record(payer, job_id)"]
    G -. public read .-> D[Stored receipt or null]
```

## What a receipt proves

| Operation | Authorization | Result |
|---|---|---|
| `create_payment` | Payer | Locks the amount and fixes the payee, job ID and public memo. |
| `release` | Same payer | Transfers the full amount to the recorded payee and records the approved digest. |
| `refund` | Same payer | Returns a pending deposit to the payer. |
| `get_record` | Public | Returns the stored receipt or `null` for an unknown key. |
| `token` | Public | Returns the token fixed at deployment. |

Each successful transfer emits an indexed receipt with the action, payer, payee
and job ID as topics. The event data equals the stored record. Both `Released`
and `Refunded` are final. See [AGENTS.md](AGENTS.md) for arguments, retry rules,
error codes and setup.

## Verified on Testnet

On 26 December 2026, [all seven transactions](EVIDENCE.md#transactions)
succeeded. The provider received 1 XLM for the [usage report](examples/summary.json).
The payer recovered the second deposit in full.

| Job | Test XLM | Created ledger | Settled ledger | Outcome |
|---|---:|---:|---:|---|
| `usage_0042` | 1 | 6453803 | 6453806 | Released |
| `usage_0043` | 0.25 | 6453811 | 6453814 | Refunded |

### Receipt Drill

`python3 scripts/demo.py --verify` reads the deployed Wasm, checks the native
token and sample report digest, and simulates both receipt lookups. The three
checks below can be repeated without signing.

1. **Same Wasm bytes.** The deployed Wasm matched the repository build byte
   for byte. The drill checks the deployed SHA-256 against the build hash
   in [testnet.json](evidence/testnet.json). Use `cmp` below to check a local build.
2. **Both receipts match.** The drill compares every field returned by
   `get_record` with the two saved records, including the released SHA-256
   and the refunded `null` digest.
3. **Zero escrow.** The [closing balance](EVIDENCE.md#reconcile-the-run) was
   **0 stroops**. The separate balance read below checks the current total,
   which can change if another job is pending.

<details>
<summary>Repeat the byte comparison and escrow balance read</summary>

For the first command, [build the Wasm](#build-and-test) with the recorded
toolchain. A match prints `Identical Wasm`. The balance read needs no local
build and should print `"0"` when the escrow is empty.

```sh
BOOK=CBBIDHUDXNAYPDC43BBL2LLQZ2VY5QOZYMKUNWWJGGTGPYKC6MF6Q6BY
TOKEN=CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC
PAYER=GB6YA2XIQKO7QJCK7XUFVNQNY5XZCLWN66V3VWX5X47G5C24CKK6JTHH

stellar contract fetch --network testnet --id "$BOOK" |
  cmp - target/wasm32v1-none/release/orbit_receipts.wasm && echo "Identical Wasm"

stellar contract invoke --network testnet --send=no --source "$PAYER" \
  --id "$TOKEN" -- balance --id "$BOOK"
```

</details>

## How to run

Install [Stellar CLI 30.1.0](https://github.com/stellar/stellar-cli/releases/tag/v30.1.0)
as `stellar` on your PATH and have Python 3.10+ available. From the repository
root, with internet access, run one command.

```sh
python3 scripts/demo.py
```

The demo uses the deployed contract and Python's standard library. It needs
no wallet, API key, environment variables, Python packages or Rust build.

1. It checks the deployed Wasm hash, creates two temporary Testnet accounts,
   funds them through Friendbot and locks **1 test XLM** for `usage_0042`.
2. It checks the provider's [sample report](examples/summary.json) against
   [four usage rows](examples/usage.csv). The totals must be 1,520 input tokens
   and 280 output tokens. The payer signs the release with the report digest.
3. It sends `get_record` as a third transaction, checks the full receipt against
   the release and verifies that the provider gained exactly 10,000,000 stroops.

Transaction links go to stderr. Stdout is JSON with the contract ID, three
hashes, the receipt and the provider's balance change. Look for
`"status": "Released"` and `"provider_delta_stroops": "10000000"`.
Each run uses a new payer. The temporary identities are removed on exit.

**[Receipt Drill](#receipt-drill) (read-only).** To verify the deployed code,
token, sample digest and both saved receipts without generating keys, funding
accounts or sending transactions, run `python3 scripts/demo.py --verify`.
This also works when Friendbot is unavailable.

## Build and test

Use [Rust and the Stellar toolchain](https://developers.stellar.org/docs/build/smart-contracts/getting-started/setup)
with a native C linker. Tested on Linux with Rust 1.100.1, Soroban SDK 30.1.0,
Stellar CLI 30.1.0 and Python 3.13.5.

```sh
rustup target add wasm32v1-none
cargo test --locked -j 1
python3 -m unittest discover -s scripts -p 'test_*.py'
CARGO_BUILD_JOBS=1 stellar contract build --locked
```

After building, `python3 scripts/demo.py --deploy` deploys a fresh Testnet
instance and runs the same payment. This is useful after a Testnet reset.

## Trust and limits

- **The payer decides.** The payer can refund at any time before release, even
  after receiving a file. A provider should treat only `Released` as payment.
  There is no time lock, dispute resolution or on-chain check of service quality.
- **The report is a fixture.** The local arithmetic check, file digest, Testnet
  transfers and on-chain reads are real. There is no hosted agent, model call,
  x402 or MPP gateway.
- **Data is public.** Use opaque job IDs and non-sensitive memos. The contract
  stores a digest, never the delivered file. Keep the original bytes separately.
- **Testnet only.** This instance uses native test XLM. The book requires exact
  changes to both balances. Transfer-tax tokens and credit issuer redemption
  are unsupported. Records can be archived and Testnet can reset. This
  prototype has no production audit.

[Verification checklist](SELF-CHECK.md) · [MIT license](LICENSE)
