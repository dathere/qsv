use crate::{Csv, CsvData, qcheck, workdir::Workdir};

fn prop_reverse(name: &str, rows: CsvData, headers: bool) -> bool {
    if rows.is_empty() {
        return true;
    }

    // Check for BOM characters in any row
    for row in rows.iter() {
        for field in row.iter() {
            if field.contains("\u{feff}") {
                return true;
            }
        }
    }

    let wrk = Workdir::new(name);
    wrk.create("in.csv", rows.clone());

    let mut cmd = wrk.command("reverse");
    cmd.arg("in.csv");
    if !headers {
        cmd.arg("--no-headers");
    }

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let mut expected = rows.to_vecs();
    let headers = if headers && !expected.is_empty() {
        expected.remove(0)
    } else {
        vec![]
    };
    expected.reverse();
    // Check for BOM characters in expected results
    for row in &expected {
        for field in row {
            if field.contains("\u{feff}") {
                return true;
            }
        }
    }
    if !headers.is_empty() {
        expected.insert(0, headers);
    }
    rassert_eq!(got, expected)
}

#[test]
fn prop_reverse_headers() {
    fn p(rows: CsvData) -> bool {
        prop_reverse("prop_reverse_headers", rows, true)
    }
    qcheck(p as fn(CsvData) -> bool);
}

#[test]
fn prop_reverse_no_headers() {
    fn p(rows: CsvData) -> bool {
        prop_reverse("prop_reverse_no_headers", rows, false)
    }
    qcheck(p as fn(CsvData) -> bool);
}

fn prop_reverse_indexed(name: &str, rows: CsvData, headers: bool) -> bool {
    if rows.is_empty() {
        return true;
    }

    // Check for BOM characters in any row, not just first and last
    for row in rows.iter() {
        for field in row.iter() {
            if field.contains("\u{feff}") {
                return true;
            }
        }
    }

    let wrk = Workdir::new(name);
    wrk.create_indexed("in.csv", rows.clone());

    let mut cmd = wrk.command("reverse");
    cmd.arg("in.csv");
    if !headers {
        cmd.arg("--no-headers");
    }

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let mut expected = rows.to_vecs();
    let headers = if headers && !expected.is_empty() {
        expected.remove(0)
    } else {
        vec![]
    };
    expected.reverse();
    // Check for BOM characters in expected results
    for row in &expected {
        for field in row {
            if field.contains("\u{feff}") {
                return true;
            }
        }
    }
    if !headers.is_empty() {
        expected.insert(0, headers);
    }
    rassert_eq!(got, expected)
}

#[test]
fn prop_reverse_headers_indexed() {
    fn p(rows: CsvData) -> bool {
        prop_reverse_indexed("prop_reverse_headers_indexed", rows, true)
    }
    qcheck(p as fn(CsvData) -> bool);
}

#[test]
fn prop_reverse_no_headers_indexed() {
    fn p(rows: CsvData) -> bool {
        prop_reverse_indexed("prop_reverse_no_headers_indexed", rows, false)
    }
    qcheck(p as fn(CsvData) -> bool);
}

