use crate::workdir::Workdir;

#[test]
fn validate_good_csv() {
    let wrk = Workdir::new("validate").flexible(true);
    wrk.create(
        "data.csv",
        vec![
            svec!["title", "name", "age"],
            svec!["Professor", "Xaviers", "60"],
            svec!["Prisoner", "Magneto", "90"],
            svec!["First Class Student", "Iceman", "14"],
        ],
    );
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv");

    wrk.assert_success(&mut cmd);
}

#[test]
fn validate_good_tab() {
    let wrk = Workdir::new("validate_good_tab").flexible(true);
    let tabfile = wrk.load_test_file("boston311-100.tab");
    let mut cmd = wrk.command("validate");
    cmd.arg(tabfile);

    let got: String = wrk.stdout_on_success(&mut cmd);
    let expected = r#"Valid: 29 Columns: ("case_enquiry_id", "open_dt", "target_dt", "closed_dt", "ontime", "case_status", "closure_reason", "case_title", "subject", "reason", "type", "queue", "department", "submittedphoto", "closedphoto", "location", "fire_district", "pwd_district", "city_council_district", "police_district", "neighborhood", "neighborhood_services_district", "ward", "precinct", "location_street_name", "location_zipcode", "latitude", "longitude", "source"); Records: 100; Delimiter: TAB"#;
    assert_eq!(got, expected);
}

#[test]
fn validate_bad_tsv() {
    let wrk = Workdir::new("validate_bad_tsv").flexible(true);
    let tabfile = wrk.load_test_file("boston311-100-bad.tsv");
    let mut cmd = wrk.command("validate");
    cmd.arg(tabfile);

    wrk.assert_err(&mut cmd);
}

#[test]
fn validate_good_csv_msg() {
    let wrk = Workdir::new("validate_good_csv_msg").flexible(true);
    wrk.create(
        "data.csv",
        vec![
            svec!["title", "name", "real age (earth years)"],
            svec!["Professor", "Xaviers", "60"],
            svec!["Prisoner", "Magneto", "90"],
            svec!["First Class Student", "Iceman", "14"],
        ],
    );
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv");

    let got: String = wrk.stdout(&mut cmd);
    let expected = r#"Valid: 3 Columns: ("title", "name", "real age (earth years)"); Records: 3; Delimiter: ,"#;
    assert_eq!(got, expected);
}

#[test]
fn validate_empty_csv_msg() {
    let wrk = Workdir::new("validate_empty_csv_msg").flexible(true);
    wrk.create(
        "data.csv",
        vec![svec!["title", "name", "real age (earth years)"]],
    );
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv");

    let got: String = wrk.stdout(&mut cmd);
    let expected = r#"Valid: 3 Columns: ("title", "name", "real age (earth years)"); Records: 0; Delimiter: ,"#;
    assert_eq!(got, expected);
}

#[test]
fn validate_good_csv_pretty_json() {
    let wrk = Workdir::new("validate_good_csv_pretty_json").flexible(true);
    wrk.create(
        "data.csv",
        vec![
            svec!["title", "name", "real age (earth years)"],
            svec!["Professor", "Xaviers", "60"],
            svec!["Prisoner", "Magneto", "90"],
            svec!["First Class Student", "Iceman", "14"],
        ],
    );
    let mut cmd = wrk.command("validate");
    cmd.arg("--pretty-json").arg("data.csv");

    let got: String = wrk.stdout(&mut cmd);
    let expected = r#"{
  "delimiter_char": ",","header_row": true,"quote_char": "\"","num_records": 3,"num_fields": 3,"fields": [
    "title",
    "name",
    "real age (earth years)"
  ]
}"#;
    assert_eq!(got, expected);
}

#[test]
fn validate_good_csv_json() {
    let wrk = Workdir::new("validate_good_csv_json").flexible(true);
    wrk.create(
        "data.csv",
        vec![
            svec!["title", "name", "age"],
            svec!["Professor", "Xaviers", "60"],
            svec!["Prisoner", "Magneto", "90"],
            svec!["First Class Student", "Iceman", "14"],
        ],
    );
    let mut cmd = wrk.command("validate");
    cmd.arg("--json").arg("data.csv");

    let got: String = wrk.stdout(&mut cmd);
    let expected = r#"{"delimiter_char":",","header_row":true,"quote_char":"\"","num_records":3,"num_fields":3,"fields":["title","name","age"]}"#;
    assert_eq!(got, expected);
}

#[test]
fn validate_bad_csv() {
    let wrk = Workdir::new("validate").flexible(true);
    wrk.create(
        "data.csv",
        vec![
            svec!["title", "name", "age"],
            svec!["Professor", "Xaviers", "60"],
            svec!["Magneto", "90",],
            svec!["First Class Student", "Iceman", "14"],
        ],
    );
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv");

    let got: String = wrk.stderr_on_error(&mut cmd);
    let expected = r#"Validation error: CSV error: record 2 (line: 3, byte: 36): found record with 2 fields, but the previous record has 3 fields.
Use `qsv fixlengths` to fix record length issues.
"#;
    assert_eq!(got, expected);
}

#[test]
fn validate_bad_csv_first_record() {
    let wrk = Workdir::new("validate_bad_csv_first_record").flexible(true);
    wrk.create(
        "data.csv",
        vec![
            svec!["title", "name", "age"],
            svec!["Professor", "Xaviers",],
            svec!["Doctor", "Magneto", "90",],
            svec!["First Class Student", "Iceman", "14"],
        ],
    );
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv");

    let got: String = wrk.stderr_on_error(&mut cmd);
    let expected = r#"Validation error: CSV error: record 1 (line: 2, byte: 15): found record with 2 fields, but the previous record has 3 fields.
Use `qsv fixlengths` to fix record length issues.
"#;
    assert_eq!(got, expected);
}

#[test]
fn validate_bad_csv_last_record() {
    let wrk = Workdir::new("validate_bad_csv_last_record").flexible(true);
    wrk.create(
        "data.csv",
        vec![
            svec!["title", "name", "age"],
            svec!["Professor", "Xaviers", "60"],
            svec!["Doctor", "Magneto", "90"],
            svec!["First Class Student", "Iceman", "14", "extra field"],
        ],
    );
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv");

    let got: String = wrk.stderr_on_error(&mut cmd);
    let expected = r#"Validation error: CSV error: record 3 (line: 4, byte: 54): found record with 4 fields, but the previous record has 3 fields.
Use `qsv fixlengths` to fix record length issues.
"#;
    assert_eq!(got, expected);
}

#[test]
fn validate_split_ragged_rfc4180() {
    let wrk = Workdir::new("validate_split_ragged_rfc4180").flexible(true);
    wrk.create(
        "data.csv",
        vec![
            svec!["title", "name", "age"],
            svec!["Professor", "Xaviers", "60"],
            svec!["Magneto", "90"], // ragged: too few
            svec!["First Class Student", "Iceman", "14"],
            svec!["Extra", "Field", "Here", "Boom"], // ragged: too many
        ],
    );
    let mut cmd = wrk.command("validate");
    cmd.arg("--split-ragged").arg("data.csv");

    // ragged rows quarantined -> non-zero exit
    wrk.assert_err(&mut cmd);

    // well-formed rows go to .valid
    let valid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.valid");
    assert_eq!(
        valid_records,
        vec![
            svec!["Professor", "Xaviers", "60"],
            svec!["First Class Student", "Iceman", "14"],
        ]
    );

    // ragged rows go to .invalid (read as text since widths vary)
    let invalid_output = wrk.read_to_string("data.csv.invalid").unwrap();
    assert_eq!(
        invalid_output,
        "title,name,age\nMagneto,90\nExtra,Field,Here,Boom\n"
    );

    // report lists the ragged rows with 1-based data-row numbers
    let errors = wrk
        .read_to_string("data.csv.validation-errors.tsv")
        .unwrap();
    assert_eq!(
        errors,
        "row_number\tfield\terror\n2\t<RECORD>\tfound 2 fields, but expected \
         3\n4\t<RECORD>\tfound 4 fields, but expected 3\n"
    );
}

#[test]
fn validate_split_ragged_no_headers() {
    let wrk = Workdir::new("validate_split_ragged_no_headers").flexible(true);
    wrk.create(
        "data.csv",
        vec![
            svec!["a", "b", "c"], // first data row -> defines width 3
            svec!["d", "e"],      // ragged
            svec!["f", "g", "h"],
        ],
    );
    let mut cmd = wrk.command("validate");
    cmd.arg("--split-ragged")
        .arg("--no-headers")
        .arg("data.csv");

    wrk.assert_err(&mut cmd);

    // no spurious header line: the first row is data (read raw, since read_csv would treat the
    // first data row as a header)
    let valid_output = wrk.read_to_string("data.csv.valid").unwrap();
    assert_eq!(valid_output, "a,b,c\nf,g,h\n");

    let invalid_output = wrk.read_to_string("data.csv.invalid").unwrap();
    assert_eq!(invalid_output, "d,e\n");

    let errors = wrk
        .read_to_string("data.csv.validation-errors.tsv")
        .unwrap();
    assert_eq!(
        errors,
        "row_number\tfield\terror\n2\t<RECORD>\tfound 2 fields, but expected 3\n"
    );
}

#[test]
fn validate_split_ragged_all_valid() {
    let wrk = Workdir::new("validate_split_ragged_all_valid").flexible(true);
    wrk.create(
        "data.csv",
        vec![svec!["x", "y"], svec!["1", "2"], svec!["3", "4"]],
    );
    let mut cmd = wrk.command("validate");
    cmd.arg("--split-ragged").arg("data.csv");

    // no ragged rows -> success, and no output files at all (consistent with JSON Schema mode)
    wrk.assert_success(&mut cmd);
    assert!(!wrk.path("data.csv.valid").exists());
    assert!(!wrk.path("data.csv.invalid").exists());
    assert!(!wrk.path("data.csv.validation-errors.tsv").exists());
}

#[test]
fn validate_split_ragged_custom_suffixes() {
    let wrk = Workdir::new("validate_split_ragged_custom_suffixes").flexible(true);
    wrk.create(
        "data.csv",
        vec![
            svec!["a", "b"],
            svec!["1", "2"],
            svec!["3"], // ragged
        ],
    );
    let mut cmd = wrk.command("validate");
    cmd.arg("--split-ragged")
        .args(["--valid", "good"])
        .args(["--invalid", "bad"])
        .arg("data.csv");

    wrk.assert_err(&mut cmd);

    let valid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.good");
    assert_eq!(valid_records, vec![svec!["1", "2"]]);

    let invalid_output = wrk.read_to_string("data.csv.bad").unwrap();
    assert_eq!(invalid_output, "a,b\n3\n");
}

#[test]
fn validate_split_ragged_off_still_aborts() {
    // regression: without the flag, a ragged row still aborts (no split files produced)
    let wrk = Workdir::new("validate_split_ragged_off_still_aborts").flexible(true);
    wrk.create(
        "data.csv",
        vec![svec!["a", "b"], svec!["1", "2"], svec!["3"]],
    );
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv");

    wrk.assert_err(&mut cmd);
    assert!(!wrk.path("data.csv.valid").exists());
    assert!(!wrk.path("data.csv.invalid").exists());
}

#[test]
fn validate_split_ragged_schema() {
    let wrk = Workdir::new("validate_split_ragged_schema").flexible(true);
    // permissive all-string schema so ONLY ragged rows are quarantined (deterministic)
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "val": { "type": "string" }
            }
        }"#,
    );
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "val"],
            svec!["1", "apple"],
            svec!["2"],                    // ragged: too few (would panic without the fix)
            svec!["3", "cherry", "extra"], // ragged: too many
            svec!["4", "date"],
        ],
    );
    let mut cmd = wrk.command("validate");
    cmd.arg("--split-ragged").arg("data.csv").arg("schema.json");

    wrk.assert_err(&mut cmd);

    let valid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.valid");
    assert_eq!(valid_records, vec![svec!["1", "apple"], svec!["4", "date"]]);

    let invalid_output = wrk.read_to_string("data.csv.invalid").unwrap();
    assert_eq!(invalid_output, "id,val\n2\n3,cherry,extra\n");

    let errors = wrk
        .read_to_string("data.csv.validation-errors.tsv")
        .unwrap();
    assert_eq!(
        errors,
        "row_number\tfield\terror\n2\t<RECORD>\tfound 1 fields, but expected \
         2\n3\t<RECORD>\tfound 3 fields, but expected 2\n"
    );
}

// Read with `"`, `'x,1'` is two fields, so a good row is quarantined as ragged (#4610).
#[test]
fn validate_quote_split_ragged() {
    let wrk = Workdir::new("validate_quote_split_ragged").flexible(true);
    wrk.create_from_string("data.csv", "a,b,c\n'x,1',2,3\n'y',5\n7,8,9\n");
    let mut cmd = wrk.command("validate");
    cmd.args(["--quote", "'", "--split-ragged", "data.csv"]);
    wrk.assert_err(&mut cmd);

    // the split files are written with standard quoting
    assert_eq!(
        wrk.read_to_string("data.csv.valid").unwrap(),
        "a,b,c\n\"x,1\",2,3\n7,8,9\n"
    );
    assert_eq!(
        wrk.read_to_string("data.csv.invalid").unwrap(),
        "a,b,c\ny,5\n"
    );
    assert_eq!(
        wrk.read_to_string("data.csv.validation-errors.tsv")
            .unwrap(),
        "row_number\tfield\terror\n2\t<RECORD>\tfound 2 fields, but expected 3\n"
    );
}

// `"p,1` / `q",2` is two records read with `"`, but one record read with `'`: an index made
// for the default reading must not be used to count or split the other.
#[test]
fn validate_quote_schema_ignores_a_default_quoting_index() {
    let wrk = Workdir::new("validate_quote_schema_ignores_a_default_quoting_index");
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "a": { "type": "string" },
                "b": { "type": "integer" }
            }
        }"#,
    );
    wrk.create_from_string("data.csv", "a,b\n'p,1\nq',2\n'r',x\n's',4\n");
    let mut index = wrk.command("index");
    index.arg("data.csv");
    wrk.assert_success(&mut index);
    assert!(wrk.path("data.csv.idx").exists());

    let mut cmd = wrk.command("validate");
    cmd.args(["--quote", "'", "data.csv", "schema.json"]);
    wrk.assert_err(&mut cmd);

    assert_eq!(
        wrk.read_to_string("data.csv.valid").unwrap(),
        "a,b\n\"p,1\nq\",2\ns,4\n"
    );
    assert_eq!(
        wrk.read_to_string("data.csv.invalid").unwrap(),
        "a,b\nr,x\n"
    );
}

#[test]
fn validate_escape() {
    let wrk = Workdir::new("validate_escape");
    wrk.create_from_string("data.csv", "a,b\n\"say \\\"hi\\\", ok\",2\n");

    let mut cmd = wrk.command("validate");
    cmd.args(["--escape", "\\", "data.csv"]);
    let got: String = wrk.stdout(&mut cmd);
    assert_eq!(
        got,
        r#"Valid: 2 Columns: ("a", "b"); Records: 1; Delimiter: ,"#
    );

    // without it, the escaped quote ends the field early
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv");
    wrk.assert_err(&mut cmd);
}

#[test]
fn validate_no_quoting() {
    let wrk = Workdir::new("validate_no_quoting");
    // a stray quote: read with quoting, it swallows the rest of the file into one field
    wrk.create_from_string("data.csv", "a,b\n\"x,1\n7,8\n");

    let mut cmd = wrk.command("validate");
    cmd.args(["--no-quoting", "data.csv"]);
    let got: String = wrk.stdout(&mut cmd);
    assert_eq!(
        got,
        r#"Valid: 2 Columns: ("a", "b"); Records: 2; Delimiter: ,"#
    );

    // with no quoting, there is no quote character to report
    let mut cmd = wrk.command("validate");
    cmd.args(["--no-quoting", "--json", "data.csv"]);
    let got: String = wrk.stdout(&mut cmd);
    assert!(got.contains(r#""quote_char":null"#), "{got}");

    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv");
    wrk.assert_err(&mut cmd);
}

/// (ruleId, startLine, message) of each result in a `--sarif` log
fn sarif_results(wrk: &Workdir, path: &str) -> Vec<(String, u64, String)> {
    let log: serde_json::Value = serde_json::from_str(&wrk.read_to_string(path).unwrap()).unwrap();
    log["runs"][0]["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["ruleId"].as_str().unwrap().to_string(),
                r["locations"][0]["physicalLocation"]["region"]["startLine"]
                    .as_u64()
                    .unwrap(),
                r["message"]["text"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

const SARIF_TEST_SCHEMA: &str = r#"{
    "$schema": "https://json-schema.org/draft/2020-12/schema",
    "type": "object",
    "properties": {
        "id": { "type": "integer", "minimum": 0 },
        "name": { "type": "string" }
    }
}"#;

#[test]
fn validate_sarif_schema_errors() {
    let wrk = Workdir::new("validate_sarif_schema_errors");
    // the checkout root its artifact URI is relative to
    wrk.create_subdir(".git").unwrap();
    wrk.create_from_string("schema.json", SARIF_TEST_SCHEMA);
    // CRLF, a quoted field spanning two lines, and a blank line: a row's line is where the row
    // itself starts, not where the reader's record position is
    wrk.create_from_string(
        "data.csv",
        "id,name\r\n1,\"multi\r\nline\"\r\n-5,ok\r\n\r\nx,fine\r\n",
    );
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv")
        .arg("schema.json")
        .args(["--sarif", "out.sarif"]);
    wrk.assert_err(&mut cmd);

    assert_eq!(
        sarif_results(&wrk, "out.sarif"),
        vec![
            (
                "minimum".to_string(),
                4,
                "Row 2, column \"id\": -5 is less than the minimum of 0".to_string()
            ),
            (
                "type".to_string(),
                6,
                "Row 3, column \"id\": \"x\" is not of type \"integer\"".to_string()
            ),
        ]
    );
    let log: serde_json::Value =
        serde_json::from_str(&wrk.read_to_string("out.sarif").unwrap()).unwrap();
    let run = &log["runs"][0];
    assert_eq!(log["version"], "2.1.0");
    assert_eq!(run["tool"]["driver"]["name"], "qsv");
    assert_eq!(run["artifacts"][0]["location"]["uri"], "data.csv");
    // ruleIndex points at the result's rule in tool.driver.rules
    for result in run["results"].as_array().unwrap() {
        let index = result["ruleIndex"].as_u64().unwrap() as usize;
        assert_eq!(
            run["tool"]["driver"]["rules"][index]["id"],
            result["ruleId"]
        );
    }

    // the TSV report is unchanged
    assert_eq!(
        wrk.read_to_string("data.csv.validation-errors.tsv")
            .unwrap(),
        "row_number\tfield\terror\n2\tid\t-5 is less than the minimum of 0\n3\tid\t\"x\" is not \
         of type \"integer\"\n"
    );
}

#[test]
fn validate_sarif_all_valid_writes_empty_log() {
    let wrk = Workdir::new("validate_sarif_all_valid_writes_empty_log");
    wrk.create_from_string("schema.json", SARIF_TEST_SCHEMA);
    wrk.create_from_string("data.csv", "id,name\n1,a\n2,b\n");
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv")
        .arg("schema.json")
        .args(["--sarif", "out.sarif"]);
    wrk.assert_success(&mut cmd);

    assert!(sarif_results(&wrk, "out.sarif").is_empty());
    assert!(!wrk.path("data.csv.validation-errors.tsv").exists());
    assert!(!wrk.path("data.csv.valid").exists());
}

#[test]
fn validate_sarif_comment_lines() {
    let wrk = Workdir::new("validate_sarif_comment_lines");
    wrk.create_from_string("schema.json", SARIF_TEST_SCHEMA);
    wrk.create_from_string("data.csv", "# top\nid,name\n1,a\n# middle\n# more\n-1,b\n");
    let mut cmd = wrk.command("validate");
    cmd.env("QSV_COMMENT_CHAR", "#")
        .arg("data.csv")
        .arg("schema.json")
        .args(["--sarif", "out.sarif"]);
    wrk.assert_err(&mut cmd);

    let results = sarif_results(&wrk, "out.sarif");
    assert_eq!(results.len(), 1);
    assert_eq!((results[0].0.as_str(), results[0].1), ("minimum", 6));
}

#[test]
fn validate_sarif_preamble_lines() {
    let wrk = Workdir::new("validate_sarif_preamble_lines");
    wrk.create_from_string("schema.json", SARIF_TEST_SCHEMA);
    let mut data = String::from("Report generated 2026\nSource: test\nid,name\n");
    for i in 1..=30 {
        data.push_str(&format!("{i},row{i}\n"));
    }
    data.push_str("-1,bad\n");
    wrk.create_from_string("data.csv", &data);
    let mut cmd = wrk.command("validate");
    cmd.env("QSV_SNIFF_PREAMBLE", "1")
        .arg("data.csv")
        .arg("schema.json")
        .args(["--sarif", "out.sarif"]);
    wrk.assert_err(&mut cmd);

    let results = sarif_results(&wrk, "out.sarif");
    assert_eq!(results.len(), 1);
    // 2 preamble lines + header + 30 rows: the bad row is line 34
    assert_eq!((results[0].0.as_str(), results[0].1), ("minimum", 34));
}

#[test]
fn validate_sarif_split_ragged() {
    let wrk = Workdir::new("validate_sarif_split_ragged").flexible(true);
    wrk.create_from_string("schema.json", SARIF_TEST_SCHEMA);
    wrk.create_from_string("data.csv", "id,name\n1,a\n2\n3,c\n");
    let mut cmd = wrk.command("validate");
    cmd.arg("--split-ragged")
        .arg("data.csv")
        .arg("schema.json")
        .args(["--sarif", "out.sarif"]);
    wrk.assert_err(&mut cmd);

    assert_eq!(
        sarif_results(&wrk, "out.sarif"),
        vec![(
            "ragged-row".to_string(),
            3,
            "Row 2: found 1 fields, but expected 2".to_string()
        )]
    );
}

#[test]
fn validate_sarif_custom_keywords_and_uri() {
    let wrk = Workdir::new("validate_sarif_custom_keywords_and_uri");
    wrk.create_subdir(".git").unwrap();
    wrk.create_subdir("my dir").unwrap();
    wrk.create_from_string("ref.csv", "code\nA\nB\n");
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "code": { "type": "string", "dynamicEnum": "ref.csv" }
            },
            "uniqueCombinedWith": ["id"]
        }"#,
    );
    wrk.create_from_string("my dir/data.csv", "id,code\n1,A\n2,Z\n1,B\n");
    let mut cmd = wrk.command("validate");
    cmd.arg("my dir/data.csv")
        .arg("schema.json")
        .args(["--sarif", "out.sarif"]);
    wrk.assert_err(&mut cmd);

    // these rule IDs are what a code scanning tool's patterns are keyed on
    let rules: Vec<(String, u64)> = sarif_results(&wrk, "out.sarif")
        .into_iter()
        .map(|(rule, line, _)| (rule, line))
        .collect();
    assert_eq!(
        rules,
        vec![
            ("dynamicEnum".to_string(), 3),
            ("uniqueCombinedWith".to_string(), 4)
        ]
    );
    // relative to the checkout root, percent-encoded, with `/` separators
    let log: serde_json::Value =
        serde_json::from_str(&wrk.read_to_string("out.sarif").unwrap()).unwrap();
    assert_eq!(
        log["runs"][0]["artifacts"][0]["location"]["uri"],
        "my%20dir/data.csv"
    );
}

// reading .gz input needs polars (see util::convert_special_format)
#[cfg(feature = "polars")]
#[test]
fn validate_sarif_compressed_input_has_no_region() {
    use std::io::Write;

    let wrk = Workdir::new("validate_sarif_compressed_input_has_no_region");
    wrk.create_subdir(".git").unwrap();
    wrk.create_from_string("schema.json", SARIF_TEST_SCHEMA);
    let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    enc.write_all(b"id,name\n1,a\n-1,b\n").unwrap();
    std::fs::write(wrk.path("data.csv.gz"), enc.finish().unwrap()).unwrap();
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv.gz")
        .arg("schema.json")
        .args(["--sarif", "out.sarif"]);
    wrk.assert_err(&mut cmd);

    // the row has no line in the compressed bytes, so the result names only the file
    let log: serde_json::Value =
        serde_json::from_str(&wrk.read_to_string("out.sarif").unwrap()).unwrap();
    let results = log["runs"][0]["results"].as_array().unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["ruleId"], "minimum");
    let location = &results[0]["locations"][0]["physicalLocation"];
    assert_eq!(location["artifactLocation"]["uri"], "data.csv.gz");
    assert!(location.get("region").is_none());
}

#[test]
fn validate_sarif_caps_results() {
    let wrk = Workdir::new("validate_sarif_caps_results");
    wrk.create_from_string("schema.json", SARIF_TEST_SCHEMA);
    let mut data = String::from("id,name\n");
    for _ in 0..25_002 {
        data.push_str("-1,a\n");
    }
    wrk.create_from_string("data.csv", &data);
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv")
        .arg("schema.json")
        .args(["--sarif", "out.sarif"]);
    wrk.assert_err(&mut cmd);

    let log: serde_json::Value =
        serde_json::from_str(&wrk.read_to_string("out.sarif").unwrap()).unwrap();
    let run = &log["runs"][0];
    assert_eq!(run["results"].as_array().unwrap().len(), 25_000);
    assert_eq!(
        run["invocations"][0]["toolExecutionNotifications"][0]["message"]["text"],
        "Only the first 25000 results were written."
    );
}

#[test]
fn validate_sarif_max_results_option() {
    let wrk = Workdir::new("validate_sarif_max_results_option");
    wrk.create_from_string("schema.json", SARIF_TEST_SCHEMA);
    wrk.create_from_string("data.csv", "id,name\n-1,a\n-2,b\n-3,c\n");
    let run = |max_results: &str, sarif: &str| -> serde_json::Value {
        let mut cmd = wrk.command("validate");
        cmd.arg("data.csv").arg("schema.json").args([
            "--sarif",
            sarif,
            "--sarif-max-results",
            max_results,
        ]);
        wrk.assert_err(&mut cmd);
        serde_json::from_str(&wrk.read_to_string(sarif).unwrap()).unwrap()
    };

    let log = run("2", "two.sarif");
    let run_json = &log["runs"][0];
    assert_eq!(run_json["results"].as_array().unwrap().len(), 2);
    assert_eq!(
        run_json["invocations"][0]["toolExecutionNotifications"][0]["message"]["text"],
        "Only the first 2 results were written."
    );

    // 0 is no limit
    let log = run("0", "all.sarif");
    let run_json = &log["runs"][0];
    assert_eq!(run_json["results"].as_array().unwrap().len(), 3);
    assert!(
        run_json["invocations"][0]
            .get("toolExecutionNotifications")
            .is_none()
    );
}

