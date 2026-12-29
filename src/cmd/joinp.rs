pub(crate) static USAGE: &str = r#"
Joins two sets of CSV data on the specified columns using the Polars engine.

The default join operation is an 'inner' join. This corresponds to the
intersection of rows on the keys specified.

Unlike the join command, joinp can process files larger than RAM, is multithreaded,
has join key validation, a maintain row order option, pre-join filtering, supports
non-equi & asof joins and its output columns can be coalesced (no duplicate columns).

Returns the shape of the join result (number of rows, number of columns) to stderr.

For examples, see https://github.com/dathere/qsv/blob/master/tests/test_joinp.rs.
See also https://github.com/dathere/qsv/wiki/Joins-and-Set-Ops#joinp

Usage:
    qsv joinp [options] <columns1> <input1> <columns2> <input2>
    qsv joinp --cross [--validate <arg>] <input1> <input2> [--decimal-comma] [--delimiter <arg>] [--output <file>]
    qsv joinp --non-equi <expr> <input1> <input2> [options] [--output <file>]
    qsv joinp --help

joinp arguments:
    Both <input1> aka <left> & <input2> aka <right> files need to have headers.
    Stdin is not supported. JSONL/NDJSON (.jsonl/.ndjson) inputs are refused: convert them
    with `qsv jsonl` first, or join them in sqlp with the read_ndjson() table function.

    The columns arguments specify the columns to join for each input. Columns are
    referenced by name. Specify multiple columns by separating them with a comma.
    Both <columns1> and <columns2> must specify exactly the same number of columns.

    Note that <input1> is the left CSV data set and <input2> is the right CSV data set.

joinp options:
    --left                 Do a 'left outer' join. This returns all rows in
                           first CSV data set, including rows with no
                           corresponding row in the second data set. When no
                           corresponding row exists, it is padded out with
                           empty fields.
    --left-anti            This returns only the rows in the first CSV data set
                           that do not have a corresponding row in the second
                           data set. The output schema is the same as the
                           first dataset.
    --left-semi            This returns only the rows in the first CSV data set
                           that have a corresponding row in the second data set.
                           The output schema is the same as the first data set.
    --right                Do a 'right outer' join. This returns all rows in
                           second CSV data set, including rows with no
                           corresponding row in the first data set. When no
                           corresponding row exists, it is padded out with
                           empty fields. (This is the reverse of 'outer left'.)
    --right-anti           This returns only the rows in the second CSV data set
                           that do not have a corresponding row in the first
                           data set. The output schema is the same as the
                           second dataset.
    --right-semi           This returns only the rows in the second CSV data set
                           that have a corresponding row in the first data set.
                           The output schema is the same as the second data set.
    --full                 Do a 'full outer' join. This returns all rows in
                           both data sets with matching records joined. If
                           there is no match, the missing side will be padded
                           out with empty fields.
    --cross                USE WITH CAUTION.
                           This returns the cartesian product of the CSV
                           data sets given. The number of rows return is
                           equal to N * M, where N and M correspond to the
                           number of rows in the given data sets, respectively.
                           The columns1 and columns2 arguments are ignored.
    --non-equi <expr>      Do a non-equi join. The given expression is evaluated
                           for each row in the left dataset and can refer to columns
                           in the left and right dataset. If the expression evaluates
                           to true, the row is joined with the corresponding row in
                           the right dataset.
                           The expression is a valid Polars SQL where clause, with each
                           column name followed by "_left" or "_right" suffixes to indicate
                           which data set the column belongs to.
                           (e.g. "salary_left >= min_salary_right AND \
                                  salary_left <= max_salary_right AND \
                                  experience_left >= min_exp_right")

    --coalesce             Force the join to coalesce columns with the same name.
                           For inner joins, this is not necessary as the join
                           columns are automatically coalesced.

    --filter-left <arg>    Filter the left CSV data set by the given Polars SQL
                           expression BEFORE the join. Only rows that evaluates
                           to true are used in the join.
    --filter-right <arg>   Filter the right CSV data set by the given Polars SQL
                           expression BEFORE the join. Only rows that evaluates
                           to true are used in the join.
    --validate <arg>       Validate the join keys BEFORE performing the join.
                           Valid values are:
                             none - No validation is performed.
                             onetomany - join keys are unique in the left data set.
                             manytoone - join keys are unique in the right data set.
                             onetoone - join keys are unique in both left & right data sets.
                           [default: none]

                            JOIN OPTIONS:
    --maintain-order <arg>  Which row order to preserve, if any. Valid values are:
                              none, left, right, left_right, right_left
                            Defaults to "none", which lets the engine emit rows in
                            whatever order it finishes them - faster on large joins,
                            but the output is NOT reproducible: the same invocation
                            can return the same rows in a different order each run.
                            "left" orders by the left row only, so when one left row
                            matches several right rows those matches are tied and
                            their relative order is still unspecified. Use
                            "left_right" (or "right_left") for a fully deterministic,
                            byte-repeatable order.
                            Only inner, left, right and full joins can maintain order;
                            cross, non-equi and asof joins ignore this option.
                            [default: none]
    --nulls                When set, unquoted empty fields are read as null (so
                           they are written as the --null-value string), and in
                           the standard joins, empty join keys match each other.
                           Otherwise, rows with an empty key never match there
                           (outer joins keep them, unmatched). The key matching
                           doesn't apply to cross, non-equi or asof joins.
    --streaming            Write the join result as it is computed, batch by batch, instead
                           of collecting the whole result in memory first. Use this when the
                           result is too big for memory: it uses less memory but is slower.
                           An --output file is written beside its target and only moved into
                           place if the join succeeds; overwriting an existing file copies the
                           result into it, so it keeps its owner, group, mode and links, and
                           briefly needs disk space for two copies.
                           On stdout, rows are sent as they are computed, so a join that fails
                           part-way leaves its output cut short; check the exit code.

                           POLARS CSV PARSING OPTIONS:
    --try-parsedates       When set, will attempt to parse the columns as dates.
                           If the parse fails, columns remain as strings.
                           This is useful when the join keys are formatted as 
                           dates with differing date formats, as the date formats
                           will be normalized. Polars reads slash, dash and dot
                           dates as day-first, so 01/05/2024 becomes 2024-05-01.
                           Note that this will be automatically enabled when using
                           asof joins, which read such dates differently (see the
                           asof option below).
    --infer-len <arg>      The number of rows to scan when inferring the schema of the CSV.
                           Set to 0 to do a full table scan (warning: very slow).
                           Only used when --cache-schema is 0 or 1 and no cached schema exists or
                           when --infer-len is 0.
                           [default: 10000]
    --cache-schema <arg>   Create and cache Polars schema JSON files.
                           Ignored when --infer-len is 0.
                           ‎ -2: treat all columns as String. A Polars schema file is created & cached.
                           ‎ -1: treat all columns as String. No Polars schema file is created.
                           ‎  0: do not cache Polars schema. Uses --infer-len to infer schema.
                           ‎  1: cache Polars schema with the following behavior:
                                * If schema file exists and is newer than input: use cached schema
                                * If schema file missing/outdated and stats cache exists: 
                                  derive schema from stats and cache it
                                * If no schema or stats cache: infer schema using --infer-len 
                                  and cache the result
                                Schema files use the same name as input with .pschema.json extension
                                (e.g., data.csv -> data.csv.pschema.json).
                           ‎NOTE: If the input files have pschema.json files that are newer or created
                           at the same time as the input files, they will be used to inform the join
                           operation regardless of the value of --cache-schema unless --infer-len is 0.
                           [default: 0]
    --no-optimizations     Disable non-default join optimizations. This will make joins slower.
                           Only use this when you get join errors.                           
    --ignore-errors        Read CSV values that can't be parsed as their column's type
                           as empty (null) instead of failing. Their rows are kept, and
                           in the standard joins, a null join key, like an empty one,
                           matches only with --nulls. If not set, the join will fail.
                           To get more detailed error messages, set the environment variable
                           POLARS_BACKTRACE_IN_ERR=1 before running the join.
    --decimal-comma        Use comma as the decimal separator when parsing & writing CSVs.
                           Otherwise, use period as the decimal separator.
                           Note that you'll need to set --delimiter to an alternate delimiter
                           other than the default comma if you are using this option.

                           ASOF JOIN OPTIONS:
    --asof                 Do an 'asof' join. This is similar to a left inner
                           join, except we match on nearest key rather than
                           equal keys (see --allow-exact-matches).
                           Particularly useful for time series data.
                           Note that both CSV data sets will be SORTED on the join columns
                           by default, unless --no-sort is set.
                           Dates in the join columns are parsed. As in
                           the rest of qsv, 01/05/2024 is read month-first (January 5),
                           or day-first if QSV_PREFER_DMY is set. If a day over 12 in
                           either file shows the dates are in the other order, that
                           order is used for both files. If a column has both dates
                           and datetimes, its dates are read as midnight. Without QSV_PREFER_DMY, other
                           columns with such dates are kept as written.
    --no-sort              Do not sort the CSV data sets on the join columns by default.
                           Note that asof joins REQUIRE the join keys to be sorted,
                           so this option should only be used as a performance optimization
                           when you know the CSV join keys are already sorted.
                           If the CSV join keys are not sorted, the asof join will fail or
                           return incorrect results.
    --left-by <arg>        Do an 'asof_by' join - a special implementation of the asof
                           join that searches for the nearest keys within a subgroup
                           set by the asof_by columns. This specifies the column/s for
                           the left CSV. Columns are referenced by name. Specify
                           multiple columns by separating them with a comma.
                           Must be used with --right-by.
    --right-by <arg>       Do an 'asof_by' join. This specifies the column/s for
                           the right CSV, in the same order as --left-by.
                           They are left out of the output, as they have the
                           same values as the left CSV's subgroup columns.
    --strategy <arg>       The strategy to use for the asof join:
                             backward - For each row in the first CSV data set,
                                        we find the last row in the second data set
                                        whose key is less than the key in the first
                                        data set (or <= with --allow-exact-matches).
                             forward -  For each row in the first CSV data set,
                                        we find the first row in the second data set
                                        whose key is greater than the key in the
                                        first data set (or >= with --allow-exact-matches).
                             nearest -  selects the last row in the second data set
                                        whose value is nearest to the value in the
                                        first data set.
                           [default: backward]
    --tolerance <arg>      The maximum distance between a key and its match, for
                           any strategy. Rows with no match that close are kept,
                           with empty fields for the second data set.
                           For numeric keys, it is a positive integer: the largest
                           difference between the two keys.
                           For date, datetime and time keys, use a duration:
                                1w - 1 week
                                1d - 1 day
                                1h - 1 hour
                                1m - 1 minute
                                1s - 1 second
                                1ms - 1 millisecond
                                1us - 1 microsecond
                                1ns - 1 nanosecond
                             Or combine them: "3d12h4m25s" # 3 days, 12 hours,
                             4 minutes, and 25 seconds
                             Months, quarters and years are not supported, as their
                             lengths vary. With date keys, only whole days count.
   -X, --allow-exact-matches  When set, the asof join will allow exact matches.
                              (i.e. less-than-or-equal-to or greater-than-or-equal-to)
                              Otherwise, the asof join will only allow nearest matches
                              (strictly less-than or greater-than) by default.

                             OUTPUT FORMAT OPTIONS:
   --sql-filter <SQL>        The SQL expression to apply against the join result.
                             Used to select columns and filter rows AFTER running the join.
                             Be sure to select from the "join_result" table when formulating
                             the SQL expression.
                             (e.g. "select c1, c2 as colname from join_result where c2 > 20")
   --datetime-format <fmt>   The datetime format to use writing datetimes.
                             See https://docs.rs/chrono/latest/chrono/format/strftime/index.html
                             for the list of valid format specifiers.
   --date-format <fmt>       The date format to use writing dates.
   --time-format <fmt>       The time format to use writing times.
   --float-precision <arg>   The number of digits of precision to use when writing floats.
                             (default: 6)
   --null-value <arg>        The string to use when writing null values.
                             (default: <empty string>)

                             JOIN KEY TRANSFORMATION OPTIONS:
                             Note that transformations are applied to TEMPORARY
                             join key columns. The original columns are not modified
                             and the TEMPORARY columns are removed after the join.

