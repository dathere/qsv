use crate::workdir::Workdir;

fn setup(name: &str) -> Workdir {
    let data = vec![
        svec!["id", "name", "age", "status", "score"],
        svec!["1", "Alice", "30", "active", "85"],
        svec!["2", "Bob", "25", "inactive", "92"],
        svec!["3", "Carol", "35", "active", "78"],
        svec!["4", "Dave", "28", "active", "95"],
        svec!["5", "Eve", "32", "active", "88"],
        svec!["6", "Frank", "27", "inactive", "76"],
        svec!["7", "Grace", "31", "active", "91"],
        svec!["8", "Heidi", "29", "active", "83"],
        svec!["9", "Ivan", "33", "inactive", "79"],
        svec!["10", "Judy", "26", "active", "94"],
    ];

    let wrk = Workdir::new(name);
    wrk.create("data.csv", data);
    wrk
}

fn setup_join(name: &str) -> Workdir {
    let data1 = vec![
        svec!["id", "name", "dept_id"],
        svec!["1", "Alice", "10"],
        svec!["2", "Bob", "20"],
        svec!["3", "Carol", "10"],
        svec!["4", "Dave", "30"],
        svec!["5", "Eve", "20"],
    ];
    let data2 = vec![
        svec!["dept_id", "dept_name"],
        svec!["10", "Engineering"],
        svec!["20", "Marketing"],
        svec!["30", "Sales"],
    ];

    let wrk = Workdir::new(name);
    wrk.create("employees.csv", data1);
    wrk.create("departments.csv", data2);
    wrk
}

#[test]
fn scoresql_basic() {
    let wrk = setup("scoresql_basic");
    let mut cmd = wrk.command("scoresql");
    cmd.arg("data.csv");
    cmd.arg("SELECT * FROM data WHERE age > 30");

    let got = wrk.output(&mut cmd);
    let stdout = String::from_utf8_lossy(&got.stdout);
    assert!(stdout.contains("Score:"));
    assert!(stdout.contains("/100"));
    assert!(stdout.contains("=== Query Plan ==="));
    assert!(stdout.contains("=== Scoring Breakdown ==="));
}

#[test]
fn scoresql_json_output() {
    let wrk = setup("scoresql_json_output");
    let mut cmd = wrk.command("scoresql");
    cmd.arg("--json");
    cmd.arg("data.csv");
    cmd.arg("SELECT * FROM data WHERE age > 30");

    let got = wrk.output(&mut cmd);
    let stdout = String::from_utf8_lossy(&got.stdout);
    // Should be valid JSON
    let parsed: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert!(parsed["score"].is_number());
    assert!(parsed["max_score"].is_number());
    assert_eq!(parsed["max_score"], 100);
    assert!(parsed["rating"].is_string());
    assert!(parsed["plan"].is_string());
    assert!(parsed["breakdown"].is_array());
    assert!(parsed["suggestions"].is_array());
    assert!(parsed["cache_status"].is_object());
}

#[test]
fn scoresql_select_star_warning() {
    let wrk = setup("scoresql_select_star_warning");
    let mut cmd = wrk.command("scoresql");
    cmd.arg("--json");
    cmd.arg("data.csv");
    cmd.arg("SELECT * FROM data");

    let got = wrk.output(&mut cmd);
    let stdout = String::from_utf8_lossy(&got.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).unwrap();

    // Should have SELECT * suggestion
    let suggestions = parsed["suggestions"].as_array().unwrap();
    let has_select_star_warning = suggestions
        .iter()
        .any(|s| s.as_str().unwrap_or_default().contains("SELECT *"));
    assert!(
        has_select_star_warning,
        "Expected SELECT * warning in suggestions"
    );
}

#[test]
fn scoresql_order_by_no_limit() {
    let wrk = setup("scoresql_order_by_no_limit");
    let mut cmd = wrk.command("scoresql");
    cmd.arg("--json");
    cmd.arg("data.csv");
    cmd.arg("SELECT name, score FROM data ORDER BY score DESC");

    let got = wrk.output(&mut cmd);
    let stdout = String::from_utf8_lossy(&got.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).unwrap();

    let suggestions = parsed["suggestions"].as_array().unwrap();
    let has_limit_warning = suggestions
        .iter()
        .any(|s| s.as_str().unwrap_or_default().contains("LIMIT"));
    assert!(
        has_limit_warning,
        "Expected LIMIT suggestion for ORDER BY without LIMIT"
    );
}

