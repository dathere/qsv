use std::{borrow::ToOwned, collections::hash_map::Entry, process};

use foldhash::{HashMap, HashMapExt, HashSet, HashSetExt};
use serde::Deserialize;
use serde_json::Value;
use stats::Frequencies;

use crate::{Csv, CsvData, qcheck_sized, workdir::Workdir};

/// Decode a JSONL cache file and return the entry lines (skipping the metadata line).
fn decode_cache_fields(path: &std::path::Path) -> Vec<Value> {
    let contents = std::fs::read_to_string(path).unwrap();
    contents
        .lines()
        .skip(1) // skip metadata line
        .filter(|line| !line.is_empty())
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// Tamper with a JSONL cache file by replacing the first occurrence of `old_count`
/// with `new_count` in the frequency entries. Used to prove cache reads.
fn tamper_cache(path: &std::path::Path, old_count: u64, new_count: u64) {
    let contents = std::fs::read_to_string(path).expect("tamper_cache: failed to read cache file");
    let mut lines: Vec<String> = contents.lines().map(String::from).collect();
    let mut found = false;
    // lines[0] is metadata; lines[1..] are entries
    'outer: for line in lines.iter_mut().skip(1) {
        let mut entry: Value =
            serde_json::from_str(line).expect("tamper_cache: failed to parse entry line");
        for freq in entry["frequencies"]
            .as_array_mut()
            .expect("tamper_cache: 'frequencies' key missing or not an array in entry")
        {
            if freq["count"].as_u64() == Some(old_count) {
                freq["count"] = Value::from(new_count);
                found = true;
                *line =
                    serde_json::to_string(&entry).expect("tamper_cache: failed to re-encode entry");
                break 'outer;
            }
        }
    }
    assert!(
        found,
        "Could not find count {old_count} in cache to tamper with"
    );
    std::fs::write(path, lines.join("\n")).expect("tamper_cache: failed to write tampered cache");
}

/// Overwrite the `qsv_version` recorded in a JSONL cache's metadata line, simulating a cache
/// left behind by a different qsv release.
fn set_cache_version(path: &std::path::Path, version: &str) {
    let contents = std::fs::read_to_string(path).expect("set_cache_version: failed to read cache");
    let mut lines: Vec<String> = contents.lines().map(String::from).collect();
    let mut meta: Value =
        serde_json::from_str(&lines[0]).expect("set_cache_version: failed to parse metadata line");
    meta["qsv_version"] = Value::from(version);
    lines[0] = serde_json::to_string(&meta).expect("set_cache_version: failed to re-encode");
    std::fs::write(path, lines.join("\n")).expect("set_cache_version: failed to write cache");
}

/// Read one field out of a JSONL cache's metadata line.
fn cache_meta(path: &std::path::Path, key: &str) -> Value {
    let contents = std::fs::read_to_string(path).expect("cache_meta: failed to read cache");
    let meta: Value =
        serde_json::from_str(contents.lines().next().expect("cache_meta: empty file"))
            .expect("cache_meta: failed to parse metadata line");
    meta[key].clone()
}

fn setup(name: &str) -> (Workdir, process::Command) {
    let rows = vec![
        svec!["h1", "h2"],
        svec!["a", "z"],
        svec!["a", "y"],
        svec!["a", "y"],
        svec!["b", "z"],
        svec!["a", "Y"],
        svec!["", "z"],
        svec!["(NULL)", "x"],
    ];

    let wrk = Workdir::new(name);
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv");

    (wrk, cmd)
}

