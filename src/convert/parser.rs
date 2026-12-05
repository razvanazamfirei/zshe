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
use std::borrow::Cow;

#[derive(Debug, Eq, PartialEq)]
pub(super) enum Part<'a> {
    Literal(Cow<'a, str>),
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

fn diagnostic(input: &str, offset: usize, message: &str) -> String {
    let prefix = &input[..offset];
    let line = prefix.bytes().filter(|&c| c == b'\n').count() + 1;
    let column = prefix.rsplit('\n').next().unwrap_or("").chars().count() + 1;
    format!("{message} at value line {line}, column {column}")
}

#[derive(Clone, Copy)]
enum TextMode {
    Literal,
    Command,
}

/// Advance to the next expansion or closing parenthesis. Copy only when removing escapes.
fn take_text<'a>(key: &str, input: &'a str, pos: &mut usize, mode: TextMode) -> Cow<'a, str> {
    let terminator = match mode {
        TextMode::Literal => '$',
        TextMode::Command => ')',
    };
    let mut start = *pos;
    let mut decoded = String::new();
    loop {
        let Some(skip) = input[*pos..].find(['\\', terminator]) else {
            *pos = input.len();
            break;
        };
        *pos += skip;
        let marker = *pos;
        let next = input[marker + 1..].chars().next();
        if input.as_bytes()[marker] == terminator as u8 {
            if matches!(mode, TextMode::Command)
                || next.is_some_and(|c| c == '(' || c == '{' || name_char(c))
            {
                break;
            }
            log::warn!(
                "{key}: {}",
                diagnostic(
                    input,
                    marker,
                    "Expected a variable name or command after '$'"
                )
            );
        } else if let Some(c) = next {
            let escaped = c == '\\'
                || match mode {
                    TextMode::Literal => matches!(c, '$' | '~'),
                    TextMode::Command => matches!(c, '(' | ')'),
                };
            if escaped {
                decoded.push_str(&input[start..marker]);
                start = marker + 1;
            } else {
                log::warn!(
                    "{key}: {}",
                    diagnostic(input, marker, "Unrecognized backslash escape")
                );
            }
        } else {
            log::warn!("{key}: {}", diagnostic(input, marker, "Trailing backslash"));
        }
        *pos = marker + 1 + next.map_or(0, char::len_utf8);
    }
    let tail = &input[start..*pos];
    if decoded.is_empty() {
        Cow::Borrowed(tail)
    } else {
        decoded.push_str(tail);
        Cow::Owned(decoded)
    }
}

pub(super) fn parse_value<'a>(
    key: &str,
    input: &'a str,
    mut emit: impl FnMut(Part<'a>),
) -> Result<(), String> {
    let mut pos = 0;
    let mut emitted = false;
    if let Some(rest) = input.strip_prefix('~') {
        // Keep the slash in a native ~/ prefix so it can be emitted outside shell quotes.
        pos = if rest.starts_with('/') {
            2
        } else {
            1 + name_len(rest)
        };
        emit(Part::Tilde(&input[..pos]));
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
            _ => {
                let braced = input.as_bytes()[pos] == b'{';
                if braced {
                    pos += 1;
                }
                let start = pos;
                pos += name_len(&input[pos..]);
                let name = &input[start..pos];
                if braced {
                    match input.as_bytes().get(pos) {
                        Some(b'}') => pos += 1,
                        None => return Err(diagnostic(input, dollar, "Unclosed shell variable")),
                        _ => {
                            return Err(diagnostic(
                                input,
                                pos,
                                "Invalid character in shell variable",
                            ));
                        }
                    }
                }
                if name.is_empty() {
                    continue;
                }
                Part::Variable(name)
            }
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
        parse_value("TEST", input, |part| parts.push(part)).unwrap();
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
            vec![Tilde("~superatomic"), Literal("/.config/xshe.toml".into())],
        )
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
