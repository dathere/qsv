use newline_converter::dos2unix;

use crate::workdir::Workdir;

fn data(headers: bool) -> Vec<Vec<String>> {
    let mut rows = vec![
        svec!["foobar", "barfoo"],
        svec!["a", "b"],
        svec!["barfoo", "foobar"],
        svec!["is waldo here", "spot"],
        svec!["Ḟooƀar", "ḃarḟoo"],
        svec!["bleh", "no, Waldo is there"],
    ];
    if headers {
        rows.insert(0, svec!["h1", "h2"]);
    }
    rows
}

fn data_with_regex_chars(headers: bool) -> Vec<Vec<String>> {
    let mut rows = vec![
        svec!["foo$bar^", "barfoo"],
        svec!["a", "b"],
        svec!["$bar^foo", "foobar"],
        svec!["is wal[do] here", "spot"],
        svec!["Ḟooƀar", "$ḃar^ḟoo"],
        svec!["bleh", "no, Wal[do] is there"],
    ];
    if headers {
        rows.insert(0, svec!["h1", "h2"]);
    }
    rows
}

fn regexset_file() -> Vec<Vec<String>> {
    let rows = vec![svec!["^foo"], svec!["bar$"], svec!["waldo"]];
    rows
}

fn regexset_literal_file() -> Vec<Vec<String>> {
    let rows = vec![svec!["$bar^"], svec!["[do]"]];
    rows
}

fn regexset_exact_file() -> Vec<Vec<String>> {
    let rows = vec![svec!["foo$bar^"], svec!["is wal[do] here"]];
    rows
}

fn data_with_dots(headers: bool) -> Vec<Vec<String>> {
    let mut rows = vec![
        svec!["1", "JM Bloggs"],
        svec!["2", "F. J. Bloggs"],
        svec!["3", "J. Bloggs"],
    ];
    if headers {
        rows.insert(0, svec!["id", "name"]);
    }
    rows
}

fn regexset_exact_dots_file() -> Vec<Vec<String>> {
    let rows = vec![svec!["J. Bloggs"]];
    rows
}

fn regexset_no_match_file() -> Vec<Vec<String>> {
    let rows = vec![svec!["^blah"], svec!["bloop$"], svec!["joel"]];
    rows
}

fn regexset_unicode_file() -> Vec<Vec<String>> {
    let rows = vec![svec!["^foo"], svec!["bar$"], svec!["waldo"], svec!["^Ḟoo"]];
    rows
}

fn empty_regexset_file() -> Vec<Vec<String>> {
    let rows = vec![svec![""]];
    rows
}

