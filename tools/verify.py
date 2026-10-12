#!/usr/bin/env python3
"""Focused/full verification with bounded console output and persistent evidence."""
import argparse
from dataclasses import dataclass
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import shlex
import signal
import subprocess
import sys
import time
import uuid

from workflow import ROOT, cargo_environment

REFERENCES = ('generate', 'combat', 'state_machine', 'attack', 'scheduler', 'terrain', 'w3d', 'geometry', 'materials', 'animation', 'terrain_tiles', 'ini_tables', 'gameplay_terrain', 'partition', 'physics', 'locomotor', 'pathfinding', 'route', 'group')
COMPONENTS = {
    'assets': (('rsage-assets', 'rsage-cli'), None, ('generate', 'terrain', 'w3d', 'materials', 'animation', 'terrain_tiles', 'ini_tables', 'gameplay_terrain'), ('installation', 'terrain', 'model', 'animation')),
    'compat': (('rsage-compat', 'rsage-cli'), None, ('generate',), ()),
    'combat': (('rsage-assets', 'rsage-sim', 'rsage-scenario', 'rsage-cli'), None,
               ('combat', 'state_machine', 'attack', 'scheduler', 'geometry', 'animation', 'ini_tables', 'gameplay_terrain', 'partition', 'physics', 'locomotor', 'pathfinding', 'route', 'group', 'terrain', 'terrain_tiles'), ('combat', 'pathfinding')),
    'terrain': (('rsage-assets', 'rsage-cli', 'rsage-viewer'), 'terrain', ('terrain', 'terrain_tiles', 'gameplay_terrain'), ('terrain',)),
    'models': (('rsage-assets', 'rsage-cli', 'rsage-viewer'), 'w3d', ('w3d', 'materials', 'animation'), ('model', 'animation')),
    'viewer': (('rsage-viewer',), None, ('terrain', 'w3d', 'materials', 'animation', 'terrain_tiles', 'gameplay_terrain'), ('terrain', 'model', 'animation')),
}


@dataclass(frozen=True)
class Step:
    name: str
    command: tuple[str, ...]