#[test]
fn validate_sarif_uri_from_a_subdirectory() {
    let wrk = Workdir::new("validate_sarif_uri_from_a_subdirectory");
    wrk.create_subdir(".git").unwrap();
    wrk.create_subdir("data").unwrap();
    wrk.create_from_string("data/schema.json", SARIF_TEST_SCHEMA);
    wrk.create_from_string("data/sales.csv", "id,name\n-1,a\n");
    let mut cmd = wrk.command("validate");
    cmd.current_dir(wrk.path("data"))
        .arg("sales.csv")
        .arg("schema.json")
        .args(["--sarif", "out.sarif"]);
    wrk.assert_err(&mut cmd);

    // code scanning resolves the URI against the checkout root, not where qsv ran
    let log: serde_json::Value =
        serde_json::from_str(&wrk.read_to_string("data/out.sarif").unwrap()).unwrap();
    assert_eq!(
        log["runs"][0]["artifacts"][0]["location"]["uri"],
        "data/sales.csv"
    );
}

#[test]
fn validate_sarif_refuses_to_overwrite_inputs() {
    let wrk = Workdir::new("validate_sarif_refuses_to_overwrite_inputs");
    wrk.create_from_string("schema.json", SARIF_TEST_SCHEMA);
    let data = "id,name\n1,a\n";
    wrk.create_from_string("data.csv", data);

    for target in ["data.csv", "schema.json", "./data.csv"] {
        let mut cmd = wrk.command("validate");
        cmd.arg("data.csv")
            .arg("schema.json")
            .args(["--sarif", target]);
        assert!(
            wrk.stderr_on_error(&mut cmd)
                .contains("would overwrite the input file or the JSON Schema"),
            "--sarif {target}"
        );
    }
    assert_eq!(wrk.read_to_string("data.csv").unwrap(), data);
    assert_eq!(
        wrk.read_to_string("schema.json").unwrap(),
        SARIF_TEST_SCHEMA
    );
}

#[test]
fn validate_sarif_abort_leaves_no_log() {
    let wrk = Workdir::new("validate_sarif_abort_leaves_no_log");
    wrk.create_from_string("schema.json", SARIF_TEST_SCHEMA);
    // without --split-ragged, a ragged row stops validation
    wrk.create_from_string("data.csv", "id,name\n1,a\n2\n");
    // a log from an earlier run must not survive to be uploaded as this run's
    wrk.create_from_string("out.sarif", "{\"stale\": true}");
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv")
        .arg("schema.json")
        .args(["--sarif", "out.sarif"]);
    wrk.assert_err(&mut cmd);
    assert!(!wrk.path("out.sarif").exists());
}

#[test]
fn validate_sarif_logs_match_the_sarif_schema() {
    let read = |path: &str| -> serde_json::Value {
        serde_json::from_str(
            &std::fs::read_to_string(format!("{}/{path}", env!("CARGO_MANIFEST_DIR"))).unwrap(),
        )
        .unwrap()
    };
    // the official OASIS schema; see resources/test/sarif-schema-2.1.0.NOTICE.txt
    let sarif_schema = read("resources/test/sarif-schema-2.1.0.json");
    let validator = jsonschema::validator_for(&sarif_schema).unwrap();

    // a fresh log with every optional part qsv writes: a result per rule kind, with and
    // without a region, and the truncation notification
    let wrk = Workdir::new("validate_sarif_logs_match_the_sarif_schema");
    wrk.create_subdir(".git").unwrap();
    let example_dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/resources/examples/validate-sarif/"
    );
    for name in ["sales.csv", "sales.schema.json"] {
        wrk.create_from_string(
            name,
            &std::fs::read_to_string(format!("{example_dir}{name}")).unwrap(),
        );
    }
    let mut cmd = wrk.command("validate");
    cmd.arg("--split-ragged")
        .arg("sales.csv")
        .arg("sales.schema.json")
        .args(["--sarif", "capped.sarif", "--sarif-max-results", "3"]);
    wrk.assert_err(&mut cmd);
    let capped: serde_json::Value =
        serde_json::from_str(&wrk.read_to_string("capped.sarif").unwrap()).unwrap();
    assert!(
        capped["runs"][0]["invocations"][0]
            .get("toolExecutionNotifications")
            .is_some()
    );

    for (name, log) in [
        ("capped run", capped),
        (
            "resources/examples/validate-sarif/sales.csv.sarif",
            read("resources/examples/validate-sarif/sales.csv.sarif"),
        ),
    ] {
        let errors: Vec<String> = validator
            .iter_errors(&log)
            .map(|e| format!("{}: {e}", e.instance_path()))
            .collect();
        assert!(
            errors.is_empty(),
            "{name} is not valid SARIF 2.1.0: {errors:#?}"
        );
    }
}

/// The example linked from the `validate` USAGE: its `sales.csv.sarif` must be what qsv
/// writes for `sales.csv` and `sales.schema.json`.
#[test]
fn validate_sarif_example_is_current() {
    let example_dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/resources/examples/validate-sarif/"
    );
    let read_example =
        |name: &str| std::fs::read_to_string(format!("{example_dir}{name}")).unwrap();
    let wrk = Workdir::new("validate_sarif_example_is_current");
    wrk.create_from_string("sales.csv", &read_example("sales.csv"));
    wrk.create_from_string("sales.schema.json", &read_example("sales.schema.json"));
    let mut cmd = wrk.command("validate");
    cmd.arg("--split-ragged")
        .arg("sales.csv")
        .arg("sales.schema.json")
        .args(["--sarif", "out.sarif"]);
    wrk.assert_err(&mut cmd);

    // the qsv version and the file's path differ between the example and this run
    let normalize = |mut log: serde_json::Value| {
        let run = &mut log["runs"][0];
        run["tool"]["driver"]["version"] = serde_json::json!("");
        run["artifacts"][0]["location"]["uri"] = serde_json::json!("");
        for result in run["results"].as_array_mut().unwrap() {
            result["locations"][0]["physicalLocation"]["artifactLocation"]["uri"] =
                serde_json::json!("");
        }
        log
    };
    let got = normalize(serde_json::from_str(&wrk.read_to_string("out.sarif").unwrap()).unwrap());
    let expected = normalize(serde_json::from_str(&read_example("sales.csv.sarif")).unwrap());
    assert_eq!(
        got, expected,
        "resources/examples/validate-sarif/sales.csv.sarif is stale. From the repo root, \
         regenerate it with `qsv validate --split-ragged \
         resources/examples/validate-sarif/sales.csv \
         resources/examples/validate-sarif/sales.schema.json --sarif out.sarif`, pretty-print \
         out.sarif into it (e.g. with `jq .`) and delete the sales.csv.valid, .invalid and \
         .validation-errors.tsv files the run writes."
    );
}

#[test]
fn validate_sarif_rejected_without_schema_or_file() {
    let wrk = Workdir::new("validate_sarif_rejected_without_schema_or_file");
    wrk.create_from_string("schema.json", SARIF_TEST_SCHEMA);
    wrk.create_from_string("data.csv", "id,name\n1,a\n");

    // RFC 4180 mode
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").args(["--sarif", "out.sarif"]);
    assert!(
        wrk.stderr_on_error(&mut cmd)
            .contains("only supported in JSON Schema validation mode")
    );

    // stdin
    let mut cmd = wrk.command("validate");
    cmd.arg("schema.json").args(["--sarif", "out.sarif"]);
    let output = wrk.output_with_piped_stdin(&mut cmd, b"id,name\n1,a\n".to_vec());
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("needs a file input"));

    // `validate schema`
    let mut cmd = wrk.command("validate");
    cmd.arg("schema")
        .arg("schema.json")
        .args(["--sarif", "out.sarif"]);
    assert!(
        wrk.stderr_on_error(&mut cmd)
            .contains("does not apply to `validate schema`")
    );

    assert!(!wrk.path("out.sarif").exists());
}

#[test]
fn validate_split_ragged_aborts_on_bad_utf8() {
    // scope boundary: --split-ragged only diverts column-count mismatches; non-UTF-8 still aborts
    let wrk = Workdir::new("validate_split_ragged_aborts_on_bad_utf8").flexible(true);
    // write a CSV with a non-UTF-8 byte (0xFF) in a data cell
    std::fs::write(wrk.path("data.csv"), b"a,b\n1,2\n3,\xFF\n").unwrap();

    let mut cmd = wrk.command("validate");
    cmd.arg("--split-ragged").arg("data.csv");

    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(stderr.contains("non-utf8"), "stderr was: {stderr}");
}

#[test]
fn validate_split_ragged_multifile() {
    let wrk = Workdir::new("validate_split_ragged_multifile").flexible(true);
    wrk.create("clean.csv", vec![svec!["a", "b"], svec!["1", "2"]]);
    wrk.create(
        "ragged.csv",
        vec![svec!["a", "b"], svec!["1", "2"], svec!["3"]],
    );

    let mut cmd = wrk.command("validate");
    cmd.arg("--split-ragged").arg("clean.csv").arg("ragged.csv");

    // one file has ragged rows -> overall non-zero exit
    wrk.assert_err(&mut cmd);

    // the clean file is untouched (no split files)
    assert!(!wrk.path("clean.csv.valid").exists());
    assert!(!wrk.path("clean.csv.invalid").exists());

    // the ragged file is split
    let valid_records: Vec<Vec<String>> = wrk.read_csv("ragged.csv.valid");
    assert_eq!(valid_records, vec![svec!["1", "2"]]);
    let invalid_output = wrk.read_to_string("ragged.csv.invalid").unwrap();
    assert_eq!(invalid_output, "a,b\n3\n");
}

#[test]
fn validate_split_ragged_preserves_existing_valid_on_clean() {
    // a clean run must NOT truncate/delete a pre-existing `.valid` file (roborev #3705)
    let wrk =
        Workdir::new("validate_split_ragged_preserves_existing_valid_on_clean").flexible(true);
    wrk.create(
        "data.csv",
        vec![svec!["x", "y"], svec!["1", "2"], svec!["3", "4"]],
    );
    wrk.create_from_string("data.csv.valid", "PRECIOUS-USER-DATA\n");

    let mut cmd = wrk.command("validate");
    cmd.arg("--split-ragged").arg("data.csv");

    wrk.assert_success(&mut cmd);
    // the pre-existing file is untouched, and no `.invalid` is produced
    let preserved = wrk.read_to_string("data.csv.valid").unwrap();
    assert_eq!(preserved, "PRECIOUS-USER-DATA\n");
    assert!(!wrk.path("data.csv.invalid").exists());
}

#[test]
fn validate_split_ragged_explicit_stdin() {
    // explicit stdin ("-") must write split files to the cwd, not into a tempdir that vanishes
    // (roborev #3705)
    use std::io::Write;
    let wrk = Workdir::new("validate_split_ragged_explicit_stdin").flexible(true);

    let mut cmd = wrk.command("validate");
    cmd.arg("--split-ragged").arg("-");
    cmd.stdin(std::process::Stdio::piped());
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());

    let mut child = cmd.spawn().unwrap();
    {
        let mut stdin_handle = child.stdin.take().unwrap();
        stdin_handle.write_all(b"a,b\n1,2\n3\n").unwrap();
    }
    let output = child.wait_with_output().unwrap();
    // ragged row -> non-zero exit
    assert!(!output.status.success());

    // split files land on stdin.csv.* in the working directory
    let valid = wrk.read_to_string("stdin.csv.valid").unwrap();
    assert_eq!(valid, "a,b\n1,2\n");
    let invalid = wrk.read_to_string("stdin.csv.invalid").unwrap();
    assert_eq!(invalid, "a,b\n3\n");
}

#[test]
fn validate_split_ragged_snappy_input() {
    // a snappy-compressed input is unpacked into a tempdir; its split output must land next to
    // the input, named for it as given (keeping `.sz`), not be lost in the tempdir
    // (roborev #3706, #4783)
    let wrk = Workdir::new("validate_split_ragged_snappy_input").flexible(true);
    wrk.create(
        "data.csv",
        vec![svec!["x", "y"], svec!["1", "2"], svec!["3"]],
    );

    // compress data.csv -> data.csv.sz
    let mut compress = wrk.command("snappy");
    compress
        .arg("compress")
        .arg("data.csv")
        .args(["--output", "data.csv.sz"]);
    wrk.assert_success(&mut compress);

    let mut cmd = wrk.command("validate");
    cmd.arg("--split-ragged").arg("data.csv.sz");
    wrk.assert_err(&mut cmd);

    // the split files are plain CSV, though `.sz` is in their name
    let valid: Vec<Vec<String>> = wrk.read_csv("data.csv.sz.valid");
    assert_eq!(valid, vec![svec!["1", "2"]]);
    let invalid = wrk.read_to_string("data.csv.sz.invalid").unwrap();
    assert_eq!(invalid, "x,y\n3\n");
    assert!(!wrk.path("data.csv.invalid").exists());
}

/// Write `path` (ending in `.sz`, relative to `wrk`) holding `data`, snappy-compressed.
fn create_snappy(wrk: &Workdir, path: &str, data: &str) {
    let plain = path.strip_suffix(".sz").unwrap();
    wrk.create_from_string(plain, data);
    let mut compress = wrk.command("snappy");
    compress.arg("compress").arg(plain).args(["--output", path]);
    wrk.assert_success(&mut compress);
    std::fs::remove_file(wrk.path(plain)).unwrap();
}

// A `.sz` file that isn't snappy is read as plain text; its split files are
// named for it the same way (#4783).
#[test]
fn validate_split_ragged_plain_sz_input() {
    let wrk = Workdir::new("validate_split_ragged_plain_sz_input").flexible(true);
    wrk.create_from_string("data.csv.sz", "x,y\n1,2\n3\n");

    let mut cmd = wrk.command("validate");
    cmd.arg("--split-ragged").arg("data.csv.sz");
    wrk.assert_err(&mut cmd);

    let invalid = wrk.read_to_string("data.csv.sz.invalid").unwrap();
    assert_eq!(invalid, "x,y\n3\n");
}

// Same-named .sz inputs in different directories each write next to their own
// input, not into the current directory (#4783).
#[test]
fn validate_split_ragged_same_named_sz_inputs() {
    let wrk = Workdir::new("validate_split_ragged_same_named_sz_inputs").flexible(true);
    for (dir, data) in [("a", "x,y\n1,2\n3\n"), ("b", "x,y\n5,6\n7,8,9\n")] {
        wrk.create_subdir(dir).unwrap();
        create_snappy(&wrk, &format!("{dir}/data.csv.sz"), data);
    }

    let mut cmd = wrk.command("validate");
    cmd.arg("--split-ragged")
        .arg("a/data.csv.sz")
        .arg("b/data.csv.sz");
    wrk.assert_err(&mut cmd);

    let invalid = wrk.read_to_string("a/data.csv.sz.invalid").unwrap();
    assert_eq!(invalid, "x,y\n3\n");
    let invalid = wrk.read_to_string("b/data.csv.sz.invalid").unwrap();
    assert_eq!(invalid, "x,y\n7,8,9\n");
    assert!(!wrk.path("data.csv.sz.invalid").exists());
    assert!(!wrk.path("data.csv.invalid").exists());
    assert!(!wrk.path("dup1").exists());
}

// A plain file and a `.sz` file of the same name used to write the same split
// files, the second silently replacing the first's (#4783).
#[test]
fn validate_split_ragged_plain_and_sz_same_name_keep_their_data() {
    let wrk =
        Workdir::new("validate_split_ragged_plain_and_sz_same_name_keep_their_data").flexible(true);
    wrk.create_from_string("data.csv", "x,y\n1,2\n3\n");
    create_snappy(&wrk, "other.csv.sz", "x,y\n5,6\n7,8,9\n");
    std::fs::rename(wrk.path("other.csv.sz"), wrk.path("data.csv.sz")).unwrap();

    let mut cmd = wrk.command("validate");
    cmd.arg("--split-ragged").arg("data.csv").arg("data.csv.sz");
    let output = wrk.output(&mut cmd);
    assert!(!output.status.success());

    assert_eq!(wrk.read_to_string("data.csv.invalid").unwrap(), "x,y\n3\n");
    assert_eq!(
        wrk.read_to_string("data.csv.sz.invalid").unwrap(),
        "x,y\n7,8,9\n"
    );
    // progress messages name the input as given, not its temp file
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("Validating: data.csv.sz\n"),
        "stdout: {stdout}"
    );
}

// Each zip entry writes next to the archive, as `<archive>.<entry path>.*`; a
// nested entry's go in a folder named that way (#4783).
#[test]
fn validate_split_ragged_zip_entries_write_next_to_archive() {
    use std::io::Write;

    let wrk =
        Workdir::new("validate_split_ragged_zip_entries_write_next_to_archive").flexible(true);
    wrk.create_subdir("mar").unwrap();
    let zf = std::fs::File::create(wrk.path("mar/data.zip")).unwrap();
    let mut zw = zip::ZipWriter::new(zf);
    for (entry, data) in [
        ("data.csv", "x,y\n1,2\n3\n"),
        ("sub/x.csv", "x,y\n9,9\n8\n"),
    ] {
        zw.start_file(entry, zip::write::SimpleFileOptions::default())
            .unwrap();
        zw.write_all(data.as_bytes()).unwrap();
    }
    zw.finish().unwrap();

    let mut cmd = wrk.command("validate");
    cmd.arg("--split-ragged").arg("mar/data.zip");
    wrk.assert_err(&mut cmd);

    assert_eq!(
        wrk.read_to_string("mar/data.zip.data.csv.invalid").unwrap(),
        "x,y\n3\n"
    );
    assert_eq!(
        wrk.read_to_string("mar/data.zip.sub/x.csv.invalid")
            .unwrap(),
        "x,y\n8\n"
    );
    // nothing in the current directory
    assert!(!wrk.path("data").exists());
    assert!(!wrk.path("data.csv.invalid").exists());
}

// Two inputs that would write the same split files are refused before anything
// is written (#4783).
#[test]
fn validate_split_ragged_refuses_inputs_with_the_same_split_files() {
    let wrk = Workdir::new("validate_split_ragged_refuses_inputs_with_the_same_split_files")
        .flexible(true);
    wrk.create_from_string("data.csv", "x,y\n1,2\n3\n");

    let mut cmd = wrk.command("validate");
    cmd.arg("--split-ragged").arg("data.csv").arg("./data.csv");

    let stderr = wrk.stderr_on_error(&mut cmd);
    // the inputs are shown as given; the split file is joined with the OS separator
    let expected = format!(
        "`data.csv` and `./data.csv` would both write `{}`",
        std::path::Path::new(".").join("data.csv.valid").display()
    );
    assert!(stderr.contains(&expected), "stderr: {stderr}");
    assert!(!wrk.path("data.csv.invalid").exists());
    assert!(!wrk.path("data.csv.validation-errors.tsv").exists());
}

/// Write a zip archive at `path` (relative to `wrk`) holding `entries`.
fn create_zip(wrk: &Workdir, path: &str, entries: &[(&str, &str)]) {
    use std::io::Write;

    let zf = std::fs::File::create(wrk.path(path)).unwrap();
    let mut zw = zip::ZipWriter::new(zf);
    for (entry, data) in entries {
        zw.start_file(*entry, zip::write::SimpleFileOptions::default())
            .unwrap();
        zw.write_all(data.as_bytes()).unwrap();
    }
    zw.finish().unwrap();
}

// Same-named entries in different folders of one archive keep apart; RFC 4180
// mode checks every entry, so refusing them would leave no way to run (#4783).
#[test]
fn validate_split_ragged_zip_same_named_nested_entries() {
    let wrk = Workdir::new("validate_split_ragged_zip_same_named_nested_entries").flexible(true);
    create_zip(
        &wrk,
        "n.zip",
        &[
            ("a/data.csv", "x,y\n1,2\n1\n"),
            ("b/data.csv", "x,y\n3,4\n2\n"),
        ],
    );

    let mut cmd = wrk.command("validate");
    cmd.arg("--split-ragged").arg("n.zip");
    wrk.assert_err(&mut cmd);

    assert_eq!(
        wrk.read_to_string("n.zip.a/data.csv.invalid").unwrap(),
        "x,y\n1\n"
    );
    assert_eq!(
        wrk.read_to_string("n.zip.b/data.csv.invalid").unwrap(),
        "x,y\n2\n"
    );
}

// A nested entry's folder is not left behind when the entry has no ragged rows.
#[test]
fn validate_split_ragged_clean_nested_zip_entry_leaves_no_folder() {
    let wrk = Workdir::new("validate_split_ragged_clean_nested_zip_entry_leaves_no_folder")
        .flexible(true);
    create_zip(&wrk, "ok.zip", &[("s/t/ok.csv", "x,y\n1,2\n")]);

    let mut cmd = wrk.command("validate");
    cmd.arg("--split-ragged").arg("ok.zip");
    wrk.assert_success(&mut cmd);

    assert!(!wrk.path("ok.zip.s").exists());
}

// A split file that would overwrite another input is refused before that input
// is read (#4783).
#[test]
fn validate_split_ragged_refuses_overwriting_an_input() {
    let wrk = Workdir::new("validate_split_ragged_refuses_overwriting_an_input").flexible(true);
    wrk.create_from_string("data.csv", "x,y\n1,2\n3\n");
    wrk.create_from_string("data.csv.valid", "x,y\n5,6\n");

    let mut cmd = wrk.command("validate");
    cmd.arg("--split-ragged")
        .arg("data.csv")
        .arg("data.csv.valid");

    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(
        stderr.contains("would write `data.csv.valid`, overwriting input `data.csv.valid`"),
        "stderr: {stderr}"
    );
    assert_eq!(wrk.read_to_string("data.csv.valid").unwrap(), "x,y\n5,6\n");
}

// Collisions are checked on the files actually written, with the chosen
// suffixes: here one input's `.invalid` is the other's `.valid` (#4783).
#[test]
fn validate_split_ragged_refuses_suffix_collisions() {
    let wrk = Workdir::new("validate_split_ragged_refuses_suffix_collisions").flexible(true);
    wrk.create_from_string("data.csv", "x,y\n1,2\n3\n");
    wrk.create_from_string("data.csv.sz", "x,y\n5,6\n7,8,9\n");

    let mut cmd = wrk.command("validate");
    cmd.args(["--split-ragged", "--valid", "csv", "--invalid", "sz.csv"])
        .arg("data.csv")
        .arg("data.csv.sz");

    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(
        stderr.contains("`data.csv` and `data.csv.sz` would both write `data.csv.sz.csv`"),
        "stderr: {stderr}"
    );
    assert!(!wrk.path("data.csv.sz.csv").exists());
}

// Piped stdin's split files are `stdin.csv.*` in the current directory, the same
// as an input named `stdin.csv` there (#4783).
#[test]
fn validate_split_ragged_refuses_stdin_and_stdin_csv() {
    use std::io::Write;

    let wrk = Workdir::new("validate_split_ragged_refuses_stdin_and_stdin_csv").flexible(true);
    wrk.create_from_string("stdin.csv", "x,y\n1,2\n");

    let mut cmd = wrk.command("validate");
    cmd.arg("--split-ragged")
        .arg("-")
        .arg("stdin.csv")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    child.stdin.take().unwrap().write_all(b"x,y\n1\n").unwrap();
    let output = child.wait_with_output().unwrap();

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("`<stdin>` and `stdin.csv` would both write `stdin.csv.valid`"),
        "stderr: {stderr}"
    );
    assert!(!wrk.path("stdin.csv.invalid").exists());
}

#[test]
fn validate_split_ragged_compressed_valid_suffix() {
    // a `.sz` custom --valid suffix must produce a genuinely snappy-compressed file, consistent
    // with the invalid writer's Config::writer() path (roborev #3706)
    let wrk = Workdir::new("validate_split_ragged_compressed_valid_suffix").flexible(true);
    wrk.create(
        "data.csv",
        vec![svec!["x", "y"], svec!["1", "2"], svec!["3"]],
    );

    let mut cmd = wrk.command("validate");
    cmd.arg("--split-ragged")
        .args(["--valid", "csv.sz"])
        .arg("data.csv");
    wrk.assert_err(&mut cmd);

    // the valid output is <input>.<suffix> = data.csv.csv.sz and is snappy-framed
    let bytes = std::fs::read(wrk.path("data.csv.csv.sz")).unwrap();
    // the snappy stream identifier starts with 0xFF and carries the ascii "sNaPpY"
    assert_eq!(bytes[0], 0xFF, "valid output was not snappy-compressed");
    assert!(
        bytes.windows(6).any(|w| w == b"sNaPpY"),
        "valid output is missing the snappy stream identifier"
    );
}

#[test]
fn validate_bad_csv_prettyjson() {
    let wrk = Workdir::new("validate_bad_csv_prettyjson").flexible(true);
    wrk.create(
        "data.csv",
        vec![
            svec!["title", "name", "age"],
            svec!["Professor", "Xaviers", "60"],
            svec!["Magneto", "90",],
            svec!["First Class Student", "Iceman", "14"],
        ],
    );
    let mut cmd = wrk.command("validate");
    cmd.arg("--pretty-json").arg("data.csv");

    let got: String = wrk.stderr_on_error(&mut cmd);
    let expected = r#"{
  "errors": [
    {
      "title": "Validation error",
      "detail": "CSV error: record 2 (line: 3, byte: 36): found record with 2 fields, but the previous record has 3 fields",
      "meta": {
        "last_valid_record": "1"
      }
    }
  ]
}
"#;
    assert_eq!(got, expected);
}

fn adur_errors() -> &'static str {
    r#"row_number	field	error
1	ExtractDate	null is not of type "string"
1	OrganisationLabel	null is not of type "string"
3	CoordinateReferenceSystem	"OSGB3" does not match "(WGS84|OSGB36)"
3	Category	"Mens" does not match "(Female|Male|Female and Male|Unisex|Male urinal|Children only|None)"
"#
}

// invalid records with index from original csv
// row 1: missing values for ExtractDate and OrganisationLabel
// row 3: wrong value for CoordinateReferenceSystem and Category
// note: removed unnecessary quotes for string column "OpeningHours"
fn adur_invalids() -> &'static str {
    r#"ExtractDate,OrganisationURI,OrganisationLabel,ServiceTypeURI,ServiceTypeLabel,LocationText,CoordinateReferenceSystem,GeoX,GeoY,GeoPointLicensingURL,Category,AccessibleCategory,RADARKeyNeeded,BabyChange,FamilyToilet,ChangingPlace,AutomaticPublicConvenience,FullTimeStaffing,PartOfCommunityScheme,CommunitySchemeName,ChargeAmount,InfoURL,OpeningHours,ManagedBy,ReportEmail,ReportTel,Notes,UPRN,Postcode,StreetAddress,GeoAreaURI,GeoAreaLabel
,http://opendatacommunities.org/id/district-council/adur,,http://id.esd.org.uk/service/579,Public toilets,BEACH GREEN PUBLIC CONVENIENCES BRIGHTON ROAD LANCING,OSGB36,518072,103649,http://www.ordnancesurvey.co.uk/business-and-government/help-and-support/public-sector/guidance/derived-data-exemptions.html,Female and male,Unisex,Yes,No,No,No,No,No,No,,,http://www.adur-worthing.gov.uk/streets-and-travel/public-toilets/,S = 09:00 - 21:00 W = 09:00 - 17:00 ,ADC,surveyor_1@adur-worthing.gov.uk,01903 221471,,60001449,,BEACH GREEN PUBLIC CONVENIENCES BRIGHTON ROAD LANCING,,
2014-07-07 00:00,http://opendatacommunities.org/id/district-council/adur,Adur,http://id.esd.org.uk/service/579,Public toilets,PUBLIC CONVENIENCES SHOPSDAM ROAD LANCING,OSGB3,518915,103795,http://www.ordnancesurvey.co.uk/business-and-government/help-and-support/public-sector/guidance/derived-data-exemptions.html,Mens,Unisex,Yes,No,No,No,No,No,No,,,http://www.adur-worthing.gov.uk/streets-and-travel/public-toilets/,S = 09:00 - 21:00 W = 09:00 - 17:00,ADC,surveyor_3@adur-worthing.gov.uk,01903 221471,,60007428,,,,
"#
}