#[test]
fn searchset() {
    let wrk = Workdir::new("searchset");
    wrk.create("data.csv", data(true));
    wrk.create("regexset.txt", regexset_file());
    let mut cmd = wrk.command("searchset");
    cmd.arg("regexset.txt").arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["h1", "h2"],
        svec!["foobar", "barfoo"],
        svec!["barfoo", "foobar"],
        svec!["is waldo here", "spot"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn searchset_indexed_parallel() {
    let wrk = Workdir::new("searchset_indexed_parallel");
    let data = wrk.load_test_resource("boston311-100.csv");
    wrk.create_from_string("data.csv", &data);
    wrk.create_from_string("regexset.txt", "Brighton\nMission Hill");
    let mut cmd = wrk.command("searchset");
    cmd.arg("regexset.txt").arg("data.csv");

    let got: String = wrk.stdout_on_success(&mut cmd);
    let expected = "case_enquiry_id,open_dt,target_dt,closed_dt,ontime,case_status,closure_reason,case_title,subject,reason,type,queue,department,submittedphoto,closedphoto,location,fire_district,pwd_district,city_council_district,police_district,neighborhood,neighborhood_services_district,ward,precinct,location_street_name,location_zipcode,latitude,longitude,source\n101004113747,2022-01-01 23:46:09,2022-01-17 08:30:00,2022-01-02 11:03:10,ONTIME,Closed,Case Closed. Closed date : Sun Jan 02 11:03:10 EST 2022 Noted Case noted. Duplicate case. Posts already marked for contractor to repair.  ,Street Light Outages,Public Works Department,Street Lights,Street Light Outages,PWDx_Street Light Outages,PWDx,https://311.boston.gov/media/boston/report/photos/61d12e0705bbcf180c29cfc2/report.jpg,,103 N Beacon St  Brighton  MA  02135,11,04,9,D14,Brighton,15,22,2205,103 N Beacon St,02135,42.3549,-71.143,Citizens Connect App\n101004113751,2022-01-01 23:53:44,2022-03-07 08:30:00,,OVERDUE,Open, ,Graffiti Removal,Property Management,Graffiti,Graffiti Removal,PROP_GRAF_GraffitiRemoval,PROP,https://311.boston.gov/media/boston/report/photos/61d12fc905bbcf180c29d11e/report.jpg,,1270 Commonwealth Ave  Allston  MA  02134,11,04,9,D14,Allston / Brighton,15,Ward 21,2105,1270 Commonwealth Ave,02134,42.3492,-71.1325,Citizens Connect App\n101004114593,2022-01-03 09:58:36,2022-01-04 09:58:36,2022-01-03 11:58:53,ONTIME,Closed,Case Closed. Closed date : Mon Jan 03 11:58:53 EST 2022 Resolved Picked up.  ,Pick up Dead Animal,Public Works Department,Street Cleaning,Pick up Dead Animal,PWDx_District 04: Allston/Brighton,PWDx,,,INTERSECTION of Greymere Rd & Washington St  Brighton  MA  ,11,04,8,D14,Allston / Brighton,15,22,2210,INTERSECTION Greymere Rd & Washington St,,42.3594,-71.0587,Citizens Connect App\n101004114624,2022-01-03 10:12:00,2022-05-03 10:12:36,2022-01-13 14:12:46,ONTIME,Closed,Case Closed. Closed date : Thu Jan 13 14:12:46 EST 2022 Noted Violations found. Notice written. ,SCHEDULED Pest Infestation - Residential,Inspectional Services,Housing,Pest Infestation - Residential,ISD_Housing (INTERNAL),ISD,,,20 Washington St  Brighton  MA  02135,11,04,9,D14,Allston / Brighton,15,Ward 21,2112,20 Washington St,02135,42.3425,-71.1412,Constituent Call\n101004114724,2022-01-03 11:36:21,,2022-01-04 16:31:31,ONTIME,Closed,Case Closed. Closed date : 2022-01-04 16:31:31.297 Bulk Item Automation ,Schedule Bulk Item Pickup,Public Works Department,Sanitation,Schedule a Bulk Item Pickup SS,PWDx_Schedule a Bulk Item Pickup,PWDx,,,352 Riverway  Boston  MA  02115,4,10A,8,B2,Mission Hill,14,Ward 10,1004,352 Riverway,02115,42.3335,-71.1113,Self Service\n101004115369,2022-01-04 06:15:33,2022-01-05 08:30:00,2022-01-04 10:00:57,ONTIME,Closed,Case Closed. Closed date : 2022-01-04 10:00:57.823 Case Noted ,Parking Enforcement,Transportation - Traffic Division,Enforcement & Abandoned Vehicles,Parking Enforcement,BTDT_Parking Enforcement,BTDT,https://311.boston.gov/media/boston/report/photos/61d42c4905bbcf180c2b73f2/report.jpg,,14 Wiltshire Rd  Brighton  MA  02135,11,04,9,D14,Allston / Brighton,15,Ward 22,2209,14 Wiltshire Rd,02135,42.3434,-71.1546,Citizens Connect App";
    assert_eq!(got, expected);

    // now index the file
    let mut cmd = wrk.command("index");
    cmd.arg("data.csv");
    wrk.assert_success(&mut cmd);

    // should still have the same output
    let mut cmd = wrk.command("searchset");
    cmd.arg("regexset.txt").arg("data.csv");

    let got: String = wrk.stdout_on_success(&mut cmd);
    assert_eq!(got, expected);
}

#[test]
fn searchset_indexed_parallel_quick() {
    // regression: parallel --quick must report the same earliest-match row
    // as sequential and produce no stdout
    let wrk = Workdir::new("searchset_indexed_parallel_quick");
    let data = wrk.load_test_resource("boston311-100.csv");
    wrk.create_from_string("data.csv", &data);
    wrk.create_from_string("regexset.txt", "Brighton\nMission Hill");

    // index the file
    let mut idx_cmd = wrk.command("index");
    idx_cmd.arg("data.csv");
    wrk.assert_success(&mut idx_cmd);

    // sequential baseline (--jobs 1 routes to sequential_search)
    let mut seq_cmd = wrk.command("searchset");
    seq_cmd
        .arg("regexset.txt")
        .arg("--quick")
        .arg("--jobs")
        .arg("1")
        .arg("data.csv");
    let seq_err = wrk.stderr_on_success(&mut seq_cmd);

    // parallel run
    let mut par_cmd = wrk.command("searchset");
    par_cmd
        .arg("regexset.txt")
        .arg("--quick")
        .arg("--jobs")
        .arg("4")
        .arg("data.csv");
    let (par_out, par_err): (String, String) = wrk.stdout_and_stderr_on_success(&mut par_cmd);

    // Same earliest-match row regardless of parallelism
    assert_eq!(seq_err, par_err);
    assert!(!seq_err.trim().is_empty());

    // --quick produces no stdout
    assert_eq!(par_out, "");
}

#[test]
fn searchset_indexed_parallel_quick_json() {
    // regression: per USAGE, searchset's --quick is "Ignored if --json is
    // enabled" - --json must scan all records and print the full JSON summary
    // to stderr, NOT exit early on first match.
    let wrk = Workdir::new("searchset_indexed_parallel_quick_json");
    let data = wrk.load_test_resource("boston311-100.csv");
    wrk.create_from_string("data.csv", &data);
    wrk.create_from_string("regexset.txt", "Brighton\nMission Hill");

    // index the file
    let mut idx_cmd = wrk.command("index");
    idx_cmd.arg("data.csv");
    wrk.assert_success(&mut idx_cmd);

    // parallel run: --quick + --json must NOT short-circuit
    let mut cmd = wrk.command("searchset");
    cmd.arg("regexset.txt")
        .arg("--quick")
        .arg("--json")
        .arg("--jobs")
        .arg("4")
        .arg("data.csv");
    let stderr = wrk.stderr_on_success(&mut cmd);

    // stderr must be a JSON summary, not a single row number
    let json: serde_json::Value = serde_json::from_str(stderr.trim())
        .expect("stderr should be a JSON summary when --json is set");
    // record_count reflects full scan (boston311-100.csv has 100 records);
    // assert > 1 to prove --quick did not exit on the first match.
    let record_count = json["record_count"].as_u64().expect("record_count");
    assert!(
        record_count > 1,
        "record_count should reflect a full scan, got {record_count}"
    );
    // rows_with_matches > 1 also proves we didn't break on first match
    let rows_with_matches = json["rows_with_matches"]
        .as_u64()
        .expect("rows_with_matches");
    assert!(
        rows_with_matches > 1,
        "rows_with_matches should be > 1 (--quick is ignored under --json), got \
         {rows_with_matches}"
    );
}

fn searchset_json_summary(wrk: &Workdir, extra: &[&str]) -> String {
    let mut cmd = wrk.command("searchset");
    cmd.args(["regexset.txt", "data.csv", "--json"]).args(extra);
    wrk.stderr_on_success(&mut cmd).trim().to_string()
}

#[test]
fn searchset_json_total_matches_without_flag() {
    // regression: total_matches was always 0 unless --flag was also given
    let wrk = Workdir::new("searchset_json_total_matches_without_flag");
    wrk.create("data.csv", data(true));
    wrk.create("regexset.txt", regexset_file());

    // "foobar" matches both ^foo and bar$, so there are more matches than matching rows
    let expected = r#"{"rows_with_matches":3,"total_matches":5,"record_count":6}"#;

    // sequential (no index yet)
    assert_eq!(searchset_json_summary(&wrk, &[]), expected);
    assert_eq!(searchset_json_summary(&wrk, &["--flag", "f"]), expected);

    let mut idx_cmd = wrk.command("index");
    idx_cmd.arg("data.csv");
    wrk.assert_success(&mut idx_cmd);

    // parallel
    let jobs = ["--jobs", "4"];
    assert_eq!(searchset_json_summary(&wrk, &jobs), expected);
    assert_eq!(
        searchset_json_summary(&wrk, &[&jobs[..], &["--flag", "f"]].concat()),
        expected
    );
}

#[test]
fn searchset_indexed_no_data_rows() {
    // regression: with an index, a CSV with only a header row returned early: no --json
    // summary, no header row and exit code 0, unlike the same run without an index
    let wrk = Workdir::new("searchset_indexed_no_data_rows");
    wrk.create("data.csv", vec![svec!["h1", "h2"]]);
    wrk.create("regexset.txt", regexset_file());

    let run = |extra: &[&str]| {
        let mut cmd = wrk.command("searchset");
        cmd.args(["regexset.txt", "data.csv", "--jobs", "4"])
            .args(extra);
        let o = wrk.output(&mut cmd);
        (
            o.status.code(),
            String::from_utf8(o.stdout).unwrap(),
            String::from_utf8(o.stderr).unwrap(),
        )
    };
    let check = || {
        let summary = r#"{"rows_with_matches":0,"total_matches":0,"record_count":0}"#;
        assert_eq!(
            run(&["--json"]),
            (Some(0), "h1,h2\n".to_string(), format!("{summary}\n"))
        );
        assert_eq!(run(&[]), (Some(1), "h1,h2\n".to_string(), String::new()));
        assert_eq!(
            run(&["--flag", "f", "--not-one"]),
            (Some(0), "h1,h2,f\n".to_string(), String::new())
        );
    };

    // sequential (no index yet)
    check();

    let mut idx_cmd = wrk.command("index");
    idx_cmd.arg("data.csv");
    wrk.assert_success(&mut idx_cmd);

    // indexed
    check();
}

#[test]
fn searchset_json_total_matches_flag_invert_match() {
    // regression: with an index, --flag --invert-match reported 0 total_matches,
    // unlike the same run without an index
    let wrk = Workdir::new("searchset_json_total_matches_flag_invert_match");
    wrk.create("data.csv", data(true));
    wrk.create(
        "regexset.txt",
        vec![svec!["^foo"], svec!["bar$"], svec!["oob"]],
    );

    // 2 rows match all 3 regexes, and the 4 other rows are written
    let expected = r#"{"rows_with_matches":4,"total_matches":6,"record_count":6}"#;
    let args = ["--flag", "f", "--invert-match", "--jobs", "4"];

    // sequential (no index yet)
    assert_eq!(searchset_json_summary(&wrk, &args), expected);

    let mut idx_cmd = wrk.command("index");
    idx_cmd.arg("data.csv");
    wrk.assert_success(&mut idx_cmd);

    // parallel
    assert_eq!(searchset_json_summary(&wrk, &args), expected);
}

#[test]
fn searchset_indexed_parallel_invert_match() {
    // covers: the parallel filter-mode optimization that drops non-matched
    // rows in workers must still produce identical output to sequential mode
    // when --invert-match flips the meaning of "matched"
    let wrk = Workdir::new("searchset_indexed_parallel_invert_match");
    let data = wrk.load_test_resource("boston311-100.csv");
    wrk.create_from_string("data.csv", &data);
    wrk.create_from_string("regexset.txt", "Brighton\nMission Hill");

    // sequential baseline (no index yet)
    let mut seq_cmd = wrk.command("searchset");
    seq_cmd
        .arg("regexset.txt")
        .arg("--invert-match")
        .arg("data.csv");
    let seq_out: String = wrk.stdout_on_success(&mut seq_cmd);

    // index and run in parallel
    let mut idx_cmd = wrk.command("index");
    idx_cmd.arg("data.csv");
    wrk.assert_success(&mut idx_cmd);

    let mut par_cmd = wrk.command("searchset");
    par_cmd
        .arg("regexset.txt")
        .arg("--invert-match")
        .arg("--jobs")
        .arg("4")
        .arg("data.csv");
    let par_out: String = wrk.stdout_on_success(&mut par_cmd);

    assert_eq!(seq_out, par_out);
}

#[test]
fn searchset_match() {
    let wrk = Workdir::new("searchset_match");
    wrk.create("data.csv", data(true));
    wrk.create("regexset.txt", regexset_file());
    let mut cmd = wrk.command("searchset");
    cmd.arg("regexset.txt").arg("data.csv");

    wrk.assert_success(&mut cmd);
}

#[test]
fn searchset_match_count() {
    let wrk = Workdir::new("searchset_match");
    wrk.create("data.csv", data(true));
    wrk.create("regexset.txt", regexset_file());
    let mut cmd = wrk.command("searchset");
    cmd.arg("regexset.txt").arg("--count").arg("data.csv");

    let got = wrk.stderr_on_success(&mut cmd);
    let expected = "3\n";
    assert_eq!(got, expected);
}

#[test]
fn searchset_quick() {
    let wrk = Workdir::new("searchset_quick");
    wrk.create("data.csv", data(true));
    wrk.create("regexset.txt", regexset_file());
    let mut cmd = wrk.command("searchset");
    cmd.arg("regexset.txt").arg("--quick").arg("data.csv");

    let (got, got_err): (String, String) = wrk.stdout_and_stderr_on_success(&mut cmd);
    assert_eq!(got_err, "1\n");
    assert_eq!(got, "");
}

#[test]
fn searchset_nomatch() {
    let wrk = Workdir::new("searchset_nomatch");
    wrk.create("data.csv", data(true));
    wrk.create("regexset.txt", regexset_no_match_file());
    let mut cmd = wrk.command("searchset");
    cmd.arg("regexset.txt").arg("data.csv");

    wrk.assert_err(&mut cmd);
}

#[test]
fn searchset_quick_nomatch() {
    let wrk = Workdir::new("searchset_quick_nomatch");
    wrk.create("data.csv", data(true));
    wrk.create("regexset.txt", regexset_no_match_file());
    let mut cmd = wrk.command("searchset");
    cmd.arg("regexset.txt").arg("--quick").arg("data.csv");

    wrk.assert_err(&mut cmd);
}

/// With no match, --quick reports no row: plain --quick fails silently (exit 1), and
/// --not-one succeeds silently. Before, the sequential path printed the row COUNT with
/// --not-one, which a caller reads as the row of a match.
#[test]
fn searchset_quick_nomatch_reports_no_row() {
    let wrk = Workdir::new("searchset_quick_nomatch_reports_no_row");
    wrk.create("data.csv", data(true));
    wrk.create("regexset.txt", regexset_no_match_file());

    let mut cmd = wrk.command("searchset");
    cmd.arg("regexset.txt").arg("--quick").arg("data.csv");
    assert_eq!(wrk.stderr_on_error(&mut cmd), "");

    let mut cmd = wrk.command("searchset");
    cmd.arg("regexset.txt")
        .arg("--quick")
        .arg("--not-one")
        .arg("data.csv");
    let (got, got_err): (String, String) = wrk.stdout_and_stderr_on_success(&mut cmd);
    assert_eq!(got_err, "");
    assert_eq!(got, "");

    // the indexed (parallel) path agrees
    let mut idx = wrk.command("index");
    idx.arg("data.csv");
    wrk.assert_success(&mut idx);
    let mut cmd = wrk.command("searchset");
    cmd.arg("regexset.txt")
        .arg("--quick")
        .arg("--not-one")
        .args(["--jobs", "2"])
        .arg("data.csv");
    assert_eq!(wrk.stderr_on_success(&mut cmd), "");
}

#[test]
fn searchset_unicode() {
    let wrk = Workdir::new("searchset");
    wrk.create("data.csv", data(true));
    wrk.create("regexset_unicode.txt", regexset_unicode_file());
    let mut cmd = wrk.command("searchset");
    cmd.arg("regexset_unicode.txt").arg("data.csv");
    cmd.arg("--unicode");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["h1", "h2"],
        svec!["foobar", "barfoo"],
        svec!["barfoo", "foobar"],
        svec!["is waldo here", "spot"],
        svec!["Ḟooƀar", "ḃarḟoo"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn searchset_unicode_envvar() {
    let wrk = Workdir::new("searchset");
    wrk.create("data.csv", data(true));
    wrk.create("regexset_unicode.txt", regexset_unicode_file());
    let mut cmd = wrk.command("searchset");
    cmd.env("QSV_REGEX_UNICODE", "1");
    cmd.arg("regexset_unicode.txt").arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["h1", "h2"],
        svec!["foobar", "barfoo"],
        svec!["barfoo", "foobar"],
        svec!["is waldo here", "spot"],
        svec!["Ḟooƀar", "ḃarḟoo"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn searchset_empty() {
    let wrk = Workdir::new("searchset_empty");
    wrk.create("data.csv", data(true));
    wrk.create("emptyregexset.txt", empty_regexset_file());
    let mut cmd = wrk.command("searchset");
    cmd.arg("emptyregexset.txt").arg("data.csv");

    wrk.assert_err(&mut cmd);
}

#[test]
fn searchset_empty_no_headers() {
    let wrk = Workdir::new("searchset_empty_no_headers");
    wrk.create("data.csv", data(true));
    wrk.create("emptyregexset.txt", empty_regexset_file());
    let mut cmd = wrk.command("searchset");
    cmd.arg("emptyregexset.txt").arg("data.csv");
    cmd.arg("--no-headers");

    wrk.assert_err(&mut cmd);
}

#[test]
fn searchset_ignore_case() {
    let wrk = Workdir::new("searchset");
    wrk.create("data.csv", data(true));
    wrk.create("regexset.txt", regexset_file());
    let mut cmd = wrk.command("searchset");
    cmd.arg("regexset.txt").arg("data.csv");
    cmd.arg("--ignore-case");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["h1", "h2"],
        svec!["foobar", "barfoo"],
        svec!["barfoo", "foobar"],
        svec!["is waldo here", "spot"],
        svec!["bleh", "no, Waldo is there"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn searchset_ignore_case_count() {
    let wrk = Workdir::new("searchset");
    wrk.create("data.csv", data(true));
    wrk.create("regexset.txt", regexset_file());
    let mut cmd = wrk.command("searchset");
    cmd.arg("regexset.txt").arg("--count").arg("data.csv");
    cmd.arg("--ignore-case");

    let (got, got_count): (Vec<Vec<String>>, String) =
        wrk.read_stdout_and_stderr_on_success(&mut cmd);
    let expected = vec![
        svec!["h1", "h2"],
        svec!["foobar", "barfoo"],
        svec!["barfoo", "foobar"],
        svec!["is waldo here", "spot"],
        svec!["bleh", "no, Waldo is there"],
    ];
    assert_eq!(got, expected);

    let expected = "4\n";
    assert_eq!(got_count, expected);
}

#[test]
fn searchset_no_headers() {
    let wrk = Workdir::new("searchset_no_headers");
    wrk.create("data.csv", data(false));
    wrk.create("regexset.txt", regexset_file());
    let mut cmd = wrk.command("searchset");
    cmd.arg("regexset.txt").arg("data.csv");
    cmd.arg("--no-headers");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["foobar", "barfoo"],
        svec!["barfoo", "foobar"],
        svec!["is waldo here", "spot"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn searchset_select() {
    let wrk = Workdir::new("searchset_select");
    wrk.create("data.csv", data(true));
    wrk.create("regexset.txt", regexset_file());
    let mut cmd = wrk.command("searchset");
    cmd.arg("regexset.txt").arg("data.csv");
    cmd.arg("--select").arg("h2");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["h1", "h2"], svec!["barfoo", "foobar"]];
    assert_eq!(got, expected);
}

#[test]
fn searchset_select_no_headers() {
    let wrk = Workdir::new("searchset_select_no_headers");
    wrk.create("data.csv", data(false));
    wrk.create("regexset.txt", regexset_file());
    let mut cmd = wrk.command("searchset");
    cmd.arg("regexset.txt").arg("data.csv");
    cmd.arg("--select").arg("2");
    cmd.arg("--no-headers");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["barfoo", "foobar"]];
    assert_eq!(got, expected);
}

#[test]
fn searchset_invert_match() {
    let wrk = Workdir::new("searchset_invert_match");
    wrk.create("data.csv", data(false));
    wrk.create("regexset.txt", regexset_file());
    let mut cmd = wrk.command("searchset");
    cmd.arg("regexset.txt").arg("data.csv");
    cmd.arg("--invert-match");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["foobar", "barfoo"],
        svec!["a", "b"],
        svec!["Ḟooƀar", "ḃarḟoo"],
        svec!["bleh", "no, Waldo is there"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn searchset_invert_match_no_headers() {
    let wrk = Workdir::new("searchset_invert_match");
    wrk.create("data.csv", data(false));
    wrk.create("regexset.txt", regexset_file());
    let mut cmd = wrk.command("searchset");
    cmd.arg("regexset.txt").arg("data.csv");
    cmd.arg("--invert-match");
    cmd.arg("--no-headers");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["a", "b"],
        svec!["Ḟooƀar", "ḃarḟoo"],
        svec!["bleh", "no, Waldo is there"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn searchset_flag() {
    let wrk = Workdir::new("searchset_flag");
    wrk.create("data.csv", data(true));
    wrk.create("regexset.txt", regexset_file());
    let mut cmd = wrk.command("searchset");
    cmd.arg("regexset.txt")
        .arg("data.csv")
        .args(["--flag", "flagged"]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["h1", "h2", "flagged"],
        svec!["foobar", "barfoo", "1;1,2"],
        svec!["a", "b", "0"],
        svec!["barfoo", "foobar", "3;1,2"],
        svec!["is waldo here", "spot", "4;3"],
        svec!["Ḟooƀar", "ḃarḟoo", "0"],
        svec!["bleh", "no, Waldo is there", "0"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn searchset_flag_invert_match() {
    let wrk = Workdir::new("searchset_flag");
    wrk.create("regexset.txt", regexset_file());
    wrk.create("data.csv", data(true));
    let mut cmd = wrk.command("searchset");
    cmd.arg("regexset.txt")
        .arg("data.csv")
        .args(["--flag", "flagged"]);
    cmd.arg("--invert-match");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["h1", "h2", "flagged"],
        svec!["foobar", "barfoo", "0"],
        svec!["a", "b", "2"],
        svec!["barfoo", "foobar", "0"],
        svec!["is waldo here", "spot", "0"],
        svec!["Ḟooƀar", "ḃarḟoo", "5"],
        svec!["bleh", "no, Waldo is there", "6"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn searchset_flag_complex() {
    let wrk = Workdir::new("searchset_flag_complex");
    let test_file = wrk.load_test_file("boston311-100-with-fake-pii.csv");
    let regex_file = wrk.load_test_file("pii_regex_searchset.txt");

    let mut cmd = wrk.command("searchset");
    cmd.arg(regex_file)
        .arg(test_file)
        .args(["--flag", "flagged"])
        .arg("--flag-matches-only")
        .arg("--json");

    let (got, got_stderr): (String, String) = wrk.stdout_and_stderr_on_success(&mut cmd);

    let expected = wrk.load_test_resource("boston311-100-pii-searchset.csv");
    assert_eq!(dos2unix(&got), dos2unix(&expected).trim_end());

    let expected_stderr = r#"{"rows_with_matches":5,"total_matches":6,"record_count":100}"#;
    assert_eq!(got_stderr.trim_end(), expected_stderr);
}

#[test]
fn searchset_flag_complex_unmatched_output() {
    let wrk = Workdir::new("searchset_flag_complex");
    let test_file = wrk.load_test_file("boston311-100-with-fake-pii.csv");
    let regex_file = wrk.load_test_file("pii_regex_searchset.txt");
    let nopii_file = wrk.load_test_resource("boston311-100-nopii-searchset.csv");

    let mut cmd = wrk.command("searchset");
    cmd.arg(regex_file)
        .arg(test_file)
        .args(["--flag", "flagged"])
        .arg("--flag-matches-only")
        .arg("--unmatched-output")
        .arg("unmatched.csv")
        .arg("--json");

    let (got, got_stderr): (String, String) = wrk.stdout_and_stderr_on_success(&mut cmd);

    let expected = wrk.load_test_resource("boston311-100-pii-searchset.csv");
    assert_eq!(dos2unix(&got), dos2unix(&expected).trim_end());

    let expected_stderr = r#"{"rows_with_matches":5,"total_matches":6,"record_count":100}"#;
    assert_eq!(got_stderr.trim_end(), expected_stderr);

    let unmatched_got: String = wrk.from_str(&wrk.path("unmatched.csv"));
    assert_eq!(unmatched_got, nopii_file);
}

#[test]
fn searchset_literal() {
    let wrk = Workdir::new("searchset_literal");
    wrk.create("data.csv", data_with_regex_chars(true));
    wrk.create("regexset.txt", regexset_literal_file());
    let mut cmd = wrk.command("searchset");
    cmd.arg("regexset.txt").arg("data.csv").arg("--literal");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["h1", "h2"],
        svec!["foo$bar^", "barfoo"],
        svec!["$bar^foo", "foobar"],
        svec!["is wal[do] here", "spot"],
        svec!["bleh", "no, Wal[do] is there"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn searchset_exact() {
    let wrk = Workdir::new("searchset_exact");
    wrk.create("data.csv", data_with_regex_chars(true));
    wrk.create("regexset.txt", regexset_exact_file());
    let mut cmd = wrk.command("searchset");
    cmd.arg("regexset.txt").arg("data.csv").arg("--exact");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["h1", "h2"],
        svec!["foo$bar^", "barfoo"],
        svec!["is wal[do] here", "spot"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn searchset_exact_with_dots() {
    let wrk = Workdir::new("searchset_exact_with_dots");
    wrk.create("data.csv", data_with_dots(true));
    wrk.create("regexset.txt", regexset_exact_dots_file());
    let mut cmd = wrk.command("searchset");
    cmd.arg("regexset.txt").arg("data.csv").arg("--exact");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    // Should only match "J. Bloggs" exactly, not "F. J. Bloggs" or "JM Bloggs"
    let expected = vec![svec!["id", "name"], svec!["3", "J. Bloggs"]];
    assert_eq!(got, expected);
}

#[test]
fn searchset_exact_case_insensitive() {
    let wrk = Workdir::new("searchset_exact_case_insensitive");
    wrk.create("data.csv", data_with_dots(true));
    wrk.create("regexset.txt", vec![svec!["j. bloggs"]]);
    let mut cmd = wrk.command("searchset");
    cmd.arg("regexset.txt")
        .arg("data.csv")
        .arg("--exact")
        .arg("--ignore-case");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["id", "name"], svec!["3", "J. Bloggs"]];
    assert_eq!(got, expected);
}

#[test]
fn searchset_exact_with_literal() {
    let wrk = Workdir::new("searchset_exact_with_literal");
    wrk.create("data.csv", data_with_dots(true));
    wrk.create("regexset.txt", regexset_exact_dots_file());
    let mut cmd = wrk.command("searchset");
    cmd.args(["regexset.txt", "data.csv", "--exact", "--literal"]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    // --literal must not turn --exact off and match "F. J. Bloggs"
    let expected = vec![svec!["id", "name"], svec!["3", "J. Bloggs"]];
    assert_eq!(got, expected);
}

#[test]
fn searchset_exact_no_match_substring() {
    let wrk = Workdir::new("searchset_exact_no_match_substring");
    wrk.create("data.csv", data_with_dots(true));
    wrk.create("regexset.txt", regexset_exact_dots_file());
    let mut cmd = wrk.command("searchset");
    cmd.arg("regexset.txt").arg("data.csv").arg("--exact");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    // Should NOT match "F. J. Bloggs" even though it contains "J. Bloggs" as substring
    let expected = vec![svec!["id", "name"], svec!["3", "J. Bloggs"]];
    assert_eq!(got, expected);
}

#[test]
fn searchset_comment_lines() {
    let wrk = Workdir::new("searchset_comment_lines");
    wrk.create("data.csv", data(true));
    // regexset file with comment lines (starting with #) and indented comments
    wrk.create_from_string(
        "regexset.txt",
        "# This is a comment\n^foo\n  # indented comment\nbar$\n# another comment\n",
    );
    let mut cmd = wrk.command("searchset");
    cmd.arg("regexset.txt").arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    // Should match the same rows as the regular regexset (^foo and bar$),
    // ignoring all comment lines
    let expected = vec![
        svec!["h1", "h2"],
        svec!["foobar", "barfoo"],
        svec!["barfoo", "foobar"],
    ];
    assert_eq!(got, expected);
}

// issue #4446: with an autoindex on a special-format input, `parallel_search`'s workers
// rebuilt `args.rconfig()` and resolved a DIFFERENT converted temp file than the one the
// parent indexed, so `indexed()` hit an absent sibling `.idx` and the run failed with
// "io error: No such file or directory" after emitting only the header. Workers now clone
// the already-resolved Config that `parallel_search` was handed all along.
//
// QSV_AUTOINDEX_SIZE=1 forces the autoindex; --jobs 4 is required because the parallel path
// is gated on njobs > 1.
#[test]
fn searchset_from_zip_parallel_autoindexed() {
    let wrk = Workdir::new("searchset_from_zip_parallel_autoindexed");
    let zip_file = wrk.load_test_file("boston311-100.csv.zip");
    let csv_file = wrk.load_test_file("boston311-100.csv");
    wrk.create_from_string("patterns.txt", "(?i)roxbury\n(?i)dorchester\n");

    let searchset_in = |input: &str| -> String {
        let mut cmd = wrk.command("searchset");
        cmd.env("QSV_AUTOINDEX_SIZE", "1")
            .args(["--jobs", "4"])
            .args(["--select", "neighborhood"])
            .arg("patterns.txt")
            .arg(input);
        wrk.stdout_on_success::<String>(&mut cmd)
    };

    let from_zip = searchset_in(&zip_file);
    let from_csv = searchset_in(&csv_file);

    // matched rows, not just the header - a fix that silently produced nothing would
    // otherwise satisfy the equality check below
    assert!(
        from_zip.lines().count() > 1,
        "searchset over a .zip input returned no matching rows"
    );
    assert_eq!(
        from_zip, from_csv,
        "searchset over a .zip input must equal searchset over the same data uncompressed"
    );
}

#[test]
fn searchset_piped_stdin_large() {
    // the record count for --json/progress used a second reader, which consumed piped stdin
    // past the main reader's 128 KiB buffer and failed with a CSV field-count error
    let wrk = Workdir::new("searchset_piped_stdin_large");
    wrk.create_from_string("regex.txt", "^g1$\n");
    let mut cmd = wrk.command("searchset");
    cmd.args(["regex.txt", "-s", "grp", "--json"]);
    let output = wrk.output_with_piped_stdin(&mut cmd, crate::workdir::piped_stdin_csv().into());
    assert!(output.status.success(), "{output:?}");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut lines = stdout.lines();
    assert_eq!(lines.next(), Some("id,grp,txt"));
    let rows: Vec<&str> = lines.collect();
    assert_eq!(rows.len(), crate::workdir::PIPED_STDIN_ROWS / 4);
    assert!(rows.iter().all(|r| r.contains(",g1,")));

    let stderr = String::from_utf8_lossy(&output.stderr);
    let summary: serde_json::Value = serde_json::from_str(stderr.trim()).unwrap();
    assert_eq!(summary["record_count"], crate::workdir::PIPED_STDIN_ROWS);
    assert_eq!(
        summary["rows_with_matches"],
        crate::workdir::PIPED_STDIN_ROWS / 4
    );
}
