"""Compare the two exact builds on the same native runner."""
import hashlib
import os
from pathlib import Path
from statistics import median
import subprocess
import sys

root = Path(__file__).resolve().parent
targets = {name: root / f"target-{name}" for name in ("cmake", "cc")}
manifest = root / "Cargo.toml"

def cargo(*args):
    subprocess.run(["cargo", *args, "--manifest-path", str(manifest)], check=True)

cargo("generate-lockfile")
for backend, target in targets.items():
    # Both builds share the same resolved Rust dependencies; each has its own
    # output directory so Cargo cannot reuse the other builder's native shim.
    flags = ["--features", "snmalloc-rs/build_cc"] if backend == "cc" else []
    cargo("build", "--locked", "--release", "--target-dir", str(target), *flags)

suffix = ".exe" if os.name == "nt" else ""
for workload, expected in (("single", 3264000000), ("remote", 267386880)):
    exe = {k: v / "release" / (workload + suffix) for k, v in targets.items()}
    for backend, path in exe.items():
        binary = path.read_bytes()
        print(f"{workload} {backend} bytes={len(binary)} sha256={hashlib.sha256(binary).hexdigest()}", flush=True)
    samples = {k: [] for k in targets}
    ratios = []
    for i in range(14):
        order = ("cmake", "cc") if i % 2 == 0 else ("cc", "cmake")
        times = {}
        for backend in order:
            check, ns = subprocess.check_output([str(exe[backend])], text=True).split()
            if int(check) != expected:
                raise RuntimeError(f"{workload} / {backend}: unexpected checksum {check}")
            times[backend] = float(ns)
        if i >= 2:
            for backend in order:
                samples[backend].append(times[backend])
            ratio = times["cc"] / times["cmake"]
            ratios.append(ratio)
            print(f"{workload} pair={i-1} cmake={times['cmake']:.4f} cc={times['cc']:.4f} cc/cmake={ratio:.4f}", flush=True)
    print(f"RESULT {workload} ns/pair cmake={median(samples['cmake']):.4f} cc={median(samples['cc']):.4f} median_paired_cc/cmake={median(ratios):.4f}", flush=True)

# Compare native artifacts only after timing so diagnostic builds cannot skew samples.
if sys.platform == "darwin":
    repeat = root / "target-cmake-repeat"
    cargo("build", "--locked", "--release", "--target-dir", str(repeat))
    print("::group::macOS toolchain", flush=True)
    for cmd in (["xcrun", "clang++", "--version"], ["xcrun", "--show-sdk-path"],
                ["cmake", "--version"], ["cargo", "tree", "--locked", "-e", "features",
                 "--manifest-path", str(manifest), "--features", "snmalloc-rs/build_cc"]):
        subprocess.run(cmd, check=True)
    print("::endgroup::", flush=True)
    for backend, target in (*targets.items(), ("cmake-repeat", repeat)):
        for workload in ("single", "remote"):
            path = target / "release" / workload
            binary = path.read_bytes()
            print(f"::group::Mach-O {workload} {backend} bytes={len(binary)} sha256={hashlib.sha256(binary).hexdigest()}", flush=True)
            for tool, option in (("otool", "-L"), ("otool", "-l"), ("nm", "-um")):
                subprocess.run(["xcrun", tool, option, str(path)], check=True)
            print("::endgroup::", flush=True)
        for archive in sorted((target / "release" / "build").glob("snmalloc-sys-*/out/**/libsnmallocshim-rust.a")):
            print(f"::group::Native shim symbols {backend} {archive.name}", flush=True)
            subprocess.run(["xcrun", "nm", "-gU", str(archive)], check=True)
            print("::endgroup::", flush=True)
