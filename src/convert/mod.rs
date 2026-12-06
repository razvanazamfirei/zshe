// Copyright 2022 Ethan Kinnear
//
// Licensed under the Apache License, Version 2.0, <LICENSE-APACHE or
// http://apache.org/licenses/LICENSE-2.0> or the MIT license <LICENSE-MIT or
// http://opensource.org/licenses/MIT>, at your option. This file may not be
// copied, modified, or distributed except according to those terms.
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Convert a mapping representation of toml-formatted data into an `eval`able shell script.

mod parser;

use std::{borrow::Cow, fmt::Write, slice};

use clap::ValueEnum;

use crate::cli::Shell::{self, *};
use crate::structure::{ConfigFile, EnvVariableOption, EnvVariableValue};

#[derive(Debug)]
pub(crate) struct RenderError {
    pub(crate) code: i32,
    pub(crate) message: String,
}

/// Render assignments in configuration order, then apply any legacy shell overrides.
pub(crate) fn to_shell_source(config: &ConfigFile, shell: Shell) -> Result<String, RenderError> {
    let shell_name = shell.to_possible_value().expect("shell has a CLI name");
    let shell_name = shell_name.get_name();
    let mut output = String::new();

    for (name, option) in &config.vars {
        let value = match option {
            EnvVariableOption::General(value) => value,
            EnvVariableOption::Specific(overrides) => {
                for key in overrides
                    .keys()
                    .filter(|key| *key != "_" && Shell::from_str(key, false).is_err())
                {
                    log::warn!("{name}: unknown shell {key:?}");
                }
                let Some(value) = overrides.get(shell_name).or_else(|| overrides.get("_")) else {
                    continue;
                };
                value
            }
        };
        write_variable(&mut output, shell, name, value)?;
    }

    if let Some(shells) = &config.shell {
        for key in shells
            .keys()
            .filter(|key| Shell::from_str(key, false).is_err())
        {
            log::warn!("shell: unknown shell {key:?}");
        }
        for (name, value) in shells.get(shell_name).into_iter().flatten() {
            write_variable(&mut output, shell, name, value)?;
        }
    }
    Ok(output)
}

fn valid_name(name: &str, shell: Shell) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    match shell {
        Bash => {
            (first == '_' || first.is_ascii_alphabetic())
                && chars.all(|c| c == '_' || c.is_ascii_alphanumeric())
        }
        Zsh => {
            (first == '_' || first.is_alphabetic())
                && chars.all(|c| c == '_' || c.is_alphanumeric())
        }
        Fish => name.chars().all(|c| c == '_' || c.is_alphanumeric()),
    }
}

fn write_variable(
    output: &mut String,
    shell: Shell,
    name: &str,
    value: &EnvVariableValue,
) -> Result<(), RenderError> {
    use EnvVariableValue::*;

    if !valid_name(name, shell) {
        return Err(RenderError {
            code: exitcode::CONFIG,
            message: format!("invalid {shell:?} variable name {name:?}"),
        });
    }
    let start = output.len();
    match value {
        Set(enabled) => {
            let (prefix, suffix) = match (shell, enabled) {
                (Fish, true) => ("set -gx ", " 1"),
                (Fish, false) => ("set -ge ", ""),
                (Bash | Zsh, true) => ("export ", "=1"),
                (Bash | Zsh, false) => ("unset -v ", ""),
            };
            write!(output, "{prefix}{name}{suffix}").unwrap();
            Ok(())
        }
        String(value) => write_assignment(output, shell, name, "", slice::from_ref(value)),
        Path(paths) => write_assignment(output, shell, name, " --path", paths),
        Array(items) => write_assignment(output, shell, name, " --unpath", items),
    }
    .map_err(|message| RenderError {
        code: exitcode::DATAERR,
        message: format!("{name}: {message}"),
    })?;
    log::trace!("{}", &output[start..]);
    output.push('\n');
    Ok(())
}