-i, --ignore-case            When set, joins are done case insensitively.
-z, --ignore-leading-zeros   When set, joins are done ignoring leading zeros.
                             Note that this is only applied to the join keys for
                             both numeric and string columns. Also note that
                             Polars will automatically remove leading zeros from
                             numeric columns when it infers the schema.
                             To force the schema to be all String types,
                             set --cache-schema to -1 or -2.
-N, --norm-unicode <arg>     When set, join keys are Unicode normalized.
                             Valid values are:
                               nfc - Normalization Form C
                               nfd - Normalization Form D
                               nfkc - Normalization Form KC
                               nfkd - Normalization Form KD
                               none - No normalization is performed.
                             [default: none]

Common options:
    -h, --help             Display this message
    -o, --output <file>    Write output to <file> instead of stdout.
    -d, --delimiter <arg>  The field delimiter for reading/writing CSV data.
                           Must be a single character. (default: ,)
    -q, --quiet            Do not return join shape to stderr.
"#;

use std::{
    env,
    fs::File,
    io::{self, Write},
    mem::swap,
    num::NonZeroUsize,
    path::{Path, PathBuf},
    str,
};

use polars::prelude::*;
use serde::Deserialize;
use tempfile::tempdir;

use crate::{
    CliResult,
    cmd::sqlp::{
        STREAM_BATCH_ROWS, SharedOutput, StreamWriter, compress_output_if_needed, is_jsonl_path,
        open_staged_output, sink_to,
    },
    config::Delimiter,
    util,
    util::get_stats_records,
};

#[derive(Deserialize)]
struct Args {
    arg_columns1:              String,
    arg_input1:                String,
    arg_columns2:              String,
    arg_input2:                String,
    flag_left:                 bool,
    flag_left_anti:            bool,
    flag_left_semi:            bool,
    flag_right:                bool,
    flag_right_anti:           bool,
    flag_right_semi:           bool,
    flag_full:                 bool,
    flag_cross:                bool,
    flag_non_equi:             Option<String>,
    flag_coalesce:             bool,
    flag_filter_left:          Option<String>,
    flag_filter_right:         Option<String>,
    flag_validate:             Option<String>,
    flag_maintain_order:       Option<String>,
    flag_nulls:                bool,
    flag_streaming:            bool,
    flag_try_parsedates:       bool,
    flag_decimal_comma:        bool,
    flag_infer_len:            usize,
    flag_cache_schema:         i8,
    flag_no_optimizations:     bool,
    flag_ignore_errors:        bool,
    flag_asof:                 bool,
    flag_no_sort:              bool,
    flag_left_by:              Option<String>,
    flag_right_by:             Option<String>,
    flag_strategy:             Option<String>,
    flag_tolerance:            Option<String>,
    flag_allow_exact_matches:  bool,
    flag_sql_filter:           Option<String>,
    flag_datetime_format:      Option<String>,
    flag_date_format:          Option<String>,
    flag_time_format:          Option<String>,
    flag_float_precision:      Option<usize>,
    flag_null_value:           String,
    flag_output:               Option<String>,
    flag_delimiter:            Option<Delimiter>,
    flag_quiet:                bool,
    flag_ignore_case:          bool,
    flag_ignore_leading_zeros: bool,
    flag_norm_unicode:         Option<String>,
}

// IMPORTANT: This must be kept in sync with the default value
// of the --infer-len option in the USAGE string above.
const DEFAULT_INFER_LEN: usize = 10000;

#[derive(PartialEq, Eq)]
enum SpecialJoin {
    NonEqui(String),
    AsOfAutoSort,
    AsOfNoSort,
    None,
}

/// Rewrites `--left_by` and `--right_by`, as these options were spelled up to 30.0.0, to
/// `--left-by` and `--right-by`. docopt can't do this: it looks up `flag_left_by` as `--left-by`,
/// so the value of an option declared with an underscore never reaches `Args`.
fn hyphenate_by_flags(argv: &[&str]) -> Vec<String> {
    let mut options_ended = false;
    argv.iter()
        .map(|arg| {
            options_ended |= *arg == "--";
            let (flag, value) = arg.split_at(arg.find('=').unwrap_or(arg.len()));
            if !options_ended && matches!(flag, "--left_by" | "--right_by") {
                format!("{}{value}", flag.replace('_', "-"))
            } else {
                (*arg).to_string()
            }
        })
        .collect()
}

