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

//! Scan expansions in a TOML string. Offsets are UTF-8 byte boundaries.
use crate::cli::Shell;
use std::borrow::Cow;

#[derive(Debug, Eq, PartialEq)]
pub(super) enum Part<'a> {
    Literal(Cow<'a, str>),
    /// Text following the dollar sign in the generated shell reference.
    Variable(&'a str),
    Command(Cow<'a, str>),
    Tilde(&'a str),
}

fn name_char(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

fn name_len(text: &str) -> usize {
    text.find(|c| !name_char(c)).unwrap_or(text.len())
}

/// Keep a terminating slash outside quotes so the shell can expand the home directory.
fn tilde_prefix(input: &str) -> Option<&str> {
    let rest = input.strip_prefix('~')?;
    let end = if rest.starts_with(name_char) {
        rest.find(|c| !(name_char(c) || matches!(c, '-' | '.')))
            .unwrap_or(rest.len())
    } else {
        0
    };
    let slash = usize::from(rest[end..].starts_with('/'));
    Some(&input[..1 + end + slash])
}

fn diagnostic(input: &str, offset: usize, message: &str) -> String {
    let (line, column) = crate::structure::line_column(input, offset);
    format!("{message} at value line {line}, column {column}")
}

#[derive(Clone, Copy)]
enum TextMode {
    Literal,
    Command,
}

/// Advance to the next expansion or closing parenthesis. Copy only when removing escapes.
fn take_text<'a>(key: &str, input: &'a str, pos: &mut usize, mode: TextMode) -> Cow<'a, str> {
    let special: &[char] = match mode {
        TextMode::Literal => &['\\', '$'],
        TextMode::Command => &['\\', '(', ')'],
    };
    // Parentheses nested inside a command must close before the command does.
    let mut depth = 0;
    let mut start = *pos;
    let mut decoded = String::new();
    loop {
        let Some(skip) = input[*pos..].find(special) else {
            *pos = input.len();
            break;
        };
        *pos += skip;
        let marker = *pos;
        let next = input[marker + 1..].chars().next();
        match input.as_bytes()[marker] {
            b')' if depth == 0 => break,
            b'$' if next.is_some_and(|c| c == '(' || c == '{' || name_char(c)) => break,
            b'(' => depth += 1,
            b')' => depth -= 1,
            b'$' => log::warn!(
                "{key}: {}",
                diagnostic(
                    input,
                    marker,
                    "Expected a variable name or command after '$'"
                )
            ),
            _ => match next {
                Some(c)
                    if c == '\\'
                        || match mode {
                            TextMode::Literal => matches!(c, '$' | '~'),
                            TextMode::Command => matches!(c, '(' | ')'),
                        } =>
                {
                    decoded.push_str(&input[start..marker]);
                    start = marker + 1;
                    *pos += c.len_utf8();
                }
                Some(_) => log::warn!(
                    "{key}: {}",
                    diagnostic(input, marker, "Unrecognized backslash escape")
                ),
                None => log::warn!("{key}: {}", diagnostic(input, marker, "Trailing backslash")),
            },
        }
        *pos += 1;
    }
    let tail = &input[start..*pos];
    if decoded.is_empty() {
        Cow::Borrowed(tail)
    } else {
        decoded.push_str(tail);
        Cow::Owned(decoded)
    }
}

/// Return the reference to emit after `$`, preserving Bash and Zsh parameter syntax.
fn take_variable<'a>(shell: Shell, input: &'a str, pos: &mut usize) -> Result<&'a str, String> {
    let start = *pos;
    let rest = &input[start..];
    let Some(braced) = rest.strip_prefix('{') else {
        // Bash names are ASCII, so stop where Bash would stop.
        let len = match shell {
            Shell::Bash => rest
                .find(|c: char| !(c == '_' || c.is_ascii_alphanumeric()))
                .unwrap_or(rest.len()),
            Shell::Zsh | Shell::Fish => name_len(rest),
        };
        if len == 0 {
            return Err(diagnostic(
                input,
                start,
                "Invalid parameter name for this shell",
            ));
        }
        *pos += len;
        return Ok(&input[start..*pos]);
    };

    let name = &braced[..name_len(braced)];
    let end = start + 1 + name.len();
    let suffix_len = match &input.as_bytes()[end..] {
        [b'}', ..] => 1,
        [b'-', b'}', ..] => 2,
        [b':', b'-', b'}', ..] => 3,
        [] | [b'-'] | [b':'] | [b':', b'-'] => {
            return Err(diagnostic(input, start - 1, "Unclosed shell variable"));
        }
        _ => {
            return Err(diagnostic(
                input,
                end,
                "Invalid character in shell variable",
            ));
        }
    };
    *pos = end + suffix_len;
    if name.is_empty() {
        return Err(diagnostic(input, start, "Empty shell variable name"));
    }
    if shell == Shell::Fish {
        return Ok(name);
    }
    if !super::valid_name(name, shell) && !name.bytes().all(|c| c.is_ascii_digit()) {
        return Err(diagnostic(
            input,
            start + 1,
            "Invalid parameter name for this shell",
        ));
    }
    Ok(&input[start..*pos])
}

