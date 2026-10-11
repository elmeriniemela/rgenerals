"""Regression checks for acceptance coverage, failure handling and demo routing."""
import contextlib
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

TOOLS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(TOOLS))
import demo
import verify
from workflow import ROOT


class WorkflowTests(unittest.TestCase):
    def test_full_plan_preserves_every_suite_and_is_always_headless(self):
        plan = verify.build_plan(verify.parse_args(['--full']))
        names = [s.name for s in plan]
        self.assertIn('fast-checks', names)
        self.assertIn('release-tests', names)
        self.assertIn('release-build', names)
        for name in verify.REFERENCES:
            self.assertIn(f'reference-{name}', names)
        self.assertFalse(any(n.startswith('local-') or n == 'scenario-viewer' for n in names))
        plan = verify.build_plan(verify.parse_args(['--full', '--profile', 'stock.json']))
        self.assertEqual(sum(s.name == 'release-build' for s in plan), 1)
        batch = next(s for s in plan if s.name == 'installed-batch')
        for name in ('installation', 'combat', 'terrain', 'model', 'animation', 'viewer', 'pathfinding'):
            self.assertIn(name, batch.command)
        self.assertEqual(batch.command.count('--suite'), 7)
        for component in (None, *verify.COMPONENTS):
            argv = ['--full'] if component is None else ['--component', component]
            if component != 'compat': argv += ['--profile', 'stock.json']
            for step in verify.build_plan(verify.parse_args(argv)):
                self.assertNotIn('--viewer', step.command)
                self.assertNotIn('--smoke-test', step.command)
                self.assertNotIn('tools/demo.py', step.command)
                self.assertNotIn('rsage-viewer', Path(step.command[0]).name)

    def test_targeted_model_plan_checks_source_and_skips_unrelated_suites(self):
        plan = verify.build_plan(verify.parse_args(['--component', 'models', '--profile', 'stock.json']))
        names = [s.name for s in plan]
        self.assertIn('reference-w3d', names)
        self.assertIn('installed-batch', names)
        batch = next(s.command for s in plan if s.name == 'installed-batch')
        self.assertIn('model', batch)
        self.assertIn('animation', batch)
        self.assertNotIn('viewer', batch)
        self.assertIn('reference-animation', names)
        self.assertNotIn('reference-terrain', names)
        self.assertNotIn('release-tests', names)
        self.assertNotIn('scenario-viewer', names)
        self.assertIn('--test', next(s.command for s in plan if s.name == 'component-tests'))
        for argv in (['--viewer'], ['--full', '--viewer'], ['--profile', 'stock.json'],
                     ['--component', 'compat', '--profile', 'stock.json'], ['--timeout', 'nan']):
            with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                verify.parse_args(argv)

    def run_plan(self, steps, timeout=10):
        base = ROOT / 'target/test-workflow'
        base.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=base) as directory:
            path = Path(directory)
            with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                code = verify.run_steps(steps, path, os.environ.copy(), timeout)
            report = json.loads((path / 'summary.json').read_text())
            logs = {p.name: p.read_text() for p in path.glob('*.log')}
            return code, report, logs

    def test_first_failure_retains_logs_and_skipped_checks_are_not_passes(self):
        steps = [verify.Step('ok', (sys.executable, '-c', 'print("evidence")')),
                 verify.Step('bad', (sys.executable, '-c', 'import sys; print("diagnostic",file=sys.stderr);sys.exit(7)')),
                 verify.Step('unreached', (sys.executable, '-c', 'raise RuntimeError("must not run")'))]
        code, report, logs = self.run_plan(steps)
        self.assertEqual(code, 1)
        self.assertFalse(report['passed'])
        self.assertEqual([s['status'] for s in report['steps']], ['passed', 'failed', 'not_run'])
        self.assertEqual(report['steps'][1]['exit_code'], 7)
        self.assertIn('diagnostic', logs['02-bad.stderr.log'])
        self.assertIn('evidence', logs['01-ok.stdout.log'])
        self.assertGreaterEqual(report['elapsed_seconds'], 0)

    def test_timeout_and_missing_program_are_recorded(self):
        code, report, _ = self.run_plan([
            verify.Step('timeout', (sys.executable, '-c', 'import time;time.sleep(30)'))], timeout=0.1)
        self.assertEqual(code, 1)
        self.assertEqual(report['steps'][0]['status'], 'timed_out')
        self.assertEqual(report['steps'][0]['exit_code'], 124)
        code, report, logs = self.run_plan([verify.Step('missing', ('/no-such-rsage-test-program',))])
        self.assertEqual(code, 1)
        self.assertEqual(report['steps'][0]['exit_code'], 127)
        self.assertTrue(logs['01-missing.stderr.log'])

    def test_success_and_interrupt_are_reported_separately(self):
        step = verify.Step('ok', (sys.executable, '-c', 'pass'))
        code, report, _ = self.run_plan([step])
        self.assertEqual(code, 0)
        self.assertTrue(report['passed'])
        with patch.object(verify.subprocess, 'Popen', side_effect=KeyboardInterrupt):
            code, report, _ = self.run_plan([step])
        self.assertEqual(code, 130)
        self.assertEqual(report['steps'][0]['status'], 'interrupted')
        self.assertFalse(report['passed'])

    def test_demo_dry_run_routes_modes_without_starting_processes(self):
        for mode, required, absent in [('combat', '--world-view', '--smoke-test'),
                                       ('model', '--model', '--paused'),
                                       ('terrain', '--map', '--model'),
                                       ('scenario', 'ranger-scheduled-duel.json', '--map')]:
            output = io.StringIO()
            with contextlib.redirect_stdout(output), patch.object(demo.subprocess, 'run') as run:
                self.assertEqual(demo.main([mode, '--dry-run']), 0)
            run.assert_not_called()
            self.assertIn(required, output.getvalue())
            self.assertNotIn(absent, output.getvalue())

    def test_demo_idle_clip_is_explicit_and_base_pose_stays_available(self):
        for mode in ('model','combat'):
            for base in (False,True):
                output=io.StringIO()
                with contextlib.redirect_stdout(output),patch.object(demo.subprocess,'run') as run:
                    self.assertEqual(demo.main([mode,'--dry-run']+(['--base-pose'] if base else [])),0)
                run.assert_not_called()
                self.assertEqual('--animation' in output.getvalue(),not base)
                self.assertEqual('--rifle-fire' in output.getvalue(), mode=='combat' and not base)
                if not base:self.assertIn('art/w3d/airngr_sta.w3d',output.getvalue())

    def test_combat_shared_clip_inspection_remains_available(self):
        output=io.StringIO()
        with contextlib.redirect_stdout(output),patch.object(demo.subprocess,'run') as run:
            self.assertEqual(demo.main(['combat','--idle-only','--dry-run']),0)
        run.assert_not_called()
        self.assertIn('--animation',output.getvalue())
        self.assertNotIn('--rifle-fire',output.getvalue())


if __name__ == '__main__':
    unittest.main()
