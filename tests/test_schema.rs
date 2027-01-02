#![cfg(target_family = "unix")]
use std::{
    io::{Seek, SeekFrom},
    path::Path,
    process::Stdio,
};

use assert_json_diff::assert_json_eq;
use serde_json::Value;
use serial_test::file_serial;

use crate::workdir::Workdir;

#[test]
#[file_serial]
fn generate_schema_with_defaults_and_validate_trim_with_no_errors() {
    // create workspace and invoke schema command with value constraints flag
    let wrk = Workdir::new("fn generate_schema_with_defaults_and_validate_trim_with_no_errors")
        .flexible(true);
    wrk.clear_contents().unwrap();

    // copy csv file to workdir
    let csv = wrk.load_test_resource("adur-public-toilets.csv");
    wrk.create_from_string("adur-public-toilets.csv", &csv);

    // run schema command with value constraints option
    let mut cmd = wrk.command("schema");
    cmd.arg("adur-public-toilets.csv");
    wrk.assert_success(&mut cmd);

    // load output schema file
    let output_schema_string: String =
        wrk.from_str(&wrk.path("adur-public-toilets.csv.schema.json"));
    let output_schema_json =
        serde_json::from_str(&output_schema_string).expect("parse schema json");

    // make sure it's a valid JSON Schema by compiling with jsonschema library
    jsonschema::Validator::options()
        .build(&output_schema_json)
        .expect("valid JSON Schema");

    // diff output json with expected json
    let expected_schema: String =
        wrk.load_test_resource("adur-public-toilets.csv.schema-default.expected.json");
    let expected_schema_json: Value = serde_json::from_str(&expected_schema).unwrap();
    assert_json_eq!(expected_schema_json, output_schema_json);

    // invoke validate command from schema created above
    let mut cmd3 = wrk.command("validate");
    cmd3.arg("adur-public-toilets.csv");
    cmd3.arg("--trim");
    cmd3.arg("adur-public-toilets.csv.schema.json");
    // NB: assert on cmd3. This used to run `cmd` (the SCHEMA command) a second
    // time down below, so `validate --trim`'s own exit status went unasserted.
    wrk.assert_success(&mut cmd3);

    // not expecting any invalid rows, so confirm there are NO output files generated
    let validation_error_path = &wrk.path("adur-public-toilets.csv.validation-errors.tsv");
    // println!("not expecting validation error file at: {validation_error_path:?}");
    assert!(!Path::new(validation_error_path).exists());
    assert!(!Path::new(&wrk.path("adur-public-toilets.csv.valid")).exists());
    assert!(!Path::new(&wrk.path("adur-public-toilets.csv.invalid")).exists());
}

#[test]
#[file_serial]
fn generate_schema_with_optional_flags_notrim_and_validate_with_errors_s390x() {
    // create workspace and invoke schema command with value constraints flag
    let wrk = Workdir::new("generate_schema_with_optional_flags_notrim_and_validate_with_errors")
        .flexible(true);
    wrk.clear_contents().unwrap();

    // copy csv file to workdir
    let csv = wrk.load_test_resource("adur-public-toilets.csv");
    wrk.create_from_string("adur-public-toilets.csv", &csv);

    // run schema command with value constraints option
    let mut cmd = wrk.command("schema");
    cmd.arg("adur-public-toilets.csv");
    cmd.arg("--enum-threshold");
    cmd.arg("13");
    cmd.arg("--pattern-columns");
    cmd.arg("ReportEmail,OpeningHours");
    cmd.arg("--strict-dates");
    wrk.output(&mut cmd);

    // load output schema file
    let output_schema_string: String =
        wrk.from_str(&wrk.path("adur-public-toilets.csv.schema.json"));
    let output_schema_json =
        serde_json::from_str(&output_schema_string).expect("parse schema json");

    // make sure it's a valid JSON Schema by compiling with jsonschema library
    jsonschema::Validator::options()
        .build(&output_schema_json)
        .expect("valid JSON Schema");

    // diff output json with expected json
    let expected_schema: String =
        wrk.load_test_resource("adur-public-toilets.csv.schema-strict.expected.json");
    let expected_schema_json: Value = serde_json::from_str(&expected_schema).unwrap();
    assert_json_eq!(expected_schema_json, output_schema_json);

    // invoke validate command from schema created above
    let mut cmd3 = wrk.command("validate");
    cmd3.arg("adur-public-toilets.csv");
    cmd3.arg("adur-public-toilets.csv.schema.json");
    wrk.assert_err(&mut cmd3);

    // validation report
    let validation_errors_expected = r#"row_number	field	error
1	OpeningHours	"S = 09:00 - 21:00 W = 09:00 - 17:00 " is not one of null, "09.00 - 17.00" or 3 other candidates
2	ExtractDate	"07/07/2014 00:00" is not a "date"
3	ExtractDate	"2014-07-07 00:00" is not a "date"
4	ExtractDate	"07/07/2014 00:00" is not a "date"
5	ExtractDate	"07/07/2014 00:00" is not a "date"
6	ExtractDate	"07/07/2014 00:00" is not a "date"
7	ExtractDate	"07/07/2014 00:00" is not a "date"
8	ExtractDate	"07/07/2014 00:00" is not a "date"
9	ExtractDate	"07/07/2014 00:00" is not a "date"
10	ExtractDate	"07/07/2014 00:00" is not a "date"
11	ExtractDate	"07/07/2014 00:00" is not a "date"
12	ExtractDate	"07/07/2014 00:00" is not a "date"
13	ExtractDate	"07/07/2014 00:00" is not a "date"
14	ExtractDate	"07/07/2014 00:00" is not a "date"
15	ExtractDate	"07/07/2014 00:00" is not a "date"
"#;

    // expecting invalid rows, so confirm there ARE output files generated
    let validation_error_path = &wrk.path("adur-public-toilets.csv.validation-errors.tsv");
    // println!("expecting validation error file at: {validation_error_path:?}");

    assert!(Path::new(validation_error_path).exists());
    assert!(Path::new(&wrk.path("adur-public-toilets.csv.valid")).exists());
    assert!(Path::new(&wrk.path("adur-public-toilets.csv.invalid")).exists());

    // check validation error output
    let validation_error_output: String =
        wrk.from_str(&wrk.path("adur-public-toilets.csv.validation-errors.tsv"));

    assert!(!validation_error_output.is_empty());

    assert_eq!(
        validation_errors_expected.to_string(),
        validation_error_output
    );
}

#[test]
#[file_serial]
fn generate_schema_with_optional_flags_trim_and_validate_with_errors_s390x() {
    // create workspace and invoke schema command with value constraints flag
    let wrk = Workdir::new("generate_schema_with_optional_flags_trim_and_validate_with_errors")
        .flexible(true);
    wrk.clear_contents().unwrap();

    // copy csv file to workdir
    let csv = wrk.load_test_resource("adur-public-toilets.csv");
    wrk.create_from_string("adur-public-toilets.csv", &csv);

    // run schema command with value constraints option
    let mut cmd = wrk.command("schema");
    cmd.arg("adur-public-toilets.csv");
    cmd.arg("--enum-threshold");
    cmd.arg("13");
    cmd.arg("--pattern-columns");
    cmd.arg("ReportEmail,OpeningHours");
    cmd.arg("--strict-dates");
    wrk.output(&mut cmd);

    // load output schema file
    let output_schema_string: String =
        wrk.from_str(&wrk.path("adur-public-toilets.csv.schema.json"));
    let output_schema_json =
        serde_json::from_str(&output_schema_string).expect("parse schema json");

    // make sure it's a valid JSON Schema by compiling with jsonschema library
    jsonschema::Validator::options()
        .build(&output_schema_json)
        .expect("valid JSON Schema");

    // diff output json with expected json
    let expected_schema: String =
        wrk.load_test_resource("adur-public-toilets.csv.schema-strict.expected.json");
    let expected_schema_json: Value = serde_json::from_str(&expected_schema).unwrap();
    assert_json_eq!(expected_schema_json, output_schema_json);

    // invoke validate command from schema created above
    let mut cmd3 = wrk.command("validate");
    cmd3.arg("adur-public-toilets.csv");
    cmd3.arg("--trim");
    cmd3.arg("adur-public-toilets.csv.schema.json");
    wrk.assert_err(&mut cmd3);

    // validation report
    let validation_errors_expected = r#"row_number	field	error
2	ExtractDate	"07/07/2014 00:00" is not a "date"
3	ExtractDate	"2014-07-07 00:00" is not a "date"
4	ExtractDate	"07/07/2014 00:00" is not a "date"
5	ExtractDate	"07/07/2014 00:00" is not a "date"
6	ExtractDate	"07/07/2014 00:00" is not a "date"
7	ExtractDate	"07/07/2014 00:00" is not a "date"
8	ExtractDate	"07/07/2014 00:00" is not a "date"
9	ExtractDate	"07/07/2014 00:00" is not a "date"
10	ExtractDate	"07/07/2014 00:00" is not a "date"
11	ExtractDate	"07/07/2014 00:00" is not a "date"
12	ExtractDate	"07/07/2014 00:00" is not a "date"
13	ExtractDate	"07/07/2014 00:00" is not a "date"
14	ExtractDate	"07/07/2014 00:00" is not a "date"
15	ExtractDate	"07/07/2014 00:00" is not a "date"
"#;

    // expecting invalid rows, so confirm there ARE output files generated
    let validation_error_path = &wrk.path("adur-public-toilets.csv.validation-errors.tsv");
    // println!("expecting validation error file at: {validation_error_path:?}");

    assert!(Path::new(validation_error_path).exists());
    assert!(Path::new(&wrk.path("adur-public-toilets.csv.valid")).exists());
    assert!(Path::new(&wrk.path("adur-public-toilets.csv.invalid")).exists());

    // check validation error output
    let validation_error_output: String =
        wrk.from_str(&wrk.path("adur-public-toilets.csv.validation-errors.tsv"));

    assert!(!validation_error_output.is_empty());

    assert_eq!(
        validation_errors_expected.to_string(),
        validation_error_output
    );
}

