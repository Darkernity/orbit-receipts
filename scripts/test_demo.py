"""Offline checks for the CLI boundary. No keys, network or Rust build needed."""
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import Mock, patch

import demo


class DemoTests(unittest.TestCase):
    def setUp(self):
        self.proof = json.loads((demo.ROOT / "evidence/testnet.json").read_text())
        self.receipt = self.proof["records"][0]
        self.digest = self.receipt["artifact_hash"]

    def test_report_hash_covers_the_exact_file_including_newline(self):
        folder = demo.ROOT / "examples"
        raw = (folder / "summary.json").read_bytes()
        self.assertEqual(demo.check_report(folder), self.digest)
        self.assertEqual(hashlib.sha256(raw).hexdigest(), self.digest)
        self.assertNotEqual(hashlib.sha256(raw.rstrip()).hexdigest(), self.digest)

    def test_rejects_wrong_total_before_calling_stellar(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            (folder / "usage.csv").write_text("input_tokens,output_tokens\n20,3\n")
            for wrong in (4, 3.0, True):
                report = {"requests": 1, "input_tokens": 20, "output_tokens": wrong}
                (folder / "summary.json").write_text(json.dumps(report))
                with self.assertRaisesRegex(RuntimeError, "Approval withheld"):
                    demo.check_report(folder)

    def test_verify_rejects_a_conflicting_record_even_with_correct_status(self):
        net = Mock()
        net.invoke.side_effect = [demo.NATIVE, dict(self.receipt, amount="9999999")]
        with self.assertRaisesRegex(RuntimeError, "Stored receipt differs"):
            demo.verify(net, self.proof, self.digest)
        net.account.assert_not_called()

    @patch("demo.note")
    def test_provider_must_receive_every_stroop(self, _note):
        net = Mock()
        net.account.side_effect = [self.receipt["payer"], self.receipt["payee"]]
        pending = dict(self.receipt, status="Pending", settled_ledger=None, artifact_hash=None)
        net.invoke.side_effect = [demo.NATIVE, "100", pending, self.receipt,
                                  self.receipt, str(100 + demo.PRICE - 1)]
        with self.assertRaisesRegex(RuntimeError, "Provider balance change"):
            demo.pay(net, self.proof["contract"], self.digest)

    @patch("demo.shutil.which", return_value="/example/stellar")
    @patch("demo.subprocess.run")
    def test_key_failure_never_echoes_cli_diagnostics_or_inherits_account(self, run, _which):
        run.return_value = subprocess.CompletedProcess([], 1, "private-output", "private-error")
        with tempfile.TemporaryDirectory() as tmp:
            net = demo.Testnet(Path(tmp))
            with self.assertRaisesRegex(RuntimeError, "account setup") as error:
                net.account("payer")
            self.assertNotIn("private-", str(error.exception))
            command = run.call_args.args[0]
            self.assertEqual(command[command.index("--network") + 1], "testnet")
            self.assertNotIn("STELLAR_ACCOUNT", run.call_args.kwargs["env"])
            self.assertEqual(run.call_args.kwargs["cwd"], Path(tmp))


if __name__ == "__main__":
    unittest.main()