#[test]
fn scoresql_join_query() {
    let wrk = setup_join("scoresql_join_query");
    let mut cmd = wrk.command("scoresql");
    cmd.arg("--json");
    cmd.arg("employees.csv");
    cmd.arg("departments.csv");
    cmd.arg(
        "SELECT e.name, d.dept_name FROM employees e JOIN departments d ON e.dept_id = d.dept_id",
    );

    let got = wrk.output(&mut cmd);
    let stdout = String::from_utf8_lossy(&got.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert!(parsed["score"].as_u64().unwrap() > 0);
}

#[test]
fn scoresql_with_limit() {
    let wrk = setup("scoresql_with_limit");
    let mut cmd = wrk.command("scoresql");
    cmd.arg("--json");
    cmd.arg("data.csv");
    cmd.arg("SELECT name, score FROM data ORDER BY score DESC LIMIT 5");

    let got = wrk.output(&mut cmd);
    let stdout = String::from_utf8_lossy(&got.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).unwrap();

    // With LIMIT, should not have the ORDER BY without LIMIT warning
    let suggestions = parsed["suggestions"].as_array().unwrap();
    let has_limit_warning = suggestions
        .iter()
        .any(|s| s.as_str().unwrap().contains("Add LIMIT to ORDER BY"));
    assert!(
        !has_limit_warning,
        "Should NOT have LIMIT warning when LIMIT is present"
    );
}

#[test]
fn scoresql_table_aliases() {
    let wrk = setup("scoresql_table_aliases");
    let mut cmd = wrk.command("scoresql");
    cmd.arg("data.csv");
    cmd.arg("SELECT name, score FROM _t_1 WHERE age > 25 LIMIT 5");

    let got = wrk.output(&mut cmd);
    let stdout = String::from_utf8_lossy(&got.stdout);
    assert!(stdout.contains("Score:"));
}

#[test]
fn scoresql_output_file() {
    let wrk = setup("scoresql_output_file");
    let mut cmd = wrk.command("scoresql");
    cmd.arg("--json");
    cmd.arg("-o");
    cmd.arg(wrk.path("report.json"));
    cmd.arg("data.csv");
    cmd.arg("SELECT * FROM data");

    wrk.output(&mut cmd);

    // Check the output file exists and contains valid JSON
    let output = std::fs::read_to_string(wrk.path("report.json")).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert!(parsed["score"].is_number());
}

#[test]
fn scoresql_rating_categories() {
    let wrk = setup("scoresql_rating_categories");
    let mut cmd = wrk.command("scoresql");
    cmd.arg("--json");
    cmd.arg("data.csv");
    cmd.arg("SELECT name FROM data WHERE age > 30 LIMIT 10");

    let got = wrk.output(&mut cmd);
    let stdout = String::from_utf8_lossy(&got.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).unwrap();

    let rating = parsed["rating"].as_str().unwrap();
    assert!(
        ["Excellent", "Good", "Fair", "Poor", "Very Poor"].contains(&rating),
        "Rating should be one of the valid categories, got: {rating}"
    );
}

#[test]
fn scoresql_breakdown_structure() {
    let wrk = setup("scoresql_breakdown_structure");
    let mut cmd = wrk.command("scoresql");
    cmd.arg("--json");
    cmd.arg("data.csv");
    cmd.arg("SELECT * FROM data");

    let got = wrk.output(&mut cmd);
    let stdout = String::from_utf8_lossy(&got.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).unwrap();

    let breakdown = parsed["breakdown"].as_array().unwrap();
    assert_eq!(breakdown.len(), 5, "Should have 5 scoring categories");

    let categories: Vec<&str> = breakdown
        .iter()
        .map(|b| b["category"].as_str().unwrap())
        .collect();
    assert!(categories.contains(&"Type optimization"));
    assert!(categories.contains(&"Join cardinality"));
    assert!(categories.contains(&"Filter selectivity"));
    assert!(categories.contains(&"Data distribution"));
    assert!(categories.contains(&"Query patterns"));
}

#[test]
fn scoresql_no_where_clause() {
    let wrk = setup("scoresql_no_where_clause");
    let mut cmd = wrk.command("scoresql");
    cmd.arg("--json");
    cmd.arg("data.csv");
    cmd.arg("SELECT name FROM data LIMIT 5");

    let got = wrk.output(&mut cmd);
    let stdout = String::from_utf8_lossy(&got.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).unwrap();

    // Filter selectivity should be half score for no WHERE clause
    let breakdown = parsed["breakdown"].as_array().unwrap();
    let filter = breakdown
        .iter()
        .find(|b| b["category"].as_str().unwrap() == "Filter selectivity")
        .unwrap();
    assert_eq!(
        filter["score"].as_u64().unwrap(),
        10,
        "No WHERE clause should give half the filter score"
    );
    assert!(
        filter["detail"]
            .as_str()
            .unwrap()
            .contains("no WHERE clause")
    );
}

#[test]
fn scoresql_invalid_sql() {
    let wrk = setup("scoresql_invalid_sql");
    let mut cmd = wrk.command("scoresql");
    cmd.arg("data.csv");
    cmd.arg("SELECTED * FROM data");

    let got = wrk.output(&mut cmd);
    let stderr = String::from_utf8_lossy(&got.stderr);
    assert!(
        stderr.contains("Failed to execute SQL query"),
        "Expected 'Failed to execute SQL query' in stderr, got: {stderr}"
    );
    assert!(
        stderr.contains("SELECTED * FROM data"),
        "Expected the invalid SQL in stderr, got: {stderr}"
    );
    assert!(
        stderr.contains("Hint: Check your SQL syntax"),
        "Expected syntax hint in stderr, got: {stderr}"
    );
    assert!(!got.status.success(), "Expected command to fail");
}

#[test]
fn scoresql_sql_script() {
    let wrk = setup("scoresql_sql_script");

    // Create a SQL script with comments and multiple queries.
    // Only the last query should be scored.
    let sql_script = r#"
-- This is a comment
SELECT * FROM data;
-- Another comment
SELECT name, score FROM data WHERE age > 30 LIMIT 5;
"#;
    wrk.create_from_string("script.sql", sql_script);

    let mut cmd = wrk.command("scoresql");
    cmd.arg("--json");
    cmd.arg("data.csv");
    cmd.arg(wrk.path("script.sql"));

    let got = wrk.output(&mut cmd);
    assert!(
        got.status.success(),
        "scoresql failed: {}",
        String::from_utf8_lossy(&got.stderr)
    );
    let stdout = String::from_utf8_lossy(&got.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).unwrap();

    // Should produce a valid score from the last query
    assert!(parsed["score"].is_number());
    assert!(parsed["max_score"].is_number());

    // The last query has specific columns (not SELECT *), so there should be
    // no SELECT * warning
    let suggestions = parsed["suggestions"].as_array().unwrap();
    let has_select_star_warning = suggestions
        .iter()
        .any(|s| s.as_str().unwrap_or_default().contains("SELECT *"));
    assert!(
        !has_select_star_warning,
        "Last query uses specific columns, should NOT have SELECT * warning"
    );
}

// ─── Regression tests for scoresql review-fix commit ────────────────────────

/// Regression: a malformed `USING` clause where `)` precedes `(` used to panic
/// inside `extract_join_columns` (slice index out-of-order).
#[test]
fn scoresql_malformed_using_no_panic() {
    let wrk = setup("scoresql_malformed_using_no_panic");
    let mut cmd = wrk.command("scoresql");
    cmd.arg("data.csv");
    // The pathological substring "USING ) ... (" will not be syntactically valid
    // SQL, but it must not panic our parser.
    cmd.arg(
        "SELECT * FROM data WHERE name = 'a USING ) WHERE x = (1)' AND status = 'active' LIMIT 5",
    );

    // We don't care whether the score query succeeds — just that we exit
    // cleanly and don't abort with a Rust panic.
    let got = wrk.output_stderr(&mut cmd);
    assert!(
        !got.contains("panicked") && !got.contains("slice index"),
        "unexpected panic: {got}"
    );
}

/// Regression: an alias inside a string literal (`'_t_1'`) used to be
/// rewritten by the polars alias-replacement pass, corrupting the literal.
#[test]
fn scoresql_alias_inside_string_literal() {
    let wrk = setup("scoresql_alias_inside_string_literal");
    let mut cmd = wrk.command("scoresql");
    cmd.arg("--json");
    cmd.arg("data.csv");
    cmd.arg("SELECT '_t_1' AS label, name FROM _t_1 LIMIT 1");

    let got = wrk.output(&mut cmd);
    assert!(
        got.status.success(),
        "scoresql failed: {}",
        String::from_utf8_lossy(&got.stderr)
    );
    let stdout = String::from_utf8_lossy(&got.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    // We mainly want a clean exit and a parseable score; the literal should
    // not have caused a "table not found" error from polars.
    assert!(parsed["score"].is_number());
}

#[test]
fn scoresql_keyword_inside_string_literal() {
    // Use a self-contained fixture so this test doesn't depend on the shared
    // `setup()` schema (it only needs *a* string column to project out).
    let wrk = Workdir::new("scoresql_keyword_inside_string_literal");
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "name"],
            svec!["1", "Alice"],
            svec!["2", "Bob"],
            svec!["3", "Carol"],
        ],
    );

    let mut cmd = wrk.command("scoresql");
    cmd.arg("--json");
    cmd.arg("data.csv");
    // The literal contains "SELECT *" and "WHERE", but the actual query has
    // explicit columns and no WHERE — the score should reflect the actual
    // query, not the contents of the string.
    cmd.arg("SELECT 'SELECT * WHERE x' AS note, name FROM data LIMIT 5");

    let got = wrk.output(&mut cmd);
    assert!(
        got.status.success(),
        "scoresql failed: {}",
        String::from_utf8_lossy(&got.stderr)
    );
    let stdout = String::from_utf8_lossy(&got.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let suggestions = parsed["suggestions"].as_array().unwrap();
    let has_select_star_warning = suggestions
        .iter()
        .any(|s| s.as_str().unwrap_or_default().contains("SELECT *"));
    assert!(
        !has_select_star_warning,
        "SELECT * appearing only inside a string literal should not trigger the warning"
    );
}

