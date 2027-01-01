use crate::workdir::Workdir;

#[test]
fn excel_open_xls() {
    let wrk = Workdir::new("excel_open_xls");

    let xls_file = wrk.load_test_file("excel-xls.xls");

    let mut cmd = wrk.command("excel");
    cmd.arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["URL", "City"],
        svec!["http://api.zippopotam.us/us/90210", "Beverly Hills"],
        svec!["http://api.zippopotam.us/us/94105", "San Francisco"],
        svec!["http://api.zippopotam.us/us/92802", "Anaheim"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn excel_cellerrors() {
    let wrk = Workdir::new("excel_cellerrors");

    let xls_file = wrk.load_test_file("excel-xlsx.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.args(["--sheet", "cellerrors"]).arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["col1", "col 2", "column-3"],
        svec!["1", "-50", "15"],
        svec!["2", "#DIV/0!", "#NAME?"],
        svec!["3", "50", "20"],
        svec!["4", "33.333333333333336", "3"],
        svec!["5", "25", "4"],
        svec!["#VALUE!", "#VALUE!", "#VALUE!"],
        svec!["7", "20", "#NAME?"],
        svec!["8", "Hello", "hello"],
        svec!["9", "abcd", "wxyz"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn excel_cellerrors_formula() {
    let wrk = Workdir::new("excel_cellerrors_formula");

    let xls_file = wrk.load_test_file("excel-xlsx.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.args(["--sheet", "cellerrors"])
        .args(["--error-format", "formula"])
        .arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["col1", "col 2", "column-3"],
        svec!["1", "-50", "15"],
        svec!["2", "#=100/0", "#=4*te"],
        svec!["3", "50", "20"],
        svec!["4", "33.333333333333336", "3"],
        svec!["5", "25", "4"],
        svec![
            "#=B7+12",
            "#=C7+20",
            "#=_xlfn._xlws.SORT(_xlfn.CHOOSECOLS(A3:B20, 3))"
        ],
        svec!["7", "20", "#=SUM(C2:C7)"],
        svec!["8", "Hello", "hello"],
        svec!["9", "abcd", "wxyz"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn excel_cellerrors_both() {
    let wrk = Workdir::new("excel_cellerrors_both");

    let xls_file = wrk.load_test_file("excel-xlsx.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.args(["--sheet", "cellerrors"])
        .args(["--error-format", "both"])
        .arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["col1", "col 2", "column-3"],
        svec!["1", "-50", "15"],
        svec!["2", "#DIV/0!: =100/0", "#NAME?: =4*te"],
        svec!["3", "50", "20"],
        svec!["4", "33.333333333333336", "3"],
        svec!["5", "25", "4"],
        svec![
            "#VALUE!: =B7+12",
            "#VALUE!: =C7+20",
            "#VALUE!: =_xlfn._xlws.SORT(_xlfn.CHOOSECOLS(A3:B20, 3))"
        ],
        svec!["7", "20", "#NAME?: =SUM(C2:C7)"],
        svec!["8", "Hello", "hello"],
        svec!["9", "abcd", "wxyz"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn excel_open_xls_delimiter() {
    let wrk = Workdir::new("excel_open_xls_delimiter");

    let xls_file = wrk.load_test_file("excel-xls.xls");

    let mut cmd = wrk.command("excel");
    cmd.args(["--delimiter", ";"]).arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["URL;City"],
        svec!["http://api.zippopotam.us/us/90210;Beverly Hills"],
        svec!["http://api.zippopotam.us/us/94105;San Francisco"],
        svec!["http://api.zippopotam.us/us/92802;Anaheim"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn excel_open_xlsx_readpassword() {
    let wrk = Workdir::new("excel_open_xlsx_readpassword");

    let xlsx_file = wrk.load_test_file("password-protected-password123.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg(xlsx_file);

    let got = wrk.stderr_on_error(&mut cmd);
    assert_eq!(got, "Xlsx error: Workbook is password protected\n");
}

#[test]
fn excel_open_ods_readpassword() {
    let wrk = Workdir::new("excel_open_ods_readpassword");

    let ods_file = wrk.load_test_file("password-protected-password123.ods");

    let mut cmd = wrk.command("excel");
    cmd.arg(ods_file);

    let got = wrk.stderr_on_error(&mut cmd);
    assert_eq!(got, "Ods error: Workbook is password protected\n");
}

#[test]
fn excel_open_flexible_xls() {
    let wrk = Workdir::new("excel_open_flexible_xls");

    let xls_file = wrk.load_test_file("excel-xls.xls");

    let mut cmd = wrk.command("excel");
    cmd.arg("--sheet")
        .arg("Flexibility Test")
        .arg("--flexible")
        .arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["URL", "City", ""],
        svec!["http://api.zippopotam.us/us/90210", "Beverly Hills", ""],
        svec!["http://api.zippopotam.us/us/94105", "San Francisco", ""],
        svec!["http://api.zippopotam.us/us/07094", "Secaucus", "NJ"],
        svec!["http://api.zippopotam.us/us/92802", "Anaheim", ""],
        svec!["http://api.zippopotam.us/us/10001", "New York", ""],
    ];
    assert_eq!(got, expected);
}

#[test]
fn excel_trim_xls() {
    let wrk = Workdir::new("excel_trim_xls");

    let xls_file = wrk.load_test_file("excel-xls.xls");

    let mut cmd = wrk.command("excel");
    cmd.arg("--sheet")
        .arg("trim test")
        .arg("--trim")
        .arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["col1", "col2", "col3"],
        svec!["a", "1", ""],
        svec!["b", "2", "white"],
        svec![
            "c",
            "3a",
            "the quick brown fox jumped over the lazy dog by the zigzag quarry site"
        ],
        svec!["d", "line1 line2 line3", "f"],
        svec!["e", "5c", "surrounded by en and em spaces"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn excel_date_xls() {
    let wrk = Workdir::new("excel_date_xls");

    let xls_file = wrk.load_test_file("excel-xls.xls");

    let mut cmd = wrk.command("excel");
    cmd.arg("--sheet").arg("date test").arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["date_col", "num_col", "col_Petsa", "just another col"],
        svec!["2001-12-25", "1", "1991-07-04", "foo"],
        svec!["2001-09-11 08:30:00", "3", "2021-01-06", "bar"],
        svec![
            "This is not a date and will be passed through",
            "5",
            "2001-09-11",
            "was"
        ],
        svec!["1970-01-01", "7", "2009-01-21", "here"],
        svec!["1989-12-31", "11", "2016-04-01", "42"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn excel_date_xls_dateformat() {
    let wrk = Workdir::new("excel_date_xls_dateformat");

    let xls_file = wrk.load_test_file("excel-xls.xls");

    let mut cmd = wrk.command("excel");
    cmd.arg("--sheet")
        .arg("date test")
        .args(["--date-format", "%+"])
        .arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["date_col", "num_col", "col_Petsa", "just another col"],
        svec!["2001-12-25", "1", "1991-07-04", "foo"],
        // the date format only applies to this one row
        svec!["2001-09-11 08:30:00", "3", "2021-01-06", "bar"],
        svec![
            "This is not a date and will be passed through",
            "5",
            "2001-09-11",
            "was"
        ],
        svec!["1970-01-01", "7", "2009-01-21", "here"],
        svec!["1989-12-31", "11", "2016-04-01", "42"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn excel_date_xlsx_date_format() {
    let wrk = Workdir::new("excel_date_xlsx_date_format");

    let xlsx_file = wrk.load_test_file("excel-xlsx.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg("--sheet")
        .arg("date_test")
        .args(["--date-format", "%a %Y-%m-%d %H:%M:%S"])
        .arg(xlsx_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["date", "plaincol"],
        svec![
            "Thu 1980-12-25",
            "it will still parse the dates below as date even if plaincol is not in the default \
             --dates-whitelist because the cell format was set to date"
        ],
        svec!["Tue 2001-09-11 08:30:00", "Tue 2001-09-11"],
        svec!["not a date", "Tue 2001-09-11 08:30:00"],
        svec![
            "Wednesday, Mar-14-2012",
            "the date below is not parsed as a date coz we didn't explicitly set the cell format \
             to a date format and \"plaincol\" is not in the --dates-whitelist"
        ],
        svec!["Tue 2001-09-11", "9/11/01 8:30 am"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn excel_xlsx_data_types() {
    let wrk = Workdir::new("excel_xlsx_data_types");

    let xlsx_file = wrk.load_test_file("excel-xlsx.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg("--sheet").arg("data types").arg(xlsx_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["int", "float", "bool", "date", "duration", "string", "emojis", "foreign"], 
        svec!["1", "1.1", "true", "2001-09-11", "PT37200S", "The", "The", "敏捷的棕色狐狸在森林里奔跑"], 
        svec!["2", "1.32434354545454", "false", "2023-10-07", "PT85523S", "quick", "🍔", "Franz jagt im komplett verwahrlosten Taxi quer durch Bayern"], 
        svec!["3", "0.423546456564534", "1", "1941-12-07", "PT110723S", "brown", "is", "Le rusé goupil franchit d'un bond le chien somnolent."], 
        svec!["4", "-54545.6565756785", "0", "2001-09-11 08:30:00", "PT84600S", "fox", "💩", "El rápido zorro marrón"], 
        svec!["5", "-5446563454.43546", "true", "1945-08-06 08:15:00", "PT40S", "jumped", "🙀", "いろはにほへとちりぬるをわかよたれそつねならむうゐのおくやまけふこえてあさきゆめみしゑひもせす"]
    ];
    assert_eq!(got, expected);
}

#[test]
fn excel_date_xlsx() {
    let wrk = Workdir::new("excel_date_xls");

    let xlsx_file = wrk.load_test_file("excel-xlsx.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg("--sheet").arg("date_test").arg(xlsx_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["date", "plaincol"],
        svec![
            "1980-12-25",
            "it will still parse the dates below as date even if plaincol is not in the default \
             --dates-whitelist because the cell format was set to date"
        ],
        svec!["2001-09-11 08:30:00", "2001-09-11"],
        svec!["not a date", "2001-09-11 08:30:00"],
        svec![
            "Wednesday, Mar-14-2012",
            "the date below is not parsed as a date coz we didn't explicitly set the cell format \
             to a date format and \"plaincol\" is not in the --dates-whitelist"
        ],
        svec!["2001-09-11", "9/11/01 8:30 am"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn excel_open_ods() {
    let wrk = Workdir::new("excel_open_ods");

    let ods_file = wrk.load_test_file("excel-ods.ods");

    let mut cmd = wrk.command("excel");
    cmd.arg(ods_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["URL", "City"],
        svec!["http://api.zippopotam.us/us/90210", "Beverly Hills"],
        svec!["http://api.zippopotam.us/us/94105", "San Francisco"],
        svec!["http://api.zippopotam.us/us/92802", "Anaheim"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn excel_open_xlsx() {
    let wrk = Workdir::new("excel_open_xlsx");

    let xlsx_file = wrk.load_test_file("excel-xlsx.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg(xlsx_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["URL", "City", "number", "date"],
        svec![
            "http://api.zippopotam.us/us/90210",
            "Beverly Hills",
            "42",
            "2001-09-11 08:30:00"
        ],
        svec![
            "http://api.zippopotam.us/us/94105",
            "San Francisco",
            "3.14",
            "not a date"
        ],
        svec![
            "http://api.zippopotam.us/us/92802",
            "Anaheim",
            "3.14159265358979",
            "2021-01-06"
        ],
        svec![
            "http://api.zippopotam.us/us/10013",
            "Manhattan",
            "1.5",
            "123.45"
        ],
        svec![
            "google.com",
            "Mountain View",
            "20.02",
            "2021-07-04 22:03:00"
        ],
        svec!["apple.com", "Cupertino", "37", "Wednesday, March 14, 2012"],
        svec!["amazon.com", "Seattle", "14.23", "2012-03-14"],
        svec!["microsoft.com", "Redmond", "14.201", "2012-03-14 15:30:00"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn excel_last_sheet() {
    let wrk = Workdir::new("excel_last_sheet");

    let xls_file = wrk.load_test_file("excel-xls.xls");

    let mut cmd = wrk.command("excel");
    cmd.arg("--sheet").arg("-1").arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["Last sheet col1", "Last-2"],
        svec!["a", "5"],
        svec!["b", "4"],
        svec!["c", "3"],
        svec!["d", "2"],
        svec!["e", "1"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn excel_invalid_sheet_index() {
    let wrk = Workdir::new("excel_invalid_sheet_index");

    let xls_file = wrk.load_test_file("excel-xls.xls");

    let mut cmd = wrk.command("excel");
    cmd.arg("--sheet").arg("100").arg(xls_file);

    let got = wrk.stderr_on_error(&mut cmd);
    let expected = "usage error: sheet index 100 is greater than number of sheets 8\n".to_string();
    assert_eq!(got, expected);
}

#[test]
fn excel_invalid_sheet_neg_index() {
    let wrk = Workdir::new("excel_invalid_sheet_neg_index");

    let xls_file = wrk.load_test_file("excel-xls.xls");

    let mut cmd = wrk.command("excel");
    cmd.arg("--sheet").arg("-100").arg(xls_file);

    let got = wrk.stderr_on_error(&mut cmd);
    let expected = "usage error: negative sheet index -100 is out of range for 8 sheets\n";
    assert_eq!(got, expected);
}

#[test]
fn excel_sheet_name() {
    let wrk = Workdir::new("excel_sheet_name");

    let xls_file = wrk.load_test_file("excel-xls.xls");

    let mut cmd = wrk.command("excel");
    cmd.arg("--sheet").arg("Middle").arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["Middle sheet col1", "Middle-2"],
        svec!["z", "3.14159265358979"],
        svec!["y", "42"],
        svec!["x", "33"],
        svec!["w", "7"],
        svec!["v", "3.14159265358979"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn excel_xls_float_handling_516() {
    let wrk = Workdir::new("excel_float_handling");

    let xls_file = wrk.load_test_file("testexcel-issue-516.xls");

    let mut cmd = wrk.command("excel");
    cmd.arg("--sheet").arg("Middle").arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["id", "amount", "color"],
        svec!["1", "20.02", "green"],
        svec!["2", "37", "red"],
        svec!["3", "14.23", "blue"],
        svec!["4", "14.2", "pink"],
        svec!["5", "14.201", "grey"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn excel_case_insensitive_sheet_name() {
    let wrk = Workdir::new("excel_case_insensitive_sheet_name");

    let xls_file = wrk.load_test_file("excel-xls.xls");

    let mut cmd = wrk.command("excel");
    cmd.arg("--sheet").arg("miDDlE").arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["Middle sheet col1", "Middle-2"],
        svec!["z", "3.14159265358979"],
        svec!["y", "42"],
        svec!["x", "33"],
        svec!["w", "7"],
        svec!["v", "3.14159265358979"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn excel_metadata() {
    let wrk = Workdir::new("excel_metadata");

    let xls_file = wrk.load_test_file("excel-xls.xls");

    let mut cmd = wrk.command("excel");
    cmd.arg("--metadata").arg("csv").arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec![
            "index",
            "sheet_name",
            "type",
            "visible",
            "headers",
            "column_count",
            "row_count",
            "safe_headers",
            "safe_headers_count",
            "unsafe_headers",
            "unsafe_headers_count",
            "duplicate_headers_count"
        ],
        svec![
            "0",
            "First",
            "WorkSheet",
            "Visible",
            "[\"URL\", \"City\"]",
            "2",
            "4",
            "[\"URL\", \"City\"]",
            "2",
            "[]",
            "0",
            "0"
        ],
        svec![
            "1",
            "Flexibility Test",
            "WorkSheet",
            "Visible",
            "[\"URL\", \"City\", \"\"]",
            "3",
            "6",
            "[\"URL\", \"City\"]",
            "2",
            "[\"\"]",
            "1",
            "0"
        ],
        svec![
            "2",
            "Middle",
            "WorkSheet",
            "Visible",
            "[\"Middle sheet col1\", \"Middle-2\"]",
            "2",
            "6",
            "[\"Middle sheet col1\", \"Middle-2\"]",
            "2",
            "[]",
            "0",
            "0"
        ],
        svec![
            "3",
            "Sheet1",
            "WorkSheet",
            "Visible",
            "[]",
            "0",
            "0",
            "[]",
            "0",
            "[]",
            "0",
            "0"
        ],
        svec![
            "4",
            "trim test",
            "WorkSheet",
            "Visible",
            "[\"col1\", \"   col2\", \"col3\"]",
            "3",
            "6",
            "[\"col1\", \"col3\"]",
            "2",
            "[\"   col2\"]",
            "1",
            "0"
        ],
        svec![
            "5",
            "date test",
            "WorkSheet",
            "Visible",
            "[\"date_col\", \"num_col\", \"col_Petsa\", \"just another col\"]",
            "4",
            "6",
            "[\"date_col\", \"num_col\", \"col_Petsa\", \"just another col\"]",
            "4",
            "[]",
            "0",
            "0"
        ],
        svec![
            "6",
            "NoData",
            "WorkSheet",
            "Visible",
            "[\"col1\", \"col2\", \"col3\", \"col4\"]",
            "4",
            "1",
            "[\"col1\", \"col2\", \"col3\", \"col4\"]",
            "4",
            "[]",
            "0",
            "0"
        ],
        svec![
            "7",
            "Last",
            "WorkSheet",
            "Visible",
            "[\"Last sheet col1\", \"Last-2\"]",
            "2",
            "6",
            "[\"Last sheet col1\", \"Last-2\"]",
            "2",
            "[]",
            "0",
            "0"
        ],
    ];
    assert_eq!(got, expected);
}

#[test]
fn excel_short_metadata() {
    let wrk = Workdir::new("excel_short_metadata");

    let xls_file = wrk.load_test_file("excel-xls.xls");

    let mut cmd = wrk.command("excel");
    cmd.arg("--metadata").arg("short").arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["index", "sheet_name", "type", "visible"],
        svec!["0", "First", "WorkSheet", "Visible"],
        svec!["1", "Flexibility Test", "WorkSheet", "Visible"],
        svec!["2", "Middle", "WorkSheet", "Visible"],
        svec!["3", "Sheet1", "WorkSheet", "Visible"],
        svec!["4", "trim test", "WorkSheet", "Visible"],
        svec!["5", "date test", "WorkSheet", "Visible"],
        svec!["6", "NoData", "WorkSheet", "Visible"],
        svec!["7", "Last", "WorkSheet", "Visible"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn excel_metadata_pretty_json() {
    let wrk = Workdir::new("excel_metadata");

    let xls_file = wrk.load_test_file("excel-xls.xls");

    let mut cmd = wrk.command("excel");
    cmd.arg("--metadata").arg("J").arg(xls_file);

    let got: String = wrk.stdout_on_success(&mut cmd);

    let expected = r#"excel-xls.xls","format": "Excel: xls","sheet_count": 8,"has_1904_epoch": false,"sheet": [
    {
      "index": 0,"name": "First","typ": "WorkSheet","visible": "Visible","headers": [
        "URL",
        "City"
      ],"column_count": 2,"row_count": 4,"safe_headers": [
        "URL",
        "City"
      ],"safe_headers_count": 2,"unsafe_headers": [],"unsafe_headers_count": 0,"duplicate_headers_count": 0
    },
    {
      "index": 1,"name": "Flexibility Test","typ": "WorkSheet","visible": "Visible","headers": [
        "URL",
        "City",
        ""
      ],"column_count": 3,"row_count": 6,"safe_headers": [
        "URL",
        "City"
      ],"safe_headers_count": 2,"unsafe_headers": [
        ""
      ],"unsafe_headers_count": 1,"duplicate_headers_count": 0
    },
    {
      "index": 2,"name": "Middle","typ": "WorkSheet","visible": "Visible","headers": [
        "Middle sheet col1",
        "Middle-2"
      ],"column_count": 2,"row_count": 6,"safe_headers": [
        "Middle sheet col1",
        "Middle-2"
      ],"safe_headers_count": 2,"unsafe_headers": [],"unsafe_headers_count": 0,"duplicate_headers_count": 0
    },
    {
      "index": 3,"name": "Sheet1","typ": "WorkSheet","visible": "Visible","headers": [],"column_count": 0,"row_count": 0,"safe_headers": [],"safe_headers_count": 0,"unsafe_headers": [],"unsafe_headers_count": 0,"duplicate_headers_count": 0
    },
    {
      "index": 4,"name": "trim test","typ": "WorkSheet","visible": "Visible","headers": [
        "col1",
        "   col2",
        "col3"
      ],"column_count": 3,"row_count": 6,"safe_headers": [
        "col1",
        "col3"
      ],"safe_headers_count": 2,"unsafe_headers": [
        "   col2"
      ],"unsafe_headers_count": 1,"duplicate_headers_count": 0
    },
    {
      "index": 5,"name": "date test","typ": "WorkSheet","visible": "Visible","headers": [
        "date_col",
        "num_col",
        "col_Petsa",
        "just another col"
      ],"column_count": 4,"row_count": 6,"safe_headers": [
        "date_col",
        "num_col",
        "col_Petsa",
        "just another col"
      ],"safe_headers_count": 4,"unsafe_headers": [],"unsafe_headers_count": 0,"duplicate_headers_count": 0
    },
    {
      "index": 6,"name": "NoData","typ": "WorkSheet","visible": "Visible","headers": [
        "col1",
        "col2",
        "col3",
        "col4"
      ],"column_count": 4,"row_count": 1,"safe_headers": [
        "col1",
        "col2",
        "col3",
        "col4"
      ],"safe_headers_count": 4,"unsafe_headers": [],"unsafe_headers_count": 0,"duplicate_headers_count": 0
    },
    {
      "index": 7,"name": "Last","typ": "WorkSheet","visible": "Visible","headers": [
        "Last sheet col1",
        "Last-2"
      ],"column_count": 2,"row_count": 6,"safe_headers": [
        "Last sheet col1",
        "Last-2"
      ],"safe_headers_count": 2,"unsafe_headers": [],"unsafe_headers_count": 0,"duplicate_headers_count": 0
    }
  ],"names": [
    {
      "name": "_xlfn._FV","formula": "Unsupported ptg: 1c"
    }
  ],"name_count": 1,"tables": [],"table_count": 0
}"#;
    assert!(got.ends_with(expected));
}

#[test]
fn excel_metadata_xlsx_ranges_tables_pretty_json() {
    let wrk = Workdir::new("excel_metadata");

    let xls_file = wrk.load_test_file("excel-xlsx.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg("--metadata").arg("J").arg(xls_file);

    let got: String = wrk.stdout_on_success(&mut cmd);

    let expected = r#"excel-xlsx.xlsx","format": "Excel: xlsx","sheet_count": 7,"has_1904_epoch": false,"sheet": [
    {
      "index": 0,"name": "Sheet1","typ": "WorkSheet","visible": "Visible","headers": [
        "URL",
        "City",
        "number",
        "date"
      ],"column_count": 4,"row_count": 9,"safe_headers": [
        "URL",
        "City",
        "number",
        "date"
      ],"safe_headers_count": 4,"unsafe_headers": [],"unsafe_headers_count": 0,"duplicate_headers_count": 0
    },
    {
      "index": 1,"name": "safe_header_name_test","typ": "WorkSheet","visible": "Visible","headers": [
        "col1",
        "  col with leading and trailing spaces.  ",
        "123_starts_with_123",
        "With * / special ? ! Characters. ",
        "col1",
        "col1",
        "The quick BROWN fox with a very long column name is now jumping over a lazy dog by the zigzag quarry site",
        "!!!date???"
      ],"column_count": 8,"row_count": 6,"safe_headers": [
        "col1"
      ],"safe_headers_count": 1,"unsafe_headers": [
        "  col with leading and trailing spaces.  ",
        "123_starts_with_123",
        "With * / special ? ! Characters. ",
        "The quick BROWN fox with a very long column name is now jumping over a lazy dog by the zigzag quarry site",
        "!!!date???"
      ],"unsafe_headers_count": 5,"duplicate_headers_count": 2
    },
    {
      "index": 2,"name": "date_test","typ": "WorkSheet","visible": "Visible","headers": [
        "date",
        "plaincol"
      ],"column_count": 2,"row_count": 6,"safe_headers": [
        "date",
        "plaincol"
      ],"safe_headers_count": 2,"unsafe_headers": [],"unsafe_headers_count": 0,"duplicate_headers_count": 0
    },
    {
      "index": 3,"name": "data types","typ": "WorkSheet","visible": "Visible","headers": [
        "int",
        "float",
        "bool",
        "date",
        "duration",
        "string",
        "emojis",
        "foreign"
      ],"column_count": 8,"row_count": 6,"safe_headers": [
        "int",
        "float",
        "bool",
        "date",
        "duration",
        "string",
        "emojis",
        "foreign"
      ],"safe_headers_count": 8,"unsafe_headers": [],"unsafe_headers_count": 0,"duplicate_headers_count": 0
    },
    {
      "index": 4,"name": "cellerrors","typ": "WorkSheet","visible": "Visible","headers": [
        "col1",
        "col 2",
        "column-3"
      ],"column_count": 3,"row_count": 10,"safe_headers": [
        "col1",
        "col 2",
        "column-3"
      ],"safe_headers_count": 3,"unsafe_headers": [],"unsafe_headers_count": 0,"duplicate_headers_count": 0
    },
    {
      "index": 5,"name": "Sheet2","typ": "WorkSheet","visible": "Visible","headers": [
        "col1",
        "col2",
        "col3",
        "",
        "",
        "",
        "",
        "",
        ""
      ],"column_count": 9,"row_count": 24,"safe_headers": [
        "col1",
        "col2",
        "col3"
      ],"safe_headers_count": 3,"unsafe_headers": [
        "",
        "",
        "",
        "",
        "",
        ""
      ],"unsafe_headers_count": 6,"duplicate_headers_count": 5
    },
    {
      "index": 6,"name": "firstnonemptyrow","typ": "WorkSheet","visible": "Visible","headers": [
        "col1",
        "col2",
        "col3",
        "col4"
      ],"column_count": 4,"row_count": 6,"safe_headers": [
        "col1",
        "col2",
        "col3",
        "col4"
      ],"safe_headers_count": 4,"unsafe_headers": [],"unsafe_headers_count": 0,"duplicate_headers_count": 0
    }
  ],"names": [
    {
      "name": "testname","formula": "cellerrors!$C$6"
    },
    {
      "name": "TestNamedRange","formula": "Sheet2!$C$20:$E$24"
    }
  ],"name_count": 2,"tables": [
    {
      "name": "Table1","sheet": "Sheet2","columns": [
        "tabc1",
        "tabc2",
        "tabc3"
      ],"column_count": 3
    }
  ],"table_count": 1
}"#;
    assert!(got.ends_with(expected));
}

#[test]
fn ods_metadata() {
    let wrk = Workdir::new("ods_metadata");

    let xls_file = wrk.load_test_file("excel-ods.ods");

    let mut cmd = wrk.command("excel");
    cmd.arg("--metadata").arg("c").arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec![
            "index",
            "sheet_name",
            "type",
            "visible",
            "headers",
            "column_count",
            "row_count",
            "safe_headers",
            "safe_headers_count",
            "unsafe_headers",
            "unsafe_headers_count",
            "duplicate_headers_count"
        ],
        svec![
            "0",
            "Sheet1",
            "WorkSheet",
            "Visible",
            "[\"URL\", \"City\"]",
            "2",
            "4",
            "[\"URL\", \"City\"]",
            "2",
            "[]",
            "0",
            "0"
        ],
    ];

    assert_eq!(got, expected);
}

#[test]
fn ods_short_metadata() {
    let wrk = Workdir::new("ods_short_metadata");

    let xls_file = wrk.load_test_file("excel-ods.ods");

    let mut cmd = wrk.command("excel");
    cmd.arg("--metadata").arg("s").arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["index", "sheet_name", "type", "visible"],
        svec!["0", "Sheet1", "WorkSheet", "Visible"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn ods_metadata_pretty_json() {
    let wrk = Workdir::new("ods_metadata_pretty_json");

    let xls_file = wrk.load_test_file("excel-ods.ods");

    let mut cmd = wrk.command("excel");
    cmd.arg("--metadata").arg("J").arg(xls_file);

    let got: String = wrk.stdout_on_success(&mut cmd);
    let expected = r#"excel-ods.ods","format": "ODS","sheet_count": 1,"sheet": [
    {
      "index": 0,"name": "Sheet1","typ": "WorkSheet","visible": "Visible","headers": [
        "URL",
        "City"
      ],"column_count": 2,"row_count": 4,"safe_headers": [
        "URL",
        "City"
      ],"safe_headers_count": 2,"unsafe_headers": [],"unsafe_headers_count": 0,"duplicate_headers_count": 0
    }
  ],"names": [],"name_count": 0,"tables": [],"table_count": 0
}"#;

    assert!(got.ends_with(expected));
}

#[test]
fn excel_metadata_sheet_types() {
    let wrk = Workdir::new("excel_metadata_sheet_types");

    let xls_file = wrk.load_test_file("any_sheets.xls");

    let mut cmd = wrk.command("excel");
    cmd.arg("--metadata").arg("csv").arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec![
            "index",
            "sheet_name",
            "type",
            "visible",
            "headers",
            "column_count",
            "row_count",
            "safe_headers",
            "safe_headers_count",
            "unsafe_headers",
            "unsafe_headers_count",
            "duplicate_headers_count"
        ],
        svec![
            "0",
            "Visible",
            "WorkSheet",
            "Visible",
            "[\"1\", \"2\"]",
            "2",
            "5",
            "[]",
            "0",
            "[\"1\", \"2\"]",
            "2",
            "0"
        ],
        svec![
            "1",
            "Hidden",
            "WorkSheet",
            "Hidden",
            "[\"1\", \"2\"]",
            "2",
            "3",
            "[]",
            "0",
            "[\"1\", \"2\"]",
            "2",
            "0"
        ],
        svec![
            "2",
            "VeryHidden",
            "WorkSheet",
            "VeryHidden",
            "[]",
            "0",
            "0",
            "[]",
            "0",
            "[]",
            "0",
            "0"
        ],
        svec![
            "3",
            "Chart",
            "ChartSheet",
            "Visible",
            "[\"1\", \"2\"]",
            "2",
            "3",
            "[]",
            "0",
            "[\"1\", \"2\"]",
            "2",
            "0"
        ],
    ];
    assert_eq!(got, expected);
}

#[test]
fn excel_metadata_sheet_types_xlsx() {
    let wrk = Workdir::new("excel_metadata_sheet_types_xlsx");

    let xlsx_file = wrk.load_test_file("any_sheets.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg("--metadata").arg("csv").arg(xlsx_file);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec![
            "index",
            "sheet_name",
            "type",
            "visible",
            "headers",
            "column_count",
            "row_count",
            "safe_headers",
            "safe_headers_count",
            "unsafe_headers",
            "unsafe_headers_count",
            "duplicate_headers_count"
        ],
        svec![
            "0",
            "Visible",
            "WorkSheet",
            "Visible",
            "[\"1\", \"2\"]",
            "2",
            "5",
            "[]",
            "0",
            "[\"1\", \"2\"]",
            "2",
            "0"
        ],
        svec![
            "1",
            "Hidden",
            "WorkSheet",
            "Hidden",
            "[]",
            "0",
            "0",
            "[]",
            "0",
            "[]",
            "0",
            "0"
        ],
        svec![
            "2",
            "VeryHidden",
            "WorkSheet",
            "VeryHidden",
            "[]",
            "0",
            "0",
            "[]",
            "0",
            "[]",
            "0",
            "0"
        ],
        // we don't get metadata for chart sheets in xlsx
        svec![
            "3",
            "Chart",
            "ChartSheet",
            "Visible",
            "[]",
            "0",
            "0",
            "[]",
            "0",
            "[]",
            "0",
            "0"
        ],
    ];
    assert_eq!(got, expected);
}

#[test]
fn excel_metadata_sheet_types_xlsx_short_json() {
    let wrk = Workdir::new("excel_metadata_sheet_types_xlsx_short_json");

    let xlsx_file = wrk.load_test_file("any_sheets.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg("--metadata").arg("S").arg(xlsx_file);

    let got: String = wrk.stdout_on_success(&mut cmd);
    let expected = r#"any_sheets.xlsx","format":"xlsx","sheet_count":4,"has_1904_epoch":false,"sheet":[{"index":0,"name":"Visible","typ":"WorkSheet","visible":"Visible"},{"index":1,"name":"Hidden","typ":"WorkSheet","visible":"Hidden"},{"index":2,"name":"VeryHidden","typ":"WorkSheet","visible":"VeryHidden"},{"index":3,"name":"Chart","typ":"ChartSheet","visible":"Visible"}]}"#;
    assert!(got.ends_with(expected));
}

#[test]
fn excel_metadata_1904_epoch_xlsx_short_json() {
    // excel-1904-epoch.xlsx was generated with openpyxl using
    // CALENDAR_MAC_1904, which sets <workbookPr date1904="1"/> — calamine's
    // has_1904_epoch() should pick this up and qsv must surface it as
    // `"has_1904_epoch":true` in the metadata output.
    let wrk = Workdir::new("excel_metadata_1904_epoch_xlsx_short_json");

    let xlsx_file = wrk.load_test_file("excel-1904-epoch.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg("--metadata").arg("S").arg(xlsx_file);

    let got: String = wrk.stdout_on_success(&mut cmd);
    let expected = r#"excel-1904-epoch.xlsx","format":"xlsx","sheet_count":1,"has_1904_epoch":true,"sheet":[{"index":0,"name":"Dates1904","typ":"WorkSheet","visible":"Visible"}]}"#;
    assert!(got.ends_with(expected));
}

#[test]
fn excel_metadata_sheet_types_xlsb() {
    let wrk = Workdir::new("excel_metadata_sheet_types_xlsb");

    let xlsb_file = wrk.load_test_file("any_sheets.xlsb");

    let mut cmd = wrk.command("excel");
    cmd.arg("--metadata").arg("csv").arg(xlsb_file);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec![
            "index",
            "sheet_name",
            "type",
            "visible",
            "headers",
            "column_count",
            "row_count",
            "safe_headers",
            "safe_headers_count",
            "unsafe_headers",
            "unsafe_headers_count",
            "duplicate_headers_count"
        ],
        svec![
            "0",
            "Visible",
            "WorkSheet",
            "Visible",
            "[\"1\", \"2\"]",
            "2",
            "5",
            "[]",
            "0",
            "[\"1\", \"2\"]",
            "2",
            "0"
        ],
        svec![
            "1",
            "Hidden",
            "WorkSheet",
            "Hidden",
            "[]",
            "0",
            "0",
            "[]",
            "0",
            "[]",
            "0",
            "0"
        ],
        svec![
            "2",
            "VeryHidden",
            "WorkSheet",
            "VeryHidden",
            "[]",
            "0",
            "0",
            "[]",
            "0",
            "[]",
            "0",
            "0"
        ],
        // we don't get metadata for chart sheets in xlsb
        svec![
            "3",
            "Chart",
            "ChartSheet",
            "Visible",
            "[]",
            "0",
            "0",
            "[]",
            "0",
            "[]",
            "0",
            "0"
        ],
    ];
    assert_eq!(got, expected);
}

#[test]
fn excel_metadata_sheet_types_ods() {
    let wrk = Workdir::new("excel_metadata_sheet_types_ods");

    let ods_file = wrk.load_test_file("any_sheets.ods");

    let mut cmd = wrk.command("excel");
    cmd.arg("--metadata").arg("csv").arg(ods_file);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec![
            "index",
            "sheet_name",
            "type",
            "visible",
            "headers",
            "column_count",
            "row_count",
            "safe_headers",
            "safe_headers_count",
            "unsafe_headers",
            "unsafe_headers_count",
            "duplicate_headers_count"
        ],
        svec![
            "0",
            "Visible",
            "WorkSheet",
            "Visible",
            "[\"1\", \"2\"]",
            "2",
            "5",
            "[]",
            "0",
            "[\"1\", \"2\"]",
            "2",
            "0"
        ],
        svec![
            "1",
            "Hidden",
            "WorkSheet",
            "Hidden",
            "[]",
            "0",
            "0",
            "[]",
            "0",
            "[]",
            "0",
            "0"
        ],
        svec![
            "2",
            "VeryHidden",
            "WorkSheet",
            "Hidden",
            "[]",
            "0",
            "0",
            "[]",
            "0",
            "[]",
            "0",
            "0"
        ],
        svec![
            "3",
            "Chart",
            "WorkSheet",
            "Visible",
            "[]",
            "0",
            "0",
            "[]",
            "0",
            "[]",
            "0",
            "0"
        ],
    ];
    assert_eq!(got, expected);
}

#[test]
fn excel_message() {
    let wrk = Workdir::new("excel_message");

    let xls_file = wrk.load_test_file("excel-xls.xls");

    let mut cmd = wrk.command("excel");
    cmd.arg("--sheet").arg("Middle").arg(xls_file);

    let got = wrk.output_stderr(&mut cmd);
    assert_eq!(got, "5 2-column rows exported from \"Middle\" sheet\n");
}

#[test]
fn excel_empty_sheet_message() {
    let wrk = Workdir::new("excel_empty_sheet_message");

    let xls_file = wrk.load_test_file("excel-xls.xls");

    let mut cmd = wrk.command("excel");
    cmd.arg("--sheet").arg("nodata").arg(xls_file);

    let got = wrk.output_stderr(&mut cmd);
    assert_eq!(got, "0 4-column rows exported from \"NoData\" sheet\n");
}

#[test]
fn excel_empty_sheet2_message() {
    let wrk = Workdir::new("excel_empty_sheet2_message");

    let xls_file = wrk.load_test_file("excel-xls.xls");

    let mut cmd = wrk.command("excel");
    cmd.arg("--sheet").arg("Sheet1").arg(xls_file);

    let got = wrk.stderr_on_error(&mut cmd);
    assert_eq!(got, "\"Sheet: Sheet1 \"is empty.\n");
}

#[test]
fn excel_integer_headers() {
    let wrk = Workdir::new("excel_integer_headers");

    let xls_file = wrk.load_test_file("excel-numeric-header.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["location ", "2020", "2021", "2022"],
        svec!["Here", "1", "2", "3"],
        svec!["There", "4", "5", "6"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn excel_range_cols() {
    let wrk = Workdir::new("excel_range_cols");

    let xls_file = wrk.load_test_file("excel-range.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg("--range").arg("a:b").arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["A", "B"], svec!["2", "3"], svec!["3", "4"]];

    assert_eq!(got, expected);
}

#[test]
fn excel_range_rowcols() {
    let wrk = Workdir::new("excel_range_rowcols");

    let xls_file = wrk.load_test_file("excel-range.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg("--range").arg("d2:e2").arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["5", "6"]];

    assert_eq!(got, expected);
}

#[test]
fn excel_range_double_letter_cols() {
    let wrk = Workdir::new("excel_range_double_letter_cols");

    let xls_file = wrk.load_test_file("excel-range.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg("--range").arg("z1:ab2").arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["Z", "AA", "AB"], svec!["27", "28", "29"]];

    assert_eq!(got, expected);
}

#[test]
fn excel_neg_float() {
    let wrk = Workdir::new("excel_neg_float");

    let xls_file = wrk.load_test_file("excel-rounding.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg("--range").arg("b2:b").arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["-100.01"], svec!["-200.02"]];

    assert_eq!(got, expected);
}

#[test]
fn excel_small_neg_float() {
    let wrk = Workdir::new("excel_small_neg_float");

    let xls_file = wrk.load_test_file("excel-rounding.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg("--range").arg("c2:c").arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["-0.01"], svec!["-0.02"]];

    assert_eq!(got, expected);
}

#[test]
fn excel_neg_int() {
    let wrk = Workdir::new("excel_neg_int");

    let xls_file = wrk.load_test_file("excel-rounding.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg("--range").arg("d2:d").arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["-1"], svec!["-2"]];

    assert_eq!(got, expected);
}

#[test]
fn excel_zero() {
    let wrk = Workdir::new("excel_zero");

    let xls_file = wrk.load_test_file("excel-rounding.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg("--range").arg("e2:e").arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["0"], svec!["0"]];

    assert_eq!(got, expected);
}

#[test]
fn excel_small_pos_float() {
    let wrk = Workdir::new("excel_small_pos_float");

    let xls_file = wrk.load_test_file("excel-rounding.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg("--range").arg("f2:f").arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["0.01"], svec!["0.02"]];

    assert_eq!(got, expected);
}

#[test]
fn excel_pos_float() {
    let wrk = Workdir::new("excel_pos_float");

    let xls_file = wrk.load_test_file("excel-rounding.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg("--range").arg("g2:g").arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["100.01"], svec!["200.02"]];

    assert_eq!(got, expected);
}

#[test]
fn excel_pos_int() {
    let wrk = Workdir::new("excel_pos_int");

    let xls_file = wrk.load_test_file("excel-rounding.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg("--range").arg("h2:h").arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["1"], svec!["2"]];

    assert_eq!(got, expected);
}

#[test]
fn excel_large_floats() {
    let wrk = Workdir::new("excel_large_floats");

    let xls_file = wrk.load_test_file("excel-large-floats.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["A"], svec!["9.22337203685478e+19"]];

    assert_eq!(got, expected);
}

#[test]
fn excel_range_empty_sheet() {
    let wrk = Workdir::new("excel_range_empty_sheet");

    let xls_file = wrk.load_test_file("excel-range.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg(xls_file);
    cmd.arg("--range").arg("a2:b");
    cmd.arg("-s").arg("Sheet2");

    assert!(
        wrk.stderr_on_error(&mut cmd)
            .matches("sheet is empty")
            .min()
            .is_some()
    );
}

#[test]
fn excel_formula_empty_string_value() {
    let wrk = Workdir::new("formula_empty_string_value");

    let xls_file = wrk.load_test_file("formula_empty_string_value.xls");

    let mut cmd = wrk.command("excel");
    cmd.arg(xls_file);

    wrk.assert_success(&mut cmd);
}

#[test]
fn excel_table_range() {
    let wrk = Workdir::new("excel_table_range");

    let xlsx_file = wrk.load_test_file("excel-xlsx.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg("--table").arg("Table1").arg(xlsx_file);

    let (got, stderr): (Vec<Vec<String>>, String) = wrk.read_stdout_and_stderr_on_success(&mut cmd);
    let expected = vec![
        svec!["tabc1", "tabc2", "tabc3"],
        svec!["a1", "true", "1.1"],
        svec!["a2", "false", "2.2"],
        svec!["a3", "true", "3.3"],
        svec!["a4", "true", "4.4"],
        svec!["a5", "false", "5.56"],
        svec!["a6", "true", "0.9999"],
    ];

    assert_eq!(got, expected);
    // the summary counts the table's data rows, all six of them
    assert!(
        stderr.contains("6 3-column rows exported from Table: \"Table1\""),
        "stderr: {stderr}"
    );
}

#[test]
fn excel_table_header_and_totals_rows() {
    // Table1 is A1:A5 with one header row and two totals rows (from calamine's test suite).
    // calamine < 0.39 panicked reading these tables (it shortened the data by the header row
    // count instead of the totals row count), and qsv dropped the first data row of a table.
    let wrk = Workdir::new("excel_table_header_and_totals_rows");
    let xlsx_file = wrk.load_test_file("excel-calamine-table-header-totals-rows.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg("--table").arg("Table1").arg(&xlsx_file);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["Column1"], svec!["1"], svec!["2"]]);

    // Table7 is A1:A5 with no header row and one totals row, so A1 is data too
    let mut cmd = wrk.command("excel");
    cmd.arg("--table").arg("Table7").arg(&xlsx_file);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["Column1"],
            svec!["Column1"],
            svec!["1"],
            svec!["2"],
            svec!["3"]
        ]
    );
}

#[test]
fn excel_xlsb_formula_error_values() {
    // XLSB formula cells whose cached value is an error (from calamine's test suite):
    // calamine < 0.39 read them as empty, so the whole column was dropped
    let wrk = Workdir::new("excel_xlsb_formula_error_values");
    let xlsb_file = wrk.load_test_file("excel-calamine-formula-error-values.xlsb");

    let mut cmd = wrk.command("excel");
    cmd.arg(xlsb_file);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["=NA()", "#N/A"],
        svec!["=1/0", "#DIV/0!"],
        svec!["=\"a\"+1", "#VALUE!"],
        svec!["=SQRT(-1)", "#NUM!"],
        svec!["=INDEX(A1:A2,3)", "#REF!"],
        svec!["=NOSUCHFUNC()", "#NAME?"],
        svec!["=VLOOKUP(\"x\",A1:A6,1,FALSE)", "#N/A"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn excel_fill_merged() {
    // calamine's merge_cells fixtures: A1:B1 is merged across, A2:A4 down and B2:D4 as a block,
    // but only A1:C2 holds values, so the export is clipped to that range
    for ext in ["xlsx", "xls", "xlsb"] {
        let wrk = Workdir::new(&format!("excel_fill_merged_{ext}"));
        let file = wrk.load_test_file(&format!("excel-calamine-merge-cells.{ext}"));

        let mut cmd = wrk.command("excel");
        cmd.arg(&file);
        let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
        assert_eq!(
            got,
            vec![
                svec!["Row Merge", "", "Not Merged"],
                svec!["Column Merge", "Chunk Merged", ""]
            ],
            "{ext} without --fill-merged"
        );

        let mut cmd = wrk.command("excel");
        cmd.arg("--fill-merged").arg(&file);
        let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
        assert_eq!(
            got,
            vec![
                svec!["Row Merge", "Row Merge", "Not Merged"],
                svec!["Column Merge", "Chunk Merged", "Chunk Merged"]
            ],
            "{ext} with --fill-merged"
        );
    }
}

#[test]
fn excel_fill_merged_range_needs_the_top_left_cell() {
    // B1 is part of A1:B1, whose value is in A1, outside the range, so it stays empty
    let wrk = Workdir::new("excel_fill_merged_range_needs_the_top_left_cell");
    let file = wrk.load_test_file("excel-calamine-merge-cells.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.args(["--fill-merged", "--range", "B1:C2"]).arg(file);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["", "Not Merged"],
            svec!["Chunk Merged", "Chunk Merged"]
        ]
    );
}

#[test]
fn excel_fill_merged_ods_is_unsupported() {
    let wrk = Workdir::new("excel_fill_merged_ods_is_unsupported");
    let file = wrk.load_test_file("excel-ods.ods");

    let mut cmd = wrk.command("excel");
    cmd.arg("--fill-merged").arg(file);
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(stderr.contains("not supported for ODS"), "stderr: {stderr}");
}

#[test]
fn excel_fill_merged_error_cell_keeps_its_formula() {
    // excel-merged-error-formula.xlsx (hand-written XML): A2 is `=1/0` with a cached #DIV/0!,
    // merged across A2:B2; C2 is 5 and row 3 is 1,2,3
    let wrk = Workdir::new("excel_fill_merged_error_cell_keeps_its_formula");
    let file = wrk.load_test_file("excel-merged-error-formula.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.args(["--fill-merged", "--error-format", "both"])
        .arg(&file);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["h1", "h2", "h3"],
            svec!["#DIV/0!: =1/0", "#DIV/0!: =1/0", "5"],
            svec!["1", "2", "3"]
        ]
    );

    let mut cmd = wrk.command("excel");
    cmd.arg("--fill-merged").arg(&file);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got[1], svec!["#DIV/0!", "#DIV/0!", "5"]);
}

#[test]
fn excel_fill_merged_is_ignored_by_ods_metadata() {
    // --metadata ignores the export options, so it works on ODS even with --fill-merged
    let wrk = Workdir::new("excel_fill_merged_is_ignored_by_ods_metadata");
    let file = wrk.load_test_file("excel-ods.ods");

    let mut cmd = wrk.command("excel");
    cmd.args(["--metadata", "s", "--fill-merged"]).arg(file);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got[0], svec!["index", "sheet_name", "type", "visible"]);
}

#[test]
fn excel_fill_merged_with_sheet_table_and_xlsm() {
    // excel-merged-error-formula.xlsx also has Table1 over A1:C3, with A2:B2 merged
    let wrk = Workdir::new("excel_fill_merged_with_sheet_table_and_xlsm");
    let file = wrk.load_test_file("excel-merged-error-formula.xlsx");
    let filled = vec![
        svec!["h1", "h2", "h3"],
        svec!["#DIV/0!", "#DIV/0!", "5"],
        svec!["1", "2", "3"],
    ];

    let mut cmd = wrk.command("excel");
    cmd.args(["--fill-merged", "--sheet", "Sheet1"]).arg(&file);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, filled, "--sheet");

    // a table takes its merged regions from its own worksheet
    let mut cmd = wrk.command("excel");
    cmd.args(["--fill-merged", "--table", "Table1"]).arg(&file);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, filled, "--table");

    // .xlsm is read like .xlsx
    let xlsm = std::path::Path::new(&file).with_extension("xlsm");
    std::fs::copy(&file, &xlsm).unwrap();
    let mut cmd = wrk.command("excel");
    cmd.arg("--fill-merged").arg(&xlsm);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, filled, "xlsm");
}

#[test]
fn excel_error_keeps_an_existing_output_file() {
    // the output used to be opened (and truncated) before the export was resolved, so any later
    // error emptied an existing --output file (#5142)
    let wrk = Workdir::new("excel_error_keeps_an_existing_output_file");
    let xlsx_file = wrk.load_test_file("excel-xlsx.xlsx");
    let ods_file = wrk.load_test_file("excel-ods.ods");
    wrk.create_from_string("existing.csv", "keep,me\n1,2\n");
    let existing = wrk.path("existing.csv").to_string_lossy().to_string();

    for (args, file) in [
        (vec!["--table", "NoSuchTable"], &xlsx_file),
        (vec!["--range", "Sheet9!A1:B2"], &xlsx_file),
        (vec!["--fill-merged"], &ods_file),
    ] {
        let mut cmd = wrk.command("excel");
        cmd.args(&args).args(["-o", &existing]).arg(file);
        wrk.assert_err(&mut cmd);
        assert_eq!(
            wrk.read_to_string("existing.csv").unwrap(),
            "keep,me\n1,2\n",
            "{args:?}"
        );
    }
}

#[test]
fn excel_json_metadata_goes_to_output() {
    // JSON metadata was printed to stdout even with --output, which was left empty
    let wrk = Workdir::new("excel_json_metadata_goes_to_output");
    let xlsx_file = wrk.load_test_file("excel-xlsx.xlsx");
    let out = wrk.path("meta.json").to_string_lossy().to_string();

    for mode in ["j", "J", "S"] {
        wrk.create_from_string("meta.json", "old\n");
        let mut cmd = wrk.command("excel");
        cmd.args(["--metadata", mode, "-o", &out]).arg(&xlsx_file);
        let stdout: String = wrk.stdout(&mut cmd);
        assert!(stdout.is_empty(), "{mode}: stdout: {stdout}");
        let json: serde_json::Value =
            serde_json::from_str(&wrk.read_to_string("meta.json").unwrap()).unwrap();
        assert_eq!(json["filename"], "excel-xlsx.xlsx", "{mode}");
    }
}

#[test]
fn excel_table_error_format_both() {
    // in table mode the formula lookup used an empty sheet name, so --error-format formula|both
    // failed with "Worksheet '' not found" (#5142)
    let wrk = Workdir::new("excel_table_error_format_both");
    let file = wrk.load_test_file("excel-merged-error-formula.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.args(["--table", "Table1", "--error-format", "both"])
        .arg(file);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["h1", "h2", "h3"],
            svec!["#DIV/0!: =1/0", "", "5"],
            svec!["1", "2", "3"]
        ]
    );
}

#[test]
fn excel_ods_error_format() {
    // calamine 0.40 reads ODS error cells as errors rather than strings, so --error-format
    // formula|both now apply to ODS. The fixtures are calamine's ods_error_values_en.ods
    // (saved by LibreOffice, which writes its own "Err:5xx" codes) and
    // ods_error_values_excel.ods (saved by Excel, which marks error cells differently).
    let wrk = Workdir::new("excel_ods_error_format");
    let libreoffice = wrk.load_test_file("excel-ods-errors-libreoffice.ods");
    let excel = wrk.load_test_file("excel-ods-errors-excel.ods");

    // the LibreOffice file has no header, so its first error cell (=1/0) is the header
    for (format, rows) in [
        (
            "code",
            vec![
                svec!["#N/A"],
                svec!["#NAME?"],
                svec!["Err:509"],
                svec!["#NUM!"],
                svec!["Err:502"],
                svec!["#VALUE!"],
            ],
        ),
        (
            "formula",
            vec![
                svec!["#=NA()"],
                svec!["#=xyz/3"],
                svec!["#=SUM([.B1] [.C1])"],
                svec!["#=ASIN(123)"],
                svec!["#=OFFSET([.A1];0;20000)"],
                svec!["#=1+\"ABC\""],
            ],
        ),
        (
            "both",
            vec![
                svec!["#N/A: =NA()"],
                svec!["#NAME?: =xyz/3"],
                svec!["Err:509: =SUM([.B1] [.C1])"],
                svec!["#NUM!: =ASIN(123)"],
                svec!["Err:502: =OFFSET([.A1];0;20000)"],
                svec!["#VALUE!: =1+\"ABC\""],
            ],
        ),
    ] {
        let mut cmd = wrk.command("excel");
        cmd.args(["--error-format", format]).arg(&libreoffice);
        let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
        assert_eq!(got[1..], rows, "LibreOffice --error-format {format}");
    }

    let mut cmd = wrk.command("excel");
    cmd.args(["--error-format", "both", "--range", "A1:B5"])
        .arg(&excel);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["case", "formula"],
            svec!["div0", "#DIV/0!: =1/0"],
            svec!["na", "#N/A: =NA()"],
            svec!["num", "#NUM!: =SQRT(-1)"],
            svec!["value", "#VALUE!: =\"a\"+1"],
        ],
        "Excel --error-format both"
    );
}

#[test]
fn excel_range_error_formula_uses_the_sheet_column() {
    // with --range starting at column B, an error cell's formula must come from its own cell,
    // not from the cell at the same offset from column A
    let wrk = Workdir::new("excel_range_error_formula_uses_the_sheet_column");
    let xlsb_file = wrk.load_test_file("excel-calamine-formula-error-values.xlsb");

    let mut cmd = wrk.command("excel");
    cmd.args(["--range", "B1:B4", "--error-format", "both"])
        .arg(xlsb_file);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["#N/A"],
        svec!["#DIV/0!: =1/0"],
        svec!["#VALUE!: =\"a\"+1"],
        svec!["#NUM!: =SQRT(-1)"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn excel_xlsx_zip_time_mismatch() {
    // calamine < 0.41 refused to open a workbook whose zip local headers have a different last
    // modified time than the central directory ("header inconsistency detected")
    let wrk = Workdir::new("excel_xlsx_zip_time_mismatch");
    let file = wrk.load_test_file("excel-calamine-zip-time-mismatch.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg(file);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["label", "value"],
        svec!["celsius", "22.2222"],
        svec!["fahrenheit", "72"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn excel_xlsx_cdata_cells() {
    // calamine < 0.41 read cell values in a CDATA section as empty (A2) or truncated (A3)
    let wrk = Workdir::new("excel_xlsx_cdata_cells");
    let file = wrk.load_test_file("excel-calamine-cell-cdata.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg(file);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["42", "43"]; 3]);
}

#[test]
fn excel_xlsb_namespaced_relationships() {
    // calamine < 0.41 failed to open XLSB files whose workbook relationships have a namespace
    // prefix, as Python's ElementTree writes them
    let wrk = Workdir::new("excel_xlsb_namespaced_relationships");
    let file = wrk.load_test_file("excel-calamine-relationships-namespace-prefix.xlsb");

    for (sheet, value) in [("Sheet1", "first"), ("Sheet2", "second")] {
        let mut cmd = wrk.command("excel");
        cmd.args(["--sheet", sheet]).arg(&file);
        let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
        assert_eq!(got, vec![svec![value]], "{sheet}");
    }
}

#[test]
fn excel_xls_biff5_numbers_are_not_dates() {
    // calamine < 0.41 read a BIFF5 "GENERAL" number format as "ENERAL", took it for a date
    // format, and exported plain numbers as dates (1 as 1900-01-01)
    let wrk = Workdir::new("excel_xls_biff5_numbers_are_not_dates");
    let file = wrk.load_test_file("excel-calamine-biff5-general-format.xls");

    let mut cmd = wrk.command("excel");
    cmd.args(["--range", "A1:H3"]).arg(file);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["GENNAIO", "", "FEBBRAIO", "", "MARZO", "", "APRILE", ""],
        svec!["1", "Capodanno", "1", "Sabato", "1", "Sabato", "1", "8"],
        svec!["2", "", "2", "Domenica", "2", "Domenica", "2", "8"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn excel_xlsb_choose_formula_with_error_format() {
    // --error-format formula|both reads every formula in the sheet, and calamine < 0.41 failed
    // on a CHOOSE() without exactly three choices, so the whole export failed
    let wrk = Workdir::new("excel_xlsb_choose_formula_with_error_format");
    let file = wrk.load_test_file("excel-calamine-formula-choose.xlsb");

    for format in ["formula", "both"] {
        let mut cmd = wrk.command("excel");
        cmd.args(["--error-format", format]).arg(&file);
        let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
        assert_eq!(
            got,
            vec![svec!["a"], svec!["b"], svec!["c"], svec!["d"]],
            "--error-format {format}"
        );
    }
}

#[test]
fn excel_malformed_files_error_without_panicking() {
    // calamine < 0.41 panicked on an XLS shared string followed by an empty CONTINUE record,
    // and on an XLSB shared string table header with no data
    let wrk = Workdir::new("excel_malformed_files_error_without_panicking");

    for (fixture, message) in [
        (
            "excel-calamine-sst-empty-continue.xls",
            "Continued record too short",
        ),
        (
            "excel-calamine-empty-begin-sst.xlsb",
            "Unrecognized BrtBeginSst record length",
        ),
    ] {
        let file = wrk.load_test_file(fixture);
        let mut cmd = wrk.command("excel");
        cmd.arg(file);
        let stderr = wrk.stderr_on_error(&mut cmd);
        assert!(
            stderr.contains(message) && !stderr.contains("panicked"),
            "{fixture}: unexpected stderr: {stderr}"
        );
    }
}

#[test]
fn excel_named_range() {
    let wrk = Workdir::new("excel_named_range");

    let xlsx_file = wrk.load_test_file("excel-xlsx.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg("--range").arg("TestNamedRange").arg(xlsx_file);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["alpha", "1", "5"],
        svec!["beta", "2.2", "6"],
        svec!["charlie", "3.3", "7"],
        svec!["delta", "4.4", "8"],
        svec!["echo", "5.5", "9"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn excel_absolute_range() {
    let wrk = Workdir::new("excel_absolute_range");

    let xlsx_file = wrk.load_test_file("excel-xlsx.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg("--range").arg("Sheet2!A1:C3").arg(xlsx_file);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["col1", "col2", "col3"],
        svec!["1", "e", "1.1"],
        svec!["2", "d", "2.2"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn excel_absolute_range2() {
    let wrk = Workdir::new("excel_absolute_range2");

    let xlsx_file = wrk.load_test_file("excel-xlsx.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg("--range").arg("Sheet2!$A$1:$C$3").arg(xlsx_file);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["col1", "col2", "col3"],
        svec!["1", "e", "1.1"],
        svec!["2", "d", "2.2"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn excel_cell_simple() {
    let wrk = Workdir::new("excel_cell_simple");

    let xls_file = wrk.load_test_file("excel-range.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg("--cell").arg("d2").arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["5"]];

    assert_eq!(got, expected);
}

#[test]
fn excel_cell_sheet_qualified() {
    let wrk = Workdir::new("excel_cell_sheet_qualified");

    let xlsx_file = wrk.load_test_file("excel-xlsx.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg("--cell").arg("Sheet2!C2").arg(xlsx_file);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["1.1"]];

    assert_eq!(got, expected);
}

#[test]
fn excel_cell_absolute() {
    let wrk = Workdir::new("excel_cell_absolute");

    let xlsx_file = wrk.load_test_file("excel-xlsx.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg("--cell").arg("Sheet2!$C$2").arg(xlsx_file);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["1.1"]];

    assert_eq!(got, expected);
}

#[test]
fn excel_cell_double_letter_col() {
    let wrk = Workdir::new("excel_cell_double_letter_col");

    let xls_file = wrk.load_test_file("excel-range.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg("--cell").arg("aa2").arg(xls_file);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["28"]];

    assert_eq!(got, expected);
}

#[test]
fn excel_cell_precedence() {
    let wrk = Workdir::new("excel_cell_precedence");

    let xls_file = wrk.load_test_file("excel-range.xlsx");

    let mut cmd = wrk.command("excel");
    cmd.arg("--cell")
        .arg("d2")
        .arg("--range")
        .arg("e2:e2")
        .arg(xls_file);

    // --cell should take precedence, so we should get d2's value, not e2's
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["5"]];

    assert_eq!(got, expected);
}

// --delimiter used to carry a docopt `[default: ,]`, so `-o out.tsv` was written with commas.
#[test]
fn excel_output_tsv_extension() {
    let wrk = Workdir::new("excel_output_tsv_extension");
    let xlsx_file = wrk.load_test_file("excel-xlsx.xlsx");
    let mut cmd = wrk.command("excel");
    cmd.args([&xlsx_file, "-o", "out.tsv"]);
    wrk.assert_success(&mut cmd);
    let got = wrk.read_to_string("out.tsv").unwrap();
    let header = got.lines().next().unwrap();
    assert!(header.contains('\t') && !header.contains(','), "{header}");
}

#[test]
fn excel_open_range_reaches_the_last_row_below_blank_rows() {
    // the table is in B4:C8, with three blank rows above it and a blank column before it
    let wrk = Workdir::new("excel_open_range_reaches_the_last_row_below_blank_rows");
    let xlsx_file = wrk.load_test_file("excel-table-below-row-1.xlsx");

    let all = vec![
        svec!["store", "sales"],
        svec!["North", "10"],
        svec!["South", "20"],
        svec!["East", "30"],
        svec!["West", "40"],
    ];
    for range in ["B4:C8", "B4:C", "B:C", "Sales!B4:C"] {
        let mut cmd = wrk.command("excel");
        cmd.arg("--range").arg(range).arg(&xlsx_file);
        let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
        assert_eq!(got, all, "{range}");
    }

    let mut cmd = wrk.command("excel");
    cmd.arg("--range").arg("B6:C").arg(&xlsx_file);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, all[2..], "B6:C");

    // an open start is the first cell of the table
    let mut cmd = wrk.command("excel");
    cmd.arg("--range").arg(":C6").arg(&xlsx_file);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, all[..3], ":C6");

    // past the last row there is nothing to export
    let mut cmd = wrk.command("excel");
    cmd.arg("--range").arg("B9:C").arg(&xlsx_file);
    wrk.assert_err(&mut cmd);
    let got = wrk.output_stderr(&mut cmd);
    assert!(got.contains("it ends before it starts"), "{got}");
}
