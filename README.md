# Zshe

Set environment variables for Bash, Zsh, and fish from one TOML file. Zshe reads the file in order and prints a script for the shell you choose. It continues [Xshe], originally written by Ethan Kinnear.

## Install

Install from GitHub with Cargo and Rust 1.89 or later.

```sh
cargo install --locked --git https://github.com/razvanazamfirei/zshe --branch main zshe
```

## Configure your shells

Create `~/.config/zshe.toml`. Here, all three shells add Cargo to the search path. In fish, `OPTIONS` also contains two list elements, each with its original punctuation and spacing.

```toml
CARGO_HOME = '~/.cargo'
PATH = ['$CARGO_HOME/bin', '$PATH']
EDITOR = 'nano'
OPTIONS.fish = [['two words', 'host:port']]
```

Run `zshe bash`, `zshe zsh`, or `zshe fish` to preview the generated assignments. To load them automatically, add the line for your shell to its startup file.

| Shell | Startup file | Line to add |
| --- | --- | --- |
| Bash (login) | `~/.bash_profile` | `eval "$(zshe bash)"` |
| Zsh | `~/.zshenv` | `eval "$(zshe zsh)"` |
| fish 3.4+ | `~/.config/fish/config.fish` | `zshe fish \| source` |

The [configuration reference] covers paths, fish lists, shell overrides, and expansions. The [CLI guide] explains input files, standard input, and diagnostics. For other installation options or an existing Xshe setup, see the [installation guide].

## License and contributions

Zshe is available under the [MIT license] or [Apache License 2.0], at your option. Contributions are dual licensed under those terms unless you explicitly state otherwise. See the [contributing guide] or [open an issue].

[Xshe]: https://github.com/superatomic/xshe
[configuration reference]: https://github.com/razvanazamfirei/zshe/blob/main/docs/config_file.md
[CLI guide]: https://github.com/razvanazamfirei/zshe/blob/main/docs/cli.md
[installation guide]: https://github.com/razvanazamfirei/zshe/blob/main/docs/install.md
[MIT license]: https://github.com/razvanazamfirei/zshe/blob/main/LICENSE-MIT
[Apache License 2.0]: https://github.com/razvanazamfirei/zshe/blob/main/LICENSE-APACHE
[contributing guide]: https://github.com/razvanazamfirei/zshe/blob/main/CONTRIBUTING.md
[open an issue]: https://github.com/razvanazamfirei/zshe/issues
