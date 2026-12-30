use std::{borrow::ToOwned, io::Write};

use crate::workdir::Workdir;

macro_rules! split_eq {
    ($wrk:expr_2021, $path:expr_2021, $expected:expr_2021) => {
        // assert_eq!($wrk.path($path).into_os_string().into_string().unwrap(),
        // $expected.to_owned());
        assert_eq!(
            $wrk.from_str::<String>(&$wrk.path($path)),
            $expected.to_owned()
        );
    };
}

fn data(headers: bool) -> Vec<Vec<String>> {
    let mut rows = vec![
        svec!["a", "b"],
        svec!["c", "d"],
        svec!["e", "f"],
        svec!["g", "h"],
        svec!["i", "j"],
        svec!["k", "l"],
    ];
    if headers {
        rows.insert(0, svec!["h1", "h2"]);
    }
    rows
}

#[test]
fn split_zero() {
    let wrk = Workdir::new("split_zero");
    wrk.create("in.csv", data(true));

    let mut cmd = wrk.command("split");
    cmd.args(["--size", "0"]).arg(wrk.path(".")).arg("in.csv");
    wrk.assert_err(&mut cmd);
}

#[test]
fn split() {
    let wrk = Workdir::new("split");
    wrk.create("in.csv", data(true));

    let mut cmd = wrk.command("split");
    cmd.args(["--size", "2"]).arg(wrk.path(".")).arg("in.csv");
    wrk.run(&mut cmd);

    split_eq!(
        wrk,
        "0.csv",
        "\
h1,h2
a,b
c,d
"
    );
    split_eq!(
        wrk,
        "2.csv",
        "\
h1,h2
e,f
g,h
"
    );
    split_eq!(
        wrk,
        "4.csv",
        "\
h1,h2
i,j
k,l
"
    );
    assert!(!wrk.path("6.csv").exists());
}

#[test]
fn split_chunks() {
    let wrk = Workdir::new("split_chunks");
    wrk.create("in.csv", data(true));

    let mut cmd = wrk.command("split");
    cmd.args(["--chunks", "3"]).arg(wrk.path(".")).arg("in.csv");
    wrk.run(&mut cmd);

    split_eq!(
        wrk,
        "0.csv",
        "\
h1,h2
a,b
c,d
"
    );
    split_eq!(
        wrk,
        "2.csv",
        "\
h1,h2
e,f
g,h
"
    );
    split_eq!(
        wrk,
        "4.csv",
        "\
h1,h2
i,j
k,l
"
    );
    assert!(!wrk.path("6.csv").exists());
}

#[test]
fn split_a_lot() {
    let wrk = Workdir::new("split_a_lot");
    wrk.create("in.csv", data(true));

    let mut cmd = wrk.command("split");
    cmd.args(["--size", "1000"])
        .arg(wrk.path("."))
        .arg("in.csv");
    wrk.run(&mut cmd);

    split_eq!(
        wrk,
        "0.csv",
        "\
h1,h2
a,b
c,d
e,f
g,h
i,j
k,l
"
    );
    assert!(!wrk.path("1.csv").exists());
}

#[test]
fn split_a_lot_indexed() {
    let wrk = Workdir::new("split_a_lot_indexed");
    wrk.create_indexed("in.csv", data(true));

    let mut cmd = wrk.command("split");
    cmd.args(["--size", "1000"])
        .arg(wrk.path("."))
        .arg("in.csv");
    wrk.run(&mut cmd);

    split_eq!(
        wrk,
        "0.csv",
        "\
h1,h2
a,b
c,d
e,f
g,h
i,j
k,l
"
    );
    assert!(!wrk.path("1.csv").exists());
}

#[test]
fn split_padding() {
    let wrk = Workdir::new("split");
    wrk.create("in.csv", data(true));

    let mut cmd = wrk.command("split");
    cmd.args(["--size", "2"])
        .arg("--pad")
        .arg("4")
        .arg(wrk.path("."))
        .arg("in.csv");
    wrk.run(&mut cmd);

    split_eq!(
        wrk,
        "0000.csv",
        "\
h1,h2
a,b
c,d
"
    );
    split_eq!(
        wrk,
        "0002.csv",
        "\
h1,h2
e,f
g,h
"
    );
    split_eq!(
        wrk,
        "0004.csv",
        "\
h1,h2
i,j
k,l
"
    );
    assert!(!wrk.path("0006.csv").exists());
}

#[test]
fn split_chunks_padding() {
    let wrk = Workdir::new("split_chunks_padding");
    wrk.create("in.csv", data(true));

    let mut cmd = wrk.command("split");
    cmd.args(["--chunks", "3"])
        .arg("--pad")
        .arg("4")
        .arg(wrk.path("."))
        .arg("in.csv");
    wrk.run(&mut cmd);

    split_eq!(
        wrk,
        "0000.csv",
        "\
h1,h2
a,b
c,d
"
    );
    split_eq!(
        wrk,
        "0002.csv",
        "\
h1,h2
e,f
g,h
"
    );
    split_eq!(
        wrk,
        "0004.csv",
        "\
h1,h2
i,j
k,l
"
    );
    assert!(!wrk.path("0006.csv").exists());
}

#[test]
fn split_idx() {
    let wrk = Workdir::new("split_idx");
    wrk.create_indexed("in.csv", data(true));

    let mut cmd = wrk.command("split");
    cmd.args(["--size", "2"]).arg(wrk.path(".")).arg("in.csv");
    wrk.run(&mut cmd);

    split_eq!(
        wrk,
        "0.csv",
        "\
h1,h2
a,b
c,d
"
    );
    split_eq!(
        wrk,
        "2.csv",
        "\
h1,h2
e,f
g,h
"
    );
    split_eq!(
        wrk,
        "4.csv",
        "\
h1,h2
i,j
k,l
"
    );
    assert!(!wrk.path("6.csv").exists());
}

#[test]
fn split_chunks_idx() {
    let wrk = Workdir::new("split_chunks_idx");
    wrk.create_indexed("in.csv", data(true));

    let mut cmd = wrk.command("split");
    cmd.args(["--chunks", "3"]).arg(wrk.path(".")).arg("in.csv");
    wrk.run(&mut cmd);

    split_eq!(
        wrk,
        "0.csv",
        "\
h1,h2
a,b
c,d
"
    );
    split_eq!(
        wrk,
        "2.csv",
        "\
h1,h2
e,f
g,h
"
    );
    split_eq!(
        wrk,
        "4.csv",
        "\
h1,h2
i,j
k,l
"
    );
    assert!(!wrk.path("6.csv").exists());
}