pub fn run(argv: &[&str]) -> CliResult<()> {
    let argv = hyphenate_by_flags(argv);
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let mut args: Args = util::get_args(USAGE, &argv)?;

    // always try to parse dates when its an asof join
    // just in case the user doesn't specify it
    // and they're using date/time/datetime columns
    if args.flag_asof {
        args.flag_try_parsedates = true;
    }

    let tmpdir = tempdir()?;
    let join = args.new_join(&tmpdir)?;

    let flag_validate = args
        .flag_validate
        .unwrap_or_else(|| "none".to_string())
        .to_lowercase();
    let validation = match flag_validate.as_str() {
        // no unique checks
        "none" => JoinValidation::ManyToMany,
        // join keys are unique in the left data set
        "onetomany" => JoinValidation::OneToMany,
        // join keys are unique in the right data set
        "manytoone" => JoinValidation::ManyToOne,
        // join keys are unique in both left & right data sets
        "onetoone" => JoinValidation::OneToOne,
        s => return fail_incorrectusage_clierror!("Invalid join validation: {s}"),
    };

    let flag_maintain_order = args
        .flag_maintain_order
        .unwrap_or_else(|| "none".to_string())
        .to_lowercase();
    let maintain_order = match flag_maintain_order.as_str() {
        "none" => MaintainOrderJoin::None,
        "left" => MaintainOrderJoin::Left,
        "right" => MaintainOrderJoin::Right,
        "left_right" => MaintainOrderJoin::LeftRight,
        "right_left" => MaintainOrderJoin::RightLeft,
        s => return fail_incorrectusage_clierror!("Invalid maintain order option: {s}"),
    };

    let flag_norm_unicode = args
        .flag_norm_unicode
        .unwrap_or_else(|| "none".to_string())
        .to_lowercase();
    let normalization_form = match flag_norm_unicode.as_str() {
        "nfc" => Some(UnicodeForm::NFC),
        "nfd" => Some(UnicodeForm::NFD),
        "nfkc" => Some(UnicodeForm::NFKC),
        "nfkd" => Some(UnicodeForm::NFKD),
        "none" => None,
        s => return fail_incorrectusage_clierror!("Invalid normalization form: {s}"),
    };

    let join_shape: (usize, usize) = match (
        args.flag_left,
        args.flag_left_anti,
        args.flag_left_semi,
        args.flag_right,
        args.flag_right_anti,
        args.flag_right_semi,
        args.flag_full,
        args.flag_cross,
        args.flag_asof,
        args.flag_non_equi.is_some(),
    ) {
        // default inner join
        (false, false, false, false, false, false, false, false, false, false) => join.run(
            JoinType::Inner,
            validation,
            maintain_order,
            SpecialJoin::None,
            normalization_form.as_ref(),
        ),
        // left join
        (true, false, false, false, false, false, false, false, false, false) => join.run(
            JoinType::Left,
            validation,
            maintain_order,
            SpecialJoin::None,
            normalization_form.as_ref(),
        ),
        // left anti join
        (false, true, false, false, false, false, false, false, false, false) => join.run(
            JoinType::Anti,
            validation,
            maintain_order,
            SpecialJoin::None,
            normalization_form.as_ref(),
        ),
        // left semi join
        (false, false, true, false, false, false, false, false, false, false) => join.run(
            JoinType::Semi,
            validation,
            maintain_order,
            SpecialJoin::None,
            normalization_form.as_ref(),
        ),
        // right join
        (false, false, false, true, false, false, false, false, false, false) => join.run(
            JoinType::Right,
            validation,
            maintain_order,
            SpecialJoin::None,
            normalization_form.as_ref(),
        ),
        // right anti join
        // swap left and right data sets and run left anti join
        // NOTE: after this swap the `left_*` fields of JoinStruct hold what was
        // originally the right dataset. The field names are not renamed, so the
        // underlying run() below is operating on inverted semantics.
        (false, false, false, false, true, false, false, false, false, false) => {
            let mut swapped_join = join;
            swap(&mut swapped_join.left_lf, &mut swapped_join.right_lf);
            swap(&mut swapped_join.left_sel, &mut swapped_join.right_sel);
            swapped_join.run(
                JoinType::Anti,
                validation,
                maintain_order,
                SpecialJoin::None,
                normalization_form.as_ref(),
            )
        },
        // right semi join
        // swap left and right data sets and run left semi join
        // (see NOTE above about inverted field names after the swap)
        (false, false, false, false, false, true, false, false, false, false) => {
            let mut swapped_join = join;
            swap(&mut swapped_join.left_lf, &mut swapped_join.right_lf);
            swap(&mut swapped_join.left_sel, &mut swapped_join.right_sel);
            swapped_join.run(
                JoinType::Semi,
                validation,
                maintain_order,
                SpecialJoin::None,
                normalization_form.as_ref(),
            )
        },
        // full join
        (false, false, false, false, false, false, true, false, false, false) => join.run(
            JoinType::Full,
            validation,
            maintain_order,
            SpecialJoin::None,
            normalization_form.as_ref(),
        ),
        // cross join
        (false, false, false, false, false, false, false, true, false, false) => join.run(
            JoinType::Cross,
            validation,
            MaintainOrderJoin::None,
            SpecialJoin::None,
            normalization_form.as_ref(),
        ),

        // as of join
        (false, false, false, false, false, false, false, false, true, false) => {
            // safety: flag_strategy is always is_some() as it has a default value
            let flag_strategy = args.flag_strategy.as_ref().unwrap().to_lowercase();
            let strategy = match flag_strategy.as_str() {
                "backward" => AsofStrategy::Backward,
                "forward" => AsofStrategy::Forward,
                "nearest" => AsofStrategy::Nearest,
                s => return fail_incorrectusage_clierror!("Invalid asof strategy: {}", s),
            };

            let mut asof_options = AsOfOptions {
                strategy,
                allow_eq: args.flag_allow_exact_matches,
                ..Default::default()
            };

            if let Some(ref tolerance) = args.flag_tolerance {
                // A positive integer is a distance in the key's own units.
                // Otherwise, it is a duration (e.g. 1h30m).
                if let Ok(numeric_tolerance) =
                    atoi_simd::parse_pos::<u64, false>(tolerance.as_bytes())
                {
                    asof_options.tolerance = Some(numeric_tolerance.into());
                } else {
                    asof_options.tolerance_str = Some(tolerance.into());
                }
            }
            if args.flag_left_by.is_some() != args.flag_right_by.is_some() {
                return fail_incorrectusage_clierror!(
                    "--left-by and --right-by must be used together."
                );
            }
            if let Some(left_by) = args.flag_left_by {
                asof_options.left_by = Some(left_by.split(',').map(PlSmallStr::from_str).collect());
            }
            if let Some(right_by) = args.flag_right_by {
                asof_options.right_by =
                    Some(right_by.split(',').map(PlSmallStr::from_str).collect());
            }
            join.run(
                JoinType::AsOf(Box::new(asof_options)),
                validation,
                MaintainOrderJoin::None,
                if args.flag_no_sort {
                    SpecialJoin::AsOfNoSort
                } else {
                    SpecialJoin::AsOfAutoSort
                },
                normalization_form.as_ref(),
            )
        },

        // non-equi join
        (false, false, false, false, false, false, false, false, false, true) => {
            // JoinType::Inner is just a placeholder value to satisfy the compiler
            // as this is a non-equi join
            join.run(
                JoinType::Inner,
                validation,
                maintain_order,
                SpecialJoin::NonEqui(args.flag_non_equi.unwrap()),
                normalization_form.as_ref(),
            )
        },
        _ => fail_incorrectusage_clierror!("Please pick exactly one join operation."),
    }?;

    if !args.flag_quiet {
        eprintln!("{join_shape:?}");
    }

    Ok(())
}

struct JoinStruct {
    left_lf:              LazyFrame,
    left_sel:             String,
    right_lf:             LazyFrame,
    right_sel:            String,
    output:               Option<String>,
    delim:                u8,
    coalesce:             bool,
    streaming:            bool,
    no_optimizations:     bool,
    sql_filter:           Option<String>,
    datetime_format:      Option<String>,
    date_format:          Option<String>,
    time_format:          Option<String>,
    float_precision:      Option<usize>,
    null_value:           String,
    decimal_comma:        bool,
    ignore_case:          bool,
    ignore_leading_zeros: bool,
    nulls:                bool,
}

