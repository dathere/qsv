use crate::workdir::Workdir;

#[test]
fn edit_by_col_name() {
    let wrk = Workdir::new("edit_by_col_name");
    wrk.create(
        "data.csv",
        vec![svec!["letter", "number"], svec!["a", "1"], svec!["b", "2"]],
    );

    let mut cmd = wrk.command("edit");
    cmd.arg("data.csv");
    cmd.arg("number");
    cmd.arg("0");
    cmd.arg("3");

    let got: String = wrk.stdout(&mut cmd);
    let expected = "letter,number
a,3
b,2"
    .to_string();
    assert_eq!(got, expected);
}

#[test]
fn edit_by_col_index() {
    let wrk = Workdir::new("edit_by_col_index");
    wrk.create(
        "data.csv",
        vec![svec!["letter", "number"], svec!["a", "1"], svec!["b", "2"]],
    );

    let mut cmd = wrk.command("edit");
    cmd.arg("data.csv");
    cmd.arg("1");
    cmd.arg("0");
    cmd.arg("3");

    let got: String = wrk.stdout(&mut cmd);
    let expected = "letter,number
a,3
b,2"
    .to_string();
    assert_eq!(got, expected);
}

#[test]
fn edit_first_header() {
    let wrk = Workdir::new("edit_first_header");
    wrk.create_from_string(
        "data.csv",
        "letter,number
a,1
b,2",
    );

    let mut cmd = wrk.command("edit");
    cmd.arg("data.csv");
    cmd.arg("letter");
    cmd.arg("0");
    cmd.arg("character");
    cmd.arg("--no-headers");

    let got: String = wrk.stdout(&mut cmd);
    let expected = "character,number
a,1
b,2"
    .to_string();
    assert_eq!(got, expected);
}

#[test]
fn edit_column_index_priority() {
    let wrk = Workdir::new("edit_column_index_priority");
    wrk.create_from_string(
        "data.csv",
        "letter,number,0
a,1,x
b,2,y",
    );

    let mut cmd = wrk.command("edit");
    cmd.arg("data.csv");
    cmd.arg("0");
    cmd.arg("0");
    cmd.arg("z");

    let got: String = wrk.stdout(&mut cmd);
    let expected = "letter,number,0
z,1,x
b,2,y"
        .to_string();
    assert_eq!(got, expected);
}

#[test]
fn edit_by_col_underscore() {
    let wrk = Workdir::new("edit_by_col_underscore");
    wrk.create(
        "data.csv",
        vec![svec!["letter", "number"], svec!["a", "1"], svec!["b", "2"]],
    );

    let mut cmd = wrk.command("edit");
    cmd.arg("data.csv");
    cmd.arg("_");
    cmd.arg("0");
    cmd.arg("3");

    let got: String = wrk.stdout(&mut cmd);
    let expected = "letter,number
a,3
b,2"
    .to_string();
    assert_eq!(got, expected);
}

#[test]
fn edit_in_place_no_extension() {
    let wrk = Workdir::new("edit_in_place_no_extension");
    wrk.create(
        "data",
        vec![svec!["letter", "number"], svec!["a", "1"], svec!["b", "2"]],
    );

    let mut cmd = wrk.command("edit");
    cmd.env("QSV_SKIP_FORMAT_CHECK", "1");
    cmd.arg("data");
    cmd.arg("number");
    cmd.arg("0");
    cmd.arg("3");
    cmd.arg("--in-place");

    cmd.output().unwrap();

    let test_file = wrk.path("data");
    let backup_file = wrk.path("data.bak");
    let got = std::fs::read_to_string(test_file).unwrap();
    let got_backup = std::fs::read_to_string(backup_file).unwrap();
    let expected = "letter,number\na,3\nb,2\n".to_string();
    let expected_backup = "letter,number\na,1\nb,2\n".to_string();
    assert_eq!(got, expected);
    assert_eq!(got_backup, expected_backup);
}

#[test]
fn edit_in_place_rejects_stdin() {
    let wrk = Workdir::new("edit_in_place_rejects_stdin");

    let mut cmd = wrk.command("edit");
    cmd.arg("-");
    cmd.arg("0");
    cmd.arg("0");
    cmd.arg("x");
    cmd.arg("--in-place");

    let got_stderr = wrk.output_stderr(&mut cmd);
    assert!(got_stderr.contains("--in-place requires an input file path"));
}

#[test]
fn edit_row_out_of_range_warns_on_stdout() {
    let wrk = Workdir::new("edit_row_out_of_range_warns_on_stdout");
    wrk.create(
        "data.csv",
        vec![svec!["letter", "number"], svec!["a", "1"], svec!["b", "2"]],
    );

    let mut cmd = wrk.command("edit");
    cmd.arg("data.csv");
    cmd.arg("number");
    cmd.arg("99");
    cmd.arg("3");

    let (got, got_stderr): (String, String) = wrk.stdout_and_stderr(&mut cmd);
    assert!(got_stderr.contains("row 99 not found"));
    assert!(got_stderr.contains("input passed through unchanged"));

    let expected = "letter,number\na,1\nb,2".to_string();
    assert_eq!(got, expected);
}