#[test]
#[file_serial]
fn generate_schema_with_defaults_to_stdout() {
    // create workspace and invoke schema command with value constraints flag
    let wrk = Workdir::new("generate_schema_with_defaults_to_stdout").flexible(true);
    wrk.clear_contents().unwrap();

    // copy csv file to workdir
    let csv = wrk.load_test_resource("adur-public-toilets.csv");
    wrk.create_from_string("adur-public-toilets.csv", &csv);

    // run schema command
    let mut cmd = wrk.command("schema");
    cmd.arg("adur-public-toilets.csv");
    wrk.assert_success(&mut cmd);

    // load output schema file
    let output_schema_string: String =
        wrk.from_str(&wrk.path("adur-public-toilets.csv.schema.json"));
    let output_schema_json: Value =
        serde_json::from_str(&output_schema_string).expect("parse schema json");

    // diff output json with expected json
    let expected_schema: String =
        wrk.load_test_resource("adur-public-toilets.csv.schema-default.expected.json");
    let expected_schema_json: Value = serde_json::from_str(&expected_schema).unwrap();

    assert_json_eq!(expected_schema_json, output_schema_json);
}

#[test]
#[file_serial]
fn generate_schema_with_const_and_enum_constraints() {
    // create workspace and invoke schema command with value constraints flag
    let wrk = Workdir::new("generate_schema_with_const_and_enum_constraints").flexible(true);
    wrk.clear_contents().unwrap();

    let csv = "first,second,const_col,enum_col
1,r1,const,alpha
2,r2,const,beta
3,r3,const,charlie
4,r4,const,delta
5,r5,const,echo
6,r6,const,foxtrot
7,r7,const,echo
8,r8,const,delta
9,r9,const,charlie
";

    wrk.create_from_string("enum_const_test.csv", csv);

    // run schema command with value constraints option
    let mut cmd = wrk.command("schema");
    cmd.arg("enum_const_test.csv");
    // enum_col has 6 distinct values (enum), first & second have 9 (no enum)
    cmd.arg("--enum-threshold");
    cmd.arg("6");

    wrk.assert_success(&mut cmd);

    // load output schema file
    let output_schema_string: String = wrk.from_str(&wrk.path("enum_const_test.csv.schema.json"));
    let output_schema_json =
        serde_json::from_str(&output_schema_string).expect("parse schema json");

    // make sure it's a valid JSON Schema by compiling with jsonschema library
    jsonschema::Validator::options()
        .build(&output_schema_json)
        .expect("valid JSON Schema");

    let expected_schema = r#"{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "JSON Schema for enum_const_test.csv",
  "description": "Inferred JSON Schema with `qsv schema enum_const_test.csv --enum-threshold 6`",
  "type": "object",
  "properties": {
    "first": {
      "description": "first column from enum_const_test.csv",
      "minimum": 1,
      "maximum": 9,
      "type": [
        "integer"
      ]
    },
    "second": {
      "description": "second column from enum_const_test.csv",
      "minLength": 2,
      "maxLength": 2,
      "type": [
        "string"
      ]
    },
    "const_col": {
      "description": "const_col column from enum_const_test.csv",
      "minLength": 5,
      "maxLength": 5,
      "type": [
        "string"
      ],
      "const": "const"
    },
    "enum_col": {
      "description": "enum_col column from enum_const_test.csv",
      "minLength": 4,
      "maxLength": 7,
      "type": [
        "string"
      ],
      "enum": [
        "alpha",
        "beta",
        "charlie",
        "delta",
        "echo",
        "foxtrot"
      ]
    }
  },
  "required": [
    "first",
    "second",
    "const_col",
    "enum_col"
  ]
}"#;

    assert_eq!(output_schema_string, expected_schema);
}

fn schema_properties(wrk: &Workdir, schema_file: &str) -> serde_json::Map<String, Value> {
    let schema_string: String = wrk.from_str(&wrk.path(schema_file));
    let schema_json: Value = serde_json::from_str(&schema_string).unwrap();
    schema_json["properties"].as_object().unwrap().clone()
}

// #4829: when no column was at or under --enum-threshold, every column got an exhaustive enum
#[test]
#[file_serial]
fn generate_schema_enum_threshold_all_columns_above() {
    let wrk = Workdir::new("generate_schema_enum_threshold_all_columns_above");
    let mut csv = String::from("id,txt,k\n");
    for i in 1..=80 {
        csv.push_str(&format!("{i},v{i},K\n"));
    }
    wrk.create_from_string("high_card.csv", &csv);

    // without a constant column nothing is selected for cmd::frequency at all, which used to
    // fall through to "select all columns"
    let mut csv_no_const = String::from("id,txt\n");
    for i in 1..=80 {
        csv_no_const.push_str(&format!("{i},v{i}\n"));
    }
    wrk.create_from_string("high_card_only.csv", &csv_no_const);

    for threshold in ["1", "50"] {
        let mut cmd = wrk.command("schema");
        cmd.arg("high_card_only.csv")
            .args(["--enum-threshold", threshold]);
        wrk.assert_success(&mut cmd);

        let props = schema_properties(&wrk, "high_card_only.csv.schema.json");
        assert!(!props["id"].as_object().unwrap().contains_key("enum"));
        assert!(!props["txt"].as_object().unwrap().contains_key("enum"));

        let mut validate = wrk.command("validate");
        validate.args(["high_card_only.csv", "high_card_only.csv.schema.json"]);
        wrk.assert_success(&mut validate);

        let mut cmd = wrk.command("schema");
        cmd.arg("high_card.csv")
            .args(["--enum-threshold", threshold]);
        wrk.assert_success(&mut cmd);

        let props = schema_properties(&wrk, "high_card.csv.schema.json");
        assert!(!props["id"].as_object().unwrap().contains_key("enum"));
        assert!(!props["txt"].as_object().unwrap().contains_key("enum"));
        assert_eq!(props["k"]["const"], "K");
        assert!(!props["k"].as_object().unwrap().contains_key("enum"));
    }
}

// #4829: with at least one low cardinality column, constant columns lost their const
#[test]
#[file_serial]
fn generate_schema_enum_threshold_mixed_cardinality_keeps_const() {
    let wrk = Workdir::new("generate_schema_enum_threshold_mixed_cardinality_keeps_const");
    let mut csv = String::from("id,k,cat\n");
    for i in 1..=80 {
        csv.push_str(&format!("{i},K,c{}\n", i % 3));
    }
    wrk.create_from_string("mixed.csv", &csv);

    let mut cmd = wrk.command("schema");
    cmd.arg("mixed.csv");
    wrk.assert_success(&mut cmd);

    let props = schema_properties(&wrk, "mixed.csv.schema.json");
    assert!(!props["id"].as_object().unwrap().contains_key("enum"));
    assert_eq!(props["k"]["const"], "K");
    assert_eq!(props["cat"]["enum"], serde_json::json!(["c0", "c1", "c2"]));

    let mut validate = wrk.command("validate");
    validate.args(["mixed.csv", "mixed.csv.schema.json"]);
    wrk.assert_success(&mut validate);
}

// #4829: with a low cardinality column present, --strict-formats skipped high cardinality
// String columns
#[test]
#[file_serial]
fn generate_schema_strict_formats_high_cardinality_column() {
    let wrk = Workdir::new("generate_schema_strict_formats_high_cardinality_column");
    let mut csv = String::from("cat,email\n");
    for i in 1..=80 {
        csv.push_str(&format!("c{},user{i}@example.com\n", i % 3));
    }
    wrk.create_from_string("emails.csv", &csv);

    let mut cmd = wrk.command("schema");
    cmd.arg("emails.csv").arg("--strict-formats");
    wrk.assert_success(&mut cmd);

    let props = schema_properties(&wrk, "emails.csv.schema.json");
    assert_eq!(props["email"]["format"], "email");
    assert!(!props["email"].as_object().unwrap().contains_key("enum"));
    assert!(props["cat"].as_object().unwrap().contains_key("enum"));
}

