pub(crate) static USAGE: &str = r#"
Sort an arbitrarily large CSV/text file using a multithreaded external sort algorithm.

This command has TWO modes of operation.

 * CSV MODE
   when --select is set, it sorts based on the given column/s. Requires an index.
   See `qsv select --help` for select syntax details.

   STATS-CACHE AWARE: in CSV MODE, when a single ASCII column is selected and a valid
   stats cache exists (see `qsv stats --stats-jsonl`), extsort uses the cached sort order
   to detect if the column is already in ascending order and, if so, streams the input
   through unchanged, skipping the external sort entirely. Not applied with --reverse or
   multi-column selections. Disable with QSV_STATSCACHE_MODE=none.
 * LINE MODE
   when --select is NOT set, it sorts any input text file (not just CSVs) on a
   line-by-line basis. If sorting a non-CSV file, be sure to set --no-headers, 
   otherwise, the first line will not be included in the external sort.

See also https://github.com/dathere/qsv/wiki/Aggregation-and-Statistics#extsort

Usage:
    qsv extsort [options] [<input>] [<output>]
    qsv extsort --help

External sort option:
    -s, --select <arg>     Select a subset of columns to sort (CSV MODE).
                           Note that the outputs will remain at the full width of the CSV.
                           If --select is NOT set, extsort will work in LINE MODE, sorting
                           the input as a text file on a line-by-line basis.
    -R, --reverse          Reverse order
    --memory-limit <arg>   The memory budget for sorting each in-memory chunk. Input that
                           exceeds it is sorted in chunks spilled to the tmp-dir, then merged.
                           The budget is approximate - peak memory use is higher, as it
                           does not count sort scratch space, allocator overhead, or the
                           merge phase's read buffer (~1 MB per chunk).
                           If less than 50, this is a percentage of total memory.
                           If more than 50, this is the memory in MB to allocate, capped
                           at 90 percent of total memory.
                           [default: 20]
    --tmp-dir <arg>        The directory to use for externally sorting file segments.
                           [default: ./]
    -j, --jobs <arg>       The number of jobs to run in parallel.
                           When not set, the number of jobs is set to the
                           number of CPUs detected.

Common options:
                           CSV MODE ONLY:
    -d, --delimiter <arg>  The field delimiter for reading CSV data.
                           Must be a single character. (default: ,)

    -h, --help             Display this message
    -n, --no-headers       When set, the first row will not be interpreted
                           as headers and will be sorted with the rest
                           of the rows. Otherwise, the first row will always
                           appear as the header row in the output.
"#;

use std::{
    fs,
    io::{self, BufRead, Write, stdin, stdout},
    path,
};

use ext_sort::{
    ChunkBufferBuilder, ExternalChunk, ExternalSorter, ExternalSorterBuilder, RmpExternalChunk,
    buffer::mem::MemoryLimitedBufferBuilder,
};
use serde::Deserialize;

use crate::{
    CliResult,
    cmd::extdedup::calculate_memory_limit,
    config,
    config::{Config, Delimiter},
    select::{SelectColumns, Selection},
    util,
};

#[derive(Deserialize)]
struct Args {
    arg_input:         Option<String>,
    arg_output:        Option<String>,
    flag_select:       Option<SelectColumns>,
    flag_reverse:      bool,
    flag_delimiter:    Option<Delimiter>,
    flag_jobs:         Option<usize>,
    flag_memory_limit: Option<u64>,
    flag_tmp_dir:      Option<String>,
    flag_no_headers:   bool,
}

const RW_BUFFER_CAPACITY: usize = 1_000_000; // 1 MB

pub fn run(argv: &[&str]) -> CliResult<()> {
    let mut args: Args = util::get_args(USAGE, argv)?;
    // `-` means stdin, the same as no input
    if args.arg_input.as_deref() == Some("-") {
        args.arg_input = None;
    }

    // check if tmp dir exists
    let tmp_dir = match &args.flag_tmp_dir {
        Some(tmp_dir) => {
            if !path::Path::new(tmp_dir).exists() {
                return fail_clierror!("tmp-dir '{tmp_dir}' does not exist");
            }
            tmp_dir.to_string()
        },
        None => "./".to_string(),
    };

    // Set the memory buffer size for the external merge sort based on --memory-limit
    // and system capabilities. QSV_TEST_EXTSORT_BUFFER_BYTES lets tests force a
    // multi-chunk sort, which --memory-limit can't (its floor is 1% of RAM).
    let mem_limited_buffer_bytes = std::env::var("QSV_TEST_EXTSORT_BUFFER_BYTES")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|&bytes| bytes > 0)
        .unwrap_or_else(|| calculate_memory_limit(args.flag_memory_limit));
    log::info!("{mem_limited_buffer_bytes} bytes used for in memory mergesort buffer...");

    raise_open_file_limit();

    if args.flag_select.is_some() {
        sort_csv(
            &args,
            &build_sorter(&args, &tmp_dir, mem_limited_buffer_bytes)?,
        )
    } else {
        sort_lines(
            &args,
            &build_sorter(&args, &tmp_dir, mem_limited_buffer_bytes)?,
        )
    }
}

