#!/usr/bin/env python3
"""Run an agent payment on Stellar Testnet or verify the published receipts."""
import argparse
import csv
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
WASM = ROOT / "target/wasm32v1-none/release/orbit_receipts.wasm"
NATIVE = "CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC"
PRICE = 10_000_000
JOB = "usage_0042"
MEMO = "Aggregate input and output tokens for batch 42"


def note(message):
    print(message, file=sys.stderr, flush=True)


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def check_report(folder):
    """The payer's local acceptance rule. Hash the exact bytes it approved."""
    with (folder / "usage.csv").open(encoding="utf-8", newline="") as source:
        rows = list(csv.DictReader(source))
    expected = {"requests": len(rows)}
    for field in ("input_tokens", "output_tokens"):
        expected[field] = sum(int(row[field]) for row in rows)
    data = (folder / "summary.json").read_bytes()
    report = json.loads(data)
    require(rows and report == expected and all(type(n) is int for n in report.values()),
            "The report does not match usage.csv. Approval withheld.")
    return hashlib.sha256(data).hexdigest()


class Testnet:
    """Run the CLI with an empty home. Never import the user's CLI identities."""

    def __init__(self, home):
        self.home = home
        self.bin = shutil.which("stellar")
        require(self.bin, "Install Stellar CLI 30.1.0 and put stellar on PATH.")
        config = home / "stellar"
        config.mkdir(mode=0o700)
        (config / "config.toml").write_text("[settings]\ndotenv_parent_resolution = false\n")
        self.env = {"HOME": str(home), "XDG_CONFIG_HOME": str(home),
                    "PATH": os.environ["PATH"], "NO_COLOR": "1"}
        self.hashes = {}

    def cli(self, *args, send=None):
        cmd = [self.bin, "--config-dir", self.home / "stellar", "--no-cache", *args]
        result = subprocess.run(cmd, cwd=self.home, env=self.env, capture_output=True,
                                encoding="utf-8", timeout=120)
        # Never echo key command output or raw diagnostics, even on failure.
        hashes = re.findall(r"/testnet/tx/([a-f0-9]{64})\b", result.stderr)
        if result.returncode:
            if args[0] == "keys":
                raise RuntimeError("Testnet account setup failed. Check Friendbot availability.")
            signing = re.findall(r"Signing transaction: ([a-f0-9]{64})", result.stderr)
            hint = f" Check tx {signing[-1]} before retrying." if signing else ""
            raise RuntimeError(f"Stellar {send or args[1]} failed on Testnet.{hint}")
        if send:
            require(hashes, f"Could not identify the {send} transaction. Check Testnet history.")
            self.hashes[send] = hashes[-1]
            note(f"  {send}  https://stellar.expert/explorer/testnet/tx/{hashes[-1]}")
        return result.stdout.strip()

    def account(self, role):
        self.cli("keys", "generate", "--network", "testnet", "--as-secret", "--fund", role)
        address = self.cli("keys", "public-key", role)
        require(re.fullmatch(r"G[A-Z2-7]{55}", address), "Expected a public account address.")
        note(f"  {role}  {address}")
        return address

    def invoke(self, contract, source, method, *args, send=False):
        raw = self.cli("contract", "invoke", "--network", "testnet", "--id", contract,
                       "--source", source, "--send=yes" if send else "--send=no",
                       "--", method, *args, send=method if send else None)
        return json.loads(raw)

    def check_code(self, book, digest):
        path = self.home / "book.wasm"
        self.cli("contract", "fetch", "--network", "testnet", "--id", book, "-o", path)
        require(hashlib.sha256(path.read_bytes()).hexdigest() == digest, "Wasm hash mismatch.")