// #4829: stats cardinality is case-sensitive, so with --ignore-case a column can be
// under --enum-threshold only after case folding
#[test]
#[file_serial]
fn generate_schema_ignore_case_enum_threshold() {
    let wrk = Workdir::new("generate_schema_ignore_case_enum_threshold");
    wrk.create_from_string(
        "case.csv",
        "flag,name,g,n\nYes,Mark,x,a\nyes,John,y,\nNo,Bob,x,b\nno,Mary,y,a\nYES,Ann,x,b\n",
    );

    let mut cmd = wrk.command("schema");
    cmd.arg("case.csv")
        .args(["--enum-threshold", "2"])
        .arg("--ignore-case");
    wrk.assert_success(&mut cmd);

    // with --ignore-case, String enums are written as case-insensitive patterns
    let props = schema_properties(&wrk, "case.csv.schema.json");
    // flag: 5 distinct values, 2 once case-folded
    assert_eq!(props["flag"]["pattern"], "^(?i:no|yes)$");
    assert!(!props["flag"].as_object().unwrap().contains_key("enum"));
    assert!(!props["name"].as_object().unwrap().contains_key("pattern"));
    assert_eq!(props["g"]["pattern"], "^(?i:x|y)$");
    // n: a, b and an empty value - cardinality 3 with or without --ignore-case
    assert!(!props["n"].as_object().unwrap().contains_key("pattern"));

    let mut validate = wrk.command("validate");
    validate.args(["case.csv", "case.csv.schema.json"]);
    wrk.assert_success(&mut validate);
}

// --ignore-case enum/const values are case-folded, and `validate` is case-sensitive, so they
// used to reject the source data. They are now written as case-insensitive regex patterns.
#[test]
#[file_serial]
fn generate_schema_ignore_case_patterns_validate_source() {
    let wrk = Workdir::new("generate_schema_ignore_case_patterns_validate_source");
    wrk.create_from_string(
        "case.csv",
        "flag,k,sym,num\nTrue,Kx,A.b|(c),1\ntrue,Kx,a.B|(C),2\nFalse,Kx,[x]^$*+?{1},1\nfalse,Kx,,\
         2\nTRUE,Kx,A.b|(c),1\n",
    );

    let mut cmd = wrk.command("schema");
    cmd.arg("case.csv")
        .args(["--enum-threshold", "3"])
        .arg("--ignore-case");
    wrk.assert_success(&mut cmd);

    let props = schema_properties(&wrk, "case.csv.schema.json");
    assert_eq!(props["flag"]["pattern"], "^(?i:false|true)$");
    assert!(!props["flag"].as_object().unwrap().contains_key("enum"));
    // const
    assert_eq!(props["k"]["pattern"], "^(?i:kx)$");
    assert!(!props["k"].as_object().unwrap().contains_key("const"));
    // regex metacharacters are escaped; the empty value is allowed by the "null" type
    assert_eq!(
        props["sym"]["pattern"],
        r"^(?i:\[x\]\^\$\*\+\?\{1\}|a\.b\|\(c\))$"
    );
    assert!(
        props["sym"]["type"]
            .as_array()
            .unwrap()
            .contains(&Value::String("null".to_string()))
    );
    // integer enums are not case-folded, so they stay enums
    assert_eq!(props["num"]["enum"], serde_json::json!([1, 2]));

    let mut validate = wrk.command("validate");
    validate.args(["case.csv", "case.csv.schema.json"]);
    wrk.assert_success(&mut validate);

    // still rejects other values, and the escaped "." only matches a literal dot
    wrk.create_from_string("bad.csv", "flag,k,sym,num\nmaybe,KX,aXb|(c),1\n");
    let mut validate_bad = wrk.command("validate");
    validate_bad.args(["bad.csv", "case.csv.schema.json"]);
    wrk.assert_err(&mut validate_bad);
    let errors: String = wrk.from_str(&wrk.path("bad.csv.validation-errors.tsv"));
    assert!(errors.contains("\"maybe\" does not match"));
    assert!(errors.contains("\"aXb|(c)\" does not match"));
    assert!(!errors.contains("\"KX\""));
}

// only ECMA-262 syntax characters are escaped: `\-`, `\#`, `\&` and `\~` (as regex::escape
// writes them) are invalid in ECMA-262 unicode mode, so e.g. AJV failed to compile the schema
#[test]
#[file_serial]
fn generate_schema_ignore_case_patterns_portable_escapes() {
    let wrk = Workdir::new("generate_schema_ignore_case_patterns_portable_escapes");
    wrk.create_from_string(
        "punct.csv",
        "flag,k\nTrue,K-x#&~ /\ntrue,K-x#&~ /\nfalse,K-x#&~ /\n",
    );

    let mut cmd = wrk.command("schema");
    cmd.arg("punct.csv")
        .args(["--enum-threshold", "3"])
        .arg("--ignore-case");
    wrk.assert_success(&mut cmd);

    let props = schema_properties(&wrk, "punct.csv.schema.json");
    assert_eq!(props["k"]["pattern"], "^(?i:k-x#&~ /)$");

    let mut validate = wrk.command("validate");
    validate.args(["punct.csv", "punct.csv.schema.json"]);
    wrk.assert_success(&mut validate);

    // the unescaped characters are still literals
    wrk.create_from_string("bad.csv", "flag,k\ntrue,K-y#&~ /\n");
    let mut validate_bad = wrk.command("validate");
    validate_bad.args(["bad.csv", "punct.csv.schema.json"]);
    wrk.assert_err(&mut validate_bad);
}

// `İ` lowercases to `i` + U+0307, which no case-insensitive regex maps back to `İ`, so the
// pattern accepts both. (See schema_unicode_lengths_with_ignore_case for a single-value
// İzmir column.)
#[test]
#[file_serial]
fn generate_schema_ignore_case_patterns_dotted_capital_i() {
    let wrk = Workdir::new("generate_schema_ignore_case_patterns_dotted_capital_i");
    wrk.create_from_string(
        "cities.csv",
        "id,city,g\n1,İzmir,x\n2,izmir,y\n3,Ankara,x\n4,ANKARA,y\n",
    );

    let mut cmd = wrk.command("schema");
    cmd.arg("cities.csv")
        .args(["--enum-threshold", "3"])
        .arg("--ignore-case");
    wrk.assert_success(&mut cmd);

    let props = schema_properties(&wrk, "cities.csv.schema.json");
    assert_eq!(
        props["city"]["pattern"],
        "^(?i:ankara|izmir|(?:i\u{307}|\u{130})zmir)$"
    );

    let mut validate = wrk.command("validate");
    validate.args(["cities.csv", "cities.csv.schema.json"]);
    wrk.assert_success(&mut validate);
}

#[test]
#[file_serial]
fn generate_schema_tsv_delimiter_detection_issue_2997() {
    // Test for issue #2997: schema command should correctly detect tab delimiter for TSV files
    // Previously, TSV files were parsed with comma delimiter, causing all columns to be
    // concatenated into a single property. This test ensures proper delimiter detection.
    let wrk = Workdir::new("generate_schema_tsv_delimiter_detection").flexible(true);
    wrk.clear_contents().unwrap();

    // Create TSV data from the GitHub issue #2997
    let tsv_data = "date\tcategory\tsub_category\tamount\tfrom\tto\tdescription\turl
2025-01-01\tSTART\tN/A\t3023.46\t-\t-\tBalance from 2024\tN/A
2025-01-28\tDEBIT\tTRADE\t-3023\tDeployer 0xb1\tVelodrome\tSell for USDC\thttps://optimistic.etherscan.io/tx/0x79e857395945f03a57454efcccdc5ca00430f5886018d71a9a137808a60fe7fc";

    wrk.create_from_string("test_data.tsv", tsv_data);

    // run schema command (without explicit delimiter - should auto-detect)
    let mut cmd = wrk.command("schema");
    cmd.arg("test_data.tsv");

    wrk.assert_success(&mut cmd);

    // load output schema file
    let output_schema_string: String = wrk.from_str(&wrk.path("test_data.tsv.schema.json"));
    let output_schema_json: Value =
        serde_json::from_str(&output_schema_string).expect("parse schema json");

    // make sure it's a valid JSON Schema by compiling with jsonschema library
    jsonschema::Validator::options()
        .build(&output_schema_json)
        .expect("valid JSON Schema");

    // Verify that the schema has separate properties for each column
    // (not a single concatenated property as in the bug report)
    let properties = output_schema_json["properties"].as_object().unwrap();

    // Should have 8 separate properties, one for each column
    assert_eq!(properties.len(), 8);

    // Verify each expected column exists as a separate property
    let expected_columns = [
        "date",
        "category",
        "sub_category",
        "amount",
        "from",
        "to",
        "description",
        "url",
    ];
    for column in expected_columns {
        assert!(
            properties.contains_key(column),
            "Missing column: {}",
            column
        );

        // Each property should have a proper description referencing the individual column
        let column_desc = properties[column]["description"].as_str().unwrap();
        assert!(
            column_desc.contains(&format!("{} column", column)),
            "Column '{}' description should reference the column name",
            column
        );
    }

    // Verify that there is NO concatenated property (the bug from #2997)
    let concatenated_key = "date\tcategory\tsub_category\tamount\tfrom\tto\tdescription\turl";
    assert!(
        !properties.contains_key(concatenated_key),
        "Should not have concatenated property key: {}",
        concatenated_key
    );

    // Verify required fields include all 8 columns
    let required_fields = output_schema_json["required"].as_array().unwrap();
    assert_eq!(required_fields.len(), 8);
    for column in expected_columns {
        assert!(
            required_fields
                .iter()
                .any(|v| v.as_str().unwrap() == column),
            "Required fields should include: {}",
            column
        );
    }
}

