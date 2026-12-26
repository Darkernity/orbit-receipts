# Testnet evidence

On 26 December 2026, the payer accepted the report for `usage_0042` and cancelled
`usage_0043`. The provider received exactly **1.0000000 test XLM**. The second
deposit went back to the payer. The escrow ended this run with **0 stroops**.

| Network and public identifiers | Value |
|---|---|
| Network | Stellar Testnet, protocol 30 |
| [Receipt book](https://lab.stellar.org/r/testnet/contract/CBBIDHUDXNAYPDC43BBL2LLQZ2VY5QOZYMKUNWWJGGTGPYKC6MF6Q6BY) | `CBBIDHUDXNAYPDC43BBL2LLQZ2VY5QOZYMKUNWWJGGTGPYKC6MF6Q6BY` |
| Native XLM token | `CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC` |
| Payer | `GB6YA2XIQKO7QJCK7XUFVNQNY5XZCLWN66V3VWX5X47G5C24CKK6JTHH` |
| Provider | `GCBJ7CVES7UFELSJTPAHXITCVIYGCJTRMNM3G4BTMFRLUSFBDKPIATVV` |
| Wasm SHA-256 | `b8ca02e7f1eef13b98b25df3dfb74ad4813323760fa71a874f3db0c03ae18d9d` |

## Transactions

All seven transactions returned `SUCCESS` from Stellar RPC. The Horizon links
open the transaction JSON, including `successful`, `source_account` and `ledger`.
The first three calls after deployment use `usage_0042`. The last two use `usage_0043`.

| Step | UTC | Ledger | Transaction hash on Testnet |
|---|---|---:|---|
| Upload Wasm | 13:43:50 | 6453794 | [`3ca5aa17a354cb2aa67e27c9c9dd15c542e73bfdab30a1eb3dc4c7032f8b50e4`](https://stellar.expert/explorer/testnet/tx/3ca5aa17a354cb2aa67e27c9c9dd15c542e73bfdab30a1eb3dc4c7032f8b50e4) · [Horizon](https://horizon-testnet.stellar.org/transactions/3ca5aa17a354cb2aa67e27c9c9dd15c542e73bfdab30a1eb3dc4c7032f8b50e4) |
| Deploy with native XLM | 13:43:55 | 6453795 | [`839edec405f2215d216f7b0e498419b7b5d1b70e28899fe733adb8c4b20f52fa`](https://stellar.expert/explorer/testnet/tx/839edec405f2215d216f7b0e498419b7b5d1b70e28899fe733adb8c4b20f52fa) · [Horizon](https://horizon-testnet.stellar.org/transactions/839edec405f2215d216f7b0e498419b7b5d1b70e28899fe733adb8c4b20f52fa) |
| `create_payment` · 1 XLM | 13:44:35 | 6453803 | [`64e49a5105c8ec0d23c040f086acdf6cb860003c10b3069c5e4459a9fed88a3a`](https://stellar.expert/explorer/testnet/tx/64e49a5105c8ec0d23c040f086acdf6cb860003c10b3069c5e4459a9fed88a3a) · [Horizon](https://horizon-testnet.stellar.org/transactions/64e49a5105c8ec0d23c040f086acdf6cb860003c10b3069c5e4459a9fed88a3a) |
| `release` · 1 XLM | 13:44:50 | 6453806 | [`62d8f7682bfdf08e284783bee35218364f36439be5ec02da5d04be1441762663`](https://stellar.expert/explorer/testnet/tx/62d8f7682bfdf08e284783bee35218364f36439be5ec02da5d04be1441762663) · [Horizon](https://horizon-testnet.stellar.org/transactions/62d8f7682bfdf08e284783bee35218364f36439be5ec02da5d04be1441762663) |
| `get_record` · submitted | 13:45:00 | 6453808 | [`7b81e028c8ea7e83ee9d56c627c640677ffc2ebf26c3b7ffd6ac3108bee55433`](https://stellar.expert/explorer/testnet/tx/7b81e028c8ea7e83ee9d56c627c640677ffc2ebf26c3b7ffd6ac3108bee55433) · [Horizon](https://horizon-testnet.stellar.org/transactions/7b81e028c8ea7e83ee9d56c627c640677ffc2ebf26c3b7ffd6ac3108bee55433) |
| `create_payment` · 0.25 XLM | 13:45:15 | 6453811 | [`d3dcd89f4285bf19b3e7a08879a2a423325e66a6488fb7f3c2b9b23632c04bcf`](https://stellar.expert/explorer/testnet/tx/d3dcd89f4285bf19b3e7a08879a2a423325e66a6488fb7f3c2b9b23632c04bcf) · [Horizon](https://horizon-testnet.stellar.org/transactions/d3dcd89f4285bf19b3e7a08879a2a423325e66a6488fb7f3c2b9b23632c04bcf) |
| `refund` · 0.25 XLM | 13:45:30 | 6453814 | [`177e24766dd4c7f7cc9da86b005c8940d0eec4f8b3dfbbe1b6992b4e98fe9327`](https://stellar.expert/explorer/testnet/tx/177e24766dd4c7f7cc9da86b005c8940d0eec4f8b3dfbbe1b6992b4e98fe9327) · [Horizon](https://horizon-testnet.stellar.org/transactions/177e24766dd4c7f7cc9da86b005c8940d0eec4f8b3dfbbe1b6992b4e98fe9327) |

The submitted `get_record` used `--send=yes`. It cost 3,258 test stroops and
returned the same record as `release`, with no contract writes or token transfer.
Subsequent checks below use simulation and create no transactions.

## Check the receipts

Run `python3 scripts/demo.py --verify` to check the Wasm, token and records in one step.
For a direct CLI check with Stellar CLI 30.1.0, use the public payer address
as the simulation source. No private key or funded account of your own is needed.

```sh
BOOK=CBBIDHUDXNAYPDC43BBL2LLQZ2VY5QOZYMKUNWWJGGTGPYKC6MF6Q6BY
PAYER=GB6YA2XIQKO7QJCK7XUFVNQNY5XZCLWN66V3VWX5X47G5C24CKK6JTHH
for JOB in usage_0042 usage_0043; do
  stellar contract invoke --network testnet --send=no --source "$PAYER" --id "$BOOK" -- get_record --payer "$PAYER" --job-id "$JOB"
done
```

| Job | Amount in stroops | Created → settled ledger | Expected state | Artifact |
|---|---:|---|---|---|
| `usage_0042` | 10,000,000 | 6453803 → 6453806 | Released | SHA-256 below |
| `usage_0043` | 2,500,000 | 6453811 → 6453814 | Refunded | `null` |

The [sample report](examples/summary.json) has SHA-256
`a7bd04a741c6151dd1620c63b4b51b2b7af9314f8ed2ccf65d4b5ea419fab1ba`, including its final LF.
The [machine-readable capture](evidence/testnet.json) includes both records,
fees, ledgers, timestamps and the event IDs for each transfer and receipt.

## Reconcile the run

The uploaded Wasm and the bytes fetched by contract ID matched the local build.
For every payment or settlement, the native token's `transfer` event matched
the sender, destination and amount. The book's event data matched the stored
record and the return value, including the job ID, ledger and status.

| After step | Payer (test XLM) | Escrow (test XLM) | Provider (test XLM) |
|---|---:|---:|---:|
| Deploy with native XLM | 9991.4500540 | 0.0000000 | 10000.0000000 |
| Deposit 1 XLM | 9990.3664548 | 1.0000000 | 10000.0000000 |
| Release 1 XLM | 9990.3604924 | 0.0000000 | 10001.0000000 |
| Submit a read | 9990.3601666 | 0.0000000 | 10001.0000000 |
| Deposit 0.25 XLM | 9990.0374851 | 0.2500000 | 10001.0000000 |
| Refund 0.25 XLM | 9990.2859064 | 0.0000000 | 10001.0000000 |

Both accounts started with 10,000 test XLM from Friendbot. The payer covered
all seven fees, including deployment and storage rent, totaling 8.7140936 test
XLM. The provider paid no transaction fees.

[Stellar RPC keeps a bounded transaction history](https://developers.stellar.org/docs/data/apis/rpc/api-reference/methods/getTransaction).
Horizon and the contract getter can remain available beyond that window.
[Testnet resets](https://developers.stellar.org/docs/networks) clear accounts, code,
records and history. The JSON file preserves what was observed during this run.
