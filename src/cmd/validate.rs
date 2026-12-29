pub(crate) static USAGE: &str = r#"
Validates CSV data using two main modes:

JSON SCHEMA VALIDATION MODE:
===========================

This mode is invoked if a JSON Schema file (draft 2020-12) is provided.

The CSV data is validated against the JSON Schema. If the CSV data is valid, no output
files are created and the command returns an exit code of 0.

If invalid records are found, they are put into an "invalid" file, with the rest of the
records put into a "valid"" file.

A "validation-errors.tsv" report is also created with the following columns:

  * row_number: the row number of the invalid record
  * field: the field name of the invalid field
  * error: a validation error message detailing why the field is invalid

It uses the JSON Schema Validation Specification (draft 2020-12) to validate the CSV.
It validates the structure of the file, as well as the data types and domain/range of the fields.
See https://json-schema.org/draft/2020-12/json-schema-validation.html

A cell is read as the JSON type its column's `type` allows. Without a `type`, it is taken from the
column's `enum` or `const` values, or from its `oneOf`/`anyOf` subschemas. Coded values can have
labels, which the error messages then show:

    "status": { "oneOf": [ { "const": 1, "title": "Active" }, { "const": 2, "title": "Offline" } ] }

qsv supports a custom format - `currency`. This format will only accept a valid currency, defined as:

 1. ISO Currency Symbol (optional): This is the ISO 4217 three-character code or currency symbol
    (e.g. USD, EUR, JPY, $, €, ¥, etc.)
 2. Amount: This is the numerical value of the currency. More than 2 decimal places are allowed.
 3. Formats: Valid currency formats include:
      Standard: $1,000.00 or USD1000.00
      Negative amounts: ($100.00) or -$100.00
      Different styles: 1.000,00 (used in some countries for euros)

qsv also supports two custom keywords - `dynamicEnum` and `uniqueCombinedWith`.

dynamicEnum
===========
`dynamicEnum` allows for dynamic validation against a reference CSV file.
It can be used to validate against a set of values unknown at the time of schema creation or
when the set of valid values is dynamic or too large to hardcode into the JSON Schema with `enum`.
The reference CSV file can be local or a URL (http/https, dathere & ckan schemes supported).
The "dynamicEnum" value has the form:

  // qsvlite binary variant only supports URIs which can be files on the local filesystem
  // or remote files (http and https schemes supported)
  dynamicEnum = "URI|colname" where colname is the column name or column index (0-based)

    // use data.csv from the current working directory; use the 1st column for validation
    dynamicEnum = "data.csv"

    // use data.csv in /lookup_dir directory; use the column "Agency" for validation
    dynamicEnum = "/lookupdir/data.csv|Agency"

    // get data.csv; use the 3rd column for validation (2 as the col index is 0-based)
    dynamicEnum = "https://example.com/data.csv|2"

  // on other qsv binary variants, dynamicEnum has expanded caching functionality
  dynamicEnum = "[cache_name;cache_age]|URI|colname" where cache_name and cache_age are optional

    // use data.csv from current working directory; cache it as data with a default
    // cache age of 3600 seconds i.e. the cached data.csv expires after 1 hour
    dynamicEnum = "data.csv"

    // get data.csv; cache it as custom_name, cache age 600 seconds
    dynamicEnum = "custom_name;600|https://example.com/data.csv"

    // get data.csv; cache it as data, cache age 800 seconds
    dynamicEnum = ";800|https://example.com/data.csv"

    // get the top matching result for nyc_neighborhoods (signaled by trailing ?),
    // cache it as nyc_neighborhood_data.csv (NOTE: cache name is required when using CKAN scheme)
    // with a default cache age of 3600 seconds
    // be sure to set --ckan-api, otherwise it will default to datHere's CKAN (data.dathere.com)
    dynamicEnum = "nyc_neighborhood_data|ckan:://nyc_neighborhoods?"

    // get CKAN resource with id 1234567, cache it as resname, 3600 secs cache age
    // note that if the resource is a private resource, you'll need to set --ckan-token
    dynamicEnum = "resname|ckan:://1234567"

    // same as above but with a cache age of 100 seconds; use the borough column for validation
    dynamicEnum = "resname;100|ckan:://1234567|borough

    // get us_states.csv from datHere lookup tables
    dynamicEnum = "dathere://us_states.csv"

If colname is not specified, the first column of the CSV file is read and used for validation.

Values are compared as text, so `dynamicEnum` works on integer and number columns too (`1` in
the data matches `1` in the reference file). In a boolean column, a cell matches either spelling
of its value (`true` or `1`, `false` or `0`). Empty cells are not looked up: whether they are
allowed is up to the column's `type` (e.g. ["string", "null"]).

uniqueCombinedWith
==================
`uniqueCombinedWith` allows you to validate that combinations of values across specified columns
are unique. It can be used with either column names or column indices (0-based). For example:

    // Validate that combinations of name and email are unique
    uniqueCombinedWith = ["name", "email"]

    // Validate that combinations of columns at indices 1 and 2 are unique
    uniqueCombinedWith = [1, 2]

    // Validate that the combinations of named and indexed columns are unique
    uniqueCombinedWith = ["name", 2]

Every listed column must exist: a name missing from the CSV header, or an index past its last
column, stops validation with an error. So does an index whose header name a later column
repeats, as the row then holds only the later column's value.

When a duplicate combination is found, the validation will fail and the error message will indicate
which columns had duplicate combinations (named columns first, then indexed columns). The invalid
records will be written to the .invalid file, while valid records will be written to the .valid file.
Rows are checked in file order, so the first row with a combination is valid and its later
duplicates are invalid. To keep that order, a schema using `uniqueCombinedWith` is validated
on a single thread.

`uniqueCombinedWith` complements the standard `uniqueItems` keyword, which can only validate
uniqueness across a single column.

-------------------------------------------------------

You can create a JSON Schema file from a reference CSV file using the `qsv schema` command.
Once the schema is created, you can fine-tune it to your needs and use it to validate other CSV
files that have the same structure.

Be sure to select a "training" CSV file that is representative of the data you want to validate
when creating a schema. The data types, domain/range and regular expressions inferred from the
reference CSV file should be appropriate for the data you want to validate.

Typically, after creating a schema, you should edit it to fine-tune each field's inferred
validation rules.

For example, if we created a JSON schema file called "reference.schema.json" using the `schema` command.
And want to validate "mydata.csv" which we know has validation errors, the output files from running
`qsv validate mydata.csv reference.schema.json` are:

  * mydata.csv.valid
  * mydata.csv.invalid
  * mydata.csv.validation-errors.tsv

With an exit code of 1 to indicate a validation error.

If we validate another CSV file, "mydata2.csv", which we know is valid, there are no output files,
and the exit code is 0.

If piped from stdin, the filenames will use `stdin.csv` as the base filename. For example:
  `cat mydata.csv | qsv validate reference.schema.json`

   * stdin.csv.valid
   * stdin.csv.invalid
   * stdin.csv.validation-errors.tsv


JSON SCHEMA SCHEMA VALIDATION SUBMODE:
---------------------------------------
`validate` also has a `schema` subcommand to validate JSON Schema files themselves. E.g.
     `qsv validate schema myjsonschema.json`
     // ignore format validation
     `qsv validate schema --no-format-validation myjsonschema.json`
     // check that its patterns compile with the fancy regex engine
     `qsv validate schema --fancy-regex myjsonschema.json`
The schema is compiled with the same options as JSON Schema validation mode, so qsv's custom
"currency" format is recognized and the regex options apply.

It also warns about rules that are valid but probably mistakes. The exit code stays 0:
  * rules that no value can satisfy, such as a minimum above the maximum, or an enum whose
    values are all longer than maxLength. If the column allows empty cells, only those
    can pass. If it doesn't and the column is required, no row can pass.
  * rules that accept every value, such as "minLength": 0 or "pattern": ".*".
Use --quiet to turn these warnings off.

RFC 4180 VALIDATION MODE:
========================

If run without a JSON Schema file, the CSV is validated for RFC 4180 CSV standard compliance
(see https://github.com/dathere/qsv#rfc-4180-csv-standard).

It also confirms if the CSV is UTF-8 encoded.

For both modes, returns exit code 0 when the CSV file is valid, exitcode > 0 otherwise.
If all records are valid, no output files are produced.

Examples:

  # Validate a CSV file. Use this to check if a CSV file is readable by qsv.
  qsv validate data.csv

  # Quarantine rows with the wrong number of columns instead of aborting.
  # Well-formed rows go to data.csv.valid; ragged rows go to data.csv.invalid.
  qsv validate --split-ragged data.csv

  # Skip '#'-prefixed comment lines while quarantining ragged rows.
  # validate has no parser-config options of its own, but it honors the global
  # QSV_COMMENT_CHAR environment variable in BOTH validation modes. Commented lines
  # (including a commented header) are skipped - they are NOT written to the .valid file.
  QSV_COMMENT_CHAR='#' qsv validate --split-ragged data.tsv

  # For CSV dialects validate cannot express (custom quote/escape characters,
  # preamble/epilogue lines, non-UTF-8 encodings), normalize with `qsv input` FIRST,
  # then validate the normalized output. Note that `qsv input` aborts on ragged rows,
  # so this ordering only works on files that are not ragged.
  qsv input --quote "'" --escape '\' --comment '#' data.tsv -o normalized.csv
  qsv validate normalized.csv

  # Validate a TSV file against a JSON Schema
  qsv validate data.tsv schema.json

  # Validate multiple CSV files using various dialects against a JSON Schema
  qsv validate data1.csv data2.tab data3.ssv schema.json

  # Validate all CSV files in a directory against a JSON Schema
  qsv validate /path/to/csv_directory schema.json

  # Validate CSV files listed in a '.infile-list' file against a JSON Schema
  qsv validate files.infile-list schema.json

  # Also write the errors as a SARIF log, for code scanning tools like GitHub code scanning.
  # --split-ragged reports ragged rows instead of stopping before the SARIF log is written.
  qsv validate --split-ragged data.csv schema.json --sarif validate.sarif

  # For a sample CSV, its schema, the SARIF log qsv writes for them and a GitHub Actions
  # workflow that uploads it to code scanning, see
  # https://github.com/dathere/qsv/tree/master/resources/examples/validate-sarif

For more examples, see the tests included in this file (denoted by '#[test]') or see
https://github.com/dathere/qsv/blob/master/tests/test_validate.rs.
See also https://github.com/dathere/qsv/wiki/Validation-and-Schema#validate

Usage:
    qsv validate schema [options] [<json-schema>]
    qsv validate [options] [<input>...]
    qsv validate [options] [<input>] <json-schema>
    qsv validate --help

Validate arguments:
    <input>...                 Input CSV file(s) to validate. If not provided, will read from stdin.
                               If input is a directory, all files in the directory will be validated.
                               If the input is a file with a '.infile-list' extension, the file will
                               be read as a list of input files. If the input are snappy-compressed
                               files(s), it will be decompressed automatically.
                               Extended Input Support is only available for RFC 4180 validation mode.
    <json-schema>              JSON Schema file to validate against. If not provided, `validate`
                               will run in RFC 4180 validation mode. The file can be a local file
                               or a URL (http and https schemes supported).

Validate options:
    --trim                     Trim leading and trailing whitespace from fields before validating.
    --no-format-validation     Disable JSON Schema format validation. Ignores all JSON Schema
                               "format" keywords (e.g. date,email, uri, currency, etc.). This is
                               useful when you want to validate the structure of the CSV file
                               w/o worrying about the data types and domain/range of the fields.
                               Without this option, a "format" that qsv does not know (e.g. a
                               typo like "emial") is not checked, and a warning names it.
    --fail-fast                Stops on first error.
    --mask-values              Write "value" in place of the field values quoted in JSON Schema
                               validation error messages, so the error report and the SARIF log
                               don't repeat the data itself (e.g. personally identifiable info).
                               The invalid records file still holds the full rows.
                               Only for JSON Schema validation mode.
    --valid <suffix>           Valid record output file suffix. [default: valid]
    --invalid <suffix>         Invalid record output file suffix. [default: invalid]
    --split-ragged             Opt-in mode: instead of aborting on the first row with the wrong
                               number of columns (a "ragged" row), write well-formed rows to the
                               '<input>.<valid>' file and the ragged rows to the '<input>.<invalid>'
                               file, with a report appended to '<input>.validation-errors.tsv'.
                               Returns a non-zero exit code when any ragged row is found.
                               Only column-count mismatches are diverted; malformed quoting and
                               non-UTF-8 data still abort validation. Works in both RFC 4180 and
                               JSON Schema validation modes. The split files are written next to
                               each input file, so this is intended for on-disk file input(s).
                               A compressed input keeps its full name (data.csv.sz.valid). In RFC
                               4180 mode, which checks every entry in a zip archive, an entry is
                               named for both (data.zip.data.csv.valid; data.zip.sub/x.csv.valid
                               for an entry in a folder). Piped stdin's are 'stdin.csv.*' in the
                               current directory. If any split file would be written twice, or
                               would overwrite an input, nothing is written.
    --json                     When validating without a JSON Schema, return the RFC 4180 check
                               as a JSON file instead of a message.
    --pretty-json              Same as --json, but pretty printed.
    --valid-output <file>      Change validation mode behavior so if ALL rows are valid, to pass it to
                               output, return exit code 1, and set stderr to the number of valid rows.
                               Setting this will override the default behavior of creating
                               a valid file only when there are invalid records.
                               To send valid records to stdout, use `-` as the filename.
    --sarif <file>             Also write the validation errors to <file> as a SARIF 2.1.0 log,
                               the standard format for static analysis results. Code scanning
                               tools (e.g. GitHub code scanning) and other SARIF viewers can read
                               it, so it also works as a general data validation report.
                               Each invalid field is a result, pointing at the line where its row
                               starts. Unlike the other output files, it is written even when all
                               rows are valid (with no results), so a CI run clears earlier
                               findings. Only for JSON Schema validation mode with a file input
                               (not stdin). See https://www.oasis-open.org/standard/sarif-v2-1-0/
    --sarif-max-results <n>    The most results that --sarif writes; past it, the log notes that
                               results were cut. The default is GitHub code scanning's limit per
                               run, which rejects a log with more. Other tools may accept more.
                               Set to 0 for no limit.
                               [default: 25000]
    -j, --jobs <arg>           The number of jobs to run in parallel.
                               When not set, the number of jobs is set to the
                               number of CPUs detected.
    -b, --batch <size>         The number of rows per batch to load into memory,
                               before running in parallel. Automatically determined
                               for CSV files with more than 50000 rows.
                               Set to 0 to load all rows in one batch.
                               Set to 1 to force batch optimization even for files with
                               less than 50000 rows. [default: 50000]

                               FANCY REGEX OPTIONS:
    --fancy-regex              Use the fancy regex engine instead of the default regex engine
                               for validation.
                               The fancy engine supports advanced regex features such as
                               lookaround and backreferences, but is not as performant as
                               the default regex engine which guarantees linear-time matching,
                               prevents DoS attacks, and is more efficient for simple patterns.
    --backtrack-limit <limit>  Set the approximate number of backtracking steps allowed.
                               This is only used when --fancy-regex is set.
                               [default: 1000000]

                               OPTIONS FOR BOTH REGEX ENGINES:
    --size-limit <mb>          Set the approximate size limit, in megabytes, of a compiled regex.
                               [default: 50]
    --dfa-size-limit <mb>      Set the approximate capacity, in megabytes, of the cache of transitions
                               used by the engine's lazy Discrete Finite Automata.
                               [default: 10]

    --offline                  Do not resolve "$ref"s to schemas outside the JSON Schema file,
                               whether they are URLs or local files; a schema that has them
                               fails to compile. Use this with JSON Schemas you do not trust.
                               The JSON Schema file itself and dynamicEnum lookups are still
                               loaded as usual.
    --timeout <seconds>        Timeout for downloading json-schemas on URLs and for
                               'dynamicEnum' lookups on URLs. If 0, no timeout is used.
                               [default: 30]
    --cache-dir <dir>          The directory to use for caching downloaded dynamicEnum resources.
                               If the directory does not exist, qsv will attempt to create it.
                               If the QSV_CACHE_DIR envvar is set, it will be used instead.
                               Not available on qsvlite.
                               [default: ~/.qsv-cache]
    --ckan-api <url>           The URL of the CKAN API to use for downloading dynamicEnum
                               resources with the "ckan://" scheme.
                               If the QSV_CKAN_API envvar is set, it will be used instead.
                               Not available on qsvlite.
                               [default: https://data.dathere.com/api/3/action]
    --ckan-token <token>       The CKAN API token to use. Only required if downloading
                               private resources.
                               If the QSV_CKAN_TOKEN envvar is set, it will be used instead.
                               Not available on qsvlite.

                                EMAIL VALIDATION OPTIONS:
    --email-required-tld        Require the email to have a valid Top-Level Domain (TLD)
                                (e.g. .com, .org, .net, etc.).
                                e.g. "john.doe@example" is VALID if this option is NOT set.
    --email-display-text        Allow display text in emails.
                                e.g. "John Doe <john.doe@example.com>" is INVALID if this option is NOT set.
    --email-min-subdomains <n>  Minimum number of subdomains required in the email.
                                e.g. "jdoe@example.com" is INVALID if this option is set to 3,
                                but "jdoe@sub.example.com" is VALID.
                                [default: 2]
    --email-domain-literal      Allow domain literals in emails.
                                e.g. "john.doe@[127.0.0.1]" is VALID if this option is set.

Common options:
    -h, --help                 Display this message
    -n, --no-headers           When set, the first row will not be interpreted
                               as headers. It will be validated with the rest
                               of the rows. Otherwise, the first row will always
                               appear as the header row in the output.
                               Note that this option is only valid when running
                               in RFC 4180 validation mode as JSON Schema validation
                               requires headers.
    -d, --delimiter <arg>      The field delimiter for reading CSV data.
                               Must be a single character.
    --quote <arg>              The quote character for reading CSV data. When
                               this, --escape or --no-quoting is set to other than
                               its default, an index is not used. Whatever the
                               quoting read, the valid and invalid split files are
                               written quoted with ", escaped by doubling it. [default: "]
    --escape <arg>             The escape character for reading CSV data, for data that
                               escapes quotes as \" instead of "". When not set, quotes
                               are escaped by doubling them.
    --no-quoting               Read quote characters as ordinary data.
    -p, --progressbar          Show progress bars. Not valid for stdin.
    -q, --quiet                Do not display validation summary message, nor the warnings of the
                               schema subcommand.
"#;

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    env,
    fmt::Write as _,
    fs::File,
    io::{BufRead, BufReader, BufWriter, IsTerminal, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    str,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, AtomicU16, Ordering},
    },
};

