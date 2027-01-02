pub(crate) static USAGE: &str = r#"
Exports a specified Excel/ODS sheet to a CSV file.
The first non-empty row of a sheet is assumed to be the header row.

Examples:

# Export the first sheet of an Excel file to a CSV file:
qsv excel input.xlsx --output output.csv

# Export the first sheet of an ODS file to a CSV file:
qsv excel input.ods -o output.csv

# Export the first sheet of an Excel file to a CSV file with a custom delimiter:
qsv excel input.xlsx -d ";" > output.csv

# Export a sheet by name (case-insensitive):
qsv excel --sheet "Sheet 3" input.xlsx

# Export a sheet by index:
# this exports the 3rd sheet (0-based index)
qsv excel -s 2 input.xlsx

# Export the last sheet (negative index):
qsv excel -s -1 input.xlsx

# Export the second to last sheet:
qsv excel -s -2 input.xls

# Export a table named "Table1" in an XLSX file. Note that --sheet is not required
# as the table definition includes the sheet.
qsv excel --table "Table1" input.xlsx

# Export the first sheet, copying each merged region's value into all of its cells
qsv excel --fill-merged input.xlsx

# Export a range of cells in the first sheet:
qsv excel --range C3:T25 input.xlsx

# Export a named range in the workbook. Note that --sheet is not required
# as named ranges include the sheet.
qsv excel --range MyRange input.xlsx

# Export a range of cells in the second sheet:
qsv excel --range C3:T25 -s 1 input.xlsx

# Export a range of cells in a sheet by name.
# Note the range name must be enclosed in single quotes in certain shells
# as it may contain special characters like ! and $:
qsv excel --range 'Sheet2!C3:T25' input.xlsx

# Export the cell C3 in the first sheet:
qsv excel --cell C3 input.xlsx

# Export a single cell from a specific sheet:
qsv excel --cell 'Sheet2!C3' input.xlsx

# Export metadata for all sheets in CSV format:
qsv excel --metadata csv input.xlsx

# Export metadata in short CSV mode which is much faster
# but doesn't contain as much metadata
qsv excel --metadata short input.xlsx

# Export metadata for all sheets in JSON format:
qsv excel --metadata json input.xlsx

# Export metadata to pretty-printed JSON - first letter is capital J
qsv excel --metadata JSON input.xlsx

# Export metadata in short, minified JSON mode - first letter is capital S
qsv excel --metadata Short input.xlsx

For more examples, see https://github.com/dathere/qsv/blob/master/tests/test_excel.rs.
See also https://github.com/dathere/qsv/wiki/Conversion-and-IO#excel

Usage:
    qsv excel [options] [<input>]
    qsv excel --help

Excel argument:
    <input>                   The spreadsheet file to read. Use "-" to read from stdin.
                              Supported formats: xls, xlsx, xlsm, xlsb, ods.