#[test]
#[file_serial]
fn generate_schema_with_strict_formats_email() {
    let wrk = Workdir::new("generate_schema_with_strict_formats_email").flexible(true);
    wrk.clear_contents().unwrap();

    let csv = "email
user1@example.com
user2@test.org
admin@company.co.uk
support@domain.net";

    wrk.create_from_string("emails.csv", csv);

    let mut cmd = wrk.command("schema");
    cmd.arg("emails.csv");
    cmd.arg("--strict-formats");

    wrk.assert_success(&mut cmd);

    let output_schema_string: String = wrk.from_str(&wrk.path("emails.csv.schema.json"));
    let output_schema_json: Value =
        serde_json::from_str(&output_schema_string).expect("parse schema json");

    jsonschema::Validator::options()
        .build(&output_schema_json)
        .expect("valid JSON Schema");

    let properties = output_schema_json["properties"].as_object().unwrap();
    let email_field = properties.get("email").unwrap();
    assert_eq!(email_field["format"], "email");
}

#[test]
#[file_serial]
fn generate_schema_with_strict_formats_hostname() {
    let wrk = Workdir::new("generate_schema_with_strict_formats_hostname").flexible(true);
    wrk.clear_contents().unwrap();

    let csv = "hostname
example.com
test.org
subdomain.example.com
host-name.co.uk";

    wrk.create_from_string("hostnames.csv", csv);

    let mut cmd = wrk.command("schema");
    cmd.arg("hostnames.csv");
    cmd.arg("--strict-formats");

    wrk.assert_success(&mut cmd);

    let output_schema_string: String = wrk.from_str(&wrk.path("hostnames.csv.schema.json"));
    let output_schema_json: Value =
        serde_json::from_str(&output_schema_string).expect("parse schema json");

    jsonschema::Validator::options()
        .build(&output_schema_json)
        .expect("valid JSON Schema");

    let properties = output_schema_json["properties"].as_object().unwrap();
    let hostname_field = properties.get("hostname").unwrap();
    assert_eq!(hostname_field["format"], "hostname");
}

#[test]
#[file_serial]
fn generate_schema_with_strict_formats_ipv4() {
    let wrk = Workdir::new("generate_schema_with_strict_formats_ipv4").flexible(true);
    wrk.clear_contents().unwrap();

    let csv = "ip_address
192.168.1.1
10.0.0.1
172.16.0.1
8.8.8.8";

    wrk.create_from_string("ipv4s.csv", csv);

    let mut cmd = wrk.command("schema");
    cmd.arg("ipv4s.csv");
    cmd.arg("--strict-formats");

    wrk.assert_success(&mut cmd);

    let output_schema_string: String = wrk.from_str(&wrk.path("ipv4s.csv.schema.json"));
    let output_schema_json: Value =
        serde_json::from_str(&output_schema_string).expect("parse schema json");

    jsonschema::Validator::options()
        .build(&output_schema_json)
        .expect("valid JSON Schema");

    let properties = output_schema_json["properties"].as_object().unwrap();
    let ip_field = properties.get("ip_address").unwrap();
    assert_eq!(ip_field["format"], "ipv4");
}

#[test]
#[file_serial]
fn generate_schema_with_strict_formats_ipv6() {
    let wrk = Workdir::new("generate_schema_with_strict_formats_ipv6").flexible(true);
    wrk.clear_contents().unwrap();

    let csv = "ip_address
2001:0db8:85a3:0000:0000:8a2e:0370:7334
2001:db8:85a3::8a2e:370:7334
::1
2001:db8::1";

    wrk.create_from_string("ipv6s.csv", csv);

    let mut cmd = wrk.command("schema");
    cmd.arg("ipv6s.csv");
    cmd.arg("--strict-formats");

    wrk.assert_success(&mut cmd);

    let output_schema_string: String = wrk.from_str(&wrk.path("ipv6s.csv.schema.json"));
    let output_schema_json: Value =
        serde_json::from_str(&output_schema_string).expect("parse schema json");

    jsonschema::Validator::options()
        .build(&output_schema_json)
        .expect("valid JSON Schema");

    let properties = output_schema_json["properties"].as_object().unwrap();
    let ip_field = properties.get("ip_address").unwrap();
    assert_eq!(ip_field["format"], "ipv6");
}

#[test]
#[file_serial]
fn generate_schema_with_strict_formats_mixed_values_no_format() {
    let wrk = Workdir::new("generate_schema_with_strict_formats_mixed").flexible(true);
    wrk.clear_contents().unwrap();

    // Mix of emails and non-emails - should not get format constraint
    let csv = "contact
user1@example.com
user2@test.org
not-an-email
admin@company.co.uk";

    wrk.create_from_string("mixed.csv", csv);

    let mut cmd = wrk.command("schema");
    cmd.arg("mixed.csv");
    cmd.arg("--strict-formats");

    wrk.assert_success(&mut cmd);

    let output_schema_string: String = wrk.from_str(&wrk.path("mixed.csv.schema.json"));
    let output_schema_json: Value =
        serde_json::from_str(&output_schema_string).expect("parse schema json");

    jsonschema::Validator::options()
        .build(&output_schema_json)
        .expect("valid JSON Schema");

    let properties = output_schema_json["properties"].as_object().unwrap();
    let contact_field = properties.get("contact").unwrap();
    // Should not have format constraint since not all values are emails
    assert!(contact_field.get("format").is_none());
}

#[test]
#[file_serial]
fn generate_schema_with_strict_formats_ipv4_precedence_over_hostname() {
    let wrk = Workdir::new("generate_schema_with_strict_formats_ipv4_precedence").flexible(true);
    wrk.clear_contents().unwrap();

    // IPv4 addresses should be detected before hostnames
    let csv = "address
192.168.1.1
10.0.0.1
172.16.0.1";

    wrk.create_from_string("ipv4_precedence.csv", csv);

    let mut cmd = wrk.command("schema");
    cmd.arg("ipv4_precedence.csv");
    cmd.arg("--strict-formats");

    wrk.assert_success(&mut cmd);

    let output_schema_string: String = wrk.from_str(&wrk.path("ipv4_precedence.csv.schema.json"));
    let output_schema_json: Value =
        serde_json::from_str(&output_schema_string).expect("parse schema json");

    jsonschema::Validator::options()
        .build(&output_schema_json)
        .expect("valid JSON Schema");

    let properties = output_schema_json["properties"].as_object().unwrap();
    let address_field = properties.get("address").unwrap();
    // Should be ipv4, not hostname
    assert_eq!(address_field["format"], "ipv4");
}

