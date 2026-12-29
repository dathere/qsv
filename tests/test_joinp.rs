use crate::workdir::Workdir;

macro_rules! joinp_test {
    ($name:ident, $fun:expr_2021) => {
        mod $name {
            use std::process;

            #[allow(unused_imports)]
            use super::{make_rows, setup};
            use crate::workdir::Workdir;

            #[test]
            fn headers() {
                let wrk = setup(stringify!($name));
                let mut cmd = wrk.command("joinp");
                // joinp defaults to --maintain-order none, whose row order is
                // deliberately unspecified and varies run to run. These tests
                // assert an exact order, so they must ask for one.
                cmd.args(&["city", "cities.csv", "city", "places.csv"])
                    .args(["--maintain-order", "left_right"]);
                $fun(wrk, cmd);
            }
        }
    };
}

macro_rules! joinp_test_cache_schema {
    ($name:ident, $fun:expr_2021) => {
        mod $name {
            use std::process;

            #[allow(unused_imports)]
            use super::{make_rows, setup};
            use crate::workdir::Workdir;

            #[test]
            fn headers() {
                let wrk = setup(stringify!($name));
                let mut cmd = wrk.command("joinp");
                // joinp defaults to --maintain-order none, whose row order is
                // deliberately unspecified and varies run to run. These tests
                // assert an exact order, so they must ask for one.
                cmd.args(&[
                    "city",
                    "cities.csv",
                    "city",
                    "places.csv",
                    "--cache-schema",
                    "1",
                ])
                .args(["--maintain-order", "left_right"]);
                $fun(wrk, cmd);
            }
        }
    };
}

macro_rules! joinp_test_tab {
    ($name0:ident, $fun:expr_2021) => {
        mod $name0 {
            use std::process;

            #[allow(unused_imports)]
            use super::{make_rows, setup};
            use crate::workdir::Workdir;

            #[test]
            fn headers() {
                let wrk = setup(stringify!($name0));
                let mut cmd = wrk.command("joinp");
                // joinp defaults to --maintain-order none, whose row order is
                // deliberately unspecified and varies run to run. These tests
                // assert an exact order, so they must ask for one.
                cmd.args(&["city", "cities.tsv", "city", "places.ssv"])
                    .args(["--maintain-order", "left_right"]);
                $fun(wrk, cmd);
            }
        }
    };
}

macro_rules! joinp_test_comments {
    ($name2:ident, $fun:expr_2021) => {
        mod $name2 {
            use std::process;

            #[allow(unused_imports)]
            use super::{make_rows, setup};
            use crate::workdir::Workdir;

            #[test]
            fn headers() {
                let wrk = setup(stringify!($name2));
                let mut cmd = wrk.command("joinp");
                cmd.env("QSV_COMMENT_CHAR", "#");
                // joinp defaults to --maintain-order none, whose row order is
                // deliberately unspecified and varies run to run. These tests
                // assert an exact order, so they must ask for one.
                cmd.args(&["city", "cities_comments.csv", "city", "places.ssv"])
                    .args(["--maintain-order", "left_right"]);
                $fun(wrk, cmd);
            }
        }
    };
}

macro_rules! joinp_test_compressed {
    ($name3:ident, $fun:expr_2021) => {
        mod $name3 {
            use std::process;

            #[allow(unused_imports)]
            use super::{make_rows, setup};
            use crate::workdir::Workdir;

            #[test]
            fn headers() {
                let wrk = setup(stringify!($name3));
                let mut cmd = wrk.command("joinp");
                // joinp defaults to --maintain-order none, whose row order is
                // deliberately unspecified and varies run to run. These tests
                // assert an exact order, so they must ask for one.
                cmd.args(&["city", "cities.csv.sz", "city", "places.ssv.sz"])
                    .args(["--maintain-order", "left_right"]);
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
    let cities_comments = vec![
        svec!["#this is a comment", ""],
        svec!["city", "state"],
        svec!["Boston", "MA"],
        svec!["New York", "NY"],
        svec!["#Washington", "DC"],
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
    wrk.create("cities.csv", cities.clone());
    wrk.create("cities_comments.csv", cities_comments);
    wrk.create("places.csv", places.clone());

    // create TSV/SSV versions
    wrk.create_with_delim("cities.tsv", cities, b'\t');
    wrk.create_with_delim("places.ssv", places.clone(), b';');

    // create snappy compressed versions
    let out_file = wrk.path("cities.csv.sz").to_string_lossy().to_string();
    let mut cmd = wrk.command("snappy");
    cmd.arg("compress")
        .arg("cities.csv")
        .args(["--output", &out_file]);
    wrk.assert_success(&mut cmd);
    drop(cmd);

    let out_file2 = wrk.path("places.csv.sz").to_string_lossy().to_string();
    let mut cmd = wrk.command("snappy");
    cmd.arg("compress")
        .arg("places.csv")
        .args(["--output", &out_file2]);
    wrk.assert_success(&mut cmd);

    let out_file3 = wrk.path("places.ssv.sz").to_string_lossy().to_string();
    let mut cmd = wrk.command("snappy");
    cmd.arg("compress")
        .arg("places.ssv")
        .args(["--output", &out_file3]);
    wrk.assert_success(&mut cmd);

    wrk
}

fn make_rows(left_only: bool, rows: Vec<Vec<String>>) -> Vec<Vec<String>> {
    let mut all_rows = vec![];
    if left_only {
        all_rows.push(svec!["city", "state"]);
    } else {
        all_rows.push(svec!["city", "state", "place"]);
    }
    all_rows.extend(rows);
    all_rows
}

joinp_test!(joinp_inner, |wrk: Workdir, mut cmd: process::Command| {
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = make_rows(
        false,
        vec![
            svec!["Boston", "MA", "Logan Airport"],
            svec!["Boston", "MA", "Boston Garden"],
            svec!["Buffalo", "NY", "Ralph Wilson Stadium"],
        ],
    );
    assert_eq!(got, expected);
});

joinp_test_cache_schema!(
    joinp_inner_cache_schema,
    |wrk: Workdir, mut cmd: process::Command| {
        wrk.assert_success(&mut cmd);

        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = make_rows(
            false,
            vec![
                svec!["Boston", "MA", "Logan Airport"],
                svec!["Boston", "MA", "Boston Garden"],
                svec!["Buffalo", "NY", "Ralph Wilson Stadium"],
            ],
        );
        assert_eq!(got, expected);
        assert!(wrk.path("cities.csv.pschema.json").exists());
        let cities_schema = std::fs::read_to_string(wrk.path("cities.csv.pschema.json")).unwrap();
        assert_eq!(
            cities_schema,
            r#"{
  "fields": {
    "city": "String",
    "state": "String"
  },
  "metadata": null
}"#
        );
        assert!(wrk.path("places.csv.pschema.json").exists());
        let places_schema = std::fs::read_to_string(wrk.path("places.csv.pschema.json")).unwrap();
        assert_eq!(
            places_schema,
            r#"{
  "fields": {
    "city": "String",
    "place": "String"
  },
  "metadata": null
}"#
        );
    }
);

joinp_test_tab!(
    joinp_inner_tab,
    |wrk: Workdir, mut cmd: process::Command| {
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = make_rows(
            false,
            vec![
                svec!["Boston", "MA", "Logan Airport"],
                svec!["Boston", "MA", "Boston Garden"],
                svec!["Buffalo", "NY", "Ralph Wilson Stadium"],
            ],
        );
        assert_eq!(got, expected);
    }
);

joinp_test_comments!(
    joinp_inner_comments,
    |wrk: Workdir, mut cmd: process::Command| {
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = make_rows(
            false,
            vec![
                svec!["Boston", "MA", "Logan Airport"],
                svec!["Boston", "MA", "Boston Garden"],
                svec!["Buffalo", "NY", "Ralph Wilson Stadium"],
            ],
        );
        assert_eq!(got, expected);
    }
);

joinp_test_compressed!(
    joinp_inner_compressed,
    |wrk: Workdir, mut cmd: process::Command| {
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = make_rows(
            false,
            vec![
                svec!["Boston", "MA", "Logan Airport"],
                svec!["Boston", "MA", "Boston Garden"],
                svec!["Buffalo", "NY", "Ralph Wilson Stadium"],
            ],
        );
        assert_eq!(got, expected);
    }
);

joinp_test!(
    joinp_outer_left,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("--left");
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = make_rows(
            false,
            vec![
                svec!["Boston", "MA", "Logan Airport"],
                svec!["Boston", "MA", "Boston Garden"],
                svec!["New York", "NY", ""],
                svec!["San Francisco", "CA", ""],
                svec!["Buffalo", "NY", "Ralph Wilson Stadium"],
            ],
        );
        assert_eq!(got, expected);
    }
);

joinp_test_tab!(
    joinp_outer_left_tab,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("--left");
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = make_rows(
            false,
            vec![
                svec!["Boston", "MA", "Logan Airport"],
                svec!["Boston", "MA", "Boston Garden"],
                svec!["New York", "NY", ""],
                svec!["San Francisco", "CA", ""],
                svec!["Buffalo", "NY", "Ralph Wilson Stadium"],
            ],
        );
        assert_eq!(got, expected);
    }
);

joinp_test_comments!(
    joinp_outer_left_comments,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("--left");
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = make_rows(
            false,
            vec![
                svec!["Boston", "MA", "Logan Airport"],
                svec!["Boston", "MA", "Boston Garden"],
                svec!["New York", "NY", ""],
                svec!["San Francisco", "CA", ""],
                svec!["Buffalo", "NY", "Ralph Wilson Stadium"],
            ],
        );
        assert_eq!(got, expected);
    }
);

joinp_test!(
    joinp_outer_left_filter_left,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("--left").args(["--filter-left", "city = 'Boston'"]);
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = make_rows(
            false,
            vec![
                svec!["Boston", "MA", "Logan Airport"],
                svec!["Boston", "MA", "Boston Garden"],
            ],
        );
        assert_eq!(got, expected);
    }
);

joinp_test_tab!(
    joinp_outer_left_filter_left_tab,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("--left").args(["--filter-left", "city = 'Boston'"]);
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = make_rows(
            false,
            vec![
                svec!["Boston", "MA", "Logan Airport"],
                svec!["Boston", "MA", "Boston Garden"],
            ],
        );
        assert_eq!(got, expected);
    }
);

joinp_test_comments!(
    joinp_outer_left_filter_left_comments,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("--left").args(["--filter-left", "city = 'Boston'"]);
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = make_rows(
            false,
            vec![
                svec!["Boston", "MA", "Logan Airport"],
                svec!["Boston", "MA", "Boston Garden"],
            ],
        );
        assert_eq!(got, expected);
    }
);

joinp_test!(
    joinp_inner_filter_right,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.args(["--filter-right", "place ~* 'w'"]);
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = make_rows(false, vec![svec!["Buffalo", "NY", "Ralph Wilson Stadium"]]);
        assert_eq!(got, expected);
    }
);

joinp_test_comments!(
    joinp_inner_filter_right_comments,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.args(["--filter-right", "place ~* 'w'"]);
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = make_rows(false, vec![svec!["Buffalo", "NY", "Ralph Wilson Stadium"]]);
        assert_eq!(got, expected);
    }
);

joinp_test!(
    joinp_outer_left_validate_none,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("--left").args(["--validate", "none"]);
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = make_rows(
            false,
            vec![
                svec!["Boston", "MA", "Logan Airport"],
                svec!["Boston", "MA", "Boston Garden"],
                svec!["New York", "NY", ""],
                svec!["San Francisco", "CA", ""],
                svec!["Buffalo", "NY", "Ralph Wilson Stadium"],
            ],
        );
        assert_eq!(got, expected);
    }
);

joinp_test!(
    joinp_outer_left_validate_none_streaming,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("--left")
            .args(["--validate", "none"])
            .arg("--streaming");
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = make_rows(
            false,
            vec![
                svec!["Boston", "MA", "Logan Airport"],
                svec!["Boston", "MA", "Boston Garden"],
                svec!["New York", "NY", ""],
                svec!["San Francisco", "CA", ""],
                svec!["Buffalo", "NY", "Ralph Wilson Stadium"],
            ],
        );
        assert_eq!(got, expected);
    }
);

joinp_test!(
    joinp_outer_right_none_streaming,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("--right")
            .args(["--validate", "none"])
            .arg("--streaming");
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected: Vec<Vec<String>> = vec![
            svec!["state", "city", "place"],
            svec!["MA", "Boston", "Logan Airport"],
            svec!["MA", "Boston", "Boston Garden"],
            svec!["NY", "Buffalo", "Ralph Wilson Stadium"],
            svec!["", "Orlando", "Disney World"],
        ];
        assert_eq!(got, expected);
    }
);

joinp_test_comments!(
    joinp_outer_left_validate_none_comments,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("--left").args(["--validate", "none"]);
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = make_rows(
            false,
            vec![
                svec!["Boston", "MA", "Logan Airport"],
                svec!["Boston", "MA", "Boston Garden"],
                svec!["New York", "NY", ""],
                svec!["San Francisco", "CA", ""],
                svec!["Buffalo", "NY", "Ralph Wilson Stadium"],
            ],
        );
        assert_eq!(got, expected);
    }
);

joinp_test!(
    joinp_outer_left_validate_manytoone,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("--left").args(["--validate", "manytoone"]);
        let got: String = wrk.stderr_on_error(&mut cmd);
        assert_eq!(
            got,
            "Polars error: ComputeError(ErrString(\"join keys did not fulfill m:1 validation\"))\n"
        );
    }
);

joinp_test!(
    joinp_outer_invalid_validation,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("--left").args(["--validate", "manytoeveryone"]);
        let got: String = wrk.stderr_on_error(&mut cmd);
        assert_eq!(
            got,
            "usage error: Invalid join validation: manytoeveryone\n"
        );
    }
);

joinp_test!(
    joinp_outer_left_validate_onetomany,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("--left").args(["--validate", "OneToMany"]);
        let got: String = wrk.stderr_on_success(&mut cmd);
        assert_eq!(got, "(5, 3)\n");
    }
);

joinp_test!(
    joinp_outer_left_validate_onetoone,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("--left").args(["--validate", "OneToone"]);
        let got: String = wrk.stderr_on_error(&mut cmd);
        assert_eq!(
            got,
            "Polars error: ComputeError(ErrString(\"join keys did not fulfill 1:1 validation\"))\n"
        );
    }
);

joinp_test!(joinp_full, |wrk: Workdir, mut cmd: process::Command| {
    cmd.arg("--full").arg("--coalesce");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // Left-positional order: each left row in its left-input position,
    // multi-matches expanded in place, right-only rows appended.
    // --maintain-order left_right sorts by (left index, right index), a
    // TOTAL order, so the two Boston matches below cannot swap. Plain
    // `left` sorts by the left index alone and would leave them tied
    // (polars-ops/src/frame/join/hash_join/mod.rs).
    let expected = make_rows(
        false,
        vec![
            svec!["Boston", "MA", "Logan Airport"],
            svec!["Boston", "MA", "Boston Garden"],
            svec!["New York", "NY", ""],
            svec!["San Francisco", "CA", ""],
            svec!["Buffalo", "NY", "Ralph Wilson Stadium"],
            svec!["Orlando", "", "Disney World"],
        ],
    );
    assert_eq!(got, expected);
});

joinp_test!(
    joinp_full_not_coalesced,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("--full");
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        // Not coalesced, so the join key appears twice and the header is 4 columns.
        // Left-positional order: each left row in its left-input position,
        // multi-matches expanded in place, right-only rows appended.
        // --maintain-order left_right sorts by (left index, right index), a
        // TOTAL order, so the two Boston matches below cannot swap. Plain
        // `left` sorts by the left index alone and would leave them tied
        // (polars-ops/src/frame/join/hash_join/mod.rs).
        let expected = vec![
            svec!["city", "state", "city_right", "place"],
            svec!["Boston", "MA", "Boston", "Logan Airport"],
            svec!["Boston", "MA", "Boston", "Boston Garden"],
            svec!["New York", "NY", "", ""],
            svec!["San Francisco", "CA", "", ""],
            svec!["Buffalo", "NY", "Buffalo", "Ralph Wilson Stadium"],
            svec!["", "", "Orlando", "Disney World"],
        ];
        assert_eq!(got, expected);
    }
);

joinp_test_compressed!(
    joinp_full_compressed,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("--full").arg("--coalesce");
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        // Left-positional order: each left row in its left-input position,
        // multi-matches expanded in place, right-only rows appended.
        // --maintain-order left_right sorts by (left index, right index), a
        // TOTAL order, so the two Boston matches below cannot swap. Plain
        // `left` sorts by the left index alone and would leave them tied
        // (polars-ops/src/frame/join/hash_join/mod.rs).
        let expected = make_rows(
            false,
            vec![
                svec!["Boston", "MA", "Logan Airport"],
                svec!["Boston", "MA", "Boston Garden"],
                svec!["New York", "NY", ""],
                svec!["San Francisco", "CA", ""],
                svec!["Buffalo", "NY", "Ralph Wilson Stadium"],
                svec!["Orlando", "", "Disney World"],
            ],
        );
        assert_eq!(got, expected);
    }
);

joinp_test_comments!(
    joinp_full_comments,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("--full").arg("--coalesce");
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        // Left-positional order: each left row in its left-input position,
        // multi-matches expanded in place, right-only rows appended.
        // --maintain-order left_right sorts by (left index, right index), a
        // TOTAL order, so the two Boston matches below cannot swap. Plain
        // `left` sorts by the left index alone and would leave them tied
        // (polars-ops/src/frame/join/hash_join/mod.rs).
        let expected = make_rows(
            false,
            vec![
                svec!["Boston", "MA", "Logan Airport"],
                svec!["Boston", "MA", "Boston Garden"],
                svec!["New York", "NY", ""],
                svec!["San Francisco", "CA", ""],
                svec!["Buffalo", "NY", "Ralph Wilson Stadium"],
                svec!["Orlando", "", "Disney World"],
            ],
        );
        assert_eq!(got, expected);
    }
);

joinp_test!(
    joinp_left_semi,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("--left-semi");
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = make_rows(true, vec![svec!["Boston", "MA"], svec!["Buffalo", "NY"]]);
        assert_eq!(got, expected);
    }
);

joinp_test_tab!(
    joinp_left_semi_tab,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("--left-semi");
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = make_rows(true, vec![svec!["Boston", "MA"], svec!["Buffalo", "NY"]]);
        assert_eq!(got, expected);
    }
);

joinp_test_comments!(
    joinp_left_semi_comments,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("--left-semi");
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = make_rows(true, vec![svec!["Boston", "MA"], svec!["Buffalo", "NY"]]);
        assert_eq!(got, expected);
    }
);