// Regression test for the indexed-reverse u64 underflow.
// The original bug wrote correct output to stdout and then panicked on
// `pos -= 1` after reading record 0; debug builds exit non-zero, but the
// `prop_reverse_*_indexed` property tests only diff stdout via
// `read_stdout` and so missed it. This test asserts the exit status is
// success in addition to checking the output, covering the minimal
// 1-data-row case that originally triggered the panic, plus a multi-row
// case for both `--no-headers` on and off.
#[test]
fn reverse_indexed_asserts_success() {
    // 1-row indexed CSV with headers — the minimal panic-triggering case.
    let wrk = Workdir::new("reverse_indexed_asserts_success_1row");
    wrk.create_indexed("in.csv", vec![svec!["h1", "h2"], svec!["a", "b"]]);
    let mut cmd = wrk.command("reverse");
    cmd.arg("in.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["h1", "h2"], svec!["a", "b"]];
    assert_eq!(got, expected);

    // Multi-row indexed CSV with headers.
    let wrk = Workdir::new("reverse_indexed_asserts_success_multi");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["h1", "h2"],
            svec!["a", "1"],
            svec!["b", "2"],
            svec!["c", "3"],
        ],
    );
    let mut cmd = wrk.command("reverse");
    cmd.arg("in.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["h1", "h2"],
        svec!["c", "3"],
        svec!["b", "2"],
        svec!["a", "1"],
    ];
    assert_eq!(got, expected);

    // Multi-row indexed CSV with --no-headers.
    let wrk = Workdir::new("reverse_indexed_asserts_success_no_headers");
    wrk.create_indexed(
        "in.csv",
        vec![svec!["a", "1"], svec!["b", "2"], svec!["c", "3"]],
    );
    let mut cmd = wrk.command("reverse");
    cmd.arg("--no-headers").arg("in.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["c", "3"], svec!["b", "2"], svec!["a", "1"]];
    assert_eq!(got, expected);
}

// The indexed reverse reads the records in blocks. Cover row counts around the
// block boundaries (4096 records): the output must be the exact reverse.
#[test]
fn reverse_indexed_spans_blocks() {
    for n in [0_usize, 1, 4095, 4096, 4097, 8192, 8193, 10_001] {
        let mut rows = vec![svec!["id", "note"]];
        for i in 0..n {
            let id = i.to_string();
            let note = format!("line one\nline \"two\", {i}");
            rows.push(vec![id, note]);
        }
        let wrk = Workdir::new(&format!("reverse_indexed_spans_blocks_{n}"));
        wrk.create_indexed("in.csv", rows.clone());
        let mut cmd = wrk.command("reverse");
        cmd.arg("in.csv");
        let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);

        let mut expected = vec![rows.remove(0)];
        rows.reverse();
        expected.extend(rows);
        assert_eq!(got, expected, "{n} records");
    }
}

#[test]
fn reverse_indexed_no_headers_spans_blocks() {
    for n in [1_usize, 4096, 4097, 8193] {
        let rows: Vec<Vec<String>> = (0..n)
            .map(|i| vec![i.to_string(), format!("a \"quoted\"\nvalue, {i}")])
            .collect();
        let wrk = Workdir::new(&format!("reverse_indexed_no_headers_spans_blocks_{n}"));
        wrk.create_indexed("in.csv", rows.clone());
        let mut cmd = wrk.command("reverse");
        cmd.arg("--no-headers").arg("in.csv");
        let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);

        let mut expected = rows;
        expected.reverse();
        assert_eq!(got, expected, "{n} records");
    }
}

#[test]
fn reverse_indexed_wide_records() {
    // Three 5 MiB records among narrow ones: no block can hold two of them, so the
    // byte budget, not the record count, splits the blocks, and each wide record is
    // read whole even though it fills most of a block on its own.
    let wide = |i: usize| format!("{i}\n\"{}\",", "x".repeat(5 * 1024 * 1024));
    let mut rows = vec![svec!["id", "note", "extra"]];
    for i in 0..9_000 {
        let note = if i % 3_000 == 1_500 {
            wide(i)
        } else {
            format!("n{i}")
        };
        let extra = if i % 2 == 0 {
            String::new()
        } else {
            "e".to_string()
        };
        rows.push(vec![i.to_string(), note, extra]);
    }
    let wrk = Workdir::new("reverse_indexed_wide_records");
    wrk.create_indexed("in.csv", rows.clone());
    let mut cmd = wrk.command("reverse");
    cmd.arg("in.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);

    let mut expected = vec![rows.remove(0)];
    rows.reverse();
    expected.extend(rows);
    assert!(got == expected, "wide records not reversed intact");
}
