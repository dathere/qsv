use crate::{CsvRecord, workdir::Workdir};

fn compare_column(got: &[CsvRecord], expected: &[String], column: usize, skip_header: bool) {
    for (value, value_expected) in got
        .iter()
        .skip(usize::from(skip_header))
        .map(|row| &row[column])
        .zip(expected.iter())
    {
        assert_eq!(value, value_expected)
    }
}

fn example() -> Vec<Vec<String>> {
    vec![
        svec!["h1", "h2", "h3"],
        svec!["", "baz", "egg"],
        svec!["", "foo", ""],
        svec!["abc", "baz", "foo"],
        svec!["", "baz", "egg"],
        svec!["zap", "baz", "foo"],
        svec!["bar", "foo", ""],
        svec!["bongo", "foo", ""],
        svec!["", "foo", "jar"],
        svec!["", "baz", "jar"],
        svec!["", "foo", "jar"],
    ]
}

#[test]
fn fill_forward() {
    let wrk = Workdir::new("fill_forward");
    wrk.create("in.csv", example());

    let mut cmd = wrk.command("fill");
    cmd.arg("--").arg("1").arg("in.csv");

    let got: Vec<CsvRecord> = wrk.read_stdout(&mut cmd);

    // Filled target column
    let expected = svec![
        "", "", "abc", "abc", "zap", "bar", "bongo", "bongo", "bongo", "bongo"
    ];
    compare_column(&got, &expected, 0, true);

    // Left non-target column alone
    let expected = svec!["egg", "", "foo", "egg", "foo", "", "", "jar", "jar", "jar"];
    compare_column(&got, &expected, 2, true);
}

#[test]
fn fill_forward_both() {
    let wrk = Workdir::new("fill_forward");
    wrk.create("in.csv", example());

    let mut cmd = wrk.command("fill");
    cmd.arg("--").arg("1,3").arg("in.csv");

    let got: Vec<CsvRecord> = wrk.read_stdout(&mut cmd);

    // Filled target column
    let expected = svec![
        "", "", "abc", "abc", "zap", "bar", "bongo", "bongo", "bongo", "bongo"
    ];
    compare_column(&got, &expected, 0, true);

    let expected = svec![
        "egg", "egg", "foo", "egg", "foo", "foo", "foo", "jar", "jar", "jar"
    ];
    compare_column(&got, &expected, 2, true);
}

#[test]
fn fill_forward_groupby() {
    let wrk = Workdir::new("fill_forward_groupby").flexible(true);
    wrk.create("in.csv", example());

    let mut cmd = wrk.command("fill");
    cmd.args(vec!["-g", "2"]).arg("--").arg("1").arg("in.csv");

    let got: Vec<CsvRecord> = wrk.read_stdout(&mut cmd);
    let expected = svec![
        "", "", "abc", "abc", "zap", "bar", "bongo", "bongo", "zap", "bongo"
    ];
    compare_column(&got, &expected, 0, true);
}

#[test]
fn fill_first_groupby() {
    let wrk = Workdir::new("fill_first_groupby").flexible(true);
    wrk.create("in.csv", example());

    let mut cmd = wrk.command("fill");
    cmd.args(vec!["-g", "2"])
        .arg("--first")
        .arg("--")
        .arg("1")
        .arg("in.csv");

    let got: Vec<CsvRecord> = wrk.read_stdout(&mut cmd);
    let expected = svec![
        "", "", "abc", "abc", "zap", "bar", "bongo", "bar", "abc", "bar"
    ];
    compare_column(&got, &expected, 0, true);
}

#[test]
fn fill_first() {
    let wrk = Workdir::new("fill_first").flexible(true);
    wrk.create("in.csv", example());

    let mut cmd = wrk.command("fill");
    cmd.arg("--first").arg("--").arg("1").arg("in.csv");

    let got: Vec<CsvRecord> = wrk.read_stdout(&mut cmd);
    let expected = svec![
        "", "", "abc", "abc", "zap", "bar", "bongo", "abc", "abc", "abc"
    ];
    compare_column(&got, &expected, 0, true);
}

#[test]
fn fill_backfill() {
    let wrk = Workdir::new("fill_backfill").flexible(true);
    wrk.create("in.csv", example());

    let mut cmd = wrk.command("fill");
    cmd.arg("--backfill").arg("--").arg("1").arg("in.csv");

    let got: Vec<CsvRecord> = wrk.read_stdout(&mut cmd);
    let expected = svec![
        "abc", "abc", "abc", "abc", "zap", "bar", "bongo", "bongo", "bongo", "bongo"
    ];
    compare_column(&got, &expected, 0, true);
}