#[test]
fn validate_adur_public_toilets_dataset_with_json_schema() {
    let wrk = Workdir::new("validate").flexible(true);

    // copy schema file to workdir
    let schema: String = wrk.load_test_resource("public-toilets-schema.json");
    wrk.create_from_string("schema.json", &schema);

    // copy csv file to workdir
    let csv: String = wrk.load_test_resource("adur-public-toilets.csv");
    wrk.create_from_string("data.csv", &csv);

    // run validate command
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");

    wrk.assert_err(&mut cmd);

    // check invalid file output
    let invalid_output: String = wrk.from_str(&wrk.path("data.csv.invalid"));
    assert_eq!(adur_invalids().to_string(), invalid_output);

    // check validation error output

    let validation_error_output: String = wrk.from_str(&wrk.path("data.csv.validation-errors.tsv"));
    assert_eq!(adur_errors(), validation_error_output);
}

const STREAMED_REPORT_SCHEMA: &str = r#"{
    "$schema": "https://json-schema.org/draft/2020-12/schema",
    "type": "object",
    "properties": {
        "n": {"type": "integer", "maximum": 5},
        "s": {"type": "string", "maxLength": 2}
    }
}"#;

// no temp from the streamed error report may be left beside the CSV
fn assert_no_error_report_temp(wrk: &Workdir) {
    let strays: Vec<_> = std::fs::read_dir(wrk.path("."))
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with(".qsv-validate-")
        })
        .collect();
    assert!(strays.is_empty(), "stray temp files: {strays:?}");
}

// the error report is written as rows fail, across batches (--batch 1 --jobs 2 splits these
// 10 rows into two batches of 5), in row order, one line per error
#[test]
fn validate_error_report_streamed_across_batches() {
    let wrk = Workdir::new("validate_error_report_streamed_across_batches");
    wrk.create_from_string("schema.json", STREAMED_REPORT_SCHEMA);
    wrk.create_from_string(
        "data.csv",
        "n,s\n1,a\n9,b\n3,c\n4,dddd\n5,e\n1,f\n8,ggg\n2,h\n3,i\n4,j\n",
    );

    let mut cmd = wrk.command("validate");
    cmd.args(["data.csv", "schema.json", "--batch", "1", "--jobs", "2"]);
    wrk.assert_err(&mut cmd);

    let report: String = wrk.from_str(&wrk.path("data.csv.validation-errors.tsv"));
    assert_eq!(
        report,
        "row_number\tfield\terror\n2\tn\t9 is greater than the maximum of 5\n4\ts\t\"dddd\" is \
         longer than 2 characters\n7\tn\t8 is greater than the maximum of 5\n7\ts\t\"ggg\" is \
         longer than 2 characters\n"
    );
    assert_no_error_report_temp(&wrk);
}

// an all-valid run writes no report, so one left by an earlier run stays as it was
#[test]
fn validate_all_valid_run_keeps_earlier_error_report() {
    let wrk = Workdir::new("validate_all_valid_run_keeps_earlier_error_report");
    wrk.create_from_string("schema.json", STREAMED_REPORT_SCHEMA);
    wrk.create_from_string("data.csv", "n,s\n1,a\n2,b\n3,c\n");
    wrk.create_from_string("data.csv.validation-errors.tsv", "earlier report\n");

    let mut cmd = wrk.command("validate");
    cmd.args(["data.csv", "schema.json"]);
    wrk.assert_success(&mut cmd);

    let report: String = wrk.from_str(&wrk.path("data.csv.validation-errors.tsv"));
    assert_eq!(report, "earlier report\n");
    assert_no_error_report_temp(&wrk);
}

// a run that aborts after an invalid row has already been reported (row 2, in the first
// batch; the ragged row 8 fails the reader in the second) leaves the earlier report intact,
// not a partial one, and no temp behind
#[test]
fn validate_read_error_keeps_earlier_error_report() {
    let wrk = Workdir::new("validate_read_error_keeps_earlier_error_report");
    wrk.create_from_string("schema.json", STREAMED_REPORT_SCHEMA);
    wrk.create_from_string(
        "data.csv",
        "n,s\n1,a\n9,b\n3,c\n4,d\n5,e\n1,f\n2,g\n1,h,extra\n3,i\n4,j\n",
    );
    wrk.create_from_string("data.csv.validation-errors.tsv", "earlier report\n");

    let mut cmd = wrk.command("validate");
    cmd.args(["data.csv", "schema.json", "--batch", "1", "--jobs", "2"]);
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(stderr.contains("Error reading row"), "stderr: {stderr}");

    let report: String = wrk.from_str(&wrk.path("data.csv.validation-errors.tsv"));
    assert_eq!(report, "earlier report\n");
    assert_no_error_report_temp(&wrk);
}

// a report being replaced keeps the mode it had - restricted (0600) or wider than the umask
// allows a new file (0666) - as it did when it was truncated in place
#[cfg(unix)]
#[test]
fn validate_replaced_error_report_keeps_its_mode() {
    use std::os::unix::fs::PermissionsExt;

    // a replaced report keeps its mode, but never beyond the source's (0644 here)
    for (mode, expected) in [(0o600, 0o600), (0o666, 0o644)] {
        let wrk = Workdir::new("validate_replaced_error_report_keeps_its_mode");
        wrk.create_from_string("schema.json", STREAMED_REPORT_SCHEMA);
        wrk.create_from_string("data.csv", "n,s\n1,a\n9,b\n");
        std::fs::set_permissions(wrk.path("data.csv"), std::fs::Permissions::from_mode(0o644))
            .unwrap();
        let report_path = wrk.path("data.csv.validation-errors.tsv");
        wrk.create_from_string("data.csv.validation-errors.tsv", "earlier report\n");
        std::fs::set_permissions(&report_path, std::fs::Permissions::from_mode(mode)).unwrap();

        let mut cmd = wrk.command("validate");
        cmd.args(["data.csv", "schema.json"]);
        wrk.assert_err(&mut cmd);

        let report: String = wrk.from_str(&report_path);
        assert_eq!(
            report,
            "row_number\tfield\terror\n2\tn\t9 is greater than the maximum of 5\n"
        );
        let got = std::fs::metadata(&report_path)
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(got, expected, "report mode {got:o}, expected {expected:o}");
    }
}

#[test]
#[cfg(unix)]
fn validate_read_only_error_report_is_an_error() {
    use std::os::unix::fs::PermissionsExt;

    let wrk = Workdir::new("validate_read_only_error_report_is_an_error");
    wrk.create_from_string("schema.json", STREAMED_REPORT_SCHEMA);
    wrk.create_from_string("data.csv", "n,s\n1,a\n9,b\n");
    let report_path = wrk.path("data.csv.validation-errors.tsv");
    wrk.create_from_string("data.csv.validation-errors.tsv", "earlier report\n");
    std::fs::set_permissions(&report_path, std::fs::Permissions::from_mode(0o444)).unwrap();
    // root can write a read-only file, so there is nothing to refuse
    if std::fs::OpenOptions::new()
        .write(true)
        .open(&report_path)
        .is_ok()
    {
        return;
    }

    let mut cmd = wrk.command("validate");
    cmd.args(["data.csv", "schema.json"]);
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(stderr.contains("Permission denied"), "stderr: {stderr}");

    let report: String = wrk.from_str(&report_path);
    assert_eq!(report, "earlier report\n");
    assert_no_error_report_temp(&wrk);
}

#[test]
#[cfg(unix)]
fn validate_symlinked_error_report_writes_its_target() {
    for target_exists in [true, false] {
        let wrk = Workdir::new("validate_symlinked_error_report_writes_its_target");
        wrk.create_from_string("schema.json", STREAMED_REPORT_SCHEMA);
        wrk.create_from_string("data.csv", "n,s\n1,a\n9,b\n");
        if target_exists {
            wrk.create_from_string("target.tsv", "earlier report\n");
        }
        let link_path = wrk.path("data.csv.validation-errors.tsv");
        std::os::unix::fs::symlink("target.tsv", &link_path).unwrap();

        let mut cmd = wrk.command("validate");
        cmd.args(["data.csv", "schema.json"]);
        wrk.assert_err(&mut cmd);

        assert!(
            std::fs::symlink_metadata(&link_path)
                .unwrap()
                .file_type()
                .is_symlink(),
            "the report link was replaced (target_exists: {target_exists})"
        );
        let report: String = wrk.from_str(&wrk.path("target.tsv"));
        assert_eq!(
            report,
            "row_number\tfield\terror\n2\tn\t9 is greater than the maximum of 5\n"
        );
        assert_no_error_report_temp(&wrk);
    }
}

#[cfg(unix)]
fn mode_of(path: &std::path::Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[test]
#[cfg(unix)]
fn validate_outputs_no_wider_than_source() {
    use std::os::unix::fs::PermissionsExt;

    // (JSON Schema mode?, data); both write .valid, .invalid and the report
    let runs = [(true, "n,s\n1,a\n9,b\n"), (false, "n,s\n1,a\n2\n")];
    for (schema, data) in runs {
        for source_mode in [0o600, 0o644] {
            for replacing in [false, true] {
                let wrk = Workdir::new("validate_outputs_no_wider_than_source").flexible(true);
                wrk.create_from_string("schema.json", STREAMED_REPORT_SCHEMA);
                wrk.create_from_string("data.csv", data);
                std::fs::set_permissions(
                    wrk.path("data.csv"),
                    std::fs::Permissions::from_mode(source_mode),
                )
                .unwrap();
                let outputs = [
                    "data.csv.valid",
                    "data.csv.invalid",
                    "data.csv.validation-errors.tsv",
                ];
                if replacing {
                    for output in outputs {
                        wrk.create_from_string(output, "earlier\n");
                        std::fs::set_permissions(
                            wrk.path(output),
                            std::fs::Permissions::from_mode(0o644),
                        )
                        .unwrap();
                    }
                }

                let mut cmd = wrk.command("validate");
                if schema {
                    cmd.args(["data.csv", "schema.json"]);
                } else {
                    cmd.args(["--split-ragged", "data.csv"]);
                }
                wrk.assert_err(&mut cmd);

                for output in outputs {
                    let got = mode_of(&wrk.path(output));
                    let case = format!(
                        "{output} (schema: {schema}, source {source_mode:o}, replacing: \
                         {replacing})"
                    );
                    assert_eq!(got & !source_mode, 0, "{case}: mode {got:o}");
                    if replacing {
                        assert_eq!(got, 0o644 & source_mode, "{case}: mode {got:o}");
                    }
                }
                assert_no_error_report_temp(&wrk);
            }
        }
    }
}

#[test]
#[cfg(unix)]
fn validate_split_ragged_compressed_outputs_take_the_archive_mode() {
    use std::os::unix::fs::PermissionsExt;

    // the mode comes from the .sz file or zip archive as given, not the temp it is unpacked to
    for source_mode in [0o600, 0o644] {
        for zip in [false, true] {
            let wrk =
                Workdir::new("validate_split_ragged_compressed_outputs_take_the_archive_mode")
                    .flexible(true);
            let (input, base) = if zip {
                create_zip(&wrk, "data.zip", &[("data.csv", "x,y\n1,2\n3\n")]);
                ("data.zip", "data.zip.data.csv")
            } else {
                wrk.create_from_string("data.csv", "x,y\n1,2\n3\n");
                let mut compress = wrk.command("snappy");
                compress
                    .args(["compress", "data.csv"])
                    .args(["--output", "data.csv.sz"]);
                wrk.assert_success(&mut compress);
                ("data.csv.sz", "data.csv.sz")
            };
            std::fs::set_permissions(
                wrk.path(input),
                std::fs::Permissions::from_mode(source_mode),
            )
            .unwrap();
            let outputs =
                ["valid", "invalid", "validation-errors.tsv"].map(|s| format!("{base}.{s}"));
            for output in &outputs {
                wrk.create_from_string(output, "earlier\n");
                std::fs::set_permissions(wrk.path(output), std::fs::Permissions::from_mode(0o644))
                    .unwrap();
            }

            let mut cmd = wrk.command("validate");
            cmd.args(["--split-ragged", input]);
            wrk.assert_err(&mut cmd);

            for output in &outputs {
                let got = mode_of(&wrk.path(output));
                assert_eq!(
                    got,
                    0o644 & source_mode,
                    "{output} (source {source_mode:o}): mode {got:o}"
                );
            }
            let invalid: String = wrk.from_str(&wrk.path(&outputs[1]));
            assert_eq!(invalid, "x,y\n3\n");
        }
    }
}

#[test]
#[cfg(unix)]
fn validate_split_ragged_clean_run_ignores_a_read_only_valid() {
    use std::os::unix::fs::PermissionsExt;

    // a clean run replaces nothing, so an earlier .valid need not be writable
    let wrk = Workdir::new("validate_split_ragged_clean_run_ignores_a_read_only_valid");
    wrk.create_from_string("data.csv", "x,y\n1,2\n");
    wrk.create_from_string("data.csv.valid", "earlier\n");
    std::fs::set_permissions(
        wrk.path("data.csv.valid"),
        std::fs::Permissions::from_mode(0o444),
    )
    .unwrap();

    let mut cmd = wrk.command("validate");
    cmd.args(["--split-ragged", "data.csv"]);
    wrk.assert_success(&mut cmd);

    let valid: String = wrk.from_str(&wrk.path("data.csv.valid"));
    assert_eq!(valid, "earlier\n");
    assert_no_error_report_temp(&wrk);

    // a ragged run would replace it, so then it is refused, before anything is replaced
    if std::fs::OpenOptions::new()
        .write(true)
        .open(wrk.path("data.csv.valid"))
        .is_ok()
    {
        return; // root can write a read-only file
    }
    wrk.create_from_string("data.csv", "x,y\n1,2\n3\n");
    let mut cmd = wrk.command("validate");
    cmd.args(["--split-ragged", "data.csv"]);
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(stderr.contains("Permission denied"), "stderr: {stderr}");
    let valid: String = wrk.from_str(&wrk.path("data.csv.valid"));
    assert_eq!(valid, "earlier\n");
    assert!(!wrk.path("data.csv.invalid").exists());
    assert_no_error_report_temp(&wrk);
}

#[test]
#[cfg(unix)]
fn validate_read_only_invalid_replaces_nothing() {
    use std::os::unix::fs::PermissionsExt;

    // the refusal comes before any output is replaced, so no mix of new and old is left
    let runs = [(true, "n,s\n1,a\n9,b\n"), (false, "n,s\n1,a\n2\n")];
    for (schema, data) in runs {
        let wrk = Workdir::new("validate_read_only_invalid_replaces_nothing").flexible(true);
        wrk.create_from_string("schema.json", STREAMED_REPORT_SCHEMA);
        wrk.create_from_string("data.csv", data);
        wrk.create_from_string("data.csv.valid", "earlier\n");
        wrk.create_from_string("data.csv.invalid", "earlier\n");
        std::fs::set_permissions(
            wrk.path("data.csv.invalid"),
            std::fs::Permissions::from_mode(0o444),
        )
        .unwrap();
        if std::fs::OpenOptions::new()
            .write(true)
            .open(wrk.path("data.csv.invalid"))
            .is_ok()
        {
            return; // root can write a read-only file
        }

        let mut cmd = wrk.command("validate");
        if schema {
            cmd.args(["data.csv", "schema.json"]);
        } else {
            cmd.args(["--split-ragged", "data.csv"]);
        }
        let stderr = wrk.stderr_on_error(&mut cmd);
        assert!(stderr.contains("Permission denied"), "stderr: {stderr}");

        let valid: String = wrk.from_str(&wrk.path("data.csv.valid"));
        assert_eq!(valid, "earlier\n", "schema: {schema}");
        assert_no_error_report_temp(&wrk);
    }
}

#[test]
#[cfg(feature = "get")]
fn validate_dc_input_writes_its_outputs() {
    // a `dc:` reference is not a file: the outputs take their mode from the cached file Config
    // resolves it to, not from the reference itself
    let wrk = Workdir::new("validate_dc_input_writes_its_outputs");
    let cache_dir = wrk.path("qsvcache");
    let tmp_dir = wrk.path("tmp");
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let confined = |command: &str| {
        let mut cmd = wrk.command(command);
        cmd.env("QSV_CACHE_DIR", &cache_dir)
            .env("TMPDIR", &tmp_dir)
            .env("TMP", &tmp_dir)
            .env("TEMP", &tmp_dir);
        cmd
    };
    wrk.create_from_string("schema.json", STREAMED_REPORT_SCHEMA);
    wrk.create_from_string("src.csv", "n,s\n1,a\n9,b\n");
    let mut get = confined("get");
    get.args(["--name", "dvtest.csv", "src.csv"]);
    wrk.assert_success(&mut get);

    let mut cmd = confined("validate");
    cmd.args(["dc:dvtest.csv", "schema.json"]);
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(
        stderr.contains("1 out of 2 records invalid."),
        "stderr: {stderr}"
    );

    let invalid: String = wrk.from_str(&wrk.path("dc:dvtest.csv.invalid"));
    assert_eq!(invalid, "n,s\n9,b\n");
    let valid: String = wrk.from_str(&wrk.path("dc:dvtest.csv.valid"));
    assert_eq!(valid, "n,s\n1,a\n");
    let report: String = wrk.from_str(&wrk.path("dc:dvtest.csv.validation-errors.tsv"));
    assert_eq!(
        report,
        "row_number\tfield\terror\n2\tn\t9 is greater than the maximum of 5\n"
    );
}

#[test]
#[cfg(unix)]
fn validate_stdin_outputs_keep_their_mode() {
    use std::os::unix::fs::PermissionsExt;

    // stdin has no file to take a mode from; its spool is ours, not the user's
    let wrk = Workdir::new("validate_stdin_outputs_keep_their_mode");
    wrk.create_from_string("schema.json", STREAMED_REPORT_SCHEMA);
    let outputs = [
        "stdin.csv.valid",
        "stdin.csv.invalid",
        "stdin.csv.validation-errors.tsv",
    ];
    for output in outputs {
        wrk.create_from_string(output, "earlier\n");
        std::fs::set_permissions(wrk.path(output), std::fs::Permissions::from_mode(0o666)).unwrap();
    }

    let mut cmd = wrk.command("validate");
    cmd.args(["-", "schema.json"]);
    let output = output_with_stdin(&mut cmd, b"n,s\n1,a\n9,b\n");
    assert!(!output.status.success());

    for output in outputs {
        let got = mode_of(&wrk.path(output));
        assert_eq!(got, 0o666, "{output}: mode {got:o}");
    }
    let invalid: String = wrk.from_str(&wrk.path("stdin.csv.invalid"));
    assert_eq!(invalid, "n,s\n9,b\n");
}

#[test]
fn validate_adur_public_toilets_dataset_with_json_schema_valid_output() {
    let wrk = Workdir::new("validate_valid_output").flexible(true);

    // copy schema file to workdir
    let schema: String = wrk.load_test_resource("public-toilets-schema.json");
    wrk.create_from_string("schema.json", &schema);

    // copy csv file to workdir
    let csv: String = wrk.load_test_resource("adur-public-toilets-valid.csv");
    wrk.create_from_string("data.csv", &csv);

    // run validate command
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv")
        .arg("schema.json")
        .args(["--valid-output", "-"]);

    let (got, out): (Vec<Vec<String>>, String) = wrk.read_stdout_and_stderr_on_error(&mut cmd);
    let expected = "13\n";
    assert_eq!(out, expected);

    let expected = vec![
        svec!["ExtractDate", "OrganisationURI", "OrganisationLabel", "ServiceTypeURI", "ServiceTypeLabel", "LocationText", "CoordinateReferenceSystem", "GeoX", "GeoY", "GeoPointLicensingURL", "Category", "AccessibleCategory", "RADARKeyNeeded", "BabyChange", "FamilyToilet", "ChangingPlace", "AutomaticPublicConvenience", "FullTimeStaffing", "PartOfCommunityScheme", "CommunitySchemeName", "ChargeAmount", "InfoURL", "OpeningHours", "ManagedBy", "ReportEmail", "ReportTel", "Notes", "UPRN", "Postcode", "StreetAddress", "GeoAreaURI", "GeoAreaLabel"], 
        svec!["07/07/2014 00:00", "http://opendatacommunities.org/id/district-council/adur", "Adur", "http://id.esd.org.uk/service/579", "Public toilets", "PUBLIC CONVENIENCES MONKS RECREATION GROUND CRABTREE LANE LANCING", "OSGB36", "518225", "104730", "http://www.ordnancesurvey.co.uk/business-and-government/help-and-support/public-sector/guidance/derived-data-exemptions.html", "Female and male", "None", "Yes", "No", "No", "No", "No", "No", "No", "", "", "http://www.adur-worthing.gov.uk/streets-and-travel/public-toilets/", "S = 09:00 - 15:00 W = 09:00 - 15:00", "ADC", "surveyor_2@adur-worthing.gov.uk", "01903 221471", "", "60002210", "", "PUBLIC CONVENIENCES MONKS RECREATION GROUND CRABTREE LANE LANCING", "", ""], 
        svec!["07/07/2014 00:00", "http://opendatacommunities.org/id/district-council/adur", "Adur", "http://id.esd.org.uk/service/579", "Public toilets", "PUBLIC CONVENIENCES YEW TREE CLOSE LANCING", "OSGB36", "518222", "104168", "http://www.ordnancesurvey.co.uk/business-and-government/help-and-support/public-sector/guidance/derived-data-exemptions.html", "Female and male", "Unisex", "Yes", "No", "No", "No", "No", "No", "No", "", "", "http://www.adur-worthing.gov.uk/streets-and-travel/public-toilets/", "S = 09:00 - 21:00 W = 09:00 - 17:00", "ADC", "surveyor_4@adur-worthing.gov.uk", "01903 221471", "", "60008859", "", "PUBLIC CONVENIENCES YEW TREE CLOSE LANCING", "", ""], 
        svec!["07/07/2014 00:00", "http://opendatacommunities.org/id/district-council/adur", "Adur", "http://id.esd.org.uk/service/579", "Public toilets", "PUBLIC CONVENIENCES BEACH GREEN SHOREHAM-BY-SEA", "OSGB36", "521299", "104515", "http://www.ordnancesurvey.co.uk/business-and-government/help-and-support/public-sector/guidance/derived-data-exemptions.html", "Female and male", "Unisex", "Yes", "No", "No", "No", "No", "No", "No", "", "", "http://www.adur-worthing.gov.uk/streets-and-travel/public-toilets/", "S = 09:00 - 21:00 W = 09:00 - 17:00", "ADC", "surveyor_5@adur-worthing.gov.uk", "01903 221471", "", "60009402", "", "PUBLIC CONVENIENCES BEACH GREEN SHOREHAM-BY-SEA", "", ""], 
        svec!["07/07/2014 00:00", "http://opendatacommunities.org/id/district-council/adur", "Adur", "http://id.esd.org.uk/service/579", "Public toilets", "PUBLIC CONVENIENCES ADUR RECREATION GROUND BRIGHTON ROAD SHOREHAM-BY-SEA", "OSGB36", "521048", "104977", "http://www.ordnancesurvey.co.uk/business-and-government/help-and-support/public-sector/guidance/derived-data-exemptions.html", "Female and male", "Unisex", "Yes", "No", "No", "No", "No", "No", "No", "", "", "http://www.adur-worthing.gov.uk/streets-and-travel/public-toilets/", "S = 08:00 - 21:00 W = 08:00 - 17:00", "ADC", "surveyor_6@adur-worthing.gov.uk", "01903 221471", "", "60009666", "", "PUBLIC CONVENIENCES ADUR RECREATION GROUND BRIGHTON ROAD SHOREHAM-BY-SEA", "", ""], 
        svec!["07/07/2014 00:00", "http://opendatacommunities.org/id/district-council/adur", "Adur", "http://id.esd.org.uk/service/579", "Public toilets", "PUBLIC CONVENIENCES FORTHAVEN SHOREHAM-BY-SEA", "OSGB36", "523294", "104588", "http://www.ordnancesurvey.co.uk/business-and-government/help-and-support/public-sector/guidance/derived-data-exemptions.html", "Female and male", "Unisex", "Yes", "No", "No", "No", "No", "No", "No", "", "", "http://www.adur-worthing.gov.uk/streets-and-travel/public-toilets/", "S = 09:00 - 21:00 W = 09:00 - 17:00", "ADC", "surveyor_7@adur-worthing.gov.uk", "01903 221471", "", "60011970", "", "PUBLIC CONVENIENCES FORTHAVEN SHOREHAM-BY-SEA", "", ""], 
        svec!["07/07/2014 00:00", "http://opendatacommunities.org/id/district-council/adur", "Adur", "http://id.esd.org.uk/service/579", "Public toilets", "PUBLIC CONVENIENCES MIDDLE STREET SHOREHAM-BY-SEA", "OSGB36", "521515", "105083", "http://www.ordnancesurvey.co.uk/business-and-government/help-and-support/public-sector/guidance/derived-data-exemptions.html", "Female and male", "Unisex", "Yes", "No", "No", "No", "No", "No", "No", "", "", "http://www.adur-worthing.gov.uk/streets-and-travel/public-toilets/", "S = 09:00 - 21:00 W = 09:00 - 17:00", "ADC", "surveyor_8@adur-worthing.gov.uk", "01903 221471", "", "60014163", "", "PUBLIC CONVENIENCES MIDDLE STREET SHOREHAM-BY-SEA", "", ""], 
        svec!["07/07/2014 00:00", "http://opendatacommunities.org/id/district-council/adur", "Adur", "http://id.esd.org.uk/service/579", "Public toilets", "PUBLIC CONVENIENCES CEMETERY MILL LANE SHOREHAM-BY-SEA", "OSGB36", "521440", "105725", "http://www.ordnancesurvey.co.uk/business-and-government/help-and-support/public-sector/guidance/derived-data-exemptions.html", "Female and male", "None", "No", "No", "No", "No", "No", "No", "No", "", "", "http://www.adur-worthing.gov.uk/streets-and-travel/public-toilets/", "", "ADC", "surveyor_9@adur-worthing.gov.uk", "01903 221471", "Grounds staff only not public", "60014340", "", "PUBLIC CONVENIENCES CEMETERY MILL LANE SHOREHAM-BY-SEA", "", ""], 
        svec!["07/07/2014 00:00", "http://opendatacommunities.org/id/district-council/adur", "Adur", "http://id.esd.org.uk/service/579", "Public toilets", "PUBLIC CONVENIENCES SOUTH PAVILION BUCKINGHAM PARK UPPER SHOREHAM ROAD SHOREHAM-BY-SEA", "OSGB36", "522118", "105939", "http://www.ordnancesurvey.co.uk/business-and-government/help-and-support/public-sector/guidance/derived-data-exemptions.html", "Female and male", "None", "No", "No", "No", "No", "No", "No", "No", "", "", "http://www.adur-worthing.gov.uk/streets-and-travel/public-toilets/", "S = 09:00 - 21:00 W = 09:00 - 17:00", "ADC", "surveyor_10@adur-worthing.gov.uk", "01903 221471", "", "60017866", "", "PUBLIC CONVENIENCES SOUTH PAVILION BUCKINGHAM PARK UPPER SHOREHAM ROAD SHOREHAM-BY-SEA", "", ""], 
        svec!["07/07/2014 00:00", "http://opendatacommunities.org/id/district-council/adur", "Adur", "http://id.esd.org.uk/service/579", "Public toilets", "PUBLIC CONVENIENCE SOUTHWICK STREET SOUTHWICK", "OSGB36", "524401", "105405", "http://www.ordnancesurvey.co.uk/business-and-government/help-and-support/public-sector/guidance/derived-data-exemptions.html", "Female and male", "Unisex", "Yes", "No", "No", "No", "No", "No", "No", "", "", "http://www.adur-worthing.gov.uk/streets-and-travel/public-toilets/", "S = 08:00 - 21:00 W = 08:00 - 17:00", "ADC", "surveyor_11@adur-worthing.gov.uk", "01903 221471", "", "60026354", "", "PUBLIC CONVENIENCE SOUTHWICK STREET SOUTHWICK", "", ""], 
        svec!["07/07/2014 00:00", "http://opendatacommunities.org/id/district-council/adur", "Adur", "http://id.esd.org.uk/service/579", "Public toilets", "WEST BEACH PUBLIC CONVENIENCES WEST BEACH ROAD LANCING", "OSGB36", "520354", "104246", "http://www.ordnancesurvey.co.uk/business-and-government/help-and-support/public-sector/guidance/derived-data-exemptions.html", "Female and male", "Unisex", "Yes", "No", "No", "No", "No", "No", "No", "", "", "http://www.adur-worthing.gov.uk/streets-and-travel/public-toilets/", "S = 09:00 - 21:00 W = 09:00 - 17:00", "", "surveyor_12@adur-worthing.gov.uk", "01903 221471", "", "60028994", "", "WEST BEACH PUBLIC CONVENIENCES WEST BEACH ROAD LANCING", "", ""], 
        svec!["07/07/2014 00:00", "http://opendatacommunities.org/id/district-council/adur", "Adur", "http://id.esd.org.uk/service/579", "Public toilets", "BEACH TOILETS BASIN ROAD SOUTH SOUTHWICK", "OSGB36", "524375", "104753", "http://www.ordnancesurvey.co.uk/business-and-government/help-and-support/public-sector/guidance/derived-data-exemptions.html", "Female and male", "Unisex", "Yes", "No", "No", "No", "No", "No", "No", "", "", "http://www.adur-worthing.gov.uk/streets-and-travel/public-toilets/", "S = 09:00 - 21:00 W = 09:00 - 17:00", "ADC", "surveyor_13@adur-worthing.gov.uk", "01903 221471", "", "60029181", "", "BEACH TOILETS BASIN ROAD SOUTH SOUTHWICK", "", ""], 
        svec!["07/07/2014 00:00", "http://opendatacommunities.org/id/district-council/adur", "Adur", "http://id.esd.org.uk/service/579", "Public toilets", "BEACH TOILETS BASIN ROAD SOUTH SOUTHWICK", "OSGB36", "522007", "106062", "http://www.ordnancesurvey.co.uk/business-and-government/help-and-support/public-sector/guidance/derived-data-exemptions.html", "Female and male", "None", "No", "No", "No", "No", "No", "No", "No", "", "", "http://www.adur-worthing.gov.uk/streets-and-travel/public-toilets/", "", "ADC", "surveyor_14@adur-worthing.gov.uk", "01903 221471", "Grounds staff only not public", "60032527", "", "PUBLIC CONVENIENCE NORTH PAVILION BUCKINGHAM PARK UPPER SHOREHAM ROAD SHOREHAM-BY-SEA", "", ""], 
        svec!["07/07/2014 00:00", "http://opendatacommunities.org/id/district-council/adur", "Adur", "http://id.esd.org.uk/service/579", "Public toilets", "BEACH TOILETS BASIN ROAD SOUTH SOUTHWICK", "OSGB36", "522083", "105168", "http://www.ordnancesurvey.co.uk/business-and-government/help-and-support/public-sector/guidance/derived-data-exemptions.html", "Female and male", "Unisex", "Yes", "No", "No", "No", "No", "No", "No", "", "", "http://www.adur-worthing.gov.uk/streets-and-travel/public-toilets/", "09.00 - 17.00", "ADC", "surveyor_15@adur-worthing.gov.uk", "01903 221471", "", "60034215", "", "PUBLIC CONVENIENCES CIVIC CENTRE HAM ROAD SHOREHAM-BY-SEA", "", ""]    
    ];
    assert_eq!(got, expected);
}

#[test]
fn validate_with_schema_noheader() {
    let wrk = Workdir::new("validate_with_schema_noheader").flexible(true);

    // copy schema file to workdir
    let schema: String = wrk.load_test_resource("public-toilets-schema.json");
    wrk.create_from_string("schema.json", &schema);

    // copy csv file to workdir
    let csv: String = wrk.load_test_resource("adur-public-toilets-valid.csv");
    wrk.create_from_string("data.csv", &csv);

    // run validate command
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv")
        .arg("schema.json")
        .arg("--no-headers")
        .args(["--valid-output", "-"]);

    let got = wrk.stderr_on_error(&mut cmd);
    let expected = "Cannot validate CSV without headers against a JSON Schema.\n".to_string();
    assert_eq!(got, expected);
}

#[test]
fn validate_adur_public_toilets_dataset_with_json_schema_url() {
    let wrk = Workdir::new("validate").flexible(true);

    // copy csv file to workdir
    let csv: String = wrk.load_test_resource("adur-public-toilets.csv");
    wrk.create_from_string("data.csv", &csv);

    // run validate command
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("https://raw.githubusercontent.com/dathere/qsv/master/resources/test/public-toilets-schema.json");

    wrk.assert_err(&mut cmd);

    let invalid_output: String = wrk.from_str(&wrk.path("data.csv.invalid"));
    assert_eq!(adur_invalids().to_string(), invalid_output);

    // check validation error output
    let validation_error_output: String = wrk.from_str(&wrk.path("data.csv.validation-errors.tsv"));
    assert_eq!(adur_errors(), validation_error_output);
}

#[test]
fn validate_dynenum_with_column() {
    let wrk = Workdir::new("validate_dynenum_with_column").flexible(true);

    // Create lookup file first
    wrk.create(
        "lookup.csv",
        vec![
            svec!["code", "name", "category"],
            svec!["A1", "Apple", "fruit"],
            svec!["B2", "Banana", "fruit"],
            svec!["C3", "Carrot", "vegetable"],
        ],
    );

    // Create test data
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "product", "type"],
            svec!["1", "Apple", "fruit"],
            svec!["2", "Banana", "fruit"],
            svec!["3", "Orange", "fruit"], // Invalid - not in lookup
            svec!["4", "Grape", "fruit"],  // Invalid - not in lookup
        ],
    );

    // Create schema using dynamicEnum with column specification
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "product": { 
                    "type": "string",
                    "dynamicEnum": "lookup.csv|name"
                },
                "type": { "type": "string" }
            }
        }"#,
    );

    // Run validate command
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");
    wrk.assert_err(&mut cmd);

    // Check validation-errors.tsv
    let validation_errors: String = wrk.from_str(&wrk.path("data.csv.validation-errors.tsv"));

    let expected_errors = r#"row_number	field	error