#[test]
fn edit_row_out_of_range_in_place_errors() {
    let wrk = Workdir::new("edit_row_out_of_range_in_place_errors");
    wrk.create(
        "data.csv",
        vec![svec!["letter", "number"], svec!["a", "1"], svec!["b", "2"]],
    );

    let mut cmd = wrk.command("edit");
    cmd.arg("data.csv");
    cmd.arg("number");
    cmd.arg("99");
    cmd.arg("3");
    cmd.arg("--in-place");

    let got_stderr = wrk.output_stderr(&mut cmd);
    assert!(got_stderr.contains("Row 99 not found"));

    // input must be untouched and no .bak created
    let test_file = wrk.path("data.csv");
    let backup_file = wrk.path("data.csv.bak");
    let got = std::fs::read_to_string(test_file).unwrap();
    let expected = "letter,number\na,1\nb,2\n".to_string();
    assert_eq!(got, expected);
    assert!(!backup_file.exists());
}

#[test]
fn edit_unknown_column_name_errors() {
    let wrk = Workdir::new("edit_unknown_column_name_errors");
    wrk.create(
        "data.csv",
        vec![svec!["letter", "number"], svec!["a", "1"], svec!["b", "2"]],
    );

    let mut cmd = wrk.command("edit");
    cmd.arg("data.csv");
    cmd.arg("nonexistent");
    cmd.arg("0");
    cmd.arg("3");

    let got_stderr = wrk.output_stderr(&mut cmd);
    assert!(got_stderr.contains("Invalid column selected."));
}

#[cfg(unix)]
#[test]
fn edit_in_place_rejects_symlink() {
    let wrk = Workdir::new("edit_in_place_rejects_symlink");
    wrk.create(
        "real.csv",
        vec![svec!["letter", "number"], svec!["a", "1"], svec!["b", "2"]],
    );
    std::os::unix::fs::symlink(wrk.path("real.csv"), wrk.path("link.csv")).unwrap();

    let mut cmd = wrk.command("edit");
    cmd.arg("link.csv");
    cmd.arg("number");
    cmd.arg("0");
    cmd.arg("3");
    cmd.arg("--in-place");

    let got_stderr = wrk.output_stderr(&mut cmd);
    assert!(got_stderr.contains("does not support symlinks"));

    // real file untouched, no .bak created
    let got_real = std::fs::read_to_string(wrk.path("real.csv")).unwrap();
    assert_eq!(got_real, "letter,number\na,1\nb,2\n");
    assert!(!wrk.path("real.csv.bak").exists());
    assert!(!wrk.path("link.csv.bak").exists());
}

#[test]
fn edit_in_place_existing_bak_errors() {
    let wrk = Workdir::new("edit_in_place_existing_bak_errors");
    wrk.create(
        "data.csv",
        vec![svec!["letter", "number"], svec!["a", "1"], svec!["b", "2"]],
    );
    // pre-existing backup
    std::fs::write(wrk.path("data.csv.bak"), b"old backup\n").unwrap();

    let mut cmd = wrk.command("edit");
    cmd.arg("data.csv");
    cmd.arg("number");
    cmd.arg("0");
    cmd.arg("3");
    cmd.arg("--in-place");

    let got_stderr = wrk.output_stderr(&mut cmd);
    assert!(got_stderr.contains("Backup file"));
    assert!(got_stderr.contains("already exists"));

    // input must be untouched and pre-existing .bak preserved
    let got_input = std::fs::read_to_string(wrk.path("data.csv")).unwrap();
    let got_backup = std::fs::read_to_string(wrk.path("data.csv.bak")).unwrap();
    assert_eq!(got_input, "letter,number\na,1\nb,2\n");
    assert_eq!(got_backup, "old backup\n");
}

#[test]
fn edit_column_index_out_of_range_errors() {
    let wrk = Workdir::new("edit_column_index_out_of_range_errors");
    wrk.create(
        "data.csv",
        vec![svec!["letter", "number"], svec!["a", "1"], svec!["b", "2"]],
    );

    let mut cmd = wrk.command("edit");
    cmd.arg("data.csv");
    cmd.arg("99");
    cmd.arg("0");
    cmd.arg("3");

    let got_stderr = wrk.output_stderr(&mut cmd);
    assert!(got_stderr.contains("Invalid column selected."));
}