joinp_test!(
    joinp_left_anti,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("--left-anti");
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = make_rows(
            true,
            vec![svec!["New York", "NY"], svec!["San Francisco", "CA"]],
        );
        assert_eq!(got, expected);
    }
);

joinp_test_comments!(
    joinp_left_anti_comments,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("--left-anti");
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = make_rows(
            true,
            vec![svec!["New York", "NY"], svec!["San Francisco", "CA"]],
        );
        assert_eq!(got, expected);
    }
);

#[test]
fn joinp_refuses_jsonl_input() {
    // #5126: joinp read a JSONL input with the CSV reader (its first line became the header),
    // so the join failed with a confusing ColumnNotFound. It now refuses it up front.
    let wrk = Workdir::new("joinp_refuses_jsonl_input");
    wrk.create_from_string(
        "s.jsonl",
        "{\"id\": 1, \"v\": \"a\"}\n{\"id\": 2, \"v\": \"b\"}\n",
    );
    wrk.create("k.csv", vec![svec!["id", "w"], svec!["1", "x"]]);
    // refused by its name, before the .sz is decompressed
    wrk.create_from_string("z.NDJSON.sz", "not read");

    for (left, right, jsonl) in [
        ("s.jsonl", "k.csv", "s.jsonl"),
        ("k.csv", "s.jsonl", "s.jsonl"),
        ("z.NDJSON.sz", "k.csv", "z.NDJSON.sz"),
    ] {
        let mut cmd = wrk.command("joinp");
        cmd.args(["id", left, "id", right]);
        let stderr = wrk.stderr_on_error(&mut cmd);
        assert!(
            stderr.contains(&format!(
                "{jsonl} is a JSONL/NDJSON file, which joinp can't read"
            )) && stderr.contains("qsv jsonl"),
            "unexpected stderr ({left} {right}): {stderr}"
        );
    }
}

#[test]
fn joinp_cross() {
    let wrk = Workdir::new("join_cross");
    wrk.create(
        "letters.csv",
        vec![svec!["h1", "h2"], svec!["a", "b"], svec!["c", "d"]],
    );
    wrk.create(
        "numbers.csv",
        vec![svec!["h3", "h4"], svec!["1", "2"], svec!["3", "4"]],
    );

    let mut cmd = wrk.command("joinp");
    cmd.arg("--cross").args(["letters.csv", "numbers.csv"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["h1", "h2", "h3", "h4"],
        svec!["a", "b", "1", "2"],
        svec!["a", "b", "3", "4"],
        svec!["c", "d", "1", "2"],
        svec!["c", "d", "3", "4"],
    ];
    // cross/non-equi joins ignore --maintain-order, so qsv defines no row order
    // here; assert content, not an incidental order.
    assert_eq!(
        crate::workdir::sorted_rows(got),
        crate::workdir::sorted_rows(expected)
    );
}

#[test]
fn joinp_cross_compress() {
    let wrk = Workdir::new("join_cross_compress");
    wrk.create(
        "letters.csv",
        vec![svec!["h1", "h2"], svec!["a", "b"], svec!["c", "d"]],
    );
    wrk.create(
        "numbers.csv",
        vec![svec!["h3", "h4"], svec!["1", "2"], svec!["3", "4"]],
    );

    let out_file = wrk.path("out.csv.sz").to_string_lossy().to_string();

    let mut cmd = wrk.command("joinp");
    cmd.arg("--cross")
        .args(["letters.csv", "numbers.csv"])
        .args(["--output", &out_file]);

    wrk.assert_success(&mut cmd);

    let mut cmd_2 = wrk.command("snappy"); // DevSkim: ignore DS126858
    cmd_2.arg("decompress").arg(&out_file); // DevSkim: ignore DS126858

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_2); // DevSkim: ignore DS126858
    let expected = vec![
        svec!["h1", "h2", "h3", "h4"],
        svec!["a", "b", "1", "2"],
        svec!["a", "b", "3", "4"],
        svec!["c", "d", "1", "2"],
        svec!["c", "d", "3", "4"],
    ];
    // cross/non-equi joins ignore --maintain-order, so qsv defines no row order
    // here; assert content, not an incidental order.
    assert_eq!(
        crate::workdir::sorted_rows(got),
        crate::workdir::sorted_rows(expected)
    );
}