3	product	"Orange" is not a valid dynamicEnum value
4	product	"Grape" is not a valid dynamicEnum value
"#;
    assert_eq!(validation_errors, expected_errors);

    // Check valid records
    let valid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.valid");
    let expected_valid = vec![svec!["1", "Apple", "fruit"], svec!["2", "Banana", "fruit"]];
    assert_eq!(valid_records, expected_valid);

    // Check invalid records
    let invalid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.invalid");
    let expected_invalid = vec![svec!["3", "Orange", "fruit"], svec!["4", "Grape", "fruit"]];
    assert_eq!(invalid_records, expected_invalid);
}

#[test]
fn validate_dynenum_with_column_index() {
    let wrk = Workdir::new("validate_dynenum_with_column_index").flexible(true);

    // Create a sample CSV file with multiple columns
    wrk.create(
        "lookup.csv",
        vec![
            svec!["code", "name", "category"],
            svec!["A1", "Apple", "fruit"],
            svec!["B2", "Banana", "fruit"],
            svec!["C3", "Carrot", "vegetable"],
        ],
    );

    // Create test data
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "category", "code"],
            svec!["1", "fruit", "A1"],
            svec!["2", "vegetable", "D4"], // Invalid - code not in lookup
            svec!["3", "fruit", "B2"],
            svec!["4", "fruit", "X9"], // Invalid - code not in lookup
        ],
    );

    // Create schema using dynamicEnum with column index
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "category": { "type": "string" },
                "code": { 
                    "type": "string",
                    "dynamicEnum": "lookup.csv|0"
                }
            }
        }"#,
    );

    // Run validate command
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");
    wrk.assert_err(&mut cmd);

    // Check validation-errors.tsv
    let validation_errors = wrk
        .read_to_string("data.csv.validation-errors.tsv")
        .unwrap();
    let expected_errors = "row_number\tfield\terror\n2\tcode\t\"D4\" is not a valid dynamicEnum \
                           value\n4\tcode\t\"X9\" is not a valid dynamicEnum value\n";
    assert_eq!(validation_errors, expected_errors);

    // Check valid records
    let valid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.valid");
    let expected_valid = vec![svec!["1", "fruit", "A1"], svec!["3", "fruit", "B2"]];
    assert_eq!(valid_records, expected_valid);

    // Check invalid records
    let invalid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.invalid");
    let expected_invalid = vec![svec!["2", "vegetable", "D4"], svec!["4", "fruit", "X9"]];
    assert_eq!(invalid_records, expected_invalid);
}

#[test]
fn validate_dynenum_with_invalid_column() {
    let wrk = Workdir::new("validate_dynenum_with_invalid_column").flexible(true);

    // Create lookup file first
    wrk.create(
        "lookup.csv",
        vec![
            svec!["code", "name"],
            svec!["A1", "Apple"],
            svec!["B2", "Banana"],
        ],
    );

    // Create test data
    wrk.create("data.csv", vec![svec!["id", "name"], svec!["1", "Apple"]]);

    // Create schema using dynamicEnum with non-existent column
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "name": { 
                    "type": "string",
                    "dynamicEnum": "lookup.csv|nonexistent_column"
                }
            }
        }"#,
    );

    // Run validate command
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");

    // Check error output
    let got = wrk.stderr_on_error(&mut cmd);
    // Both lite and non-lite share the same helper (`load_dynenum_set`) and emit the
    // same error wording.
    assert!(got.ends_with(
        "Cannot compile JSONschema. error: Column 'nonexistent_column' not found in lookup \
         table\nTry running `qsv validate schema schema.json` to check the JSON Schema file.\n"
    ));
}

#[test]
fn validate_dynenum_with_remote_csv() {
    let wrk = Workdir::new("validate_dynenum_with_remote_csv").flexible(true);

    // Create test data
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "fruit"],
            svec!["1", "banana"],
            svec!["2", "mango"], // Invalid - not in fruits.csv
            svec!["3", "apple"],
            svec!["4", "dragonfruit"], // Invalid - not in fruits.csv
        ],
    );

    // Create schema using dynamicEnum with remote CSV
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "fruit": { 
                    "type": "string",
                    "dynamicEnum": "https://raw.githubusercontent.com/dathere/qsv/refs/heads/master/resources/test/fruits.csv"
                }
            }
        }"#,
    );

    // Run validate command
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");
    wrk.assert_err(&mut cmd);

    // Check validation-errors.tsv
    let validation_errors = wrk
        .read_to_string("data.csv.validation-errors.tsv")
        .unwrap();
    let expected_errors = r#"row_number	field	error
2	fruit	"mango" is not a valid dynamicEnum value
4	fruit	"dragonfruit" is not a valid dynamicEnum value
"#;
    assert_eq!(validation_errors, expected_errors);

    // Check valid records
    let valid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.valid");
    let expected_valid = vec![svec!["1", "banana"], svec!["3", "apple"]];
    assert_eq!(valid_records, expected_valid);

    // Check invalid records
    let invalid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.invalid");
    let expected_invalid = vec![svec!["2", "mango"], svec!["4", "dragonfruit"]];
    assert_eq!(invalid_records, expected_invalid);
}

#[cfg(feature = "lite")]
#[test]
fn validate_lite_dynenum_combinations() {
    let wrk = Workdir::new("validate_lite_dynenum_combinations").flexible(true);

    // Create lookup file first
    wrk.create(
        "lookup.csv",
        vec![
            svec!["id", "name", "category"],
            svec!["1", "Apple", "fruit"],
            svec!["2", "Banana", "fruit"],
            svec!["3", "Carrot", "vegetable"],
        ],
    );

    // Test cases with different dynamicEnum URI patterns
    let test_cases = vec![
        // Simple file path
        (
            "lookup.csv",
            vec![
                svec!["id", "product"],
                svec!["1", "Apple"],   // invalid
                svec!["2", "Orange"],  // invalid
            ],
            2,
        ),
        // File path with column name
        (
            "lookup.csv|name",
            vec![
                svec!["id", "product"],
                svec!["1", "Apple"],   // valid
                svec!["2", "Orange"],  // invalid
            ],
            1,
        ),
        // File path with column index (2nd col - 0-based index)
        (
            "lookup.csv|1",
            vec![
                svec!["id", "product"],
                svec!["1", "Apple"],   // valid
                svec!["2", "Orange"],  // invalid
            ],
            1,
        ),
        // HTTP URL
        (
            "https://raw.githubusercontent.com/dathere/qsv/refs/heads/master/resources/test/fruits.csv",
            vec![
                svec!["id", "fruit"],
                svec!["1", "banana"],  // valid
                svec!["2", "mango"],   // invalid
            ],
            1,
        ),
        // HTTP URL with column
        (
            "https://raw.githubusercontent.com/dathere/qsv/refs/heads/master/resources/test/fruits.csv|0",
            vec![
                svec!["id", "fruit"],
                svec!["1", "banana"],  // valid
                svec!["2", "mango"],   // invalid
            ],
            1,
        ),
        // HTTP URL with column by name
        (
            "https://raw.githubusercontent.com/dathere/qsv/refs/heads/master/resources/test/fruits.csv|fruit",
            vec![
                svec!["id", "fruit"],
                svec!["1", "banana"],  // valid
                svec!["2", "mango"],   // invalid
                svec!["3", "strawberry"], // valid
            ],
            1,
        ),
    ];

    for (uri, data, expected_invalid_count) in test_cases {
        // Create schema using dynamicEnum
        let schema = format!(
            r#"{{
                "$schema": "https://json-schema.org/draft/2020-12/schema",
                "type": "object",
                "properties": {{
                    "id": {{ "type": "string" }},
                    "product": {{ 
                        "type": "string",
                        "dynamicEnum": "{}"
                    }}
                }}
            }}"#,
            uri
        );
        wrk.create_from_string("schema.json", &schema);

        // Create test data
        wrk.create("data.csv", data);

        // Run validate command
        let mut cmd = wrk.command("validate");
        cmd.arg("data.csv").arg("schema.json");
        wrk.output(&mut cmd);

        // Check validation errors count
        let validation_errors = wrk
            .read_to_string("data.csv.validation-errors.tsv")
            .unwrap();
        let error_count = validation_errors.lines().count() - 1; // subtract header row
        assert_eq!(
            error_count, expected_invalid_count,
            "Failed for URI: {}",
            uri
        );
    }
}

#[test]
fn validate_unique_combined_with() {
    let wrk = Workdir::new("validate_unique_combined_with").flexible(true);

    // Create test data with duplicate combinations
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "name", "email", "department"],
            svec!["1", "John Doe", "john@example.com", "IT"],
            svec!["2", "Jane Smith", "jane@example.com", "HR"],
            svec!["3", "John Doe", "john@example.com", "IT"], // Duplicate name+email
            svec!["4", "Bob Wilson", "bob@example.com", "IT"],
            svec!["5", "Jane Smith", "jane@example.com", "HR"], // Duplicate name+email
        ],
    );

    // Create schema using uniqueCombinedWith to validate unique name+email combinations
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "name": { "type": "string" },
                "email": { "type": "string" },
                "department": { "type": "string" }
            },
            "uniqueCombinedWith": ["name", "email"]
        }"#,
    );

    // Run validate command
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");
    wrk.assert_err(&mut cmd);

    // Check validation-errors.tsv
    let validation_errors = wrk
        .read_to_string("data.csv.validation-errors.tsv")
        .unwrap();
    let expected_errors = r#"row_number	field	error
3		Combination of values for columns name, email is not unique
5		Combination of values for columns name, email is not unique
"#;
    assert_eq!(validation_errors, expected_errors);

    // Check valid records
    let valid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.valid");
    let expected_valid = vec![
        svec!["1", "John Doe", "john@example.com", "IT"],
        svec!["2", "Jane Smith", "jane@example.com", "HR"],
        svec!["4", "Bob Wilson", "bob@example.com", "IT"],
    ];
    assert_eq!(valid_records, expected_valid);

    // Check invalid records
    let invalid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.invalid");
    let expected_invalid = vec![
        svec!["3", "John Doe", "john@example.com", "IT"],
        svec!["5", "Jane Smith", "jane@example.com", "HR"],
    ];
    assert_eq!(invalid_records, expected_invalid);
}

#[test]
fn validate_unique_combined_with_indices() {
    let wrk = Workdir::new("validate_unique_combined_with_indices").flexible(true);

    // Create test data with duplicate combinations
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "name", "email", "department"],
            svec!["1", "John Doe", "john@example.com", "IT"],
            svec!["2", "Jane Smith", "jane@example.com", "HR"],
            svec!["3", "John Doe", "john@example.com", "IT"], // Duplicate name+email
            svec!["4", "Bob Wilson", "bob@example.com", "IT"],
            svec!["5", "Jane Smith", "jane@example.com", "HR"], // Duplicate name+email
        ],
    );

    // Create schema using uniqueCombinedWith with column indices (1=name, 2=email)
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "name": { "type": "string" },
                "email": { "type": "string" },
                "department": { "type": "string" }
            },
            "uniqueCombinedWith": [1, 2]
        }"#,
    );

    // Run validate command
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");
    wrk.assert_err(&mut cmd);

    // Check validation-errors.tsv
    let validation_errors = wrk
        .read_to_string("data.csv.validation-errors.tsv")
        .unwrap();
    let expected_errors = r#"row_number	field	error
3		Combination of values for columns 1, 2 is not unique
5		Combination of values for columns 1, 2 is not unique
"#;
    assert_eq!(validation_errors, expected_errors);

    // Check valid records
    let valid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.valid");
    let expected_valid = vec![
        svec!["1", "John Doe", "john@example.com", "IT"],
        svec!["2", "Jane Smith", "jane@example.com", "HR"],
        svec!["4", "Bob Wilson", "bob@example.com", "IT"],
    ];
    assert_eq!(valid_records, expected_valid);

    // Check invalid records
    let invalid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.invalid");
    let expected_invalid = vec![
        svec!["3", "John Doe", "john@example.com", "IT"],
        svec!["5", "Jane Smith", "jane@example.com", "HR"],
    ];
    assert_eq!(invalid_records, expected_invalid);
}

#[test]
fn validate_unique_combined_with_both_names_and_indices() {
    let wrk = Workdir::new("validate_unique_combined_with_both_names_and_indices").flexible(true);

    // Create test data with duplicate combinations
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "name", "email", "department"],
            svec!["1", "John Doe", "john@example.com", "IT"],
            svec!["2", "Jane Smith", "jane@example.com", "HR"],
            svec!["3", "John Doe", "john@example.com", "IT"], // Duplicate name+email
            svec!["4", "Bob Wilson", "bob@example.com", "IT"],
            svec!["5", "Jane Smith", "jane@example.com", "HR"], // Duplicate name+email
        ],
    );

    // Create schema using uniqueCombinedWith to validate unique name+email combinations
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "name": { "type": "string" },
                "email": { "type": "string" },
                "department": { "type": "string" }
            },
            "uniqueCombinedWith": ["name", 2]
        }"#,
    );

    // Run validate command
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");
    wrk.assert_err(&mut cmd);

    // Check validation-errors.tsv
    let validation_errors = wrk
        .read_to_string("data.csv.validation-errors.tsv")
        .unwrap();
    let expected_errors = r#"row_number	field	error
3		Combination of values for columns name, 2 is not unique
5		Combination of values for columns name, 2 is not unique
"#;
    assert_eq!(validation_errors, expected_errors);

    // Check valid records
    let valid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.valid");
    let expected_valid = vec![
        svec!["1", "John Doe", "john@example.com", "IT"],
        svec!["2", "Jane Smith", "jane@example.com", "HR"],
        svec!["4", "Bob Wilson", "bob@example.com", "IT"],
    ];
    assert_eq!(valid_records, expected_valid);

    // Check invalid records
    let invalid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.invalid");
    let expected_invalid = vec![
        svec!["3", "John Doe", "john@example.com", "IT"],
        svec!["5", "Jane Smith", "jane@example.com", "HR"],
    ];
    assert_eq!(invalid_records, expected_invalid);
}

#[test]
fn validate_unique_combined_with_empty_values() {
    let wrk = Workdir::new("validate_unique_combined_with_empty_values").flexible(true);

    // Create test data with empty values
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "name", "email", "department"],
            svec!["1", "John Doe", "john@example.com", "IT"],
            svec!["2", "", "jane@example.com", "HR"], // Empty name
            svec!["3", "John Doe", "", "IT"],         // Empty email
            svec!["4", "", "", "IT"],                 // Both empty
            svec!["5", "", "", "HR"],                 // Both empty - duplicate of row 4
        ],
    );

    // Create schema using uniqueCombinedWith to validate unique name+email combinations
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "name": { 
                    "oneOf": [
                        { "type": "string", "minLength": 0 },
                        { "type": "null" }
                    ]
                },
                "email": { 
                    "oneOf": [
                        { "type": "string", "minLength": 0 },
                        { "type": "null" }
                    ]
                },
                "department": { "type": "string" }
            },
            "uniqueCombinedWith": ["name", "email"]
        }"#,
    );

    // Run validate command
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");
    wrk.assert_err(&mut cmd);

    // Check validation-errors.tsv
    let validation_errors = wrk
        .read_to_string("data.csv.validation-errors.tsv")
        .unwrap();
    let expected_errors = r#"row_number	field	error
5		Combination of values for columns name, email is not unique
"#;
    assert_eq!(validation_errors, expected_errors);

    // Check valid records
    let valid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.valid");
    let expected_valid = vec![
        svec!["1", "John Doe", "john@example.com", "IT"],
        svec!["2", "", "jane@example.com", "HR"],
        svec!["3", "John Doe", "", "IT"],
        svec!["4", "", "", "IT"],
    ];
    assert_eq!(valid_records, expected_valid);

    // Check invalid records
    let invalid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.invalid");
    let expected_invalid = vec![svec!["5", "", "", "HR"]];
    assert_eq!(invalid_records, expected_invalid);
}

#[test]
fn validate_unique_combined_with_special_chars() {
    let wrk = Workdir::new("validate_unique_combined_with_special_chars").flexible(true);

    // Create test data with special characters
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "name", "email", "department"],
            svec!["1", "John Doe", "john.doe@example.com", "IT"],
            svec!["2", "Jane-Smith", "jane.smith@example.com", "HR"],
            svec!["3", "John Doe", "john.doe@example.com", "IT"], // Duplicate
            svec!["4", "Bob_Wilson", "bob.wilson@example.com", "IT"],
            svec!["5", "Jane-Smith", "jane.smith@example.com", "HR"], // Duplicate
        ],
    );

    // Create schema using uniqueCombinedWith to validate unique name+email combinations
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "name": { "type": "string" },
                "email": { "type": "string" },
                "department": { "type": "string" }
            },
            "uniqueCombinedWith": ["name", "email"]
        }"#,
    );

    // Run validate command
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");
    wrk.assert_err(&mut cmd);

    // Check validation-errors.tsv
    let validation_errors = wrk
        .read_to_string("data.csv.validation-errors.tsv")
        .unwrap();
    let expected_errors = r#"row_number	field	error
3		Combination of values for columns name, email is not unique
5		Combination of values for columns name, email is not unique
"#;
    assert_eq!(validation_errors, expected_errors);

    // Check valid records
    let valid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.valid");
    let expected_valid = vec![
        svec!["1", "John Doe", "john.doe@example.com", "IT"],
        svec!["2", "Jane-Smith", "jane.smith@example.com", "HR"],
        svec!["4", "Bob_Wilson", "bob.wilson@example.com", "IT"],
    ];
    assert_eq!(valid_records, expected_valid);

    // Check invalid records
    let invalid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.invalid");
    let expected_invalid = vec![
        svec!["3", "John Doe", "john.doe@example.com", "IT"],
        svec!["5", "Jane-Smith", "jane.smith@example.com", "HR"],
    ];
    assert_eq!(invalid_records, expected_invalid);
}

#[test]
fn validate_dynenum_with_multiple_columns() {
    let wrk = Workdir::new("validate_dynenum_with_multiple_columns").flexible(true);

    // Create lookup file with multiple columns
    wrk.create(
        "lookup.csv",
        vec![
            svec!["code", "name", "category", "status"],
            svec!["A1", "Apple", "fruit", "active"],
            svec!["B2", "Banana", "fruit", "active"],
            svec!["C3", "Carrot", "vegetable", "inactive"],
            svec!["D4", "Dragon Fruit", "fruit", "active"],
        ],
    );

    // Create test data
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "product", "type", "status"],
            svec!["1", "Apple", "fruit", "active"],
            svec!["2", "Banana", "fruit", "active"],
            svec!["3", "Orange", "fruit", "active"], // Invalid - not in lookup
            svec!["4", "Carrot", "vegetable", "inactive"],
            svec!["5", "Dragon Fruit", "fruit", "active"],
        ],
    );

    // Create schema using dynamicEnum with multiple column validations
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "product": { 
                    "type": "string",
                    "dynamicEnum": "lookup.csv|name"
                },
                "type": { 
                    "type": "string",
                    "dynamicEnum": "lookup.csv|category"
                },
                "status": { 
                    "type": "string",
                    "dynamicEnum": "lookup.csv|status"
                }
            }
        }"#,
    );

    // Run validate command
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");
    wrk.assert_err(&mut cmd);

    // Check validation-errors.tsv
    let validation_errors = wrk
        .read_to_string("data.csv.validation-errors.tsv")
        .unwrap();
    let expected_errors = r#"row_number	field	error