fn write_assignment(
    output: &mut String,
    shell: Shell,
    name: &str,
    fish_option: &str,
    values: &[Cow<'_, str>],
) -> Result<(), String> {
    match shell {
        Bash | Zsh => write!(output, "export {name}=").unwrap(),
        Fish => write!(output, "set -gx{fish_option} {name}").unwrap(),
    }
    for (index, value) in values.iter().enumerate() {
        match shell {
            Fish => output.push(' '),
            Bash | Zsh if index > 0 => output.push(':'),
            _ => {}
        }
        write_value(output, shell, name, value)?;
    }
    Ok(())
}

fn write_value(output: &mut String, shell: Shell, name: &str, value: &str) -> Result<(), String> {
    use parser::Part::*;

    if value.contains('\0') {
        return Err("shell values cannot contain a NUL byte".into());
    }
    parser::parse_value(shell, name, value, |part| match part {
        Literal(text) => single_quote(output, shell, &text),
        Variable(reference) => write!(output, r#""${reference}""#).unwrap(),
        Command(command) => {
            output.push_str(r#""$(eval "#);
            single_quote(output, shell, &command);
            output.push_str(r#")""#);
        }
        // Zsh aborts the whole script on an unknown named directory, so only Bash expands names inline.
        Tilde(prefix)
            if (prefix.ends_with('/') || value == prefix)
                && (shell == Bash || matches!(prefix, "~" | "~/")) =>
        {
            output.push_str(prefix);
        }
        Tilde(prefix) => {
            // Without NOMATCH, Zsh keeps an unknown name literal, as Bash does.
            let options = if shell == Zsh {
                "setopt nonomatch; "
            } else {
                ""
            };
            write!(output, r#""$({options}printf '%s' {prefix})""#).unwrap();
        }
    })
}

fn single_quote(output: &mut String, shell: Shell, value: &str) {
    output.push('\'');
    for c in value.chars() {
        match (shell, c) {
            (Bash | Zsh, '\'') => output.push_str(r#"'"'"'"#),
            (Fish, '\'' | '\\') => {
                output.push('\\');
                output.push(c);
            }
            _ => output.push(c),
        }
    }
    output.push('\'');
}

#[cfg(test)]
mod test_conversion {
    use super::*;
    use pretty_assertions::{assert_eq, assert_str_eq};

    use crate::structure::*;

    use EnvVariableOption::*;

    use indexmap::indexmap;
    use indoc::indoc;
    use maplit::hashmap;
    use std::collections::HashMap;

    // Used to test whether a file in toml format can be converted ito a correct `IndexMap`,
    // and then whether it can be converted from an `IndexMap`
    // into an output string to be sourced, for each shell.
    // This checks both the functionality of `convert::to_shell_source` (in this file)
    // and whether `config_file::ConfigFile` parses correctly.
    fn assert_convert(
        toml_str: &str,
        map: EnvironmentVariables,
        shell_sources: HashMap<Shell, &str>,
    ) {
        // Verify that the toml converts to the correct representation.
        let config = ConfigFile::parse(toml_str).expect("valid configuration");
        assert_eq!(config.vars, map);

        // Verify that the representation translates into the correct shell-script, for each shell.
        for (shell, shell_source) in shell_sources {
            assert_str_eq!(
                // Trim the trailing newline(s), if they exist.
                to_shell_source(&config, shell)
                    .unwrap()
                    .trim_end_matches('\n'),
                shell_source.trim_end_matches('\n'),
                "Check for correct {:?} syntax",
                &shell,
            );
        }
    }

    #[test]
    fn test_convert_string() {
        assert_convert(
            // language=TOML
            r#"FOO = "Bar""#,
            indexmap! {
                "FOO".into() => General(EnvVariableValue::String("Bar".into())),
            },
            // language=sh
            hashmap! {
                Bash => r#"export FOO='Bar'"#,
                Zsh => r#"export FOO='Bar'"#,
                Fish => r#"set -gx FOO 'Bar'"#,
            },
        )
    }

    #[test]
    fn test_convert_path() {
        assert_convert(
            // language=TOML
            r#"PATH = ["/usr/local/bin", "/usr/bin", "/bin", "/usr/sbin", "/sbin"]"#,
            indexmap! {
                "PATH".into() => General(EnvVariableValue::Path(vec![
                    "/usr/local/bin".into(),
                    "/usr/bin".into(),
                    "/bin".into(),
                    "/usr/sbin".into(),
                    "/sbin".into(),
                ])),
            },
            // language=sh
            hashmap! {
                Bash => r#"export PATH='/usr/local/bin':'/usr/bin':'/bin':'/usr/sbin':'/sbin'"#,
                Zsh => r#"export PATH='/usr/local/bin':'/usr/bin':'/bin':'/usr/sbin':'/sbin'"#,
                Fish => r#"set -gx --path PATH '/usr/local/bin' '/usr/bin' '/bin' '/usr/sbin' '/sbin'"#,
            },
        )
    }

    #[test]
    fn test_convert_array() {
        assert_convert(
            // language=TOML
            r#"ARRAY = [["array_item_1", "array_item_2", "array_item_3"]]"#,
            indexmap! {
                "ARRAY".into() => General(EnvVariableValue::Array(vec![
                    "array_item_1".into(),
                    "array_item_2".into(),
                    "array_item_3".into(),
                ])),
            },
            // language=sh
            hashmap! {
                Bash => r#"export ARRAY='array_item_1':'array_item_2':'array_item_3'"#,
                Zsh => r#"export ARRAY='array_item_1':'array_item_2':'array_item_3'"#,
                Fish => r#"set -gx --unpath ARRAY 'array_item_1' 'array_item_2' 'array_item_3'"#,
            },
        )
    }

    #[test]
    fn test_convert_set() {
        assert_convert(
            // language=TOML
            "HOMEBREW_NO_ANALYTICS = true",
            indexmap! {
                "HOMEBREW_NO_ANALYTICS".into() => General(EnvVariableValue::Set(true)),
            },
            // language=sh
            hashmap! {
                Bash => r#"export HOMEBREW_NO_ANALYTICS=1"#,
                Zsh => r#"export HOMEBREW_NO_ANALYTICS=1"#,
                Fish => r#"set -gx HOMEBREW_NO_ANALYTICS 1"#,
            },
        )
    }

    #[test]
    fn test_convert_unset() {
        assert_convert(
            // language=TOML
            "HOMEBREW_NO_ANALYTICS = false",
            indexmap! {
                "HOMEBREW_NO_ANALYTICS".into() => General(EnvVariableValue::Set(false)),
            },
            // language=sh
            hashmap! {
                Bash => r#"unset -v HOMEBREW_NO_ANALYTICS"#,
                Zsh => r#"unset -v HOMEBREW_NO_ANALYTICS"#,
                Fish => r#"set -ge HOMEBREW_NO_ANALYTICS"#,
            },
        )
    }

    #[test]
    fn test_convert_specific() {
        assert_convert(
            // language=TOML
            r#"ONLY_FOR_BASH.bash = "Do people read test cases?""#,
            indexmap! {
                "ONLY_FOR_BASH".into() => Specific(indexmap! {
                    "bash".into() => EnvVariableValue::String("Do people read test cases?".into()),
                }),
            },
            // language=sh
            hashmap! {
                Bash => r#"export ONLY_FOR_BASH='Do people read test cases?'"#,
                Zsh => "",
                Fish => "",
            },
        )
    }

    #[test]
    fn test_convert_specific_other() {
        assert_convert(
            // language=TOML
            indoc! {r#"
                SOME_VARIABLE.fish = "you're pretty"
                SOME_VARIABLE._ = '[ACCESS DENIED]'
            "#},
            indexmap! {
                "SOME_VARIABLE".into() => Specific(indexmap! {
                    "fish".into() => EnvVariableValue::String("you're pretty".into()),
                    "_".into() => EnvVariableValue::String("[ACCESS DENIED]".into()),
                })
            },
            // language=sh
            hashmap! {
                Bash => r#"export SOME_VARIABLE='[ACCESS DENIED]'"#,
                Zsh => r#"export SOME_VARIABLE='[ACCESS DENIED]'"#,
                Fish => r#"set -gx SOME_VARIABLE 'you\'re pretty'"#,
            },
        )
    }

    #[test]
    fn test_convert_specific_other_alt() {
        assert_convert(
            // language=TOML
            indoc! {r#"
                [SOME_VARIABLE]
                fish = "you're pretty"
                _ = '[ACCESS DENIED]'

                [ANOTHER_VARIABLE]
                zsh = 'Zzz'
            "#},
            indexmap! {
                "SOME_VARIABLE".into() => Specific(indexmap! {
                    "fish".into() => EnvVariableValue::String("you're pretty".into()),
                    "_".into() => EnvVariableValue::String("[ACCESS DENIED]".into()),
                }),
                "ANOTHER_VARIABLE".into() => Specific(indexmap! {
                    "zsh".into() => EnvVariableValue::String("Zzz".into()),
                }),
            },
            // language=sh
            hashmap! {
                Bash => r#"export SOME_VARIABLE='[ACCESS DENIED]'"#,
                Zsh => indoc! (r#"
                    export SOME_VARIABLE='[ACCESS DENIED]'
                    export ANOTHER_VARIABLE='Zzz'
                "#),
                Fish => r#"set -gx SOME_VARIABLE 'you\'re pretty'"#,
            },
        )
    }

    #[test]
    fn test_shell_variables_inline() {
        assert_convert(
            // language=TOML
            r#"WHERE_THE_HEART_IS = "$HOME""#,
            indexmap! {
                "WHERE_THE_HEART_IS".into() => General(EnvVariableValue::String("$HOME".into())),
            },
            // language=sh
            hashmap! {
                Bash => r#"export WHERE_THE_HEART_IS="$HOME""#,
                Zsh => r#"export WHERE_THE_HEART_IS="$HOME""#,
                Fish => r#"set -gx WHERE_THE_HEART_IS "$HOME""#,
            },
        )
    }

    #[test]
    fn test_shell_variables_block() {
        assert_convert(
            // language=TOML
            r#"AN_EXAMPLE = "${HOME}less""#,
            indexmap! {
                "AN_EXAMPLE".into() => General(EnvVariableValue::String("${HOME}less".into())),
            },
            // language=sh
            hashmap! {
                Bash => r#"export AN_EXAMPLE="${HOME}"'less'"#,
                Zsh => r#"export AN_EXAMPLE="${HOME}"'less'"#,
                Fish => r#"set -gx AN_EXAMPLE "$HOME"'less'"#,
            },
        )
    }

    #[test]
    fn test_shell_commands() {
        assert_convert(
            // language=TOML
            r#"EDITOR = "$(which micro)""#,
            indexmap! {
                "EDITOR".into() => General(EnvVariableValue::String("$(which micro)".into())),
            },
            // language=sh
            hashmap! {
                Bash => r#"export EDITOR="$(eval 'which micro')""#,
                Zsh => r#"export EDITOR="$(eval 'which micro')""#,
                Fish => r#"set -gx EDITOR "$(eval 'which micro')""#,
            },
        )
    }

    #[test]
    fn test_shell_home_tilde() {
        assert_convert(
            // language=TOML
            r#"HOME = "~superatomic""#,
            indexmap! {
                "HOME".into() => General(EnvVariableValue::String("~superatomic".into())),
            },
            // language=sh
            hashmap! {
                Bash => r#"export HOME=~superatomic"#,
                Zsh => r#"export HOME="$(setopt nonomatch; printf '%s' ~superatomic)""#,
                Fish => r#"set -gx HOME "$(printf '%s' ~superatomic)""#,
            },
        )
    }

    #[test]
    fn test_convert_character_escapes() {
        assert_convert(
            // language=TOML
            indoc! {r#"
                MESSAGE = '''\$() is literal, and $(echo '\)') is escaped.'''
                FAVORITE_CHARACTER = '\\'
            "#},
            indexmap! {
                "MESSAGE".into() => General(EnvVariableValue::String(
                    r"\$() is literal, and $(echo '\)') is escaped.".into()
                )),
                "FAVORITE_CHARACTER".into() => General(EnvVariableValue::String(r"\\".into())),
            },
            // language=sh
            hashmap! {
                Bash => indoc!(r#"
                    export MESSAGE='$() is literal, and '"$(eval 'echo '"'"')'"'"'')"' is escaped.'
                    export FAVORITE_CHARACTER='\'
                "#),
                Zsh => indoc!(r#"
                    export MESSAGE='$() is literal, and '"$(eval 'echo '"'"')'"'"'')"' is escaped.'
                    export FAVORITE_CHARACTER='\'
                "#),
                Fish => indoc!(r#"
                    set -gx MESSAGE '$() is literal, and '"$(eval 'echo \')\'')"' is escaped.'
                    set -gx FAVORITE_CHARACTER '\\'
                "#),
            },
        )
    }

    #[test]
    fn test_convert_escaping_quotes() {
        assert_convert(
            // language=TOML
            "MESSAGE = '''I 'love' books'''",
            indexmap! {
                "MESSAGE".into() => General(EnvVariableValue::String(r"I 'love' books".into())),
            },
            // language=sh
            hashmap! {
                Bash => r#"export MESSAGE='I '"'"'love'"'"' books'"#,
                Zsh => r#"export MESSAGE='I '"'"'love'"'"' books'"#,
                Fish => r"set -gx MESSAGE 'I \'love\' books'",
            },
        )
    }

    #[test]
    fn test_convert_everything() {
        assert_convert(
            // language=TOML
            indoc! {r#"
                # A collection of random things for testing.
                FOO = 'bar'
                BAZ.zsh = 'zž'
                BAZ.fish = ['gone', '$fishing']
                BAZ._ = '~other'
                ARRAY_TEST = [['$home', 'alone']]
                NOTHING_CHANGES = ['$home', 'alone']
                TTY = '$(tty)'
                THE_ECHO = '$(echo "\)")'
                XSHE_IS_THE_BEST = true # look, idk.
                # Return to poluting the home directory in bash
                XDG_CONFIG_HOME.bash = false
            "#},
            indexmap! {
                "FOO".into() => General(EnvVariableValue::String("bar".into())),
                "BAZ".into() => Specific(indexmap! {
                    "zsh".into() => EnvVariableValue::String("zž".into()),
                    "fish".into() => EnvVariableValue::Path(vec!["gone".into(), "$fishing".into()]),
                    "_".into() => EnvVariableValue::String("~other".into()),
                }),
                "ARRAY_TEST".into() => General(EnvVariableValue::Array(vec![
                    "$home".into(),
                    "alone".into(),
                ])),
                "NOTHING_CHANGES".into() => General(EnvVariableValue::Path(vec![
                    "$home".into(),
                    "alone".into(),
                ])),
                "TTY".into() => General(EnvVariableValue::String("$(tty)".into())),
                "THE_ECHO".into() => General(EnvVariableValue::String(r#"$(echo "\)")"#.into())),
                "XSHE_IS_THE_BEST".into() => General(EnvVariableValue::Set(true)),
                "XDG_CONFIG_HOME".into() => Specific(indexmap! {
                    "bash".into() => EnvVariableValue::Set(false),
                }),
            },
            // language=sh
            hashmap! {
                Bash => indoc! (r#"
                    export FOO='bar'
                    export BAZ=~other
                    export ARRAY_TEST="$home":'alone'
                    export NOTHING_CHANGES="$home":'alone'
                    export TTY="$(eval 'tty')"
                    export THE_ECHO="$(eval 'echo ")"')"
                    export XSHE_IS_THE_BEST=1
                    unset -v XDG_CONFIG_HOME
                "#),
                Zsh => indoc! (r#"
                    export FOO='bar'
                    export BAZ='zž'
                    export ARRAY_TEST="$home":'alone'
                    export NOTHING_CHANGES="$home":'alone'
                    export TTY="$(eval 'tty')"
                    export THE_ECHO="$(eval 'echo ")"')"
                    export XSHE_IS_THE_BEST=1
                "#),
                Fish => indoc! (r#"
                    set -gx FOO 'bar'
                    set -gx --path BAZ 'gone' "$fishing"
                    set -gx --unpath ARRAY_TEST "$home" 'alone'
                    set -gx --path NOTHING_CHANGES "$home" 'alone'
                    set -gx TTY "$(eval 'tty')"
                    set -gx THE_ECHO "$(eval 'echo ")"')"
                    set -gx XSHE_IS_THE_BEST 1
                "#),
            },
        )
    }
}