use bitvec::prelude::*;
use csv::ByteRecord;
use foldhash::{HashSet, HashSetExt};
use indicatif::HumanCount;
#[cfg(any(feature = "feature_capable", feature = "lite"))]
use indicatif::{ProgressBar, ProgressDrawTarget};
use jsonschema::{
    EmailOptions, FancyRegex, JsonType, Keyword, PatternOptions, Regex, Retrieve, ValidationError,
    ValidationOptions, Validator,
    canonical::{self, UnsatisfiableReason},
    error::{TypeKind, ValidationErrorKind},
    json::{Json, JsonNumber, Node, Object, SerdeJson},
    paths::Location,
};
use log::debug;
use qsv_currency::Currency;
use rayon::{
    iter::{IndexedParallelIterator, ParallelIterator},
    prelude::IntoParallelRefIterator,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
#[cfg(feature = "lite")]
use tempfile::NamedTempFile;

#[cfg(not(feature = "lite"))]
use crate::lookup;
#[cfg(not(feature = "lite"))]
use crate::lookup::{LookupTableOptions, load_lookup_table};
use crate::{
    CliError, CliResult,
    config::{
        Config, DEFAULT_RDR_BUFFER_CAPACITY, DEFAULT_WTR_BUFFER_CAPACITY, Delimiter, SpecialFormat,
        get_special_format, is_snappy_extension,
    },
    util::{self, InputSource},
};

static TIMEOUT_SECS: AtomicU16 = AtomicU16::new(30);

/// `--mask-values`. A static because keyword validators are built by plain factory functions;
/// `dynamicEnum` reads it to leave the cell out of its message, which jsonschema's masking
/// can't reach (it prints custom keyword messages verbatim).
static MASK_VALUES: AtomicBool = AtomicBool::new(false);
/// jsonschema's own default placeholder, so built-in and custom keyword messages read alike
const MASK_PLACEHOLDER: &str = "value";

#[cfg(not(feature = "lite"))]
static QSV_CACHE_DIR: OnceLock<String> = OnceLock::new();

#[cfg(not(feature = "lite"))]
static CKAN_API: OnceLock<String> = OnceLock::new();

#[cfg(not(feature = "lite"))]
static CKAN_TOKEN: OnceLock<Option<String>> = OnceLock::new();
static DELIMITER: OnceLock<Option<Delimiter>> = OnceLock::new();
/// The CSV header, for `uniqueCombinedWith` to check and resolve its columns when compiled.
static UNIQUE_COMBINED_HEADERS: OnceLock<Vec<String>> = OnceLock::new();

/// write to stderr and `log::error`, using `ValidationError`
macro_rules! fail_validation_error {
    ($($t:tt)*) => {{
        use log::error;
        let err = format!($($t)*);
        error!("{err}");
        Err(ValidationError::custom(err))
    }};
}

#[derive(Deserialize)]
#[allow(dead_code)]
struct Args {
    cmd_schema:                bool,
    flag_trim:                 bool,
    flag_no_format_validation: bool,
    flag_fail_fast:            bool,
    flag_mask_values:          bool,
    flag_valid:                Option<String>,
    flag_invalid:              Option<String>,
    flag_split_ragged:         bool,
    flag_json:                 bool,
    flag_pretty_json:          bool,
    flag_valid_output:         Option<String>,
    flag_sarif:                Option<String>,
    flag_sarif_max_results:    usize,
    flag_jobs:                 Option<usize>,
    flag_batch:                usize,
    flag_no_headers:           bool,
    flag_delimiter:            Option<Delimiter>,
    flag_quote:                Delimiter,
    flag_escape:               Option<Delimiter>,
    flag_no_quoting:           bool,
    flag_progressbar:          bool,
    flag_quiet:                bool,
    arg_input:                 Vec<std::path::PathBuf>,
    arg_json_schema:           Option<String>,
    flag_fancy_regex:          bool,
    flag_backtrack_limit:      usize,
    flag_offline:              bool,
    flag_size_limit:           usize,
    flag_dfa_size_limit:       usize,
    flag_timeout:              u16,
    flag_cache_dir:            String,
    flag_ckan_api:             String,
    flag_ckan_token:           Option<String>,
    flag_email_required_tld:   bool,
    flag_email_display_text:   bool,
    flag_email_min_subdomains: usize,
    flag_email_domain_literal: bool,
}

impl Args {
    /// `rconfig` reading with the --quote, --escape and --no-quoting settings.
    fn with_quoting(&self, rconfig: Config) -> Config {
        let rconfig = rconfig
            .quote(self.flag_quote.as_byte())
            .quoting(!self.flag_no_quoting);
        match self.flag_escape {
            Some(escape) => rconfig.escape(Some(escape.as_byte())).double_quote(false),
            None => rconfig,
        }
    }
}

/// The non-string JSON types a column's schema allows (its `type`, or else those its `enum`,
/// `const`, `oneOf` and `anyOf` imply, ignoring "null"). A cell
/// reads as a number when numbers are allowed and it parses as one, else as a boolean when
/// booleans are, else as a string; so `["boolean", "integer"]` and `["integer", "boolean"]`
/// read alike. No flags (a "string" column, or no usable `type`) reads every cell as a string.
#[derive(Clone, Copy, Default)]
struct JSONtypes {
    integer: bool,
    number:  bool,
    boolean: bool,
}

impl JSONtypes {
    /// Fold one `type` name in; "string", "null" and non-scalar types add nothing, as a cell
    /// that matches no allowed scalar reads as a string anyway.
    fn allow(&mut self, type_name: &str) {
        match type_name {
            "integer" => self.integer = true,
            "number" => self.number = true,
            "boolean" => self.boolean = true,
            _ => {},
        }
    }

    /// Fold in a `type` keyword: one name, or an array of them.
    fn allow_type_def(&mut self, type_def: &Value) {
        match type_def {
            Value::String(type_name) => self.allow(type_name),
            Value::Array(type_names) => {
                for type_name in type_names.iter().filter_map(Value::as_str) {
                    self.allow(type_name);
                }
            },
            _ => {},
        }
    }
}

#[derive(Serialize, Deserialize)]
struct RFC4180Struct {
    delimiter_char: char,
    header_row:     bool,
    // null under --no-quoting
    quote_char:     Option<char>,
    num_records:    u64,
    num_fields:     u64,
    fields:         Vec<String>,
}

impl From<ValidationError<'_>> for CliError {
    fn from(err: ValidationError) -> CliError {
        CliError::Other(format!("{err}"))
    }
}

#[inline]
/// Checks if a given string represents a valid currency format.
fn currency_format_checker(s: &str) -> bool {
    Currency::from_str(s).is_ok_and(|c| {
        if c.symbol().is_empty() {
            true // allow empty currency symbol
        } else {
            qsv_currency::Currency::is_iso_currency(&c)
        }
    })
}

/// Validates a `ByteRecord` in place, without building a `serde_json::Value` for it: a column
/// index picks a field, and the declared type from `get_json_types` says how to read it.
mod csv_json {
    use std::borrow::Cow;

    use csv::ByteRecord;
    use foldhash::{HashMap, HashMapExt};
    use jsonschema::{
        json::{Array, Json, JsonNumber, Node, NodeIdentity, Object},
        types::JsonType,
    };
    use serde_json::{Map, Number, Value};

    use super::JSONtypes;

    struct Column<'h> {
        name: &'h str,
        kind: JSONtypes,
    }

    /// The header row as the object every record reads as: `columns` by field position,
    /// `by_name` for lookups, `members` for iteration. A repeated header keeps one member at
    /// its first position, holding the last field, as `serde_json::Map::insert` did.
    pub struct Columns<'h> {
        columns: Vec<Column<'h>>,
        by_name: HashMap<&'h str, u32>,
        members: Vec<u32>,
    }

    impl<'h> Columns<'h> {
        pub fn new(header_types: &'h [(String, JSONtypes)]) -> Self {
            let columns: Vec<Column<'h>> = header_types
                .iter()
                .map(|(name, kind)| Column {
                    name: name.as_str(),
                    kind: *kind,
                })
                .collect();
            let mut by_name = HashMap::with_capacity(columns.len());
            let mut members: Vec<u32> = Vec::with_capacity(columns.len());
            for (index, column) in columns.iter().enumerate() {
                match by_name.insert(column.name, index as u32) {
                    None => members.push(index as u32),
                    Some(shadowed) => {
                        let position = members
                            .iter()
                            .position(|member| *member == shadowed)
                            .expect("every inserted field is a member");
                        members[position] = index as u32;
                    },
                }
            }
            Self {
                columns,
                by_name,
                members,
            }
        }

        /// CSV fields, duplicate header names counted separately.
        pub fn field_count(&self) -> usize {
            self.columns.len()
        }

        /// Distinct header names, ie the row object's member count.
        fn len(&self) -> usize {
            self.members.len()
        }
    }

    /// Whether every field slices out of `text` on a char boundary. Two adjacent fields can
    /// hold the halves of one multi-byte sequence, valid only once concatenated.
    fn fields_aligned(text: &str, record: &ByteRecord, field_count: usize) -> bool {
        // fields are contiguous, so walking the lengths visits every boundary
        let mut offset = 0;
        for field in record.iter().take(field_count) {
            if offset != 0 && !text.is_char_boundary(offset) {
                return false;
            }
            offset += field.len();
        }
        true
    }

    enum RowText<'a> {
        /// The whole record as one `&str`; fields slice out of it by byte range.
        Borrowed(&'a str),
        /// One lossily-decoded string per field, when the row is not valid UTF-8.
        Lossy(Vec<String>),
    }

    /// Holds the row's decode so the nodes can borrow from it.
    pub struct Row<'a> {
        columns: &'a Columns<'a>,
        record:  &'a ByteRecord,
        text:    RowText<'a>,
    }

    impl<'a> Row<'a> {
        pub fn new(columns: &'a Columns<'a>, record: &'a ByteRecord) -> Self {
            // one SIMD pass for the whole row, instead of one per field
            let text = match simdutf8::basic::from_utf8(record.as_slice()) {
                Ok(text) if fields_aligned(text, record, columns.field_count()) => {
                    RowText::Borrowed(text)
                },
                // Lossy replacement shifts byte offsets, so decode field by field instead.
                _ => RowText::Lossy(
                    record
                        .iter()
                        .take(columns.field_count())
                        .map(|field| String::from_utf8_lossy(field).into_owned())
                        .collect(),
                ),
            };
            Self {
                columns,
                record,
                text,
            }
        }

        pub fn node(&'a self) -> CsvNode<'a> {
            CsvNode::Row(self)
        }

        fn field_text(&self, position: usize) -> &str {
            // the reader rejects short records, and `Row::new` checked every field boundary
            match &self.text {
                RowText::Borrowed(text) => {
                    &text[self.record.range(position).expect("field present")]
                },
                RowText::Lossy(fields) => &fields[position],
            }
        }
    }

    pub struct CsvJson;

    impl Json for CsvJson {
        type Node<'a> = CsvNode<'a>;
        type PreparedKey = String;
        type StringBuffer = String;

        fn prepare_key(key: &str) -> String {
            key.to_owned()
        }

        fn with_string_node<T>(
            buffer: &mut String,
            string: &str,
            f: impl FnOnce(CsvNode<'_>) -> T,
        ) -> T {
            buffer.clear();
            buffer.push_str(string);
            f(CsvNode::Str(buffer.as_str()))
        }
    }

    #[derive(Clone, Copy)]
    pub enum CsvNode<'a> {
        Row(&'a Row<'a>),
        Field {
            row:      &'a Row<'a>,
            position: u32,
            kind:     Kind<'a>,
        },
        /// For `propertyNames`.
        Str(&'a str),
    }

    /// What a cell holds, once its text is read against its declared type. Resolved once when
    /// the node is built and read by every accessor, so `json_type` cannot name a type that
    /// `as_string`/`as_number`/`as_boolean` then refuse to hand over.
    #[derive(Clone, Copy)]
    pub enum Kind<'a> {
        Null,
        Str(&'a str),
        Number(CsvNumber<'a>),
        Boolean(bool),
    }

    impl<'a> Kind<'a> {
        pub fn resolve(text: &'a str, declared: JSONtypes) -> Self {
            if text.is_empty() {
                return Kind::Null;
            }
            // numbers first, so "1" in an integer-or-boolean column is the integer 1
            if declared.number
                && let Some(number) = CsvNumber::number(text)
            {
                return Kind::Number(number);
            }
            if declared.integer
                && let Some(number) = CsvNumber::integer(text)
            {
                return Kind::Number(number);
            }
            if declared.boolean {
                match text {
                    "true" | "1" => return Kind::Boolean(true),
                    "false" | "0" => return Kind::Boolean(false),
                    _ => {},
                }
            }
            // a string, or uncastable to any allowed type: it reads as the string it is, and
            // `type` rejects it if strings are not allowed
            Kind::Str(text)
        }
    }

    impl<'a> CsvNode<'a> {
        fn field(row: &'a Row<'a>, position: usize) -> Self {
            CsvNode::Field {
                row,
                position: position as u32,
                kind: Kind::resolve(row.field_text(position), row.columns.columns[position].kind),
            }
        }

        fn kind(&self) -> Option<Kind<'a>> {
            match self {
                CsvNode::Row(_) => None,
                CsvNode::Str(string) => Some(Kind::Str(string)),
                CsvNode::Field { kind, .. } => Some(*kind),
            }
        }

        pub fn as_str_field(&self) -> Option<&'a str> {
            match self.kind()? {
                Kind::Str(text) => Some(text),
                _ => None,
            }
        }
    }

    impl<'a> Node<'a, CsvJson> for CsvNode<'a> {
        type Array = NoArray<'a>;
        type Number = CsvNumber<'a>;
        type Object = CsvRow<'a>;

        fn as_object(&self) -> Option<CsvRow<'a>> {
            match self {
                CsvNode::Row(row) => Some(CsvRow(row)),
                _ => None,
            }
        }

        // A CSV row is flat.
        fn as_array(&self) -> Option<NoArray<'a>> {
            None
        }

        fn as_string(&self) -> Option<Cow<'a, str>> {
            self.as_str_field().map(Cow::Borrowed)
        }

        fn as_number(&self) -> Option<CsvNumber<'a>> {
            match self.kind()? {
                Kind::Number(number) => Some(number),
                _ => None,
            }
        }

        fn as_boolean(&self) -> Option<bool> {
            match self.kind()? {
                Kind::Boolean(value) => Some(value),
                _ => None,
            }
        }

        fn is_null(&self) -> bool {
            matches!(self.kind(), Some(Kind::Null))
        }

        fn is_string(&self) -> bool {
            self.as_str_field().is_some()
        }

        fn json_type(&self) -> JsonType {
            match self.kind() {
                None => JsonType::Object,
                Some(Kind::Null) => JsonType::Null,
                Some(Kind::Str(_)) => JsonType::String,
                Some(Kind::Number(_)) => JsonType::Number,
                Some(Kind::Boolean(_)) => JsonType::Boolean,
            }
        }

        fn string_length(&self) -> Option<u64> {
            self.as_str_field()
                .map(|string| bytecount::num_chars(string.as_bytes()) as u64)
        }

        // only the whole row needs a `Value`
        fn equals_value(&self, expected: &Value) -> bool {
            match self.kind() {
                None => jsonschema::json::cmp::equal(&self.to_value(), expected),
                Some(Kind::Null) => expected.is_null(),
                Some(Kind::Str(text)) => expected.as_str() == Some(text),
                Some(Kind::Boolean(value)) => expected.as_bool() == Some(value),
                Some(Kind::Number(number)) => match expected {
                    // JSON Schema compares numbers mathematically, across spellings
                    Value::Number(expected) => {
                        jsonschema::json::cmp::equal_numbers(&number, expected)
                    },
                    _ => false,
                },
            }
        }

        fn to_value(&self) -> Cow<'a, Value> {
            Cow::Owned(match self {
                CsvNode::Row(row) => Value::Object(
                    row.columns
                        .members
                        .iter()
                        .map(|&member| {
                            let position = member as usize;
                            (
                                row.columns.columns[position].name.to_owned(),
                                CsvNode::field(row, position).to_value().into_owned(),
                            )
                        })
                        .collect::<Map<String, Value>>(),
                ),
                CsvNode::Str(text) => Value::String((*text).to_owned()),
                CsvNode::Field { kind, .. } => match kind {
                    Kind::Null => Value::Null,
                    Kind::Str(text) => Value::String((*text).to_owned()),
                    Kind::Boolean(value) => Value::Bool(*value),
                    Kind::Number(number) => Value::Number(number.to_number().into_owned()),
                },
            })
        }

        fn identity(&self) -> Option<NodeIdentity> {
            match self {
                // Tag 0 is the row; field `n` takes tag `n + 1`.
                CsvNode::Row(row) => {
                    Some(NodeIdentity::tagged(std::ptr::from_ref(*row) as usize, 0))
                },
                CsvNode::Field { row, position, .. } => Some(NodeIdentity::tagged(
                    std::ptr::from_ref(*row) as usize,
                    *position + 1,
                )),
                // property names share one reused buffer, so addresses cannot tell them apart
                CsvNode::Str(_) => None,
            }
        }
    }

    pub struct CsvRow<'a>(&'a Row<'a>);

    impl<'a> Object<'a, CsvJson> for CsvRow<'a> {
        type MemberName = &'a str;
        type MembersIter = CsvMembers<'a>;
        type Node = CsvNode<'a>;

        fn len(&self) -> usize {
            self.0.columns.len()
        }

        fn get(&self, key: &String) -> Option<CsvNode<'a>> {
            let position = *self.0.columns.by_name.get(key.as_str())?;
            Some(CsvNode::field(self.0, position as usize))
        }

        fn members(&self) -> CsvMembers<'a> {
            CsvMembers {
                row:      self.0,
                position: 0,
            }
        }
    }

    pub struct CsvMembers<'a> {
        row:      &'a Row<'a>,
        position: usize,
    }

    impl<'a> Iterator for CsvMembers<'a> {
        type Item = (&'a str, CsvNode<'a>);

        fn next(&mut self) -> Option<Self::Item> {
            let columns = self.row.columns;
            let position = *columns.members.get(self.position)? as usize;
            self.position += 1;
            Some((
                columns.columns[position].name,
                CsvNode::field(self.row, position),
            ))
        }
    }

    /// Only exists to satisfy the associated type.
    pub struct NoArray<'a>(std::marker::PhantomData<&'a ()>);

    impl<'a> Array<'a, CsvJson> for NoArray<'a> {
        type ElementsIter = std::iter::Empty<CsvNode<'a>>;
        type Node = CsvNode<'a>;

        fn len(&self) -> usize {
            0
        }

        fn elements(&self) -> Self::ElementsIter {
            std::iter::empty()
        }
    }

    /// Parsed once, keeping its decimal text so `as_str` stays exact.
    #[derive(Clone, Copy)]
    pub struct CsvNumber<'a> {
        text:   &'a str,
        parsed: Parsed,
    }

    #[derive(Clone, Copy)]
    enum Parsed {
        Integer(i64),
        Float(f64),
    }

    impl<'a> CsvNumber<'a> {
        /// An `integer` column takes an i64, nothing else.
        fn integer(text: &'a str) -> Option<Self> {
            let int = atoi_simd::parse::<i64, false, false>(text.as_bytes()).ok()?;
            Some(Self {
                text,
                parsed: Parsed::Integer(int),
            })
        }

        /// Integral literals stay integers, so comparisons past 2^53 are exact.
        fn number(text: &'a str) -> Option<Self> {
            Self::integer(text).or_else(|| {
                Some(Self {
                    text,
                    parsed: Parsed::Float(Self::finite_float(text)?),
                })
            })
        }

        fn finite_float(text: &str) -> Option<f64> {
            let float = fast_float2::parse::<f64, _>(text.as_bytes()).ok()?;
            float.is_finite().then_some(float)
        }
    }

    impl JsonNumber for CsvNumber<'_> {
        fn as_u64(&self) -> Option<u64> {
            match self.parsed {
                Parsed::Integer(value) => u64::try_from(value).ok(),
                Parsed::Float(_) => None,
            }
        }

        fn as_i64(&self) -> Option<i64> {
            match self.parsed {
                Parsed::Integer(value) => Some(value),
                Parsed::Float(_) => None,
            }
        }

        #[allow(clippy::cast_precision_loss)]
        fn as_f64(&self) -> Option<f64> {
            Some(match self.parsed {
                Parsed::Integer(value) => value as f64,
                Parsed::Float(value) => value,
            })
        }

        fn as_str(&self) -> Cow<'_, str> {
            Cow::Borrowed(self.text)
        }

        fn is_integer(&self) -> bool {
            match self.parsed {
                Parsed::Integer(_) => true,
                Parsed::Float(value) => value.fract() == 0.0,
            }
        }

        fn to_number(&self) -> Cow<'_, Number> {
            Cow::Owned(match self.parsed {
                Parsed::Integer(value) => Number::from(value),
                Parsed::Float(value) => {
                    Number::from_f64(value).expect("finite_float excludes NaN and infinities")
                },
            })
        }
    }
}

use csv_json::CsvJson;

struct DynEnumValidator {
    dynenum_set: HashSet<String>,
}

impl DynEnumValidator {
    #[allow(dead_code)]
    const fn new(dynenum_set: HashSet<String>) -> Self {
        Self { dynenum_set }
    }

    /// Whether the lookup holds the cell's text. A cell in a numeric column is compared by
    /// its spelling in the CSV, so `1` in an integer column matches `1` in the lookup; a cell
    /// in a boolean column matches either spelling of its value (`true`/`1`, `false`/`0`).
    /// An empty cell is not judged here: the column's `type` decides whether null is allowed,
    /// as no lookup file can list it.
    #[inline]
    fn accepts<'i, F: Json>(&self, instance: &F::Node<'i>) -> bool {
        if instance.is_null() {
            return true;
        }
        if let Some(text) = instance.as_string() {
            return self.dynenum_set.contains(text.as_ref());
        }
        if let Some(number) = instance.as_number() {
            return self.dynenum_set.contains(number.as_str().as_ref());
        }
        if let Some(value) = instance.as_boolean() {
            // a boolean cell's text is one of these spellings (see `Kind::resolve`), and its
            // value is all that is left of it here, so either spelling in the lookup matches
            let (word, digit) = if value { ("true", "1") } else { ("false", "0") };
            return self.dynenum_set.contains(word) || self.dynenum_set.contains(digit);
        }
        false
    }
}