#[test]
fn scoresql_duplicate_file_stem_rejected() {
    let wrk = setup("scoresql_duplicate_file_stem_rejected");
    // Create a second `data.csv` under a subdirectory so its file stem
    // collides with the top-level one.
    std::fs::create_dir_all(wrk.path("nested")).unwrap();
    wrk.create(
        "nested/data.csv",
        vec![svec!["id", "x"], svec!["1", "a"], svec!["2", "b"]],
    );

    let mut cmd = wrk.command("scoresql");
    cmd.arg("data.csv");
    cmd.arg("nested/data.csv");
    cmd.arg("SELECT * FROM data LIMIT 1");

    // Use `output()` so we can also assert non-zero exit — a future regression
    // that downgrades duplicate-stem detection to a warning would otherwise
    // slip through if we only matched stderr text.
    let got = wrk.output(&mut cmd);
    let stderr = String::from_utf8_lossy(&got.stderr);
    assert!(
        !got.status.success(),
        "scoresql should fail on duplicate stems but succeeded; stderr: {stderr}"
    );
    assert!(
        stderr.contains("Duplicate table name"),
        "expected duplicate-stem error, got: {stderr}"
    );
}

#[test]
fn scoresql_underscore_select_not_subquery() {
    let wrk = setup("scoresql_underscore_select_not_subquery");
    let mut cmd = wrk.command("scoresql");
    cmd.arg("--json");
    cmd.arg("data.csv");
    // The token `_SELECT` inside the literal must not flip `has_subquery`,
    // and the literal-skipping mask should keep the bare WHERE clause clean.
    cmd.arg("SELECT name FROM data WHERE name = '_SELECT(x)' LIMIT 1");

    let got = wrk.output(&mut cmd);
    assert!(
        got.status.success(),
        "scoresql failed: {}",
        String::from_utf8_lossy(&got.stderr)
    );
    let stdout = String::from_utf8_lossy(&got.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let suggestions = parsed["suggestions"].as_array().unwrap();
    let has_subquery_suggestion = suggestions
        .iter()
        .any(|s| s.as_str().unwrap_or_default().contains("nested subqueries"));
    assert!(
        !has_subquery_suggestion,
        "_SELECT(...) inside a string literal must not be treated as a subquery"
    );
}

#[test]
fn scoresql_filter_on_rare_value_not_penalized() {
    // Self-contained fixture with an explicitly skewed `status` column:
    // 7 'active' rows + 3 'inactive' rows -> 70% / 30%. Filtering on the
    // rare value must NOT trigger the low-selectivity penalty.
    let wrk = Workdir::new("scoresql_filter_on_rare_value_not_penalized");
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "name", "status"],
            svec!["1", "Alice", "active"],
            svec!["2", "Bob", "active"],
            svec!["3", "Carol", "active"],
            svec!["4", "Dave", "active"],
            svec!["5", "Eve", "active"],
            svec!["6", "Frank", "active"],
            svec!["7", "Grace", "active"],
            svec!["8", "Heidi", "inactive"],
            svec!["9", "Ivan", "inactive"],
            svec!["10", "Judy", "inactive"],
        ],
    );

    let mut cmd = wrk.command("scoresql");
    cmd.arg("--json");
    cmd.arg("data.csv");
    cmd.arg("SELECT name FROM data WHERE status = 'inactive'");

    let got = wrk.output(&mut cmd);
    assert!(
        got.status.success(),
        "scoresql failed: {}",
        String::from_utf8_lossy(&got.stderr)
    );
    let stdout = String::from_utf8_lossy(&got.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let suggestions = parsed["suggestions"].as_array().unwrap();
    let has_unselective_warning = suggestions.iter().any(|s| {
        let txt = s.as_str().unwrap_or_default();
        txt.contains("filter matches") && txt.contains("selective predicate")
    });
    assert!(
        !has_unselective_warning,
        "filter on a rare value should not trigger the low-selectivity penalty: {suggestions:?}"
    );
}

