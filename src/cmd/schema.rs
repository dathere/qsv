pub(crate) static USAGE: &str = r#"
Generate JSON Schema or Polars Schema (with the `--polars` option) from CSV data.

JSON Schema Validation:
=======================
This command derives a JSON Schema Validation (Draft 2020-12) file from CSV data,
including validation rules based on data type and input data domain/range.
https://json-schema.org/draft/2020-12/json-schema-validation.html

Running `validate` command on original input CSV with generated schema
should not flag any invalid records.

The intended workflow is to use the `schema` command to generate a JSON schema file
from representative CSV data, fine-tune the JSON schema file as needed, and then use
the `validate` command to validate other CSV data with the same structure using the
generated JSON schema.

After manually fine-tuning the JSON schema file, note that you can also use the
`validate` command to validate the JSON Schema file as well:

  $ qsv validate schema manually-tuned-jsonschema.json

The generated JSON schema file has `.schema.json` suffix appended. For example,
for input `mydata.csv`, the generated JSON schema is `mydata.csv.schema.json`.

If piped from stdin, the schema file will be `stdin.csv.schema.json` and
a `stdin.csv` file will be created with stdin's contents as well.

Note that `stdin.csv` will be overwritten if it already exists.

Schema generation can be a compute-intensive process, especially for large CSV files.
To speed up generation, the `schema` command will reuse a `stats.csv.data.jsonl` file if it
exists and is current (i.e. stats generated with --cardinality and --infer-dates options).
Otherwise, it will run the `stats` command to generate the `stats.csv.data.jsonl` file first,
and then use that to generate the schema file.

Polars Schema:
==============
When the "polars" feature is enabled, the `--polars` option will generate a Polars schema
instead of a JSON Schema. The generated Polars schema will be written to a file with the
`.pschema.json` suffix appended to the full input file name (data.csv -> data.csv.pschema.json).

The Polars schema is a JSON object that describes the schema of a CSV file. When present,
the `sqlp`, `joinp`, and `pivotp` commands will use the Polars schema to read the CSV file
instead of inferring the schema from the CSV data. Not only does this allow these commands to
skip schema inferencing which may fail when the inferencing sample is too low, it also allows
Polars to optimize the query and gives the user the option to tailor the schema to their specific
query needs (e.g. using a Decimal type with explicit precision and scale instead of a Float type).

Date and datetime columns are only given a Polars Date/Datetime type if Polars can read their
values as qsv does. Columns in formats Polars can't parse (e.g. "04/18/2019 09:55:45 PM") are
typed String instead, so the schema doesn't make later reads fail. So are day-first dates when
neither --prefer-dmy nor QSV_PREFER_DMY is set, as Polars reads "04/05/2019" as 4 May.

For examples, see https://github.com/dathere/qsv/blob/master/tests/test_schema.rs.
See also https://github.com/dathere/qsv/wiki/Validation-and-Schema#schema

Usage:
    qsv schema [options] [<input>]
    qsv schema --help

Schema options:
    --enum-threshold <num>     Cardinality threshold for adding enum constraints.
                               Enum constraints are compiled for String & Integer types.
                               [default: 50]
    -i, --ignore-case          Ignore case when compiling unique values for enum constraints.
                               String columns are then checked against the enum threshold
                               by their case-insensitive cardinality.
                               As the `validate` command is case-sensitive, the
                               enum & const constraints of String columns are written
                               as equivalent case-insensitive regex patterns instead
                               (e.g. "^(?i:false|true)$"). These use the inline `(?i:...)`
                               modifier, which other JSON Schema validators may not
                               support, e.g. on older JavaScript engines.
    --strict-dates             Enforce Internet Datetime format (RFC-3339) for
                               detected date/datetime columns. Otherwise, even if
                               columns are inferred as date/datetime, they are set
                               to type "string" in the schema instead of
                               "date" or "date-time".
    --strict-formats           Enforce JSON Schema format constraints for
                               detected email, hostname, and IP address columns.
                               When enabled, String fields are checked against
                               email, hostname, IPv4, and IPv6 formats. Format
                               constraints are only added if ALL unique values
                               in the field match the detected format. Hostnames
                               must contain a dot (e.g. "example.com"), so columns
                               of single words are not mistaken for hostnames.
    --pattern-columns <args>   Select columns to derive regex pattern constraints.
                               That is, this will create a regular expression
                               that matches all values for each specified column.
                               Columns are selected using `select` syntax
                               (see `qsv select --help` for details).
    --dates-whitelist <list>   The case-insensitive patterns to look for when
                               shortlisting fields for date inference.
                               i.e. if the field's name has any of these patterns,
                               it is shortlisted for date inferencing.
                               Set to "all" to inspect ALL fields for
                               date/datetime types.
                               [default: date,time,due,open,close,created]
    --prefer-dmy               Prefer to parse dates in dmy format.
                               Otherwise, use mdy format.
    --force                    Force recomputing cardinality and unique values
                               even if stats cache file exists and is current.
    --stdout                   Send generated JSON schema file to stdout instead.
    -j, --jobs <arg>           The number of jobs to run in parallel.
                               When not set, the number of jobs is set to the
                               number of CPUs detected.
    -o, --output <file>        Write output to <file> instead of using the default
                               filename. For JSON Schema, the default is
                               <input>.schema.json. For Polars schema, the default
                               is <input>.pschema.json.

    --polars                   Infer a Polars schema instead of a JSON Schema.
                               This option is only available if the `polars` feature is enabled.
                               The generated Polars schema will be written to a file with the
                               `.pschema.json` suffix appended to the input filename.
                               Requires an input file (stdin is not supported) that is
                               not JSON/JSONL, and cannot be combined with the --stdout option.

Common options:
    -h, --help                 Display this message
    -n, --no-headers           When set, the first row will not be interpreted
                               as headers. Namely, it will be processed with the rest
                               of the rows. Otherwise, the first row will always
                               appear as the header row in the output.
    -d, --delimiter <arg>      The field delimiter for reading CSV data.
                               Must be a single character.
    --memcheck                 Check if there is enough memory to load the entire
                               CSV into memory using CONSERVATIVE heuristics.