impl<'i, F: Json> Keyword<'i, F> for DynEnumValidator {
    #[inline]
    fn validate(&self, instance: F::Node<'i>) -> Result<(), ValidationError<'i>> {
        if self.accepts::<F>(&instance) {
            return Ok(());
        }
        let shown = if MASK_VALUES.load(Ordering::Relaxed) {
            MASK_PLACEHOLDER.to_string()
        } else {
            instance.to_value().to_string()
        };
        Err(ValidationError::custom(format!(
            "{shown} is not a valid dynamicEnum value"
        )))
    }

    #[inline]
    fn is_valid(&self, instance: F::Node<'i>) -> bool {
        self.accepts::<F>(&instance)
    }
}

struct UniqueCombinedWithValidator<F: Json> {
    // name for the error message, key prepared once so the row loop never re-derives it
    columns:           Vec<(String, F::PreparedKey)>,
    column_indices:    Vec<usize>,
    // Mutex (not RwLock): `validate` always check-and-inserts under exclusive access,
    // so there is no read-only path that would benefit from an RwLock.
    seen_combinations: std::sync::Mutex<HashSet<String>>,
}

impl<F: Json> UniqueCombinedWithValidator<F> {
    /// `columns` are (label for the error message, header name to look up) pairs.
    fn new(columns: Vec<(String, String)>, column_indices: Vec<usize>) -> Self {
        Self {
            columns: columns
                .into_iter()
                .map(|(label, name)| {
                    let key = F::prepare_key(&name);
                    (label, key)
                })
                .collect(),
            column_indices,
            seen_combinations: std::sync::Mutex::new(HashSet::new()),
        }
    }
}

impl<'i, F: Json> Keyword<'i, F> for UniqueCombinedWithValidator<F> {
    fn validate(&self, instance: F::Node<'i>) -> Result<(), ValidationError<'i>> {
        let obj = instance
            .as_object()
            .ok_or_else(|| ValidationError::custom("Instance must be an object"))?;

        let mut combination = String::new();
        let push = |combination: &mut String, node: &F::Node<'i>| {
            if !combination.is_empty() {
                combination.push('|');
            }
            // values stay JSON-quoted, so `["a|b"]` and `["a", "b"]` stay distinct
            let _ = write!(combination, "{}", node.to_value());
        };

        // Get values from column names
        for (_, key) in &self.columns {
            if let Some(value) = obj.get(key) {
                push(&mut combination, &value);
            }
        }

        // Index N is the Nth field; `members()` walks the header names in file order.
        if !self.column_indices.is_empty() {
            let array: Vec<_> = obj.members().map(|(_, node)| node).collect();
            for &idx in &self.column_indices {
                if let Some(value) = array.get(idx) {
                    push(&mut combination, value);
                }
            }
        }

        let mut seen = self.seen_combinations.lock().unwrap();

        if seen.contains(&combination) {
            let mut column_desc_parts =
                Vec::with_capacity(self.columns.len() + self.column_indices.len());

            column_desc_parts.extend(self.columns.iter().map(|(name, _)| name.clone()));
            column_desc_parts.extend(
                self.column_indices
                    .iter()
                    .map(std::string::ToString::to_string),
            );

            let column_desc = column_desc_parts.join(", ");
            return Err(ValidationError::custom(format!(
                "Combination of values for columns {column_desc} is not unique"
            )));
        }

        seen.insert(combination);
        drop(seen);
        Ok(())
    }

    fn is_valid(&self, _instance: F::Node<'i>) -> bool {
        // `uniqueCombinedWith` is stateful: a "valid" answer must atomically record the
        // combination, otherwise two concurrent duplicates both pass. Since `is_valid` is
        // not allowed to observably mutate state, we always return `false` to force the
        // caller through `validate`, which performs the check + insert under lock.
        false
    }
}

#[allow(clippy::result_large_err)]
fn unique_combined_with_validator_factory<'a, F: Json>(
    _parent: &'a Map<String, Value>,
    value: &'a Value,
    _location: Location,
) -> Result<Box<dyn for<'i> Keyword<'i, F>>, ValidationError<'a>> {
    // Get the array of column names/indices
    let columns = value.as_array().ok_or_else(|| {
        ValidationError::custom("'uniqueCombinedWith' must be an array of column names or indices")
    })?;

    let col_len = columns.len();
    let mut column_names = Vec::with_capacity(col_len);
    let mut column_indices = Vec::with_capacity(col_len);

    // Convert each column name/index to appropriate type
    for col in columns {
        // Try parsing as index first
        if let Some(idx) = col.as_u64() {
            column_indices.push(idx as usize);
        } else {
            // Try as string
            let name = col.as_str().ok_or_else(|| {
                ValidationError::custom("Column names must be strings or numbers")
            })?;
            column_names.push(name.to_string());
        }
    }

    // Validate that we have at least one column
    if column_names.is_empty() && column_indices.is_empty() {
        return Err(ValidationError::custom(
            "'uniqueCombinedWith' must specify at least one column",
        ));
    }

    // With the CSV header known, check every column now (a misspelled name or bad index used
    // to be skipped silently, narrowing the uniqueness check), and look indices up by name:
    // the row object has one member per distinct header name, so walking its members put
    // index N on the wrong field whenever an earlier header was repeated.
    let Some(headers) = UNIQUE_COMBINED_HEADERS.get() else {
        let columns = column_names.into_iter().map(|n| (n.clone(), n)).collect();
        return Ok(Box::new(UniqueCombinedWithValidator::<F>::new(
            columns,
            column_indices,
        )));
    };
    let mut columns = Vec::with_capacity(col_len);
    for name in column_names {
        if !headers.contains(&name) {
            return Err(ValidationError::custom(format!(
                "'uniqueCombinedWith' column \"{name}\" is not in the CSV header"
            )));
        }
        columns.push((name.clone(), name));
    }
    for idx in column_indices {
        let Some(name) = headers.get(idx) else {
            return Err(ValidationError::custom(format!(
                "'uniqueCombinedWith' column index {idx} is out of range: the CSV has {} columns \
                 (indices are 0-based)",
                headers.len()
            )));
        };
        if headers[idx + 1..].contains(name) {
            return Err(ValidationError::custom(format!(
                "'uniqueCombinedWith' column index {idx} is \"{name}\", a header name that a \
                 later column repeats; give the columns distinct names"
            )));
        }
        columns.push((idx.to_string(), name.clone()));
    }

    Ok(Box::new(UniqueCombinedWithValidator::<F>::new(
        columns,
        Vec::new(),
    )))
}

/// Parse the dynamicEnum URI string to extract `cache_name`, `final_uri`, `cache_age` and column
/// Format: "[`cache_name;cache_age`]|URL[|column]" where `cache_name`, `cache_age` and column are
/// optional
///
/// # Arguments
/// * `uri` - The dynamicEnum URI string to parse
///
/// # uri parsing examples:
/// lookup.csv
///    - `cache_name`: lookup, `final_uri`: lookup.csv, `cache_age`: 3600, column: None
///
/// lookup.csv|name
///    - `cache_name`: lookup, `final_uri`: lookup.csv, `cache_age`: 3600, column: Some(name)
///
/// `lookup_name;600|lookup.csv`
///    - `cache_name`: `lookup_name`, `final_uri`: lookup.csv, `cache_age`: 600, column: None
///
/// `remote_lookup|https://example.com/remote.csv|col1`
///    - `cache_name`: `remote_lookup`, `final_uri`: <https://example.com/remote.csv>, `cache_age`:
///      3600, column: Some(col1)
///
/// <https://example.com/remote.csv>
///    - `cache_name`: remote, `final_uri`: <https://example.com/remote.csv>, `cache_age`: 3600,
///      column: None
///
/// # Returns
/// * `(String, String, i64, Option<String>)` - Tuple containing:
///   - `cache_name`: Name to use for caching the lookup table
///   - `final_uri`: The actual URI/URL to load the lookup table from
///   - `cache_age`: How long to cache the lookup table in seconds
///   - column: Optional column name/index to use from the lookup table
#[cfg(not(feature = "lite"))]
fn parse_dynenum_uri(uri: &str) -> (String, String, i64, Option<String>) {
    const DEFAULT_CACHE_AGE_SECS: i64 = 3600; // 1 hour

    // Extract cache name from URI (handles both URLs and local files)
    fn get_cache_name(uri: &str) -> String {
        // For URIs with schemes (http://, dathere://, ckan://, etc.)
        if uri.contains("://") {
            // Split on "://" and take everything after it
            let after_scheme = uri.split("://").nth(1).unwrap_or(uri);
            // Then take the last part of the path and remove .csv
            after_scheme
                .split('/')
                .next_back()
                .unwrap_or(after_scheme)
                .trim_end_matches(".csv")
                .to_string()
        } else {
            // For regular paths, split on both / and \ and take the last part
            uri.split(['/', '\\'])
                .next_back()
                .unwrap_or(uri)
                .trim_end_matches(".csv")
                .to_string()
        }
    }

    // Handle simple URL case with no pipe separators
    if !uri.contains('|') {
        let final_uri = uri.to_string();
        let cache_name = get_cache_name(&final_uri);
        return (cache_name, final_uri, DEFAULT_CACHE_AGE_SECS, None);
    }

    // Split the URI into parts
    let parts: Vec<&str> = uri.split('|').collect();

    // Get the final URI and handle cache configuration
    let (final_uri, cache_name, cache_age) = if parts[0].contains(';') {
        // Has cache config: "name;age|uri"
        let config_parts: Vec<&str> = parts[0].split(';').collect();
        let name = if config_parts[0].is_empty() {
            get_cache_name(parts[1])
        } else {
            config_parts[0].trim_end_matches(".csv").to_string()
        };
        let age = config_parts
            .get(1)
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(DEFAULT_CACHE_AGE_SECS);
        (parts[1].to_string(), name, age)
    } else if parts[1].contains("://") {
        // Has URL/scheme: "name|scheme://uri"
        (
            parts[1].to_string(),
            get_cache_name(parts[0]),
            DEFAULT_CACHE_AGE_SECS,
        )
    } else {
        // Simple case: "uri|column"
        (
            parts[0].to_string(),
            get_cache_name(parts[0]),
            DEFAULT_CACHE_AGE_SECS,
        )
    };

    // Extract column if present (last part if it's not the URI)
    let column = if parts.len() > 2 {
        Some(parts[2].to_string())
    } else if parts.len() == 2
        && !parts[1].contains("://")
        && !parts[1].to_lowercase().ends_with(".csv")
    {
        Some(parts[1].to_string())
    } else {
        None
    };

    (cache_name, final_uri, cache_age, column)
}

#[cfg(not(feature = "lite"))]
#[test]
fn test_parse_dynenum_uri() {
    // Test simple URL with no pipe separators
    let (cache_name, uri, cache_age, column) = parse_dynenum_uri("https://example.com/data.csv");
    assert_eq!(cache_name, "data");
    assert_eq!(uri, "https://example.com/data.csv");
    assert_eq!(cache_age, 3600);
    assert_eq!(column, None);

    // Test with custom cache name and age
    let (cache_name, uri, cache_age, column) =
        parse_dynenum_uri("custom_name;600|https://example.com/data.csv");
    assert_eq!(cache_name, "custom_name");
    assert_eq!(uri, "https://example.com/data.csv");
    assert_eq!(cache_age, 600);
    assert_eq!(column, None);

    // Test with column name
    let (cache_name, uri, cache_age, column) = parse_dynenum_uri("lookup.csv|name");
    assert_eq!(cache_name, "lookup");
    assert_eq!(uri, "lookup.csv");
    assert_eq!(cache_age, 3600);
    assert_eq!(column, Some("name".to_string()));

    // Test with cache config and column
    let (cache_name, uri, cache_age, column) = parse_dynenum_uri("MyCache;1800|lookup.csv|code");
    assert_eq!(cache_name, "MyCache");
    assert_eq!(uri, "lookup.csv");
    assert_eq!(cache_age, 1800);
    assert_eq!(column, Some("code".to_string()));

    // Test empty cache name with age and column
    let (cache_name, uri, cache_age, column) = parse_dynenum_uri(";1800|lookup.csv|code");
    assert_eq!(cache_name, "lookup");
    assert_eq!(uri, "lookup.csv");
    assert_eq!(cache_age, 1800);
    assert_eq!(column, Some("code".to_string()));

    // Test empty cache name with age but no column
    let (cache_name, uri, cache_age, column) = parse_dynenum_uri(";1800|lookup.csv");
    assert_eq!(cache_name, "lookup");
    assert_eq!(uri, "lookup.csv");
    assert_eq!(cache_age, 1800);
    assert_eq!(column, None);

    // Test simple local file path
    let (cache_name, uri, cache_age, column) = parse_dynenum_uri("lookup.csv");
    assert_eq!(cache_name, "lookup");
    assert_eq!(uri, "lookup.csv");
    assert_eq!(cache_age, 3600);
    assert_eq!(column, None);

    // Test simple fully qualified local file path in Windows
    let (cache_name, uri, cache_age, column) = parse_dynenum_uri(r#"c:\Users\jdoe\lookup.csv"#);
    assert_eq!(cache_name, "lookup");
    assert_eq!(uri, r#"c:\Users\jdoe\lookup.csv"#);
    assert_eq!(cache_age, 3600);
    assert_eq!(column, None);

    // Test simple local file path on *nix filesystem, with column
    let (cache_name, uri, cache_age, column) = parse_dynenum_uri("/tmp/lookup.csv|first_col");
    assert_eq!(cache_name, "lookup");
    assert_eq!(uri, "/tmp/lookup.csv");
    assert_eq!(cache_age, 3600);
    assert_eq!(column, Some("first_col".to_string()));

    // Test case-insensitive cache name generation
    let (cache_name, uri, cache_age, column) = parse_dynenum_uri("LookUp.csv");
    assert_eq!(cache_name, "LookUp");
    assert_eq!(uri, "LookUp.csv");
    assert_eq!(cache_age, 3600);
    assert_eq!(column, None);

    // Test CKAN URL with custom cache name
    let (cache_name, uri, cache_age, column) =
        parse_dynenum_uri("NYC_neighborhood_data|ckan://nyc_neighborhoods?");
    assert_eq!(cache_name, "NYC_neighborhood_data");
    assert_eq!(uri, "ckan://nyc_neighborhoods?");
    assert_eq!(cache_age, 3600);
    assert_eq!(column, None);

    // Test CKAN URL with custom cache name and age
    let (cache_name, uri, cache_age, column) =
        parse_dynenum_uri("NYC_neighborhood_data;5000|ckan://nyc_neighborhoods?");
    assert_eq!(cache_name, "NYC_neighborhood_data");
    assert_eq!(uri, "ckan://nyc_neighborhoods?");
    assert_eq!(cache_age, 5000);
    assert_eq!(column, None);

    // Test CKAN URL with custom cache name, age and column
    let (cache_name, uri, cache_age, column) =
        parse_dynenum_uri("NYC_neighborhood_data;5000|ckan://nyc_neighborhoods?|Neighborhood_Col");
    assert_eq!(cache_name, "NYC_neighborhood_data");
    assert_eq!(uri, "ckan://nyc_neighborhoods?");
    assert_eq!(cache_age, 5000);
    assert_eq!(column, Some("Neighborhood_Col".to_string()));

    // Test dathere URL with no options
    let (cache_name, uri, cache_age, column) = parse_dynenum_uri("dathere://us_states.csv");
    assert_eq!(cache_name, "us_states");
    assert_eq!(uri, "dathere://us_states.csv");
    assert_eq!(cache_age, 3600);
    assert_eq!(column, None);

    // Test dathere URL with column
    let (cache_name, uri, cache_age, column) =
        parse_dynenum_uri("dathere://us_states.csv|state_col");
    assert_eq!(cache_name, "us_states");
    assert_eq!(uri, "dathere://us_states.csv");
    assert_eq!(cache_age, 3600);
    assert_eq!(column, Some("state_col".to_string()));

    // Test dathere URL with custom cache name, age and column
    let (cache_name, uri, cache_age, column) =
        parse_dynenum_uri("usl_lookup;6000|dathere://us_states.csv|state_col");
    assert_eq!(cache_name, "usl_lookup");
    assert_eq!(uri, "dathere://us_states.csv");
    assert_eq!(cache_age, 6000);
    assert_eq!(column, Some("state_col".to_string()));
}

/// Drain `column` (or column 0 if `None`) of a CSV file at `path` into a `HashSet`.
///
/// Shared by the lite and non-lite `dyn_enum_validator_factory` variants.
/// `column` may be either a numeric index (parsed as `usize`) or a header name.
#[allow(clippy::result_large_err)]
fn load_dynenum_set<'a>(
    path: &str,
    column: Option<String>,
    initial_capacity: usize,
) -> Result<HashSet<String>, ValidationError<'a>> {
    let rconfig = Config::new(Some(path.to_owned()).as_ref());
    let mut rdr = match rconfig
        .flexible(true)
        .comment(Some(b'#'))
        .skip_format_check(true)
        .reader()
    {
        Ok(reader) => reader,
        Err(e) => return fail_validation_error!("Error opening dynamicEnum file: {e}"),
    };

    let column_idx = if let Some(col_name) = column {
        if let Ok(idx) = col_name.parse::<usize>() {
            idx
        } else {
            match rdr.headers() {
                Ok(headers) => match headers.iter().position(|h| h == col_name) {
                    Some(i) => i,
                    None => {
                        return fail_validation_error!(
                            "Column '{col_name}' not found in lookup table"
                        );
                    },
                },
                Err(e) => {
                    return fail_validation_error!("Error reading headers: {e}");
                },
            }
        }
    } else {
        0
    };
    // an index past the last column used to leave the set empty, failing every row
    let width = match rdr.byte_headers() {
        Ok(headers) => headers.len(),
        Err(e) => return fail_validation_error!("Error reading headers: {e}"),
    };
    if column_idx >= width {
        return fail_validation_error!(
            "dynamicEnum column index {column_idx} is out of range: the lookup table has {width} \
             column(s) (indices are 0-based)"
        );
    }

    let mut enum_set = HashSet::with_capacity(initial_capacity);
    for result in rdr.records() {
        match result {
            Ok(record) => {
                if let Some(value) = record.get(column_idx) {
                    enum_set.insert(value.to_owned());
                }
            },
            Err(e) => return fail_validation_error!("Error reading dynamicEnum file - {e}"),
        }
    }
    Ok(enum_set)
}

/// Factory function that creates a `DynEnumValidator` for validating against dynamic enums loaded
/// from CSV files.
///
/// This function takes a CSV file path or URL and loads its first column into a `HashSet` to
/// validate against. The CSV can be loaded from:
/// - Local filesystem
/// - HTTP/HTTPS URLs
/// - CKAN resources (requires --ckan-api and optionally --ckan-token)
/// - datHere lookup tables
///
/// The dynamicEnum value format is: "[`cache_name;cache_age`]|URL" where `cache_name` and
/// `cache_age` are optional. Examples:
/// - "<https://example.com/data.csv>" - Cache as data.csv with 1 hour default cache
/// - "`custom_name;600|https://example.com/data.csv`" - Cache as `custom_name.csv` for 600 seconds
/// - "resname|ckan://1234567" - Get CKAN resource ID 1234567, cache as resname.csv
///
/// # Arguments
/// * `_parent` - Parent JSON Schema object (unused)
/// * `value` - The dynamicEnum value string specifying the CSV source
/// * `location` - Location in the schema for error reporting
///
/// # Returns
/// * `Ok(Box<DynEnumValidator>)` - Validator initialized with values from first CSV column
/// * `Err(ValidationError)` - If loading/parsing CSV fails or value is not a string
#[cfg(not(feature = "lite"))]
#[allow(clippy::result_large_err)]
fn dyn_enum_validator_factory<'a, F: Json>(
    _parent: &'a Map<String, Value>,
    value: &'a Value,
    _location: Location,
) -> Result<Box<dyn for<'i> Keyword<'i, F>>, ValidationError<'a>> {
    let uri = value.as_str().ok_or_else(|| {
        ValidationError::custom(
            "'dynamicEnum' must be set to a CSV file on the local filesystem or on a URL.",
        )
    })?;

    let (lookup_name, final_uri, cache_age_secs, column) = parse_dynenum_uri(uri);

    let opts = LookupTableOptions {
        name: lookup_name,
        uri: final_uri,
        cache_age_secs,
        cache_dir: QSV_CACHE_DIR.get().unwrap().to_string(),
        delimiter: DELIMITER.get().copied().flatten(),
        ckan_api_url: CKAN_API.get().cloned(),
        ckan_token: CKAN_TOKEN.get().and_then(std::clone::Clone::clone),
        timeout_secs: TIMEOUT_SECS.load(Ordering::Relaxed),
    };

    let lookup_result = match load_lookup_table(&opts) {
        Ok(result) => result,
        Err(e) => return fail_validation_error!("Error loading dynamicEnum lookup table: {e}"),
    };

    let initial_capacity = lookup_result.headers.len();
    let enum_set = load_dynenum_set(&lookup_result.filepath, column, initial_capacity)?;
    Ok(Box::new(DynEnumValidator::new(enum_set)))
}

#[cfg(feature = "lite")]
#[allow(clippy::result_large_err)]
fn dyn_enum_validator_factory<'a, F: Json>(
    _parent: &'a Map<String, Value>,
    value: &'a Value,
    _location: Location,
) -> Result<Box<dyn for<'i> Keyword<'i, F>>, ValidationError<'a>> {
    let Value::String(uri) = value else {
        return Err(ValidationError::custom(
            "'dynamicEnum' must be set to a CSV file on the local filesystem or on a URL.",
        ));
    };

    // Split URI to get column specification
    let parts: Vec<&str> = uri.split('|').collect();
    let base_uri = parts[0];
    let column = parts.get(1).map(std::string::ToString::to_string);

    // Hold the temp file across the load so it isn't deleted prematurely.
    // Only created in the URL branch; local paths don't need a temp file.
    let mut _temp_download: Option<NamedTempFile> = None;

    let dynenum_path = if is_http_url(base_uri) {
        let valid_url = reqwest::Url::parse(base_uri)
            .map_err(|e| ValidationError::custom(format!("Error parsing dynamicEnum URL: {e}")))?;

        let temp_file = match NamedTempFile::new() {
            Ok(file) => file,
            Err(e) => return fail_validation_error!("Failed to create temporary file: {e}"),
        };

        let download_timeout = TIMEOUT_SECS.load(Ordering::Relaxed);
        let future = util::download_file(
            valid_url.as_str(),
            temp_file.path().to_path_buf(),
            false,
            None,
            Some(download_timeout),
            None,
        );
        match tokio::runtime::Runtime::new() {
            Ok(runtime) => {
                if let Err(e) = runtime.block_on(future) {
                    return fail_validation_error!("Error downloading dynamicEnum file - {e}");
                }
            },
            Err(e) => {
                return fail_validation_error!("Error creating Tokio runtime - {e}");
            },
        }
        let path_str = match temp_file.path().to_str() {
            Some(p) => p.to_string(),
            None => {
                return fail_validation_error!(
                    "Downloaded dynamicEnum file path is not valid UTF-8: {}",
                    temp_file.path().display()
                );
            },
        };
        _temp_download = Some(temp_file);
        path_str
    } else {
        let uri_path = std::path::Path::new(base_uri);
        if !uri_path.exists() {
            return fail_validation_error!("dynamicEnum file not found - {base_uri}");
        }
        match uri_path.to_str() {
            Some(p) => p.to_string(),
            None => {
                return fail_validation_error!(
                    "dynamicEnum file path is not valid UTF-8: {}",
                    uri_path.display()
                );
            },
        }
    };

    let enum_set = load_dynenum_set(&dynenum_path, column, 50)?;
    // `_temp_download` is dropped at end of scope after `enum_set` is fully populated.
    Ok(Box::new(DynEnumValidator::new(enum_set)))
}

