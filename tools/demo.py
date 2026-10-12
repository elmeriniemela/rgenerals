#!/usr/bin/env python3
"""Launch a shipped visual checkpoint using the existing viewer CLI."""
import argparse
import shlex
import subprocess
import sys

from workflow import ROOT, DEFAULT_MAP, DEFAULT_MODEL, DEFAULT_SCENARIO, cargo_environment


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('demo', choices=('combat', 'model', 'terrain', 'scenario'), nargs='?', default='model')
    parser.add_argument('--profile', default='artifacts/stock.json')
    parser.add_argument('--map', default=DEFAULT_MAP)
    parser.add_argument('--model', default=DEFAULT_MODEL)
    parser.add_argument('--scenario', default=DEFAULT_SCENARIO)
    parser.add_argument('--animation', default='art/w3d/airngr_sta.w3d')
    parser.add_argument('--idle-only',action='store_true',help='Combat uses only the explicit shared clip')
    parser.add_argument('--base-pose',action='store_true',help='Keep the static inspection pose')
    parser.add_argument('--paused', action='store_true')
    parser.add_argument('--pathfind-grid', action='store_true', help='Ground classification overlay (plus map structure footprints); no routes')
    parser.add_argument('--build', action='store_true', help='Build the release viewer before opening it')
    parser.add_argument('--dry-run', action='store_true')
    args = parser.parse_args(argv)
    if args.paused and args.demo not in ('scenario', 'combat'):
        parser.error('--paused applies only to scenario playback')
    if args.pathfind_grid and args.demo not in ('terrain', 'combat', 'model'):
        parser.error('--pathfind-grid requires terrain, model or combat')
    command = [str(ROOT / 'target/release/rsage-viewer'), '--profile', args.profile]
    if args.demo in ('scenario', 'combat'):
        command += [args.scenario] + (['--paused'] if args.paused else [])
        if args.demo == 'combat':
            command += ['--world-view', '--scene-map', args.map, '--scene-model', args.model]
    else:
        command += ['--map', args.map]
        if args.demo == 'model':
            command += ['--model', args.model]
    if args.demo in ('model','combat') and not args.base_pose:
        command += ['--animation',args.animation]
        if args.demo == 'combat' and not args.idle_only:
            command += ['--rifle-fire']
    if args.pathfind_grid:
        command += ['--pathfind-grid']
    build = ['cargo', 'build', '--release', '--locked', '-p', 'rsage-viewer']
    if args.dry_run:
        if args.build:
            print(shlex.join(build))
        print(shlex.join(command))
        return 0
    env = cargo_environment()
    if args.build:
        result = subprocess.run(build, cwd=ROOT, env=env)
        if result.returncode:
            return 1
    if not (ROOT / 'target/release/rsage-viewer').is_file():
        parser.error('release viewer missing; rerun with --build')
    try:
        return subprocess.run(command, cwd=ROOT, env=env).returncode
    except KeyboardInterrupt:
        return 130


if __name__ == '__main__':
    sys.exit(main())