"#;

#[allow(unused_imports)]
use std::{
    fs::File,
    io::Write,
    path::{Path, PathBuf},
    str::FromStr,
};

use csv::ByteRecord;
use foldhash::{HashMap, HashMapExt, HashSet};
use grex::RegExpBuilder;
use log::{debug, info};
use rayon::{
    iter::{IntoParallelIterator, ParallelIterator},
    slice::ParallelSliceMut,
};
use regex::Regex;
use serde_json::{Map, Value, json, value::Number};
use stats::Frequencies;

use crate::{
    CliResult,
    cmd::stats::StatsData,
    config::{Config, Delimiter, STDIN_SPOOL, SpecialFormat, get_special_format},
    regex_oncelock,
    util::{self, StatsMode},
};

const STDIN_CSV: &str = "stdin.csv";

pub fn run(argv: &[&str]) -> CliResult<()> {
    let mut args: util::SchemaArgs = util::get_args(USAGE, argv)?;

    #[cfg(feature = "polars")]
    if args.flag_polars {
        if args.flag_stdout {
            return fail_incorrectusage_clierror!(
                "--stdout is not supported with --polars. Use --output instead."
            );
        }
        if let Some(input) = args.arg_input
            && input != "-"
        {
            let input_path = Path::new(&input);
            // qsv reads JSON/JSONL files with the Polars schema beside them, and types inferred
            // from the converted CSV can make them unreadable (e.g. an integer type for "00501")
            if matches!(
                get_special_format(input_path),
                SpecialFormat::Json | SpecialFormat::Jsonl
            ) {
                return fail_incorrectusage_clierror!(
                    "--polars does not support JSON/JSONL input. Convert it to CSV first."
                );
            }
            let read_path = resolve_input(&input, args.flag_delimiter, args.flag_memcheck)?;
            let schema_file = if let Some(output) = args.flag_output {
                PathBuf::from(output)
            } else {
                util::pschema_path(input_path)
            };
            if util::infer_polars_schema(
                args.flag_delimiter,
                log::log_enabled!(log::Level::Debug),
                Path::new(&read_path),
                &schema_file,
                args.flag_prefer_dmy,
            )? {
                return Ok(());
            }
            return fail_clierror!(
                "Failed to infer Polars schema from {}",
                input_path.display()
            );
        }
        return fail_clierror!("Input file is required when using the --polars option.");
    }
    #[cfg(not(feature = "polars"))]
    if args.flag_polars {
        return fail_clierror!(
            "The --polars option is only available if the `polars` feature is enabled."
        );
    }

    // if using stdin, we create a stdin.csv file as stdin is not seekable and we need to
    // open the file multiple times to compile stats/unique values, etc.
    // We use a fixed "stdin.csv" filename instead of a temporary file with random characters
    // so the name of the generated schema.json file is readable and predictable
    // (stdin.csv.schema.json)
    let stdin_tmpdir;
    let (input_path, input_filename, read_path) = if let Some(ref input) = args.arg_input
        && input != "-"
    {
        let Some(filename) = Path::new(&input).file_name() else {
            return fail_incorrectusage_clierror!("<input> must be a file path: {input}");
        };
        let filename = filename.to_string_lossy().to_string();
        (input.clone(), filename, input.clone())
    } else {
        // read all of stdin before writing stdin.csv, as it may come from that very file
        stdin_tmpdir = tempfile::tempdir()?;
        let spool = stdin_tmpdir.path().join(STDIN_CSV);
        std::io::copy(&mut std::io::stdin().lock(), &mut File::create(&spool)?)?;
        // so `Config` reads it with stdin's delimiter, not the one its extension implies
        let _ = STDIN_SPOOL.set(spool.canonicalize()?);
        // with `< stdin.csv`, leave the file alone: stdin may have been past its start
        if util::check_not_input(None, Path::new(STDIN_CSV)).is_ok() {
            std::io::copy(&mut File::open(&spool)?, &mut File::create(STDIN_CSV)?)?;
        }
        // read the private copy, as another qsv can replace stdin.csv at any time
        (
            STDIN_CSV.to_string(),
            STDIN_CSV.to_string(),
            spool.to_string_lossy().into_owned(),
        )
    };

    // read from the converted file, but name the schema after the input
    let read_path = resolve_input(&read_path, args.flag_delimiter, args.flag_memcheck)?;
    args.arg_input = Some(read_path.clone());

    // we're loading the entire file into memory, we need to check avail mem
    util::mem_file_check(
        &std::path::PathBuf::from(&read_path),
        false,
        args.flag_memcheck,
    )?;

    // we can do this directly here, since args is mutable and
    // Config has not been created yet at this point
    args.flag_prefer_dmy = args.flag_prefer_dmy || util::get_envvar_flag("QSV_PREFER_DMY");
    if args.flag_prefer_dmy {
        winfo!("Prefer DMY set.");
    }

    // build schema for each field by their inferred type, min/max value/length, and unique values
    let mut properties_map: Map<String, Value> =
        match infer_schema_from_stats(&args, &input_filename, false, true) {
            Ok(fields) => fields.into_iter().collect(),
            Err(e) => {
                return fail_clierror!(
                    "Failed to infer schema via stats and frequency from {input_filename}: {e}"
                );
            },
        };

    // generate regex pattern for selected String columns
    let pattern_map = generate_string_patterns(&args, &properties_map)?;

    // enrich properties map with pattern constraint for String fields
    for (field_name, field_def) in &mut properties_map {
        // dbg!(&field_name, &field_def);
        if pattern_map.contains_key(field_name) && should_emit_pattern_constraint(field_def) {
            let field_def_map = field_def.as_object_mut().unwrap();
            let pattern = Value::String(pattern_map[field_name].clone());
            field_def_map.insert("pattern".to_string(), pattern.clone());
            winfo!("Added regex pattern constraint for field: {field_name} -> {pattern}");
        }
    }

    if args.flag_ignore_case {
        apply_ignore_case_patterns(&mut properties_map);
    }

    // generate list of required fields
    let required_fields = get_required_fields(&properties_map);

    // create final JSON object for output
    let schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": format!("JSON Schema for {input_filename}"),
        "description": format!("Inferred JSON Schema with `qsv {}`", argv[1..].join(" ")),
        "type": "object",
        "properties": Value::Object(properties_map),
        "required": Value::Array(required_fields)
    });

    // Use platform-appropriate JSON serialization
    let schema_pretty = match cfg_select! {
        target_endian = "little" => simd_json::to_string_pretty(&schema),
        _ => serde_json::to_string_pretty(&schema),
    } {
        Ok(s) => s,
        Err(e) => return fail_clierror!("Cannot prettify schema json: {e}"),
    };

    if args.flag_stdout {
        let stdout = std::io::stdout();
        let mut handle = stdout.lock();

        handle.write_all(schema_pretty.as_bytes())?;
        handle.flush()?;

        info!("Schema written to stdout");
    } else {
        let schema_output_filename = if let Some(output) = args.flag_output {
            output
        } else {
            input_path + ".schema.json"
        };
        let mut schema_output_file = File::create(&schema_output_filename)?;

        schema_output_file.write_all(schema_pretty.as_bytes())?;
        schema_output_file.flush()?;

        woutinfo!("Schema written to {schema_output_filename}");
    }

    Ok(())
}