def parse_args(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    scope = parser.add_mutually_exclusive_group()
    scope.add_argument('--component', choices=COMPONENTS)
    scope.add_argument('--full', action='store_true', help='Fast checks, all references, release tests/build')
    parser.add_argument('--profile', type=Path, help='Also check supplied local game content')
    parser.add_argument('--output', type=Path, help='New report directory under artifacts/; defaults to a unique run')
    parser.add_argument('--timeout', type=float, default=600, help='Maximum seconds per step (default: 600)')
    parser.add_argument('--dry-run', action='store_true', help='Print the plan without running checks or creating files')
    args = parser.parse_args(argv)
    if not args.full and args.component is None and args.profile:
        parser.error('--profile requires --full or --component')
    if args.component == 'compat' and args.profile:
        parser.error('compat checks are content-independent; omit --profile')
    if args.timeout <= 0 or not args.timeout < float('inf'):
        parser.error('--timeout must be finite and positive')
    return args


def build_plan(args):
    steps = []

    def add(name, *command):
        steps.append(Step(name, tuple(map(str, command))))

    add('workflow-tests', sys.executable, '-m', 'unittest', 'discover', '-s', 'tools/tests', '-p', 'test_*.py')
    add('documentation', sys.executable, 'tools/check_docs.py')
    if args.full or args.component is None:
        add('fast-checks', 'bash', 'tools/check.sh')
        references = REFERENCES if args.full else ()
        integrations = ('installation', 'combat', 'terrain', 'model', 'animation', 'pathfinding') if args.full else ()
    else:
        packages, test, references, integrations = COMPONENTS[args.component]
        flags = tuple(flag for package in packages for flag in ('-p', package))
        add('format', 'cargo', 'fmt', '--all', '--check')
        add('clippy', 'cargo', 'clippy', *flags, '--all-targets', '--locked', '--', '-D', 'warnings')
        if test:
            add('component-tests', 'cargo', 'test', '-p', 'rsage-assets', '--test', test, '--locked')
            add('viewer-tests', 'cargo', 'test', '-p', 'rsage-viewer', '--locked')
            if 'gameplay_terrain' in references:
                add('gameplay-terrain-tests', 'cargo', 'test', '-p', 'rsage-sim', '--test', 'terrain', '--locked')
        else:
            add('component-tests', 'cargo', 'test', *flags, '--locked')
    for name in references:
        add(f'reference-{name}', sys.executable, f'tools/reference/{name}.py', '--check')
    if args.full:
        add('release-tests', 'cargo', 'test', '--workspace', '--release', '--locked')
    if args.full or args.profile:
        add('release-build', 'cargo', 'build', '--release', '--locked')
    if args.profile:
        suites = list(integrations)
        if args.full or args.component in ('combat', 'viewer'):
            suites.append('viewer')
        if suites:
            add('installed-batch', sys.executable, 'tools/check_batch.py', '--profile', args.profile,
                *(flag for name in suites for flag in ('--suite', name)))
    return steps


def stop_process(process):
    """Stop only this runner's process group, including headless scenario children."""
    try:
        os.killpg(process.pid, signal.SIGTERM)
        process.wait(timeout=5)
    except ProcessLookupError:
        pass
    except subprocess.TimeoutExpired:
        try:
            os.killpg(process.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        process.wait()


def tail(path):
    with path.open('rb') as log:
        log.seek(max(0, path.stat().st_size - 8192))
        return '\n'.join(log.read().decode('utf-8', errors='replace').splitlines()[-20:])[-3000:]


def run_steps(steps, directory, env, timeout, context=None):
    """Write every result, stop at first failure, and never claim skipped checks passed."""
    report = {'schema_version': 1, **(context or {}), 'passed': False, 'steps': [
        {'name': step.name, 'command': list(step.command), 'status': 'not_run'} for step in steps]}
    start = time.monotonic()

    def save():
        report['elapsed_seconds'] = round(time.monotonic() - start, 3)
        (directory / 'summary.json').write_text(json.dumps(report, indent=2) + '\n')

    save()
    for index, step in enumerate(steps):
        result = report['steps'][index]
        stdout = directory / f'{index+1:02d}-{step.name}.stdout.log'
        stderr = directory / f'{index+1:02d}-{step.name}.stderr.log'
        result.update(stdout=stdout.name, stderr=stderr.name, status='running')
        save()
        print(f'RUN  {step.name}', flush=True)
        began = time.monotonic()
        process = None
        with stdout.open('wb') as out, stderr.open('wb') as err:
            try:
                process = subprocess.Popen(step.command, cwd=ROOT, env=env,
                                           stdout=out, stderr=err, start_new_session=True)
                code = process.wait(timeout=timeout)
                result['status'] = 'passed' if code == 0 else 'failed'
            except subprocess.TimeoutExpired:
                stop_process(process)
                code = 124
                result['status'] = 'timed_out'
            except KeyboardInterrupt:
                if process is not None:
                    stop_process(process)
                code = 130
                result['status'] = 'interrupted'
            except OSError as error:
                err.write((str(error) + '\n').encode())
                code = 127
                result['status'] = 'failed'
        result.update(exit_code=code, elapsed_seconds=round(time.monotonic() - began, 3))
        save()
        print(f"{'PASS' if code == 0 else 'FAIL'} {step.name} ({result['elapsed_seconds']:.3f}s)", flush=True)
        if code:
            print(f'Command: {shlex.join(step.command)}', file=sys.stderr)
            for path in (stderr, stdout):
                excerpt = tail(path)
                if excerpt:
                    print(f'{path.name}:\n{excerpt}', file=sys.stderr)
            return 130 if code == 130 else 1
    report['passed'] = True
    save()
    return 0


def revision():
    def git(*args):
        result = subprocess.run(['git', *args], cwd=ROOT, capture_output=True, text=True)
        return result.stdout.strip() if result.returncode == 0 else None
    return {'head': git('rev-parse', 'HEAD'), 'dirty': bool(git('status', '--porcelain'))}


def main(argv=None):
    args = parse_args(argv)
    steps = build_plan(args)
    if args.dry_run:
        for step in steps:
            print(f'{step.name}: {shlex.join(step.command)}')
        return 0
    base = (ROOT / 'artifacts').resolve()
    directory = args.output or base / 'verification' / (
        datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ') + '-' + uuid.uuid4().hex[:8])
    directory = directory.resolve()
    if not directory.is_relative_to(base):
        raise SystemExit('--output must be a new directory under artifacts/')
    try:
        directory.mkdir(parents=True, exist_ok=False)
    except FileExistsError:
        raise SystemExit(f'Refusing to overwrite existing report directory: {directory}') from None
    env = cargo_environment()
    code = run_steps(steps, directory, env, args.timeout, {
        'scope': 'full' if args.full else args.component or 'fast',
        'profile': str(args.profile) if args.profile else None, 'headless': True,
        'started_utc': datetime.now(timezone.utc).isoformat(), 'revision': revision(),
        'toolchain_override': env.get('RUSTUP_TOOLCHAIN'),
        'evidence': 'synthetic/source-derived/local integration as selected; no stock executable oracle',
    })
    print(f"{'PASS' if code == 0 else 'FAIL'} / report: {directory / 'summary.json'}")
    return code


if __name__ == '__main__':
    sys.exit(main())