3	product	"Orange" is not a valid dynamicEnum value
"#;
    assert_eq!(validation_errors, expected_errors);

    // Check valid records
    let valid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.valid");
    let expected_valid = vec![
        svec!["1", "Apple", "fruit", "active"],
        svec!["2", "Banana", "fruit", "active"],
        svec!["4", "Carrot", "vegetable", "inactive"],
        svec!["5", "Dragon Fruit", "fruit", "active"],
    ];
    assert_eq!(valid_records, expected_valid);

    // Check invalid records
    let invalid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.invalid");
    let expected_invalid = vec![svec!["3", "Orange", "fruit", "active"]];
    assert_eq!(invalid_records, expected_invalid);
}

#[cfg(not(feature = "lite"))]
#[test]
fn validate_dynenum_with_caching() {
    let wrk = Workdir::new("validate_dynenum_with_caching").flexible(true);

    // Create lookup file
    wrk.create(
        "lookup.csv",
        vec![
            svec!["code", "name"],
            svec!["A1", "Apple"],
            svec!["B2", "Banana"],
            svec!["C3", "Carrot"],
        ],
    );

    // Create test data
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "product"],
            svec!["1", "Apple"],
            svec!["2", "Orange"], // Invalid
            svec!["3", "Banana"],
        ],
    );

    // Create schema using dynamicEnum with cache configuration
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "product": { 
                    "type": "string",
                    "dynamicEnum": "product_cache;3600|lookup.csv|name"
                }
            }
        }"#,
    );

    // Run validate command
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");
    wrk.assert_err(&mut cmd);

    // Check validation-errors.tsv
    let validation_errors = wrk
        .read_to_string("data.csv.validation-errors.tsv")
        .unwrap();
    let expected_errors = r#"row_number	field	error
2	product	"Orange" is not a valid dynamicEnum value
"#;
    assert_eq!(validation_errors, expected_errors);

    // Check valid records
    let valid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.valid");
    let expected_valid = vec![svec!["1", "Apple"], svec!["3", "Banana"]];
    assert_eq!(valid_records, expected_valid);

    // Check invalid records
    let invalid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.invalid");
    let expected_invalid = vec![svec!["2", "Orange"]];
    assert_eq!(invalid_records, expected_invalid);
}

#[test]
fn validate_dynenum_with_invalid_uri() {
    let wrk = Workdir::new("validate_dynenum_with_invalid_uri").flexible(true);

    // Create test data
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "product"],
            svec!["1", "Apple"],
            svec!["2", "Banana"],
        ],
    );

    // Create schema using dynamicEnum with invalid URI
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "product": { 
                    "type": "string",
                    "dynamicEnum": "nonexistent.csv"
                }
            }
        }"#,
    );

    // Run validate command
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");

    // Check error output
    let got = wrk.stderr_on_error(&mut cmd);

    assert!(got.starts_with("Cannot compile JSONschema."));
}

#[test]
fn validate_unique_combined_with_mixed_names_and_indices() {
    let wrk = Workdir::new("validate_unique_combined_with_mixed_names_and_indices").flexible(true);

    // Create test data with duplicate combinations
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "name", "email", "department", "role"],
            svec!["1", "John Doe", "john@example.com", "IT", "Developer"],
            svec!["2", "Jane Smith", "jane@example.com", "HR", "Manager"],
            svec!["3", "John Doe", "john@example.com", "IT", "Developer"], // Duplicate name+email+role
            svec!["4", "Bob Wilson", "bob@example.com", "IT", "Developer"],
            svec!["5", "Jane Smith", "jane@example.com", "HR", "Manager"], // Duplicate name+email+role
            svec!["6", "Alice Brown", "alice@example.com", "IT", "Developer"], // Valid - different role
            svec!["7", "Alice Brown", "alice@example.com", "IT", "Manager"], // Valid - different role
        ],
    );

    // Create schema using uniqueCombinedWith with mix of column names and indices
    // name (by name), email (by index 2), role (by name)
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "name": { "type": "string" },
                "email": { "type": "string" },
                "department": { "type": "string" },
                "role": { "type": "string" }
            },
            "uniqueCombinedWith": ["name", 2, "role"]
        }"#,
    );

    // Run validate command
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");
    wrk.assert_err(&mut cmd);

    // Check validation-errors.tsv
    let validation_errors = wrk
        .read_to_string("data.csv.validation-errors.tsv")
        .unwrap();
    // note: the order of the columns in the error message is named first, then indexed
    // that's why the error message names the columns as name, role, 2,
    // but the order of the columns in the schema is name, 2
    let expected_errors = r#"row_number	field	error
3		Combination of values for columns name, role, 2 is not unique
5		Combination of values for columns name, role, 2 is not unique
"#;
    assert_eq!(validation_errors, expected_errors);

    // Check valid records
    let valid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.valid");
    let expected_valid = vec![
        svec!["1", "John Doe", "john@example.com", "IT", "Developer"],
        svec!["2", "Jane Smith", "jane@example.com", "HR", "Manager"],
        svec!["4", "Bob Wilson", "bob@example.com", "IT", "Developer"],
        svec!["6", "Alice Brown", "alice@example.com", "IT", "Developer"],
        svec!["7", "Alice Brown", "alice@example.com", "IT", "Manager"],
    ];
    assert_eq!(valid_records, expected_valid);

    // Check invalid records
    let invalid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.invalid");
    let expected_invalid = vec![
        svec!["3", "John Doe", "john@example.com", "IT", "Developer"],
        svec!["5", "Jane Smith", "jane@example.com", "HR", "Manager"],
    ];
    assert_eq!(invalid_records, expected_invalid);
}

#[test]
fn validate_no_format_validation() {
    let wrk = Workdir::new("validate_no_format_validation").flexible(true);

    // Create test data with invalid format values
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "name", "email", "website", "fee"],
            svec![
                "1",
                "John Doe",
                "john@example.com",
                "https://example.com",
                "$100.00"
            ],
            svec![
                "2",
                "Jane Smith",
                "not-an-email",
                "not-a-url",
                "not-currency"
            ], // Invalid formats
            svec!["3", "Bob Wilson", "bob.wilson", "ftp://invalid", "€ 50.00"], // Invalid formats
        ],
    );

    // Create schema with format validation
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "name": { "type": "string" },
                "email": { 
                    "type": "string",
                    "format": "email"
                },
                "website": { 
                    "type": "string",
                    "format": "uri"
                },
                "fee": { 
                    "type": "string",
                    "format": "currency"
                }
            }
        }"#,
    );

    // First, run validation WITH format validation (default behavior)
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");
    wrk.assert_err(&mut cmd);

    // Check that format validation errors are present
    let validation_errors = wrk
        .read_to_string("data.csv.validation-errors.tsv")
        .unwrap();

    // Should have format validation errors
    assert!(validation_errors.contains("is not a \"email\""));
    assert!(validation_errors.contains("is not a \"uri\""));
    assert!(validation_errors.contains("is not a \"currency\""));

    // Clean up output files for next test
    let _ = std::fs::remove_file(wrk.path("data.csv.valid"));
    let _ = std::fs::remove_file(wrk.path("data.csv.invalid"));
    let _ = std::fs::remove_file(wrk.path("data.csv.validation-errors.tsv"));

    // Now run validation WITHOUT format validation
    let mut cmd = wrk.command("validate");
    cmd.arg("--no-format-validation")
        .arg("data.csv")
        .arg("schema.json");

    let got: String = wrk.stderr_on_success(&mut cmd);
    let expected = "All 3 records valid.\n";
    assert_eq!(got, expected);

    // Should not create any error files since all records are valid
    // when format validation is disabled
    assert!(!wrk.path("data.csv.invalid").exists());
    assert!(!wrk.path("data.csv.validation-errors.tsv").exists());
}

#[test]
fn validate_json_schema_file() {
    let wrk = Workdir::new("validate_json_schema_file").flexible(true);

    // Create schema with format validation
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "name": { "type": "string" },
                "email": { 
                    "type": "string",
                    "format": "email"
                }
            }
        }"#,
    );

    // Run validate command
    let mut cmd = wrk.command("validate");
    cmd.arg("schema").arg("schema.json");
    wrk.assert_success(&mut cmd);
}

#[test]
fn validate_invalid_json_schema_file() {
    let wrk = Workdir::new("validate_invalid_json_schema_file").flexible(true);

    // Create schema with format validation
    // Create schema with format validation
    // This schema is invalid because it has a draft version that doesn't exist
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-25/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "name": { "type": "string" },
                "email": { 
                    "type": "string",
                    "format": "email"
                }
            }
        }"#,
    );

    // Run validate command
    let mut cmd = wrk.command("validate");
    cmd.arg("schema").arg("schema.json");

    let got = wrk.stderr_on_error(&mut cmd);
    // reqwest >=0.13.4 appends " for url (<url>)" to body-decoding errors; match the
    // stable prefix only so we don't re-couple to reqwest's exact wording.
    let expected_prefix =
        "JSON Schema Meta-Reference Error: Resource \
         'https://json-schema.org/draft/2020-25/schema' is not present in a registry and \
         retrieving it failed: error decoding response body";
    assert!(
        got.starts_with(expected_prefix),
        "stderr did not start with expected prefix.\n  expected prefix: {expected_prefix:?}\n  \
         got: {got:?}"
    );

    // Create schema with format validation
    // This schema is invalid because of invalid types "stringy"
    wrk.create_from_string(
        "schema2.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "stringy" },
                "name": { "type": "string" },
                "email": { 
                    "type": "string",
                    "format": "email"
                }
            }
        }"#,
    );

    // Run validate command
    let mut cmd = wrk.command("validate");
    cmd.arg("schema").arg("schema2.json");

    let got = wrk.stderr_on_error(&mut cmd);
    assert_eq!(
        got,
        "JSON Schema Meta-Reference Error: \"stringy\" is not valid under any of the schemas \
         listed in the 'anyOf' keyword\n"
    );
}

#[test]
fn validate_with_fancy_regex() {
    let wrk = Workdir::new("validate_with_fancy_regex").flexible(true);

    // Create test data with passwords that need to meet specific criteria
    wrk.create(
        "data.csv",
        vec![
            svec!["username", "password"],
            svec!["user1", "Password123!"], // Valid: has uppercase, lowercase, digit, special char
            svec!["user2", "password123"],  // Invalid: no uppercase, no special char
            svec!["user3", "PASSWORD123!"], // Invalid: no lowercase
            svec!["user4", "Password!"],    // Invalid: no digit
            svec!["user5", "Pass123"],      // Invalid: no special char
        ],
    );

    // Create schema with a regex pattern that requires fancy regex support
    // This regex uses look-ahead assertions (?=...) to ensure password contains:
    // - at least one uppercase letter
    // - at least one lowercase letter
    // - at least one digit
    // - at least one special character
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "username": { "type": "string" },
                "password": { 
                    "type": "string",
                    "pattern": "^(?=.*[A-Z])(?=.*[a-z])(?=.*\\d)(?=.*[!@#$%^&*()_+\\-=\\[\\]{};':\"\\\\|,.<>\\/?]).{8,}$"
                }
            }
        }"#,
    );

    // Run validate command WITHOUT fancy-regex flag (should fail)
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");

    // This should fail because the regex pattern uses look-ahead assertions
    // which are not supported by the default regex engine
    wrk.assert_err(&mut cmd);

    // Run validate command WITH fancy-regex flag (should work)
    let mut cmd_fancy = wrk.command("validate");
    cmd_fancy
        .arg("data.csv")
        .arg("schema.json")
        .arg("--fancy-regex");
    // we still get an error here as the test data is invalid,
    // not because of the regex engine
    let got = wrk.stderr_on_error(&mut cmd_fancy);
    assert_eq!(got, "4 out of 5 records invalid.\n");

    // Check validation-errors.tsv - should show 4 invalid passwords
    let validation_errors: String = wrk.from_str(&wrk.path("data.csv.validation-errors.tsv"));

    // The error messages should indicate pattern validation failures
    assert!(validation_errors.contains("password"));
    // Check for the specific error message format used by jsonschema
    assert!(validation_errors.contains("does not match"));

    // Check valid records - should only contain the valid password
    let valid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.valid");
    let expected_valid = vec![svec!["user1", "Password123!"]];
    assert_eq!(valid_records, expected_valid);

    // Check invalid records - should contain the 4 invalid passwords
    let invalid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.invalid");
    let expected_invalid = vec![
        svec!["user2", "password123"],
        svec!["user3", "PASSWORD123!"],
        svec!["user4", "Password!"],
        svec!["user5", "Pass123"],
    ];
    assert_eq!(invalid_records, expected_invalid);
}

#[test]
fn validate_schema_subcommand_valid_schema() {
    let wrk = Workdir::new("validate_schema_subcommand_valid_schema").flexible(true);

    // Create a valid JSON Schema
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "name": { "type": "string" },
                "email": { 
                    "type": "string",
                    "format": "email"
                },
                "age": { 
                    "type": "integer",
                    "minimum": 0,
                    "maximum": 150
                }
            },
            "required": ["id", "name"]
        }"#,
    );

    // Run validate schema command
    let mut cmd = wrk.command("validate");
    cmd.arg("schema").arg("schema.json");

    let got: String = wrk.stderr_on_success(&mut cmd);
    let expected = "Valid JSON Schema.\n";
    assert_eq!(got, expected);
}

#[test]
fn validate_schema_subcommand_invalid_schema() {
    let wrk = Workdir::new("validate_schema_subcommand_invalid_schema").flexible(true);

    // Create an invalid JSON Schema (invalid type)
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "invalid_type" },
                "name": { "type": "string" }
            }
        }"#,
    );

    // Run validate schema command
    let mut cmd = wrk.command("validate");
    cmd.arg("schema").arg("schema.json");

    let got: String = wrk.stderr_on_error(&mut cmd);
    let expected = "JSON Schema Meta-Reference Error: \"invalid_type\" is not valid under any of \
                    the schemas listed in the 'anyOf' keyword\n";
    assert_eq!(got, expected);
}

#[test]
fn validate_schema_subcommand_invalid_draft() {
    let wrk = Workdir::new("validate_schema_subcommand_invalid_draft").flexible(true);

    // Create a schema with invalid draft version
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-25/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" }
            }
        }"#,
    );

    // Run validate schema command
    let mut cmd = wrk.command("validate");
    cmd.arg("schema").arg("schema.json");

    let got: String = wrk.stderr_on_error(&mut cmd);
    // reqwest >=0.13.4 appends " for url (<url>)" to body-decoding errors; match the
    // stable prefix only so we don't re-couple to reqwest's exact wording.
    let expected_prefix =
        "JSON Schema Meta-Reference Error: Resource \
         'https://json-schema.org/draft/2020-25/schema' is not present in a registry and \
         retrieving it failed: error decoding response body";
    assert!(
        got.starts_with(expected_prefix),
        "stderr did not start with expected prefix.\n  expected prefix: {expected_prefix:?}\n  \
         got: {got:?}"
    );
}

#[test]
fn validate_schema_subcommand_no_schema_file() {
    let wrk = Workdir::new("validate_schema_subcommand_no_schema_file").flexible(true);

    // Run validate schema command without providing a schema file
    let mut cmd = wrk.command("validate");
    cmd.arg("schema");

    let got: String = wrk.stderr_on_error(&mut cmd);
    let expected = "No JSON Schema file supplied.\n";
    assert_eq!(got, expected);
}

#[test]
fn validate_schema_subcommand_with_no_format_validation() {
    let wrk = Workdir::new("validate_schema_subcommand_with_no_format_validation").flexible(true);

    // Create a schema with format validation
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "email": { 
                    "type": "string",
                    "format": "email"
                },
                "uri": { 
                    "type": "string",
                    "format": "uri"
                },
                "currency": { 
                    "type": "string",
                    "format": "currency"
                }
            }
        }"#,
    );

    // Run validate schema command with --no-format-validation
    let mut cmd = wrk.command("validate");
    cmd.arg("schema")
        .arg("--no-format-validation")
        .arg("schema.json");

    let got: String = wrk.stderr_on_success(&mut cmd);
    let expected = "Valid JSON Schema.\n";
    assert_eq!(got, expected);
}

// Note: --quiet flag test removed due to command parsing issues

#[test]
fn validate_with_no_format_validation_success() {
    let wrk = Workdir::new("validate_with_no_format_validation_success").flexible(true);

    // Create test data with invalid format values that would normally fail validation
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "name", "email", "website", "currency"],
            svec!["1", "John Doe", "not-an-email", "not-a-url", "not-currency"],
            svec![
                "2",
                "Jane Smith",
                "also-not-email",
                "also-not-url",
                "also-not-currency"
            ],
        ],
    );

    // Create schema with format validation
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "name": { "type": "string" },
                "email": { 
                    "type": "string",
                    "format": "email"
                },
                "website": { 
                    "type": "string",
                    "format": "uri"
                },
                "currency": { 
                    "type": "string",
                    "format": "currency"
                }
            }
        }"#,
    );

    // Run validation WITH format validation (should fail)
    let mut cmd_with_format = wrk.command("validate");
    cmd_with_format.arg("data.csv").arg("schema.json");
    wrk.assert_err(&mut cmd_with_format);

    // Check that format validation errors are present
    let validation_errors = wrk
        .read_to_string("data.csv.validation-errors.tsv")
        .unwrap();
    assert!(validation_errors.contains("is not a \"email\""));
    assert!(validation_errors.contains("is not a \"uri\""));
    assert!(validation_errors.contains("is not a \"currency\""));

    // Clean up output files for next test
    let _ = std::fs::remove_file(wrk.path("data.csv.valid"));
    let _ = std::fs::remove_file(wrk.path("data.csv.invalid"));
    let _ = std::fs::remove_file(wrk.path("data.csv.validation-errors.tsv"));

    // Run validation WITHOUT format validation (should succeed)
    let mut cmd_no_format = wrk.command("validate");
    cmd_no_format
        .arg("--no-format-validation")
        .arg("data.csv")
        .arg("schema.json");

    let got: String = wrk.stderr_on_success(&mut cmd_no_format);
    let expected = "All 2 records valid.\n";
    assert_eq!(got, expected);

    // Should not create any error files since all records are valid
    // when format validation is disabled
    assert!(!wrk.path("data.csv.invalid").exists());
    assert!(!wrk.path("data.csv.validation-errors.tsv").exists());
}

#[test]
fn validate_with_no_format_validation_mixed_errors() {
    let wrk = Workdir::new("validate_with_no_format_validation_mixed_errors").flexible(true);

    // Create test data with both format errors and structural errors
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "name", "email", "age"],
            svec!["1", "John Doe", "not-an-email", "25"], // Format error only
            svec!["2", "Jane Smith", "jane@example.com", "not-a-number"], // Type error
            svec!["3", "Bob Wilson", "bob@example.com", "30"], // Valid
        ],
    );

    // Create schema with both format and type validation
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "name": { "type": "string" },
                "email": { 
                    "type": "string",
                    "format": "email"
                },
                "age": { 
                    "type": "integer",
                    "minimum": 0,
                    "maximum": 150
                }
            }
        }"#,
    );

    // Run validation WITH format validation
    let mut cmd_with_format = wrk.command("validate");
    cmd_with_format.arg("data.csv").arg("schema.json");
    wrk.assert_err(&mut cmd_with_format);

    // Should have both format and type errors
    let validation_errors = wrk
        .read_to_string("data.csv.validation-errors.tsv")
        .unwrap();
    assert!(validation_errors.contains("is not a \"email\"")); // Format error
    // Type error. Reported by the schema against the `age` field rather than as a
    // whole-record cast failure: validation reads the record in place, so a cell that
    // does not parse as its declared type is simply not of that type.
    assert!(validation_errors.contains(r#""not-a-number" is not of type "integer""#));

    // Clean up output files for next test
    let _ = std::fs::remove_file(wrk.path("data.csv.valid"));
    let _ = std::fs::remove_file(wrk.path("data.csv.invalid"));
    let _ = std::fs::remove_file(wrk.path("data.csv.validation-errors.tsv"));

    // Run validation WITHOUT format validation
    let mut cmd_no_format = wrk.command("validate");
    cmd_no_format
        .arg("--no-format-validation")
        .arg("data.csv")
        .arg("schema.json");
    wrk.assert_err(&mut cmd_no_format);

    // Should only have type errors, no format errors
    let validation_errors_no_format = wrk
        .read_to_string("data.csv.validation-errors.tsv")
        .unwrap();
    assert!(!validation_errors_no_format.contains("is not a \"email\"")); // No format error
    // Still has the type error, now attributed to the `age` field.
    assert!(validation_errors_no_format.contains(r#""not-a-number" is not of type "integer""#));

    // Check valid records - should include the record with only format errors
    let valid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.valid");
    let expected_valid = vec![
        svec!["1", "John Doe", "not-an-email", "25"], // Now valid (format ignored)
        svec!["3", "Bob Wilson", "bob@example.com", "30"], // Still valid
    ];
    assert_eq!(valid_records, expected_valid);

    // Check invalid records - should only include the record with type errors
    let invalid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.invalid");
    let expected_invalid = vec![svec!["2", "Jane Smith", "jane@example.com", "not-a-number"]];
    assert_eq!(invalid_records, expected_invalid);
}

#[test]
fn validate_schema_subcommand_with_invalid_format_validation() {
    let wrk =
        Workdir::new("validate_schema_subcommand_with_invalid_format_validation").flexible(true);

    // Create a schema with invalid format validation that would normally fail
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "email": { 
                    "type": "string",
                    "format": "invalid_format"
                }
            }
        }"#,
    );

    // Run validate schema command WITHOUT --no-format-validation (should fail)
    let mut cmd_with_format = wrk.command("validate");
    cmd_with_format.arg("schema").arg("schema.json");

    wrk.assert_err(&mut cmd_with_format);

    // Run validate schema command WITH --no-format-validation (should succeed)
    let mut cmd_no_format = wrk.command("validate");
    cmd_no_format
        .arg("schema")
        .arg("--no-format-validation")
        .arg("schema.json");

    let got: String = wrk.stderr_on_success(&mut cmd_no_format);
    let expected = "Valid JSON Schema.\n";
    assert_eq!(got, expected);
}

#[test]
fn validate_schema_subcommand_with_url_schema() {
    let wrk = Workdir::new("validate_schema_subcommand_with_url_schema").flexible(true);

    // Test with a remote schema URL
    let mut cmd = wrk.command("validate");
    cmd.arg("schema")
        .arg("https://raw.githubusercontent.com/dathere/qsv/master/resources/test/public-toilets-schema.json");

    let got: String = wrk.stderr_on_success(&mut cmd);
    // the pattern of ExtractDate has an empty alternative
    let expected = "These rules accept every value, so they check nothing: \
                    \"/properties/ExtractDate/pattern\".\nValid JSON Schema.\n";
    assert_eq!(got, expected);
}

#[test]
fn validate_schema_subcommand_with_invalid_url_schema() {
    let wrk = Workdir::new("validate_schema_subcommand_with_invalid_url_schema").flexible(true);

    // Test with an invalid remote schema URL
    let mut cmd = wrk.command("validate");
    cmd.arg("schema")
        .arg("https://raw.githubusercontent.com/dathere/qsv/master/nonexistent-schema.json");

    let got: String = wrk.stderr_on_error(&mut cmd);
    assert!(
        got.contains("Cannot compile JSONschema")
            || got.contains("io error")
            || got.contains("timeout")
            || got.contains("JSON error")
            || got.contains("HTTP error")
    );
}

#[test]
fn validate_with_no_format_validation_and_dynamic_enum() {
    let wrk = Workdir::new("validate_with_no_format_validation_and_dynamic_enum").flexible(true);

    // Create lookup file
    wrk.create(
        "lookup.csv",
        vec![
            svec!["code", "name"],
            svec!["A1", "Apple"],
            svec!["B2", "Banana"],
        ],
    );

    // Create test data
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "product", "email"],
            svec!["1", "Apple", "not-an-email"], // Valid product, invalid email format
            svec!["2", "Orange", "valid@email.com"], // Invalid product, valid email format
        ],
    );

    // Create schema with both dynamicEnum and format validation
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "product": { 
                    "type": "string",
                    "dynamicEnum": "lookup.csv|name"
                },
                "email": { 
                    "type": "string",
                    "format": "email"
                }
            }
        }"#,
    );

    // Run validation WITH format validation
    let mut cmd_with_format = wrk.command("validate");
    cmd_with_format.arg("data.csv").arg("schema.json");
    wrk.assert_err(&mut cmd_with_format);

    // Should have both dynamicEnum and format errors
    let validation_errors = wrk
        .read_to_string("data.csv.validation-errors.tsv")
        .unwrap();
    assert!(validation_errors.contains("is not a valid dynamicEnum value")); // dynamicEnum error
    assert!(validation_errors.contains("is not a \"email\"")); // Format error

    // Clean up output files for next test
    let _ = std::fs::remove_file(wrk.path("data.csv.valid"));
    let _ = std::fs::remove_file(wrk.path("data.csv.invalid"));
    let _ = std::fs::remove_file(wrk.path("data.csv.validation-errors.tsv"));

    // Run validation WITHOUT format validation
    let mut cmd_no_format = wrk.command("validate");
    cmd_no_format
        .arg("--no-format-validation")
        .arg("data.csv")
        .arg("schema.json");
    wrk.assert_err(&mut cmd_no_format);

    // Should only have dynamicEnum errors, no format errors
    let validation_errors_no_format = wrk
        .read_to_string("data.csv.validation-errors.tsv")
        .unwrap();
    assert!(validation_errors_no_format.contains("is not a valid dynamicEnum value")); // Still has dynamicEnum error
    assert!(!validation_errors_no_format.contains("is not a \"email\"")); // No format error

    // Check valid records - should include the record with only format errors
    let valid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.valid");
    let expected_valid = vec![svec!["1", "Apple", "not-an-email"]]; // Now valid (format ignored)
    assert_eq!(valid_records, expected_valid);

    // Check invalid records - should only include the record with dynamicEnum errors
    let invalid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.invalid");
    let expected_invalid = vec![svec!["2", "Orange", "valid@email.com"]];
    assert_eq!(invalid_records, expected_invalid);
}

#[test]
fn validate_multiple_files_rfc4180() {
    let wrk = Workdir::new("validate_multiple_files_rfc4180").flexible(true);

    // Create multiple test CSV files
    wrk.create(
        "file1.csv",
        vec![
            svec!["id", "name", "age"],
            svec!["1", "John", "25"],
            svec!["2", "Jane", "30"],
        ],
    );

    wrk.create(
        "file2.csv",
        vec![
            svec!["product", "price", "stock"],
            svec!["Laptop", "999.99", "50"],
            svec!["Phone", "699.99", "100"],
        ],
    );

    wrk.create(
        "file3.csv",
        vec![
            svec!["city", "country", "population"],
            svec!["New York", "USA", "8000000"],
            svec!["London", "UK", "9000000"],
        ],
    );

    // Test validating multiple files
    let mut cmd = wrk.command("validate");
    cmd.arg("file1.csv").arg("file2.csv").arg("file3.csv");

    let got: String = wrk.stderr_on_success(&mut cmd);

    // The Extended Input Support should work and show a summary
    assert!(got.contains("✅ All 3 files are valid."));
}