/// Builds the entries of the "properties" object of JSON Schema (Draft 2020-12), one per CSV column
/// and in column order, by looking at CSV value stats. Columns that share a name each get an entry.
/// Supported JSON Schema validation vocabularies:
///  * type
///    - "null", "boolean", "number", "integer", or "string", with built-in support for date/datetime
///      as "string" with "format" constraint (<https://json-schema.org/draft/2020-12/json-schema-validation#section-7.3.1>)
///  * enum
///  * const
///  * minLength
///  * maxLength
///  * minimum
///  * maximum
pub fn infer_schema_from_stats(
    args: &util::SchemaArgs,
    input_filename: &str,
    quiet: bool,
    infer_unicode_lengths: bool,
) -> CliResult<Vec<(String, Value)>> {
    // invoke cmd::stats
    let (csv_fields, csv_stats) = util::get_stats_records(args, StatsMode::Schema)?;

    // no stats is only right for an input without columns, i.e. an empty file
    if csv_fields.is_empty()
        && !Config::new(args.arg_input.as_ref())
            .reader()?
            .byte_headers()?
            .is_empty()
    {
        return fail_clierror!("no stats available for this input.");
    }

    // Name-keyed outputs (this command's JSON Schema `properties`, and tojsonl's JSON
    // objects — both reach here via this shared fn) cannot represent two columns sharing a
    // name: schema keeps only the last one, and tojsonl writes both keys, of which most JSON
    // parsers keep only the last. Warn (once per duplicated
    // name) so the result isn't trusted blindly. Only meaningful when headers are in use
    // (with --no-headers the "names" are the first data row).
    if !quiet && !args.flag_no_headers {
        let mut seen: HashSet<&[u8]> = HashSet::default();
        let mut dupes: Vec<String> = Vec::new();
        for field in &csv_fields {
            if !seen.insert(field) {
                let name = String::from_utf8_lossy(field).into_owned();
                if !dupes.contains(&name) {
                    dupes.push(name);
                }
            }
        }
        if !dupes.is_empty() {
            wwarn!(
                "Duplicate column name(s) detected ({}). Name-keyed output can't tell them apart, \
                 so the result is unreliable for these columns.",
                dupes.join(", ")
            );
        }
    }

    // amortize memory allocation (sized by column count, never by the user-supplied
    // --enum-threshold, which can be arbitrarily large)
    let mut low_cardinality_column_indices: Vec<u64> = Vec::with_capacity(csv_stats.len());
    let mut const_column_indices: Vec<u64> = Vec::new();

    // build column selector arg to invoke cmd::frequency with
    let column_select_arg: String = build_low_cardinality_column_selector_arg(
        &mut low_cardinality_column_indices,
        args.flag_enum_threshold,
        &mut const_column_indices,
        &csv_stats,
        args.flag_strict_formats,
        args.flag_ignore_case,
    );

    // invoke cmd::frequency to get unique values for each field
    let unique_values_map = get_unique_values(args, &column_select_arg)?;

    // Stats lengths count UTF-8 bytes; JSON Schema lengths count Unicode scalar values.
    // ASCII columns can reuse stats, but non-ASCII strings need character bounds.
    let unicode_columns: Vec<usize> = if infer_unicode_lengths {
        csv_stats
            .iter()
            .enumerate()
            .filter_map(|(i, stats)| (stats.r#type == "String" && !stats.is_ascii).then_some(i))
            .collect()
    } else {
        Vec::new()
    };
    let unicode_lengths = unicode_length_bounds(args, &unicode_columns)?;

    // the entries of the "properties" object of the json schema, one per column
    let mut properties: Vec<(String, Value)> = Vec::with_capacity(csv_fields.len());

    // amortize memory allocations
    let mut field_map: Map<String, Value> = Map::with_capacity(10);
    let mut type_list: Vec<Value> = Vec::with_capacity(4);
    let mut enum_list: Vec<Value> = Vec::new();
    let mut const_value: Value;
    let mut header_string;
    let mut col_null_count;
    let empty_string = String::new();

    // generate definition for each CSV column/field and add to properties
    for (i, csv_field) in csv_fields.iter().enumerate() {
        // convert csv header to string
        header_string = convert_to_string(csv_field)?;

        // borrow stats record for current column (avoid full StatsData clone)
        let stats_record = &csv_stats[i];

        // get Type from stats record
        let col_type = stats_record.r#type.as_str();

        // get NullCount
        col_null_count = stats_record.nullcount;

        // debug!(
        //     "{header_string}: type={col_type}, optional={}",
        //     col_null_count > 0
        // );

        // map for holding field definition
        field_map.clear();
        let desc = format!("{header_string} column from {input_filename}");
        field_map.insert("description".to_string(), Value::String(desc));

        // use list to hold types, since optional fields get appended a "null" type
        type_list.clear();
        enum_list.clear();
        const_value = Value::Null;

        match col_type {
            "String" => {
                type_list.push(Value::String("string".to_string()));

                let (min_length, max_length) = match unicode_lengths.get(&i) {
                    Some(&(min, max)) => (Some(min), Some(max)),
                    None => (stats_record.min_length, stats_record.max_length),
                };

                // minLength constraint. 0 accepts every string, so leave it out
                if let Some(min_length) = min_length
                    && min_length > 0
                {
                    field_map.insert(
                        "minLength".to_string(),
                        Value::Number(Number::from(min_length)),
                    );
                }

                // maxLength constraint
                if let Some(max_length) = max_length {
                    field_map.insert(
                        "maxLength".to_string(),
                        Value::Number(Number::from(max_length)),
                    );
                }

                // Format inference for email, hostname, and IP addresses
                if args.flag_strict_formats
                    && let Some(values) = unique_values_map.get(&header_string)
                    && let Some(format_str) = infer_format_from_values(values)
                {
                    field_map.insert("format".to_string(), Value::String(format_str.to_string()));
                    if !quiet {
                        winfo!(
                            "Format constraint '{format_str}' added for field '{header_string}'"
                        );
                    }
                }

                // const or enum constraint
                if const_column_indices.contains(&((i + 1) as u64))
                    && unique_values_map.contains_key(&header_string)
                {
                    const_value = Value::String(
                        unique_values_map[&header_string]
                            .first()
                            .unwrap_or(&empty_string)
                            .to_string(),
                    );
                } else if let Some(values) = unique_values_map.get(&header_string)
                    && (low_cardinality_column_indices.contains(&((i + 1) as u64))
                        // values excludes nulls, but stats cardinality counts them
                        || (args.flag_ignore_case
                            && values.len() as u64 + u64::from(col_null_count > 0)
                                <= args.flag_enum_threshold))
                {
                    for value in values {
                        enum_list.push(Value::String(value.to_string()));
                    }
                }
            },
            "Integer" => {
                type_list.push(Value::String("integer".to_string()));

                if let Some(min) = stats_record.min.as_deref()
                    && let Ok(min_i) = atoi_simd::parse::<i64, false, false>(min.as_bytes())
                {
                    field_map.insert("minimum".to_string(), Value::Number(Number::from(min_i)));
                }

                if let Some(max) = stats_record.max.as_deref()
                    && let Ok(max_i) = atoi_simd::parse::<i64, false, false>(max.as_bytes())
                {
                    field_map.insert("maximum".to_string(), Value::Number(Number::from(max_i)));
                }

                // enum constraint — silently skip values that don't parse so
                // a single malformed value doesn't sink the whole enum list
                if low_cardinality_column_indices.contains(&((i + 1) as u64))
                    && let Some(values) = unique_values_map.get(&header_string)
                {
                    for value in values {
                        if let Ok(int_value) =
                            atoi_simd::parse::<i64, false, false>(value.as_bytes())
                        {
                            enum_list.push(Value::Number(Number::from(int_value)));
                        }
                    }
                }
            },
            "Float" => {
                type_list.push(Value::String("number".to_string()));

                if let Some(min) = stats_record.min.as_deref()
                    && let Ok(min_f) = min.parse::<f64>()
                    && let Some(num) = Number::from_f64(min_f)
                {
                    field_map.insert("minimum".to_string(), Value::Number(num));
                }

                if let Some(max) = stats_record.max.as_deref()
                    && let Ok(max_f) = max.parse::<f64>()
                    && let Some(num) = Number::from_f64(max_f)
                {
                    field_map.insert("maximum".to_string(), Value::Number(num));
                }
            },
            "NULL" => {
                type_list.push(Value::String("null".to_string()));
            },
            "Date" => {
                type_list.push(Value::String("string".to_string()));

                if args.flag_strict_dates {
                    field_map.insert("format".to_string(), Value::String("date".to_string()));
                }
            },
            "DateTime" => {
                type_list.push(Value::String("string".to_string()));

                if args.flag_strict_dates {
                    field_map.insert("format".to_string(), Value::String("date-time".to_string()));
                }
            },
            _ => {
                // we do not support other types like Array or Object, default to JSON String
                wwarn!("Stats gave unexpected field type '{col_type}', default to JSON String.");
                type_list.push(Value::String("string".to_string()));
            },
        }

        if col_null_count > 0 && !type_list.contains(&Value::String("null".to_string())) {
            // for fields that are not mandatory,
            // having JSON String "null" in Type lists indicates that value can be missing
            type_list.push(Value::String("null".to_string()));
        }

        if col_null_count > 0 && !enum_list.is_empty() {
            // for fields that are not mandatory and actually have enum list generated,
            // having JSON NULL indicates that missing value is allowed
            enum_list.push(Value::Null);
        }

        if !type_list.is_empty() {
            field_map.insert("type".to_string(), Value::Array(type_list.clone()));
        }

        // add an enum or const constraint
        // if enum list is empty, see if we have a const
        if enum_list.is_empty() {
            if const_value != Value::Null {
                field_map.insert("const".to_string(), const_value.clone());
                if !quiet {
                    winfo!("Const generated for field '{header_string}': {const_value:?}");
                }
            }
        } else {
            // sort enum list
            enum_list.sort_unstable_by(|a, b| {
                match (a, b) {
                    (Value::Null, Value::Null) => std::cmp::Ordering::Equal,
                    (Value::Null, _) => std::cmp::Ordering::Less,
                    (_, Value::Null) => std::cmp::Ordering::Greater,
                    (Value::String(a_str), Value::String(b_str)) => a_str.cmp(b_str),
                    (Value::Number(a_num), Value::Number(b_num)) => {
                        // Compare as integers when possible to preserve full
                        // i64/u64 precision; only fall back to f64 for true floats.
                        if let (Some(ai), Some(bi)) = (a_num.as_i64(), b_num.as_i64()) {
                            ai.cmp(&bi)
                        } else if let (Some(au), Some(bu)) = (a_num.as_u64(), b_num.as_u64()) {
                            au.cmp(&bu)
                        } else {
                            a_num
                                .as_f64()
                                .unwrap_or_default()
                                .partial_cmp(&b_num.as_f64().unwrap_or_default())
                                .unwrap_or(std::cmp::Ordering::Equal)
                        }
                    },
                    // Compare types by their "priority"
                    _ => {
                        let type_priority = |v: &Value| match v {
                            Value::Null => 0,
                            Value::Bool(_) => 1,
                            Value::Number(_) => 2,
                            Value::String(_) => 3,
                            Value::Array(_) => 4,
                            Value::Object(_) => 5,
                        };
                        type_priority(a).cmp(&type_priority(b))
                    },
                }
            });

            field_map.insert("enum".to_string(), Value::Array(enum_list.clone()));
            if !quiet {
                winfo!(
                    "Enum list generated for field '{header_string}' ({} value/s)",
                    enum_list.len()
                );
            }
        }

        // add current field definition to properties map
        properties.push((header_string, Value::Object(field_map.clone())));
    }

    Ok(properties)
}

/// The path to read `input` from. No stats are computed for special formats (gzip, zip, Parquet,
/// etc.), so for those this is the temp CSV they are converted to, which is deleted on exit.
pub fn resolve_input(
    input: &str,
    delimiter: Option<Delimiter>,
    memcheck: bool,
) -> CliResult<String> {
    // most conversions load the whole file, so check its size before, not only the CSV's after
    if get_special_format(Path::new(input)) != SpecialFormat::Unknown {
        util::mem_file_check(Path::new(input), false, memcheck)?;
    }
    // the temp CSV is read back with a comma unless --delimiter is given, so write it that way,
    // whatever QSV_DEFAULT_DELIMITER says
    let resolved = Config::new(Some(&input.to_string()))
        .delimiter(delimiter.or(Some(Delimiter(b','))))
        .resolved_path()?;
    Ok(resolved.map_or_else(
        || input.to_string(),
        |path| path.to_string_lossy().into_owned(),
    ))
}

/// (min, max) length in characters of each column in `columns`, keyed by column index.
/// Columns that have no records are left out, so their callers fall back to stats.
fn unicode_length_bounds(
    args: &util::SchemaArgs,
    columns: &[usize],
) -> CliResult<HashMap<usize, (usize, usize)>> {
    if columns.is_empty() {
        return Ok(HashMap::new());
    }
    let rconfig = Config::new(args.arg_input.as_ref())
        .delimiter(args.flag_delimiter)
        .no_headers_flag(args.flag_no_headers);
    let njobs = util::njobs(args.flag_jobs);

    let bounds = match rconfig.indexed()? {
        Some(idx) if njobs > 1 && idx.count() > 1 => {
            let idx_count = idx.count() as usize;
            let chunk_size = util::chunk_size(idx_count, njobs);
            let nchunks = util::num_of_chunks(idx_count, chunk_size);
            (0..nchunks)
                .into_par_iter()
                .map_with(rconfig, |rconf, i| -> CliResult<CharLengthBounds> {
                    let Some(mut idx) = rconf.indexed()? else {
                        return fail_clierror!("Index is no longer available for schema.");
                    };
                    idx.seek((i * chunk_size) as u64)?;
                    let mut bounds = vec![None; columns.len()];
                    for record in idx.byte_records().take(chunk_size) {
                        fold_char_lengths(&mut bounds, columns, &record?)?;
                    }
                    Ok(bounds)
                })
                .try_reduce(
                    || vec![None; columns.len()],
                    |a, b| Ok(merge_char_lengths(a, &b)),
                )?
        },
        _ => {
            let mut rdr = rconfig.reader()?;
            let mut record = ByteRecord::new();
            let mut bounds = vec![None; columns.len()];
            while rdr.read_byte_record(&mut record)? {
                fold_char_lengths(&mut bounds, columns, &record)?;
            }
            bounds
        },
    };

    Ok(columns
        .iter()
        .zip(bounds)
        .filter_map(|(&col, b)| b.map(|b| (col, b)))
        .collect())
}

/// Per measured column, the (min, max) character length seen so far.
type CharLengthBounds = Vec<Option<(usize, usize)>>;

#[inline]
fn fold_char_lengths(
    bounds: &mut [Option<(usize, usize)>],
    columns: &[usize],
    record: &ByteRecord,
) -> CliResult<()> {
    for (bound, &col) in bounds.iter_mut().zip(columns) {
        let field = record.get(col).unwrap_or_default();
        let Ok(s) = simdutf8::basic::from_utf8(field) else {
            let line = record.position().map_or(0, csv::Position::line);
            return fail_clierror!("Invalid UTF-8 in column {} on line {line}.", col + 1);
        };
        let len = s.chars().count();
        *bound = Some(bound.map_or((len, len), |(min, max)| (min.min(len), max.max(len))));
    }
    Ok(())
}

fn merge_char_lengths(mut a: CharLengthBounds, b: &[Option<(usize, usize)>]) -> CharLengthBounds {
    for (x, y) in a.iter_mut().zip(b) {
        *x = match (*x, *y) {
            (Some((amin, amax)), Some((bmin, bmax))) => Some((amin.min(bmin), amax.max(bmax))),
            (x, y) => x.or(y),
        };
    }
    a
}

/// get column selector argument string for the columns whose unique values are needed
/// (low cardinality, constant and, with --strict-formats, String columns)
fn build_low_cardinality_column_selector_arg(
    low_cardinality_column_indices: &mut Vec<u64>,
    enum_cardinality_threshold: u64,
    const_column_indices: &mut Vec<u64>,
    csv_stats: &[StatsData],
    strict_formats: bool,
    ignore_case: bool,
) -> String {
    low_cardinality_column_indices.clear();

    // columns whose unique values we need from cmd::frequency (1-based column selector):
    // low cardinality columns for enum, constant columns for const, and every String column
    // with --strict-formats (format inference) or --ignore-case (stats cardinality is
    // case-sensitive, so a column may only fall under the threshold once case-folded)
    let mut selected_column_indices: Vec<u64> = Vec::new();

    csv_stats.iter().enumerate().for_each(|(i, stat)| {
        let col_index = (i + 1) as u64;
        let col_cardinality = stat.cardinality;

        if col_cardinality == 1 {
            const_column_indices.push(col_index);
            selected_column_indices.push(col_index);
        } else if col_cardinality > 1 && col_cardinality <= enum_cardinality_threshold {
            low_cardinality_column_indices.push(col_index);
            selected_column_indices.push(col_index);
        } else if (strict_formats || ignore_case) && stat.r#type == "String" {
            selected_column_indices.push(col_index);
        }
    });

    debug!("low cardinality columns: {low_cardinality_column_indices:?}");

    // every index is 1-based and at most csv_stats.len(), so its digit count bounds each entry
    let max_digits = csv_stats.len().checked_ilog10().unwrap_or(0) as usize + 1;
    let mut column_select_arg =
        String::with_capacity(selected_column_indices.len() * (max_digits + 1));
    let mut itoa_buf = itoa::Buffer::new();
    for (i, col_index) in selected_column_indices.iter().enumerate() {
        if i > 0 {
            column_select_arg.push(',');
        }
        column_select_arg.push_str(itoa_buf.format(*col_index));
    }

    column_select_arg
}

/// Process-wide lock that serializes `EnvVarGuard`'s `set_var` / `remove_var`
/// calls against each other. It does NOT protect against env reads/writes
/// from code paths that don't go through this guard — see safety notes below.
static ENV_VAR_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// RAII guard that temporarily sets an env var and restores the previous
/// value (or removes the var if it was previously unset) on drop.
/// Panic-safe: ensures the var is restored even if the wrapped call errors.
///
/// The previous value is captured as `OsString` (via `var_os`) so non-UTF8
/// values round-trip correctly on platforms that allow them.
struct EnvVarGuard {
    key:   &'static str,
    prev:  Option<std::ffi::OsString>,
    _lock: std::sync::MutexGuard<'static, ()>,
}

impl EnvVarGuard {
    fn set(key: &'static str, value: &str) -> Self {
        let lock = ENV_VAR_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let prev = std::env::var_os(key);
        // safety: ENV_VAR_LOCK is held for the entire lifetime of this guard,
        // serializing the set/restore against any other EnvVarGuard user.
        // The global Rayon pool may already exist (the earlier stats pass uses it),
        // but its threads are idle here: no parallel work runs while the var is
        // being set, and the frequency workers spawned in get_unique_values only
        // start after this returns and are joined before Drop restores the var.
        // So no thread reads the environment while it is being mutated.
        unsafe { std::env::set_var(key, value) };
        Self {
            key,
            prev,
            _lock: lock,
        }
    }
}

impl Drop for EnvVarGuard {
    fn drop(&mut self) {
        // safety: same as EnvVarGuard::set — ENV_VAR_LOCK is still held via
        // self._lock, so restoring/removing the env var is serialized against
        // other EnvVarGuard users; the frequency workers spawned in
        // get_unique_values have already joined by the time this runs.
        unsafe {
            match self.prev.take() {
                Some(v) => std::env::set_var(self.key, v),
                None => std::env::remove_var(self.key),
            }
        }
    }
}

/// get frequency tables from `cmd::frequency`
/// returns map of unique values keyed by header
fn get_unique_values(
    args: &util::SchemaArgs,
    column_select_arg: &str,
) -> CliResult<HashMap<String, Vec<String>>> {
    // An empty `column_select_arg` must NOT reach cmd::frequency: SelectColumns::parse("")
    // means "select all columns", which would emit enums for every column (#4829).
    if column_select_arg.is_empty() {
        return Ok(HashMap::new());
    }

    // prepare arg for invoking cmd::frequency
    let freq_args = crate::cmd::frequency::Args {
        arg_input: args.arg_input.clone(),
        flag_select: crate::select::SelectColumns::parse(column_select_arg).unwrap(),
        flag_limit: args.flag_enum_threshold as isize,
        flag_unq_limit: args.flag_enum_threshold as usize,
        flag_lmt_threshold: 0,
        flag_rank_strategy: crate::cmd::frequency::RankStrategy::Min,
        flag_pct_dec_places: -5,
        flag_other_sorted: false,
        flag_other_text: "Other".to_string(),
        flag_no_other: false,
        flag_null_sorted: false,
        flag_asc: false,
        flag_null_text: "(NULL)".to_string(),
        flag_no_nulls: true,
        flag_pct_nulls: false,
        flag_no_trim: false,
        flag_ignore_case: args.flag_ignore_case,
        flag_no_float: None,
        #[cfg(feature = "luau")]
        flag_stats_filter: None,
        flag_all_unique_text: "<ALL UNIQUE>".to_string(),
        flag_jobs: Some(util::njobs(args.flag_jobs)),
        flag_output: None,
        flag_no_headers: args.flag_no_headers,
        flag_delimiter: args.flag_delimiter,
        flag_flexible: false,
        flag_memcheck: args.flag_memcheck,
        flag_vis_whitespace: false,
        flag_frequency_jsonl: false,
        flag_high_card_threshold: 1000,
        flag_high_card_pct: 90,
        flag_force: false,
        flag_json: false,
        flag_pretty_json: false,
        flag_no_stats: false,
        flag_toon: false,
        flag_weight: None,
        flag_sketch_method: "exact".to_string(),
        flag_sketch_map_size: 4096,
    };

    // Bypass the stats cache while running our nested frequency pass.
    // The guard restores the prior value (or unsets it) even if `?` below errors.
    let _statscache_guard = EnvVarGuard::set("QSV_STATSCACHE_MODE", "none");
    // Bind the resolved Config so the index and the parallel workers share the
    // same (lazily-resolved) temp path for special-format inputs — see
    // `parallel_ftables`.
    let freq_rconfig = freq_args.rconfig();
    let (headers, ftables, _) = match freq_rconfig.indexed()? {
        Some(idx) => freq_args.parallel_ftables(&idx, &freq_rconfig),
        _ => freq_args.sequential_ftables(),
    }?;

    let unique_values_map = construct_map_of_unique_values(&headers, &ftables)?;
    Ok(unique_values_map)
}

/// construct map of unique values keyed by header
fn construct_map_of_unique_values(
    freq_csv_fields: &ByteRecord,
    frequency_tables: &[Frequencies<Vec<u8>>],
) -> CliResult<HashMap<String, Vec<String>>> {
    let mut unique_values_map: HashMap<String, Vec<String>> = HashMap::new();
    let mut unique_values = Vec::with_capacity(freq_csv_fields.len());
    // iterate through fields and gather unique values for each field
    for (i, header_byte_slice) in freq_csv_fields.iter().enumerate() {
        unique_values.clear();

        for val_byte_vec in frequency_tables[i].unique_values() {
            let val_string = convert_to_string(val_byte_vec.as_slice())?;
            unique_values.push(val_string);
        }

        let header_string = convert_to_string(header_byte_slice)?;

        // sort the values so enum list so schema can be diff'ed between runs
        unique_values.par_sort_unstable();

        // if log::log_enabled!(log::Level::Debug) {
        //     // we do this as this debug is relatively expensive
        //     debug!(
        //         "enum[{header_string}]: len={}, val={:?}",
        //         unique_values.len(),
        //         unique_values
        //     );
        // }
        unique_values_map.insert(header_string, unique_values.clone());
    }
    // dbg!(&unique_values_map);

    Ok(unique_values_map)
}

/// Check if a string is a valid email address using regex
/// This uses a simplified email regex pattern that covers most common cases
#[inline]
fn is_email(value: &str) -> bool {
    if value.is_empty() {
        return false;
    }
    // Email regex pattern: local-part@domain
    // Local part: alphanumeric, dots, hyphens, underscores, plus signs
    // Domain: alphanumeric, dots, hyphens
    // This is a simplified pattern that covers most RFC 5322 compliant emails
    let email_re: &'static Regex =
        regex_oncelock!(r"^[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}$");
    email_re.is_match(value)
}

/// Check if a string is a valid, dotted hostname.
/// A dot is required: any single word ("Alice", "red") is a valid RFC 1123 label,
/// so without it plain-word columns would be constrained to `format: hostname`.
#[inline]
fn is_hostname(value: &str) -> bool {
    if !value.contains('.') {
        return false;
    }
    hostname_validator::is_valid(value)
}

/// Check if a string is a valid IPv4 address
#[inline]
fn is_ipv4(value: &str) -> bool {
    if value.is_empty() {
        return false;
    }
    std::net::Ipv4Addr::from_str(value).is_ok()
}

/// Check if a string is a valid IPv6 address
#[inline]
fn is_ipv6(value: &str) -> bool {
    if value.is_empty() {
        return false;
    }
    std::net::Ipv6Addr::from_str(value).is_ok()
}

/// Infer format for a String field based on all unique values
/// Returns the format string if all values match, None otherwise
/// Checks formats in order: IPv6 → IPv4 → email → hostname (most specific first)
fn infer_format_from_values(values: &[String]) -> Option<&'static str> {
    if values.is_empty() {
        return None;
    }

    // Filter out empty strings
    let non_empty_values: Vec<&str> = values
        .iter()
        .map(std::string::String::as_str)
        .filter(|s| !s.is_empty())
        .collect();

    if non_empty_values.is_empty() {
        return None;
    }

    // Check IPv6 first (most specific)
    if non_empty_values.iter().all(|v| is_ipv6(v)) {
        return Some("ipv6");
    }

    // Check IPv4
    if non_empty_values.iter().all(|v| is_ipv4(v)) {
        return Some("ipv4");
    }

    // Check email
    if non_empty_values.iter().all(|v| is_email(v)) {
        return Some("email");
    }

    // Check hostname
    if non_empty_values.iter().all(|v| is_hostname(v)) {
        return Some("hostname");
    }

    None
}

