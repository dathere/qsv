pub(crate) static USAGE: &str = r#"
Reverses rows of CSV data.

Useful for cases when there is no column that can be used for sorting in reverse order,
or when keys are not unique and order of rows with the same key needs to be preserved.

Note that if the CSV is not indexed, this operation will require reading all of the
CSV data into memory

See also https://github.com/dathere/qsv/wiki/Transform-and-Reshape#reverse

Usage:
    qsv reverse [options] [<input>]
    qsv reverse --help

Common options:
    -h, --help             Display this message
    -o, --output <file>    Write output to <file> instead of stdout.
    -n, --no-headers       When set, the first row will not be interpreted
                           as headers. Namely, it will be reversed with the rest
                           of the rows. Otherwise, the first row will always
                           appear as the header row in the output.
    -d, --delimiter <arg>  The field delimiter for reading CSV data.
                           Must be a single character. (default: ,)
    --memcheck             Check if there is enough memory to load the entire
                           CSV into memory using CONSERVATIVE heuristics.
"#;

use std::io::{Read, Seek, SeekFrom};

use serde::Deserialize;

use crate::{
    CliResult,
    config::{Config, Delimiter},
    index::Indexed,
    util,
};

// The indexed reverse reads a block of records per seek. A block holds at most
// REVERSE_BLOCK_RECORDS records and, judged by the index's byte offsets, at most
// REVERSE_BLOCK_BYTES of CSV data - except that a block always holds at least one
// record, however large.
const REVERSE_BLOCK_RECORDS: u64 = 4096;
const REVERSE_BLOCK_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Deserialize)]
struct Args {
    arg_input:       Option<String>,
    flag_output:     Option<String>,
    flag_no_headers: bool,
    flag_delimiter:  Option<Delimiter>,
    flag_memcheck:   bool,
}

pub fn run(argv: &[&str]) -> CliResult<()> {
    let args: Args = util::get_args(USAGE, argv)?;
    let rconfig = Config::new(args.arg_input.as_ref())
        .delimiter(args.flag_delimiter)
        .no_headers_flag(args.flag_no_headers);

    let mut rdr = rconfig.reader()?;
    let mut wtr = Config::new(args.flag_output.as_ref()).writer()?;

    if let Some((csv_rdr, idx_rdr)) = rconfig.index_files()? {
        // we have an index, no need to check avail mem,
        // we're reading the file in reverse streaming
        // `Indexed` and `offsets` share the index file's cursor; both seek before each read.
        let mut offsets = idx_rdr.try_clone()?;
        let mut idx_file = Indexed::open(csv_rdr, idx_rdr)?;
        rconfig.write_headers(&mut rdr, &mut wtr)?;
        reverse_indexed(&mut idx_file, &mut offsets, &mut wtr)?;
    } else {
        // we don't have an index, we need to read the entire file into memory
        // we're loading the entire file into memory, we need to check avail mem
        if let Some(path) = rconfig.resolved_path()? {
            util::mem_file_check(&path, false, args.flag_memcheck)?;
        }

        let mut all = rdr.byte_records().collect::<Result<Vec<_>, _>>()?;
        all.reverse();

        rconfig.write_headers(&mut rdr, &mut wtr)?;
        for r in all {
            wtr.write_byte_record(&r)?;
        }
    }

    Ok(wtr.flush()?)
}

/// Writes the records of `idx_file` last to first.
///
/// Seeking discards the CSV reader's read buffer, so seeking once per record would
/// re-read a full buffer for every record. Instead, seek once per block, read the
/// block forward and write it back to front. Blocks are sized from the index's
/// record offsets (read from `offsets`, a handle on the same index file), so a
/// block's memory is bounded before it is read. A block is stored flat (one byte
/// buffer and the field and record ends), so its memory is released to the next
/// block instead of staying with whichever record slot once held a wide record.
fn reverse_indexed<W: std::io::Write>(
    idx_file: &mut Indexed<std::fs::File, std::fs::File>,
    offsets: &mut std::fs::File,
    wtr: &mut csv::Writer<W>,
) -> CliResult<()> {
    // with headers, record `i` is entry `i + 1` of the index
    let first_entry = u64::from(idx_file.has_headers());
    let mut end = idx_file.count();
    // the byte offset where record `end` starts; past the last record, the file's end
    let mut end_byte = idx_file.get_ref().metadata()?.len();

    let mut entries = Vec::new();
    let mut starts = Vec::new();
    let mut record = csv::ByteRecord::new();
    let mut data = Vec::new();
    let mut field_ends = Vec::new();
    let mut record_ends = Vec::new();
    while end > 0 {
        let lowest = end.saturating_sub(REVERSE_BLOCK_RECORDS);
        entries.resize(((end - lowest) * 8) as usize, 0);
        offsets.seek(SeekFrom::Start((lowest + first_entry) * 8))?;
        offsets.read_exact(&mut entries)?;
        starts.clear();
        starts.extend(
            entries
                .as_chunks::<8>()
                .0
                .iter()
                .map(|e| u64::from_be_bytes(*e)),
        );
        let start = lowest + block_len(&starts, end_byte, REVERSE_BLOCK_BYTES);

        idx_file.seek(start)?;
        data.clear();
        field_ends.clear();
        record_ends.clear();
        for _ in start..end {
            idx_file.read_byte_record(&mut record)?;
            for field in &record {
                data.extend_from_slice(field);
                field_ends.push(data.len());
            }
            record_ends.push(field_ends.len());
        }
        let mut record_end = field_ends.len();
        for &record_start in record_ends.iter().rev().skip(1).chain([&0]) {
            let mut field_start = if record_start == 0 {
                0
            } else {
                field_ends[record_start - 1]
            };
            wtr.write_record(
                field_ends[record_start..record_end]
                    .iter()
                    .map(|&field_end| {
                        let field = &data[field_start..field_end];
                        field_start = field_end;
                        field
                    }),
            )?;
            record_end = record_start;
        }

        end_byte = starts[(start - lowest) as usize];
        end = start;
    }
    Ok(())
}

/// Given the start offsets of consecutive records and the offset where the last of
/// them ends, returns how many leading records to skip so that the remaining tail
/// spans at most `max_bytes`. The tail keeps at least one record.
fn block_len(starts: &[u64], end_byte: u64, max_bytes: u64) -> u64 {
    let last = starts.len() - 1;
    let skip = starts[..last]
        .iter()
        .rposition(|&s| end_byte - s > max_bytes)
        .map_or(0, |i| i + 1);
    skip as u64
}

#[cfg(test)]
mod tests {
    use super::block_len;

    #[test]
    fn block_len_bounds_bytes_and_keeps_one_record() {
        // records of 10, 10, 10, 10 bytes ending at 40
        let starts = [0, 10, 20, 30];
        assert_eq!(block_len(&starts, 40, 100), 0);
        assert_eq!(block_len(&starts, 40, 40), 0);
        assert_eq!(block_len(&starts, 40, 39), 1);
        assert_eq!(block_len(&starts, 40, 20), 2);
        // a single record larger than the budget is still read
        assert_eq!(block_len(&starts, 40, 5), 3);
        assert_eq!(block_len(&[0], 1_000, 5), 0);
        // a wide record in the middle ends the block after it
        let starts = [0, 10, 1_010, 1_020];
        assert_eq!(block_len(&starts, 1_030, 100), 2);
        assert_eq!(block_len(&starts, 1_030, 1_020), 1);
    }
}
