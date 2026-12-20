use crate::workdir::Workdir;

#[test]
fn pragmastat_onesample_basic() {
    let wrk = Workdir::new("pragmastat_onesample_basic");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--standalone").arg(&test_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // Header row
    assert_eq!(
        got[0],
        svec![
            "field",
            "n",
            "center",
            "spread",
            "center_lower",
            "center_upper",
            "spread_lower",
            "spread_upper",
        ]
    );

    // Verify latitude: deterministic values for center and center bounds
    let lat_row = got.iter().find(|r| r[0] == "latitude").unwrap();
    assert_eq!(lat_row[0], "latitude");
    assert_eq!(lat_row[1], "100");
    assert_eq!(lat_row[2], "42.3405"); // center
    assert_eq!(lat_row[3], "0.0259"); // spread
    assert_eq!(lat_row[4], "42.3272"); // center_lower (deterministic)
    assert_eq!(lat_row[5], "42.3503"); // center_upper (deterministic)
    // spread bounds are randomized (time-seeded RNG) and are a distribution-free interval
    // for the TRUE parameter, not for the sample point estimate. They are order statistics
    // of a random disjoint pairing (n/2 diffs), while spread is the Shamos estimator over
    // all C(n,2) diffs — so the interval is NOT guaranteed to contain spread. Only assert
    // what the algorithm actually guarantees.
    let spread_lower: f64 = lat_row[6]
        .parse()
        .expect("spread_lower should be non-empty");
    let spread_upper: f64 = lat_row[7]
        .parse()
        .expect("spread_upper should be non-empty");
    assert!(
        spread_lower <= spread_upper,
        "spread_lower ({spread_lower}) should be <= spread_upper ({spread_upper})"
    );
    assert!(
        spread_lower >= 0.0 && spread_upper.is_finite(),
        "spread bounds should be non-negative and finite ({spread_lower}, {spread_upper})"
    );

    // Verify longitude: deterministic center bounds, randomized spread bounds
    let lon_row = got.iter().find(|r| r[0] == "longitude").unwrap();
    assert_eq!(lon_row[1], "100");
    assert_eq!(lon_row[2], "-71.068"); // center
    assert_eq!(lon_row[3], "0.0249"); // spread
    assert_eq!(lon_row[4], "-71.0814"); // center_lower (deterministic)
    assert_eq!(lon_row[5], "-71.0587"); // center_upper (deterministic)
    let lon_spread_lower: f64 = lon_row[6]
        .parse()
        .expect("spread_lower should be non-empty");
    let lon_spread_upper: f64 = lon_row[7]
        .parse()
        .expect("spread_upper should be non-empty");
    assert!(
        lon_spread_lower <= lon_spread_upper,
        "spread_lower ({lon_spread_lower}) should be <= spread_upper ({lon_spread_upper})"
    );
    assert!(
        lon_spread_lower >= 0.0 && lon_spread_upper.is_finite(),
        "spread bounds should be non-negative and finite ({lon_spread_lower}, {lon_spread_upper})"
    );

    // Non-numeric columns should have n=0 and empty estimator cells
    let ontime_row = got.iter().find(|r| r[0] == "ontime").unwrap();
    assert_eq!(ontime_row[1], "0");
    assert!(
        ontime_row[2].is_empty(),
        "center should be empty for non-numeric"
    );
}

#[test]
fn pragmastat_onesample_select() {
    let wrk = Workdir::new("pragmastat_onesample_select");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--standalone")
        .arg("--select")
        .arg("latitude,longitude")
        .arg(&test_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // Header + 2 data rows (latitude, longitude)
    assert_eq!(got.len(), 3);
    assert_eq!(got[1][0], "latitude");
    assert_eq!(got[2][0], "longitude");
}

#[test]
fn pragmastat_onesample_custom_misrate() {
    let wrk = Workdir::new("pragmastat_onesample_custom_misrate");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Run with default misrate (0.001)
    let mut cmd_default = wrk.command("pragmastat");
    cmd_default
        .arg("--standalone")
        .arg("--select")
        .arg("latitude")
        .arg(&test_file);
    let got_default: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_default);

    // Run with stricter misrate (1e-6)
    let mut cmd_strict = wrk.command("pragmastat");
    cmd_strict
        .arg("--standalone")
        .arg("--select")
        .arg("latitude")
        .arg("--misrate")
        .arg("0.000001")
        .arg(&test_file);
    let got_strict: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_strict);

    // center_lower is at index 4, center_upper at index 5
    let default_row = &got_default[1];
    let strict_row = &got_strict[1];

    assert!(
        !default_row[4].is_empty(),
        "center_lower with default misrate"
    );
    assert!(
        !strict_row[4].is_empty(),
        "center_lower with strict misrate"
    );

    // Stricter misrate => wider bounds => lower center_lower, higher center_upper
    let default_lower: f64 = default_row[4].parse().unwrap();
    let strict_lower: f64 = strict_row[4].parse().unwrap();
    let default_upper: f64 = default_row[5].parse().unwrap();
    let strict_upper: f64 = strict_row[5].parse().unwrap();

    assert!(
        strict_lower <= default_lower,
        "stricter misrate should give lower or equal lower bound: {strict_lower} <= \
         {default_lower}"
    );
    assert!(
        strict_upper >= default_upper,
        "stricter misrate should give higher or equal upper bound: {strict_upper} >= \
         {default_upper}"
    );
}

