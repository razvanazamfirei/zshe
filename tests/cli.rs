use std::io::Write;
use std::process::{Command, Output, Stdio};

fn zshe() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_zshe"));
    command.env_remove("ZSHE_CONFIG");
    command
}

fn stdout(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn empty_lists_and_skipped_assignments() {
    let run = |text| stdout(zshe().args(["fish", "--text", text]).output().unwrap());
    assert_eq!(
        run("PATHS = []\nLIST = [[]]"),
        "set -gx --path PATHS\nset -gx --unpath LIST\n"
    );
    assert_eq!(run("ONLY_BASH.bash = true"), "");
    assert_eq!(run(""), "");
    assert_eq!(
        run("LIST = [['$()', 'tail']]"),
        "set -gx --unpath LIST '' 'tail'\n"
    );
}

#[test]
fn rejects_invalid_configuration_before_writing_script() {
    for config in [
        "GOOD = true\nBAD = [['one'], 'two']",
        "'bad name' = true",
        "[shell.fish]\n'bad-name' = false",
    ] {
        let output = zshe().args(["fish", "-t", config]).output().unwrap();
        assert_eq!(output.status.code(), Some(exitcode::CONFIG));
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn invalid_toml_types_identify_the_key_and_source_position() {
    for (assignment, key, diagnostic) in [
        ("DATE = 2024-01-01", "DATE", "datetime at line 2, column 8"),
        ("PORT = 123", "PORT", "integer at line 2, column 8"),
        (
            "BAD.fish = [['é', 7]]",
            "BAD: fish",
            "integer at line 2, column 19",
        ),
        ("BAD = ['ok', ['bad']]", "BAD", "array at line 2, column 14"),
        (
            "BAD = [['ok'], 'bad']",
            "BAD",
            "string at line 2, column 16",
        ),
        (
            "[shell.zsh]\nBAD = 2.5",
            "shell: zsh: BAD",
            "float at line 3, column 7",
        ),
    ] {
        let config = format!("GOOD = true\n{assignment}");
        let output = zshe().args(["fish", "-t", &config]).output().unwrap();
        assert_eq!(output.status.code(), Some(exitcode::CONFIG), "{config}");
        assert!(output.stdout.is_empty(), "{config}");
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stderr.contains(&format!("{key}: expected")), "{stderr}");
        assert!(stderr.contains(diagnostic), "{stderr}");
    }
    let quoted = "DATE = '2024-01-01'\nPORT = '00123'";
    assert_eq!(
        stdout(zshe().args(["fish", "-t", quoted]).output().unwrap()),
        "set -gx DATE '2024-01-01'\nset -gx PORT '00123'\n"
    );
}

#[test]
fn selected_values_with_nul_bytes_fail_before_writing_script() {
    for (shell, assignment) in [
        ("bash", r#"BAD = "a\u0000b""#),
        ("zsh", r#"BAD = ["a", "\u0000"]"#),
        ("fish", r#"BAD.fish = [["a"], ["$(echo \u0000)"]]"#),
    ] {
        let config = format!("GOOD = true\n{assignment}");
        let output = zshe().args([shell, "-t", &config]).output().unwrap();
        assert_eq!(output.status.code(), Some(exitcode::DATAERR), "{config}");
        assert!(output.stdout.is_empty(), "{config}");
        assert!(
            String::from_utf8(output.stderr)
                .unwrap()
                .contains("BAD: shell values cannot contain a NUL byte")
        );
    }
}

#[test]
fn validates_names_for_the_selected_shell() {
    let config = "'ÉTÉ'.fish = true\n'9items'.fish = false";
    assert_eq!(
        stdout(zshe().args(["fish", "-t", config]).output().unwrap()),
        "set -gx ÉTÉ 1\nset -ge 9items\n"
    );
    assert_eq!(
        stdout(zshe().args(["bash", "-t", config]).output().unwrap()),
        ""
    );
    assert_eq!(
        zshe()
            .args(["bash", "-t", "'9items' = true"])
            .output()
            .unwrap()
            .status
            .code(),
        Some(exitcode::CONFIG)
    );
}

#[test]
fn explicit_inputs_override_config_environment_variable() {
    let mut cmd = zshe();
    cmd.env("ZSHE_CONFIG", "missing.toml")
        .args(["bash", "--text", "OK = true"]);
    assert_eq!(stdout(cmd.output().unwrap()), "export OK=1\n");

    for (args, config) in [
        (&["--pipe"][..], "missing.toml"),
        (&["--file=-"][..], "missing.toml"),
        (&[][..], "-"),
    ] {
        let mut child = zshe()
            .arg("fish")
            .args(args)
            .env("ZSHE_CONFIG", config)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(b"OK = true").unwrap();
        assert_eq!(stdout(child.wait_with_output().unwrap()), "set -gx OK 1\n");
    }
}

#[test]
fn malformed_expansion_names_the_variable_and_unicode_position() {
    let output = zshe()
        .args([
            "fish",
            "--text",
            "GOOD = true\nLINES = '''first\néé ${BAD!}'''",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(exitcode::DATAERR));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("LINES: Invalid character in shell variable at value line 2, column 9"),
        "{stderr}"
    );
}

#[test]
fn bash_and_zsh_reject_invalid_braced_parameter_names() {
    for shell in ["bash", "zsh"] {
        let output = zshe()
            .args([shell, "-t", "GOOD = true\nBAD = '${12things}'"])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(exitcode::DATAERR));
        assert!(output.stdout.is_empty());
        assert!(
            String::from_utf8(output.stderr)
                .unwrap()
                .contains("BAD: Invalid parameter name for this shell at value line 1, column 3")
        );
    }
}

#[test]
fn closed_output_pipe_exits_successfully() {
    let mut child = zshe()
        .args(["fish", "--pipe"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Close the reader before supplying input, so even a short script encounters a broken pipe.
    drop(child.stdout.take().unwrap());
    child.stdin.take().unwrap().write_all(b"OK = true").unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
}

#[cfg(unix)]
#[test]
fn default_file_uses_an_absolute_config_directory() {
    use std::{fs, path::Path};
    let home =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("zshe-home-{}", std::process::id()));
    fs::create_dir(&home).unwrap();
    for (location, value) in [(".config", "home"), ("relative", "override")] {
        let dir = home.join(location);
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("zshe.toml"), format!("SOURCE = '{value}'")).unwrap();
    }
    fs::write(home.join("zshe.toml"), "SOURCE = 'cwd'").unwrap();
    let relative = home.join("relative");
    let outputs = [Path::new(""), Path::new("relative"), relative.as_path()].map(|xdg| {
        zshe()
            .arg("bash")
            .current_dir(&home)
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", xdg)
            // An empty value counts as unset.
            .env("ZSHE_CONFIG", "")
            .output()
            .unwrap()
    });
    // Clean up before asserting so a failure does not leave the directory behind.
    fs::remove_dir_all(&home).unwrap();
    assert_eq!(
        outputs.map(stdout),
        [
            "export SOURCE='home'\n",
            "export SOURCE='home'\n",
            "export SOURCE='override'\n"
        ]
    );
}

#[test]
fn unknown_shell_keys_warn() {
    let output = zshe()
        .args([
            "bash",
            "-t",
            "HISTFILE.bsh = 'x'\nHISTFILE._ = 'y'\n[shell._]\nA = 'z'",
        ])
        .output()
        .unwrap();
    assert_eq!(stdout(output.clone()), "export HISTFILE='y'\n");
    let stderr = String::from_utf8(output.stderr).unwrap();
    for warning in [
        r#"HISTFILE: unknown shell "bsh""#,
        r#"shell: unknown shell "_""#,
    ] {
        assert!(stderr.contains(warning), "{stderr}");
    }
}

#[cfg(unix)]
mod shells {
    use super::*;

    const CONFIG: &str = r#"
        BASE = 'two words'
        ITEMPATH = [['$BASE', 'x:y', ''], [], ["O'Brien", '$(echo first; echo second)', '$(true)']]
        SEARCH = ['/new dir', '$SEARCH']
        LEGACY = 'initial'
        [shell.fish]
        LEGACY = [['$BASE', 'last']]
    "#;

    fn source(shell: &str, options: &[&str], setup: &str, config: &str, inspect: &str) -> String {
        let script = stdout(zshe().args([shell, "--text", config]).output().unwrap());
        let output = Command::new(shell)
            .args(options)
            .arg("-c")
            .arg(format!("{setup}\n{script}\n{inspect}"))
            .env_remove("BASH_ENV")
            .env("HOME", "/tmp/zshe's home")
            .env("SEARCH", "/a:/b")
            .output()
            .unwrap();
        stdout(output)
    }

    #[test]
    fn fish_preserves_list_boundaries_and_exports_paths() {
        let actual = source(
            "fish",
            &["--no-config"],
            "",
            CONFIG,
            r#"
            printf '%s\0' (count $ITEMPATH) $ITEMPATH (count $SEARCH) $SEARCH $LEGACY
            sh -c 'printf "%s\0" "$ITEMPATH" "$SEARCH"'
        "#,
        );
        let expected = [
            "6",
            "two words",
            "x:y",
            "",
            "O'Brien",
            "first\nsecond",
            "",
            "3",
            "/new dir",
            "/a",
            "/b",
            "two words",
            "last",
            "two words x:y  O'Brien first\nsecond ",
            "/new dir:/a:/b",
        ];
        assert_eq!(actual, expected.join("\0") + "\0");
    }

    #[test]
    fn bash_and_zsh_export_colon_joined_values() {
        let inspect = r#"sh -c 'printf "%s\0" "$ITEMPATH" "$SEARCH" "$LEGACY"'"#;
        for (shell, options) in [
            ("bash", &["--noprofile", "--norc"][..]),
            ("zsh", &["-f"][..]),
        ] {
            assert_eq!(
                source(shell, options, "", CONFIG, inspect),
                "two words:x:y::O'Brien:first\nsecond:\0/new dir:/a:/b\0initial\0",
                "{shell}"
            );
        }
    }

    #[test]
    fn home_expands_in_scalars_and_each_path_entry() {
        let config = r#"
            SUB = 'two words'
            CURRENT = '~'
            SEARCH = ['~', '~/quoted dir', '~/$SUB', '~/~literal', '\~']
            AFTER_EMPTY = '$()~'
        "#;
        let inspect = r#"sh -c 'printf "%s\n" "$CURRENT" "$SEARCH" "$AFTER_EMPTY"'"#;
        let home = "/tmp/zshe's home";
        for (shell, options) in [
            ("bash", &["--noprofile", "--norc"][..]),
            ("zsh", &["-f"][..]),
            ("fish", &["--no-config"][..]),
        ] {
            assert_eq!(
                source(shell, options, "", config, inspect),
                format!("{home}\n{home}:{home}/quoted dir:{home}/two words:{home}/~literal:~\n~\n"),
                "{shell}"
            );
        }
    }

    #[test]
    fn bash_and_zsh_preserve_parameters_and_functions_under_nounset() {
        let setup = r#"
            set -eu
            set -- one two three four five six seven eight nine ten
            unset -v ZSHE_MISSING zshe_function
            zshe_function() { printf 'kept'; }
            ZSHE_PRESENT='two words'
        "#;
        let config = r#"
            zshe_function = false
            TENTH = '${10}'
            BARE = '$10'
            OPTIONAL = ['${ZSHE_MISSING-}', '${ZSHE_PRESENT:-}', '${ZSHE_MISSING:-}']
        "#;
        let inspect = r#"printf '%s\n' "$TENTH" "$BARE" "$OPTIONAL"; zshe_function"#;
        for (shell, options, bare) in [
            ("bash", &["--noprofile", "--norc"][..], "one0"),
            ("zsh", &["-f"][..], "ten"),
        ] {
            assert_eq!(
                source(shell, options, setup, config, inspect),
                format!("ten\n{bare}\n:two words:\nkept"),
                "{shell}"
            );
        }
        assert_eq!(
            source(
                "fish",
                &["--no-config"],
                "set -e ZSHE_MISSING",
                "OPTIONAL = 'x${ZSHE_MISSING-}y'",
                "echo $OPTIONAL"
            ),
            "xy\n"
        );
    }

    #[test]
    fn bash_and_zsh_expand_named_homes_in_path_entries() {
        let config = r#"
            SUFFIX = '-suffix'
            LOCATIONS = ['', '~root', '~root/a b', '\~root', '~root$SUFFIX']
        "#;
        let inspect = r#"test "$LOCATIONS" = ":${root_home}:${root_home}/a b:~root:${root_home}-suffix" && echo ok"#;
        for (shell, options, script) in [
            (
                "bash",
                &["--noprofile", "--norc"][..],
                "export DIRS=~root:~root/'a b'\n",
            ),
            (
                "zsh",
                &["-f"][..],
                "export DIRS=\"$(setopt nonomatch; printf '%s' ~root)\":\"$(setopt nonomatch; printf '%s' ~root/)\"'a b'\n",
            ),
        ] {
            assert_eq!(
                stdout(
                    zshe()
                        .args([shell, "-t", "DIRS = ['~root', '~root/a b']"])
                        .output()
                        .unwrap()
                ),
                script
            );
            assert_eq!(
                source(shell, options, "root_home=~root", config, inspect),
                "ok\n",
                "{shell}"
            );
        }
        assert_eq!(
            source(
                "zsh",
                &["-f"],
                "hash -d 'team-docs.v2=/tmp/shared docs'",
                "DOCS = '~team-docs.v2/drafts'",
                "print -r -- \"$DOCS\""
            ),
            "/tmp/shared docs/drafts\n"
        );
        // An unknown name stays literal and does not abort the rest of the script.
        for (shell, options) in [
            ("bash", &["--noprofile", "--norc"][..]),
            ("zsh", &["-f"][..]),
        ] {
            assert_eq!(
                source(
                    shell,
                    options,
                    "",
                    "MISSING = ['~zshe-no-such-user/x', '~zshe-no-such-user']\nAFTER = 'set'",
                    r#"printf '%s\n' "$MISSING" "$AFTER""#
                ),
                "~zshe-no-such-user/x:~zshe-no-such-user\nset\n",
                "{shell}"
            );
        }
    }
}
