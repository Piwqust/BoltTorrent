#!/usr/bin/env python3
"""Builds the tests once and runs their programs, the same way on Windows, a Mac and Linux.

    python tools/tests.py                          # every test there is on this system
    python tools/tests.py engine                   # a part: engine, window, fit (`parts` below); several at once too
    python tools/tests.py fit --share 1/2          # half of `fit`: two machines take half each
    python tools/tests.py -p bolttorrent-core      # one crate; more -p for more
    python tools/tests.py -p bolttorrent-core -- adapter     # only tests with this in their name
    python tools/tests.py --threads 8              # how many threads a program may take
    python tools/tests.py --no-run                 # only build

On somebody's desktop (anywhere but on GitHub) the build and the tests give way to everything else and leave a
third of the processors alone. With `mbx` there, it builds through it.

**A test that fails is tried once more**, alone, when all the others are done. One that passes then is no error: it
is named at the end as unsteady, on GitHub as a warning on the run, and wants mending, for it waits for something in
a way a busy computer breaks. More than five that fail are never unsteady ones, and neither is a program that ends
without saying which test it was in: nothing is tried again then.

BT_SKIP names tests that are left out (GitHub's Macs have no multicast).
What each program said is in <target>/test-logs. The answer is 1 when something failed.
"""

import argparse
import json
import os
import re
import subprocess
import sys
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WINDOWS, MAC = sys.platform == "win32", sys.platform == "darwin"
ON_GITHUB = os.environ.get("GITHUB_ACTIONS") == "true"

# The first window, the installer and the registry are there on Windows alone.
ONLY_WINDOWS = ["bolttorrent", "bolttorrent-setup", "bolttorrent-winint"]
WINDOW = ["bolttorrent-desktop"]

# `fit` lays out every window in every language and takes all the processors for minutes. Beside it, on a machine
# as small as GitHub's, a test that goes by the clock saw its first frame only after seconds.
FIT = "input_tests::fit::"
# What goes by the real clock: one at a time, after the others.
ALONE = ["input_tests::polish_awards::"]

# Programs whose tests wait for something most of the time (a peer, a timer, the disk): how many tests side by side for
# each processor, 16 at the most. Measured on four of them, each program alone: these three kept 4, 17 and 10 % busy.
WAITING = {
    "librqbit-librqbit": 4,
    "bolttorrent_core-end_to_end": 4,
    "bolttorrent_core-bolttorrent_core": 2,
    "bolttorrent_services-bolttorrent_services": 2,
    "bolttorrent_desktop-bolttorrent": 1.5,
}
# On GitHub so many programs at once, the longest first: the short ones run beside them.
AT_ONCE = 4

AGAIN_AT_MOST = 5


def packages():
    said = subprocess.run(
        ["cargo", "metadata", "--no-deps", "--format-version", "1", "--locked"],
        cwd=ROOT, capture_output=True, text=True, encoding="utf-8", check=True,
    ).stdout
    all_of = {p["name"]: Path(p["manifest_path"]).parent for p in json.loads(said)["packages"]}
    return {p: folder for p, folder in all_of.items() if WINDOWS or p not in ONLY_WINDOWS}


def parts():
    """What each part builds, and which tests of it run. Together they are every test, each in one part."""
    rest = [p for p in packages() if p not in WINDOW]
    app = [p for p in rest if p.startswith("bolttorrent") and p != "bolttorrent-core"]
    return {
        "engine": dict(packages=[p for p in rest if p not in app]),
        "window": dict(packages=WINDOW + app, skip=[FIT]),
        # Built with the same packages as `window`: with fewer, cargo gives the libraries other features and builds them
        # anew. Of their own programs only the one that runs is made.
        "fit": dict(packages=WINDOW + app, only=[FIT], programs=["bolttorrent_desktop-bolttorrent"], made=["--bin", "bolttorrent"]),
    }


def gentle():
    """How a program is started so that it gives way to whoever works here."""
    if ON_GITHUB:
        return {}
    if WINDOWS:
        return dict(creationflags=subprocess.BELOW_NORMAL_PRIORITY_CLASS | subprocess.CREATE_NO_WINDOW)
    return dict(preexec_fn=lambda: os.nice(10))


def cargo():
    if not ON_GITHUB and not os.environ.get("BT_NO_MBX"):
        try:
            subprocess.run(["mbx", "--version"], capture_output=True, check=True, **gentle())
            return ["mbx"]
        except (OSError, subprocess.CalledProcessError):
            pass
    return ["cargo"]


