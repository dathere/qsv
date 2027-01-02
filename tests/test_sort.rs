use std::cmp;

use crate::{Csv, CsvData, qcheck, workdir::Workdir};

fn prop_sort(name: &str, rows: CsvData, headers: bool, faster: bool) -> bool {
    let wrk = Workdir::new(name);
    wrk.create("in.csv", rows.clone());

    let mut cmd = wrk.command("sort");
    cmd.arg("in.csv");
    if !headers {
        cmd.arg("--no-headers");
    }

    if faster {
        cmd.arg("--faster");
    }

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let mut expected = rows.to_vecs();
    let headers = if headers && !expected.is_empty() {
        expected.remove(0)
    } else {
        vec![]
    };
    expected.sort_by(|r1, r2| iter_cmp(r1.iter(), r2.iter()));
    if !headers.is_empty() {
        expected.insert(0, headers);
    }
    rassert_eq!(got, expected)
}

#[test]
fn prop_sort_headers() {
    fn p(rows: CsvData) -> bool {
        prop_sort("prop_sort_headers", rows, true, false)
    }
    qcheck(p as fn(CsvData) -> bool);
}

#[test]
fn prop_sort_headers_faster() {
    fn p(rows: CsvData) -> bool {
        prop_sort("prop_sort_headers", rows, true, true)
    }
    qcheck(p as fn(CsvData) -> bool);
}

#[test]
fn prop_sort_no_headers() {
    fn p(rows: CsvData) -> bool {
        prop_sort("prop_sort_no_headers", rows, false, false)
    }
    qcheck(p as fn(CsvData) -> bool);
}

#[test]
fn prop_sort_no_headers_faster() {
    fn p(rows: CsvData) -> bool {
        prop_sort("prop_sort_no_headers", rows, false, true)
    }
    qcheck(p as fn(CsvData) -> bool);
}

#[test]
fn sort_select() {
    let wrk = Workdir::new("sort_select");
    wrk.create("in.csv", vec![svec!["1", "b"], svec!["2", "a"]]);

    let mut cmd = wrk.command("sort");
    cmd.arg("--no-headers")
        .args(["--select", "2"])
        .arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["2", "a"], svec!["1", "b"]];
    assert_eq!(got, expected);
}

