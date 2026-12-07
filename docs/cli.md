# CLI guide

Run `zshe <bash|zsh|fish>` to print the assignments for that shell. Preview the script before adding it to a startup file.

## Load the script at startup

| Shell | Add this line | Startup file |
| --- | --- | --- |
| Bash | `eval "$(zshe bash)"` | `~/.bash_profile` for login shells, or `~/.bashrc` for interactive non-login shells |
| Zsh | `eval "$(zshe zsh)"` | `~/.zshenv` |
| fish 3.4+ | `zshe fish \| source` | `~/.config/fish/config.fish` |

The startup file must be able to find the executable before it loads your configuration. You can use its full path, for example `eval "$("$HOME/.cargo/bin/zshe" bash)"` in Bash.

## Select an input

With no input option, Zshe reads the file named by `ZSHE_CONFIG` when it is nonempty. Otherwise it reads `$XDG_CONFIG_HOME/zshe.toml` if `XDG_CONFIG_HOME` is an absolute path, or `~/.config/zshe.toml` by default.

Choose one explicit input to override that lookup.

| Input | Example |
| --- | --- |
| File (`-f`, `--file`) | `zshe zsh --file ./work.toml` |
| TOML string (`-t`, `--text`, `--toml`) | `zshe bash --text "EDITOR = 'nano'"` |
| Standard input (`-p`, `--pipe`) | `zshe fish --pipe < work.toml` |

`--file -` and `ZSHE_CONFIG=-` also read standard input. Run `zshe --help` for the option list or `zshe --version` for the installed version.

## Diagnostics

Zshe writes the generated script to standard output and diagnostics to standard error. The default level shows warnings and errors. Use `-q` for errors only, `-qq` to silence diagnostics, `-v` for informational messages, `-vv` for debug output, or `-vvv` for a trace.

A configuration or input error produces a nonzero exit status. To save the generated script and check success before sourcing it, use the generator’s exit status directly.

```sh
zshe bash --file ./work.toml > ./work-env.sh && . ./work-env.sh
```