pub(super) fn parse_value<'a>(
    shell: Shell,
    key: &str,
    input: &'a str,
    mut emit: impl FnMut(Part<'a>),
) -> Result<(), String> {
    let mut pos = 0;
    let mut emitted = false;
    if let Some(prefix) = tilde_prefix(input) {
        pos = prefix.len();
        emit(Part::Tilde(prefix));
        emitted = true;
    }

    while pos < input.len() {
        let literal = take_text(key, input, &mut pos, TextMode::Literal);
        if !literal.is_empty() {
            emit(Part::Literal(literal));
            emitted = true;
        }
        if pos == input.len() {
            break;
        }
        let dollar = pos;
        pos += 1;
        let part = match input.as_bytes()[pos] {
            b'(' => {
                pos += 1;
                let command = take_text(key, input, &mut pos, TextMode::Command);
                if pos == input.len() {
                    return Err(diagnostic(input, dollar, "Unclosed shell command"));
                }
                pos += 1;
                if command.is_empty() {
                    continue;
                }
                Part::Command(command)
            }
            _ => Part::Variable(take_variable(shell, input, &mut pos)?),
        };
        emit(part);
        emitted = true;
    }
    if !emitted {
        emit(Part::Literal(Cow::Borrowed("")));
    }
    Ok(())
}

#[cfg(test)]
mod test_parsing {
    use super::*;
    use Part::*;

    fn assert_parses(input: &str, expected: Vec<Part<'_>>) {
        let mut parts = Vec::new();
        parse_value(Shell::Fish, "TEST", input, |part| parts.push(part)).unwrap();
        assert_eq!(parts, expected);
    }

    #[test]
    fn test_literal() {
        assert_parses("Hello World!", vec![Literal("Hello World!".into())])
    }

    #[test]
    fn test_variable() {
        assert_parses("${PATH}", vec![Variable("PATH")])
    }

    #[test]
    fn test_command() {
        assert_parses("$(tty)", vec![Command("tty".into())])
    }

    #[test]
    fn test_tilde_blank() {
        assert_parses(
            "~/.config/xshe.toml",
            vec![Tilde("~/"), Literal(".config/xshe.toml".into())],
        )
    }

    #[test]
    fn test_tilde_named() {
        assert_parses(
            "~superatomic/.config/xshe.toml",
            vec![Tilde("~superatomic/"), Literal(".config/xshe.toml".into())],
        )
    }

    #[test]
    fn test_tilde_named_with_dash_and_dot() {
        assert_parses("~team-docs.v2", vec![Tilde("~team-docs.v2")])
    }

    #[test]
    fn test_nested_command() {
        assert_parses(
            "$(echo $(date) (x))",
            vec![Command("echo $(date) (x)".into())],
        )
    }

    #[test]
    fn test_invalid_variable_names() {
        for (shell, input) in [
            (Shell::Bash, "$É"),
            (Shell::Bash, "${É}"),
            (Shell::Fish, "x${}y"),
            (Shell::Zsh, "${}"),
        ] {
            assert!(
                parse_value(shell, "TEST", input, |_| {}).is_err(),
                "{shell:?} {input}"
            );
        }
    }

    #[test]
    fn test_bash_variable_stops_at_non_ascii() {
        let mut parts = Vec::new();
        parse_value(Shell::Bash, "TEST", "$HOMEé", |part| parts.push(part)).unwrap();
        assert_eq!(parts, vec![Variable("HOME"), Literal("é".into())]);
    }

    #[test]
    fn test_multiple() {
        assert_parses(
            "The $(pwd) might be on the ${PATH}",
            vec![
                Literal("The ".into()),
                Command("pwd".into()),
                Literal(" might be on the ".into()),
                Variable("PATH"),
            ],
        )
    }

    #[test]
    fn test_lone_dollar_before_variable() {
        assert_parses("$$HOME", vec![Literal("$".into()), Variable("HOME")])
    }

    #[test]
    fn test_unclosed_variable_suffix() {
        for input in ["${HOME", "${HOME-", "${HOME:", "${HOME:-"] {
            let err = parse_value(Shell::Bash, "TEST", input, |_| {}).unwrap_err();
            assert!(err.starts_with("Unclosed shell variable"), "{input}: {err}");
        }
    }

    #[test]
    fn test_escape_dollar_sign() {
        assert_parses(r"\$(tty)", vec![Literal(r"$(tty)".into())])
    }

    #[test]
    fn test_escape_tilde() {
        assert_parses(r"\~", vec![Literal(r"~".into())])
    }

    #[test]
    fn test_escape_backslash() {
        assert_parses(r"$(echo '\\')", vec![Command(r"echo '\'".into())])
    }

    #[test]
    fn test_escape_bracket() {
        assert_parses(r"$(echo '\)')", vec![Command(r"echo ')'".into())])
    }

    #[test]
    fn test_escape_closing() {
        assert_parses(
            r"$(echo \)))",
            vec![Command("echo )".into()), Literal(")".into())],
        )
    }

    #[test]
    fn test_nesting() {
        // You shouldn't be able to nest special modes.
        assert_parses(r"$(echo ${$\(\)})", vec![Command("echo ${$()}".into())])
    }
}