#[test]
fn split_no_headers() {
    let wrk = Workdir::new("split_no_headers");
    wrk.create("in.csv", data(false));

    let mut cmd = wrk.command("split");
    cmd.args(["--no-headers", "--size", "2"])
        .arg(wrk.path("."))
        .arg("in.csv");
    wrk.run(&mut cmd);

    split_eq!(
        wrk,
        "0.csv",
        "\
a,b
c,d
"
    );
    split_eq!(
        wrk,
        "2.csv",
        "\
e,f
g,h
"
    );
    split_eq!(
        wrk,
        "4.csv",
        "\
i,j
k,l
"
    );
}

#[test]
fn split_chunks_no_headers() {
    let wrk = Workdir::new("split_chunks_no_headers");
    wrk.create("in.csv", data(false));

    let mut cmd = wrk.command("split");
    cmd.args(["--no-headers", "--chunks", "3"])
        .arg(wrk.path("."))
        .arg("in.csv");
    wrk.run(&mut cmd);

    split_eq!(
        wrk,
        "0.csv",
        "\
a,b
c,d
"
    );
    split_eq!(
        wrk,
        "2.csv",
        "\
e,f
g,h
"
    );
    split_eq!(
        wrk,
        "4.csv",
        "\
i,j
k,l
"
    );
}

#[test]
fn split_no_headers_idx() {
    let wrk = Workdir::new("split_no_headers_idx");
    wrk.create_indexed("in.csv", data(false));

    let mut cmd = wrk.command("split");
    cmd.args(["--no-headers", "--size", "2"])
        .arg(wrk.path("."))
        .arg("in.csv");
    wrk.run(&mut cmd);

    split_eq!(
        wrk,
        "0.csv",
        "\
a,b
c,d
"
    );
    split_eq!(
        wrk,
        "2.csv",
        "\
e,f
g,h
"
    );
    split_eq!(
        wrk,
        "4.csv",
        "\
i,j
k,l
"
    );
}

#[test]
fn split_chunks_no_headers_idx() {
    let wrk = Workdir::new("split_chunks_no_headers_idx");
    wrk.create_indexed("in.csv", data(false));

    let mut cmd = wrk.command("split");
    cmd.args(["--no-headers", "--chunks", "3"])
        .arg(wrk.path("."))
        .arg("in.csv");
    wrk.run(&mut cmd);

    split_eq!(
        wrk,
        "0.csv",
        "\
a,b
c,d
"
    );
    split_eq!(
        wrk,
        "2.csv",
        "\
e,f
g,h
"
    );
    split_eq!(
        wrk,
        "4.csv",
        "\
i,j
k,l
"
    );
}

#[test]
fn split_one() {
    let wrk = Workdir::new("split_one");
    wrk.create("in.csv", data(true));

    let mut cmd = wrk.command("split");
    cmd.args(["--size", "1"]).arg(wrk.path(".")).arg("in.csv");
    wrk.run(&mut cmd);

    split_eq!(
        wrk,
        "0.csv",
        "\
h1,h2
a,b
"
    );
    split_eq!(
        wrk,
        "1.csv",
        "\
h1,h2
c,d
"
    );
    split_eq!(
        wrk,
        "2.csv",
        "\
h1,h2
e,f
"
    );
    split_eq!(
        wrk,
        "3.csv",
        "\
h1,h2
g,h
"
    );
    split_eq!(
        wrk,
        "4.csv",
        "\
h1,h2
i,j
"
    );
    split_eq!(
        wrk,
        "5.csv",
        "\
h1,h2
k,l
"
    );
}

#[test]
fn split_one_idx() {
    let wrk = Workdir::new("split_one_idx");
    wrk.create_indexed("in.csv", data(true));

    let mut cmd = wrk.command("split");
    cmd.args(["--size", "1"]).arg(wrk.path(".")).arg("in.csv");
    wrk.run(&mut cmd);

    split_eq!(
        wrk,
        "0.csv",
        "\
h1,h2
a,b
"
    );
    split_eq!(
        wrk,
        "1.csv",
        "\
h1,h2
c,d
"
    );
    split_eq!(
        wrk,
        "2.csv",
        "\
h1,h2
e,f
"
    );
    split_eq!(
        wrk,
        "3.csv",
        "\
h1,h2
g,h
"
    );
    split_eq!(
        wrk,
        "4.csv",
        "\
h1,h2
i,j
"
    );
    split_eq!(
        wrk,
        "5.csv",
        "\
h1,h2
k,l
"
    );
}

#[test]
fn split_uneven() {
    let wrk = Workdir::new("split_uneven");
    wrk.create("in.csv", data(true));

    let mut cmd = wrk.command("split");
    cmd.args(["--size", "4"]).arg(wrk.path(".")).arg("in.csv");
    wrk.run(&mut cmd);

    split_eq!(
        wrk,
        "0.csv",
        "\
h1,h2
a,b
c,d
e,f
g,h
"
    );
    split_eq!(
        wrk,
        "4.csv",
        "\
h1,h2
i,j
k,l
"
    );
}

#[test]
fn split_chunks_a_lot() {
    let wrk = Workdir::new("split_chunks_a_lot");
    wrk.create("in.csv", data(true));

    let mut cmd = wrk.command("split");
    cmd.args(["--chunks", "10"])
        .arg(wrk.path("."))
        .arg("in.csv");
    wrk.run(&mut cmd);

    split_eq!(
        wrk,
        "0.csv",
        "\
h1,h2
a,b
"
    );
    split_eq!(
        wrk,
        "1.csv",
        "\
h1,h2
c,d
"
    );
    split_eq!(
        wrk,
        "2.csv",
        "\
h1,h2
e,f
"
    );
    split_eq!(
        wrk,
        "3.csv",
        "\
h1,h2
g,h
"
    );
    split_eq!(
        wrk,
        "4.csv",
        "\
h1,h2
i,j
"
    );
    split_eq!(
        wrk,
        "5.csv",
        "\
h1,h2
k,l
"
    );
    assert!(!wrk.path("6.csv").exists());
}

#[test]
fn split_uneven_idx() {
    let wrk = Workdir::new("split_uneven_idx");
    wrk.create_indexed("in.csv", data(true));

    let mut cmd = wrk.command("split");
    cmd.args(["--size", "4"]).arg(wrk.path(".")).arg("in.csv");
    wrk.run(&mut cmd);

    split_eq!(
        wrk,
        "0.csv",
        "\
h1,h2
a,b
c,d
e,f
g,h
"
    );
    split_eq!(
        wrk,
        "4.csv",
        "\
h1,h2
i,j
k,l
"
    );
}

#[test]
fn split_custom_filename() {
    let wrk = Workdir::new("split");
    wrk.create("in.csv", data(true));

    let mut cmd = wrk.command("split");
    cmd.args(["--size", "2"])
        .args(["--filename", "prefix-{}.csv"])
        .arg(wrk.path("."))
        .arg("in.csv");
    wrk.run(&mut cmd);

    assert!(wrk.path("prefix-0.csv").exists());
    assert!(wrk.path("prefix-2.csv").exists());
    assert!(wrk.path("prefix-4.csv").exists());
}