/// Regression: a quoted-string filter `WHERE col = 'NULL'` must NOT collapse
/// into the SQL keyword `NULL` lookup (which matches empty cells). The two
/// forms are tagged differently at extraction time so they keep distinct
/// frequency-cache lookup semantics.
#[test]
fn scoresql_quoted_null_distinct_from_keyword_null() {
    // Build a fixture where the *string* "NULL" is the dominant value but
    // there are no actual nulls. If quoted-vs-keyword tagging is broken,
    // the keyword normalization (`NULL` -> empty cell) would make the
    // quoted lookup spuriously match the empty-cell branch instead.
    let wrk = Workdir::new("scoresql_quoted_null_distinct_from_keyword_null");
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "label"],
            svec!["1", "NULL"],
            svec!["2", "NULL"],
            svec!["3", "NULL"],
            svec!["4", "NULL"],
            svec!["5", "NULL"],
            svec!["6", "NULL"],
            svec!["7", "NULL"],
            svec!["8", "NULL"],
            svec!["9", "active"],
            svec!["10", "active"],
        ],
    );

    let mut cmd = wrk.command("scoresql");
    cmd.arg("--json");
    cmd.arg("data.csv");
    // Quoted-string `'NULL'` should match the literal string "NULL" in the
    // frequency cache (80% of rows) and trigger the low-selectivity warning.
    cmd.arg("SELECT id FROM data WHERE label = 'NULL'");

    let got = wrk.output(&mut cmd);
    assert!(
        got.status.success(),
        "scoresql failed: {}",
        String::from_utf8_lossy(&got.stderr)
    );
    let stdout = String::from_utf8_lossy(&got.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let suggestions = parsed["suggestions"].as_array().unwrap();
    let has_unselective_warning = suggestions.iter().any(|s| {
        let txt = s.as_str().unwrap_or_default();
        txt.contains("filter matches") && txt.contains("selective predicate")
    });
    assert!(
        has_unselective_warning,
        "filter on quoted string 'NULL' (80% of rows) should trigger low-selectivity warning — \
         got: {suggestions:?}"
    );
}

// --delimiter used to carry a docopt `[default: ,]`, so QSV_DEFAULT_DELIMITER was never
// read and the query failed with "unable to find column".
#[test]
fn scoresql_default_delimiter_env() {
    let wrk = Workdir::new("scoresql_default_delimiter_env");
    wrk.create_from_string("in.txt", "a;b\n1;2\n");
    let mut cmd = wrk.command("scoresql");
    cmd.env("QSV_DEFAULT_DELIMITER", ";")
        .env("QSV_SKIP_FORMAT_CHECK", "1")
        .args(["in.txt", "select b from in", "--json", "--quiet"]);
    wrk.assert_success(&mut cmd);
}

// QSV_DEFAULT_DELIMITER only applies to unrecognized extensions: a .csv is read with a comma
// (roborev on #4819).
#[test]
fn scoresql_default_delimiter_env_ignored_for_csv_extension() {
    let wrk = Workdir::new("scoresql_default_delimiter_env_ignored_for_csv_extension");
    wrk.create_from_string("data.csv", "a,b\n1,2\n");
    let mut cmd = wrk.command("scoresql");
    cmd.env("QSV_DEFAULT_DELIMITER", ";").args([
        "data.csv",
        "select b from data",
        "--json",
        "--quiet",
    ]);
    wrk.assert_success(&mut cmd);
}

// the stats cache must parse the same columns as the query plan: a .tsv is cached with tabs,
// even when QSV_DEFAULT_DELIMITER (or, before #4819, the forced comma) says otherwise
#[test]
fn scoresql_tsv_cache_ignores_default_delimiter_env() {
    let wrk = Workdir::new("scoresql_tsv_cache_ignores_default_delimiter_env");
    wrk.create_from_string("in.tsv", "a\tb\n1\t2\n");
    let mut cmd = wrk.command("scoresql");
    cmd.env("QSV_DEFAULT_DELIMITER", ";")
        .args(["in.tsv", "select b from in", "--json", "--quiet"]);
    wrk.assert_success(&mut cmd);
    let stats = wrk.read_to_string("in.stats.csv").unwrap();
    let fields: Vec<&str> = stats
        .lines()
        .skip(1)
        .map(|l| l.split(',').next().unwrap())
        .collect();
    assert_eq!(fields, vec!["a", "b"]);
}

// stdin is copied to a temp `stdin.csv`; that made-up extension must not override
// QSV_DEFAULT_DELIMITER (roborev on #4821)
#[test]
fn scoresql_stdin_default_delimiter_env() {
    use std::{io::Write, process};

    let wrk = Workdir::new("scoresql_stdin_default_delimiter_env");
    let mut cmd = wrk.command("scoresql");
    cmd.env("QSV_DEFAULT_DELIMITER", ";")
        .args(["-", "select b from stdin", "--json", "--quiet"])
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
}

#[test]
fn scoresql_plan_uses_polars_default_optimizations() {
    // The plan scoresql shows uses Polars' default OptFlags, the ones sqlp runs queries with,
    // so the inner ORDER BY a (overridden by the outer ORDER BY b) is collapsed away.
    let wrk = Workdir::new("scoresql_plan_uses_polars_default_optimizations");
    wrk.create(
        "o.csv",
        vec![svec!["a", "b"], svec!["1", "x"], svec!["2", "y"]],
    );

    let mut cmd = wrk.command("scoresql");
    cmd.arg("o.csv")
        .arg("SELECT a, b FROM (SELECT * FROM o ORDER BY a) AS s ORDER BY b");
    let out: String = wrk.stdout_on_success(&mut cmd);
    assert_eq!(out.matches("SORT BY").count(), 1, "{out}");
}