/// Walk a parsed JSON Schema and detect which custom formats/keywords are present.
///
/// Returns (`has_currency_format`, `has_email_format`, `has_dynamic_enum`, `has_unique_combined`).
///
/// We look for:
/// - `"format": "currency"` and `"format": "email"` on objects (any nesting)
/// - any object key named `dynamicEnum` or `uniqueCombinedWith`
///
/// This replaces a substring search on the raw schema text, which was sensitive to
/// whitespace and could false-match on descriptions/titles containing these literals.
fn detect_custom_schema_features_walk(
    v: &Value,
    has_currency: &mut bool,
    has_email: &mut bool,
    has_dynamic_enum: &mut bool,
    has_unique_combined: &mut bool,
) {
    match v {
        Value::Object(map) => {
            for (k, val) in map {
                match k.as_str() {
                    "format" => {
                        if let Some(s) = val.as_str() {
                            match s {
                                "currency" => *has_currency = true,
                                "email" => *has_email = true,
                                _ => {},
                            }
                        }
                    },
                    "dynamicEnum" => *has_dynamic_enum = true,
                    "uniqueCombinedWith" => *has_unique_combined = true,
                    _ => {},
                }
                detect_custom_schema_features_walk(
                    val,
                    has_currency,
                    has_email,
                    has_dynamic_enum,
                    has_unique_combined,
                );
            }
        },
        Value::Array(arr) => {
            for item in arr {
                detect_custom_schema_features_walk(
                    item,
                    has_currency,
                    has_email,
                    has_dynamic_enum,
                    has_unique_combined,
                );
            }
        },
        _ => {},
    }
}

/// Validator options shared by `validate schema` and row validation, so the two agree on which
/// schemas build. Row validation adds the custom keywords (`dynamicEnum`, `uniqueCombinedWith`)
/// itself: building those loads their lookup data, which `validate schema` must not do.
fn validator_options<'i, F: Json>(
    args: &Args,
    has_currency_format: bool,
    has_email_format: bool,
) -> ValidationOptions<'i, Arc<dyn Retrieve>, F> {
    let mut options =
        jsonschema::options_for::<F>().should_validate_formats(!args.flag_no_format_validation);

    if has_email_format {
        // Apply each option explicitly:
        // - required_tld is enable-only in the jsonschema crate, but the default ("not required")
        //   matches the docopt default (flag off), so this is fine.
        // - display_text and domain_literal toggles are explicit in both directions so future
        //   jsonschema default flips don't silently change behavior.
        // - min_subdomains keeps the `> 2` guard: at the default of 2 we preserve the jsonschema
        //   crate's lenient default rather than forcing a stricter rule. Users who want strict
        //   enforcement set it to 3+.
        let mut email_options = EmailOptions::default();
        if args.flag_email_required_tld {
            email_options = email_options.with_required_tld();
        }
        email_options = if args.flag_email_display_text {
            email_options.with_display_text()
        } else {
            email_options.without_display_text()
        };
        if args.flag_email_min_subdomains > 2 {
            email_options = email_options.with_minimum_sub_domains(args.flag_email_min_subdomains);
        }
        email_options = if args.flag_email_domain_literal {
            email_options.with_domain_literal()
        } else {
            email_options.without_domain_literal()
        };
        options = options.with_email_options(email_options);
    }

    if has_currency_format {
        options = options.with_format("currency", currency_format_checker);
    }

    if args.flag_offline {
        options = options.offline();
    }

    if args.flag_fancy_regex {
        options.with_pattern_options(fancy_regex_options(args))
    } else {
        options.with_pattern_options(regex_options(args))
    }
}

fn fancy_regex_options(args: &Args) -> PatternOptions<FancyRegex> {
    PatternOptions::fancy_regex()
        .backtrack_limit(args.flag_backtrack_limit)
        .size_limit(args.flag_size_limit * (1 << 20))
        .dfa_size_limit(args.flag_dfa_size_limit * (1 << 20))
}

fn regex_options(args: &Args) -> PatternOptions<Regex> {
    PatternOptions::regex()
        .size_limit(args.flag_size_limit * (1 << 20))
        .dfa_size_limit(args.flag_dfa_size_limit * (1 << 20))
}

/// Warnings for the parts of a valid JSON Schema that no value can satisfy, and for the rules
/// that accept every value. Advisory: a schema that can't be analyzed gives no warnings.
fn lint_schema(args: &Args, schema: &Value) -> Vec<String> {
    // a CSV row is always an object, so a schema that leaves that out can still reject every row
    let mut schema = schema.clone();
    let adds_type = schema.get("type").is_none();
    if let Some(root) = schema.as_object_mut()
        && adds_type
    {
        root.insert("type".to_string(), json!("object"));
    }

    let prepared = match lint_options(args).prepare(&schema) {
        Ok(prepared) => prepared,
        Err(e) => {
            debug!("cannot lint JSON Schema: {e}");
            return Vec::new();
        },
    };

    let mut warnings = Vec::new();
    let dead = dead_rules(&prepared);
    for (pointer, causes) in &dead {
        warnings.push(if pointer.is_empty() {
            let causes = if adds_type {
                causes.replacen("\"type\", ", "", 1)
            } else {
                causes.clone()
            };
            format!("No row can pass this JSON Schema. Check {causes}.")
        } else {
            format!("No value can satisfy \"{pointer}\". Check {causes}.")
        });
    }

    // An empty cell is null, which numeric and string rules accept, so a nullable column hides
    // rules that reject every other value. The rest of this schema's verdicts mean nothing, as
    // rows with empty cells can pass.
    if let Some(non_null_schema) = without_nullable_columns(&schema)
        && let Ok(prepared) = lint_options(args).prepare(&non_null_schema)
    {
        for (pointer, causes) in dead_rules(&prepared) {
            if pointer.starts_with("/properties/") && !dead.contains_key(&pointer) {
                warnings.push(format!(
                    "Only empty cells can satisfy \"{pointer}\". Check {causes}."
                ));
            }
        }
    }

    // Only `anyOf` and keywords holding a number or a string: `additionalProperties: true`,
    // `required: []` and `uniqueItems: false` spell out a default on purpose. An unknown `format`
    // is an error already, and --no-format-validation turns the known ones off.
    let no_ops = prepared
        .always_valid()
        .keywords
        .into_iter()
        .filter(|pointer| {
            !pointer.ends_with("/format")
                && schema.pointer(pointer).is_some_and(|value| {
                    value.is_number()
                        || value.is_string()
                        || (value.is_array() && pointer.ends_with("/anyOf"))
                })
        })
        .map(|pointer| format!("\"{pointer}\""))
        .collect::<Vec<_>>();
    if !no_ops.is_empty() {
        warnings.push(format!(
            "These rules accept every value, so they check nothing: {}.",
            no_ops.join(", ")
        ));
    }
    warnings
}

/// The canonicalization counterpart of `validator_options`.
fn lint_options(args: &Args) -> canonical::CanonicalizeOptions<'static> {
    let mut options = canonical::options()
        .should_validate_formats(!args.flag_no_format_validation)
        .should_ignore_unknown_formats(true)
        .with_custom_format("currency");
    if args.flag_offline {
        options = options.offline();
    }
    if args.flag_fancy_regex {
        options.with_pattern_options(fancy_regex_options(args))
    } else {
        options.with_pattern_options(regex_options(args))
    }
}

/// `schema` with "null" taken out of the types of its columns, or None if no column has it
/// beside another type.
fn without_nullable_columns(schema: &Value) -> Option<Value> {
    let mut schema = schema.clone();
    let mut changed = false;
    for column in schema.get_mut("properties")?.as_object_mut()?.values_mut() {
        if let Some(types) = column.get_mut("type").and_then(Value::as_array_mut)
            && types.len() > 1
        {
            let before = types.len();
            types.retain(|name| name != "null");
            changed |= types.len() < before;
        }
    }
    changed.then_some(schema)
}

/// The subschemas no value can satisfy, by JSON Pointer, each with the keywords to check.
fn dead_rules(prepared: &canonical::PreparedDocument) -> BTreeMap<String, String> {
    let unsatisfiable = match prepared.unsatisfiable() {
        Ok(unsatisfiable) => unsatisfiable,
        Err(e) => {
            debug!("cannot lint JSON Schema: {e}");
            return BTreeMap::new();
        },
    };
    unsatisfiable
        .into_iter()
        .filter_map(|(pointer, reason)| {
            let causes = match &reason {
                // `false` is how a schema forbids something on purpose
                UnsatisfiableReason::Literal => return None,
                UnsatisfiableReason::Empty(cause) => std::slice::from_ref(cause),
                UnsatisfiableReason::Conflict(causes) => causes.as_slice(),
            };
            let causes = causes
                .iter()
                .map(|cause| describe_cause(cause, &pointer))
                .collect::<Vec<_>>()
                .join(", ");
            Some((pointer, causes))
        })
        .collect()
}

/// The keywords of `cause`, with where they are if that isn't `pointer`.
fn describe_cause(cause: &canonical::Cause, pointer: &str) -> String {
    let keywords = cause
        .keywords
        .iter()
        .map(|keyword| format!("\"{keyword}\""))
        .collect::<Vec<_>>()
        .join(", ");
    if keywords.is_empty() {
        format!("\"{}\"", cause.pointer)
    } else if cause.pointer == pointer {
        keywords
    } else {
        format!("{keywords} at \"{}\"", cause.pointer)
    }
}

/// Warn once per `format` name the validator doesn't check. JSON Schema treats an unknown format
/// as an annotation, so row validation accepts such schemas, but a typo (`"emial"`) would
/// otherwise check nothing without any sign of it. `validate schema` rejects them instead.
fn warn_unknown_formats<F: Json>(
    schema: &Value,
    options: &ValidationOptions<'_, Arc<dyn Retrieve>, F>,
    validator: &Validator<F>,
) {
    let mut names = BTreeSet::new();
    collect_format_names(schema, &mut names);
    let draft = validator.draft();
    let mut known: Option<Vec<&str>> = None;
    for name in names {
        if !options.is_known_format(draft, name) {
            let known = known.get_or_insert_with(|| known_format_candidates(options, draft));
            let hint = format_suggestion(name, known)
                .map_or_default(|s| format!(" (did you mean \"{s}\"?)"));
            wwarn!(
                "Unknown format \"{name}\" is not checked{hint}. Run `qsv validate schema` to \
                 check the JSON Schema, or use --no-format-validation to ignore formats."
            );
        }
    }
}

/// The format names a "did you mean" hint may suggest: those `options` checks under `draft`,
/// plus qsv's own `currency`, which is registered only when a schema names it exactly — so a
/// misspelled `curency` would otherwise have nothing to match.
fn known_format_candidates<'o, F: Json>(
    options: &'o ValidationOptions<'_, Arc<dyn Retrieve>, F>,
    draft: jsonschema::Draft,
) -> Vec<&'o str> {
    let mut known = options.known_formats(draft);
    if !known.contains(&"currency") {
        known.push("currency");
    }
    known
}

/// The known format closest to the unknown `name`, if one is close enough to be a likely typo:
/// within a third of `name`'s length (at least one edit), compared case-insensitively. Ties go to
/// the first in `known`'s order.
fn format_suggestion<'k>(name: &str, known: &[&'k str]) -> Option<&'k str> {
    // the cutoff comes from `name` itself: lowercasing can lengthen it (`İ` becomes two chars)
    let max_distance = (name.chars().count() / 3).max(1);
    let name_lc = name.to_lowercase();
    let name_len = name_lc.chars().count();
    known
        .iter()
        .filter_map(|&k| {
            let k_lc = k.to_lowercase();
            // the length difference alone bounds the distance from below, so this skips the
            // distance matrix for candidates that can't match, e.g. a long string in `format`
            if name_len.abs_diff(k_lc.chars().count()) > max_distance {
                return None;
            }
            let d = osa_distance(&name_lc, &k_lc);
            (d <= max_distance).then_some((k, d))
        })
        .min_by_key(|&(_, d)| d)
        .map(|(k, _)| k)
}

/// A " Did you mean ...?" suffix for a build error `e` that reports an unknown `format`, else
/// empty. jsonschema reports it as a compile error at a `.../format` schema path whose instance
/// is the format name; it has no dedicated error kind to match on.
fn unknown_format_hint<F: Json>(
    e: &ValidationError,
    options: &ValidationOptions<'_, Arc<dyn Retrieve>, F>,
    schema: &Value,
) -> String {
    let Some(name) = e.instance().as_str() else {
        return String::new();
    };
    let draft = jsonschema::Draft::default().detect(schema);
    if !e.schema_path().as_str().ends_with("/format") || options.is_known_format(draft, name) {
        return String::new();
    }
    format_suggestion(name, &known_format_candidates(options, draft))
        .map_or_default(|s| format!(". Did you mean \"{s}\"?"))
}

/// Optimal string alignment distance: Levenshtein plus adjacent transpositions as one edit, so
/// `emial` is one edit from `email`.
fn osa_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut d = vec![vec![0_usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = best;
        }
    }
    d[a.len()][b.len()]
}

fn collect_format_names<'a>(v: &'a Value, names: &mut BTreeSet<&'a str>) {
    collect_format_names_in(v, names, false);
}

/// `in_name_map` is true for the object under `properties` and the like, whose keys are
/// property or definition names (a column may be called `enum`), not keywords.
fn collect_format_names_in<'a>(v: &'a Value, names: &mut BTreeSet<&'a str>, in_name_map: bool) {
    match v {
        Value::Object(map) => {
            for (k, val) in map {
                if !in_name_map {
                    match k.as_str() {
                        // instance data, not schemas: an `{"format": "csv"}` example is no format
                        "examples" | "default" | "const" | "enum" => continue,
                        "format" => {
                            if let Some(s) = val.as_str() {
                                names.insert(s);
                            }
                        },
                        _ => {},
                    }
                }
                let child_is_name_map = !in_name_map
                    && matches!(
                        k.as_str(),
                        "properties"
                            | "patternProperties"
                            | "$defs"
                            | "definitions"
                            | "dependentSchemas"
                    );
                collect_format_names_in(val, names, child_is_name_map);
            }
        },
        Value::Array(arr) => {
            for item in arr {
                collect_format_names_in(item, names, false);
            }
        },
        _ => {},
    }
}

fn detect_custom_schema_features(schema: &Value) -> (bool, bool, bool, bool) {
    let mut has_currency = false;
    let mut has_email = false;
    let mut has_dynamic_enum = false;
    let mut has_unique_combined = false;

    detect_custom_schema_features_walk(
        schema,
        &mut has_currency,
        &mut has_email,
        &mut has_dynamic_enum,
        &mut has_unique_combined,
    );
    (
        has_currency,
        has_email,
        has_dynamic_enum,
        has_unique_combined,
    )
}