#[test]
fn split_custom_filename_padded() {
    let wrk = Workdir::new("split");
    wrk.create("in.csv", data(true));

    let mut cmd = wrk.command("split");
    cmd.args(["--size", "2"])
        .arg("--pad")
        .arg("3")
        .args(["--filename", "prefix-{}.csv"])
        .arg(wrk.path("."))
        .arg("in.csv");
    wrk.run(&mut cmd);

    assert!(wrk.path("prefix-000.csv").exists());
    assert!(wrk.path("prefix-002.csv").exists());
    assert!(wrk.path("prefix-004.csv").exists());
}

#[test]
fn split_nooutdir() {
    let wrk = Workdir::new("split_nooutdir");
    wrk.create("in.csv", data(true));

    let mut cmd = wrk.command("split");
    cmd.args(["--size", "2"]).arg("in.csv");
    let got = wrk.stderr_on_error(&mut cmd);
    let expected = "usage error: <outdir> is not specified or is a file.\n";
    assert_eq!(got, expected);
}

#[test]
fn split_kbsize_boston_5k() {
    let wrk = Workdir::new("split_kbsize_boston_5k");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("split");
    cmd.args(["--kb-size", "5"])
        .arg(wrk.path("."))
        .arg(test_file);
    wrk.run(&mut cmd);

    let chunks = [
        "0", "12", "21", "30", "40", "49", "58", "68", "77", "86", "96",
    ];
    for stem in chunks {
        let p = wrk.path(&format!("{stem}.csv"));
        assert!(p.exists(), "expected chunk {stem}.csv to exist");
        // Each chunk must respect the 5KB (5120 byte) budget.
        let len = std::fs::metadata(&p).unwrap().len();
        assert!(
            len <= 5 * 1024,
            "chunk {stem}.csv is {len} bytes; exceeds 5KB"
        );
    }
}

#[test]
fn split_kbsize_boston_5k_padded() {
    let wrk = Workdir::new("split_kbsize_boston_5k_padded");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("split");
    cmd.args(["--kb-size", "5"])
        .arg(wrk.path("."))
        .args(["--filename", "testme-{}.csv"])
        .args(["--pad", "3"])
        .arg(test_file);
    wrk.run(&mut cmd);

    assert!(wrk.path("testme-000.csv").exists());
    assert!(wrk.path("testme-012.csv").exists());
    assert!(wrk.path("testme-021.csv").exists());
    assert!(wrk.path("testme-030.csv").exists());
    assert!(wrk.path("testme-040.csv").exists());
    assert!(wrk.path("testme-049.csv").exists());
    assert!(wrk.path("testme-058.csv").exists());
    assert!(wrk.path("testme-068.csv").exists());
    assert!(wrk.path("testme-077.csv").exists());
    assert!(wrk.path("testme-086.csv").exists());
    assert!(wrk.path("testme-096.csv").exists());
}

#[test]
fn split_kbsize_boston_5k_no_headers() {
    let wrk = Workdir::new("split_kbsize_boston_5k_no_headers");
    let test_file = wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("split");
    cmd.args(["--kb-size", "5"])
        .arg(wrk.path("."))
        .arg("--no-headers")
        .arg(test_file);
    wrk.run(&mut cmd);

    assert!(wrk.path("0.csv").exists());
    assert!(wrk.path("13.csv").exists());
    assert!(wrk.path("22.csv").exists());
    assert!(wrk.path("31.csv").exists());
    assert!(wrk.path("42.csv").exists());
    assert!(wrk.path("51.csv").exists());
    assert!(wrk.path("61.csv").exists());
    assert!(wrk.path("72.csv").exists());
    assert!(wrk.path("82.csv").exists());
    assert!(wrk.path("92.csv").exists());
}

#[test]
fn split_filter_basic() {
    let wrk = Workdir::new("split_filter_basic");
    wrk.create("in.csv", data(true));

    let mut cmd = wrk.command("split");
    if cfg!(windows) {
        cmd.args(["--size", "2"])
            .arg("--filter")
            .arg("copy /Y %FILE% {}.bak")
            .arg(wrk.path("."))
            .arg("in.csv");
    } else {
        cmd.args(["--size", "2"])
            .arg("--filter")
            .arg("cp $FILE {}.bak")
            .arg(wrk.path("."))
            .arg("in.csv");
    }
    wrk.assert_success(&mut cmd);

    // Check that the original files were created
    assert!(wrk.path("0.csv").exists());
    assert!(wrk.path("2.csv").exists());
    assert!(wrk.path("4.csv").exists());

    // Check that the filtered files were created
    assert!(wrk.path("0.bak").exists());
    assert!(wrk.path("2.bak").exists());
    assert!(wrk.path("4.bak").exists());

    // Verify the content of the filtered files
    split_eq!(
        wrk,
        "0.bak",
        "\
h1,h2
a,b
c,d
"
    );
    split_eq!(
        wrk,
        "2.bak",
        "\
h1,h2
e,f
g,h
"
    );
    split_eq!(
        wrk,
        "4.bak",
        "\
h1,h2
i,j
k,l
"
    );
}

#[test]
fn split_filter_with_padding() {
    let wrk = Workdir::new("split_filter_with_padding");
    wrk.create("in.csv", data(true));

    // Create a filter command with padding
    let mut cmd = wrk.command("split");
    if cfg!(windows) {
        cmd.args(["--size", "2"])
            .arg("--pad")
            .arg("3")
            .arg("--filter")
            .arg("copy /Y %FILE% chunk_{}.bak")
            .arg(wrk.path("."))
            .arg("in.csv");
    } else {
        cmd.args(["--size", "2"])
            .arg("--pad")
            .arg("3")
            .arg("--filter")
            .arg("cp $FILE chunk_{}.bak")
            .arg(wrk.path("."))
            .arg("in.csv");
    }
    wrk.assert_success(&mut cmd);
    // Check that the original files were created
    assert!(wrk.path("000.csv").exists());
    assert!(wrk.path("002.csv").exists());
    assert!(wrk.path("004.csv").exists());

    // Check that the filtered files were created
    assert!(wrk.path("chunk_000.bak").exists());
    assert!(wrk.path("chunk_002.bak").exists());
    assert!(wrk.path("chunk_004.bak").exists());

    // Verify the content of the filtered files
    split_eq!(
        wrk,
        "chunk_000.bak",
        "\
h1,h2
a,b
c,d
"
    );
    split_eq!(
        wrk,
        "chunk_002.bak",
        "\
h1,h2
e,f
g,h
"
    );
    split_eq!(
        wrk,
        "chunk_004.bak",
        "\
h1,h2
i,j
k,l
"
    );
}

