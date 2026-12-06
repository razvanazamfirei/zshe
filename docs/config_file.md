### Creating a `xshe.toml` file

Create a file called `xshe.toml` in `~/.config`. This is a [TOML file][TOML] that represents environment variables.

[![Click for an example `xshe.toml` configuration][icon-example]][example]

One variable is set per line.
Quote dates and numbers to export them as text, for example `RELEASE_DATE = '2026-12-05'` or `PORT = '8080'`.
For names that work in all three shells, use ASCII letters, digits, and underscores and start with a letter or underscore.
The file is read in order from top to bottom,
so you can use variables that appear earlier in the file to define ones that appear later on.

A typical line looks like this:

```toml
CARGO_HOME = '$XDG_DATA_HOME/cargo'
```

This will then be converted into the correct format for whatever shell is being used.
For example, in **bash**, this line becomes:

```bash
export CARGO_HOME="$XDG_DATA_HOME"'/cargo'
```
While in **fish**, this line is:
```fish
set -gx CARGO_HOME "$XDG_DATA_HOME"'/cargo'
```

#### Special value expansions

Special syntax within variable values causes special value expansions to occur.

If you want to use the literal value instead of the expansion,
put a backslash character (`\`) preceding the beginning of the expansion.

To use a literal backslash, put two backslashes: `\\`.

!> For all of these cases, use single quotes to surround the values in the TOML format.
   If you ever use double quotes, you will have to double the number of backslashes:
   a normal backslash becomes `\\`, and an escaped backslash becomes `\\\\`.

##### Expanding tildes

Use syntax like `~` or `~username` to inline home directory tilde expansions in values:

```shell
XDG_DATA_HOME = '~/.local/share'
```

The tilde character (`~`) will only have this behavior if it appears at the start of a value.
To use a literal tilde character at the beginning of a value, write `\~`.

Bash and Zsh resolve `~user` and `~user/path` when the generated script is sourced.
In Zsh, you can also use a named directory defined earlier with `hash -d`.
For an unknown name, Bash keeps the tilde literal and Zsh reports a lookup error with its default options.

##### Expanding environment variables

Use syntax like `$VAR` or `${VAR}` to inline shell environment variables in values:

```shell
CARGO_HOME = '$XDG_DATA_HOME/cargo'
```

To use a literal dollar-sign character, escape it with a backslash: `\$`.

Use `${NAME-}` or `${NAME:-}` for an optional variable with an empty fallback.
For example, `LABEL = 'build${BUILD_SUFFIX-}'` exports `build` when `BUILD_SUFFIX` is unset,
including when Bash or Zsh runs with `set -u`. A plain `$NAME` still follows the shell's unset-variable setting.
Bash and Zsh also preserve positional references such as `${10}`.

##### Expanding shell commands

Use syntax like `$(command)` to inline shell commands in values:

```shell
EDITOR = '$(which nano)'
```

You can escape parentheses characters (`)`) characters within shell commands
by escaping them with a backslash (i.e. `\)`).

?> If you use double quotes to surround values in your `xshe.toml` file,
   you must double escape backslashes, like so: `DOUBLE = "\\"`.
   If you use single quotes, which is recommended unless you need to use double quotes,
   just use one backslash: `SINGLE = '\'`.


#### Dealing with `PATH` variables

Use a flat TOML array for a search path.

```toml
PATH = ['$PATH', '$BIN_HOME', '$CARGO_HOME/bin']
```
Bash and Zsh export the entries as a colon-separated string. Fish sets a path variable,
so its entries are available individually and are joined with colons when exported.
A colon inside an entry also separates paths in fish. Use `[]` for an empty path.

#### Fish lists

Use a nested TOML array for a fish list. Xshe reads the inner arrays in order.

```toml
OPTIONS = [['two words', 'host:port'], ['']]
```

In fish, `count $OPTIONS` returns three. The first element contains a space,
the second contains a colon, and the third is empty. Fish joins ordinary lists
with spaces when exporting them to child processes. Use `[[]]` for a list with zero elements.

Bash and Zsh export the same example as `two words:host:port:`.

#### Setting and unsetting variables

Sometimes all that matters is that a variable is set, and the exact value of the variable does not matter.
**Xshe** has a shorthand for this.
Just set a variable to `true`. *(This is equivalent to setting it to `"1"`)*

```toml
HOMEBREW_NO_ANALYTICS = true  # Disable sending analytics when using Homebrew
```

In addition, you can set variables in the toml to `false` to unset them!
This isn't syntactic sugar like setting variables' values to `true`; it's its own construct.

As an example, the line `HOMEBREW_NO_ANALYTICS = false` in the `xshe.toml` file will
expand to `unset -v HOMEBREW_NO_ANALYTICS` on **bash** and **zsh**, and to `set -ge HOMEBREW_NO_ANALYTICS` on **fish**.

#### Shell-specific environment variables

To set environment variables for only one shell, add a `.NAME` prefix after the name of the environment variable,
where `NAME` is one of `bash`, `zsh`, or `fish`.
These environment variables will only be added if the given shell is used.

As an example, these lines make `$HISTFILE` be set to different values between different shells,
and to have `$ZSH_CACHE_DIR` only be set in **zsh**, do this:

```toml
HISTFILE.bash = '$XDG_STATE_HOME/bash_history'
HISTFILE.zsh = '$XDG_STATE_HOME/zsh_history'

ZSH_CACHE_DIR.zsh = '$XDG_CACHE_HOME/oh-my-zsh'
```

You can use `._` instead of using a shell name to specify a default if an option doesn't apply to any of the shells.
For example, these lines set the `$EDITOR` to `nano` on **bash**, but [`micro`][micro] on everything else:

```toml
EDITOR.bash = '$(which nano)'
EDITOR._ = '$(which micro)'
```

### Next steps

Once you've made an `xshe.toml` file, you're ready to add `xshe` to your shells.
[Continue to the next section](cli.md) to learn how.

[icon-example]: https://img.shields.io/badge/Example-xshe.toml-blue?labelColor=blue&color=lightblue&logo=file&logoColor=white&style=for-the-badge
[example]: https://gist.github.com/superatomic/52a46e53a4afce75ede4db7ba6354e0a

[TOML]: https://toml.io/en/
[micro]: https://micro-editor.github.io/