/// convert byte slice to UTF8 String
#[inline]
fn convert_to_string(byte_slice: &[u8]) -> CliResult<String> {
    // convert csv header to string
    if let Ok(s) = simdutf8::basic::from_utf8(byte_slice) {
        Ok(s.to_string())
    } else {
        let lossy_string = String::from_utf8_lossy(byte_slice);
        fail_clierror!(
            "Can't convert byte slice to utf8 string. slice={byte_slice:?}: {lossy_string}"
        )
    }
}

/// determine required fields
fn get_required_fields(properties_map: &Map<String, Value>) -> Vec<Value> {
    let mut fields: Vec<Value> = Vec::with_capacity(properties_map.len());

    // for CSV, all columns in original input file are assume required
    for key in properties_map.keys() {
        fields.push(Value::String(key.clone()));
    }

    fields
}

/// generate map of regex patterns from selected String column of CSV
fn generate_string_patterns(
    args: &util::SchemaArgs,
    properties_map: &Map<String, Value>,
) -> CliResult<HashMap<String, String>> {
    let mut pattern_map: HashMap<String, String> = HashMap::new();
    if args.flag_pattern_columns.is_unspecified() {
        debug!("no pattern columns selected");
        return Ok(pattern_map);
    }

    let rconfig = Config::new(args.arg_input.as_ref())
        .delimiter(args.flag_delimiter)
        .no_headers_flag(args.flag_no_headers)
        .select(args.flag_pattern_columns.clone());

    let mut rdr = rconfig.reader()?;

    let headers = rdr.byte_headers()?.clone();
    let sel = rconfig.selection(&headers)?;

    if sel.is_empty() {
        debug!("no pattern columns selected");
        return Ok(pattern_map);
    }

    // Map each Header to its unique Set of values
    let mut unique_values_map: HashMap<String, HashSet<String>> = HashMap::new();

    #[allow(unused_assignments)]
    let mut record = csv::ByteRecord::new();
    let mut header_byte_slice: &[u8];
    let mut header_string: String;
    let mut value_string: String;

    while rdr.read_byte_record(&mut record)? {
        for (i, value_byte_slice) in sel.select(&record).enumerate() {
            // get header based on column index in Selection array
            header_byte_slice = headers.get(sel[i]).unwrap();

            // convert header and value byte arrays to UTF8 strings
            header_string = convert_to_string(header_byte_slice)?;

            // pattern validation only applies to String type, so skip if not String
            if !should_emit_pattern_constraint(&properties_map[&header_string]) {
                continue;
            }

            value_string = convert_to_string(value_byte_slice)?;

            let set = unique_values_map.entry(header_string).or_default();
            set.insert(value_string);
        }
    }

    // build regex pattern for each header
    pattern_map.reserve(unique_values_map.len());
    let mut values: Vec<&String>;
    let mut regexp: String;

    for (header, value_set) in &unique_values_map {
        // Convert Set to Vector
        values = Vec::from_iter(value_set);

        // build regex based on unique values
        regexp = RegExpBuilder::from(&values)
            .with_conversion_of_repetitions()
            .with_minimum_repetitions(2)
            .build();

        pattern_map.insert(header.clone(), regexp);
    }

    // debug!("pattern map: {pattern_map:?}");

    Ok(pattern_map)
}