#[test]
#[file_serial]
#[cfg(target_arch = "s390x")]
fn diagnose_schema_generation_s390x() {
    // This diagnostic test helps identify why validation error files aren't created on s390x
    // It outputs detailed schema and validation information to stderr (visible in CI logs)
    // ONLY RUNS ON S390X - use conditional compilation to avoid running on other platforms

    use std::fs;

    eprintln!("\n=== S390X SCHEMA DIAGNOSTIC TEST START ===");
    eprintln!(
        "Target endianness: {}",
        if cfg!(target_endian = "big") {
            "BIG"
        } else {
            "LITTLE"
        }
    );
    eprintln!("Target arch: {}", std::env::consts::ARCH);

    let wrk = Workdir::new("diagnose_schema_generation_s390x").flexible(true);
    wrk.clear_contents().unwrap();

    // Copy CSV file to workdir
    let csv = wrk.load_test_resource("adur-public-toilets.csv");
    wrk.create_from_string("adur-public-toilets.csv", &csv);

    eprintln!("\n--- Step 1: Generate Schema with --strict-dates ---");
    let mut cmd = wrk.command("schema");
    cmd.arg("--strict-dates");
    cmd.arg("--enum-threshold");
    cmd.arg("50");
    cmd.arg("adur-public-toilets.csv");
    let output = wrk.output(&mut cmd);

    eprintln!("Schema generation exit code: {:?}", output.status.code());
    eprintln!(
        "Schema generation stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let schema_path = wrk.path("adur-public-toilets.csv.schema.json");
    let schema_exists = Path::new(&schema_path).exists();
    eprintln!("Schema file exists: {}", schema_exists);

    if schema_exists {
        let schema_content: String = wrk.from_str(&schema_path);
        let schema_json: Value =
            serde_json::from_str(&schema_content).expect("Failed to parse generated schema");

        eprintln!("\n--- Generated Schema Analysis ---");
        if let Some(properties) = schema_json.get("properties").and_then(|p| p.as_object()) {
            eprintln!("Number of properties: {}", properties.len());

            // Check specific fields that might differ on big-endian
            for field_name in ["ExtractDate", "OpeningHours", "DateUpdated"] {
                if let Some(field_def) = properties.get(field_name) {
                    eprintln!("\nField '{}' definition:", field_name);
                    eprintln!("  Type: {:?}", field_def.get("type"));
                    eprintln!("  Format: {:?}", field_def.get("format"));

                    if let Some(enum_vals) = field_def.get("enum").and_then(|e| e.as_array()) {
                        eprintln!(
                            "  Enum values (first 5): {:?}",
                            enum_vals.iter().take(5).collect::<Vec<_>>()
                        );
                        eprintln!("  Enum value count: {}", enum_vals.len());
                    }

                    if let Some(const_val) = field_def.get("const") {
                        eprintln!("  Const value: {:?}", const_val);
                    }
                }
            }
        }

        // Load expected schema for comparison
        eprintln!("\n--- Comparing with Expected Schema ---");
        let expected_schema: String =
            wrk.load_test_resource("adur-public-toilets.csv.schema-strict.expected.json");
        let expected_json: Value =
            serde_json::from_str(&expected_schema).expect("Failed to parse expected schema");

        if let (Some(gen_props), Some(exp_props)) = (
            schema_json.get("properties").and_then(|p| p.as_object()),
            expected_json.get("properties").and_then(|p| p.as_object()),
        ) {
            for field_name in ["ExtractDate", "OpeningHours"] {
                if let (Some(gen_field), Some(exp_field)) =
                    (gen_props.get(field_name), exp_props.get(field_name))
                {
                    let fields_match = gen_field == exp_field;
                    eprintln!("Field '{}' matches expected: {}", field_name, fields_match);

                    if !fields_match {
                        eprintln!(
                            "  Generated: {}",
                            serde_json::to_string_pretty(gen_field).unwrap()
                        );
                        eprintln!(
                            "  Expected:  {}",
                            serde_json::to_string_pretty(exp_field).unwrap()
                        );
                    }
                }
            }
        }
    }

    eprintln!("\n--- Step 2: Run Validation ---");
    let mut cmd_validate = wrk.command("validate");
    cmd_validate.arg("adur-public-toilets.csv");
    cmd_validate.arg("adur-public-toilets.csv.schema.json");
    let validate_output = wrk.output(&mut cmd_validate);

    eprintln!("Validation exit code: {:?}", validate_output.status.code());
    eprintln!(
        "Validation stdout: {}",
        String::from_utf8_lossy(&validate_output.stdout)
    );
    eprintln!(
        "Validation stderr: {}",
        String::from_utf8_lossy(&validate_output.stderr)
    );

    eprintln!("\n--- Step 3: Check Output Files ---");
    let error_file = wrk.path("adur-public-toilets.csv.validation-errors.tsv");
    let valid_file = wrk.path("adur-public-toilets.csv.valid");
    let invalid_file = wrk.path("adur-public-toilets.csv.invalid");

    eprintln!(
        "Validation error file exists: {}",
        Path::new(&error_file).exists()
    );
    eprintln!("Valid file exists: {}", Path::new(&valid_file).exists());
    eprintln!("Invalid file exists: {}", Path::new(&invalid_file).exists());

    if Path::new(&error_file).exists() {
        let error_content = fs::read_to_string(&error_file).unwrap();
        let lines: Vec<&str> = error_content.lines().collect();
        eprintln!("\nValidation error file (first 10 lines):");
        for line in lines.iter().take(10) {
            eprintln!("  {}", line);
        }
        eprintln!("Total error lines: {}", lines.len());
    } else {
        eprintln!("\n⚠️  Validation error file was NOT created!");
        eprintln!("This suggests validation passed when it should have failed.");
    }

    // List all files in workdir
    eprintln!("\n--- All files in workdir ---");
    if let Ok(entries) = fs::read_dir(wrk.path(".")) {
        for entry in entries.flatten() {
            if let Ok(metadata) = entry.metadata() {
                eprintln!(
                    "  {} ({} bytes)",
                    entry.file_name().to_string_lossy(),
                    metadata.len()
                );
            }
        }
    }

    eprintln!("\n=== S390X SCHEMA DIAGNOSTIC TEST END ===\n");

    // This test always passes - we just want the diagnostic output
    // The actual assertion failures are in the other tests
}

// #4611: `schema` runs `stats` as a subprocess. Before the fix that child died by
// signal and `schema` reported only "qsv stats terminated with signal: 5"; the
// child's stderr was captured and thrown away. The child's diagnostic must now
// reach the user, or the fix is invisible to the commands most likely to hit it.
#[test]
fn schema_ragged_relays_stats_csv_error() {
    let wrk = Workdir::new("schema_ragged_relays_stats_csv_error").flexible(true);
    wrk.create(
        "data.csv",
        vec![svec!["a", "b", "c"], svec!["1", "2", "3", "4", "5"]],
    );
    let mut cmd = wrk.command("schema");
    cmd.arg("data.csv");

    let out = cmd.output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "expected failure, got:\n{stderr}");
    assert!(
        stderr.contains("found record with 5 fields, but the previous record has 3 fields"),
        "the stats child's diagnostic must be relayed, got:\n{stderr}"
    );
    assert!(
        stderr.contains("qsv fixlengths"),
        "expected the fixlengths hint, got:\n{stderr}"
    );
}

// `schema` obtains its stats through `util::get_stats_records`, which runs `qsv stats` as a
// subprocess and then writes `<FILESTEM>.stats.csv.data.jsonl` ITSELF, at the canonical input
// path - a third write path for that file, beside `stats` and `moarstats`. It carries data
// values, so it must never be readable by anyone the input is not readable by (#4619).
#[test]
fn schema_stats_jsonl_never_out_permissions_its_source_csv() {
    use std::os::unix::fs::PermissionsExt;

    let wrk = Workdir::new("schema_stats_jsonl_never_out_permissions_its_source_csv");
    wrk.create(
        "in.csv",
        vec![
            svec!["dx", "ward"],
            svec!["flu", "a"],
            svec!["flu", "b"],
            svec!["measles", "a"],
        ],
    );
    let input = wrk.path("in.csv");
    std::fs::set_permissions(&input, std::fs::Permissions::from_mode(0o600)).unwrap();

    let mut cmd = wrk.command("schema");
    cmd.arg("in.csv");
    wrk.assert_success(&mut cmd);

    for artifact in ["in.stats.csv", "in.stats.csv.data.jsonl"] {
        let path = wrk.path(artifact);
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(
            mode & 0o077,
            0,
            "{artifact} derived from a 0600 CSV must not be group- or world-readable (got \
             {mode:o})"
        );
        let body = std::fs::read_to_string(&path).unwrap();
        assert!(
            body.contains("measles"),
            "sanity: {artifact} should contain source values, else this test proves nothing"
        );
    }
}

// stats lengths count UTF-8 bytes, but JSON Schema minLength/maxLength count characters, so
// non-ASCII String columns used to get byte bounds that rejected their own source data
#[test]
#[file_serial]
fn schema_unicode_character_bounds_validate_original_csv() {
    // Explicitly cover a String column above and at the enum threshold.
    for threshold in [2, 50] {
        let wrk = Workdir::new(&format!("schema_unicode_character_bounds_{threshold}"));
        wrk.create_from_string(
            "unicode.csv",
            "name,ascii,optional,flag\n上海,abc,é,yes\n李,defg,,no\n😀😀,hij,e\u{301},yes\n",
        );
        let mut schema = wrk.command("schema");
        schema
            .arg("unicode.csv")
            .args(["--enum-threshold", &threshold.to_string()]);
        wrk.assert_success(&mut schema);

        let text: String = wrk.from_str(&wrk.path("unicode.csv.schema.json"));
        let schema: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(schema["properties"]["name"]["minLength"], 1);
        assert_eq!(schema["properties"]["name"]["maxLength"], 2);
        assert_eq!(schema["properties"]["ascii"]["minLength"], 3);
        assert_eq!(schema["properties"]["ascii"]["maxLength"], 4);
        assert!(schema["properties"]["optional"].get("minLength").is_none());
        assert_eq!(schema["properties"]["optional"]["maxLength"], 2);
        assert_eq!(
            schema["properties"]["flag"]["enum"],
            serde_json::json!(["no", "yes"])
        );
        assert_eq!(
            schema["properties"]["name"].get("enum").is_some(),
            threshold == 50
        );
        assert_eq!(
            schema["properties"]["ascii"].get("enum").is_some(),
            threshold == 50
        );

        let mut validate = wrk.command("validate");
        validate.args(["unicode.csv", "unicode.csv.schema.json"]);
        wrk.assert_success(&mut validate);
    }
}

