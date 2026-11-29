use newline_converter::dos2unix;

use crate::workdir::Workdir;

static EXPECTED_CSV: &str = "\
h1,h2,h3
abcdefg,1,a
a,2,z";

fn data() -> Vec<Vec<String>> {
    vec![
        svec!["h1", "h2", "h3"],
        svec!["abcdefg", "1", "a"],
        svec!["a", "2", "z"],
    ]
}

#[test]
fn sniff() {
    let wrk = Workdir::new("sniff");
    wrk.create_with_delim("in.CSV", data(), b',');

    let mut cmd = wrk.command("sniff");
    cmd.arg("in.CSV");

    let got: String = wrk.stdout(&mut cmd);

    // magika detects CSV with label: csv, file-format also returns label: csv
    // Both correctly detect MIME type as application/csv
    // magika also provides inference score (varies slightly), file-format does not
    #[cfg(feature = "magika")]
    {
        assert!(got.contains("Detected Mime Type: application/csv"));
        assert!(got.contains("Detected Label: csv"));
        assert!(got.contains("Inference Score: 0.99"));
    }

    #[cfg(not(feature = "magika"))]
    {
        assert!(got.contains("Detected Mime Type: application/csv"));
        assert!(got.contains("Detected Label: csv"));
    }

    let expected_end = dos2unix(
        r#"Retrieved Size (bytes): 27
File Size (bytes): 27
Sampled Records: 2
Estimated: false
Num Records: 2
Avg Record Len (bytes): 9
Num Fields: 3
Stats Types: false
Fields:
    1:  Text      h1
    2:  Unsigned  h2
    3:  Text      h3"#,
    );

    assert!(dos2unix(&got).trim_end().ends_with(expected_end.trim_end()));

    // Explicit field assertions
    assert!(got.contains("Num Fields: 3"));
    assert!(got.contains("Text      h1"));
    assert!(got.contains("Unsigned  h2"));
    assert!(got.contains("Text      h3"));
}

#[test]
fn sniff_stats_types() {
    let wrk = Workdir::new("sniff_stats_types");
    wrk.create_with_delim("in.CSV", data(), b',');

    let mut cmd = wrk.command("sniff");
    cmd.arg("--stats-types").arg("in.CSV");

    let got: String = wrk.stdout(&mut cmd);

    #[cfg(feature = "magika")]
    {
        assert!(got.contains("Detected Mime Type: application/csv"));
        assert!(got.contains("Detected Label: csv"));
        assert!(got.contains("Inference Score: 0.99"));
    }

    #[cfg(not(feature = "magika"))]
    {
        assert!(got.contains("Detected Mime Type: application/csv"));
        assert!(got.contains("Detected Label: csv"));
    }

    let expected_end = dos2unix(
        r#"Retrieved Size (bytes): 27
File Size (bytes): 27
Sampled Records: 2
Estimated: false
Num Records: 2
Avg Record Len (bytes): 9
Num Fields: 3
Stats Types: true
Fields:
    1:  String   h1
    2:  Integer  h2
    3:  String   h3"#,
    );

    assert!(dos2unix(&got).trim_end().ends_with(expected_end.trim_end()));

    // Explicit field assertions (with stats types: String/Integer instead of Text/Unsigned)
    assert!(got.contains("Num Fields: 3"));
    assert!(got.contains("String   h1"));
    assert!(got.contains("Integer  h2"));
    assert!(got.contains("String   h3"));
}

#[test]
fn sniff_url_notcsv() {
    let wrk = Workdir::new("sniff_url_notcsv");

    let mut cmd = wrk.command("sniff");
    cmd.arg("https://github.com/dathere/qsv/raw/master/resources/test/excel-xlsx.xlsx");

    let got_error = wrk.output_stderr(&mut cmd);

    let expected = "File is not a CSV file. Detected mime type: \
                    application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
    assert!(got_error.starts_with(expected));
}

#[test]
fn sniff_notcsv() {
    let wrk = Workdir::new("sniff_notcsv");

    let test_file = wrk.load_test_file("excel-xls.xls");

    let mut cmd = wrk.command("sniff");
    cmd.arg(test_file);

    let got_error = wrk.output_stderr(&mut cmd);

    let expected = "File is not a CSV file. Detected mime type: application/vnd.ms-excel";
    assert!(got_error.starts_with(expected));
}

