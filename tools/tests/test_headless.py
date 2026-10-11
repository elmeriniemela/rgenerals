"""Run-local baseline reuse must never skip timing/plain/benchmark execution."""
import json
import subprocess
import tempfile
import unittest
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from unittest.mock import patch

import headless
import check_batch
from workflow import ROOT


class HeadlessTests(unittest.TestCase):
    def tearDown(self):
        headless.close()

    def test_baselines_shared_but_invariance_requests_execute(self):
        calls = []
        class FakeBatch:
            def __init__(self, *_): pass
            def request(self, arguments, timeout):
                calls.append(arguments)
                return b'{"checksum":42}'
            def close(self): pass
        with patch.object(headless, 'Batch', FakeBatch):
            base = [str(ROOT/'target/release/rsage'), '--json', 'sim', 'run',
                    '--profile', 'synthetic.json', 'scenario.json']
            for extra in (['--trace'], ['--trace'], [], [], ['--timings'], ['--timings']):
                self.assertEqual(json.loads(headless.check_output(base+extra))['checksum'], 42)
            self.assertEqual(len(calls), 5)
            self.assertEqual(len(headless._batches), 1)

    def test_failed_suite_stops_batch_and_closes_hosts(self):
        with patch.object(check_batch.runpy, 'run_path', side_effect=RuntimeError('failed')) as run, \
                patch.object(headless, 'close') as close:
            with self.assertRaisesRegex(RuntimeError, 'failed'):
                check_batch.main(['--profile', 'synthetic.json', '--suite', 'combat', '--suite', 'viewer'])
            self.assertEqual(run.call_count, 1)
            close.assert_called_once()

    def test_wire_protocol_failure_timeout_and_success(self):
        base = ROOT/'target/test-headless'
        base.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=base) as directory:
            script = Path(directory)/'host'
            for source, error in [
                ('import sys,json\nfor line in sys.stdin: print(json.dumps(json.loads(line)),flush=True)', None),
                ('import sys\nsys.stdin.readline();sys.exit(7)', subprocess.CalledProcessError),
                ('import sys,time\nsys.stdin.readline();time.sleep(30)', subprocess.TimeoutExpired),
            ]:
                script.write_text('#!/usr/bin/env python3\n'+source+'\n')
                script.chmod(0o755)
                batch = headless.Batch(script, 'unused')
                try:
                    if error:
                        with self.assertRaises(error):
                            batch.request(['hello'], 0.3)
                    else:
                        for _ in range(2):
                            self.assertEqual(json.loads(batch.request(['hello'], 2)), ['hello'])
                finally:
                    batch.close()