/// Regression: a frequency-cache column stored as a single sentinel (`<NON_UTF8>`, `<ALL_UNIQUE>`,
/// `<HIGH_CARDINALITY>`) has no per-value data. A WHERE literal equal to the sentinel's text used
/// to "match" the sentinel entry, which is stamped 100%, and was penalized as matching ~100% of
/// rows.
#[test]
fn scoresql_sentinel_text_literal_is_not_a_match() {
    let wrk = Workdir::new("scoresql_sentinel_text_literal_is_not_a_match");
    // `name` holds Latin-1 bytes, so the frequency cache stores it as `<NON_UTF8>`; `id` is all
    // unique, so it is stored as `<ALL_UNIQUE>`.
    std::fs::write(
        wrk.path("data.csv"),
        b"id,name\n1,P\xe9\n2,P\xe8\n3,P\xe9\n4,Q\n5,Q\n6,P\xe9\n7,R\n8,R\n9,P\xe8\n10,S\n",
    )
    .unwrap();

    for (sql, col) in [
        ("SELECT id FROM data WHERE name = '<NON_UTF8>'", "name"),
        ("SELECT name FROM data WHERE id = '<ALL_UNIQUE>'", "id"),
    ] {
        let mut cmd = wrk.command("scoresql");
        cmd.arg("--json").arg("data.csv").arg(sql);
        let got = wrk.output(&mut cmd);
        assert!(
            got.status.success(),
            "scoresql failed: {}",
            String::from_utf8_lossy(&got.stderr)
        );
        let stdout = String::from_utf8_lossy(&got.stdout);
        let cache = std::fs::read_to_string(wrk.path("data.freq.csv.data.jsonl")).unwrap();
        assert!(
            cache.contains(r#""value":"<NON_UTF8>""#)
                && cache.contains(r#""value":"<ALL_UNIQUE>""#),
            "fixture must produce both sentinels, got:\n{cache}"
        );
        assert!(
            !stdout.contains(&format!("data.{col}' filter matches"))
                && !stdout.contains(&format!("data.{col} filter value matches"))
                && !stdout.contains(&format!("data.{col} is highly skewed")),
            "a sentinel must not be treated as a value covering 100% of rows ({sql}):\n{stdout}"
        );
    }
}

// As for sqlp: a stdin spool passed down in QSV_STDIN_SPOOL is read with stdin's delimiter
// (roborev 5829). Read with a comma, column `b` did not exist.
#[test]
fn scoresql_inherited_stdin_spool_default_delimiter_env() {
    let wrk = Workdir::new("scoresql_inherited_stdin_spool_default_delimiter_env");
    std::fs::create_dir_all(wrk.path("spool")).unwrap();
    let spool = wrk.path("spool").join("stdin.csv");
    std::fs::write(&spool, "a|b\n1|x\n2|y\n").unwrap();
    let spool = spool.canonicalize().unwrap();

    let mut cmd = wrk.command("scoresql");
    cmd.env("QSV_STDIN_SPOOL", &spool)
        .env("QSV_DEFAULT_DELIMITER", "|")
        .arg(&spool)
        .arg("select b from stdin");
    let output = wrk.output(&mut cmd);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "stderr: {stderr}");
    assert!(
        !stderr.contains("unable to find column"),
        "stderr: {stderr}"
    );
}

#[test]
fn scoresql_duckdb_sniff_preamble_skips_preamble_lines() {
    // DuckDB's own sniffer reads this preamble's first line as the header; with
    // QSV_SNIFF_PREAMBLE, qsv passes its sniffed preamble to read_csv_auto as skip=
    if std::process::Command::new("duckdb")
        .arg("--version")
        .output()
        .is_err()
    {
        eprintln!("Skipping: duckdb not found in PATH");
        return;
    }
    let wrk = Workdir::new("scoresql_duckdb_sniff_preamble_skips_preamble_lines");
    let mut csv = String::from("a,b,c,d\nSource\nid,name,amount\n");
    for i in 1..=40 {
        csv.push_str(&format!("{i},n{i},{}\n", i * 10));
    }
    wrk.create_from_string("p.csv", &csv);
    let mut cmd = wrk.command("scoresql");
    cmd.env("QSV_SNIFF_PREAMBLE", "1")
        .env_remove("QSV_DUCKDB_PATH")
        .args(["--duckdb", "--json", "p.csv"])
        .arg("SELECT name FROM p WHERE amount > 100");
    let got: String = wrk.stdout(&mut cmd);
    let json: serde_json::Value = serde_json::from_str(&got).unwrap();
    assert!(json["score"].as_u64().is_some(), "{got}");
}

/// Run `scoresql --json` and return the parsed report.
fn score_json(wrk: &Workdir, args: &[&str]) -> serde_json::Value {
    let mut cmd = wrk.command("scoresql");
    cmd.arg("--json").args(args);
    let got: String = wrk.stdout(&mut cmd);
    serde_json::from_str(&got).unwrap_or_else(|e| panic!("{e}: {got}"))
}

/// `(score, detail)` of one scoring-breakdown category.
fn category(report: &serde_json::Value, name: &str) -> (u64, String) {
    let b = report["breakdown"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["category"] == name)
        .unwrap_or_else(|| panic!("no {name} category in {report}"));
    (
        b["score"].as_u64().unwrap(),
        b["detail"].as_str().unwrap().to_string(),
    )
}

#[test]
fn scoresql_join_on_at_line_start_is_not_cartesian() {
    let wrk = setup_join("scoresql_join_on_at_line_start_is_not_cartesian");
    let report = score_json(
        &wrk,
        &[
            "employees.csv",
            "departments.csv",
            "SELECT e.name FROM employees e JOIN departments d\nON e.dept_id = d.dept_id LIMIT 5",
        ],
    );
    let (score, detail) = category(&report, "Join cardinality");
    assert!(!detail.contains("cartesian"), "{detail}");
    assert!(score > 0, "{report}");
}

#[test]
fn scoresql_join_unqualified_keys_are_not_cartesian() {
    let wrk = setup_join("scoresql_join_unqualified_keys_are_not_cartesian");
    let report = score_json(
        &wrk,
        &[
            "employees.csv",
            "departments.csv",
            "SELECT name FROM employees JOIN (SELECT dept_id AS did, dept_name FROM departments) \
             t ON dept_id = did LIMIT 5",
        ],
    );
    let (_, detail) = category(&report, "Join cardinality");
    assert!(!detail.contains("cartesian"), "{detail}");
    let (_, patterns) = category(&report, "Query patterns");
    assert!(!patterns.contains("cartesian"), "{patterns}");
}

#[test]
fn scoresql_cross_join_without_condition_is_still_cartesian() {
    let wrk = setup_join("scoresql_cross_join_without_condition_is_still_cartesian");
    let report = score_json(
        &wrk,
        &[
            "employees.csv",
            "departments.csv",
            "SELECT name FROM employees CROSS JOIN departments LIMIT 5",
        ],
    );
    assert_eq!(category(&report, "Join cardinality").0, 0, "{report}");
}

#[test]
fn scoresql_cte_is_not_a_nested_subquery() {
    let wrk = setup("scoresql_cte_is_not_a_nested_subquery");
    let report = score_json(
        &wrk,
        &[
            "data.csv",
            "WITH a AS (SELECT id, age FROM data) SELECT id FROM a WHERE age > 30 LIMIT 5",
        ],
    );
    let (_, detail) = category(&report, "Query patterns");
    assert!(!detail.contains("subquery"), "{detail}");
}

#[test]
fn scoresql_subquery_inside_cte_is_still_nested() {
    let wrk = setup("scoresql_subquery_inside_cte_is_still_nested");
    let report = score_json(
        &wrk,
        &[
            "data.csv",
            "WITH a AS (SELECT id FROM data WHERE id IN (SELECT id FROM data WHERE age > 30)) \
             SELECT id FROM a LIMIT 5",
        ],
    );
    let (_, detail) = category(&report, "Query patterns");
    assert!(detail.contains("nested subquery"), "{detail}");
}

#[test]
fn scoresql_string_column_vs_string_literal_is_not_penalized() {
    let wrk = setup("scoresql_string_column_vs_string_literal_is_not_penalized");
    let report = score_json(
        &wrk,
        &[
            "data.csv",
            "SELECT id FROM data WHERE status = 'active' LIMIT 5",
        ],
    );
    assert_eq!(category(&report, "Type optimization").0, 20, "{report}");
}

#[test]
fn scoresql_string_column_vs_number_is_penalized() {
    let wrk = setup("scoresql_string_column_vs_number_is_penalized");
    let report = score_json(
        &wrk,
        &["data.csv", "SELECT id FROM data WHERE status = 1 LIMIT 5"],
    );
    let (score, detail) = category(&report, "Type optimization");
    assert!(score < 20, "{report}");
    assert!(
        detail.contains("data.status compared with a number"),
        "{detail}"
    );
}

#[test]
fn scoresql_finds_index_of_non_csv_extension() {
    let wrk = Workdir::new("scoresql_finds_index_of_non_csv_extension");
    wrk.create_from_string("data.tsv", "id\tname\n1\tAlice\n2\tBob\n3\tCarol\n");
    let mut index = wrk.command("index");
    index.arg("data.tsv");
    wrk.assert_success(&mut index);
    assert!(wrk.path("data.tsv.idx").exists());

    let report = score_json(&wrk, &["data.tsv", "SELECT id FROM data LIMIT 2"]);
    assert_eq!(
        report["cache_status"]["index_missing"],
        serde_json::json!([]),
        "{report}"
    );
    assert_eq!(
        report["cache_status"]["index_available"],
        serde_json::json!(["data"]),
        "{report}"
    );
}

#[test]
fn scoresql_duckdb_qualified_column_references() {
    if std::process::Command::new("duckdb")
        .arg("--version")
        .output()
        .is_err()
    {
        eprintln!("Skipping: duckdb not found in PATH");
        return;
    }
    let wrk = setup_join("scoresql_duckdb_qualified_column_references");
    let mut cmd = wrk.command("scoresql");
    cmd.env_remove("QSV_DUCKDB_PATH").args([
        "--duckdb",
        "--json",
        "employees.csv",
        "departments.csv",
        "SELECT employees.name, _t_2.dept_name, 'employees' AS label FROM employees JOIN _t_2 ON \
         employees.dept_id = _t_2.dept_id LIMIT 5",
    ]);
    let got: String = wrk.stdout(&mut cmd);
    let json: serde_json::Value =
        serde_json::from_str(&got).unwrap_or_else(|e| panic!("{e}: {got}"));
    let plan = json["plan"].as_str().unwrap();
    assert!(plan.contains("READ_CSV"), "{plan}");
}

#[test]
fn scoresql_join_inside_subquery_ends_at_its_closing_paren() {
    let wrk = setup_join("scoresql_join_inside_subquery_ends_at_its_closing_paren");
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "status"],
            svec!["1", "active"],
            svec!["2", "inactive"],
            svec!["3", "active"],
        ],
    );
    let report = score_json(
        &wrk,
        &[
            "data.csv",
            "employees.csv",
            "departments.csv",
            "SELECT id FROM data WHERE id IN (SELECT e.id FROM employees e JOIN departments d ON \
             e.dept_id = d.dept_id) AND status = 'active' LIMIT 5",
        ],
    );
    let (_, detail) = category(&report, "Join cardinality");
    assert!(detail.contains("dept_id"), "{detail}");
    assert!(!detail.contains("status"), "{detail}");
}