pub fn run(argv: &[&str]) -> CliResult<()> {
    let args: Args = util::get_args(USAGE, argv)?;

    // set before the schema compiles, as row validation reads it in dynamicEnum
    MASK_VALUES.store(args.flag_mask_values, Ordering::Relaxed);

    // set before the `schema` branch too: `load_json` reads it when the schema is a URL
    TIMEOUT_SECS.store(
        util::timeout_secs(args.flag_timeout)? as u16,
        Ordering::Relaxed,
    );

    if args.flag_sarif.is_some() && args.cmd_schema {
        return fail_incorrectusage_clierror!(
            "--sarif reports CSV validation errors; it does not apply to `validate schema`."
        );
    }
    if args.flag_mask_values && args.cmd_schema {
        return fail_incorrectusage_clierror!(
            "--mask-values masks CSV values in validation errors; it does not apply to `validate \
             schema`."
        );
    }

    // Is the JSON Schema file valid?
    if args.cmd_schema {
        if let Some(ref schema) = args.arg_json_schema {
            let schema_json_string = load_json(schema)?;
            let schema_json = serde_json::from_str(&schema_json_string)?;
            // First, validate the JSON Schema
            if let Err(e) = jsonschema::meta::validate(&schema_json) {
                return fail_clierror!("JSON Schema Meta-Reference Error: {e}");
            }
            // Now build it with the same options row validation uses, so a schema accepted
            // here also builds there (and qsv's own `currency` format is known).
            let (has_currency_format, has_email_format, ..) =
                detect_custom_schema_features(&schema_json);
            let options =
                validator_options::<SerdeJson>(&args, has_currency_format, has_email_format)
                    .should_ignore_unknown_formats(args.flag_no_format_validation);
            if let Err(e) = options.build(&schema_json) {
                return fail_clierror!(
                    "JSON Schema Format Validation Error: {e}{}",
                    unknown_format_hint(&e, &options, &schema_json)
                );
            }
            if !args.flag_quiet {
                for warning in lint_schema(&args, &schema_json) {
                    wwarn!("{warning}");
                }
                winfo!("Valid JSON Schema.");
            }
            return Ok(());
        }
        return fail_clierror!("No JSON Schema file supplied.");
    }

    // Check if the last argument is a JSON schema file
    let has_json_schema = args.arg_input.last().is_some_and(|p| is_schema_arg(p));

    // if no JSON Schema supplied, only let csv reader RFC4180-validate csv file
    if !has_json_schema && args.arg_json_schema.is_none() {
        // Warn when a .json file appears earlier in the input list — schema detection
        // only looks at the last positional, so a misordered argument silently falls
        // into RFC 4180 mode.
        if args
            .arg_input
            .iter()
            .rev()
            .skip(1)
            .any(|p| is_schema_arg(p))
        {
            wwarn!(
                "A .json file is present in the input list but is not the last argument. Falling \
                 back to RFC 4180 validation. Move the schema file to the end if you intended \
                 JSON Schema validation."
            );
        }
        if args.flag_sarif.is_some() {
            return fail_incorrectusage_clierror!(
                "--sarif is only supported in JSON Schema validation mode."
            );
        }
        if args.flag_mask_values {
            return fail_incorrectusage_clierror!(
                "--mask-values is only supported in JSON Schema validation mode."
            );
        }
        // For RFC 4180 validation mode, we support Extended Input Support
        return validate_rfc4180_mode(&args);
    }

    // Extract JSON schema from input list if it's the last argument
    let (input_files, json_schema_path) = if has_json_schema {
        // safety: we know the schema is_some() because we checked above
        let schema_path = args.arg_input.last().unwrap().clone();
        let input_files = args.arg_input[..args.arg_input.len() - 1].to_vec();
        (input_files, Some(schema_path))
    } else {
        (args.arg_input.clone(), None)
    };

    // Update args.arg_json_schema if we extracted it from the input list
    let json_schema_arg = if let Some(schema_path) = &json_schema_path {
        Some(schema_path.to_string_lossy().to_string())
    } else {
        args.arg_json_schema.clone()
    };

    // JSON Schema validation only supports a single input file
    if input_files.len() > 1 {
        return fail_clierror!(
            "JSON Schema validation only supports a single input file. Use RFC 4180 validation \
             mode for multiple files."
        );
    }

    // JSON Schema validation requires headers — reject early, before opening the file.
    if args.flag_no_headers {
        return fail_clierror!("Cannot validate CSV without headers against a JSON Schema.");
    }

    // Piped stdin is the input when it is named ("-"), or when no data file is given and
    // stdin is not a terminal (`cat data.csv | qsv validate schema.json`).
    let stdin_input = match input_files.as_slice() {
        [] => !std::io::stdin().is_terminal(),
        [path] => path.as_os_str() == "-",
        _ => false,
    };
    // before spooling stdin, which waits for its end
    if stdin_input && args.flag_sarif.is_some() {
        return fail_incorrectusage_clierror!(
            "--sarif needs a file input: its results point at lines in that file."
        );
    }
    // stdin is read more than once (row count, validation, valid/invalid split), so it is
    // spooled to a temp file first; reading it directly let the row count drain it, and
    // validation then saw no rows and passed. Its outputs are still `stdin.csv.*` in the cwd.
    let stdin_tmpdir;
    let stdin_spool;
    let input_path = if stdin_input {
        stdin_tmpdir = tempfile::tempdir()?;
        let empty_msg = if input_files.is_empty() {
            "Only a JSON Schema file was provided, but no data file to validate. Please provide a \
             data file to validate against the schema, or pipe data to stdin."
        } else {
            "No data on stdin. Please provide at least one input file or pipe data to stdin."
        };
        stdin_spool = spool_stdin(&stdin_tmpdir, empty_msg)?;
        &stdin_spool
    } else {
        input_files.first().ok_or_else(|| {
            if has_json_schema && args.arg_input.len() == 1 {
                CliError::Other(
                    "Only a JSON Schema file was provided, but no data file to validate. Please \
                     provide a data file to validate against the schema."
                        .to_string(),
                )
            } else {
                CliError::Other("No input file provided for JSON Schema validation".to_string())
            }
        })?
    };
    if let Some(sarif_path) = &args.flag_sarif {
        let sarif_path = Path::new(sarif_path);
        let clobbers = |other: &Path| {
            sarif_path.exists() && same_file::is_same_file(sarif_path, other).unwrap_or(false)
        };
        if clobbers(input_path)
            || json_schema_arg
                .as_deref()
                .is_some_and(|s| clobbers(Path::new(s)))
        {
            return fail_incorrectusage_clierror!(
                "--sarif {} would overwrite the input file or the JSON Schema.",
                sarif_path.display()
            );
        }
        // a run that aborts writes no log, so it must not leave an earlier run's log behind
        // for a CI step to upload as current
        match std::fs::remove_file(sarif_path) {
            Ok(()) => {},
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {},
            Err(e) => {
                return fail_clierror!("Cannot replace --sarif {}: {e}", sarif_path.display());
            },
        }
    }
    // base name of the valid/invalid/validation-errors output files
    let output_base = if stdin_input {
        "stdin.csv".to_string()
    } else {
        input_path.to_string_lossy().to_string()
    };

    let mut rconfig = Config::new(Some(&input_path.to_string_lossy().to_string()))
        .no_headers_flag(args.flag_no_headers)
        .set_read_buffer(if std::env::var("QSV_RDR_BUFFER_CAPACITY").is_err() {
            DEFAULT_RDR_BUFFER_CAPACITY * 10
        } else {
            DEFAULT_RDR_BUFFER_CAPACITY
        });

    if args.flag_delimiter.is_some() {
        rconfig = rconfig.delimiter(args.flag_delimiter);
    }
    rconfig = args.with_quoting(rconfig);
    // ignore the "already set" error so re-entrant calls (e.g., qsv used as a library)
    // don't panic; first-call value wins, which is fine for a single-shot command.
    let _ = DELIMITER.set(args.flag_delimiter);

    // the file the outputs take their mode from: the input as Config resolved it (a `dc:`
    // reference is the cached file). The stdin spool is ours, not the user's.
    let output_source: Option<PathBuf> = if stdin_input {
        None
    } else {
        Some(rconfig.path.clone().unwrap_or_else(|| input_path.clone()))
    };

    // in --split-ragged mode, read flexibly so ragged rows don't abort; we detect and
    // quarantine them ourselves. rconfig stays flexible so split_invalid_records' re-read
    // (which demuxes the same ragged rows) also tolerates them.
    if args.flag_split_ragged {
        rconfig = rconfig.flexible(true);
    }

    let mut rdr = rconfig.reader()?;

    // prep progress bar
    #[cfg(any(feature = "feature_capable", feature = "lite"))]
    let progress = ProgressBar::with_draw_target(None, ProgressDrawTarget::stderr_with_hz(5));

    #[cfg(any(feature = "feature_capable", feature = "lite"))]
    let show_progress =
        (args.flag_progressbar || util::get_envvar_flag("QSV_PROGRESSBAR")) && !rconfig.is_stdin();

    // for full row count, prevent CSV reader from aborting on inconsistent column count
    rconfig = rconfig.flexible(true);
    let record_count = util::count_rows(&rconfig)?;
    // keep flexible in --split-ragged mode so split_invalid_records' re-read tolerates ragged rows
    rconfig = rconfig.flexible(args.flag_split_ragged);

    #[cfg(any(feature = "feature_capable", feature = "lite"))]
    if show_progress {
        util::prep_progress(&progress, record_count);
    } else {
        progress.set_draw_target(ProgressDrawTarget::hidden());
    }

    let headers = rdr.byte_headers()?.clone();
    let header_len = headers.len();

    #[cfg(not(feature = "lite"))]
    {
        let qsv_cache_dir = lookup::set_qsv_cache_dir(&args.flag_cache_dir)?;
        // ignore "already set" — first-call value wins; safe under re-entry.
        let _ = QSV_CACHE_DIR.set(qsv_cache_dir);

        let ckan_api = std::env::var("QSV_CKAN_API").unwrap_or_else(|_| args.flag_ckan_api.clone());
        let _ = CKAN_API.set(ckan_api);

        let ckan_token = std::env::var("QSV_CKAN_TOKEN")
            .ok()
            .or_else(|| args.flag_ckan_token.clone());
        let _ = CKAN_TOKEN.set(ckan_token);
    }

    // parse and compile supplied JSON Schema
    let json_schema_path =
        json_schema_path.unwrap_or_else(|| PathBuf::from(json_schema_arg.as_ref().unwrap()));
    let (schema_json, schema_compiled, has_unique_combined): (Value, Validator<CsvJson>, bool) =
            // safety: we know the schema is_some() because we checked above
            match load_json(&json_schema_path.to_string_lossy()) {
            Ok(s) => {
                // parse JSON string - use platform-appropriate JSON deserialization
                // simd_json mutates its input buffer; serde_json reads from the str directly.
                #[cfg(target_endian = "little")]
                let mut s_slice = s.as_bytes().to_vec();
                let json_result = cfg_select! {
                    target_endian = "little" => simd_json::serde::from_slice::<Value>(&mut s_slice),
                    _ => serde_json::from_str::<Value>(&s),
                };

                match json_result {
                    Ok(mut json) => {
                        // Detect custom formats/keywords by walking the parsed schema.
                        // This is robust to whitespace and avoids false matches on
                        // descriptions/titles that mention these strings as text.
                        let (
                            has_currency_format,
                            has_email_format,
                            has_dynamic_enum,
                            has_unique_combined,
                        ) = detect_custom_schema_features(&json);
                        debug!(
                            "Custom formats/keywords: currency: {has_currency_format}, dynamicEnum: {has_dynamic_enum}"
                        );
                        debug!(
                            "uniqueCombinedWith: {has_unique_combined}, email: {has_email_format}"
                        );

                        // compile JSON Schema
                        // `CsvJson` reads fields straight out of the `ByteRecord`.
                        let mut validator_options = validator_options::<CsvJson>(
                            &args,
                            has_currency_format,
                            has_email_format,
                        );

                        if has_dynamic_enum {
                            validator_options = validator_options.with_keyword("dynamicEnum", dyn_enum_validator_factory::<CsvJson>);
                        }

                        if has_unique_combined {
                            // first call wins, as for the statics above
                            let _ = UNIQUE_COMBINED_HEADERS.set(
                                headers.iter().map(|h| String::from_utf8_lossy(h).into_owned()).collect(),
                            );
                            validator_options = validator_options.with_keyword("uniqueCombinedWith", unique_combined_with_validator_factory::<CsvJson>);
                        }

                        drop_required_headers(&mut json, &headers);
                        match validator_options.build(&json) {
                            Ok(schema) => {
                                if !args.flag_no_format_validation {
                                    warn_unknown_formats(&json, &validator_options, &schema);
                                }
                                (json, schema, has_unique_combined)
                            },
                            Err(e) => {
                                return fail_clierror!(r"Cannot compile JSONschema. error: {e}
Try running `qsv validate schema {}` to check the JSON Schema file.", json_schema_path.to_string_lossy());
                            },
                        }
                    },
                    Err(e) => {
                        return fail_clierror!(r"Unable to parse JSONschema. error: {e}
Try running `qsv validate schema {}` to check the JSON Schema file.", json_schema_arg.as_ref().unwrap());
                    },
                }
            },
            Err(e) => {
                return fail_clierror!("Unable to retrieve JSONschema. error: {e}");
            },
        };

    if log::log_enabled!(log::Level::Debug) {
        // only log if debug is enabled
        // as it can be quite large and expensive to deserialize the schema
        debug!("schema json: {schema_json:?}");
    }

    // get JSON types for each column in CSV file
    let header_types = get_json_types(&headers, &schema_json)?;
    let columns = csv_json::Columns::new(&header_types);

    // how many rows read and processed as batches
    let mut row_number: u64 = 0;
    // how many invalid rows found
    let mut invalid_count: u64 = 0;

    let num_jobs = util::njobs(args.flag_jobs);

    // amortize allocations
    let mut valid_flags: BitVec = BitVec::with_capacity(record_count as usize);
    let batch_size = util::optimal_batch_size(&rconfig, args.flag_batch, num_jobs);
    let mut batch = Vec::with_capacity(batch_size);
    let mut batch_validation_results: Vec<Option<Vec<FieldError>>> = Vec::with_capacity(batch_size);
    // opened at the first invalid row, so an all-valid run leaves an earlier report untouched
    let mut error_report: Option<ErrorReport> = None;
    let mut sarif_results: Option<Vec<SarifResult>> = args.flag_sarif.as_ref().map(|_| Vec::new());
    let mut sarif_truncated = false;
    let sarif_max_results = match args.flag_sarif_max_results {
        0 => usize::MAX,
        n => n,
    };
    // A compressed or converted input is read as a different CSV than the bytes on disk, so its
    // rows have no line in the file: those results get no region.
    let sarif_lines = args.flag_sarif.is_some()
        && !is_snappy_extension(input_path)
        && matches!(get_special_format(input_path), SpecialFormat::Unknown);
    // for sarif_row_line
    let mut sarif_peek_file = if sarif_lines {
        // small buffer: it is refilled after a seek for each invalid row
        File::open(input_path)
            .ok()
            .map(|f| BufReader::with_capacity(256, f))
    } else {
        None
    };
    let comment_char = rconfig.comment;
    let (preamble_bytes, preamble_lines) = if sarif_peek_file.is_some() {
        rconfig.preamble_offset()?
    } else {
        (0, 0)
    };
    let flag_trim = args.flag_trim;
    let flag_fail_fast = args.flag_fail_fast;
    let mask_values = args.flag_mask_values;
    let split_ragged = args.flag_split_ragged;
    let mut itoa_buffer = itoa::Buffer::new();
    let batch_pariter_min_len = batch_size / num_jobs;

    // main loop to read CSV and construct batches for parallel processing.
    // each batch is processed via Rayon parallel iterator.
    // loop exits when batch is empty.
    'batch_loop: loop {
        let mut batch_len = 0_usize;
        for slot in 0..batch_size {
            if slot == batch.len() {
                batch.push(csv::ByteRecord::with_capacity(500, header_len + 1));
            }
            // read_byte_record clears the record, so a reused slot keeps only its allocation
            let record = &mut batch[slot];
            match rdr.read_byte_record(record) {
                Ok(true) => {
                    row_number += 1;
                    // Append the row number as an extra ByteRecord field at index `header_len`.
                    // It travels with the record into the parallel closure where it's read back
                    // via `record[header_len]` for error-report formatting. Schema validation
                    // does not see it: `columns` has `header_len` entries.
                    record.push_field(itoa_buffer.format(row_number).as_bytes());
                    if flag_trim {
                        record.trim();
                    }
                    batch_len += 1;
                },
                Ok(false) => break, // nothing else to add to batch
                Err(e) => {
                    return fail_clierror!("Error reading row: {row_number}: {e}");
                },
            }
        }

        if batch_len == 0 {
            // break out of infinite loop when at EOF
            break 'batch_loop;
        }

        // do actual validation via Rayon parallel iterator
        // validation_results vector should have same row count and in same order as input CSV
        let validate_record = |record: &ByteRecord| -> Option<Vec<FieldError>> {
            // --split-ragged: a ragged row has a field count != header_len. Because we append
            // the row number as an extra field, a well-formed row here has exactly
            // header_len + 1 fields. Ragged rows are always marked invalid (quarantined) and
            // skip schema validation entirely (which would otherwise silently zip to the
            // shorter length and possibly pass). The reader is only flexible when
            // --split-ragged is set, so this never fires otherwise.
            if split_ragged && record.len() != header_len + 1 {
                std::hint::cold_path();
                return Some(vec![FieldError {
                    field:   "<RECORD>".to_string(),
                    rule:    RAGGED_ROW_RULE,
                    message: format!(
                        "found {} fields, but expected {header_len}",
                        record.len() - 1
                    ),
                }]);
            }

            // Decodes the row once and borrows from it.
            let row = csv_json::Row::new(&columns, record);
            let json_instance = row.node();

            // validate the record against the JSON Schema
            // Fast-check with is_valid() and short-circuit valid records. Schemas with
            // stateful validators (uniqueCombinedWith) skip it: that keyword's is_valid
            // always answers false so the check-and-record happens once, in iter_errors.
            // iter_errors, unlike evaluate(), builds no output tree; on error-heavy files
            // it is about 2x faster.
            if !has_unique_combined && schema_compiled.is_valid(json_instance) {
                return None;
            }
            let errors: Vec<_> = schema_compiled.iter_errors(json_instance).collect();
            if errors.is_empty() {
                return None;
            }
            std::hint::cold_path();
            // there can be multiple validation errors for a single record
            Some(
                errors
                    .iter()
                    .map(|e| {
                        let message = if mask_values {
                            e.masked_with(MASK_PLACEHOLDER).to_string()
                        } else {
                            e.to_string()
                        };
                        FieldError {
                            field:   instance_field(e.instance_path()),
                            rule:    sarif_rule_for_keyword(e.kind().keyword()),
                            message: coded_values_message(e, &message, &schema_json)
                                .unwrap_or(message),
                        }
                    })
                    .collect(),
            )
        };
        if has_unique_combined {
            // uniqueCombinedWith accepts whichever row with a combination it sees first, so
            // rows must reach it in file order: in parallel, which duplicate was flagged
            // changed from run to run.
            batch_validation_results.clear();
            batch_validation_results.extend(batch[..batch_len].iter().map(validate_record));
        } else {
            batch[..batch_len]
                .par_iter()
                .with_min_len(batch_pariter_min_len)
                .map(validate_record)
                .collect_into_vec(&mut batch_validation_results);
        }

        // write to validation error report, but keep Vec<bool> to gen valid/invalid files later
        // because Rayon collect() guarantees original order, we can sequentially append results
        // to vector with each batch
        let start_idx = valid_flags.len();
        // extend by the actual batch length, not batch_size — the last batch may be partial,
        // and over-extending would leave trailing `true` flags for nonexistent rows.
        valid_flags.extend(std::iter::repeat_n(true, batch_len));
        for (i, result) in batch_validation_results.drain(..).enumerate() {
            let Some(field_errors) = result else {
                continue;
            };
            invalid_count += 1;
            // safe set(): negligible cost on this path (dominated by validator work)
            valid_flags.set(start_idx + i, false);
            let record = &batch[i];
            // the row number is always the last appended field, regardless of raggedness
            // safety: row number was appended via itoa, so it is always valid ASCII
            let row_number_string = simdutf8::basic::from_utf8(&record[record.len() - 1]).unwrap();
            let report = match error_report.as_mut() {
                Some(report) => report,
                None => error_report
                    .insert(ErrorReport::create(output_source.as_deref(), &output_base)?),
            };
            report.write_row(row_number_string, &field_errors)?;
            if let Some(sarif_results) = sarif_results.as_mut() {
                if sarif_results.len() == sarif_max_results {
                    sarif_truncated = true;
                    continue;
                }
                let line = record.position().filter(|_| sarif_lines).map_or(0, |pos| {
                    preamble_lines
                        + sarif_row_line(
                            pos.byte() + preamble_bytes,
                            pos.line(),
                            sarif_peek_file.as_mut(),
                            comment_char,
                        )
                });
                for fe in field_errors {
                    if sarif_results.len() == sarif_max_results {
                        sarif_truncated = true;
                        break;
                    }
                    sarif_results.push(SarifResult {
                        row: row_number_string.to_string(),
                        line,
                        error: fe,
                    });
                }
            }
        }

        #[cfg(any(feature = "feature_capable", feature = "lite"))]
        if show_progress {
            progress.inc(batch_len as u64);
        }

        // for fail-fast, exit loop if batch has any error
        if flag_fail_fast && invalid_count > 0 {
            break 'batch_loop;
        }
    } // end batch loop

    #[cfg(any(feature = "feature_capable", feature = "lite"))]
    if show_progress {
        progress.set_message(format!(
            " validated {} records.",
            HumanCount(progress.length().unwrap())
        ));
        util::finish_progress(&progress);
    }

    // written before any of the returns below, so it exists whether or not rows were invalid
    if let (Some(sarif_path), Some(sarif_results)) = (&args.flag_sarif, sarif_results) {
        if sarif_truncated {
            wwarn!(
                "--sarif: wrote the first {sarif_max_results} results only; see \
                 {output_base}.validation-errors.tsv for all errors."
            );
        }
        write_sarif_report(
            sarif_path,
            input_path,
            &sarif_results,
            sarif_truncated.then_some(sarif_max_results),
        )?;
    }

    if invalid_count == 0 {
        // no invalid records found
        // see if we need to pass all valid records to output
        if let Some(valid_output) = args.flag_valid_output {
            // pass all valid records to output and return exit code 1
            let valid_path = if valid_output == "-" {
                // write to stdout
                None
            } else {
                Some(valid_output)
            };

            let mut valid_wtr = Config::new(valid_path.as_ref()).writer()?;
            valid_wtr.write_byte_record(&headers)?;

            let mut rdr = rconfig.reader()?;
            let mut record = csv::ByteRecord::new();
            while rdr.read_byte_record(&mut record)? {
                valid_wtr.write_byte_record(&record)?;
            }
            valid_wtr.flush()?;
            // return 1 as an exitcode and the number of valid rows to stderr
            return fail_clierror!("{row_number}");
        }
    } else {
        // there are invalid records. write out invalid/valid/errors output files.
        // if 100% invalid, valid file isn't needed, but this is rare so OK creating empty file.
        woutinfo!("Writing invalid/valid/error files...");

        let input_path = output_base;

        if let Some(report) = error_report {
            report.install()?;
        }

        let valid_suffix = args.flag_valid.unwrap_or_else(|| "valid".to_string());
        let invalid_suffix = args.flag_invalid.unwrap_or_else(|| "invalid".to_string());

        split_invalid_records(
            &rconfig,
            output_source.as_deref(),
            &valid_flags[..],
            &headers,
            &input_path,
            &valid_suffix,
            &invalid_suffix,
        )?;

        // done with validation; print output
        let fail_fast_msg = if args.flag_fail_fast {
            format!(
                "fail-fast enabled. stopped after row {}.\n",
                HumanCount(row_number)
            )
        } else {
            String::new()
        };

        return fail_clierror!(
            "{fail_fast_msg}{} out of {} records invalid.",
            HumanCount(invalid_count),
            HumanCount(row_number)
        );
    }

    if !args.flag_quiet {
        winfo!("All {} records valid.", HumanCount(row_number));
    }
    Ok(())
}

/// The column an error points at, as the plain column name. Instance locations are JSON
/// Pointers, so `/` and `~` inside a name arrive escaped (`~1`, `~0`). A CSV row is a flat
/// object, so the pointer is at most one segment; it is decoded here rather than with
/// `Location::segments()`, which would turn a column named `01` into the array index `1`.
/// `~1` must be decoded before `~0`, or a literal `~1` in a name (escaped `~01`) becomes `/`.
fn instance_field(location: &Location) -> String {
    let pointer = location.as_str();
    let field = pointer.trim_prefix('/');
    if field.contains('~') {
        field.replace("~1", "/").replace("~0", "~")
    } else {
        field.to_string()
    }
}

/// Copy all of stdin to `<tmpdir>/stdin.csv` and return its path; empty stdin fails with
/// `empty_msg`.
fn spool_stdin(tmpdir: &tempfile::TempDir, empty_msg: &str) -> CliResult<PathBuf> {
    let path = tmpdir.path().join("stdin.csv");
    let mut file = File::create(&path)?;
    let copied = std::io::copy(&mut std::io::stdin().lock(), &mut file)?;
    if copied == 0 {
        return fail_clierror!("{empty_msg}");
    }
    file.flush()?;
    // recorded like `util::process_input`'s spool, so `Config` reads it with stdin's
    // delimiter rather than the one its made-up `.csv` extension implies
    let _ = crate::config::STDIN_SPOOL.set(path.canonicalize().unwrap_or_else(|_| path.clone()));
    Ok(path)
}

/// Validate multiple files in RFC 4180 mode with Extended Input Support
fn validate_rfc4180_mode(args: &Args) -> CliResult<()> {
    use tempfile::tempdir;

    let tmpdir = tempdir()?;
    // with no input file, read piped stdin (a terminal still gets the "no data" error)
    let arg_input = if args.arg_input.is_empty() && !std::io::stdin().is_terminal() {
        vec![PathBuf::from("-")]
    } else {
        args.arg_input.clone()
    };
    let processed_inputs = util::process_input_with_sources(arg_input, &tmpdir, "")?;
    let input_count = processed_inputs.len();

    let flag_json = args.flag_json || args.flag_pretty_json;
    let flag_pretty_json = args.flag_pretty_json;

    // --split-ragged output naming: valid/invalid suffixes
    let split_ragged = args.flag_split_ragged;
    let valid_suffix = args
        .flag_valid
        .clone()
        .unwrap_or_else(|| "valid".to_string());
    let invalid_suffix = args
        .flag_invalid
        .clone()
        .unwrap_or_else(|| "invalid".to_string());

    // computed for every input before any is validated, so a clash writes nothing
    let output_bases = if split_ragged {
        split_output_bases(&processed_inputs, &valid_suffix, &invalid_suffix)?
    } else {
        vec![String::new(); input_count]
    };

    let mut all_valid = true;
    let mut total_files = 0;
    let mut valid_files = 0;
    let mut total_split_count: u64 = 0;

    for ((input_path, source), output_base) in processed_inputs.into_iter().zip(output_bases) {
        total_files += 1;
        let input_name = source.display_name();

        if !args.flag_quiet && input_count > 1 {
            woutinfo!("Validating: {input_name}");
        }

        let mut rconfig = Config::new(Some(&input_path.to_string_lossy().to_string()))
            .no_headers_flag(args.flag_no_headers)
            .set_read_buffer(if std::env::var("QSV_RDR_BUFFER_CAPACITY").is_err() {
                DEFAULT_RDR_BUFFER_CAPACITY * 10
            } else {
                DEFAULT_RDR_BUFFER_CAPACITY
            });

        if args.flag_delimiter.is_some() {
            rconfig = rconfig.delimiter(args.flag_delimiter);
        }
        rconfig = args.with_quoting(rconfig);

        // in --split-ragged mode, read flexibly so ragged rows are diverted rather than aborting
        if split_ragged {
            rconfig = rconfig.flexible(true);
        }

        let mut rdr = match rconfig.reader() {
            Ok(reader) => reader,
            Err(e) => {
                if flag_json {
                    let file_error = json!({
                        "errors": [{
                            "title": "File validation error",
                            "detail": format!("Cannot read file {input_name}: {e}"),
                            "meta": {
                                "file": input_name
                            }
                        }]
                    });
                    let json_error = if flag_pretty_json {
                        // safety: we know file_error is valid JSON
                        simd_json::to_string_pretty(&file_error).unwrap()
                    } else {
                        file_error.to_string()
                    };
                    return fail_clierror!("{json_error}");
                }
                return fail_clierror!("Cannot read file {input_name}: {e}");
            },
        };

        // a nested zip entry's split files go in a folder next to the archive. Note the
        // folders this creates (deepest first), to remove them again if nothing is written.
        let mut created_dirs = Vec::new();
        if split_ragged
            && let Some(parent) = Path::new(&output_base).parent()
            && !parent.as_os_str().is_empty()
        {
            let mut dir = parent;
            while !dir.exists() {
                created_dirs.push(dir.to_path_buf());
                match dir.parent() {
                    Some(p) if !p.as_os_str().is_empty() => dir = p,
                    _ => break,
                }
            }
            std::fs::create_dir_all(parent)?;
        }

        // Validate the file
        let validation_result = validate_single_file_rfc4180(
            &mut rdr,
            &rconfig,
            flag_json,
            flag_pretty_json,
            args.flag_quiet,
            split_ragged,
            &valid_suffix,
            &invalid_suffix,
            &output_base,
            permission_source(&source),
        );
        // remove_dir only removes an empty folder, so this never removes split files
        for dir in &created_dirs {
            let _ = std::fs::remove_dir(dir);
        }

        match validation_result {
            Ok(0) => {
                valid_files += 1;
            },
            Ok(n) => {
                // --split-ragged: n ragged rows were quarantined into this file's .invalid output
                all_valid = false;
                total_split_count += n;
                if !args.flag_quiet && input_count > 1 {
                    woutinfo!("⚠ {input_name}: {n} ragged row(s) quarantined");
                }
            },
            Err(e) => {
                all_valid = false;
                if !args.flag_quiet && input_count > 1 {
                    woutinfo!("❌ {input_name}: {e}");
                }
                // For single files, return the error directly to maintain backward compatibility
                if input_count == 1 {
                    return Err(e);
                }
            },
        }
    }

    // Summary
    if !args.flag_quiet && input_count > 1 {
        if all_valid {
            winfo!("✅ All {} files are valid.", total_files);
        } else {
            winfo!(
                "❌ {} out of {} files are invalid.",
                total_files - valid_files,
                total_files
            );
        }
    }

    if all_valid {
        Ok(())
    } else if total_split_count > 0 {
        // --split-ragged: split files were produced; return non-zero with the quarantine count
        fail_clierror!(
            "{} ragged row(s) quarantined across {} file(s).",
            HumanCount(total_split_count),
            total_files
        )
    } else if input_count > 1 {
        fail_clierror!(
            "{} out of {} files failed validation",
            total_files - valid_files,
            total_files
        )
    } else {
        // For single files, just return the error without the summary message
        Err(CliError::Other("Validation failed".to_string()))
    }
}

/// Where each input's `--split-ragged` files go: next to the input, named for it
/// as given (a `.sz` file keeps its `.sz`, as in JSON Schema mode), never in the
/// temp dir `process_input` unpacked it into, which is removed on exit. A zip
/// entry's are named `<archive>.<entry path>` (a nested entry's go in a folder
/// next to the archive); stdin's are `stdin.csv.*` in the current directory.
///
/// Errors before anything is written if any split file would be written twice,
/// or would overwrite an input. Paths are compared by their real directory, so
/// `data.csv` and `./data.csv` are the same file.
fn split_output_bases(
    inputs: &[(PathBuf, InputSource)],
    valid_suffix: &str,
    invalid_suffix: &str,
) -> CliResult<Vec<String>> {
    let real = |dir: &Path, name: &Path| -> std::io::Result<PathBuf> {
        let dir = if dir.as_os_str().is_empty() {
            Path::new(".")
        } else {
            dir
        };
        Ok(dir.canonicalize()?.join(name))
    };
    let parent_and_name = |p: &Path| {
        (
            p.parent().unwrap_or_else(|| Path::new("")).to_path_buf(),
            PathBuf::from(p.file_name().unwrap_or_default()),
        )
    };

    enum Owner {
        Input(String),
        SplitFileOf(String),
    }
    // every input's real file, so no split file overwrites one before it is read
    let mut taken: HashMap<PathBuf, Owner> = HashMap::new();
    for (_, source) in inputs {
        let file = match source {
            InputSource::Stdin => continue,
            InputSource::File(p) | InputSource::Snappy(p) => p,
            InputSource::ZipEntry { archive, .. } => archive,
        };
        taken.insert(
            file.canonicalize()?,
            Owner::Input(file.display().to_string()),
        );
    }

    let mut bases = Vec::with_capacity(inputs.len());
    for (_, source) in inputs {
        // the directory the split files go in (as given), and their name in it
        let (dir, name) = match source {
            InputSource::Stdin => (PathBuf::new(), PathBuf::from("stdin.csv")),
            InputSource::File(p) | InputSource::Snappy(p) => parent_and_name(p),
            InputSource::ZipEntry { archive, entry } => {
                let (dir, archive_name) = parent_and_name(archive);
                let mut name = archive_name.into_os_string();
                name.push(".");
                name.push(entry.as_os_str());
                (dir, PathBuf::from(name))
            },
        };
        let base = dir.join(&name);
        let real_base = real(&dir, &name)?;
        let input_name = source.display_name();
        for suffix in [valid_suffix, invalid_suffix, "validation-errors.tsv"] {
            let mut file = real_base.clone().into_os_string();
            file.push(".");
            file.push(suffix);
            let shown = format!("{}.{suffix}", base.display());
            match taken.insert(PathBuf::from(file), Owner::SplitFileOf(input_name.clone())) {
                None => {},
                Some(Owner::Input(other)) => {
                    return fail_incorrectusage_clierror!(
                        "--split-ragged: `{input_name}` would write `{shown}`, overwriting input \
                         `{other}` before it is read."
                    );
                },
                Some(Owner::SplitFileOf(other)) => {
                    return fail_incorrectusage_clierror!(
                        "--split-ragged: `{other}` and `{input_name}` would both write `{shown}`. \
                         Validate them in separate runs, or change --valid/--invalid."
                    );
                },
            }
        }
        bases.push(base.to_string_lossy().into_owned());
    }
    Ok(bases)
}

/// Validate a single file in RFC 4180 mode
fn validate_single_file_rfc4180(
    rdr: &mut csv::Reader<Box<dyn std::io::Read + Send + 'static>>,
    rconfig: &Config,
    flag_json: bool,
    flag_pretty_json: bool,
    quiet: bool,
    split_ragged: bool,
    valid_suffix: &str,
    invalid_suffix: &str,
    output_base: &str,
    output_source: Option<&Path>,
) -> CliResult<u64> {
    // first, let's validate the header row
    let mut header_msg = String::new();
    let mut header_len = 0_usize;
    let mut field_vec: Vec<String> = Vec::new();
    if !rconfig.no_headers {
        let fields_result = rdr.headers();
        match fields_result {
            Ok(fields) => {
                header_len = fields.len();
                field_vec.reserve(header_len);
                for field in fields {
                    field_vec.push(field.to_string());
                }
                let field_list = field_vec.join(r#"", ""#);
                header_msg = format!(
                    "{} Columns: (\"{field_list}\");",
                    HumanCount(header_len as u64)
                );
            },
            Err(e) => {
                // we're returning a JSON error for the header,
                // so we have more machine-friendly details
                if flag_json {
                    // there's a UTF-8 error, so we report utf8 error metadata
                    if let csv::ErrorKind::Utf8 { pos, err } = e.kind() {
                        let header_error = json!({
                            "errors": [{
                                "title" : "Header UTF-8 validation error",
                                "detail" : format!("{e}"),
                                "meta": {
                                    "record_position": format!("{pos:?}"),
                                    "record_error": format!("{err}"),
                                }
                            }]
                        });
                        let json_error = if flag_pretty_json {
                            // safety: we know header_error is valid JSON
                            simd_json::to_string_pretty(&header_error).unwrap()
                        } else {
                            header_error.to_string()
                        };

                        return fail_encoding_clierror!("{json_error}");
                    }
                    // it's not a UTF-8 error, so we report a generic
                    // header validation error
                    let header_error = json!({
                        "errors": [{
                            "title" : "Header Validation error",
                            "detail" : format!("{e}"),
                        }]
                    });
                    let json_error = if flag_pretty_json {
                        // safety: we know header_error is valid JSON
                        simd_json::to_string_pretty(&header_error).unwrap()
                    } else {
                        header_error.to_string()
                    };
                    return fail_encoding_clierror!("{json_error}");
                }
                // we're not returning a JSON error, so we can use
                // a user-friendly error message with suggestions
                if let csv::ErrorKind::Utf8 { pos, err } = e.kind() {
                    return fail_encoding_clierror!(
                        "non-utf8 sequence detected in header, position {pos:?}.\n{err}\nUse `qsv \
                         input` to fix formatting and to handle non-utf8 sequences.\n
                         Alternatively, transcode your data to UTF-8 first using `iconv` or \
                         `recode`."
                    );
                }
                // its not a UTF-8 error, report a generic header validation error
                return fail_clierror!("Header Validation error: {e}.");
            },
        }
    }

    // --split-ragged: stream rows, routing well-formed rows to `<output_base>.<valid_suffix>`
    // and ragged rows (wrong column count) to `<output_base>.<invalid_suffix>`, with a report
    // appended to `<output_base>.validation-errors.tsv`, instead of aborting on the first ragged
    // row. Genuine parse errors (bad quoting) and non-UTF-8 data still abort. The reader is only
    // flexible when --split-ragged is set, so ragged rows arrive here instead of erroring.
    if split_ragged {
        let has_headers = !rconfig.no_headers;
        let header_record = if has_headers {
            rdr.byte_headers()?.clone()
        } else {
            ByteRecord::new()
        };

        // Stream valid rows to a temp `OutputFile`, renamed into `<output_base>.<valid_suffix>`
        // only if we actually quarantine a ragged row. This way a clean file never truncates or
        // deletes a pre-existing `.valid` file (matching JSON Schema mode's "no output when all
        // valid"), and an aborted run leaves no stray files - the temp is removed on drop. The
        // `.invalid` writer and error report are likewise created lazily, only once the first
        // ragged row is seen.
        let valid_path = format!("{output_base}.{valid_suffix}");
        let mut valid_wtr =
            OutputFile::csv_writer(output_source, &valid_path, "validate-valid", false, false)?;
        if has_headers {
            valid_wtr.write_byte_record(&header_record)?;
        }
        let mut invalid_wtr: Option<csv::Writer<OutputFile>> = None;

        // expected width = header count, or (with --no-headers) the first data record's width
        let mut expected_len = header_len; // 0 until first record sets it when --no-headers
        let mut split_count: u64 = 0;
        let mut data_row_num: u64 = 0;
        let mut error_messages: Vec<String> = Vec::new();
        let mut record = ByteRecord::new();

        loop {
            match rdr.read_byte_record(&mut record) {
                Ok(false) => break,
                Ok(true) => {
                    data_row_num += 1;
                    // non-UTF-8 still aborts (--split-ragged only diverts column-count mismatches)
                    if simdutf8::basic::from_utf8(record.as_slice()).is_err() {
                        return fail_encoding_clierror!(
                            "non-utf8 sequence at record {data_row_num}.\nInvalid record: \
                             {record:?}\nUse `qsv input` to fix formatting and to handle non-utf8 \
                             sequences.\nAlternatively, transcode your data to UTF-8 first using \
                             `iconv` or `recode`."
                        );
                    }
                    if expected_len == 0 {
                        // --no-headers: the first data record defines the expected width
                        expected_len = record.len();
                    }
                    if record.len() == expected_len {
                        valid_wtr.write_byte_record(&record)?;
                    } else {
                        split_count += 1;
                        // lazily create the invalid writer on the first ragged row; it must be
                        // flexible since ragged rows vary in width
                        if invalid_wtr.is_none() {
                            let mut w = OutputFile::csv_writer(
                                output_source,
                                &format!("{output_base}.{invalid_suffix}"),
                                "validate-invalid",
                                true,
                                true,
                            )?;
                            if has_headers {
                                w.write_byte_record(&header_record)?;
                            }
                            invalid_wtr = Some(w);
                        }
                        // safety: just ensured Some above
                        invalid_wtr.as_mut().unwrap().write_byte_record(&record)?;
                        error_messages.push(format!(
                            "{data_row_num}\t<RECORD>\tfound {} fields, but expected \
                             {expected_len}",
                            record.len()
                        ));
                    }
                },
                Err(e) => {
                    // with a flexible reader, UnequalLengths never fires; any error here is a
                    // genuine, non-recoverable parse error — still abort.
                    return fail_clierror!(
                        "Validation error: {e}.\nLast valid record: {data_row_num}"
                    );
                },
            }
        }

        if split_count == 0 {
            // clean file: dropping the writer removes the temp, so no output is produced and
            // any pre-existing `.valid` file is left untouched, consistent with JSON Schema mode
            drop(valid_wtr);
        } else {
            // rename the temp into place atomically; only now does `.valid` appear/get replaced.
            // Its check was deferred, as a clean run never replaces it; it is installed first, so
            // failing here leaves every earlier output as it was.
            valid_wtr.get_ref().check_replaceable()?;
            OutputFile::install_csv(valid_wtr)?;
            if let Some(w) = invalid_wtr {
                OutputFile::install_csv(w)?;
            }
            write_error_report(output_source, output_base, error_messages)?;
        }

        if !quiet {
            if flag_json {
                let summary = json!({
                    "split_ragged": {
                        "valid_records": data_row_num - split_count,
                        "quarantined_records": split_count,
                        "valid_file": if split_count > 0 { json!(valid_path) } else { json!(null) },
                        "invalid_file": if split_count > 0 {
                            json!(format!("{output_base}.{invalid_suffix}"))
                        } else {
                            json!(null)
                        },
                        "error_report": if split_count > 0 {
                            json!(format!("{output_base}.validation-errors.tsv"))
                        } else {
                            json!(null)
                        },
                    }
                });
                let out = if flag_pretty_json {
                    // safety: summary is valid JSON by construction
                    simd_json::to_string_pretty(&summary).unwrap()
                } else {
                    summary.to_string()
                };
                woutinfo!("{out}");
            } else if split_count == 0 {
                woutinfo!("Valid: {header_msg} No ragged rows found.");
            } else {
                woutinfo!(
                    "{} ragged row(s) quarantined out of {} data row(s).\nWrote \
                     {output_base}.{invalid_suffix} and {output_base}.validation-errors.tsv",
                    HumanCount(split_count),
                    HumanCount(data_row_num)
                );
            }
        }

        return Ok(split_count);
    }

    // Now, let's validate the rest of the records the fastest way possible.
    // We do this by using csv::ByteRecord, which does not validate utf8
    // making for higher throughput and lower memory usage compared to csv::StringRecord
    // which validates each field SEPARATELY as a utf8 string.
    // Combined with simdutf8::basic::from_utf8(), we utf8-validate the entire record in one go
    // as a slice of bytes, this approach is much faster than csv::StringRecord's
    // per-field validation.
    let mut record = csv::ByteRecord::with_capacity(500, header_len);
    let mut result;
    let mut record_idx: u64 = 0;

    'rfc4180_check: loop {
        result = rdr.read_byte_record(&mut record);
        if let Err(e) = result {
            // read_byte_record() does not validate utf8, so we know this is not a utf8 error
            if flag_json {
                // we're returning a JSON error, so we have more machine-friendly details
                // using the JSON API error format

                let validation_error = json!({
                    "errors": [{
                        "title" : "Validation error",
                        "detail" : format!("{e}"),
                        "meta": {
                            "last_valid_record": format!("{record_idx}"),
                        }
                    }]
                });

                let json_error = if flag_pretty_json {
                    // safety: we know validation_error is valid JSON
                    simd_json::to_string_pretty(&validation_error).unwrap()
                } else {
                    validation_error.to_string()
                };

                return fail!(json_error);
            }

            // we're not returning a JSON error, so we can use a
            // user-friendly error message with a fixlengths suggestion
            if let csv::ErrorKind::UnequalLengths {
                expected_len: _,
                len: _,
                pos: _,
            } = e.kind()
            {
                return fail_clierror!(
                    "Validation error: {e}.\nUse `qsv fixlengths` to fix record length issues."
                );
            }
            return fail_clierror!("Validation error: {e}.\nLast valid record: {record_idx}");
        }

        // use SIMD accelerated UTF-8 validation, validate the entire record in one go
        if simdutf8::basic::from_utf8(record.as_slice()).is_err() {
            // there's a UTF-8 error, so we report utf8 error metadata
            if flag_json {
                let validation_error = json!({
                    "errors": [{
                        "title" : "UTF-8 validation error",
                        "detail" : "Cannot parse CSV record as UTF-8",
                        "meta": {
                            "last_valid_record": format!("{record_idx}"),
                            "invalid_record": format!("{record:?}"),
                        }
                    }]
                });

                let json_error = if flag_pretty_json {
                    // safety: we know validation_error is valid JSON
                    simd_json::to_string_pretty(&validation_error).unwrap()
                } else {
                    validation_error.to_string()
                };
                return fail_encoding_clierror!("{json_error}");
            }
            // we're not returning a JSON error, so we can use a
            // user-friendly error message with utf8 transcoding suggestions
            return fail_encoding_clierror!(
                r"non-utf8 sequence at record {record_idx}.
Invalid record: {record:?}
Use `qsv input` to fix formatting and to handle non-utf8 sequences.
Alternatively, transcode your data to UTF-8 first using `iconv` or `recode`."
            );
        }

        if result.is_ok_and(|more_data| !more_data) {
            // we've read the CSV to the end, so break out of loop
            break 'rfc4180_check;
        }
        record_idx += 1;
    } // end rfc4180_check loop

    // if we're here, we know the CSV is valid
    let msg = if flag_json {
        let rfc4180 = RFC4180Struct {
            delimiter_char: rconfig.get_delimiter() as char,
            header_row:     !rconfig.no_headers,
            quote_char:     rconfig.is_quoting().then_some(rconfig.quote as char),
            num_records:    record_idx,
            num_fields:     header_len as u64,
            fields:         field_vec,
        };

        if flag_pretty_json {
            // safety: we know rfc4180 is populated and serializable as JSON
            simd_json::to_string_pretty(&rfc4180).unwrap()
        } else {
            // safety: we know rfc4180 is populated and serializable as JSON
            simd_json::to_string(&rfc4180).unwrap()
        }
    } else {
        let delim_display = if rconfig.get_delimiter() == b'\t' {
            "TAB".to_string()
        } else {
            (rconfig.get_delimiter() as char).to_string()
        };
        format!(
            "Valid: {header_msg} Records: {}; Delimiter: {delim_display}",
            HumanCount(record_idx)
        )
    };
    if !quiet {
        woutinfo!("{msg}");
    }

    // if we're here, the CSV is valid (no ragged rows to split out)
    Ok(0)
}

/// Re-reads the input CSV and demuxes records into `.valid` / `.invalid` files.
///
/// We intentionally re-read the input rather than streaming during the validation loop:
/// - The OS page cache makes the second read very cheap (the file was just read once).
/// - The all-valid case is the common case and currently produces no output files at all; a
///   streaming approach would have to write every record to `.valid` and then delete the file on
///   success, costing extra I/O on the hot path.
/// - Memory is bounded — we keep only the `BitVec` of valid/invalid flags, not the records
///   themselves.
///
/// Only called when there is at least one invalid record.
fn split_invalid_records(
    rconfig: &Config,
    source: Option<&Path>,
    valid_flags: &BitSlice,
    headers: &ByteRecord,
    input_path: &str,
    valid_suffix: &str,
    invalid_suffix: &str,
) -> CliResult<()> {
    // track how many rows read for splitting into valid/invalid
    // should not exceed row_number when aborted early due to fail-fast
    let mut split_row_num: usize = 0;

    // prepare output writers
    let mut valid_wtr = OutputFile::csv_writer(
        source,
        &format!("{input_path}.{valid_suffix}"),
        "validate-valid",
        false,
        true,
    )?;
    valid_wtr.write_byte_record(headers)?;

    // the invalid writer must be flexible when quarantining ragged rows (--split-ragged),
    // since those rows have field counts that differ from the header width.
    let mut invalid_wtr = OutputFile::csv_writer(
        source,
        &format!("{input_path}.{invalid_suffix}"),
        "validate-invalid",
        rconfig.flexible,
        true,
    )?;
    invalid_wtr.write_byte_record(headers)?;

    let mut rdr = rconfig.reader()?;

    let valid_flags_len = valid_flags.len();

    let mut record = csv::ByteRecord::new();
    while rdr.read_byte_record(&mut record)? {
        // length of valid_flags is max number of rows we can split
        if split_row_num >= valid_flags_len {
            break;
        }

        if valid_flags[split_row_num] {
            valid_wtr.write_byte_record(&record)?;
        } else {
            invalid_wtr.write_byte_record(&record)?;
        }
        split_row_num += 1;
    }

    OutputFile::install_csv(valid_wtr)?;
    OutputFile::install_csv(invalid_wtr)
}

/// The user's file a `--split-ragged` input came from, which its outputs take their mode from:
/// the archive for a zip entry, the `.sz` file for a decompressed one, and none for stdin.
fn permission_source(source: &InputSource) -> Option<&Path> {
    match source {
        InputSource::Stdin => None,
        InputSource::File(p) | InputSource::Snappy(p) => Some(p),
        InputSource::ZipEntry { archive, .. } => Some(archive),
    }
}

/// Where an output named `path` is written. `File::create` used to write these in place, and
/// a symlinked output keeps that behaviour although it is now renamed into place: its target is
/// replaced, not the link (a dangling one creates its target).
fn output_dest(path: &str) -> CliResult<PathBuf> {
    let mut dest = PathBuf::from(path);
    if std::fs::symlink_metadata(&dest).is_ok_and(|m| m.file_type().is_symlink()) {
        dest = match std::fs::canonicalize(&dest) {
            Ok(target) => target,
            Err(_) => {
                let target = std::fs::read_link(&dest)?;
                dest.parent().unwrap_or_else(|| Path::new("")).join(target)
            },
        };
    }
    Ok(dest)
}

/// `File::create` refused an output it couldn't write (e.g. read-only); so must we, rather than
/// rename over it. Opening for write without truncating leaves the contents alone.
fn check_replaceable(dest: &Path) -> CliResult<()> {
    if let Err(e) = std::fs::OpenOptions::new().write(true).open(dest)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        return Err(e.into());
    }
    Ok(())
}

