pub(crate) static USAGE: &str = r##"
Outputs CSV data as a table with columns in alignment.

Though this command is primarily designed for DISPLAYING CSV data using
"elastic tabstops" so its more human-readable, it can also be used to convert
CSV data to other special machine-readable formats:
 -  a more human-readable TSV format with the "leftendtab" alignment option
 -  Fixed-Width format with the "leftfwf" alignment option - similar to "left",
    but with the first line being a comment (prefixed with "#") that enumerates
    the position (1-based, comma-separated) of each column (e.g. "#1,10,15").

This will not work well if the CSV data contains large fields.

Note that formatting a table requires buffering all CSV data into memory.
Therefore, you should use the 'sample' or 'slice' command to trim down large
CSV data before formatting it with this command.

See also https://github.com/dathere/qsv/wiki/Selection-and-Inspection#table

Usage:
    qsv table [options] [<input>]
    qsv table --help

table options:
    -w, --width <arg>      The minimum width of each column.
                           [default: 2]
    -p, --pad <arg>        The minimum number of spaces between each column.
                           [default: 2]
    -a, --align <arg>      How entries should be aligned in a column.
                           Options: "left", "right", "center", "leftendtab", "leftfwf".
                           "leftendtab" is a special alignment that similar to "left"
                           but with whitespace padding ending with a tab character.
                           The resulting output still validates as a valid TSV file,
                           while also being more human-readable (aka "aligned" TSV).
                           "leftfwf" is similar to "left" with Fixed Width Format alignment.
                           The first line is a comment (prefixed with "#") that enumerates
                           the position (1-based, in bytes, comma-separated) of each column.
                           Columns are padded by bytes too, so they can look misaligned
                           when the data isn't ASCII.
                           [default: left]
    -c, --condense <arg>   Limits the length of each field to the value
                           specified. If the field is UTF-8 encoded, then
                           <arg> refers to the number of code points.
                           Otherwise, it refers to the number of bytes.

Common options:
    -h, --help             Display this message
    -o, --output <file>    Write output to <file> instead of stdout.
    -d, --delimiter <arg>  The field delimiter for reading CSV data.
                           Must be a single character. (default: ,)
    --memcheck             Check if there is enough memory to load the entire
                           CSV into memory using CONSERVATIVE heuristics.
"##;

use std::{
    borrow::Cow,
    io::{BufWriter, Write},
};

use qsv_tabwriter::{Alignment, TabWriter};
use serde::Deserialize;

use crate::{
    CliResult,
    config::{Config, Delimiter},
    util,
};

#[derive(Deserialize)]
struct Args {
    arg_input:      Option<String>,
    flag_width:     usize,
    flag_pad:       usize,
    flag_output:    Option<String>,
    flag_delimiter: Option<Delimiter>,
    flag_align:     Align,
    flag_condense:  Option<usize>,
    flag_memcheck:  bool,
}

#[derive(Deserialize, Clone, Copy)]
enum Align {
    Left,
    Right,
    Center,
    LeftEndTab,
    LeftFwf,
}

impl From<Align> for Alignment {
    fn from(align: Align) -> Self {
        match align {
            Align::Left => Alignment::Left,
            Align::Right => Alignment::Right,
            Align::Center => Alignment::Center,
            Align::LeftEndTab => Alignment::LeftEndTab,
            Align::LeftFwf => Alignment::LeftFwf,
        }
    }
}

pub fn run(argv: &[&str]) -> CliResult<()> {
    let args: Args = util::get_args(USAGE, argv)?;
    let rconfig = Config::new(args.arg_input.as_ref())
        .delimiter(args.flag_delimiter)
        .no_headers(true)
        .flexible(true);

    // we're loading the entire file into memory, we need to check avail mem
    if let Some(path) = rconfig.resolved_path()? {
        util::mem_file_check(&path, false, args.flag_memcheck)?;
    }

    let wconfig = Config::new(args.flag_output.as_ref()).delimiter(Some(Delimiter(b'\t')));

    if matches!(args.flag_align, Align::LeftFwf) {
        return write_fwf(
            // like the other alignments, reject records of unequal length
            rconfig.flexible(false).reader()?,
            BufWriter::new(wconfig.io_writer()?),
            args.flag_width,
            args.flag_pad,
            args.flag_condense,
        );
    }

    let tw = TabWriter::new(wconfig.io_writer()?)
        .minwidth(args.flag_width)
        .padding(args.flag_pad)
        .alignment(args.flag_align.into());
    let mut wtr = wconfig.from_writer(tw);
    let mut rdr = rconfig.reader()?;

    let mut record = csv::ByteRecord::new();
    while rdr.read_byte_record(&mut record)? {
        wtr.write_record(
            record
                .iter()
                .map(|f| util::condense(Cow::Borrowed(f), args.flag_condense)),
        )?;
    }
    Ok(wtr.flush()?)
}

/// Writes the records as fixed-width text, after a "#1,10,15"-style comment with the 1-based
/// position of each column.
///
/// `TabWriter` measures cells in characters, but `fixedwidth` splits at byte positions, so the
/// widths and positions here are in bytes.
fn write_fwf<R: std::io::Read, W: Write>(
    mut rdr: csv::Reader<R>,
    mut wtr: W,
    min_width: usize,
    pad: usize,
    condense: Option<usize>,
) -> CliResult<()> {
    let mut records: Vec<csv::ByteRecord> = Vec::new();
    let mut widths: Vec<usize> = Vec::new();

    let mut record = csv::ByteRecord::new();
    while rdr.read_byte_record(&mut record)? {
        let row: csv::ByteRecord = record
            .iter()
            .map(|f| util::condense(Cow::Borrowed(f), condense))
            .collect();
        widths.resize(row.len(), min_width);
        for (width, field) in widths.iter_mut().zip(&row) {
            *width = field.len().max(*width);
        }
        records.push(row);
    }
    if records.is_empty() {
        return Ok(());
    }

    let mut position = 1;
    let positions: Vec<String> = widths
        .iter()
        .map(|width| {
            let start = position.to_string();
            position += width + pad;
            start
        })
        .collect();
    writeln!(wtr, "#{}", positions.join(","))?;

    for row in &records {
        for (i, (field, width)) in row.iter().zip(&widths).enumerate() {
            wtr.write_all(field)?;
            // the last column isn't padded
            if i + 1 < row.len() {
                write!(wtr, "{:1$}", "", width + pad - field.len())?;
            }
        }
        wtr.write_all(b"\n")?;
    }
    Ok(wtr.flush()?)
}