#[test]
fn pragmastat_twosample_basic() {
    let wrk = Workdir::new("pragmastat_twosample_basic");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--twosample")
        .arg("--select")
        .arg("latitude,longitude")
        .arg(&test_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // Header row
    assert_eq!(
        got[0],
        svec![
            "field_x",
            "field_y",
            "n_x",
            "n_y",
            "shift",
            "ratio",
            "disparity",
            "shift_lower",
            "shift_upper",
            "ratio_lower",
            "ratio_upper",
            "disparity_lower",
            "disparity_upper",
        ]
    );

    // Single pair: latitude vs longitude
    assert_eq!(got.len(), 2);
    let row = &got[1];
    assert_eq!(row[0], "latitude");
    assert_eq!(row[1], "longitude");
    assert_eq!(row[2], "100");
    assert_eq!(row[3], "100");
    // estimators
    assert_eq!(row[4], "113.4114"); // shift
    assert!(
        row[5].is_empty(),
        "ratio should be empty (longitude is negative)"
    );
    assert_eq!(row[6], "4465.0157"); // disparity (deterministic)
    // bounds: shift bounds are deterministic
    assert_eq!(row[7], "113.3964"); // shift_lower
    assert_eq!(row[8], "113.4205"); // shift_upper
    // ratio bounds are empty (ratio was empty)
    assert!(row[9].is_empty(), "ratio_lower should be empty");
    assert!(row[10].is_empty(), "ratio_upper should be empty");
    // disparity bounds are randomized (time-seeded RNG) and bound the TRUE parameter, not
    // the sample point estimate — so they are NOT guaranteed to contain `disparity`.
    // Only assert what the algorithm actually guarantees.
    let disparity_lower: f64 = row[11]
        .parse()
        .expect("disparity_lower should be non-empty");
    let disparity_upper: f64 = row[12]
        .parse()
        .expect("disparity_upper should be non-empty");
    assert!(
        disparity_lower <= disparity_upper,
        "disparity_lower ({disparity_lower}) should be <= disparity_upper ({disparity_upper})"
    );
    assert!(
        disparity_lower.is_finite() && disparity_upper.is_finite(),
        "disparity bounds should be finite ({disparity_lower}, {disparity_upper})"
    );
}

#[test]
fn pragmastat_twosample_single_column() {
    let wrk = Workdir::new("pragmastat_twosample_single_column");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--twosample")
        .arg("--select")
        .arg("latitude")
        .arg(&test_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // Only header row; k < 2 guard prevents any pair computation
    assert_eq!(got.len(), 1);
    assert_eq!(got[0][0], "field_x");
}

#[test]
fn pragmastat_twosample_select() {
    let wrk = Workdir::new("pragmastat_twosample_select");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--twosample")
        .arg("--select")
        .arg("case_enquiry_id,latitude,longitude")
        .arg(&test_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // 3 columns => 3 pairs: (case_enquiry_id, latitude), (case_enquiry_id, longitude), (latitude,
    // longitude)
    assert_eq!(got.len(), 4); // header + 3 pairs
    assert_eq!(got[1][0], "case_enquiry_id");
    assert_eq!(got[1][1], "latitude");
    assert_eq!(got[2][0], "case_enquiry_id");
    assert_eq!(got[2][1], "longitude");
    assert_eq!(got[3][0], "latitude");
    assert_eq!(got[3][1], "longitude");
}

#[test]
fn pragmastat_non_numeric_columns() {
    let wrk = Workdir::new("pragmastat_non_numeric");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--standalone")
        .arg("--select")
        .arg("case_status")
        .arg(&test_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // case_status is text ("Open"/"Closed") => n=0, all estimators empty
    assert_eq!(got[1][0], "case_status");
    assert_eq!(got[1][1], "0");
    for (header, cell) in got[0][2..8].iter().zip(&got[1][2..8]) {
        assert!(
            cell.is_empty(),
            "column {header} should be empty for non-numeric data"
        );
    }
}

#[test]
fn pragmastat_empty_input() {
    let wrk = Workdir::new("pragmastat_empty_input");
    wrk.create("empty.csv", vec![svec!["a", "b", "c"]]);

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--standalone")
        .arg(wrk.path("empty.csv").to_str().unwrap());

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // Header + 3 rows (one per column), all with n=0
    assert_eq!(got.len(), 4);
    assert_eq!(got[0][0], "field");
    for row in &got[1..] {
        assert_eq!(row[1], "0");
    }
}

#[test]
fn pragmastat_no_headers() {
    let wrk = Workdir::new("pragmastat_no_headers");
    wrk.create(
        "data.csv",
        vec![
            svec!["1.0", "2.0", "3.0"],
            svec!["4.0", "5.0", "6.0"],
            svec!["7.0", "8.0", "9.0"],
        ],
    );

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--standalone")
        .arg("--no-headers")
        .arg(wrk.path("data.csv").to_str().unwrap());

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // Field names are 1-based column indices (standard qsv --no-headers behavior)
    assert_eq!(got[1][0], "1");
    assert_eq!(got[2][0], "2");
    assert_eq!(got[3][0], "3");

    // All 3 rows included in statistics (first row counted as data)
    assert_eq!(got[1][1], "3");
    assert_eq!(got[2][1], "3");
    assert_eq!(got[3][1], "3");

    // Verify deterministic center: center of [1,4,7]=4, [2,5,8]=5, [3,6,9]=6
    assert_eq!(got[1][2], "4");
    assert_eq!(got[2][2], "5");
    assert_eq!(got[3][2], "6");
}

#[test]
fn pragmastat_twosample_all_columns() {
    let wrk = Workdir::new("pragmastat_twosample_all_columns");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--twosample").arg(&test_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // boston311-100.csv has 29 columns => C(29,2) = 406 pairs + 1 header
    assert_eq!(got.len(), 407);

    // latitude vs longitude pair should be present with n_x=100, n_y=100
    let lat_lon = got
        .iter()
        .find(|r| r[0] == "latitude" && r[1] == "longitude")
        .unwrap();
    assert_eq!(lat_lon[2], "100");
    assert_eq!(lat_lon[3], "100");
    assert!(!lat_lon[4].is_empty(), "shift should be non-empty");

    // Purely non-numeric pair should have n=0 and empty estimators
    let text_pair = got
        .iter()
        .find(|r| r[0] == "case_status" && r[1] == "closure_reason")
        .unwrap();
    assert_eq!(text_pair[2], "0");
    assert_eq!(text_pair[3], "0");
    assert!(text_pair[4].is_empty(), "shift should be empty for n=0");
}

#[test]
fn pragmastat_invalid_misrate() {
    let wrk = Workdir::new("pragmastat_invalid_misrate");
    wrk.create("data.csv", vec![svec!["a"], svec!["1.0"]]);

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--misrate")
        .arg("2.0")
        .arg(wrk.path("data.csv").to_str().unwrap());
    wrk.assert_err(&mut cmd);

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--misrate")
        .arg("-0.5")
        .arg(wrk.path("data.csv").to_str().unwrap());
    wrk.assert_err(&mut cmd);
}

// ---------------------------------------------------------------------------
// Compare1 tests
// ---------------------------------------------------------------------------

#[test]
fn pragmastat_compare1_basic() {
    let wrk = Workdir::new("pragmastat_compare1_basic");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--compare1")
        .arg("center:42.0")
        .arg("--select")
        .arg("latitude")
        .arg(&test_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // Header
    assert_eq!(
        got[0],
        svec![
            "field",
            "n",
            "metric",
            "threshold",
            "estimate",
            "lower",
            "upper",
            "verdict",
        ]
    );

    // One data row
    assert_eq!(got.len(), 2);
    let row = &got[1];
    assert_eq!(row[0], "latitude");
    assert_eq!(row[1], "100");
    assert_eq!(row[2], "center");
    assert_eq!(row[3], "42");
    assert!(!row[4].is_empty(), "estimate should be non-empty");
    assert!(!row[5].is_empty(), "lower should be non-empty");
    assert!(!row[6].is_empty(), "upper should be non-empty");
    // Verdict should be one of the valid values
    assert!(
        row[7] == "less" || row[7] == "greater" || row[7] == "inconclusive",
        "verdict should be less/greater/inconclusive, got: {}",
        row[7]
    );
}

#[test]
fn pragmastat_compare1_multiple_thresholds() {
    let wrk = Workdir::new("pragmastat_compare1_multiple_thresholds");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--compare1")
        .arg("center:42.0,spread:0.5")
        .arg("--select")
        .arg("latitude")
        .arg(&test_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // Header + 2 rows (one per threshold)
    assert_eq!(got.len(), 3);
    assert_eq!(got[1][2], "center");
    assert_eq!(got[2][2], "spread");
}

#[test]
fn pragmastat_compare1_select() {
    let wrk = Workdir::new("pragmastat_compare1_select");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--compare1")
        .arg("center:42.0")
        .arg("--select")
        .arg("latitude,longitude")
        .arg(&test_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // Header + 2 rows (one per column)
    assert_eq!(got.len(), 3);
    assert_eq!(got[1][0], "latitude");
    assert_eq!(got[2][0], "longitude");
}

#[test]
fn pragmastat_compare1_non_numeric() {
    let wrk = Workdir::new("pragmastat_compare1_non_numeric");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--compare1")
        .arg("center:0")
        .arg("--select")
        .arg("case_status")
        .arg(&test_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    assert_eq!(got.len(), 2);
    assert_eq!(got[1][0], "case_status");
    assert_eq!(got[1][1], "0");
    // estimate, lower, upper should be empty
    assert!(got[1][4].is_empty(), "estimate should be empty for n=0");
    assert!(got[1][5].is_empty(), "lower should be empty for n=0");
    assert!(got[1][6].is_empty(), "upper should be empty for n=0");
    // verdict should be empty
    assert!(got[1][7].is_empty(), "verdict should be empty for n=0");
}

// ---------------------------------------------------------------------------
// Compare2 tests
// ---------------------------------------------------------------------------

#[test]
fn pragmastat_compare2_basic() {
    let wrk = Workdir::new("pragmastat_compare2_basic");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--compare2")
        .arg("shift:0")
        .arg("--select")
        .arg("latitude,longitude")
        .arg(&test_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // Header
    assert_eq!(
        got[0],
        svec![
            "field_x",
            "field_y",
            "n_x",
            "n_y",
            "metric",
            "threshold",
            "estimate",
            "lower",
            "upper",
            "verdict",
        ]
    );

    // One data row (one pair)
    assert_eq!(got.len(), 2);
    let row = &got[1];
    assert_eq!(row[0], "latitude");
    assert_eq!(row[1], "longitude");
    assert_eq!(row[2], "100");
    assert_eq!(row[3], "100");
    assert_eq!(row[4], "shift");
    assert_eq!(row[5], "0");
    assert!(!row[6].is_empty(), "estimate should be non-empty");
    assert!(
        row[9] == "less" || row[9] == "greater" || row[9] == "inconclusive",
        "verdict should be less/greater/inconclusive, got: {}",
        row[9]
    );
}

#[test]
fn pragmastat_compare2_multiple_thresholds() {
    let wrk = Workdir::new("pragmastat_compare2_multiple_thresholds");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--compare2")
        .arg("shift:0,disparity:0.8")
        .arg("--select")
        .arg("latitude,longitude")
        .arg(&test_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // Header + 2 rows (one per threshold for the single pair)
    assert_eq!(got.len(), 3);
    assert_eq!(got[1][4], "shift");
    assert_eq!(got[2][4], "disparity");
}

#[test]
fn pragmastat_compare2_single_column() {
    let wrk = Workdir::new("pragmastat_compare2_single_column");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--compare2")
        .arg("shift:0")
        .arg("--select")
        .arg("latitude")
        .arg(&test_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // Only header row; k < 2 guard prevents any pair computation
    assert_eq!(got.len(), 1);
    assert_eq!(got[0][0], "field_x");
}

// ---------------------------------------------------------------------------
// Error tests for compare
// ---------------------------------------------------------------------------

#[test]
fn pragmastat_compare1_invalid_metric() {
    let wrk = Workdir::new("pragmastat_compare1_invalid_metric");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--compare1")
        .arg("shift:0")
        .arg("--select")
        .arg("latitude")
        .arg(&test_file);
    wrk.assert_err(&mut cmd);
}

#[test]
fn pragmastat_compare2_invalid_metric() {
    let wrk = Workdir::new("pragmastat_compare2_invalid_metric");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--compare2")
        .arg("center:42")
        .arg("--select")
        .arg("latitude,longitude")
        .arg(&test_file);
    wrk.assert_err(&mut cmd);
}

#[test]
fn pragmastat_compare_bad_format() {
    let wrk = Workdir::new("pragmastat_compare_bad_format");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--compare1")
        .arg("center")
        .arg("--select")
        .arg("latitude")
        .arg(&test_file);
    wrk.assert_err(&mut cmd);
}

#[test]
fn pragmastat_mutual_exclusivity() {
    let wrk = Workdir::new("pragmastat_mutual_exclusivity");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // --compare1 + --twosample
    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--compare1")
        .arg("center:0")
        .arg("--twosample")
        .arg("--select")
        .arg("latitude")
        .arg(&test_file);
    wrk.assert_err(&mut cmd);

    // --compare1 + --compare2
    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--compare1")
        .arg("center:0")
        .arg("--compare2")
        .arg("shift:0")
        .arg("--select")
        .arg("latitude")
        .arg(&test_file);
    wrk.assert_err(&mut cmd);

    // --compare2 + --twosample
    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--compare2")
        .arg("shift:0")
        .arg("--twosample")
        .arg("--select")
        .arg("latitude")
        .arg(&test_file);
    wrk.assert_err(&mut cmd);
}

// ---------------------------------------------------------------------------
// Stats cache integration tests
// ---------------------------------------------------------------------------

#[test]
fn pragmastat_stats_cache_filters_nonnumeric() {
    let wrk = Workdir::new("pragmastat_stats_cache_filters");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate stats cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.args([&test_file, "-E", "--stats-jsonl"]);
    wrk.assert_success(&mut stats_cmd);

    // Run pragmastat without --select; cache should filter to numeric columns only
    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--standalone").arg(&test_file);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // No row should have a non-numeric column like "ontime" or "case_status"
    let fields: Vec<&str> = got.iter().skip(1).map(|r| r[0].as_str()).collect();
    assert!(
        !fields.contains(&"ontime"),
        "non-numeric column 'ontime' should be filtered by stats cache"
    );
    assert!(
        !fields.contains(&"case_status"),
        "non-numeric column 'case_status' should be filtered by stats cache"
    );

    // All rows should have n > 0
    for row in &got[1..] {
        let n: usize = row[1].parse().unwrap();
        assert!(
            n > 0,
            "all columns should be numeric with n > 0, got field={}",
            row[0]
        );
    }

    // latitude and longitude should still be present
    assert!(fields.contains(&"latitude"), "latitude should be present");
    assert!(fields.contains(&"longitude"), "longitude should be present");
}

#[test]
fn pragmastat_stats_cache_ignored_with_select() {
    let wrk = Workdir::new("pragmastat_stats_cache_select");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate stats cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.args([&test_file, "-E", "--stats-jsonl"]);
    wrk.assert_success(&mut stats_cmd);

    // Run pragmastat with --select including a non-numeric column;
    // explicit selection should bypass cache filtering
    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--standalone")
        .arg("--select")
        .arg("latitude,ontime")
        .arg(&test_file);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // Header + 2 data rows
    assert_eq!(got.len(), 3);
    assert_eq!(got[1][0], "latitude");
    assert_eq!(got[1][1], "100");
    assert_eq!(got[2][0], "ontime");
    assert_eq!(got[2][1], "0"); // non-numeric => n=0
}

// ---------------------------------------------------------------------------
// Date/DateTime support tests
// ---------------------------------------------------------------------------

#[test]
fn pragmastat_date_columns_formatted() {
    let wrk = Workdir::new("pragmastat_date_columns");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate stats cache WITH date inference so open_dt/closed_dt are typed as DateTime
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.args([&test_file, "-E", "--infer-dates", "--stats-jsonl"]);
    wrk.assert_success(&mut stats_cmd);

    // Run pragmastat selecting a date column (standalone mode for stdout)
    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--standalone")
        .arg("--select")
        .arg("open_dt")
        .arg(&test_file);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    assert_eq!(got.len(), 2); // header + 1 row
    assert_eq!(got[1][0], "open_dt");
    let n: usize = got[1][1].parse().unwrap();
    assert!(n > 0, "date column should have parsed values");

    // center (col 2) should look like an RFC3339 date/datetime
    let center = &got[1][2];
    assert!(
        center.contains('T') || center.contains('-'),
        "center should be a date/datetime string, got: {center}"
    );

    // spread (col 3) should be a numeric days value (no 'T', no '-' prefix)
    let spread = &got[1][3];
    let spread_val: f64 = spread
        .parse()
        .expect("spread should be a numeric days value");
    assert!(spread_val > 0.0, "spread should be positive days");
}

#[test]
fn pragmastat_twosample_date_shift_as_days() {
    let wrk = Workdir::new("pragmastat_date_shift");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate stats cache with date inference
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.args([&test_file, "-E", "--infer-dates", "--stats-jsonl"]);
    wrk.assert_success(&mut stats_cmd);

    // Two-sample with two date columns
    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--twosample")
        .arg("--select")
        .arg("open_dt,closed_dt")
        .arg(&test_file);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    assert_eq!(got.len(), 2); // header + 1 pair
    assert_eq!(got[1][0], "open_dt");
    assert_eq!(got[1][1], "closed_dt");

    // shift (col 4) should be numeric days
    let shift = &got[1][4];
    assert!(
        !shift.is_empty(),
        "shift should be non-empty for date columns"
    );
    let _shift_val: f64 = shift.parse().expect("shift should be a numeric days value");

    // disparity (col 6) should be numeric (dimensionless)
    let disparity = &got[1][6];
    if !disparity.is_empty() {
        let _disp_val: f64 = disparity
            .parse()
            .expect("disparity should be a numeric value");
    }
}

#[test]
fn pragmastat_twosample_ratio_empty_for_dates() {
    // Regression: ratio depends on the arbitrary 1970 epoch origin and isn't
    // meaningful for dates. The ratio / ratio_lower / ratio_upper columns
    // must be empty for Date/DateTime pairs while shift/disparity remain populated.
    let wrk = Workdir::new("pragmastat_ratio_empty_for_dates");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate stats cache with date inference so pragmastat sees Date columns.
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.args([&test_file, "-E", "--infer-dates", "--stats-jsonl"]);
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--twosample")
        .arg("--select")
        .arg("open_dt,closed_dt")
        .arg(&test_file);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    assert_eq!(got.len(), 2, "header + 1 date pair");
    // Header: field_x, field_y, n_x, n_y, shift, ratio, disparity,
    //         shift_lower, shift_upper, ratio_lower, ratio_upper,
    //         disparity_lower, disparity_upper
    let row = &got[1];
    assert_eq!(row[0], "open_dt");
    assert_eq!(row[1], "closed_dt");
    assert!(
        row[5].is_empty(),
        "ratio must be empty for date pair, got {:?}",
        row[5]
    );
    assert!(
        row[9].is_empty(),
        "ratio_lower must be empty for date pair, got {:?}",
        row[9]
    );
    assert!(
        row[10].is_empty(),
        "ratio_upper must be empty for date pair, got {:?}",
        row[10]
    );
    // shift should still be a numeric days value
    let _shift_days: f64 = row[4]
        .parse()
        .expect("shift should be a numeric days value for date pair");
}

#[test]
fn pragmastat_twosample_ratio_populated_for_numeric() {
    // Companion test: confirm ratio is still emitted for plain numeric pairs
    // with all-positive values (so we don't regress that path).
    let wrk = Workdir::new("pragmastat_ratio_populated_for_numeric");
    wrk.create(
        "data.csv",
        vec![
            svec!["latency_ms", "price"],
            svec!["10", "1.0"],
            svec!["12", "1.2"],
            svec!["15", "1.5"],
            svec!["18", "1.8"],
            svec!["20", "2.0"],
            svec!["22", "2.2"],
            svec!["25", "2.5"],
            svec!["28", "2.8"],
            svec!["30", "3.0"],
            svec!["35", "3.5"],
        ],
    );

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--twosample").arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    assert_eq!(got.len(), 2, "header + 1 numeric pair");
    let row = &got[1];
    let _ratio: f64 = row[5]
        .parse()
        .expect("ratio should be a numeric value for positive numeric pair");
}

#[test]
fn pragmastat_compare2_ratio_empty_for_dates() {
    // Regression: --compare2 with a `ratio:N` threshold on Date/DateTime pairs
    // must suppress the meaningless epoch-dependent ratio (matching --twosample).
    // Other thresholds in the same call (e.g. shift) must still compute normally.
    let wrk = Workdir::new("pragmastat_compare2_ratio_empty_for_dates");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.args([&test_file, "-E", "--infer-dates", "--stats-jsonl"]);
    wrk.assert_success(&mut stats_cmd);

    // Mix ratio + shift thresholds so we can assert both suppression (ratio)
    // and continued correctness (shift) in one run.
    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--compare2")
        .arg("ratio:1.0,shift:0")
        .arg("--select")
        .arg("open_dt,closed_dt")
        .arg(&test_file);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // Header + 2 thresholds × 1 date pair
    assert_eq!(got.len(), 3, "header + 2 threshold rows");
    // Header: field_x, field_y, n_x, n_y, metric, threshold, estimate, lower, upper, verdict
    let ratio_row = got
        .iter()
        .skip(1)
        .find(|r| r[4] == "ratio")
        .expect("ratio row missing");
    let shift_row = got
        .iter()
        .skip(1)
        .find(|r| r[4] == "shift")
        .expect("shift row missing");

    // Ratio row: estimate / lower / upper / verdict all blank for date pair.
    assert!(
        ratio_row[6].is_empty(),
        "ratio estimate must be empty for date pair, got {:?}",
        ratio_row[6]
    );
    assert!(
        ratio_row[7].is_empty(),
        "ratio lower must be empty for date pair, got {:?}",
        ratio_row[7]
    );
    assert!(
        ratio_row[8].is_empty(),
        "ratio upper must be empty for date pair, got {:?}",
        ratio_row[8]
    );
    assert!(
        ratio_row[9].is_empty(),
        "ratio verdict must be empty for date pair, got {:?}",
        ratio_row[9]
    );

    // Shift row: still populated as a numeric days value (proves we didn't
    // accidentally blank out non-ratio metrics on date pairs).
    let _shift_estimate: f64 = shift_row[6]
        .parse()
        .expect("shift estimate should be a numeric days value");
}

#[test]
fn pragmastat_parallel_reading() {
    // Generate a CSV with >10k rows to trigger the indexed parallel reading path
    let wrk = Workdir::new("pragmastat_parallel_reading");
    let mut data = String::from("a,b\n");
    for i in 0..15_000 {
        data.push_str(&format!("{},{}\n", i as f64 * 0.1, (i as f64 * 0.3) + 1.0));
    }
    wrk.create_from_string("data.csv", &data);

    // Build an index so the parallel path is triggered
    let mut idx_cmd = wrk.command("index");
    idx_cmd.arg(wrk.path("data.csv"));
    wrk.run(&mut idx_cmd);

    // Run with --jobs 1 to force single-threaded parallel path (deterministic order)
    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--standalone")
        .arg("--select")
        .arg("a,b")
        .arg("--jobs")
        .arg("1")
        .arg(wrk.path("data.csv"));
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    assert_eq!(got.len(), 3); // header + 2 columns
    assert_eq!(got[1][0], "a");
    assert_eq!(got[1][1], "15000"); // n
    assert_eq!(got[2][0], "b");
    assert_eq!(got[2][1], "15000");

    // Verify center values are reasonable
    let center_a: f64 = got[1][2].parse().expect("center for a should be numeric");
    let center_b: f64 = got[2][2].parse().expect("center for b should be numeric");
    // a ranges 0..1499.9, center should be near 750
    assert!(
        (center_a - 750.0).abs() < 1.0,
        "center_a ({center_a}) should be near 750"
    );
    // b ranges 1..4501, center should be near 2251
    assert!(
        (center_b - 2251.0).abs() < 1.0,
        "center_b ({center_b}) should be near 2251"
    );
}

#[test]
fn pragmastat_parallel_reading_no_headers() {
    // Same test but with --no-headers to verify header handling in parallel path
    let wrk = Workdir::new("pragmastat_parallel_no_headers");
    let mut data = String::new();
    for i in 0..12_000 {
        data.push_str(&format!("{},{}\n", i as f64 * 0.1, (i as f64 * 0.3) + 1.0));
    }
    wrk.create_from_string("data.csv", &data);

    let mut idx_cmd = wrk.command("index");
    idx_cmd.arg(wrk.path("data.csv"));
    wrk.run(&mut idx_cmd);

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--standalone")
        .arg("--no-headers")
        .arg("--select")
        .arg("1,2")
        .arg("--jobs")
        .arg("1")
        .arg(wrk.path("data.csv"));
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    assert_eq!(got.len(), 3); // header + 2 columns
    assert_eq!(got[1][0], "1"); // column named "1" (no-headers mode)
    assert_eq!(got[1][1], "12000"); // n
    assert_eq!(got[2][0], "2");
    assert_eq!(got[2][1], "12000");
}

// ---------------------------------------------------------------------------
// Cache append tests
// ---------------------------------------------------------------------------

#[test]
fn pragmastat_cache_append_basic() {
    let wrk = Workdir::new("pragmastat_cache_append_basic");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate stats cache first
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.args([&test_file, "-E", "--infer-dates", "--stats-jsonl"]);
    wrk.assert_success(&mut stats_cmd);

    // Run pragmastat (default = cache append mode)
    let mut cmd = wrk.command("pragmastat");
    cmd.arg(&test_file);
    wrk.assert_success(&mut cmd);

    // Read the stats CSV and verify ps_* columns were appended
    let stats_csv_path = std::path::Path::new(&test_file)
        .with_extension("")
        .with_file_name(format!(
            "{}.stats.csv",
            std::path::Path::new(&test_file)
                .file_stem()
                .unwrap()
                .to_string_lossy()
        ));
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(true)
        .from_path(&stats_csv_path)
        .unwrap();
    let headers = rdr.headers().unwrap().clone();

    // Check that all 7 ps_* columns exist
    let ps_cols = [
        "ps_n",
        "ps_center",
        "ps_spread",
        "ps_center_lower",
        "ps_center_upper",
        "ps_spread_lower",
        "ps_spread_upper",
    ];
    for col in &ps_cols {
        assert!(
            headers.iter().any(|h| h == *col),
            "Header '{}' not found in stats CSV. Headers: {:?}",
            col,
            headers.iter().collect::<Vec<_>>()
        );
    }

    // Verify latitude has numeric ps_* values
    let records: Vec<csv::StringRecord> = rdr.records().map(|r| r.unwrap()).collect();
    let field_idx = headers.iter().position(|h| h == "field").unwrap();
    let ps_n_idx = headers.iter().position(|h| h == "ps_n").unwrap();
    let ps_center_idx = headers.iter().position(|h| h == "ps_center").unwrap();

    let lat_record = records
        .iter()
        .find(|r| r.get(field_idx) == Some("latitude"))
        .unwrap();
    let lat_n: usize = lat_record.get(ps_n_idx).unwrap().parse().unwrap();
    assert_eq!(lat_n, 100, "latitude should have ps_n=100");
    let lat_center: f64 = lat_record.get(ps_center_idx).unwrap().parse().unwrap();
    assert!(
        (lat_center - 42.3405).abs() < 0.001,
        "latitude ps_center should be ~42.3405, got {lat_center}"
    );

    // Verify non-numeric column has empty ps_* fields
    let type_idx = headers.iter().position(|h| h == "type").unwrap();
    let string_record = records
        .iter()
        .find(|r| r.get(type_idx) == Some("String"))
        .unwrap();
    assert!(
        string_record.get(ps_n_idx).unwrap().is_empty(),
        "String column should have empty ps_n"
    );
    assert!(
        string_record.get(ps_center_idx).unwrap().is_empty(),
        "String column should have empty ps_center"
    );
}

#[test]
fn pragmastat_cache_append_auto_stats() {
    let wrk = Workdir::new("pragmastat_cache_append_auto_stats");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Do NOT generate stats cache first — pragmastat should auto-generate it
    let mut cmd = wrk.command("pragmastat");
    cmd.arg(&test_file);
    wrk.assert_success(&mut cmd);

    // Verify the stats CSV was created with ps_* columns
    let stats_csv_path = std::path::Path::new(&test_file)
        .with_extension("")
        .with_file_name(format!(
            "{}.stats.csv",
            std::path::Path::new(&test_file)
                .file_stem()
                .unwrap()
                .to_string_lossy()
        ));
    assert!(
        stats_csv_path.exists(),
        "Stats CSV should have been auto-generated"
    );

    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(true)
        .from_path(&stats_csv_path)
        .unwrap();
    let headers = rdr.headers().unwrap().clone();
    assert!(
        headers.iter().any(|h| h == "ps_center"),
        "ps_center should exist in auto-generated stats CSV"
    );
}

#[test]
fn pragmastat_cache_append_idempotent() {
    let wrk = Workdir::new("pragmastat_cache_append_idempotent");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate stats cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.args([&test_file, "-E", "--stats-jsonl"]);
    wrk.assert_success(&mut stats_cmd);

    // First run
    let mut cmd1 = wrk.command("pragmastat");
    cmd1.arg(&test_file);
    wrk.assert_success(&mut cmd1);

    // Read the stats CSV after first run
    let stats_csv_path = std::path::Path::new(&test_file)
        .with_extension("")
        .with_file_name(format!(
            "{}.stats.csv",
            std::path::Path::new(&test_file)
                .file_stem()
                .unwrap()
                .to_string_lossy()
        ));
    let content1 = std::fs::read_to_string(&stats_csv_path).unwrap();

    // Second run — should skip (ps_* already present)
    let mut cmd_2 = wrk.command("pragmastat");
    cmd_2.arg(&test_file);
    wrk.assert_success(&mut cmd_2);

    let content2 = std::fs::read_to_string(&stats_csv_path).unwrap();
    assert_eq!(content1, content2, "Second run should not modify the file");
}

#[test]
fn pragmastat_cache_append_force() {
    let wrk = Workdir::new("pragmastat_cache_append_force");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate stats cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.args([&test_file, "-E", "--stats-jsonl"]);
    wrk.assert_success(&mut stats_cmd);

    // First run
    let mut cmd1 = wrk.command("pragmastat");
    cmd1.arg(&test_file);
    wrk.assert_success(&mut cmd1);

    // Force recompute — should succeed and rewrite the file
    let mut cmd_2 = wrk.command("pragmastat");
    cmd_2.arg("--force").arg(&test_file);
    wrk.assert_success(&mut cmd_2);

    // Verify ps_* columns still exist and there's no duplication
    let stats_csv_path = std::path::Path::new(&test_file)
        .with_extension("")
        .with_file_name(format!(
            "{}.stats.csv",
            std::path::Path::new(&test_file)
                .file_stem()
                .unwrap()
                .to_string_lossy()
        ));
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(true)
        .from_path(&stats_csv_path)
        .unwrap();
    let headers = rdr.headers().unwrap().clone();

    // Count ps_center occurrences — should be exactly 1
    let ps_center_count = headers.iter().filter(|h| *h == "ps_center").count();
    assert_eq!(
        ps_center_count, 1,
        "ps_center should appear exactly once after --force"
    );
}

#[test]
fn pragmastat_standalone_flag() {
    let wrk = Workdir::new("pragmastat_standalone_flag");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Run with --standalone — should produce old standalone CSV output
    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--standalone")
        .arg("--select")
        .arg("latitude")
        .arg(&test_file);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // Standalone output has the old header format
    assert_eq!(
        got[0],
        svec![
            "field",
            "n",
            "center",
            "spread",
            "center_lower",
            "center_upper",
            "spread_lower",
            "spread_upper",
        ]
    );
    assert_eq!(got[1][0], "latitude");
    assert_eq!(got[1][1], "100");
}

#[test]
fn pragmastat_cache_append_select() {
    let wrk = Workdir::new("pragmastat_cache_append_select");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate stats cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.args([&test_file, "-E", "--stats-jsonl"]);
    wrk.assert_success(&mut stats_cmd);

    // Run pragmastat with --select for only latitude
    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--select").arg("latitude").arg(&test_file);
    wrk.assert_success(&mut cmd);

    // Read stats CSV — latitude should have ps_* values, longitude should be empty
    let stats_csv_path = std::path::Path::new(&test_file)
        .with_extension("")
        .with_file_name(format!(
            "{}.stats.csv",
            std::path::Path::new(&test_file)
                .file_stem()
                .unwrap()
                .to_string_lossy()
        ));
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(true)
        .from_path(&stats_csv_path)
        .unwrap();
    let headers = rdr.headers().unwrap().clone();
    let records: Vec<csv::StringRecord> = rdr.records().map(|r| r.unwrap()).collect();

    let field_idx = headers.iter().position(|h| h == "field").unwrap();
    let ps_n_idx = headers.iter().position(|h| h == "ps_n").unwrap();

    let lat = records
        .iter()
        .find(|r| r.get(field_idx) == Some("latitude"))
        .unwrap();
    assert_eq!(
        lat.get(ps_n_idx).unwrap(),
        "100",
        "latitude should have ps_n=100"
    );

    let lon = records
        .iter()
        .find(|r| r.get(field_idx) == Some("longitude"))
        .unwrap();
    assert!(
        lon.get(ps_n_idx).unwrap().is_empty(),
        "longitude should have empty ps_n since it was not selected"
    );
}

#[test]
fn pragmastat_cache_with_moarstats() {
    let wrk = Workdir::new("pragmastat_cache_with_moarstats");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate stats cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.args([&test_file, "-E", "--infer-dates", "--stats-jsonl"]);
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats first
    let mut moarstats_cmd = wrk.command("moarstats");
    moarstats_cmd.arg(&test_file);
    wrk.assert_success(&mut moarstats_cmd);

    // Then run pragmastat — should coexist with moarstats columns
    let mut cmd = wrk.command("pragmastat");
    cmd.arg(&test_file);
    wrk.assert_success(&mut cmd);

    // Read stats CSV — verify both moarstats and pragmastat columns exist
    let stats_csv_path = std::path::Path::new(&test_file)
        .with_extension("")
        .with_file_name(format!(
            "{}.stats.csv",
            std::path::Path::new(&test_file)
                .file_stem()
                .unwrap()
                .to_string_lossy()
        ));
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(true)
        .from_path(&stats_csv_path)
        .unwrap();
    let headers = rdr.headers().unwrap().clone();

    // moarstats adds columns like "pearson_skewness"
    assert!(
        headers.iter().any(|h| h == "pearson_skewness"),
        "moarstats pearson_skewness column should still be present"
    );
    assert!(
        headers.iter().any(|h| h == "ps_center"),
        "pragmastat ps_center column should be present"
    );
}

// --subsample tests

#[test]
fn pragmastat_subsample() {
    let wrk = Workdir::new("pragmastat_subsample");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--standalone")
        .arg("--subsample")
        .arg("50")
        .arg("--select")
        .arg("latitude")
        .arg(&test_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let lat_row = &got[1];
    assert_eq!(lat_row[0], "latitude");
    // n should reflect subsampled count, not original 100
    assert_eq!(lat_row[1], "50");
    // center and spread should still be present
    assert!(!lat_row[2].is_empty(), "center should be present");
    assert!(!lat_row[3].is_empty(), "spread should be present");
}

#[test]
fn pragmastat_subsample_reproducible() {
    let wrk = Workdir::new("pragmastat_subsample_reproducible");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Run twice with same seed; use --round 10 to reduce rounding collisions
    let mut cmd1 = wrk.command("pragmastat");
    cmd1.arg("--standalone")
        .arg("--subsample")
        .arg("50")
        .arg("--seed")
        .arg("123")
        .arg("--round")
        .arg("10")
        .arg("--select")
        .arg("latitude")
        .arg(&test_file);
    let got1: Vec<Vec<String>> = wrk.read_stdout(&mut cmd1);

    let mut cmd_2 = wrk.command("pragmastat");
    cmd_2
        .arg("--standalone")
        .arg("--subsample")
        .arg("50")
        .arg("--seed")
        .arg("123")
        .arg("--round")
        .arg("10")
        .arg("--select")
        .arg("latitude")
        .arg(&test_file);
    let got2: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_2);

    // Same seed => same output
    assert_eq!(got1[1][2], got2[1][2], "center should be identical");
    assert_eq!(got1[1][3], got2[1][3], "spread should be identical");

    // Different seed => different output (with very high probability on 100-row data)
    let mut cmd3 = wrk.command("pragmastat");
    cmd3.arg("--standalone")
        .arg("--subsample")
        .arg("50")
        .arg("--seed")
        .arg("999")
        .arg("--round")
        .arg("10")
        .arg("--select")
        .arg("latitude")
        .arg(&test_file);
    let got3: Vec<Vec<String>> = wrk.read_stdout(&mut cmd3);

    assert!(
        got1[1][2] != got3[1][2] || got1[1][3] != got3[1][3],
        "different seed should produce different results (center: {} vs {}, spread: {} vs {})",
        got1[1][2],
        got3[1][2],
        got1[1][3],
        got3[1][3]
    );
}

#[test]
fn pragmastat_subsample_larger_than_data() {
    let wrk = Workdir::new("pragmastat_subsample_larger_than_data");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Subsample larger than data should have no effect
    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--standalone")
        .arg("--subsample")
        .arg("10000")
        .arg("--select")
        .arg("latitude")
        .arg(&test_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let lat_row = &got[1];
    // n should be original count since subsample > data size
    assert_eq!(lat_row[1], "100");
}

// --no-bounds tests

#[test]
fn pragmastat_no_bounds() {
    let wrk = Workdir::new("pragmastat_no_bounds");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--standalone")
        .arg("--no-bounds")
        .arg("--select")
        .arg("latitude")
        .arg(&test_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let lat_row = &got[1];
    assert_eq!(lat_row[0], "latitude");
    assert_eq!(lat_row[1], "100");
    // center and spread should be present
    assert!(!lat_row[2].is_empty(), "center should be present");
    assert!(!lat_row[3].is_empty(), "spread should be present");
    // bounds should be empty
    assert!(lat_row[4].is_empty(), "center_lower should be empty");
    assert!(lat_row[5].is_empty(), "center_upper should be empty");
    assert!(lat_row[6].is_empty(), "spread_lower should be empty");
    assert!(lat_row[7].is_empty(), "spread_upper should be empty");
}

#[test]
fn pragmastat_no_bounds_twosample() {
    let wrk = Workdir::new("pragmastat_no_bounds_twosample");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--twosample")
        .arg("--no-bounds")
        .arg("--select")
        .arg("latitude,longitude")
        .arg(&test_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let row = &got[1];
    // shift should be present; ratio may be empty for non-positive values (indices 4, 5, 6)
    assert!(!row[4].is_empty(), "shift should be present");
    // bounds should be empty (indices 7-12)
    assert!(row[7].is_empty(), "shift_lower should be empty");
    assert!(row[8].is_empty(), "shift_upper should be empty");
    assert!(row[9].is_empty(), "ratio_lower should be empty");
    assert!(row[10].is_empty(), "ratio_upper should be empty");
    assert!(row[11].is_empty(), "disparity_lower should be empty");
    assert!(row[12].is_empty(), "disparity_upper should be empty");
}

#[test]
fn pragmastat_no_bounds_compare_incompatible() {
    let wrk = Workdir::new("pragmastat_no_bounds_compare_incompatible");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--standalone")
        .arg("--no-bounds")
        .arg("--compare1")
        .arg("center:42.0")
        .arg("--select")
        .arg("latitude")
        .arg(&test_file);

    wrk.assert_err(&mut cmd);
}

#[test]
fn pragmastat_subsample_and_no_bounds() {
    let wrk = Workdir::new("pragmastat_subsample_and_no_bounds");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--standalone")
        .arg("--subsample")
        .arg("50")
        .arg("--no-bounds")
        .arg("--select")
        .arg("latitude")
        .arg(&test_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let lat_row = &got[1];
    assert_eq!(lat_row[0], "latitude");
    // n should reflect subsampled count
    assert_eq!(lat_row[1], "50");
    // center and spread present
    assert!(!lat_row[2].is_empty(), "center should be present");
    assert!(!lat_row[3].is_empty(), "spread should be present");
    // bounds should be empty
    assert!(lat_row[4].is_empty(), "center_lower should be empty");
    assert!(lat_row[5].is_empty(), "center_upper should be empty");
    assert!(lat_row[6].is_empty(), "spread_lower should be empty");
    assert!(lat_row[7].is_empty(), "spread_upper should be empty");
}

#[test]
fn pragmastat_no_bounds_cache_incompatible() {
    let wrk = Workdir::new("pragmastat_no_bounds_cache_incompatible");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // --no-bounds without --standalone triggers cache mode, which should be rejected
    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--no-bounds").arg(&test_file);

    wrk.assert_err(&mut cmd);
}

#[test]
fn pragmastat_subsample_cache_incompatible() {
    let wrk = Workdir::new("pragmastat_subsample_cache_incompatible");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // --subsample without --standalone triggers cache mode, which should be rejected
    let mut cmd = wrk.command("pragmastat");
    cmd.arg("--subsample").arg("50").arg(&test_file);

    wrk.assert_err(&mut cmd);
}

// issue #4446: `collect_numeric_values_parallel` rebuilt a Config per worker from the input
// PATH STRING (`Config::new(Some(&input_path_string))`). For a special-format input
// (.gz/.zip/.parquet/...) each Config resolves its OWN converted temp file, so with an
// autoindex in play every worker looked for the index beside a different temp and the run
// died with "Failed to open index for parallel reading". Workers now clone the
// already-resolved Config the function was handed all along.
//
// The fixture must have >= 10_000 rows: the parallel path is gated on that row count, so the
// 100-row boston311 fixture never reaches it. A .zip rather than .gz on purpose - zip support
// is non-optional in every build, so this also runs under `-F lite`.
#[test]
fn pragmastat_from_zip_parallel_autoindexed() {
    use std::io::Write;

    let wrk = Workdir::new("pragmastat_from_zip_parallel_autoindexed");

    let mut plain = String::from("a,b\n");
    for i in 0..12_000 {
        plain.push_str(&format!("{i},{}\n", i % 97));
    }
    wrk.create_from_string("pg.csv", &plain);

    let zip_path = wrk.path("pg.zip");
    let zf = std::fs::File::create(&zip_path).unwrap();
    let mut zw = zip::ZipWriter::new(zf);
    zw.start_file("pg.csv", zip::write::SimpleFileOptions::default())
        .unwrap();
    zw.write_all(plain.as_bytes()).unwrap();
    zw.finish().unwrap();

    // --standalone writes to stdout; without it pragmastat appends to a stats sidecar keyed
    // to the input path, so the .zip and .csv runs would write to DIFFERENT files and this
    // comparison would have nothing to compare.
    let pragmastat_of = |input: &str| -> Vec<Vec<String>> {
        let mut cmd = wrk.command("pragmastat");
        cmd.env("QSV_AUTOINDEX_SIZE", "1")
            .env("QSV_STATSCACHE_MODE", "none")
            .arg("--standalone")
            .args(["--jobs", "4"])
            .arg(input);
        wrk.read_stdout_on_success(&mut cmd)
    };

    let from_zip = pragmastat_of(zip_path.to_str().unwrap());
    let from_csv = pragmastat_of(wrk.path("pg.csv").to_str().unwrap());

    assert!(
        from_zip.len() > 1,
        "pragmastat over a .zip input produced no data rows"
    );
    assert_eq!(
        from_zip.len(),
        from_csv.len(),
        "pragmastat over a .zip input must cover the same columns as the uncompressed input"
    );

    // Compare only field/n/center/spread/center_lower/center_upper. spread_lower and
    // spread_upper (the last two) are order statistics of a RANDOM disjoint pairing under a
    // time-seeded RNG - they legitimately differ between two runs of the same input, so
    // asserting on them would make this test flaky. See pragmastat_onesample_basic.
    const DETERMINISTIC_COLS: usize = 6;
    for (zip_row, csv_row) in from_zip.iter().zip(from_csv.iter()) {
        assert_eq!(
            &zip_row[..DETERMINISTIC_COLS],
            &csv_row[..DETERMINISTIC_COLS],
            "pragmastat for a .zip input must equal the same data uncompressed"
        );
    }
}

// Existing ps_* columns are kept unless --force, so a cache appended by an older qsv kept that
// version's values after an upgrade. A sidecar from a different qsv version now forces a rebuild.
// Returns (ps_center before planting, ps_center after the re-run, re-run stderr).
fn pragmastat_rerun_over_planted_center(
    name: &str,
    sidecar_version: Option<&str>,
) -> (String, String, String) {
    let wrk = Workdir::new(name);
    let mut rows = vec![svec!["v"]];
    for i in 1..=100_u32 {
        rows.push(vec![(i * i % 97).to_string()]);
    }
    wrk.create("ver.csv", rows);

    let run = || {
        let mut cmd = wrk.command("pragmastat");
        cmd.arg("ver.csv");
        cmd
    };
    wrk.assert_success(&mut run());

    let center_of = |content: &str| -> String {
        let mut rdr = csv::Reader::from_reader(content.as_bytes());
        let idx = rdr
            .headers()
            .unwrap()
            .iter()
            .position(|h| h == "ps_center")
            .expect("no ps_center column");
        rdr.records().next().unwrap().unwrap()[idx].to_string()
    };
    let appended = wrk.read_to_string("ver.stats.csv").unwrap();
    let original = center_of(&appended);
    assert!(!original.is_empty(), "setup: ps_center is empty");

    let mut rdr = csv::Reader::from_reader(appended.as_bytes());
    let headers = rdr.headers().unwrap().clone();
    let idx = headers.iter().position(|h| h == "ps_center").unwrap();
    let mut wtr = csv::Writer::from_path(wrk.path("ver.stats.csv")).unwrap();
    wtr.write_record(&headers).unwrap();
    for rec in rdr.records() {
        let rec = rec.unwrap();
        let planted: Vec<&str> = rec
            .iter()
            .enumerate()
            .map(|(i, f)| if i == idx { "999999" } else { f })
            .collect();
        wtr.write_record(&planted).unwrap();
    }
    wtr.flush().unwrap();
    drop(wtr);

    if let Some(version) = sidecar_version {
        let sidecar = wrk.path("ver.stats.csv.json");
        let mut meta: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&sidecar).unwrap()).unwrap();
        meta["qsv_version"] = serde_json::Value::String(version.to_string());
        std::fs::write(&sidecar, serde_json::to_string(&meta).unwrap()).unwrap();
    }

    let stderr = wrk.stderr_on_success(&mut run());
    let after = center_of(&wrk.read_to_string("ver.stats.csv").unwrap());
    // the rebuild must leave a current-version sidecar, or every later run would rebuild again
    let meta: serde_json::Value =
        serde_json::from_str(&wrk.read_to_string("ver.stats.csv.json").unwrap()).unwrap();
    assert_eq!(meta["qsv_version"], env!("CARGO_PKG_VERSION"));
    (original, after, stderr)
}

#[test]
fn pragmastat_recomputes_a_cache_from_another_qsv_version() {
    let (original, after, stderr) = pragmastat_rerun_over_planted_center(
        "pragmastat_recomputes_a_cache_from_another_qsv_version",
        Some("0.0.1"),
    );
    assert_eq!(
        after, original,
        "the planted ps_center survived a qsv-version change; stderr: {stderr}"
    );
    assert!(
        stderr.contains("different qsv version"),
        "expected the version-mismatch warning; stderr: {stderr}"
    );
}

#[test]
fn pragmastat_keeps_a_cache_from_the_same_qsv_version() {
    let (_, after, stderr) = pragmastat_rerun_over_planted_center(
        "pragmastat_keeps_a_cache_from_the_same_qsv_version",
        None,
    );
    assert_eq!(
        after, "999999",
        "a same-version cache was recomputed; stderr: {stderr}"
    );
    assert!(
        !stderr.contains("different qsv version"),
        "unexpected version-mismatch warning; stderr: {stderr}"
    );
}

/// `field` plus every `ps_*` column of each row of a stats CSV.
fn ps_rows(path: &std::path::Path) -> Vec<Vec<String>> {
    let mut rdr = csv::Reader::from_path(path).unwrap();
    let headers = rdr.headers().unwrap().clone();
    let keep: Vec<usize> = headers
        .iter()
        .enumerate()
        .filter(|(_, h)| *h == "field" || h.starts_with("ps_"))
        .map(|(i, _)| i)
        .collect();
    rdr.records()
        .map(|r| {
            let r = r.unwrap();
            keep.iter().map(|&i| r[i].to_string()).collect()
        })
        .collect()
}

fn dup_header_rows(first_header: &'static str) -> Vec<Vec<String>> {
    vec![
        svec!["a", "b", first_header],
        svec!["1", "10", "100"],
        svec!["2", "20", "300"],
        svec!["4", "30", "700"],
        svec!["5", "40", "900"],
        svec!["9", "50", "1100"],
    ]
}

#[test]
fn pragmastat_cache_append_duplicate_headers() {
    // columns sharing a header name each get their own ps_* results, equal to the same file with
    // the twin renamed - on the first run and on a --force rerun over the reused cache
    let wrk = Workdir::new("pragmastat_cache_append_duplicate_headers");
    wrk.create("dup.csv", dup_header_rows("a"));
    wrk.create("renamed.csv", dup_header_rows("a_2"));

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("renamed.csv");
    wrk.assert_success(&mut cmd);
    let mut expected = ps_rows(&wrk.path("renamed.stats.csv"));
    expected[2][0] = "a".to_string();
    assert_ne!(expected[0][1..], expected[2][1..]);

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("dup.csv");
    wrk.assert_success(&mut cmd);
    assert_eq!(ps_rows(&wrk.path("dup.stats.csv")), expected);

    let mut cmd = wrk.command("pragmastat");
    cmd.args(["--force", "dup.csv"]);
    wrk.assert_success(&mut cmd);
    assert_eq!(ps_rows(&wrk.path("dup.stats.csv")), expected);
}

#[test]
fn pragmastat_cache_append_partial_duplicate_cover_left_empty() {
    // a cache that covers only one of two same-named columns can't say which one: its ps_*
    // columns stay empty (with a warning) rather than holding the other twin's results
    let wrk = Workdir::new("pragmastat_cache_append_partial_duplicate_cover");
    wrk.create("dup.csv", dup_header_rows("a"));
    let mut stats = wrk.command("stats");
    stats.args(["dup.csv", "--select", "3,2", "--output", "dup.stats.csv"]);
    wrk.assert_success(&mut stats);

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("dup.csv");
    wrk.assert_success(&mut cmd);
    let rows = ps_rows(&wrk.path("dup.stats.csv"));
    assert_eq!(rows[0][0], "a");
    assert!(rows[0][1..].iter().all(String::is_empty), "{rows:?}");
    assert_eq!(rows[1][0], "b");
    assert_eq!(rows[1][1], "5");
}

#[test]
fn pragmastat_cache_append_no_headers() {
    // `stats --no-headers` names its rows by 0-based column index; each must get its own
    // column's results (they used to land one row late)
    let wrk = Workdir::new("pragmastat_cache_append_no_headers");
    wrk.create(
        "data.csv",
        vec![
            svec!["1.0", "20.0"],
            svec!["4.0", "50.0"],
            svec!["7.0", "80.0"],
        ],
    );

    let mut cmd = wrk.command("pragmastat");
    cmd.args(["--no-headers", "data.csv"]);
    wrk.assert_success(&mut cmd);
    let rows = ps_rows(&wrk.path("data.stats.csv"));

    let mut standalone = wrk.command("pragmastat");
    standalone.args(["--standalone", "--no-headers", "data.csv"]);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut standalone);

    assert_eq!(rows.len(), 2);
    for (row, want) in rows.iter().zip(&got[1..]) {
        // ps_n..ps_spread_upper vs standalone n..spread_upper
        assert_eq!(row[1..], want[1..8], "{rows:?} vs {got:?}");
    }
    assert_eq!(rows[0][2], "4");
    assert_eq!(rows[1][2], "50");
}

#[test]
fn pragmastat_cache_append_baseline_selection_is_exact() {
    // a baseline computed in this run with `--select 3,1` maps its rows exactly (row 0 is column
    // 3), where the reused-cache rules can only map the two `a` rows by occurrence
    let wrk = Workdir::new("pragmastat_cache_append_baseline_selection_is_exact");
    wrk.create("dup.csv", dup_header_rows("a"));
    wrk.create("renamed.csv", dup_header_rows("a_2"));

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("renamed.csv");
    wrk.assert_success(&mut cmd);
    let renamed = ps_rows(&wrk.path("renamed.stats.csv"));

    let mut cmd = wrk.command("pragmastat");
    cmd.args(["--stats-options", "--select 3,1 --stats-jsonl", "dup.csv"]);
    wrk.assert_success(&mut cmd);
    let rows = ps_rows(&wrk.path("dup.stats.csv"));
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0][1..], renamed[2][1..], "row 0 is column 3");
    assert_eq!(rows[1][1..], renamed[0][1..], "row 1 is column 1");
}

fn no_headers_standalone(wrk: &Workdir) -> Vec<Vec<String>> {
    let mut standalone = wrk.command("pragmastat");
    standalone.args(["--standalone", "--no-headers", "data.csv"]);
    wrk.read_stdout(&mut standalone)
}

fn no_headers_data(wrk: &Workdir) {
    wrk.create(
        "data.csv",
        vec![
            svec!["1.0", "20.0"],
            svec!["4.0", "50.0"],
            svec!["7.0", "80.0"],
        ],
    );
}

#[test]
fn pragmastat_cache_append_no_headers_baseline_selection() {
    // without headers `stats` names rows by output position, so `--select 2,1` writes rows `0`
    // (column 2) and `1` (column 1); each must get its own column's results
    for (select, want_cols) in [("2", vec![2]), ("2,1", vec![2, 1])] {
        let wrk = Workdir::new(&format!(
            "pragmastat_cache_append_no_headers_sel_{}",
            select.replace(',', "_")
        ));
        no_headers_data(&wrk);
        let standalone = no_headers_standalone(&wrk);

        let mut cmd = wrk.command("pragmastat");
        cmd.args([
            "--no-headers",
            "--stats-options",
            &format!("--select {select} --stats-jsonl"),
            "data.csv",
        ]);
        wrk.assert_success(&mut cmd);
        let rows = ps_rows(&wrk.path("data.stats.csv"));
        assert_eq!(rows.len(), want_cols.len());
        for (row, col) in rows.iter().zip(want_cols) {
            assert_eq!(
                row[1..],
                standalone[col][1..8],
                "--select {select}: {rows:?}"
            );
        }
    }
}

#[test]
fn pragmastat_cache_append_no_headers_partial_cache_left_empty() {
    // a reused headerless cache that doesn't have one row per column can't say which column a
    // row is: its ps_* columns stay empty rather than holding another column's results
    let wrk = Workdir::new("pragmastat_cache_append_no_headers_partial_cache");
    no_headers_data(&wrk);
    let mut stats = wrk.command("stats");
    stats.args([
        "--no-headers",
        "data.csv",
        "--select",
        "2",
        "--output",
        "data.stats.csv",
    ]);
    wrk.assert_success(&mut stats);

    let mut cmd = wrk.command("pragmastat");
    cmd.args(["--no-headers", "data.csv"]);
    wrk.assert_success(&mut cmd);
    let rows = ps_rows(&wrk.path("data.stats.csv"));
    assert_eq!(rows.len(), 1);
    assert!(rows[0][1..].iter().all(String::is_empty), "{rows:?}");
}

// Read with `'`, the `"10"` cells keep their quotes, so a cache computed that way types `n`
// as String. pragmastat reads the input with the default quoting, so it must not trust such a
// cache to pick its columns, nor extend it as a baseline (#5105).
fn quote_cached_data(wrk: &Workdir) {
    wrk.create_from_string("data.csv", "id,n\n1,\"10\"\n2,\"20\"\n");
    let mut stats = wrk.command("stats");
    stats.args(["--quote", "'", "--stats-jsonl", "data.csv"]);
    wrk.assert_success(&mut stats);
}

#[test]
fn pragmastat_standalone_ignores_a_cache_parsed_otherwise() {
    let wrk = Workdir::new("pragmastat_standalone_ignores_a_cache_parsed_otherwise");
    quote_cached_data(&wrk);
    let mut cmd = wrk.command("pragmastat");
    cmd.args(["--standalone", "data.csv"]);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let fields: Vec<&str> = got.iter().skip(1).map(|r| r[0].as_str()).collect();
    assert_eq!(fields, ["id", "n"]);
}

#[test]
fn pragmastat_append_recomputes_a_baseline_parsed_otherwise() {
    let wrk = Workdir::new("pragmastat_append_recomputes_a_baseline_parsed_otherwise");
    quote_cached_data(&wrk);
    let mut cmd = wrk.command("pragmastat");
    cmd.arg("data.csv");
    let got = wrk.stderr_on_success(&mut cmd);
    assert!(got.contains("other CSV parsing options"), "{got}");
    // `n` is numeric again: ps_n, ps_center
    let rows = ps_rows(&wrk.path("data.stats.csv"));
    let n = rows.iter().find(|r| r[0] == "n").unwrap();
    assert_eq!(n[1..3], ["2", "15"], "{rows:?}");
}

// A later stats run without --stats-jsonl rewrites the sidecar but leaves the JSONL, so the
// sidecar no longer describes it: the stale `'`-quoted JSONL must not be trusted either.
#[test]
fn pragmastat_standalone_ignores_a_jsonl_older_than_its_sidecar() {
    let wrk = Workdir::new("pragmastat_standalone_ignores_a_jsonl_older_than_its_sidecar");
    quote_cached_data(&wrk);
    let mut restats = wrk.command("stats");
    restats.args(["--cache-threshold", "1", "data.csv"]);
    wrk.assert_success(&mut restats);

    let mut cmd = wrk.command("pragmastat");
    cmd.args(["--standalone", "data.csv"]);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let fields: Vec<&str> = got.iter().skip(1).map(|r| r[0].as_str()).collect();
    assert_eq!(fields, ["id", "n"]);
}

// A --flexible baseline is accepted when --stats-options asks for one, so the column types
// must come from that same cache, or the date column is read as numbers.
#[test]
fn pragmastat_append_flexible_baseline_keeps_its_column_types() {
    let wrk = Workdir::new("pragmastat_append_flexible_baseline_keeps_its_column_types");
    wrk.create_from_string(
        "data.csv",
        "d,x\n2020-01-01,1\n2020-02-01,2\n2020-03-01,3\n",
    );
    let options = "--flexible --infer-dates --stats-jsonl";
    let mut stats = wrk.command("stats");
    stats.args(options.split(' ')).arg("data.csv");
    wrk.assert_success(&mut stats);

    let mut cmd = wrk.command("pragmastat");
    cmd.args(["--stats-options", options, "data.csv"]);
    wrk.assert_success(&mut cmd);
    let rows = ps_rows(&wrk.path("data.stats.csv"));
    let d = rows.iter().find(|r| r[0] == "d").unwrap();
    assert_eq!(d[1], "3", "{rows:?}");
}

// #5214: `stats` succeeds without a cache in a read-only directory, so a stale stats CSV it
// could not replace must not be used as the baseline.
#[cfg(unix)]
#[test]
fn pragmastat_stale_baseline_in_read_only_directory_is_an_error() {
    use std::os::unix::fs::PermissionsExt;

    let wrk = Workdir::new("pragmastat_stale_baseline_in_read_only_directory_is_an_error");
    wrk.create_subdir("ro").unwrap();
    wrk.create(
        "ro/data.csv",
        vec![svec!["v"], svec!["1"], svec!["2"], svec!["3"]],
    );
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.args(["--everything", "--cache-threshold", "1", "ro/data.csv"]);
    wrk.assert_success(&mut stats_cmd);
    let stale_stats = std::fs::read_to_string(wrk.path("ro/data.stats.csv")).unwrap();

    // the input changes after its stats were cached; mtimes can be as coarse as a second
    std::thread::sleep(std::time::Duration::from_millis(1100));
    wrk.create(
        "ro/data.csv",
        vec![svec!["v"], svec!["100"], svec!["200"], svec!["300"]],
    );
    let ro_dir = wrk.path("ro");
    std::fs::set_permissions(&ro_dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    // root ignores directory permissions, so the directory is not read-only for it
    let probe = ro_dir.join("probe");
    let is_read_only = std::fs::File::create(&probe).is_err();
    let _ = std::fs::remove_file(&probe);

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("ro/data.csv");
    let output = wrk.output(&mut cmd);

    // restore before asserting, so a failure still leaves a removable workdir
    std::fs::set_permissions(&ro_dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    if !is_read_only {
        return;
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "used a stale baseline: {stderr}");
    assert!(
        stderr.contains("could not be recomputed, as its directory is not writable"),
        "{stderr}"
    );
    assert_eq!(
        std::fs::read_to_string(wrk.path("ro/data.stats.csv")).unwrap(),
        stale_stats
    );
}