// only emit "pattern" constraint for String fields without enum constraint
fn should_emit_pattern_constraint(field_def: &Value) -> bool {
    let Some(type_list) = field_def.get("type").and_then(Value::as_array) else {
        return false;
    };
    let has_enum = field_def.get("enum").is_some();

    type_list.contains(&Value::String("string".to_string())) && !has_enum
}

/// With --ignore-case, frequency case-folds the unique values, so a String field's enum/const
/// holds lowercased values that the case-sensitive `validate` would reject in the source data.
/// Replace them with an equivalent case-insensitive regex pattern.
fn apply_ignore_case_patterns(properties_map: &mut Map<String, Value>) {
    for (field_name, field_def) in properties_map.iter_mut() {
        let Some(field_map) = field_def.as_object_mut() else {
            continue;
        };

        let values: Vec<String> = if let Some(Value::Array(enum_list)) = field_map.get("enum") {
            // integer enums are not affected by case folding; nulls are already allowed
            // by the "null" type of nullable fields
            if !enum_list.iter().all(|v| v.is_string() || v.is_null()) {
                continue;
            }
            enum_list
                .iter()
                .filter_map(|v| v.as_str().map(ignore_case_literal))
                .collect()
        } else if let Some(Value::String(const_value)) = field_map.get("const") {
            // a --pattern-columns pattern was derived from the original-case values,
            // so it already constrains the field
            if field_map.contains_key("pattern") {
                field_map.remove("const");
                continue;
            }
            vec![ignore_case_literal(const_value)]
        } else {
            continue;
        };

        if values.is_empty() {
            continue;
        }

        field_map.remove("enum");
        field_map.remove("const");
        let pattern = format!("^(?i:{})$", values.join("|"));
        winfo!("Case-insensitive pattern constraint for field '{field_name}': {pattern}");
        field_map.insert("pattern".to_string(), Value::String(pattern));
    }
}

