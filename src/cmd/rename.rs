pub(crate) static USAGE: &str = r#"
Rename the columns of a CSV efficiently. It has two modes of operation:

Positional mode (default):
The new column names are given as a comma-separated list of names.
The number of column names given MUST match the number of columns in the
CSV unless "_all_generic" is used.

Pairwise mode:
The new column names are given as a comma-separated list of pairs of old and new
column names. The format is "old1,new1,old2,new2,...".

Examples:
  Change the column names of a CSV with three columns:
  $ qsv rename id,name,title

  Rename only specific columns using pairs:
  $ qsv rename --pairwise oldname,newname,oldcol,newcol

  Replace the column names with generic ones (_col_N):
  $ qsv rename _all_generic

  Add generic column names to a CSV with no headers:
  $ qsv rename _all_generic --no-headers

  Use column names that contains commas and conflict with the separator:
  $ qsv rename '"Date - Opening","Date - Actual Closing"'

For more examples, see https://github.com/dathere/qsv/blob/master/tests/test_rename.rs.
See also https://github.com/dathere/qsv/wiki/Transform-and-Reshape#rename

Usage:
    qsv rename [options] [--] <headers> [<input>]
    qsv rename --help

rename arguments:
    <headers>              The new headers to use for the CSV.
                           Separate multiple headers with a comma.
                           If "_all_generic" is given, the headers will be renamed
                           to generic column names, where the column name uses
                           the format "_col_N" where N is the 1-based column index.
                           Alternatively, specify pairs of old,new column names
                           to rename only specific columns.

rename options:
    --pairwise             Invoke pairwise renaming. Old names that are not in the
                           CSV are skipped with a warning. It is an error if none
                           of the old names are in the CSV.
                           Cannot be used with the --no-headers option.

Common options:
    -h, --help             Display this message
    -o, --output <file>    Write output to <file> instead of stdout.
    -n, --no-headers       When set, the header will be inserted on top.
    -d, --delimiter <arg>  The field delimiter for reading CSV data.
                           Must be a single character. (default: ,)
"#;

use foldhash::{HashMap, HashMapExt};
use serde::Deserialize;

use crate::{
    CliResult,
    config::{Config, Delimiter},
    util,
};

#[derive(Deserialize)]
struct Args {
    arg_input:       Option<String>,
    arg_headers:     String,
    flag_output:     Option<String>,
    flag_no_headers: bool,
    flag_delimiter:  Option<Delimiter>,
    flag_pairwise:   bool,
}

