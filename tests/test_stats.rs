use std::{borrow::ToOwned, cmp, process};

use newline_converter::dos2unix;

use crate::workdir::Workdir;

macro_rules! stats_tests {
    ($name:ident, $field:expr_2021, $rows:expr_2021, $expect:expr_2021) => {
        stats_tests!($name, $field, $rows, $expect, false, true);
    };
    ($name:ident, $field:expr_2021, $rows:expr_2021, $expect:expr_2021, $nulls:expr_2021, $infer_dates:expr_2021) => {
        mod $name {
            use super::test_stats;

            stats_test_headers!($name, $field, $rows, $expect, $nulls, $infer_dates);
            stats_test_no_headers!($name, $field, $rows, $expect, $nulls, $infer_dates);
        }
    };
}

macro_rules! stats_no_infer_dates_tests {
    ($name:ident, $field:expr_2021, $rows:expr_2021, $expect:expr_2021) => {
        stats_tests!($name, $field, $rows, $expect, false, false);
    };
    ($name:ident, $field:expr_2021, $rows:expr_2021, $expect:expr_2021, $nulls:expr_2021, $infer_dates:expr_2021) => {
        mod $name {
            use super::test_stats;

            stats_test_headers!($name, $field, $rows, $expect, $nulls, $infer_dates);
            stats_test_no_headers!($name, $field, $rows, $expect, $nulls, $infer_dates);
        }
    };
}

macro_rules! stats_test_headers {
    ($name:ident, $field:expr_2021, $rows:expr_2021, $expect:expr_2021) => {
        stats_test_headers!($name, $field, $rows, $expect, false, true);
    };
    ($name:ident, $field:expr_2021, $rows:expr_2021, $expect:expr_2021, $nulls:expr_2021, $infer_dates:expr_2021) => {
        #[test]
        fn headers_no_index() {
            let name = concat!(stringify!($name), "_headers_no_index");
            test_stats(
                name,
                $field,
                $rows,
                $expect,
                true,
                false,
                $nulls,
                $infer_dates,
            );
        }

        #[test]
        fn headers_index() {
            let name = concat!(stringify!($name), "_headers_index");
            test_stats(
                name,
                $field,
                $rows,
                $expect,
                true,
                true,
                $nulls,
                $infer_dates,
            );
        }
    };
}

macro_rules! stats_test_no_headers {
    ($name:ident, $field:expr_2021, $rows:expr_2021, $expect:expr_2021) => {
        stats_test_no_headers!($name, $field, $rows, $expect, false, true);
    };
    ($name:ident, $field:expr_2021, $rows:expr_2021, $expect:expr_2021, $nulls:expr_2021, $infer_dates:expr_2021) => {
        #[test]
        fn no_headers_no_index() {
            let name = concat!(stringify!($name), "_no_headers_no_index");
            test_stats(
                name,
                $field,
                $rows,
                $expect,
                false,
                false,
                $nulls,
                $infer_dates,
            );
        }

        #[test]
        fn no_headers_index() {
            let name = concat!(stringify!($name), "_no_headers_index");
            test_stats(
                name,
                $field,
                $rows,
                $expect,
                false,
                true,
                $nulls,
                $infer_dates,
            );
        }
    };
}

#[allow(clippy::too_many_arguments)]
fn test_stats<S>(
    name: S,
    field: &str,
    rows: &[&str],
    expected: &str,
    headers: bool,
    use_index: bool,
    nulls: bool,
    infer_dates: bool,
) where
    S: ::std::ops::Deref<Target = str>,
{
    let (wrk, mut cmd) = setup(name, rows, headers, use_index, nulls, infer_dates);
    let field_val = get_field_value(&wrk, &mut cmd, field).unwrap_or_default();
    // Only compare the first few bytes since floating point arithmetic
    // can mess with exact comparisons.
    // when field = skewness, we're comparing a long sequence of the quartile columns,
    // that's why we use 40, if not, its a single column, and we need to compare only
    // the first 15 characters just in case its a float
    let len = cmp::min(
        if field == "skewness" { 40 } else { 15 },
        cmp::min(field_val.len(), expected.len()),
    );
    assert_eq!(&field_val[0..len], &expected[0..len]);
}

fn setup<S>(
    name: S,
    rows: &[&str],
    headers: bool,
    use_index: bool,
    nulls: bool,
    infer_dates: bool,
) -> (Workdir, process::Command)
where
    S: ::std::ops::Deref<Target = str>,
{
    let wrk = Workdir::new(&name);
    let mut data: Vec<Vec<String>> = rows.iter().map(|&s| vec![s.to_owned()]).collect();
    if headers {
        data.insert(0, svec!["header"]);
    }
    if use_index {
        wrk.create_indexed("in.csv", data);
    } else {
        wrk.create("in.csv", data);
    }

    let mut cmd = wrk.command("stats");
    cmd.arg("in.csv");
    if !headers {
        cmd.arg("--no-headers");
    }
    if nulls {
        cmd.arg("--nulls");
    }
    if infer_dates {
        cmd.arg("--infer-dates").arg("--dates-whitelist").arg("all");
    }

    (wrk, cmd)
}

fn get_field_value(
    wrk: &Workdir,
    cmd: &mut process::Command,
    field: &str,
) -> Result<String, String> {
    if field == "median" {
        cmd.arg("--median");
    }
    if field == "quartiles" {
        cmd.arg("--quartiles");
    }
    if field == "cardinality" {
        cmd.arg("--cardinality");
    }
    if field == "zero_padded_numeric" {
        cmd.arg("--zero-padded-numeric");
    }
    if field == "mode" || field == "antimode" {
        cmd.arg("--mode");
    }
    if field == "infer_dates" {
        cmd.arg("--infer-dates");
    }

    let mut rows: Vec<Vec<String>> = wrk.read_stdout(cmd);
    if rows.is_empty() {
        return Err(format!("Empty stats for command '{cmd:?}'."));
    }
    let headers = rows.remove(0);
    let mut sequence: Vec<&str> = vec![];
    for row in &rows {
        for (h, val) in headers.iter().zip(row.iter()) {
            match field {
                "quartiles" => match &**h {
                    "lower_outer_fence" | "lower_inner_fence" | "q1" | "q2_median" | "q3"
                    | "iqr" | "upper_inner_fence" | "upper_outer_fence" => {
                        sequence.push(val);
                    },
                    "skewness" => {
                        sequence.push(val);
                        return Ok(sequence.join(","));
                    },
                    _ => {},
                },
                _ => {
                    if &**h == field {
                        return Ok(val.clone());
                    }
                },
            }
        }
    }
    Err(format!(
        "Could not find field '{field}' in headers '{headers:?}' for command '{cmd:?}'."
    ))
}

stats_tests!(stats_infer_string, "type", &["a"], "String");
stats_tests!(stats_infer_int, "type", &["1"], "Integer");
stats_tests!(stats_infer_float, "type", &["1.2"], "Float");
stats_tests!(stats_infer_null, "type", &[""], "NULL");
stats_tests!(stats_infer_date, "type", &["1968-06-27"], "Date");
stats_tests!(stats_infer_date_unix_epoch, "type", &["1970-01-01"], "Date");
stats_tests!(
    stats_infer_date_unix_epoch_2,
    "type",
    &["1970-01-01 00:00:00"],
    "Date"
);
stats_tests!(
    stats_infer_date_unix_epoch_3,
    "type",
    &["1970-01-01 00:00:00 UTC"],
    "Date"
);
stats_tests!(
    stats_infer_date_unix_epoch_4,
    "type",
    &["1970-01-01 00:00:00.000 UTC"],
    "Date"
);
stats_tests!(
    stats_infer_date_unix_epoch_5,
    "type",
    &["1970-01-01 00:00:00.000000 UTC"],
    "Date"
);
stats_tests!(
    stats_infer_date_unix_epoch_6,
    "type",
    &["1970-01-01 00:00:00.000000000 UTC"],
    "Date"
);
stats_tests!(
    stats_infer_date_unix_epoch_7,
    "type",
    &["1970-01-01 00:00:01 UTC"],
    "DateTime"
);
stats_no_infer_dates_tests!(stats_infer_nodate, "type", &["1968-06-27"], "String");
stats_tests!(
    stats_infer_datetime,
    "type",
    &["1968-06-27 12:30:01"],
    "DateTime"
);
stats_no_infer_dates_tests!(
    stats_infer_nodatetime,
    "type",
    &["1968-06-27 12:30:01"],
    "String"
);
stats_tests!(stats_infer_string_null, "type", &["a", ""], "String");
stats_tests!(stats_infer_int_null, "type", &["1", ""], "Integer");
stats_tests!(stats_infer_float_null, "type", &["1.2", ""], "Float");
stats_tests!(
    stats_infer_date_null,
    "type",
    &["June 27, 1968", ""],
    "Date"
);
stats_no_infer_dates_tests!(
    stats_infer_no_infer_dates_null,
    "type",
    &["June 27, 1968", ""],
    "String"
);
stats_tests!(
    stats_infer_datetime_null,
    "type",
    &["June 27, 1968 12:30:00 UTC", ""],
    "DateTime"
);
stats_no_infer_dates_tests!(
    stats_infer_nodatetime_null,
    "type",
    &["June 27, 1968 12:30:00 UTC", ""],
    "String"
);
stats_tests!(stats_infer_null_string, "type", &["", "a"], "String");
stats_tests!(stats_infer_null_int, "type", &["", "1"], "Integer");
stats_tests!(stats_infer_null_float, "type", &["", "1.2"], "Float");
stats_tests!(
    stats_infer_null_date,
    "type",
    &["", "September 17, 2012 at 10:09am PST"],
    "Date"
);
stats_no_infer_dates_tests!(
    stats_infer_null_nodate,
    "type",
    &["", "September 17, 2012 at 10:09am PST"],
    "String"
);
stats_tests!(
    stats_infer_date_datetime,
    "type",
    &["September 11, 2001", "September 17, 2012 at 10:09am PST"],
    "DateTime"
);
stats_no_infer_dates_tests!(
    stats_infer_nodate_nodatetime,
    "type",
    &["September 11, 2001", "September 17, 2012 at 10:09am PST"],
    "String"
);
stats_tests!(stats_infer_int_string, "type", &["1", "a"], "String");
stats_tests!(stats_infer_string_int, "type", &["a", "1"], "String");
stats_tests!(stats_infer_int_float, "type", &["1", "1.2"], "Float");
stats_tests!(stats_infer_float_int, "type", &["1.2", "1"], "Float");
stats_tests!(
    stats_infer_null_int_float_string,
    "type",
    &["", "1", "1.2", "a"],
    "String"
);
stats_tests!(
    stats_infer_date_string,
    "type",
    &["1968-06-27", "abcde"],
    "String"
);
stats_tests!(
    stats_infer_string_date,
    "type",
    &["wxyz", "1968-06-27"],
    "String"
);

stats_tests!(stats_no_mean, "mean", &["a"], "");
stats_tests!(stats_no_stddev, "stddev", &["a"], "");
stats_tests!(stats_no_variance, "variance", &["a"], "");
stats_tests!(stats_no_median, "median", &["a"], "");
stats_tests!(stats_no_quartiles, "quartiles", &["a"], ",,,,,");
stats_tests!(stats_no_mode, "mode", &["a", "b"], "N/A");
stats_tests!(
    stats_multiple_modes,
    "mode",
    &["a", "a", "b", "b", "c", "d", "e", "e"],
    "a|b|e|3|1"
);
stats_tests!(
    stats_multiple_modes_num,
    "mode",
    &["5", "5", "33", "33", "42", "17", "99", "99"],
    "33|5|99|3|1"
);
stats_tests!(
    stats_multiple_antimodes,
    "antimode",
    &["a", "a", "b", "b", "c", "d", "e", "e"],
    "c|d|2|1"
);
stats_tests!(
    stats_multiple_antimodes_num,
    "antimode",
    &["5", "5", "33", "33", "42", "17", "98", "99", "99"],
    "17|42|98|3|1"
);
stats_tests!(
    stats_range,
    "range",
    &["a", "a", "b", "b", "c", "d", "e", "e"],
    ""
);
stats_tests!(
    stats_range_num,
    "range",
    &["5", "5", "33", "33", "42", "17", "98", "99", "99"],
    "94"
);
stats_tests!(
    stats_sparsity,
    "sparsity",
    &["5", "5", "33", "33", "42", "17", "98", "99", "99", ""],
    "0.1"
);

stats_tests!(stats_null_mean, "mean", &[""], "");
stats_tests!(stats_null_stddev, "stddev", &[""], "");
stats_tests!(stats_null_variance, "variance", &[""], "");
stats_tests!(stats_null_median, "median", &[""], "");
stats_tests!(stats_null_quartiles, "quartiles", &[""], ",,,,,");
stats_tests!(stats_null_mode, "mode", &[""], "NULL");
stats_tests!(stats_null_antimode, "antimode", &[""], "*ALL");
stats_tests!(stats_null_range, "range", &[""], "N/A");
stats_tests!(stats_null_sparsity, "sparsity", &[""], "1.0");

stats_tests!(stats_includenulls_null_mean, "mean", &[""], "", true, false);
stats_tests!(
    stats_includenulls_null_stddev,
    "stddev",
    &[""],
    "",
    true,
    false
);
stats_tests!(
    stats_includenulls_null_variance,
    "variance",
    &[""],
    "",
    true,
    false
);
stats_tests!(
    stats_includenulls_null_median,
    "median",
    &[""],
    "",
    true,
    false
);
stats_tests!(
    stats_includenulls_null_quartiles,
    "quartiles",
    &[""],
    ",,,,,",
    true,
    false
);
stats_tests!(
    stats_includenulls_null_mode,
    "mode",
    &[""],
    "NULL",
    true,
    false
);
stats_tests!(
    stats_includenulls_null_antimode,
    "antimode",
    &[""],
    "*ALL",
    true,
    false
);
stats_tests!(
    stats_includenulls_null_range,
    "range",
    &[""],
    "N/A",
    true,
    false
);
stats_tests!(
    stats_includenulls_null_sparsity,
    "sparsity",
    &[""],
    "1.0",
    true,
    false
);

stats_tests!(
    stats_includenulls_mean,
    "mean",
    &["5", "", "15", "10"],
    "7.5",
    true,
    false
);

stats_tests!(stats_sum_integers, "sum", &["1", "2"], "3");
stats_tests!(stats_sum_floats, "sum", &["1.5", "2.8"], "4.3");
stats_tests!(stats_sum_mixed1, "sum", &["1.5", "2"], "3.5");
stats_tests!(stats_sum_mixed2, "sum", &["2", "1.5"], "3.5");
stats_tests!(stats_sum_mixed3, "sum", &["1.5", "hi", "2.8"], "4.3");
stats_tests!(stats_sum_nulls1, "sum", &["1", "", "2"], "3");
stats_tests!(stats_sum_nulls2, "sum", &["", "1", "2"], "3");
stats_tests!(
    stats_sum_overflow,
    "sum",
    &[
        "9223372036854775807", // i64::MAX
        "1",
        "2"
    ],
    "*OVERFLOW*"
);
stats_tests!(
    stats_sum_negative_overflow,
    "sum",
    &[
        "-9223372036854775808", // i64::MIN
        "-1",
        "-2"
    ],
    "*UNDERFLOW*"
);

stats_tests!(stats_min, "min", &["2", "1.1"], "1.1");
stats_tests!(stats_max, "max", &["2", "1.1"], "2");
// stats_tests!(stats_min_mix, "min", &["1", "2", "a", "1.1", "b"], "1.1");
stats_tests!(stats_max_mix, "max", &["2", "a", "1.1"], "a");
stats_tests!(stats_min_null, "min", &["", "2", "1.1"], "1.1");
stats_tests!(stats_max_null, "max", &["2", "1.1", ""], "2");

stats_tests!(stats_len_min, "min_length", &["aa", "a"], "1");
stats_tests!(stats_len_max, "max_length", &["a", "aa"], "2");
stats_tests!(stats_len_min_null, "min_length", &["", "aa", "a"], "0");
stats_tests!(stats_len_max_null, "max_length", &["a", "aa", ""], "2");

stats_tests!(stats_mean, "mean", &["5", "15", "10"], "10");
stats_tests!(stats_stddev, "stddev", &["1", "2", "3"], "0.8165");
stats_tests!(stats_variance, "variance", &["3", "5", "7", "9", "11"], "8");
stats_tests!(stats_mean_null, "mean", &["", "5", "15", "10"], "10");
stats_tests!(stats_stddev_null, "stddev", &["1", "2", "3", ""], "0.8165");
stats_tests!(
    stats_variance_null,
    "variance",
    &["3", "5", "7", "9", "", "10"],
    "6"
);
stats_tests!(stats_mean_mix, "mean", &["5", "15.1", "9.9"], "10");
stats_tests!(stats_stddev_mix, "stddev", &["1", "2.1", "2.9"], "0.7789");
stats_tests!(
    stats_variance_mix,
    "variance",
    &["1.5", "2", "2.5", "3"],
    "0.3125"
);

stats_tests!(stats_cardinality, "cardinality", &["a", "b", "a"], "2");
stats_no_infer_dates_tests!(
    stats_zero_padded_numeric_zip,
    "zero_padded_numeric",
    &["10001", "07306", "90210"],
    "true"
);
stats_no_infer_dates_tests!(
    stats_zero_padded_numeric_all_padded,
    "zero_padded_numeric",
    &["01", "02", "03"],
    "true"
);
// Real-world zero-padded *decimal code* systems cited by @kulnor in PR #3938.
// Every value has a leading-zero integer part, so qsv now infers these as String (to preserve the
// padding, like zip codes) and the column is flagged. See stats_zero_padded_numeric_infers_string.
stats_no_infer_dates_tests!(
    stats_zero_padded_numeric_icd9,
    "zero_padded_numeric",
    &["007.1", "008.45", "038.11"],
    "true"
);
stats_no_infer_dates_tests!(
    stats_zero_padded_numeric_dewey,
    "zero_padded_numeric",
    &["004.67", "005.13", "025.04"],
    "true"
);
stats_no_infer_dates_tests!(
    stats_zero_padded_numeric_nibrs,
    "zero_padded_numeric",
    &["01.10", "09.10", "01.01"],
    "true"
);
stats_no_infer_dates_tests!(
    stats_zero_padded_numeric_cepa,
    "zero_padded_numeric",
    &["01.12", "05.10", "06.01"],
    "true"
);
stats_no_infer_dates_tests!(
    stats_zero_padded_numeric_transport_linear_ref,
    "zero_padded_numeric",
    &["03.40", "02.30", "02.03"],
    "true"
);
stats_no_infer_dates_tests!(
    stats_zero_padded_numeric_hs_tariff,
    "zero_padded_numeric",
    &["01.01", "07.10", "06.10"],
    "true"
);
stats_tests!(stats_mode, "mode", &["a", "b", "a"], "a,1,2");
stats_tests!(stats_mode_null, "mode", &["", "a", "b", "a"], "a,1,2");
stats_tests!(stats_antimode, "antimode", &["a", "b", "a"], "b,1,1");
stats_tests!(
    stats_antimode_null,
    "antimode",
    &["", "a", "b", "a"],
    "NULL|b|2|1"
);
stats_tests!(stats_median, "median", &["1", "2", "3"], "2");
stats_tests!(stats_median_null, "median", &["", "1", "2", "3"], "2");
stats_tests!(stats_median_even, "median", &["1", "2", "3", "4"], "2.5");
stats_tests!(
    stats_median_even_null,
    "median",
    &["", "1", "2", "3", "4"],
    "2.5"
);
stats_tests!(stats_median_mix, "median", &["1", "2.5", "3"], "2.5");
stats_tests!(
    stats_quartiles,
    "quartiles",
    &["1", "2", "3"],
    "-5,-2,1,2,3,2,6,9"
);
stats_tests!(
    stats_quartiles_null,
    "quartiles",
    &["", "1", "2", "3"],
    "-5,-2,1,2,3,2,6,9"
);
stats_tests!(
    stats_quartiles_even,
    "quartiles",
    &["1", "2", "3", "4"],
    "-4.5,-1.5,1.5,2.5,3.5,2,6.5,9.5"
);
stats_tests!(
    stats_quartiles_even_null,
    "quartiles",
    &["", "1", "2", "3", "4"],
    "-4.5,-1.5,1.5,2.5,3.5,2,6.5,9.5"
);
stats_tests!(
    stats_quartiles_mix,
    "quartiles",
    &["1", "2.0", "3", "4"],
    "-4.5,-1.5,1.5,2.5,3.5,2,6.5,9.5"
);
stats_tests!(stats_quartiles_null_empty, "quartiles", &[""], "");

stats_tests!(stats_nullcount, "nullcount", &["", "1", "2"], "1");
stats_tests!(stats_nullcount_none, "nullcount", &["a", "1", "2"], "0");
stats_tests!(
    stats_nullcount_spacenotnull,
    "nullcount",
    &[" ", "1", "2"],
    "0"
);
stats_tests!(stats_nullcount_all, "nullcount", &["", "", ""], "3");
stats_no_infer_dates_tests!(
    stats_noinfer_null_nodate2,
    "type",
    &["", "September 17, 2012 at 10:09am PST"],
    "String",
    true,
    false
);
stats_no_infer_dates_tests!(
    stats_infer_null_nodate2,
    "type",
    &["", "September 17, 2012 at 10:09am PST"],
    "DateTime",
    true,
    true
);
stats_tests!(
    stats_infer_date_datetime2,
    "type",
    &["September 11, 2001", "September 17, 2012 at 10:09am PST"],
    "DateTime",
    false,
    true
);
stats_no_infer_dates_tests!(
    stats_infer_date_datetime3,
    "type",
    &["9-11", "September 17, 2012 at 10:09am PST"],
    "String",
    false,
    true
);

#[test]
fn stats_prefer_dmy() {
    let wrk = Workdir::new("stats_prefer_dmy");
    let test_file = wrk.load_test_file("boston311-dmy-100.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-dates")
        .arg("--prefer-dmy")
        .args(["--dates-whitelist", "_dT"])
        .arg(test_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    wrk.create("in2.csv", got);

    // removed stddev_length, variance_length, cv_length, variance, geometric_mean, harmonic_mean,
    // stddev, sem & cv columns as its causing flaky CI test for float values
    let mut cmd = wrk.command("select");
    cmd.arg("!/stddev_length|variance_length|cv_length|variance|geometric_mean|harmonic_mean|stddev|sem|cv/")
        .arg("in2.csv");

    let got2: String = wrk.stdout(&mut cmd);
    let expected2 = wrk.load_test_resource("boston311-100-stats.csv");

    assert_eq!(dos2unix(&got2), dos2unix(&expected2).trim_end());
}

#[test]
fn stats_prefer_mdy() {
    let wrk = Workdir::new("stats_prefer_mdy");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-dates")
        .args(["--dates-whitelist", "_dt"])
        .arg(test_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    wrk.create("in2.csv", got);

    // removed stddev_length, variance_length, cv_length, variance, geometric_mean, harmonic_mean,
    // stddev, sem & cv columns as its causing flaky CI test for float values
    let mut cmd = wrk.command("select");
    cmd.arg("!/stddev_length|variance_length|cv_length|variance|geometric_mean|harmonic_mean|stddev|sem|cv/")
        .arg("in2.csv");

    let got2: String = wrk.stdout(&mut cmd);

    let expected2 = wrk.load_test_resource("boston311-100-stats.csv");

    assert_eq!(dos2unix(&got2), dos2unix(&expected2).trim_end());
}

#[test]
fn stats_zero_padded_numeric_columns() {
    let wrk = Workdir::new("stats_zero_padded_numeric_columns");
    wrk.create(
        "in.csv",
        vec![
            svec![
                "zip",
                "plain_int",
                "mixed",
                "price",
                "icd9",
                "frac",
                "trailing",
                "mixed_float"
            ],
            svec!["10001", "1", "07306", "1.5", "007.1", "0.5", "7.10", "7.1"],
            svec![
                "07306", "2", "Main St", "2.5", "008.45", "0.25", "8.20", "007.1"
            ],
            svec![
                "90210", "3", "12345", "3.5", "038.11", "0.75", "9.30", "3.5"
            ],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--zero-padded-numeric").arg("in.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);

    let header = &got[0];
    let field_idx = header.iter().position(|h| h == "field").unwrap();
    let zpn_idx = header
        .iter()
        .position(|h| h == "zero_padded_numeric")
        .expect("zero_padded_numeric column should be present");

    let mut zpn: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for row in &got[1..] {
        zpn.insert(row[field_idx].clone(), row[zpn_idx].clone());
    }

    // zip: String with leading zeros, every value all-digit -> flagged
    assert_eq!(zpn["zip"], "true");
    // plain_int: inferred Integer (no leading zero) -> not flagged
    assert_eq!(zpn["plain_int"], "");
    // mixed: String but "Main St" is not all-digit -> not flagged
    assert_eq!(zpn["mixed"], "");
    // price: Float, all plain (no leading-zero padding) -> not flagged
    assert_eq!(zpn["price"], "");
    // icd9: every value a zero-padded decimal code -> inferred String to preserve padding ->
    // flagged
    assert_eq!(zpn["icd9"], "true");
    // frac: Float, ordinary fractions (single 0 before the dot) -> not flagged
    assert_eq!(zpn["frac"], "");
    // trailing: Float, pure trailing-zero codes (7.10) are out of scope -> not flagged
    assert_eq!(zpn["trailing"], "");
    // mixed_float: a zero-padded value (007.1) widens the column to String -> flagged
    assert_eq!(zpn["mixed_float"], "true");
}

#[test]
fn stats_zero_padded_numeric_gating() {
    let wrk = Workdir::new("stats_zero_padded_numeric_gating");
    wrk.create("in.csv", vec![svec!["zip"], svec!["07306"], svec!["10001"]]);

    // absent from default stats output
    let mut cmd = wrk.command("stats");
    cmd.arg("in.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert!(!got[0].iter().any(|h| h == "zero_padded_numeric"));

    // present (and true) with --everything
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything").arg("in.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let zpn_idx = got[0]
        .iter()
        .position(|h| h == "zero_padded_numeric")
        .expect("zero_padded_numeric present with --everything");
    assert_eq!(got[1][zpn_idx], "true");
}

// Documents the known limitations of the leading-zero heuristic for the real-world codes
// @kulnor cited in PR #3938. These are intentionally NOT flagged.
#[test]
fn stats_zero_padded_numeric_real_world_limitations() {
    let wrk = Workdir::new("stats_zero_padded_numeric_real_world_limitations");
    wrk.create(
        "in.csv",
        vec![
            svec![
                "hs_multidot",
                "alphanumeric",
                "trailing_only",
                "ordinary_frac"
            ],
            // 0601.10.00: multi-dot HS code -> not a Float, stays String, but not all-digit
            // (has dots) -> fails the integer/String all-digit path too.
            svec!["0601.10.00", "09.0A", "7.10", "0.5"],
            svec!["0102.21.00", "01.1B", "8.20", "0.25"],
            svec!["0710.00.00", "02.0C", "9.30", "0.75"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--zero-padded-numeric").arg("in.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);

    let header = &got[0];
    let field_idx = header.iter().position(|h| h == "field").unwrap();
    let type_idx = header.iter().position(|h| h == "type").unwrap();
    let zpn_idx = header
        .iter()
        .position(|h| h == "zero_padded_numeric")
        .expect("zero_padded_numeric column should be present");

    // map field -> (inferred type, zero_padded_numeric)
    let mut got_map: std::collections::HashMap<String, (String, String)> =
        std::collections::HashMap::new();
    for row in &got[1..] {
        got_map.insert(
            row[field_idx].clone(),
            (row[type_idx].clone(), row[zpn_idx].clone()),
        );
    }

    // multi-dot HS codes don't parse as Float -> inferred String, but not all-digit (dots) so the
    // integer/String path doesn't flag them either.
    assert_eq!(
        got_map["hs_multidot"],
        ("String".to_string(), String::new())
    );
    // alphanumeric codes (09.0A) aren't numeric at all -> inferred String, not flagged
    assert_eq!(
        got_map["alphanumeric"],
        ("String".to_string(), String::new())
    );
    // pure trailing-zero codes parse as Float but have no leading-zero padding -> not flagged
    assert_eq!(
        got_map["trailing_only"],
        ("Float".to_string(), String::new())
    );
    // ordinary fractions (single 0 before the dot) parse as Float -> not flagged
    assert_eq!(
        got_map["ordinary_frac"],
        ("Float".to_string(), String::new())
    );
}

// Zero-padded floats (ICD-9 / Dewey / HS decimal codes) are inferred as String to preserve their
// leading zeros, mirroring how zero-padded integers (zip codes) are already kept as text. This is
// the data-integrity default and is NOT gated behind --zero-padded-numeric.
#[test]
fn stats_zero_padded_numeric_infers_string() {
    let wrk = Workdir::new("stats_zero_padded_numeric_infers_string");
    wrk.create(
        "in.csv",
        vec![
            svec!["icd9", "plain_float"],
            svec!["007.1", "1.5"],
            svec!["008.45", "2.5"],
            svec!["038.11", "3.5"],
        ],
    );

    // type inference flips to String even without --zero-padded-numeric
    let mut cmd = wrk.command("stats");
    cmd.arg("--typesonly").arg("in.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);

    let header = &got[0];
    let field_idx = header.iter().position(|h| h == "field").unwrap();
    let type_idx = header.iter().position(|h| h == "type").unwrap();
    let mut types: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for row in &got[1..] {
        types.insert(row[field_idx].clone(), row[type_idx].clone());
    }

    // zero-padded decimal codes -> String (padding preserved)
    assert_eq!(types["icd9"], "String");
    // plain floats are unaffected -> still Float
    assert_eq!(types["plain_float"], "Float");
}

#[test]
fn stats_rounding() {
    let wrk = Workdir::new("stats_rounding");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("stats");
    cmd.args(["--everything"])
        .args(["--round", "8"])
        .arg(test_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    wrk.create("in2.csv", got);

    // removed stddev_length, variance_length, cv_length, variance, geometric_mean, harmonic_mean,
    // stddev, sem & cv columns as its causing flaky CI test for float values
    let mut cmd = wrk.command("select");
    cmd.arg("!/stddev_length|variance_length|cv_length|variance|geometric_mean|harmonic_mean|stddev|sem|cv/")
        .arg("in2.csv");

    let got2: String = wrk.stdout(&mut cmd);
    let expected2 = wrk.load_test_resource("boston311-100-everything-8places-stats.csv");

    assert_eq!(dos2unix(&got2), dos2unix(&expected2).trim_end());
}

#[test]
fn stats_no_rounding() {
    let wrk = Workdir::new("stats_no_rounding");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .args(["--round", "9999"])
        .arg(test_file);

    let got2: String = wrk.stdout(&mut cmd);
    let expected2 = wrk.load_test_resource("boston311-100-everything-norounding-stats.csv");

    // this should NOT BE EQUAL as floats are not rounded, and comparing floats is not reliable
    assert_ne!(dos2unix(&got2), dos2unix(&expected2).trim_end());
}

#[test]
fn stats_no_date_inference() {
    let wrk = Workdir::new("stats_no_date_inference");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("stats");
    cmd.args(["--everything"]).arg(test_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    wrk.create("in2.csv", got);

    // removed stddev_length, variance_length, cv_length, variance, geometric_mean, harmonic_mean,
    // stddev, sem & cv columns as its causing flaky CI test for float values
    let mut cmd = wrk.command("select");
    cmd.arg("!/stddev_length|variance_length|cv_length|variance|geometric_mean|harmonic_mean|stddev|sem|cv/")
        .arg("in2.csv");

    let got2: String = wrk.stdout(&mut cmd);
    let expected2 = wrk.load_test_resource("boston311-100-everything-nodate-stats.csv");

    assert_eq!(dos2unix(&got2), dos2unix(&expected2).trim_end());
}

#[test]
fn stats_with_date_inference() {
    let wrk = Workdir::new("stats_with_date_inference");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .arg(test_file)
        .arg("--infer-dates")
        .args(["--dates-whitelist", "all"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    wrk.create("in2.csv", got);

    // removed stddev_length, variance_length, cv_length, variance, geometric_mean, harmonic_mean,
    // stddev, sem & cv columns as its causing flaky CI test for float values
    let mut cmd = wrk.command("select");
    cmd.arg("!/stddev_length|variance_length|cv_length|variance|geometric_mean|harmonic_mean|stddev|sem|cv/")
        .arg("in2.csv");

    let got2: String = wrk.stdout(&mut cmd);
    let expected2 = wrk.load_test_resource("boston311-100-everything-date-stats.csv");

    assert_eq!(dos2unix(&got2), dos2unix(&expected2).trim_end());
}

#[test]
fn stats_with_date_inference_default_whitelist() {
    let wrk = Workdir::new("stats_with_date_inference_default_whitelist");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("stats");
    cmd.args(["--everything"])
        .arg(test_file)
        .arg("--infer-dates");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    wrk.create("in2.csv", got);

    // removed stddev_length, variance_length, cv_length, variance, geometric_mean, harmonic_mean,
    // stddev, sem & cv columns as its causing flaky CI test for float values
    let mut cmd = wrk.command("select");
    cmd.arg("!/stddev_length|variance_length|cv_length|variance|geometric_mean|harmonic_mean|stddev|sem|cv/")
        .arg("in2.csv");

    let got2: String = wrk.stdout(&mut cmd);
    let expected2 =
        wrk.load_test_resource("boston311-100-everything-inferdates-defaultwhitelist-stats.csv");

    assert_eq!(dos2unix(&got2), dos2unix(&expected2).trim_end());
}

#[test]
fn stats_with_date_inference_variance_stddev() {
    let wrk = Workdir::new("stats_with_date_inference_variance_stddev");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .arg(test_file)
        .arg("--infer-dates")
        .args(["--dates-whitelist", "all"]);

    let got2: String = wrk.stdout_on_success(&mut cmd);
    let expected2 =
        wrk.load_test_resource("boston311-100-everything-date-stats-variance-stddev.csv");

    assert_eq!(dos2unix(&got2), dos2unix(&expected2).trim_end());
}

#[test]
fn stats_with_date_type() {
    let wrk = Workdir::new("stats_with_date_type");
    let test_file = wrk.load_test_file("boston311-100-notime.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .arg(test_file)
        .arg("--infer-dates")
        .args(["--dates-whitelist", "all"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    wrk.create("in2.csv", got);

    // removed stddev_length, variance_length, cv_length, variance, geometric_mean, harmonic_mean,
    // stddev, sem & cv columns as its causing flaky CI test for float values
    let mut cmd = wrk.command("select");
    cmd.arg("!/stddev_length|variance_length|cv_length|variance|geometric_mean|harmonic_mean|stddev|sem|cv/")
        .arg("in2.csv");

    let got2: String = wrk.stdout(&mut cmd);
    let expected2 = wrk.load_test_resource("boston311-100-everything-datenotime-stats.csv");

    assert_eq!(dos2unix(&got2), dos2unix(&expected2).trim_end());
}

#[test]
fn stats_typesonly() {
    let wrk = Workdir::new("stats_typesonly");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("stats");
    cmd.args(["--typesonly"]).arg(test_file);

    let got: String = wrk.stdout(&mut cmd);

    let expected = wrk.load_test_resource("boston311-100-typesonly-stats.csv");

    assert_eq!(dos2unix(&got), dos2unix(&expected).trim_end());
}

#[test]
fn stats_typesonly_with_dates() {
    let wrk = Workdir::new("stats_typesonly_with_dates");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("stats");
    cmd.args(["--typesonly"])
        .arg("--infer-dates")
        .args(["--dates-whitelist", "all"])
        .arg(test_file);

    let got: String = wrk.stdout(&mut cmd);

    let expected = wrk.load_test_resource("boston311-100-typesonly-withdates-stats.csv");

    assert_eq!(dos2unix(&got), dos2unix(&expected).trim_end());
}

#[test]
fn stats_typesonly_dates_whitelist_sniff() {
    let wrk = Workdir::new("stats_typesonly_dates_whitelist_sniff");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("stats");
    cmd.args(["--typesonly"])
        .arg("--infer-dates")
        .args(["--dates-whitelist", "sniff"])
        .arg(test_file);

    let got: String = wrk.stdout(&mut cmd);

    // sniff should detect open_dt, target_dt, closed_dt as DateTime columns
    // which matches the "all" whitelist output
    let expected = wrk.load_test_resource("boston311-100-typesonly-withdates-stats.csv");

    assert_eq!(dos2unix(&got), dos2unix(&expected).trim_end());
}

// The "sniff" dates-whitelist is resolved to concrete date columns and cached with provenance
// (flag_dates_whitelist_raw == "sniff") so a subsequent "sniff" run on an unchanged file reuses
// the sniffed whitelist instead of re-sniffing. Verify both the cached provenance and that the
// warm run produces byte-identical output.
#[test]
fn stats_dates_whitelist_sniff_cache_provenance() {
    use std::path::Path;

    use serde_json::Value;

    let wrk = Workdir::new("stats_dates_whitelist_sniff_cache_provenance");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // first (cold) run with the "sniff" whitelist; force caching
    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-dates")
        .args(["--dates-whitelist", "sniff"])
        .args(["--cache-threshold", "1"])
        .arg(test_file.clone());
    let cold: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // the cache sidecar must record the resolved date columns AND that they were sniff-derived.
    // Parse the JSON and assert on fields (rather than raw substrings) so the test is robust to
    // serialization formatting changes.
    let sidecar = wrk.path("boston311-100.stats.csv.json");
    assert!(Path::new(&sidecar).exists());
    let json: Value = serde_json::from_str(&std::fs::read_to_string(&sidecar).unwrap()).unwrap();

    // provenance: the original, unresolved whitelist value
    assert_eq!(json["flag_dates_whitelist_raw"], "sniff");
    // resolved whitelist holds the sniffed DateTime columns, not the "sniff" keyword
    let resolved = json["flag_dates_whitelist"].as_str().unwrap();
    assert_ne!(resolved, "sniff");
    assert!(
        resolved.contains("open_dt"),
        "resolved whitelist was {resolved:?}"
    );

    // second (warm) run on the unchanged file must reuse the cached whitelist (no re-sniff)
    // and produce byte-identical output
    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-dates")
        .args(["--dates-whitelist", "sniff"])
        .args(["--cache-threshold", "1"])
        .arg(test_file);
    let warm: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    assert_eq!(cold, warm);
}

// Regression: a stats cache built WITHOUT --infer-dates stores the unresolved literal "sniff"
// whitelist (since "sniff" is the --dates-whitelist default and resolution is gated on
// --infer-dates). A later `--infer-dates --dates-whitelist sniff` run on the unchanged file must
// NOT reuse that literal keyword — doing so would skip sniffing and leave "sniff" as the
// whitelist, breaking date inference. It must sniff and infer dates correctly.
#[test]
fn stats_dates_whitelist_sniff_no_reuse_of_non_infer_cache() {
    let wrk = Workdir::new("stats_dates_whitelist_sniff_no_reuse_of_non_infer_cache");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // build a cache WITHOUT --infer-dates (stores literal "sniff", flag_infer_dates=false)
    let mut cmd = wrk.command("stats");
    cmd.args(["--cache-threshold", "1"]).arg(test_file.clone());
    wrk.run(&mut cmd);

    // now run WITH --infer-dates on the unchanged file; date inference must still work
    let mut cmd = wrk.command("stats");
    cmd.args(["--typesonly"])
        .arg("--infer-dates")
        .args(["--dates-whitelist", "sniff"])
        .args(["--cache-threshold", "1"])
        .arg(test_file);
    let got: String = wrk.stdout(&mut cmd);

    let expected = wrk.load_test_resource("boston311-100-typesonly-withdates-stats.csv");
    assert_eq!(dos2unix(&got), dos2unix(&expected).trim_end());
}

#[test]
fn stats_typesonly_cache_threshold_zero() {
    use std::path::Path;

    let wrk = Workdir::new("stats_typesonly_cache_threshold_zero");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("stats");
    cmd.args(["--typesonly"])
        .arg("--infer-dates")
        .args(["--dates-whitelist", "all"])
        .args(["--cache-threshold", "0"])
        .arg(test_file);

    let got: String = wrk.stdout(&mut cmd);

    let expected = wrk.load_test_resource("boston311-100-typesonly-withdates-stats.csv");

    assert_eq!(dos2unix(&got), dos2unix(&expected).trim_end());

    // check that the stats cache files were NOT created
    assert!(!Path::new(&wrk.path("boston311-100.stats.csv")).exists());
    assert!(!Path::new(&wrk.path("boston311-100.stats.csv.json")).exists());
}

#[test]
fn stats_typesonly_cache() {
    let wrk = Workdir::new("stats_typesonly_cache");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("stats");
    cmd.args(["--typesonly"])
        .arg("--infer-dates")
        .args(["--dates-whitelist", "all"])
        .arg(test_file);

    let got: String = wrk.stdout(&mut cmd);

    let expected = wrk.load_test_resource("boston311-100-typesonly-withdates-stats.csv");

    assert_eq!(dos2unix(&got), dos2unix(&expected).trim_end());
}

#[test]
fn stats_cache() {
    use std::path::Path;

    let wrk = Workdir::new("stats_cache");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-dates")
        .args(["--dates-whitelist", "all"])
        // set cache threshold to 1 to force cache creation
        .args(["--cache-threshold", "1"])
        .arg(test_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    wrk.create("in2.csv", got);

    // removed variance, stddev, sem & cv columns as its causing flaky CI test for float values
    let mut cmd = wrk.command("select");
    cmd.arg("!/variance|geometric_mean|harmonic_mean|stddev|sem|cv/")
        .arg("in2.csv");

    let got2: String = wrk.stdout(&mut cmd);
    let expected2 = wrk.load_test_resource("boston311-100-stats.csv");

    assert_eq!(dos2unix(&got2), dos2unix(&expected2).trim_end());

    // check that the stats cache files were created
    assert!(Path::new(&wrk.path("boston311-100.stats.csv")).exists());
    assert!(Path::new(&wrk.path("boston311-100.stats.csv.json")).exists());
}

#[test]
#[ignore = "temporarily ignore while tblshooting fingerprint hash and cache_threshold"]
fn stats_cache_negative_threshold() {
    use std::path::Path;

    let wrk = Workdir::new("stats_cache_negative_threshold");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-dates")
        .arg("--dates-whitelist")
        .arg("all")
        // set cache threshold to -10240 to set autoindex_size to 10 kb
        // and to force cache creation
        .args(["-c", "-10240"])
        .arg(test_file.clone());

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // the index file SHOULD have been created as the input file size > 10 kb
    assert!(Path::new(&format!("{test_file}.idx")).exists());

    wrk.create("in2.csv", got);

    // removed variance, stddev, sem & cv columns as its causing flaky CI test for float values
    let mut cmd = wrk.command("select");
    cmd.arg("!/variance|geometric_mean|harmonic_mean|stddev|sem|cv/")
        .arg("in2.csv");

    let got2: String = wrk.stdout(&mut cmd);
    let expected2 = wrk.load_test_resource("boston311-100-stats.csv");

    assert_eq!(dos2unix(&got2), dos2unix(&expected2).trim_end());

    // check that the stats cache files were created
    assert!(Path::new(&wrk.path("boston311-100.stats.csv")).exists());
    assert!(Path::new(&wrk.path("boston311-100.stats.csv.json")).exists());
}

#[test]
fn stats_cache_negative_threshold_unmet() {
    use std::path::Path;

    let wrk = Workdir::new("stats_cache_negative_threshold_unmet");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-dates")
        .args(["--dates-whitelist", "all"])
        // set cache threshold to -51200 to set autoindex_size to 50 kb
        // and to force cache creation
        .args(["--cache-threshold", "-51200"])
        .arg(test_file.clone());

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // the index file SHOULD NOT have been created as the input file < 50 kb
    assert!(!Path::new(&format!("{test_file}.idx")).exists());

    wrk.create("in2.csv", got);

    // removed variance, stddev, sem & cv columns as its causing flaky CI test for float values
    let mut cmd = wrk.command("select");
    cmd.arg("!/variance|geometric_mean|harmonic_mean|stddev|sem|cv/")
        .arg("in2.csv");

    let got2: String = wrk.stdout(&mut cmd);
    let expected2 = wrk.load_test_resource("boston311-100-stats.csv");

    assert_eq!(dos2unix(&got2), dos2unix(&expected2).trim_end());

    // check that the stats cache files were created
    assert!(Path::new(&wrk.path("boston311-100.stats.csv")).exists());
    assert!(Path::new(&wrk.path("boston311-100.stats.csv.json")).exists());
}

#[test]
fn stats_cache_negative_threshold_warns_deprecated() {
    use std::path::Path;

    let wrk = Workdir::new("stats_cache_negative_threshold_warns_deprecated");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // negative values still auto-index (file is > 10 kb), but warn that they are deprecated
    let mut cmd = wrk.command("stats");
    cmd.args(["--cache-threshold", "-10240"]).arg(&test_file);
    let (_, stderr): (String, String) = wrk.stdout_and_stderr_on_success(&mut cmd);
    assert!(
        stderr.contains("negative value (auto-index) is deprecated"),
        "missing deprecation warning, stderr: {stderr}"
    );
    assert!(Path::new(&format!("{test_file}.idx")).exists());

    // non-negative values do not warn
    let mut cmd = wrk.command("stats");
    cmd.args(["--cache-threshold", "0"]).arg(&test_file);
    let (_, stderr): (String, String) = wrk.stdout_and_stderr_on_success(&mut cmd);
    assert!(
        !stderr.contains("deprecated"),
        "unexpected deprecation warning, stderr: {stderr}"
    );
}

#[test]
#[ignore = "temporarily ignore while tblshooting fingerprint hash and cache_threshold"]
fn stats_cache_negative_threshold_five() {
    use std::path::Path;

    let wrk = Workdir::new("stats_cache_negative_threshold_five");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-dates")
        .arg("--dates-whitelist")
        .arg("all")
        // set cache threshold to -10245 to set autoindex_size to 10 kb
        // this creates an index file, and then autodeletes it AND the stats cache files
        .args(["-c", "-10245"])
        .arg(test_file.clone());

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // the index file WAS CREATED as the input file is > 10k
    // but the index file WAS DELETED after stats exits as the threshold was negative
    // and ends with a 5
    assert!(!Path::new(&format!("{test_file}.idx")).exists());

    wrk.create("in2.csv", got);

    // removed variance, stddev, sem & cv columns as its causing flaky CI test for float values
    let mut cmd = wrk.command("select");
    cmd.arg("!/variance|geometric_mean|harmonic_mean|stddev|sem|cv/")
        .arg("in2.csv");

    let got2: String = wrk.stdout(&mut cmd);
    let expected2 = wrk.load_test_resource("boston311-100-stats.csv");

    assert_eq!(dos2unix(&got2), dos2unix(&expected2).trim_end());

    // check that the stats cache files were created
    assert!(!Path::new(&wrk.path("boston311-100.stats.csv")).exists());
    assert!(!Path::new(&wrk.path("boston311-100.stats.csv.json")).exists());
}

#[test]
fn stats_antimodes_len_500() {
    let wrk = Workdir::new("stats_antimodes_len_500");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("stats");
    cmd.env("QSV_ANTIMODES_LEN", "500")
        .args(["--everything"])
        .arg(test_file);

    let got: String = wrk.stdout(&mut cmd);

    let expected = wrk.load_test_resource("boston311-100-antimodes-len500-stats.csv");

    assert_eq!(dos2unix(&got), dos2unix(&expected).trim_end());
}

#[test]
fn stats_infer_boolean_1_0() {
    let wrk = Workdir::new("stats_infer_boolean_1_0");
    let test_file = wrk.load_test_file("boston311-10-boolean-1or0.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-boolean").arg(test_file);

    let got: String = wrk.stdout(&mut cmd);

    let expected = wrk.load_test_resource("boston311-10-boolean-1or0-stats.csv");

    assert_eq!(dos2unix(&got), dos2unix(&expected).trim_end());
}

#[test]
fn stats_infer_boolean_t_f() {
    let wrk = Workdir::new("stats_infer_boolean_t_f");
    let test_file = wrk.load_test_file("boston311-10-boolean-tf.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-boolean").arg(test_file);

    let got: String = wrk.stdout(&mut cmd);

    let expected = wrk.load_test_resource("boston311-10-boolean-tf-stats.csv");

    assert_eq!(dos2unix(&got), dos2unix(&expected).trim_end());
}

#[test]
fn stats_infer_boolean_true_false() {
    let wrk = Workdir::new("stats_infer_boolean_true_false");
    let test_file = wrk.load_test_file("boston311-10-boolean-tf.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-boolean")
        .arg("--boolean-patterns")
        .arg("true:false")
        .arg(test_file);

    let got: String = wrk.stdout(&mut cmd);

    let expected = wrk.load_test_resource("boston311-10-boolean-tf-stats.csv");

    assert_eq!(dos2unix(&got), dos2unix(&expected).trim_end());
}

#[test]
fn stats_infer_boolean_true_false_error() {
    let wrk = Workdir::new("stats_infer_boolean_true_false_error");
    let test_file = wrk.load_test_file("boston311-10-boolean-tf.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-boolean")
        .arg("--boolean-patterns")
        .arg("true:falsy")
        .arg(test_file);

    let got: String = wrk.stdout(&mut cmd);

    let expected = wrk.load_test_resource("boston311-10-boolean-tf-stats.csv");

    assert_ne!(dos2unix(&got), dos2unix(&expected).trim_end());
}

#[test]
fn stats_infer_boolean_true_false_error_pattern_mismatch() {
    let wrk = Workdir::new("stats_infer_boolean_true_false_error_pattern_mismatch");
    let test_file = wrk.load_test_file("boston311-10-boolean-tf.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-boolean")
        .arg("--boolean-patterns")
        .arg("true:no")
        .arg(test_file);

    let got: String = wrk.stdout(&mut cmd);

    let expected = wrk.load_test_resource("boston311-10-boolean-tf-stats.csv");

    assert_ne!(dos2unix(&got), dos2unix(&expected).trim_end());
}

#[test]
fn stats_typesonly_infer_boolean_t_f() {
    let wrk = Workdir::new("stats_typesonly_infer_boolean_t_f");
    let test_file = wrk.load_test_file("boston311-10-boolean-tf.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--typesonly").arg("--infer-boolean").arg(test_file);

    let got: String = wrk.stdout_on_success(&mut cmd);

    let expected = wrk.load_test_resource("boston311-10-typesonly-boolean-tf-stats.csv");

    assert_eq!(dos2unix(&got), dos2unix(&expected).trim_end());
}

#[test]
fn stats_typesonly_infer_boolean_t_f_infer_dates() {
    let wrk = Workdir::new("stats_typesonly_infer_boolean_t_f_infer_dates");
    let test_file = wrk.load_test_file("boston311-10-boolean-tf.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--typesonly")
        .arg("--infer-boolean")
        .arg("--infer-dates")
        .arg(test_file);

    let got: String = wrk.stdout_on_success(&mut cmd);

    let expected = wrk.load_test_resource("boston311-10-typesonly-boolean-tf-inferdates-stats.csv");

    assert_eq!(dos2unix(&got), dos2unix(&expected).trim_end());
}

#[test]
fn stats_infer_boolean_invalid_pattern() {
    let wrk = Workdir::new("stats_infer_boolean_invalid_pattern");
    let test_file = wrk.load_test_file("boston311-10-boolean-tf.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-boolean")
        .arg("--boolean-patterns")
        .arg(":false,yep:,1:0")
        .arg(test_file);

    wrk.assert_err(&mut cmd);
}

#[test]
fn stats_is_ascii() {
    let wrk = Workdir::new("stats_is_ascii");
    let test_file = wrk.load_test_file("boston311-100-with-nonascii.csv");
    let mut cmd = wrk.command("stats");
    cmd.arg(test_file).arg("--force");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    wrk.create("in2.csv", got);

    // removed stddev_length, variance_length, cv_length, variance, geometric_mean, harmonic_mean,
    // stddev, sem & cv columns as its causing flaky CI test for float values
    let mut cmd = wrk.command("select");
    cmd.arg("!/stddev_length|variance_length|cv_length|variance|geometric_mean|harmonic_mean|stddev|sem|cv/")
        .arg("in2.csv");

    let got2: String = wrk.stdout(&mut cmd);
    let expected2 = wrk.load_test_resource("boston311-100-with-nonascii-stats.csv");

    assert_eq!(dos2unix(&got2), dos2unix(&expected2).trim_end());
}

#[test]
fn stats_everything_utf8_japanese_issue817() {
    let wrk = Workdir::new("stats_everything_utf8_japanese");
    let test_file = wrk.load_test_file("utf8-japanesedata.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--everything").arg(test_file);

    wrk.assert_success(&mut cmd);
    // TODO: for now, let's just make sure it doesn't crash
    // comparing utf8 output is a bit tricky, with git line endings
    // and other things

    // let got: String = wrk.stdout(&mut cmd);
    // let expected = wrk.load_test_resource("utf8-japanesedata-stats-everything.csv");
    // assert_eq!(dos2unix(&got).trim_end(), dos2unix(&expected).trim_end());
}

#[test]
fn stats_leading_zero_handling() {
    let wrk = Workdir::new("stats_leading_zero_handling");

    wrk.create(
        "data.csv",
        vec![
            svec!["col1", "col2", "col3"],
            svec!["1", "4321", "01"],
            svec!["2", "3210", "02"],
            svec!["3", "2101", "03"],
            svec!["4", "1012", "04"],
            svec!["5", "0", "10"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--typesonly").arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["field", "type"],
        svec!["col1", "Integer"],
        svec!["col2", "Integer"],
        svec!["col3", "String"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn stats_zero_cv() {
    let wrk = Workdir::new("stats_zero_cv");

    wrk.create(
        "data.csv",
        vec![
            svec!["col1", "col2", "col3", "col4"],
            svec!["1", "-10", "-100.0", "1000"],
            svec!["2", "-5", "-20.05", "825"],
            svec!["3", "0", "0.0", "10"],
            svec!["4", "5", "20.05", "-900"],
            svec!["5", "10", "100.0", "0"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec![
            "field",
            "type",
            "is_ascii",
            "sum",
            "min",
            "max",
            "range",
            "sort_order",
            "sortiness",
            "min_length",
            "max_length",
            "sum_length",
            "avg_length",
            "stddev_length",
            "variance_length",
            "cv_length",
            "mean",
            "sem",
            "geometric_mean",
            "harmonic_mean",
            "stddev",
            "variance",
            "cv",
            "nullcount",
            "n_negative",
            "n_zero",
            "n_positive",
            "max_precision",
            "sparsity"
        ],
        svec![
            "col1",
            "Integer",
            "",
            "15",
            "1",
            "5",
            "4",
            "Ascending",
            "1",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "3",
            "0.6325",
            "2.6052",
            "2.1898",
            "1.4142",
            "2",
            "47.1405",
            "0",
            "0",
            "0",
            "5",
            "",
            "0"
        ],
        svec![
            "col2",
            "Integer",
            "",
            "0",
            "-10",
            "10",
            "20",
            "Ascending",
            "1",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "0",
            "3.1623",
            "",
            "",
            "7.0711",
            "50",
            "",
            "0",
            "2",
            "1",
            "2",
            "",
            "0"
        ],
        svec![
            "col3",
            "Float",
            "",
            "0",
            "-100.0",
            "100.0",
            "200",
            "Ascending",
            "1",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "0",
            "28.8472",
            "",
            "",
            "64.5043",
            "4160.801",
            "",
            "0",
            "2",
            "1",
            "2",
            "2",
            "0"
        ],
        svec![
            "col4", "Integer", "", "935", "-900", "1000", "1900", "Unsorted", "-0.5", "", "", "",
            "", "", "", "", "187", "304.3603", "", "", "680.5703", "463176", "363.9414", "0", "1",
            "1", "3", "", "0"
        ],
    ];
    assert_eq!(got, expected);
}

#[test]
fn stats_output_tab_delimited() {
    let wrk = Workdir::new("stats_output_tab_delimited");

    wrk.create(
        "data.csv",
        vec![
            svec!["col1", "col2", "col3"],
            svec!["1", "4321", "01"],
            svec!["2", "3210", "02"],
            svec!["3", "2101", "03"],
            svec!["4", "1012", "04"],
            svec!["5", "0", "10"],
        ],
    );

    let out_file = wrk.path("output.tab").to_string_lossy().to_string();

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv").args(["--output", &out_file]);

    wrk.assert_success(&mut cmd);

    let got = std::fs::read_to_string(out_file).unwrap();
    let expected = r#"field	type	is_ascii	sum	min	max	range	sort_order	sortiness	min_length	max_length	sum_length	avg_length	stddev_length	variance_length	cv_length	mean	sem	geometric_mean	harmonic_mean	stddev	variance	cv	nullcount	n_negative	n_zero	n_positive	max_precision	sparsity
col1	Integer		15	1	5	4	Ascending	1								3	0.6325	2.6052	2.1898	1.4142	2	47.1405	0	0	0	5		0
col2	Integer		10644	0	4321	4321	Descending	-1								2128.8	685.6979	0		1533.267	2350907.76	72.0249	0	0	1	4		0
col3	String	true		01	10		Ascending	1	2	2	10	2	0	0	0								0					0
"#;
    assert_eq!(got, expected);
}

// Regression test: when --output is TSV, the .stats.csv cache must remain
// comma-delimited so downstream commands (moarstats, schema, etc.) can read it.
#[test]
fn stats_cache_always_csv_when_output_is_tsv() {
    let wrk = Workdir::new("stats_cache_always_csv_when_output_is_tsv");

    wrk.create(
        "data.csv",
        vec![
            svec!["name", "age"],
            svec!["Alice", "30"],
            svec!["Bob", "25"],
        ],
    );

    let out_file = wrk.path("output.tsv").to_string_lossy().to_string();

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv")
        .args(["--output", &out_file])
        .args(["--cache-threshold", "1"]);

    wrk.assert_success(&mut cmd);

    // the output file should be tab-delimited
    let output_content = std::fs::read_to_string(&out_file).unwrap();
    assert!(
        output_content.contains('\t'),
        "output.tsv should be tab-delimited"
    );
    // verify the output is valid stats TSV by checking header fields
    let tsv_first_line = output_content.lines().next().unwrap();
    let tsv_fields: Vec<&str> = tsv_first_line.split('\t').collect();
    assert_eq!(tsv_fields[0], "field", "first TSV header should be 'field'");
    assert_eq!(tsv_fields[1], "type", "second TSV header should be 'type'");

    // the cache file must be comma-delimited (NOT tab-delimited)
    let cache_path = wrk.path("data.stats.csv");
    let cache_content = std::fs::read_to_string(&cache_path).unwrap();
    let first_line = cache_content.lines().next().unwrap();
    assert!(
        first_line.contains(','),
        "stats cache should be comma-delimited, got: {first_line}"
    );
    assert!(
        !first_line.contains('\t'),
        "stats cache must NOT be tab-delimited, got: {first_line}"
    );
    // verify cache has expected stats headers
    let cache_fields: Vec<&str> = first_line.split(',').collect();
    assert_eq!(
        cache_fields[0], "field",
        "first cache header should be 'field'"
    );
    assert_eq!(
        cache_fields[1], "type",
        "second cache header should be 'type'"
    );
}

// Regression test: --output with SSV extension should produce semicolon-delimited
// output while keeping the cache comma-delimited.
#[test]
fn stats_cache_always_csv_when_output_is_ssv() {
    let wrk = Workdir::new("stats_cache_always_csv_when_output_is_ssv");

    wrk.create(
        "data.csv",
        vec![
            svec!["name", "age"],
            svec!["Alice", "30"],
            svec!["Bob", "25"],
        ],
    );

    let out_file = wrk.path("output.ssv").to_string_lossy().to_string();

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv")
        .args(["--output", &out_file])
        .args(["--cache-threshold", "1"]);

    wrk.assert_success(&mut cmd);

    // the output file should be semicolon-delimited with valid stats headers
    let output_content = std::fs::read_to_string(&out_file).unwrap();
    assert!(
        output_content.contains(';'),
        "output.ssv should be semicolon-delimited"
    );
    let ssv_first_line = output_content.lines().next().unwrap();
    let ssv_fields: Vec<&str> = ssv_first_line.split(';').collect();
    assert_eq!(ssv_fields[0], "field", "first SSV header should be 'field'");
    assert_eq!(ssv_fields[1], "type", "second SSV header should be 'type'");

    // the cache file must still be comma-delimited
    let cache_path = wrk.path("data.stats.csv");
    let cache_content = std::fs::read_to_string(&cache_path).unwrap();
    let first_line = cache_content.lines().next().unwrap();
    assert!(
        first_line.contains(','),
        "stats cache should be comma-delimited, got: {first_line}"
    );
    assert!(
        !first_line.contains(';'),
        "stats cache must NOT be semicolon-delimited, got: {first_line}"
    );
}

// Regression test: --output with .csv.sz (Snappy-compressed, comma delimiter)
// should produce a Snappy-compressed output while the cache remains plain
// uncompressed CSV.
#[test]
fn stats_cache_always_csv_when_output_is_snappy() {
    let wrk = Workdir::new("stats_cache_always_csv_when_output_is_snappy");

    wrk.create(
        "data.csv",
        vec![
            svec!["name", "age"],
            svec!["Alice", "30"],
            svec!["Bob", "25"],
        ],
    );

    let out_file = wrk.path("output.csv.sz").to_string_lossy().to_string();

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv")
        .args(["--output", &out_file])
        .args(["--cache-threshold", "1"]);

    wrk.assert_success(&mut cmd);

    // the output file should exist and NOT be readable as plain text
    // (it's Snappy-compressed)
    let output_bytes = std::fs::read(&out_file).unwrap();
    assert!(
        !output_bytes.is_empty(),
        "output.csv.sz should not be empty"
    );
    // Snappy framing format starts with 0xff 0x06 0x00 0x00
    assert_eq!(
        output_bytes[0], 0xff,
        "output.csv.sz should start with Snappy magic byte"
    );

    // decompress and verify the output is valid CSV stats
    let mut cmd = wrk.command("snappy");
    cmd.arg("decompress").arg(&out_file);

    let got: String = wrk.stdout(&mut cmd);
    let first_line = got.lines().next().unwrap();
    let fields: Vec<&str> = first_line.split(',').collect();
    assert_eq!(
        fields[0], "field",
        "decompressed output first header should be 'field'"
    );
    assert_eq!(
        fields[1], "type",
        "decompressed output second header should be 'type'"
    );

    // the cache file must be plain uncompressed CSV
    let cache_path = wrk.path("data.stats.csv");
    let cache_content = std::fs::read_to_string(&cache_path).unwrap();
    let cache_first_line = cache_content.lines().next().unwrap();
    let cache_fields: Vec<&str> = cache_first_line.split(',').collect();
    assert_eq!(
        cache_fields[0], "field",
        "cache first header should be 'field'"
    );
    assert_eq!(
        cache_fields[1], "type",
        "cache second header should be 'type'"
    );
    // ensure cache is NOT Snappy-compressed (readable as UTF-8 means it's plain text)
    assert!(
        cache_content.starts_with("field,"),
        "cache should be plain CSV starting with 'field,', got: {}",
        &cache_content[..cache_content.len().min(50)]
    );
}

// Regression test: --output with .tsv.sz (Snappy + non-comma delimiter)
// should still write a comma-delimited cache file.
#[test]
fn stats_cache_always_csv_when_output_is_tsv_sz() {
    let wrk = Workdir::new("stats_cache_always_csv_when_output_is_tsv_sz");

    wrk.create(
        "data.csv",
        vec![
            svec!["name", "age"],
            svec!["Alice", "30"],
            svec!["Bob", "25"],
        ],
    );

    let out_file = wrk.path("output.tsv.sz").to_string_lossy().to_string();

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv")
        .args(["--output", &out_file])
        .args(["--cache-threshold", "1"]);

    wrk.assert_success(&mut cmd);

    // decompress and verify the output is tab-delimited
    let mut cmd = wrk.command("snappy");
    cmd.arg("decompress").arg(&out_file);

    let got: String = wrk.stdout(&mut cmd);
    assert!(
        got.contains('\t'),
        "decompressed output.tsv.sz should be tab-delimited, got: {got}"
    );
    // verify decompressed output has valid stats headers
    let tsv_first_line = got.lines().next().unwrap();
    let tsv_fields: Vec<&str> = tsv_first_line.split('\t').collect();
    assert_eq!(
        tsv_fields[0], "field",
        "first decompressed TSV header should be 'field'"
    );
    assert_eq!(
        tsv_fields[1], "type",
        "second decompressed TSV header should be 'type'"
    );

    // the cache file must still be comma-delimited
    let cache_path = wrk.path("data.stats.csv");
    let cache_content = std::fs::read_to_string(&cache_path).unwrap();
    let first_line = cache_content.lines().next().unwrap();
    assert!(
        first_line.contains(','),
        "stats cache should be comma-delimited, got: {first_line}"
    );
    assert!(
        !first_line.contains('\t'),
        "stats cache must NOT be tab-delimited, got: {first_line}"
    );
}

#[test]
fn stats_output_ssv_delimited() {
    let wrk = Workdir::new("stats_output_ssv_delimited");

    wrk.create(
        "data.csv",
        vec![
            svec!["col1", "col2", "col3"],
            svec!["1", "4321", "01"],
            svec!["2", "3210", "02"],
            svec!["3", "2101", "03"],
            svec!["4", "1012", "04"],
            svec!["5", "0", "10"],
        ],
    );

    let out_file = wrk.path("output.ssv").to_string_lossy().to_string();

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv").args(["--output", &out_file]);

    wrk.assert_success(&mut cmd);

    let got = std::fs::read_to_string(out_file).unwrap();
    let expected = r#"field;type;is_ascii;sum;min;max;range;sort_order;sortiness;min_length;max_length;sum_length;avg_length;stddev_length;variance_length;cv_length;mean;sem;geometric_mean;harmonic_mean;stddev;variance;cv;nullcount;n_negative;n_zero;n_positive;max_precision;sparsity
col1;Integer;;15;1;5;4;Ascending;1;;;;;;;;3;0.6325;2.6052;2.1898;1.4142;2;47.1405;0;0;0;5;;0
col2;Integer;;10644;0;4321;4321;Descending;-1;;;;;;;;2128.8;685.6979;0;;1533.267;2350907.76;72.0249;0;0;1;4;;0
col3;String;true;;01;10;;Ascending;1;2;2;10;2;0;0;0;;;;;;;;0;;;;;0
"#;
    assert_eq!(got, expected);
}

#[test]
fn stats_output_csvsz_delimited() {
    let wrk = Workdir::new("stats_output_csvsz_delimited");

    wrk.create(
        "data.csv",
        vec![
            svec!["col1", "col2", "col3"],
            svec!["1", "4321", "01"],
            svec!["2", "3210", "02"],
            svec!["3", "2101", "03"],
            svec!["4", "1012", "04"],
            svec!["5", "0", "10"],
        ],
    );

    let out_file = wrk.path("output.csv.sz").to_string_lossy().to_string();

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv").args(["--output", &out_file]);

    wrk.assert_success(&mut cmd);

    let mut cmd = wrk.command("snappy");
    cmd.arg("decompress").arg(out_file.clone());

    let got: String = wrk.stdout(&mut cmd);
    let expected = r#"field,type,is_ascii,sum,min,max,range,sort_order,sortiness,min_length,max_length,sum_length,avg_length,stddev_length,variance_length,cv_length,mean,sem,geometric_mean,harmonic_mean,stddev,variance,cv,nullcount,n_negative,n_zero,n_positive,max_precision,sparsity
col1,Integer,,15,1,5,4,Ascending,1,,,,,,,,3,0.6325,2.6052,2.1898,1.4142,2,47.1405,0,0,0,5,,0
col2,Integer,,10644,0,4321,4321,Descending,-1,,,,,,,,2128.8,685.6979,0,,1533.267,2350907.76,72.0249,0,0,1,4,,0
col3,String,true,,01,10,,Ascending,1,2,2,10,2,0,0,0,,,,,,,,0,,,,,0"#;
    assert_eq!(got, expected);
}

mod stats_infer_nothing {
    // Only test CSV data with headers.
    // Empty CSV data with no headers won't produce any statistical analysis.
    use super::test_stats;
    stats_test_headers!(stats_infer_nothing, "type", &[], "NULL");
}

mod stats_zero_cardinality {
    use super::test_stats;
    stats_test_headers!(stats_zero_cardinality, "cardinality", &[], "0");
}

mod stats_zero_mode {
    use super::test_stats;
    stats_test_headers!(stats_zero_mode, "mode", &[], "N/A");
}

mod stats_zero_mean {
    use super::test_stats;
    stats_test_headers!(stats_zero_mean, "mean", &[], "");
}

mod stats_zero_median {
    use super::test_stats;
    stats_test_headers!(stats_zero_median, "median", &[], "");
}

mod stats_zero_quartiles {
    use super::test_stats;
    stats_test_headers!(stats_zero_quartiles, "quartiles", &[], ",,,,,");
}

mod stats_header_fields {
    use super::test_stats;
    stats_test_headers!(stats_header_field_name, "field", &["a"], "header");
    stats_test_no_headers!(stats_header_no_field_name, "field", &["a"], "0");
}

#[test]
fn stats_vis_whitespace() {
    let wrk = Workdir::new("stats_vis_whitespace");

    // Create test data with various types of whitespace
    wrk.create(
        "data.csv",
        vec![
            svec!["col1", "col2", "col3"],
            svec!["value\t", "\tvalue", "\tvalue\t"], // Tabs
            svec!["value\r", "\rvalue", "\rvalue\r"], // Carriage returns
            svec!["value\n", "\nvalue", "\nvalue\n"], // Line feeds
            svec!["value\n", "\nvalue", "\nvalue\n"], // Line feeds repeat
            svec!["no_whitespace", "also_none", "clean"],
            svec![
                "the spaces in this field are visible as normal spaces",
                "    ",
                "the trailing spaces are left alone   "
            ],
            svec![
                "z obscure whitespace \u{000B} \u{000C} \u{0009} \u{0085} \u{200E} \u{200F} \
                 \u{2028} \u{2029} are also visible",
                "",
                "          "
            ],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--vis-whitespace")
        .arg("--everything")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // Create expected output with visualized whitespace using the exact markers
    #[rustfmt::skip]
    let expected = vec![
        svec!["field", "type", "is_ascii", "sum", "min", "max", "range", "sort_order", "sortiness", "min_length", "max_length", "sum_length", "avg_length", "stddev_length", "variance_length", "cv_length", "mean", "sem", "geometric_mean", "harmonic_mean", "stddev", "variance", "cv", "nullcount", "n_negative", "n_zero", "n_positive", "max_precision", "sparsity", "mad", "lower_outer_fence", "lower_inner_fence", "q1", "q2_median", "q3", "iqr", "upper_inner_fence", "upper_outer_fence", "skewness", "cardinality", "uniqueness_ratio", "mode", "mode_count", "mode_occurrences", "antimode", "antimode_count", "antimode_occurrences", "percentiles", "zero_padded_numeric"],
        svec!["col1", "String", "false", "", "no_whitespace", "z obscure whitespace 《⋮》 《␌》 《→》 《␤》 《␎》 《␏》 《␊》 《␍》 are also visible", "", "Unsorted", "0.3333", "6", "62", "152", "21.7143", "22.883", "523.6327", "1.0538", "", "", "", "", "", "", "", "0", "", "", "", "", "0", "", "", "", "", "", "", "", "", "", "", "6", "0.8571", "value《¶》", "1", "2", "no_whitespace|the spaces in this field are visible as normal spaces|value《→》|value《⏎》|z obscure whitespa...", "5", "1", "", ""],
        svec!["col2", "String", "true", "", "《→》value", "also_none", "", "Unsorted", "0.2", "0", "9", "37", "5.2857", "2.5475", "6.4898", "0.482", "", "", "", "", "", "", "", "1", "", "", "", "", "0.1429", "", "", "", "", "", "", "", "", "", "", "6", "0.8571", "《¶》value", "1", "2", "NULL|《→》value|《⏎》value|    |also_none", "5", "1", "", ""],
        svec!["col3", "String", "true", "", "《→》value《→》", "the trailing spaces are left alone   ", "", "Unsorted", "0.3333", "5", "37", "80", "11.4286", "10.5269", "110.8163", "0.9211", "", "", "", "", "", "", "", "0", "", "", "", "", "0", "", "", "", "", "", "", "", "", "", "", "6", "0.8571", "《¶》value《¶》", "1", "2", "《→》value《→》|《⏎》value《⏎》|          |clean|the trailing spaces are left alone   ", "5", "1", "", ""]];
    //
    assert_eq!(got, expected);
}

#[test]
fn stats_percentiles() {
    let wrk = Workdir::new("stats_percentiles");
    wrk.create(
        "data.csv",
        vec![
            svec!["n"],
            svec!["1"],
            svec!["2"],
            svec!["3"],
            svec!["4"],
            svec!["5"],
            svec!["6"],
            svec!["7"],
            svec!["8"],
            svec!["9"],
            svec!["10"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv")
        .arg("--percentiles")
        .arg("--percentile-list")
        .arg("10,25,50,75,90");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());

    let expected = vec![
        svec![
            "field",
            "type",
            "is_ascii",
            "sum",
            "min",
            "max",
            "range",
            "sort_order",
            "sortiness",
            "min_length",
            "max_length",
            "sum_length",
            "avg_length",
            "stddev_length",
            "variance_length",
            "cv_length",
            "mean",
            "sem",
            "geometric_mean",
            "harmonic_mean",
            "stddev",
            "variance",
            "cv",
            "nullcount",
            "n_negative",
            "n_zero",
            "n_positive",
            "max_precision",
            "sparsity",
            "percentiles",
        ],
        svec![
            "n",
            "Integer",
            "",
            "55",
            "1",
            "10",
            "9",
            "Ascending",
            "1",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "5.5",
            "0.9083",
            "4.5287",
            "3.4142",
            "2.8723",
            "8.25",
            "52.2233",
            "0",
            "0",
            "0",
            "10",
            "",
            "0",
            "10: 1|25: 3|50: 5|75: 8|90: 9",
        ],
    ];

    assert_eq!(got, expected);
}

#[test]
fn stats_percentiles_floats() {
    let wrk = Workdir::new("stats_percentiles");
    wrk.create(
        "data.csv",
        vec![
            svec!["n"],
            svec!["1"],
            svec!["2"],
            svec!["3"],
            svec!["4"],
            svec!["5"],
            svec!["6"],
            svec!["7"],
            svec!["8"],
            svec!["9"],
            svec!["10"],
            svec!["11"],
            svec!["12"],
            svec!["13"],
            svec!["14"],
            svec!["15"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv")
        .arg("--percentiles")
        .arg("--percentile-list")
        .arg("10.5,25.25,50.75,75.6,90.1");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());

    let expected = vec![
        svec![
            "field",
            "type",
            "is_ascii",
            "sum",
            "min",
            "max",
            "range",
            "sort_order",
            "sortiness",
            "min_length",
            "max_length",
            "sum_length",
            "avg_length",
            "stddev_length",
            "variance_length",
            "cv_length",
            "mean",
            "sem",
            "geometric_mean",
            "harmonic_mean",
            "stddev",
            "variance",
            "cv",
            "nullcount",
            "n_negative",
            "n_zero",
            "n_positive",
            "max_precision",
            "sparsity",
            "percentiles",
        ],
        svec![
            "n",
            "Integer",
            "",
            "120",
            "1",
            "15",
            "14",
            "Ascending",
            "1",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "8",
            "1.1155",
            "6.4234",
            "4.5205",
            "4.3205",
            "18.6667",
            "54.0062",
            "0",
            "0",
            "0",
            "15",
            "",
            "0",
            "10: 2|25: 4|50: 8|75: 12|90: 14"
        ],
    ];

    //
    assert_eq!(got, expected);
}

#[test]
fn stats_percentiles_with_dates() {
    let wrk = Workdir::new("stats_percentiles_dates");
    wrk.create(
        "data.csv",
        vec![
            svec!["date"],
            svec!["2020-01-01"],
            svec!["2020-02-01"],
            svec!["2020-03-01"],
            svec!["2020-04-01"],
            svec!["2020-05-01"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv")
        .arg("--percentiles")
        .arg("--percentile-list")
        .arg("25,50,75")
        .arg("--infer-dates");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());

    let expected = vec![
        svec![
            "field",
            "type",
            "is_ascii",
            "sum",
            "min",
            "max",
            "range",
            "sort_order",
            "sortiness",
            "min_length",
            "max_length",
            "sum_length",
            "avg_length",
            "stddev_length",
            "variance_length",
            "cv_length",
            "mean",
            "sem",
            "geometric_mean",
            "harmonic_mean",
            "stddev",
            "variance",
            "cv",
            "nullcount",
            "n_negative",
            "n_zero",
            "n_positive",
            "max_precision",
            "sparsity",
            "percentiles",
        ],
        svec![
            "date",
            "Date",
            "",
            "",
            "2020-01-01",
            "2020-05-01",
            "121",
            "Ascending",
            "1",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "2020-03-01",
            "19.10099",
            "18322.55022",
            "18322.50044",
            "42.71112",
            "1824.24",
            "0.2331",
            "0",
            "",
            "",
            "",
            "",
            "0",
            "25: 2020-02-01|50: 2020-03-01|75: 2020-04-01",
        ],
    ];

    assert_eq!(got, expected);
}

#[test]
fn stats_percentiles_with_nulls() {
    let wrk = Workdir::new("stats_percentiles_nulls");
    wrk.create(
        "data.csv",
        vec![
            svec!["n"],
            svec!["1"],
            svec![""],
            svec!["3"],
            svec![""],
            svec!["5"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv")
        .arg("--percentiles")
        .arg("--percentile-list")
        .arg("25,50,75");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());

    let expected = vec![
        svec![
            "field",
            "type",
            "is_ascii",
            "sum",
            "min",
            "max",
            "range",
            "sort_order",
            "sortiness",
            "min_length",
            "max_length",
            "sum_length",
            "avg_length",
            "stddev_length",
            "variance_length",
            "cv_length",
            "mean",
            "sem",
            "geometric_mean",
            "harmonic_mean",
            "stddev",
            "variance",
            "cv",
            "nullcount",
            "n_negative",
            "n_zero",
            "n_positive",
            "max_precision",
            "sparsity",
            "percentiles",
        ],
        svec![
            "n",
            "Integer",
            "",
            "9",
            "1",
            "5",
            "4",
            "Ascending",
            "1",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "3",
            "0.9428",
            "2.4662",
            "1.9565",
            "1.633",
            "2.6667",
            "54.4331",
            "2",
            "0",
            "0",
            "3",
            "",
            "0.4",
            "25: 1|50: 3|75: 5",
        ],
    ];

    assert_eq!(got, expected);
}

#[test]
fn stats_percentiles_mixed_types() {
    let wrk = Workdir::new("stats_percentiles_mixed");
    wrk.create(
        "data.csv",
        vec![
            svec!["mixed"],
            svec!["1"],
            svec!["2.5"],
            svec!["abc"],
            svec!["3"],
            svec!["4.7"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv")
        .arg("--percentiles")
        .arg("--percentile-list")
        .arg("25,50,75");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());

    let expected = vec![
        svec![
            "field",
            "type",
            "is_ascii",
            "sum",
            "min",
            "max",
            "range",
            "sort_order",
            "sortiness",
            "min_length",
            "max_length",
            "sum_length",
            "avg_length",
            "stddev_length",
            "variance_length",
            "cv_length",
            "mean",
            "sem",
            "geometric_mean",
            "harmonic_mean",
            "stddev",
            "variance",
            "cv",
            "nullcount",
            "n_negative",
            "n_zero",
            "n_positive",
            "max_precision",
            "sparsity",
            "percentiles",
        ],
        svec![
            "mixed", "String", "true", "", "1", "abc", "", "Unsorted", "0.5", "1", "3", "11",
            "2.2", "0.9798", "0.96", "0.4454", "", "", "", "", "", "", "", "0", "", "", "", "",
            "0", "",
        ],
    ];

    assert_eq!(got, expected);
}

#[test]
fn stats_percentiles_edge_cases() {
    let wrk = Workdir::new("stats_percentiles_edge");
    wrk.create(
        "data.csv",
        vec![
            svec!["n"],
            svec!["0.0000001"],
            svec!["1000000"],
            svec!["-999999"],
            svec!["0.0000099"],
            svec!["999999"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv")
        .arg("--percentiles")
        .arg("--percentile-list")
        .arg("10,25,50,75,90");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());

    let expected = vec![
        svec![
            "field",
            "type",
            "is_ascii",
            "sum",
            "min",
            "max",
            "range",
            "sort_order",
            "sortiness",
            "min_length",
            "max_length",
            "sum_length",
            "avg_length",
            "stddev_length",
            "variance_length",
            "cv_length",
            "mean",
            "sem",
            "geometric_mean",
            "harmonic_mean",
            "stddev",
            "variance",
            "cv",
            "nullcount",
            "n_negative",
            "n_zero",
            "n_positive",
            "max_precision",
            "sparsity",
            "percentiles",
        ],
        svec![
            "n",
            "Float",
            "",
            "1000000",
            "-999999.0",
            "1000000.0",
            "1999999",
            "Unsorted",
            "0.5",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "200000",
            "334663.7716",
            "",
            "",
            "748330.9428",
            "559999199999.6",
            "374.1655",
            "0",
            "1",
            "0",
            "4",
            // 0.0000001 and 0.0000099 each have 7 decimal places
            "7",
            "0",
            "10: -999999|25: 0|50: 0|75: 999999|90: 1000000"
        ],
    ];

    assert_eq!(got, expected);
}

#[test]
fn stats_percentiles_custom_list() {
    let wrk = Workdir::new("stats_percentiles_custom");
    wrk.create(
        "data.csv",
        vec![
            svec!["n"],
            svec!["1"],
            svec!["2"],
            svec!["3"],
            svec!["4"],
            svec!["5"],
            svec!["6"],
            svec!["7"],
            svec!["8"],
            svec!["9"],
            svec!["10"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv")
        .arg("--percentiles")
        .arg("--percentile-list")
        .arg("1,5,33.3,66.6,95,99");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());

    let expected = vec![
        svec![
            "field",
            "type",
            "is_ascii",
            "sum",
            "min",
            "max",
            "range",
            "sort_order",
            "sortiness",
            "min_length",
            "max_length",
            "sum_length",
            "avg_length",
            "stddev_length",
            "variance_length",
            "cv_length",
            "mean",
            "sem",
            "geometric_mean",
            "harmonic_mean",
            "stddev",
            "variance",
            "cv",
            "nullcount",
            "n_negative",
            "n_zero",
            "n_positive",
            "max_precision",
            "sparsity",
            "percentiles",
        ],
        svec![
            "n",
            "Integer",
            "",
            "55",
            "1",
            "10",
            "9",
            "Ascending",
            "1",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "5.5",
            "0.9083",
            "4.5287",
            "3.4142",
            "2.8723",
            "8.25",
            "52.2233",
            "0",
            "0",
            "0",
            "10",
            "",
            "0",
            "1: 1|5: 1|33: 4|66: 7|95: 10|99: 10",
        ],
    ];

    assert_eq!(got, expected);
}

#[test]
fn stats_percentiles_single_value() {
    let wrk = Workdir::new("stats_percentiles_single");
    wrk.create("data.csv", vec![svec!["n"], svec!["42"]]);

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv")
        .arg("--percentiles")
        .arg("--percentile-list")
        .arg("25,50,75");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());

    let expected = vec![
        svec![
            "field",
            "type",
            "is_ascii",
            "sum",
            "min",
            "max",
            "range",
            "sort_order",
            "sortiness",
            "min_length",
            "max_length",
            "sum_length",
            "avg_length",
            "stddev_length",
            "variance_length",
            "cv_length",
            "mean",
            "sem",
            "geometric_mean",
            "harmonic_mean",
            "stddev",
            "variance",
            "cv",
            "nullcount",
            "n_negative",
            "n_zero",
            "n_positive",
            "max_precision",
            "sparsity",
            "percentiles",
        ],
        svec![
            "n",
            "Integer",
            "",
            "42",
            "42",
            "42",
            "0",
            "Unsorted",
            "0",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "42",
            "0",
            "42",
            "42",
            "0",
            "0",
            "0",
            "0",
            "0",
            "0",
            "1",
            "",
            "0",
            "25: 42|50: 42|75: 42",
        ],
    ];

    assert_eq!(got, expected);
}

#[test]
fn stats_percentiles_deciles_lowercase() {
    let wrk = Workdir::new("stats_percentiles_deciles_lowercase");
    wrk.create(
        "data.csv",
        vec![
            svec!["n"],
            svec!["4"],
            svec!["8"],
            svec!["1"],
            svec!["5"],
            svec!["3"],
            svec!["6"],
            svec!["7"],
            svec!["9"],
            svec!["2"],
            svec!["10"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv")
        .arg("--percentiles")
        .arg("--percentile-list")
        .arg("deciles");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());

    // Find the percentiles column value
    let headers = &got[0];
    let percentiles_idx = headers
        .iter()
        .position(|h| h == "percentiles")
        .expect("percentiles column should exist");
    let percentiles_value = &got[1][percentiles_idx];

    // Deciles should expand to: 10,20,30,40,50,60,70,80,90 (i.e., the 10th, 20th, ..., 90th
    // percentiles; 9 values) Verify we have 9 percentile values separated by |
    let percentile_count = percentiles_value.matches('|').count() + 1;
    assert_eq!(
        percentile_count, 9,
        "Deciles should produce 9 percentile values"
    );
    // Verify the values are reasonable (should contain values from the dataset)
    assert!(
        percentiles_value.contains("1"),
        "Should contain first value"
    );
    assert!(percentiles_value.contains("9"), "Should contain last value");
}

#[test]
fn stats_percentiles_deciles_uppercase() {
    let wrk = Workdir::new("stats_percentiles_deciles_uppercase");
    wrk.create(
        "data.csv",
        vec![
            svec!["n"],
            svec!["1"],
            svec!["2"],
            svec!["3"],
            svec!["4"],
            svec!["5"],
            svec!["6"],
            svec!["7"],
            svec!["8"],
            svec!["9"],
            svec!["10"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv")
        .arg("--percentiles")
        .arg("--percentile-list")
        .arg("DECILES");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());

    let headers = &got[0];
    let percentiles_idx = headers
        .iter()
        .position(|h| h == "percentiles")
        .expect("percentiles column should exist");
    let percentiles_value = &got[1][percentiles_idx];

    // Should work the same as lowercase - verify structure
    let percentile_count = percentiles_value.matches('|').count() + 1;
    assert_eq!(
        percentile_count, 9,
        "Deciles should produce 9 percentile values"
    );
}

#[test]
fn stats_percentiles_deciles_mixed_case() {
    let wrk = Workdir::new("stats_percentiles_deciles_mixed_case");
    wrk.create(
        "data.csv",
        vec![
            svec!["n"],
            svec!["1"],
            svec!["2"],
            svec!["3"],
            svec!["4"],
            svec!["5"],
            svec!["6"],
            svec!["7"],
            svec!["8"],
            svec!["9"],
            svec!["10"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv")
        .arg("--percentiles")
        .arg("--percentile-list")
        .arg("DeCiLeS");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());

    let headers = &got[0];
    let percentiles_idx = headers
        .iter()
        .position(|h| h == "percentiles")
        .expect("percentiles column should exist");
    let percentiles_value = &got[1][percentiles_idx];

    // Should work the same as lowercase (case-insensitive) - verify structure
    let percentile_count = percentiles_value.matches('|').count() + 1;
    assert_eq!(
        percentile_count, 9,
        "Deciles should produce 9 percentile values"
    );
}

#[test]
fn stats_percentiles_quintiles_lowercase() {
    let wrk = Workdir::new("stats_percentiles_quintiles_lowercase");
    wrk.create(
        "data.csv",
        vec![
            svec!["n"],
            svec!["1"],
            svec!["2"],
            svec!["3"],
            svec!["4"],
            svec!["5"],
            svec!["6"],
            svec!["7"],
            svec!["8"],
            svec!["9"],
            svec!["10"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv")
        .arg("--percentiles")
        .arg("--percentile-list")
        .arg("quintiles");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());

    let headers = &got[0];
    let percentiles_idx = headers
        .iter()
        .position(|h| h == "percentiles")
        .expect("percentiles column should exist");
    let percentiles_value = &got[1][percentiles_idx];

    // Quintiles should expand to: 20,40,60,80 (4 values)
    // Verify we have 4 percentile values separated by |
    let percentile_count = percentiles_value.matches('|').count() + 1;
    assert_eq!(
        percentile_count, 4,
        "Quintiles should produce 4 percentile values"
    );
    // Verify the values are reasonable
    assert!(
        percentiles_value.contains("2") || percentiles_value.contains("4"),
        "Should contain reasonable values"
    );
}

#[test]
fn stats_percentiles_quintiles_uppercase() {
    let wrk = Workdir::new("stats_percentiles_quintiles_uppercase");
    wrk.create(
        "data.csv",
        vec![
            svec!["n"],
            svec!["1"],
            svec!["2"],
            svec!["3"],
            svec!["4"],
            svec!["5"],
            svec!["6"],
            svec!["7"],
            svec!["8"],
            svec!["9"],
            svec!["10"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv")
        .arg("--percentiles")
        .arg("--percentile-list")
        .arg("QUINTILES");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());

    let headers = &got[0];
    let percentiles_idx = headers
        .iter()
        .position(|h| h == "percentiles")
        .expect("percentiles column should exist");
    let percentiles_value = &got[1][percentiles_idx];

    // Should work the same as lowercase - verify structure
    let percentile_count = percentiles_value.matches('|').count() + 1;
    assert_eq!(
        percentile_count, 4,
        "Quintiles should produce 4 percentile values"
    );
}

#[test]
fn stats_percentiles_quintiles_mixed_case() {
    let wrk = Workdir::new("stats_percentiles_quintiles_mixed_case");
    wrk.create(
        "data.csv",
        vec![
            svec!["n"],
            svec!["1"],
            svec!["2"],
            svec!["3"],
            svec!["4"],
            svec!["5"],
            svec!["6"],
            svec!["7"],
            svec!["8"],
            svec!["9"],
            svec!["10"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv")
        .arg("--percentiles")
        .arg("--percentile-list")
        .arg("QuInTiLeS");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());

    let headers = &got[0];
    let percentiles_idx = headers
        .iter()
        .position(|h| h == "percentiles")
        .expect("percentiles column should exist");
    let percentiles_value = &got[1][percentiles_idx];

    // Should work the same as lowercase (case-insensitive) - verify structure
    let percentile_count = percentiles_value.matches('|').count() + 1;
    assert_eq!(
        percentile_count, 4,
        "Quintiles should produce 4 percentile values"
    );
}

#[test]
fn stats_percentiles_deciles_with_more_values() {
    let wrk = Workdir::new("stats_percentiles_deciles_more_values");
    wrk.create(
        "data.csv",
        vec![
            svec!["n"],
            svec!["1"],
            svec!["2"],
            svec!["3"],
            svec!["4"],
            svec!["5"],
            svec!["6"],
            svec!["7"],
            svec!["8"],
            svec!["9"],
            svec!["10"],
            svec!["11"],
            svec!["12"],
            svec!["13"],
            svec!["14"],
            svec!["15"],
            svec!["16"],
            svec!["17"],
            svec!["18"],
            svec!["19"],
            svec!["20"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv")
        .arg("--percentiles")
        .arg("--percentile-list")
        .arg("deciles");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());

    let headers = &got[0];
    let percentiles_idx = headers
        .iter()
        .position(|h| h == "percentiles")
        .expect("percentiles column should exist");
    let percentiles_value = &got[1][percentiles_idx];

    // Deciles: 10,20,30,40,50,60,70,80,90 (9 values)
    // Verify we have 9 percentile values
    let percentile_count = percentiles_value.matches('|').count() + 1;
    assert_eq!(
        percentile_count, 9,
        "Deciles should produce 9 percentile values"
    );
    // Verify values are from the dataset range
    assert!(
        percentiles_value.contains("2") || percentiles_value.contains("1"),
        "Should contain values from dataset"
    );
    assert!(
        percentiles_value.contains("20")
            || percentiles_value.contains("18")
            || percentiles_value.contains("19"),
        "Should contain values near end of dataset"
    );
}

#[test]
fn stats_percentiles_quintiles_with_more_values() {
    let wrk = Workdir::new("stats_percentiles_quintiles_more_values");
    wrk.create(
        "data.csv",
        vec![
            svec!["n"],
            svec!["1"],
            svec!["2"],
            svec!["3"],
            svec!["4"],
            svec!["5"],
            svec!["6"],
            svec!["7"],
            svec!["8"],
            svec!["9"],
            svec!["10"],
            svec!["11"],
            svec!["12"],
            svec!["13"],
            svec!["14"],
            svec!["15"],
            svec!["16"],
            svec!["17"],
            svec!["18"],
            svec!["19"],
            svec!["20"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv")
        .arg("--percentiles")
        .arg("--percentile-list")
        .arg("quintiles");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());

    let headers = &got[0];
    let percentiles_idx = headers
        .iter()
        .position(|h| h == "percentiles")
        .expect("percentiles column should exist");
    let percentiles_value = &got[1][percentiles_idx];

    // Quintiles: 20,40,60,80 (4 values)
    // Verify we have 4 percentile values
    let percentile_count = percentiles_value.matches('|').count() + 1;
    assert_eq!(
        percentile_count, 4,
        "Quintiles should produce 4 percentile values"
    );
    // Verify values are from the dataset range
    assert!(
        percentiles_value.contains("4") || percentiles_value.contains("8"),
        "Should contain reasonable values"
    );
}

#[test]
fn stats_percentiles_regular_list_still_works() {
    let wrk = Workdir::new("stats_percentiles_regular_list");
    wrk.create(
        "data.csv",
        vec![
            svec!["n"],
            svec!["1"],
            svec!["2"],
            svec!["3"],
            svec!["4"],
            svec!["5"],
            svec!["6"],
            svec!["7"],
            svec!["8"],
            svec!["9"],
            svec!["10"],
        ],
    );

    // Regular percentile list should still work (not a special value)
    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv")
        .arg("--percentiles")
        .arg("--percentile-list")
        .arg("25,50,75");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());

    let headers = &got[0];
    let percentiles_idx = headers
        .iter()
        .position(|h| h == "percentiles")
        .expect("percentiles column should exist");
    let percentiles_value = &got[1][percentiles_idx];

    // Regular list should work: 25,50,75 -> 3|5|8
    assert_eq!(percentiles_value, "25: 3|50: 5|75: 8");
}

#[test]
fn stats_percentiles_invalid_list() {
    let wrk = Workdir::new("stats_percentiles_invalid_list");
    wrk.create(
        "data.csv",
        vec![svec!["n"], svec!["1"], svec!["2"], svec!["3"]],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv")
        .arg("--percentiles")
        .arg("--percentile-list")
        .arg("10,twenty,30,40,50,60,70,80,90,100");
    wrk.assert_err(&mut cmd);
}

#[test]
fn stats_infer_boolean_prefix_pattern() {
    let wrk = Workdir::new("stats_infer_boolean_prefix_pattern");
    let test_file = wrk.load_test_file("boston311-10-boolean-tf.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-boolean")
        .arg("--boolean-patterns")
        .arg("t*:f*")
        .arg(test_file);

    let got: String = wrk.stdout(&mut cmd);

    let expected = wrk.load_test_resource("boston311-10-boolean-tf-stats.csv");

    assert_eq!(dos2unix(&got), dos2unix(&expected).trim_end());
}

#[test]
fn stats_infer_boolean_multiple_patterns() {
    let wrk = Workdir::new("stats_infer_boolean_multiple_patterns");
    let test_file = wrk.load_test_file("boston311-10-boolean-tf.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-boolean")
        .arg("--boolean-patterns")
        .arg("true:false,t*:f*,y*:n*")
        .arg(test_file);

    let got: String = wrk.stdout(&mut cmd);

    let expected = wrk.load_test_resource("boston311-10-boolean-tf-stats.csv");

    assert_eq!(dos2unix(&got), dos2unix(&expected).trim_end());
}

#[test]
fn stats_infer_boolean_case_insensitive() {
    let wrk = Workdir::new("stats_infer_boolean_case_insensitive");
    let test_file = wrk.load_test_file("boston311-10-boolean-tf.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-boolean")
        .arg("--boolean-patterns")
        .arg("TRUE:FALSE")
        .arg(test_file);

    let got: String = wrk.stdout(&mut cmd);

    let expected = wrk.load_test_resource("boston311-10-boolean-tf-stats.csv");

    assert_eq!(dos2unix(&got), dos2unix(&expected).trim_end());
}

#[test]
fn stats_infer_boolean_long_patterns() {
    let wrk = Workdir::new("stats_infer_boolean_long_patterns");

    // Create test data with values that won't match the truthy:falsy pattern
    wrk.create(
        "data.csv",
        vec![
            svec!["col1"],
            svec!["true"],
            svec!["false"],
            svec!["true"],
            svec!["false"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-boolean")
        .arg("--boolean-patterns")
        .arg("truthy:falsy")
        .arg("data.csv");

    let got: String = wrk.stdout(&mut cmd);

    // Should not be inferred as boolean since values don't match pattern
    assert!(!got.contains("Boolean"));
    assert!(got.contains("String"));
}

#[test]
fn stats_infer_boolean_cardinality_three() {
    let wrk = Workdir::new("stats_infer_boolean_cardinality_three");

    // Create a test file with 3 distinct values that would match boolean patterns
    wrk.create(
        "data.csv",
        vec![
            svec!["col1"],
            svec!["true"],
            svec!["truthy"],
            svec!["false"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-boolean")
        .arg("--boolean-patterns")
        .arg("true*:false*")
        .arg("data.csv");

    let got: String = wrk.stdout(&mut cmd);

    // Should not be inferred as boolean because cardinality is 3
    assert!(!got.contains("Boolean"));
    assert!(got.contains("String"));
}

#[test]
fn stats_infer_boolean_empty_pattern() {
    let wrk = Workdir::new("stats_infer_boolean_empty_pattern");
    let test_file = wrk.load_test_file("boston311-10-boolean-tf.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-boolean")
        .arg("--boolean-patterns")
        .arg("")
        .arg(test_file);

    // This should fail with an error
    wrk.assert_err(&mut cmd);
}

#[test]
fn stats_infer_boolean_missing_colon() {
    let wrk = Workdir::new("stats_infer_boolean_missing_colon");
    let test_file = wrk.load_test_file("boston311-10-boolean-tf.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-boolean")
        .arg("--boolean-patterns")
        .arg("truefalse")
        .arg(test_file);

    // This should fail with an error
    wrk.assert_err(&mut cmd);
}

#[test]
fn stats_infer_boolean_missing_true_pattern() {
    let wrk = Workdir::new("stats_infer_boolean_missing_true_pattern");
    let test_file = wrk.load_test_file("boston311-10-boolean-tf.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-boolean")
        .arg("--boolean-patterns")
        .arg(":false")
        .arg(test_file);

    // This should fail with an error
    wrk.assert_err(&mut cmd);
}

#[test]
fn stats_infer_boolean_missing_false_pattern() {
    let wrk = Workdir::new("stats_infer_boolean_missing_false_pattern");
    let test_file = wrk.load_test_file("boston311-10-boolean-tf.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-boolean")
        .arg("--boolean-patterns")
        .arg("true:")
        .arg(test_file);

    // This should fail with an error
    wrk.assert_err(&mut cmd);
}

#[test]
fn stats_infer_boolean_bare_asterisk_rejected() {
    // A bare "*" has an empty prefix, which would match every value.
    let wrk = Workdir::new("stats_infer_boolean_bare_asterisk_rejected");
    let test_file = wrk.load_test_file("boston311-10-boolean-tf.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-boolean")
        .arg("--boolean-patterns")
        .arg("*:0")
        .arg(&test_file);
    wrk.assert_err(&mut cmd);

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-boolean")
        .arg("--boolean-patterns")
        .arg("1:*")
        .arg(&test_file);
    wrk.assert_err(&mut cmd);
}

#[test]
fn stats_infer_boolean_identical_patterns_rejected() {
    let wrk = Workdir::new("stats_infer_boolean_identical_patterns_rejected");
    let test_file = wrk.load_test_file("boston311-10-boolean-tf.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-boolean")
        .arg("--boolean-patterns")
        .arg("y:y")
        .arg(test_file);
    wrk.assert_err(&mut cmd);
}

#[test]
fn stats_infer_boolean_extra_colon_rejected() {
    let wrk = Workdir::new("stats_infer_boolean_extra_colon_rejected");
    let test_file = wrk.load_test_file("boston311-10-boolean-tf.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-boolean")
        .arg("--boolean-patterns")
        .arg("true:false:extra")
        .arg(test_file);
    wrk.assert_err(&mut cmd);
}

#[test]
fn stats_cache_invalidates_on_percentile_list_change() {
    // Regression: with --everything, the cache short-circuit must compare
    // flag_percentile_list. Otherwise, switching --percentile-list returns
    // stale percentiles from the cache.
    let wrk = Workdir::new("stats_cache_invalidates_on_percentile_list_change");
    wrk.create(
        "data.csv",
        vec![
            svec!["v"],
            svec!["1"],
            svec!["2"],
            svec!["3"],
            svec!["4"],
            svec!["5"],
            svec!["6"],
            svec!["7"],
            svec!["8"],
            svec!["9"],
            svec!["10"],
        ],
    );

    // First run: cache --everything with default percentile list.
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .arg("--percentiles")
        .arg("--cache-threshold")
        .arg("1")
        .arg("data.csv");
    wrk.assert_success(&mut cmd);

    // Second run: same cache file, but a different --percentile-list.
    // Must NOT reuse the cached row.
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .arg("--percentiles")
        .arg("--percentile-list")
        .arg("25,75")
        .arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // For values 1..=10 (nearest-rank): default list "5,10,40,60,90,95" yields
    // "1|1|4|6|9|10"; the requested "25,75" yields "3|8". A stale cache would
    // return the default list's value. Either way, the result must differ from
    // the default and reflect the two requested percentiles (separator-split
    // gives exactly 2 fields).
    let header = &got[0];
    let pct_idx = header
        .iter()
        .position(|h| h == "percentiles")
        .expect("percentiles column present");
    let pct_value = &got[1][pct_idx];
    let parts: Vec<&str> = pct_value.split('|').collect();
    assert_eq!(
        parts.len(),
        2,
        "expected 2 percentiles for --percentile-list 25,75, got {pct_value:?}"
    );
}

#[test]
fn stats_cache_invalidates_on_weight_change() {
    // Regression: --weight writes to <stem>.stats.weighted.csv regardless of which
    // weight column is used. The --everything cache short-circuit must compare
    // flag_weight or different weight columns will silently share a cache.
    let wrk = Workdir::new("stats_cache_invalidates_on_weight_change");
    wrk.create(
        "data.csv",
        vec![
            svec!["v", "w1", "w2"],
            svec!["1", "1", "10"],
            svec!["2", "1", "1"],
            svec!["3", "1", "1"],
            svec!["4", "1", "1"],
            svec!["5", "1", "1"],
        ],
    );

    // First run: cache with --weight w1 (uniform weights => weighted mean = 3).
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .arg("--weight")
        .arg("w1")
        .arg("--cache-threshold")
        .arg("1")
        .arg("data.csv");
    wrk.assert_success(&mut cmd);

    // Second run: --weight w2. The first record dominates so the weighted mean
    // must shift toward 1, not stay at the cached 3.
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .arg("--weight")
        .arg("w2")
        .arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    let header = &got[0];
    let field_idx = header.iter().position(|h| h == "field").unwrap();
    let mean_idx = header.iter().position(|h| h == "mean").unwrap();
    let v_row = got
        .iter()
        .skip(1)
        .find(|r| r[field_idx] == "v")
        .expect("row for column v");
    let mean: f64 = v_row[mean_idx].parse().expect("numeric mean");
    // With weights [10,1,1,1,1] over values [1..=5], weighted mean = 24/14 ≈ 1.714.
    assert!(
        (mean - 24.0 / 14.0).abs() < 1e-3,
        "weighted mean should reflect new weight column, got {mean}"
    );
}

#[test]
fn stats_cache_invalidates_on_select_change() {
    // Regression: with --everything, the cache short-circuit (in `run`) must
    // compare flag_select. Otherwise the cached output (computed for the first
    // run's selection) is served for a different --select.
    let wrk = Workdir::new("stats_cache_invalidates_on_select_change");
    wrk.create(
        "data.csv",
        vec![
            svec!["a", "b", "c", "d"],
            svec!["1", "10", "100", "1000"],
            svec!["2", "20", "200", "2000"],
            svec!["3", "30", "300", "3000"],
        ],
    );

    // First run: cache --everything --select a,b
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .args(["--select", "a,b"])
        .args(["--cache-threshold", "1"])
        .arg("data.csv");
    wrk.assert_success(&mut cmd);

    // Second run: --select c,d. Cache must be invalidated.
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .args(["--select", "c,d"])
        .arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    let header = &got[0];
    let field_idx = header.iter().position(|h| h == "field").unwrap();
    let fields: Vec<&str> = got.iter().skip(1).map(|r| r[field_idx].as_str()).collect();
    assert_eq!(
        fields.len(),
        2,
        "expected 2 rows for select c,d, got {fields:?}"
    );
    assert!(
        fields.contains(&"c") && fields.contains(&"d"),
        "expected stats for columns c,d but got {fields:?}"
    );
}

#[test]
fn stats_cache_invalidates_on_round_change() {
    // Regression: --round affects the formatted values stored in the cache CSV.
    // The --everything cache short-circuit must compare flag_round.
    let wrk = Workdir::new("stats_cache_invalidates_on_round_change");
    wrk.create(
        "data.csv",
        vec![
            svec!["v"],
            svec!["1.123456"],
            svec!["2.234567"],
            svec!["3.345678"],
        ],
    );

    // First run: cache with --round 5 (5 decimal places).
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .args(["--round", "5"])
        .args(["--cache-threshold", "1"])
        .arg("data.csv");
    wrk.assert_success(&mut cmd);

    // Second run: --round 1. Stale cache would still show 5-decimal values.
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .args(["--round", "1"])
        .arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    let header = &got[0];
    let mean_idx = header.iter().position(|h| h == "mean").unwrap();
    let mean = &got[1][mean_idx];
    let decimals = mean.split('.').nth(1).map_or(0, str::len);
    assert!(
        decimals <= 1,
        "expected ≤1 decimal place under --round 1, got mean={mean:?}"
    );
}

#[test]
fn stats_cache_invalidates_on_typesonly_change() {
    // The --everything cache CSV holds the full stats schema; --typesonly
    // expects a much smaller schema. The cache short-circuit must compare
    // flag_typesonly, otherwise the full row leaks through.
    let wrk = Workdir::new("stats_cache_invalidates_on_typesonly_change");
    wrk.create(
        "data.csv",
        vec![svec!["v"], svec!["1"], svec!["2"], svec!["3"]],
    );

    // First run: --everything caches full schema.
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .args(["--cache-threshold", "1"])
        .arg("data.csv");
    let everything_cols = wrk.read_stdout::<Vec<Vec<String>>>(&mut cmd)[0].len();
    assert!(everything_cols > 5, "sanity: --everything has many cols");

    // Second run: --typesonly should use the typesonly schema, not the cached row.
    let mut cmd = wrk.command("stats");
    cmd.arg("--typesonly").arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    assert!(
        got[0].len() < everything_cols,
        "--typesonly must not serve the --everything cache; got {} cols, expected < \
         {everything_cols}",
        got[0].len()
    );
}

#[test]
fn stats_cache_invalidates_on_infer_boolean_change() {
    // --infer-boolean changes the type column. The cache short-circuit must
    // compare flag_infer_boolean.
    let wrk = Workdir::new("stats_cache_invalidates_on_infer_boolean_change");
    wrk.create(
        "data.csv",
        vec![
            svec!["b"],
            svec!["true"],
            svec!["false"],
            svec!["true"],
            svec!["false"],
        ],
    );

    // First run: --everything caches with non-Boolean type for column b.
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .args(["--cache-threshold", "1"])
        .arg("data.csv");
    wrk.assert_success(&mut cmd);

    // Second run: --infer-boolean must reclassify b as Boolean.
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .arg("--infer-boolean")
        .arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    let header = &got[0];
    let type_idx = header.iter().position(|h| h == "type").unwrap();
    assert_eq!(
        got[1][type_idx], "Boolean",
        "--infer-boolean must recompute and report Boolean, got {:?}",
        got[1][type_idx]
    );
}

#[test]
fn stats_cache_invalidates_on_boolean_patterns_change() {
    // --infer-boolean uses --boolean-patterns to decide which 2-cardinality
    // values map to Boolean. Changing the patterns must invalidate the cache.
    let wrk = Workdir::new("stats_cache_invalidates_on_boolean_patterns_change");
    wrk.create(
        "data.csv",
        vec![
            svec!["b"],
            svec!["yes"],
            svec!["no"],
            svec!["yes"],
            svec!["no"],
        ],
    );

    // First run: patterns "true:false" — "yes"/"no" do NOT match, so type is String.
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .arg("--infer-boolean")
        .args(["--boolean-patterns", "true:false"])
        .args(["--cache-threshold", "1"])
        .arg("data.csv");
    wrk.assert_success(&mut cmd);

    // Second run: patterns "yes:no" — must reclassify column b as Boolean.
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .arg("--infer-boolean")
        .args(["--boolean-patterns", "yes:no"])
        .arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    let header = &got[0];
    let type_idx = header.iter().position(|h| h == "type").unwrap();
    assert_eq!(
        got[1][type_idx], "Boolean",
        "changing --boolean-patterns must invalidate the cache and recompute as Boolean, got {:?}",
        got[1][type_idx]
    );
}

#[test]
fn stats_cache_invalidates_on_vis_whitespace_change() {
    // --vis-whitespace changes how whitespace-bearing min/max strings are
    // serialized in the stats CSV. The cache short-circuit must compare it.
    let wrk = Workdir::new("stats_cache_invalidates_on_vis_whitespace_change");
    wrk.create(
        "data.csv",
        vec![svec!["s"], svec!["a\tb"], svec!["c d"], svec!["e\nf"]],
    );

    // First run: no --vis-whitespace, raw whitespace in min/max.
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .args(["--cache-threshold", "1"])
        .arg("data.csv");
    let baseline: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let header = &baseline[0];
    let max_idx = header.iter().position(|h| h == "max").unwrap();
    let baseline_max = baseline[1][max_idx].clone();

    // Second run: --vis-whitespace must produce a different (escaped) max
    // value, which means the cache was not reused.
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .arg("--vis-whitespace")
        .arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let max_visible = got[1][max_idx].clone();

    assert_ne!(
        baseline_max, max_visible,
        "--vis-whitespace must change the serialized max; cache appears stale \
         (baseline={baseline_max:?}, vis-whitespace={max_visible:?})"
    );
}

#[test]
fn stats_force_recompute() {
    // --force must skip the cache and recompute from the input. We verify by
    // tampering with the cache CSV in place and confirming --force ignores it.
    use std::path::Path;
    let wrk = Workdir::new("stats_force_recompute");
    wrk.create(
        "data.csv",
        vec![svec!["v"], svec!["1"], svec!["2"], svec!["3"]],
    );

    // Build the cache.
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .args(["--cache-threshold", "1"])
        .arg("data.csv");
    wrk.assert_success(&mut cmd);

    let cache_csv = wrk.path("data.stats.csv");
    assert!(
        Path::new(&cache_csv).exists(),
        "cache CSV should exist after first run"
    );

    // Tamper: write a wrong-but-well-formed CSV. Without --force this would be served.
    std::fs::write(&cache_csv, "field,type\nv,Tampered\n").unwrap();

    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .arg("--force")
        .args(["--cache-threshold", "1"])
        .arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    let header = &got[0];
    let type_idx = header.iter().position(|h| h == "type").unwrap();
    assert_eq!(
        got[1][type_idx], "Integer",
        "--force must recompute; tampered cache leaked through. Got {:?}",
        got[1][type_idx]
    );
}

#[test]
fn stats_cache_corrupt_json_recomputes() {
    // If <stem>.stats.csv.json is unparsable, `run` should silently delete the
    // sidecar files and recompute (it logs a warning). The next run must succeed
    // and rewrite a parseable JSON.
    use std::path::Path;
    let wrk = Workdir::new("stats_cache_corrupt_json_recomputes");
    wrk.create(
        "data.csv",
        vec![svec!["v"], svec!["1"], svec!["2"], svec!["3"]],
    );

    // Build the cache.
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .args(["--cache-threshold", "1"])
        .arg("data.csv");
    wrk.assert_success(&mut cmd);

    let cache_json = wrk.path("data.stats.csv.json");
    assert!(Path::new(&cache_json).exists());

    // Corrupt the JSON sidecar.
    std::fs::write(&cache_json, b"{not valid json").unwrap();

    // Second run: must succeed (recover by recomputing), not panic.
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .args(["--cache-threshold", "1"])
        .arg("data.csv");
    wrk.assert_success(&mut cmd);

    // Cache JSON should be re-written and parseable.
    let json = std::fs::read_to_string(&cache_json).unwrap();
    assert!(
        json.trim_start().starts_with('{') && json.contains("\"qsv_version\""),
        "cache JSON should be regenerated, got: {json:?}"
    );
}

#[test]
fn stats_parallel_vs_sequential_equivalence() {
    // Lock in `Commute::merge` correctness: deterministic, integer-valued
    // fields must agree across --jobs 1 (sequential) and --jobs 4 (parallel).
    // Floating-point fields (mean/variance) are excluded since their merge
    // order can produce tiny ulp differences after rounding.
    let wrk = Workdir::new("stats_parallel_vs_sequential_equivalence");
    let mut data = vec![svec!["v"]];
    for i in 1..=200i64 {
        data.push(vec![format!("{i}")]);
    }
    wrk.create_indexed("data.csv", data);

    let extract = |rows: &[Vec<String>], cols: &[&str]| -> Vec<String> {
        let header = &rows[0];
        cols.iter()
            .map(|c| {
                let i = header
                    .iter()
                    .position(|h| h == c)
                    .unwrap_or_else(|| panic!("column {c} not present"));
                rows[1][i].clone()
            })
            .collect()
    };

    // Deterministic integer-valued columns common to --everything output.
    let cols = [
        "type",
        "min",
        "max",
        "sum",
        "nullcount",
        "n_negative",
        "n_zero",
        "n_positive",
        "max_precision",
        "cardinality",
    ];

    // Sequential: --jobs 1, --cache-threshold 0 to prevent cache reuse on rerun.
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .args(["--jobs", "1"])
        .args(["--cache-threshold", "0"])
        .arg("data.csv");
    let seq: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // Parallel: --jobs 4 over the same indexed file, also no cache reuse.
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .args(["--jobs", "4"])
        .args(["--cache-threshold", "0"])
        .arg("data.csv");
    let par: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    assert_eq!(
        extract(&seq, &cols),
        extract(&par, &cols),
        "deterministic integer fields must match across parallel/sequential"
    );
}

#[test]
fn stats_discarded_cache_needs_no_writable_destination() {
    let wrk = Workdir::new("stats_discarded_cache_needs_no_writable_destination");
    wrk.create("data.csv", vec![svec!["v"], svec!["1"], svec!["2"]]);
    // Block installation even when running as root or on Windows.
    std::fs::create_dir(wrk.path("data.stats.csv")).unwrap();

    for threshold in ["0", "-105"] {
        let mut cmd = wrk.command("stats");
        cmd.args(["--typesonly", "--cache-threshold", threshold, "data.csv"]);
        let rows: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
        assert_eq!(rows, vec![svec!["field", "type"], svec!["v", "Integer"]]);
        assert!(wrk.path("data.stats.csv").is_dir());
    }
}

#[cfg(unix)]
#[test]
fn stats_unwritable_cache_does_not_fail_the_run() {
    use std::os::unix::fs::PermissionsExt;

    let wrk = Workdir::new("stats_unwritable_cache_does_not_fail_the_run");
    wrk.create_subdir("ro").unwrap();
    wrk.create("ro/data.csv", vec![svec!["v"], svec!["1"], svec!["2"]]);
    let ro_dir = wrk.path("ro");
    std::fs::set_permissions(&ro_dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    // root ignores directory permissions, so the directory is not read-only for it
    let probe = ro_dir.join("probe");
    let is_read_only = std::fs::File::create(&probe).is_err();
    let _ = std::fs::remove_file(&probe);

    // (extra args, whether a cache was asked for and so its loss is reported on stderr)
    let cases: [(&[&str], bool); 3] = [
        (&[], false),
        (&["--cache-threshold", "1"], true),
        (&["--stats-jsonl"], true),
    ];
    let outputs: Vec<_> = cases
        .iter()
        .map(|(extra_args, _)| {
            let mut cmd = wrk.command("stats");
            cmd.arg("--typesonly").args(*extra_args).arg("ro/data.csv");
            wrk.output(&mut cmd)
        })
        .collect();
    let leftovers: Vec<_> = std::fs::read_dir(&ro_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();

    // restore before asserting, so a failure still leaves a removable workdir
    std::fs::set_permissions(&ro_dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    if !is_read_only {
        return;
    }

    for ((extra_args, cache_wanted), output) in cases.iter().zip(outputs) {
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{extra_args:?} failed: {stderr}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            "field,type\nv,Integer\n",
            "{extra_args:?}"
        );
        assert_eq!(
            stderr.contains("Could not write the stats cache"),
            *cache_wanted,
            "{extra_args:?} stderr: {stderr}"
        );
    }
    // no stats CSV, sidecar or JSONL, and no stray temp
    assert_eq!(leftovers, ["data.csv"]);
}

// #5222: both callers need a fresh, unweighted stats CSV before they can proceed.
#[test]
fn stats_required_cache_rejects_incompatible_options() {
    let wrk = Workdir::new("stats_required_cache_rejects_incompatible_options");
    wrk.create_from_string("data.csv", "v,w\n1,1\n2,1\n3,1\n");
    let mut stats = wrk.command("stats");
    stats.args(["--everything", "--cache-threshold", "1", "data.csv"]);
    wrk.assert_success(&mut stats);
    let stale = wrk.read_to_string("data.stats.csv").unwrap();
    wrk.create_from_string("data.csv", "v,w\n100,1\n200,1\n300,1\n");
    crate::set_mtime(wrk.path("data.stats.csv"), std::time::UNIX_EPOCH);

    for command in ["moarstats", "pragmastat"] {
        for (options, flag) in [
            ("--help", "--help"),
            ("-Eh", "--help"),
            ("--weight w", "--weight"),
            ("-c 0", "--cache-threshold"),
            ("--cache-threshold=-15", "--cache-threshold"),
        ] {
            let mut cmd = wrk.command(command);
            cmd.args([
                "--stats-options",
                options,
                "--output",
                "out.csv",
                "data.csv",
            ]);
            let output = wrk.output(&mut cmd);
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(
                !output.status.success(),
                "{command} used a stale baseline: {stderr}"
            );
            assert!(stderr.contains(flag), "{command} {options}: {stderr}");
            assert_eq!(wrk.read_to_string("data.stats.csv").unwrap(), stale);
        }
    }
}

// #5214: only a permission or read-only failure is tolerated. Any other failure to write the
// cache is still an error, here a directory sitting where the stats CSV goes.
#[cfg(unix)]
#[test]
fn stats_cache_write_failure_other_than_permission_is_an_error() {
    let wrk = Workdir::new("stats_cache_write_failure_other_than_permission_is_an_error");
    wrk.create("data.csv", vec![svec!["v"], svec!["1"], svec!["2"]]);
    std::fs::create_dir(wrk.path("data.stats.csv")).unwrap();

    let mut cmd = wrk.command("stats");
    cmd.args(["--typesonly", "data.csv"]);
    wrk.assert_err(&mut cmd);
    assert!(wrk.path("data.stats.csv").is_dir());
    assert!(!wrk.path("data.stats.csv.json").exists());
}

// #5214: the input's directory is read-only, and may already hold a cache from when it was not.
#[cfg(unix)]
#[test]
fn stats_read_only_input_directory() {
    use std::os::unix::fs::PermissionsExt;

    let wrk = Workdir::new("stats_read_only_input_directory");
    wrk.create_subdir("ro").unwrap();
    wrk.create("ro/data.csv", vec![svec!["v"], svec!["1"], svec!["2"]]);
    let ro_dir = wrk.path("ro");
    // backdate the input, so the cache is newer than it even where mtimes are coarse
    std::fs::File::options()
        .write(true)
        .open(wrk.path("ro/data.csv"))
        .unwrap()
        .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(60))
        .unwrap();

    // a valid cache written while the directory was still writable
    let mut cmd = wrk.command("stats");
    cmd.args(["--typesonly", "--cache-threshold", "1", "ro/data.csv"]);
    wrk.assert_success(&mut cmd);
    let cached_csv = std::fs::read_to_string(wrk.path("ro/data.stats.csv")).unwrap();
    let cached_sidecar = std::fs::read_to_string(wrk.path("ro/data.stats.csv.json")).unwrap();

    std::fs::set_permissions(&ro_dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    // root ignores directory permissions, so the directory is not read-only for it
    let probe = ro_dir.join("probe");
    let is_read_only = std::fs::File::create(&probe).is_err();
    let _ = std::fs::remove_file(&probe);

    // cache hit that cannot write its JSONL; then a recompute that cannot replace the cache
    let mut hit_cmd = wrk.command("stats");
    hit_cmd.args(["--typesonly", "--cache-threshold", "1", "--stats-jsonl"]);
    hit_cmd.arg("ro/data.csv");
    let hit = wrk.output(&mut hit_cmd);
    let mut recompute_cmd = wrk.command("stats");
    recompute_cmd.args(["--cardinality", "--cache-threshold", "1", "ro/data.csv"]);
    let recompute = wrk.output(&mut recompute_cmd);

    // restore before asserting, so a failure still leaves a removable workdir
    std::fs::set_permissions(&ro_dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    if !is_read_only {
        return;
    }

    let hit_stderr = String::from_utf8_lossy(&hit.stderr);
    assert!(hit.status.success(), "cache hit failed: {hit_stderr}");
    assert_eq!(
        String::from_utf8_lossy(&hit.stdout),
        "field,type\nv,Integer\n"
    );
    assert!(
        hit_stderr.contains("data.stats.csv.data.jsonl")
            && !hit_stderr.contains("Could not write the stats cache"),
        "{hit_stderr}"
    );

    let recompute_stderr = String::from_utf8_lossy(&recompute.stderr);
    assert!(
        recompute.status.success(),
        "recompute failed: {recompute_stderr}"
    );
    let recompute_stdout = String::from_utf8_lossy(&recompute.stdout);
    assert!(
        recompute_stdout
            .lines()
            .next()
            .unwrap()
            .contains("cardinality"),
        "{recompute_stdout}"
    );
    assert!(
        recompute_stderr.contains("Could not write the stats cache"),
        "{recompute_stderr}"
    );

    // the old pair could be neither removed nor replaced: it must still be the SAME pair
    assert_eq!(
        std::fs::read_to_string(wrk.path("ro/data.stats.csv")).unwrap(),
        cached_csv
    );
    assert_eq!(
        std::fs::read_to_string(wrk.path("ro/data.stats.csv.json")).unwrap(),
        cached_sidecar
    );
    assert!(!wrk.path("ro/data.stats.csv.data.jsonl").exists());
}

#[test]
fn stats_cache_threshold_zero_removes_stats_cache() {
    // With --cache-threshold 0, `run` deletes both the stats CSV and the JSON
    // sidecar at the end of the run. We pre-seed an orphan sidecar so the test
    // exercises the active-deletion path, not just the never-written path.
    use std::path::Path;
    let wrk = Workdir::new("stats_cache_threshold_zero_removes_stats_cache");
    wrk.create(
        "data.csv",
        vec![svec!["v"], svec!["1"], svec!["2"], svec!["3"]],
    );

    // Pre-seed an orphan JSON sidecar from a hypothetical prior run.
    std::fs::write(wrk.path("data.stats.csv.json"), b"{}").unwrap();

    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .args(["--cache-threshold", "0"])
        .arg("data.csv");
    wrk.assert_success(&mut cmd);

    assert!(
        !Path::new(&wrk.path("data.stats.csv")).exists(),
        "stats cache CSV must not exist when --cache-threshold 0"
    );
    assert!(
        !Path::new(&wrk.path("data.stats.csv.json")).exists(),
        "stats cache JSON must not exist when --cache-threshold 0 (orphan sidecar must be cleaned \
         up)"
    );
}

#[test]
fn stats_issue_2668_semicolon_separator() {
    let wrk = Workdir::new("stats_issue_2668_semicolon_separator");
    wrk.create("data.csv", vec![svec!["h1;h2;h3;h4"], svec!["1;2;3;4"]]);

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv");

    // should not fail, and just treat the data as a single column
    // as the default delimiter is comma, and the separator is semicolon

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec![
            "field",
            "type",
            "is_ascii",
            "sum",
            "min",
            "max",
            "range",
            "sort_order",
            "sortiness",
            "min_length",
            "max_length",
            "sum_length",
            "avg_length",
            "stddev_length",
            "variance_length",
            "cv_length",
            "mean",
            "sem",
            "geometric_mean",
            "harmonic_mean",
            "stddev",
            "variance",
            "cv",
            "nullcount",
            "n_negative",
            "n_zero",
            "n_positive",
            "max_precision",
            "sparsity"
        ],
        svec![
            "h1;h2;h3;h4",
            "String",
            "true",
            "",
            "1;2;3;4",
            "1;2;3;4",
            "",
            "Unsorted",
            "0",
            "7",
            "7",
            "7",
            "7",
            "0",
            "0",
            "0",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "0",
            "",
            "",
            "",
            "",
            "0"
        ],
    ];

    assert_eq!(got, expected);
}

#[test]
fn stats_string_max_length() {
    let wrk = Workdir::new("stats_string_max_length");

    // Create test data with long strings
    wrk.create(
        "data.csv",
        vec![
            svec!["col1", "col2"],
            svec!["short", "very_short"],
            svec!["medium_length_string", "medium_length_string"],
            svec![
                "this_is_a_very_long_string_that_should_be_truncated",
                "another_very_long_string_that_should_be_truncated"
            ],
        ],
    );

    // Run stats with QSV_STATS_STRING_MAX_LENGTH set to 10
    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv").env("QSV_STATS_STRING_MAX_LENGTH", "10");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // Print the output for debugging
    // println!("Output with QSV_STATS_STRING_MAX_WIDTH=10:");
    // for row in &got {
    //     println!("{:?}", row);
    // }

    // Find the min and max values in the output
    let mut min_value = String::new();
    let mut max_value = String::new();

    // Find the row for col1
    for row in &got {
        if !row.is_empty() && row[0] == "col1" {
            // The min and max values are in columns 4 and 5 (0-indexed)
            if row.len() > 5 {
                min_value = row[4].clone();
                max_value = row[5].clone();
            }
            break;
        }
    }

    // Check that the long string was truncated
    assert_eq!(min_value, "medium_len...");
    assert_eq!(max_value, "this_is_a_...");

    // Run stats with QSV_STATS_STRING_MAX_LENGTH set to 20
    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv").env("QSV_STATS_STRING_MAX_LENGTH", "20");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // Find the min and max values in the output
    let mut min_value = String::new();
    let mut max_value = String::new();

    // Find the row for col1
    for row in &got {
        if !row.is_empty() && row[0] == "col1" {
            // The min and max values are in columns 4 and 5 (0-indexed)
            if row.len() > 5 {
                min_value = row[4].clone();
                max_value = row[5].clone();
            }
            break;
        }
    }

    // Check that the long string was truncated with a longer width
    assert_eq!(min_value, "medium_length_string");
    assert_eq!(max_value, "this_is_a_very_long_...");

    // Run stats without the environment variable
    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // Find the min and max values in the output
    let mut min_value = String::new();
    let mut max_value = String::new();

    // Find the row for col1
    for row in &got {
        if !row.is_empty() && row[0] == "col1" {
            // The min and max values are in columns 4 and 5 (0-indexed)
            if row.len() > 5 {
                min_value = row[4].clone();
                max_value = row[5].clone();
            }
            break;
        }
    }

    // Check that the long string was not truncated
    assert_eq!(min_value, "medium_length_string");
    assert_eq!(
        max_value,
        "this_is_a_very_long_string_that_should_be_truncated"
    );
}

#[test]
fn stats_memory_aware_chunking_dynamic() {
    let wrk = Workdir::new("stats_memory_aware_chunking_dynamic");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Create index to enable parallel processing
    let mut cmd = wrk.command("index");
    cmd.arg(test_file.clone());
    wrk.assert_success(&mut cmd);

    // Run stats with QSV_STATS_CHUNK_MEMORY_MB=0 (dynamic sizing)
    // and --everything to trigger non-streaming stats
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .env("QSV_STATS_CHUNK_MEMORY_MB", "0")
        .arg(test_file);

    // Verify stats computation succeeds and output is correct
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());
    // Verify we have headers
    assert!(got.len() > 1);
}

#[test]
fn stats_memory_aware_chunking_fixed_limit() {
    let wrk = Workdir::new("stats_memory_aware_chunking_fixed_limit");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Create index to enable parallel processing
    let mut cmd = wrk.command("index");
    cmd.arg(test_file.clone());
    wrk.assert_success(&mut cmd);

    // Run stats with QSV_STATS_CHUNK_MEMORY_MB set to 100MB (fixed limit)
    // and --everything to trigger non-streaming stats
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .env("QSV_STATS_CHUNK_MEMORY_MB", "100")
        .arg(test_file);

    // Verify stats computation succeeds with fixed memory limit
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());
    assert!(got.len() > 1);
}

#[test]
fn stats_memory_aware_chunking_unset_streaming() {
    let wrk = Workdir::new("stats_memory_aware_chunking_unset_streaming");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Create index to enable parallel processing
    let mut cmd = wrk.command("index");
    cmd.arg(test_file.clone());
    wrk.assert_success(&mut cmd);

    // Run stats without QSV_STATS_CHUNK_MEMORY_MB and without --everything
    // This should use CPU-based chunking (streaming stats only)
    let mut cmd = wrk.command("stats");
    cmd.arg(test_file);

    // Verify stats computation succeeds
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());
    assert!(got.len() > 1);
}

#[test]
fn stats_memory_aware_chunking_unset_non_streaming() {
    let wrk = Workdir::new("stats_memory_aware_chunking_unset_non_streaming");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Create index to enable parallel processing
    let mut cmd = wrk.command("index");
    cmd.arg(test_file.clone());
    wrk.assert_success(&mut cmd);

    // Run stats without QSV_STATS_CHUNK_MEMORY_MB but with --cardinality
    // This should automatically enable dynamic memory-aware chunking
    let mut cmd = wrk.command("stats");
    cmd.arg("--cardinality").arg(test_file);

    // Verify stats computation succeeds
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());
    assert!(got.len() > 1);
}

#[test]
#[ignore = "Creates a 20gb file which takes a long time to run"] // TODO: fix this test
fn stats_auto_index_creation_on_oom() {
    use std::path::Path;

    let wrk = Workdir::new("stats_auto_index_creation_on_oom");

    // Create a larger CSV file to increase chance of triggering OOM check
    // We'll create a file with many rows to make it large enough
    // Target size: at least 10MB to trigger OOM check on most systems
    let mut data = vec![svec!["col1", "col2", "col3", "col4", "col5"]];
    // Create ~10 million rows with reasonably sized data (~200 bytes per row * 10 million rows = 20
    // GB)
    for i in 0..10_000_000 {
        data.push(vec![
            format!("value_{}_with_some_padding_to_make_it_larger", i),
            format!("another_value_{}_with_more_data", i),
            format!("data_{}", i),
            format!("field_{}_content", i),
            format!("final_field_{}_with_additional_text", i),
        ]);
    }
    let test_file = wrk.path("large_data.csv");
    wrk.create("large_data.csv", data);

    // Verify index does not exist initially
    // Use the same path construction as util::idx_path (appends .idx to full path)
    let index_path = format!("{}.idx", test_file.display());
    let index_file = Path::new(&index_path);
    if index_file.exists() {
        std::fs::remove_file(index_file).unwrap();
    }
    assert!(!index_file.exists(), "Index should not exist initially");

    // Simulate OOM by setting QSV_FREEMEMORY_HEADROOM_PCT very high (90%)
    // and using --memcheck to force conservative mode (stricter check)
    // This will make mem_file_check fail for sequential processing
    // Request non-streaming stats to trigger the OOM check
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .arg("--memcheck")
        .env("QSV_FREEMEMORY_HEADROOM_PCT", "90")
        .arg(test_file.clone());

    // Verify stats computation succeeds (should auto-create index)
    // and verify stats output is correct
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());
    assert!(got.len() > 1);

    // Verify index file was created
    // Note: This test may be environment-dependent - on systems with very large RAM,
    // the file might still pass the memory check. The important thing is that
    // the auto-index creation logic exists and works when needed.
    assert!(
        index_file.exists(),
        "Index file should be created automatically when mem_file_check fails"
    );
}

// --- OOM auto-fallback to DataSketches estimators ---
//
// The following tests verify the layered OOM-fallback behavior: when
// mem_file_check returns OutOfMemory, stats automatically enables approx
// quantile/cardinality methods (where flag conflicts allow) in addition to
// the existing auto-index fallback. Like stats_auto_index_creation_on_oom
// above, these need a multi-GB file to deterministically trigger OOM, so
// they are #[ignore]'d by default and must be run with `--ignored`.
//
// The shared `build_large_oom_csv` helper lives in `tests/workdir.rs` so the
// row count, column shape, and padding stay in sync with the parallel
// frequency tests; see `frequency_oom_*` in tests/test_frequency.rs.

#[test]
#[ignore = "Requires a multi-GB file to trigger OOM via mem_file_check"]
fn stats_oom_auto_enables_approx_sketches() {
    let (wrk, test_file) =
        crate::workdir::build_large_oom_csv("stats_oom_auto_enables_approx_sketches");
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .arg("--memcheck")
        .env("QSV_FREEMEMORY_HEADROOM_PCT", "90")
        .arg(test_file);
    let stderr = wrk.stderr_on_success(&mut cmd);
    assert!(
        stderr.contains("auto-enabling DataSketches estimators"),
        "stderr should mention the auto-enable wwarn, got: {stderr}"
    );
    assert!(
        stderr.contains("--quantile-method approx"),
        "stderr should mention quantile auto-enable, got: {stderr}"
    );
    // --everything computes modes, whose exact table is kept regardless of the
    // cardinality method - approx would save nothing, so it is not claimed as a remedy;
    // the cap, which does bound that table, is suggested instead.
    assert!(
        !stderr.contains("--cardinality-method approx"),
        "approx cardinality saves no memory when modes are computed, got: {stderr}"
    );
    assert!(
        stderr.contains("--mode-cardinality-cap"),
        "stderr should point at --mode-cardinality-cap, got: {stderr}"
    );
}

#[test]
#[ignore = "Requires a multi-GB file to trigger OOM via mem_file_check"]
fn stats_oom_with_mode_cap_auto_enables_approx_cardinality() {
    let (wrk, test_file) = crate::workdir::build_large_oom_csv(
        "stats_oom_with_mode_cap_auto_enables_approx_cardinality",
    );
    // With a cap, a column past it drops its exact table, so the HLL estimate is what
    // reports its cardinality - auto-enabling approx is meaningful again.
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .arg("--memcheck")
        .args(["--mode-cardinality-cap", "1000"])
        .env("QSV_FREEMEMORY_HEADROOM_PCT", "90")
        .arg(test_file);
    let stderr = wrk.stderr_on_success(&mut cmd);
    assert!(
        stderr.contains("--cardinality-method approx"),
        "cardinality sketch should auto-enable when a cap is set, got: {stderr}"
    );
    assert!(
        !stderr.contains("Pass --mode-cardinality-cap"),
        "no cap suggestion when a cap is already set, got: {stderr}"
    );
}

#[test]
#[ignore = "Requires a multi-GB file to trigger OOM via mem_file_check"]
fn stats_oom_enables_approx_quantiles_with_weight() {
    let (wrk, test_file) =
        crate::workdir::build_large_oom_csv("stats_oom_enables_approx_quantiles_with_weight");
    // Weight column is col1 (all distinct strings — qsv will treat parse failures
    // as default weight 1.0; this is acceptable for the test because we only care
    // that --weight is *set*, which now selects UDDSketch instead of blocking the
    // quantile auto-enable).
    let mut cmd = wrk.command("stats");
    cmd.arg("--cardinality")
        .arg("--quartiles")
        .arg("--memcheck")
        .arg("--weight")
        .arg("col1")
        .env("QSV_FREEMEMORY_HEADROOM_PCT", "90")
        .arg(test_file);
    let stderr = wrk.stderr_on_success(&mut cmd);
    assert!(
        stderr.contains("--quantile-method approx"),
        "quantile sketch should auto-enable under --weight, got: {stderr}"
    );
    assert!(
        stderr.contains("--cardinality-method approx"),
        "cardinality sketch should still auto-enable, got: {stderr}"
    );
}

#[test]
#[ignore = "Requires a multi-GB file to trigger OOM via mem_file_check"]
fn stats_oom_skips_approx_cardinality_with_infer_boolean() {
    let (wrk, test_file) = crate::workdir::build_large_oom_csv(
        "stats_oom_skips_approx_cardinality_with_infer_boolean",
    );
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .arg("--memcheck")
        .arg("--infer-boolean")
        .env("QSV_FREEMEMORY_HEADROOM_PCT", "90")
        .arg(test_file);
    let stderr = wrk.stderr_on_success(&mut cmd);
    assert!(
        !stderr.contains("--cardinality-method approx"),
        "cardinality sketch should be suppressed under --infer-boolean, got: {stderr}"
    );
    assert!(
        stderr.contains("--quantile-method approx"),
        "quantile sketch should still auto-enable, got: {stderr}"
    );
}

#[test]
fn stats_auto_index_creation_skipped_if_indexed() {
    use std::path::Path;

    let wrk = Workdir::new("stats_auto_index_creation_skipped_if_indexed");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Create index first
    let mut cmd = wrk.command("index");
    cmd.arg(test_file.clone());
    wrk.assert_success(&mut cmd);

    let index_file = Path::new(&test_file).with_extension("csv.idx");
    assert!(index_file.exists(), "Index should exist");

    // Simulate OOM condition
    // With an existing index, parallel processing will be used and mem_file_check is skipped
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .env("QSV_FREEMEMORY_HEADROOM_PCT", "90")
        .arg(test_file);

    // Verify stats computation succeeds (should use existing index, not create new one)
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());
    assert!(got.len() > 1);
}

#[test]
fn stats_auto_index_creation_skipped_for_stdin() {
    use std::io::Write;

    let wrk = Workdir::new("stats_auto_index_creation_skipped_for_stdin");

    // Create a small CSV file
    wrk.create(
        "data.csv",
        vec![
            svec!["col1", "col2"],
            svec!["1", "a"],
            svec!["2", "b"],
            svec!["3", "c"],
        ],
    );

    // Read the file content
    let file_content = wrk.read_to_string("data.csv").unwrap();

    // Run stats with stdin input and non-streaming stats
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .env("QSV_FREEMEMORY_HEADROOM_PCT", "90")
        .stdin(process::Stdio::piped())
        .stdout(process::Stdio::piped());

    // Write to stdin
    let mut child = cmd.spawn().unwrap();
    {
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(file_content.as_bytes()).unwrap();
    }

    // Verify stats computation succeeds (should not attempt to create index for stdin)
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "Stats should succeed for stdin input"
    );
}

#[test]
fn stats_memory_aware_chunking_empty_samples() {
    let wrk = Workdir::new("stats_memory_aware_chunking_empty_samples");

    // Create a CSV file with very few records (< 1000, so sampling may be incomplete)
    let mut data = vec![svec!["col1", "col2"]];
    for i in 0..10 {
        data.push(vec![format!("{}", i), format!("value{}", i)]);
    }
    wrk.create("data.csv", data);

    // Create index to enable parallel processing
    let mut cmd = wrk.command("index");
    cmd.arg("data.csv");
    wrk.assert_success(&mut cmd);

    // Run stats with QSV_STATS_CHUNK_MEMORY_MB=0 (dynamic) and non-streaming stats
    let mut cmd = wrk.command("stats");
    cmd.arg("--cardinality")
        .env("QSV_STATS_CHUNK_MEMORY_MB", "0")
        .arg("data.csv");

    // Verify stats computation succeeds (should fallback to CPU-based chunking)
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());
    assert!(got.len() > 1);
}

#[test]
fn stats_memory_aware_chunking_small_records() {
    let wrk = Workdir::new("stats_memory_aware_chunking_small_records");

    // Create a CSV file with very small records (single character fields)
    let mut data = vec![svec!["a", "b", "c"]];
    for _ in 0..100 {
        data.push(svec!["x", "y", "z"]);
    }
    wrk.create("data.csv", data);

    // Create index to enable parallel processing
    let mut cmd = wrk.command("index");
    cmd.arg("data.csv");
    wrk.assert_success(&mut cmd);

    // Run stats with QSV_STATS_CHUNK_MEMORY_MB set to 1MB (small fixed value)
    // and non-streaming stats
    let mut cmd = wrk.command("stats");
    cmd.arg("--cardinality")
        .env("QSV_STATS_CHUNK_MEMORY_MB", "1")
        .arg("data.csv");

    // Verify stats computation succeeds (chunk size calculation should handle small records)
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());
    assert!(got.len() > 1);
}

#[test]
fn stats_memory_aware_chunking_no_samples_fallback() {
    let wrk = Workdir::new("stats_memory_aware_chunking_no_samples_fallback");

    // Create a minimal CSV file
    wrk.create(
        "data.csv",
        vec![svec!["col1"], svec!["1"], svec!["2"], svec!["3"]],
    );

    // Create index to enable parallel processing
    let mut cmd = wrk.command("index");
    cmd.arg("data.csv");
    wrk.assert_success(&mut cmd);

    // Run stats with QSV_STATS_CHUNK_MEMORY_MB=0 (dynamic) and non-streaming stats
    // With very few records, sampling may not work, so should fallback to CPU-based chunking
    let mut cmd = wrk.command("stats");
    cmd.arg("--cardinality")
        .env("QSV_STATS_CHUNK_MEMORY_MB", "0")
        .arg("data.csv");

    // Verify stats computation succeeds (should fallback to CPU-based chunking)
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());
    assert!(got.len() > 1);
}

// ============================================================================
// Weighted Statistics Tests
// ============================================================================

#[test]
fn stats_weighted_mean_simple() {
    let wrk = Workdir::new("stats_weighted_mean_simple");
    // Values: [1, 2, 3], Weights: [1, 2, 3]
    // Weighted mean = (1*1 + 2*2 + 3*3) / (1+2+3) = 14/6 = 2.3333...
    wrk.create(
        "data.csv",
        vec![
            svec!["value", "weight"],
            svec!["1", "1"],
            svec!["2", "2"],
            svec!["3", "3"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--weight").arg("weight").arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());

    let headers = &got[0];
    let value_row = &got[1];

    // Find mean column
    let mean_idx = headers.iter().position(|h| h == "mean").unwrap();
    let mean_val: f64 = value_row[mean_idx].parse().unwrap();

    // Weighted mean should be approximately 2.3333
    assert!(
        (mean_val - 2.3333333333333335).abs() < 0.0001,
        "Expected weighted mean ~2.333, got {}",
        mean_val
    );
}

#[test]
fn stats_weighted_stats_jsonl_does_not_write_unweighted_cache() {
    // REGRESSION (roborev 4985): the #4697 canonical-JSONL mirror targeted the UNWEIGHTED name,
    // so a weighted run wrote weighted results into `<stem>.stats.csv.data.jsonl`, which readers
    // then consumed as the unweighted cache.
    let wrk = Workdir::new("stats_weighted_stats_jsonl_does_not_write_unweighted_cache");
    wrk.create_from_string("data.csv", "a,w\n1,1\n2,2\n3,3\n");
    let mut cmd = wrk.command("stats");
    cmd.args([
        "--weight",
        "w",
        "--stats-jsonl",
        "--cache-threshold",
        "1",
        "data.csv",
    ]);
    wrk.assert_success(&mut cmd);
    assert!(wrk.path("data.stats.weighted.csv.data.jsonl").exists());
    assert!(
        !wrk.path("data.stats.csv.data.jsonl").exists(),
        "a weighted run must not write the unweighted JSONL cache"
    );
}

// A run through a symlink also writes the cache beside the target (#4697); those copies are
// derived from the target too, so a 0600 target gets no readable copy there either (#4619).
#[cfg(unix)]
#[test]
fn stats_symlink_run_canonical_cache_never_out_permissions_its_target() {
    use std::os::unix::fs::PermissionsExt;

    let wrk = Workdir::new("stats_symlink_run_canonical_cache_never_out_permissions_its_target");
    std::fs::create_dir_all(wrk.path("sub")).unwrap();
    wrk.create_from_string("sub/target.csv", "h1,h2\n1,2\n3,4\n5,6\n");
    std::fs::set_permissions(
        wrk.path("sub/target.csv"),
        std::fs::Permissions::from_mode(0o600),
    )
    .unwrap();
    std::os::unix::fs::symlink(wrk.path("sub/target.csv"), wrk.path("link.csv")).unwrap();

    let mut cmd = wrk.command("stats");
    cmd.args(["--stats-jsonl", "--cache-threshold", "1", "link.csv"]);
    wrk.assert_success(&mut cmd);

    for artifact in [
        "sub/target.stats.csv",
        "sub/target.stats.csv.data.jsonl",
        "sub/target.stats.csv.json",
        "link.stats.csv.json",
    ] {
        let mode = std::fs::metadata(wrk.path(artifact))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(
            mode & 0o077,
            0,
            "{artifact} derived from a 0600 target must not be group- or world-readable (got \
             {mode:o})"
        );
    }
}

#[cfg(unix)]
#[test]
fn stats_symlink_run_does_not_pair_canonical_cache_with_foreign_metadata() {
    // REGRESSION (roborev 4985): syncing ONLY the metadata sidecar beside the symlink target left
    // the target's `.stats.csv` from a different run paired with it, so a direct run with the
    // symlink run's options validated the sidecar and served the stale CSV.
    let wrk = Workdir::new("stats_symlink_run_does_not_pair_canonical_cache_with_foreign_metadata");
    std::fs::create_dir_all(wrk.path("sub")).unwrap();
    wrk.create_from_string("sub/target.csv", "h1,h2\n1,2\n3,4\n5,6\n");
    std::os::unix::fs::symlink(wrk.path("sub/target.csv"), wrk.path("link.csv")).unwrap();

    let run = |args: &[&str]| -> String {
        let mut cmd = wrk.command("stats");
        cmd.args(args);
        wrk.stdout::<String>(&mut cmd)
    };
    run(&["-E", "--cache-threshold", "1", "sub/target.csv"]);
    let via_link = run(&[
        "-E",
        "--no-headers",
        "--stats-jsonl",
        "--cache-threshold",
        "1",
        "link.csv",
    ]);
    let direct = run(&[
        "-E",
        "--no-headers",
        "--cache-threshold",
        "1",
        "sub/target.csv",
    ]);
    assert_eq!(
        direct, via_link,
        "a direct --no-headers run must not be served the headered canonical .stats.csv"
    );
}

#[cfg(unix)]
#[test]
fn stats_symlink_failed_canonical_sync_publishes_no_unvouched_jsonl() {
    // REGRESSION (roborev 4986/4987): when syncing the stats cache beside the symlink target
    // fails part-way (here: a DIRECTORY sits where the canonical `.stats.csv` goes), the canonical
    // sidecar is already gone, so a JSONL published there would carry no provenance and be
    // accepted by later runs with different parsing options. `frequency` reaches this through
    // `get_stats_records`; the mismatched parsing option forces it to regenerate via the link.
    let wrk = Workdir::new("stats_symlink_failed_canonical_sync_publishes_no_unvouched_jsonl");
    std::fs::create_dir_all(wrk.path("sub")).unwrap();
    wrk.create_from_string("sub/target.csv", "h\n1\n1\n2\n");
    std::os::unix::fs::symlink(wrk.path("sub/target.csv"), wrk.path("link.csv")).unwrap();

    let mut cmd = wrk.command("stats");
    cmd.args(["--stats-jsonl", "--cache-threshold", "1", "sub/target.csv"]);
    wrk.assert_success(&mut cmd);
    assert!(wrk.path("sub/target.stats.csv.data.jsonl").exists());
    std::fs::remove_file(wrk.path("sub/target.stats.csv")).unwrap();
    std::fs::create_dir(wrk.path("sub/target.stats.csv")).unwrap();

    let mut cmd = wrk.command("frequency");
    cmd.args(["--no-headers", "link.csv"]);
    wrk.assert_success(&mut cmd);
    assert!(
        !wrk.path("sub/target.stats.csv.data.jsonl").exists(),
        "a failed sync must leave no canonical JSONL without its metadata sidecar"
    );
}

#[test]
fn stats_weighted_mean_vs_unweighted() {
    let wrk = Workdir::new("stats_weighted_mean_vs_unweighted");
    // Same values, but with different weights
    // Unweighted mean of [1, 2, 3] = 2.0
    // Weighted mean with weights [1, 1, 10] = (1*1 + 2*1 + 3*10) / 12 = 33/12 = 2.75
    wrk.create(
        "data.csv",
        vec![
            svec!["value", "weight"],
            svec!["1", "1"],
            svec!["2", "1"],
            svec!["3", "10"],
        ],
    );

    // Test unweighted
    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv");
    let got_unweighted: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let headers = &got_unweighted[0];
    let value_row = &got_unweighted[1];
    let mean_idx = headers.iter().position(|h| h == "mean").unwrap();
    let unweighted_mean: f64 = value_row[mean_idx].parse().unwrap();
    assert!((unweighted_mean - 2.0).abs() < 0.0001);

    // Test weighted
    let mut cmd = wrk.command("stats");
    cmd.arg("--weight").arg("weight").arg("data.csv");
    let got_weighted: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let value_row = &got_weighted[1];
    let weighted_mean: f64 = value_row[mean_idx].parse().unwrap();
    assert!(
        (weighted_mean - 2.75).abs() < 0.0001,
        "Expected weighted mean ~2.75, got {}",
        weighted_mean
    );
}

#[test]
fn stats_weighted_stddev() {
    let wrk = Workdir::new("stats_weighted_stddev");
    // Values: [1, 2, 3], Weights: [1, 1, 1] (should match unweighted)
    wrk.create(
        "data.csv",
        vec![
            svec!["value", "weight"],
            svec!["1", "1"],
            svec!["2", "1"],
            svec!["3", "1"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--weight").arg("weight").arg("data.csv");

    // Check command succeeds

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert!(!got.is_empty(), "Stats output should not be empty");
    assert!(got.len() > 1, "Should have at least one data row");

    let headers = &got[0];
    let value_row = &got[1];

    let stddev_idx = headers
        .iter()
        .position(|h| h == "stddev")
        .expect("Should have stddev column");
    let stddev_str = &value_row[stddev_idx];

    // Check if stddev is empty or NaN
    assert!(!stddev_str.is_empty(), "Stddev should not be empty");
    let stddev_val: f64 = stddev_str.parse().expect("Stddev should be a valid number");

    // With equal weights [1, 1, 1], weighted variance uses sample variance (n-1 denominator)
    // Variance = ((1-2)^2 + (2-2)^2 + (3-2)^2) / (3-1) = (1 + 0 + 1) / 2 = 1.0
    // Stddev = sqrt(1.0) = 1.0
    assert!(
        (stddev_val - 1.0).abs() < 0.01,
        "Expected stddev ~1.0 (sample variance with equal weights), got {}",
        stddev_val
    );
}

#[test]
fn stats_weighted_median() {
    let wrk = Workdir::new("stats_weighted_median");
    // Values: [1, 2, 3], Weights: [1, 2, 1]
    // Cumulative weights: [1, 3, 4], median at 50% = 2.0
    wrk.create(
        "data.csv",
        vec![
            svec!["value", "weight"],
            svec!["1", "1"],
            svec!["2", "2"],
            svec!["3", "1"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--weight")
        .arg("weight")
        .arg("--median")
        .arg("data.csv");

    // Check command succeeds

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert!(!got.is_empty(), "Stats output should not be empty");
    assert!(
        got.len() > 1,
        "Should have at least one data row, got {} rows",
        got.len()
    );

    let headers = &got[0];
    let value_row = &got[1];

    let median_idx = headers
        .iter()
        .position(|h| h == "median")
        .expect("Should have median column");
    let median_val: f64 = value_row[median_idx]
        .parse()
        .expect("Median should be a valid number");

    // Weighted median should be 2.0
    assert!(
        (median_val - 2.0).abs() < 0.0001,
        "Expected weighted median 2.0, got {}",
        median_val
    );
}

#[test]
fn stats_weighted_quartiles() {
    let wrk = Workdir::new("stats_weighted_quartiles");
    // Values: [1, 2, 3, 4, 5], Weights: [1, 1, 2, 1, 1]
    // Total weight = 6, Q1 at 25% = 1.5, Q2 (median) at 50% = 3.0, Q3 at 75% = 3.5
    wrk.create(
        "data.csv",
        vec![
            svec!["value", "weight"],
            svec!["1", "1"],
            svec!["2", "1"],
            svec!["3", "2"],
            svec!["4", "1"],
            svec!["5", "1"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--weight")
        .arg("weight")
        .arg("--quartiles")
        .arg("data.csv");

    // Check command succeeds

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert!(!got.is_empty(), "Stats output should not be empty");
    assert!(
        got.len() > 1,
        "Should have at least one data row, got {} rows",
        got.len()
    );

    let headers = &got[0];
    let value_row = &got[1];

    let q1_idx = headers
        .iter()
        .position(|h| h == "q1")
        .expect("Should have q1 column");
    let q2_idx = headers
        .iter()
        .position(|h| h == "q2_median")
        .expect("Should have q2_median column");
    let q3_idx = headers
        .iter()
        .position(|h| h == "q3")
        .expect("Should have q3 column");

    let q1: f64 = value_row[q1_idx]
        .parse()
        .expect("Q1 should be a valid number");
    let q2: f64 = value_row[q2_idx]
        .parse()
        .expect("Q2 should be a valid number");
    let q3: f64 = value_row[q3_idx]
        .parse()
        .expect("Q3 should be a valid number");

    // Q2 (median) should be 3.0
    assert!((q2 - 3.0).abs() < 0.1, "Expected Q2 ~3.0, got {}", q2);
    // Q1 and Q3 should be reasonable values
    assert!(
        q1 < q2 && q2 < q3,
        "Quartiles should be ordered: Q1={}, Q2={}, Q3={}",
        q1,
        q2,
        q3
    );
}

#[test]
fn stats_weighted_mad() {
    let wrk = Workdir::new("stats_weighted_mad");
    // Values: [1, 2, 3], Weights: [1, 2, 1]
    // Weighted median = 2.0
    // Absolute deviations: [|1-2|, |2-2|, |3-2|] = [1, 0, 1] with weights [1, 2, 1]
    // Weighted MAD = median of [1, 0, 1] with weights [1, 2, 1] = 0.0 (since 0 has weight 2)
    wrk.create(
        "data.csv",
        vec![
            svec!["value", "weight"],
            svec!["1", "1"],
            svec!["2", "2"],
            svec!["3", "1"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--weight")
        .arg("weight")
        .arg("--mad")
        .arg("data.csv");

    // Check command succeeds

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert!(!got.is_empty(), "Stats output should not be empty");
    assert!(
        got.len() > 1,
        "Should have at least one data row, got {} rows",
        got.len()
    );

    let headers = &got[0];
    let value_row = &got[1];

    let mad_idx = headers
        .iter()
        .position(|h| h == "mad")
        .expect("Should have mad column");
    let mad_val: f64 = value_row[mad_idx]
        .parse()
        .expect("MAD should be a valid number");

    // Weighted MAD should be 0.0 (median of absolute deviations [1, 0, 1] with weights [1, 2, 1])
    // Cumulative weights for deviations: [1, 3, 4], median at 50% = 2.0, which corresponds to 0
    assert!(
        (mad_val - 0.0).abs() < 0.0001,
        "Expected weighted MAD ~0.0, got {}",
        mad_val
    );
}

#[test]
fn stats_weighted_percentiles() {
    let wrk = Workdir::new("stats_weighted_percentiles");
    // Values: [1, 2, 3, 4, 5], Weights: [1, 1, 2, 1, 1]
    // Total weight = 6
    // 10th percentile: 0.1 * 6 = 0.6 -> value 1 (cumulative weight reaches 1 at value 1)
    // 50th percentile (median): 0.5 * 6 = 3.0 -> value 3 (cumulative weight reaches 4 at value 3)
    // 90th percentile: 0.9 * 6 = 5.4 -> value 5 (cumulative weight reaches 6 at value 5)
    wrk.create(
        "data.csv",
        vec![
            svec!["value", "weight"],
            svec!["1", "1"],
            svec!["2", "1"],
            svec!["3", "2"],
            svec!["4", "1"],
            svec!["5", "1"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--weight")
        .arg("weight")
        .arg("--percentiles")
        .arg("--percentile-list")
        .arg("10,50,90")
        .arg("data.csv");

    // Check command succeeds

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert!(!got.is_empty(), "Stats output should not be empty");
    assert!(
        got.len() > 1,
        "Should have at least one data row, got {} rows",
        got.len()
    );

    let headers = &got[0];
    let value_row = &got[1];

    let percentiles_idx = headers
        .iter()
        .position(|h| h == "percentiles")
        .expect("Should have percentiles column");
    let percentiles_str = &value_row[percentiles_idx];

    // Parse percentiles string (format: "10: 1.0|50: 3.0|90: 5.0")
    let percentile_parts: Vec<&str> = percentiles_str.split('|').collect();
    assert_eq!(
        percentile_parts.len(),
        3,
        "Should have 3 percentiles, got {}",
        percentile_parts.len()
    );

    // Extract values from "10: 1.0" format
    let p10_val: f64 = percentile_parts[0]
        .split(':')
        .nth(1)
        .expect("Should have value after colon")
        .trim()
        .parse()
        .expect("P10 should be a valid number");
    let p50_val: f64 = percentile_parts[1]
        .split(':')
        .nth(1)
        .expect("Should have value after colon")
        .trim()
        .parse()
        .expect("P50 should be a valid number");
    let p90_val: f64 = percentile_parts[2]
        .split(':')
        .nth(1)
        .expect("Should have value after colon")
        .trim()
        .parse()
        .expect("P90 should be a valid number");

    // Verify percentile values
    assert!(
        (p10_val - 1.0).abs() < 0.1,
        "Expected 10th percentile ~1.0, got {}",
        p10_val
    );
    assert!(
        (p50_val - 3.0).abs() < 0.1,
        "Expected 50th percentile (median) ~3.0, got {}",
        p50_val
    );
    assert!(
        (p90_val - 5.0).abs() < 0.1,
        "Expected 90th percentile ~5.0, got {}",
        p90_val
    );
    // Verify ordering
    assert!(
        p10_val <= p50_val && p50_val <= p90_val,
        "Percentiles should be ordered: P10={}, P50={}, P90={}",
        p10_val,
        p50_val,
        p90_val
    );
}

#[test]
fn stats_weighted_geometric_mean() {
    let wrk = Workdir::new("stats_weighted_geometric_mean");
    // Values: [2, 8, 32], Weights: [1, 1, 1]
    // Weighted geometric mean = exp((1*ln(2) + 1*ln(8) + 1*ln(32)) / 3)
    // = exp((ln(2) + ln(8) + ln(32)) / 3) = exp(ln(2*8*32) / 3) = exp(ln(512) / 3)
    // = exp(ln(512^(1/3))) = 512^(1/3) = 8.0
    // With equal weights, should match unweighted geometric mean
    wrk.create(
        "data.csv",
        vec![
            svec!["value", "weight"],
            svec!["2", "1"],
            svec!["8", "1"],
            svec!["32", "1"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--weight").arg("weight").arg("data.csv");

    // Check command succeeds

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert!(!got.is_empty(), "Stats output should not be empty");
    assert!(got.len() > 1, "Should have at least one data row");

    let headers = &got[0];
    let value_row = &got[1];

    let geom_mean_idx = headers
        .iter()
        .position(|h| h == "geometric_mean")
        .expect("Should have geometric_mean column");
    let geom_mean_str = &value_row[geom_mean_idx];

    // Check if geometric_mean is empty or NaN
    assert!(
        !geom_mean_str.is_empty(),
        "Geometric mean should not be empty"
    );
    let geom_mean_val: f64 = geom_mean_str
        .parse()
        .expect("Geometric mean should be a valid number");

    // Expected: (2 * 8 * 32)^(1/3) = 512^(1/3) ≈ 8.0
    assert!(
        (geom_mean_val - 8.0).abs() < 0.01,
        "Expected geometric mean ~8.0, got {}",
        geom_mean_val
    );
}

#[test]
fn stats_weighted_geometric_mean_unequal_weights() {
    let wrk = Workdir::new("stats_weighted_geometric_mean_unequal_weights");
    // Values: [2, 8], Weights: [1, 3]
    // Weighted geometric mean = exp((1*ln(2) + 3*ln(8)) / 4)
    // = exp((ln(2) + 3*ln(8)) / 4) = exp((ln(2) + ln(8^3)) / 4)
    // = exp(ln(2 * 512) / 4) = exp(ln(1024) / 4) = 1024^(1/4) ≈ 5.66
    wrk.create(
        "data.csv",
        vec![svec!["value", "weight"], svec!["2", "1"], svec!["8", "3"]],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--weight").arg("weight").arg("data.csv");

    // Check command succeeds

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert!(!got.is_empty(), "Stats output should not be empty");
    assert!(got.len() > 1, "Should have at least one data row");

    let headers = &got[0];
    let value_row = &got[1];

    let geom_mean_idx = headers
        .iter()
        .position(|h| h == "geometric_mean")
        .expect("Should have geometric_mean column");
    let geom_mean_str = &value_row[geom_mean_idx];

    assert!(
        !geom_mean_str.is_empty(),
        "Geometric mean should not be empty"
    );
    let geom_mean_val: f64 = geom_mean_str
        .parse()
        .expect("Geometric mean should be a valid number");

    // Expected: exp((ln(2) + 3*ln(8)) / 4) = exp(ln(2 * 512) / 4) = 1024^(1/4) ≈ 5.66
    let expected = (2.0_f64 * 8.0_f64.powi(3)).powf(1.0 / 4.0);
    assert!(
        (geom_mean_val - expected).abs() < 0.01,
        "Expected geometric mean ~{}, got {}",
        expected,
        geom_mean_val
    );
}

#[test]
fn stats_weighted_harmonic_mean() {
    let wrk = Workdir::new("stats_weighted_harmonic_mean");
    // Values: [2, 4, 8], Weights: [1, 1, 1]
    // Weighted harmonic mean = 3 / (1/2 + 1/4 + 1/8) = 3 / (4/8 + 2/8 + 1/8)
    // = 3 / (7/8) = 3 * 8/7 = 24/7 ≈ 3.4286
    // With equal weights, should match unweighted harmonic mean
    wrk.create(
        "data.csv",
        vec![
            svec!["value", "weight"],
            svec!["2", "1"],
            svec!["4", "1"],
            svec!["8", "1"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--weight").arg("weight").arg("data.csv");

    // Check command succeeds

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert!(!got.is_empty(), "Stats output should not be empty");
    assert!(got.len() > 1, "Should have at least one data row");

    let headers = &got[0];
    let value_row = &got[1];

    let harm_mean_idx = headers
        .iter()
        .position(|h| h == "harmonic_mean")
        .expect("Should have harmonic_mean column");
    let harm_mean_str = &value_row[harm_mean_idx];

    // Check if harmonic_mean is empty or NaN
    assert!(
        !harm_mean_str.is_empty(),
        "Harmonic mean should not be empty"
    );
    let harm_mean_val: f64 = harm_mean_str
        .parse()
        .expect("Harmonic mean should be a valid number");

    // Expected: 3 / (1/2 + 1/4 + 1/8) = 3 / (7/8) = 24/7 ≈ 3.4286
    let expected = 3.0 / (1.0 / 2.0 + 1.0 / 4.0 + 1.0 / 8.0);
    assert!(
        (harm_mean_val - expected).abs() < 0.01,
        "Expected harmonic mean ~{}, got {}",
        expected,
        harm_mean_val
    );
}

#[test]
fn stats_weighted_harmonic_mean_unequal_weights() {
    let wrk = Workdir::new("stats_weighted_harmonic_mean_unequal_weights");
    // Values: [2, 8], Weights: [1, 3]
    // Weighted harmonic mean = (1 + 3) / (1/2 + 3/8) = 4 / (4/8 + 3/8)
    // = 4 / (7/8) = 4 * 8/7 = 32/7 ≈ 4.5714
    wrk.create(
        "data.csv",
        vec![svec!["value", "weight"], svec!["2", "1"], svec!["8", "3"]],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--weight").arg("weight").arg("data.csv");

    // Check command succeeds

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert!(!got.is_empty(), "Stats output should not be empty");
    assert!(got.len() > 1, "Should have at least one data row");

    let headers = &got[0];
    let value_row = &got[1];

    let harm_mean_idx = headers
        .iter()
        .position(|h| h == "harmonic_mean")
        .expect("Should have harmonic_mean column");
    let harm_mean_str = &value_row[harm_mean_idx];

    assert!(
        !harm_mean_str.is_empty(),
        "Harmonic mean should not be empty"
    );
    let harm_mean_val: f64 = harm_mean_str
        .parse()
        .expect("Harmonic mean should be a valid number");

    // Expected: (1 + 3) / (1/2 + 3/8) = 4 / (7/8) = 32/7 ≈ 4.5714
    let expected = (1.0 + 3.0) / (1.0 / 2.0 + 3.0 / 8.0);
    assert!(
        (harm_mean_val - expected).abs() < 0.01,
        "Expected harmonic mean ~{}, got {}",
        expected,
        harm_mean_val
    );
}

#[test]
fn stats_weighted_geometric_mean_zero_or_negative() {
    let wrk = Workdir::new("stats_weighted_geometric_mean_zero_or_negative");
    // Geometric mean requires positive values
    // Test with zero and negative values - should handle gracefully
    wrk.create(
        "data.csv",
        vec![
            svec!["value", "weight"],
            svec!["-1", "1"],
            svec!["0", "1"],
            svec!["2", "1"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--weight").arg("weight").arg("data.csv");

    // Check command succeeds

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert!(!got.is_empty(), "Stats output should not be empty");
    assert!(got.len() > 1, "Should have at least one data row");

    let headers = &got[0];
    let value_row = &got[1];

    let geom_mean_idx = headers
        .iter()
        .position(|h| h == "geometric_mean")
        .expect("Should have geometric_mean column");
    let geom_mean_str = &value_row[geom_mean_idx];

    // Geometric mean should only consider positive values (2)
    // So it should be exp(ln(2) / 1) = 2.0
    // But if negative/zero values cause issues, it might be NaN or empty
    if !geom_mean_str.is_empty() && geom_mean_str != "NaN" {
        let geom_mean_val: f64 = geom_mean_str.parse().unwrap_or(f64::NAN);
        // Should only consider positive value (2), so result should be 2.0
        assert!(
            (geom_mean_val - 2.0).abs() < 0.01 || geom_mean_val.is_nan(),
            "Geometric mean should be ~2.0 (only positive values) or NaN, got {}",
            geom_mean_val
        );
    }
}

#[test]
fn stats_weighted_harmonic_mean_zero() {
    let wrk = Workdir::new("stats_weighted_harmonic_mean_zero");
    // Harmonic mean requires non-zero values
    // Test with zero values - should handle gracefully
    wrk.create(
        "data.csv",
        vec![
            svec!["value", "weight"],
            svec!["0", "1"],
            svec!["2", "1"],
            svec!["4", "1"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--weight").arg("weight").arg("data.csv");

    // Check command succeeds

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert!(!got.is_empty(), "Stats output should not be empty");
    assert!(got.len() > 1, "Should have at least one data row");

    let headers = &got[0];
    let value_row = &got[1];

    let harm_mean_idx = headers
        .iter()
        .position(|h| h == "harmonic_mean")
        .expect("Should have harmonic_mean column");
    let harm_mean_str = &value_row[harm_mean_idx];

    // Harmonic mean should only consider non-zero values (2, 4)
    // So it should be 2 / (1/2 + 1/4) = 2 / (3/4) = 8/3 ≈ 2.667
    // But if zero values cause issues, it might be NaN or empty
    if !harm_mean_str.is_empty() && harm_mean_str != "NaN" {
        let harm_mean_val: f64 = harm_mean_str.parse().unwrap_or(f64::NAN);
        let expected = 2.0 / (1.0 / 2.0 + 1.0 / 4.0);
        assert!(
            (harm_mean_val - expected).abs() < 0.01 || harm_mean_val.is_nan(),
            "Harmonic mean should be ~{} (only non-zero values) or NaN, got {}",
            expected,
            harm_mean_val
        );
    }
}

#[test]
fn stats_weighted_modes() {
    let wrk = Workdir::new("stats_weighted_modes");
    // Values: ["a", "b", "a", "c", "b"], Weights: [1, 2, 3, 1, 1]
    // Weighted frequencies:
    //   "a": 1 + 3 = 4 (max weight - mode)
    //   "b": 2 + 1 = 3
    //   "c": 1 (min weight - antimode)
    // Mode should be "a" with weight 4
    // Antimode should be "c" with weight 1
    wrk.create(
        "data.csv",
        vec![
            svec!["value", "weight"],
            svec!["a", "1"],
            svec!["b", "2"],
            svec!["a", "3"],
            svec!["c", "1"],
            svec!["b", "1"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--weight")
        .arg("weight")
        .arg("--mode")
        .arg("data.csv");

    // Check command succeeds

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert!(!got.is_empty(), "Stats output should not be empty");
    assert!(
        got.len() > 1,
        "Should have at least one data row, got {} rows",
        got.len()
    );

    let headers = &got[0];
    let value_row = &got[1];

    let mode_idx = headers
        .iter()
        .position(|h| h == "mode")
        .expect("Should have mode column");
    let mode_count_idx = headers
        .iter()
        .position(|h| h == "mode_count")
        .expect("Should have mode_count column");
    let mode_occurrences_idx = headers
        .iter()
        .position(|h| h == "mode_occurrences")
        .expect("Should have mode_occurrences column");
    let antimode_idx = headers
        .iter()
        .position(|h| h == "antimode")
        .expect("Should have antimode column");
    let antimode_count_idx = headers
        .iter()
        .position(|h| h == "antimode_count")
        .expect("Should have antimode_count column");
    let antimode_occurrences_idx = headers
        .iter()
        .position(|h| h == "antimode_occurrences")
        .expect("Should have antimode_occurrences column");

    let mode_str = &value_row[mode_idx];
    let mode_count: usize = value_row[mode_count_idx]
        .parse()
        .expect("mode_count should be a valid number");
    let mode_occurrences: u32 = value_row[mode_occurrences_idx]
        .parse()
        .expect("mode_occurrences should be a valid number");
    let antimode_str = &value_row[antimode_idx];
    let antimode_count: usize = value_row[antimode_count_idx]
        .parse()
        .expect("antimode_count should be a valid number");
    let antimode_occurrences: u32 = value_row[antimode_occurrences_idx]
        .parse()
        .expect("antimode_occurrences should be a valid number");

    // Mode should be "a" with weight 4
    assert_eq!(mode_str, "a", "Expected mode 'a', got '{}'", mode_str);
    assert_eq!(mode_count, 1, "Expected mode_count 1, got {}", mode_count);
    assert_eq!(
        mode_occurrences, 4,
        "Expected mode_occurrences 4 (weight), got {}",
        mode_occurrences
    );

    // Antimode should be "c" with weight 1
    assert_eq!(
        antimode_str, "c",
        "Expected antimode 'c', got '{}'",
        antimode_str
    );
    assert_eq!(
        antimode_count, 1,
        "Expected antimode_count 1, got {}",
        antimode_count
    );
    assert_eq!(
        antimode_occurrences, 1,
        "Expected antimode_occurrences 1 (weight), got {}",
        antimode_occurrences
    );
}

#[test]
fn stats_weighted_modes_multiple() {
    let wrk = Workdir::new("stats_weighted_modes_multiple");
    // Values: ["x", "y", "x", "z", "y"], Weights: [2, 3, 2, 1, 3]
    // Weighted frequencies:
    //   "x": 2 + 2 = 4 (tied for max weight - mode)
    //   "y": 3 + 3 = 6 (max weight - mode)
    //   "z": 1 (min weight - antimode)
    // Modes should be ["x", "y"] or ["y", "x"] with weight 6 (or 4)
    // Antimode should be "z" with weight 1
    wrk.create(
        "data.csv",
        vec![
            svec!["value", "weight"],
            svec!["x", "2"],
            svec!["y", "3"],
            svec!["x", "2"],
            svec!["z", "1"],
            svec!["y", "3"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--weight")
        .arg("weight")
        .arg("--mode")
        .arg("data.csv");

    // Check command succeeds

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert!(!got.is_empty(), "Stats output should not be empty");
    assert!(
        got.len() > 1,
        "Should have at least one data row, got {} rows",
        got.len()
    );

    let headers = &got[0];
    let value_row = &got[1];

    let mode_idx = headers
        .iter()
        .position(|h| h == "mode")
        .expect("Should have mode column");
    let mode_count_idx = headers
        .iter()
        .position(|h| h == "mode_count")
        .expect("Should have mode_count column");
    let antimode_idx = headers
        .iter()
        .position(|h| h == "antimode")
        .expect("Should have antimode column");

    let mode_str = &value_row[mode_idx];
    let mode_count: usize = value_row[mode_count_idx]
        .parse()
        .expect("mode_count should be a valid number");
    let antimode_str = &value_row[antimode_idx];

    // Mode should be "y" (or "x" and "y" if both have max weight)
    // Since "y" has weight 6 and "x" has weight 4, "y" should be the mode
    // But if there's a tie, both could be modes
    assert!(
        mode_str.contains("y"),
        "Expected mode to contain 'y', got '{}'",
        mode_str
    );
    // Mode count should be at least 1
    assert!(
        mode_count >= 1,
        "Expected mode_count >= 1, got {}",
        mode_count
    );

    // Antimode should be "z"
    assert_eq!(
        antimode_str, "z",
        "Expected antimode 'z', got '{}'",
        antimode_str
    );
}

#[test]
fn stats_weighted_modes_cardinality() {
    let wrk = Workdir::new("stats_weighted_modes_cardinality");
    // Test that cardinality works with weighted modes
    // Values: ["a", "b", "c"], Weights: [1, 2, 3]
    // Cardinality should be 3 (3 unique values)
    wrk.create(
        "data.csv",
        vec![
            svec!["value", "weight"],
            svec!["a", "1"],
            svec!["b", "2"],
            svec!["c", "3"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--weight")
        .arg("weight")
        .arg("--cardinality")
        .arg("--mode")
        .arg("data.csv");

    // Check command succeeds

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert!(!got.is_empty(), "Stats output should not be empty");
    assert!(
        got.len() > 1,
        "Should have at least one data row, got {} rows",
        got.len()
    );

    let headers = &got[0];
    let value_row = &got[1];

    let cardinality_idx = headers
        .iter()
        .position(|h| h == "cardinality")
        .expect("Should have cardinality column");
    let cardinality: u64 = value_row[cardinality_idx]
        .parse()
        .expect("cardinality should be a valid number");

    // Cardinality should be 3 (3 unique values)
    assert_eq!(
        cardinality, 3,
        "Expected cardinality 3, got {}",
        cardinality
    );
}

#[test]
fn stats_weighted_missing_weight_column() {
    let wrk = Workdir::new("stats_weighted_missing_weight_column");
    wrk.create("data.csv", vec![svec!["value"], svec!["1"], svec!["2"]]);

    let mut cmd = wrk.command("stats");
    cmd.arg("--weight").arg("nonexistent").arg("data.csv");

    let output = cmd.output().unwrap();
    assert!(
        !output.status.success(),
        "Should fail when weight column doesn't exist"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("not found"),
        "Error should mention column not found"
    );
}

#[test]
fn stats_weighted_invalid_weights_default_to_one() {
    let wrk = Workdir::new("stats_weighted_invalid_weights_default_to_one");
    // Invalid/empty weights default to 1.0, but valid weights are used with their actual values.
    // With weights [1.0 (defaulted from "invalid"), 2 (valid), 1.0 (defaulted from "")],
    // weighted mean = (1*1.0 + 2*2 + 3*1.0) / (1.0 + 2 + 1.0) = 8/4 = 2.0
    wrk.create(
        "data.csv",
        vec![
            svec!["value", "weight"],
            svec!["1", "invalid"],
            svec!["2", "2"],
            svec!["3", ""], // empty weight
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--weight").arg("weight").arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let headers = &got[0];
    let value_row = &got[1];

    let mean_idx = headers.iter().position(|h| h == "mean").unwrap();
    let mean_val: f64 = value_row[mean_idx].parse().unwrap();

    assert!(
        (mean_val - 2.0).abs() < 0.01,
        "Expected mean ~2.0 with weights [1.0, 2, 1.0], got {}",
        mean_val
    );
}

#[test]
fn stats_weighted_excludes_weight_column() {
    let wrk = Workdir::new("stats_weighted_excludes_weight_column");
    wrk.create(
        "data.csv",
        vec![svec!["value", "weight"], svec!["1", "1"], svec!["2", "2"]],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--weight").arg("weight").arg("data.csv");

    // Check command succeeds

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert!(!got.is_empty(), "Stats output should not be empty");
    assert!(got.len() > 1, "Should have at least one data row");

    let headers = &got[0];

    // Weight column should not appear in stats output headers (which are stat column names)
    assert!(
        !headers.contains(&"weight".to_string()),
        "Weight column should be excluded from stats"
    );

    // Check the "field" column in data rows to ensure "value" is present and "weight" is not
    let field_idx = headers
        .iter()
        .position(|h| h == "field")
        .expect("Should have 'field' column");
    let mut found_value = false;
    for row in got.iter().skip(1) {
        if let Some(field_val) = row.get(field_idx) {
            assert_ne!(
                field_val, "weight",
                "Weight column should not appear in stats"
            );
            if field_val == "value" {
                found_value = true;
            }
        }
    }
    assert!(found_value, "Value column should be in stats");
}

#[test]
fn stats_weighted_parallel_processing() {
    let wrk = Workdir::new("stats_weighted_parallel_processing");

    // Create a larger dataset to test parallel processing
    let mut data = vec![svec!["value", "weight"]];
    for i in 1..=100 {
        data.push(vec![format!("{}", i), format!("{}", i % 10 + 1)]);
    }
    wrk.create("data.csv", data);

    // Create index to enable parallel processing
    let mut cmd = wrk.command("index");
    cmd.arg("data.csv");
    wrk.assert_success(&mut cmd);

    // Run weighted stats with parallel processing
    let mut cmd = wrk.command("stats");
    cmd.arg("--weight")
        .arg("weight")
        .arg("--everything")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());

    let headers = &got[0];
    let value_row = &got[1];

    // Verify weighted statistics are computed
    let mean_idx = headers.iter().position(|h| h == "mean").unwrap();
    let mean_val: f64 = value_row[mean_idx].parse().unwrap();
    assert!(mean_val > 0.0 && mean_val < 100.0);
}

#[test]
fn stats_weighted_cache_filename() {
    let wrk = Workdir::new("stats_weighted_cache_filename");
    wrk.create(
        "data.csv",
        vec![svec!["value", "weight"], svec!["1", "1"], svec!["2", "2"]],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--weight").arg("weight").arg("data.csv");
    wrk.assert_success(&mut cmd);

    // Check that weighted cache file is created
    assert!(
        wrk.path("data.stats.weighted.csv").exists(),
        "Weighted stats cache file should exist"
    );
    assert!(
        !wrk.path("data.stats.csv").exists(),
        "Unweighted stats cache file should not exist when using --weight"
    );
}

#[test]
fn stats_weighted_vs_unweighted_cache_separation() {
    let wrk = Workdir::new("stats_weighted_vs_unweighted_cache_separation");
    wrk.create(
        "data.csv",
        vec![
            svec!["value", "weight"],
            svec!["1", "1"],
            svec!["2", "2"],
            svec!["3", "3"],
        ],
    );

    // Run unweighted stats
    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv");
    wrk.assert_success(&mut cmd);
    assert!(wrk.path("data.stats.csv").exists());

    // Run weighted stats
    let mut cmd = wrk.command("stats");
    cmd.arg("--weight").arg("weight").arg("data.csv");
    wrk.assert_success(&mut cmd);
    assert!(wrk.path("data.stats.weighted.csv").exists());

    // Both cache files should exist
    assert!(wrk.path("data.stats.csv").exists());
    assert!(wrk.path("data.stats.weighted.csv").exists());
}

#[test]
fn stats_weighted_all_zero_weights() {
    let wrk = Workdir::new("stats_weighted_all_zero_weights");
    // All weights are zero - should handle gracefully
    wrk.create(
        "data.csv",
        vec![
            svec!["value", "weight"],
            svec!["1", "0"],
            svec!["2", "0"],
            svec!["3", "0"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--weight").arg("weight").arg("data.csv");

    // Command should succeed even with all zero weights

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert!(!got.is_empty(), "Stats output should not be empty");
    assert!(
        got.len() > 1,
        "Should have at least one data row, got {} rows",
        got.len()
    );

    let headers = &got[0];
    let value_row = &got[1];

    // With all zero weights, mean/stddev should be empty or zero
    let mean_idx = headers.iter().position(|h| h == "mean");
    if let Some(idx) = mean_idx {
        let mean_str = &value_row[idx];
        // Mean should be empty or zero when all weights are zero
        assert!(
            mean_str.is_empty() || mean_str == "0",
            "Mean should be empty or zero with all zero weights, got '{}'",
            mean_str
        );
    }
}

#[test]
fn stats_weighted_negative_weights() {
    let wrk = Workdir::new("stats_weighted_negative_weights");
    // Negative weights should be ignored
    wrk.create(
        "data.csv",
        vec![
            svec!["value", "weight"],
            svec!["1", "-1"], // negative weight - should be ignored
            svec!["2", "2"],  // positive weight - should be used
            svec!["3", "-5"], // negative weight - should be ignored
            svec!["4", "1"],  // positive weight - should be used
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--weight").arg("weight").arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let headers = &got[0];
    let value_row = &got[1];

    let mean_idx = headers.iter().position(|h| h == "mean").unwrap();
    let mean_val: f64 = value_row[mean_idx].parse().unwrap();

    // Only values 2 and 4 should contribute (weights 2 and 1)
    // Weighted mean = (2*2 + 4*1) / (2+1) = 8/3 ≈ 2.67
    assert!(
        (mean_val - 2.67).abs() < 0.1,
        "Expected weighted mean ~2.67 (only positive weights), got {}",
        mean_val
    );
}

#[test]
fn stats_weighted_mixed_zero_and_nonzero_weights() {
    let wrk = Workdir::new("stats_weighted_mixed_zero_and_nonzero_weights");
    // Mix of zero and non-zero weights - only non-zero should contribute
    wrk.create(
        "data.csv",
        vec![
            svec!["value", "weight"],
            svec!["10", "0"], // zero weight - should be ignored
            svec!["20", "2"], // non-zero weight - should be used
            svec!["30", "0"], // zero weight - should be ignored
            svec!["40", "3"], // non-zero weight - should be used
            svec!["50", "0"], // zero weight - should be ignored
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--weight").arg("weight").arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let headers = &got[0];
    let value_row = &got[1];

    let mean_idx = headers.iter().position(|h| h == "mean").unwrap();
    let mean_val: f64 = value_row[mean_idx].parse().unwrap();

    // Only values 20 and 40 should contribute (weights 2 and 3)
    // Weighted mean = (20*2 + 40*3) / (2+3) = 160/5 = 32.0
    assert!(
        (mean_val - 32.0).abs() < 0.1,
        "Expected weighted mean ~32.0 (only non-zero weights), got {}",
        mean_val
    );
}

#[test]
fn stats_weighted_nan_weights() {
    let wrk = Workdir::new("stats_weighted_nan_weights");
    // NaN weights should be handled (likely defaulted to 1.0 or ignored)
    // Note: CSV parsing might convert "NaN" to a string, so we test with invalid numeric strings
    wrk.create(
        "data.csv",
        vec![
            svec!["value", "weight"],
            svec!["1", "invalid"],    // invalid weight - should default to 1.0
            svec!["2", "2"],          // valid weight
            svec!["3", "notanumber"], // invalid weight - should default to 1.0
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--weight").arg("weight").arg("data.csv");

    // Command should succeed

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert!(!got.is_empty(), "Stats output should not be empty");

    let headers = &got[0];
    let value_row = &got[1];

    let mean_idx = headers.iter().position(|h| h == "mean").unwrap();
    let mean_val: f64 = value_row[mean_idx].parse().unwrap();

    // Invalid weights default to 1.0, so weights are effectively [1, 2, 1]
    // Weighted mean = (1*1 + 2*2 + 3*1) / (1+2+1) = 8/4 = 2.0
    assert!(
        (mean_val - 2.0).abs() < 0.1,
        "Expected weighted mean ~2.0 (invalid weights default to 1.0), got {}",
        mean_val
    );
}

#[test]
fn stats_weighted_infinity_weights() {
    let wrk = Workdir::new("stats_weighted_infinity_weights");
    // Very large weights that might cause overflow
    // Using scientific notation for very large numbers
    wrk.create(
        "data.csv",
        vec![
            svec!["value", "weight"],
            svec!["1", "1e100"], // very large weight
            svec!["2", "1e100"], // very large weight
            svec!["3", "1"],     // normal weight
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--weight").arg("weight").arg("data.csv");

    // Command should succeed without overflow

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert!(!got.is_empty(), "Stats output should not be empty");

    let headers = &got[0];
    let value_row = &got[1];

    let mean_idx = headers.iter().position(|h| h == "mean").unwrap();
    let mean_str = &value_row[mean_idx];

    // With very large weights, the mean should be dominated by values 1 and 2
    // Weighted mean ≈ (1*1e100 + 2*1e100 + 3*1) / (1e100 + 1e100 + 1) ≈ 1.5
    // But due to floating point precision, it might be exactly 1.5 or close to it
    if !mean_str.is_empty() {
        let mean_val: f64 = mean_str.parse().unwrap();
        assert!(
            (1.0..=2.0).contains(&mean_val),
            "Mean should be between 1.0 and 2.0 with very large weights, got {}",
            mean_val
        );
    }
}

#[test]
fn stats_weighted_zero_weights_with_modes() {
    let wrk = Workdir::new("stats_weighted_zero_weights_with_modes");
    // Test modes/antimodes with zero weights
    wrk.create(
        "data.csv",
        vec![
            svec!["value", "weight"],
            svec!["a", "0"], // zero weight
            svec!["b", "2"], // non-zero weight
            svec!["a", "0"], // zero weight
            svec!["c", "1"], // non-zero weight
            svec!["b", "0"], // zero weight
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--weight")
        .arg("weight")
        .arg("--mode")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let headers = &got[0];
    let value_row = &got[1];

    let mode_idx = headers.iter().position(|h| h == "mode").unwrap();
    let mode_str = &value_row[mode_idx];

    // Only "b" (weight 2) and "c" (weight 1) should contribute
    // Mode should be "b" with weight 2
    assert_eq!(
        mode_str, "b",
        "Expected mode 'b' (weight 2), got '{}'",
        mode_str
    );
}

#[test]
fn stats_weighted_negative_weights_with_quartiles() {
    let wrk = Workdir::new("stats_weighted_negative_weights_with_quartiles");
    // Test quartiles with negative weights (should be ignored)
    wrk.create(
        "data.csv",
        vec![
            svec!["value", "weight"],
            svec!["1", "-1"], // negative weight - ignored
            svec!["2", "2"],  // positive weight
            svec!["3", "-5"], // negative weight - ignored
            svec!["4", "3"],  // positive weight
            svec!["5", "1"],  // positive weight
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--weight")
        .arg("weight")
        .arg("--quartiles")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let headers = &got[0];
    let value_row = &got[1];

    let q2_idx = headers.iter().position(|h| h == "q2_median").unwrap();
    let q2_str = &value_row[q2_idx];

    // Quartiles should be computed (negative weights are now filtered out)
    assert!(
        !q2_str.is_empty(),
        "Q2 median should not be empty when valid weights exist"
    );

    let q2_val: f64 = q2_str.parse().expect("Q2 should be a valid number");

    // Only values 2, 4, 5 should contribute (weights 2, 3, 1)
    // Total weight = 6, median at 50% = 3.0
    // Cumulative: 2 (weight 2) = 2, 4 (weight 3) = 5, 5 (weight 1) = 6
    // Median should be 4 (reaches/exceeds 3.0 at value 4)
    assert!(
        (q2_val - 4.0).abs() < 0.1,
        "Expected weighted median ~4.0 (negative weights ignored), got {}",
        q2_val
    );
}

#[test]
fn stats_weighted_mixed_edge_cases() {
    let wrk = Workdir::new("stats_weighted_mixed_edge_cases");
    // Test combination of edge cases: zero, negative, invalid, and valid weights
    wrk.create(
        "data.csv",
        vec![
            svec!["value", "weight"],
            svec!["10", "0"],       // zero weight - ignored
            svec!["20", "-2"],      // negative weight - ignored
            svec!["30", "invalid"], // invalid weight - defaults to 1.0
            svec!["40", "3"],       // valid positive weight
            svec!["50", ""],        // empty weight - defaults to 1.0
            svec!["60", "2"],       // valid positive weight
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--weight")
        .arg("weight")
        .arg("--mad")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert!(!got.is_empty(), "Stats output should not be empty");

    let headers = &got[0];
    let value_row = &got[1];

    let mean_idx = headers.iter().position(|h| h == "mean").unwrap();
    let mean_val: f64 = value_row[mean_idx].parse().unwrap();

    // Only values 30, 40, 50, 60 should contribute (weights 1, 3, 1, 2)
    // Weighted mean = (30*1 + 40*3 + 50*1 + 60*2) / (1+3+1+2) = 320/7 ≈ 45.71
    assert!(
        (mean_val - 45.71).abs() < 0.5,
        "Expected weighted mean ~45.71 (mixed edge cases), got {}",
        mean_val
    );
}

#[test]
fn stats_json_file_level_metadata() {
    use std::path::Path;

    use serde_json::Value;

    let wrk = Workdir::new("stats_json_file_level_metadata");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Run stats to populate the cache fields
    let mut dataset_stats_cmd = wrk.command("stats");
    dataset_stats_cmd
        .args(["--cache-threshold", "1"])
        .arg(&test_file);

    wrk.run(&mut dataset_stats_cmd);

    // Read the JSON metadata file
    let json_path = wrk.path("boston311-100.stats.csv.json");
    assert!(Path::new(&json_path).exists(), "JSON file should exist");

    let json_content = std::fs::read_to_string(&json_path).unwrap();
    let json: Value = serde_json::from_str(&json_content).unwrap();

    // Verify field_count is a positive integer (boston311-100.csv has 29 columns)
    let field_count = json.get("field_count").expect("field_count should exist");
    assert!(field_count.is_u64(), "field_count should be a number");
    assert_eq!(
        field_count.as_u64().unwrap(),
        29,
        "field_count should be 29"
    );

    // Verify filesize_bytes is a positive integer
    let filesize_bytes = json
        .get("filesize_bytes")
        .expect("filesize_bytes should exist");
    assert!(filesize_bytes.is_u64(), "filesize_bytes should be a number");
    assert!(
        filesize_bytes.as_u64().unwrap() > 0,
        "filesize_bytes should be positive"
    );

    // Verify hash object exists and has BLAKE3 key
    let hash = json.get("hash").expect("hash should exist");
    assert!(hash.is_object(), "hash should be an object");
    let blake3 = hash.get("BLAKE3").expect("hash.BLAKE3 should exist");
    assert!(blake3.is_string(), "hash.BLAKE3 should be a string");
    let blake3_str = blake3.as_str().unwrap();
    assert!(!blake3_str.is_empty(), "hash.BLAKE3 should not be empty");
    assert_eq!(
        blake3_str.len(),
        64,
        "BLAKE3 hash should be 64 hex characters"
    );
}

#[test]
fn stats_json_arg_input_format() {
    use std::path::Path;

    use serde_json::Value;

    let wrk = Workdir::new("stats_json_arg_input_format");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.args(["--cache-threshold", "1"]).arg(&test_file);

    wrk.run(&mut stats_cmd);

    let json_path = wrk.path("boston311-100.stats.csv.json");
    assert!(Path::new(&json_path).exists(), "JSON file should exist");

    let json_content = std::fs::read_to_string(&json_path).unwrap();
    let json: Value = serde_json::from_str(&json_content).unwrap();

    // Verify arg_input doesn't contain "Some(" wrapper
    let arg_input = json.get("arg_input").expect("arg_input should exist");
    assert!(arg_input.is_string(), "arg_input should be a string");
    let arg_input_str = arg_input.as_str().unwrap();
    assert!(
        !arg_input_str.contains("Some("),
        "arg_input should not contain 'Some('"
    );
    assert!(
        arg_input_str.ends_with("boston311-100.csv"),
        "arg_input should be a plain path"
    );

    // Verify flag_delimiter doesn't contain "None"
    let flag_delimiter = json
        .get("flag_delimiter")
        .expect("flag_delimiter should exist");
    assert!(
        flag_delimiter.is_string(),
        "flag_delimiter should be a string"
    );
    let flag_delimiter_str = flag_delimiter.as_str().unwrap();
    assert!(
        !flag_delimiter_str.contains("None"),
        "flag_delimiter should not contain 'None'"
    );
}

#[test]
fn stats_json_backward_compat() {
    use std::path::Path;

    use serde_json::Value;

    let wrk = Workdir::new("stats_json_backward_compat");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // First, create a cache file
    let mut cmd = wrk.command("stats");
    cmd.args(["--cache-threshold", "1"]).arg(&test_file);
    wrk.run(&mut cmd);

    let json_path = wrk.path("boston311-100.stats.csv.json");
    assert!(Path::new(&json_path).exists(), "JSON file should exist");

    // Read and modify the JSON to simulate an older cache file without new fields
    let json_content = std::fs::read_to_string(&json_path).unwrap();
    let mut json: Value = serde_json::from_str(&json_content).unwrap();

    // Remove the new fields to simulate an older cache file
    if let Value::Object(ref mut map) = json {
        map.remove("field_count");
        map.remove("filesize_bytes");
        map.remove("hash");
        // Change qsv_version to force cache invalidation and recomputation
        map.insert(
            "qsv_version".to_string(),
            Value::String("0.0.0".to_string()),
        );
    }

    // Write back the modified JSON
    std::fs::write(&json_path, serde_json::to_string_pretty(&json).unwrap()).unwrap();

    // Run stats again - the cache comparison will fail due to qsv_version mismatch,
    // triggering recomputation. This tests that older cache files without the new fields
    // don't cause crashes during the comparison logic.
    let mut recompute_stats_cmd = wrk.command("stats");
    recompute_stats_cmd
        .args(["--cache-threshold", "1"])
        .arg(&test_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut recompute_stats_cmd);
    assert!(!got.is_empty(), "Stats should produce output");

    // Verify the JSON file now has the new fields again
    let json_content = std::fs::read_to_string(&json_path).unwrap();
    let json: Value = serde_json::from_str(&json_content).unwrap();
    assert!(
        json.get("field_count").is_some(),
        "field_count should exist after recomputation"
    );
    assert!(
        json.get("filesize_bytes").is_some(),
        "filesize_bytes should exist after recomputation"
    );
    assert!(
        json.get("hash").is_some(),
        "hash should exist after recomputation"
    );
}

#[test]
fn stats_jsonl_tsv_delimiter() {
    use std::path::Path;

    let wrk = Workdir::new("stats_jsonl_tsv_delimiter");
    wrk.create(
        "data.csv",
        vec![
            svec!["name", "value"],
            svec!["a", "1"],
            svec!["b", "2"],
            svec!["c", "3"],
        ],
    );

    let output_tsv = wrk.path("output.tsv");
    let mut cmd = wrk.command("stats");
    cmd.arg("--stats-jsonl")
        .args(["--output", output_tsv.to_str().unwrap()])
        .arg("data.csv");

    wrk.assert_success(&mut cmd);

    // verify the TSV output file was created and is tab-delimited
    assert!(output_tsv.exists(), "TSV output file should exist");
    let tsv_content = std::fs::read_to_string(&output_tsv).unwrap();
    let first_line = tsv_content.lines().next().unwrap();
    assert!(
        first_line.contains('\t'),
        "TSV output should be tab-delimited, got: {first_line}"
    );

    // verify the stats data jsonl file was created
    // the jsonl file is based on the input filestem: data.stats.csv.data.jsonl
    let jsonl_path = wrk.path("data.stats.csv.data.jsonl");
    assert!(
        Path::new(&jsonl_path).exists(),
        "stats data jsonl file should exist at {jsonl_path:?} - naming convention may have changed",
    );

    // verify the jsonl file contains valid JSON lines
    let jsonl_content = std::fs::read_to_string(&jsonl_path).unwrap();
    assert!(
        !jsonl_content.is_empty(),
        "stats data jsonl file should not be empty"
    );
    for line in jsonl_content.lines() {
        assert!(
            serde_json::from_str::<serde_json::Value>(line).is_ok(),
            "each line in jsonl should be valid JSON: {line}"
        );
    }
}

// --- --jsonl / --pretty-json stdout output mode tests --------------------------------

fn jsonl_fixture() -> Vec<Vec<String>> {
    vec![
        svec!["id", "name", "score"],
        svec!["1", "Al", "10.5"],
        svec!["2", "Bo", "20.0"],
        svec!["3", "Cy", ""],
    ]
}

#[test]
fn stats_jsonl_stdout() {
    let wrk = Workdir::new("stats_jsonl_stdout");
    wrk.create("data.csv", jsonl_fixture());

    let mut cmd = wrk.command("stats");
    cmd.arg("--cache-threshold")
        .arg("0")
        .arg("--jsonl")
        .arg("data.csv");
    let got: String = wrk.stdout(&mut cmd);

    // one NDJSON object per column, each a valid JSON object with the metadata fields
    let lines: Vec<&str> = got.lines().collect();
    assert_eq!(lines.len(), 3, "expected one JSON object per column");
    let fields: Vec<String> = lines
        .iter()
        .map(|line| {
            let v: serde_json::Value = serde_json::from_str(line)
                .unwrap_or_else(|_| panic!("each line should be valid JSON: {line}"));
            v.get("field")
                .and_then(serde_json::Value::as_str)
                .unwrap()
                .to_string()
        })
        .collect();
    assert_eq!(fields, vec!["id", "name", "score"]);

    // metadata fields the CSV->tojsonl pipe would lose are present
    let first: serde_json::Value = serde_json::from_str(lines[0]).unwrap();
    assert_eq!(first.get("type").unwrap().as_str().unwrap(), "Integer");
    let name_obj: serde_json::Value = serde_json::from_str(lines[1]).unwrap();
    assert_eq!(name_obj.get("is_ascii").unwrap().as_bool().unwrap(), true);
}

#[test]
fn stats_pretty_json_stdout() {
    let wrk = Workdir::new("stats_pretty_json_stdout");
    wrk.create("data.csv", jsonl_fixture());

    let mut cmd = wrk.command("stats");
    cmd.arg("--cache-threshold")
        .arg("0")
        .arg("--pretty-json")
        .arg("data.csv");
    let got: String = wrk.stdout(&mut cmd);

    // a single pretty-printed JSON array of per-column objects
    let arr: serde_json::Value = serde_json::from_str(&got).unwrap();
    let arr = arr.as_array().expect("output should be a JSON array");
    assert_eq!(arr.len(), 3);
    let fields: Vec<&str> = arr
        .iter()
        .map(|v| v.get("field").unwrap().as_str().unwrap())
        .collect();
    assert_eq!(fields, vec!["id", "name", "score"]);
    // "pretty" => the raw text is multi-line
    assert!(got.lines().count() > 3, "pretty-json should be multi-line");
}

#[test]
fn stats_json_empty_column_name_keeps_field_key() {
    // issue #4410: an empty column name means an empty `field` cell, and the CSV->JSON
    // conversion used to drop empty cells wholesale - so the record lost its `field` key
    // and became unattributable to a column (and unparseable as StatsData downstream).
    let wrk = Workdir::new("stats_json_empty_column_name_keeps_field_key");
    wrk.create(
        "data.csv",
        vec![
            svec!["a", "", "c"],
            svec!["1", "2", "3"],
            svec!["4", "5", "6"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--cache-threshold")
        .arg("0")
        .arg("--jsonl")
        .arg("data.csv");
    let got: String = wrk.stdout(&mut cmd);

    let fields: Vec<String> = got
        .lines()
        .map(|line| {
            let v: serde_json::Value = serde_json::from_str(line)
                .unwrap_or_else(|_| panic!("each line should be valid JSON: {line}"));
            v.get("field")
                .unwrap_or_else(|| panic!("every record must carry a `field` key: {line}"))
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
    assert_eq!(fields, vec!["a", "", "c"]);

    // same guarantee for the --pretty-json array output
    let mut pretty_cmd = wrk.command("stats");
    pretty_cmd
        .arg("--cache-threshold")
        .arg("0")
        .arg("--pretty-json")
        .arg("data.csv");
    let pretty_got: String = wrk.stdout(&mut pretty_cmd);
    let arr: serde_json::Value = serde_json::from_str(&pretty_got).unwrap();
    let pretty_fields: Vec<&str> = arr
        .as_array()
        .expect("output should be a JSON array")
        .iter()
        .map(|v| {
            v.get("field")
                .expect("every object must carry a `field` key")
                .as_str()
                .unwrap()
        })
        .collect();
    assert_eq!(pretty_fields, vec!["a", "", "c"]);
}

#[test]
fn stats_jsonl_matches_stats_jsonl_sidecar() {
    // --jsonl stdout must be byte-identical to what --stats-jsonl writes to its sidecar.
    let wrk = Workdir::new("stats_jsonl_matches_sidecar");
    wrk.create("data.csv", jsonl_fixture());

    // 1. produce the sidecar via --stats-jsonl
    let mut sidecar_cmd = wrk.command("stats");
    sidecar_cmd
        .arg("--force")
        .arg("--stats-jsonl")
        .args(["--output", wrk.path("out.csv").to_str().unwrap()])
        .arg("data.csv");
    wrk.assert_success(&mut sidecar_cmd);
    let sidecar = std::fs::read_to_string(wrk.path("data.stats.csv.data.jsonl")).unwrap();

    // 2. produce the stdout NDJSON via --jsonl
    let mut jsonl_cmd = wrk.command("stats");
    jsonl_cmd
        .arg("--force")
        .arg("--cache-threshold")
        .arg("0")
        .arg("--jsonl")
        .arg("data.csv");
    let stdout: String = wrk.stdout(&mut jsonl_cmd);

    // stdout has no trailing newline (wrk.stdout trims); compare line-by-line
    let sidecar_lines: Vec<&str> = sidecar.lines().collect();
    let stdout_lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(sidecar_lines, stdout_lines);
}

#[test]
fn stats_jsonl_stdin() {
    let wrk = Workdir::new("stats_jsonl_stdin");
    wrk.create("data.csv", jsonl_fixture());

    let file_content = wrk.read_to_string("data.csv").unwrap();

    let mut cmd = wrk.command("stats");
    cmd.arg("--cache-threshold")
        .arg("0")
        .arg("--jsonl")
        .stdin(process::Stdio::piped())
        .stdout(process::Stdio::piped());

    let mut child = cmd.spawn().unwrap();
    {
        use std::io::Write;
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(file_content.as_bytes()).unwrap();
    }
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "stdin --jsonl should succeed");
    let got = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<&str> = got.lines().collect();
    assert_eq!(lines.len(), 3, "expected one JSON object per column");
    for line in &lines {
        assert!(
            serde_json::from_str::<serde_json::Value>(line).is_ok(),
            "each line should be valid JSON: {line}"
        );
    }
}

#[test]
fn stats_jsonl_output_file() {
    let wrk = Workdir::new("stats_jsonl_output_file");
    wrk.create("data.csv", jsonl_fixture());

    let out_path = wrk.path("stats.jsonl");
    let mut cmd = wrk.command("stats");
    cmd.arg("--cache-threshold")
        .arg("0")
        .arg("--jsonl")
        .args(["--output", out_path.to_str().unwrap()])
        .arg("data.csv");
    wrk.assert_success(&mut cmd);

    let content = std::fs::read_to_string(&out_path).unwrap();
    let lines: Vec<&str> = content.lines().collect();
    assert_eq!(
        lines.len(),
        3,
        "expected one JSON object per column in file"
    );
    for line in &lines {
        assert!(
            serde_json::from_str::<serde_json::Value>(line).is_ok(),
            "each line should be valid JSON: {line}"
        );
    }
}

#[test]
fn stats_jsonl_conflicts_with_pretty_json() {
    let wrk = Workdir::new("stats_jsonl_conflicts_pretty");
    wrk.create("data.csv", jsonl_fixture());

    let mut cmd = wrk.command("stats");
    cmd.arg("--jsonl").arg("--pretty-json").arg("data.csv");
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(
        stderr.contains("cannot be combined"),
        "expected mutual-exclusivity error, got: {stderr}"
    );
}

#[test]
fn stats_jsonl_conflicts_with_stats_jsonl() {
    let wrk = Workdir::new("stats_jsonl_conflicts_stats_jsonl");
    wrk.create("data.csv", jsonl_fixture());

    let mut cmd = wrk.command("stats");
    cmd.arg("--jsonl").arg("--stats-jsonl").arg("data.csv");
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(
        stderr.contains("cannot be combined"),
        "expected mutual-exclusivity error, got: {stderr}"
    );
}

#[test]
fn stats_jsonl_reused_cache_with_cache_threshold_zero() {
    // Regression: when a valid stats cache is reused, currstats_filename points at the
    // cache file. With --cache-threshold 0, the cleanup block deletes that cache before
    // the output stage runs. --jsonl must still emit the stats (it reads from a temp
    // copy taken before deletion), not fail trying to reopen a removed file.
    let wrk = Workdir::new("stats_jsonl_reused_cache_threshold_zero");
    wrk.create("data.csv", jsonl_fixture());

    // 1. create a valid stats cache (force caching)
    let mut seed = wrk.command("stats");
    seed.arg("--cache-threshold")
        .arg("1")
        .args(["--output", wrk.path("seed.csv").to_str().unwrap()])
        .arg("data.csv");
    wrk.assert_success(&mut seed);
    assert!(
        wrk.path("data.stats.csv").exists(),
        "stats cache should exist after seeding"
    );

    // 2. reuse the cache while --cache-threshold 0 tears it down
    let mut cmd = wrk.command("stats");
    cmd.arg("--jsonl")
        .arg("--cache-threshold")
        .arg("0")
        .arg("data.csv");
    let got: String = wrk.stdout(&mut cmd);

    let lines: Vec<&str> = got.lines().collect();
    assert_eq!(lines.len(), 3, "expected one JSON object per column");
    for line in &lines {
        assert!(
            serde_json::from_str::<serde_json::Value>(line).is_ok(),
            "each line should be valid JSON: {line}"
        );
    }
    // --cache-threshold 0 semantics preserved: the cache is gone afterward
    assert!(
        !wrk.path("data.stats.csv").exists(),
        "stats cache should be deleted by --cache-threshold 0"
    );
}

// --- --quantile-method approx (t-digest) tests --------------------------------------

/// Build a uniform 1..=N column. With enough rows, t-digest's rank error stays small
/// (~1%), so we can assert tighter envelopes than the small-N smoke test.
fn approx_quartiles_fixture(n: usize) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = Vec::with_capacity(n + 1);
    rows.push(vec!["value".to_string()]);
    for i in 1..=n {
        rows.push(vec![i.to_string()]);
    }
    rows
}

#[test]
fn stats_quantile_method_approx_quartiles_within_envelope() {
    // With N=10_000 uniform integers 1..=10_000 the exact quartiles are q1=2500,
    // q2=5000, q3=7500. T-digest with default k=200 should land inside ±2% of those.
    let wrk = Workdir::new("stats_quantile_method_approx_quartiles_within_envelope");
    wrk.create("data.csv", approx_quartiles_fixture(10_000));

    let mut cmd = wrk.command("stats");
    // Pin --jobs 1 because t-digest merge is associative but not chunk-count-invariant;
    // CI runs with arbitrary thread counts would otherwise produce flaky digests.
    cmd.arg("--quartiles")
        .arg("--quantile-method")
        .arg("approx")
        .arg("--jobs")
        .arg("1")
        .arg("data.csv");

    // Single-invocation capture: avoids the wrk.assert_success + wrk.read_stdout
    // double-run pattern (the second run's exit status would not be asserted).
    let output = cmd.output().unwrap();
    assert!(
        output.status.success(),
        "stats command failed: stderr = {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut lines = stdout.lines();
    let headers: Vec<&str> = lines
        .next()
        .expect("stats output should have a header row")
        .split(',')
        .collect();
    let value_row: Vec<&str> = lines
        .next()
        .expect("stats output should have at least one data row")
        .split(',')
        .collect();
    let q1: f64 = value_row[headers.iter().position(|h| *h == "q1").unwrap()]
        .parse()
        .unwrap();
    let q2: f64 = value_row[headers.iter().position(|h| *h == "q2_median").unwrap()]
        .parse()
        .unwrap();
    let q3: f64 = value_row[headers.iter().position(|h| *h == "q3").unwrap()]
        .parse()
        .unwrap();

    // ~1% rank error per t-digest; allow 2% on values for safety. Approx error is
    // typically much smaller in the tails than the middle.
    let tol = 0.02_f64;
    assert!(
        (q1 - 2500.0).abs() / 2500.0 < tol,
        "approx q1 = {q1} not within 2% of 2500"
    );
    assert!(
        (q2 - 5000.0).abs() / 5000.0 < tol,
        "approx q2 = {q2} not within 2% of 5000"
    );
    assert!(
        (q3 - 7500.0).abs() / 7500.0 < tol,
        "approx q3 = {q3} not within 2% of 7500"
    );
}

/// Runs `stats` once and returns (headers, first data row) as owned strings.
fn udd_stats_row(cmd: &mut std::process::Command) -> (Vec<String>, Vec<String>) {
    let output = cmd.output().unwrap();
    assert!(
        output.status.success(),
        "stats command failed: stderr = {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let mut lines = stdout.lines();
    let split = |l: &str| l.split(',').map(str::to_string).collect::<Vec<_>>();
    let headers = split(lines.next().expect("header row"));
    let row = split(lines.next().expect("data row"));
    (headers, row)
}

fn udd_stat(headers: &[String], row: &[String], name: &str) -> f64 {
    row[headers.iter().position(|h| h == name).unwrap()]
        .parse()
        .unwrap()
}

#[test]
fn stats_quantile_method_approx_with_weight_quartiles_within_envelope() {
    // value i (1..=2000) with weight i: the weighted CDF at x is ~x^2/N^2, so the exact
    // weighted quartiles are N*sqrt(0.25)=1000, N*sqrt(0.5)=1414, N*sqrt(0.75)=1732.
    let wrk = Workdir::new("stats_quantile_method_approx_with_weight_quartiles_within_envelope");
    let mut rows = vec![svec!["value", "weight"]];
    for i in 1..=2000 {
        rows.push(vec![i.to_string(), i.to_string()]);
    }
    wrk.create("data.csv", rows);

    let mut cmd = wrk.command("stats");
    cmd.arg("--quartiles")
        .args(["--quantile-method", "approx"])
        .args(["--weight", "weight"])
        .args(["--jobs", "1"])
        .arg("data.csv");
    let (h, r) = udd_stats_row(&mut cmd);

    for (name, exact) in [("q1", 1000.0), ("q2_median", 1414.0), ("q3", 1732.0)] {
        let est = udd_stat(&h, &r, name);
        assert!(
            (est - exact).abs() / exact < 0.01,
            "weighted approx {name} = {est} not within 1% of {exact}"
        );
    }
}

#[test]
fn stats_quantile_method_approx_with_weight_offset_narrow_data() {
    // UDDSketch bounds error relative to |value|. With the upstream default alpha (0.01),
    // values 1000.001..=1010.000 would be bucketed ~+-10 wide, i.e. the whole range. The
    // tiny initial alpha must keep the median within a hundredth of the exact 1005.
    let wrk = Workdir::new("stats_quantile_method_approx_with_weight_offset_narrow_data");
    let mut rows = vec![svec!["value", "weight"]];
    for i in 1..=10_000 {
        rows.push(vec![
            format!("{:.3}", 1000.0 + f64::from(i) / 1000.0),
            "2.5".to_string(),
        ]);
    }
    wrk.create("data.csv", rows);

    let mut cmd = wrk.command("stats");
    cmd.arg("--quartiles")
        .args(["--quantile-method", "approx"])
        .args(["--weight", "weight"])
        .args(["--jobs", "1"])
        .arg("data.csv");
    let (h, r) = udd_stats_row(&mut cmd);

    for (name, exact) in [("q1", 1002.5), ("q2_median", 1005.0), ("q3", 1007.5)] {
        let est = udd_stat(&h, &r, name);
        assert!(
            (est - exact).abs() < 0.01,
            "weighted approx {name} = {est} not within 0.01 of {exact}"
        );
    }
}

fn udd_weighted_quartiles_cmd(wrk: &Workdir) -> std::process::Command {
    let mut cmd = wrk.command("stats");
    cmd.arg("--quartiles")
        .args(["--quantile-method", "approx"])
        .args(["--weight", "w"])
        .args(["--jobs", "1"])
        .arg("data.csv");
    cmd
}

#[test]
fn stats_quantile_method_approx_with_tiny_and_huge_weights() {
    // UDDSketch counts are u64, so weights are scaled before rounding. A fixed scale rounded
    // weights like 1e-7 (e.g. weights normalized to sum to 1) to zero, leaving BLANK quartiles
    // with exit 0; a scale large enough for them overflows on weights like 1e15. The scale is
    // derived from the data, so both ends must work.
    for w in ["1e-7", "1e15"] {
        let wrk = Workdir::new(&format!("stats_quantile_method_approx_with_weight_{w}"));
        let mut rows = vec![svec!["v", "w"]];
        for i in 1..=100 {
            rows.push(vec![i.to_string(), w.to_string()]);
        }
        wrk.create("data.csv", rows);
        let (h, r) = udd_stats_row(&mut udd_weighted_quartiles_cmd(&wrk));
        for (name, exact) in [("q1", 25.5), ("q2_median", 50.5), ("q3", 75.5)] {
            let est = udd_stat(&h, &r, name);
            assert!(
                (est - exact).abs() <= 1.0,
                "weight {w}: approx {name} = {est} not within 1 of {exact}"
            );
        }
    }
}

#[test]
fn stats_quantile_method_approx_with_weight_overflow_fails() {
    // The scale comes from the first 10,000 rows (weight 1e-6 here); the later 1e8 weights
    // then overflow the u64 sketch total. Dropping them would silently skew the quartiles
    // toward the light rows, so the run must fail and point to exact.
    let wrk = Workdir::new("stats_quantile_method_approx_with_weight_overflow_fails");
    let mut rows = vec![svec!["v", "w"]];
    for i in 1..=12_000 {
        rows.push(vec![
            i.to_string(),
            if i <= 10_000 { "1e-6" } else { "1e8" }.to_string(),
        ]);
    }
    wrk.create("data.csv", rows);
    let output = udd_weighted_quartiles_cmd(&wrk).output().unwrap();
    assert!(
        !output.status.success(),
        "an overflowing weighted approx run must fail"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("would overflow") && stderr.contains("--quantile-method exact"),
        "unexpected stderr: {stderr}"
    );
}

#[test]
fn stats_quantile_method_approx_with_weight_scale_fits_heavy_total() {
    // 10,000 rows weighted 1e-6 and 2,000 rows weighted 1e8: the heavy rows hold all but
    // ~1e-16 of the total weight and decide the quartiles (exact: 10500/11000/11500). A scale
    // fitted to the MEDIAN weight (1e-6) overflows on them. When the sample sees the heavy
    // rows - heavy rows first, or an index spreading the sample - the scale must instead fit
    // the estimated total, and the run must succeed.
    let wrk = Workdir::new("stats_quantile_method_approx_with_weight_scale_fits_heavy_total");
    let row = |i: u32| {
        vec![
            i.to_string(),
            if i <= 10_000 { "1e-6" } else { "1e8" }.to_string(),
        ]
    };
    let check = |label: &str| {
        let (h, r) = udd_stats_row(&mut udd_weighted_quartiles_cmd(&wrk));
        for (name, exact) in [("q1", 10_500.0), ("q2_median", 11_000.0), ("q3", 11_500.0)] {
            let est = udd_stat(&h, &r, name);
            assert!(
                (est - exact).abs() / exact < 0.01,
                "{label}: approx {name} = {est} not within 1% of {exact}"
            );
        }
    };

    // heavy rows first, unindexed: the first-rows sample sees them
    let mut rows = vec![svec!["v", "w"]];
    rows.extend((1..=12_000).rev().map(row));
    wrk.create("data.csv", rows);
    check("heavy rows first");

    // heavy rows last, indexed: the spread sample sees them
    let mut rows = vec![svec!["v", "w"]];
    rows.extend((1..=12_000).map(row));
    wrk.create("data.csv", rows);
    let mut idx = wrk.command("index");
    idx.arg("data.csv");
    wrk.assert_success(&mut idx);
    check("heavy rows last, indexed");
}

#[test]
fn stats_quantile_method_approx_with_weight_samples_indexed_file() {
    // Weights rise log-uniformly from 1e-6 to 1e8, sorted ascending. The first 10,000 rows
    // suggest a tiny typical weight, so the scale overflows on the heavy tail. With an index,
    // the scale sample is spread over the whole file and finds the true typical weight.
    let wrk = Workdir::new("stats_quantile_method_approx_with_weight_samples_indexed_file");
    let n = 30_000_u32;
    let mut rows = vec![svec!["v", "w"]];
    for i in 0..n {
        let w = 10f64.powf(-6.0 + 14.0 * f64::from(i) / f64::from(n - 1));
        rows.push(vec![((i * 7919) % 30_011).to_string(), format!("{w:e}")]);
    }
    wrk.create("data.csv", rows);

    let unindexed = udd_weighted_quartiles_cmd(&wrk).output().unwrap();
    assert!(
        !unindexed.status.success(),
        "an unindexed weight-sorted file should overflow"
    );
    let stderr = String::from_utf8_lossy(&unindexed.stderr);
    assert!(
        stderr.contains("qsv index"),
        "overflow error should suggest indexing, got: {stderr}"
    );

    let mut idx = wrk.command("index");
    idx.arg("data.csv");
    wrk.assert_success(&mut idx);

    let mut exact = wrk.command("stats");
    exact
        .arg("--quartiles")
        .args(["--quantile-method", "exact"])
        .args(["--weight", "w"])
        .arg("data.csv");
    let (eh, er) = udd_stats_row(&mut exact);
    let (h, r) = udd_stats_row(&mut udd_weighted_quartiles_cmd(&wrk));
    for name in ["q1", "q2_median", "q3"] {
        let (est, ex) = (udd_stat(&h, &r, name), udd_stat(&eh, &er, name));
        assert!(
            (est - ex).abs() / ex < 0.01,
            "indexed weighted approx {name} = {est} not within 1% of exact {ex}"
        );
    }
}

#[test]
fn stats_quantile_method_approx_with_weight_warns_on_dropped_tiny_weights() {
    // Weights below ~5e-7 x the median weight round to zero. They are negligible, so the
    // run succeeds, but it must say so.
    let wrk =
        Workdir::new("stats_quantile_method_approx_with_weight_warns_on_dropped_tiny_weights");
    let mut rows = vec![svec!["v", "w"]];
    for i in 1..=100 {
        rows.push(vec![
            i.to_string(),
            if i % 10 == 0 { "1e-12" } else { "1" }.to_string(),
        ]);
    }
    wrk.create("data.csv", rows);
    let output = udd_weighted_quartiles_cmd(&wrk).output().unwrap();
    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("ignored 10 weight value(s)"),
        "expected a dropped-weight warning, got: {stderr}"
    );
    assert!(
        stderr.contains("They were less than 0.01% of the total weight"),
        "expected a negligible dropped share, got: {stderr}"
    );
}

#[test]
fn stats_quantile_method_approx_with_weight_reports_dropped_share() {
    // The scale is shared by all columns, but a column's weight is only what its own numeric
    // rows carry. In `all.csv`, `x` is numeric only on the tiny-weight rows, so ALL of its
    // weight is dropped: its quantiles would be blank, so the run must fail and name it. That
    // must survive merging parallel chunks (the tiny rows are in the last chunk). In
    // `half.csv`, one kept row carries about as much of `x`'s weight as the dropped ones: the
    // run succeeds and the warning reports a ~50% share.
    let wrk = Workdir::new("stats_quantile_method_approx_with_weight_reports_dropped_share");
    let make = |name: &str, kept_x_row: bool| {
        let mut rows = vec![svec!["v", "x", "w"]];
        for i in 1..=10_100 {
            let tiny = i > 10_000;
            rows.push(vec![
                i.to_string(),
                if tiny { i.to_string() } else { String::new() },
                // the scale is 2^20 (median weight 1): the cutoff is 0.5 / 2^20 ~= 4.77e-7
                if tiny { "4e-7" } else { "1" }.to_string(),
            ]);
        }
        if kept_x_row {
            // 4e-5 is the 100 dropped weights' total; it scales to 42, so it is kept
            rows.push(svec!["1", "1", "4e-5"]);
        }
        wrk.create(name, rows);
    };
    make("all.csv", false);
    make("half.csv", true);
    let run = |file: &str, jobs: &str| {
        let mut cmd = wrk.command("stats");
        cmd.arg("--force")
            .arg("--quartiles")
            .args(["--quantile-method", "approx"])
            .args(["--weight", "w"])
            .args(["--jobs", jobs])
            .arg(file);
        cmd.output().unwrap()
    };

    let mut idx = wrk.command("index");
    idx.arg("all.csv");
    wrk.assert_success(&mut idx);
    for jobs in ["1", "4"] {
        let output = run("all.csv", jobs);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success(),
            "--jobs {jobs}: must fail, got: {stderr}"
        );
        assert!(
            stderr.contains("every weight of column(s) x is below"),
            "--jobs {jobs}: expected the emptied column to be named, got: {stderr}"
        );
        assert!(
            output.stdout.is_empty(),
            "--jobs {jobs}: no output on failure"
        );
    }

    let output = run("half.csv", "1");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "half.csv must succeed, got: {stderr}"
    );
    let pct: f64 = stderr
        .split("They were ")
        .nth(1)
        .and_then(|s| s.split('%').next())
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| panic!("expected a numeric dropped share, got: {stderr}"));
    assert!((40.0..60.0).contains(&pct), "dropped share = {pct}%");
}

#[test]
fn stats_quantile_method_approx_with_weight_accepts_scaled_weight_above_2_pow_63() {
    // A weight the first-rows sample didn't anticipate can scale past 2^63 yet still fit the
    // sketch's u64 total: it must be kept, not reported as an overflow.
    let wrk = Workdir::new("stats_quantile_method_approx_with_weight_accepts_scaled_weight_2_63");
    let mut rows = vec![svec!["v", "w"]];
    for i in 1..=10_000 {
        rows.push(vec![i.to_string(), "1".to_string()]);
    }
    // the scale is 2^20 (median weight 1): 1.3e13 * 2^20 ~= 1.36e19, between 2^63 and 2^64
    rows.push(vec!["50000".to_string(), "1.3e13".to_string()]);
    wrk.create("data.csv", rows);
    let (h, r) = udd_stats_row(&mut udd_weighted_quartiles_cmd(&wrk));
    // that one row is ~99.9999999% of the weight, so it is every quartile
    let q2 = udd_stat(&h, &r, "q2_median");
    assert!((q2 - 50_000.0).abs() / 50_000.0 < 0.01, "q2_median = {q2}");
}

#[test]
fn stats_quantile_method_approx_with_weight_is_jobs_invariant() {
    // UDDSketch state is independent of partitioning and merge order, so an indexed
    // parallel run (which merges chunk sketches) must match --jobs 1 byte for byte.
    let wrk = Workdir::new("stats_quantile_method_approx_with_weight_is_jobs_invariant");
    let mut rows = vec![svec!["value", "weight"]];
    for i in 1..=20_000_u32 {
        // spread-out values and tiny fractional weights (every chunk must derive the same
        // weight scale, or their sketches could not merge), in a non-sorted order
        let v = (i * 7919) % 20_011;
        rows.push(vec![
            format!("{}.{}", v, i % 97),
            format!("{}.25e-9", 1 + i % 13),
        ]);
    }
    wrk.create("data.csv", rows);
    let mut idx = wrk.command("index");
    idx.arg("data.csv");
    wrk.assert_success(&mut idx);

    let run = |jobs: &str| {
        let mut cmd = wrk.command("stats");
        // --force: --jobs is not part of the stats-cache key, so a cache written by the
        // --jobs 1 run would let the other run skip recomputing entirely
        cmd.arg("--force")
            .arg("--quartiles")
            .arg("--percentiles")
            .args(["--quantile-method", "approx"])
            .args(["--weight", "weight"])
            .args(["--jobs", jobs])
            .arg("data.csv");
        udd_stats_row(&mut cmd)
    };
    let serial = run("1");
    let q1 = &serial.1[serial.0.iter().position(|h| h == "q1").unwrap()];
    assert!(!q1.is_empty(), "weighted approx q1 is blank");
    let parallel = run("4");
    assert_eq!(
        serial, parallel,
        "weighted approx quantiles differ between --jobs 1 and --jobs 4"
    );
}

#[test]
fn stats_quantile_method_approx_with_weight_unindexed_pipeline() {
    // Unindexed with --jobs >= 2 runs compute_pipelined, which applies the UDDSketch updates
    // on a helper thread (UddOffload). It must match --jobs 1 (inline updates) exactly,
    // including the final partial batch: 20,500 rows is not a multiple of the 1,024-row batch.
    let wrk = Workdir::new("stats_quantile_method_approx_with_weight_unindexed_pipeline");
    let mut rows = vec![svec!["value", "other", "weight"]];
    for i in 1..=20_500_u32 {
        let v = (i * 7919) % 20_011;
        rows.push(vec![
            format!("{}.{}", v, i % 97),
            (i % 1000).to_string(),
            format!("{}.25e-9", 1 + i % 13),
        ]);
    }
    wrk.create("data.csv", rows);
    let run = |jobs: &str| {
        let mut cmd = wrk.command("stats");
        // --force: --jobs is not part of the stats-cache key, so a cache written by the
        // --jobs 1 run would let the other run skip recomputing entirely
        cmd.arg("--force")
            .arg("--quartiles")
            .arg("--percentiles")
            .args(["--quantile-method", "approx"])
            .args(["--weight", "weight"])
            .args(["--jobs", jobs])
            .arg("data.csv");
        let output = cmd.output().unwrap();
        assert!(
            output.status.success(),
            "stats --jobs {jobs} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).into_owned()
    };
    let serial = run("1");
    let mut lines = serial.lines();
    let q1_idx = lines
        .next()
        .unwrap()
        .split(',')
        .position(|h| h == "q1")
        .unwrap();
    assert!(
        !lines
            .next()
            .unwrap()
            .split(',')
            .nth(q1_idx)
            .unwrap()
            .is_empty(),
        "unexpected blank q1: {serial}"
    );
    assert_eq!(
        serial,
        run("2"),
        "pipelined (offloaded) output differs from --jobs 1"
    );

    // a header-only file has no rows: the restored sketch is empty, quantiles blank, no panic
    wrk.create("empty.csv", vec![svec!["value", "weight"]]);
    let mut cmd = wrk.command("stats");
    cmd.arg("--quartiles")
        .args(["--quantile-method", "approx"])
        .args(["--weight", "weight"])
        .args(["--jobs", "2"])
        .arg("empty.csv");
    wrk.assert_success(&mut cmd);
}

#[test]
fn stats_quantile_method_approx_unindexed_pipeline() {
    // Unindexed with --jobs >= 2 runs compute_pipelined, which applies the t-digest updates on a
    // helper thread (QuantileOffload). t-digest state is ORDER-DEPENDENT, so this matching
    // --jobs 1 (inline updates) exactly shows the helper applies each column's values in file
    // order, including the final partial batch: 50,500 rows is not a multiple of the 1,024-
    // or 2,048-row batch. --jobs 2 keeps the single consumer thread; --jobs 4 fans each batch
    // out across columns, and must drain the sketch buffers only once the whole batch is in.
    // QSV_AUTOINDEX_SIZE / QSV_MAX_JOBS are pinned so an inherited value can't send the
    // multi-job runs down the indexed path or cap them below the fan-out.
    let wrk = Workdir::new("stats_quantile_method_approx_unindexed_pipeline");
    let mut rows = vec![svec!["a", "b", "c"]];
    for i in 1..=50_500_u32 {
        rows.push(vec![
            format!("{}.{}", (i * 7919) % 50_021, i % 89),
            ((u64::from(i) * 104_729) % 1_000_003).to_string(),
            format!("{}", f64::from(i % 777).sqrt()),
        ]);
    }
    wrk.create("data.csv", rows);
    let run = |file: &str, jobs: &str| {
        let mut cmd = wrk.command("stats");
        // --force: --jobs is not part of the stats-cache key, so a cache written by the
        // --jobs 1 run would let --jobs 2 skip compute_pipelined entirely
        cmd.env("QSV_AUTOINDEX_SIZE", "0")
            .env("QSV_MAX_JOBS", "4")
            .arg("--force")
            .arg("--quartiles")
            .arg("--percentiles")
            .args(["--quantile-method", "approx"])
            .args(["--jobs", jobs])
            .arg(file);
        let output = cmd.output().unwrap();
        assert!(
            output.status.success(),
            "stats {file} --jobs {jobs} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).into_owned()
    };
    let sequential = run("data.csv", "1");
    assert_eq!(
        sequential,
        run("data.csv", "2"),
        "pipelined (offloaded) t-digest output differs from --jobs 1"
    );
    assert_eq!(
        sequential,
        run("data.csv", "4"),
        "column fan-out (offloaded) t-digest output differs from --jobs 1"
    );

    // a header-only file has no rows: the restored sketches are empty, no panic
    wrk.create("empty.csv", vec![svec!["a", "b"]]);
    run("empty.csv", "2");
}

#[test]
fn stats_quantile_method_approx_with_weight_pipeline_overflow_and_underflow() {
    // The offloaded updates still count overflow/underflow: run() must fail / warn exactly
    // as with inline updates.
    let wrk = Workdir::new("stats_quantile_method_approx_with_weight_pipeline_overflow");
    let mut rows = vec![svec!["v", "w"]];
    for i in 1..=12_000 {
        rows.push(vec![
            i.to_string(),
            if i <= 10_000 { "1e-6" } else { "1e8" }.to_string(),
        ]);
    }
    wrk.create("data.csv", rows);
    let mut cmd = wrk.command("stats");
    cmd.arg("--quartiles")
        .args(["--quantile-method", "approx"])
        .args(["--weight", "w"])
        .args(["--jobs", "2"])
        .arg("data.csv");
    let output = cmd.output().unwrap();
    assert!(!output.status.success(), "pipelined overflow must fail");
    assert!(String::from_utf8_lossy(&output.stderr).contains("would overflow"));

    let mut rows = vec![svec!["v", "w"]];
    for i in 1..=100 {
        rows.push(vec![
            i.to_string(),
            if i % 10 == 0 { "1e-12" } else { "1" }.to_string(),
        ]);
    }
    wrk.create("small.csv", rows);
    let mut cmd = wrk.command("stats");
    cmd.arg("--quartiles")
        .args(["--quantile-method", "approx"])
        .args(["--weight", "w"])
        .args(["--jobs", "2"])
        .arg("small.csv");
    let output = cmd.output().unwrap();
    assert!(output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("ignored 10 weight value(s)"),
        "pipelined underflow must warn"
    );
}

#[test]
fn stats_quantile_method_approx_dates_not_a_day_early() {
    // Date values are UTC-midnight epoch-ms, but a sketch returns an estimate: one a hair below
    // midnight (UDDSketch) or hours off it (t-digest) was truncated to the PREVIOUS day when
    // formatted. Approx date quartiles/percentiles must match exact, weighted and unweighted.
    let wrk = Workdir::new("stats_quantile_method_approx_dates_not_a_day_early");
    let base = chrono::NaiveDate::from_ymd_opt(2024, 1, 1).unwrap();
    let mut rows = vec![svec!["day", "w"]];
    for i in 0..20_000_i64 {
        let day = base + chrono::Duration::days((i * 7919) % 366);
        rows.push(vec![day.to_string(), (1 + i % 5).to_string()]);
    }
    wrk.create("data.csv", rows);

    let run = |method: &str, weighted: bool| {
        let mut cmd = wrk.command("stats");
        cmd.arg("--quartiles")
            .arg("--percentiles")
            .arg("--infer-dates")
            .args(["--dates-whitelist", "day"])
            .args(["--quantile-method", method])
            .args(["--jobs", "1"]);
        if weighted {
            cmd.args(["--weight", "w"]);
        } else {
            cmd.args(["--select", "day"]);
        }
        cmd.arg("data.csv");
        let (h, r) = udd_stats_row(&mut cmd);
        ["q1", "q2_median", "q3", "percentiles"]
            .iter()
            .map(|name| r[h.iter().position(|x| x == name).unwrap()].clone())
            .collect::<Vec<_>>()
    };
    for weighted in [true, false] {
        assert_eq!(
            run("approx", weighted),
            run("exact", weighted),
            "approx date quantiles differ from exact (weighted: {weighted})"
        );
    }
}

#[test]
fn stats_quantile_method_approx_disables_mad() {
    // --mad with --quantile-method approx should print a warning and drop the MAD column
    // from the output (MAD is not computable from a t-digest).
    let wrk = Workdir::new("stats_quantile_method_approx_disables_mad");
    wrk.create("data.csv", approx_quartiles_fixture(100));

    let mut cmd = wrk.command("stats");
    cmd.arg("--mad")
        .arg("--quantile-method")
        .arg("approx")
        .arg("--jobs")
        .arg("1")
        .arg("data.csv");

    // Capture both stdout and stderr from a single invocation so the warning we assert on
    // and the headers we assert on are guaranteed to come from the same run (avoids
    // running the command twice — `wrk.read_stdout(&mut cmd)` would re-execute it).
    let output = cmd.output().unwrap();
    assert!(
        output.status.success(),
        "approx + --mad should still succeed"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("does not support MAD"),
        "Should warn that MAD is disabled under approx, got: {stderr}"
    );

    // Parse stdout from the captured bytes (no second invocation).
    let stdout = String::from_utf8_lossy(&output.stdout);
    let headers: Vec<&str> = stdout
        .lines()
        .next()
        .expect("stats output should have a header row")
        .split(',')
        .collect();
    assert!(
        !headers.contains(&"mad"),
        "mad column should be omitted when approx disables MAD, got headers: {headers:?}"
    );
}

#[test]
fn stats_quantile_method_invalid_value_is_rejected() {
    let wrk = Workdir::new("stats_quantile_method_invalid_value_is_rejected");
    wrk.create("data.csv", vec![svec!["value"], svec!["1"]]);

    let mut cmd = wrk.command("stats");
    cmd.arg("--quantile-method").arg("nonsense").arg("data.csv");

    let output = cmd.output().unwrap();
    assert!(
        !output.status.success(),
        "Should fail on invalid --quantile-method"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Invalid --quantile-method"),
        "Error should mention invalid --quantile-method, got: {stderr}"
    );
}

#[test]
fn stats_quantile_method_exact_is_default_and_byte_identical() {
    // Sanity: omitting --quantile-method should produce the same output as
    // explicitly passing --quantile-method exact. This guards against a
    // regression where the default ever silently changes.
    let wrk = Workdir::new("stats_quantile_method_exact_is_default_and_byte_identical");
    wrk.create("data.csv", approx_quartiles_fixture(50));

    let mut cmd_default = wrk.command("stats");
    cmd_default.arg("--quartiles").arg("data.csv");
    let default_out: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_default);

    let mut cmd_exact = wrk.command("stats");
    cmd_exact
        .arg("--quartiles")
        .arg("--quantile-method")
        .arg("exact")
        .arg("data.csv");
    let exact_out: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_exact);

    assert_eq!(
        default_out, exact_out,
        "Default --quantile-method must match explicit 'exact'"
    );
}

#[test]
fn stats_quantile_method_approx_percentiles_empty_numeric_column() {
    // Locks the contract that an all-string column under --percentiles + --quantile-method
    // approx produces an empty `percentiles` cell (no numeric values were ever fed to the
    // t-digest, so it stays empty and the reader returns None — matching the exact path).
    let wrk = Workdir::new("stats_quantile_method_approx_percentiles_empty_numeric_column");
    wrk.create(
        "data.csv",
        vec![
            svec!["value"],
            svec!["alpha"],
            svec!["beta"],
            svec!["gamma"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--percentiles")
        .arg("--quantile-method")
        .arg("approx")
        .arg("--jobs")
        .arg("1")
        .arg("data.csv");

    // Single-invocation capture: avoids the wrk.assert_success + wrk.read_stdout
    // double-run pattern (the second run's exit status would not be asserted).
    let output = cmd.output().unwrap();
    assert!(
        output.status.success(),
        "stats command failed: stderr = {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut lines = stdout.lines();
    let headers: Vec<&str> = lines
        .next()
        .expect("stats output should have a header row")
        .split(',')
        .collect();
    let row: Vec<&str> = lines
        .next()
        .expect("stats output should have at least one data row")
        .split(',')
        .collect();
    let pct_idx = headers
        .iter()
        .position(|h| *h == "percentiles")
        .expect("percentiles column should exist");
    assert_eq!(
        row[pct_idx], "",
        "percentiles cell should be empty for an all-string column under approx, got: {:?}",
        row[pct_idx]
    );
}

#[test]
fn stats_quantile_method_approx_percentiles_keep_requested_order() {
    // The approx path reads every --percentile-list rank in one
    // `TDigestMut::quantiles` call. datasketches documents that ranks in any
    // order are accepted and answered in input order; this locks that in, so an
    // unsorted list with a duplicate still gets each value under its own label.
    let wrk = Workdir::new("stats_quantile_method_approx_percentiles_keep_requested_order");
    let mut rows = vec![svec!["value"]];
    rows.extend((1..=100).map(|i| vec![i.to_string()]));
    wrk.create("data.csv", rows);

    let mut cmd = wrk.command("stats");
    cmd.arg("--percentiles")
        .arg("--percentile-list")
        .arg("90,10,50,50")
        .arg("--quantile-method")
        .arg("approx")
        .arg("--jobs")
        .arg("1")
        .arg("data.csv");

    // Single-invocation capture (see the double-run note in the test above).
    let output = cmd.output().unwrap();
    assert!(
        output.status.success(),
        "stats command failed: stderr = {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut lines = stdout.lines();
    let headers: Vec<&str> = lines
        .next()
        .expect("stats output should have a header row")
        .split(',')
        .collect();
    let row: Vec<&str> = lines
        .next()
        .expect("stats output should have at least one data row")
        .split(',')
        .collect();
    let pct_idx = headers
        .iter()
        .position(|h| *h == "percentiles")
        .expect("percentiles column should exist");

    let pairs: Vec<(&str, f64)> = row[pct_idx]
        .split('|')
        .map(|cell| {
            let (label, value) = cell
                .split_once(": ")
                .unwrap_or_else(|| panic!("malformed percentile cell: {cell:?}"));
            let value = value
                .parse::<f64>()
                .unwrap_or_else(|_| panic!("non-numeric percentile value: {cell:?}"));
            (label, value)
        })
        .collect();
    let labels: Vec<&str> = pairs.iter().map(|(label, _)| *label).collect();
    assert_eq!(labels, ["90", "10", "50", "50"], "cell: {:?}", row[pct_idx]);

    let (p90, p10, p50a, p50b) = (pairs[0].1, pairs[1].1, pairs[2].1, pairs[3].1);
    assert!(
        p10 < p50a && p50a < p90,
        "values must follow their labels, not the input position: {:?}",
        row[pct_idx]
    );
    assert_eq!(
        p50a, p50b,
        "duplicate ranks must give the same value: {:?}",
        row[pct_idx]
    );
}

#[test]
fn stats_exact_percentiles_keep_requested_order_and_rank() {
    // The exact path (qsv-stats `Unsorted::custom_percentiles`) used to sort and
    // dedup the requested list, but its results are zipped with the labels in
    // request order, so `90,10` printed `90: 10|10: 90` and `50,50,90` printed
    // `50: 50|50: 90`. Its float ceil also overshot by one rank on 1..=100
    // (p7 → 8). Both fixed in qsv-stats 0.60.
    let wrk = Workdir::new("stats_exact_percentiles_keep_requested_order_and_rank");
    let mut rows = vec![svec!["value"]];
    rows.extend((1..=100).map(|i| vec![i.to_string()]));
    wrk.create("data.csv", rows);

    let mut cmd = wrk.command("stats");
    cmd.args(["--percentiles", "--percentile-list", "90,10,50,50"])
        .arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        stats_cell(&got, 1, "percentiles"),
        "90: 90|10: 10|50: 50|50: 50"
    );

    // nearest rank = ceil(p * 100 / 100) = p
    let mut cmd = wrk.command("stats");
    cmd.args(["--percentiles", "--percentile-list", "7,14,28,55"])
        .arg("--force")
        .arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        stats_cell(&got, 1, "percentiles"),
        "7: 7|14: 14|28: 28|55: 55"
    );
}

// --- --mode-cardinality-cap tests ---------------------------------------------------

#[test]
fn stats_mode_cardinality_cap_default_is_unbounded() {
    // The default (cap=0) must produce byte-identical output to omitting the flag.
    let wrk = Workdir::new("stats_mode_cardinality_cap_default_is_unbounded");
    wrk.create(
        "data.csv",
        vec![
            svec!["id"],
            svec!["1"],
            svec!["1"],
            svec!["2"],
            svec!["2"],
            svec!["3"],
        ],
    );

    let mut cmd_default = wrk.command("stats");
    cmd_default
        .arg("--cardinality")
        .arg("--mode")
        .arg("data.csv");
    let default_out: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_default);

    let mut cmd_zero = wrk.command("stats");
    cmd_zero
        .arg("--cardinality")
        .arg("--mode")
        .arg("--mode-cardinality-cap")
        .arg("0")
        .arg("data.csv");
    let zero_out: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_zero);

    assert_eq!(
        default_out, zero_out,
        "Default behavior must be byte-identical to --mode-cardinality-cap 0"
    );
}

#[test]
fn stats_mode_cardinality_cap_drops_high_cardinality_column() {
    // Cap at 3 with 10 rows must trip the dropper. Output should contain the
    // sentinel values and NOT the normal mode/cardinality fields.
    let wrk = Workdir::new("stats_mode_cardinality_cap_drops_high_cardinality_column");
    let mut rows: Vec<Vec<String>> = vec![vec!["id".to_string()]];
    for i in 1..=10_usize {
        rows.push(vec![i.to_string()]);
    }
    wrk.create("data.csv", rows);

    let mut cmd = wrk.command("stats");
    cmd.arg("--cardinality")
        .arg("--mode")
        .arg("--mode-cardinality-cap")
        .arg("3")
        .arg("--jobs")
        .arg("1") // pin to deterministic single-thread merge for the assertion
        .arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let headers = &got[0];
    let row = &got[1];
    let card_idx = headers
        .iter()
        .position(|h| h == "cardinality")
        .expect("cardinality column should exist");
    let mode_idx = headers
        .iter()
        .position(|h| h == "mode")
        .expect("mode column should exist");
    let antimode_idx = headers
        .iter()
        .position(|h| h == "antimode")
        .expect("antimode column should exist");

    assert_eq!(
        row[card_idx], ">=3",
        "cardinality should be the sentinel >=<cap>"
    );
    assert_eq!(
        row[mode_idx], "*HIGH_CARDINALITY",
        "mode should be the *HIGH_CARDINALITY sentinel"
    );
    assert_eq!(
        row[antimode_idx], "*HIGH_CARDINALITY",
        "antimode should be the *HIGH_CARDINALITY sentinel"
    );
}

#[test]
fn stats_mode_cardinality_cap_preserves_low_cardinality_column() {
    // Cap large enough that a low-cardinality column does NOT trip the dropper.
    let wrk = Workdir::new("stats_mode_cardinality_cap_preserves_low_cardinality_column");
    wrk.create(
        "data.csv",
        vec![
            svec!["category"],
            svec!["A"],
            svec!["A"],
            svec!["B"],
            svec!["B"],
            svec!["C"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--cardinality")
        .arg("--mode")
        .arg("--mode-cardinality-cap")
        .arg("1000")
        .arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let headers = &got[0];
    let row = &got[1];
    let card_idx = headers.iter().position(|h| h == "cardinality").unwrap();

    assert_eq!(
        row[card_idx], "3",
        "cardinality should be exact (3) when cap is not tripped, got {:?}",
        row[card_idx]
    );
    assert!(
        !row.iter().any(|c| c.contains("HIGH_CARDINALITY")),
        "no row should contain the HIGH_CARDINALITY sentinel when cap is not tripped: {row:?}"
    );
}

#[test]
fn stats_mode_cardinality_cap_weighted_path() {
    // Exercises the cap's weighted-modes branch (HashMap::len() bound). With cap=3 and a
    // column whose unique-value count exceeds 3, the weighted tracker is dropped and
    // the sentinels fire — same as the unweighted path.
    let wrk = Workdir::new("stats_mode_cardinality_cap_weighted_path");
    wrk.create(
        "data.csv",
        vec![
            svec!["value", "weight"],
            svec!["a", "1"],
            svec!["b", "1"],
            svec!["c", "1"],
            svec!["d", "1"],
            svec!["e", "1"],
            svec!["f", "1"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--cardinality")
        .arg("--mode")
        .arg("--weight")
        .arg("weight")
        .arg("--mode-cardinality-cap")
        .arg("3")
        .arg("--jobs")
        .arg("1")
        .arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let headers = &got[0];
    let row = &got[1];
    let card_idx = headers
        .iter()
        .position(|h| h == "cardinality")
        .expect("cardinality column should exist");
    let mode_idx = headers
        .iter()
        .position(|h| h == "mode")
        .expect("mode column should exist");

    assert_eq!(
        row[card_idx], ">=3",
        "weighted-mode cap should produce >=<cap> cardinality, got: {:?}",
        row[card_idx]
    );
    assert_eq!(
        row[mode_idx], "*HIGH_CARDINALITY",
        "weighted-mode cap should produce *HIGH_CARDINALITY mode, got: {:?}",
        row[mode_idx]
    );
}

#[test]
fn stats_mode_cardinality_cap_multi_chunk_post_merge_check() {
    // Exercises the post-merge cap re-check: when individual chunks each stay below the
    // cap but the merged result crosses it. Forces parallel chunking by indexing the
    // file (parallel_stats requires an index) and using the default --jobs.
    let wrk = Workdir::new("stats_mode_cardinality_cap_multi_chunk_post_merge_check");
    let mut rows: Vec<Vec<String>> = vec![vec!["id".to_string()]];
    for i in 1..=200_usize {
        rows.push(vec![i.to_string()]);
    }
    wrk.create("data.csv", rows);

    // Build the index so parallel_stats kicks in (qsv routes to sequential_stats when
    // the index is missing, even at default --jobs).
    let mut idx_cmd = wrk.command("index");
    idx_cmd.arg("data.csv");
    wrk.assert_success(&mut idx_cmd);

    let mut cmd = wrk.command("stats");
    cmd.arg("--cardinality")
        .arg("--mode")
        .arg("--mode-cardinality-cap")
        .arg("50")
        .arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let row = &got[1];
    let headers = &got[0];
    let card_idx = headers.iter().position(|h| h == "cardinality").unwrap();

    // 200 rows, cap=50: even if parallel chunks each stay near the cap individually,
    // the merged total must trip the post-merge re-check and emit the sentinel.
    assert_eq!(
        row[card_idx], ">=50",
        "post-merge cap re-check should fire across chunks, got: {:?}",
        row[card_idx]
    );
}

#[test]
fn stats_mode_cardinality_cap_cardinality_only_emits_two_fields() {
    // When --cardinality is set but --mode is not, the dropped path must emit exactly
    // two sentinel fields (cardinality + uniqueness_ratio) and NOT the six mode/antimode
    // fields. Locks the field-count contract.
    let wrk = Workdir::new("stats_mode_cardinality_cap_cardinality_only_emits_two_fields");
    let mut rows: Vec<Vec<String>> = vec![vec!["id".to_string()]];
    for i in 1..=10_usize {
        rows.push(vec![i.to_string()]);
    }
    wrk.create("data.csv", rows);

    let mut cmd = wrk.command("stats");
    cmd.arg("--cardinality")
        .arg("--mode-cardinality-cap")
        .arg("3")
        .arg("--jobs")
        .arg("1")
        .arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let headers = &got[0];
    let row = &got[1];

    // cardinality should be present and = ">=3"
    let card_idx = headers
        .iter()
        .position(|h| h == "cardinality")
        .expect("cardinality column should exist");
    assert_eq!(
        row[card_idx], ">=3",
        "cardinality should be the sentinel, got: {:?}",
        row[card_idx]
    );

    // mode columns should NOT be in the headers when --mode is omitted (and --everything
    // is not set). This guards against the dropped path accidentally emitting 8 fields
    // instead of 2.
    assert!(
        !headers.iter().any(|h| h == "mode"),
        "mode column should not be present when --mode is not set: {headers:?}"
    );
    assert!(
        !headers.iter().any(|h| h == "antimode"),
        "antimode column should not be present when --mode is not set: {headers:?}"
    );
}

/// Build a fixture with `unique` distinct strings each repeated `reps` times. The true
/// cardinality is exactly `unique`; we use this to gauge HLL's relative error.
fn approx_cardinality_fixture(unique: usize, reps: usize) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = Vec::with_capacity(unique * reps + 1);
    rows.push(vec!["value".to_string()]);
    for _ in 0..reps {
        for i in 0..unique {
            rows.push(vec![format!("v{i}")]);
        }
    }
    rows
}

#[test]
fn stats_cardinality_method_approx_within_envelope() {
    // 10_000 distinct strings × 10 reps = 100_000 rows, true cardinality = 10_000.
    // HLL with lg_k=12 has ~1.5% RSE; allow 3% slack for safety.
    let wrk = Workdir::new("stats_cardinality_method_approx_within_envelope");
    wrk.create("data.csv", approx_cardinality_fixture(10_000, 10));

    let mut cmd = wrk.command("stats");
    // Pin --jobs 1 for reproducibility: merged HLL estimates can vary with --jobs.
    cmd.arg("--cardinality")
        .arg("--cardinality-method")
        .arg("approx")
        .arg("--jobs")
        .arg("1")
        .arg("data.csv");

    let output = cmd.output().unwrap();
    assert!(
        output.status.success(),
        "stats command failed: stderr = {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut lines = stdout.lines();
    let headers: Vec<&str> = lines
        .next()
        .expect("stats output should have a header row")
        .split(',')
        .collect();
    let value_row: Vec<&str> = lines
        .next()
        .expect("stats output should have at least one data row")
        .split(',')
        .collect();
    let card: f64 = value_row[headers.iter().position(|h| *h == "cardinality").unwrap()]
        .parse()
        .expect("cardinality should be a plain integer under approx (no '>=' sentinel)");

    let tol = 0.03_f64;
    assert!(
        (card - 10_000.0).abs() / 10_000.0 < tol,
        "approx cardinality = {card} not within 3% of 10_000"
    );
}

#[test]
fn stats_cardinality_method_approx_merges_indexed_chunks() {
    // qsv caps --jobs at the CPU count, and 1 job is a single chunk with no merge (same guard
    // as stats_weighted_modes_long_keys_merge_across_chunks)
    let cores = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
    if cores < 2 {
        eprintln!(
            "skipping stats_cardinality_method_approx_merges_indexed_chunks: needs >= 2 cores to \
             exercise the chunk merge (have {cores})"
        );
        return;
    }
    // Only an indexed parallel run merges per-chunk HLL sketches. Every chunk holds all 20
    // `shared` values, so a merge that adds counts overcounts them; `split` repeats are adjacent,
    // so each chunk holds different values, and dropping a chunk's sketch undercounts.
    let wrk = Workdir::new("stats_cardinality_method_approx_merges_indexed_chunks");
    let mut rows = vec![svec!["shared", "split"]];
    for i in 0..40_000_u32 {
        rows.push(vec![format!("f{}", i % 20), format!("m{}", i / 4)]);
    }
    wrk.create_indexed("data.csv", rows);

    let mut cmd = wrk.command("stats");
    cmd.args(["--cardinality", "--cardinality-method", "approx"])
        .args(["--jobs", "2"])
        .arg("data.csv")
        // pin 2 jobs and CPU-based chunking regardless of the caller's environment
        .env("QSV_MAX_JOBS", "2")
        .env("QSV_STATS_CHUNK_MEMORY_MB", "-1");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let col = got[0].iter().position(|h| h == "cardinality").unwrap();
    let card = |row: usize| got[row][col].parse::<f64>().unwrap();

    assert_eq!(card(1), 20.0, "values shared by every chunk count once");
    let split = card(2);
    assert!(
        (split - 10_000.0).abs() / 10_000.0 < 0.05,
        "merged approx cardinality = {split} not within 5% of 10_000"
    );
}

#[test]
fn stats_cardinality_method_approx_no_cap_sentinel() {
    // Under approx, the --mode-cardinality-cap should NOT cause the cardinality column
    // to emit ">=<cap>" — HLL provides an estimate at fixed memory regardless of cap.
    let wrk = Workdir::new("stats_cardinality_method_approx_no_cap_sentinel");
    wrk.create("data.csv", approx_cardinality_fixture(10_000, 2));

    let mut cmd = wrk.command("stats");
    cmd.arg("--cardinality")
        .arg("--cardinality-method")
        .arg("approx")
        .arg("--mode-cardinality-cap")
        .arg("100")
        .arg("--jobs")
        .arg("1")
        .arg("data.csv");

    let output = cmd.output().unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut lines = stdout.lines();
    let headers: Vec<&str> = lines.next().unwrap().split(',').collect();
    let row: Vec<&str> = lines.next().unwrap().split(',').collect();
    let card_str = row[headers.iter().position(|h| *h == "cardinality").unwrap()];
    assert!(
        !card_str.starts_with(">="),
        "approx cardinality should never emit '>=cap' sentinel, got: {card_str}"
    );
    let card: f64 = card_str.parse().expect("cardinality should be numeric");
    assert!(
        card > 5_000.0,
        "approx cardinality should reflect true ~10_000 unique values, got: {card}"
    );
}

#[test]
fn stats_cardinality_method_approx_with_infer_boolean_falls_back_to_exact() {
    // --infer-boolean needs cardinality == 2 to be exact, so run() forces exact mode
    // and emits a warning. The cardinality output for a known boolean column must be
    // exactly 2, with no '>=' sentinel and no approximation.
    let wrk = Workdir::new("stats_cardinality_method_approx_with_infer_boolean_falls_back");
    wrk.create(
        "data.csv",
        vec![
            svec!["flag"],
            svec!["yes"],
            svec!["no"],
            svec!["yes"],
            svec!["no"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-boolean")
        .arg("--cardinality-method")
        .arg("approx")
        .arg("--jobs")
        .arg("1")
        .arg("data.csv");

    let output = cmd.output().unwrap();
    assert!(
        output.status.success(),
        "stats command failed: stderr = {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut lines = stdout.lines();
    let headers: Vec<&str> = lines.next().unwrap().split(',').collect();
    let row: Vec<&str> = lines.next().unwrap().split(',').collect();
    let card: u64 = row[headers.iter().position(|h| *h == "cardinality").unwrap()]
        .parse()
        .unwrap();
    assert_eq!(card, 2, "boolean column should report exact cardinality 2");
    let typ = row[headers.iter().position(|h| *h == "type").unwrap()];
    assert_eq!(typ, "Boolean", "type should infer as Boolean, got: {typ}");
}

/// `field -> cardinality` from a `qsv stats` CSV whose field names hold no commas.
fn cardinality_by_field(stdout: &str) -> std::collections::HashMap<String, String> {
    let mut lines = stdout.lines();
    let headers: Vec<&str> = lines.next().unwrap().split(',').collect();
    let field_idx = headers.iter().position(|h| *h == "field").unwrap();
    let card_idx = headers.iter().position(|h| *h == "cardinality").unwrap();
    lines
        .map(|l| {
            let row: Vec<&str> = l.split(',').collect();
            (row[field_idx].to_string(), row[card_idx].to_string())
        })
        .collect()
}

// With modes computed and no --mode-cardinality-cap, the exact mode tracker sees every
// value, so its count is free. Approx used to build an HLL sketch on top of it and then
// OVERWRITE the exact count with the estimate - slower, and wrong: 5012 for 5000 here.
#[test]
fn stats_cardinality_method_approx_with_modes_reports_exact_count() {
    let wrk = Workdir::new("stats_cardinality_method_approx_with_modes_reports_exact_count");
    wrk.create("data.csv", approx_cardinality_fixture(5_000, 2));

    for mode_flag in ["--mode", "--everything"] {
        let mut cmd = wrk.command("stats");
        cmd.arg(mode_flag)
            .arg("--cardinality")
            .args(["--cardinality-method", "approx"])
            .args(["--jobs", "1"])
            .args(["--cache-threshold", "0"])
            .arg("data.csv");
        let got: String = wrk.stdout(&mut cmd);
        assert_eq!(
            cardinality_by_field(&got)["value"],
            "5000",
            "{mode_flag} + approx should report the exact tracker's count"
        );
    }
}

// HLL overestimates by ~1.5%: without a clamp, an all-unique 5000-row column reported a
// cardinality of 5012 and a uniqueness_ratio above 1. `cardinality == rowcount` is how
// downstream consumers recognise an all-unique column.
#[test]
fn stats_cardinality_method_approx_clamped_to_rowcount() {
    let wrk = Workdir::new("stats_cardinality_method_approx_clamped_to_rowcount");
    wrk.create("data.csv", approx_cardinality_fixture(5_000, 1));

    let mut cmd = wrk.command("stats");
    cmd.arg("--cardinality")
        .args(["--cardinality-method", "approx"])
        .args(["--jobs", "1"])
        .args(["--cache-threshold", "0"])
        .arg("data.csv");
    let got: String = wrk.stdout(&mut cmd);
    let card: u64 = cardinality_by_field(&got)["value"].parse().unwrap();
    assert!(
        card <= 5_000,
        "approx cardinality {card} exceeds the 5000-row count"
    );
}

// With a cap, the sketch is the fallback for columns whose tracker was dropped; a column
// that stayed under the cap still has its exact count and must report it.
#[test]
fn stats_cardinality_method_approx_with_cap_keeps_exact_for_surviving_trackers() {
    let wrk =
        Workdir::new("stats_cardinality_method_approx_with_cap_keeps_exact_for_surviving_trackers");
    let mut rows: Vec<Vec<String>> = vec![svec!["unique", "repeated"]];
    for i in 0..10_000 {
        rows.push(vec![format!("u{i}"), format!("r{}", i % 5_000)]);
    }
    wrk.create("data.csv", rows);

    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .args(["--cardinality-method", "approx"])
        .args(["--mode-cardinality-cap", "6000"])
        .args(["--jobs", "1"])
        .args(["--cache-threshold", "0"])
        .arg("data.csv");
    let got: String = wrk.stdout(&mut cmd);
    let cards = cardinality_by_field(&got);
    assert_eq!(
        cards["repeated"], "5000",
        "a tracker under the cap must report its exact count"
    );
    let unique: u64 = cards["unique"]
        .parse()
        .expect("a dropped tracker's column gets the HLL estimate, not a '>=' sentinel");
    assert!(
        (9_700..=10_000).contains(&unique),
        "dropped-tracker estimate {unique} should be near (and at most) 10000"
    );
}

#[test]
fn stats_cardinality_method_invalid_value_is_rejected() {
    let wrk = Workdir::new("stats_cardinality_method_invalid_value_is_rejected");
    wrk.create("data.csv", vec![svec!["value"], svec!["1"], svec!["2"]]);

    let mut cmd = wrk.command("stats");
    cmd.arg("--cardinality")
        .arg("--cardinality-method")
        .arg("bogus")
        .arg("data.csv");

    let output = cmd.output().unwrap();
    assert!(
        !output.status.success(),
        "should fail on invalid --cardinality-method value"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--cardinality-method") && stderr.contains("bogus"),
        "error should mention the bad flag and value, got: {stderr}"
    );
}

// --- big-endian platform-rejection tests ---------------------------------------------
//
// Apache DataSketches does not support big-endian targets, so the qsv source
// gates t-digest / HyperLogLog behind `#[cfg(not(target_endian = "big"))]`
// and `run()` rejects `--quantile-method approx` / `--cardinality-method approx`
// at the top of the command with a clear platform error message naming s390x.
// These tests are only compiled on big-endian targets; on little-endian they
// would always fail (the flags work normally there) and the existing
// `*_method_approx_*` tests already cover that path.
//
// Names intentionally avoid the `stats_*_method_approx_` prefix so the s390x
// CI `--skip` filters do not drop them.

#[cfg(target_endian = "big")]
#[test]
fn stats_big_endian_quantile_method_approx_rejected() {
    let wrk = Workdir::new("stats_big_endian_quantile_method_approx_rejected");
    wrk.create("data.csv", vec![svec!["value"], svec!["1"], svec!["2"]]);

    let mut cmd = wrk.command("stats");
    cmd.arg("--quartiles")
        .arg("--quantile-method")
        .arg("approx")
        .arg("data.csv");

    let output = cmd.output().unwrap();
    assert!(
        !output.status.success(),
        "--quantile-method approx should be rejected on big-endian"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--quantile-method approx")
            && stderr.contains("requires a little-endian target")
            && stderr.contains("s390x"),
        "error should name the flag, the platform constraint, and s390x; got: {stderr}"
    );
}

#[cfg(target_endian = "big")]
#[test]
fn stats_big_endian_cardinality_method_approx_rejected() {
    let wrk = Workdir::new("stats_big_endian_cardinality_method_approx_rejected");
    wrk.create("data.csv", vec![svec!["value"], svec!["1"], svec!["2"]]);

    let mut cmd = wrk.command("stats");
    cmd.arg("--cardinality")
        .arg("--cardinality-method")
        .arg("approx")
        .arg("data.csv");

    let output = cmd.output().unwrap();
    assert!(
        !output.status.success(),
        "--cardinality-method approx should be rejected on big-endian"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--cardinality-method approx")
            && stderr.contains("requires a little-endian target")
            && stderr.contains("s390x"),
        "error should name the flag, the platform constraint, and s390x; got: {stderr}"
    );
}

// Regression tests for issue #3855: when a column's inferred type widens to
// String mid-stream (e.g. --infer-dates Date→String, Integer→String,
// Float→String, DateTime→String), the string-level stats (min/max,
// min_length/max_length/sum_length/avg_length, stddev_length/variance_length/
// cv_length, sort_order/sortiness) must reflect ALL rows, not just the
// post-widen tail.

/// Helper: run `stats` on the given multi-column CSV, return the row for
/// `field_name` indexed by stats-output header.
fn widen_get_row(
    wrk: &Workdir,
    cmd: &mut process::Command,
    field_name: &str,
) -> std::collections::HashMap<String, String> {
    let mut rows: Vec<Vec<String>> = wrk.read_stdout(cmd);
    let headers = rows.remove(0);
    let row = rows
        .into_iter()
        .find(|r| r.first().map(String::as_str) == Some(field_name))
        .unwrap_or_else(|| panic!("no stats row for field {field_name}"));
    headers.into_iter().zip(row).collect()
}

#[test]
fn stats_widen_date_to_string_issue3855() {
    let wrk = Workdir::new("stats_widen_date_to_string_issue3855");
    wrk.create(
        "data.csv",
        vec![
            svec!["ID", "txt", "date1", "date2"],
            svec!["1", "abc", "2026-05-12", "2026-05-13"],
            svec!["2", "def", "2026-05-11", "NA"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-dates")
        .args(["--dates-whitelist", "all"])
        .arg("data.csv");

    let row = widen_get_row(&wrk, &mut cmd, "date2");
    assert_eq!(row.get("type").map(String::as_str), Some("String"));
    // lex min/max across the post-widen "NA" *and* the earlier "2026-05-13"
    assert_eq!(row.get("min").map(String::as_str), Some("2026-05-13"));
    assert_eq!(row.get("max").map(String::as_str), Some("NA"));
    assert_eq!(row.get("min_length").map(String::as_str), Some("2"));
    assert_eq!(row.get("max_length").map(String::as_str), Some("10"));
    assert_eq!(row.get("sum_length").map(String::as_str), Some("12"));
    assert_eq!(row.get("avg_length").map(String::as_str), Some("6"));
    // online_len-derived length distribution must include both samples
    // (lengths 10 and 2). If a regression re-gates `online_len.add` under
    // `t == TString`, only "NA" (length 2) would be added and these would
    // all become 0 (single-sample distribution).
    assert_eq!(row.get("stddev_length").map(String::as_str), Some("4"));
    assert_eq!(row.get("variance_length").map(String::as_str), Some("16"));
    assert_eq!(row.get("cv_length").map(String::as_str), Some("0.6667"));
    // sort_order is lexical (not chronological) once the column has widened
    // to String: "2026-05-13" < "NA" because digit '2' (0x32) < 'N' (0x4E).
    assert_eq!(row.get("sort_order").map(String::as_str), Some("Ascending"));
}

#[test]
fn stats_widen_integer_to_string_issue3855() {
    let wrk = Workdir::new("stats_widen_integer_to_string_issue3855");
    wrk.create(
        "data.csv",
        vec![svec!["ID", "mixed"], svec!["1", "1"], svec!["2", "abc"]],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv");

    let row = widen_get_row(&wrk, &mut cmd, "mixed");
    assert_eq!(row.get("type").map(String::as_str), Some("String"));
    // earlier "1" must contribute: lex min="1" (vs post-widen-only min="abc")
    assert_eq!(row.get("min").map(String::as_str), Some("1"));
    assert_eq!(row.get("max").map(String::as_str), Some("abc"));
    assert_eq!(row.get("min_length").map(String::as_str), Some("1"));
    assert_eq!(row.get("max_length").map(String::as_str), Some("3"));
    assert_eq!(row.get("sum_length").map(String::as_str), Some("4"));
    assert_eq!(row.get("avg_length").map(String::as_str), Some("2"));
    // online_len-derived length distribution over both samples (1 and 3).
    // Pre-fix regression would only see length 3 → stddev/variance/cv = 0.
    assert_eq!(row.get("stddev_length").map(String::as_str), Some("1"));
    assert_eq!(row.get("variance_length").map(String::as_str), Some("1"));
    assert_eq!(row.get("cv_length").map(String::as_str), Some("0.5"));
}

#[test]
fn stats_widen_float_to_string_issue3855() {
    let wrk = Workdir::new("stats_widen_float_to_string_issue3855");
    wrk.create(
        "data.csv",
        vec![svec!["ID", "mixed"], svec!["1", "1.5"], svec!["2", "abc"]],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv");

    let row = widen_get_row(&wrk, &mut cmd, "mixed");
    assert_eq!(row.get("type").map(String::as_str), Some("String"));
    // earlier "1.5" must contribute
    assert_eq!(row.get("min").map(String::as_str), Some("1.5"));
    assert_eq!(row.get("max").map(String::as_str), Some("abc"));
    assert_eq!(row.get("min_length").map(String::as_str), Some("3"));
    assert_eq!(row.get("max_length").map(String::as_str), Some("3"));
    assert_eq!(row.get("sum_length").map(String::as_str), Some("6"));
    assert_eq!(row.get("avg_length").map(String::as_str), Some("3"));
    // Both samples have equal length 3 → distribution stats are exactly 0
    // both pre-fix and post-fix here, but the sum_length=6 assertion above
    // already catches the regression for this case.
    assert_eq!(row.get("stddev_length").map(String::as_str), Some("0"));
    assert_eq!(row.get("variance_length").map(String::as_str), Some("0"));
    assert_eq!(row.get("cv_length").map(String::as_str), Some("0"));
}

#[test]
fn stats_widen_datetime_to_string_issue3855() {
    let wrk = Workdir::new("stats_widen_datetime_to_string_issue3855");
    wrk.create(
        "data.csv",
        vec![
            svec!["ID", "t"],
            svec!["1", "2026-05-12T10:00:00Z"],
            svec!["2", "oops"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-dates")
        .args(["--dates-whitelist", "all"])
        .arg("data.csv");

    let row = widen_get_row(&wrk, &mut cmd, "t");
    assert_eq!(row.get("type").map(String::as_str), Some("String"));
    // earlier datetime contributes to lex/length stats
    assert_eq!(
        row.get("min").map(String::as_str),
        Some("2026-05-12T10:00:00Z")
    );
    assert_eq!(row.get("max").map(String::as_str), Some("oops"));
    assert_eq!(row.get("min_length").map(String::as_str), Some("4"));
    assert_eq!(row.get("max_length").map(String::as_str), Some("20"));
    assert_eq!(row.get("sum_length").map(String::as_str), Some("24"));
    assert_eq!(row.get("avg_length").map(String::as_str), Some("12"));
    // online_len-derived length distribution over both samples (20 and 4).
    // Pre-fix regression would only see length 4 → stddev/variance/cv = 0.
    assert_eq!(row.get("stddev_length").map(String::as_str), Some("8"));
    assert_eq!(row.get("variance_length").map(String::as_str), Some("64"));
    assert_eq!(row.get("cv_length").map(String::as_str), Some("0.6667"));
}

#[test]
fn stats_widen_no_regression_pure_integer_issue3855() {
    // Sanity: a pure-Integer column (no widening) must still emit empty
    // length-stat fields — confirms the show(TString) gating still skips
    // length-stat emission for non-String final types.
    let wrk = Workdir::new("stats_widen_no_regression_pure_integer_issue3855");
    wrk.create(
        "data.csv",
        vec![
            svec!["ID", "nums"],
            svec!["1", "10"],
            svec!["2", "20"],
            svec!["3", "30"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv");

    let row = widen_get_row(&wrk, &mut cmd, "nums");
    assert_eq!(row.get("type").map(String::as_str), Some("Integer"));
    assert_eq!(row.get("min_length").map(String::as_str), Some(""));
    assert_eq!(row.get("max_length").map(String::as_str), Some(""));
    assert_eq!(row.get("sum_length").map(String::as_str), Some(""));
    assert_eq!(row.get("avg_length").map(String::as_str), Some(""));
    // show() gates these on final typ == TString, so pure-Integer columns
    // emit empty fields even though the trackers now collect data.
    assert_eq!(row.get("stddev_length").map(String::as_str), Some(""));
    assert_eq!(row.get("variance_length").map(String::as_str), Some(""));
    assert_eq!(row.get("cv_length").map(String::as_str), Some(""));
}

// issue #1417 regression: `stats` checks `rconfig.format_error` directly (ignoring
// skip_format_check). An explicit QSV_SKIP_FORMAT_CHECK opt-out must therefore not
// leave a format_error set on a failed `.zip` conversion, so the bad zip is read as
// raw bytes instead of being rejected.
#[test]
fn stats_invalid_zip_with_skip_format_check_does_not_error() {
    let wrk = Workdir::new("stats_invalid_zip_with_skip_format_check_does_not_error");
    wrk.create_from_string("bad.zip", "header\nvalue\n");
    let mut cmd = wrk.command("stats");
    cmd.env("QSV_SKIP_FORMAT_CHECK", "1").arg("bad.zip");
    wrk.assert_success(&mut cmd);
}

#[test]
fn stats_string_max_length_multibyte_utf8() {
    // Regression: QSV_STATS_STRING_MAX_LENGTH truncated min/max by slicing at a raw byte
    // index, which panics when that index lands inside a multibyte character.
    let wrk = Workdir::new("stats_string_max_length_multibyte_utf8");
    wrk.create(
        "data.csv",
        vec![svec!["jp"], svec!["日本語テキスト"], svec!["zzz"]],
    );

    // 4 falls inside the 3-byte "日" / "本" boundary - the panic case
    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv").env("QSV_STATS_STRING_MAX_LENGTH", "4");

    // on_success: the regression being guarded is a panic, so a clean exit is as much
    // the assertion as the truncated value itself
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);

    // field,type,is_ascii,sum,min,max -> max is index 5
    let mut max_value = String::new();
    for row in &got {
        if !row.is_empty() && row[0] == "jp" && row.len() > 5 {
            max_value = row[5].clone();
            break;
        }
    }

    // truncated on a char boundary at or below 4 bytes, not mid-character
    assert_eq!(max_value, "日...");
}

#[test]
fn stats_integer_range_no_i64_overflow() {
    // Regression: range was computed as max - min in i64, which overflows for a column
    // spanning more than i64::MAX - panicking under overflow-checks and wrapping to -1
    // in release builds. It is now computed in i128.
    let wrk = Workdir::new("stats_integer_range_no_i64_overflow");
    wrk.create(
        "data.csv",
        vec![
            svec!["n"],
            svec!["-9223372036854775808"],
            svec!["9223372036854775807"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("data.csv");

    // on_success: the regression being guarded is an overflow panic, so a clean exit is
    // as much the assertion as the range value itself
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);

    // field,type,is_ascii,sum,min,max,range -> range is index 6
    let mut range_value = String::new();
    for row in &got {
        if !row.is_empty() && row[0] == "n" && row.len() > 6 {
            range_value = row[6].clone();
            break;
        }
    }

    assert_eq!(range_value, "18446744073709551615");
}

// Regression (F4): an args-changed recompute must delete the stats cache SIDECAR along
// with the stats CSV. Leaving the sidecar behind let the next run validate against it and
// trust it, serving stats computed with entirely different args as if they matched.
#[test]
fn stats_cache_sidecar_deleted_with_stats_csv() {
    let wrk = Workdir::new("stats_cache_sidecar_deleted_with_stats_csv");
    wrk.create(
        "poison.csv",
        vec![
            svec!["id", "name", "when"],
            svec!["1", "alpha", "2020-01-15"],
            svec!["2", "beta", "2021-06-30"],
            svec!["3", "gamma", "2019-03-04"],
        ],
    );

    // 1. cache an --everything run (-c 1 forces cache creation)
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything").args(["-c", "1"]).arg("poison.csv");
    wrk.assert_success(&mut cmd);
    assert!(
        wrk.path("poison.stats.csv.json").exists(),
        "setup failed: --everything sidecar was not created"
    );

    // 2. recompute with DIFFERENT args, below the cache threshold. The stale --everything sidecar
    //    must not survive the recompute.
    let mut cmd = wrk.command("stats");
    cmd.arg("--typesonly").arg("poison.csv");
    wrk.assert_success(&mut cmd);
    assert!(
        !wrk.path("poison.stats.csv.json").exists(),
        "stale --everything sidecar survived an args-changed recompute"
    );

    // 3. --everything must be genuinely recomputed, NOT served from the typesonly cache
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything").arg("poison.csv");
    let got: String = wrk.stdout_on_success(&mut cmd);
    let header = got.lines().next().unwrap_or_default();
    assert!(
        header.contains("cardinality") && header.contains("percentiles"),
        "--typesonly output was served as --everything; header was: {header}"
    );
}

// Regression (F4, lone-sidecar variant): every recompute path that drops the cache pair is
// gated on the stats CSV existing, so a sidecar whose CSV was removed externally (or by an
// interrupted run) was never inspected and never cleaned - and still poisoned the next run.
#[test]
fn stats_cache_lone_sidecar_not_trusted() {
    let wrk = Workdir::new("stats_cache_lone_sidecar_not_trusted");
    wrk.create(
        "lone.csv",
        vec![
            svec!["id", "name", "when"],
            svec!["1", "alpha", "2020-01-15"],
            svec!["2", "beta", "2021-06-30"],
            svec!["3", "gamma", "2019-03-04"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--everything").args(["-c", "1"]).arg("lone.csv");
    wrk.assert_success(&mut cmd);

    // remove ONLY the stats CSV, leaving the --everything sidecar orphaned
    std::fs::remove_file(wrk.path("lone.stats.csv")).unwrap();
    assert!(wrk.path("lone.stats.csv.json").exists());

    // a --typesonly recompute installs a new stats CSV; the orphaned sidecar describes
    // --everything and must not be left standing in front of it
    let mut cmd = wrk.command("stats");
    cmd.arg("--typesonly").arg("lone.csv");
    wrk.assert_success(&mut cmd);
    assert!(
        !wrk.path("lone.stats.csv.json").exists(),
        "orphaned --everything sidecar survived in front of freshly installed stats"
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--everything").arg("lone.csv");
    let got: String = wrk.stdout_on_success(&mut cmd);
    let header = got.lines().next().unwrap_or_default();
    assert!(
        header.contains("cardinality") && header.contains("percentiles"),
        "--typesonly output was served as --everything; header was: {header}"
    );
}

// Regression (F4, --force variant): --force skips cache validation entirely, so it used to
// reinstall a freshly computed stats CSV while the previous run's sidecar stayed put.
#[test]
fn stats_cache_force_drops_stale_sidecar() {
    let wrk = Workdir::new("stats_cache_force_drops_stale_sidecar");
    wrk.create(
        "forced.csv",
        vec![
            svec!["id", "name", "when"],
            svec!["1", "alpha", "2020-01-15"],
            svec!["2", "beta", "2021-06-30"],
            svec!["3", "gamma", "2019-03-04"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--everything").args(["-c", "1"]).arg("forced.csv");
    wrk.assert_success(&mut cmd);
    assert!(wrk.path("forced.stats.csv.json").exists());

    let mut cmd = wrk.command("stats");
    cmd.arg("--typesonly").arg("--force").arg("forced.csv");
    wrk.assert_success(&mut cmd);
    assert!(
        !wrk.path("forced.stats.csv.json").exists(),
        "--force recomputed but left the previous run's sidecar in place"
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--everything").arg("forced.csv");
    let got: String = wrk.stdout_on_success(&mut cmd);
    let header = got.lines().next().unwrap_or_default();
    assert!(
        header.contains("cardinality") && header.contains("percentiles"),
        "--typesonly output was served as --everything; header was: {header}"
    );
}

// Regression (F6): the --everything cache-reuse arm compares an itemized list of flags and
// omitted the three METHOD flags, which change the VALUES produced (approx quantiles via
// t-digest, approx cardinality via HLL, mode/antimode suppressed above the cap). An exact
// run could therefore be served an approximate cache.
#[test]
fn stats_cache_not_reused_when_cardinality_method_differs() {
    use serde_json::Value;

    let wrk = Workdir::new("stats_cache_not_reused_when_cardinality_method_differs");
    let mut rows: Vec<Vec<String>> = vec![vec!["id".to_string(), "v".to_string()]];
    for i in 0..500 {
        rows.push(vec![i.to_string(), (i % 97).to_string()]);
    }
    wrk.create("cm.csv", rows);

    // build an --everything cache with APPROX cardinality
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .args(["--cardinality-method", "approx"])
        .args(["-c", "1"])
        .arg("cm.csv");
    wrk.assert_success(&mut cmd);

    let sidecar = wrk.path("cm.stats.csv.json");
    let json: Value = serde_json::from_str(&std::fs::read_to_string(&sidecar).unwrap()).unwrap();
    assert_eq!(json["flag_cardinality_method"], "approx", "setup failed");

    // an EXACT --everything run must not reuse it. If it recomputes, the sidecar is
    // rewritten and records the exact method; if it wrongly reuses, the sidecar is
    // untouched and still says "approx".
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything").args(["-c", "1"]).arg("cm.csv");
    wrk.assert_success(&mut cmd);

    let json: Value = serde_json::from_str(&std::fs::read_to_string(&sidecar).unwrap()).unwrap();
    assert_eq!(
        json["flag_cardinality_method"], "exact",
        "an exact --everything run was served the approx-cardinality cache"
    );
}

// Regression (F5): cache validity was effectively mtime-only, so any mtime-preserving
// content replacement (cp -p, tar -x, git checkout, rsync -t) silently served the PREVIOUS
// file's statistics. The recorded filesize is now compared too.
//
// NOTE: the sidecar's blake3 `hash` cannot close this - it fingerprints the stats OUTPUT,
// not the input file, so verifying it would require recomputing the stats being reused.
#[test]
fn stats_cache_invalidated_by_same_mtime_content_swap() {
    let wrk = Workdir::new("stats_cache_invalidated_by_same_mtime_content_swap");
    wrk.create(
        "swap.csv",
        vec![
            svec!["id", "v"],
            svec!["1", "100"],
            svec!["2", "200"],
            svec!["3", "300"],
        ],
    );
    let input = wrk.path("swap.csv");

    let mut cmd = wrk.command("stats");
    cmd.args(["-c", "1"]).arg("swap.csv");
    let first: String = wrk.stdout_on_success(&mut cmd);
    assert!(first.contains("600"), "setup: sum of v should be 600");

    // preserve the ORIGINAL mtime across a content change, exactly as `cp -p` would
    let meta = std::fs::metadata(&input).unwrap();
    let times = std::fs::FileTimes::new()
        .set_accessed(meta.accessed().unwrap())
        .set_modified(meta.modified().unwrap());
    std::fs::write(&input, "id,v\n9,7\n").unwrap();
    std::fs::File::options()
        .write(true)
        .open(&input)
        .unwrap()
        .set_times(times)
        .unwrap();

    // the cached stats describe the OLD content; they must not be served
    let mut cmd = wrk.command("stats");
    cmd.args(["-c", "1"]).arg("swap.csv");
    let second: String = wrk.stdout_on_success(&mut cmd);
    assert!(
        second.contains(",7,") || second.contains(",7\n") || second.ends_with(",7"),
        "stale pre-swap stats were served after an mtime-preserving replacement:\n{second}"
    );
    assert!(
        !second.contains("600"),
        "stale pre-swap stats were served after an mtime-preserving replacement:\n{second}"
    );
}

// Regression: `.stats.csv.data.jsonl` is a THIRD cache file that no invalidation path touches,
// and get_stats_records judges it current by mtime against the INPUT -- which a recompute never
// modifies. So a recompute that refreshes stats.csv and its sidecar but does not pass
// --stats-jsonl left the JSONL describing the PREVIOUS run's args, and consumers ate it.
//
// It is deliberately NOT deleted: `moarstats` writes this file from its extended stats and
// writes no sidecar, so deleting (or blindly regenerating) it would discard a richer cache.
// Instead, a JSONL older than the sidecar beside it is treated as stale.
//
// NOTE: the column is named "when" on purpose -- it matches none of schema's --dates-whitelist
// patterns (date,time,due,open,close,created), so schema's own regeneration types it String.
// That is what makes the Date -> String transition observable.
#[cfg(any(feature = "feature_capable", feature = "lite"))]
#[test]
fn stats_jsonl_cache_not_served_after_recompute() {
    let wrk = Workdir::new("stats_jsonl_cache_not_served_after_recompute");
    wrk.create(
        "jl.csv",
        vec![
            svec!["id", "when"],
            svec!["1", "2020-01-15"],
            svec!["2", "2021-06-30"],
            svec!["3", "2019-03-04"],
        ],
    );

    // 1. build a date-inferred JSONL cache
    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-dates")
        .arg("--cardinality")
        .arg("--stats-jsonl")
        .args(["-c", "1"])
        .arg("jl.csv");
    wrk.assert_success(&mut cmd);

    let jsonl = wrk.path("jl.stats.csv.data.jsonl");
    let before = std::fs::read_to_string(&jsonl).unwrap();
    assert!(
        before.contains("\"Date\""),
        "setup: jsonl should infer dates"
    );

    // 2. recompute WITHOUT --infer-dates and WITHOUT --stats-jsonl: stats.csv and the sidecar are
    //    refreshed, the JSONL is left untouched and now contradicts them
    let mut cmd = wrk.command("stats");
    cmd.arg("--cardinality").args(["-c", "1"]).arg("jl.csv");
    wrk.assert_success(&mut cmd);

    // 3. a consumer must not be served the stale JSONL
    let mut cmd = wrk.command("schema");
    cmd.arg("jl.csv");
    wrk.assert_success(&mut cmd);

    let after = std::fs::read_to_string(&jsonl).unwrap();
    assert!(
        !after.contains("\"Date\""),
        "consumer was served the stale date-inferred stats jsonl:\n{after}"
    );
}

// Regression (F8): `frequency` auto-builds its stats cache with `stats --cardinality
// --stats-jsonl` and NO --infer-dates, so every date column is typed String. That cache is
// keyed only by input path and mtime, so a later `qsv schema` on the same unchanged file reused
// it and emitted `string` for genuine date columns -- disagreeing with what schema produces on a
// cold cache, and contradicting tojsonl's usage text, which promises reuse only of caches built
// with --cardinality AND --infer-dates.
#[cfg(any(feature = "feature_capable", feature = "lite"))]
#[test]
fn stats_date_blind_frequency_cache_not_reused_by_schema() {
    let wrk = Workdir::new("stats_date_blind_frequency_cache_not_reused_by_schema");
    wrk.create(
        "fd.csv",
        vec![
            svec!["id", "open_dt"],
            svec!["1", "2020-01-15"],
            svec!["2", "2021-06-30"],
            svec!["3", "2019-03-04"],
        ],
    );

    let mut cmd = wrk.command("frequency");
    cmd.arg("fd.csv");
    wrk.assert_success(&mut cmd);

    let jsonl = wrk.path("fd.stats.csv.data.jsonl");
    let before = std::fs::read_to_string(&jsonl).unwrap();
    assert!(
        !before.contains("\"Date\""),
        "setup: frequency's cache should be date-blind:\n{before}"
    );

    // schema infers dates; it must not be served frequency's date-blind cache
    let mut cmd = wrk.command("schema");
    cmd.arg("fd.csv");
    wrk.assert_success(&mut cmd);

    let after = std::fs::read_to_string(&jsonl).unwrap();
    assert!(
        after.contains("\"Date\""),
        "schema reused frequency's date-blind stats cache:\n{after}"
    );
}

// Regression: `stats_headers()` re-derived the MAD column as `flag_mad || everything`, while
// which_stats() turns MAD off for --quantile-method approx (a t-digest cannot compute
// median(|x - median|)). The header therefore advertised a "mad" column that records did not
// carry, and the csv writer rejects the arity change -- so
// `qsv stats --everything --quantile-method approx` died with
// "found record with 48 fields, but the previous record has 49 fields", exit 1 and no output.
//
// Needs enough rows to reach the write; a handful of rows does not trip it.
#[test]
fn stats_everything_approx_quantiles_header_matches_records() {
    let wrk = Workdir::new("stats_everything_approx_quantiles_header_matches_records");
    let mut rows: Vec<Vec<String>> = vec![vec!["id".to_string(), "v".to_string()]];
    for i in 0..5000 {
        rows.push(vec![i.to_string(), ((i * 7919) % 9973).to_string()]);
    }
    wrk.create("aq.csv", rows);

    let mut cmd = wrk.command("stats");
    cmd.arg("--everything")
        .args(["--quantile-method", "approx"])
        .arg("aq.csv");
    // read_stdout_on_success asserts a clean exit, which is most of the point here
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);

    assert!(
        got.len() > 1,
        "expected a header and at least one stats row"
    );
    let header = &got[0];
    for (i, row) in got.iter().enumerate().skip(1) {
        assert_eq!(
            header.len(),
            row.len(),
            "header/record arity mismatch on row {i}"
        );
    }
    assert!(
        !header.iter().any(|h| h == "mad"),
        "approx quantiles cannot compute MAD, so no mad column should be advertised"
    );
}

// Regression: the stats subprocess folds QSV_PREFER_DMY into flag_prefer_dmy (stats.rs), so a
// sidecar written under that env var records prefer_dmy=true -- while consumers that build
// SchemaArgs literally (frequency, joinp, pivotp, sample) hardcode flag_prefer_dmy: false.
// Comparing the raw flag made every such run mismatch its own freshly written cache and
// regenerate it, on every invocation, forever.
#[test]
fn stats_cache_no_dmy_churn_under_prefer_dmy_envvar() {
    let wrk = Workdir::new("stats_cache_no_dmy_churn_under_prefer_dmy_envvar");
    wrk.create(
        "dmy.csv",
        vec![
            svec!["id", "open_dt"],
            svec!["1", "2020-01-15"],
            svec!["2", "2021-06-30"],
            svec!["3", "2019-03-04"],
        ],
    );

    let mut cmd = wrk.command("frequency");
    cmd.env("QSV_PREFER_DMY", "1").arg("dmy.csv");
    wrk.assert_success(&mut cmd);

    let jsonl = wrk.path("dmy.stats.csv.data.jsonl");
    let first = std::fs::metadata(&jsonl).unwrap().modified().unwrap();

    // a second identical run must REUSE the cache it just wrote
    let mut cmd = wrk.command("frequency");
    cmd.env("QSV_PREFER_DMY", "1").arg("dmy.csv");
    wrk.assert_success(&mut cmd);

    let second = std::fs::metadata(&jsonl).unwrap().modified().unwrap();
    assert_eq!(
        first, second,
        "the stats cache was regenerated on an identical second run - QSV_PREFER_DMY makes the \
         cache permanently self-conflicting"
    );
}

// Regression: `stats` compares the recorded filesize before reusing its CSV cache, but cache
// CONSUMERS read the .stats.csv.data.jsonl through get_stats_records, which judged it by mtime
// and parsing options only. The same mtime-preserving replacement that `stats` correctly rejects
// therefore still served consumers the PREVIOUS file's statistics.
#[cfg(any(feature = "feature_capable", feature = "lite"))]
#[test]
fn stats_jsonl_cache_rejected_after_same_mtime_content_swap() {
    let wrk = Workdir::new("stats_jsonl_cache_rejected_after_same_mtime_content_swap");
    wrk.create(
        "sz.csv",
        vec![
            svec!["id", "v"],
            svec!["1", "100"],
            svec!["2", "200"],
            svec!["3", "300"],
        ],
    );
    let input = wrk.path("sz.csv");

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-dates")
        .arg("--cardinality")
        .arg("--stats-jsonl")
        .args(["-c", "1"])
        .arg("sz.csv");
    wrk.assert_success(&mut cmd);

    let jsonl = wrk.path("sz.stats.csv.data.jsonl");
    assert!(
        std::fs::read_to_string(&jsonl).unwrap().contains("600"),
        "setup: sum of v should be 600"
    );

    // replace the content but keep the original mtime, exactly as `cp -p` would
    let meta = std::fs::metadata(&input).unwrap();
    let times = std::fs::FileTimes::new()
        .set_accessed(meta.accessed().unwrap())
        .set_modified(meta.modified().unwrap());
    std::fs::write(&input, "id,v\n9,7\n").unwrap();
    std::fs::File::options()
        .write(true)
        .open(&input)
        .unwrap()
        .set_times(times)
        .unwrap();

    // a consumer must not be served the pre-swap stats
    let mut cmd = wrk.command("schema");
    cmd.arg("sz.csv");
    wrk.assert_success(&mut cmd);

    let after = std::fs::read_to_string(&jsonl).unwrap();
    assert!(
        !after.contains("600"),
        "consumer was served pre-swap stats after an mtime-preserving replacement:\n{after}"
    );
}

// Regression (R1): --stats-jsonl was a silent no-op on a warm cache hit. The .data.jsonl is
// written only inside the compute-and-cache branch, and StatsArgs has no flag_stats_jsonl field,
// so the args comparison passes and compute_stats stays false -- meaning the flag documented as
// preemptively creating that file for the "smart" commands created nothing at all.
#[test]
fn stats_jsonl_flag_creates_the_sidecar_on_a_cache_hit() {
    let wrk = Workdir::new("stats_jsonl_flag_creates_the_sidecar_on_a_cache_hit");
    wrk.create(
        "warm.csv",
        vec![
            svec!["id", "v"],
            svec!["1", "10"],
            svec!["2", "20"],
            svec!["3", "30"],
        ],
    );

    // build a valid cache WITHOUT --stats-jsonl
    let mut cmd = wrk.command("stats");
    cmd.args(["-c", "1"]).arg("warm.csv");
    wrk.assert_success(&mut cmd);
    assert!(
        !wrk.path("warm.stats.csv.data.jsonl").exists(),
        "setup: no jsonl should exist yet"
    );

    // same args plus --stats-jsonl: a cache hit, but the file must still be produced
    let mut cmd = wrk.command("stats");
    cmd.args(["-c", "1"]).arg("--stats-jsonl").arg("warm.csv");
    wrk.assert_success(&mut cmd);

    assert!(
        wrk.path("warm.stats.csv.data.jsonl").exists(),
        "--stats-jsonl produced no .data.jsonl on a warm cache hit"
    );
}

// Regression: `median` is a type-dependent RENDERING -- numeric for a numeric column, an RFC3339
// string for a Date one -- so typing it JsonTypes::Float made the CSV-to-JSON conversion coerce
// date medians to 0.0, silently corrupting them in the stats cache.
//
// This asserts the SERIALIZATION half only. That `median` survives DESERIALIZATION into
// StatsData (the R12 drop it was added for) is covered by the in-crate unit test
// util::tests::statsdata_carries_every_column_stats_emits -- tests/ is a separate binary and
// cannot reach StatsData. Verified the split is needed: with StatsData::median deleted, this
// test still passes.
#[test]
fn stats_median_column_not_coerced_for_date_columns() {
    let wrk = Workdir::new("stats_median_column_not_coerced_for_date_columns");
    wrk.create(
        "med.csv",
        vec![
            svec!["id", "open_dt"],
            svec!["1", "2020-01-15"],
            svec!["2", "2021-06-30"],
            svec!["3", "2019-03-04"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-dates")
        .arg("--median")
        .arg("--stats-jsonl")
        .args(["-c", "1"])
        .arg("med.csv");
    wrk.assert_success(&mut cmd);

    let jsonl = std::fs::read_to_string(wrk.path("med.stats.csv.data.jsonl")).unwrap();
    let rows: Vec<serde_json::Value> = jsonl
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();

    // present at all - it used to be dropped entirely
    let numeric = rows[0]
        .get("median")
        .expect("no median key for the id column");
    assert_eq!(
        numeric.as_str(),
        Some("2"),
        "numeric median was not preserved"
    );

    // and LOSSLESS for a Date column. median is a type-dependent RENDERING, like min/max:
    // typing it Float made the JSON conversion coerce the RFC3339 string to 0.0, silently
    // corrupting date medians.
    let date = rows[1]
        .get("median")
        .expect("no median key for the date column");
    assert_eq!(
        date.as_str(),
        Some("2020-01-15"),
        "date median was corrupted in the stats jsonl: {date}"
    );
}

// Regression: on a warm cache hit, --stats-jsonl only created the jsonl when ABSENT, so a jsonl
// left behind by an earlier run -- one that PREDATES the sidecar beside it, because a later run
// refreshed stats.csv/.json without --stats-jsonl -- was preserved rather than refreshed. A flag
// whose whole purpose is to produce a current cache handed back a stale one.
#[test]
fn stats_jsonl_flag_refreshes_a_jsonl_older_than_the_sidecar() {
    let wrk = Workdir::new("stats_jsonl_flag_refreshes_a_jsonl_older_than_the_sidecar");
    wrk.create(
        "stale.csv",
        vec![
            svec!["id", "v"],
            svec!["1", "10"],
            svec!["2", "20"],
            svec!["3", "30"],
        ],
    );

    // 1. cache WITH a jsonl
    let mut cmd = wrk.command("stats");
    cmd.args(["-c", "1"])
        .arg("--cardinality")
        .arg("--stats-jsonl")
        .arg("stale.csv");
    wrk.assert_success(&mut cmd);
    let jsonl = wrk.path("stale.stats.csv.data.jsonl");

    // 2. different args, no --stats-jsonl: refreshes stats.csv + sidecar, leaves the jsonl behind
    let mut cmd = wrk.command("stats");
    cmd.args(["-c", "1"]).arg("stale.csv");
    wrk.assert_success(&mut cmd);

    // Force the jsonl clearly OLDER than the sidecar rather than relying on two real writes
    // landing in strict order - a filesystem with coarse timestamp resolution can give them the
    // same mtime and fail this test even when the implementation is correct.
    let sidecar_mtime = std::fs::metadata(wrk.path("stale.stats.csv.json"))
        .unwrap()
        .modified()
        .unwrap();
    let forced = sidecar_mtime - std::time::Duration::from_secs(10);
    std::fs::File::options()
        .write(true)
        .open(&jsonl)
        .unwrap()
        .set_times(
            std::fs::FileTimes::new()
                .set_accessed(forced)
                .set_modified(forced),
        )
        .unwrap();

    let before = std::fs::metadata(&jsonl).unwrap().modified().unwrap();
    assert!(
        sidecar_mtime > before,
        "setup: the sidecar should now be newer than the jsonl"
    );

    // 3. asking for a current jsonl must refresh the stale one
    let mut cmd = wrk.command("stats");
    cmd.args(["-c", "1"]).arg("--stats-jsonl").arg("stale.csv");
    wrk.assert_success(&mut cmd);

    let after = std::fs::metadata(&jsonl).unwrap().modified().unwrap();
    assert!(
        after > before,
        "--stats-jsonl preserved a jsonl that predates the stats cache beside it"
    );
}

#[test]
fn stats_autoindex_cleanup_removes_a_non_csv_index() {
    // A negative --cache-threshold sets the autoindex size; one ending in 5 also asks for the
    // autoindex and the stats cache to be deleted afterwards. The cleanup built the path with
    // `with_extension("csv.idx")`, which REPLACES the input's extension, so a `.tsv` input's
    // autoindex (written by util::idx_path as `data.tsv.idx`) was looked for at `data.csv.idx`
    // and survived. remove_file only log::warn!s on failure, so the leak was silent - which is
    // why this asserts on the FILESYSTEM rather than on output or exit code.
    let wrk = Workdir::new("stats_autoindex_cleanup_tsv");

    // must exceed the autoindex size below (105 bytes) for an index to be created at all
    let mut rows = vec![svec!["a", "b"]];
    for i in 0..200 {
        rows.push(vec![i.to_string(), (i * 2).to_string()]);
    }
    wrk.create_with_delim("idxclean.tsv", rows.clone(), b'\t');
    wrk.create("idxclean.csv", rows);

    for input in ["idxclean.tsv", "idxclean.csv"] {
        let mut cmd = wrk.command("stats");
        cmd.arg("-E").args(["--cache-threshold", "-105"]).arg(input);
        wrk.assert_success(&mut cmd);

        let leaked = wrk.path(&format!("{input}.idx"));
        assert!(
            !leaked.exists(),
            "the autoindex for `{input}` survived the cleanup that --cache-threshold -105 asked \
             for: {leaked:?}"
        );
    }
}

#[test]
fn stats_dates_whitelist_ignores_empty_tokens() {
    // `"".contains("")` is always true, so a single stray empty token in --dates-whitelist made
    // EVERY column match and silently turned the whitelist into "all" - the exact false positive
    // the docs warn about for "all". A trailing comma is the easy way to get one.
    let wrk = Workdir::new("stats_dates_whitelist_empty_token");
    wrk.create(
        "wl.csv",
        vec![
            svec!["date_col", "note"],
            svec!["2020-01-15", "2019-05-05"],
            svec!["2021-03-01", "2018-07-07"],
        ],
    );

    let typ = |whitelist: &str, run: &str| -> Vec<String> {
        let mut cmd = wrk.command("stats");
        cmd.arg("--force")
            .arg("--infer-dates")
            .args(["--dates-whitelist", whitelist])
            .args(["--output", wrk.path(run).to_str().unwrap()])
            .arg("wl.csv");
        wrk.assert_success(&mut cmd);
        let out = std::fs::read_to_string(wrk.path(run)).unwrap();
        let mut hdrs = out.lines().next().unwrap().split(',');
        let type_idx = hdrs.position(|h| h == "type").unwrap();
        out.lines()
            .skip(1)
            .map(|l| l.split(',').nth(type_idx).unwrap_or_default().to_string())
            .collect()
    };

    // `note` holds date-like strings but is NOT whitelisted, so it must stay a String
    assert_eq!(typ("date", "a.csv"), vec!["Date", "String"]);

    // the trailing comma must not change that
    assert_eq!(
        typ("date,", "b.csv"),
        vec!["Date", "String"],
        "an empty --dates-whitelist token silently enabled date inference on every column"
    );

    // and "all" must still mean all
    assert_eq!(typ("all", "c.csv"), vec!["Date", "Date"]);
}

#[test]
fn stats_nan_weight_defaults_to_one_instead_of_poisoning() {
    // fast_float2 parses "NaN" and "inf" SUCCESSFULLY, so the `unwrap_or(1.0)` fallback never
    // fired for them. NaN then slipped past add_weighted's `w <= 0.0` guard (every NaN
    // comparison is false) and poisoned sum_weights/weighted_mean permanently, so the whole
    // column's weighted mean/sem/stddev/variance/cv came out NaN - while the sibling guards
    // (`weight > 0.0`) silently DROPPED the same row from total_weight and the weighted
    // quantiles. One cell made the moments and the quantiles disagree.
    //
    // The documented contract is "missing or non-numeric weights default to 1.0", so the fix is
    // pinned against a reference file with an explicit 1.0 in place of the bad cell.
    let wrk = Workdir::new("stats_nan_weight");

    let run = |file: &str, rows: Vec<Vec<String>>, out: &str| -> Vec<String> {
        wrk.create(file, rows);
        let mut cmd = wrk.command("stats");
        cmd.arg("--force")
            .args(["--weight", "w"])
            .arg("--everything")
            .args(["--output", wrk.path(out).to_str().unwrap()])
            .arg(file);
        wrk.assert_success(&mut cmd);
        let text = std::fs::read_to_string(wrk.path(out)).unwrap();
        let hdrs: Vec<&str> = text.lines().next().unwrap().split(',').collect();
        let row: Vec<&str> = text.lines().nth(1).unwrap().split(',').collect();
        [
            "mean",
            "stddev",
            "variance",
            "cv",
            "sem",
            "q1",
            "q2_median",
            "q3",
        ]
        .iter()
        .map(|k| {
            let i = hdrs.iter().position(|h| h == k).unwrap();
            row.get(i).unwrap_or(&"").to_string()
        })
        .collect()
    };

    let nan_weighted = run(
        "nanw.csv",
        vec![
            svec!["v", "w"],
            svec!["10", "1"],
            svec!["20", "NaN"],
            svec!["30", "2"],
        ],
        "nan.csv",
    );
    let reference = run(
        "refw.csv",
        vec![
            svec!["v", "w"],
            svec!["10", "1"],
            svec!["20", "1"],
            svec!["30", "2"],
        ],
        "ref.csv",
    );

    assert_eq!(
        nan_weighted, reference,
        "a NaN weight must behave exactly like the documented 1.0 default, for the moments AND \
         the quantiles"
    );
    assert!(
        !nan_weighted[0].is_empty() && nan_weighted[0] != "NaN",
        "the weighted mean must be a real number, got {:?}",
        nan_weighted[0]
    );

    // "inf" is non-finite too and must take the same path
    let inf_weighted = run(
        "infw.csv",
        vec![
            svec!["v", "w"],
            svec!["10", "1"],
            svec!["20", "inf"],
            svec!["30", "2"],
        ],
        "inf.csv",
    );
    assert_eq!(
        inf_weighted, reference,
        "an infinite weight must also fall back to 1.0"
    );
}

#[test]
fn stats_percentile_list_rejects_out_of_range_and_non_numeric() {
    // `to_record` casts each token `as u8` (SATURATING) while the output label keeps the
    // original string, so out-of-range and non-numeric tokens produced nonsense with exit 0:
    //   150 -> rank exceeds total weight, emitting the pre-filled default as "150: 0"
    //   nan -> saturating cast to 0, emitting p0 under a "nan" label
    //   -5  -> likewise
    //   0   -> p0 is not a percentile
    // Only `fast_float2::parse().is_ok()` was checked, which accepts every one of them.
    let wrk = Workdir::new("stats_percentile_list_range");
    let mut rows = vec![svec!["n"]];
    for i in 1..=100 {
        rows.push(vec![i.to_string()]);
    }
    wrk.create("pct.csv", rows);

    for bad in ["150", "nan", "inf", "-5", "0", "101", "5,,10", "5,abc"] {
        let mut cmd = wrk.command("stats");
        cmd.arg("--force")
            .arg("--percentiles")
            .args(["--percentile-list", bad])
            .arg("pct.csv");
        wrk.assert_err(&mut cmd);
    }

    // in-range values keep working, including the boundaries and `deciles`/`quintiles`, which
    // are expanded BEFORE validation
    for good in ["1", "100", "5,10,95", "deciles", "quintiles", "50.0"] {
        let mut cmd = wrk.command("stats");
        cmd.arg("--force")
            .arg("--percentiles")
            .args(["--percentile-list", good])
            .arg("pct.csv");
        wrk.assert_success(&mut cmd);
    }
}

#[test]
fn stats_percentile_list_label_matches_the_percentile_computed() {
    // The percentile VALUE is selected by an `as u8` truncation, but the output LABEL used to
    // keep the token exactly as typed - so `--percentile-list 99.9` on a 1000-row file emitted
    // the p99 value (990) under a "99.9" label, claiming a p99.9 it never computed. The label
    // now reports the percentile actually computed, so a fractional token and its truncation
    // produce identical output.
    let wrk = Workdir::new("stats_percentile_label");
    let mut rows = vec![svec!["n"]];
    for i in 1..=1000 {
        rows.push(vec![i.to_string()]);
    }
    wrk.create("lbl.csv", rows);

    let pctiles = |list: &str, out: &str| -> String {
        let mut cmd = wrk.command("stats");
        cmd.arg("--force")
            .arg("--percentiles")
            .args(["--percentile-list", list])
            .args(["--output", wrk.path(out).to_str().unwrap()])
            .arg("lbl.csv");
        wrk.assert_success(&mut cmd);
        let text = std::fs::read_to_string(wrk.path(out)).unwrap();
        let hdrs: Vec<&str> = text.lines().next().unwrap().split(',').collect();
        let i = hdrs.iter().position(|h| *h == "percentiles").unwrap();
        text.lines()
            .nth(1)
            .unwrap()
            .split(',')
            .nth(i)
            .unwrap_or_default()
            .to_string()
    };

    let fractional = pctiles("99.9", "a.csv");
    assert_eq!(
        fractional, "99: 990",
        "a fractional percentile must be labeled with the percentile actually computed"
    );
    assert_eq!(
        fractional,
        pctiles("99", "b.csv"),
        "99.9 truncates to 99, so it must produce output identical to asking for 99"
    );

    // an integral value written with a decimal point, and a zero-padded one, normalize too
    assert_eq!(pctiles("50.0", "c.csv"), "50: 500");
    assert_eq!(pctiles("010", "d.csv"), "10: 100");
}

#[test]
fn stats_sign_prefixed_zero_padded_codes_stay_strings() {
    // A leading zero marks a padded CODE (zip, FIPS, ICD-9, part number), which must stay a
    // String so the padding survives. The integer path tested byte 0 directly, so a sign made
    // it conclude "not padded": `-007` was typed as the integer -7. `+007` was worse - atoi
    // rejects a leading '+' (SKIP_PLUS is false) so it never reached that check at all, while
    // fast_float2 parsed it, and the float branch's padding check required a decimal point.
    // Either way the padding was silently dropped from min/max and --zero-padded-numeric.
    let wrk = Workdir::new("stats_signed_zero_padded");

    let probe = |file: &str, values: &[&str], out: &str| -> (String, String, String) {
        let mut rows = vec![svec!["code"]];
        for v in values {
            rows.push(vec![(*v).to_string()]);
        }
        wrk.create(file, rows);
        let mut cmd = wrk.command("stats");
        cmd.arg("--force")
            .arg("--everything")
            .arg("--zero-padded-numeric")
            .args(["--output", wrk.path(out).to_str().unwrap()])
            .arg(file);
        wrk.assert_success(&mut cmd);
        let text = std::fs::read_to_string(wrk.path(out)).unwrap();
        let hdrs: Vec<&str> = text.lines().next().unwrap().split(',').collect();
        let row: Vec<&str> = text.lines().nth(1).unwrap().split(',').collect();
        let get = |k: &str| {
            let i = hdrs.iter().position(|h| *h == k).unwrap();
            row.get(i).unwrap_or(&"").to_string()
        };
        (get("type"), get("min"), get("zero_padded_numeric"))
    };

    // unsigned padded codes were always handled correctly - the baseline
    assert_eq!(
        probe("plain.csv", &["007", "008", "009"], "a.csv"),
        ("String".into(), "007".into(), "true".into())
    );
    // ...and a sign must not change that
    assert_eq!(
        probe("neg.csv", &["-007", "-008", "-009"], "b.csv"),
        ("String".into(), "-007".into(), "true".into()),
        "`-007` was typed as the integer -7, dropping the padding"
    );
    assert_eq!(
        probe("pos.csv", &["+007", "+008", "+009"], "c.csv"),
        ("String".into(), "+007".into(), "true".into()),
        "`+007` was typed as the float 7.0, dropping the padding"
    );

    // regression guards: genuine numbers must NOT become padded strings
    let (plain_type, ..) = probe("real.csv", &["0.5", "7.1"], "d.csv");
    assert_eq!(plain_type, "Float", "0.5 / 7.1 are real numbers, not codes");
    let (signed_type, ..) = probe("signed.csv", &["+7", "-7"], "e.csv");
    assert_eq!(signed_type, "Float", "+7 / -7 carry no padding");
}

#[test]
fn stats_date_fences_beyond_year_9999_are_not_truncated() {
    // The date component was taken as a fixed 10-byte slice, which assumes a 4-digit year.
    // chrono renders a year outside 0..=9999 in EXPANDED form (`+12000-01-01T…`), so the slice
    // cut it mid-token and emitted `+12000-01-` as if it were a date. This is reachable from
    // ordinary data: a Date column with a wide spread pushes the Tukey fences (q3 + 3*IQR)
    // past year 9999.
    let wrk = Workdir::new("stats_date_fence_overflow");
    let mut rows = vec![svec!["d"]];
    for y in [1000, 1500, 2000, 2500, 3000, 3500, 4000, 6000, 8000, 9999] {
        rows.push(vec![format!("{y:04}-01-01")]);
    }
    wrk.create("wide.csv", rows);

    let mut cmd = wrk.command("stats");
    cmd.arg("--force")
        .arg("--infer-dates")
        .arg("--everything")
        .args(["--output", wrk.path("out.csv").to_str().unwrap()])
        .arg("wide.csv");
    wrk.assert_success(&mut cmd);

    let text = std::fs::read_to_string(wrk.path("out.csv")).unwrap();
    let hdrs: Vec<&str> = text.lines().next().unwrap().split(',').collect();
    let row: Vec<&str> = text.lines().nth(1).unwrap().split(',').collect();
    let get = |k: &str| {
        let i = hdrs.iter().position(|h| *h == k).unwrap();
        row.get(i).copied().unwrap_or_default()
    };

    for key in [
        "lower_outer_fence",
        "lower_inner_fence",
        "upper_inner_fence",
        "upper_outer_fence",
    ] {
        let v = get(key);
        assert!(
            !v.is_empty(),
            "{key} should be rendered for this fixture, got empty"
        );
        // a truncated expanded year ends mid-token, e.g. "+12000-01-" or "-10000-01-"
        assert!(
            !v.ends_with('-'),
            "{key} was truncated mid-token by the fixed 10-byte slice: {v:?}"
        );
        // every rendered date must have a full YYYY-MM-DD tail
        let parts: Vec<&str> = v.rsplit('-').collect();
        assert!(
            parts[0].len() == 2 && parts[1].len() == 2,
            "{key} should end in -MM-DD, got {v:?}"
        );
    }

    // an ordinary 4-digit-year column is unaffected
    assert_eq!(get("min"), "1000-01-01");
    assert_eq!(get("q1"), "2000-01-01");
}

#[test]
fn stats_jsonl_date_renderings_are_not_coerced_to_zero() {
    // Every stat whose cell is a type-dependent RENDERING must survive the JSONL
    // conversion verbatim. For a Date/DateTime column `stats` emits RFC3339 for
    // `mean`, `q1`, `q2_median`, `q3` and the four fences; typing them Float made
    // csv_to_jsonl coerce each to 0.0, silently corrupting every cache consumer
    // (viz smart, schema, pivotp, tojsonl, describegpt) while the stats CSV beside
    // it held the correct date.
    //
    // Own workdir AND own fixture filename: cache sidecars are written next to the
    // input, so a shared fixture name lets two cache tests poison each other.
    use serde_json::Value;

    let wrk = Workdir::new("stats_jsonl_date_renderings");
    wrk.create(
        "datecoerce.csv",
        vec![
            svec!["d"],
            svec!["2020-01-15"],
            svec!["2020-06-15"],
            svec!["2021-03-01"],
            svec!["2022-12-31"],
        ],
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("--force")
        .arg("--infer-dates")
        .arg("--everything")
        .arg("--stats-jsonl")
        .args(["--output", wrk.path("out.csv").to_str().unwrap()])
        .arg("datecoerce.csv");
    wrk.assert_success(&mut cmd);

    let jsonl = std::fs::read_to_string(wrk.path("datecoerce.stats.csv.data.jsonl")).unwrap();
    let line = jsonl.lines().next().expect("jsonl sidecar is empty");
    let json: Value = serde_json::from_str(line).unwrap();

    assert_eq!(
        json["type"], "Date",
        "fixture should infer as a Date column"
    );

    // the 8 date-rendered stats: a JSON string that starts with the year, never 0.0
    for key in [
        "mean",
        "q1",
        "q2_median",
        "q3",
        "lower_outer_fence",
        "lower_inner_fence",
        "upper_inner_fence",
        "upper_outer_fence",
    ] {
        let val = &json[key];
        let s = val.as_str().unwrap_or_else(|| {
            panic!("{key} should be an RFC3339 string for a Date column, got {val}")
        });
        assert!(
            s.starts_with("19") || s.starts_with("20") || s.starts_with("21"),
            "{key} should be a date rendering, got {s:?}"
        );
    }

    // ...while the day-count stats stay NUMBERS. `iqr` and `mad` are a COUNT OF DAYS
    // for a date column, not a date - retyping them would corrupt them in the other
    // direction. This half of the assertion exists to stop that over-fix.
    for key in ["iqr", "mad", "range"] {
        assert!(
            json[key].is_number(),
            "{key} is a day-count for a Date column and must stay a JSON number, got {}",
            json[key]
        );
    }
}

#[test]
fn stats_jsonl_stdout_matches_sidecar_for_date_renderings() {
    // `stats_jsonl_matches_stats_jsonl_sidecar` proves --jsonl and the --stats-jsonl sidecar
    // agree, but its fixture is all-numeric. The three JSON output paths (the sidecar via
    // csv_to_jsonl, --jsonl via csv_to_jsonl_writer, --pretty-json via csv_to_json_array_writer)
    // share csv_record_to_json_map, so a DATE column - the case where that function's Float
    // fallback actually fires - needs its own equality check, or the shared behavior is only
    // covered on the branch that never changed.
    let wrk = Workdir::new("stats_jsonl_date_stdout_parity");
    wrk.create(
        "dateparity.csv",
        vec![
            svec!["d"],
            svec!["2020-01-15"],
            svec!["2020-06-15"],
            svec!["2021-03-01"],
            svec!["2022-12-31"],
        ],
    );

    // 1. the sidecar
    let mut sidecar_cmd = wrk.command("stats");
    sidecar_cmd
        .arg("--force")
        .arg("--infer-dates")
        .arg("--everything")
        .arg("--stats-jsonl")
        .args(["--output", wrk.path("out.csv").to_str().unwrap()])
        .arg("dateparity.csv");
    wrk.assert_success(&mut sidecar_cmd);
    let sidecar = std::fs::read_to_string(wrk.path("dateparity.stats.csv.data.jsonl")).unwrap();

    // 2. --jsonl on stdout
    let mut jsonl_cmd = wrk.command("stats");
    jsonl_cmd
        .arg("--force")
        .arg("--cache-threshold")
        .arg("0")
        .arg("--infer-dates")
        .arg("--everything")
        .arg("--jsonl")
        .arg("dateparity.csv");
    let stdout: String = wrk.stdout(&mut jsonl_cmd);

    assert_eq!(
        sidecar.lines().collect::<Vec<_>>(),
        stdout.lines().collect::<Vec<_>>(),
        "--jsonl and the --stats-jsonl sidecar disagree on a date column"
    );

    // and the shared value really is the date rendering, on both paths
    assert!(
        stdout.contains(r#""q2_median":"20"#),
        "the date median should reach stdout as an RFC3339 string, got: {stdout}"
    );
}

#[test]
fn stats_epoch_date_is_included_in_date_minmax() {
    // Timestamp 0 is 1970-01-01T00:00:00Z - a real date, and a common placeholder/default in
    // real data. The date min/max accumulator skipped it behind an `int_val != 0` guard, so a
    // column holding the epoch reported the WRONG minimum, a short range, and computed
    // sort_order/sortiness over the wrong sample set.
    let wrk = Workdir::new("stats_epoch_date");

    let probe =
        |file: &str, rows: Vec<Vec<String>>, out: &str| -> (String, String, String, String) {
            wrk.create(file, rows);
            let mut cmd = wrk.command("stats");
            cmd.arg("--force")
                .arg("--infer-dates")
                .arg("--everything")
                .args(["--output", wrk.path(out).to_str().unwrap()])
                .arg(file);
            wrk.assert_success(&mut cmd);
            let text = std::fs::read_to_string(wrk.path(out)).unwrap();
            let hdrs: Vec<&str> = text.lines().next().unwrap().split(',').collect();
            let row: Vec<&str> = text.lines().nth(1).unwrap().split(',').collect();
            let get = |k: &str| {
                let i = hdrs.iter().position(|h| *h == k).unwrap();
                row.get(i).copied().unwrap_or_default().to_string()
            };
            (get("type"), get("min"), get("max"), get("nullcount"))
        };

    let (typ, min, max, _) = probe(
        "epoch.csv",
        vec![
            svec!["d"],
            svec!["1970-01-01"],
            svec!["2020-01-15"],
            svec!["2020-06-15"],
            svec!["2022-12-31"],
        ],
        "a.csv",
    );
    assert_eq!(typ, "Date");
    assert_eq!(
        min, "1970-01-01",
        "the epoch is a real date and must be the minimum here"
    );
    assert_eq!(max, "2022-12-31");

    // SAFETY PROPERTY: dropping the guard must not make a genuine NULL register as the epoch.
    // It cannot - an empty sample returns before the date arm, and any non-date sample merges
    // the column type out of it - but this is the assertion that pins that reasoning.
    let (typ, min, max, nulls) = probe(
        "nulls.csv",
        vec![
            svec!["d", "x"],
            svec!["2020-01-15", "a"],
            svec!["", "b"],
            svec!["2020-06-15", "c"],
        ],
        "b.csv",
    );
    assert_eq!(typ, "Date");
    assert_eq!(nulls, "1", "the empty cell must still count as a null");
    assert_eq!(
        min, "2020-01-15",
        "an empty cell must NOT be recorded as a 1970-01-01 date"
    );
    assert_eq!(max, "2020-06-15");

    // a non-date value widens the column to String, so no date min/max is claimed at all
    let (typ, ..) = probe(
        "mixed.csv",
        vec![
            svec!["d"],
            svec!["1970-01-01"],
            svec!["2020-06-15"],
            svec!["notadate"],
        ],
        "c.csv",
    );
    assert_eq!(typ, "String");
}

#[test]
fn stats_parallelizes_special_format_inputs() {
    // Issue #4462. A special-format input (.gz/.zip/.parquet/.jsonl/...) is read through a
    // CONVERTED temp file, and every Config resolves its OWN temp. #4445 responded by refusing
    // to autoindex these inputs at all, which cost them the parallel path entirely.
    //
    // #4462 shares ONE resolved Config across every stats path instead (clones share the
    // `Arc<OnceLock>` holding the resolution), so the parallel path is back: all workers see the
    // same temp and the same sibling index.
    //
    // A .zip fixture rather than .gz on purpose: zip support is non-optional in every build,
    // so this test also runs under `-F lite`, where the flate2 codec is absent.
    //
    // NOTE: results alone CANNOT distinguish sequential from parallel - they are identical by
    // design, which is the whole point. The discriminating evidence is in the log.
    use std::io::Write;

    let wrk = Workdir::new("stats_special_format_parallel");

    let mut plain = String::from("a,b\n");
    for i in 0..300 {
        plain.push_str(&format!("{i},{}\n", i * 2));
    }
    wrk.create_from_string("sf.csv", &plain);

    let zip_path = wrk.path("sf.zip");
    let zf = std::fs::File::create(&zip_path).unwrap();
    let mut zw = zip::ZipWriter::new(zf);
    zw.start_file("sf.csv", zip::write::SimpleFileOptions::default())
        .unwrap();
    zw.write_all(plain.as_bytes()).unwrap();
    zw.finish().unwrap();

    let log_name = format!(
        "{}_rCURRENT.log",
        wrk.qsv_bin().file_stem().unwrap().to_string_lossy()
    );

    // -105 is negative (so |it| becomes the autoindex size, and 105 bytes is far below the
    // fixture) and ends in 5 (so the autoindex is cleaned up afterwards).
    // Each run gets its OWN log dir - qsv appends to a single rCURRENT.log per directory, so a
    // shared one would mix the two runs' lines and make the counts below meaningless.
    let stats_of = |input: &str, out: &str, logdir: &str| -> (String, String) {
        let log_dir = wrk.path(logdir);
        std::fs::create_dir_all(&log_dir).unwrap();
        let mut cmd = wrk.command("stats");
        cmd.env("QSV_LOG_LEVEL", "info")
            .env("QSV_LOG_DIR", &log_dir)
            .arg("-E")
            .args(["--cache-threshold", "-105"])
            .args(["--output", wrk.path(out).to_str().unwrap()])
            .arg(input);
        wrk.assert_success(&mut cmd);
        (
            std::fs::read_to_string(wrk.path(out)).unwrap(),
            std::fs::read_to_string(log_dir.join(&log_name)).unwrap_or_default(),
        )
    };

    let (zip_stats, zip_log) = stats_of("sf.zip", "zip.csv", "ziplog");
    assert!(
        zip_stats.lines().count() > 1,
        "a compressed input produced a stats file with no data rows - the parallel workers failed \
         to find the autoindex"
    );

    // THE assertion for #4462: the parallel path actually ran. `parallel_stats` is the only
    // producer of an "nchunks=" line; `sequential_stats` logs nothing of the sort. Verified by
    // mutation - on master (which zeroes autoindex_size for special-format inputs) this run
    // emits ZERO such lines.
    assert!(
        zip_log.contains("nchunks="),
        "a special-format input must now use the parallel path; log had no nchunks= \
         line:\n{zip_log}"
    );

    // ...and it must convert the input EXACTLY ONCE. Each Config resolves its own temp, so a
    // second line here means some stats path rebuilt `args.rconfig()` instead of sharing the
    // resolved Config - which silently doubles the conversion cost AND puts the autoindex
    // beside a temp the other threads cannot see. That is the #4446 crash shape.
    let conversions = zip_log
        .lines()
        .filter(|l| l.contains("converted special-format input"))
        .count();
    assert_eq!(
        conversions, 1,
        "the input must be converted exactly once, but was converted {conversions} \
         times:\n{zip_log}"
    );

    // The compressed run must not leave a warning behind either - notably the autoindex
    // cleanup looking for `sf.zip.idx` (which never exists; the index lives beside the temp).
    assert!(
        !zip_log.contains("Could not remove index file"),
        "autoindex cleanup looked for the index beside the compressed source, not the converted \
         temp:\n{zip_log}"
    );

    // The SEQUENTIAL path shares the resolved Config too. Without --cache-threshold or
    // QSV_AUTOINDEX_SIZE there is no index, so this run goes through `sequential_stats` - and
    // must still convert the input exactly once, not once for the setup Config and again for
    // the one `sequential_stats` used to build its own reader.
    {
        std::fs::copy(wrk.path("sf.zip"), wrk.path("sf3.zip")).unwrap();
        let log_dir = wrk.path("seqlog");
        std::fs::create_dir_all(&log_dir).unwrap();
        let mut cmd = wrk.command("stats");
        cmd.env("QSV_LOG_LEVEL", "info")
            .env("QSV_LOG_DIR", &log_dir)
            // pinned, not inherited: this run's whole point is that NO index exists, and
            // Workdir::command passes the ambient environment through. A QSV_AUTOINDEX_SIZE
            // set on the CI runner would autoindex and silently make this the parallel path.
            .env("QSV_AUTOINDEX_SIZE", "0")
            .arg("-E")
            .args(["--output", wrk.path("seq.csv").to_str().unwrap()])
            .arg("sf3.zip");
        wrk.assert_success(&mut cmd);
        let seq_log = std::fs::read_to_string(log_dir.join(&log_name)).unwrap_or_default();
        assert!(
            !seq_log.contains("nchunks="),
            "with no index this run should NOT be parallel - the assertion below would then be \
             testing the wrong path:\n{seq_log}"
        );
        let seq_conversions = seq_log
            .lines()
            .filter(|l| l.contains("converted special-format input"))
            .count();
        assert_eq!(
            seq_conversions, 1,
            "the sequential path must reuse the resolved Config, converting exactly once, but \
             converted {seq_conversions} times:\n{seq_log}"
        );
        assert_eq!(
            std::fs::read_to_string(wrk.path("seq.csv")).unwrap(),
            zip_stats,
            "the sequential path must produce the same stats as the parallel one"
        );
    }

    // The SECOND route into the autoindex - the QSV_AUTOINDEX_SIZE env var, applied in
    // Config::new - was zeroed by a separate guard, so it needs its own run. Without
    // --cache-threshold the index is left in place, hence a throwaway copy of the fixture.
    {
        std::fs::copy(wrk.path("sf.zip"), wrk.path("sf2.zip")).unwrap();
        let log_dir = wrk.path("envlog");
        std::fs::create_dir_all(&log_dir).unwrap();
        let mut cmd = wrk.command("stats");
        cmd.env("QSV_LOG_LEVEL", "info")
            .env("QSV_LOG_DIR", &log_dir)
            .env("QSV_AUTOINDEX_SIZE", "105")
            .arg("-E")
            .args(["--output", wrk.path("env.csv").to_str().unwrap()])
            .arg("sf2.zip");
        wrk.assert_success(&mut cmd);
        let env_log = std::fs::read_to_string(log_dir.join(&log_name)).unwrap_or_default();
        assert!(
            env_log.contains("nchunks="),
            "QSV_AUTOINDEX_SIZE must also reach a special-format input's parallel path; log had \
             no nchunks= line:\n{env_log}"
        );
        assert_eq!(
            std::fs::read_to_string(wrk.path("env.csv")).unwrap(),
            zip_stats,
            "the QSV_AUTOINDEX_SIZE route must produce the same stats"
        );
    }

    // and the numbers must match the identical uncompressed input exactly
    let (plain_stats, _) = stats_of("sf.csv", "plain.csv", "plainlog");
    assert_eq!(
        zip_stats, plain_stats,
        "stats for a .zip input must equal stats for the same data uncompressed"
    );

    // The autoindex is built beside the CONVERTED TEMP, never beside the compressed source,
    // so nothing is left in the work dir.
    assert!(
        !wrk.path("sf.zip.idx").exists(),
        "an index must never be written beside the compressed source"
    );

    // ...while ordinary inputs still autoindex. -104 is negative (autoindex) but does not end
    // in 5, so the index is left in place for this assertion.
    let mut cmd = wrk.command("stats");
    cmd.arg("-E")
        .args(["--cache-threshold", "-104"])
        .args(["--output", wrk.path("plain2.csv").to_str().unwrap()])
        .arg("sf.csv");
    wrk.assert_success(&mut cmd);
    assert!(
        wrk.path("sf.csv.idx").exists(),
        "autoindexing must still work for ordinary CSV inputs"
    );
}

// `stats` infers the delimiter of a stdin input by peeking at its spill temp file, and stores
// the result in `args.flag_delimiter`. That used to reach the stats engine only because
// `sequential_stats`/`parallel_stats` rebuilt their own Config from `args`. #4462 made them
// share the ALREADY-BUILT `rconfig` instead - which was constructed BEFORE the inference - so
// the delimiter now has to be re-applied to it explicitly. Getting this wrong parses a TSV as
// a single comma-delimited column: wrong stats, exit code 0, no warning.
#[test]
fn stats_infers_stdin_delimiter() {
    let wrk = Workdir::new("stats_stdin_delim");
    let mut tsv = String::from("a\tb\tc\n");
    for i in 0..50 {
        tsv.push_str(&format!("{i}\t{}\tx\n", i * 2));
    }
    wrk.create_from_string("in.tsv", &tsv);

    let mut cmd = wrk.command("stats");
    // QSV_DEFAULT_DELIMITER short-circuits the inference this test exists to cover, and
    // Workdir::command inherits the ambient environment - so remove it explicitly.
    cmd.env_remove("QSV_DEFAULT_DELIMITER").arg("-E").arg("-");
    cmd.stdin(std::process::Stdio::from(
        std::fs::File::open(wrk.path("in.tsv")).unwrap(),
    ));
    let got: String = wrk.stdout(&mut cmd);

    // three data rows (one per column) means the tab delimiter was honored; a single row
    // means the whole line was read as one comma-delimited field.
    let fields: Vec<&str> = got
        .lines()
        .skip(1)
        .map(|l| l.split(',').next().unwrap())
        .collect();
    assert_eq!(
        fields,
        vec!["a", "b", "c"],
        "the tab delimiter inferred from stdin must reach the stats engine; got:\n{got}"
    );
}

// A blank line is counted by polars (util::count_rows) but SKIPPED by the csv reader that
// actually feeds the compute pass. Seeding RECORD_COUNT from a separate pre-pass therefore
// inflated every per-record denominator in to_record() - uniqueness_ratio, and the
// cardinality == record_count test behind the <ALL_UNIQUE> antimode sentinel - so the SAME
// file produced different statistics depending only on whether an index happened to exist.
// The record count now comes from the compute pass itself, which makes the denominator
// self-consistent by construction.
//
// The fixture ends in a blank line ("...\n\n"), which is ordinary real-world data.
#[test]
fn stats_trailing_blank_line_denominator() {
    // the named stat for EVERY data row - the fixture's two columns are both affected
    fn stats_of(out: &str, col: &str) -> Vec<String> {
        let mut lines = out.lines();
        let hdr: Vec<&str> = lines.next().unwrap().split(',').collect();
        let idx = hdr
            .iter()
            .position(|h| *h == col)
            .unwrap_or_else(|| panic!("no {col} column in stats output"));
        lines
            .map(|l| l.split(',').nth(idx).unwrap().to_string())
            .collect()
    }

    let wrk = Workdir::new("stats_trailing_blank_line_denominator");
    // every run gets its OWN fixture filename - stats sidecars are written next to the input
    for name in ["blankline_par.csv", "blankline_j1.csv", "blankline_idx.csv"] {
        wrk.create_from_string(name, "a,b\n1,2\n3,4\n\n");
    }

    let run = |input: &str, jobs: Option<&str>| -> String {
        let mut cmd = wrk.command("stats");
        cmd.arg("--everything").args(["--cache-threshold", "0"]);
        if let Some(j) = jobs {
            cmd.args(["--jobs", j]);
        }
        cmd.arg(input);
        wrk.stdout_on_success::<String>(&mut cmd)
    };

    // the indexed path takes its count from the index, which is built by qsv's own csv
    // reader - it has always been right, so it is the reference the other two must match.
    let mut idx_cmd = wrk.command("index");
    idx_cmd.arg("blankline_idx.csv");
    wrk.assert_success(&mut idx_cmd);
    let indexed = run("blankline_idx.csv", None);

    // the two unindexed paths: pipelined (default --jobs) and single-threaded (--jobs 1).
    // The pipelined one is the default, so a fix that only corrected compute() would leave
    // the bug in place for nearly every real invocation.
    let pipelined = run("blankline_par.csv", None);
    let single = run("blankline_j1.csv", Some("1"));

    for (label, out) in [
        ("indexed", &indexed),
        ("unindexed/pipelined", &pipelined),
        ("unindexed/--jobs 1", &single),
    ] {
        // only 2 records are actually read, and every value in BOTH columns is distinct,
        // so the ratio is 2/2 and the <ALL_UNIQUE> sentinel applies to each.
        assert_eq!(
            stats_of(out, "cardinality"),
            ["2", "2"],
            "{label}: the blank line must not be counted as a record"
        );
        assert_eq!(
            stats_of(out, "uniqueness_ratio"),
            ["1", "1"],
            "{label}: uniqueness_ratio must be cardinality/records-actually-read (2/2), not 2/3 - \
             a blank line inflating the denominator"
        );
        assert_eq!(
            stats_of(out, "antimode"),
            ["*ALL", "*ALL"],
            "{label}: with every value unique, the <ALL_UNIQUE> antimode sentinel must apply"
        );
        assert_eq!(
            stats_of(out, "antimode_count"),
            ["0", "0"],
            "{label}: antimode_count must be 0 under the <ALL_UNIQUE> sentinel"
        );
    }
}

// issue #4463: `Config::index_files` had an `AUTO_INDEXED` global fast path that skipped the
// index-existence check whenever ANY file had been autoindexed in this process. The flag
// carried no path, so it also fired for a DIFFERENT input whose sibling `.idx` did not exist -
// and its `fs::File::open` was unconditional, so the result was a hard ENOENT rather than a
// graceful "no index".
//
// `stats --infer-dates` is the reachable trigger: with the default `--dates-whitelist sniff`
// it calls `sniff`, which builds its OWN Config. For a special-format input that Config
// resolves its own converted temp and autoindexes it, setting the flag; `stats` then resolves
// a SECOND temp whose sibling `.idx` does not exist, and the run died with
// "io error: No such file or directory (os error 2)" at exit 1.
//
// `--jobs 1` on both sides: `stats` keeps its #4445 guard, so the .zip stays sequential while
// an ordinary CSV autoindexes and goes parallel, and merging chunk variances is not bit-identical
// to a single pass. That last-ulp difference is a pre-existing property of the parallel path,
// not what this test is about.
#[test]
fn stats_infer_dates_autoindex_does_not_leak_across_configs() {
    use std::io::Write;

    let wrk = Workdir::new("stats_infer_dates_autoindex_leak");

    let mut plain = String::from("id,d,val\n");
    for i in 0..400 {
        plain.push_str(&format!(
            "{i},2020-{:02}-{:02},{}\n",
            (i % 12) + 1,
            (i % 28) + 1,
            (i * 7) % 500 + 1
        ));
    }
    wrk.create_from_string("s.csv", &plain);

    let zip_path = wrk.path("s.zip");
    let zf = std::fs::File::create(&zip_path).unwrap();
    let mut zw = zip::ZipWriter::new(zf);
    zw.start_file("s.csv", zip::write::SimpleFileOptions::default())
        .unwrap();
    zw.write_all(plain.as_bytes()).unwrap();
    zw.finish().unwrap();

    // QSV_AUTOINDEX_SIZE=1 makes sniff's own Config autoindex its temp, which is what set the
    // global flag. Without it the bug does not fire at all.
    let stats_of = |input: &str, out: &str| -> String {
        let mut cmd = wrk.command("stats");
        cmd.env("QSV_AUTOINDEX_SIZE", "1")
            .arg("--infer-dates")
            .args(["--jobs", "1"])
            .args(["--output", wrk.path(out).to_str().unwrap()])
            .arg(input);
        wrk.assert_success(&mut cmd);
        std::fs::read_to_string(wrk.path(out)).unwrap()
    };

    let zip_stats = stats_of("s.zip", "zip.csv");
    assert!(
        zip_stats.lines().count() > 1,
        "stats over a .zip produced no data rows"
    );

    // the date column must actually be inferred, otherwise the sniff pass this test depends on
    // is not doing anything
    assert!(
        zip_stats.lines().any(|l| l.starts_with("d,Date,")),
        "expected the `d` column to be inferred as Date; got:\n{zip_stats}"
    );

    let plain_stats = stats_of("s.csv", "plain.csv");
    assert_eq!(
        zip_stats, plain_stats,
        "stats --infer-dates for a .zip input must equal the same data uncompressed"
    );
}

// ---------------------------------------------------------------------------
// #4611: `stats` used to `unwrap_unchecked()` the csv reader's Result, which is
// undefined behavior on the Err a ragged record produces. In release builds the
// process died with SIGTRAP and printed nothing at all. These tests pin the
// replacement behavior: a `validate`-style diagnostic, exit non-zero, and - just
// as important - NO statistics on stdout for the truncated scan.
// ---------------------------------------------------------------------------

/// A 3-column header followed by a 5-field record. The csv crate rejects this
/// because `stats` does not read flexibly by default.
fn ragged_workdir(name: &str) -> Workdir {
    let wrk = Workdir::new(name).flexible(true);
    wrk.create(
        "data.csv",
        vec![svec!["a", "b", "c"], svec!["1", "2", "3", "4", "5"]],
    );
    wrk
}

fn assert_ragged_diagnostic(wrk: &Workdir, cmd: &mut process::Command) {
    let out = cmd.output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    let stdout = String::from_utf8_lossy(&out.stdout);

    assert!(
        !out.status.success(),
        "expected failure on ragged input, got success.\nstdout: {stdout}\nstderr: {stderr}"
    );
    // a partial table would be worse than the old crash - nothing may be emitted
    assert!(
        stdout.trim().is_empty(),
        "expected NO output for a truncated scan, got:\n{stdout}"
    );
    assert!(
        stderr.contains("found record with 5 fields, but the previous record has 3 fields"),
        "expected the csv error, got:\n{stderr}"
    );
    assert!(
        stderr.contains("qsv fixlengths"),
        "expected the fixlengths hint, got:\n{stderr}"
    );
    let _ = wrk;
}

// the default (multi-job) path goes through compute_pipelined()
#[test]
fn stats_ragged_reports_csv_error() {
    let wrk = ragged_workdir("stats_ragged_reports_csv_error");
    let mut cmd = wrk.command("stats");
    cmd.arg("--force").arg("data.csv");
    assert_ragged_diagnostic(&wrk, &mut cmd);
}

// -j 1 goes through compute() instead
#[test]
fn stats_ragged_reports_csv_error_j1() {
    let wrk = ragged_workdir("stats_ragged_reports_csv_error_j1");
    let mut cmd = wrk.command("stats");
    cmd.arg("--force").arg("-j").arg("1").arg("data.csv");
    assert_ragged_diagnostic(&wrk, &mut cmd);
}

#[test]
fn stats_ragged_flexible_succeeds() {
    let wrk = ragged_workdir("stats_ragged_flexible_succeeds");
    let mut cmd = wrk.command("stats");
    cmd.arg("--force").arg("--flexible").arg("data.csv");

    // the 3 header columns are described; the record's 2 extra fields are ignored
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let fields: Vec<String> = got.iter().skip(1).map(|r| r[0].clone()).collect();
    assert_eq!(fields, svec!["a", "b", "c"]);
}

// A failed run must not leave a cache behind: a stale/partial cache would turn a
// loud failure into a silently wrong answer on the next run.
#[test]
fn stats_ragged_writes_no_cache() {
    let wrk = ragged_workdir("stats_ragged_writes_no_cache");
    let run = || {
        let mut cmd = wrk.command("stats");
        cmd.arg("data.csv").arg("--cache-threshold").arg("1");
        cmd.output().unwrap()
    };

    let first = run();
    assert!(!first.status.success());
    // NB: the cache paths come from `with_extension`, which REPLACES ".csv" - they are
    // data.stats.csv*, not data.csv.stats.csv*. Globbing the wrong names makes this
    // assertion silently vacuous.
    for artifact in [
        "data.stats.csv",
        "data.stats.csv.json",
        "data.stats.csv.data.jsonl",
    ] {
        assert!(
            !wrk.path(artifact).exists(),
            "{artifact} must not be written when the scan fails"
        );
    }

    // and the re-run must fail the same way rather than read a cache
    let second = run();
    assert!(!second.status.success());
    assert!(
        String::from_utf8_lossy(&second.stderr).contains("found record with 5 fields"),
        "re-run must report the csv error again"
    );
}

// A `--flexible` run is the ONLY way a cache can exist for a ragged file (a strict run
// fails before writing one). So the dangerous direction is strict-reusing-flexible: if
// flag_flexible didn't participate in the cache-validity comparison, strict mode would
// report statistics derived from ragged data it was supposed to refuse.
#[test]
fn stats_strict_does_not_reuse_a_flexible_cache() {
    let wrk = ragged_workdir("stats_strict_does_not_reuse_a_flexible_cache");

    let mut flexible = wrk.command("stats");
    flexible
        .arg("--flexible")
        .arg("--cache-threshold")
        .arg("1")
        .arg("data.csv");
    let first = flexible.output().unwrap();
    assert!(
        first.status.success(),
        "--flexible run should succeed: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert!(
        wrk.path("data.stats.csv").exists(),
        "the --flexible run should have written a cache to reuse"
    );

    // now the strict run must REFUSE, not read that cache
    let mut strict = wrk.command("stats");
    strict.arg("--cache-threshold").arg("1").arg("data.csv");
    assert_ragged_diagnostic(&wrk, &mut strict);
}

// The `--everything` cache-reuse branch enumerates its own compatibility flags instead of
// comparing the whole StatsArgs struct, and it keys off the CACHE's --everything, not the
// current run's - so an `--everything --flexible` cache was served to ANY narrower later
// request, including a plain `qsv stats`, which then reported statistics for a ragged file
// it is supposed to refuse.
#[test]
fn stats_strict_does_not_reuse_a_flexible_everything_cache() {
    let wrk = ragged_workdir("stats_strict_does_not_reuse_a_flexible_everything_cache");

    let mut flexible = wrk.command("stats");
    flexible
        .arg("--everything")
        .arg("--flexible")
        .arg("--cache-threshold")
        .arg("1")
        .arg("data.csv");
    let first = flexible.output().unwrap();
    assert!(
        first.status.success(),
        "--everything --flexible run should succeed: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert!(
        wrk.path("data.stats.csv").exists(),
        "the --flexible run should have written a cache to reuse"
    );

    // a plain strict run is the WIDEST consumer of that cache - it must refuse it
    let mut strict = wrk.command("stats");
    strict.arg("--cache-threshold").arg("1").arg("data.csv");
    assert_ragged_diagnostic(&wrk, &mut strict);

    // ... and so must a strict --everything run
    let mut strict_everything = wrk.command("stats");
    strict_everything
        .arg("--everything")
        .arg("--cache-threshold")
        .arg("1")
        .arg("data.csv");
    assert_ragged_diagnostic(&wrk, &mut strict_everything);
}

// ---------------------------------------------------------------------------
// --quote / --escape / --no-quoting (issue #4610)
// ---------------------------------------------------------------------------

/// `stats` output (header row first) -> the named statistics of `field`
fn stat_values(got: &[Vec<String>], field: &str, stats: &[&str]) -> Vec<String> {
    let header = &got[0];
    let row = got
        .iter()
        .find(|r| r[0] == field)
        .unwrap_or_else(|| panic!("no stats row for {field}: {got:?}"));
    stats
        .iter()
        .map(|s| {
            let i = header
                .iter()
                .position(|h| h == s)
                .unwrap_or_else(|| panic!("no {s} column"));
            row[i].clone()
        })
        .collect()
}

/// Quoted with `'`: read with `"`, the first record has 4 fields, so it is ragged.
fn single_quoted_workdir(name: &str) -> Workdir {
    let wrk = Workdir::new(name);
    wrk.create_from_string("data.csv", "a,b,c\n'x,1',2,3\n'multi\nline',5,6\n7,8,9\n");
    wrk
}

#[test]
fn stats_quote() {
    let wrk = single_quoted_workdir("stats_quote");
    let mut cmd = wrk.command("stats");
    cmd.args(["--force", "--quote", "'", "data.csv"]);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        stat_values(&got, "a", &["type", "min", "max"]),
        svec!["String", "7", "x,1"]
    );
    assert_eq!(
        stat_values(&got, "b", &["type", "min", "max"]),
        svec!["Integer", "2", "8"]
    );
}

// `"p,1` / `q",2` is two records read with `"`, but one 2-field record read with `'`. An
// index made for the default reading must not be used to seek, or count, the other.
#[test]
fn stats_quote_ignores_a_default_quoting_index() {
    let wrk = Workdir::new("stats_quote_ignores_a_default_quoting_index");
    wrk.create_from_string("data.csv", "a,b\n'p,1\nq',2\nr,3\n");
    let mut index = wrk.command("index");
    index.arg("data.csv");
    wrk.assert_success(&mut index);
    assert!(wrk.path("data.csv.idx").exists());

    let mut cmd = wrk.command("stats");
    cmd.args(["--force", "--quote", "'", "-j", "2", "data.csv"]);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        stat_values(&got, "a", &["min", "max"]),
        svec!["p,1\nq", "r"]
    );
    // seeking by the index's offsets reads `r,3` twice: min & max are unchanged, the sum isn't
    assert_eq!(
        stat_values(&got, "b", &["sum", "min", "max"]),
        svec!["5", "2", "3"]
    );
}

#[test]
fn stats_escape_and_no_quoting() {
    let wrk = Workdir::new("stats_escape_and_no_quoting");
    wrk.create_from_string("esc.csv", "a,b\n\"say \\\"hi\\\", ok\",2\n");
    let mut cmd = wrk.command("stats");
    cmd.args(["--force", "--escape", "\\", "esc.csv"]);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(stat_values(&got, "a", &["min"]), svec!["say \"hi\", ok"]);

    // a stray quote: read with quoting, it swallows the rest of the file into one field
    wrk.create_from_string("stray.csv", "a,b\n\"x,1\n7,8\n");
    let mut cmd = wrk.command("stats");
    cmd.args(["--force", "--no-quoting", "stray.csv"]);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(stat_values(&got, "a", &["min", "max"]), svec!["\"x", "7"]);
    assert_eq!(stat_values(&got, "b", &["min", "max"]), svec!["1", "8"]);
}

// The quoting decides where fields and records end, so a cache computed under one quoting
// must not answer a run under another - here, a default run on a file that is ragged when
// read with `"` must still refuse it.
#[test]
fn stats_default_quoting_does_not_reuse_a_quote_cache() {
    let wrk = single_quoted_workdir("stats_default_quoting_does_not_reuse_a_quote_cache");
    let mut quoted = wrk.command("stats");
    quoted.args(["--quote", "'", "--cache-threshold", "1", "data.csv"]);
    wrk.assert_success(&mut quoted);
    assert!(wrk.path("data.stats.csv").exists());

    let mut default = wrk.command("stats");
    default.args(["--cache-threshold", "1", "data.csv"]);
    wrk.assert_err(&mut default);
}

// the --everything branch of the cache check lists its own flags (see above)
#[test]
fn stats_default_quoting_does_not_reuse_a_quote_everything_cache() {
    let wrk =
        single_quoted_workdir("stats_default_quoting_does_not_reuse_a_quote_everything_cache");
    let mut quoted = wrk.command("stats");
    quoted.args([
        "--everything",
        "--quote",
        "'",
        "--cache-threshold",
        "1",
        "data.csv",
    ]);
    wrk.assert_success(&mut quoted);
    assert!(wrk.path("data.stats.csv").exists());

    let mut default = wrk.command("stats");
    default.args(["--cache-threshold", "1", "data.csv"]);
    wrk.assert_err(&mut default);

    // ... and the quoted run itself still reuses it
    let mut again = wrk.command("stats");
    again.args(["--quote", "'", "--cache-threshold", "1", "data.csv"]);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut again);
    assert_eq!(stat_values(&got, "a", &["max"]), svec!["x,1"]);
}

// Other commands read a stats cache with the default quoting. Read with `'`, `b` is 1,2,3,4;
// read with `"`, as sortcheck does, it is 9,1,2,3,4 - so a `--quote` cache must not tell
// sortcheck the column is sorted.
#[test]
fn stats_quote_cache_is_not_served_to_other_commands() {
    let wrk = Workdir::new("stats_quote_cache_is_not_served_to_other_commands");
    wrk.create_from_string("data.csv", "a,b\n'p,9\nq',1\nr,2\ns,3\nt,4\n");
    let mut stats = wrk.command("stats");
    stats.args([
        "--quote",
        "'",
        "--stats-jsonl",
        "--cache-threshold",
        "1",
        "data.csv",
    ]);
    wrk.assert_success(&mut stats);
    assert!(wrk.path("data.stats.csv.data.jsonl").exists());

    let mut sortcheck = wrk.command("sortcheck");
    sortcheck.args(["--numeric", "--select", "b", "data.csv"]);
    wrk.assert_err(&mut sortcheck);
}

// qsv converts JSONL to a CSV it writes with the default quoting, so the quoting options,
// meant for the input's own CSV, must not be used to read that back
#[cfg(feature = "polars")]
#[test]
fn stats_no_quoting_on_converted_jsonl() {
    let wrk = Workdir::new("stats_no_quoting_on_converted_jsonl");
    wrk.create_from_string(
        "data.jsonl",
        "{\"a\":\"x,y\",\"b\":1}\n{\"a\":\"z\",\"b\":2}\n",
    );
    let mut cmd = wrk.command("stats");
    cmd.args(["--force", "--no-quoting", "data.jsonl"]);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(stat_values(&got, "a", &["min", "max"]), svec!["x,y", "z"]);
}

// --flexible semantics for SHORT records, pinning what the USAGE text promises.
#[test]
fn stats_flexible_short_record_contributes_nothing() {
    let wrk = Workdir::new("stats_flexible_short_record_contributes_nothing").flexible(true);
    wrk.create(
        "data.csv",
        vec![svec!["a", "b", "c"], svec!["1", "2", "3"], svec!["4"]],
    );
    let mut cmd = wrk.command("stats");
    cmd.arg("--force").arg("--flexible").arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);

    let header = &got[0];
    let col = |name: &str| header.iter().position(|h| h == name).unwrap();
    let (sum, mean, nullcount) = (col("sum"), col("mean"), col("nullcount"));

    // `a` saw both records
    assert_eq!(got[1][sum], "5");
    assert_eq!(got[1][mean], "2.5");
    // `b` and `c` saw only the full record: no value AND no null from the short one,
    // so the mean is over 1 observation (2), not over 2 rows (1).
    assert_eq!(got[2][sum], "2");
    assert_eq!(got[2][mean], "2");
    assert_eq!(got[2][nullcount], "0");
    assert_eq!(got[3][sum], "3");
    assert_eq!(got[3][mean], "3");
    assert_eq!(got[3][nullcount], "0");
}

// Field selection stops at the first MISSING column, so an out-of-order selection makes a
// short record skip columns that are actually present. Surprising, so pin it: `-s 3,1`
// drops the short record's `a`, which `-s 1,3` keeps.
#[test]
fn stats_flexible_short_record_selection_order_matters() {
    let wrk = Workdir::new("stats_flexible_short_record_selection_order_matters").flexible(true);
    wrk.create(
        "data.csv",
        vec![svec!["a", "b", "c"], svec!["1", "2", "3"], svec!["4"]],
    );

    let sum_of_a = |sel: &str| -> String {
        let mut cmd = wrk.command("stats");
        cmd.arg("--force")
            .arg("--flexible")
            .arg("-s")
            .arg(sel)
            .arg("data.csv");
        let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
        let sum = got[0].iter().position(|h| h == "sum").unwrap();
        let row = got.iter().skip(1).find(|r| r[0] == "a").unwrap();
        row[sum].clone()
    };

    assert_eq!(
        sum_of_a("1,3"),
        "5",
        "in-order selection sees the short record"
    );
    assert_eq!(
        sum_of_a("3,1"),
        "1",
        "out-of-order selection stops at the missing column 3 and skips `a`"
    );
}

// The stats cache holds DATA - a string column's min/max, its mode and antimode - not byte
// offsets like an `.idx`. So a deliberately private 0600 CSV whose `.stats.csv` or
// `.stats.csv.data.jsonl` lands at the 0644 umask default hands its extremes and most frequent
// values to every local user. Both are installed as `util::DerivedFile`s for that reason:
// never wider than the input (#4619). Before that, the JSONL was a plain `File::create` (0644)
// and the CSV an `fs::copy` from a 0600 tempfile - safe by accident, and clobbering any chmod.
#[cfg(unix)]
#[test]
fn stats_cache_never_out_permissions_its_source_csv() {
    use std::os::unix::fs::PermissionsExt;

    let wrk = Workdir::new("stats_cache_never_out_permissions_its_source_csv");
    wrk.create(
        "in.csv",
        vec![
            svec!["dx", "ward"],
            svec!["flu", "a"],
            svec!["flu", "b"],
            svec!["measles", "a"],
        ],
    );

    let probe = wrk.path("probe");
    std::fs::File::create(&probe).unwrap();
    let umask_default = std::fs::metadata(&probe).unwrap().permissions().mode() & 0o777;

    let input = wrk.path("in.csv");
    std::fs::set_permissions(&input, std::fs::Permissions::from_mode(0o600)).unwrap();

    let mut cmd = wrk.command("stats");
    cmd.args(["--stats-jsonl", "--cache-threshold", "1", "in.csv"]);
    wrk.assert_success(&mut cmd);

    for artifact in [
        "in.stats.csv",
        "in.stats.csv.data.jsonl",
        "in.stats.csv.json",
    ] {
        let path = wrk.path(artifact);
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        // the security property, and it holds under ANY umask: 0600 & anything is within 0600
        assert_eq!(
            mode & 0o077,
            0,
            "{artifact} derived from a 0600 CSV must not be group- or world-readable (got \
             {mode:o})"
        );
        // and it really does carry the source values (the args sidecar: the input's path and
        // content hash), which is why the mode matters
        let body = std::fs::read_to_string(&path).unwrap();
        let marker = if artifact.ends_with(".json") {
            "BLAKE3"
        } else {
            "measles"
        };
        assert!(
            body.contains(marker),
            "sanity: {artifact} should contain {marker}, else this test proves nothing"
        );
    }

    // An intermediate mode is INTERSECTED, not clamped to 0600. Stated as the rule rather than
    // as fixed bits, so it holds under a restrictive umask too.
    let group_csv = wrk.path("g.csv");
    std::fs::copy(&input, &group_csv).unwrap();
    std::fs::set_permissions(&group_csv, std::fs::Permissions::from_mode(0o640)).unwrap();
    let mut group_cmd = wrk.command("stats");
    group_cmd.args(["--stats-jsonl", "--cache-threshold", "1", "g.csv"]);
    wrk.assert_success(&mut group_cmd);
    for artifact in ["g.stats.csv", "g.stats.csv.data.jsonl", "g.stats.csv.json"] {
        let mode = std::fs::metadata(wrk.path(artifact))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(
            mode,
            umask_default & 0o640,
            "{artifact}: a 0640 CSV must yield the umask default narrowed to 0640 (got {mode:o}, \
             umask default {umask_default:o})"
        );
        assert_eq!(
            mode & 0o007,
            0,
            "{artifact}: a 0640 CSV must never yield a world-readable cache (got {mode:o})"
        );
    }
}

// The other half of #4619 for `.stats.csv`: it used to be 0600 ALWAYS - not by design, but
// because `fs::copy` stamps the source's mode onto the destination and the source was a
// `tempfile`. A world-readable CSV should get a world-readable cache so a shared machine can
// reuse it, exactly like the `.idx` and the frequency cache. Derives the expectation from a probe
// rather than hardcoding 0644, so it holds under any umask the CI runner has.
#[cfg(unix)]
#[test]
fn stats_new_cache_has_umask_default_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let wrk = Workdir::new("stats_new_cache_has_umask_default_permissions");
    wrk.create("in.csv", vec![svec!["h1"], svec!["a"], svec!["b"]]);
    let input = wrk.path("in.csv");
    std::fs::set_permissions(&input, std::fs::Permissions::from_mode(0o644)).unwrap();

    let probe = wrk.path("probe");
    std::fs::File::create(&probe).unwrap();
    let umask_default = std::fs::metadata(&probe).unwrap().permissions().mode() & 0o777;

    let mut cmd = wrk.command("stats");
    cmd.args(["--stats-jsonl", "--cache-threshold", "1", "in.csv"]);
    wrk.assert_success(&mut cmd);

    for artifact in [
        "in.stats.csv",
        "in.stats.csv.data.jsonl",
        "in.stats.csv.json",
    ] {
        let mode = std::fs::metadata(wrk.path(artifact))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(
            mode,
            umask_default & 0o644,
            "{artifact} must be the umask default narrowed by the input (got {mode:o}, umask \
             default {umask_default:o}) - a 0600 temp must not leak through the install"
        );
    }

    // and no stray temp survives a successful install
    let strays: Vec<String> = std::fs::read_dir(wrk.path("."))
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with(".qsv-"))
        .collect();
    assert!(
        strays.is_empty(),
        "a successful install left a temp file behind: {strays:?}"
    );
}

fn stats_cell(got: &[Vec<String>], row: usize, col: &str) -> String {
    let idx = got[0]
        .iter()
        .position(|h| h == col)
        .unwrap_or_else(|| panic!("no `{col}` column in {:?}", got[0]));
    got[row][idx].clone()
}

#[test]
fn stats_weighted_null_cells_do_not_inflate_quantile_total() {
    // Null cells used to add their weight to the quantile total while their (absent) values
    // never reached the ranked data, so upper targets were unreachable: Q1/Q2/Q3 came out
    // empty and the 75th/100th percentiles a fabricated 0.
    let wrk = Workdir::new("stats_weighted_null_cells_do_not_inflate_quantile_total");
    wrk.create(
        "data.csv",
        vec![
            svec!["x", "w"],
            svec!["1", "1"],
            svec!["2", "1"],
            svec!["", "1"],
            svec!["", "1"],
        ],
    );
    let mut cmd = wrk.command("stats");
    cmd.args(["--weight", "w", "--quartiles", "--mad", "--percentiles"])
        .args(["--percentile-list", "25,50,75,100", "--select", "x"])
        .arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(stats_cell(&got, 1, "q1"), "1");
    assert_eq!(stats_cell(&got, 1, "q2_median"), "1");
    assert_eq!(stats_cell(&got, 1, "q3"), "2");
    assert_eq!(stats_cell(&got, 1, "mad"), "0");
    assert_eq!(
        stats_cell(&got, 1, "percentiles"),
        "25: 1|50: 1|75: 2|100: 2"
    );
}

#[test]
fn stats_weighted_percentiles_survive_float_rounding_of_the_total() {
    // 0.1+0.2+0.3 (input order) != 0.3+0.2+0.1 (sorted order): a total summed in input
    // order sat just above the final running sum, so p100 was never reached and kept its
    // 0.0 placeholder, and p50 skipped past the exact half-way value.
    let wrk = Workdir::new("stats_weighted_percentiles_survive_float_rounding_of_the_total");
    wrk.create(
        "data.csv",
        vec![
            svec!["x", "w"],
            svec!["30", "0.1"],
            svec!["20", "0.2"],
            svec!["10", "0.3"],
        ],
    );
    let mut cmd = wrk.command("stats");
    cmd.args([
        "--weight",
        "w",
        "--percentiles",
        "--percentile-list",
        "50,100",
    ])
    .args(["--select", "x"])
    .arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(stats_cell(&got, 1, "percentiles"), "50: 10|100: 30");
}

#[test]
fn stats_weighted_percentiles_exact_rank_with_unit_weights() {
    // #5225: the target p/100 * total_weight rounded up in f64 (0.07 * 100.0 is
    // 7.000000000000001), so with unit weights on 1..=100, p7/14/28/55/56 returned the
    // next value. Nearest rank is ceil(p * 100 / 100) = p. The list is unsorted to also
    // lock in requested order.
    let wrk = Workdir::new("stats_weighted_percentiles_exact_rank_with_unit_weights");
    let mut rows = vec![svec!["v", "w"]];
    rows.extend((1..=100).map(|i| vec![i.to_string(), "1".to_string()]));
    wrk.create("data.csv", rows);
    let mut cmd = wrk.command("stats");
    cmd.args([
        "--weight",
        "w",
        "--percentiles",
        "--percentile-list",
        "56,7,14,28,55,100",
    ])
    .args(["--select", "v"])
    .arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        stats_cell(&got, 1, "percentiles"),
        "56: 56|7: 7|14: 14|28: 28|55: 55|100: 100"
    );
}

#[test]
fn stats_weighted_percentiles_exact_rank_with_fractional_weights() {
    // #5225 companion: with weights 0.29/0.71 the p29 target is exactly the first weight,
    // so p29 is 10. Comparing cum * 100 >= p * W instead missed it (0.29 * 100.0 is
    // 28.999999999999996) and returned 20; p30 is the first rank past it.
    let wrk = Workdir::new("stats_weighted_percentiles_exact_rank_with_fractional_weights");
    wrk.create(
        "data.csv",
        vec![svec!["x", "w"], svec!["10", "0.29"], svec!["20", "0.71"]],
    );
    let mut cmd = wrk.command("stats");
    cmd.args([
        "--weight",
        "w",
        "--percentiles",
        "--percentile-list",
        "29,30",
    ])
    .args(["--select", "x"])
    .arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(stats_cell(&got, 1, "percentiles"), "29: 10|30: 20");
}

#[test]
fn stats_weighted_percentiles_exact_rank_with_equal_fractional_weights() {
    // #5225 companion: with equal weights 0.013, p50 is exactly the first weight, so it
    // is 10. Multiplying first (50.0 * 0.026 / 100.0 is 0.013000000000000001) missed it
    // and returned 20.
    let wrk = Workdir::new("stats_weighted_percentiles_exact_rank_with_equal_fractional_weights");
    wrk.create(
        "data.csv",
        vec![svec!["x", "w"], svec!["10", "0.013"], svec!["20", "0.013"]],
    );
    let mut cmd = wrk.command("stats");
    cmd.args([
        "--weight",
        "w",
        "--percentiles",
        "--percentile-list",
        "50,51",
    ])
    .args(["--select", "x"])
    .arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(stats_cell(&got, 1, "percentiles"), "50: 10|51: 20");
}

#[test]
fn stats_weighted_percentiles_p100_reaches_the_total() {
    // #5225 companion: the weights 0.01 + 0.05 sum to 0.060000000000000005, and
    // 100 * W / 100 rounds above that, so a p100 target computed that way was never
    // reached and kept its 0.0 placeholder. p100 must be the last value.
    let wrk = Workdir::new("stats_weighted_percentiles_p100_reaches_the_total");
    wrk.create(
        "data.csv",
        vec![svec!["x", "w"], svec!["10", "0.01"], svec!["20", "0.05"]],
    );
    let mut cmd = wrk.command("stats");
    cmd.args([
        "--weight",
        "w",
        "--percentiles",
        "--percentile-list",
        "50,100",
    ])
    .args(["--select", "x"])
    .arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(stats_cell(&got, 1, "percentiles"), "50: 20|100: 20");
}

#[test]
fn stats_weighted_zero_and_negative_weights_excluded_from_modes() {
    // --weight docs: zero and negative weights do not contribute. They used to still become
    // mode-table keys: cardinality 3 and antimode `a` with 0 occurrences.
    for (name, w) in [("zero", "0"), ("negative", "-1")] {
        let wrk = Workdir::new(&format!(
            "stats_weighted_{name}_weights_excluded_from_modes"
        ));
        wrk.create(
            "data.csv",
            vec![
                svec!["value", "weight"],
                svec!["a", w],
                svec!["b", "2"],
                svec!["a", w],
                svec!["c", "1"],
            ],
        );
        let mut cmd = wrk.command("stats");
        cmd.args(["--weight", "weight", "--mode", "--cardinality"])
            .arg("data.csv");
        let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
        assert_eq!(stats_cell(&got, 1, "cardinality"), "2", "{name} weights");
        assert_eq!(stats_cell(&got, 1, "mode"), "b", "{name} weights");
        assert_eq!(stats_cell(&got, 1, "antimode"), "c", "{name} weights");
        assert_eq!(
            stats_cell(&got, 1, "antimode_occurrences"),
            "1",
            "{name} weights"
        );
    }
}

#[test]
fn stats_infer_boolean_requires_one_true_and_one_false_value() {
    // With the default "t*:f*" pattern, "Fiona" and "Frank" both match the FALSE side;
    // that is not a true/false pair. Control: "true"/"false" in the same file stays Boolean.
    let wrk = Workdir::new("stats_infer_boolean_requires_one_true_and_one_false_value");
    wrk.create(
        "data.csv",
        vec![
            svec!["name", "flag"],
            svec!["Fiona", "true"],
            svec!["Frank", "false"],
            svec!["Fiona", "true"],
        ],
    );
    let mut cmd = wrk.command("stats");
    cmd.arg("--infer-boolean").arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(stats_cell(&got, 1, "type"), "String");
    assert_eq!(stats_cell(&got, 2, "type"), "Boolean");
}

#[test]
#[cfg(any(feature = "feature_capable", feature = "lite"))]
fn stats_integer_sum_overflow_keeps_the_stats_cache_readable() {
    // An overflowing integer sum renders as *OVERFLOW*; the strict f64 `sum` field rejected
    // the whole cached record, so `schema` failed with "ExpectedFloat".
    let wrk = Workdir::new("stats_integer_sum_overflow_keeps_the_stats_cache_readable");
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "name"],
            svec!["9000000000000000000", "a"],
            svec!["9000000000000000000", "b"],
        ],
    );
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--stats-jsonl").arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut stats_cmd);
    // guard: the fixture really overflows, or this test proves nothing
    assert_eq!(stats_cell(&got, 1, "sum"), "*OVERFLOW*");

    let mut schema_cmd = wrk.command("schema");
    schema_cmd.arg("data.csv");
    wrk.assert_success(&mut schema_cmd);
    assert!(wrk.path("data.csv.schema.json").exists());
}

#[test]
fn stats_weighted_mad_total_matches_its_own_deviation_order() {
    // weighted_mad re-sorts by |x - median|; a total summed in VALUE order
    // (0.1+0.3+0.2 = 0.6000000000000001) put the half-weight target just above the zero
    // deviation's 0.3, so MAD came out 1 instead of 0.
    let wrk = Workdir::new("stats_weighted_mad_total_matches_its_own_deviation_order");
    wrk.create(
        "data.csv",
        vec![
            svec!["x", "w"],
            svec!["20", "0.3"],
            svec!["21", "0.2"],
            svec!["0", "0.1"],
        ],
    );
    let mut cmd = wrk.command("stats");
    cmd.args(["--weight", "w", "--mad", "--select", "x"])
        .arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(stats_cell(&got, 1, "mad"), "0");
}

#[test]
fn stats_weighted_infer_boolean_uses_the_weighted_values() {
    // Zero-weight rows are not counted in cardinality, so the true/false check must not use
    // min/max (which still see them). Case 1: Fiona/Frank (+ a 0-weight "true") is not
    // Boolean. Case 2: yes/no (+ a 0-weight "maybe", which is the min) IS Boolean.
    for (name, rows, expected) in [
        (
            "fiona_frank",
            [["Fiona", "1"], ["Frank", "1"], ["true", "0"]],
            "String",
        ),
        (
            "yes_no",
            [["yes", "1"], ["no", "1"], ["maybe", "0"]],
            "Boolean",
        ),
    ] {
        let wrk = Workdir::new(&format!(
            "stats_weighted_infer_boolean_uses_the_weighted_values_{name}"
        ));
        let mut data = vec![svec!["value", "w"]];
        data.extend(rows.iter().map(|[v, w]| svec![*v, *w]));
        wrk.create("data.csv", data);
        let mut cmd = wrk.command("stats");
        cmd.args(["--weight", "w", "--infer-boolean"])
            .arg("data.csv");
        let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
        assert_eq!(stats_cell(&got, 1, "cardinality"), "2", "{name}");
        assert_eq!(stats_cell(&got, 1, "type"), expected, "{name}");
    }
}

#[test]
fn stats_weighted_all_distinct_values_still_report_the_heaviest_mode() {
    // Every value is distinct, but the weights are not: `a` carries 5 of the 7 total weight, so
    // it is the weighted mode. The *ALL short-circuit only applies when every weight ties, and
    // then each value's occurrences is that shared weight.
    for (name, rows, mode, occurrences, antimode, antimode_occurrences) in [
        (
            "unequal",
            [["a", "5"], ["b", "1"], ["c", "1"]],
            "a",
            "5",
            "b|c",
            "1",
        ),
        (
            "equal",
            [["a", "2"], ["b", "2"], ["c", "2"]],
            "",
            "0",
            "*ALL",
            "2",
        ),
        // occurrences above u32::MAX must not saturate at 4294967295
        (
            "huge",
            [["a", "5000000000"], ["b", "1"], ["c", "1"]],
            "a",
            "5000000000",
            "b|c",
            "1",
        ),
    ] {
        let wrk = Workdir::new(&format!(
            "stats_weighted_all_distinct_values_still_report_the_heaviest_mode_{name}"
        ));
        let mut data = vec![svec!["value", "w"]];
        data.extend(rows.iter().map(|[v, w]| svec![*v, *w]));
        wrk.create("data.csv", data);
        let mut cmd = wrk.command("stats");
        cmd.args(["--mode", "--cardinality", "--weight", "w"])
            .arg("data.csv");
        let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
        assert_eq!(stats_cell(&got, 1, "mode"), mode, "{name}");
        assert_eq!(
            stats_cell(&got, 1, "mode_occurrences"),
            occurrences,
            "{name}"
        );
        assert_eq!(stats_cell(&got, 1, "antimode"), antimode, "{name}");
        assert_eq!(
            stats_cell(&got, 1, "antimode_occurrences"),
            antimode_occurrences,
            "{name}"
        );
    }
}

#[test]
fn stats_weighted_modes_long_keys_merge_across_chunks() {
    // The weighted tracker keys values by ByteKey, which stores up to 23 bytes inline and
    // spills longer ones to the heap. Mix both kinds (long ones sharing a prefix), spread the
    // repeats over every parallel chunk, and check the merged mode, cardinality and the
    // sorted, truncated antimode list.
    // qsv caps --jobs/QSV_MAX_JOBS at the CPU count, and 1 job is a single chunk with no merge,
    // so this needs >= 2 cores (same guard as frequency_parallel_worker_panic_is_an_error).
    let cores = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
    if cores < 2 {
        eprintln!(
            "skipping stats_weighted_modes_long_keys_merge_across_chunks: needs >= 2 cores to \
             exercise the chunk merge (have {cores})"
        );
        return;
    }
    let wrk = Workdir::new("stats_weighted_modes_long_keys_merge_across_chunks");
    let prefix = "a-value-long-enough-to-spill-to-the-heap-";
    let mode_key = format!("{prefix}mode");
    let runner_up = format!("{prefix}runner-up");
    // 6 + 5 + 4 repeated rows, interleaved so each chunk gets some of every key
    let mut repeated = Vec::new();
    for i in 0..6 {
        repeated.push(mode_key.clone());
        if i < 5 {
            repeated.push(runner_up.clone());
        }
        if i < 4 {
            repeated.push("short".to_string());
        }
    }
    // 12 singletons (weight 1 each): 6 long, 6 short, so more than the 10 antimodes kept
    let mut singletons: Vec<String> = (0..6).map(|i| format!("{prefix}single-{i:02}")).collect();
    singletons.extend((0..6).map(|i| format!("s{i}")));

    let mut data = vec![svec!["value", "weight"]];
    let mut singles = singletons.iter();
    for (i, v) in repeated.iter().enumerate() {
        data.push(vec![v.clone(), "1".to_string()]);
        if i % 2 == 1
            && let Some(s) = singles.next()
        {
            data.push(vec![s.clone(), "1".to_string()]);
        }
    }
    for s in singles {
        data.push(vec![s.clone(), "1".to_string()]);
    }
    assert_eq!(data.len() - 1, 27);
    wrk.create_indexed("data.csv", data);

    let mut cmd = wrk.command("stats");
    cmd.args([
        "--weight",
        "weight",
        "--cardinality",
        "--mode",
        "--jobs",
        "2",
    ])
    .arg("data.csv")
    // pin 2 jobs regardless of the caller's QSV_MAX_JOBS, and use CPU-based chunking
    // (2 chunks of 14 and 13 rows) so the chunk merge really runs
    .env("QSV_MAX_JOBS", "2")
    .env("QSV_STATS_CHUNK_MEMORY_MB", "-1")
    .env("QSV_ANTIMODES_LEN", "0");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let headers = &got[0];
    let row = &got[1];
    let col = |name: &str| {
        let idx = headers
            .iter()
            .position(|h| h == name)
            .unwrap_or_else(|| panic!("missing column {name}"));
        row[idx].as_str()
    };

    assert_eq!(col("field"), "value");
    assert_eq!(col("cardinality"), "15");
    assert_eq!(col("mode"), mode_key);
    assert_eq!(col("mode_count"), "1");
    assert_eq!(col("mode_occurrences"), "6");

    let mut sorted = singletons.clone();
    sorted.sort_unstable();
    let expected_antimodes = format!("*PREVIEW: {}", sorted[..10].join("|"));
    assert_eq!(col("antimode"), expected_antimodes);
    assert_eq!(col("antimode_count"), "12");
    assert_eq!(col("antimode_occurrences"), "1");
}

#[test]
fn stats_antimodes_len_zero_disables_truncation_without_panicking() {
    // QSV_ANTIMODES_LEN=0 is documented as "disable length limiting"; it maps to usize::MAX,
    // which was also used as a String capacity and aborted with a capacity overflow.
    let wrk = Workdir::new("stats_antimodes_len_zero_disables_truncation_without_panicking");
    wrk.create(
        "data.csv",
        vec![svec!["v"], svec!["a"], svec!["a"], svec!["b"], svec!["c"]],
    );
    let mut cmd = wrk.command("stats");
    cmd.arg("--mode")
        .env("QSV_ANTIMODES_LEN", "0")
        .arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(stats_cell(&got, 1, "antimode"), "b|c");
}

#[test]
fn stats_all_zero_integer_typing_does_not_depend_on_row_order() {
    // `00` is the integer 0 when it arrives first, so it must not be called zero-padded (and
    // the column String) just because a float arrived before it.
    for (name, rows) in [
        ("float_first", ["1.5", "00"]),
        ("zero_first", ["00", "1.5"]),
    ] {
        let wrk = Workdir::new(&format!(
            "stats_all_zero_integer_typing_does_not_depend_on_row_order_{name}"
        ));
        let mut data = vec![svec!["x"]];
        data.extend(rows.iter().map(|v| svec![*v]));
        wrk.create("data.csv", data);
        let mut cmd = wrk.command("stats");
        cmd.arg("data.csv");
        let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
        assert_eq!(stats_cell(&got, 1, "type"), "Float", "{name}");
        assert_eq!(stats_cell(&got, 1, "sum"), "1.5", "{name}");
    }
}

#[test]
fn stats_integer_sum_back_in_range_is_exact_in_any_order() {
    // 9e18 + 9e18 - 9e18 = 9e18 fits i64. A saturating i64 sum clamped at i64::MAX and then
    // printed 223372036854775807 - a plausible-looking wrong total - depending on row order.
    let big = "9000000000000000000";
    let neg = "-9000000000000000000";
    for (name, rows) in [
        ("pos_pos_neg", [big, big, neg]),
        ("pos_neg_pos", [big, neg, big]),
    ] {
        let wrk = Workdir::new(&format!(
            "stats_integer_sum_back_in_range_is_exact_in_any_order_{name}"
        ));
        let mut data = vec![svec!["x"]];
        data.extend(rows.iter().map(|v| svec![*v]));
        wrk.create("data.csv", data);
        let mut cmd = wrk.command("stats");
        cmd.arg("data.csv");
        let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
        assert_eq!(stats_cell(&got, 1, "sum"), big, "{name}");
    }
}

#[test]
fn stats_integer_sum_merged_across_chunks_is_exact() {
    // One row per chunk, so the out-of-range intermediate total is formed in Commute::merge.
    let wrk = Workdir::new("stats_integer_sum_merged_across_chunks_is_exact");
    wrk.create(
        "data.csv",
        vec![
            svec!["x"],
            svec!["9000000000000000000"],
            svec!["9000000000000000000"],
            svec!["-9000000000000000000"],
        ],
    );
    let mut idx = wrk.command("index");
    idx.arg("data.csv");
    wrk.assert_success(&mut idx);
    let mut cmd = wrk.command("stats");
    cmd.args(["--jobs", "3"])
        .env("QSV_STATS_CHUNK_MEMORY_MB", "-1")
        .arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(stats_cell(&got, 1, "sum"), "9000000000000000000");
}

#[test]
fn stats_antimode_null_is_rendered_per_value() {
    // (a) a lone NULL antimode used to render as "" (indistinguishable from "no antimode");
    // (b) a real value starting with the separator used to get a fabricated NULL prepended.
    for (name, rows, antimode) in [
        ("lone_null", [["a", "1"], ["a", "2"], ["", "3"]], "NULL"),
        (
            "leading_separator",
            [["|a", "1"], ["b", "1"], ["b", "1"]],
            "|a",
        ),
    ] {
        let wrk = Workdir::new(&format!("stats_antimode_null_is_rendered_per_value_{name}"));
        let mut data = vec![svec!["v", "w"]];
        data.extend(rows.iter().map(|[v, w]| svec![*v, *w]));
        wrk.create("data.csv", data);
        let mut cmd = wrk.command("stats");
        cmd.args(["--mode", "--cardinality"]).arg("data.csv");
        let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
        assert_eq!(stats_cell(&got, 1, "antimode"), antimode, "{name}");
        assert_eq!(stats_cell(&got, 1, "antimode_count"), "1", "{name}");
    }
}

#[test]
fn stats_null_mode_is_rendered_as_null() {
    // An empty mode read as "no mode" (the all-distinct sentinel) when NULL was in fact the most
    // common value; antimodes already render it as NULL.
    for (name, weighted) in [("unweighted", false), ("weighted", true)] {
        let wrk = Workdir::new(&format!("stats_null_mode_is_rendered_as_null_{name}"));
        wrk.create(
            "data.csv",
            vec![
                svec!["v", "w"],
                svec!["", "1"],
                svec!["", "1"],
                svec!["a", "1"],
            ],
        );
        let mut cmd = wrk.command("stats");
        cmd.arg("--mode");
        if weighted {
            cmd.args(["--weight", "w"]);
        }
        cmd.arg("data.csv");
        let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
        assert_eq!(stats_cell(&got, 1, "mode"), "NULL", "{name}");
        assert_eq!(stats_cell(&got, 1, "mode_count"), "1", "{name}");
        assert_eq!(stats_cell(&got, 1, "antimode"), "a", "{name}");
    }
}

// a file whose header sits below two preamble lines, as QSV_SNIFF_PREAMBLE detects them
fn preamble_csv() -> String {
    let mut csv = String::from("Report generated 2026-10-24\nSource: city clerk\nid,name,amount\n");
    for i in 1..=40 {
        csv.push_str(&format!("{i},n{i},{}\n", i * 10));
    }
    csv
}

#[test]
fn stats_sniff_preamble_skips_preamble_rows() {
    let wrk = Workdir::new("stats_sniff_preamble_skips_preamble_rows");
    wrk.create_from_string("p.csv", &preamble_csv());
    let mut cmd = wrk.command("stats");
    cmd.env("QSV_SNIFF_PREAMBLE", "1")
        .args(["--typesonly", "p.csv"]);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["field", "type"],
            svec!["id", "Integer"],
            svec!["name", "String"],
            svec!["amount", "Integer"],
        ]
    );
}

#[test]
fn stats_cache_not_reused_across_sniff_preamble() {
    // a cache of the file as stored (title line as the header) must not be reused once
    // QSV_SNIFF_PREAMBLE skips that line, and vice versa
    let wrk = Workdir::new("stats_cache_not_reused_across_sniff_preamble");
    wrk.create_from_string("p.csv", &preamble_csv());
    let mut cmd = wrk.command("stats");
    cmd.args(["--flexible", "--stats-jsonl", "p.csv"]);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert_eq!(got[1][0], "Report generated 2026-10-24");

    let mut cmd = wrk.command("stats");
    cmd.env("QSV_SNIFF_PREAMBLE", "1")
        .args(["--flexible", "--stats-jsonl", "p.csv"]);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let fields: Vec<&str> = got[1..].iter().map(|r| r[0].as_str()).collect();
    assert_eq!(fields, ["id", "name", "amount"]);

    let mut cmd = wrk.command("stats");
    cmd.args(["--flexible", "--stats-jsonl", "p.csv"]);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert_eq!(got[1][0], "Report generated 2026-10-24");
}

#[test]
fn stats_everything_cache_not_reused_across_sniff_preamble() {
    // an --everything cache is served to narrower requests; not across the preamble toggle
    let wrk = Workdir::new("stats_everything_cache_not_reused_across_sniff_preamble");
    wrk.create_from_string("p.csv", &preamble_csv());
    let mut cmd = wrk.command("stats");
    cmd.args(["--flexible", "--everything", "--stats-jsonl", "p.csv"]);
    wrk.assert_success(&mut cmd);

    let mut cmd = wrk.command("stats");
    cmd.env("QSV_SNIFF_PREAMBLE", "1")
        .args(["--flexible", "--stats-jsonl", "p.csv"]);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let fields: Vec<&str> = got[1..].iter().map(|r| r[0].as_str()).collect();
    assert_eq!(fields, ["id", "name", "amount"]);
}

#[test]
fn stats_cache_not_reused_across_qsv_no_headers_env() {
    // QSV_NO_HEADERS turns the header row into data, like --no-headers: the cache key and the
    // field labels follow the resolved setting, not the flag alone
    for everything in [false, true] {
        let wrk = Workdir::new(&format!(
            "stats_cache_not_reused_across_qsv_no_headers_env_{everything}"
        ));
        wrk.create_from_string("d.csv", "x,y\n1,2\n3,4\n");
        let mut cmd = wrk.command("stats");
        cmd.args(["--cache-threshold", "1", "d.csv"]);
        if everything {
            cmd.arg("--everything");
        }
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        assert_eq!([&got[1][0], &got[1][1]], ["x", "Integer"]);

        let mut cmd = wrk.command("stats");
        cmd.env("QSV_NO_HEADERS", "1")
            .args(["--cache-threshold", "1", "d.csv"]);
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let fields_types: Vec<[&str; 2]> = got[1..]
            .iter()
            .map(|r| [r[0].as_str(), r[1].as_str()])
            .collect();
        assert_eq!(
            fields_types,
            [["0", "String"], ["1", "String"]],
            "everything={everything}"
        );
    }
}

#[test]
fn stats_cache_not_reused_across_stats_separator_env() {
    for everything in [false, true] {
        let wrk = Workdir::new(&format!(
            "stats_cache_not_reused_across_stats_separator_env_{everything}"
        ));
        wrk.create_from_string("d.csv", "x\na\na\nb\nb\nc\n");
        let mode_of = |got: &[Vec<String>]| {
            let idx = got[0].iter().position(|h| h == "mode").unwrap();
            got[1][idx].clone()
        };
        let flag = if everything { "--everything" } else { "--mode" };

        let mut cmd = wrk.command("stats");
        cmd.args(["--cache-threshold", "1", flag, "d.csv"]);
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        assert_eq!(mode_of(&got), "a|b");

        let mut cmd = wrk.command("stats");
        cmd.env("QSV_STATS_SEPARATOR", ";")
            .args(["--cache-threshold", "1", "--mode", "d.csv"]);
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        assert_eq!(mode_of(&got), "a;b", "everything={everything}");
    }
}

#[test]
fn stats_sniff_whitelist_not_reused_from_another_qsv_version() {
    // a sidecar written by another qsv version forces a recompute; its sniffed date-column list
    // must be re-sniffed too, not carried into the new cache
    let wrk = Workdir::new("stats_sniff_whitelist_not_reused_from_another_qsv_version");
    wrk.create_from_string(
        "d.csv",
        "id,when,note\n1,2020-01-02,a\n2,2021-03-04,b\n3,2022-05-06,c\n",
    );
    let mut cmd = wrk.command("stats");
    cmd.args(["--infer-dates", "--cache-threshold", "1", "d.csv"]);
    wrk.assert_success(&mut cmd);

    let sidecar = wrk.path("d.stats.csv.json");
    let mut meta: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&sidecar).unwrap()).unwrap();
    assert_eq!(meta["flag_dates_whitelist"], "when");
    meta["qsv_version"] = "0.0.1".into();
    meta["flag_dates_whitelist"] = "note".into();
    std::fs::write(&sidecar, serde_json::to_string_pretty(&meta).unwrap()).unwrap();

    let mut cmd = wrk.command("stats");
    cmd.args(["--infer-dates", "--cache-threshold", "1", "d.csv"]);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert_eq!([&got[2][0], &got[2][1]], ["when", "Date"]);

    let meta: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&sidecar).unwrap()).unwrap();
    assert_eq!(meta["flag_dates_whitelist"], "when");
    assert_eq!(meta["qsv_version"], env!("CARGO_PKG_VERSION"));
}

/// `qsv stats <args> d.csv` on `csv`, as a map of each stats column to its value for row 1.
fn stats_first_row(
    name: &str,
    csv: &str,
    args: &[&str],
) -> std::collections::HashMap<String, String> {
    let wrk = Workdir::new(name);
    wrk.create_from_string("d.csv", csv);
    let mut cmd = wrk.command("stats");
    cmd.args(args).arg("d.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got[0].iter().cloned().zip(got[1].iter().cloned()).collect()
}

#[test]
fn stats_max_precision_exponent_form_floats() {
    // floats below 1e-5 or from 1e16 up render in exponent form, where the digits after the
    // "." are not the number of decimal places
    for (value, expected) in [
        ("0.000001", "6"),
        ("1.5e-7", "8"),
        ("0.0000125", "7"),
        ("1e21", "1"),
        ("123456789012345680000", "1"),
        // plain-form values are unchanged
        ("0.00001", "5"),
        ("100.125", "3"),
        ("2.0", "1"),
    ] {
        let row = stats_first_row(
            &format!("stats_max_precision_exponent_form_floats_{value}"),
            &format!("x\n{value}\n"),
            &[],
        );
        assert_eq!(row["type"], "Float", "{value}");
        assert_eq!(row["max_precision"], expected, "{value}");
    }
}

#[test]
fn stats_max_precision_ignores_non_finite_values() {
    // "NaN" and "inf" cells parse as floats; they have no decimal places to count
    let row = stats_first_row(
        "stats_max_precision_ignores_non_finite_values",
        "x\nNaN\ninf\n-inf\n",
        &[],
    );
    assert_eq!(row["type"], "Float");
    assert_eq!(row["max_precision"], "0");
}

#[test]
fn stats_weighted_all_zero_weights_have_no_quantiles() {
    // rows with a zero weight "do not contribute to the statistics": the quantiles must not
    // fall back to the unweighted values
    let row = stats_first_row(
        "stats_weighted_all_zero_weights_have_no_quantiles",
        "v,w\n1,0\n2,0\n3,0\n100,0\n",
        &["--weight", "w", "--everything"],
    );
    for stat in [
        "q1",
        "q2_median",
        "q3",
        "iqr",
        "mad",
        "percentiles",
        "skewness",
    ] {
        assert_eq!(row[stat], "", "{stat}");
    }

    let row = stats_first_row(
        "stats_weighted_all_zero_weights_have_no_quantiles_median",
        "v,w\n1,0\n2,0\n3,0\n100,0\n",
        &["--weight", "w", "--median"],
    );
    assert_eq!(row["median"], "");
}

#[test]
fn stats_weighted_all_unique_ignores_zero_weight_rows() {
    // "all unique" is judged over the positively weighted rows, the ones the mode table counts
    let row = stats_first_row(
        "stats_weighted_all_unique_ignores_zero_weight_rows",
        "v,w\na,1\nb,1\nc,1\nd,0\n",
        &["--weight", "w", "--mode", "--cardinality"],
    );
    assert_eq!(row["cardinality"], "3");
    assert_eq!(
        [
            &row["mode"],
            &row["mode_count"],
            &row["antimode"],
            &row["antimode_occurrences"]
        ],
        ["", "0", "*ALL", "1"]
    );

    // a repeated value is not all unique, even when the summed weights tie
    let row = stats_first_row(
        "stats_weighted_all_unique_ignores_zero_weight_rows_repeat",
        "v,w\na,1\na,1\nb,2\nd,0\n",
        &["--weight", "w", "--mode"],
    );
    assert_eq!([&row["mode"], &row["antimode"]], ["a|b", "a|b"]);
}

#[test]
fn stats_mode_without_cardinality_reports_all_unique() {
    // the all-unique check must not depend on --cardinality being passed too
    let csv = "x\na\nb\nc\nd\n";
    let mode_only = stats_first_row(
        "stats_mode_without_cardinality_all_unique",
        csv,
        &["--mode"],
    );
    let with_cardinality = stats_first_row(
        "stats_mode_with_cardinality_all_unique",
        csv,
        &["--mode", "--cardinality"],
    );
    for stat in [
        "mode",
        "mode_count",
        "mode_occurrences",
        "antimode",
        "antimode_count",
        "antimode_occurrences",
    ] {
        assert_eq!(mode_only[stat], with_cardinality[stat], "{stat}");
    }
    assert_eq!(mode_only["antimode"], "*ALL");
}

#[test]
fn stats_mode_of_a_column_with_no_rows_is_not_all_unique() {
    for args in [&["--mode"][..], &["--mode", "--cardinality"][..]] {
        let row = stats_first_row(
            &format!("stats_mode_of_a_column_with_no_rows_{}", args.len()),
            "x,y\n",
            args,
        );
        assert_eq!(
            [&row["mode"], &row["antimode"], &row["antimode_occurrences"]],
            ["", "", "0"],
            "{args:?}"
        );
    }
}

/// 60 rows of `x;y;z`: a semicolon-separated file under a `.csv` name.
fn semicolon_csv() -> String {
    let rows: String = (0..60)
        .map(|i| format!("{};{};row{i}\n", (i * 7) % 60, i * 2))
        .collect();
    format!("x;y;z\n{rows}")
}

#[test]
fn stats_cache_not_reused_across_qsv_sniff_delimiter_env() {
    // QSV_SNIFF_DELIMITER changes the delimiter without --delimiter: the cache key records the
    // delimiter the reader resolved, not the flag alone
    for everything in [false, true] {
        let wrk = Workdir::new(&format!(
            "stats_cache_not_reused_across_qsv_sniff_delimiter_env_{everything}"
        ));
        wrk.create_from_string("s.csv", &semicolon_csv());
        let mut cmd = wrk.command("stats");
        cmd.args(["--cache-threshold", "1", "s.csv"]);
        if everything {
            cmd.arg("--everything");
        }
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        assert_eq!([&got[1][0], &got[1][1]], ["x;y;z", "String"]);

        let mut cmd = wrk.command("stats");
        cmd.env("QSV_SNIFF_DELIMITER", "1")
            .args(["--cache-threshold", "1", "s.csv"]);
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let fields_types: Vec<[&str; 2]> = got[1..]
            .iter()
            .map(|r| [r[0].as_str(), r[1].as_str()])
            .collect();
        assert_eq!(
            fields_types,
            [["x", "Integer"], ["y", "Integer"], ["z", "String"]],
            "everything={everything}"
        );
    }
}

#[test]
fn stats_cache_not_reused_across_qsv_default_delimiter_env() {
    let wrk = Workdir::new("stats_cache_not_reused_across_qsv_default_delimiter_env");
    wrk.create_from_string("f.txt", "x;y\n1;2\n3;4\n");
    let mut cmd = wrk.command("stats");
    cmd.env("QSV_SKIP_FORMAT_CHECK", "1")
        .args(["--cache-threshold", "1", "f.txt"]);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert_eq!([&got[1][0], &got[1][1]], ["x;y", "String"]);

    let mut cmd = wrk.command("stats");
    cmd.env("QSV_SKIP_FORMAT_CHECK", "1")
        .env("QSV_DEFAULT_DELIMITER", ";")
        .args(["--cache-threshold", "1", "--output", "out.csv", "f.txt"]);
    wrk.assert_success(&mut cmd);
    let got = std::fs::read_to_string(wrk.path("out.csv")).unwrap();
    let fields_types: Vec<String> = got
        .lines()
        .skip(1)
        .map(|l| l.split(',').take(2).collect::<Vec<_>>().join(","))
        .collect();
    assert_eq!(fields_types, ["x,Integer", "y,Integer"]);
}

#[test]
#[cfg(feature = "polars")]
fn stats_cache_hit_does_not_convert_a_compressed_input() {
    // checking the cache reads the delimiter the Config resolved, which must not decompress
    // the input: a cache hit exists to skip that work
    let wrk = Workdir::new("stats_cache_hit_does_not_convert_a_compressed_input");
    std::fs::copy(
        wrk.load_test_file("boston311-100.csv.gz"),
        wrk.path("b.csv.gz"),
    )
    .unwrap();
    let mut cmd = wrk.command("stats");
    cmd.args(["--cache-threshold", "1", "b.csv.gz"]);
    wrk.assert_success(&mut cmd);

    let log_dir = wrk.path("logs");
    std::fs::create_dir_all(&log_dir).unwrap();
    let mut cmd = wrk.command("stats");
    cmd.env("QSV_LOG_LEVEL", "info")
        .env("QSV_LOG_DIR", &log_dir)
        .args(["--cache-threshold", "1", "b.csv.gz"]);
    wrk.assert_success(&mut cmd);

    let log: String = std::fs::read_dir(&log_dir)
        .unwrap()
        .map(|entry| std::fs::read_to_string(entry.unwrap().path()).unwrap())
        .collect();
    assert!(
        log.contains("already exists and is current"),
        "expected a cache hit: {log}"
    );
    assert!(
        !log.contains("converted special-format input"),
        "a cache hit converted the input: {log}"
    );
}

/// The stats columns that must not change when a "NaN" cell is added to a float column.
const NAN_BLIND_STATS: [&str; 17] = [
    "sum",
    "mean",
    "sem",
    "stddev",
    "variance",
    "cv",
    "q1",
    "q2_median",
    "q3",
    "iqr",
    "mad",
    "skewness",
    "lower_outer_fence",
    "lower_inner_fence",
    "upper_inner_fence",
    "upper_outer_fence",
    "percentiles",
];

#[test]
fn stats_nan_cells_are_skipped_by_every_numeric_statistic() {
    // a "NaN" cell parses as a float. The mean skips it, so the sum and the exact quantiles
    // must skip it too: with the NaN row, they equal the stats of the file without it.
    let without = stats_first_row(
        "stats_nan_cells_are_skipped_without",
        "v\n1.5\n3.5\n4.5\n",
        &["--everything"],
    );
    for (name, nan) in [("upper", "NaN"), ("lower", "nan"), ("allcaps", "NAN")] {
        let with = stats_first_row(
            &format!("stats_nan_cells_are_skipped_with_{name}"),
            &format!("v\n1.5\n{nan}\n3.5\n4.5\n"),
            &["--everything"],
        );
        for stat in NAN_BLIND_STATS {
            assert!(!without[stat].is_empty(), "{stat} has no value to compare");
            assert_eq!(with[stat], without[stat], "{stat} ({nan})");
        }
        // the NaN cell is a value, not a NULL
        assert_eq!(
            [
                &with["type"],
                &with["nullcount"],
                &with["sparsity"],
                &with["cardinality"]
            ],
            ["Float", "0", "0", "4"],
            "{nan}"
        );
    }
}

#[test]
fn stats_all_nan_column_has_no_sum() {
    // skipping every NaN leaves nothing summed: the sum is empty, like the mean, not 0
    let row = stats_first_row(
        "stats_all_nan_column_has_no_sum",
        "v\nNaN\nnan\nNAN\n",
        &["--everything"],
    );
    assert_eq!(
        [&row["type"], &row["sum"], &row["mean"], &row["nullcount"]],
        ["Float", "", "", "0"]
    );
}

#[test]
fn stats_all_nan_chunks_merge_into_the_other_chunks_sum() {
    // an indexed file is summed in parallel chunks; a chunk that saw only NaN cells must not
    // hide the total of the chunks that saw numbers, and an all-NaN file must stay empty
    let mut csv = String::from("v\n");
    csv.push_str(&"NaN\n".repeat(3000));
    csv.push_str(&"1.5\n".repeat(1000));
    for (name, csv, sum) in [
        ("mixed", csv, "1500"),
        ("all_nan", format!("v\n{}", "NaN\n".repeat(4000)), ""),
    ] {
        let wrk = Workdir::new(&format!("stats_all_nan_chunks_merge_{name}"));
        wrk.create_from_string("d.csv", &csv);
        let mut idx = wrk.command("index");
        idx.arg("d.csv");
        wrk.assert_success(&mut idx);
        let mut cmd = wrk.command("stats");
        cmd.args(["--jobs", "4"]).arg("d.csv");
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let row: std::collections::HashMap<_, _> =
            got[0].iter().cloned().zip(got[1].iter().cloned()).collect();
        assert_eq!(row["sum"], sum, "{name}");
    }
}

#[test]
fn stats_nan_cell_after_integers_keeps_the_integer_total() {
    // the NaN switches the column to Float without adding to the sum
    let row = stats_first_row(
        "stats_nan_cell_after_integers_keeps_the_integer_total",
        "v\n1\n2\nNaN\n",
        &[],
    );
    assert_eq!(
        [&row["type"], &row["sum"], &row["mean"]],
        ["Float", "3", "1.5"]
    );
}

/// The min/max-derived stats columns, which must also skip a "NaN" cell.
const NAN_BLIND_MINMAX_STATS: [&str; 5] = ["min", "max", "range", "sort_order", "sortiness"];

#[test]
fn stats_nan_cells_are_skipped_by_min_max() {
    // a leading NaN used to seed min AND max, and every later comparison against NaN is
    // false, so both stayed NaN for good; NaN cells elsewhere must stay harmless too
    let without = stats_first_row("stats_nan_min_max_without", "v\n1.5\n3.5\n4.5\n", &[]);
    assert_eq!(
        NAN_BLIND_MINMAX_STATS.map(|s| without[s].as_str()),
        ["1.5", "4.5", "3", "Ascending", "1"]
    );
    for (name, csv) in [
        ("first", "v\nNaN\n1.5\n3.5\n4.5\n"),
        ("middle", "v\n1.5\nnan\n3.5\n4.5\n"),
        ("last", "v\n1.5\n3.5\n4.5\nNAN\n"),
    ] {
        let with = stats_first_row(&format!("stats_nan_min_max_{name}"), csv, &[]);
        for stat in NAN_BLIND_MINMAX_STATS {
            assert_eq!(with[stat], without[stat], "{stat} (NaN {name})");
        }
    }
    // a NaN after integers widens the column to Float without becoming its min/max
    let row = stats_first_row("stats_nan_min_max_after_ints", "v\n1\n2\nNaN\n", &[]);
    assert_eq!(
        [&row["type"], &row["min"], &row["max"], &row["sort_order"]],
        ["Float", "1.0", "2.0", "Ascending"]
    );
}

#[test]
fn stats_all_nan_column_has_no_min_max() {
    // like an all-NULL column: no min, max, range or sort order, rather than "NaN"
    let row = stats_first_row("stats_all_nan_column_has_no_min_max", "v\nNaN\nnan\n", &[]);
    assert_eq!(row["type"], "Float");
    for stat in NAN_BLIND_MINMAX_STATS {
        assert_eq!(row[stat], "", "{stat}");
    }
}

#[test]
fn stats_nan_first_chunk_does_not_pin_merged_min_max() {
    // an indexed file runs in parallel chunks; neither the chunk that starts with a NaN nor
    // NaN-only chunks in the middle (an empty float MinMax) may skew the merged min/max
    let ascending =
        |r: std::ops::RangeInclusive<i32>| -> String { r.map(|i| format!("{i}.5\n")).collect() };
    for (name, csv, max, range) in [
        (
            "nan_first",
            format!("v\nNaN\n{}", ascending(1..=3999)),
            "3999.5",
            "3998",
        ),
        (
            "nan_block_middle",
            format!(
                "v\n{}{}{}",
                ascending(1..=1000),
                "NaN\n".repeat(2000),
                ascending(1001..=2000)
            ),
            "2000.5",
            "1999",
        ),
    ] {
        let wrk = Workdir::new(&format!("stats_nan_chunk_min_max_{name}"));
        wrk.create_from_string("d.csv", &csv);
        let mut idx = wrk.command("index");
        idx.arg("d.csv");
        wrk.assert_success(&mut idx);
        let mut cmd = wrk.command("stats");
        cmd.args(["--jobs", "4"]).arg("d.csv");
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let row: std::collections::HashMap<_, _> =
            got[0].iter().cloned().zip(got[1].iter().cloned()).collect();
        assert_eq!(
            [
                &row["type"],
                &row["min"],
                &row["max"],
                &row["range"],
                &row["sort_order"],
                &row["sortiness"]
            ],
            ["Float", "1.5", max, range, "Ascending", "1"],
            "{name}"
        );
    }
}

#[test]
fn stats_weighted_nan_cells_are_skipped() {
    // one NaN value used to blank the weighted mean and stddev of the whole column
    let args = ["--weight", "w", "--everything"];
    let without = stats_first_row(
        "stats_weighted_nan_cells_are_skipped_without",
        "v,w\n1.5,1\n3.5,2\n4.5,1\n",
        &args,
    );
    let with = stats_first_row(
        "stats_weighted_nan_cells_are_skipped_with",
        "v,w\n1.5,1\nNaN,1\n3.5,2\n4.5,1\n",
        &args,
    );
    for stat in NAN_BLIND_STATS {
        assert!(!without[stat].is_empty(), "{stat} has no value to compare");
        assert_eq!(with[stat], without[stat], "{stat}");
    }
}

#[test]
fn stats_inf_cells_are_not_skipped() {
    // only NaN is skipped. An "inf" cell is a value: it is the max, and the sum, mean and
    // stddev it makes infinite render as empty - as before NaN cells were skipped.
    let row = stats_first_row(
        "stats_inf_cells_are_not_skipped",
        "v\n1.5\ninf\n3.5\n4.5\n",
        &["--everything"],
    );
    assert_eq!(
        [
            &row["type"],
            &row["sum"],
            &row["mean"],
            &row["stddev"],
            &row["min"],
            &row["max"]
        ],
        ["Float", "", "", "", "1.5", "inf"]
    );
    assert_eq!(
        [&row["q1"], &row["q2_median"], &row["n_positive"]],
        ["2.5", "4", "4"]
    );
}

#[test]
fn stats_nan_cell_sums_like_a_float_cell_past_2_pow_53() {
    // a NaN makes the column Float, and a Float column's sum is an f64: past 2^53 it is no
    // longer exact, with a NaN cell just as with any float cell in its place. The all-integer
    // column keeps its exact total.
    let integers = stats_first_row(
        "stats_nan_cell_sums_like_a_float_cell_integers",
        "v\n9007199254740992\n1\n",
        &[],
    );
    assert_eq!(
        [&integers["type"], &integers["sum"]],
        ["Integer", "9007199254740993"]
    );

    let with_float = stats_first_row(
        "stats_nan_cell_sums_like_a_float_cell_float",
        "v\n9007199254740992\n1\n0.0\n",
        &[],
    );
    let with_nan = stats_first_row(
        "stats_nan_cell_sums_like_a_float_cell_nan",
        "v\n9007199254740992\n1\nNaN\n",
        &[],
    );
    assert_eq!(
        [&with_nan["type"], &with_nan["sum"]],
        ["Float", "9007199254740992"]
    );
    assert_eq!(with_nan["sum"], with_float["sum"]);
}

#[test]
fn stats_nan_cells_do_not_crash_the_exact_quantiles() {
    // With enough rows, sorting a quantile buffer that holds a NaN panicked: Rust's sort
    // detects a comparison that is not a total order. qsv 28.0.0 exits 101 on this file.
    // A handful of rows is too few for the sort to notice, so this needs a few hundred.
    let values: Vec<String> = (1..=300)
        .map(|i| {
            format!(
                "{:.2}",
                f64::from((i * 37) % 101) * 0.5 + f64::from(i) / 9.0
            )
        })
        .collect();
    let mut with_nan = values.clone();
    with_nan.insert(200, "NaN".to_string());
    with_nan.insert(40, "NaN".to_string());

    for args in [
        &["--median"][..],
        &["--quartiles"][..],
        &["--everything"][..],
    ] {
        let name = args[0].trim_start_matches('-');
        let without = stats_first_row(
            &format!("stats_nan_cells_do_not_crash_without_{name}"),
            &format!("v\n{}\n", values.join("\n")),
            args,
        );
        let with = stats_first_row(
            &format!("stats_nan_cells_do_not_crash_with_{name}"),
            &format!("v\n{}\n", with_nan.join("\n")),
            args,
        );
        let median = if name == "median" {
            "median"
        } else {
            "q2_median"
        };
        assert!(!without[median].is_empty(), "{name}");
        assert_eq!(with[median], without[median], "{name}");
        assert_eq!(with["sum"], without["sum"], "{name}");
    }
}

#[test]
fn stats_unindexed_column_fanout_matches_jobs_1() {
    // Unindexed with --jobs >= 3, compute_pipelined hands each batch to the rayon pool split by
    // column. Every column must still see its values in file order: sortiness, sort_order and
    // the lexical/first-last tracking are order-dependent, so a batch processed out of order
    // (or a batch boundary mishandled) changes the output. 5,000 rows = two full 2,048-row
    // batches plus a partial one. The weighted run also covers the once-per-batch weight parse.
    // qsv caps --jobs at the CPU count, and the fan-out needs 3 jobs.
    let cores = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
    if cores < 3 {
        eprintln!(
            "skipping stats_unindexed_column_fanout_matches_jobs_1: needs >= 3 cores to exercise \
             the column fan-out (have {cores})"
        );
        return;
    }
    let wrk = Workdir::new("stats_unindexed_column_fanout_matches_jobs_1");
    let mut rows = vec![svec!["name", "int", "float", "date", "weight"]];
    for i in 1..=5_000_u32 {
        rows.push(vec![
            // mostly ascending with periodic dips, so sortiness is neither 1 nor -1
            format!("n{:05}", if i % 7 == 0 { i / 3 } else { i }),
            ((u64::from(i) * 104_729) % 1_000_003).to_string(),
            if i % 11 == 0 {
                String::new()
            } else {
                format!("{}.{}", (i * 7919) % 50_021, i % 89)
            },
            format!("2024-{:02}-{:02}", (i % 12) + 1, (i % 28) + 1),
            match i % 5 {
                0 => "0".to_string(),
                1 => "x".to_string(),
                _ => (i % 4).to_string(),
            },
        ]);
    }
    wrk.create("data.csv", rows);
    let run = |jobs: &str, weighted: bool| {
        let mut cmd = wrk.command("stats");
        // --force: --jobs is not part of the stats-cache key. QSV_AUTOINDEX_SIZE /
        // QSV_MAX_JOBS are pinned so an inherited value can't send the --jobs 4 run down the
        // indexed path or cap it below the fan-out.
        cmd.env("QSV_AUTOINDEX_SIZE", "0")
            .env("QSV_MAX_JOBS", "4")
            .arg("--force")
            .arg("--everything")
            .arg("--infer-dates")
            .args(["--dates-whitelist", "all"])
            .args(["--jobs", jobs]);
        if weighted {
            cmd.args(["--weight", "weight"]);
        }
        cmd.arg("data.csv");
        let output = cmd.output().unwrap();
        assert!(
            output.status.success(),
            "stats --jobs {jobs} (weighted: {weighted}) failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).into_owned()
    };
    for weighted in [false, true] {
        let sequential = run("1", weighted);
        assert!(
            sequential.contains("sortiness"),
            "--everything output lost sortiness"
        );
        assert_eq!(
            sequential,
            run("4", weighted),
            "column fan-out output differs from --jobs 1 (weighted: {weighted})"
        );
    }
}

/// Backdates `name`, so a cache written next is newer even where mtimes are coarse.
fn backdate(wrk: &Workdir, name: &str) {
    crate::set_mtime(
        wrk.path(name),
        std::time::SystemTime::now() - std::time::Duration::from_secs(60),
    );
}

#[test]
fn stats_output_to_an_alias_of_the_cache_keeps_it() {
    // `./data.stats.csv` names the cached stats CSV, and copying a file onto itself empties it
    let wrk = Workdir::new("stats_output_to_an_alias_of_the_cache_keeps_it");
    wrk.create_from_string("data.csv", "v\n1\n2\n");
    backdate(&wrk, "data.csv");
    let mut cmd = wrk.command("stats");
    cmd.args(["--cache-threshold", "1", "data.csv"]);
    wrk.assert_success(&mut cmd);
    let cached = wrk.read_to_string("data.stats.csv").unwrap();
    assert!(!cached.is_empty());

    let absolute = wrk.path("data.stats.csv").to_string_lossy().to_string();
    for output in ["./data.stats.csv", absolute.as_str()] {
        let mut cmd = wrk.command("stats");
        cmd.args(["data.csv", "--output", output]);
        wrk.assert_success(&mut cmd);
        assert_eq!(
            wrk.read_to_string("data.stats.csv").unwrap(),
            cached,
            "{output}"
        );
    }
}

#[test]
fn stats_json_output_to_the_cache_is_an_error() {
    // JSON written over the stats CSV would be served as the cached stats by later runs
    let wrk = Workdir::new("stats_json_output_to_the_cache_is_an_error");
    wrk.create_from_string("data.csv", "v\n1\n2\n");
    backdate(&wrk, "data.csv");
    let mut cmd = wrk.command("stats");
    cmd.args(["--cache-threshold", "1", "data.csv"]);
    wrk.assert_success(&mut cmd);
    let cached = wrk.read_to_string("data.stats.csv").unwrap();

    for format in ["--jsonl", "--pretty-json"] {
        // a cache hit, then a recompute
        for extra in ["--cache-threshold=1", "--force"] {
            let mut cmd = wrk.command("stats");
            cmd.args([format, extra, "--output", "./data.stats.csv", "data.csv"]);
            let stderr = wrk.stderr_on_error(&mut cmd);
            assert!(stderr.contains("stats cache"), "{format} {extra}: {stderr}");
            assert_eq!(
                wrk.read_to_string("data.stats.csv").unwrap(),
                cached,
                "{format} {extra}"
            );
        }
    }
}

#[test]
fn stats_cache_invalidates_on_comment_char_change() {
    // QSV_COMMENT_CHAR decides which rows are read, so it is part of cache validity
    let wrk = Workdir::new("stats_cache_invalidates_on_comment_char_change");
    wrk.create_from_string("data.csv", "name,v\na,1\n#b,100\n");
    backdate(&wrk, "data.csv");

    for flag in ["--cardinality", "--everything"] {
        let mut cmd = wrk.command("stats");
        cmd.env("QSV_COMMENT_CHAR", "#").args([
            "--force",
            "--cache-threshold",
            "1",
            flag,
            "data.csv",
        ]);
        assert_eq!(
            stats_cell(&wrk.read_stdout::<Vec<Vec<String>>>(&mut cmd), 2, "sum"),
            "1"
        );

        let mut cmd = wrk.command("stats");
        cmd.args([flag, "data.csv"]);
        assert_eq!(
            stats_cell(&wrk.read_stdout::<Vec<Vec<String>>>(&mut cmd), 2, "sum"),
            "101",
            "{flag}"
        );
    }
}

#[test]
fn stats_everything_cache_is_not_shared_across_extensions() {
    // data.tsv and data.tab share data.stats.csv, and here their size and delimiter too
    let wrk = Workdir::new("stats_everything_cache_is_not_shared_across_extensions");
    wrk.create_from_string("data.tsv", "v\n1\n2\n");
    wrk.create_from_string("data.tab", "v\n8\n9\n");
    backdate(&wrk, "data.tsv");
    backdate(&wrk, "data.tab");
    let mut cmd = wrk.command("stats");
    cmd.args(["--everything", "--cache-threshold", "1", "data.tsv"]);
    assert_eq!(
        stats_cell(&wrk.read_stdout::<Vec<Vec<String>>>(&mut cmd), 1, "sum"),
        "3"
    );

    let mut cmd = wrk.command("stats");
    cmd.arg("data.tab");
    assert_eq!(
        stats_cell(&wrk.read_stdout::<Vec<Vec<String>>>(&mut cmd), 1, "sum"),
        "17"
    );
}

#[test]
fn stats_median_is_not_served_from_an_everything_cache() {
    // --everything has q2_median (blank for two values), not the median column --median adds
    let wrk = Workdir::new("stats_median_is_not_served_from_an_everything_cache");
    wrk.create_from_string("data.csv", "v\n1\n2\n");
    backdate(&wrk, "data.csv");
    let mut cmd = wrk.command("stats");
    cmd.args(["--everything", "--cache-threshold", "1", "data.csv"]);
    wrk.assert_success(&mut cmd);

    let mut cmd = wrk.command("stats");
    cmd.args(["--median", "data.csv"]);
    assert_eq!(
        stats_cell(&wrk.read_stdout::<Vec<Vec<String>>>(&mut cmd), 1, "median"),
        "1.5"
    );
}

#[cfg(unix)]
#[test]
fn stats_cache_never_destroys_a_linked_input() {
    let wrk = Workdir::new("stats_cache_never_destroys_a_linked_input");
    let csv = "v\n1\n2\n";

    // a sidecar path that links to the input: only the link may be replaced
    for hard in [false, true] {
        wrk.create_from_string("data.csv", csv);
        let sidecar = wrk.path("data.stats.csv.json");
        if hard {
            std::fs::hard_link(wrk.path("data.csv"), &sidecar).unwrap();
        } else {
            std::os::unix::fs::symlink("data.csv", &sidecar).unwrap();
        }
        let mut cmd = wrk.command("stats");
        cmd.args(["--cache-threshold", "1", "data.csv"]);
        wrk.assert_success(&mut cmd);
        assert_eq!(
            wrk.read_to_string("data.csv").unwrap(),
            csv,
            "hard link: {hard}"
        );
        assert!(
            wrk.read_to_string("data.stats.csv.json")
                .unwrap()
                .contains("canonical_stats_path")
        );
        std::fs::remove_file(&sidecar).unwrap();
        std::fs::remove_file(wrk.path("data.stats.csv")).unwrap();
    }

    // an input that links to where a cache file goes: the cache would replace the data
    for (stem, weight) in [("linked.stats", None), ("linked.stats.weighted", Some("v"))] {
        for suffix in ["csv", "csv.json", "csv.data.jsonl"] {
            let target = format!("{stem}.{suffix}");
            wrk.create_from_string(&target, csv);
            backdate(&wrk, &target);
            std::os::unix::fs::symlink(&target, wrk.path("linked.csv")).unwrap();
            for extra in [
                "--cache-threshold=1",
                "--cache-threshold=0",
                "--force",
                "--stats-jsonl",
            ] {
                let mut cmd = wrk.command("stats");
                cmd.args([extra, "linked.csv"]);
                if let Some(weight) = weight {
                    cmd.args(["--weight", weight]);
                }
                let stderr = wrk.stderr_on_error(&mut cmd);
                assert!(stderr.contains("stats cache"), "{target} {extra}: {stderr}");
                assert_eq!(
                    wrk.read_to_string(&target).unwrap(),
                    csv,
                    "{target} {extra}"
                );
            }
            std::fs::remove_file(wrk.path("linked.csv")).unwrap();
            std::fs::remove_file(wrk.path(&target)).unwrap();
        }
    }
}

#[test]
fn stats_output_to_the_other_weight_cache_is_an_error() {
    // weighted and unweighted stats have separate caches, each served by its own later runs
    let wrk = Workdir::new("stats_output_to_the_other_weight_cache_is_an_error");
    wrk.create_from_string("data.csv", "v,w\n1,1\n2,3\n");
    backdate(&wrk, "data.csv");
    let unweighted: &[&str] = &[];
    let weighted: &[&str] = &["--weight", "w"];

    for (cache, cache_args, other_args) in [
        ("data.stats.csv", unweighted, weighted),
        ("data.stats.weighted.csv", weighted, unweighted),
    ] {
        // no cache there yet, so it is an ordinary output file, however often it is written
        for _ in 0..2 {
            let mut cmd = wrk.command("stats");
            cmd.args(["data.csv", "--output", cache]).args(other_args);
            wrk.assert_success(&mut cmd);
        }

        let mut cmd = wrk.command("stats");
        cmd.args(["--cache-threshold", "1", "data.csv"])
            .args(cache_args);
        wrk.assert_success(&mut cmd);
        let cached = wrk.read_to_string(cache).unwrap();

        for format in [None, Some("--jsonl"), Some("--pretty-json")] {
            let mut cmd = wrk.command("stats");
            cmd.args(["data.csv", "--output", cache])
                .args(other_args)
                .args(format);
            let stderr = wrk.stderr_on_error(&mut cmd);
            assert!(
                stderr.contains("stats cache"),
                "{cache} {format:?}: {stderr}"
            );
            assert_eq!(
                wrk.read_to_string(cache).unwrap(),
                cached,
                "{cache} {format:?}"
            );
        }
        std::fs::remove_file(wrk.path(cache).with_extension("csv.json")).unwrap();
    }
}

#[test]
fn stats_jsonl_consumers_check_the_comment_char() {
    // #b breaks the sort order, but only once QSV_COMMENT_CHAR stops hiding it
    let wrk = Workdir::new("stats_jsonl_consumers_check_the_comment_char");
    wrk.create_from_string("data.csv", "c\napple\n#b\nbanana\ncherry\n");
    backdate(&wrk, "data.csv");
    let mut cmd = wrk.command("stats");
    cmd.env("QSV_COMMENT_CHAR", "#").args([
        "--cardinality",
        "--stats-jsonl",
        "--cache-threshold",
        "1",
        "data.csv",
    ]);
    wrk.assert_success(&mut cmd);

    let mut cmd = wrk.command("sortcheck");
    cmd.env("QSV_COMMENT_CHAR", "#").arg("data.csv");
    wrk.assert_success(&mut cmd);

    let mut cmd = wrk.command("sortcheck");
    cmd.arg("data.csv");
    wrk.assert_err(&mut cmd);
}

#[test]
fn stats_jsonl_older_than_its_metadata_is_not_trusted() {
    // A run without --stats-jsonl replaces the metadata but not the JSONL, so the metadata then
    // vouches for parsing options the JSONL was not built with.
    let wrk = Workdir::new("stats_jsonl_older_than_its_metadata_is_not_trusted");
    wrk.create_from_string("data.csv", "c\napple\n#b\nbanana\ncherry\n");
    crate::set_mtime(
        wrk.path("data.csv"),
        std::time::SystemTime::now() - std::time::Duration::from_secs(120),
    );
    let mut cmd = wrk.command("stats");
    cmd.env("QSV_COMMENT_CHAR", "#").args([
        "--cardinality",
        "--stats-jsonl",
        "--cache-threshold",
        "1",
        "data.csv",
    ]);
    wrk.assert_success(&mut cmd);
    backdate(&wrk, "data.stats.csv.data.jsonl");

    let mut cmd = wrk.command("stats");
    cmd.args(["--cardinality", "--cache-threshold", "1", "data.csv"]);
    wrk.assert_success(&mut cmd);

    let mut cmd = wrk.command("sortcheck");
    cmd.arg("data.csv");
    wrk.assert_err(&mut cmd);

    // qsvdp has no extsort
    #[cfg(any(feature = "feature_capable", feature = "lite"))]
    {
        let mut cmd = wrk.command("index");
        cmd.arg("data.csv");
        wrk.assert_success(&mut cmd);
        let mut cmd = wrk.command("extsort");
        cmd.args(["--select", "c", "data.csv"]);
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        assert_eq!(
            got,
            vec![
                svec!["c"],
                svec!["#b"],
                svec!["apple"],
                svec!["banana"],
                svec!["cherry"]
            ]
        );
    }
}

#[test]
fn stats_jsonl_consumers_refuse_a_cache_with_no_recorded_comment_char() {
    // older releases did not record it, so such a cache may have been built with one set
    let wrk = Workdir::new("stats_jsonl_consumers_refuse_a_cache_with_no_recorded_comment_char");
    wrk.create_from_string("data.csv", "c\napple\n#b\nbanana\ncherry\n");
    backdate(&wrk, "data.csv");
    let mut cmd = wrk.command("stats");
    cmd.env("QSV_COMMENT_CHAR", "#").args([
        "--cardinality",
        "--stats-jsonl",
        "--cache-threshold",
        "1",
        "data.csv",
    ]);
    wrk.assert_success(&mut cmd);

    let sidecar = wrk.path("data.stats.csv.json");
    let mut metadata: serde_json::Value =
        serde_json::from_str(&wrk.read_to_string("data.stats.csv.json").unwrap()).unwrap();
    assert_eq!(
        metadata.as_object_mut().unwrap().remove("comment_char"),
        Some(serde_json::json!("#"))
    );
    std::fs::write(&sidecar, metadata.to_string()).unwrap();
    // still older than the JSONL, so only the missing value can refuse the cache
    crate::set_mtime(
        &sidecar,
        std::time::SystemTime::now() - std::time::Duration::from_secs(30),
    );

    let mut cmd = wrk.command("sortcheck");
    cmd.arg("data.csv");
    wrk.assert_err(&mut cmd);

    // stats must refuse it too, or it would keep a cache its consumers never accept
    let mut cmd = wrk.command("stats");
    cmd.args(["--cardinality", "--cache-threshold", "1", "data.csv"]);
    wrk.assert_success(&mut cmd);
    let metadata: serde_json::Value =
        serde_json::from_str(&wrk.read_to_string("data.stats.csv.json").unwrap()).unwrap();
    assert_eq!(metadata["comment_char"], "");
}