impl JoinStruct {
    fn run(
        mut self,
        jointype: JoinType,
        validation: JoinValidation,
        maintain_order: MaintainOrderJoin,
        special_join: SpecialJoin,
        normalization_form: Option<&UnicodeForm>,
    ) -> CliResult<(usize, usize)> {
        // Split the raw column-name lists once — we use them both for building join
        // expressions and (when transformations are enabled) for deriving temp column
        // names. We intentionally avoid round-tripping column names through Expr::to_string()
        // since that format has changed across Polars versions.
        let left_col_names: Vec<&str> = self.left_sel.split(',').collect();
        let right_col_names: Vec<&str> = self.right_sel.split(',').collect();

        let mut left_selcols: Vec<Expr> = left_col_names
            .iter()
            .copied()
            .map(polars::lazy::dsl::col)
            .collect();
        let mut right_selcols: Vec<Expr> = right_col_names
            .iter()
            .copied()
            .map(polars::lazy::dsl::col)
            .collect();

        let equi_join = special_join == SpecialJoin::None && jointype != JoinType::Cross;
        // The columns to compare: the keys, or for keys typed differently in the two files, the
        // copies with their text in the file (see add_key_text)
        let left_schema = self.left_lf.collect_schema()?;
        let left_keys = key_sources(&left_col_names, &left_schema);
        let right_schema = self.right_lf.collect_schema()?;
        let right_keys = key_sources(&right_col_names, &right_schema);
        let mut left_text_keys: Vec<&str> = Vec::new();
        let mut right_text_keys: Vec<&str> = Vec::new();
        if equi_join {
            left_text_keys = left_keys
                .iter()
                .map(String::as_str)
                .filter(|n| left_schema.get(n) == Some(&DataType::String))
                .collect();
            right_text_keys = right_keys
                .iter()
                .map(String::as_str)
                .filter(|n| right_schema.get(n) == Some(&DataType::String))
                .collect();
        }

        // --nulls reads unquoted empty fields as null, but a quoted "" stays "". Make text keys
        // "" null too, so both spellings match. This runs before the key transformations, so
        // --ignore-leading-zeros still lets "0" and "000" match.
        if self.nulls {
            for (lf, keys) in [
                (&mut self.left_lf, &left_text_keys),
                (&mut self.right_lf, &right_text_keys),
            ] {
                if !keys.is_empty() {
                    let nulled: Vec<Expr> = keys
                        .iter()
                        .map(|k| {
                            when(col(*k).eq(lit("")))
                                .then(lit(NULL).cast(DataType::String))
                                .otherwise(col(*k))
                                .alias(*k)
                        })
                        .collect();
                    *lf = lf.clone().with_columns(nulled);
                }
            }
        }

        // Handle ignore_case, ignore_leading_zeros, and unicode normalization transformations
        let keys_transformed = if self.ignore_case
            || self.ignore_leading_zeros
            || normalization_form.is_some()
        {
            let transform_col = |col: Expr| {
                let mut transformed = col.cast(DataType::String);
                if self.ignore_leading_zeros {
                    // keep the last zero, so "000" becomes "0", not an empty key
                    transformed =
                        transformed
                            .str()
                            .replace_all(lit(r"(?s)^0+(.)"), lit("${1}"), false);
                }
                if self.ignore_case {
                    transformed = transformed.str().to_lowercase();
                }
                if let Some(form) = normalization_form {
                    transformed = transformed.str().normalize(form.clone());
                }
                transformed
            };

            // Apply transformations to one side: add `_qsv-<name>-transformed` columns
            // to the lazyframe in a single `with_columns` call (so we only clone the
            // LazyFrame once per side rather than once per join key) and return the
            // list of expressions pointing at those temp columns so the join runs
            // against them.
            let apply_side = |lf: &mut LazyFrame, names: &[&str], keys: &[String]| -> Vec<Expr> {
                let mut temp_columns = Vec::with_capacity(names.len());
                let mut temp_exprs = Vec::with_capacity(names.len());
                for (name, key) in names.iter().zip(keys) {
                    let temp_col_name = transformed_name(name);
                    temp_columns.push(
                        transform_col(polars::lazy::dsl::col(key.as_str())).alias(&temp_col_name),
                    );
                    temp_exprs.push(polars::lazy::dsl::col(temp_col_name));
                }
                *lf = lf.clone().with_columns(temp_columns);
                temp_exprs
            };

            left_selcols = apply_side(&mut self.left_lf, &left_col_names, &left_keys);
            right_selcols = apply_side(&mut self.right_lf, &right_col_names, &right_keys);

            true
        } else {
            false
        };

        // Polars panics on a duration tolerance when the key isn't temporal
        if let JoinType::AsOf(options) = &jointype
            && let Some(tolerance) = &options.tolerance_str
        {
            let key = if keys_transformed {
                format!("_qsv-{}-transformed", left_col_names[0])
            } else {
                left_col_names[0].to_string()
            };
            if let Some(dtype) = self.left_lf.collect_schema()?.get(&key)
                && !dtype.is_temporal()
            {
                return fail_incorrectusage_clierror!(
                    "--tolerance \"{tolerance}\" is not a positive integer, and a duration needs \
                     a date, datetime or time join key. \"{}\" is read as {dtype}.",
                    left_col_names[0]
                );
            }
        }

        // Without --nulls, empty text keys must not match each other (numeric empties are null
        // and never match). The key values are output and seen by --sql-filter, so rather than
        // change them, drop rows with an empty text key from the side whose unmatched rows aren't
        // output. A full join outputs both sides: its right-side empty-key rows are joined on
        // their own, matching nothing, and appended.
        let has_empty = |keys: &[&str]| {
            keys.iter()
                .map(|k| col(*k).eq(lit("")).fill_null(lit(false)))
                .reduce(|a, b| a.or(b))
        };
        let mut full_join_empty_right = None;
        if !self.nulls && equi_join {
            if jointype == JoinType::Right {
                if let Some(empty) = has_empty(&left_text_keys) {
                    self.left_lf = self.left_lf.filter(empty.not());
                }
            } else if let Some(empty) = has_empty(&right_text_keys) {
                if jointype == JoinType::Full {
                    full_join_empty_right = Some(self.right_lf.clone().filter(empty.clone()));
                }
                self.right_lf = self.right_lf.filter(empty.not());
            }
        }

        let left_selcols_len = left_selcols.len();
        let right_selcols_len = right_selcols.len();

        if left_selcols_len != right_selcols_len {
            return fail_incorrectusage_clierror!(
                "Both columns1 ({left_selcols:?}) and columns2 ({right_selcols:?}) must specify \
                 the same number of columns ({left_selcols_len } != {right_selcols_len})."
            );
        }

        let coalesce_flag = if self.coalesce {
            JoinCoalesce::CoalesceColumns
        } else {
            JoinCoalesce::JoinSpecific
        };

        // Resolve the output delimiter up front so we can validate the flag combination
        // BEFORE creating/truncating the output file.
        let out_delim = match self.output {
            Some(ref output_file) => tsvssv_delim(output_file, self.delim),
            None => self.delim,
        };

        if out_delim == b',' && self.decimal_comma {
            return fail_clierror!(
                "Using --decimal-comma with a comma separator is invalid, use --delimiter to set \
                 a different separator."
            );
        }

        // Shared by the collect and --streaming paths. It captures only the format fields, so
        // the join below can still move left_lf/right_lf out of self.
        let csv_writer = |w: SharedOutput| {
            CsvWriter::new(w)
                .include_header(true)
                .with_separator(out_delim)
                .with_datetime_format(self.datetime_format.clone().map(Into::into))
                .with_date_format(self.date_format.clone().map(Into::into))
                .with_time_format(self.time_format.clone().map(Into::into))
                .with_float_precision(self.float_precision)
                .with_null_value(self.null_value.clone().into())
                .with_decimal_comma(self.decimal_comma)
                .include_bom(util::get_envvar_flag("QSV_OUTPUT_BOM"))
        };

        // Start from Polars' defaults, the same flags sqlp's queries run with; the old
        // hand-built list predated JOIN_ORDER, SORT_COLLAPSE, CHECK_ORDER_OBSERVE etc.
        let optflags = if self.no_optimizations {
            OptFlags::TYPE_COERCION | OptFlags::TYPE_CHECK
        } else {
            OptFlags::default()
        };

        // The join, --sql-filter and the removal of temporary key columns are all one lazy
        // plan, so --streaming can write it without collecting it, and a --sql-filter can be
        // pushed down into the join.
        let join_lf = if jointype == JoinType::Cross {
            // cross join doesn't need join columns
            self.left_lf
                .with_optimizations(optflags)
                .join_builder()
                .with(self.right_lf.with_optimizations(optflags))
                .how(JoinType::Cross)
                .coalesce(coalesce_flag)
                .allow_parallel(true)
                .validate(validation)
                .finish()?
        } else {
            if special_join == SpecialJoin::AsOfAutoSort {
                // it's an asof join and --no-sort is not set
                // sort by the asof columns, as asof joins require sorted join column data
                let left_selcols_vec: Vec<PlSmallStr> =
                    self.left_sel.split(',').map(PlSmallStr::from_str).collect();

                self.left_lf = self
                    .left_lf
                    .sort(left_selcols_vec, SortMultipleOptions::default());

                let right_selcols_vec: Vec<PlSmallStr> = self
                    .right_sel
                    .split(',')
                    .map(PlSmallStr::from_str)
                    .collect();

                self.right_lf = self
                    .right_lf
                    .sort(right_selcols_vec, SortMultipleOptions::default());
            }

            if let SpecialJoin::NonEqui(expr) = special_join {
                // it's a non-equi join
                let expr = polars::sql::sql_expr(expr)?;

                // Add "_left" & "_right" suffixes to all columns before doing the non-equi join.
                // This is necessary as the NonEqui expression is a SQL where clause and the
                // column names for the left and right data sets are used in the expression.
                let left_cols = self
                    .left_lf
                    .collect_schema()?
                    .iter_names()
                    .cloned()
                    .collect::<Vec<_>>();
                let right_cols = self
                    .right_lf
                    .collect_schema()?
                    .iter_names()
                    .cloned()
                    .collect::<Vec<_>>();

                let left_renamed_cols: Vec<Expr> = left_cols
                    .iter()
                    .map(|col| polars::lazy::dsl::col(col.as_str()).alias(format!("{col}_left")))
                    .collect();
                let right_renamed_cols: Vec<Expr> = right_cols
                    .iter()
                    .map(|col| polars::lazy::dsl::col(col.as_str()).alias(format!("{col}_right")))
                    .collect();

                self.left_lf = self.left_lf.select(left_renamed_cols);
                self.right_lf = self.right_lf.select(right_renamed_cols);

                self.left_lf
                    .with_optimizations(optflags)
                    .join_builder()
                    .with(self.right_lf.with_optimizations(optflags))
                    .join_where(vec![expr])
            } else {
                // it's one of the "standard" joins as indicated by jointype
                let nulls = self.nulls;
                let join = |left: LazyFrame, right: LazyFrame| {
                    left.with_optimizations(optflags)
                        .join_builder()
                        .with(right.with_optimizations(optflags))
                        .left_on(left_selcols.clone())
                        .right_on(right_selcols.clone())
                        .how(jointype.clone())
                        .join_nulls(nulls)
                        .maintain_order(maintain_order)
                        .coalesce(coalesce_flag)
                        .allow_parallel(true)
                        .validate(validation)
                        .finish()
                };
                let joined = join(self.left_lf.clone(), self.right_lf)?;
                match full_join_empty_right {
                    Some(empty_right) => concat(
                        [joined, join(self.left_lf.filter(lit(false)), empty_right)?],
                        UnionArgs::default(),
                    )?,
                    None => joined,
                }
            }
        };

        // Transformed keys are joined through temporary columns, so Polars can't coalesce the
        // original key columns. With --coalesce, fill each left key from its right copy, which
        // is dropped below, so right-only rows keep their key. Only a key joined to a
        // same-named right key has such a copy, `<key>_right`.
        let same_name_keys: Vec<&str> = left_col_names
            .iter()
            .zip(&right_col_names)
            .filter(|(left, right)| left == right)
            .map(|(left, _)| *left)
            .collect();
        // Semi and anti joins output only left columns, so there is no right copy there.
        // The copies are dropped here, before --sql-filter, so the filter sees the same
        // columns as in a join without key transformations.
        let join_lf = if keys_transformed
            && self.coalesce
            && !matches!(jointype, JoinType::Semi | JoinType::Anti)
        {
            let mut join_lf = join_lf;
            let schema = join_lf.collect_schema()?;
            let copied: Vec<&str> = same_name_keys
                .iter()
                .copied()
                .filter(|name| schema.contains(&format!("{name}_right")))
                .collect();
            if copied.is_empty() {
                join_lf
            } else {
                let coalesced: Vec<Expr> = copied
                    .iter()
                    .map(|name| {
                        polars::lazy::dsl::coalesce(&[col(*name), col(format!("{name}_right"))])
                            .alias(*name)
                    })
                    .collect();
                let copies: Vec<String> =
                    copied.iter().map(|name| format!("{name}_right")).collect();
                let keep: Vec<Expr> = schema
                    .iter_names()
                    .filter(|name| !copies.iter().any(|copy| copy == name.as_str()))
                    .map(|name| col(name.as_str()))
                    .collect();
                join_lf.with_columns(coalesced).select(keep)
            }
        } else {
            join_lf
        };

        // Drop the temporary transformed key columns by their exact names (a right one gets
        // a `_right` suffix when it collides), before --sql-filter, so the filter sees the
        // same columns as in a join without key transformations, and user columns whose names
        // merely contain "-transformed" are kept.
        let join_lf = if keys_transformed {
            let mut join_lf = join_lf;
            let temp_cols: Vec<String> = left_col_names
                .iter()
                .chain(&right_col_names)
                .flat_map(|name| {
                    [
                        format!("_qsv-{name}-transformed"),
                        format!("_qsv-{name}-transformed_right"),
                    ]
                })
                .collect();
            let keep_cols: Vec<Expr> = join_lf
                .collect_schema()?
                .iter_names()
                .filter(|name| !temp_cols.iter().any(|temp| temp == name.as_str()))
                .map(|name| col(name.as_str()))
                .collect();
            join_lf.select(keep_cols)
        } else {
            join_lf
        };

        let results_lf = match &self.sql_filter {
            Some(sql_filter) => {
                let mut ctx = util::new_sql_context();
                ctx.register("join_result", join_lf);
                ctx.execute(sql_filter)?
            },
            _ => join_lf,
        };

        // SQLContext defers a --sql-filter query into a plan with default flags, so set them
        // on the whole plan to honor --no-optimizations
        let mut results_lf = results_lf.with_optimizations(optflags);

        // shape is the number of rows and columns
        let join_shape = if self.streaming {
            let schema = results_lf.collect_schema()?;
            let (w, staged) = open_staged_output(self.output.as_deref())?;
            let out = SharedOutput::new(w);
            let writer = StreamWriter::Csv(Box::new(csv_writer(out.clone()).batched(&schema)?));
            let rows = sink_to(
                results_lf,
                writer,
                &out,
                NonZeroUsize::new(STREAM_BATCH_ROWS),
                staged,
            )?;
            (rows, schema.len())
        } else {
            let mut results_df = results_lf.collect()?;
            // opened only now, so a join that fails leaves an existing --output untouched
            let w: Box<dyn Write + Send> = match self.output {
                Some(ref output_file) => Box::new(File::create(Path::new(output_file))?),
                None => Box::new(io::stdout()),
            };
            let out = SharedOutput::new(io::BufWriter::with_capacity(256_000, w));
            csv_writer(out.clone()).finish(&mut results_df)?;
            out.close()?;
            results_df.shape()
        };

        compress_output_if_needed(self.output)?;

        Ok(join_shape)
    }
}