/// A `validate` output - `.valid`, `.invalid` or the error report - built in a sibling temp and
/// renamed into place by `install`, so a run that aborts leaves an earlier output as it was.
/// Its mode follows the rules on `util::DerivedFile`, taken from `source`, the user's input
/// file: these hold the input's rows and values, so a private CSV must not yield readable
/// outputs (#4619). With no source (stdin) a new output gets the umask default.
struct OutputFile {
    sink: OutputSink,
    dest: PathBuf,
}

enum OutputSink {
    Plain(util::DerivedFile),
    Snappy(Box<snap::write::FrameEncoder<util::DerivedFile>>),
}

impl OutputFile {
    /// `check_now`: refuse an output that can't be replaced (see `check_replaceable`) here,
    /// before anything has been written or installed. Only an output that may never be
    /// installed defers it, and must call `check_replaceable` before installing it.
    fn create(source: Option<&Path>, path: &str, tag: &str, check_now: bool) -> CliResult<Self> {
        let dest = output_dest(path)?;
        if check_now {
            check_replaceable(&dest)?;
        }
        let file = match source {
            Some(source) => util::DerivedFile::create(source, &dest, tag)?,
            None => util::DerivedFile::create_unsourced(&dest, tag)?,
        };
        // as Config::writer() does for a `.sz` output path
        let sink = if crate::config::is_snappy_extension(Path::new(path)) {
            OutputSink::Snappy(Box::new(snap::write::FrameEncoder::new(file)))
        } else {
            OutputSink::Plain(file)
        };
        Ok(Self { sink, dest })
    }