#[test]
fn edit_in_place() {
    let wrk = Workdir::new("edit_in_place");
    wrk.create(
        "data.csv",
        vec![svec!["letter", "number"], svec!["a", "1"], svec!["b", "2"]],
    );

    let mut cmd = wrk.command("edit");
    cmd.arg("data.csv");
    cmd.arg("number");
    cmd.arg("0");
    cmd.arg("3");
    cmd.arg("--in-place");

    cmd.output().unwrap();

    let test_file = wrk.path("data.csv");
    let backup_file = wrk.path("data.csv.bak");
    let got = std::fs::read_to_string(test_file).unwrap();
    let got_backup = std::fs::read_to_string(backup_file).unwrap();
    let expected = "letter,number
a,3
b,2
"
    .to_string();
    let expected_backup = "letter,number
a,1
b,2
"
    .to_string();
    assert_eq!(got, expected);
    assert_eq!(got_backup, expected_backup);
}

#[test]
fn edit_in_place_keeps_delimiter() {
    let wrk = Workdir::new("edit_in_place_keeps_delimiter");
    for (file, delim) in [("data.tsv", "\t"), ("data.tab", "\t"), ("data.ssv", ";")] {
        let before = format!("letter{delim}number\na{delim}1\nb{delim}2\n");
        wrk.create_from_string(file, &before);

        let mut cmd = wrk.command("edit");
        cmd.args(["--in-place", file, "number", "0", "3,5"]);
        wrk.assert_success(&mut cmd);

        let got = wrk.read_to_string(file).unwrap();
        assert_eq!(got, before.replace('1', "3,5"), "{file}");
    }
}

#[test]
fn edit_in_place_keeps_snappy_compression() {
    let wrk = Workdir::new("edit_in_place_keeps_snappy_compression");
    wrk.create_from_string("data.tsv", "letter\tnumber\na\t1\nb\t2\n");
    let mut cmd = wrk.command("snappy");
    cmd.args(["compress", "data.tsv", "--output", "data.tsv.sz"]);
    wrk.assert_success(&mut cmd);

    let mut cmd = wrk.command("edit");
    cmd.args(["--in-place", "data.tsv.sz", "number", "0", "3"]);
    wrk.assert_success(&mut cmd);

    let mut cmd = wrk.command("snappy");
    cmd.args(["decompress", "data.tsv.sz"]);
    let got: String = wrk.stdout_on_success(&mut cmd);
    assert_eq!(got, "letter\tnumber\na\t3\nb\t2");
}

// these are converted to CSV on read, so an in-place edit would replace them with that CSV
fn assert_in_place_refused(wrk: &Workdir, file: &str) {
    let before = std::fs::read(wrk.path(file)).unwrap();

    let mut cmd = wrk.command("edit");
    cmd.args(["--in-place", file, "number", "0", "3"]);
    let stderr = wrk.output_stderr(&mut cmd);
    assert!(
        stderr.contains("cannot write") && stderr.contains("original format"),
        "{file}: {stderr}"
    );

    assert_eq!(std::fs::read(wrk.path(file)).unwrap(), before, "{file}");
    assert!(!wrk.path(&format!("{file}.bak")).exists(), "{file}");
}

#[test]
fn edit_in_place_refuses_zip() {
    use std::io::Write;

    let wrk = Workdir::new("edit_in_place_refuses_zip");
    let mut zw = zip::ZipWriter::new(std::fs::File::create(wrk.path("data.zip")).unwrap());
    zw.start_file("data.tsv", zip::write::SimpleFileOptions::default())
        .unwrap();
    zw.write_all(b"letter\tnumber\na\t1\n").unwrap();
    zw.finish().unwrap();

    assert_in_place_refused(&wrk, "data.zip");

    // it can still be edited into another file
    let mut cmd = wrk.command("edit");
    cmd.args(["data.zip", "number", "0", "3"]);
    let got: String = wrk.stdout_on_success(&mut cmd);
    assert_eq!(got, "letter,number\na,3");
}

#[cfg(feature = "polars")]
#[test]
fn edit_in_place_refuses_converted_formats() {
    let wrk = Workdir::new("edit_in_place_refuses_converted_formats");
    // refused by extension, before the contents are read
    for file in ["data.csv.gz", "data.tsv.zst", "data.parquet", "data.jsonl"] {
        wrk.create_from_string(file, "letter,number\na,1\n");
        assert_in_place_refused(&wrk, file);
    }
}

#[cfg(unix)]
#[test]
fn edit_in_place_keeps_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let wrk = Workdir::new("edit_in_place_keeps_permissions");
    for (file, mode) in [
        ("private.csv", 0o600),
        ("shared.csv", 0o644),
        ("group.csv", 0o664),
        ("readonly.csv", 0o444),
    ] {
        wrk.create_from_string(file, "letter,number\na,1\n");
        let path = wrk.path(file);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();

        let mut cmd = wrk.command("edit");
        cmd.args(["--in-place", file, "number", "0", "3"]);
        wrk.assert_success(&mut cmd);

        assert_eq!(wrk.read_to_string(file).unwrap(), "letter,number\na,3\n");
        let got = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(got, mode, "{file}: got {got:o}, expected {mode:o}");
    }
}