/// Escape a literal for a regex `pattern` outside a character class. Unlike `regex::escape`,
/// only the ECMA-262 syntax characters are escaped: escapes like `\-`, `\#`, `\&` and `\~`
/// are fine in Rust regex but invalid in ECMA-262 unicode mode, which is how other JSON Schema
/// validators (e.g. AJV) compile patterns. Outside a class, those characters are literals in
/// both.
fn escape_regex_literal(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for c in value.chars() {
        if matches!(
            c,
            '\\' | '^' | '$' | '.' | '|' | '?' | '*' | '+' | '(' | ')' | '[' | ']' | '{' | '}'
        ) {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped
}

/// Escape a case-folded value for use inside a `(?i:...)` pattern.
/// `İ` (U+0130) is the only character whose lowercase form is longer than itself: it
/// lowercases to `i` + U+0307 (combining dot above), and no case-insensitive regex maps
/// that back to `İ`. So the source's `İzmir` would not match `(?i:i̇zmir)`; accept both.
fn ignore_case_literal(folded_value: &str) -> String {
    escape_regex_literal(folded_value).replace("i\u{307}", "(?:i\u{307}|\u{130})")
}

#[cfg(test)]
mod tests {
    use super::{StatsData, build_low_cardinality_column_selector_arg};

    fn column(cardinality: u64, r#type: &str) -> StatsData {
        StatsData {
            cardinality,
            r#type: r#type.to_string(),
            ..StatsData::default()
        }
    }

    /// Returns (selector, low cardinality indices, constant indices) with an enum threshold of 5.
    fn select(csv_stats: &[StatsData], strict_formats: bool) -> (String, Vec<u64>, Vec<u64>) {
        let (mut low, mut constant) = (Vec::new(), Vec::new());
        let selector = build_low_cardinality_column_selector_arg(
            &mut low,
            5,
            &mut constant,
            csv_stats,
            strict_formats,
            false,
        );
        (selector, low, constant)
    }

    #[test]
    fn column_selector_lists_needed_columns_one_based() {
        // no columns, and no column that needs unique values
        assert_eq!(select(&[], false).0, "");
        assert_eq!(select(&[column(100, "Integer")], false).0, "");

        // a single selected column
        assert_eq!(
            select(&[column(100, "Integer"), column(3, "String")], false),
            ("2".to_string(), vec![2], vec![])
        );

        // constant and low cardinality columns, skipping high cardinality ones
        assert_eq!(
            select(
                &[
                    column(1, "String"),
                    column(100, "Integer"),
                    column(4, "String")
                ],
                false
            ),
            ("1,3".to_string(), vec![3], vec![1])
        );

        // --strict-formats adds high cardinality String columns, but not Integer ones
        assert_eq!(
            select(&[column(100, "String"), column(100, "Integer")], true).0,
            "1"
        );

        // two-digit column numbers
        let csv_stats: Vec<StatsData> = (0..12).map(|_| column(1, "String")).collect();
        assert_eq!(select(&csv_stats, false).0, "1,2,3,4,5,6,7,8,9,10,11,12");
    }
}