Excel options:
    -s, --sheet <name/index>   Name (case-insensitive) or zero-based index of sheet to export.
                               Negative indices start from the end (-1 = last sheet).
                               If the sheet cannot be found, qsv will read the first sheet.
                               [default: 0]
    --header-row <row>         The header row. Set if other than the first non-empty row of the sheet.
    --metadata <c|s|j|J|S>     Outputs workbook metadata in CSV or JSON format:
                                 index, sheet_name, type, visible, headers, column_count, row_count,
                                 safe_headers, safe_headers_count, unsafe_headers, unsafe_headers_count
                                 and duplicate_headers_count, names, name_count, tables, table_count.
                               headers is a list of the first row which is presumed to be the header row.
                               type is the sheet type (WorkSheet, DialogSheet, MacroSheet, ChartSheet, Vba).
                               visible is the sheet visibility (Visible, Hidden, VeryHidden).
                               row_count includes all rows, including the first row.
                               safe_headers is a list of headers with "safe"(PostgreSQL-ready) names.
                               unsafe_headers is a list of headers with "unsafe" names.
                               duplicate_headers_count is a count of duplicate header names.
                               names is a list of defined names in the workbook, with the associated formula.
                               name_count is the number of defined names in the workbook.
                               tables is a list of tables in the workbook, along with the sheet where
                                the table is found, the columns and the column_count.  (XLSX only)
                               table_count is the number of tables in the workbook.  (XLSX only)

                               In CSV(c) mode, the output is in CSV format.
                               In short(s) CSV mode, the output is in CSV format with only the
                                index, sheet_name, type and visible fields.

                               In JSON(j) mode, the output is minified JSON.
                               In Pretty JSON(J) mode, the output is pretty-printed JSON.
                               In Short(S) JSON mode, the output is minified JSON with only the
                                 index, sheet_name, type and visible fields.
                               For all JSON modes, the filename, the full file path, the workbook format
                                and the number of sheets are also included.
                               For XLS/XLSX/XLSM/XLSB workbooks, has_1904_epoch is also included,
                                indicating whether the workbook uses the 1904 date system
                                (true) or the 1900 date system (false). Omitted for ODS.
                               If metadata retrieval performance is a concern, use the short modes
                               as they return instantaneously as they don't need to process the sheet data.

                               If this option is used, all other Excel options are ignored.
                               [default: none]

    --table <table>            An Excel table (case-insensitive) to extract to a CSV.
                               Only valid for XLSX files. The --sheet option is ignored as a table could
                               be in any sheet. Overrides --range option.
    --range <range>            An Excel format range - like RangeName, C:T, C3:T25 or 'Sheet1!C3:T25' to
                               extract to the CSV. If the specified range contains the required sheet,
                               the --sheet option is ignored.
                               If the range is not found, qsv will exit with an error.
    --cell <cell>              A single cell reference - like C3 or 'Sheet1!C3' to extract.
                               This is a convenience option equivalent to --range C3:C3.
                               If both --cell and --range are specified, --cell takes precedence.

    --error-format <format>    The format to use when formatting error cells.
                               There are 3 formats:
                                 * "code": return the error code.
                                    (#DIV/0!; #N/A; #NAME?; #NULL!; #NUM!; #REF!; #VALUE!; #DATA!)
                                    ODS files may also have their own error text (e.g. Err:502).
                                 * "formula": return the formula, prefixed with '#'.
                                    (e.g. #=A1/B1 where B1 is 0; #=100/0)
                                 * "both": return both error code and the formula.
                                    (e.g. #DIV/0!: =A1/B1)
                               [default: code]
    --flexible                 Continue even if the number of columns is different from row to row.
    --trim                     Trim all fields so that leading & trailing whitespaces are removed.
                               Also removes embedded linebreaks.
    --fill-merged              Copy the value of each merged region's top-left cell into the
                               region's other cells, which are otherwise exported empty.
                               Only the part of a region inside the exported sheet, range or
                               table is filled, and a region whose top-left cell is outside
                               it stays empty. Supported for xls, xlsx, xlsm and xlsb files.
                               A header cell merged across columns repeats its name in each
                               of them; pipe the output to "qsv safenames" for unique names.
    --date-format <format>     Optional date format to use when formatting dates.
                               See https://docs.rs/chrono/latest/chrono/format/strftime/index.html
                               for the full list of supported format specifiers.
                               Note that if a date format is invalid, qsv will fall back and
                               return the date as if no date-format was specified.
     --keep-zero-time          Keep the time part of a date-time field if it is 00:00:00.
                               By default, qsv will remove the time part if it is 00:00:00.
     -j, --jobs <arg>          The number of jobs to run in parallel.
                               When not set, the number of jobs is set to the number of CPUs detected.

Common options:
    -h, --help                 Display this message
    -o, --output <file>        Write output to <file> instead of stdout.
    -d, --delimiter <arg>      The delimiter to use when writing CSV data.
                               Must be a single character. (default: ,)
    -q, --quiet                Do not display export summary message.
"#;

use std::{fmt::Write, io::Read, path::PathBuf};

use calamine::{
    CellType, Data, Dimensions, Error, HeaderRow, Range, Reader, SheetType, Sheets, open_workbook,
    open_workbook_auto,
};
use file_format::FileFormat;
use indicatif::HumanCount;
use log::info;
use rayon::prelude::{IndexedParallelIterator, ParallelIterator, ParallelSlice};
use serde::{Deserialize, Serialize};

use crate::{
    CliError, CliResult,
    config::{Config, Delimiter},
    util,
};

#[derive(Deserialize)]
struct Args {
    arg_input:           String,
    flag_sheet:          String,
    flag_header_row:     Option<u32>,
    flag_metadata:       String,
    flag_error_format:   String,
    flag_table:          Option<String>,
    flag_range:          Option<String>,
    flag_cell:           Option<String>,
    flag_flexible:       bool,
    flag_trim:           bool,
    flag_fill_merged:    bool,
    flag_output:         Option<String>,
    flag_delimiter:      Option<Delimiter>,
    flag_quiet:          bool,
    flag_date_format:    Option<String>,
    flag_keep_zero_time: bool,
    flag_jobs:           Option<usize>,
}

#[derive(PartialEq)]
enum MetadataMode {
    Csv,
    ShortCsv,
    Json,
    PrettyJSON,
    ShortJSON,
    None,
}

#[derive(PartialEq)]
enum ErrorFormat {
    Code,
    Formula,
    Both,
}

#[derive(PartialEq)]
enum ExportMode {
    Table,
    Range,
    Sheet,
    NothingToExport,
}

#[derive(Serialize, Deserialize)]
struct SheetMetadata {
    index:                   usize,
    name:                    String,
    typ:                     String,
    visible:                 String,
    headers:                 Vec<String>,
    column_count:            usize,
    row_count:               usize,
    safe_headers:            Vec<String>,
    safe_headers_count:      usize,
    unsafe_headers:          Vec<String>,
    unsafe_headers_count:    usize,
    duplicate_headers_count: usize,
}

#[derive(Serialize, Deserialize)]
struct ShortSheetMetadata {
    index:   usize,
    name:    String,
    typ:     String,
    visible: String,
}

impl From<calamine::Error> for CliError {
    fn from(e: calamine::Error) -> Self {
        CliError::Other(format!("{e}"))
    }
}

#[derive(Serialize, Deserialize)]
struct NamesMetadata {
    name:    String,
    formula: String,
}

#[derive(Serialize, Deserialize)]
struct TableMetadata {
    name:         String,
    sheet:        String,
    columns:      Vec<String>,
    column_count: usize,
}

#[derive(Serialize, Deserialize)]
struct MetadataStruct {
    filename:           String,
    canonical_filename: String,
    format:             String,
    sheet_count:        usize,
    // Some(true) = 1904 date system, Some(false) = 1900 date system,
    // None = format doesn't expose an epoch flag (ODS).
    #[serde(skip_serializing_if = "Option::is_none")]
    has_1904_epoch:     Option<bool>,
    sheet:              Vec<SheetMetadata>,
    names:              Vec<NamesMetadata>,
    name_count:         usize,
    tables:             Vec<TableMetadata>,
    table_count:        usize,
}

#[derive(Serialize, Deserialize)]
struct ShortMetadataStruct {
    filename:           String,
    canonical_filename: String,
    format:             String,
    sheet_count:        usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    has_1904_epoch:     Option<bool>,
    sheet:              Vec<ShortSheetMetadata>,
}

#[derive(Debug)]
struct RequestedRange {
    // matches args for https://docs.rs/calamine/latest/calamine/struct.Range.html#method.rows
    start: (u32, u32), // upper left, 0 based, row, column
    end:   (u32, u32), // lower right.
}

impl RequestedRange {
    /// takes a string like C3 or $C$3 and returns a 0 indexed column number, 2
    /// returns 0 on missing.
    fn parse_col(col: &str) -> Option<u32> {
        let mut col: String = col.replace('$', "");
        col.make_ascii_lowercase();
        col.chars()
            .filter(|c| !c.is_ascii_digit())
            .map(|i| u32::from(i) - (u32::from('a') - 1))
            .reduce(|sum, i| 26 * sum + i)
            .map(|r| r - 1)
    }

    /// takes a string like R32 or $R$32 and returns 0 indexed row number, 31.
    /// returns 0 on missing
    fn parse_row(row: &str) -> Option<u32> {
        let mut row = row.replace('$', "");
        row.make_ascii_lowercase();
        row.chars()
            .filter(char::is_ascii_digit)
            .collect::<String>()
            .parse::<u32>()
            .ok()
            .map(|r| r - 1)
    }

    /// An end that `range` leaves open goes as far as the used area of `sheet_range`, which
    /// doesn't have to begin in the first row and column.
    fn from_string(range: &str, sheet_range: &Range<Data>) -> CliResult<RequestedRange> {
        let Some((start, end)) = range.split_once(':') else {
            return fail_clierror!("Unable to parse range string");
        };

        let start_row = Self::parse_row(start);
        let end_row = Self::parse_row(end);
        let start_col = Self::parse_col(start);
        let end_col = Self::parse_col(end);

        let first = sheet_range.start().unwrap_or_default();
        let last = sheet_range.end().unwrap_or_default();

        Ok(RequestedRange {
            start: (start_row.unwrap_or(first.0), start_col.unwrap_or(first.1)),
            end:   (end_row.unwrap_or(last.0), end_col.unwrap_or(last.1)),
        })
    }
}

/// If `value` is a finite, integer-valued f64 that fits exactly in i64, return it as i64.
/// Otherwise (non-finite, non-integer, or out-of-range), return None.
///
/// Note: `i64::MAX as f64` rounds *up* past `i64::MAX` (the next f64 below 2^63 is
/// `2^63 - 2^11 = 9_223_372_036_854_774_784`), so the upper bound must be a strict `<`
/// to exclude 2^63 — a saturating `as i64` cast would silently emit `i64::MAX` for that
/// value. `i64::MIN` is exactly representable as f64, so `>=` is correct on the lower end.
#[inline]
fn float_to_i64_safe(value: f64) -> Option<i64> {
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    if value.is_finite()
        && value >= (i64::MIN as f64)
        && value < (i64::MAX as f64)
        && value.fract() == 0.0
    {
        Some(value as i64)
    } else {
        None
    }
}

/// Copies each merged region's top-left value into the region's other cells, clipped to
/// `bounds` (the exported cells' first and last positions). A region whose top-left cell has
/// no value fills nothing. Used for the cell values and, with `--error-format formula|both`,
/// their formulas, whose range only spans the formula cells and so grows to `bounds` here.
fn fill_merged_cells<T: CellType>(
    range: &mut Range<T>,
    regions: &[Dimensions],
    bounds: ((u32, u32), (u32, u32)),
) -> CliResult<()> {
    // also reached without --fill-merged (formula mode), so skip the bookkeeping
    if regions.is_empty() {
        return Ok(());
    }
    let (start, end) = bounds;
    let cols = (end.1 - start.1) as usize + 1;
    let rows = (end.0 - start.0) as usize + 1;
    // the regions of a valid workbook don't overlap; mark the cells each one covers (one byte per
    // cell) so an overlap is an error, rather than an order-dependent result where a region
    // copies a value that another region filled in, or unbounded work on a crafted workbook
    let mut covered = vec![false; rows.saturating_mul(cols)];
    let empty = T::default();
    for region in regions {
        let (first_row, first_col) = (region.start.0.max(start.0), region.start.1.max(start.1));
        let (last_row, last_col) = (region.end.0.min(end.0), region.end.1.min(end.1));
        if first_row > last_row || first_col > last_col {
            continue; // no part of the region is in the range
        }
        let in_bounds = region.start.0 >= start.0 && region.start.1 >= start.1;
        let value = range
            .get_value(region.start)
            .filter(|value| in_bounds && **value != empty)
            .cloned();
        for row in first_row..=last_row {
            for col in first_col..=last_col {
                let idx = (row - start.0) as usize * cols + (col - start.1) as usize;
                if std::mem::replace(&mut covered[idx], true) {
                    return fail_clierror!(
                        "--fill-merged: the merged regions overlap, so the workbook is malformed."
                    );
                }
                if let Some(value) = &value
                    && (row, col) != region.start
                {
                    range.set_value((row, col), value.clone());
                }
            }
        }
    }
    Ok(())
}

/// Parses and validates the requested range for a specific sheet in an Excel workbook.
///
/// # Arguments
///
/// * `requested_range` - A string in the format "SheetName!Range" (e.g., "Sheet1!A1:B10").
/// * `sheet` - A mutable reference to a String that will be updated with the sheet name.
/// * `sheet_names` - A slice of available sheet names in the workbook.
/// * `sheet_range` - A mutable reference to a Range<Data> that will be updated with the worksheet
///   range.
/// * `sheets` - A mutable reference to the Sheets struct containing the workbook data.
///
/// # Returns
///
/// * `Ok(String)` - The range part of the `requested_range` if successful.
/// * `Err(CliError)` - If there's an error in parsing or finding the requested sheet/range.
///
/// # Errors
///
/// This function will return an error if:
/// * The `requested_range` format is invalid (doesn't contain a '!' separator).
/// * The specified sheet name is not found in the workbook.
/// * The worksheet range cannot be retrieved for the specified sheet.
fn get_requested_range(
    requested_range: &str,
    sheet: &mut String,
    sheet_names: &[String],
    sheet_range: &mut Range<Data>,
    sheets: &mut Sheets<std::io::BufReader<std::fs::File>>,
) -> Result<String, CliError> {
    let split_range: Vec<&str> = requested_range.split('!').collect();

    // Ensure that both sheet name and range are provided
    if split_range.len() != 2 {
        return fail_clierror!("Invalid range format. Expected format: 'SheetName!Range'.");
    }

    let sheet_name_lower = split_range[0].to_lowercase();
    let range_string = split_range[1].to_string();

    // Find the sheet index (case-insensitive lookup)
    let Some(sheet_index) = sheet_names
        .iter()
        .position(|s| s.to_lowercase() == sheet_name_lower)
    else {
        return fail_clierror!(
            "Sheet \"{}\" not found in available sheets: {sheet_names:?}.",
            split_range[0]
        );
    };

    // preserve the canonical (case-sensitive) sheet name from the workbook -
    // calamine APIs like worksheet_formula are case-sensitive, and the success
    // message should show the workbook's actual sheet name
    sheet.clone_from(&sheet_names[sheet_index]);

    // Get the worksheet range
    *sheet_range = if let Some(result) = sheets.worksheet_range_at(sheet_index) {
        result?
    } else {
        return fail_clierror!(
            "Cannot get sheet: \"{sheet}\". Available sheets are: {sheet_names:?}"
        );
    };

    Ok(range_string)
}

pub fn run(argv: &[&str]) -> CliResult<()> {
    let mut args: Args = util::get_args(USAGE, argv)?;

    // Convert --cell to --range format if --cell is specified
    if let Some(ref cell_ref) = args.flag_cell {
        // If both --cell and --range are specified, --cell takes precedence
        let range_str = if cell_ref.contains('!') {
            // Sheet-qualified cell reference: Sheet2!C3 -> Sheet2!C3:C3
            format!(
                "{cell_ref}:{}",
                cell_ref.split('!').next_back().unwrap_or(cell_ref)
            )
        } else {
            // Simple cell reference: C3 -> C3:C3
            format!("{cell_ref}:{cell_ref}")
        };
        args.flag_range = Some(range_str);
    }

    // accept spreadsheets from stdin
    let tmpdir = tempfile::tempdir()?;
    let path_string = if args.arg_input == "-" {
        let mut buffer = Vec::new();
        std::io::stdin().read_to_end(&mut buffer)?;
        let fmt = FileFormat::from_bytes(&buffer);
        let spreadsheet_kind = match fmt {
            FileFormat::OfficeOpenXmlSpreadsheet => "xlsx",
            FileFormat::MicrosoftExcelSpreadsheet => "xls",
            FileFormat::OpendocumentSpreadsheet => "ods",
            _ => {
                return fail_clierror!("Unsupported file format detected on stdin: {fmt:?}.");
            },
        };

        let tmpfile = tmpdir.path().join(format!("stdin.{spreadsheet_kind}"));
        std::fs::write(&tmpfile, &buffer)?;
        tmpfile.to_string_lossy().to_string()
    } else {
        args.arg_input
    };
    let path = &path_string;

    let sce = PathBuf::from(path);
    let filename = sce
        .file_name()
        .and_then(std::ffi::OsStr::to_str)
        .unwrap_or_default()
        .to_string();
    let canonical_filename = sce.canonicalize()?.display().to_string();
    let format = sce
        .extension()
        .and_then(std::ffi::OsStr::to_str)
        .unwrap_or_default()
        .to_ascii_lowercase();

    let mut ods_flag = false;
    let mut sheets = match (format).as_str() {
        "xls" | "xla" => Sheets::Xls(open_workbook(path).map_err(Error::Xls)?),
        "xlsx" | "xlsm" => Sheets::Xlsx(open_workbook(path).map_err(Error::Xlsx)?),
        "xlsb" => Sheets::Xlsb(open_workbook(path).map_err(Error::Xlsb)?),
        "ods" => {
            ods_flag = true;
            Sheets::Ods(open_workbook(path).map_err(Error::Ods)?)
        },
        _ => {
            return fail_incorrectusage_clierror!(
                "\"{format}\" not supported. The excel command only supports the following file \
                 formats - xls, xlsx, xlsm, xlsb and ods."
            );
        },
    };

    let sheet_names = sheets.sheet_names();
    if sheet_names.is_empty() {
        return fail!("No sheets found.");
    }
    let sheet_count = sheet_names.len();

    // the output is only opened once there's something to write, so an error before then
    // (a missing table, an empty or invalid range, ...) leaves an existing --output file intact
    let (output, flexible, delimiter) = (
        args.flag_output.clone(),
        args.flag_flexible,
        args.flag_delimiter,
    );
    // JSON metadata goes to --output too (it used to go to stdout, and the early-opened writer
    // left the file empty)
    let json_output = output.clone();
    let write_json = move |json: String| -> CliResult<()> {
        let mut out = Config::new(json_output.as_ref()).io_writer()?;
        std::io::Write::write_all(&mut out, json.as_bytes())?;
        std::io::Write::write_all(&mut out, b"\n")?;
        std::io::Write::flush(&mut out)?;
        Ok(())
    };
    let new_writer = move || {
        Config::new(output.as_ref())
            .flexible(flexible)
            .delimiter(delimiter)
            .writer()
    };

    // set Metadata Mode
    let first_letter = args.flag_metadata.chars().next().unwrap_or_default();
    let metadata_mode = match first_letter {
        'n' | 'N' => MetadataMode::None,
        'c' | 'C' => MetadataMode::Csv,
        's' => MetadataMode::ShortCsv,
        'j' => MetadataMode::Json,
        'J' => MetadataMode::PrettyJSON,
        'S' => MetadataMode::ShortJSON,
        _ => {
            return fail_incorrectusage_clierror!("Invalid metadata mode: {}", args.flag_metadata);
        },
    };

    // check if we're exporting workbook metadata only
    if metadata_mode != MetadataMode::None {
        // 1904/1900 date epoch flag is workbook-level and only exposed by
        // calamine for Xls/Xlsx/Xlsb. ODS has no equivalent concept, so leave
        // it as None and let serde skip it.
        let has_1904_epoch = match &sheets {
            Sheets::Xls(wb) => Some(wb.has_1904_epoch()),
            Sheets::Xlsx(wb) => Some(wb.has_1904_epoch()),
            Sheets::Xlsb(wb) => Some(wb.has_1904_epoch()),
            Sheets::Ods(_) => None,
        };

        let mut names_vec = vec![];
        let mut table_metadata_vec = vec![];

        sheets.defined_names().iter().for_each(|name| {
            names_vec.push(NamesMetadata {
                name:    name.0.clone(),
                formula: name.1.clone(),
            });
        });

        if format == "xlsx" {
            let mut xlsx_wb: calamine::Xlsx<_> = open_workbook(path).map_err(Error::Xlsx)?;
            xlsx_wb.load_tables().map_err(Error::Xlsx)?;
            let mut columns;
            let tables_vec: Vec<String> = xlsx_wb.table_names().into_iter().cloned().collect();
            for table in &tables_vec {
                let table_metadata = xlsx_wb.table_by_name(table).map_err(Error::Xlsx)?;
                columns = table_metadata.columns().to_vec();
                table_metadata_vec.push(TableMetadata {
                    name: table_metadata.name().to_owned(),
                    sheet: table_metadata.sheet_name().to_owned(),
                    column_count: columns.len(),
                    columns,
                });
            }
        }

        let mut excelmetadata_struct = MetadataStruct {
            filename: filename.clone(),
            canonical_filename: canonical_filename.clone(),
            format: if ods_flag {
                "ODS".to_string()
            } else {
                format!("Excel: {format}")
            },
            sheet_count,
            has_1904_epoch,
            sheet: vec![],
            name_count: names_vec.len(),
            names: names_vec,
            table_count: table_metadata_vec.len(),
            tables: table_metadata_vec,
        };
        let mut metadata_record;
        let sheet_vec = sheet_names;

        for (i, sheet_name) in sheet_vec.iter().enumerate() {
            let range = if metadata_mode == MetadataMode::ShortCsv
                || metadata_mode == MetadataMode::ShortJSON
            {
                Range::empty()
            } else {
                match sheets.worksheet_range_at(i) {
                    Some(result) => {
                        match result {
                            Ok(result) => result,
                            Err(e) => {
                                if sheets.sheets_metadata()[i].typ == SheetType::ChartSheet {
                                    // return an empty range for ChartSheet
                                    Range::empty()
                                } else {
                                    return fail_clierror!(
                                        "Cannot retrieve range from {sheet_name}: {e}."
                                    );
                                }
                            },
                        }
                    },
                    _ => Range::empty(),
                }
            };

            let (header_vec, column_count, row_count, safenames_vec, unsafeheaders_vec, dupe_count) =
                if range.is_empty() {
                    (vec![], 0_usize, 0_usize, vec![], vec![], 0_usize)
                } else {
                    let (row_count, column_count) = range.get_size();
                    let mut sheet_rows = range.rows();
                    let mut checkednames_vec: Vec<String> = Vec::with_capacity(column_count);
                    let mut safenames_vec: Vec<String> = Vec::with_capacity(column_count);
                    let mut unsafenames_vec: Vec<String> = Vec::new();
                    let mut dupe_count = 0_usize;
                    let header_vec: Vec<String> = if let Some(first_row) = sheet_rows.next() {
                        first_row
                            .iter()
                            .map(|h| {
                                let header = h.to_string();

                                if util::is_safe_name(&header) {
                                    if !safenames_vec.contains(&header) {
                                        safenames_vec.push(header.to_string());
                                    }
                                } else {
                                    unsafenames_vec.push(header.to_string());
                                }

                                // check for duplicate headers/columns
                                if checkednames_vec.contains(&header) {
                                    dupe_count += 1;
                                } else {
                                    checkednames_vec.push(header.to_string());
                                }

                                header
                            })
                            .collect()
                    } else {
                        Vec::with_capacity(column_count)
                    };

                    (
                        header_vec,
                        column_count,
                        row_count,
                        safenames_vec,
                        unsafenames_vec,
                        dupe_count,
                    )
                };
            let sheetmetadata_struct = SheetMetadata {
                index: i,
                name: sheet_name.to_string(),
                typ: format!("{:?}", sheets.sheets_metadata()[i].typ),
                visible: format!("{:?}", sheets.sheets_metadata()[i].visible),
                headers: header_vec,
                column_count,
                row_count,
                safe_headers_count: safenames_vec.len(),
                safe_headers: safenames_vec,
                unsafe_headers_count: unsafeheaders_vec.len(),
                unsafe_headers: unsafeheaders_vec,
                duplicate_headers_count: dupe_count,
            };

            excelmetadata_struct.sheet.push(sheetmetadata_struct);
        }
        match metadata_mode {
            MetadataMode::Csv => {
                let mut metadata_fields = Vec::with_capacity(10);
                metadata_fields.extend_from_slice(&[
                    "index",
                    "sheet_name",
                    "type",
                    "visible",
                    "headers",
                    "column_count",
                    "row_count",
                    "safe_headers",
                    "safe_headers_count",
                    "unsafe_headers",
                    "unsafe_headers_count",
                    "duplicate_headers_count",
                ]);
                metadata_record = csv::StringRecord::from(metadata_fields);

                let mut wtr = new_writer()?;
                wtr.write_record(&metadata_record)?;

                for sheetmetadata in excelmetadata_struct.sheet {
                    // values must match the header order above:
                    // index, sheet_name, type, visible, headers, column_count, row_count,
                    // safe_headers, safe_headers_count, unsafe_headers, unsafe_headers_count,
                    // duplicate_headers_count
                    let metadata_values = vec![
                        sheetmetadata.index.to_string(),
                        sheetmetadata.name,
                        sheetmetadata.typ,
                        sheetmetadata.visible,
                        format!("{:?}", sheetmetadata.headers),
                        sheetmetadata.column_count.to_string(),
                        sheetmetadata.row_count.to_string(),
                        format!("{:?}", sheetmetadata.safe_headers),
                        sheetmetadata.safe_headers_count.to_string(),
                        format!("{:?}", sheetmetadata.unsafe_headers),
                        sheetmetadata.unsafe_headers_count.to_string(),
                        sheetmetadata.duplicate_headers_count.to_string(),
                    ];
                    metadata_record = csv::StringRecord::from(metadata_values);

                    wtr.write_record(&metadata_record)?;
                }
                wtr.flush()?;
            },
            MetadataMode::ShortCsv => {
                let mut metadata_fields = Vec::with_capacity(4);
                metadata_fields.extend_from_slice(&["index", "sheet_name", "type", "visible"]);
                metadata_record = csv::StringRecord::from(metadata_fields);

                let mut wtr = new_writer()?;
                wtr.write_record(&metadata_record)?;

                for sheetmetadata in excelmetadata_struct.sheet {
                    let metadata_values = vec![
                        sheetmetadata.index.to_string(),
                        sheetmetadata.name,
                        sheetmetadata.typ,
                        sheetmetadata.visible,
                    ];
                    metadata_record = csv::StringRecord::from(metadata_values);

                    wtr.write_record(&metadata_record)?;
                }
                wtr.flush()?;
            },
            MetadataMode::Json => {
                let Ok(json_result) = simd_json::to_string(&excelmetadata_struct) else {
                    return fail!("Cannot create JSON");
                };
                write_json(json_result)?;
            },
            MetadataMode::PrettyJSON => {
                let Ok(json_result) = simd_json::to_string_pretty(&excelmetadata_struct) else {
                    return fail!("Cannot create pretty JSON");
                };
                write_json(json_result)?;
            },
            MetadataMode::ShortJSON => {
                let mut short_excelmetadata_struct = ShortMetadataStruct {
                    filename,
                    canonical_filename,
                    format,
                    sheet_count,
                    has_1904_epoch,
                    sheet: vec![],
                };
                for sheetmetadata in excelmetadata_struct.sheet {
                    let short_sheetmetadata = ShortSheetMetadata {
                        index:   sheetmetadata.index,
                        name:    sheetmetadata.name,
                        typ:     sheetmetadata.typ,
                        visible: sheetmetadata.visible,
                    };
                    short_excelmetadata_struct.sheet.push(short_sheetmetadata);
                }
                let Ok(json_result) = simd_json::to_string(&short_excelmetadata_struct) else {
                    return fail!("Cannot create short JSON");
                };
                write_json(json_result)?;
            },
            MetadataMode::None => {},
        }
        info!(r#"exported metadata for "{path}" workbook sheets: {sheet_vec:?}"#);
        // after we export metadata, we're done.
        // we're not exporting the spreadsheet to CSV
        return Ok(());
    }

    // --------------------------------------------------------------------
    // we're not exporting metadata, we're exporting the spreadsheet to CSV
    if ods_flag && args.flag_fill_merged {
        return fail_incorrectusage_clierror!(
            "--fill-merged is not supported for ODS files, as their merged regions can't be read."
        );
    }

    // check if a table is being requested
    let table = if let Some(ref requested_table) = args.flag_table {
        if format == "xlsx" {
            let mut xlsx_wb: calamine::Xlsx<_> = open_workbook(path).map_err(Error::Xlsx)?;
            xlsx_wb.load_tables().map_err(Error::Xlsx)?;
            let table_names = xlsx_wb.table_names();
            let requested_lower = requested_table.to_lowercase();
            let mut found_table = String::new();
            for table_name in &table_names {
                if table_name.to_lowercase() == requested_lower {
                    found_table = (*table_name).to_string();
                    break;
                }
            }
            if found_table.is_empty() {
                return fail_clierror!(
                    "\"{requested_table}\" table not found. Available tables are {table_names:?}"
                );
            }
            Some(xlsx_wb.table_by_name(&found_table).map_err(Error::Xlsx)?)
        } else {
            return fail_incorrectusage_clierror!("--table is only valid for XLSX files");
        }
    } else {
        None
    };

    // convert sheet_names to lowercase so we can do a case-insensitive compare
    let lower_sheet_names: Vec<String> = sheet_names.iter().map(|s| s.to_lowercase()).collect();

    // if --sheet name was passed, see if its a valid sheet name.
    let mut sheet = if table.is_some() {
        String::new()
    } else if lower_sheet_names.contains(&args.flag_sheet.to_lowercase()) {
        args.flag_sheet
    } else {
        // otherwise, if --sheet is a number, its a zero-based index, fetch it
        if let Ok(sheet_index) = atoi_simd::parse::<i32, false, false>(args.flag_sheet.as_bytes()) {
            if sheet_index >= 0 {
                if let Some(sheet_name) = sheet_names.get(sheet_index as usize) {
                    sheet_name.to_string()
                } else {
                    return fail_incorrectusage_clierror!(
                        "sheet index {sheet_index} is greater than number of sheets {}",
                        sheet_names.len()
                    );
                }
            } else {
                // if its a negative number, start from the end
                // i.e -1 is the last sheet; -2 = 2nd to last sheet.
                // sheet_index is < 0 here, so unsigned_abs() is always >= 1.
                let abs_index = sheet_index.unsigned_abs() as usize;
                if abs_index > sheet_count {
                    return fail_incorrectusage_clierror!(
                        "negative sheet index {sheet_index} is out of range for {sheet_count} \
                         sheet{}",
                        if sheet_count == 1 { "" } else { "s" }
                    );
                }
                sheet_names[sheet_count - abs_index].to_string()
            }
        } else {
            // failing all else, get the first sheet
            // safety: its safe to use index access here as sheet_names is guaranteed to have at
            // least one element as we check if its not empty in the beginning
            let first_sheet = sheet_names[0].to_string();
            info!(
                r#"Invalid sheet "{}". Using the first sheet "{}" instead."#,
                args.flag_sheet, first_sheet
            );
            first_sheet
        }
    }
    .to_lowercase();

    let sheet_index = if table.is_some() {
        0
    } else if let Some(idx) = lower_sheet_names.iter().position(|s| *s == sheet) {
        // set to actual name of the sheet, not the one passed using the --sheet option,
        // as we process the option case insensitively
        // safety: it's safe to use index access here because lower_sheet_names is a lowercase copy
        // of sheet_names
        sheet.clone_from(&sheet_names[idx]);
        let sheet_type = sheets.sheets_metadata()[idx].typ;
        if sheet_type != SheetType::WorkSheet {
            return fail_incorrectusage_clierror!(
                "Can only export Worksheets. \"{sheet}\" is a {sheet_type:?}."
            );
        }
        idx
    } else {
        return fail_clierror!("Cannot get sheet index for {sheet}");
    };

    let header_row: HeaderRow = if let Some(hr) = args.flag_header_row {
        info!("processing row {hr} as header...");
        HeaderRow::Row(hr)
    } else {
        info!("processing first non-empty row as header...");
        HeaderRow::FirstNonEmptyRow
    };
    sheets.with_header_row(header_row);

    let export_mode: ExportMode;
    let table_headers;
    let mut table_sheet = String::new();
    let mut range: Range<Data> = if let Some(table) = table {
        export_mode = ExportMode::Table;
        table_headers = table.columns().to_vec();
        table_sheet = table.sheet_name().to_string();
        table.data().to_owned()
    } else {
        table_headers = vec![];
        if let Some(ref requested_range) = args.flag_range {
            export_mode = ExportMode::Range;
            info!("using range: {requested_range}");
            let mut sheet_range = Range::empty();
            let name_contains_exclamation: bool = requested_range.contains('!');
            let parsed_range = if requested_range.contains(':') && !name_contains_exclamation {
                // if there is a colon, we treat it as a range for the current sheet
                sheet_range = match sheets.worksheet_range_at(sheet_index) {
                    Some(result) => result?,
                    _ => Range::empty(),
                };
                RequestedRange::from_string(requested_range, &sheet_range)?
            } else if name_contains_exclamation {
                // if there is an exclamation mark, we treat it as a range in an explicitly named
                // sheet parse the range string to get the sheet name and the range
                // e.g. Sheet2!$C$20:$E$24
                // is sheet name "Sheet2" and the range $C$20:$E$24
                let range_str = get_requested_range(
                    requested_range,
                    &mut sheet,
                    &sheet_names,
                    &mut sheet_range,
                    &mut sheets,
                )?;
                RequestedRange::from_string(&range_str, &sheet_range)?
            } else {
                // if there is no colon, we treat it as a named range
                let wb = open_workbook_auto(path)?;
                let named_ranges = wb.defined_names();
                let requested_lower = requested_range.to_lowercase();
                let mut found_range = String::new();
                for named_range in named_ranges {
                    if named_range.0.to_lowercase() == requested_lower {
                        found_range = named_range.1.to_string();
                        break;
                    }
                }
                if found_range.is_empty() {
                    return fail_clierror!(
                        "\"{requested_range}\" named range not found. Available named ranges are \
                         {named_ranges:?}"
                    );
                }
                let range_str = get_requested_range(
                    &found_range,
                    &mut sheet,
                    &sheet_names,
                    &mut sheet_range,
                    &mut sheets,
                )?;
                RequestedRange::from_string(&range_str, &sheet_range)?
            };
            info!("parsed_range: {parsed_range:?}");
            let range_result = match (sheet_range.start(), sheet_range.end()) {
                (Some(start), Some(end)) => {
                    if parsed_range.start < start || parsed_range.end > end {
                        return fail_clierror!(
                            "Cannot retrieve range \"{requested_range}\": larger than sheet"
                        );
                    }
                    if parsed_range.start.0 > parsed_range.end.0
                        || parsed_range.start.1 > parsed_range.end.1
                    {
                        return fail_clierror!(
                            "Cannot retrieve range \"{requested_range}\": it ends before it starts"
                        );
                    }
                    sheet_range.range(parsed_range.start, parsed_range.end)
                },
                _ => {
                    return fail_clierror!(
                        "Cannot retrieve range \"{requested_range}\" from sheet \"{sheet}\": \
                         sheet is empty"
                    );
                },
            };
            if range_result.is_empty() {
                return fail_clierror!(
                    "\"{requested_range}\" range in sheet \"{sheet}\" is empty."
                );
            }
            range_result
        } else if let Some(result) = sheets.worksheet_range_at(sheet_index) {
            export_mode = ExportMode::Sheet;
            result?
        } else {
            export_mode = ExportMode::NothingToExport;
            Range::empty()
        }
    };

    let merged_regions = if args.flag_fill_merged {
        let merge_sheet = if export_mode == ExportMode::Table {
            &table_sheet
        } else {
            &sheet
        };
        let regions = match &mut sheets {
            Sheets::Xlsx(wb) => wb
                .merge_cells_by_sheet_name(merge_sheet)
                .map_err(Error::Xlsx)?,
            Sheets::Xls(wb) => wb
                .merge_cells_by_sheet_name(merge_sheet)
                .map_err(Error::Xls)?,
            Sheets::Xlsb(wb) => wb
                .merge_cells_by_sheet_name(merge_sheet)
                .map_err(Error::Xlsb)?,
            // rejected up front: calamine reads no merged regions from ODS
            Sheets::Ods(_) => Vec::new(),
        };
        if let (Some(start), Some(end)) = (range.start(), range.end()) {
            fill_merged_cells(&mut range, &regions, (start, end))?;
        }
        regions
    } else {
        Vec::new()
    };

    let (row_count, col_count) = range.get_size();

    let error_format = match args.flag_error_format.to_lowercase().as_str() {
        "formula" => ErrorFormat::Formula,
        "both" => ErrorFormat::Both,
        _ => ErrorFormat::Code,
    };

    if row_count == 0 {
        let msg = match export_mode {
            ExportMode::Table => format!("Table: {:?} ", args.flag_table),
            ExportMode::Sheet => format!("Sheet: {sheet} "),
            ExportMode::Range => format!("Range: {:?} ", args.flag_range),
            ExportMode::NothingToExport => String::new(),
        };
        return fail_clierror!("\"{msg}\"is empty.");
    }
    // there are rows to export
    let mut rows_iter = range.rows();

    let range_start = range.start().unwrap_or((0, 0));

    // get the sheet formulas only if we need them
    // as this is an expensive operation
    let sheet_formulas = if error_format == ErrorFormat::Code {
        Range::empty()
    } else {
        // in table mode `sheet` is unset; the table's formulas are on its own worksheet
        let formula_sheet = if export_mode == ExportMode::Table {
            &table_sheet
        } else {
            &sheet
        };
        let mut formulas = sheets.worksheet_formula(formula_sheet)?;
        // a filled error cell reports its region's formula, as it reports its region's value
        if let (Some(start), Some(end)) = (range.start(), range.end()) {
            fill_merged_cells(&mut formulas, &merged_regions, (start, end))?;
        }
        formulas
    };

    // amortize allocations
    let mut record = csv::StringRecord::with_capacity(512, col_count);

    // get headers
    info!("exporting sheet ({sheet})...");
    let headers = if export_mode == ExportMode::Table {
        table_headers
    } else {
        range.headers().unwrap_or_default()
    };
    for header in headers {
        record.push_field(&header);
    }
    // a table's headers come from its metadata and calamine's table data starts below them,
    // so its first row is data; a sheet or range starts with its header row
    let has_header_row = export_mode != ExportMode::Table;
    if has_header_row {
        rows_iter.next();
    }

    let trim = args.flag_trim;

    if trim {
        record.trim();
        let mut trimmed_record = csv::StringRecord::with_capacity(512, col_count);
        record.iter().for_each(|field| {
            if field.contains('\n') {
                trimmed_record.push_field(&field.replace('\n', " "));
            } else {
                trimmed_record.push_field(field);
            }
        });
        record.clone_from(&trimmed_record);
    }
    info!("header: {record:?}");
    let mut wtr = new_writer()?;
    wtr.write_record(&record)?;

    let no_date_format: bool;
    let date_format = if let Some(df) = args.flag_date_format {
        no_date_format = false;
        df
    } else {
        no_date_format = true;
        String::new()
    };

    let mut rows: Vec<(u32, &[Data])> = Vec::with_capacity(row_count);

    // queue the data rows, numbered by their row in the sheet
    for (row_idx, row) in (range_start.0 + u32::from(has_header_row)..).zip(rows_iter) {
        rows.push((row_idx, row));
    }

    let njobs = util::njobs(args.flag_jobs);
    let chunk_size = util::chunk_size(row_count, njobs);

    let keep_zero_time = args.flag_keep_zero_time;
    let formula_get_value_error = "cannot get formula".to_string();

    let mut processed_rows: Vec<Vec<csv::StringRecord>> = Vec::with_capacity(row_count);

    rows.par_chunks(chunk_size)
        .map(|chunk| {
            // amortize allocations
            let mut record = csv::StringRecord::with_capacity(512, col_count);
            let mut trimmed_record = if trim {
                csv::StringRecord::with_capacity(512, col_count)
            } else {
                csv::StringRecord::new()
            };

            let mut work_date;
            let mut error_buffer = String::new();
            let mut formatted_date = String::new();

            let mut processed_chunk: Vec<csv::StringRecord> = Vec::with_capacity(chunk_size);

            let mut cell_formula;
            let mut itoa_buf = itoa::Buffer::new();
            let mut zmij_buf = zmij::Buffer::new();

            for (row_idx, row) in chunk {
                for (col_idx, cell) in row.iter().enumerate() {
                    match cell {
                        Data::Empty => record.push_field(""),
                        Data::String(s) => record.push_field(s),
                        Data::Int(i) => record.push_field(itoa_buf.format(*i)),
                        Data::Float(float_val) => {
                            if let Some(as_i64) = float_to_i64_safe(*float_val) {
                                // its an i64 integer. We can't use zmij to format it, because it
                                // will be formatted as a float (have a ".0"). So we use itoa.
                                record.push_field(itoa_buf.format(as_i64));
                            } else if float_val.is_finite() {
                                record.push_field(zmij_buf.format_finite(*float_val));
                            } else {
                                // NaN / +Inf / -Inf: zmij::format_finite would be UB, so fall back
                                // to the standard Display impl.
                                record.push_field(&float_val.to_string());
                            }
                        },
                        Data::DateTime(edt) => {
                            if edt.is_datetime() {
                                if let Some(dt) = edt.as_datetime() {
                                    if no_date_format {
                                        // no date format specified, so we'll just use the
                                        // default format for the datetime
                                        work_date = dt.to_string();
                                    } else {
                                        // a date format was specified, so we'll use it
                                        formatted_date.clear();
                                        if write!(formatted_date, "{}", dt.format(&date_format))
                                            .is_ok()
                                        {
                                            // the format string was ok, so use to_string()
                                            // to actually apply the DelayedFormat
                                            work_date = formatted_date.to_string();
                                        } else {
                                            // if there was a format error, revert to the
                                            // default format
                                            work_date = dt.to_string();
                                        }
                                    }
                                    if !keep_zero_time && work_date.ends_with(" 00:00:00") {
                                        work_date.truncate(work_date.len() - 9);
                                    }
                                } else {
                                    // if the datetime is invalid, just return the datetime as a
                                    // string this should never happen as we did a is_datetime check
                                    // before we got here. We're just doing it so that work_date
                                    // is initialized properly without wasting an allocation
                                    work_date = edt.to_string();
                                }
                            } else {
                                // its not a datetime, its a duration
                                // return the duration as a string in ISO 8601 format
                                // https://www.digi.com/resources/documentation/digidocs/90001488-13/reference/r_iso_8601_duration_format.htm
                                // safety: we know this is a valid duration coz we did a is_datetime
                                // check above & ExcelDataTime only
                                // has 2 variants, DateTime & Duration
                                work_date = edt.as_duration().unwrap().to_string();
                            }

                            record.push_field(&work_date);
                        },
                        Data::Bool(b) => {
                            record.push_field(if *b { "true" } else { "false" });
                        },
                        Data::DateTimeIso(dt) => record.push_field(dt),
                        Data::DurationIso(d) => record.push_field(d),
                        Data::Error(e) => {
                            // safety: the unwraps in this block are safe because the format strings
                            // are hardcoded and are guaranteed to be correct
                            error_buffer.clear();
                            if error_format == ErrorFormat::Code {
                                write!(error_buffer, "{e}").unwrap();
                            } else {
                                // ODS formulas carry the OpenFormula namespace ("of:=1/0");
                                // drop it, as qsv adds its own "=" below
                                cell_formula = sheet_formulas
                                    .get_value((*row_idx, range_start.1 + col_idx as u32))
                                    .map_or(formula_get_value_error.as_str(), |f| {
                                        f.strip_prefix("of:=").unwrap_or(f)
                                    });
                                if error_format == ErrorFormat::Formula {
                                    write!(error_buffer, "#={cell_formula}").unwrap();
                                } else {
                                    // ErrorFormat::Both
                                    write!(error_buffer, "{e}: ={cell_formula}").unwrap();
                                }
                            }
                            record.push_field(error_buffer.as_str());
                        },
                    }
                }

                if trim {
                    // record.trim() is faster than trimming each field piecemeal
                    record.trim();
                    record.iter().for_each(|field| {
                        if field.contains('\n') {
                            trimmed_record.push_field(&field.replace('\n', " "));
                        } else {
                            trimmed_record.push_field(field);
                        }
                    });
                    record = std::mem::take(&mut trimmed_record);
                }

                // we use mem::take here to avoid a clone/allocation of the record
                // it also has the nice side-effect of clearing the record, so we don't
                // need to call clear() on it.
                processed_chunk.push(std::mem::take(&mut record));
            }
            processed_chunk
        })
        .collect_into_vec(&mut processed_rows);

    // rayon collect() guarantees original order,
    // so we can just write results for each chunk in order
    for processed_chunk in processed_rows {
        for processed_row in processed_chunk {
            wtr.write_record(&processed_row)?;
        }
    }

    wtr.flush()?;

    if !args.flag_quiet {
        let msg = match export_mode {
            ExportMode::Table => format!("Table: \"{}\"", args.flag_table.unwrap()),
            ExportMode::Range => {
                format!("Sheet: \"{sheet}\" Range:\"{}\"", args.flag_range.unwrap())
            },
            ExportMode::Sheet => format!("\"{sheet}\" sheet"),
            ExportMode::NothingToExport => String::new(),
        };
        winfo!(
            "{}",
            format!(
                "{} {}-column rows exported from {msg}",
                HumanCount(row_count.saturating_sub(usize::from(has_header_row)) as u64),
                HumanCount(col_count as u64),
            )
        );
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use calamine::{Data, Dimensions, Range};

    use super::{fill_merged_cells, float_to_i64_safe};

    fn s(v: &str) -> Data {
        Data::String(v.to_string())
    }

    fn region(start: (u32, u32), end: (u32, u32)) -> Dimensions {
        Dimensions { start, end }
    }

    /// the sample range's bounds, B2:D4
    const BOUNDS: ((u32, u32), (u32, u32)) = ((1, 1), (3, 3));

    /// a 3x3 range at B2:D4 holding "a" at B2, "b" at D2 and nothing else
    fn sample_range() -> Range<Data> {
        let mut range = Range::new((1, 1), (3, 3));
        range.set_value((1, 1), s("a"));
        range.set_value((1, 3), s("b"));
        range
    }

    #[test]
    fn fill_merged_cells_fills_and_clips() {
        let mut range = sample_range();
        // B2:C3 fills from "a"; D2:F9 runs past the range and is clipped to D2:D4
        fill_merged_cells(
            &mut range,
            &[region((1, 1), (2, 2)), region((1, 3), (8, 5))],
            BOUNDS,
        )
        .unwrap();
        assert_eq!(range.get_size(), (3, 3));
        assert_eq!(range.get_value((2, 2)), Some(&s("a")));
        assert_eq!(range.get_value((1, 2)), Some(&s("a")));
        assert_eq!(range.get_value((3, 3)), Some(&s("b")));
        assert_eq!(range.get_value((3, 1)), Some(&Data::Empty));
    }

    #[test]
    fn fill_merged_cells_skips_empty_or_outside_top_left() {
        let mut range = sample_range();
        // top-left C2 is empty; top-left A1 is outside the range
        fill_merged_cells(
            &mut range,
            &[region((1, 2), (2, 2)), region((0, 0), (2, 1))],
            BOUNDS,
        )
        .unwrap();
        assert_eq!(range.get_value((2, 2)), Some(&Data::Empty));
        assert_eq!(range.get_value((2, 1)), Some(&Data::Empty));
    }

    #[test]
    fn fill_merged_cells_rejects_overlapping_regions() {
        let mut range = sample_range();
        // ten copies of the whole-range region would fill 80 cells of a 9-cell range
        let regions = vec![region((1, 1), (3, 3)); 10];
        assert!(fill_merged_cells(&mut range, &regions, BOUNDS).is_err());
    }

    #[test]
    fn fill_merged_cells_rejects_a_small_overlap() {
        // B2:C2 and C2:D2 share C2: filling C2 from "a" and then D2 from that copy would make
        // the result depend on the regions' order
        let mut range = sample_range();
        let regions = [region((1, 1), (1, 2)), region((1, 2), (1, 3))];
        assert!(fill_merged_cells(&mut range, &regions, BOUNDS).is_err());
    }

    #[test]
    fn fill_merged_cells_grows_a_formula_range_to_the_bounds() {
        // a formula range only spans its formula cells; filling B2:C2 must reach C2
        let mut formulas: Range<String> = Range::new((1, 1), (1, 1));
        formulas.set_value((1, 1), "1/0".to_string());
        fill_merged_cells(&mut formulas, &[region((1, 1), (1, 2))], BOUNDS).unwrap();
        assert_eq!(formulas.get_value((1, 2)).map(String::as_str), Some("1/0"));
    }

    #[test]
    fn float_to_i64_safe_integer_values() {
        assert_eq!(float_to_i64_safe(0.0), Some(0));
        assert_eq!(float_to_i64_safe(-0.0), Some(0));
        assert_eq!(float_to_i64_safe(1.0), Some(1));
        assert_eq!(float_to_i64_safe(-1.0), Some(-1));
        assert_eq!(float_to_i64_safe(42.0), Some(42));
        assert_eq!(float_to_i64_safe(-42.0), Some(-42));
    }

    #[test]
    fn float_to_i64_safe_min_boundary() {
        // i64::MIN is exactly representable as f64, so it must round-trip
        assert_eq!(float_to_i64_safe(i64::MIN as f64), Some(i64::MIN));
    }

    #[test]
    fn float_to_i64_safe_max_boundary_off_by_rounding() {
        // 2^63 == i64::MAX as f64 (rounds *up* past i64::MAX).
        // The OLD `*float_val > i64::MAX as f64` check missed this, then the
        // saturating cast silently emitted i64::MAX. Must be rejected.
        assert_eq!(float_to_i64_safe(i64::MAX as f64), None);
        assert_eq!(float_to_i64_safe(9_223_372_036_854_775_808.0), None);

        // The largest f64 strictly less than 2^63 (= 2^63 - 2^11) should round-trip.
        let just_under = 9_223_372_036_854_774_784.0_f64;
        assert_eq!(
            float_to_i64_safe(just_under),
            Some(9_223_372_036_854_774_784)
        );
    }

    #[test]
    fn float_to_i64_safe_out_of_range() {
        assert_eq!(float_to_i64_safe(1.0e30), None);
        assert_eq!(float_to_i64_safe(-1.0e30), None);
        // just past i64::MIN
        assert_eq!(float_to_i64_safe((i64::MIN as f64) - 2048.0), None);
    }

    #[test]
    fn float_to_i64_safe_non_integer() {
        assert_eq!(float_to_i64_safe(3.5), None);
        assert_eq!(float_to_i64_safe(0.5), None);
        assert_eq!(float_to_i64_safe(-0.001), None);
    }

    #[test]
    fn float_to_i64_safe_non_finite() {
        // The CSV writer must NOT call zmij::format_finite on these (UB);
        // None routes them to the Display fallback.
        assert_eq!(float_to_i64_safe(f64::NAN), None);
        assert_eq!(float_to_i64_safe(f64::INFINITY), None);
        assert_eq!(float_to_i64_safe(f64::NEG_INFINITY), None);
    }
}
