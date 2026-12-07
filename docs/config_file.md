# Configuration reference

Each top-level key in `zshe.toml` names an environment variable. Zshe emits assignments in the order variables first appear, so define a variable before referring to it. For names that work in all three shells, start with an ASCII letter or underscore and use only ASCII letters, digits, and underscores.

## Values

| TOML value | Effect |
| --- | --- |
| `'some text'` | Export a string. Use `''` for an empty string. |
| `true` | Export the value `1`. |
| `false` | Unset the variable. |
| `['/opt/bin', '$PATH']` | Export a colon-separated search path. In fish, each path is also a list element. |
| `[['two words', 'host:port'], ['']]` | Build an ordinary fish list with three elements. Bash and Zsh export the entries joined with colons. |

Quote numbers and dates to export them as text, such as `PORT = '8080'` or `RELEASE_DATE = '2026-12-05'`. Every array entry must be a string, or every entry must be an array of strings.

## Search paths and fish lists

```toml
CARGO_HOME = '~/.cargo'
PATH = ['$CARGO_HOME/bin', '$PATH']
OPTIONS = [['two words', 'host:port'], ['']]
```

In fish, a flat array makes a path variable even when its name does not end in `PATH`. Colons split entries, including an inherited `$PATH`. Fish joins path entries with colons when exporting to child processes. Use `[]` for an empty path.

A nested array makes an ordinary fish list, even for a name ending in `PATH`. Zshe flattens the inner arrays in order and preserves spaces, colons, and empty strings within elements. In the example, `count $OPTIONS` returns three. Fish joins its elements with spaces when exporting. Use `[[]]` for zero elements or `[['']]` for one empty element. Bash and Zsh export the example as `two words:host:port:`.

## Expansions

Expansions are evaluated by the shell when it sources the generated script. Use TOML single-quoted strings to pass backslashes through to Zshe.

```toml
DATA_HOME = '~/.local/share'
ASSETS = '${DATA_HOME}/assets'
LABEL = 'build${BUILD_SUFFIX-}'
SYSTEM = '$(uname -s)'
PRICE = '\$5'
```

- A leading `~` expands to the home directory at the start of a string or array element. Bash and Zsh also resolve `~user`. Zsh recognizes named directories defined with `hash -d`. Both shells keep the spelling of an unknown name.
- `$NAME` and `${NAME}` expand a variable. Use `${NAME-}` or `${NAME:-}` for an optional value with an empty fallback, including under Bash or Zsh `set -u`. Bash and Zsh also accept positional references such as `${10}`.
- `$(command)` runs in the selected shell when the script is sourced. Use configurations you trust. Parentheses inside the command can be nested. To pass an unmatched parenthesis through Zshe, escape it with a backslash.
- In a TOML single-quoted string, `\$` gives a literal dollar sign, `\~` gives a literal leading tilde, and `\\` gives one backslash. TOML double-quoted strings require a second layer of escaping.

## Shell-specific values

Append `.bash`, `.zsh`, or `.fish` to choose a value for one shell. Use `._` as the fallback for any other supported shell. If neither the shell nor a fallback matches, Zshe skips that variable.

```toml
EDITOR.fish = 'micro'
EDITOR._ = 'nano'
HISTFILE.bash = '~/.bash_history'
HISTFILE.zsh = '~/.zsh_history'
```

Older files can use tables such as `[shell.fish]`. Zshe applies these after the regular assignments and emits a deprecation warning. Use `NAME.fish` for new entries.
