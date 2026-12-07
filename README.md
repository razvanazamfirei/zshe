# Zshe

Zshe lets Bash, Zsh, and fish share one TOML file for environment variables. Once your shells load it at startup, you can add a directory to `PATH` or change your editor in one place. Each new session picks up the change, and individual shells can still have their own settings.

[crates.io] · [User guide] · [Version tags]

## Install

Install from crates.io with Cargo and Rust 1.89 or later.

```sh
cargo install --locked zshe
```

## Configure your shells

Create `~/.config/zshe.toml`. This puts Cargo’s binaries first on `PATH` in all three shells, keeping the rest of your search path. Bash and Zsh use Vim as the editor, and fish uses Micro.

```toml
CARGO_HOME = '~/.cargo'
PATH = ['$CARGO_HOME/bin', '$PATH']
EDITOR._ = 'vim'
EDITOR.fish = 'micro'
```

Run `zshe bash`, `zshe zsh`, or `zshe fish` to preview the assignments. Add the matching line to each shell you use.

| Shell | Startup file | Line to add |
| --- | --- | --- |
| Bash | `~/.bash_profile` for login shells or `~/.bashrc` for interactive non-login shells | `eval "$(zshe bash)"` |
| Zsh | `~/.zshenv` | `eval "$(zshe zsh)"` |
| fish 3.4+ | `~/.config/fish/config.fish` | `zshe fish \| source` |

### Keep a list in fish

Suppose you back up two directories, and one has a space in its name. Add this line to the same file.

```toml
BACKUP_DIRS.fish = [['~/Documents', '~/work projects']]
```

In fish, `count $BACKUP_DIRS` prints `2`. A command such as `du -sh $BACKUP_DIRS` receives each directory as a separate argument. Nested arrays also preserve a literal colon or an empty element. Use a flat array for search paths such as `PATH`.

The [configuration reference] covers expansions and overrides. The [CLI guide] covers startup files, alternate inputs, and diagnostics.

## How Zshe compares

| Tool | When to use it |
| --- | --- |
| **Zshe** | You keep personal dotfiles for Bash, Zsh, or fish. Set defaults once, override individual values per shell, and distinguish search paths from ordinary fish lists. |
| **Xshe 0.5.1** | Ethan Kinnear’s archived original supports shared TOML, per-shell values, and flat path arrays. Zshe is the maintained fork. It adds ordinary fish lists and `${NAME-}` for optional variables under Bash and Zsh’s `set -u`. [Original release] · [Switching from Xshe] |
| **direnv** | Your variables belong to a project directory. Its shell hook loads an approved `.envrc` when you enter the directory and unloads the changes when you leave. [direnv documentation] |
| **mise** | You want project environment variables, pinned tool versions, and runnable tasks together in `mise.toml`. [mise documentation] |

### Performance

With warm file caches on an Apple M3 Pro, Zshe took **9–10% less time** than Xshe 0.5.1 to generate a 12-variable script across Bash, Zsh, and fish. The saving grew to **14% for 100 variables** and **35% for 1,000**.

For a fresh shell loading 12 variables, the median saving over Xshe was **0.15–0.23 ms**. On that same task, mise took 2.2–3.0× as long as Zshe and direnv took 5.7–8.7× as long. Sourcing a native shell file was fastest in all three shells. [Per-shell timings and reproduction steps]

## License and contributions

Zshe is available under the [MIT license] or [Apache License 2.0], at your option. Contributions are dual licensed under those terms unless you explicitly state otherwise. For bugs and feature requests, see the [contributing guide] or [open an issue]. To report a suspected vulnerability privately, see the [security policy].

[crates.io]: https://crates.io/crates/zshe
[User guide]: https://github.com/razvanazamfirei/zshe/tree/main/docs
[Version tags]: https://github.com/razvanazamfirei/zshe/tags
[Original release]: https://github.com/superatomic/xshe/releases/tag/v0.5.1
[Switching from Xshe]: https://github.com/razvanazamfirei/zshe/blob/main/docs/install.md#switching-from-xshe
[direnv documentation]: https://direnv.net/
[mise documentation]: https://mise.jdx.dev/
[Per-shell timings and reproduction steps]: https://github.com/razvanazamfirei/zshe/blob/main/docs/performance.md
[configuration reference]: https://github.com/razvanazamfirei/zshe/blob/main/docs/config_file.md
[CLI guide]: https://github.com/razvanazamfirei/zshe/blob/main/docs/cli.md
[MIT license]: https://github.com/razvanazamfirei/zshe/blob/main/LICENSE-MIT
[Apache License 2.0]: https://github.com/razvanazamfirei/zshe/blob/main/LICENSE-APACHE
[contributing guide]: https://github.com/razvanazamfirei/zshe/blob/main/CONTRIBUTING.md
[open an issue]: https://github.com/razvanazamfirei/zshe/issues
[security policy]: https://github.com/razvanazamfirei/zshe/security/policy