#[test]
fn split_filter_with_custom_filename() {
    let wrk = Workdir::new("split_filter_with_custom_filename");
    wrk.create("in.csv", data(true));

    // Create a filter command with custom filename
    let mut cmd = wrk.command("split");
    if cfg!(windows) {
        cmd.args(["--size", "2"])
            .args(["--filename", "prefix-{}.csv"])
            .arg("--filter")
            .arg("copy /Y %FILE% prefix-{}.bak")
            .arg(wrk.path("."))
            .arg("in.csv");
    } else {
        cmd.args(["--size", "2"])
            .args(["--filename", "prefix-{}.csv"])
            .arg("--filter")
            .arg("cp $FILE prefix-{}.bak")
            .arg(wrk.path("."))
            .arg("in.csv");
    }
    wrk.assert_success(&mut cmd);
    // Check that the original files were created
    assert!(wrk.path("prefix-0.csv").exists());
    assert!(wrk.path("prefix-2.csv").exists());
    assert!(wrk.path("prefix-4.csv").exists());

    // Check that the filtered files were created
    assert!(wrk.path("prefix-0.bak").exists());
    assert!(wrk.path("prefix-2.bak").exists());
    assert!(wrk.path("prefix-4.bak").exists());

    // Verify the content of the filtered files
    split_eq!(
        wrk,
        "prefix-0.bak",
        "\
h1,h2
a,b
c,d
"
    );
    split_eq!(
        wrk,
        "prefix-2.bak",
        "\
h1,h2
e,f
g,h
"
    );
    split_eq!(
        wrk,
        "prefix-4.bak",
        "\
h1,h2
i,j
k,l
"
    );
}

#[test]
fn split_filter_with_chunks() {
    let wrk = Workdir::new("split_filter_with_chunks");
    wrk.create("in.csv", data(true));

    let mut cmd = wrk.command("split");
    if cfg!(windows) {
        cmd.args(["--chunks", "3"])
            .arg("--filter")
            .arg("copy /Y %FILE% chunk_{}.bak")
            .arg(wrk.path("."))
            .arg("in.csv");
    } else {
        cmd.args(["--chunks", "3"])
            .arg("--filter")
            .arg("cp $FILE chunk_{}.bak")
            .arg(wrk.path("."))
            .arg("in.csv");
    }
    wrk.assert_success(&mut cmd);
    // Check that the original files were created
    assert!(wrk.path("0.csv").exists());
    assert!(wrk.path("2.csv").exists());
    assert!(wrk.path("4.csv").exists());

    // Check that the filtered files were created
    assert!(wrk.path("chunk_0.bak").exists());
    assert!(wrk.path("chunk_2.bak").exists());
    assert!(wrk.path("chunk_4.bak").exists());

    // Verify the content of the filtered files
    split_eq!(
        wrk,
        "chunk_0.bak",
        "\
h1,h2
a,b
c,d
"
    );
    split_eq!(
        wrk,
        "chunk_2.bak",
        "\
h1,h2
e,f
g,h
"
    );
    split_eq!(
        wrk,
        "chunk_4.bak",
        "\
h1,h2
i,j
k,l
"
    );
}

#[test]
fn split_filter_with_kb_size() {
    let wrk = Workdir::new("split_filter_with_kb_size");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Create a filter command with kb-size
    let mut cmd = wrk.command("split");
    if cfg!(windows) {
        cmd.args(["--kb-size", "5"])
            .arg("--filter")
            .arg("copy /Y %FILE% {}.bak")
            .arg(wrk.path("."))
            .arg(test_file);
    } else {
        cmd.args(["--kb-size", "5"])
            .arg("--filter")
            .arg("cp $FILE {}.bak")
            .arg(wrk.path("."))
            .arg(test_file);
    }
    wrk.assert_success(&mut cmd);
    // Check that at least some of the original files were created
    assert!(wrk.path("0.csv").exists());
    assert!(wrk.path("12.csv").exists());

    // Check that at least some of the filtered files were created
    assert!(wrk.path("0.bak").exists());
    assert!(wrk.path("12.bak").exists());

    // Verify the content of the filtered files matches the original files
    split_eq!(wrk, "0.bak", wrk.from_str::<String>(&wrk.path("0.csv")));
    split_eq!(wrk, "12.bak", wrk.from_str::<String>(&wrk.path("12.csv")));
}

#[test]
fn split_filter_with_no_headers() {
    let wrk = Workdir::new("split_filter_with_no_headers");
    wrk.create("in.csv", data(false));

    // Create a filter command with no headers
    let mut cmd = wrk.command("split");
    if cfg!(windows) {
        cmd.args(["--no-headers", "--size", "2"])
            .arg("--filter")
            .arg("copy /Y %FILE% {}.bak")
            .arg(wrk.path("."))
            .arg("in.csv");
    } else {
        cmd.args(["--no-headers", "--size", "2"])
            .arg("--filter")
            .arg("cp $FILE {}.bak")
            .arg(wrk.path("."))
            .arg("in.csv");
    }
    wrk.assert_success(&mut cmd);
    // Check that the original files were created
    assert!(wrk.path("0.csv").exists());
    assert!(wrk.path("2.csv").exists());
    assert!(wrk.path("4.csv").exists());

    // Check that the filtered files were created
    assert!(wrk.path("0.bak").exists());
    assert!(wrk.path("2.bak").exists());
    assert!(wrk.path("4.bak").exists());

    // Verify the content of the filtered files
    split_eq!(
        wrk,
        "0.bak",
        "\
a,b
c,d
"
    );
    split_eq!(
        wrk,
        "2.bak",
        "\
e,f
g,h
"
    );
    split_eq!(
        wrk,
        "4.bak",
        "\
i,j
k,l
"
    );
}

#[test]
fn split_filter_with_cleanup() {
    let wrk = Workdir::new("split_filter_with_cleanup");
    wrk.create("in.csv", data(true));

    // Create a filter command with cleanup
    let mut cmd = wrk.command("split");
    if cfg!(windows) {
        cmd.args(["--size", "2"])
            .arg("--filter")
            .arg("copy /Y %FILE% {}.bak")
            .arg("--filter-cleanup")
            .arg(wrk.path("."))
            .arg("in.csv");
    } else {
        cmd.args(["--size", "2"])
            .arg("--filter")
            .arg("cp $FILE {}.bak")
            .arg("--filter-cleanup")
            .arg(wrk.path("."))
            .arg("in.csv");
    }

    wrk.assert_success(&mut cmd);

    // Check that the original files were removed
    assert!(!wrk.path("0.csv").exists());
    assert!(!wrk.path("2.csv").exists());
    assert!(!wrk.path("4.csv").exists());

    // Check that the filtered files were created
    assert!(wrk.path("0.bak").exists());
    assert!(wrk.path("2.bak").exists());
    assert!(wrk.path("4.bak").exists());

    // Verify the content of the filtered files
    split_eq!(
        wrk,
        "0.bak",
        "\
h1,h2
a,b
c,d
"
    );
    split_eq!(
        wrk,
        "2.bak",
        "\
h1,h2
e,f
g,h
"
    );
    split_eq!(
        wrk,
        "4.bak",
        "\
h1,h2
i,j
k,l
"
    );
}

