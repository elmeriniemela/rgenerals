#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$0")/.."
cargo build --release --locked
mkdir -p target/dist/rsage-linux-x86_64/docs target/dist/rsage-linux-x86_64/scenarios
cp target/release/rsage target/release/rsage-viewer README.md LICENSE.md NOTICE.md ARCH.md PLAN.md STATUS.md target/dist/rsage-linux-x86_64/
cp docs/*.md target/dist/rsage-linux-x86_64/docs/
cp scenarios/*.json target/dist/rsage-linux-x86_64/scenarios/
tar -czf target/dist/rsage-linux-x86_64.tar.gz -C target/dist rsage-linux-x86_64
printf '%s\n' 'Built target/dist/rsage-linux-x86_64.tar.gz (no game content).'