#[test]
fn validate_multiple_files_with_invalid() {
    let wrk = Workdir::new("validate_multiple_files_with_invalid").flexible(true);

    // Create one valid file
    wrk.create(
        "valid.csv",
        vec![svec!["id", "name"], svec!["1", "John"], svec!["2", "Jane"]],
    );

    // Create one invalid file (unequal field count)
    wrk.create(
        "invalid.csv",
        vec![
            svec!["id", "name", "age"],
            svec!["1", "John", "25"],
            svec!["2", "Jane"], // Missing age field
        ],
    );

    // Test validating multiple files with one invalid
    let mut cmd = wrk.command("validate");
    cmd.arg("valid.csv").arg("invalid.csv");

    let got: String = wrk.stderr_on_error(&mut cmd);

    // The output should contain error information and summary
    assert!(got.contains("❌ 1 out of 2 files are invalid."));
}

#[test]
fn validate_directory() {
    let wrk = Workdir::new("validate_directory").flexible(true);

    // Create a subdirectory with CSV files
    let _ = wrk.create_subdir("data");

    // Create files in the subdirectory
    wrk.create(
        "data/file1.csv",
        vec![svec!["id", "name"], svec!["1", "John"], svec!["2", "Jane"]],
    );

    wrk.create(
        "data/file2.csv",
        vec![
            svec!["product", "price"],
            svec!["Laptop", "999.99"],
            svec!["Phone", "699.99"],
        ],
    );

    // Test validating a directory
    let mut cmd = wrk.command("validate");
    cmd.arg("data");

    let got: String = wrk.stderr_on_success(&mut cmd);
    // The Extended Input Support should work for directories
    assert!(got.contains("✅ All 2 files are valid."));
}

#[test]
fn validate_infile_list() {
    let wrk = Workdir::new("validate_infile_list").flexible(true);

    // Create individual CSV files
    wrk.create(
        "file1.csv",
        vec![svec!["id", "name"], svec!["1", "John"], svec!["2", "Jane"]],
    );

    wrk.create(
        "file2.csv",
        vec![
            svec!["product", "price"],
            svec!["Laptop", "999.99"],
            svec!["Phone", "699.99"],
        ],
    );

    // Create an infile-list file
    wrk.create(
        "filelist.infile-list",
        vec![svec!["file1.csv"], svec!["file2.csv"]],
    );

    // Test validating using infile-list
    let mut cmd = wrk.command("validate");
    cmd.arg("filelist.infile-list");

    let got: String = wrk.stderr_on_success(&mut cmd);
    assert!(got.contains("✅ All 2 files are valid."));
}

#[test]
fn validate_multiple_files_json_output() {
    let wrk = Workdir::new("validate_multiple_files_json_output").flexible(true);

    // Create multiple test CSV files
    wrk.create(
        "file1.csv",
        vec![svec!["id", "name"], svec!["1", "John"], svec!["2", "Jane"]],
    );

    wrk.create(
        "file2.csv",
        vec![
            svec!["product", "price"],
            svec!["Laptop", "999.99"],
            svec!["Phone", "699.99"],
        ],
    );

    // Test validating multiple files with JSON output
    let mut cmd = wrk.command("validate");
    cmd.arg("--json").arg("file1.csv").arg("file2.csv");

    let (stdout_str, got): (String, String) = wrk.stdout_and_stderr_on_success(&mut cmd);
    assert!(got.contains("✅ All 2 files are valid."));

    // Check that JSON output is produced for each file
    assert!(stdout_str.contains("\"delimiter_char\":\",\""));
    assert!(stdout_str.contains("\"num_records\":2"));
}

#[test]
fn validate_multiple_files_pretty_json_output() {
    let wrk = Workdir::new("validate_multiple_files_pretty_json_output").flexible(true);

    // Create multiple test CSV files
    wrk.create(
        "file1.csv",
        vec![svec!["id", "name"], svec!["1", "John"], svec!["2", "Jane"]],
    );

    wrk.create(
        "file2.csv",
        vec![
            svec!["product", "price"],
            svec!["Laptop", "999.99"],
            svec!["Phone", "699.99"],
        ],
    );

    // Test validating multiple files with pretty JSON output
    let mut cmd = wrk.command("validate");
    cmd.arg("--pretty-json").arg("file1.csv").arg("file2.csv");

    let (stdout_str, got): (String, String) = wrk.stdout_and_stderr_on_success(&mut cmd);
    assert!(got.contains("✅ All 2 files are valid."));

    // Check that pretty JSON output is produced for each file
    assert!(stdout_str.contains("{\n  \"delimiter_char\": \",\""));
    assert!(stdout_str.contains("\"num_records\": 2"));
}

#[test]
fn validate_multiple_files_quiet_mode() {
    let wrk = Workdir::new("validate_multiple_files_quiet_mode").flexible(true);

    // Create multiple test CSV files
    wrk.create(
        "file1.csv",
        vec![svec!["id", "name"], svec!["1", "John"], svec!["2", "Jane"]],
    );

    wrk.create(
        "file2.csv",
        vec![
            svec!["product", "price"],
            svec!["Laptop", "999.99"],
            svec!["Phone", "699.99"],
        ],
    );

    // Test validating multiple files in quiet mode
    let mut cmd = wrk.command("validate");
    cmd.arg("--quiet").arg("file1.csv").arg("file2.csv");

    // In quiet mode, there should be no output to stderr. `output_stderr` used to
    // substitute the literal "No error" for empty stderr on a successful run, so the
    // assertion had to accept it; `stderr_on_success` returns stderr verbatim.
    let got: String = wrk.stderr_on_success(&mut cmd);
    assert!(
        got.is_empty(),
        "expected no stderr in quiet mode, got: {got:?}"
    );
}

#[test]
fn validate_multiple_files_with_mixed_delimiters() {
    let wrk = Workdir::new("validate_multiple_files_with_mixed_delimiters").flexible(true);

    // Create CSV file with comma delimiter
    wrk.create(
        "comma.csv",
        vec![
            svec!["id", "name", "age"],
            svec!["1", "John", "25"],
            svec!["2", "Jane", "30"],
        ],
    );

    // Create TSV file with tab delimiter
    wrk.create(
        "tab.tsv",
        vec![
            svec!["id\tname\tage"],
            svec!["1\tJohn\t25"],
            svec!["2\tJane\t30"],
        ],
    );

    // Test validating multiple files with different delimiters
    let mut cmd = wrk.command("validate");
    cmd.arg("comma.csv").arg("tab.tsv");

    let got: String = wrk.stderr_on_success(&mut cmd);
    assert!(got.contains("✅ All 2 files are valid."));
}

#[test]
fn validate_multiple_files_no_headers() {
    let wrk = Workdir::new("validate_multiple_files_no_headers").flexible(true);

    // Create files without headers
    wrk.create(
        "file1.csv",
        vec![svec!["1", "John", "25"], svec!["2", "Jane", "30"]],
    );

    wrk.create(
        "file2.csv",
        vec![
            svec!["Laptop", "999.99", "50"],
            svec!["Phone", "699.99", "100"],
        ],
    );

    // Test validating multiple files without headers
    let mut cmd = wrk.command("validate");
    cmd.arg("--no-headers").arg("file1.csv").arg("file2.csv");

    let got: String = wrk.stderr_on_success(&mut cmd);
    assert!(got.contains("✅ All 2 files are valid."));
}

#[test]
fn validate_single_file_backward_compatibility() {
    let wrk = Workdir::new("validate_single_file_backward_compatibility").flexible(true);

    // Create a single CSV file
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "name", "age"],
            svec!["1", "John", "25"],
            svec!["2", "Jane", "30"],
        ],
    );

    // Test that single file validation still works exactly as before
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv");

    let (got_stdout, got_stderr): (String, String) = wrk.stdout_and_stderr_on_success(&mut cmd);

    let expected = "Valid: 3 Columns: (\"id\", \"name\", \"age\"); Records: 2; Delimiter: ,";
    // The output might be on stdout instead of stderr. `output_stderr` used to
    // return the literal "No error" sentinel for the empty-stderr case this
    // branch is testing for.
    if got_stderr.is_empty() {
        assert_eq!(got_stdout.trim(), expected);
    } else {
        assert_eq!(got_stderr, expected);
    }
}

#[test]
fn validate_single_file_error_backward_compatibility() {
    let wrk = Workdir::new("validate_single_file_error_backward_compatibility").flexible(true);

    // Create a single CSV file with invalid data
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "name", "age"],
            svec!["1", "John", "25"],
            svec!["2", "Jane"], // Missing age field
        ],
    );

    // Test that single file error handling still works exactly as before
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv");

    let got: String = wrk.stderr_on_error(&mut cmd);
    // The exact byte position may vary, so we check for key components
    assert!(got.contains("Validation error: CSV error: record 2 (line: 3, byte:"));
    assert!(got.contains("found record with 2 fields, but the previous record has 3 fields."));
    assert!(got.contains("Use `qsv fixlengths` to fix record length issues."));
}

#[test]
fn validate_json_schema_still_single_file() {
    let wrk = Workdir::new("validate_json_schema_still_single_file").flexible(true);

    // Create a JSON schema
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "name": { "type": "string" },
                "age": { "type": "integer" }
            }
        }"#,
    );

    // Create a CSV file
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "name", "age"],
            svec!["1", "John", "25"],
            svec!["2", "Jane", "30"],
        ],
    );

    // Test that JSON Schema validation still works with single file
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");

    let got: String = wrk.stderr_on_success(&mut cmd);
    let expected = "All 2 records valid.\n";
    assert_eq!(got, expected);
}

#[test]
fn validate_json_schema_rejects_multiple_files() {
    let wrk = Workdir::new("validate_json_schema_rejects_multiple_files").flexible(true);

    // Create a JSON schema
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "name": { "type": "string" }
            }
        }"#,
    );

    // Create multiple CSV files
    wrk.create("file1.csv", vec![svec!["id", "name"], svec!["1", "John"]]);

    wrk.create("file2.csv", vec![svec!["id", "name"], svec!["2", "Jane"]]);

    // Test that JSON Schema validation rejects multiple files
    let mut cmd = wrk.command("validate");
    cmd.arg("file1.csv").arg("file2.csv").arg("schema.json");

    let got: String = wrk.stderr_on_error(&mut cmd);
    let expected = "JSON Schema validation only supports a single input file. Use RFC 4180 \
                    validation mode for multiple files.\n";
    assert_eq!(got, expected);
}

#[test]
fn validate_with_email_format_strict_default() {
    let wrk = Workdir::new("validate_with_email_format_strict_default").flexible(true);

    // Create test data with valid and invalid email addresses
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "name", "email"],
            svec!["1", "John Doe", "user@example.com"], // Valid email
            svec!["2", "Jane Smith", "admin@company.co.uk"], // Valid email
            svec!["3", "Bob Wilson", "not-an-email"],   // Invalid email
            // Technically valid email if "domain" is a local host
            svec!["4", "Alice Brown", "missing@domain"],
            svec!["5", "Charlie Davis", "@nodomain.com"], // Invalid email
            // Display text (invalid by default)
            svec!["6", "David Evans", "David Evans <devans@example.com>"],
            svec!["7", "Eve Green", "eve@[127.0.0.1]"], // Domain literal (invalid by default)
            svec!["8", "Frank Hall", "frank@sub.example.local"], // Valid email
        ],
    );

    // Create schema with email format constraint
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "name": { "type": "string" },
                "email": { 
                    "type": "string",
                    "format": "email"
                }
            }
        }"#,
    );

    // Run validation WITH format validation (default - strict format validation)
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");
    wrk.assert_err(&mut cmd);

    // Check that format validation errors are present
    let validation_errors = wrk
        .read_to_string("data.csv.validation-errors.tsv")
        .unwrap();
    assert!(validation_errors.contains("is not a \"email\""));

    // Check valid records - should contain only valid emails
    let valid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.valid");
    let expected_valid = vec![
        svec!["1", "John Doe", "user@example.com"],
        svec!["2", "Jane Smith", "admin@company.co.uk"],
        svec!["4", "Alice Brown", "missing@domain"],
        svec!["8", "Frank Hall", "frank@sub.example.local"],
    ];
    assert_eq!(valid_records, expected_valid);

    // Check invalid records - should contain invalid emails
    let invalid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.invalid");
    let expected_invalid = vec![
        svec!["3", "Bob Wilson", "not-an-email"],
        svec!["5", "Charlie Davis", "@nodomain.com"],
        svec!["6", "David Evans", "David Evans <devans@example.com>"],
        svec!["7", "Eve Green", "eve@[127.0.0.1]"],
    ];
    assert_eq!(invalid_records, expected_invalid);
}

#[test]
fn validate_with_email_format_strict_email_options() {
    let wrk = Workdir::new("validate_with_email_format_strict_email_options").flexible(true);

    // Create test data with valid and invalid email addresses
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "name", "email"],
            svec!["1", "John Doe", "user@example.com"],
            svec!["2", "Jane Smith", "admin@company.co.uk"],
            svec!["3", "Bob Wilson", "not-an-email"],
            svec!["4", "Alice Brown", "missing@domain"],
            svec!["5", "Charlie Davis", "@nodomain.com"],
            svec!["6", "David Evans", "David Evans <devans@example.com>"],
            svec!["7", "Eve Green", "eve@[127.0.0.1]"],
            svec!["8", "Frank Hall", "frank@sub.example.local"],
            svec![
                "9",
                "George Hall",
                "Georgy Dark <george@thedark.website.net>"
            ],
        ],
    );

    // Create schema with email format constraint
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "name": { "type": "string" },
                "email": { 
                    "type": "string",
                    "format": "email"
                }
            }
        }"#,
    );

    // Run validation WITH email options
    let mut cmd = wrk.command("validate");
    cmd.arg("--email-display-text")
        .arg("--email-required-tld")
        .arg("--email-domain-literal")
        .arg("data.csv")
        .arg("schema.json");
    wrk.assert_err(&mut cmd);

    // Check that format validation errors are present
    let validation_errors = wrk
        .read_to_string("data.csv.validation-errors.tsv")
        .unwrap();
    assert!(validation_errors.contains("is not a \"email\""));

    // Check valid records - should contain only valid emails
    let valid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.valid");
    let expected_valid = vec![
        svec!["1", "John Doe", "user@example.com"],
        svec!["2", "Jane Smith", "admin@company.co.uk"],
        svec!["6", "David Evans", "David Evans <devans@example.com>"],
        svec!["7", "Eve Green", "eve@[127.0.0.1]"],
        svec!["8", "Frank Hall", "frank@sub.example.local"],
        svec![
            "9",
            "George Hall",
            "Georgy Dark <george@thedark.website.net>"
        ],
    ];
    assert_eq!(valid_records, expected_valid);

    // Check invalid records - should contain invalid emails
    let invalid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.invalid");
    let expected_invalid = vec![
        svec!["3", "Bob Wilson", "not-an-email"],
        svec!["4", "Alice Brown", "missing@domain"],
        svec!["5", "Charlie Davis", "@nodomain.com"],
    ];
    assert_eq!(invalid_records, expected_invalid);

    // Run validation WITH email options and minimum subdomains
    let mut cmd = wrk.command("validate");
    cmd.arg("--email-display-text")
        .arg("--email-required-tld")
        .args(["--email-min-subdomains", "3"])
        .arg("data.csv")
        .arg("schema.json");
    wrk.assert_err(&mut cmd);

    // Check that format validation errors are present
    let validation_errors = wrk
        .read_to_string("data.csv.validation-errors.tsv")
        .unwrap();
    assert!(validation_errors.contains("is not a \"email\""));

    // Check valid records - should contain only valid emails
    let valid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.valid");
    let expected_valid = vec![
        svec!["2", "Jane Smith", "admin@company.co.uk"],
        svec!["8", "Frank Hall", "frank@sub.example.local"],
        svec![
            "9",
            "George Hall",
            "Georgy Dark <george@thedark.website.net>"
        ],
    ];
    assert_eq!(valid_records, expected_valid);

    // Check invalid records - should contain invalid emails
    let invalid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.invalid");
    let expected_invalid = vec![
        svec!["1", "John Doe", "user@example.com"],
        svec!["3", "Bob Wilson", "not-an-email"],
        svec!["4", "Alice Brown", "missing@domain"],
        svec!["5", "Charlie Davis", "@nodomain.com"],
        svec!["6", "David Evans", "David Evans <devans@example.com>"],
        svec!["7", "Eve Green", "eve@[127.0.0.1]"],
    ];
    assert_eq!(invalid_records, expected_invalid);
}

#[test]
fn validate_with_hostname_format_strict() {
    let wrk = Workdir::new("validate_with_hostname_format_strict").flexible(true);

    // Create test data with valid and invalid hostnames
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "name", "hostname"],
            svec!["1", "Server 1", "example.com"], // Valid hostname
            svec!["2", "Server 2", "subdomain.example.com"], // Valid hostname
            svec!["3", "Server 3", "host-name.co.uk"], // Valid hostname
            svec!["4", "Server 4", "not a hostname"], // Invalid hostname
            svec!["5", "Server 5", "host name with spaces"], // Invalid hostname
            svec!["6", "Server 6", "invalid..hostname"], // Invalid hostname
        ],
    );

    // Create schema with hostname format constraint
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "name": { "type": "string" },
                "hostname": { 
                    "type": "string",
                    "format": "hostname"
                }
            }
        }"#,
    );

    // Run validation WITH format validation (default - strict format validation)
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");
    wrk.assert_err(&mut cmd);

    // Check that format validation errors are present
    let validation_errors = wrk
        .read_to_string("data.csv.validation-errors.tsv")
        .unwrap();
    assert!(validation_errors.contains("is not a \"hostname\""));

    // Check valid records - should contain only valid hostnames
    let valid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.valid");
    let expected_valid = vec![
        svec!["1", "Server 1", "example.com"],
        svec!["2", "Server 2", "subdomain.example.com"],
        svec!["3", "Server 3", "host-name.co.uk"],
    ];
    assert_eq!(valid_records, expected_valid);

    // Check invalid records - should contain invalid hostnames
    let invalid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.invalid");
    let expected_invalid = vec![
        svec!["4", "Server 4", "not a hostname"],
        svec!["5", "Server 5", "host name with spaces"],
        svec!["6", "Server 6", "invalid..hostname"],
    ];
    assert_eq!(invalid_records, expected_invalid);
}

#[test]
fn validate_with_ipv4_format_strict() {
    let wrk = Workdir::new("validate_with_ipv4_format_strict").flexible(true);

    // Create test data with valid and invalid IPv4 addresses
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "name", "ip_address"],
            svec!["1", "Server 1", "192.168.1.1"], // Valid IPv4
            svec!["2", "Server 2", "10.0.0.1"],    // Valid IPv4
            svec!["3", "Server 3", "8.8.8.8"],     // Valid IPv4
            svec!["4", "Server 4", "999.999.999.999"], // Invalid IPv4
            svec!["5", "Server 5", "192.168.1"],   // Invalid IPv4
            svec!["6", "Server 6", "not.an.ip.address"], // Invalid IPv4
        ],
    );

    // Create schema with ipv4 format constraint
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "name": { "type": "string" },
                "ip_address": { 
                    "type": "string",
                    "format": "ipv4"
                }
            }
        }"#,
    );

    // Run validation WITH format validation (default - strict format validation)
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");
    wrk.assert_err(&mut cmd);

    // Check that format validation errors are present
    let validation_errors = wrk
        .read_to_string("data.csv.validation-errors.tsv")
        .unwrap();
    assert!(validation_errors.contains("is not a \"ipv4\""));

    // Check valid records - should contain only valid IPv4 addresses
    let valid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.valid");
    let expected_valid = vec![
        svec!["1", "Server 1", "192.168.1.1"],
        svec!["2", "Server 2", "10.0.0.1"],
        svec!["3", "Server 3", "8.8.8.8"],
    ];
    assert_eq!(valid_records, expected_valid);

    // Check invalid records - should contain invalid IPv4 addresses
    let invalid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.invalid");
    let expected_invalid = vec![
        svec!["4", "Server 4", "999.999.999.999"],
        svec!["5", "Server 5", "192.168.1"],
        svec!["6", "Server 6", "not.an.ip.address"],
    ];
    assert_eq!(invalid_records, expected_invalid);
}

// jsonschema 0.61 rejects `+ , - . /` where RFC 3339 requires a digit (jsonschema#1829);
// 0.60 accepted rows 4-8.
#[test]
fn validate_date_time_formats_reject_non_digits() {
    let wrk = Workdir::new("validate_date_time_formats_reject_non_digits").flexible(true);

    wrk.create(
        "data.csv",
        vec![
            svec!["id", "ts", "d", "t"],
            svec!["1", "2026-11-06T10:00:00Z", "2026-11-06", "10:00:00Z"],
            svec![
                "2",
                "2026-11-06T10:00:00+01:30",
                "2026-01-31",
                "23:59:59+01:30"
            ],
            svec!["3", "2026-11-06T10:00:00.5Z", "2024-02-29", "10:00:00.5Z"],
            svec!["4", "-----11-06T10:00:00Z", "2026-11-06", "10:00:00Z"],
            svec!["5", "2026-11-0/T10:00:00Z", "2026-11-06", "10:00:00Z"],
            svec!["6", "2026-11-06T10:00:00+01:3.", "2026-11-06", "10:00:00Z"],
            svec!["7", "2026-11-06T10:00:00Z", "2026-11-0+", "10:00:00Z"],
            svec!["8", "2026-11-06T10:00:00Z", "2026-11-06", "10:00:0/Z"],
        ],
    );

    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "ts": { "type": "string", "format": "date-time" },
                "d": { "type": "string", "format": "date" },
                "t": { "type": "string", "format": "time" }
            }
        }"#,
    );

    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");
    wrk.assert_err(&mut cmd);

    let validation_errors = wrk
        .read_to_string("data.csv.validation-errors.tsv")
        .unwrap();
    assert!(validation_errors.contains("is not a \"date-time\""));
    assert!(validation_errors.contains("is not a \"date\""));
    assert!(validation_errors.contains("is not a \"time\""));

    let valid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.valid");
    let valid_ids: Vec<&str> = valid_records.iter().map(|r| r[0].as_str()).collect();
    assert_eq!(valid_ids, vec!["1", "2", "3"]);

    let invalid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.invalid");
    let invalid_ids: Vec<&str> = invalid_records.iter().map(|r| r[0].as_str()).collect();
    assert_eq!(invalid_ids, vec!["4", "5", "6", "7", "8"]);
}

#[test]
fn validate_with_ipv6_format_strict() {
    let wrk = Workdir::new("validate_with_ipv6_format_strict").flexible(true);

    // Create test data with valid and invalid IPv6 addresses
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "name", "ip_address"],
            svec!["1", "Server 1", "2001:0db8:85a3:0000:0000:8a2e:0370:7334"], // Valid IPv6
            svec!["2", "Server 2", "2001:db8:85a3::8a2e:370:7334"],            // Valid IPv6
            svec!["3", "Server 3", "::1"],                                     // Valid IPv6
            svec!["4", "Server 4", "2001:db8::1"],                             // Valid IPv6
            svec!["5", "Server 5", "not:an:ipv6:address"],                     // Invalid IPv6
            svec!["6", "Server 6", "2001::db8::1"], // Invalid IPv6 (double colon)
            svec!["7", "Server 7", "2001:db8:"],    // Invalid IPv6
        ],
    );

    // Create schema with ipv6 format constraint
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "name": { "type": "string" },
                "ip_address": { 
                    "type": "string",
                    "format": "ipv6"
                }
            }
        }"#,
    );

    // Run validation WITH format validation (default - strict format validation)
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");
    wrk.assert_err(&mut cmd);

    // Check that format validation errors are present
    let validation_errors = wrk
        .read_to_string("data.csv.validation-errors.tsv")
        .unwrap();
    assert!(validation_errors.contains("is not a \"ipv6\""));

    // Check valid records - should contain only valid IPv6 addresses
    let valid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.valid");
    let expected_valid = vec![
        svec!["1", "Server 1", "2001:0db8:85a3:0000:0000:8a2e:0370:7334"],
        svec!["2", "Server 2", "2001:db8:85a3::8a2e:370:7334"],
        svec!["3", "Server 3", "::1"],
        svec!["4", "Server 4", "2001:db8::1"],
    ];
    assert_eq!(valid_records, expected_valid);

    // Check invalid records - should contain invalid IPv6 addresses
    let invalid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.invalid");
    let expected_invalid = vec![
        svec!["5", "Server 5", "not:an:ipv6:address"],
        svec!["6", "Server 6", "2001::db8::1"],
        svec!["7", "Server 7", "2001:db8:"],
    ];
    assert_eq!(invalid_records, expected_invalid);
}

#[test]
fn validate_with_multiple_formats_strict() {
    let wrk = Workdir::new("validate_with_multiple_formats_strict").flexible(true);

    // Create test data with mixed valid and invalid formats
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "email", "hostname", "ipv4_address", "ipv6_address"],
            svec![
                "1",
                "user@example.com",
                "example.com",
                "192.168.1.1",
                "2001:db8::1"
            ], // All valid
            svec![
                "2",
                "not-an-email",
                "example.com",
                "192.168.1.1",
                "2001:db8::1"
            ], // Invalid email
            svec![
                "3",
                "user@example.com",
                "not a hostname",
                "192.168.1.1",
                "2001:db8::1"
            ], // Invalid hostname
            svec![
                "4",
                "user@example.com",
                "example.com",
                "999.999.999.999",
                "2001:db8::1"
            ], // Invalid IPv4
            svec![
                "5",
                "user@example.com",
                "example.com",
                "192.168.1.1",
                "not:an:ipv6"
            ], // Invalid IPv6
            svec![
                "6",
                "admin@company.co.uk",
                "subdomain.example.com",
                "10.0.0.1",
                "::1"
            ], // All valid
        ],
    );

    // Create schema with multiple format constraints (email, hostname, ipv4, ipv6)
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "email": { 
                    "type": "string",
                    "format": "email"
                },
                "hostname": { 
                    "type": "string",
                    "format": "hostname"
                },
                "ipv4_address": { 
                    "type": "string",
                    "format": "ipv4"
                },
                "ipv6_address": { 
                    "type": "string",
                    "format": "ipv6"
                }
            }
        }"#,
    );

    // Run validation WITH format validation (default - strict format validation)
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");
    wrk.assert_err(&mut cmd);

    // Check that format validation errors are present for each format type
    let validation_errors = wrk
        .read_to_string("data.csv.validation-errors.tsv")
        .unwrap();
    assert!(validation_errors.contains("is not a \"email\""));
    assert!(validation_errors.contains("is not a \"hostname\""));
    assert!(validation_errors.contains("is not a \"ipv4\""));
    assert!(validation_errors.contains("is not a \"ipv6\""));

    // Check valid records - should contain only records with all valid formats
    let valid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.valid");
    let expected_valid = vec![
        svec![
            "1",
            "user@example.com",
            "example.com",
            "192.168.1.1",
            "2001:db8::1"
        ],
        svec![
            "6",
            "admin@company.co.uk",
            "subdomain.example.com",
            "10.0.0.1",
            "::1"
        ],
    ];
    assert_eq!(valid_records, expected_valid);

    // Check invalid records - should contain records with any invalid format
    let invalid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.invalid");
    let expected_invalid = vec![
        svec![
            "2",
            "not-an-email",
            "example.com",
            "192.168.1.1",
            "2001:db8::1"
        ],
        svec![
            "3",
            "user@example.com",
            "not a hostname",
            "192.168.1.1",
            "2001:db8::1"
        ],
        svec![
            "4",
            "user@example.com",
            "example.com",
            "999.999.999.999",
            "2001:db8::1"
        ],
        svec![
            "5",
            "user@example.com",
            "example.com",
            "192.168.1.1",
            "not:an:ipv6"
        ],
    ];
    assert_eq!(invalid_records, expected_invalid);
}