#[test]
fn sniff_justmime() {
    let wrk = Workdir::new("sniff_justmime");

    let test_file = wrk.load_test_file("excel-xls.xls");

    let mut cmd = wrk.command("sniff");
    cmd.arg("--just-mime").arg(test_file);

    let got: String = wrk.stdout(&mut cmd);

    let expected = "Detected mime type: application/vnd.ms-excel";
    assert!(got.starts_with(expected));
}

#[test]
fn sniff_justmime_remote() {
    let wrk = Workdir::new("sniff_justmime_remote");

    let mut cmd = wrk.command("sniff");
    cmd.arg("--just-mime")
        .arg("https://github.com/dathere/qsv/raw/master/resources/test/excel-xls.xls");

    let got: String = wrk.stdout(&mut cmd);

    let expected = "Detected mime type: application/vnd.ms-excel";
    assert!(got.starts_with(expected));
}

#[test]
fn sniff_url_snappy() {
    let wrk = Workdir::new("sniff_url_snappy");

    let mut cmd = wrk.command("sniff");
    cmd.arg("https://github.com/dathere/qsv/raw/master/resources/test/boston311-100.csv.sz");

    let got: String = wrk.stdout_on_success(&mut cmd);

    let expected_end = r#"Sampled Records: 100
Estimated: false
Num Records: 100
Avg Record Len (bytes): 472
Num Fields: 29
Stats Types: false
Fields:
    1:   Unsigned  case_enquiry_id
    2:   DateTime  open_dt
    3:   DateTime  target_dt
    4:   DateTime  closed_dt
    5:   Text      ontime
    6:   Text      case_status
    7:   Text      closure_reason
    8:   Text      case_title
    9:   Text      subject
    10:  Text      reason
    11:  Text      type
    12:  Text      queue
    13:  Text      department
    14:  Text      submittedphoto
    15:  NULL      closedphoto
    16:  Text      location
    17:  Unsigned  fire_district
    18:  Text      pwd_district
    19:  Unsigned  city_council_district
    20:  Text      police_district
    21:  Text      neighborhood
    22:  Unsigned  neighborhood_services_district
    23:  Text      ward
    24:  Unsigned  precinct
    25:  Text      location_street_name
    26:  Unsigned  location_zipcode
    27:  Float     latitude
    28:  Float     longitude
    29:  Text      source"#;

    assert!(got.ends_with(expected_end));

    // Explicit field assertions for boston311 dataset
    assert!(got.contains("Num Fields: 29"));
    assert!(got.contains("Unsigned  case_enquiry_id"));
    assert!(got.contains("DateTime  open_dt"));
    assert!(got.contains("NULL      closedphoto"));
    assert!(got.contains("Float     latitude"));
    assert!(got.contains("Text      source"));
}

#[test]
fn sniff_url_snappy_noinfer() {
    let wrk = Workdir::new("sniff_url_snappy_noinfer");

    let mut cmd = wrk.command("sniff");
    cmd.arg("https://github.com/dathere/qsv/raw/master/resources/test/boston311-100.csv.sz")
        .arg("--no-infer");

    let got: String = wrk.stdout(&mut cmd);

    // magika detects the decompressed content type as text/csv
    // file-format falls back to text/plain for CSV files
    #[cfg(feature = "magika")]
    let expected = "Detected mime type: text/csv";

    // file-format detects the snappy container for URL downloads
    #[cfg(not(feature = "magika"))]
    let expected = "Detected mime type: application/x-snappy-framed";

    assert!(got.starts_with(expected));
}

