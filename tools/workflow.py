"""Shared local workflow defaults; no game or simulation behavior."""
import os
from pathlib import Path
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_MAP = 'maps/tournament desert/tournament desert.map'
DEFAULT_MODEL = 'art/w3d/airngr_skn.w3d'
DEFAULT_SCENARIO = 'scenarios/ranger-scheduled-duel.json'


def cargo_environment():
    """Reuse an exactly matching installed stable toolchain; never install one."""
    env = os.environ.copy()
    if 'RUSTUP_TOOLCHAIN' not in env:
        pinned = tomllib.loads((ROOT / 'rust-toolchain.toml').read_text())['toolchain']['channel']
        try:
            result = subprocess.run(['rustc', '+stable', '--version'], capture_output=True,
                                    text=True, timeout=10, cwd=ROOT, env=env)
            words = result.stdout.split()
            if result.returncode == 0 and len(words) > 1 and words[1] == pinned:
                env['RUSTUP_TOOLCHAIN'] = 'stable'
        except (OSError, subprocess.TimeoutExpired):
            pass
    return env
