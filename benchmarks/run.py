#!/usr/bin/env python3
"""Benchmark warm CLI invocations on Unix. CSV goes to stdout, summaries to stderr."""

import argparse
import csv
import os
import random
import shlex
import shutil
import subprocess
import sys
import tempfile
from collections import defaultdict
from contextlib import chdir
from pathlib import Path
from statistics import median, quantiles
from time import perf_counter_ns

TOOLS = ("zshe", "xshe", "source", "direnv", "mise")
FIELDS = ["workload", "shell", "variables", "seed", "block", *TOOLS]


def executable(name):
    path = shutil.which(name)
    if path is None:
        raise SystemExit(f"Missing {name} on PATH")
    return os.path.abspath(path)


def render_fixture(size):
    """Use syntax shared by the two released parsers."""
    lines, expected = [], {}
    for index in range(size // 4):
        prefix = f"ZB_{index:03}"
        root = f"/opt/tool-{index}"
        ref = "${" + prefix + "_ROOT}"
        for key, toml, value in [
            ("ROOT", f"'{root}'", root),
            ("LABEL", f"'tool group {index}'", f"tool group {index}"),
            ("CACHE", f"'{ref}/cache'", f"{root}/cache"),
            ("PATH", f"['{ref}/bin', '/usr/bin']", f"{root}/bin:/usr/bin"),
        ]:
            name = f"{prefix}_{key}"
            lines.append(f"{name} = {toml}\n")
            expected[name] = value
    path = f"render-{size}.toml"
    Path(path).write_text("".join(lines))
    return path, expected


def verify(shell, script, expected, env):
    output = subprocess.check_output(shell, input=script + b"\nenv\n", env=env)
    actual = dict(
        line.split("=", 1)
        for line in output.decode().splitlines()
        if line.startswith("ZB_")
    )
    if actual != expected:
        raise RuntimeError(
            f"Environment mismatch under {shell[0]} ({len(actual)}/{len(expected)} variables)"
        )


def render_cases(programs, targets, env):
    cases = {}
    for size in (12, 100, 1000):
        path, expected = render_fixture(size)
        for shell, interpreter in targets.items():
            commands = {}
            for name in ("zshe", "xshe"):
                command = [programs[name], shell, "--file", path]
                script = subprocess.check_output(command, env=env)
                verify(interpreter, script, expected, env)
                commands[name] = command
            cases["render", shell, size] = commands
    return cases


def load_cases(programs, targets, env):
    values = {f"ZB_ITEM_{i:02}": f"item {i} with spaces" for i in range(12)}
    toml = "".join(f"{key} = '{value}'\n" for key, value in values.items())
    Path("load.toml").write_text(toml)
    Path("mise.toml").write_text("[env]\n" + toml)
    Path(".envrc").write_text(
        "".join(f"export {key}={shlex.quote(value)}\n" for key, value in values.items())
    )
    Path("load.fish").write_text(
        "".join(f"set -gx {key} '{value}'\n" for key, value in values.items())
    )
    subprocess.run(
        [programs["direnv"], "allow", "."], env=env, check=True, stdout=sys.stderr
    )
    subprocess.run(
        [programs["mise"], "trust", "mise.toml"], env=env, check=True, stdout=sys.stderr
    )
    cases = {}
    for shell, interpreter in targets.items():
        exports = {
            "zshe": [programs["zshe"], shell, "--file", "load.toml"],
            "xshe": [programs["xshe"], shell, "--file", "load.toml"],
            "direnv": [programs["direnv"], "export", shell],
            "mise": [programs["mise"], "env", "--shell", shell],
        }
        if shell == "fish":
            hooks = {
                name: shlex.join(cmd) + " | source" for name, cmd in exports.items()
            }
            hooks["source"] = "source ./load.fish"
        else:
            hooks = {
                name: f'code=$({shlex.join(cmd)}) && eval "$code"'
                for name, cmd in exports.items()
            }
            hooks["source"] = ". ./.envrc"

        setup = ""
        if shell == "zsh":
            # System zshenv runs even with -f and can reset the test directories.
            assignments = [
                f"{key}={value}"
                for key, value in env.items()
                if key.startswith("XDG_") or key == "PATH"
            ]
            setup = shlex.join(["export", *assignments]) + "\n"
        commands = {}
        for name, hook in hooks.items():
            script = setup + hook + """ && test "$ZB_ITEM_11" = 'item 11 with spaces'"""
            verify(interpreter, script.encode(), values, env)
            commands[name] = [*interpreter, "-c", script]
        cases["load", shell, len(values)] = commands
    return cases


def measure(command, env, sink):
    start = perf_counter_ns()
    subprocess.run(
        command,
        env=env,
        stdin=sink,
        stdout=sink,
        stderr=sink,
        close_fds=False,
        check=True,
    )
    return (perf_counter_ns() - start) / 1_000_000


def benchmark(cases, env, blocks, seed):
    rng = random.Random(seed)
    workloads = list(cases)
    rows = []
    writer = csv.DictWriter(sys.stdout, FIELDS, lineterminator="\n")
    writer.writeheader()
    with open(os.devnull, "r+b", buffering=0) as sink:
        for commands in cases.values():
            for command in commands.values():
                for _ in range(5):
                    measure(command, env, sink)
        for block in range(1, blocks + 1):
            rng.shuffle(workloads)
            for workload, shell, size in workloads:
                commands = cases[workload, shell, size]
                names = list(commands)
                times = defaultdict(list)
                for _ in range(5):
                    rng.shuffle(names)
                    for name in names:
                        times[name].append(measure(commands[name], env, sink))
                row = {
                    "workload": workload,
                    "shell": shell,
                    "variables": size,
                    "seed": seed,
                    "block": block,
                }
                row.update(
                    {name: round(median(samples), 6) for name, samples in times.items()}
                )
                rows.append(row)
                writer.writerow(row)
    return rows


def summarize(rows):
    grouped = defaultdict(list)
    for row in rows:
        grouped[row["workload"], row["shell"], int(row["variables"])].append(row)
    for key, blocks in sorted(grouped.items()):
        print(*key, file=sys.stderr)
        for name in TOOLS:
            if not blocks[0].get(name):
                continue
            times = [float(r[name]) for r in blocks]
            ratios = [t / float(r["zshe"]) for t, r in zip(times, blocks)]
            summary = f"  {name:7} {median(times):.3f} ms"
            if name != "zshe" and len(blocks) > 1:
                deciles = quantiles(ratios, n=10, method="inclusive")
                summary += f"  {median(ratios):.3f}x Zshe time (p10–p90 {deciles[0]:.3f}–{deciles[-1]:.3f})"
            print(summary, file=sys.stderr)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--suite", choices=("all", "render", "load"), default="all")
    parser.add_argument("--blocks", type=int, default=40)
    parser.add_argument("--seed", type=int, default=20261206)
    parser.add_argument("--summarize", nargs="+", type=Path, metavar="CSV")
    args = parser.parse_args()
    if args.summarize:
        rows = []
        for path in args.summarize:
            with path.open(newline="") as f:
                rows.extend(csv.DictReader(f))
        summarize(rows)
        return
    if args.blocks < 1:
        parser.error("--blocks must be positive")

    names = ["zshe", "xshe", "bash", "zsh", "fish"]
    if args.suite != "render":
        names.extend(["direnv", "mise"])
    programs = {name: executable(name) for name in names}
    targets = {
        "bash": [programs["bash"], "--noprofile", "--norc"],
        "zsh": [programs["zsh"], "-f"],
        "fish": [programs["fish"], "--no-config"],
    }
    with tempfile.TemporaryDirectory() as tmp, chdir(tmp):
        env = {
            "HOME": str(Path.home()),
            "PATH": str(Path(programs["bash"]).parent) + os.pathsep + os.defpath,
            "LC_ALL": "C",
        }
        for kind in ("config", "cache", "data", "state"):
            env[f"XDG_{kind.upper()}_HOME"] = str(Path(tmp) / kind)
        for name, program in programs.items():
            flag = "version" if name == "direnv" else "--version"
            version = subprocess.check_output(
                [program, flag], text=True, env=env
            ).splitlines()[0]
            print(f"{name}: {version}", file=sys.stderr)
        cases = render_cases(programs, targets, env) if args.suite != "load" else {}
        if args.suite != "render":
            cases.update(load_cases(programs, targets, env))
        summarize(benchmark(cases, env, args.blocks, args.seed))


if __name__ == "__main__":
    main()