#[test]
fn validate_idn_formats_are_checked() {
    // jsonschema 0.52 moved idn-hostname/idn-email behind its `idna` feature; without it they
    // become unknown formats and every value is accepted.
    let wrk = Workdir::new("validate_idn_formats_are_checked").flexible(true);
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "host", "mail"],
            svec!["1", "bücher.example", "jörg@bücher.example"],
            svec!["2", "not-a-host..bad!", "jörg@bücher.example"],
            svec!["3", "bücher.example", "not an email"],
        ],
    );
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "string" },
                "host": { "type": "string", "format": "idn-hostname" },
                "mail": { "type": "string", "format": "idn-email" }
            }
        }"#,
    );

    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");
    wrk.assert_err(&mut cmd);

    let invalid_records: Vec<Vec<String>> = wrk.read_csv("data.csv.invalid");
    assert_eq!(
        invalid_records,
        vec![
            svec!["2", "not-a-host..bad!", "jörg@bücher.example"],
            svec!["3", "bücher.example", "not an email"],
        ]
    );
    let validation_errors: String = wrk.from_str(&wrk.path("data.csv.validation-errors.tsv"));
    assert_eq!(
        validation_errors,
        "row_number\tfield\terror\n2\thost\t\"not-a-host..bad!\" is not a \
         \"idn-hostname\"\n3\tmail\t\"not an email\" is not a \"idn-email\"\n"
    );

    let mut cmd = wrk.command("validate");
    cmd.arg("schema").arg("schema.json");
    let got: String = wrk.stderr_on_success(&mut cmd);
    assert_eq!(got, "Valid JSON Schema.\n");
}

#[test]
fn validate_error_field_names_are_unescaped() {
    // instance locations are JSON Pointers, so `/` and `~` in a column name come back
    // escaped as `~1` and `~0`; the report must show the real column name. A numeric-looking
    // name (`01`) must stay a name, and a literal `~1` (escaped `~01`) must not become `/`.
    let wrk = Workdir::new("validate_error_field_names_are_unescaped").flexible(true);
    wrk.create(
        "data.csv",
        vec![
            svec!["a/b", "c~d", "01", "e~1f", "plain"],
            svec!["x", "1", "2", "3", "ok"],
        ],
    );
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "a/b": { "type": "string", "minLength": 5 },
                "c~d": { "type": "string", "minLength": 5 },
                "01": { "type": "string", "minLength": 5 },
                "e~1f": { "type": "string", "minLength": 5 },
                "plain": { "type": "string" }
            }
        }"#,
    );

    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");
    wrk.assert_err(&mut cmd);

    let validation_errors: String = wrk.from_str(&wrk.path("data.csv.validation-errors.tsv"));
    let expected = [
        "row_number\tfield\terror",
        "1\ta/b\t\"x\" is shorter than 5 characters",
        "1\tc~d\t\"1\" is shorter than 5 characters",
        "1\t01\t\"2\" is shorter than 5 characters",
        "1\te~1f\t\"3\" is shorter than 5 characters",
        "",
    ]
    .join("\n");
    assert_eq!(validation_errors, expected);
}

#[test]
fn validate_schema_subcommand_matches_row_validation_options() {
    // `validate schema` must build the schema the way row validation does: qsv's own
    // `currency` format is known, and patterns compile with the selected regex engine.
    let wrk =
        Workdir::new("validate_schema_subcommand_matches_row_validation_options").flexible(true);
    wrk.create_from_string(
        "currency.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "fee": { "type": "string", "format": "currency" }
            }
        }"#,
    );
    let mut cmd = wrk.command("validate");
    cmd.arg("schema").arg("currency.json");
    let got: String = wrk.stderr_on_success(&mut cmd);
    assert_eq!(got, "Valid JSON Schema.\n");

    // a lookahead only compiles with the fancy regex engine
    wrk.create_from_string(
        "lookahead.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "code": { "type": "string", "pattern": "^(?=.*[0-9])[A-Z0-9]+$" }
            }
        }"#,
    );
    wrk.create("data.csv", vec![svec!["code"], svec!["AB1"]]);

    let mut cmd = wrk.command("validate");
    cmd.arg("schema").arg("lookahead.json");
    wrk.assert_err(&mut cmd);
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("lookahead.json");
    wrk.assert_err(&mut cmd);

    let mut cmd = wrk.command("validate");
    cmd.arg("schema").arg("--fancy-regex").arg("lookahead.json");
    let got: String = wrk.stderr_on_success(&mut cmd);
    assert_eq!(got, "Valid JSON Schema.\n");
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv")
        .arg("--fancy-regex")
        .arg("lookahead.json");
    wrk.assert_success(&mut cmd);
}

#[test]
fn validate_unknown_format_warns() {
    // JSON Schema treats an unknown format as an annotation, so row validation still runs,
    // but a typo would check nothing silently: it must be named in a warning.
    let wrk = Workdir::new("validate_unknown_format_warns").flexible(true);
    wrk.create("data.csv", vec![svec!["mail"], svec!["not an email"]]);
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "mail": { "type": "string", "format": "emial" },
                "other": { "type": "string", "format": "email" }
            }
        }"#,
    );

    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");
    let got: String = wrk.stderr_on_success(&mut cmd);
    assert!(
        got.contains("Unknown format \"emial\" is not checked"),
        "unexpected stderr: {got}"
    );
    assert!(
        !got.contains("Unknown format \"email\""),
        "known format warned: {got}"
    );
    assert!(
        got.contains("All 1 records valid."),
        "unexpected stderr: {got}"
    );

    // `validate schema` still rejects it
    let mut cmd = wrk.command("validate");
    cmd.arg("schema").arg("schema.json");
    wrk.assert_err(&mut cmd);

    // with format validation off there is nothing to warn about
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv")
        .arg("--no-format-validation")
        .arg("schema.json");
    let got: String = wrk.stderr_on_success(&mut cmd);
    assert!(!got.contains("Unknown format"), "unexpected stderr: {got}");
}

#[test]
fn validate_unknown_format_did_you_mean() {
    // A typo'd format gets the closest known name as a hint, in both row validation's warning
    // and `validate schema`'s error. `curency` must find qsv's own `currency`, which is only
    // registered when a schema names it exactly; a name close to nothing gets no hint.
    let wrk = Workdir::new("validate_unknown_format_did_you_mean").flexible(true);
    wrk.create("data.csv", vec![svec!["a"], svec!["x"]]);
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "a": { "type": "string", "format": "emial" },
                "b": { "type": "string", "format": "curency" },
                "c": { "type": "string", "format": "DATE-TIME" },
                "d": { "type": "string", "format": "zzqqxx" },
                "e": { "type": "string", "format": "emaİX" }
            }
        }"#,
    );

    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");
    let got: String = wrk.stderr_on_success(&mut cmd);
    for (typo, known) in [
        ("emial", "email"),
        ("curency", "currency"),
        ("DATE-TIME", "date-time"),
    ] {
        assert!(
            got.contains(&format!(
                "Unknown format \"{typo}\" is not checked (did you mean \"{known}\"?)."
            )),
            "no hint for {typo}: {got}"
        );
    }
    assert!(
        got.contains("Unknown format \"zzqqxx\" is not checked. Run"),
        "unexpected hint for zzqqxx: {got}"
    );
    // the cutoff is a third of the name as written (5 chars: 1 edit), not of its lowercase
    // form, which `İ` lengthens to 6 chars and 2 edits, enough to reach "email"
    assert!(
        got.contains("Unknown format \"emaİX\" is not checked. Run"),
        "unexpected hint for emaİX: {got}"
    );

    // a long string in `format` is warned about without a hint
    let long = "x".repeat(20_000);
    wrk.create_from_string(
        "long.json",
        &format!(r#"{{ "properties": {{ "a": {{ "type": "string", "format": "{long}" }} }} }}"#),
    );
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("long.json");
    let got: String = wrk.stderr_on_success(&mut cmd);
    assert!(
        got.contains(&format!("Unknown format \"{long}\" is not checked. Run")),
        "unexpected stderr for a long format"
    );

    // `validate schema` stops at the first unknown format it builds, with the same hint
    wrk.create_from_string(
        "one.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "properties": { "a": { "type": "string", "format": "emial" } }
        }"#,
    );
    let mut cmd = wrk.command("validate");
    cmd.arg("schema").arg("one.json");
    let got: String = wrk.stderr_on_error(&mut cmd);
    assert!(
        got.contains("Unknown format: 'emial'") && got.contains(". Did you mean \"email\"?"),
        "unexpected stderr: {got}"
    );
}

#[test]
fn validate_offline_refuses_external_refs() {
    let wrk = Workdir::new("validate_offline_refuses_external_refs").flexible(true);
    wrk.create("data.csv", vec![svec!["n"], svec!["ab"]]);
    wrk.create_from_string("name.json", r#"{ "type": "string", "minLength": 3 }"#);
    // `Url::from_file_path` gives a valid file URI on Windows too (`file:///C:/...`)
    let file_uri = url::Url::from_file_path(wrk.path("name.json")).unwrap();
    wrk.create_from_string(
        "fileref.json",
        &format!(
            r#"{{
                "$schema": "https://json-schema.org/draft/2020-12/schema",
                "type": "object",
                "properties": {{ "n": {{ "$ref": "{file_uri}" }} }}
            }}"#
        ),
    );
    // nothing listens on port 1, so any attempt to fetch it would fail differently
    wrk.create_from_string(
        "remote_ref.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": { "n": { "$ref": "http://127.0.0.1:1/name.json" } }
        }"#,
    );

    // without --offline, the local file $ref resolves and is enforced
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("fileref.json");
    wrk.assert_err(&mut cmd);
    let validation_errors: String = wrk.from_str(&wrk.path("data.csv.validation-errors.tsv"));
    assert_eq!(
        validation_errors,
        "row_number\tfield\terror\n1\tn\t\"ab\" is shorter than 3 characters\n"
    );

    for schema in ["fileref.json", "remote_ref.json"] {
        let mut cmd = wrk.command("validate");
        cmd.arg("data.csv").arg("--offline").arg(schema);
        let got: String = wrk.output_stderr(&mut cmd);
        assert!(
            got.contains("Cannot compile JSONschema") && got.contains("Retrieval is disabled"),
            "{schema}: unexpected stderr: {got}"
        );

        let mut cmd = wrk.command("validate");
        cmd.arg("schema").arg("--offline").arg(schema);
        let got: String = wrk.output_stderr(&mut cmd);
        assert!(
            got.contains("Retrieval is disabled"),
            "schema {schema}: unexpected stderr: {got}"
        );
    }
}

#[test]
fn validate_external_ref_in_then_else_without_if() {
    // jsonschema < 0.64 resolved an external $ref under a `then` or `else` that has no `if`,
    // so the schema failed to compile when the target can't be fetched (jsonschema#2056).
    // Without `if` those keywords are ignored, so nothing needs resolving and every row is
    // valid.
    let wrk = Workdir::new("validate_external_ref_in_then_else_without_if").flexible(true);
    wrk.create("data.csv", vec![svec!["n"], svec!["ab"], svec!["abcd"]]);
    for keyword in ["then", "else"] {
        let schema = format!("{keyword}.json");
        // --offline refuses every external $ref, so resolving this one would fail
        wrk.create_from_string(
            &schema,
            &format!(
                r#"{{
                    "$schema": "https://json-schema.org/draft/2020-12/schema",
                    "type": "object",
                    "properties": {{ "n": {{ "{keyword}": {{ "$ref": "http://127.0.0.1:1/name.json" }} }} }}
                }}"#
            ),
        );

        let mut cmd = wrk.command("validate");
        cmd.arg("data.csv").arg("--offline").arg(&schema);
        wrk.assert_success(&mut cmd);
        assert!(
            !wrk.path("data.csv.validation-errors.tsv").exists(),
            "{keyword}: unexpected validation errors"
        );

        let mut cmd = wrk.command("validate");
        cmd.arg("schema").arg("--offline").arg(&schema);
        wrk.assert_success(&mut cmd);
    }
}

#[test]
fn validate_mask_values() {
    let wrk = Workdir::new("validate_mask_values").flexible(true);
    wrk.create("lookup.csv", vec![svec!["code"], svec!["A1"]]);
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "ssn", "code"],
            svec!["1", "123-45-6789", "A1"],
            svec!["secret-id", "987654321", "Z9-secret"],
        ],
    );
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "id": { "type": "integer" },
                "ssn": { "type": "string", "pattern": "^[0-9]{3}-[0-9]{2}-[0-9]{4}$" },
                "code": { "type": "string", "dynamicEnum": "lookup.csv" }
            }
        }"#,
    );
    let secrets = ["secret-id", "987654321", "Z9-secret"];

    // unmasked, the report quotes the failing values
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");
    wrk.assert_err(&mut cmd);
    let report: String = wrk.from_str(&wrk.path("data.csv.validation-errors.tsv"));
    for secret in secrets {
        assert!(report.contains(secret), "{secret} missing from {report}");
    }

    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv")
        .arg("schema.json")
        .arg("--mask-values")
        .args(["--sarif", "out.sarif"]);
    wrk.assert_err(&mut cmd);
    let report: String = wrk.from_str(&wrk.path("data.csv.validation-errors.tsv"));
    assert_eq!(
        report,
        "row_number\tfield\terror\n2\tid\tvalue is not of type \"integer\"\n2\tssn\tvalue does \
         not match \"^[0-9]{3}-[0-9]{2}-[0-9]{4}$\"\n2\tcode\tvalue is not a valid dynamicEnum \
         value\n"
    );
    let sarif: String = wrk.from_str(&wrk.path("out.sarif"));
    for secret in secrets {
        assert!(!sarif.contains(secret), "{secret} leaked into {sarif}");
    }
    // the invalid records file still holds the full row
    let invalid: String = wrk.from_str(&wrk.path("data.csv.invalid"));
    assert!(
        invalid.contains("Z9-secret"),
        "unexpected invalid file: {invalid}"
    );

    // with nothing to mask, the flag is refused rather than silently ignored
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("--mask-values");
    assert!(
        wrk.stderr_on_error(&mut cmd)
            .contains("--mask-values is only supported in JSON Schema validation mode")
    );
    let mut cmd = wrk.command("validate");
    cmd.arg("schema").arg("schema.json").arg("--mask-values");
    assert!(
        wrk.stderr_on_error(&mut cmd)
            .contains("--mask-values masks CSV values in validation errors; it does not apply")
    );
}

#[test]
fn validate_local_files_named_http_are_not_urls() {
    // a local schema or dynamicEnum lookup whose name starts with "http" used to be
    // fetched as a URL
    let wrk = Workdir::new("validate_local_files_named_http_are_not_urls").flexible(true);
    wrk.create("data.csv", vec![svec!["code"], svec!["200"], svec!["999"]]);
    wrk.create(
        "http_codes.csv",
        vec![svec!["code"], svec!["200"], svec!["404"]],
    );
    wrk.create_from_string(
        "httpd.schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "code": { "type": "string", "dynamicEnum": "http_codes.csv" }
            }
        }"#,
    );

    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("httpd.schema.json");
    wrk.assert_err(&mut cmd);
    let validation_errors: String = wrk.from_str(&wrk.path("data.csv.validation-errors.tsv"));
    assert_eq!(
        validation_errors,
        "row_number\tfield\terror\n2\tcode\t\"999\" is not a valid dynamicEnum value\n"
    );

    let mut cmd = wrk.command("validate");
    cmd.arg("schema").arg("httpd.schema.json");
    let got: String = wrk.stderr_on_success(&mut cmd);
    assert_eq!(got, "Valid JSON Schema.\n");
}

#[test]
fn validate_unknown_format_warning_ignores_instance_data() {
    // `examples`, `default`, `const` and `enum` hold data, not schemas; a property *named*
    // `enum` is still a schema and its format is checked.
    let wrk = Workdir::new("validate_unknown_format_warning_ignores_instance_data").flexible(true);
    wrk.create("data.csv", vec![svec!["meta", "enum"], svec!["x", "y"]]);
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "examples": [{ "format": "csv" }],
            "properties": {
                "meta": {
                    "type": "string",
                    "default": { "format": "tsv" },
                    "enum": ["x", { "format": "ods" }]
                },
                "enum": { "type": "string", "format": "emial" }
            }
        }"#,
    );

    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");
    let got: String = wrk.stderr_on_success(&mut cmd);
    assert!(
        got.contains("Unknown format \"emial\" is not checked"),
        "unexpected stderr: {got}"
    );
    for data in ["csv", "tsv", "ods"] {
        assert!(
            !got.contains(&format!("\"{data}\"")),
            "warned about instance data {data}: {got}"
        );
    }
}

#[test]
fn validate_schema_subcommand_honors_timeout() {
    // `validate schema` accepts [options]; --timeout must be read there too, not ignored
    let wrk = Workdir::new("validate_schema_subcommand_honors_timeout").flexible(true);
    wrk.create_from_string(
        "schema.json",
        r#"{ "$schema": "https://json-schema.org/draft/2020-12/schema", "type": "object" }"#,
    );
    let mut cmd = wrk.command("validate");
    cmd.arg("schema")
        .arg("--timeout")
        .arg("4000")
        .arg("schema.json");
    let got: String = wrk.output_stderr(&mut cmd);
    assert!(
        got.contains("Timeout cannot be more than 3,600 seconds"),
        "unexpected stderr: {got}"
    );
}

#[test]
fn validate_anyof_oneof_error_messages() {
    // errors come from `Validator::iter_errors`: one summary line per failed `anyOf`/`oneOf`,
    // naming the value, rather than one line per failed branch
    let wrk = Workdir::new("validate_anyof_oneof_error_messages").flexible(true);
    wrk.create(
        "data.csv",
        vec![svec!["a", "b"], svec!["abcd", "x1"], svec!["ab", "z"]],
    );
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "a": { "anyOf": [
                    { "type": "string", "minLength": 4 },
                    { "type": "string", "pattern": "^[0-9]+$" }
                ] },
                "b": { "oneOf": [
                    { "type": "string", "maxLength": 2 },
                    { "type": "string", "pattern": "^x" }
                ] }
            }
        }"#,
    );

    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");
    wrk.assert_err(&mut cmd);

    let validation_errors: String = wrk.from_str(&wrk.path("data.csv.validation-errors.tsv"));
    let expected = [
        "row_number\tfield\terror",
        "1\tb\t\"x1\" is valid under more than one of the schemas listed in the 'oneOf' keyword",
        "2\ta\t\"ab\" is not valid under any of the schemas listed in the 'anyOf' keyword",
        "",
    ]
    .join("\n");
    assert_eq!(validation_errors, expected);
}

/// Run `cmd` with `data` piped to its stdin.
fn output_with_stdin(cmd: &mut std::process::Command, data: &[u8]) -> std::process::Output {
    use std::io::Write;
    cmd.stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    child.stdin.take().unwrap().write_all(data).unwrap();
    child.wait_with_output().unwrap()
}

const AGE_SCHEMA: &str = r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"age":{"type":"integer","minimum":0}}}"#;

#[test]
fn validate_schema_explicit_stdin_detects_invalid() {
    // "-" with a schema used to drain stdin while counting rows, then validate 0 rows and pass
    let wrk = Workdir::new("validate_schema_explicit_stdin_detects_invalid");
    wrk.create_from_string("age.schema.json", AGE_SCHEMA);

    let mut cmd = wrk.command("validate");
    cmd.args(["-", "age.schema.json"]);
    let output = output_with_stdin(&mut cmd, b"age\nabc\n5\n-3\n");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "stderr: {stderr}");
    assert!(
        stderr.contains("2 out of 3 records invalid."),
        "stderr: {stderr}"
    );

    assert_eq!(wrk.read_to_string("stdin.csv.valid").unwrap(), "age\n5\n");
    assert_eq!(
        wrk.read_to_string("stdin.csv.invalid").unwrap(),
        "age\nabc\n-3\n"
    );
}

#[test]
fn validate_schema_piped_stdin_without_data_arg() {
    // `cat data.csv | qsv validate schema.json` (as in the USAGE) reads the data from stdin
    let wrk = Workdir::new("validate_schema_piped_stdin_without_data_arg");
    wrk.create_from_string("age.schema.json", AGE_SCHEMA);

    let mut cmd = wrk.command("validate");
    cmd.arg("age.schema.json");
    let output = output_with_stdin(&mut cmd, b"age\n1\n-3\n");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("1 out of 2 records invalid."),
        "stderr: {stderr}"
    );
    assert_eq!(
        wrk.read_to_string("stdin.csv.invalid").unwrap(),
        "age\n-3\n"
    );
    assert!(!wrk.path("age.schema.json.invalid").exists());

    let mut cmd = wrk.command("validate");
    cmd.arg("age.schema.json");
    let output = output_with_stdin(&mut cmd, b"age\n1\n2\n");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "stderr: {stderr}");
    assert!(stderr.contains("All 2 records valid."), "stderr: {stderr}");
}

#[test]
fn validate_schema_without_data_and_empty_stdin() {
    // no data file and nothing on stdin keeps the "no data file" error
    let wrk = Workdir::new("validate_schema_without_data_and_empty_stdin");
    wrk.create_from_string("age.schema.json", AGE_SCHEMA);

    let mut cmd = wrk.command("validate");
    cmd.arg("age.schema.json");
    let output = output_with_stdin(&mut cmd, b"");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "stderr: {stderr}");
    assert!(
        stderr.contains("Only a JSON Schema file was provided"),
        "stderr: {stderr}"
    );
}

#[test]
fn validate_rfc4180_piped_stdin_without_args() {
    // with no input argument, RFC 4180 mode reads piped stdin, as the USAGE says
    let wrk = Workdir::new("validate_rfc4180_piped_stdin_without_args");

    let mut cmd = wrk.command("validate");
    let output = output_with_stdin(&mut cmd, b"a,b\n1,2\n");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "stderr: {stderr}");

    let mut cmd = wrk.command("validate");
    let output = output_with_stdin(&mut cmd, b"a,b\n1\n");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(
        stderr.contains("found record with 1 fields"),
        "stderr: {stderr}"
    );
}

#[test]
fn validate_unique_combined_with_flags_later_duplicate() {
    // Rows were validated in parallel, so whichever duplicate a thread reached first was
    // accepted. Each key occurs at row k and row k + 20000; the later row must be the
    // invalid one, every run. (Against parallel validation this only fails when the threads
    // race the "wrong" way, roughly half the time; in-order validation always passes.)
    let wrk = Workdir::new("validate_unique_combined_with_flags_later_duplicate");
    let mut csv = String::from("k,v\n");
    for i in 0..40_000 {
        csv.push_str(&format!("{},x\n", i % 20_000));
    }
    wrk.create_from_string("data.csv", &csv);
    wrk.create_from_string(
        "data.schema.json",
        r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","uniqueCombinedWith":["k"],"properties":{"k":{"type":"integer"},"v":{"type":"string"}}}"#,
    );

    let mut cmd = wrk.command("validate");
    cmd.args(["data.csv", "data.schema.json", "--jobs", "4"]);
    wrk.assert_err(&mut cmd);

    let report = wrk
        .read_to_string("data.csv.validation-errors.tsv")
        .unwrap();
    let rows: Vec<u64> = report
        .lines()
        .skip(1)
        .map(|line| line.split('\t').next().unwrap().parse().unwrap())
        .collect();
    assert_eq!(rows.len(), 20_000);
    assert!(
        rows.iter().all(|&row| row > 20_000),
        "an earlier row was flagged"
    );
}

#[test]
fn validate_schema_stdin_uses_default_delimiter_env() {
    // stdin is read from a temp `stdin.csv`; its made-up extension must not force a comma
    // over QSV_DEFAULT_DELIMITER (read as one `name;age` column, the bad age passed)
    let wrk = Workdir::new("validate_schema_stdin_uses_default_delimiter_env");
    wrk.create_from_string("age.schema.json", AGE_SCHEMA);

    let mut cmd = wrk.command("validate");
    cmd.args(["-", "age.schema.json"])
        .env("QSV_DEFAULT_DELIMITER", ";");
    let output = output_with_stdin(&mut cmd, b"name;age\nx;-3\ny;4\n");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("1 out of 2 records invalid."),
        "stderr: {stderr}"
    );
    let report = wrk
        .read_to_string("stdin.csv.validation-errors.tsv")
        .unwrap();
    assert!(
        report.contains("1\tage\t-3 is less than the minimum of 0"),
        "{report}"
    );
}

#[test]
fn validate_rfc4180_stdin_uses_default_delimiter_env() {
    let wrk = Workdir::new("validate_rfc4180_stdin_uses_default_delimiter_env");

    let mut cmd = wrk.command("validate");
    cmd.arg("-").env("QSV_DEFAULT_DELIMITER", ";");
    let output = output_with_stdin(&mut cmd, b"a;b\n1;2\n");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "stderr: {stderr}");
    let all = format!("{stdout}{stderr}");
    assert!(all.contains(r#"Columns: ("a", "b")"#), "{all}");
}

/// Run `validate data.csv schema.json` in `wrk` and return the error report's rows (without
/// the header), or an empty Vec when every record is valid.
fn validation_errors(wrk: &Workdir, csv: &str, schema: &str) -> Vec<String> {
    let report = wrk.path("data.csv.validation-errors.tsv");
    // a valid run writes no report, so one left by an earlier run must not be read
    let _ = std::fs::remove_file(&report);
    wrk.create_from_string("data.csv", csv);
    wrk.create_from_string("schema.json", schema);
    let mut cmd = wrk.command("validate");
    cmd.args(["data.csv", "schema.json"]);
    let output = wrk.output(&mut cmd);
    match std::fs::read_to_string(&report) {
        Ok(text) => {
            assert!(
                !output.status.success(),
                "report written, yet validate succeeded: {output:?}"
            );
            text.lines().skip(1).map(str::to_string).collect()
        },
        // no report is only "all valid" if validate says so; a crash writes none either
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            assert!(
                output.status.success(),
                "validate failed without a report: {output:?}"
            );
            Vec::new()
        },
        Err(e) => panic!("cannot read the validation report: {e}"),
    }
}

#[test]
fn validate_dynamicenum_numeric_column_and_nulls() {
    // dynamicEnum compared only string cells, so every value of an integer column failed, and
    // an empty cell failed even where the column's type allowed null
    let wrk = Workdir::new("validate_dynamicenum_numeric_column_and_nulls");
    wrk.create_from_string("codes.csv", "code\n1\n2\n");
    let schema = r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"code":{"type":["integer","null"],"dynamicEnum":"codes.csv"},"x":{"type":"string"}}}"#;

    // a second column, so the empty `code` is a real cell (a blank line would be skipped)
    assert!(validation_errors(&wrk, "code,x\n1,a\n,b\n2,c\n", schema).is_empty());
    assert_eq!(
        validation_errors(&wrk, "code,x\n1,a\n3,b\n", schema),
        ["2\tcode\t3 is not a valid dynamicEnum value"]
    );
}