#[test]
fn sniff_file_snappy() {
    let wrk = Workdir::new("sniff_file_snappy");

    let test_file = wrk.load_test_file("boston311-100.csv.sz");

    let mut cmd = wrk.command("sniff");
    cmd.arg(test_file);

    let got: String = wrk.stdout(&mut cmd);

    let expected_end = r#"Sampled Records: 100
Estimated: false
Num Records: 100
Avg Record Len (bytes): 472
Num Fields: 29
Stats Types: false
Fields:
    1:   Unsigned  case_enquiry_id
    2:   DateTime  open_dt
    3:   DateTime  target_dt
    4:   DateTime  closed_dt
    5:   Text      ontime
    6:   Text      case_status
    7:   Text      closure_reason
    8:   Text      case_title
    9:   Text      subject
    10:  Text      reason
    11:  Text      type
    12:  Text      queue
    13:  Text      department
    14:  Text      submittedphoto
    15:  NULL      closedphoto
    16:  Text      location
    17:  Unsigned  fire_district
    18:  Text      pwd_district
    19:  Unsigned  city_council_district
    20:  Text      police_district
    21:  Text      neighborhood
    22:  Unsigned  neighborhood_services_district
    23:  Text      ward
    24:  Unsigned  precinct
    25:  Text      location_street_name
    26:  Unsigned  location_zipcode
    27:  Float     latitude
    28:  Float     longitude
    29:  Text      source"#;

    assert!(dos2unix(&got).trim_end().ends_with(expected_end.trim_end()));
    // the original name, not the temp file it was decompressed to
    assert!(got.starts_with("Path: boston311-100.csv\n"), "got: {got}");

    // Explicit field assertions for boston311 dataset
    assert!(got.contains("Num Fields: 29"));
    assert!(got.contains("Unsigned  case_enquiry_id"));
    assert!(got.contains("DateTime  open_dt"));
    assert!(got.contains("NULL      closedphoto"));
    assert!(got.contains("Float     latitude"));
    assert!(got.contains("Text      source"));
}

#[test]
fn sniff_tab() {
    let wrk = Workdir::new("sniff_tab");
    wrk.create_with_delim("in.TAB", data(), b'\t');

    let mut cmd = wrk.command("sniff");
    cmd.arg("in.TAB");

    let got: String = wrk.stdout(&mut cmd);

    // magika correctly detects tab-separated files as text/tsv
    // file-format falls back to text/plain
    // magika also provides inference score (varies slightly)
    #[cfg(feature = "magika")]
    {
        assert!(got.contains("Detected Mime Type: text/tsv"));
        assert!(got.contains("Detected Label: tsv"));
        assert!(got.contains("Inference Score: 0.99"));
    }

    #[cfg(not(feature = "magika"))]
    {
        assert!(got.contains("Detected Mime Type: text/plain"));
        assert!(got.contains("Detected Label: tsv"));
    }

    let expected_end = r#"Retrieved Size (bytes): 27
File Size (bytes): 27
Sampled Records: 2
Estimated: false
Num Records: 2
Avg Record Len (bytes): 9
Num Fields: 3
Stats Types: false
Fields:
    1:  Text      h1
    2:  Unsigned  h2
    3:  Text      h3"#;

    assert!(dos2unix(&got).trim_end().ends_with(expected_end));

    // Explicit field assertions
    assert!(got.contains("Num Fields: 3"));
    assert!(got.contains("Text      h1"));
    assert!(got.contains("Unsigned  h2"));
    assert!(got.contains("Text      h3"));
}

#[test]
fn qsv_sniff_pipe_delimiter_env() {
    let wrk = Workdir::new("qsv_sniff_pipe_delimiter_env");
    wrk.create_with_delim("in.file", data(), b'|');

    let mut cmd = wrk.command("input");
    cmd.env("QSV_SNIFF_DELIMITER", "1");
    cmd.arg("in.file");

    let got: String = wrk.stdout(&mut cmd);
    assert_eq!(&*got, EXPECTED_CSV)
}

#[test]
fn qsv_sniff_semicolon_delimiter_env() {
    let wrk = Workdir::new("qsv_sniff_semicolon_delimiter_env");
    wrk.create_with_delim("in.file", data(), b';');

    let mut cmd = wrk.command("input");
    cmd.env("QSV_SNIFF_DELIMITER", "1");
    cmd.arg("in.file");

    let got: String = wrk.stdout(&mut cmd);
    assert_eq!(&*got, EXPECTED_CSV)
}

#[test]
fn qsv_sniff_tab_delimiter_env() {
    let wrk = Workdir::new("qsv_sniff_tab_delimiter_env");
    wrk.create_with_delim("in.file", data(), b'\t');

    let mut cmd = wrk.command("input");
    cmd.env("QSV_SNIFF_DELIMITER", "1");
    cmd.arg("in.file");

    let got: String = wrk.stdout(&mut cmd);
    assert_eq!(&*got, EXPECTED_CSV)
}

