#!/usr/bin/env python3
"""Measure repeated local CLI help startup; this does not contact the HTB API."""

import argparse
import statistics
import subprocess
import time
from pathlib import Path

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("binary", nargs="?", default="target/release/pwner")
parser.add_argument("--runs", type=int, default=30)
args = parser.parse_args()
if args.runs < 1:
    parser.error("--runs must be at least 1")
binary = str(Path(args.binary))
samples = []
for _ in range(args.runs):
    start = time.perf_counter()
    subprocess.run([binary, "--help"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)
    samples.append((time.perf_counter() - start) * 1000)
print(f"runs={len(samples)}")
print(f"median_ms={statistics.median(samples):.2f}")
print(f"min_ms={min(samples):.2f}")
print(f"max_ms={max(samples):.2f}")
print(f"mean_ms={statistics.mean(samples):.2f}")