#[test]
fn fill_backfill_first() {
    let wrk = Workdir::new("fill_backfill").flexible(true);
    wrk.create("in.csv", example());

    let mut cmd = wrk.command("fill");
    cmd.arg("--backfill")
        .arg("--first")
        .arg("--")
        .arg("1")
        .arg("in.csv");

    let got: Vec<CsvRecord> = wrk.read_stdout(&mut cmd);
    let expected = svec![
        "abc", "abc", "abc", "abc", "zap", "bar", "bongo", "abc", "abc", "abc"
    ];
    compare_column(&got, &expected, 0, true);
}

#[test]
fn fill_forward_unsorted_selection() {
    // Regression: MapSelected used to assume selection indices were ascending,
    // so a reversed selection silently dropped some columns from the fill.
    let wrk = Workdir::new("fill_forward_unsorted_selection");
    wrk.create("in.csv", example());

    let mut cmd = wrk.command("fill");
    cmd.arg("--").arg("3,1").arg("in.csv");

    let got: Vec<CsvRecord> = wrk.read_stdout(&mut cmd);

    let expected_col0 = svec![
        "", "", "abc", "abc", "zap", "bar", "bongo", "bongo", "bongo", "bongo"
    ];
    compare_column(&got, &expected_col0, 0, true);

    let expected_col2 = svec![
        "egg", "egg", "foo", "egg", "foo", "foo", "foo", "jar", "jar", "jar"
    ];
    compare_column(&got, &expected_col2, 2, true);
}

#[test]
fn fill_forward_duplicate_selection() {
    // Regression: duplicate selection entries should not change fill output
    // (duplicates are deduped before processing).
    let wrk = Workdir::new("fill_forward_duplicate_selection");
    wrk.create("in.csv", example());

    let mut cmd = wrk.command("fill");
    cmd.arg("--").arg("1,1").arg("in.csv");

    let got: Vec<CsvRecord> = wrk.read_stdout(&mut cmd);
    let expected = svec![
        "", "", "abc", "abc", "zap", "bar", "bongo", "bongo", "bongo", "bongo"
    ];
    compare_column(&got, &expected, 0, true);
}

#[test]
fn fill_default_overrides_first() {
    // --default takes precedence over --first; the latter becomes a no-op.
    let wrk = Workdir::new("fill_default_overrides_first").flexible(true);
    wrk.create("in.csv", example());

    let mut cmd = wrk.command("fill");
    cmd.arg("--default")
        .arg("dat")
        .arg("--first")
        .arg("--")
        .arg("1")
        .arg("in.csv");

    let got: Vec<CsvRecord> = wrk.read_stdout(&mut cmd);
    let expected = svec![
        "dat", "dat", "abc", "dat", "zap", "bar", "bongo", "dat", "dat", "dat"
    ];
    compare_column(&got, &expected, 0, true);
}

#[test]
fn fill_backfill_multiple_columns() {
    // Regression: with several selected columns, each leading empty value must
    // get the first valid value of its own column, not the latest one memorized
    // by the time the buffered row is flushed.
    let wrk = Workdir::new("fill_backfill_multiple_columns");
    wrk.create(
        "in.csv",
        vec![
            svec!["a", "b"],
            svec!["", ""],
            svec!["a1", ""],
            svec!["", ""],
            svec!["a2", "b1"],
            svec!["", ""],
            svec!["a3", "b2"],
        ],
    );

    let mut cmd = wrk.command("fill");
    cmd.arg("--backfill").arg("--").arg("a,b").arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["a", "b"],
        svec!["a1", "b1"],
        svec!["a1", "b1"],
        svec!["a1", "b1"],
        svec!["a2", "b1"],
        svec!["a2", "b1"],
        svec!["a3", "b2"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn fill_backfill_multiple_columns_end_of_file() {
    // Rows still buffered at the end of the file (column b never has a value)
    // must also get the first valid value of column a.
    let wrk = Workdir::new("fill_backfill_multiple_columns_end_of_file");
    wrk.create(
        "in.csv",
        vec![
            svec!["a", "b"],
            svec!["", ""],
            svec!["a1", ""],
            svec!["", ""],
            svec!["a2", ""],
        ],
    );

    let mut cmd = wrk.command("fill");
    cmd.arg("--backfill").arg("--").arg("a,b").arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["a", "b"],
        svec!["a1", ""],
        svec!["a1", ""],
        svec!["a1", ""],
        svec!["a2", ""],
    ];
    assert_eq!(got, expected);
}

#[test]
fn fill_backfill_multiple_columns_groupby() {
    // Within each group, leading empty values get the first valid value of
    // their own column in that group. The groups are contiguous here so the
    // output order is the input order.
    let wrk = Workdir::new("fill_backfill_multiple_columns_groupby");
    wrk.create(
        "in.csv",
        vec![
            svec!["g", "a", "b"],
            svec!["x", "", ""],
            svec!["x", "a1", ""],
            svec!["x", "a2", "b1"],
            svec!["x", "", ""],
            svec!["y", "", ""],
            svec!["y", "c1", ""],
            svec!["y", "c2", ""],
        ],
    );

    let mut cmd = wrk.command("fill");
    cmd.args(["-g", "g"])
        .arg("--backfill")
        .arg("--")
        .arg("a,b")
        .arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["g", "a", "b"],
        svec!["x", "a1", "b1"],
        svec!["x", "a1", "b1"],
        svec!["x", "a2", "b1"],
        svec!["x", "a2", "b1"],
        svec!["y", "c1", ""],
        svec!["y", "c1", ""],
        svec!["y", "c2", ""],
    ];
    assert_eq!(got, expected);
}