fn build_sorter<T, E>(
    args: &Args,
    tmp_dir: &str,
    mem_limited_buffer_bytes: u64,
) -> CliResult<ExternalSorter<T, E, MemoryLimitedBufferBuilder>>
where
    T: Send,
    E: std::error::Error,
    MemoryLimitedBufferBuilder: ChunkBufferBuilder<T>,
    RmpExternalChunk<T>: ExternalChunk<T>,
{
    // The budget is in bytes, so the buffer must be byte-limited (each item counts as
    // its inline size plus heap capacity) - an element-count limit would treat
    // "20% of RAM" as billions of lines and never spill.
    match ExternalSorterBuilder::new()
        .with_tmp_dir(path::Path::new(tmp_dir))
        .with_buffer(MemoryLimitedBufferBuilder::new(mem_limited_buffer_bytes))
        .with_rw_buf_size(RW_BUFFER_CAPACITY)
        .with_threads_number(util::njobs(args.flag_jobs))
        .build()
    {
        Ok(sorter) => Ok(sorter),
        Err(e) => fail_clierror!("cannot create external sorter: {e}"),
    }
}

/// A row's sort key: the selected fields, encoded so that comparing two keys as bytes gives
/// the same order as comparing the fields one by one, as `sort` does.
///
/// Each field ends with two NULs, which sort before anything a longer field could continue
/// with, so "Ann" comes before "Anna" and ("a", "z") before ("ab", "c"). A NUL in a field is
/// written as NUL 0xFF to keep it apart from the end marker.
fn sort_key(sel: &Selection, row: &csv::ByteRecord) -> Vec<u8> {
    let mut key = Vec::with_capacity(sel.select(row).map(|field| field.len() + 2).sum());
    for field in sel.select(row) {
        if field.contains(&0) {
            for &byte in field {
                key.push(byte);
                if byte == 0 {
                    key.push(0xFF);
                }
            }
        } else {
            key.extend_from_slice(field);
        }
        key.extend_from_slice(&[0, 0]);
    }
    key
}

/// The merge phase keeps one temp file open per spilled chunk, so a small --memory-limit
/// on a large input can exceed the default soft open-file limit (256 on macOS).
/// Best-effort: raise the soft limit to the hard limit.
fn raise_open_file_limit() {
    cfg_select! {
        unix => {
            // macOS rejects a soft RLIMIT_NOFILE above OPEN_MAX (<sys/syslimits.h>),
            // even when the hard limit is RLIM_INFINITY - see setrlimit(2).
            const MACOS_OPEN_MAX: libc::rlim_t = 10240;

            let mut rlim = libc::rlimit {
                rlim_cur: 0,
                rlim_max: 0,
            };
            // SAFETY: getrlimit/setrlimit only read or write the rlimit we pass them.
            if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &raw mut rlim) } != 0 {
                return;
            }
            let target = if cfg!(target_os = "macos") {
                rlim.rlim_max.min(MACOS_OPEN_MAX)
            } else {
                rlim.rlim_max
            };
            if rlim.rlim_cur < target {
                let prev = rlim.rlim_cur;
                rlim.rlim_cur = target;
                // SAFETY: see above.
                if unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &raw const rlim) } == 0 {
                    log::debug!("raised open-file soft limit from {prev} to {target}");
                } else {
                    log::debug!("could not raise open-file soft limit from {prev}");
                }
            }
        },
        _ => {},
    }
}