def build(packages, made=()):
    """The test programs of `packages`, or only those `made` names: (file, folder of the package, name)."""
    line = cargo() + ["test", "--locked", "--no-run", "--message-format=json-render-diagnostics", *made]
    for p in packages:
        line += ["-p", p]
    print("==", " ".join(line), flush=True)
    start, programs = time.time(), []
    with subprocess.Popen(line, cwd=ROOT, stdout=subprocess.PIPE, text=True, encoding="utf-8", **gentle()) as p:
        for said in p.stdout:
            if not said.startswith("{"):
                continue
            said = json.loads(said)
            if said.get("reason") == "compiler-artifact" and said.get("executable") and said["profile"]["test"]:
                folder = Path(said["manifest_path"]).parent
                programs.append((said["executable"], folder, f"{folder.name}-{said['target']['name']}"))
    if p.returncode:
        sys.exit(p.returncode)
    print(f"== built in {time.time() - start:.0f} s: {len(programs)} programs", flush=True)
    if sys.platform == "linux":
        # The build has written gigabytes. Until they are on the disk every flush of a test waits for them.
        os.sync()
    return programs


def surroundings(folder, threads):
    env = dict(os.environ, CARGO_MANIFEST_DIR=str(folder), RUST_TEST_THREADS=str(threads))
    # The tests of a macro are linked with the compiler's own libraries.
    own = subprocess.run(["rustc", "--print", "target-libdir"], capture_output=True, text=True, check=True).stdout.strip()
    name = "PATH" if WINDOWS else "DYLD_FALLBACK_LIBRARY_PATH" if MAC else "LD_LIBRARY_PATH"
    env[name] = os.pathsep.join(filter(None, [own, env.get(name)]))
    return env


class Runner:
    def __init__(self, args, logs):
        self.threads, self.limit, self.logs, self.names = args.threads, args.limit, logs, args.names
        self.lock = threading.Lock()
        self.failed, self.broken, self.ran = [], [], 0

    def start(self, program, args, threads, log):
        exe, folder, _ = program
        with open(log, "wb") as out:
            try:
                return subprocess.run(
                    [exe, *args], cwd=folder, env=surroundings(folder, threads), stdin=subprocess.DEVNULL,
                    stdout=out, stderr=subprocess.STDOUT, timeout=self.limit, **gentle(),
                ).returncode
            except subprocess.TimeoutExpired:
                out.write(f"\nstopped: longer than {self.limit} s\n".encode())
                return "too long"

    def run(self, program, job, alone=False):
        name = program[2] + ("-alone" if alone else "")
        log = self.logs / f"{name}.txt"
        only = ALONE if alone else job.get("only", [])
        # Names given by hand and those of the part are both asked of a test: the program itself takes either.
        args = list(self.names or only)
        skip = os.environ.get("BT_SKIP", "").split() + ([] if alone else job.get("skip", []) + ALONE)
        args += [a for s in skip for a in ("--skip", s)]
        start = time.time()
        many = 0 if job.get("only") else min(16, int(WAITING.get(program[2], 0) * (os.cpu_count() or 4)))
        threads = 1 if alone else max(self.threads, many)
        code = self.start(program, args, threads, log)
        said = log.read_text(encoding="utf-8", errors="replace")
        end = re.findall(r"^test result: \w+\. (\d+) passed; (\d+) failed", said, re.M)
        lost = re.findall(r"^test (\S+)(?: - should panic)? \.\.\. FAILED$", said, re.M)
        with self.lock:
            self.ran += sum(int(n) for n, _ in end)
            if code == 0:
                count = sum(int(n) for n, _ in end)
                if count:
                    print(f"ok      {name}: {count} tests, {time.time() - start:.0f} s", flush=True)
                return
            print(f"FAILED  {name}: {', '.join(lost) or f'ended with {code}'}", flush=True)
            if lost and end:
                self.failed += [(program, test) for test in lost]
            else:
                self.broken.append((name, said))

    def again(self):
        """Tries what failed once more, each test alone. Gives back what fails still, and what does not."""
        still, unsteady = [], []
        if self.broken or len(self.failed) > AGAIN_AT_MOST:
            return [(p[2], test, None) for p, test in self.failed], []
        for program, test in self.failed:
            log = self.logs / f"{program[2]}-again-{re.sub(r'[^A-Za-z0-9_]+', '-', test)[-80:]}.txt"
            code = self.start(program, ["--exact", test], 1, log)
            fine = code == 0 and re.search(r"^test result: ok\. 1 passed", log.read_text("utf-8", "replace"), re.M)
            (unsteady if fine else still).append((program[2], test, log))
        return still, unsteady