    /// A CSV writer for the output, configured as `Config::writer()` would for `path`.
    fn csv_writer(
        source: Option<&Path>,
        path: &str,
        tag: &str,
        flexible: bool,
        check_now: bool,
    ) -> CliResult<csv::Writer<Self>> {
        let file = Self::create(source, path, tag, check_now)?;
        Ok(Config::new(Some(&path.to_string()))
            .flexible(flexible)
            .from_writer(file))
    }

    fn check_replaceable(&self) -> CliResult<()> {
        check_replaceable(&self.dest)
    }

    fn install(self) -> CliResult<()> {
        match self.sink {
            OutputSink::Plain(file) => file.install(),
            OutputSink::Snappy(enc) => enc
                .into_inner()
                .map_err(snap::write::IntoInnerError::into_error)?
                .install(),
        }
    }

    fn install_csv(wtr: csv::Writer<Self>) -> CliResult<()> {
        // into_inner flushes; a dropped writer would swallow a failed flush
        wtr.into_inner()
            .map_err(csv::IntoInnerError::into_error)?
            .install()
    }
}

impl Write for OutputFile {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match &mut self.sink {
            OutputSink::Plain(file) => file.write(buf),
            OutputSink::Snappy(enc) => enc.write(buf),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match &mut self.sink {
            OutputSink::Plain(file) => file.flush(),
            OutputSink::Snappy(enc) => enc.flush(),
        }
    }
}

/// The `.validation-errors.tsv` report, an `OutputFile`. A JSON Schema run streams it as rows
/// fail, so its messages are never all held in memory.
struct ErrorReport {
    wtr: BufWriter<OutputFile>,
}

impl ErrorReport {
    fn create(source: Option<&Path>, output_base: &str) -> CliResult<Self> {
        let file = OutputFile::create(
            source,
            &format!("{output_base}.validation-errors.tsv"),
            "validate-errors",
            true,
        )?;
        let wtr_buffer_size = env::var("QSV_WTR_BUFFER_CAPACITY")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(DEFAULT_WTR_BUFFER_CAPACITY);
        let mut wtr = BufWriter::with_capacity(wtr_buffer_size, file);
        wtr.write_all(b"row_number\tfield\terror\n")?;
        Ok(Self { wtr })
    }

    fn write_row(&mut self, row_number: &str, field_errors: &[FieldError]) -> std::io::Result<()> {
        for fe in field_errors {
            self.wtr.write_all(row_number.as_bytes())?;
            self.wtr.write_all(b"\t")?;
            self.wtr.write_all(fe.field.as_bytes())?;
            self.wtr.write_all(b"\t")?;
            self.wtr.write_all(fe.message.as_bytes())?;
            self.wtr.write_all(b"\n")?;
        }
        Ok(())
    }

    fn install(self) -> CliResult<()> {
        // into_inner flushes; a dropped BufWriter would swallow a failed flush
        self.wtr
            .into_inner()
            .map_err(std::io::IntoInnerError::into_error)?
            .install()
    }
}

/// Writes the `--split-ragged` error report from its preformatted `row\tfield\terror` lines.
fn write_error_report(
    source: Option<&Path>,
    output_base: &str,
    validation_error_messages: Vec<String>,
) -> CliResult<()> {
    let mut report = ErrorReport::create(source, output_base)?;
    for error_msg in validation_error_messages {
        report.wtr.write_all(error_msg.as_bytes())?;
        report.wtr.write_all(b"\n")?;
    }
    report.install()
}

/// One failed check on a row: the column, the SARIF rule it maps to and the message.
struct FieldError {
    field:   String,
    rule:    &'static str,
    message: String,
}

/// A `--sarif` result: a field error with the row number and the line the row starts on.
struct SarifResult {
    row:   String,
    line:  u64,
    error: FieldError,
}

const RAGGED_ROW_RULE: &str = "ragged-row";
const OTHER_RULE: &str = "other";

/// The closed set of `--sarif` rule IDs: the JSON Schema keywords that can fail (`$ref` as
/// `ref`), qsv's custom keywords, ragged rows and a catch-all. The IDs have no `/`, as Codacy
/// turns `/` in a rule ID into `_` when matching it to one of its patterns.
const SARIF_RULES: &[&str] = &[
    "type",
    "enum",
    "const",
    "format",
    "pattern",
    "minimum",
    "maximum",
    "exclusiveMinimum",
    "exclusiveMaximum",
    "multipleOf",
    "minLength",
    "maxLength",
    "required",
    "additionalProperties",
    "propertyNames",
    "minProperties",
    "maxProperties",
    "not",
    "anyOf",
    "oneOf",
    "falseSchema",
    "contentEncoding",
    "contentMediaType",
    "unevaluatedProperties",
    "additionalItems",
    "contains",
    "minItems",
    "maxItems",
    "uniqueItems",
    "unevaluatedItems",
    "ref",
    "dynamicEnum",
    "uniqueCombinedWith",
    RAGGED_ROW_RULE,
    OTHER_RULE,
];

fn sarif_rule_for_keyword(keyword: &str) -> &'static str {
    let keyword = if keyword == "$ref" { "ref" } else { keyword };
    SARIF_RULES
        .iter()
        .find(|id| **id == keyword)
        .copied()
        .unwrap_or(OTHER_RULE)
}

fn sarif_rule_description(rule: &str) -> String {
    match rule {
        RAGGED_ROW_RULE => "Row has a different number of fields than the header".to_string(),
        OTHER_RULE => "Row fails the JSON Schema".to_string(),
        "dynamicEnum" => "Value is not in the dynamicEnum reference list".to_string(),
        "uniqueCombinedWith" => "Combination of column values is not unique".to_string(),
        "ref" => "Value fails a $ref'd JSON Schema".to_string(),
        _ => format!("Value fails the JSON Schema `{rule}` keyword"),
    }
}

/// The 1-based line a row starts on. A record's position is where the reader started reading
/// it, which can be before the row itself: on the `\n` still on the previous line in a CRLF
/// file (the reader ends a record at its `\r`), or on blank or comment lines it skipped. Peek
/// at the input there and step past those to the row's own line.
fn sarif_row_line(
    byte: u64,
    mut line: u64,
    peek: Option<&mut BufReader<File>>,
    comment: Option<u8>,
) -> u64 {
    let Some(peek) = peek else {
        return line;
    };
    if peek.seek(SeekFrom::Start(byte)).is_err() {
        return line;
    }
    while let Some(&first) = peek.fill_buf().ok().and_then(|buf| buf.first()) {
        if first == b'\n' {
            // a CRLF file's leftover `\n`, or a blank line
            peek.consume(1);
            line += 1;
        } else if first == b'\r' {
            // the start of a blank CRLF line; its `\n` is counted next
            peek.consume(1);
        } else if Some(first) == comment {
            // skip the comment line through its `\n`
            loop {
                let Ok(buf) = peek.fill_buf() else {
                    return line;
                };
                if buf.is_empty() {
                    return line;
                }
                if let Some(newline_idx) = memchr::memchr(b'\n', buf) {
                    peek.consume(newline_idx + 1);
                    line += 1;
                    break;
                }
                let buf_len = buf.len();
                peek.consume(buf_len);
            }
        } else {
            break;
        }
    }
    line
}

/// The input as a SARIF artifact URI. Code scanning tools resolve a relative URI against the
/// repository checkout, so a file in a git checkout gets a URI relative to the checkout's root
/// (the nearest directory above it with a `.git` entry), whatever directory qsv runs in.
/// Outside a checkout, it is relative to the current directory. The URI is percent-encoded
/// with `/` separators; a file outside both gets an absolute `file://` URI.
fn sarif_artifact_uri(path: &Path) -> String {
    let fallback = || path.to_string_lossy().replace('\\', "/");
    let Ok(abs_path) = path.canonicalize() else {
        return fallback();
    };
    let base = abs_path
        .ancestors()
        .skip(1)
        .find(|dir| dir.join(".git").exists())
        .map(Path::to_path_buf)
        .or_else(|| env::current_dir().and_then(|d| d.canonicalize()).ok());
    if let Some(base) = base
        && let Ok(rel_path) = abs_path.strip_prefix(&base)
        && let Ok(mut url) = url::Url::parse("file:///")
    {
        if let Ok(mut segments) = url.path_segments_mut() {
            segments.clear().extend(
                rel_path
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned()),
            );
        }
        return url.path()[1..].to_string();
    }
    url::Url::from_file_path(&abs_path).map_or_else(|()| fallback(), |u| u.to_string())
}

/// Write the `--sarif` report: one run, every rule in `SARIF_RULES`, and a result per field
/// error located at the line its row starts on.
fn write_sarif_report(
    sarif_path: &str,
    input_path: &Path,
    results: &[SarifResult],
    truncated_at: Option<usize>,
) -> CliResult<()> {
    let uri = sarif_artifact_uri(input_path);
    let rules: Vec<serde_json::Value> = SARIF_RULES
        .iter()
        .map(|rule| {
            let help_uri = match *rule {
                "dynamicEnum" | "uniqueCombinedWith" | RAGGED_ROW_RULE => {
                    "https://github.com/dathere/qsv/blob/master/docs/help/validate.md"
                },
                _ => "https://json-schema.org/understanding-json-schema/reference",
            };
            json!({
                "id": rule,
                "name": rule,
                "shortDescription": { "text": sarif_rule_description(rule) },
                "helpUri": help_uri,
                "defaultConfiguration": { "level": "error" },
            })
        })
        .collect();
    let results: Vec<serde_json::Value> = results
        .iter()
        .map(|r| {
            let FieldError {
                field,
                rule,
                message,
            } = &r.error;
            let text = if field.is_empty() || field == "<RECORD>" {
                format!("Row {}: {message}", r.row)
            } else {
                format!("Row {}, column \"{field}\": {message}", r.row)
            };
            let mut physical_location = json!({ "artifactLocation": { "uri": uri, "index": 0 } });
            if r.line > 0 {
                physical_location["region"] = json!({ "startLine": r.line });
            }
            json!({
                "ruleId": rule,
                "ruleIndex": SARIF_RULES.iter().position(|id| id == rule),
                "level": "error",
                "message": { "text": text },
                "locations": [{ "physicalLocation": physical_location }],
            })
        })
        .collect();
    let mut invocation = json!({ "executionSuccessful": true });
    if let Some(max_results) = truncated_at {
        invocation["toolExecutionNotifications"] = json!([{
            "level": "warning",
            "message": {
                "text": format!("Only the first {max_results} results were written.")
            },
        }]);
    }
    let sarif_log = json!({
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "version": "2.1.0",
        "runs": [{
            "tool": {
                "driver": {
                    "name": "qsv",
                    "version": env!("CARGO_PKG_VERSION"),
                    "informationUri": "https://github.com/dathere/qsv",
                    "rules": rules,
                },
            },
            "invocations": [invocation],
            "artifacts": [{ "location": { "uri": uri } }],
            "results": results,
        }],
    });
    let mut sarif_writer = BufWriter::new(File::create(sarif_path)?);
    serde_json::to_writer(&mut sarif_writer, &sarif_log)?;
    sarif_writer.write_all(b"\n")?;
    sarif_writer.flush()?;
    Ok(())
}

/// Drops `required` names that are headers. Every row holds every header (an empty cell reads
/// as null), so they can never fail, and checking them costs a lookup per name per row.
fn drop_required_headers(schema: &mut Value, headers: &ByteRecord) {
    if let Some(Value::Array(required)) = schema.get_mut("required") {
        required.retain(|name| {
            !name
                .as_str()
                .is_some_and(|name| headers.iter().any(|header| header == name.as_bytes()))
        });
    }
}

/// get JSON types for each column in CSV file
/// returns a Vector of tuples of column/header name (String) & the JSON types its schema
/// allows (`JSONtypes`)
#[inline]
fn get_json_types(headers: &ByteRecord, schema: &Value) -> CliResult<Vec<(String, JSONtypes)>> {
    // make sure schema has expected structure
    let Some(schema_properties) = schema.get("properties") else {
        return fail_clierror!("JSON Schema missing 'properties' object");
    };

    let mut header_types: Vec<(String, JSONtypes)> = Vec::with_capacity(headers.len());

    // iterate over each CSV field and convert to JSON type
    for header in headers {
        let Ok(key) = simdutf8::basic::from_utf8(header) else {
            let s = String::from_utf8_lossy(header);
            return fail_encoding_clierror!("CSV header is not valid UTF-8: {s}");
        };

        let json_type = schema_properties
            .get(key)
            .map_or_default(|field_def| column_types(schema, field_def));
        header_types.push((key.to_owned(), json_type));
    }
    Ok(header_types)
}

/// The JSON types a property allows: from its `type`, or else the one its local `$ref`
/// (`#/...`) chain points to. Without either, they come from its `enum`, its `const` and its
/// `oneOf`/`anyOf` branches. A remote `$ref`, or none of these, leaves the column read as
/// strings.
fn column_types(schema: &Value, field_def: &Value) -> JSONtypes {
    let mut inferred = InferredTypes::default();
    if !inferred.add(schema, field_def)
        // Codes that mix strings with other types, e.g. ["1", 2]: read as a number, the cell `1`
        // could never match the string "1".
        && inferred.strings.iter().any(|text| {
            matches!(
                csv_json::Kind::resolve(text, inferred.types),
                csv_json::Kind::Number(_) | csv_json::Kind::Boolean(_)
            )
        })
    {
        return JSONtypes::default();
    }
    inferred.types
}

#[derive(Default)]
struct InferredTypes<'s> {
    types:   JSONtypes,
    /// the string values listed by `enum` and `const`
    strings: Vec<&'s str>,
    /// subschemas already folded in, by address, as `$ref`s can form a cycle
    seen:    HashSet<*const Value>,
}

impl<'s> InferredTypes<'s> {
    /// Fold in the types `def` allows. Returns whether a `type` decided them. A `#/...` pointer
    /// is relative to the schema resource it appears in: `resource`, or the nearest subschema
    /// with its own `$id`.
    fn add(&mut self, mut resource: &'s Value, def: &'s Value) -> bool {
        if !self.seen.insert(std::ptr::from_ref(def)) {
            return false;
        }
        if declares_id(def) {
            resource = def;
        }

        let listed = def.get("enum").and_then(Value::as_array);
        let values = listed.into_iter().flatten().chain(def.get("const"));
        self.strings
            .extend(values.clone().filter_map(Value::as_str));

        if let Some(type_def) = def.get("type") {
            self.types.allow_type_def(type_def);
            return true;
        }
        if let Some(target) = def
            .get("$ref")
            .and_then(Value::as_str)
            .and_then(|uri| uri.strip_prefix('#'))
            .and_then(|pointer| resolve_in_resource(resource, pointer))
            && self.add(resource, target)
        {
            return true;
        }

        for value in values {
            match value {
                Value::Bool(_) => self.types.allow("boolean"),
                Value::Number(n) if n.is_f64() => self.types.allow("number"),
                Value::Number(_) => self.types.allow("integer"),
                _ => {},
            }
        }
        for keyword in ["oneOf", "anyOf"] {
            for branch in def
                .get(keyword)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                self.add(resource, branch);
            }
        }
        false
    }
}

/// An `enum`-style message for a value that is in none of the coded values a `oneOf` or `anyOf`
/// lists, with their titles: `9 is not one of 1 (Active), 2 (Offline) or null`. jsonschema only
/// says that no subschema matched. None if a branch is anything but a coded value or null.
fn coded_values_message(e: &ValidationError, message: &str, schema: &Value) -> Option<String> {
    // as many as jsonschema lists for `enum`
    const MAX_LISTED: usize = 3;

    let (ValidationErrorKind::OneOfNotValid { context } | ValidationErrorKind::AnyOf { context }) =
        e.kind()
    else {
        return None;
    };
    // the value as jsonschema quotes it, or the --mask-values placeholder
    let (value, _) = message.rsplit_once(" is not valid under any of the schemas listed in ")?;

    // The schema path is relative to the schema document that holds the keyword, so it only
    // leads to the titles in our own one.
    let in_schema = e.absolute_keyword_location().is_none_or(|location| {
        let root_id = schema.get("$id").and_then(Value::as_str);
        location.as_str().split('#').next() == root_id.map(|id| id.trim_end_matches('#'))
    });
    let branches = in_schema
        .then(|| schema.pointer(e.schema_path().as_str()))
        .flatten();

    let mut listed: Vec<String> = Vec::with_capacity(context.len());
    for (i, branch_errors) in context.iter().enumerate() {
        let codes = branch_errors.iter().find_map(|error| match error.kind() {
            ValidationErrorKind::Constant { expected_value } => {
                Some(std::slice::from_ref(&**expected_value))
            },
            ValidationErrorKind::Enum { options } => options.as_array().map(Vec::as_slice),
            _ => None,
        });
        match codes {
            Some([code]) => {
                let title = branches
                    .and_then(|branches| branches.get(i))
                    .filter(|branch| branch.get("const") == Some(code))
                    .and_then(|branch| branch.get("title"))
                    .and_then(Value::as_str);
                listed.push(
                    title.map_or_else(|| code.to_string(), |title| format!("{code} ({title})")),
                );
            },
            Some(codes) => listed.extend(codes.iter().map(Value::to_string)),
            None if matches!(
                branch_errors.as_slice(),
                [error] if matches!(
                    error.kind(),
                    ValidationErrorKind::Type { kind: TypeKind::Single(JsonType::Null) }
                )
            ) =>
            {
                listed.push("null".to_string());
            },
            None => return None,
        }
    }

    let last = if listed.len() > MAX_LISTED {
        let others = listed.len() - (MAX_LISTED - 1);
        listed.truncate(MAX_LISTED - 1);
        format!("{others} other candidates")
    } else {
        listed.pop()?
    };
    Some(if listed.is_empty() {
        format!("{value} is not one of {last}")
    } else {
        format!("{value} is not one of {} or {last}", listed.join(", "))
    })
}