def verify(net, proof, digest):
    book = proof["contract"]
    released, refunded = proof["records"]
    require(released["artifact_hash"] == digest and released["status"] == "Released"
            and refunded["status"] == "Refunded", "Unexpected saved receipts or report hash.")
    require(net.invoke(book, released["payer"], "token") == NATIVE, "Wrong asset.")
    for record in (released, refunded):
        owner = record["payer"]
        live = net.invoke(book, owner, "get_record", "--payer", owner, "--job-id", record["job_id"])
        require(live == record, f"Stored receipt differs for {record['job_id']}.")
        note(f"  {record['job_id']}  {record['status']}  matched all fields")
    return {"contract": book, "records": proof["records"], "verified": True}


def pay(net, book, digest):
    note("Funding two disposable Testnet accounts with Friendbot")
    payer, payee = net.account("payer"), net.account("provider")
    if not book:
        book = net.cli("contract", "deploy", "--network", "testnet", "--source", "payer",
                       "--wasm", WASM, "--", "--token", NATIVE, send="deploy")
        net.check_code(book, hashlib.sha256(WASM.read_bytes()).hexdigest())
    note(f"Receipt book  {book}")
    require(net.invoke(book, payer, "token") == NATIVE, "Expected Testnet XLM.")
    before = int(net.invoke(NATIVE, payer, "balance", "--id", payee))
    key = ("--payer", payer, "--job-id", JOB)
    note("1/3  Deposit 1.0000000 test XLM (10000000 stroops)")
    pending = net.invoke(book, "payer", "create_payment", *key, "--payee", payee,
                         "--amount", str(PRICE), "--memo", MEMO, send=True)
    expected = dict(payer=payer, payee=payee, job_id=JOB, amount=str(PRICE), token=NATIVE,
                    memo=MEMO, status="Pending", artifact_hash=None, settled_ledger=None,
                    created_ledger=pending["created_ledger"])
    require(pending == expected, "Deposit terms differ. Approval withheld.")
    require(check_report(ROOT / "examples") == digest, "Report changed. Approval withheld.")
    note(f"2/3  Release against verified report  {digest}")
    released = net.invoke(book, "payer", "release", *key, "--artifact-hash", digest, send=True)
    note("3/3  Submit get_record and compare the returned receipt and provider balance")
    receipt = net.invoke(book, "payer", "get_record", *key, send=True)
    expected.update(status="Released", artifact_hash=digest, settled_ledger=released["settled_ledger"])
    require(receipt == released == expected and receipt["settled_ledger"] >= pending["created_ledger"],
            "Receipt does not match the approval.")
    after = int(net.invoke(NATIVE, payer, "balance", "--id", payee))
    require(after - before == PRICE, "Provider balance change differs from the payment.")
    note("Verified  Released · provider +1.0000000 test XLM · report SHA-256 matched")
    return {"contract": book, "transactions": net.hashes, "receipt": receipt,
            "provider_delta_stroops": str(after - before)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--verify", action="store_true", help="read existing receipts without signing")
    mode.add_argument("--deploy", action="store_true", help="deploy the local release Wasm first")
    args = parser.parse_args()
    os.umask(0o077)
    digest = check_report(ROOT / "examples")
    with tempfile.TemporaryDirectory(prefix="orbit-", dir=os.getenv("TMPDIR")) as temp:
        net = Testnet(Path(temp).resolve())
        if args.deploy:
            require(WASM.is_file(), "Run stellar contract build --locked first.")
            result = pay(net, None, digest)
        else:
            proof = json.loads((ROOT / "evidence/testnet.json").read_text())
            require(proof["network"] == "testnet" and proof["token"] == NATIVE, "Wrong network or asset.")
            net.check_code(proof["contract"], proof["wasm_sha256"])
            note("Testnet contract code matches the published Wasm hash")
            result = verify(net, proof, digest) if args.verify else pay(net, proof["contract"], digest)
        print(json.dumps({"network": "testnet", **result}, indent=2))


if __name__ == "__main__":
    try:
        main()
    except subprocess.TimeoutExpired:
        sys.exit("Stellar CLI timed out. Check the payer's Testnet history before retrying.")
    except (OSError, ValueError, KeyError, TypeError, RuntimeError) as exc:
        sys.exit(f"Demo stopped. {exc}")