#[test]
fn scoresql_duckdb_bare_non_identifier_table_name() {
    // describegpt scores its SQL with the bare file stem substituted in (`FROM nyc-311`)
    if std::process::Command::new("duckdb")
        .arg("--version")
        .output()
        .is_err()
    {
        eprintln!("Skipping: duckdb not found in PATH");
        return;
    }
    let wrk = Workdir::new("scoresql_duckdb_bare_non_identifier_table_name");
    wrk.create(
        "nyc-311.csv",
        vec![
            svec!["id", "borough"],
            svec!["1", "BRONX"],
            svec!["2", "QUEENS"],
        ],
    );
    let mut cmd = wrk.command("scoresql");
    cmd.env_remove("QSV_DUCKDB_PATH").args([
        "--duckdb",
        "--json",
        "nyc-311.csv",
        "SELECT nyc-311.id, 'nyc-311' AS src FROM nyc-311 WHERE nyc-311.borough = 'BRONX' LIMIT 5",
    ]);
    let got: String = wrk.stdout(&mut cmd);
    let json: serde_json::Value =
        serde_json::from_str(&got).unwrap_or_else(|e| panic!("{e}: {got}"));
    assert!(json["plan"].as_str().unwrap().contains("READ_CSV"), "{got}");
}

#[test]
fn scoresql_quoted_on_identifier_is_not_a_join_clause() {
    let wrk = Workdir::new("scoresql_quoted_on_identifier_is_not_a_join_clause");
    wrk.create(
        "a.csv",
        vec![svec!["id", "on"], svec!["1", "x"], svec!["2", "y"]],
    );
    wrk.create("b.csv", vec![svec!["k"], svec!["p"], svec!["q"]]);
    let report = score_json(
        &wrk,
        &[
            "a.csv",
            "b.csv",
            r#"SELECT a."on", a.id FROM a CROSS JOIN b LIMIT 5"#,
        ],
    );
    assert_eq!(category(&report, "Join cardinality").0, 0, "{report}");
}