#[test]
fn joinp_asof_date() {
    let wrk = Workdir::new("join_asof_date");
    wrk.create(
        "gdp.csv",
        vec![
            svec!["date", "gdp"],
            svec!["2016-01-01", "4164"],
            svec!["2017-01-01", "4411"],
            svec!["2018-01-01", "4566"],
            svec!["2019-01-01", "4696"],
        ],
    );
    wrk.create(
        "population.csv",
        vec![
            svec!["date", "population"],
            svec!["2016-05-12", "82.19"],
            svec!["2017-05-12", "82.66"],
            svec!["2018-05-12", "83.12"],
            svec!["2019-05-12", "83.52"],
        ],
    );

    let mut cmd = wrk.command("joinp");
    cmd.arg("--asof")
        .args(["date", "population.csv", "date", "gdp.csv"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["date", "population", "gdp"],
        svec!["2016-05-12", "82.19", "4164"],
        svec!["2017-05-12", "82.66", "4411"],
        svec!["2018-05-12", "83.12", "4566"],
        svec!["2019-05-12", "83.52", "4696"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn joinp_asof_date_compress() {
    let wrk = Workdir::new("join_asof_date_compress");
    wrk.create(
        "gdp.csv",
        vec![
            svec!["date", "gdp"],
            svec!["2016-01-01", "4164"],
            svec!["2017-01-01", "4411"],
            svec!["2018-01-01", "4566"],
            svec!["2019-01-01", "4696"],
        ],
    );
    wrk.create(
        "population.csv",
        vec![
            svec!["date", "population"],
            svec!["2016-05-12", "82.19"],
            svec!["2017-05-12", "82.66"],
            svec!["2018-05-12", "83.12"],
            svec!["2019-05-12", "83.52"],
        ],
    );

    let out_file = wrk.path("out.csv.sz").to_string_lossy().to_string();

    let mut cmd = wrk.command("joinp");
    cmd.arg("--asof")
        .args(["date", "population.csv", "date", "gdp.csv"])
        .args(["--output", &out_file]);

    wrk.assert_success(&mut cmd);

    let mut cmd_2 = wrk.command("snappy"); // DevSkim: ignore DS126858
    cmd_2.arg("decompress").arg(&out_file); // DevSkim: ignore DS126858

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_2); // DevSkim: ignore DS126858
    let expected = vec![
        svec!["date", "population", "gdp"],
        svec!["2016-05-12", "82.19", "4164"],
        svec!["2017-05-12", "82.66", "4411"],
        svec!["2018-05-12", "83.12", "4566"],
        svec!["2019-05-12", "83.52", "4696"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn joinp_asof_date_comments() {
    let wrk = Workdir::new("join_asof_date_comments");
    wrk.create(
        "gdp.csv",
        vec![
            svec!["#comment", "here"],
            svec!["date", "gdp"],
            svec!["2016-01-01", "4164"],
            svec!["2017-01-01", "4411"],
            svec!["2018-01-01", "4566"],
            svec!["2019-01-01", "4696"],
        ],
    );
    wrk.create(
        "population.csv",
        vec![
            svec!["date", "population"],
            svec!["2016-05-12", "82.19"],
            svec!["2017-05-12", "82.66"],
            svec!["#comment", "in the middle"],
            svec!["2018-05-12", "83.12"],
            svec!["2019-05-12", "83.52"],
        ],
    );

    let mut cmd = wrk.command("joinp");
    cmd.env("QSV_COMMENT_CHAR", "#");
    cmd.arg("--asof")
        .args(["date", "population.csv", "date", "gdp.csv"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["date", "population", "gdp"],
        svec!["2016-05-12", "82.19", "4164"],
        svec!["2017-05-12", "82.66", "4411"],
        svec!["2018-05-12", "83.12", "4566"],
        svec!["2019-05-12", "83.52", "4696"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn joinp_asofby_1() {
    let wrk = Workdir::new("join_asofby_timeseries");
    wrk.create(
        "trades.csv",
        vec![
            svec!["time", "ticker", "groups_numeric", "bid"],
            svec!["2016-01-01 12:23:00", "MSFT", "1", "51.95"],
            svec!["2016-01-01 12:38:00", "MSFT", "1", "51.95"],
            svec!["2016-01-01 12:48:00", "GOOG", "2", "720.77"],
            svec!["2016-01-01 12:48:00", "GOOG", "2", "720.92"],
            svec!["2016-01-01 12:48:00", "AAPL", "3", "98.0"],
        ],
    );
    wrk.create(
        "quotes.csv",
        vec![
            svec!["time", "ticker", "groups_numeric", "bid"],
            svec!["2016-01-01 12:23:00", "GOOG", "2", "720.50"],
            svec!["2016-01-01 12:23:00", "MSFT", "1", "51.95"],
            svec!["2016-01-01 12:30:00", "MSFT", "1", "51.97"],
            svec!["2016-01-01 12:41:00", "MSFT", "1", "51.99"],
            svec!["2016-01-01 12:48:00", "GOOG", "2", "720.50"],
            svec!["2016-01-01 12:49:00", "AAPL", "3", "97.99"],
            svec!["2016-01-01 12:52:00", "GOOG", "2", "720.50"],
            svec!["2016-01-01 12:55:00", "MSFT", "1", "52.01"],
        ],
    );

    let mut cmd = wrk.command("joinp");
    cmd.arg("--asof")
        .args(["time", "trades.csv", "time", "quotes.csv"])
        .args(["--left-by", "ticker"])
        .args(["--right-by", "ticker"])
        .args(["--datetime-format", "%Y-%m-%d %H:%M"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec![
            "time",
            "ticker",
            "groups_numeric",
            "bid",
            "groups_numeric_right",
            "bid_right"
        ],
        svec!["2016-01-01 12:23", "MSFT", "1", "51.95", "", ""],
        svec!["2016-01-01 12:38", "MSFT", "1", "51.95", "1", "51.97"],
        svec!["2016-01-01 12:48", "GOOG", "2", "720.77", "2", "720.5"],
        svec!["2016-01-01 12:48", "GOOG", "2", "720.92", "2", "720.5"],
        svec!["2016-01-01 12:48", "AAPL", "3", "98.0", "", ""],
    ];
    assert_eq!(got, expected);
}

#[test]
fn joinp_asofby_left_place_date() {
    let wrk = Workdir::new("join_asofby_left_place_date");
    wrk.create(
        "gdp.csv",
        vec![
            svec!["date", "gdp", "place"],
            svec!["2016-01-01", "4164", "US"],
            svec!["2017-01-01", "4411", "US"],
            svec!["2018-01-01", "4566", "Asia"],
            svec!["2019-01-01", "4696", "EU"],
        ],
    );
    wrk.create(
        "population.csv",
        vec![
            svec!["date", "population", "place"],
            svec!["2016-05-12", "82.19", "US"],
            svec!["2017-05-12", "82.66", "US"],
            svec!["2018-05-12", "83.12", "Asia"],
            svec!["2018-05-12", "84.12", "Asia"],
            svec!["2019-05-12", "83.52", "EU"],
        ],
    );

    let mut cmd = wrk.command("joinp");
    cmd.arg("--asof")
        .args(["date", "population.csv", "date", "gdp.csv"])
        .args(["--left-by", "place"]);

    let got = wrk.stderr_on_error(&mut cmd);
    assert!(
        got.contains("--left-by and --right-by must be used together"),
        "{got}"
    );
}

#[test]
fn joinp_asofby_right_place_date() {
    let wrk = Workdir::new("join_asofby_right_place_date");
    wrk.create(
        "gdp.csv",
        vec![
            svec!["date", "gdp", "place"],
            svec!["2016-01-01", "4164", "US"],
            svec!["2017-01-01", "4411", "US"],
            svec!["2018-01-01", "4566", "Asia"],
            svec!["2019-01-01", "4696", "EU"],
        ],
    );
    wrk.create(
        "population.csv",
        vec![
            svec!["date", "population", "place"],
            svec!["2016-05-12", "82.19", "US"],
            svec!["2017-05-12", "82.66", "US"],
            svec!["2018-05-12", "83.12", "Asia"],
            svec!["2018-05-12", "84.12", "Asia"],
            svec!["2019-05-12", "83.52", "EU"],
        ],
    );

    let mut cmd = wrk.command("joinp");
    cmd.arg("--asof")
        .args(["date", "population.csv", "date", "gdp.csv"])
        .args(["--right-by", "place"]);

    let got = wrk.stderr_on_error(&mut cmd);
    assert!(
        got.contains("--left-by and --right-by must be used together"),
        "{got}"
    );
}

#[test]
fn joinp_asofby_leftright_place_date() {
    let wrk = Workdir::new("join_asofby_leftright_place_date");
    wrk.create(
        "gdp.csv",
        vec![
            svec!["date", "gdp", "place"],
            svec!["2016-01-01", "4164", "US"],
            svec!["2017-01-01", "4411", "US"],
            svec!["2018-01-01", "4566", "Asia"],
            svec!["2019-01-01", "4696", "EU"],
        ],
    );
    wrk.create(
        "population.csv",
        vec![
            svec!["date", "population", "other_place"],
            svec!["2016-05-12", "82.19", "US"],
            svec!["2017-05-12", "82.66", "US"],
            svec!["2018-05-12", "83.12", "Asia"],
            svec!["2018-05-12", "84.12", "Asia"],
            svec!["2019-05-12", "83.52", "EU"],
        ],
    );

    let mut cmd = wrk.command("joinp");
    cmd.arg("--asof")
        .args(["date", "population.csv", "date", "gdp.csv"])
        .args(["--left-by", "other_place"])
        .args(["--right-by", "place"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["date", "population", "other_place", "gdp"],
        svec!["2016-05-12", "82.19", "US", "4164"],
        svec!["2017-05-12", "82.66", "US", "4411"],
        svec!["2018-05-12", "83.12", "Asia", "4566"],
        svec!["2018-05-12", "84.12", "Asia", "4566"],
        svec!["2019-05-12", "83.52", "EU", "4696"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn joinp_asofby_multiple_columns() {
    let wrk = Workdir::new("joinp_asofby_multiple_columns");
    wrk.create(
        "trades.csv",
        vec![
            svec!["day", "ticker", "venue"],
            svec!["9", "A", "X"],
            svec!["9", "B", "Y"],
        ],
    );
    wrk.create(
        "quotes.csv",
        vec![
            svec!["day", "market", "symbol", "price"],
            svec!["1", "X", "A", "10"],
            svec!["2", "Y", "A", "20"],
            svec!["3", "X", "B", "30"],
        ],
    );

    let mut cmd = wrk.command("joinp");
    cmd.arg("--asof")
        .args(["day", "trades.csv", "day", "quotes.csv"])
        .args(["--left-by", "ticker,venue"])
        .args(["--right-by", "symbol,market"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // the later A/Y and B/X quotes only match one of the two columns
    let expected = vec![
        svec!["day", "ticker", "venue", "price"],
        svec!["9", "A", "X", "10"],
        svec!["9", "B", "Y", ""],
    ];
    assert_eq!(got, expected);
}

// Up to 30.0.0, these options were spelled with an underscore, and their values were ignored.
#[test]
fn joinp_asofby_underscore_spelling() {
    let wrk = Workdir::new("joinp_asofby_underscore_spelling");
    wrk.create(
        "trades.csv",
        vec![svec!["day", "ticker"], svec!["5", "A"], svec!["6", "B"]],
    );
    wrk.create(
        "quotes.csv",
        vec![
            svec!["day", "symbol", "price"],
            svec!["1", "A", "10"],
            svec!["2", "B", "20"],
            svec!["3", "C", "30"],
        ],
    );
    let expected = vec![
        svec!["day", "ticker", "price"],
        svec!["5", "A", "10"],
        svec!["6", "B", "20"],
    ];

    for by_args in [
        vec!["--left-by", "ticker", "--right-by", "symbol"],
        vec!["--left_by", "ticker", "--right_by", "symbol"],
        vec!["--left_by=ticker", "--right_by=symbol"],
    ] {
        let mut cmd = wrk.command("joinp");
        cmd.arg("--asof")
            .args(&by_args)
            .args(["day", "trades.csv", "day", "quotes.csv"]);
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        assert_eq!(got, expected, "{by_args:?}");
    }
}

#[test]
fn joinp_asof_nearest_date() {
    let wrk = Workdir::new("join_asof_nearest_date");
    wrk.create(
        "gdp.csv",
        vec![
            svec!["date", "gdp"],
            svec!["2016-01-01", "4164"],
            svec!["2017-01-22", "4422"],
            svec!["2017-01-10", "4410"],
            svec!["2018-01-01", "4501"],
            svec!["2018-01-05", "4505"],
            svec!["2018-01-14", "4514"],
            svec!["2019-01-01", "4696"],
        ],
    );
    wrk.create(
        "population.csv",
        vec![
            svec!["date", "population"],
            svec!["2016-05-12", "82.19"],
            svec!["2017-05-12", "82.66"],
            svec!["2018-05-12", "83.12"],
            svec!["2019-05-12", "83.52"],
        ],
    );

    let mut cmd = wrk.command("joinp");
    cmd.arg("--asof").args(["--strategy", "nearest"]).args([
        "date",
        "population.csv",
        "date",
        "gdp.csv",
    ]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["date", "population", "gdp"],
        svec!["2016-05-12", "82.19", "4164"],
        svec!["2017-05-12", "82.66", "4422"],
        svec!["2018-05-12", "83.12", "4514"],
        svec!["2019-05-12", "83.52", "4696"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn joinp_asof_date_diffcolnames() {
    let wrk = Workdir::new("join_asof_date_diffcolnames");
    wrk.create(
        "gdp.csv",
        vec![
            svec!["gdp_date", "gdp"],
            svec!["2016-01-01", "4164"],
            svec!["2017-01-01", "4411"],
            svec!["2018-01-01", "4566"],
            svec!["2019-01-01", "4696"],
        ],
    );
    wrk.create(
        "population.csv",
        vec![
            svec!["pop_date", "population"],
            svec!["2016-05-12", "82.19"],
            svec!["2017-05-12", "82.66"],
            svec!["2018-05-12", "83.12"],
            svec!["2019-05-12", "83.52"],
        ],
    );

    let mut cmd = wrk.command("joinp");
    cmd.arg("--asof")
        .args(["pop_date", "population.csv", "gdp_date", "gdp.csv"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["pop_date", "population", "gdp_date", "gdp"],
        svec!["2016-05-12", "82.19", "2016-01-01", "4164"],
        svec!["2017-05-12", "82.66", "2017-01-01", "4411"],
        svec!["2018-05-12", "83.12", "2018-01-01", "4566"],
        svec!["2019-05-12", "83.52", "2019-01-01", "4696"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn joinp_asof_date_diffcolnames_sqlfilter() {
    let wrk = Workdir::new("join_asof_date_diffcolnames_sqlfilter");
    wrk.create(
        "gdp.csv",
        vec![
            svec!["gdp_date", "gdp"],
            svec!["2016-01-01", "4164"],
            svec!["2017-01-01", "4411"],
            svec!["2018-01-01", "4566"],
            svec!["2019-01-01", "4696"],
        ],
    );
    wrk.create(
        "population.csv",
        vec![
            svec!["pop_date", "population"],
            svec!["2016-05-12", "82.19"],
            svec!["2017-05-12", "82.66"],
            svec!["2018-05-12", "83.12"],
            svec!["2019-05-12", "83.52"],
        ],
    );

    let mut cmd = wrk.command("joinp");
    cmd.arg("--asof")
        .args(["pop_date", "population.csv", "gdp_date", "gdp.csv"])
        .args([
            "--sql-filter",
            "select pop_date, gdp from join_result where gdp > 4500",
        ]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["pop_date", "gdp"],
        svec!["2018-05-12", "4566"],
        svec!["2019-05-12", "4696"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn joinp_ignore_case() {
    let wrk = Workdir::new("joinp_ignore_case");

    // Create test data with mixed case cities
    wrk.create(
        "cities_mixed.csv",
        vec![
            svec!["city", "state"],
            svec!["BOSTON", "MA"],
            svec!["new york", "NY"],
            svec!["San Francisco", "CA"],
            svec!["BUFFALO", "NY"],
        ],
    );

    wrk.create(
        "places_mixed.csv",
        vec![
            svec!["city", "place"],
            svec!["Boston", "Logan Airport"],
            svec!["boston", "Boston Garden"],
            svec!["BUFFALO", "Ralph Wilson Stadium"],
            svec!["orlando", "Disney World"],
        ],
    );

    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["city", "cities_mixed.csv", "city", "places_mixed.csv"])
        .arg("--ignore-case");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["city", "state", "city_right", "place"],
        svec!["BOSTON", "MA", "Boston", "Logan Airport"],
        svec!["BOSTON", "MA", "boston", "Boston Garden"],
        svec!["BUFFALO", "NY", "BUFFALO", "Ralph Wilson Stadium"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn joinp_ignore_case_maintain_order_right() {
    let wrk = Workdir::new("joinp_mo_r");

    // Create test data with mixed case cities
    wrk.create(
        "cities_mixed.csv",
        vec![
            svec!["city", "state"],
            svec!["BOSTON", "MA"],
            svec!["new york", "NY"],
            svec!["San Francisco", "CA"],
            svec!["BUFFALO", "NY"],
        ],
    );

    wrk.create(
        "places_mixed.csv",
        vec![
            svec!["city", "place"],
            svec!["Boston", "Logan Airport"],
            svec!["boston", "Boston Garden"],
            svec!["BUFFALO", "Ralph Wilson Stadium"],
            svec!["orlando", "Disney World"],
            svec!["new York", "Madison Square Garden"],
            svec!["san francisco", "Fisherman's Wharf"],
        ],
    );

    let mut cmd = wrk.command("joinp");
    cmd.args(["city", "cities_mixed.csv", "city", "places_mixed.csv"])
        .arg("--ignore-case")
        .args(["--maintain-order", "right"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["city", "state", "city_right", "place"],
        svec!["BOSTON", "MA", "Boston", "Logan Airport"],
        svec!["BOSTON", "MA", "boston", "Boston Garden"],
        svec!["BUFFALO", "NY", "BUFFALO", "Ralph Wilson Stadium"],
        svec!["new york", "NY", "new York", "Madison Square Garden"],
        svec!["San Francisco", "CA", "san francisco", "Fisherman's Wharf"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn joinp_ignore_case_maintain_order_left() {
    let wrk = Workdir::new("joinp_mo_l");

    // Create test data with mixed case cities
    wrk.create(
        "cities_mixed.csv",
        vec![
            svec!["city", "state"],
            svec!["BOSTON", "MA"],
            svec!["new york", "NY"],
            svec!["San Francisco", "CA"],
            svec!["BUFFALO", "NY"],
        ],
    );

    wrk.create(
        "places_mixed.csv",
        vec![
            svec!["city", "place"],
            svec!["Boston", "Logan Airport"],
            svec!["boston", "Boston Garden"],
            svec!["BUFFALO", "Ralph Wilson Stadium"],
            svec!["orlando", "Disney World"],
            svec!["new York", "Madison Square Garden"],
            svec!["san francisco", "Fisherman's Wharf"],
        ],
    );

    let mut cmd = wrk.command("joinp");
    cmd.args(["city", "cities_mixed.csv", "city", "places_mixed.csv"])
        .arg("--ignore-case")
        .args(["--maintain-order", "left"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // "left" only orders by the left row (see --maintain-order in the USAGE): BOSTON matches
    // two right rows, which are tied, so their relative order is unspecified, and Polars does
    // vary it between runs. Check the left order exactly, and the tied rows as a set.
    let left_order: Vec<&str> = got.iter().skip(1).map(|row| row[0].as_str()).collect();
    assert_eq!(
        left_order,
        ["BOSTON", "BOSTON", "new york", "San Francisco", "BUFFALO"]
    );

    let mut got_rows = got;
    let mut expected = vec![
        svec!["city", "state", "city_right", "place"],
        svec!["BOSTON", "MA", "Boston", "Logan Airport"],
        svec!["BOSTON", "MA", "boston", "Boston Garden"],
        svec!["new york", "NY", "new York", "Madison Square Garden"],
        svec!["San Francisco", "CA", "san francisco", "Fisherman's Wharf"],
        svec!["BUFFALO", "NY", "BUFFALO", "Ralph Wilson Stadium"],
    ];
    got_rows[1..].sort();
    expected[1..].sort();
    assert_eq!(got_rows, expected);
}

#[test]
fn joinp_ignore_case_maintain_order_left_right() {
    let wrk = Workdir::new("joinp_mo_lr");

    // Create test data with mixed case cities
    wrk.create(
        "cities_mixed.csv",
        vec![
            svec!["city", "state"],
            svec!["BOSTON", "MA"],
            svec!["new york", "NY"],
            svec!["San Francisco", "CA"],
            svec!["BUFFALO", "NY"],
        ],
    );

    wrk.create(
        "places_mixed.csv",
        vec![
            svec!["city", "place"],
            svec!["Boston", "Logan Airport"],
            svec!["boston", "Boston Garden"],
            svec!["BUFFALO", "Ralph Wilson Stadium"],
            svec!["orlando", "Disney World"],
            svec!["new York", "Madison Square Garden"],
            svec!["san francisco", "Fisherman's Wharf"],
        ],
    );

    let mut cmd = wrk.command("joinp");
    cmd.args(["city", "cities_mixed.csv", "city", "places_mixed.csv"])
        .arg("--ignore-case")
        .args(["--maintain-order", "left_right"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["city", "state", "city_right", "place"],
        svec!["BOSTON", "MA", "Boston", "Logan Airport"],
        svec!["BOSTON", "MA", "boston", "Boston Garden"],
        svec!["new york", "NY", "new York", "Madison Square Garden"],
        svec!["San Francisco", "CA", "san francisco", "Fisherman's Wharf"],
        svec!["BUFFALO", "NY", "BUFFALO", "Ralph Wilson Stadium"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn joinp_ignore_case_maintain_order_right_left() {
    let wrk = Workdir::new("joinp_mo_rl");

    // Create test data with mixed case cities
    wrk.create(
        "cities_mixed.csv",
        vec![
            svec!["city", "state"],
            svec!["BOSTON", "MA"],
            svec!["new york", "NY"],
            svec!["San Francisco", "CA"],
            svec!["BUFFALO", "NY"],
        ],
    );

    wrk.create(
        "places_mixed.csv",
        vec![
            svec!["city", "place"],
            svec!["Boston", "Logan Airport"],
            svec!["boston", "Boston Garden"],
            svec!["BUFFALO", "Ralph Wilson Stadium"],
            svec!["orlando", "Disney World"],
            svec!["new York", "Madison Square Garden"],
            svec!["san francisco", "Fisherman's Wharf"],
        ],
    );

    let mut cmd = wrk.command("joinp");
    cmd.args(["city", "cities_mixed.csv", "city", "places_mixed.csv"])
        .arg("--ignore-case")
        .args(["--maintain-order", "right_left"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["city", "state", "city_right", "place"],
        svec!["BOSTON", "MA", "Boston", "Logan Airport"],
        svec!["BOSTON", "MA", "boston", "Boston Garden"],
        svec!["BUFFALO", "NY", "BUFFALO", "Ralph Wilson Stadium"],
        svec!["new york", "NY", "new York", "Madison Square Garden"],
        svec!["San Francisco", "CA", "san francisco", "Fisherman's Wharf"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn joinp_filter_pattern_matching() {
    let wrk = Workdir::new("joinp_filter_pattern_matching");

    // Create test data with pattern matching scenarios
    wrk.create(
        "prefixes.csv",
        vec![
            svec!["code", "description"],
            svec!["ABC", "Alpha Beta Charlie"],
            svec!["XYZ", "X-ray Yankee Zulu"],
            svec!["123", "One Two Three"],
        ],
    );

    wrk.create(
        "values.csv",
        vec![
            svec!["id", "value"],
            svec!["ABC123", "First"],
            svec!["ABCDEF", "Second"],
            svec!["XYZ789", "Third"],
            svec!["123456", "Fourth"],
            svec!["TEST123", "Fifth"],
            svec!["DEF123", "Sixth"],
        ],
    );

    // Test 1: Right starts-with left
    let mut cmd = wrk.command("joinp");
    cmd.args(["code", "prefixes.csv", "id", "values.csv"])
        .arg("--cross")
        .args([
            "--sql-filter",
            "select * from join_result where STARTS_WITH(id, code)",
        ]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["code", "description", "id", "value"],
        svec!["ABC", "Alpha Beta Charlie", "ABC123", "First"],
        svec!["ABC", "Alpha Beta Charlie", "ABCDEF", "Second"],
        svec!["XYZ", "X-ray Yankee Zulu", "XYZ789", "Third"],
        svec!["123", "One Two Three", "123456", "Fourth"],
    ];
    // cross/non-equi joins ignore --maintain-order, so qsv defines no row order
    // here; assert content, not an incidental order.
    assert_eq!(
        crate::workdir::sorted_rows(got),
        crate::workdir::sorted_rows(expected)
    );

    // Test 2: Right contains left
    let mut cmd = wrk.command("joinp");
    cmd.args(["code", "prefixes.csv", "id", "values.csv"])
        .arg("--cross")
        .args([
            "--sql-filter",
            "select * from join_result where STRPOS(id, code) > 0",
        ]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["code", "description", "id", "value"],
        svec!["ABC", "Alpha Beta Charlie", "ABC123", "First"],
        svec!["ABC", "Alpha Beta Charlie", "ABCDEF", "Second"],
        svec!["XYZ", "X-ray Yankee Zulu", "XYZ789", "Third"],
        svec!["123", "One Two Three", "ABC123", "First"],
        svec!["123", "One Two Three", "123456", "Fourth"],
        svec!["123", "One Two Three", "TEST123", "Fifth"],
        svec!["123", "One Two Three", "DEF123", "Sixth"],
    ];
    assert_eq!(
        crate::workdir::sorted_rows(got),
        crate::workdir::sorted_rows(expected)
    );

    // Test 3: Right ends-with left
    let mut cmd = wrk.command("joinp");
    cmd.args(["code", "prefixes.csv", "id", "values.csv"])
        .arg("--cross")
        .args([
            "--sql-filter",
            "select * from join_result where ENDS_WITH(id, code)",
        ]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["code", "description", "id", "value"],
        svec!["123", "One Two Three", "ABC123", "First"],
        svec!["123", "One Two Three", "TEST123", "Fifth"],
        svec!["123", "One Two Three", "DEF123", "Sixth"],
    ];
    assert_eq!(
        crate::workdir::sorted_rows(got),
        crate::workdir::sorted_rows(expected)
    );

    // Create reversed test data for left-side pattern matching
    wrk.create(
        "full_codes.csv",
        vec![
            svec!["code", "description"],
            svec!["ABC123", "Full Code 1"],
            svec!["ABCDEF", "Full Code 2"],
            svec!["XYZ789", "Full Code 3"],
        ],
    );

    wrk.create(
        "patterns.csv",
        vec![
            svec!["pattern", "meaning"],
            svec!["ABC", "Alpha Beta Charlie"],
            svec!["123", "One Two Three"],
            svec!["XYZ", "X-ray Yankee Zulu"],
        ],
    );

    // Test 4: Left starts-with right
    let mut cmd = wrk.command("joinp");
    cmd.args(["code", "full_codes.csv", "pattern", "patterns.csv"])
        .arg("--cross")
        .args([
            "--sql-filter",
            "select * from join_result where STARTS_WITH(code, pattern)",
        ]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["code", "description", "pattern", "meaning"],
        svec!["ABC123", "Full Code 1", "ABC", "Alpha Beta Charlie"],
        svec!["ABCDEF", "Full Code 2", "ABC", "Alpha Beta Charlie"],
        svec!["XYZ789", "Full Code 3", "XYZ", "X-ray Yankee Zulu"],
    ];
    assert_eq!(
        crate::workdir::sorted_rows(got),
        crate::workdir::sorted_rows(expected)
    );

    // Test 5: Left contains right
    let mut cmd = wrk.command("joinp");
    cmd.args(["code", "full_codes.csv", "pattern", "patterns.csv"])
        .arg("--cross")
        .args([
            "--sql-filter",
            "select * from join_result where STRPOS(code, pattern) > 0",
        ]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["code", "description", "pattern", "meaning"],
        svec!["ABC123", "Full Code 1", "ABC", "Alpha Beta Charlie"],
        svec!["ABC123", "Full Code 1", "123", "One Two Three"],
        svec!["ABCDEF", "Full Code 2", "ABC", "Alpha Beta Charlie"],
        svec!["XYZ789", "Full Code 3", "XYZ", "X-ray Yankee Zulu"],
    ];
    assert_eq!(
        crate::workdir::sorted_rows(got),
        crate::workdir::sorted_rows(expected)
    );

    // Test 6: Left ends-with right
    let mut cmd = wrk.command("joinp");
    cmd.args(["code", "full_codes.csv", "pattern", "patterns.csv"])
        .arg("--cross")
        .args([
            "--sql-filter",
            "select * from join_result where ENDS_WITH(code, pattern)",
        ]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["code", "description", "pattern", "meaning"],
        svec!["ABC123", "Full Code 1", "123", "One Two Three"],
    ];
    assert_eq!(
        crate::workdir::sorted_rows(got),
        crate::workdir::sorted_rows(expected)
    );
}

#[test]
fn test_joinp_cache_schema() {
    let wrk = Workdir::new("joinp_cache_schema");

    // Create test files based on issue #2369
    wrk.create(
        "left.csv",
        vec![
            svec!["id", "has_text", "col3", "col4", "col5"],
            svec!["1", "1", "a", "b", "c"],
            svec!["2", "0", "d", "e", "f"],
            svec!["3", "1", "g", "h", "i"],
            svec!["4", "0", "j", "k", "l"],
            svec!["5", "1", "m", "n", "o"],
        ],
    );

    wrk.create(
        "right.csv",
        vec![
            svec!["id", "has_text"],
            svec!["1", "1"],
            svec!["2", "0"],
            svec!["4", "0"],
        ],
    );

    // Test 1: No schema caching (default)
    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["has_text", "left.csv", "has_text", "right.csv"]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["id", "has_text", "col3", "col4", "col5", "id_right"],
        svec!["1", "1", "a", "b", "c", "1"],
        svec!["2", "0", "d", "e", "f", "2"],
        svec!["2", "0", "d", "e", "f", "4"],
        svec!["3", "1", "g", "h", "i", "1"],
        svec!["4", "0", "j", "k", "l", "2"],
        svec!["4", "0", "j", "k", "l", "4"],
        svec!["5", "1", "m", "n", "o", "1"],
    ];
    assert_eq!(got, expected);

    // Test 2: Cache inferred schema
    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["has_text", "left.csv", "has_text", "right.csv"])
        .arg("--cache-schema")
        .arg("1");

    // success is expected as has_text is no longer interpreted as bool
    // confirms bug reported in https://github.com/dathere/qsv/issues/2369 no longer exists
    wrk.assert_success(&mut cmd);

    // Verify schema files were created
    assert!(wrk.path("left.csv.pschema.json").exists());
    assert!(wrk.path("right.csv.pschema.json").exists());

    // Test 3: Use string schema for all columns
    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["has_text", "left.csv", "has_text", "right.csv"])
        .arg("--cache-schema")
        .arg("-1");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, expected);

    // Test 4: Use and cache string schema
    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["has_text", "left.csv", "has_text", "right.csv"])
        .arg("--cache-schema")
        .arg("-2");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, expected);

    // Test 5: Invalid cache-schema value
    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["has_text", "left.csv", "has_text", "right.csv"])
        .arg("--cache-schema")
        .arg("2");
    wrk.assert_err(&mut cmd);
}

joinp_test!(
    joinp_right_semi,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("--right-semi");
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = vec![
            svec!["city", "place"],
            svec!["Boston", "Logan Airport"],
            svec!["Boston", "Boston Garden"],
            svec!["Buffalo", "Ralph Wilson Stadium"],
        ];
        assert_eq!(got, expected);
    }
);

joinp_test_tab!(
    joinp_right_semi_tab,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("--right-semi");
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = vec![
            svec!["city", "place"],
            svec!["Boston", "Logan Airport"],
            svec!["Boston", "Boston Garden"],
            svec!["Buffalo", "Ralph Wilson Stadium"],
        ];
        assert_eq!(got, expected);
    }
);

joinp_test_comments!(
    joinp_right_semi_comments,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("--right-semi");
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = vec![
            svec!["city", "place"],
            svec!["Boston", "Logan Airport"],
            svec!["Boston", "Boston Garden"],
            svec!["Buffalo", "Ralph Wilson Stadium"],
        ];
        assert_eq!(got, expected);
    }
);

joinp_test!(
    joinp_right_anti,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("--right-anti");
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = vec![svec!["city", "place"], svec!["Orlando", "Disney World"]];
        assert_eq!(got, expected);
    }
);

joinp_test_tab!(
    joinp_right_anti_tab,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("--right-anti");
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = vec![svec!["city", "place"], svec!["Orlando", "Disney World"]];
        assert_eq!(got, expected);
    }
);

joinp_test_comments!(
    joinp_right_anti_comments,
    |wrk: Workdir, mut cmd: process::Command| {
        cmd.arg("--right-anti");
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = vec![svec!["city", "place"], svec!["Orlando", "Disney World"]];
        assert_eq!(got, expected);
    }
);

#[test]
fn joinp_ignore_leading_zero() {
    let wrk = Workdir::new("joinp_ignore_leading_zero");

    wrk.create(
        "left.csv",
        vec![
            svec!["id", "value"],
            svec!["001", "a"],
            svec!["02", "b"],
            svec!["3", "c"],
        ],
    );

    wrk.create(
        "right.csv",
        vec![
            svec!["id", "desc"],
            svec!["1", "one"],
            svec!["02", "two"],
            svec!["003", "three"],
        ],
    );

    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["id", "left.csv", "id", "right.csv"]).arg("-z");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    // note that id and id_right have been stripped of leading zeros
    // this is because Polars inferred the schema as all integers
    // and automatically converted the values to integers
    let expected = vec![
        svec!["id", "value", "id_right", "desc"],
        svec!["1", "a", "1", "one"],
        svec!["2", "b", "2", "two"],
        svec!["3", "c", "3", "three"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn joinp_ignore_leading_zero_string_schema() {
    let wrk = Workdir::new("joinp_ignore_leading_zero_string_schema");

    wrk.create(
        "left.csv",
        vec![
            svec!["id", "value"],
            svec!["001", "a"],
            svec!["02", "b"],
            svec!["3", "c"],
        ],
    );

    wrk.create(
        "right.csv",
        vec![
            svec!["id", "desc"],
            svec!["1", "one"],
            svec!["02", "two"],
            svec!["003", "three"],
        ],
    );

    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["id", "left.csv", "id", "right.csv"])
        .arg("-z")
        .args(["--cache-schema", "-2"]); // force schema to all String types

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    // note that id and id_right have been stripped of leading zeros
    // this is because Polars inferred the schema as all integers
    // and automatically converted the values to integers
    let expected = vec![
        svec!["id", "value", "id_right", "desc"],
        svec!["001", "a", "1", "one"],
        svec!["02", "b", "02", "two"],
        svec!["3", "c", "003", "three"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn joinp_ignore_leading_zero_with_non_numeric() {
    let wrk = Workdir::new("joinp_ignore_leading_zero_with_non_numeric");

    wrk.create(
        "left.csv",
        vec![
            svec!["code", "value"],
            svec!["001A", "a"],
            svec!["02B", "b"],
            svec!["ABC", "c"],
        ],
    );

    wrk.create(
        "right.csv",
        vec![
            svec!["code", "desc"],
            svec!["1A", "one"],
            svec!["0002B", "two"],
            svec!["ABC", "three"],
        ],
    );

    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["code", "left.csv", "code", "right.csv"])
        .arg("--ignore-leading-zeros");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["code", "value", "code_right", "desc"],
        svec!["001A", "a", "1A", "one"],
        svec!["02B", "b", "0002B", "two"],
        svec!["ABC", "c", "ABC", "three"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn joinp_ignore_leading_zero_multiple_columns() {
    let wrk = Workdir::new("joinp_ignore_leading_zero_multiple_columns");

    wrk.create(
        "left.csv",
        vec![
            svec!["id", "code", "value"],
            svec!["001", "001A", "a"],
            svec!["02", "02B", "b"],
            svec!["3", "ABC", "c"],
        ],
    );

    wrk.create(
        "right.csv",
        vec![
            svec!["id", "code", "desc"],
            svec!["1", "1A", "one"],
            svec!["002", "0002B", "two"],
            svec!["03", "ABC", "three"],
        ],
    );

    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["id,code", "left.csv", "id,code", "right.csv"])
        .arg("--ignore-leading-zeros")
        .args(["--cache-schema", "-2"]); // force schema to all String types

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["id", "code", "value", "id_right", "code_right", "desc"],
        svec!["001", "001A", "a", "1", "1A", "one"],
        svec!["02", "02B", "b", "002", "0002B", "two"],
        svec!["3", "ABC", "c", "03", "ABC", "three"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn joinp_ignore_case_and_leading_zeros() {
    let wrk = Workdir::new("joinp_ignore_case_and_leading_zeros");

    wrk.create(
        "left.csv",
        vec![
            svec!["id", "code", "value"],
            svec!["001", "001abc", "a"],
            svec!["02", "02DEF", "b"],
            svec!["3", "XYZ", "c"],
        ],
    );

    wrk.create(
        "right.csv",
        vec![
            svec!["id", "code", "desc"],
            svec!["1", "00001ABC", "one"],
            svec!["002", "0002def", "two"],
            svec!["03", "xyz", "three"],
        ],
    );

    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["id,code", "left.csv", "id,code", "right.csv"])
        .arg("--ignore-leading-zeros")
        .arg("--ignore-case")
        .args(["--cache-schema", "-2"]); // force schema to all String types

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["id", "code", "value", "id_right", "code_right", "desc"],
        svec!["001", "001abc", "a", "1", "00001ABC", "one"],
        svec!["02", "02DEF", "b", "002", "0002def", "two"],
        svec!["3", "XYZ", "c", "03", "xyz", "three"],
    ];
    assert_eq!(got, expected);
}
#[test]
fn joinp_ignore_case_and_leading_zeros_coalesce() {
    let wrk = Workdir::new("joinp_ignore_case_and_leading_zeros_coalesce");

    wrk.create(
        "left.csv",
        vec![
            svec!["id", "code", "value"],
            svec!["001", "001abc", "a"],
            svec!["02", "02DEF", "b"],
            svec!["3", "XYZ", "c"],
        ],
    );

    wrk.create(
        "right.csv",
        vec![
            svec!["id", "code", "desc"],
            svec!["1", "00001ABC", "one"],
            svec!["002", "0002def", "two"],
            svec!["03", "xyz", "three"],
        ],
    );

    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["id,code", "left.csv", "id,code", "right.csv"])
        .arg("--ignore-leading-zeros")
        .arg("--ignore-case")
        .arg("--coalesce")
        .args(["--cache-schema", "-2"]); // force schema to all String types

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["id", "code", "value", "desc"],
        svec!["001", "001abc", "a", "one"],
        svec!["02", "02DEF", "b", "two"],
        svec!["3", "XYZ", "c", "three"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn joinp_non_equi_greater_than() {
    let wrk = Workdir::new("joinp_non_equi_greater_than");

    // Create test data with numeric values to compare
    let prices = vec![
        svec!["item", "price"],
        svec!["apple", "1.00"],
        svec!["banana", "2.00"],
        svec!["orange", "3.00"],
    ];
    let budgets = vec![
        svec!["customer", "budget"],
        svec!["Alice", "2.50"],
        svec!["Bob", "1.50"],
        svec!["Carol", "3.50"],
    ];

    wrk.create("prices.csv", prices);
    wrk.create("budgets.csv", budgets);

    let mut cmd = wrk.command("joinp");
    cmd.arg("--non-equi")
        .arg("budget_right > price_left")
        .args(["prices.csv", "budgets.csv"])
        .args(["--float-precision", "2"]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["item_left", "price_left", "customer_right", "budget_right"],
        svec!["apple", "1.00", "Bob", "1.50"],
        svec!["apple", "1.00", "Alice", "2.50"],
        svec!["apple", "1.00", "Carol", "3.50"],
        svec!["banana", "2.00", "Alice", "2.50"],
        svec!["banana", "2.00", "Carol", "3.50"],
        svec!["orange", "3.00", "Carol", "3.50"],
    ];
    // cross/non-equi joins ignore --maintain-order, so qsv defines no row order
    // here; assert content, not an incidental order.
    assert_eq!(
        crate::workdir::sorted_rows(got),
        crate::workdir::sorted_rows(expected)
    );
}

#[test]
fn joinp_non_equi_less_than() {
    let wrk = Workdir::new("joinp_non_equi_less_than");

    let dates = vec![
        svec!["event", "date"],
        svec!["meeting", "2024-01-01"],
        svec!["party", "2024-06-15"],
        svec!["conference", "2024-12-31"],
    ];
    let deadlines = vec![
        svec!["task", "deadline"],
        svec!["report", "2024-03-01"],
        svec!["presentation", "2024-07-01"],
        svec!["review", "2024-12-15"],
    ];

    wrk.create("events.csv", dates);
    wrk.create("deadlines.csv", deadlines);

    let mut cmd = wrk.command("joinp");
    cmd.arg("--non-equi")
        .arg("date_left < deadline_right")
        .args(["events.csv", "deadlines.csv"]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["event_left", "date_left", "task_right", "deadline_right"],
        svec!["meeting", "2024-01-01", "report", "2024-03-01"],
        svec!["meeting", "2024-01-01", "presentation", "2024-07-01"],
        svec!["meeting", "2024-01-01", "review", "2024-12-15"],
        svec!["party", "2024-06-15", "presentation", "2024-07-01"],
        svec!["party", "2024-06-15", "review", "2024-12-15"],
    ];
    // cross/non-equi joins ignore --maintain-order, so qsv defines no row order
    // here; assert content, not an incidental order.
    assert_eq!(
        crate::workdir::sorted_rows(got),
        crate::workdir::sorted_rows(expected)
    );
}

#[test]
fn joinp_non_equi_less_than_date_arithmetic() {
    let wrk = Workdir::new("joinp_non_equi_less_than_date_arithmetic");

    let dates = vec![
        svec!["event", "date"],
        svec!["meeting", "2024-01-01"],
        svec!["party", "2024-06-15"],
        svec!["conference", "2024-12-31"],
    ];
    let deadlines = vec![
        svec!["task", "deadline"],
        svec!["report", "2024-03-01"],
        svec!["presentation", "2024-07-01"],
        svec!["review", "2024-12-15"],
    ];

    wrk.create("events.csv", dates);
    wrk.create("deadlines.csv", deadlines);

    let mut cmd = wrk.command("joinp");
    cmd.arg("--non-equi")
        .arg("date_left  + interval '4 months' < deadline_right")
        .args(["events.csv", "deadlines.csv"])
        .arg("--try-parsedates");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["event_left", "date_left", "task_right", "deadline_right"],
        // svec!["meeting", "2024-01-01", "report", "2024-03-01"], this is less than 4 months
        svec!["meeting", "2024-01-01", "presentation", "2024-07-01"],
        svec!["meeting", "2024-01-01", "review", "2024-12-15"],
        // svec!["party", "2024-06-15", "presentation", "2024-07-01"], this is less than 4 months
        svec!["party", "2024-06-15", "review", "2024-12-15"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn joinp_non_equi_not_equal() {
    let wrk = Workdir::new("joinp_non_equi_not_equal");

    let teams = vec![
        svec!["player", "team"],
        svec!["Alice", "Red"],
        svec!["Bob", "Blue"],
        svec!["Carol", "Red"],
    ];
    let matches = vec![
        svec!["opponent1", "team"],
        svec!["David", "Green"],
        svec!["Eve", "Blue"],
        svec!["Frank", "Red"],
    ];

    wrk.create("teams.csv", teams);
    wrk.create("matches.csv", matches);

    let mut cmd = wrk.command("joinp");
    cmd.arg("--non-equi")
        .arg("team_left != team_right")
        .args(["teams.csv", "matches.csv"]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["player_left", "team_left", "opponent1_right", "team_right"],
        svec!["Alice", "Red", "David", "Green"],
        svec!["Alice", "Red", "Eve", "Blue"],
        svec!["Bob", "Blue", "David", "Green"],
        svec!["Bob", "Blue", "Frank", "Red"],
        svec!["Carol", "Red", "David", "Green"],
        svec!["Carol", "Red", "Eve", "Blue"],
    ];
    // cross/non-equi joins ignore --maintain-order, so qsv defines no row order
    // here; assert content, not an incidental order.
    assert_eq!(
        crate::workdir::sorted_rows(got),
        crate::workdir::sorted_rows(expected)
    );
}

#[test]
fn joinp_non_equi_invalid_operator() {
    let wrk = Workdir::new("joinp_non_equi_invalid_operator");

    let mut cmd = wrk.command("joinp");
    cmd.arg("--non-equi")
        .arg("col1 INVALID col2")
        .args(["cities.csv", "places.csv"]);

    wrk.assert_err(&mut cmd);
}

#[test]
fn joinp_non_equi_invalid_format() {
    let wrk = Workdir::new("joinp_non_equi_invalid_format");

    let mut cmd = wrk.command("joinp");
    cmd.arg("--non-equi")
        .arg("invalid expression format")
        .args(["cities.csv", "places.csv"]);

    wrk.assert_err(&mut cmd);
}

#[test]
fn joinp_non_equi_compound() {
    let wrk = Workdir::new("joinp_non_equi_compound");

    // Create test data with employee salaries and job requirements
    let employees = vec![
        svec!["name", "salary", "experience"],
        svec!["Alice", "75000", "5"],
        svec!["Bob", "85000", "3"],
        svec!["Carol", "95000", "8"],
        svec!["David", "65000", "2"],
    ];
    let jobs = vec![
        svec!["position", "min_salary", "min_exp", "max_salary"],
        svec!["Senior Dev", "80000", "5", "100000"],
        svec!["Junior Dev", "60000", "2", "80000"],
        svec!["Tech Lead", "90000", "7", "120000"],
    ];

    wrk.create("employees.csv", employees);
    wrk.create("jobs.csv", jobs);

    let mut cmd = wrk.command("joinp");
    cmd.arg("--non-equi")
        .arg(
            "salary_left >= min_salary_right AND salary_left <= max_salary_right AND \
             experience_left >= min_exp_right",
        )
        .args(["employees.csv", "jobs.csv"])
        .args([
            "--sql-filter",
            "select * from join_result order by name_left, salary_left, experience_left, \
             position_right",
        ]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec![
            "name_left",
            "salary_left",
            "experience_left",
            "position_right",
            "min_salary_right",
            "min_exp_right",
            "max_salary_right"
        ],
        svec!["Alice", "75000", "5", "Junior Dev", "60000", "2", "80000"],
        svec!["Carol", "95000", "8", "Senior Dev", "80000", "5", "100000"],
        svec!["Carol", "95000", "8", "Tech Lead", "90000", "7", "120000"],
        svec!["David", "65000", "2", "Junior Dev", "60000", "2", "80000"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn joinp_ignore_leading_zeros_issue_2424() {
    let wrk = Workdir::new("joinp_ignore_leading_zeros_issue_2424");

    wrk.create(
        "file1.csv",
        vec![
            svec!["id", "company_id", "art_no"],
            svec!["1", "COM1", "0724"],
            svec!["2", "cm2", "002"],
            svec!["3", "com3", "78"],
            svec!["4", "CM2", "01"],
            svec!["5", "Cp5", "1"],
            svec!["6", "CPA", "000"],
        ],
    );

    wrk.create(
        "file2.csv",
        vec![
            svec!["id", "company_id", "art_no"],
            svec!["1", "com1", "724"],
            svec!["2", "CM2", "02"],
            svec!["3", "Com3", "078"],
            svec!["4", "cm2", "1"],
            svec!["5", "CP5", "01"],
            svec!["6", "cpa", "0"],
        ],
    );

    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args([
        "-i",
        "-z",
        "--left-semi",
        "--cache-schema",
        "-1",
        "company_id,art_no",
        "file1.csv",
        "company_id,art_no",
        "file2.csv",
    ]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["id", "company_id", "art_no"],
        svec!["1", "COM1", "0724"],
        svec!["2", "cm2", "002"],
        svec!["3", "com3", "78"],
        svec!["4", "CM2", "01"],
        svec!["5", "Cp5", "1"],
        svec!["6", "CPA", "000"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn joinp_unicode_normalization() {
    let wrk = Workdir::new("joinp_unicode_normalization");

    wrk.create(
        "left.csv",
        vec![
            svec!["name", "value"],
            svec!["cafe\u{0301}", "a"], // café decomposed
            svec!["café", "b"],         // café precomposed
        ],
    );

    wrk.create(
        "right.csv",
        vec![
            svec!["name", "desc"],
            svec!["café", "one"],         // café precomposed
            svec!["cafe\u{0301}", "two"], // café decomposed
        ],
    );

    // Test NFC normalization
    let mut cmd = wrk.command("joinp");
    cmd.args(["name", "left.csv", "name", "right.csv"])
        .args(["--norm-unicode", "nfc"]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["name", "value", "name_right", "desc"],
        // Normalization affects MATCHING only; the original forms are emitted as-is.
        svec!["cafe\u{301}", "a", "café", "one"],
        svec!["cafe\u{301}", "a", "cafe\u{301}", "two"],
        svec!["café", "b", "café", "one"],
        svec!["café", "b", "cafe\u{301}", "two"],
    ];
    // DEFAULT-PATH CANARY: deliberately does NOT pass --maintain-order, so this is
    // the order users get out of the box. That order is unspecified and varies run
    // to run, so assert the rows, not their sequence.
    assert_eq!(
        crate::workdir::sorted_rows(got),
        crate::workdir::sorted_rows(expected)
    );
}

#[test]
fn joinp_unicode_normalization_with_other_options() {
    let wrk = Workdir::new("joinp_unicode_normalization_with_other_options");

    wrk.create(
        "left.csv",
        vec![
            svec!["id", "name", "value"],
            svec!["001", "CAFÉ", "a"],
            svec!["02", "cafe\u{0301}", "b"],
        ],
    );

    wrk.create(
        "right.csv",
        vec![
            svec!["id", "name", "desc"],
            svec!["1", "café", "one"],
            svec!["002", "CAFE\u{0301}", "two"],
        ],
    );

    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["id,name", "left.csv", "id,name", "right.csv"])
        .args(["--norm-unicode", "nfkc"])
        .arg("--ignore-leading-zeros")
        .arg("--ignore-case")
        .args(["--cache-schema", "-2"]); // force schema to all String types

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["id", "name", "value", "id_right", "name_right", "desc"],
        svec!["001", "CAFÉ", "a", "1", "café", "one"],
        svec!["02", "cafe\u{0301}", "b", "002", "CAFE\u{0301}", "two"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn joinp_unicode_normalization_ligatures() {
    let wrk = Workdir::new("joinp_unicode_normalization_ligatures");

    wrk.create(
        "left.csv",
        vec![
            svec!["name", "value"],
            // Different ligature representations
            svec!["fi\u{FB01}le", "a"], // "file" with "fi" ligature
            svec!["ﬁle", "b"],          // "file" with precomposed "fi" ligature
            svec!["file", "c"],         // "file" without ligature
            svec!["o\u{FB03}ce", "d"],  // "office" with "ffi" ligature
            svec!["oﬃce", "e"],         // "office" with precomposed "ffi" ligature
            svec!["office", "f"],       // "office" without ligature
        ],
    );

    wrk.create(
        "right.csv",
        vec![
            svec!["name", "desc"],
            svec!["file", "plain"],   // Regular "file"
            svec!["office", "plain"], // Regular "office"
        ],
    );

    // Test NFKC normalization (should decompose ligatures)
    let mut cmd = wrk.command("joinp");
    cmd.args(["name", "left.csv", "name", "right.csv"])
        .args(["--norm-unicode", "nfkc"])
        .args(["--maintain-order", "left_right"]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["name", "value", "name_right", "desc"],
        svec!["ﬁle", "b", "file", "plain"],
        svec!["file", "c", "file", "plain"],
        svec!["oﬃce", "d", "office", "plain"],
        svec!["oﬃce", "e", "office", "plain"],
        svec!["office", "f", "office", "plain"],
    ];
    assert_eq!(got, expected);

    // Test NFKD normalization (should also decompose ligatures)
    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["name", "left.csv", "name", "right.csv"])
        .args(["--norm-unicode", "nfkd"]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, expected);

    // Test NFC normalization (should NOT decompose ligatures)
    let mut cmd = wrk.command("joinp");
    cmd.args(["name", "left.csv", "name", "right.csv"])
        .args(["--norm-unicode", "nfc"])
        .args(["--maintain-order", "left_right"]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["name", "value", "name_right", "desc"],
        svec!["file", "c", "file", "plain"],
        svec!["office", "f", "office", "plain"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn joinp_asof_allow_exact_matches() {
    let wrk = Workdir::new("joinp_asof_allow_exact_matches");

    // Test data includes both exact and inexact matches
    wrk.create(
        "trades.csv",
        vec![
            svec!["time", "price"],
            svec!["2024-01-01 10:00:00", "100.0"], // Exact match
            svec!["2024-01-01 10:00:03", "100.5"], // In between quotes
            svec!["2024-01-01 10:00:05", "101.0"], // Exact match
            svec!["2024-01-01 10:00:08", "101.5"], // In between quotes
            svec!["2024-01-01 10:00:10", "102.0"], // Exact match
            svec!["2024-01-01 10:00:12", "102.5"], // In between quotes
            svec!["2024-01-01 10:00:15", "103.0"], // Exact match
        ],
    );

    wrk.create(
        "quotes.csv",
        vec![
            svec!["time", "bid"],
            svec!["2024-01-01 10:00:00", "99.5"], // Matches trades[0]
            svec!["2024-01-01 10:00:05", "99.5"], // Matches trades[2]
            svec!["2024-01-01 10:00:10", "101.5"], // Matches trades[4]
            svec!["2024-01-01 10:00:15", "102.25"], // Matches trades[6]
        ],
    );

    let mut cmd = wrk.command("joinp");
    cmd.arg("--asof")
        .args(["time", "trades.csv", "time", "quotes.csv"])
        .arg("--allow-exact-matches")
        .arg("--try-parsedates")
        .args(["--datetime-format", "%Y-%m-%d %H:%M:%S"]);

    let expected = vec![
        svec!["time", "price", "bid"],
        svec!["2024-01-01 10:00:00", "100.0", "99.5"], // Exact match
        svec!["2024-01-01 10:00:03", "100.5", "99.5"], // Uses previous quote
        svec!["2024-01-01 10:00:05", "101.0", "99.5"], // Exact match
        svec!["2024-01-01 10:00:08", "101.5", "99.5"], // Uses previous quote
        svec!["2024-01-01 10:00:10", "102.0", "101.5"], // Exact match
        svec!["2024-01-01 10:00:12", "102.5", "101.5"], // Uses previous quote
        svec!["2024-01-01 10:00:15", "103.0", "102.25"], // Exact match
    ];

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert_eq!(got, expected);

    // Test without --allow-exact-matches
    let mut cmd = wrk.command("joinp");
    cmd.arg("--asof")
        .args(["time", "trades.csv", "time", "quotes.csv"])
        .arg("--try-parsedates")
        .args(["--datetime-format", "%Y-%m-%d %H:%M:%S"]);

    let expected = vec![
        svec!["time", "price", "bid"],
        svec!["2024-01-01 10:00:00", "100.0", ""], // No match since exact matches not allowed
        svec!["2024-01-01 10:00:03", "100.5", "99.5"], // Uses quote from 10:00:00
        svec!["2024-01-01 10:00:05", "101.0", "99.5"], /* Uses quote from 10:00:00 (exact not
                                                    * allowed) */
        svec!["2024-01-01 10:00:08", "101.5", "99.5"], // Uses quote from 10:00:05
        svec!["2024-01-01 10:00:10", "102.0", "99.5"], /* Uses quote from 10:00:05 (exact not
                                                        * allowed) */
        svec!["2024-01-01 10:00:12", "102.5", "101.5"], // Uses quote from 10:00:10
        svec!["2024-01-01 10:00:15", "103.0", "101.5"], /* Uses quote from 10:00:10 (exact not
                                                         * allowed) */
    ];

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert_eq!(got, expected);
}

#[test]
fn joinp_asof_sortkey_options() {
    let wrk = Workdir::new("joinp_asof_sortkey_options");

    // Exactly the same trades and quotes test data as the joinp_asof_allow_exact_matches test
    // above, but the data are not sorted.
    wrk.create(
        "trades.csv",
        vec![
            svec!["time", "price"],
            svec!["2024-01-01 10:00:10", "102.0"],
            svec!["2024-01-01 10:00:05", "101.0"],
            svec!["2024-01-01 10:00:00", "100.0"],
            svec!["2024-01-01 10:00:15", "103.0"],
            svec!["2024-01-01 10:00:12", "102.5"],
            svec!["2024-01-01 10:00:03", "100.5"],
            svec!["2024-01-01 10:00:08", "101.5"],
        ],
    );

    wrk.create(
        "quotes.csv",
        vec![
            svec!["time", "bid"],
            svec!["2024-01-01 10:00:10", "101.5"],
            svec!["2024-01-01 10:00:05", "99.5"],
            svec!["2024-01-01 10:00:00", "99.5"],
            svec!["2024-01-01 10:00:15", "102.25"],
        ],
    );

    // But we automatically sort by the asof columns by default, so this works
    let mut cmd = wrk.command("joinp");
    cmd.arg("--asof")
        .args(["time", "trades.csv", "time", "quotes.csv"])
        .arg("--allow-exact-matches")
        .arg("--try-parsedates")
        .args(["--datetime-format", "%Y-%m-%d %H:%M:%S"]);

    let expected = vec![
        svec!["time", "price", "bid"],
        svec!["2024-01-01 10:00:00", "100.0", "99.5"], // Exact match
        svec!["2024-01-01 10:00:03", "100.5", "99.5"], // Uses previous quote
        svec!["2024-01-01 10:00:05", "101.0", "99.5"], // Exact match
        svec!["2024-01-01 10:00:08", "101.5", "99.5"], // Uses previous quote
        svec!["2024-01-01 10:00:10", "102.0", "101.5"], // Exact match
        svec!["2024-01-01 10:00:12", "102.5", "101.5"], // Uses previous quote
        svec!["2024-01-01 10:00:15", "103.0", "102.25"], // Exact match
    ];

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert_eq!(got, expected);

    // Test without --allow-exact-matches
    let mut cmd = wrk.command("joinp");
    cmd.arg("--asof")
        .args(["time", "trades.csv", "time", "quotes.csv"])
        .arg("--try-parsedates")
        .args(["--datetime-format", "%Y-%m-%d %H:%M:%S"]);

    let expected = vec![
        svec!["time", "price", "bid"],
        svec!["2024-01-01 10:00:00", "100.0", ""],
        svec!["2024-01-01 10:00:03", "100.5", "99.5"],
        svec!["2024-01-01 10:00:05", "101.0", "99.5"],
        svec!["2024-01-01 10:00:08", "101.5", "99.5"],
        svec!["2024-01-01 10:00:10", "102.0", "99.5"],
        svec!["2024-01-01 10:00:12", "102.5", "101.5"],
        svec!["2024-01-01 10:00:15", "103.0", "101.5"],
    ];

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert_eq!(got, expected);

    // Test with --no-sort
    let mut cmd = wrk.command("joinp");
    cmd.arg("--asof")
        .args(["time", "trades.csv", "time", "quotes.csv"])
        .arg("--no-sort")
        .arg("--try-parsedates")
        .args(["--datetime-format", "%Y-%m-%d %H:%M:%S"]);

    // An asof join requires sorted input, so --no-sort on unsorted data produces
    // GARBAGE. WHICH garbage is undefined -- asof ignores --maintain-order and the
    // result shifts with the polars planner -- so assert the property that actually
    // matters (it is not the correct answer) instead of pinning one wrong result.
    let correct = vec![
        svec!["time", "price", "bid"],
        svec!["2024-01-01 10:00:00", "100.0", ""],
        svec!["2024-01-01 10:00:03", "100.5", "99.5"],
        svec!["2024-01-01 10:00:05", "101.0", "99.5"],
        svec!["2024-01-01 10:00:08", "101.5", "99.5"],
        svec!["2024-01-01 10:00:10", "102.0", "99.5"],
        svec!["2024-01-01 10:00:12", "102.5", "101.5"],
        svec!["2024-01-01 10:00:15", "103.0", "101.5"],
    ];

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // Same header and the same (time, price) rows as a multiset...
    assert_eq!(got[0], correct[0]);
    assert_eq!(
        crate::workdir::sorted_rows(got.iter().map(|r| r[..2].to_vec()).collect::<Vec<_>>()),
        crate::workdir::sorted_rows(correct.iter().map(|r| r[..2].to_vec()).collect::<Vec<_>>()),
    );
    // ...but the asof-matched `bid` column does NOT agree with the sorted-input result.
    assert_ne!(
        crate::workdir::sorted_rows(got),
        crate::workdir::sorted_rows(correct),
        "--no-sort on unsorted input unexpectedly produced the correct asof result"
    );
}

#[test]
fn joinp_decimal_comma_validation() {
    let wrk = Workdir::new("joinp_decimal_comma_validation");

    // Create test data with decimal commas
    let left_data = vec![
        svec!["id", "value"],
        svec!["1", "100,50"],
        svec!["2", "200,75"],
    ];
    wrk.create("left.csv", left_data.clone());

    let right_data = vec![svec!["id", "name"], svec!["1", "Alice"], svec!["2", "Bob"]];
    wrk.create("right.csv", right_data.clone());

    // Test 1: --decimal-comma with comma delimiter should fail
    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["id", "left.csv", "id", "right.csv"])
        .arg("--decimal-comma");

    let got = wrk.stderr_on_error(&mut cmd);
    assert!(got.contains("Using --decimal-comma with a comma separator is invalid"));

    // Test 2: --decimal-comma with semicolon delimiter should succeed
    // Create semicolon-delimited versions of the data
    wrk.create_with_delim("left_semi.csv", left_data.clone(), b';');
    wrk.create_with_delim("right_semi.csv", right_data.clone(), b';');

    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["id", "left_semi.csv", "id", "right_semi.csv"])
        .arg("--decimal-comma")
        .args(["--delimiter", ";"]);

    let got: String = wrk.stdout_on_success(&mut cmd);
    let expected = r#"id;value;name
1;100,5;Alice
2;200,75;Bob"#;
    assert_eq!(got, expected);

    // Test 3: --decimal-comma with tab delimiter should succeed
    // Create tab-delimited versions of the data
    wrk.create_with_delim("left_tab.csv", left_data.clone(), b'\t');
    wrk.create_with_delim("right_tab.csv", right_data.clone(), b'\t');

    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["id", "left_tab.csv", "id", "right_tab.csv"])
        .arg("--decimal-comma")
        .args(["--delimiter", "\t"]);

    let got: String = wrk.stdout_on_success(&mut cmd);
    let expected = "id\tvalue\tname\n1\t100,5\tAlice\n2\t200,75\tBob";
    assert_eq!(got, expected);

    // Test 4: --decimal-comma with pipe delimiter should succeed
    // Create pipe-delimited versions of the data
    wrk.create_with_delim("left_pipe.csv", left_data.clone(), b'|');
    wrk.create_with_delim("right_pipe.csv", right_data.clone(), b'|');
    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["id", "left_pipe.csv", "id", "right_pipe.csv"])
        .arg("--decimal-comma")
        .args(["--delimiter", "|"]);

    let got: String = wrk.stdout_on_success(&mut cmd);
    let expected = "id|value|name\n1|100,5|Alice\n2|200,75|Bob";
    assert_eq!(got, expected);
}

#[test]
fn joinp_decimal_comma_validation_with_tsv_files() {
    let wrk = Workdir::new("joinp_decimal_comma_validation_with_tsv_files");

    // Create test data with decimal commas in TSV format
    let left_data = vec![
        svec!["id", "value"],
        svec!["1", "100,50"],
        svec!["2", "200,75"],
    ];
    wrk.create_with_delim("left.tsv", left_data, b'\t');

    let right_data = vec![svec!["id", "name"], svec!["1", "Alice"], svec!["2", "Bob"]];
    wrk.create_with_delim("right.tsv", right_data, b'\t');

    // Test: --decimal-comma with TSV files should fail because the validation
    // checks the delimiter parameter, not the file extension
    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["id", "left.tsv", "id", "right.tsv"])
        .arg("--decimal-comma");

    let got = wrk.stderr_on_error(&mut cmd);
    assert!(got.contains("Using --decimal-comma with a comma separator is invalid"));
}

#[test]
fn joinp_decimal_comma_validation_with_ssv_files() {
    let wrk = Workdir::new("joinp_decimal_comma_validation_with_ssv_files");

    // Create test data with decimal commas in SSV format
    let left_data = vec![
        svec!["id", "value"],
        svec!["1", "100,50"],
        svec!["2", "200,75"],
    ];
    wrk.create_with_delim("left.ssv", left_data, b';');

    let right_data = vec![svec!["id", "name"], svec!["1", "Alice"], svec!["2", "Bob"]];
    wrk.create_with_delim("right.ssv", right_data, b';');

    // Test 1: --decimal-comma with SSV files (semicolon delimiter) should fail here
    // because stdin is not a file, so the delimiter is not detected, so it defaults to
    // comma, as --delimiter is not set.
    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["id", "left.ssv", "id", "right.ssv"])
        .arg("--decimal-comma");

    let got = wrk.stderr_on_error(&mut cmd);
    assert!(got.contains("Using --decimal-comma with a comma separator is invalid"));

    // Test 2: --decimal-comma with SSV files (semicolon delimiter) should succeed
    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["id", "left.ssv", "id", "right.ssv"])
        .arg("--decimal-comma")
        .args(["--delimiter", ";"]);

    let got: String = wrk.stdout_on_success(&mut cmd);
    let expected = "id;value;name\n1;100,5;Alice\n2;200,75;Bob";
    assert_eq!(got, expected);
}

#[test]
fn joinp_decimal_comma_validation_with_output_file() {
    let wrk = Workdir::new("joinp_decimal_comma_validation_with_output_file");

    // Create test data with decimal commas
    let left_data = vec![
        svec!["id", "value"],
        svec!["1", "100,50"],
        svec!["2", "200,75"],
    ];
    wrk.create_with_delim("left.csv", left_data, b';');

    let right_data = vec![svec!["id", "name"], svec!["1", "Alice"], svec!["2", "Bob"]];
    wrk.create_with_delim("right.csv", right_data, b';');

    // Test: --decimal-comma with output file should validate the output delimiter
    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["id", "left.csv", "id", "right.csv"])
        .arg("--decimal-comma")
        .args(["--delimiter", ";"])
        .args(["--output", "output.csv"]);

    wrk.assert_success(&mut cmd);
    // For semicolon-delimited output, we need to read the raw content and parse manually
    let raw_output = wrk.read_to_string("output.csv").unwrap();
    let lines: Vec<&str> = raw_output.lines().collect();
    let got: String = lines.join("\n");
    let expected = "id;value;name\n1;100,5;Alice\n2;200,75;Bob";
    assert_eq!(got, expected);

    // Test: --decimal-comma with output file that would have comma delimiter should fail
    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["id", "left.csv", "id", "right.csv"])
        .arg("--decimal-comma")
        .args(["--output", "output.csv"]);

    let got = wrk.stderr_on_error(&mut cmd);
    assert!(got.contains("Using --decimal-comma with a comma separator is invalid"));
}

#[test]
fn joinp_decimal_comma_validation_with_tsv_output() {
    let wrk = Workdir::new("joinp_decimal_comma_validation_with_tsv_output");

    // Create test data with decimal commas
    let left_data = vec![
        svec!["id", "value"],
        svec!["1", "100,50"],
        svec!["2", "200,75"],
    ];
    wrk.create_with_delim("left.tsv", left_data, b'\t');

    let right_data = vec![svec!["id", "name"], svec!["1", "Alice"], svec!["2", "Bob"]];
    wrk.create_with_delim("right.tsv", right_data, b'\t');

    // Test: --decimal-comma with TSV output file should succeed
    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["id", "left.tsv", "id", "right.tsv"])
        .arg("--decimal-comma")
        .args(["--delimiter", "\t"])
        .args(["--output", "output.tsv"]);

    wrk.assert_success(&mut cmd);
    let got: String = wrk.read_to_string("output.tsv").unwrap();
    let expected = "id\tvalue\tname\n1\t100,5\tAlice\n2\t200,75\tBob\n";
    assert_eq!(got, expected);
}

#[test]
fn joinp_decimal_comma_validation_with_ssv_output() {
    let wrk = Workdir::new("joinp_decimal_comma_validation_with_ssv_output");

    // Create test data with decimal commas
    let left_data = vec![
        svec!["id", "value"],
        svec!["1", "100,50"],
        svec!["2", "200,75"],
    ];
    wrk.create_with_delim("left.ssv", left_data, b';');

    let right_data = vec![svec!["id", "name"], svec!["1", "Alice"], svec!["2", "Bob"]];
    wrk.create_with_delim("right.ssv", right_data, b';');

    // Test: --decimal-comma with SSV output file should succeed
    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["id", "left.ssv", "id", "right.ssv"])
        .arg("--decimal-comma")
        .args(["--delimiter", ";"])
        .args(["--output", "output.ssv"]);

    wrk.assert_success(&mut cmd);
    // For SSV files, we need to read the raw content and parse manually
    let raw_output = wrk.read_to_string("output.ssv").unwrap();
    let lines: Vec<&str> = raw_output.lines().collect();
    let got: String = lines.join("\n");
    let expected = "id;value;name\n1;100,5;Alice\n2;200,75;Bob";
    assert_eq!(got, expected);
}

#[test]
fn joinp_decimal_comma_validation_with_cross_join() {
    let wrk = Workdir::new("joinp_decimal_comma_validation_with_cross_join");

    // Create test data with decimal commas
    let left_data = vec![
        svec!["id", "value"],
        svec!["1", "100,50"],
        svec!["2", "200,75"],
    ];
    wrk.create_with_delim("left.ssv", left_data, b';');

    let right_data = vec![svec!["name"], svec!["Alice"], svec!["Bob"]];
    wrk.create_with_delim("right.ssv", right_data, b';');

    // Test: --decimal-comma with cross join and comma delimiter should fail
    let mut cmd = wrk.command("joinp");
    cmd.arg("--cross")
        .args(["left.ssv", "right.ssv"])
        .arg("--decimal-comma");

    let got = wrk.stderr_on_error(&mut cmd);
    assert!(got.contains("Using --decimal-comma with a comma separator is invalid"));

    // Test: --decimal-comma with cross join and semicolon delimiter should succeed
    let mut cmd = wrk.command("joinp");
    cmd.arg("--cross")
        .args(["left.ssv", "right.ssv"])
        .arg("--decimal-comma")
        .args(["--delimiter", ";"]);

    let got: String = wrk.stdout_on_success(&mut cmd);
    let expected = "id;value;name\n1;100,5;Alice\n1;100,5;Bob\n2;200,75;Alice\n2;200,75;Bob";
    // cross/non-equi joins ignore --maintain-order, so qsv defines no row order
    // here; assert content, not an incidental order.
    assert_eq!(
        crate::workdir::sorted_lines(&got),
        crate::workdir::sorted_lines(expected)
    );
}

#[test]
fn joinp_decimal_comma_validation_with_non_equi_join() {
    let wrk = Workdir::new("joinp_decimal_comma_validation_with_non_equi_join");

    // Create test data with decimal commas
    let left_data = vec![
        svec!["id", "value"],
        svec!["1", "100,50"],
        svec!["2", "200,75"],
    ];
    wrk.create_with_delim("left.csv", left_data, b';');

    let right_data = vec![
        svec!["id", "min_val", "max_val"],
        svec!["1", "50,5", "150,5"],
        svec!["2", "150,0", "250,0"],
    ];
    wrk.create_with_delim("right.csv", right_data, b';');

    // Test: --decimal-comma with non-equi join and comma delimiter should fail
    let mut cmd = wrk.command("joinp");
    cmd.arg("--non-equi")
        .arg("value_left >= min_val_right AND value_left <= max_val_right")
        .args(["left.csv", "right.csv"])
        .arg("--decimal-comma");

    let got = wrk.stderr_on_error(&mut cmd);
    assert!(got.contains("Using --decimal-comma with a comma separator is invalid"));

    // Test: --decimal-comma with non-equi join and semicolon delimiter should succeed
    let mut cmd = wrk.command("joinp");
    cmd.arg("--non-equi")
        .arg("value_left >= min_val_right AND value_left <= max_val_right")
        .args(["left.csv", "right.csv"])
        .arg("--decimal-comma")
        .args(["--delimiter", ";"]);

    let got: String = wrk.stdout_on_success(&mut cmd);
    let expected = r#"id_left;value_left;id_right;min_val_right;max_val_right
1;100,5;1;50,5;150,5
2;200,75;2;150,0;250,0"#;
    let expected2 = r#"id_left;value_left;id_right;min_val_right;max_val_right
2;200,75;2;150,0;250,0
1;100,5;1;50,5;150,5"#;
    assert!(got == expected || got == expected2);
}

#[test]
fn joinp_decimal_comma_validation_with_asof_join() {
    let wrk = Workdir::new("joinp_decimal_comma_validation_with_asof_join");

    // Create test data with decimal commas
    let left_data = vec![
        svec!["id", "value", "date"],
        svec!["1", "100,50", "2023-01-01"],
        svec!["2", "200,75", "2023-01-02"],
    ];
    wrk.create_with_delim("left.csv", left_data, b'|');

    let right_data = vec![
        svec!["id", "price", "date"],
        svec!["1", "50,25", "2023-01-01"],
        svec!["2", "150,50", "2023-01-02"],
    ];
    wrk.create_with_delim("right.csv", right_data, b'|');

    // Test: --decimal-comma with asof join and pipe delimiter should fail
    let mut cmd = wrk.command("joinp");
    cmd.arg("--asof")
        .args(["date", "left.csv", "date", "right.csv"])
        .arg("--decimal-comma");

    let got = wrk.stderr_on_error(&mut cmd);
    assert!(got.contains("Using --decimal-comma with a comma separator is invalid"));

    // Test: --decimal-comma with asof join and pipe delimiter should succeed
    let mut cmd = wrk.command("joinp");
    cmd.arg("--asof")
        .args(["date", "left.csv", "date", "right.csv"])
        .arg("--decimal-comma")
        .args(["--delimiter", "|"]);

    let got: String = wrk.stdout_on_success(&mut cmd);
    let expected =
        "id|value|date|id_right|price\n1|100,5|2023-01-01||\n2|200,75|2023-01-02|1|50,25";
    assert_eq!(got, expected);
}

#[test]
fn joinp_decimal_comma_validation_with_sql_filter() {
    let wrk = Workdir::new("joinp_decimal_comma_validation_with_sql_filter");

    // Create test data with decimal commas
    let left_data = vec![
        svec!["id", "value"],
        svec!["1", "100,50"],
        svec!["2", "200,75"],
    ];
    wrk.create_with_delim("left.csv", left_data, b';');

    let right_data = vec![svec!["id", "name"], svec!["1", "Alice"], svec!["2", "Bob"]];
    wrk.create_with_delim("right.csv", right_data, b';');

    // Test: --decimal-comma with SQL filter and comma delimiter should fail
    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["id", "left.csv", "id", "right.csv"])
        .arg("--decimal-comma")
        .arg("--sql-filter")
        .arg("select id, value from join_result where value > 150");

    let got = wrk.stderr_on_error(&mut cmd);
    assert!(got.contains("Using --decimal-comma with a comma separator is invalid"));

    // Test: --decimal-comma with SQL filter and semicolon delimiter should succeed
    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["id", "left.csv", "id", "right.csv"])
        .arg("--decimal-comma")
        .args(["--delimiter", ";"])
        .arg("--sql-filter")
        .arg("select id, value from join_result where value > 150");

    let got: String = wrk.stdout_on_success(&mut cmd);
    let expected = "id;value\n2;200,75";
    assert_eq!(got, expected);
}

#[cfg(not(feature = "datapusher_plus"))]
#[test]
fn test_joinp_cache_schema_datetime() {
    let wrk = Workdir::new("joinp_cache_schema_datetime");

    // Create left CSV with datetime columns
    wrk.create(
        "left.csv",
        vec![
            svec!["id", "event_time", "value"],
            svec!["1", "2024-01-15 10:30:00", "100"],
            svec!["2", "2024-03-20 09:15:00", "200"],
            svec!["3", "2024-05-05 08:00:00", "300"],
        ],
    );

    // Create right CSV with datetime columns
    wrk.create(
        "right.csv",
        vec![
            svec!["id", "updated_at"],
            svec!["1", "2024-02-01 14:00:00"],
            svec!["2", "2024-04-10 16:45:00"],
        ],
    );

    // Generate stats cache with --infer-dates for both files
    let mut cmd = wrk.command("stats");
    cmd.arg("left.csv")
        .arg("--infer-dates")
        .args(["--dates-whitelist", "all"])
        .arg("--cardinality")
        .arg("--stats-jsonl")
        .args(["--cache-threshold", "1"]);
    wrk.assert_success(&mut cmd);

    let mut cmd = wrk.command("stats");
    cmd.arg("right.csv")
        .arg("--infer-dates")
        .args(["--dates-whitelist", "all"])
        .arg("--cardinality")
        .arg("--stats-jsonl")
        .args(["--cache-threshold", "1"]);
    wrk.assert_success(&mut cmd);

    // Generate Polars schemas from stats cache
    let mut cmd = wrk.command("schema");
    cmd.arg("--polars").arg("left.csv");
    wrk.assert_success(&mut cmd);

    let mut cmd = wrk.command("schema");
    cmd.arg("--polars").arg("right.csv");
    wrk.assert_success(&mut cmd);

    // Verify pschema files contain Datetime type
    assert!(wrk.path("left.csv.pschema.json").exists());
    assert!(wrk.path("right.csv.pschema.json").exists());

    let left_schema = std::fs::read_to_string(wrk.path("left.csv.pschema.json")).unwrap();
    assert!(
        left_schema.contains(r#""Datetime""#),
        "Left schema should contain Datetime type, got: {left_schema}"
    );

    let right_schema = std::fs::read_to_string(wrk.path("right.csv.pschema.json")).unwrap();
    assert!(
        right_schema.contains(r#""Datetime""#),
        "Right schema should contain Datetime type, got: {right_schema}"
    );

    // Join with cached schemas containing Datetime type
    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["id", "left.csv", "id", "right.csv"])
        .arg("--cache-schema")
        .arg("1");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got.len(), 3); // header + 2 matching rows
    assert_eq!(got[0][0], "id");
    assert_eq!(got[0][1], "event_time");
}

#[test]
fn joinp_decimal_comma_validation_preserves_output_file() {
    // Regression: the --decimal-comma + comma-delim validation used to run AFTER
    // File::create, which truncated any existing --output file before surfacing
    // the flag error. The validation must now happen BEFORE the file is opened.
    let wrk = Workdir::new("joinp_decimal_comma_validation_preserves_output_file");

    wrk.create("left.csv", vec![svec!["id", "v"], svec!["1", "a"]]);
    wrk.create("right.csv", vec![svec!["id", "w"], svec!["1", "b"]]);

    // Pre-populate the output file with sentinel content
    let output_path = wrk.path("out.csv");
    std::fs::write(&output_path, b"SENTINEL\n").unwrap();

    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["id", "left.csv", "id", "right.csv"])
        .arg("--decimal-comma")
        .args(["--output", "out.csv"]);

    wrk.assert_err(&mut cmd);

    let contents = std::fs::read_to_string(&output_path).unwrap();
    assert_eq!(contents, "SENTINEL\n");
}

#[test]
fn joinp_manytomany_validate_rejected() {
    // Regression: `manytomany` used to be silently accepted as an alias for `none`.
    // It was never documented and is now rejected outright.
    let wrk = Workdir::new("joinp_manytomany_validate_rejected");
    wrk.create("left.csv", vec![svec!["id"], svec!["1"]]);
    wrk.create("right.csv", vec![svec!["id"], svec!["1"]]);

    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["id", "left.csv", "id", "right.csv"])
        .args(["--validate", "manytomany"]);

    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(stderr.contains("Invalid join validation"));
}

#[test]
fn joinp_tsv_cache_schema_minus1() {
    // Regression: --cache-schema -1/-2 used to read headers via the default comma
    // delimiter regardless of the input extension, producing a single-column
    // all-string schema for TSV inputs and then failing to find the join key.
    let wrk = Workdir::new("joinp_tsv_cache_schema_minus1");

    wrk.create_with_delim(
        "left.tsv",
        vec![svec!["id", "name"], svec!["1", "alice"], svec!["2", "bob"]],
        b'\t',
    );
    wrk.create_with_delim(
        "right.tsv",
        vec![svec!["id", "city"], svec!["1", "NYC"], svec!["2", "LA"]],
        b'\t',
    );

    let mut cmd = wrk.command("joinp");
    cmd.args(["--maintain-order", "left_right"]);
    cmd.args(["id", "left.tsv", "id", "right.tsv"])
        .args(["--cache-schema", "-1"]);

    // `read_stdout` spawns the command once and captures stdout. If the regression
    // returns (e.g. TSV headers parsed with the wrong delimiter), stdout will be
    // empty or malformed and the length/column assertions below will fail clearly.
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert_eq!(got.len(), 3); // header + 2 matched rows
    assert_eq!(got[0], svec!["id", "name", "city"]);
}

#[test]
fn joinp_cache_schema_floats_keep_f64_precision_issue_4752() {
    let wrk = Workdir::new("joinp_cache_schema_floats_issue_4752");
    wrk.create(
        "left.csv",
        vec![
            svec!["id", "amount"],
            svec!["1", "123456.789"],
            svec!["2", "1.5e40"],
        ],
    );
    wrk.create(
        "right.csv",
        vec![svec!["id", "name"], svec!["1", "a"], svec!["2", "b"]],
    );

    // build a stats cache so --cache-schema 1 derives the schema from stats
    let mut cmd = wrk.command("stats");
    cmd.args(["--stats-jsonl", "-E", "left.csv"]);
    wrk.assert_success(&mut cmd);

    let mut cmd = wrk.command("joinp");
    cmd.args(["--cache-schema", "1", "id", "left.csv", "id", "right.csv"]);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let schema: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(wrk.path("left.csv.pschema.json")).unwrap())
            .unwrap();
    assert_eq!(schema["fields"]["amount"], "Float64");
    // Float32 would give 123456.79 and inf
    assert_eq!(
        crate::workdir::sorted_rows(got),
        vec![
            svec!["id", "amount", "name"],
            svec!["1", "123456.789", "a"],
            svec!["2", "1.5e+40", "b"],
        ]
    );
}

// joinp decompresses both inputs into one temp dir before running the join;
// with a key transformation, --coalesce must keep the key of right-only rows
#[test]
fn joinp_coalesce_transformed_keys_keeps_right_only_keys() {
    let wrk = Workdir::new("joinp_coalesce_transformed_keys_keeps_right_only_keys");
    wrk.create_from_string("left.csv", "k,a\nX,1\nZ,2\n");
    wrk.create_from_string("right.csv", "k,b\nx,p\nY,q\n");

    let join = |extra: &[&str]| -> Vec<Vec<String>> {
        let mut cmd = wrk.command("joinp");
        cmd.args(["k", "left.csv", "k", "right.csv", "-i", "--coalesce"])
            .args(["--maintain-order", "left_right"])
            .args(extra);
        wrk.read_stdout(&mut cmd)
    };

    // matched rows keep the left key, right-only rows get the right key
    assert_eq!(
        join(&["--full"]),
        vec![
            svec!["k", "a", "b"],
            svec!["X", "1", "p"],
            svec!["Z", "2", ""],
            svec!["Y", "", "q"]
        ]
    );
    assert_eq!(
        join(&["--right"]),
        vec![
            svec!["k", "a", "b"],
            svec!["X", "1", "p"],
            svec!["Y", "", "q"]
        ]
    );
    // --sql-filter sees the coalesced key
    assert_eq!(
        join(&[
            "--full",
            "--sql-filter",
            "SELECT * FROM join_result WHERE k = 'Y'"
        ]),
        vec![svec!["k", "a", "b"], svec!["Y", "", "q"]]
    );
    // only same-named key pairs are coalesced: a right column that merely shares the
    // left key's name is left alone
    wrk.create_from_string("payload.csv", "rk,k,b\nx,pay1,p\nY,pay2,q\n");
    let mut cmd = wrk.command("joinp");
    cmd.args([
        "k",
        "left.csv",
        "rk",
        "payload.csv",
        "-i",
        "--coalesce",
        "--full",
    ])
    .args(["--maintain-order", "left_right"]);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["k", "a", "rk", "k_right", "b"],
            svec!["X", "1", "x", "pay1", "p"],
            svec!["Z", "2", "", "", ""],
            svec!["", "", "Y", "pay2", "q"]
        ]
    );

    // a key whose name ends in _right keeps its right-only value
    wrk.create_from_string("ids1.csv", "id,id_right,a\nA,B,1\n");
    wrk.create_from_string("ids2.csv", "rid,id_right,b\na,b,p\nC,D,q\n");
    let mut cmd = wrk.command("joinp");
    cmd.args(["id,id_right", "ids1.csv", "rid,id_right", "ids2.csv"])
        .args([
            "-i",
            "--coalesce",
            "--full",
            "--maintain-order",
            "left_right",
        ]);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["id", "id_right", "a", "rid", "b"],
            svec!["A", "B", "1", "a", "p"],
            svec!["", "D", "", "C", "q"]
        ]
    );
    // a semi join outputs only left columns, so a left column named like a right copy stays
    wrk.create_from_string("semi1.csv", "id_right,id_right_right,a\nA,keep,1\n");
    wrk.create_from_string("semi2.csv", "id_right,b\na,p\n");
    let mut cmd = wrk.command("joinp");
    cmd.args(["id_right", "semi1.csv", "id_right", "semi2.csv"])
        .args(["--left-semi", "-i", "--coalesce"]);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["id_right", "id_right_right", "a"],
            svec!["A", "keep", "1"]
        ]
    );

    // the right copies are dropped before --sql-filter, so a column it names like one stays
    wrk.create_from_string("sql1.csv", "id_right,a\nA,1\n");
    wrk.create_from_string("sql2.csv", "id_right,b\na,p\nC,q\n");
    let mut cmd = wrk.command("joinp");
    cmd.args(["id_right", "sql1.csv", "id_right", "sql2.csv"])
        .args([
            "--full",
            "-i",
            "--coalesce",
            "--maintain-order",
            "left_right",
        ])
        .args([
            "--sql-filter",
            "SELECT id_right, b AS id_right_right FROM join_result",
        ]);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["id_right", "id_right_right"],
            svec!["A", "p"],
            svec!["C", "q"]
        ]
    );
}

// with a key transformation, the temporary key columns are dropped by name before --sql-filter
#[test]
fn joinp_transformed_keys_temp_columns_hidden() {
    let wrk = Workdir::new("joinp_transformed_keys_temp_columns_hidden");
    wrk.create_from_string("left.csv", "k,a\nB,1\na,2\n");
    wrk.create_from_string("right.csv", "k,b\nb,1\nA,2\n");

    // --sql-filter sees only the output columns, so ORDER BY 3 sorts by b, not a temp key
    let mut cmd = wrk.command("joinp");
    cmd.args(["k", "left.csv", "k", "right.csv", "-i", "--coalesce"])
        .args(["--sql-filter", "SELECT * FROM join_result ORDER BY 3"]);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["k", "a", "b"],
            svec!["B", "1", "1"],
            svec!["a", "2", "2"]
        ]
    );

    // a full join keeps the right temp key too, suffixed `_right` as it collides; it is dropped
    let mut cmd = wrk.command("joinp");
    cmd.args(["k", "left.csv", "k", "right.csv", "-i", "--full"])
        .args(["--maintain-order", "left_right"]);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["k", "a", "k_right", "b"],
            svec!["B", "1", "b", "1"],
            svec!["a", "2", "A", "2"]
        ]
    );

    // user columns and SQL aliases whose names contain "-transformed" are kept
    wrk.create_from_string("status.csv", "k,status-transformed\nB,x\n");
    let mut cmd = wrk.command("joinp");
    cmd.args(["k", "status.csv", "k", "right.csv", "-i", "--left-semi"]);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert_eq!(got, vec![svec!["k", "status-transformed"], svec!["B", "x"]]);

    let mut cmd = wrk.command("joinp");
    cmd.args(["k", "status.csv", "k", "right.csv", "-i"]).args([
        "--sql-filter",
        r#"SELECT k, b AS "b-transformed" FROM join_result"#,
    ]);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert_eq!(got, vec![svec!["k", "b-transformed"], svec!["B", "1"]]);
}

// same-named .sz inputs, snappy or not, must not overwrite each other (#4779).
#[test]
fn joinp_same_named_sz_inputs() {
    let wrk = Workdir::new("joinp_same_named_sz_inputs");
    for dir in ["a", "b", "c"] {
        wrk.create_subdir(dir).unwrap();
    }
    wrk.create_from_string("a/data.csv", "id,a\n1,from_a\n");
    wrk.create_from_string("b/data.csv", "id,b\n1,from_b\n");
    for dir in ["a", "b"] {
        let mut snappy = wrk.command("snappy");
        snappy
            .args(["compress", &format!("{dir}/data.csv")])
            .args(["-o", &format!("{dir}/data.csv.sz")]);
        wrk.assert_success(&mut snappy);
    }
    // a .sz file that isn't snappy is read as plain text
    wrk.create_from_string("c/data.csv.sz", "id,c\n1,from_c\n");

    for (right, expected) in [
        (
            "b/data.csv.sz",
            vec![svec!["id", "a", "b"], svec!["1", "from_a", "from_b"]],
        ),
        (
            "c/data.csv.sz",
            vec![svec!["id", "a", "c"], svec!["1", "from_a", "from_c"]],
        ),
    ] {
        let mut cmd = wrk.command("joinp");
        cmd.args(["id", "a/data.csv.sz", "id", right]);
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        assert_eq!(got, expected, "right input: {right}");
    }
}

#[test]
fn joinp_low_memory_flag_removed() {
    // --low-memory had no effect on Polars' streaming engine, so it was removed.
    let wrk = Workdir::new("joinp_low_memory_flag_removed");
    wrk.create("a.csv", vec![svec!["k", "x"], svec!["1", "a"]]);
    wrk.create("b.csv", vec![svec!["k", "y"], svec!["1", "b"]]);

    let mut cmd = wrk.command("joinp");
    cmd.args(["k", "a.csv", "k", "b.csv", "--low-memory"]);
    wrk.assert_err(&mut cmd);
}

// ---------------------------------------------------------------------------
// joinp --streaming writes the join result batch by batch.
// ---------------------------------------------------------------------------

/// A 250,000-row left table (so --streaming writes several 100,000-row batches) whose keys
/// differ from the right table's only in case, plus a 1,000-row right table. With
/// `bad_last_row`, a final left row whose `v` isn't an integer makes the join fail after
/// most of the result has been streamed (with `--infer-len 1000`).
fn joinp_streaming_fixture(wrk: &Workdir, bad_last_row: bool) {
    let mut left = String::with_capacity(5_000_000);
    left.push_str("k,v\n");
    for i in 0..250_000_u32 {
        left.push_str(&format!("Key{},{i}\n", i % 1000));
    }
    if bad_last_row {
        left.push_str("Key1,oops\n");
    }
    wrk.create_from_string("left.csv", &left);

    let mut right = String::with_capacity(20_000);
    right.push_str("k,t\n");
    for j in 0..1000_u32 {
        right.push_str(&format!("key{j},t{j}\n"));
    }
    wrk.create_from_string("right.csv", &right);
}

#[test]
fn joinp_streaming_matches_collect() {
    // --ignore-case adds temporary key columns that are dropped again, and --sql-filter runs
    // on the join result: both are now part of the lazy plan that --streaming writes.
    let wrk = Workdir::new("joinp_streaming_matches_collect");
    joinp_streaming_fixture(&wrk, false);

    let run = |streaming: bool| {
        let mut cmd = wrk.command("joinp");
        cmd.args(["k", "left.csv", "k", "right.csv"])
            .args(["--ignore-case", "--maintain-order", "left"])
            .args(["--sql-filter", "SELECT * FROM join_result WHERE v % 2 = 0"]);
        if streaming {
            cmd.arg("--streaming");
        }
        wrk.stdout_and_stderr_on_success::<String>(&mut cmd)
    };
    let (collected, collected_shape) = run(false);
    let (streamed, streamed_shape) = run(true);

    assert_eq!(streamed, collected);
    assert!(
        streamed.starts_with("k,v,k_right,t\n"),
        "header: {}",
        &streamed[..40]
    );
    assert!(!streamed.contains("-transformed"));
    assert_eq!(streamed_shape.trim(), "(125000, 4)");
    assert_eq!(streamed_shape, collected_shape);
}

#[test]
fn joinp_streaming_empty_result_writes_header() {
    let wrk = Workdir::new("joinp_streaming_empty_result_writes_header");
    wrk.create("a.csv", vec![svec!["k", "x"], svec!["1", "a"]]);
    wrk.create("b.csv", vec![svec!["k", "y"], svec!["2", "b"]]);

    let mut cmd = wrk.command("joinp");
    cmd.args(["k", "a.csv", "k", "b.csv", "--streaming"]);
    let (got, shape) = wrk.stdout_and_stderr_on_success::<String>(&mut cmd);
    assert_eq!(got, "k,x,y");
    assert_eq!(shape.trim(), "(0, 3)");
}

/// Names of streaming temp files left in the workdir.
fn stream_temp_leftovers(wrk: &Workdir) -> Vec<String> {
    std::fs::read_dir(wrk.path(""))
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|name| name.starts_with(".qsv-stream-"))
        .collect()
}

#[test]
fn joinp_streaming_failure_keeps_existing_output() {
    // Streaming writes rows before the join finishes. A join that fails part-way must not
    // leave a truncated --output that looks complete: the old file stays, and no temp is left.
    let wrk = Workdir::new("joinp_streaming_failure_keeps_existing_output");
    joinp_streaming_fixture(&wrk, true);
    wrk.create_from_string("out.csv", "ORIGINAL\n");

    let mut cmd = wrk.command("joinp");
    cmd.args(["k", "left.csv", "k", "right.csv"]).args([
        "--ignore-case",
        "--streaming",
        "--infer-len",
        "1000",
        "-o",
        "out.csv",
    ]);
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(stderr.contains("oops"), "{stderr}");

    assert_eq!(wrk.read_to_string("out.csv").unwrap(), "ORIGINAL\n");
    let leftovers = stream_temp_leftovers(&wrk);
    assert!(
        leftovers.is_empty(),
        "temp files left behind: {leftovers:?}"
    );
}

#[test]
fn joinp_failure_keeps_existing_output() {
    // Without --streaming, the output is now opened only once the join has been computed,
    // so a failing join no longer truncates an existing --output first.
    let wrk = Workdir::new("joinp_failure_keeps_existing_output");
    joinp_streaming_fixture(&wrk, true);
    wrk.create_from_string("out.csv", "ORIGINAL\n");

    let mut cmd = wrk.command("joinp");
    cmd.args(["k", "left.csv", "k", "right.csv"]).args([
        "--ignore-case",
        "--infer-len",
        "1000",
        "-o",
        "out.csv",
    ]);
    wrk.assert_err(&mut cmd);

    assert_eq!(wrk.read_to_string("out.csv").unwrap(), "ORIGINAL\n");
}

/// Enrich `file`'s stats cache the way `viz smart --smarter` (and `pivotp --agg smart`) do, so
/// its date columns are typed Date/DateTime by qsv's date parser, then cache a joinp schema.
fn joinp_cache_schema_after_enrichment(wrk: &Workdir, file: &str) -> std::process::Output {
    wrk.create_from_string("right.csv", "id,name\n1,a\n2,b\n3,c\n");
    let mut moar = wrk.command("moarstats");
    moar.args([
        file,
        "--advanced",
        "--force",
        "--stats-options",
        "--infer-dates --cardinality --mode --mad --quartiles --percentiles --zero-padded-numeric \
         --force --stats-jsonl --dates-whitelist sniff",
    ]);
    wrk.assert_success(&mut moar);

    let mut cmd = wrk.command("joinp");
    cmd.args(["--cache-schema", "1", "id", file, "id", "right.csv"]);
    cmd.output().unwrap()
}

fn cached_pschema(wrk: &Workdir, file: &str) -> String {
    let canonical = wrk.path(file).canonicalize().unwrap();
    std::fs::read_to_string(format!("{}.pschema.json", canonical.display())).unwrap()
}

// A reused stats cache can type a column DateTime in a format qsv parses but Polars can't. The
// cached schema typed it Datetime anyway, so the join (and every later sqlp/joinp read of that
// .pschema.json) failed. Like util::infer_polars_schema (#4751), it must fall back to String.
#[test]
fn joinp_cache_schema_unparseable_dates_typed_string() {
    let wrk = Workdir::new("joinp_cache_schema_unparseable_dates_typed_string");
    wrk.create_from_string(
        "left.csv",
        "id,created\n1,04/18/2019 09:55:45 PM\n2,04/19/2019 10:01:02 AM\n3,05/01/2019 01:00:00 \
         PM\n",
    );
    let out = joinp_cache_schema_after_enrichment(&wrk, "left.csv");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let schema = cached_pschema(&wrk, "left.csv");
    assert!(
        schema.contains("\"created\": \"String\""),
        "unparseable dates must be String: {schema}"
    );
}

#[test]
fn joinp_cache_schema_iso_dates_keep_datetime() {
    let wrk = Workdir::new("joinp_cache_schema_iso_dates_keep_datetime");
    wrk.create_from_string(
        "left.csv",
        "id,created\n1,2019-04-18 21:55:45\n2,2019-04-19 10:01:02\n3,2019-05-01 13:00:00\n",
    );
    let out = joinp_cache_schema_after_enrichment(&wrk, "left.csv");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let schema = cached_pschema(&wrk, "left.csv");
    assert!(
        schema.contains("Datetime"),
        "dates Polars can parse keep a temporal type: {schema}"
    );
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
fn joinp_sniff_preamble_skips_preamble_rows() {
    let wrk = Workdir::new("joinp_sniff_preamble_skips_preamble_rows");
    wrk.create_from_string("p.csv", &preamble_csv());
    wrk.create_from_string("q.csv", &preamble_csv());
    let mut cmd = wrk.command("joinp");
    cmd.env("QSV_SNIFF_PREAMBLE", "1")
        .args(["id", "p.csv", "id", "q.csv"]);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert_eq!(got.len(), 41);
    assert_eq!(
        got[0],
        svec!["id", "name", "amount", "name_right", "amount_right"]
    );
}

#[test]
fn joinp_sniff_preamble_allstring_schema() {
    // --cache-schema -1/-2 build an all-string schema from the headers, which must be read
    // past the preamble too
    for mode in ["-1", "-2"] {
        let wrk = Workdir::new(&format!("joinp_sniff_preamble_allstring_schema{mode}"));
        wrk.create_from_string("p.csv", &preamble_csv());
        wrk.create_from_string("q.csv", &preamble_csv());
        let mut cmd = wrk.command("joinp");
        cmd.env("QSV_SNIFF_PREAMBLE", "1").args([
            "--cache-schema",
            mode,
            "id",
            "p.csv",
            "id",
            "q.csv",
        ]);
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        assert_eq!(got.len(), 41, "{mode}");
        assert_eq!(
            got[0],
            svec!["id", "name", "amount", "name_right", "amount_right"],
            "{mode}"
        );
    }
}

#[test]
fn joinp_sql_filter_copy_to_disabled_by_envvar() {
    // Polars SQL's `COPY (<query>) TO '<file>'` (pola-rs/polars#30834) is turned off by
    // QSV_SQL_DISABLE_FILE_WRITES, in --sql-filter too. The file must never be written.
    let wrk = Workdir::new("joinp_sql_filter_copy_to_disabled_by_envvar");
    wrk.create(
        "a.csv",
        vec![svec!["id", "x"], svec!["1", "a"], svec!["2", "b"]],
    );
    wrk.create("b.csv", vec![svec!["id", "y"], svec!["1", "c"]]);
    let out = wrk.path("copied.csv");

    let mut cmd = wrk.command("joinp");
    cmd.env("QSV_SQL_DISABLE_FILE_WRITES", "1")
        .args(["id", "a.csv", "id", "b.csv"])
        .arg("--sql-filter")
        .arg(format!(
            "COPY (SELECT * FROM join_result) TO '{}'",
            out.display()
        ));
    let stderr = wrk.output_stderr(&mut cmd);
    assert!(
        stderr.contains("writing files is disabled by QSV_SQL_DISABLE_FILE_WRITES"),
        "{stderr}"
    );
    assert!(!out.exists(), "COPY wrote {}", out.display());
}

// --nulls makes empty join keys match each other; without it they never match,
// whether the key column is read as text or as a number. Either way the key values
// themselves are not changed.
#[test]
fn joinp_nulls_controls_empty_key_matches() {
    let wrk = Workdir::new("joinp_nulls_controls_empty_key_matches");
    wrk.create_from_string("text1.csv", "k,a\nx,1\n,2\n");
    wrk.create_from_string("text2.csv", "k,b\nx,p\n,q\n");
    wrk.create_from_string("quoted2.csv", "k,b\nx,p\n\"\",q\n");
    wrk.create_from_string("int1.csv", "k,a\n1,x\n,w\n");
    wrk.create_from_string("int2.csv", "k,b\n1,p\n,q\n");
    wrk.create_from_string("zeros1.csv", "k,a\n0,x\n,y\nab,z\n");
    wrk.create_from_string("zeros2.csv", "k,b\n000,p\n,q\ncd,r\n");

    let join = |name: &str, left: &str, right: &str, extra: &[&str]| -> Vec<Vec<String>> {
        let mut cmd = wrk.command("joinp");
        cmd.args(["k", left, "k", right, "--maintain-order", "left_right"])
            .args(extra);
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        eprintln!("{name}: {got:?}");
        got
    };

    let text = |extra: &[&str]| join(&extra.join(" "), "text1.csv", "text2.csv", extra);
    assert_eq!(text(&[]), vec![svec!["k", "a", "b"], svec!["x", "1", "p"]]);
    assert_eq!(
        text(&["--nulls"]),
        vec![
            svec!["k", "a", "b"],
            svec!["x", "1", "p"],
            svec!["", "2", "q"]
        ]
    );
    // outer joins keep the empty-key rows, unmatched, with their keys as read
    assert_eq!(
        text(&["--left", "--null-value", "NA"]),
        vec![
            svec!["k", "a", "b"],
            svec!["x", "1", "p"],
            svec!["", "2", "NA"]
        ]
    );
    assert_eq!(
        text(&[
            "--left",
            "--sql-filter",
            "SELECT * FROM join_result WHERE k = ''"
        ]),
        vec![svec!["k", "a", "b"], svec!["", "2", ""]]
    );
    assert_eq!(
        text(&["--right"]),
        vec![
            svec!["a", "k", "b"],
            svec!["1", "x", "p"],
            svec!["", "", "q"]
        ]
    );
    assert_eq!(
        text(&["--full", "--null-value", "NA"]),
        vec![
            svec!["k", "a", "k_right", "b"],
            svec!["x", "1", "x", "p"],
            svec!["", "2", "NA", "NA"],
            svec!["NA", "NA", "", "q"]
        ]
    );
    assert_eq!(
        text(&["--full", "--coalesce"]),
        vec![
            svec!["k", "a", "b"],
            svec!["x", "1", "p"],
            svec!["", "2", ""],
            svec!["", "", "q"]
        ]
    );
    assert_eq!(
        text(&["--left-anti"]),
        vec![svec!["k", "a"], svec!["", "2"]]
    );
    assert_eq!(
        text(&["--left-semi"]),
        vec![svec!["k", "a"], svec!["x", "1"]]
    );
    // key transformations don't make empty text keys match either
    assert_eq!(
        text(&["-i"]),
        vec![svec!["k", "a", "k_right", "b"], svec!["x", "1", "x", "p"]]
    );

    // an unquoted empty key and a quoted "" match each other with --nulls
    assert_eq!(
        join("quoted", "text1.csv", "quoted2.csv", &["--nulls"]),
        vec![
            svec!["k", "a", "b"],
            svec!["x", "1", "p"],
            svec!["", "2", "q"]
        ]
    );

    assert_eq!(
        join("int", "int1.csv", "int2.csv", &[]),
        vec![svec!["k", "a", "b"], svec!["1", "x", "p"]]
    );
    assert_eq!(
        join("int --nulls", "int1.csv", "int2.csv", &["--nulls"]),
        vec![
            svec!["k", "a", "b"],
            svec!["1", "x", "p"],
            svec!["", "w", "q"]
        ]
    );

    // text keys with -z: "0" and "000" still match, but "000" isn't made empty, so it
    // doesn't match an empty key
    assert_eq!(
        join("zeros", "zeros1.csv", "zeros2.csv", &["-z"]),
        vec![svec!["k", "a", "k_right", "b"], svec!["0", "x", "000", "p"]]
    );
    // -z strips leading zeros before a line break inside a quoted key too
    wrk.create_from_string("nl1.csv", "k,a\n\"00\nA\",x\n");
    wrk.create_from_string("nl2.csv", "k,b\n\"\nA\",p\n");
    assert_eq!(
        join("newline", "nl1.csv", "nl2.csv", &["-z"]),
        vec![
            svec!["k", "a", "k_right", "b"],
            svec!["00\nA", "x", "\nA", "p"]
        ]
    );
}

fn asof_dates_workdir(name: &str) -> Workdir {
    let wrk = Workdir::new(name);
    wrk.create(
        "trades.csv",
        vec![
            svec!["ts", "due", "px"],
            svec!["01/03/2024", "02/03/2024", "1"],
            svec!["01/05/2024", "02/05/2024", "2"],
            svec!["02/01/2024", "03/01/2024", "3"],
        ],
    );
    // every day is 12 or less, so the dates are ambiguous
    wrk.create(
        "ambiguous.csv",
        vec![
            svec!["ts", "bid"],
            svec!["01/02/2024", "10"],
            svec!["01/04/2024", "20"],
            svec!["01/10/2024", "30"],
        ],
    );
    // 01/20/2024 can only be month-first
    wrk.create(
        "month_first.csv",
        vec![
            svec!["ts", "bid"],
            svec!["01/02/2024", "10"],
            svec!["01/04/2024", "20"],
            svec!["01/20/2024", "30"],
        ],
    );
    wrk
}

#[test]
fn joinp_asof_month_first_dates() {
    let wrk = asof_dates_workdir("joinp_asof_month_first_dates");

    // `due` isn't a join key, so it is kept as written
    let expected = vec![
        svec!["ts", "due", "px", "bid"],
        svec!["2024-01-03", "02/03/2024", "1", "10"],
        svec!["2024-01-05", "02/05/2024", "2", "20"],
        svec!["2024-02-01", "03/01/2024", "3", "30"],
    ];
    for right in ["ambiguous.csv", "month_first.csv"] {
        for extra in [&[][..], &["--streaming"], &["--cache-schema", "-1"]] {
            let mut cmd = wrk.command("joinp");
            cmd.env_remove("QSV_PREFER_DMY")
                .arg("--asof")
                .args(extra)
                .args(["ts", "trades.csv", "ts", right]);
            let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
            assert_eq!(got, expected, "{right} {extra:?}");
        }
    }
}

#[test]
fn joinp_asof_prefer_dmy_dates() {
    let wrk = asof_dates_workdir("joinp_asof_prefer_dmy_dates");

    let mut cmd = wrk.command("joinp");
    cmd.env("QSV_PREFER_DMY", "1")
        .arg("--asof")
        .args(["ts", "trades.csv", "ts", "ambiguous.csv"]);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["ts", "due", "px", "bid"],
        svec!["2024-01-02", "2024-01-03", "3", ""],
        svec!["2024-03-01", "2024-03-02", "1", "10"],
        svec!["2024-05-01", "2024-05-02", "2", "20"],
    ];
    assert_eq!(got, expected);

    // the right file shows that the dates are month-first, so the left file's are too
    let mut cmd = wrk.command("joinp");
    cmd.env("QSV_PREFER_DMY", "1").arg("--asof").args([
        "ts",
        "trades.csv",
        "ts",
        "month_first.csv",
    ]);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let ts: Vec<&str> = got.iter().skip(1).map(|row| row[0].as_str()).collect();
    assert_eq!(ts, ["2024-01-03", "2024-01-05", "2024-02-01"]);
}

#[test]
fn joinp_asof_day_first_shown_by_other_file() {
    let wrk = Workdir::new("joinp_asof_day_first_shown_by_other_file");
    wrk.create(
        "left.csv",
        vec![
            svec!["ts", "px"],
            svec!["6/1/2024", "1"],
            svec!["1/2/2024", "2"],
        ],
    );
    wrk.create(
        "right.csv",
        vec![
            svec!["ts", "bid"],
            svec!["5/1/2024", "10"],
            svec!["25/1/2024", "20"],
        ],
    );
    let mut cmd = wrk.command("joinp");
    cmd.env_remove("QSV_PREFER_DMY")
        .arg("--asof")
        .args(["ts", "left.csv", "ts", "right.csv"]);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["ts", "px", "bid"],
        svec!["2024-01-06", "1", "10"],
        svec!["2024-02-01", "2", "20"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn joinp_asof_month_first_datetimes() {
    let wrk = Workdir::new("joinp_asof_month_first_datetimes");
    wrk.create(
        "left.csv",
        vec![
            svec!["ts", "px"],
            svec!["01/03/2024 09:55:45 PM", "1"],
            svec!["1/3/2024 09:55:45 AM", "2"],
        ],
    );
    wrk.create(
        "right.csv",
        vec![
            svec!["ts", "bid"],
            svec!["01-03-2024T09:00", "10"],
            svec!["01.03.2024 20:00:01.5", "20"],
        ],
    );
    let mut cmd = wrk.command("joinp");
    cmd.env_remove("QSV_PREFER_DMY")
        .arg("--asof")
        .args(["--datetime-format", "%Y-%m-%d %H:%M:%S"])
        .args(["ts", "left.csv", "ts", "right.csv"]);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["ts", "px", "bid"],
        svec!["2024-01-03 09:55:45", "2", "10"],
        svec!["2024-01-03 21:55:45", "1", "20"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn joinp_asof_invalid_day_month_date() {
    let wrk = asof_dates_workdir("joinp_asof_invalid_day_month_date");
    wrk.create(
        "bad.csv",
        vec![
            svec!["ts", "bid"],
            svec!["01/02/2024", "10"],
            svec!["13/13/2024", "20"],
        ],
    );
    let args = ["ts", "trades.csv", "ts", "bad.csv"];

    let mut cmd = wrk.command("joinp");
    cmd.env_remove("QSV_PREFER_DMY").arg("--asof").args(args);
    let stderr = wrk.output_stderr(&mut cmd);
    assert!(
        stderr.contains(r#""13/13/2024" in join key "ts""#),
        "{stderr}"
    );

    let mut cmd = wrk.command("joinp");
    cmd.env_remove("QSV_PREFER_DMY")
        .args(["--asof", "--ignore-errors"])
        .args(args);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let bids: Vec<&str> = got.iter().skip(1).map(|row| row[3].as_str()).collect();
    assert_eq!(bids, ["10", "10", "10"]);
}

#[test]
fn joinp_asof_tolerance_all_strategies() {
    let wrk = Workdir::new("joinp_asof_tolerance_all_strategies");
    wrk.create(
        "left.csv",
        vec![
            svec!["ts", "n", "px"],
            svec!["2024-01-01T10:00:00", "100", "1"],
            svec!["2024-01-01T12:00:00", "200", "2"],
        ],
    );
    wrk.create(
        "before.csv",
        vec![
            svec!["ts", "n", "bid"],
            svec!["2024-01-01T09:59:00", "99", "10"],
        ],
    );
    wrk.create(
        "after.csv",
        vec![
            svec!["ts", "n", "bid"],
            svec!["2024-01-01T12:01:00", "201", "20"],
        ],
    );

    for (strategy, right, expected) in [
        ("backward", "before.csv", ["10", ""]),
        ("nearest", "before.csv", ["10", ""]),
        ("forward", "after.csv", ["", "20"]),
    ] {
        for (key, tolerance) in [("ts", "5m"), ("n", "5")] {
            for extra in [&[][..], &["--streaming"]] {
                let mut cmd = wrk.command("joinp");
                cmd.arg("--asof")
                    .args(["--strategy", strategy, "--tolerance", tolerance])
                    .args(extra)
                    .args([key, "left.csv", key, right])
                    .args(["--sql-filter", "select px, bid from join_result"]);
                let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
                let bids: Vec<&str> = got.iter().skip(1).map(|row| row[1].as_str()).collect();
                assert_eq!(bids, expected, "{strategy} {key} {extra:?}");
            }
        }
    }

    // a duration on a numeric key used to panic
    let mut cmd = wrk.command("joinp");
    cmd.args(["--asof", "--tolerance", "5m"])
        .args(["n", "left.csv", "n", "before.csv"]);
    let stderr = wrk.output_stderr(&mut cmd);
    assert!(
        stderr.contains("needs a date, datetime or time join key"),
        "{stderr}"
    );
}

#[test]
fn joinp_asof_impossible_date_is_no_evidence() {
    let wrk = asof_dates_workdir("joinp_asof_impossible_date_is_no_evidence");
    // 31/02/2024 is no date in either order, so it doesn't make the dates day-first
    wrk.create(
        "bad.csv",
        vec![
            svec!["ts", "bid"],
            svec!["01/02/2024", "10"],
            svec!["31/02/2024", "20"],
        ],
    );
    let mut cmd = wrk.command("joinp");
    cmd.env_remove("QSV_PREFER_DMY")
        .args(["--asof", "--ignore-errors"])
        .args(["ts", "trades.csv", "ts", "bad.csv"]);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let ts: Vec<&str> = got.iter().skip(1).map(|row| row[0].as_str()).collect();
    assert_eq!(ts, ["2024-01-03", "2024-01-05", "2024-02-01"]);
}

#[test]
fn joinp_asof_malformed_first_date() {
    let wrk = asof_dates_workdir("joinp_asof_malformed_first_date");
    wrk.create(
        "na.csv",
        vec![
            svec!["ts", "bid"],
            svec!["N/A", "0"],
            svec!["01/02/2024", "10"],
            svec!["01/04/2024", "20"],
        ],
    );
    let args = ["--tolerance", "2d", "ts", "trades.csv", "ts", "na.csv"];

    let mut cmd = wrk.command("joinp");
    cmd.env_remove("QSV_PREFER_DMY").arg("--asof").args(args);
    let stderr = wrk.output_stderr(&mut cmd);
    assert!(stderr.contains(r#""N/A" in join key "ts""#), "{stderr}");

    let mut cmd = wrk.command("joinp");
    cmd.env_remove("QSV_PREFER_DMY")
        .args(["--asof", "--ignore-errors"])
        .args(args);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let bids: Vec<&str> = got.iter().skip(1).map(|row| row[3].as_str()).collect();
    assert_eq!(bids, ["10", "20", ""]);
}

#[test]
fn joinp_asof_mixed_dates_and_datetimes() {
    let wrk = Workdir::new("joinp_asof_mixed_dates_and_datetimes");
    let (date, datetime) = (
        svec!["01/03/2024", "1"],
        svec!["01/03/2024 09:55:45 PM", "2"],
    );
    for (name, rows) in [("a.csv", [&date, &datetime]), ("b.csv", [&datetime, &date])] {
        wrk.create(
            name,
            vec![svec!["ts", "px"], rows[0].clone(), rows[1].clone()],
        );
    }
    wrk.create(
        "dates.csv",
        vec![svec!["ts", "bid"], svec!["01/02/2024", "10"]],
    );
    wrk.create(
        "iso.csv",
        vec![svec!["ts", "bid"], svec!["2024-01-02T00:00:00", "10"]],
    );
    // `qsv schema --polars` types datetimes as milliseconds
    wrk.create(
        "iso_ms.csv",
        vec![svec!["ts", "bid"], svec!["2024-01-02T00:00:00", "10"]],
    );
    wrk.create_from_string(
        "iso_ms.csv.pschema.json",
        r#"{"fields":{"ts":{"Datetime":["Milliseconds",null]},"bid":"Int64"},"metadata":null}"#,
    );

    let expected = vec![
        svec!["ts", "px", "bid"],
        svec!["2024-01-03 00:00:00", "1", "10"],
        svec!["2024-01-03 21:55:45", "2", "10"],
    ];
    for left in ["a.csv", "b.csv"] {
        for (right, cache) in [("dates.csv", "0"), ("iso.csv", "0"), ("iso_ms.csv", "1")] {
            let mut cmd = wrk.command("joinp");
            cmd.env_remove("QSV_PREFER_DMY")
                .args(["--asof", "--cache-schema", cache])
                .args(["--datetime-format", "%Y-%m-%d %H:%M:%S"])
                .args(["ts", left, "ts", right]);
            let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
            assert_eq!(got, expected, "{left} {right}");
        }
    }
}

#[test]
fn joinp_asof_cached_day_first_schema() {
    let wrk = asof_dates_workdir("joinp_asof_cached_day_first_schema");
    // a schema typed Date while QSV_PREFER_DMY was set
    wrk.create_from_string(
        "trades.csv.pschema.json",
        r#"{"fields":{"ts":"Date","due":"String","px":"Int64"},"metadata":null}"#,
    );
    for (right, expected) in [
        // nothing shows the order, so the cached day-first type applies to both files
        ("ambiguous.csv", ["2024-01-02", "2024-03-01", "2024-05-01"]),
        // the right file shows that both are month-first
        (
            "month_first.csv",
            ["2024-01-03", "2024-01-05", "2024-02-01"],
        ),
    ] {
        let mut cmd = wrk.command("joinp");
        cmd.env_remove("QSV_PREFER_DMY")
            .args(["--asof", "--cache-schema", "1"])
            .args(["ts", "trades.csv", "ts", right]);
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let ts: Vec<&str> = got.iter().skip(1).map(|row| row[0].as_str()).collect();
        assert_eq!(ts, expected, "{right}");
    }
}

#[test]
fn joinp_asof_prefer_dmy_other_files_key_name() {
    let wrk = Workdir::new("joinp_asof_prefer_dmy_other_files_key_name");
    // the left file's `quoted` isn't a join key, although the right file's is
    wrk.create(
        "left.csv",
        vec![svec!["traded", "quoted"], svec!["05/03/2024", "02/03/2024"]],
    );
    wrk.create(
        "right.csv",
        vec![svec!["quoted", "bid"], svec!["04/03/2024", "10"]],
    );
    let mut cmd = wrk.command("joinp");
    cmd.env("QSV_PREFER_DMY", "1").arg("--asof").args([
        "traded",
        "left.csv",
        "quoted",
        "right.csv",
    ]);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert_eq!(got[1][..2], ["2024-03-05", "2024-03-02"]);
    assert_eq!(got[1].last().unwrap(), "10");
}

// -i, -z and -N compare keys as text. A key read as a number in one file and as text in the other
// (here because of K1A 0B1) lost its leading zeros in one file only, so 00501 didn't match 00501.
// The rows were silently missing, while the same join without these options fails.
#[test]
fn joinp_key_transform_with_different_key_types() {
    let wrk = Workdir::new("joinp_key_transform_with_different_key_types");
    wrk.create(
        "left.csv",
        vec![
            svec!["zip", "name"],
            svec!["00501", "Holtsville"],
            svec!["02134", "Allston"],
            svec!["10001", "NYC"],
        ],
    );
    wrk.create(
        "right.csv",
        vec![
            svec!["zip", "country"],
            svec!["00501", "US"],
            svec!["02134", "US"],
            svec!["10001", "US"],
            svec!["K1A 0B1", "CA"],
        ],
    );

    // left.csv's zip is a number, output without its zeros, until a cached schema makes it text
    for (cache_schema, zip1, zip2) in [("0", "501", "2134"), ("1", "00501", "02134")] {
        let expected = vec![
            svec!["zip", "name", "zip_right", "country"],
            svec![zip1, "Holtsville", "00501", "US"],
            svec![zip2, "Allston", "02134", "US"],
            svec!["10001", "NYC", "10001", "US"],
        ];
        for option in [vec!["-i"], vec!["-z"], vec!["-N", "nfc"]] {
            let mut cmd = wrk.command("joinp");
            cmd.args(["--maintain-order", "left_right"])
                .args(["--cache-schema", cache_schema])
                .args(&option)
                .args(["zip", "left.csv", "zip", "right.csv"]);
            let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
            assert_eq!(got, expected, "{option:?}, --cache-schema {cache_schema}");
        }
    }

    // these rows all have a match
    let mut cmd = wrk.command("joinp");
    cmd.args(["-i", "--left-anti", "zip", "left.csv", "zip", "right.csv"]);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["zip", "name"]]);
}

// Keys matched by their text keep their type for the filters: `id > 2` on a number still works
// when the other file's ids are text.
#[test]
fn joinp_key_transform_filters_see_key_types() {
    let wrk = Workdir::new("joinp_key_transform_filters_see_key_types");
    wrk.create(
        "numbers.csv",
        vec![
            svec!["id", "x"],
            svec!["01", "a"],
            svec!["02", "b"],
            svec!["03", "c"],
        ],
    );
    wrk.create(
        "text.csv",
        vec![
            svec!["id", "y"],
            svec!["01", "r"],
            svec!["02", "s"],
            svec!["03", "t"],
            svec!["K1", "u"],
        ],
    );
    let numbers_left = ["id", "numbers.csv", "id", "text.csv"];
    let numbers_right = ["id", "text.csv", "id", "numbers.csv"];
    let sql = "SELECT * FROM join_result WHERE id + 1 > 3";

    for option in [vec!["-i"], vec!["-z"], vec!["-N", "nfc"]] {
        for streaming in [&[][..], &["--streaming"]] {
            for (filter, files, expected) in [
                (
                    ["--filter-left", "id + 1 > 3"],
                    numbers_left,
                    ["3", "c", "03", "t"],
                ),
                (
                    ["--filter-right", "id + 1 > 3"],
                    numbers_right,
                    ["03", "t", "3", "c"],
                ),
                (["--sql-filter", sql], numbers_left, ["3", "c", "03", "t"]),
            ] {
                let mut cmd = wrk.command("joinp");
                cmd.args(&option).args(streaming).args(filter).args(files);
                let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
                assert_eq!(got[1..], [expected], "{option:?} {streaming:?} {filter:?}");
            }
        }
    }
}

// An integer key against one with a decimal in any row: 3 became "3" in one file and "3.0" in
// the other, so nothing matched.
#[test]
fn joinp_key_transform_integer_and_float_keys() {
    let wrk = Workdir::new("joinp_key_transform_integer_and_float_keys");
    wrk.create("left.csv", vec![svec!["id", "x"], svec!["3", "l"]]);
    wrk.create(
        "right.csv",
        vec![svec!["id", "y"], svec!["3", "r"], svec!["2.5", "t"]],
    );
    for option in [vec!["-i"], vec!["-z"], vec!["-N", "nfc"]] {
        let mut cmd = wrk.command("joinp");
        cmd.args(&option)
            .args(["id", "left.csv", "id", "right.csv"]);
        let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
        assert_eq!(got[1..], [["3", "l", "3.0", "r"]], "{option:?}");
    }
}

// Listing a key column twice is an error from Polars. It used to panic if the key types differ.
#[test]
fn joinp_key_transform_repeated_key_column() {
    let wrk = Workdir::new("joinp_key_transform_repeated_key_column");
    wrk.create_from_string("l.csv", "id,x\n01,a\n");
    wrk.create_from_string("r.csv", "id,y,z\n01,r,01\nK,t,K\n");

    for args in [
        ["id,id", "l.csv", "id,z", "r.csv"],
        ["id,z", "r.csv", "id,id", "l.csv"],
    ] {
        for cache_schema in ["0", "1"] {
            let mut cmd = wrk.command("joinp");
            cmd.arg("-i")
                .args(args)
                .args(["--cache-schema", cache_schema]);
            let output = wrk.output(&mut cmd);
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert_eq!(output.status.code(), Some(1), "{stderr}");
            assert!(stderr.contains("duplicate"), "{stderr}");
            assert!(!stderr.contains("panicked"), "{stderr}");
        }
    }
}

// Keys typed differently match by their text, so the same number written differently doesn't.
#[test]
fn joinp_key_transform_same_number_written_differently() {
    let wrk = Workdir::new("joinp_key_transform_same_number_written_differently");
    wrk.create_from_string("int.csv", "k,a\n007,L\n");
    wrk.create_from_string("int_text.csv", "k,b\n7,R\nK1A,S\n");
    wrk.create_from_string("dec.csv", "k,a\n1.50,L\n");
    wrk.create_from_string("dec_text.csv", "k,b\n1.5,R\nK1A,S\n");

    for (option, left, right, rows) in [
        ("-i", "int.csv", "int_text.csv", 0),
        ("-z", "int.csv", "int_text.csv", 1),
        ("-i", "dec.csv", "dec_text.csv", 0),
        ("-z", "dec.csv", "dec_text.csv", 0),
    ] {
        let mut cmd = wrk.command("joinp");
        cmd.args([option, "k", left, "k", right]);
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        assert_eq!(got.len() - 1, rows, "{option} {left} {right}: {got:?}");
    }
}
