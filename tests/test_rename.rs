use crate::workdir::Workdir;

#[test]
fn rename() {
    let wrk = Workdir::new("rename");
    wrk.create(
        "in.csv",
        vec![
            svec!["R", "S"],
            svec!["1", "b"],
            svec!["2", "a"],
            svec!["3", "d"],
        ],
    );

    let mut cmd = wrk.command("rename");
    cmd.arg("cola,colb").arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["cola", "colb"],
        svec!["1", "b"],
        svec!["2", "a"],
        svec!["3", "d"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn rename_generic() {
    let wrk = Workdir::new("rename_generic");
    wrk.create(
        "in.csv",
        vec![
            svec!["R", "S"],
            svec!["1", "b"],
            svec!["2", "a"],
            svec!["3", "d"],
        ],
    );

    let mut cmd = wrk.command("rename");
    cmd.arg("_all_generic").arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["_col_1", "_col_2"],
        svec!["1", "b"],
        svec!["2", "a"],
        svec!["3", "d"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn rename_noheaders() {
    let wrk = Workdir::new("rename_noheaders");
    wrk.create(
        "in.csv",
        vec![svec!["1", "b"], svec!["2", "a"], svec!["3", "d"]],
    );

    let mut cmd = wrk.command("rename");
    cmd.arg("cola,colb").arg("--no-headers").arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["cola", "colb"],
        svec!["1", "b"],
        svec!["2", "a"],
        svec!["3", "d"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn rename_noheaders_generic() {
    let wrk = Workdir::new("rename_noheaders_generic");
    wrk.create(
        "in.csv",
        vec![svec!["1", "b"], svec!["2", "a"], svec!["3", "d"]],
    );

    let mut cmd = wrk.command("rename");
    cmd.arg("_ALL_Generic").arg("--no-headers").arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["_col_1", "_col_2"],
        svec!["1", "b"],
        svec!["2", "a"],
        svec!["3", "d"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn rename_pairs() {
    let wrk = Workdir::new("rename_pairs");
    wrk.create(
        "in.csv",
        vec![
            svec!["R", "S", "T"],
            svec!["1", "b", "x"],
            svec!["2", "a", "y"],
            svec!["3", "d", "z"],
        ],
    );

    let mut cmd = wrk.command("rename");
    cmd.arg("--pairwise").arg("R,cola,S,colb").arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["cola", "colb", "T"],
        svec!["1", "b", "x"],
        svec!["2", "a", "y"],
        svec!["3", "d", "z"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn rename_pairs_single() {
    let wrk = Workdir::new("rename_pairs_single");
    wrk.create(
        "in.csv",
        vec![
            svec!["R", "S"],
            svec!["1", "b"],
            svec!["2", "a"],
            svec!["3", "d"],
        ],
    );

    let mut cmd = wrk.command("rename");
    cmd.arg("--pairwise").arg("R,cola").arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["cola", "S"],
        svec!["1", "b"],
        svec!["2", "a"],
        svec!["3", "d"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn rename_pairs_multiple() {
    let wrk = Workdir::new("rename_pairs_multiple");
    wrk.create(
        "in.csv",
        vec![
            svec!["A", "B", "C", "D"],
            svec!["1", "2", "3", "4"],
            svec!["5", "6", "7", "8"],
        ],
    );

    let mut cmd = wrk.command("rename");
    cmd.arg("--pairwise").arg("A,alpha,C,gamma").arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["alpha", "B", "gamma", "D"],
        svec!["1", "2", "3", "4"],
        svec!["5", "6", "7", "8"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn rename_pairs_no_match() {
    let wrk = Workdir::new("rename_pairs_no_match");
    wrk.create(
        "in.csv",
        vec![
            svec!["R", "S"],
            svec!["1", "b"],
            svec!["2", "a"],
            svec!["3", "d"],
        ],
    );

    let mut cmd = wrk.command("rename");
    cmd.arg("X,cola,Y,colb").arg("in.csv");

    let got = cmd.output().unwrap();
    assert!(!got.status.success());
    let stderr = String::from_utf8_lossy(&got.stderr);
    assert_eq!(
        stderr,
        "usage error: The length of the CSV headers (2) is different from the provided one (4).\n"
    );
}

#[test]
fn rename_pairs_fallback_to_original() {
    let wrk = Workdir::new("rename_pairs_fallback");
    wrk.create(
        "in.csv",
        vec![
            svec!["R", "S"],
            svec!["1", "b"],
            svec!["2", "a"],
            svec!["3", "d"],
        ],
    );

    let mut cmd = wrk.command("rename");
    cmd.arg("cola,colb,colc").arg("in.csv");

    let got = cmd.output().unwrap();
    assert!(!got.status.success());
    let stderr = String::from_utf8_lossy(&got.stderr);
    assert_eq!(
        stderr,
        "usage error: The length of the CSV headers (2) is different from the provided one (3).\n"
    );
}

#[test]
fn rename_issue_2908_fixed_behavior() {
    let wrk = Workdir::new("rename_issue_2908_fixed_behavior");
    wrk.create(
        "in.csv",
        vec![
            svec!["id", "dob"],
            svec!["1", "1990-01-01"],
            svec!["2", "1991-02-02"],
        ],
    );

    let mut cmd = wrk.command("rename");
    cmd.arg("id,birthdate").arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["id", "birthdate"],
        svec!["1", "1990-01-01"],
        svec!["2", "1991-02-02"],
    ];
    // this is the desired default behavior that fixes #2908
    assert_eq!(got, expected);
}

#[test]
fn rename_pairwise_flag() {
    let wrk = Workdir::new("rename_pairwise_flag");
    wrk.create(
        "in.csv",
        vec![
            svec!["id", "dob"],
            svec!["1", "1990-01-01"],
            svec!["2", "1991-02-02"],
        ],
    );

    let mut cmd = wrk.command("rename");
    cmd.arg("--pairwise").arg("id,birthdate").arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["birthdate", "dob"],
        svec!["1", "1990-01-01"],
        svec!["2", "1991-02-02"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn rename_pairwise_quoted_names() {
    let wrk = Workdir::new("rename_pairwise_quoted_names");
    wrk.create(
        "in.csv",
        vec![svec!["id", "Name, full", "dob"], svec!["1", "Ann", "1990"]],
    );

    let mut cmd = wrk.command("rename");
    cmd.arg("--pairwise")
        .arg(r#""Name, full",name,"dob","birth, date""#)
        .arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["id", "name", "birth, date"],
        svec!["1", "Ann", "1990"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn rename_pairwise_no_match() {
    let wrk = Workdir::new("rename_pairwise_no_match");
    wrk.create("in.csv", vec![svec!["id", "dob"], svec!["1", "1990-01-01"]]);

    // "ID" is not a column. This must not fall back to renaming both columns by position.
    let mut cmd = wrk.command("rename");
    cmd.arg("--pairwise").arg("ID,birthdate").arg("in.csv");

    let got = cmd.output().unwrap();
    assert!(!got.status.success());
    assert!(got.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&got.stderr),
        "usage error: None of the old column names given with --pairwise were found in the CSV \
         headers.\n"
    );
}

#[test]
fn rename_pairwise_odd_number() {
    let wrk = Workdir::new("rename_pairwise_odd_number");
    wrk.create("in.csv", vec![svec!["id", "dob"], svec!["1", "1990-01-01"]]);

    let mut cmd = wrk.command("rename");
    cmd.arg("--pairwise").arg("id,key,dob").arg("in.csv");

    let got = cmd.output().unwrap();
    assert!(!got.status.success());
    assert_eq!(
        String::from_utf8_lossy(&got.stderr),
        "usage error: Invalid number of arguments for pair-based renaming. Expected even number \
         of values, got 3.\n"
    );
}

#[test]
fn rename_pairwise_multiline() {
    let wrk = Workdir::new("rename_pairwise_multiline");
    wrk.create("in.csv", vec![svec!["id", "dob"], svec!["1", "1990-01-01"]]);

    // the second line must not be silently ignored
    let mut cmd = wrk.command("rename");
    cmd.arg("--pairwise")
        .arg("id,key\ndob,birthdate")
        .arg("in.csv");

    let got = cmd.output().unwrap();
    assert!(!got.status.success());
    assert!(got.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&got.stderr),
        "usage error: The --pairwise names must be on a single line. Separate them with commas.\n"
    );
}

#[test]
fn rename_pairwise_no_headers() {
    let wrk = Workdir::new("rename_pairwise_no_headers");
    wrk.create("in.csv", vec![svec!["1", "1990-01-01"]]);

    // the pair must not be inserted as the header row
    let mut cmd = wrk.command("rename");
    cmd.arg("--pairwise")
        .arg("--no-headers")
        .arg("id,key")
        .args(["--output", "out.csv"])
        .arg("in.csv");

    let got = cmd.output().unwrap();
    assert!(!got.status.success());
    assert_eq!(
        String::from_utf8_lossy(&got.stderr),
        "usage error: --pairwise needs a header row, but headers are turned off (by --no-headers, \
         QSV_NO_HEADERS or QSV_TOGGLE_HEADERS).\n"
    );
    assert!(!wrk.path("out.csv").exists());
}

#[test]
fn rename_pairwise_no_headers_envvars() {
    let wrk = Workdir::new("rename_pairwise_no_headers_envvars");
    wrk.create("in.csv", vec![svec!["1", "1990-01-01"]]);

    // "1" is data, not a column name
    for envvar in ["QSV_NO_HEADERS", "QSV_TOGGLE_HEADERS"] {
        let mut cmd = wrk.command("rename");
        cmd.env(envvar, "1")
            .arg("--pairwise")
            .arg("1,key")
            .arg("in.csv");

        let got = cmd.output().unwrap();
        assert!(!got.status.success(), "{envvar}");
        assert!(got.stdout.is_empty(), "{envvar}");
    }
}

#[test]
fn rename_pairwise_toggle_headers() {
    let wrk = Workdir::new("rename_pairwise_toggle_headers");
    wrk.create("in.csv", vec![svec!["id", "dob"], svec!["1", "1990-01-01"]]);

    // with QSV_TOGGLE_HEADERS, --no-headers means that the CSV has headers
    let mut cmd = wrk.command("rename");
    cmd.env("QSV_TOGGLE_HEADERS", "1")
        .arg("--pairwise")
        .arg("--no-headers")
        .arg("id,key")
        .arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["key", "dob"], svec!["1", "1990-01-01"]];
    assert_eq!(got, expected);
}

#[test]
fn rename_pairwise_partial_match_warns() {
    let wrk = Workdir::new("rename_pairwise_partial_match_warns");
    wrk.create("in.csv", vec![svec!["id", "dob"], svec!["1", "1990-01-01"]]);

    let mut cmd = wrk.command("rename");
    cmd.arg("--pairwise")
        .arg(r#"id,key,DOB,birthdate,"Name, full",name"#)
        .arg("in.csv");

    let got = cmd.output().unwrap();
    assert!(got.status.success());
    assert_eq!(
        String::from_utf8_lossy(&got.stdout),
        "key,dob\n1,1990-01-01\n"
    );
    assert_eq!(
        String::from_utf8_lossy(&got.stderr),
        "Warning: --pairwise columns not found, skipped: \"DOB\", \"Name, full\"\n"
    );
}

#[test]
fn rename_pairwise_full_match_no_warning() {
    let wrk = Workdir::new("rename_pairwise_full_match_no_warning");
    wrk.create("in.csv", vec![svec!["id", "dob"], svec!["1", "1990-01-01"]]);

    let mut cmd = wrk.command("rename");
    cmd.arg("--pairwise").arg("id,key").arg("in.csv");

    let got = cmd.output().unwrap();
    assert!(got.status.success());
    assert!(got.stderr.is_empty());
}

#[test]
fn rename_error_keeps_existing_output() {
    let wrk = Workdir::new("rename_error_keeps_existing_output");
    wrk.create("in.csv", vec![svec!["id", "dob"], svec!["1", "1990-01-01"]]);

    for args in [
        &["--pairwise", "missing,key"][..],
        &["a,b,c"][..],
        &["--no-headers", "a,b,c"][..],
    ] {
        wrk.create_from_string("out.csv", "keep me");

        let mut cmd = wrk.command("rename");
        cmd.args(args).args(["--output", "out.csv", "in.csv"]);

        let got = cmd.output().unwrap();
        assert!(!got.status.success(), "{args:?}");
        assert_eq!(
            std::fs::read_to_string(wrk.path("out.csv")).unwrap(),
            "keep me",
            "{args:?}"
        );
    }
}

#[test]
fn rename_no_headers_empty_input_empties_output() {
    let wrk = Workdir::new("rename_no_headers_empty_input_empties_output");
    wrk.create_from_string("in.csv", "");
    wrk.create_from_string("out.csv", "old output");

    let mut cmd = wrk.command("rename");
    cmd.args(["--no-headers", "a,b", "--output", "out.csv", "in.csv"]);

    wrk.assert_success(&mut cmd);
    assert_eq!(std::fs::read_to_string(wrk.path("out.csv")).unwrap(), "");
}