fn sort_csv(
    args: &Args,
    sorter: &ExternalSorter<(Vec<u8>, u64), csv::Error, MemoryLimitedBufferBuilder>,
) -> Result<(), crate::clitypes::CliError> {
    let rconfig = Config::new(args.arg_input.as_ref())
        .delimiter(args.flag_delimiter)
        .no_headers_flag(args.flag_no_headers)
        .select(args.flag_select.clone().unwrap());

    let mut idxfile = match rconfig.indexed() {
        Ok(Some(idx)) => idx,
        Ok(None) => {
            return fail_incorrectusage_clierror!("extsort CSV mode requires an index");
        },
        Err(e) => {
            return fail_clierror!("could not load index for extsort CSV mode: {e}");
        },
    };

    let mut input_rdr = rconfig.reader()?;

    let headers = input_rdr.byte_headers()?.clone();
    let sel = rconfig.selection(&headers)?;

    // stats-cache short-circuit (issue #2116). extsort CSV mode is byte-lexicographic
    // only, so we pass requested_numeric=false and for_extsort=true (the ASCII guard).
    // If a valid stats cache proves the single selected column is already in ascending
    // order, stream the input straight through instead of doing the full external merge
    // sort. --reverse is NOT short-circuited, as the cache only proves ascending order here.
    // Disable with QSV_STATSCACHE_MODE=none.
    if !args.flag_reverse
        && let Some(stats) = util::get_stats_records_readonly(
            args.arg_input.as_deref(),
            args.flag_no_headers,
            args.flag_delimiter,
        )
        && util::stats_cache_proves_ascending(&sel, &stats, false, true)
    {
        let mut wtr = Config::new(args.arg_output.as_ref()).writer()?;
        if !args.flag_no_headers {
            wtr.write_byte_record(&headers)?;
        }
        let mut rec = csv::ByteRecord::new();
        while input_rdr.read_byte_record(&mut rec)? {
            wtr.write_byte_record(&rec)?;
        }
        return Ok(wtr.flush()?);
    }

    // Sort (key, record position) pairs. Rows with equal keys keep their input order, also
    // with --reverse, as in `sort`.
    let keys = input_rdr.byte_records().map(|row| {
        row.map(|row| {
            // safety: the csv reader sets the position of every record it reads
            let position = row.position().unwrap().record();
            (sort_key(&sel, &row), position)
        })
    });

    let reverse_flag = args.flag_reverse;
    let compare = |a: &(Vec<u8>, u64), b: &(Vec<u8>, u64)| {
        if reverse_flag {
            b.0.cmp(&a.0).then(a.1.cmp(&b.1))
        } else {
            a.cmp(b)
        }
    };

    let sorted = match sorter.sort_by(keys, compare) {
        Ok(sorted) => sorted,
        Err(e) => {
            return fail!(format!("cannot do external sort: {e:?}"));
        },
    };

    // now write the sorted CSV file, using each position to seek the input file and
    // retrieve the record
    let mut sorted_csv_wtr = Config::new(args.arg_output.as_ref()).writer()?;

    // idx_position.record() is always a 0-based count of records read.
    // When headers are present, the header row is record 0, so the first data
    // record is 1; without headers, the first data record is 0. Subtract 1
    // only in the headered case to get the 0-based seek key for data records.
    let position_delta: u64 = u64::from(!args.flag_no_headers);
    if !args.flag_no_headers {
        // Write the header row if --no-headers is false
        sorted_csv_wtr.write_byte_record(&headers)?;
    }

    // amortize allocations
    let mut record_wrk = csv::ByteRecord::new();

    for item in sorted {
        let (_, position) = item.map_err(|e| {
            crate::clitypes::CliError::Other(format!("cannot read sorted item: {e}"))
        })?;

        idxfile.seek(position.saturating_sub(position_delta))?;
        idxfile.read_byte_record(&mut record_wrk)?;
        sorted_csv_wtr.write_byte_record(&record_wrk)?;
    }
    sorted_csv_wtr.flush()?;

    Ok(())
}

fn sort_lines(
    args: &Args,
    sorter: &ExternalSorter<String, io::Error, MemoryLimitedBufferBuilder>,
) -> Result<(), crate::clitypes::CliError> {
    let mut input_rdr: Box<dyn BufRead> = match &args.arg_input {
        Some(input_path) => {
            if input_path.to_lowercase().ends_with(".sz") {
                return fail_incorrectusage_clierror!(
                    "Input file cannot be a .sz file. Use 'qsv snappy decompress' first."
                );
            }
            let file = fs::File::open(input_path)?;
            Box::new(io::BufReader::with_capacity(
                config::DEFAULT_RDR_BUFFER_CAPACITY,
                file,
            ))
        },
        None => Box::new(stdin().lock()),
    };

    let mut output_wtr: Box<dyn Write> = match &args.arg_output {
        Some(output_path) => {
            if output_path.to_lowercase().ends_with(".sz") {
                return fail_clierror!(
                    "Output file cannot be a .sz file. Compress it after sorting with 'qsv snappy \
                     compress'."
                );
            }
            Box::new(io::BufWriter::with_capacity(
                RW_BUFFER_CAPACITY,
                fs::File::create(output_path)?,
            ))
        },
        None => Box::new(io::BufWriter::with_capacity(
            RW_BUFFER_CAPACITY,
            stdout().lock(),
        )),
    };

    let mut header = String::new();
    if !args.flag_no_headers {
        input_rdr.read_line(&mut header)?;
    }

    let reverse_flag = args.flag_reverse;
    let compare = |a: &String, b: &String| {
        if reverse_flag {
            a.cmp(b).reverse()
        } else {
            a.cmp(b)
        }
    };

    let sorted = match sorter.sort_by(input_rdr.lines(), compare) {
        Ok(sorted) => sorted,
        Err(e) => {
            return fail!(format!("cannot do external sort: {e:?}"));
        },
    };

    if !header.is_empty() {
        output_wtr.write_all(format!("{}\n", header.trim_end()).as_bytes())?;
    }

    for item in sorted {
        let item = item.map_err(|e| {
            crate::clitypes::CliError::Other(format!("cannot read sorted item: {e}"))
        })?;
        output_wtr.write_all(format!("{item}\n").as_bytes())?;
    }
    output_wtr.flush()?;
    Ok(())
}