#[test]
fn scoresql_join_inside_subquery_ends_at_unspaced_paren() {
    let wrk = setup_join("scoresql_join_inside_subquery_ends_at_unspaced_paren");
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "status"],
            svec!["1", "active"],
            svec!["2", "inactive"],
            svec!["3", "active"],
        ],
    );
    let report = score_json(
        &wrk,
        &[
            "data.csv",
            "employees.csv",
            "departments.csv",
            "SELECT id FROM data WHERE id IN (SELECT e.id FROM employees e JOIN departments d ON \
             e.dept_id = d.dept_id)AND(status='active') LIMIT 5",
        ],
    );
    let (_, detail) = category(&report, "Join cardinality");
    assert!(detail.contains("dept_id"), "{detail}");
    assert!(!detail.contains("status"), "{detail}");
}

#[test]
fn scoresql_double_quote_in_comment_does_not_hide_join() {
    let wrk = setup_join("scoresql_double_quote_in_comment_does_not_hide_join");
    let report = score_json(
        &wrk,
        &[
            "employees.csv",
            "departments.csv",
            r#"SELECT e.name /* 6" key */ FROM employees e JOIN departments d ON e.dept_id = d.dept_id LIMIT 5"#,
        ],
    );
    let (_, detail) = category(&report, "Join cardinality");
    assert!(!detail.contains("cartesian"), "{detail}");
}

#[test]
fn scoresql_duckdb_numeric_stem_leaves_matching_literal() {
    if std::process::Command::new("duckdb")
        .arg("--version")
        .output()
        .is_err()
    {
        eprintln!("Skipping: duckdb not found in PATH");
        return;
    }
    let wrk = Workdir::new("scoresql_duckdb_numeric_stem_leaves_matching_literal");
    wrk.create(
        "2024.csv",
        vec![svec!["id", "year"], svec!["1", "2023"], svec!["2", "2025"]],
    );
    let mut cmd = wrk.command("scoresql");
    cmd.env_remove("QSV_DUCKDB_PATH").args([
        "--duckdb",
        "--json",
        "2024.csv",
        "SELECT 2024.id FROM 2024 WHERE year > 2024 AND id < 2024.5 LIMIT 5",
    ]);
    let got: String = wrk.stdout(&mut cmd);
    let json: serde_json::Value =
        serde_json::from_str(&got).unwrap_or_else(|e| panic!("{e}: {got}"));
    assert!(json["plan"].as_str().unwrap().contains("READ_CSV"), "{got}");
}

#[test]
fn scoresql_index_suggestion_says_what_the_index_is_for() {
    let wrk = setup("scoresql_index_suggestion_says_what_the_index_is_for");
    let report = score_json(&wrk, &["data.csv", "SELECT id FROM data LIMIT 2"]);
    let suggestions = report["suggestions"].as_array().unwrap();
    let index_tip = suggestions
        .iter()
        .filter_map(|s| s.as_str())
        .find(|s| s.contains("qsv index"))
        .unwrap_or_else(|| panic!("no index suggestion in {report}"));
    assert!(
        index_tip.contains("stats and frequency caches")
            && index_tip.contains("the query itself doesn't use the index"),
        "{index_tip}"
    );
}

#[test]
fn scoresql_no_index_suggestion_for_stdin() {
    use std::{io::Write, process};

    let wrk = Workdir::new("scoresql_no_index_suggestion_for_stdin");
    let mut cmd = wrk.command("scoresql");
    cmd.args(["-", "SELECT a FROM stdin LIMIT 2", "--json", "--quiet"])
        .stdin(process::Stdio::piped())
        .stdout(process::Stdio::piped())
        .stderr(process::Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"a,b\n1,2\n3,4\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let suggestions = report["suggestions"].as_array().unwrap();
    assert!(
        !suggestions
            .iter()
            .any(|s| s.as_str().unwrap_or_default().contains("qsv index")),
        "{report}"
    );
}

/// 10 rows, `status` 80% "active", so a WHERE on it earns the skew note.
fn setup_skewed(name: &str) -> Workdir {
    let mut rows = vec![svec!["nowhere", "status"]];
    for i in 0..10 {
        let status = if i < 8 { "active" } else { "inactive" };
        rows.push(vec![i.to_string(), status.to_string()]);
    }
    let wrk = Workdir::new(name);
    wrk.create("w.csv", rows);
    wrk
}

#[test]
fn scoresql_where_inside_identifier_is_not_the_clause() {
    let wrk = setup_skewed("scoresql_where_inside_identifier_is_not_the_clause");
    let report = score_json(
        &wrk,
        &[
            "w.csv",
            "SELECT nowhere FROM w WHERE status IS NOT NULL LIMIT 5",
        ],
    );
    let (_, detail) = category(&report, "Filter selectivity");
    assert!(detail.contains("w.status is highly skewed"), "{detail}");
}

#[test]
fn scoresql_notes_when_only_the_first_filter_value_is_scored() {
    let wrk = setup_skewed("scoresql_notes_when_only_the_first_filter_value_is_scored");
    let report = score_json(
        &wrk,
        &[
            "w.csv",
            "SELECT nowhere FROM w WHERE status = 'inactive' OR status = 'active' LIMIT 5",
        ],
    );
    let (_, detail) = category(&report, "Filter selectivity");
    assert!(
        detail.contains("w.status has 2 filter values — selectivity estimated from the first"),
        "{detail}"
    );
}

#[test]
fn scoresql_single_filter_value_has_no_first_value_note() {
    let wrk = setup_skewed("scoresql_single_filter_value_has_no_first_value_note");
    let report = score_json(
        &wrk,
        &[
            "w.csv",
            "SELECT nowhere FROM w WHERE status = 'inactive' LIMIT 5",
        ],
    );
    let (_, detail) = category(&report, "Filter selectivity");
    assert!(!detail.contains("filter values"), "{detail}");
}

#[test]
fn scoresql_duckdb_bare_non_identifier_wildcard_qualifier() {
    if std::process::Command::new("duckdb")
        .arg("--version")
        .output()
        .is_err()
    {
        eprintln!("Skipping: duckdb not found in PATH");
        return;
    }
    let wrk = Workdir::new("scoresql_duckdb_bare_non_identifier_wildcard_qualifier");
    wrk.create(
        "nyc-311.csv",
        vec![
            svec!["id", "borough"],
            svec!["1", "BRONX"],
            svec!["2", "QUEENS"],
        ],
    );
    let mut cmd = wrk.command("scoresql");
    cmd.env_remove("QSV_DUCKDB_PATH").args([
        "--duckdb",
        "--json",
        "nyc-311.csv",
        "SELECT nyc-311.* FROM nyc-311 LIMIT 5",
    ]);
    let got: String = wrk.stdout(&mut cmd);
    let json: serde_json::Value =
        serde_json::from_str(&got).unwrap_or_else(|e| panic!("{e}: {got}"));
    assert!(json["plan"].as_str().unwrap().contains("READ_CSV"), "{got}");
}

// scoresql reads the input with the default quoting, so a stats cache computed under another
// is regenerated rather than used (#5105): read with `'`, the `"10"` cells keep their quotes
#[test]
fn scoresql_regenerates_a_stats_cache_parsed_otherwise() {
    let wrk = Workdir::new("scoresql_regenerates_a_stats_cache_parsed_otherwise");
    wrk.create_from_string("data.csv", "id,n\n1,\"10\"\n2,\"20\"\n");
    let mut stats = wrk.command("stats");
    stats.args(["--quote", "'", "--stats-jsonl", "data.csv"]);
    wrk.assert_success(&mut stats);

    let mut cmd = wrk.command("scoresql");
    cmd.args(["--json", "data.csv", "SELECT * FROM data WHERE n = 10"]);
    let got = wrk.output(&mut cmd);
    let parsed: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&got.stdout)).unwrap();
    assert_eq!(
        parsed["cache_status"]["stats_available"],
        serde_json::json!(["data"]),
        "{parsed}"
    );
}