// `İ` is 2 bytes in UTF-8, so a single-value İzmir column got minLength 6 and the
// --ignore-case schema rejected its own source data
#[test]
#[file_serial]
fn schema_unicode_lengths_with_ignore_case() {
    let wrk = Workdir::new("schema_unicode_lengths_with_ignore_case");
    wrk.create_from_string("c.csv", "id,city\n1,İzmir\n2,İzmir\n3,İzmir\n");

    let mut cmd = wrk.command("schema");
    cmd.arg("c.csv")
        .args(["--enum-threshold", "3"])
        .arg("--ignore-case");
    wrk.assert_success(&mut cmd);

    let props = schema_properties(&wrk, "c.csv.schema.json");
    assert_eq!(props["city"]["minLength"], 5);
    assert_eq!(props["city"]["maxLength"], 5);
    assert_eq!(props["city"]["pattern"], "^(?i:(?:i\u{307}|\u{130})zmir)$");

    let mut validate = wrk.command("validate");
    validate.args(["c.csv", "c.csv.schema.json"]);
    wrk.assert_success(&mut validate);
}

// With an index, the character-length pass splits the rows into chunks across threads. The
// shortest value is in the first chunk and the longest in the last, so every chunk's bounds
// must be merged; byte lengths (é = 2, 上海 = 6, 😀😀😀 = 12) would give different bounds.
#[test]
#[file_serial]
fn schema_unicode_lengths_indexed_parallel() {
    let wrk = Workdir::new("schema_unicode_lengths_indexed_parallel");
    wrk.create_from_string(
        "u.csv",
        "id,name\n1,é\n2,上海\n3,上海\n4,上海\n5,上海\n6,上海\n7,上海\n8,😀😀😀\n",
    );
    let mut index = wrk.command("index");
    index.arg("u.csv");
    wrk.assert_success(&mut index);

    let mut cmd = wrk.command("schema");
    cmd.arg("u.csv")
        .args(["--enum-threshold", "2"])
        .args(["--jobs", "4"]);
    wrk.assert_success(&mut cmd);

    let props = schema_properties(&wrk, "u.csv.schema.json");
    assert_eq!(props["name"]["minLength"], 1);
    assert_eq!(props["name"]["maxLength"], 3);

    let mut validate = wrk.command("validate");
    validate.args(["u.csv", "u.csv.schema.json"]);
    wrk.assert_success(&mut validate);
}

#[test]
#[file_serial]
fn generate_schema_pattern_columns_selecting_every_column() {
    // a selection covering every column (here, the only one) must still emit patterns
    let wrk = Workdir::new("generate_schema_pattern_columns_selecting_every_column");
    wrk.create_from_string("one.csv", "code\nab1\ncd2\nef3\n");

    let mut cmd = wrk.command("schema");
    cmd.args([
        "one.csv",
        "--pattern-columns",
        "code",
        "--enum-threshold",
        "1",
        "--stdout",
    ]);
    let schema: Value = serde_json::from_str(&wrk.stdout::<String>(&mut cmd)).unwrap();
    assert_eq!(schema["properties"]["code"]["pattern"], "^(?:ab1|cd2|ef3)$");

    // without --pattern-columns, no pattern is emitted
    let mut cmd = wrk.command("schema");
    cmd.args(["one.csv", "--enum-threshold", "1", "--stdout"]);
    let schema: Value = serde_json::from_str(&wrk.stdout::<String>(&mut cmd)).unwrap();
    assert!(schema["properties"]["code"].get("pattern").is_none());
}

#[test]
#[file_serial]
fn generate_schema_strict_formats_undotted_words_not_hostname() {
    // single words are valid RFC 1123 labels, but must not be inferred as hostnames
    let wrk = Workdir::new("generate_schema_strict_formats_undotted_words_not_hostname");
    wrk.create_from_string("names.csv", "name\nAlice\nBob\nCarol\n");

    let mut cmd = wrk.command("schema");
    cmd.args([
        "names.csv",
        "--strict-formats",
        "--enum-threshold",
        "1",
        "--stdout",
    ]);
    let schema: Value = serde_json::from_str(&wrk.stdout::<String>(&mut cmd)).unwrap();
    assert!(schema["properties"]["name"].get("format").is_none());
}

#[test]
#[file_serial]
fn generate_schema_huge_enum_threshold() {
    // --enum-threshold must not size an allocation
    let wrk = Workdir::new("generate_schema_huge_enum_threshold");
    wrk.create_from_string("data.csv", "code\nab\ncd\nab\n");

    let mut cmd = wrk.command("schema");
    cmd.args([
        "data.csv",
        "--enum-threshold",
        "100000000000000",
        "--stdout",
    ]);
    let schema: Value = serde_json::from_str(&wrk.stdout::<String>(&mut cmd)).unwrap();
    assert_eq!(
        schema["properties"]["code"]["enum"],
        serde_json::json!(["ab", "cd"])
    );
}

#[test]
#[file_serial]
fn generate_schema_input_without_file_name() {
    // a path with no file name component must error, not panic
    let wrk = Workdir::new("generate_schema_input_without_file_name");

    let mut cmd = wrk.command("schema");
    cmd.arg("..");
    let output = wrk.output(&mut cmd);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "stderr: {stderr}");
    assert!(
        stderr.contains("<input> must be a file path"),
        "stderr: {stderr}"
    );
}

