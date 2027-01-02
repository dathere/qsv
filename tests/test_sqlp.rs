use crate::workdir::Workdir;

macro_rules! sqlp_test {
    ($name:ident, $fun:expr_2021) => {
        mod $name {
            use std::process;

            #[allow(unused_imports)]
            use super::{make_rows, setup};
            use crate::workdir::Workdir;

            #[test]
            fn headers() {
                let wrk = setup(stringify!($name));
                let mut cmd = wrk.command("sqlp");
                cmd.args(&["cities.csv", "places.csv"]);
                $fun(wrk, cmd);
            }
        }
    };
}

fn setup(name: &str) -> Workdir {
    let cities = vec![
        svec!["city", "state"],
        svec!["Boston", "MA"],
        svec!["New York", "NY"],
        svec!["San Francisco", "CA"],
        svec!["Buffalo", "NY"],
    ];
    let places = vec![
        svec!["city", "place"],
        svec!["Boston", "Logan Airport"],
        svec!["Boston", "Boston Garden"],
        svec!["Buffalo", "Ralph Wilson Stadium"],
        svec!["Orlando", "Disney World"],
    ];

    let wrk = Workdir::new(name);
    wrk.create("cities.csv", cities);
    wrk.create("places.csv", places);
    wrk
}

fn make_rows(left_only: bool, rows: Vec<Vec<String>>) -> Vec<Vec<String>> {
    let mut all_rows = vec![];
    if left_only {
        all_rows.push(svec!["city", "state"]);
    } else {
        all_rows.push(svec!["city", "state", "city:places", "place"]);
    }
    all_rows.extend(rows);
    all_rows
}

sqlp_test!(
    sqlp_join_inner,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("select * from cities inner join places on cities.city = places.city");
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = make_rows(
            false,
            vec![
                svec!["Boston", "MA", "Boston", "Logan Airport"],
                svec!["Boston", "MA", "Boston", "Boston Garden"],
                svec!["Buffalo", "NY", "Buffalo", "Ralph Wilson Stadium"],
            ],
        );
        // sqlp exposes no ordering option and its join output is nondeterministic
        // run to run; assert content, not order.
        assert_eq!(
            crate::workdir::sorted_rows(got),
            crate::workdir::sorted_rows(expected)
        );
    }
);

sqlp_test!(
    sqlp_right_join,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("select * from cities right join places on cities.city = places.city");
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = make_rows(
            false,
            vec![
                svec!["Boston", "MA", "Boston", "Logan Airport"],
                svec!["Boston", "MA", "Boston", "Boston Garden"],
                svec!["Buffalo", "NY", "Buffalo", "Ralph Wilson Stadium"],
                svec!["", "", "Orlando", "Disney World"],
            ],
        );
        // sqlp exposes no ordering option and its join output is nondeterministic
        // run to run; assert content, not order.
        assert_eq!(
            crate::workdir::sorted_rows(got),
            crate::workdir::sorted_rows(expected)
        );
    }
);

sqlp_test!(
    sqlp_join_outer_left,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("select * from cities left outer join places on cities.city = places.city");
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = make_rows(
            false,
            vec![
                svec!["Boston", "MA", "Boston", "Logan Airport"],
                svec!["Boston", "MA", "Boston", "Boston Garden"],
                svec!["New York", "NY", "", ""],
                svec!["San Francisco", "CA", "", ""],
                svec!["Buffalo", "NY", "Buffalo", "Ralph Wilson Stadium"],
            ],
        );
        // sqlp exposes no ordering option and its join output is nondeterministic
        // run to run; assert content, not order.
        assert_eq!(
            crate::workdir::sorted_rows(got),
            crate::workdir::sorted_rows(expected)
        );
    }
);

sqlp_test!(
    sqlp_join_outer_full,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("select * from cities full outer join places on cities.city = places.city");
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = vec![
            svec!["city", "state", "city:places", "place"],
            svec!["Boston", "MA", "Boston", "Logan Airport"],
            svec!["Boston", "MA", "Boston", "Boston Garden"],
            svec!["Buffalo", "NY", "Buffalo", "Ralph Wilson Stadium"],
            svec!["", "", "Orlando", "Disney World"],
            svec!["New York", "NY", "", ""],
            svec!["San Francisco", "CA", "", ""],
        ];
        // sqlp exposes no ordering option and its join output is nondeterministic
        // run to run; assert content, not order.
        assert_eq!(
            crate::workdir::sorted_rows(got),
            crate::workdir::sorted_rows(expected)
        );
    }
);

#[test]
fn sqlp_join_cross() {
    let wrk = Workdir::new("join_cross");
    wrk.create(
        "letters.csv",
        vec![svec!["h1", "h2"], svec!["a", "b"], svec!["c", "d"]],
    );
    wrk.create(
        "numbers.csv",
        vec![svec!["h3", "h4"], svec!["1", "2"], svec!["3", "4"]],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.args(["letters.csv", "numbers.csv"])
        .arg("select * from letters cross join numbers");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["h1", "h2", "h3", "h4"],
        svec!["a", "b", "1", "2"],
        svec!["a", "b", "3", "4"],
        svec!["c", "d", "1", "2"],
        svec!["c", "d", "3", "4"],
    ];
    // sqlp exposes no ordering option and its join output is nondeterministic
    // run to run; assert content, not order.
    assert_eq!(
        crate::workdir::sorted_rows(got),
        crate::workdir::sorted_rows(expected)
    );
}