#[test]
fn sniff_json() {
    let wrk = Workdir::new("sniff_json");
    let test_file = wrk.load_test_file("snifftest.csv");

    let mut cmd = wrk.command("sniff");
    cmd.arg("--json").arg(test_file);

    let got: String = wrk.stdout(&mut cmd);

    // The JSON test doesn't check mime/kind so it should work for both
    let expected_end: &str = r#"sampled_records":3,"estimated":false,"num_records":3,"avg_record_len":16,"num_fields":4,"stats_types":false,"fields":["h1","h2","h3","h4"],"types":["Text","Unsigned","Text","Float"]}"#;

    assert!(got.ends_with(expected_end));

    // Explicit field assertions for JSON output
    assert!(got.contains(r#""num_fields":4"#));
    assert!(got.contains(r#""fields":["h1","h2","h3","h4"]"#));
    assert!(got.contains(r#""types":["Text","Unsigned","Text","Float"]"#));
}

#[test]
fn sniff_flexible_json() {
    let wrk = Workdir::new("sniff_flexible_json");
    let test_file = wrk.load_test_file("snifftest-flexible.csv");

    let mut cmd = wrk.command("sniff");
    cmd.arg("--json").arg(test_file);

    let got: String = wrk.stdout(&mut cmd);

    assert!(got.contains(r#""detected_label":"csv""#));
    assert!(got.contains(r#""inference_score":1.0"#));

    let expected_end = r#","sampled_records":5,"estimated":false,"num_records":5,"avg_record_len":15,"num_fields":4,"stats_types":false,"fields":["h1","h2","h3","h4"],"types":["Text","Unsigned","Text","Float"]}"#;

    assert!(got.ends_with(expected_end));

    // Explicit field assertions for JSON output
    assert!(got.contains(r#""num_fields":4"#));
    assert!(got.contains(r#""fields":["h1","h2","h3","h4"]"#));
    assert!(got.contains(r#""types":["Text","Unsigned","Text","Float"]"#));
}

#[test]
fn sniff_header_narrower_than_data_json() {
    // csv-nose < 2 took a header row narrower than the data for preamble, so the first data
    // row became the header (`fields` = ["alice","30","NY","x"], preamble_rows = 1). Since
    // csv-nose 2 the header is kept and padded with placeholders, and `fields`, `types` and
    // `num_fields` always agree on the width.
    let wrk = Workdir::new("sniff_header_narrower_than_data_json");
    wrk.create_from_string(
        "narrow.csv",
        "name,age\nalice,30,NY,x\nbob,40,LA,y\ncarol,50,SF,z\ndave,60,DC,w\neve,70,TX,v\n",
    );

    let mut cmd = wrk.command("sniff");
    cmd.arg("--json").arg("narrow.csv");
    let got: serde_json::Value = serde_json::from_str(&wrk.stdout::<String>(&mut cmd)).unwrap();

    assert_eq!(got["header_row"], true);
    assert_eq!(got["preamble_rows"], 0);
    assert_eq!(got["num_fields"], 4);
    assert_eq!(
        got["fields"],
        serde_json::json!(["name", "age", "field_3", "field_4"])
    );
    assert_eq!(got["types"].as_array().unwrap().len(), 4);
}

#[test]
fn sniff_pretty_json() {
    let wrk = Workdir::new("sniff_pretty_json");
    let test_file = wrk.load_test_file("snifftest.csv");

    let mut cmd = wrk.command("sniff");
    cmd.arg("--pretty-json").arg(test_file);

    let got: String = wrk.stdout(&mut cmd);

    // Check for inference_score field in pretty JSON
    // magika provides ML confidence scores (~0.99), file-format uses 1.0 for rule-based matches
    #[cfg(feature = "magika")]
    {
        assert!(got.contains(r#""detected_label": "csv""#));
        assert!(got.contains(r#""inference_score": 0.99"#));
    }

    #[cfg(not(feature = "magika"))]
    {
        assert!(got.contains(r#""detected_label": "csv""#));
        assert!(got.contains(r#""inference_score": 1.0"#));
    }

    let expected_end = r#""fields": [
    "h1",
    "h2",
    "h3",
    "h4"
  ],"types": [
    "Text",
    "Unsigned",
    "Text",
    "Float"
  ]
}"#;

    assert!(dos2unix(&got).trim_end().ends_with(expected_end.trim_end()));

    // Explicit field assertions for pretty JSON output
    assert!(got.contains(r#""num_fields": 4"#));
    assert!(got.contains(r#""h1""#));
    assert!(got.contains(r#""h2""#));
    assert!(got.contains(r#""h3""#));
    assert!(got.contains(r#""h4""#));
    assert!(got.contains(r#""Text""#));
    assert!(got.contains(r#""Unsigned""#));
    assert!(got.contains(r#""Float""#));
}

#[test]
fn sniff_sample() {
    let wrk = Workdir::new("sniff_sample");
    let test_file = wrk.load_test_file("adur-public-toilets.csv");

    let mut cmd = wrk.command("sniff");
    cmd.arg("--pretty-json")
        .arg("--sample")
        .arg("0.5")
        .arg(test_file);

    let got: String = wrk.stdout(&mut cmd);

    // Check for inference_score field in pretty JSON
    // magika provides ML confidence scores (~0.99), file-format uses 1.0 for rule-based matches
    #[cfg(feature = "magika")]
    {
        assert!(got.contains(r#""detected_label": "csv""#));
        assert!(got.contains(r#""inference_score": 0.99"#));
    }

    #[cfg(not(feature = "magika"))]
    {
        assert!(got.contains(r#""detected_label": "csv""#));
        assert!(got.contains(r#""inference_score": 1.0"#));
    }

    let expected_end = r#""types": [
    "DateTime",
    "Text",
    "Text",
    "Text",
    "Text",
    "Text",
    "Text",
    "Unsigned",
    "Unsigned",
    "Text",
    "Text",
    "Text",
    "Boolean",
    "Boolean",
    "Boolean",
    "Boolean",
    "Boolean",
    "Boolean",
    "Boolean",
    "NULL",
    "NULL",
    "Text",
    "Text",
    "Text",
    "Text",
    "Text",
    "Text",
    "Unsigned",
    "NULL",
    "Text",
    "NULL",
    "NULL"
  ]
}"#;

    assert!(dos2unix(&got).trim_end().ends_with(expected_end.trim_end()));

    // Explicit field assertions for adur-public-toilets dataset (pretty JSON)
    assert!(got.contains(r#""num_fields": 32"#));
    assert!(got.contains(r#""ExtractDate""#));
    assert!(got.contains(r#""OrganisationURI""#));
    assert!(got.contains(r#""GeoAreaLabel""#));
    assert!(got.contains(r#""DateTime""#));
    assert!(got.contains(r#""Boolean""#));
    assert!(got.contains(r#""NULL""#));
}

#[test]
fn sniff_prefer_dmy() {
    let wrk = Workdir::new("sniff_prefer_dmy");
    let test_file = wrk.load_test_file("boston311-dmy-100.csv");

    let mut cmd = wrk.command("sniff");
    cmd.arg("--prefer-dmy").arg(test_file);

    let got: String = wrk.stdout(&mut cmd);

    let expected_end = r#"Sampled Records: 100
Estimated: false
Num Records: 100
Avg Record Len (bytes): 472
Num Fields: 29
Stats Types: false
Fields:
    1:   Unsigned  case_enquiry_id
    2:   DateTime  open_dt
    3:   DateTime  target_dt
    4:   DateTime  closed_dt
    5:   Text      ontime
    6:   Text      case_status
    7:   Text      closure_reason
    8:   Text      case_title
    9:   Text      subject
    10:  Text      reason
    11:  Text      type
    12:  Text      queue
    13:  Text      department
    14:  Text      submittedphoto
    15:  NULL      closedphoto
    16:  Text      location
    17:  Unsigned  fire_district
    18:  Text      pwd_district
    19:  Unsigned  city_council_district
    20:  Text      police_district
    21:  Text      neighborhood
    22:  Unsigned  neighborhood_services_district
    23:  Text      ward
    24:  Unsigned  precinct
    25:  Text      location_street_name
    26:  Unsigned  location_zipcode
    27:  Float     latitude
    28:  Float     longitude
    29:  Text      source"#;

    assert!(dos2unix(&got).trim_end().ends_with(expected_end.trim_end()));

    // Explicit field assertions for boston311-dmy dataset
    assert!(got.contains("Num Fields: 29"));
    assert!(got.contains("Unsigned  case_enquiry_id"));
    assert!(got.contains("DateTime  open_dt"));
    assert!(got.contains("NULL      closedphoto"));
    assert!(got.contains("Float     latitude"));
    assert!(got.contains("Text      source"));
}

#[test]
fn sniff_flaky_delimiter_guess() {
    let wrk = Workdir::new("sniff_flaky_delimiter_guess");
    let test_file = wrk.load_test_file("test_sniff_delimiter.csv");

    let mut cmd = wrk.command("sniff");
    cmd.arg("--delimiter").arg(",").arg(test_file);

    // this should  ALWAYS succeed since we explicitly set the delimiter to ','
    // about 40% OF the time for this specific file, the delimiter guesser will
    // guess the wrong delimiter if we don't explicitly set it.
    wrk.assert_success(&mut cmd);
}

#[test]
fn sniff_consistent_results_issue_956() {
    let wrk = Workdir::new("sniff_consistent_results_issue_956");

    // csv-nose can now handle these files that qsv-sniffer previously failed on
    let test_file = wrk.load_test_file("spendover25kdownloadSep.csv");
    let mut cmd = wrk.command("sniff");
    cmd.arg(test_file);
    wrk.assert_success(&mut cmd);

    let test_file = wrk.load_test_file("311011.csv");
    let mut cmd = wrk.command("sniff");
    cmd.arg(test_file);
    wrk.assert_success(&mut cmd);

    let test_file = wrk.load_test_file("FCOServices_TransparencySpend_May2011.csv");
    let mut cmd = wrk.command("sniff");
    cmd.arg(test_file);
    wrk.assert_success(&mut cmd);

    let test_file = wrk.load_test_file("iwfg09_Phos_river_200911.csv");
    let mut cmd = wrk.command("sniff");
    cmd.arg(test_file);
    wrk.assert_success(&mut cmd);

    // With magika, this file is correctly detected as CSV.
    // With file-format fallback, this file is detected as octet-stream which fails.
    // Only run this part of the test when magika is enabled.
    #[cfg(feature = "magika")]
    {
        let test_file = wrk.load_test_file("Inpatients_MHA_Machine_readable_dataset_1011.csv");
        let mut cmd = wrk.command("sniff");
        cmd.arg(test_file);
        wrk.assert_success(&mut cmd);
    }
}

// Test for GitHub blob URL auto-transformation to raw URL
// This tests the fix for issue where GitHub blob URLs return HTML instead of CSV
#[test]
fn sniff_github_blob_url() {
    let wrk = Workdir::new("sniff_github_blob_url");

    // Use a GitHub blob URL (viewer page) instead of raw URL
    // The sniff command should auto-transform this to raw.githubusercontent.com
    let mut cmd = wrk.command("sniff");
    cmd.arg("https://github.com/dathere/qsv/blob/master/resources/test/boston311-100.csv");

    let got: String = wrk.stdout_on_success(&mut cmd);

    // Should correctly sniff as CSV after auto-transforming to raw URL
    assert!(got.contains("Num Fields: 29"));
    assert!(got.contains("Unsigned  case_enquiry_id"));
}

// Test that raw GitHub URLs still work normally
#[test]
fn sniff_github_raw_url() {
    let wrk = Workdir::new("sniff_github_raw_url");

    // Use the raw URL directly - should not be modified
    let mut cmd = wrk.command("sniff");
    cmd.arg(
        "https://raw.githubusercontent.com/dathere/qsv/master/resources/test/boston311-100.csv",
    );

    let got: String = wrk.stdout_on_success(&mut cmd);

    // Should correctly sniff as CSV
    assert!(got.contains("Num Fields: 29"));
    assert!(got.contains("Unsigned  case_enquiry_id"));
}

// Test that symlinked CSV files are sniffed correctly (issue #3529)
#[cfg(unix)]
#[test]
fn sniff_symlink() {
    let wrk = Workdir::new("sniff_symlink");
    wrk.create_with_delim("real.csv", data(), b',');

    // create a symlink pointing to the real file
    std::os::unix::fs::symlink(wrk.path("real.csv"), wrk.path("link.csv")).unwrap();

    let mut cmd = wrk.command("sniff");
    cmd.arg(wrk.path("link.csv"));

    let got: String = wrk.stdout(&mut cmd);

    // Both magika and file-format backends detect CSV identically here
    assert!(got.contains("Detected Mime Type: application/csv"));
    assert!(got.contains("Detected Label: csv"));

    assert!(got.contains("Num Fields: 3"));
    assert!(got.contains("Num Records: 2"));
}

// Build a wide CSV (rows ~1KB each) of `n` data rows with columns id,code,pad.
// `code` is an unsigned integer for all but the last `flip_last` rows, which make
// it Text.
//
// The rows are deliberately wide because csv_nose's `SampleSize::Records(k)` does
// not read exactly k rows - it reads ≈ k KiB of bytes (k * 1024) and parses
// whatever rows fit. So with the default `--sample 1000`, the contiguous sample is
// ≈ 1 MiB. With ~1KB rows that is ~1000 rows, stopping well before the late rows;
// with narrow rows it would instead slurp the whole (small) file and the
// non-indexed control would also see the late values. The width is what forces the
// contiguous sample to miss the tail, so only a distributed (indexed) sample
// reaches it.
fn late_type_rows(n: usize, flip_last: usize) -> Vec<Vec<String>> {
    let pad = "x".repeat(1000);
    let mut rows = vec![svec!["id", "code", "pad"]];
    for i in 0..n {
        let code = if i >= n - flip_last {
            format!("X{i}")
        } else {
            i.to_string()
        };
        rows.push(vec![i.to_string(), code, pad.clone()]);
    }
    rows
}

// With a CSV index, sniff draws a distributed sample (incl. the last 5 rows), so a
// column that only turns Text near the end of the file is correctly inferred.
#[test]
fn sniff_indexed_distributed_late_type() {
    let wrk = Workdir::new("sniff_indexed_distributed_late_type");
    wrk.create_indexed("late.csv", late_type_rows(2000, 5));

    let mut cmd = wrk.command("sniff");
    cmd.arg("--json").arg("late.csv");

    let got: String = wrk.stdout(&mut cmd);

    // `code` is detected as Text because the distributed sample includes the tail
    assert!(
        got.contains(r#""types":["Unsigned","Text","Text"]"#),
        "got: {got}"
    );
    assert!(got.contains(r#""num_records":2000"#));
    assert!(got.contains(r#""estimated":false"#));
    // the distributed sample fills the budget exactly to the --sample default
    assert!(got.contains(r#""sampled_records":1000"#));
}

// Control: the same data WITHOUT an index. The first-N contiguous sample never
// reaches the late rows, so `code` is mis-inferred as Unsigned - documenting the
// improvement the index provides.
#[test]
fn sniff_nonindexed_misses_late_type() {
    let wrk = Workdir::new("sniff_nonindexed_misses_late_type");
    wrk.create("late.csv", late_type_rows(2000, 5));

    let mut cmd = wrk.command("sniff");
    cmd.arg("--json").arg("late.csv");

    let got: String = wrk.stdout(&mut cmd);

    assert!(
        got.contains(r#""types":["Unsigned","Unsigned","Text"]"#),
        "got: {got}"
    );
    assert!(got.contains(r#""num_records":2000"#));
}

// Distributed sampling must read & round-trip records using the DETECTED delimiter,
// not the comma default - otherwise non-comma indexed files (here, tab-delimited)
// would be parsed/serialized incorrectly in PASS 2.
#[test]
fn sniff_indexed_tab_delimited() {
    let wrk = Workdir::new("sniff_indexed_tab_delimited");
    wrk.create_with_delim("late.tsv", late_type_rows(2000, 5), b'\t');

    // index the tab-delimited file
    let mut idx_cmd = wrk.command("index");
    idx_cmd.arg("late.tsv");
    wrk.run(&mut idx_cmd);

    let mut cmd = wrk.command("sniff");
    cmd.arg("--json").arg("late.tsv");

    let got: String = wrk.stdout(&mut cmd);

    // tab delimiter detected, 3 fields parsed correctly, and `code` is Text because
    // the distributed sample (read with the tab delimiter) includes the tail rows
    assert!(got.contains(r#""delimiter_char":"\t""#), "got: {got}");
    assert!(got.contains(r#""num_fields":3"#), "got: {got}");
    assert!(
        got.contains(r#""types":["Unsigned","Text","Text"]"#),
        "got: {got}"
    );
    assert!(got.contains(r#""num_records":2000"#));
}

// A --sample budget smaller than the default still draws a distributed sample that
// includes the tail rows when indexed.
#[test]
fn sniff_indexed_sample_budget() {
    let wrk = Workdir::new("sniff_indexed_sample_budget");
    wrk.create_indexed("late.csv", late_type_rows(2000, 5));

    let mut cmd = wrk.command("sniff");
    cmd.arg("--json").arg("--sample").arg("100").arg("late.csv");

    let got: String = wrk.stdout(&mut cmd);

    assert!(
        got.contains(r#""types":["Unsigned","Text","Text"]"#),
        "got: {got}"
    );
    assert!(got.contains(r#""sampled_records":100"#));
    assert!(got.contains(r#""num_records":2000"#));
}

// A --sample budget smaller than the ~25 fixed positional rows is NOT honored by
// distributing (which would over-report sampled_records); it falls back to the
// contiguous sniffer. That sniffer floors the sample at SNIFF_MIN_ROWS (20) for
// reliable detection, and sampled_records must report the actual number sniffed
// (20), not the smaller requested budget.
#[test]
fn sniff_indexed_tiny_budget() {
    let wrk = Workdir::new("sniff_indexed_tiny_budget");
    wrk.create_indexed("late.csv", late_type_rows(2000, 5));

    let mut cmd = wrk.command("sniff");
    cmd.arg("--json").arg("--sample").arg("10").arg("late.csv");

    let got: String = wrk.stdout(&mut cmd);

    // budget (10) < 25 fixed rows -> contiguous fallback, floored to 20 rows.
    // sampled_records reports the truthful 20, and the late tail flip is (correctly)
    // not seen with so small a sample.
    assert!(got.contains(r#""sampled_records":20"#), "got: {got}");
    assert!(
        got.contains(r#""types":["Unsigned","Unsigned","Text"]"#),
        "got: {got}"
    );
    assert!(got.contains(r#""num_records":2000"#));
}

// A tiny --sample is sniffed using far more than the requested number of rows: the
// contiguous sniffer floors at SNIFF_MIN_ROWS (20), and sampled_records must report
// that floored size honestly, not the smaller requested budget.
#[test]
fn sniff_tiny_sample_reports_floored_size() {
    let wrk = Workdir::new("sniff_tiny_sample_reports_floored_size");
    // 30 rows: `code` is Unsigned for rows 0-14, then Text from row 15 on. A literal
    // first-5 sample would call it Unsigned; sniffing past the floor sees the flip.
    let mut rows = vec![svec!["id", "code"]];
    for i in 0..30 {
        let code = if i >= 15 {
            format!("X{i}")
        } else {
            i.to_string()
        };
        rows.push(vec![i.to_string(), code]);
    }
    wrk.create("flip15.csv", rows);

    let mut cmd = wrk.command("sniff");
    cmd.arg("--json").arg("--sample").arg("5").arg("flip15.csv");

    let got: String = wrk.stdout(&mut cmd);

    // sampled_records reports the floored 20 (not the requested 5), and far more than
    // 5 rows are examined - so the row-15 Text flip is detected.
    assert!(got.contains(r#""sampled_records":20"#), "got: {got}");
    assert!(got.contains(r#""types":["Unsigned","Text"]"#), "got: {got}");
    assert!(got.contains(r#""num_records":30"#));
}

// Small indexed file: distributed sampling is skipped (no benefit), so the result
// matches the plain contiguous sniff - no regression.
#[test]
fn sniff_indexed_small() {
    let wrk = Workdir::new("sniff_indexed_small");
    wrk.create_indexed(
        "small.csv",
        vec![
            svec!["id", "code"],
            svec!["1", "10"],
            svec!["2", "20"],
            svec!["3", "30"],
            svec!["4", "40"],
            svec!["5", "50"],
        ],
    );

    let mut cmd = wrk.command("sniff");
    cmd.arg("--json").arg("small.csv");

    let got: String = wrk.stdout(&mut cmd);

    assert!(
        got.contains(r#""types":["Unsigned","Unsigned"]"#),
        "got: {got}"
    );
    assert!(got.contains(r#""num_records":5"#));
    assert!(got.contains(r#""sampled_records":5"#));
}

#[test]
fn sniff_dash_piped_stdin() {
    // `-` was treated as a file path ("No such file or directory"); only omitting the input
    // read stdin
    let wrk = Workdir::new("sniff_dash_piped_stdin");
    let mut cmd = wrk.command("sniff");
    cmd.args(["--json", "-"]);
    let output = wrk.output_with_piped_stdin(&mut cmd, crate::workdir::piped_stdin_csv().into());
    assert!(output.status.success(), "{output:?}");

    let sniffed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(sniffed["num_records"], crate::workdir::PIPED_STDIN_ROWS);
    assert_eq!(sniffed["num_fields"], 3);
}