impl Args {
    fn new_join(&mut self, tmpdir: &tempfile::TempDir) -> CliResult<JoinStruct> {
        // Helper function to create a LazyFrameReader with common settings
        fn create_lazy_reader(
            file_path: &str,
            comment_char: Option<&PlSmallStr>,
            args: &Args,
            delim: u8,
        ) -> LazyCsvReader {
            LazyCsvReader::new(PlRefPath::new(file_path))
                .with_skip_lines(crate::config::sniffed_preamble_lines(Path::new(file_path)))
                .with_has_header(true)
                .with_missing_is_null(args.flag_nulls)
                .with_comment_prefix(comment_char.cloned())
                .with_separator(tsvssv_delim(file_path, delim))
                .with_try_parse_dates(args.flag_try_parsedates)
                .with_decimal_comma(args.flag_decimal_comma)
                .with_ignore_errors(args.flag_ignore_errors)
        }

        // Helper function to handle schema creation from stats
        fn create_schema_from_stats(input_path: &Path, args: &Args) -> CliResult<Schema> {
            let schema_args = util::SchemaArgs {
                flag_enum_threshold:  0,
                flag_ignore_case:     false,
                flag_strict_dates:    false,
                flag_strict_formats:  false,
                flag_pattern_columns: crate::select::SelectColumns::parse("").unwrap(),
                flag_dates_whitelist: String::new(),
                flag_prefer_dmy:      false,
                flag_force:           false,
                flag_stdout:          false,
                flag_jobs:            Some(util::njobs(None)),
                flag_polars:          false,
                flag_no_headers:      false,
                flag_delimiter:       args.flag_delimiter,
                arg_input:            Some(input_path.to_string_lossy().into_owned()),
                flag_memcheck:        false,
                flag_output:          None,
            };

            let (csv_fields, csv_stats) =
                get_stats_records(&schema_args, util::StatsMode::PolarsSchema)?;

            // A reused stats cache can type a column Date/DateTime that Polars can't read (an
            // enriched `moarstats --advanced` cache infers dates qsv-dateparser accepts, e.g.
            // "04/18/2019 09:55:45 PM"). As in util::infer_polars_schema (#4751), only give a
            // column a temporal type if Polars parses a sample of its raw values.
            let temporal_samples = util::raw_temporal_samples(
                &input_path.to_string_lossy().into_owned(),
                args.flag_delimiter,
                &csv_stats,
            )?;
            let prefer_dmy = util::get_envvar_flag("QSV_PREFER_DMY");

            let mut schema = Schema::with_capacity(csv_stats.len());
            for (idx, stat) in csv_stats.iter().enumerate() {
                schema.with_column(
                    PlSmallStr::from_str(
                        simdutf8::basic::from_utf8(csv_fields.get(idx).unwrap()).unwrap(),
                    ),
                    {
                        let datatype = &stat.r#type;
                        #[allow(clippy::match_same_arms)]
                        match datatype.as_str() {
                            "String" => polars::datatypes::DataType::String,
                            "Integer" => {
                                let min = stat.min.as_ref().unwrap();
                                let max = stat.max.as_ref().unwrap();
                                if min.parse::<i32>().is_ok() && max.parse::<i32>().is_ok() {
                                    polars::datatypes::DataType::Int32
                                } else {
                                    polars::datatypes::DataType::Int64
                                }
                            },
                            // Never Float32: it would silently lose precision (see
                            // util::infer_polars_schema)
                            "Float" => polars::datatypes::DataType::Float64,
                            "Boolean" => polars::datatypes::DataType::Boolean,
                            "Date" | "DateTime" => {
                                let samples =
                                    temporal_samples.get(&idx).map_or(&[][..], Vec::as_slice);
                                util::polars_temporal_dtype(samples, prefer_dmy)
                                    .unwrap_or(polars::datatypes::DataType::String)
                            },
                            _ => polars::datatypes::DataType::String,
                        }
                    },
                );
            }
            Ok(schema)
        }

        /// Helper function to setup a `LazyFrame` with schema handling based on `cache_schema`
        /// flag.
        ///
        /// # Arguments
        /// * `input_path` - Path to the input CSV file
        /// * `comment_char` - Optional comment character to ignore lines starting with it
        /// * `args` - Command line arguments containing schema caching and other options
        /// * `delim` - Delimiter character for CSV parsing
        /// * `debuglog_flag` - Whether debug logging is enabled
        /// * `asof_keys` - This input's asof join columns
        /// * `text_keys` - Columns to read as text, whatever their inferred or cached type
        ///
        /// # Returns
        /// Returns a tuple containing:
        /// * The configured `LazyFrame` for reading the CSV
        /// * A boolean indicating if a new schema needs to be created and cached
        /// * The canonical path of the input
        /// * Whether a cached schema types a day/month asof key as a date, i.e. day-first
        ///
        /// # Schema Caching Modes
        /// * `0` - No schema caching, infer schema from data sample using Polars
        /// * `1` - Cache inferred schema from stats in .pschema.json file
        /// * `-1` - Use string schema for all columns without caching
        /// * `-2` - Use string schema for all columns and cache it
        ///
        /// # Notes
        /// * If the pschema.json file exists and is newer or created at the same time as the table
        ///   file, we enable the cache schema flag even if --cache-schema is 0 (not set)
        /// * Unless --infer-len is explicitly set to a non-default value (10000) and --cache-schema
        ///   is not set to -1 or -2, we enable the cache schema flag even if --cache-schema is 0
        ///   (not set)
        ///
        /// # Errors
        /// Returns error if:
        /// * File operations fail
        /// * Schema parsing fails
        /// * Invalid `cache_schema` value provided
        fn setup_lazy_frame(
            input_path: &Path,
            comment_char: Option<&PlSmallStr>,
            args: &Args,
            delim: u8,
            debuglog_flag: bool,
            asof_keys: &[&str],
            text_keys: &[&str],
        ) -> CliResult<(LazyFrame, bool, PathBuf, bool)> {
            let mut create_schema = false;
            let mut cached_day_first = false;

            // First, check if the pschema.json file exists and is newer or created at the same time
            // as the table file. Canonicalize once and reuse for any later schema writeback.
            let canonical_path = input_path.canonicalize()?;
            let schema_file = util::pschema_path(&canonical_path);
            let mut valid_schema_exists = util::pschema_is_current(input_path, &schema_file);

            let cache_schema: i8 = if args.flag_infer_len == 0 {
                0
            } else {
                // if the pschema.json file exists and is newer or created at the same time as the
                // table file, we enable the cache schema flag, so long as
                // --cache-schema is not set to -1 or -2, and
                // --infer-len is not explicitly set to a non-default value
                if valid_schema_exists
                    && args.flag_infer_len != DEFAULT_INFER_LEN
                    && args.flag_cache_schema >= 0
                {
                    1
                } else {
                    args.flag_cache_schema
                }
            };

            let mut reader =
                create_lazy_reader(input_path.to_str().unwrap(), comment_char, args, delim);
            let text_schema: Schema = text_keys
                .iter()
                .map(|name| Field::new(PlSmallStr::from_str(name), DataType::String))
                .collect();

            match cache_schema {
                0 => {
                    reader = reader.with_infer_schema_length(if args.flag_infer_len == 0 {
                        None
                    } else {
                        Some(args.flag_infer_len)
                    });
                    if !text_schema.is_empty() {
                        reader = reader.with_dtype_overwrite(Some(Arc::new(text_schema)));
                    }
                    if args.flag_asof {
                        // With QSV_PREFER_DMY, Polars' day-first reading is right, except that the
                        // keys' order also depends on the other file (see parse_day_month_keys)
                        let prefer_dmy = util::get_envvar_flag("QSV_PREFER_DMY");
                        let mut text_cols = temporal_as_text(
                            reader.clone().finish()?.collect_schema()?.as_ref(),
                            |name| !prefer_dmy || asof_keys.contains(&name),
                        );
                        if !text_cols.is_empty() {
                            let raw_lf = reader
                                .clone()
                                .with_dtype_overwrite(Some(Arc::new(text_cols.clone())))
                                .finish()?;
                            retain_day_month_columns(&mut text_cols, &raw_lf)?;
                            if !text_cols.is_empty() {
                                reader = reader.with_dtype_overwrite(Some(Arc::new(text_cols)));
                            }
                        }
                    }
                },
                1 => {
                    if !valid_schema_exists {
                        let schema = create_schema_from_stats(input_path, args)?;
                        util::write_pschema(&schema_file, &schema)?;
                        if debuglog_flag {
                            log::debug!("Saved schema to file: {}", schema_file.display());
                        }
                        valid_schema_exists = true;
                    }

                    if valid_schema_exists {
                        let mut schema = util::read_pschema(&schema_file)?;
                        if args.flag_asof {
                            let mut text_cols =
                                temporal_as_text(&schema, |name| asof_keys.contains(&name));
                            if !text_cols.is_empty() {
                                let mut raw_schema = schema.clone();
                                raw_schema.merge(text_cols.clone());
                                let raw_lf = reader
                                    .clone()
                                    .with_schema(Some(Arc::new(raw_schema)))
                                    .finish()?;
                                retain_day_month_columns(&mut text_cols, &raw_lf)?;
                                cached_day_first = !text_cols.is_empty();
                                schema.merge(text_cols);
                            }
                        }
                        schema.merge(text_schema);
                        reader = reader.with_schema(Some(Arc::new(schema)));
                        create_schema = false;
                    } else {
                        reader = reader.with_infer_schema_length(Some(args.flag_infer_len));
                        create_schema = true;
                    }
                },
                -1 | -2 => {
                    // get the headers from the input file, honoring the resolved delimiter
                    // (so TSV / SSV / --delimiter inputs don't come back as a single
                    // mashed-together field and produce a garbage all-string schema).
                    // and starting past any sniffed preamble rows, as the Polars reader does
                    let input_file = crate::config::Config::new(Some(
                        &input_path.to_string_lossy().into_owned(),
                    ))
                    .open_past_preamble(input_path)?;
                    let mut rdr = csv::ReaderBuilder::new()
                        .delimiter(tsvssv_delim(input_path, delim))
                        .from_reader(input_file);
                    let csv_fields = rdr.byte_headers()?.clone();
                    drop(rdr);

                    let mut schema = Schema::with_capacity(csv_fields.len());
                    for field in &csv_fields {
                        schema.with_column(
                            PlSmallStr::from_str(simdutf8::basic::from_utf8(field).unwrap()),
                            polars::datatypes::DataType::String,
                        );
                    }
                    let allstring_schema = Arc::new(schema);

                    reader = reader.with_schema(Some(allstring_schema.clone()));
                    create_schema = false;

                    // create and cache allstring schema
                    if cache_schema == -2 {
                        util::write_pschema(&schema_file, &allstring_schema)?;
                        if debuglog_flag {
                            log::debug!(
                                "Saved allstring_schema to file: {}",
                                schema_file.display()
                            );
                        }
                    }
                },
                _ => {
                    return fail_incorrectusage_clierror!(
                        "Invalid --cache-schema value: {cache_schema}. Valid values are 0, 1, -1 \
                         and -2"
                    );
                },
            }

            Ok((
                reader.finish()?,
                create_schema,
                canonical_path,
                cached_day_first,
            ))
        }

        // ============ START OF NEW_JOIN MAIN CODE ==============
        let debuglog_flag = log::log_enabled!(log::Level::Debug);

        let delim = if let Some(delimiter) = self.flag_delimiter {
            delimiter.as_byte()
        } else {
            b','
        };

        let comment_char = if let Ok(comment_char) = env::var("QSV_COMMENT_CHAR") {
            Some(PlSmallStr::from_string(comment_char))
        } else {
            None
        };

        // Check if input files exist
        let mut input1_path = PathBuf::from(&self.arg_input1);
        if !input1_path.exists() {
            return fail_clierror!("Input file {} does not exist.", self.arg_input1);
        }
        let mut input2_path = PathBuf::from(&self.arg_input2);
        if !input2_path.exists() {
            return fail_clierror!("Input file {} does not exist.", self.arg_input2);
        }
        // Inputs are read with Polars' CSV reader, which would take a JSONL file's first line
        // as the header and split each object at its commas (#5126).
        // Checked before the .sz decompression below, so a .jsonl.sz is caught too.
        for input in [&self.arg_input1, &self.arg_input2] {
            if is_jsonl_path(Path::new(input)) {
                return fail_incorrectusage_clierror!(
                    "{input} is a JSONL/NDJSON file, which joinp can't read. Convert it to a new \
                     CSV file with `qsv jsonl` (decompress a .sz file first), or join it in sqlp \
                     with the read_ndjson() table function."
                );
            }
        }

        // Handle snappy compression for left input
        if input1_path.extension().and_then(std::ffi::OsStr::to_str) == Some("sz") {
            let decompressed_path = util::decompress_snappy_file(&input1_path, tmpdir)?;
            input1_path = PathBuf::from(&decompressed_path);
            self.arg_input1 = decompressed_path;
        }

        // Setup left LazyFrame
        let (mut left_lf, create_left_schema, left_canonical, left_day_first) = setup_lazy_frame(
            &input1_path,
            comment_char.as_ref(),
            self,
            delim,
            debuglog_flag,
            &self.arg_columns1.split(',').collect::<Vec<_>>(),
            &[],
        )?;

        if create_left_schema {
            let schema = left_lf.collect_schema()?;
            let schema_file = util::pschema_path(&left_canonical);
            util::write_pschema(&schema_file, &schema)?;
            if debuglog_flag {
                log::debug!("Saved left schema to file: {}", schema_file.display());
            }
        }

        // Handle snappy compression for right input
        if input2_path.extension().and_then(std::ffi::OsStr::to_str) == Some("sz") {
            let decompressed_path = util::decompress_snappy_file(&input2_path, tmpdir)?;
            input2_path = PathBuf::from(&decompressed_path);
            self.arg_input2 = decompressed_path;
        }

        // Setup right LazyFrame
        let (mut right_lf, create_right_schema, right_canonical, right_day_first) =
            setup_lazy_frame(
                &input2_path,
                comment_char.as_ref(),
                self,
                delim,
                debuglog_flag,
                &self.arg_columns2.split(',').collect::<Vec<_>>(),
                &[],
            )?;

        if create_right_schema {
            let schema = right_lf.collect_schema()?;
            let schema_file = util::pschema_path(&right_canonical);
            util::write_pschema(&schema_file, &schema)?;
            if debuglog_flag {
                log::debug!("Saved right schema to file: {}", schema_file.display());
            }
        }

        // -i, -z and -N compare the keys as text. If a key is typed differently in the two files,
        // say 00501 is an integer in one, and text in the other as it also has K1A 0B1, the
        // integer's text is "501", which matches nothing. Match such keys by their text in the
        // file. The keys themselves keep their types, for the filters and the output.
        if (self.flag_ignore_case
            || self.flag_ignore_leading_zeros
            || !self
                .flag_norm_unicode
                .as_deref()
                .unwrap_or("none")
                .eq_ignore_ascii_case("none"))
            && !self.flag_asof
            && !self.flag_cross
            && self.flag_non_equi.is_none()
        {
            let left_schema = left_lf.collect_schema()?;
            let right_schema = right_lf.collect_schema()?;
            let (mut left_text_keys, mut right_text_keys): (Vec<&str>, Vec<&str>) = self
                .arg_columns1
                .split(',')
                .zip(self.arg_columns2.split(','))
                .filter(|(left_key, right_key)| {
                    match (left_schema.get(left_key), right_schema.get(right_key)) {
                        (Some(left), Some(right)) => {
                            left != right && !(left.is_integer() && right.is_integer())
                        },
                        // an unknown column is reported by the join
                        _ => false,
                    }
                })
                .unzip();
            // a key column can be listed twice, but a schema with a repeated name panics
            for text_keys in [&mut left_text_keys, &mut right_text_keys] {
                text_keys.sort_unstable();
                text_keys.dedup();
            }
            if !left_text_keys.is_empty() {
                for (lf, path, text_keys) in [
                    (&mut left_lf, &input1_path, &left_text_keys),
                    (&mut right_lf, &input2_path, &right_text_keys),
                ] {
                    let (text_lf, ..) = setup_lazy_frame(
                        path,
                        comment_char.as_ref(),
                        self,
                        delim,
                        debuglog_flag,
                        &[],
                        text_keys,
                    )?;
                    *lf = add_key_text(lf.clone(), text_lf, text_keys)?;
                }
            }
        }

        // Before the filters, so they see dates
        if self.flag_asof {
            let prefer_dmy =
                util::get_envvar_flag("QSV_PREFER_DMY") || left_day_first || right_day_first;
            for (left_key, right_key) in self
                .arg_columns1
                .split(',')
                .zip(self.arg_columns2.split(','))
            {
                parse_day_month_keys(
                    [(&mut left_lf, left_key), (&mut right_lf, right_key)],
                    prefer_dmy,
                    self.flag_ignore_errors,
                )?;
            }
        }

        // Apply left filter if needed
        if let Some(filter_left) = &self.flag_filter_left {
            let filter_left_expr = polars::sql::sql_expr(filter_left)?;
            left_lf = left_lf.filter(filter_left_expr);
        }

        // Apply right filter if needed
        if let Some(filter_right) = &self.flag_filter_right {
            let filter_right_expr = polars::sql::sql_expr(filter_right)?;
            right_lf = right_lf.filter(filter_right_expr);
        }

        Ok(JoinStruct {
            left_lf,
            left_sel: self.arg_columns1.clone(),
            right_lf,
            right_sel: self.arg_columns2.clone(),
            output: self.flag_output.clone(),
            delim,
            coalesce: self.flag_coalesce,
            streaming: self.flag_streaming,
            no_optimizations: self.flag_no_optimizations,
            sql_filter: self.flag_sql_filter.clone(),
            datetime_format: self.flag_datetime_format.clone(),
            date_format: self.flag_date_format.clone(),
            time_format: self.flag_time_format.clone(),
            float_precision: self.flag_float_precision,
            null_value: if self.flag_null_value == "<empty string>" {
                String::new()
            } else {
                self.flag_null_value.clone()
            },
            decimal_comma: self.flag_decimal_comma,
            ignore_case: self.flag_ignore_case,
            ignore_leading_zeros: self.flag_ignore_leading_zeros,
            nulls: self.flag_nulls,
        })
    }
}

