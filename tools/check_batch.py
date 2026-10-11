#!/usr/bin/env python3
"""Run selected installed-data suites with shared read-only headless host sessions."""
import argparse
import runpy
import sys
import time

import headless
from workflow import ROOT

SUITES = ('installation', 'combat', 'terrain', 'model', 'animation', 'viewer', 'pathfinding')


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--profile', required=True)
    parser.add_argument('--suite', choices=SUITES, action='append', required=True)
    args = parser.parse_args(argv)
    previous = sys.argv
    try:
        for suite in args.suite:
            started = time.monotonic()
            print(f'RUN installed-{suite}', flush=True)
            sys.argv = [f'tools/check_{suite}.py', '--profile', args.profile]
            runpy.run_path(str(ROOT / sys.argv[0]), run_name='__main__')
            print(f'PASS installed-{suite} ({time.monotonic()-started:.3f}s)', flush=True)
    finally:
        sys.argv = previous
        headless.close()
    return 0


if __name__ == '__main__':
    sys.exit(main())