#[test]
fn sqlp_join_same_colname_1820() {
    let wrk = Workdir::new("sqlp_join_same_colname_1820");
    wrk.create("one.csv", vec![svec!["id", "data"], svec!["1", "open"]]);
    wrk.create("two.csv", vec![svec!["id", "data"], svec!["1", "closed"]]);

    let mut cmd = wrk.command("sqlp");
    cmd.args(["one.csv", "two.csv"])
        .arg("SELECT _t_1.id, _t_2.data FROM _t_1 JOIN _t_2 ON _t_1.id = _t_2.id");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["id", "data"], svec!["1", "closed"]];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_boston311_groupby_orderby() {
    let wrk = Workdir::new("sqlp_boston311_groupby_orderby");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("sqlp");

    // we quote "boston311-100" as contains a hyphen in its name, which is a special character
    // in SQL, so we need to make it a quoted identifier
    cmd.arg(&test_file)
        .arg(r#"select ward, count(*) as cnt from "boston311-100" group by ward order by cnt desc, ward asc"#);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["ward", "cnt"],
        svec!["Ward 3", "10"],
        svec!["Ward 6", "7"],
        svec!["Ward 1", "6"],
        svec!["3", "5"],
        svec!["Ward 20", "5"],
        svec!["Ward 4", "5"],
        svec!["Ward 5", "5"],
        svec!["14", "4"],
        svec!["Ward 13", "4"],
        svec!["Ward 16", "4"],
        svec!["Ward 18", "3"],
        svec!["Ward 19", "3"],
        svec!["Ward 7", "3"],
        svec!["Ward 8", "3"],
        svec!["03", "2"],
        svec!["17", "2"],
        svec!["22", "2"],
        svec!["Ward 11", "2"],
        svec!["Ward 21", "2"],
        svec![" ", "1"],
        svec!["01", "1"],
        svec!["02", "1"],
        svec!["04", "1"],
        svec!["06", "1"],
        svec!["07", "1"],
        svec!["1", "1"],
        svec!["10", "1"],
        svec!["16", "1"],
        svec!["18", "1"],
        svec!["19", "1"],
        svec!["21", "1"],
        svec!["7", "1"],
        svec!["8", "1"],
        svec!["9", "1"],
        svec!["Ward 10", "1"],
        svec!["Ward 12", "1"],
        svec!["Ward 14", "1"],
        svec!["Ward 15", "1"],
        svec!["Ward 17", "1"],
        svec!["Ward 2", "1"],
        svec!["Ward 22", "1"],
        svec!["Ward 9", "1"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_boston311_groupby_orderby_all() {
    let wrk = Workdir::new("sqlp_boston311_groupby_orderby_all");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("sqlp");

    cmd.arg(&test_file)
        .arg(r#"select ward, count(*) as cnt from "boston311-100" group by ward order by all"#);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["ward", "cnt"],
        svec![" ", "1"],
        svec!["01", "1"],
        svec!["02", "1"],
        svec!["03", "2"],
        svec!["04", "1"],
        svec!["06", "1"],
        svec!["07", "1"],
        svec!["1", "1"],
        svec!["10", "1"],
        svec!["14", "4"],
        svec!["16", "1"],
        svec!["17", "2"],
        svec!["18", "1"],
        svec!["19", "1"],
        svec!["21", "1"],
        svec!["22", "2"],
        svec!["3", "5"],
        svec!["7", "1"],
        svec!["8", "1"],
        svec!["9", "1"],
        svec!["Ward 1", "6"],
        svec!["Ward 10", "1"],
        svec!["Ward 11", "2"],
        svec!["Ward 12", "1"],
        svec!["Ward 13", "4"],
        svec!["Ward 14", "1"],
        svec!["Ward 15", "1"],
        svec!["Ward 16", "4"],
        svec!["Ward 17", "1"],
        svec!["Ward 18", "3"],
        svec!["Ward 19", "3"],
        svec!["Ward 2", "1"],
        svec!["Ward 20", "5"],
        svec!["Ward 21", "2"],
        svec!["Ward 22", "1"],
        svec!["Ward 3", "10"],
        svec!["Ward 4", "5"],
        svec!["Ward 5", "5"],
        svec!["Ward 6", "7"],
        svec!["Ward 7", "3"],
        svec!["Ward 8", "3"],
        svec!["Ward 9", "1"],
    ];
    assert_eq!(got, expected);
}

// Verify the SQL-standard FILTER (WHERE …) aggregate modifier added in
// Polars PR https://github.com/pola-rs/polars/pull/27564 works through
// sqlp. The data + assertions mirror that PR's docstring example so the
// expected numbers are easy to cross-check: for group "aa" the
// unfiltered SUM(x) is 105.375 and SUM(x) FILTER (WHERE y > 250) is
// 44.875 (only the rows where y > 250 contribute); for "bb" the
// unfiltered SUM(x) is -43.75 and the filtered SUM is 6.5.
#[test]
fn sqlp_aggregate_filter() {
    let wrk = Workdir::new("sqlp_aggregate_filter");
    wrk.create(
        "data.csv",
        vec![
            svec!["grp", "x", "y"],
            svec!["aa", "60.5", "100"],
            svec!["bb", "-50.25", "200"],
            svec!["aa", "42.75", "300"],
            svec!["bb", "-3.5", "400"],
            svec!["aa", "2.125", "500"],
            svec!["bb", "10.0", "600"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv").arg(
        "SELECT grp, SUM(x) AS sum_x, SUM(x) FILTER (WHERE y > 250) AS sum_x_when_y_gt_250, \
         COUNT(*) FILTER (WHERE y > 250) AS n_y_gt_250 FROM data GROUP BY grp ORDER BY grp",
    );

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["grp", "sum_x", "sum_x_when_y_gt_250", "n_y_gt_250"],
        svec!["aa", "105.375", "44.875", "2"],
        svec!["bb", "-43.75", "6.5", "2"],
    ];
    assert_eq!(got, expected);
}

#[test]
// #[ignore = "temporarily disable due to a bug in polars aliasing"]
fn sqlp_boston311_groupby_orderby_with_table_alias() {
    let wrk = Workdir::new("sqlp_boston311_groupby_orderby");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("sqlp");

    // we use _t_1 alias as "boston311-100" contains a hyphen in its name, which is a special
    // character in SQL
    cmd.arg(&test_file)
        .arg("select ward, count(*) as cnt from _t_1 group by ward order by cnt desc, ward asc");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["ward", "cnt"],
        svec!["Ward 3", "10"],
        svec!["Ward 6", "7"],
        svec!["Ward 1", "6"],
        svec!["3", "5"],
        svec!["Ward 20", "5"],
        svec!["Ward 4", "5"],
        svec!["Ward 5", "5"],
        svec!["14", "4"],
        svec!["Ward 13", "4"],
        svec!["Ward 16", "4"],
        svec!["Ward 18", "3"],
        svec!["Ward 19", "3"],
        svec!["Ward 7", "3"],
        svec!["Ward 8", "3"],
        svec!["03", "2"],
        svec!["17", "2"],
        svec!["22", "2"],
        svec!["Ward 11", "2"],
        svec!["Ward 21", "2"],
        svec![" ", "1"],
        svec!["01", "1"],
        svec!["02", "1"],
        svec!["04", "1"],
        svec!["06", "1"],
        svec!["07", "1"],
        svec!["1", "1"],
        svec!["10", "1"],
        svec!["16", "1"],
        svec!["18", "1"],
        svec!["19", "1"],
        svec!["21", "1"],
        svec!["7", "1"],
        svec!["8", "1"],
        svec!["9", "1"],
        svec!["Ward 10", "1"],
        svec!["Ward 12", "1"],
        svec!["Ward 14", "1"],
        svec!["Ward 15", "1"],
        svec!["Ward 17", "1"],
        svec!["Ward 2", "1"],
        svec!["Ward 22", "1"],
        svec!["Ward 9", "1"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_boston311_wnull_value() {
    let wrk = Workdir::new("sqlp_boston311_wnull_value");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("sqlp");

    cmd.arg(&test_file)
        .args(["--wnull-value", "Not Specified"])
        .arg(
            "select location_street_name, location_zipcode from _t_1 where location_zipcode is \
             null order by location_street_name limit 5",
        );

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["location_street_name", "location_zipcode"],
        svec!["INTERSECTION Asticou Rd & Washington St", "Not Specified"],
        svec![
            "INTERSECTION Charles River Plz & Cambridge St",
            "Not Specified"
        ],
        svec!["INTERSECTION Columbia Rd & E Cottage St", "Not Specified"],
        svec!["INTERSECTION E Canton St & Albany St", "Not Specified"],
        svec![
            "INTERSECTION Gallivan Blvd & Washington St",
            "Not Specified"
        ],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_decimal_comma_issue_1050() {
    let wrk = Workdir::new("sqlp_decimal_comma_issue_1050");
    let test_file = wrk.load_test_file("progetti_sample_10.csv");

    let mut cmd = wrk.command("sqlp");

    cmd.arg(&test_file)
        .arg("--decimal-comma")
        .args(["--delimiter", ";"])
        .arg("select COD_LOCALE_PROGETTO, FINANZ_UE from _t_1");

    let got: String = wrk.stdout(&mut cmd);
    let expected = r#"COD_LOCALE_PROGETTO;FINANZ_UE
1AGCOE1627;6328008,44
1AGCOE2113;344203,2
1AGCOE645;491260,0
1AGCOE705;522811,32
1AGCOE706;460463,85
1ANPALINP-001;141566507,74
1ANPALINP-CLP-00002;47325000,0
1ANPALINP-CLP-00003;78450000,0
1ANPALINP-CLP-00004;67500000,0
1ANPALVAO1C001;6416,62"#;
    assert_eq!(got, expected);
}

#[test]
fn sqlp_null_aware_equality_checks() {
    let wrk = Workdir::new("sqlp_null_aware_equality_checks");
    wrk.create(
        "test_null.csv",
        vec![
            svec!["a", "b"],
            svec!["1", "1"],
            svec!["", ""],
            svec!["3", "3"],
            svec!["6", "4"],
            svec!["5", ""],
        ],
    );

    let mut cmd = wrk.command("sqlp");

    cmd.arg("test_null.csv")
        .args(["--wnull-value", "NULL"])
        .arg(
            r#"SELECT (a = b) as "1_eq_unaware",
           (a != b) as "2_neq_unaware", 
           (a <=> b) as "3_eq_aware", 
           (a IS NOT DISTINCT FROM b) as "4_eq_aware", 
           (a IS DISTINCT FROM b) as "5_neq_aware" 
         FROM test_null"#,
        );

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec![
            "1_eq_unaware",
            "2_neq_unaware",
            "3_eq_aware",
            "4_eq_aware",
            "5_neq_aware"
        ],
        svec!["true", "false", "true", "true", "false"],
        svec!["NULL", "NULL", "true", "true", "false"],
        svec!["true", "false", "true", "true", "false"],
        svec!["false", "true", "false", "false", "true"],
        svec!["NULL", "NULL", "false", "false", "true"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_rnull_values_wnull_value() {
    let wrk = Workdir::new("sqlp_rnull_values_wnull_value");
    wrk.create(
        "test_null.csv",
        vec![
            svec!["a", "b"],
            svec!["1", "Nothing"],
            svec!["2", "NA"],
            svec!["3", "Dunno"],
            svec!["4", "4"],
            svec!["5", ""],
            svec!("6", "6"),
            svec!("7", "DUNNO"),
        ],
    );

    let mut cmd = wrk.command("sqlp");

    cmd.arg("test_null.csv")
        .args(["--rnull-values", "Nothing,NA,<empty string>,Dunno"])
        .args(["--wnull-value", "NULL"])
        .arg("SELECT * FROM test_null");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["a", "b"],
        svec!["1", "NULL"],
        svec!["2", "NULL"],
        svec!["3", "NULL"],
        svec!["4", "4"],
        svec!["5", "NULL"],
        svec!["6", "6"],
        svec!["7", "DUNNO"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_regex_operators() {
    let wrk = Workdir::new("sqlp_regex_operators");
    wrk.create(
        "test_regex.csv",
        vec![
            svec!["n", "sval"],
            svec!["1", "ABC"],
            svec!["2", "abc"],
            svec!["3", "000"],
            svec!["4", "A0C"],
            svec!["5", "a0c"],
        ],
    );

    // ~ operator - contains pattern (case-sensitive)
    let mut cmd = wrk.command("sqlp");
    cmd.arg("test_regex.csv")
        .arg(r#"SELECT * FROM test_regex WHERE sval ~ '\d'"#);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["n", "sval"],
        svec!["3", "000"],
        svec!["4", "A0C"],
        svec!["5", "a0c"],
    ];
    assert_eq!(got, expected);

    // ~* operator - contains pattern (case-insensitive)
    let mut cmd = wrk.command("sqlp");
    cmd.arg("test_regex.csv")
        .arg(r#"SELECT * FROM test_regex WHERE sval ~* '^a0'"#);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["n", "sval"], svec!["4", "A0C"], svec!["5", "a0c"]];
    assert_eq!(got, expected);

    // !~ operator - does not contain pattern (case-sensitive)
    let mut cmd = wrk.command("sqlp");
    cmd.arg("test_regex.csv")
        .arg(r#"SELECT * FROM test_regex WHERE sval !~ '^a0'"#);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["n", "sval"],
        svec!["1", "ABC"],
        svec!["2", "abc"],
        svec!["3", "000"],
        svec!["4", "A0C"],
    ];
    assert_eq!(got, expected);

    // !~* operator - does not contain pattern (case-insensitive)
    let mut cmd = wrk.command("sqlp");
    cmd.arg("test_regex.csv")
        .arg(r#"SELECT * FROM test_regex WHERE sval !~* '^a0'"#);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["n", "sval"],
        svec!["1", "ABC"],
        svec!["2", "abc"],
        svec!["3", "000"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_regexp_like() {
    let wrk = Workdir::new("sqlp_regexp_like");
    wrk.create(
        "test_regexp_like.csv",
        vec![
            svec!["scol"],
            svec!["abcde"],
            svec!["abc"],
            svec!["a"],
            svec![""],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("test_regexp_like.csv")
        .arg(r#"SELECT scol FROM test_regexp_like where REGEXP_LIKE(scol,'(C|D)','i')"#);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["scol"], svec!["abcde"], svec!["abc"]];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_string_functions() {
    let wrk = Workdir::new("sqlp_string_functions");
    wrk.create(
        "test_strings.csv",
        vec![
            svec!["scol"],
            svec!["abcdE"],
            svec!["abc"],
            svec!["    abc"],
            svec!["a"],
            svec!["b"],
        ],
    );

    // starts_with
    let mut cmd = wrk.command("sqlp");
    cmd.arg("test_strings.csv")
        .arg(r#"SELECT starts_with(scol, 'a') from test_strings"#);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["scol"],
        svec!["true"],
        svec!["true"],
        svec!["false"],
        svec!["true"],
        svec!["false"],
    ];
    assert_eq!(got, expected);

    // ends_with
    let mut cmd = wrk.command("sqlp");
    cmd.arg("test_strings.csv")
        .arg(r#"SELECT ends_with(scol, 'c') from test_strings"#);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["scol"],
        svec!["false"],
        svec!["true"],
        svec!["true"],
        svec!["false"],
        svec!["false"],
    ];
    assert_eq!(got, expected);

    // left
    let mut cmd = wrk.command("sqlp");
    cmd.arg("test_strings.csv")
        .arg(r#"SELECT left(scol, 3) from test_strings"#);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["scol"],
        svec!["abc"],
        svec!["abc"],
        svec!["   "],
        svec!["a"],
        svec!["b"],
    ];
    assert_eq!(got, expected);

    // substr
    let mut cmd = wrk.command("sqlp");
    cmd.arg("test_strings.csv")
        .arg(r#"SELECT substr(scol, 2, 2) from test_strings"#);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["scol"],
        svec!["bc"],
        svec!["bc"],
        svec!["  "],
        svec![""],
        svec![""],
    ];
    assert_eq!(got, expected);

    // upper
    let mut cmd = wrk.command("sqlp");
    cmd.arg("test_strings.csv")
        .arg(r#"SELECT upper(scol) from test_strings"#);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["scol"],
        svec!["ABCDE"],
        svec!["ABC"],
        svec!["    ABC"],
        svec!["A"],
        svec!["B"],
    ];
    assert_eq!(got, expected);

    // lower
    let mut cmd = wrk.command("sqlp");
    cmd.arg("test_strings.csv")
        .arg(r#"SELECT lower(scol) from test_strings"#);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["scol"],
        svec!["abcde"],
        svec!["abc"],
        svec!["    abc"],
        svec!["a"],
        svec!["b"],
    ];
    assert_eq!(got, expected);

    // length
    let mut cmd = wrk.command("sqlp");
    cmd.arg("test_strings.csv")
        .arg(r#"SELECT length(scol) from test_strings"#);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["scol"],
        svec!["5"],
        svec!["3"],
        svec!["7"],
        svec!["1"],
        svec!["1"],
    ];
    assert_eq!(got, expected);

    // octet_length
    let mut cmd = wrk.command("sqlp");
    cmd.arg("test_strings.csv")
        .arg(r#"SELECT octet_length(scol) from test_strings"#);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["scol"],
        svec!["5"],
        svec!["3"],
        svec!["7"],
        svec!["1"],
        svec!["1"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_boston311_try_parsedates() {
    let wrk = Workdir::new("sqlp_boston311_try_parsedates");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("sqlp");
    cmd.arg(&test_file)
        .arg("--try-parsedates")
        .arg(
            "select ward, cast(avg(closed_dt - open_dt) as float) as avg_tat from _t_1 where \
             case_status = 'Closed' group by ward order by avg_tat desc, ward asc",
        )
        .arg("--ignore-errors");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["ward", "avg_tat"],
        svec!["Ward 11", "4847760000000.0"],
        svec!["01", "4818270000000.0"],
        svec!["Ward 13", "1518365750000.0"],
        svec!["Ward 15", "1278926000000.0"],
        svec!["Ward 21", "878446000000.0"],
        svec!["Ward 14", "618933000000.0"],
        svec!["Ward 3", "437691444444.0"],
        svec!["Ward 5", "411909500000.0"],
        svec!["Ward 20", "367233000000.0"],
        svec!["9", "353495000000.0"],
        svec!["Ward 18", "249882000000.0"],
        svec!["19", "212566000000.0"],
        svec!["Ward 4", "112872600000.0"],
        svec!["Ward 1", "107850666666.0"],
        svec!["Ward 10", "104110000000.0"],
        svec!["16", "93557000000.0"],
        svec!["Ward 19", "84164000000.0"],
        svec!["10", "79101000000.0"],
        svec!["21", "77717000000.0"],
        svec!["7", "74611000000.0"],
        svec!["17", "70117500000.0"],
        svec!["3", "68836600000.0"],
        svec!["Ward 9", "64097000000.0"],
        svec!["Ward 12", "62930000000.0"],
        svec!["Ward 6", "54770166666.0"],
        svec!["Ward 7", "38346333333.0"],
        svec!["Ward 8", "32767500000.0"],
        svec!["03", "29810500000.0"],
        svec!["07", "25328000000.0"],
        svec!["22", "23919000000.0"],
        svec!["14", "20786500000.0"],
        svec!["Ward 22", "13524000000.0"],
        svec!["1", "9469000000.0"],
        svec!["06", "5290000000.0"],
        svec!["Ward 16", "4533666666.0"],
        svec!["8", "1757000000.0"],
        svec!["02", "1650000000.0"],
        svec!["18", "507000000.0"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_boston311_try_parsedates_precision() {
    let wrk = Workdir::new("sqlp_boston311_try_parsedates_precision");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("sqlp");
    cmd.arg(&test_file)
        .arg("--try-parsedates")
        .args(["--float-precision", "3"])
        .arg(
            "select ward, cast(avg(closed_dt - open_dt) as float) as avg_tat from _t_1 where \
             case_status = 'Closed' group by ward order by avg_tat desc, ward asc limit 5",
        )
        .arg("--ignore-errors");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["ward", "avg_tat"],
        svec!["Ward 11", "4847760000000.000"],
        svec!["01", "4818270000000.000"],
        svec!["Ward 13", "1518365750000.000"],
        svec!["Ward 15", "1278926000000.000"],
        svec!["Ward 21", "878446000000.000"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_boston311_try_parsedates_format() {
    let wrk = Workdir::new("sqlp_boston311_try_parsedates_format");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("sqlp");
    cmd.arg(&test_file)
        .arg("--try-parsedates")
        .args(["--datetime-format", "%a %Y-%m-%d %H:%M:%S"])
        .arg("select closed_dt, open_dt from _t_1 where case_status = 'Closed' limit 5")
        .arg("--ignore-errors");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["closed_dt", "open_dt"],
        svec!["Wed 2022-01-19 11:42:16", "Wed 2022-01-19 11:18:00"],
        svec!["Sun 2022-01-09 06:43:06", "Sat 2022-01-08 12:54:49"],
        svec!["Mon 2022-01-10 08:42:23", "Sat 2022-01-01 00:16:00"],
        svec!["Thu 2022-01-20 08:45:03", "Thu 2022-01-20 08:07:49"],
        svec!["Thu 2022-01-20 08:45:12", "Thu 2022-01-20 08:15:45"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_comments() {
    let wrk = Workdir::new("sqlp_comments");
    wrk.create(
        "comments.csv",
        vec![
            svec!["# test file to see how comments work", ""],
            svec!["# this is another comment before the header", ""],
            svec!["# DATA DICTIONARY", ""],
            svec!["# column1 - alphabetic; id of the column", ""],
            svec!["# column2 - numeric; just a number", ""],
            svec!["column1", "column2"],
            svec!["a", "1"],
            svec!["#b", "2"],
            svec!["c", "3"],
            svec!["#d - this row is corrupted skip", "extra col2"],
            svec!["e", "5"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.env("QSV_COMMENT_CHAR", "#");
    cmd.arg("comments.csv")
        .arg("select column1, column2 from comments order by column2 desc");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["column1", "column2"],
        svec!["e", "5"],
        svec!["c", "3"],
        svec!["a", "1"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_compress() {
    let wrk = Workdir::new("sqlp_compress");
    wrk.create(
        "data.csv",
        vec![
            svec!["column1", "column2"],
            svec!["a", "1"],
            svec!["c", "3"],
            svec!["e", "5"],
        ],
    );

    let out_file = wrk.path("out.csv.sz").to_string_lossy().to_string();

    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv")
        .arg("select column1, column2 from data order by column2 desc")
        .args(["-o", &out_file]);

    wrk.assert_success(&mut cmd);

    let mut cmd_2 = wrk.command("snappy"); // DevSkim: ignore DS126858
    cmd_2.arg("decompress").arg(out_file); // DevSkim: ignore DS126858

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_2); // DevSkim: ignore DS126858
    let expected = vec![
        svec!["column1", "column2"],
        svec!["e", "5"],
        svec!["c", "3"],
        svec!["a", "1"],
    ];

    assert_eq!(got, expected);
}

#[test]
// #[ignore = "temporarily disable due to a bug in polars aliasing"]
fn sqlp_boston311_sql_script() {
    let wrk = Workdir::new("sqlp_boston311_sql_script");
    let test_file = wrk.load_test_file("boston311-100.csv");

    wrk.create_from_string(
        "test.sql",
        r#"create table temp_table as select * from "boston311-100" where ontime = 'OVERDUE';
create table temp_table2 as select * from temp_table limit 10;
-- we already got what we needed from temp_table into temp_table2
-- so we can truncate temp_table. Otherwise, the memory taken by temp_table
-- won't be released until the end of the script
truncate temp_table;
select ward,count(*) as cnt from temp_table2 group by ward order by cnt desc, ward asc;"#,
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg(&test_file).arg("test.sql");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["ward", "cnt"],
        svec!["Ward 3", "2"],
        svec![" ", "1"],
        svec!["04", "1"],
        svec!["3", "1"],
        svec!["Ward 13", "1"],
        svec!["Ward 17", "1"],
        svec!["Ward 19", "1"],
        svec!["Ward 21", "1"],
        svec!["Ward 6", "1"],
    ];

    assert_eq!(got, expected);
}

#[test]
// #[ignore = "temporarily disable due to a bug in polars aliasing"]
fn sqlp_boston311_sql_script_json() {
    let wrk = Workdir::new("sqlp_boston311_sql_script_json");
    let test_file = wrk.load_test_file("boston311-100.csv");

    wrk.create_from_string(
        "test.sql",
        r#"create table temp_table as select * from "boston311-100" where ontime = 'OVERDUE';
create table temp_table2 as select * from temp_table limit 10;
select ward,count(*) as cnt from temp_table2 group by ward order by cnt desc, ward asc;"#,
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg(&test_file)
        .arg("test.sql")
        .args(["--format", "json"]);

    let got: String = wrk.stdout(&mut cmd);
    let expected = r#"[{"ward":"Ward 3","cnt":2},{"ward":" ","cnt":1},{"ward":"04","cnt":1},{"ward":"3","cnt":1},{"ward":"Ward 13","cnt":1},{"ward":"Ward 17","cnt":1},{"ward":"Ward 19","cnt":1},{"ward":"Ward 21","cnt":1},{"ward":"Ward 6","cnt":1}]"#;

    assert_eq!(got, expected);
}

#[test]
// #[ignore = "temporarily disable due to a bug in polars aliasing"]
fn sqlp_boston311_sql_script_jsonl() {
    let wrk = Workdir::new("sqlp_boston311_sql_script_jsonl");
    let test_file = wrk.load_test_file("boston311-100.csv");

    wrk.create_from_string(
        "test.sql",
        r#"create table temp_table as select * from "boston311-100" where ontime = 'OVERDUE';
create table temp_table2 as select * from temp_table limit 10;
select ward,count(*) as cnt from temp_table2 group by ward order by cnt desc, ward asc;"#,
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg(&test_file)
        .arg("test.sql")
        .args(["--format", "jsonl"]);

    let got: String = wrk.stdout(&mut cmd);
    let expected = r#"{"ward":"Ward 3","cnt":2}
{"ward":" ","cnt":1}
{"ward":"04","cnt":1}
{"ward":"3","cnt":1}
{"ward":"Ward 13","cnt":1}
{"ward":"Ward 17","cnt":1}
{"ward":"Ward 19","cnt":1}
{"ward":"Ward 21","cnt":1}
{"ward":"Ward 6","cnt":1}"#;

    assert_eq!(got, expected);
}

#[test]
fn sqlp_boston311_sql_script_jsonl_cache_schema() {
    let wrk = Workdir::new("sqlp_boston311_sql_script_jsonl_cache_schema");
    let test_file = wrk.load_test_file("boston311-100.csv");

    wrk.create_from_string(
        "test.sql",
        r#"create table temp_table as select * from "boston311-100" where ontime = 'OVERDUE';
create table temp_table2 as select * from temp_table limit 10;
select ward,count(*) as cnt from temp_table2 group by ward order by cnt desc, ward asc;"#,
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg(&test_file)
        .arg("test.sql")
        .args(["--format", "jsonl", "--cache-schema"]);

    let got: String = wrk.stdout(&mut cmd);
    let expected = r#"{"ward":"Ward 3","cnt":2}
{"ward":" ","cnt":1}
{"ward":"04","cnt":1}
{"ward":"3","cnt":1}
{"ward":"Ward 13","cnt":1}
{"ward":"Ward 17","cnt":1}
{"ward":"Ward 19","cnt":1}
{"ward":"Ward 21","cnt":1}
{"ward":"Ward 6","cnt":1}"#;

    assert_eq!(got, expected);
    assert!(wrk.path("boston311-100.csv.pschema.json").exists());
    let boston311_schema =
        std::fs::read_to_string(wrk.path("boston311-100.csv.pschema.json")).unwrap();
    assert_eq!(
        boston311_schema,
        r#"{
  "fields": {
    "case_enquiry_id": "UInt64",
    "open_dt": {
      "Datetime": [
        "Milliseconds",
        null
      ]
    },
    "target_dt": {
      "Datetime": [
        "Milliseconds",
        null
      ]
    },
    "closed_dt": {
      "Datetime": [
        "Milliseconds",
        null
      ]
    },
    "ontime": "String",
    "case_status": "String",
    "closure_reason": "String",
    "case_title": "String",
    "subject": "String",
    "reason": "String",
    "type": "String",
    "queue": "String",
    "department": "String",
    "submittedphoto": "String",
    "closedphoto": "String",
    "location": "String",
    "fire_district": "String",
    "pwd_district": "String",
    "city_council_district": "String",
    "police_district": "String",
    "neighborhood": "String",
    "neighborhood_services_district": "String",
    "ward": "String",
    "precinct": "String",
    "location_street_name": "String",
    "location_zipcode": "String",
    "latitude": "Float64",
    "longitude": "Float64",
    "source": "String"
  },
  "metadata": null
}"#
    );
}

#[test]
fn sqlp_boston311_sql_cache_schema_decimal_override() {
    let wrk = Workdir::new("sqlp_boston311_sql_cache_schema_decimal_override");
    let test_file = wrk.load_test_file("boston311-100.csv");

    wrk.create_from_string(
        "test.sql",
        "select latitude,longitude from 'boston311-100' limit 10",
    );

    wrk.create_from_string(
        "boston311-100.csv.pschema.json",
        r#"{
        "fields": {
          "case_enquiry_id": "Int64",
          "open_dt": "String",
          "target_dt": "String",
          "closed_dt": "String",
          "ontime": "String",
          "case_status": "String",
          "closure_reason": "String",
          "case_title": "String",
          "subject": "String",
          "reason": "String",
          "type": "String",
          "queue": "String",
          "department": "String",
          "submittedphoto": "String",
          "closedphoto": "String",
          "location": "String",
          "fire_district": "String",
          "pwd_district": "String",
          "city_council_district": "String",
          "police_district": "String",
          "neighborhood": "String",
          "neighborhood_services_district": "String",
          "ward": "String",
          "precinct": "String",
          "location_street_name": "String",
          "location_zipcode": "String",
          "latitude": {"Decimal" : [10, 3]},
          "longitude": {"Decimal" : [10, 6]},
          "source": "String"
        },"metadata": null
      }"#,
    );

    assert!(wrk.path("boston311-100.csv").exists());
    assert!(wrk.path("boston311-100.csv.pschema.json").exists());

    let mut cmd = wrk.command("sqlp");
    cmd.arg(&test_file)
        .arg("test.sql")
        .args(["--format", "jsonl", "--cache-schema"]);

    let got: String = wrk.stdout_on_success(&mut cmd);
    let expected = r#"{"latitude":"42.359","longitude":"-71.058700"}
{"latitude":"42.363","longitude":"-71.056600"}
{"latitude":"42.288","longitude":"-71.133000"}
{"latitude":"42.340","longitude":"-71.080300"}
{"latitude":"42.374","longitude":"-71.059900"}
{"latitude":"42.359","longitude":"-71.070000"}
{"latitude":"42.312","longitude":"-71.115200"}
{"latitude":"42.361","longitude":"-71.063800"}
{"latitude":"42.360","longitude":"-71.063400"}
{"latitude":"42.349","longitude":"-71.081100"}"#;

    assert_eq!(got, expected);
}

#[test]
// #[ignore = "temporarily disable due to a bug in polars aliasing"]
fn sqlp_boston311_cte_script() {
    let wrk = Workdir::new("sqlp_boston311_cte");
    let test_file = wrk.load_test_file("boston311-100.csv");

    wrk.create_from_string(
        "test.sql",
        r#"with boston311_roxbury as (select * from "boston311-100" where neighborhood = 'Roxbury')
select ward,count(*) as cnt from boston311_roxbury group by ward order by cnt desc, ward asc;"#,
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg(&test_file).arg("test.sql");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["ward", "cnt"],
        svec!["Ward 11", "2"],
        svec!["Ward 13", "2"],
        svec!["Ward 8", "2"],
        svec!["14", "1"],
        svec!["Ward 12", "1"],
    ];

    assert_eq!(got, expected);
}

#[test]
// #[ignore = "temporarily disable due to a bug in polars aliasing"]
fn sqlp_boston311_cte() {
    let wrk = Workdir::new("sqlp_boston311_cte");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("sqlp");
    cmd.arg(&test_file).arg(
        r#"with boston311_roxbury as (select * from "boston311-100" where neighborhood = 'Roxbury')
    select ward,count(*) as cnt from boston311_roxbury group by ward order by cnt desc, ward asc;"#,
    );

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["ward", "cnt"],
        svec!["Ward 11", "2"],
        svec!["Ward 13", "2"],
        svec!["Ward 8", "2"],
        svec!["14", "1"],
        svec!["Ward 12", "1"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn sqlp_boston311_cte_gz() {
    let wrk = Workdir::new("sqlp_boston311_cte_gz");
    let test_file = wrk.load_test_file("boston311-100.csv.gz");

    let mut cmd = wrk.command("sqlp");
    cmd.arg(&test_file).arg(
        r#"with boston311_roxbury as (select * from read_csv('boston311-100.csv.gz') where neighborhood = 'Roxbury')
    select ward,count(*) as cnt from boston311_roxbury group by ward order by cnt desc, ward asc;"#,
    );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["ward", "cnt"],
        svec!["Ward 11", "2"],
        svec!["Ward 13", "2"],
        svec!["Ward 8", "2"],
        svec!["14", "1"],
        svec!["Ward 12", "1"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn sqlp_boston311_case_expression() {
    let wrk = Workdir::new("sqlp_boston311_case_expression");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("sqlp");
    cmd.arg(&test_file).arg(
        r#"SELECT case_enquiry_id, 
           CASE closed_dt is null and case_title ~* 'graffiti' 
              WHEN True THEN 'Yes' 
              WHEN False THEN 'No' 
              ELSE 'N/A'
           END as graffiti_related
           from _t_1
           where case_status = 'Open'"#,
    );

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["case_enquiry_id", "graffiti_related"],
        svec!["101004143000", "No"],
        svec!["101004155594", "No"],
        svec!["101004154423", "No"],
        svec!["101004141848", "No"],
        svec!["101004113313", "No"],
        svec!["101004113751", "Yes"],
        svec!["101004113902", "Yes"],
        svec!["101004113473", "No"],
        svec!["101004113604", "No"],
        svec!["101004114154", "Yes"],
        svec!["101004114383", "No"],
        svec!["101004114795", "Yes"],
        svec!["101004118346", "Yes"],
        svec!["101004115302", "No"],
        svec!["101004115066", "No"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn sqlp_boston311_case_expression_zlib() {
    let wrk = Workdir::new("sqlp_boston311_case_expression_zlib");
    let test_file = wrk.load_test_file("boston311-100.csv.zlib");

    let mut cmd = wrk.command("sqlp");
    cmd.arg(&test_file).arg(
        r#"SELECT case_enquiry_id, 
           CASE closed_dt is null and case_title ~* 'graffiti' 
              WHEN True THEN 'Yes' 
              WHEN False THEN 'No' 
              ELSE 'N/A'
           END as graffiti_related
           from read_csv('boston311-100.csv.zlib')
           where case_status = 'Open'"#,
    );

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["case_enquiry_id", "graffiti_related"],
        svec!["101004143000", "No"],
        svec!["101004155594", "No"],
        svec!["101004154423", "No"],
        svec!["101004141848", "No"],
        svec!["101004113313", "No"],
        svec!["101004113751", "Yes"],
        svec!["101004113902", "Yes"],
        svec!["101004113473", "No"],
        svec!["101004113604", "No"],
        svec!["101004114154", "Yes"],
        svec!["101004114383", "No"],
        svec!["101004114795", "Yes"],
        svec!["101004118346", "Yes"],
        svec!["101004115302", "No"],
        svec!["101004115066", "No"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn sqlp_boston311_case_expression_streaming() {
    let wrk = Workdir::new("sqlp_boston311_case_expression_streaming");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("sqlp");
    cmd.arg(&test_file)
        .arg(
            r#"SELECT case_enquiry_id, 
           CASE closed_dt is null and case_title ~* 'graffiti' 
              WHEN True THEN 'Yes' 
              WHEN False THEN 'No' 
              ELSE 'N/A'
           END as graffiti_related
           from _t_1
           where case_status = 'Open'"#,
        )
        .arg("--streaming");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["case_enquiry_id", "graffiti_related"],
        svec!["101004143000", "No"],
        svec!["101004155594", "No"],
        svec!["101004154423", "No"],
        svec!["101004141848", "No"],
        svec!["101004113313", "No"],
        svec!["101004113751", "Yes"],
        svec!["101004113902", "Yes"],
        svec!["101004113473", "No"],
        svec!["101004113604", "No"],
        svec!["101004114154", "Yes"],
        svec!["101004114383", "No"],
        svec!["101004114795", "Yes"],
        svec!["101004118346", "Yes"],
        svec!["101004115302", "No"],
        svec!["101004115066", "No"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn sqlp_boston311_case() {
    let wrk = Workdir::new("sqlp_boston311_case");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("sqlp");
    cmd.arg(&test_file).arg(
        r#"SELECT case_enquiry_id, 
           CASE 
              WHEN case_title ~* 'graffiti' THEN 'Graffitti' 
              WHEN case_title ~* 'vehicle' THEN 'Vehicle'
              WHEN case_title ~* 'sidewalk' THEN 'Sidewalk'
              ELSE 'Something else'
           END as topic
           from _t_1
           where case_status = 'Open'"#,
    );

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["case_enquiry_id", "topic"],
        svec!["101004143000", "Something else"],
        svec!["101004155594", "Something else"],
        svec!["101004154423", "Sidewalk"],
        svec!["101004141848", "Something else"],
        svec!["101004113313", "Something else"],
        svec!["101004113751", "Graffitti"],
        svec!["101004113902", "Graffitti"],
        svec!["101004113473", "Sidewalk"],
        svec!["101004113604", "Something else"],
        svec!["101004114154", "Graffitti"],
        svec!["101004114383", "Something else"],
        svec!["101004114795", "Graffitti"],
        svec!["101004118346", "Graffitti"],
        svec!["101004115302", "Vehicle"],
        svec!["101004115066", "Sidewalk"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn sqlp_boston311_case_zstd() {
    let wrk = Workdir::new("sqlp_boston311_case_zst");
    let test_file = wrk.load_test_file("boston311-100.csv.zst");

    let mut cmd = wrk.command("sqlp");
    cmd.arg(&test_file).arg(
        r#"SELECT case_enquiry_id, 
           CASE 
              WHEN case_title ~* 'graffiti' THEN 'Graffitti' 
              WHEN case_title ~* 'vehicle' THEN 'Vehicle'
              WHEN case_title ~* 'sidewalk' THEN 'Sidewalk'
              ELSE 'Something else'
           END as topic
           from read_csv('boston311-100.csv.zst')
           where case_status = 'Open'"#,
    );

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["case_enquiry_id", "topic"],
        svec!["101004143000", "Something else"],
        svec!["101004155594", "Something else"],
        svec!["101004154423", "Sidewalk"],
        svec!["101004141848", "Something else"],
        svec!["101004113313", "Something else"],
        svec!["101004113751", "Graffitti"],
        svec!["101004113902", "Graffitti"],
        svec!["101004113473", "Sidewalk"],
        svec!["101004113604", "Something else"],
        svec!["101004114154", "Graffitti"],
        svec!["101004114383", "Something else"],
        svec!["101004114795", "Graffitti"],
        svec!["101004118346", "Graffitti"],
        svec!["101004115302", "Vehicle"],
        svec!["101004115066", "Sidewalk"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn sqlp_literal_pattern_match() {
    let wrk = Workdir::new("sqlp_literal_pattern_match");
    wrk.create(
        "test.csv",
        vec![
            svec!["idx", "val"],
            svec!["0", "ABC"],
            svec!["1", "abc"],
            svec!["2", "000"],
            svec!["3", "A0C"],
            svec!["4", "a0c"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("test.csv")
        .arg(r#"SELECT * FROM test WHERE val NOT REGEXP '.*c$'"#);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["idx", "val"],
        svec!["0", "ABC"],
        svec!["2", "000"],
        svec!["3", "A0C"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_expression_pattern_match() {
    let wrk = Workdir::new("sqlp_expression_pattern_match");
    wrk.create(
        "test.csv",
        vec![
            svec!["idx", "val", "pat"],
            svec!["0", "ABC", "^A"],
            svec!["1", "abc", "^A"],
            svec!["2", "000", "^A"],
            svec!["3", "A0C", r#"[AB]\d.*$"#,],
            svec!["4", "a0c", ".*xxx$"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("test.csv")
        .arg("SELECT idx, val FROM test WHERE val REGEXP pat");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["idx", "val"], svec!["0", "ABC"], svec!["3", "A0C"]];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_sql_join_on_subquery() {
    let wrk = Workdir::new("sqlp_sql_join_on_subquery");
    wrk.create(
        "test.csv",
        vec![
            svec!["idx", "val"],
            svec!["0", "ABC"],
            svec!["1", "abc"],
            svec!["2", "000"],
            svec!["3", "A0C"],
            svec!["4", "a0c"],
        ],
    );

    wrk.create(
        "test2.csv",
        vec![
            svec!["idx", "val"],
            svec!["0", "ABC"],
            svec!["1", "abc"],
            svec!["2", "000"],
            svec!["3", "A0C"],
            svec!["4", "a0c"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("test.csv").arg("test2.csv").arg(
        "SELECT * FROM test t1 JOIN (SELECT idx, val FROM test2 WHERE idx > 2) t2 ON t1.idx = \
         t2.idx",
    );

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["idx", "val", "idx:t2", "val:t2"],
        svec!["3", "A0C", "3", "A0C"],
        svec!["4", "a0c", "4", "a0c"],
    ];

    // sqlp exposes no ordering option and its join output is nondeterministic
    // run to run; assert content, not order.
    assert_eq!(
        crate::workdir::sorted_rows(got),
        crate::workdir::sorted_rows(expected)
    );
}

#[test]
fn sqlp_sql_join_on_literal_string_comparison() {
    let wrk = Workdir::new("sqlp_sql_join_on_literal_string_comparison");
    wrk.create(
        "test.csv",
        vec![
            svec!["name", "role"],
            svec!["alice", "admin"],
            svec!["bob", "user"],
            svec!["adam", "admin"],
            svec!["charlie", "user"],
        ],
    );

    wrk.create(
        "test2.csv",
        vec![
            svec!["name", "dept"],
            svec!["alice", "IT"],
            svec!["bob", "HR"],
            svec!["charlie", "IT"],
            svec!["adam", "SEC"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("test.csv").arg("test2.csv").arg(
        "SELECT t1.name, t1.role, t2.dept FROM test t1 INNER JOIN test2 t2 ON t1.name = t2.name \
         AND t1.role = 'admin' ORDER BY t1.name",
    );

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["name", "role", "dept"],
        svec!["adam", "admin", "SEC"],
        svec!["alice", "admin", "IT"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn sqlp_sql_join_on_expression_comparison() {
    let wrk = Workdir::new("sqlp_sql_join_on_expression_comparison");
    wrk.create(
        "test.csv",
        vec![
            svec!["code", "value"],
            svec!["HELLO", "100"],
            svec!["WORLD", "200"],
            svec!["FOO", "300"],
        ],
    );

    wrk.create(
        "test2.csv",
        vec![
            svec!["code", "value"],
            svec!["hello", "-1.2345"],
            svec!["world", "4.5678"],
            svec!["bar", "2.2222"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("test.csv")
        .arg("test2.csv")
        .arg(
            "SELECT t1.code AS code1, t2.code AS code2, (t1.value * t2.value) AS VAL FROM test t1 \
             INNER JOIN test2 t2 ON LOWER(t1.code) = t2.code",
        )
        .args(["--float-precision", "2"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["code1", "code2", "VAL"],
        svec!["HELLO", "hello", "-123.45"],
        svec!["WORLD", "world", "913.56"],
    ];

    // sqlp exposes no ordering option and its join output is nondeterministic
    // run to run; assert content, not order.
    assert_eq!(
        crate::workdir::sorted_rows(got),
        crate::workdir::sorted_rows(expected)
    );
}

#[test]
fn sqlp_sql_from_subquery() {
    let wrk = Workdir::new("sqlp_sql_from_subquery");
    wrk.create(
        "test.csv",
        vec![
            svec!["idx", "val"],
            svec!["0", "ABC"],
            svec!["1", "abc"],
            svec!["2", "000"],
            svec!["3", "A0C"],
            svec!["4", "a0c"],
        ],
    );

    wrk.create(
        "test2.csv",
        vec![
            svec!["idx", "val"],
            svec!["0", "ABC"],
            svec!["1", "abc"],
            svec!["2", "000"],
            svec!["3", "A0C"],
            svec!["4", "a0c"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("test.csv").arg("test2.csv").arg(
        "SELECT * FROM (SELECT idx, val FROM test WHERE idx > 2) t1 JOIN test2 t2 ON t1.idx = \
         t2.idx",
    );

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["idx", "val", "idx:t2", "val:t2"],
        svec!["3", "A0C", "3", "A0C"],
        svec!["4", "a0c", "4", "a0c"],
    ];

    // sqlp exposes no ordering option and its join output is nondeterministic
    // run to run; assert content, not order.
    assert_eq!(
        crate::workdir::sorted_rows(got),
        crate::workdir::sorted_rows(expected)
    );
}

#[test]
fn sqlp_sql_tsv() {
    let wrk = Workdir::new("sqlp_sql_tsv");
    wrk.create(
        "test.csv",
        vec![
            svec!["idx", "val"],
            svec!["0", "ABC"],
            svec!["1", "abc"],
            svec!["2", "000"],
            svec!["3", "A0C"],
            svec!["4", "a0c"],
        ],
    );

    let output_file = wrk.path("output.tsv").to_string_lossy().to_string();

    let mut cmd = wrk.command("sqlp");
    cmd.arg("test.csv")
        .arg("SELECT * FROM test")
        .args(["--output", &output_file]);

    wrk.assert_success(&mut cmd);

    let got = wrk.read_to_string(&output_file).unwrap();

    let expected = "idx\tval\n0\tABC\n1\tabc\n2\t000\n3\tA0C\n4\ta0c\n";

    assert_eq!(got, expected);
}

#[test]
fn sqlp_sql_ssv() {
    let wrk = Workdir::new("sqlp_sql_ssv");
    wrk.create(
        "test.csv",
        vec![
            svec!["idx", "val"],
            svec!["0", "ABC"],
            svec!["1", "abc"],
            svec!["2", "000"],
            svec!["3", "A0C"],
            svec!["4", "a0c"],
        ],
    );

    let output_file = wrk.path("output.ssv").to_string_lossy().to_string();

    let mut cmd = wrk.command("sqlp");
    cmd.arg("test.csv")
        .arg("SELECT * FROM test")
        .args(["--output", &output_file]);

    wrk.assert_success(&mut cmd);

    let got = wrk.read_to_string(&output_file).unwrap();

    let expected = "idx;val\n0;ABC\n1;abc\n2;000\n3;A0C\n4;a0c\n";

    assert_eq!(got, expected);
}

#[test]
fn sqlp_sql_ssv_output() {
    let wrk = Workdir::new("sqlp_sql_ssv_output");
    wrk.create_with_delim(
        "test.ssv",
        vec![
            svec!["idx", "val"],
            svec!["0", "ABC"],
            svec!["1", "abc"],
            svec!["2", "000"],
            svec!["3", "A0C"],
            svec!["4", "a0c"],
        ],
        b';',
    );

    let output_file = wrk.path("output.ssv").to_string_lossy().to_string();

    let mut cmd = wrk.command("sqlp");
    cmd.arg("test.ssv")
        .arg("SELECT * FROM test")
        .args(["--output", &output_file]);

    wrk.assert_success(&mut cmd);

    let got = wrk.read_to_string(&output_file).unwrap();

    let expected = "idx;val\n0;ABC\n1;abc\n2;000\n3;A0C\n4;a0c\n";

    assert_eq!(got, expected);
}

#[test]
fn sqlp_issue2014() {
    let wrk = Workdir::new("sqlp_issue2014");
    wrk.create_with_delim(
        "test.ssv",
        vec![
            svec!["id", "item", "price"],
            svec!["0", "wallet", "9.99"],
            svec!["1", "comb", "1.39"],
            svec!["2", "pencil", "0.49"],
        ],
        b';',
    );

    let output_file = wrk.path("output.ssv.sz").to_string_lossy().to_string();

    let mut cmd = wrk.command("sqlp");
    cmd.arg("test.ssv")
        .arg("SELECT * FROM test")
        .args(["--output", &output_file]);

    wrk.assert_success(&mut cmd);

    let mut cmd = wrk.command("snappy");
    cmd.arg("decompress").arg(output_file.clone());
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        ["id;item;price"],
        ["0;wallet;9.99"],
        ["1;comb;1.39"],
        ["2;pencil;0.49"],
    ];
    assert_eq!(got, expected);

    let mut cmd = wrk.command("slice");
    cmd.arg(output_file.clone());

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["id", "item", "price"],
        svec!["0", "wallet", "9.99"],
        svec!["1", "comb", "1.39"],
        svec!["2", "pencil", "0.49"],
    ];

    assert_eq!(got, expected);

    let mut cmd = wrk.command("headers");
    cmd.arg(output_file);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![["1   id"], ["2   item"], ["3   price"]];

    assert_eq!(got, expected);
}

#[test]
fn sqlp_binary_functions() {
    let wrk = Workdir::new("sqlp_sql_binary_functions");
    wrk.create("dummy.csv", vec![svec!["dummy"], svec!["0"]]);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("dummy.csv")
        .arg(
            r#"
        SELECT *,
          -- bit strings
          b''                 AS b0,
          b'1001'             AS b1,
          b'11101011'         AS b2,
          b'1111110100110010' AS b3,
          -- hex strings
          x''                 AS x0,
          x'FF'               AS x1,
          x'4142'             AS x2,
          x'DeadBeef'         AS x3,
        FROM dummy
        "#,
        )
        .args(["--format", "parquet"]);

    wrk.assert_success(&mut cmd);
}

#[test]

fn sqlp_length_fns() {
    let wrk = Workdir::new("sqlp_sql_length_fns");
    wrk.create(
        "test.csv",
        vec![svec!["words"], svec!["Cafe"], svec![""], svec!["東京"]],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("test.csv").arg(
        r#"
        SELECT
              words,
              LENGTH(words) AS n_chrs1,
              CHAR_LENGTH(words) AS n_chrs2,
              CHARACTER_LENGTH(words) AS n_chrs3,
              OCTET_LENGTH(words) AS n_bytes,
              BIT_LENGTH(words) AS n_bits
            FROM test
"#,
    );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec![
            "words", "n_chrs1", "n_chrs2", "n_chrs3", "n_bytes", "n_bits"
        ],
        svec!["Cafe", "4", "4", "4", "4", "32"],
        // as the rnull-values is not set, the empty string is not converted to NULL
        // so the output is all empty strings
        svec!["", "", "", "", "", ""],
        svec!["東京", "2", "2", "2", "6", "48"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn sqlp_length_fns_rnull_set_to_null() {
    let wrk = Workdir::new("sqlp_sql_length_fns_rnull_set_to_null");
    wrk.create(
        "test.csv",
        vec![svec!["words"], svec!["Cafe"], svec![""], svec!["東京"]],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("test.csv")
        .arg(
            r#"
        SELECT
              words,
              LENGTH(words) AS n_chrs1,
              CHAR_LENGTH(words) AS n_chrs2,
              CHARACTER_LENGTH(words) AS n_chrs3,
              OCTET_LENGTH(words) AS n_bytes,
              BIT_LENGTH(words) AS n_bits
            FROM test
"#,
        )
        .args(["--rnull-values", "NULL"]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec![
            "words", "n_chrs1", "n_chrs2", "n_chrs3", "n_bytes", "n_bits"
        ],
        svec!["Cafe", "4", "4", "4", "4", "32"],
        // as the rnull-values is set to NULL, the empty string is converted to NULL
        // so the output of all the length functions is zero
        svec!["", "0", "0", "0", "0", "0"],
        svec!["東京", "2", "2", "2", "6", "48"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn sqlp_control_flow() {
    let wrk = Workdir::new("sqlp_control_flow");
    wrk.create(
        "test.csv",
        vec![
            svec!["x", "y", "z"],
            svec!["1", "5", "3"],
            svec!["", "4", "4"],
            svec!["2", "", ""],
            svec!["3", "3", "3"],
            svec!["", "", "6"],
            svec!["4", "2", ""],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("test.csv").arg(
        r#"
        SELECT
          COALESCE(x,y,z) as "coalsc",
          NULLIF(x, y) as "nullif x_y",
          NULLIF(y, z) as "nullif y_z",
          IFNULL(x, y) as "ifnull x_y",
          IFNULL(y,-1) as "inullf y_z",
          COALESCE(x, NULLIF(y,z)) as "both",
          IF(x = y, 'eq', 'ne') as "x_eq_y",
        FROM test
"#,
    );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec![
            "coalsc",
            "nullif x_y",
            "nullif y_z",
            "ifnull x_y",
            "inullf y_z",
            "both",
            "x_eq_y"
        ],
        svec!["1", "1", "5", "1", "5", "1", "ne"],
        svec!["4", "", "", "4", "4", "", "ne"],
        svec!["2", "2", "", "2", "-1", "2", "ne"],
        svec!["3", "", "", "3", "3", "3", "eq"],
        svec!["6", "", "", "", "-1", "", "ne"],
        svec!["4", "4", "2", "4", "2", "4", "ne"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn sqlp_div_sign() {
    let wrk = Workdir::new("sqlp_div_sign");
    wrk.create(
        "test.csv",
        vec![
            svec!["a", "b"],
            svec!["10.0", "-100.5"],
            svec!["20.0", "7.0"],
            svec!["30.0", "2.5"],
            svec!["40.0", ""],
            svec!["50.0", "-3.14"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("test.csv").arg(
        r#"
        SELECT
            a / b AS a_div_b,
            a // b AS a_intdiv_b,
            SIGN(b) AS b_sign,
        FROM test
"#,
    );

    // `//` truncates toward zero, as SQL integer division does. Before
    // pola-rs/polars#29536 (py-2.0.0) it floored, giving -1 and -16 below.
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["a_div_b", "a_intdiv_b", "b_sign"],
        svec!["-0.09950248756218906", "0", "-1.0"],
        svec!["2.857142857142857", "2", "1.0"],
        svec!["12.0", "12", "1.0"],
        svec!["", "", ""],
        svec!["-15.92356687898089", "-15", "-1.0"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn sqlp_string_replace() {
    let wrk = Workdir::new("sqlp_string_replace");
    wrk.create(
        "test.csv",
        vec![
            svec!["words"],
            svec!["Yemeni coffee is the best coffee"],
            svec![""],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("test.csv")
        .arg(
            r#"
        SELECT
        REPLACE(
          REPLACE(words, 'coffee', 'tea'),
          'Yemeni',
          'English breakfast'
        )
        FROM test
"#,
        )
        .args(["--rnull-values", "NULL"]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["words"],
        svec!["English breakfast tea is the best tea"],
        svec![""],
    ];

    assert_eq!(got, expected);
}

#[test]
fn sqlp_compound_join_basic() {
    let wrk = Workdir::new("sqlp_compound_join_basic");
    wrk.create(
        "test1.csv",
        vec![
            svec!["a", "b"],
            svec!["1", "1"],
            svec!["2", "3"],
            svec!["3", "4"],
            svec!["4", "4"],
            svec!["5", "5"],
        ],
    );

    wrk.create(
        "test2.csv",
        vec![
            svec!["a", "b"],
            svec!["1", "0"],
            svec!["2", "3"],
            svec!["3", "4"],
            svec!["4", "5"],
            svec!["5", "6"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.args(["test1.csv", "test2.csv"])
        .arg(
            r#"
        SELECT * FROM test1
         INNER JOIN test2 ON test1.a = test2.a AND test1.b = test2.b
"#,
        )
        .arg("--truncate-ragged-lines");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["a", "b", "a:test2", "b:test2"],
        svec!["2", "3", "2", "3"],
        svec!["3", "4", "3", "4"],
    ];

    // sqlp exposes no ordering option and its join output is nondeterministic
    // run to run; assert content, not order.
    assert_eq!(
        crate::workdir::sorted_rows(got),
        crate::workdir::sorted_rows(expected)
    );
}

#[test]
fn sqlp_compound_join_diff_colnames() {
    let wrk = Workdir::new("sqlp_compound_join_diff_colnames");
    wrk.create(
        "test1.csv",
        vec![
            svec!["a", "b"],
            svec!["1", "1"],
            svec!["2", "2"],
            svec!["3", "3"],
            svec!["4", "4"],
            svec!["5", "5"],
        ],
    );

    wrk.create(
        "test2.csv",
        vec![
            svec!["a", "b", "c"],
            svec!["0", "1", "7"],
            svec!["2", "2", "8"],
            svec!["3", "3", "9"],
            svec!["4", "5", "10"],
            svec!["5", "6", "11"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.args(["test1.csv", "test2.csv"])
        .arg(
            r#"
        SELECT * FROM test1
         INNER JOIN test2 ON test1.a = test2.b AND test1.b = test2.a
"#,
        )
        .arg("--truncate-ragged-lines");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["a", "b", "a:test2", "b:test2", "c"],
        svec!["2", "2", "2", "2", "8"],
        svec!["3", "3", "3", "3", "9"],
    ];

    // sqlp exposes no ordering option and its join output is nondeterministic
    // run to run; assert content, not order.
    assert_eq!(
        crate::workdir::sorted_rows(got),
        crate::workdir::sorted_rows(expected)
    );
}

#[test]
fn sqlp_compound_join_three_tables() {
    let wrk = Workdir::new("sqlp_compound_join_three_tables");
    wrk.create(
        "test1.csv",
        vec![
            svec!["a", "b"],
            svec!["1", "1"],
            svec!["2", "3"],
            svec!["3", "4"],
            svec!["4", "4"],
            svec!["5", "5"],
        ],
    );

    wrk.create(
        "test2.csv",
        vec![
            svec!["a", "b"],
            svec!["1", "0"],
            svec!["2", "3"],
            svec!["3", "4"],
            svec!["4", "5"],
            svec!["5", "6"],
        ],
    );

    wrk.create(
        "test3.csv",
        vec![
            svec!["a", "b", "c"],
            svec!["1", "0", "0"],
            svec!["2", "3", "3"],
            svec!["3", "4", "4"],
            svec!["4", "5", "5"],
            svec!["5", "6", "6"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.args(["test1.csv", "test2.csv", "test3.csv"])
        .arg(
            r#"
            SELECT * FROM test1
            INNER JOIN test2
                ON test1.a = test2.a AND test1.b = test2.b
            INNER JOIN test3
                ON test1.a = test3.a AND test1.b = test3.b
"#,
        )
        .arg("--truncate-ragged-lines");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["a", "b", "a:test2", "b:test2", "a:test3", "b:test3", "c"],
        svec!["2", "3", "2", "3", "2", "3", "3"],
        svec!["3", "4", "3", "4", "3", "4", "4"],
    ];

    // sqlp exposes no ordering option and its join output is nondeterministic
    // run to run; assert content, not order.
    assert_eq!(
        crate::workdir::sorted_rows(got),
        crate::workdir::sorted_rows(expected)
    );
}

#[test]
fn sqlp_string_concat() {
    let wrk = Workdir::new("sqlp_string_concat");
    wrk.create(
        "test.csv",
        vec![
            svec!["x", "y", "z"],
            svec!["a", "d", "1"],
            svec!["", "e", "2"],
            svec!["c", "f", "3"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("test.csv").arg(
        r#"
        SELECT
           ("x" || "x" || "y")           AS c0,
           ("x" || "y" || "z")           AS c1,
           CONCAT(("x" + "x"), "y")      AS c2,
           CONCAT("x", "x", "y")         AS c3,
           CONCAT("x", "y", ("z" * 2))   AS c4,
           CONCAT_WS(':', "x", "y", "z") AS c5,
           CONCAT_WS('!', "x", "y", "z") AS c6,
        FROM test
"#,
    );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["c0", "c1", "c2", "c3", "c4", "c5", "c6"],
        svec!["aad", "ad1", "aad", "aad", "ad2", "a:d:1", "a!d!1"],
        svec!["", "", "e", "e", "e4", "e:2", "e!2"],
        svec!["ccf", "cf3", "ccf", "ccf", "cf6", "c:f:3", "c!f!3"],
    ];

    assert_eq!(got, expected);
}

// #[test]
// fn sqlp_select_1() {
//     let wrk = Workdir::new("sqlp_select_1");
//     wrk.create(
//         "test.csv",
//         vec![
//             svec!["x", "y", "z"],
//             svec!["a", "d", "1"],
//             svec!["", "e", "2"],
//             svec!["c", "f", "3"],
//         ],
//     );

//     let mut cmd = wrk.command("sqlp");
//     cmd.arg("test.csv").arg("SELECT 1 from _t_1");

//     wrk.assert_success(&mut cmd);

//     let got = wrk.output_stderr(&mut cmd);
//     let expected = "(3, 1)";

//     assert!(got.starts_with(expected));
// }

#[test]
fn sqlp_string_right_reverse() {
    let wrk = Workdir::new("sqlp_string_right_reverse");
    wrk.create(
        "test.csv",
        vec![
            svec!["txt"],
            svec!["abcde"],
            svec!["abc"],
            svec!["a"],
            svec![""],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("test.csv").arg(
        r#"
        SELECT
           LEFT(txt,2) AS "l",
           RIGHT(txt,2) AS "r",
           REVERSE(txt) AS "rev"
        FROM test
"#,
    );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["l", "r", "rev"],
        svec!["ab", "de", "edcba"],
        svec!["ab", "bc", "cba"],
        svec!["a", "a", "a"],
        svec!["", "", ""],
    ];

    assert_eq!(got, expected);
}

#[test]
fn sqlp_modulo() {
    let wrk = Workdir::new("sqlp_modulo");
    wrk.create(
        "test.csv",
        vec![
            svec!["a", "b", "c", "d"],
            svec!["1.5", "6", "11", "16.5"],
            svec!["", "7", "12", "17.0"],
            svec!["3.0", "8", "13", "18.5"],
            svec!["4333333333", "9", "14", ""],
            svec!["5.0", "10", "15", "20.0"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("test.csv").arg(
        r#"
        SELECT
            cast(a as float) % 2 AS a2,
            cast(b as float)  % 3 AS b3,
            MOD(cast(c as float), 4) AS c4,
            MOD(cast(d as float), 5.5) AS d55
        FROM test
"#,
    );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["a2", "b3", "c4", "d55"],
        svec!["1.5", "0.0", "3.0", "0.0"],
        svec!["", "1.0", "0.0", "0.5"],
        svec!["1.0", "2.0", "1.0", "2.0"],
        svec!["1.0", "0.0", "2.0", ""],
        svec!["1.0", "1.0", "3.0", "3.5"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn sqlp_try_cast() {
    let wrk = Workdir::new("sqlp_try_cast");
    wrk.create(
        "test.csv",
        vec![
            svec!["foo", "bar"],
            svec!["65432", "1999-12-31"],
            svec!["101010", "N/A"],
            svec!["-3333", "2024-01-01"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("test.csv").arg(
        r#"
        SELECT
            try_cast(foo as uint2),
            try_cast(bar as DATE)
        FROM test
"#,
    );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["foo", "bar"],
        svec!["65432", "1999-12-31"],
        svec!["", ""],
        svec!["", "2024-01-01"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn sqlp_stddev_variance() {
    let wrk = Workdir::new("sqlp_stddev_variance");
    wrk.create(
        "test.csv",
        vec![
            svec!["v1", "v2", "v3", "v4"],
            svec!["-1.0", "5.5", "-10", "-100"],
            svec!["0.0", "0.0", "", "0.0"],
            svec!["1.0", "3.0", "10", "-50.0"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("test.csv").arg(
        r#"
        SELECT
            STDEV(v1) AS "v1_std",
            ROUND(STDDEV(v2), 10) AS "v2_std",
            ROUND(STDEV_SAMP(v3), 10) AS "v3_std",
            STDDEV_SAMP(v4) AS "v4_std",
            VAR(v1) AS "v1_var",
            ROUND(VARIANCE(v2), 10) AS "v2_var",
            VARIANCE(v3) AS "v3_var",
            VAR_SAMP(v4) AS "v4_var"
        FROM test
"#,
    );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec![
            "v1_std", "v2_std", "v3_std", "v4_std", "v1_var", "v2_var", "v3_var", "v4_var"
        ],
        svec![
            "1.0",
            "2.7537852736",
            "14.1421356237",
            "50.0",
            "1.0",
            "7.5833333333",
            "200.0",
            "2500.0"
        ],
    ];

    assert_eq!(got, expected);
}

#[test]
fn sqlp_string_position() {
    let wrk = Workdir::new("sqlp_string_position");
    wrk.create(
        "cities.csv",
        vec![
            svec!["city"],
            svec!["Dubai"],
            svec!["Abu Dhabi"],
            svec!["Sharjah"],
            svec!["Al Ain"],
            svec!["Ajman"],
            svec!["Ras Al Khaimah"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("cities.csv").arg(
        r#"
        SELECT
        POSITION('a' IN city) AS a_lc1,
        POSITION('A' IN city) AS a_uc1,
        STRPOS(city,'a') AS a_lc2,
        STRPOS(city,'A') AS a_uc2,
      FROM cities
"#,
    );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["a_lc1", "a_uc1", "a_lc2", "a_uc2"],
        svec!["4", "0", "4", "0"],
        svec!["7", "1", "7", "1"],
        svec!["3", "0", "3", "0"],
        svec!["0", "1", "0", "1"],
        svec!["4", "1", "4", "1"],
        svec!["2", "5", "2", "5"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn sqlp_date_part() {
    let wrk = Workdir::new("sqlp_date_part");
    wrk.create(
        "datestbl.csv",
        vec![svec!["datecol"], svec!["20-01-2012 10:30:20"]],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("datestbl.csv")
        .arg(
            r#"
        SELECT 
            DATE_PART('isoyear', datecol) as c1,
            DATE_PART('month', datecol) as c2,
            DATE_PART('day', datecol) as c3,
            DATE_PART('hour', datecol) as c4,
            DATE_PART('minute', datecol) as c5,
            DATE_PART('second', datecol) as c6,
            DATE_PART('millisecond', datecol) as c61,
            DATE_PART('microsecond', datecol) as c62,
            DATE_PART('nanosecond', datecol) as c63,
            DATE_PART('isoweek', datecol) as c7,
            DATE_PART('dayofyear', datecol) as c8,
            DATE_PART('dayofweek', datecol) as c9,
            DATE_PART('time', datecol) as c10,
            DATE_PART('decade', datecol) as c11,
            DATE_PART('century', datecol) as c12,
            DATE_PART('millennium', datecol) as c13,
            DATE_PART('quarter', datecol) as c14,
      FROM datestbl
"#,
        )
        .arg("--try-parsedates");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec![
            "c1", "c2", "c3", "c4", "c5", "c6", "c61", "c62", "c63", "c7", "c8", "c9", "c10",
            "c11", "c12", "c13", "c14"
        ],
        svec![
            "2012",
            "1",
            "20",
            "10",
            "30",
            "20",
            "20000.0",
            "20000000.0",
            "20000000000.0",
            "3",
            "20",
            "5",
            "10:30:20.000000000",
            "201",
            "21",
            "3",
            "1"
        ],
    ];

    assert_eq!(got, expected);
}

#[test]
fn sqlp_date_part_tz() {
    let wrk = Workdir::new("sqlp_date_part_tz");
    wrk.create(
        "datestbl.csv",
        vec![
            svec!["datecol"],
            svec!["2012-01-20T10:30:20-05:00"],
            svec!["2012-11-05T10:30:20.1234Z"],
            svec!["1999-03-15T15:30:20.1234+01:00"],
            svec!["1978-08-05T23:30:20.1234-01:00"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("datestbl.csv")
        .arg(
            r#"
        SELECT
            DATE_PART('isoyear', datecol) as c1,
            DATE_PART('month', datecol) as c2,
            DATE_PART('day', datecol) as c3,
            DATE_PART('hour', datecol) as c4,
            DATE_PART('minute', datecol) as c5,
            DATE_PART('second', datecol) as c6,
            DATE_PART('millisecond', datecol) as c61,
            DATE_PART('microsecond', datecol) as c62,
            DATE_PART('nanosecond', datecol) as c63,
            DATE_PART('isoweek', datecol) as c7,
            DATE_PART('dayofyear', datecol) as c8,
            DATE_PART('dayofweek', datecol) as c9,
            DATE_PART('time', datecol) as c10,
            DATE_PART('decade', datecol) as c11,
            DATE_PART('century', datecol) as c12,
            DATE_PART('millennium', datecol) as c13,
            DATE_PART('quarter', datecol) as c14,
            DATE_PART('timezone', datecol) as c15,
            DATE_PART('epoch', datecol) as c16,
      FROM datestbl
"#,
        )
        .arg("--try-parsedates");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec![
            "c1", "c2", "c3", "c4", "c5", "c6", "c61", "c62", "c63", "c7", "c8", "c9", "c10",
            "c11", "c12", "c13", "c14", "c15", "c16"
        ],
        svec![
            "2012",
            "1",
            "20",
            "15",
            "30",
            "20",
            "20000.0",
            "20000000.0",
            "20000000000.0",
            "3",
            "20",
            "5",
            "15:30:20.000000000",
            "201",
            "21",
            "3",
            "1",
            "0",
            "1327073420.0"
        ],
        svec![
            "2012",
            "11",
            "5",
            "10",
            "30",
            "20",
            "20123.4",
            "20123400.0",
            "20123400000.0",
            "45",
            "310",
            "1",
            "10:30:20.123400000",
            "201",
            "21",
            "3",
            "4",
            "0",
            "1352111420.1234"
        ],
        svec![
            "1999",
            "3",
            "15",
            "14",
            "30",
            "20",
            "20123.4",
            "20123400.0",
            "20123400000.0",
            "11",
            "74",
            "1",
            "14:30:20.123400000",
            "199",
            "20",
            "2",
            "1",
            "0",
            "921508220.1234"
        ],
        svec![
            "1978",
            "8",
            "6",
            "0",
            "30",
            "20",
            "20123.4",
            "20123400.0",
            "20123400000.0",
            "31",
            "218",
            "0",
            "00:30:20.123400000",
            "197",
            "20",
            "2",
            "3",
            "0",
            "271211420.1234"
        ],
    ];

    assert_eq!(got, expected);
}

#[test]
fn sqlp_date() {
    let wrk = Workdir::new("sqlp_date");

    let mut cmd = wrk.command("sqlp");
    cmd.arg("SKIP_INPUT").arg(
        r#"
        SELECT 
            DATE('2021-03-15') as c1,
            DATE('2021-03-15 10:30:20', '%Y-%m-%d %H:%M:%S') as c2,
            DATE('03-15-2021 10:30:20 AM EST', '%m-%d-%Y %I:%M:%S %p %Z') as c3"#,
    );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    // this is the documented behavior of the date function
    // use STRFTIME and STRPTIME for more control
    let expected = vec![
        svec!["c1", "c2", "c3"],
        svec!["2021-03-15", "2021-03-15", "2021-03-15"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn sqlp_date_strftime() {
    let wrk = Workdir::new("sqlp_date_strftime");

    wrk.create(
        "data.csv",
        vec![
            svec!["dtm", "dt", "tm"],
            svec!["1972-03-06 23:50:03", "1978-07-05", "10:10:10"],
            svec!["1980-09-30 01:25:50", "1969-12-31", "22:33:55"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv")
        .arg(
            r#"
        SELECT
      STRFTIME(dtm,'%m.%d.%Y/%T') AS s_dtm,
      STRFTIME(dt,'%B %d, %Y') AS s_dt,
      STRFTIME(tm,'%S.%M.%H') AS s_tm,
    FROM data"#,
        )
        .arg("--try-parsedates");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["s_dtm", "s_dt", "s_tm"],
        svec!["03.06.1972/23:50:03", "July 05, 1978", "10.10.10"],
        svec!["09.30.1980/01:25:50", "December 31, 1969", "55.33.22"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn sqlp_read_jsonl() {
    let wrk = Workdir::new("sqlp_read_jsonl");

    let test_jsonl = wrk.load_test_file("boston311-10.jsonl");

    let mut cmd = wrk.command("sqlp");
    cmd.arg("SKIP_INPUT").arg(
        format!(
            "SELECT * FROM read_json('{}') WHERE source = 'City Worker App'",
            test_jsonl
        )
        .as_str(),
    );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec![
            "case_enquiry_id",
            "open_dt",
            "target_dt",
            "closed_dt",
            "ontime",
            "case_status",
            "closure_reason",
            "case_title",
            "subject",
            "reason",
            "type",
            "queue",
            "department",
            "submittedphoto",
            "closedphoto",
            "location",
            "fire_district",
            "pwd_district",
            "city_council_district",
            "police_district",
            "neighborhood",
            "neighborhood_services_district",
            "ward",
            "precinct",
            "location_street_name",
            "location_zipcode",
            "latitude",
            "longitude",
            "source"
        ],
        svec![
            "101004120108",
            "2022-01-08 12:54:49",
            "2022-01-11 08:30:00",
            "2022-01-09 06:43:06",
            "ONTIME",
            "Closed",
            "Case Closed. Closed date : Sun Jan 09 06:43:06 EST 2022 Noted ",
            "CE Collection",
            "Public Works Department",
            "Street Cleaning",
            "CE Collection",
            "PWDx_District 1C: Downtown",
            "PWDx",
            "",
            "",
            "198 W Springfield St  Roxbury  MA  02118",
            "4",
            "1C",
            "7",
            "D4",
            "South End",
            "6",
            "Ward 9",
            "0902",
            "198 W Springfield St",
            "2118",
            "42.3401",
            "-71.0803",
            "City Worker App"
        ],
        svec![
            "101004141354",
            "2022-01-20 08:07:49",
            "2022-01-21 08:30:00",
            "2022-01-20 08:45:03",
            "ONTIME",
            "Closed",
            "Case Closed. Closed date : Thu Jan 20 08:45:03 EST 2022 Noted ",
            "CE Collection",
            "Public Works Department",
            "Street Cleaning",
            "CE Collection",
            "PWDx_District 1B: North End",
            "PWDx",
            "",
            "",
            "21-23 Temple St  Boston  MA  02114",
            "3",
            "1B",
            "1",
            "A1",
            "Beacon Hill",
            "3",
            "Ward 3",
            "0306",
            "21-23 Temple St",
            "2114",
            "42.3606",
            "-71.0638",
            "City Worker App"
        ],
        svec![
            "101004141367",
            "2022-01-20 08:15:45",
            "2022-01-21 08:30:00",
            "2022-01-20 08:45:12",
            "ONTIME",
            "Closed",
            "Case Closed. Closed date : Thu Jan 20 08:45:12 EST 2022 Noted ",
            "CE Collection",
            "Public Works Department",
            "Street Cleaning",
            "CE Collection",
            "PWDx_District 1B: North End",
            "PWDx",
            "",
            "",
            "12 Derne St  Boston  MA  02114",
            "3",
            "1B",
            "1",
            "A1",
            "Beacon Hill",
            "3",
            "Ward 3",
            "0306",
            "12 Derne St",
            "2114",
            "42.3596",
            "-71.0634",
            "City Worker App"
        ],
    ];

    assert_eq!(got, expected);
}

#[test]
fn sqlp_string_like_ops() {
    let wrk = Workdir::new("sqlp_string_like_ops");

    wrk.create(
        "likedata.csv",
        vec![
            svec!["x", "y"],
            svec!["aaa", "abc"],
            svec!["bbb", "b"],
            svec!["a", "aa"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("likedata.csv").arg(
        r#"
        SELECT
            x,
            x ^@ 'a' AS x_starts_with_a,
            x ~~* '%B' AS x_ends_with_b_case_insensitive,
            x ^@ y AS x_starts_with_y,
            x ~~ '%a' AS x_ends_with_a
        FROM likedata"#,
    );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec![
            "x",
            "x_starts_with_a",
            "x_ends_with_b_case_insensitive",
            "x_starts_with_y",
            "x_ends_with_a"
        ],
        svec!["aaa", "true", "false", "false", "true"],
        svec!["bbb", "false", "true", "true", "false"],
        svec!["a", "true", "false", "false", "true"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn sqlp_natural_join() {
    let wrk = Workdir::new("sqlp_natural_join");

    wrk.create(
        "data1.csv",
        vec![
            svec!["CharacterID", "FirstName", "LastName"],
            svec!["1", "Jerna Morat", "Gurgeh"],
            svec!["2", "Cheradenine", "Zakalwe"],
            svec!["3", "Byr", "Genar-Hofoen"],
        ],
    );

    wrk.create(
        "data2.csv",
        vec![
            svec!["CharacterID", "Book"],
            svec!["1", "Player of Games"],
            svec!["2", "Use of Weapons"],
            svec!["3", "Excession"],
        ],
    );

    wrk.create(
        "data3.csv",
        vec![
            svec!["CharacterID", "Ship"],
            svec!["1", "Limiting Factor"],
            svec!["2", "Xenophobe"],
            svec!["3", "Grey Area"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.args(["data1.csv", "data2.csv", "data3.csv"]).arg(
        r#"SELECT COLUMNS('^[^:]+$')
  FROM data1
    NATURAL JOIN data2
    NATURAL JOIN data3
  ORDER BY CharacterID"#,
    );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["CharacterID", "FirstName", "LastName", "Book", "Ship"],
        svec![
            "1",
            "Jerna Morat",
            "Gurgeh",
            "Player of Games",
            "Limiting Factor"
        ],
        svec!["2", "Cheradenine", "Zakalwe", "Use of Weapons", "Xenophobe"],
        svec!["3", "Byr", "Genar-Hofoen", "Excession", "Grey Area"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn sqlp_star_ilike() {
    let wrk = Workdir::new("sqlp_star_ilike");

    wrk.create(
        "starlikedata.csv",
        vec![
            svec!["ID", "FirstName", "LastName", "Address", "City"],
            svec!["333", "Bruce", "Wayne", "The Batcave", "Gotham"],
            svec!["666", "Diana", "Prince", "Paradise Island", "Themyscira"],
            svec!["999", "Clark", "Kent", "Fortress of Solitude", "Metropolis"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("starlikedata.csv").arg(
        r#"
        SELECT * ILIKE '%a%e%'
  FROM starlikedata
  ORDER BY FirstName"#,
    );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["FirstName", "LastName", "Address"],
        svec!["Bruce", "Wayne", "The Batcave"],
        svec!["Clark", "Kent", "Fortress of Solitude"],
        svec!["Diana", "Prince", "Paradise Island"],
    ];

    assert_eq!(got, expected);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("starlikedata.csv").arg(
        r#"
        SELECT * ILIKE '%I%' RENAME (FirstName AS Name) 
  FROM starlikedata
  ORDER BY 3 DESC"#,
    );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["ID", "Name", "City"],
        svec!["666", "Diana", "Themyscira"],
        svec!["999", "Clark", "Metropolis"],
        svec!["333", "Bruce", "Gotham"],
    ];

    assert_eq!(got, expected);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("starlikedata.csv").arg(
        r#"
        SELECT * EXCLUDE (ID, City, LastName) RENAME FirstName AS Name
  FROM starlikedata
  ORDER BY Name"#,
    );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["Name", "Address"],
        svec!["Bruce", "The Batcave"],
        svec!["Clark", "Fortress of Solitude"],
        svec!["Diana", "Paradise Island"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn sqlp_skip_input() {
    let wrk = Workdir::new("sqlp_skip_input");

    let mut cmd = wrk.command("sqlp");
    cmd.arg("SKIP_INPUT")
        .arg("SELECT 1 AS one, '2' AS two, 3.0 AS three");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["one", "two", "three"], svec!["1", "2", "3.0"]];

    assert_eq!(got, expected);
}

#[test]
fn sqlp_autotab_delim() {
    let wrk = Workdir::new("sqlp_autotab_delim");
    wrk.create_with_delim(
        "cities_array.tsv",
        vec![
            svec!["countryid", "cities"],
            svec!["DB", "Dubai,Abu Dhabi,Sharjah"],
            svec!["IN", "Mumbai,Delhi,Bangalore"],
            svec!["US", "New York,Los Angeles,Chicago"],
            svec!["UK", "London,Birmingham,Manchester"],
            svec!["CN", "Beijing"],
            svec!["RU", "Moscow"],
            svec!["NL", "Amsterdam"],
            svec!["IT", "Rome,Milan,Turin,Naples,Venice"],
        ],
        b'\t',
    );

    let output_file = wrk.path("output.tsv").to_string_lossy().to_string();

    let mut cmd = wrk.command("sqlp");
    cmd.arg("cities_array.tsv")
        .arg(
            r#"
            SELECT 
                countryid, cities
            FROM cities_array
    "#,
        )
        .args(["--output", &output_file]);

    wrk.assert_success(&mut cmd);

    let got = wrk.read_to_string(&output_file).unwrap();
    let expected = r#"countryid	cities
DB	Dubai,Abu Dhabi,Sharjah
IN	Mumbai,Delhi,Bangalore
US	New York,Los Angeles,Chicago
UK	London,Birmingham,Manchester
CN	Beijing
RU	Moscow
NL	Amsterdam
IT	Rome,Milan,Turin,Naples,Venice
"#;

    assert_eq!(got, expected);
}

#[test]
fn sqlp_dollar_quoting_string_literals() {
    let wrk = Workdir::new("sqlp_dollar_quoting_string_literals");
    wrk.create(
        "cities_array.csv",
        vec![
            svec!["country_id", "description"],
            svec!["DB", "Dubai"],
            svec!["IN", "India"],
            svec!["US", "United States"],
            svec!["UK", "United Kingdom"],
            svec!["CN", "China"],
            svec!["RU", "Russia"],
            svec!["NL", "Netherlands"],
            svec!["IT", "Italy"],
        ],
    );

    let output_file = wrk.path("output.tsv").to_string_lossy().to_string();

    let mut cmd = wrk.command("sqlp");
    cmd.arg("cities_array.csv")
        .arg(
            r#"SELECT country_id, $$This is a literal $,%,',"$$ AS complex_literal FROM cities_array"#,
        )
        .args(["--output", &output_file]);

    wrk.assert_success(&mut cmd);

    let got = wrk.read_to_string(&output_file).unwrap();
    let expected = r#"country_id	complex_literal
DB	"This is a literal $,%,',"""
IN	"This is a literal $,%,',"""
US	"This is a literal $,%,',"""
UK	"This is a literal $,%,',"""
CN	"This is a literal $,%,',"""
RU	"This is a literal $,%,',"""
NL	"This is a literal $,%,',"""
IT	"This is a literal $,%,',"""
"#;

    assert_eq!(got, expected);
}

#[test]
fn sqlp_string_function_joins() {
    let wrk = Workdir::new("sqlp_string_function_joins");

    // Create left table with partial strings
    wrk.create(
        "left.csv",
        vec![
            svec!["id", "val"],
            svec!["1", "cat"],
            svec!["2", "dog"],
            svec!["3", "bird"],
            svec!["4", "fish"],
        ],
    );

    // Create right table with full strings
    wrk.create(
        "right.csv",
        vec![
            svec!["id", "val"],
            svec!["1", "category"],
            svec!["2", "doghouse"],
            svec!["3", "jailbird"],
            svec!["4", "starfish"],
            svec!["5", "catalog"],
            svec!["6", "hotdog"],
        ],
    );

    // Test STRPOS
    let mut cmd = wrk.command("sqlp");
    cmd.args(["left.csv", "right.csv"]).arg(
        "SELECT l.val as left_val, r.val as right_val FROM left l CROSS JOIN right r WHERE \
         STRPOS(r.val, l.val) > 0 ORDER BY l.val, r.val",
    );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["left_val", "right_val"],
        svec!["bird", "jailbird"],
        svec!["cat", "catalog"],
        svec!["cat", "category"],
        svec!["dog", "doghouse"],
        svec!["dog", "hotdog"],
        svec!["fish", "starfish"],
    ];
    assert_eq!(got, expected);

    // Test STARTS_WITH
    let mut cmd = wrk.command("sqlp");
    cmd.args(["left.csv", "right.csv"]).arg(
        "SELECT l.val as left_val, r.val as right_val FROM left l CROSS JOIN right r WHERE \
         STARTS_WITH(r.val, l.val) ORDER BY l.val, r.val",
    );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["left_val", "right_val"],
        svec!["cat", "catalog"],
        svec!["cat", "category"],
        svec!["dog", "doghouse"],
    ];
    assert_eq!(got, expected);

    // Test ENDS_WITH
    let mut cmd = wrk.command("sqlp");
    cmd.args(["left.csv", "right.csv"]).arg(
        "SELECT l.val as left_val, r.val as right_val FROM left l CROSS JOIN right r WHERE \
         ENDS_WITH(r.val, l.val) ORDER BY l.val, r.val",
    );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["left_val", "right_val"],
        svec!["bird", "jailbird"],
        svec!["dog", "hotdog"],
        svec!["fish", "starfish"],
    ];
    assert_eq!(got, expected);

    // Test reverse STRPOS (left contains right)
    let mut cmd = wrk.command("sqlp");
    cmd.args(["left.csv", "right.csv"]).arg(
        "SELECT l.val as left_val, r.val as right_val FROM left l CROSS JOIN right r WHERE \
         STRPOS(l.val, r.val) > 0 ORDER BY l.val, r.val",
    );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["left_val", "right_val"]]; // Empty because no left values contain right values in our test data
    assert_eq!(got, expected);
}

#[test]
fn sqlp_string_to_array() {
    let wrk = Workdir::new("sqlp_string_to_array");
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "cities"],
            svec!["1", "Dubai,Abu Dhabi,Sharjah"],
            svec!["2", "Mumbai,Delhi,Bangalore"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv")
        .arg(
            r#"
        SELECT id, STRING_TO_ARRAY(cities, ',') AS cities FROM data
    "#,
        )
        .args(["--format", "json"]);

    let got: String = wrk.stdout_on_success(&mut cmd);
    let expected = r#"[{"id":1,"cities":["Dubai","Abu Dhabi","Sharjah"]},{"id":2,"cities":["Mumbai","Delhi","Bangalore"]}]"#;
    assert_eq!(got, expected);
}

#[test]
fn sqlp_split_part() {
    let wrk = Workdir::new("sqlp_split_part");
    wrk.create(
        "data.csv",
        vec![
            svec!["s"],
            svec!["xx,yy,zz"],
            svec!["abc,,xyz,???,hmmm"],
            svec![""],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv").arg(
        r#"
        SELECT
          SPLIT_PART(s,',',1) AS "s+1",
          SPLIT_PART(s,',',3) AS "s+3",
          SPLIT_PART(s,',',-2) AS "s-2",
        FROM data
    "#,
    );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["s+1", "s+3", "s-2"],
        svec!["xx", "zz", "yy"],
        svec!["abc", "xyz", "???"],
        svec!["", "", ""],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_corr() {
    let wrk = Workdir::new("sqlp_corr");
    wrk.create(
        "data.csv",
        vec![
            svec!["foo", "bar"],
            svec!["1", "2"],
            svec!["2", "4"],
            svec!["3", "7"],
            svec!["4", "5"],
            svec!["5", "9"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv")
        .arg("SELECT CORR(foo, bar) AS corr FROM data")
        .args(["--float-precision", "6"]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["corr"], svec!["0.877809"]];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_covar_pop() {
    let wrk = Workdir::new("sqlp_covar_pop");
    wrk.create(
        "data.csv",
        vec![
            svec!["foo", "bar"],
            svec!["1", "2"],
            svec!["2", "4"],
            svec!["3", "7"],
            svec!["4", "5"],
            svec!["5", "9"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv")
        .arg("SELECT COVAR(foo, bar) AS covar FROM data")
        .args(["--float-precision", "2"]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["covar"], svec!["3.75"]];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_corr_covar_covar_pop() {
    let wrk = Workdir::new("sqlp_corr_covar_covar_pop");
    wrk.create(
        "data.csv",
        vec![
            svec!["foo", "bar"],
            svec!["1", "2"],
            svec!["2", "4"],
            svec!["3", "7"],
            svec!["4", "5"],
            svec!["5", "9"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv")
        .arg(
            "SELECT CORR(foo, bar) AS corr, COVAR(foo, bar) AS covar, COVAR_POP(foo, bar) AS \
             covar_pop FROM data",
        )
        .args(["--float-precision", "2"]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["corr", "covar", "covar_pop"],
        svec!["0.88", "3.75", "3.00"],
    ];
    assert_eq!(got, expected);
}

// #[test]
// fn sqlp_generate_graphviz_plan() {
//     let wrk = Workdir::new("sqlp_generate_graphviz_plan");

//     wrk.create(
//         "data.csv",
//         vec![
//             svec!["a", "b", "c"],
//             svec!["1", "2", "3"],
//             svec!["4", "5", "6"],
//             svec!["7", "8", "9"],
//         ],
//     );

//     let output_dotfile = wrk.path("output.dot").to_string_lossy().to_string();

//     let mut cmd = wrk.command("sqlp");
//     cmd.env("POLARS_VISUALIZE_PHYSICAL_PLAN", output_dotfile.as_str())
//         .arg("data.csv")
//         .arg(
//             r#"
//         SELECT a, b, c
//         FROM data
//         WHERE a > 2
//         ORDER BY a DESC
//     "#,
//         )
//         .arg("--streaming");

//     wrk.assert_success(&mut cmd);

//     assert!(std::path::Path::new(&output_dotfile).exists());

//     let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
//     let expected = vec![
//         svec!["a", "b", "c"],
//         svec!["7", "8", "9"],
//         svec!["4", "5", "6"],
//     ];

//     assert_eq!(got, expected);

//     let got_dot = wrk.read_to_string(&output_dotfile).unwrap();
//     let expected_dot = r#"digraph {
//     "Projection" -> "Filter";
//     "Filter" -> "CsvScan";
// }"#;

//     assert_eq!(got_dot, expected_dot);
// }

#[test]
fn sqlp_decimal_comma_validation() {
    let wrk = Workdir::new("sqlp_decimal_comma_validation");

    // Create test data with decimal commas
    let test_data = vec![
        svec!["id", "value"],
        svec!["1", "100,50"],
        svec!["2", "200,75"],
    ];
    wrk.create("data.csv", test_data);

    // Test 1: --decimal-comma with comma delimiter should fail
    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv")
        .arg("--decimal-comma")
        .arg("select * from _t_1");

    let got = wrk.stderr_on_error(&mut cmd);
    assert!(got.contains("Using --decimal-comma with a comma separator is invalid"));

    // Test 2: --decimal-comma with semicolon delimiter should succeed
    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv")
        .arg("--decimal-comma")
        .args(["--delimiter", ";"])
        .arg("select * from _t_1");

    let got: String = wrk.stdout_on_success(&mut cmd);
    let expected = "id,value\n\"1,\"\"100,50\"\"\"\n\"2,\"\"200,75\"\"\"";
    assert_eq!(got, expected);

    // Test 3: --decimal-comma with tab delimiter should succeed
    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv")
        .arg("--decimal-comma")
        .args(["--delimiter", "\t"])
        .arg("select * from _t_1");

    let got: String = wrk.stdout_on_success(&mut cmd);
    let expected = "id,value\n\"1,\"\"100,50\"\"\"\n\"2,\"\"200,75\"\"\"";
    assert_eq!(got, expected);

    // Test 4: --decimal-comma with pipe delimiter should succeed
    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv")
        .arg("--decimal-comma")
        .args(["--delimiter", "|"])
        .arg("select * from _t_1");

    let got: String = wrk.stdout_on_success(&mut cmd);
    let expected = "id,value\n\"1,\"\"100,50\"\"\"\n\"2,\"\"200,75\"\"\"";
    assert_eq!(got, expected);
}

#[test]
fn sqlp_decimal_comma_validation_with_tsv_file() {
    let wrk = Workdir::new("sqlp_decimal_comma_validation_with_tsv_file");

    // Create test data with decimal commas in TSV format
    let test_data = vec![
        svec!["id", "value"],
        svec!["1", "100,50"],
        svec!["2", "200,75"],
    ];
    wrk.create_with_delim("data.tsv", test_data, b'\t');

    // Test: --decimal-comma with TSV file (tab delimiter) should succeed
    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.tsv")
        .arg("--decimal-comma")
        .arg("select * from _t_1");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["id", "value"],
        svec!["1", "100,5"],
        svec!["2", "200,75"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_decimal_comma_validation_with_ssv_file() {
    let wrk = Workdir::new("sqlp_decimal_comma_validation_with_ssv_file");

    // Create test data with decimal commas in SSV format
    let test_data = vec![
        svec!["id", "value"],
        svec!["1", "100,50"],
        svec!["2", "200,75"],
    ];
    wrk.create_with_delim("data.ssv", test_data, b';');

    // Test: --decimal-comma with SSV file (semicolon delimiter) should succeed
    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.ssv")
        .arg("--decimal-comma")
        .arg("select * from _t_1");

    let got: String = wrk.stdout_on_success(&mut cmd);
    let expected = "id,value\n1,\"100,5\"\n2,\"200,75\"";
    assert_eq!(got, expected);
}

#[test]
fn sqlp_decimal_comma_validation_with_output_file() {
    let wrk = Workdir::new("sqlp_decimal_comma_validation_with_output_file");

    // Create test data with decimal commas
    let test_data = vec![
        svec!["id", "value"],
        svec!["1", "100,50"],
        svec!["2", "200,75"],
    ];
    wrk.create_with_delim("data.csv", test_data, b';');

    // Test: --decimal-comma with output file should validate the output delimiter
    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv")
        .arg("--decimal-comma")
        .args(["--delimiter", ";"])
        .args(["--output", "output.csv"])
        .arg("select * from _t_1");

    wrk.assert_success(&mut cmd);
    let got: String = wrk.read_to_string("output.csv").unwrap();
    let expected = "id;value\n1;100,5\n2;200,75\n";
    assert_eq!(got, expected);

    // Test: --decimal-comma with output file that would have comma delimiter should fail
    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv")
        .arg("--decimal-comma")
        .args(["--output", "output.csv"])
        .arg("select * from _t_1");

    let got = wrk.stderr_on_error(&mut cmd);
    assert!(got.contains("Using --decimal-comma with a comma separator is invalid"));
}

#[test]
fn sqlp_decimal_comma_validation_with_tsv_output() {
    let wrk = Workdir::new("sqlp_decimal_comma_validation_with_tsv_output");

    // Create test data with decimal commas
    let test_data = vec![
        svec!["id", "value"],
        svec!["1", "100,50"],
        svec!["2", "200,75"],
    ];
    wrk.create_with_delim("data.csv", test_data, b'\t');

    // Test: --decimal-comma with TSV output file should succeed
    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv")
        .arg("--decimal-comma")
        .args(["--delimiter", ";"])
        .args(["--output", "output.tsv"])
        .arg("select * from _t_1");

    wrk.assert_success(&mut cmd);
    let got: String = wrk.read_to_string("output.tsv").unwrap();
    let expected = "\"id\tvalue\"\n\"1\t100,50\"\n\"2\t200,75\"\n";
    assert_eq!(got, expected);
}

#[test]
fn sqlp_decimal_comma_validation_with_ssv_output() {
    let wrk = Workdir::new("sqlp_decimal_comma_validation_with_ssv_output");

    // Create test data with decimal commas
    let test_data = vec![
        svec!["id", "value"],
        svec!["1", "100,50"],
        svec!["2", "200,75"],
    ];
    wrk.create_with_delim("data.csv", test_data, b';');

    // Test: --decimal-comma with SSV output file should succeed
    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv")
        .arg("--decimal-comma")
        .args(["--delimiter", ";"])
        .args(["--output", "output.ssv"])
        .arg("select * from _t_1");

    wrk.assert_success(&mut cmd);
    let got: String = wrk.read_to_string("output.ssv").unwrap();
    let expected = "id;value\n1;100,5\n2;200,75\n";
    assert_eq!(got, expected);
}

#[test]
fn sqlp_decimal_comma_validation_with_skip_input() {
    let wrk = Workdir::new("sqlp_decimal_comma_validation_with_skip_input");

    // Create test data with decimal commas
    let test_data = vec![
        svec!["id", "value"],
        svec!["1", "100,50"],
        svec!["2", "200,75"],
    ];
    wrk.create("data.csv", test_data);

    // Test: --decimal-comma with SKIP_INPUT should succeed since no validation is performed
    let mut cmd = wrk.command("sqlp");
    cmd.arg("SKIP_INPUT")
        .arg("--decimal-comma")
        .args(["--output", "output.csv"])
        .arg("select * from read_csv('data.csv')");

    wrk.assert_success(&mut cmd);
    let got: String = wrk.read_to_string("output.csv").unwrap();
    let expected = "id,value\n1,\"100,50\"\n2,\"200,75\"\n";
    assert_eq!(got, expected);
}

#[test]
fn sqlp_union_positional() {
    let wrk = Workdir::new("sqlp_union_positional");

    // Create first table with columns "Value" and "Tag"
    wrk.create(
        "df1.csv",
        vec![
            svec!["Value", "Tag"],
            svec!["100", "hello"],
            svec!["200", "foo"],
        ],
    );

    // Create second table with different column names "Number" and "String"
    wrk.create(
        "df2.csv",
        vec![
            svec!["Number", "String"],
            svec!["300", "world"],
            svec!["400", "bar"],
        ],
    );

    // Test: UNION should combine tables positionally, using column names from first table
    let mut cmd = wrk.command("sqlp");
    cmd.args(["df1.csv", "df2.csv"]).arg(
        r#"SELECT u.* FROM (
            SELECT * FROM df1
            UNION
            SELECT * FROM df2
        ) u ORDER BY Value"#,
    );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["Value", "Tag"],
        svec!["100", "hello"],
        svec!["200", "foo"],
        svec!["300", "world"],
        svec!["400", "bar"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_unnest_issue_3108_first() {
    let wrk = Workdir::new("sqlp_unnest_issue_3108_first");

    wrk.create("data.csv", vec![svec!["id", "data"], svec!["1", "a,b,c"]]);

    // Since pola-rs/polars#29833, mixing an aggregate with a non-aggregated UNNEST
    // without a GROUP BY is rejected, as standard SQL requires.
    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv")
        .arg("select first(id) as idf, unnest(string_to_array(data, ',')) as value from data");

    let got = wrk.stderr_on_error(&mut cmd);
    assert!(
        got.contains("should participate in the GROUP BY clause or an aggregate function"),
        "unexpected stderr: {got}"
    );
}

#[test]
fn sqlp_rank_funcs() {
    let wrk = Workdir::new("sqlp_rank_funcs");

    wrk.create(
        "data.csv",
        vec![
            svec!["id", "category", "value"],
            svec!["1", "A", "20"],
            svec!["2", "A", "10"],
            svec!["3", "A", "25"],
            svec!["4", "B", "10"],
            svec!["5", "B", "40"],
            svec!["6", "B", "25"],
            svec!["7", "C", "35"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv").arg(
        r#"SELECT
            value,
            ROW_NUMBER() OVER (ORDER BY value DESC, category DESC) AS row_num,
            RANK() OVER (ORDER BY value DESC, category DESC) AS rank,
            DENSE_RANK() OVER (ORDER BY value DESC, category DESC) AS dense_rank
        FROM data
        ORDER BY value, id DESC"#,
    );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["value", "row_num", "rank", "dense_rank"],
        svec!["10", "6", "6", "6"],
        svec!["10", "7", "7", "7"],
        svec!["20", "5", "5", "5"],
        svec!["25", "3", "3", "3"],
        svec!["25", "4", "4", "4"],
        svec!["35", "2", "2", "2"],
        svec!["40", "1", "1", "1"],
    ];
    assert_eq!(got, expected);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv").arg(
        r#"SELECT
            value,
            ROW_NUMBER() OVER (ORDER BY value) AS row_num,
            RANK() OVER (ORDER BY value) AS rank,
            DENSE_RANK() OVER (ORDER BY value) AS dense_rank
        FROM data
        ORDER BY value, id"#,
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["value", "row_num", "rank", "dense_rank"],
        svec!["10", "1", "1", "1"],
        svec!["10", "2", "1", "1"],
        svec!["20", "3", "3", "2"],
        svec!["25", "4", "4", "3"],
        svec!["25", "5", "4", "3"],
        svec!["35", "6", "6", "4"],
        svec!["40", "7", "7", "5"],
    ];
    assert_eq!(got, expected);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv").arg(
        r#"SELECT
            category,
            value,
            ROW_NUMBER() OVER (PARTITION BY category ORDER BY value) AS row_num,
            RANK() OVER (PARTITION BY category ORDER BY value) AS rank,
            DENSE_RANK() OVER (PARTITION BY category ORDER BY value) AS dense
        FROM data
        ORDER BY category, value"#,
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["category", "value", "row_num", "rank", "dense"],
        svec!["A", "10", "1", "1", "1"],
        svec!["A", "20", "2", "2", "2"],
        svec!["A", "25", "3", "3", "3"],
        svec!["B", "10", "1", "1", "1"],
        svec!["B", "25", "2", "2", "2"],
        svec!["B", "40", "3", "3", "3"],
        svec!["C", "35", "1", "1", "1"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_named_window_references() {
    let wrk = Workdir::new("sqlp_named_window_references");

    wrk.create(
        "data.csv",
        vec![
            svec!["id", "category", "value"],
            svec!["1", "A", "20"],
            svec!["2", "A", "10"],
            svec!["3", "A", "30"],
            svec!["4", "B", "15"],
            svec!["5", "B", "50"],
            svec!["6", "B", "30"],
            svec!["7", "C", "35"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv").arg(
        r#"SELECT
        category,
        value,
        SUM(value) OVER w AS "w:sum",
        MIN(value) OVER w AS "w:min",
        AVG(value) OVER w AS "w:avg",
      FROM data
      WINDOW w AS (PARTITION BY category ORDER BY value)
      ORDER BY category, value"#,
    );
    // AVG honors the ORDER BY's running frame like SUM and MIN do. Before
    // pola-rs/polars#29720 (py-2.0.0) it returned the whole-partition average.
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["category", "value", "w:sum", "w:min", "w:avg"],
        svec!["A", "10", "10", "10", "10.0"],
        svec!["A", "20", "30", "10", "15.0"],
        svec!["A", "30", "60", "10", "20.0"],
        svec!["B", "15", "15", "15", "15.0"],
        svec!["B", "30", "45", "15", "22.5"],
        svec!["B", "50", "95", "15", "31.666666666666668"],
        svec!["C", "35", "35", "35", "35.0"],
    ];
    assert_eq!(got, expected);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv").arg(
        r#"SELECT
        category,
        value,
        AVG(value) OVER w1 AS category_avg,
        SUM(value) OVER w2 AS running_value,
        COUNT(*) OVER w3 AS total_count
      FROM data
      WINDOW
        w1 AS (PARTITION BY category),
        w2 AS (ORDER BY value),
        w3 AS ()
      ORDER BY category, value"#,
    );
    // The two value-30 rows are peers under w2, so both get the same running sum
    // (105). Before pola-rs/polars#29736 (py-2.0.0) A/30 got 75.
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec![
            "category",
            "value",
            "category_avg",
            "running_value",
            "total_count"
        ],
        svec!["A", "10", "20.0", "10", "7"],
        svec!["A", "20", "20.0", "45", "7"],
        svec!["A", "30", "20.0", "105", "7"],
        svec!["B", "15", "31.666666666666668", "25", "7"],
        svec!["B", "30", "31.666666666666668", "105", "7"],
        svec!["B", "50", "31.666666666666668", "190", "7"],
        svec!["C", "35", "35.0", "140", "7"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_array_to_string() {
    let wrk = Workdir::new("sqlp_array_to_string");

    wrk.create(
        "data.csv",
        vec![
            svec!["a", "b"],
            svec!["first", "1"],
            svec!["first", "1"],
            svec!["third", "42"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv").arg(
        r#"
        SELECT b, ARRAY_TO_STRING("a",', ') AS a2s,
        FROM (
            SELECT b, ARRAY_AGG(a) AS "a"
            FROM data
            GROUP BY b
        ) tbl
        ORDER BY a2s"#,
    );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["b", "a2s"],
        svec!["1", "first, first"],
        svec!["42", "third"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_unnest_issue_3108() {
    let wrk = Workdir::new("sqlp_unnest_issue_3108");

    wrk.create(
        "data.csv",
        vec![
            svec!["id", "data"],
            svec!["1", "a,b,c"],
            svec!["2", ""],
            svec!["3", "b,c,d"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv")
        .arg("select id, unnest(string_to_array(data, ',')) as value from data");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    // pola-rs/polars#30996: UNNEST of a NULL list returns no rows, so id 2 (empty `data`, read
    // as NULL) has none. On 93d31f0 it had one row with an empty `value`.
    let expected = vec![
        svec!["id", "value"],
        svec!["1", "a"],
        svec!["1", "b"],
        svec!["1", "c"],
        svec!["3", "b"],
        svec!["3", "c"],
        svec!["3", "d"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_distinct_basic() {
    let wrk = Workdir::new("sqlp_distinct_basic");
    wrk.create(
        "data.csv",
        vec![
            svec!["category", "subcategory", "value", "status", "score"],
            svec!["A", "x", "100", "active", "10"],
            svec!["A", "x", "100", "active", "20"],
            svec!["B", "y", "200", "active", "30"],
            svec!["B", "y", "200", "inactive", "30"],
            svec!["B", "z", "300", "active", "40"],
            svec!["C", "x", "400", "inactive", "50"],
            svec!["C", "y", "500", "active", "60"],
            svec!["", "x", "600", "active", "70"],
            svec!["", "y", "700", "inactive", "80"],
            svec!["A", "x", "100", "active", "10"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv")
        .args(["--rnull-values", "<empty string>"])
        .args(["--wnull-value", "NULL"])
        .arg("SELECT DISTINCT category FROM data ORDER BY category NULLS LAST");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["category"],
        svec!["A"],
        svec!["B"],
        svec!["C"],
        svec!["NULL"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_distinct_multiple_columns() {
    let wrk = Workdir::new("sqlp_distinct_multiple_columns");
    wrk.create(
        "data.csv",
        vec![
            svec!["category", "subcategory", "value", "status", "score"],
            svec!["A", "x", "100", "active", "10"],
            svec!["A", "x", "100", "active", "20"],
            svec!["B", "y", "200", "active", "30"],
            svec!["B", "y", "200", "inactive", "30"],
            svec!["B", "z", "300", "active", "40"],
            svec!["C", "x", "400", "inactive", "50"],
            svec!["C", "y", "500", "active", "60"],
            svec!["", "x", "600", "active", "70"],
            svec!["", "y", "700", "inactive", "80"],
            svec!["A", "x", "100", "active", "10"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv")
        .args(["--rnull-values", "<empty string>"])
        .args(["--wnull-value", "NULL"])
        .arg(
            "SELECT DISTINCT category, subcategory FROM data ORDER BY category NULLS LAST, \
             subcategory",
        );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["category", "subcategory"],
        svec!["A", "x"],
        svec!["B", "y"],
        svec!["B", "z"],
        svec!["C", "x"],
        svec!["C", "y"],
        svec!["NULL", "x"],
        svec!["NULL", "y"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_distinct_with_nulls() {
    let wrk = Workdir::new("sqlp_distinct_with_nulls");
    wrk.create(
        "data.csv",
        vec![
            svec!["category", "subcategory", "value", "status", "score"],
            svec!["A", "x", "100", "active", "10"],
            svec!["A", "x", "100", "active", "20"],
            svec!["B", "y", "200", "active", "30"],
            svec!["B", "y", "200", "inactive", "30"],
            svec!["B", "z", "300", "active", "40"],
            svec!["C", "x", "400", "inactive", "50"],
            svec!["C", "y", "500", "active", "60"],
            svec!["", "x", "600", "active", "70"],
            svec!["", "y", "700", "inactive", "80"],
            svec!["A", "x", "100", "active", "10"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv")
        .args(["--rnull-values", "<empty string>"])
        .args(["--wnull-value", "NULL"])
        .arg("SELECT DISTINCT category FROM data ORDER BY category NULLS FIRST");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["category"],
        svec!["NULL"],
        svec!["A"],
        svec!["B"],
        svec!["C"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_distinct_all_columns() {
    let wrk = Workdir::new("sqlp_distinct_all_columns");
    wrk.create(
        "data.csv",
        vec![
            svec!["category", "subcategory", "value", "status", "score"],
            svec!["A", "x", "100", "active", "10"],
            svec!["A", "x", "100", "active", "20"],
            svec!["B", "y", "200", "active", "30"],
            svec!["B", "y", "200", "inactive", "30"],
            svec!["B", "z", "300", "active", "40"],
            svec!["C", "x", "400", "inactive", "50"],
            svec!["C", "y", "500", "active", "60"],
            svec!["", "x", "600", "active", "70"],
            svec!["", "y", "700", "inactive", "80"],
            svec!["A", "x", "100", "active", "10"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv")
        .args(["--rnull-values", "<empty string>"])
        .args(["--wnull-value", "NULL"])
        .arg(
            "SELECT DISTINCT * FROM data ORDER BY category NULLS LAST, subcategory, value, \
             status, score",
        );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["category", "subcategory", "value", "status", "score"],
        svec!["A", "x", "100", "active", "10"],
        svec!["A", "x", "100", "active", "20"],
        svec!["B", "y", "200", "active", "30"],
        svec!["B", "y", "200", "inactive", "30"],
        svec!["B", "z", "300", "active", "40"],
        svec!["C", "x", "400", "inactive", "50"],
        svec!["C", "y", "500", "active", "60"],
        svec!["NULL", "x", "600", "active", "70"],
        svec!["NULL", "y", "700", "inactive", "80"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_distinct_on_basic() {
    let wrk = Workdir::new("sqlp_distinct_on_basic");
    wrk.create(
        "data.csv",
        vec![
            svec!["category", "subcategory", "value", "status", "score"],
            svec!["A", "x", "100", "active", "10"],
            svec!["A", "x", "100", "active", "20"],
            svec!["B", "y", "200", "active", "30"],
            svec!["B", "y", "200", "inactive", "30"],
            svec!["B", "z", "300", "active", "40"],
            svec!["C", "x", "400", "inactive", "50"],
            svec!["C", "y", "500", "active", "60"],
            svec!["", "x", "600", "active", "70"],
            svec!["", "y", "700", "inactive", "80"],
            svec!["A", "x", "100", "active", "10"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv")
        .args(["--rnull-values", "<empty string>"])
        .args(["--wnull-value", "NULL"])
        .arg(
            "SELECT DISTINCT ON (category) category, value, status FROM data ORDER BY category \
             NULLS LAST, value DESC",
        );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["category", "value", "status"],
        svec!["A", "100", "active"],
        svec!["B", "300", "active"],
        svec!["C", "500", "active"],
        svec!["NULL", "700", "inactive"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_distinct_on_multiple_keys() {
    let wrk = Workdir::new("sqlp_distinct_on_multiple_keys");
    wrk.create(
        "data.csv",
        vec![
            svec!["category", "subcategory", "value", "status", "score"],
            svec!["A", "x", "100", "active", "10"],
            svec!["A", "x", "100", "active", "20"],
            svec!["B", "y", "200", "active", "30"],
            svec!["B", "y", "200", "inactive", "30"],
            svec!["B", "z", "300", "active", "40"],
            svec!["C", "x", "400", "inactive", "50"],
            svec!["C", "y", "500", "active", "60"],
            svec!["", "x", "600", "active", "70"],
            svec!["", "y", "700", "inactive", "80"],
            svec!["A", "x", "100", "active", "10"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv")
        .args(["--rnull-values", "<empty string>"])
        .args(["--wnull-value", "NULL"])
        .arg(
            "SELECT DISTINCT ON (category, subcategory) * FROM data ORDER BY category NULLS LAST, \
             subcategory, score DESC",
        );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["category", "subcategory", "value", "status", "score"],
        svec!["A", "x", "100", "active", "20"],
        svec!["B", "y", "200", "active", "30"],
        svec!["B", "z", "300", "active", "40"],
        svec!["C", "x", "400", "inactive", "50"],
        svec!["C", "y", "500", "active", "60"],
        svec!["NULL", "x", "600", "active", "70"],
        svec!["NULL", "y", "700", "inactive", "80"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_distinct_on_with_nulls() {
    let wrk = Workdir::new("sqlp_distinct_on_with_nulls");
    wrk.create(
        "data.csv",
        vec![
            svec!["category", "subcategory", "value", "status", "score"],
            svec!["A", "x", "100", "active", "10"],
            svec!["A", "x", "100", "active", "20"],
            svec!["B", "y", "200", "active", "30"],
            svec!["B", "y", "200", "inactive", "30"],
            svec!["B", "z", "300", "active", "40"],
            svec!["C", "x", "400", "inactive", "50"],
            svec!["C", "y", "500", "active", "60"],
            svec!["", "x", "600", "active", "70"],
            svec!["", "y", "700", "inactive", "80"],
            svec!["A", "x", "100", "active", "10"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv")
        .args(["--rnull-values", "<empty string>"])
        .args(["--wnull-value", "NULL"])
        .arg("SELECT DISTINCT ON (category) * FROM data ORDER BY category NULLS LAST, value DESC");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["category", "subcategory", "value", "status", "score"],
        svec!["A", "x", "100", "active", "10"],
        svec!["B", "z", "300", "active", "40"],
        svec!["C", "y", "500", "active", "60"],
        svec!["NULL", "y", "700", "inactive", "80"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_distinct_on_expression() {
    // Note: DISTINCT ON only supports column names, not expressions.
    // This test verifies that DISTINCT ON works with a computed column in ORDER BY
    // by using a column alias approach instead.
    let wrk = Workdir::new("sqlp_distinct_on_expression");
    wrk.create(
        "data.csv",
        vec![
            svec!["category", "subcategory", "value", "status", "score"],
            svec!["A", "x", "100", "active", "10"],
            svec!["A", "x", "100", "active", "20"],
            svec!["B", "y", "200", "active", "30"],
            svec!["B", "y", "200", "inactive", "30"],
            svec!["B", "z", "300", "active", "40"],
            svec!["C", "x", "400", "inactive", "50"],
            svec!["C", "y", "500", "active", "60"],
            svec!["", "x", "600", "active", "70"],
            svec!["", "y", "700", "inactive", "80"],
            svec!["A", "x", "100", "active", "10"],
        ],
    );

    // Since DISTINCT ON doesn't support expressions, we test with a column name
    // but use an expression in ORDER BY to verify ordering works correctly
    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv")
        .args(["--rnull-values", "<empty string>"])
        .args(["--wnull-value", "NULL"])
        .arg(
            "SELECT DISTINCT ON (category) category, value FROM data ORDER BY category NULLS \
             LAST, value DESC",
        );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["category", "value"],
        svec!["A", "100"],
        svec!["B", "300"],
        svec!["C", "500"],
        svec!["NULL", "700"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_distinct_with_aggregation() {
    let wrk = Workdir::new("sqlp_distinct_with_aggregation");
    wrk.create(
        "data.csv",
        vec![
            svec!["category", "subcategory", "value", "status", "score"],
            svec!["A", "x", "100", "active", "10"],
            svec!["A", "x", "100", "active", "20"],
            svec!["B", "y", "200", "active", "30"],
            svec!["B", "y", "200", "inactive", "30"],
            svec!["B", "z", "300", "active", "40"],
            svec!["C", "x", "400", "inactive", "50"],
            svec!["C", "y", "500", "active", "60"],
            svec!["", "x", "600", "active", "70"],
            svec!["", "y", "700", "inactive", "80"],
            svec!["A", "x", "100", "active", "10"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv")
        .args(["--rnull-values", "<empty string>"])
        .args(["--wnull-value", "NULL"])
        .arg(
            "SELECT DISTINCT category, COUNT(*) as cnt FROM data GROUP BY category ORDER BY \
             category NULLS LAST",
        );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["category", "cnt"],
        svec!["A", "3"],
        svec!["B", "3"],
        svec!["C", "2"],
        svec!["NULL", "2"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_distinct_on_complex_ordering() {
    let wrk = Workdir::new("sqlp_distinct_on_complex_ordering");
    wrk.create(
        "data.csv",
        vec![
            svec!["category", "subcategory", "value", "status", "score"],
            svec!["A", "x", "100", "active", "10"],
            svec!["A", "x", "100", "active", "20"],
            svec!["B", "y", "200", "active", "30"],
            svec!["B", "y", "200", "inactive", "30"],
            svec!["B", "z", "300", "active", "40"],
            svec!["C", "x", "400", "inactive", "50"],
            svec!["C", "y", "500", "active", "60"],
            svec!["", "x", "600", "active", "70"],
            svec!["", "y", "700", "inactive", "80"],
            svec!["A", "x", "100", "active", "10"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv")
        .args(["--rnull-values", "<empty string>"])
        .args(["--wnull-value", "NULL"])
        .arg(
            "SELECT DISTINCT ON (category) category, value, status FROM data ORDER BY category \
             NULLS LAST, value DESC, status ASC",
        );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["category", "value", "status"],
        svec!["A", "100", "active"],
        svec!["B", "300", "active"],
        svec!["C", "500", "active"],
        svec!["NULL", "700", "inactive"],
    ];
    assert_eq!(got, expected);
}

#[cfg(not(feature = "datapusher_plus"))]
#[test]
fn sqlp_datetime_schema_inference() {
    let wrk = Workdir::new("sqlp_datetime_schema_inference");

    // Create a CSV with datetime columns
    wrk.create(
        "datetimes.csv",
        vec![
            svec!["id", "name", "created_at", "updated_at", "amount"],
            svec![
                "1",
                "Alice",
                "2024-01-15 10:30:00",
                "2024-02-01 14:00:00",
                "100.50"
            ],
            svec![
                "2",
                "Bob",
                "2024-03-20 09:15:00",
                "2024-04-10 16:45:00",
                "200.75"
            ],
            svec![
                "3",
                "Charlie",
                "2024-05-05 08:00:00",
                "2024-06-15 12:30:00",
                "300.25"
            ],
        ],
    );

    // Step 1: Generate stats cache with --infer-dates so DateTime type is detected
    let mut cmd = wrk.command("stats");
    cmd.arg("datetimes.csv")
        .arg("--infer-dates")
        .args(["--dates-whitelist", "all"])
        .arg("--cardinality")
        .arg("--stats-jsonl")
        .args(["--cache-threshold", "1"]);

    // Verify stats detected DateTime columns
    let stats_output: String = wrk.stdout_on_success(&mut cmd);
    assert!(stats_output.contains("created_at,DateTime"));
    assert!(stats_output.contains("updated_at,DateTime"));

    // Step 2: Generate Polars schema from stats cache
    let mut cmd = wrk.command("schema");
    cmd.arg("--polars").arg("datetimes.csv");
    wrk.assert_success(&mut cmd);

    // Verify the pschema.json file was created and contains Datetime type
    assert!(wrk.path("datetimes.csv.pschema.json").exists());
    let schema_json = std::fs::read_to_string(wrk.path("datetimes.csv.pschema.json")).unwrap();
    assert!(
        schema_json.contains(r#""Datetime""#),
        "Schema should contain Datetime type, got: {schema_json}"
    );
    assert!(
        schema_json.contains(r#""Milliseconds""#),
        "Schema should contain Milliseconds time unit, got: {schema_json}"
    );

    // Step 3: Use sqlp with the cached schema to verify it parses datetimes correctly
    let mut cmd = wrk.command("sqlp");
    cmd.arg("datetimes.csv")
        .arg("SELECT id, name, created_at, updated_at FROM datetimes LIMIT 1")
        .arg("--cache-schema");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["id", "name", "created_at", "updated_at"],
        svec![
            "1",
            "Alice",
            "2024-01-15T10:30:00.000",
            "2024-02-01T14:00:00.000"
        ],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_datetime_pschema_override() {
    let wrk = Workdir::new("sqlp_datetime_pschema_override");

    // Create a CSV with datetime columns
    wrk.create(
        "events.csv",
        vec![
            svec!["id", "event_name", "event_time", "score"],
            svec!["1", "login", "2024-06-15 08:30:00", "95.5"],
            svec!["2", "logout", "2024-06-15 17:00:00", "88.0"],
        ],
    );

    // Manually create a pschema.json with Datetime type
    wrk.create_from_string(
        "events.csv.pschema.json",
        r#"{
  "fields": {
    "id": "UInt8",
    "event_name": "String",
    "event_time": {
      "Datetime": [
        "Milliseconds",
        null
      ]
    },
    "score": "Float32"
  },
  "metadata": null
}"#,
    );

    // sqlp should use the manually provided schema and parse datetimes
    let mut cmd = wrk.command("sqlp");
    cmd.arg("events.csv")
        .arg("SELECT id, event_name, event_time, score FROM events")
        .arg("--cache-schema");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["id", "event_name", "event_time", "score"],
        svec!["1", "login", "2024-06-15T08:30:00.000", "95.5"],
        svec!["2", "logout", "2024-06-15T17:00:00.000", "88.0"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_alias_no_substring_collision() {
    // Regression: `_t_1` must not match the prefix of `_t_10`. Before the
    // word-boundary regex fix, the naive `String::replace` would rewrite
    // `_t_10` into `"d1"0`, producing a SQL parse error.
    let wrk = Workdir::new("sqlp_alias_no_substring_collision");

    // Create 10 input files so we have aliases _t_1 .. _t_10.
    for i in 1..=10 {
        wrk.create(
            &format!("d{i}.csv"),
            vec![vec!["v".to_string()], vec![format!("row_{i}")]],
        );
    }

    let mut cmd = wrk.command("sqlp");
    for i in 1..=10 {
        cmd.arg(format!("d{i}.csv"));
    }
    cmd.arg("select v from _t_10");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["v"], svec!["row_10"]];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_alias_preserves_literal_with_alias_substring() {
    // Regression: a string literal containing an alias-shaped token (e.g.
    // `_t_10_note`) must survive the rewrite untouched, because `\d+` is
    // greedy and the next char (`_`) does not form a word boundary with `0`.
    // (Alias text inside literals delimited only by quotes is *not* protected
    // — that is a documented limitation of the regex-based approach.)
    let wrk = Workdir::new("sqlp_alias_preserves_literal_with_alias_substring");
    wrk.create("d1.csv", vec![svec!["v"], svec!["one"]]);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("d1.csv")
        .arg("select '_t_10_note' as k, v from _t_1");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["k", "v"], svec!["_t_10_note", "one"]];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_invalid_format_errors() {
    // Regression: an invalid --format value should fail loudly instead of
    // silently falling back to CSV.
    let wrk = Workdir::new("sqlp_invalid_format_errors");
    wrk.create("d.csv", vec![svec!["v"], svec!["1"]]);

    let mut cmd = wrk.command("sqlp");
    cmd.args(["d.csv", "select * from d", "--format", "jsonn"]);

    wrk.assert_err(&mut cmd);
}

// ---------------------------------------------------------------------------
// Polars SQL surface added between py-1.44.0 and rev 9d5804d (the bump in
// 50c2cf18f). One test per upstream behavior change; the upstream PR is cited
// so the next bump can diff against it.
// ---------------------------------------------------------------------------

/// Fixture shared by the GROUP BY / aggregate tests below.
fn grouping_fixture(wrk: &Workdir) {
    wrk.create(
        "groups.csv",
        vec![
            svec!["category", "class", "value"],
            svec!["a", "x", "1"],
            svec!["a", "x", "2"],
            svec!["a", "y", "3"],
            svec!["b", "x", "4"],
            svec!["b", "y", "5"],
            svec!["b", "y", "6"],
        ],
    );
}

#[test]
fn sqlp_grouping_sets() {
    // pola-rs/polars#29278: GROUP BY GROUPING SETS. The subtotal rows carry a
    // NULL in the columns they do not group by, so --wnull-value makes the
    // difference between "subtotal" and "a group whose key is empty" visible.
    let wrk = Workdir::new("sqlp_grouping_sets");
    grouping_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("groups.csv")
        .arg(
            "SELECT category, class, SUM(value) AS total, COUNT(*) AS n FROM groups GROUP BY \
             GROUPING SETS ((category, class), (category), (class), ()) ORDER BY category NULLS \
             LAST, class NULLS LAST",
        )
        .args(["--wnull-value", "NULL"]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["category", "class", "total", "n"],
        svec!["a", "x", "3", "2"],
        svec!["a", "y", "3", "1"],
        svec!["a", "NULL", "6", "3"],
        svec!["b", "x", "4", "1"],
        svec!["b", "y", "11", "2"],
        svec!["b", "NULL", "15", "3"],
        svec!["NULL", "x", "7", "3"],
        svec!["NULL", "y", "14", "3"],
        svec!["NULL", "NULL", "21", "6"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_group_by_rollup() {
    // pola-rs/polars#29278: ROLLUP(a, b) == GROUPING SETS ((a,b), (a), ()),
    // i.e. it does NOT include the (class) subtotal that CUBE adds below.
    let wrk = Workdir::new("sqlp_group_by_rollup");
    grouping_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("groups.csv")
        .arg(
            "SELECT category, class, SUM(value) AS total FROM groups GROUP BY ROLLUP(category, \
             class) ORDER BY category NULLS LAST, class NULLS LAST",
        )
        .args(["--wnull-value", "NULL"]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["category", "class", "total"],
        svec!["a", "x", "3"],
        svec!["a", "y", "3"],
        svec!["a", "NULL", "6"],
        svec!["b", "x", "4"],
        svec!["b", "y", "11"],
        svec!["b", "NULL", "15"],
        svec!["NULL", "NULL", "21"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_group_by_cube() {
    // pola-rs/polars#29278: CUBE(a, b) adds the (class) subtotals that ROLLUP
    // omits -- the two NULL-category rows below are the whole point.
    let wrk = Workdir::new("sqlp_group_by_cube");
    grouping_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("groups.csv")
        .arg(
            "SELECT category, class, SUM(value) AS total FROM groups GROUP BY CUBE(category, \
             class) ORDER BY category NULLS LAST, class NULLS LAST",
        )
        .args(["--wnull-value", "NULL"]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["category", "class", "total"],
        svec!["a", "x", "3"],
        svec!["a", "y", "3"],
        svec!["a", "NULL", "6"],
        svec!["b", "x", "4"],
        svec!["b", "y", "11"],
        svec!["b", "NULL", "15"],
        svec!["NULL", "x", "7"],
        svec!["NULL", "y", "14"],
        svec!["NULL", "NULL", "21"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_grouping_function() {
    // pola-rs/polars#29278: GROUPING(col) is 1 when col is rolled up in that
    // row, else 0; with several arguments the bits are packed MSB-first, so
    // GROUPING(category, class) == 3 on the grand total but 1 when only class
    // is rolled up.
    let wrk = Workdir::new("sqlp_grouping_function");
    grouping_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("groups.csv")
        .arg(
            "SELECT category, class, SUM(value) AS total, GROUPING(category) AS gc, \
             GROUPING(class) AS gk, GROUPING(category, class) AS gb FROM groups GROUP BY \
             ROLLUP(category, class) ORDER BY category NULLS LAST, class NULLS LAST",
        )
        .args(["--wnull-value", "NULL"]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["category", "class", "total", "gc", "gk", "gb"],
        svec!["a", "x", "3", "0", "0", "0"],
        svec!["a", "y", "3", "0", "0", "0"],
        svec!["a", "NULL", "6", "0", "1", "1"],
        svec!["b", "x", "4", "0", "0", "0"],
        svec!["b", "y", "11", "0", "0", "0"],
        svec!["b", "NULL", "15", "0", "1", "1"],
        svec!["NULL", "NULL", "21", "1", "1", "3"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_grouping_function_select_alias() {
    // pola-rs/polars#29278: a SELECT alias over an expression is accepted both
    // as the ROLLUP key and as the GROUPING() argument.
    let wrk = Workdir::new("sqlp_grouping_function_select_alias");
    grouping_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("groups.csv")
        .arg(
            "SELECT UPPER(category) AS cat, SUM(value) AS total, GROUPING(cat) AS g FROM groups \
             GROUP BY ROLLUP(cat) ORDER BY cat NULLS LAST",
        )
        .args(["--wnull-value", "NULL"]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["cat", "total", "g"],
        svec!["A", "6", "0"],
        svec!["B", "15", "0"],
        svec!["NULL", "21", "1"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_date_integer_arithmetic() {
    // pola-rs/polars#29156: a Date +/- an integer shifts by whole days, with the
    // integer on either side and from either a literal or a column. The fixture
    // straddles a leap day (2020-02-28 + 2 == 2020-03-01) and the same date in a
    // non-leap year (2021-02-28 + 2 == 2021-03-02).
    let wrk = Workdir::new("sqlp_date_integer_arithmetic");
    wrk.create(
        "dates.csv",
        vec![
            svec!["dt", "n"],
            svec!["2020-01-01", "5"],
            svec!["2020-02-28", "2"],
            svec!["2021-02-28", "2"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("dates.csv")
        .arg(
            "SELECT dt, n, dt + 5 AS plus_lit, 5 + dt AS lit_plus, dt - 5 AS minus_lit, dt + n AS \
             plus_col, dt - n AS minus_col FROM dates",
        )
        .arg("--try-parsedates");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec![
            "dt",
            "n",
            "plus_lit",
            "lit_plus",
            "minus_lit",
            "plus_col",
            "minus_col"
        ],
        svec![
            "2020-01-01",
            "5",
            "2020-01-06",
            "2020-01-06",
            "2019-12-27",
            "2020-01-06",
            "2019-12-27"
        ],
        svec![
            "2020-02-28",
            "2",
            "2020-03-04",
            "2020-03-04",
            "2020-02-23",
            "2020-03-01",
            "2020-02-26"
        ],
        svec![
            "2021-02-28",
            "2",
            "2021-03-05",
            "2021-03-05",
            "2021-02-23",
            "2021-03-02",
            "2021-02-26"
        ],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_typed_temporal_literals() {
    // pola-rs/polars#29007: `DATE '...'` / `TIMESTAMP '...'` are parsed as typed
    // literals rather than a string that later gets cast, so they compare
    // directly against a Date column.
    let wrk = Workdir::new("sqlp_typed_temporal_literals");
    wrk.create(
        "dates.csv",
        vec![
            svec!["dt"],
            svec!["2020-01-01"],
            svec!["2020-02-28"],
            svec!["2021-02-28"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("dates.csv")
        .arg("SELECT dt FROM dates WHERE dt > DATE '2020-01-15' ORDER BY dt")
        .arg("--try-parsedates");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![svec!["dt"], svec!["2020-02-28"], svec!["2021-02-28"]]
    );

    let mut between_cmd = wrk.command("sqlp");
    between_cmd
        .arg("dates.csv")
        .arg(
            "SELECT dt FROM dates WHERE dt BETWEEN DATE '2020-01-01' AND DATE '2020-06-01' ORDER \
             BY dt",
        )
        .arg("--try-parsedates");
    let got_between: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut between_cmd);
    assert_eq!(
        got_between,
        vec![svec!["dt"], svec!["2020-01-01"], svec!["2020-02-28"]]
    );

    // As projected values: DATE keeps day resolution, TIMESTAMP is a Datetime.
    let mut literal_cmd = wrk.command("sqlp");
    literal_cmd.arg("dates.csv").arg(
        "SELECT DATE '2020-02-29' AS d, TIMESTAMP '2020-01-01 08:00:00' AS ts FROM dates LIMIT 1",
    );
    let got_literal: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut literal_cmd);
    assert_eq!(
        got_literal,
        vec![
            svec!["d", "ts"],
            svec!["2020-02-29", "2020-01-01T08:00:00.000000"]
        ]
    );
}

#[test]
fn sqlp_cast_string_to_temporal() {
    // pola-rs/polars#28062 removed the string->temporal *cast*, and #28986 then
    // made `CAST(<string> AS DATE/TIME/TIMESTAMP)` in SQL *parse* the string
    // instead. So the SQL spelling keeps working even though the underlying
    // cast is gone -- this test pins that, for a column operand, the `::` form,
    // and a bare string literal.
    let wrk = Workdir::new("sqlp_cast_string_to_temporal");
    wrk.create(
        "strs.csv",
        vec![
            svec!["d", "ts", "t"],
            svec!["2000-02-01", "2000-02-01 12:30:00", "12:30:00"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("strs.csv").arg(
        "SELECT CAST(d AS DATE) AS d1, CAST(ts AS TIMESTAMP) AS ts1, CAST(ts AS DATETIME) AS ts2, \
         CAST(t AS TIME) AS t1 FROM strs",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["d1", "ts1", "ts2", "t1"],
            svec![
                "2000-02-01",
                "2000-02-01T12:30:00.000000",
                "2000-02-01T12:30:00.000000",
                "12:30:00.000000000"
            ]
        ]
    );

    let mut colon_cmd = wrk.command("sqlp");
    colon_cmd
        .arg("strs.csv")
        .arg("SELECT d::date AS d1, ts::timestamp AS ts1, t::time AS t1 FROM strs");
    let got_colon: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut colon_cmd);
    assert_eq!(
        got_colon,
        vec![
            svec!["d1", "ts1", "t1"],
            svec![
                "2000-02-01",
                "2000-02-01T12:30:00.000000",
                "12:30:00.000000000"
            ]
        ]
    );

    let mut literal_cmd = wrk.command("sqlp");
    literal_cmd
        .arg("strs.csv")
        .arg("SELECT CAST('2000-02-01' AS DATE) AS d1, CAST('12:30:00' AS TIME) AS t1 FROM strs");
    let got_literal: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut literal_cmd);
    assert_eq!(
        got_literal,
        vec![svec!["d1", "t1"], svec!["2000-02-01", "12:30:00.000000000"]]
    );
}

#[test]
fn sqlp_cast_strict_vs_try_temporal() {
    // pola-rs/polars#28986: CAST is strict and TRY_CAST is not. On a column
    // holding one unparseable value, CAST fails the whole query while TRY_CAST
    // nulls just that row. `sqlp_try_cast` covers only the TRY_CAST half.
    let wrk = Workdir::new("sqlp_cast_strict_vs_try_temporal");
    // The `id` column is load-bearing: a projection of the nulled column ALONE
    // writes the failed row as an empty line, which the CSV reader then drops,
    // so the TRY_CAST assertion below could not tell a nulled row from a
    // missing one.
    wrk.create(
        "badstrs.csv",
        vec![
            svec!["id", "s"],
            svec!["1", "2000-02-01"],
            svec!["2", "not-a-date"],
        ],
    );

    let mut strict_cmd = wrk.command("sqlp");
    strict_cmd
        .arg("badstrs.csv")
        .arg("SELECT id, CAST(s AS DATE) AS d FROM badstrs ORDER BY id");
    let stderr = wrk.stderr_on_error(&mut strict_cmd);
    assert!(
        stderr.contains("conversion from `str` to `date` failed"),
        "unexpected stderr: {stderr}"
    );
    assert!(
        stderr.contains("not-a-date"),
        "error should name the offending value: {stderr}"
    );

    let mut try_cmd = wrk.command("sqlp");
    try_cmd
        .arg("badstrs.csv")
        .arg("SELECT id, TRY_CAST(s AS DATE) AS d FROM badstrs ORDER BY id");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut try_cmd);
    assert_eq!(
        got,
        vec![svec!["id", "d"], svec!["1", "2000-02-01"], svec!["2", ""]]
    );
}

#[test]
fn sqlp_approx_quantile() {
    // pola-rs/polars#29288 added APPROX_QUANTILE to the SQL frontend. It is
    // cfg-gated on polars' `approx_quantile` feature, which qsv enables
    // explicitly in Cargo.toml -- upstream ships it only inside the
    // docs-selection/full umbrellas, so without that line sqlp rejects the
    // function outright.
    //
    // Signatures: (col, q), (col, q, allowed_rank_error), (col, q, error, method).
    // The sketch is deterministic for a given input, so these are exact
    // expectations, not a tolerance band (verified byte-identical over 20 runs).
    let wrk = Workdir::new("sqlp_approx_quantile");
    grouping_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("groups.csv").arg(
        "SELECT APPROX_QUANTILE(value, 0.5) AS a2, APPROX_QUANTILE(value, 0.5, 0.01) AS a3, \
         APPROX_QUANTILE(value, 0.5, 0.01, 'kll') AS a4, APPROX_QUANTILE(value, 0.25) AS q25, \
         APPROX_QUANTILE(value, 0.75) AS q75 FROM groups",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["a2", "a3", "a4", "q25", "q75"],
            svec!["4", "4", "4", "2", "5"]
        ]
    );

    // It is a real aggregate, so it works per group.
    let mut grouped_cmd = wrk.command("sqlp");
    grouped_cmd.arg("groups.csv").arg(
        "SELECT category, APPROX_QUANTILE(value, 0.5) AS aq FROM groups GROUP BY category ORDER \
         BY category",
    );
    let got_grouped: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut grouped_cmd);
    assert_eq!(
        got_grouped,
        vec![svec!["category", "aq"], svec!["a", "2"], svec!["b", "5"]]
    );

    // Outside 2-4 arguments it is a syntax error, not a silent fallback.
    let mut arity_cmd = wrk.command("sqlp");
    arity_cmd
        .arg("groups.csv")
        .arg("SELECT APPROX_QUANTILE(value) AS aq FROM groups");
    let stderr = wrk.stderr_on_error(&mut arity_cmd);
    assert!(
        stderr.contains("APPROX_QUANTILE expects 2-4 arguments (found 1)"),
        "unexpected stderr: {stderr}"
    );
}

#[test]
fn sqlp_rows_preceding_window_frame() {
    // `ROWS <n> PRECEDING` window frames compile to rolling aggregates, which
    // polars-sql cfg-gates on polars' `rolling_window` feature. Without it,
    // sqlp fails at plan time ("... require the 'rolling_window' feature").
    let wrk = Workdir::new("sqlp_rows_preceding_window_frame");
    wrk.create(
        "t.csv",
        vec![
            svec!["id", "v"],
            svec!["1", "10"],
            svec!["2", "20"],
            svec!["3", "30"],
            svec!["4", "40"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg(
        "SELECT id, AVG(v) OVER (ORDER BY id ROWS BETWEEN 1 PRECEDING AND CURRENT ROW) AS ma, \
         SUM(v) OVER (ORDER BY id ROWS BETWEEN 2 PRECEDING AND CURRENT ROW) AS ms FROM t ORDER BY \
         id",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["id", "ma", "ms"],
            svec!["1", "10.0", "10"],
            svec!["2", "15.0", "30"],
            svec!["3", "25.0", "60"],
            svec!["4", "35.0", "90"],
        ]
    );
}

#[test]
fn sqlp_bit_count() {
    // BIT_COUNT is cfg-gated in polars-sql on polars' `bitwise` feature;
    // without it sqlp rejects it as "unsupported function 'bit_count'".
    let wrk = Workdir::new("sqlp_bit_count");
    wrk.create(
        "t.csv",
        vec![
            svec!["v"],
            svec!["0"],
            svec!["7"],
            svec!["10"],
            svec!["255"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg("SELECT v, BIT_COUNT(v) AS bc FROM t");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["v", "bc"],
            svec!["0", "0"],
            svec!["7", "3"],
            svec!["10", "2"],
            svec!["255", "8"],
        ]
    );
}

/// Fixture for the window-function tests: two groups, correlated a/b pairs.
fn window_fixture(wrk: &Workdir) {
    wrk.create(
        "win.csv",
        vec![
            svec!["i", "g", "a", "b"],
            svec!["0", "a", "1", "1"],
            svec!["1", "a", "2", "3"],
            svec!["2", "a", "3", "2"],
            svec!["3", "b", "4", "10"],
            svec!["4", "b", "5", "20"],
        ],
    );
}

#[test]
fn sqlp_over_multi_arg_aggregates() {
    // pola-rs/polars#29160: OVER now applies to aggregates that take more than
    // one argument. Before the fix the window was dropped and these collapsed to
    // a whole-frame aggregate. The existing OVER tests only cover the
    // single-argument ranking functions (ROW_NUMBER/RANK/DENSE_RANK), so the
    // per-partition values below are the regression signal.
    let wrk = Workdir::new("sqlp_over_multi_arg_aggregates");
    window_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("win.csv")
        .arg(
            "SELECT i, g, CORR(a,b) OVER (PARTITION BY g) AS corr, COVAR_POP(a,b) OVER (PARTITION \
             BY g) AS cvp, COVAR_SAMP(a,b) OVER (PARTITION BY g) AS cvs, QUANTILE_CONT(a,0.5) \
             OVER (PARTITION BY g) AS qc, QUANTILE_DISC(a,0.5) OVER (PARTITION BY g) AS qd, \
             STRING_AGG(g,'-') OVER (PARTITION BY g) AS sa FROM win ORDER BY i",
        )
        .args(["--float-precision", "6"]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["i", "g", "corr", "cvp", "cvs", "qc", "qd", "sa"],
        svec![
            "0", "a", "0.500000", "0.333333", "0.500000", "2.000000", "2.000000", "a-a-a"
        ],
        svec![
            "1", "a", "0.500000", "0.333333", "0.500000", "2.000000", "2.000000", "a-a-a"
        ],
        svec![
            "2", "a", "0.500000", "0.333333", "0.500000", "2.000000", "2.000000", "a-a-a"
        ],
        svec![
            "3", "b", "1.000000", "2.500000", "5.000000", "4.500000", "4.000000", "b-b"
        ],
        svec![
            "4", "b", "1.000000", "2.500000", "5.000000", "4.500000", "4.000000", "b-b"
        ],
    ];
    assert_eq!(got, expected);
}

/// Fixture for the window NULLS ordering tests: nulls in both groups.
fn window_nulls_fixture(wrk: &Workdir) {
    wrk.create(
        "wnulls.csv",
        vec![
            svec!["grp", "a"],
            svec!["x", "20.0"],
            svec!["x", ""],
            svec!["x", "10.0"],
            svec!["y", ""],
            svec!["y", "40.0"],
            svec!["y", "30.0"],
        ],
    );
}

#[test]
fn sqlp_window_order_by_nulls_last() {
    // pola-rs/polars#29159: NULLS FIRST/LAST inside a *window's* ORDER BY is now
    // respected. The existing NULLS FIRST/LAST tests in this file all sit on the
    // top-level ORDER BY, which took a different code path.
    let wrk = Workdir::new("sqlp_window_order_by_nulls_last");
    window_nulls_fixture(&wrk);

    // `grp` is deliberately NOT projected. The two null-`a` rows are peers in
    // this window, so which one gets rn 5 vs rn 6 is unspecified -- but `a`,
    // `rn`, `cnt` and `total` are identical either way, so the assertion is a
    // total order on what it actually asserts. (Multi-key window ORDER BY is
    // covered by sqlp_window_order_by_multiple_keys.)
    //
    // Peers share a running aggregate (SQL's default RANGE frame), so both null
    // rows get cnt 6. Before pola-rs/polars#29736 (py-2.0.0) polars counted peers
    // row by row and gave them 5 and 6.
    let mut cmd = wrk.command("sqlp");
    cmd.arg("wnulls.csv").arg(
        "SELECT a, ROW_NUMBER() OVER (ORDER BY a NULLS LAST) AS rn, COUNT(*) OVER (ORDER BY a \
         NULLS LAST) AS cnt, SUM(a) OVER (ORDER BY a NULLS LAST) AS total FROM wnulls ORDER BY rn",
    );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["a", "rn", "cnt", "total"],
        svec!["10.0", "1", "1", "10.0"],
        svec!["20.0", "2", "2", "30.0"],
        svec!["30.0", "3", "3", "60.0"],
        svec!["40.0", "4", "4", "100.0"],
        svec!["", "5", "6", "100.0"],
        svec!["", "6", "6", "100.0"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_window_order_by_nulls_first() {
    // pola-rs/polars#29159, the mirror of sqlp_window_order_by_nulls_last: the
    // two nulls must lead, and DESC must not silently flip the null placement.
    let wrk = Workdir::new("sqlp_window_order_by_nulls_first");
    window_nulls_fixture(&wrk);

    // As in sqlp_window_order_by_nulls_last, `grp` is left out: the two null
    // rows are peers, so only `a` and `rn` are determinate.
    let mut cmd = wrk.command("sqlp");
    cmd.arg("wnulls.csv")
        .arg("SELECT a, ROW_NUMBER() OVER (ORDER BY a NULLS FIRST) AS rn FROM wnulls ORDER BY rn");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["a", "rn"],
            svec!["", "1"],
            svec!["", "2"],
            svec!["10.0", "3"],
            svec!["20.0", "4"],
            svec!["30.0", "5"],
            svec!["40.0", "6"],
        ]
    );

    let mut desc_cmd = wrk.command("sqlp");
    desc_cmd.arg("wnulls.csv").arg(
        "SELECT a, ROW_NUMBER() OVER (ORDER BY a DESC NULLS FIRST) AS rn FROM wnulls ORDER BY rn",
    );
    let got_desc: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut desc_cmd);
    assert_eq!(
        got_desc,
        vec![
            svec!["a", "rn"],
            svec!["", "1"],
            svec!["", "2"],
            svec!["40.0", "3"],
            svec!["30.0", "4"],
            svec!["20.0", "5"],
            svec!["10.0", "6"],
        ]
    );
}

#[test]
fn sqlp_window_partition_by_order_by_nulls() {
    // pola-rs/polars#29159 combined with PARTITION BY: the null sorts last
    // *within* each partition, so both groups restart at rn 1.
    //
    // Unlike the two tests above this one CAN project `grp` and assert an exact
    // order: each partition holds exactly one null, so there are no peers and
    // every row's rn is determined.
    let wrk = Workdir::new("sqlp_window_partition_by_order_by_nulls");
    window_nulls_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("wnulls.csv").arg(
        "SELECT grp, a, ROW_NUMBER() OVER (PARTITION BY grp ORDER BY a NULLS LAST) AS rn FROM \
         wnulls ORDER BY grp, rn",
    );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["grp", "a", "rn"],
            svec!["x", "10.0", "1"],
            svec!["x", "20.0", "2"],
            svec!["x", "", "3"],
            svec!["y", "30.0", "1"],
            svec!["y", "40.0", "2"],
            svec!["y", "", "3"],
        ]
    );
}

#[test]
fn sqlp_over_aggregate_with_having() {
    // pola-rs/polars#29006: an OVER window wrapping an aggregate coexists with
    // HAVING -- the window sees the post-aggregation groups.
    let wrk = Workdir::new("sqlp_over_aggregate_with_having");
    window_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("win.csv").arg(
        "SELECT g, SUM(a) AS s, MAX(SUM(a)) OVER () AS mx FROM win GROUP BY g HAVING SUM(a) > 3 \
         ORDER BY g",
    );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["g", "s", "mx"],
            svec!["a", "6", "9"],
            svec!["b", "9", "9"],
        ]
    );
}

/// Fixture for the parenthesized-JOIN tests: overlapping a/b so that a
/// two-column constraint selects exactly one row.
fn paren_join_fixture(wrk: &Workdir) {
    wrk.create(
        "df1.csv",
        vec![
            svec!["a", "b"],
            svec!["1", "2"],
            svec!["2", "3"],
            svec!["3", "4"],
        ],
    );
    wrk.create(
        "df2.csv",
        vec![
            svec!["a", "b"],
            svec!["2", "3"],
            svec!["3", "9"],
            svec!["9", "9"],
        ],
    );
}

#[test]
fn sqlp_join_parenthesized_constraint() {
    // pola-rs/polars#28967: `ON (<constraint>)` wrapped in parens is accepted.
    // ORDER BY a1 is on a unique left key -- sqlp has no --maintain-order, so a
    // join test without a total order is not repeatable.
    let wrk = Workdir::new("sqlp_join_parenthesized_constraint");
    paren_join_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.args(["df1.csv", "df2.csv"]).arg(
        "SELECT df1.a AS a1, df1.b AS b1, df2.a AS a2, df2.b AS b2 FROM df1 JOIN df2 ON (df1.a = \
         df2.a AND df1.b = df2.b) ORDER BY a1",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![svec!["a1", "b1", "a2", "b2"], svec!["2", "3", "2", "3"],]
    );

    // LEFT JOIN keeps the non-matching left rows with nulls on the right.
    let mut left_cmd = wrk.command("sqlp");
    left_cmd.args(["df1.csv", "df2.csv"]).arg(
        "SELECT df1.a AS a1, df1.b AS b1, df2.a AS a2, df2.b AS b2 FROM df1 LEFT JOIN df2 ON \
         (df1.a = df2.a AND df1.b = df2.b) ORDER BY a1",
    );
    let got_left: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut left_cmd);
    assert_eq!(
        got_left,
        vec![
            svec!["a1", "b1", "a2", "b2"],
            svec!["1", "2", "", ""],
            svec!["2", "3", "2", "3"],
            svec!["3", "4", "", ""],
        ]
    );

    // A parenthesized non-predicate is rejected rather than treated as a cross
    // join filter.
    let mut bad_cmd = wrk.command("sqlp");
    bad_cmd
        .args(["df1.csv", "df2.csv"])
        .arg("SELECT * FROM df1 JOIN df2 ON (df1.a)");
    let stderr = wrk.stderr_on_error(&mut bad_cmd);
    assert!(
        stderr.contains("predicates must resolve to boolean"),
        "unexpected stderr: {stderr}"
    );
}

#[test]
fn sqlp_join_parenthesized_relation_alias() {
    // pola-rs/polars#29158: bare parens around a join do NOT introduce a new
    // scope, so aliases declared inside them stay visible to the outer SELECT.
    // Asserted by equivalence with the unparenthesized spelling.
    let wrk = Workdir::new("sqlp_join_parenthesized_relation_alias");
    paren_join_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.args(["df1.csv", "df2.csv"]).arg(
        "SELECT lhs.a, rhs.b FROM (df1 AS lhs INNER JOIN df2 AS rhs ON lhs.b = rhs.b) ORDER BY \
         lhs.a",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["a", "b"], svec!["2", "3"]];
    assert_eq!(got, expected);

    let mut plain_cmd = wrk.command("sqlp");
    plain_cmd.args(["df1.csv", "df2.csv"]).arg(
        "SELECT lhs.a, rhs.b FROM df1 AS lhs INNER JOIN df2 AS rhs ON lhs.b = rhs.b ORDER BY lhs.a",
    );
    let got_plain: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut plain_cmd);
    assert_eq!(got_plain, expected);
}

#[test]
fn sqlp_join_literal_comparison() {
    // pola-rs/polars#28701: a constant comparison in an ON clause belongs to the
    // input it names, not to a post-join filter. The LEFT JOIN case is what
    // distinguishes the two: `bob`/`charlie` fail `role = 'admin'`, so they must
    // still appear with a null dept. A post-join filter would drop them.
    let wrk = Workdir::new("sqlp_join_literal_comparison");
    wrk.create(
        "people.csv",
        vec![
            svec!["name", "role"],
            svec!["alice", "admin"],
            svec!["bob", "user"],
            svec!["adam", "admin"],
            svec!["charlie", "user"],
        ],
    );
    wrk.create(
        "depts.csv",
        vec![
            svec!["name", "dept"],
            svec!["alice", "IT"],
            svec!["bob", "HR"],
            svec!["charlie", "IT"],
            svec!["adam", "SEC"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.args(["people.csv", "depts.csv"]).arg(
        "SELECT people.name, people.role, depts.dept FROM people INNER JOIN depts ON people.name \
         = depts.name AND people.role = 'admin' ORDER BY people.name",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["name", "role", "dept"],
            svec!["adam", "admin", "SEC"],
            svec!["alice", "admin", "IT"],
        ]
    );

    let mut left_cmd = wrk.command("sqlp");
    left_cmd.args(["people.csv", "depts.csv"]).arg(
        "SELECT people.name, people.role, depts.dept FROM people LEFT JOIN depts ON people.name = \
         depts.name AND people.role = 'admin' ORDER BY people.name",
    );
    let got_left: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut left_cmd);
    assert_eq!(
        got_left,
        vec![
            svec!["name", "role", "dept"],
            svec!["adam", "admin", "SEC"],
            svec!["alice", "admin", "IT"],
            svec!["bob", "user", ""],
            svec!["charlie", "user", ""],
        ]
    );
}

#[test]
fn sqlp_join_non_equi_decimal() {
    // pola-rs/polars#29156 also taught the non-equi join path to compare
    // Decimals. Reachable because qsv enables both `dtype-decimal` and `iejoin`.
    //
    // The values carry fractional parts ON PURPOSE: 1.05 < 1.10 is true in
    // Decimal but false under any integer truncation, so the (1, 10) pair below
    // is what proves the comparison really happens at decimal precision rather
    // than the test passing on whole numbers that compare the same either way.
    let wrk = Workdir::new("sqlp_join_non_equi_decimal");
    wrk.create(
        "dec1.csv",
        vec![
            svec!["id", "v"],
            svec!["1", "1.05"],
            svec!["2", "2.50"],
            svec!["3", "10.10"],
        ],
    );
    wrk.create(
        "dec2.csv",
        vec![
            svec!["id", "w"],
            svec!["10", "1.10"],
            svec!["11", "2.50"],
            svec!["12", "9.99"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.args(["dec1.csv", "dec2.csv"]).arg(
        "SELECT dec1.id AS l, dec1.v, dec2.id AS r, dec2.w FROM dec1 JOIN dec2 ON CAST(dec1.v AS \
         DECIMAL(10,2)) < CAST(dec2.w AS DECIMAL(10,2)) ORDER BY l, r",
    );

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["l", "v", "r", "w"],
            svec!["1", "1.05", "10", "1.1"],
            svec!["1", "1.05", "11", "2.5"],
            svec!["1", "1.05", "12", "9.99"],
            svec!["2", "2.5", "12", "9.99"],
        ]
    );

    // >= pins exact boundary equality: 2.50 vs 2.50 matches, and 10.10 exceeds
    // every right-hand value.
    let mut ge_cmd = wrk.command("sqlp");
    ge_cmd.args(["dec1.csv", "dec2.csv"]).arg(
        "SELECT dec1.id AS l, dec2.id AS r FROM dec1 JOIN dec2 ON CAST(dec1.v AS DECIMAL(10,2)) \
         >= CAST(dec2.w AS DECIMAL(10,2)) ORDER BY l, r",
    );
    let got_ge: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut ge_cmd);
    assert_eq!(
        got_ge,
        vec![
            svec!["l", "r"],
            svec!["2", "10"],
            svec!["2", "11"],
            svec!["3", "10"],
            svec!["3", "11"],
            svec!["3", "12"],
        ]
    );
}

/// Fixture for the subquery / scope tests. `t2` deliberately names its columns
/// `b, a` so an unqualified reference would be ambiguous across the two.
fn subquery_fixture(wrk: &Workdir) {
    wrk.create(
        "t1.csv",
        vec![
            svec!["a", "b"],
            svec!["1", "10"],
            svec!["2", "20"],
            svec!["3", "30"],
        ],
    );
    wrk.create(
        "t2.csv",
        vec![svec!["b", "a"], svec!["1", "100"], svec!["2", "200"]],
    );
}

#[test]
fn sqlp_exists_subquery() {
    // pola-rs/polars#29006: EXISTS / NOT EXISTS correlated on the outer relation.
    // Nothing in this file covered EXISTS before -- only derived-table subqueries.
    let wrk = Workdir::new("sqlp_exists_subquery");
    subquery_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.args(["t1.csv", "t2.csv"])
        .arg("SELECT a, b FROM t1 WHERE EXISTS (SELECT 1 FROM t2 WHERE t2.b = t1.a) ORDER BY a");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![svec!["a", "b"], svec!["1", "10"], svec!["2", "20"]]
    );

    let mut not_cmd = wrk.command("sqlp");
    not_cmd.args(["t1.csv", "t2.csv"]).arg(
        "SELECT a, b FROM t1 WHERE NOT EXISTS (SELECT 1 FROM t2 WHERE t2.b = t1.a) ORDER BY a",
    );
    let got_not: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut not_cmd);
    assert_eq!(got_not, vec![svec!["a", "b"], svec!["3", "30"]]);
}

#[test]
fn sqlp_correlated_scalar_subquery() {
    // pola-rs/polars#28939: a scalar subquery's aggregate binds to the
    // subquery's OWN relation. `SUM(x.a)` therefore sums t2's `a`, and a row
    // with no match yields null rather than 0.
    let wrk = Workdir::new("sqlp_correlated_scalar_subquery");
    subquery_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.args(["t1.csv", "t2.csv"])
        .arg("SELECT a, (SELECT SUM(x.a) FROM t2 x WHERE x.b = t1.a) AS s FROM t1 ORDER BY a");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["a", "s"],
            svec!["1", "100"],
            svec!["2", "200"],
            svec!["3", ""],
        ]
    );

    // Aggregating a column of the OUTER relation inside the subquery is now an
    // error instead of silently resolving.
    let mut bad_cmd = wrk.command("sqlp");
    bad_cmd
        .args(["t1.csv", "t2.csv"])
        .arg("SELECT a, (SELECT SUM(t1.b) FROM t2 x WHERE x.b = t1.a) AS s FROM t1");
    let stderr = wrk.stderr_on_error(&mut bad_cmd);
    assert!(
        stderr.contains("no table or struct column named 't1' found"),
        "unexpected stderr: {stderr}"
    );
}

#[test]
fn sqlp_scope_strictness() {
    // pola-rs/polars#28937: SQL scope rules now follow Postgres. Once a relation
    // is aliased, its original name is out of scope -- but an unqualified
    // ORDER BY key still resolves, and an outer alias is still visible to a
    // correlated subquery.
    let wrk = Workdir::new("sqlp_scope_strictness");
    subquery_fixture(&wrk);

    // The alias hides the table name.
    let mut bad_cmd = wrk.command("sqlp");
    bad_cmd.arg("t1.csv").arg("SELECT t1.a FROM t1 AS f");
    let stderr = wrk.stderr_on_error(&mut bad_cmd);
    assert!(
        stderr.contains("no table or struct column named 't1' found"),
        "unexpected stderr: {stderr}"
    );

    let ok_queries = [
        // qualified by the alias, ordered by the bare column name
        "SELECT f.a FROM t1 AS f ORDER BY a",
        // unaliased, so the table name is still in scope
        "SELECT t1.a FROM t1 ORDER BY a",
        // the outer alias `o` is visible inside the correlated IN subquery
        "SELECT a FROM t1 o WHERE b IN (SELECT x.b FROM t1 AS x WHERE x.a <= o.a) ORDER BY a",
    ];
    for query in ok_queries {
        let mut cmd = wrk.command("sqlp");
        cmd.arg("t1.csv").arg(query);
        let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
        assert_eq!(
            got,
            vec![svec!["a"], svec!["1"], svec!["2"], svec!["3"]],
            "query: {query}"
        );
    }
}

#[test]
fn sqlp_group_by_unaliased_constants() {
    // pola-rs/polars#29367: unaliased constants in a SELECT with GROUP BY are
    // projected once per group and named `literal`, `literal:1`, `literal:2`
    // rather than colliding on a single `literal` column.
    let wrk = Workdir::new("sqlp_group_by_unaliased_constants");
    subquery_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t1.csv")
        .arg("SELECT 2, a, 'x', COUNT(*) AS n, 3 FROM t1 GROUP BY a ORDER BY a");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["literal", "a", "literal:1", "n", "literal:2"],
            svec!["2", "1", "x", "1", "3"],
            svec!["2", "2", "x", "1", "3"],
            svec!["2", "3", "x", "1", "3"],
        ]
    );
}

#[test]
fn sqlp_order_by_aggregate() {
    // pola-rs/polars#29010: ORDER BY accepts a restated aggregate, an aggregate
    // that is not in the SELECT list at all, COUNT(*), and an aggregate
    // expression. `b` outranks `a` on SUM(value) (15 vs 6) while the two tie on
    // COUNT(*), so the COUNT case needs `category` as a tiebreak to be a total
    // order.
    let wrk = Workdir::new("sqlp_order_by_aggregate");
    grouping_fixture(&wrk);

    let by_total = vec![
        svec!["category", "total"],
        svec!["b", "15"],
        svec!["a", "6"],
    ];

    let mut restated_cmd = wrk.command("sqlp");
    restated_cmd.arg("groups.csv").arg(
        "SELECT category, SUM(value) AS total FROM groups GROUP BY category ORDER BY SUM(value) \
         DESC",
    );
    let got_restated: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut restated_cmd);
    assert_eq!(got_restated, by_total);

    // ORDER BY an aggregate expression, not just the bare aggregate.
    let mut expr_cmd = wrk.command("sqlp");
    expr_cmd.arg("groups.csv").arg(
        "SELECT category, SUM(value) AS total FROM groups GROUP BY category ORDER BY SUM(value) * \
         -1",
    );
    let got_expr: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut expr_cmd);
    assert_eq!(got_expr, by_total);

    // The aggregate need not be projected.
    let mut unselected_cmd = wrk.command("sqlp");
    unselected_cmd
        .arg("groups.csv")
        .arg("SELECT category FROM groups GROUP BY category ORDER BY SUM(value) DESC");
    let got_unselected: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut unselected_cmd);
    assert_eq!(
        got_unselected,
        vec![svec!["category"], svec!["b"], svec!["a"]]
    );

    // COUNT(*) ties at 3 for both groups, so `category` decides.
    let mut count_cmd = wrk.command("sqlp");
    count_cmd
        .arg("groups.csv")
        .arg("SELECT category FROM groups GROUP BY category ORDER BY COUNT(*) DESC, category");
    let got_count: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut count_cmd);
    assert_eq!(got_count, vec![svec!["category"], svec!["a"], svec!["b"]]);
}

#[test]
fn sqlp_cte_shadows_table_and_case_insensitive_relation() {
    // pola-rs/polars#29006: a CTE shadows a same-named registered table, and a
    // relation name resolves case-insensitively.
    let wrk = Workdir::new("sqlp_cte_shadows_table_and_case_insensitive_relation");
    grouping_fixture(&wrk);

    let mut cte_cmd = wrk.command("sqlp");
    cte_cmd.arg("groups.csv").arg(
        "WITH groups AS (SELECT 'z' AS category, 99 AS value) SELECT category, value FROM groups",
    );
    let got_cte: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cte_cmd);
    assert_eq!(got_cte, vec![svec!["category", "value"], svec!["z", "99"]]);

    let mut case_cmd = wrk.command("sqlp");
    case_cmd
        .arg("groups.csv")
        .arg("SELECT category FROM GROUPS GROUP BY category ORDER BY category");
    let got_case: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut case_cmd);
    assert_eq!(got_case, vec![svec!["category"], svec!["a"], svec!["b"]]);
}

#[test]
fn sqlp_date_part_functions() {
    // pola-rs/polars#29269 added the bare date-part shorthands to the SQL
    // frontend: YEAR, QUARTER, MONTH, WEEK, DAY/DAYOFMONTH, DAYOFWEEK,
    // DAYOFYEAR, HOUR, MINUTE, SECOND. None of them existed at py-1.44.0.
    //
    // The 2024-12-31 row is the discriminating one: WEEK is ISO week, so it is
    // **1** (of the following year), not 53 as a naive week-of-year would give.
    // DAYOFWEEK is ISO too -- Monday is 1, so the Monday 2021-03-15 is 1 and the
    // Tuesday 2024-12-31 is 2. DAYOFYEAR 366 confirms the leap year.
    let wrk = Workdir::new("sqlp_date_part_functions");
    wrk.create(
        "dtparts.csv",
        vec![
            svec!["ts", "d"],
            svec!["2021-03-15 10:30:20", "2021-03-15"],
            svec!["2024-12-31 23:59:59", "2024-12-31"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("dtparts.csv")
        .arg(
            "SELECT ts, YEAR(ts) AS y, QUARTER(ts) AS q, MONTH(ts) AS mo, WEEK(ts) AS wk, DAY(ts) \
             AS d, DAYOFMONTH(ts) AS dom, DAYOFWEEK(ts) AS dow, DAYOFYEAR(ts) AS doy, HOUR(ts) AS \
             h, MINUTE(ts) AS mi, SECOND(ts) AS s FROM dtparts",
        )
        .arg("--try-parsedates");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec![
            "ts", "y", "q", "mo", "wk", "d", "dom", "dow", "doy", "h", "mi", "s"
        ],
        svec![
            "2021-03-15T10:30:20.000000",
            "2021",
            "1",
            "3",
            "11",
            "15",
            "15",
            "1",
            "74",
            "10",
            "30",
            "20"
        ],
        svec![
            "2024-12-31T23:59:59.000000",
            "2024",
            "4",
            "12",
            "1",
            "31",
            "31",
            "2",
            "366",
            "23",
            "59",
            "59"
        ],
    ];
    assert_eq!(got, expected);

    // They apply to a Date column too. `d` is date-shaped, so --try-parsedates
    // makes it a real Date; note CAST(ts AS DATE) would NOT work here, because
    // format inference cannot read a datetime string as a date.
    let mut date_cmd = wrk.command("sqlp");
    date_cmd
        .arg("dtparts.csv")
        .arg("SELECT YEAR(d) AS y, MONTH(d) AS mo, DAY(d) AS dd, WEEK(d) AS wk FROM dtparts")
        .arg("--try-parsedates");
    let got_date: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut date_cmd);
    assert_eq!(
        got_date,
        vec![
            svec!["y", "mo", "dd", "wk"],
            svec!["2021", "3", "15", "11"],
            svec!["2024", "12", "31", "1"],
        ]
    );
}

#[test]
fn sqlp_grouping_id() {
    // pola-rs/polars#29278 added GROUPING_ID alongside GROUPING(). On a ROLLUP
    // the two agree: both pack one bit per argument, MSB-first, so the grand
    // total is 3 (both keys rolled up) and a category subtotal is 1 (only class
    // rolled up).
    let wrk = Workdir::new("sqlp_grouping_id");
    grouping_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("groups.csv")
        .arg(
            "SELECT category, class, SUM(value) AS total, GROUPING_ID(category, class) AS gid, \
             GROUPING(category, class) AS g FROM groups GROUP BY ROLLUP(category, class) ORDER BY \
             category NULLS LAST, class NULLS LAST",
        )
        .args(["--wnull-value", "NULL"]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["category", "class", "total", "gid", "g"],
        svec!["a", "x", "3", "0", "0"],
        svec!["a", "y", "3", "0", "0"],
        svec!["a", "NULL", "6", "1", "1"],
        svec!["b", "x", "4", "0", "0"],
        svec!["b", "y", "11", "0", "0"],
        svec!["b", "NULL", "15", "1", "1"],
        svec!["NULL", "NULL", "21", "3", "3"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_cast_temporal_error_payloads() {
    // pola-rs/polars#28986 routes SQL string->temporal casts through
    // strptime-infer, which reports TWO different failures depending on whether
    // a format could be inferred at all:
    //   * some rows parse   -> InvalidOperation, "conversion ... failed", naming the offending
    //     value (see sqlp_cast_strict_vs_try_temporal)
    //   * NO row parses     -> ComputeError, "could not find an appropriate format to parse
    //     <dates|times>"
    // Before the rewrite both cases produced the first message, so the
    // format-inference failure is the new signal.
    // pola-rs/polars#31082 then made string->DATE/TIMESTAMP casts read only year-first dates
    // instead of inferring a format, so an all-bad DATE column reports the "conversion ...
    // failed" error again (on py-2.2.0: "could not find an appropriate format to parse
    // dates"). TIME casts still infer.
    let wrk = Workdir::new("sqlp_cast_temporal_error_payloads");
    wrk.create(
        "allbad.csv",
        vec![svec!["id", "s"], svec!["1", "aaa"], svec!["2", "bbb"]],
    );

    let mut date_cmd = wrk.command("sqlp");
    date_cmd
        .arg("allbad.csv")
        .arg("SELECT id, CAST(s AS DATE) AS d FROM allbad");
    let date_stderr = wrk.stderr_on_error(&mut date_cmd);
    assert!(
        date_stderr.contains("conversion from `str` to `date` failed")
            && date_stderr.contains("aaa"),
        "unexpected stderr: {date_stderr}"
    );

    let mut time_cmd = wrk.command("sqlp");
    time_cmd
        .arg("allbad.csv")
        .arg("SELECT id, CAST(s AS TIME) AS t FROM allbad");
    let time_stderr = wrk.stderr_on_error(&mut time_cmd);
    assert!(
        time_stderr.contains("could not find an appropriate format to parse times"),
        "unexpected stderr: {time_stderr}"
    );

    // TRY_CAST still degrades to all-null rather than failing.
    let mut try_cmd = wrk.command("sqlp");
    try_cmd
        .arg("allbad.csv")
        .arg("SELECT id, TRY_CAST(s AS DATE) AS d FROM allbad ORDER BY id");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut try_cmd);
    assert_eq!(got, vec![svec!["id", "d"], svec!["1", ""], svec!["2", ""]]);
}

#[test]
fn sqlp_grouping_distinguishes_a_data_null() {
    // pola-rs/polars#29278: this is the whole reason GROUPING()/GROUPING_ID()
    // exist. A ROLLUP writes NULL into the keys it rolls up, which is
    // indistinguishable *in the data* from a group whose key is genuinely NULL.
    // The fixture therefore carries real NULL categories (empty CSV fields read
    // as NULL), so two output rows both print NULL in `category` and only
    // GROUPING() tells them apart:
    //     category=NULL, g=0  -> the real NULL group, total 12 (5 + 7)
    //     category=NULL, g=1  -> the ROLLUP grand total, total 15 (3 + 12)
    // The shared `grouping_fixture` has no NULL in the data and so cannot reach
    // this distinction at all.
    let wrk = Workdir::new("sqlp_grouping_distinguishes_a_data_null");
    wrk.create(
        "gnull.csv",
        vec![
            svec!["category", "class", "value"],
            svec!["a", "x", "1"],
            svec!["a", "y", "2"],
            svec!["", "x", "5"],
            svec!["", "y", "7"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("gnull.csv")
        .arg(
            "SELECT category, SUM(value) AS total, GROUPING(category) AS g FROM gnull GROUP BY \
             ROLLUP(category) ORDER BY g, category NULLS LAST",
        )
        .args(["--wnull-value", "NULL"]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["category", "total", "g"],
        svec!["a", "3", "0"],
        // a REAL null key: GROUPING is 0, because `category` participates in
        // this grouping set -- the NULL is data, not a subtotal marker.
        svec!["NULL", "12", "0"],
        // the rolled-up grand total: same printed NULL, GROUPING is 1.
        svec!["NULL", "15", "1"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_window_order_by_multiple_keys() {
    // Up to rev 9d5804d, a window ORDER BY honored NULLS FIRST/LAST only with a SINGLE
    // key: with a second key the clause was silently dropped and nulls led, and mixing
    // directions or NULLS placement across keys was rejected outright. Reported upstream
    // as pola-rs/polars#29390 and fixed by pola-rs/polars#29417 (in py-2.0.0). `grp` is
    // the tiebreak key in every query below, so each result is a total order.
    let wrk = Workdir::new("sqlp_window_order_by_multiple_keys");
    window_nulls_fixture(&wrk);

    // Two keys, both NULLS LAST: the nulls trail.
    let mut multi_cmd = wrk.command("sqlp");
    multi_cmd.arg("wnulls.csv").arg(
        "SELECT grp, a, ROW_NUMBER() OVER (ORDER BY a NULLS LAST, grp NULLS LAST) AS rn FROM \
         wnulls ORDER BY rn",
    );
    let got_multi: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut multi_cmd);
    assert_eq!(
        got_multi,
        vec![
            svec!["grp", "a", "rn"],
            svec!["x", "10.0", "1"],
            svec!["x", "20.0", "2"],
            svec!["y", "30.0", "3"],
            svec!["y", "40.0", "4"],
            svec!["x", "", "5"],
            svec!["y", "", "6"],
        ]
    );

    // Mixed NULLS placement across keys (used to be a hard error).
    let mut mixed_nulls_cmd = wrk.command("sqlp");
    mixed_nulls_cmd.arg("wnulls.csv").arg(
        "SELECT grp, a, ROW_NUMBER() OVER (ORDER BY a NULLS FIRST, grp) AS rn FROM wnulls ORDER \
         BY rn",
    );
    let got_mixed_nulls: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut mixed_nulls_cmd);
    assert_eq!(
        got_mixed_nulls,
        vec![
            svec!["grp", "a", "rn"],
            svec!["x", "", "1"],
            svec!["y", "", "2"],
            svec!["x", "10.0", "3"],
            svec!["x", "20.0", "4"],
            svec!["y", "30.0", "5"],
            svec!["y", "40.0", "6"],
        ]
    );

    // Mixed asc/desc across keys (used to be a hard error).
    let mut mixed_dir_cmd = wrk.command("sqlp");
    mixed_dir_cmd.arg("wnulls.csv").arg(
        "SELECT grp, a, ROW_NUMBER() OVER (ORDER BY a DESC NULLS FIRST, grp) AS rn FROM wnulls \
         ORDER BY rn",
    );
    let got_mixed_dir: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut mixed_dir_cmd);
    assert_eq!(
        got_mixed_dir,
        vec![
            svec!["grp", "a", "rn"],
            svec!["x", "", "1"],
            svec!["y", "", "2"],
            svec!["y", "40.0", "3"],
            svec!["y", "30.0", "4"],
            svec!["x", "20.0", "5"],
            svec!["x", "10.0", "6"],
        ]
    );
}

// Issue #4688: Polars py-1.44.2 (qsv 23.0.1) printed "Deprecation: Casting from String to Date
// is deprecated" once per evaluation of a SQL `CAST(<string> AS DATE)`, so an LLM-written
// describegpt query produced a wall of warnings. Newer Polars handles the SQL cast without the
// warning. Pin both the results and the silence, so a Polars bump can't bring the warning back
// (or turn the cast into an error) unnoticed.
#[test]
fn sqlp_cast_string_to_date_is_silent() {
    let wrk = Workdir::new("sqlp_cast_string_to_date_is_silent");
    wrk.create(
        "t.csv",
        vec![
            svec!["id", "d", "y"],
            svec!["1", "2020-01-15", "2019"],
            svec!["2", "2021-03-02", "2020"],
            svec!["3", "2022-07-09", "2021"],
        ],
    );

    for (query, try_parsedates, expected) in [
        // a String column (no date inference)
        (
            "select CAST(d AS DATE) AS x from _t_1",
            false,
            "x\n2020-01-15\n2021-03-02\n2022-07-09\n",
        ),
        // a string expression
        (
            "select CAST(CONCAT(CAST(y AS VARCHAR), '-01-01') AS DATE) AS x from _t_1",
            true,
            "x\n2019-01-01\n2020-01-01\n2021-01-01\n",
        ),
        // a string literal compared against a parsed Date column
        (
            "select count(*) AS n from _t_1 where d >= CAST('2021-01-01' AS DATE)",
            true,
            "n\n2\n",
        ),
    ] {
        let mut cmd = wrk.command("sqlp");
        cmd.arg("t.csv").arg(query);
        if try_parsedates {
            cmd.arg("--try-parsedates");
        }
        let out = wrk.output(&mut cmd);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{query}: {stderr}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{query}");
        assert!(
            !["deprecation", "deprecated"]
                .iter()
                .any(|w| stderr.to_ascii_lowercase().contains(w)),
            "{query} printed a deprecation warning: {stderr}"
        );
    }
}

#[cfg(not(feature = "datapusher_plus"))]
/// Writes a one-column CSV, builds its Polars schema with `schema --polars`, then
/// returns the schema's type for the column and a plain `sqlp` read's output.
fn pschema_date_type(name: &str, values: &[&str], prefer_dmy: bool) -> (String, String) {
    let wrk = Workdir::new(name);
    let mut rows = vec![svec!["id", "c"]];
    for (i, v) in values.iter().enumerate() {
        rows.push(vec![(i + 1).to_string(), (*v).to_string()]);
    }
    wrk.create("t.csv", rows);

    let mut cmd = wrk.command("schema");
    cmd.arg("--polars").arg("t.csv");
    if prefer_dmy {
        cmd.arg("--prefer-dmy");
    }
    wrk.assert_success(&mut cmd);
    let schema: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(wrk.path("t.csv.pschema.json")).unwrap())
            .unwrap();

    // the pschema.json is picked up automatically
    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg("select c from _t_1");
    let got: String = wrk.stdout(&mut cmd);
    (schema["fields"]["c"].to_string(), got)
}

#[test]
fn sqlp_pschema_us_12h_datetime_issue_4746() {
    let wrk = Workdir::new("sqlp_pschema_us_12h_datetime_issue_4746");
    wrk.create(
        "t.csv",
        vec![
            svec!["id", "created"],
            svec!["1", "04/18/2019 09:55:45 PM"],
            svec!["2", "04/19/2019 10:00:00 AM"],
            svec!["3", "12/31/2020 11:59:59 PM"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("--cache-schema")
        .arg("t.csv")
        .arg("select * from _t_1");
    let got: String = wrk.stdout(&mut cmd);
    assert_eq!(
        got,
        "id,created\n1,04/18/2019 09:55:45 PM\n2,04/19/2019 10:00:00 AM\n3,12/31/2020 11:59:59 PM"
    );
    let schema: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(wrk.path("t.csv.pschema.json")).unwrap())
            .unwrap();
    assert_eq!(schema["fields"]["created"], "String");

    // a later plain sqlp run, which loads the cached schema, still works
    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg("select count(*) as n from _t_1");
    let got: String = wrk.stdout(&mut cmd);
    assert_eq!(got, "n\n3");
}

#[cfg(not(feature = "datapusher_plus"))]
#[test]
fn sqlp_pschema_date_formats_polars_cant_read_are_strings() {
    // month-first
    let (typ, got) = pschema_date_type("sqlp_pschema_mdy", &["04/18/2019", "12/31/2020"], false);
    assert_eq!(typ, r#""String""#);
    assert_eq!(got, "c\n04/18/2019\n12/31/2020");

    // a column whose formats polars would read differently from row to row
    let (typ, got) = pschema_date_type("sqlp_pschema_mixed", &["2019-04-18", "04/18/2019"], false);
    assert_eq!(typ, r#""String""#);
    assert_eq!(got, "c\n2019-04-18\n04/18/2019");
}

#[cfg(not(feature = "datapusher_plus"))]
#[test]
fn sqlp_pschema_day_first_dates_need_prefer_dmy() {
    // qsv reads these month-first, polars day-first
    let (typ, got) = pschema_date_type("sqlp_pschema_ambig", &["04/05/2019", "03/06/2020"], false);
    assert_eq!(typ, r#""String""#);
    assert_eq!(got, "c\n04/05/2019\n03/06/2020");

    let (typ, got) = pschema_date_type(
        "sqlp_pschema_ambig_dmy",
        &["04/05/2019", "03/06/2020"],
        true,
    );
    assert_eq!(typ, r#""Date""#);
    assert_eq!(got, "c\n2019-05-04\n2020-06-03");
}

// sqlp --cache-schema has no --prefer-dmy, but honours QSV_PREFER_DMY
#[test]
fn sqlp_pschema_day_first_dates_with_qsv_prefer_dmy() {
    let wrk = Workdir::new("sqlp_pschema_ambig_dmy_env");
    wrk.create(
        "t.csv",
        vec![svec!["c"], svec!["04/05/2019"], svec!["03/06/2020"]],
    );
    let mut cmd = wrk.command("sqlp");
    cmd.env("QSV_PREFER_DMY", "1")
        .arg("--cache-schema")
        .arg("t.csv")
        .arg("select c from _t_1");
    let got: String = wrk.stdout(&mut cmd);
    assert_eq!(got, "c\n2019-05-04\n2020-06-03");
}

#[cfg(not(feature = "datapusher_plus"))]
#[test]
fn sqlp_pschema_ymd_dates_stay_temporal() {
    let (typ, got) = pschema_date_type("sqlp_pschema_ymd", &["2019-04-18", "2020-12-31"], false);
    assert_eq!(typ, r#""Date""#);
    assert_eq!(got, "c\n2019-04-18\n2020-12-31");

    let (typ, got) = pschema_date_type(
        "sqlp_pschema_ymd_hms",
        &["2019-04-18 21:55:45", "2020-12-31 23:59:59"],
        false,
    );
    assert_eq!(typ, r#"{"Datetime":["Milliseconds",null]}"#);
    assert_eq!(got, "c\n2019-04-18T21:55:45.000\n2020-12-31T23:59:59.000");
}

#[cfg(not(feature = "datapusher_plus"))]
#[test]
fn sqlp_pschema_floats_keep_f64_precision_issue_4752() {
    let wrk = Workdir::new("sqlp_pschema_floats_f64_issue_4752");
    wrk.create(
        "g.csv",
        vec![
            svec!["id", "amount"],
            svec!["1", "99999.99"],
            svec!["2", "12345.67"],
        ],
    );

    let mut cmd = wrk.command("schema");
    cmd.arg("--polars").arg("g.csv");
    wrk.assert_success(&mut cmd);
    let schema: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(wrk.path("g.csv.pschema.json")).unwrap())
            .unwrap();
    assert_eq!(schema["fields"]["amount"], "Float64");

    // the pschema.json is picked up automatically; Float32 would give 112345.664
    let mut cmd = wrk.command("sqlp");
    cmd.arg("g.csv")
        .arg("select sum(amount) as total from _t_1");
    let got: String = wrk.stdout(&mut cmd);
    assert_eq!(got, "total\n112345.66");
}

#[test]
fn sqlp_cache_schema_large_floats_not_inf_issue_4752() {
    let wrk = Workdir::new("sqlp_cache_schema_large_floats_issue_4752");
    wrk.create(
        "t.csv",
        vec![svec!["id", "x"], svec!["1", "1.5e40"], svec!["2", "2.5e40"]],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("--cache-schema")
        .arg("t.csv")
        .arg("select x from _t_1");
    let got: String = wrk.stdout(&mut cmd);
    assert_eq!(got, "x\n1.5e+40\n2.5e+40");
    let schema: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(wrk.path("t.csv.pschema.json")).unwrap())
            .unwrap();
    assert_eq!(schema["fields"]["x"], "Float64");

    // a later plain sqlp run loads the cached schema; Float32 would read these as inf
    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg("select x from _t_1");
    let got: String = wrk.stdout(&mut cmd);
    assert_eq!(got, "x\n1.5e+40\n2.5e+40");
}

// ---------------------------------------------------------------------------
// Polars SQL behavior changed between rev 9d5804d and py-2.0.0. One test per
// upstream change; the upstream PR is cited so the next bump can diff against
// it. Behavior changes that broke existing tests are annotated in place:
// sqlp_div_sign (#29536), sqlp_named_window_references (#29720),
// sqlp_window_order_by_nulls_last (#29736) and
// sqlp_window_order_by_multiple_keys (#29417).
// ---------------------------------------------------------------------------

#[test]
fn sqlp_exact_numeric_literals_are_decimal() {
    // pola-rs/polars#29536: an exact numeric literal is typed Decimal, so
    // arithmetic on it is exact and keeps the literal's scale. An
    // approximate literal (`1.5e0`) is still a float.
    let wrk = Workdir::new("sqlp_exact_numeric_literals_are_decimal");
    grouping_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("groups.csv").arg(
        "SELECT 1.10 AS a, 0.1 + 0.2 AS b, 1.5e0 * 2 AS f, value * 1.25 AS c FROM groups ORDER BY \
         value LIMIT 2",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["a", "b", "f", "c"],
        svec!["1.10", "0.3", "3.0", "1.25"],
        svec!["1.10", "0.3", "3.0", "2.50"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_modulo_truncates() {
    // pola-rs/polars#29536: `%` is a truncating remainder (the result takes the
    // dividend's sign), as in standard SQL.
    let wrk = Workdir::new("sqlp_modulo_truncates");
    grouping_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("groups.csv")
        .arg("SELECT -7 % 3 AS i, 7 % -3 AS j, -7.5 % 2 AS f");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["i", "j", "f"], svec!["-1", "1", "-1.5"]];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_qualify_before_projection() {
    // pola-rs/polars#29746: QUALIFY is evaluated before the projection, so its
    // window can use a column (`value`) that the SELECT list drops.
    let wrk = Workdir::new("sqlp_qualify_before_projection");
    grouping_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("groups.csv").arg(
        "SELECT category FROM groups QUALIFY ROW_NUMBER() OVER (PARTITION BY category ORDER BY \
         value DESC) = 1 ORDER BY category",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["category"], svec!["a"], svec!["b"]];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_percent_rank_cume_dist_ntile() {
    // pola-rs/polars#29729 added PERCENT_RANK, CUME_DIST and NTILE.
    // CUME_DIST is rounded because it yields sixths here. PERCENT_RANK is rounded too: its last bit
    // differs by architecture (x86_64 gives 0.6000000000000001 for value 4, aarch64 gives 0.6).
    let wrk = Workdir::new("sqlp_percent_rank_cume_dist_ntile");
    grouping_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("groups.csv").arg(
        "SELECT value, ROUND(PERCENT_RANK() OVER (ORDER BY value), 2) AS pr, ROUND(CUME_DIST() \
         OVER (ORDER BY value), 2) AS cd, NTILE(2) OVER (ORDER BY value) AS nt FROM groups ORDER \
         BY value",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["value", "pr", "cd", "nt"],
        svec!["1", "0.0", "0.17", "1"],
        svec!["2", "0.2", "0.33", "1"],
        svec!["3", "0.4", "0.5", "1"],
        svec!["4", "0.6", "0.67", "2"],
        svec!["5", "0.8", "0.83", "2"],
        svec!["6", "1.0", "1.0", "2"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_nested_aggregate_errors() {
    // pola-rs/polars#29751: nesting one aggregate call in another is an error.
    let wrk = Workdir::new("sqlp_nested_aggregate_errors");
    grouping_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("groups.csv")
        .arg("SELECT SUM(MAX(value)) FROM groups");
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(
        stderr.contains("aggregate function calls cannot be nested"),
        "unexpected stderr: {stderr}"
    );
}

// ---------------------------------------------------------------------------
// Polars SQL behavior changed between rev cd2e67a and 2742ad3 (both after
// py-2.0.0). One test per upstream change, as above.
// ---------------------------------------------------------------------------

#[test]
fn sqlp_generate_series_and_range() {
    // pola-rs/polars#29912 added the generate_series and range table functions.
    // generate_series includes stop; range does not.
    let wrk = Workdir::new("sqlp_generate_series_and_range");

    let mut cmd = wrk.command("sqlp");
    cmd.arg("SKIP_INPUT")
        .arg("SELECT * FROM generate_series(1, 7, 3)");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["generate_series"], svec!["1"], svec!["4"], svec!["7"]];
    assert_eq!(got, expected);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("SKIP_INPUT").arg("SELECT * FROM range(0, 7, 3)");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["range"], svec!["0"], svec!["3"], svec!["6"]];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_read_csv_named_options() {
    // pola-rs/polars#29917: read_csv() takes scan_csv's options as named
    // arguments (`name => value`).
    let wrk = Workdir::new("sqlp_read_csv_named_options");
    wrk.create_from_string("semi.csv", "# exported 2026\n1;x\n2;y\n");

    let mut cmd = wrk.command("sqlp");
    cmd.arg("SKIP_INPUT").arg(
        "SELECT * FROM read_csv('semi.csv', separator => ';', comment_prefix => '#', has_header \
         => false)",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["column_0", "column_1"],
        svec!["1", "x"],
        svec!["2", "y"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_read_csv_unknown_option_errors() {
    // pola-rs/polars#29917: an unknown read_csv() option is an error that lists
    // the valid ones.
    let wrk = Workdir::new("sqlp_read_csv_unknown_option_errors");
    wrk.create_from_string("semi.csv", "a;b\n1;x\n");

    let mut cmd = wrk.command("sqlp");
    cmd.arg("SKIP_INPUT")
        .arg("SELECT * FROM read_csv('semi.csv', bogus => 1)");
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(
        stderr.contains("unknown `read_csv` option 'bogus'") && stderr.contains("separator"),
        "unexpected stderr: {stderr}"
    );
}

// ---------------------------------------------------------------------------
// Polars SQL behavior changed between rev 2742ad3 and b951cd7 (both after
// py-2.0.0). One test per upstream change, as above.
// ---------------------------------------------------------------------------

#[test]
fn sqlp_regexp_replace() {
    // pola-rs/polars#29967 added REGEXP_REPLACE. It follows PostgreSQL: only the
    // first match is replaced unless the 'g' flag is given, and 'i' ignores case.
    let wrk = Workdir::new("sqlp_regexp_replace");
    wrk.create(
        "n.csv",
        vec![svec!["name"], svec!["Alice"], svec!["bob"], svec!["AL"]],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("n.csv").arg(
        "SELECT REGEXP_REPLACE(name, '[aeiou]', '_') AS first, REGEXP_REPLACE(name, '[aeiou]', \
         '_', 'g') AS every, REGEXP_REPLACE(name, 'a', '_', 'gi') AS nocase FROM n",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["first", "every", "nocase"],
        svec!["Al_ce", "Al_c_", "_lice"],
        svec!["b_b", "b_b", "bob"],
        svec!["AL", "AL", "_L"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_date_trunc() {
    // pola-rs/polars#29967 added DATE_TRUNC.
    let wrk = Workdir::new("sqlp_date_trunc");
    wrk.create(
        "n.csv",
        vec![
            svec!["ts", "v"],
            svec!["2024-03-15 10:30:00", "5"],
            svec!["2024-03-20 08:00:00", "7"],
            svec!["2024-04-02 12:00:00", "3"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("n.csv").arg(
        "SELECT DATE_TRUNC('month', CAST(ts AS TIMESTAMP)) AS m, SUM(v) AS s FROM n GROUP BY m \
         ORDER BY m",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["m", "s"],
        svec!["2024-03-01T00:00:00.000000", "12"],
        svec!["2024-04-01T00:00:00.000000", "3"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_read_ndjson_table_function() {
    // pola-rs/polars#29954 added the read_ndjson table function.
    let wrk = Workdir::new("sqlp_read_ndjson_table_function");
    wrk.create_from_string("d.ndjson", "{\"a\":1,\"b\":\"x\"}\n{\"a\":2,\"b\":\"y\"}\n");

    let mut cmd = wrk.command("sqlp");
    cmd.arg("SKIP_INPUT")
        .arg("SELECT * FROM read_ndjson('d.ndjson')");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["a", "b"], svec!["1", "x"], svec!["2", "y"]];
    assert_eq!(got, expected);
}

#[test]
fn sqlp_read_ndjson_named_options() {
    // pola-rs/polars#29954: read_ndjson() takes scan_ndjson's options as named
    // arguments, as documented in sqlp's USAGE.
    let wrk = Workdir::new("sqlp_read_ndjson_named_options");
    wrk.create_from_string(
        "ev.ndjson",
        "{\"id\":1,\"date\":\"2024-01-15\",\"payload\":{\"k\":1}}\n{\"id\":2,\"date\":\"\
         2024-02-15\",\"payload\":{\"k\":2},\"late\":\"x\"}\n",
    );

    // infer_schema_length => NULL scans the whole file, so `late` (absent from
    // the first row) is kept.
    let mut cmd = wrk.command("sqlp");
    cmd.arg("SKIP_INPUT").arg(
        "SELECT id, late FROM read_ndjson('ev.ndjson', infer_schema_length => NULL) ORDER BY id",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![svec!["id", "late"], svec!["1", ""], svec!["2", "x"]]
    );

    // pola-rs/polars#31139: a key that first appears past infer_schema_length fails the query
    // (on py-2.2.0 it was silently dropped). `SELECT *`: a projection that leaves the key out
    // doesn't fail.
    let mut cmd = wrk.command("sqlp");
    cmd.arg("SKIP_INPUT").arg(
        "SELECT * FROM read_ndjson('ev.ndjson', schema_overrides => {'payload': 'VARCHAR'}, \
         infer_schema_length => 1)",
    );
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(
        stderr.contains("extra field in NDJSON data: late"),
        "unexpected stderr: {stderr}"
    );

    // schema_overrides types `date` and reads the nested `payload` as JSON text,
    // which CSV output can hold; include_file_paths adds the source column.
    let mut cmd = wrk.command("sqlp");
    cmd.arg("SKIP_INPUT").arg(
        "SELECT id, YEAR(date) AS y, payload, src FROM read_ndjson('ev.ndjson', schema_overrides \
         => {'date': 'DATE', 'payload': 'VARCHAR'}, infer_schema_length => NULL, \
         include_file_paths => 'src') ORDER BY id",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["id", "y", "payload", "src"],
            svec!["1", "2024", r#"{"k": 1}"#, "ev.ndjson"],
            svec!["2", "2024", r#"{"k": 2}"#, "ev.ndjson"],
        ]
    );

    // schema + ignore_errors turns a value that doesn't fit the schema into a null.
    wrk.create_from_string("bad.ndjson", "{\"id\":1}\n{\"id\":\"oops\"}\n{\"id\":3}\n");
    let mut cmd = wrk.command("sqlp");
    cmd.arg("SKIP_INPUT").arg(
        "SELECT id, id IS NULL AS was_bad FROM read_ndjson('bad.ndjson', schema => {'id': 'INT'}, \
         ignore_errors => true)",
    );
    // (a second column keeps the null row from being a blank line the CSV reader skips)
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["id", "was_bad"],
            svec!["1", "false"],
            svec!["", "true"],
            svec!["3", "false"]
        ]
    );
}

#[test]
fn sqlp_group_by_computed_keys() {
    // pola-rs/polars#29965 fixed wrong results and name clashes for computed
    // GROUP BY keys. Before it, two keys over the same column (`ip % 3`, `ip % 2`)
    // both took the default name `ip`, and the query failed with "group_by keys
    // contained duplicate output name 'ip'".
    let wrk = Workdir::new("sqlp_group_by_computed_keys");
    wrk.create(
        "ip.csv",
        vec![
            svec!["ip"],
            svec!["1"],
            svec!["2"],
            svec!["3"],
            svec!["4"],
            svec!["5"],
            svec!["6"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("ip.csv").arg(
        "SELECT ip % 3 AS x, (ip % 2) + 10 AS y FROM ip GROUP BY ip % 3, ip % 2 ORDER BY x, y",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["x", "y"],
        svec!["0", "10"],
        svec!["0", "11"],
        svec!["1", "10"],
        svec!["1", "11"],
        svec!["2", "10"],
        svec!["2", "11"],
    ];
    assert_eq!(got, expected);
}

// ---------------------------------------------------------------------------
// Polars SQL behavior changed between rev b951cd7 and c7da28c (both after
// py-2.0.0). One test per upstream change, as above.
// ---------------------------------------------------------------------------

#[test]
fn sqlp_current_date_time_timestamp() {
    // pola-rs/polars#30144 added CURRENT_DATE, CURRENT_TIME and CURRENT_TIMESTAMP.
    // Their values move, so assert types and plausibility, not exact values.
    let wrk = Workdir::new("sqlp_current_date_time_timestamp");
    subquery_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t1.csv").arg(
        "SELECT CURRENT_DATE > DATE '2020-01-01' AS d, LENGTH(CAST(CURRENT_DATE AS VARCHAR)) AS \
         dl, CURRENT_TIMESTAMP > TIMESTAMP '2020-01-01 00:00:00' AS ts, CURRENT_TIME IS NOT NULL \
         AS t FROM t1 LIMIT 1",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["d", "dl", "ts", "t"],
            svec!["true", "10", "true", "true"]
        ]
    );
}

#[test]
fn sqlp_join_on_uncorrelated_subquery() {
    // pola-rs/polars#30141: an uncorrelated scalar subquery is allowed in JOIN ... ON.
    let wrk = Workdir::new("sqlp_join_on_uncorrelated_subquery");
    subquery_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.args(["t1.csv", "t2.csv"]).arg(
        "SELECT t1.a, t2.a AS x FROM t1 JOIN t2 ON t1.a = t2.b AND t2.a = (SELECT MAX(a) FROM t2) \
         ORDER BY t1.a",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["a", "x"], svec!["2", "200"]]);
}

#[test]
fn sqlp_join_on_correlated_subquery() {
    // pola-rs/polars#30131: a correlated subquery is allowed in JOIN ... ON.
    let wrk = Workdir::new("sqlp_join_on_correlated_subquery");
    subquery_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.args(["t1.csv", "t2.csv"]).arg(
        "SELECT t1.a, t2.a AS x FROM t1 JOIN t2 ON t2.b = t1.a AND t2.a = (SELECT MAX(y.a) FROM \
         t2 y WHERE y.b = t1.a) ORDER BY t1.a",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![svec!["a", "x"], svec!["1", "100"], svec!["2", "200"]]
    );
}

#[test]
fn sqlp_correlated_scalar_subquery_without_aggregate() {
    // pola-rs/polars#30131: a correlated scalar subquery no longer needs an
    // aggregate. A row with no match yields null.
    let wrk = Workdir::new("sqlp_correlated_scalar_subquery_without_aggregate");
    subquery_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.args(["t1.csv", "t2.csv"])
        .arg("SELECT a, (SELECT x.a FROM t2 x WHERE x.b = t1.a) AS s FROM t1 ORDER BY a");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["a", "s"],
            svec!["1", "100"],
            svec!["2", "200"],
            svec!["3", ""],
        ]
    );
}

#[test]
fn sqlp_read_csv_list_of_paths() {
    // pola-rs/polars#30047: the read_* table functions accept a list of paths.
    let wrk = Workdir::new("sqlp_read_csv_list_of_paths");
    wrk.create("p1.csv", vec![svec!["a", "b"], svec!["1", "x"]]);
    wrk.create("p2.csv", vec![svec!["a", "b"], svec!["2", "y"]]);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("SKIP_INPUT")
        .arg("SELECT a, b FROM read_csv(['p1.csv', 'p2.csv']) ORDER BY a");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["a", "b"], svec!["1", "x"], svec!["2", "y"]]);
}

#[test]
fn sqlp_cast_to_int_rounds() {
    // pola-rs/polars#31885: a SQL cast to an integer rounds, as in PostgreSQL. A Decimal
    // (which includes exact numeric literals) rounds halves away from zero, a float to
    // the even integer. It truncated toward zero before.
    let wrk = Workdir::new("sqlp_cast_to_int_rounds");
    wrk.create(
        "dec.csv",
        vec![svec!["x"], svec!["-1.7"], svec!["2.5"], svec!["1.99"]],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("SKIP_INPUT")
        .arg("SELECT CAST(-1.7 AS INT) AS a, CAST(1.99 AS BIGINT) AS b, CAST(-2.5 AS INT) AS c");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["a", "b", "c"], svec!["-2", "2", "-3"]]);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("dec.csv").arg(
        "SELECT CAST(CAST(x AS DECIMAL(10,2)) AS INT) AS d, CAST(x AS INT) AS f, TRY_CAST(x AS \
         INT) AS tf, CAST(TRUNC(x) AS INT) AS t FROM dec",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["d", "f", "tf", "t"],
            svec!["-2", "-2", "-2", "-1"],
            svec!["3", "2", "2", "2"],
            svec!["2", "2", "2", "1"],
        ]
    );
}

// Polars SQL behavior changed between rev c7da28c and 34cc518.
// Every query below errored or panicked on c7da28c; no result that already
// succeeded changed.

fn tu_fixture(wrk: &Workdir) {
    wrk.create(
        "t.csv",
        vec![
            svec!["g", "x"],
            svec!["1", "10"],
            svec!["1", "20"],
            svec!["2", "30"],
            svec!["3", "40"],
        ],
    );
    wrk.create(
        "u.csv",
        vec![
            svec!["g", "y"],
            svec!["1", "100"],
            svec!["1", "150"],
            svec!["2", "200"],
            svec!["4", "400"],
        ],
    );
}

#[test]
fn sqlp_count_over_limited_union() {
    // pola-rs/polars#30150: len() is no longer pushed into a sliced union.
    // Both queries panicked in polars-expr's sum reducer on c7da28c, and again from
    // 0b47007 (pola-rs/polars#30523) until qsv enabled polars' `dtype-u128` feature.
    let wrk = Workdir::new("sqlp_count_over_limited_union");
    tu_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.args(["t.csv", "u.csv"])
        .arg("SELECT COUNT(*) AS n FROM (SELECT g FROM t UNION ALL SELECT g FROM u LIMIT 3)");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["n"], svec!["3"]]);

    let mut cmd = wrk.command("sqlp");
    cmd.args(["t.csv", "u.csv"]).arg(
        "SELECT COUNT(*) AS n FROM (SELECT * FROM (SELECT g FROM t UNION ALL SELECT g FROM u) \
         LIMIT 5)",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["n"], svec!["5"]]);

    // without LIMIT it panicked too (UInt128), on every pin before `dtype-u128`
    let mut cmd = wrk.command("sqlp");
    cmd.args(["t.csv", "u.csv"])
        .arg("SELECT COUNT(*) AS n FROM (SELECT g FROM t UNION ALL SELECT g FROM u)");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["n"], svec!["8"]]);
}

#[test]
fn sqlp_outer_qualifier_with_same_named_inner_column() {
    // pola-rs/polars#30149: in a correlated subquery, `t.g` resolves to the
    // outer relation `t` even when the subquery has a (non-struct) column named
    // `t`. It failed with StructFieldNotFound on c7da28c (regressed in #30131).
    let wrk = Workdir::new("sqlp_outer_qualifier_with_same_named_inner_column");
    tu_fixture(&wrk);
    wrk.create(
        "w.csv",
        vec![
            svec!["g", "t", "y"],
            svec!["1", "z", "5"],
            svec!["2", "z", "50"],
            svec!["3", "z", "500"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.args(["t.csv", "w.csv"])
        .arg("SELECT g, x FROM t WHERE x > (SELECT MIN(y) FROM w WHERE w.g = t.g) ORDER BY x");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![svec!["g", "x"], svec!["1", "10"], svec!["1", "20"]]
    );
}

#[test]
fn sqlp_correlated_scalar_subquery_limit_1() {
    // pola-rs/polars#30168: LIMIT 1 is allowed in a correlated scalar subquery.
    let wrk = Workdir::new("sqlp_correlated_scalar_subquery_limit_1");
    tu_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.args(["t.csv", "u.csv"]).arg(
        "SELECT t.g, t.x, (SELECT y FROM u WHERE u.g = t.g ORDER BY y DESC LIMIT 1) AS y1 FROM t \
         ORDER BY x",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["g", "x", "y1"],
            svec!["1", "10", "150"],
            svec!["1", "20", "150"],
            svec!["2", "30", "200"],
            svec!["3", "40", ""],
        ]
    );
}

#[test]
fn sqlp_with_recursive_without_self_reference() {
    // pola-rs/polars#30166: WITH RECURSIVE is accepted when no CTE reads itself.
    let wrk = Workdir::new("sqlp_with_recursive_without_self_reference");
    tu_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv")
        .arg("WITH RECURSIVE c AS (SELECT x FROM t WHERE g = 1) SELECT * FROM c ORDER BY x");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["x"], svec!["10"], svec!["20"]]);
}

#[test]
fn sqlp_join_on_correlated_in_and_exists() {
    // pola-rs/polars#30159: a correlated IN or EXISTS in JOIN ... ON may read
    // both join inputs (equality correlation only).
    let wrk = Workdir::new("sqlp_join_on_correlated_in_and_exists");
    tu_fixture(&wrk);
    wrk.create(
        "c.csv",
        vec![
            svec!["id", "gid"],
            svec!["10", "1"],
            svec!["30", "2"],
            svec!["99", "3"],
        ],
    );
    let expected = vec![
        svec!["g", "x"],
        svec!["1", "10"],
        svec!["1", "10"],
        svec!["2", "30"],
        svec!["4", ""],
    ];

    let mut cmd = wrk.command("sqlp");
    cmd.args(["t.csv", "u.csv", "c.csv"]).arg(
        "SELECT u.g, t.x FROM u LEFT JOIN t ON t.x IN (SELECT c.id FROM c WHERE c.gid = u.g) \
         ORDER BY u.g, t.x",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, expected);

    let mut cmd = wrk.command("sqlp");
    cmd.args(["t.csv", "u.csv", "c.csv"]).arg(
        "SELECT u.g, t.x FROM u LEFT JOIN t ON EXISTS (SELECT 1 FROM c WHERE c.gid = u.g AND c.id \
         = t.x) ORDER BY u.g, t.x",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, expected);
}

// Polars SQL behavior changed between rev 34cc518 and d02c621.
// pola-rs/polars#30207 is BREAKING: a FROM-item alias can no longer be read as
// a table. Every other query below errored on 34cc518.

#[test]
fn sqlp_from_alias_is_not_a_table() {
    // pola-rs/polars#30207: reading a derived table's alias as a table, in a
    // subquery or in a later FROM item, returned rows on 34cc518 and now fails.
    let wrk = Workdir::new("sqlp_from_alias_is_not_a_table");
    tu_fixture(&wrk);

    for (i, sql) in [
        "SELECT a.x FROM (SELECT * FROM t WHERE g = 1) AS a WHERE a.x IN (SELECT x FROM a)",
        "SELECT * FROM (SELECT g FROM t) AS a, a AS b LIMIT 2",
    ]
    .iter()
    .enumerate()
    {
        let mut cmd = wrk.command("sqlp");
        cmd.arg("t.csv").arg(sql);
        wrk.assert_err(&mut cmd);

        let mut cmd = wrk.command("sqlp");
        cmd.arg("t.csv").arg(sql);
        let stderr = wrk.output_stderr(&mut cmd);
        assert!(
            stderr.contains("relation 'a' was not found"),
            "query {i}: {stderr}"
        );
    }

    // the documented migration: move the subquery into a CTE
    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg(
        "WITH a AS (SELECT * FROM t WHERE g = 1) SELECT a.x FROM a WHERE a.x IN (SELECT x FROM a) \
         ORDER BY 1",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["x"], svec!["10"], svec!["20"]]);
}

#[test]
fn sqlp_from_alias_does_not_hide_input_table() {
    // pola-rs/polars#30207: the alias `t` no longer replaces the loaded `t`
    // input inside the subquery. It failed with ColumnNotFound on 34cc518.
    let wrk = Workdir::new("sqlp_from_alias_does_not_hide_input_table");
    tu_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.args(["t.csv", "u.csv"])
        .arg("SELECT x FROM (SELECT g AS x FROM u) AS t WHERE x IN (SELECT g FROM t) ORDER BY 1");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["x"], svec!["1"], svec!["1"], svec!["2"]]);
}

#[test]
fn sqlp_recursive_cte() {
    // pola-rs/polars#30188: a WITH RECURSIVE CTE may read itself.
    let wrk = Workdir::new("sqlp_recursive_cte");
    wrk.create(
        "tree.csv",
        vec![
            svec!["id", "parent"],
            svec!["1", ""],
            svec!["2", "1"],
            svec!["3", "2"],
            svec!["4", "2"],
            svec!["5", ""],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("tree.csv").arg(
        "WITH RECURSIVE r(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM r WHERE n < 5) SELECT n \
         FROM r ORDER BY n",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["n"],
            svec!["1"],
            svec!["2"],
            svec!["3"],
            svec!["4"],
            svec!["5"]
        ]
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("tree.csv").arg(
        "WITH RECURSIVE d AS (SELECT id, 0 AS depth FROM tree WHERE id = 1 UNION ALL SELECT \
         tree.id, d.depth + 1 FROM tree JOIN d ON tree.parent = d.id) SELECT * FROM d ORDER BY id",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["id", "depth"],
            svec!["1", "0"],
            svec!["2", "1"],
            svec!["3", "2"],
            svec!["4", "2"],
        ]
    );
}

#[test]
fn sqlp_join_on_subquery_reading_one_input() {
    // pola-rs/polars#30206: a JOIN ... ON subquery correlated with only one
    // join input. It failed with "no table or struct column named 'u'".
    let wrk = Workdir::new("sqlp_join_on_subquery_reading_one_input");
    tu_fixture(&wrk);
    wrk.create(
        "c.csv",
        vec![
            svec!["id", "gid"],
            svec!["10", "1"],
            svec!["30", "2"],
            svec!["99", "3"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.args(["t.csv", "u.csv", "c.csv"]).arg(
        "SELECT t.g, t.x, u.y FROM t JOIN u ON t.g = u.g AND u.y > (SELECT MIN(id) FROM c WHERE \
         c.gid = u.g) * 12 ORDER BY 1, 2, 3",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["g", "x", "y"],
            svec!["1", "10", "150"],
            svec!["1", "20", "150"],
        ]
    );
}

#[test]
fn sqlp_create_temp_table() {
    // pola-rs/polars#30256: CREATE TEMP TABLE used to fail with
    // "`CREATE TEMPORARY TABLE` is not supported".
    let wrk = Workdir::new("sqlp_create_temp_table");
    tu_fixture(&wrk);
    wrk.create_from_string(
        "test.sql",
        "CREATE TEMP TABLE z AS SELECT * FROM t WHERE g = 1;\nSELECT * FROM z ORDER BY x;\n",
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg("test.sql");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![svec!["g", "x"], svec!["1", "10"], svec!["1", "20"]]
    );
}

// Polars SQL behavior changed between py-2.1.0 (7f902bd) and 0b47007.
// The first two tests are RESULT changes to queries that already ran on py-2.1.0;
// the rest errored on py-2.1.0.

fn nulls_fixture(wrk: &Workdir) {
    wrk.create(
        "n.csv",
        vec![
            svec!["a", "b", "s"],
            svec!["1", "10", "apple"],
            svec!["", "20", "banana"],
            svec!["3", "", ""],
            svec!["4", "40", "date"],
        ],
    );
}

#[test]
fn sqlp_is_distinct_from_binds_tighter_than_and_or() {
    // pola-rs/polars#30367 (sqlparser 0.63): `a IS DISTINCT FROM b AND c OR d` now parses
    // as `((a IS DISTINCT FROM b) AND c) OR d`. py-2.1.0 bound the AND/OR into the
    // right operand, giving false/false/true/true.
    let wrk = Workdir::new("sqlp_is_distinct_from_binds_tighter_than_and_or");
    nulls_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("n.csv")
        .arg("SELECT a, b, a IS DISTINCT FROM b AND a > 3 OR b = 10 AS r FROM n");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["a", "b", "r"],
            svec!["1", "10", "true"],
            svec!["", "20", ""],
            svec!["3", "", ""],
            svec!["4", "40", "true"],
        ]
    );
}

#[test]
fn sqlp_position_of_null_string_is_null() {
    // pola-rs/polars#30493: POSITION/STRPOS of a NULL string is NULL; py-2.1.0
    // returned 0 (the "not found" value).
    let wrk = Workdir::new("sqlp_position_of_null_string_is_null");
    nulls_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("n.csv")
        .arg("SELECT s, POSITION('a' IN s) AS p, STRPOS(s, 'a') AS sp FROM n");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["s", "p", "sp"],
            svec!["apple", "1", "1"],
            svec!["banana", "2", "2"],
            svec!["", "", ""],
            svec!["date", "2", "2"],
        ]
    );
}

#[test]
fn sqlp_join_on_mixed_numeric_keys() {
    // pola-rs/polars#30401: join keys of different numeric types (i64 vs decimal) are
    // compared in a common type; py-2.1.0 failed with "datatypes of join keys don't match".
    let wrk = Workdir::new("sqlp_join_on_mixed_numeric_keys");
    tu_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.args(["t.csv", "u.csv"])
        .arg("SELECT t.x, u.y FROM t JOIN u ON t.x = u.y / 10.0 ORDER BY t.x");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["x", "y"],
            svec!["10", "100"],
            svec!["20", "200"],
            svec!["40", "400"],
        ]
    );
}

#[test]
fn sqlp_correlated_in_with_inequality() {
    // pola-rs/polars#30378: a correlated subquery may use any condition on outer
    // columns, not just equalities. py-2.1.0: "no table or struct column named 't'".
    let wrk = Workdir::new("sqlp_correlated_in_with_inequality");
    tu_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.args(["t.csv", "u.csv"])
        .arg("SELECT g, x FROM t WHERE x IN (SELECT y / 10 FROM u WHERE u.y > t.x * 6) ORDER BY x");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["g", "x"],
            svec!["1", "10"],
            svec!["1", "20"],
            svec!["3", "40"],
        ]
    );
}

#[test]
fn sqlp_percentile_within_group() {
    // pola-rs/polars#30442: PERCENTILE_CONT / PERCENTILE_DISC ... WITHIN GROUP.
    let wrk = Workdir::new("sqlp_percentile_within_group");
    tu_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg(
        "SELECT ROUND(PERCENTILE_CONT(0.5) WITHIN GROUP (ORDER BY x), 2) AS pc, \
         ROUND(PERCENTILE_DISC(0.5) WITHIN GROUP (ORDER BY x), 2) AS pd FROM t",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["pc", "pd"], svec!["25.0", "20.0"]]);
}

#[test]
fn sqlp_like_non_literal_pattern() {
    // pola-rs/polars#30364 / #30372: a LIKE pattern may be an expression, not just a
    // string literal.
    let wrk = Workdir::new("sqlp_like_non_literal_pattern");
    tu_fixture(&wrk);
    nulls_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("n.csv")
        .arg("SELECT s FROM n WHERE s LIKE '%' || 'an' || '%'");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["s"], svec!["banana"]]);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg(
        "SELECT g, x FROM t WHERE CAST(x AS VARCHAR) LIKE CAST(g AS VARCHAR) || '%' ORDER BY x",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["g", "x"], svec!["1", "10"]]);
}

#[test]
fn sqlp_typed_numeric_literal() {
    // pola-rs/polars#30486: typed literals of numeric and string types. py-2.1.0 only
    // accepted DATE, DATETIME, TIME and TIMESTAMP.
    let wrk = Workdir::new("sqlp_typed_numeric_literal");
    tu_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv")
        .arg("SELECT INTEGER '5' + x AS v FROM t ORDER BY v");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["v"],
            svec!["15"],
            svec!["25"],
            svec!["35"],
            svec!["45"]
        ]
    );
}

#[test]
fn sqlp_limit_scalar_subquery() {
    // pola-rs/polars#30425: LIMIT/OFFSET/FETCH may be an expression such as a scalar
    // subquery.
    let wrk = Workdir::new("sqlp_limit_scalar_subquery");
    tu_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.args(["t.csv", "u.csv"])
        .arg("SELECT x FROM t ORDER BY x LIMIT (SELECT COUNT(*) FROM u WHERE g = 1)");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["x"], svec!["10"], svec!["20"]]);
}

#[test]
fn sqlp_repeated_unnamed_constants() {
    // pola-rs/polars#30488: repeated unnamed constants get distinct names; py-2.1.0
    // failed with "the name 'literal' ... is duplicate".
    let wrk = Workdir::new("sqlp_repeated_unnamed_constants");
    tu_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv")
        .arg("SELECT 7, 7, x FROM t ORDER BY x LIMIT 1");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![svec!["literal", "literal:1", "x"], svec!["7", "7", "10"]]
    );
}

// --delimiter used to carry a docopt `[default: ,]`, so QSV_DEFAULT_DELIMITER was never read.
#[test]
fn sqlp_default_delimiter_env() {
    let wrk = Workdir::new("sqlp_default_delimiter_env");
    wrk.create_from_string("in.txt", "a;b\n1;2\n");
    let mut cmd = wrk.command("sqlp");
    cmd.env("QSV_DEFAULT_DELIMITER", ";")
        .env("QSV_SKIP_FORMAT_CHECK", "1")
        .args(["in.txt", "select b from in"]);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert_eq!(got, vec![svec!["b"], svec!["2"]]);
}

// QSV_DEFAULT_DELIMITER only applies to unrecognized extensions: a .csv is read and
// written with a comma (roborev on #4819).
#[test]
fn sqlp_default_delimiter_env_ignored_for_csv_extension() {
    let wrk = Workdir::new("sqlp_default_delimiter_env_ignored_for_csv_extension");
    wrk.create_from_string("data.csv", "a,b\n1,2\n");
    let mut cmd = wrk.command("sqlp");
    cmd.env("QSV_DEFAULT_DELIMITER", ";").args([
        "data.csv",
        "select a, b from data",
        "-o",
        "out.csv",
    ]);
    wrk.assert_success(&mut cmd);
    // both columns, so the output delimiter is checked too, not just the read
    assert_eq!(wrk.read_to_string("out.csv").unwrap(), "a,b\n1,2\n");
}

#[test]
fn sqlp_default_delimiter_env_ignored_for_csv_extension_cache_schema() {
    let wrk = Workdir::new("sqlp_default_delimiter_env_ignored_for_csv_extension_cs");
    wrk.create_from_string("data.csv", "a,b\n1,2\n");
    let mut cmd = wrk.command("sqlp");
    cmd.env("QSV_DEFAULT_DELIMITER", "|").args([
        "--cache-schema",
        "data.csv",
        "select b from data",
    ]);
    let got: String = wrk.stdout(&mut cmd);
    assert_eq!(got, "b\n2");
}

// stdin is copied to a temp `stdin.csv`; that made-up extension must not override
// QSV_DEFAULT_DELIMITER (roborev on #4821)
#[test]
fn sqlp_stdin_default_delimiter_env() {
    use std::{io::Write, process};

    let wrk = Workdir::new("sqlp_stdin_default_delimiter_env");
    let mut cmd = wrk.command("sqlp");
    cmd.env("QSV_DEFAULT_DELIMITER", ";")
        .args(["-", "select b from stdin"])
        .stdin(process::Stdio::piped())
        .stdout(process::Stdio::piped())
        .stderr(process::Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"a;b\n1;2\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "b\n2");
}

// Polars SQL behavior changed between a9bce97 and ff1b37d.

#[test]
fn sqlp_case_strict_cast_ignores_unselected_rows() {
    // pola-rs/polars#30682: the ELSE branch's strict CAST no longer sees the rows its WHEN
    // selected. On a9bce97 the NULL `v` of the `a = true` rows was COALESCED to -1 and failed
    // the UTINYINT cast, although those rows take the THEN branch.
    let wrk = Workdir::new("sqlp_case_strict_cast_ignores_unselected_rows");
    wrk.create(
        "t.csv",
        vec![
            svec!["a", "v"],
            svec!["true", ""],
            svec!["true", "3"],
            svec!["false", "2"],
            svec!["false", "5"],
            svec!["true", ""],
            svec!["false", "7"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv")
        .arg("SELECT CASE WHEN a THEN 0 ELSE CAST(COALESCE(v, -1) AS UTINYINT) END AS r FROM t");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["r"],
            svec!["0"],
            svec!["0"],
            svec!["2"],
            svec!["5"],
            svec!["0"],
            svec!["7"],
        ]
    );
}

// Polars SQL behavior changed between 8ecd1ca and 61fdb30.

fn sides_fixture(wrk: &Workdir) {
    wrk.create(
        "t.csv",
        vec![
            svec!["side", "qty", "flag", "name", "s"],
            svec!["buy", "10", "true", "alice", "abc123def"],
            svec!["sell", "4", "false", "bob", "x9y"],
            svec!["buy", "7", "true", "carol", "no digits"],
            svec!["sell", "3", "false", "dave", "42"],
            svec!["buy", "1", "true", "erin", "7up8"],
        ],
    );
}

#[test]
fn sqlp_signed_case_times_unsigned() {
    // pola-rs/polars#30742: the supertype of `CASE ... THEN 1 ELSE -1 END` and an unsigned
    // column is now signed. On 8ecd1ca the -1 rows came out NULL (and SUM skipped them: 18).
    let wrk = Workdir::new("sqlp_signed_case_times_unsigned");
    sides_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg(
        "SELECT CASE WHEN side = 'buy' THEN 1 ELSE -1 END * CAST(qty AS UINTEGER) AS x FROM t",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["x"],
            svec!["10"],
            svec!["-4"],
            svec!["7"],
            svec!["-3"],
            svec!["1"],
        ]
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg(
        "SELECT SUM(CASE WHEN side = 'buy' THEN 1 ELSE -1 END * CAST(qty AS UINTEGER)) AS x FROM t",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["x"], svec!["11"]]);
}

#[test]
fn sqlp_bool_and_bool_or_count_if() {
    // pola-rs/polars#30763 added BOOL_AND, BOOL_OR and COUNT_IF.
    let wrk = Workdir::new("sqlp_bool_and_bool_or_count_if");
    sides_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg(
        "SELECT side, BOOL_AND(flag) AS ba, BOOL_OR(qty > 5) AS bo, COUNT_IF(qty > 3) AS c FROM t \
         GROUP BY side ORDER BY side",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["side", "ba", "bo", "c"],
            svec!["buy", "true", "true", "2"],
            svec!["sell", "false", "false", "1"],
        ]
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv")
        .arg("SELECT BOOL_AND(flag) AS ba, BOOL_OR(flag) AS bo, COUNT_IF(flag) AS c FROM t");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![svec!["ba", "bo", "c"], svec!["false", "true", "3"]]
    );
}

#[test]
fn sqlp_max_by_min_by_any_value() {
    // pola-rs/polars#30763 added MAX_BY, MIN_BY and ANY_VALUE. `qty` has no ties, and
    // ANY_VALUE is only asserted on a column that is constant within each group.
    let wrk = Workdir::new("sqlp_max_by_min_by_any_value");
    sides_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg(
        "SELECT side, MAX_BY(name, qty) AS mx, MIN_BY(name, qty) AS mn, ANY_VALUE(UPPER(side)) AS \
         a FROM t GROUP BY side ORDER BY side",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["side", "mx", "mn", "a"],
            svec!["buy", "alice", "erin", "BUY"],
            svec!["sell", "bob", "dave", "SELL"],
        ]
    );
}

#[test]
fn sqlp_regexp_extract() {
    // pola-rs/polars#30763 added REGEXP_EXTRACT: the whole match by default, or the given
    // capture group. A row with no match yields an empty string, not NULL.
    let wrk = Workdir::new("sqlp_regexp_extract");
    sides_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg(
        "SELECT REGEXP_EXTRACT(s, '[0-9]+') AS m, REGEXP_EXTRACT(s, '([a-z])([0-9])', 2) AS g \
         FROM t",
    );
    let got = wrk.stdout::<String>(&mut cmd);
    assert_eq!(got, "m,g\n123,1\n9,9\n\"\",\"\"\n42,\"\"\n7,8");
}

#[test]
fn sqlp_approx_count_distinct() {
    // pola-rs/polars#30763 added APPROX_COUNT_DISTINCT; qsv enables polars' `approx_unique`
    // feature for it. HyperLogLog is exact at this cardinality.
    let wrk = Workdir::new("sqlp_approx_count_distinct");
    sides_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg(
        "SELECT APPROX_COUNT_DISTINCT(side) AS sides, APPROX_COUNT_DISTINCT(name) AS names FROM t",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["sides", "names"], svec!["2", "5"]]);
}

// Polars SQL behavior changed between 61fdb30 and 36ea0f9.

#[test]
fn sqlp_comma_separated_lateral_aggregates() {
    // pola-rs/polars#30768: comma-separated LATERAL derived tables, and aggregates without
    // GROUP BY inside them. On 61fdb30 both failed with "`LATERAL` clause is not supported".
    let wrk = Workdir::new("sqlp_comma_separated_lateral_aggregates");
    sides_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg(
        "SELECT t.name, hi.mx, lo.mn FROM t, LATERAL (SELECT MAX(qty) AS mx FROM t AS t2 WHERE \
         t2.side = t.side) AS hi, LATERAL (SELECT MIN(qty) AS mn FROM t AS t3 WHERE t3.side = \
         t.side) AS lo ORDER BY t.name",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["name", "mx", "mn"],
            svec!["alice", "10", "1"],
            svec!["bob", "4", "3"],
            svec!["carol", "10", "1"],
            svec!["dave", "4", "3"],
            svec!["erin", "10", "1"],
        ]
    );
}

#[test]
fn sqlp_create_and_drop_view() {
    // pola-rs/polars#30778 added CREATE VIEW and DROP VIEW (61fdb30: "statement type is not
    // supported").
    let wrk = Workdir::new("sqlp_create_and_drop_view");
    sides_fixture(&wrk);
    wrk.create_from_string(
        "view.sql",
        "CREATE VIEW buys AS SELECT name, qty FROM t WHERE side = 'buy';\nSELECT * FROM buys \
         ORDER BY qty;\n",
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg("view.sql");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["name", "qty"],
            svec!["erin", "1"],
            svec!["carol", "7"],
            svec!["alice", "10"],
        ]
    );

    wrk.create_from_string(
        "drop.sql",
        "CREATE VIEW buys AS SELECT name FROM t WHERE side = 'buy';\nDROP VIEW buys;\nSELECT * \
         FROM buys;\n",
    );
    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg("drop.sql");
    let stderr = wrk.output_stderr(&mut cmd);
    assert!(
        stderr.contains("relation 'buys' was not found"),
        "stderr: {stderr}"
    );
}

#[test]
fn sqlp_describe_table() {
    // pola-rs/polars#30778 added DESCRIBE (61fdb30: "statement type is not supported").
    // Between 2d9938d and 93d31f0, column_type became the SQL type name (the change proposed
    // in pola-rs/polars#30805, landed via later SQL PRs); 2d9938d printed str/i64/bool.
    let wrk = Workdir::new("sqlp_describe_table");
    sides_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg("DESCRIBE t");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["column_name", "column_type"],
            svec!["side", "VARCHAR"],
            svec!["qty", "BIGINT"],
            svec!["flag", "BOOLEAN"],
            svec!["name", "VARCHAR"],
            svec!["s", "VARCHAR"],
        ]
    );
}

// std::env::home_dir() reads HOME on unix only; Windows uses the profile directory.
#[cfg(unix)]
#[test]
fn sqlp_read_csv_expands_home_dir() {
    // pola-rs/polars#30774: a leading `~` in a read_* table function path is the home
    // directory. On 61fdb30 it was taken literally ("No such file or directory").
    let wrk = Workdir::new("sqlp_read_csv_expands_home_dir");
    sides_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.env("HOME", wrk.path(""))
        .arg("t.csv")
        .arg("SELECT COUNT(*) AS n FROM read_csv('~/t.csv')");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["n"], svec!["5"]]);
}

// Polars SQL behavior changed between 36ea0f9 and 2d9938d.

#[test]
fn sqlp_explain_rejects_non_queries() {
    // pola-rs/polars#30798: EXPLAIN takes queries only. On 36ea0f9, EXPLAIN over any other
    // statement RAN it to get a plan (the view was created, the table dropped) and exited 0.
    let wrk = Workdir::new("sqlp_explain_rejects_non_queries");
    sides_fixture(&wrk);

    for stmt in [
        "DROP TABLE t",
        "CREATE VIEW buys AS SELECT name FROM t WHERE side = 'buy'",
        "CREATE TABLE t2 AS SELECT * FROM t",
        "TRUNCATE TABLE t",
        "SHOW TABLES",
    ] {
        let mut cmd = wrk.command("sqlp");
        cmd.arg("t.csv").arg(format!("EXPLAIN {stmt}"));
        let stderr = wrk.output_stderr(&mut cmd);
        assert!(
            stderr.contains("EXPLAIN supports queries only"),
            "{stmt}: {stderr}"
        );
    }

    // a query is still explained
    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg("EXPLAIN SELECT name FROM t");
    let plan: String = wrk.stdout_on_success(&mut cmd);
    assert!(plan.contains("Csv SCAN"), "{plan}");
}

// Polars SQL behavior changed between 2d9938d and 93d31f0.

#[test]
fn sqlp_copy_to_writes_file() {
    // pola-rs/polars#30834 added `COPY (<query>) TO '<file>'` (2d9938d: "statement type is not
    // supported"). Polars allows file writes by default, and so does sqlp.
    let wrk = Workdir::new("sqlp_copy_to_writes_file");
    sides_fixture(&wrk);
    let out = wrk.path("copied.csv");

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg(format!(
        "COPY (SELECT name FROM t WHERE side = 'buy' ORDER BY name) TO '{}'",
        out.display()
    ));
    wrk.assert_success(&mut cmd);
    assert_eq!(
        std::fs::read_to_string(&out).unwrap().replace("\r\n", "\n"),
        "name\nalice\ncarol\nerin\n"
    );
}

#[test]
fn sqlp_copy_to_disabled_by_envvar() {
    // QSV_SQL_DISABLE_FILE_WRITES turns COPY ... TO off (the qsv MCP server sets it in plugin
    // mode). Check the file is never written, wherever the COPY sits.
    let wrk = Workdir::new("sqlp_copy_to_disabled_by_envvar");
    sides_fixture(&wrk);
    let out = wrk.path("copied.csv");
    let copy = format!("COPY (SELECT name FROM t) TO '{}'", out.display());
    wrk.create_from_string(
        "mid.sql",
        &format!("{copy};\nSELECT COUNT(*) AS n FROM t;\n"),
    );
    wrk.create_from_string(
        "macro.sql",
        &format!(
            "CREATE MACRO m() AS TABLE (SELECT name FROM t);\nCOPY (SELECT * FROM m()) TO \
             '{}';\nSELECT 1 AS one;\n",
            out.display()
        ),
    );

    for sql in [copy.as_str(), "mid.sql", "macro.sql"] {
        let mut cmd = wrk.command("sqlp");
        cmd.env("QSV_SQL_DISABLE_FILE_WRITES", "1")
            .arg("t.csv")
            .arg(sql);
        let stderr = wrk.output_stderr(&mut cmd);
        assert!(
            stderr.contains("writing files is disabled by QSV_SQL_DISABLE_FILE_WRITES"),
            "{sql}: {stderr}"
        );
        assert!(!out.exists(), "{sql}: COPY wrote {}", out.display());
    }

    // reading files is unaffected
    let mut cmd = wrk.command("sqlp");
    cmd.env("QSV_SQL_DISABLE_FILE_WRITES", "1")
        .arg("t.csv")
        .arg("SELECT COUNT(*) AS n FROM read_csv('t.csv')");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["n"], svec!["5"]]);
}

#[test]
fn sqlp_copy_to_disabled_envvar_survives_dotenv() {
    // load_dotenv overrides the environment, so a .env in the working directory could undo
    // the switch the MCP server set. It may turn it on, never off.
    let wrk = Workdir::new("sqlp_copy_to_disabled_envvar_survives_dotenv");
    sides_fixture(&wrk);
    wrk.create_from_string(".env", "QSV_SQL_DISABLE_FILE_WRITES=0\n");
    let out = wrk.path("copied.csv");

    // QSV_DOTENV_PATH (e.g. <NONE>) would skip the .env this test depends on
    let mut cmd = wrk.command("sqlp");
    cmd.env_remove("QSV_DOTENV_PATH")
        .env("QSV_SQL_DISABLE_FILE_WRITES", "1")
        .arg("t.csv")
        .arg(format!("COPY (SELECT name FROM t) TO '{}'", out.display()));
    let stderr = wrk.output_stderr(&mut cmd);
    assert!(
        stderr.contains("writing files is disabled by QSV_SQL_DISABLE_FILE_WRITES"),
        "{stderr}"
    );
    assert!(!out.exists(), "COPY wrote {}", out.display());

    // set in .env alone, it still turns writes off
    wrk.create_from_string(".env", "QSV_SQL_DISABLE_FILE_WRITES=1\n");
    let mut cmd = wrk.command("sqlp");
    cmd.env_remove("QSV_DOTENV_PATH")
        .env_remove("QSV_SQL_DISABLE_FILE_WRITES")
        .arg("t.csv")
        .arg(format!("COPY (SELECT name FROM t) TO '{}'", out.display()));
    let stderr = wrk.output_stderr(&mut cmd);
    assert!(
        stderr.contains("writing files is disabled by QSV_SQL_DISABLE_FILE_WRITES"),
        "{stderr}"
    );
    assert!(!out.exists(), "COPY wrote {}", out.display());
}

#[test]
fn sqlp_range_frame_with_offset() {
    // pola-rs/polars#30849: RANGE frames with an offset, enabled by polars'
    // `rolling_window_by` feature (2d9938d: "... window frame ... is not supported").
    let wrk = Workdir::new("sqlp_range_frame_with_offset");
    sides_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg(
        "SELECT name, qty, SUM(qty) OVER (ORDER BY qty RANGE BETWEEN 3 PRECEDING AND CURRENT ROW) \
         AS w FROM t ORDER BY qty",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["name", "qty", "w"],
            svec!["erin", "1", "1"],
            svec!["dave", "3", "4"],
            svec!["bob", "4", "8"],
            svec!["carol", "7", "11"],
            svec!["alice", "10", "17"],
        ]
    );
}

#[test]
fn sqlp_delete_changes_table() {
    // pola-rs/polars#30869 (fix!): DELETE changes the registered table. On 2d9938d a later
    // statement still saw the deleted rows (COUNT was 5).
    let wrk = Workdir::new("sqlp_delete_changes_table");
    sides_fixture(&wrk);
    wrk.create_from_string(
        "del.sql",
        "DELETE FROM t WHERE side = 'sell';\nSELECT COUNT(*) AS n FROM t;\n",
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg("del.sql");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["n"], svec!["3"]]);
}

#[test]
fn sqlp_null_length_and_null_string_args() {
    // pola-rs/polars#30934: a NULL length makes LEFT and SUBSTRING NULL (2d9938d: LEFT
    // returned the whole string). pola-rs/polars#30936: SPLIT_PART of NULL is NULL.
    let wrk = Workdir::new("sqlp_null_length_and_null_string_args");
    sides_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg(
        "SELECT name, LEFT(name, CASE WHEN side = 'buy' THEN 2 END) AS l, SUBSTRING(name, 1, CASE \
         WHEN side = 'buy' THEN 2 END) AS sb, SPLIT_PART(CASE WHEN side = 'buy' THEN s END, 'd', \
         1) AS sp FROM t ORDER BY name",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["name", "l", "sb", "sp"],
            svec!["alice", "al", "al", "abc123"],
            svec!["bob", "", "", ""],
            svec!["carol", "ca", "ca", "no "],
            svec!["dave", "", "", ""],
            svec!["erin", "er", "er", "7up8"],
        ]
    );
}

#[test]
fn sqlp_repeated_expression_renamed() {
    // pola-rs/polars#30949: a repeated unaliased expression gets a `:1` suffix
    // (2d9938d: "projections contained duplicate output name").
    let wrk = Workdir::new("sqlp_repeated_expression_renamed");
    sides_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv")
        .arg("SELECT qty + 1, qty + 1 FROM t ORDER BY 1 LIMIT 2");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![svec!["qty", "qty:1"], svec!["2", "2"], svec!["4", "4"]]
    );
}

#[test]
fn sqlp_select_alias_reuse() {
    // pola-rs/polars#30819: a SELECT alias can be used later in the same SELECT
    // (2d9938d: "unable to find column \"dbl\"").
    let wrk = Workdir::new("sqlp_select_alias_reuse");
    sides_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv")
        .arg("SELECT qty * 2 AS dbl, dbl + 1 AS dbl1 FROM t ORDER BY dbl LIMIT 2");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![svec!["dbl", "dbl1"], svec!["2", "3"], svec!["6", "7"]]
    );
}

#[test]
fn sqlp_pivot_unpivot() {
    // pola-rs/polars#30799 added PIVOT and UNPIVOT (2d9938d: "not yet implemented").
    let wrk = Workdir::new("sqlp_pivot_unpivot");
    sides_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg(
        "SELECT name, buy, sell FROM (SELECT name, side, qty FROM t) PIVOT (SUM(qty) FOR side IN \
         ('buy', 'sell')) ORDER BY name",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["name", "buy", "sell"],
            svec!["alice", "10", ""],
            svec!["bob", "", "4"],
            svec!["carol", "7", ""],
            svec!["dave", "", "3"],
            svec!["erin", "1", ""],
        ]
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg(
        "SELECT name, k, v FROM (SELECT name, CAST(qty AS VARCHAR) AS qty, s FROM t WHERE name < \
         'c') UNPIVOT (v FOR k IN (qty, s)) ORDER BY name, k",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["name", "k", "v"],
            svec!["alice", "qty", "10"],
            svec!["alice", "s", "abc123def"],
            svec!["bob", "qty", "4"],
            svec!["bob", "s", "x9y"],
        ]
    );
}

#[test]
fn sqlp_new_functions_93d31f0() {
    // New SQL functions, all "unsupported function" on 2d9938d: MAKE_DATE (#30828), CHR
    // (#30826), DATE_DIFF (#30833), TYPEOF and TO_CHAR (#30809), PRINTF and FORMAT (#30835;
    // FORMAT takes `{}` placeholders), and CAST AS CATEGORICAL (#30801).
    let wrk = Workdir::new("sqlp_new_functions_93d31f0");
    sides_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg(
        "SELECT MAKE_DATE(2024, 2, 29) AS md, CHR(65) AS c, DATE_DIFF('day', DATE '2024-01-01', \
         DATE '2024-03-01') AS dd, TYPEOF(1) AS ty, TO_CHAR(DATE '2024-03-01', 'YYYY/MM/DD') AS \
         tc, PRINTF('%05d', 42) AS pf, FORMAT('{}-{}', 'a', 'b') AS f",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["md", "c", "dd", "ty", "tc", "pf", "f"],
            svec![
                "2024-02-29",
                "A",
                "60",
                "INTEGER",
                "2024/03/01",
                "00042",
                "a-b"
            ],
        ]
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv")
        .arg("SELECT CAST(side AS CATEGORICAL) AS c, COUNT(*) AS n FROM t GROUP BY c ORDER BY c");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![svec!["c", "n"], svec!["buy", "3"], svec!["sell", "2"]]
    );
}

// Polars SQL behavior changed between 93d31f0 and 08b2814.

fn strings_fixture(wrk: &Workdir) {
    wrk.create(
        "s.csv",
        vec![
            svec!["i", "s"],
            svec!["1", "héllo wörld"],
            svec!["2", "abc"],
            svec!["3", ""],
        ],
    );
}

#[test]
fn sqlp_strpos_counts_characters() {
    // pola-rs/polars#31026 (fix!): STRPOS returns a character position. On 93d31f0 it was a
    // byte offset, so the multi-byte `é` before the `w` made it 8.
    let wrk = Workdir::new("sqlp_strpos_counts_characters");
    strings_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("s.csv")
        .arg("SELECT STRPOS(s, 'w') AS p FROM s WHERE i < 3 ORDER BY i");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["p"], svec!["7"], svec!["0"]]);
}

#[test]
fn sqlp_replace_empty_pattern_and_left_right_null() {
    // pola-rs/polars#31039: REPLACE with an empty pattern leaves the string unchanged. On 93d31f0
    // it put the replacement between every character ("XaXbXcX").
    let wrk = Workdir::new("sqlp_replace_empty_pattern_and_left_right_null");
    strings_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("s.csv")
        .arg("SELECT REPLACE(s, '', 'X') AS r FROM s WHERE i = 2");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["r"], svec!["abc"]]);

    // pola-rs/polars#30941: LEFT and RIGHT with a zero count return NULL on NULL input. On
    // 93d31f0 they returned the empty string, written as `""`.
    let mut cmd = wrk.command("sqlp");
    cmd.arg("s.csv")
        .arg("SELECT LEFT(NULL, 0) AS l, RIGHT(NULL, 0) AS r");
    let got: String = wrk.stdout_on_success(&mut cmd);
    assert_eq!(got, "l,r\n,");
}

#[test]
fn sqlp_aggregate_in_where_errors() {
    // pola-rs/polars#31004: an aggregate in WHERE is refused. On 93d31f0, `WHERE SUM(i) > 3`
    // returned every row without an error.
    let wrk = Workdir::new("sqlp_aggregate_in_where_errors");
    strings_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("s.csv").arg("SELECT i FROM s WHERE SUM(i) > 3");
    let stderr = wrk.output_stderr(&mut cmd);
    assert!(
        stderr.contains("aggregate functions are not allowed in WHERE"),
        "{stderr}"
    );
}

#[test]
fn sqlp_unnest_empty_list_returns_no_rows() {
    // pola-rs/polars#30996: UNNEST of an empty list returns no rows. On 93d31f0 it returned one
    // NULL row.
    let wrk = Workdir::new("sqlp_unnest_empty_list_returns_no_rows");
    strings_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("s.csv")
        .arg("SELECT COUNT(*) AS n FROM (SELECT UNNEST([]) AS x)");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["n"], svec!["0"]]);
}

#[test]
fn sqlp_join_date_with_timestamp() {
    // pola-rs/polars#31053: join keys of a date and a timestamp are cast to their common type.
    // On 93d31f0 the join failed with "datatypes of join keys don't match".
    let wrk = Workdir::new("sqlp_join_date_with_timestamp");
    wrk.create(
        "dates.csv",
        vec![
            svec!["d", "ts"],
            svec!["2024-01-01", "2024-01-01 00:00:00"],
            svec!["2024-01-02", "2024-01-02 12:00:00"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("dates.csv").arg(
        "SELECT a.d FROM (SELECT CAST(d AS DATE) AS d FROM dates) a JOIN (SELECT CAST(ts AS \
         TIMESTAMP) AS ts FROM dates) b ON a.d = b.ts ORDER BY 1",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["d"], svec!["2024-01-01"]]);
}

#[test]
fn sqlp_insert_update_change_table_not_file() {
    // pola-rs/polars#30958: INSERT and UPDATE work on registered tables. They change the table
    // for the statements after them, never the input file, so they run under
    // QSV_SQL_DISABLE_FILE_WRITES too.
    let wrk = Workdir::new("sqlp_insert_update_change_table_not_file");
    wrk.create(
        "u.csv",
        vec![svec!["k", "v"], svec!["a", "10"], svec!["b", "20"]],
    );
    wrk.create_from_string(
        "iu.sql",
        "INSERT INTO u VALUES ('z', 99);\nUPDATE u SET v = 0 WHERE k = 'a';\nSELECT * FROM u \
         ORDER BY k;\n",
    );
    let before = wrk.read_to_string("u.csv").unwrap();

    let mut cmd = wrk.command("sqlp");
    cmd.env("QSV_SQL_DISABLE_FILE_WRITES", "1")
        .arg("u.csv")
        .arg("iu.sql");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["k", "v"],
            svec!["a", "0"],
            svec!["b", "20"],
            svec!["z", "99"],
        ]
    );
    assert_eq!(wrk.read_to_string("u.csv").unwrap(), before);
}

#[test]
fn sqlp_copy_from_appends_rows() {
    // pola-rs/polars#30975: COPY <table> FROM '<file>' appends the file's rows to the table, as
    // in Postgres (a header row is data unless the HEADER option is given). It reads files,
    // which QSV_SQL_DISABLE_FILE_WRITES does not block (read_csv() already could).
    let wrk = Workdir::new("sqlp_copy_from_appends_rows");
    wrk.create(
        "u.csv",
        vec![svec!["k", "v"], svec!["a", "10"], svec!["b", "20"]],
    );
    wrk.create("more.csv", vec![svec!["k", "v"], svec!["c", "30"]]);
    wrk.create_from_string(
        "cf.sql",
        "COPY u FROM 'more.csv' (HEADER true);\nSELECT * FROM u ORDER BY k;\n",
    );
    let before = wrk.read_to_string("u.csv").unwrap();

    let mut cmd = wrk.command("sqlp");
    cmd.env("QSV_SQL_DISABLE_FILE_WRITES", "1")
        .arg("u.csv")
        .arg("cf.sql");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["k", "v"],
            svec!["a", "10"],
            svec!["b", "20"],
            svec!["c", "30"],
        ]
    );
    assert_eq!(wrk.read_to_string("u.csv").unwrap(), before);
}

#[test]
fn sqlp_new_sql_08b2814() {
    // New SQL, all errors on 93d31f0: REGEXP_SUBSTR and JSON_EXTRACT_PATH_TEXT (#31003),
    // UNNEST ... WITH ORDINALITY (#31017), window frames that end before the current row
    // (#31022), and SHOW FUNCTIONS (#31002).
    let wrk = Workdir::new("sqlp_new_sql_08b2814");
    strings_fixture(&wrk);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("s.csv").arg(
        "SELECT REGEXP_SUBSTR('héllo wörld', '[a-z]+') AS r, \
         JSON_EXTRACT_PATH_TEXT('{\"a\":{\"b\":1}}', 'a', 'b') AS j",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["r", "j"], svec!["h", "1"]]);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("s.csv")
        .arg("SELECT x, o FROM UNNEST([10, 20]) WITH ORDINALITY AS u(x, o)");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![svec!["x", "o"], svec!["10", "1"], svec!["20", "2"]]
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("s.csv").arg(
        "SELECT i, SUM(i) OVER (ORDER BY i ROWS BETWEEN 2 PRECEDING AND 1 PRECEDING) AS w FROM s \
         ORDER BY i",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["i", "w"],
            svec!["1", ""],
            svec!["2", "1"],
            svec!["3", "3"],
        ]
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("s.csv").arg("SHOW FUNCTIONS");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert!(
        got.iter()
            .any(|r| r.first().is_some_and(|n| n == "regexp_substr")),
        "{got:?}"
    );
}

// ---------------------------------------------------------------------------
// sqlp --streaming writes the result batch by batch (csv, jsonl, parquet, arrow).
// ---------------------------------------------------------------------------

fn streaming_fixture(wrk: &Workdir, bad_last_row: bool) {
    let mut data = String::with_capacity(12_000_000);
    data.push_str("a,b,d,s,dt\n");
    for i in 0..250_000_u32 {
        let d = if i % 5 == 0 {
            String::new()
        } else {
            i.to_string()
        };
        // a nullable string column and a date column, the types most likely to differ
        // between the batched writers and the collect path
        let s = if i % 3 == 0 {
            String::new()
        } else {
            format!("s{}", i % 1000)
        };
        data.push_str(&format!(
            "{i},{}.5,{d},{s},2024-{:02}-{:02}\n",
            i % 7,
            i % 12 + 1,
            i % 28 + 1
        ));
    }
    if bad_last_row {
        data.push_str("oops,1.5,1,x,2024-01-01\n");
    }
    wrk.create_from_string("t.csv", &data);
}

const STREAMING_QUERY: &str =
    "SELECT a, b * 1.1 AS b, d, s, CAST(dt AS DATE) AS dt FROM t ORDER BY b DESC, a";

#[test]
fn sqlp_streaming_csv_matches_collect() {
    let wrk = Workdir::new("sqlp_streaming_csv_matches_collect");
    streaming_fixture(&wrk, false);

    let run = |streaming: bool| {
        let mut cmd = wrk.command("sqlp");
        cmd.arg("t.csv")
            .args([
                "--float-precision",
                "3",
                "--wnull-value",
                "NULL",
                "--date-format",
                "%d/%m/%Y",
            ])
            .arg(STREAMING_QUERY);
        if streaming {
            cmd.arg("--streaming");
        }
        wrk.stdout_and_stderr_on_success::<String>(&mut cmd)
    };
    let (collected, collected_shape) = run(false);
    let (streamed, streamed_shape) = run(true);

    // ORDER BY holds across batches, and the header is written once
    assert_eq!(streamed, collected);
    assert_eq!(streamed.matches("a,b,d,s,dt").count(), 1);
    assert!(streamed.contains("NULL"));
    // --date-format reached the batched writer
    assert!(streamed.contains(",15/03/2024"), "dates not formatted");
    assert_eq!(streamed_shape.trim(), "(250000, 5)");
    assert_eq!(streamed_shape, collected_shape);
}

#[test]
fn sqlp_streaming_jsonl_matches_collect() {
    let wrk = Workdir::new("sqlp_streaming_jsonl_matches_collect");
    streaming_fixture(&wrk, false);

    let run = |streaming: bool| {
        let mut cmd = wrk.command("sqlp");
        cmd.arg("t.csv")
            .args(["--format", "jsonl"])
            .arg(STREAMING_QUERY);
        if streaming {
            cmd.arg("--streaming");
        }
        wrk.stdout_on_success::<String>(&mut cmd)
    };
    assert_eq!(run(true), run(false));
}

#[test]
fn sqlp_streaming_parquet_and_arrow_round_trip() {
    let wrk = Workdir::new("sqlp_streaming_parquet_and_arrow_round_trip");
    streaming_fixture(&wrk, false);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg(STREAMING_QUERY);
    let expected: String = wrk.stdout_on_success(&mut cmd);

    for (format, read_fn) in [("parquet", "read_parquet"), ("arrow", "read_ipc")] {
        let out = format!("out.{format}");
        let mut cmd = wrk.command("sqlp");
        cmd.arg("t.csv")
            .args(["--streaming", "--format", format, "-o", &out])
            .arg(STREAMING_QUERY);
        let shape = wrk.stderr_on_success(&mut cmd);
        assert_eq!(shape.trim(), "(250000, 5)", "{format}");

        // dtypes survive too, not just the printed values: s stays a string, dt a date
        let mut cmd = wrk.command("sqlp");
        cmd.arg("SKIP_INPUT").arg(format!(
            "SELECT COUNT(s) AS n_s, MIN(dt) + 1 AS dt_plus_1 FROM {read_fn}('{out}')"
        ));
        let got: String = wrk.stdout_on_success(&mut cmd);
        assert_eq!(got, "n_s,dt_plus_1\n166666,2024-01-02", "{format}");

        let mut cmd = wrk.command("sqlp");
        cmd.arg("SKIP_INPUT")
            .arg(format!("SELECT * FROM {read_fn}('{out}')"));
        let got: String = wrk.stdout_on_success(&mut cmd);
        assert_eq!(got, expected, "{format}");
    }
}

#[test]
fn sqlp_streaming_json_and_avro_still_collect() {
    // JSON (a single array) and Avro have no batched writer, so --streaming collects first.
    let wrk = Workdir::new("sqlp_streaming_json_and_avro_still_collect");
    wrk.create(
        "t.csv",
        vec![svec!["a", "b"], svec!["1", "x"], svec!["2", "y"]],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv")
        .args(["--streaming", "--format", "json"])
        .arg("SELECT * FROM t ORDER BY a");
    let got: String = wrk.stdout_on_success(&mut cmd);
    assert_eq!(got, r#"[{"a":1,"b":"x"},{"a":2,"b":"y"}]"#);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv")
        .args(["--streaming", "--format", "avro", "-o", "out.avro"])
        .arg("SELECT * FROM t");
    let shape = wrk.stderr_on_success(&mut cmd);
    assert_eq!(shape.trim(), "(2, 2)");
    assert!(wrk.path("out.avro").metadata().unwrap().len() > 0);
}

fn assert_is_avro(wrk: &Workdir, file: &str) {
    let bytes = std::fs::read(wrk.path(file)).unwrap();
    assert!(bytes.starts_with(b"Obj\x01"), "{file} is not an Avro file");
}

#[test]
fn sqlp_avro_after_cache_schema() {
    // #5020: --cache-schema types non-negative integer columns as UInt8..UInt64, which Polars'
    // Avro writer doesn't implement, so every later Avro export of the file failed.
    let wrk = Workdir::new("sqlp_avro_after_cache_schema");
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "small", "name"],
            svec!["100000", "1", "a"],
            svec!["200000", "2", "b"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv")
        .arg("--cache-schema")
        .arg("SELECT * FROM data");
    wrk.assert_success(&mut cmd);
    assert!(wrk.path("data.csv.pschema.json").exists());

    let mut cmd = wrk.command("sqlp");
    cmd.arg("data.csv")
        .args(["--format", "avro", "-o", "out.avro"])
        .arg("SELECT * FROM data");
    let shape = wrk.stderr_on_success(&mut cmd);
    assert_eq!(shape.trim(), "(2, 3)");
    assert_is_avro(&wrk, "out.avro");
}

#[test]
fn sqlp_avro_writes_types_its_writer_lacks() {
    // #5020: each of these failed the whole write with "not yet implemented: write ... to avro".
    // Their converted values are checked by the round-trip unit tests in src/cmd/sqlp.rs.
    let wrk = Workdir::new("sqlp_avro_writes_types_its_writer_lacks");
    wrk.create(
        "x.csv",
        vec![
            svec!["i", "d", "ts", "t"],
            svec!["5", "2024-01-02", "2024-01-02 03:04:05", "03:04:05.25"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("x.csv")
        .args(["--format", "avro", "-o", "out.avro"])
        .arg(
            "SELECT CAST(i AS TINYINT) AS i8, CAST(i AS SMALLINT) AS i16, CAST(i AS UTINYINT) AS \
             u8, CAST(i AS USMALLINT) AS u16, CAST(i AS UINT) AS u32, CAST(i AS UBIGINT) AS u64, \
             CAST(t AS TIME) AS tm, CAST(ts AS TIMESTAMP) - CAST(d AS TIMESTAMP) AS dur, CAST(ts \
             AS TIMESTAMPTZ) AS tstz, CAST(ts AS TIMESTAMP(9)) AS tsns FROM x",
        );
    let shape = wrk.stderr_on_success(&mut cmd);
    assert_eq!(shape.trim(), "(1, 10)");
    assert_is_avro(&wrk, "out.avro");
}

#[test]
fn sqlp_avro_ubigint_above_i64_max_errors() {
    // Avro's largest integer is a signed 64-bit long: an out-of-range UBIGINT must fail and
    // name its column, not wrap around.
    let wrk = Workdir::new("sqlp_avro_ubigint_above_i64_max_errors");
    wrk.create("x.csv", vec![svec!["a"], svec!["1"]]);

    // From a literal: the CSV reader would infer an Int64 column and fail on 2^64-1 itself.
    let mut cmd = wrk.command("sqlp");
    cmd.arg("x.csv")
        .args(["--format", "avro", "-o", "out.avro"])
        .arg("SELECT CAST('18446744073709551615' AS UBIGINT) AS big FROM x");
    let err = wrk.stderr_on_error(&mut cmd);
    assert!(
        err.contains("can't write column 'big' to Avro: u64 as i64"),
        "{err}"
    );
}

#[test]
fn sqlp_streaming_empty_result_writes_header() {
    let wrk = Workdir::new("sqlp_streaming_empty_result_writes_header");
    wrk.create("t.csv", vec![svec!["a", "b"], svec!["1", "x"]]);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv")
        .arg("--streaming")
        .arg("SELECT a, b FROM t WHERE a > 99");
    let (got, shape) = wrk.stdout_and_stderr_on_success::<String>(&mut cmd);
    assert_eq!(got, "a,b");
    assert_eq!(shape.trim(), "(0, 2)");
}

#[test]
fn sqlp_streaming_bom_written_once() {
    let wrk = Workdir::new("sqlp_streaming_bom_written_once");
    streaming_fixture(&wrk, false);

    let mut cmd = wrk.command("sqlp");
    cmd.env("QSV_OUTPUT_BOM", "1")
        .arg("t.csv")
        .args(["--streaming", "-o", "out.csv"])
        .arg("SELECT a FROM t");
    wrk.assert_success(&mut cmd);

    let bytes = std::fs::read(wrk.path("out.csv")).unwrap();
    let bom = [0xEF_u8, 0xBB, 0xBF];
    assert!(bytes.starts_with(&bom));
    assert_eq!(bytes.windows(3).filter(|w| *w == bom).count(), 1);
}

#[test]
fn sqlp_streaming_failure_keeps_existing_output() {
    // Streaming writes rows before the query finishes. A query that fails part-way must not
    // leave a truncated --output that looks complete: the old file stays, and no temp is left.
    let wrk = Workdir::new("sqlp_streaming_failure_keeps_existing_output");
    streaming_fixture(&wrk, true);
    wrk.create_from_string("out.csv", "ORIGINAL\n");

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv")
        .args(["--streaming", "--infer-len", "1000", "-o", "out.csv"])
        .arg("SELECT a, d FROM t");
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(stderr.contains("could not parse `oops`"), "{stderr}");

    assert_eq!(wrk.read_to_string("out.csv").unwrap(), "ORIGINAL\n");
    let leftovers: Vec<_> = std::fs::read_dir(wrk.path(""))
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|name| name.starts_with(".qsv-stream-"))
        .collect();
    assert!(
        leftovers.is_empty(),
        "temp files left behind: {leftovers:?}"
    );
}

#[cfg(unix)]
#[test]
fn sqlp_streaming_output_keeps_existing_mode() {
    // An existing --output is overwritten in place, as File::create does: same inode, so the
    // same owner, group and mode. Renaming a staged temp over it would hand it the temp's
    // group (on macOS, the directory's), exposing a 0640 file to a different group.
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    let wrk = Workdir::new("sqlp_streaming_output_keeps_existing_mode");
    wrk.create("t.csv", vec![svec!["a"], svec!["1"]]);
    wrk.create_from_string("out.csv", "ORIGINAL\n");
    std::fs::set_permissions(wrk.path("out.csv"), std::fs::Permissions::from_mode(0o640)).unwrap();
    let before = wrk.path("out.csv").metadata().unwrap();

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv")
        .args(["--streaming", "-o", "out.csv"])
        .arg("SELECT a FROM t");
    wrk.assert_success(&mut cmd);

    assert_eq!(wrk.read_to_string("out.csv").unwrap(), "a\n1\n");
    let after = wrk.path("out.csv").metadata().unwrap();
    assert_eq!(after.permissions().mode() & 0o777, 0o640);
    assert_eq!(
        after.ino(),
        before.ino(),
        "output was replaced, not overwritten"
    );
    assert_eq!(after.gid(), before.gid());
}

#[cfg(unix)]
#[test]
fn sqlp_streaming_output_through_symlink() {
    // -o pointing at a symlink writes the link's target and leaves the link in place.
    let wrk = Workdir::new("sqlp_streaming_output_through_symlink");
    wrk.create("t.csv", vec![svec!["a"], svec!["1"]]);
    wrk.create_from_string("target.csv", "ORIGINAL\n");
    std::os::unix::fs::symlink("target.csv", wrk.path("link.csv")).unwrap();

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv")
        .args(["--streaming", "-o", "link.csv"])
        .arg("SELECT a FROM t");
    wrk.assert_success(&mut cmd);

    assert!(
        wrk.path("link.csv")
            .symlink_metadata()
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(wrk.read_to_string("target.csv").unwrap(), "a\n1\n");
}

#[cfg(unix)]
#[test]
fn sqlp_streaming_new_output_gets_default_mode() {
    // A new --output gets the mode a newly created file gets in its directory, not the
    // owner-only mode of the staged temp.
    use std::os::unix::fs::PermissionsExt;

    let wrk = Workdir::new("sqlp_streaming_new_output_gets_default_mode");
    wrk.create("t.csv", vec![svec!["a"], svec!["1"]]);
    let reference = std::fs::File::create(wrk.path("reference.txt")).unwrap();
    let default_mode = reference.metadata().unwrap().permissions().mode() & 0o777;

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv")
        .args(["--streaming", "-o", "new.csv"])
        .arg("SELECT a FROM t");
    wrk.assert_success(&mut cmd);

    assert_eq!(wrk.read_to_string("new.csv").unwrap(), "a\n1\n");
    let mode = wrk.path("new.csv").metadata().unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, default_mode);
}

#[test]
fn sqlp_low_memory_flag_removed() {
    // --low-memory had no effect on Polars' streaming engine, so it was removed.
    let wrk = Workdir::new("sqlp_low_memory_flag_removed");
    wrk.create("t.csv", vec![svec!["a"], svec!["1"]]);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg("--low-memory").arg("SELECT a FROM t");
    wrk.assert_err(&mut cmd);
}

#[test]
fn sqlp_explain_uses_polars_default_optimizations() {
    // sqlp now starts from Polars' default OptFlags (SORT_COLLAPSE, CHECK_ORDER_OBSERVE, ...),
    // the same ones a deferred query runs with, so EXPLAIN shows the plan that actually runs:
    // the inner ORDER BY a, overridden by the outer ORDER BY b, is dropped.
    let wrk = Workdir::new("sqlp_explain_uses_polars_default_optimizations");
    wrk.create(
        "o.csv",
        vec![svec!["a", "b"], svec!["1", "x"], svec!["2", "y"]],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("o.csv")
        .arg("EXPLAIN SELECT a, b FROM (SELECT * FROM o ORDER BY a) AS s ORDER BY b");
    let plan: String = wrk.stdout_on_success(&mut cmd);
    assert_eq!(plan.matches("SORT BY").count(), 1, "{plan}");
}

// A qsv subprocess (e.g. one describegpt runs) gets the parent's stdin spool in
// QSV_STDIN_SPOOL; sqlp must read that file with stdin's delimiter, not the comma its `.csv`
// name implies (roborev 5829).
#[test]
fn sqlp_inherited_stdin_spool_default_delimiter_env() {
    let wrk = Workdir::new("sqlp_inherited_stdin_spool_default_delimiter_env");
    std::fs::create_dir_all(wrk.path("spool")).unwrap();
    let spool = wrk.path("spool").join("stdin.csv");
    std::fs::write(&spool, "a|b\n1|x\n").unwrap();
    let spool = spool.canonicalize().unwrap();

    let mut cmd = wrk.command("sqlp");
    cmd.env("QSV_STDIN_SPOOL", &spool)
        .env("QSV_DEFAULT_DELIMITER", "|")
        .arg(&spool)
        .arg("select b from stdin");
    let got: String = wrk.stdout(&mut cmd);
    assert_eq!(got, "b\nx");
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
fn sqlp_sniff_preamble_skips_preamble_rows() {
    let wrk = Workdir::new("sqlp_sniff_preamble_skips_preamble_rows");
    wrk.create_from_string("p.csv", &preamble_csv());
    let mut cmd = wrk.command("sqlp");
    cmd.env("QSV_SNIFF_PREAMBLE", "1")
        .arg("p.csv")
        .arg("select count(*) as n, sum(amount) as total from p");
    let got: String = wrk.stdout(&mut cmd);
    assert_eq!(got, "n,total\n40,8200");
}

// a preamble with a blank line in it: the sniffer counts 2 rows (as the CSV reader skips empty
// lines), but they take up 3 lines
fn blank_line_preamble_csv() -> String {
    let mut csv = String::from("Report\n\nNotes here\nid,name,amount\n");
    for i in 1..=40 {
        csv.push_str(&format!("{i},n{i},{}\n", i * 10));
    }
    csv
}

#[test]
fn sqlp_sniff_preamble_with_a_blank_line() {
    let wrk = Workdir::new("sqlp_sniff_preamble_with_a_blank_line");
    wrk.create_from_string("p.csv", &blank_line_preamble_csv());
    let mut cmd = wrk.command("sqlp");
    cmd.env("QSV_SNIFF_PREAMBLE", "1")
        .arg("p.csv")
        .arg("select count(*) as n, sum(amount) as total from p");
    let got: String = wrk.stdout(&mut cmd);
    assert_eq!(got, "n,total\n40,8200");
}

#[test]
fn sqlp_cache_schema_sniff_preamble_keeps_its_own_schema() {
    // a cached schema of the file as stored describes another header than the rows past the
    // preamble, so under QSV_SNIFF_PREAMBLE sqlp uses (and writes) its own .skip<N> schema
    let wrk = Workdir::new("sqlp_cache_schema_sniff_preamble_keeps_its_own_schema");
    wrk.create_from_string("p.csv", &preamble_csv());
    let unskipped = r#"{"fields": {"Report generated 2026-10-24": "String"}, "metadata": null}"#;
    wrk.create_from_string("p.csv.pschema.json", unskipped);

    let mut cmd = wrk.command("sqlp");
    cmd.env("QSV_SNIFF_PREAMBLE", "1")
        .args(["--cache-schema", "p.csv"])
        .arg("select count(*) as n, sum(amount) as total from p");
    let got: String = wrk.stdout(&mut cmd);
    assert_eq!(got, "n,total\n40,8200");
    assert!(wrk.path("p.csv.skip2.pschema.json").exists());
    assert_eq!(
        std::fs::read_to_string(wrk.path("p.csv.pschema.json")).unwrap(),
        unskipped
    );
}

// Polars SQL behavior changed between 08b2814 (py-2.2.0) and 4ba28fb.

#[test]
fn sqlp_cast_string_to_date_reads_year_first_only() {
    // pola-rs/polars#31082: a SQL cast of a string to DATE reads only year-first dates. On
    // py-2.2.0 the format was guessed from the column's first value, so `3/5/2024` came back
    // as 2024-05-03 and the year-first rows after it were NULL.
    let wrk = Workdir::new("sqlp_cast_string_to_date_reads_year_first_only");
    wrk.create(
        "d.csv",
        vec![
            svec!["d"],
            svec!["3/5/2024"],
            svec!["2024-03-05"],
            svec!["2024/3/5"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("d.csv")
        .arg("SELECT d, TRY_CAST(d AS DATE) AS td FROM d");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["d", "td"],
            svec!["3/5/2024", ""],
            svec!["2024-03-05", "2024-03-05"],
            svec!["2024/3/5", "2024-03-05"],
        ]
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("d.csv").arg("SELECT CAST('3/5/2024' AS DATE) AS x");
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(
        stderr.contains("a cast reads a date with the year first"),
        "unexpected stderr: {stderr}"
    );

    // TIMESTAMP too: on py-2.2.0 this gave 2024-05-03T10:30:00 and a NULL for the ISO row.
    wrk.create(
        "ts.csv",
        vec![
            svec!["ts"],
            svec!["3/5/2024 10:30:00"],
            svec!["2024-03-05 10:30:00"],
        ],
    );
    let mut cmd = wrk.command("sqlp");
    cmd.arg("ts.csv")
        .arg("SELECT ts, TRY_CAST(ts AS TIMESTAMP) AS t FROM ts");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["ts", "t"],
            svec!["3/5/2024 10:30:00", ""],
            svec!["2024-03-05 10:30:00", "2024-03-05T10:30:00.000000"],
        ]
    );

    // a format still reads it
    let mut cmd = wrk.command("sqlp");
    cmd.arg("d.csv")
        .arg("SELECT STRPTIME('3/5/2024', '%d/%m/%Y') AS x");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got[1][0].get(..10), Some("2024-05-03"));
}

#[test]
fn sqlp_version_function() {
    // pola-rs/polars#31077 added SQL `version()`, the Polars crate version.
    let wrk = Workdir::new("sqlp_version_function");
    wrk.create("t.csv", vec![svec!["a"], svec!["1"]]);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg("SELECT version() AS v");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got[0], svec!["v"]);
    let parts: Vec<&str> = got[1][0].split('.').collect();
    assert_eq!(parts.len(), 3, "not a x.y.z version: {:?}", got[1][0]);
    assert!(
        parts.iter().all(|p| p.parse::<u32>().is_ok()),
        "not a x.y.z version: {:?}",
        got[1][0]
    );
}

#[test]
fn sqlp_refuses_jsonl_input() {
    // #5126: an input table is read with the CSV reader, so a JSONL file's first line became
    // the header and COUNT(*) was one short. sqlp now refuses it and points to read_ndjson().
    let wrk = Workdir::new("sqlp_refuses_jsonl_input");
    let jsonl = "{\"id\": 1, \"v\": \"a\"}\n{\"id\": 2, \"v\": \"b\"}\n{\"id\": 3, \"v\": \"c\"}\n";
    wrk.create_from_string("s.jsonl", jsonl);
    wrk.create_from_string("s2.NDJSON", jsonl);
    wrk.create("k.csv", vec![svec!["id"], svec!["1"]]);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("s.jsonl").arg("SELECT COUNT(*) AS n FROM s");
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(
        stderr.contains("s.jsonl is a JSONL/NDJSON file")
            && stderr.contains("read_ndjson('s.jsonl')"),
        "unexpected stderr: {stderr}"
    );

    // any position, any case of the extension
    let mut cmd = wrk.command("sqlp");
    cmd.arg("k.csv").arg("s2.NDJSON").arg("SELECT 1 AS x");
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(
        stderr.contains("s2.NDJSON is a JSONL/NDJSON file"),
        "unexpected stderr: {stderr}"
    );

    // a Snappy-compressed JSONL is refused by its name, before it is decompressed
    wrk.create_from_string("s3.jsonl.sz", "not read");
    let mut cmd = wrk.command("sqlp");
    cmd.arg("s3.jsonl.sz").arg("SELECT 1 AS x");
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(
        stderr.contains("s3.jsonl.sz is a JSONL/NDJSON file")
            && stderr.contains("Decompress it first")
            && stderr.contains("read_ndjson('s3.jsonl')"),
        "unexpected stderr: {stderr}"
    );

    // a directory that only carries a JSONL-looking name is expanded, not refused
    std::fs::create_dir(wrk.path("batch.jsonl")).unwrap();
    std::fs::write(wrk.path("batch.jsonl").join("b.csv"), "id\n7\n").unwrap();
    let mut cmd = wrk.command("sqlp");
    cmd.arg("batch.jsonl").arg("SELECT id FROM b");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["id"], svec!["7"]]);

    // a JSONL file found by expanding a directory input is named without its temp path
    std::fs::create_dir(wrk.path("dir")).unwrap();
    std::fs::write(wrk.path("dir").join("d.jsonl"), jsonl).unwrap();
    let mut cmd = wrk.command("sqlp");
    cmd.arg("dir").arg("SELECT 1 AS x");
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(
        stderr.contains("d.jsonl (from a directory, .infile-list or archive input)"),
        "unexpected stderr: {stderr}"
    );

    // the documented route reads every record
    let mut cmd = wrk.command("sqlp");
    cmd.arg("SKIP_INPUT")
        .arg("SELECT COUNT(*) AS n FROM read_ndjson('s.jsonl')");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["n"], svec!["3"]]);
}

// Polars SQL behavior changed between 4ba28fb and b70a8ad.

#[test]
fn sqlp_create_table_on_existing_table() {
    // pola-rs/polars#31312: a script's second `CREATE TABLE x` used to replace x silently.
    // It now fails, and `CREATE OR REPLACE TABLE` (previously unsupported) replaces it.
    let wrk = Workdir::new("sqlp_create_table_on_existing_table");
    wrk.create(
        "t.csv",
        vec![svec!["id", "v"], svec!["1", "a"], svec!["2", "b"]],
    );

    wrk.create_from_string(
        "twice.sql",
        "CREATE TABLE x AS SELECT * FROM t;\nCREATE TABLE x AS SELECT id FROM t;\nSELECT * FROM \
         x;\n",
    );
    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg("twice.sql");
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(
        stderr.contains("table 'x' already exists") && stderr.contains("CREATE OR REPLACE TABLE"),
        "unexpected stderr: {stderr}"
    );

    wrk.create_from_string(
        "replace.sql",
        "CREATE TABLE x AS SELECT * FROM t;\nCREATE OR REPLACE TABLE x AS SELECT id FROM \
         t;\nSELECT * FROM x;\n",
    );
    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg("replace.sql");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["id"], svec!["1"], svec!["2"]]);

    // an input table counts as existing: this used to replace t with its id column
    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg("CREATE TABLE t AS SELECT id FROM t");
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(
        stderr.contains("table 't' already exists"),
        "unexpected stderr: {stderr}"
    );

    // IF NOT EXISTS still keeps the first table
    wrk.create_from_string(
        "ifnot.sql",
        "CREATE TABLE x AS SELECT * FROM t;\nCREATE TABLE IF NOT EXISTS x AS SELECT id FROM \
         t;\nSELECT * FROM x;\n",
    );
    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg("ifnot.sql");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got[0], svec!["id", "v"]);
}

#[test]
fn sqlp_negative_intervals_and_time_parts_of_dates() {
    // pola-rs/polars#31294: negative INTERVAL strings used to fail with "minus signs are not
    // yet supported", and EXTRACT of a time part from a DATE failed for dtype `date`.
    let wrk = Workdir::new("sqlp_negative_intervals_and_time_parts_of_dates");
    wrk.create(
        "t.csv",
        vec![
            svec!["id", "d", "ts"],
            svec!["1", "2024-01-31", "2024-01-31 10:15:30"],
            svec!["2", "2024-02-29", "2024-02-29 23:59:59"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("--try-parsedates").arg("t.csv").arg(
        "SELECT id, d + INTERVAL '-1 day' AS a, d - INTERVAL '-2 months' AS b, ts + INTERVAL '-1 \
         hour -30 minutes' AS c, EXTRACT(hour FROM d) AS h FROM t ORDER BY id",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["id", "a", "b", "c", "h"],
            svec![
                "1",
                "2024-01-30",
                "2024-03-31",
                "2024-01-31T08:45:30.000000",
                "0"
            ],
            svec![
                "2",
                "2024-02-28",
                "2024-04-29",
                "2024-02-29T22:29:59.000000",
                "0"
            ],
        ]
    );
}

#[test]
fn sqlp_new_scalar_functions_b70a8ad() {
    // pola-rs/polars#31307 added ERROR, ASCII, UNICODE, FACTORIAL, LAST_DAY, TIMEZONE and
    // one-argument LOG (base 10). All were "unsupported function" errors before.
    let wrk = Workdir::new("sqlp_new_scalar_functions_b70a8ad");
    wrk.create(
        "t.csv",
        vec![
            svec!["id", "d", "ts"],
            svec!["1", "2024-02-10", "2024-02-10 10:15:30"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("--try-parsedates").arg("t.csv").arg(
        "SELECT ROUND(LOG(1000), 6) AS l, FACTORIAL(5) AS f, ASCII('a') AS a, UNICODE('Ü') AS u, \
         LAST_DAY(d) AS ld, TIMEZONE('UTC', ts) AS z FROM t",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["l", "f", "a", "u", "ld", "z"],
            svec![
                "3.0",
                "120",
                "97",
                "220",
                "2024-02-29",
                "2024-02-10T10:15:30.000000+0000"
            ],
        ]
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv")
        .arg("SELECT ERROR('custom boom') AS e FROM t");
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(
        stderr.contains("custom boom"),
        "unexpected stderr: {stderr}"
    );
}

#[test]
fn sqlp_aggregate_order_by_and_materialized_cte() {
    // pola-rs/polars#31334: ORDER BY inside any aggregate (FIRST failed with "unexpected
    // clause found"), and [NOT] MATERIALIZED CTEs (a parser error before).
    let wrk = Workdir::new("sqlp_aggregate_order_by_and_materialized_cte");
    wrk.create(
        "t.csv",
        vec![
            svec!["g", "id"],
            svec!["a", "1"],
            svec!["a", "2"],
            svec!["b", "3"],
            svec!["b", "4"],
        ],
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg(
        "WITH c AS MATERIALIZED (SELECT * FROM t) SELECT g, FIRST(id ORDER BY id DESC) AS f FROM \
         c GROUP BY g ORDER BY g",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["g", "f"], svec!["a", "2"], svec!["b", "4"]]);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv")
        .arg("WITH c AS NOT MATERIALIZED (SELECT * FROM t) SELECT COUNT(*) AS n FROM c");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["n"], svec!["4"]]);
}

// Polars SQL behavior changed between b70a8ad and bb50785.

#[test]
fn sqlp_lateral_and_correlated_derived_tables() {
    // pola-rs/polars#31338 (fixes #31183, #31185, #31067) and #31367 (fixes #31059): each of
    // these queries errored before.
    let wrk = Workdir::new("sqlp_lateral_and_correlated_derived_tables");
    wrk.create(
        "t.csv",
        vec![svec!["a"], svec!["1"], svec!["2"], svec!["3"]],
    );

    let cases: [(&str, Vec<Vec<String>>); 5] = [
        // LATERAL with LIMIT sees the outer row
        (
            "SELECT o.a, x.v FROM t AS o, LATERAL (SELECT o.a + 1 AS v LIMIT 1) AS x ORDER BY o.a",
            vec![
                svec!["a", "v"],
                svec!["1", "2"],
                svec!["2", "3"],
                svec!["3", "4"],
            ],
        ),
        // generate_series in FROM reads the table before it
        (
            "SELECT o.a, g.v FROM t AS o, generate_series(1, o.a) AS g(v) ORDER BY o.a, g.v",
            vec![
                svec!["a", "v"],
                svec!["1", "1"],
                svec!["2", "1"],
                svec!["2", "2"],
                svec!["3", "1"],
                svec!["3", "2"],
                svec!["3", "3"],
            ],
        ),
        // unqualified outer name inside a correlated subquery's derived table
        (
            "SELECT x, (SELECT b.v FROM (SELECT x * 10 AS v) AS b) AS r FROM (SELECT a AS x FROM \
             t) AS o ORDER BY x",
            vec![
                svec!["x", "r"],
                svec!["1", "10"],
                svec!["2", "20"],
                svec!["3", "30"],
            ],
        ),
        // EXISTS in a derived table of a scalar subquery reads the outer row
        (
            "SELECT a, (SELECT COUNT(*) FROM (SELECT * FROM t AS m WHERE EXISTS (SELECT 1 FROM t \
             AS i WHERE i.a = m.a AND i.a = o.a)) AS s) AS n FROM t AS o ORDER BY a",
            vec![
                svec!["a", "n"],
                svec!["1", "1"],
                svec!["2", "1"],
                svec!["3", "1"],
            ],
        ),
        // EXISTS in a LATERAL reads the outer row
        (
            "SELECT o.a, x.n FROM t AS o, LATERAL (SELECT COUNT(*) AS n FROM t AS m WHERE EXISTS \
             (SELECT 1 FROM t AS i WHERE i.a = m.a AND i.a <= o.a)) AS x ORDER BY o.a",
            vec![
                svec!["a", "n"],
                svec!["1", "1"],
                svec!["2", "2"],
                svec!["3", "3"],
            ],
        ),
    ];

    for (sql, expected) in cases {
        let mut cmd = wrk.command("sqlp");
        cmd.arg("t.csv").arg(sql);
        let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
        assert_eq!(got, expected, "query: {sql}");
    }
}

#[test]
fn sqlp_unnest_of_a_non_list_passes_values_through() {
    // pola-rs/polars#31633: UNNEST of a value that isn't a list (a column or a literal)
    // returns it unchanged, one row per input row, instead of erroring with "`explode`
    // operation not supported for dtype". A literal broadcasts like any other scalar.
    let wrk = Workdir::new("sqlp_unnest_of_a_non_list_passes_values_through");
    wrk.create(
        "t.csv",
        vec![
            svec!["id", "x"],
            svec!["1", "10"],
            svec!["2", ""],
            svec!["3", "30"],
        ],
    );

    let cases: [(&str, Vec<Vec<String>>); 3] = [
        (
            "SELECT id, UNNEST(x) AS v FROM t ORDER BY id",
            vec![
                svec!["id", "v"],
                svec!["1", "10"],
                svec!["2", ""],
                svec!["3", "30"],
            ],
        ),
        (
            "SELECT id, UNNEST(7) AS v FROM t ORDER BY id",
            vec![
                svec!["id", "v"],
                svec!["1", "7"],
                svec!["2", "7"],
                svec!["3", "7"],
            ],
        ),
        ("SELECT UNNEST(5) AS v", vec![svec!["v"], svec!["5"]]),
    ];

    for streaming in [false, true] {
        for (sql, expected) in &cases {
            let mut cmd = wrk.command("sqlp");
            cmd.arg("t.csv").arg(sql);
            if streaming {
                cmd.arg("--streaming");
            }
            let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
            assert_eq!(&got, expected, "query: {sql}, streaming: {streaming}");
        }
    }
}

#[test]
fn sqlp_bounded_reads_with_embedded_newlines() {
    // pola-rs/polars#31364 reads bounded slices of a local CSV progressively, starting with a
    // 256 KiB read. This ~1.5 MB fixture puts the windows well past that first read, with a
    // quoted multi-line field every 7th row.
    let wrk = Workdir::new("sqlp_bounded_reads_with_embedded_newlines");
    let txt = |i: usize| {
        if i % 7 == 0 {
            format!("line1\nline2, \"q\" {i}")
        } else {
            format!("plain {i}")
        }
    };
    let mut data = String::from("id,txt\n");
    for i in 0..60_000 {
        let t = txt(i);
        if i % 7 == 0 {
            data.push_str(&format!("{i},\"{}\"\n", t.replace('"', "\"\"")));
        } else {
            data.push_str(&format!("{i},{t}\n"));
        }
    }
    wrk.create_from_string("big.csv", &data);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("big.csv")
        .arg("SELECT * FROM big LIMIT 3 OFFSET 41999");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected: Vec<Vec<String>> = std::iter::once(svec!["id", "txt"])
        .chain((41_999..42_002).map(|i| vec![i.to_string(), txt(i)]))
        .collect();
    assert_eq!(got, expected);

    let mut cmd = wrk.command("sqlp");
    cmd.arg("big.csv").arg(
        "SELECT COUNT(*) AS n, MIN(id) AS lo, MAX(id) AS hi FROM (SELECT * FROM big LIMIT 50000 \
         OFFSET 5)",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![svec!["n", "lo", "hi"], svec!["50000", "5", "50004"]]
    );
}

#[test]
fn sqlp_group_by_constant_key() {
    // pola-rs/polars#31331 fixed group-bys whose key reads no column. A literal key must form
    // one group over the rows that exist, and none when no rows survive the filter.
    let wrk = Workdir::new("sqlp_group_by_constant_key");
    wrk.create(
        "t.csv",
        vec![svec!["a"], svec!["1"], svec!["2"], svec!["3"]],
    );

    let cases: [(&str, Vec<Vec<String>>); 3] = [
        (
            "SELECT 1 AS k, COUNT(*) AS n FROM t GROUP BY 1",
            vec![svec!["k", "n"], svec!["1", "3"]],
        ),
        (
            "SELECT COUNT(*) AS n FROM t GROUP BY 'const'",
            vec![svec!["n"], svec!["3"]],
        ),
        (
            "SELECT 1 AS k, COUNT(*) AS n FROM t WHERE a > 99 GROUP BY 1",
            vec![svec!["k", "n"]],
        ),
    ];

    for (sql, expected) in cases {
        let mut cmd = wrk.command("sqlp");
        cmd.arg("t.csv").arg(sql);
        let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
        assert_eq!(got, expected, "query: {sql}");
    }
}

#[test]
fn sqlp_select_star_order_and_aggregate_fixes() {
    // Each case gave a different result before the polars bump to a7162da.
    let wrk = Workdir::new("sqlp_select_star_order_and_aggregate_fixes");
    wrk.create(
        "a.csv",
        vec![svec!["ak"], svec!["1"], svec!["2"], svec!["3"]],
    );
    wrk.create("b.csv", vec![svec!["bk"], svec!["10"], svec!["20"]]);
    wrk.create("c.csv", vec![svec!["ck"], svec!["1"], svec!["2"]]);
    wrk.create(
        "t.csv",
        vec![
            svec!["a", "b", "c"],
            svec!["10", "1", "4"],
            svec!["20", "1", "3"],
            svec!["30", "2", "2"],
            svec!["40", "2", "1"],
        ],
    );
    wrk.create(
        "x.csv",
        vec![
            svec!["x"],
            svec!["1.0"],
            svec!["2.0"],
            svec!["3.0"],
            svec!["4.0"],
        ],
    );
    wrk.create(
        "p.csv",
        vec![svec!["id"], svec!["1"], svec!["2"], svec!["3"]],
    );
    wrk.create(
        "cc.csv",
        vec![
            svec!["g", "x"],
            svec!["1", "1.0"],
            svec!["1", "2.0"],
            svec!["2", "3.0"],
            svec!["2", "4.0"],
            svec!["2", "5.0"],
        ],
    );
    wrk.create(
        "tr.csv",
        vec![svec!["s", "ch"], svec!["xxhixx", "x"], svec!["  hi  ", ""]],
    );

    let cases: [(&[&str], &str, Vec<Vec<String>>); 7] = [
        // pola-rs/polars#31505: SELECT * over comma-separated tables keeps FROM order
        // (was ak, ck, bk - the join order)
        (
            &["a.csv", "b.csv", "c.csv"],
            "SELECT * FROM a, b, c WHERE a.ak = c.ck ORDER BY 1, 2",
            vec![
                svec!["ak", "bk", "ck"],
                svec!["1", "10", "1"],
                svec!["1", "20", "1"],
                svec!["2", "10", "2"],
                svec!["2", "20", "2"],
            ],
        ),
        // #31505: positional consumers of that SELECT * returned no rows
        (
            &["a.csv", "b.csv", "c.csv"],
            "SELECT a.ak, b.bk, c.ck FROM a, b, c WHERE (a.ak, b.bk, c.ck) IN (SELECT * FROM a, \
             b, c WHERE c.ck = a.ak AND b.bk = 10) ORDER BY 1",
            vec![
                svec!["ak", "bk", "ck"],
                svec!["1", "10", "1"],
                svec!["2", "10", "2"],
            ],
        ),
        // #31451: an ungrouped function-lowered aggregate with ORDER BY returns one row
        // (was one row per input row)
        (
            &["x.csv"],
            "SELECT QUANTILE_CONT(x, 0.5) AS q FROM x ORDER BY 1",
            vec![svec!["q"], svec!["2.5"]],
        ),
        // #31457: a qualified ORDER BY column reads the input, not a same-named output alias
        (
            &["t.csv"],
            "SELECT t.a, -t.b AS b FROM t ORDER BY t.b DESC, t.a DESC LIMIT 2",
            vec![svec!["a", "b"], svec!["40", "-2"], svec!["30", "-2"]],
        ),
        // #31460: DISTINCT ON keys resolve like ORDER BY items (was deduplicated on the alias)
        (
            &["t.csv"],
            "SELECT DISTINCT ON (t.b) t.a, t.c AS b FROM t ORDER BY t.b, t.a DESC",
            vec![svec!["a", "b"], svec!["20", "3"], svec!["40", "1"]],
        ),
        // #31471: LTRIM with a NULL character set is NULL (was whitespace-trimmed)
        (
            &["tr.csv"],
            "SELECT s, LTRIM(s, ch) AS l FROM tr",
            vec![
                svec!["s", "l"],
                svec!["xxhixx", "hixx"],
                svec!["  hi  ", ""],
            ],
        ),
        // #31481: a correlated aggregate over no inner rows gets its empty value (was NULL)
        (
            &["p.csv", "cc.csv"],
            "SELECT id, (SELECT COALESCE(QUANTILE_CONT(cc.x, 0.5), 0) + COUNT(*) FROM cc WHERE \
             cc.g = p.id) AS n FROM p ORDER BY id",
            vec![
                svec!["id", "n"],
                svec!["1", "3.5"],
                svec!["2", "7.0"],
                svec!["3", "0.0"],
            ],
        ),
    ];

    for (inputs, sql, expected) in cases {
        let mut cmd = wrk.command("sqlp");
        cmd.args(inputs).arg(sql);
        let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
        assert_eq!(got, expected, "query: {sql}");
    }

    // #31531: CASE mixing a datetime branch with an ISO string literal is a datetime column
    // (was a string column, so the literal row printed unlike the others)
    wrk.create(
        "ts.csv",
        vec![
            svec!["ts"],
            svec!["2020-01-01 12:00:00"],
            svec![""],
            svec!["2022-06-01 00:00:00"],
        ],
    );
    let mut cmd = wrk.command("sqlp");
    cmd.arg("--try-parsedates")
        .arg("ts.csv")
        .arg("SELECT CASE WHEN ts IS NULL THEN '2021-01-01' ELSE ts END AS x FROM ts ORDER BY x");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["x"],
        svec!["2020-01-01T12:00:00.000000"],
        svec!["2021-01-01T00:00:00.000000"],
        svec!["2022-06-01T00:00:00.000000"],
    ];
    assert_eq!(got, expected);
}

/// Runs each query with and without `--streaming` against `o`, `i` and `t`.
fn assert_outer_row_queries(name: &str, cases: &[(&str, Vec<Vec<String>>)]) {
    let wrk = Workdir::new(name);
    wrk.create(
        "o.csv",
        vec![
            svec!["x", "v"],
            svec!["1", "0"],
            svec!["2", "2"],
            svec!["6", "5"],
        ],
    );
    wrk.create(
        "i.csv",
        vec![
            svec!["k", "g"],
            svec!["1", "5"],
            svec!["1", "6"],
            svec!["2", "2"],
            svec!["3", "1"],
        ],
    );
    wrk.create(
        "t.csv",
        vec![
            svec!["k", "a"],
            svec!["1", "10"],
            svec!["1", "20"],
            svec!["2", "30"],
        ],
    );

    for streaming in [false, true] {
        for (sql, expected) in cases {
            let mut cmd = wrk.command("sqlp");
            cmd.args(["o.csv", "i.csv", "t.csv"]).arg(sql);
            if streaming {
                cmd.arg("--streaming");
            }
            let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
            assert_eq!(&got, expected, "query: {sql}, streaming: {streaming}");
        }
    }
}

#[test]
fn sqlp_correlated_subquery_reads_outer_row_anywhere() {
    // pola-rs/polars#31385, #31793, #31806: a subquery may read the outer row in its SELECT
    // list, ORDER BY, nested derived tables, set operations and nested subqueries, with
    // OFFSET, and under ALL. Each of these errored before. Expected rows match DuckDB.
    assert_outer_row_queries(
        "sqlp_correlated_subquery_reads_outer_row_anywhere",
        &[
            (
                "SELECT x, (SELECT SUM(a * o.x) FROM t WHERE t.k = o.x) AS n FROM o ORDER BY x",
                vec![
                    svec!["x", "n"],
                    svec!["1", "30"],
                    svec!["2", "60"],
                    svec!["6", ""],
                ],
            ),
            (
                // the sort key is a, then -3a: the outer row sets the direction
                "SELECT x, (SELECT a FROM t WHERE t.k < o.x ORDER BY a * (3 - o.x) DESC LIMIT 1) \
                 AS n FROM o ORDER BY x",
                vec![
                    svec!["x", "n"],
                    svec!["1", ""],
                    svec!["2", "20"],
                    svec!["6", "10"],
                ],
            ),
            (
                "SELECT x, (SELECT a FROM t WHERE t.k = o.x ORDER BY a LIMIT 1 OFFSET 1) AS n \
                 FROM o ORDER BY x",
                vec![
                    svec!["x", "n"],
                    svec!["1", "20"],
                    svec!["2", ""],
                    svec!["6", ""],
                ],
            ),
            (
                "SELECT x, (SELECT COUNT(*) FROM (SELECT DISTINCT * FROM (SELECT a FROM t WHERE k \
                 = x) AS d1) AS d2) AS n FROM o ORDER BY x",
                vec![
                    svec!["x", "n"],
                    svec!["1", "2"],
                    svec!["2", "1"],
                    svec!["6", "0"],
                ],
            ),
            (
                "SELECT x, (SELECT COUNT(*) FROM (SELECT a FROM t WHERE k = x UNION SELECT a FROM \
                 t WHERE k = x + 1) AS d) AS n FROM o ORDER BY x",
                vec![
                    svec!["x", "n"],
                    svec!["1", "3"],
                    svec!["2", "1"],
                    svec!["6", "0"],
                ],
            ),
            (
                "SELECT x FROM o WHERE x IN (SELECT k FROM i WHERE k NOT IN (SELECT t.k FROM t \
                 WHERE t.k = o.v)) ORDER BY x",
                vec![svec!["x"], svec!["1"]],
            ),
            (
                // x = 1 compares with no rows (true), x = 6 with 1 and 5 (false)
                "SELECT x FROM o WHERE v > ALL (SELECT 2 * y.v + 1 FROM o AS y WHERE y.x < o.x) \
                 ORDER BY x",
                vec![svec!["x"], svec!["1"], svec!["2"]],
            ),
            (
                "SELECT x, l.kk FROM o, LATERAL (SELECT k AS kk FROM i WHERE k = o.x UNION ALL \
                 SELECT v) AS l ORDER BY 1, 2",
                vec![
                    svec!["x", "kk"],
                    svec!["1", "0"],
                    svec!["1", "1"],
                    svec!["1", "1"],
                    svec!["2", "2"],
                    svec!["2", "2"],
                    svec!["6", "5"],
                ],
            ),
        ],
    );
}

#[test]
fn sqlp_correlated_subquery_wrong_results_fixed() {
    // Each query ran before, but returned wrong rows. Expected rows match DuckDB.
    assert_outer_row_queries(
        "sqlp_correlated_subquery_wrong_results_fixed",
        &[
            // pola-rs/polars#31793: the unaliased `v + 1` doesn't hide the outer `v`
            (
                "SELECT v, (SELECT COUNT(*) FROM (SELECT x, v + 1 FROM o) AS d WHERE v >= x) AS n \
                 FROM o ORDER BY v",
                vec![
                    svec!["v", "n"],
                    svec!["0", "0"],
                    svec!["2", "2"],
                    svec!["5", "2"],
                ],
            ),
            // pola-rs/polars#31826: ORDER BY k reads the column, not the item Polars names `k`
            // (DuckDB gives that item another name)
            (
                "SELECT o.x, l.k FROM o, LATERAL (SELECT ABS(k - o.v) FROM i ORDER BY k LIMIT 1) \
                 AS l ORDER BY o.x",
                vec![
                    svec!["x", "k"],
                    svec!["1", "1"],
                    svec!["2", "1"],
                    svec!["6", "4"],
                ],
            ),
            // pola-rs/polars#31835: `t.k` is NULL in the ROLLUP total row
            (
                "SELECT k, (SELECT COUNT(*) FROM i WHERE i.k = t.k) AS n FROM t GROUP BY \
                 ROLLUP(k) ORDER BY k NULLS LAST",
                vec![
                    svec!["k", "n"],
                    svec!["1", "2"],
                    svec!["2", "1"],
                    svec!["", "0"],
                ],
            ),
            // pola-rs/polars#31827: RANDOM() draws a value per outer row and per group
            (
                "SELECT COUNT(DISTINCT r) AS n FROM (SELECT (SELECT MAX(RANDOM()) FROM i WHERE \
                 i.k = 1 AND o.x > 0) AS r FROM o) AS q",
                vec![svec!["n"], svec!["3"]],
            ),
            (
                "SELECT COUNT(DISTINCT r) AS n FROM (SELECT k, MAX(RANDOM()) AS r FROM i GROUP BY \
                 k) AS q",
                vec![svec!["n"], svec!["3"]],
            ),
        ],
    );
}

#[test]
fn sqlp_unnest_join_keeps_the_qualified_list() {
    // pola-rs/polars#31836: the list stays readable as `q.l` when UNNEST's column has its name.
    let wrk = Workdir::new("sqlp_unnest_join_keeps_the_qualified_list");
    wrk.create(
        "t.csv",
        vec![
            svec!["g", "id"],
            svec!["A", "1"],
            svec!["A", "2"],
            svec!["B", "3"],
        ],
    );
    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv")
        .arg(
            "SELECT q.l, u.l AS e FROM (SELECT g, ARRAY_AGG(id ORDER BY id) AS l FROM t GROUP BY \
             g) AS q CROSS JOIN UNNEST(q.l) AS u(l) ORDER BY e",
        )
        .args(["--format", "jsonl"]);
    let got: String = wrk.stdout_on_success(&mut cmd);
    assert_eq!(
        got.trim(),
        "{\"l\":[1,2],\"e\":1}\n{\"l\":[1,2],\"e\":2}\n{\"l\":[3],\"e\":3}"
    );
}

#[test]
fn sqlp_log10_and_grouped_real_sum_are_accurate() {
    let wrk = Workdir::new("sqlp_log10_and_grouped_real_sum_are_accurate");
    wrk.create(
        "t.csv",
        vec![
            svec!["id", "g", "f"],
            svec!["1", "a", "16777216"],
            svec!["2", "a", "1"],
            svec!["3", "a", "1"],
        ],
    );

    // pola-rs/polars#31764: log10(1000) was 2.9999999999999996
    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv")
        .arg("SELECT LOG10(id * 1000) AS a, LOG(id * 1000) AS b FROM t WHERE id = 1");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["a", "b"], svec!["3.0", "3.0"]]);

    // pola-rs/polars#31747: a grouped REAL sum accumulates as f64. As f32, 16777216 + 1
    // rounds back to 16777216.
    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv")
        .arg("SELECT g, CAST(SUM(CAST(f AS REAL)) AS BIGINT) AS s FROM t GROUP BY g");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["g", "s"], svec!["a", "16777218"]]);
}

#[test]
fn sqlp_clock_functions_are_utc() {
    // pola-rs/polars#31863: the clock functions followed the local time zone, and
    // CURRENT_TIMESTAMP had no time zone.
    let wrk = Workdir::new("sqlp_clock_functions_are_utc");
    wrk.create("t.csv", vec![svec!["id"], svec!["1"]]);

    let before = chrono::Utc::now();
    let mut cmd = wrk.command("sqlp");
    // Windows ignores TZ, so there this checks UTC only on a machine that isn't in UTC
    cmd.env("TZ", "Pacific/Kiritimati").arg("t.csv").arg(
        "SELECT CURRENT_TIMESTAMP AS ts, NOW() = CURRENT_TIMESTAMP AS same, LOCALTIMESTAMP AS \
         lts, CURRENT_DATE AS d, CAST(NOW() AT TIME ZONE 'Pacific/Kiritimati' AS TIMESTAMP) - \
         LOCALTIMESTAMP = INTERVAL '14 hours' AS shifted, NOW() AS n, CURRENT_TIME = \
         CAST(LOCALTIMESTAMP AS TIME) AS time_matches FROM t",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let after = chrono::Utc::now();

    let row = &got[1];
    let naive = row[0].strip_suffix("+0000").expect("a UTC timestamp");
    let secs = |t: chrono::DateTime<chrono::Utc>| t.format("%Y-%m-%dT%H:%M:%S").to_string();
    assert!(secs(before).as_str() <= naive && naive[..19] <= *secs(after));
    assert_eq!(row[1], "true");
    assert_eq!(row[2], naive);
    assert_eq!(row[3], naive[..10]);
    assert_eq!(row[4], "true");
    assert_eq!(row[5], row[0]);
    assert_eq!(row[6], "true");
}

#[test]
fn sqlp_mixed_time_zones() {
    // pola-rs/polars#31862: a timestamp without a time zone is read as UTC next to one that has
    // one. Each of these queries errored before.
    let wrk = Workdir::new("sqlp_mixed_time_zones");
    wrk.create(
        "t.csv",
        vec![
            svec!["id", "ts"],
            svec!["1", "2020-01-01T00:00:00"],
            svec!["2", "2020-01-02T01:00:00"],
        ],
    );
    wrk.create(
        "z.csv",
        vec![
            svec!["zid", "tz"],
            svec!["10", "2020-01-02T01:00:00+00:00"],
            svec!["20", "2020-01-03T00:00:00+00:00"],
        ],
    );

    for (sql, expected) in [
        (
            "SELECT zid FROM z WHERE tz > TIMESTAMP '2020-01-02 12:00:00'",
            vec![svec!["zid"], svec!["20"]],
        ),
        (
            "SELECT zid FROM z WHERE tz < NOW() ORDER BY zid",
            vec![svec!["zid"], svec!["10"], svec!["20"]],
        ),
        (
            "SELECT id, zid FROM t JOIN z ON ts = tz",
            vec![svec!["id", "zid"], svec!["2", "10"]],
        ),
        (
            "SELECT ts AS v FROM t UNION SELECT tz FROM z ORDER BY v",
            vec![
                svec!["v"],
                svec!["2020-01-01T00:00:00.000000+0000"],
                svec!["2020-01-02T01:00:00.000000+0000"],
                svec!["2020-01-03T00:00:00.000000+0000"],
            ],
        ),
        // Two time zones, 11 hours apart: the same instant, not the same wall-clock time
        (
            "WITH s AS (SELECT zid AS sid, CAST(tz AS DATETIME64(6, 'Australia/Sydney')) AS syd \
             FROM z) SELECT zid, sid, syd = tz AS eq, syd - tz = INTERVAL '0 days' AS diff, \
             COALESCE(syd, tz) AS c, CASE WHEN zid = 10 THEN syd ELSE tz END AS w FROM s JOIN z \
             ON syd = tz ORDER BY zid",
            vec![
                svec!["zid", "sid", "eq", "diff", "c", "w"],
                svec![
                    "10",
                    "10",
                    "true",
                    "true",
                    "2020-01-02T01:00:00.000000+0000",
                    "2020-01-02T01:00:00.000000+0000"
                ],
                svec![
                    "20",
                    "20",
                    "true",
                    "true",
                    "2020-01-03T00:00:00.000000+0000",
                    "2020-01-03T00:00:00.000000+0000"
                ],
            ],
        ),
    ] {
        let mut cmd = wrk.command("sqlp");
        cmd.args(["t.csv", "z.csv"])
            .arg(sql)
            .arg("--try-parsedates");
        let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
        assert_eq!(got, expected, "{sql}");
    }
}

#[test]
fn sqlp_try_cast_utc_text_to_timestamp() {
    // pola-rs/polars#31862: text ending in +00:00 was NULL
    let wrk = Workdir::new("sqlp_try_cast_utc_text_to_timestamp");
    wrk.create(
        "t.csv",
        vec![svec!["id", "s"], svec!["1", "2020-01-02T01:00:00+00:00"]],
    );
    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv")
        .arg("SELECT TRY_CAST(s AS TIMESTAMP) AS ts FROM t");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["ts"], svec!["2020-01-02T01:00:00.000000"]]);
}

#[test]
fn sqlp_float_to_decimal_rounds_the_exact_value() {
    // pola-rs/polars#30085: scaling the float before rounding lost which side of the midpoint
    // it was on. The double 71.47265 is just above it and 2.675 just below.
    let wrk = Workdir::new("sqlp_float_to_decimal_rounds_the_exact_value");
    wrk.create("t.csv", vec![svec!["a", "b"], svec!["71.47265", "2.675"]]);
    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv")
        .arg("SELECT CAST(a AS DECIMAL(18,4)) AS a, CAST(b AS DECIMAL(10,2)) AS b FROM t");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["a", "b"], svec!["71.4727", "2.67"]]);
}

#[test]
fn sqlp_population_variance() {
    // pola-rs/polars#31816
    let wrk = Workdir::new("sqlp_population_variance");
    wrk.create(
        "t.csv",
        vec![
            svec!["g", "x"],
            svec!["a", "1.25"],
            svec!["a", "5.25"],
            svec!["b", "5"],
            svec!["c", ""],
        ],
    );
    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg(
        "SELECT g, VAR_POP(x) AS v, STDDEV_POP(x) AS s, VAR_SAMP(x) AS vs FROM t GROUP BY g ORDER \
         BY g",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["g", "v", "s", "vs"],
            svec!["a", "4.0", "2.0", "8.0"],
            svec!["b", "0.0", "0.0", ""],
            svec!["c", "", "", ""],
        ]
    );
}

#[test]
fn sqlp_cast_to_smaller_decimal_scale_rounds_half_away_from_zero() {
    // pola-rs/polars#31885: a tie rounded to the even digit before
    let wrk = Workdir::new("sqlp_cast_to_smaller_decimal_scale_rounds_half_away_from_zero");
    wrk.create("t.csv", vec![svec!["x"], svec!["0.125"], svec!["-0.125"]]);
    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg(
        "SELECT CAST(x AS DECIMAL(5,2)) AS f, CAST(CAST(x AS DECIMAL(5,3)) AS DECIMAL(5,2)) AS d \
         FROM t",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["f", "d"],
            svec!["0.13", "0.13"],
            svec!["-0.13", "-0.13"]
        ]
    );
}

#[test]
fn sqlp_decimal_division_keeps_16_decimals() {
    // pola-rs/polars#31873: dividing by a literal such as 365.0 kept only 6 decimals
    let wrk = Workdir::new("sqlp_decimal_division_keeps_16_decimals");
    wrk.create("t.csv", vec![svec!["x"], svec!["152"]]);
    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg(
        "SELECT x / 365.0 AS a, 100.0 * x / 365 AS b, CAST(x / 365.0 AS DECIMAL(10,2)) AS c FROM t",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["a", "b", "c"],
            svec!["0.4164383561643836", "41.6438356164383562", "0.42"]
        ]
    );
}

#[test]
fn sqlp_translate_and_round_by_column() {
    // pola-rs/polars#31872 (TRANSLATE) and #31885 (ROUND's number of decimals from a column)
    let wrk = Workdir::new("sqlp_translate_and_round_by_column");
    wrk.create(
        "t.csv",
        vec![
            svec!["s", "x", "n"],
            svec!["(020) 555-1234", "1.26", "1"],
            svec!["020.555.1234", "3.26", "0"],
        ],
    );
    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv")
        .arg("SELECT TRANSLATE(s, '. ()', '--') AS s, ROUND(x, n) AS r FROM t");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["s", "r"],
            svec!["020-555-1234", "1.3"],
            svec!["020-555-1234", "3.0"]
        ]
    );
}

#[test]
fn sqlp_subquery_in_group_by_and_exists_under_or_in_join() {
    // pola-rs/polars#31883 and #31882
    let wrk = Workdir::new("sqlp_subquery_in_group_by_and_exists_under_or_in_join");
    wrk.create(
        "a.csv",
        vec![svec!["id"], svec!["1"], svec!["3"], svec!["4"]],
    );
    wrk.create(
        "b.csv",
        vec![svec!["id", "v"], svec!["1", "20"], svec!["2", ""]],
    );
    let mut cmd = wrk.command("sqlp");
    cmd.args(["a.csv", "b.csv"])
        .arg("SELECT COUNT(*) AS n FROM a GROUP BY id > (SELECT MAX(id) FROM b) ORDER BY n");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["n"], svec!["1"], svec!["2"]]);

    let mut cmd = wrk.command("sqlp");
    cmd.args(["a.csv", "b.csv"]).arg(
        "SELECT a.id, b.id AS bid FROM a JOIN b ON a.id = b.id OR (a.id = 3 AND EXISTS (SELECT 1 \
         FROM b WHERE v IS NULL)) ORDER BY 1, 2",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["id", "bid"],
            svec!["1", "1"],
            svec!["3", "1"],
            svec!["3", "2"]
        ]
    );

    // an EXISTS that finds no rows leaves only the equality match
    let mut cmd = wrk.command("sqlp");
    cmd.args(["a.csv", "b.csv"]).arg(
        "SELECT a.id, b.id AS bid FROM a JOIN b ON a.id = b.id OR (a.id = 3 AND EXISTS (SELECT 1 \
         FROM b WHERE v > 99)) ORDER BY 1, 2",
    );
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["id", "bid"], svec!["1", "1"]]);
}

#[test]
fn sqlp_null_argument_is_checked_like_any_other() {
    // pola-rs/polars#31911: a constant NULL skipped the GROUP BY check and the type check
    let wrk = Workdir::new("sqlp_null_argument_is_checked_like_any_other");
    wrk.create("t.csv", vec![svec!["g", "s", "n"], svec!["a", "x", "5"]]);
    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv")
        .arg("SELECT g, LEFT(s, NULL) AS r FROM t GROUP BY g");
    let got = wrk.stderr_on_error(&mut cmd);
    assert!(
        got.contains("'s' should participate in the GROUP BY"),
        "{got}"
    );

    let mut cmd = wrk.command("sqlp");
    cmd.arg("t.csv").arg("SELECT LEFT(n, NULL) AS r FROM t");
    let got = wrk.stderr_on_error(&mut cmd);
    assert!(got.contains("expected `String`, got `i64`"), "{got}");
}