#[test]
fn validate_dynamicenum_null_still_needs_type_to_allow_it() {
    // dynamicEnum leaves null to `type`: a column whose type excludes null still rejects it
    let wrk = Workdir::new("validate_dynamicenum_null_still_needs_type_to_allow_it");
    wrk.create_from_string("names.csv", "name\nAl\n");
    let schema = r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"name":{"type":"string","dynamicEnum":"names.csv"},"x":{"type":"string"}}}"#;

    assert_eq!(
        validation_errors(&wrk, "name,x\n,a\n", schema),
        ["1\tname\tnull is not of type \"string\""]
    );
}

#[test]
fn validate_property_type_through_ref() {
    // a property typed through a local $ref was read as a string, so `"type": "integer"` in
    // the referenced definition rejected every row
    let wrk = Workdir::new("validate_property_type_through_ref");
    let schema = r##"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","$defs":{"age":{"$ref":"#/$defs/count"},"count":{"type":"integer","minimum":0}},"properties":{"age":{"$ref":"#/$defs/age"}}}"##;

    assert!(validation_errors(&wrk, "age\n5\n7\n", schema).is_empty());
    assert_eq!(
        validation_errors(&wrk, "age\n5\n-1\n", schema),
        ["2\tage\t-1 is less than the minimum of 0"]
    );
}

#[test]
fn validate_multi_type_arrays_read_cells_by_any_allowed_type() {
    // only the last entry of a `type` array chose how a cell was read, so ["number", "integer"]
    // rejected 1.5, ["boolean", "integer"] rejected true, and ["integer", "string"] read
    // numbers as strings, skipping `minimum`
    let wrk = Workdir::new("validate_multi_type_arrays_read_cells_by_any_allowed_type");
    let schema = r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"x":{"type":["number","integer"]},"b":{"type":["boolean","integer"]},"v":{"type":["integer","string"],"minimum":0}}}"#;

    assert!(validation_errors(&wrk, "x,b,v\n1.5,true,5\n2,7,hello\n", schema).is_empty());
    assert_eq!(
        validation_errors(&wrk, "x,b,v\n1.5,true,-3\n", schema),
        ["1\tv\t-3 is less than the minimum of 0"]
    );
}

#[test]
fn validate_dynamicenum_boolean_column_matches_either_spelling() {
    // a boolean cell's text is gone by the time dynamicEnum sees it, so `1` in the data must
    // still match `1` in the reference file (roborev 5823)
    let wrk = Workdir::new("validate_dynamicenum_boolean_column_matches_either_spelling");
    wrk.create_from_string("flags.csv", "flag\n1\n");
    let schema = r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"f":{"type":"boolean","dynamicEnum":"flags.csv"}}}"#;

    assert!(validation_errors(&wrk, "f\n1\ntrue\n", schema).is_empty());
    assert_eq!(
        validation_errors(&wrk, "f\n0\n", schema),
        ["1\tf\tfalse is not a valid dynamicEnum value"]
    );
}

#[test]
fn validate_ref_resolves_within_embedded_resource() {
    // `#/...` in a subschema with its own `$id` points into that subschema, not the root:
    // reading `z` with the root's integer type rejected the string "00123" (roborev 5823)
    let wrk = Workdir::new("validate_ref_resolves_within_embedded_resource");
    let schema = r##"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","$defs":{"value":{"type":"integer"}},"properties":{"z":{"$id":"https://example.com/z","$defs":{"value":{"type":"string"}},"$ref":"#/$defs/value"},"n":{"$ref":"#/$defs/value"}}}"##;

    assert!(validation_errors(&wrk, "z,n\n00123,5\n", schema).is_empty());
    assert_eq!(
        validation_errors(&wrk, "z,n\n00123,x\n", schema),
        ["1\tn\t\"x\" is not of type \"integer\""]
    );
}

#[test]
fn validate_ref_beside_a_definition_named_id() {
    // a `$defs` entry named "$id" is a schema, not a resource identifier, so it must not stop
    // `#/$defs/n` from resolving (roborev 5825)
    let wrk = Workdir::new("validate_ref_beside_a_definition_named_id");
    let schema = r##"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","$defs":{"$id":{"type":"string"},"n":{"type":"integer"}},"properties":{"n":{"$ref":"#/$defs/n"}}}"##;

    assert!(validation_errors(&wrk, "n\n5\n", schema).is_empty());
    assert_eq!(
        validation_errors(&wrk, "n\nx\n", schema),
        ["1\tn\t\"x\" is not of type \"integer\""]
    );
}

/// A schema whose columns are `properties`, a JSON object, with `defs` as its `$defs`.
fn schema_with(properties: &str, defs: &str) -> String {
    format!(
        r#"{{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","$defs":{defs},"properties":{properties}}}"#
    )
}

#[test]
fn validate_infers_cell_types_from_coded_values() {
    // without a `type`, every cell was read as a string, so the numbers and booleans listed by
    // enum, const, oneOf and anyOf never matched (#5269)
    let wrk = Workdir::new("validate_infers_cell_types_from_coded_values");
    for (def, valid, invalid) in [
        (
            r#"{"oneOf":[{"const":1,"title":"A"},{"const":2},{"type":"null"}]}"#,
            "1,2,",
            "3",
        ),
        (r#"{"anyOf":[{"const":1},{"const":2}]}"#, "1,2", "3"),
        (r#"{"oneOf":[{"const":1.5},{"const":2}]}"#, "1.5,2", "2.5"),
        (
            r#"{"oneOf":[{"const":true},{"const":null}]}"#,
            "true,1,",
            "false",
        ),
        (r#"{"oneOf":[{"const":"01"},{"const":"x"}]}"#, "01,x", "1"),
        (
            r#"{"oneOf":[{"type":"integer","minimum":5},{"const":"NA"}]}"#,
            "5,NA",
            "4",
        ),
        (r#"{"enum":[1,2,null]}"#, "1,2,", "3"),
        (r#"{"const":7}"#, "7", "8"),
        // codes behind a $ref, as the property and as a branch
        (r##"{"$ref":"#/$defs/codes"}"##, "1,2", "3"),
        (
            r##"{"anyOf":[{"$ref":"#/$defs/codes"},{"type":"null"}]}"##,
            "1,2,",
            "3",
        ),
        // an explicit type still works, and still decides
        (
            r#"{"type":["integer","null"],"oneOf":[{"const":1},{"type":"null"}]}"#,
            "1,",
            "2",
        ),
        (
            r#"{"type":"string","anyOf":[{"type":"integer"},{"minLength":1}]}"#,
            "1,x",
            "",
        ),
    ] {
        let schema = schema_with(
            &format!(r#"{{"c":{def},"x":{{"type":"string"}}}}"#),
            r#"{"codes":{"oneOf":[{"const":1},{"const":2}]}}"#,
        );
        for cell in valid.split(',') {
            let errors = validation_errors(&wrk, &format!("c,x\n{cell},a\n"), &schema);
            assert!(errors.is_empty(), "{def} rejected {cell:?}: {errors:?}");
        }
        let errors = validation_errors(&wrk, &format!("c,x\n{invalid},a\n"), &schema);
        assert!(!errors.is_empty(), "{def} accepted {invalid:?}");
    }
}

#[test]
fn validate_keeps_reading_strings_that_look_like_other_types() {
    // read as a number, the cell `1` could no longer match the listed string "1"
    let wrk = Workdir::new("validate_keeps_reading_strings_that_look_like_other_types");
    for def in [
        r#"{"enum":["1",2]}"#,
        r#"{"oneOf":[{"type":"string","const":"1"},{"type":"integer","minimum":100}]}"#,
    ] {
        let schema = schema_with(&format!(r#"{{"c":{def}}}"#), "{}");
        assert!(
            validation_errors(&wrk, "c\n1\n", &schema).is_empty(),
            "{def}"
        );
    }
}

#[test]
fn validate_reads_numbers_first_with_or_without_a_type() {
    // a `pattern` lists no strings to check, so an inferred string-or-integer column reads
    // cells the way a declared one does
    let wrk = Workdir::new("validate_reads_numbers_first_with_or_without_a_type");
    let branches = r#""anyOf":[{"type":"string","pattern":"^([0-9]{5}|NA)$"},{"type":"integer","maximum":100}]"#;
    for def in [
        format!("{{{branches}}}"),
        format!(r#"{{"type":["string","integer"],{branches}}}"#),
    ] {
        let schema = schema_with(&format!(r#"{{"c":{def}}}"#), "{}");
        assert_eq!(
            validation_errors(&wrk, "c\n50\nNA\n12345\n", &schema),
            ["3\tc\t12345 is not valid under any of the schemas listed in the 'anyOf' keyword"],
            "{def}"
        );
    }
}

#[test]
fn validate_infers_types_through_a_ref_cycle() {
    let wrk = Workdir::new("validate_infers_types_through_a_ref_cycle");
    // two branches back to the same definition: without a visited set, 2^depth lookups. The
    // validator treats the cycle itself as it sees fit; reading the types must just end.
    let schema = schema_with(
        r##"{"c":{"$ref":"#/$defs/a"}}"##,
        r##"{"a":{"anyOf":[{"const":1},{"$ref":"#/$defs/b"},{"$ref":"#/$defs/b"}]},"b":{"anyOf":[{"const":2},{"$ref":"#/$defs/a"},{"$ref":"#/$defs/a"}]}}"##,
    );
    assert!(validation_errors(&wrk, "c\n1\n2\n", &schema).is_empty());
}

#[test]
fn validate_lists_coded_values_with_their_titles() {
    let wrk = Workdir::new("validate_lists_coded_values_with_their_titles");
    let defs = r#"{"codes":{"oneOf":[{"const":1,"title":"Active"},{"const":2}]}}"#;
    for (def, cell, message) in [
        (
            r#"{"oneOf":[{"const":1,"title":"Active"},{"const":2,"title":"Offline"},{"type":"null"}]}"#,
            "9",
            "9 is not one of 1 (Active), 2 (Offline) or null",
        ),
        (
            r#"{"anyOf":[{"type":"string","const":"a","title":"Alpha"}]}"#,
            "b",
            r#""b" is not one of "a" (Alpha)"#,
        ),
        (
            r#"{"oneOf":[{"const":1,"title":"A"},{"const":2},{"const":3},{"const":4}]}"#,
            "9",
            "9 is not one of 1 (A), 2 or 2 other candidates",
        ),
        (
            r#"{"type":["integer","string"],"oneOf":[{"enum":[1,2],"title":"Low"},{"const":3,"title":"High"}]}"#,
            "9",
            "9 is not one of 1, 2 or 3 (High)",
        ),
        (
            r##"{"$ref":"#/$defs/codes"}"##,
            "9",
            "9 is not one of 1 (Active) or 2",
        ),
        (
            r#"{"anyOf":[{"enum":[1],"title":"Tab\tand\nnewline"},{"type":"null","title":"Missing"}]}"#,
            "9",
            "9 is not one of 1 (Tab and newline) or null (Missing)",
        ),
        // a branch that isn't a list of values: only jsonschema's own message is true
        (
            r#"{"oneOf":[{"const":1,"title":"Active"},{"type":"integer","minimum":100}]}"#,
            "9",
            "9 is not valid under any of the schemas listed in the 'oneOf' keyword",
        ),
    ] {
        let schema = schema_with(&format!(r#"{{"c":{def}}}"#), defs);
        assert_eq!(
            validation_errors(&wrk, &format!("c\n{cell}\n"), &schema),
            [format!("1\tc\t{message}")],
            "{def}"
        );
    }
}

#[test]
fn validate_coded_value_titles_come_from_the_right_schema() {
    // the embedded schema's codes are at a path that also exists in the root schema
    let wrk = Workdir::new("validate_coded_value_titles_come_from_the_right_schema");
    let schema = r##"{"$schema":"https://json-schema.org/draft/2020-12/schema","$id":"https://example.com/root","type":"object","$defs":{"codes":{"oneOf":[{"const":1,"title":"Root"}]}},"properties":{"a":{"$ref":"#/$defs/codes"},"b":{"$id":"https://example.com/b","$defs":{"codes":{"oneOf":[{"const":1,"title":"Embedded"}]}},"$ref":"#/$defs/codes"}}}"##;
    assert_eq!(
        validation_errors(&wrk, "a,b\n9,8\n", schema),
        ["1\ta\t9 is not one of 1 (Root)", "1\tb\t8 is not one of 1"]
    );
}

#[test]
fn validate_row_level_any_of_lists_no_codes() {
    // each branch's code belongs to a different column, so they are no list for the row
    let wrk = Workdir::new("validate_row_level_any_of_lists_no_codes");
    let schema = r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"a":{"type":"integer"},"b":{"type":"integer"}},"anyOf":[{"properties":{"a":{"const":1}}},{"properties":{"b":{"const":2}}}]}"#;
    let errors = validation_errors(&wrk, "a,b\n8,9\n", schema);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].ends_with("is not valid under any of the schemas listed in the 'anyOf' keyword"),
        "{errors:?}"
    );
}

#[test]
fn validate_repeated_ref_to_a_typed_definition() {
    // the definition's `type` decides each branch that refers to it, not only the first
    let wrk = Workdir::new("validate_repeated_ref_to_a_typed_definition");
    let schema = schema_with(
        r##"{"c":{"anyOf":[{"$ref":"#/$defs/s"},{"$ref":"#/$defs/s","enum":["NA",0]}]}}"##,
        r#"{"s":{"type":"string"}}"#,
    );
    assert!(validation_errors(&wrk, "c\n42\n", &schema).is_empty());
}

#[test]
fn validate_masks_values_beside_coded_values() {
    let wrk = Workdir::new("validate_masks_values_beside_coded_values");
    wrk.create_from_string("data.csv", "c\n987\n");
    wrk.create_from_string(
        "schema.json",
        &schema_with(r#"{"c":{"oneOf":[{"const":1,"title":"Active"}]}}"#, "{}"),
    );
    let mut cmd = wrk.command("validate");
    cmd.args(["--mask-values", "data.csv", "schema.json"]);
    wrk.assert_err(&mut cmd);
    let report = std::fs::read_to_string(wrk.path("data.csv.validation-errors.tsv")).unwrap();
    assert!(
        report.contains("1\tc\tvalue is not one of 1 (Active)"),
        "{report}"
    );
}

/// Run `validate data.csv schema.json`, expecting it to fail, and return its stderr.
fn validate_stderr(wrk: &Workdir, csv: &str, schema: &str) -> String {
    wrk.create_from_string("data.csv", csv);
    wrk.create_from_string("schema.json", schema);
    let mut cmd = wrk.command("validate");
    cmd.args(["data.csv", "schema.json"]);
    let output = wrk.output(&mut cmd);
    assert!(!output.status.success(), "{output:?}");
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn validate_unique_combined_with_rejects_unknown_columns() {
    // a misspelled name or a bad index was skipped silently, narrowing the uniqueness check
    let wrk = Workdir::new("validate_unique_combined_with_rejects_unknown_columns");
    let csv = "name,email\na,x\nb,y\n";
    let schema = |cols: &str| {
        format!(
            r#"{{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{{}},"uniqueCombinedWith":{cols}}}"#
        )
    };

    let stderr = validate_stderr(&wrk, csv, &schema(r#"["name", "emial"]"#));
    assert!(
        stderr.contains(r#"'uniqueCombinedWith' column "emial" is not in the CSV header"#),
        "{stderr}"
    );
    let stderr = validate_stderr(&wrk, csv, &schema("[0, 2]"));
    assert!(
        stderr
            .contains("'uniqueCombinedWith' column index 2 is out of range: the CSV has 2 columns"),
        "{stderr}"
    );
}

#[test]
fn validate_unique_combined_with_index_past_duplicate_headers() {
    // index N walked the row's members, one per distinct header name, so with an earlier
    // header repeated it read the wrong field (here, none: every row then "duplicated" the
    // empty combination)
    let wrk = Workdir::new("validate_unique_combined_with_index_past_duplicate_headers");
    let schema = |cols: &str| {
        format!(
            r#"{{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{{}},"uniqueCombinedWith":{cols}}}"#
        )
    };

    assert!(validation_errors(&wrk, "a,a,b\n1,2,x\n1,3,y\n1,4,z\n", &schema("[2]")).is_empty());
    assert_eq!(
        validation_errors(&wrk, "a,a,b\n1,2,x\n1,3,x\n", &schema("[2]")),
        ["2\t\tCombination of values for columns 2 is not unique"]
    );

    // index 0 is a header that column 1 repeats: its values are not in the row, so say so
    let stderr = validate_stderr(&wrk, "a,a,b\n1,2,x\n", &schema("[0]"));
    assert!(
        stderr.contains(r#"column index 0 is "a", a header name that a later column repeats"#),
        "{stderr}"
    );
}

#[test]
fn validate_dynamicenum_column_index_out_of_range() {
    // an index past the lookup table's last column left the set empty, failing every row
    let wrk = Workdir::new("validate_dynamicenum_column_index_out_of_range");
    wrk.create_from_string("lookup.csv", "code\nx\n");
    let stderr = validate_stderr(
        &wrk,
        "name\nx\n",
        r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"name":{"type":"string","dynamicEnum":"lookup.csv|3"}}}"#,
    );
    assert!(
        stderr.contains(
            "dynamicEnum column index 3 is out of range: the lookup table has 1 column(s)"
        ),
        "{stderr}"
    );
}

#[test]
fn validate_schema_url_without_json_extension_is_a_schema() {
    // a schema URL whose path doesn't end in `.json` (a query string here) fell back to
    // RFC 4180 mode without a word; it must be fetched as the schema (unreachable here)
    let wrk = Workdir::new("validate_schema_url_without_json_extension_is_a_schema");
    wrk.create_from_string("data.csv", "a\n1\n");
    let mut cmd = wrk.command("validate");
    cmd.args([
        "data.csv",
        "http://127.0.0.1:1/schema.json?raw=1",
        "--timeout",
        "2",
    ]);
    let output = wrk.output(&mut cmd);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{output:?}");
    assert!(stderr.contains("Unable to retrieve JSONschema"), "{stderr}");
}

/// Validates `rows` against a `pattern` and returns the rows written to the `.valid` file.
fn rows_matching_pattern(test_name: &str, pattern: &str, rows: &[&str]) -> Vec<String> {
    let wrk = Workdir::new(test_name);
    wrk.create_from_string("data.csv", &format!("a\n{}\n", rows.join("\n")));
    let schema = serde_json::json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object",
        "properties": {"a": {"type": "string", "pattern": pattern}}
    });
    wrk.create_from_string("schema.json", &schema.to_string());

    let mut cmd = wrk.command("validate");
    cmd.args(["data.csv", "schema.json"]);
    let output = wrk.output(&mut cmd);
    let stderr = String::from_utf8_lossy(&output.stderr);
    // some rows must fail, or no `.valid` file is written
    assert!(stderr.contains("records invalid"), "{pattern}: {stderr}");

    let valid: String = wrk.from_str(&wrk.path("data.csv.valid"));
    valid.lines().skip(1).map(str::to_string).collect()
}

#[test]
fn validate_pattern_ecma_any_char_class() {
    // `[^]` is ECMA 262 for any character; it failed to compile before jsonschema 0.67
    let valid = rows_matching_pattern(
        "validate_pattern_ecma_any_char_class",
        "^x[^]y$",
        &["x-y", "xy", "x😀y"],
    );
    assert_eq!(valid, ["x-y", "x😀y"]);
}

#[test]
fn validate_pattern_surrogate_pair_escape() {
    // a surrogate pair escape is one character; it failed to compile before jsonschema 0.67
    let valid = rows_matching_pattern(
        "validate_pattern_surrogate_pair_escape",
        r"^\uD83D\uDE00$",
        &["😀", "😁", "x"],
    );
    assert_eq!(valid, ["😀"]);
}

#[test]
fn validate_pattern_class_range_escape_then_double_hyphen() {
    // `--a` is the range `-` to `a`, which holds `_` and `[`. Before jsonschema 0.67 it was
    // read as a class difference, so those rows were wrongly reported as invalid.
    let valid = rows_matching_pattern(
        "validate_pattern_class_range_escape_then_double_hyphen",
        r"^[a-\x7A--a]+$",
        &["foo", "_", "[", "~"],
    );
    assert_eq!(valid, ["foo", "_", "["]);
}

#[test]
fn validate_pattern_ecma_empty_char_class() {
    // `[]` is ECMA 262 for no character; it failed to compile before jsonschema 0.67
    let valid = rows_matching_pattern(
        "validate_pattern_ecma_empty_char_class",
        "^(?:x|[])$",
        &["x", "y", "[]"],
    );
    assert_eq!(valid, ["x"]);
}

#[test]
fn validate_schema_subcommand_warns_about_dead_and_no_op_rules() {
    let wrk = Workdir::new("validate_schema_subcommand_warns_about_dead_and_no_op_rules");
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "required": ["zip"],
            "properties": {
                "age": { "type": "integer", "minimum": 100, "maximum": 10 },
                "zip": { "type": "string", "maxLength": 4, "enum": ["10001", "10002"] },
                "note": { "type": "string", "minLength": 0, "pattern": ".*" }
            }
        }"#,
    );

    let mut cmd = wrk.command("validate");
    cmd.arg("schema").arg("schema.json");
    // warnings only: the schema is valid, so the exit code stays 0
    let got = wrk.stderr_on_success(&mut cmd);
    assert_eq!(
        got,
        r#"No row can pass this JSON Schema. Check "type", "properties", "required".
No value can satisfy "/properties/age". Check "minimum", "maximum".
No value can satisfy "/properties/zip". Check "type", "enum", "maxLength".
These rules accept every value, so they check nothing: "/properties/note/minLength", "/properties/note/pattern".
Valid JSON Schema.
"#
    );

    let mut cmd = wrk.command("validate");
    cmd.arg("schema").arg("--quiet").arg("schema.json");
    assert_eq!(wrk.stderr_on_success(&mut cmd), "");
}

#[test]
fn validate_schema_subcommand_warns_about_nullable_columns() {
    // `qsv schema` marks columns with empty cells as nullable and every column as required. Rows
    // with an empty cell can pass, so "No row can pass" would be wrong here.
    let wrk = Workdir::new("validate_schema_subcommand_warns_about_nullable_columns");
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "required": ["age", "zip", "empty", "ok"],
            "properties": {
                "age": { "type": ["integer", "null"], "minimum": 100, "maximum": 10 },
                "zip": { "type": ["string", "null"], "maxLength": 4, "enum": [null, "10001"] },
                "empty": { "type": ["null"] },
                "ok": { "type": ["integer", "null"], "minimum": 1, "enum": [null, 1, 2] }
            }
        }"#,
    );
    let mut cmd = wrk.command("validate");
    cmd.arg("schema").arg("schema.json");
    assert_eq!(
        wrk.stderr_on_success(&mut cmd),
        r#"Only empty cells can satisfy "/properties/age". Check "minimum", "maximum".
Only empty cells can satisfy "/properties/zip". Check "type", "enum", "maxLength".
Valid JSON Schema.
"#
    );
}

#[test]
fn validate_schema_subcommand_warns_without_root_type() {
    // rows are always objects, so this rejects every one of them even though it accepts `1`
    let wrk = Workdir::new("validate_schema_subcommand_warns_without_root_type");
    wrk.create_from_string(
        "schema.json",
        r#"{
            "required": ["age"],
            "properties": {
                "age": { "type": "integer", "minimum": 100, "maximum": 10 },
                "score": { "type": "number", "anyOf": [{ "minimum": 0 }, { "maximum": 100 }] }
            }
        }"#,
    );
    let mut cmd = wrk.command("validate");
    cmd.arg("schema").arg("schema.json");
    assert_eq!(
        wrk.stderr_on_success(&mut cmd),
        r#"No row can pass this JSON Schema. Check "properties", "required".
No value can satisfy "/properties/age". Check "minimum", "maximum".
These rules accept every value, so they check nothing: "/properties/score/anyOf".
Valid JSON Schema.
"#
    );
}

#[test]
fn validate_schema_subcommand_no_warnings_for_deliberate_rules() {
    // `false` forbids on purpose, `true`/`[]` spell out defaults, and qsv's own keywords and
    // formats do check values
    let wrk = Workdir::new("validate_schema_subcommand_no_warnings_for_deliberate_rules");
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "required": [],
            "additionalProperties": false,
            "uniqueCombinedWith": ["state", "fee"],
            "properties": {
                "state": { "dynamicEnum": "states.csv" },
                "fee": { "type": "string", "format": "currency" },
                "legacy": false,
                "any": { "description": "anything goes" },
                "list": { "type": "array", "uniqueItems": false, "items": true }
            }
        }"#,
    );
    for extra_args in [&[][..], &["--no-format-validation"], &["--fancy-regex"]] {
        let mut cmd = wrk.command("validate");
        cmd.arg("schema").args(extra_args).arg("schema.json");
        assert_eq!(
            wrk.stderr_on_success(&mut cmd),
            "Valid JSON Schema.\n",
            "{extra_args:?}"
        );
    }
}

// qsvdp has no `schema` command
#[cfg(not(feature = "datapusher_plus"))]
#[test]
fn validate_schema_subcommand_no_warnings_for_generated_schema() {
    let wrk = Workdir::new("validate_schema_subcommand_no_warnings_for_generated_schema");
    wrk.create_from_string("data.csv", "id,note\n1,abc\n2,\n3,de\n");
    let mut cmd = wrk.command("schema");
    cmd.arg("data.csv").args(["--enum-threshold", "0"]);
    wrk.assert_success(&mut cmd);

    let mut cmd = wrk.command("validate");
    cmd.arg("schema").arg("data.csv.schema.json");
    assert_eq!(wrk.stderr_on_success(&mut cmd), "Valid JSON Schema.\n");
}

#[test]
fn validate_pattern_word_boundary_is_ascii() {
    // ECMA 262 word characters are ASCII only. jsonschema < 0.68 counted `é` as one with the
    // default regex engine, so `\b` did not match between `f` and `é`.
    let wrk = Workdir::new("validate_pattern_word_boundary_is_ascii").flexible(true);
    wrk.create("data.csv", vec![svec!["n"], svec!["café"], svec!["cafe"]]);
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": { "n": { "type": "string", "pattern": "^caf\\b" } }
        }"#,
    );
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");
    wrk.output(&mut cmd);
    let valid: Vec<Vec<String>> = wrk.read_csv("data.csv.valid");
    assert_eq!(valid, vec![svec!["café"]]);
}

#[test]
fn validate_pattern_properties_non_word_boundary_is_ascii() {
    // `\B` in a patternProperties name matches the column `cafe`, but no longer `café`
    let wrk = Workdir::new("validate_pattern_properties_non_word_boundary_is_ascii").flexible(true);
    wrk.create(
        "data.csv",
        vec![svec!["café", "cafe"], svec!["y", "x"], svec!["x", "y"]],
    );
    wrk.create_from_string(
        "schema.json",
        r#"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {},
            "patternProperties": { "^caf\\B": { "const": "x" } }
        }"#,
    );
    let mut cmd = wrk.command("validate");
    cmd.arg("data.csv").arg("schema.json");
    wrk.output(&mut cmd);
    let valid: Vec<Vec<String>> = wrk.read_csv("data.csv.valid");
    assert_eq!(valid, vec![svec!["y", "x"]]);
}