#[test]
fn fill_backfill_groupby_without_values_order() {
    // Groups that never get a valid value are written at the end, in the order of
    // their first rows. Their order used to be random, and change on every run.
    let wrk = Workdir::new("fill_backfill_groupby_without_values_order");
    let mut rows = vec![svec!["g", "a"]];
    rows.extend((0..20).map(|g| vec![format!("g{g}"), String::new()]));
    wrk.create("in.csv", rows.clone());

    let mut cmd = wrk.command("fill");
    cmd.args(["-g", "g"])
        .arg("--backfill")
        .arg("--")
        .arg("a")
        .arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert_eq!(got, rows);
}

#[test]
fn fill_backfill_interleaved_groups_at_eof() {
    let wrk = Workdir::new("fill_backfill_interleaved_groups_at_eof");
    wrk.create(
        "in.csv",
        vec![
            svec!["g", "a", "id"],
            svec!["y", "", "1"],
            svec!["x", "", "2"],
            svec!["z", "value", "3"],
            svec!["y", "", "4"],
            svec!["x", "", "5"],
        ],
    );

    let mut cmd = wrk.command("fill");
    cmd.args(["-g", "g", "--backfill", "--", "a", "in.csv"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["g", "a", "id"],
        svec!["z", "value", "3"],
        svec!["y", "", "1"],
        svec!["y", "", "4"],
        svec!["x", "", "2"],
        svec!["x", "", "5"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn fill_backfill_group_pending_again_after_flush() {
    // An empty default disables forward fill, so y can start buffering again.
    let wrk = Workdir::new("fill_backfill_group_pending_again_after_flush");
    wrk.create(
        "in.csv",
        vec![
            svec!["g", "a", "id"],
            svec!["y", "", "1"],
            svec!["x", "", "2"],
            svec!["z", "", "3"],
            svec!["y", "value", "4"],
            svec!["y", "", "5"],
        ],
    );

    let mut cmd = wrk.command("fill");
    cmd.args(["-g", "g", "--backfill", "--default", ""])
        .args(["--", "a", "in.csv"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["g", "a", "id"],
        svec!["y", "", "1"],
        svec!["y", "value", "4"],
        svec!["x", "", "2"],
        svec!["z", "", "3"],
        svec!["y", "", "5"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn fill_backfill_first_multiple_columns() {
    // --first with --backfill was already right; keep it that way.
    let wrk = Workdir::new("fill_backfill_first_multiple_columns");
    wrk.create(
        "in.csv",
        vec![
            svec!["a", "b"],
            svec!["", ""],
            svec!["a1", ""],
            svec!["", ""],
            svec!["a2", "b1"],
            svec!["", ""],
        ],
    );

    let mut cmd = wrk.command("fill");
    cmd.arg("--backfill")
        .arg("--first")
        .arg("--")
        .arg("a,b")
        .arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["a", "b"],
        svec!["a1", "b1"],
        svec!["a1", "b1"],
        svec!["a1", "b1"],
        svec!["a2", "b1"],
        svec!["a1", "b1"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn fill_default() {
    let wrk = Workdir::new("fill_default").flexible(true);
    wrk.create("in.csv", example());

    let mut cmd = wrk.command("fill");
    cmd.arg("--default")
        .arg("dat")
        .arg("--")
        .arg("1")
        .arg("in.csv");

    let got: Vec<CsvRecord> = wrk.read_stdout(&mut cmd);
    let expected = svec![
        "dat", "dat", "abc", "dat", "zap", "bar", "bongo", "dat", "dat", "dat"
    ];
    compare_column(&got, &expected, 0, true);
}