pub fn run(argv: &[&str]) -> CliResult<()> {
    let args: Args = util::get_args(USAGE, argv)?;

    let rconfig = Config::new(args.arg_input.as_ref())
        .delimiter(args.flag_delimiter)
        .no_headers_flag(args.flag_no_headers);

    // use the resolved setting, as QSV_NO_HEADERS and QSV_TOGGLE_HEADERS can override the flag
    let no_headers = rconfig.no_headers;
    if args.flag_pairwise && no_headers {
        return fail_incorrectusage_clierror!(
            "--pairwise needs a header row, but headers are turned off (by --no-headers, \
             QSV_NO_HEADERS or QSV_TOGGLE_HEADERS)."
        );
    }

    let mut rdr = rconfig.reader()?;
    // opening the output truncates it, so only do so once the new headers are validated
    let open_output = || Config::new(args.flag_output.as_ref()).writer();
    let mut wtr;

    if no_headers {
        // Input has no header row, so read the first record to determine column count
        let mut record = csv::ByteRecord::new();
        if !rdr.read_byte_record(&mut record)? {
            // No data, so the output is empty
            return Ok(open_output()?.flush()?);
        }
        // Determine new headers
        let num_cols = record.len();
        let new_headers = if args.arg_headers.to_lowercase() == "_all_generic" {
            rename_headers_all_generic(num_cols)
        } else {
            args.arg_headers
        };
        let mut new_rdr = csv::Reader::from_reader(new_headers.as_bytes());
        let new_headers = new_rdr.byte_headers()?.clone();
        if new_headers.len() != num_cols {
            return fail_incorrectusage_clierror!(
                "The length of the CSV columns ({}) is different from the provided header ({}).",
                num_cols,
                new_headers.len()
            );
        }
        wtr = open_output()?;
        wtr.write_record(&new_headers)?;
        wtr.write_record(&record)?;
        while rdr.read_byte_record(&mut record)? {
            wtr.write_record(&record)?;
        }
    } else {
        // Input has a header row, so use the original logic
        let headers = rdr.byte_headers()?;
        let new_headers = if args.arg_headers.to_lowercase() == "_all_generic" {
            let s = rename_headers_all_generic(headers.len());
            let mut new_rdr = csv::Reader::from_reader(s.as_bytes());
            new_rdr.byte_headers()?.clone()
        } else if args.flag_pairwise {
            parse_rename_pairs(&args.arg_headers, headers)?
        } else {
            let mut new_rdr = csv::Reader::from_reader(args.arg_headers.as_bytes());
            let new_headers = new_rdr.byte_headers()?.clone();
            if new_headers.len() != headers.len() {
                return fail_incorrectusage_clierror!(
                    "The length of the CSV headers ({}) is different from the provided one ({}).",
                    headers.len(),
                    new_headers.len()
                );
            }
            new_headers
        };
        wtr = open_output()?;
        wtr.write_record(&new_headers)?;
        let mut record = csv::ByteRecord::new();
        while rdr.read_byte_record(&mut record)? {
            wtr.write_record(&record)?;
        }
    }
    Ok(wtr.flush()?)
}

fn parse_rename_pairs(
    pairs_str: &str,
    original_headers: &csv::ByteRecord,
) -> CliResult<csv::ByteRecord> {
    // parse the pairs as CSV, so quoted column names can contain commas
    let mut pairs_rdr = csv::Reader::from_reader(pairs_str.as_bytes());
    let pairs = pairs_rdr.byte_headers()?.clone();
    // only the first CSV record is used, so don't silently drop the rest
    if pairs_rdr.byte_records().next().is_some() {
        return fail_incorrectusage_clierror!(
            "The --pairwise names must be on a single line. Separate them with commas."
        );
    }
    if !pairs.len().is_multiple_of(2) {
        return fail_incorrectusage_clierror!(
            "Invalid number of arguments for pair-based renaming. Expected even number of values, \
             got {}.",
            pairs.len()
        );
    }

    // Create a mapping from old names to new names
    let mut rename_map: HashMap<&[u8], &[u8]> = HashMap::new();
    let mut pairs_iter = pairs.iter();
    while let (Some(old_name), Some(new_name)) = (pairs_iter.next(), pairs_iter.next()) {
        rename_map.insert(old_name, new_name);
    }

    if !original_headers.iter().any(|h| rename_map.contains_key(h)) {
        return fail_incorrectusage_clierror!(
            "None of the old column names given with --pairwise were found in the CSV headers."
        );
    }

    let not_found: Vec<String> = pairs
        .iter()
        .step_by(2)
        .filter(|old_name| !original_headers.iter().any(|h| h == *old_name))
        .map(|old_name| format!("\"{}\"", String::from_utf8_lossy(old_name)))
        .collect();
    if !not_found.is_empty() {
        wwarn!(
            "Warning: --pairwise columns not found, skipped: {}",
            not_found.join(", ")
        );
    }

    // Create new headers by applying the rename map
    Ok(original_headers
        .iter()
        .map(|header| rename_map.get(header).copied().unwrap_or(header))
        .collect())
}

pub fn rename_headers_all_generic(num_of_cols: usize) -> String {
    use std::fmt::Write;

    // we pre-allocate a string with a capacity of 7 characters per column name
    // this is a rough estimate, and should be more than enough
    let mut result = String::with_capacity(num_of_cols * 7);
    for i in 1..=num_of_cols {
        if i > 1 {
            result.push(',');
        }
        // safety: safe to unwrap as we're just using it to append to result string
        write!(result, "_col_{i}").unwrap();
    }
    result
}
