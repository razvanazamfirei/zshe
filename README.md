# Zshe

One environment file for Bash, Zsh, and fish.
Zshe continues [Xshe](https://github.com/superatomic/xshe), the original project by Ethan Kinnear.

## Install

```sh
cargo install --locked zshe
```

To install the development version, follow the [GitHub installation instructions](https://github.com/razvanazamfirei/zshe/blob/main/docs/install.md#from-github).

## Configure your shells

Create `~/.config/zshe.toml` with the variables you want to share. Use a flat array for a search path or a nested array for a fish list.

```toml
CARGO_HOME = '~/.cargo'
EDITOR = 'nano'
PATH = ['$CARGO_HOME/bin', '$PATH']
OPTIONS.fish = [['two words', 'host:port']]
```

Add the line for your shell to its startup file.

| Shell | Startup file | Line to add |
| --- | --- | --- |
| Bash | `~/.bash_profile` | `eval "$(zshe bash)"` |
| Zsh | `~/.zshenv` | `eval "$(zshe zsh)"` |
| fish | `~/.config/fish/config.fish` | `zshe fish \| source` |

See the [configuration reference](https://github.com/razvanazamfirei/zshe/blob/main/docs/config_file.md), [CLI guide](https://github.com/razvanazamfirei/zshe/blob/main/docs/cli.md), and [installation instructions](https://github.com/razvanazamfirei/zshe/blob/main/docs/install.md). Report bugs and request features in the [issue tracker](https://github.com/razvanazamfirei/zshe/issues).

## License

Licensed under either of

* [Apache License, Version 2.0](https://www.apache.org/licenses/LICENSE-2.0)
* [MIT license](https://opensource.org/licenses/MIT)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any
additional terms or conditions.
