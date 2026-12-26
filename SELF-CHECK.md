# Full Orbit self-check

The weights below are the review criteria. They do not predict a score.

| Criterion | Weight | What to check | Limits |
|---|---:|---|---|
| Working product | 30 | Run [the demo](README.md#how-to-run). Confirm three distinct hashes, a Released receipt and a provider delta of 10,000,000 stroops. Compare the two stored outcomes with [Testnet evidence](EVIDENCE.md). | Live runs depend on Testnet and Friendbot. Read-only verification skips Friendbot. |
| Innovation | 25 | Retry the same job in [the contract tests](src/test.rs). A payer-scoped ID prevents a second debit. The signed release binds the receipt to the exact output bytes. Both parties can filter the event stream. | The approval rule is off-chain. The digest identifies bytes and says nothing about quality. |
| Market fit | 25 | Follow the usage-report example from [input](examples/usage.csv) to [accepted output](examples/summary.json). The buyer can reconcile an ambiguous response. The provider can distinguish a funded job from a paid or cancelled job. | This is a worked example with sample data. No external customers, adoption figures or model service are claimed. |
| Code quality | 20 | Run the [local checks](AGENTS.md#local-development). Inspect the shared settlement path, typed events and errors, exact deltas, state rollback, TTL renewal, and locked dependencies. | Tested on Linux with a single native asset deployment. No independent production audit. |

## Reproducible checks

- `cargo test --locked -j 1` exercises 22 contract tests. They cover authorization
  trees, missing or wrong authorizations, both settlement paths, replay, interleaved jobs,
  zero and negative amounts, failed transfers and receipt persistence.
- `python3 -m unittest discover -s scripts -p 'test_*.py'` exercises five offline
  demo tests, including a changed amount and an underpayment of one stroop.
- `python3 scripts/demo.py --verify` checks the live Wasm hash, native token,
  sample file and both complete records. For historical transaction success,
  open the transaction links in [EVIDENCE.md](EVIDENCE.md#transactions).