#[test]
fn sort_numeric() {
    let wrk = Workdir::new("sort_numeric");
    wrk.create(
        "in.csv",
        vec![
            svec!["N", "S"],
            svec!["10", "a"],
            svec!["LETTER", "b"],
            svec!["2", "c"],
            svec!["1", "d"],
        ],
    );

    let mut cmd = wrk.command("sort");
    cmd.arg("-N").arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["N", "S"],
        //Non-numerics should be put first
        svec!["LETTER", "b"],
        svec!["1", "d"],
        svec!["2", "c"],
        svec!["10", "a"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sort_numeric_faster() {
    let wrk = Workdir::new("sort_numeric_faster");
    wrk.create(
        "in.csv",
        vec![
            svec!["N", "S"],
            svec!["10", "a"],
            svec!["LETTER", "b"],
            svec!["2", "c"],
            svec!["1", "d"],
        ],
    );

    let mut cmd = wrk.command("sort");
    cmd.arg("-N").arg("--faster").arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["N", "S"],
        //Non-numerics should be put first
        svec!["LETTER", "b"],
        svec!["1", "d"],
        svec!["2", "c"],
        svec!["10", "a"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sort_numeric_non_natural() {
    let wrk = Workdir::new("sort_numeric_non_natural");
    wrk.create(
        "in.csv",
        vec![
            svec!["N", "S"],
            svec!["8.33", "a"],
            svec!["5", "b"],
            svec!["LETTER", "c"],
            svec!["7.4", "d"],
            svec!["3.33", "e"],
        ],
    );

    let mut cmd = wrk.command("sort");
    cmd.arg("-N").arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["N", "S"],
        //Non-numerics should be put first
        svec!["LETTER", "c"],
        svec!["3.33", "e"],
        svec!["5", "b"],
        svec!["7.4", "d"],
        svec!["8.33", "a"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sort_numeric_non_natural_faster() {
    let wrk = Workdir::new("sort_numeric_non_natural_faster");
    wrk.create(
        "in.csv",
        vec![
            svec!["N", "S"],
            svec!["8.33", "a"],
            svec!["5", "b"],
            svec!["LETTER", "c"],
            svec!["7.4", "d"],
            svec!["3.33", "e"],
        ],
    );

    let mut cmd = wrk.command("sort");
    cmd.arg("-N").arg("--faster").arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["N", "S"],
        //Non-numerics should be put first
        svec!["LETTER", "c"],
        svec!["3.33", "e"],
        svec!["5", "b"],
        svec!["7.4", "d"],
        svec!["8.33", "a"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sort_case_insensitive() {
    let wrk = Workdir::new("sort_case_insensitive");
    wrk.create(
        "in.csv",
        vec![
            svec!["col1", "col2"],
            svec!["n", "s"],
            svec!["Alpha", "baBa"],
            svec!["aLPHA", "BABA"],
            svec!["N", "S"],
            svec!["n", "S"],
        ],
    );

    let mut cmd = wrk.command("sort");
    cmd.arg("--ignore-case").arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["col1", "col2"],
        svec!["Alpha", "baBa"],
        svec!["aLPHA", "BABA"],
        svec!["n", "s"],
        svec!["N", "S"],
        svec!["n", "S"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sort_case_insensitive_faster() {
    let wrk = Workdir::new("sort_case_insensitive_faster");
    wrk.create(
        "in.csv",
        vec![
            svec!["col1", "col2"],
            svec!["n", "s"],
            svec!["Alpha", "baBa"],
            svec!["aLPHA", "BABA"],
            svec!["N", "S"],
            svec!["n", "S"],
        ],
    );

    let mut cmd = wrk.command("sort");
    cmd.arg("--ignore-case").arg("--faster").arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["col1", "col2"],
        svec!["Alpha", "baBa"],
        svec!["aLPHA", "BABA"],
        svec!["n", "s"],
        svec!["N", "S"],
        svec!["n", "S"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sort_case_sensitive() {
    let wrk = Workdir::new("sort_case_sensitive");
    wrk.create(
        "in.csv",
        vec![
            svec!["col1", "col2"],
            svec!["n", "s"],
            svec!["Alpha", "baBa"],
            svec!["aLPHA", "BABA"],
            svec!["N", "S"],
            svec!["n", "S"],
        ],
    );

    let mut cmd = wrk.command("sort");
    cmd.arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["col1", "col2"],
        svec!["Alpha", "baBa"],
        svec!["N", "S"],
        svec!["aLPHA", "BABA"],
        svec!["n", "S"],
        svec!["n", "s"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sort_case_sensitive_faster() {
    let wrk = Workdir::new("sort_case_sensitive_faster");
    wrk.create(
        "in.csv",
        vec![
            svec!["col1", "col2"],
            svec!["n", "s"],
            svec!["Alpha", "baBa"],
            svec!["aLPHA", "BABA"],
            svec!["N", "S"],
            svec!["n", "S"],
        ],
    );

    let mut cmd = wrk.command("sort");
    cmd.arg("--faster").arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["col1", "col2"],
        svec!["Alpha", "baBa"],
        svec!["N", "S"],
        svec!["aLPHA", "BABA"],
        svec!["n", "S"],
        svec!["n", "s"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sort_reverse() {
    let wrk = Workdir::new("sort_reverse");
    wrk.create(
        "in.csv",
        vec![svec!["R", "S"], svec!["1", "b"], svec!["2", "a"]],
    );

    let mut cmd = wrk.command("sort");
    cmd.arg("-R").arg("--no-headers").arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["R", "S"], svec!["2", "a"], svec!["1", "b"]];
    assert_eq!(got, expected);
}

#[test]
fn sort_reverse_faster() {
    let wrk = Workdir::new("sort_reverse_faster");
    wrk.create(
        "in.csv",
        vec![svec!["R", "S"], svec!["1", "b"], svec!["2", "a"]],
    );

    let mut cmd = wrk.command("sort");
    cmd.arg("-R")
        .arg("--no-headers")
        .arg("--faster")
        .arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["R", "S"], svec!["2", "a"], svec!["1", "b"]];
    assert_eq!(got, expected);
}

#[test]
fn sort_uniq() {
    let wrk = Workdir::new("sort_unique");
    wrk.create(
        "in.csv",
        vec![
            svec!["number", "letter"],
            svec!["2", "c"],
            svec!["1", "a"],
            svec!["3", "f"],
            svec!["2", "b"],
            svec!["1", "d"],
            svec!["2", "e"],
        ],
    );

    let mut cmd = wrk.command("sort");
    cmd.arg("-u").args(["-s", "number"]).arg("-N").arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["number", "letter"],
        svec!["1", "a"],
        svec!["2", "c"],
        svec!["3", "f"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sort_uniq_faster() {
    let wrk = Workdir::new("sort_unique_faster");
    wrk.create(
        "in.csv",
        vec![
            svec!["number", "letter"],
            svec!["2", "c"],
            svec!["1", "a"],
            svec!["3", "f"],
            svec!["2", "b"],
            svec!["1", "d"],
            svec!["2", "e"],
        ],
    );

    let mut cmd = wrk.command("sort");
    cmd.arg("-u")
        .args(["-s", "number"])
        .arg("-N")
        .arg("--faster")
        .arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["number", "letter"],
        svec!["1", "a"],
        svec!["2", "c"],
        svec!["3", "f"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sort_uniq_numeric_natural() {
    // Regression: --numeric --natural --unique must use the same comparison
    // mode for BOTH the sort and the unique-filter. --natural takes
    // precedence over --numeric for the sort, and previously the
    // unique-filter silently disagreed by re-evaluating the flags with
    // numeric-first precedence — dropping records the natural sort had
    // intentionally kept distinct.
    //
    // Under natural compare: "1" < "01" < "2" < "02" (same numeric value,
    // shorter string sorts first). Under numeric compare those four are
    // pairwise equal, so the buggy unique-filter would drop "01" and "02".
    let wrk = Workdir::new("sort_uniq_numeric_natural");
    wrk.create(
        "in.csv",
        vec![
            svec!["data"],
            svec!["02"],
            svec!["1"],
            svec!["2"],
            svec!["01"],
        ],
    );

    let mut cmd = wrk.command("sort");
    cmd.args(["-N", "--natural", "-u"]).arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["data"],
        svec!["1"],
        svec!["01"],
        svec!["2"],
        svec!["02"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sort_random() {
    let wrk = Workdir::new("sort_random");
    wrk.create(
        "in.csv",
        vec![
            svec!["R", "S"],
            svec!["1", "b"],
            svec!["2", "a"],
            svec!["3", "d"],
            svec!["4", "c"],
            svec!["5", "f"],
            svec!["6", "e"],
        ],
    );

    let mut cmd = wrk.command("sort");
    cmd.arg("--random").args(["--seed", "42"]).arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["R", "S"],
        svec!["5", "f"],
        svec!["1", "b"],
        svec!["4", "c"],
        svec!["3", "d"],
        svec!["2", "a"],
        svec!["6", "e"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sort_random_faster() {
    let wrk = Workdir::new("sort_random_faster");
    wrk.create(
        "in.csv",
        vec![
            svec!["R", "S"],
            svec!["1", "b"],
            svec!["2", "a"],
            svec!["3", "d"],
            svec!["4", "c"],
            svec!["5", "f"],
            svec!["6", "e"],
        ],
    );

    let mut cmd = wrk.command("sort");
    cmd.arg("--random")
        .args(["--seed", "42"])
        .args(["--rng", "faster"])
        .arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["R", "S"],
        svec!["1", "b"],
        svec!["4", "c"],
        svec!["6", "e"],
        svec!["2", "a"],
        svec!["5", "f"],
        svec!["3", "d"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sort_random_secure() {
    let wrk = Workdir::new("sort_random_secure");
    wrk.create(
        "in.csv",
        vec![
            svec!["R", "S"],
            svec!["1", "b"],
            svec!["2", "a"],
            svec!["3", "d"],
            svec!["4", "c"],
            svec!["5", "f"],
            svec!["6", "e"],
        ],
    );

    let mut cmd = wrk.command("sort");
    cmd.arg("--random")
        .args(["--seed", "42"])
        .args(["--rng", "cryptosecure"])
        .arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["R", "S"],
        svec!["2", "a"],
        svec!["3", "d"],
        svec!["6", "e"],
        svec!["1", "b"],
        svec!["4", "c"],
        svec!["5", "f"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sort_natural() {
    let wrk = Workdir::new("sort_natural");
    wrk.create(
        "in.csv",
        vec![
            svec!["Name", "Value"],
            svec!["file2.txt", "a"],
            svec!["file10.txt", "b"],
            svec!["file1.txt", "c"],
            svec!["file20.txt", "d"],
            svec!["file3.txt", "e"],
        ],
    );

    let mut cmd = wrk.command("sort");
    cmd.arg("--natural").arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["Name", "Value"],
        svec!["file1.txt", "c"],
        svec!["file2.txt", "a"],
        svec!["file3.txt", "e"],
        svec!["file10.txt", "b"],
        svec!["file20.txt", "d"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sort_natural_faster() {
    let wrk = Workdir::new("sort_natural_faster");
    wrk.create(
        "in.csv",
        vec![
            svec!["Name", "Value"],
            svec!["file2.txt", "a"],
            svec!["file10.txt", "b"],
            svec!["file1.txt", "c"],
            svec!["file20.txt", "d"],
            svec!["file3.txt", "e"],
        ],
    );

    let mut cmd = wrk.command("sort");
    cmd.arg("--natural").arg("--faster").arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["Name", "Value"],
        svec!["file1.txt", "c"],
        svec!["file2.txt", "a"],
        svec!["file3.txt", "e"],
        svec!["file10.txt", "b"],
        svec!["file20.txt", "d"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sort_natural_case_insensitive() {
    let wrk = Workdir::new("sort_natural_case_insensitive");
    wrk.create(
        "in.csv",
        vec![
            svec!["Name", "Value"],
            svec!["File2.txt", "a"],
            svec!["file10.txt", "b"],
            svec!["FILE1.txt", "c"],
            svec!["file20.txt", "d"],
            svec!["File3.txt", "e"],
        ],
    );

    let mut cmd = wrk.command("sort");
    cmd.arg("--natural").arg("--ignore-case").arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["Name", "Value"],
        svec!["FILE1.txt", "c"],
        svec!["File2.txt", "a"],
        svec!["File3.txt", "e"],
        svec!["file10.txt", "b"],
        svec!["file20.txt", "d"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sort_natural_reverse() {
    let wrk = Workdir::new("sort_natural_reverse");
    wrk.create(
        "in.csv",
        vec![
            svec!["Name", "Value"],
            svec!["file2.txt", "a"],
            svec!["file10.txt", "b"],
            svec!["file1.txt", "c"],
            svec!["file20.txt", "d"],
            svec!["file3.txt", "e"],
        ],
    );

    let mut cmd = wrk.command("sort");
    cmd.arg("--natural").arg("--reverse").arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["Name", "Value"],
        svec!["file20.txt", "d"],
        svec!["file10.txt", "b"],
        svec!["file3.txt", "e"],
        svec!["file2.txt", "a"],
        svec!["file1.txt", "c"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sort_natural_mixed_content() {
    let wrk = Workdir::new("sort_natural_mixed_content");
    wrk.create(
        "in.csv",
        vec![
            svec!["Name", "Value"],
            svec!["chapter2", "a"],
            svec!["chapter10", "b"],
            svec!["chapter1", "c"],
            svec!["appendix", "d"],
            svec!["chapter3", "e"],
            svec!["introduction", "f"],
        ],
    );

    let mut cmd = wrk.command("sort");
    cmd.arg("--natural").arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["Name", "Value"],
        svec!["appendix", "d"],
        svec!["chapter1", "c"],
        svec!["chapter2", "a"],
        svec!["chapter3", "e"],
        svec!["chapter10", "b"],
        svec!["introduction", "f"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sort_natural_vs_lexicographic() {
    let wrk = Workdir::new("sort_natural_vs_lexicographic");
    wrk.create(
        "in.csv",
        vec![
            svec!["Name", "Value"],
            svec!["file2.txt", "a"],
            svec!["file10.txt", "b"],
            svec!["file1.txt", "c"],
        ],
    );

    // Test lexicographic sort (default)
    let mut cmd = wrk.command("sort");
    cmd.arg("in.csv");
    let got_lex: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected_lex = vec![
        svec!["Name", "Value"],
        svec!["file1.txt", "c"],
        svec!["file10.txt", "b"],
        svec!["file2.txt", "a"],
    ];
    assert_eq!(got_lex, expected_lex);

    // Test natural sort
    let mut cmd = wrk.command("sort");
    cmd.arg("--natural").arg("in.csv");
    let got_nat: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected_nat = vec![
        svec!["Name", "Value"],
        svec!["file1.txt", "c"],
        svec!["file2.txt", "a"],
        svec!["file10.txt", "b"],
    ];
    assert_eq!(got_nat, expected_nat);
}

#[test]
fn sort_natural_numeric_precedence() {
    let wrk = Workdir::new("sort_natural_numeric_precedence");
    wrk.create(
        "in.csv",
        vec![
            svec!["Name", "Value"],
            svec!["10", "a"],
            svec!["2", "b"],
            svec!["1", "c"],
        ],
    );

    // Test that --natural takes precedence over --numeric
    let mut cmd = wrk.command("sort");
    cmd.arg("--natural").arg("--numeric").arg("in.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["Name", "Value"],
        svec!["1", "c"],
        svec!["2", "b"],
        svec!["10", "a"],
    ];
    assert_eq!(got, expected);
}

// issue #1417 / mem-check regression: `sort` loads the whole file into memory and
// runs `mem_file_check` before reading. With lazy special-format conversion the
// check must resolve to the DECOMPRESSED data (via Config::resolved_path), not the
// compressed `.zip` source. This verifies sort reads the decompressed CSV.
#[test]
fn sort_from_zip_reads_decompressed() {
    let wrk = Workdir::new("sort_from_zip_reads_decompressed");
    // boston311-100.csv.zip contains a single entry: boston311-100.csv (100 rows)
    let test_file = wrk.load_test_file("boston311-100.csv.zip");
    let mut cmd = wrk.command("sort");
    cmd.arg(&test_file);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    // header + 100 decompressed data rows (not the binary zip read as one column)
    assert_eq!(got.len(), 101);
    assert_eq!(got[0][0], "case_enquiry_id");
}

/// Order `a` and `b` lexicographically using `Ord`
pub fn iter_cmp<A, L, R>(mut a: L, mut b: R) -> cmp::Ordering
where
    A: Ord,
    L: Iterator<Item = A>,
    R: Iterator<Item = A>,
{
    loop {
        match (a.next(), b.next()) {
            (None, None) => return cmp::Ordering::Equal,
            (None, _) => return cmp::Ordering::Less,
            (_, None) => return cmp::Ordering::Greater,
            (Some(x), Some(y)) => match x.cmp(&y) {
                cmp::Ordering::Equal => (),
                non_eq => return non_eq,
            },
        }
    }
}

#[test]
fn sort_numeric_large_integers() {
    let wrk = Workdir::new("sort_numeric_large_integers");

    // Distinct integers past 2^53 that a comparison through f64 cannot order.
    let u64_max = u64::MAX.to_string();
    let past_u64 = (i128::from(u64::MAX) + 1).to_string();
    let past_u64_next = (i128::from(u64::MAX) + 2).to_string();

    let mut data: Vec<Vec<String>> = vec![vec!["n".to_string()]];
    for v in [&past_u64_next, &u64_max, &past_u64] {
        data.push(vec![v.clone()]);
    }
    wrk.create("in.csv", data);

    let mut cmd = wrk.command("sort");
    cmd.arg("-N").arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let mut expected: Vec<Vec<String>> = vec![vec!["n".to_string()]];
    for v in [&u64_max, &past_u64, &past_u64_next] {
        expected.push(vec![v.clone()]);
    }
    assert_eq!(got, expected);
}

#[test]
fn sort_numeric_unique_large_integers() {
    let wrk = Workdir::new("sort_numeric_unique_large_integers");

    let u64_max = u64::MAX.to_string();
    let past_u64 = (i128::from(u64::MAX) + 1).to_string();
    let past_u64_next = (i128::from(u64::MAX) + 2).to_string();

    let mut data: Vec<Vec<String>> = vec![vec!["n".to_string()]];
    for v in [&past_u64_next, &u64_max, &past_u64] {
        data.push(vec![v.clone()]);
    }
    wrk.create("in.csv", data);

    let mut cmd = wrk.command("sort");
    cmd.arg("-N").arg("--unique").arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let mut expected: Vec<Vec<String>> = vec![vec!["n".to_string()]];
    for v in [&u64_max, &past_u64, &past_u64_next] {
        expected.push(vec![v.clone()]);
    }
    assert_eq!(got, expected);
}

#[test]
fn sort_numeric_negative_between_i64_and_u64() {
    let wrk = Workdir::new("sort_numeric_negative_between_i64_and_u64");

    // One below i64::MIN fits i128, not i64, and is greater than -1e19 by value.
    let below_i64 = (i128::from(i64::MIN) - 1).to_string();

    wrk.create(
        "in.csv",
        vec![
            vec!["n".to_string()],
            vec!["-5".to_string()],
            vec![below_i64.clone()],
            vec!["-1e19".to_string()],
        ],
    );

    let mut cmd = wrk.command("sort");
    cmd.arg("-N").arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        vec!["n".to_string()],
        vec!["-1e19".to_string()],
        vec![below_i64.clone()],
        vec!["-5".to_string()],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sort_numeric_unique_keeps_distinct_text() {
    let wrk = Workdir::new("sort_numeric_unique_keeps_distinct_text");
    wrk.create(
        "in.csv",
        vec![
            svec!["id"],
            svec!["100"],
            svec!["B22"],
            svec!["A17"],
            svec!["9"],
            svec!["N/A"],
            svec!["A17"],
            svec!["100.0"],
        ],
    );

    let mut cmd = wrk.command("sort");
    cmd.args(["-N", "-u"]).arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["id"],
        svec!["A17"],
        svec!["B22"],
        svec!["N/A"],
        svec!["9"],
        svec!["100"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sort_natural_unique_keeps_names_that_start_alike() {
    let wrk = Workdir::new("sort_natural_unique_keeps_names_that_start_alike");
    wrk.create(
        "in.csv",
        vec![
            svec!["name"],
            svec!["Annabel"],
            svec!["file10"],
            svec!["Ann"],
            svec!["file"],
            svec!["Anna"],
            svec!["file9"],
            svec!["Ann"],
        ],
    );

    let mut cmd = wrk.command("sort");
    cmd.args(["--natural", "-u"]).arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["name"],
        svec!["Ann"],
        svec!["Anna"],
        svec!["Annabel"],
        svec!["file"],
        svec!["file9"],
        svec!["file10"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn sort_natural_unique_keeps_long_and_zero_padded_numbers() {
    let wrk = Workdir::new("sort_natural_unique_keeps_long_and_zero_padded_numbers");

    // Past i64, and two cells whose numbers are all equal.
    let long = format!("id{}", "9".repeat(20));
    let longer = format!("id1{}", "0".repeat(20));
    wrk.create(
        "in.csv",
        vec![
            vec!["id".to_string()],
            vec![longer.clone()],
            vec!["id01-1".to_string()],
            vec![long.clone()],
            vec!["id1-01".to_string()],
        ],
    );

    let mut cmd = wrk.command("sort");
    cmd.args(["--natural", "-u"]).arg("in.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        vec!["id".to_string()],
        vec!["id1-01".to_string()],
        vec!["id01-1".to_string()],
        vec![long],
        vec![longer],
    ];
    assert_eq!(got, expected);
}