#[test]
fn split_filter_without_cleanup() {
    let wrk = Workdir::new("split_filter_without_cleanup");
    wrk.create("in.csv", data(true));

    // Create a filter command without cleanup
    let mut cmd = wrk.command("split");
    if cfg!(windows) {
        cmd.args(["--size", "2"])
            .arg("--filter")
            .arg("copy /Y %FILE% {}.bak")
            .arg(wrk.path("."))
            .arg("in.csv");
    } else {
        cmd.args(["--size", "2"])
            .arg("--filter")
            .arg("cp $FILE {}.bak")
            .arg(wrk.path("."))
            .arg("in.csv");
    }
    wrk.assert_success(&mut cmd);

    // Check that the original files were kept
    assert!(wrk.path("0.csv").exists());
    assert!(wrk.path("2.csv").exists());
    assert!(wrk.path("4.csv").exists());

    // Check that the filtered files were created
    assert!(wrk.path("0.bak").exists());
    assert!(wrk.path("2.bak").exists());
    assert!(wrk.path("4.bak").exists());

    // Verify the content of the filtered files
    split_eq!(
        wrk,
        "0.bak",
        "\
h1,h2
a,b
c,d
"
    );
    split_eq!(
        wrk,
        "2.bak",
        "\
h1,h2
e,f
g,h
"
    );
    split_eq!(
        wrk,
        "4.bak",
        "\
h1,h2
i,j
k,l
"
    );
}

#[test]
fn split_filter_with_cleanup_failed_command() {
    let wrk = Workdir::new("split_filter_with_cleanup_failed_command");
    wrk.create("in.csv", data(true));

    // Create a filter command with cleanup but with a command that will fail
    let mut cmd = wrk.command("split");
    if cfg!(windows) {
        cmd.args(["--size", "2"])
            .arg("--filter")
            .arg("nonexistent_command %FILE% \"{}.bak\"")
            .arg("--filter-cleanup")
            .arg(wrk.path("."))
            .arg("in.csv");
    } else {
        cmd.args(["--size", "2"])
            .arg("--filter")
            .arg("nonexistent_command $FILE {}.bak")
            .arg("--filter-cleanup")
            .arg(wrk.path("."))
            .arg("in.csv");
    }
    wrk.assert_err(&mut cmd);

    // The first chunk should still exist because it was created before the filter command failed
    assert!(wrk.path("0.csv").exists());

    // The second and third chunks should not exist because the filter command failed
    assert!(!wrk.path("2.csv").exists());
    assert!(!wrk.path("4.csv").exists());

    // Check that the filtered files were not created
    assert!(!wrk.path("0.bak").exists());
    assert!(!wrk.path("2.bak").exists());
    assert!(!wrk.path("4.bak").exists());
}

#[test]
fn split_filter_with_ignore_errors() {
    let wrk = Workdir::new("split_filter_with_ignore_errors");
    wrk.create("in.csv", data(true));

    // Create a filter command with ignore-errors
    let mut cmd = wrk.command("split");
    if cfg!(windows) {
        cmd.args(["--size", "2"])
            .arg("--filter")
            .arg("nonexistent_command %FILE% \"{}.bak\"")
            .arg("--filter-ignore-errors")
            .arg(wrk.path("."))
            .arg("in.csv");
    } else {
        cmd.args(["--size", "2"])
            .arg("--filter")
            .arg("nonexistent_command $FILE {}.bak")
            .arg("--filter-ignore-errors")
            .arg(wrk.path("."))
            .arg("in.csv");
    }
    // The command should run successfully despite the filter command failing
    wrk.assert_success(&mut cmd);
    // Check that the original files were created
    assert!(wrk.path("0.csv").exists());
    assert!(wrk.path("2.csv").exists());
    assert!(wrk.path("4.csv").exists());

    // Check that the filtered files were not created
    assert!(!wrk.path("0.bak").exists());
    assert!(!wrk.path("2.bak").exists());
    assert!(!wrk.path("4.bak").exists());
}

#[test]
fn split_filter_without_ignore_errors() {
    let wrk = Workdir::new("split_filter_without_ignore_errors");
    wrk.create("in.csv", data(true));

    // Create a filter command without ignore-errors
    let mut cmd = wrk.command("split");
    if cfg!(windows) {
        cmd.args(["--size", "2"])
            .arg("--filter")
            .arg("nonexistent_command %FILE% \"{}.bak\"")
            .arg(wrk.path("."))
            .arg("in.csv");
    } else {
        cmd.args(["--size", "2"])
            .arg("--filter")
            .arg("nonexistent_command $FILE {}.bak")
            .arg(wrk.path("."))
            .arg("in.csv");
    }
    // The command should fail when the filter command fails
    wrk.assert_err(&mut cmd);

    // The first chunk should still exist because it was created before the filter command failed
    assert!(wrk.path("0.csv").exists());

    // The second and third chunks should not exist because the filter command failed
    assert!(!wrk.path("2.csv").exists());
    assert!(!wrk.path("4.csv").exists());

    // Check that the filtered files were not created
    assert!(!wrk.path("0.bak").exists());
    assert!(!wrk.path("2.bak").exists());
    assert!(!wrk.path("4.bak").exists());
}