/// The temporary column a transformed key is joined through.
fn transformed_name(key: &str) -> String {
    format!("_qsv-{key}-transformed")
}

/// Adds the text of `keys`, from `text_lf`, to `lf` in the columns that the key transformations
/// then replace. Both must read the same file, so their rows line up.
fn add_key_text(lf: LazyFrame, text_lf: LazyFrame, keys: &[&str]) -> CliResult<LazyFrame> {
    let texts: Vec<Expr> = keys
        .iter()
        .map(|key| col(*key).alias(transformed_name(key)))
        .collect();
    Ok(concat_lf_horizontal(
        [lf, text_lf.select(texts)],
        HConcatOptions {
            strict: true,
            ..Default::default()
        },
    )?)
}

/// The column to compare for each key: its text if `add_key_text` added it, else the key itself.
fn key_sources(keys: &[&str], schema: &Schema) -> Vec<String> {
    keys.iter()
        .map(|key| {
            let text = transformed_name(key);
            if schema.contains(&text) {
                text
            } else {
                (*key).to_string()
            }
        })
        .collect()
}

/// A date with the day and month before a 4-digit year, and an optional time after it.
fn day_month_date_re() -> &'static regex::Regex {
    crate::regex_oncelock!(r"^\s*(\d{1,2})[-/.](\d{1,2})[-/.](\d{4})(?:[T ]\s*(\d.*?))?\s*$")
}