#[test]
fn frequency_no_headers() {
    let (wrk, mut cmd) = setup("frequency_no_headers");
    cmd.args(["--limit", "0"])
        .args(["--select", "1"])
        .arg("--no-headers")
        .arg("--pct-nulls");

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got = got.into_iter().skip(1).collect();
    got.sort_unstable();
    let expected = vec![
        svec!["1", "(NULL)", "1", "12.5", "2"],
        svec!["1", "(NULL)", "1", "12.5", "2"],
        svec!["1", "a", "4", "50", "1"],
        svec!["1", "b", "1", "12.5", "2"],
        svec!["1", "h1", "1", "12.5", "2"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_casesensitive() {
    let (wrk, mut cmd) = setup("frequency_casesensitive");
    cmd.args(["--limit", "0"]).args(["--select", "h2"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["h2", "Y", "1", "14.28571", "3"],
        svec!["h2", "x", "1", "14.28571", "3"],
        svec!["h2", "y", "2", "28.57143", "2"],
        svec!["h2", "z", "3", "42.85714", "1"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_ignorecase() {
    let (wrk, mut cmd) = setup("frequency_ignorecase");
    cmd.arg("--ignore-case")
        .args(["--limit", "0"])
        .args(["--select", "h2"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["h2", "x", "1", "14.28571", "2"],
        svec!["h2", "y", "3", "42.85714", "1"],
        svec!["h2", "z", "3", "42.85714", "1"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_trim() {
    let wrk = Workdir::new("frequency_trim");

    let rows = vec![
        svec!["h1", "h2"],
        svec!["a", "z"],
        svec!["a", "y"],
        svec!["a", "y"],
        svec!["b", "z"],
        svec!["a", "Y"],
        svec!["", "z"],
        svec!["(NULL)", "x"],
        svec!["a ", " z"],
        svec!["     A", "  Z   "],
        svec!["  a  ", " Y "],
        svec![" A     ", "y "],
        svec!["a", "y "],
        svec!["b", "y "],
        svec!["b", "  Z   "],
    ];

    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--select", "h2"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["h2", "Y", "2", "14.28571", "3"],
        svec!["h2", "Z", "2", "14.28571", "3"],
        svec!["h2", "x", "1", "7.14286", "4"],
        svec!["h2", "y", "5", "35.71429", "1"],
        svec!["h2", "z", "4", "28.57143", "2"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_no_trim() {
    let wrk = Workdir::new("frequency_no_trim");

    let rows = vec![
        svec!["h1", "h2"],
        svec!["a", "z"],
        svec!["a", "y"],
        svec!["a", "y"],
        svec!["b", "z"],
        svec!["a", "Y"],
        svec!["", "z"],
        svec!["(NULL)", "x"],
        svec!["a ", " z"],
        svec!["     A", "  Z   "],
        svec!["  a  ", " Y "],
        svec![" A     ", "y "],
        svec!["a", "y "],
        svec!["b", "y "],
        svec!["b", "  Z   "],
    ];

    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--select", "h2"])
        .arg("--no-trim");

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["h2", "  Z   ", "2", "14.28571", "2"],
        svec!["h2", " Y ", "1", "7.14286", "3"],
        svec!["h2", " z", "1", "7.14286", "3"],
        svec!["h2", "Y", "1", "7.14286", "3"],
        svec!["h2", "x", "1", "7.14286", "3"],
        svec!["h2", "y", "2", "14.28571", "2"],
        svec!["h2", "y ", "3", "21.42857", "1"],
        svec!["h2", "z", "3", "21.42857", "1"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_no_nulls() {
    let (wrk, mut cmd) = setup("frequency_no_nulls");
    cmd.arg("--no-nulls")
        .args(["--limit", "0"])
        .args(["--select", "h1"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["h1", "(NULL)", "1", "16.66667", "2"],
        svec!["h1", "a", "4", "66.66667", "1"],
        svec!["h1", "b", "1", "16.66667", "2"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_nulls() {
    // With new default behavior, NULLs (empty strings) are excluded from percentage denominator
    // and have empty percentage/rank. Literal "(NULL)" string is included normally.
    // Data: a(4), b(1), ""(1), "(NULL)"(1) = 7 total, 6 non-NULL
    let (wrk, mut cmd) = setup("frequency_nulls");
    cmd.args(["--limit", "0"]).args(["--select", "h1"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["h1", "(NULL)", "1", "", ""], // empty string NULL - empty pct/rank
        svec!["h1", "(NULL)", "1", "16.66667", "2"], // literal "(NULL)" string
        svec!["h1", "a", "4", "66.66667", "1"],
        svec!["h1", "b", "1", "16.66667", "2"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_limit() {
    let (wrk, mut cmd) = setup("frequency_limit");
    cmd.args(["--limit", "1"]).arg("--pct-nulls");

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["h1", "Other (3)", "3", "42.85714", "0"],
        svec!["h1", "a", "4", "57.14286", "1"],
        svec!["h2", "Other (3)", "4", "57.14286", "0"],
        svec!["h2", "z", "3", "42.85714", "1"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_pct_dec_places() {
    let (wrk, mut cmd) = setup("frequency_pct_dec_places");
    cmd.args(["--limit", "1"])
        .args(["--pct-dec-places", "3"])
        .arg("--pct-nulls");

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["h1", "Other (3)", "3", "42.857", "0"],
        svec!["h1", "a", "4", "57.143", "1"],
        svec!["h2", "Other (3)", "4", "57.143", "0"],
        svec!["h2", "z", "3", "42.857", "1"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_neg_pct_dec_places() {
    let (wrk, mut cmd) = setup("frequency_neg_pct_dec_places");
    cmd.args(["--limit", "1"])
        .args(["--pct-dec-places", "-4"])
        .arg("--pct-nulls");

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["h1", "Other (3)", "3", "42.8571", "0"],
        svec!["h1", "a", "4", "57.1429", "1"],
        svec!["h2", "Other (3)", "4", "57.1429", "0"],
        svec!["h2", "z", "3", "42.8571", "1"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_limit_no_other() {
    let (wrk, mut cmd) = setup("frequency_limit_no_other");
    cmd.args(["--limit", "1"])
        .args(["--other-text", "<NONE>"])
        .arg("--pct-nulls");

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["h1", "a", "4", "57.14286", "1"],
        svec!["h2", "z", "3", "42.85714", "1"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_negative_limit() {
    let (wrk, mut cmd) = setup("frequency_negative_limit");
    cmd.args(["--limit", "-4"]).arg("--pct-nulls");

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["h1", "Other (3)", "3", "42.85714", "0"],
        svec!["h1", "a", "4", "57.14286", "1"],
        svec!["h2", "Other (4)", "7", "100", "0"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_limit_threshold() {
    let (wrk, mut cmd) = setup("frequency_limit_threshold");
    cmd.args(["--limit", "-4"])
        .args(["--lmt-threshold", "4"])
        .arg("--pct-nulls");

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["h1", "Other (3)", "3", "42.85714", "0"],
        svec!["h1", "a", "4", "57.14286", "1"],
        svec!["h2", "Other (4)", "7", "100", "0"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_limit_threshold_notmet() {
    // both columns have 4 unique values, below the threshold of 5
    let (wrk, mut cmd) = setup("frequency_limit_threshold_notmet");
    cmd.args(["--limit", "-2"])
        .args(["--lmt-threshold", "5"])
        .arg("--pct-nulls");

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["h1", "(NULL)", "1", "14.28571", "2"],
        svec!["h1", "(NULL)", "1", "14.28571", "2"],
        svec!["h1", "a", "4", "57.14286", "1"],
        svec!["h1", "b", "1", "14.28571", "2"],
        svec!["h2", "Y", "1", "14.28571", "3"],
        svec!["h2", "x", "1", "14.28571", "3"],
        svec!["h2", "y", "2", "28.57143", "2"],
        svec!["h2", "z", "3", "42.85714", "1"],
    ];
    assert_eq!(got, expected);
}

// --lmt-threshold applies limits only to columns with at least that many unique values:
// `hi` (6 unique) is limited, `lo` (2 unique) is returned in full.
fn setup_lmt_threshold_mixed(name: &str) -> (Workdir, process::Command) {
    let rows = vec![
        svec!["lo", "hi", "w"],
        svec!["x", "a", "1"],
        svec!["x", "a", "1"],
        svec!["x", "a", "1"],
        svec!["y", "b", "1"],
        svec!["y", "c", "1"],
        svec!["x", "d", "1"],
        svec!["y", "e", "1"],
        svec!["x", "f", "1"],
    ];
    let wrk = Workdir::new(name);
    wrk.create("in.csv", rows);
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "1"])
        .args(["--lmt-threshold", "4"]);
    (wrk, cmd)
}

fn lmt_threshold_mixed_expected() -> Vec<Vec<String>> {
    vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["lo", "x", "5", "62.5", "1"],
        svec!["lo", "y", "3", "37.5", "2"],
        svec!["hi", "a", "3", "37.5", "1"],
        svec!["hi", "Other (5)", "5", "62.5", "0"],
    ]
}

#[test]
fn frequency_limit_threshold_limits_only_high_cardinality() {
    let (wrk, mut cmd) = setup_lmt_threshold_mixed("frequency_lmt_threshold_high_card");
    cmd.args(["--select", "lo,hi"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert_eq!(got, lmt_threshold_mixed_expected());
}

#[test]
fn frequency_limit_threshold_limits_only_high_cardinality_weighted() {
    let (wrk, mut cmd) = setup_lmt_threshold_mixed("frequency_lmt_threshold_high_card_weighted");
    cmd.args(["--select", "lo,hi,w"]).args(["--weight", "w"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert_eq!(got, lmt_threshold_mixed_expected());
}

// `v` has 4 unique values counting NULL, 3 without. With --pct-nulls off (the default),
// NULL is set aside before the threshold is tested, so 3 < 4 and `v` is returned in full;
// the top-N fast path must agree with the full-sort path on that count.
fn setup_lmt_threshold_null_boundary(name: &str) -> (Workdir, process::Command) {
    let rows = vec![
        svec!["v", "k"],
        svec!["a", "1"],
        svec!["a", "1"],
        svec!["a", "1"],
        svec!["b", "1"],
        svec!["c", "1"],
        svec!["", "1"],
    ];
    let wrk = Workdir::new(name);
    wrk.create("in.csv", rows);
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--select", "v"])
        .args(["--limit", "1"])
        .args(["--lmt-threshold", "4"]);
    (wrk, cmd)
}

#[test]
fn frequency_limit_threshold_null_set_aside() {
    let (wrk, mut cmd) = setup_lmt_threshold_null_boundary("frequency_lmt_threshold_null_aside");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["v", "a", "3", "60", "1"],
        svec!["v", "b", "1", "20", "2"],
        svec!["v", "c", "1", "20", "2"],
        svec!["v", "(NULL)", "1", "", ""],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_limit_threshold_null_counted() {
    let (wrk, mut cmd) = setup_lmt_threshold_null_boundary("frequency_lmt_threshold_null_counted");
    cmd.arg("--pct-nulls");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["v", "a", "3", "50", "1"],
        svec!["v", "Other (3)", "3", "50", "0"],
    ];
    assert_eq!(got, expected);
}

// With a NULL set aside, the weighted "Other" row must still account for the values
// past --limit; NULL was subtracted from the unique count twice, dropping `b` entirely.
#[test]
fn frequency_weighted_other_with_null() {
    let wrk = Workdir::new("frequency_weighted_other_with_null");
    let rows = vec![
        svec!["v", "w"],
        svec!["a", "1"],
        svec!["a", "1"],
        svec!["a", "1"],
        svec!["b", "1"],
        svec!["", "1"],
    ];
    wrk.create("in.csv", rows);

    for threshold in ["0", "1"] {
        let mut cmd = wrk.command("frequency");
        cmd.arg("in.csv")
            .args(["--select", "v,w"])
            .args(["--weight", "w"])
            .args(["--limit", "1"])
            .args(["--lmt-threshold", threshold]);

        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = vec![
            svec!["field", "value", "count", "percentage", "rank"],
            svec!["v", "a", "3", "75", "1"],
            svec!["v", "Other (1)", "1", "25", "0"],
            svec!["v", "(NULL)", "1", "", ""],
        ];
        assert_eq!(got, expected, "--lmt-threshold {threshold}");
    }
}

// The parallel path folds every chunk's tables into one accumulator per column,
// pre-sized from the stats cache. 300 indexed rows at -j 4 give 4 chunks, so the fold
// really merges; it must match the sequential (-j 1) path exactly. Weights are
// multiples of 0.25 so their sums are exact in any merge order.
#[test]
fn frequency_parallel_fold_matches_sequential() {
    let wrk = Workdir::new("frequency_parallel_fold_matches_sequential");
    let mut rows = vec![svec!["id", "lo", "mid", "hi", "w"]];
    for i in 0..300_usize {
        rows.push(vec![
            i.to_string(),                      // all-unique: skipped while counting
            ["x", "y", "z"][i % 3].to_string(), // 3 values
            format!("m{}", (i * 7) % 41),       // 41 values
            format!("h{}", (i * 13) % 251),     // 251 values, some repeated
            (((i % 4) + 1) as f64 * 0.25).to_string(),
        ]);
    }
    wrk.create_indexed("in.csv", rows);

    // populate the stats cache so the accumulator is pre-sized from cardinality
    let mut stats = wrk.command("stats");
    stats.arg("in.csv").arg("--cardinality");
    wrk.assert_success(&mut stats);

    for weighted in [false, true] {
        let run = |jobs: &str| {
            let mut cmd = wrk.command("frequency");
            cmd.arg("in.csv")
                .args(["--limit", "0"])
                .args(["--jobs", jobs]);
            if weighted {
                cmd.args(["--weight", "w"]);
            } else {
                cmd.args(["--select", "id,lo,mid,hi"]);
            }
            wrk.read_stdout::<Vec<Vec<String>>>(&mut cmd)
        };
        let sequential: Vec<Vec<String>> = run("1");
        let parallel: Vec<Vec<String>> = run("4");
        assert!(sequential.len() > 250, "weighted={weighted}: too few rows");
        assert_eq!(parallel, sequential, "weighted={weighted}");
    }
}

// Locks the top_n/bottom_n tie-break used by the --limit fast path: on a count
// tie at the cutoff, the lexicographically SMALLEST values are kept (matching
// par_frequent). Guards against a regression in qsv-stats top_n's tie-break.
#[test]
fn frequency_limit_tiebreak() {
    let wrk = Workdir::new("frequency_limit_tiebreak");
    wrk.create(
        "in.csv",
        vec![
            svec!["h"],
            svec!["zz"],
            svec!["zz"],
            svec!["zz"],
            svec!["zz"],
            svec!["zz"],
            svec!["aa"],
            svec!["aa"],
            svec!["bb"],
            svec!["bb"],
            svec!["cc"],
            svec!["cc"],
            svec!["dd"],
            svec!["dd"],
            svec!["ee"],
            svec!["ee"],
        ],
    );
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv").args(["--limit", "3"]).arg("--pct-nulls");

    let mut got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["h", "Other (3)", "6", "40", "0"],
        svec!["h", "aa", "2", "13.33333", "2"],
        svec!["h", "bb", "2", "13.33333", "2"],
        svec!["h", "zz", "5", "33.33333", "1"],
    ];
    assert_eq!(got, expected);
}

// Default --pct-nulls (false): a rare NULL whose count falls outside the fetched
// top-N must still be reported (its count is fetched directly), and the limit
// applies only to non-NULL values. Exercises the fast-path NULL handling.
#[test]
fn frequency_limit_rare_null_default() {
    let wrk = Workdir::new("frequency_limit_rare_null_default");
    wrk.create(
        "in.csv",
        vec![
            svec!["h"],
            svec!["a"],
            svec!["a"],
            svec!["a"],
            svec!["a"],
            svec!["a"],
            svec!["a"],
            svec!["b"],
            svec!["b"],
            svec!["b"],
            svec!["c"],
            svec![""],
            svec![""],
        ],
    );
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv").args(["--limit", "1"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    got.sort_unstable();
    // Derived from fast-path semantics; verified against actual output.
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["h", "(NULL)", "2", "", ""],
        svec!["h", "Other (2)", "4", "40", "0"],
        svec!["h", "a", "6", "60", "1"],
    ];
    assert_eq!(got, expected);
}

// --asc positive limit exercises bottom_n on the fast path.
#[test]
fn frequency_asc_limit_bottom_n() {
    let wrk = Workdir::new("frequency_asc_limit_bottom_n");
    wrk.create(
        "in.csv",
        vec![
            svec!["h"],
            svec!["a"],
            svec!["a"],
            svec!["a"],
            svec!["b"],
            svec!["b"],
            svec!["c"],
            svec!["d"],
            svec!["e"],
        ],
    );
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .arg("--asc")
        .args(["--limit", "2"])
        .arg("--pct-nulls");

    let mut got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    got.sort_unstable();
    // Derived from fast-path semantics; verified against actual output.
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["h", "Other (3)", "6", "75", "0"],
        svec!["h", "c", "1", "12.5", "1"],
        svec!["h", "d", "1", "12.5", "1"],
    ];
    assert_eq!(got, expected);
}
#[test]
fn frequency_asc() {
    let (wrk, mut cmd) = setup("frequency_asc");
    cmd.args(["--select", "h2"]).arg("--asc");

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["h2", "Y", "1", "14.28571", "1"],
        svec!["h2", "x", "1", "14.28571", "1"],
        svec!["h2", "y", "2", "28.57143", "2"],
        svec!["h2", "z", "3", "42.85714", "3"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_asc_ignorecase() {
    let (wrk, mut cmd) = setup("frequency_asc_ignorecase");
    cmd.arg("--ignore-case")
        .args(["--select", "h2"])
        .arg("--asc");

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["h2", "x", "1", "14.28571", "1"],
        svec!["h2", "y", "3", "42.85714", "2"],
        svec!["h2", "z", "3", "42.85714", "2"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_custom_other_text() {
    let (wrk, mut cmd) = setup("frequency_custom_other_text");
    cmd.args(["--limit", "-4"])
        .args(["--lmt-threshold", "4"])
        .args(["--other-text", "其他"])
        .arg("--pct-nulls");

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["h1", "a", "4", "57.14286", "1"],
        svec!["h1", "其他 (3)", "3", "42.85714", "0"],
        svec!["h2", "其他 (4)", "7", "100", "0"],
    ];
    assert_eq!(got, expected);
}

// Output order is asserted unsorted: --limit 1 keeps z (3) in h2 while Other holds y, Y, x (4),
// so --other-sorted must put Other FIRST there. In h1, Other (3) stays after a (4). These tests
// used to sort their output, which let CSV ignore --other-sorted unnoticed (#4724).
#[test]
fn frequency_custom_other_text_sorted() {
    let (wrk, mut cmd) = setup("frequency_custom_other_text_sorted");
    cmd.args(["--limit", "1"])
        .args(["--other-text", "Ibang halaga"])
        .arg("--other-sorted")
        .arg("--pct-nulls");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["h1", "a", "4", "57.14286", "1"],
        svec!["h1", "Ibang halaga (3)", "3", "42.85714", "0"],
        svec!["h2", "Ibang halaga (3)", "4", "57.14286", "0"],
        svec!["h2", "z", "3", "42.85714", "1"],
    ];
    assert_eq!(got, expected);
}

// See frequency_custom_other_text_sorted: asserted unsorted, Other outranks z in h2.
#[test]
fn frequency_other_sorted() {
    let (wrk, mut cmd) = setup("frequency_other_sorted");
    cmd.args(["--limit", "1"])
        .arg("--other-sorted")
        .arg("--pct-nulls");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["h1", "a", "4", "57.14286", "1"],
        svec!["h1", "Other (3)", "3", "42.85714", "0"],
        svec!["h2", "Other (3)", "4", "57.14286", "0"],
        svec!["h2", "z", "3", "42.85714", "1"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_other_text_none() {
    let (wrk, mut cmd) = setup("frequency_other_text_none");
    cmd.args(["--limit", "-4"])
        .args(["--lmt-threshold", "4"])
        .args(["--other-text", "<NONE>"])
        .arg("--pct-nulls");

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["h1", "a", "4", "57.14286", "1"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_select() {
    let (wrk, mut cmd) = setup("frequency_select");
    cmd.args(["--limit", "0"]).args(["--select", "h2"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["h2", "Y", "1", "14.28571", "3"],
        svec!["h2", "x", "1", "14.28571", "3"],
        svec!["h2", "y", "2", "28.57143", "2"],
        svec!["h2", "z", "3", "42.85714", "1"],
    ];
    assert_eq!(got, expected);
}

// Test that selecting columns in a different order than the original CSV
// correctly maps field names to their values. This is a regression test for
// a bug where the frequency command would swap column values when user-specified
// column order differed from the original CSV column order.
#[test]
fn frequency_select_order() {
    let wrk = Workdir::new("frequency_select_order");

    // Create CSV with columns in order: id, status, borough, agency
    let rows = vec![
        svec!["id", "status", "borough", "agency"],
        svec!["1", "Open", "BROOKLYN", "DCA"],
        svec!["2", "Closed", "QUEENS", "DOT"],
        svec!["3", "Pending", "MANHATTAN", "DEP"],
        svec!["4", "Open", "BRONX", "DCA"],
        svec!["5", "Closed", "BROOKLYN", "DOT"],
        svec!["6", "Open", "QUEENS", "DEP"],
        svec!["7", "Pending", "MANHATTAN", "DCA"],
        svec!["8", "Closed", "BRONX", "DOT"],
    ];
    wrk.create("in.csv", rows);

    // Select columns in reverse order: borough, status (different from original order)
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--select", "borough,status"])
        .args(["--limit", "0"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // Verify borough field has borough values (not status values)
    // and status field has status values (not borough values)
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["borough", "BRONX", "2", "25", "1"],
        svec!["borough", "BROOKLYN", "2", "25", "1"],
        svec!["borough", "MANHATTAN", "2", "25", "1"],
        svec!["borough", "QUEENS", "2", "25", "1"],
        svec!["status", "Closed", "3", "37.5", "1"],
        svec!["status", "Open", "3", "37.5", "1"],
        svec!["status", "Pending", "2", "25", "2"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_all_unique() {
    let wrk = Workdir::new("frequency_all_unique");
    let testdata = wrk.load_test_file("boston311-100.csv");
    let mut cmd = wrk.command("frequency");
    cmd.args(["--select", "1"]).arg(testdata);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["case_enquiry_id", "<ALL_UNIQUE>", "100", "100", "0"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_all_unique_with_stats_cache() {
    let wrk = Workdir::new("frequency_all_unique_with_stats_cache");
    let testdata = wrk.load_test_file("boston311-100.csv");

    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg(testdata.clone())
        .arg("--cardinality")
        .arg("--stats-jsonl");

    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("frequency");
    cmd.args(["--select", "1"]).arg(testdata);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["case_enquiry_id", "<ALL_UNIQUE>", "100", "100", "0"],
    ];
    assert_eq!(got, expected);
}

// Regression tests for duplicate-named columns. Per-column cardinality used to be
// looked up by header NAME, so every duplicate inherited the FIRST duplicate's
// stats (all classified identically). The fix keys cardinality/all-unique by
// column POSITION, so each duplicate is classified on its own data.
#[test]
fn frequency_duplicate_headers_distinct_data() {
    let wrk = Workdir::new("frequency_duplicate_headers_distinct_data");
    // both columns are named "id": col 1 is all-unique, col 2 is red=3/blue=1
    let rows = vec![
        svec!["id", "id"],
        svec!["a", "red"],
        svec!["b", "red"],
        svec!["c", "blue"],
        svec!["d", "red"],
    ];
    wrk.create("in.csv", rows);

    // create stats cache so cardinalities are available
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        // col 1 (a,b,c,d) is genuinely all-unique
        svec!["id", "<ALL_UNIQUE>", "4", "100", "0"],
        // col 2 (red,red,blue,red) must report its OWN distribution, NOT all-unique
        svec!["id", "red", "3", "75", "1"],
        svec!["id", "blue", "1", "25", "2"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_duplicate_headers_jsonl_cache() {
    let wrk = Workdir::new("frequency_duplicate_headers_jsonl_cache");
    let rows = vec![
        svec!["id", "id"],
        svec!["a", "red"],
        svec!["b", "red"],
        svec!["c", "blue"],
        svec!["d", "red"],
    ];
    wrk.create("in.csv", rows);

    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv").arg("--frequency-jsonl");
    wrk.assert_success(&mut cmd);

    let cache_path = wrk.path("in.freq.csv.data.jsonl");
    assert!(cache_path.exists(), "Frequency cache file should exist");

    let fields = decode_cache_fields(&cache_path);
    assert_eq!(fields.len(), 2, "Should have one entry per column");

    // First "id" column: genuinely all-unique, cardinality 4
    assert_eq!(fields[0]["field"], "id");
    assert_eq!(fields[0]["cardinality"], 4);
    let freqs0 = fields[0]["frequencies"].as_array().unwrap();
    assert_eq!(freqs0.len(), 1);
    assert_eq!(freqs0[0]["value"], "<ALL_UNIQUE>");

    // Second "id" column: cardinality 2, holds its OWN distribution (red=3, blue=1)
    assert_eq!(fields[1]["field"], "id");
    assert_eq!(fields[1]["cardinality"], 2);
    let freqs1 = fields[1]["frequencies"].as_array().unwrap();
    assert_eq!(freqs1.len(), 2);
    assert_eq!(freqs1[0]["value"], "red");
    assert_eq!(freqs1[0]["count"], 3);
    assert_eq!(freqs1[1]["value"], "blue");
    assert_eq!(freqs1[1]["count"], 1);
}

#[test]
fn frequency_duplicate_headers_jsonl_high_cardinality() {
    let wrk = Workdir::new("frequency_duplicate_headers_jsonl_high_cardinality");
    // both columns are named "x": col 1 is all-unique (card 6), col 2 is card 3
    let rows = vec![
        svec!["x", "x"],
        svec!["1", "a"],
        svec!["2", "a"],
        svec!["3", "b"],
        svec!["4", "a"],
        svec!["5", "b"],
        svec!["6", "c"],
    ];
    wrk.create("in.csv", rows);

    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("frequency");
    // threshold 2: col 2 (cardinality 3 > 2) is HIGH_CARDINALITY; col 1 is ALL_UNIQUE
    cmd.arg("in.csv")
        .args(["--high-card-threshold", "2"])
        .arg("--frequency-jsonl");
    wrk.assert_success(&mut cmd);

    let cache_path = wrk.path("in.freq.csv.data.jsonl");
    let fields = decode_cache_fields(&cache_path);
    assert_eq!(fields.len(), 2);

    // col 1: all-unique on its OWN cardinality (6)
    assert_eq!(fields[0]["cardinality"], 6);
    let freqs0 = fields[0]["frequencies"].as_array().unwrap();
    assert_eq!(freqs0[0]["value"], "<ALL_UNIQUE>");

    // col 2: classified high-cardinality on its OWN cardinality (3), NOT all-unique
    assert_eq!(fields[1]["cardinality"], 3);
    let freqs1 = fields[1]["frequencies"].as_array().unwrap();
    assert_eq!(freqs1.len(), 1);
    assert_eq!(freqs1[0]["value"], "<HIGH_CARDINALITY>");
}

#[test]
fn frequency_custom_null_text() {
    let wrk = Workdir::new("frequency_custom_null_text");
    let testdata = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("frequency");
    cmd.args(["--select", "fire_district"])
        .args(["--null-text", "<NADA Y MUCHO MAS>"])
        .arg(testdata)
        .arg("--pct-nulls"); // Include NULLs in percentage/rank to test custom null text

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["fire_district", "3", "19", "19", "1"],
        svec!["fire_district", "4", "16", "16", "2"],
        svec!["fire_district", "7", "14", "14", "3"],
        svec!["fire_district", "6", "13", "13", "4"],
        svec!["fire_district", "8", "9", "9", "5"],
        svec!["fire_district", "1", "8", "8", "6"],
        svec!["fire_district", "12", "8", "8", "6"],
        svec!["fire_district", "9", "7", "7", "7"],
        svec!["fire_district", "11", "5", "5", "8"],
        svec!["fire_district", "<NADA Y MUCHO MAS>", "1", "1", "9"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_all_unique_with_stats_cache_alt_all_unique_text() {
    let wrk = Workdir::new("frequency_all_unique_with_stats_cache_alt_all_unique_text");
    let testdata = wrk.load_test_file("boston311-100.csv");

    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg(testdata.clone())
        .arg("--cardinality")
        .arg("--stats-jsonl");

    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("frequency");
    cmd.args(["--select", "1"])
        // "<ALL_UNIQUE>" in German
        .args(["--all-unique-text", "<ALLE EINZIGARTIG>"])
        .arg(testdata);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["case_enquiry_id", "<ALLE EINZIGARTIG>", "100", "100", "0"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_all_unique_stats_cache_default() {
    let wrk = Workdir::new("frequency_all_unique_stats_cache_default");
    let testdata = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("frequency");
    cmd.args(["--select", "1"]).arg(testdata);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["case_enquiry_id", "<ALL_UNIQUE>", "100", "100", "0"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_all_unique_stats_mode_none() {
    let wrk = Workdir::new("frequency_all_unique_stats_mode_none");
    let testdata = wrk.load_test_file("boston311-100.csv");

    // create stats cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg(testdata.clone())
        .arg("--cardinality")
        .arg("--stats-jsonl");

    wrk.assert_success(&mut stats_cmd);

    // run frequency with stats-mode none, ignoring the stats cache
    let mut cmd = wrk.command("frequency");
    cmd.env("QSV_STATSCACHE_MODE", "None")
        .args(["--select", "1"])
        .arg(testdata);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["case_enquiry_id", "101004113298", "1", "1", "1"],
        svec!["case_enquiry_id", "101004113313", "1", "1", "1"],
        svec!["case_enquiry_id", "101004113348", "1", "1", "1"],
        svec!["case_enquiry_id", "101004113363", "1", "1", "1"],
        svec!["case_enquiry_id", "101004113371", "1", "1", "1"],
        svec!["case_enquiry_id", "101004113385", "1", "1", "1"],
        svec!["case_enquiry_id", "101004113386", "1", "1", "1"],
        svec!["case_enquiry_id", "101004113391", "1", "1", "1"],
        svec!["case_enquiry_id", "101004113394", "1", "1", "1"],
        svec!["case_enquiry_id", "101004113403", "1", "1", "1"],
        svec!["case_enquiry_id", "Other (90)", "90", "90", "0"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_issue1962() {
    let wrk = Workdir::new("frequency_1962");
    let testdata = wrk.load_test_file("data1962.csv");
    let mut cmd = wrk.command("frequency");
    cmd.args(["--limit", "15"]).arg(testdata.clone());

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["year", "2024", "24", "8", "1"],
        svec!["year", "2023", "23", "7.66667", "2"],
        svec!["year", "2022", "22", "7.33333", "3"],
        svec!["year", "2021", "21", "7", "4"],
        svec!["year", "2020", "20", "6.66667", "5"],
        svec!["year", "2019", "19", "6.33333", "6"],
        svec!["year", "2018", "18", "6", "7"],
        svec!["year", "2017", "17", "5.66667", "8"],
        svec!["year", "2016", "16", "5.33333", "9"],
        svec!["year", "2015", "15", "5", "10"],
        svec!["year", "2014", "14", "4.66667", "11"],
        svec!["year", "2013", "13", "4.33333", "12"],
        svec!["year", "2012", "12", "4", "13"],
        svec!["year", "2011", "11", "3.66667", "14"],
        svec!["year", "2010", "10", "3.33333", "15"],
        svec!["year", "Other (9)", "45", "15", "0"],
    ];
    assert_eq!(got, expected);

    let mut cmd = wrk.command("frequency");
    cmd.args(["--limit", "5"]).arg(testdata);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["year", "2024", "24", "8", "1"],
        svec!["year", "2023", "23", "7.66667", "2"],
        svec!["year", "2022", "22", "7.33333", "3"],
        svec!["year", "2021", "21", "7", "4"],
        svec!["year", "2020", "20", "6.66667", "5"],
        svec!["year", "Other (19)", "190", "63.33333", "0"],
    ];
    assert_eq!(got, expected);
}

// This tests that a frequency table computed by `qsv` is always the same
// as the frequency table computed in memory.
#[test]
fn prop_frequency() {
    fn p(rows: CsvData) -> bool {
        param_prop_frequency("prop_frequency", rows, false)
    }
    // Run on really small values because we are incredibly careless
    // with allocation.
    qcheck_sized(p as fn(CsvData) -> bool, 5);
}

// This tests that running the frequency command on a CSV file with these two
// rows does not burst in flames:
//
//     \u{FEFF}
//     ""
//
// In this case, the `param_prop_frequency` just ignores this particular test.
// Namely, \u{FEFF} is the UTF-8 BOM, which is ignored by the underlying CSV
// reader.
#[test]
fn frequency_bom() {
    let rows = CsvData {
        data: vec![
            crate::CsvRecord(vec!["\u{FEFF}".to_string()]),
            crate::CsvRecord(vec![String::new()]),
        ],
    };
    assert!(param_prop_frequency("prop_frequency", rows, false))
}

// This tests that a frequency table computed by `qsv` (with an index) is
// always the same as the frequency table computed in memory.
#[test]
fn prop_frequency_indexed() {
    fn p(rows: CsvData) -> bool {
        param_prop_frequency("prop_frequency_indexed", rows, true)
    }
    // Run on really small values because we are incredibly careless
    // with allocation.
    qcheck_sized(p as fn(CsvData) -> bool, 5);
}

fn param_prop_frequency(name: &str, rows: CsvData, idx: bool) -> bool {
    // Use the shared preamble to skip problematic inputs
    let vecs = match prop_preamble(&rows) {
        Some(v) => v,
        None => return true,
    };

    // Skip if any value (header or data) contains Unicode whitespace (e.g. EN QUAD \u{2000},
    // PUNCTUATION SPACE \u{2008}, IDEOGRAPHIC SPACE \u{3000}, etc.).
    // `.trim()` strips all Unicode whitespace while `.trim_ascii()` only strips ASCII
    // whitespace. When they differ, the field contains Unicode-only whitespace chars.
    // The in-memory oracle uses `.trim()` which strips these, but qsv preserves them.
    for row in &vecs {
        for field in row {
            let trimmed = field.trim();
            let trimmed_ascii = field.trim_ascii();
            if trimmed != trimmed_ascii {
                return true;
            }
        }
    }

    let wrk = Workdir::new(name);
    if idx {
        wrk.create_indexed("in.csv", rows.clone());
    } else {
        wrk.create("in.csv", rows.clone());
    }

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["-j", "4"])
        .args(["--limit", "0"])
        .args(["--unq-limit", "0"]);

    let stdout = wrk.stdout::<String>(&mut cmd);

    // Skip if qsv collapsed any field to <ALL_UNIQUE> since the in-memory
    // helper doesn't replicate that logic.
    if stdout.contains("<ALL_UNIQUE>") {
        return true;
    }

    let got_ftables = ftables_from_csv_string(stdout);
    let expected_ftables = ftables_from_rows(rows);
    assert_eq_ftables(&got_ftables, &expected_ftables)
}

type FTables = HashMap<String, Frequencies<String>>;

#[derive(Deserialize)]
struct FRow {
    field: String,
    value: String,
    count: usize,
}

fn ftables_from_rows<T: Csv>(rows: T) -> FTables {
    let mut rows = rows.to_vecs();
    if rows.len() <= 1 {
        return HashMap::new();
    }

    let header = rows.remove(0);
    let mut ftables = HashMap::new();
    for field in &header {
        ftables.insert(field.clone(), Frequencies::new());
    }
    for row in rows {
        for (i, mut field) in row.into_iter().enumerate() {
            field = field.trim().to_owned();
            if field.is_empty() {
                field = "(NULL)".to_owned();
            }
            ftables.get_mut(&header[i]).unwrap().add(field);
        }
    }
    ftables
}

fn ftables_from_csv_string(data: String) -> FTables {
    let mut rdr = csv::Reader::from_reader(data.as_bytes());
    let mut ftables = HashMap::new();
    for frow in rdr.deserialize() {
        let frow: FRow = frow.unwrap();
        match ftables.entry(frow.field) {
            Entry::Vacant(v) => {
                let mut ftable = Frequencies::new();
                for _ in 0..frow.count {
                    ftable.add(frow.value.clone());
                }
                v.insert(ftable);
            },
            Entry::Occupied(mut v) => {
                for _ in 0..frow.count {
                    v.get_mut().add(frow.value.clone());
                }
            },
        }
    }
    ftables
}

fn freq_data<T>(ftable: &Frequencies<T>) -> Vec<(&T, u64)>
where
    T: ::std::hash::Hash + Ord + Clone,
{
    let (mut freqs, _) = ftable.most_frequent();
    freqs.sort_unstable();
    freqs
}

fn assert_eq_ftables(got: &FTables, expected: &FTables) -> bool {
    for (k, v) in got.iter() {
        assert_eq!(freq_data(v), freq_data(expected.get(k).unwrap()));
    }
    for (k, v) in expected.iter() {
        assert_eq!(freq_data(got.get(k).unwrap()), freq_data(v));
    }
    true
}

#[test]
fn frequency_vis_whitespace() {
    let wrk = Workdir::new("frequency_vis_whitespace");

    // Create test data with various types of whitespace
    let rows = vec![
        svec!["header"],
        svec!["value\t"],       // trailing tab
        svec!["\tvalue"],       // leading tab
        svec!["value\r"],       // trailing CR
        svec!["\rvalue"],       // leading CR
        svec!["value\n"],       // trailing LF
        svec!["\nvalue"],       // leading LF
        svec!["value "],        // trailing space
        svec![" value"],        // leading space
        svec!["      "],        // all spaces
        svec!["value\u{00A0}"], // trailing non-breaking space
        svec!["\u{00A0}value"], // leading non-breaking space
        svec!["value\u{2003}"], // trailing em space
        svec!["\u{2003}value"], // leading em space
        svec!["value\u{2007}"], // trailing figure space
        svec!["\u{2007}value"], // leading figure space
        svec!["value\u{200B}"], // trailing zero width space
        svec!["\u{200B}value"], // leading zero width space
        svec!["no_whitespace"],
    ];

    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.env("QSV_STATSCACHE_MODE", "none")
        .arg("in.csv")
        .args(["--limit", "0"])
        .arg("--vis-whitespace")
        .arg("--pct-nulls");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    // NULL is now at the end by default (--null-sorted flag changes this behavior)
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["header", "value", "8", "44.44444", "1"],
        svec!["header", "no_whitespace", "1", "5.55556", "2"],
        svec!["header", "value《⍽》", "1", "5.55556", "2"],
        svec!["header", "value《emsp》", "1", "5.55556", "2"],
        svec!["header", "value《figsp》", "1", "5.55556", "2"],
        svec!["header", "value《zwsp》", "1", "5.55556", "2"],
        svec!["header", "《⍽》value", "1", "5.55556", "2"],
        svec!["header", "《emsp》value", "1", "5.55556", "2"],
        svec!["header", "《figsp》value", "1", "5.55556", "2"],
        svec!["header", "《zwsp》value", "1", "5.55556", "2"],
        svec!["header", "(NULL)", "1", "5.55556", "2"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn frequency_vis_whitespace_no_trim() {
    let wrk = Workdir::new("frequency_vis_whitespace_no_trim");

    // Create test data with multiple occurrences of same whitespace patterns
    let rows = vec![
        svec!["header"],
        svec!["value\t"], // trailing tab
        svec!["value\t"], // trailing tab (duplicate)
        svec!["\tvalue"], // leading tab
        svec!["\tvalue"], // leading tab (duplicate)
        svec!["value "],  // trailing space
        svec!["value "],  // trailing space (duplicate)
        svec![" value"],  // leading space
        svec![" value"],  // leading space (duplicate)
        svec!["      "],  // all spaces
        svec!["      "],  // all spaces (duplicate)
        svec!["no_whitespace"],
    ];

    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .arg("--vis-whitespace")
        .arg("--no-trim");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["header", "《→》value", "2", "18.18182", "1"],
        svec![
            "header",
            "《_》《_》《_》《_》《_》《_》",
            "2",
            "18.18182",
            "1"
        ],
        svec!["header", " value", "2", "18.18182", "1"],
        svec!["header", "value《→》", "2", "18.18182", "1"],
        svec!["header", "value ", "2", "18.18182", "1"],
        svec!["header", "no_whitespace", "1", "9.09091", "2"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn frequency_vis_whitespace_ignore_case() {
    let wrk = Workdir::new("frequency_vis_whitespace_ignore_case");

    // Create test data with whitespace and mixed case
    let rows = vec![
        svec!["header"],
        svec!["Value\t"],       // trailing tab
        svec!["\tVALUE"],       // leading tab
        svec!["value "],        // trailing space
        svec!["value\u{000B}"], // vertical tab
        svec!["value\u{000C}"], // form feed
        svec!["value\u{0085}"], // next line
        svec!["value\u{200E}"], // left-to-right mark
        svec!["value\u{200F}"], // right-to-left mark
        svec!["value\u{2028}"], // line separator
        svec!["value\u{2029}"], // paragraph separator
        svec!["value\u{00A0}"], // non-breaking space
        svec!["value\u{2003}"], // em space
        svec!["value\u{2007}"], // figure space
        svec!["value\u{200B}"], // zero width space
        svec![" VALUE"],        // leading space
        svec!["no_whitespace"],
        svec!["      "], // all spaces
    ];

    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.env("QSV_STATSCACHE_MODE", "none")
        .arg("in.csv")
        .args(["--limit", "0"])
        .arg("--vis-whitespace")
        .arg("--ignore-case")
        .arg("--pct-nulls");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // NULL is now at the end by default (--null-sorted flag changes this behavior)
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["header", "value", "12", "70.58824", "1"],
        svec!["header", "no_whitespace", "1", "5.88235", "2"],
        svec!["header", "value《zwsp》", "1", "5.88235", "2"],
        svec!["header", "value《␎》", "1", "5.88235", "2"],
        svec!["header", "value《␏》", "1", "5.88235", "2"],
        svec!["header", "(NULL)", "1", "5.88235", "2"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn frequency_json() {
    let (wrk, mut cmd) = setup("frequency_json");
    cmd.args(["--limit", "0"])
        .args(["--select", "h2"])
        .arg("--json");
    let got: String = wrk.stdout(&mut cmd);
    let v: Value = serde_json::from_str(&got).unwrap();
    assert!(v["input"].as_str().unwrap().ends_with("in.csv"));
    assert_eq!(v["rowcount"], 7);
    assert_eq!(v["fieldcount"], 1);
    let fields = v["fields"].as_array().unwrap();
    assert_eq!(fields.len(), 1);
    let field = &fields[0];
    assert_eq!(field["field"], "h2");
    assert_eq!(field["cardinality"], 4);
    let freqs = field["frequencies"].as_array().unwrap();
    let expected = [
        ("z", 3, 42.85714, 1.0),
        ("y", 2, 28.57143, 2.0),
        ("Y", 1, 14.28571, 3.0),
        ("x", 1, 14.28571, 3.0),
    ];
    for (i, (val, count, pct, rank)) in expected.iter().enumerate() {
        assert_eq!(freqs[i]["value"], *val);
        assert_eq!(freqs[i]["count"], *count);
        assert!((freqs[i]["percentage"].as_f64().unwrap() - *pct).abs() < 1e-5);
        assert_eq!(freqs[i]["rank"], *rank);
    }
}

#[test]
fn frequency_json_duplicate_headers() {
    // Regression: JSON per-field stats were looked up by header NAME, so two columns
    // named "id" both got the SAME stats record. They must each report their own.
    let wrk = Workdir::new("frequency_json_duplicate_headers");
    let rows = vec![
        svec!["id", "id"],
        svec!["10", "red"],
        svec!["20", "red"],
        svec!["30", "blue"],
        svec!["40", "red"],
    ];
    wrk.create("in.csv", rows);

    // stats cache is required for the per-field stats (type, cardinality, ...)
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv").arg("--json");
    let got: String = wrk.stdout(&mut cmd);
    let v: Value = serde_json::from_str(&got).unwrap();

    let fields = v["fields"].as_array().unwrap();
    assert_eq!(fields.len(), 2);

    // col 1: numeric, all-unique — its OWN type/cardinality
    assert_eq!(fields[0]["field"], "id");
    assert_eq!(fields[0]["type"], "Integer");
    assert_eq!(fields[0]["cardinality"], 4);

    // col 2: String red/blue — must NOT inherit col 1's record
    assert_eq!(fields[1]["field"], "id");
    assert_eq!(fields[1]["type"], "String");
    assert_eq!(fields[1]["cardinality"], 2);
}

#[test]
fn frequency_json_no_headers() {
    let (wrk, mut cmd) = setup("frequency_json_no_headers");
    cmd.args(["--limit", "0"])
        .args(["--select", "1"])
        .arg("--no-headers")
        .arg("--json")
        .arg("--pct-nulls");
    let got: String = wrk.stdout(&mut cmd);
    let v: Value = serde_json::from_str(&got).unwrap();
    assert!(v["input"].as_str().unwrap().ends_with("in.csv"));
    assert_eq!(v["rowcount"], 8);
    assert_eq!(v["fieldcount"], 1);
    let fields = v["fields"].as_array().unwrap();
    assert_eq!(fields.len(), 1);
    let field = &fields[0];
    assert_eq!(field["field"], "1");
    assert_eq!(field["cardinality"], 5);
    let freqs = field["frequencies"].as_array().unwrap();
    // NULL entries are now at the end by default (--null-sorted flag changes this behavior)
    let expected = [
        ("a", 4, 50.0, 1.0),
        ("b", 1, 12.5, 2.0),
        ("h1", 1, 12.5, 2.0),
        ("(NULL)", 1, 12.5, 2.0),
        ("(NULL)", 1, 12.5, 2.0),
    ];
    for (i, (val, count, pct, rank)) in expected.iter().enumerate() {
        assert_eq!(freqs[i]["value"], *val);
        assert_eq!(freqs[i]["count"], *count);
        assert!((freqs[i]["percentage"].as_f64().unwrap() - *pct).abs() < 1e-5);
        assert_eq!(freqs[i]["rank"], *rank);
    }
}

#[test]
fn frequency_json_ignore_case() {
    let (wrk, mut cmd) = setup("frequency_json_ignore_case");
    cmd.arg("--ignore-case")
        .args(["--limit", "0"])
        .args(["--select", "h2"])
        .arg("--json");
    let got: String = wrk.stdout(&mut cmd);
    let v: Value = serde_json::from_str(&got).unwrap();
    assert!(v["input"].as_str().unwrap().ends_with("in.csv"));
    assert_eq!(v["rowcount"], 7);
    assert_eq!(v["fieldcount"], 1);
    let fields = v["fields"].as_array().unwrap();
    assert_eq!(fields.len(), 1);
    let field = &fields[0];
    assert_eq!(field["field"], "h2");
    assert_eq!(field["cardinality"], 3);
    let freqs = field["frequencies"].as_array().unwrap();
    let expected = [("y", 3, 42.85714), ("z", 3, 42.85714), ("x", 1, 14.28571)];
    for (i, (val, count, pct)) in expected.iter().enumerate() {
        assert_eq!(freqs[i]["value"], *val);
        assert_eq!(freqs[i]["count"], *count);
        assert!((freqs[i]["percentage"].as_f64().unwrap() - *pct).abs() < 1e-5);
    }
}

#[test]
fn frequency_json_limit() {
    let (wrk, mut cmd) = setup("frequency_json_limit");
    cmd.args(["--limit", "1"]).arg("--json").arg("--pct-nulls");
    let got: String = wrk.stdout(&mut cmd);
    let v: Value = serde_json::from_str(&got).unwrap();
    assert!(v["input"].as_str().unwrap().ends_with("in.csv"));
    assert_eq!(v["rowcount"], 7);
    assert_eq!(v["fieldcount"], 2);
    let fields = v["fields"].as_array().unwrap();
    assert_eq!(fields.len(), 2);
    let (f1, f2) = (&fields[0], &fields[1]);
    // Accept either order for fields
    let (h1, h2) = if f1["field"] == "h1" {
        (f1, f2)
    } else {
        (f2, f1)
    };
    assert_eq!(h1["cardinality"], 4);
    assert_eq!(h2["cardinality"], 4);
    let freqs_h1 = h1["frequencies"].as_array().unwrap();
    let expected_h1 = [("a", 4, 57.14286), ("Other (3)", 3, 42.85714)];
    for (i, (val, count, pct)) in expected_h1.iter().enumerate() {
        assert_eq!(freqs_h1[i]["value"], *val);
        assert_eq!(freqs_h1[i]["count"], *count);
        assert!((freqs_h1[i]["percentage"].as_f64().unwrap() - *pct).abs() < 1e-5);
    }
    let freqs_h2 = h2["frequencies"].as_array().unwrap();
    let expected_h2 = [("z", 3, 42.85714), ("Other (3)", 4, 57.14286)];
    for (i, (val, count, pct)) in expected_h2.iter().enumerate() {
        assert_eq!(freqs_h2[i]["value"], *val);
        assert_eq!(freqs_h2[i]["count"], *count);
        assert!((freqs_h2[i]["percentage"].as_f64().unwrap() - *pct).abs() < 1e-5);
    }
}

#[test]
fn frequency_json_all_unique() {
    let wrk = Workdir::new("frequency_json_all_unique");
    let testdata = wrk.load_test_file("boston311-100.csv");
    let mut cmd = wrk.command("frequency");
    cmd.args(["--select", "1"])
        .arg(testdata.clone())
        .arg("--json");
    let got: String = wrk.stdout_on_success(&mut cmd);
    let v: Value = serde_json::from_str(&got).unwrap();
    // Accept either full path or just filename for input
    let input = v["input"].as_str().unwrap();
    assert!(input.ends_with("boston311-100.csv"));
    assert_eq!(v["rowcount"], 100);
    assert_eq!(v["fieldcount"], 1);
    let fields = v["fields"].as_array().unwrap();
    assert_eq!(fields.len(), 1);
    let field = &fields[0];
    assert_eq!(field["field"], "case_enquiry_id");
    assert_eq!(field["cardinality"], 100);
    let freqs = field["frequencies"].as_array().unwrap();
    assert_eq!(freqs.len(), 1);
    assert_eq!(freqs[0]["value"], "<ALL_UNIQUE>");
    assert_eq!(freqs[0]["count"], 100);
    assert!((freqs[0]["percentage"].as_f64().unwrap() - 100.0).abs() < 1e-5);
}

#[test]
fn frequency_json_vis_whitespace() {
    let wrk = Workdir::new("frequency_json_vis_whitespace");
    let rows = vec![
        svec!["header"],
        svec!["value\t"],
        svec!["\tvalue"],
        svec!["value "],
        svec![" value"],
        svec!["      "],
        svec!["no_whitespace"],
    ];
    wrk.create("in.csv", rows);
    let mut cmd = wrk.command("frequency");
    cmd.env("QSV_STATSCACHE_MODE", "none")
        .arg("in.csv")
        .args(["--limit", "0"])
        .arg("--vis-whitespace")
        .arg("--json")
        .arg("--pct-nulls");
    let got: String = wrk.stdout_on_success(&mut cmd);
    let v: Value = serde_json::from_str(&got).unwrap();
    assert!(v["input"].as_str().unwrap().ends_with("in.csv"));
    assert_eq!(v["rowcount"], 6);
    assert_eq!(v["fieldcount"], 1);
    let fields = v["fields"].as_array().unwrap();
    assert_eq!(fields.len(), 1);
    let field = &fields[0];
    assert_eq!(field["field"], "header");
    assert_eq!(field["cardinality"], 3);
    let freqs = field["frequencies"].as_array().unwrap();
    // NULL is now at the end by default (--null-sorted flag changes this behavior)
    let expected = [
        ("value", 4, 66.66667),
        ("no_whitespace", 1, 16.66667),
        ("(NULL)", 1, 16.66667),
    ];
    for (i, (val, count, pct)) in expected.iter().enumerate() {
        assert_eq!(freqs[i]["value"], *val);
        assert_eq!(freqs[i]["count"], *count);
        assert!((freqs[i]["percentage"].as_f64().unwrap() - *pct).abs() < 1e-5);
    }
}

#[test]
fn frequency_toon() {
    let (wrk, mut cmd) = setup("frequency_toon");
    cmd.args(["--limit", "0"])
        .args(["--select", "h2"])
        .arg("--toon");
    let got: String = wrk.stdout(&mut cmd);
    let expected = r#"input: in.csv
description: Generated with `qsv frequency in.csv --limit 0 --select h2 --toon`
rowcount: 7
fieldcount: 1
fields[1]:
  - field: h2
    type: String
    cardinality: 4
    nullcount: 0
    sparsity: 0
    uniqueness_ratio: 0.5714
    stats[10]{name,value}:
      min,Y
      max,z
      sort_order,Unsorted
      min_length,1
      max_length,1
      sum_length,7
      avg_length,1
      stddev_length,0
      variance_length,0
      cv_length,0
    frequencies[4]{value,count,percentage,rank}:
      z,3,42.85714,1
      y,2,28.57143,2
      Y,1,14.28571,3
      x,1,14.28571,3
rank_strategy: dense"#
        .to_string();
    assert_eq!(got, expected);
}

#[test]
fn frequency_toon_no_headers() {
    let (wrk, mut cmd) = setup("frequency_toon_no_headers");
    cmd.args(["--limit", "0"])
        .args(["--select", "1"])
        .arg("--no-headers")
        .arg("--toon")
        .arg("--pct-nulls");
    let got: String = wrk.stdout(&mut cmd);
    // NULL entries are now at the end by default (--null-sorted flag changes this behavior)
    let expected = r#"input: in.csv
description: Generated with `qsv frequency in.csv --limit 0 --select 1 --no-headers --toon --pct-nulls`
rowcount: 8
fieldcount: 1
fields[1]:
  - field: "1"
    type: String
    cardinality: 5
    nullcount: 1
    sparsity: 0.125
    uniqueness_ratio: 0.625
    stats[10]{name,value}:
      min,(NULL)
      max,h1
      sort_order,Unsorted
      min_length,0
      max_length,6
      sum_length,13
      avg_length,1.625
      stddev_length,1.7275
      variance_length,2.9844
      cv_length,1.0631
    frequencies[5]{value,count,percentage,rank}:
      a,4,50,1
      b,1,12.5,2
      h1,1,12.5,2
      (NULL),1,12.5,2
      (NULL),1,12.5,2
rank_strategy: dense"#
        .to_string();
    assert_eq!(got, expected);
}

#[test]
fn frequency_toon_ignore_case() {
    let (wrk, mut cmd) = setup("frequency_toon_ignore_case");
    cmd.arg("--ignore-case")
        .args(["--limit", "0"])
        .args(["--select", "h2"])
        .arg("--toon");
    let got: String = wrk.stdout(&mut cmd);
    let expected = r#"input: in.csv
description: Generated with `qsv frequency in.csv --ignore-case --limit 0 --select h2 --toon`
rowcount: 7
fieldcount: 1
fields[1]:
  - field: h2
    type: String
    cardinality: 3
    nullcount: 0
    sparsity: 0
    uniqueness_ratio: 0.4286
    stats[10]{name,value}:
      min,Y
      max,z
      sort_order,Unsorted
      min_length,1
      max_length,1
      sum_length,7
      avg_length,1
      stddev_length,0
      variance_length,0
      cv_length,0
    frequencies[3]{value,count,percentage,rank}:
      y,3,42.85714,1
      z,3,42.85714,1
      x,1,14.28571,2
rank_strategy: dense"#
        .to_string();
    assert_eq!(got, expected);
}

#[test]
fn frequency_toon_limit() {
    let (wrk, mut cmd) = setup("frequency_toon_limit");
    cmd.args(["--limit", "1"]).arg("--toon").arg("--pct-nulls");
    let got: String = wrk.stdout(&mut cmd);
    let expected = r#"input: in.csv
description: Generated with `qsv frequency in.csv --limit 1 --toon --pct-nulls`
rowcount: 7
fieldcount: 2
fields[2]:
  - field: h1
    type: String
    cardinality: 4
    nullcount: 1
    sparsity: 0.1429
    uniqueness_ratio: 0.5714
    stats[10]{name,value}:
      min,(NULL)
      max,b
      sort_order,Unsorted
      min_length,0
      max_length,6
      sum_length,11
      avg_length,1.5714
      stddev_length,1.8406
      variance_length,3.3878
      cv_length,1.1713
    frequencies[2]{value,count,percentage,rank}:
      a,4,57.14286,1
      Other (3),3,42.85714,0
  - field: h2
    type: String
    cardinality: 4
    nullcount: 0
    sparsity: 0
    uniqueness_ratio: 0.5714
    stats[10]{name,value}:
      min,Y
      max,z
      sort_order,Unsorted
      min_length,1
      max_length,1
      sum_length,7
      avg_length,1
      stddev_length,0
      variance_length,0
      cv_length,0
    frequencies[2]{value,count,percentage,rank}:
      z,3,42.85714,1
      Other (3),4,57.14286,0
rank_strategy: dense"#
        .to_string();
    assert_eq!(got, expected);
}

#[test]
fn frequency_toon_all_unique() {
    let wrk = Workdir::new("frequency_toon_all_unique");
    let testdata = wrk.load_test_file("boston311-100.csv");
    let mut cmd = wrk.command("frequency");
    cmd.args(["--select", "1"])
        .arg(testdata.clone())
        .arg("--toon");
    let got: String = wrk.stdout_on_success(&mut cmd);
    let expected = r#"rowcount: 100
fieldcount: 1
fields[1]:
  - field: case_enquiry_id
    type: Integer
    cardinality: 100
    nullcount: 0
    sparsity: 0
    uniqueness_ratio: 1
    stats[10]{name,value}:
      sum,10100411645180
      min,101004113298
      max,101004155594
      range,42296
      sort_order,Unsorted
      mean,101004116451.8
      sem,790.552
      stddev,7905.5202
      variance,62497248.9352
      cv,0
    frequencies[1]{value,count,percentage,rank}:
      <ALL_UNIQUE>,100,100,0
rank_strategy: dense"#;
    assert!(got.ends_with(expected));
}

#[test]
fn frequency_toon_vis_whitespace() {
    let wrk = Workdir::new("frequency_toon_vis_whitespace");
    let rows = vec![
        svec!["header"],
        svec!["value\t"],
        svec!["\tvalue"],
        svec!["value "],
        svec![" value"],
        svec!["      "],
        svec!["no_whitespace"],
    ];
    wrk.create("in.csv", rows);
    let mut cmd = wrk.command("frequency");
    cmd.env("QSV_STATSCACHE_MODE", "none")
        .arg("in.csv")
        .args(["--limit", "0"])
        .arg("--vis-whitespace")
        .arg("--toon")
        .arg("--pct-nulls");
    let got: String = wrk.stdout_on_success(&mut cmd);
    let v: Value = toon_format::decode(
        &got,
        &toon_format::DecodeOptions {
            strict: false,
            ..Default::default()
        },
    )
    .unwrap_or_else(|e| {
        panic!(
            "Failed to decode TOON output: {e}. Output: {}",
            &got[..got.len().min(500)]
        )
    });
    assert!(v["input"].as_str().unwrap().ends_with("in.csv"));
    assert_eq!(v["rowcount"], 6);
    assert_eq!(v["fieldcount"], 1);
    let fields = v["fields"].as_array().expect("fields should be an array");
    assert_eq!(fields.len(), 1);
    let field = &fields[0];
    assert_eq!(field["field"], "header");
    assert_eq!(field["cardinality"], 3);
    let freqs = field["frequencies"].as_array().unwrap_or_else(|| {
        panic!(
            "frequencies should be an array. Field keys: {:?}",
            field.as_object().map(|o| o.keys().collect::<Vec<_>>())
        )
    });
    // NULL is now at the end by default (--null-sorted flag changes this behavior)
    let expected = [
        ("value", 4, 66.66667),
        ("no_whitespace", 1, 16.66667),
        ("(NULL)", 1, 16.66667),
    ];
    for (i, (val, count, pct)) in expected.iter().enumerate() {
        assert_eq!(freqs[i]["value"], *val);
        assert_eq!(freqs[i]["count"], *count);
        assert!((freqs[i]["percentage"].as_f64().unwrap() - *pct).abs() < 1e-5);
    }
}

// Test ranking strategies
fn setup_rank_test_sorted(name: &str) -> (Workdir, process::Command) {
    // Create data with specific counts to test ranking:
    // Value "a" appears 5 times (rank 1)
    // Values "b" and "c" appear 3 times each (tied for rank 2/3)
    // Values "d" and "e" appear 2 times each (tied for rank 4/5)
    // Value "f" appears 1 time (rank 6)
    let rows = vec![
        svec!["value"],
        svec!["a"],
        svec!["a"],
        svec!["a"],
        svec!["a"],
        svec!["a"],
        svec!["b"],
        svec!["b"],
        svec!["b"],
        svec!["c"],
        svec!["c"],
        svec!["c"],
        svec!["d"],
        svec!["d"],
        svec!["e"],
        svec!["e"],
        svec!["f"],
    ];

    let wrk = Workdir::new(name);
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv").args(["--limit", "0"]);

    (wrk, cmd)
}

fn setup_rank_test_unsorted(name: &str) -> (Workdir, process::Command) {
    // same as setup_rank_test_sorted but the values are unsorted
    // this is to test that the tied values are sorted alphabetically
    let rows = vec![
        svec!["value"],
        svec!["c"],
        svec!["d"],
        svec!["a"],
        svec!["a"],
        svec!["b"],
        svec!["a"],
        svec!["e"],
        svec!["a"],
        svec!["b"],
        svec!["c"],
        svec!["c"],
        svec!["b"],
        svec!["e"],
        svec!["d"],
        svec!["f"],
        svec!["a"],
    ];
    let wrk = Workdir::new(name);
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv").args(["--limit", "0"]);

    (wrk, cmd)
}

fn setup_rank_test_simple(name: &str) -> (Workdir, process::Command) {
    let rows = vec![
        svec!["value"],
        svec!["a"],
        svec!["a"],
        svec!["a"],
        svec!["b"],
        svec!["b"],
        svec!["c"],
        svec!["c"],
        svec!["d"],
    ];
    let wrk = Workdir::new(name);
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv").args(["--limit", "0"]);

    (wrk, cmd)
}

#[test]
fn frequency_rank_ties_min() {
    let (wrk, mut cmd) = setup_rank_test_sorted("frequency_rank_ties_min");
    cmd.args(["--rank-strategy", "min"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["value", "a", "5", "31.25", "1"],
        svec!["value", "b", "3", "18.75", "2"],
        svec!["value", "c", "3", "18.75", "2"],
        svec!["value", "d", "2", "12.5", "4"],
        svec!["value", "e", "2", "12.5", "4"],
        svec!["value", "f", "1", "6.25", "6"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_rank_ties_min_simple() {
    let (wrk, mut cmd) = setup_rank_test_simple("frequency_rank_ties_min_simple");
    cmd.args(["--rank-strategy", "min"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    // min rank should be 1,2,2,4
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["value", "a", "3", "37.5", "1"],
        svec!["value", "b", "2", "25", "2"],
        svec!["value", "c", "2", "25", "2"],
        svec!["value", "d", "1", "12.5", "4"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_rank_ties_max() {
    let (wrk, mut cmd) = setup_rank_test_sorted("frequency_rank_ties_max");
    cmd.args(["-r", "max"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["value", "a", "5", "31.25", "1"],
        svec!["value", "b", "3", "18.75", "3"],
        svec!["value", "c", "3", "18.75", "3"],
        svec!["value", "d", "2", "12.5", "5"],
        svec!["value", "e", "2", "12.5", "5"],
        svec!["value", "f", "1", "6.25", "6"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_rank_ties_max_simple() {
    let (wrk, mut cmd) = setup_rank_test_simple("frequency_rank_ties_max_simple");
    cmd.args(["-r", "max"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    // max rank should be 1,3,3,4
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["value", "a", "3", "37.5", "1"],
        svec!["value", "b", "2", "25", "3"],
        svec!["value", "c", "2", "25", "3"],
        svec!["value", "d", "1", "12.5", "4"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_rank_ties_dense() {
    let (wrk, mut cmd) = setup_rank_test_sorted("frequency_rank_ties_dense");
    cmd.args(["--rank-strategy", "dense"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["value", "a", "5", "31.25", "1"],
        svec!["value", "b", "3", "18.75", "2"],
        svec!["value", "c", "3", "18.75", "2"],
        svec!["value", "d", "2", "12.5", "3"],
        svec!["value", "e", "2", "12.5", "3"],
        svec!["value", "f", "1", "6.25", "4"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_rank_ties_dense_complex() {
    let (wrk, mut cmd) = setup_rank_test_unsorted("frequency_rank_ties_dense_complex");
    cmd.args(["--rank-strategy", "dense"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["value", "a", "5", "31.25", "1"],
        svec!["value", "b", "3", "18.75", "2"],
        svec!["value", "c", "3", "18.75", "2"],
        svec!["value", "d", "2", "12.5", "3"],
        svec!["value", "e", "2", "12.5", "3"],
        svec!["value", "f", "1", "6.25", "4"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_rank_ties_dense_simple() {
    let (wrk, mut cmd) = setup_rank_test_simple("frequency_rank_ties_dense_simple");
    cmd.args(["--rank-strategy", "dense"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    // dense rank should be 1,2,2,3
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["value", "a", "3", "37.5", "1"],
        svec!["value", "b", "2", "25", "2"],
        svec!["value", "c", "2", "25", "2"],
        svec!["value", "d", "1", "12.5", "3"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_rank_ties_ordinal() {
    let (wrk, mut cmd) = setup_rank_test_sorted("frequency_rank_ties_ordinal");
    cmd.args(["--rank-strategy", "ordinal"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["value", "a", "5", "31.25", "1"],
        svec!["value", "b", "3", "18.75", "2"],
        svec!["value", "c", "3", "18.75", "3"],
        svec!["value", "d", "2", "12.5", "4"],
        svec!["value", "e", "2", "12.5", "5"],
        svec!["value", "f", "1", "6.25", "6"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_rank_ties_ordinal_complex() {
    let (wrk, mut cmd) = setup_rank_test_unsorted("frequency_rank_ties_ordinal_complex");
    cmd.args(["--rank-strategy", "ordinal"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["value", "a", "5", "31.25", "1"],
        svec!["value", "b", "3", "18.75", "2"],
        svec!["value", "c", "3", "18.75", "3"],
        svec!["value", "d", "2", "12.5", "4"],
        svec!["value", "e", "2", "12.5", "5"],
        svec!["value", "f", "1", "6.25", "6"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_rank_ties_ordinal_simple() {
    let (wrk, mut cmd) = setup_rank_test_simple("frequency_rank_ties_ordinal_simple");
    cmd.args(["--rank-strategy", "ordinal"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["value", "a", "3", "37.5", "1"],
        svec!["value", "b", "2", "25", "2"],
        svec!["value", "c", "2", "25", "3"],
        svec!["value", "d", "1", "12.5", "4"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_rank_ties_average() {
    let (wrk, mut cmd) = setup_rank_test_sorted("frequency_rank_ties_average");
    cmd.args(["--rank-strategy", "average"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["value", "a", "5", "31.25", "1"],
        svec!["value", "b", "3", "18.75", "2.5"],
        svec!["value", "c", "3", "18.75", "2.5"],
        svec!["value", "d", "2", "12.5", "4.5"],
        svec!["value", "e", "2", "12.5", "4.5"],
        svec!["value", "f", "1", "6.25", "6"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_rank_ties_average_complex() {
    let (wrk, mut cmd) = setup_rank_test_unsorted("frequency_rank_ties_average_complex");
    cmd.args(["--rank-strategy", "average"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["value", "a", "5", "31.25", "1"],
        svec!["value", "b", "3", "18.75", "2.5"],
        svec!["value", "c", "3", "18.75", "2.5"],
        svec!["value", "d", "2", "12.5", "4.5"],
        svec!["value", "e", "2", "12.5", "4.5"],
        svec!["value", "f", "1", "6.25", "6"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_rank_ties_average_simple() {
    let (wrk, mut cmd) = setup_rank_test_simple("frequency_rank_ties_average_simple");
    cmd.args(["--rank-strategy", "average"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    // average rank should be 1,2.5,2.5,4
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["value", "a", "3", "37.5", "1"],
        svec!["value", "b", "2", "25", "2.5"],
        svec!["value", "c", "2", "25", "2.5"],
        svec!["value", "d", "1", "12.5", "4"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_rank_ties_with_asc() {
    let (wrk, mut cmd) = setup_rank_test_sorted("frequency_rank_ties_with_asc");
    cmd.args(["--rank-strategy", "average"]).arg("--asc");

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["value", "a", "5", "31.25", "6"],
        svec!["value", "b", "3", "18.75", "4.5"],
        svec!["value", "c", "3", "18.75", "4.5"],
        svec!["value", "d", "2", "12.5", "2.5"],
        svec!["value", "e", "2", "12.5", "2.5"],
        svec!["value", "f", "1", "6.25", "1"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_rank_ties_json() {
    let (wrk, mut cmd) = setup_rank_test_sorted("frequency_rank_ties_json");
    cmd.args(["--rank-strategy", "average"]).arg("--json");

    let got: String = wrk.stdout_on_success(&mut cmd);
    let v: Value = serde_json::from_str(&got).unwrap();
    assert!(v["input"].as_str().unwrap().ends_with("in.csv"));
    assert_eq!(v["rowcount"], 16);
    assert_eq!(v["fieldcount"], 1);
    assert_eq!(v["rank_strategy"], "average");
    let fields = v["fields"].as_array().unwrap();
    assert_eq!(fields.len(), 1);
    let field = &fields[0];
    assert_eq!(field["field"], "value");
    let freqs = field["frequencies"].as_array().unwrap();

    // Check fractional ranks in JSON
    assert_eq!(freqs[0]["value"], "a");
    assert_eq!(freqs[0]["rank"], 1.0);
    assert_eq!(freqs[1]["value"], "b");
    assert_eq!(freqs[1]["rank"], 2.5);
    assert_eq!(freqs[2]["value"], "c");
    assert_eq!(freqs[2]["rank"], 2.5);
    assert_eq!(freqs[3]["value"], "d");
    assert_eq!(freqs[3]["rank"], 4.5);
    assert_eq!(freqs[4]["value"], "e");
    assert_eq!(freqs[4]["rank"], 4.5);
    assert_eq!(freqs[5]["value"], "f");
    assert_eq!(freqs[5]["rank"], 6.0);
}

#[test]
fn frequency_rank_ties_invalid_strategy() {
    let (wrk, mut cmd) = setup_rank_test_sorted("frequency_rank_ties_invalid_strategy");
    cmd.args(["--rank-strategy", "invalid"]);

    let output = wrk.output_stderr(&mut cmd);
    assert!(output.contains("Could not match"));
    assert!(output.contains("allowed variants"));
}

// Weighted frequency tests
#[test]
fn frequency_weight_basic() {
    let wrk = Workdir::new("frequency_weight_basic");
    let rows = vec![
        svec!["value", "weight"],
        svec!["a", "2.0"],
        svec!["a", "3.0"],
        svec!["b", "1.0"],
        svec!["b", "1.0"],
        svec!["c", "5.0"],
    ];
    wrk.create("in.csv", rows);
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--select", "value"])
        .args(["--weight", "weight"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    // Sort by value for consistent comparison
    got.sort_by(|a, b| {
        if a.len() < 2 || b.len() < 2 {
            std::cmp::Ordering::Equal
        } else {
            a[1].cmp(&b[1])
        }
    });
    let mut expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["value", "a", "5", "41.66667", "1"],
        svec!["value", "b", "2", "16.66667", "2"],
        svec!["value", "c", "5", "41.66667", "1"],
    ];
    expected.sort_by(|a, b| {
        if a.len() < 2 || b.len() < 2 {
            std::cmp::Ordering::Equal
        } else {
            a[1].cmp(&b[1])
        }
    });
    assert_eq!(got, expected);
}

#[test]
fn frequency_weight_excludes_weight_column() {
    let wrk = Workdir::new("frequency_weight_excludes_weight_column");
    let rows = vec![
        svec!["value", "weight"],
        svec!["a", "2.0"],
        svec!["a", "3.0"],
        svec!["b", "1.0"],
    ];
    wrk.create("in.csv", rows);
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--select", "value,weight"])
        .args(["--weight", "weight"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    // Should only have "value" column, not "weight" column
    let value_rows: Vec<_> = got
        .iter()
        .filter(|r| !r.is_empty() && r[0] == "value")
        .collect();
    assert_eq!(value_rows.len(), 2); // 2 value rows (a and b), header is filtered out
    // Should not have any "weight" column frequencies
    let weight_rows: Vec<_> = got
        .iter()
        .filter(|r| !r.is_empty() && r[0] == "weight")
        .collect();
    assert_eq!(weight_rows.len(), 0);
}

#[test]
fn frequency_weight_missing_weights_default_to_one() {
    let wrk = Workdir::new("frequency_weight_missing_weights_default_to_one");
    let rows = vec![
        svec!["value", "weight"],
        svec!["a", "2.0"],
        svec!["a", ""],        // missing weight
        svec!["b", "invalid"], // non-numeric weight
        svec!["b", "3.0"],
    ];
    wrk.create("in.csv", rows);
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--select", "value"])
        .args(["--weight", "weight"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // Sort by value for consistent comparison
    got.sort_by(|a, b| {
        if a.len() < 2 || b.len() < 2 {
            std::cmp::Ordering::Equal
        } else {
            a[1].cmp(&b[1])
        }
    });
    // "a" should have weight 2.0 + 1.0 (default) = 3.0
    // "b" should have weight 1.0 (default) + 3.0 = 4.0
    let mut expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["value", "a", "3", "42.85714", "2"],
        svec!["value", "b", "4", "57.14286", "1"],
    ];
    expected.sort_by(|a, b| {
        if a.len() < 2 || b.len() < 2 {
            std::cmp::Ordering::Equal
        } else {
            a[1].cmp(&b[1])
        }
    });
    assert_eq!(got, expected);
}

#[test]
fn frequency_weight_zero_and_negative_ignored() {
    let wrk = Workdir::new("frequency_weight_zero_and_negative_ignored");
    let rows = vec![
        svec!["value", "weight"],
        svec!["a", "2.0"],
        svec!["a", "0.0"],  // zero weight - should be ignored
        svec!["b", "-1.0"], // negative weight - should be ignored
        svec!["b", "3.0"],
        svec!["c", "1.0"],
    ];
    wrk.create("in.csv", rows);
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--select", "value"])
        .args(["--weight", "weight"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // Sort by value for consistent comparison
    got.sort_by(|a, b| {
        if a.len() < 2 || b.len() < 2 {
            std::cmp::Ordering::Equal
        } else {
            a[1].cmp(&b[1])
        }
    });
    // "a" should have weight 2.0 (0.0 ignored)
    // "b" should have weight 3.0 (-1.0 ignored)
    // "c" should have weight 1.0
    let mut expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["value", "a", "2", "33.33333", "2"],
        svec!["value", "b", "3", "50", "1"],
        svec!["value", "c", "1", "16.66667", "3"],
    ];
    expected.sort_by(|a, b| {
        if a.len() < 2 || b.len() < 2 {
            std::cmp::Ordering::Equal
        } else {
            a[1].cmp(&b[1])
        }
    });
    assert_eq!(got, expected);
}

#[test]
fn frequency_weight_with_limit() {
    let wrk = Workdir::new("frequency_weight_with_limit");
    // Use duplicate values so it's not all-unique and can test limit behavior
    let rows = vec![
        svec!["value", "weight"],
        svec!["a", "10.0"],
        svec!["a", "2.0"], // duplicate to make it not all-unique
        svec!["b", "5.0"],
        svec!["c", "3.0"],
        svec!["d", "2.0"],
    ];
    wrk.create("in.csv", rows);
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "2"])
        .args(["--select", "value"])
        .args(["--weight", "weight"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // For weighted frequencies, show individual frequencies sorted by weight (descending by
    // default), limited to top 2. Sort by value for consistent comparison.
    got.sort_by(|a, b| {
        if a.len() < 2 || b.len() < 2 {
            std::cmp::Ordering::Equal
        } else {
            a[1].cmp(&b[1])
        }
    });
    // "a" has weight 10.0 + 2.0 = 12.0, "b" has 5.0, "c" has 3.0, "d" has 2.0
    // Top 2: "a" (12.0) and "b" (5.0), rest go to "Other"
    let mut expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["value", "a", "12", "54.54545", "1"],
        svec!["value", "b", "5", "22.72727", "2"],
        svec!["value", "Other (2)", "5", "22.72727", "0"],
    ];
    expected.sort_by(|a, b| {
        if a.len() < 2 || b.len() < 2 {
            std::cmp::Ordering::Equal
        } else {
            a[1].cmp(&b[1])
        }
    });
    assert_eq!(got, expected);
}

#[test]
fn frequency_weight_with_asc() {
    let wrk = Workdir::new("frequency_weight_with_asc");
    // Use duplicate values so it's not all-unique and can test sorting behavior
    let rows = vec![
        svec!["value", "weight"],
        svec!["a", "10.0"],
        svec!["a", "5.0"], // duplicate to make it not all-unique
        svec!["b", "5.0"],
        svec!["c", "3.0"],
    ];
    wrk.create("in.csv", rows);
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--select", "value"])
        .args(["--weight", "weight"])
        .arg("--asc");

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // For weighted frequencies with --asc, show individual frequencies sorted ascending by weight
    // Sort by value for consistent comparison
    got.sort_by(|a, b| {
        if a.len() < 2 || b.len() < 2 {
            std::cmp::Ordering::Equal
        } else {
            a[1].cmp(&b[1])
        }
    });
    // "a" has weight 10.0 + 5.0 = 15.0, "b" has 5.0, "c" has 3.0
    // With --asc, sorted ascending: c (3.0), b (5.0), a (15.0)
    let mut expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["value", "c", "3", "13.04348", "1"],
        svec!["value", "b", "5", "21.73913", "2"],
        svec!["value", "a", "15", "65.21739", "3"],
    ];
    expected.sort_by(|a, b| {
        if a.len() < 2 || b.len() < 2 {
            std::cmp::Ordering::Equal
        } else {
            a[1].cmp(&b[1])
        }
    });
    assert_eq!(got, expected);
}

#[test]
fn frequency_weight_with_rank_strategy() {
    let wrk = Workdir::new("frequency_weight_with_rank_strategy");
    // Use duplicate values so it's not all-unique and can test rank strategy behavior
    let rows = vec![
        svec!["value", "weight"],
        svec!["a", "5.0"],
        svec!["a", "2.0"], // duplicate to make it not all-unique
        svec!["b", "3.0"],
        svec!["c", "3.0"],
        svec!["d", "2.0"],
    ];
    wrk.create("in.csv", rows);
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--select", "value"])
        .args(["--weight", "weight"])
        .args(["--rank-strategy", "average"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // Sort by value for consistent comparison
    got.sort_by(|a, b| {
        if a.len() < 2 || b.len() < 2 {
            std::cmp::Ordering::Equal
        } else {
            a[1].cmp(&b[1])
        }
    });
    // "a" has weight 5.0 + 2.0 = 7.0 (rank 1), "b" and "c" tied at 3.0 (rank 2.5), "d" rank 4
    let mut expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["value", "a", "7", "46.66667", "1"],
        svec!["value", "b", "3", "20", "2.5"],
        svec!["value", "c", "3", "20", "2.5"],
        svec!["value", "d", "2", "13.33333", "4"],
    ];
    expected.sort_by(|a, b| {
        if a.len() < 2 || b.len() < 2 {
            std::cmp::Ordering::Equal
        } else {
            a[1].cmp(&b[1])
        }
    });
    assert_eq!(got, expected);
}

#[test]
fn frequency_weight_json() {
    let wrk = Workdir::new("frequency_weight_json");
    let rows = vec![
        svec!["value", "weight"],
        svec!["a", "2.0"],
        svec!["a", "3.0"],
        svec!["b", "1.0"],
    ];
    wrk.create("in.csv", rows);
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--select", "value"])
        .args(["--weight", "weight"])
        .arg("--json");

    let got: String = wrk.stdout(&mut cmd);
    let v: Value = serde_json::from_str(&got).unwrap();
    assert_eq!(v["rowcount"], 3);
    assert_eq!(v["fieldcount"], 1);
    let fields = v["fields"].as_array().unwrap();
    assert_eq!(fields.len(), 1);
    let field = &fields[0];
    assert_eq!(field["field"], "value");
    let freqs = field["frequencies"].as_array().unwrap();
    // Should have 2 frequencies: "a" with count 5, "b" with count 1
    assert_eq!(freqs.len(), 2);
    // Check that counts are weighted (f64 values rounded to u64)
    let a_freq = freqs.iter().find(|f| f["value"] == "a").unwrap();
    assert_eq!(a_freq["count"], 5);
    let b_freq = freqs.iter().find(|f| f["value"] == "b").unwrap();
    assert_eq!(b_freq["count"], 1);
}

#[test]
fn frequency_weight_fractional_weights() {
    let wrk = Workdir::new("frequency_weight_fractional_weights");
    let rows = vec![
        svec!["value", "weight"],
        svec!["a", "1.5"],
        svec!["a", "2.5"],
        svec!["b", "0.5"],
        svec!["b", "0.5"],
    ];
    wrk.create("in.csv", rows);
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--select", "value"])
        .args(["--weight", "weight"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    // "a" should have weight 1.5 + 2.5 = 4.0 (rounded to 4)
    // "b" should have weight 0.5 + 0.5 = 1.0 (rounded to 1)
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["value", "a", "4", "80", "1"],
        svec!["value", "b", "1", "20", "2"],
    ];
    assert_eq!(got, expected);
}

// 10.1 + 10.2 sums to 20.299999999999997, one ulp below 20.3 (and more than
// f64::EPSILON away), so "a" and "b" only tie under a relative tolerance (#4719).
#[test]
fn frequency_weight_ulp_apart_totals_tie() {
    let wrk = Workdir::new("frequency_weight_ulp_apart_totals_tie");
    let rows = vec![
        svec!["value", "weight"],
        svec!["a", "10.1"],
        svec!["a", "10.2"],
        svec!["b", "20.3"],
        svec!["c", "5"],
        svec!["c", "5"],
    ];
    wrk.create("in.csv", rows);
    for json in [false, true] {
        let mut cmd = wrk.command("frequency");
        cmd.arg("in.csv")
            .args(["--limit", "0"])
            .args(["--weight", "weight"]);
        let got: Vec<(String, f64)> = if json {
            cmd.arg("--json");
            let v: Value = serde_json::from_str(&wrk.stdout::<String>(&mut cmd)).unwrap();
            v["fields"][0]["frequencies"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| {
                    (
                        f["value"].as_str().unwrap().to_string(),
                        f["rank"].as_f64().unwrap(),
                    )
                })
                .collect()
        } else {
            let rows: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
            rows.into_iter()
                .skip(1)
                .map(|r| (r[1].clone(), r[4].parse().unwrap()))
                .collect()
        };
        let expected = vec![
            ("a".to_string(), 1.0),
            ("b".to_string(), 1.0),
            ("c".to_string(), 2.0),
        ];
        assert_eq!(got, expected, "json={json}");
    }
}

// a's weights sum to 20.499999999999996, b's to 20.5: a tie, but on opposite sides of the
// count's rounding boundary. Tie detection must not change either count (b used to inherit
// a's weight and report 20), and limits must act on the value-ordered tie, so --limit 1
// keeps "a" even though b's total sorts first by weight.
#[test]
fn frequency_weight_tie_keeps_own_counts_and_limits_by_value() {
    let wrk = Workdir::new("frequency_weight_tie_keeps_own_counts_and_limits_by_value");
    let rows = vec![
        svec!["v", "w"],
        svec!["a", "20"],
        svec!["a", "0.15"],
        svec!["a", "0.15"],
        svec!["a", "0.15"],
        svec!["a", "0.05"],
        svec!["b", "20.5"],
    ];
    wrk.create("in.csv", rows);
    let run = |extra: &[&str]| {
        let mut cmd = wrk.command("frequency");
        cmd.arg("in.csv").args(["--weight", "w"]).args(extra);
        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        got.into_iter()
            .skip(1)
            .map(|r| (r[1].clone(), r[2].clone(), r[4].clone()))
            .collect::<Vec<_>>()
    };
    let both = vec![
        ("a".to_string(), "20".to_string(), "1".to_string()),
        ("b".to_string(), "21".to_string(), "1".to_string()),
    ];
    assert_eq!(run(&["--limit", "0"]), both);
    assert_eq!(run(&["--limit", "0", "--asc"]), both);
    assert_eq!(
        run(&["--limit", "1", "--other-text", "<NONE>"]),
        vec![("a".to_string(), "20".to_string(), "1".to_string())]
    );

    // JSON --other-sorted must not re-sort the tie by its members' (different) rounded counts
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--weight", "w"])
        .args(["--limit", "0"])
        .args(["--rank-strategy", "ordinal"])
        .arg("--other-sorted")
        .arg("--json");
    let v: Value = serde_json::from_str(&wrk.stdout::<String>(&mut cmd)).unwrap();
    let got: Vec<(String, u64, f64)> = v["fields"][0]["frequencies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["value"].as_str().unwrap().to_string(),
                f["count"].as_u64().unwrap(),
                f["rank"].as_f64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        got,
        vec![("a".to_string(), 20, 1.0), ("b".to_string(), 21, 2.0)]
    );
}

// NULL's weights sum to 20.499999999999996 (count 20) and tie with b's 20.5 (count 21).
// --other-sorted must not reorder that tie. With --null-sorted, NULL keeps its rank position;
// without it, NULL goes to the end as documented (#4724) - in JSON and CSV alike.
#[test]
fn frequency_weight_other_sorted_keeps_ranked_null_tie_order() {
    let wrk = Workdir::new("frequency_weight_other_sorted_keeps_ranked_null_tie_order");
    let rows = vec![
        svec!["v", "w"],
        svec!["", "20"],
        svec!["", "0.15"],
        svec!["", "0.15"],
        svec!["", "0.15"],
        svec!["", "0.05"],
        svec!["b", "20.5"],
        svec!["c", "3"],
        svec!["c", "1"],
    ];
    wrk.create("in.csv", rows);
    for null_sorted in [true, false] {
        let mut cmd = wrk.command("frequency");
        cmd.arg("in.csv")
            .args(["--weight", "w"])
            .args(["--limit", "0"])
            .args(["--rank-strategy", "ordinal"])
            .arg("--pct-nulls")
            .arg("--other-sorted")
            .arg("--json");
        if null_sorted {
            cmd.arg("--null-sorted");
        }
        let v: Value = serde_json::from_str(&wrk.stdout::<String>(&mut cmd)).unwrap();
        let got: Vec<(String, u64, f64)> = v["fields"][0]["frequencies"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| {
                (
                    f["value"].as_str().unwrap().to_string(),
                    f["count"].as_u64().unwrap(),
                    f["rank"].as_f64().unwrap(),
                )
            })
            .collect();
        let null = ("(NULL)".to_string(), 20, 1.0);
        let b = ("b".to_string(), 21, 2.0);
        let c = ("c".to_string(), 4, 3.0);
        let expected = if null_sorted {
            vec![null, b, c]
        } else {
            vec![b, c, null]
        };
        assert_eq!(got, expected, "null_sorted={null_sorted}");

        let mut cmd = wrk.command("frequency");
        cmd.arg("in.csv")
            .args(["--weight", "w"])
            .args(["--limit", "0"])
            .args(["--rank-strategy", "ordinal"])
            .arg("--pct-nulls")
            .arg("--other-sorted");
        if null_sorted {
            cmd.arg("--null-sorted");
        }
        let csv: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let csv_values: Vec<&str> = csv.iter().skip(1).map(|r| r[1].as_str()).collect();
        let json_values: Vec<&str> = expected.iter().map(|(v, _, _)| v.as_str()).collect();
        assert_eq!(
            csv_values, json_values,
            "CSV vs JSON, null_sorted={null_sorted}"
        );
    }
}

// Without --null-sorted, a ranked NULL still goes to the end (#4724), and Other is placed by
// count among the remaining rows: Other (21) before A (20.5 -> 21), then NULL.
#[test]
fn frequency_weight_other_sorted_ranked_null_goes_last() {
    let wrk = Workdir::new("frequency_weight_other_sorted_ranked_null_goes_last");
    let rows = vec![
        svec!["v", "w"],
        svec!["", "20"],
        svec!["", "0.15"],
        svec!["", "0.15"],
        svec!["", "0.15"],
        svec!["", "0.05"],
        svec!["A", "20.5"],
        svec!["x", "10"],
        svec!["y", "11"],
    ];
    wrk.create("in.csv", rows);
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--weight", "w"])
        .args(["--limit", "2"])
        .args(["--rank-strategy", "ordinal"])
        .arg("--pct-nulls")
        .arg("--other-sorted")
        .arg("--json");
    let v: Value = serde_json::from_str(&wrk.stdout::<String>(&mut cmd)).unwrap();
    let got: Vec<(String, u64, f64)> = v["fields"][0]["frequencies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["value"].as_str().unwrap().to_string(),
                f["count"].as_u64().unwrap(),
                f["rank"].as_f64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        got,
        vec![
            ("Other (2)".to_string(), 21, 0.0),
            ("A".to_string(), 21, 2.0),
            ("(NULL)".to_string(), 20, 1.0),
        ]
    );
}

// A negative weighted limit keeps totals >= the cutoff AND totals tied with it: y's 100 x 0.1
// sums to 9.99999999999998, which is 10 in exact arithmetic. z (9.9) is below the cutoff by
// far more than the tolerance and goes into Other with w.
#[test]
fn frequency_weight_negative_limit_keeps_tied_cutoff() {
    let wrk = Workdir::new("frequency_weight_negative_limit_keeps_tied_cutoff");
    let mut rows = vec![
        svec!["v", "w"],
        svec!["x", "10"],
        svec!["z", "9.9"],
        svec!["w", "4"],
    ];
    for _ in 0..100 {
        rows.push(svec!["y", "0.1"]);
    }
    wrk.create("in.csv", rows);
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "-10"])
        .args(["--weight", "w"]);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let got: Vec<(String, String, String)> = got
        .into_iter()
        .skip(1)
        .map(|r| (r[1].clone(), r[2].clone(), r[4].clone()))
        .collect();
    let row = |v: &str, c: &str, r: &str| (v.to_string(), c.to_string(), r.to_string());
    assert_eq!(
        got,
        vec![
            row("x", "10", "1"),
            row("y", "10", "1"),
            // 9.9 + 4 = 13.9, rounded
            row("Other (2)", "14", "0"),
        ]
    );
}

// Ties are measured against the group's first total, so neighbors within tolerance of
// each other can't chain: 1000000002 ~ 1000000001 (diff 1 <= 1e-9 * 1000000002), but
// 1000000000 is 2 away from the group's first total and starts a new rank.
#[test]
fn frequency_weight_ties_do_not_chain() {
    let wrk = Workdir::new("frequency_weight_ties_do_not_chain");
    let rows = vec![
        svec!["v", "w"],
        svec!["a", "1000000000"],
        svec!["b", "1000000001"],
        svec!["c", "1000000002"],
        svec!["d", "5"],
        svec!["d", "5"],
    ];
    wrk.create("in.csv", rows);
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--weight", "w"]);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let got: Vec<(String, String, String)> = got
        .into_iter()
        .skip(1)
        .map(|r| (r[1].clone(), r[2].clone(), r[4].clone()))
        .collect();
    let row = |v: &str, c: &str, r: &str| (v.to_string(), c.to_string(), r.to_string());
    assert_eq!(
        got,
        vec![
            row("b", "1000000001", "1"),
            row("c", "1000000002", "1"),
            row("a", "1000000000", "2"),
            row("d", "10", "3"),
        ]
    );
}

// Distinct totals must never be merged into one rank group. The old JSON-only tolerance
// was stddev(weight) * 1e-6 in ABSOLUTE terms (~11.5 here), which tied 20000001 with
// 20000003 and reported 20000001 for both (#4719).
#[test]
fn frequency_weight_large_distinct_totals_not_merged() {
    let wrk = Workdir::new("frequency_weight_large_distinct_totals_not_merged");
    let rows = vec![
        svec!["v", "w"],
        svec!["a", "20000000"],
        svec!["a", "1"],
        svec!["b", "20000003"],
        svec!["c", "1"],
        svec!["d", "1"],
    ];
    wrk.create("in.csv", rows);
    let mut stats = wrk.command("stats");
    stats
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--weight", "w"])
        .arg("--json");
    let v: Value = serde_json::from_str(&wrk.stdout::<String>(&mut cmd)).unwrap();
    let got: Vec<(String, u64, f64)> = v["fields"][0]["frequencies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["value"].as_str().unwrap().to_string(),
                f["count"].as_u64().unwrap(),
                f["rank"].as_f64().unwrap(),
            )
        })
        .collect();
    let expected = vec![
        ("b".to_string(), 20_000_003, 1.0),
        ("a".to_string(), 20_000_001, 2.0),
        ("c".to_string(), 1, 3.0),
        ("d".to_string(), 1, 3.0),
    ];
    assert_eq!(got, expected);
}

// Parallel runs merge per-chunk weight sums in arrival order, so equal totals can differ
// in their last bits from run to run. Ranks and order must not (#4719).
#[test]
fn frequency_weight_fractional_parallel_deterministic() {
    let wrk = Workdir::new("frequency_weight_fractional_parallel_deterministic");
    let mut rows = vec![svec!["v", "w"]];
    // every value repeats one weight, so the 1,000 values fall into exactly 10 tie groups
    for i in 0..200_000_usize {
        rows.push(vec![
            format!("v{}", i % 1000),
            (((i * 7) % 10 + 1) as f64 / 10.0).to_string(),
        ]);
    }
    wrk.create_indexed("in.csv", rows);

    let run = |jobs: &str| {
        let mut cmd = wrk.command("frequency");
        cmd.arg("in.csv")
            .args(["--limit", "0"])
            .args(["--weight", "w"])
            .args(["--jobs", jobs]);
        wrk.read_stdout::<Vec<Vec<String>>>(&mut cmd)
    };
    let sequential = run("1");
    let ranks: std::collections::HashSet<&str> =
        sequential.iter().skip(1).map(|r| r[4].as_str()).collect();
    assert_eq!(ranks.len(), 10, "expected 10 tie groups");
    for attempt in 0..5 {
        assert_eq!(run("16"), sequential, "attempt {attempt}");
    }
}

#[test]
fn frequency_weight_all_unique() {
    let wrk = Workdir::new("frequency_weight_all_unique");
    let rows = vec![
        svec!["id", "weight"],
        svec!["1", "2.0"],
        svec!["2", "3.0"],
        svec!["3", "1.0"],
    ];
    wrk.create("in.csv", rows);
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--select", "id"])
        .args(["--weight", "weight"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // For weighted frequencies with all-unique columns, show a single <ALL_UNIQUE> entry
    // with the sum of all weights (2.0 + 3.0 + 1.0 = 6.0)
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["id", "<ALL_UNIQUE>", "6", "100", "0"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_weight_column_not_found() {
    let wrk = Workdir::new("frequency_weight_column_not_found");
    let rows = vec![svec!["value", "weight"], svec!["a", "2.0"]];
    wrk.create("in.csv", rows);
    let mut cmd = wrk.command("frequency");
    cmd.args(["--weight", "nonexistent"]);

    let output = wrk.output_stderr(&mut cmd);
    assert!(output.contains("Weight column 'nonexistent' not found"));
}

#[test]
fn frequency_weight_with_ignore_case() {
    let wrk = Workdir::new("frequency_weight_with_ignore_case");
    // Use values that will combine with ignore-case, but add more rows to ensure
    // it's not detected as all-unique. Need to disable stats cache to avoid
    // it being detected as all-unique based on pre-computed stats.
    let rows = vec![
        svec!["value", "weight"],
        svec!["A", "2.0"],
        svec!["a", "3.0"],
        svec!["B", "1.0"],
        svec!["b", "2.0"],
        svec!["a", "1.0"], // Another "a" to ensure it's not all-unique
    ];
    wrk.create("in.csv", rows);
    let mut cmd = wrk.command("frequency");
    cmd.env("QSV_STATSCACHE_MODE", "none") // Disable stats cache to avoid all-unique detection
        .arg("in.csv")
        .args(["--limit", "0"])
        .args(["--select", "value"])
        .args(["--weight", "weight"])
        .arg("--ignore-case");

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // Sort by value for consistent comparison
    got.sort_by(|a, b| {
        if a.len() < 2 || b.len() < 2 {
            std::cmp::Ordering::Equal
        } else {
            a[1].cmp(&b[1])
        }
    });
    // With ignore-case, "A" and "a" should be combined: 2.0 + 3.0 + 1.0 = 6.0
    // "B" and "b" should be combined: 1.0 + 2.0 = 3.0
    let mut expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["value", "a", "6", "66.66667", "1"],
        svec!["value", "b", "3", "33.33333", "2"],
    ];
    expected.sort_by(|a, b| {
        if a.len() < 2 || b.len() < 2 {
            std::cmp::Ordering::Equal
        } else {
            a[1].cmp(&b[1])
        }
    });
    assert_eq!(got, expected);
}

#[test]
fn frequency_weight_with_no_nulls() {
    let wrk = Workdir::new("frequency_weight_with_no_nulls");
    // Use duplicate values so it's not all-unique and can test no-nulls behavior
    let rows = vec![
        svec!["value", "weight"],
        svec!["a", "2.0"],
        svec!["a", "1.0"], // duplicate to make it not all-unique
        svec!["", "3.0"],  // empty value
        svec!["b", "1.0"],
    ];
    wrk.create("in.csv", rows);
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--select", "value"])
        .args(["--weight", "weight"])
        .arg("--no-nulls");

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // Sort by value for consistent comparison
    got.sort_by(|a, b| {
        if a.len() < 2 || b.len() < 2 {
            std::cmp::Ordering::Equal
        } else {
            a[1].cmp(&b[1])
        }
    });
    // Empty values should be excluded with --no-nulls
    // "a" has weight 2.0 + 1.0 = 3.0, "b" has 1.0
    let mut expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["value", "a", "3", "75", "1"],
        svec!["value", "b", "1", "25", "2"],
    ];
    expected.sort_by(|a, b| {
        if a.len() < 2 || b.len() < 2 {
            std::cmp::Ordering::Equal
        } else {
            a[1].cmp(&b[1])
        }
    });
    assert_eq!(got, expected);
}

#[test]
fn frequency_weight_parallel_merge() {
    let wrk = Workdir::new("frequency_weight_parallel_merge");

    // Create a larger dataset that will be split into multiple chunks
    // Use values that appear across chunks to verify correct weight aggregation
    let mut rows = vec![svec!["value", "weight"]];

    // Create enough rows to trigger chunking (at least 1000 rows)
    // Use a pattern where the same values appear in different chunks
    // to verify that weights are correctly aggregated during merge
    for i in 0..1000 {
        // Use modulo to create repeating patterns across chunks
        let value = match i % 10 {
            0 => "a",
            1 => "a", // "a" appears multiple times
            2 => "b",
            3 => "b", // "b" appears multiple times
            4 => "c",
            5 => "c", // "c" appears multiple times
            6 => "d",
            7 => "e",
            8 => "f",
            _ => "g",
        };
        // Use varying weights to ensure aggregation is correct
        let weight = (i % 5 + 1) as f64 * 1.5;
        rows.push(vec![value.to_string(), format!("{:.1}", weight)]);
    }

    // Create indexed file to enable parallel processing
    wrk.create_indexed("in.csv", rows);

    // Run weighted frequency with parallel processing (--jobs flag)
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--select", "value"])
        .args(["--weight", "weight"])
        .args(["--jobs", "4"]);

    wrk.assert_success(&mut cmd);

    // Read the output
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--select", "value"])
        .args(["--weight", "weight"])
        .args(["--jobs", "4"]);
    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // Sort by value for consistent comparison
    got.sort_by(|a, b| {
        if a.len() < 2 || b.len() < 2 {
            std::cmp::Ordering::Equal
        } else {
            a[1].cmp(&b[1])
        }
    });

    // Calculate expected weights:
    // weight = (i % 5 + 1) * 1.5
    // "a" appears when i % 10 == 0 or 1: weights 1.5, 3.0, 1.5, 3.0, ... = 450 total
    // "b" appears when i % 10 == 2 or 3: weights 4.5, 6.0, 4.5, 6.0, ... = 1050 total
    // "c" appears when i % 10 == 4 or 5: weights 7.5, 1.5, 7.5, 1.5, ... = 900 total
    // "d" appears when i % 10 == 6: weights 4.5, 4.5, ... = 300 total
    // "e" appears when i % 10 == 7: weights 6.0, 6.0, ... = 450 total
    // "f" appears when i % 10 == 8: weights 7.5, 7.5, ... = 600 total
    // "g" appears when i % 10 == 9: weights 1.5, 1.5, ... = 150 total (but wait, let me recalc)

    // Actually recalculated with Python:
    // a: 450, b: 1050, c: 900, d: 300, e: 450, f: 600, g: 750

    // Find the frequency rows (skip header)
    let freq_rows: Vec<_> = got
        .iter()
        .filter(|r| r.len() > 1 && r[0] == "value")
        .collect();

    // Verify we have the expected number of unique values
    assert_eq!(freq_rows.len(), 7, "Should have 7 unique values");

    // Verify weights are correctly aggregated by checking specific values
    let find_freq =
        |value: &str| -> Option<&Vec<String>> { freq_rows.iter().find(|r| r[1] == value).copied() };

    // Check that "a" has aggregated weight of 450 (rounded)
    let a_freq = find_freq("a").expect("Should find 'a'");
    assert_eq!(
        a_freq[2], "450",
        "Value 'a' should have aggregated weight 450"
    );

    // Check that "b" has aggregated weight of 1050 (rounded)
    let b_freq = find_freq("b").expect("Should find 'b'");
    assert_eq!(
        b_freq[2], "1050",
        "Value 'b' should have aggregated weight 1050"
    );

    // Check that "c" has aggregated weight of 900 (rounded)
    let c_freq = find_freq("c").expect("Should find 'c'");
    assert_eq!(
        c_freq[2], "900",
        "Value 'c' should have aggregated weight 900"
    );

    // Verify that parallel processing produces same results as sequential
    // Run sequential version for comparison
    let mut cmd_seq = wrk.command("frequency");
    cmd_seq
        .arg("in.csv")
        .args(["--limit", "0"])
        .args(["--select", "value"])
        .args(["--weight", "weight"])
        .args(["--jobs", "1"]);
    let mut got_seq: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_seq);
    got_seq.sort_by(|a, b| {
        if a.len() < 2 || b.len() < 2 {
            std::cmp::Ordering::Equal
        } else {
            a[1].cmp(&b[1])
        }
    });

    // Compare parallel and sequential results - they should match
    let freq_rows_seq: Vec<_> = got_seq
        .iter()
        .filter(|r| r.len() > 1 && r[0] == "value")
        .collect();
    assert_eq!(
        freq_rows.len(),
        freq_rows_seq.len(),
        "Parallel and sequential should have same number of frequencies"
    );

    // Compare each frequency value
    for (par_row, seq_row) in freq_rows.iter().zip(freq_rows_seq.iter()) {
        assert_eq!(par_row[1], seq_row[1], "Values should match");
        assert_eq!(
            par_row[2], seq_row[2],
            "Weights should match between parallel and sequential"
        );
    }
}

#[test]
fn frequency_weight_with_unq_limit_all_unique() {
    let wrk = Workdir::new("frequency_weight_with_unq_limit_all_unique");

    // Create a dataset where all values are unique (like an ID column)
    let mut rows = vec![svec!["id", "weight"]];
    for i in 1..=100 {
        rows.push(vec![format!("id_{}", i), format!("{}", i)]);
    }
    wrk.create("in.csv", rows);

    // Test that with --weight and all-unique columns, show a single <ALL_UNIQUE> entry
    // The sum of weights is 1+2+3+...+100 = 5050
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--select", "id"])
        .args(["--weight", "weight"])
        .args(["--limit", "0"])
        .args(["--unq-limit", "10"]); // This should be ignored for all-unique columns

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);

    // With --weight and all-unique columns, should show a single <ALL_UNIQUE> entry
    let freq_rows: Vec<_> = got.iter().filter(|r| r.len() > 1 && r[0] == "id").collect();
    assert_eq!(
        freq_rows.len(),
        1,
        "All-unique columns with --weight should show a single <ALL_UNIQUE> entry"
    );
    assert_eq!(
        freq_rows[0][1], "<ALL_UNIQUE>",
        "Value should be <ALL_UNIQUE>"
    );
    assert_eq!(
        freq_rows[0][2], "5050",
        "Count should be sum of all weights (1+2+...+100 = 5050)"
    );
    assert_eq!(
        freq_rows[0][4], "0",
        "Rank should be 0 for all-unique entries"
    );
}

#[test]
fn frequency_weight_with_unq_limit_and_limit() {
    let wrk = Workdir::new("frequency_weight_with_unq_limit_and_limit");

    // Create a dataset where all values are unique
    let mut rows = vec![svec!["id", "weight"]];
    for i in 1..=50 {
        rows.push(vec![format!("id_{}", i), format!("{}", 51 - i)]); // Higher IDs have lower weights
    }
    wrk.create("in.csv", rows);

    // Test that with --weight and all-unique columns, show a single <ALL_UNIQUE> entry
    // regardless of --limit or --unq-limit
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--select", "id"])
        .args(["--weight", "weight"])
        .args(["--limit", "5"])
        .args(["--unq-limit", "10"]); // Both should be ignored for all-unique columns

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);

    // With --weight and all-unique columns, should show a single <ALL_UNIQUE> entry
    let freq_rows: Vec<_> = got.iter().filter(|r| r.len() > 1 && r[0] == "id").collect();
    // Should have a single <ALL_UNIQUE> entry, not limited by --limit
    assert_eq!(
        freq_rows.len(),
        1,
        "All-unique columns with --weight should show a single <ALL_UNIQUE> entry regardless of \
         --limit"
    );
    assert_eq!(
        freq_rows[0][1], "<ALL_UNIQUE>",
        "Value should be <ALL_UNIQUE>"
    );
    // Sum of weights: 1+2+3+...+50 = 1275
    assert_eq!(
        freq_rows[0][2], "1275",
        "Count should be sum of all weights (1+2+...+50 = 1275)"
    );
    assert_eq!(
        freq_rows[0][4], "0",
        "Rank should be 0 for all-unique entries"
    );
}

#[test]
fn frequency_weight_unq_limit_vs_unweighted() {
    let wrk = Workdir::new("frequency_weight_unq_limit_vs_unweighted");

    // Create a dataset where all values are unique
    let mut rows = vec![svec!["id", "weight"]];
    for i in 1..=20 {
        rows.push(vec![format!("id_{}", i), "1.0".to_string()]);
    }
    wrk.create("in.csv", rows);

    // Test unweighted frequency with --unq-limit
    // Need to disable stats cache to force computation of all frequencies
    // Note: --unq-limit only applies when --limit > 0 and --limit != --unq-limit
    let mut cmd_unweighted = wrk.command("frequency");
    cmd_unweighted
        .env("QSV_STATSCACHE_MODE", "none")
        .arg("in.csv")
        .args(["--select", "id"])
        .args(["--limit", "10"]) // Must be > 0 and different from --unq-limit
        .args(["--unq-limit", "5"]);

    let mut got_unweighted: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_unweighted);
    got_unweighted.sort_by(|a, b| {
        if a.len() < 2 || b.len() < 2 {
            std::cmp::Ordering::Equal
        } else {
            a[1].cmp(&b[1])
        }
    });

    let freq_rows_unweighted: Vec<_> = got_unweighted
        .iter()
        .filter(|r| {
            r.len() > 1 && r[0] == "id" && r[1] != "<ALL_UNIQUE>" && !r[1].starts_with("Other")
        })
        .collect();

    // Test weighted frequency with --unq-limit (should be ignored)
    let mut cmd_weighted = wrk.command("frequency");
    cmd_weighted
        .arg("in.csv")
        .args(["--select", "id"])
        .args(["--weight", "weight"])
        .args(["--limit", "0"])
        .args(["--unq-limit", "5"]); // Should be ignored

    let mut got_weighted: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_weighted);
    got_weighted.sort_by(|a, b| {
        if a.len() < 2 || b.len() < 2 {
            std::cmp::Ordering::Equal
        } else {
            a[1].cmp(&b[1])
        }
    });

    let freq_rows_weighted: Vec<_> = got_weighted
        .iter()
        .filter(|r| r.len() > 1 && r[0] == "id")
        .collect();

    // Unweighted should be limited to 5 by --unq-limit
    // Weighted should show a single <ALL_UNIQUE> entry (--unq-limit ignored, all-unique columns
    // show summary)
    assert_eq!(
        freq_rows_unweighted.len(),
        5,
        "Unweighted frequency should be limited by --unq-limit"
    );
    assert_eq!(
        freq_rows_weighted.len(),
        1,
        "Weighted frequency with all-unique columns should show a single <ALL_UNIQUE> entry"
    );
    assert_eq!(
        freq_rows_weighted[0][1], "<ALL_UNIQUE>",
        "Weighted frequency should show <ALL_UNIQUE> for all-unique columns"
    );
    // Sum of weights: 20 * 1.0 = 20.0
    assert_eq!(
        freq_rows_weighted[0][2], "20",
        "Count should be sum of all weights (20 * 1.0 = 20)"
    );
}

#[test]
fn frequency_weight_unq_limit_with_limit_zero() {
    let wrk = Workdir::new("frequency_weight_unq_limit_with_limit_zero");

    // Create a dataset with some duplicate values and some unique values
    let rows = vec![
        svec!["value", "weight"],
        svec!["a", "10.0"],
        svec!["a", "5.0"],
        svec!["b", "3.0"],
        svec!["c", "2.0"],
        svec!["d", "1.0"],
        svec!["e", "1.0"],
        svec!["f", "1.0"],
        svec!["g", "1.0"],
        svec!["h", "1.0"],
        svec!["i", "1.0"],
        svec!["j", "1.0"],
    ];
    wrk.create("in.csv", rows);

    // Test with --limit 0 and --unq-limit 5
    // Since not all values are unique, --unq-limit shouldn't apply anyway
    // But verify that --limit 0 shows all values
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--select", "value"])
        .args(["--weight", "weight"])
        .args(["--limit", "0"])
        .args(["--unq-limit", "5"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    got.sort_by(|a, b| {
        if a.len() < 2 || b.len() < 2 {
            std::cmp::Ordering::Equal
        } else {
            a[1].cmp(&b[1])
        }
    });

    let freq_rows: Vec<_> = got
        .iter()
        .filter(|r| r.len() > 1 && r[0] == "value")
        .collect();
    // Should show all unique values (a, b, c, d, e, f, g, h, i, j = 10 values)
    assert_eq!(
        freq_rows.len(),
        10,
        "With --limit 0, all unique values should be shown"
    );
}

#[test]
fn frequency_weight_nan_values() {
    let wrk = Workdir::new("frequency_weight_nan_values");

    // Create a dataset with NaN weight values
    let rows = vec![
        svec!["value", "weight"],
        svec!["a", "1.0"],
        svec!["a", "NaN"], // NaN weight
        svec!["b", "2.0"],
        svec!["b", "nan"], // lowercase NaN
        svec!["c", "3.0"],
    ];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--select", "value"])
        .args(["--weight", "weight"]);

    wrk.assert_success(&mut cmd);

    // Read output - need to create a new command since assert_success consumes it
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--select", "value"])
        .args(["--weight", "weight"]);
    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_by(|a, b| {
        if a.len() < 2 || b.len() < 2 {
            std::cmp::Ordering::Equal
        } else {
            a[1].cmp(&b[1])
        }
    });

    // Skip header row
    let freq_rows: Vec<_> = got
        .iter()
        .filter(|r| r.len() > 1 && r[0] == "value" && r[1] != "value") // Skip header
        .collect();

    let find_freq =
        |value: &str| -> Option<&Vec<String>> { freq_rows.iter().find(|r| r[1] == value).copied() };

    // The main goal is to verify that NaN weight values are handled gracefully without panicking.
    // The exact behavior depends on how fast_float2 parses "NaN":
    // - If it parses as NaN (non-finite), values with NaN weights get filtered out
    // - If it fails to parse, it defaults to 1.0 and values appear

    // "c" should always appear (no NaN weights)
    assert!(
        find_freq("c").is_some(),
        "Value 'c' should appear (no NaN weights)"
    );
    if let Some(c_freq) = find_freq("c") {
        assert_eq!(c_freq[2], "3", "Value 'c' should have weight 3");
    }

    // "a" and "b" may or may not appear depending on NaN parsing behavior
    // Just verify the command handled NaN gracefully without panicking
    // If they appear, verify they have reasonable positive weights
    if let Some(a_freq) = find_freq("a") {
        let a_weight: u64 = a_freq[2].parse().unwrap_or(0);
        assert!(
            a_weight > 0,
            "Value 'a' should have positive weight if it appears"
        );
    }

    if let Some(b_freq) = find_freq("b") {
        let b_weight: u64 = b_freq[2].parse().unwrap_or(0);
        assert!(
            b_weight > 0,
            "Value 'b' should have positive weight if it appears"
        );
    }
}

#[test]
fn frequency_weight_infinity_values() {
    let wrk = Workdir::new("frequency_weight_infinity_values");

    // Create a dataset with infinity weight values
    let rows = vec![
        svec!["value", "weight"],
        svec!["a", "1.0"],
        svec!["a", "Inf"], // Positive infinity
        svec!["b", "2.0"],
        svec!["b", "inf"], // lowercase infinity
        svec!["c", "3.0"],
        svec!["d", "-Inf"], // Negative infinity
    ];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--select", "value"])
        .args(["--weight", "weight"]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);

    let expected_values = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["value", "c", "3", "50", "1"],
        svec!["value", "b", "2", "33.33333", "2"],
        svec!["value", "a", "1", "16.66667", "3"],
    ];
    assert_eq!(got, expected_values);
}

#[test]
fn frequency_weight_extremely_large_values() {
    let wrk = Workdir::new("frequency_weight_extremely_large_values");

    // Create a dataset with extremely large weight values
    // Use duplicate values so it's not all-unique and can test clamping behavior
    let huge_weight = format!("{}", u64::MAX as f64 * 2.0);
    let rows = vec![
        svec!["value", "weight"],
        svec!["a", "1.0"],
        svec!["a", "1.0"],                  // duplicate to make it not all-unique
        svec!["b", "1e20"],                 // Very large but finite
        vec!["c".to_string(), huge_weight], // Larger than u64::MAX
        svec!["d", "1e308"],                // Near f64::MAX
    ];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--select", "value"])
        .args(["--weight", "weight"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    got.sort_by(|a, b| {
        if a.len() < 2 || b.len() < 2 {
            std::cmp::Ordering::Equal
        } else {
            a[1].cmp(&b[1])
        }
    });

    // Extremely large values should be clamped to u64::MAX
    let freq_rows: Vec<_> = got
        .iter()
        .filter(|r| r.len() > 1 && r[0] == "value")
        .collect();

    // All values should appear (a, b, c, d)
    assert_eq!(freq_rows.len(), 4, "Should have 4 values");

    let find_freq =
        |value: &str| -> Option<&Vec<String>> { freq_rows.iter().find(|r| r[1] == value).copied() };

    // Verify that extremely large values are clamped to u64::MAX
    let c_freq = find_freq("c").expect("Should find 'c'");
    let c_count: u64 = c_freq[2].parse().expect("Should parse count");
    assert_eq!(
        c_count,
        u64::MAX,
        "Extremely large weight should be clamped to u64::MAX"
    );

    // Verify other values are correct
    // "a" appears twice with weight 1.0 each, so total weight is 2.0
    let a_freq = find_freq("a").expect("Should find 'a'");
    assert_eq!(a_freq[2], "2", "Value 'a' should have weight 2 (1.0 + 1.0)");
}

#[test]
fn frequency_weight_mixed_invalid_values() {
    let wrk = Workdir::new("frequency_weight_mixed_invalid_values");

    // Create a dataset with various invalid weight values
    // Use a large but reasonable value instead of f64::MAX to avoid potential parsing issues
    let huge_weight_str = "1e100"; // Very large but still reasonable
    let rows = vec![
        svec!["value", "weight"],
        svec!["valid1", "5.0"],
        svec!["valid2", "10.0"],
        svec!["nan1", "NaN"],
        svec!["nan2", "nan"],
        svec!["inf1", "Inf"],
        svec!["inf2", "infinity"],
        svec!["neginf", "-Inf"],
        svec!["zero", "0.0"],
        svec!["negative", "-5.0"],
        svec!["huge", huge_weight_str],
    ];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--select", "value"])
        .args(["--weight", "weight"]);

    wrk.assert_success(&mut cmd);

    // Read output - need to create a new command since assert_success consumes it
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--select", "value"])
        .args(["--weight", "weight"]);
    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_by(|a, b| {
        if a.len() < 2 || b.len() < 2 {
            std::cmp::Ordering::Equal
        } else {
            a[1].cmp(&b[1])
        }
    });

    // Skip header row: filter out where r[1] == "value" (header)
    let freq_rows: Vec<_> = got
        .iter()
        .filter(|r| r.len() > 1 && r[0] == "value" && r[1] != "value") // Skip header
        .collect();

    let find_freq =
        |value: &str| -> Option<&Vec<String>> { freq_rows.iter().find(|r| r[1] == value).copied() };

    // The main goal is to verify that invalid weight values are handled gracefully
    // without panicking. The exact behavior may vary based on how fast_float2 parses values.

    // The main goal is to verify that invalid weight values are handled gracefully without
    // panicking. The exact behavior depends on how fast_float2 parses values and how they're
    // aggregated. Some values may be filtered out if they aggregate with invalid values to
    // become non-finite.

    // At minimum, we should have some frequency values (at least "huge" should appear)
    assert!(
        !freq_rows.is_empty(),
        "Should have at least some frequency values"
    );

    // Values with valid weights should ideally appear, but may be filtered if they aggregate
    // with invalid values to become non-finite. The important thing is graceful handling.
    if let Some(valid1_freq) = find_freq("valid1") {
        let valid1_weight: u64 = valid1_freq[2].parse().unwrap_or(0);
        assert!(
            valid1_weight > 0,
            "valid1 should have positive weight if it appears"
        );
    }

    if let Some(valid2_freq) = find_freq("valid2") {
        let valid2_weight: u64 = valid2_freq[2].parse().unwrap_or(0);
        assert!(
            valid2_weight > 0,
            "valid2 should have positive weight if it appears"
        );
    }

    // Values that should definitely be skipped (zero or negative weights)
    assert!(
        find_freq("neginf").is_none(),
        "Negative infinity should be skipped (weight <= 0.0)"
    );
    assert!(
        find_freq("zero").is_none(),
        "Zero weights should be skipped (weight <= 0.0)"
    );
    assert!(
        find_freq("negative").is_none(),
        "Negative weights should be skipped (weight <= 0.0)"
    );

    // NaN/infinity values may or may not appear depending on parsing behavior
    // The important thing is that the command handles them without panicking
    // If they parse as NaN/infinity, they get filtered out (non-finite check)
    // If they fail to parse, they default to 1.0 and appear

    // "huge" should appear if it parses successfully (very large but finite)
    // It will be clamped to u64::MAX when converted
    if let Some(huge_freq) = find_freq("huge") {
        let huge_count: u64 = huge_freq[2].parse().expect("Should parse count");
        assert_eq!(
            huge_count,
            u64::MAX,
            "Extremely large weight should be clamped to u64::MAX"
        );
    }
}

#[test]
fn frequency_weight_no_other_zero() {
    let wrk = Workdir::new("frequency_weight_no_other_zero");

    // Create a dataset with multiple values and weights
    // This test exercises issue #3223: "Other (0)" entries should not appear
    // when --limit 0 is used and all values are included
    // Use duplicate values to ensure it's not detected as all-unique
    let rows = vec![
        svec!["value", "weight"],
        svec!["a", "5.0"],
        svec!["a", "2.0"], // duplicate to make it not all-unique
        svec!["b", "3.0"],
        svec!["c", "2.0"],
        svec!["d", "1.0"],
    ];
    wrk.create("in.csv", rows);

    // Test with --limit 0: all values should be included, no "Other" entry
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--unq-limit", "0"])
        .args(["--select", "value"])
        .args(["--weight", "weight"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    got.sort_by(|a, b| {
        if a.len() < 2 || b.len() < 2 {
            std::cmp::Ordering::Equal
        } else {
            a[1].cmp(&b[1])
        }
    });

    // Filter out header row
    let freq_rows: Vec<_> = got
        .iter()
        .filter(|r| r.len() > 1 && r[0] == "value" && r[1] != "value")
        .collect();

    // Should have exactly 4 values (a, b, c, d), no "Other" entry
    assert_eq!(
        freq_rows.len(),
        4,
        "With --limit 0, all values should be included, no 'Other' entry"
    );

    // Verify no "Other" entry exists
    let has_other = freq_rows
        .iter()
        .any(|r| r.len() > 1 && r[1].starts_with("Other"));
    assert!(
        !has_other,
        "Should not have 'Other' entry when all values are included (--limit 0)"
    );

    // Verify all expected values are present
    let find_freq =
        |value: &str| -> Option<&Vec<String>> { freq_rows.iter().find(|r| r[1] == value).copied() };

    assert!(find_freq("a").is_some(), "Should find 'a'");
    assert!(find_freq("b").is_some(), "Should find 'b'");
    assert!(find_freq("c").is_some(), "Should find 'c'");
    assert!(find_freq("d").is_some(), "Should find 'd'");

    // Verify weights are correct
    // "a" has weight 5.0 + 2.0 = 7.0
    let a_freq = find_freq("a").unwrap();
    assert_eq!(a_freq[2], "7", "Value 'a' should have weight 7 (5.0 + 2.0)");

    let b_freq = find_freq("b").unwrap();
    assert_eq!(b_freq[2], "3", "Value 'b' should have weight 3");

    let c_freq = find_freq("c").unwrap();
    assert_eq!(c_freq[2], "2", "Value 'c' should have weight 2");

    let d_freq = find_freq("d").unwrap();
    assert_eq!(d_freq[2], "1", "Value 'd' should have weight 1");

    // Test with --limit 2: should have "Other" entry with remaining values
    let mut cmd_limit = wrk.command("frequency");
    cmd_limit
        .arg("in.csv")
        .args(["--limit", "2"])
        .args(["--select", "value"])
        .args(["--weight", "weight"]);

    let mut got_limit: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_limit);
    got_limit.sort_by(|a, b| {
        if a.len() < 2 || b.len() < 2 {
            std::cmp::Ordering::Equal
        } else {
            a[1].cmp(&b[1])
        }
    });

    let freq_rows_limit: Vec<_> = got_limit
        .iter()
        .filter(|r| r.len() > 1 && r[0] == "value" && r[1] != "value")
        .collect();

    // Should have 2 top values + 1 "Other" entry = 3 total
    assert_eq!(
        freq_rows_limit.len(),
        3,
        "With --limit 2, should have 2 top values + 1 'Other' entry"
    );

    // Verify "Other" entry exists and has correct count
    let other_entry = freq_rows_limit
        .iter()
        .find(|r| r.len() > 1 && r[1].starts_with("Other"))
        .expect("Should have 'Other' entry when --limit is set");
    assert!(
        other_entry[1].contains("Other"),
        "Should have 'Other' entry"
    );
    // Other should have weight 2.0 + 1.0 = 3.0 (c + d)
    // Note: "a" has weight 7.0, "b" has 3.0, so top 2 are "a" and "b"
    // Remaining: "c" (2.0) + "d" (1.0) = 3.0
    assert_eq!(
        other_entry[2], "3",
        "Other entry should have weight 3 (c + d)"
    );
}

// ============================================================
// --no-float tests
// ============================================================

#[test]
fn frequency_no_float_basic() {
    let wrk = Workdir::new("frequency_no_float_basic");

    // Create CSV with String, Integer, Float columns
    wrk.create(
        "in.csv",
        vec![
            svec!["name", "age", "price"],
            svec!["Alice", "30", "19.99"],
            svec!["Bob", "25", "29.99"],
            svec!["Alice", "30", "39.99"],
        ],
    );

    // Run stats to create cache (required for type detection)
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    // Run frequency with --no-float "*" to exclude all Float columns
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--no-float", "*"])
        .args(["--limit", "0"]);

    let got: String = wrk.stdout(&mut cmd);

    // Verify Float column 'price' is excluded from output
    assert!(
        !got.contains("price"),
        "Float column 'price' should be excluded"
    );
    // Verify String column 'name' is included
    assert!(
        got.contains("name"),
        "String column 'name' should be included"
    );
    // Verify Integer column 'age' is included
    assert!(
        got.contains("age"),
        "Integer column 'age' should be included"
    );
}

#[test]
fn frequency_no_float_duplicate_headers() {
    // Regression: column types were looked up by header NAME, so two columns named "x"
    // both inherited the first's type — --no-float would drop or keep BOTH. The fix keys
    // type by position: only the genuinely-Float column is dropped.
    let wrk = Workdir::new("frequency_no_float_duplicate_headers");
    // col 1 "x" = Float, col 2 "x" = String
    wrk.create(
        "in.csv",
        vec![
            svec!["x", "x"],
            svec!["1.5", "a"],
            svec!["2.5", "a"],
            svec!["3.5", "b"],
        ],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv").args(["--no-float", "*"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // Only the String column (col 2: a,a,b) survives; the Float column (col 1) is dropped.
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["x", "a", "2", "66.66667", "1"],
        svec!["x", "b", "1", "33.33333", "2"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_no_float_with_exceptions() {
    let wrk = Workdir::new("frequency_no_float_with_exceptions");

    // Create CSV with multiple Float columns
    wrk.create(
        "in.csv",
        vec![
            svec!["name", "price", "rate", "score"],
            svec!["Alice", "19.99", "0.05", "8.5"],
            svec!["Bob", "29.99", "0.10", "9.0"],
            svec!["Carol", "39.99", "0.15", "7.5"],
        ],
    );

    // Run stats to create cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    // Run frequency with --no-float but exempt 'price'
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--no-float", "price"])
        .args(["--limit", "0"]);

    let got: String = wrk.stdout(&mut cmd);

    // Verify 'price' IS included (it's in the exception list)
    assert!(
        got.contains("price"),
        "Exception column 'price' should be included"
    );
    // Verify 'rate' and 'score' are excluded (not in exception list)
    assert!(
        !got.contains(",rate,"),
        "Float column 'rate' should be excluded"
    );
    assert!(
        !got.contains(",score,"),
        "Float column 'score' should be excluded"
    );
    // Verify 'name' is included (String type)
    assert!(
        got.contains("name"),
        "String column 'name' should be included"
    );
}

#[test]
fn frequency_no_float_with_select() {
    let wrk = Workdir::new("frequency_no_float_with_select");

    // Create CSV with mixed types
    wrk.create(
        "in.csv",
        vec![
            svec!["name", "age", "price", "category"],
            svec!["Alice", "30", "19.99", "A"],
            svec!["Bob", "25", "29.99", "B"],
            svec!["Carol", "35", "39.99", "A"],
        ],
    );

    // Run stats to create cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    // Run frequency with --select AND --no-float "*"
    // Select columns: name, price, category
    // --no-float should exclude 'price' from the selected columns
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--select", "name,price,category"])
        .args(["--no-float", "*"])
        .args(["--limit", "0"]);

    let got: String = wrk.stdout(&mut cmd);

    // Verify 'price' is excluded even though it was selected
    assert!(
        !got.contains("price"),
        "Float column 'price' should be excluded"
    );
    // Verify other selected columns are included
    assert!(
        got.contains("name"),
        "Selected column 'name' should be included"
    );
    assert!(
        got.contains("category"),
        "Selected column 'category' should be included"
    );
    // Verify unselected column is not included
    assert!(
        !got.contains(",age,"),
        "Unselected column 'age' should not be included"
    );
}

#[test]
fn frequency_no_float_all_floats_error() {
    let wrk = Workdir::new("frequency_no_float_all_floats_error");

    // Create CSV with only Float columns (except for what will become an ID)
    wrk.create(
        "in.csv",
        vec![
            svec!["price", "rate"],
            svec!["19.99", "0.05"],
            svec!["29.99", "0.10"],
            svec!["39.99", "0.15"],
        ],
    );

    // Run stats to create cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    // Run frequency with --no-float "*" - should error because all columns are Float
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--no-float", "*"])
        .args(["--limit", "0"]);

    wrk.assert_err(&mut cmd);
}

#[test]
fn frequency_no_float_auto_stats() {
    let wrk = Workdir::new("frequency_no_float_auto_stats");

    // Create CSV with mixed types but DON'T run stats first
    // The frequency command will auto-create stats cache when needed
    wrk.create(
        "in.csv",
        vec![
            svec!["name", "price"],
            svec!["Alice", "19.99"],
            svec!["Bob", "29.99"],
        ],
    );

    // Run frequency with --no-float "*" WITHOUT pre-existing stats cache
    // Frequency will auto-create stats, so Float detection should still work
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--no-float", "*"])
        .args(["--limit", "0"]);

    let got: String = wrk.stdout(&mut cmd);

    // Stats cache is auto-created, so Float column 'price' should be excluded
    assert!(
        got.contains("name"),
        "String column 'name' should be included"
    );
    // Float column 'price' should be excluded (stats were auto-created)
    assert!(
        !got.contains("price"),
        "Float column 'price' should be excluded (stats auto-created)"
    );
}

#[test]
fn frequency_no_float_with_json() {
    let wrk = Workdir::new("frequency_no_float_with_json");

    // Create CSV with mixed types
    wrk.create(
        "in.csv",
        vec![
            svec!["name", "age", "price"],
            svec!["Alice", "30", "19.99"],
            svec!["Bob", "25", "29.99"],
            svec!["Alice", "30", "39.99"],
        ],
    );

    // Run stats to create cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    // Run frequency with --no-float "*" and --json
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--no-float", "*"])
        .arg("--json")
        .args(["--limit", "0"]);

    let got: String = wrk.stdout(&mut cmd);

    // Parse JSON to verify structure
    let json: serde_json::Value = serde_json::from_str(&got).expect("Valid JSON output");

    // Verify fields array exists and has expected count (2 fields: name, age - not price)
    let fields = json["fields"]
        .as_array()
        .expect("fields should be an array");
    assert_eq!(
        fields.len(),
        2,
        "Should have 2 fields (name, age) after excluding Float column 'price'"
    );

    // Verify field names
    let field_names: Vec<&str> = fields
        .iter()
        .map(|f| f["field"].as_str().unwrap())
        .collect();
    assert!(field_names.contains(&"name"), "Should include 'name' field");
    assert!(field_names.contains(&"age"), "Should include 'age' field");
    assert!(
        !field_names.contains(&"price"),
        "Should NOT include 'price' field"
    );
}

#[test]
fn frequency_weight_json_no_stats() {
    // Issue #3339: When using --weight --json, stats should be omitted
    // because stats cache contains unweighted stats which would be misleading
    let wrk = Workdir::new("frequency_weight_json_no_stats");

    // Create CSV with numeric data that would have stats
    wrk.create(
        "in.csv",
        vec![
            svec!["value", "weight"],
            svec!["10", "2.0"],
            svec!["10", "3.0"],
            svec!["20", "1.0"],
        ],
    );

    // Run stats to create cache (this would normally provide stats for JSON output)
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    // Run frequency with --weight and --json
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--select", "value"])
        .args(["--weight", "weight"])
        .arg("--json")
        .args(["--limit", "0"]);

    let got: String = wrk.stdout(&mut cmd);
    let json: serde_json::Value = serde_json::from_str(&got).expect("Valid JSON output");

    // Verify the JSON structure is correct
    assert_eq!(json["rowcount"], 3);
    assert_eq!(json["fieldcount"], 1);

    // Verify stats are empty or omitted for weighted mode
    let fields = json["fields"]
        .as_array()
        .expect("fields should be an array");
    assert_eq!(fields.len(), 1);

    let field = &fields[0];
    assert_eq!(field["field"], "value");

    // Stats should either be missing or empty array
    // (Empty arrays are removed from JSON output, so stats key should not exist)
    let stats = field.get("stats");
    assert!(
        stats.is_none() || stats.unwrap().as_array().is_none_or(|a| a.is_empty()),
        "Stats should be omitted or empty when using --weight --json"
    );

    // Verify frequencies are still correct (weighted)
    let freqs = field["frequencies"]
        .as_array()
        .expect("frequencies should be an array");
    assert_eq!(freqs.len(), 2);

    // "10" should have weighted count of 5 (2.0 + 3.0)
    let val_10 = freqs.iter().find(|f| f["value"] == "10").unwrap();
    assert_eq!(val_10["count"], 5);

    // "20" should have weighted count of 1
    let val_20 = freqs.iter().find(|f| f["value"] == "20").unwrap();
    assert_eq!(val_20["count"], 1);
}

// --stats-filter tests (require luau feature)
#[test]
#[cfg(feature = "luau")]
fn frequency_stats_filter_nullcount() {
    // Test filtering columns by nullcount
    let wrk = Workdir::new("frequency_stats_filter_nullcount");
    wrk.create(
        "data.csv",
        vec![
            svec!["name", "age", "notes"],
            svec!["Alice", "30", "active"],
            svec!["Bob", "", ""], // age and notes have nulls
            svec!["Carol", "25", "active"],
            svec!["Dave", "", ""], // more nulls
        ],
    );

    // First, create the stats cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("data.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.run(&mut stats_cmd);

    // Now run frequency with --stats-filter to exclude columns with nullcount > 0
    let mut cmd = wrk.command("frequency");
    cmd.arg("data.csv")
        .args(["--stats-filter", "nullcount > 0"])
        .args(["--limit", "0"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // Only 'name' column should remain (no nulls)
    // 'age' and 'notes' should be excluded (they have nulls)
    assert!(!got.is_empty());
    let headers: Vec<&str> = got.iter().skip(1).map(|row| row[0].as_str()).collect();
    // All rows should be for the 'name' column only
    for h in headers.iter() {
        assert_eq!(*h, "name", "Only 'name' column should appear, got '{h}'");
    }
}

#[test]
#[cfg(feature = "luau")]
fn frequency_stats_filter_duplicate_headers() {
    // Regression: stats records were looked up by header NAME, so two columns named "y"
    // both evaluated against the first's stats. The fix keys stats by position: only the
    // genuinely-Integer column is excluded by `type == "Integer"`.
    let wrk = Workdir::new("frequency_stats_filter_duplicate_headers");
    // col 1 "y" = Integer, col 2 "y" = String
    wrk.create(
        "data.csv",
        vec![
            svec!["y", "y"],
            svec!["1", "a"],
            svec!["2", "a"],
            svec!["3", "b"],
        ],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("data.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("frequency");
    cmd.arg("data.csv")
        .args(["--stats-filter", r#"type == "Integer""#]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // Only the String column (col 2: a,a,b) survives; the Integer column (col 1) is excluded.
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["y", "a", "2", "66.66667", "1"],
        svec!["y", "b", "1", "33.33333", "2"],
    ];
    assert_eq!(got, expected);
}

#[test]
#[cfg(feature = "luau")]
fn frequency_no_float_and_stats_filter_compose() {
    // Regression (roborev #3082): --no-float and --stats-filter compose. The stats-filter
    // skip set must stay valid after --no-float removes an EARLIER column. Here A=Float is
    // dropped by --no-float and B=Integer is excluded by --stats-filter, so only C=String
    // survives. With position-based skip indices, the stats filter would have dropped the
    // wrong (shifted) column.
    let wrk = Workdir::new("frequency_no_float_and_stats_filter_compose");
    wrk.create(
        "data.csv",
        vec![
            svec!["A", "B", "C"],
            svec!["1.5", "10", "x"],
            svec!["2.5", "20", "y"],
            svec!["3.5", "20", "y"],
        ],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("data.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("frequency");
    cmd.arg("data.csv")
        .args(["--no-float", "*"])
        .args(["--stats-filter", r#"type == "Integer""#]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // A (Float) dropped by --no-float; B (Integer) excluded by --stats-filter; only C remains.
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["C", "y", "2", "66.66667", "1"],
        svec!["C", "x", "1", "33.33333", "2"],
    ];
    assert_eq!(got, expected);
}

#[test]
#[cfg(feature = "luau")]
fn frequency_stats_filter_type() {
    // Test filtering columns by type
    let wrk = Workdir::new("frequency_stats_filter_type");
    wrk.create(
        "data.csv",
        vec![
            svec!["name", "price", "quantity"],
            svec!["Apple", "1.99", "10"],
            svec!["Banana", "0.99", "25"],
            svec!["Cherry", "3.49", "5"],
        ],
    );

    // First, create the stats cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("data.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.run(&mut stats_cmd);

    // Now run frequency with --stats-filter to exclude Float columns
    let mut cmd = wrk.command("frequency");
    cmd.arg("data.csv")
        .args(["--stats-filter", "type == 'Float'"])
        .args(["--limit", "0"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // Only 'name' and 'quantity' columns should remain (String and Integer)
    // 'price' should be excluded (it's Float)
    assert!(!got.is_empty());
    let fields: HashSet<&str> = got.iter().skip(1).map(|row| row[0].as_str()).collect();
    assert!(fields.contains("name"), "Expected 'name' column");
    assert!(fields.contains("quantity"), "Expected 'quantity' column");
    assert!(
        !fields.contains("price"),
        "Did not expect 'price' (Float) column"
    );
}

#[test]
#[cfg(feature = "luau")]
fn frequency_stats_filter_compound_expression() {
    // Test compound filter expression with and/or
    let wrk = Workdir::new("frequency_stats_filter_compound");
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "category", "status", "count"],
            svec!["1", "A", "active", "10"],
            svec!["2", "A", "", "20"], // status has null
            svec!["3", "B", "active", "10"],
            svec!["4", "B", "pending", "30"],
        ],
    );

    // First, create the stats cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("data.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.run(&mut stats_cmd);

    // Filter: exclude columns where cardinality == rowcount (unique IDs)
    // or nullcount > 0
    let mut cmd = wrk.command("frequency");
    cmd.arg("data.csv")
        .args(["--stats-filter", "cardinality == 4 or nullcount > 0"])
        .args(["--limit", "0"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // 'id' has cardinality 4 (== rowcount), should be excluded
    // 'status' has nullcount > 0 and cardinality 4, should be excluded
    // 'category' has cardinality 2, should remain
    // 'count' has cardinality 3, should remain
    assert!(!got.is_empty());
    let fields: HashSet<&str> = got.iter().skip(1).map(|row| row[0].as_str()).collect();
    assert!(fields.contains("category"), "Expected 'category' column");
    assert!(fields.contains("count"), "Expected 'count' column");
    assert!(
        !fields.contains("id"),
        "Did not expect 'id' column (unique)"
    );
    assert!(
        !fields.contains("status"),
        "Did not expect 'status' column (has nulls)"
    );
}

#[test]
#[cfg(feature = "luau")]
fn frequency_stats_filter_invalid_expression() {
    // Test that invalid filter expressions produce an error
    let wrk = Workdir::new("frequency_stats_filter_invalid");
    wrk.create(
        "data.csv",
        vec![svec!["name", "value"], svec!["A", "1"], svec!["B", "2"]],
    );

    // First, create the stats cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("data.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.run(&mut stats_cmd);

    // Run frequency with an invalid filter expression
    let mut cmd = wrk.command("frequency");
    cmd.arg("data.csv")
        .args(["--stats-filter", "undefined_variable > 0"]);

    wrk.assert_err(&mut cmd);
}

#[test]
#[cfg(feature = "luau")]
fn frequency_stats_filter_cardinality() {
    // Test filtering by cardinality
    let wrk = Workdir::new("frequency_stats_filter_cardinality");
    wrk.create(
        "data.csv",
        vec![
            svec!["category", "subcategory", "item"],
            svec!["A", "a1", "item1"],
            svec!["A", "a1", "item2"],
            svec!["A", "a2", "item3"],
            svec!["B", "b1", "item4"],
            svec!["B", "b2", "item5"],
        ],
    );

    // First, create the stats cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("data.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.run(&mut stats_cmd);

    // Filter: exclude columns with high cardinality (> 4)
    // 'category' has cardinality 2 (A, B)
    // 'subcategory' has cardinality 4 (a1, a2, b1, b2)
    // 'item' has cardinality 5 (all unique), should be excluded
    let mut cmd = wrk.command("frequency");
    cmd.arg("data.csv")
        .args(["--stats-filter", "cardinality > 4"])
        .args(["--limit", "0"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert!(!got.is_empty());
    let fields: HashSet<&str> = got.iter().skip(1).map(|row| row[0].as_str()).collect();
    assert!(fields.contains("category"), "Expected 'category' column");
    assert!(
        fields.contains("subcategory"),
        "Expected 'subcategory' column"
    );
    assert!(
        !fields.contains("item"),
        "Did not expect 'item' column (high cardinality)"
    );
}

// Tests for --null-sorted flag

#[test]
fn frequency_null_at_end_default() {
    // By default, NULL should be placed at the end of the frequency table
    let wrk = Workdir::new("frequency_null_at_end_default");
    let rows = vec![
        svec!["col"],
        svec!["a"],
        svec!["a"],
        svec!["a"],
        svec!["b"],
        svec!["b"],
        svec![""], // NULL - appears twice, same count as 'b'
        svec![""],
    ];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv").args(["--limit", "0"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // The last row (excluding header) should be NULL
    let last_row = got.last().unwrap();
    assert_eq!(
        last_row[1], "(NULL)",
        "NULL should be at the end by default"
    );
}

#[test]
fn frequency_null_sorted() {
    // With --null-sorted, NULL should be sorted with other values by count
    let wrk = Workdir::new("frequency_null_sorted");
    let rows = vec![
        svec!["col"],
        svec!["a"],
        svec!["b"],
        svec!["b"],
        svec![""], // NULL - appears 3 times, most frequent
        svec![""],
        svec![""],
    ];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .arg("--null-sorted")
        .arg("--pct-nulls"); // Include NULLs in percentage/rank to test sorting behavior

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // With --null-sorted and descending order (default), NULL (3) should come first (rank 1)
    // then b (2), then a (1)
    assert_eq!(
        got[1][1], "(NULL)",
        "NULL should be first when --null-sorted and most frequent"
    );
    assert_eq!(got[1][4], "1", "NULL should have rank 1");
}

#[test]
fn frequency_other_before_null_at_end() {
    // When both Other and NULL are at the end (default), Other should appear before NULL
    // NULL must be frequent enough to be in top N (not absorbed into Other)
    let wrk = Workdir::new("frequency_other_before_null_at_end");
    let rows = vec![
        svec!["col"],
        svec!["a"],
        svec!["a"],
        svec!["a"],
        svec!["a"],
        svec!["b"],
        svec!["c"],
        svec!["d"],
        svec![""], // NULL - appears twice to be in top 2
        svec![""],
    ];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "2"]) // Top 2: a (4) and NULL (2), rest to Other
        .arg("--pct-nulls"); // Include NULLs in percentage/rank

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // Expected order: a (most frequent), Other (b, c, d = 3 count), NULL (2)
    // "a" should be first (rank 1)
    assert_eq!(got[1][1], "a", "Most frequent value should be first");
    // "Other" should be second (has count 3, more than NULL's 2)
    assert!(
        got[2][1].starts_with("Other"),
        "Other should be second (count 3)"
    );
    // NULL should be last
    assert_eq!(got[3][1], "(NULL)", "NULL should be last");
}

#[test]
fn frequency_null_sorted_other_sorted() {
    // With both --null-sorted and --other-sorted, natural sort order by count
    let wrk = Workdir::new("frequency_null_sorted_other_sorted");
    let rows = vec![
        svec!["col"],
        svec!["a"],
        svec!["a"],
        svec!["a"],
        svec!["b"],
        svec!["c"],
        svec!["d"],
        svec![""], // NULL - appears twice
        svec![""],
    ];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "2"])
        .arg("--null-sorted")
        .arg("--other-sorted");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // NULL is set aside before --limit, so the top 2 are a (3) and b (1, first by value of the
    // b/c/d tie), and Other holds c + d (2). Everything sorts by count descending: Other ties
    // NULL at 2 and goes after it by value ("(" < "O"). Until #4724, CSV ignored --other-sorted
    // and always put Other last.
    let values: Vec<&str> = got.iter().skip(1).map(|r| r[1].as_str()).collect();
    assert_eq!(values, vec!["a", "(NULL)", "Other (2)", "b"]);
}

// #4724: CSV ignored --other-sorted (Other always last) while JSON sorted it by count through
// a JSON-only re-sort. Both now share one placement: Other by count, NULL last unless
// --null-sorted. Other (12) outranks a (10); NULL (9) sits between a and b only with --null-sorted.
#[test]
fn frequency_other_sorted_csv_matches_json() {
    let wrk = Workdir::new("frequency_other_sorted_csv_matches_json");
    let mut rows = vec![svec!["v", "w"]];
    let mut push = |v: &str, n: usize| {
        for _ in 0..n {
            rows.push(vec![v.to_string(), "1".to_string()]);
        }
    };
    push("a", 10);
    push("b", 8);
    for i in 0..12 {
        push(&format!("x{i}"), 1);
    }
    push("", 9);
    wrk.create("in.csv", rows);

    let cases: [(&[&str], &[&str]); 4] = [
        (&[], &["a", "b", "Other (12)", "(NULL)"]),
        (&["--other-sorted"], &["Other (12)", "a", "b", "(NULL)"]),
        (
            &["--other-sorted", "--null-sorted"],
            &["Other (12)", "a", "(NULL)", "b"],
        ),
        (
            &["--other-sorted", "--asc"],
            &["x0", "x1", "Other (12)", "(NULL)"],
        ),
    ];
    for weighted in [false, true] {
        for (flags, expected) in cases {
            let run = |json: bool| {
                let mut cmd = wrk.command("frequency");
                cmd.arg("in.csv")
                    .args(["-s", "v", "--limit", "2"])
                    .args(flags);
                if weighted {
                    cmd.args(["--weight", "w"]);
                }
                if json {
                    cmd.arg("--json");
                    let v: Value = serde_json::from_str(&wrk.stdout::<String>(&mut cmd)).unwrap();
                    v["fields"][0]["frequencies"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|f| f["value"].as_str().unwrap().to_string())
                        .collect::<Vec<_>>()
                } else {
                    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
                    got.into_iter().skip(1).map(|r| r[1].clone()).collect()
                }
            };
            let ctx = format!("weighted={weighted} flags={flags:?}");
            assert_eq!(run(false), expected, "CSV {ctx}");
            assert_eq!(run(true), expected, "JSON {ctx}");
        }
    }
}

// Weighted --other-sorted must compare Other with tolerance: A = 7.35 + 0.55 =
// 7.8999999999999995, while Other = total - shown = 7.900000000000001 in every summation order
// (both are 7.9 exactly). As a tie, it is broken by value, so "A" goes first; a raw f64 compare
// put Other first, and on inputs whose Other lands on either side it flipped run to run.
#[test]
fn frequency_weight_other_sorted_ties_with_tolerance() {
    let wrk = Workdir::new("frequency_weight_other_sorted_ties_with_tolerance");
    let rows = vec![
        svec!["v", "w"],
        svec!["A", "7.35"],
        svec!["A", "0.55"],
        svec!["b", "4.45"],
        svec!["c", "3.45"],
    ];
    wrk.create("in.csv", rows);
    for json in [false, true] {
        let mut cmd = wrk.command("frequency");
        cmd.arg("in.csv")
            .args(["--weight", "w"])
            .args(["--limit", "1"])
            .arg("--other-sorted");
        let values: Vec<String> = if json {
            cmd.arg("--json");
            let v: Value = serde_json::from_str(&wrk.stdout::<String>(&mut cmd)).unwrap();
            v["fields"][0]["frequencies"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| f["value"].as_str().unwrap().to_string())
                .collect()
        } else {
            let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
            got.into_iter().skip(1).map(|r| r[1].clone()).collect()
        };
        assert_eq!(values, vec!["A", "Other (2)"], "json={json}");
    }
}

#[test]
fn frequency_null_sorted_asc() {
    // With --null-sorted and --asc, NULL should be sorted in ascending order
    let wrk = Workdir::new("frequency_null_sorted_asc");
    let rows = vec![
        svec!["col"],
        svec!["a"],
        svec!["a"],
        svec!["a"],
        svec!["b"],
        svec![""], // NULL - appears once, least frequent
    ];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .arg("--null-sorted")
        .arg("--asc")
        .arg("--pct-nulls"); // Include NULLs in percentage/rank to test sorting behavior

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // With --asc, least frequent first: NULL (1), b (1), a (3)
    // NULL and b are tied with count 1, so they're sorted alphabetically
    // "(NULL)" < "b" alphabetically
    assert_eq!(
        got[1][1], "(NULL)",
        "NULL should be first in ascending order (tied with b)"
    );
}

#[test]
fn frequency_no_nulls_with_null_sorted() {
    // With --no-nulls, --null-sorted has no effect since NULL is excluded
    let wrk = Workdir::new("frequency_no_nulls_with_null_sorted");
    let rows = vec![
        svec!["col"],
        svec!["a"],
        svec!["a"],
        svec!["b"],
        svec![""], // NULL - should be excluded
    ];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .arg("--null-sorted")
        .arg("--no-nulls");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // NULL should not appear at all
    let has_null = got.iter().any(|r| r.len() > 1 && r[1] == "(NULL)");
    assert!(!has_null, "NULL should not appear when --no-nulls is set");
}

#[test]
fn frequency_json_null_sorted() {
    // JSON output should respect --null-sorted flag
    let wrk = Workdir::new("frequency_json_null_sorted");
    let rows = vec![
        svec!["col"],
        svec!["a"],
        svec![""], // NULL - appears twice, most frequent
        svec![""],
    ];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .arg("--null-sorted")
        .arg("--json");

    let got: String = wrk.stdout(&mut cmd);
    let json: serde_json::Value = serde_json::from_str(&got).unwrap();
    let frequencies = json["fields"][0]["frequencies"].as_array().unwrap();
    // With --null-sorted and descending order, NULL (2) should come first
    assert_eq!(
        frequencies[0]["value"].as_str().unwrap(),
        "(NULL)",
        "NULL should be first in JSON output when --null-sorted"
    );
}

#[test]
fn frequency_weight_null_sorted() {
    // Weighted frequencies should respect --null-sorted flag
    let wrk = Workdir::new("frequency_weight_null_sorted");
    let rows = vec![
        svec!["col", "weight"],
        svec!["a", "1.0"],
        svec!["a", "1.0"], // 'a' appears twice with total weight 2
        svec!["", "5.0"],  // NULL with high weight
        svec!["b", "2.0"],
    ];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--select", "col"])
        .args(["--weight", "weight"])
        .arg("--null-sorted");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // With --null-sorted and descending order, NULL (weight 5) should come first
    assert_eq!(
        got[1][1], "(NULL)",
        "NULL should be first when --null-sorted with high weight"
    );
}

#[test]
fn frequency_weight_null_sorted_ties_desc() {
    // Weighted frequencies: null has the same weight as another value (descending)
    let wrk = Workdir::new("frequency_weight_null_sorted_ties_desc");
    let rows = vec![
        svec!["col", "weight"],
        svec!["a", "3.0"],
        svec!["a", "2.0"], // a total weight = 5.0
        svec!["", "5.0"],  // NULL weight = 5.0 (tied with a)
        svec!["b", "1.0"],
    ];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--select", "col"])
        .args(["--weight", "weight"])
        .arg("--null-sorted");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // Descending order: a (5.0) and NULL (5.0) are tied, then b (1.0)
    // NULL should be inserted at the correct position among tied entries
    let null_pos = got
        .iter()
        .position(|r| r.len() > 1 && r[1] == "(NULL)")
        .expect("NULL should be present");
    // partition_point with >= places null after entries with equal weight in desc order
    assert_eq!(
        null_pos, 2,
        "NULL should be placed after a (tied at weight 5.0) in descending order, got position \
         {null_pos}"
    );
}

#[test]
fn frequency_weight_null_sorted_ties_asc() {
    // Weighted frequencies: null has the same weight as another value (ascending)
    let wrk = Workdir::new("frequency_weight_null_sorted_ties_asc");
    let rows = vec![
        svec!["col", "weight"],
        svec!["a", "3.0"],
        svec!["a", "2.0"], // a total weight = 5.0
        svec!["", "5.0"],  // NULL weight = 5.0 (tied with a)
        svec!["b", "1.0"],
    ];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--select", "col"])
        .args(["--weight", "weight"])
        .arg("--null-sorted")
        .arg("--asc");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // Ascending order: b (1.0), then a (5.0) and NULL (5.0) tied
    // b should be first, then the tied entries
    assert_eq!(
        got[1][1], "b",
        "b should be first in ascending order (weight 1.0)"
    );
    let null_pos = got
        .iter()
        .position(|r| r.len() > 1 && r[1] == "(NULL)")
        .expect("NULL should be present");
    // partition_point with < places null before entries with equal weight in asc order
    assert_eq!(
        null_pos, 2,
        "NULL should be placed before a (tied at weight 5.0) in ascending order, got position \
         {null_pos}"
    );
}

#[test]
fn frequency_null_sorted_ties_desc() {
    // Unweighted frequencies: null has the same count as another value (descending)
    let wrk = Workdir::new("frequency_null_sorted_ties_desc");
    let rows = vec![
        svec!["col"],
        svec!["a"],
        svec!["a"],
        svec!["b"],
        svec!["b"],
        svec![""], // NULL count = 2, tied with a and b
        svec![""],
    ];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .arg("--null-sorted");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // All three have count 2, so they're all tied
    // partition_point with >= places null after all entries with equal count in desc order
    let null_pos = got
        .iter()
        .position(|r| r.len() > 1 && r[1] == "(NULL)")
        .expect("NULL should be present");
    assert_eq!(
        null_pos, 3,
        "NULL should be placed after all tied entries in descending order, got position {null_pos}"
    );
}

#[test]
fn frequency_null_sorted_ties_asc() {
    // Unweighted frequencies: null has the same count as another value (ascending)
    let wrk = Workdir::new("frequency_null_sorted_ties_asc");
    let rows = vec![
        svec!["col"],
        svec!["a"],
        svec!["a"],
        svec!["b"],
        svec!["b"],
        svec![""], // NULL count = 2, tied with a and b
        svec![""],
    ];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .arg("--null-sorted")
        .arg("--asc");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // All three have count 2, so they're all tied
    // partition_point with < places null before all entries with equal count in asc order
    let null_pos = got
        .iter()
        .position(|r| r.len() > 1 && r[1] == "(NULL)")
        .expect("NULL should be present");
    assert_eq!(
        null_pos, 1,
        "NULL should be placed before all tied entries in ascending order, got position {null_pos}"
    );
}

#[test]
fn frequency_custom_null_text_sorted() {
    // Custom null text should work with --null-sorted
    let wrk = Workdir::new("frequency_custom_null_text_sorted");
    let rows = vec![
        svec!["col"],
        svec!["a"],
        svec![""], // NULL - appears twice
        svec![""],
    ];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--null-text", "MISSING"])
        .arg("--null-sorted");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // With --null-sorted and descending order, NULL (2) should come first
    assert_eq!(
        got[1][1], "MISSING",
        "Custom null text should be first when --null-sorted"
    );
}

// Tests for --no-other and --null-text <NONE> consistency (issue #3341)

#[test]
fn frequency_no_other_flag() {
    // --no-other should exclude the "Other" category (equivalent to --other-text "<NONE>")
    let wrk = Workdir::new("frequency_no_other_flag");
    let rows = vec![
        svec!["col"],
        svec!["a"],
        svec!["a"],
        svec!["a"],
        svec!["b"],
        svec!["c"],
        svec!["d"],
    ];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv").args(["--limit", "1"]).arg("--no-other");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // With --no-other, only "a" should appear (no "Other" category)
    assert_eq!(got.len(), 2, "Should only have header and one data row");
    assert_eq!(got[1][1], "a", "Only 'a' should appear");
    // Verify "Other" is not in the output
    let has_other = got.iter().any(|r| r.len() > 1 && r[1].starts_with("Other"));
    assert!(
        !has_other,
        "Other category should not appear with --no-other"
    );
}

#[test]
fn frequency_no_other_equivalent_to_other_text_none() {
    // --no-other should produce the same result as --other-text "<NONE>"
    let wrk = Workdir::new("frequency_no_other_equivalent");
    let rows = vec![svec!["col"], svec!["a"], svec!["a"], svec!["b"], svec!["c"]];
    wrk.create("in.csv", rows);

    // Run with --no-other
    let mut cmd1 = wrk.command("frequency");
    cmd1.arg("in.csv").args(["--limit", "1"]).arg("--no-other");
    let got1: Vec<Vec<String>> = wrk.read_stdout(&mut cmd1);

    // Run with --other-text "<NONE>"
    let mut cmd_2 = wrk.command("frequency");
    cmd_2
        .arg("in.csv")
        .args(["--limit", "1"])
        .args(["--other-text", "<NONE>"]);
    let got2: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_2);

    // Results should be identical
    assert_eq!(
        got1, got2,
        "--no-other should be equivalent to --other-text '<NONE>'"
    );
}

#[test]
fn frequency_null_text_none() {
    // --null-text "<NONE>" should exclude NULL values (equivalent to --no-nulls)
    let wrk = Workdir::new("frequency_null_text_none");
    let rows = vec![
        svec!["col", "other"],
        svec!["a", "x"],
        svec!["a", "x"],
        svec!["", "x"], // NULL value
        svec!["b", "x"],
    ];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--select", "col"])
        .args(["--null-text", "<NONE>"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // NULL should not appear in the output
    let has_null = got.iter().any(|r| r.len() > 1 && r[1] == "(NULL)");
    assert!(
        !has_null,
        "NULL should not appear with --null-text '<NONE>'"
    );
    // Should only have "a" and "b"
    let values: Vec<&str> = got.iter().skip(1).map(|r| r[1].as_str()).collect();
    assert!(values.contains(&"a"), "Should contain 'a'");
    assert!(values.contains(&"b"), "Should contain 'b'");
}

#[test]
fn frequency_null_text_none_equivalent_to_no_nulls() {
    // --null-text "<NONE>" should produce the same result as --no-nulls
    let wrk = Workdir::new("frequency_null_text_none_equivalent");
    let rows = vec![
        svec!["col", "other"],
        svec!["a", "x"],
        svec!["", "x"], // NULL value
        svec!["b", "x"],
    ];
    wrk.create("in.csv", rows);

    // Run with --null-text "<NONE>"
    let mut cmd1 = wrk.command("frequency");
    cmd1.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--select", "col"])
        .args(["--null-text", "<NONE>"]);
    let got1: Vec<Vec<String>> = wrk.read_stdout(&mut cmd1);

    // Run with --no-nulls
    let mut cmd_2 = wrk.command("frequency");
    cmd_2
        .arg("in.csv")
        .args(["--limit", "0"])
        .args(["--select", "col"])
        .arg("--no-nulls");
    let got2: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_2);

    // Results should be identical
    assert_eq!(
        got1, got2,
        "--null-text '<NONE>' should be equivalent to --no-nulls"
    );
}

#[test]
fn frequency_no_other_with_no_nulls() {
    // Both --no-other and --no-nulls should work together
    let wrk = Workdir::new("frequency_no_other_with_no_nulls");
    let rows = vec![
        svec!["col", "other"],
        svec!["a", "x"],
        svec!["a", "x"],
        svec!["a", "x"],
        svec!["", "x"], // NULL value
        svec!["b", "x"],
        svec!["c", "x"],
    ];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "1"])
        .args(["--select", "col"])
        .arg("--no-other")
        .arg("--no-nulls");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // Should only have "a" (most frequent), no "Other", no NULL
    assert_eq!(got.len(), 2, "Should only have header and one data row");
    assert_eq!(got[1][1], "a", "Only 'a' should appear");
}

#[test]
fn frequency_pct_nulls_default() {
    // Default behavior: NULLs excluded from percentage denominator
    // NULL entries should have empty percentage and rank
    let wrk = Workdir::new("frequency_pct_nulls_default");
    let rows = vec![
        svec!["h1"],
        svec!["a"],
        svec!["a"],
        svec!["a"],
        svec!["a"],
        svec!["b"],
        svec![""], // NULL - this should have empty pct and rank
    ];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv").args(["--limit", "0"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    // Total = 6, NULL count = 1, non-NULL total = 5
    // a: 4/5 = 80%, b: 1/5 = 20%, (NULL): empty%, empty rank
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["h1", "(NULL)", "1", "", ""], // NULL has empty percentage and rank
        svec!["h1", "a", "4", "80", "1"],
        svec!["h1", "b", "1", "20", "2"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_pct_nulls_enabled() {
    // With --pct-nulls: original behavior, NULLs included in percentage calculation
    let wrk = Workdir::new("frequency_pct_nulls_enabled");
    let rows = vec![
        svec!["h1"],
        svec!["a"],
        svec!["a"],
        svec!["a"],
        svec!["a"],
        svec!["b"],
        svec![""], // NULL
    ];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv").args(["--limit", "0"]).arg("--pct-nulls");

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    // Total = 6, all included in percentage
    // a: 4/6 = 66.67%, b: 1/6 = 16.67%, (NULL): 1/6 = 16.67%
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["h1", "(NULL)", "1", "16.66667", "2"],
        svec!["h1", "a", "4", "66.66667", "1"],
        svec!["h1", "b", "1", "16.66667", "2"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_pct_nulls_sparse_data() {
    // Many NULLs - verify NULL doesn't dominate percentages
    let wrk = Workdir::new("frequency_pct_nulls_sparse_data");
    let rows = vec![
        svec!["h1"],
        svec!["a"],
        svec!["a"],
        svec![""], // NULL
        svec![""], // NULL
        svec![""], // NULL
        svec![""], // NULL
        svec!["b"],
    ];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv").args(["--limit", "0"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort_unstable();
    // Total = 7, NULL count = 4, non-NULL total = 3
    // a: 2/3 = 66.67%, b: 1/3 = 33.33%, (NULL): empty%
    // Without --pct-nulls, percentages are calculated excluding NULLs
    // Now since percentages are "valid percentages" (of non-null values),
    // the sum of non-NULL percentages = 100%
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        // NULL sorted at end with empty pct/rank, but when sorted alphabetically
        // "(NULL)" comes before "a" and "b"
        svec!["h1", "(NULL)", "4", "", ""],
        svec!["h1", "a", "2", "66.66667", "1"],
        svec!["h1", "b", "1", "33.33333", "2"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_pct_nulls_all_nulls() {
    // All NULL column - all percentages should be empty
    let wrk = Workdir::new("frequency_pct_nulls_all_nulls");
    let rows = vec![svec!["h1"], svec![""], svec![""], svec![""]];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv").args(["--limit", "0"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // All values are NULL, so non-NULL total = 0
    // (NULL) should have count but empty percentage
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["h1", "(NULL)", "3", "", ""],
    ];
    assert_eq!(got, expected);
}

#[test]
fn frequency_pct_nulls_json() {
    // Verify JSON outputs null for percentage/rank when --pct-nulls is false
    let wrk = Workdir::new("frequency_pct_nulls_json");
    let rows = vec![
        svec!["h1"],
        svec!["a"],
        svec!["a"],
        svec!["b"],
        svec![""], // NULL
    ];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv").args(["--limit", "0"]).arg("--json");

    let got: String = wrk.stdout(&mut cmd);
    let json: Value = serde_json::from_str(&got).unwrap();

    // Check that the NULL entry doesn't have percentage and rank fields
    let frequencies = json["fields"][0]["frequencies"].as_array().unwrap();
    let null_entry = frequencies
        .iter()
        .find(|f| f["value"].as_str() == Some("(NULL)"))
        .unwrap();

    // With skip_serializing_if, the fields should not be present
    assert!(
        null_entry.get("percentage").is_none(),
        "NULL entry should not have percentage field in JSON"
    );
    assert!(
        null_entry.get("rank").is_none(),
        "NULL entry should not have rank field in JSON"
    );

    // Non-NULL entries should have percentage and rank
    let a_entry = frequencies
        .iter()
        .find(|f| f["value"].as_str() == Some("a"))
        .unwrap();
    assert!(
        a_entry.get("percentage").is_some(),
        "Non-NULL entry should have percentage field"
    );
    assert!(
        a_entry.get("rank").is_some(),
        "Non-NULL entry should have rank field"
    );
}

#[test]
fn frequency_pct_nulls_with_no_nulls() {
    // --pct-nulls should have no effect when --no-nulls is set
    let wrk = Workdir::new("frequency_pct_nulls_with_no_nulls");
    let rows = vec![
        svec!["h1"],
        svec!["a"],
        svec!["a"],
        svec!["b"],
        svec![""], // NULL
    ];
    wrk.create("in.csv", rows);

    // Run with just --no-nulls
    let mut cmd1 = wrk.command("frequency");
    cmd1.arg("in.csv").args(["--limit", "0"]).arg("--no-nulls");
    let got1: Vec<Vec<String>> = wrk.read_stdout(&mut cmd1);

    // Run with both --no-nulls and --pct-nulls
    let mut cmd_2 = wrk.command("frequency");
    cmd_2
        .arg("in.csv")
        .args(["--limit", "0"])
        .arg("--no-nulls")
        .arg("--pct-nulls");
    let got2: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_2);

    // Results should be identical (--pct-nulls has no effect when --no-nulls is set)
    assert_eq!(
        got1, got2,
        "--pct-nulls should have no effect when --no-nulls is set"
    );
}

#[test]
fn frequency_pct_nulls_with_limit() {
    // Verify "Other" category percentage is correct with --pct-nulls=false
    // Use multi-column CSV to ensure NULL is properly detected (single-column trailing
    // empty lines are treated as EOF by the CSV parser)
    let wrk = Workdir::new("frequency_pct_nulls_with_limit");
    let rows = vec![
        svec!["h1", "h2"],
        svec!["a", "1"],
        svec!["a", "2"],
        svec!["a", "3"],
        svec!["b", "4"],
        svec!["c", "5"],
        svec!["d", "6"],
        svec!["", "7"], // NULL in h1
    ];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv").args(["--select", "h1", "--limit", "1"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    // Total = 7 records: a(3), b(1), c(1), d(1), NULL(1)
    // Non-NULL total = 6
    // With --limit 1: a(3) is top value
    // Other(3) = b+c+d = 3 unique values, 3 total count
    // NULL(1) has empty percentage and rank
    //
    // Percentages (denominator = 6 non-NULL):
    // a: 3/6 = 50%
    // Other: 100 - 50 = 50% (this represents b+c+d = 3/6 = 50%)
    // NULL: empty (excluded from percentage calculation)

    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["h1", "a", "3", "50", "1"],
        svec!["h1", "Other (3)", "3", "50", "0"],
        svec!["h1", "(NULL)", "1", "", ""],
    ];
    assert_eq!(got, expected);
}

// ============================================================
// --frequency-jsonl tests
// ============================================================

#[test]
fn frequency_jsonl_basic() {
    let wrk = Workdir::new("frequency_jsonl_basic");
    let rows = vec![
        svec!["name", "color"],
        svec!["Alice", "red"],
        svec!["Bob", "blue"],
        svec!["Alice", "red"],
        svec!["Charlie", "red"],
        svec!["Bob", "green"],
    ];
    wrk.create("in.csv", rows);

    // Create stats cache first (required for cardinality info)
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv").arg("--frequency-jsonl");

    wrk.assert_success(&mut cmd);

    // Verify frequency cache file was created
    let cache_path = wrk.path("in.freq.csv.data.jsonl");
    assert!(cache_path.exists(), "Frequency cache file should exist");

    // Parse and validate the frequency cache contents
    let fields = decode_cache_fields(&cache_path);
    assert_eq!(fields.len(), 2, "Should have one entry per column");

    // First entry (name column)
    assert_eq!(fields[0]["field"], "name");
    assert_eq!(fields[0]["cardinality"], 3);
    let freqs = fields[0]["frequencies"].as_array().unwrap();
    assert_eq!(freqs.len(), 3); // Alice(2), Bob(2), Charlie(1)

    // Second entry (color column)
    assert_eq!(fields[1]["field"], "color");
    assert_eq!(fields[1]["cardinality"], 3);
    let freqs = fields[1]["frequencies"].as_array().unwrap();
    assert_eq!(freqs.len(), 3); // red(3), blue(1), green(1)

    // Check that red has the highest count
    assert_eq!(freqs[0]["value"], "red");
    assert_eq!(freqs[0]["count"], 3);
    assert!((freqs[0]["percentage"].as_f64().unwrap() - 60.0).abs() < 0.01);
}

#[test]
fn frequency_jsonl_cache_all_unique() {
    let wrk = Workdir::new("frequency_jsonl_cache_all_unique");
    let rows = vec![
        svec!["id", "value"],
        svec!["1", "a"],
        svec!["2", "b"],
        svec!["3", "c"],
        svec!["4", "d"],
        svec!["5", "e"],
    ];
    wrk.create("in.csv", rows);

    // Create stats cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv").arg("--frequency-jsonl");

    wrk.assert_success(&mut cmd);

    let cache_path = wrk.path("in.freq.csv.data.jsonl");
    let fields = decode_cache_fields(&cache_path);

    // First entry (id column - all unique)
    assert_eq!(fields[0]["field"], "id");
    assert_eq!(fields[0]["cardinality"], 5);
    let freqs = fields[0]["frequencies"].as_array().unwrap();
    assert_eq!(
        freqs.len(),
        1,
        "ALL_UNIQUE should have single sentinel entry"
    );
    assert_eq!(freqs[0]["value"], "<ALL_UNIQUE>");
    assert_eq!(freqs[0]["count"], 5);
    assert_eq!(freqs[0]["percentage"], 100.0);

    // value column is also all unique
    assert_eq!(fields[1]["field"], "value");
    let freqs = fields[1]["frequencies"].as_array().unwrap();
    assert_eq!(freqs.len(), 1);
    assert_eq!(freqs[0]["value"], "<ALL_UNIQUE>");
}

#[test]
fn frequency_jsonl_high_cardinality() {
    let wrk = Workdir::new("frequency_jsonl_high_cardinality");

    // Create dataset with 20 rows where one column has 19 unique values (95% of rowcount)
    let mut rows = vec![svec!["id", "category"]];
    for i in 1..=20 {
        rows.push(vec![
            format!("item_{i}"),
            format!("cat_{}", if i <= 19 { i } else { 1 }),
        ]);
    }
    wrk.create("in.csv", rows);

    // Create stats cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    // Use a low threshold to trigger HIGH_CARDINALITY
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .arg("--frequency-jsonl")
        .args(["--high-card-threshold", "10"])
        .args(["--high-card-pct", "50"]);

    wrk.assert_success(&mut cmd);

    let cache_path = wrk.path("in.freq.csv.data.jsonl");
    let fields = decode_cache_fields(&cache_path);

    // id column (cardinality=20 == rowcount) should be ALL_UNIQUE
    assert_eq!(fields[0]["field"], "id");
    let freqs = fields[0]["frequencies"].as_array().unwrap();
    assert_eq!(freqs[0]["value"], "<ALL_UNIQUE>");

    // category column (cardinality=19 > effective_threshold=min(10, 50%*20=10)=10) →
    // HIGH_CARDINALITY
    assert_eq!(fields[1]["field"], "category");
    assert_eq!(fields[1]["cardinality"], 19);
    let freqs = fields[1]["frequencies"].as_array().unwrap();
    assert_eq!(
        freqs.len(),
        1,
        "HIGH_CARDINALITY should have single sentinel entry"
    );
    assert_eq!(freqs[0]["value"], "<HIGH_CARDINALITY>");
    assert_eq!(freqs[0]["count"], 20);
    assert_eq!(freqs[0]["percentage"], 100.0);
}

#[test]
fn frequency_jsonl_custom_thresholds() {
    let wrk = Workdir::new("frequency_jsonl_custom_thresholds");

    // Create dataset: 10 rows, category has cardinality 8
    let mut rows = vec![svec!["id", "category"]];
    for i in 1..=10 {
        rows.push(vec![
            format!("{i}"),
            format!("cat_{}", if i <= 8 { i } else { 1 }),
        ]);
    }
    wrk.create("in.csv", rows);

    // Create stats cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    // With high thresholds (default), category should NOT be HIGH_CARDINALITY
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv").arg("--frequency-jsonl");
    wrk.assert_success(&mut cmd);

    let cache_path = wrk.path("in.freq.csv.data.jsonl");
    let fields = decode_cache_fields(&cache_path);

    let freqs = fields[1]["frequencies"].as_array().unwrap();
    assert!(
        freqs.len() > 1,
        "With default thresholds, category should have full frequency data"
    );

    // With low threshold (5), category (cardinality=8 > 5) should be HIGH_CARDINALITY
    let mut cmd_2 = wrk.command("frequency");
    cmd_2
        .arg("in.csv")
        .arg("--frequency-jsonl")
        .args(["--high-card-threshold", "5"]);
    wrk.assert_success(&mut cmd_2);

    let fields2 = decode_cache_fields(&cache_path);

    let freqs2 = fields2[1]["frequencies"].as_array().unwrap();
    assert_eq!(
        freqs2.len(),
        1,
        "With low threshold, should be HIGH_CARDINALITY"
    );
    assert_eq!(freqs2[0]["value"], "<HIGH_CARDINALITY>");
}

#[test]
fn frequency_jsonl_normal_output_unchanged() {
    // Verify that stdout output is the same whether or not --frequency-jsonl is set
    let wrk = Workdir::new("frequency_jsonl_normal_output_unchanged");
    let rows = vec![
        svec!["h1", "h2"],
        svec!["a", "x"],
        svec!["b", "y"],
        svec!["a", "x"],
    ];
    wrk.create("in.csv", rows);

    // Create stats cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    // Run without --frequency-jsonl
    let mut cmd1 = wrk.command("frequency");
    cmd1.arg("in.csv");
    let got1: Vec<Vec<String>> = wrk.read_stdout(&mut cmd1);

    // Run with --frequency-jsonl
    let mut cmd_2 = wrk.command("frequency");
    cmd_2.arg("in.csv").arg("--frequency-jsonl");
    let got2: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_2);

    assert_eq!(
        got1, got2,
        "stdout output should be identical with or without --frequency-jsonl"
    );
}

#[test]
fn frequency_jsonl_cache_write_no_headers() {
    let wrk = Workdir::new("frequency_jsonl_cache_write_no_headers");
    let rows = vec![
        svec!["Alice", "red"],
        svec!["Bob", "blue"],
        svec!["Alice", "red"],
    ];
    wrk.create("in.csv", rows);

    // Create stats cache (with --no-headers)
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl")
        .arg("--no-headers");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .arg("--frequency-jsonl")
        .arg("--no-headers");

    wrk.assert_success(&mut cmd);

    // Verify frequency cache file was created
    let cache_path = wrk.path("in.freq.csv.data.jsonl");
    assert!(cache_path.exists(), "Frequency cache file should exist");

    let fields = decode_cache_fields(&cache_path);
    assert_eq!(fields.len(), 2, "Should have one entry per column");

    // With --no-headers, field names should be 1-based indices
    assert_eq!(fields[0]["field"], "1");
    assert_eq!(fields[1]["field"], "2");
}

#[test]
fn frequency_jsonl_empty_file() {
    let wrk = Workdir::new("frequency_jsonl_empty_file");
    // Create a file with only headers, no data rows
    let rows = vec![svec!["h1", "h2"]];
    wrk.create("in.csv", rows);

    // Create stats cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv").arg("--frequency-jsonl");

    wrk.assert_success(&mut cmd);

    // Verify that no cache file was created for empty data
    let cache_path = wrk.path("in.freq.csv.data.jsonl");
    assert!(
        !cache_path.exists(),
        "Frequency cache file should not be created when row count is 0"
    );
}

#[test]
fn frequency_jsonl_high_card_pct_invalid() {
    // --high-card-pct of 0 should error
    let wrk = Workdir::new("frequency_jsonl_high_card_pct_zero");
    let rows = vec![svec!["h1"], svec!["a"], svec!["b"]];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .arg("--frequency-jsonl")
        .args(["--high-card-pct", "0"]);

    wrk.assert_err(&mut cmd);
}

#[test]
fn frequency_jsonl_high_card_pct_over_100() {
    // --high-card-pct > 100 should error
    let wrk = Workdir::new("frequency_jsonl_high_card_pct_over_100");
    let rows = vec![svec!["h1"], svec!["a"], svec!["b"]];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .arg("--frequency-jsonl")
        .args(["--high-card-pct", "101"]);

    wrk.assert_err(&mut cmd);
}

#[test]
fn frequency_jsonl_high_card_at_threshold() {
    // Test cardinality exactly at the threshold boundary
    let wrk = Workdir::new("frequency_jsonl_high_card_at_threshold");

    // Create dataset: 10 rows, category has cardinality exactly 5
    let mut rows = vec![svec!["id", "category"]];
    for i in 1..=10 {
        rows.push(vec![
            format!("{i}"),
            format!("cat_{}", if i <= 5 { i } else { i - 5 }),
        ]);
    }
    wrk.create("in.csv", rows);

    // Create stats cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    // Set threshold exactly at cardinality (5) - should NOT be HIGH_CARDINALITY
    // because the condition is cardinality > threshold (strictly greater)
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .arg("--frequency-jsonl")
        .args(["--high-card-threshold", "5"]);
    wrk.assert_success(&mut cmd);

    let cache_path = wrk.path("in.freq.csv.data.jsonl");
    let fields = decode_cache_fields(&cache_path);

    assert_eq!(fields[1]["field"], "category");
    let freqs = fields[1]["frequencies"].as_array().unwrap();
    // cardinality 5 == threshold 5, so NOT high cardinality (strictly greater required)
    assert!(
        freqs.len() > 1,
        "Cardinality at threshold should have full frequency data, not HIGH_CARDINALITY"
    );

    // Set threshold to 4 - cardinality 5 > 4, so should be HIGH_CARDINALITY
    let mut cmd_2 = wrk.command("frequency");
    cmd_2
        .arg("in.csv")
        .arg("--frequency-jsonl")
        .args(["--high-card-threshold", "4"]);
    wrk.assert_success(&mut cmd_2);

    let fields2 = decode_cache_fields(&cache_path);

    let freqs2 = fields2[1]["frequencies"].as_array().unwrap();
    assert_eq!(
        freqs2.len(),
        1,
        "Cardinality above threshold should be HIGH_CARDINALITY"
    );
    assert_eq!(freqs2[0]["value"], "<HIGH_CARDINALITY>");
}

#[test]
fn frequency_jsonl_no_stats_cache() {
    // When QSV_STATSCACHE_MODE=none, the stats cache is completely bypassed.
    // Without cardinality info, FREQ_ROW_COUNT is never set (defaults to 0),
    // so write_frequency_jsonl skips writing the cache file entirely.
    let wrk = Workdir::new("frequency_jsonl_no_stats_cache");
    let rows = vec![
        svec!["id", "color"],
        svec!["1", "red"],
        svec!["2", "blue"],
        svec!["3", "red"],
    ];
    wrk.create("in.csv", rows);

    // Deliberately do NOT create a stats cache; disable auto mode
    let mut cmd = wrk.command("frequency");
    cmd.env("QSV_STATSCACHE_MODE", "none");
    cmd.arg("in.csv").arg("--frequency-jsonl");
    wrk.assert_success(&mut cmd);

    // With no stats cache, the frequency cache is NOT created (row_count=0 → skip)
    let cache_path = wrk.path("in.freq.csv.data.jsonl");
    assert!(
        !cache_path.exists(),
        "Frequency cache should not be created without stats cache"
    );
}

#[test]
fn frequency_jsonl_limit_does_not_affect_cache() {
    // The frequency cache should contain ALL frequency data regardless of --limit
    let wrk = Workdir::new("frequency_jsonl_limit_does_not_affect_cache");
    let rows = vec![
        svec!["color"],
        svec!["red"],
        svec!["red"],
        svec!["blue"],
        svec!["blue"],
        svec!["green"],
        svec!["yellow"],
        svec!["orange"],
    ];
    wrk.create("in.csv", rows);

    // Create stats cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    // Run with --limit 2 (stdout shows only top 2 values)
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv").arg("--frequency-jsonl").args(["-l", "2"]);

    // Verify stdout output IS limited to 2 entries (+ header + "Other" summary row).
    // read_stdout implicitly validates command success: it parses CSV from stdout
    // and will panic on empty/invalid output if the command fails.
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    // The input has 5 distinct values (red, blue, green, yellow, orange), so --limit 2
    // produces: header + 2 top-value rows + 1 "Other" aggregation row = 4 rows.
    assert_eq!(
        got.len(),
        4,
        "stdout should have header + 2 value rows + 1 Other row when --limit 2 is set, got: \
         {got:?}"
    );
    // The last row should be the "Other" summary (matches frequency command's output format)
    assert!(
        got[3][1].starts_with("Other"),
        "last stdout row should be 'Other' summary, got: {:?}",
        got[3]
    );

    // Verify the frequency cache contains ALL frequency values regardless of --limit
    let cache_path = wrk.path("in.freq.csv.data.jsonl");
    let fields = decode_cache_fields(&cache_path);

    assert_eq!(fields[0]["field"], "color");
    let freqs = fields[0]["frequencies"].as_array().unwrap();
    // Cache should have ALL 5 values, not just the top 2
    assert_eq!(
        freqs.len(),
        5,
        "Frequency cache should contain all frequency values regardless of --limit"
    );
}

#[test]
fn frequency_jsonl_stdin_error() {
    // --frequency-jsonl requires a file input, not stdin.
    // We use raw spawn() + wait_with_output() instead of wrk.command()/wrk.assert_err()
    // because we need to pipe CSV data via stdin, which the Workdir harness doesn't support.
    use std::io::Write;

    let wrk = Workdir::new("frequency_jsonl_stdin_error");

    let csv_content = "h1,h2\na,b\nc,d\n";

    let mut cmd = wrk.command("frequency");
    cmd.arg("--frequency-jsonl")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());

    let mut child = cmd.spawn().unwrap();
    {
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(csv_content.as_bytes()).unwrap();
    }

    let output = child.wait_with_output().unwrap();
    assert!(
        !output.status.success(),
        "--frequency-jsonl with stdin should fail"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--frequency-jsonl requires a file input, not stdin"),
        "Error message should mention that stdin is not supported, got: {stderr}"
    );
}

// === Frequency cache READ PATH tests ===

#[test]
fn frequency_jsonl_cache_reuse() {
    // Create cache, then run again without --frequency-jsonl. Output should
    // come from cache and be identical to a fresh computation.
    let wrk = Workdir::new("frequency_jsonl_cache_reuse");
    let rows = vec![
        svec!["name", "color"],
        svec!["Alice", "red"],
        svec!["Bob", "blue"],
        svec!["Alice", "red"],
        svec!["Charlie", "red"],
        svec!["Bob", "green"],
    ];
    wrk.create("in.csv", rows);

    // Create stats cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    // Run with --frequency-jsonl to create cache and capture output
    let mut cmd1 = wrk.command("frequency");
    cmd1.arg("in.csv").arg("--frequency-jsonl");
    let got1: Vec<Vec<String>> = wrk.read_stdout(&mut cmd1);

    // Verify cache was created
    let cache_path = wrk.path("in.freq.csv.data.jsonl");
    assert!(cache_path.exists(), "Frequency cache file should exist");

    // Run again without --frequency-jsonl (should use cache)
    let mut cmd_2 = wrk.command("frequency");
    cmd_2.arg("in.csv");
    let got2: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_2);

    assert_eq!(
        got1, got2,
        "Output from cache should be identical to fresh computation"
    );
}

#[test]
fn frequency_jsonl_stale_cache() {
    // Create cache, modify source CSV, verify new data is used.
    let wrk = Workdir::new("frequency_jsonl_stale_cache");
    let rows = vec![
        svec!["name", "color"],
        svec!["Alice", "red"],
        svec!["Bob", "blue"],
    ];
    wrk.create("in.csv", rows);

    // Create stats cache and frequency cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd1 = wrk.command("frequency");
    cmd1.arg("in.csv").arg("--frequency-jsonl");
    wrk.assert_success(&mut cmd1);

    // Sleep briefly and modify the source CSV (make it newer than cache)
    std::thread::sleep(std::time::Duration::from_millis(1100));
    // New data: 5 rows with "Charlie" appearing twice (so name is NOT all-unique)
    let new_rows = vec![
        svec!["name", "color"],
        svec!["Alice", "red"],
        svec!["Bob", "blue"],
        svec!["Charlie", "green"],
        svec!["Charlie", "yellow"],
        svec!["Dave", "purple"],
    ];
    wrk.create("in.csv", new_rows);

    // Re-create stats cache for the new data
    let mut stats_cmd_2 = wrk.command("stats");
    stats_cmd_2
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd_2);

    // Run without --frequency-jsonl — cache should be stale, so full computation
    let mut cmd_2 = wrk.command("frequency");
    cmd_2.arg("in.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_2);

    // Should see the new data including "Charlie" with count 2
    let name_values: Vec<&str> = got
        .iter()
        .filter(|row| row[0] == "name")
        .map(|row| row[1].as_str())
        .collect();
    assert!(
        name_values.contains(&"Charlie"),
        "Stale cache should be bypassed; expected 'Charlie' in output, got: {name_values:?}"
    );
    assert!(
        name_values.contains(&"Dave"),
        "Stale cache should be bypassed; expected 'Dave' in output, got: {name_values:?}"
    );
}

#[test]
fn frequency_jsonl_cache_with_select() {
    // Cache all columns, then read with --select on a subset.
    let wrk = Workdir::new("frequency_jsonl_cache_with_select");
    let rows = vec![
        svec!["name", "color", "size"],
        svec!["Alice", "red", "small"],
        svec!["Bob", "blue", "large"],
        svec!["Alice", "red", "small"],
    ];
    wrk.create("in.csv", rows);

    // Create stats cache and frequency cache (all columns)
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd1 = wrk.command("frequency");
    cmd1.arg("in.csv").arg("--frequency-jsonl");
    wrk.assert_success(&mut cmd1);

    // Run with --select on just "color" (should use cache)
    let mut cmd_2 = wrk.command("frequency");
    cmd_2.arg("in.csv").arg("--select").arg("color");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_2);

    // All data rows (skip CSV header) should be for "color" field only
    for row in got.iter().skip(1) {
        assert_eq!(
            row[0], "color",
            "With --select color, all fields should be 'color', got: {row:?}"
        );
    }
    // Should have header + at least 1 data row
    assert!(got.len() > 1, "Should have output rows for color column");
}

#[test]
fn frequency_jsonl_cache_skip_ignore_case() {
    // Cache should NOT be used when --ignore-case is active.
    // --frequency-jsonl with --ignore-case should error.
    let wrk = Workdir::new("frequency_jsonl_cache_skip_ignore_case");
    let rows = vec![
        svec!["name", "color"],
        svec!["Alice", "Red"],
        svec!["alice", "red"],
    ];
    wrk.create("in.csv", rows);

    // Create stats cache and frequency cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd1 = wrk.command("frequency");
    cmd1.arg("in.csv").arg("--frequency-jsonl");
    wrk.assert_success(&mut cmd1);

    // Run with --ignore-case — should compute fresh (not use cache)
    // and should NOT error since --frequency-jsonl is not passed
    let mut cmd_2 = wrk.command("frequency");
    cmd_2.arg("in.csv").arg("--ignore-case");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_2);

    // With --ignore-case, "Alice" and "alice" should merge
    let name_rows: Vec<&Vec<String>> = got.iter().filter(|row| row[0] == "name").collect();
    // There should be only 1 unique name value (alice, case-folded)
    assert_eq!(
        name_rows.len(),
        1,
        "--ignore-case should merge Alice/alice into one entry, got: {name_rows:?}"
    );
}

#[test]
fn frequency_jsonl_cache_high_card_fallback() {
    // HIGH_CARDINALITY sentinel should cause fallback to full computation.
    // We need a column with high cardinality but NOT all-unique
    // (cardinality != rowcount) so it gets HIGH_CARDINALITY instead of ALL_UNIQUE.
    let wrk = Workdir::new("frequency_jsonl_cache_high_card_fallback");
    // "code" has 4 unique values out of 5 rows (not all-unique)
    let rows = vec![
        svec!["code", "color"],
        svec!["A1", "red"],
        svec!["B2", "blue"],
        svec!["C3", "red"],
        svec!["D4", "green"],
        svec!["A1", "blue"],
    ];
    wrk.create("in.csv", rows);

    // Create stats cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    // Create frequency cache with very low high-card threshold so "code" gets
    // HIGH_CARDINALITY (cardinality 4 > threshold 2) and "color" gets normal entries
    let mut cmd1 = wrk.command("frequency");
    cmd1.arg("in.csv")
        .arg("--frequency-jsonl")
        .arg("--high-card-threshold")
        .arg("2")
        .arg("--high-card-pct")
        .arg("1");
    wrk.assert_success(&mut cmd1);

    // Verify cache has HIGH_CARDINALITY for "code"
    let cache_path = wrk.path("in.freq.csv.data.jsonl");
    let fields = decode_cache_fields(&cache_path);
    let code_entry = fields
        .iter()
        .find(|entry| entry["field"] == "code")
        .expect("cache should contain an entry for 'code'");
    assert_eq!(
        code_entry["frequencies"][0]["value"], "<HIGH_CARDINALITY>",
        "code column should have HIGH_CARDINALITY sentinel"
    );

    // Run frequency with --select code — should fall back because of HIGH_CARDINALITY
    // (this means it goes through full computation, which still works)
    let mut cmd_2 = wrk.command("frequency");
    cmd_2.arg("in.csv").arg("--select").arg("code");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_2);

    // Should have actual frequency data for code
    assert!(
        got.len() > 1,
        "Should have output despite HIGH_CARDINALITY fallback"
    );
    // Verify it's actual data, not the sentinel (skip header row)
    let code_values: Vec<&str> = got.iter().skip(1).map(|row| row[1].as_str()).collect();
    assert!(
        !code_values.contains(&"<HIGH_CARDINALITY>"),
        "Output should have actual data, not HIGH_CARDINALITY sentinel"
    );
}

#[test]
fn frequency_jsonl_cache_high_card_fallback_full() {
    // When HIGH_CARDINALITY columns exist in the selection, the cache falls back
    // to full parallel computation (never slower than fresh). Output should be
    // identical whether the cache exists or not.
    let wrk = Workdir::new("frequency_jsonl_cache_high_card_fallback_full");
    // "code" has 4 unique values out of 5 rows (will be HIGH_CARDINALITY with low threshold)
    // "color" has 3 unique values (will be cached normally)
    let rows = vec![
        svec!["code", "color"],
        svec!["A1", "red"],
        svec!["B2", "blue"],
        svec!["C3", "red"],
        svec!["D4", "green"],
        svec!["A1", "blue"],
    ];
    wrk.create("in.csv", rows);

    // Create stats cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    // Create frequency cache with low threshold: "code" → HIGH_CARDINALITY, "color" → cached
    let mut cmd1 = wrk.command("frequency");
    cmd1.arg("in.csv")
        .arg("--frequency-jsonl")
        .arg("--high-card-threshold")
        .arg("2")
        .arg("--high-card-pct")
        .arg("1");
    let got_fresh: Vec<Vec<String>> = wrk.read_stdout(&mut cmd1);

    // Run without --frequency-jsonl selecting ALL columns (includes HIGH_CARDINALITY "code")
    // Should fall back to full parallel computation, NOT use cache
    let mut cmd_2 = wrk.command("frequency");
    cmd_2.arg("in.csv");
    let got_fallback: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_2);

    // Output should be identical (fallback produces same results)
    assert_eq!(
        got_fresh, got_fallback,
        "Fallback output should match fresh computation"
    );

    // But selecting ONLY the cached "color" column should use the cache
    let mut cmd3 = wrk.command("frequency");
    cmd3.arg("in.csv").arg("--select").arg("color");
    let got_cached: Vec<Vec<String>> = wrk.read_stdout(&mut cmd3);

    // All data rows should be "color" (cache was used for this column)
    for row in got_cached.iter().skip(1) {
        assert_eq!(
            row[0], "color",
            "With --select color, all fields should be 'color', got: {row:?}"
        );
    }
    assert!(
        got_cached.len() > 1,
        "Should have output rows for color column"
    );
}

#[test]
fn frequency_jsonl_cache_partial_hit() {
    // When some columns are HIGH_CARDINALITY and some are cached, the partial cache
    // path should pre-load cached FTables and only compute HIGH_CARDINALITY columns
    // via parallel computation. Output should match fresh computation exactly.
    let wrk = Workdir::new("frequency_jsonl_cache_partial_hit");
    // "code" has 4 unique values in 5 rows → HIGH_CARDINALITY with threshold 3
    // "color" has 2 unique values in 5 rows → cached normally (below threshold)
    let rows = vec![
        svec!["code", "color"],
        svec!["A1", "red"],
        svec!["B2", "blue"],
        svec!["C3", "red"],
        svec!["D4", "blue"],
        svec!["A1", "red"],
    ];
    wrk.create("in.csv", rows);

    // Create stats cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    // Create frequency cache with threshold 3: "code" (4 unique) → HIGH_CARDINALITY,
    // "color" (2 unique) → cached with full data
    let mut cmd1 = wrk.command("frequency");
    cmd1.arg("in.csv")
        .arg("--frequency-jsonl")
        .arg("--high-card-threshold")
        .arg("3");
    let got_fresh: Vec<Vec<String>> = wrk.read_stdout(&mut cmd1);

    // Run without --frequency-jsonl (triggers partial cache path):
    // "color" from cache, "code" computed fresh via parallel computation
    let mut cmd_2 = wrk.command("frequency");
    cmd_2.arg("in.csv");
    let got_partial: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_2);

    // Output should be identical to fresh computation
    assert_eq!(
        got_fresh, got_partial,
        "Partial cache output should match fresh computation"
    );
}

#[test]
fn frequency_jsonl_cache_no_nulls_incompatible() {
    // Cache generated without --no-nulls should NOT be used when --no-nulls is set
    // (and vice versa), because the null counts in the FTable differ.
    let wrk = Workdir::new("frequency_jsonl_cache_no_nulls_incompatible");
    // Need duplicates (not ALL_UNIQUE) and nulls so the difference is visible
    let rows = vec![
        svec!["name", "color"],
        svec!["Alice", "red"],
        svec!["Bob", ""],
        svec!["Alice", "red"],
        svec!["Dave", "blue"],
    ];
    wrk.create("in.csv", rows);

    // Create stats cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    // Create frequency cache WITHOUT --no-nulls (nulls are counted)
    let mut cmd1 = wrk.command("frequency");
    cmd1.arg("in.csv").arg("--frequency-jsonl");
    let got_with_nulls: Vec<Vec<String>> = wrk.read_stdout(&mut cmd1);

    // Run with --no-nulls — cache should be skipped (incompatible),
    // and output should differ (no null row for "color")
    let mut cmd_2 = wrk.command("frequency");
    cmd_2.arg("in.csv").arg("--no-nulls");
    let got_no_nulls: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_2);

    // The outputs should differ because --no-nulls excludes null entries
    assert_ne!(
        got_with_nulls, got_no_nulls,
        "With-nulls and no-nulls output should differ"
    );

    // Verify no-nulls output has fewer rows (no null entry for "color")
    assert!(
        got_no_nulls.len() < got_with_nulls.len(),
        "no-nulls output ({}) should have fewer rows than with-nulls ({})",
        got_no_nulls.len(),
        got_with_nulls.len()
    );
}

#[test]
fn frequency_jsonl_cache_delimiter_incompatible() {
    // Cache generated with one delimiter should NOT be used when a different delimiter is set.
    // The cached values would contain unintended delimiter characters otherwise.
    let wrk = Workdir::new("frequency_jsonl_cache_delimiter_incompatible");
    let rows = vec![
        svec!["name", "color"],
        svec!["Alice", "red"],
        svec!["Bob", "blue"],
        svec!["Alice", "red"],
    ];
    wrk.create("in.csv", rows);

    // Create stats cache (comma-delimited)
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    // Create frequency cache with default (comma) delimiter
    let mut cmd1 = wrk.command("frequency");
    cmd1.arg("in.csv").arg("--frequency-jsonl");
    wrk.assert_success(&mut cmd1);

    // Tamper cache to prove cache reads: change a count
    let cache_path = wrk.path("in.freq.csv.data.jsonl");
    assert!(cache_path.exists(), "Frequency cache file should exist");
    tamper_cache(&cache_path, 2, 999);

    // Run with same (default) delimiter — tampered count should appear (cache hit)
    let mut cmd_2 = wrk.command("frequency");
    cmd_2.arg("in.csv");
    let got_same: String = wrk.stdout(&mut cmd_2);
    assert!(
        got_same.contains("999"),
        "Same delimiter should use cache (tampered count 999 expected)"
    );

    // Run with explicit --delimiter "," — should also hit cache because
    // the delimiter is normalized (explicit comma == default comma)
    let mut cmd_explicit = wrk.command("frequency");
    cmd_explicit.arg("in.csv").arg("--delimiter").arg(",");
    let got_explicit: String = wrk.stdout(&mut cmd_explicit);
    assert!(
        got_explicit.contains("999"),
        "Explicit comma delimiter should use cache (tampered count 999 expected)"
    );

    // Run with different delimiter — cache should be skipped (incompatible).
    // Note: this runs tab-delimiter on a comma-delimited file, so output is
    // not meaningful — we only verify cache invalidation (tampered 999 absent).
    let mut cmd3 = wrk.command("frequency");
    cmd3.arg("in.csv").arg("--delimiter").arg("\t");
    let got_diff: String = wrk.stdout(&mut cmd3);
    assert!(
        !got_diff.contains("999"),
        "Different delimiter should skip cache (tampered count 999 should not appear)"
    );
}

#[test]
fn frequency_jsonl_cache_metadata_written() {
    // Verify that the .freq.csv.data.jsonl cache contains metadata + entries
    let wrk = Workdir::new("frequency_jsonl_cache_metadata_written");
    let rows = vec![
        svec!["name", "color"],
        svec!["Alice", "red"],
        svec!["Bob", "blue"],
    ];
    wrk.create("in.csv", rows);

    // Create stats cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    // Create frequency cache
    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv").arg("--frequency-jsonl");
    wrk.assert_success(&mut cmd);

    // Single JSON cache file should exist (no separate metadata file)
    let cache_path = wrk.path("in.freq.csv.data.jsonl");
    assert!(cache_path.exists(), "Frequency cache file should exist");
    assert!(
        !wrk.path("in.freq.csv.json").exists(),
        "Old metadata file should not exist"
    );
    assert!(
        !wrk.path("in.freq.csv.data.toon").exists(),
        "Old TOON cache file should not exist"
    );

    // Cache file should be JSONL: metadata on line 1, entries on subsequent lines
    let cache_content = std::fs::read_to_string(&cache_path).unwrap();
    let lines: Vec<&str> = cache_content.lines().collect();
    // 2 columns → metadata + 2 entries = 3 lines
    assert!(
        lines.len() >= 3,
        "JSONL cache should have at least 3 lines (metadata + 2 entries), got {}",
        lines.len()
    );
    // Line 1 is metadata with qsv_version
    let metadata: Value = serde_json::from_str(lines[0]).unwrap();
    assert!(
        metadata.get("qsv_version").is_some(),
        "First line should be metadata with qsv_version"
    );
    // Line 2 is an entry with a "field" key
    let entry: Value = serde_json::from_str(lines[1]).unwrap();
    assert!(
        entry.get("field").is_some(),
        "Second line should be an entry with a 'field' key"
    );
}

#[test]
fn frequency_jsonl_force() {
    // --force should regenerate cache even when valid.
    let wrk = Workdir::new("frequency_jsonl_force");
    let rows = vec![
        svec!["name", "color"],
        svec!["Alice", "red"],
        svec!["Bob", "blue"],
    ];
    wrk.create("in.csv", rows);

    // Create stats cache and frequency cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd1 = wrk.command("frequency");
    cmd1.arg("in.csv").arg("--frequency-jsonl");
    wrk.assert_success(&mut cmd1);

    let cache_path = wrk.path("in.freq.csv.data.jsonl");
    assert!(cache_path.exists(), "Frequency cache file should exist");

    // Get the original mtime
    let orig_metadata = std::fs::metadata(&cache_path).unwrap();
    let orig_mtime = orig_metadata.modified().unwrap();

    // Sleep briefly so mtime can differ
    std::thread::sleep(std::time::Duration::from_millis(1100));

    // Run with --force --frequency-jsonl — should rewrite cache
    let mut cmd_2 = wrk.command("frequency");
    cmd_2.arg("in.csv").arg("--frequency-jsonl").arg("--force");
    wrk.assert_success(&mut cmd_2);

    // Cache should be rewritten (newer mtime)
    let new_metadata = std::fs::metadata(&cache_path).unwrap();
    let new_mtime = new_metadata.modified().unwrap();
    assert!(
        new_mtime > orig_mtime,
        "--force should regenerate cache: new_mtime={new_mtime:?}, orig_mtime={orig_mtime:?}"
    );
}

#[test]
fn frequency_jsonl_ignore_case_error() {
    // --frequency-jsonl with --ignore-case should error
    let wrk = Workdir::new("frequency_jsonl_ignore_case_error");
    let rows = vec![svec!["name", "color"], svec!["Alice", "red"]];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .arg("--frequency-jsonl")
        .arg("--ignore-case");
    wrk.assert_err(&mut cmd);
}

#[test]
fn frequency_jsonl_no_trim_error() {
    // --frequency-jsonl with --no-trim should error
    let wrk = Workdir::new("frequency_jsonl_no_trim_error");
    let rows = vec![svec!["name", "color"], svec!["Alice", "red"]];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv").arg("--frequency-jsonl").arg("--no-trim");
    wrk.assert_err(&mut cmd);
}

#[test]
fn frequency_jsonl_weight_error() {
    // --frequency-jsonl with --weight should error
    let wrk = Workdir::new("frequency_jsonl_weight_error");
    let rows = vec![svec!["name", "color", "weight"], svec!["Alice", "red", "2"]];
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .arg("--frequency-jsonl")
        .arg("--weight")
        .arg("weight");
    wrk.assert_err(&mut cmd);
}

#[test]
fn frequency_jsonl_cache_no_headers() {
    // Verify the cache read path works correctly with --no-headers,
    // where column names are 1-based numeric indices.
    let wrk = Workdir::new("frequency_jsonl_cache_no_headers");
    let rows = vec![
        svec!["Alice", "red"],
        svec!["Bob", "blue"],
        svec!["Alice", "red"],
    ];
    wrk.create("in.csv", rows);

    // Create stats cache (with --no-headers)
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl")
        .arg("--no-headers");
    wrk.assert_success(&mut stats_cmd);

    // Create frequency cache with --no-headers
    let mut cmd1 = wrk.command("frequency");
    cmd1.arg("in.csv")
        .arg("--frequency-jsonl")
        .arg("--no-headers");
    wrk.assert_success(&mut cmd1);

    // Verify cache exists
    let cache_path = wrk.path("in.freq.csv.data.jsonl");
    assert!(cache_path.exists(), "Frequency cache file should exist");

    // Tamper with the cache to prove the second run actually reads it:
    // change a count to 999, which can't occur from recomputation.
    tamper_cache(&cache_path, 2, 999);

    // Run again without --frequency-jsonl (should read from tampered cache)
    let mut cmd_2 = wrk.command("frequency");
    cmd_2.arg("in.csv").arg("--no-headers");
    let got2: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_2);

    // The tampered count of 999 must appear in the output, proving cache was read
    let has_999 = got2.iter().any(|row| row.iter().any(|cell| cell == "999"));
    assert!(
        has_999,
        "Output should contain tampered count 999 from cache, got: {got2:?}"
    );

    // Verify field names are 1-based indices (not header text)
    let field_names: Vec<&str> = got2.iter().skip(1).map(|row| row[0].as_str()).collect();
    assert!(
        field_names.iter().all(|f| *f == "1" || *f == "2"),
        "With --no-headers, field names should be 1-based indices, got: {field_names:?}"
    );
}

#[test]
fn frequency_jsonl_cache_null_roundtrip() {
    // Verify that null/empty values survive the cache round-trip:
    // FTable vec![] → cache "" → read vec![]
    let wrk = Workdir::new("frequency_jsonl_cache_null_roundtrip");
    let rows = vec![
        svec!["name", "color"],
        svec!["Alice", "red"],
        svec!["", "blue"],
        svec!["Alice", ""],
        svec!["Bob", "red"],
        svec!["", ""],
    ];
    wrk.create("in.csv", rows);

    // Create stats cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    // Create frequency cache
    let mut cmd1 = wrk.command("frequency");
    cmd1.arg("in.csv").arg("--frequency-jsonl");
    wrk.assert_success(&mut cmd1);

    // Verify cache exists
    let cache_path = wrk.path("in.freq.csv.data.jsonl");
    assert!(cache_path.exists(), "Frequency cache file should exist");

    // Verify cache contains empty string entries for null values
    let fields = decode_cache_fields(&cache_path);
    let has_empty_value = fields.iter().any(|entry| {
        entry["frequencies"]
            .as_array()
            .is_some_and(|freqs| freqs.iter().any(|f| f["value"] == ""))
    });
    assert!(
        has_empty_value,
        "Cache should contain empty string entries for null values"
    );

    // Tamper with the cache to prove the second run actually reads it:
    // change a count to 888, which can't occur from recomputation.
    tamper_cache(&cache_path, 2, 888);

    // Run again without --frequency-jsonl (should read from tampered cache)
    let mut cmd_2 = wrk.command("frequency");
    cmd_2.arg("in.csv");
    let got2: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_2);

    // The tampered count of 888 must appear in the output, proving cache was read
    let has_888 = got2.iter().any(|row| row.iter().any(|cell| cell == "888"));
    assert!(
        has_888,
        "Output should contain tampered count 888 from cache, got: {got2:?}"
    );

    // Verify that empty cells are rendered as "(NULL)" in the output
    // (this is the standard null representation in frequency output)
    let values: Vec<&str> = got2.iter().skip(1).map(|row| row[1].as_str()).collect();
    assert!(
        values.contains(&"(NULL)"),
        "Empty cells should be rendered as '(NULL)' in frequency output, got: {values:?}"
    );
}

#[test]
fn frequency_jsonl_cache_embedded_numbers() {
    // Regression test: values with embedded numbers (e.g., "Queens East 12") must
    // round-trip correctly through the JSON cache. The previous TOON format failed
    // to quote such strings, causing silent decode failures.
    let wrk = Workdir::new("frequency_jsonl_cache_embedded_numbers");
    let rows = vec![
        svec!["district", "code"],
        svec!["Queens East 12", "A1"],
        svec!["Brooklyn West 3", "B2"],
        svec!["Queens East 12", "A1"],
        svec!["Manhattan 42nd", "C3"],
        svec!["Brooklyn West 3", "B2"],
        svec!["Queens East 12", "D4"],
    ];
    wrk.create("in.csv", rows);

    // Create stats cache
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("in.csv")
        .arg("--cardinality")
        .arg("--stats-jsonl");
    wrk.assert_success(&mut stats_cmd);

    // Write frequency cache
    let mut cmd1 = wrk.command("frequency");
    cmd1.arg("in.csv").arg("--frequency-jsonl");
    let got1: Vec<Vec<String>> = wrk.read_stdout(&mut cmd1);

    // Verify cache was created
    let cache_path = wrk.path("in.freq.csv.data.jsonl");
    assert!(cache_path.exists(), "Frequency cache file should exist");

    // Verify cache contains the embedded-number values with correct counts
    let fields = decode_cache_fields(&cache_path);
    let district_freqs = fields[0]["frequencies"].as_array().unwrap();
    let cached: Vec<(&str, u64)> = district_freqs
        .iter()
        .map(|f| (f["value"].as_str().unwrap(), f["count"].as_u64().unwrap()))
        .collect();
    assert!(
        cached.contains(&("Queens East 12", 3)),
        "Cache should contain 'Queens East 12' with count 3, got: {cached:?}"
    );
    assert!(
        cached.contains(&("Brooklyn West 3", 2)),
        "Cache should contain 'Brooklyn West 3' with count 2, got: {cached:?}"
    );
    assert!(
        cached.contains(&("Manhattan 42nd", 1)),
        "Cache should contain 'Manhattan 42nd' with count 1, got: {cached:?}"
    );

    // Run again without --frequency-jsonl (should read from cache)
    let mut cmd_2 = wrk.command("frequency");
    cmd_2.arg("in.csv");
    let got2: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_2);

    // Output should be identical whether from cache or direct computation
    assert_eq!(
        got1, got2,
        "Cache-based output should match direct computation output for values with embedded \
         numbers"
    );
}

// ============================================================
// Property tests: structural invariants of frequency output
// ============================================================

/// Size parameter for quickcheck property tests. Controls the maximum size of
/// generated `CsvData` inputs (number of rows/columns).
const PROP_TEST_SIZE: usize = 5;

/// Percentage-sum tolerance derived from `PROP_TEST_SIZE`. With small inputs each
/// value's rounding error is bounded, so 0.01 suffices. The linear factor 0.002
/// is calibrated for small sizes; for significantly larger `PROP_TEST_SIZE` values
/// (e.g. 50+), the factor itself may need increasing since unique-value counts
/// can grow faster than linearly with the size parameter.
const PROP_PCT_TOLERANCE: f64 = PROP_TEST_SIZE as f64 * 0.002;

/// Full frequency row with all 5 columns (percentage and rank may be empty for NULL rows).
#[derive(Debug, Deserialize)]
struct FRowFull {
    field:      String,
    value:      String,
    count:      String,
    percentage: String,
    rank:       String,
}

/// Parse frequency CSV output into `FRowFull` records.
fn parse_frequency_output(stdout: &str) -> Vec<FRowFull> {
    let mut rdr = csv::Reader::from_reader(stdout.as_bytes());
    // Provide rich context on failure so quickcheck/proptest failures are diagnosable.
    let truncated_stdout = if stdout.len() > 1024 {
        format!("{}...(truncated)", &stdout[..1024])
    } else {
        stdout.to_owned()
    };
    rdr.deserialize()
        .map(|res| {
            res.unwrap_or_else(|err| {
                panic!(
                    "failed to deserialize frequency CSV output: {err}; stdout (truncated): \
                     {truncated_stdout}"
                )
            })
        })
        .collect()
}

/// Group parsed rows by field name.
fn group_by_field(rows: &[FRowFull]) -> HashMap<String, Vec<&FRowFull>> {
    let mut map: HashMap<String, Vec<&FRowFull>> = HashMap::new();
    for row in rows {
        map.entry(row.field.clone()).or_default().push(row);
    }
    map
}

/// Common preamble: skip empty data, BOM-containing data, header-only data,
/// and data with duplicate or empty column names.
/// Returns the rows as vecs if valid, or `None` to signal the test should return `true`.
fn prop_preamble(rows: &CsvData) -> Option<Vec<Vec<String>>> {
    if rows.is_empty() {
        return None;
    }
    let vecs = rows.clone().to_vecs();
    // skip if any field contains BOM or control characters that cause encoding edge cases.
    // Checks C0 controls (< 0x20 except tab/newline/CR) and C1 controls (U+0080–U+009F).
    for row in &vecs {
        for field in row {
            if field.contains('\u{FEFF}')
                || field.chars().any(|c| {
                    (c < ' ' && c != '\t' && c != '\n' && c != '\r')
                        || ('\u{0080}'..='\u{009F}').contains(&c)
                })
            {
                return None;
            }
        }
    }
    // skip header-only data (no data rows)
    if vecs.len() <= 1 {
        return None;
    }
    // skip if any header field is empty or if there are duplicate column names
    // (duplicate names cause percentage/count grouping issues in assertions)
    let header = &vecs[0];
    let mut seen = HashSet::new();
    for h in header {
        let trimmed = h.trim();
        if trimmed.is_empty() || !seen.insert(trimmed.to_owned()) {
            return None;
        }
    }
    Some(vecs)
}

// ---- 1. Count sum per field == row count ----

#[test]
fn prop_frequency_count_sum() {
    fn p(rows: CsvData) -> bool {
        param_prop_frequency_count_sum("prop_frequency_count_sum", rows)
    }
    qcheck_sized(p as fn(CsvData) -> bool, PROP_TEST_SIZE);
}

fn param_prop_frequency_count_sum(name: &str, rows: CsvData) -> bool {
    let vecs = match prop_preamble(&rows) {
        Some(v) => v,
        None => return true,
    };
    let data_row_count = vecs.len() - 1; // exclude header

    let wrk = Workdir::new(name);
    wrk.create_indexed("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--unq-limit", "0"])
        .arg("--pct-nulls")
        .args(["-j", "4"]);

    let stdout = wrk.stdout::<String>(&mut cmd);
    let parsed = parse_frequency_output(&stdout);
    let grouped = group_by_field(&parsed);

    for (field, field_rows) in &grouped {
        let sum: usize = field_rows
            .iter()
            .map(|r| r.count.parse::<usize>().unwrap())
            .sum();
        assert_eq!(
            sum, data_row_count,
            "Count sum mismatch for field '{field}': got {sum}, expected {data_row_count}"
        );
    }
    true
}

// ---- 2. Percentage sum per field ~= 100.0 ----

#[test]
fn prop_frequency_pct_sum() {
    fn p(rows: CsvData) -> bool {
        param_prop_frequency_pct_sum("prop_frequency_pct_sum", rows)
    }
    qcheck_sized(p as fn(CsvData) -> bool, PROP_TEST_SIZE);
}

fn param_prop_frequency_pct_sum(name: &str, rows: CsvData) -> bool {
    let _ = match prop_preamble(&rows) {
        Some(v) => v,
        None => return true,
    };

    let wrk = Workdir::new(name);
    wrk.create_indexed("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--unq-limit", "0"])
        .arg("--pct-nulls")
        .args(["--pct-dec-places", "5"])
        .args(["-j", "4"]);

    let stdout = wrk.stdout::<String>(&mut cmd);
    let parsed = parse_frequency_output(&stdout);
    let grouped = group_by_field(&parsed);

    for (field, field_rows) in &grouped {
        // With --pct-nulls, all rows (including NULL) should have percentages.
        // Parse all percentage fields directly — an empty percentage would indicate
        // a bug in the frequency command when --pct-nulls is set.
        let pct_sum: f64 = field_rows
            .iter()
            .map(|r| r.percentage.parse::<f64>().unwrap())
            .sum();
        // Tolerance scales with PROP_TEST_SIZE: more unique values → more cumulative
        // rounding error in percentages.
        assert!(
            (pct_sum - 100.0).abs() <= PROP_PCT_TOLERANCE,
            "Percentage sum for field '{field}' is {pct_sum}, expected ~100.0"
        );
    }
    true
}

// ---- 3. Limit correctness ----

#[test]
fn prop_frequency_limit_correctness() {
    fn p(rows: CsvData) -> bool {
        param_prop_frequency_limit_correctness("prop_frequency_limit_correctness", rows)
    }
    qcheck_sized(p as fn(CsvData) -> bool, PROP_TEST_SIZE);
}

fn param_prop_frequency_limit_correctness(name: &str, rows: CsvData) -> bool {
    let _ = match prop_preamble(&rows) {
        Some(v) => v,
        None => return true,
    };

    let wrk = Workdir::new(name);
    wrk.create_indexed("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "2"])
        .args(["--unq-limit", "0"])
        .arg("--pct-nulls")
        .args(["-j", "4"]);

    let stdout = wrk.stdout::<String>(&mut cmd);
    let parsed = parse_frequency_output(&stdout);
    let grouped = group_by_field(&parsed);

    for (field, field_rows) in &grouped {
        let explicit_count = field_rows
            .iter()
            .filter(|r| {
                !r.value.starts_with("Other (") && r.value != "(NULL)" && r.value != "<ALL_UNIQUE>"
            })
            .count();
        assert!(
            explicit_count <= 2,
            "Field '{field}' has {explicit_count} explicit values with --limit 2"
        );
        // Other rows should have rank 0
        for r in field_rows.iter().filter(|r| r.value.starts_with("Other (")) {
            if !r.rank.is_empty() {
                assert_eq!(
                    r.rank, "0",
                    "Other row in field '{field}' should have rank 0, got '{}'",
                    r.rank
                );
            }
        }
    }
    true
}

// ---- 4. Negative limit: all explicit values have count >= abs(limit) ----

#[test]
fn prop_frequency_negative_limit() {
    fn p(rows: CsvData) -> bool {
        param_prop_frequency_negative_limit("prop_frequency_negative_limit", rows)
    }
    qcheck_sized(p as fn(CsvData) -> bool, PROP_TEST_SIZE);
}

fn param_prop_frequency_negative_limit(name: &str, rows: CsvData) -> bool {
    let _ = match prop_preamble(&rows) {
        Some(v) => v,
        None => return true,
    };

    let wrk = Workdir::new(name);
    wrk.create_indexed("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "-2"])
        .args(["--unq-limit", "0"])
        .arg("--pct-nulls")
        .args(["-j", "4"]);

    let stdout = wrk.stdout::<String>(&mut cmd);
    let parsed = parse_frequency_output(&stdout);

    for r in &parsed {
        if !r.value.starts_with("Other (") && r.value != "(NULL)" && r.value != "<ALL_UNIQUE>" {
            let count: usize = r.count.parse().unwrap();
            assert!(
                count >= 2,
                "Field '{}' value '{}' has count {count} but --limit -2 means count >= 2",
                r.field,
                r.value
            );
        }
    }
    true
}

// A whitespace-padded value keeps a column from short-circuiting to <ALL_UNIQUE>, so it is
// counted in full and its singletons land in the "Other (N)" row. The property tests above
// once matched only a bare "Other" label, which the exact path never emits; this was the
// shrunk input that exposed it in CI.
#[test]
fn frequency_negative_limit_other_row_exempt() {
    let rows = CsvData {
        data: vec![
            crate::CsvRecord(vec![
                "!".to_string(),
                "\"".to_string(),
                "#".to_string(),
                "$".to_string(),
                "%".to_string(),
            ]),
            crate::CsvRecord(vec![
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                " ".to_string(),
            ]),
        ],
    };
    assert!(param_prop_frequency_negative_limit(
        "frequency_negative_limit_other_row_exempt",
        rows
    ));
}

#[test]
fn frequency_limit_correctness_other_row() {
    let rows = CsvData {
        data: vec![
            crate::CsvRecord(vec!["x".to_string()]),
            crate::CsvRecord(vec![" a".to_string()]),
            crate::CsvRecord(vec![" b".to_string()]),
            crate::CsvRecord(vec![" c".to_string()]),
        ],
    };
    assert!(param_prop_frequency_limit_correctness(
        "frequency_limit_correctness_other_row",
        rows
    ));
}

// ---- 5. Sequential vs parallel output ----

#[test]
fn prop_frequency_seq_vs_parallel() {
    fn p(rows: CsvData) -> bool {
        param_prop_frequency_seq_vs_parallel("prop_frequency_seq_vs_parallel", rows)
    }
    qcheck_sized(p as fn(CsvData) -> bool, PROP_TEST_SIZE);
}

fn param_prop_frequency_seq_vs_parallel(name: &str, rows: CsvData) -> bool {
    let _ = match prop_preamble(&rows) {
        Some(v) => v,
        None => return true,
    };

    let wrk = Workdir::new(name);
    wrk.create_indexed("in.csv", rows);

    // Sequential run
    let mut cmd_seq = wrk.command("frequency");
    cmd_seq
        .arg("in.csv")
        .args(["--limit", "0"])
        .args(["--unq-limit", "0"])
        .arg("--pct-nulls")
        .args(["-j", "1"]);
    let stdout_seq = wrk.stdout::<String>(&mut cmd_seq);

    // Parallel run
    let mut cmd_par = wrk.command("frequency");
    cmd_par
        .arg("in.csv")
        .args(["--limit", "0"])
        .args(["--unq-limit", "0"])
        .arg("--pct-nulls")
        .args(["-j", "4"]);
    let stdout_par = wrk.stdout::<String>(&mut cmd_par);

    // Sort both outputs line by line for comparison (field order may differ)
    let mut lines_seq: Vec<&str> = stdout_seq.lines().collect();
    let mut lines_par: Vec<&str> = stdout_par.lines().collect();
    lines_seq.sort_unstable();
    lines_par.sort_unstable();

    assert_eq!(
        lines_seq, lines_par,
        "Sequential (-j 1) and parallel (-j 4) outputs differ"
    );
    true
}

// ---- 6. Dense rank: contiguous 1..N per field ----

#[test]
fn prop_frequency_dense_rank_no_gaps() {
    fn p(rows: CsvData) -> bool {
        param_prop_frequency_dense_rank_no_gaps("prop_frequency_dense_rank_no_gaps", rows)
    }
    qcheck_sized(p as fn(CsvData) -> bool, PROP_TEST_SIZE);
}

fn param_prop_frequency_dense_rank_no_gaps(name: &str, rows: CsvData) -> bool {
    let _ = match prop_preamble(&rows) {
        Some(v) => v,
        None => return true,
    };

    let wrk = Workdir::new(name);
    wrk.create_indexed("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--unq-limit", "0"])
        .arg("--pct-nulls")
        .args(["--rank-strategy", "dense"])
        .args(["-j", "4"]);

    let stdout = wrk.stdout::<String>(&mut cmd);
    let parsed = parse_frequency_output(&stdout);
    let grouped = group_by_field(&parsed);

    for (field, field_rows) in &grouped {
        let mut ranks: Vec<usize> = field_rows
            .iter()
            .filter_map(|r| {
                if r.rank.is_empty() || r.rank == "0" {
                    None
                } else {
                    Some(r.rank.parse::<usize>().unwrap())
                }
            })
            .collect();
        ranks.sort_unstable();
        ranks.dedup();
        // Dense ranks should be contiguous: 1, 2, 3, ..., N
        for (i, rank) in ranks.iter().enumerate() {
            assert_eq!(
                *rank,
                i + 1,
                "Dense rank gap in field '{field}': expected {}, got {rank}",
                i + 1
            );
        }
    }
    true
}

// ---- 7. Descending order: counts non-increasing per field ----

#[test]
fn prop_frequency_desc_order() {
    fn p(rows: CsvData) -> bool {
        param_prop_frequency_desc_order("prop_frequency_desc_order", rows)
    }
    qcheck_sized(p as fn(CsvData) -> bool, PROP_TEST_SIZE);
}

fn param_prop_frequency_desc_order(name: &str, rows: CsvData) -> bool {
    let _ = match prop_preamble(&rows) {
        Some(v) => v,
        None => return true,
    };

    let wrk = Workdir::new(name);
    wrk.create_indexed("in.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv")
        .args(["--limit", "0"])
        .args(["--unq-limit", "0"])
        .arg("--pct-nulls")
        .args(["-j", "4"]);

    let stdout = wrk.stdout::<String>(&mut cmd);
    let parsed = parse_frequency_output(&stdout);
    let grouped = group_by_field(&parsed);

    for (field, field_rows) in &grouped {
        // Filter out synthetic values which may appear at the end.
        // NOTE: if new synthetic values are added to the frequency command,
        // they must be added to this filter as well.
        let counts: Vec<usize> = field_rows
            .iter()
            .filter(|r| {
                !r.value.starts_with("Other (") && r.value != "(NULL)" && r.value != "<ALL_UNIQUE>"
            })
            .map(|r| r.count.parse::<usize>().unwrap())
            .collect();
        for window in counts.windows(2) {
            assert!(
                window[0] >= window[1],
                "Counts not in descending order for field '{field}': {} < {}",
                window[0],
                window[1]
            );
        }
    }
    true
}

#[test]
fn frequency_sketch_method_frequent_items_top_k_within_envelope() {
    // Build a Zipfian-ish fixture: 5 heavy hitters with counts [10000, 5000, 2500,
    // 1250, 625] plus 1000 noise singletons. The FI sketch should rank the heavy
    // hitters in the same order as the exact path; counts should be within ~5%.
    let wrk = Workdir::new("frequency_sketch_method_frequent_items_top_k_within_envelope");
    let mut rows: Vec<Vec<String>> = vec![vec!["v".to_string()]];
    let heavy = [
        ("h1", 10000usize),
        ("h2", 5000),
        ("h3", 2500),
        ("h4", 1250),
        ("h5", 625),
    ];
    for (label, n) in &heavy {
        for _ in 0..*n {
            rows.push(vec![(*label).to_string()]);
        }
    }
    for i in 0..1000 {
        rows.push(vec![format!("noise{i}")]);
    }
    wrk.create("data.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("--sketch-method")
        .arg("frequent_items")
        .arg("--limit")
        .arg("5")
        .arg("--no-other")
        .arg("data.csv");

    let output = cmd.output().unwrap();
    assert!(
        output.status.success(),
        "frequency command failed: stderr = {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut lines = stdout.lines();
    let _header = lines.next().unwrap();

    // Parse: field,value,count,percentage,rank
    let mut got: Vec<(String, u64)> = Vec::new();
    for line in lines {
        let cols: Vec<&str> = line.split(',').collect();
        let value = cols[1].to_string();
        let count: u64 = cols[2].parse().unwrap();
        got.push((value, count));
    }

    assert_eq!(
        got.len(),
        5,
        "FI top-5 should produce exactly 5 rows, got {got:?}"
    );

    // Top-K identity: the first 5 rows should be the 5 heavy hitters in count order.
    for (i, (label, true_count)) in heavy.iter().enumerate() {
        assert_eq!(
            got[i].0,
            *label,
            "rank {} should be {label}, got {got:?}",
            i + 1
        );
        let est = got[i].1;
        let lo = ((*true_count as f64) * 0.95) as u64;
        let hi = ((*true_count as f64) * 1.05) as u64;
        assert!(
            (lo..=hi).contains(&est),
            "{label}: estimate {est} not within 5% of true count {true_count}"
        );
    }
}

#[test]
fn frequency_sketch_method_frequent_items_with_asc_is_rejected() {
    let wrk = Workdir::new("frequency_sketch_method_frequent_items_with_asc_is_rejected");
    wrk.create("data.csv", vec![svec!["v"], svec!["a"], svec!["b"]]);
    let mut cmd = wrk.command("frequency");
    cmd.arg("--sketch-method")
        .arg("frequent_items")
        .arg("--asc")
        .arg("data.csv");
    let output = cmd.output().unwrap();
    assert!(
        !output.status.success(),
        "frequent_items + --asc should be rejected"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--asc") && stderr.contains("frequent_items"),
        "error should mention both --asc and frequent_items, got: {stderr}"
    );
}

#[test]
fn frequency_sketch_method_frequent_items_with_weight_is_rejected() {
    let wrk = Workdir::new("frequency_sketch_method_frequent_items_with_weight_is_rejected");
    wrk.create(
        "data.csv",
        vec![svec!["v", "w"], svec!["a", "1"], svec!["b", "1"]],
    );
    let mut cmd = wrk.command("frequency");
    cmd.arg("--sketch-method")
        .arg("frequent_items")
        .arg("--weight")
        .arg("w")
        .arg("data.csv");
    let output = cmd.output().unwrap();
    assert!(
        !output.status.success(),
        "frequent_items + --weight should be rejected"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--weight") || stderr.contains("weight"),
        "error should mention weight rejection, got: {stderr}"
    );
}

#[test]
fn frequency_sketch_method_invalid_value_is_rejected() {
    let wrk = Workdir::new("frequency_sketch_method_invalid_value_is_rejected");
    wrk.create("data.csv", vec![svec!["v"], svec!["a"]]);
    let mut cmd = wrk.command("frequency");
    cmd.arg("--sketch-method").arg("bogus").arg("data.csv");
    let output = cmd.output().unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--sketch-method") && stderr.contains("bogus"),
        "error should mention bad flag and value, got: {stderr}"
    );
}

#[test]
fn frequency_sketch_method_invalid_map_size_is_rejected() {
    let wrk = Workdir::new("frequency_sketch_method_invalid_map_size_is_rejected");
    wrk.create("data.csv", vec![svec!["v"], svec!["a"]]);
    let mut cmd = wrk.command("frequency");
    cmd.arg("--sketch-method")
        .arg("frequent_items")
        .arg("--sketch-map-size")
        .arg("100")
        .arg("data.csv");
    let output = cmd.output().unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--sketch-map-size") && stderr.contains("power of two"),
        "error should mention --sketch-map-size and power of two, got: {stderr}"
    );
}

#[test]
fn frequency_sketch_method_frequent_items_other_row_emission() {
    // Exercise the "Other" row: 5 heavy hitters [10000, 5000, 2500, 1250, 625]
    // plus 1000 noise singletons, asking for top-3. Other should aggregate the
    // remaining heavy hitters (h4, h5) plus the noise stream length.
    let wrk = Workdir::new("frequency_sketch_method_frequent_items_other_row_emission");
    let mut rows: Vec<Vec<String>> = vec![vec!["v".to_string()]];
    let heavy = [
        ("h1", 10000usize),
        ("h2", 5000),
        ("h3", 2500),
        ("h4", 1250),
        ("h5", 625),
    ];
    for (label, n) in &heavy {
        for _ in 0..*n {
            rows.push(vec![(*label).to_string()]);
        }
    }
    for i in 0..1000 {
        rows.push(vec![format!("noise{i}")]);
    }
    let total: u64 = heavy.iter().map(|(_, n)| *n as u64).sum::<u64>() + 1000;
    wrk.create("data.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.arg("--sketch-method")
        .arg("frequent_items")
        .arg("--limit")
        .arg("3")
        .arg("data.csv");

    let output = cmd.output().unwrap();
    assert!(
        output.status.success(),
        "frequency command failed: stderr = {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut lines = stdout.lines();
    let _header = lines.next().unwrap();

    let parsed: Vec<(String, String, String, String)> = lines
        .map(|line| {
            let cols: Vec<&str> = line.split(',').collect();
            (
                cols[1].to_string(),
                cols[2].to_string(),
                cols[3].to_string(),
                cols[4].to_string(),
            )
        })
        .collect();

    // Find the Other row. Use unwrap_or_else+panic! so the {parsed:?} format
    // string is actually interpolated on failure — `expect` takes a plain &str
    // and would print the placeholder verbatim, hiding the diagnostic context.
    let other_row = parsed
        .iter()
        .find(|(v, _, _, _)| v == "Other")
        .unwrap_or_else(|| {
            panic!(
                "Other row must be emitted by default (no --no-other given) — current rows: \
                 {parsed:?}"
            )
        });
    let other_count: u64 = other_row
        .1
        .parse()
        .expect("Other count must be a plain integer (no decimals/scientific notation)");
    let other_rank_str = &other_row.3;

    // Rank must be the integer "0" (sentinel for synthetic rows like Other and
    // *ALL_UNIQUE) — matching the exact path's Other-row convention. Regression
    // guard for both review findings: the Medium float-formatter bug (would have
    // emitted "4.0"/"4e0") and the divergence from exact's rank-0 sentinel
    // (would have emitted "4").
    assert_eq!(
        other_rank_str, "0",
        "Other rank must render as integer '0' to match the exact path's synthetic-row \
         convention, got '{other_rank_str}'"
    );

    // Other count = total_weight - kept_top3_estimates ≈ 1250 + 625 + 1000 noise = 2875.
    // FI estimates can be slightly off; allow a 5% slack.
    let true_other: u64 = heavy[3..].iter().map(|(_, n)| *n as u64).sum::<u64>() + 1000;
    let lo = ((true_other as f64) * 0.95) as u64;
    let hi = ((true_other as f64) * 1.05) as u64;
    assert!(
        (lo..=hi).contains(&other_count),
        "Other count {other_count} not within 5% of expected ~{true_other} (total={total})"
    );
}

#[test]
fn frequency_sketch_method_frequent_items_with_other_sorted_is_rejected() {
    let wrk = Workdir::new("frequency_sketch_method_frequent_items_with_other_sorted_is_rejected");
    wrk.create("data.csv", vec![svec!["v"], svec!["a"], svec!["b"]]);
    let mut cmd = wrk.command("frequency");
    cmd.arg("--sketch-method")
        .arg("frequent_items")
        .arg("--other-sorted")
        .arg("data.csv");
    let output = cmd.output().unwrap();
    assert!(
        !output.status.success(),
        "frequent_items + --other-sorted should be rejected"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--other-sorted") && stderr.contains("frequent_items"),
        "error should mention both --other-sorted and frequent_items, got: {stderr}"
    );
}

#[test]
fn frequency_sketch_method_frequent_items_with_null_sorted_is_rejected() {
    let wrk = Workdir::new("frequency_sketch_method_frequent_items_with_null_sorted_is_rejected");
    wrk.create("data.csv", vec![svec!["v"], svec!["a"], svec!["b"]]);
    let mut cmd = wrk.command("frequency");
    cmd.arg("--sketch-method")
        .arg("frequent_items")
        .arg("--null-sorted")
        .arg("data.csv");
    let output = cmd.output().unwrap();
    assert!(
        !output.status.success(),
        "frequent_items + --null-sorted should be rejected"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--null-sorted") && stderr.contains("frequent_items"),
        "error should mention both --null-sorted and frequent_items, got: {stderr}"
    );
}

// --- OOM auto-fallback to Frequent Items sketch ---
//
// When mem_file_check returns OutOfMemory, frequency automatically enables
// --sketch-method frequent_items (Misra-Gries) where flag conflicts allow,
// in addition to the existing auto-index fallback. These tests need a
// multi-GB file to deterministically trigger OOM and are #[ignore]'d by
// default; run with `--ignored` to exercise them.
//
// The shared `build_large_oom_csv` helper lives in `tests/workdir.rs` so the
// row count, column shape, and padding stay in sync with the parallel stats
// tests; see `stats_oom_*` in tests/test_stats.rs.

#[test]
#[ignore = "Requires a multi-GB file to trigger OOM via mem_file_check"]
fn frequency_oom_auto_enables_frequent_items() {
    let (wrk, test_file) =
        crate::workdir::build_large_oom_csv("frequency_oom_auto_enables_frequent_items");
    let mut cmd = wrk.command("frequency");
    cmd.arg("--memcheck")
        .env("QSV_FREEMEMORY_HEADROOM_PCT", "90")
        .arg(test_file);
    let stderr = wrk.stderr_on_success(&mut cmd);
    assert!(
        stderr.contains("auto-enabling --sketch-method frequent_items"),
        "stderr should mention the auto-enable wwarn, got: {stderr}"
    );
    assert!(
        stderr.contains("Misra-Gries"),
        "stderr should mention Misra-Gries, got: {stderr}"
    );
}

#[test]
#[ignore = "Requires a multi-GB file to trigger OOM via mem_file_check"]
fn frequency_oom_skips_when_asc_set() {
    let (wrk, test_file) = crate::workdir::build_large_oom_csv("frequency_oom_skips_when_asc_set");
    let mut cmd = wrk.command("frequency");
    cmd.arg("--memcheck")
        .arg("--asc")
        .env("QSV_FREEMEMORY_HEADROOM_PCT", "90")
        .arg(test_file);
    let stderr = wrk.stderr_on_success(&mut cmd);
    assert!(
        !stderr.contains("auto-enabling --sketch-method frequent_items"),
        "frequent_items sketch must NOT auto-enable when --asc is set, got: {stderr}"
    );
}

#[test]
#[ignore = "Requires a multi-GB file to trigger OOM via mem_file_check"]
fn frequency_oom_skips_when_json_output() {
    let (wrk, test_file) =
        crate::workdir::build_large_oom_csv("frequency_oom_skips_when_json_output");
    let mut cmd = wrk.command("frequency");
    cmd.arg("--memcheck")
        .arg("--json")
        .env("QSV_FREEMEMORY_HEADROOM_PCT", "90")
        .arg(test_file);
    let stderr = wrk.stderr_on_success(&mut cmd);
    assert!(
        !stderr.contains("auto-enabling --sketch-method frequent_items"),
        "frequent_items sketch must NOT auto-enable when --json is set, got: {stderr}"
    );
}

// --- big-endian platform-rejection test ----------------------------------------------
//
// Apache DataSketches does not support big-endian targets, so the qsv source
// gates the Frequent Items sketch behind `#[cfg(not(target_endian = "big"))]`
// and `run()` rejects `--sketch-method frequent_items` at the top of the
// command with a clear platform error message naming s390x. This test is
// only compiled on big-endian targets; on little-endian the flag works
// normally and the existing `frequency_sketch_method_frequent_items_*` tests
// already cover that path.
//
// Name intentionally avoids the `frequency_sketch_method_frequent_items_`
// prefix so the s390x CI `--skip` filter does not drop it.

#[cfg(target_endian = "big")]
#[test]
fn frequency_big_endian_sketch_method_frequent_items_rejected() {
    let wrk = Workdir::new("frequency_big_endian_sketch_method_frequent_items_rejected");
    wrk.create("data.csv", vec![svec!["v"], svec!["a"], svec!["b"]]);

    let mut cmd = wrk.command("frequency");
    cmd.arg("--sketch-method")
        .arg("frequent_items")
        .arg("data.csv");

    let output = cmd.output().unwrap();
    assert!(
        !output.status.success(),
        "--sketch-method frequent_items should be rejected on big-endian"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--sketch-method frequent_items")
            && stderr.contains("requires a little-endian target")
            && stderr.contains("s390x"),
        "error should name the flag, the platform constraint, and s390x; got: {stderr}"
    );
}

// issue #1417 / roborev 2914: a `.zip` input that takes the auto-indexed PARALLEL
// path must not panic. Parallel workers re-open the index on a cloned Config; if a
// worker rebuilt `args.rconfig()` it would resolve to a *different* decompressed
// temp with no sibling `.idx` and panic on `indexed().unwrap().unwrap()`.
// QSV_AUTOINDEX_SIZE=1 forces an index to be auto-created for the resolved temp so
// `--jobs 4` deterministically exercises `parallel_ftables`.
#[test]
fn frequency_from_zip_parallel_autoindexed() {
    let wrk = Workdir::new("frequency_from_zip_parallel_autoindexed");
    let test_file = wrk.load_test_file("boston311-100.csv.zip");

    let mut cmd = wrk.command("frequency");
    cmd.env("QSV_AUTOINDEX_SIZE", "1")
        .env("QSV_STATSCACHE_MODE", "none")
        .arg(&test_file)
        .args(["--select", "source"])
        .args(["--jobs", "4"]);

    // Must succeed (not panic) and produce the decompressed CSV's frequencies, not
    // the raw zip bytes parsed as one column.
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let header = got.first().expect("frequency produced no output");
    assert_eq!(
        header,
        &svec!["field", "value", "count", "percentage", "rank"]
    );
    // every data row is for the selected `source` column
    assert!(
        got.len() > 1,
        "expected frequency rows for the `source` column"
    );
    assert!(got[1..].iter().all(|r| r[0] == "source"));
}

// Regression (R11): frequency detects all-unique (ID) columns by comparing the CACHED cardinality
// for EQUALITY against the exact row count, then collapses them to one <ALL_UNIQUE> sentinel. That
// test is invalid against a HyperLogLog estimate (`stats --cardinality-method approx`, a
// documented speed-up): a merely near-unique column whose estimate happens to land on the row
// count is wrongly collapsed, DROPPING real frequency rows.
//
// Deliberate trade: on small inputs HLL is exact, so the sentinel this now declines to emit would
// have been correct here. We cannot tell that apart from the wrong case without counting, and
// under-collapsing only costs verbosity while over-collapsing loses data. Exact cardinality (the
// default) still gets the sentinel.
#[test]
fn frequency_all_unique_shortcut_skipped_on_approx_cardinality_cache() {
    let wrk = Workdir::new("frequency_all_unique_shortcut_skipped_on_approx_cardinality_cache");
    let mut rows: Vec<Vec<String>> = vec![vec!["id".to_string(), "grp".to_string()]];
    for i in 0..200 {
        rows.push(vec![i.to_string(), (i % 3).to_string()]);
    }
    wrk.create("ids.csv", rows);

    // pre-build the cache with APPROX cardinality
    let mut cmd = wrk.command("stats");
    cmd.arg("--cardinality")
        .args(["--cardinality-method", "approx"])
        .arg("--stats-jsonl")
        .args(["-c", "1"])
        .arg("ids.csv");
    wrk.assert_success(&mut cmd);

    let mut cmd = wrk.command("frequency");
    cmd.arg("ids.csv");
    let got: String = wrk.stdout_on_success(&mut cmd);

    assert!(
        !got.contains("<ALL_UNIQUE>"),
        "the <ALL_UNIQUE> shortcut was taken from an approximate (HLL) cardinality:\n{got}"
    );
    // the column is still reported, just enumerated rather than collapsed
    assert!(
        got.lines().any(|l| l.starts_with("id,")),
        "the id column disappeared entirely:\n{got}"
    );
}

// Regression (R10): QSV_STATSCACHE_MODE=force was STRICTLY WEAKER than the default. env_mode is
// validated to auto/force/none and "none" returns earlier, so a `env_mode != "auto"` guard meant
// exactly "force" -- and it made force skip regeneration, return no cardinality and create no
// cache, while plain auto-mode regenerated and cached. The documented contract is the opposite:
// "force - if the cache does not exist, create it by running stats".
#[test]
fn frequency_statscache_mode_force_creates_the_cache() {
    let wrk = Workdir::new("frequency_statscache_mode_force_creates_the_cache");
    let mut rows: Vec<Vec<String>> = vec![vec!["id".to_string(), "grp".to_string()]];
    for i in 0..200 {
        rows.push(vec![i.to_string(), (i % 3).to_string()]);
    }
    wrk.create("ids.csv", rows);

    let mut cmd = wrk.command("frequency");
    cmd.env("QSV_STATSCACHE_MODE", "force").arg("ids.csv");
    let got: String = wrk.stdout_on_success(&mut cmd);

    assert!(
        wrk.path("ids.stats.csv.data.jsonl").exists(),
        "force mode did not create the stats cache"
    );
    // with cardinality available, the all-unique id column collapses to one sentinel
    assert!(
        got.contains("<ALL_UNIQUE>"),
        "force mode produced no cardinality, losing the <ALL_UNIQUE> short-circuit:\n{got}"
    );

    // "none" must still skip the cache entirely
    let wrk2 = Workdir::new("frequency_statscache_mode_none_skips_the_cache");
    let mut rows: Vec<Vec<String>> = vec![vec!["id".to_string(), "grp".to_string()]];
    for i in 0..200 {
        rows.push(vec![i.to_string(), (i % 3).to_string()]);
    }
    wrk2.create("ids.csv", rows);
    let mut cmd = wrk2.command("frequency");
    cmd.env("QSV_STATSCACHE_MODE", "none").arg("ids.csv");
    wrk2.assert_success(&mut cmd);
    assert!(
        !wrk2.path("ids.stats.csv.data.jsonl").exists(),
        "none mode created a stats cache"
    );
}

// ---------------------------------------------------------------------------
// #4611: `frequency` used to `unwrap_unchecked()` the csv reader's Result, which
// is undefined behavior on the Err a ragged record produces - the release binary
// died with SIGSEGV and printed nothing. `frequency` has its OWN UB sites,
// independent of the ones in `stats`, on both the weighted and unweighted loops.
// QSV_STATSCACHE_MODE=none is what reaches them: by default `frequency` shells
// out to `stats` and would just relay the child's failure.
// ---------------------------------------------------------------------------

fn assert_ragged_diagnostic(cmd: &mut process::Command, expected: &str) {
    let out = cmd.output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    let stdout = String::from_utf8_lossy(&out.stdout);

    assert!(
        !out.status.success(),
        "expected failure on ragged input, got success.\nstdout: {stdout}\nstderr: {stderr}"
    );
    // a partial frequency table would be worse than the old crash
    assert!(
        stdout.trim().is_empty(),
        "expected NO output for a truncated scan, got:\n{stdout}"
    );
    assert!(
        stderr.contains(expected),
        "expected {expected:?}, got:\n{stderr}"
    );
    assert!(
        stderr.contains("qsv fixlengths"),
        "expected the fixlengths hint, got:\n{stderr}"
    );
}

#[test]
fn frequency_ragged_reports_csv_error() {
    let wrk = Workdir::new("frequency_ragged_reports_csv_error").flexible(true);
    wrk.create(
        "data.csv",
        vec![svec!["a", "b", "c"], svec!["1", "2", "3", "4", "5"]],
    );
    let mut cmd = wrk.command("frequency");
    cmd.env("QSV_STATSCACHE_MODE", "none").arg("data.csv");
    assert_ragged_diagnostic(
        &mut cmd,
        "found record with 5 fields, but the previous record has 3 fields",
    );
}

// the --weight hot loop is a separate site from the unweighted one
#[test]
fn frequency_ragged_weighted_reports_csv_error() {
    let wrk = Workdir::new("frequency_ragged_weighted_reports_csv_error").flexible(true);
    wrk.create(
        "data.csv",
        vec![
            svec!["a", "b", "w"],
            svec!["x", "y", "1"],
            svec!["p", "q", "2", "3", "4"],
        ],
    );
    let mut cmd = wrk.command("frequency");
    cmd.env("QSV_STATSCACHE_MODE", "none")
        .arg("--weight")
        .arg("w")
        .arg("data.csv");
    assert_ragged_diagnostic(
        &mut cmd,
        "found record with 5 fields, but the previous record has 3 fields",
    );
}

// --flexible must also reach the `stats` subprocess on the default cache path,
// or the child would reject the file the parent was told to accept.
#[test]
fn frequency_ragged_flexible_succeeds() {
    let wrk = Workdir::new("frequency_ragged_flexible_succeeds").flexible(true);
    wrk.create(
        "data.csv",
        vec![svec!["a", "b", "c"], svec!["1", "2", "3", "4", "5"]],
    );
    let mut cmd = wrk.command("frequency");
    cmd.arg("--flexible").arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let fields: Vec<String> = got.iter().skip(1).map(|r| r[0].clone()).collect();
    assert_eq!(fields, svec!["a", "b", "c"]);
}

// A `--flexible` run is the only way a frequency cache can exist for a ragged file (a strict
// run errors out before writing one). FrequencyCacheMetadata did not record --flexible, so a
// later strict run was served that cache and exited 0 with a complete-looking frequency table
// for records it is supposed to refuse.
#[test]
fn frequency_strict_does_not_reuse_a_flexible_cache() {
    let wrk = Workdir::new("frequency_strict_does_not_reuse_a_flexible_cache").flexible(true);
    wrk.create(
        "data.csv",
        vec![svec!["a", "b", "c"], svec!["1", "2", "3", "4", "5"]],
    );

    let mut flexible = wrk.command("frequency");
    flexible
        .arg("--flexible")
        .arg("--frequency-jsonl")
        .arg("data.csv");
    let first = flexible.output().unwrap();
    assert!(
        first.status.success(),
        "--flexible run should succeed: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert!(
        wrk.path("data.freq.csv.data.jsonl").exists(),
        "the --flexible run should have written a cache to reuse"
    );

    let mut strict = wrk.command("frequency");
    strict.arg("data.csv");
    let out = strict.output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        !out.status.success(),
        "the strict run must refuse the ragged file, not serve the flexible cache.\nstdout: \
         {stdout}\nstderr: {stderr}"
    );
    assert!(
        stderr.contains("found record with 5 fields, but the previous record has 3 fields"),
        "expected the csv error, got:\n{stderr}"
    );
}

// The converse of the test above: the guard is deliberately ONE-WAY. A strict cache exists
// only because a strict run succeeded, which means the input had no ragged records, so
// --flexible would have tabulated the very same values. Refusing it symmetrically would make
// strict and flexible runs of the same unchanged file invalidate each other's cache forever.
#[test]
fn frequency_flexible_reuses_a_strict_cache() {
    let wrk = Workdir::new("frequency_flexible_reuses_a_strict_cache");
    wrk.create(
        "data.csv",
        vec![
            svec!["a", "b"],
            svec!["1", "2"],
            svec!["1", "3"],
            svec!["4", "3"],
        ],
    );

    let mut strict = wrk.command("frequency");
    strict.arg("--frequency-jsonl").arg("data.csv");
    let first = strict.output().unwrap();
    assert!(
        first.status.success(),
        "strict run should succeed: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert!(wrk.path("data.freq.csv.data.jsonl").exists());

    let mut flexible = wrk.command("frequency");
    flexible.arg("--flexible").arg("data.csv");
    let out = flexible.output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "--flexible run should succeed: {stderr}"
    );
    assert!(
        stderr.contains("Frequency cache hit"),
        "--flexible must REUSE the strict cache, not regenerate it, got:\n{stderr}"
    );
}

// ---------------------------------------------------------------------------
// qsv_version cache validation + self-heal (issue #4617).
//
// FrequencyCacheMetadata recorded qsv_version but never compared it, so a cache written by an
// older qsv was served indefinitely. Nothing else in the validation detects a change to what
// the cached values MEAN - the <ALL_UNIQUE>/HIGH_CARDINALITY sentinels, percentage/rank
// computation, entry layout - so the version is the backstop for all of it, exactly as it is in
// stats.rs.
//
// Unlike stats, `frequency` writes its cache only under --frequency-jsonl, so a plain run that
// rejected a cache would have missed FOREVER. Hence the self-heal, and hence the three guards
// each pinned below.
// ---------------------------------------------------------------------------

fn version_cache_workdir(name: &str) -> (Workdir, std::path::PathBuf) {
    let wrk = Workdir::new(name);
    wrk.create(
        "in.csv",
        vec![
            svec!["h1", "h2"],
            svec!["a", "z"],
            svec!["a", "y"],
            svec!["b", "z"],
        ],
    );
    let mut writer = wrk.command("frequency");
    writer.arg("--frequency-jsonl").arg("in.csv");
    wrk.assert_success(&mut writer);
    let cache = wrk.path("in.freq.csv.data.jsonl");
    assert!(cache.exists(), "setup should have written a cache");
    (wrk, cache)
}

// A version-stale cache must not be served. Proven by tampering a count first: if the stale
// cache were read, the tampered value would reach stdout.
#[test]
fn frequency_rejects_a_version_stale_cache() {
    let (wrk, cache) = version_cache_workdir("frequency_rejects_a_version_stale_cache");
    tamper_cache(&cache, 2, 999);
    set_cache_version(&cache, "0.0.1-ancient");

    let mut stale = wrk.command("frequency");
    stale.arg("in.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut stale);
    assert!(
        !got.iter().any(|r| r.contains(&"999".to_string())),
        "the version-stale cache must NOT be served, got:\n{got:?}"
    );
}

// ... and having rejected it, the run refreshes it, so the miss is one-time rather than forever.
#[test]
fn frequency_version_stale_cache_self_heals() {
    let (wrk, cache) = version_cache_workdir("frequency_version_stale_cache_self_heals");
    set_cache_version(&cache, "0.0.1-ancient");

    let mut heal = wrk.command("frequency");
    heal.arg("in.csv");
    let stderr = wrk.output_stderr(&mut heal);
    assert!(
        stderr.contains("written by qsv 0.0.1-ancient"),
        "expected the stale-version diagnostic, got:\n{stderr}"
    );
    assert_eq!(
        cache_meta(&cache, "qsv_version").as_str().unwrap(),
        env!("CARGO_PKG_VERSION"),
        "the stale cache should have been refreshed in place"
    );

    // the refreshed cache is usable: the NEXT plain run hits it
    let mut hit = wrk.command("frequency");
    hit.arg("in.csv");
    let hit_stderr = wrk.output_stderr(&mut hit);
    assert!(
        hit_stderr.contains("Frequency cache hit"),
        "the refreshed cache should be served, got:\n{hit_stderr}"
    );
}

// GUARD: the self-heal must not let a `--select` run replace a whole-file cache with a narrow
// one. The recorded selection signature has to match this run's, or the file is left alone.
#[test]
fn frequency_self_heal_does_not_narrow_a_cache() {
    let (wrk, cache) = version_cache_workdir("frequency_self_heal_does_not_narrow_a_cache");
    set_cache_version(&cache, "0.0.1-ancient");

    let mut narrow = wrk.command("frequency");
    narrow.arg("--select").arg("h1").arg("in.csv");
    wrk.assert_success(&mut narrow);

    assert_eq!(
        cache_meta(&cache, "qsv_version").as_str().unwrap(),
        "0.0.1-ancient",
        "a --select run must leave the whole-file cache untouched, not shrink it"
    );
    assert_eq!(
        cache_meta(&cache, "column_count").as_u64(),
        Some(2),
        "the cache must still cover both columns"
    );
}

// GUARD: the self-heal refreshes an EXISTING cache; it never creates one. A user who never
// passed --frequency-jsonl must not start finding cache files beside their CSVs.
#[test]
fn frequency_self_heal_never_creates_a_cache() {
    let wrk = Workdir::new("frequency_self_heal_never_creates_a_cache");
    wrk.create("in.csv", vec![svec!["h1"], svec!["a"], svec!["b"]]);

    let mut plain = wrk.command("frequency");
    plain.arg("in.csv");
    wrk.assert_success(&mut plain);

    assert!(
        !wrk.path("in.freq.csv.data.jsonl").exists(),
        "a plain frequency run must not leave a cache behind"
    );
}

// GUARD: the signature is set ONLY on a version mismatch, which is compared after every option
// check agrees. An option disagreement must never trigger a rewrite, or two differently-flagged
// runs would overwrite each other's cache forever.
#[test]
fn frequency_option_mismatch_does_not_rewrite_the_cache() {
    let (wrk, cache) =
        version_cache_workdir("frequency_option_mismatch_does_not_rewrite_the_cache");
    // current version, so the version check passes; --no-nulls is the disagreement
    let generated_version = cache_meta(&cache, "qsv_version");

    let mut mismatched = wrk.command("frequency");
    mismatched.arg("--no-nulls").arg("in.csv");
    wrk.assert_success(&mut mismatched);

    assert_eq!(
        cache_meta(&cache, "flag_no_nulls").as_bool(),
        Some(false),
        "the --no-nulls run must NOT have rewritten the cache with its own options"
    );
    assert_eq!(
        cache_meta(&cache, "qsv_version"),
        generated_version,
        "an option mismatch must leave the cache untouched"
    );
}

/// Flip a DIRECTORY's write permission, so creating a file inside it fails.
///
/// The cache is replaced by writing a temp file beside it and renaming over the target, and
/// POSIX `rename` needs write+execute on the containing DIRECTORY while ignoring the target
/// file's own mode entirely — so making the cache file read-only does not block a refresh, and
/// an earlier version of this test passed for the wrong reason. Unix-only: Windows does not
/// enforce a directory read-only bit against file creation, so there is no equivalent fixture.
#[cfg(unix)]
fn set_dir_writable(path: &std::path::Path, writable: bool) {
    use std::os::unix::fs::PermissionsExt;
    let mode = if writable { 0o755 } else { 0o555 };
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
        .expect("set_dir_writable: failed to set directory permissions");
}

// The self-heal is a side effect of a run the user made for its OUTPUT. A cache it cannot
// replace - read-only file, read-only media, someone else's directory - must not turn an
// ordinary `qsv frequency` into a failure that prints nothing at all. Explicit
// --frequency-jsonl keeps its fatal error; only the implicit refresh is best-effort.
#[cfg(unix)]
#[test]
fn frequency_self_heal_write_failure_is_not_fatal() {
    let (wrk, cache) = version_cache_workdir("frequency_self_heal_write_failure_is_not_fatal");
    set_cache_version(&cache, "0.0.1-ancient");
    let dir = cache.parent().unwrap().to_path_buf();
    set_dir_writable(&dir, false);

    let mut blocked = wrk.command("frequency");
    blocked.arg("in.csv");
    let out = blocked.output().unwrap();

    // restore BEFORE asserting, so a failure here still leaves a deletable workdir
    set_dir_writable(&dir, true);

    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "an unwritable cache must not fail the command.\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert!(
        stdout.contains("h1"),
        "the frequency table must still be produced, got:\n{stdout}"
    );
    assert!(
        stderr.contains("Could not refresh"),
        "expected the best-effort warning, got:\n{stderr}"
    );
    // the underlying OS error must survive, not be replaced by a generic message: the temp
    // creation loop retries ONLY AlreadyExists and propagates everything else with context
    assert!(
        stderr.contains("os error"),
        "the actionable OS error must be relayed, got:\n{stderr}"
    );
}

// The --flexible read check is deliberately one-way (a flexible run may READ a strict cache),
// so without an exact-equality gate on the refresh a `--flexible` run would heal a strict cache
// by rewriting it as flexible — and strict runs would then refuse it FOREVER, the version now
// being current so no later heal could undo it.
#[test]
fn frequency_flexible_run_does_not_poison_a_strict_cache() {
    let (wrk, cache) =
        version_cache_workdir("frequency_flexible_run_does_not_poison_a_strict_cache");
    set_cache_version(&cache, "0.0.1-ancient");

    let mut flexible = wrk.command("frequency");
    flexible.arg("--flexible").arg("in.csv");
    wrk.assert_success(&mut flexible);

    assert_eq!(
        cache_meta(&cache, "flag_flexible").as_bool(),
        Some(false),
        "a --flexible run must not rewrite a strict cache as flexible"
    );
    assert_eq!(
        cache_meta(&cache, "qsv_version").as_str().unwrap(),
        "0.0.1-ancient",
        "it should have left the stale cache alone entirely"
    );

    // the strict owner of that cache still heals it, and to STRICT
    let mut strict = wrk.command("frequency");
    strict.arg("in.csv");
    wrk.assert_success(&mut strict);
    assert_eq!(
        cache_meta(&cache, "qsv_version").as_str().unwrap(),
        env!("CARGO_PKG_VERSION"),
        "a strict run should refresh the stale strict cache"
    );
    assert_eq!(
        cache_meta(&cache, "flag_flexible").as_bool(),
        Some(false),
        "and the refreshed cache must stay strict"
    );
}

// Entry lines are deserialized only after the version check. Parsing them first defeated the
// check: a cache whose ENTRY layout no longer matches `FrequencyCacheEntry` bailed on the first
// line and never reached the version comparison — so the very case the version check exists for
// could not self-heal.
#[test]
fn frequency_self_heal_recovers_an_incompatible_entry_layout() {
    let (wrk, cache) =
        version_cache_workdir("frequency_self_heal_recovers_an_incompatible_entry_layout");

    // simulate an older release whose entry shape this build cannot parse
    let contents = std::fs::read_to_string(&cache).unwrap();
    let mut lines: Vec<String> = contents.lines().map(String::from).collect();
    let mut entry: Value = serde_json::from_str(&lines[1]).unwrap();
    entry.as_object_mut().unwrap().remove("cardinality");
    lines[1] = serde_json::to_string(&entry).unwrap();
    std::fs::write(&cache, lines.join("\n")).unwrap();
    set_cache_version(&cache, "0.0.1-ancient");

    let mut heal = wrk.command("frequency");
    heal.arg("in.csv");
    wrk.assert_success(&mut heal);

    assert_eq!(
        cache_meta(&cache, "qsv_version").as_str().unwrap(),
        env!("CARGO_PKG_VERSION"),
        "an unparseable-entry cache from an older version must still self-heal"
    );
    let healed = std::fs::read_to_string(&cache).unwrap();
    let healed_entry: Value = serde_json::from_str(healed.lines().nth(1).unwrap()).unwrap();
    assert!(
        healed_entry.get("cardinality").is_some(),
        "the refreshed cache should carry the current entry layout"
    );
}

// The finding behind the atomic write (roborev 4790): `fs::write` is `File::create` +
// `write_all`, so it TRUNCATES on open. Any failure after that - ENOSPC, EDQUOT, EIO - left a
// 0-byte or half-written cache, and such a cache is unrecoverable by design: its metadata line
// will not parse, so there is no version to compare and no signature to refresh from. It would
// miss forever, and because the implicit refresh swallows write errors, without a failure the
// user is likely to notice. Writing a temp file beside the cache and renaming over it means a
// failed refresh leaves the PREVIOUS cache exactly as it was - still stale, but still healable.
#[cfg(unix)]
#[test]
fn frequency_failed_refresh_leaves_the_previous_cache_intact() {
    let (wrk, cache) =
        version_cache_workdir("frequency_failed_refresh_leaves_the_previous_cache_intact");
    set_cache_version(&cache, "0.0.1-ancient");
    let before = std::fs::read_to_string(&cache).unwrap();
    let dir = cache.parent().unwrap().to_path_buf();
    set_dir_writable(&dir, false);

    let mut blocked = wrk.command("frequency");
    blocked.arg("in.csv");
    let out = blocked.output().unwrap();

    set_dir_writable(&dir, true);

    assert!(out.status.success());
    let after = std::fs::read_to_string(&cache).unwrap();
    assert_eq!(
        before, after,
        "a refresh that could not complete must leave the cache byte-for-byte unchanged, not \
         truncated"
    );
    assert_eq!(
        cache_meta(&cache, "qsv_version").as_str().unwrap(),
        "0.0.1-ancient",
        "the untouched cache must still carry a readable version, so a later run can heal it"
    );

    // and it DOES still heal once the directory is writable again
    let mut heal = wrk.command("frequency");
    heal.arg("in.csv");
    wrk.assert_success(&mut heal);
    assert_eq!(
        cache_meta(&cache, "qsv_version").as_str().unwrap(),
        env!("CARGO_PKG_VERSION"),
        "the preserved cache should heal on the next writable run"
    );

    // no stray temp file left beside the user's CSV
    let strays: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with(".qsv-freqcache-")
        })
        .collect();
    assert!(
        strays.is_empty(),
        "a failed refresh left a temp file behind"
    );
}

// A 0-byte cache used to return silently, leaving the user with a permanently slower run and no
// diagnostic. Adjacent to the atomic-write fix: that stops qsv creating such a file, this makes
// one that already exists legible.
#[test]
fn frequency_empty_cache_is_diagnosed() {
    let (wrk, cache) = version_cache_workdir("frequency_empty_cache_is_diagnosed");
    std::fs::write(&cache, b"").unwrap();

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv");
    let out = cmd.output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "an empty cache must not fail the run");
    assert!(
        stderr.contains("Frequency cache is empty"),
        "expected the empty-cache diagnostic, got:\n{stderr}"
    );
}

// The cache is built in a sibling temp and renamed into place. `tempfile` would create that
// temp 0600 and carry owner-only onto the cache through the rename, so `create_new` is used
// instead - the kernel applies the process umask to the requested 0666, exactly as the
// `fs::write` this replaced did. Same reasoning, and the same fix, as `Config::autoindex` for
// the `.idx` (roborev 4371); this pins it for the frequency cache too.
//
// Derives the expectation from a probe file rather than hardcoding 0644, so the test holds
// under any umask the CI runner happens to have.
#[cfg(unix)]
#[test]
fn frequency_new_cache_has_umask_default_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let wrk = Workdir::new("frequency_new_cache_has_umask_default_permissions");
    wrk.create("in.csv", vec![svec!["h1"], svec!["a"], svec!["b"]]);

    // Pin the INPUT's mode. The cache mode is `umask_default & input`, so leaving the input at
    // whatever the runner's umask produced would make every expectation below umask-dependent -
    // which is exactly how an earlier version of this test passed at umask 022 and failed at 077.
    let input = wrk.path("in.csv");
    std::fs::set_permissions(&input, std::fs::Permissions::from_mode(0o644)).unwrap();

    // what a plainly-created file gets under THIS process's umask
    let probe = wrk.path("probe");
    std::fs::File::create(&probe).unwrap();
    let umask_default = std::fs::metadata(&probe).unwrap().permissions().mode() & 0o777;

    let mut writer = wrk.command("frequency");
    writer.arg("--frequency-jsonl").arg("in.csv");
    wrk.assert_success(&mut writer);

    let cache = wrk.path("in.freq.csv.data.jsonl");
    let actual = std::fs::metadata(&cache).unwrap().permissions().mode() & 0o777;
    assert_eq!(
        actual,
        umask_default & 0o644,
        "a new cache must be the umask default narrowed by the input (got {actual:o}, umask \
         default {umask_default:o}) - a 0600 temp must not leak through the rename"
    );

    // a REFRESH must not revert a deliberately-set mode. 0640 is within the input's 0644, so
    // rule 2 does not narrow it and this holds under any umask.
    let restrictive = 0o640;
    std::fs::set_permissions(&cache, std::fs::Permissions::from_mode(restrictive)).unwrap();
    set_cache_version(&cache, "0.0.1-ancient");
    std::fs::set_permissions(&cache, std::fs::Permissions::from_mode(restrictive)).unwrap();

    let mut heal = wrk.command("frequency");
    heal.arg("in.csv");
    wrk.assert_success(&mut heal);
    let after = std::fs::metadata(&cache).unwrap().permissions().mode() & 0o777;
    assert_eq!(
        after, restrictive,
        "a self-heal must preserve the existing cache's permissions (got {after:o})"
    );

    // and no stray temp survives a successful write
    let strays: Vec<_> = std::fs::read_dir(wrk.path("."))
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with(".qsv-freqcache-")
        })
        .collect();
    assert!(
        strays.is_empty(),
        "a successful write left a temp file behind"
    );
}

// `create_new` has no delete-on-drop, unlike the `NamedTempFile` it replaced, so `TempFileGuard`
// gives that back. The read-only-directory tests above cannot exercise it - there the temp is
// never created at all - so this forces a failure AFTER the temp exists, by putting a directory
// where the cache file belongs so the final rename fails.
#[cfg(unix)]
#[test]
fn frequency_failed_rename_leaves_no_stray_temp() {
    let wrk = Workdir::new("frequency_failed_rename_leaves_no_stray_temp");
    wrk.create("in.csv", vec![svec!["h1"], svec!["a"], svec!["b"]]);

    // a directory at the cache path: create_new succeeds, write succeeds, rename cannot
    let cache = wrk.path("in.freq.csv.data.jsonl");
    std::fs::create_dir(&cache).unwrap();

    let mut cmd = wrk.command("frequency");
    cmd.arg("--frequency-jsonl").arg("in.csv");
    let out = cmd.output().unwrap();
    assert!(
        !out.status.success(),
        "an explicit --frequency-jsonl whose cache cannot be written must fail"
    );

    let strays: Vec<String> = std::fs::read_dir(wrk.path("."))
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with(".qsv-freqcache-"))
        .collect();
    assert!(
        strays.is_empty(),
        "a failed rename must not leave a temp file beside the user's CSV, found: {strays:?}"
    );
}

// The frequency cache holds the DATA - every non-high-cardinality value and its count - not
// byte offsets like an `.idx`. So a deliberately private 0600 CSV whose cache lands at the 0644
// umask default hands its contents to every local user. The cache mode is intersected with the
// input's for that reason. (Long-standing: the `fs::write` this replaced did the same.)
#[cfg(unix)]
#[test]
fn frequency_cache_never_out_permissions_its_source_csv() {
    use std::os::unix::fs::PermissionsExt;

    let wrk = Workdir::new("frequency_cache_never_out_permissions_its_source_csv");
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

    let mut writer = wrk.command("frequency");
    writer.arg("--frequency-jsonl").arg("in.csv");
    wrk.assert_success(&mut writer);

    let cache = wrk.path("in.freq.csv.data.jsonl");
    let mode = std::fs::metadata(&cache).unwrap().permissions().mode() & 0o777;
    // the security property, and it holds under ANY umask: 0600 & anything is within 0600
    assert_eq!(
        mode & 0o077,
        0,
        "a cache derived from a 0600 CSV must not be group- or world-readable (got {mode:o})"
    );

    // the cache really does carry the source values, which is why the mode matters
    let body = std::fs::read_to_string(&cache).unwrap();
    assert!(
        body.contains("measles"),
        "sanity: the cache should contain source values, else this test proves nothing"
    );

    // An intermediate mode is INTERSECTED, not clamped to 0600. Stated as the rule rather than
    // as fixed bits: under a restrictive umask the group bit is absent from the umask default
    // too, so asserting it unconditionally would fail there (and did, at umask 077).
    let group_csv = wrk.path("g.csv");
    std::fs::copy(&input, &group_csv).unwrap();
    std::fs::set_permissions(&group_csv, std::fs::Permissions::from_mode(0o640)).unwrap();
    let mut group_writer = wrk.command("frequency");
    group_writer.arg("--frequency-jsonl").arg("g.csv");
    wrk.assert_success(&mut group_writer);
    let g_mode = std::fs::metadata(wrk.path("g.freq.csv.data.jsonl"))
        .unwrap()
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(
        g_mode,
        umask_default & 0o640,
        "a 0640 CSV must yield the umask default narrowed to 0640 (got {g_mode:o}, umask default \
         {umask_default:o})"
    );
    assert_eq!(
        g_mode & 0o007,
        0,
        "a 0640 CSV must never yield a world-readable cache (got {g_mode:o})"
    );
}

// The cache's mode is now applied to the temp while it is still EMPTY, which is the whole point
// (tightening afterwards leaves the data readable in a shared directory for a window, and an fd
// opened in that window survives the chmod). Moving it earlier introduces its own risk: if the
// resolved mode drops the owner-write bit, an implementation that reopened the temp by path
// would fail. It writes through the fd it already holds, so it does not - this pins that, and
// that a read-only source still yields a complete, readable cache.
#[cfg(unix)]
#[test]
fn frequency_readonly_source_still_yields_a_complete_cache() {
    use std::os::unix::fs::PermissionsExt;

    let wrk = Workdir::new("frequency_readonly_source_still_yields_a_complete_cache");
    wrk.create(
        "in.csv",
        vec![svec!["dx"], svec!["flu"], svec!["flu"], svec!["measles"]],
    );
    let input = wrk.path("in.csv");
    std::fs::set_permissions(&input, std::fs::Permissions::from_mode(0o400)).unwrap();

    let mut writer = wrk.command("frequency");
    writer.arg("--frequency-jsonl").arg("in.csv");
    wrk.assert_success(&mut writer);

    let cache = wrk.path("in.freq.csv.data.jsonl");
    let mode = std::fs::metadata(&cache).unwrap().permissions().mode() & 0o777;
    assert_eq!(
        mode, 0o400,
        "a 0400 source must yield a 0400 cache (got {mode:o})"
    );

    // complete, not truncated by the missing write bit
    let body = std::fs::read_to_string(&cache).unwrap();
    let lines: Vec<&str> = body.lines().filter(|l| !l.is_empty()).collect();
    assert_eq!(
        lines.len(),
        2,
        "expected a metadata line + one entry, got:\n{body}"
    );
    assert!(
        body.contains("measles"),
        "the cache must hold the computed values, got:\n{body}"
    );
    let meta: Value = serde_json::from_str(lines[0]).expect("metadata line must parse");
    assert_eq!(meta["column_count"].as_u64(), Some(1));
}

// The temp is now CREATED at its target mode, so it never exists wider than its final one (an
// fd obtained during a create-then-chmod gap survives every later chmod, so narrowing the gap
// was never enough - the file must not be born wide). The kernel applies the umask to that
// creation request, which can land BELOW a mode the user deliberately set on the cache, so a
// single fd-based fchmod restores it. This pins that restore.
//
// Deterministic under any umask: a cache at 0660 with a 0664 source targets 0660, which the
// common 022 umask narrows to 0640 at creation - so without the widen-back this fails there,
// and the expected result stays 0660 either way because the widen restores the target exactly.
#[cfg(unix)]
#[test]
fn frequency_refresh_restores_a_mode_the_umask_narrowed() {
    use std::os::unix::fs::PermissionsExt;

    let wrk = Workdir::new("frequency_refresh_restores_a_mode_the_umask_narrowed");
    wrk.create(
        "in.csv",
        vec![svec!["h1"], svec!["a"], svec!["a"], svec!["b"]],
    );
    let input = wrk.path("in.csv");
    std::fs::set_permissions(&input, std::fs::Permissions::from_mode(0o664)).unwrap();

    let mut writer = wrk.command("frequency");
    writer.arg("--frequency-jsonl").arg("in.csv");
    wrk.assert_success(&mut writer);

    // a group-shared mode the user chose deliberately; 0660 is within the source's 0664
    let cache = wrk.path("in.freq.csv.data.jsonl");
    let chosen = 0o660;
    set_cache_version(&cache, "0.0.1-ancient");
    std::fs::set_permissions(&cache, std::fs::Permissions::from_mode(chosen)).unwrap();

    let mut heal = wrk.command("frequency");
    heal.arg("in.csv");
    wrk.assert_success(&mut heal);

    let after = std::fs::metadata(&cache).unwrap().permissions().mode() & 0o777;
    assert_eq!(
        after, chosen,
        "a refresh must restore the mode the user set, even when the umask narrowed the creation \
         request below it (got {after:o})"
    );
}

/// A gid this process belongs to that differs from `other`, or `None` if it has only one.
///
/// A minimal CI container often puts the test user in exactly ONE group, in which case the
/// mismatch this test needs cannot be constructed at all - so it skips rather than failing for
/// an unrelated reason.
#[cfg(unix)]
fn other_group_than(other: u32) -> Option<u32> {
    let out = process::Command::new("id").arg("-G").output().ok()?;
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .filter_map(|g| g.parse::<u32>().ok())
        .find(|g| *g != other)
}

// Mode bits are not portable between inodes. The cache is a NEW file, and a new file's group is
// the directory's on macOS/BSD and the process's egid on Linux - never, in general, the source
// CSV's. So an identical 0640 on both can still mean strictly wider access: a CSV readable only
// by group `admin` yielding a cache readable by all of group `staff`. Group bits are granted
// only when the gids match.
//
// This is the case every earlier permissions test missed, because in all of their fixtures the
// source and the temp happened to share a group.
#[cfg(unix)]
#[test]
fn frequency_drops_group_bits_when_the_cache_group_differs() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    let wrk = Workdir::new("frequency_drops_group_bits_when_the_cache_group_differs");
    wrk.create(
        "in.csv",
        vec![svec!["dx"], svec!["flu"], svec!["flu"], svec!["measles"]],
    );

    // the gid a NEW file in this directory actually gets - what the cache will be born with
    let probe = wrk.path("probe");
    std::fs::File::create(&probe).unwrap();
    let probe_meta = std::fs::metadata(&probe).unwrap();
    let new_file_gid = probe_meta.gid();
    // the umask default too - the "other" expectation below is umask-dependent and must be
    // derived, not hardcoded (this assertion failed under umask 077 when it was not)
    let umask_default = probe_meta.permissions().mode() & 0o777;

    let Some(foreign_gid) = other_group_than(new_file_gid) else {
        // single-group environment: the mismatch is not constructible here
        return;
    };

    let input = wrk.path("in.csv");
    if std::os::unix::fs::chown(&input, None, Some(foreign_gid)).is_err() {
        return; // not permitted here; nothing to assert
    }
    std::fs::set_permissions(&input, std::fs::Permissions::from_mode(0o640)).unwrap();

    let mut writer = wrk.command("frequency");
    writer.arg("--frequency-jsonl").arg("in.csv");
    wrk.assert_success(&mut writer);

    let cache = wrk.path("in.freq.csv.data.jsonl");
    let meta = std::fs::metadata(&cache).unwrap();
    let mode = meta.permissions().mode() & 0o777;
    assert_ne!(
        meta.gid(),
        std::fs::metadata(&input).unwrap().gid(),
        "sanity: the cache and source must actually differ in group, else this proves nothing"
    );
    assert_eq!(
        mode & 0o070,
        0,
        "a cache whose group differs from the source's must not be group-readable (got {mode:o}) \
         - identical mode bits on a different group are WIDER access"
    );

    // ...and the cache really does hold the source values, which is why it matters
    let body = std::fs::read_to_string(&cache).unwrap();
    assert!(
        body.contains("measles"),
        "sanity: cache should hold source values"
    );

    // This 0644 fixture keeps its other-read bit, but NOT because "other" means the same set
    // of users on both files - it does not, which is exactly what the 0604 case below pins.
    // It survives because 0644 grants read to its GROUP as well as to other: every user who
    // could reach the cache through its other class could already read the source through one
    // class or the other, so nothing is widened. Change this fixture to 0604 and the bit must
    // disappear. The resulting 0604 cache looks odd but is right; pinned so nobody "tidies" it.
    let pub_csv = wrk.path("p.csv");
    std::fs::copy(&input, &pub_csv).unwrap();
    std::os::unix::fs::chown(&pub_csv, None, Some(foreign_gid)).unwrap();
    std::fs::set_permissions(&pub_csv, std::fs::Permissions::from_mode(0o644)).unwrap();
    let mut pub_writer = wrk.command("frequency");
    pub_writer.arg("--frequency-jsonl").arg("p.csv");
    wrk.assert_success(&mut pub_writer);
    let p_mode = std::fs::metadata(wrk.path("p.freq.csv.data.jsonl"))
        .unwrap()
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(
        p_mode,
        (umask_default & 0o644) & 0o704,
        "a foreign-group cache keeps owner and OTHER bits and drops only the group ones (got \
         {p_mode:o}, umask default {umask_default:o})"
    );
    assert_eq!(
        p_mode & 0o070,
        0,
        "group bits must still be dropped on a foreign group (got {p_mode:o})"
    );

    // ...but an OTHER bit only survives where the source grants it to its own group TOO.
    // Unix picks exactly one class - owner, else group, else other - with no fallthrough, so a
    // 0604 source DENIES its own group while allowing everyone else (the "block this group"
    // idiom). Copying that 0604 onto a cache with a different group would put those excluded
    // users in the OTHER class and let them in: identical bits, wider access. Umask-independent,
    // since the expectation is "no other bits at all".
    let denied_csv = wrk.path("d.csv");
    std::fs::copy(&input, &denied_csv).unwrap();
    std::os::unix::fs::chown(&denied_csv, None, Some(foreign_gid)).unwrap();
    std::fs::set_permissions(&denied_csv, std::fs::Permissions::from_mode(0o604)).unwrap();
    let mut denied_writer = wrk.command("frequency");
    denied_writer.arg("--frequency-jsonl").arg("d.csv");
    wrk.assert_success(&mut denied_writer);
    let d_mode = std::fs::metadata(wrk.path("d.freq.csv.data.jsonl"))
        .unwrap()
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(
        d_mode & 0o007,
        0,
        "a 0604 source denies its own group, so the cache must not grant OTHER either (got \
         {d_mode:o}) - on a foreign group those are the same excluded users"
    );
    assert_eq!(
        d_mode & 0o070,
        0,
        "and its group bits stay clear too (got {d_mode:o})"
    );

    // no probe file from the implementation survives
    let strays: Vec<String> = std::fs::read_dir(wrk.path("."))
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with(".qsv-freqprobe-") || n.starts_with(".qsv-freqcache-"))
        .collect();
    assert!(
        strays.is_empty(),
        "left temp/probe files behind: {strays:?}"
    );
}

// A full frequency-cache hit must report the input's row count for <ALL_UNIQUE> columns. It used
// to re-derive it by summing the first non-ALL_UNIQUE column's counts, which under --no-nulls
// leaves out that column's NULLs (here: 3 instead of 5). `a` must come BEFORE `id` to hit it.
#[test]
fn frequency_cache_hit_all_unique_count_is_the_row_count() {
    let wrk = Workdir::new("frequency_cache_hit_all_unique_count_is_the_row_count");
    wrk.create(
        "data.csv",
        vec![
            svec!["a", "id"],
            svec!["x", "1"],
            svec!["", "2"],
            svec!["x", "3"],
            svec!["y", "4"],
            svec!["", "5"],
        ],
    );
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .args(["--cardinality", "--stats-jsonl"])
        .arg("data.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut write = wrk.command("frequency");
    write
        .args(["--no-nulls", "--frequency-jsonl"])
        .arg("data.csv");
    let computed: Vec<Vec<String>> = wrk.read_stdout(&mut write);

    let mut hit = wrk.command("frequency");
    hit.arg("--no-nulls").arg("data.csv");
    let (cached, stderr): (Vec<Vec<String>>, String) =
        wrk.read_stdout_and_stderr_on_success(&mut hit);
    assert!(
        stderr.contains("Frequency cache hit"),
        "second run must be served from the cache, got:\n{stderr}"
    );

    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["a", "x", "2", "66.66667", "1"],
        svec!["a", "y", "1", "33.33333", "2"],
        svec!["id", "<ALL_UNIQUE>", "5", "100", "0"],
    ];
    assert_eq!(computed, expected);
    assert_eq!(cached, expected, "cache hit must match the computed output");
}

// The stats cache's cardinality is case-SENSITIVE, so `cardinality == rowcount` cannot prove a
// column is unique once --ignore-case folds `a`/`A` together. The <ALL_UNIQUE> shortcut used to
// fire anyway and discard the real distribution. Integer columns (no letters) keep it.
#[test]
fn frequency_ignore_case_does_not_short_circuit_to_all_unique() {
    let wrk = Workdir::new("frequency_ignore_case_does_not_short_circuit_to_all_unique");
    wrk.create(
        "data.csv",
        vec![
            svec!["email", "id"],
            svec!["Bob@x.com", "101"],
            svec!["bob@x.com", "102"],
            svec!["amy@x.com", "103"],
        ],
    );
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .args(["--cardinality", "--stats-jsonl"])
        .arg("data.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("frequency");
    cmd.args(["--ignore-case", "--select", "email,id"])
        .arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["field", "value", "count", "percentage", "rank"],
        svec!["email", "bob@x.com", "2", "66.66667", "1"],
        svec!["email", "amy@x.com", "1", "33.33333", "2"],
        // an Integer column has no letters to fold, so it keeps the shortcut
        svec!["id", "<ALL_UNIQUE>", "3", "100", "0"],
    ];
    assert_eq!(got, expected);
}

// The Frequent Items path must lay out NULL, Other and percentages exactly like the exact path
// (only the bare "Other" label differs). NULLs used to be fed into the sketch: they took a
// --limit slot, left a gap in the ranks, and were folded into Other over a non-NULL
// denominator (percentages summing to > 100). No count ties, and a stream far below the sketch's
// map size, so the sketch's estimates are exact and the comparison is deterministic.
#[test]
#[cfg(not(target_endian = "big"))]
fn frequency_frequent_items_null_and_other_match_exact() {
    let wrk = Workdir::new("frequency_frequent_items_null_and_other_match_exact");
    let mut rows = vec![svec!["c", "d"]];
    for v in ["x", "x", "x", "x", "y", "y", "z", "", "", ""] {
        rows.push(svec![v, "1"]);
    }
    wrk.create("data.csv", rows);

    let strip_other_count = |rows: Vec<Vec<String>>| -> Vec<Vec<String>> {
        rows.into_iter()
            .map(|mut r| {
                if r[1].starts_with("Other (") {
                    r[1] = "Other".to_string();
                }
                r
            })
            .collect()
    };

    for pct_nulls in [false, true] {
        for limit in ["1", "2", "3", "-2", "0"] {
            let mut exact = wrk.command("frequency");
            exact.args(["--select", "c", "--limit", limit]);
            let mut fi = wrk.command("frequency");
            fi.args([
                "--select",
                "c",
                "--limit",
                limit,
                "--sketch-method",
                "frequent_items",
            ]);
            if pct_nulls {
                exact.arg("--pct-nulls");
                fi.arg("--pct-nulls");
            }
            exact.arg("data.csv");
            fi.arg("data.csv");
            let exact_rows = strip_other_count(wrk.read_stdout(&mut exact));
            let fi_rows: Vec<Vec<String>> = wrk.read_stdout(&mut fi);
            assert_eq!(
                fi_rows, exact_rows,
                "frequent_items must match exact (--limit {limit}, --pct-nulls {pct_nulls})"
            );
        }
    }
}

// Without a stats cache, nullcount is unknown and there is no row count, so JSON must report
// nullcount / sparsity / uniqueness_ratio as null - not a fabricated 0, which reads as "no NULLs"
// and "no distinct values" (uniqueness_ratio 0.0 for an all-distinct column).
#[test]
fn frequency_json_unknown_stats_are_null() {
    let wrk = Workdir::new("frequency_json_unknown_stats_are_null");
    wrk.create(
        "data.csv",
        vec![svec!["id"], svec!["1"], svec!["2"], svec!["3"]],
    );
    let mut cmd = wrk.command("frequency");
    cmd.env("QSV_STATSCACHE_MODE", "none")
        .arg("--json")
        .arg("data.csv");
    let got: String = wrk.stdout_on_success(&mut cmd);
    let v: Value = serde_json::from_str(&got).unwrap();
    let field = &v["fields"][0];
    assert_eq!(field["cardinality"], 3);
    for key in ["nullcount", "sparsity", "uniqueness_ratio"] {
        assert!(
            field[key].is_null(),
            "{key} must be null when unknown, got {}",
            field[key]
        );
    }
}

// The frequency cache stores values as JSON strings, so a non-UTF8 value could only be written
// lossily: Latin-1 `P\xe9` and `P\xe8` both read back as `P\u{FFFD}`, so a cache hit MERGED them
// (`P\u{FFFD},3`) and shifted every other rank. Such a column is now cached as a `<NON_UTF8>`
// sentinel and recomputed on a cache hit, while the other columns are still served from cache.
#[test]
fn frequency_cache_does_not_merge_non_utf8_values() {
    let wrk = Workdir::new("frequency_cache_does_not_merge_non_utf8_values");
    std::fs::write(
        wrk.path("data.csv"),
        b"name,city\nP\xe9,a\nP\xe8,a\nP\xe9,b\nQ,b\nQ,a\n",
    )
    .unwrap();
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .args(["--cardinality", "--stats-jsonl"])
        .arg("data.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut write = wrk.command("frequency");
    write.arg("--frequency-jsonl").arg("data.csv");
    let computed = write.output().unwrap();
    assert!(
        computed.status.success(),
        "{}",
        String::from_utf8_lossy(&computed.stderr)
    );

    let cache = std::fs::read_to_string(wrk.path("data.freq.csv.data.jsonl")).unwrap();
    assert!(
        cache.contains(r#""field":"name","cardinality":3,"frequencies":[{"value":"<NON_UTF8>""#),
        "the non-UTF8 column must be cached as a <NON_UTF8> sentinel, got:\n{cache}"
    );
    assert!(
        !cache.contains('\u{FFFD}'),
        "no value may be written lossily, got:\n{cache}"
    );

    let mut hit = wrk.command("frequency");
    hit.arg("data.csv");
    let cached = hit.output().unwrap();
    let stderr = String::from_utf8_lossy(&cached.stderr);
    assert!(cached.status.success(), "{stderr}");
    assert!(
        stderr.contains("Partial frequency cache hit: 1/2 columns from cache"),
        "`city` must come from the cache and `name` be recomputed, got:\n{stderr}"
    );

    let expected: &[u8] = b"field,value,count,percentage,rank\n\
        name,P\xe9,2,40,1\n\
        name,Q,2,40,1\n\
        name,P\xe8,1,20,2\n\
        city,a,3,60,1\n\
        city,b,2,40,2\n";
    // compare raw bytes: a lossy conversion would map P\xe9 and P\xe8 to the same text
    assert_eq!(
        computed.stdout,
        expected,
        "computed output (lossy view: {})",
        String::from_utf8_lossy(&computed.stdout)
    );
    assert_eq!(
        cached.stdout, computed.stdout,
        "a cache hit must reproduce the computed output byte for byte"
    );
}

// The stats cache counts UNTRIMMED values, and the default trim can only merge them (` a` and
// `a`). So `cardinality == rowcount` proved the raw values unique, not the trimmed ones, and the
// <ALL_UNIQUE> shortcut used to replace a real distribution (`a,2` / `A,1`) with one sentinel row.
// A candidate column in which some value changes when trimmed is now counted in full; a clean
// all-unique column keeps the shortcut, and --no-trim (nothing merges) keeps it too.
#[test]
fn frequency_all_unique_demoted_when_trim_changes_a_value() {
    let wrk = Workdir::new("frequency_all_unique_demoted_when_trim_changes_a_value");
    wrk.create(
        "data.csv",
        vec![
            svec!["v", "id", "w"],
            svec!["a", "1", "2"],
            svec![" a", "2", "3"],
            svec!["A", "3", "4"],
        ],
    );
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .args(["--cardinality", "--stats-jsonl"])
        .arg("data.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("frequency");
    cmd.args(["--select", "v,id"]).arg("data.csv");
    let (got, stderr): (Vec<Vec<String>>, String) = wrk.read_stdout_and_stderr_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["field", "value", "count", "percentage", "rank"],
            svec!["v", "a", "2", "66.66667", "1"],
            svec!["v", "A", "1", "33.33333", "2"],
            svec!["id", "<ALL_UNIQUE>", "3", "100", "0"],
        ]
    );
    assert!(
        stderr.contains("Counted in full instead of <ALL_UNIQUE>: v."),
        "the demotion must be reported, got:\n{stderr}"
    );

    // --no-trim: nothing is merged, so raw-unique IS unique and the shortcut stands
    let mut no_trim = wrk.command("frequency");
    no_trim.args(["--no-trim", "--select", "v"]).arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut no_trim);
    assert_eq!(
        got,
        vec![
            svec!["field", "value", "count", "percentage", "rank"],
            svec!["v", "<ALL_UNIQUE>", "3", "100", "0"],
        ]
    );

    // weighted counting tallies candidates anyway; the sentinel must not stand in for them
    let mut weighted = wrk.command("frequency");
    weighted
        .args(["--weight", "w", "--select", "v,id"])
        .arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut weighted);
    assert_eq!(
        got,
        vec![
            svec!["field", "value", "count", "percentage", "rank"],
            svec!["v", "a", "5", "55.55556", "1"],
            svec!["v", "A", "4", "44.44444", "2"],
            svec!["id", "<ALL_UNIQUE>", "9", "100", "0"],
        ]
    );

    // the frequency cache must not record the demoted column as <ALL_UNIQUE>
    let mut cache_cmd = wrk.command("frequency");
    cache_cmd
        .args(["--frequency-jsonl", "--select", "v,id"])
        .arg("data.csv");
    wrk.assert_success(&mut cache_cmd);
    let fields = decode_cache_fields(&wrk.path("data.freq.csv.data.jsonl"));
    assert_eq!(fields[0]["field"], "v");
    assert_ne!(fields[0]["frequencies"][0]["value"], "<ALL_UNIQUE>");
    assert_eq!(fields[1]["frequencies"][0]["value"], "<ALL_UNIQUE>");
}

// Parallel (indexed) path: the trim-changed value and its unpadded twin land in DIFFERENT chunks
// (CPU-based chunking, 400 rows / 4 jobs = 100-row chunks), so only an OR of every chunk's
// trim-change flags demotes the column; the recount pass then has to merge across chunks.
#[test]
fn frequency_all_unique_demotion_across_parallel_chunks() {
    let wrk = Workdir::new("frequency_all_unique_demotion_across_parallel_chunks");
    let mut rows = vec![svec!["code", "id"]];
    for i in 1..400 {
        rows.push(vec![format!("c{i}"), i.to_string()]);
    }
    rows.push(svec![" c1", "400"]); // last chunk; its twin `c1` is in the first
    wrk.create_indexed("data.csv", rows);
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .args(["--cardinality", "--stats-jsonl"])
        .arg("data.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("frequency");
    cmd.env("QSV_FREQ_CHUNK_MEMORY_MB", "-1")
        .args(["--jobs", "4", "--limit", "1"])
        .arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["field", "value", "count", "percentage", "rank"],
            svec!["code", "c1", "2", "0.5", "1"],
            svec!["code", "Other (398)", "398", "99.5", "0"],
            svec!["id", "<ALL_UNIQUE>", "400", "100", "0"],
        ]
    );
}

// GUARD: refreshing a version-stale cache must keep the HIGH_CARDINALITY thresholds the cache was
// BUILT with. A plain run only reads its --high-card-* settings under --frequency-jsonl, so the
// refresh used to rewrite a custom-threshold cache with the defaults (100 / 90%), turning every
// column the custom thresholds had kept in full into a <HIGH_CARDINALITY> sentinel that is then
// recomputed on every later run.
#[test]
fn frequency_self_heal_keeps_the_cache_thresholds() {
    let wrk = Workdir::new("frequency_self_heal_keeps_the_cache_thresholds");
    // `category` has 19 distinct values in 20 rows: above the default effective threshold
    // min(100, 90% of 20 = 18), but within a custom min(1000, 100% of 20 = 20).
    let mut rows = vec![svec!["id", "category"]];
    for i in 1..=20 {
        rows.push(vec![
            format!("item_{i}"),
            format!("cat_{}", if i <= 19 { i } else { 1 }),
        ]);
    }
    wrk.create("in.csv", rows);
    let mut writer = wrk.command("frequency");
    writer
        .args([
            "--frequency-jsonl",
            "--high-card-threshold",
            "1000",
            "--high-card-pct",
            "100",
        ])
        .arg("in.csv");
    wrk.assert_success(&mut writer);
    let cache = wrk.path("in.freq.csv.data.jsonl");
    let category_is_full = |cache: &std::path::Path| {
        let fields = decode_cache_fields(cache);
        fields[1]["field"] == "category" && fields[1]["frequencies"].as_array().unwrap().len() == 19
    };
    assert!(
        category_is_full(&cache),
        "setup: the custom thresholds keep `category` in full"
    );

    set_cache_version(&cache, "0.0.1-ancient");
    let mut heal = wrk.command("frequency");
    heal.arg("in.csv");
    let stderr = wrk.output_stderr(&mut heal);
    assert!(
        stderr.contains("written by qsv 0.0.1-ancient"),
        "expected the stale-version diagnostic, got:\n{stderr}"
    );
    assert_eq!(
        cache_meta(&cache, "qsv_version").as_str().unwrap(),
        env!("CARGO_PKG_VERSION"),
        "the stale cache should have been refreshed"
    );
    assert_eq!(cache_meta(&cache, "flag_high_card_threshold"), 1000);
    assert_eq!(cache_meta(&cache, "flag_high_card_pct"), 100);
    assert!(
        category_is_full(&cache),
        "the refresh must not demote `category` to <HIGH_CARDINALITY>"
    );
}

// A parallel worker that panics (qsv ships with panic = "unwind") drops its channel sender without
// sending a table or recording a read error, so the fold used to end early and print a PARTIAL
// frequency table as if it were complete. Every parallel pass now checks that it folded every
// chunk. The panic is injected through a debug-build-only hook, so this test is too.
#[test]
#[cfg(debug_assertions)]
fn frequency_parallel_worker_panic_is_an_error() {
    // qsv caps --jobs/QSV_MAX_JOBS at the CPU count, and 1 job takes the sequential path, which
    // has no workers to panic - so this needs >= 2 cores (same guard as
    // moarstats_parallel_path_matches_sequential).
    let cores = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
    if cores < 2 {
        eprintln!(
            "skipping frequency_parallel_worker_panic_is_an_error: needs >= 2 cores to exercise \
             the parallel path (have {cores})"
        );
        return;
    }
    let wrk = Workdir::new("frequency_parallel_worker_panic_is_an_error");
    let mut rows = vec![svec!["code", "w"]];
    for i in 0..400 {
        rows.push(vec![format!("c{}", i % 7), "1".to_string()]);
    }
    wrk.create_indexed("data.csv", rows);

    for weighted in [false, true] {
        let mut cmd = wrk.command("frequency");
        // pin 2 jobs regardless of the caller's QSV_MAX_JOBS (1 would take the sequential path)
        cmd.env("QSV_MAX_JOBS", "2")
            .env("QSV_FREQ_CHUNK_MEMORY_MB", "-1")
            .env("QSV_TEST_FREQ_PANIC_CHUNK", "0")
            .args(["--jobs", "2", "--select", "code"]);
        if weighted {
            cmd.args(["--weight", "w"]);
        }
        cmd.arg("data.csv");
        let got = wrk.output(&mut cmd);
        let stderr = String::from_utf8_lossy(&got.stderr);
        assert!(
            !got.status.success(),
            "a lost chunk must fail the run (weighted={weighted}), got stdout:\n{}",
            String::from_utf8_lossy(&got.stdout)
        );
        assert!(
            stderr.contains("1 of 2 parallel chunks failed"),
            "expected the lost-chunk error (weighted={weighted}), got:\n{stderr}"
        );
    }
}

#[test]
fn frequency_all_unique_piped_stdin() {
    // CSV output didn't save stdin to a temp file (only JSON output did), so the stats cache
    // and row count behind the <ALL_UNIQUE> shortcut were unavailable and an all-unique
    // column printed its top values instead, unlike the same data from a file
    let wrk = Workdir::new("frequency_all_unique_piped_stdin");
    let mut cmd = wrk.command("frequency");
    cmd.args(["-s", "id,grp", "-"]);
    let output = wrk.output_with_piped_stdin(&mut cmd, crate::workdir::piped_stdin_csv().into());
    assert!(output.status.success(), "{output:?}");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let id_rows: Vec<&str> = stdout.lines().filter(|l| l.starts_with("id,")).collect();
    assert_eq!(
        id_rows,
        [format!(
            "id,<ALL_UNIQUE>,{},100,0",
            crate::workdir::PIPED_STDIN_ROWS
        )]
    );
    let grp_rows = stdout.lines().filter(|l| l.starts_with("grp,")).count();
    assert_eq!(grp_rows, 4);
}

#[test]
fn frequency_piped_stdin_keeps_default_delimiter() {
    // stdin is saved to a temp file for the stats pass; that spool must still be read with
    // stdin's delimiter (QSV_DEFAULT_DELIMITER), not as a comma-delimited .csv
    let wrk = Workdir::new("frequency_piped_stdin_keeps_default_delimiter");
    let mut cmd = wrk.command("frequency");
    cmd.env("QSV_DEFAULT_DELIMITER", ";");
    let output = wrk.output_with_piped_stdin(&mut cmd, b"a;b\n1;x\n2;y\n2;y\n".to_vec());
    assert!(output.status.success(), "{output:?}");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let fields: std::collections::BTreeSet<&str> = stdout
        .lines()
        .skip(1)
        .filter_map(|l| l.split(';').next())
        .collect();
    assert_eq!(fields, ["a", "b"].into_iter().collect(), "{stdout}");
}

// A stats cache written before the resolved delimiter was recorded has an empty
// `flag_delimiter` unless --delimiter was passed. This one was built under QSV_SNIFF_DELIMITER
// (three semicolon-separated columns). `frequency` without the variable reads one
// comma-delimited column, and must regenerate the stats instead of taking that cache: with
// its own stats the all-unique column collapses to <ALL_UNIQUE>.
#[test]
fn frequency_refuses_a_stats_cache_with_an_unrecorded_delimiter() {
    let wrk = Workdir::new("frequency_refuses_a_stats_cache_with_an_unrecorded_delimiter");
    let rows: String = (0..60)
        .map(|i| format!("k{:02};{};row{i}\n", (i * 7) % 60, i * 2))
        .collect();
    wrk.create_from_string("in.csv", &format!("x;y;z\n{rows}"));
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .env("QSV_SNIFF_DELIMITER", "1")
        .args(["in.csv", "--everything", "--stats-jsonl"]);
    wrk.assert_success(&mut stats_cmd);

    let sidecar = wrk.path("in.stats.csv.json");
    let mut meta: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&sidecar).unwrap()).unwrap();
    assert_eq!(meta["flag_delimiter"], ";");
    meta["flag_delimiter"] = "".into();
    std::fs::write(&sidecar, serde_json::to_string_pretty(&meta).unwrap()).unwrap();
    // rewrite the JSONL after the sidecar, so it is not the older of the two
    let jsonl = wrk.path("in.stats.csv.data.jsonl");
    std::fs::write(&jsonl, std::fs::read_to_string(&jsonl).unwrap()).unwrap();

    let mut cmd = wrk.command("frequency");
    cmd.arg("in.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert_eq!(got.len(), 2, "{got:?}");
    assert_eq!([&got[1][0], &got[1][1]], ["x;y;z", "<ALL_UNIQUE>"]);
}

// #5214: frequency's stats lookup must not fail when the input's directory is read-only.
#[cfg(unix)]
#[test]
fn frequency_read_only_input_directory() {
    use std::os::unix::fs::PermissionsExt;

    let wrk = Workdir::new("frequency_read_only_input_directory");
    wrk.create_subdir("ro").unwrap();
    // `id` is reported as <ALL_UNIQUE> only if the stats computed for this run are used
    wrk.create(
        "ro/data.csv",
        vec![
            svec!["id", "v"],
            svec!["1", "a"],
            svec!["2", "b"],
            svec!["3", "a"],
        ],
    );
    let ro_dir = wrk.path("ro");
    std::fs::set_permissions(&ro_dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    // root ignores directory permissions, so the directory is not read-only for it
    let probe = ro_dir.join("probe");
    let is_read_only = std::fs::File::create(&probe).is_err();
    let _ = std::fs::remove_file(&probe);

    let mut cmd = wrk.command("frequency");
    cmd.arg("ro/data.csv");
    let output = wrk.output(&mut cmd);
    let leftovers: Vec<_> = std::fs::read_dir(&ro_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();

    // restore before asserting, so a failure still leaves a removable workdir
    std::fs::set_permissions(&ro_dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    if !is_read_only {
        return;
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "frequency failed: {stderr}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "field,value,count,percentage,rank\nid,<ALL_UNIQUE>,3,100,0\nv,a,2,66.66667,1\nv,b,1,33.\
         33333,2\n"
    );
    assert_eq!(leftovers, ["data.csv"]);
}

// #5214: `--frequency-jsonl` writes its cache beside the input, so it still needs a writable
// directory.
#[cfg(unix)]
#[test]
fn frequency_jsonl_in_read_only_input_directory_is_an_error() {
    use std::os::unix::fs::PermissionsExt;

    let wrk = Workdir::new("frequency_jsonl_in_read_only_input_directory_is_an_error");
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

    let mut cmd = wrk.command("frequency");
    cmd.args(["--frequency-jsonl", "ro/data.csv"]);
    let output = wrk.output(&mut cmd);
    let leftovers: Vec<_> = std::fs::read_dir(&ro_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();

    // restore before asserting, so a failure still leaves a removable workdir
    std::fs::set_permissions(&ro_dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    if !is_read_only {
        return;
    }

    assert!(!output.status.success());
    assert_eq!(leftovers, ["data.csv"]);
}

#[test]
fn frequency_indexed_no_data_rows() {
    // regression: with an index, a CSV with only a header row lost every column, unlike the
    // same run without an index
    let wrk = Workdir::new("frequency_indexed_no_data_rows");
    wrk.create("in.csv", vec![svec!["h1", "h2"]]);

    let run = |extra: &[&str]| {
        let mut cmd = wrk.command("frequency");
        cmd.args(["in.csv", "--jobs", "4"]).args(extra);
        let o = wrk.output(&mut cmd);
        assert_eq!(o.status.code(), Some(0));
        String::from_utf8(o.stdout).unwrap()
    };

    for indexed in [false, true] {
        if indexed {
            let mut cmd = wrk.command("index");
            cmd.arg("in.csv");
            wrk.assert_success(&mut cmd);
        }

        assert_eq!(
            run(&[]),
            "field,value,count,percentage,rank\nh1,<ALL_UNIQUE>,0,100,0\nh2,<ALL_UNIQUE>,0,100,0\n",
            "indexed: {indexed}"
        );
        // the weight column itself is left out
        assert_eq!(
            run(&["--weight", "h2"]),
            "field,value,count,percentage,rank\nh1,<ALL_UNIQUE>,0,100,0\n",
            "indexed: {indexed}"
        );

        let json: serde_json::Value = serde_json::from_str(&run(&["--json"])).unwrap();
        assert_eq!(json["fieldcount"], 2, "indexed: {indexed}");
        let fields = json["fields"].as_array().unwrap();
        let names: Vec<_> = fields
            .iter()
            .map(|f| f["field"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["h1", "h2"], "indexed: {indexed}");
    }
}