// A later stats run without --stats-jsonl rewrites the sidecar but leaves the `'`-quoted JSONL,
// which that sidecar no longer describes
#[test]
fn scoresql_regenerates_a_jsonl_older_than_its_sidecar() {
    let wrk = Workdir::new("scoresql_regenerates_a_jsonl_older_than_its_sidecar");
    wrk.create_from_string("data.csv", "id,n\n1,\"10\"\n2,\"20\"\n");
    let mut stats = wrk.command("stats");
    stats.args(["--quote", "'", "--stats-jsonl", "data.csv"]);
    wrk.assert_success(&mut stats);
    let mut restats = wrk.command("stats");
    restats.args(["--cache-threshold", "1", "data.csv"]);
    wrk.assert_success(&mut restats);

    let mut cmd = wrk.command("scoresql");
    cmd.args(["--json", "data.csv", "SELECT * FROM data WHERE n = 10"]);
    let got = wrk.output(&mut cmd);
    let parsed: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&got.stdout)).unwrap();
    assert_eq!(
        parsed["cache_status"]["stats_available"],
        serde_json::json!(["data"]),
        "{parsed}"
    );
}

// #5214: `stats` exits 0 without a cache in a read-only directory, so a stale stats JSONL it
// could not replace must not be scored against silently.
#[cfg(unix)]
#[test]
fn scoresql_stale_stats_cache_in_read_only_directory_warns() {
    use std::os::unix::fs::PermissionsExt;

    let wrk = Workdir::new("scoresql_stale_stats_cache_in_read_only_directory_warns");
    wrk.create_subdir("ro").unwrap();
    wrk.create("ro/data.csv", vec![svec!["v"], svec!["1"], svec!["2"]]);
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.args(["--everything", "--stats-jsonl", "ro/data.csv"]);
    wrk.assert_success(&mut stats_cmd);

    // the input changes after its stats were cached; mtimes can be as coarse as a second
    std::thread::sleep(std::time::Duration::from_millis(1100));
    wrk.create("ro/data.csv", vec![svec!["v"], svec!["100"], svec!["200"]]);
    let ro_dir = wrk.path("ro");
    std::fs::set_permissions(&ro_dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    // root ignores directory permissions, so the directory is not read-only for it
    let probe = ro_dir.join("probe");
    let is_read_only = std::fs::File::create(&probe).is_err();
    let _ = std::fs::remove_file(&probe);

    let mut cmd = wrk.command("scoresql");
    cmd.args(["ro/data.csv", "select v from data"]);
    let output = wrk.output(&mut cmd);

    // restore before asserting, so a failure still leaves a removable workdir
    std::fs::set_permissions(&ro_dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    if !is_read_only {
        return;
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("could not be regenerated - scoring may be inaccurate"),
        "stderr: {stderr}"
    );
}

// The stats cache is regenerated beside the symlink's target, so metadata left beside the symlink
// by an earlier `stats` run with other parsing options must not get it reported as stale.
#[cfg(unix)]
#[test]
fn scoresql_symlinked_input_uses_its_regenerated_stats_cache() {
    let wrk = Workdir::new("scoresql_symlinked_input_uses_its_regenerated_stats_cache");
    wrk.create_subdir("real").unwrap();
    wrk.create("real/data.csv", vec![svec!["v"], svec!["1"], svec!["2"]]);
    std::os::unix::fs::symlink(wrk.path("real/data.csv"), wrk.path("link.csv")).unwrap();

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.args(["--no-headers", "--stats-jsonl", "link.csv"]);
    wrk.assert_success(&mut stats_cmd);
    assert!(wrk.path("link.stats.csv.json").exists());

    let mut cmd = wrk.command("scoresql");
    cmd.args(["link.csv", "select v from link"]);
    let output = wrk.output(&mut cmd);
    assert!(output.status.success());

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Generating stats cache"),
        "stderr: {stderr}"
    );
    assert!(
        !stderr.contains("could not be regenerated"),
        "stderr: {stderr}"
    );
}

// describegpt scores queries with the quoted file stem as the table name, as a stem that isn't a
// plain identifier doesn't parse bare.
#[test]
fn scoresql_accepts_quoted_file_stems() {
    let wrk = Workdir::new("scoresql_accepts_quoted_file_stems");
    for stem in [
        "boston311-100",
        "2024",
        "order",
        "my data",
        "a.b",
        "data(1)",
    ] {
        let file = format!("{stem}.csv");
        wrk.create(&file, vec![svec!["v"], svec!["1"], svec!["2"]]);

        let mut cmd = wrk.command("scoresql");
        cmd.arg(&file)
            .arg(format!("SELECT \"{stem}\".v FROM \"{stem}\"\nWHERE v > 1"));
        wrk.assert_success(&mut cmd);
    }
}