/// The first non-empty value of a text column.
fn first_value(lf: &LazyFrame, name: &str) -> CliResult<Option<String>> {
    let first = lf
        .clone()
        .select([col(name)])
        .filter(col(name).neq(lit("")))
        .limit(1)
        .collect()?;
    if first.height() == 0 {
        return Ok(None);
    }
    Ok(first.column(name)?.str()?.get(0).map(str::to_string))
}

/// The date and datetime columns of `schema` that `include` accepts, typed as String.
fn temporal_as_text(schema: &Schema, include: impl Fn(&str) -> bool) -> Schema {
    schema
        .iter()
        .filter(|(name, dtype)| {
            matches!(dtype, DataType::Date | DataType::Datetime(..)) && include(name.as_str())
        })
        .map(|(name, _)| Field::new(name.clone(), DataType::String))
        .collect()
}

/// Keeps only the columns that Polars' date parsing would read day-first (`01/03/2024` as
/// 1 March). `raw_lf` must read them as text.
fn retain_day_month_columns(cols: &mut Schema, raw_lf: &LazyFrame) -> CliResult<()> {
    let mut day_month_cols = Schema::default();
    for name in cols.iter_names() {
        if first_value(raw_lf, name)?.is_some_and(|v| day_month_date_re().is_match(&v)) {
            day_month_cols.with_column(name.clone(), DataType::String);
        }
    }
    *cols = day_month_cols;
    Ok(())
}

