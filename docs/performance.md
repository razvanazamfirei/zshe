# Performance

On an Apple M3 Pro, Zshe 0.6.0 took about 14% less time than Xshe 0.5.1 to generate a 100-variable script and 35% less for 1,000 variables. For a fresh shell loading 12 variables, the median difference was 0.15–0.23 ms.

## Generating a script

Each tool read the same TOML file from disk and wrote the selected shell’s assignments to standard output. Every group of four variables contained an absolute directory, a string with spaces, a reference to an earlier variable, and a two-entry search path. The timer included launching the generator and writing its output to `/dev/null`.

| Variables | Shell | Zshe (ms) | Xshe (ms) | Xshe time / Zshe time | Middle 80% of paired ratios |
| ---: | --- | ---: | ---: | ---: | ---: |
| 12 | Bash | 1.66 | 1.84 | 1.11× | 1.08–1.13× |
| 12 | Zsh | 1.67 | 1.85 | 1.10× | 1.07–1.13× |
| 12 | fish | 1.67 | 1.83 | 1.10× | 1.07–1.13× |
| 100 | Bash | 1.71 | 1.98 | 1.16× | 1.12–1.19× |
| 100 | Zsh | 1.71 | 1.99 | 1.17× | 1.14–1.19× |
| 100 | fish | 1.72 | 2.00 | 1.17× | 1.12–1.20× |
| 1,000 | Bash | 2.02 | 3.13 | 1.54× | 1.50–1.58× |
| 1,000 | Zsh | 2.03 | 3.14 | 1.54× | 1.47–1.59× |
| 1,000 | fish | 2.06 | 3.16 | 1.54× | 1.50–1.59× |

## Loading an environment into a new shell

Each method started a fresh shell, loaded the same 12 exported strings, checked the last value, and exited. Each cell shows elapsed milliseconds and the paired time relative to Zshe. A ratio of 2.00× means the method took twice as long as Zshe in that shell.

| Method | Bash, ms (ratio) | Zsh, ms (ratio) | fish, ms (ratio) |
| --- | ---: | ---: | ---: |
| Native shell file | 6.06 (0.69×) | 2.75 (0.51×) | 4.30 (0.71×) |
| Zshe 0.6.0 | 8.73 (1.00×) | 5.36 (1.00×) | 6.05 (1.00×) |
| Xshe 0.5.1 | 9.02 (1.03×) | 5.48 (1.03×) | 6.26 (1.03×) |
| mise 2026.12.4 | 19.07 (2.19×) | 15.87 (2.98×) | 16.55 (2.73×) |
| direnv 2.38.2 | 49.38 (5.67×) | 46.36 (8.73×) | 47.12 (7.76×) |

Direct sourcing was fastest in all three shells. Zshe and Xshe finished within a fraction of a millisecond of each other. Some blocks favored Xshe and others favored Zshe.

Bash and Zsh evaluated each tool’s output. Fish piped it into `source`. The native shell file contained equivalent `export` or `set -gx` assignments. For direnv, the measured command loaded an approved `.envrc` and computed the environment changes. For mise, it loaded a trusted `mise.toml` containing only `[env]`. These timings cover a single activation. Prompt hooks, directory changes, and tool installation have separate costs. [direnv export] · [mise env]

## Measurement and reproduction

The runs used a 12-core Apple M3 Pro on AC power with macOS 27.2.1, Bash 5.3.20, Zsh 5.9, fish 4.9.3, and Python 3.15.2. Both Rust binaries were built natively from their published crates with Rust 1.100.1, their packaged lockfiles, and their own release profiles.

The runner creates temporary configurations and checks every expected export in the target shell before timing. Each command gets five warm-ups. Two runs with different seeds each measured 40 blocks of five invocations per command, giving 400 timed invocations per cell. The runner shuffles the workloads in each block and the commands in each repetition. It uses a monotonic clock and warm file caches. The startup test uses temporary XDG directories and restores them in Zsh after the system `zshenv` runs.

The tables report the median of the 80 block medians. Ratios are calculated within each block before taking their median. The middle 80% spans the 10th to 90th percentiles of those ratios on this machine. [Recorded block medians] · [Benchmark script]

From the repository root, use Python 3.11 or later with Bash, Zsh, fish, direnv, and mise on `PATH`. Install the two crate versions in a temporary directory to benchmark them independently of your existing installation.

```sh
bench_dir=$(mktemp -d)
rustup toolchain install 1.100.1 --profile minimal
rustup run 1.100.1 cargo install --locked --root "$bench_dir" zshe@0.6.0 xshe@0.5.1
PATH="$bench_dir/bin:$PATH" python3 benchmarks/run.py > "$bench_dir/first.csv"
PATH="$bench_dir/bin:$PATH" python3 benchmarks/run.py --seed 20261207 > "$bench_dir/second.csv"
python3 benchmarks/run.py --summarize "$bench_dir/first.csv" "$bench_dir/second.csv"
```

Use `--suite render` to compare just the two generators. To recalculate the published numbers from the recorded measurements, run `python3 benchmarks/run.py --summarize benchmarks/m3-pro.csv`.

[direnv export]: https://direnv.net/man/direnv.1.html
[mise env]: https://mise.jdx.dev/cli/env.html
[Recorded block medians]: https://github.com/razvanazamfirei/zshe/blob/main/benchmarks/m3-pro.csv
[Benchmark script]: https://github.com/razvanazamfirei/zshe/blob/main/benchmarks/run.py