/// Resolve a JSON Pointer within one schema resource. A pointer that passes through another
/// embedded resource (a subschema with its own `$id`) is not followed, leaving the column read
/// as strings rather than risk the wrong definition.
fn resolve_in_resource<'s>(resource: &'s Value, pointer: &str) -> Option<&'s Value> {
    // every proper prefix of the pointer, e.g. "/$defs" for "/$defs/value"
    for (end, _) in pointer.match_indices('/').skip(1) {
        if declares_id(resource.pointer(&pointer[..end])?) {
            return None;
        }
    }
    resource.pointer(pointer)
}

/// Whether a schema object starts an embedded resource. `$id` must be a string: a `$defs` or
/// `properties` map can hold a schema *named* "$id", whose value is an object.
fn declares_id(schema: &Value) -> bool {
    schema.get("$id").is_some_and(Value::is_string)
}

/// Whether a positional argument is a JSON Schema: a `.json` file, or any http(s) URL (data
/// inputs cannot be URLs, and a schema URL's path may have a query string or no `.json` at all,
/// e.g. `.../schema.json?raw=1`, which used to fall back to RFC 4180 mode without a word).
fn is_schema_arg(path: &Path) -> bool {
    path.extension()
        .and_then(std::ffi::OsStr::to_str)
        .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
        || path.to_str().is_some_and(is_http_url)
}

/// Whether `uri` is an http(s) URL. A bare `starts_with("http")` also matched local files such
/// as `httpd.schema.json`, which were then fetched as URLs.
fn is_http_url(uri: &str) -> bool {
    let scheme_end = uri.find("://").unwrap_or(0);
    let scheme = &uri[..scheme_end];
    scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
}

fn load_json(uri: &str) -> Result<String, String> {
    let json_string = match uri {
        url if is_http_url(url) => {
            let client = match util::create_reqwest_blocking_client(
                None,
                TIMEOUT_SECS.load(Ordering::Relaxed),
                Some(uri.to_string()),
            ) {
                Ok(c) => c,
                Err(e) => return fail_format!("Cannot build reqwest client: {e}."),
            };

            match client.get(url).send() {
                Ok(response) => {
                    let status = response.status();
                    if !status.is_success() {
                        return fail_format!("HTTP error fetching JSON at url {url}: {status}");
                    }
                    match response.text() {
                        Ok(body) => body,
                        Err(e) => {
                            return fail_format!("Cannot read response body from {url}: {e}.");
                        },
                    }
                },
                Err(e) => return fail_format!("Cannot read JSON at url {url}: {e}."),
            }
        },
        path => {
            let mut buffer = String::new();
            match File::open(path) {
                Ok(p) => {
                    if let Err(e) = BufReader::new(p).read_to_string(&mut buffer) {
                        return fail_format!("Cannot read JSON file {path}: {e}.");
                    }
                },
                Err(e) => return fail_format!("Cannot read JSON file {path}: {e}."),
            }
            buffer
        },
    };

    Ok(json_string)
}

/// Reads a CSV into the same in-place row nodes the run loop validates.
#[cfg(test)]
fn with_csv_rows<T>(
    csv: impl AsRef<[u8]>,
    schema: &Value,
    mut f: impl FnMut(csv_json::CsvNode<'_>) -> T,
) -> Vec<T> {
    let mut rdr = csv::Reader::from_reader(csv.as_ref());
    let headers = rdr.byte_headers().unwrap().clone();
    let header_types = get_json_types(&headers, schema).unwrap();
    let columns = csv_json::Columns::new(&header_types);

    let mut results = Vec::new();
    for record in rdr.byte_records() {
        let mut record = record.unwrap();
        record.trim();
        let row = csv_json::Row::new(&columns, &record);
        results.push(f(row.node()));
    }
    results
}

/// Validate JSON instance against compiled JSON Schema
/// If invalid, returns Some(Vec<(String,String)>) holding the error messages
/// this is just for the tests below and is equivalent to the validation logic
/// in the main `validate` function which was inlined for performance reasons
#[cfg(test)]
fn validate_json_instance(
    instance: csv_json::CsvNode<'_>,
    schema_compiled: &Validator<CsvJson>,
) -> Option<Vec<(String, String)>> {
    // Use is_valid() for fast boolean check on valid records (doesn't walk full tree)
    // Only call iter_errors() when invalid to get detailed errors
    if schema_compiled.is_valid(instance) {
        None
    } else {
        Some(
            schema_compiled
                .iter_errors(instance)
                .map(|e| (instance_field(e.instance_path()), e.to_string()))
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests_for_csv_to_json_conversion {

    use jsonschema::types::JsonType;
    use serde_json::json;

    use super::*;

    /// get schema used for unit tests
    fn schema_json() -> Value {
        // from https://json-schema.org/learn/miscellaneous-examples.html
        serde_json::json!({
            "$id": "https://example.com/test.schema.json",
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "title": "test",
            "type": "object",
            "properties": {
                "A": {
                    "type": "string",
                },
                "B": {
                    "type": "number",
                },
                "C": {
                    "type": "integer",
                },
                "D": {
                    "type": "boolean",
                },
                "E": {
                    "type": ["string", "null"],
                },
                "F": {
                    "type": ["number", "null"],
                },
                "G": {
                    "type": ["integer", "null"],
                },
                "H": {
                    "type": ["boolean", "null"],
                },
                "I": {
                    "type": ["string", "null"],
                },
                "J": {
                    "type": ["number", "null"],
                },
                "K": {
                    "type": ["null", "integer"],
                },
                "L": {
                    "type": ["boolean", "null"],
                },
            }
        })
    }

    #[test]
    #[allow(clippy::approx_constant)]
    fn test_row_to_value() {
        let csv = "A,B,C,D,E,F,G,H,I,J,K,L
        hello,3.1415,300000000,true,,,,,hello,3.1415,300000000,true";

        let values = with_csv_rows(csv, &schema_json(), |row| row.to_value().into_owned());

        assert_eq!(
            values,
            vec![json!({
                "A": "hello",
                "B": 3.1415,
                "C": 300_000_000,
                "D": true,
                "E": null,
                "F": null,
                "G": null,
                "H": null,
                "I": "hello",
                "J": 3.1415,
                "K": 300_000_000,
                "L": true,
            })]
        );
    }

    // Where the up-front conversion failed the whole record, `type` now rejects the cell.
    #[test]
    fn test_uncastable_cell_is_a_type_error() {
        let csv = "A,B,C,D,E,F,G,H
        hello,3.1415,3.0e8,yes,,,,";

        let schema = schema_json();
        let compiled = jsonschema::options_for::<CsvJson>().build(&schema).unwrap();
        let results = with_csv_rows(csv, &schema, |row| validate_json_instance(row, &compiled));

        assert_eq!(
            results,
            vec![Some(vec![
                (
                    "C".to_owned(),
                    "\"3.0e8\" is not of type \"integer\"".to_owned()
                ),
                (
                    "D".to_owned(),
                    "\"yes\" is not of type \"boolean\"".to_owned()
                ),
            ])]
        );
    }

    // `json_type` must not name a type the accessors then refuse to hand over.
    #[test]
    fn test_accessors_agree_with_json_type() {
        let csv = "A,B,C,D
        hello,notanumber,notaninteger,yes";

        let schema = serde_json::json!({
            "type": "object",
            "properties": {
                "A": {"type": "string"},
                "B": {"type": "number"},
                "C": {"type": "integer"},
                "D": {"type": "boolean"},
            }
        });

        with_csv_rows(csv, &schema, |row| {
            let object = row.as_object().unwrap();
            for name in ["A", "B", "C", "D"] {
                let node = object
                    .get(&<CsvJson as Json>::prepare_key(name))
                    .unwrap_or_else(|| panic!("column {name}"));
                assert_eq!(node.json_type(), JsonType::String, "json_type of {name}");
                assert!(node.is_string(), "is_string of {name}");
                assert!(node.as_string().is_some(), "as_string of {name}");
                assert!(node.string_length().is_some(), "length of {name}");
                assert!(!node.is_number(), "is_number of {name}");
                assert!(node.as_number().is_none(), "as_number of {name}");
                assert_eq!(node.as_boolean(), None, "as_boolean of {name}");
                assert!(!node.is_null(), "is_null of {name}");
            }
        });
    }

    // `const`/`enum` reach the row object and the property names, not just the cells.
    #[test]
    fn test_equals_value_on_rows_and_names() {
        let csv = "name,age
        Xaviers,60";

        let schema = serde_json::json!({
            "type": "object",
            "properties": {"age": {"type": "integer"}},
            "propertyNames": {"enum": ["name", "age", 1]},
            "const": {"name": "Xaviers", "age": 60},
        });
        let compiled = jsonschema::options_for::<CsvJson>().build(&schema).unwrap();

        let results = with_csv_rows(csv, &schema, |row| validate_json_instance(row, &compiled));
        assert_eq!(results, vec![None]);
    }

    // A `number` column keeps integral literals exact rather than rounding through f64.
    #[test]
    fn test_number_column_keeps_integer_precision() {
        let csv = "n\n9007199254740993";

        let schema = serde_json::json!({
            "type": "object",
            "properties": {"n": {"type": "number", "maximum": 9_007_199_254_740_992_i64}}
        });
        let compiled = jsonschema::options_for::<CsvJson>().build(&schema).unwrap();

        let results = with_csv_rows(csv, &schema, |row| validate_json_instance(row, &compiled));
        assert_eq!(
            results,
            vec![Some(vec![(
                "n".to_owned(),
                "9007199254740993 is greater than the maximum of 9007199254740992".to_owned()
            )])]
        );
    }

    // A repeated header name collapses to one member holding the last field's value.
    #[test]
    fn test_duplicate_header_names_keep_the_last_value() {
        let csv = "id,name,name
        1,first,last";

        let schema = serde_json::json!({
            "type": "object",
            "properties": {"name": {"type": "string"}}
        });

        let values = with_csv_rows(csv, &schema, |row| row.to_value().into_owned());
        assert_eq!(values, vec![json!({"id": "1", "name": "last"})]);
    }

    // A field holding half a multi-byte sequence is decoded lossily, not silently dropped.
    #[test]
    fn test_split_multibyte_fields_decode_lossily() {
        let schema = serde_json::json!({
            "type": "object",
            "properties": {"a": {"type": "string"}, "b": {"type": "string"}}
        });
        // the two fields concatenate to a valid "é", so the whole-row check passes
        let csv: &[u8] = b"a,b\n\xC3,\xA9";

        let values = with_csv_rows(csv, &schema, |row| row.to_value().into_owned());
        assert_eq!(values, vec![json!({"a": "\u{FFFD}", "b": "\u{FFFD}"})]);
    }
}

#[cfg(test)]
mod tests_for_schema_validation {
    use super::*;

    fn schema_json() -> Value {
        // from https://json-schema.org/learn/miscellaneous-examples.html
        serde_json::json!({
            "$id": "https://example.com/person.schema.json",
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "title": "Person",
            "type": "object",
            "properties": {
                "title": {
                    "type": "string",
                    "description": "The person's title.",
                    "minLength": 2
                },
                "name": {
                    "type": "string",
                    "description": "The person's name.",
                    "minLength": 2
                },
                "age": {
                    "description": "Age in years which must be equal to or greater than 18.",
                    "type": "integer",
                    "minimum": 18
                }
            }
        })
    }

    fn compiled_schema() -> Validator<CsvJson> {
        jsonschema::options_for::<CsvJson>()
            .build(&schema_json())
            .expect("Invalid schema")
    }

    #[test]
    fn test_validate_with_no_errors() {
        let csv = "title,name,age
        Professor,Xaviers,60";

        let results = with_csv_rows(csv, &schema_json(), |row| {
            validate_json_instance(row, &compiled_schema())
        });

        assert_eq!(results, vec![None]);
    }

    #[test]
    fn test_validate_with_error() {
        let csv = "title,name,age
        Professor,X,60";

        let results = with_csv_rows(csv, &schema_json(), |row| {
            validate_json_instance(row, &compiled_schema())
        });

        assert_eq!(
            results,
            vec![Some(vec![(
                "name".to_string(),
                "\"X\" is shorter than 2 characters".to_string()
            )])]
        );
    }
}

#[test]
fn test_validate_currency_email_dynamicenum_validator() {
    #[cfg(not(feature = "lite"))]
    let qsv_cache_dir = lookup::set_qsv_cache_dir("~/.qsv-cache").unwrap();
    #[cfg(not(feature = "lite"))]
    QSV_CACHE_DIR.get_or_init(|| qsv_cache_dir);

    fn schema_currency_json() -> Value {
        serde_json::json!({
            "$id": "https://example.com/person.schema.json",
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "title": "Person",
            "type": "object",
            "properties": {
                "title": {
                    "type": "string",
                    "description": "The person's title.",
                    "minLength": 2
                },
                "name": {
                    "type": "string",
                    "description": "The person's name.",
                    "minLength": 2
                },
                "fee": {
                    "description": "The required fee to see the person.",
                    "type": "string",
                    "format": "currency",
                },
                "email": {
                    "description": "The person's email.",
                    "type": "string",
                    "format": "email",
                },
                "agency": {
                    "description": "The person's agency.",
                    "type": "string",
                    "dynamicEnum": "https://raw.githubusercontent.com/dathere/qsv/refs/heads/master/scripts/NYC_agencies.csv",
                }
            }
        })
    }

    let csv = "title,name,fee
    Professor,Xaviers,Ð 100.00";

    let compiled_schema = jsonschema::options_for::<CsvJson>()
        .with_format("currency", currency_format_checker)
        .with_keyword("dynamicEnum", dyn_enum_validator_factory)
        .should_validate_formats(true)
        .build(&schema_currency_json())
        .expect("Invalid schema");

    let results = with_csv_rows(csv, &schema_currency_json(), |row| {
        validate_json_instance(row, &compiled_schema)
    });

    // Dogecoin is not an ISO currency
    assert_eq!(
        results,
        vec![Some(vec![(
            "fee".to_owned(),
            "\"Ð 100.00\" is not a \"currency\"".to_owned()
        )])]
    );

    let csv = "title,name,fee,email
    Professor,Xaviers,Ð 100.00,thisisnotanemail";

    let compiled_schema = jsonschema::options_for::<CsvJson>()
        .with_format("currency", currency_format_checker)
        .with_keyword("dynamicEnum", dyn_enum_validator_factory)
        .should_validate_formats(true)
        .build(&schema_currency_json())
        .expect("Invalid schema");

    let results = with_csv_rows(csv, &schema_currency_json(), |row| {
        validate_json_instance(row, &compiled_schema)
    });

    assert_eq!(
        results,
        vec![Some(vec![
            (
                "fee".to_owned(),
                "\"Ð 100.00\" is not a \"currency\"".to_owned()
            ),
            (
                "email".to_owned(),
                "\"thisisnotanemail\" is not a \"email\"".to_owned()
            )
        ])]
    );

    let csv = r#"title,name,fee,email,agency
    Professor,Xaviers,"USD60.02",x@men.com,DOITT
    He-man,Wolverine,"$100.00",claws@men.com,DPR
    Mr,Deadpool,"¥1,000,000.00",landfill@nomail.net,DSNY
    Mrs,T,"-€ 1.000.000,00",t+sheher@t.com,MODA
    Madam,X,"(EUR 1.999.000,12)",x123@aol.com,DOB
    SilicoGod,Vision,"1.000.000,00",singularity+is@here.ai,DOITT
    Dr,Strange,"€ 1.000.000,00",stranger.danger@xmen.com,NYFD
    Dr,Octopus,"WAX 100.000,00",octopussy@bond.net,DFTA
    Mr,Robot,"B 1,000,000",71076.964-compuserve,ABCD"#;

    let compiled_schema = jsonschema::options_for::<CsvJson>()
        .with_format("currency", currency_format_checker)
        .with_keyword("dynamicEnum", dyn_enum_validator_factory)
        .should_validate_formats(true)
        .build(&schema_currency_json())
        .expect("Invalid schema");

    let results = with_csv_rows(csv, &schema_currency_json(), |row| {
        validate_json_instance(row, &compiled_schema)
    });

    for (i, result) in results.into_iter().enumerate() {
        match i {
            0 => assert_eq!(result, None),
            1 => assert_eq!(result, None),
            2 => assert_eq!(result, None),
            3 => assert_eq!(
                result,
                Some(vec![
                    (
                        "name".to_owned(),
                        "\"T\" is shorter than 2 characters".to_owned()
                    ),
                    (
                        "agency".to_owned(),
                        "\"MODA\" is not a valid dynamicEnum value".to_owned()
                    )
                ])
            ),
            4 => assert_eq!(
                result,
                Some(vec![(
                    "name".to_owned(),
                    "\"X\" is shorter than 2 characters".to_owned()
                )])
            ),
            5 => assert_eq!(result, None),
            6 => assert_eq!(
                result,
                Some(vec![(
                    "agency".to_owned(),
                    "\"NYFD\" is not a valid dynamicEnum value".to_owned()
                )])
            ),
            7 => assert_eq!(
                result,
                Some(vec![(
                    "fee".to_owned(),
                    "\"WAX 100.000,00\" is not a \"currency\"".to_owned()
                )])
            ),
            8 => assert_eq!(
                result,
                Some(vec![
                    (
                        "fee".to_owned(),
                        "\"B 1,000,000\" is not a \"currency\"".to_owned()
                    ),
                    (
                        "email".to_owned(),
                        "\"71076.964-compuserve\" is not a \"email\"".to_owned()
                    ),
                    (
                        "agency".to_owned(),
                        "\"ABCD\" is not a valid dynamicEnum value".to_owned()
                    )
                ])
            ),
            _ => unreachable!(),
        }
    }
}

#[test]
// makes a live network call; ignored by default so CI/offline runs are deterministic.
// run explicitly with `cargo test test_load_json_via_url -- --ignored`.
#[ignore]
fn test_load_json_via_url() {
    #[cfg(not(feature = "lite"))]
    let qsv_cache_dir = lookup::set_qsv_cache_dir("~/.qsv-cache").unwrap();
    #[cfg(not(feature = "lite"))]
    QSV_CACHE_DIR.get_or_init(|| qsv_cache_dir);

    let json_string_result = load_json("https://geojson.org/schema/FeatureCollection.json");
    assert!(&json_string_result.is_ok());

    let json_result: Result<Value, serde_json::Error> =
        serde_json::from_str(&json_string_result.unwrap());
    assert!(&json_result.is_ok());
}

#[test]
fn test_dyn_enum_validator() {
    #[cfg(not(feature = "lite"))]
    let qsv_cache_dir = lookup::set_qsv_cache_dir("~/.qsv-cache").unwrap();
    #[cfg(not(feature = "lite"))]
    QSV_CACHE_DIR.get_or_init(|| qsv_cache_dir);

    let schema = json!({"dynamicEnum": "https://raw.githubusercontent.com/dathere/qsv/refs/heads/master/resources/test/fruits.csv", "type": "string"});
    let validator = jsonschema::options()
        .with_keyword("dynamicEnum", dyn_enum_validator_factory)
        .build(&schema)
        .unwrap();

    assert!(validator.is_valid(&json!("banana")));
    assert!(validator.is_valid(&json!("strawberry")));
    assert!(validator.is_valid(&json!("apple")));
    assert!(!validator.is_valid(&json!("Apple")));
    assert!(!validator.is_valid(&json!("starapple")));
    assert!(!validator.is_valid(&json!("bananana")));
    assert!(!validator.is_valid(&json!("")));
    assert!(!validator.is_valid(&json!(5)));
    match validator.validate(&json!("lanzones")) {
        Err(e) => {
            assert_eq!(
                format!("{e:?}"),
                "ValidationError { repr: ValidationErrorRepr { instance: String(\"lanzones\"), \
                 kind: Custom { keyword: \"dynamicEnum\", message: \"\\\"lanzones\\\" is not a \
                 valid dynamicEnum value\" }, instance_path: Location(\"\"), schema_path: \
                 Location(\"/dynamicEnum\"), absolute_keyword_location: None, .. } }"
            );
        },
        _ => {
            unreachable!("Expected an error, but validation succeeded.");
        },
    }
}