def why(log, test):
    """What a program said of one test."""
    said = log.read_text(encoding="utf-8", errors="replace")
    of_it = re.search(rf"^---- {re.escape(test)} stdout ----$(.*?)(?=^---- |^failures:$)", said, re.M | re.S)
    if of_it:
        # What it says first is why; a backtrace comes after.
        return of_it[1].strip()[:3000]
    return said.strip()[-4000:]


def main():
    # Texts of the window are told in every language, also where the console has a code page of its own.
    for out in (sys.stdout, sys.stderr):
        out.reconfigure(encoding="utf-8", errors="replace")
    if not WINDOWS:
        # A Mac gives a program 256 open files, and tests side by side want more.
        import resource
        now, most = resource.getrlimit(resource.RLIMIT_NOFILE)
        want = 8192 if most == resource.RLIM_INFINITY else min(8192, most)
        if now != resource.RLIM_INFINITY and now < want:
            resource.setrlimit(resource.RLIMIT_NOFILE, (want, most))
    asked = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asked.add_argument("part", nargs="*", help="engine, window, fit; all of them when nothing is named")
    asked.add_argument("-p", "--package", action="append", default=[])
    asked.add_argument("--threads", type=int, help="threads of one program")
    asked.add_argument("--at-once", type=int, help="programs at a time")
    asked.add_argument("--limit", type=int, default=2400, help="seconds a program may take")
    asked.add_argument("--share", help="of `fit`: 1/2 is the first of two halves")
    asked.add_argument("--no-run", action="store_true")
    line = sys.argv[1:]
    names = line[line.index("--") + 1:] if "--" in line else []
    args = asked.parse_args(line[:line.index("--")] if "--" in line else line)
    args.names = names
    if args.package and args.part:
        asked.error("either parts or packages")

    if args.share:
        os.environ["BT_FIT_SHARE"] = args.share

    cores = os.cpu_count() or 4
    mine = cores if ON_GITHUB else max(2, cores * 2 // 3)
    at_once = args.at_once or (AT_ONCE if ON_GITHUB else max(1, mine // 8))
    args.threads = args.threads or max(2, mine if ON_GITHUB else mine // at_once)
    os.environ.setdefault("CARGO_BUILD_JOBS", str(mine))

    if args.package:
        jobs = [dict(packages=args.package)]
    else:
        known = parts()
        if wrong := [p for p in args.part if p not in known]:
            asked.error(f"no part {', '.join(wrong)}: there are {', '.join(known)}")
        jobs = [known[p] for p in args.part or known]

    logs = Path(os.environ.get("CARGO_TARGET_DIR") or ROOT / "target") / "test-logs"
    logs.mkdir(parents=True, exist_ok=True)
    for old in logs.glob("*.txt"):
        old.unlink()
    runner, start = Runner(args, logs), time.time()
    # In one go, also for several parts: with other packages beside them the libraries get other features, and each part
    # would build a good half of them anew.
    made = jobs[0].get("made", ()) if len(jobs) == 1 else ()
    built = build(dict.fromkeys(p for job in jobs for p in job["packages"]), made)
    if args.no_run:
        return 0
    folders = packages()
    for job in jobs:
        of_it = {folders[p] for p in job["packages"]}
        programs = [p for p in built if p[1] in of_it and p[2] in job.get("programs", [p[2]])]
        # The longest first (`WAITING` names them), or one of them would begin when all the others are over.
        programs.sort(key=lambda p: -WAITING.get(p[2], 0))
        # `fit` takes every thread there is by itself.
        few = 1 if job.get("only") else at_once
        with ThreadPoolExecutor(few) as pool:
            list(pool.map(lambda p: runner.run(p, job), programs))
        if not job.get("only") and not names:
            for p in programs:
                if p[1].name == "bolttorrent_desktop":
                    runner.run(p, job, alone=True)

    still, unsteady = runner.again()
    for name, said in runner.broken:
        print(f"\n---- {name} ----\n{said[-6000:]}")
    for name, test, log in still:
        print(f"\n---- {name} {test} ----\n{why(log or logs / f'{name}.txt', test)}")
        if ON_GITHUB:
            print(f"::error title=A test failed::{name} {test}")
    for name, test, _ in unsteady:
        print(f"\nunsteady: {name} {test} failed, and passed alone. What it said:\n{why(logs / f'{name}.txt', test)[:1500]}")
        if ON_GITHUB:
            print(f"::warning title=An unsteady test::{name} {test} failed among the others and passed alone")
    bad = len(still) + len(runner.broken)
    print(f"== {runner.ran} tests in {time.time() - start:.0f} s: "
          + (f"{bad} failed" if bad else "all passed") + (f", {len(unsteady)} unsteady" if unsteady else ""))
    if not runner.ran and not bad:
        print("no test has that name")
        return 1
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
