use crate::workdir::Workdir;

#[test]
#[cfg(target_family = "unix")]
fn foreach() {
    let wrk = Workdir::new("foreach");
    wrk.create(
        "data.csv",
        vec![svec!["name"], svec!["John"], svec!["Mary"]],
    );
    let mut cmd = wrk.command("foreach");
    cmd.arg("name")
        .arg("echo 'NAME = {}'")
        .arg("data.csv")
        .args(["--dry-run", "false"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["NAME = John"], svec!["NAME = Mary"]];
    assert_eq!(got, expected);
}

#[test]
fn foreach_dry_run() {
    let wrk = Workdir::new("foreach_dry_run");
    wrk.create(
        "data.csv",
        vec![svec!["name"], svec!["John"], svec!["Mary"]],
    );
    let mut cmd = wrk.command("foreach");
    cmd.arg("name").arg("echo 'NAME = {}'").arg("data.csv");

    let got: String = wrk.stdout(&mut cmd);
    let expected = r#"echo 'NAME = John'
echo 'NAME = Mary'"#;
    assert_eq!(got, expected);
}

#[test]
#[cfg(target_family = "unix")]
fn foreach_multiple_braces() {
    let wrk = Workdir::new("foreach");
    wrk.create(
        "data.csv",
        vec![svec!["name"], svec!["John"], svec!["Mary"]],
    );
    let mut cmd = wrk.command("foreach");
    cmd.arg("name")
        .arg("echo 'NAME = {}, {}, {}'")
        .arg("data.csv")
        .args(["--dry-run", "false"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["NAME = John", " John", " John"],
        svec!["NAME = Mary", " Mary", " Mary"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn foreach_multiple_braces_dry_run() {
    let wrk = Workdir::new("foreach");
    wrk.create(
        "data.csv",
        vec![svec!["name"], svec!["John"], svec!["Mary"]],
    );
    let mut cmd = wrk.command("foreach");
    cmd.arg("name")
        .arg("echo 'NAME = {}, {}, {}'")
        .arg("data.csv")
        .args(["--dry-run", "true"]);

    let got: String = wrk.stdout(&mut cmd);
    let expected = r#"echo 'NAME = John, John, John'
echo 'NAME = Mary, Mary, Mary'"#;
    assert_eq!(got, expected);
}

#[test]
#[cfg(target_family = "unix")]
fn foreach_special_chars_1171() {
    let wrk = Workdir::new("foreach_special_chars");
    wrk.create(
        "data.csv",
        vec![
            svec!["host"],
            svec!["omadhina.co.NA"],
            svec!["https://www.google.com"],
            svec!["www.apple.com"],
            svec!["https://civic-data-ecosystem.github.io"],
        ],
    );
    let mut cmd = wrk.command("foreach");
    cmd.arg("host")
        .arg("echo 'dig +short {} a'")
        .arg("data.csv")
        .args(["--dry-run", "false"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["dig +short omadhina.co.NA a"],
        svec!["dig +short https://www.google.com a"],
        svec!["dig +short www.apple.com a"],
        svec!["dig +short https://civic-data-ecosystem.github.io a"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn foreach_special_chars_1171_dry_run() {
    let wrk = Workdir::new("foreach_special_chars_dry_run");
    wrk.create(
        "data.csv",
        vec![
            svec!["host"],
            svec!["omadhina.co.NA"],
            svec!["https://www.google.com"],
            svec!["www.apple.com"],
            svec!["https://civic-data-ecosystem.github.io"],
        ],
    );
    let mut cmd = wrk.command("foreach");
    cmd.arg("host")
        .arg("echo 'dig +short {} a'")
        .arg("data.csv")
        .args(["--dry-run", "true"]);

    let got: String = wrk.stdout(&mut cmd);
    let expected = r#"echo 'dig +short omadhina.co.NA a'
echo 'dig +short https://www.google.com a'
echo 'dig +short www.apple.com a'
echo 'dig +short https://civic-data-ecosystem.github.io a'"#;

    assert_eq!(got, expected);
}

#[test]
#[cfg(target_family = "unix")]
fn foreach_unify() {
    let wrk = Workdir::new("foreach_unify");
    wrk.create(
        "data.csv",
        vec![svec!["name"], svec!["John"], svec!["Mary"]],
    );
    let mut cmd = wrk.command("foreach");
    cmd.arg("name")
        .arg("echo 'name,value\n{},1'")
        .arg("--unify")
        .arg("data.csv")
        .args(["--dry-run", "false"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["name", "value"],
        svec!["John", "1"],
        svec!["Mary", "1"],
    ];
    assert_eq!(got, expected);
}

#[test]
#[cfg(target_family = "unix")]
fn foreach_new_column() {
    let wrk = Workdir::new("foreach_nc");
    wrk.create(
        "data.csv",
        vec![svec!["name"], svec!["John"], svec!["Mary"]],
    );
    let mut cmd = wrk.command("foreach");
    cmd.arg("name")
        .arg("echo 'name,value\n{},1'")
        .arg("--unify")
        .arg("--new-column")
        .arg("current_value")
        .arg("data.csv")
        .args(["--dry-run", "false"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["name", "value", "current_value"],
        svec!["John", "1", "John"],
        svec!["Mary", "1", "Mary"],
    ];
    assert_eq!(got, expected);
}

#[test]
#[cfg(target_family = "unix")]
fn foreach_multiple_commands_with_shell_script() {
    let wrk = Workdir::new("foreach_multiple_commands_with_shell_script");
    wrk.create(
        "data.csv",
        vec![svec!["name"], svec!["John"], svec!["Mary"]],
    );
    wrk.create_from_string(
        "multiple_commands.sh",
        r#"REVERSED_NAME=$(echo $1 | rev)
echo $1 $REVERSED_NAME"#,
    );
    let mut cmd = wrk.command("foreach");
    cmd.arg("name")
        .arg("sh multiple_commands.sh {}")
        .arg("data.csv")
        .args(["--dry-run", "false"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["John nhoJ"], svec!["Mary yraM"]];
    assert_eq!(got, expected);
}

#[test]
fn foreach_multiple_commands_with_shell_script_dry_run() {
    let wrk = Workdir::new("foreach_multiple_commands_with_shell_script_dry_run");
    wrk.create(
        "data.csv",
        vec![svec!["name"], svec!["John"], svec!["Mary"]],
    );
    wrk.create_from_string(
        "multiple_commands.sh",
        r#"REVERSED_NAME=$(echo $1 | rev)
echo $1 $REVERSED_NAME"#,
    );
    let mut cmd = wrk.command("foreach");
    cmd.arg("name")
        .arg("sh multiple_commands.sh {}")
        .arg("data.csv");

    let got: String = wrk.stdout(&mut cmd);
    let expected = "sh multiple_commands.sh John\nsh multiple_commands.sh Mary";
    assert_eq!(got, expected);
}

#[test]
fn foreach_issue_2753() {
    let wrk = Workdir::new("foreach_issue_2753");
    wrk.create("data.csv", vec![svec!["a", "b"], svec!["1", "1/"]]);
    let mut cmd = wrk.command("foreach");
    cmd.arg("b").arg("echo {}test").arg("data.csv");

    let got: String = wrk.stdout(&mut cmd);
    let expected = r#"echo 1/test"#;
    assert_eq!(got, expected);

    let mut cmd = wrk.command("foreach");
    cmd.arg("b").arg(r#"echo {}/test"#).arg("data.csv");

    let got: String = wrk.stdout(&mut cmd);
    let expected = r#"echo 1//test"#;
    assert_eq!(got, expected);
}

#[test]
fn foreach_empty_command_errors() {
    // Whitespace-only commands used to panic at unwrap() on the splitter
    // result. Now they should be rejected up front with an IncorrectUsage
    // error and a non-zero exit, never panic.
    let wrk = Workdir::new("foreach_empty_command_errors");
    wrk.create("data.csv", vec![svec!["name"], svec!["John"]]);
    let mut cmd = wrk.command("foreach");
    cmd.arg("name").arg("   ").arg("data.csv");
    let output = cmd.output().unwrap();
    assert!(
        !output.status.success(),
        "expected non-zero exit, got: {:?}",
        output.status
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("cannot be empty"),
        "expected 'cannot be empty' in stderr, got: {stderr}"
    );
}

#[test]
fn foreach_multi_column_errors() {
    // foreach historically silently used only the first selected column when
    // the user passed multiple. Now it errors instead so the user notices.
    let wrk = Workdir::new("foreach_multi_column_errors");
    wrk.create("data.csv", vec![svec!["a", "b"], svec!["1", "2"]]);
    let mut cmd = wrk.command("foreach");
    cmd.arg("a,b").arg("echo {}").arg("data.csv");
    let output = cmd.output().unwrap();
    assert!(
        !output.status.success(),
        "expected non-zero exit, got: {:?}",
        output.status
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("single column"),
        "expected 'single column' in stderr, got: {stderr}"
    );
}

#[test]
fn foreach_dry_run_file_preserved_on_conflict() {
    // Regression: passing both --dry-run=<file> and --unify used to truncate
    // the file as a write-permission probe, then error out — leaving the
    // user's file empty. The cleanup defers file creation until after flag
    // validation, so the file should be untouched.
    let wrk = Workdir::new("foreach_dry_run_file_preserved_on_conflict");
    wrk.create("data.csv", vec![svec!["name"], svec!["John"]]);
    wrk.create_from_string("dryrun.txt", "preexisting content\n");

    let mut cmd = wrk.command("foreach");
    cmd.arg("name")
        .arg("echo {}")
        .arg("data.csv")
        .args(["--dry-run", "dryrun.txt"])
        .arg("--unify");
    wrk.assert_err(&mut cmd);

    let contents = std::fs::read_to_string(wrk.path("dryrun.txt")).unwrap();
    assert_eq!(
        contents, "preexisting content\n",
        "dry-run file was clobbered despite the conflicting flag"
    );
}

#[test]
#[cfg(target_family = "unix")]
fn foreach_child_failure_propagates() {
    // A child command that exits non-zero should cause foreach itself to
    // exit non-zero, but only AFTER still processing the remaining rows.
    // Row 1 fails; row 2 succeeds and writes to a side file. We verify both:
    // the run exits non-zero, and the side file shows row 2 ran — which
    // would not be the case if the loop bailed on the first failure.
    let wrk = Workdir::new("foreach_child_failure_propagates");
    wrk.create(
        "data.csv",
        vec![svec!["arg"], svec!["/no/such/path/abc123"], svec!["row2"]],
    );

    let touch_path = wrk.path("row2_ran.txt");
    let touch_path_str = touch_path.to_str().unwrap();
    wrk.create_from_string(
        "run.sh",
        &format!(
            r#"#!/bin/sh
if [ "$1" = "row2" ]; then
    echo "$1" >> '{touch_path_str}'
    exit 0
fi
cat "$1"
"#
        ),
    );
    std::process::Command::new("chmod")
        .arg("+x")
        .arg(wrk.path("run.sh"))
        .status()
        .unwrap();

    let mut cmd = wrk.command("foreach");
    cmd.arg("arg")
        .arg("sh run.sh {}")
        .arg("data.csv")
        .args(["--dry-run", "false"]);
    wrk.assert_err(&mut cmd);

    let contents = std::fs::read_to_string(&touch_path)
        .expect("row2_ran.txt should exist — row 2 should still have run after row 1 failed");
    assert!(
        contents.contains("row2"),
        "expected row 2 to have run after row 1 failed, file contents: {contents}"
    );
}

#[test]
#[cfg(target_family = "unix")]
fn foreach_empty_after_substitution_continues() {
    // If the templated command becomes empty after substitution at row N,
    // foreach should warn, mark the run as failed, and continue with the
    // remaining rows — same behaviour as a non-zero child exit.
    //
    // Row 1's value is "" so substitution produces an empty command (warn +
    // continue). Row 2's value points at a small shell script that writes
    // to a marker file; checking that file confirms the loop did not bail
    // out on row 1. Exit status, stderr, and the side effect are all
    // observed from a single command execution.
    let wrk = Workdir::new("foreach_empty_after_substitution_continues");

    let marker_path = wrk.path("row2_ran.txt");
    let marker_str = marker_path.to_str().unwrap();
    wrk.create_from_string(
        "run.sh",
        &format!(
            r#"#!/bin/sh
echo "ran" > '{marker_str}'
"#
        ),
    );
    std::process::Command::new("chmod")
        .arg("+x")
        .arg(wrk.path("run.sh"))
        .status()
        .unwrap();

    wrk.create("data.csv", vec![svec!["v"], svec![""], svec!["./run.sh"]]);

    let mut cmd = wrk.command("foreach");
    cmd.arg("v")
        .arg("{}")
        .arg("data.csv")
        .args(["--dry-run", "false"]);

    let output = cmd.output().unwrap();
    assert!(
        !output.status.success(),
        "expected non-zero exit, got: {:?}",
        output.status
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("empty after substitution"),
        "expected per-row warning in stderr, got: {stderr}"
    );
    let contents = std::fs::read_to_string(&marker_path).expect(
        "row2_ran.txt should exist — row 2 should still have run after row 1's empty command",
    );
    assert!(
        contents.contains("ran"),
        "expected marker contents, got: {contents}"
    );
}

#[test]
#[cfg(target_family = "unix")]
fn foreach_dollar_value_not_expanded() {
    // Regression for Copilot finding on PR #3757: replace_all with a raw
    // &[u8] replacer interprets `$1`, `$$`, `$name`, etc. as capture-group
    // references. Wrapping the value in NoExpand keeps the substitution
    // byte-for-byte literal.
    //
    // Without NoExpand, `$1` expands to "" (no capture group 1) and echo prints "price-".
    let wrk = Workdir::new("foreach_dollar_value_not_expanded");
    wrk.create("data.csv", vec![svec!["v"], svec!["price-$1"]]);
    let mut cmd = wrk.command("foreach");
    cmd.arg("v")
        .arg("echo {}")
        .arg("data.csv")
        .args(["--dry-run", "false"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["price-$1"]];
    assert_eq!(got, expected);
}

#[test]
fn foreach_dry_run_quoted_program_token() {
    // Regression for Copilot finding on PR #3757: the splitter regex allows
    // a quoted program token (e.g. `"echo"`). Strip outer quotes from the
    // program token the same way args are stripped, so the dry-run output
    // shows the bare program name and a real spawn would not look up a
    // path that still contains quote characters.
    let wrk = Workdir::new("foreach_dry_run_quoted_program_token");
    wrk.create("data.csv", vec![svec!["v"], svec!["alice"]]);
    let mut cmd = wrk.command("foreach");
    cmd.arg("v").arg(r#""echo" {}"#).arg("data.csv");

    let got: String = wrk.stdout(&mut cmd);
    assert_eq!(got, "echo alice");
}

// `rm {}` is the first example in the help. The value used to be split after substitution, so
// "my file.txt" became `rm my file.txt`: two other files were deleted and the listed one wasn't.
#[test]
#[cfg(target_family = "unix")]
fn foreach_value_with_spaces_is_one_argument() {
    let wrk = Workdir::new("foreach_value_with_spaces_is_one_argument");
    wrk.create("data.csv", vec![svec!["filename"], svec!["my file.txt"]]);
    for file in ["my file.txt", "my", "file.txt"] {
        wrk.create_from_string(file, "x");
    }

    let mut cmd = wrk.command("foreach");
    cmd.arg("filename")
        .arg("rm {}")
        .arg("data.csv")
        .args(["--dry-run", "false"]);
    wrk.assert_success(&mut cmd);

    assert!(!wrk.path("my file.txt").exists());
    assert!(wrk.path("my").exists());
    assert!(wrk.path("file.txt").exists());
}

#[test]
#[cfg(target_family = "unix")]
fn foreach_value_passed_unchanged() {
    let values = [
        "12:30",
        "a=b",
        "caf\u{e9}",
        "x@y.com",
        "it's",
        "say \"hi\" now",
        "' -rf '",
        "a;b|c&d",
        "{}",
    ];
    let wrk = Workdir::new("foreach_value_passed_unchanged");
    let mut rows = vec![svec!["v"]];
    rows.extend(values.iter().map(|v| svec![*v]));
    wrk.create("data.csv", rows);
    // one line per argument
    wrk.create_from_string("args.sh", "for arg in \"$@\"; do echo \"[$arg]\"; done\n");

    for template in ["sh args.sh {} end", "sh args.sh '{}' end"] {
        let mut cmd = wrk.command("foreach");
        cmd.arg("v")
            .arg(template)
            .arg("data.csv")
            .args(["--dry-run", "false"]);
        let got: String = wrk.stdout_on_success(&mut cmd);
        let expected = values
            .iter()
            .map(|v| format!("[{v}]\n[end]"))
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(got, expected, "template: {template}");
    }
}

#[test]
#[cfg(target_family = "unix")]
fn foreach_empty_program_does_not_run_next_argument() {
    let wrk = Workdir::new("foreach_empty_program_does_not_run_next_argument");
    wrk.create("data.csv", vec![svec!["v", "n"], svec!["", "1"]]);
    let mut cmd = wrk.command("foreach");
    cmd.arg("v")
        .arg("{} touch ran.txt")
        .arg("data.csv")
        .args(["--dry-run", "false"]);
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(stderr.contains("empty after substitution"), "{stderr}");
    assert!(!wrk.path("ran.txt").exists());
}

// When the whole command is `{}`, the column holds command lines, which are still split.
#[test]
fn foreach_value_is_the_command() {
    let wrk = Workdir::new("foreach_value_is_the_command");
    wrk.create("data.csv", vec![svec!["cmd"], svec!["echo 'a b' c"]]);
    let mut cmd = wrk.command("foreach");
    cmd.arg("cmd").arg("{}").arg("data.csv");
    let got: String = wrk.stdout_on_success(&mut cmd);
    assert_eq!(got, "echo 'a b' c");
}

// The empty value used to be left out, so "last" became the first argument.
#[test]
#[cfg(target_family = "unix")]
fn foreach_empty_value_is_an_empty_argument() {
    let wrk = Workdir::new("foreach_empty_value_is_an_empty_argument");
    wrk.create("data.csv", vec![svec!["v", "n"], svec!["", "1"]]);

    let mut cmd = wrk.command("foreach");
    cmd.arg("v")
        .arg("printf '[%s]' {} last")
        .arg("data.csv")
        .args(["--dry-run", "false"]);
    let got: String = wrk.stdout(&mut cmd);
    assert_eq!(got, "[][last]");
}

// A saved dry run has to do the same as the real run when it's used as a script.
#[test]
#[cfg(target_family = "unix")]
fn foreach_dry_run_file_runs_as_script() {
    let wrk = Workdir::new("foreach_dry_run_file_runs_as_script");
    wrk.create(
        "data.csv",
        vec![
            svec!["v"],
            svec!["my file.txt"],
            svec!["it's"],
            svec![""],
            svec!["$HOME `id` $(id)"],
            svec!["a; echo b > c & d | e"],
            svec!["*"],
            svec!["~"],
            svec!["#x"],
            svec!["say \"hi\" \\"],
            svec!["café"],
            svec!["two\nlines"],
            svec!["k=v"],
        ],
    );
    let command = r#"printf '[%s]' {} "a b" x{}y end"#;

    let mut cmd = wrk.command("foreach");
    cmd.args(["v", command, "data.csv", "--dry-run", "false"]);
    let real: String = wrk.stdout(&mut cmd);

    let mut cmd = wrk.command("foreach");
    cmd.args(["v", command, "data.csv", "--dry-run", "dryrun.sh"]);
    wrk.assert_success(&mut cmd);

    let mut sh = std::process::Command::new("sh");
    sh.arg("dryrun.sh").current_dir(wrk.path("."));
    let script: String = wrk.stdout(&mut sh);

    assert!(real.starts_with("[my file.txt][a b][xmy file.txty][end]"));
    assert_eq!(script, real);
}

#[test]
fn foreach_dry_run_quotes_only_when_needed() {
    let wrk = Workdir::new("foreach_dry_run_quotes_only_when_needed");
    wrk.create(
        "data.csv",
        vec![
            svec!["v"],
            svec!["file.txt"],
            svec!["my file.txt"],
            svec!["k=v"],
            svec![""],
        ],
    );
    let mut cmd = wrk.command("foreach");
    cmd.args(["v", "rm {}", "data.csv"]);

    let got: String = wrk.stdout(&mut cmd);
    assert_eq!(got, "rm file.txt\nrm 'my file.txt'\nrm k=v\nrm ''");

    // `A=b` as the program would be a variable assignment
    let mut cmd = wrk.command("foreach");
    cmd.args(["v", "{} x", "data.csv"]);
    let got = wrk.output(&mut cmd);
    assert!(String::from_utf8_lossy(&got.stdout).contains("'k=v' x"));
}
