use crate::workdir::Workdir;

#[test]
fn jsonl_simple() {
    let wrk = Workdir::new("jsonl_simple");
    wrk.create_from_string(
        "data.jsonl",
        r#"{"id":1,"father":"Mark","mother":"Charlotte","oldest_child":"Tom","boy":true}
{"id":2,"father":"John","mother":"Ann","oldest_child":"Jessika","boy":false}
{"id":3,"father":"Bob","mother":"Monika","oldest_child":"Jerry","boy":true}"#,
    );
    let mut cmd = wrk.command("jsonl");
    cmd.arg("data.jsonl");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["id", "father", "mother", "oldest_child", "boy"],
        svec!["1", "Mark", "Charlotte", "Tom", "true"],
        svec!["2", "John", "Ann", "Jessika", "false"],
        svec!["3", "Bob", "Monika", "Jerry", "true"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn jsonl_simple_delimiter() {
    let wrk = Workdir::new("jsonl_simple_delimiter");
    wrk.create_from_string(
        "data.jsonl",
        r#"{"id":1,"father":"Mark","mother":"Charlotte","oldest_child":"Tom","boy":true}
{"id":2,"father":"John","mother":"Ann","oldest_child":"Jessika","boy":false}
{"id":3,"father":"Bob","mother":"Monika","oldest_child":"Jerry","boy":true}"#,
    );
    let mut cmd = wrk.command("jsonl");
    cmd.args(["--delimiter", ";"]).arg("data.jsonl");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["id;father;mother;oldest_child;boy"],
        svec!["1;Mark;Charlotte;Tom;true"],
        svec!["2;John;Ann;Jessika;false"],
        svec!["3;Bob;Monika;Jerry;true"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn jsonl_simple_error() {
    let wrk = Workdir::new("jsonl");
    wrk.create_from_string(
        "data.jsonl",
        r#"{"id":1,"father":"Mark","mother":"Charlotte","oldest_child":"Tom","boy":true}
{"id":2,"father":"John","mother":"Ann","oldest_child":"Jessika","boy":false}
{"id":3,"father":"Bob","mother":"Monika","oldest_child":"Jerry","boy":true}
{"id":4,"father":"Gad","mother":"Maria","oldest_child":"Hesus"Espiritu","boy":true}
{"id":5,"father":"Donald","mother":"Melania","oldest_child":"Ivanka","boy":false}"#,
    );
    let mut cmd = wrk.command("jsonl");
    cmd.arg("data.jsonl");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_error(&mut cmd);
    // 4 and 5 are not displayed as jsonl encounters an error and just stops
    let expected = vec![
        svec!["id", "father", "mother", "oldest_child", "boy"],
        svec!["1", "Mark", "Charlotte", "Tom", "true"],
        svec!["2", "John", "Ann", "Jessika", "false"],
        svec!["3", "Bob", "Monika", "Jerry", "true"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn jsonl_simple_ignore_error() {
    let wrk = Workdir::new("jsonl");
    wrk.create_from_string(
        "data.jsonl",
        r#"{"id":1,"father":"Mark","mother":"Charlotte","oldest_child":"Tom","boy":true}
{"id":2,"father":"John","mother":"Ann","oldest_child":"Jessika","boy":false}
{"id":3,"father":"Bob","mother":"Monika","oldest_child":"Jerry","boy":true}
{"id":4,"father":"Gad","mother":"Maria","oldest_child":"Hesus"Espiritu","boy":true}
{"id":5,"father":"Donald","mother":"Melania","oldest_child":"Ivanka","boy":false}"#,
    );
    let mut cmd = wrk.command("jsonl");
    cmd.arg("--ignore-errors").arg("data.jsonl");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    // 4 is ignored as its invalid jsonl
    let expected = vec![
        svec!["id", "father", "mother", "oldest_child", "boy"],
        svec!["1", "Mark", "Charlotte", "Tom", "true"],
        svec!["2", "John", "Ann", "Jessika", "false"],
        svec!["3", "Bob", "Monika", "Jerry", "true"],
        svec!["5", "Donald", "Melania", "Ivanka", "false"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn jsonl_ignore_error_first_line_malformed() {
    let wrk = Workdir::new("jsonl_ignore_error_first_line_malformed");
    wrk.create_from_string(
        "data.jsonl",
        r#"{"id":1,"name":"Mark"Espiritu","oldest_child":"Tom"}
{"id":2,"name":"John","oldest_child":"Jessika"}
{"id":3,"name":"Bob","oldest_child":"Jerry"}"#,
    );
    let mut cmd = wrk.command("jsonl");
    cmd.arg("--ignore-errors").arg("data.jsonl");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    // line 1 is malformed; --ignore-errors must skip it and infer headers
    // from line 2 (the first parseable line).
    let expected = vec![
        svec!["id", "name", "oldest_child"],
        svec!["2", "John", "Jessika"],
        svec!["3", "Bob", "Jerry"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn jsonl_bare_scalars() {
    let wrk = Workdir::new("jsonl_bare_scalars");
    wrk.create_from_string("data.jsonl", "42\n\"hello\"\ntrue\nnull\n[1,2,3]");
    let mut cmd = wrk.command("jsonl");
    cmd.arg("data.jsonl");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    // top-level non-Object roots: header is the synthesized "value" column,
    // each row is the stringified root (null -> empty cell, array -> joined).
    let expected = vec![
        svec!["value"],
        svec!["42"],
        svec!["hello"],
        svec!["true"],
        svec![""],
        svec!["1,2,3"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn jsonl_error_line_number() {
    let wrk = Workdir::new("jsonl_error_line_number");
    wrk.create_from_string(
        "data.jsonl",
        r#"{"id":1,"name":"Alice"}
{"id":2,"name":"Bob"}
{"id":3,"name":"Carol"}
{"id":4,"name":"Dave"NOT_VALID}
{"id":5,"name":"Eve"}"#,
    );
    let mut cmd = wrk.command("jsonl");
    cmd.arg("data.jsonl");

    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(
        stderr.contains("Could not parse input line 4 as JSON"),
        "expected stderr to reference input line 4, got: {stderr}"
    );
}

#[test]
fn jsonl_nested() {
    let wrk = Workdir::new("jsonl");
    wrk.create_from_string(
        "data.jsonl",
        r#"{"id":1,"father":"Mark","mother":"Charlotte","children":["Tom"]}
{"id":2,"father":"John","mother":"Ann","children":["Jessika","Antony","Jack"]}
{"id":3,"father":"Bob","mother":"Monika","children":["Jerry","Karol"]}"#,
    );
    let mut cmd = wrk.command("jsonl");
    cmd.arg("data.jsonl");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["id", "father", "mother", "children"],
        svec!["1", "Mark", "Charlotte", "\"Tom\""],
        svec!["2", "John", "Ann", "\"Jessika\",\"Antony\",\"Jack\""],
        svec!["3", "Bob", "Monika", "\"Jerry\",\"Karol\""],
    ];
    assert_eq!(got, expected);
}

// --delimiter used to carry a docopt `[default: ,]`, which overrode both the output
// file's .tsv extension and QSV_DEFAULT_DELIMITER.
#[test]
fn jsonl_output_tsv_extension() {
    let wrk = Workdir::new("jsonl_output_tsv_extension");
    wrk.create_from_string("in.jsonl", "{\"a\":1,\"b\":2}\n");
    let mut cmd = wrk.command("jsonl");
    cmd.args(["in.jsonl", "-o", "out.tsv"]);
    wrk.assert_success(&mut cmd);
    assert_eq!(wrk.read_to_string("out.tsv").unwrap(), "a\tb\n1\t2\n");
}

#[test]
fn jsonl_default_delimiter_env() {
    let wrk = Workdir::new("jsonl_default_delimiter_env");
    wrk.create_from_string("in.jsonl", "{\"a\":1,\"b\":2}\n");
    let mut cmd = wrk.command("jsonl");
    cmd.env("QSV_DEFAULT_DELIMITER", ";").arg("in.jsonl");
    let got: String = wrk.stdout(&mut cmd);
    assert_eq!(got, "a;b\n1;2");
}

// A field that wasn't in the first line was left out of the CSV without any message. It is still
// left out, with exit code 0, but there is a warning now.
#[test]
fn jsonl_field_not_in_first_line() {
    for (name, data, line, field) in [
        (
            "new",
            "{\"a\":1}\n{\"a\":2,\"email\":\"x@y.com\"}",
            2,
            "email",
        ),
        (
            "nested",
            "{\"a\":{\"b\":1}}\n{\"a\":{\"b\":1}}\n{\"a\":{\"c\":2}}",
            3,
            "a.c",
        ),
        (
            "null_then_object",
            "{\"a\":null}\n{\"a\":{\"b\":1}}",
            2,
            "a.b",
        ),
        ("object_then_scalar", "{\"a\":{\"b\":1}}\n{\"a\":5}", 2, "a"),
    ] {
        let wrk = Workdir::new(&format!("jsonl_field_not_in_first_line_{name}"));
        wrk.create_from_string("data.jsonl", data);

        let mut cmd = wrk.command("jsonl");
        cmd.arg("data.jsonl");
        let output = wrk.output(&mut cmd);
        assert!(output.status.success(), "{name}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("1 input line(s) have fields that were left out")
                && stderr.contains(&format!("\"{field}\" on line {line}.")),
            "{name}: {stderr}"
        );
        // every line still gets a row
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert_eq!(stdout.lines().count(), data.lines().count() + 1, "{name}");
    }
}

#[test]
fn jsonl_counts_lines_with_fields_left_out() {
    let wrk = Workdir::new("jsonl_counts_lines_with_fields_left_out");
    wrk.create_from_string(
        "data.jsonl",
        "{\"a\":1}\n{\"a\":2,\"b\":1}\n{\"a\":3}\n{\"a\":4,\"c\":1,\"d\":1}\n{\"b\":2}",
    );

    let mut cmd = wrk.command("jsonl");
    // one line per batch, so that the count spans batches
    cmd.args(["--batch", "1"]).arg("data.jsonl");
    let output = wrk.output(&mut cmd);
    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("3 input line(s) have fields that were left out")
            && stderr.contains("\"b\" on line 2."),
        "{stderr}"
    );
}

#[test]
fn jsonl_missing_and_null_fields_are_empty() {
    let wrk = Workdir::new("jsonl_missing_and_null_fields_are_empty");
    wrk.create_from_string(
        "data.jsonl",
        "{\"a\":1,\"b\":{\"c\":2}}\n{\"b\":null}\n{\"b\":{\"c\":3},\"a\":4,\"d\":null,\"e\":{}}",
    );
    let mut cmd = wrk.command("jsonl");
    cmd.arg("data.jsonl");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["a", "b.c"],
        svec!["1", "2"],
        svec!["", ""],
        svec!["4", "3"],
    ];
    assert_eq!(got, expected);
}