#[test]
#[cfg(windows)]
fn split_filter_powershell() {
    let wrk = Workdir::new("split_filter_powershell");
    wrk.create("in.csv", data(true));

    let mut cmd = wrk.command("split");
    cmd.args(["--size", "2"])
        .arg("--filter")
        .arg(r#"powershell.exe -NoProfile -NonInteractive -Command Copy-Item -Path $env:FILE -Destination "{}.bak""#)
        .arg(&wrk.path("."))
        .arg("in.csv");

    wrk.assert_success(&mut cmd);

    // Check that the original CSV files were created
    assert!(wrk.path("0.csv").exists());
    assert!(wrk.path("2.csv").exists());
    assert!(wrk.path("4.csv").exists());

    // Check that the bak files were created
    assert!(wrk.path("0.bak").exists());
    assert!(wrk.path("2.bak").exists());
    assert!(wrk.path("4.bak").exists());
}

#[test]
#[cfg(windows)]
fn split_filter_powershell_cleanup() {
    let wrk = Workdir::new("split_filter_powershell_cleanup");
    wrk.create("in.csv", data(true));

    let mut cmd = wrk.command("split");
    cmd.args(["--size", "2"])
        .arg("--filter")
        .arg(r#"powershell.exe -NoProfile -NonInteractive -Command Copy-Item -Path $env:FILE -Destination "{}.bak""#)
        .arg("--filter-cleanup")
        .arg(&wrk.path("."))
        .arg("in.csv");

    wrk.assert_success(&mut cmd);

    // Check that the original CSV files were deleted after compression
    assert!(!wrk.path("0.csv").exists());
    assert!(!wrk.path("2.csv").exists());
    assert!(!wrk.path("4.csv").exists());

    // Check that the bak files were created
    assert!(wrk.path("0.bak").exists());
    assert!(wrk.path("2.bak").exists());
    assert!(wrk.path("4.bak").exists());
}

#[test]
#[cfg(windows)]
fn split_filter_windows_paths() {
    let wrk = Workdir::new("split_filter_windows_paths");
    wrk.create("in.csv", data(true));

    // Test with a path containing spaces and special characters
    let mut cmd = wrk.command("split");
    cmd.args(["--size", "2"])
        .arg("--filter")
        .arg("copy /Y %FILE% {}.bak")
        .arg(&wrk.path("."))
        .arg("in.csv");
    wrk.assert_success(&mut cmd);

    // Check that the original files were created
    assert!(wrk.path("0.csv").exists());
    assert!(wrk.path("2.csv").exists());
    assert!(wrk.path("4.csv").exists());

    // Check that the filtered files were created
    assert!(wrk.path("0.bak").exists());
    assert!(wrk.path("2.bak").exists());
    assert!(wrk.path("4.bak").exists());
}

#[test]
#[cfg(windows)]
fn split_filter_windows_long_paths() {
    let wrk = Workdir::new("split_filter_windows_long_paths");
    wrk.create("in.csv", data(true));

    // Create a deeply nested directory structure to test long paths
    let deep_dir = wrk.path("a/b/c/d/e/f/g/h/i/j/k/l/m/n/o/p/q/r/s/t/u/v/w/x/y/z");
    std::fs::create_dir_all(&deep_dir).unwrap();

    let mut cmd = wrk.command("split");
    cmd.args(["--size", "2"])
        .arg("--filter")
        .arg("copy /Y %FILE% {}.bak")
        .arg(&deep_dir)
        .arg("in.csv");
    wrk.assert_success(&mut cmd);

    // Check that the files were created in the deep directory
    assert!(deep_dir.join("0.csv").exists());
    assert!(deep_dir.join("2.csv").exists());
    assert!(deep_dir.join("4.csv").exists());
    assert!(deep_dir.join("0.bak").exists());
    assert!(deep_dir.join("2.bak").exists());
    assert!(deep_dir.join("4.bak").exists());
}

#[test]
fn split_stdin_100_rows() {
    let wrk = Workdir::new("split_stdin_100_rows");

    // Create a 100 row CSV with headers
    let mut rows = vec![svec!["id", "name", "value"]];

    // Add 100 rows of data
    for i in 0..100 {
        rows.push(vec![
            i.to_string(),
            format!("item_{}", i),
            format!("value_{}", i),
        ]);
    }

    // Create a temporary file with the CSV data
    wrk.create("stdin_data.csv", rows);

    // Run the split command with stdin input
    let mut cmd = wrk.command("split");
    cmd.args(["--size", "20"])
        .arg(wrk.path("."))
        .arg("--quiet")
        .arg("-"); // Use "-" to indicate stdin

    // Set up stdin for the command
    let stdin_data = wrk.read_to_string("stdin_data.csv").unwrap();
    cmd.stdin(std::process::Stdio::piped());

    // Run the command
    let mut child = cmd.spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    std::thread::spawn(move || {
        stdin.write_all(stdin_data.as_bytes()).unwrap();
    });

    // Wait for the command to complete
    let status = child.wait().unwrap();
    assert!(status.success());

    // Verify that 5 files were created (100 rows / 20 rows per file = 5 files)
    assert!(wrk.path("0.csv").exists());
    assert!(wrk.path("20.csv").exists());
    assert!(wrk.path("40.csv").exists());
    assert!(wrk.path("60.csv").exists());
    assert!(wrk.path("80.csv").exists());
    assert!(!wrk.path("100.csv").exists());

    // Verify the content of the first file
    split_eq!(
        wrk,
        "0.csv",
        "\
id,name,value
0,item_0,value_0
1,item_1,value_1
2,item_2,value_2
3,item_3,value_3
4,item_4,value_4
5,item_5,value_5
6,item_6,value_6
7,item_7,value_7
8,item_8,value_8
9,item_9,value_9
10,item_10,value_10
11,item_11,value_11
12,item_12,value_12
13,item_13,value_13
14,item_14,value_14
15,item_15,value_15
16,item_16,value_16
17,item_17,value_17
18,item_18,value_18
19,item_19,value_19
"
    );

    // Verify the content of the last file
    split_eq!(
        wrk,
        "80.csv",
        "\
id,name,value
80,item_80,value_80
81,item_81,value_81
82,item_82,value_82
83,item_83,value_83
84,item_84,value_84
85,item_85,value_85
86,item_86,value_86
87,item_87,value_87
88,item_88,value_88
89,item_89,value_89
90,item_90,value_90
91,item_91,value_91
92,item_92,value_92
93,item_93,value_93
94,item_94,value_94
95,item_95,value_95
96,item_96,value_96
97,item_97,value_97
98,item_98,value_98
99,item_99,value_99
"
    );
}

// ---------------------------------------------------------------------------
// Regression tests for review fixes:
//   B1 — `--chunks 0` rejected on indexed inputs.
//   B2 — empty input + `--filter` no longer underflows in sequential split.
//   B3 — `--kb-size` with header larger than the budget returns a clean error.
//   B4 — kb-size chunks always stay within the budget, even with variable row sizes.
//   U1 — `--filter-cleanup` / `--filter-ignore-errors` require `--filter`.
//   U2 — `--kb-size 0` rejected.
//   U3 — empty input no longer creates a phantom kb-size chunk.
//   B5/U-extra — multi-word filter commands are passed verbatim to the shell.
// ---------------------------------------------------------------------------

#[test]
fn split_chunks_idx_fewer_chunks_than_requested() {
    // 10 rows in 6 chunks is 2 rows/chunk, so only 5 chunks have any rows
    for chunks in ["6", "20"] {
        let wrk = Workdir::new("split_chunks_idx_fewer_chunks_than_requested");
        let mut rows = vec![svec!["n"]];
        rows.extend((0..10).map(|i| vec![i.to_string()]));
        wrk.create("in.csv", rows.clone());
        wrk.create_indexed("in_idx.csv", rows);

        for (input, outdir) in [("in.csv", "seq"), ("in_idx.csv", "par")] {
            let mut cmd = wrk.command("split");
            cmd.args(["--chunks", chunks])
                .arg(wrk.path(outdir))
                .arg(input);
            wrk.run(&mut cmd);
        }

        let read_chunks = |outdir: &str| {
            let mut files: Vec<(String, String)> = std::fs::read_dir(wrk.path(outdir))
                .unwrap()
                .map(|entry| {
                    let path = entry.unwrap().path();
                    let name = path.file_name().unwrap().to_string_lossy().into_owned();
                    (name, std::fs::read_to_string(path).unwrap())
                })
                .collect();
            files.sort();
            files
        };

        let expected_files = if chunks == "6" { 5 } else { 10 };
        let par = read_chunks("par");
        assert_eq!(par.len(), expected_files);
        assert_eq!(par, read_chunks("seq"));
    }
}

#[test]
fn split_idx_headers_only() {
    for (i, args) in [["--chunks", "3"], ["--size", "3"]].into_iter().enumerate() {
        let wrk = Workdir::new(&format!("split_idx_headers_only_{i}"));
        wrk.create("in.csv", vec![svec!["n"]]);

        let mut cmd = wrk.command("index");
        cmd.arg("in.csv");
        wrk.assert_success(&mut cmd);

        let mut cmd = wrk.command("split");
        cmd.args(args).arg(wrk.path("out")).arg("in.csv");
        wrk.assert_success(&mut cmd);

        let files: Vec<_> = std::fs::read_dir(wrk.path("out"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(files, ["0.csv"], "{args:?}");
        split_eq!(wrk, "out/0.csv", "n\n");
    }
}

#[test]
fn split_chunks_zero_rejected() {
    // Regression: parallel_split previously divided by zero; both code paths
    // (sequential and parallel) must reject `--chunks 0`.
    let wrk = Workdir::new("split_chunks_zero_rejected");
    wrk.create("in.csv", data(true));

    let mut cmd = wrk.command("split");
    cmd.args(["--chunks", "0"]).arg(wrk.path(".")).arg("in.csv");
    wrk.assert_err(&mut cmd);

    // also exercise the indexed path
    wrk.create_indexed("in_idx.csv", data(true));
    let mut cmd = wrk.command("split");
    cmd.args(["--chunks", "0"])
        .arg(wrk.path("."))
        .arg("in_idx.csv");
    wrk.assert_err(&mut cmd);
}

#[test]
fn split_kb_size_zero_rejected() {
    let wrk = Workdir::new("split_kb_size_zero_rejected");
    wrk.create("in.csv", data(true));

    let mut cmd = wrk.command("split");
    cmd.args(["--kb-size", "0"])
        .arg(wrk.path("."))
        .arg("in.csv");
    wrk.assert_err(&mut cmd);
}

#[test]
fn split_filter_cleanup_without_filter_rejected() {
    // Regression: --filter-cleanup without --filter was silently ignored.
    let wrk = Workdir::new("split_filter_cleanup_without_filter_rejected");
    wrk.create("in.csv", data(true));

    let mut cmd = wrk.command("split");
    cmd.args(["--size", "2"])
        .arg("--filter-cleanup")
        .arg(wrk.path("."))
        .arg("in.csv");
    wrk.assert_err(&mut cmd);

    let mut cmd_2 = wrk.command("split");
    cmd_2
        .args(["--size", "2"])
        .arg("--filter-ignore-errors")
        .arg(wrk.path("."))
        .arg("in.csv");
    wrk.assert_err(&mut cmd_2);
}

#[test]
fn split_kb_size_header_too_large_rejected() {
    // Regression: header larger than --kb-size used to underflow the budget.
    let wrk = Workdir::new("split_kb_size_header_too_large_rejected");
    let mut wide_header: Vec<String> = Vec::new();
    for i in 0..400 {
        wide_header.push(format!("col_{i:04}"));
    }
    let row: Vec<String> = (0..400).map(|i| format!("v{i:04}")).collect();
    wrk.create("in.csv", vec![wide_header.clone(), row.clone(), row]);

    // 1KB budget vs. ~3KB+ header should produce a clean error.
    let mut cmd = wrk.command("split");
    cmd.args(["--kb-size", "1"])
        .arg(wrk.path("."))
        .arg("in.csv");
    wrk.assert_err(&mut cmd);
}

#[test]
fn split_kb_size_variable_rows_under_budget() {
    // Regression for B4: after a chunk rollover the budget tracker used the
    // wrong row's size, which could allow chunks to over- or under-shoot the
    // requested kb-size when row widths vary.  Build a CSV that mixes short
    // and long rows so any miscount surfaces.
    let wrk = Workdir::new("split_kb_size_variable_rows_under_budget");
    let mut rows: Vec<Vec<String>> = vec![svec!["id", "payload"]];
    for i in 0..200 {
        // Alternate 50-byte and 800-byte payloads.
        let payload = if i % 2 == 0 {
            "x".repeat(50)
        } else {
            "y".repeat(800)
        };
        rows.push(vec![format!("{i}"), payload]);
    }
    wrk.create("in.csv", rows);

    let mut cmd = wrk.command("split");
    cmd.args(["--kb-size", "2"])
        .arg(wrk.path("."))
        .arg("in.csv");
    wrk.run(&mut cmd);

    // Every chunk file must be within budget. Check every numeric-prefixed
    // .csv file in the workdir (skip the input "in.csv").
    let budget = 2 * 1024;
    let mut chunks_seen = 0usize;
    for entry in std::fs::read_dir(wrk.path(".")).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name == "in.csv" || !name.ends_with(".csv") {
            continue;
        }
        let stem = name.trim_end_matches(".csv");
        if stem.parse::<u64>().is_err() {
            continue;
        }
        chunks_seen += 1;
        let len = entry.metadata().unwrap().len();
        assert!(
            len <= budget,
            "chunk {name} is {len} bytes; exceeds {budget}-byte budget"
        );
    }
    assert!(
        chunks_seen > 1,
        "expected multiple chunks, got {chunks_seen}"
    );
}

#[test]
fn split_empty_input_sequential() {
    // Regression for B2/U3: empty input plus --filter must not underflow.
    let wrk = Workdir::new("split_empty_input_sequential");
    wrk.create("in.csv", vec![svec!["h1", "h2"]]);

    let mut cmd = wrk.command("split");
    if cfg!(windows) {
        cmd.args(["--size", "10"])
            .arg("--filter")
            .arg("copy /Y %FILE% {}.bak")
            .arg(wrk.path("."))
            .arg("in.csv");
    } else {
        cmd.args(["--size", "10"])
            .arg("--filter")
            .arg("cp $FILE {}.bak")
            .arg(wrk.path("."))
            .arg("in.csv");
    }
    wrk.assert_success(&mut cmd);
}

#[test]
fn split_empty_input_kb_size() {
    let wrk = Workdir::new("split_empty_input_kb_size");
    wrk.create("in.csv", vec![svec!["h1", "h2"]]);

    let mut cmd = wrk.command("split");
    cmd.args(["--kb-size", "5"])
        .arg(wrk.path("."))
        .arg("in.csv");
    wrk.assert_success(&mut cmd);
    // Empty input must produce zero chunks (no phantom header-only file).
    assert!(!wrk.path("0.csv").exists());
}

#[test]
#[cfg(not(windows))]
fn split_filter_multiword_command() {
    // Regression for B5: even on Unix, ensure that filter commands containing
    // multiple words and shell metacharacters survive the round-trip.
    let wrk = Workdir::new("split_filter_multiword_command");
    wrk.create("in.csv", data(true));

    let mut cmd = wrk.command("split");
    cmd.args(["--size", "2"])
        .arg("--filter")
        .arg("sh -c 'cp \"$FILE\" \"$FILE.bak\"'")
        .arg(wrk.path("."))
        .arg("in.csv");
    wrk.assert_success(&mut cmd);
    assert!(wrk.path("0.csv.bak").exists());
}

#[test]
#[cfg(windows)]
fn split_filter_multiword_command_windows() {
    // Regression for B5 on Windows: previously the command was split on spaces
    // before being handed to `cmd /C`, breaking quoted arguments. Use a quoted
    // destination path with an embedded space to assert it survives intact.
    let wrk = Workdir::new("split_filter_multiword_command_windows");
    wrk.create("in.csv", data(true));

    // The destination filename ("name with space.bak") contains a literal
    // space inside a quoted argument; the pre-fix code would split on this
    // space and copy to the wrong path.
    let mut cmd = wrk.command("split");
    cmd.args(["--size", "2"])
        .arg("--filter")
        .arg("copy /Y %FILE% \"name with space.bak\"")
        .arg(&wrk.path("."))
        .arg("in.csv");
    wrk.assert_success(&mut cmd);
    assert!(wrk.path("name with space.bak").exists());
}

// issue #4446: a special-format input (.gz/.zip/.parquet/...) is read through a CONVERTED
// temp file, and every Config instance converts to its OWN temp path. When an autoindex is
// created, `parallel_split`'s workers used to rebuild `self.rconfig()`, resolve a DIFFERENT
// temp, and find no index beside it - failing with "io error: No such file or directory" and
// writing zero chunk files. Workers now share the parent's already-resolved Config.
//
// QSV_AUTOINDEX_SIZE=1 forces the autoindex, and `--size 10` on the 100-row fixture yields
// 10 chunks: `parallel_split` short-circuits to `sequential_split` when nchunks == 1, which
// would exercise nothing.
#[test]
fn split_from_zip_parallel_autoindexed() {
    let wrk = Workdir::new("split_from_zip_parallel_autoindexed");
    let zip_file = wrk.load_test_file("boston311-100.csv.zip");
    let csv_file = wrk.load_test_file("boston311-100.csv");

    let split_into = |input: &str, outdir: &str| {
        wrk.create_subdir(outdir).unwrap();
        let mut cmd = wrk.command("split");
        cmd.env("QSV_AUTOINDEX_SIZE", "1")
            .args(["--size", "10"])
            .arg(wrk.path(outdir))
            .arg(input);
        wrk.assert_success(&mut cmd);
    };

    split_into(&zip_file, "zipout");
    split_into(&csv_file, "csvout");

    // every chunk must exist and be byte-identical to the same split of the uncompressed
    // input. Asserting only exit 0 would also pass if the fix silently went sequential.
    for start in (0..100).step_by(10) {
        let from_zip = wrk
            .read_to_string(&format!("zipout/{start}.csv"))
            .unwrap_or_else(|e| panic!("missing chunk zipout/{start}.csv: {e}"));
        let from_csv = wrk
            .read_to_string(&format!("csvout/{start}.csv"))
            .unwrap_or_else(|e| panic!("missing chunk csvout/{start}.csv: {e}"));
        assert_eq!(
            from_zip, from_csv,
            "chunk {start}.csv from a .zip input must equal the same chunk from the uncompressed \
             input"
        );
    }
}

#[test]
fn split_chunks_dash_piped_stdin() {
    // with `-`, stdin wasn't saved to a temp file (only no input was), so --chunks' row
    // count consumed it: small inputs became 1 chunk ("Rows/chunk: 0"), large ones hit a
    // CSV field-count error
    let wrk = Workdir::new("split_chunks_dash_piped_stdin");
    let mut cmd = wrk.command("split");
    cmd.args(["out", "--chunks", "4", "-"]);
    let output = wrk.output_with_piped_stdin(&mut cmd, crate::workdir::piped_stdin_csv().into());
    assert!(output.status.success(), "{output:?}");

    let chunk_rows = crate::workdir::PIPED_STDIN_ROWS / 4;
    for chunk in 0..4 {
        let start = chunk * chunk_rows;
        let part = wrk.read_to_string(&format!("out/{start}.csv")).unwrap();
        let mut lines = part.lines();
        assert_eq!(lines.next(), Some("id,grp,txt"));
        let rows: Vec<&str> = lines.collect();
        assert_eq!(rows.len(), chunk_rows);
        assert!(rows[0].starts_with(&format!("{start},")), "{}", rows[0]);
    }
}

// Chunks are named after their first row, so the first one is 0.csv. If that was the input, it was
// truncated and ended up with only the first chunk, with exit code 0.
#[test]
fn split_refuses_to_overwrite_input() {
    let wrk = Workdir::new("split_refuses_to_overwrite_input");
    let data = "n\n0\n1\n2\n3\n4\n5\n";
    wrk.create_from_string("0.csv", data);

    for indexed in [false, true] {
        if indexed {
            let mut cmd = wrk.command("index");
            cmd.arg("0.csv");
            wrk.assert_success(&mut cmd);
        }
        let mut cmd = wrk.command("split");
        cmd.args(["--size", "2", ".", "0.csv"]);
        let stderr = wrk.stderr_on_error(&mut cmd);
        assert!(stderr.contains("is also the input file"), "{stderr}");
        assert_eq!(
            std::fs::read_to_string(wrk.path("0.csv")).unwrap(),
            data,
            "indexed: {indexed}"
        );
    }

    let mut cmd = wrk.command("split");
    cmd.args(["--size", "2", "out", "0.csv"]);
    wrk.assert_success(&mut cmd);
}

// Stdin is saved to a temp file first, so the input's path alone doesn't show that it is 0.csv.
#[test]
fn split_refuses_to_overwrite_redirected_stdin() {
    let wrk = Workdir::new("split_refuses_to_overwrite_redirected_stdin");
    let data = "n\n0\n1\n2\n3\n4\n5\n";
    wrk.create_from_string("0.csv", data);

    for dash in [false, true] {
        let mut cmd = wrk.command("split");
        cmd.args(["--size", "2", "."]);
        if dash {
            cmd.arg("-");
        }
        cmd.stdin(std::fs::File::open(wrk.path("0.csv")).unwrap());
        let stderr = wrk.stderr_on_error(&mut cmd);
        assert!(stderr.contains("is also the input file"), "{stderr}");
        assert_eq!(
            std::fs::read_to_string(wrk.path("0.csv")).unwrap(),
            data,
            "dash: {dash}"
        );
    }
}