/// Rewrites a text column's day/month dates, read in the given order, as year-first. Other
/// values become null.
fn day_month_to_iso(name: &str, day_first: bool, with_time: bool) -> Expr {
    let pattern = lit(day_month_date_re().as_str());
    let iso = match (day_first, with_time) {
        (true, true) => "${3}-${2}-${1} ${4}",
        (true, false) => "${3}-${2}-${1}",
        (false, true) => "${3}-${1}-${2} ${4}",
        (false, false) => "${3}-${1}-${2}",
    };
    when(col(name).str().contains(pattern.clone(), true))
        .then(
            col(name)
                .str()
                .replace(pattern, lit(iso), false)
                .str()
                .strip_chars(lit(NULL)),
        )
        .otherwise(lit(NULL))
}

fn lenient_strptime(format: &'static str) -> StrptimeOptions {
    StrptimeOptions {
        format: Some(PlSmallStr::from_static(format)),
        strict: false,
        ..Default::default()
    }
}

/// Parses a text column of day/month dates in the given order, as datetimes if `time_unit` is
/// given (dates as midnight). Values that can't be parsed become null.
fn day_month_expr(name: &str, day_first: bool, time_unit: Option<TimeUnit>) -> Expr {
    let iso = day_month_to_iso(name, day_first, true);
    let date = iso.clone().str().to_date(lenient_strptime("%Y-%m-%d"));
    let Some(time_unit) = time_unit else {
        return date.alias(name);
    };
    let mut parsed: Vec<Expr> = [
        "%Y-%m-%d %H:%M:%S%.f",
        "%Y-%m-%d %H:%M",
        "%Y-%m-%d %I:%M:%S %p",
        "%Y-%m-%d %I:%M %p",
        "%Y-%m-%d %H%M%S%.f",
        "%Y-%m-%d %H%M",
    ]
    .into_iter()
    .map(|format| {
        iso.clone().str().to_datetime(
            Some(time_unit),
            None,
            lenient_strptime(format),
            lit("raise"),
        )
    })
    .collect();
    parsed.push(date.cast(DataType::Datetime(time_unit, None)));
    polars::lazy::dsl::coalesce(&parsed).alias(name)
}

/// Parses a pair of asof join keys that hold day/month dates as text, month-first like the rest
/// of qsv, or day-first with `prefer_dmy`. Dates that are only valid in the other order, e.g.
/// with a day over 12, show that the dates are in that order. Both sides are always read in the
/// same order, as reading them differently would silently match the wrong rows.
fn parse_day_month_keys(
    sides: [(&mut LazyFrame, &str); 2],
    prefer_dmy: bool,
    ignore_errors: bool,
) -> CliResult<()> {
    let mut keys = Vec::with_capacity(sides.len());
    let (mut only_month_first, mut only_day_first) = (0_u64, 0_u64);
    // Polars doesn't join datetimes to dates, or datetimes with different time units
    let mut time_unit = None;
    for (lf, name) in sides {
        match lf.collect_schema()?.get(name) {
            Some(DataType::String) => {},
            Some(DataType::Datetime(unit, None)) => {
                time_unit = Some(*unit);
                continue;
            },
            _ => continue,
        }

        let valid_date = |day_first: bool| {
            day_month_to_iso(name, day_first, false)
                .str()
                .to_date(lenient_strptime("%Y-%m-%d"))
                .is_not_null()
        };
        let count = |expr: Expr, alias: &str| expr.sum().cast(DataType::UInt64).alias(alias);
        let pattern = lit(day_month_date_re().as_str());
        let counts = lf
            .clone()
            .select([
                count(col(name).neq(lit("")), "values"),
                count(col(name).str().contains(pattern.clone(), true), "dates"),
                count(
                    col(name).str().extract(pattern, 4).is_not_null(),
                    "datetimes",
                ),
                count(valid_date(false).and(valid_date(true).not()), "month_first"),
                count(valid_date(true).and(valid_date(false).not()), "day_first"),
            ])
            .collect()?;
        let get = |alias: &str| -> CliResult<u64> {
            Ok(counts.column(alias)?.u64()?.get(0).unwrap_or_default())
        };
        // a few malformed values don't make it a text key, wherever they are
        if get("dates")? * 2 <= get("values")? {
            continue;
        }
        if get("datetimes")? > 0 {
            time_unit = time_unit.or(Some(TimeUnit::Microseconds));
        }
        only_month_first += get("month_first")?;
        only_day_first += get("day_first")?;
        keys.push((lf, name));
    }

    let day_first = if prefer_dmy {
        only_month_first <= only_day_first
    } else {
        only_month_first < only_day_first
    };
    for (lf, name) in keys {
        let parsed = day_month_expr(name, day_first, time_unit);
        if !ignore_errors
            && let Some(value) = first_value(&lf.clone().filter(parsed.clone().is_null()), name)?
        {
            let order = if day_first {
                "day-first"
            } else {
                "month-first"
            };
            return fail_clierror!(
                "Can't read \"{value}\" in join key \"{name}\" as a {order} date, as the other \
                 values are. Fix the value, or use --ignore-errors to read it as empty."
            );
        }
        *lf = lf.clone().with_column(parsed);
    }
    Ok(())
}

/// if the file has a TSV/TAB or SSV extension, we automatically use
/// tab or semicolon as the delimiter
/// otherwise, we use the delimiter specified by the user
/// if the file has a .sz extension, we check the original file extension
/// to determine the delimiter
pub fn tsvssv_delim<P: AsRef<Path>>(file: P, orig_delim: u8) -> u8 {
    let inputfile_extension = file
        .as_ref()
        .extension()
        .and_then(std::ffi::OsStr::to_str)
        .unwrap_or_default()
        .to_ascii_lowercase();

    match inputfile_extension.as_str() {
        "tsv" | "tab" => b'\t',
        "ssv" => b';',
        "sz" => {
            // its a snappy compressed file
            // check what the original file extension is
            let orig_filestem = file
                .as_ref()
                .file_stem()
                .and_then(std::ffi::OsStr::to_str)
                .unwrap_or_default()
                .to_ascii_lowercase();
            let orig_extension = Path::new(&orig_filestem).extension().unwrap_or_default();
            if orig_extension == "tsv" || orig_extension == "tab" {
                b'\t'
            } else if orig_extension == "ssv" {
                b';'
            } else {
                orig_delim
            }
        },
        _ => orig_delim,
    }
}

/// The delimiter for reading or writing `file`. An explicit `--delimiter` is applied as
/// `tsvssv_delim` always has (a .tsv/.tab/.ssv extension still wins over it). Without one,
/// the extension decides - a .csv is always read and written with a comma - and `fallback`
/// (`QSV_DEFAULT_DELIMITER`, else ',') covers only unrecognized extensions.
pub fn path_delim<P: AsRef<Path>>(file: P, flag: Option<Delimiter>, fallback: u8) -> u8 {
    match flag {
        Some(d) => tsvssv_delim(file, d.as_byte()),
        None => crate::config::get_delim_by_extension(file.as_ref(), fallback).1,
    }
}

#[test]
fn test_tsvssv_delim() {
    assert_eq!(tsvssv_delim("test.tsv", b','), b'\t');
    assert_eq!(tsvssv_delim("test.tab", b','), b'\t');
    assert_eq!(tsvssv_delim("test.ssv", b','), b';');
    assert_eq!(tsvssv_delim("test.sz", b','), b',');
    assert_eq!(tsvssv_delim("test.csv", b','), b',');
    assert_eq!(tsvssv_delim("test.TSV", b','), b'\t');
    assert_eq!(tsvssv_delim("test.Tab", b','), b'\t');
    assert_eq!(tsvssv_delim("test.SSV", b','), b';');
    assert_eq!(tsvssv_delim("test.sZ", b','), b',');
    assert_eq!(tsvssv_delim("test.CsV", b','), b',');
    assert_eq!(tsvssv_delim("test", b','), b',');
    assert_eq!(tsvssv_delim("test.csv.sz", b','), b',');
    assert_eq!(tsvssv_delim("test.tsv.sz", b','), b'\t');
    assert_eq!(tsvssv_delim("test.tab.sz", b','), b'\t');
    assert_eq!(tsvssv_delim("test.ssv.sz", b','), b';');
    assert_eq!(tsvssv_delim("test.csV.Sz", b','), b',');
    assert_eq!(tsvssv_delim("test.TSV.SZ", b','), b'\t');
    assert_eq!(tsvssv_delim("test.Tab.sZ", b','), b'\t');
    assert_eq!(tsvssv_delim("test.SSV.sz", b','), b';');
}
