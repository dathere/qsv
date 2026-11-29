use newline_converter::dos2unix;
use serde_json::json;

use crate::workdir::Workdir;

#[test]
fn luau_map() {
    let wrk = Workdir::new("luau");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "number"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );
    let mut cmd = wrk.command("luau");
    cmd.arg("map").arg("inc").arg("number + 1").arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["letter", "number", "inc"],
        svec!["a", "13", "14"],
        svec!["b", "24", "25"],
        svec!["c", "72", "73"],
        svec!["d", "7", "8"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_multiple_columns() {
    let wrk = Workdir::new("luau");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "number"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("newcol1,newcol2,newcol3")
        .arg("{number + 1, number + 2, number + 3}")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["letter", "number", "newcol1", "newcol2", "newcol3"],
        svec!["a", "13", "14", "15", "16"],
        svec!["b", "24", "25", "26", "27"],
        svec!["c", "72", "73", "74", "75"],
        svec!["d", "7", "8", "9", "10"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_idx() {
    let wrk = Workdir::new("luau");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "number"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("inc")
        .arg("number * _IDX")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["letter", "number", "inc"],
        svec!["a", "13", "13"],
        svec!["b", "24", "48"],
        svec!["c", "72", "216"],
        svec!["d", "7", "28"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_global_changed_by_begin_function() {
    let wrk = Workdir::new("luau_map_global_changed_by_begin_function");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "number"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );
    // the MAIN script only reads count; inc() changes it during the same row
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("count")
        .arg("--begin")
        .arg("count = 0; function inc() count = count + 1 end")
        .arg("inc(); return count")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["letter", "number", "count"],
        svec!["a", "13", "1"],
        svec!["b", "24", "2"],
        svec!["c", "72", "3"],
        svec!["d", "7", "4"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_column_global_set_in_begin() {
    let wrk = Workdir::new("luau_map_column_global_set_in_begin");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "number"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
        ],
    );
    // each row's value must replace the one BEGIN gave the column's global
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("copy")
        .arg("--begin")
        .arg(r#"letter = "x""#)
        .arg("return letter")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["letter", "number", "copy"],
        svec!["a", "13", "a"],
        svec!["b", "24", "b"],
        svec!["c", "72", "c"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_setfenv_does_not_leak_into_later_rows() {
    let wrk = Workdir::new("luau_map_setfenv_does_not_leak_into_later_rows");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "number"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
        ],
    );
    // the environment set by setfenv() must not carry over to the next row
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("copy")
        .arg(r#"local l = letter; setfenv(1, {letter = "stale", setfenv = setfenv}); return l"#)
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["letter", "number", "copy"],
        svec!["a", "13", "a"],
        svec!["b", "24", "b"],
        svec!["c", "72", "c"],
    ];
    assert_eq!(got, expected);
}

// runs `luau map <args>` over `rows` and returns the CSV output and the END output (stderr)
fn luau_lazy_binding_run(
    name: &str,
    rows: Vec<Vec<String>>,
    args: &[&str],
) -> (Vec<Vec<String>>, String) {
    let wrk = Workdir::new(name);
    wrk.create("data.csv", rows);
    let mut cmd = wrk.command("luau");
    // exercise lazy binding even if the environment or a .env profile forces eager binding
    cmd.env_remove("QSV_LUAU_EAGER_BINDING")
        .env("QSV_DOTENV_PATH", "<NONE>")
        .arg("map")
        .args(args)
        .arg("data.csv");
    wrk.read_stdout_and_stderr_on_success(&mut cmd)
}

fn luau_lazy_binding_rows() -> Vec<Vec<String>> {
    vec![
        svec!["letter", "number"],
        svec!["a", "13"],
        svec!["b", "24"],
    ]
}

#[test]
fn luau_map_pairs_col_sees_every_column() {
    let (got, _) = luau_lazy_binding_run(
        "luau_map_pairs_col_sees_every_column",
        luau_lazy_binding_rows(),
        &[
            "n",
            "local n = 0; for _ in pairs(col) do n = n + 1 end; return n",
        ],
    );
    let expected = vec![
        svec!["letter", "number", "n"],
        svec!["a", "13", "2"],
        svec!["b", "24", "2"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_rawget_col_sees_unread_column() {
    let (got, _) = luau_lazy_binding_run(
        "luau_map_rawget_col_sees_unread_column",
        luau_lazy_binding_rows(),
        &["r", "return tostring(rawget(col, 'letter'))"],
    );
    let expected = vec![
        svec!["letter", "number", "r"],
        svec!["a", "13", "a"],
        svec!["b", "24", "b"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_pairs_getfenv_sees_column_globals() {
    let (got, _) = luau_lazy_binding_run(
        "luau_map_pairs_getfenv_sees_column_globals",
        luau_lazy_binding_rows(),
        &[
            "seen",
            "local seen = 'no'; for k in pairs(getfenv()) do if k == 'letter' then seen = 'yes' \
             end end; return seen",
        ],
    );
    let expected = vec![
        svec!["letter", "number", "seen"],
        svec!["a", "13", "yes"],
        svec!["b", "24", "yes"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_end_sees_last_row() {
    let (got, end) = luau_lazy_binding_run(
        "luau_map_end_sees_last_row",
        luau_lazy_binding_rows(),
        &["x", "--end", "return letter .. col.number", "return 1"],
    );
    let expected = vec![
        svec!["letter", "number", "x"],
        svec!["a", "13", "1"],
        svec!["b", "24", "1"],
    ];
    assert_eq!(got, expected);
    assert_eq!(end, "b24\n");
}

#[test]
fn luau_map_end_after_no_rows_sees_nil_columns() {
    let (got, end) = luau_lazy_binding_run(
        "luau_map_end_after_no_rows_sees_nil_columns",
        vec![svec!["letter", "number"]],
        &["x", "--end", "return type(letter) .. type(col)", "return 1"],
    );
    assert_eq!(got, vec![svec!["letter", "number", "x"]]);
    assert_eq!(end, "nilnil\n");
}

#[test]
fn luau_map_column_global_write_resets_next_row() {
    // the write happens before any read of number, and only on the first row
    let (got, _) = luau_lazy_binding_run(
        "luau_map_column_global_write_resets_next_row",
        luau_lazy_binding_rows(),
        &["n", "if letter == 'a' then number = 'w' end; return number"],
    );
    let expected = vec![
        svec!["letter", "number", "n"],
        svec!["a", "13", "w"],
        svec!["b", "24", "24"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_col_write_resets_next_row() {
    let (got, _) = luau_lazy_binding_run(
        "luau_map_col_write_resets_next_row",
        luau_lazy_binding_rows(),
        &[
            "n",
            "if col.letter == 'a' then col.number = 'w' end; return col.number",
        ],
    );
    let expected = vec![
        svec!["letter", "number", "n"],
        svec!["a", "13", "w"],
        svec!["b", "24", "24"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_column_named_like_a_builtin() {
    let (got, _) = luau_lazy_binding_run(
        "luau_map_column_named_like_a_builtin",
        vec![svec!["type", "number"], svec!["a", "13"], svec!["b", "24"]],
        &["t", "return type .. number"],
    );
    let expected = vec![
        svec!["type", "number", "t"],
        svec!["a", "13", "a13"],
        svec!["b", "24", "b24"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_deleted_builtin_named_column_shows_builtin() {
    // deleting the `type` column global uncovers the type() builtin for the rest of the row
    let (got, _) = luau_lazy_binding_run(
        "luau_map_deleted_builtin_named_column_shows_builtin",
        vec![svec!["type", "number"], svec!["a", "13"], svec!["b", "24"]],
        &[
            "t",
            "local v = type; type = nil; return v .. ':' .. type(1)",
        ],
    );
    let expected = vec![
        svec!["type", "number", "t"],
        svec!["a", "13", "a:number"],
        svec!["b", "24", "b:number"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_column_named_col() {
    let (got, _) = luau_lazy_binding_run(
        "luau_map_column_named_col",
        vec![svec!["col", "number"], svec!["a", "13"], svec!["b", "24"]],
        &["c", "return col .. number"],
    );
    let expected = vec![
        svec!["col", "number", "c"],
        svec!["a", "13", "a13"],
        svec!["b", "24", "b24"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_repeated_column_reads() {
    let (got, _) = luau_lazy_binding_run(
        "luau_map_repeated_column_reads",
        luau_lazy_binding_rows(),
        &[
            "r",
            "local s = ''; for i = 1, 3 do s = s .. letter .. col.number end; return s",
        ],
    );
    let expected = vec![
        svec!["letter", "number", "r"],
        svec!["a", "13", "a13a13a13"],
        svec!["b", "24", "b24b24b24"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_deleted_column_stays_deleted() {
    let (got, _) = luau_lazy_binding_run(
        "luau_map_deleted_column_stays_deleted",
        luau_lazy_binding_rows(),
        &[
            "r",
            "local l = letter; letter = nil; col.number = nil; return tostring(letter) .. \
             tostring(col.number)",
        ],
    );
    let expected = vec![
        svec!["letter", "number", "r"],
        svec!["a", "13", "nilnil"],
        svec!["b", "24", "nilnil"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_column_set_to_nil_by_expression_stays_nil() {
    // nil that no text scan could spot: parenthesized, and from a lookup miss
    let (got, _) = luau_lazy_binding_run(
        "luau_map_column_set_to_nil_by_expression_stays_nil",
        luau_lazy_binding_rows(),
        &[
            "r",
            "local t = {}; col.letter = (nil); number = t[number]; return tostring(col.letter) .. \
             tostring(number)",
        ],
    );
    let expected = vec![
        svec!["letter", "number", "r"],
        svec!["a", "13", "nilnil"],
        svec!["b", "24", "nilnil"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_deleted_column_returns_next_row() {
    let (got, _) = luau_lazy_binding_run(
        "luau_map_deleted_column_returns_next_row",
        luau_lazy_binding_rows(),
        &[
            "r",
            "if _IDX == 1 then letter = (nil); col.number = (nil) end; return tostring(letter) .. \
             tostring(col.number)",
        ],
    );
    let expected = vec![
        svec!["letter", "number", "r"],
        svec!["a", "13", "nilnil"],
        svec!["b", "24", "b24"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_column_named_like_qsv_state() {
    // qsv_accumulate keeps its state in the _qsv_accumulate_<name> global
    let (got, _) = luau_lazy_binding_run(
        "luau_map_column_named_like_qsv_state",
        vec![
            svec!["_qsv_accumulate_total", "n"],
            svec!["a", "1"],
            svec!["b", "2"],
        ],
        &[
            "r",
            r#"if _IDX == 1 then qsv_accumulate(n, function(acc, x) return acc + x end, 0, "total") end; return tostring(_qsv_accumulate_total)"#,
        ],
    );
    let expected = vec![
        svec!["_qsv_accumulate_total", "n", "r"],
        svec!["a", "1", "1"],
        svec!["b", "2", "b"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_eager_binding_envvar_forces_eager() {
    let wrk = Workdir::new("luau_eager_binding_envvar_forces_eager");
    wrk.create("data.csv", luau_lazy_binding_rows());
    let binding_logged = |eager: Option<&str>| -> String {
        let log_dir = wrk.path(if eager.is_some() {
            "logs_eager"
        } else {
            "logs_default"
        });
        std::fs::create_dir_all(&log_dir).unwrap();
        let mut cmd = wrk.command("luau");
        // a QSV_DOTENV_PATH profile could otherwise set QSV_LUAU_EAGER_BINDING
        cmd.env("QSV_LOG_LEVEL", "info")
            .env("QSV_LOG_DIR", &log_dir)
            .env("QSV_DOTENV_PATH", "<NONE>")
            .arg("map")
            .arg("r")
            .arg("return letter .. col.number")
            .arg("data.csv");
        if let Some(value) = eager {
            cmd.env("QSV_LUAU_EAGER_BINDING", value);
        } else {
            cmd.env_remove("QSV_LUAU_EAGER_BINDING");
        }
        wrk.assert_success(&mut cmd);
        // the log is named after the binary under test (qsv, qsvlite, qsvdp, ...)
        let log_name = format!(
            "{}_rCURRENT.log",
            wrk.qsv_bin().file_stem().unwrap().to_string_lossy()
        );
        let log = std::fs::read_to_string(log_dir.join(log_name)).unwrap();
        log.lines()
            .find_map(|line| {
                line.split_once("Column binding: ")
                    .map(|(_, b)| b.to_string())
            })
            .unwrap()
    };
    assert_eq!(
        binding_logged(None),
        "col is lazy, column globals are lazy."
    );
    assert_eq!(
        binding_logged(Some("true")),
        "col is eager, column globals are eager."
    );
}

#[test]
fn luau_map_helper_write_to_column_global_resets_next_row() {
    let wrk = Workdir::new("luau_map_helper_write_to_column_global_resets_next_row");
    wrk.create("data.csv", luau_lazy_binding_rows());
    wrk.create_from_string("x.json", r#"{"k": 1}"#);
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("r")
        .arg(r#"if _IDX == 1 then qsv_loadjson("letter", "x.json") end; return type(letter)"#)
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["letter", "number", "r"],
        svec!["a", "13", "table"],
        svec!["b", "24", "string"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_end_after_no_rows_sees_begin_globals_and_builtins() {
    // `type` is both a column and a builtin; with no rows, END still sees the builtin
    let (got, end) = luau_lazy_binding_run(
        "luau_map_end_after_no_rows_sees_begin_globals_and_builtins",
        vec![svec!["letter", "type"]],
        &[
            "r",
            "--begin",
            "letter = 'x'",
            "--end",
            "return letter .. type(1)",
            "return 1",
        ],
    );
    assert_eq!(got, vec![svec!["letter", "type", "r"]]);
    assert_eq!(end, "xnumber\n");
}

#[test]
fn luau_map_non_utf8_col_key_misses() {
    let (got, _) = luau_lazy_binding_run(
        "luau_map_non_utf8_col_key_misses",
        luau_lazy_binding_rows(),
        &["r", "return tostring(col[string.char(255)])"],
    );
    let expected = vec![
        svec!["letter", "number", "r"],
        svec!["a", "13", "nil"],
        svec!["b", "24", "nil"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_user_date_module_sees_column_globals() {
    // an existing date.lua is the user's own module, not the bundled LuaDate library
    let wrk = Workdir::new("luau_map_user_date_module_sees_column_globals");
    wrk.create("data.csv", luau_lazy_binding_rows());
    wrk.create_from_string(
        "date.lua",
        r#"return { get = function() return rawget(getfenv(2), "letter") end }"#,
    );
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("r")
        .arg(r#"local d = require "./date"; return tostring(d.get())"#)
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["letter", "number", "r"],
        svec!["a", "13", "a"],
        svec!["b", "24", "b"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_random_access_global_changed_by_begin_function() {
    let wrk = Workdir::new("luau_map_random_access_global_changed_by_begin_function");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "number"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
        ],
    );
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("count")
        .arg("--begin")
        .arg("qsv_autoindex(); count = 0; function inc() count = count + 1 end; _INDEX = _LASTROW")
        .arg("inc(); _INDEX = _INDEX - 1; return count")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["letter", "number", "count"],
        svec!["c", "72", "1"],
        svec!["b", "24", "2"],
        svec!["a", "13", "3"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_aggregation() {
    let wrk = Workdir::new("luau");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "Amount"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("Total")
        .arg("tot = (tot or 0) + Amount; return tot")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["letter", "Amount", "Total"],
        svec!["a", "13", "13"],
        svec!["b", "24", "37"],
        svec!["c", "72", "109"],
        svec!["d", "7", "116"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_aggregation_with_begin() {
    let wrk = Workdir::new("luau");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "Amount"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("Total")
        .arg("--begin")
        .arg("tot = 0")
        .arg("tot = tot + Amount; return tot")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["letter", "Amount", "Total"],
        svec!["a", "13", "13"],
        svec!["b", "24", "37"],
        svec!["c", "72", "109"],
        svec!["d", "7", "116"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_aggregation_with_begin_end() {
    let wrk = Workdir::new("luau");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "Amount"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("Total")
        .arg("--begin")
        .arg("tot = 0; gtotal = 0; amt_array = {}")
        .arg("amt_array[_IDX] = Amount; tot = tot + Amount; gtotal = gtotal + tot; return tot")
        .arg("--end")
        .arg(r#"return ("Min/Max: " .. math.min(unpack(amt_array)) .. "/" .. math.max(unpack(amt_array)) .. " Grand total of " .. _ROWCOUNT .. " rows: " .. gtotal)"#)
        .arg("data.csv");

    let (got, end): (Vec<Vec<String>>, String) = wrk.read_stdout_and_stderr_on_success(&mut cmd);
    let expected = vec![
        svec!["letter", "Amount", "Total"],
        svec!["a", "13", "13"],
        svec!["b", "24", "37"],
        svec!["c", "72", "109"],
        svec!["d", "7", "116"],
    ];
    assert_eq!(got, expected);

    let expected_end = "Min/Max: 7/72 Grand total of 4 rows: 275\n".to_string();
    assert_eq!(end, expected_end);
}

#[test]
fn luau_aggregation_with_embedded_begin_end() {
    let wrk = Workdir::new("luau_embedded_begin_end");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "Amount"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("Total")
        .arg(
            "BEGIN {tot = 0; gtotal = 0; amt_array = {}}! amt_array[_IDX] = Amount; tot = tot + \
             Amount; gtotal = gtotal + tot; return tot\nEND {return (\"Min/Max: \" .. \
             math.min(unpack(amt_array)) .. \"/\" .. math.max(unpack(amt_array)) .. \" Grand \
             total of \" .. _ROWCOUNT .. \" rows: \" .. gtotal)}!",
        )
        .arg("data.csv");

    let (got, end): (Vec<Vec<String>>, String) = wrk.read_stdout_and_stderr_on_success(&mut cmd);
    let expected = vec![
        svec!["letter", "Amount", "Total"],
        svec!["a", "13", "13"],
        svec!["b", "24", "37"],
        svec!["c", "72", "109"],
        svec!["d", "7", "116"],
    ];
    assert_eq!(got, expected);

    let expected_end = "Min/Max: 7/72 Grand total of 4 rows: 275\n".to_string();
    assert_eq!(end, expected_end);
}

#[test]
fn luau_aggregation_with_embedded_begin_end_using_file() {
    let wrk = Workdir::new("luau_embedded_begin_end");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "Amount"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );

    wrk.create_from_string(
        "testbeginend.luau",
        r#"
BEGIN {
    -- this is the BEGIN block, which is executed once at the beginning
    -- where we typically initialize variables, setup functions
    -- and load additional Lua libraries as required
    running_total = 0;
    grand_total = 0;
    amount_array = {};
    adjusted_array = {};

    function margin(x: number, y: number ): number
        return x * y;
    end

    function sum(numbers_array: table): number
        local sum: number = 0;
        for _, v in ipairs(numbers_array) do
            sum = sum + v;
        end
        return sum;
    end
}!

-- this is the MAIN script loop, which is executed for each row
-- note how we use the _IDX special variable to get the row index
amount_array[_IDX] = Amount;
running_total = running_total + Amount;

adjusted_array[_IDX] = Amount + margin(Amount, 0.25);

-- running_total is the value we "map" to the "Running Total" column of each row
return running_total;

END {
    -- and this is the END block, which is executed once at the end
    grand_total = running_total;
    min_amount = math.min(unpack(amount_array));
    max_amount = math.max(unpack(amount_array));
    adjusted_total = sum(adjusted_array);

    -- note how we use the _ROWCOUNT special variable to get the number of rows
    -- the value returned from the END script is sent to stderr
    return (`Min/Max: {min_amount}/{max_amount} Grand total of {_ROWCOUNT} rows: {grand_total} adjusted: {adjusted_total}`);
}!        
"#,
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("Running Total")
        .arg("file:testbeginend.luau")
        .arg("data.csv");

    let (got, end): (Vec<Vec<String>>, String) = wrk.read_stdout_and_stderr_on_success(&mut cmd);
    let expected = vec![
        svec!["letter", "Amount", "Running Total"],
        svec!["a", "13", "13"],
        svec!["b", "24", "37"],
        svec!["c", "72", "109"],
        svec!["d", "7", "116"],
    ];
    assert_eq!(got, expected);

    let expected_end = "Min/Max: 7/72 Grand total of 4 rows: 116 adjusted: 145\n".to_string();
    assert_eq!(end, expected_end);
}

#[test]
fn luau_register_lookup_table() {
    let wrk = Workdir::new("luau_register_lookup_table");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "Amount"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );

    wrk.create(
        "us-states-lookup.csv",
        vec![
            svec![
                "Abbreviation",
                "Name",
                "Capital",
                "Population (2019)",
                "area (square miles)",
                "Sales Tax (2023)"
            ],
            svec!["NJ", "New Jersey", "Trenton", "8,882,190", "8,723", "7"],
            svec![
                "NM",
                "New Mexico",
                "Santa Fe",
                "2,096,829",
                "121,590",
                "5.13"
            ],
            svec!["NY", "New York", "Albany", "19,453,561", "54,555", "4"],
        ],
    );

    wrk.create_from_string(
        "testlookup.luau",
        r#"
BEGIN {
    -- this is the BEGIN block, which is executed once at the beginning
    -- where we typically initialize variables
    running_total = 0;
    grand_total = 0;
    amount_array = {};
    csv_indexed = qsv_autoindex();

    us_states_lookup_headers = qsv_register_lookup("us_states", "us-states-lookup.csv", 1000)
    if not us_states_lookup_headers then
        qsv_break("Failed to register us_states lookup table")
    end

    -- note how we use the qsv_log function to log to the qsv log file
    qsv_log("debug", " _INDEX:", _INDEX, " _ROWCOUNT:", _ROWCOUNT, " csv_indexed:", csv_indexed)
    qsv_log("debug", "us_states_lookup_headers:", us_states_lookup_headers)
    qsv_log("debug", "us_states lookup table:", us_states)
    qsv_log("debug", "NY Capital:", us_states["NY"]["Capital"], " can be also: ", us_states.NY.Capital)
    -- start from the end of the CSV file, set _INDEX to _LASTROW
    _INDEX = _LASTROW;
}!

----------------------------------------------------------------------------
-- this is the MAIN script, which is executed for the row specified by _INDEX
-- As we are doing random access, to exit this loop, we need to set 
-- _INDEX to less than zero or greater than _LASTROW

amount_with_nytax = Amount + Amount * (us_states.NY["Sales Tax (2023)"] / 100);
amount_array[_INDEX] = amount_with_nytax;
running_total = running_total + amount_with_nytax;

qsv_log("warn", "logging from Luau script! running_total:", running_total, " _INDEX:", _INDEX)

-- we modify _INDEX to do random access on the CSV file, in this case going backwards
-- the MAIN script ends when _INDEX is less than zero or greater than _LASTROW
_INDEX = _INDEX - 1;

-- running_total is the value we "map" to the "Running Total" column of each row
return running_total;

----------------------------------------------------------------------------
END {
    -- and this is the END block, which is executed once at the end
    -- note how we use the _ROWCOUNT special variable to get the number of rows
    min_amount = math.min(unpack(amount_array));
    max_amount = math.max(unpack(amount_array));
    grand_total = running_total;
    return `Min/Max: {min_amount}/{max_amount} Grand total of {_ROWCOUNT} rows: {grand_total}`;
}!
"#);

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("Running Total")
        .arg("file:testlookup.luau")
        .arg("data.csv");

    let (got, end): (Vec<Vec<String>>, String) = wrk.read_stdout_and_stderr_on_success(&mut cmd);
    let expected = vec![
        svec!["letter", "Amount", "Running Total"],
        svec!["d", "7", "7.28"],
        svec!["c", "72", "82.16"],
        svec!["b", "24", "107.12"],
        svec!["a", "13", "120.64"],
    ];
    assert_eq!(got, expected);

    let expected_end = "Min/Max: 7.28/74.88 Grand total of 4 rows: 120.64\n";
    assert!(end.ends_with(expected_end));
}

#[cfg(feature = "polars")]
#[test]
fn luau_register_lookup_table_local_zip() {
    // issue #1417: a lookup table may be a zip-compressed CSV. The zip is
    // transparently decompressed (first CSV/TSV/TAB/SSV entry) before parsing.
    let wrk = Workdir::new("luau_register_lookup_table_local_zip");
    wrk.create("data.csv", vec![svec!["a", "b"], svec!["1", "2"]]);
    // boston311-100.csv.zip contains a single entry: boston311-100.csv, whose
    // key column is case_enquiry_id. Row 101004143000 has ontime == OVERDUE.
    let lookup = wrk.load_test_file("boston311-100.csv.zip");

    wrk.create_from_string(
        "ziplookup.luau",
        &format!(
            r#"
BEGIN {{
    boston_headers = qsv_register_lookup("boston", "{}", 0)
    if not boston_headers then
        qsv_break("Failed to register boston lookup table from zip")
    end
}}!
return tostring(boston["101004143000"].ontime);
"#,
            lookup.replace('\\', "/")
        ),
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("looked_up")
        .arg("file:ziplookup.luau")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["a", "b", "looked_up"], svec!["1", "2", "OVERDUE"]];
    assert_eq!(got, expected);
}

// TODO: Ignore this test on Windows for now.
// Multiple attempts to fix this test on Windows
// have not been successful. The error is related to a file open
// issue, which is not easily reproducible.
#[cfg(not(target_os = "windows"))]
#[test]
fn luau_register_lookup_table_on_url() {
    let wrk = Workdir::new("luau_register_lookup_table_on_url");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "Amount"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );

    wrk.create_from_string(
        "testlookup.luau",
        r#"
BEGIN {
    -- this is the BEGIN block, which is executed once at the beginning
    -- where we typically initialize variables
    running_total = 0;
    grand_total = 0;
    amount_array = {};
    csv_indexed = qsv_autoindex();

    us_states_lookup_headers = qsv_register_lookup("us_states", 
      "https://raw.githubusercontent.com/dathere/qsv/master/resources/test/us-states-lookup.csv", 100)
    if not us_states_lookup_headers then
        qsv_break("Failed to register us_states lookup table")
    end

    -- note how we use the qsv_log function to log to the qsv log file
    qsv_log("debug", " _INDEX:", _INDEX, " _ROWCOUNT:", _ROWCOUNT, " csv_indexed:", csv_indexed)
    qsv_log("debug", "us_states_lookup_headers:", us_states_lookup_headers)
    qsv_log("debug", "us_states lookup table:", us_states)
    qsv_log("debug", "NY Capital:", us_states["NY"]["Capital"], " can be also: ", us_states.NY.Capital)
    -- start from the end of the CSV file, set _INDEX to _LASTROW
    _INDEX = _LASTROW;
}!

----------------------------------------------------------------------------
-- this is the MAIN script, which is executed for the row specified by _INDEX
-- As we are doing random access, to exit this loop, we need to set 
-- _INDEX to less than zero or greater than _LASTROW

amount_with_nytax = Amount + Amount * (us_states.NY["Sales Tax (2023)"] / 100);
amount_array[_INDEX] = amount_with_nytax;
running_total = running_total + amount_with_nytax;

qsv_log("warn", "logging from Luau script! running_total:", running_total, " _INDEX:", _INDEX)

-- we modify _INDEX to do random access on the CSV file, in this case going backwards
-- the MAIN script ends when _INDEX is less than zero or greater than _LASTROW
_INDEX = _INDEX - 1;

-- running_total is the value we "map" to the "Running Total" column of each row
return running_total;

----------------------------------------------------------------------------
END {
    -- and this is the END block, which is executed once at the end
    -- note how we use the _ROWCOUNT special variable to get the number of rows
    min_amount = math.min(unpack(amount_array));
    max_amount = math.max(unpack(amount_array));
    grand_total = running_total;
    return `Min/Max: {min_amount}/{max_amount} Grand total of {_ROWCOUNT} rows: {grand_total}`;
}!
"#);

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("Running Total")
        .arg("file:testlookup.luau")
        .arg("data.csv");

    // Add a delay or ensure the file is closed properly. Kept ahead of the single
    // run below: it guarded the registered lookup file's handle being released on
    // Windows, which is a concern before the command runs, not between runs.
    std::thread::sleep(std::time::Duration::from_millis(500));

    let (got, end): (Vec<Vec<String>>, String) = wrk.read_stdout_and_stderr_on_success(&mut cmd);
    let expected = vec![
        svec!["letter", "Amount", "Running Total"],
        svec!["d", "7", "7.28"],
        svec!["c", "72", "82.16"],
        svec!["b", "24", "107.12"],
        svec!["a", "13", "120.64"],
    ];
    assert_eq!(got, expected);

    let expected_end = "Min/Max: 7.28/74.88 Grand total of 4 rows: 120.64\n";
    assert!(end.ends_with(expected_end));
}

#[test]
fn luau_register_lookup_table_on_dathere_url() {
    let wrk = Workdir::new("luau_register_lookup_table_on_dathere_url");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "Amount"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );

    wrk.create_from_string(
        "testlookup.luau",
        r#"
BEGIN {
    -- this is the BEGIN block, which is executed once at the beginning
    -- where we typically initialize variables
    running_total = 0;
    grand_total = 0;
    amount_array = {};
    csv_indexed = qsv_autoindex();

    us_states_lookup_headers = qsv_register_lookup("us_states", 
      "dathere://us-states-example.csv", 100)
    if not us_states_lookup_headers then
        qsv_break("Failed to register us_states lookup table")
    end

    -- note how we use the qsv_log function to log to the qsv log file
    qsv_log("debug", " _INDEX:", _INDEX, " _ROWCOUNT:", _ROWCOUNT, " csv_indexed:", csv_indexed)
    qsv_log("debug", "us_states_lookup_headers:", us_states_lookup_headers)
    qsv_log("debug", "us_states lookup table:", us_states)
    qsv_log("debug", "NY Capital:", us_states["NY"]["Capital"], " can be also: ", us_states.NY.Capital)
    -- start from the end of the CSV file, set _INDEX to _LASTROW
    _INDEX = _LASTROW;
}!

----------------------------------------------------------------------------
-- this is the MAIN script, which is executed for the row specified by _INDEX
-- As we are doing random access, to exit this loop, we need to set 
-- _INDEX to less than zero or greater than _LASTROW

amount_with_nytax = Amount + Amount * (us_states.NY["Sales Tax (2023)"] / 100);
amount_array[_INDEX] = amount_with_nytax;
running_total = running_total + amount_with_nytax;

qsv_log("warn", "logging from Luau script! running_total:", running_total, " _INDEX:", _INDEX)

-- we modify _INDEX to do random access on the CSV file, in this case going backwards
-- the MAIN script ends when _INDEX is less than zero or greater than _LASTROW
_INDEX = _INDEX - 1;

-- running_total is the value we "map" to the "Running Total" column of each row
return running_total;

----------------------------------------------------------------------------
END {
    -- and this is the END block, which is executed once at the end
    -- note how we use the _ROWCOUNT special variable to get the number of rows
    min_amount = math.min(unpack(amount_array));
    max_amount = math.max(unpack(amount_array));
    grand_total = running_total;
    return `Min/Max: {min_amount}/{max_amount} Grand total of {_ROWCOUNT} rows: {grand_total}`;
}!
"#);

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("Running Total")
        .arg("file:testlookup.luau")
        .arg("data.csv");

    let (got, end): (Vec<Vec<String>>, String) = wrk.read_stdout_and_stderr_on_success(&mut cmd);
    let expected = vec![
        svec!["letter", "Amount", "Running Total"],
        svec!["d", "7", "7.28"],
        svec!["c", "72", "82.16"],
        svec!["b", "24", "107.12"],
        svec!["a", "13", "120.64"],
    ];
    assert_eq!(got, expected);

    let expected_end = "Min/Max: 7.28/74.88 Grand total of 4 rows: 120.64\n";
    assert!(end.ends_with(expected_end));
}

#[test]
#[ignore = "Temporarily skip this as Boston CityScore Summary is currently unavailable"]
fn luau_register_lookup_table_ckan() {
    let wrk = Workdir::new("luau_register_lookup_ckan");
    wrk.create(
        "data.csv",
        vec![
            svec!["metric_name", "target_score"],
            svec!["POTHOLE ON-TIME %", "0.6"],
            svec!["ON-TIME PERMIT REVIEWS", "0.6"],
            svec!["BFD RESPONSE TIME", "0.6"],
            svec!["BPS ATTENDANCE", "0.6"],
        ],
    );

    wrk.create_from_string(
        "testlookup.luau",
        r#"
BEGIN {

    cityscore_headers = qsv_register_lookup("cityscore", "ckan://CityScore Summary?", 1000)
    if not cityscore_headers then
        qsv_break("Failed to register cityscore_headers lookup table")
    end

    function spairs(t, order)
        -- collect the keys
        local keys = {}
        for k in pairs(t) do keys[#keys+1] = k end
    
        -- if order function given, sort by it by passing the table and keys a, b,
        -- otherwise just sort the keys 
        if order then
            table.sort(keys, function(a,b) return order(t, a, b) end)
        else
            table.sort(keys)
        end
    
        -- return the iterator function
        local i = 0
        return function()
            i = i + 1
            if keys[i] then
                return keys[i], t[keys[i]]
            end
        end
    end

}!

-- this is the MAIN script

prev_month_score = cityscore[`{metric_name}`].previous_month_score

return prev_month_score;

END {
    sorted_headers = ""
    for k, v in spairs(cityscore_headers, function(t,a,b) return t[b] > t[a] end) do
        sorted_headers = sorted_headers .. v .. ","
    end
    return `{sorted_headers}`
}!
"#,
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("previous_month_score")
        .arg("testlookup.luau")
        .arg("--ckan-api")
        .arg("https://data.boston.gov/api/3/action")
        .arg("data.csv");

    let end = wrk.stderr_on_success(&mut cmd);
    let expected_end = "previous_day_score,previous_month_score,previous_quarter_score,\
                        previous_week_score,score_calculated_ts,score_day_name,\
                        score_final_table_ts,\n";
    assert!(end.ends_with(expected_end));
}

#[test]
fn luau_writefile() {
    let wrk = Workdir::new("luau_writefile");
    wrk.create(
        "data.csv",
        vec![
            svec!["metric_name", "target_score"],
            svec!["POTHOLE ON-TIME %", "0.6"],
            svec!["ON-TIME PERMIT REVIEWS", "0.6"],
            svec!["BFD RESPONSE TIME", "0.6"],
            svec!["BPS ATTENDANCE", "0.6"],
        ],
    );

    wrk.create_from_string(
        "testwrite.luau",
        r#"
qsv_writefile("c:\windows\testfile.txt", `{metric_name} new target: {target_score * 2}\n`)
return target_score * 2;
"#,
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("new_target")
        .arg("file:testwrite.luau")
        .arg("data.csv");

    wrk.assert_success(&mut cmd);
}

#[test]
fn luau_qsv_break() {
    let wrk = Workdir::new("luau_qsv_break");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "Amount"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );

    wrk.create_from_string(
        "testbreak.lua",
        r#"
BEGIN {
    -- this is the BEGIN block, which is executed once at the beginning
    -- where we typically initialize variables
    running_total = 0;
    grand_total = 0;
    amount_array = {};
}!

-- this is the MAIN script, which is executed for each row
-- note how we use the _IDX special variable to get the row index
if (tonumber(Amount) > 25) then
    qsv_break("This is the break msg.");
else
    amount_array[_IDX] = Amount;
    running_total = running_total + Amount;
    grand_total = grand_total + running_total;

    -- running_total is the value we "map" to the "Running Total" column of each row
    return running_total;
end

END {
    -- and this is the END block, which is executed once at the end
    -- note how we use the _ROWCOUNT special variable to get the number of rows
    min_amount = math.min(unpack(amount_array));
    max_amount = math.max(unpack(amount_array));
    return (`Min/Max: {min_amount}/{max_amount} Grand total of {_IDX - 1} rows: {grand_total}`);
}!
"#,
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("Running Total")
        .arg("testbreak.lua")
        .arg("data.csv");

    let (got, end): (Vec<Vec<String>>, String) = wrk.read_stdout_and_stderr_on_success(&mut cmd);
    let expected = vec![
        svec!["letter", "Amount", "Running Total"],
        svec!["a", "13", "13"],
        svec!["b", "24", "37"],
    ];
    assert_eq!(got, expected);

    let expected_end =
        "This is the break msg.\nMin/Max: 13/24 Grand total of 2 rows: 50\n".to_string();
    assert_eq!(end, expected_end);
}

#[test]
fn luau_qsv_skip() {
    let wrk = Workdir::new("luau_qsv_skip");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "Amount"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );

    wrk.create_from_string(
        "testbreak.LUAU",
        r#"
BEGIN {
    -- this is the BEGIN block, which is executed once at the beginning
    -- where we typically initialize variables
    running_total = 0;
    grand_total = 0;
    amount_array = {};
}!

-- this is the MAIN script, which is executed for each row
-- note how we use the _IDX special variable to get the row index
if (tonumber(Amount) > 25) then
    amount_array[_IDX] = 0;
    qsv_skip();
else
    amount_array[_IDX] = Amount;
    running_total = running_total + Amount;
    grand_total = grand_total + running_total;
end
-- running_total is the value we "map" to the "Running Total" column of each row
return running_total;

END {
    -- and this is the END block, which is executed once at the end
    -- note how we use the _ROWCOUNT special variable to get the number of rows
    min_amount = math.min(unpack(amount_array));
    max_amount = math.max(unpack(amount_array));
    return (`Min/Max: {min_amount}/{max_amount} Grand total of {_IDX - 1} rows: {grand_total}`);
}!
"#,
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("Running Total")
        .arg("testbreak.LUAU")
        .arg("data.csv");

    let (got, end): (Vec<Vec<String>>, String) = wrk.read_stdout_and_stderr_on_success(&mut cmd);
    let expected = vec![
        svec!["letter", "Amount", "Running Total"],
        svec!["a", "13", "13"],
        svec!["b", "24", "37"],
        svec!["d", "7", "44"],
    ];
    assert_eq!(got, expected);

    let expected_end = "Min/Max: 0/24 Grand total of 3 rows: 94\n".to_string();
    assert_eq!(end, expected_end);
}

#[test]
fn luau_qsv_loadcsv() {
    let wrk = Workdir::new("luau_qsv_loadcsv");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "Amount"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );

    wrk.create(
        "datatoload.csv",
        vec![
            svec!["letter", "description"],
            svec!["a", "alpha"],
            svec!["b", "bravo"],
            svec!["c", "charlie"],
            svec!["d", "delta"],
        ],
    );

    wrk.create_from_string(
        "test_loadcsv.LUAU",
        r#"
BEGIN {
    -- this is the BEGIN block, which is executed once at the beginning
    -- where we typically initialize variables
    qsv_loadcsv("datatoload_tbl", "datatoload.csv", "letter");
}!

-- this is the MAIN script, which is executed for each row
return datatoload_tbl[letter]["description"];

END {
    -- and this is the END block, which is executed once at the end
    return (`{_ROWCOUNT} rows`);
}!
"#,
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("description")
        .arg("test_loadcsv.LUAU")
        .arg("data.csv");

    let (got, end): (Vec<Vec<String>>, String) = wrk.read_stdout_and_stderr_on_success(&mut cmd);
    let expected = vec![
        svec!["letter", "Amount", "description"],
        svec!["a", "13", "alpha"],
        svec!["b", "24", "bravo"],
        svec!["c", "72", "charlie"],
        svec!["d", "7", "delta"],
    ];
    assert_eq!(got, expected);

    let expected_end = "4 rows\n".to_string();
    assert_eq!(end, expected_end);
}

#[test]
fn luau_qsv_cmd() {
    let wrk = Workdir::new("luau_qsv_cmd_test");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "Amount"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );

    wrk.create_from_string(
        "testqsvcmd.Lua",
        r#"
BEGIN {
    -- this is the BEGIN block, which is executed once at the beginning
    -- where we typically initialize variables
    running_total = 0;
    grand_total = 0;
    amount_array = {};
    qsv_writefile("count.txt", "_NEWFILE!");
}!

-- this is the MAIN script, which is executed for each row
-- note how we use the _IDX special variable to get the row index

amount_array[_IDX] = Amount;
running_total = running_total + Amount;
grand_total = grand_total + running_total;
-- running_total is the value we "map" to the "Running Total" column of each row
return running_total;

END {
    -- and this is the END block, which is executed once at the end
    -- note how we use the _ROWCOUNT special variable to get the number of rows
    min_amount = math.min(unpack(amount_array));
    max_amount = math.max(unpack(amount_array));

    qsv_cmd_output = qsv_cmd("count data.csv");
    qsv_writefile("count.txt", qsv_cmd_output.stdout);
    return (`Min/Max: {min_amount}/{max_amount} Grand total of {_IDX - 1} rows: {grand_total}`);
}!
"#,
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("Running Total")
        .arg("testqsvcmd.Lua")
        .arg("data.csv");

    let (got, end): (Vec<Vec<String>>, String) = wrk.read_stdout_and_stderr_on_success(&mut cmd);
    let expected = vec![
        svec!["letter", "Amount", "Running Total"],
        svec!["a", "13", "13"],
        svec!["b", "24", "37"],
        svec!["c", "72", "109"],
        svec!["d", "7", "116"],
    ];
    assert_eq!(got, expected);

    let expected_end = "Min/Max: 7/72 Grand total of 3 rows: 275\n".to_string();
    assert_eq!(end, expected_end);

    let table_txt = wrk.read_to_string("count.txt").unwrap();
    let expected_table_txt = "4\n";
    assert_eq!(table_txt, expected_table_txt);
}

#[test]
fn luau_qsv_invalid_shellcmd() {
    let wrk = Workdir::new("luau_qsv_invalid_shellcmd");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "Amount"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );

    wrk.create_from_string(
        "testqsvcmd.luau",
        r#"
BEGIN {
    -- this is the BEGIN block, which is executed once at the beginning
    -- where we typically initialize variables
    running_total = 0;
    grand_total = 0;
    amount_array = {};
    qsv_writefile("echo.txt", "_NEWFILE!");
}!

-- this is the MAIN script, which is executed for each row
-- note how we use the _IDX special variable to get the row index

amount_array[_IDX] = Amount;
running_total = running_total + Amount;
grand_total = grand_total + running_total;
-- running_total is the value we "map" to the "Running Total" column of each row
return running_total;

END {
    -- and this is the END block, which is executed once at the end
    -- note how we use the _ROWCOUNT special variable to get the number of rows
    min_amount = math.min(unpack(amount_array));
    max_amount = math.max(unpack(amount_array));

    qsv_shellcmd_output = qsv_shellcmd("rm","-rf *");
    qsv_writefile("echo.txt", qsv_shellcmd_output.stderr);
    return (`Min/Max: {min_amount}/{max_amount} Grand total of {_IDX - 1} rows: {grand_total}`);
}!
"#,
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("Running Total")
        .arg("file:testqsvcmd.luau")
        .arg("data.csv");

    // the disallowed command raises an END error, which fails the run
    let output_stderr = wrk.stderr_on_error(&mut cmd);
    assert!(
        output_stderr.starts_with("<ERROR>")
            && output_stderr.contains("runtime error: Invalid shell command: \"rm\".")
    );
}

#[test]
fn luau_qsv_shellcmd() {
    let wrk = Workdir::new("luau_qsv_shellcmd");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "Amount"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );

    wrk.create_from_string(
        "testqsvcmd.luau",
        r#"
BEGIN {
    -- this is the BEGIN block, which is executed once at the beginning
    -- where we typically initialize variables
    running_total = 0;
    grand_total = 0;
    amount_array = {};
    qsv_writefile("echo.txt", "_NEWFILE!");
}!

-- this is the MAIN script, which is executed for each row
-- note how we use the _IDX special variable to get the row index

amount_array[_IDX] = Amount;
running_total = running_total + Amount;
grand_total = grand_total + running_total;
-- running_total is the value we "map" to the "Running Total" column of each row
return running_total;

END {
    -- and this is the END block, which is executed once at the end
    -- note how we use the _ROWCOUNT special variable to get the number of rows
    min_amount = math.min(unpack(amount_array));
    max_amount = math.max(unpack(amount_array));

    qsv_shellcmd_output = qsv_shellcmd("echo","the quick brown fox jumped over the lazy dog");
    qsv_writefile("echo.txt", qsv_shellcmd_output.stdout);
    return (`Min/Max: {min_amount}/{max_amount} Grand total of {_IDX - 1} rows: {grand_total}`);
}!
"#,
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("Running Total")
        .arg("file:testqsvcmd.luau")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["letter", "Amount", "Running Total"],
        svec!["a", "13", "13"],
        svec!["b", "24", "37"],
        svec!["c", "72", "109"],
        svec!["d", "7", "116"],
    ];
    assert_eq!(got, expected);

    let echo_text = wrk.read_to_string("echo.txt").unwrap();
    let expected_echo_text = "the quick brown fox jumped over the lazy dog";
    assert_eq!(
        dos2unix(&echo_text).trim_end(),
        dos2unix(expected_echo_text).trim_end()
    );
}

#[test]
fn luau_insertrecord() {
    let wrk = Workdir::new("luau_insertrecord");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "Amount"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );

    wrk.create_from_string(
        "testbeginend.luau",
        r#"
BEGIN {
    -- this is the BEGIN block, which is executed once at the beginning
    -- where we typically initialize variables
    running_total = 0;
    grand_total = 0;
    amount_array = {};
}!

-- this is the MAIN script, which is executed for each row
-- note how we use the _IDX special variable to get the row index
amount_array[_IDX] = Amount;
running_total = running_total + Amount;
grand_total = grand_total + running_total;

qsv_insertrecord(`{letter}{_IDX}`, `{Amount}{_IDX}`, `{grand_total}`, `excess column, should not be inserted`)
-- running_total is the value we "map" to the "Running Total" column of each row
return running_total;

END {
    -- and this is the END block, which is executed once at the end
    -- note how we use the _ROWCOUNT special variable to get the number of rows
    min_amount = math.min(unpack(amount_array));
    max_amount = math.max(unpack(amount_array));

    -- we insert a record at the end of the table with qsv_insertrecord
    -- with the grand total for Running Total, not counting the qsv_insertedrecords
    qsv_insertrecord(`Grand Total`, ``, `{grand_total}`);

    return (`Min/Max: {min_amount}/{max_amount} Grand total of {_ROWCOUNT} rows: {grand_total}`);
}!
"#,
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("Running Total")
        .arg("file:testbeginend.luau")
        .arg("data.csv");

    let (got, end): (Vec<Vec<String>>, String) = wrk.read_stdout_and_stderr_on_success(&mut cmd);
    let expected = vec![
        svec!["letter", "Amount", "Running Total"],
        svec!["a", "13", "13"],
        svec!["a1", "131", "13"],
        svec!["b", "24", "37"],
        svec!["b2", "242", "50"],
        svec!["c", "72", "109"],
        svec!["c3", "723", "159"],
        svec!["d", "7", "116"],
        svec!["d4", "74", "275"],
        svec!["Grand Total", "", "275"],
    ];
    assert_eq!(got, expected);

    let expected_end = "Min/Max: 7/72 Grand total of 4 rows: 275\n".to_string();
    assert_eq!(end, expected_end);
}

#[test]
fn luau_insertrecord_random_access() {
    let wrk = Workdir::new("luau_insertrecord_random_access");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "Amount"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );

    wrk.create_from_string(
        "testrandominsertrecord.luau",
        r#"
BEGIN {
    -- this is the BEGIN block, which is executed once at the beginning
    -- where we typically initialize variables
    running_total = 0;
    grand_total = 0;
    amount_array = {};

    qsv_autoindex();

    _INDEX = _LASTROW;
}!

-- this is the MAIN script, which is executed for each row
-- note how we use the _IDX special variable to get the row index
amount_array[_IDX] = Amount;
running_total = running_total + Amount;
grand_total = grand_total + running_total;

qsv_insertrecord(`{letter}{_IDX}`, `{Amount}{_IDX}`, `{grand_total}`, `excess column, should not be inserted`)

_INDEX = _INDEX - 1;

-- running_total is the value we "map" to the "Running Total" column of each row
return running_total;

END {
    -- and this is the END block, which is executed once at the end
    -- note how we use the _ROWCOUNT special variable to get the number of rows
    min_amount = math.min(unpack(amount_array));
    max_amount = math.max(unpack(amount_array));

    -- we insert a record at the end of the table with qsv_insertrecord
    -- with the grand total for Running Total, not counting the qsv_insertedrecords
    qsv_insertrecord(`Grand Total`, ``, `{grand_total}`);

    return (`Min/Max: {min_amount}/{max_amount} Grand total of {_ROWCOUNT} rows: {grand_total}`);
}!
"#,
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("Running Total")
        .arg("file:testrandominsertrecord.luau")
        .arg("data.csv");

    let (got, end): (Vec<Vec<String>>, String) = wrk.read_stdout_and_stderr_on_success(&mut cmd);
    // let got2: String = wrk.stdout(&mut cmd);
    // println!("got2: {got2:?}");

    let expected = vec![
        svec!["letter", "Amount", "Running Total"],
        svec!["d", "7", "7"],
        svec!["d3", "73", "7"],
        svec!["c", "72", "79"],
        svec!["c2", "722", "86"],
        svec!["b", "24", "103"],
        svec!["b1", "241", "189"],
        svec!["a", "13", "116"],
        svec!["a0", "130", "305"],
        svec!["Grand Total", "", "305"],
    ];
    assert_eq!(got, expected);

    let expected_end = "Min/Max: 7/72 Grand total of 4 rows: 305\n".to_string();
    assert_eq!(end, expected_end);
}

#[test]
fn luau_test_string_interpolation_feature() {
    let wrk = Workdir::new("luau_embedded_begin_end");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "code digit"],
            svec!["a", "2"],
            svec!["b", "7"],
            svec!["c", "1"],
            svec!["d", "5"],
        ],
    );

    wrk.create_from_string(
        "testbeginend.luau",
        r#"
BEGIN {
    -- this is the BEGIN block, which is executed once at the beginning
    -- where we typically initialize variables
    running_total = 0;
    grand_total = 0;
    code_array = {};
}!

-- this is the MAIN script, which is executed for each row
-- note how we use the _IDX special variable to get the row index
code_array[_IDX] = col["code digit"];
running_total = running_total + col["code digit"];
grand_total = grand_total + running_total;
-- running_total is the value we "map" to the "Running Total" column of each row
return running_total;

END {
    return(`The lock combination is {table.concat(code_array)}. Again, {table.concat(code_array, ", ")}.`)
}!        
"#,
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("Running Total")
        .arg("file:testbeginend.luau")
        .arg("data.csv");

    let (got, end): (Vec<Vec<String>>, String) = wrk.read_stdout_and_stderr_on_success(&mut cmd);
    let expected = vec![
        svec!["letter", "code digit", "Running Total"],
        svec!["a", "2", "2"],
        svec!["b", "7", "9"],
        svec!["c", "1", "10"],
        svec!["d", "5", "15"],
    ];
    assert_eq!(got, expected);

    let expected_end = "The lock combination is 2715. Again, 2, 7, 1, 5.\n".to_string();
    assert_eq!(end, expected_end);
}

#[test]
fn luau_aggregation_with_embedded_begin_end_and_beginend_options() {
    // when a main script has BEGIN/END blocks, and --begin/--end options are also specified,
    // the --begin/--end options take precedence and the embedded BEGIN/END blocks are ignored.
    let wrk = Workdir::new("luau_embedded_begin_end_options");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "Amount"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("Total")
        .arg("--begin")
        .arg("tot = 1; gtotal = 0; amt_array = {}")
        .arg(
            "BEGIN {tot = 0; gtotal = 0; amt_array = {}}! amt_array[_IDX] = Amount; tot = tot + \
             Amount; gtotal = gtotal + tot; return tot\nEND {return (\"Min/Max: \" .. \
             math.min(unpack(amt_array)) .. \"/\" .. math.max(unpack(amt_array)) .. \" Grand \
             total of \" .. _ROWCOUNT .. \" rows: \" .. gtotal)}!",
        )
        .arg("--end")
        .arg(
            "return (\"Minimum/Maximum: \" .. math.min(unpack(amt_array)) .. \"/\" .. \
             math.max(unpack(amt_array)) .. \" Grand total of \" .. _ROWCOUNT .. \" rows: \" .. \
             gtotal)",
        )
        .arg("data.csv");

    let (got, end): (Vec<Vec<String>>, String) = wrk.read_stdout_and_stderr_on_success(&mut cmd);
    let expected = vec![
        svec!["letter", "Amount", "Total"],
        svec!["a", "13", "14"],
        svec!["b", "24", "38"],
        svec!["c", "72", "110"],
        svec!["d", "7", "117"],
    ];
    assert_eq!(got, expected);

    let expected_end = "Minimum/Maximum: 7/72 Grand total of 4 rows: 279\n".to_string();
    assert_eq!(end, expected_end);
}

#[test]
fn luau_aggregation_with_embedded_begin_end_using_file_random_access() {
    let wrk = Workdir::new("luau_embedded_begin_end");
    wrk.create_indexed(
        "data.csv",
        vec![
            svec!["letter", "Amount"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );

    wrk.create_from_string(
        "testbeginend.luau",
        r#"
BEGIN {
    -- this is the BEGIN block, which is executed once at the beginning
    -- where we typically initialize variables
    running_total = 0;
    grand_total = 0;
    amount_array = {};

    -- note how we use the qsv_log function to log to the qsv log file
    qsv_log("debug", " _INDEX:", _INDEX, " _ROWCOUNT:", _ROWCOUNT)

    -- start from the end of the CSV file, set _INDEX to _LASTROW
    _INDEX = _LASTROW;
}!

----------------------------------------------------------------------------
-- this is the MAIN script, which is executed for the row specified by _INDEX
-- As we are doing random access, to exit this loop, we need to set 
-- _INDEX to less than zero or greater than _LASTROW

amount_array[_INDEX] = Amount;
running_total = running_total + Amount;
grand_total = grand_total + running_total;

qsv_log("warn", "logging from Luau script! running_total:", running_total, " _INDEX:", _INDEX)

-- we modify _INDEX to do random access on the CSV file, in this case going backwards
-- the MAIN script ends when _INDEX is less than zero or greater than _LASTROW
_INDEX = _INDEX - 1;

-- running_total is the value we "map" to the "Running Total" column of each row
return running_total;

----------------------------------------------------------------------------
END {
    -- and this is the END block, which is executed once at the end
    -- note how we use the _ROWCOUNT special variable to get the number of rows
    min_amount = math.min(unpack(amount_array));
    max_amount = math.max(unpack(amount_array));
    return `Min/Max: {min_amount}/{max_amount} Grand total of {_ROWCOUNT} rows: {grand_total}`;
}!
"#,
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("Running Total")
        .arg("file:testbeginend.luau")
        .arg("data.csv");

    let (got, end): (Vec<Vec<String>>, String) = wrk.read_stdout_and_stderr_on_success(&mut cmd);
    let expected = vec![
        svec!["letter", "Amount", "Running Total"],
        svec!["d", "7", "7"],
        svec!["c", "72", "79"],
        svec!["b", "24", "103"],
        svec!["a", "13", "116"],
    ];
    assert_eq!(got, expected);

    let expected_end = "Min/Max: 7/72 Grand total of 4 rows: 305\n".to_string();
    assert_eq!(end, expected_end);
}

#[test]
fn luau_aggregation_with_embedded_begin_end_using_file_random_access_with_qsv_autoindex() {
    let wrk = Workdir::new("luau_embedded_qsv_index");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "Amount"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );

    wrk.create_from_string(
        "testbeginend.luau",
        r#"
BEGIN {
    -- this is the BEGIN block, which is executed once at the beginning
    -- where we typically initialize variables
    running_total = 0;
    grand_total = 0;
    amount_array = {};

    -- here we call the qsv_autoindex() helper function to create/update an index
    -- so we can do random access on the CSV with the _INDEX special variable.
    -- qsv_autoindex() should only be called from the BEGIN block
    csv_indexed = qsv_autoindex();

    -- note how we use the qsv_log function to log to the qsv log file
    qsv_log("debug", " _INDEX:", _INDEX, " _ROWCOUNT:", _ROWCOUNT, " csv_indexed:", csv_indexed)

    -- start from the end of the CSV file, set _INDEX to _LASTROW
    _INDEX = _LASTROW;
}!

----------------------------------------------------------------------------
-- this is the MAIN script loop, which is executed for the row specified by _INDEX
-- As we are doing random access, to exit this loop, we need to set 
-- _INDEX to less than zero or greater than _LASTROW

amount_array[_INDEX] = Amount;
running_total = running_total + Amount;
grand_total = grand_total + running_total;

qsv_log("warn", "logging from Luau script! running_total:", running_total, " _INDEX:", _INDEX);

-- we modify _INDEX to do random access on the CSV file, in this case going backwards
-- here, the MAIN script ends when _INDEX is less than zero
_INDEX = _INDEX - 1;

-- running_total is the value we "map" to the "Running Total" column of the CURRENT row _INDEX
-- Note that the CURRENT row is still the _INDEX value when we entered this loop iteration,
-- not _INDEX - 1 which will become the next CURRENT row AFTER this loop iteration
return running_total;

----------------------------------------------------------------------------
END {
    -- and this is the END block, which is executed once at the end
    min_amount = math.min(unpack(amount_array));
    max_amount = math.max(unpack(amount_array));

    -- note how we computed the Range by using the new Luau String interpolation feature
    -- which is similar to Python f-strings. We also used the special _ROWCOUNT variable here
    return (`Min/Max/Range: {min_amount}/{max_amount}/{max_amount - min_amount} Grand total of {_ROWCOUNT} rows: {grand_total}`);
}!
"#,
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("Running Total")
        .arg("file:testbeginend.luau")
        .arg("data.csv");

    let (got, end): (Vec<Vec<String>>, String) = wrk.read_stdout_and_stderr_on_success(&mut cmd);
    let expected = vec![
        svec!["letter", "Amount", "Running Total"],
        svec!["d", "7", "7"],
        svec!["c", "72", "79"],
        svec!["b", "24", "103"],
        svec!["a", "13", "116"],
    ];
    assert_eq!(got, expected);

    let expected_end = "Min/Max/Range: 7/72/65 Grand total of 4 rows: 305\n".to_string();
    assert_eq!(end, expected_end);
}

#[test]
fn luau_aggregation_with_embedded_begin_end_using_file_random_access_multiple_columns() {
    let wrk = Workdir::new("luau_embedded_multiple_columns");
    wrk.create_indexed(
        "data.csv",
        vec![
            svec!["letter", "Amount"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );

    wrk.create_from_string(
        "testbeginend.luau",
        r#"
BEGIN {
    -- this is the BEGIN block, which is executed once at the beginning
    -- where we typically initialize variables
    running_total = 0;
    grand_total = 0;
    amount_array = {};

    -- note how we use the qsv_log function to log to the qsv log file
    qsv_log("debug", " _INDEX:", _INDEX, " _ROWCOUNT:", _ROWCOUNT);

    -- start from the end of the CSV file, set _INDEX to _LASTROW
    _INDEX = _LASTROW;
}!

----------------------------------------------------------------------------
-- this is the MAIN script, which is executed for the row specified by _INDEX
-- As we are doing random access, to exit this loop, we need to set 
-- _INDEX to less than zero or greater than _LASTROW

amount_array[_INDEX] = Amount;
running_total = running_total + Amount;
grand_total = grand_total + running_total;

qsv_log("warn", "logging from Luau script! running_total:", running_total, " _INDEX:", _INDEX);

-- we modify _INDEX to do random access on the CSV file, in this case going backwards
-- the MAIN script ends when _INDEX is less than zero or greater than _LASTROW
_INDEX = _INDEX - 1;

-- running_total is the value we "map" to the "Running Total" column of each row
return {running_total, running_total + (running_total * 0.1)};

----------------------------------------------------------------------------
END {
    -- and this is the END block, which is executed once at the end
    -- note how we use the _ROWCOUNT special variable to get the number of rows
    min_amount = math.min(unpack(amount_array));
    max_amount = math.max(unpack(amount_array));
    return (`Min/Max: {min_amount}/{max_amount} Grand total of {_ROWCOUNT} rows: {grand_total}`);
}!
"#,
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("Running Total, Running Total with 10%")
        .arg("file:testbeginend.luau")
        .arg("data.csv");

    let (got, end): (Vec<Vec<String>>, String) = wrk.read_stdout_and_stderr_on_success(&mut cmd);
    let expected = vec![
        svec![
            "letter",
            "Amount",
            "Running Total",
            "Running Total with 10%"
        ],
        svec!["d", "7", "7", "7.7"],
        svec!["c", "72", "79", "86.9"],
        svec!["b", "24", "103", "113.3"],
        svec!["a", "13", "116", "127.6"],
    ];
    assert_eq!(got, expected);

    let expected_end = "Min/Max: 7/72 Grand total of 4 rows: 305\n".to_string();
    assert_eq!(end, expected_end);
}

#[test]
fn luau_aggregation_with_begin_end_and_luau_syntax() {
    let wrk = Workdir::new("luau");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "Amount"],
            svec!["a", "13"],
            svec!["b", "-24"],
            svec!["c", "-72"],
            svec!["d", "7"],
        ],
    );
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("Total")
        .arg("--begin")
        .arg("tot = 0; gtotal = 0; amt_array = {}")
        .arg("amt_array[_IDX] = Amount; tot += if tonumber(Amount) < 0 then Amount * -1 else Amount; gtotal += tot; return tot")
        .arg("--end")
        .arg(r#"return ("Min/Max: " .. math.min(unpack(amt_array)) .. "/" .. math.max(unpack(amt_array)) .. " Grand total of " .. _ROWCOUNT .. " rows: " .. gtotal)"#)
        .arg("data.csv");

    let (got, end): (Vec<Vec<String>>, String) = wrk.read_stdout_and_stderr_on_success(&mut cmd);
    let expected = vec![
        svec!["letter", "Amount", "Total"],
        svec!["a", "13", "13"],
        svec!["b", "-24", "37"],
        svec!["c", "-72", "109"],
        svec!["d", "7", "116"],
    ];
    assert_eq!(got, expected);

    let expected_end = "Min/Max: -72/13 Grand total of 4 rows: 275\n".to_string();
    assert_eq!(end, expected_end);
}

#[test]
fn luau_map_remap_with_qsv_coalesce() {
    let wrk = Workdir::new("luau_remap_coalesce");
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "name", "name_right"],
            svec!["1", "Artur A. Mosiyan", ""],
            svec!["2", "Eduard A. Aghabekyan", ""],
            svec!["3", "Արամայիս Աղաբեկյան", "Aramais E. Aghabekyan"],
            svec!["4", "Eleonora V. Avanesyan", ""],
        ],
    );
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("id,name")
        .arg("--remap")
        .arg("{id,qsv_coalesce(name_right,name)}")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["id", "name"],
        svec!["1", "Artur A. Mosiyan"],
        svec!["2", "Eduard A. Aghabekyan"],
        svec!["3", "Aramais E. Aghabekyan"],
        svec!["4", "Eleonora V. Avanesyan"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_math() {
    let wrk = Workdir::new("luau");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "number"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("div")
        .arg("math.floor(number / 2)")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["letter", "number", "div"],
        svec!["a", "13", "6"],
        svec!["b", "24", "12"],
        svec!["c", "72", "36"],
        svec!["d", "7", "3"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_require_luadate() {
    let wrk = Workdir::new("luau");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "number", "date_col"],
            svec!["a", "13", "2001-09-11"],
            svec!["b", "24", "1989-11-09"],
            svec!["c", "72", "2008-11-04"],
            svec!["d", "7", "2020-03-11"],
        ],
    );
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("days_added")
        .arg(r#"local date = require "./date";local t_date = date(date_col):adddays(tonumber(number)); return tostring(t_date:fmt("${iso}"))"#)
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["letter", "number", "date_col", "days_added"],
        svec!["a", "13", "2001-09-11", "2001-09-24T00:00:00"],
        svec!["b", "24", "1989-11-09", "1989-12-03T00:00:00"],
        svec!["c", "72", "2008-11-04", "2009-01-15T00:00:00"],
        svec!["d", "7", "2020-03-11", "2020-03-18T00:00:00"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_require() {
    let wrk = Workdir::new("luau");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "number1", "number2"],
            svec!["a", "13", "43"],
            svec!["b", "24", "3.14"],
            svec!["c", "72", "42"],
            svec!["d", "7", "6.5"],
        ],
    );

    let mintest_luau = r#"
local mintest = {}

function mintest.mymin(n1, n2)
    if (tonumber(n1) < tonumber(n2)) then
        return n1;
    else
        return n2;
    end
end

return mintest"#;

    wrk.create_from_string("mintest.luau", mintest_luau);

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("min")
        .arg(r#"local mintest = require "./mintest";local t_min = mintest.mymin(number1,number2); return t_min"#)
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["letter", "number1", "number2", "min"],
        svec!["a", "13", "43", "13"],
        svec!["b", "24", "3.14", "3.14"],
        svec!["c", "72", "42", "42"],
        svec!["d", "7", "6.5", "6.5"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_error() {
    let wrk = Workdir::new("luau");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "number"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("div")
        .arg("math.dancefloor(number / 2)")
        .arg("data.csv");

    let stderr_string = wrk.stderr_on_error(&mut cmd);
    assert!(stderr_string.ends_with("Luau errors encountered: 4\n"));
}

#[test]
fn luau_map_header_with_nonalphanumeric_chars() {
    let wrk = Workdir::new("luau");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter-column", "number column"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg(r#"div/column"#)
        .arg(r#"col["letter-column"] .. math.floor(col["number column"] / 2)"#)
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["letter-column", "number column", "div/column"],
        svec!["a", "13", "a6"],
        svec!["b", "24", "b12"],
        svec!["c", "72", "c36"],
        svec!["d", "7", "d3"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_no_headers() {
    let wrk = Workdir::new("luau");
    wrk.create(
        "data.csv",
        vec![
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("col[2] + 1")
        .arg("--no-headers")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["a", "13", "14"],
        svec!["b", "24", "25"],
        svec!["c", "72", "73"],
        svec!["d", "7", "8"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_no_headers_multiple_new_columns() {
    let wrk = Workdir::new("luau");
    wrk.create(
        "data.csv",
        vec![
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("{col[2] + 1, col[2] + 2, col[2] + 3}")
        .arg("--no-headers")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["a", "13", "14", "15", "16"],
        svec!["b", "24", "25", "26", "27"],
        svec!["c", "72", "73", "74", "75"],
        svec!["d", "7", "8", "9", "10"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_exec() {
    let wrk = Workdir::new("luau");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "x"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("running_total")
        .arg("tot = (tot or 0) + x; return tot")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["letter", "x", "running_total"],
        svec!["a", "13", "13"],
        svec!["b", "24", "37"],
        svec!["c", "72", "109"],
        svec!["d", "7", "116"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_exec_long_column_names() {
    let wrk = Workdir::new("luau_map_exec_long_column_names");
    wrk.create(
        "data.csv",
        vec![
            svec!["the letter column", "the number column"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("running_total")
        .arg("tot = (tot or 0) + col['the number column']; return tot")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["the letter column", "the number column", "running_total"],
        svec!["a", "13", "13"],
        svec!["b", "24", "37"],
        svec!["c", "72", "109"],
        svec!["d", "7", "116"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_no_globals() {
    let wrk = Workdir::new("luau");
    wrk.create(
        "data.csv",
        vec![
            svec!["y", "x"],
            svec!["1", "13"],
            svec!["2", "24"],
            svec!["3", "72"],
            svec!["4", "7"],
        ],
    );
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("z")
        .arg("-g")
        .arg("--colindex")
        .arg("(x or col[1]) + 1")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["y", "x", "z"],
        svec!["1", "13", "2"],
        svec!["2", "24", "3"],
        svec!["3", "72", "4"],
        svec!["4", "7", "5"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_map_boolean() {
    let wrk = Workdir::new("luau");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "number"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("test")
        .arg("tonumber(number) > 14")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["letter", "number", "test"],
        svec!["a", "13", "false"],
        svec!["b", "24", "true"],
        svec!["c", "72", "true"],
        svec!["d", "7", "false"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_filter() {
    let wrk = Workdir::new("luau");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "number"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );
    let mut cmd = wrk.command("luau");
    cmd.arg("filter")
        .arg("tonumber(number) > 14")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["letter", "number"],
        svec!["b", "24"],
        svec!["c", "72"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_filter_error() {
    let wrk = Workdir::new("luau");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "number"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );
    let mut cmd = wrk.command("luau");
    cmd.arg("filter")
        .arg("tothedancenumber(number) > 14")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["letter", "number"],
        svec!["a", "13"],
        svec!["b", "24"],
        svec!["c", "72"],
        svec!["d", "7"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_filter_num() {
    let wrk = Workdir::new("luau");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "number"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "-7"],
            svec!["e", "0"],
            svec!["f", "42"],
            svec!["g", "0.0"],
            svec!["h", "3.14"],
            svec!["i", "0.000123"],
            svec!["j", "-7.01"],
            svec!["k", "0.0000"],
        ],
    );
    let mut cmd = wrk.command("luau");
    cmd.arg("filter").arg("tonumber(number)").arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["letter", "number"],
        svec!["a", "13"],
        svec!["b", "24"],
        svec!["c", "72"],
        svec!["d", "-7"],
        svec!["f", "42"],
        svec!["h", "3.14"],
        svec!["i", "0.000123"],
        svec!["j", "-7.01"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_envvars() {
    let wrk = Workdir::new("luau_envvars");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "number"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "-7"],
            svec!["e", "0"],
            svec!["f", "42"],
            svec!["g", "0.0"],
            svec!["h", "3.14"],
            svec!["i", "0.000123"],
            svec!["j", "-7.01"],
            svec!["k", "0.0000"],
        ],
    );

    wrk.create_from_string(
        "testenvvar.luau",
        r#"
BEGIN {
    qsv_setenv("TESTENVVAR", "11");
}!

local limit = qsv_getenv("TESTENVVAR")
return tonumber(number) > tonumber(limit)
"#,
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("filter")
        .arg("file:testenvvar.luau")
        .arg("data.csv");

    let testenvvar = std::env::var("TESTENVVAR").unwrap_or_else(|_| "NOT SET".to_string());
    assert_eq!(testenvvar, "NOT SET");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["letter", "number"],
        svec!["a", "13"],
        svec!["b", "24"],
        svec!["c", "72"],
        svec!["f", "42"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_envvars_external() {
    let wrk = Workdir::new("luau_envvars_external");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "number"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "-7"],
            svec!["e", "0"],
            svec!["f", "42"],
            svec!["g", "0.0"],
            svec!["h", "3.14"],
            svec!["i", "0.000123"],
            svec!["j", "-7.01"],
            svec!["k", "0.0000"],
        ],
    );

    wrk.create_from_string(
        "testenvvar.luau",
        r#"
local limit = qsv_getenv("TESTENVVAR")
return tonumber(number) > tonumber(limit)
"#,
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("filter")
        .arg("file:testenvvar.luau")
        .arg("data.csv")
        .env("TESTENVVAR", "10");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["letter", "number"],
        svec!["a", "13"],
        svec!["b", "24"],
        svec!["c", "72"],
        svec!["f", "42"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_loadjson() {
    let wrk = Workdir::new("luau_loadjson");

    // Create a test JSON file
    wrk.create_from_string(
        "test.json",
        r#"{
            "string": "hello",
            "number": 42,
            "boolean": true,
            "null": null,
            "array": [1, 2, 3],
            "object": {
                "nested": "value",
                "numbers": [4, 5, 6]
            }
        }"#,
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("result")
        .arg(r#"
BEGIN {
    qsv_loadjson("config_tbl", "test.json");
    qsv_log("debug", "Loaded JSON table:", config_tbl)
    for k,v in pairs(config_tbl) do
        qsv_log("debug", "Key:", k, "Value:", v)
    end
}!

return config_tbl["string"] .. " " .. config_tbl["object"]["nested"] .. " " .. tostring(config_tbl["number"])
"#)
        .arg("--no-headers")
        .arg("data.csv");

    // Create a simple input CSV
    wrk.create("data.csv", vec![svec!["a"], svec!["b"], svec!["c"]]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["a", "hello value 42"],
        svec!["b", "hello value 42"],
        svec!["c", "hello value 42"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_loadjson_array() {
    let wrk = Workdir::new("luau_loadjson_array");

    // Create a test JSON file with an array
    wrk.create_from_string(
        "test.json",
        r#"[
            {"id": 1, "name": "Alice"},
            {"id": 2, "name": "Bob"},
            {"id": 3, "name": "Charlie"}
        ]"#,
    );

    // Create input CSV with index references
    wrk.create(
        "data.csv",
        vec![svec!["x"], svec!["1"], svec!["2"], svec!["3"]],
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("name")
        .arg(
            r#"
BEGIN {
    qsv_loadjson("users", "test.json");
}!

local idx = tonumber(x)
return users[idx]["name"]
"#,
        )
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["x", "name"],
        svec!["1", "Alice"],
        svec!["2", "Bob"],
        svec!["3", "Charlie"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_loadjson_error_missing_file() {
    let wrk = Workdir::new("luau_loadjson_error");

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("result")
        .arg(
            r#"
BEGIN {
    qsv_loadjson("config", "nonexistent.json");
}!

return "should not get here"
"#,
        )
        .arg("--no-headers")
        .arg("data.csv");

    // Create a simple input CSV
    wrk.create("data.csv", vec![svec!["a"]]);

    wrk.assert_err(&mut cmd);
}

#[test]
fn luau_loadjson_error_invalid_json() {
    let wrk = Workdir::new("luau_loadjson_invalid");

    // Create an invalid JSON file
    wrk.create_from_string(
        "invalid.json",
        r#"{
            "unclosed": "object"
        "#, // Missing closing brace
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("result")
        .arg(
            r#"
BEGIN {
    qsv_loadjson("config", "invalid.json");
}!

return "should not get here"
"#,
        )
        .arg("--no-headers")
        .arg("data.csv");

    // Create a simple input CSV
    wrk.create("data.csv", vec![svec!["a"]]);

    wrk.assert_err(&mut cmd);
}

#[test]
fn luau_cumsum_single() {
    let wrk = Workdir::new("luau_cumsum_single");
    wrk.create(
        "data.csv",
        vec![
            svec!["amount"],
            svec!["10"],
            svec!["20"],
            svec!["30"],
            svec!["40"],
            svec!["50"],
        ],
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("running_total")
        .arg(r#"qsv_cumsum(amount)"#)
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["amount", "running_total"],
        svec!["10", "10"],
        svec!["20", "30"],
        svec!["30", "60"],
        svec!["40", "100"],
        svec!["50", "150"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_cumsum_multiple() {
    let wrk = Workdir::new("luau_cumsum_multiple");
    wrk.create(
        "data.csv",
        vec![
            svec!["revenue", "expenses"],
            svec!["100", "50"],
            svec!["200", "75"],
            svec!["150", "80"],
            svec!["300", "100"],
        ],
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("revenue_total,expenses_total,profit_total")
        .arg(
            r#"{
            qsv_cumsum(revenue, "revenue"),
            qsv_cumsum(expenses, "expenses"),
            qsv_cumsum(tonumber(revenue) - tonumber(expenses), "profit")
        }"#,
        )
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec![
            "revenue",
            "expenses",
            "revenue_total",
            "expenses_total",
            "profit_total"
        ],
        svec!["100", "50", "100", "50", "50"],
        svec!["200", "75", "300", "125", "175"],
        svec!["150", "80", "450", "205", "245"],
        svec!["300", "100", "750", "305", "445"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_cumsum_invalid_input() {
    let wrk = Workdir::new("luau_cumsum_invalid");
    wrk.create(
        "data.csv",
        vec![
            svec!["value"],
            svec!["10"],
            svec!["invalid"],
            svec!["20"],
            svec!["bad"],
            svec!["30"],
        ],
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("total")
        .arg(r#"qsv_cumsum(value)"#)
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["value", "total"],
        svec!["10", "10"],
        svec!["invalid", "10"], // Invalid input treated as 0
        svec!["20", "30"],
        svec!["bad", "30"], // Invalid input treated as 0
        svec!["30", "60"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_cumprod() {
    let wrk = Workdir::new("luau_cumprod");
    wrk.create(
        "data.csv",
        vec![
            svec!["value"],
            svec!["2"],
            svec!["3"],
            svec!["4"],
            svec!["5"],
        ],
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("running_product")
        .arg(r#"qsv_cumprod(value)"#)
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["value", "running_product"],
        svec!["2", "2"],
        svec!["3", "6"],
        svec!["4", "24"],
        svec!["5", "120"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_cummax_cummin() {
    let wrk = Workdir::new("luau_cummax_cummin");
    wrk.create(
        "data.csv",
        vec![
            svec!["value"],
            svec!["10"],
            svec!["5"],
            svec!["15"],
            svec!["3"],
            svec!["12"],
        ],
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("running_max,running_min")
        .arg(r#"{qsv_cummax(value), qsv_cummin(value)}"#)
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["value", "running_max", "running_min"],
        svec!["10", "10", "10"],
        svec!["5", "10", "5"],
        svec!["15", "15", "5"],
        svec!["3", "15", "3"],
        svec!["12", "15", "3"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_lag() {
    let wrk = Workdir::new("luau_lag");
    wrk.create(
        "data.csv",
        vec![
            svec!["value"],
            svec!["10"],
            svec!["20"],
            svec!["30"],
            svec!["40"],
            svec!["50"],
        ],
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("lag1,lag2")
        .arg(
            r#"{
            qsv_lag(value, 1, "0"),
            qsv_lag(value, 2, "0")
        }"#,
        )
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["value", "lag1", "lag2"],
        svec!["10", "0", "0"],
        svec!["20", "10", "0"],
        svec!["30", "20", "10"],
        svec!["40", "30", "20"],
        svec!["50", "40", "30"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_cumany_cumall() {
    let wrk = Workdir::new("luau_cumany_cumall");
    wrk.create(
        "data.csv",
        vec![
            svec!["value"],
            svec!["10"],
            svec!["0"],
            svec!["15"],
            svec!["0"],
            svec!["20"],
        ],
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("has_zero,all_positive")
        .arg(
            r#"{
            qsv_cumany(value == "0"),
            qsv_cumall(tonumber(value) > 0)
        }"#,
        )
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["value", "has_zero", "all_positive"],
        svec!["10", "false", "true"],
        svec!["0", "true", "false"],
        svec!["15", "true", "false"],
        svec!["0", "true", "false"],
        svec!["20", "true", "false"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_diff() {
    let wrk = Workdir::new("luau_diff");
    wrk.create(
        "data.csv",
        vec![
            svec!["value"],
            svec!["10"],
            svec!["15"],
            svec!["13"],
            svec!["20"],
            svec!["18"],
        ],
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("diff1,diff2")
        .arg(
            r#"{
            qsv_diff(value),
            qsv_diff(value, 2)
        }"#,
        )
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["value", "diff1", "diff2"],
        svec!["10", "0", "0"],
        svec!["15", "5", "0"],
        svec!["13", "-2", "3"],
        svec!["20", "7", "5"],
        svec!["18", "-2", "5"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_cumany_cumall_with_strings() {
    let wrk = Workdir::new("luau_cumany_cumall_strings");
    wrk.create(
        "data.csv",
        vec![
            svec!["value"],
            svec!["hello"],
            svec![""],
            svec!["world"],
            svec![""],
        ],
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("has_empty,all_nonempty")
        .arg(
            r#"{
            qsv_cumany(value == ""),
            qsv_cumall(value ~= "")
        }"#,
        )
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["value", "has_empty", "all_nonempty"],
        svec!["hello", "false", "true"],
        svec!["", "true", "false"],
        svec!["world", "true", "false"],
        svec!["", "true", "false"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_cumall_with_numbers() {
    let wrk = Workdir::new("luau_cumall_numbers");
    wrk.create(
        "data.csv",
        vec![
            svec!["value"],
            svec!["10"],
            svec!["0"],
            svec!["20"],
            svec!["30"],
        ],
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("all_positive")
        .arg(r#"qsv_cumall(tonumber(value) > 0)"#)
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["value", "all_positive"],
        svec!["10", "true"],
        svec!["0", "false"],
        svec!["20", "false"],
        svec!["30", "false"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_lag_with_default() {
    let wrk = Workdir::new("luau_lag_default");
    wrk.create(
        "data.csv",
        vec![
            svec!["value"],
            svec!["10"],
            svec!["20"],
            svec!["30"],
            svec!["40"],
        ],
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("prev,prev2")
        .arg(
            r#"{
            qsv_lag(value, 1, "N/A"),
            qsv_lag(value, 2, "N/A")
        }"#,
        )
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["value", "prev", "prev2"],
        svec!["10", "N/A", "N/A"],
        svec!["20", "10", "N/A"],
        svec!["30", "20", "10"],
        svec!["40", "30", "20"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_diff_with_lag() {
    let wrk = Workdir::new("luau_diff_lag");
    wrk.create(
        "data.csv",
        vec![
            svec!["value"],
            svec!["100"],
            svec!["120"],
            svec!["115"],
            svec!["140"],
        ],
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("diff1,diff2,pct_change")
        .arg(
            r#"{
            qsv_diff(value),
            qsv_diff(value, 2),
            string.format("%.1f%%", ((tonumber(value) / tonumber(qsv_lag(value))) - 1.0) * 100)
        }"#,
        )
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["value", "diff1", "diff2", "pct_change"],
        svec!["100", "0", "0", "inf%"], // division by zero
        svec!["120", "20", "0", "20.0%"],
        svec!["115", "-5", "15", "-4.2%"],
        svec!["140", "25", "20", "21.7%"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_cumulative_stats() {
    let wrk = Workdir::new("luau_cumulative_stats");
    wrk.create(
        "data.csv",
        vec![
            svec!["value"],
            svec!["15"],
            svec!["10"],
            svec!["25"],
            svec!["5"],
            svec!["20"],
        ],
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("running_max,running_min,running_sum")
        .arg(
            r#"{
            qsv_cummax(value),
            qsv_cummin(value),
            qsv_cumsum(value)
        }"#,
        )
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["value", "running_max", "running_min", "running_sum"],
        svec!["15", "15", "15", "15"],
        svec!["10", "15", "10", "25"],
        svec!["25", "25", "10", "50"],
        svec!["5", "25", "5", "55"],
        svec!["20", "25", "5", "75"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_writejson_simple() {
    let wrk = Workdir::new("luau_writejson");
    wrk.create(
        "data.csv",
        vec![
            svec!["letter", "number"],
            svec!["a", "13"],
            svec!["b", "24"],
            svec!["c", "72"],
            svec!["d", "7"],
        ],
    );

    // Test writing a simple table to JSON
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("result")
        .arg(
            r#"
BEGIN {
    -- Create a table to store
    local data = {
        numbers = {13, 24, 72, 7},
        letters = {"a", "b", "c", "d"},
        nested = {
            key = "value",
            array = {1, 2, 3}
        }
    }
    -- Write both pretty and compact JSON
    qsv_writejson(data, "output.json", false)
    qsv_writejson(data, "output_pretty.json", true)
}!

return "ok"
"#,
        )
        .arg("data.csv");

    wrk.assert_success(&mut cmd);

    // Verify the compact JSON output
    let json_content = std::fs::read_to_string(wrk.path("output.json")).unwrap();
    assert_eq!(
        json_content,
        r#"{"numbers":[13,24,72,7],"nested":{"key":"value","array":[1,2,3]},"letters":["a","b","c","d"]}"#
    );

    // Verify the pretty JSON output has newlines and indentation
    let pretty_content = std::fs::read_to_string(wrk.path("output_pretty.json")).unwrap();
    let expected = r#"{
  "numbers": [
    13,
    24,
    72,
    7
  ],
  "nested": {
    "key": "value",
    "array": [
      1,
      2,
      3
    ]
  },
  "letters": [
    "a",
    "b",
    "c",
    "d"
  ]
}"#;

    assert_eq!(pretty_content, expected);
}

#[test]
fn luau_writejson_special_values() {
    let wrk = Workdir::new("luau_writejson_special");
    wrk.create(
        "data.csv",
        vec![svec!["letter", "number"], svec!["a", "13"]],
    );

    // Test writing various Lua types
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("result")
        .arg(
            r#"
BEGIN {
    local data = {
        null_value = nil,
        boolean_true = true,
        boolean_false = false,
        number_integer = 42,
        number_float = 1.23,
        empty_string = "",
        empty_table = {},
        nested_empty = {empty = {}}
    }
    qsv_writejson(data, "special.json", true)
}!

return "ok"
"#,
        )
        .arg("data.csv");

    wrk.assert_success(&mut cmd);

    // Verify the JSON output
    let json_content = std::fs::read_to_string(wrk.path("special.json")).unwrap();
    let json: serde_json::Value = serde_json::from_str(&json_content).unwrap();

    assert!(json["null_value"].is_null());
    assert_eq!(json["boolean_true"], json!(true));
    assert_eq!(json["boolean_false"], json!(false));
    assert_eq!(json["number_integer"], json!(42));
    assert_eq!(json["number_float"], json!(1.23));
    assert_eq!(json["empty_string"], json!(""));
    assert_eq!(json["empty_table"], json!({}));
    assert_eq!(json["nested_empty"]["empty"], json!({}));
}

#[test]
fn luau_accumulate_custom_sum_function() {
    let wrk = Workdir::new("luau_accumulate_custom_sum_function");
    wrk.create(
        "data.csv",
        vec![
            svec!["value"],
            svec!["10"],
            svec!["20"],
            svec!["30"],
            svec!["40"],
            svec!["50"],
        ],
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("accumulated")
        .arg(
            r#"
-- This is the MAIN LOOP
-- Define a custom accumulator function that keeps a weighted sum
-- where each new value is weighted by its position
-- we define the function inside the MAIN LOOP to access the _IDX variable
function weighted_sum(acc, x)
        return acc + x * _IDX
end

return qsv_accumulate(value, weighted_sum, 0)
"#,
        )
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["value", "accumulated"],
        svec!["10", "10"],  // 10 + 0 * 1
        svec!["20", "50"],  // 10 + 20 * 2
        svec!["30", "140"], // 50 + 30 * 3
        svec!["40", "300"], // 140 + 40 * 4
        svec!["50", "550"], // 300 + 50 * 5
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_accumulate_custom_sum_function_no_initial_value() {
    let wrk = Workdir::new("luau_accumulate_custom_sum_function_no_initial_value");
    wrk.create(
        "data.csv",
        vec![
            svec!["value"],
            svec!["10"],
            svec!["20"],
            svec!["30"],
            svec!["40"],
            svec!["50"],
        ],
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("accumulated")
        .arg(
            r#"
-- This is the MAIN LOOP
-- Define a custom accumulator function that keeps a weighted sum
-- where each new value is weighted by its position
-- we define the function inside the MAIN LOOP to access the _IDX variable
function weighted_sum(acc, x)
        return acc + x * _IDX
end

return qsv_accumulate(value, weighted_sum)
"#,
        )
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["value", "accumulated"],
        svec!["10", "20"],  // 10 + 10 * 1
        svec!["20", "60"],  // 20 + 20 * 2
        svec!["30", "150"], // 60 + 30 * 3
        svec!["40", "310"], // 150 + 40 * 4
        svec!["50", "560"], // 310 + 50 * 5
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_accumulate_custom_sum_function_with_initial_value() {
    let wrk = Workdir::new("luau_accumulate_custom_sum_function_with_initial_value");
    wrk.create(
        "data.csv",
        vec![
            svec!["value"],
            svec!["10"],
            svec!["20"],
            svec!["30"],
            svec!["40"],
            svec!["50"],
        ],
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("accumulated")
        .arg(
            r#"
BEGIN {

    -- Define a custom accumulator function
    function udf_sum(acc, x)
         return acc + x
    end
}!

-- This is the MAIN LOOP
accumulated = qsv_accumulate(value, udf_sum, 100)

-- return the accumulated value for the current row
return accumulated
"#,
        )
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["value", "accumulated"],
        svec!["10", "110"], // initial value
        svec!["20", "130"], // 110 + 20
        svec!["30", "160"], // 130 + 30
        svec!["40", "200"], // 160 + 40
        svec!["50", "250"], // 200 + 50
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_accumulate_custom_function_with_reset() {
    let wrk = Workdir::new("luau_accumulate_custom_with_reset");
    wrk.create(
        "data.csv",
        vec![
            svec!["value"],
            svec!["3"],
            svec!["5"],
            svec!["4"],
            svec!["1"],
        ],
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("accumulated")
        .arg(
            r#"
BEGIN {

    -- Define a custom accumulator function that resets the accumulator
    -- if the accumulated value exceeds a threshold of 7
    function func_with_reset(acc, x)
         if tonumber(acc) > 7 then
            z = x
         else
            z = acc + x
         end
         return z
    end
}!

-- This is the MAIN LOOP
return qsv_accumulate(value, func_with_reset, 0)
"#,
        )
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["value", "accumulated"],
        svec!["3", "3"], // initial value
        svec!["5", "8"], // 3 + 5
        svec!["4", "4"], // reset since 8 > 7
        svec!["1", "5"], // 4 + 1
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_cumsum_overflow() {
    let wrk = Workdir::new("luau_cumsum_overflow");
    wrk.create(
        "data.csv",
        vec![
            svec!["value"],
            svec!["1e308"], // Very large number
            svec!["1e308"], // Adding these will overflow
        ],
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("total")
        .arg(r#"qsv_cumsum(value)"#)
        .arg("data.csv");

    let stderr = wrk.stderr_on_error(&mut cmd);
    let expected = "Luau errors encountered: 1\n";
    assert_eq!(stderr, expected);
}

#[test]
fn luau_shellcmd_invalid_command() {
    let wrk = Workdir::new("luau_shellcmd_invalid");
    wrk.create("data.csv", vec![svec!["value"], svec!["10"]]);

    // Test with an unauthorized command
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("result")
        .arg(
            r#"
BEGIN {
    local result = qsv_shellcmd("rm", "-rf /")  -- This command should not be allowed
}!
return "ok"
"#,
        )
        .arg("data.csv");

    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(stderr.contains("Invalid shell command"));
}

#[test]
fn luau_string_find_with_parentheses_escaped() {
    let wrk = Workdir::new("luau_string_find_parentheses_escaped");
    wrk.create(
        "data.csv",
        vec![
            svec!["No", "Name", "Points"],
            svec!["1", "DNE (2)", "1"],
            svec!["2", "Eberhard Lisse", "1"],
            svec!["3", "Jane (Smith)", "2"],
        ],
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("newpoints")
        .arg(r#"if string.find(Name, 'DNE %(2%)') then return 0 elseif string.find(Name, 'Jane %(Smith%)') then return 10 else return Points end"#)
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["No", "Name", "Points", "newpoints"],
        svec!["1", "DNE (2)", "1", "0"],
        svec!["2", "Eberhard Lisse", "1", "1"],
        svec!["3", "Jane (Smith)", "2", "10"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_string_find_with_parentheses_plain_mode() {
    let wrk = Workdir::new("luau_string_find_parentheses_plain");
    wrk.create(
        "data.csv",
        vec![
            svec!["No", "Name", "Points"],
            svec!["1", "DNE (2)", "1"],
            svec!["2", "Eberhard Lisse", "1"],
            svec!["3", "Jane (Smith)", "2"],
        ],
    );

    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("newpoints")
        .arg(r#"if string.find(Name, 'DNE (2)', 1, true) then return 0 elseif string.find(Name, 'Jane (Smith)', 1, true) then return 10 else return Points end"#)
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["No", "Name", "Points", "newpoints"],
        svec!["1", "DNE (2)", "1", "0"],
        svec!["2", "Eberhard Lisse", "1", "1"],
        svec!["3", "Jane (Smith)", "2", "10"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_string_find_special_characters_dots() {
    let wrk = Workdir::new("luau_string_find_dots");
    wrk.create(
        "data.csv",
        vec![
            svec!["email", "valid"],
            svec!["user@example.com", "yes"],
            svec!["test@testdotcom", "no"],
            svec!["admin@site.org", "yes"],
        ],
    );

    // Using plain text mode to find literal dots in email addresses
    let mut cmd = wrk.command("luau");
    cmd.arg("filter")
        .arg(r#"string.find(email, '.com', 1, true)"#)
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["email", "valid"], svec!["user@example.com", "yes"]];
    assert_eq!(got, expected);
}

#[test]
fn luau_string_find_special_characters_escaped_dots() {
    let wrk = Workdir::new("luau_string_find_escaped_dots");
    wrk.create(
        "data.csv",
        vec![
            svec!["text"],
            svec!["Version 1.0"],
            svec!["Version 2.5"],
            svec!["No version"],
        ],
    );

    // Using escaped dot to match literal dot in version numbers
    let mut cmd = wrk.command("luau");
    cmd.arg("filter")
        .arg(r#"string.find(text, '%d%.%d')"#)
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["text"], svec!["Version 1.0"], svec!["Version 2.5"]];
    assert_eq!(got, expected);
}

#[test]
fn luau_string_find_issue_3089() {
    // Reproducing the exact issue from GitHub issue #3089
    let wrk = Workdir::new("luau_issue_3089");
    wrk.create(
        "a.csv",
        vec![
            svec!["No", "Name", "Minutes", "Points"],
            svec!["1", "DNE (2)", "16", "1"],
            svec!["2", "Eberhard Lisse", "33", "1"],
        ],
    );

    // Test with escaped parentheses
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("newpoints")
        .arg(r#"if string.find(Name,'DNE %(2%)') then return 0 else return Points end"#)
        .arg("a.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["No", "Name", "Minutes", "Points", "newpoints"],
        svec!["1", "DNE (2)", "16", "1", "0"],
        svec!["2", "Eberhard Lisse", "33", "1", "1"],
    ];
    assert_eq!(got, expected);

    // Test with plain text mode
    let mut cmd_2 = wrk.command("luau");
    cmd_2
        .arg("map")
        .arg("newpoints")
        .arg(r#"if string.find(Name,'DNE (2)', 1, true) then return 0 else return Points end"#)
        .arg("a.csv");

    let got2: Vec<Vec<String>> = wrk.read_stdout(&mut cmd_2);
    assert_eq!(got2, expected);
}

#[test]
fn luau_map_remap_does_not_overwrite_input_globals() {
    // regression: in --remap, headers gets new column names appended.
    // The MAIN script must still see input column globals (`a`) populated,
    // not overwritten with empty strings via the appended header iteration.
    let wrk = Workdir::new("luau_remap_globals");
    wrk.create("data.csv", vec![svec!["a", "b"], svec!["1", "2"]]);
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("a,doubled")
        .arg("--remap")
        .arg("{a, tonumber(b) * 2}")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["a", "doubled"], svec!["1", "4"]];
    assert_eq!(got, expected);
}

#[test]
fn luau_qsv_loadcsv_headers_table_one_indexed() {
    // regression: qsv_loadcsv returns headers as a 1-indexed table per Lua convention.
    let wrk = Workdir::new("luau_loadcsv_oneindex");
    wrk.create("data.csv", vec![svec!["k"], svec!["x"]]);
    wrk.create(
        "lookup.csv",
        vec![svec!["k", "v1", "v2"], svec!["x", "1", "2"]],
    );
    wrk.create_from_string(
        "test.LUAU",
        r#"
BEGIN {
    headers = qsv_loadcsv("t", "lookup.csv", "k");
}!

return headers[1] .. "/" .. headers[2] .. "/" .. headers[3];
"#,
    );
    let mut cmd = wrk.command("luau");
    cmd.arg("map").arg("h").arg("test.LUAU").arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["k", "h"], svec!["x", "k/v1/v2"]]);
}

#[test]
fn luau_random_access_lastrow_no_headers() {
    // regression: in random-access mode with --no-headers, _LASTROW had a stray
    // +1 adjustment that made it 1 too high. _LASTROW should equal _ROWCOUNT - 1.
    let wrk = Workdir::new("luau_lastrow_noheaders");
    wrk.create_from_string("data.csv", "1\n2\n3\n");
    let mut idx_cmd = wrk.command("index");
    idx_cmd.arg("data.csv");
    wrk.assert_success(&mut idx_cmd);

    // Use map mode and put _LASTROW / _ROWCOUNT directly into the captured stdout
    // via the new column. _INDEX = _LASTROW seeks to last row; setting _INDEX = -1
    // exits after the single read. With the buggy +1, the asserted values would be
    // 3 and 4 instead of 2 and 3.
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("rowinfo")
        .arg("--no-headers")
        .arg(
            r#"BEGIN { _INDEX = _LASTROW }! _INDEX = -1; return tostring(_LASTROW) .. "/" .. tostring(_ROWCOUNT)"#,
        )
        .arg("data.csv");
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    // only the row at _LASTROW (index 2, value "3") is processed before _INDEX = -1
    assert_eq!(got, vec![svec!["3", "2/3"]]);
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
fn luau_autoindex_sniff_preamble_does_not_index_the_skipped_view() {
    // qsv_autoindex() must index the file as stored, which runs without the env var trust.
    // A detected preamble makes it ragged, so no index is written (not even a partial one),
    // and random access mode, which needs one, fails.
    let wrk = Workdir::new("luau_autoindex_sniff_preamble_does_not_index_the_skipped_view");
    wrk.create_from_string("p.csv", &preamble_csv());
    let mut cmd = wrk.command("luau");
    cmd.env("QSV_SNIFF_PREAMBLE", "1").args([
        "map",
        "ok",
        "--begin",
        "qsv_autoindex()",
        "_INDEX = -1; return 1",
        "p.csv",
    ]);
    wrk.assert_err(&mut cmd);
    assert!(!wrk.path("p.csv.idx").exists());
}

fn luau_review_data(wrk: &Workdir) {
    wrk.create(
        "data.csv",
        vec![
            svec!["a", "b"],
            svec!["1", "x"],
            svec!["2", "y"],
            svec!["3", "z"],
            svec!["4", "w"],
        ],
    );
}

#[test]
fn luau_filter_error_does_not_keep_later_rows() {
    // regression: an error on one row used to make filter keep EVERY later row
    let wrk = Workdir::new("luau_filter_error_later_rows");
    luau_review_data(&wrk);
    let mut cmd = wrk.command("luau");
    cmd.arg("filter")
        .arg(r#"if a == "1" then error("boom") end; return tonumber(a) > 2"#)
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_error(&mut cmd);
    let expected = vec![
        svec!["a", "b"],
        svec!["1", "x"], // the errored row is kept
        svec!["3", "z"],
        svec!["4", "w"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_insertrecord_pads_to_output_width_with_two_new_columns() {
    // regression: insertrecord padded to the INPUT width, not the output width
    let wrk = Workdir::new("luau_insertrecord_pad_two_cols");
    luau_review_data(&wrk);
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("c,d")
        .arg(r#"if a == "1" then qsv_insertrecord("p") end; return {1, 2}"#)
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["a", "b", "c", "d"],
        svec!["1", "x", "1", "2"],
        svec!["p", "", "", ""],
        svec!["2", "y", "1", "2"],
        svec!["3", "z", "1", "2"],
        svec!["4", "w", "1", "2"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_insertrecord_truncates_to_output_width() {
    // regression: the truncation check let one excess value through
    let wrk = Workdir::new("luau_insertrecord_truncate");
    luau_review_data(&wrk);
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("c,d")
        .arg("--begin")
        .arg(r#"qsv_insertrecord("p", "q", "r", "s", "t", "u")"#)
        .arg("return {1, 2}")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got[0], svec!["a", "b", "c", "d"]);
    assert_eq!(got[1], svec!["p", "q", "r", "s"]);
    assert_eq!(got.len(), 6);
}

#[test]
fn luau_filter_begin_insertrecord() {
    let wrk = Workdir::new("luau_filter_begin_insertrecord");
    luau_review_data(&wrk);
    let mut cmd = wrk.command("luau");
    cmd.arg("filter")
        .arg("--begin")
        .arg(r#"qsv_insertrecord("p", "q", "r")"#)
        .arg(r#"return a == "4""#)
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["a", "b"], svec!["p", "q"], svec!["4", "w"]];
    assert_eq!(got, expected);
}

#[test]
fn luau_insertrecord_no_headers() {
    let wrk = Workdir::new("luau_insertrecord_no_headers");
    luau_review_data(&wrk);
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("c")
        .arg("--no-headers")
        .arg("--begin")
        .arg(r#"qsv_insertrecord("p")"#)
        .arg("return 1")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got[0], svec!["p", "", ""]);
    assert_eq!(got[1], svec!["a", "b", "1"]);
}

#[test]
fn luau_insertrecord_stringifies_numbers_and_booleans() {
    // regression: non-string values were inserted as empty fields
    let wrk = Workdir::new("luau_insertrecord_stringify");
    luau_review_data(&wrk);
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("c")
        .arg("--end")
        .arg("qsv_insertrecord(42, 2.5, true)")
        .arg("return 1")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got.last().unwrap(), &svec!["42", "2.5", "true"]);
}

#[test]
fn luau_map_remap_scalar_return() {
    // regression: --remap only dropped the input columns for table returns
    let wrk = Workdir::new("luau_map_remap_scalar");
    luau_review_data(&wrk);
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("c")
        .arg("--remap")
        .arg("return a * 2")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![svec!["c"], svec!["2"], svec!["4"], svec!["6"], svec!["8"]];
    assert_eq!(got, expected);
}

#[test]
fn luau_end_error_exits_nonzero() {
    // regression: an END script error used to exit 0
    let wrk = Workdir::new("luau_end_error_exit");
    luau_review_data(&wrk);
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("c")
        .arg("--end")
        .arg("return nosuch.x")
        .arg("return 1")
        .arg("data.csv");

    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(stderr.contains("END error"), "stderr: {stderr}");
}

#[test]
fn luau_end_output_shown_with_progressbar() {
    // regression: END output was suppressed whenever --progressbar was on
    let wrk = Workdir::new("luau_end_output_progressbar");
    luau_review_data(&wrk);
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("c")
        .arg("--progressbar")
        .arg("--end")
        .arg(r#"return "TOTAL=" .. tot"#)
        .arg("tot = (tot or 0) + a; return tot")
        .arg("data.csv");

    let stderr = wrk.stderr_on_success(&mut cmd);
    assert!(stderr.contains("TOTAL=10"), "stderr: {stderr}");
}

#[test]
fn luau_map_return_substring_in_column_name() {
    // regression: a column named "returns" suppressed the implicit `return`
    let wrk = Workdir::new("luau_return_substring");
    wrk.create("data.csv", vec![svec!["returns"], svec!["5"]]);
    let mut cmd = wrk.command("luau");
    cmd.arg("map").arg("c").arg("returns * 2").arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["returns", "c"], svec!["5", "10"]]);
}

#[test]
fn luau_index_substring_in_column_name_stays_sequential() {
    // regression: a PRICE_INDEX column switched on RANDOM ACCESS MODE
    let wrk = Workdir::new("luau_index_substring");
    wrk.create("data.csv", vec![svec!["PRICE_INDEX"], svec!["5"]]);
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("c")
        .arg("return PRICE_INDEX * 2")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, vec![svec!["PRICE_INDEX", "c"], svec!["5", "10"]]);
}

#[test]
fn luau_require_date_keeps_existing_date_lua() {
    // regression: an existing ./date.lua was overwritten, then deleted
    let wrk = Workdir::new("luau_require_date_existing");
    luau_review_data(&wrk);
    wrk.create_from_string("date.lua", "return {mine = true}\n");
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("c")
        .arg(r#"local date = require "./date"; return tostring(date.mine)"#)
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got[1], svec!["1", "x", "true"]);
    assert_eq!(
        wrk.read_to_string("date.lua").unwrap(),
        "return {mine = true}\n"
    );
}

#[test]
fn luau_require_date_removed_after_failed_run() {
    // regression: the bundled date.lua was left behind when the run failed
    let wrk = Workdir::new("luau_require_date_failed_run");
    luau_review_data(&wrk);
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("c")
        .arg("--begin")
        .arg(r#"error("fail")"#)
        .arg(r#"local date = require "./date"; return 1"#)
        .arg("data.csv");

    wrk.assert_err(&mut cmd);
    assert!(!wrk.path("date.lua").exists());
}

#[test]
fn luau_insertrecord_no_headers_unnamed_columns() {
    // headerless map with unnamed table columns: the mapped row sets the insert width
    let wrk = Workdir::new("luau_insertrecord_no_headers_unnamed");
    wrk.create("data.csv", vec![svec!["a", "13"], svec!["b", "24"]]);
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg(r#"if col[1] == "a" then qsv_insertrecord("p") end; return {1, 2}"#)
        .arg("--no-headers")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["a", "13", "1", "2"],
        svec!["p", "", "", ""],
        svec!["b", "24", "1", "2"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_filter_error_does_not_keep_later_rows_random_access() {
    let wrk = Workdir::new("luau_filter_error_later_rows_ra");
    wrk.create_indexed(
        "data.csv",
        vec![
            svec!["a", "b"],
            svec!["1", "x"],
            svec!["2", "y"],
            svec!["3", "z"],
            svec!["4", "w"],
        ],
    );
    let mut cmd = wrk.command("luau");
    cmd.arg("filter")
        .arg(
            r#"local keep = tonumber(a) > 2
_INDEX = _INDEX + 1
if a == "1" then error("boom") end
return keep"#,
        )
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_error(&mut cmd);
    let expected = vec![
        svec!["a", "b"],
        svec!["1", "x"],
        svec!["3", "z"],
        svec!["4", "w"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn luau_end_error_exits_nonzero_random_access() {
    let wrk = Workdir::new("luau_end_error_exit_ra");
    wrk.create_indexed(
        "data.csv",
        vec![svec!["a", "b"], svec!["1", "x"], svec!["2", "y"]],
    );
    let mut cmd = wrk.command("luau");
    cmd.arg("map")
        .arg("c")
        .arg("--end")
        .arg("return nosuch.x")
        .arg("_INDEX = _INDEX + 1; return 1")
        .arg("data.csv");

    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(stderr.contains("END error"), "stderr: {stderr}");
}
