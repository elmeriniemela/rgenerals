"""Read-only, run-local host batches. No persistent cache and no graphical requests."""
import atexit
import json
import os
from pathlib import Path
import select
import subprocess
import time

from workflow import ROOT


class Batch:
    def __init__(self, executable, profile):
        env = os.environ.copy()
        for name in ('DISPLAY', 'WAYLAND_DISPLAY'):
            env.pop(name, None)
        arguments = ['headless-batch'] if executable.name == 'rsage' else [
            '--profile', profile, '--headless-batch']
        self.process = subprocess.Popen([str(executable), *arguments], cwd=ROOT,
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env)
        self.pending = b''

    def request(self, arguments, timeout):
        self.process.stdin.write((json.dumps(arguments) + '\n').encode())
        self.process.stdin.flush()
        deadline = time.monotonic() + timeout
        while b'\n' not in self.pending:
            remaining = deadline - time.monotonic()
            if remaining <= 0 or not select.select([self.process.stdout], [], [], remaining)[0]:
                self.process.kill()
                raise subprocess.TimeoutExpired(self.process.args, timeout)
            data = os.read(self.process.stdout.fileno(), 65536)
            if not data:
                code = self.process.wait()
                raise subprocess.CalledProcessError(code or 1, self.process.args)
            self.pending += data
        line, self.pending = self.pending.split(b'\n', 1)
        # Validate framing immediately, including truncated/malformed responses.
        json.loads(line)
        return line

    def close(self):
        if not self.process.stdin.closed:
            try:
                self.process.stdin.close()
            except BrokenPipeError:
                pass
        if self.process.poll() is None:
            try:
                self.process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait()
        self.process.stdout.close()


_batches = {}
_baselines = {}


def close():
    for batch in _batches.values():
        batch.close()
    _batches.clear()
    _baselines.clear()


atexit.register(close)


def check_output(command, **kwargs):
    """Drop-in bytes output for installed checks; reference oracles stay independent.

    Share only read-only asset reports and traced simulation baselines within this
    run with unchanged inputs. Plain/timed/benchmark requests always execute,
    preserving invariance tests.
    """
    executable = Path(command[0]).resolve()
    if executable not in (ROOT/'target/release/rsage', ROOT/'target/release/rsage-viewer'):
        return subprocess.check_output(command, **kwargs)
    arguments = list(map(str, command[1:]))
    profile_index = arguments.index('--profile')+1
    profile = str(Path(arguments[profile_index]).resolve())
    arguments[profile_index] = profile
    if executable.name == 'rsage' and 'sim' in arguments and 'factory' not in arguments:
        arguments[profile_index+1] = str(Path(arguments[profile_index+1]).resolve())
    raw = executable.name == 'rsage' and 'read' in arguments and '--json' not in arguments
    if executable.name == 'rsage' and '--json' not in arguments:
        arguments.insert(0, '--json')
    key = (executable, profile, tuple(arguments))
    reusable = executable.name == 'rsage' and '--timings' not in arguments and (
        'assets' in arguments or ('sim' in arguments and '--trace' in arguments))
    if reusable and key in _baselines:
        response = _baselines[key]
    else:
        host = (executable, profile)
        if host not in _batches:
            _batches[host] = Batch(executable, profile)
        response = _batches[host].request(arguments, kwargs.get('timeout', 60))
        if reusable:
            _baselines[key] = response
    return bytes.fromhex(json.loads(response)['data']) if raw else response
