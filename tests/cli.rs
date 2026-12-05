use std::io::Write;
use std::process::{Command, Output, Stdio};

fn xshe() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_xshe"));
    command.env_remove("XSHE_CONFIG");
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
    let run = |text| stdout(xshe().args(["fish", "--text", text]).output().unwrap());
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
        let output = xshe().args(["fish", "-t", config]).output().unwrap();
        assert_eq!(output.status.code(), Some(exitcode::CONFIG));
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn validates_names_for_the_selected_shell() {
    let config = "'ÉTÉ'.fish = true\n'9items'.fish = false";
    assert_eq!(
        stdout(xshe().args(["fish", "-t", config]).output().unwrap()),
        "set -gx ÉTÉ 1\nset -ge 9items\n"
    );
    assert_eq!(
        stdout(xshe().args(["bash", "-t", config]).output().unwrap()),
        ""
    );
    assert_eq!(
        xshe()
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
    let mut cmd = xshe();
    cmd.env("XSHE_CONFIG", "missing.toml")
        .args(["bash", "--text", "OK = true"]);
    assert_eq!(stdout(cmd.output().unwrap()), "export OK=1\n");

    for (args, config) in [
        (&["--pipe"][..], "missing.toml"),
        (&["--file=-"][..], "missing.toml"),
        (&[][..], "-"),
    ] {
        let mut child = xshe()
            .arg("fish")
            .args(args)
            .env("XSHE_CONFIG", config)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(b"OK = true").unwrap();
        assert_eq!(stdout(child.wait_with_output().unwrap()), "set -gx OK 1\n");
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

    fn source(shell: &str, options: &[&str], inspect: &str) -> String {
        let script = stdout(xshe().args([shell, "--text", CONFIG]).output().unwrap());
        let output = Command::new(shell)
            .args(options)
            .arg("-c")
            .arg(format!("{script}\n{inspect}"))
            .env_remove("BASH_ENV")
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
                source(shell, options, inspect),
                "two words:x:y::O'Brien:first\nsecond:\0/new dir:/a:/b\0initial\0",
                "{shell}"
            );
        }
    }
}