// #5296: a converted input gets the schema of the same data as a plain CSV, under its own name
#[test]
#[file_serial]
fn generate_schema_converted_input() {
    let wrk = Workdir::new("generate_schema_converted_input");
    let inputs = if cfg!(feature = "polars") {
        vec![
            "boston311-100.csv.zip",
            "boston311-100.csv.gz",
            "NYC311-5.parquet",
        ]
    } else {
        vec!["boston311-100.csv.zip"]
    };
    for input in inputs {
        wrk.load_test_file(input);
        let mut cmd = wrk.command("select");
        cmd.args(["1-", input, "--output", "plain.csv"]);
        wrk.assert_success(&mut cmd);

        for file in ["plain.csv", input] {
            let mut cmd = wrk.command("schema");
            cmd.arg(file);
            wrk.assert_success(&mut cmd);
        }
        let expected = wrk.read_to_string("plain.csv.schema.json").unwrap();
        assert!(expected.contains(r#""integer""#), "{expected}");
        let got = wrk.read_to_string(&format!("{input}.schema.json")).unwrap();
        assert_eq!(got, expected.replace("plain.csv", input));
    }
}

// #5296: `-` is the same as no input
#[test]
#[file_serial]
fn generate_schema_stdin_dash() {
    let wrk = Workdir::new("generate_schema_stdin_dash");
    let mut cmd = wrk.command("schema");
    cmd.arg("-");
    let output = wrk.output_with_piped_stdin(&mut cmd, b"id,name\n1,Ann\n2,Bob\n".to_vec());
    assert!(output.status.success(), "{output:?}");

    let got = schema_properties(&wrk, "stdin.csv.schema.json");
    assert_eq!(got["id"]["type"], serde_json::json!(["integer"]));
    assert_eq!(got["name"]["type"], serde_json::json!(["string"]));
}

// #5296: with `< stdin.csv`, what is left of that file is the input and it isn't overwritten
#[test]
#[file_serial]
fn generate_schema_stdin_is_stdin_csv() {
    let wrk = Workdir::new("generate_schema_stdin_is_stdin_csv");
    let data = "id,name\n1,Ann\n2,Bob\n";
    wrk.create_from_string("stdin.csv", data);
    for args in [vec![], vec!["-"]] {
        // from the start, and with the first line already read
        for (skip, columns) in [(0, ["id", "name"]), (8, ["1", "Ann"])] {
            let mut stdin = std::fs::File::open(wrk.path("stdin.csv")).unwrap();
            stdin.seek(SeekFrom::Start(skip)).unwrap();
            let mut cmd = wrk.command("schema");
            cmd.args(&args).stdin(stdin);
            wrk.assert_success(&mut cmd);

            assert_eq!(wrk.read_to_string("stdin.csv").unwrap(), data, "{args:?}");
            let got = schema_properties(&wrk, "stdin.csv.schema.json");
            assert_eq!(got.len(), 2, "{args:?} {skip}: {got:?}");
            assert_eq!(got[columns[0]]["type"], serde_json::json!(["integer"]));
            assert_eq!(got[columns[1]]["type"], serde_json::json!(["string"]));
        }
    }
}

// #5296: with `cat stdin.csv | qsv schema`, the file is written only after all of it is read
#[test]
#[file_serial]
fn generate_schema_stdin_piped_from_stdin_csv() {
    let wrk = Workdir::new("generate_schema_stdin_piped_from_stdin_csv");
    // more than a pipe holds
    let data = format!("id,name\n{}", "1,Ann\n".repeat(50_000));
    wrk.create_from_string("stdin.csv", &data);
    let mut file = std::fs::File::open(wrk.path("stdin.csv")).unwrap();
    let mut child = wrk
        .command("schema")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    std::io::copy(&mut file, &mut child.stdin.take().unwrap()).unwrap();
    assert!(child.wait().unwrap().success());
    assert!(wrk.read_to_string("stdin.csv").unwrap() == data);
}

// #5296: no stats are computed for a plain CSV that is named like a gzip file
#[test]
#[file_serial]
fn generate_schema_without_stats_is_an_error() {
    let wrk = Workdir::new("generate_schema_without_stats_is_an_error");
    wrk.create_from_string("data.csv.gz", "id,name\n1,Ann\n");
    let mut cmd = wrk.command("schema");
    cmd.env("QSV_SKIP_FORMAT_CHECK", "1").arg("data.csv.gz");
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(stderr.contains("no stats available"), "{stderr}");
    assert!(!wrk.path("data.csv.gz.schema.json").exists());

    // an empty file has no columns, so its schema has none either
    wrk.create_from_string("empty.csv", "");
    let mut cmd = wrk.command("schema");
    cmd.arg("empty.csv");
    wrk.assert_success(&mut cmd);
    assert!(schema_properties(&wrk, "empty.csv.schema.json").is_empty());
}

#[cfg(feature = "polars")]
#[test]
#[file_serial]
fn generate_schema_polars_rejects_stdout() {
    // --stdout was silently ignored with --polars; it must be a usage error
    let wrk = Workdir::new("generate_schema_polars_rejects_stdout");
    wrk.create_from_string("data.csv", "a,b\n1,x\n2,y\n");

    let mut cmd = wrk.command("schema");
    cmd.args(["data.csv", "--polars", "--stdout"]);
    let output = wrk.output(&mut cmd);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "stderr: {stderr}");
    assert!(
        stderr.contains("--stdout is not supported with --polars"),
        "stderr: {stderr}"
    );
    assert!(!Path::new(&wrk.path("data.csv.pschema.json")).exists());
}

// Regression (roborev 5818): the stats child reads an unrecognized extension with
// QSV_DEFAULT_DELIMITER and records it, so the cache check must compare against that same
// resolved delimiter. Comparing against the extension default (a comma) rejected the cache
// each run had just written and recomputed stats on unchanged data.
#[test]
#[file_serial]
fn generate_schema_reuses_stats_cache_with_default_delimiter_env() {
    let wrk = Workdir::new("generate_schema_reuses_stats_cache_with_default_delimiter_env");
    wrk.create_from_string("data", "a|b\n1|x\n2|y\n");

    let run = || {
        let mut cmd = wrk.command("schema");
        cmd.env("QSV_SKIP_FORMAT_CHECK", "1")
            .env("QSV_DEFAULT_DELIMITER", "|")
            .args(["data", "--stdout"]);
        let schema: Value = serde_json::from_str(&wrk.stdout::<String>(&mut cmd)).unwrap();
        schema
    };

    let schema = run();
    let mut columns: Vec<&String> = schema["properties"].as_object().unwrap().keys().collect();
    columns.sort();
    assert_eq!(columns, ["a", "b"]);

    let jsonl = wrk.path("data.stats.csv.data.jsonl");
    let first = std::fs::metadata(&jsonl).unwrap().modified().unwrap();
    run();
    let second = std::fs::metadata(&jsonl).unwrap().modified().unwrap();
    assert_eq!(
        first, second,
        "the stats cache was regenerated on an identical second run"
    );
}

// a file whose header sits below two preamble lines, as QSV_SNIFF_PREAMBLE detects them
#[cfg(feature = "polars")]
fn preamble_csv() -> String {
    let mut csv = String::from("Report generated 2026-10-24\nSource: city clerk\nid,name,amount\n");
    for i in 1..=40 {
        csv.push_str(&format!("{i},n{i},{}\n", i * 10));
    }
    csv
}

#[test]
#[cfg(feature = "polars")]
fn schema_polars_ignores_a_stats_cache_of_the_other_preamble_mode() {
    // a stats cache of the rows past the preamble has another header than the file as stored:
    // without the env var it must not be used (here strict stats of the ragged stored file
    // fail, so no schema is written - not an empty one from mismatched stats)
    let wrk = Workdir::new("schema_polars_ignores_a_stats_cache_of_the_other_preamble_mode");
    wrk.create_from_string("p.csv", &preamble_csv());
    let mut cmd = wrk.command("stats");
    cmd.env("QSV_SNIFF_PREAMBLE", "1")
        .args(["--cardinality", "--stats-jsonl", "p.csv"]);
    wrk.assert_success(&mut cmd);

    let mut cmd = wrk.command("schema");
    cmd.args(["--polars", "p.csv"]);
    wrk.assert_err(&mut cmd);
    assert!(!wrk.path("p.csv.pschema.json").exists());
}

// #5214: `schema --stdout` writes nothing beside the input, so its stats lookup must not fail when
// the input's directory is read-only. Without `--stdout` the schema file can't be written there,
// and that remains an error.
#[cfg(unix)]
#[test]
fn schema_read_only_input_directory() {
    use std::os::unix::fs::PermissionsExt;

    let wrk = Workdir::new("schema_read_only_input_directory");
    wrk.create_subdir("ro").unwrap();
    wrk.create(
        "ro/data.csv",
        vec![svec!["id", "v"], svec!["1", "a"], svec!["2", "b"]],
    );
    let ro_dir = wrk.path("ro");
    std::fs::set_permissions(&ro_dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    // root ignores directory permissions, so the directory is not read-only for it
    let probe = ro_dir.join("probe");
    let is_read_only = std::fs::File::create(&probe).is_err();
    let _ = std::fs::remove_file(&probe);

    let mut stdout_cmd = wrk.command("schema");
    stdout_cmd.args(["--stdout", "ro/data.csv"]);
    let stdout_output = wrk.output(&mut stdout_cmd);

    let mut file_cmd = wrk.command("schema");
    file_cmd.arg("ro/data.csv");
    let file_output = wrk.output(&mut file_cmd);

    let leftovers: Vec<_> = std::fs::read_dir(&ro_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();

    // restore before asserting, so a failure still leaves a removable workdir
    std::fs::set_permissions(&ro_dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    if !is_read_only {
        return;
    }

    let stderr = String::from_utf8_lossy(&stdout_output.stderr);
    assert!(
        stdout_output.status.success(),
        "schema --stdout failed: {stderr}"
    );
    let schema: Value = serde_json::from_slice(&stdout_output.stdout).unwrap();
    assert_eq!(schema["properties"]["id"]["type"][0], "integer");
    assert_eq!(schema["properties"]["v"]["type"][0], "string");

    assert!(!file_output.status.success());
    assert_eq!(leftovers, ["data.csv"]);
}

#[test]
fn schema_statscache_mode_none() {
    // QSV_STATSCACHE_MODE=none wrote a schema without any columns
    let wrk = Workdir::new("schema_statscache_mode_none");
    wrk.create(
        "in.csv",
        vec![
            svec!["id", "name", "date"],
            svec!["1", "Ann", "2024-01-31"],
            svec!["2", "", "2024-02-29"],
        ],
    );
    let schema = |mode: &str| -> String {
        let mut cmd = wrk.command("schema");
        cmd.env("QSV_STATSCACHE_MODE", mode)
            .args(["--stdout", "in.csv"]);
        wrk.stdout_on_success(&mut cmd)
    };

    let without_cache = schema("none");
    // no stats cache is left beside the input
    for artifact in [
        "in.stats.csv",
        "in.stats.csv.json",
        "in.stats.csv.data.jsonl",
    ] {
        assert!(!wrk.path(artifact).exists(), "{artifact} was created");
    }
    assert_eq!(without_cache, schema("auto"));

    // an existing cache is neither used, changed nor removed
    let jsonl = wrk.path("in.stats.csv.data.jsonl");
    std::fs::write(&jsonl, "not a stats cache").unwrap();
    assert_eq!(without_cache, schema("none"));
    assert_eq!(
        std::fs::read_to_string(&jsonl).unwrap(),
        "not a stats cache"
    );
}

#[test]
#[cfg(unix)]
fn schema_statscache_mode_none_snappy_symlink() {
    // the symlink has the .sz extension, but its target does not
    let wrk = Workdir::new("schema_statscache_mode_none_snappy_symlink");
    wrk.create("in.csv", vec![svec!["id", "name"], svec!["1", "Ann"]]);
    let mut cmd = wrk.command("snappy");
    cmd.args(["compress", "in.csv", "--output", "blob"]);
    wrk.assert_success(&mut cmd);
    std::os::unix::fs::symlink(wrk.path("blob"), wrk.path("link.csv.sz")).unwrap();

    let schema = |mode: &str| -> String {
        let mut cmd = wrk.command("schema");
        cmd.env("QSV_STATSCACHE_MODE", mode)
            .args(["--stdout", "link.csv.sz"]);
        wrk.stdout_on_success(&mut cmd)
    };
    assert_eq!(schema("none"), schema("auto"));
}

#[test]
fn schema_statscache_mode_none_sniff_preamble() {
    // the stats child reads stdin, which is never sniffed, so it read the preamble as data
    let wrk = Workdir::new("schema_statscache_mode_none_sniff_preamble");
    wrk.create_from_string(
        "in.csv",
        "Report title\nGenerated today\n\nid,name\n1,Ann\n2,Bob\n3,Cy\n",
    );
    let run = |command: &str, mode: &str| -> String {
        let mut cmd = wrk.command(command);
        cmd.env("QSV_SNIFF_PREAMBLE", "1")
            .env("QSV_STATSCACHE_MODE", mode);
        if command == "schema" {
            cmd.arg("--stdout");
        }
        cmd.arg("in.csv");
        wrk.stdout_on_success(&mut cmd)
    };

    assert_eq!(
        run("tojsonl", "none"),
        "{\"id\":1,\"name\":\"Ann\"}\n{\"id\":2,\"name\":\"Bob\"}\n{\"id\":3,\"name\":\"Cy\"}"
    );
    assert_eq!(run("schema", "none"), run("schema", "auto"));
}

#[test]
#[file_serial]
fn generate_schema_stdin_default_delimiter() {
    // stdin was read with a comma, whatever QSV_DEFAULT_DELIMITER said
    let wrk = Workdir::new("generate_schema_stdin_default_delimiter");
    let run = |args: &[&str]| {
        let mut cmd = wrk.command("schema");
        cmd.env("QSV_DEFAULT_DELIMITER", "|").args(args);
        cmd
    };
    for (args, data) in [
        (vec![], "id|name\n1|Ann\n2|Bob\n"),
        (vec!["-"], "id|name\n1|Ann\n2|Bob\n"),
        (vec!["--delimiter", ";"], "id;name\n1;Ann\n2;Bob\n"),
    ] {
        let output = wrk.output_with_piped_stdin(&mut run(&args), data.into());
        assert!(output.status.success(), "{output:?}");
        let got = schema_properties(&wrk, "stdin.csv.schema.json");
        assert_eq!(got.len(), 2, "{args:?}: {got:?}");
        assert_eq!(got["id"]["type"], serde_json::json!(["integer"]));
        assert_eq!(got["name"]["type"], serde_json::json!(["string"]));
        assert_eq!(wrk.read_to_string("stdin.csv").unwrap(), data);
    }
}

#[test]
#[file_serial]
fn generate_schema_stdin_reads_its_own_copy() {
    // stdin.csv was read back, though another qsv can replace it. Here, it never has the data
    let wrk = Workdir::new("generate_schema_stdin_reads_its_own_copy");
    std::os::unix::fs::symlink("/dev/null", wrk.path("stdin.csv")).unwrap();
    let mut cmd = wrk.command("schema");
    let output = wrk.output_with_piped_stdin(&mut cmd, b"id,name\n1,Ann\n".to_vec());
    assert!(output.status.success(), "{output:?}");
    assert_eq!(schema_properties(&wrk, "stdin.csv.schema.json").len(), 2);
}

#[cfg(feature = "polars")]
#[test]
fn schema_and_tojsonl_check_memory_before_converting() {
    let wrk = Workdir::new("schema_and_tojsonl_check_memory_before_converting");
    // sparse, so it takes no disk space
    let file = std::fs::File::create(wrk.path("big.parquet")).unwrap();
    file.set_len(1 << 43).unwrap();
    for command in ["schema", "tojsonl"] {
        let mut cmd = wrk.command(command);
        cmd.arg("big.parquet");
        let stderr = wrk.stderr_on_error(&mut cmd);
        assert!(stderr.contains("Not enough memory"), "{command}: {stderr}");
    }
}

#[cfg(feature = "polars")]
#[test]
fn schema_polars_converted_input_and_no_stats_cache() {
    // both wrote a Polars schema without any columns
    let wrk = Workdir::new("schema_polars_converted_input_and_no_stats_cache");
    wrk.create_from_string("in.csv", "id,name\n1,Ann\n2,Bob\n");
    let mut cmd = wrk.command("sqlp");
    cmd.args(["in.csv", "select * from \"in\"", "--format", "parquet"])
        .args(["--output", "in.parquet"]);
    wrk.assert_success(&mut cmd);
    wrk.load_test_file("boston311-100.csv.gz");

    for (input, mode, column) in [
        ("in.csv", "auto", r#""id": "UInt8""#),
        ("in.csv", "none", r#""id": "UInt8""#),
        ("in.parquet", "auto", r#""id": "UInt8""#),
        (
            "boston311-100.csv.gz",
            "auto",
            r#""case_enquiry_id": "UInt64""#,
        ),
        (
            "boston311-100.csv.gz",
            "none",
            r#""case_enquiry_id": "UInt64""#,
        ),
    ] {
        let mut cmd = wrk.command("schema");
        cmd.env("QSV_STATSCACHE_MODE", mode)
            .args(["--polars", input]);
        wrk.assert_success(&mut cmd);
        let pschema = format!("{input}.pschema.json");
        let got = wrk.read_to_string(&pschema).unwrap();
        assert!(got.contains(column), "{input} {mode}: {got}");
        std::fs::remove_file(wrk.path(&pschema)).unwrap();
    }
}

#[cfg(feature = "polars")]
#[test]
fn schema_polars_unsupported_input() {
    let wrk = Workdir::new("schema_polars_unsupported_input");
    // qsv would read the file with the schema, so an integer type for `zip` makes it unreadable
    wrk.create_from_string("in.jsonl", "{\"zip\":\"00501\"}\n");
    let mut cmd = wrk.command("schema");
    cmd.args(["--polars", "in.jsonl"]);
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(stderr.contains("does not support JSON/JSONL"), "{stderr}");
    assert!(!wrk.path("in.jsonl.pschema.json").exists());

    let mut cmd = wrk.command("schema");
    cmd.args(["--polars", "-"]);
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(stderr.contains("Input file is required"), "{stderr}");

    // no stats are computed for a plain CSV that is named like a gzip file
    wrk.create_from_string("data.csv.gz", "id,name\n1,Ann\n");
    let mut cmd = wrk.command("schema");
    cmd.env("QSV_SKIP_FORMAT_CHECK", "1")
        .args(["--polars", "data.csv.gz"]);
    wrk.assert_err(&mut cmd);
    assert!(!wrk.path("data.csv.gz.pschema.json").exists());
}

#[cfg(feature = "polars")]
#[test]
fn cache_schema_statscache_mode_none() {
    // the schema had no columns, so sqlp returned no rows and joinp failed
    let wrk = Workdir::new("cache_schema_statscache_mode_none");
    wrk.create_from_string("in.csv", "id,name\n1,Ann\n2,Bob\n");
    for args in [
        vec!["sqlp", "--cache-schema", "in.csv", "select * from \"in\""],
        vec![
            "joinp",
            "--maintain-order",
            "left",
            "--cache-schema",
            "1",
            "--left-semi",
            "id",
            "in.csv",
            "id",
            "in.csv",
        ],
    ] {
        let mut cmd = wrk.command(args[0]);
        cmd.env("QSV_STATSCACHE_MODE", "none").args(&args[1..]);
        let got: String = wrk.stdout_on_success(&mut cmd);
        assert_eq!(got, "id,name\n1,Ann\n2,Bob", "{args:?}");
        assert!(!wrk.path("in.stats.csv.data.jsonl").exists());
        std::fs::remove_file(wrk.path("in.csv.pschema.json")).unwrap();
    }
}

#[cfg(feature = "polars")]
#[test]
fn polars_schema_without_columns_is_ignored() {
    // qsv 30.0.0 could write one, and then sqlp returned no rows even without --cache-schema
    let wrk = Workdir::new("polars_schema_without_columns_is_ignored");
    let empty = r#"{"fields": {}, "metadata": null}"#;
    wrk.create_from_string("in.csv", "id,name\n1,Ann\n2,Bob\n");
    wrk.create_from_string(
        "in.jsonl",
        "{\"id\":1,\"name\":\"Ann\"}\n{\"id\":2,\"name\":\"Bob\"}\n",
    );
    wrk.create_from_string("in.jsonl.pschema.json", empty);
    for args in [
        vec!["sqlp", "in.csv", "select * from \"in\""],
        vec!["sqlp", "--cache-schema", "in.csv", "select * from \"in\""],
        vec![
            "joinp",
            "--maintain-order",
            "left",
            "--left-semi",
            "id",
            "in.csv",
            "id",
            "in.csv",
        ],
        vec![
            "joinp",
            "--maintain-order",
            "left",
            "--cache-schema",
            "1",
            "--left-semi",
            "id",
            "in.csv",
            "id",
            "in.csv",
        ],
        vec!["select", "1-", "in.jsonl"],
    ] {
        wrk.create_from_string("in.csv.pschema.json", empty);
        let mut cmd = wrk.command(args[0]);
        cmd.args(&args[1..]);
        let got: String = wrk.stdout_on_success(&mut cmd);
        assert_eq!(got, "id,name\n1,Ann\n2,Bob", "{args:?}");
    }
}
