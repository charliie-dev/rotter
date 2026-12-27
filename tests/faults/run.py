#!/usr/bin/env python3
"""Prove that the tests of the security Contracts fail when a named guard is missing.

  run.py [--base REF] [NAME...]

cargo-mutants replaces whole functions and operators, so it cannot take one argument out of a git
call. faults.toml next to this file names such faults. Each one replaces a text in a source file,
and at least one test of its Contract must then fail. With --base, nothing runs unless the branch
changes a file that decides the result.

The faults run in a copy of the tree (target/faults), so the working tree never changes. Exit 0
when each fault is caught, 1 when one is not, 2 when a fault does not apply or does not compile.
"""
import argparse
import re
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
COPY = ROOT / "target" / "faults" / "tree"


def git(*args):
    out = subprocess.run(["git", "-C", str(ROOT), *args], check=True, capture_output=True, text=True).stdout
    return [name for name in out.split("\0") if name]


def tree_files():
    return [f for f in git("ls-files", "-z", "--cached", "--others", "--exclude-standard") if (ROOT / f).is_file()]


def copy_tree(files):
    """Files that did not change keep their time, so cargo builds only what a fault touches."""
    for old in [p for p in COPY.rglob("*") if p.is_file() or p.is_symlink()] if COPY.is_dir() else []:
        if str(old.relative_to(COPY)) not in files:
            old.unlink()
    for name in files:
        source, target = ROOT / name, COPY / name
        if target.is_file() and target.read_bytes() == source.read_bytes():
            continue
        if target.is_dir():
            shutil.rmtree(target)
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(source, target)


def listed_tests(contract):
    text = (ROOT / "docs" / "contract" / f"{contract}.md").read_text()
    block = re.search(r"^tests:\n((?:  - \S+\n)+)", text, re.M)
    if not block:
        raise SystemExit(f"faults: {contract} lists no tests")
    return re.findall(r"  - (\S+)", block[1])


def targets(tests, files):
    """The cargo test targets that hold these tests."""
    found = set()
    for name in files:
        if re.fullmatch(r"tests/[^/]+\.rs", name) or name.startswith("src/"):
            text = (ROOT / name).read_text(errors="replace")
            if any(re.search(rf"^\s*fn {test}\(\)", text, re.M) for test in tests):
                found.add(("--test", Path(name).stem) if name.startswith("tests/") else ("--lib", "--bins"))
    return [arg for target in sorted(found) for arg in target]


def run(tests, files):
    """(the listed tests that failed, how many ran, the output)"""
    r = subprocess.run(
        ["cargo", "test", "--locked", "--no-fail-fast", "--target-dir", str(COPY.parent / "build"),
         *targets(tests, files), "--", *tests],
        cwd=COPY, capture_output=True, text=True)
    results = re.findall(r"^test (?:\S+::)?(\w+)(?: - should panic)? \.\.\. (ok|FAILED)$", r.stdout, re.M)
    ran = {name: state for name, state in results if name in tests}
    return sorted(n for n, state in ran.items() if state == "FAILED"), len(ran), r.stdout + r.stderr


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--base")
    ap.add_argument("names", nargs="*")
    args = ap.parse_args()
    faults = tomllib.loads(Path(__file__).with_name("faults.toml").read_text())["fault"]
    unknown = set(args.names) - {f["name"] for f in faults}
    if unknown:
        raise SystemExit(f"faults: no such fault: {', '.join(sorted(unknown))}")
    faults = [f for f in faults if not args.names or f["name"] in args.names]
    files = tree_files()
    if args.base:
        fork = subprocess.run(["git", "-C", str(ROOT), "merge-base", args.base, "HEAD"], check=True,
                              capture_output=True, text=True).stdout.strip()
        changed = set(git("diff", "-z", "--name-only", "--no-renames", fork)) | set(
            git("ls-files", "-z", "--others", "--exclude-standard"))
        # The same paths as `faults` in .github/workflows/ci.yml.
        decides = re.compile(r"(src|csrc|tests|skills|\.cargo|docs/contract)/|build\.rs$|Cargo\.(toml|lock)$|"
                             r"mise\.(toml|lock)$|\.github/workflows/(ci|faults)\.yml$")
        if not any(decides.match(name) for name in changed):
            print("faults: nothing that decides the result changed")
            return 0
    copy_tree(files)
    contracts = {f["contract"]: listed_tests(f["contract"]) for f in faults}
    tests = sorted({t for tests in contracts.values() for t in tests})
    failed, ran, output = run(tests, files)
    if failed or ran != len(tests):
        print(output[-3000:], f"faults: without a fault, {ran} of {len(tests)} tests run, and these fail: {failed}",
              sep="\n", file=sys.stderr)
        return 2
    status = 0
    for fault in faults:
        path = COPY / fault["file"]
        text = path.read_text()
        if text.count(fault["find"]) != 1:
            print(f"faults: {fault['name']}: its text is {text.count(fault['find'])} times in {fault['file']}")
            status = 2
            continue
        path.write_text(text.replace(fault["find"], fault["replace"]))
        try:
            failed, ran, output = run(contracts[fault["contract"]], files)
        finally:
            path.write_text(text)
        if failed:
            print(f"caught {fault['name']}: {', '.join(failed)}", flush=True)
        elif ran:
            print(f"NOT CAUGHT {fault['name']}: each test of {fault['contract']} passes", flush=True)
            status = max(status, 1)
        else:
            print(output[-2000:], f"faults: {fault['name']}: does not compile", sep="\n", flush=True)
            status = 2
    return status


if __name__ == "__main__":
    sys.exit(main())
