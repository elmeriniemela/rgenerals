#!/usr/bin/env python3
"""Opt-in integration checks against supplied game data; never runs in CI."""
import argparse
import json
import os
from pathlib import Path
import subprocess
from headless import check_output

ROOT = Path(__file__).resolve().parents[1]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--profile", required=True, type=Path)
    args = parser.parse_args()
    profile = args.profile.resolve()
    executable = ROOT / "target/release/rsage"
    if not executable.is_file():
        raise SystemExit("Build first: cargo build --release --locked")
    env = {**os.environ, "RSAGE_TEST_PROFILE": str(profile)}
    subprocess.run(["cargo", "test", "--release", "--locked", "-p", "rsage-assets", "--test", "installation", "--", "--ignored", "--nocapture"], cwd=ROOT, env=env, check=True)
    listing = json.loads(check_output([str(executable), "--json", "assets", "list", "--profile", str(profile), "data/ini/gamedata.ini"], cwd=ROOT))
    assert len(listing["files"]) == 1
    entry = listing["files"][0]
    assert entry["winner"]["root"] == "zero_hour"
    first = check_output([str(executable), "assets", "read", "--profile", str(profile), "Data/INI/GameData.ini"], cwd=ROOT)
    second = check_output([str(executable), "assets", "read", "--profile", str(profile), "DATA\\INI\\GAMEDATA.INI"], cwd=ROOT)
    assert first == second and len(first) == entry["winner"]["size"]
    print(f"CLI case/slash lookup agrees; GameData source {entry['winner']['file']}; fingerprint {listing['fingerprint']}")
    definitions = json.loads(check_output([str(executable), "--json", "assets", "definitions", "--profile", str(profile)], cwd=ROOT))
    assert not definitions["missing_files"] and definitions["blocks"]["Object"] > 0
    ranger = json.loads(check_output([str(executable), "--json", "assets", "definitions", "--profile", str(profile), "--object", "AmericaInfantryRanger"], cwd=ROOT))
    assert any(m["module"]["name"] == "AIUpdateInterface" for m in ranger["behaviors"])
    print(f"Stock definitions: {len(definitions['files'])} INI files, {sum(definitions['blocks'].values())} blocks, "
          f"{definitions['stats']['fields']} fields through generated original FieldParse tables")
    print("PASS: local content integration; no stock-executable compatibility claim.")


if __name__ == "__main__":
    main()
