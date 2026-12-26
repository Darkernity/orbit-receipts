# Orbit Receipts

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

**Read-only check.** To verify the deployed code, token, sample digest and
both saved receipts without generating keys, funding accounts or sending
transactions, run `python3 scripts/demo.py --verify`. This also works when
Friendbot is unavailable.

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
