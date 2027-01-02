pub(crate) static USAGE: &str = r#"
Compute summary statistics & infers data types for each column in a CSV.

IMPORTANT: `stats` is heavily optimized for speed. It ASSUMES the CSV is well-formed & UTF-8 encoded.
This allows it to employ numerous performance optimizations (skip repetitive UTF-8 validation, skip
bounds checks, cache results, etc.) that may result in undefined behavior if the CSV is not well-formed.
All these optimizations are GUARANTEED to work with well-formed CSVs.
If you encounter problems generating stats, use `qsv validate` FIRST to confirm the CSV is valid.

NOTE: stats uses multiple threads with or without an index. For MAXIMUM PERFORMANCE on repeated
runs, create an index for the CSV first with 'qsv index' to enable chunked parallel processing.
Building an index takes about as long as one unindexed stats run, so it pays off when you run stats
(or other index-aware commands) on the same file more than once. To create one automatically when
the file is larger than a given size (in bytes), set the QSV_AUTOINDEX_SIZE environment variable.

Summary stats include sum, min/max/range, sort order/sortiness, min/max/sum/avg/stddev/variance/cv length,
mean, standard error of the mean (SEM), geometric mean, harmonic mean, stddev, variance, coefficient of
variation (CV), nullcount, n_negative, n_zero, n_positive, max_precision, sparsity,
Median Absolute Deviation (MAD), quartiles, lower/upper inner/outer fences, skewness, median,
cardinality/uniqueness ratio, mode/s & "antimode/s" & percentiles.

Note that some stats require loading the entire file into memory, so they must be enabled explicitly.

By default, the following "streaming" statistics are reported for *every* column:
  sum, min/max/range values, sort order/"sortiness", min/max/sum/avg/stddev/variance/cv length, mean, sem,
  geometric_mean, harmonic_mean,stddev, variance, cv, nullcount, n_negative, n_zero, n_positive,
  max_precision & sparsity.

The default set of statistics corresponds to ones that can be computed efficiently on a stream of data
(i.e., constant memory) and works with arbitrarily large CSVs.

The following additional "non-streaming, advanced" statistics require loading the entire file into memory:
cardinality/uniqueness ratio, modes/antimodes, median, MAD, quartiles and its related measures
(q1, q2, q3, IQR, lower/upper fences & skewness) and percentiles.

When computing "non-streaming" statistics, a memory-aware chunking algorithm is used to dynamically
calculate chunk size based on available memory & record sampling. This SHOULD help process arbitrarily
large "real-world" files by creating smaller chunks that fit in available memory.
However, there is still a chance that the command will run out of memory if the cardinality of
several columns is very high.

Chunk size is dynamically calculated based on the number of logical CPUs detected.
You can override this behavior by setting the QSV_STATS_CHUNK_MEMORY_MB environment variable
(set to 0 for dynamic sizing, or a positive number for a fixed memory limit per chunk,
or -1 for CPU-based chunking (1 chunk = records/number of CPUs)).

"Antimode" is the least frequently occurring non-zero value and is the opposite of mode.
It returns "*ALL" if all the values are unique (with --weight, if all the values are unique
AND have the same weight), and only returns a preview of the first
10 antimodes, truncating after 100 characters (configurable with QSV_ANTIMODES_LEN).

If you need all the antimode values of a column, run the `frequency` command with --limit set
to zero. The resulting frequency table will have all the "antimode" values.

Summary statistics for dates are also computed when --infer-dates is enabled, with DateTime
results in rfc3339 format and Date results in "yyyy-mm-dd" format in the UTC timezone.
Date range, stddev, variance, MAD & IQR are returned in days, not timestamp milliseconds.

Each column's data type is also inferred (NULL, Integer, String, Float, Date, DateTime and
Boolean with --infer-boolean option).
For String data types, it also determines if the column is all ASCII characters.
Unlike the sniff command, stats' data type inferences are GUARANTEED, as the entire file
is scanned, and not just sampled.

Note that the Date and DateTime data types are only inferred with the --infer-dates option
as its an expensive operation to match a date candidate against 19 possible date formats,
with each format, having several variants.

The date formats recognized and its sub-variants along with examples can be found at
https://github.com/dathere/qsv-dateparser?tab=readme-ov-file#accepted-date-formats.

Computing statistics on a large file can be made MUCH faster if you create an index for it
first with 'qsv index'. With an index, the file is split into chunks and each chunk is processed
in parallel. Without one, a single thread reads the file and, with 3 or more jobs, each batch of
rows is split by column across the other threads.

As stats is a central command in qsv, and can be expensive to compute, `stats` caches results
in <FILESTEM>.stats.csv & if the --stats-jsonl option is used, <FILESTEM>.stats.csv.data.jsonl
(e.g., qsv stats nyc311.csv will create nyc311.stats.csv; adding --stats-jsonl also creates
nyc311.stats.csv.data.jsonl).
The arguments used to generate the cached stats are saved in <FILESTEM>.stats.csv.json.

If stats have already been computed for the input file with similar arguments and the file
hasn't changed, the stats will be loaded from the cache instead of recomputing it.

These cached stats are not just for repeated stats runs. Other "smart" qsv commands (currently
`describegpt`, `extsort`, `frequency`, `joinp`, `moarstats`, `pivotp`, `pragmastat`, `profile`,
`sample`, `schema`, `scoresql`, `sortcheck`, `sqlp`, `synthesize`, `tojsonl`, `viz` & `writestat`)
use them to work smarter & faster. Most of them read the stats-jsonl file and create it on first
use, so later commands on the same file reuse it. To pre-populate it, first run
"qsv stats --cardinality --stats-jsonl <input>".
If the cached stats are not current (i.e., the input file is newer than the cached stats),
the cached stats will be ignored and recomputed.
If stats is not permitted to write the cache (e.g., the input is in a read-only directory),
it still returns its results, without a cache. It warns only when a cache was asked for or due.

Examples:

  # Compute "streaming" statistics for "nyc311.csv"
  qsv stats nyc311.csv

  # Compute all statistics for "nyc311.csv"
  qsv stats --everything nyc311.csv

  # Compute all statistics for "nyc311.tsv" (Tab-separated)
  qsv stats -E nyc311.tsv

  # Compute all stats for "nyc311.tsv", inferring dates using sniff to auto-detect date columns
  qsv stats -E --infer-dates nyc311.tsv

  # Compute all stats for "nyc311.tab", inferring dates only for columns
  #  with "_date" & "_dte" in the column names
  qsv stats -E --infer-dates --dates-whitelist _date,_dte nyc311.tab

  # Compute all stats, infer dates and boolean data types for "nyc311.ssv" file
  qsv stats -E --infer-dates --infer-boolean nyc311.ssv

  # In addition to basic "streaming" stats, also compute cardinality for "nyc311.csv"
  qsv stats --cardinality nyc311.csv

  # Prefer DMY format when inferring dates for the "nyc311.csv"
  qsv stats -E --infer-dates --prefer-dmy nyc311.csv

  # Infer data types only for the "nyc311.csv" file:
  qsv stats --typesonly nyc311.csv

  # Infer data types only, including boolean and date types for "nyc311.csv"
  $ qsv stats --typesonly --infer-boolean --infer-dates nyc311.csv

  # Create an index for "nyc311.csv" once, so later stats runs use chunked parallel processing:
  qsv index nyc311.csv

  # Compute all stats for the indexed "nyc311.csv" file:
  qsv stats -E nyc311.csv

For more examples, see https://github.com/dathere/qsv/tree/master/resources/test
See also https://github.com/dathere/qsv/wiki/Aggregation-and-Statistics#stats

If the polars feature is enabled, support additional tabular file formats and
compression formats:
  $ qsv stats data.parquet // Parquet
  $ qsv stats data.avro // Avro
  $ qsv stats data.jsonl // JSON Lines
  $ qsv stats data.json (will only work with a JSON Array)
  $ qsv stats data.csv.gz // Gzipped CSV
  $ qsv stats data.tab.zlib // Zlib-compressed Tab-separated
  $ qsv stats data.ssv.zst // Zstd-compressed Semicolon-separated

For more info, see https://github.com/dathere/qsv/blob/master/docs/STATS_DEFINITIONS.md

Usage:
    qsv stats [options] [<input>]
    qsv stats --help

stats options:
    -s, --select <arg>        Select a subset of columns to compute stats for.
                              See 'qsv select --help' for the format details.
                              This is provided here because piping 'qsv select'
                              into 'qsv stats' will prevent the use of indexing.
    -E, --everything          Compute all statistics available.
                              On large files, mode & cardinality tracking dominates
                              memory use. See --mode-cardinality-cap for how to bound it.
    --typesonly               Infer data types only and do not compute statistics.
                              Note that if you want to infer dates and boolean types, you'll
                              still need to use the --infer-dates & --infer-boolean options.

                              BOOLEAN INFERENCING:
    --infer-boolean           Infer boolean data type. This automatically enables
                              the --cardinality option. When a column's cardinality is 2,
                              and the 2 values' are in the true/false patterns specified
                              by --boolean-patterns, the data type is inferred as boolean.
    --boolean-patterns <arg>  Comma-separated list of boolean pattern pairs in the format
                              "true_pattern:false_pattern". Each pattern can be a string
                              of any length. The patterns are case-insensitive. If a pattern
                              ends with a "*", it is treated as a prefix. For example,
                              "t*:f*,y*:n*" will match "true", "truthy", "Truth" as boolean true
                              values so long as the corresponding false pattern (e.g. False, f, etc.)
                              is also matched & cardinality is 2. Ignored if --infer-boolean is false.
                              [default: 1:0,t*:f*,y*:n*]

    --mode                    Compute the mode/s & antimode/s. Multimodal-aware.
                              If there are multiple modes/antimodes, they are separated by the
                              QSV_STATS_SEPARATOR environment variable. If not set, the default
                              separator is "|".
                              Uses memory proportional to the cardinality of each column.
    --cardinality             Compute the cardinality and the uniqueness ratio.
                              This is automatically enabled if --infer-boolean is enabled.
                              https://en.wikipedia.org/wiki/Cardinality_(SQL_statements)
                              Uses memory proportional to the number of unique values in each column.
    --zero-padded-numeric     Add a "zero_padded_numeric" column that is "true" when a column's
                              leading/padding zeros would be lost if it were cast to a number.
                              Qualifies when the inferred type is String AND every non-null value is
                              numeric (an all-digit integer or a zero-padded decimal code), with at
                              least one carrying a leading zero — e.g. US zip codes, barcodes,
                              zero-padded IDs, and zero-padded decimal codes like 007.1, 05.10 (as in
                              ICD-9, Dewey Decimal & Harmonized System classification codes).
                              qsv keeps all of these as text to preserve their leading zeros, so they
                              are not mistakenly loaded/cast as integer/float. Note that ordinary
                              fractions (0.5) and pure trailing-zero codes (7.10) are not flagged.
                              The cell is empty when the column is not zero-padded numeric.
                              Automatically enabled with --everything.

                              NUMERIC & DATE/DATETIME STATS THAT REQUIRE IN-MEMORY SORTING:
                              The following statistics are only computed for numeric & date/datetime
                              columns & require loading & sorting ALL the selected columns' data
                              in memory FIRST before computing the statistics.

    --median                  Compute the median.
                              Loads & sorts all the selected columns' data in memory.
                              https://en.wikipedia.org/wiki/Median
    --mad                     Compute the median absolute deviation (MAD).
                              https://en.wikipedia.org/wiki/Median_absolute_deviation
    --quartiles               Compute the quartiles (using method 1), the IQR, the lower/upper,
                              inner/outer fences and skewness.
                              https://en.wikipedia.org/wiki/Quartile#Method_1
    --percentiles             Compute custom percentiles using the nearest rank method.
                              https://en.wikipedia.org/wiki/Percentile#The_nearest-rank_method
    --percentile-list <arg>   Comma-separated list of percentiles to compute.
                              For example, "5,10,40,60,90,95" will compute percentiles
                              5th, 10th, 40th, 60th, 90th, and 95th.
                              Multiple percentiles are separated by the QSV_STATS_SEPARATOR
                              environment variable. If not set, the default separator is "|".
                              It is ignored if --percentiles is not set.
                              Special values "deciles" and "quintiles" are automatically expanded
                              to "10,20,30,40,50,60,70,80,90" and "20,40,60,80" respectively.
                              [default: 5,10,40,60,90,95]
    --quantile-method <m>     Algorithm used to compute the median, quartiles and custom
                              percentiles. Choices:
                                exact  - load all values into memory and sort (current behavior).
                                         O(N) memory per numeric column, exact deterministic
                                         results.
                                approx - use t-digest (Apache DataSketches port, based on
                                         Dunning's MergingDigest). O(K) memory per numeric column
                                         (K~200 centroids), O(1) quantile reads. Approximate
                                         (~1% rank error, more accurate at the tails).
                                         With --weight, UDDSketch (Apache DataSketches)
                                         is used instead: bounded relative value error,
                                         ~250KB per numeric column, and identical results
                                         for any --jobs value on the same file. Weights
                                         are scaled to fit the median weight and the
                                         estimated total weight of a 10,000-row sample
                                         (the first rows, or rows spread over the whole
                                         file if it is indexed); weights too small for
                                         that scale are ignored with a warning, or
                                         fail the run if they are all of a column's
                                         weight.
                                         Restrictions:
                                           * --mad is disabled with a warning under approx.
                                           * Unweighted results may differ slightly across
                                             runs with different --jobs values.
                                           * Requires a little-endian target. Apache
                                             DataSketches does not support big-endian
                                             platforms (e.g., s390x); on those builds,
                                             this choice is rejected.
                              [default: exact]
    --cardinality-method <m>  Algorithm used to compute the --cardinality column. Choices:
                                exact  - track every unique value in a frequency map
                                         (current behavior). O(cardinality) memory per
                                         column. Subject to --mode-cardinality-cap, which
                                         emits the ">=<n>" sentinel on overflow.
                                approx - use HyperLogLog (Apache DataSketches port,
                                         lg_k=12). O(1) memory per column (~5KB),
                                         ~1.5% relative standard error.
                                         Notes:
                                           * --mode-cardinality-cap no longer affects the
                                             cardinality column under approx; the ">=<n>"
                                             sentinel is never emitted.
                                           * The cap STILL governs mode/antimode tracking
                                             (mode columns still emit "*HIGH_CARDINALITY"
                                             on overflow).
                                           * --infer-boolean forces exact (boolean
                                             inference needs cardinality == 2 exactness);
                                             a one-time warning is emitted.
                                           * When modes are computed (with --mode or
                                             with --everything) and no mode cardinality
                                             cap is set, the exact mode tracker counts every
                                             unique value, so that exact count is reported
                                             and no sketch is built. With a cap, the
                                             estimate is used only for columns whose
                                             tracker was dropped.
                                           * The estimate never exceeds the row count.
                                           * When the file is indexed, the estimate can
                                             differ slightly between --jobs values:
                                             parallel runs then merge one sketch per chunk,
                                             and the result can depend on how the rows were
                                             split. Runs with the same --jobs value normally
                                             match, but a large file can be split differently
                                             when available memory changes. Use --jobs 1 for
                                             a repeatable estimate. Without an index no
                                             sketches are merged, so the --jobs value makes
                                             no difference.
                                           * Requires a little-endian target. Apache
                                             DataSketches does not support big-endian
                                             platforms (e.g., s390x); on those builds,
                                             this choice is rejected.
                              [default: exact]
    --mode-cardinality-cap <n>  Bound mode-tracking memory on high-cardinality columns.
                              When > 0, if a column's mode tracker grows past <n> UNIQUE
                              values (true cardinality, for both unweighted and weighted
                              runs), qsv drops it and emits sentinel values instead of
                              exact modes and cardinality. The cap is a direct memory
                              bound on the tracker, which stores one entry per unique
                              value.
                              Sentinel output:
                                * mode columns: "*HIGH_CARDINALITY"
                                * cardinality column: ">=<n>" (the ">=" prefix DOES break
                                  downstream parsers expecting a plain integer; cap is
                                  opt-in only).
                              Under --cardinality-method approx, the cardinality column
                              ignores this cap (HLL gives an approximate estimate at
                              fixed memory, ~1.5% RSE) — only mode/antimode columns
                              are gated.
                              Useful on wide tables with many ID/UUID/timestamp columns
                              where tracking exact cardinality is wasted work.
                              For large files, a cap of 10000 combined with
                              "--cardinality-method approx" keeps an approximate
                              cardinality for capped columns. On a 1M-row, 44-column
                              file this cut --everything's peak memory by ~65% and
                              its runtime by half. Parallel runs warn when mode &
                              cardinality tracking may not fit in available memory.
                              [default: 0]

    --round <decimal_places>  Round statistics to <decimal_places>. Rounding is done following
                              Midpoint Nearest Even (aka "Bankers Rounding") rule.
                              https://docs.rs/rust_decimal/latest/rust_decimal/enum.RoundingStrategy.html
                              If set to the sentinel value 9999, no rounding is done.
                              For dates - range, stddev & IQR are rounded to 1e-5 day precision
                              (sub-second), with trailing zeros trimmed in the displayed output.
                              [default: 4]
    --nulls                   Include NULLs in the population size for computing
                              mean and standard deviation.
    --weight <column>         Compute weighted statistics using the specified column as weights.
                              The weight column must be numeric. When specified, all statistics
                              (mean, stddev, variance, median, quartiles, mode, etc.) will be
                              computed using weighted algorithms. The weight column is automatically
                              excluded from statistics computation. Missing or non-numeric weights
                              default to 1.0. Zero and negative weights are ignored and do not
                              contribute to the statistics. The output filename will be
                              <FILESTEM>.stats.weighted.csv to distinguish from unweighted statistics.

                              DATE INFERENCING:
    --infer-dates             Infer date/datetime data types. This is an expensive
                              option and should only be used when you know there
                              are date/datetime fields.
                              Also, if timezone is not specified in the data, it'll
                              be set to UTC.
    --dates-whitelist <list>  The comma-separated, case-insensitive patterns to look for when
                              shortlisting fields for date inferencing.
                              i.e. if the field's name has any of these patterns,
                              it is shortlisted for date inferencing.

                              Special values:
                              * "all" - inspect ALL fields for date/datetime types
                              * "sniff" - use `qsv sniff` to auto-detect date/datetime columns

                              Note that false positive date matches WILL most likely occur
                              when using "all" as unix epoch timestamps are just numbers.
                              Be sure to only use "all" if you know ALL the columns you're
                              inspecting are dates, boolean or string fields.

                              To avoid false positives, preprocess the file first
                              with the `datefmt` command to convert unix epoch timestamp
                              columns to RFC3339 format.

                              When set to "sniff", we do two-stage date inferencing.
                              First running sniff on the input file and then second,
                              only inferring dates for the columns that sniff identifies
                              as date/datetime candidates.
                              This is much faster than "all", and more convenient than
                              manually specifying patterns in the whitelist.
                              [default: sniff]
    --prefer-dmy              Parse dates in dmy format. Otherwise, use mdy format.
                              Ignored if --infer-dates is false.

    --force                   Force recomputing stats even if valid precomputed stats
                              cache exists.
    -j, --jobs <arg>          The number of jobs to run in parallel.
                              With an index, the file is split into chunks, and
                              a file handle is opened for each job. Without an
                              index, 3 or more jobs split each batch of rows by
                              column; with 1 or 2 jobs, one thread computes the stats.
                              When not set, the number of jobs is set to the
                              number of CPUs detected.
    --stats-jsonl             Also write the stats in JSONL format.
                              If set, the stats will be written to <FILESTEM>.stats.csv.data.jsonl.
                              Note that this option used internally by other qsv "smart" commands (see
                              https://github.com/dathere/qsv/blob/master/docs/PERFORMANCE.md#stats-cache)
                              to load cached stats to make them work smarter & faster.
                              You can preemptively create the stats-jsonl file by using this option
                              BEFORE running "smart" commands and they will automatically use it.
    --jsonl                   Emit the stats to stdout as JSON Lines (NDJSON) - one JSON object
                              per column - instead of CSV. This is the same per-column shape
                              the --stats-jsonl sidecar file uses, but streamed to stdout.
                              Respects --output (the NDJSON is written to the file instead).
                              Cannot be combined with --stats-jsonl or --pretty-json.
    --pretty-json             Like --jsonl, but emit a single pretty-printed JSON array of the
                              per-column objects instead of newline-delimited objects.
                              Cannot be combined with --stats-jsonl or --jsonl.
 -c, --cache-threshold <arg>  Controls the creation of stats cache files.
                                * when greater than 1, the threshold in milliseconds before caching
                                  stats results. If a stats run takes longer than this threshold,
                                  the stats results will be cached.
                                * 0 to suppress caching.
                                * 1 to force caching.
                                * DEPRECATED: a negative number to automatically create an index
                                  when the input file size is at least abs(arg) bytes.
                                  If the negative number ends with 5, it will delete the index
                                  file and the stats cache file after the stats run. Otherwise,
                                  the index file and the cache files are kept.
                                  Building the index usually costs more than it saves on a
                                  single run. Use 'qsv index' or QSV_AUTOINDEX_SIZE instead.
                                  Neither deletes the index afterwards. To replace the
                                  "ends with 5" cleanup, also pass --cache-threshold 0 so
                                  the stats cache is deleted after the run, and delete
                                  the .idx file.
                                  Negative values will be removed in a future release.
                              [default: 5000]
    --vis-whitespace          Visualize whitespace characters in the output.
                              See https://github.com/dathere/qsv/wiki/Aggregation-and-Statistics#whitespace-markers
                              for the list of whitespace markers.

Common options:
    -h, --help             Display this message
    -o, --output <file>    Write output to <file> instead of stdout.
    -n, --no-headers       When set, the first row will NOT be interpreted
                           as column names. i.e., They will be included
                           in statistics.
    -d, --delimiter <arg>  The field delimiter for READING CSV data.
                           Must be a single character. (default: ,)
    --flexible             Allow records with a varying number of fields.
                           Without this, a "ragged" record (one with more or
                           fewer fields than the header) is an error. With it,
                           extra fields are ignored and a SHORT record
                           contributes no value at all for its missing
                           columns (not even a null), so those columns are computed
                           over fewer observations. Note that field selection
                           stops at the first missing column, so an
                           out-of-order selection (e.g. `3,1`) makes a short
                           record skip columns that ARE present.
    --quote <arg>          The quote character for READING CSV data. When
                           this, --escape or --no-quoting is set to other
                           than its default, an index is not used, so the
                           file is not split into chunks computed in
                           parallel: slower on a large file. [default: "]
    --escape <arg>         The escape character for READING CSV data, for data
                           that escapes quotes as \" instead of "". When not
                           set, quotes are escaped by doubling them.
    --no-quoting           Read quote characters as ordinary data.
    --memcheck             Use CONSERVATIVE heuristics for the in-memory load
                           check (file size vs. available + free_swap × platform
                           factor − headroom), instead of the default NORMAL
                           check (file size vs. total memory − headroom). The
                           CONSERVATIVE check is stricter and trips OOM far
                           more readily. Ignored when computing default,
                           streaming statistics. (See also: QSV_MEMORY_CHECK
                           env var, equivalent to passing --memcheck.)
                           Independently of this flag, the in-memory load
                           check runs whenever stats takes the non-parallel
                           path with non-streaming columns. On OOM (in either
                           NORMAL or CONSERVATIVE mode), qsv auto-creates an
                           index when no index exists (skipped for
                           non-default quoting) AND
                           switches to approx quantile + approx cardinality
                           methods (DataSketches t-digest and HyperLogLog)
                           where compatible. The sketch fallback can also
                           fire when an index is already present and the OOM
                           still trips (e.g., when jobs is pinned to 1 on a
                           pre-indexed file). A wwarn is emitted listing the
                           auto-enabled estimators.
                           When modes are computed (with --mode or with the
                           everything option) and no mode cardinality cap is
                           set, approx cardinality is NOT auto-enabled: the exact
                           mode table is kept either way, so it would save
                           nothing. A wwarn suggests --mode-cardinality-cap,
                           which is what bounds that table.
"#;

/*
DEVELOPER NOTE: stats is heavily optimized and is a central command in qsv.

It was the primary reason I created the qsv fork as I needed to do GUARANTEED data type
inferencing & to compile smart Data Dictionaries in the most performant way possible
for Datapusher+ (https://github.com/dathere/datapusher-plus).

It underpins the `schema` command, which derives a JSON Schema from a CSV's summary
statistics. That generated schema is then consumed by the `validate` command to
validate complex CSVs at hundreds of thousands of records/sec.

Its type inferences are also used by the "smart" commands (see
https://github.com/dathere/qsv/blob/master/docs/PERFORMANCE.md#stats-cache)
to make them work smarter & faster.

To safeguard against undefined behavior, `stats` is the most extensively tested command,
with ~680 tests. It also employs numerous performance optimizations (skip repetitive UTF-8
validation, skip bounds checks, cache results, etc.) that may result in undefined behavior
if the CSV is not well-formed. See "safety:" comments in the code for more details.
*/

use core::hint::cold_path;
use std::{
    fmt, fs,
    io::{self, BufRead, Seek, Write},
    iter::repeat_n,
    path::{Path, PathBuf},
    str,
    sync::{Arc, OnceLock},
};

use blake3;
use crossbeam_channel;
use foldhash::{HashMap, HashMapExt};
use phf::phf_map;
use qsv_dateparser::parse_with_preference;
use rayon::{
    iter::{IndexedParallelIterator, IntoParallelRefMutIterator, ParallelIterator},
    slice::ParallelSliceMut,
};
use serde::{Deserialize, Serialize};
// Use serde_json on big-endian platforms (e.g. s390x) due to simd_json endianness issues
#[cfg(target_endian = "little")]
use simd_json::{OwnedValue, prelude::ValueAsScalar, prelude::ValueObjectAccess};
use smallvec::SmallVec;
use stats::{Commute, Frequencies, MinMax, OnlineStats, Unsorted};
use tempfile::Builder as TempFileBuilder;
use threadpool::ThreadPool;

use self::FieldType::{TDate, TDateTime, TFloat, TInteger, TNull, TString};
use crate::{
    CliError, CliResult,
    config::{Config, Delimiter, get_delim_by_extension},
    select::{SelectColumns, Selection},
    util,
};

#[allow(clippy::unsafe_derive_deserialize)]
#[derive(Clone, Deserialize)]
pub struct Args {
    pub arg_input:                 Option<String>,
    pub flag_select:               SelectColumns,
    pub flag_everything:           bool,
    pub flag_typesonly:            bool,
    pub flag_infer_boolean:        bool,
    pub flag_boolean_patterns:     String,
    pub flag_mode:                 bool,
    pub flag_cardinality:          bool,
    pub flag_zero_padded_numeric:  bool,
    pub flag_median:               bool,
    pub flag_mad:                  bool,
    pub flag_quartiles:            bool,
    pub flag_percentiles:          bool,
    pub flag_percentile_list:      String,
    pub flag_quantile_method:      String,
    pub flag_cardinality_method:   String,
    pub flag_mode_cardinality_cap: u64,
    pub flag_round:                u32,
    pub flag_nulls:                bool,
    pub flag_infer_dates:          bool,
    pub flag_dates_whitelist:      String,
    pub flag_prefer_dmy:           bool,
    pub flag_force:                bool,
    pub flag_jobs:                 Option<usize>,
    pub flag_stats_jsonl:          bool,
    pub flag_jsonl:                bool,
    pub flag_pretty_json:          bool,
    pub flag_cache_threshold:      isize,
    pub flag_output:               Option<String>,
    pub flag_no_headers:           bool,
    pub flag_delimiter:            Option<Delimiter>,
    pub flag_flexible:             bool,
    pub flag_quote:                Delimiter,
    pub flag_escape:               Option<Delimiter>,
    pub flag_no_quoting:           bool,
    pub flag_memcheck:             bool,
    pub flag_vis_whitespace:       bool,
    pub flag_weight:               Option<String>,
}

// this struct is used to serialize/deserialize the stats to
// the "".stats.csv.json" file which we check to see
// if we can skip recomputing stats.
#[derive(Clone, Serialize, Deserialize, PartialEq, Default)]
struct StatsArgs {
    arg_input: String,
    flag_select: String,
    flag_everything: bool,
    flag_typesonly: bool,
    flag_infer_boolean: bool,
    flag_mode: bool,
    flag_cardinality: bool,
    #[serde(default)]
    flag_zero_padded_numeric: bool,
    flag_median: bool,
    flag_mad: bool,
    flag_quartiles: bool,
    flag_percentiles: bool,
    flag_percentile_list: String,
    flag_quantile_method: String,
    flag_cardinality_method: String,
    flag_mode_cardinality_cap: u64,
    flag_round: u32,
    flag_nulls: bool,
    flag_infer_dates: bool,
    flag_dates_whitelist: String,
    // the original, unresolved --dates-whitelist value (e.g. "sniff") that produced
    // flag_dates_whitelist. Lets a future "sniff" run on an unchanged file reuse the
    // sniff-resolved whitelist from this cache instead of re-sniffing. Excluded from the
    // cache-validity comparison (zeroed before comparing).
    #[serde(default)]
    flag_dates_whitelist_raw: String,
    flag_prefer_dmy: bool,
    flag_no_headers: bool,
    flag_delimiter: String,
    // serde(default) so a cache written before --flexible existed still deserializes.
    // Part of the cache-validity comparison: a --flexible run must not reuse a strict
    // run's stats (or vice versa) since raggedness changes the counts.
    #[serde(default)]
    flag_flexible: bool,
    // the quoting the input was READ with: another quote/escape character splits the same
    // bytes into other fields. Defaults match the flags' defaults, so a cache written before
    // these fields existed still matches a run with the default quoting.
    #[serde(default = "default_stats_quote")]
    flag_quote: String,
    #[serde(default)]
    flag_escape: String,
    #[serde(default)]
    flag_no_quoting: bool,
    // the preamble rows QSV_SNIFF_PREAMBLE skipped: stats computed past them describe other
    // rows (and another header) than stats of the file as stored. serde(default) so an older
    // cache reads as 0 and still matches runs without the env var.
    #[serde(default)]
    preamble_rows: u64,
    // the separator joining multi-value cells (modes, antimodes, percentiles), from
    // QSV_STATS_SEPARATOR: a cache rendered with another separator is another output. The
    // default keeps a cache written before this field existed matching runs without the env var.
    #[serde(default = "default_stats_separator")]
    stats_separator: String,
    // the comment character the input was READ with, from QSV_COMMENT_CHAR: it decides which rows
    // are skipped. Empty when unset. A cache without this field may have been read with one, so
    // it never matches: stats must refuse what util::stats_cache_parsing_opts_match refuses, or
    // the consumers would keep rejecting a cache that stats keeps.
    #[serde(default = "unrecorded_comment_char")]
    comment_char: String,
    flag_output_snappy: bool,
    canonical_input_path: String,
    canonical_stats_path: String,
    record_count: u64,
    date_generated: String,
    compute_duration_ms: u64,
    qsv_version: String,
    flag_weight: String,
    flag_boolean_patterns: String,
    flag_vis_whitespace: bool,
    field_count: u64,
    filesize_bytes: u64,
    hash: FileHash,
}

fn default_stats_quote() -> String {
    "\"".to_string()
}

fn unrecorded_comment_char() -> String {
    UNRECORDED_COMMENT_CHAR.to_string()
}

fn default_stats_separator() -> String {
    DEFAULT_STATS_SEPARATOR.to_string()
}

/// The separator for multi-value cells: `QSV_STATS_SEPARATOR`, or the default when unset.
pub(crate) fn stats_separator_from_env() -> String {
    std::env::var("QSV_STATS_SEPARATOR").unwrap_or_else(|_| default_stats_separator())
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Default)]
struct FileHash {
    #[serde(rename = "BLAKE3", skip_serializing_if = "String::is_empty")]
    blake3: String,
}

#[cfg(target_endian = "little")]
impl StatsArgs {
    // this is for deserializing the stats.csv.jsonl file
    // we use .get() instead of [] indexing to avoid panics on missing keys
    // (e.g. when reading older cache files that don't have newer fields like flag_weight)
    fn from_owned_value(value: &OwnedValue) -> Result<Self, Box<dyn std::error::Error>> {
        // helper closures for safe access - returns default if key is missing
        let get_str = |key: &str| -> String {
            value
                .get(key)
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string()
        };
        let get_str_or = |key: &str, default: &str| -> String {
            value
                .get(key)
                .and_then(|v| v.as_str())
                .unwrap_or(default)
                .to_string()
        };
        let get_bool = |key: &str| -> bool {
            value
                .get(key)
                .and_then(simd_json::prelude::ValueAsScalar::as_bool)
                .unwrap_or_default()
        };
        let get_u64 = |key: &str| -> u64 {
            value
                .get(key)
                .and_then(simd_json::prelude::ValueAsScalar::as_u64)
                .unwrap_or_default()
        };
        let get_hash = || -> FileHash {
            value.get("hash").map_or_default(|h| FileHash {
                blake3: h
                    .get("BLAKE3")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
            })
        };

        Ok(Self {
            arg_input: get_str("arg_input"),
            flag_select: get_str("flag_select"),
            flag_everything: get_bool("flag_everything"),
            flag_typesonly: get_bool("flag_typesonly"),
            flag_infer_boolean: get_bool("flag_infer_boolean"),
            flag_mode: get_bool("flag_mode"),
            flag_cardinality: get_bool("flag_cardinality"),
            flag_zero_padded_numeric: get_bool("flag_zero_padded_numeric"),
            flag_median: get_bool("flag_median"),
            flag_mad: get_bool("flag_mad"),
            flag_quartiles: get_bool("flag_quartiles"),
            flag_percentiles: get_bool("flag_percentiles"),
            flag_percentile_list: get_str_or("flag_percentile_list", "5,10,40,60,90,95"),
            flag_quantile_method: get_str_or("flag_quantile_method", "exact"),
            flag_cardinality_method: get_str_or("flag_cardinality_method", "exact"),
            flag_mode_cardinality_cap: get_u64("flag_mode_cardinality_cap"),
            flag_round: get_u64("flag_round") as u32,
            flag_nulls: get_bool("flag_nulls"),
            flag_infer_dates: get_bool("flag_infer_dates"),
            flag_dates_whitelist: get_str("flag_dates_whitelist"),
            flag_dates_whitelist_raw: get_str("flag_dates_whitelist_raw"),
            flag_prefer_dmy: get_bool("flag_prefer_dmy"),
            flag_no_headers: get_bool("flag_no_headers"),
            flag_delimiter: get_str("flag_delimiter"),
            flag_flexible: get_bool("flag_flexible"),
            flag_quote: get_str_or("flag_quote", "\""),
            flag_escape: get_str("flag_escape"),
            flag_no_quoting: get_bool("flag_no_quoting"),
            preamble_rows: get_u64("preamble_rows"),
            stats_separator: get_str_or("stats_separator", DEFAULT_STATS_SEPARATOR),
            comment_char: get_str_or("comment_char", UNRECORDED_COMMENT_CHAR),
            flag_output_snappy: get_bool("flag_output_snappy"),
            canonical_input_path: get_str("canonical_input_path"),
            canonical_stats_path: get_str("canonical_stats_path"),
            record_count: get_u64("record_count"),
            date_generated: get_str("date_generated"),
            compute_duration_ms: get_u64("compute_duration_ms"),
            qsv_version: get_str("qsv_version"),
            flag_weight: get_str("flag_weight"),
            flag_boolean_patterns: get_str("flag_boolean_patterns"),
            flag_vis_whitespace: get_bool("flag_vis_whitespace"),
            field_count: get_u64("field_count"),
            filesize_bytes: get_u64("filesize_bytes"),
            hash: get_hash(),
        })
    }
}

/// Deserialize an optional float stat that some caches carry as a JSON number and others as a JSON
/// string. `csv_to_jsonl` emits every column missing from `STATSDATA_TYPES_MAP` as a string, so a
/// moarstats column added to the map later stays a string in every older `.data.jsonl` — and those
/// files still pass mtime validation. A strict `f64` would fail the WHOLE record on them. A string
/// that does not parse to a finite number (including the empty cell) reads as `None`.
fn de_lenient_f64<'de, D>(deserializer: D) -> Result<Option<f64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct LenientF64Visitor;

    impl<'de> serde::de::Visitor<'de> for LenientF64Visitor {
        type Value = Option<f64>;

        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("a number, a numeric string, or null")
        }

        fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
            Ok(v.trim().parse::<f64>().ok().filter(|f| f.is_finite()))
        }

        fn visit_f64<E: serde::de::Error>(self, v: f64) -> Result<Self::Value, E> {
            Ok(Some(v).filter(|f| f.is_finite()))
        }

        #[allow(clippy::cast_precision_loss)]
        fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<Self::Value, E> {
            Ok(Some(v as f64))
        }

        #[allow(clippy::cast_precision_loss)]
        fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<Self::Value, E> {
            Ok(Some(v as f64))
        }

        fn visit_unit<E: serde::de::Error>(self) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_none<E: serde::de::Error>(self) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_some<D2>(self, deserializer: D2) -> Result<Self::Value, D2::Error>
        where
            D2: serde::Deserializer<'de>,
        {
            deserializer.deserialize_any(LenientF64Visitor)
        }
    }

    deserializer.deserialize_any(LenientF64Visitor)
}

/// Deserialize a stat cell that is a JSON number in some caches and a JSON string in others.
///
/// `mean`, `q1`, `q2_median`, `q3` and the four fences are type-dependent RENDERINGS, exactly
/// like `min`/`max`/`median`/`percentiles`: a numeric column carries a number, a Date/DateTime
/// column carries an RFC3339 string. They are stored as the verbatim rendering and read as a
/// number through the `*_f64()` accessors.
///
/// Accepting BOTH shapes is what keeps this from discarding caches: every `.data.jsonl` written
/// before this fix carries a JSON number for these keys (the corrupt `0.0` for date columns), and
/// those files stay on disk and still pass mtime validation after an upgrade. Rejecting them would
/// silently regenerate every stats cache once - or forever, for a consumer that regenerates on a
/// failed deserialize.
fn de_stat_rendering<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct StatRenderingVisitor;

    impl<'de> serde::de::Visitor<'de> for StatRenderingVisitor {
        type Value = Option<String>;

        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("a number, a string, or null")
        }

        fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
            Ok(Some(v.to_owned()))
        }

        fn visit_f64<E: serde::de::Error>(self, v: f64) -> Result<Self::Value, E> {
            Ok(Some(v.to_string()))
        }

        fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<Self::Value, E> {
            Ok(Some(v.to_string()))
        }

        fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<Self::Value, E> {
            Ok(Some(v.to_string()))
        }

        fn visit_unit<E: serde::de::Error>(self) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_none<E: serde::de::Error>(self) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_some<D2>(self, deserializer: D2) -> Result<Self::Value, D2::Error>
        where
            D2: serde::Deserializer<'de>,
        {
            deserializer.deserialize_any(StatRenderingVisitor)
        }
    }

    deserializer.deserialize_any(StatRenderingVisitor)
}

/// Serialize a stat RENDERING as a JSON NUMBER when it reads as one, and as a string otherwise.
///
/// `StatsData` is not only deserialized from the cache - `profile`'s `build_dpps` serializes it
/// straight back out with `serde_json::to_value`, and those values reach the DCAT-US v3 /
/// Croissant / csvw projections. The derived `Serialize` for an `Option<String>` field would emit
/// a numeric column's mean as `"42.5"` instead of `42.5`, changing published profile output. This
/// keeps the numeric case byte-identical to when these fields were `Option<f64>`, while a Date /
/// `DateTime` column's RFC3339 rendering (which cannot parse as f64) still goes out as a string.
///
/// Non-finite is deliberately serialized as a STRING rather than a number: JSON has no NaN or
/// infinity literal, and `serialize_f64` would emit bare `NaN`, which is invalid JSON.
fn ser_stat_rendering<S>(rendering: &Option<String>, serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    match rendering {
        None => serializer.serialize_none(),
        Some(r) => match r.parse::<f64>() {
            Ok(n) if n.is_finite() => serializer.serialize_f64(n),
            _ => serializer.serialize_str(r),
        },
    }
}

/// Parse a stat RENDERING as an f64, or `None` when it is not a number (a Date/DateTime
/// column's `mean`/quartiles/fences render as RFC3339 strings). Uses `str::parse` rather than
/// a partial parser on purpose: a prefix parse would turn "2020-01-15" into 2020.
///
/// `field_type` gates the whole thing: a cache written BEFORE the rendering fix stores the
/// coerced `0.0` for a Date/DateTime column, which would otherwise parse cleanly and hand a
/// consumer the same fabricated zero this fix exists to remove. Such caches stay on disk and
/// still pass mtime validation after an upgrade, so the read side has to refuse them rather than
/// wait for a regeneration that may never come. A date column has no numeric quartile, whatever
/// the cache claims.
#[inline]
#[cfg(any(
    feature = "luau",
    all(feature = "viz", feature = "feature_capable"),
    test
))]
fn stat_rendering_f64(rendering: Option<&String>, field_type: &str) -> Option<f64> {
    if matches!(field_type, "Date" | "DateTime") {
        return None;
    }
    rendering.and_then(|s| s.parse::<f64>().ok())
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Default, Debug)]
pub struct StatsData {
    // NOT dead code, even though the writer now always emits `field`: stats caches
    // written by qsv 22.0.1 and earlier dropped the `field` key entirely for a column
    // whose name is empty (issue #4410), and those caches stay on disk and still pass
    // mtime validation after an upgrade. This default is their migration path - keep it
    // until such caches can no longer plausibly be in circulation. The key was dropped
    // precisely because the value was empty, so "" reconstructs the original name exactly.
    #[serde(default)]
    pub field: String,
    // type is a reserved keyword in Rust
    // so we escape it as r#type
    // we need to do this for serde to work
    pub r#type: String,
    #[serde(default)]
    pub is_ascii: bool,
    // lenient: an integer sum that overflows/underflows i64 renders as the *OVERFLOW* /
    // *UNDERFLOW* sentinel, which a strict f64 rejected - failing the WHOLE record, so
    // `schema` and `tojsonl` could not load the stats cache.
    #[serde(default, deserialize_with = "de_lenient_f64")]
    pub sum: Option<f64>,
    pub min: Option<String>,
    pub max: Option<String>,
    pub range: Option<f64>,
    pub sort_order: Option<String>,
    // emitted by stats_headers() and typed in STATSDATA_TYPES_MAP, but was missing from this
    // struct - so serde silently dropped it on every get_stats_records() deserialize and the
    // value, though present in the .data.jsonl cache, was unreachable to every consumer.
    #[serde(default)]
    pub sortiness: Option<f64>,
    pub min_length: Option<usize>,
    pub max_length: Option<usize>,
    pub sum_length: Option<usize>,
    pub avg_length: Option<f64>,
    pub stddev_length: Option<f64>,
    pub variance_length: Option<f64>,
    pub cv_length: Option<f64>,
    // String, like `min`/`max`/`median`: for a Date/DateTime column stats_to_records() emits
    // an RFC3339 rendering here (e.g. "2010-12-06"), and typing it Float made the JSON
    // conversion coerce that to 0.0. Read it as a number via `mean_f64()`.
    #[serde(
        default,
        deserialize_with = "de_stat_rendering",
        serialize_with = "ser_stat_rendering"
    )]
    pub mean: Option<String>,
    pub sem: Option<f64>,
    // same drift as `sortiness` above: emitted and typed, but absent here
    #[serde(default)]
    pub geometric_mean: Option<f64>,
    #[serde(default)]
    pub harmonic_mean: Option<f64>,
    pub stddev: Option<f64>,
    pub variance: Option<f64>,
    pub cv: Option<f64>,
    pub nullcount: u64,
    pub n_negative: Option<u64>,
    pub n_zero: Option<u64>,
    pub n_positive: Option<u64>,
    pub max_precision: Option<u32>,
    pub sparsity: Option<f64>,
    // `stats --median` (without --quartiles/--everything) emits a `median` column that is
    // NOT the same key as `q2_median`. It was absent from both this struct and
    // STATSDATA_TYPES_MAP, so serde silently dropped it - the same drift that hid
    // sortiness/geometric_mean/harmonic_mean/percentiles.
    //
    // Deliberately its OWN field rather than a serde alias onto q2_median:
    // stats_satisfy_mode() infers quartile availability from `q2_median.is_some()`, so
    // aliasing would make a --median-only cache (no q1/q3) falsely satisfy ProfileSchema.
    #[serde(default)]
    pub median: Option<String>,
    // `mad` and `iqr` are NOT renderings and deliberately stay f64: for a Date/DateTime column
    // they are a COUNT OF DAYS (e.g. 259, 9884), not a date. Retyping them as String would
    // corrupt them in the opposite direction - verified empirically across
    // String/Boolean/NULL/Integer/Float/Date/DateTime columns.
    pub mad: Option<f64>,
    // The four fences and the three quartiles are POSITIONAL, so they render in the column's
    // own units: a number for a numeric column, RFC3339 for a Date/DateTime one. Same treatment
    // as `mean` above; read them as numbers via the `*_f64()` accessors.
    #[serde(
        default,
        deserialize_with = "de_stat_rendering",
        serialize_with = "ser_stat_rendering"
    )]
    pub lower_outer_fence: Option<String>,
    #[serde(
        default,
        deserialize_with = "de_stat_rendering",
        serialize_with = "ser_stat_rendering"
    )]
    pub lower_inner_fence: Option<String>,
    #[serde(
        default,
        deserialize_with = "de_stat_rendering",
        serialize_with = "ser_stat_rendering"
    )]
    pub q1: Option<String>,
    #[serde(
        default,
        deserialize_with = "de_stat_rendering",
        serialize_with = "ser_stat_rendering"
    )]
    pub q2_median: Option<String>,
    #[serde(
        default,
        deserialize_with = "de_stat_rendering",
        serialize_with = "ser_stat_rendering"
    )]
    pub q3: Option<String>,
    pub iqr: Option<f64>,
    #[serde(
        default,
        deserialize_with = "de_stat_rendering",
        serialize_with = "ser_stat_rendering"
    )]
    pub upper_inner_fence: Option<String>,
    #[serde(
        default,
        deserialize_with = "de_stat_rendering",
        serialize_with = "ser_stat_rendering"
    )]
    pub upper_outer_fence: Option<String>,
    pub skewness: Option<f64>,
    pub cardinality: u64,
    pub uniqueness_ratio: Option<f64>,
    pub mode: Option<String>,
    pub mode_count: Option<u64>,
    pub mode_occurrences: Option<u64>,
    pub antimode: Option<String>,
    pub antimode_count: Option<u64>,
    pub antimode_occurrences: Option<u64>,
    // `percentiles` was absent from BOTH this struct and STATSDATA_TYPES_MAP. It is a
    // pipe-separated rendering (e.g. "5: 249|10: 499|..."), so String is the correct type -
    // which is also what the map's unmapped-column fallback already produced, making the map
    // entry a no-op for serialization and this a read-side fix only.
    #[serde(default)]
    pub percentiles: Option<String>,
    // `Some(true)` when the column is a zero-padded numeric code (zip/FIPS/ICD-9 style — see
    // the `--zero-padded-numeric` flag); `None` otherwise (the stats CSV emits an empty cell
    // for non-flagged columns, which the jsonl conversion drops entirely, and older caches
    // never carried the column at all).
    #[serde(default)]
    pub zero_padded_numeric: Option<bool>,
    // moarstats fields (populated when moarstats has been run)
    #[serde(default)]
    pub kurtosis: Option<f64>,
    #[serde(default)]
    pub bimodality_coefficient: Option<f64>,
    #[serde(default)]
    pub pearson_skewness: Option<f64>,
    #[serde(default)]
    pub gini_coefficient: Option<f64>,
    #[serde(default)]
    pub quartile_coefficient_dispersion: Option<f64>,
    #[serde(default)]
    pub outliers_percentage: Option<f64>,
    #[serde(default)]
    pub outlier_impact_ratio: Option<f64>,
    #[serde(default)]
    pub mad_stddev_ratio: Option<f64>,
    #[serde(default)]
    pub median_mean_ratio: Option<f64>,
    #[serde(default)]
    pub normalized_entropy: Option<f64>,
    // moarstats `--advanced` moment skewness (adjusted Fisher-Pearson G1). Lenient: caches written
    // before it joined `STATSDATA_TYPES_MAP` carry it as a JSON STRING.
    #[serde(default, deserialize_with = "de_lenient_f64")]
    pub moment_skewness: Option<f64>,
    // moarstats `--advanced` file-order lag-1 autocorrelation and Nigrini's Benford MAD. Lenient
    // for the same reason as `moment_skewness`: older caches carry them as JSON STRINGS.
    #[serde(default, deserialize_with = "de_lenient_f64")]
    pub lag1_autocorrelation: Option<f64>,
    #[serde(default, deserialize_with = "de_lenient_f64")]
    pub benford_mad: Option<f64>,
}

impl StatsData {
    /// Drop the fabricated zeros a PRE-FIX cache carries for a Date/DateTime column.
    ///
    /// Caches written before date renderings stopped being coerced store `0.0` for `mean`, the
    /// quartiles and the fences on a date row. They stay on disk and still pass mtime validation
    /// after an upgrade, so every consumer has to defend against them. `*_f64()` does that on the
    /// read side, but `StatsData` is also serialized straight back out by `profile`'s
    /// `build_dpps`, which would re-emit the zero into published DCAT-US v3 / Croissant output
    /// (roborev 4328). Normalizing once at load makes every consumer agree.
    ///
    /// Only a rendering that reads as a NUMBER on a date row is dropped - a genuine RFC3339
    /// rendering is untouched, so this is a no-op for any cache written after the fix.
    pub fn normalize_stale_date_renderings(&mut self) {
        if !matches!(self.r#type.as_str(), "Date" | "DateTime") {
            return;
        }
        for rendering in [
            &mut self.mean,
            &mut self.q1,
            &mut self.q2_median,
            &mut self.q3,
            &mut self.lower_outer_fence,
            &mut self.lower_inner_fence,
            &mut self.upper_inner_fence,
            &mut self.upper_outer_fence,
        ] {
            if rendering.as_ref().is_some_and(|r| r.parse::<f64>().is_ok()) {
                *rendering = None;
            }
        }
    }

    /// The numeric value of `mean`, or `None` when the column's mean is a date rendering.
    #[cfg(any(
        feature = "luau",
        all(feature = "viz", feature = "feature_capable"),
        test
    ))]
    #[inline]
    pub fn mean_f64(&self) -> Option<f64> {
        stat_rendering_f64(self.mean.as_ref(), &self.r#type)
    }
}

/// The quartile and fence renderings as numbers.
///
/// Only `viz`, `frequency --filter` (luau) and the unit tests read these, so they are
/// compiled out of builds that have neither (notably qsvlite). The two OUTER fences narrow
/// this further - `viz` reads the quartiles and the inner fences, but never the outer pair.
#[cfg(any(
    feature = "luau",
    all(feature = "viz", feature = "feature_capable"),
    test
))]
impl StatsData {
    /// The numeric value of `q1`, or `None` when it is a date rendering.
    #[inline]
    pub fn q1_f64(&self) -> Option<f64> {
        stat_rendering_f64(self.q1.as_ref(), &self.r#type)
    }

    /// The numeric value of `q2_median`, or `None` when it is a date rendering.
    #[inline]
    pub fn q2_median_f64(&self) -> Option<f64> {
        stat_rendering_f64(self.q2_median.as_ref(), &self.r#type)
    }

    /// The numeric value of `q3`, or `None` when it is a date rendering.
    #[inline]
    pub fn q3_f64(&self) -> Option<f64> {
        stat_rendering_f64(self.q3.as_ref(), &self.r#type)
    }

    /// The numeric value of `lower_outer_fence`, or `None` when it is a date rendering.
    #[cfg(any(feature = "luau", test))]
    #[inline]
    pub fn lower_outer_fence_f64(&self) -> Option<f64> {
        stat_rendering_f64(self.lower_outer_fence.as_ref(), &self.r#type)
    }

    /// The numeric value of `lower_inner_fence`, or `None` when it is a date rendering.
    #[inline]
    pub fn lower_inner_fence_f64(&self) -> Option<f64> {
        stat_rendering_f64(self.lower_inner_fence.as_ref(), &self.r#type)
    }

    /// The numeric value of `upper_inner_fence`, or `None` when it is a date rendering.
    #[inline]
    pub fn upper_inner_fence_f64(&self) -> Option<f64> {
        stat_rendering_f64(self.upper_inner_fence.as_ref(), &self.r#type)
    }

    /// The numeric value of `upper_outer_fence`, or `None` when it is a date rendering.
    #[cfg(any(feature = "luau", test))]
    #[inline]
    pub fn upper_outer_fence_f64(&self) -> Option<f64> {
        stat_rendering_f64(self.upper_outer_fence.as_ref(), &self.r#type)
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum JsonTypes {
    Int,
    Float,
    Bool,
    String,
}

// we use this to serialize the StatsData data structure
// to a JSONL file using serde_json
pub static STATSDATA_TYPES_MAP: phf::Map<&'static str, JsonTypes> = phf_map! {
    "field" => JsonTypes::String,
    "type" => JsonTypes::String,
    "is_ascii" => JsonTypes::Bool,
    "sum" => JsonTypes::Float,
    "min" => JsonTypes::String,
    "max" => JsonTypes::String,
    "range" => JsonTypes::Float,
    "sort_order" => JsonTypes::String,
    "sortiness" => JsonTypes::Float,
    "min_length" => JsonTypes::Int,
    "max_length" => JsonTypes::Int,
    "sum_length" => JsonTypes::Int,
    "avg_length" => JsonTypes::Float,
    "stddev_length" => JsonTypes::Float,
    "variance_length" => JsonTypes::Float,
    "cv_length" => JsonTypes::Float,
    "mean" => JsonTypes::Float,
    "sem" => JsonTypes::Float,
    "geometric_mean" => JsonTypes::Float,
    "harmonic_mean" => JsonTypes::Float,
    "stddev" => JsonTypes::Float,
    "variance" => JsonTypes::Float,
    "cv" => JsonTypes::Float,
    "nullcount" => JsonTypes::Int,
    "n_negative" => JsonTypes::Int,
    "n_zero" => JsonTypes::Int,
    "n_positive" => JsonTypes::Int,
    "max_precision" => JsonTypes::Int,
    "sparsity" => JsonTypes::Float,
    // String, like `min`/`max` and NOT like `q1`/`q3`: the median cell is a
    // type-dependent RENDERING. For a Date/DateTime column stats_to_records() emits an
    // RFC3339 string, and typing this Float makes the JSON conversion coerce that to 0.0 -
    // silently corrupting date medians. String is lossless for both cases; a consumer that
    // wants a number parses it, using the row's `type` to know that is meaningful.
    "median" => JsonTypes::String,
    "mad" => JsonTypes::Float,
    "lower_outer_fence" => JsonTypes::Float,
    "lower_inner_fence" => JsonTypes::Float,
    "q1" => JsonTypes::Float,
    "q2_median" => JsonTypes::Float,
    "q3" => JsonTypes::Float,
    "iqr" => JsonTypes::Float,
    "upper_inner_fence" => JsonTypes::Float,
    "upper_outer_fence" => JsonTypes::Float,
    "skewness" => JsonTypes::Float,
    "cardinality" => JsonTypes::Int,
    "uniqueness_ratio" => JsonTypes::Float,
    "mode" => JsonTypes::String,
    "mode_count" => JsonTypes::Int,
    "mode_occurrences" => JsonTypes::Int,
    "antimode" => JsonTypes::String,
    "antimode_count" => JsonTypes::Int,
    "antimode_occurrences" => JsonTypes::Int,
    "percentiles" => JsonTypes::String,
    "zero_padded_numeric" => JsonTypes::Bool,
    // moarstats fields
    "kurtosis" => JsonTypes::Float,
    "bimodality_coefficient" => JsonTypes::Float,
    "pearson_skewness" => JsonTypes::Float,
    "gini_coefficient" => JsonTypes::Float,
    "quartile_coefficient_dispersion" => JsonTypes::Float,
    "outliers_percentage" => JsonTypes::Float,
    "outlier_impact_ratio" => JsonTypes::Float,
    "mad_stddev_ratio" => JsonTypes::Float,
    "median_mean_ratio" => JsonTypes::Float,
    "normalized_entropy" => JsonTypes::Float,
    "moment_skewness" => JsonTypes::Float,
    "lag1_autocorrelation" => JsonTypes::Float,
    "benford_mad" => JsonTypes::Float,
};

static INFER_DATE_FLAGS: OnceLock<SmallVec<[bool; 50]>> = OnceLock::new();
static RECORD_COUNT: OnceLock<u64> = OnceLock::new();
static ANTIMODES_LEN: OnceLock<usize> = OnceLock::new();
static STATS_SEPARATOR: OnceLock<String> = OnceLock::new();
static STATS_STRING_MAX_LENGTH: OnceLock<Option<usize>> = OnceLock::new();

// standard overflow and underflow strings
// for sum, sum_length and avg_length
const OVERFLOW_STRING: &str = "*OVERFLOW*";
const UNDERFLOW_STRING: &str = "*UNDERFLOW*";

// number of milliseconds per day
const MS_IN_DAY: f64 = 86_400_000.0;
const MS_IN_DAY_INT: i64 = 86_400_000;
// number of decimal places when rounding days
// 5 decimal places give us sub-second precision
const DAY_DECIMAL_PLACES: u32 = 5;

// maximum number of output columns, i.e. the width of `stats_headers()` under
// --everything: 29 always-on + mad + 9 quartile + 2 cardinality + 6 mode +
// percentiles + zero_padded_numeric. Used only as a capacity hint, so a
// mismatch costs a reallocation rather than correctness. `stats_headers()`
// debug_asserts that it never emits MORE than this; the other direction (a
// constant left too large) is deliberately not asserted, because --everything
// is not a fixed width - `--quantile-method approx` drops `mad` and yields 48.
const MAX_STAT_COLUMNS: usize = 49;

// HyperLogLog precision parameter for `--cardinality-method approx`. lg_k=12
// gives ~1.5% relative standard error and ~5KB per column at the dense Hll8
// representation. Used in `Stats::new` (per-row sketch construction) and in
// `Commute::merge` (the transient `HllUnion` used to combine two sketches);
// keep both call sites in lock-step by reading from this constant.
//
// Gated to little-endian: the only consumers are `datasketches::hll` call sites,
// which are themselves gated. Defining it unconditionally would trip an
// `unused-const` lint on big-endian builds.
#[cfg(not(target_endian = "big"))]
const HLL_LG_K: u8 = 12;

// the first N columns of each full stats record are used for the dataset
// fingerprint hash. For the normal (non-`--typesonly`) output, N must equal
// the number of "streaming" stats columns emitted by `stats_headers()`
// (currently: field, type, is_ascii, sum, min, max, range, sort_order,
// sortiness, min_length, max_length, sum_length, avg_length, stddev_length,
// variance_length, cv_length, mean, sem, geometric_mean, harmonic_mean,
// stddev, variance, cv, nullcount, n_negative, n_zero, n_positive,
// max_precision, sparsity). `--typesonly` is an exception and emits only
// `field` and `type`. When adding or removing a streaming column in the
// normal `stats_headers()` output, update this constant to match.
const FINGERPRINT_HASH_COLUMNS: usize = 29;

// maximum number of antimodes to display
const MAX_ANTIMODES: usize = 10;
// default length of antimode string before truncating and appending "..."
const DEFAULT_ANTIMODES_LEN: usize = 100;

// longer than one character, so it equals no comment character a run can have
const UNRECORDED_COMMENT_CHAR: &str = "unrecorded";

// the default separator we use for stats that have multiple values
// in one column, i.e. antimodes/modes & percentiles
pub const DEFAULT_STATS_SEPARATOR: &str = "|";

// the threshold for when to use parallel sorting for modes/antimodes etc.
const PAR_SORT_THRESHOLD: usize = 10_000;

static BOOLEAN_PATTERNS: OnceLock<Vec<BooleanPattern>> = OnceLock::new();
#[derive(Clone, Debug)]
/// Represents a pattern for boolean value inference in CSV data.
///
/// This struct defines patterns that can be used to identify boolean values in CSV columns.
/// It supports both exact matches and prefix matching with wildcards for flexible boolean
/// detection during CSV statistics computation.
///
/// # Pattern Matching
///
/// Patterns support two types of matching:
/// * **Exact match**: The value must exactly match the pattern (case-insensitive)
/// * **Prefix match**: If the pattern ends with `*`, it matches any value that starts with the
///   prefix (e.g., `"yes*"` matches `"yes"`, `"yes please"`, `"YES"`, etc.)
///
/// See the field-level docs below for details on each field.
struct BooleanPattern {
    /// The pattern that identifies `true` values (case-insensitive). Stored
    /// already-lowercased; may end with `*` for prefix matching.
    true_pattern:  String,
    /// The pattern that identifies `false` values (case-insensitive). Stored
    /// already-lowercased; may end with `*` for prefix matching.
    false_pattern: String,
    /// True iff both patterns are ASCII-only. When set (and the value being
    /// matched is also ASCII), `matches` uses an allocation-free comparison.
    ascii_only:    bool,
}

impl BooleanPattern {
    /// Checks if a value matches the boolean pattern.
    ///
    /// This method determines whether a given string value matches either the true or false
    /// pattern defined in this `BooleanPattern`. The matching is case-insensitive and supports
    /// both exact matches and prefix matching with wildcards.
    ///
    /// # Arguments
    ///
    /// * `value` - The string value to check against the boolean patterns
    ///
    /// # Returns
    ///
    /// * `Some(true)` - If the value matches the true pattern
    /// * `Some(false)` - If the value matches the false pattern
    /// * `None` - If the value doesn't match either pattern
    ///
    /// # Matching Logic
    ///
    /// 1. **Exact match**: The value is compared directly to both patterns (case-insensitive)
    /// 2. **Prefix match**: If a pattern ends with `*`, the value is checked if it starts with the
    ///    prefix (excluding the `*` character)
    /// 3. **Priority**: Exact matches are checked before prefix matches. This is also a correctness
    ///    requirement when patterns overlap (e.g. `"t*"` true vs. `"t"` false: the exact false
    ///    match must win for a value of `"t"`).
    fn matches(&self, value: &str) -> Option<bool> {
        // Fast path: when both patterns and the value are ASCII, we can use
        // `eq_ignore_ascii_case` and a byte-wise prefix compare without
        // allocating a lowercased copy of `value`. Patterns are already
        // lowercased at parse time, so case folding only needs to happen on
        // `value`, and ASCII case folding is a single bit flip per byte.
        if self.ascii_only && value.is_ascii() {
            if value.eq_ignore_ascii_case(&self.true_pattern) {
                return Some(true);
            }
            if value.eq_ignore_ascii_case(&self.false_pattern) {
                return Some(false);
            }
            if let Some(prefix) = self.true_pattern.strip_suffix('*')
                && value.len() >= prefix.len()
                && value.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
            {
                return Some(true);
            }
            if let Some(prefix) = self.false_pattern.strip_suffix('*')
                && value.len() >= prefix.len()
                && value.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
            {
                return Some(false);
            }
            return None;
        }

        // Slow path: at least one of the patterns or the value contains
        // non-ASCII characters, so fall back to Unicode-aware lowercasing.
        let value_lower = value.to_lowercase();

        if value_lower == self.true_pattern {
            return Some(true);
        } else if value_lower == self.false_pattern {
            return Some(false);
        }

        if let Some(prefix) = self.true_pattern.strip_suffix('*')
            && value_lower.starts_with(prefix)
        {
            return Some(true);
        }

        if let Some(prefix) = self.false_pattern.strip_suffix('*')
            && value_lower.starts_with(prefix)
        {
            return Some(false);
        }

        None
    }
}

/// Parses a comma-separated string of boolean patterns into a vector of `BooleanPattern` structs.
///
/// This function takes a string containing boolean pattern pairs and converts them into
/// `BooleanPattern` objects that can be used for boolean value inference in CSV data.
///
/// # Arguments
///
/// * `boolean_patterns` - A comma-separated string of pattern pairs in the format `"true:false"`
///
/// # Format
///
/// The input string should contain pattern pairs separated by commas, where each pair
/// consists of a true pattern and false pattern separated by a colon:
/// `"true_pattern1:false_pattern1,true_pattern2:false_pattern2"`
///
/// # Returns
///
/// * `Ok(Vec<BooleanPattern>)` - Vector of parsed boolean patterns
/// * `Err(CliError)` - If the format is invalid or patterns are empty
///
/// # Errors
///
/// * Returns an error if any pattern pair is missing the colon separator
/// * Returns an error if either the true or false pattern is empty
/// * Returns an error if no patterns are provided
fn parse_boolean_patterns(boolean_patterns: &str) -> CliResult<Vec<BooleanPattern>> {
    let mut patterns = Vec::new();
    for pair in boolean_patterns.split(',') {
        let mut parts = pair.split(':');
        let true_pattern = parts.next().unwrap_or("").trim().to_lowercase();
        let false_pattern = parts.next().unwrap_or("").trim().to_lowercase();

        // Reject more than two colon-separated parts (e.g. "a:b:c") so trailing
        // tokens aren't silently dropped.
        if parts.next().is_some() {
            return fail_incorrectusage_clierror!(
                "Invalid boolean pattern (expected `true:false`): {pair}"
            );
        }

        if true_pattern.is_empty() || false_pattern.is_empty() {
            return fail_incorrectusage_clierror!("Invalid boolean pattern: {pair}");
        }

        // A bare "*" has an empty prefix, which would match every value.
        if true_pattern == "*" || false_pattern == "*" {
            return fail_incorrectusage_clierror!(
                "Invalid boolean pattern (`*` alone matches everything): {pair}"
            );
        }

        // Identical true/false patterns make the false branch unreachable
        // (true is checked first), so reject as ambiguous.
        if true_pattern == false_pattern {
            return fail_incorrectusage_clierror!(
                "Invalid boolean pattern (true and false patterns are identical): {pair}"
            );
        }

        let ascii_only = true_pattern.is_ascii() && false_pattern.is_ascii();
        patterns.push(BooleanPattern {
            true_pattern,
            false_pattern,
            ascii_only,
        });
    }
    if patterns.is_empty() {
        return fail_incorrectusage_clierror!("Boolean patterns must have at least one pattern");
    }
    Ok(patterns)
}

/// Auto-enable approx `DataSketches` estimators when an OOM hit forces a memory
/// budget cut. Returns the list of method names that were switched, in
/// user-facing form. Caller is responsible for emitting the `wwarn!` message
/// and for verifying that this was actually invoked from the OOM branch.
///
/// `user_set_quantile_method` / `user_set_cardinality_method` indicate whether
/// the user passed `--quantile-method` / `--cardinality-method` on the command
/// line (regardless of value). When `true`, the auto-enable is suppressed for
/// that method even if its current value is `"exact"` — this honors the
/// "Re-run with explicit `--quantile-method exact` to disable the auto-enable"
/// contract surfaced in the wwarn and --memcheck docs. Without this guard, the
/// docopt default of `"exact"` would make an explicit `exact` indistinguishable
/// from omitting the flag, and the opt-out advice in the wwarn would be a no-op.
///
/// Conflict guards mirror the explicit `--quantile-method` / `--cardinality-method`
/// validation that runs in `run()` (the `wwarn!` that auto-disables `--mad` under
/// approx, and the `--infer-boolean` + approx-cardinality fallback that forces exact).
/// `--weight` no longer blocks the quantile sketch: weighted runs use `UDDSketch`. The intent is
/// that this auto-enable only flips methods that would have passed validation if the user had set
/// them by hand.
///
/// On big-endian targets the Apache `DataSketches` port is unavailable, so this
/// function compiles to a no-op stub that returns an empty `Vec`. The OOM
/// branch in `run()` then falls through to returning the original error rather
/// than auto-enabling an estimator that isn't compiled in.
#[cfg(not(target_endian = "big"))]
fn try_enable_approx_sketches(
    args: &mut Args,
    stats_args: &mut StatsArgs,
    user_set_quantile_method: bool,
    user_set_cardinality_method: bool,
) -> Vec<&'static str> {
    let mut enabled = Vec::new();

    // Quantile sketch (t-digest, or UDDSketch under --weight). Mirrors the MAD
    // auto-disable wwarn (a sketch can't do MAD's second pass).
    if args.flag_quantile_method == "exact" && !user_set_quantile_method {
        args.flag_quantile_method = "approx".to_string();
        UDD_AUTO_ENABLED.store(true, std::sync::atomic::Ordering::Relaxed);
        if args.flag_mad || args.flag_everything {
            args.flag_mad = false;
            enabled.push("--quantile-method approx (MAD disabled)");
        } else {
            enabled.push("--quantile-method approx");
        }
    }

    // HLL: blocked by --infer-boolean (boolean inference requires cardinality == 2
    // exactness; HLL's ~1.5% RSE would corrupt the comparison). Mirrors the explicit
    // `--infer-boolean forces --cardinality-method exact` fallback in run().
    // Also skipped when modes are computed without a cap: the exact mode table is kept
    // either way and supplies an exact cardinality, so approx saves nothing there and
    // claiming it as an OOM remedy would be false. `run()` points at the cap instead.
    if args.flag_cardinality_method == "exact"
        && !user_set_cardinality_method
        && !args.flag_infer_boolean
        && !modes_keep_unbounded_exact_table(args)
    {
        args.flag_cardinality_method = "approx".to_string();
        enabled.push("--cardinality-method approx");
    }

    // The cache sidecar was snapshotted from `args` before this fallback ran. Without re-syncing
    // it records `exact` over t-digest/HLL results: an explicit `--quantile-method exact` rerun is
    // then served the approximate cache, and `frequency` trusts an HLL cardinality as exact.
    stats_args
        .flag_quantile_method
        .clone_from(&args.flag_quantile_method);
    stats_args
        .flag_cardinality_method
        .clone_from(&args.flag_cardinality_method);
    stats_args.flag_mad = args.flag_mad;

    enabled
}

/// Whether this run keeps an exact table of every distinct value of every column for the
/// whole run: mode/antimode tracking needs one, and only `--mode-cardinality-cap` bounds
/// it - `--cardinality-method approx` does not (the table already yields an exact count).
const fn modes_keep_unbounded_exact_table(args: &Args) -> bool {
    (args.flag_everything || args.flag_mode) && args.flag_mode_cardinality_cap == 0
}

/// Big-endian stub: Apache DataSketches is not available on big-endian targets,
/// so we cannot auto-enable any approximate estimator. The OOM branch in `run()`
/// receives an empty list and falls through to returning the original error.
#[cfg(target_endian = "big")]
fn try_enable_approx_sketches(
    _args: &mut Args,
    _stats_args: &mut StatsArgs,
    _user_set_quantile_method: bool,
    _user_set_cardinality_method: bool,
) -> Vec<&'static str> {
    Vec::new()
}

/// RAII guard for the temp file that stdin is spilled to.
///
/// Removing the file on Drop guarantees cleanup on *every* exit path from `run()`.
/// There are a dozen fallible operations between the spill and the end of the run
/// (sniffing, compute, flush, cache install); an early return from any of them used
/// to leak a full copy of stdin - which for a piped multi-GB input filled the disk.
///
/// Only the path is held, deliberately: the write handle must still be dropped before
/// any reader re-opens the path by name (Windows/ARM64 deadlocks otherwise).
struct StdinTempFile(PathBuf);

impl Drop for StdinTempFile {
    fn drop(&mut self) {
        if std::fs::remove_file(&self.0).is_err() {
            // fails silently if it can't remove the temp file
            log::warn!("Could not remove stdin temp file: {}", self.0.display());
        }
    }
}

/// Main entry point for the stats command.
///
/// This function orchestrates the entire CSV statistics computation process, including
/// argument parsing, configuration setup, data processing, and output generation.
/// It handles both sequential and parallel processing approaches based on the dataset size
/// and available system resources.
///
/// # Arguments
///
/// * `argv` - Command line arguments as string slices
///
/// # Returns
///
/// * `Ok(())` - Successfully completed statistics computation
/// * `Err(CliError)` - If there's an error during processing
///
/// # Process Overview
///
/// 1. **Argument Parsing**: Parses command line arguments and validates configuration
/// 2. **Boolean Inference Setup**: Configures boolean pattern matching if enabled
/// 3. **Environment Variables**: Checks for `QSV_PREFER_DMY` environment variable
/// 4. **Output Configuration**: Determines output format and compression settings
/// 5. **Statistics Computation**: Processes CSV data using sequential or parallel approach
/// 6. **Cache Management**: Handles statistics caching and cache invalidation
/// 7. **Output Generation**: Writes results to stdout or specified output file
/// 8. **Cleanup**: Removes temporary files and handles cleanup operations
///
/// # Features
///
/// * **Type Inference**: Automatically detects data types (numeric, string, date, boolean)
/// * **Date Inference**: Configurable date pattern recognition
/// * **Boolean Inference**: Pattern-based boolean value detection
/// * **Parallel Processing**: Multi-threaded computation for large datasets
/// * **Caching**: Intelligent caching of computed statistics
/// * **Multiple Output Formats**: CSV, JSON, and compressed formats
/// * **Comprehensive Statistics**: Mean, median, quartiles, mode, cardinality, etc.
///
/// # Error Handling
///
/// * Validates input file existence and format
/// * Handles CSV parsing errors gracefully
/// * Manages temporary file creation and cleanup
/// * Provides detailed error messages for configuration issues
pub fn run(argv: &[&str]) -> CliResult<()> {
    let cache_required = util::get_envvar_flag(util::STATS_CACHE_REQUIRED_ENV);
    let mut args: Args = util::get_args(USAGE, argv).map_err(|e| match e {
        // Help normally exits successfully without generating any stats.
        CliError::Help(_) if cache_required => CliError::IncorrectUsage(
            "--stats-options cannot include --help: the baseline requires a saved stats CSV."
                .to_string(),
        ),
        e => e,
    })?;

    // moarstats and pragmastat read the unweighted stats CSV after this run.
    // Reject options that cannot refresh it before touching any existing cache.
    let discard_cache = args.flag_cache_threshold == 0
        || (args.flag_cache_threshold.is_negative() && args.flag_cache_threshold % 10 == -5);
    if cache_required {
        if args.flag_weight.is_some() {
            return fail_incorrectusage_clierror!(
                "--stats-options cannot include --weight: the baseline requires unweighted stats."
            );
        }
        if discard_cache {
            return fail_incorrectusage_clierror!(
                "--stats-options cannot include --cache-threshold {}: the baseline requires a \
                 saved stats CSV.",
                args.flag_cache_threshold
            );
        }
    }

    // --jsonl and --pretty-json are mutually exclusive stdout JSON output modes,
    // and neither can be combined with the --stats-jsonl sidecar (the same data
    // would land in two different places/shapes).
    if args.flag_jsonl && args.flag_pretty_json {
        return fail_incorrectusage_clierror!(
            "--jsonl cannot be combined with --pretty-json. Choose one JSON output mode."
        );
    }
    if (args.flag_jsonl || args.flag_pretty_json) && args.flag_stats_jsonl {
        return fail_incorrectusage_clierror!(
            "--jsonl/--pretty-json (stdout JSON output) cannot be combined with --stats-jsonl \
             (JSONL sidecar file)."
        );
    }

    // Detect whether the user explicitly passed --quantile-method /
    // --cardinality-method on the command line. docopt fills in the default
    // value ("exact") regardless, so without this scan we can't honor an
    // explicit `--quantile-method exact` opt-out during the OOM auto-fallback.
    let user_set_quantile_method = util::argv_has_flag(argv, "--quantile-method");
    let user_set_cardinality_method = util::argv_has_flag(argv, "--cardinality-method");

    if args.flag_typesonly {
        args.flag_everything = false;
        args.flag_mode = false;
        args.flag_cardinality = false;
        args.flag_median = false;
        args.flag_quartiles = false;
        args.flag_mad = false;
    }

    // percentile_list special values
    // deciles and quintiles are automatically expanded to their corresponding percentile lists
    // case-insensitive comparison is used to check for these special values
    if args.flag_percentile_list.to_lowercase() == "deciles" {
        args.flag_percentile_list = "10,20,30,40,50,60,70,80,90".to_string();
    } else if args.flag_percentile_list.to_lowercase() == "quintiles" {
        args.flag_percentile_list = "20,40,60,80".to_string();
    }

    // Validate the percentile list: every token must be a FINITE number in 1..=100.
    //
    // Accepting any parseable f64 was not permissive, it was silently WRONG: `to_record` casts
    // each token `as u8` (saturating) while the output LABEL kept the original string, so the
    // two disagreed and every case exited 0.
    //   --percentile-list 150   -> rank exceeds total weight, emitted the pre-filled "150: 0"
    //   --percentile-list nan   -> saturating cast to 0, emitted "nan: <p0>"
    //   --percentile-list -5    -> likewise "-5: <p0>"
    //   --percentile-list 0     -> p0 is not a percentile
    //
    // A FRACTIONAL value in range stays accepted (`99.9`, `50.0`): it is truncated to the
    // percentile actually computed, and `to_record` now labels it with that percentile instead
    // of the token as typed, so the label can no longer disagree with the value.
    //
    // NOTE: `deciles`/`quintiles` are expanded ABOVE, so they reach this loop already spelled
    // out as integer lists and keep working.
    for p in args.flag_percentile_list.split(',') {
        let token = p.trim();
        let valid = matches!(
            fast_float2::parse::<f64, &[u8]>(token.as_bytes()),
            Ok(pct) if pct.is_finite() && (1.0..=100.0).contains(&pct)
        );
        if !valid {
            return fail_incorrectusage_clierror!(
                "Invalid percentile list: {}: `{}` is not a percentile between 1 and 100.",
                args.flag_percentile_list,
                p
            );
        }
    }

    // validate --quantile-method (default "exact"; canonicalize to lowercase).
    args.flag_quantile_method = args.flag_quantile_method.to_lowercase();
    let approx_quantiles = match args.flag_quantile_method.as_str() {
        "exact" => false,
        "approx" => true,
        other => {
            return fail_incorrectusage_clierror!(
                "Invalid --quantile-method: {other}. Choose 'exact' or 'approx'."
            );
        },
    };

    // Apache DataSketches (t-digest) is unavailable on big-endian targets, so
    // --quantile-method approx cannot be honored there. Reject up front so the
    // downstream code can assume `approx_quantiles == false` on big-endian.
    #[cfg(target_endian = "big")]
    if approx_quantiles {
        return fail_incorrectusage_clierror!(
            "--quantile-method approx requires a little-endian target. Apache DataSketches is not \
             available on big-endian platforms (e.g., s390x). Use --quantile-method exact."
        );
    }

    // approx quantiles cannot compute MAD (median(|x - median|) needs a second pass over
    // the absolute deviations from the median, which a t-digest cannot provide). Disable
    // MAD with a one-time warning rather than emitting a wrong value.
    if approx_quantiles && (args.flag_everything || args.flag_mad) {
        wwarn!("--quantile-method approx does not support MAD; disabling MAD for this run.");
        args.flag_mad = false;
        // which_stats() also clears mad when approx is set, so flag_everything OR flag_mad
        // cannot re-enable it.
    }

    // validate --cardinality-method (default "exact"; canonicalize to lowercase).
    // The match is value-only; which_stats() reads flag_cardinality_method directly,
    // so no local boolean is needed here — we only need to reject invalid input
    // and mutate the field for canonical comparison downstream.
    args.flag_cardinality_method = args.flag_cardinality_method.to_lowercase();
    match args.flag_cardinality_method.as_str() {
        "exact" | "approx" => {},
        other => {
            return fail_incorrectusage_clierror!(
                "Invalid --cardinality-method: {other}. Choose 'exact' or 'approx'."
            );
        },
    }

    // Apache DataSketches (HyperLogLog) is unavailable on big-endian targets, so
    // --cardinality-method approx cannot be honored there. Reject up front so the
    // downstream code can assume `flag_cardinality_method != "approx"` on big-endian.
    #[cfg(target_endian = "big")]
    if args.flag_cardinality_method == "approx" {
        return fail_incorrectusage_clierror!(
            "--cardinality-method approx requires a little-endian target. Apache DataSketches is \
             not available on big-endian platforms (e.g., s390x). Use --cardinality-method exact."
        );
    }

    // inferring boolean requires inferring cardinality
    if args.flag_infer_boolean {
        if !args.flag_cardinality {
            args.flag_cardinality = true;
        }

        // boolean inference checks cardinality == 2 exactly; HLL's ~1.5% relative error
        // would corrupt that comparison. Force exact and warn.
        if args.flag_cardinality_method == "approx" {
            wwarn!(
                "--infer-boolean requires exact cardinality; forcing --cardinality-method exact \
                 for this run."
            );
            args.flag_cardinality_method = "exact".to_string();
        }

        // validate boolean patterns
        let patterns = parse_boolean_patterns(&args.flag_boolean_patterns)?;
        let _ = BOOLEAN_PATTERNS.set(patterns);
    }

    // check prefer_dmy env var
    args.flag_prefer_dmy = args.flag_prefer_dmy || util::get_envvar_flag("QSV_PREFER_DMY");

    // set stdout output flag
    let stdout_output_flag = args.flag_output.is_none();

    // save the current args, we'll use it to generate
    // the stats.csv.json file
    let mut current_stats_args = StatsArgs {
        arg_input: args.arg_input.clone().unwrap_or_default(),
        flag_select: format!("{:?}", args.flag_select),
        flag_everything: args.flag_everything,
        flag_typesonly: args.flag_typesonly,
        flag_infer_boolean: args.flag_infer_boolean,
        flag_mode: args.flag_mode,
        flag_cardinality: args.flag_cardinality,
        flag_zero_padded_numeric: args.flag_zero_padded_numeric,
        flag_median: args.flag_median,
        flag_mad: args.flag_mad,
        flag_quartiles: args.flag_quartiles,
        flag_percentiles: args.flag_percentiles,
        flag_percentile_list: args.flag_percentile_list.clone(),
        flag_quantile_method: args.flag_quantile_method.clone(),
        flag_cardinality_method: args.flag_cardinality_method.clone(),
        flag_mode_cardinality_cap: args.flag_mode_cardinality_cap,
        flag_round: args.flag_round,
        flag_nulls: args.flag_nulls,
        flag_infer_dates: args.flag_infer_dates,
        flag_dates_whitelist: args.flag_dates_whitelist.clone(),
        // populated just before the cache sidecar is written; kept empty here so it is
        // ignored by the cache-validity comparison below
        flag_dates_whitelist_raw: String::new(),
        flag_prefer_dmy: args.flag_prefer_dmy,
        flag_no_headers: args.flag_no_headers,
        flag_delimiter: args
            .flag_delimiter
            .as_ref()
            .map_or_default(|d| (d.as_byte() as char).to_string()),
        flag_flexible: args.flag_flexible,
        flag_quote: (args.flag_quote.as_byte() as char).to_string(),
        flag_escape: args
            .flag_escape
            .as_ref()
            .map_or_default(|d| (d.as_byte() as char).to_string()),
        flag_no_quoting: args.flag_no_quoting,
        // set from the resolved rconfig below
        preamble_rows: 0,
        stats_separator: stats_separator_from_env(),
        // set from the resolved rconfig below
        comment_char: String::new(),
        // when we write to stdout, we don't use snappy compression
        // when we write to a file with the --output option, we use
        // snappy compression if the file ends with ".sz"
        flag_output_snappy: if stdout_output_flag {
            false
        } else {
            let p = args.flag_output.clone().unwrap();
            p.to_ascii_lowercase().ends_with(".sz")
        },
        canonical_input_path: String::new(),
        canonical_stats_path: String::new(),
        record_count: 0,
        date_generated: String::new(),
        compute_duration_ms: 0,
        // save the qsv version in the stats.csv.json file
        // so cached stats are automatically invalidated
        // when the qsv version changes
        qsv_version: env!("CARGO_PKG_VERSION").to_string(),
        flag_weight: args.flag_weight.clone().unwrap_or_default(),
        flag_boolean_patterns: args.flag_boolean_patterns.clone(),
        flag_vis_whitespace: args.flag_vis_whitespace,
        field_count: 0,
        filesize_bytes: 0,
        hash: FileHash::default(),
    };

    // create a temporary file to store the <FILESTEM>.stats.csv file
    // The cache is always plain CSV (comma-delimited, uncompressed) regardless of
    // the --output format, since it's an internal format consumed by moarstats,
    // schema, frequency, etc. Use .csv suffix so NamedTempFile RAII cleanup
    // deletes the correct file.
    let stats_csv_tempfile = TempFileBuilder::new().suffix(".csv").tempfile()?;
    // safety: we know the tempfile is a valid NamedTempFile, so we can use unwrap
    let stats_csv_tempfile_fname = stats_csv_tempfile.path().to_str().unwrap().to_string();

    // find the delimiter to use based on the extension of the output file
    // and if we need to snappy compress the output
    let (_output_extension, output_delim, snappy) = match args.flag_output {
        Some(ref output_path) => get_delim_by_extension(Path::new(&output_path), b','),
        _ => (String::new(), b',', false),
    };

    // we will write the stats to a temp file - always as plain CSV
    let wconfig = Config::new(Some(&stats_csv_tempfile_fname)).delimiter(Some(Delimiter(b',')));
    let mut wtr = wconfig.writer()?;

    let mut rconfig = args.rconfig();
    if let Some(format_error) = rconfig.format_error {
        return fail_incorrectusage_clierror!("{format_error}");
    }
    current_stats_args.preamble_rows = rconfig.preamble_rows;
    current_stats_args.comment_char = rconfig.comment.map_or_default(|c| (c as char).to_string());
    // the RESOLVED setting, not the flag: QSV_NO_HEADERS turns the header row into data too, and
    // a cache keyed on the flag alone was served across that change.
    current_stats_args.flag_no_headers = rconfig.no_headers;
    // Likewise the RESOLVED delimiter: QSV_SNIFF_DELIMITER and QSV_DEFAULT_DELIMITER change how
    // the file is parsed without touching --delimiter. Not `get_delimiter()`, which converts a
    // special-format input - a cache hit must not decompress anything.
    current_stats_args.flag_delimiter = (rconfig.configured_delimiter() as char).to_string();

    // INVARIANT (issue #4462): `rconfig` below is the one and only resolved Config for this
    // run's input, and every stats path SHARES it - `sequential_stats` and `parallel_stats`
    // both take it by reference, and each parallel worker gets a CLONE.
    //
    // This matters for special-format inputs (.gz/.zip/.parquet/.jsonl/...), which are read
    // through a CONVERTED temp file: each Config resolves its own temp, but clones share the
    // `Arc<OnceLock>` holding that resolution, so all of them see the SAME temp - and therefore
    // the same sibling autoindex. Rebuilding `args.rconfig()` anywhere downstream breaks this:
    // it resolves a DIFFERENT temp with no index beside it, and the worker panics in the
    // `.expect()` on `indexed()`. Because a panicking pool worker only unwinds its own thread,
    // that failed silently - the run exited 0 with a headers-only, ZERO-row stats file
    // (`qsv stats -E --cache-threshold -105 data.csv.gz`, issue #4446).
    //
    // #4445 papered over this by refusing to autoindex special-format inputs at all, which cost
    // them the parallel path entirely. Sharing the Config is the real fix, and it restores the
    // memcheck index fallback below - the one that fires precisely when the input is too large
    // to process sequentially.
    //
    // Grep guard: there must be NO `self.rconfig()` / `args.rconfig()` call downstream of this
    // point on a compute path. `Config::resolve_converted` logs one line per conversion; more
    // than one per input means this invariant was broken.

    // infer delimiter when we're getting input from stdin
    // as the stats engine needs to know the delimiter or it will panic
    let mut stdin_tempfile_guard: Option<StdinTempFile> = None;
    // rconfig.path is repointed at the stdin spill temp file below, after which
    // rconfig.is_stdin() is false for the remainder of run(). Capture the true origin
    // now: the cache-install stage needs it to know the input has no stable path to
    // key a cache on.
    let input_was_stdin = rconfig.is_stdin();
    if input_was_stdin {
        // read from stdin and write to a temp file
        log::info!("Reading from stdin");

        let temp_dir =
            crate::config::TEMP_FILE_DIR.get_or_init(|| tempfile::TempDir::new().unwrap().keep());

        let mut stdin_file = TempFileBuilder::new().tempfile_in(temp_dir)?;

        let stdin = std::io::stdin();
        let mut stdin_handle = stdin.lock();
        std::io::copy(&mut stdin_handle, &mut stdin_file)?;
        drop(stdin_handle);
        let (mut preview_file, tempfile_path) = stdin_file
            .keep()
            .or(Err("Cannot keep temporary file".to_string()))?;

        // Take ownership of cleanup the instant keep() disables the tempfile's own
        // auto-delete. The delimiter sniffing below seeks and reads the file, and an
        // error from either would otherwise return before the guard existed - leaking
        // the very spill this guard is here to reap.
        stdin_tempfile_guard = Some(StdinTempFile(tempfile_path.clone()));

        // Only infer delimiter if QSV_DEFAULT_DELIMITER is not set
        if std::env::var("QSV_DEFAULT_DELIMITER").is_err() {
            // Seek to start of file before reading
            preview_file.seek(std::io::SeekFrom::Start(0))?;

            // Read first line to infer delimiter
            let mut first_line = String::new();
            let mut reader = io::BufReader::new(&preview_file);
            reader.read_line(&mut first_line)?;

            // Count occurrences of each potential delimiter
            let tab_count = first_line.matches('\t').count();
            let semicolon_count = first_line.matches(';').count();
            let comma_count = first_line.matches(',').count();

            // Special case: if we see multiple consecutive spaces but no tabs,
            // those spaces might actually be tabs in the original file
            let space_groups = first_line
                .split(|c: char| !c.is_whitespace())
                .filter(|s| !s.is_empty())
                .count();

            // Infer delimiter by finding the most frequent one
            let inferred = if tab_count > 0
                || (space_groups > 2 && comma_count == 0 && semicolon_count == 0)
            {
                b'\t'
            } else if semicolon_count > 0 && semicolon_count >= comma_count {
                b';'
            } else {
                b','
            };

            // Thread the inferred delimiter through args rather than mutating the
            // process environment - an unsafe global mutation that is UB if any other
            // thread reads the environment concurrently.
            // An explicit --delimiter always wins.
            if args.flag_delimiter.is_none() {
                args.flag_delimiter = Some(Delimiter(inferred));
            }
        }

        args.arg_input = Some(tempfile_path.to_string_lossy().to_string());
        rconfig.path = Some(tempfile_path);
        // `rconfig` was built from `args` BEFORE the delimiter was inferred, and it is now
        // the single Config every compute path reads through (see the invariant above).
        // Re-apply the delimiter here or a tab/semicolon-delimited stdin input is parsed as
        // comma-delimited - silently wrong stats, not an error. This used to be carried by
        // the compute paths rebuilding `args.rconfig()` themselves; they no longer do.
        // `Config::delimiter(None)` is a no-op, so an unset --delimiter changes nothing.
        rconfig = rconfig.delimiter(args.flag_delimiter);
    } else {
        // check if the input file exists
        if let Some(path) = rconfig.path.clone()
            && !path.exists()
        {
            return fail_clierror!("File {:?} does not exist", path.display());
        }
    }

    // Resolve "sniff" special value in dates_whitelist
    // This must happen after stdin processing so we have a valid path
    let resolved_whitelist =
        if args.flag_infer_dates && args.flag_dates_whitelist.eq_ignore_ascii_case("sniff") {
            if let Some(ref path) = rconfig.path {
                resolve_sniff_whitelist_cached(path, &args)?
            } else {
                // No path available - shouldn't happen after stdin handling
                args.flag_dates_whitelist.clone()
            }
        } else {
            args.flag_dates_whitelist.clone()
        };

    // Update the cache args with the resolved whitelist so cache comparison
    // works correctly (comparing actual column names, not "sniff" keyword)
    current_stats_args
        .flag_dates_whitelist
        .clone_from(&resolved_whitelist);

    if args.flag_cache_threshold.is_negative() {
        wwarn!(
            "--cache-threshold with a negative value (auto-index) is deprecated and will be \
             removed in a future release. Use 'qsv index' or set QSV_AUTOINDEX_SIZE instead. \
             Neither deletes the index afterwards: to replace a value ending in 5, also pass \
             --cache-threshold 0 (deletes the stats cache after the run) and delete the .idx file."
        );
    }

    let mut compute_stats = true;
    let mut create_cache = args.flag_cache_threshold == 1
        || args.flag_stats_jsonl
        || args.flag_cache_threshold.is_negative();

    let mut autoindex_set = false;

    let write_stats_jsonl = args.flag_stats_jsonl;

    if let Some(path) = rconfig.path.clone() {
        //safety: we know the path is a valid PathBuf, so we can use unwrap
        let path_file_stem = path.file_stem().unwrap().to_str().unwrap();
        let stats_file = stats_path(&path, args.flag_weight.is_some())?;
        // An input that links to one of its own cache paths (data.csv -> data.stats.csv) would have
        // its data removed or replaced. The reverse link is fine: only the link is replaced.
        if path.is_symlink() {
            for cache_file in [
                stats_file.clone(),
                stats_file.with_extension("csv.json"),
                stats_file.with_extension("csv.data.jsonl"),
            ] {
                if same_file::is_same_file(&path, &cache_file).unwrap_or(false) {
                    return fail_clierror!(
                        "{} links to {}, where its stats cache would be written. Rename one of \
                         them.",
                        path.display(),
                        cache_file.display()
                    );
                }
            }
        }
        // check if <FILESTEM>.stats.csv file already exists.
        // If it does, check if it was compiled using the same args.
        // However, if the --force flag is set,
        // recompute the stats even if the args are the same.
        if stats_file.exists() && !args.flag_force {
            let stats_args_json_file = stats_file.with_extension("csv.json");
            let existing_stats_args_json_str = match fs::read_to_string(stats_args_json_file) {
                Ok(s) => s,
                Err(e) => {
                    log::warn!(
                        "Could not read {path_file_stem}.stats.csv.json: {e:?}, recomputing..."
                    );
                    // remove stats cache files silently even if they don't exists
                    remove_stats_cache_pair(&stats_file);
                    String::new()
                },
            };

            if !existing_stats_args_json_str.is_empty() {
                let time_saved: u64;
                // deserialize the existing stats args json
                let existing_stats_args_json: StatsArgs = {
                    #[cfg(target_endian = "big")]
                    let mut stat_args =
                        match serde_json::from_str::<StatsArgs>(&existing_stats_args_json_str) {
                            Ok(args) => args,
                            Err(e) => {
                                log::warn!(
                                    "Could not deserialize {path_file_stem}.stats.csv.json: \
                                     {e:?}, recomputing..."
                                );
                                remove_stats_cache_pair(&stats_file);
                                StatsArgs::default()
                            },
                        };
                    #[cfg(target_endian = "little")]
                    let mut stat_args = {
                        let mut json_buffer = existing_stats_args_json_str.into_bytes();
                        match simd_json::to_owned_value(&mut json_buffer) {
                            Ok(value) => match StatsArgs::from_owned_value(&value) {
                                Ok(args) => args,
                                Err(e) => {
                                    log::warn!(
                                        "Could not deserialize {path_file_stem}.stats.csv.json: \
                                         {e:?}, recomputing..."
                                    );
                                    remove_stats_cache_pair(&stats_file);
                                    StatsArgs::default()
                                },
                            },
                            Err(e) => {
                                log::warn!(
                                    "Could not parse {path_file_stem}.stats.csv.json: {e:?}, \
                                     recomputing..."
                                );
                                remove_stats_cache_pair(&stats_file);
                                StatsArgs::default()
                            },
                        }
                    };

                    // we init these fields to empty values because we don't want to
                    // compare them when checking if the args are the same
                    stat_args.canonical_input_path = String::new();
                    stat_args.canonical_stats_path = String::new();
                    // raw whitelist is provenance metadata, not part of cache validity
                    stat_args.flag_dates_whitelist_raw = String::new();
                    stat_args.record_count = 0;
                    stat_args.date_generated = String::new();
                    time_saved = stat_args.compute_duration_ms;
                    stat_args.compute_duration_ms = 0;
                    stat_args.field_count = 0;
                    // filesize_bytes is deliberately NOT zeroed - it is compared below.
                    //
                    // `hash` is zeroed because it CANNOT be validated here: it fingerprints
                    // the stats OUTPUT (see the stats_hash block further down), not the input
                    // file, so checking it would mean recomputing the very stats we are
                    // trying to reuse.
                    stat_args.hash = FileHash::default();
                    stat_args
                };

                // check if the cached stats are current (ie the stats file is newer than the input
                // file), use the same args or if the --everything flag was set, and
                // all the other non-stats args are equal. If so, we don't need to recompute the
                // stats
                //
                // NOTE: changes to the SHAPE of the --everything output (e.g. adding the
                // `zero_padded_numeric` column) are NOT detected per-column here — the
                // `--everything` reuse path below has no per-stat guards (cardinality/mode/
                // quartiles/percentiles aren't checked either). Such output-shape changes are
                // invalidated solely by the `qsv_version` comparison below. Consequently, a
                // pre-existing same-version `--everything` cache built before the column was
                // added can still be served without it. The package version MUST therefore be
                // bumped on any release that changes the --everything column set, so old caches
                // are recomputed.
                let input_metadata = fs::metadata(&path)?;
                let input_file_modified = input_metadata.modified()?;
                // Validate SIZE as well as mtime. mtime alone is defeated by any
                // mtime-preserving content replacement - cp -p, tar -x, git checkout,
                // rsync -t, mv from an archive - each of which would otherwise serve the
                // PREVIOUS file's statistics as current, to stats and to every cache
                // consumer. Comparing the recorded size costs one stat() call we have
                // already made.
                current_stats_args.filesize_bytes = input_metadata.len();
                let stats_file_modified = fs::metadata(&stats_file)
                    .and_then(|m| m.modified())
                    .unwrap_or(input_file_modified);
                #[allow(clippy::nonminimal_bool)]
                if stats_file_modified > input_file_modified
                    && (existing_stats_args_json == current_stats_args
                        || existing_stats_args_json.flag_everything
                            // --everything has q2_median (blank for very few values) instead
                            // of the `median` column that --median alone produces
                            && (!current_stats_args.flag_median
                                || current_stats_args.flag_quartiles
                                || current_stats_args.flag_everything)
                            // inputs that differ only in extension (data.tsv, data.tab) share
                            // a cache path
                            && Path::new(&existing_stats_args_json.arg_input).extension()
                                == Path::new(&current_stats_args.arg_input).extension()
                            && existing_stats_args_json.comment_char
                                == current_stats_args.comment_char
                            && existing_stats_args_json.flag_infer_dates
                                == current_stats_args.flag_infer_dates
                            && existing_stats_args_json.flag_dates_whitelist
                                == current_stats_args.flag_dates_whitelist
                            && existing_stats_args_json.flag_prefer_dmy
                                == current_stats_args.flag_prefer_dmy
                            && existing_stats_args_json.flag_no_headers
                                == current_stats_args.flag_no_headers
                            && existing_stats_args_json.flag_delimiter
                                == current_stats_args.flag_delimiter
                            // --flexible is a PARSING option: a ragged file can ONLY be
                            // summarized under it (a strict run errors out before writing a
                            // cache), so serving such a cache to a strict run reports
                            // statistics derived from records that run is supposed to refuse.
                            // The whole-struct equality in the first disjunct already covers
                            // this; this branch enumerates its own flags, so it needs it
                            // spelled out - and it is the WIDER hole, because it keys off the
                            // CACHE's --everything, serving an --everything cache to any
                            // narrower request, including a plain `qsv stats`.
                            && existing_stats_args_json.flag_flexible
                                == current_stats_args.flag_flexible
                            // so is the quoting: it decides where fields and records end
                            && existing_stats_args_json.flag_quote
                                == current_stats_args.flag_quote
                            && existing_stats_args_json.flag_escape
                                == current_stats_args.flag_escape
                            && existing_stats_args_json.flag_no_quoting
                                == current_stats_args.flag_no_quoting
                            // stats of the rows past a QSV_SNIFF_PREAMBLE-skipped preamble
                            // have another header than stats of the file as stored
                            && existing_stats_args_json.preamble_rows
                                == current_stats_args.preamble_rows
                            && existing_stats_args_json.stats_separator
                                == current_stats_args.stats_separator
                            && existing_stats_args_json.flag_nulls == current_stats_args.flag_nulls
                            && existing_stats_args_json.flag_weight
                                == current_stats_args.flag_weight
                            && existing_stats_args_json.flag_percentile_list
                                == current_stats_args.flag_percentile_list
                            // the three method flags below change the VALUES --everything
                            // produces, not just which columns appear, so a cache built
                            // with approximations must not be served to an exact run:
                            //   --quantile-method approx    -> t-digest quartiles/percentiles
                            //   --cardinality-method approx -> HLL cardinality, MAD disabled
                            //   --mode-cardinality-cap      -> mode/antimode suppressed above
                            //                                  the cap
                            && existing_stats_args_json.flag_quantile_method
                                == current_stats_args.flag_quantile_method
                            && existing_stats_args_json.flag_cardinality_method
                                == current_stats_args.flag_cardinality_method
                            && existing_stats_args_json.flag_mode_cardinality_cap
                                == current_stats_args.flag_mode_cardinality_cap
                            // the input must be the same SIZE, not merely older (see above)
                            && existing_stats_args_json.filesize_bytes
                                == current_stats_args.filesize_bytes
                            && existing_stats_args_json.flag_select
                                == current_stats_args.flag_select
                            && existing_stats_args_json.flag_round == current_stats_args.flag_round
                            && existing_stats_args_json.flag_typesonly
                                == current_stats_args.flag_typesonly
                            && existing_stats_args_json.flag_infer_boolean
                                == current_stats_args.flag_infer_boolean
                            && existing_stats_args_json.flag_boolean_patterns
                                == current_stats_args.flag_boolean_patterns
                            && existing_stats_args_json.flag_vis_whitespace
                                == current_stats_args.flag_vis_whitespace
                            && existing_stats_args_json.qsv_version
                                == current_stats_args.qsv_version)
                {
                    log::info!(
                        "{path_file_stem}.stats.csv already exists and is current. Skipping \
                         compute and using cached stats instead - {time_saved} milliseconds \
                         saved...",
                    );
                    compute_stats = false;
                } else {
                    log::info!(
                        "{path_file_stem}.stats.csv already exists, but is older than the input \
                         file or the args have changed, recomputing...",
                    );
                    // remove the sidecar TOGETHER with the stats CSV. Removing only the
                    // CSV leaves behind a sidecar describing the OLD args, which the next
                    // run validates against and trusts - serving stats computed with
                    // entirely different args as if they matched.
                    remove_stats_cache_pair(&stats_file);
                }
            }
        } else if stats_file.exists() {
            // --force: recompute unconditionally. Drop the stale pair FIRST - otherwise
            // the fresh stats.csv installed below ends up standing behind the previous
            // run's sidecar, which the next run then validates and trusts. That is the
            // same poisoning mechanism the args-changed path above guards against.
            remove_stats_cache_pair(&stats_file);
        }
        if compute_stats {
            let start_time = std::time::Instant::now();

            // check if flag_cache_threshold is a negative number,
            // if so, set the autoindex_size to absolute of the number
            if args.flag_cache_threshold.is_negative() {
                rconfig.autoindex_size = args.flag_cache_threshold.unsigned_abs() as u64;
                autoindex_set = true;
            }

            // Check if we have an index and will use parallel processing
            // If so, skip mem_file_check since memory-aware chunking will handle it
            let mut indexed_result = rconfig.indexed()?;
            let will_use_parallel = match &indexed_result {
                Some(_) => {
                    // We have an index, check if we'll use parallel processing
                    match args.flag_jobs {
                        Some(num_jobs) => num_jobs != 1,
                        _ => true, // Default to parallel when index exists
                    }
                },
                None => false, // No index, will use sequential
            };

            // we're loading the entire file into memory, we need to check avail mem
            // Skip this check for parallel processing since memory-aware chunking handles it
            if !will_use_parallel
                && (args.flag_everything
                    || args.flag_mode
                    || args.flag_cardinality
                    || args.flag_median
                    || args.flag_quartiles
                    || args.flag_mad
                    || args.flag_percentiles)
            {
                // For special-format inputs (zip/parquet/compressed CSV) the data
                // actually read is the decompressed temp, so memory-size checks and
                // index creation must target it — not the compressed source `path`
                // (which is kept for stats-cache naming).
                let mem_path = rconfig.resolved_path()?.unwrap_or_else(|| path.clone());
                // Try mem_file_check, and if it fails for an unindexed file, auto-create index
                match util::mem_file_check(&mem_path, false, args.flag_memcheck) {
                    Ok(_) => {
                        // Memory check passed, proceed with sequential processing
                    },
                    Err(e) => {
                        // Memory check failed. We have two fallbacks that can stack:
                        //   1. auto-create an index to switch to parallel/indexed mode
                        //   2. auto-enable DataSketches estimators (t-digest, HLL) to reduce
                        //      per-column memory regardless of sequential vs. parallel
                        // Only propagate the original OOM error if NEITHER fallback engages.
                        let mut index_succeeded = false;
                        // Special-format inputs take this path too (issue #4462). The index is
                        // built beside the RESOLVED TEMP (`mem_path`), and `parallel_stats`'
                        // workers clone this very `rconfig`, so they resolve to that same temp
                        // and find the index. #4445 excluded them here - which was backwards,
                        // since this fallback fires precisely when the input is too large to
                        // process sequentially, leaving a large compressed file with no index
                        // escape hatch at all.
                        // An index built for other quoting would mislead every later default
                        // reader of the file, and Config won't use one under it anyway.
                        if indexed_result.is_none()
                            && !rconfig.is_stdin()
                            && rconfig.has_default_quoting()
                        {
                            log::info!(
                                "File too large for sequential processing. Auto-creating index to \
                                 enable parallel processing..."
                            );
                            match util::create_index_for_file(&mem_path, &rconfig) {
                                Ok(()) => {
                                    indexed_result = rconfig.indexed()?;
                                    index_succeeded = indexed_result.is_some();
                                    if index_succeeded {
                                        log::info!(
                                            "Index created successfully. Switching to parallel \
                                             processing."
                                        );
                                    }
                                },
                                Err(index_err) => {
                                    log::warn!("Failed to auto-create index: {index_err}");
                                },
                            }
                        }

                        // Sketch fallback: only for OOM (not other CliErrors)
                        if matches!(e, CliError::OutOfMemory(_)) {
                            if modes_keep_unbounded_exact_table(&args) {
                                wwarn!(
                                    "OOM during memory check: mode/antimode tracking keeps every \
                                     distinct value of every column in memory, and no estimator \
                                     bounds that. Pass --mode-cardinality-cap <n> to drop the \
                                     table for columns with more than <n> distinct values."
                                );
                            }
                            let enabled = try_enable_approx_sketches(
                                &mut args,
                                &mut current_stats_args,
                                user_set_quantile_method,
                                user_set_cardinality_method,
                            );
                            if !enabled.is_empty() {
                                wwarn!(
                                    "OOM during memory check: auto-enabling DataSketches \
                                     estimators ({}). Re-run with explicit --quantile-method \
                                     exact / --cardinality-method exact to disable the \
                                     auto-enable.",
                                    enabled.join(", ")
                                );
                            } else if !index_succeeded {
                                return Err(e);
                            }
                        } else if !index_succeeded {
                            return Err(e);
                        }
                    },
                }
            }

            // NOTE: the count obtained here is only a CAPACITY HINT for the per-column
            // accumulators - on the unindexed path it is an ESTIMATE (or 0 when unused).
            // The authoritative record_count - the one that seeds
            // RECORD_COUNT and therefore every per-record denominator in to_record()
            // (sparsity, uniqueness_ratio, the <ALL_UNIQUE> antimode sentinel) - is the
            // count RETURNED by the compute pass, i.e. the number of records actually
            // accumulated. Deriving it from a separate pre-pass was a live wrong-results
            // bug: util::count_rows() may use polars, which counts blank lines that the
            // csv reader skips, so a file ending in a blank line inflated the denominator
            // and made the SAME file produce different stats depending only on whether an
            // index existed. Taking the count from the pass itself makes the denominator
            // self-consistent by construction, for any counter disagreement, not just
            // blank lines.
            let (headers, stats, record_count) = match indexed_result {
                None => {
                    // Without an index, the hint used to come from a full
                    // util::count_rows() pre-pass, reading the file twice just for a
                    // preallocation size (issue #4457; the wasted scan was ~30% of a
                    // plain qsvlite run). Instead: skip it entirely when Stats::new
                    // doesn't consume the hint (the plain-stats default), otherwise
                    // estimate the row count from the file size and the average
                    // on-disk size of the first sampled records.
                    let capacity_hint = if args.which_stats().uses_capacity_hint() {
                        estimate_record_count(&rconfig)
                    } else {
                        0
                    };
                    args.sequential_stats(&resolved_whitelist, capacity_hint, &rconfig)
                },
                Some(idx) => {
                    // with an index, we get the rowcount instantaneously from the index
                    let idx_count = idx.count();
                    match args.flag_jobs {
                        Some(num_jobs) => {
                            if num_jobs == 1 {
                                args.sequential_stats(&resolved_whitelist, idx_count, &rconfig)
                            } else {
                                args.parallel_stats(&resolved_whitelist, idx_count, &rconfig)
                            }
                        },
                        _ => args.parallel_stats(&resolved_whitelist, idx_count, &rconfig),
                    }
                },
            }?;

            // Weighted approx quantiles (UDDSketch): fail on dropped HEAVY weights before any
            // output is written; tiny dropped weights are negligible and only warn.
            #[cfg(not(target_endian = "big"))]
            {
                let auto = UDD_AUTO_ENABLED.load(std::sync::atomic::Ordering::Relaxed);
                let sample_kind = UDD_SAMPLE_KIND.load(std::sync::atomic::Ordering::Relaxed);
                // only a first-rows sample of a larger file can be improved by indexing it
                let can_index = sample_kind == UDD_SAMPLE_FIRST_ROWS;
                let sample = match sample_kind {
                    UDD_SAMPLE_SPREAD => {
                        format!("{UDD_SCALE_SAMPLE_ROWS} rows sampled across the indexed file")
                    },
                    UDD_SAMPLE_WHOLE_FILE => "all its rows".to_string(),
                    _ => format!("its first {UDD_SCALE_SAMPLE_ROWS} rows"),
                };
                // exact is the path that just ran out of memory when approx was auto-enabled,
                // and indexing only helps when the sample was not already spread over the file
                let auto_note = if auto {
                    " --quantile-method approx was auto-enabled because exact quantiles would not \
                     fit in memory."
                } else {
                    ""
                };
                let overflowed = UDD_WEIGHTS_OVERFLOWED.load(std::sync::atomic::Ordering::Relaxed);
                if overflowed > 0 {
                    let fallback = if auto {
                        "drop the quantile statistics"
                    } else {
                        "use --quantile-method exact"
                    };
                    let advice = if !can_index {
                        let mut f = fallback.to_string();
                        f[..1].make_ascii_uppercase();
                        format!(" {f}.")
                    } else {
                        format!(
                            " Index the file (qsv index) so the sample spans the whole file, or \
                             {fallback}."
                        )
                    };
                    return fail_clierror!(
                        "--quantile-method approx: {overflowed} weight value(s) (counted per \
                         column) would overflow the weighted quantile sketch, because a column's \
                         total weight exceeded the range estimated from \
                         {sample}.{auto_note}{advice}"
                    );
                }
                let underflowed =
                    UDD_WEIGHTS_UNDERFLOWED.load(std::sync::atomic::Ordering::Relaxed);
                if underflowed > 0 {
                    // tiny weights dropped by the range limit are deliberate: heavy weights
                    // dominate the total, and a spread sample would pick the same scale
                    let index_helps =
                        can_index && !UDD_RANGE_LIMITED.load(std::sync::atomic::Ordering::Relaxed);
                    let advice = match (!index_helps, auto) {
                        (true, true) => String::new(),
                        (true, false) => {
                            " Use --quantile-method exact to include them.".to_string()
                        },
                        (false, true) => " Index the file (qsv index) so the sample spans the \
                                          whole file."
                            .to_string(),
                        (false, false) => " Index the file (qsv index) so the sample spans the \
                                           whole file, or use --quantile-method exact to include \
                                           them."
                            .to_string(),
                    };
                    let scale = UDD_WEIGHT_SCALE
                        .get()
                        .copied()
                        .unwrap_or(2f64.powi(UDD_MEDIAN_WEIGHT_LOG2));
                    let shares: Vec<(usize, f64)> = stats
                        .iter()
                        .enumerate()
                        .filter_map(|(i, s)| Some((i, s.tdigest.0.as_ref()?.dropped_share(scale)?)))
                        .collect();
                    // The scale is shared, but a column's weight is only its own numeric rows':
                    // one whose numbers all sit on dropped rows would get blank quantiles, so
                    // fail like an overflow instead of printing them.
                    let emptied: Vec<String> = shares
                        .iter()
                        .filter(|&&(_, share)| share >= 1.0)
                        .map(|&(i, _)| {
                            if rconfig.no_headers {
                                i.to_string()
                            } else {
                                headers.get(i).map_or_else(
                                    || i.to_string(),
                                    |h| String::from_utf8_lossy(h).into_owned(),
                                )
                            }
                        })
                        .collect();
                    if !emptied.is_empty() {
                        let fallback = if auto {
                            "drop the quantile statistics"
                        } else {
                            "use --quantile-method exact"
                        };
                        let fix = if index_helps {
                            format!(
                                " Index the file (qsv index) so the sample spans the whole file, \
                                 or {fallback}."
                            )
                        } else {
                            let mut f = fallback.to_string();
                            f[..1].make_ascii_uppercase();
                            format!(" {f}.")
                        };
                        return fail_clierror!(
                            "--quantile-method approx: every weight of column(s) {} is below \
                             {cutoff:.3e}, the smallest weight the sketch can hold at the scale \
                             chosen from the typical weight and estimated total of {sample}, so \
                             their quantiles would be blank.{auto_note}{fix}",
                            emptied.join(", "),
                            cutoff = 0.5 / scale
                        );
                    }
                    // many tiny weights can add up: show how much of a column they were
                    let worst_share = shares.iter().map(|&(_, s)| s).fold(0.0_f64, f64::max);
                    let share = if worst_share < 0.0001 {
                        "less than 0.01%".to_string()
                    } else {
                        format!("{:.2}%", worst_share * 100.0)
                    };
                    wwarn!(
                        "--quantile-method approx: ignored {underflowed} weight value(s) (counted \
                         per column) below {cutoff:.3e}, the smallest weight the sketch can hold \
                         at the scale chosen from the typical weight and estimated total of \
                         {sample}. They were {share} of the total weight in the most affected \
                         column.{auto_note}{advice}",
                        cutoff = 0.5 / scale
                    );
                }
            }

            // we cache the record count so we don't have to count the records again
            let _ = RECORD_COUNT.set(record_count);
            // log::info!("scanned {record_count} records...");

            let stats_sr_vec = args.stats_to_records(stats, args.flag_vis_whitespace);
            let mut work_br;

            // vec we use to compute dataset-level fingerprint hash
            let mut stats_br_vec: Vec<csv::ByteRecord> = Vec::with_capacity(stats_sr_vec.len());

            let stats_headers_sr = args.stats_headers();
            wtr.write_record(&stats_headers_sr)?;
            let fields = headers.iter().zip(stats_sr_vec);
            for (i, (header, stat)) in fields.enumerate() {
                let header = if rconfig.no_headers {
                    i.to_string().into_bytes()
                } else {
                    header.to_vec()
                };
                let stat = stat.iter().map(str::as_bytes);
                work_br = vec![&*header]
                    .into_iter()
                    .chain(stat)
                    .collect::<csv::ByteRecord>();
                wtr.write_record(&work_br)?;
                stats_br_vec.push(work_br);
            }

            // Always compute file-level metadata for JSON cache
            let ds_column_count = headers.len() as u64;
            let ds_filesize_bytes = fs::metadata(&path)?.len();

            // Compute hash of stats for data fingerprinting
            let stats_hash = {
                // the first FINGERPRINT_HASH_COLUMNS are used for the fingerprint hash
                let mut hash_input = Vec::with_capacity(FINGERPRINT_HASH_COLUMNS);

                // First, create a stable representation of the stats
                for record in &stats_br_vec {
                    // Take FINGERPRINT_HASH_COLUMNS columns only
                    for field in record.iter().take(FINGERPRINT_HASH_COLUMNS) {
                        let s = util::bytes_to_cow_str(field);
                        // Standardize number format
                        if let Ok(f) = s.parse::<f64>() {
                            hash_input.extend_from_slice(format!("{f:.10}").as_bytes());
                        } else {
                            hash_input.extend_from_slice(field);
                        }
                        hash_input.push(0x1F); // field separator
                    }
                    hash_input.push(b'\n');
                }

                // Add dataset stats
                hash_input.extend_from_slice(
                    format!("{record_count}\x1F{ds_column_count}\x1F{ds_filesize_bytes}\n")
                        .as_bytes(),
                );
                blake3::hash(hash_input.as_slice()).to_hex().to_string()
            };

            // populate file-level metadata in the stats args json
            current_stats_args.field_count = ds_column_count;
            current_stats_args.filesize_bytes = ds_filesize_bytes;
            current_stats_args.hash = FileHash { blake3: stats_hash };

            // update the stats args json metadata ===============
            // if the stats run took longer than the cache threshold and the threshold > 0,
            // cache the stats so we don't have to recompute it next time
            current_stats_args.compute_duration_ms = start_time.elapsed().as_millis() as u64;
            create_cache = create_cache
                || current_stats_args.compute_duration_ms > args.flag_cache_threshold as u64;

            // only init these info if we're creating a stats cache
            if create_cache {
                // safety: we know the path is a valid PathBuf, so we can use unwrap
                current_stats_args.canonical_input_path =
                    path.canonicalize()?.to_str().unwrap().to_string();
                current_stats_args.record_count = record_count;
                current_stats_args.date_generated = chrono::Utc::now().to_rfc3339();
            }
        }
    }

    wtr.flush()?;

    // record the original (unresolved) --dates-whitelist value (e.g. "sniff") in the cache
    // sidecar so a future "sniff" run on an unchanged file can reuse this sniff-resolved
    // whitelist instead of re-sniffing
    current_stats_args
        .flag_dates_whitelist_raw
        .clone_from(&args.flag_dates_whitelist);

    // remove the temp file we created to store stdin. Dropping the guard here keeps
    // the removal at exactly the same point as before on the success path, while the
    // guard itself still cleans up on any early return above. Removal is best-effort:
    // an externally-reaped temp file must not fail a run whose stats already succeeded.
    drop(stdin_tempfile_guard);

    let mut currstats_filename = if compute_stats {
        // we computed the stats, use the stats temp file
        stats_csv_tempfile_fname.clone()
    } else {
        // we didn't compute the stats, re-use the existing stats file
        // safety: we know the path is a valid PathBuf, so we can use unwrap
        stats_path(rconfig.path.as_ref().unwrap(), args.flag_weight.is_some())?
            .to_str()
            .unwrap()
            .to_owned()
    };

    // A stdin input has no stable path to key a cache on: the spill temp file gets a
    // fresh random name every run, so a cache written beside it can never be located
    // again, let alone reused. Writing one only orphans a <tempname>.stats.csv pair in
    // the temp dir - permanently so on builds without polars, which is where that dir
    // gets reaped.
    //
    // NOTE: the branch that used to stand here, keyed on rconfig.is_stdin(), was
    // unreachable - rconfig.path is repointed at the spill temp file far above this
    // point, so is_stdin() is always false by the time we get here.
    // `path` is cloned rather than moved out: `rconfig` is still needed inside this block to
    // resolve the autoindex's real (possibly converted-temp) location.
    if let Some(path) = rconfig.path.clone()
        && !input_was_stdin
    {
        // if we read from a file, copy the temp stats file to "<FILESTEM>.stats.csv" or
        // "<FILESTEM>.stats.weighted.csv"
        let mut stats_pathbuf = path.clone();
        if args.flag_weight.is_some() {
            stats_pathbuf.set_extension("stats.weighted.csv");
        } else {
            stats_pathbuf.set_extension("stats.csv");
        }
        // When the cache will be discarded, a fresh result can stay in its tempfile.
        // Otherwise install the CSV even below the time threshold: `moarstats` reads
        // it directly, without requiring a sidecar.
        //
        // Installing it without a sidecar is safe only because every path that reaches
        // here with a fresh recompute has already removed any stale sidecar via
        // remove_stats_cache_pair() - so a fresh stats.csv can never end up standing
        // behind a PREVIOUS run's sidecar. Do not install without preserving that.
        //
        // safety: we know the path is a valid PathBuf, so we can use unwrap
        if !discard_cache && currstats_filename != stats_pathbuf.to_str().unwrap() {
            // Installed as a derived artifact, not `fs::copy`: the stats CSV holds data values
            // (a string column's min/max, its mode/antimode), so it must never be readable by
            // anyone the input is not readable by. `fs::copy` also stamps the SOURCE's mode
            // onto the destination, and the source here is a 0600 tempfile - which is why
            // this file used to be owner-only always, by accident rather than design (#4619).
            // The rules are on `util::DerivedFile`. Its "keep the replaced file's mode" rule
            // never applies here: every recompute path removes the old pair first (see
            // remove_stats_cache_pair above), so the result is always `umask default & input`.
            let install_stats_csv = || -> CliResult<()> {
                let mut installed = util::DerivedFile::create(&path, &stats_pathbuf, "statscache")?;
                io::copy(&mut fs::File::open(&currstats_filename)?, &mut installed)?;
                installed.install()
            };
            // The stats are already computed and sitting in the tempfile the output stage
            // reads, so a cache this process is not allowed to write (a read-only directory
            // or mount) must not fail the run (#5214). Any other failure - a full disk, a
            // quota - still does. Without the CSV there is nothing for a sidecar or a JSONL
            // to describe, so neither is written. Only say so on stderr when a cache was
            // asked for or earned; otherwise every short run on a read-only input would nag.
            if let Err(e) = install_stats_csv() {
                // a caller that reads the stats CSV from disk needs it written, or it would
                // pick up whatever stale one is still there
                if cache_required || !util::is_write_denied(&e, &stats_pathbuf) {
                    return Err(e);
                }
                if create_cache {
                    wwarn!(
                        "Could not write the stats cache {}: {e}. Continuing without it.",
                        stats_pathbuf.display()
                    );
                } else {
                    log::warn!(
                        "Could not write the stats cache {}: {e}. Continuing without it.",
                        stats_pathbuf.display()
                    );
                }
                create_cache = false;
            }
        }

        if discard_cache {
            // if the cache threshold zero or is a negative number ending in 5,
            // delete both the index file and the stats cache file
            if autoindex_set {
                // `util::idx_path` APPENDS ".idx"; `with_extension("csv.idx")` REPLACED the
                // input's extension, so a `data.tsv` autoindex (written as `data.tsv.idx`) was
                // looked for at `data.csv.idx` and survived the cleanup it asked for. The
                // removal only log::warn!s on failure, so the leak was silent. It happened to
                // work for `.csv` inputs by coincidence.
                //
                // The index lives beside the path that was actually INDEXED, which for a
                // special-format input is the converted temp, not `path` (kept for stats-cache
                // naming). Before #4462 these inputs never autoindexed, so `path` was always
                // right; now they do, and using `path` would look for `data.csv.gz.idx`,
                // never find it, and log a spurious "Could not remove index file" warning on
                // every such run.
                //
                // `resolved_path()` is a cached read here, never a conversion. Two facts,
                // in this order: `autoindex_set` is only ever set on the compute path (inside
                // `if compute_stats`), and this cleanup block runs far BELOW the
                // `rconfig.indexed()` call on that path - which has already populated the
                // OnceLock by the time we get here. (The flag itself is set just BEFORE
                // `indexed()`, not after; it is the cleanup block's position that guarantees
                // the resolution, not the assignment's.) A cache-hit run leaves
                // `autoindex_set` false and never reaches this, so the run whose whole purpose
                // is to skip work does not decompress anything.
                let index_file = util::idx_path(
                    &rconfig
                        .resolved_path()
                        .ok()
                        .flatten()
                        .unwrap_or_else(|| path.clone()),
                );
                log::debug!("deleting index file: {}", index_file.display());
                if std::fs::remove_file(index_file.clone()).is_err() {
                    // fails silently if it can't remove the index file
                    log::warn!("Could not remove index file: {}", index_file.display());
                }
            }

            // If we're reusing the existing cache, currstats_filename points at the
            // very file we're about to delete. Copy it into our RAII temp file first
            // and repoint currstats_filename, so the output stage below (CSV stdout,
            // --output, --jsonl or --pretty-json) can still read the stats after the
            // cache is removed.
            if currstats_filename == stats_pathbuf.to_str().unwrap() {
                fs::copy(&currstats_filename, &stats_csv_tempfile_fname)?;
                currstats_filename = stats_csv_tempfile_fname;
            }

            // remove the stats cache file AND its sidecar, so no orphan of either is
            // left behind from a prior run
            remove_stats_cache_pair(&stats_pathbuf);
            create_cache = false;
        }

        if compute_stats && create_cache {
            // save the stats args to "<FILESTEM>.stats.csv.json"
            // if we computed the stats
            stats_pathbuf.set_extension("csv.json");
            // Canonicalize the directory, not the sidecar, which may not exist yet. Do not create
            // it to canonicalize it: if it links to the input, that truncates the input.
            // safety: we know the path is a valid PathBuf, so we can use unwrap
            current_stats_args.canonical_stats_path = stats_pathbuf
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."))
                .canonicalize()?
                .join(stats_pathbuf.file_name().unwrap())
                .to_str()
                .unwrap()
                .to_string();
            // Use platform-appropriate JSON serialization
            let json_string = cfg_select! {
                target_endian = "little" => simd_json::to_string_pretty(&current_stats_args)?,
                _ => serde_json::to_string_pretty(&current_stats_args)?,
            };
            // Installed as a derived artifact like the stats CSV above: it records the input's
            // canonical path, size, record count and BLAKE3 hash, so it must not be readable by
            // anyone the input is not readable by (#4619).
            let mut sidecar = util::DerivedFile::create(&path, &stats_pathbuf, "statsargs")?;
            sidecar.write_all(json_string.as_bytes())?;
            sidecar.install()?;

            // save the stats data to "<FILESTEM>.stats.csv.data.jsonl"
            if write_stats_jsonl {
                let mut stats_jsonl_pathbuf = stats_pathbuf.clone();
                stats_jsonl_pathbuf.set_extension("data.jsonl");
                util::csv_to_jsonl(
                    &currstats_filename,
                    &STATSDATA_TYPES_MAP,
                    &stats_jsonl_pathbuf,
                    b',', // cache is always CSV (comma-delimited)
                    &path,
                )?;
                // readers look the (unweighted) JSONL up beside the canonicalized input (#4697)
                if args.flag_weight.is_none() {
                    util::mirror_stats_jsonl_to_canonical(
                        &currstats_filename,
                        &stats_jsonl_pathbuf,
                        &path,
                        &path,
                    );
                }
            }
        } else if compute_stats {
            // If we installed a new stats.csv without writing a sidecar
            // for it, any sidecar still on disk describes a DIFFERENT run's args, and the
            // next run would validate against it and trust it - serving these stats as if
            // they had been computed with those args.
            //
            // The upstream recompute paths already drop the pair, but they are all gated
            // on `stats_file.exists()`, so a LONE sidecar (its CSV removed externally, or
            // by an interrupted run) is never inspected and never cleaned:
            //
            //   qsv stats f.csv -E -c 1      # pair written
            //   rm f.stats.csv               # lone sidecar survives
            //   qsv stats f.csv --typesonly  # validation skipped, sidecar untouched
            //   qsv stats f.csv -E           # sidecar validates -> typesonly served as -E
            //
            // Enforcing the invariant HERE, where the two files are actually written,
            // closes that hole and keeps it closed for any recompute path added later.
            //
            // Guarded on compute_stats: when the cache was reused (compute_stats false)
            // the sidecar is the one we just validated, and must survive.
            let orphaned_sidecar = stats_pathbuf.with_extension("csv.json");
            if orphaned_sidecar.exists()
                && let Err(e) = fs::remove_file(&orphaned_sidecar)
            {
                log::warn!(
                    "Could not remove orphaned stats cache sidecar {}: {e:?}",
                    orphaned_sidecar.display()
                );
            }
        } else if write_stats_jsonl && create_cache {
            // Cache HIT with --stats-jsonl. The jsonl is written only inside the
            // compute-and-cache branch above, and StatsArgs has no flag_stats_jsonl field, so
            // the args comparison passes and compute_stats stays false. That made the flag a
            // silent no-op on a warm cache:
            //
            //   qsv stats -c 1 foo.csv                 # builds a valid cache
            //   qsv stats -c 1 --stats-jsonl foo.csv   # cache hit -> no .data.jsonl at all
            //
            // despite the flag documenting that it preemptively creates that file for the
            // "smart" commands (schema, frequency, tojsonl).
            //
            // Regenerate when the jsonl is ABSENT, or when it PREDATES the sidecar beside it -
            // an earlier run can refresh <FILESTEM>.stats.csv and its sidecar without
            // --stats-jsonl, leaving a jsonl that no longer describes them. Keeping that one
            // would hand back a stale cache from a flag whose whole purpose is to produce a
            // current one.
            //
            // A jsonl NEWER than the sidecar is preserved, as is one with no sidecar at all:
            // that is the stats-then-moarstats ordering, where `moarstats` has rewritten this
            // file from its EXTENDED stats and rebuilding it would silently downgrade the
            // richer cache. Same rule as util::stats_jsonl_predates_stats_cache applies on the
            // read side, so the two cannot disagree about what "stale" means.
            let stats_jsonl_pathbuf = stats_pathbuf.with_extension("csv.data.jsonl");
            let sidecar_pathbuf = stats_pathbuf.with_extension("csv.json");
            let mtime_of = |p: &std::path::Path| fs::metadata(p).and_then(|m| m.modified()).ok();
            let regenerate_jsonl =
                match (mtime_of(&stats_jsonl_pathbuf), mtime_of(&sidecar_pathbuf)) {
                    // absent - the R1 case the flag exists for
                    (None, _) => true,
                    // predates the cache it claims to describe
                    (Some(jsonl), Some(sidecar)) => sidecar > jsonl,
                    // no sidecar provenance - decline to judge, preserve (moarstats)
                    (Some(_), None) => false,
                };
            // best-effort: a valid cache in a directory that can no longer be written to
            // still answers this run (#5214)
            if regenerate_jsonl
                && let Err(e) = util::csv_to_jsonl(
                    &currstats_filename,
                    &STATSDATA_TYPES_MAP,
                    &stats_jsonl_pathbuf,
                    b',', // cache is always CSV (comma-delimited)
                    &path,
                )
            {
                if !util::is_write_denied(&e, &stats_jsonl_pathbuf) {
                    return Err(e);
                }
                wwarn!(
                    "Could not write {}: {e}. Continuing without it.",
                    stats_jsonl_pathbuf.display()
                );
            }
            // a cache hit through a symlink must prewarm the canonical JSONL too (#4697)
            if args.flag_weight.is_none() {
                util::mirror_stats_jsonl_to_canonical(
                    &currstats_filename,
                    &stats_jsonl_pathbuf,
                    &path,
                    &path,
                );
            }
        }
    }

    // later runs would serve what is written over a stats cache as the cached stats
    if let (Some(output), Some(path)) = (&args.flag_output, &rconfig.path) {
        let weighted = args.flag_weight.is_some();
        for cache_weighted in [false, true] {
            let cache_file = stats_path(path, cache_weighted)?;
            if !same_file::is_same_file(output, &cache_file).unwrap_or(false) {
                continue;
            }
            if args.flag_jsonl || args.flag_pretty_json {
                return fail_incorrectusage_clierror!(
                    "Cannot write JSON to {output}: it is the stats cache, which must stay CSV."
                );
            }
            // without its sidecar, the other variant's CSV is never served as a cache
            if cache_weighted != weighted && cache_file.with_extension("csv.json").exists() {
                return fail_incorrectusage_clierror!(
                    "Cannot write {} stats to {output}: it is the {} stats cache.",
                    if weighted { "weighted" } else { "unweighted" },
                    if cache_weighted {
                        "weighted"
                    } else {
                        "unweighted"
                    },
                );
            }
        }
    }

    if args.flag_jsonl || args.flag_pretty_json {
        // JSON stdout output mode: emit the per-column stats as JSON Lines (--jsonl)
        // or a single pretty JSON array (--pretty-json), reusing the same serialization
        // the --stats-jsonl sidecar uses. The stats cache CSV is always comma-delimited.
        // Respects --output: when set, the JSON is written to the file instead of stdout.
        let emit = |writer: &mut dyn io::Write| -> CliResult<()> {
            // dyn dispatch is fine here: this runs once over the tiny stats result
            // (one row per column), not the input data.
            if args.flag_pretty_json {
                util::csv_to_json_array_writer(
                    &currstats_filename,
                    &STATSDATA_TYPES_MAP,
                    writer,
                    b',',
                )
            } else {
                util::csv_to_jsonl_writer(&currstats_filename, &STATSDATA_TYPES_MAP, writer, b',')
            }
        };
        if let Some(output) = &args.flag_output {
            let mut writer = io::BufWriter::new(fs::File::create(output)?);
            emit(&mut writer)?;
        } else {
            let stdout = io::stdout();
            let mut writer = io::BufWriter::new(stdout.lock());
            emit(&mut writer)?;
        }
        return Ok(());
    }

    if stdout_output_flag {
        // if we're outputting to stdout, copy the stats file to stdout
        let stdout = io::stdout();
        let mut handle = stdout.lock();
        if output_delim == b',' {
            let currstats = fs::read_to_string(currstats_filename)?;
            handle.write_all(currstats.as_bytes())?;
        } else {
            // output has a non-comma delimiter, convert from CSV cache
            util::csv_to_delimited_writer(&currstats_filename, &mut handle, output_delim)?;
        }
        handle.flush()?;
    } else if let Some(output) = args.flag_output {
        // if we're outputting to a file, copy the stats file to the output file
        // by identity, not name: copying the cache onto an alias of itself would empty it
        if !same_file::is_same_file(&currstats_filename, &output).unwrap_or(false) {
            if output_delim == b',' && !snappy {
                // same format as cache - just copy the file
                fs::copy(currstats_filename, output)?;
            } else {
                // output needs delimiter conversion and/or Snappy compression;
                // use Config so .sz extension is handled transparently
                let out_config =
                    Config::new(Some(output).as_ref()).delimiter(Some(Delimiter(output_delim)));
                let mut out_wtr = out_config.writer()?;

                let in_file = fs::File::open(currstats_filename)?;
                let mut in_rdr = csv::ReaderBuilder::new()
                    .has_headers(true)
                    .from_reader(in_file);

                let headers = in_rdr.headers()?.clone();
                out_wtr.write_record(&headers)?;
                for result in in_rdr.records() {
                    out_wtr.write_record(&result?)?;
                }
                out_wtr.flush()?;
            }
        }
    }

    Ok(())
}

/// Merge per-chunk results in CHUNK order, failing if any chunk never arrives.
///
/// Merging in chunk order rather than completion order is required, not stylistic: the
/// order-dependent stats (`sortiness` / `sort_order` pair counts at chunk boundaries) are only
/// deterministic - and only equal to the sequential result - when chunks are folded in file
/// order. Completion-order merging made `sortiness` vary from run to run.
///
/// Merging happens INCREMENTALLY as results arrive: each chunk is folded in (and freed) as soon
/// as every earlier chunk has been merged. Workers start in chunk order, so results arrive
/// roughly in order and the out-of-order buffer stays small - collecting everything first would
/// hold all `nchunks` results resident simultaneously.
///
/// # The chunk-count check
///
/// A worker that panics - a corrupt, stale or concurrently-deleted index is the realistic cause,
/// and the worker's `expect()`s anticipate exactly that - never sends its chunk. The receive loop
/// then simply ends when the last sender drops. Without this check that is SILENT: every later
/// chunk stays stranded in `pending`, `next_chunk` stops at the gap, and the caller gets a prefix
/// of the file's statistics - or, when chunk 0 is the one that died, an EMPTY result. `run()` then
/// wrote, printed and CACHED that partial answer with exit code 0, so a subsequent run would reuse
/// statistics computed from a fraction of the file.
///
/// This is live in shipped binaries, not a debug-only artifact: the release profiles build with
/// `panic = "unwind"`, so a panicking pool worker unwinds its own thread and leaves the process
/// running.
fn merge_chunks_in_order<T: Commute + Send>(
    recv: &crossbeam_channel::Receiver<(usize, Vec<T>)>,
    nchunks: usize,
) -> CliResult<Vec<T>> {
    let mut pending: HashMap<usize, Vec<T>> = HashMap::default();
    let mut next_chunk = 0_usize;
    let mut merged: Option<Vec<T>> = None;

    for (i, chunk_stats) in recv {
        pending.insert(i, chunk_stats);
        while let Some(chunk_stats) = pending.remove(&next_chunk) {
            match merged {
                // Merge column-by-column in parallel: columns are independent, and each
                // column still sees chunks in file order, so results are identical to a
                // serial merge. This keeps the merge from becoming a serial tail - merging
                // a high-cardinality column's Frequencies map hash-inserts every unique
                // value of the incoming chunk.
                Some(ref mut m) => m
                    .par_iter_mut()
                    .zip(chunk_stats)
                    .for_each(|(acc, chunk_col)| acc.merge(chunk_col)),
                None => merged = Some(chunk_stats),
            }
            next_chunk += 1;
        }
    }

    if next_chunk != nchunks {
        return fail_clierror!(
            "Parallel stats is incomplete - only {next_chunk} of {nchunks} chunks were merged \
             ({stranded} arrived but could not be merged in order). A worker failed, most likely \
             because the index is corrupt, stale, or was deleted while stats was running. \
             Refusing to write partial statistics. Re-create the index with `qsv index` or re-run \
             with --jobs 1.",
            stranded = pending.len()
        );
    }

    // unreachable while nchunks >= 1 (the caller routes idx_count == 0 to sequential_stats), but
    // returning an error beats the `unwrap_or_default()` this replaced, which turned "no chunks
    // at all" into a silently empty - and cacheable - result.
    merged.ok_or_else(|| CliError::Other("Parallel stats produced no chunks to merge.".to_string()))
}

impl Args {
    /// Computes statistics for CSV data using a single-threaded sequential approach.
    ///
    /// This function processes the entire CSV file in a single thread, reading all records
    /// sequentially and computing statistics for each column. It's suitable for smaller datasets
    /// or when parallel processing overhead would be counterproductive.
    ///
    /// # Arguments
    ///
    /// * `whitelist` - A comma-separated list of column names for date inference, or "all" for all
    ///   columns
    ///
    /// # Returns
    ///
    /// * `Ok((csv::ByteRecord, Vec<Stats>))` - A tuple containing the CSV headers and computed
    ///   statistics
    /// * `Err(CliError)` - If there's an error reading the CSV or computing statistics
    ///
    /// # Process Flow
    ///
    /// 1. **Setup**: Creates a CSV reader with the configured settings
    /// 2. **Headers**: Reads and processes the CSV headers, applying column selection
    /// 3. **Date Inference**: Initializes date inference flags based on the whitelist
    /// 4. **Computation**: Processes all records sequentially to compute statistics
    /// 5. **Return**: Returns headers, computed statistics, and the number of records read
    ///
    /// `capacity_hint` is ONLY a preallocation hint for the per-column accumulators; it is
    /// never a read limit and is deliberately NOT the value reported back. The returned
    /// count comes from the compute pass itself, so the caller's `record_count` always
    /// matches the records actually accumulated even when the hint was obtained from a
    /// counter with different blank-line semantics (see the note in `run()`).
    ///
    /// # Performance Characteristics
    ///
    /// * **Memory**: Processes records one at a time, keeping memory usage low
    /// * **CPU**: Single-threaded, no parallelization overhead
    /// * **I/O**: Sequential file reading, good for streaming data
    /// * **Best for**: Small to medium datasets, when simplicity is preferred
    ///
    /// # Error Handling
    ///
    /// * CSV parsing errors are propagated as `CliError`
    /// * Date inference initialization errors are handled
    /// * File I/O errors are wrapped in appropriate error types
    ///
    /// # `rconfig`
    ///
    /// MUST be the caller's already-resolved Config, never a fresh `self.rconfig()`. A
    /// special-format input converts to a temp file on first read and each Config resolves its
    /// OWN temp, so rebuilding one here would convert the input a second time. See the
    /// invariant comment in `run()`.
    fn sequential_stats(
        &self,
        whitelist: &str,
        capacity_hint: u64,
        rconfig: &Config,
    ) -> CliResult<(csv::ByteRecord, Vec<Stats>, u64)> {
        let mut rdr = rconfig.reader()?;
        let full_headers = rdr.byte_headers()?.clone();

        // Find weight column index and exclude it from selection
        let (weight_col_idx, sel, headers) =
            self.process_headers_with_weight_exclusion(&full_headers, rconfig)?;

        // after any OOM auto-enable, so it also covers an auto-selected approx engine
        #[cfg(not(target_endian = "big"))]
        if let Some(widx) = weight_col_idx
            && self.flag_quantile_method.eq_ignore_ascii_case("approx")
        {
            init_udd_weight_scale(rconfig, widx)?;
        }

        init_date_inference(self.flag_infer_dates, &headers, whitelist)?;

        // capacity_hint is only a capacity hint for the per-column accumulators;
        // the read limit stays usize::MAX so we always process the whole file.
        // The count we RETURN comes from the pass itself, never from the hint.
        // With more than one job available, overlap CSV parsing with stats
        // accumulation via a two-thread pipeline - records are processed in
        // arrival order, so results are bit-identical to the single-threaded
        // path. --jobs 1 keeps everything on one thread.
        let (stats, records_read, read_err) = if util::njobs(self.flag_jobs) > 1 {
            self.compute_pipelined(&sel, rdr, capacity_hint as usize, weight_col_idx)
        } else {
            self.compute(
                &sel,
                &mut rdr,
                usize::MAX,
                capacity_hint as usize,
                weight_col_idx,
            )
        };
        // a read error means `stats` only covers the records before it. Fail with the csv
        // error instead of reporting statistics for a truncated scan (#4611).
        if let Some(e) = read_err {
            return Err(util::csv_read_error(&e));
        }
        Ok((headers, stats, records_read as u64))
    }

    /// Computes statistics for CSV data using a multi-threaded parallel approach.
    ///
    /// This function processes the CSV file using multiple threads, dividing the work into
    /// chunks and processing each chunk in parallel. It requires an index file to enable
    /// random access to CSV records. For optimal performance on large datasets.
    ///
    /// # Arguments
    ///
    /// * `whitelist` - A comma-separated list of column names for date inference, or "all" for all
    ///   columns
    /// * `idx_count` - The number of records in the CSV file (from the index)
    ///
    /// # Returns
    ///
    /// * `Ok((csv::ByteRecord, Vec<Stats>))` - A tuple containing the CSV headers and computed
    ///   statistics
    /// * `Err(CliError)` - If there's an error reading the CSV or computing statistics
    ///
    /// # Process Flow
    ///
    /// 1. **Validation**: Falls back to sequential processing if `idx_count` is 0
    /// 2. **Setup**: Creates a CSV reader and processes headers
    /// 3. **Date Inference**: Initializes date inference flags based on the whitelist
    /// 4. **Parallelization**: Divides work into chunks based on available jobs
    /// 5. **Thread Pool**: Creates worker threads to process chunks concurrently
    /// 6. **Indexed Access**: Uses CSV index for random access to record chunks
    /// 7. **Merging**: Combines results from all threads using the `Commute` trait
    /// 8. **Return**: Returns headers and merged statistics
    ///
    /// # Performance Characteristics
    ///
    /// * **Memory**: Higher memory usage due to parallel processing
    /// * **CPU**: Multi-threaded, utilizes all available CPU cores
    /// * **I/O**: Random access via index, may have higher I/O overhead
    /// * **Best for**: Large datasets, when CPU utilization is important
    ///
    /// # Threading Details
    ///
    /// * Uses `ThreadPool` with number of jobs from `self.flag_jobs`
    /// * Chunk size is calculated based on total records and number of jobs
    /// * Each thread processes a contiguous chunk of records
    /// * Results are merged incrementally, in chunk order
    ///
    /// # Safety Considerations
    ///
    /// * Requires a valid CSV index file for random access
    /// * Uses unsafe code for performance-critical operations
    /// * Thread safety is ensured through channel-based communication
    /// * Index seeking operations are wrapped in `expect()` for better error messages
    ///
    /// # Fallback Behavior
    ///
    /// * Automatically falls back to `sequential_stats` when `idx_count` is 0
    /// * This handles edge cases where parallel processing isn't beneficial
    fn parallel_stats(
        &self,
        whitelist: &str,
        idx_count: u64,
        rconfig: &Config,
    ) -> CliResult<(csv::ByteRecord, Vec<Stats>, u64)> {
        // N.B. This method doesn't handle the case when the number of records
        // is zero correctly. So we use `sequential_stats` instead.
        if idx_count == 0 {
            return self.sequential_stats(whitelist, 0, rconfig);
        }

        // Retain freed jemalloc pages for the duration of this parallel run when it
        // builds many Frequencies hashmaps (cardinality / mode / antimode). No-op
        // when background_thread is active or QSV_NO_ALLOC_TUNING is set. Guarded on
        // the extended-stats flags so plain streaming stats don't pay the extra RSS.
        if self.flag_everything || self.flag_cardinality || self.flag_mode {
            util::retain_alloc_pages_for_aggregation();
        }

        let mut rdr = rconfig.reader()?;
        let full_headers = rdr.byte_headers()?.clone();

        // Find weight column index and exclude it from selection
        let (weight_col_idx, sel, headers) =
            self.process_headers_with_weight_exclusion(&full_headers, rconfig)?;

        // after any OOM auto-enable, so it also covers an auto-selected approx engine
        #[cfg(not(target_endian = "big"))]
        if let Some(widx) = weight_col_idx
            && self.flag_quantile_method.eq_ignore_ascii_case("approx")
        {
            init_udd_weight_scale(rconfig, widx)?;
        }

        init_date_inference(self.flag_infer_dates, &headers, whitelist)?;

        let njobs = util::njobs(self.flag_jobs);

        // Read memory limit from environment variable
        // If QSV_STATS_CHUNK_MEMORY_MB is set and can be parsed as a positive u64, set max chunk
        // memory. If QSV_STATS_CHUNK_MEMORY_MB is not set, use 0 (dynamic sizing).
        // If QSV_STATS_CHUNK_MEMORY_MB is set to -1, any non-positive value, or any value that
        // cannot be parsed as u64, use CPU-based chunking (None).
        let max_chunk_memory_mb = if let Ok(val) = std::env::var("QSV_STATS_CHUNK_MEMORY_MB") {
            // if valid, set max chunk memory
            // if invalid or non-positive, use CPU-based chunking
            atoi_simd::parse::<u64, false, false>(val.as_bytes()).ok()
        } else {
            Some(0) // default to dynamic sizing
        };

        // Get WhichStats configuration
        let which_stats = self.which_stats();

        // Check if non-streaming stats are enabled (require memory-aware chunking)
        let needs_memory_aware_chunking =
            which_stats.needs_memory_aware_chunking() && max_chunk_memory_mb.is_some();

        let (chunking_mode_info, chunk_size) = if needs_memory_aware_chunking {
            // Sample records for memory estimation
            let sample_records = util::sample_records(rconfig, 1000);

            // Calculate memory-aware chunk size
            let chunk_size = calculate_memory_aware_chunk_size(
                idx_count,
                njobs,
                max_chunk_memory_mb,
                &which_stats,
                sample_records.as_deref(),
            );
            // Estimate average record size from samples if available
            let avg_record_size = if let Some(samples) = sample_records {
                calculate_avg_record_size(&samples, &which_stats)
            } else {
                1024
            };

            let estimated_memory_mb =
                estimate_chunk_memory(chunk_size, avg_record_size, &which_stats, headers.len())
                    / (1024 * 1024);

            // Exact mode/cardinality tables hold every distinct value of every column, and a
            // parallel run briefly holds per-chunk copies too. Point users at the cap when the
            // whole-file estimate won't fit, instead of letting a large run swap or get killed.
            let whole_file_estimate = estimate_chunk_memory(
                idx_count as usize,
                avg_record_size,
                &which_stats,
                headers.len(),
            );
            let mut sys = sysinfo::System::new();
            sys.refresh_memory();
            if let Some(warning) = mode_memory_warning(
                whole_file_estimate as u64,
                sys.available_memory(),
                &which_stats,
            ) {
                wwarn!("{warning}");
            }

            // Safety: max_chunk_memory_mb is guaranteed Some(...) here since
            // needs_memory_aware_chunking requires max_chunk_memory_mb.is_some()
            let chunking_mode = if max_chunk_memory_mb.unwrap_or(0) == 0 {
                "dynamic (auto)"
            } else {
                "fixed limit"
            };

            (
                format!(
                    "Memory-aware chunking ({chunking_mode}): chunk_size={chunk_size}, \
                     estimated_memory_mb={estimated_memory_mb:.2}"
                ),
                chunk_size,
            )
        } else {
            // CPU-based chunking
            let chunk_size = util::chunk_size(idx_count as usize, njobs);
            (
                format!("CPU-based chunking: chunk_size={chunk_size}"),
                chunk_size,
            )
        };

        let nchunks = util::num_of_chunks(idx_count as usize, chunk_size);
        log::info!("({chunking_mode_info}) nchunks={nchunks}");

        let pool = ThreadPool::new(njobs);
        let (send, recv) = crossbeam_channel::bounded(nchunks);
        let args = Arc::new(self.clone());
        // First CSV read error seen by any worker. A ragged file cannot be indexed, so this
        // path is normally unreachable for malformed input - but a stale index that still
        // looks fresh (an in-place edit that preserves size and mtime) reaches it, as does a
        // plain mid-chunk I/O error, which no input validation rules out (#4611).
        let read_err: Arc<OnceLock<String>> = Arc::new(OnceLock::new());
        for i in 0..nchunks {
            let (send, args, sel) = (send.clone(), Arc::clone(&args), sel.clone());
            let read_err = Arc::clone(&read_err);
            // CLONE the resolved Config - never rebuild it with `args.rconfig()`. The clone
            // shares the `Arc<OnceLock>` holding a special-format input's converted temp, so
            // every worker re-opens the index next to the SAME temp the parent indexed. A
            // fresh Config would resolve a different temp with no index beside it and panic
            // in the expect() below (issues #4446 / #4462).
            let rconf = rconfig.clone();
            let weight_idx: Option<usize> = weight_col_idx;
            pool.execute(move || {
                // The parent verified the index exists before chunking, but it can be
                // deleted or invalidated in between (TOCTOU) - notably by a concurrent
                // run cleaning up its autoindex. Fail loudly with actionable info like
                // the seek() below, rather than hitting undefined behavior.
                let mut idx = rconf
                    .indexed()
                    .expect("Failed to re-open index for parallel stats.")
                    .expect("Index is no longer available for parallel stats.");
                // safety: seek() is safe as we know we have an index file
                // we do an expect() here so that it triggers a human-panic
                // with some actionable info if the index is corrupted
                idx.seek((i * chunk_size) as u64)
                    .expect("Index seek failed.");
                // Indexed DerefMuts to csv::Reader, so compute reads the chunk
                // directly with a reused ByteRecord (no per-record allocation).
                // chunk_size doubles as the capacity hint: each worker only ever
                // accumulates one chunk's worth of values, so hinting the full
                // file row count here would balloon RSS x nchunks.
                // .0 = the chunk's Stats; the per-chunk record count is not
                // needed here - the index count is authoritative for this path
                let (chunk_stats, _, chunk_read_err) =
                    args.compute(&sel, &mut idx, chunk_size, chunk_size, weight_idx);
                if let Some(e) = chunk_read_err {
                    // record the error (first one wins) and deliberately DON'T send, so the
                    // chunk gap makes merge_chunks_in_order refuse to build a partial result.
                    let _ = read_err.set(util::csv_read_error(&e).to_string());
                    return;
                }
                // send only fails if the receiver is already gone, in which case the
                // merge loop has ended and there is nobody left to hand this chunk to.
                // Drop it deliberately instead of relying on an unchecked unwrap.
                let _ = send.send((i, chunk_stats));
            });
        }
        drop(send);
        // Merge in CHUNK order, not completion order. Order-dependent stats
        // (sortiness/sort_order pair counts at chunk boundaries) are only
        // deterministic - and only equal to the sequential result - when
        // chunks are merged in file order. Completion-order merging made
        // sortiness vary from run to run.
        //
        // Merge INCREMENTALLY as results arrive: each chunk's Stats are folded
        // in (and freed) as soon as all earlier chunks have been merged.
        // Workers start in chunk order, so results arrive roughly in order and
        // the out-of-order buffer stays small - collecting everything before
        // merging would hold all nchunks results resident simultaneously.
        // idx_count is authoritative here: the chunks partition exactly that many
        // records, so it already equals the number of records accumulated.
        let merged = merge_chunks_in_order(&recv, nchunks);
        // check the read error BEFORE the merge result: a worker that hit a CSV error skipped
        // its send, so the merge fails with a generic missing-chunk message. Report the real
        // csv error instead.
        if let Some(e) = read_err.get() {
            return fail_clierror!("{e}");
        }
        Ok((headers, merged?, idx_count))
    }

    /// Converts a vector of `Stats` objects into CSV records for output.
    ///
    /// This function processes all computed statistics in parallel, converting each `Stats`
    /// object into a `csv::StringRecord` that can be written to the output file. The
    /// conversion is done using a thread pool for better performance on large datasets.
    ///
    /// # Arguments
    ///
    /// * `stats` - Vector of computed statistics for each column
    /// * `visualize_ws` - Whether to visualize whitespace characters in string outputs
    ///
    /// # Returns
    ///
    /// A vector of `csv::StringRecord` objects, one for each column's statistics
    ///
    /// # Process
    ///
    /// 1. **Setup**: Pre-allocates vectors and creates thread pool
    /// 2. **Parallel Processing**: Each `Stats` object is converted to a record in parallel
    /// 3. **Channel Communication**: Uses bounded channels for thread-safe communication
    /// 4. **Collection**: Gathers all converted records into the final vector
    ///
    /// # Performance
    ///
    /// * Uses thread pool with number of jobs from `self.flag_jobs`
    /// * Each `Stats` object is processed in its own thread
    /// * Bounded channels prevent memory explosion
    /// * Pre-allocated vectors reduce memory allocations
    ///
    /// # Safety
    ///
    /// * Uses unsafe code for performance-critical operations
    /// * Channel communication is thread-safe
    /// * Bounds checking is avoided where safe
    fn stats_to_records(&self, stats: Vec<Stats>, visualize_ws: bool) -> Vec<csv::StringRecord> {
        let round_places = self.flag_round;
        let infer_boolean = self.flag_infer_boolean;
        let mut records = Vec::with_capacity(stats.len());
        records.extend(repeat_n(csv::StringRecord::new(), stats.len()));
        let pool = ThreadPool::new(util::njobs(self.flag_jobs));
        let mut results = Vec::with_capacity(stats.len());
        for mut stat in stats {
            let (send, recv) = crossbeam_channel::bounded(0);
            results.push(recv);
            pool.execute(move || {
                // safety: this will only return an Error if the channel has been disconnected
                // which will not happen in this case
                send.send(stat.to_record(round_places, infer_boolean, visualize_ws))
                    .unwrap();
            });
        }
        for (i, recv) in results.into_iter().enumerate() {
            // safety: results.len() == records.len() so we know the index is valid
            // and doesn't require a bounds check.
            // The unwrap on recv.recv() is safe as the channel is bounded
            unsafe {
                *records.get_unchecked_mut(i) = recv.recv().unwrap();
            }
        }
        records
    }

    /// Computes statistics for CSV data read directly from a CSV reader.
    ///
    /// This function reads up to `limit` records from the reader and computes
    /// comprehensive statistics for each column. It's the core computation engine
    /// used by both sequential and parallel processing approaches.
    ///
    /// It reads records with `read_byte_record` into a single reused `ByteRecord`,
    /// avoiding the per-record allocation + copy that the `ByteRecords` iterator
    /// incurs (its `next()` clones the internal record for each row).
    ///
    /// # Arguments
    ///
    /// * `sel` - Column selection configuration
    /// * `rdr` - CSV reader positioned at the first record to process
    /// * `limit` - Maximum number of records to process (`usize::MAX` for all)
    /// * `expected_rows` - Expected number of records, used ONLY as a capacity hint for the
    ///   per-column accumulators (never as a read limit, so an inexact estimate cannot affect
    ///   results)
    /// * `weight_col_idx` - Optional index of the weight column
    ///
    /// # Returns
    ///
    /// A tuple of (a vector of `Stats` objects, one for each selected column; the number of
    /// records actually read). The count is the authoritative record count for the
    /// unindexed path - see the note in `run()`.
    ///
    /// # Process
    ///
    /// 1. **Initialization**: Creates `Stats` objects for each selected column
    /// 2. **Record Processing**: Reads records into a reused buffer
    /// 3. **Field Processing**: For each record, processes selected fields
    /// 4. **Statistics Accumulation**: Updates statistics for each field
    /// 5. **Type Inference**: Automatically detects data types during processing
    ///
    /// # Performance Optimizations
    ///
    /// * **Inline**: Function is marked as `#[inline]` for performance
    /// * **Unsafe Operations**: Uses unsafe code for bounds checking avoidance
    /// * **Memory Reuse**: One `ByteRecord` is reused for all rows - zero per-record allocations in
    ///   the hot loop
    /// * **Hot Loop Optimization**: Critical path is optimized for speed
    /// * **Register Usage**: Frequently accessed variables are kept in registers
    ///
    /// # Safety Considerations
    ///
    /// * Uses unsafe code for performance-critical operations
    /// * Assumes `INFER_DATE_FLAGS` is properly initialized
    /// * Bounds checking is avoided where safe
    ///
    /// Returns `(stats, records_read, read_err)`. A `Some(read_err)` means the scan stopped early
    /// on a CSV error, so `stats` is PARTIAL and the caller MUST fail instead of reporting it.
    #[inline]
    fn compute<R: std::io::Read>(
        &self,
        sel: &Selection,
        rdr: &mut csv::Reader<R>,
        limit: usize,
        expected_rows: usize,
        weight_col_idx: Option<usize>,
    ) -> (Vec<Stats>, usize, Option<csv::Error>) {
        let sel_len = sel.len();
        let mut stats = self.new_stats(sel_len, expected_rows);

        // safety: we know INFER_DATE_FLAGS is Some because we called init_date_inference
        let infer_date_flags = INFER_DATE_FLAGS.get().unwrap();

        // so we don't need to get infer_boolean/prefer_dmy from big args struct for each iteration
        // and hopefully the compiler will optimize this and use registers in the hot loop
        let infer_boolean = self.flag_infer_boolean;
        let prefer_dmy = self.flag_prefer_dmy;

        // one reused record buffer for the entire scan - read_byte_record fills it
        // in place, so the hot loop does no per-record heap allocation
        let mut row = csv::ByteRecord::new();
        let mut records_read = 0_usize;
        // the first CSV read error, if any. `stats` used to `unwrap_unchecked()` here, which is
        // undefined behavior on the Err a ragged record produces (#4611). The Err arm only
        // stashes the error and breaks, so the cold path stays out of the hot loop.
        let mut read_err: Option<csv::Error> = None;
        while records_read < limit {
            match rdr.read_byte_record(&mut row) {
                Ok(true) => {},
                Ok(false) => break,
                Err(e) => {
                    read_err = Some(e);
                    break;
                },
            }
            records_read += 1;

            Self::add_row(
                &mut stats,
                sel,
                &row,
                weight_col_idx,
                infer_date_flags,
                infer_boolean,
                prefer_dmy,
            );
        }
        (stats, records_read, read_err)
    }

    /// Processes one CSV record: extracts the optional weight and feeds every
    /// selected field into its column's `Stats` accumulator.
    ///
    /// This is the per-row hot loop, shared by `compute` (single reused buffer)
    /// and `compute_pipelined` (reader-thread batches) so it has exactly one
    /// implementation.
    #[allow(clippy::inline_always)]
    #[inline(always)]
    fn add_row(
        stats: &mut [Stats],
        sel: &Selection,
        row: &csv::ByteRecord,
        weight_col_idx: Option<usize>,
        infer_date_flags: &[bool],
        infer_boolean: bool,
        prefer_dmy: bool,
    ) {
        // Extract weight value if weight column is specified.
        // Per the --weight docs, a missing or non-numeric weight defaults to 1.0.
        //
        // NON-FINITE counts as non-numeric here. fast_float2 parses "NaN" and "inf"
        // SUCCESSFULLY, so `unwrap_or(1.0)` never fired for them and the value flowed into the
        // accumulators: NaN then slipped past `add_weighted`'s `w <= 0.0` guard (every NaN
        // comparison is false) and permanently poisoned sum_weights and weighted_mean, so
        // weighted mean/sem/stddev/variance/cv for the ENTIRE column came out NaN. The sibling
        // guard (the weighted-quantile buffer) uses `weight > 0.0`, which
        // NaN fails, so it silently dropped the row instead - the same cell making the
        // moments disagree with the quantiles.
        let weight = weight_col_idx.map_or(1.0, |widx| parse_weight(row, widx));

        // safety: INFER_DATE_FLAGS is initialized with one flag per selected
        // column, so it has the same size as the selection - no bounds checks
        debug_assert_eq!(infer_date_flags.len(), sel.len());
        let mut i = 0;
        unsafe {
            for field in sel.select(row) {
                stats.get_unchecked_mut(i).add(
                    field,
                    weight,
                    *infer_date_flags.get_unchecked(i),
                    infer_boolean,
                    prefer_dmy,
                );
                i += 1;
            }
        }
    }

    /// Feeds a batch of rows into `stats`, splitting the columns across the rayon pool.
    ///
    /// Each column's `Stats` is independent and still sees its values in row order, so the
    /// result is identical to calling `add_row` for each row in turn - including the
    /// order-dependent state (sortiness, first/last values, t-digest). The caller must only
    /// pass rows that hold every selected field: `Selection::select` stops at the first
    /// missing field, which a column-wise loop can't reproduce.
    #[allow(clippy::too_many_arguments)]
    fn add_batch_by_column(
        stats: &mut [Stats],
        sel: &Selection,
        rows: &[csv::ByteRecord],
        weight_col_idx: Option<usize>,
        weights: &mut Vec<f64>,
        infer_date_flags: &[bool],
        infer_boolean: bool,
        prefer_dmy: bool,
        min_cols_per_task: usize,
    ) {
        // parse each row's weight once, not once per column
        weights.clear();
        if let Some(widx) = weight_col_idx {
            weights.extend(rows.iter().map(|row| parse_weight(row, widx)));
        }
        let weights = &*weights;
        stats
            .par_iter_mut()
            .with_min_len(min_cols_per_task)
            .enumerate()
            .for_each(|(col, col_stats)| {
                let field_idx = sel[col];
                let infer_dates = infer_date_flags[col];
                if weights.is_empty() {
                    for row in rows {
                        col_stats.add(&row[field_idx], 1.0, infer_dates, infer_boolean, prefer_dmy);
                    }
                } else {
                    for (row, &weight) in rows.iter().zip(weights) {
                        col_stats.add(
                            &row[field_idx],
                            weight,
                            infer_dates,
                            infer_boolean,
                            prefer_dmy,
                        );
                    }
                }
            });
    }

    /// Pipelined variant of `compute` for the unindexed (sequential) path:
    /// a reader thread parses CSV records into recycled batches while this
    /// thread runs the statistics accumulation, overlapping I/O + CSV parsing
    /// with stats work.
    ///
    /// Records are processed strictly in arrival (file) order, so the `add()`
    /// sequence - and therefore every Stats result, including order-dependent
    /// sortiness and t-digest state - is bit-identical to the single-threaded
    /// `compute`. Batches - and the approx-quantile buffers `QuantileOffload` hands to
    /// its helper thread - are recycled through return channels, so steady-state
    /// processing does no per-record or per-batch allocation.
    ///
    /// Returns the accumulated `Stats` together with the number of records read,
    /// counted on the consumer side so it matches `compute`'s count exactly, and the first CSV
    /// read error if the reader thread hit one. A `Some(read_err)` means `stats` is PARTIAL and
    /// the caller MUST fail rather than report it.
    fn compute_pipelined(
        &self,
        sel: &Selection,
        rdr: csv::Reader<Box<dyn std::io::Read + Send + 'static>>,
        expected_rows: usize,
        weight_col_idx: Option<usize>,
    ) -> (Vec<Stats>, usize, Option<csv::Error>) {
        // one being filled + one being drained + two in flight
        const NBATCHES: usize = 4;

        let sel_len = sel.len();
        let njobs = util::njobs(self.flag_jobs);
        // at 2 jobs the fan-out loses to the consumer thread doing the work itself: it idles while
        // two coarse, unevenly costed column chunks run (measured 15% slower; 3 jobs is 1.5x
        // faster)
        let by_column = sel_len > 1 && njobs >= 3;
        // the column fan-out does one rayon fork-join per batch, and each one wakes the pool. At
        // 1024 rows those wake-ups cost ~60% more CPU, and up to 30% more wall time on narrow
        // inputs, so it uses 2048. Batch buffers retain their largest records, so the
        // single-consumer path, which gains nothing from bigger batches, keeps 1024.
        let batch_size: usize = if by_column { 2048 } else { 1024 };
        let mut stats = self.new_stats(sel_len, expected_rows);

        // approx quantiles: apply the sketch updates on a helper thread, so they overlap this
        // (bottleneck) consumer thread instead of adding to it. See QuantileOffload.
        let quantile_offload = QuantileOffload::take(&mut stats, batch_size);
        let quantile_cols = quantile_offload.cols.clone();
        let (quantile_tx, quantile_rx) =
            crossbeam_channel::bounded::<Vec<Vec<(f64, f64)>>>(NBATCHES);
        let (recycle_tx, recycle_rx) = crossbeam_channel::bounded::<Vec<Vec<(f64, f64)>>>(NBATCHES);

        // safety: we know INFER_DATE_FLAGS is Some because we called init_date_inference
        let infer_date_flags = INFER_DATE_FLAGS.get().unwrap();
        let infer_boolean = self.flag_infer_boolean;
        let prefer_dmy = self.flag_prefer_dmy;

        // (batch, n): n = number of valid records in the batch
        let (full_tx, full_rx) =
            crossbeam_channel::bounded::<(Vec<csv::ByteRecord>, usize)>(NBATCHES);
        let (empty_tx, empty_rx) = crossbeam_channel::bounded::<Vec<csv::ByteRecord>>(NBATCHES);
        for _ in 0..NBATCHES {
            // safety: the channel holds NBATCHES items, so send cannot fail here
            unsafe {
                empty_tx
                    .send(vec![csv::ByteRecord::new(); batch_size])
                    .unwrap_unchecked();
            }
        }

        // counted on the CONSUMER side: this sums exactly the rows fed to add_row,
        // so the count cannot drift from what was actually accumulated.
        let mut records_read = 0_usize;

        let read_err = std::thread::scope(|s| {
            // reader thread: fills recycled batches in place.
            // JOINED below - a read error must not look like a normal EOF to the consumer,
            // or stats for a truncated read would be reported as complete (#4611).
            let reader = s.spawn(move || -> Option<csv::Error> {
                let mut rdr = rdr;
                while let Ok(mut batch) = empty_rx.recv() {
                    let mut n = 0;
                    let mut read_err: Option<csv::Error> = None;
                    while n < batch_size {
                        // safety: n < batch_size == batch.len()
                        match rdr.read_byte_record(unsafe { batch.get_unchecked_mut(n) }) {
                            Ok(true) => {},
                            Ok(false) => break,
                            Err(e) => {
                                read_err = Some(e);
                                break;
                            },
                        }
                        n += 1;
                    }
                    let eof = n < batch_size;
                    if read_err.is_some() {
                        // hand over what was parsed before the error, then report it.
                        // dropping full_tx (and empty_rx) ends the consumer loop
                        let _ = full_tx.send((batch, n));
                        return read_err;
                    }
                    if full_tx.send((batch, n)).is_err() || eof {
                        // dropping full_tx (and empty_rx) ends the consumer loop
                        return None;
                    }
                }
                None
            });

            let quantile_helper = (!quantile_offload.is_empty())
                .then(|| s.spawn(move || quantile_offload.apply(quantile_rx, recycle_tx)));

            // consumer (this thread): fans each batch out across columns (see
            // add_batch_by_column), or runs the same per-row hot loop as compute()
            let sel_max = sel.iter().copied().max().unwrap_or(0);
            // about one task per pool thread: finer tasks wake more threads per batch (measured
            // ~4x the system time at one task per column), coarser ones can't balance columns of
            // very different cost (e.g. high-cardinality mode tables under --everything)
            let min_cols_per_task = sel_len.div_ceil(njobs).max(1);
            let mut weights: Vec<f64> = Vec::new();
            for (batch, n) in &full_rx {
                records_read += n;
                let rows = &batch[..n];
                if by_column && rows.iter().all(|r| r.len() > sel_max) {
                    Self::add_batch_by_column(
                        &mut stats,
                        sel,
                        rows,
                        weight_col_idx,
                        &mut weights,
                        infer_date_flags,
                        infer_boolean,
                        prefer_dmy,
                        min_cols_per_task,
                    );
                } else {
                    for row in rows {
                        Self::add_row(
                            &mut stats,
                            sel,
                            row,
                            weight_col_idx,
                            infer_date_flags,
                            infer_boolean,
                            prefer_dmy,
                        );
                    }
                }
                // recycle the batch; fails only after the reader exited at EOF
                let _ = empty_tx.send(batch);
                if quantile_helper.is_some() {
                    // fails only if the helper panicked; its join below re-raises the panic
                    let bufs = QuantileOffload::drain(
                        &quantile_cols,
                        &mut stats,
                        recycle_rx.try_recv().ok(),
                        batch_size,
                    );
                    let _ = quantile_tx.send(bufs);
                }
            }

            // every batch, including the last, was drained above. Dropping the sender ends the
            // helper's loop, so this join cannot block; then put the real sketches back.
            drop(quantile_tx);
            if let Some(helper) = quantile_helper {
                match helper.join() {
                    Ok(offload) => offload.restore(&mut stats),
                    Err(panic_payload) => std::panic::resume_unwind(panic_payload),
                }
            }

            // the consumer loop above ended because the reader dropped full_tx, so the reader
            // has returned and this join does not block. A panicking reader is re-raised rather
            // than swallowed: returning None there would report a truncated scan as complete.
            match reader.join() {
                Ok(read_err) => read_err,
                Err(panic_payload) => std::panic::resume_unwind(panic_payload),
            }
        });
        (stats, records_read, read_err)
    }

    /// Processes headers and handles weight column exclusion if needed.
    ///
    /// This function handles the logic for excluding the weight column from statistics
    /// computation. It finds the weight column index, creates a modified selection that
    /// excludes it, and returns the selected headers.
    ///
    /// # Arguments
    ///
    /// * `full_headers` - The full CSV headers as a `ByteRecord`
    /// * `rconfig` - the caller's already-resolved Config (see the invariant in `run()`); never
    ///   build a fresh one here
    ///
    /// # Returns
    ///
    /// * `Ok((Option<usize>, Selection, csv::ByteRecord))` - Tuple containing:
    ///   - Weight column index (None if no weight column specified)
    ///   - Modified selection (excluding weight column if present)
    ///   - Selected headers (excluding weight column if present)
    /// * `Err(CliError)` - If weight column is not found or no columns remain after exclusion
    ///
    /// # Process
    ///
    /// 1. **Weight Column Check**: If no weight column is specified, uses normal selection
    /// 2. **Weight Column Finding**: Finds the weight column index in full headers
    /// 3. **Selection Modification**: Removes weight column from selection
    /// 4. **Validation**: Ensures at least one column remains after exclusion
    /// 5. **Header Filtering**: Applies modified selection to get filtered headers
    fn process_headers_with_weight_exclusion(
        &self,
        full_headers: &csv::ByteRecord,
        rconfig: &Config,
    ) -> CliResult<(Option<usize>, Selection, csv::ByteRecord)> {
        if let Some(ref weight_col) = self.flag_weight {
            // Find weight column index in full headers
            let weight_idx = full_headers
                .iter()
                .position(|h| {
                    let h_str = util::bytes_to_cow_str(h);
                    h_str.trim().eq_ignore_ascii_case(weight_col.trim())
                })
                .ok_or_else(|| {
                    CliError::Other(format!(
                        "Weight column '{weight_col}' not found in CSV headers"
                    ))
                })?;

            // Create selection excluding weight column
            let sel = rconfig.selection(full_headers)?;
            // Remove weight column index from selection if present
            let sel_vec: Vec<usize> = sel
                .iter()
                .copied()
                .filter(|&idx| idx != weight_idx)
                .collect();

            // Validate that we still have columns after excluding the weight column
            if sel_vec.is_empty() {
                return Err(CliError::Other(format!(
                    "After excluding weight column '{weight_col}', no columns remain for \
                     statistics computation"
                )));
            }

            let modified_sel = Selection::from_indices(sel_vec);

            // Get selected headers (excluding weight column)
            let selected_headers: csv::ByteRecord = modified_sel.select(full_headers).collect();

            Ok((Some(weight_idx), modified_sel, selected_headers))
        } else {
            // No weight column specified, use normal selection
            let sel = rconfig.selection(full_headers)?;
            let headers: csv::ByteRecord = sel.select(full_headers).collect();
            Ok((None, sel, headers))
        }
    }

    /// Creates a CSV reader configuration based on the current arguments.
    ///
    /// This function builds a `Config` object for CSV reading that incorporates
    /// all the relevant settings from the command line arguments, including
    /// input file, delimiter, header settings, and column selection.
    ///
    /// # Returns
    ///
    /// A `Config` object configured for CSV reading with current settings
    ///
    /// # Configuration Options
    ///
    /// * **Input File**: Uses `self.arg_input` as the data source
    /// * **Delimiter**: Applies the configured delimiter from `self.flag_delimiter`
    /// * **Headers**: Sets header behavior based on `self.flag_no_headers`
    /// * **Column Selection**: Applies column selection from `self.flag_select`
    ///
    /// # Performance
    ///
    /// * **Inline**: Function is marked as `#[inline]` for performance
    /// * **Minimal Overhead**: Creates configuration without unnecessary allocations
    #[inline]
    fn rconfig(&self) -> Config {
        let mut rconfig = Config::new(self.arg_input.as_ref())
            .delimiter(self.flag_delimiter)
            .no_headers_flag(self.flag_no_headers)
            .flexible(self.flag_flexible)
            .quote(self.flag_quote.as_byte())
            .quoting(!self.flag_no_quoting)
            .select(self.flag_select.clone());
        if let Some(escape) = self.flag_escape {
            rconfig = rconfig.escape(Some(escape.as_byte())).double_quote(false);
        }
        rconfig
    }

    /// Creates a `WhichStats` configuration from the current arguments.
    #[inline]
    fn which_stats(&self) -> WhichStats {
        // approx_quantiles selects a sketch for median/quartiles/percentiles: t-digest for
        // unweighted runs, UDDSketch under --weight. run() forces mad off, but we
        // double-guard mad here in case which_stats is called from a path that skipped
        // run()'s validation (e.g. tests).
        let approx_quantiles = self.flag_quantile_method.eq_ignore_ascii_case("approx");
        // approx_cardinality selects the HyperLogLog engine for the cardinality column.
        // run() forces this off when --infer-boolean is set (boolean inference needs
        // cardinality == 2 exactness), so the flag is safe to read directly here.
        let approx_cardinality = self.flag_cardinality_method.eq_ignore_ascii_case("approx");
        WhichStats {
            include_nulls: self.flag_nulls,
            sum: !self.flag_typesonly,
            range: !self.flag_typesonly || self.flag_infer_boolean,
            dist: !self.flag_typesonly,
            cardinality: self.flag_everything || self.flag_cardinality,
            zero_padded_numeric: self.flag_everything || self.flag_zero_padded_numeric,
            median: !self.flag_everything && self.flag_median && !self.flag_quartiles,
            mad: !approx_quantiles && (self.flag_everything || self.flag_mad),
            quartiles: self.flag_everything || self.flag_quartiles,
            mode: self.flag_everything || self.flag_mode,
            typesonly: self.flag_typesonly,
            percentiles: self.flag_everything || self.flag_percentiles,
            use_weights: self.flag_weight.is_some(),
            approx_quantiles,
            approx_cardinality,
            mode_cardinality_cap: self.flag_mode_cardinality_cap,
            percentile_list: self.flag_percentile_list.clone().into_boxed_str(),
        }
    }

    /// Creates a vector of `Stats` objects for statistics computation.
    ///
    /// This function initializes a vector of `Stats` objects, one for each column
    /// that will be processed. Each `Stats` object is configured with the appropriate
    /// `WhichStats` settings based on the command line arguments.
    ///
    /// # Arguments
    ///
    /// * `record_len` - Number of columns to create statistics for
    ///
    /// # Returns
    ///
    /// A vector of initialized `Stats` objects
    ///
    /// # Configuration
    ///
    /// Each `Stats` object is configured with `WhichStats` settings:
    /// * **Nulls**: Enabled based on `self.flag_nulls`
    /// * **Sum/Range/Distribution**: Enabled unless `typesonly` is set
    /// * **Cardinality**: Enabled for `everything` or `cardinality` flags
    /// * **Median**: Enabled for `median` flag (unless `quartiles` is set)
    /// * **MAD**: Enabled for `everything` or `mad` flags
    /// * **Quartiles**: Enabled for `everything` or `quartiles` flags
    /// * **Mode**: Enabled for `everything` or `mode` flags
    /// * **Percentiles**: Enabled for `percentiles` flag
    ///
    /// # Performance
    ///
    /// * **Inline**: Function is marked as `#[inline]` for performance
    /// * **Pre-allocated**: Each `Stats` is constructed in place (NOT cloned - `Vec::clone` only
    ///   allocates `len`, which would silently discard the `with_capacity` reservations made in
    ///   `Stats::new`)
    #[inline]
    fn new_stats(&self, record_len: usize, expected_rows: usize) -> Vec<Stats> {
        let which = self.which_stats();
        (0..record_len)
            .map(|_| Stats::new(which.clone(), expected_rows))
            .collect()
    }

    pub fn stats_headers(&self) -> csv::StringRecord {
        if self.flag_typesonly {
            return csv::StringRecord::from(vec!["field", "type"]);
        }

        // with --everything, we have MAX_STAT_COLUMNS columns at most
        let mut fields = Vec::with_capacity(MAX_STAT_COLUMNS);

        // these are the standard stats columns that are always output
        // the "streaming" stats that are always included in stats output
        // aka the FINGERPRINT_HASH_COLUMNS
        fields.extend_from_slice(&[
            "field",
            "type",
            "is_ascii",
            "sum",
            "min",
            "max",
            "range",
            "sort_order",
            "sortiness",
            "min_length",
            "max_length",
            "sum_length",
            "avg_length",
            "stddev_length",
            "variance_length",
            "cv_length",
            "mean",
            "sem",
            "geometric_mean",
            "harmonic_mean",
            "stddev",
            "variance",
            "cv",
            "nullcount",
            "n_negative",
            "n_zero",
            "n_positive",
            "max_precision",
            "sparsity",
        ]);

        // these are the stats columns that are only output if the user requested them
        let everything = self.flag_everything;
        if self.flag_median && !self.flag_quartiles && !everything {
            fields.push("median");
        }
        // Ask which_stats() rather than re-deriving the condition here. which_stats() turns
        // MAD off for --quantile-method approx (a t-digest cannot do median(|x - median|),
        // which needs a second pass over the deviations), while this site re-derived it as
        // `flag_mad || everything` and so emitted a "mad" HEADER for records that carry no
        // mad FIELD. The csv writer rejects that arity change, making
        // `qsv stats --everything --quantile-method approx` fail outright with
        // "found record with 48 fields, but the previous record has 49 fields" - exit 1, no
        // output at all, once the input is large enough to reach the write.
        if self.which_stats().mad {
            fields.push("mad");
        }
        if self.flag_quartiles || everything {
            fields.extend_from_slice(&[
                "lower_outer_fence",
                "lower_inner_fence",
                "q1",
                "q2_median",
                "q3",
                "iqr",
                "upper_inner_fence",
                "upper_outer_fence",
                "skewness",
            ]);
        }
        if self.flag_cardinality || everything {
            fields.extend_from_slice(&["cardinality", "uniqueness_ratio"]);
        }
        if self.flag_mode || everything {
            fields.extend_from_slice(&[
                "mode",
                "mode_count",
                "mode_occurrences",
                "antimode",
                "antimode_count",
                "antimode_occurrences",
            ]);
        }
        if self.flag_percentiles || everything {
            fields.push("percentiles");
        }
        if self.flag_zero_padded_numeric || everything {
            fields.push("zero_padded_numeric");
        }

        // MAX_STAT_COLUMNS is the capacity hint for `fields` here and for the
        // per-column StringRecord in `to_record()`. Adding a stats column without
        // bumping it silently costs a reallocation on every --everything row, so
        // pin the undercount direction here: any debug-build run of
        // `stats --everything` checks it. An over-large constant is NOT caught -
        // it cannot be, since --everything's width varies (48 under
        // `--quantile-method approx`, which turns `mad` off).
        debug_assert!(
            fields.len() <= MAX_STAT_COLUMNS,
            "stats_headers() emitted {} columns, exceeding MAX_STAT_COLUMNS ({MAX_STAT_COLUMNS})",
            fields.len()
        );

        csv::StringRecord::from(fields)
    }
}

/// Estimates the number of records in an unindexed input WITHOUT scanning the
/// whole file, for use as the accumulator capacity hint (issue #4457).
///
/// Reads up to `RECORD_COUNT_SAMPLE_SIZE` records, tracking the reader's byte
/// position so the average record size is the exact on-disk size (delimiters,
/// quotes and line terminators included) of the sampled records. If EOF arrives
/// first, the count read so far IS the exact record count. Otherwise the
/// estimate is `data_bytes / avg_record_size`.
///
/// The estimate is a HINT ONLY - it is never a read limit (`Stats::new`
/// accumulators grow organically past it). The final estimate is padded up 5%
/// because the cost asymmetry favors mild overshoot: `Vec::with_capacity`
/// reserves without touching pages (an unfilled tail costs virtual space, not
/// RSS), while even a 1% undershoot makes every dense column's `Unsorted` Vec
/// realloc-DOUBLE at the estimate - a copy plus ~2x capacity (measured +12MB
/// RSS on a 1M-row `-E` run from a 0.6% undershoot; the pad removed it). Any
/// error degrades to the records counted so far (or 0): a genuinely unreadable
/// input fails moments later in the compute pass with the real error.
///
/// NOT related to `calculate_avg_record_size`/`estimate_record_memory` below:
/// those estimate the in-MEMORY footprint per record for chunk sizing, not
/// on-disk bytes.
fn estimate_record_count(rconfig: &Config) -> u64 {
    const RECORD_COUNT_SAMPLE_SIZE: u64 = 1_000;

    // resolve special-format inputs to the converted temp so the file size
    // measures the delimited DATA, not the compressed container. The temp is
    // lazily created once and cached in the Config, so the sampling reader
    // below and the compute pass reuse it.
    let Ok(prepared) = rconfig.prepared_for_read() else {
        return 0;
    };
    let Some(path) = &prepared.path else {
        return 0;
    };
    let Ok(file_size) = std::fs::metadata(path).map(|m| m.len()) else {
        return 0;
    };
    let Ok(mut rdr) = prepared.reader() else {
        return 0;
    };

    let data_start = if prepared.no_headers {
        0
    } else {
        if rdr.byte_headers().is_err() {
            return 0;
        }
        rdr.position().byte()
    };

    let mut record = csv::ByteRecord::new();
    let mut n: u64 = 0;
    while n < RECORD_COUNT_SAMPLE_SIZE {
        match rdr.read_byte_record(&mut record) {
            Ok(true) => n += 1,
            // EOF before the sample filled: n is the exact record count
            Ok(false) => return n,
            // partial sample; a hint from what we did read beats 0
            Err(_) => return n,
        }
    }

    let avg_record_size = ((rdr.position().byte() - data_start) / n).max(1);
    let estimate = file_size.saturating_sub(data_start) / avg_record_size;
    // 5% overshoot pad - see the doc comment for the cost asymmetry
    estimate + estimate / 20
}

/// Helper function to calculate average record size from samples
fn calculate_avg_record_size(samples: &[csv::ByteRecord], which_stats: &WhichStats) -> usize {
    if samples.is_empty() {
        1024 // Default
    } else {
        let total_size: usize = samples
            .iter()
            .map(|record| estimate_record_memory(record, which_stats))
            .sum();
        (total_size / samples.len()).max(1024)
    }
}

/// Estimates memory usage per record based on enabled statistics.
///
/// This function calculates the approximate memory footprint of a single CSV record
/// when computing statistics. The estimate includes:
/// - Base record size (sum of field lengths)
/// - Additional memory for non-streaming statistics (median, quartiles, modes, etc.)
///
/// # Arguments
///
/// * `record` - The CSV record to estimate memory for
/// * `which_stats` - Configuration indicating which statistics are enabled
///
/// # Returns
///
/// Estimated memory in bytes per record
fn estimate_record_memory(record: &csv::ByteRecord, which_stats: &WhichStats) -> usize {
    // Base memory: sum of all field lengths
    let base_size: usize = record.iter().map(<[u8]>::len).sum();

    // Additional memory for non-streaming statistics
    let mut additional_memory = 0;

    // For unsorted_stats (median, quartiles, MAD, percentiles)
    // Each numeric/date field requires 8 bytes (f64) to be stored
    if which_stats.quartiles || which_stats.median || which_stats.mad || which_stats.percentiles {
        // Estimate: assume half the fields are numeric/date (conservative)
        additional_memory += (record.len() / 2) * 8;
    }

    // For modes (mode/cardinality)
    // The Frequencies tracker stores one entry per UNIQUE value, not per row.
    // Assume 10% of rows introduce a new unique value (same heuristic as the
    // weighted_modes capacity hint) - still conservative for typical columns.
    if which_stats.mode || which_stats.cardinality {
        additional_memory += base_size / 10;
    }

    // Add overhead for Vec capacity (average of base_size and additional_memory)
    let overhead = usize::midpoint(base_size, additional_memory);

    base_size + additional_memory + overhead
}

/// Estimates total memory required for processing a chunk of records.
///
/// # Arguments
///
/// * `record_count` - Number of records in the chunk
/// * `avg_record_size` - Average size of a record in bytes
/// * `which_stats` - Configuration indicating which statistics are enabled
/// * `field_count` - Number of fields in the record
///
/// # Returns
///
/// Estimated total memory in bytes for the chunk
const fn estimate_chunk_memory(
    record_count: usize,
    avg_record_size: usize,
    which_stats: &WhichStats,
    field_count: usize,
) -> usize {
    // Base memory for records
    let base_memory = record_count.saturating_mul(avg_record_size);

    // Additional memory for non-streaming statistics
    let mut additional_memory = 0;

    // For unsorted_stats: 8 bytes per record per numeric/date field
    if which_stats.quartiles || which_stats.median || which_stats.mad || which_stats.percentiles {
        // Estimate: assume half the fields are numeric/date (conservative)
        additional_memory += record_count.saturating_mul((field_count / 2).saturating_mul(8));
    }

    // For modes: the Frequencies tracker stores one entry per UNIQUE value,
    // not per row - assume 10% of rows are unique (conservative)
    if which_stats.mode || which_stats.cardinality {
        additional_memory += record_count.saturating_mul(avg_record_size) / 10;
    }

    // Add overhead for data structures (Stats objects, Vec capacity, etc.)
    // Estimate 20% overhead
    let overhead = (base_memory + additional_memory) / 5;

    base_memory
        .saturating_add(additional_memory)
        .saturating_add(overhead)
}

/// Builds the warning shown when exact mode/cardinality tracking may not fit in memory.
///
/// Returns `None` when no exact mode tracker is built (same condition as `Stats::new`), when
/// --mode-cardinality-cap already bounds it, when available memory is unknown (0), or when the
/// estimate fits within [`util::SAFETY_MARGIN`] of available memory.
#[allow(clippy::cast_precision_loss)]
fn mode_memory_warning(
    estimate_bytes: u64,
    available_bytes: u64,
    which_stats: &WhichStats,
) -> Option<String> {
    let exact_tracker =
        which_stats.mode || (which_stats.cardinality && !which_stats.approx_cardinality);
    if !exact_tracker || which_stats.mode_cardinality_cap > 0 || available_bytes == 0 {
        return None;
    }
    if estimate_bytes as f64 <= available_bytes as f64 * util::SAFETY_MARGIN {
        return None;
    }
    let gib = |bytes: u64| bytes as f64 / f64::from(1_u32 << 30);
    Some(format!(
        "stats may need ~{:.1} GiB of memory, mostly for exact mode & cardinality tracking, but \
         only ~{:.1} GiB is available. To bound it, set --mode-cardinality-cap (e.g. 10000) and \
         add --cardinality-method approx to keep approximate cardinalities. See `qsv stats \
         --help`.",
        gib(estimate_bytes),
        gib(available_bytes)
    ))
}

/// Calculates memory-aware chunk size for parallel statistics processing.
///
/// This function determines an appropriate chunk size based on:
/// - Available memory per chunk (if configured)
/// - Dynamic estimation via sampling (if `max_chunk_memory_mb` is Some(0))
/// - CPU-based chunking (fallback)
///
/// # Arguments
///
/// * `idx_count` - Total number of records in the file
/// * `njobs` - Number of parallel jobs
/// * `max_chunk_memory_mb` - Maximum memory per chunk in MB (None = use CPU-based, Some(0) =
///   dynamic, Some(n) = fixed limit)
/// * `which_stats` - Configuration indicating which statistics are enabled
/// * `sample_records` - Optional slice of sample records for dynamic sizing
///
/// # Returns
///
/// Calculated chunk size (number of records per chunk)
fn calculate_memory_aware_chunk_size(
    idx_count: u64,
    njobs: usize,
    max_chunk_memory_mb: Option<u64>,
    which_stats: &WhichStats,
    sample_records: Option<&[csv::ByteRecord]>,
) -> usize {
    // Check if non-streaming stats are enabled (require memory-aware chunking)
    let needs_memory_aware_chunking = which_stats.needs_memory_aware_chunking();

    match max_chunk_memory_mb {
        None => {
            // No memory limit configured
            if needs_memory_aware_chunking {
                // Non-streaming stats require memory-aware chunking, default to dynamic sizing
                // This is equivalent to Some(0) - dynamic sizing
                util::calculate_dynamic_chunk_size(idx_count, njobs, sample_records, |record| {
                    estimate_record_memory(record, which_stats)
                })
            } else {
                // Streaming stats only, use CPU-based chunking
                util::chunk_size(idx_count as usize, njobs)
            }
        },
        Some(0) => {
            // Dynamic sizing: sample records to estimate average size.
            // Caller is expected to have gated on `needs_memory_aware_chunking`
            // (see `parallel_stats`). The assertion locks that invariant in
            // debug builds so a future caller can't silently bypass it.
            debug_assert!(
                needs_memory_aware_chunking,
                "Some(0) arm requires non-streaming stats; caller must gate on \
                 needs_memory_aware_chunking()"
            );
            util::calculate_dynamic_chunk_size(idx_count, njobs, sample_records, |record| {
                estimate_record_memory(record, which_stats)
            })
        },
        Some(limit_mb) => {
            // Fixed memory limit per chunk
            #[allow(clippy::cast_precision_loss)]
            let max_memory_bytes = (limit_mb as usize * 1024 * 1024) as f64 * util::SAFETY_MARGIN;

            // Estimate average record size
            // If we can't estimate, use a conservative default (1KB per record)
            let avg_record_size = if let Some(samples) = sample_records {
                if samples.is_empty() {
                    1024 // Default: 1KB per record
                } else {
                    let total_size: usize = samples
                        .iter()
                        .map(|record| estimate_record_memory(record, which_stats))
                        .sum();
                    debug_assert!(total_size > 0, "total_size should be positive here");
                    total_size / samples.len() // samples.len() is guaranteed to be positive here
                }
            } else {
                1024 // Default: 1KB per record
            };

            // Calculate chunk size based on memory limit
            #[allow(clippy::cast_precision_loss)]
            let chunk_size = (max_memory_bytes / (avg_record_size as f64).max(1.0)) as usize;

            // Ensure chunk size is reasonable
            chunk_size.max(1).min(idx_count as usize)
        },
    }
}

/// Removes a stats cache pair - the `<FILESTEM>.stats.csv` file and its
/// `<FILESTEM>.stats.csv.json` sidecar - as a unit.
///
/// The two MUST be removed together. Deleting the stats CSV while leaving the sidecar
/// behind lets a later run pass the sidecar's args comparison and be served stats that
/// were computed with entirely different args - e.g. `--typesonly` output returned as
/// if it were `--everything`.
///
/// Best-effort: a cache file we cannot delete is logged, never fatal, since the current
/// run's own stats are unaffected.
fn remove_stats_cache_pair(stats_file: &Path) {
    for f in [
        stats_file.to_path_buf(),
        stats_file.with_extension("csv.json"),
    ] {
        if f.exists()
            && let Err(e) = fs::remove_file(&f)
        {
            log::warn!("Could not remove stats cache file {}: {e:?}", f.display());
        }
    }
}

/// Determines the path for the stats cache file.
///
/// # Arguments
///
/// * `stats_csv_path` - The path to the input CSV file
/// * `weighted` - Whether the stats were computed with `--weight`
///
/// # Returns
///
/// * `Ok(PathBuf)` - `<FILESTEM>.stats.csv` (or `<FILESTEM>.stats.weighted.csv`) beside the input
/// * `Err(io::Error)` - If the input path has no parent directory or file name
///
/// NOTE: there is deliberately no stdin variant. A stdin input is spilled to a randomly
/// named temp file, so any cache keyed on that path is unfindable on the next run.
fn stats_path(stats_csv_path: &Path, weighted: bool) -> io::Result<PathBuf> {
    let parent = stats_csv_path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Invalid path"))?;
    let fstem = stats_csv_path
        .file_stem()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Invalid file name"))?;

    let new_fname = if weighted {
        format!("{}.stats.weighted.csv", fstem.to_string_lossy())
    } else {
        format!("{}.stats.csv", fstem.to_string_lossy())
    };

    Ok(parent.join(new_fname))
}

/// Initializes date inference flags for CSV column headers.
///
/// This function sets up a global static `INFER_DATE_FLAGS` that determines which columns
/// should have date inference enabled during CSV processing. The flags are used to optimize
/// date parsing by only attempting to parse dates for columns that are likely to contain
/// date data.
///
/// # Arguments
///
/// * `infer_dates` - Whether date inference should be enabled at all
/// * `headers` - The CSV headers as a `ByteRecord` containing column names
/// * `flag_whitelist` - A comma-separated list of column name patterns to enable date inference
///   for. Use "all" (case-insensitive) to enable date inference for all columns.
///
/// # Returns
///
/// * `Ok(())` - Successfully initialized the date inference flags
/// * `Err(String)` - Error message if initialization failed
///
/// # Global State
///
/// This function modifies the global static `INFER_DATE_FLAGS` which is used throughout
/// the stats computation to determine which columns should attempt date parsing.
fn init_date_inference(
    infer_dates: bool,
    headers: &csv::ByteRecord,
    flag_whitelist: &str,
) -> Result<(), String> {
    if !infer_dates {
        // we're not inferring dates, set INFER_DATE_FLAGS to all false
        INFER_DATE_FLAGS
            .set(SmallVec::from_elem(false, headers.len()))
            .map_err(|_| "Cannot init empty date inference flags".to_string())?;
        return Ok(());
    }

    let infer_date_flags = if flag_whitelist.eq_ignore_ascii_case("all") {
        log::info!("inferring dates for ALL fields");
        SmallVec::from_elem(true, headers.len())
    } else {
        let mut header_str = String::new();
        let whitelist_lower = flag_whitelist.to_lowercase();
        log::info!("inferring dates with date-whitelist: {whitelist_lower}");

        // Empty tokens are DROPPED, not matched: `"".contains("")` is always true, so a single
        // stray empty token - `--dates-whitelist "date,"`, a trailing comma being the easy way to
        // get one - made every column match and silently turned the whitelist into "all". That is
        // the exact false positive the docs warn about for "all": a `note` column holding
        // date-like strings gets typed Date even though the user restricted the whitelist to
        // `date`. The sniff sentinel below already documents this `contains("")` trap; user-
        // supplied empties were simply never filtered.
        let whitelist: SmallVec<[&str; 8]> = whitelist_lower
            .split(',')
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .collect();
        headers
            .iter()
            .map(|header| {
                util::to_lowercase_into(
                    simdutf8::basic::from_utf8(header).unwrap_or_default(),
                    &mut header_str,
                );
                whitelist
                    .iter()
                    .any(|whitelist_item| header_str.contains(whitelist_item))
            })
            .collect()
    };

    INFER_DATE_FLAGS
        .set(infer_date_flags)
        .map_err(|e| format!("Cannot init date inference flags: {e:?}"))?;
    Ok(())
}

/// Resolves the "sniff" dates-whitelist, reusing a previously sniff-resolved whitelist from a
/// current stats cache when possible to avoid re-sniffing.
///
/// Because "sniff" is the DEFAULT `--dates-whitelist`, the sniff used to run on every
/// `stats --infer-dates` invocation — even warm-cache hits — solely to rebuild the cache-key
/// whitelist. When a stats cache sidecar exists, is newer than the input file (so the file is
/// unchanged since the cache was built), and its whitelist was itself sniff-derived, the sniffed
/// column set is deterministic and identical, so we reuse it and skip the sniff entirely. Falls
/// back to an in-process sniff otherwise (no cache, stale cache, `--force`, or a cache whose
/// whitelist came from an explicit list rather than "sniff").
fn resolve_sniff_whitelist_cached(input_path: &std::path::Path, args: &Args) -> CliResult<String> {
    if !args.flag_force
        && let Some(cached) = read_current_sniff_whitelist(input_path, args)
    {
        log::info!("Reusing sniff-resolved dates-whitelist from current stats cache");
        return Ok(cached);
    }
    log::info!(
        "Resolving dates-whitelist 'sniff' for {}",
        input_path.display()
    );
    resolve_sniff_whitelist(input_path)
}

/// Returns the sniff-resolved dates-whitelist stored in the stats cache sidecar, but only if the
/// sidecar exists, is newer than the input file (i.e. the file is unchanged since the cache was
/// built), and its whitelist was itself derived from "sniff" (recorded in
/// `flag_dates_whitelist_raw`). Returns `None` otherwise, signalling that a fresh sniff is needed.
fn read_current_sniff_whitelist(input_path: &std::path::Path, args: &Args) -> Option<String> {
    let stats_file = stats_path(input_path, args.flag_weight.is_some()).ok()?;
    if !stats_file.exists() {
        return None;
    }

    // the input file must be unchanged since the cache was built
    let stats_modified = fs::metadata(&stats_file).and_then(|m| m.modified()).ok()?;
    let input_modified = fs::metadata(input_path).and_then(|m| m.modified()).ok()?;
    if stats_modified <= input_modified {
        return None;
    }

    let sidecar = stats_file.with_extension("csv.json");
    let json_str = fs::read_to_string(&sidecar).ok()?;

    #[cfg(target_endian = "little")]
    let cached: StatsArgs = {
        let mut json_buffer = json_str.into_bytes();
        let value = simd_json::to_owned_value(&mut json_buffer).ok()?;
        StatsArgs::from_owned_value(&value).ok()?
    };
    #[cfg(target_endian = "big")]
    let cached: StatsArgs = serde_json::from_str(&json_str).ok()?;

    // The input must also be the same SIZE, not merely older. mtime alone is defeated by any
    // mtime-preserving replacement (cp -p, tar -x, git checkout, rsync -t): the main stats cache
    // is correctly invalidated by its own size check, but reusing this sniff-resolved whitelist
    // would still apply the PREVIOUS file's date-inference choices to the new content.
    if cached.filesize_bytes != 0
        && fs::metadata(input_path).map(|m| m.len()).ok()? != cached.filesize_bytes
    {
        return None;
    }

    // Only reuse when the cache actually performed sniff-based date inference. A cache built
    // WITHOUT --infer-dates stores the unresolved literal "sniff" keyword in flag_dates_whitelist
    // (resolution is gated on --infer-dates), and reusing that would skip sniffing and leave the
    // literal keyword as the whitelist, breaking date inference. Requiring flag_infer_dates (and
    // guarding against the literal "sniff" value defensively) ensures the stored whitelist is a
    // genuinely resolved column set (or the _qsv_no_date_columns_found sentinel).
    // Another qsv version may sniff another column set. The version mismatch makes the caller
    // recompute and rewrite the sidecar, so reusing the old list there would carry it into the
    // new cache, and into every later one, until the file changes.
    if cached.qsv_version != env!("CARGO_PKG_VERSION") {
        return None;
    }

    if cached.flag_infer_dates
        && cached
            .flag_dates_whitelist_raw
            .eq_ignore_ascii_case("sniff")
        && !cached.flag_dates_whitelist.is_empty()
        && !cached.flag_dates_whitelist.eq_ignore_ascii_case("sniff")
    {
        Some(cached.flag_dates_whitelist)
    } else {
        None
    }
}

/// Resolves the "sniff" special value in dates-whitelist by sniffing the file
/// in-process (via `sniff::date_columns`) and extracting the column names that have
/// Date or `DateTime` types.
pub(crate) fn resolve_sniff_whitelist(input_path: &std::path::Path) -> CliResult<String> {
    let date_columns = crate::cmd::sniff::date_columns(input_path)?;

    if date_columns.is_empty() {
        log::info!("sniff: no Date/DateTime columns found");
        // Return a sentinel that will not match any header, avoiding enabling
        // date inference for all columns when no Date/DateTime columns exist.
        // This is necessary because "".contains("") is always true.
        Ok("_qsv_no_date_columns_found".to_string())
    } else {
        log::info!(
            "sniff: found Date/DateTime columns: {}",
            date_columns.join(", ")
        );
        Ok(date_columns.join(","))
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Default, Serialize, Deserialize)]
struct WhichStats {
    include_nulls:        bool,
    sum:                  bool,
    range:                bool,
    dist:                 bool,
    cardinality:          bool,
    zero_padded_numeric:  bool,
    median:               bool,
    mad:                  bool,
    quartiles:            bool,
    mode:                 bool,
    typesonly:            bool,
    percentiles:          bool,
    use_weights:          bool,
    /// When true, use an Apache `DataSketches` engine for median, quartiles, and custom
    /// percentiles instead of the exact (sort-based) engines: t-digest for unweighted runs,
    /// `UDDSketch` when `use_weights` is set. Mutually exclusive with `mad`, which `run()`
    /// disables with a warning.
    approx_quantiles:     bool,
    /// When true, use the Apache `DataSketches` `HyperLogLog` engine for the cardinality
    /// column instead of the exact `Frequencies<ByteKey>` / `HashMap<ByteKey, f64>` tracker.
    /// `--infer-boolean` forces this off in `run()` (HLL's ~1.5% RSE breaks
    /// `cardinality == 2` checks). Independent of `approx_quantiles`.
    approx_cardinality:   bool,
    /// When > 0, drop mode-tracking once a column sees more than this many UNIQUE values
    /// (`Frequencies::len()` for unweighted modes, `HashMap::len()` for weighted - both are
    /// true cardinality). 0 = unbounded (the default). When the cap fires, output emits
    /// `*HIGH_CARDINALITY` for mode fields and `>=<cap>` for cardinality.
    mode_cardinality_cap: u64,
    percentile_list:      Box<str>,
}

impl Commute for WhichStats {
    #[inline]
    fn merge(&mut self, other: WhichStats) {
        assert_eq!(*self, other);
    }
}

impl WhichStats {
    const fn needs_memory_aware_chunking(&self) -> bool {
        self.quartiles
            || self.median
            || self.mad
            || self.percentiles
            || self.mode
            || self.cardinality
    }

    /// Whether `Stats::new` actually consumes the `expected_rows` capacity hint.
    /// Mirrors the allocation conditions there: the exact modes/cardinality
    /// tracker (`Frequencies`/weighted `HashMap`) and the exact quantile
    /// accumulator (`Unsorted`/weighted `Vec`). When this is false, computing a
    /// row count for the hint is pure waste (issue #4457). On big-endian the
    /// t-digest engine is compiled out, so quantiles always take the exact path
    /// there regardless of `approx_quantiles`.
    fn uses_capacity_hint(&self) -> bool {
        let exact_modes_tracker = self.mode || (self.cardinality && !self.approx_cardinality);
        let needs_quantiles = self.quartiles || self.median || self.mad || self.percentiles;
        let exact_quantiles =
            needs_quantiles && (cfg!(target_endian = "big") || !self.approx_quantiles);
        exact_modes_tracker || exact_quantiles
    }
}

/// Initial relative-accuracy target for the weighted approx-quantile engine (`UDDSketch`).
///
/// `UDDSketch` bounds VALUE error relative to |value| (`|est - x| <= alpha * |x|`), not rank
/// error like t-digest. The upstream default (0.01) is useless on data with a large offset
/// and a narrow spread: on `1000 + N(0,1)` it returned a median off by 2.4 (max rank error
/// 0.94), and on dates within one year (epoch-ms ~1.7e12) it was off by ~46 days. Starting
/// from a tiny alpha and letting the sketch collapse to fit `UDD_MAX_BUCKETS` makes the
/// achieved alpha adapt to the data's spread instead: clustered data keeps fine buckets,
/// wide data collapses until it fits. Both constants must be identical for every chunk,
/// or `UddSketch::merge` refuses to combine them.
#[cfg(not(target_endian = "big"))]
const UDD_INITIAL_ALPHA: f64 = 1e-9;
/// Bucket budget for the weighted approx-quantile engine: ~250KB worst case per numeric
/// column, independent of row count (the exact weighted path buffers 16 bytes per row).
#[cfg(not(target_endian = "big"))]
const UDD_MAX_BUCKETS: u32 = 4096;
/// `UDDSketch` weights are `u64` repeat counts, while `--weight` takes any positive f64, so
/// weights are multiplied by a power-of-two scale and rounded. Quantiles are invariant under a
/// uniform scaling of all weights, so only the RANGE matters, and u64 gives ~2^64 of it: a
/// fixed scale would have to trade tiny weights (weights normalized to sum to 1 rounded to 0,
/// leaving blank quantiles) against huge ones. Instead the scale is chosen from the data: a
/// `UDD_SCALE_SAMPLE_ROWS`-row sample (see `init_udd_weight_scale`) sets a precision limit (its
/// median weight) and a range limit (its estimated column total), and the smaller wins; see
/// `udd_scale_for`. The scale is computed once per run (stdin is spooled to a file first), so
/// every chunk gets the same scale and their sketches merge.
#[cfg(not(target_endian = "big"))]
const UDD_SCALE_SAMPLE_ROWS: usize = 10_000;
#[cfg(not(target_endian = "big"))]
const UDD_MEDIAN_WEIGHT_LOG2: i32 = 20;
/// Upper bound (log2) for a column's estimated scaled total weight; see `udd_scale_for`.
#[cfg(not(target_endian = "big"))]
const UDD_TOTAL_BUDGET_LOG2: i32 = 59;
/// The weight scale for this run, set by `init_udd_weight_scale` before any `Stats` is built.
#[cfg(not(target_endian = "big"))]
static UDD_WEIGHT_SCALE: OnceLock<f64> = OnceLock::new();
/// Weight values (counted once per numeric column) too small to survive scaling; they are
/// negligible next to the typical weight, so they only cost a warning.
#[cfg(not(target_endian = "big"))]
static UDD_WEIGHTS_UNDERFLOWED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// Rows or chunks whose weight would overflow a column's u64 total. These are the HEAVIEST
/// weights, so dropping them would silently skew the quantiles: `run()` fails instead.
#[cfg(not(target_endian = "big"))]
static UDD_WEIGHTS_OVERFLOWED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// Set when the OOM fallback, not the user, switched quantiles to approx. The overflow error
/// must then not advise `--quantile-method exact`: that is the path that just ran out of
/// memory.
#[cfg(not(target_endian = "big"))]
static UDD_AUTO_ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Which rows the weight-scale sample came from, for the overflow/underflow messages: only a
/// first-rows sample of a larger file is worth suggesting `qsv index` for.
#[cfg(not(target_endian = "big"))]
static UDD_SAMPLE_KIND: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
/// Set when `udd_scale_for`'s range limit (estimated total), not its precision limit (median),
/// chose the scale: dropped tiny weights are then deliberate, and indexing would not help.
#[cfg(not(target_endian = "big"))]
static UDD_RANGE_LIMITED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(not(target_endian = "big"))]
const UDD_SAMPLE_FIRST_ROWS: u8 = 0;
#[cfg(not(target_endian = "big"))]
const UDD_SAMPLE_SPREAD: u8 = 1;
#[cfg(not(target_endian = "big"))]
const UDD_SAMPLE_WHOLE_FILE: u8 = 2;

/// Power-of-two weight scale from a sample of `weights` (positive, finite) of a column with
/// ~`n_rows` rows.
///
/// Two limits, the smaller wins:
/// * precision: map the median weight to ~2^`UDD_MEDIAN_WEIGHT_LOG2`, so typical weights keep ~20
///   bits and only weights below ~5e-7 x the median round to zero;
/// * range: keep the estimated column total (sample mean x `n_rows`) at or below
///   2^`UDD_TOTAL_BUDGET_LOG2`, leaving 16x headroom under u64 for an underestimated total.
///
/// The range limit wins only when a few heavy weights dominate the total. Those rows decide
/// the quantiles, so it is better to drop the (negligible) tiniest weights, with a warning,
/// than to fail on the heavy ones. Falls back to the precision scale for a unit median when
/// the sample is empty.
#[cfg(not(target_endian = "big"))]
fn udd_scale_for(weights: &mut [f64], n_rows: u64) -> f64 {
    if weights.is_empty() {
        return 2f64.powi(UDD_MEDIAN_WEIGHT_LOG2);
    }
    #[allow(clippy::cast_precision_loss)]
    let mean = weights.iter().sum::<f64>() / weights.len() as f64;
    let mid = weights.len() / 2;
    let (_, median, _) = weights.select_nth_unstable_by(mid, f64::total_cmp);
    #[allow(clippy::cast_possible_truncation)]
    let precision_log2 = UDD_MEDIAN_WEIGHT_LOG2 - median.log2().round() as i32;
    #[allow(clippy::cast_precision_loss)]
    let est_total = mean * n_rows.max(1) as f64;
    #[allow(clippy::cast_possible_truncation)]
    let range_log2 = UDD_TOTAL_BUDGET_LOG2 - est_total.log2().ceil() as i32;
    // a better sample can't loosen the range limit, so the messages only suggest indexing
    // when the precision limit chose the scale
    UDD_RANGE_LIMITED.store(
        range_log2 < precision_log2,
        std::sync::atomic::Ordering::Relaxed,
    );
    // clamp keeps the scale finite and nonzero even for subnormal or near-MAX weights
    2f64.powi(precision_log2.min(range_log2).clamp(-1000, 1000))
}

/// Samples `UDD_SCALE_SAMPLE_ROWS` weights and sets `UDD_WEIGHT_SCALE` (see `udd_scale_for`).
/// Only needed for `--quantile-method approx` with `--weight`.
///
/// With an index, the sample is evenly spaced over the whole file, so a file sorted by
/// weight still yields its typical weight and total. Evenly spaced (not random) rows keep the
/// scale, and so the output, reproducible run to run. Without an index, the first rows are
/// used, and the row count for the total estimate comes from `estimate_record_count`. Either
/// way the scale is computed once per run, so every chunk shares it. The scale is a power of
/// two, so both samples usually pick the same one; they differ only when the first rows are
/// unrepresentative.
#[cfg(not(target_endian = "big"))]
fn init_udd_weight_scale(rconfig: &Config, weight_idx: usize) -> CliResult<()> {
    let mut record = csv::ByteRecord::new();
    let mut weights = Vec::with_capacity(UDD_SCALE_SAMPLE_ROWS);
    // same parse as add_row, and the same `> 0.0` filter as the sketch itself
    let mut sample = |record: &csv::ByteRecord| {
        let w = parse_weight(record, weight_idx);
        if w > 0.0 {
            weights.push(w);
        }
    };

    let sample_rows = UDD_SCALE_SAMPLE_ROWS as u64;
    let n_rows = if let Some(mut idx) = rconfig.indexed()?
        && idx.count() > sample_rows
    {
        let count = idx.count();
        UDD_SAMPLE_KIND.store(UDD_SAMPLE_SPREAD, std::sync::atomic::Ordering::Relaxed);
        for k in 0..sample_rows {
            // k * count / sample_rows < count; u128 rules out overflow of the product
            #[allow(clippy::cast_possible_truncation)]
            let row = (u128::from(k) * u128::from(count) / u128::from(sample_rows)) as u64;
            idx.seek(row)?;
            if !idx.read_byte_record(&mut record)? {
                break;
            }
            sample(&record);
        }
        count
    } else {
        let mut rdr = rconfig.reader()?;
        let mut rows: u64 = 0;
        while rows < sample_rows && rdr.read_byte_record(&mut record)? {
            rows += 1;
            sample(&record);
        }
        let more_rows = rows == sample_rows && rdr.read_byte_record(&mut record)?;
        if more_rows {
            UDD_SAMPLE_KIND.store(UDD_SAMPLE_FIRST_ROWS, std::sync::atomic::Ordering::Relaxed);
            estimate_record_count(rconfig).max(rows + 1)
        } else {
            UDD_SAMPLE_KIND.store(UDD_SAMPLE_WHOLE_FILE, std::sync::atomic::Ordering::Relaxed);
            rows
        }
    };
    let _ = UDD_WEIGHT_SCALE.set(udd_scale_for(&mut weights, n_rows));
    Ok(())
}

/// Parses a row's weight. Per the --weight docs, a missing or non-numeric weight is 1.0.
/// Non-finite counts as non-numeric (see the comment in `add_row`).
#[inline(always)]
fn parse_weight(row: &csv::ByteRecord, widx: usize) -> f64 {
    match row.get(widx).map(fast_float2::parse::<f64, &[u8]>) {
        Some(Ok(w)) if w.is_finite() => w,
        _ => 1.0,
    }
}

/// The approx-quantile engine for one column.
///
/// * `TDigest` - unweighted `--quantile-method approx`. Rank-error bounded; merge result depends on
///   merge order.
/// * `Udd` - weighted `--quantile-method approx` (`--weight`). t-digest has no weighted update;
///   `UDDSketch` does, and its state is identical regardless of input order, partitioning or merge
///   order, so parallel runs are reproducible. The `f64` sums the (unscaled) weights dropped below
///   the scale's cutoff, so `run()` can report how much of the column's weight they were.
/// * `Deferred` - a placeholder that only buffers `(value, weight)` updates while the column's real
///   `TDigest`/`Udd` sketch is applied on a helper thread. It exists only inside
///   `compute_pipelined` (see `QuantileOffload`), which restores the real sketch before returning,
///   so it is never read, merged or cloned.
#[cfg(not(target_endian = "big"))]
#[derive(Clone)]
enum QuantileSketch {
    TDigest(datasketches::tdigest::TDigestMut),
    Udd(datasketches::uddsketch::UddSketch, f64),
    Deferred(Vec<(f64, f64)>),
}

#[cfg(not(target_endian = "big"))]
impl QuantileSketch {
    #[inline]
    fn update(&mut self, value: f64, weight: f64) {
        match self {
            Self::TDigest(td) => td.update(value),
            // the helper thread applies these through the real sketch's arm, in the same order
            Self::Deferred(buf) => buf.push((value, weight)),
            Self::Udd(udd, dropped) => {
                // Same `weight > 0.0` gate as the exact weighted buffer (it also rejects NaN).
                // NaN/inf values are skipped by the sketch itself, so don't count them as lost.
                if weight.is_nan() || weight <= 0.0 || !value.is_finite() {
                    return;
                }
                let scaled = (weight
                    * UDD_WEIGHT_SCALE
                        .get()
                        .copied()
                        .unwrap_or(2f64.powi(UDD_MEDIAN_WEIGHT_LOG2)))
                .round();
                if scaled < 1.0 {
                    UDD_WEIGHTS_UNDERFLOWED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    *dropped += weight;
                    return;
                }
                // an `as u64` cast saturates (every f64 below 2^64 casts exactly), and
                // `update_with_weight` panics on u64 overflow of the total: count both instead,
                // so run() can fail the whole run
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                match (scaled < 2f64.powi(64))
                    .then_some(scaled as u64)
                    .filter(|&s| udd.total_weight().checked_add(s).is_some())
                {
                    Some(s) => udd.update_with_weight(value, s),
                    None => {
                        UDD_WEIGHTS_OVERFLOWED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    },
                }
            },
        }
    }

    #[inline]
    fn quantile(&mut self, rank: f64) -> Result<Option<f64>, datasketches::error::Error> {
        match self {
            Self::TDigest(td) => td.quantile(rank),
            Self::Udd(udd, _) => udd.quantile(rank),
            Self::Deferred(_) => unreachable!("QuantileOffload restores sketches before any read"),
        }
    }

    #[inline]
    fn quantiles(&mut self, ranks: &[f64]) -> Result<Option<Vec<f64>>, datasketches::error::Error> {
        match self {
            Self::TDigest(td) => td.quantiles(ranks),
            Self::Udd(udd, _) => udd.quantiles(ranks),
            Self::Deferred(_) => unreachable!("QuantileOffload restores sketches before any read"),
        }
    }

    /// The share of this column's positive weight that was dropped below the scale's cutoff,
    /// or `None` if nothing was dropped.
    fn dropped_share(&self, scale: f64) -> Option<f64> {
        match self {
            Self::Udd(udd, dropped) if *dropped > 0.0 => {
                #[allow(clippy::cast_precision_loss)]
                let kept = udd.total_weight() as f64 / scale;
                Some(*dropped / (*dropped + kept))
            },
            _ => None,
        }
    }

    fn merge(&mut self, other: &Self) {
        match (self, other) {
            (Self::TDigest(s), Self::TDigest(o)) => s.merge(o),
            // `merge` errs only on a config mismatch (impossible: both sides are built from
            // the same constants) or on u64 total-weight overflow, which `Commute::merge`
            // cannot propagate: count it, and run() fails the run.
            (Self::Udd(s, s_dropped), Self::Udd(o, o_dropped)) => {
                *s_dropped += o_dropped;
                if s.merge(o).is_err() {
                    UDD_WEIGHTS_OVERFLOWED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
            },
            // Every chunk of a run is built from the same WhichStats, so engines always match.
            _ => unreachable!("approx-quantile engines differ between chunks of one run"),
        }
    }
}

/// Moves approx-quantile sketch updates (t-digest, or `UDDSketch` under `--weight`) off
/// `compute_pipelined`'s consumer thread, which is the unindexed path's bottleneck (the reader
/// thread mostly waits on it).
///
/// `take` swaps each sketch column's real sketch for a `Deferred` buffer. After every batch, the
/// consumer `drain`s the buffers and sends them to one helper thread, which `apply`s them through
/// the normal update (for `Udd`: scaling, overflow/underflow counting). `restore` puts the real
/// sketches back before `compute_pipelined` returns, so nothing is in flight outside it.
///
/// The result is identical to updating inline, even for the ORDER-DEPENDENT t-digest: each
/// column's sketch is independent, and the single FIFO helper applies that column's values in
/// exactly their file order (batches in arrival order, values within a buffer in push order).
#[cfg(not(target_endian = "big"))]
struct QuantileOffload {
    cols:     Vec<usize>,
    sketches: Vec<QuantileSketch>,
}

#[cfg(not(target_endian = "big"))]
impl QuantileOffload {
    fn take(stats: &mut [Stats], buf_capacity: usize) -> Self {
        let mut cols = Vec::new();
        let mut sketches = Vec::new();
        for (i, s) in stats.iter_mut().enumerate() {
            if matches!(
                s.tdigest.0,
                Some(QuantileSketch::TDigest(_) | QuantileSketch::Udd(..))
            ) && let Some(real) = s
                .tdigest
                .0
                .replace(QuantileSketch::Deferred(Vec::with_capacity(buf_capacity)))
            {
                cols.push(i);
                sketches.push(real);
            }
        }
        Self { cols, sketches }
    }

    fn is_empty(&self) -> bool {
        self.cols.is_empty()
    }

    /// Swaps out the buffered updates of the offloaded `cols`, in `cols` order, swapping in the
    /// emptied buffers of a set the helper has `spare`d (recycled), so steady-state processing
    /// allocates nothing. Only the first few sets, before any is recycled, are allocated.
    fn drain(
        cols: &[usize],
        stats: &mut [Stats],
        spare: Option<Vec<Vec<(f64, f64)>>>,
        buf_capacity: usize,
    ) -> Vec<Vec<(f64, f64)>> {
        let mut bufs = spare.unwrap_or_else(|| {
            cols.iter()
                .map(|_| Vec::with_capacity(buf_capacity))
                .collect()
        });
        for (&i, slot) in cols.iter().zip(bufs.iter_mut()) {
            match &mut stats[i].tdigest.0 {
                Some(QuantileSketch::Deferred(buf)) => std::mem::swap(buf, slot),
                _ => unreachable!("an offloaded column always holds a Deferred buffer"),
            }
        }
        bufs
    }

    /// Helper-thread body: applies each drained set of buffers, in arrival order, then sends
    /// the emptied set back on `recycle` for `drain` to reuse.
    fn apply(
        mut self,
        rx: crossbeam_channel::Receiver<Vec<Vec<(f64, f64)>>>,
        recycle: crossbeam_channel::Sender<Vec<Vec<(f64, f64)>>>,
    ) -> Self {
        for mut bufs in rx {
            for (sketch, buf) in self.sketches.iter_mut().zip(bufs.iter_mut()) {
                for (value, weight) in buf.drain(..) {
                    sketch.update(value, weight);
                }
            }
            // a full recycle channel just drops the set: drain allocates a new one
            let _ = recycle.try_send(bufs);
        }
        self
    }

    fn restore(self, stats: &mut [Stats]) {
        for (i, sketch) in self.cols.into_iter().zip(self.sketches) {
            stats[i].tdigest.0 = Some(sketch);
        }
    }
}

/// Big-endian no-op twin of `QuantileOffload` (DataSketches is unavailable there), so the shared
/// `compute_pipelined` code compiles unchanged and never spawns the helper.
#[cfg(target_endian = "big")]
struct QuantileOffload {
    cols: Vec<usize>,
}

#[cfg(target_endian = "big")]
impl QuantileOffload {
    fn take(_stats: &mut [Stats], _buf_capacity: usize) -> Self {
        Self { cols: Vec::new() }
    }

    fn is_empty(&self) -> bool {
        true
    }

    fn drain(
        _cols: &[usize],
        _stats: &mut [Stats],
        _spare: Option<Vec<Vec<(f64, f64)>>>,
        _buf_capacity: usize,
    ) -> Vec<Vec<(f64, f64)>> {
        Vec::new()
    }

    fn apply(
        self,
        _rx: crossbeam_channel::Receiver<Vec<Vec<(f64, f64)>>>,
        _recycle: crossbeam_channel::Sender<Vec<Vec<(f64, f64)>>>,
    ) -> Self {
        self
    }

    fn restore(self, _stats: &mut [Stats]) {}
}

/// Holds the approx-quantile engine so the `Stats` struct can keep its derived `Clone` and
/// `PartialEq` impls without forcing the upstream sketches (which only derive
/// `Clone`/`Debug`) to grow them.
///
/// Equality between two sketches is not meaningful (different ingestion orders can produce
/// different t-digest centroid layouts even for identical input multisets), so `PartialEq`
/// is a constant `true` — Stats's `PartialEq` is used only in tests for non-quantile fields.
///
/// Serde is intentionally NOT implemented: the field is annotated `#[serde(skip)]` on
/// `Stats::tdigest`, so the derived `Serialize`/`Deserialize` on `Stats` skip this field
/// entirely. Sketch state is intermediate; cache invalidation on `--quantile-method`
/// change rides on `StatsArgs` serialization instead.
#[cfg(not(target_endian = "big"))]
#[derive(Default)]
struct TDigestSlot(Option<QuantileSketch>);

#[cfg(not(target_endian = "big"))]
impl Clone for TDigestSlot {
    #[inline]
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

#[cfg(not(target_endian = "big"))]
impl PartialEq for TDigestSlot {
    #[inline]
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

/// Big-endian fallback for `TDigestSlot`. Apache DataSketches is unavailable on
/// big-endian targets, so we substitute a tuple-struct wrapping `Option<TDigestStub>`
/// — the unit-like `TDigestStub` exposes the same no-op method surface used by the
/// little-endian call sites (`update`, `quantile`, `quantiles`), with the same
/// `Result<Option<_>, _>` return shapes as datasketches 0.6. `Stats::tdigest` is
/// always `Default` (i.e. `Some` is never written) on these targets — the
/// `--quantile-method approx` codepath is rejected upstream by `run()` — so the
/// stub methods are never reached at runtime; they exist only so the shared call
/// sites in `update_modes`, `add_numeric_value`, `to_record`, etc. type-check
/// unchanged.
///
/// `PartialEq` is not needed on the stub itself: the wrapping `TDigestSlot`
/// has an explicit `impl PartialEq` (constant `true`) that mirrors the
/// little-endian semantics.
#[cfg(target_endian = "big")]
#[derive(Default, Clone)]
struct TDigestStub;

#[cfg(target_endian = "big")]
impl TDigestStub {
    #[inline]
    fn update(&mut self, _value: f64, _weight: f64) {}

    #[inline]
    fn quantile(&mut self, _rank: f64) -> Result<Option<f64>, std::convert::Infallible> {
        Ok(None)
    }

    #[inline]
    fn quantiles(&mut self, _ranks: &[f64]) -> Result<Option<Vec<f64>>, std::convert::Infallible> {
        Ok(None)
    }
}

#[cfg(target_endian = "big")]
#[derive(Default, Clone)]
struct TDigestSlot(Option<TDigestStub>);

// Mirror the little-endian `PartialEq` semantics: equality between two
// t-digests isn't meaningful, so `eq` is a constant `true`. On big-endian
// the inner Option is always `None` anyway, but the explicit impl keeps
// the cross-target API symmetric (Stats's derived `PartialEq` is only used
// in tests for non-quantile fields).
#[cfg(target_endian = "big")]
impl PartialEq for TDigestSlot {
    #[inline]
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

/// Wrapper around `datasketches::hll::HllSketch` so the `Stats` struct can keep its
/// derived `Clone`, `PartialEq`, `Serialize`, `Deserialize` impls without forcing the
/// upstream `HllSketch` (which only derives `Clone`/`Debug`) to grow them.
///
/// `PartialEq` is a constant `true` for the same reason as `TDigestSlot`: two HLL sketches
/// over the same multiset can yield slightly different internal states depending on
/// register collisions, but their estimates converge — equality between sketches is not
/// a useful test (Stats's `PartialEq` is used only in tests for non-sketch fields).
///
/// Serde is intentionally NOT implemented: the field is annotated `#[serde(skip)]` on
/// `Stats::hll`, so the derived `Serialize`/`Deserialize` on `Stats` skip this field
/// entirely. HLL state is intermediate; cache invalidation on `--cardinality-method`
/// change rides on `StatsArgs` serialization instead.
#[cfg(not(target_endian = "big"))]
#[derive(Default)]
struct HllSlot(Option<datasketches::hll::HllSketch>);

#[cfg(not(target_endian = "big"))]
impl Clone for HllSlot {
    #[inline]
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

#[cfg(not(target_endian = "big"))]
impl PartialEq for HllSlot {
    #[inline]
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

/// Big-endian fallback for `HllSlot`. Apache DataSketches is unavailable on
/// big-endian targets, so we substitute a tuple-struct wrapping `Option<HllSketchStub>`
/// — the unit-like `HllSketchStub` exposes the same no-op method surface used by the
/// little-endian call sites (`update`, `estimate`). `Stats::hll` is always `Default`
/// (i.e. `Some` is never written) on these targets — the `--cardinality-method approx`
/// codepath is rejected upstream by `run()` — so the stub methods are never reached
/// at runtime; they exist only so the shared call sites in `update_modes` and
/// `to_record` type-check unchanged.
///
/// `PartialEq` is not needed on the stub itself: the wrapping `HllSlot` has
/// an explicit `impl PartialEq` (constant `true`) that mirrors the
/// little-endian semantics.
#[cfg(target_endian = "big")]
#[derive(Default, Clone)]
struct HllSketchStub;

#[cfg(target_endian = "big")]
impl HllSketchStub {
    #[inline]
    fn update(&mut self, _sample: &[u8]) {}

    #[inline]
    fn estimate(&self) -> f64 {
        0.0
    }
}

#[cfg(target_endian = "big")]
#[derive(Default, Clone)]
struct HllSlot(Option<HllSketchStub>);

// Mirror the little-endian `PartialEq` semantics: equality between two
// HLL sketches isn't meaningful, so `eq` is a constant `true`. On big-endian
// the inner Option is always `None` anyway, but the explicit impl keeps
// the cross-target API symmetric (Stats's derived `PartialEq` is only used
// in tests for non-sketch fields).
#[cfg(target_endian = "big")]
impl PartialEq for HllSlot {
    #[inline]
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

#[allow(clippy::unsafe_derive_deserialize)]
#[allow(clippy::struct_field_names)]
#[repr(C, align(64))] // Align to cache line size for better performance
#[derive(Clone, Serialize, Deserialize, PartialEq)]
struct Stats {
    // CACHE LINE 1: Most frequently accessed fields (hot data)
    // Group small, frequently accessed fields together
    typ:              FieldType, // 1 byte - accessed in every add() call
    is_ascii:         bool,      // 1 byte - accessed for strings
    /// Set when --mode-cardinality-cap fires and this column's `modes`/`weighted_modes`
    /// tracker is dropped mid-pass. Output uses `*HIGH_CARDINALITY` / `>=<cap>` sentinels.
    modes_dropped:    bool, // 1 byte
    /// --zero-padded-numeric accumulators (only updated when `which.zero_padded_numeric`).
    /// `zpn_disqualified` is sticky: set the first time a non-null value is not numeric-shaped
    /// (neither an all-ASCII-digit integer, a zero-padded decimal code, nor a parseable float),
    /// after which the per-cell check is skipped. `zpn_has_value` records whether at least one
    /// non-null numeric-shaped value was seen. Combined with the final inferred type at output
    /// time (flagged only when it is String — which `from_sample()` yields when at least one value
    /// carries a leading zero), they identify columns whose leading/padding zeros would be lost if
    /// cast to a number (zip codes, barcodes, padded IDs, ICD-9/Dewey/HS-style decimal
    /// classification codes).
    zpn_disqualified: bool, // 1 byte
    zpn_has_value:    bool,      // 1 byte
    max_precision:    u16,       // 2 bytes - accessed for floats

    // trailing padding inserted automatically by repr(C) to align the following u64 fields
    // (the exact number of bytes depends on the compiler-chosen size of FieldType, which is not
    // #[repr(u8)], so it is intentionally not asserted here)

    // Hot counters - all 8-byte aligned, accessed frequently
    nullcount:          u64, // 8 bytes - frequently updated counter
    /// --weight only: the rows whose weight is positive, i.e. the rows `weighted_modes` counts.
    /// It is the row count the weighted all-unique (`*ALL`) check compares against.
    weighted_mode_rows: u64, // 8 bytes

    // Configuration flags (accessed once during initialization, cold after init)
    which: WhichStats, // 32 bytes - read-only after initialization

    // CACHE LINE 2+: Less frequently accessed but still important
    // Large Option types that may be None, grouped by usage pattern
    sum: Option<TypedSum>, // 32 bytes - updated in add() for numeric types

    // CACHE LINE 3+: Statistics computation fields
    online:          Option<OnlineStats>, // 72 bytes - used for mean/variance calculations
    online_len:      Option<OnlineStats>, // 72 bytes - used for string length stats
    weighted_online: Option<WeightedOnlineStats>, // 72 bytes - Weighted online statistics

    // CACHE LINE 4+: Mode and cardinality computation
    // Counted-runs frequency map: one entry per UNIQUE value (vs the previous
    // Unsorted<Vec<u8>> which buffered every sample - one alloc+copy per row).
    modes:          Option<Frequencies<stats::ByteKey>>, // 48 bytes - used for mode/cardinality
    weighted_modes: Option<HashMap<stats::ByteKey, f64>>, // 48 bytes - weighted mode/antimode

    // CACHE LINE 5+: Sorting-based statistics
    #[allow(clippy::struct_field_names)]
    unsorted_stats:          Option<Unsorted<f64>>, // 32 bytes - median/quartiles/percentiles
    weighted_unsorted_stats: Option<Vec<(f64, f64)>>, /* 24 bytes - (value, weight) tuples for
                                                       * weighted
                                                       * quantiles */
    // Approximate-quantile engine. Mutually exclusive with `unsorted_stats` for a given
    // numeric column: when `which.approx_quantiles` is true and quantiles are requested,
    // values flow into `tdigest` instead of `unsorted_stats`.
    #[serde(skip)]
    tdigest:                 TDigestSlot,

    // Approximate-cardinality engine. Independent of modes: when
    // `which.approx_cardinality && which.cardinality`, every sample is fed to the HLL
    // sketch (regardless of `--mode-cardinality-cap`), and `to_record` emits the HLL
    // estimate in the cardinality column. Mode/antimode tracking is unaffected — they
    // still come from `modes` / `weighted_modes` and obey the cap.
    #[serde(skip)]
    hll: HllSlot,

    // CACHE LINE 6+: Min/Max tracking (largest field, least cache-friendly)
    minmax: Option<TypedMinMax>, // 432 bytes - largest field, accessed less frequently
}

/// Weighted online statistics using the weighted Welford's algorithm (West, 1979).
///
/// This struct implements weighted versions of mean, variance, and standard deviation
/// using an incremental algorithm that processes data in a single pass without storing
/// all values. The algorithm is numerically stable and suitable for streaming data.
///
/// The weighted mean is computed as: mean = `Σ(w_i` * `x_i`) / `Σ(w_i)`
/// The weighted variance uses the frequency weight definition: variance = `S_n` / (`W_n` - 1)
#[derive(Clone, Default, Serialize, Deserialize, PartialEq)]
struct WeightedOnlineStats {
    /// Sum of all weights: `W_n` = `Σ(w_i)`
    sum_weights:              f64,
    /// Current weighted mean: `M_n`
    weighted_mean:            f64,
    /// Sum of squared differences: `S_n` = `Σ(w_i` * (`x_i` - M_{i-1}) * (`x_i` - `M_i`))
    sum_squared_diffs:        f64,
    /// Sum of weighted logarithms: `Σ(w_i` * `ln(x_i)`) for weighted geometric mean
    sum_weighted_logs:        f64,
    /// Sum of weights for positive values (used as denominator for geometric mean)
    sum_weights_positive:     f64,
    /// Sum of weighted reciprocals: `Σ(w_i` / `x_i`) for weighted harmonic mean
    sum_weighted_reciprocals: f64,
    /// Sum of weights for non-zero values (used as denominator for harmonic mean)
    sum_weights_nonzero:      f64,
    /// Count of samples (for compatibility with `OnlineStats` interface)
    count:                    usize,
}

impl WeightedOnlineStats {
    /// Creates a new `WeightedOnlineStats` with all values initialized to zero.
    const fn new() -> Self {
        Self {
            sum_weights:              0.0,
            weighted_mean:            0.0,
            sum_squared_diffs:        0.0,
            sum_weighted_logs:        0.0,
            sum_weights_positive:     0.0,
            sum_weighted_reciprocals: 0.0,
            sum_weights_nonzero:      0.0,
            count:                    0,
        }
    }

    /// Adds a weighted sample to the statistics.
    ///
    /// # Arguments
    ///
    /// * `x` - The sample value
    /// * `w` - The weight for this sample (must be >= 0)
    ///
    /// # Algorithm
    ///
    /// Uses the weighted incremental algorithm:
    /// - `W_n` = W_{n-1} + `w_n`
    /// - `M_n` = M_{n-1} + (`w_n` / `W_n`) * (`x_n` - M_{n-1})
    /// - `S_n` = S_{n-1} + `w_n` * (`x_n` - M_{n-1}) * (`x_n` - `M_n`)
    /// - For geometric mean: accumulate `w_i` * `ln(x_i)` (only if `x_i` > 0)
    /// - For harmonic mean: accumulate `w_i` / `x_i` (only if `x_i` != 0)
    #[inline]
    fn add_weighted(&mut self, x: f64, w: f64) {
        // The explicit NaN test is the point: a bare `w <= 0.0` is FALSE for NaN, so one NaN
        // weight slipped into the accumulator and poisoned the column's weighted moments
        // forever. This is exactly equivalent to the sibling site's `weight > 0.0` gate
        // (the weighted-quantile buffer), spelled out rather than written
        // as `!(w > 0.0)` so the NaN case is visible instead of implied. add_row now
        // normalizes non-finite weights to 1.0 before they reach here, so this is the belt to
        // that braces - but both sites now agree, which is what stops them drifting.
        if w.is_nan() || w <= 0.0 {
            return;
        }

        self.count += 1;
        self.sum_weights += w;

        let delta = x - self.weighted_mean;
        self.weighted_mean = (w / self.sum_weights).mul_add(delta, self.weighted_mean);
        let delta2 = x - self.weighted_mean;
        self.sum_squared_diffs = (w * delta).mul_add(delta2, self.sum_squared_diffs);

        // Accumulate weighted logs for geometric mean (only if x > 0)
        if x > 0.0 {
            self.sum_weighted_logs = w.mul_add(x.ln(), self.sum_weighted_logs);
            self.sum_weights_positive += w;
        }

        // Accumulate weighted reciprocals for harmonic mean (only if x != 0)
        if x != 0.0 {
            self.sum_weighted_reciprocals += w / x;
            self.sum_weights_nonzero += w;
        }
    }

    /// Returns the weighted mean.
    #[inline]
    const fn mean(&self) -> f64 {
        self.weighted_mean
    }

    /// Returns the weighted variance using frequency weight definition.
    ///
    /// Uses denominator (`W_n` - 1) for sample variance when weights represent frequency counts.
    #[inline]
    fn variance(&self) -> f64 {
        if self.sum_weights <= 1.0 {
            return 0.0;
        }
        self.sum_squared_diffs / (self.sum_weights - 1.0)
    }

    /// Returns the weighted standard deviation.
    #[inline]
    fn stddev(&self) -> f64 {
        self.variance().sqrt()
    }

    /// Returns the weighted geometric mean.
    ///
    /// Formula: `exp(Σ(w_i` * `ln(x_i)`) / `Σ(w_i)`) where sums are over positive values only.
    ///
    /// Returns NaN if no positive values were encountered or if `sum_weights_positive` is zero.
    #[inline]
    fn geometric_mean(&self) -> f64 {
        if self.sum_weights_positive <= 0.0 || self.sum_weighted_logs.is_nan() {
            return f64::NAN;
        }
        (self.sum_weighted_logs / self.sum_weights_positive).exp()
    }

    /// Returns the weighted harmonic mean.
    ///
    /// Formula: `Σ(w_i)` / `Σ(w_i` / `x_i`) where sums are over non-zero values only.
    ///
    /// Returns NaN if no non-zero values were encountered or if `sum_weighted_reciprocals` is zero.
    #[inline]
    fn harmonic_mean(&self) -> f64 {
        if self.sum_weights_nonzero <= 0.0 || self.sum_weighted_reciprocals <= 0.0 {
            return f64::NAN;
        }
        self.sum_weights_nonzero / self.sum_weighted_reciprocals
    }

    /// Returns the number of samples added (for compatibility).
    #[inline]
    const fn len(&self) -> usize {
        self.count
    }

    /// Merges another `WeightedOnlineStats` into this one.
    ///
    /// This is used for parallel processing where statistics from different
    /// chunks need to be combined.
    fn merge(&mut self, other: &WeightedOnlineStats) {
        if other.sum_weights == 0.0 {
            return;
        }
        if self.sum_weights == 0.0 {
            *self = other.clone();
            return;
        }

        let total_weights = self.sum_weights + other.sum_weights;
        let delta = other.weighted_mean - self.weighted_mean;

        // Update sum of squared differences using parallel merge formula
        // self.sum_squared_diffs += other.sum_squared_diffs
        //     + (self.sum_weights * other.sum_weights / total_weights) * delta * delta;
        // below is the fused multiply-add implementation of the above formula
        self.sum_squared_diffs += delta.mul_add(
            delta * (self.sum_weights * other.sum_weights / total_weights),
            other.sum_squared_diffs,
        );

        // Update weighted mean
        // self.weighted_mean = (self.sum_weights * self.weighted_mean
        //     + other.sum_weights * other.weighted_mean)
        //     / total_weights;
        // below is the fused multiply-add implementation of the above formula
        self.weighted_mean = self
            .sum_weights
            .mul_add(self.weighted_mean, other.sum_weights * other.weighted_mean)
            / total_weights;
        // Update sum of weighted logs and reciprocals (simple addition)
        self.sum_weighted_logs += other.sum_weighted_logs;
        self.sum_weights_positive += other.sum_weights_positive;
        self.sum_weighted_reciprocals += other.sum_weighted_reciprocals;
        self.sum_weights_nonzero += other.sum_weights_nonzero;
        // Update sum of weights and count
        self.sum_weights = total_weights;
        self.count += other.count;
    }
}

/// Computes weighted quantile from (value, weight) pairs.
///
/// # Arguments
///
/// * `data` - Vector of (value, weight) tuples (must be sorted by value, as sorted by
///   `to_record()`)
/// * `percentile` - Percentile to compute (0.0 to 1.0, e.g., 0.5 for median)
///
/// # Returns
///
/// The value at the specified percentile, computed using the weighted nearest-rank method (no
/// interpolation).
/// Sum of the weights of `data`, folded in slice order from 0.0 - the SAME order and start as
/// the running `cum += w` in the weighted quantile functions below. Each of them derives its
/// total from the slice it walks (never from a caller): float addition is not associative, so a
/// total summed in any other order (input order, or value order for `weighted_mad`'s re-sorted
/// deviations) can land just above the final running sum and leave the p100/Q3 target - or a
/// median sitting exactly on a half-weight boundary - unreached.
fn weighted_total(data: &[(f64, f64)]) -> f64 {
    data.iter().fold(0.0, |acc, &(_, w)| acc + w)
}

fn weighted_quantile(data: &[(f64, f64)], percentile: f64) -> Option<f64> {
    let total_weight = weighted_total(data);
    if data.is_empty() || total_weight <= 0.0 {
        return None;
    }

    // Data is already sorted by to_record() before calling this function
    // No need to check or sort again

    let target_weight = percentile * total_weight;
    let mut cum_weight = 0.0;

    for &(value, weight) in data {
        cum_weight += weight;
        // Return the value at which cumulative weight first reaches or exceeds the target
        // This is the "nearest rank" method for weighted quantiles
        if cum_weight >= target_weight {
            return Some(value);
        }
    }

    // If we reach here, return the last value
    data.last().map(|(v, _)| *v)
}

/// Computes weighted quartiles (Q1, Q2, Q3) from (value, weight) pairs.
///
/// # Arguments
///
/// * `data` - Vector of (value, weight) tuples (must be sorted by value, as sorted by
///   `to_record()`)
///
/// # Returns
///
/// Option containing (Q1, Q2, Q3) if data is not empty and its total weight is > 0, None otherwise.
fn weighted_quartiles(data: &[(f64, f64)]) -> Option<(f64, f64, f64)> {
    let total_weight = weighted_total(data);
    if data.is_empty() || total_weight <= 0.0 {
        return None;
    }
    // Data is already sorted by to_record() before calling this function
    // No need to check or sort again
    let thresholds = [
        0.25_f64 * total_weight,
        0.5_f64 * total_weight,
        0.75_f64 * total_weight,
    ];
    let mut results: [Option<f64>; 3] = [None, None, None];
    let mut cumulative_weight = 0.0_f64;
    let mut t_idx = 0_usize;
    for (value, weight) in data {
        cumulative_weight += *weight;
        // Assign values when cumulative weight first reaches/exceeds each threshold.
        while t_idx < thresholds.len() && cumulative_weight >= thresholds[t_idx] {
            if results[t_idx].is_none() {
                results[t_idx] = Some(*value);
            }
            t_idx += 1;
        }
        if t_idx >= thresholds.len() {
            break;
        }
    }
    if let (Some(q1), Some(q2), Some(q3)) = results.into() {
        Some((q1, q2, q3))
    } else {
        None
    }
}

/// Computes weighted median from (value, weight) pairs.
///
/// # Arguments
///
/// * `data` - Vector of (value, weight) tuples
///
/// # Returns
///
/// The weighted median value if data is not empty, None otherwise.
fn weighted_median(data: &[(f64, f64)]) -> Option<f64> {
    weighted_quantile(data, 0.5)
}

/// Computes weighted Median Absolute Deviation (MAD) from (value, weight) pairs.
///
/// # Arguments
///
/// * `data` - Vector of (value, weight) tuples (must be sorted by value, as sorted by
///   `to_record()`)
/// * `median` - The weighted median value
///
/// # Returns
///
/// The weighted MAD value if data is not empty, None otherwise.
fn weighted_mad(data: &[(f64, f64)], median: f64) -> Option<f64> {
    if data.is_empty() {
        return None;
    }

    // Calculate absolute deviations from the median
    let mut abs_deviations: Vec<(f64, f64)> = data
        .iter()
        .map(|&(value, weight)| ((value - median).abs(), weight))
        .collect();

    // Sort abs_deviations by absolute deviation value (new data, needs sorting)
    // Use parallel sort only for large datasets to avoid thread pool overhead
    if abs_deviations.len() > PAR_SORT_THRESHOLD {
        abs_deviations.par_sort_unstable_by(|a, b| {
            a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal)
        });
    } else {
        abs_deviations
            .sort_unstable_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    }

    // Calculate weighted median of absolute deviations
    weighted_median(&abs_deviations)
}

/// Renders a mode/antimode value for output: the empty value is the NULL value, so it is shown
/// as `NULL` rather than as an empty string that reads as "no mode".
fn null_aware_str(value: &[u8]) -> std::borrow::Cow<'_, str> {
    if value.is_empty() {
        std::borrow::Cow::Borrowed(NULL_MODE)
    } else {
        util::bytes_to_cow_str(value)
    }
}

const NULL_MODE: &str = "NULL";

/// Byte length of `values` rendered by [`null_aware_str`] and joined by `separator`.
///
/// Exact for valid UTF-8 and a lower bound otherwise: lossy replacement and whitespace
/// visualization only ever lengthen a value.
fn joined_len(values: &[impl AsRef<[u8]>], separator: &str) -> usize {
    let values_len: usize = values
        .iter()
        .map(|v| match v.as_ref().len() {
            0 => NULL_MODE.len(),
            len => len,
        })
        .sum();
    values_len + separator.len() * values.len().saturating_sub(1)
}

/// Joins modes rendered by [`null_aware_str`] into one preallocated String, visualizing
/// whitespace per value when asked.
///
/// Used by both weighted and unweighted mode formatting paths.
fn format_modes(modes: &[impl AsRef<[u8]>], separator: &str, visualize_ws: bool) -> String {
    let mut modes_list = String::with_capacity(joined_len(modes, separator));
    for (i, mode) in modes.iter().enumerate() {
        if i > 0 {
            modes_list.push_str(separator);
        }
        let value = null_aware_str(mode.as_ref());
        if visualize_ws {
            util::push_visualized_whitespace(&mut modes_list, &value);
        } else {
            modes_list.push_str(&value);
        }
    }
    modes_list
}

/// Formats a list of antimodes into a display string with optional preview prefix,
/// NULL handling, and length truncation.
///
/// Used by both weighted and unweighted antimode formatting paths.
fn format_antimodes(
    antimodes: &[impl AsRef<[u8]>],
    antimodes_count: usize,
    separator: &str,
    max_len: usize,
    visualize_ws: bool,
) -> String {
    // We only store the first MAX_ANTIMODES antimodes
    // so if antimodes_count > MAX_ANTIMODES, add the "*PREVIEW: " prefix
    let prefix = if antimodes_count > MAX_ANTIMODES {
        "*PREVIEW: "
    } else {
        ""
    };

    // Only the first max_len + 2 bytes decide the output, so stop copying once that many are in.
    // Not max_len + 1: utf8_truncate(_, max_len + 1) below leaves a string of exactly
    // max_len + 1 bytes whole (still adding "..."), so a copy cut there would skip a truncation
    // the full string gets. max_len is usize::MAX when QSV_ANTIMODES_LEN=0 disables
    // truncation, hence the saturating math.
    let needed = max_len.saturating_add(2);
    // Copying can overshoot `needed` by a separator or by the tail of a multi-byte char (< 4),
    // and "..." can follow a string of up to max_len + 1 bytes, so this slack avoids regrowth.
    let capacity = (prefix.len() + joined_len(antimodes, separator))
        .min(needed.saturating_add(separator.len() + 3));
    let mut antimodes_list = String::with_capacity(capacity);
    antimodes_list.push_str(prefix);

    // an empty antimode is the NULL value; decide per element, since sniffing the joined string
    // for a leading separator missed a lone NULL and invented one for a value like "|a"
    for (i, antimode) in antimodes.iter().enumerate() {
        if antimodes_list.len() >= needed {
            break;
        }
        if i > 0 {
            antimodes_list.push_str(separator);
        }
        let value = null_aware_str(antimode.as_ref());
        let room = needed.saturating_sub(antimodes_list.len());
        antimodes_list.push_str(&value[..value.ceil_char_boundary(room)]);
    }

    // truncate at max_len characters with an ellipsis
    if antimodes_list.len() > max_len {
        util::utf8_truncate(&mut antimodes_list, max_len + 1);
        antimodes_list.push_str("...");
    }

    if visualize_ws {
        util::visualize_whitespace(&antimodes_list)
    } else {
        antimodes_list
    }
}

fn weighted_percentiles(data: &[(f64, f64)], percentile_list: &[u8]) -> Option<Vec<f64>> {
    let total_weight = weighted_total(data);
    if data.is_empty() || total_weight <= 0.0 {
        return None;
    }

    // Data is already sorted by to_record() before calling this function
    // No need to check or sort again

    // Target cumulative weight per percentile, keeping each one's original index so
    // results come back in the requested order. p/100 * W and p * W / 100 each round
    // above the exact boundary for some inputs, so use the smaller:
    // - unit weights on 1..=100: 0.07 * 100.0 is 7.000000000000001 and p7 returned 8 (#5225); 7.0 *
    //   100.0 / 100.0 is exactly 7.
    // - equal weights 0.013: 50.0 * 0.026 / 100.0 is 0.013000000000000001; 0.5 * 0.026 is exactly
    //   0.013.
    // If p * W overflows, min() falls back to p/100 * W.
    // p100 is the total itself, which the running sum below reaches exactly: it folds the
    // same data in the same order as weighted_total.
    let mut targets: Vec<(f64, usize)> = percentile_list
        .iter()
        .enumerate()
        .map(|(idx, &p)| {
            let target = if p >= 100 {
                total_weight
            } else {
                let p = f64::from(p);
                (p / 100.0 * total_weight).min(p * total_weight / 100.0)
            };
            (target, idx)
        })
        .collect();
    // targets is typically 5-10 elements (percentile list), so parallel sort overhead
    // exceeds the sorting time. Use regular sort instead.
    targets.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let mut results = vec![0.0; percentile_list.len()];
    let mut cum_weight = 0.0;
    let mut target_idx = 0;
    for &(value, weight) in data {
        cum_weight += weight;
        while target_idx < targets.len() && cum_weight >= targets[target_idx].0 {
            let original_idx = targets[target_idx].1;
            results[original_idx] = value;
            target_idx += 1;
        }
        if target_idx == targets.len() {
            break;
        }
    }

    Some(results)
}

/// The number of decimal places in the shortest rendering of `value` that round-trips.
///
/// zmij renders a float below 1e-5 or from 1e16 up in exponent form (`1.5e-7`, `1e+21`), where
/// the digits after the `.` are not the decimal places: `1.5e-7` is 0.00000015, which has 8.
/// A whole number counts 1 place either way, as `2.0` does. Zero and non-finite values (a
/// `NaN` or `inf` cell parses as a float) count none - `format_finite` leaves the rendering of
/// a non-finite value unspecified.
#[inline]
fn float_decimal_places(value: f64) -> u16 {
    if value == 0.0 || !value.is_finite() {
        return 0;
    }
    let mut buffer = zmij::Buffer::new();
    let rendered = buffer.format_finite(value);
    let (mantissa, exponent) = match rendered.split_once('e') {
        // the exponent is at most 3 digits with an optional sign, so the parse cannot fail
        Some((mantissa, exponent)) => (mantissa, exponent.parse::<i32>().unwrap_or(0)),
        None => (rendered, 0),
    };
    let fraction_len = mantissa
        .split_once('.')
        .map_or(0, |(_, fraction)| fraction.len()) as i32;
    (fraction_len - exponent).max(1) as u16
}

/// Converts a timestamp in milliseconds to RFC3339 format.
///
/// This function converts a Unix timestamp (in milliseconds) to a human-readable
/// RFC3339 formatted string. It handles both date and datetime types, returning
/// only the date component for date types.
///
/// # Arguments
///
/// * `timestamp` - Unix timestamp in milliseconds
/// * `typ` - The field type (`TDate` or `TDateTime`)
///
/// # Returns
///
/// A string in RFC3339 format (e.g., "2023-01-15T10:30:00Z" or "2023-01-15")
///
/// # Behavior
///
/// * **`TDate`**: Returns only the date component - normally `YYYY-MM-DD`, but chrono renders a
///   year outside `0..=9999` in expanded signed form (`+12000-01-01`, `-10000-01-01`), which the
///   Tukey fences of a wide-spread date column can reach
/// * **`TDateTime`**: Returns full RFC3339 format with time and timezone
/// * **Invalid Timestamps**: Returns default RFC3339 format for invalid timestamps
#[inline]
fn timestamp_ms_to_rfc3339(timestamp: i64, typ: FieldType) -> String {
    let date_val = chrono::DateTime::from_timestamp_millis(timestamp)
        .unwrap_or_default()
        .to_rfc3339();

    // if type = Date, only return the date component
    // do not return the time component
    if typ == TDate {
        // Split at the RFC3339 'T' separator rather than slicing a fixed 10 bytes: chrono
        // renders a year outside 0..=9999 in EXPANDED form (`+12000-01-01T…`, `-10000-01-01T…`),
        // which is more than 10 bytes before the 'T', so the fixed slice cut it mid-token and
        // emitted `+12000-01-` as if it were a date. Reachable from ordinary data - a Date
        // column with a wide spread pushes the Tukey fences (`q3 + 3*IQR`) past year 9999.
        return date_val.split('T').next().unwrap_or(&date_val).to_string();
    }
    date_val
}

/// Snaps an approx-quantile estimate for a `Date` column to the nearest day.
///
/// Date values are UTC-midnight epoch-ms, but a sketch returns an estimate, not an observed
/// value: one a hair below midnight (`UDDSketch`) or hours off it (t-digest interpolation)
/// was truncated by the date formatting to the PREVIOUS day. Snapping before the fences,
/// IQR and skewness are derived keeps them consistent with the dates shown.
#[inline]
fn snap_approx_date(estimate: f64, typ: FieldType) -> f64 {
    if typ == TDate {
        (estimate / MS_IN_DAY).round() * MS_IN_DAY
    } else {
        estimate
    }
}

impl Stats {
    /// Creates a new `Stats` object with the specified configuration.
    ///
    /// This function initializes a `Stats` object with all fields set to their default
    /// values and optional components created based on the `WhichStats` configuration.
    /// The object is optimized for performance with cache-line aligned fields.
    ///
    /// # Arguments
    ///
    /// * `which` - Configuration specifying which statistics to compute
    ///
    /// # Returns
    ///
    /// A new `Stats` object ready for statistics computation
    ///
    /// # Initialization Details
    ///
    /// * **Default Values**: All basic fields are initialized to sensible defaults
    /// * **Optional Components**: Creates `TypedSum`, `TypedMinMax`, `OnlineStats`, etc. based on
    ///   configuration
    /// * **Memory Pre-allocation**: Pre-allocates memory for unsorted statistics based on record
    ///   count
    /// * **Cache Optimization**: Fields are organized for optimal cache line usage
    ///
    /// # Performance
    ///
    /// * **Efficient Allocation**: Only allocates memory for enabled statistics
    /// * **Cache-Friendly**: Field layout optimized for CPU cache lines
    /// * **Pre-allocation**: Uses record count to pre-allocate appropriate memory sizes
    fn new(which: WhichStats, expected_rows: usize) -> Stats {
        let use_weights = which.use_weights;
        let (mut sum, mut minmax, mut online, mut online_len, mut modes, mut unsorted_stats) =
            (None, None, None, None, None, None);
        let mut weighted_online = None;
        let mut weighted_unsorted_stats = None;
        let mut weighted_modes = None;

        if which.sum {
            sum = Some(TypedSum::default());
        }
        if which.range {
            minmax = Some(TypedMinMax::default());
        }
        if which.dist {
            online = Some(stats::OnlineStats::default());
            // only stddev/variance are read from online_len, so skip the per-sample
            // ln()/reciprocal for the never-output geometric/harmonic means
            online_len = Some(stats::OnlineStats::without_hg_sums());
            if use_weights {
                weighted_online = Some(WeightedOnlineStats::new());
            }
        }

        // preallocate memory for the unsorted stats structs.
        // expected_rows is the index row count (indexed sequential), the chunk
        // size (parallel worker), or on the unindexed path an ESTIMATE from
        // estimate_record_count - or 0 when no allocation below consumes it
        // (see WhichStats::uses_capacity_hint). Vec::with_capacity(0) doesn't
        // allocate, and the frequency map capacities below clamp to a small
        // minimum. If the row count is underestimated (an estimate, or a
        // partial count after a CSV read error), the accumulators simply grow
        // organically - capacity is never a limit.
        // NOTE: this was previously read from RECORD_COUNT, which is only set
        // AFTER the compute pass, so a 10,000 fallback was always used (and
        // the repeat_n clone in new_stats discarded the reservation anyway).
        let record_count = expected_rows;
        // Under --cardinality-method approx with mode tracking off, the HLL sketch
        // alone covers the cardinality column — skip allocating the exact modes
        // tracker (Unsorted/HashMap) entirely. When mode/antimode are also requested
        // we still need the exact tracker for those columns.
        let need_exact_modes_tracker =
            which.mode || (which.cardinality && !which.approx_cardinality);
        if need_exact_modes_tracker {
            if use_weights {
                // When using weights, weighted_modes handles both mode/antimode and cardinality
                // computation, so we don't need the separate modes (Unsorted) tracker
                // Estimate capacity: assume average cardinality of 10% of records
                weighted_modes = Some(HashMap::with_capacity((record_count / 10).max(16)));
            } else {
                // Frequencies grows with UNIQUE values, not rows. Use the same
                // 10%-of-rows cardinality heuristic as weighted_modes, capped:
                // hashbrown's with_capacity eagerly allocates its bucket array,
                // so an uncapped hint on a billion-row file would waste RSS.
                modes = Some(Frequencies::with_capacity(
                    (record_count / 10).clamp(16, 65_536),
                ));
            }
        }
        // we use the same Unsorted struct for median, mad, quartiles & percentiles —
        // unless --quantile-method approx is set, in which case we route values to a
        // t-digest instead. The two engines are mutually exclusive for a given Stats
        // instance.
        //
        // The `if which.approx_quantiles` branch is compiled out entirely on
        // big-endian: Apache DataSketches is unavailable there, so even an
        // internal caller that constructs `WhichStats { approx_quantiles: true,
        // .. }` directly (bypassing the CLI rejection in `run()`) takes the
        // exact path. This is stronger than gating only the allocation expression
        // with `cfg_select!`+`unreachable!()` — on big-endian there is no runtime
        // panic path at all, since the branch does not exist.
        //
        // On little-endian, `TDigestMut::new` is fallible as of datasketches 0.5
        // (it rejects k < 10). k is the literal 200 below, so the error arm is
        // unreachable and we `.expect()` it: `Stats::new` returns `Stats`, not a
        // `Result`, and the same is true of the `HllUnion` construction in
        // `Commute::merge`, whose trait signature cannot propagate an error either.
        let needs_quantiles = which.quartiles || which.median || which.mad || which.percentiles;
        #[cfg_attr(target_endian = "big", allow(unused_mut))]
        let mut tdigest = TDigestSlot::default();
        if needs_quantiles {
            #[cfg(not(target_endian = "big"))]
            if which.approx_quantiles {
                tdigest = TDigestSlot(Some(if use_weights {
                    // t-digest has no weighted update; UDDSketch does (see UDD_INITIAL_ALPHA).
                    QuantileSketch::Udd(
                        datasketches::uddsketch::UddSketch::new(UDD_MAX_BUCKETS, UDD_INITIAL_ALPHA)
                            .expect("UDD_MAX_BUCKETS and UDD_INITIAL_ALPHA are within range"),
                        0.0,
                    )
                } else {
                    // k=200 is the upstream default; ~1% rank error, more accurate at the
                    // tails.
                    QuantileSketch::TDigest(
                        datasketches::tdigest::TDigestMut::new(200)
                            .expect("t-digest k=200 is >= the minimum of 10"),
                    )
                }));
            } else {
                // one buffer, not both: a weighted run reads its quantiles from the weighted
                // buffer only, and rows with a zero or negative weight are in neither
                if use_weights {
                    weighted_unsorted_stats = Some(Vec::with_capacity(record_count));
                } else {
                    unsorted_stats = Some(stats::Unsorted::with_capacity(record_count));
                }
            }
            #[cfg(target_endian = "big")]
            {
                // Exact path is the only path here: t-digest is compiled out.
                // one buffer, not both: a weighted run reads its quantiles from the weighted
                // buffer only, and rows with a zero or negative weight are in neither
                if use_weights {
                    weighted_unsorted_stats = Some(Vec::with_capacity(record_count));
                } else {
                    unsorted_stats = Some(stats::Unsorted::with_capacity(record_count));
                }
            }
        }
        // HyperLogLog cardinality engine: allocate when --cardinality-method approx
        // is selected AND cardinality output is enabled. HLL_LG_K (12) gives ~1.5%
        // RSE with ~5KB per column. Hll8 stores 8 bits per register (no decode work
        // on update); memory is the same order whether sparse or dense.
        //
        // NOT allocated when mode tracking is on with no --mode-cardinality-cap: the
        // exact tracker is then kept for the whole run (see need_exact_modes_tracker
        // above), so its exact cardinality is free, and a sketch would only add
        // per-sample hashing to report a worse number. With a cap the tracker may be
        // dropped, and the sketch is what reports cardinality for those columns.
        //
        // Compiled out entirely on big-endian — Apache DataSketches is unavailable,
        // so `hll` is always the zero-sized default there (`HllSlot` is a
        // unit-like ZST on big-endian).
        #[cfg(not(target_endian = "big"))]
        let hll = if which.cardinality
            && which.approx_cardinality
            && !(which.mode && which.mode_cardinality_cap == 0)
        {
            HllSlot(Some(
                datasketches::hll::HllSketch::new(HLL_LG_K, datasketches::hll::HllType::Hll8)
                    .expect("HLL_LG_K is within the supported lg_config_k range of [4, 21]"),
            ))
        } else {
            HllSlot::default()
        };
        #[cfg(target_endian = "big")]
        let hll = HllSlot::default();
        Stats {
            typ: FieldType::default(),
            is_ascii: true,
            modes_dropped: false,
            zpn_disqualified: false,
            zpn_has_value: false,
            max_precision: 0,
            nullcount: 0,
            weighted_mode_rows: 0,
            which,
            sum,
            online,
            online_len,
            weighted_online,
            modes,
            weighted_modes,
            unsorted_stats,
            weighted_unsorted_stats,
            tdigest,
            hll,
            minmax,
        }
    }

    /// Adds a sample value to the statistics computation.
    ///
    /// This is the core method for accumulating statistics. It processes a single
    /// field value, updates type inference, and accumulates all relevant statistics
    /// based on the current configuration. This method is called for every field
    /// in every record during CSV processing.
    ///
    /// # Arguments
    ///
    /// * `sample` - The field value as bytes to process
    /// * `weight` - The weight for this sample (defaults to 1.0 when not using weights)
    /// * `infer_dates` - Whether to attempt date inference for this field
    /// * `infer_boolean` - Whether to attempt boolean inference for this field
    /// * `prefer_dmy` - Whether to prefer day/month/year date format over month/day/year
    ///
    /// # Process
    ///
    /// 1. **Type Inference**: Updates the field type based on the sample
    /// 2. **Early Return**: Skips computation if only type inference is needed
    /// 3. **Statistics Accumulation**: Updates all enabled statistics
    /// 4. **Performance Optimization**: Uses unsafe code for hot path operations
    ///
    /// # Statistics Updated
    ///
    /// * **Type Information**: Field type, ASCII flag, max precision
    /// * **Counters**: Null count, string length sum
    /// * **Sum Statistics**: Numeric sums for different types
    /// * **Min/Max**: Range and extreme value tracking
    /// * **Online Statistics**: Mean, variance, standard deviation
    /// * **Mode Statistics**: Mode and cardinality tracking
    /// * **Unsorted Statistics**: Data for median, quartiles, percentiles
    ///
    /// # Performance
    ///
    /// * **Always Inline**: Marked as `#[inline(always)]` for maximum performance
    /// * **Hot Path Optimization**: Critical path is highly optimized
    /// * **Unsafe Operations**: Uses unsafe code for bounds checking avoidance
    /// * **Conditional Computation**: Only computes enabled statistics
    ///
    /// # Safety
    ///
    /// * Uses unsafe code for performance-critical operations.
    /// * Updates modes/cardinality trackers with a sample value. Weighted modes and unweighted
    ///   modes are mutually exclusive.
    #[allow(clippy::inline_always)]
    #[inline(always)]
    fn update_modes(&mut self, sample: &[u8], weight: f64) {
        // --weight: zero/negative weights "do not contribute to the statistics". Without this
        // guard a 0-weight value still became a mode-table key (inflating cardinality and
        // surfacing as an antimode with 0 occurrences). add_row maps non-finite weights to 1.0,
        // so `<= 0.0` is the complete exclusion test.
        if self.which.use_weights {
            if weight <= 0.0 {
                return;
            }
            self.weighted_mode_rows += 1;
        }

        // HLL is independent of the mode-cardinality cap: feed every sample regardless
        // of whether the exact mode tracker has been dropped. This is what lets us
        // surface a precise cardinality estimate even when modes/antimodes are gated.
        if let Some(hll_sketch) = self.hll.0.as_mut() {
            hll_sketch.update(sample);
        }

        // --mode-cardinality-cap: when set, drop the tracker once it grows past the cap
        // and surface the abandonment via `modes_dropped` so to_record() can emit
        // sentinels. cap == 0 (default) means unbounded — preserves today's behavior.
        let cap = self.which.mode_cardinality_cap;
        if let Some(ref mut wm) = self.weighted_modes {
            // Weighted modes: HashMap::len() == unique-values seen (true cardinality).
            // Existing-key updates don't grow the map, so check the cap only on the
            // new-key branch — this preserves the get_mut fast path AND ensures the
            // tracker never exceeds `cap` entries (peak == cap exactly).
            if let Some(val) = wm.get_mut(stats::ByteKeyRef::new(sample)) {
                *val += weight;
            } else if cap > 0 && wm.len() as u64 >= cap {
                // Adding a new key would push len to cap + 1; drop instead.
                self.weighted_modes = None;
                self.modes_dropped = true;
            } else {
                wm.insert(stats::ByteKey::from_slice(sample), weight);
            }
        } else if let Some(v) = self.modes.as_mut() {
            // Unweighted modes: Frequencies::len() == unique values seen (true
            // cardinality), same cap semantics as the weighted tracker.
            // add_borrowed_capped single-probes: existing keys always increment
            // (the map doesn't grow); a NEW key that would push the tracker past
            // `cap` unique entries is rejected and we drop the tracker instead.
            if !v.add_borrowed_capped(sample, cap) {
                self.modes = None;
                self.modes_dropped = true;
            }
        }
    }

    /// * Assumes valid UTF-8 input for string operations
    /// * Bounds checking is avoided where safe
    #[allow(clippy::inline_always)]
    #[inline(always)]
    fn add(
        &mut self,
        sample: &[u8],
        weight: f64,
        infer_dates: bool,
        infer_boolean: bool,
        prefer_dmy: bool,
    ) {
        let (sample_type, int_val, float_val) =
            FieldType::from_sample(infer_dates, prefer_dmy, sample, self.typ);
        self.typ.merge(sample_type);

        // we're inferring --typesonly, so don't add samples to compute statistics
        // unless we need to --infer-boolean. In which case, we need --cardinality
        // and --range, so we need to add samples.
        // Early return for the uncommon typesonly case
        // Most of the time we're NOT doing typesonly, so put this check first
        if self.which.typesonly && !infer_boolean {
            return;
        }

        let t = self.typ;

        // typesonly + infer_boolean: only need minmax + cardinality for boolean inference
        if self.which.typesonly {
            // safety: MinMax is enabled because range=true is set for infer_boolean.
            // The preceding `if self.which.typesonly && !infer_boolean { return; }` guard
            // ensures we only reach here when infer_boolean is true.
            debug_assert!(
                self.minmax.is_some(),
                "minmax must be enabled for typesonly+infer_boolean"
            );
            unsafe {
                self.minmax
                    .as_mut()
                    .unwrap_unchecked()
                    .add_with_parsed(t, sample, float_val, int_val);
            }
            self.update_modes(sample, weight);
            if sample_type == TNull {
                self.nullcount += 1;
            }
            return;
        }

        // --zero-padded-numeric tracking (gated by the flag; zero cost otherwise).
        // Runs for every non-typesonly, non-null sample. The sticky `zpn_disqualified` bit means
        // non-numeric columns pay only a single bool check after their first value; only genuinely
        // numeric-shaped columns get scanned for the whole pass. A value is numeric-shaped if it is
        // an all-digit integer, a zero-padded decimal code, or a plain float. A column is flagged
        // at output time when it is numeric-shaped throughout AND its final inferred type is String
        // — which from_sample() yields only when at least one value carried a leading zero (a zip
        // code/padded id, or a zero-padded float like 007.1).
        if self.which.zero_padded_numeric && !self.zpn_disqualified && b"" != sample {
            if sample_type == TFloat
                || sample.iter().all(u8::is_ascii_digit)
                || is_zero_padded_number(sample)
                || fast_float2::parse::<f64, &[u8]>(sample).is_ok()
            {
                // numeric-shaped: a freshly-parsed plain float (sample_type == TFloat — the common
                // case, no extra work), an all-digit int, a zero-padded decimal code, or a plain
                // float arriving after the column already widened to String. That last case
                // short-circuits sample_type to TString, so we re-parse with fast_float2 to avoid
                // wrongly disqualifying e.g. a 3.5 following a 007.1. The TFloat fast-path keeps
                // ordinary float columns from being re-parsed here when the flag is on.
                self.zpn_has_value = true;
            } else {
                self.zpn_disqualified = true;
            }
        }

        // Process the frequently used Option-based statistics first
        // These are commonly enabled, so check them in order of likelihood

        // microbenchmarks show 'b"" != sample' is faster than '!sample.is_empty()'
        if b"" != sample {
            // safety: sum is always enabled and if check above ensures there is a sample to add
            unsafe {
                self.sum
                    .as_mut()
                    .unwrap_unchecked()
                    .add_with_parsed(t, sample, float_val, int_val);
            }
        }

        // safety: MinMax always enabled
        unsafe {
            self.minmax
                .as_mut()
                .unwrap_unchecked()
                .add_with_parsed(t, sample, float_val, int_val);
        };

        // Modes/cardinality less common but still frequent
        // These are mutually exclusive: weighted_modes is used when weights are active,
        // otherwise the unweighted modes (Unsorted) tracker is used.
        self.update_modes(sample, weight);

        // Always track string length online stats — the column type can widen
        // to TString later (e.g. --infer-dates with dates + a non-date value,
        // or Integer/Float/Date/DateTime → String), and stddev_length /
        // variance_length / cv_length must include earlier rows that were
        // processed under a more specific type.
        //
        // Null/empty samples contribute a zero-length entry, matching the
        // pre-fix behavior for nulls that arrived *after* the column widened
        // to TString. avg_length divides stotlen by the total record count
        // (including nulls), so the online-stats distribution is intentionally
        // computed over the same all-rows population for a consistent
        // mean/stddev relationship.
        //
        // online_len is Some iff which.dist is true (which.dist ==
        // !flag_typesonly); both typesonly paths early-returned above, so it
        // is always Some here. We still use `if let` for defense-in-depth
        // since this branch is no longer gated by t == TString, and assert
        // the invariant in debug builds.
        debug_assert!(
            self.online_len.is_some(),
            "online_len must be enabled after the typesonly early-returns"
        );
        if let Some(ol) = self.online_len.as_mut() {
            ol.add(&sample.len());
        }

        if t == TString {
            // ASCII check: once false, it stays false, so check the flag first
            if self.is_ascii {
                self.is_ascii = sample.is_ascii();
            }
            if sample_type == TNull {
                self.nullcount += 1;
            }
            return; // Early return for strings
        }

        // Handle null counting - most samples are NOT null
        if sample_type == TNull {
            self.nullcount += 1;
            if self.which.include_nulls {
                // safety: online is always enabled
                unsafe {
                    self.online.as_mut().unwrap_unchecked().add_null();
                }
            }
            return; // Early return for nulls
        }

        // Process other types - from most to least frequent
        match t {
            TInteger | TFloat => {
                self.add_numeric_value(float_val, weight);

                // precision calculation (TFloat only)
                // note that we are referring to number of decimal places,
                // not the number of significant digits
                if t == TFloat {
                    self.max_precision =
                        std::cmp::max(self.max_precision, float_decimal_places(float_val));
                }
            },
            TDateTime | TDate => {
                // calculate date statistics by adding date samples as unix timestamps
                // to the sub-second precision.
                #[allow(clippy::cast_precision_loss)]
                let timestamp = int_val as f64;
                self.add_numeric_value(timestamp, weight);
            },
            _ => {},
        }
    }

    /// Adds a numeric value to online stats, unsorted stats, and weighted variants.
    /// Shared by TInteger/TFloat and TDateTime/TDate paths to reduce code duplication
    /// and improve instruction cache utilization.
    #[allow(clippy::inline_always)]
    #[inline(always)]
    fn add_numeric_value(&mut self, value: f64, weight: f64) {
        // A "NaN" cell parses as a float, so it reaches here on a Float column. It is not a
        // number to summarize: qsv-stats' OnlineStats and the t-digest both skip it already,
        // so the buffers below must too, or the exact quantiles would be computed over a
        // value the mean leaves out (and one NaN would poison the weighted mean for good).
        if value.is_nan() {
            return;
        }
        if let Some(v) = self.unsorted_stats.as_mut() {
            v.add(value);
        }
        // approx-quantile engine: only one of unsorted_stats / tdigest is Some by
        // construction in Stats::new, so this is a no-op when exact mode is in use.
        if let Some(ref mut td) = self.tdigest.0 {
            td.update(value, weight);
        }
        // safety: online is always enabled
        unsafe {
            self.online.as_mut().unwrap_unchecked().add_f64(value);
        }
        // Skip weighted stats branches entirely when weights aren't active
        if self.which.use_weights {
            if let Some(v) = self.weighted_unsorted_stats.as_mut() {
                // Only store valid weights to avoid filtering later
                if weight > 0.0 {
                    v.push((value, weight));
                }
            }
            if let Some(ref mut wos) = self.weighted_online {
                wos.add_weighted(value, weight);
            }
        }
    }

    /// Converts the collected statistics into a CSV record for output.
    ///
    /// This function formats all the computed statistics for a single column into a
    /// `csv::StringRecord` that can be written to the output CSV file. The function
    /// handles different data types (numeric, string, date, boolean) and applies
    /// appropriate formatting based on the configuration flags.
    ///
    /// # Arguments
    ///
    /// * `round_places` - Number of decimal places to round numeric values to
    /// * `infer_boolean` - Whether to attempt boolean type inference for columns with cardinality 2
    /// * `visualize_ws` - Whether to visualize whitespace characters in string outputs
    ///
    /// # Returns
    ///
    /// A `csv::StringRecord` containing all the computed statistics for this column,
    /// formatted according to the specified parameters.
    ///
    /// # Statistics Included
    ///
    /// The function includes the following statistics (when enabled via `which` flags):
    ///
    /// * **Type information**: Data type, ASCII flag for strings
    /// * **Basic statistics**: Sum, min, max, range, sort order
    /// * **String statistics**: Length min/max/sum/avg/stddev/variance/coefficient of variation
    /// * **Numeric statistics**: Mean, standard error, geometric mean, harmonic mean, stddev,
    ///   variance, CV
    /// * **Distribution**: Null count, max precision, sparsity
    /// * **Robust statistics**: Median, MAD (Median Absolute Deviation)
    /// * **Quartiles**: Q1, Q2 (median), Q3, IQR, inner/outer fences, skewness
    /// * **Mode statistics**: Mode(s), mode count, mode occurrences, antimode(s), antimode count,
    ///   antimode occurrences
    /// * **Cardinality**: Unique value count, uniqueness ratio
    /// * **Percentiles**: Custom percentile values (when specified)
    ///
    /// # Type-Specific Behavior
    ///
    /// * **Numeric types**: All numeric statistics are computed and formatted with rounding
    /// * **String types**: Only string-relevant statistics (length, cardinality, mode) are computed
    /// * **Date/DateTime types**: Statistics are converted to RFC3339 format or days for
    ///   readability
    /// * **Boolean inference**: When enabled, columns with cardinality 2 are checked against
    ///   boolean patterns
    /// * **Null types**: Only basic type information is included
    ///
    /// # Performance Notes
    ///
    /// The function is optimized for performance with pre-allocated vectors and efficient
    /// string formatting. It reuses computed values (like median from quartiles) to avoid
    /// redundant calculations.
    #[allow(clippy::wrong_self_convention)]
    pub fn to_record(
        &mut self,
        round_places: u32,
        infer_boolean: bool,
        visualize_ws: bool,
    ) -> csv::StringRecord {
        // empty string constant to avoid repeated allocations
        const EMPTY_STR: &str = "";
        const EMPTY_STRING: String = String::new();

        // we're doing typesonly and not inferring boolean, just return the type
        if self.which.typesonly && !infer_boolean {
            return csv::StringRecord::from(vec![self.typ.to_string()]);
        }

        let typ = self.typ;
        // prealloc memory for performance
        // we have MAX_STAT_COLUMNS columns at most with --everything
        let mut record = csv::StringRecord::with_capacity(512, MAX_STAT_COLUMNS);
        // reuse a single itoa::Buffer for all integer-to-string conversions
        let mut itoa_buf = itoa::Buffer::new();

        // min/max/range/sort_order/sortiness (5 fields)
        // we do this first as we want to get the sort_order, so we can skip sorting if not
        // required. We also need to do this before --infer-boolean because we need to know
        // the min/max values to determine if the range is equal to the supported boolean
        // ranges as specified by --boolean-patterns.
        let minmax_range_sortorder_pieces: Vec<String>;
        let mut minval = String::new();
        let mut maxval = String::new();
        if let Some(mm) = self
            .minmax
            .as_ref()
            .and_then(|mm| mm.show(typ, round_places, visualize_ws))
        {
            // save min/max values for boolean inferencing
            minval.clone_from(&mm.0);
            maxval.clone_from(&mm.1);
            minmax_range_sortorder_pieces = vec![mm.0, mm.1, mm.2, mm.3, mm.4];
        } else {
            minmax_range_sortorder_pieces = vec![EMPTY_STRING; 5];
        }

        let record_count = *RECORD_COUNT.get().unwrap_or(&1);

        // get the stats separator
        let stats_separator = STATS_SEPARATOR.get_or_init(|| {
            if self.which.mode || self.which.percentiles {
                stats_separator_from_env()
            } else {
                default_stats_separator()
            }
        });

        // cardinality, uniqueness_ratio & modes/antimodes (3 fields each) - 8 total fields
        // we do this second because we can use the sort order with cardinality, to skip sorting
        // if its not required. This makes not only cardinality computation faster, it also makes
        // modes/antimodes computation faster.
        // We also need to know the cardinality to --infer-boolean should that be enabled
        let mut cardinality = 0;
        let mut mc_pieces: Vec<String> = Vec::new();

        // --mode-cardinality-cap: if this column's mode tracker was dropped during
        // ingestion (or merge), emit sentinels instead of the normal cardinality / mode /
        // antimode fields. cap == 0 (default) means modes_dropped is never set, so this
        // branch is dead code on the default path.
        if self.modes_dropped {
            let cap = self.which.mode_cardinality_cap;
            // Cardinality is unknown; emit ">=cap" so downstream parsers can detect that
            // the value is approximate (a leading ">=" trips integer parsers cleanly).
            if self.which.cardinality {
                mc_pieces.push(format!(">={cap}"));
                // uniqueness_ratio is also unknown.
                mc_pieces.push(EMPTY_STRING);
            }
            if self.which.mode {
                mc_pieces.extend_from_slice(&[
                    "*HIGH_CARDINALITY".to_string(),
                    EMPTY_STRING,
                    EMPTY_STRING,
                    "*HIGH_CARDINALITY".to_string(),
                    EMPTY_STRING,
                    EMPTY_STRING,
                ]);
            }
            // Sentinels emitted; the else-if chain below is skipped.
        } else if let Some(ref weighted_modes_map) = self.weighted_modes {
            // Weighted modes/antimodes computation
            mc_pieces.reserve(8);

            if self.which.cardinality {
                // Cardinality is the number of unique values
                cardinality = weighted_modes_map.len() as u64;
                mc_pieces.push(itoa_buf.format(cardinality).to_owned());
                // uniqueness_ratio = cardinality / record_count
                #[allow(clippy::cast_precision_loss)]
                mc_pieces.push(util::round_num(
                    (cardinality as f64) / (record_count as f64),
                    round_places,
                ));
            }

            if self.which.mode {
                if weighted_modes_map.is_empty() {
                    // Empty data
                    mc_pieces.extend_from_slice(&[
                        EMPTY_STRING,
                        "0".to_string(),
                        "0".to_string(),
                        EMPTY_STRING,
                        "0".to_string(),
                        "0".to_string(),
                    ]);
                } else {
                    let max_weight = weighted_modes_map.values().copied().fold(0.0, f64::max);
                    let min_weight = weighted_modes_map
                        .values()
                        .copied()
                        .fold(f64::INFINITY, f64::min);
                    // The unweighted *ALL short-circuit holds because every count ties at 1.
                    // Weighted, distinct values can still carry different weights, so the
                    // short-circuit also needs every weight to tie - else the heaviest value
                    // IS the mode. "All distinct" is judged over the rows that carry a positive
                    // weight: the others are not in the table, so the file's row count would
                    // never match once a single row is weighted zero.
                    let unique_count = weighted_modes_map.len() as u64;
                    if unique_count == self.weighted_mode_rows
                        && (max_weight - min_weight).abs() < 1e-10
                    {
                        // all values unique, all with the same weight
                        #[allow(clippy::cast_possible_truncation)]
                        let common_weight = min_weight.round() as u64;
                        mc_pieces.extend_from_slice(
                            // modes - short-circuit modes calculation as there is none
                            &[
                                EMPTY_STRING,
                                "0".to_string(),
                                "0".to_string(),
                                // antimodes - instead of returning everything, just say *ALL;
                                // each value's occurrences is the shared weight
                                "*ALL".to_string(),
                                "0".to_string(),
                                itoa_buf.format(common_weight).to_owned(),
                            ],
                        );
                    } else {
                        // Collect modes (values with max weight) in deterministic order
                        let mut modes_keys: Vec<&stats::ByteKey> = weighted_modes_map
                            .iter()
                            .filter(|&(_, &weight)| (weight - max_weight).abs() < 1e-10)
                            .map(|(value, _)| value)
                            .collect();
                        if modes_keys.len() > PAR_SORT_THRESHOLD {
                            modes_keys.par_sort_unstable();
                        } else {
                            modes_keys.sort_unstable();
                        }
                        // Collect antimodes (values with min weight) in deterministic order
                        // Sort first, then truncate to MAX_ANTIMODES for deterministic output
                        let mut antimodes_keys: Vec<&stats::ByteKey> = weighted_modes_map
                            .iter()
                            .filter(|&(_, &weight)| (weight - min_weight).abs() < 1e-10)
                            .map(|(value, _)| value)
                            .collect();
                        let antimodes_count = antimodes_keys.len();
                        if antimodes_keys.len() > PAR_SORT_THRESHOLD {
                            antimodes_keys.par_sort_unstable();
                        } else {
                            antimodes_keys.sort_unstable();
                        }
                        antimodes_keys.truncate(MAX_ANTIMODES);

                        let modes_count = modes_keys.len();

                        // Format modes - borrow the &ByteKey references instead of cloning them
                        let modes_list = format_modes(&modes_keys, stats_separator, visualize_ws);

                        // Format antimodes
                        let antimodes_len = ANTIMODES_LEN.get_or_init(|| {
                            std::env::var("QSV_ANTIMODES_LEN").map_or(
                                DEFAULT_ANTIMODES_LEN,
                                |val| {
                                    let parsed =
                                        atoi_simd::parse::<usize, false, false>(val.as_bytes())
                                            .unwrap_or(DEFAULT_ANTIMODES_LEN);
                                    // if 0, disable length limiting
                                    if parsed == 0 { usize::MAX } else { parsed }
                                },
                            )
                        });

                        // Format antimodes - work with &ByteKey references directly,
                        // avoiding heap allocation from .cloned().collect()
                        let antimodes_list = format_antimodes(
                            &antimodes_keys,
                            antimodes_count,
                            stats_separator,
                            *antimodes_len,
                            visualize_ws,
                        );

                        // For weighted modes, mode_occurrences is the max weight (rounded)
                        // For weighted antimodes, antimode_occurrences is the min weight (rounded)
                        #[allow(clippy::cast_possible_truncation)]
                        let mode_occurrences = max_weight.round() as u64;
                        #[allow(clippy::cast_possible_truncation)]
                        let antimode_occurrences = min_weight.round() as u64;

                        mc_pieces.extend_from_slice(&[
                            // mode/s
                            modes_list,
                            itoa_buf.format(modes_count).to_owned(),
                            itoa_buf.format(mode_occurrences).to_owned(),
                            // antimode/s
                            antimodes_list,
                            itoa_buf.format(antimodes_count).to_owned(),
                            itoa_buf.format(antimode_occurrences).to_owned(),
                        ]);
                    }
                }
            }
        } else {
            // Unweighted modes/antimodes computation (existing logic)
            match self.modes.as_ref() {
                None => {
                    if self.which.cardinality {
                        mc_pieces = vec![EMPTY_STRING; 2];
                    }
                    if self.which.mode {
                        mc_pieces = vec![EMPTY_STRING; 6];
                    }
                },
                Some(v) => {
                    mc_pieces.reserve(8);
                    // the tracker's count, whether or not the cardinality COLUMN was asked for:
                    // the all-unique check below needs it under a bare --mode too
                    let unique_count = v.cardinality();
                    if self.which.cardinality {
                        cardinality = unique_count;
                        mc_pieces.push(itoa_buf.format(cardinality).to_owned());
                        // uniqueness_ratio = cardinality / record_count
                        #[allow(clippy::cast_precision_loss)]
                        mc_pieces.push(util::round_num(
                            (cardinality as f64) / (record_count as f64),
                            round_places,
                        ));
                    }
                    if self.which.mode {
                        // mode/s & antimode/s
                        // (an empty column has no values to call all unique)
                        if unique_count == record_count && record_count > 0 {
                            // all values unique
                            mc_pieces.extend_from_slice(
                                // modes - short-circuit modes calculation as there is none
                                &[
                                    EMPTY_STRING,
                                    "0".to_string(),
                                    "0".to_string(),
                                    // antimodes - instead of returning everything, just say *ALL
                                    "*ALL".to_string(),
                                    "0".to_string(),
                                    "1".to_string(),
                                ],
                            );
                        } else {
                            let (
                                (modes_result, modes_count, mode_occurrences),
                                (antimodes_result, antimodes_count, antimode_occurrences),
                            ) = v.modes_antimodes();
                            // mode/s ============
                            let modes_list =
                                format_modes(&modes_result, stats_separator, visualize_ws);

                            // antimode/s ============
                            let antimodes_len = ANTIMODES_LEN.get_or_init(|| {
                                std::env::var("QSV_ANTIMODES_LEN").map_or(
                                    DEFAULT_ANTIMODES_LEN,
                                    |val| {
                                        let parsed =
                                            atoi_simd::parse::<usize, false, false>(val.as_bytes())
                                                .unwrap_or(DEFAULT_ANTIMODES_LEN);
                                        // if 0, disable length limiting
                                        if parsed == 0 { usize::MAX } else { parsed }
                                    },
                                )
                            });

                            let antimodes_list = format_antimodes(
                                &antimodes_result,
                                antimodes_count,
                                stats_separator,
                                *antimodes_len,
                                visualize_ws,
                            );

                            mc_pieces.extend_from_slice(&[
                                // mode/s
                                modes_list,
                                itoa_buf.format(modes_count).to_owned(),
                                itoa_buf.format(mode_occurrences).to_owned(),
                                // antimode/s
                                antimodes_list,
                                itoa_buf.format(antimodes_count).to_owned(),
                                itoa_buf.format(antimode_occurrences).to_owned(),
                            ]);
                        }
                    }
                },
            }
        }

        // --cardinality-method approx: override the cardinality and uniqueness_ratio
        // slots with the HyperLogLog estimate - but only when no exact count exists,
        // i.e. no tracker was kept or --mode-cardinality-cap dropped it. A surviving
        // tracker's count is exact and already in slot 0. The mode/antimode slots
        // (positions 2-7 when present) are untouched. Stats::new guarantees mc_pieces
        // has positions 0 and 1 reserved when which.cardinality is true (every
        // reachable branch above either pushes 2 cardinality fields or starts with
        // EMPTY_STRING placeholders).
        let exact_cardinality_available =
            !self.modes_dropped && (self.modes.is_some() || self.weighted_modes.is_some());
        if self.which.cardinality
            && !exact_cardinality_available
            && let Some(hll_sketch) = self.hll.0.as_ref()
            && mc_pieces.len() >= 2
        {
            // A column cannot hold more distinct values than rows, but the estimate
            // has ~1.5% error either way: unclamped, an all-unique column reported a
            // cardinality above its row count and a uniqueness_ratio above 1.
            #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
            let est = (hll_sketch.estimate().round() as u64).min(record_count);
            cardinality = est;
            itoa_buf.format(est).clone_into(&mut mc_pieces[0]);
            #[allow(clippy::cast_precision_loss)]
            let ratio = (est as f64) / (record_count as f64);
            mc_pieces[1] = util::round_num(ratio, round_places);
        }

        // type
        if cardinality == 2 && infer_boolean {
            // if cardinality is 2, it's a boolean if its in the true/false patterns
            let patterns = BOOLEAN_PATTERNS.get();
            if let Some(patterns) = patterns {
                // Under --weight, cardinality counts only positively-weighted values, but
                // min/max still see every row - so take the two candidates from the weighted
                // mode table, the same population the cardinality was counted over.
                let (bool_a, bool_b) = match self.weighted_modes.as_ref() {
                    Some(wm) if wm.len() == 2 => {
                        let mut keys = wm.keys();
                        // safety: len() == 2 was just checked
                        (
                            String::from_utf8_lossy(keys.next().unwrap().as_slice()),
                            String::from_utf8_lossy(keys.next().unwrap().as_slice()),
                        )
                    },
                    _ => (
                        std::borrow::Cow::Borrowed(minval.as_str()),
                        std::borrow::Cow::Borrowed(maxval.as_str()),
                    ),
                };
                let mut is_boolean = false;
                for pattern in patterns {
                    // one value must be the TRUE side and the other the FALSE side:
                    // with "t*:f*", "Fiona"/"Frank" both match f* and are not a boolean.
                    if let (Some(a_is_true), Some(b_is_true)) =
                        (pattern.matches(&bool_a), pattern.matches(&bool_b))
                        && a_is_true != b_is_true
                    {
                        record.push_field("Boolean");
                        is_boolean = true;
                        break;
                    }
                }
                if !is_boolean {
                    record.push_field(typ.as_str());
                }
            } else {
                record.push_field(typ.as_str());
            }
        } else {
            record.push_field(typ.as_str());
        }

        // we're doing --typesonly with --infer-boolean, we don't need to calculate anything else
        if self.which.typesonly && infer_boolean {
            return record;
        }

        // is_ascii
        if typ == FieldType::TString {
            record.push_field(&self.is_ascii.to_string());
        } else {
            record.push_field(EMPTY_STR);
        }

        // sum
        let stotlen =
            if let Some((stotlen_work, sum)) = self.sum.as_ref().and_then(|sum| sum.show(typ)) {
                if typ == FieldType::TFloat && !sum.is_empty() {
                    if let Ok(f64_val) = fast_float2::parse::<f64, &[u8]>(sum.as_bytes()) {
                        record.push_field(&util::round_num(f64_val, round_places));
                    } else {
                        record.push_field(&format!("ERROR: Cannot convert {sum} to a float."));
                    }
                } else {
                    record.push_field(&sum);
                }
                stotlen_work
            } else {
                record.push_field(EMPTY_STR);
                0
            };

        // min/max/range/sort_order
        // actually append it here - to preserve legacy ordering of columns
        for field in &minmax_range_sortorder_pieces {
            record.push_field(field);
        }

        // min/max/sum/avg/stddev/variance/cv length (7 fields)
        // we only show string length stats for String type
        if typ != FieldType::TString {
            for _ in 0..7 {
                record.push_field(EMPTY_STR);
            }
        } else if let Some(mm) = self.minmax.as_ref().and_then(TypedMinMax::len_range) {
            // we have a min/max length
            record.push_field(&mm.0);
            record.push_field(&mm.1);
            if stotlen < u64::MAX {
                record.push_field(itoa_buf.format(stotlen));
                #[allow(clippy::cast_precision_loss)]
                let avg_len = stotlen as f64 / record_count as f64;
                record.push_field(&util::round_num(avg_len, round_places));

                if let Some(vl) = self.online_len.as_ref() {
                    let vlen_stddev = vl.stddev();
                    record.push_field(&util::round_num(vlen_stddev, round_places));
                    record.push_field(&util::round_num(vl.variance(), round_places));
                    record.push_field(&util::round_num(vlen_stddev / avg_len, round_places));
                } else {
                    for _ in 0..3 {
                        record.push_field(EMPTY_STR);
                    }
                }
            } else {
                // we saturated the sum of string lengths, it means we had an overflow
                // so we return OVERFLOW_STRING for sum,avg,stddev,variance length
                for _ in 0..5 {
                    record.push_field(OVERFLOW_STRING);
                }
            }
        } else {
            for _ in 0..7 {
                record.push_field(EMPTY_STR);
            }
        }

        // mean, sem, geometric_mean, harmonic_mean, stddev, variance & cv (7 fields)
        if typ == TString || typ == TNull {
            for _ in 0..7 {
                record.push_field(EMPTY_STR);
            }
        } else if let Some(ref wos) = self.weighted_online {
            // Use weighted statistics
            let std_dev = wos.stddev();
            #[allow(clippy::cast_precision_loss)]
            let sem = std_dev / (wos.len() as f64).sqrt();
            let mean = wos.mean();
            let mean_string = util::round_num(mean, round_places);
            // if mean is 0, we can't calculate the CV, so we return NaN
            // we do this as checking for 0.0 floating point values is not reliable
            // so we do util::round_num() first as that is what is returned to the user
            // for 0.0 floating point values.
            let cv = if mean_string == "0" {
                f64::NAN
            } else {
                (std_dev / mean) * 100.0_f64
            };
            // Use weighted geometric and harmonic means
            let geometric_mean = wos.geometric_mean();
            let harmonic_mean = wos.harmonic_mean();
            if self.typ == TFloat || self.typ == TInteger {
                record.push_field(&mean_string);
                record.push_field(&util::round_num(sem, round_places));
                record.push_field(&util::round_num(geometric_mean, round_places));
                record.push_field(&util::round_num(harmonic_mean, round_places));
                record.push_field(&util::round_num(std_dev, round_places));
                record.push_field(&util::round_num(wos.variance(), round_places));
            } else {
                // by the time we get here, the type is a TDateTime or TDate
                record.push_field(&timestamp_ms_to_rfc3339(mean as i64, typ));
                // instead of returning sem, stdev & variance as timestamps, return it in
                // days as its more human readable and practical for real-world use cases
                // Round to at least 5 decimal places, so we have sub-second precision
                record.push_field(&util::round_num(
                    sem / MS_IN_DAY,
                    u32::max(round_places, DAY_DECIMAL_PLACES),
                ));
                record.push_field(&util::round_num(
                    geometric_mean / MS_IN_DAY,
                    u32::max(round_places, DAY_DECIMAL_PLACES),
                ));
                record.push_field(&util::round_num(
                    harmonic_mean / MS_IN_DAY,
                    u32::max(round_places, DAY_DECIMAL_PLACES),
                ));
                record.push_field(&util::round_num(
                    std_dev / MS_IN_DAY,
                    u32::max(round_places, DAY_DECIMAL_PLACES),
                ));
                record.push_field(&util::round_num(
                    wos.variance() / (MS_IN_DAY * MS_IN_DAY),
                    u32::max(round_places, DAY_DECIMAL_PLACES),
                ));
            }
            record.push_field(&util::round_num(cv, round_places));
        } else if let Some(ref v) = self.online {
            let std_dev = v.stddev();
            #[allow(clippy::cast_precision_loss)]
            let sem = std_dev / (v.len() as f64).sqrt();
            let mean = v.mean();
            let mean_string = util::round_num(mean, round_places);
            // if mean is 0, we can't calculate the CV, so we return NaN
            // we do this as checking for 0.0 floating point values is not reliable
            // so we do util::round_num() first as that is what is returned to the user
            // for 0.0 floating point values.
            let cv = if mean_string == "0" {
                f64::NAN
            } else {
                (std_dev / mean) * 100.0_f64
            };
            let geometric_mean = v.geometric_mean();
            let harmonic_mean = v.harmonic_mean();
            if self.typ == TFloat || self.typ == TInteger {
                record.push_field(&mean_string);
                record.push_field(&util::round_num(sem, round_places));
                record.push_field(&util::round_num(geometric_mean, round_places));
                record.push_field(&util::round_num(harmonic_mean, round_places));
                record.push_field(&util::round_num(std_dev, round_places));
                record.push_field(&util::round_num(v.variance(), round_places));
            } else {
                // by the time we get here, the type is a TDateTime or TDate
                record.push_field(&timestamp_ms_to_rfc3339(mean as i64, typ));
                // instead of returning sem, stdev & variance as timestamps, return it in
                // days as its more human readable and practical for real-world use cases
                // Round to at least 5 decimal places, so we have sub-second precision
                record.push_field(&util::round_num(
                    sem / MS_IN_DAY,
                    u32::max(round_places, DAY_DECIMAL_PLACES),
                ));
                record.push_field(&util::round_num(
                    geometric_mean / MS_IN_DAY,
                    u32::max(round_places, DAY_DECIMAL_PLACES),
                ));
                record.push_field(&util::round_num(
                    harmonic_mean / MS_IN_DAY,
                    u32::max(round_places, DAY_DECIMAL_PLACES),
                ));
                record.push_field(&util::round_num(
                    std_dev / MS_IN_DAY,
                    u32::max(round_places, DAY_DECIMAL_PLACES),
                ));
                record.push_field(&util::round_num(
                    v.variance() / (MS_IN_DAY * MS_IN_DAY),
                    u32::max(round_places, DAY_DECIMAL_PLACES),
                ));
            }
            record.push_field(&util::round_num(cv, round_places));
        } else {
            for _ in 0..7 {
                record.push_field(EMPTY_STR);
            }
        }

        // nullcount
        record.push_field(itoa_buf.format(self.nullcount));

        // n_negative, n_zero, n_positive
        if typ == TInteger || typ == TFloat {
            if let Some(ref v) = self.online {
                let (n_negative, n_zero, n_positive) = v.n_counts();
                record.push_field(itoa_buf.format(n_negative));
                record.push_field(itoa_buf.format(n_zero));
                record.push_field(itoa_buf.format(n_positive));
            } else {
                for _ in 0..3 {
                    record.push_field(EMPTY_STR);
                }
            }
        } else {
            for _ in 0..3 {
                record.push_field(EMPTY_STR);
            }
        }

        // max precision
        if typ == TFloat {
            record.push_field(itoa_buf.format(self.max_precision));
        } else {
            record.push_field(EMPTY_STR);
        }

        // sparsity
        #[allow(clippy::cast_precision_loss)]
        record.push_field(&util::round_num(
            self.nullcount as f64 / record_count as f64,
            round_places,
        ));

        // quartiles: lower_outer_fence, lower_inner_fence, q1, q2_median, q3, iqr,
        // upper_inner_fence, upper_outer_fence, skewness (9 fields)
        // as q2==median, cache and reuse it if the --median or --mad flags are set
        let mut existing_median = None;
        // Initialize quartile_pieces to ensure consistent field counts
        let mut quartile_pieces: Vec<String> = if self.which.quartiles {
            vec![EMPTY_STRING; 9]
        } else {
            Vec::new()
        };

        // Sort weighted data once if it exists
        // to avoid redundant sorting in multiple weighted functions
        // Take ownership to sort in-place (no clone needed - Stats object is dropped after
        // to_record)
        let sorted_weighted_data: Option<Vec<(f64, f64)>> =
            if let Some(mut weighted_data) = self.weighted_unsorted_stats.take() {
                if weighted_data.is_empty() {
                    None
                } else {
                    // Sort in-place - no clone needed since we took ownership
                    // Use parallel sort only for large datasets to avoid thread pool overhead
                    if weighted_data.len() > PAR_SORT_THRESHOLD {
                        weighted_data.par_sort_unstable_by(|a, b| {
                            a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal)
                        });
                    } else {
                        weighted_data.sort_unstable_by(|a, b| {
                            a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal)
                        });
                    }
                    Some(weighted_data)
                }
            } else {
                None
            };

        // Check if we should use weighted quartiles
        let quartiles_result = if let Some(weighted_data) = sorted_weighted_data.as_ref() {
            // Use weighted quartiles
            match typ {
                TInteger | TFloat | TDate | TDateTime => {
                    if self.which.quartiles {
                        weighted_quartiles(weighted_data)
                    } else {
                        None
                    }
                },
                _ => None,
            }
        } else if let Some(ref mut td) = self.tdigest.0 {
            // Approx quartiles via t-digest. q1=p25, q2=p50, q3=p75. Returns None if the
            // digest is empty (which it will be for non-numeric columns even when the
            // engine is allocated).
            match typ {
                TInteger | TFloat | TDate | TDateTime if self.which.quartiles => {
                    // One centroid scan for all three ranks. The ranks are constants in [0, 1],
                    // so `Err` (invalid rank) is unreachable; `Ok(None)` means an empty digest.
                    match td.quantiles(&[0.25, 0.50, 0.75]).ok().flatten().as_deref() {
                        Some(&[q1, q2, q3]) => Some((
                            snap_approx_date(q1, typ),
                            snap_approx_date(q2, typ),
                            snap_approx_date(q3, typ),
                        )),
                        _ => None,
                    }
                },
                _ => None,
            }
        } else {
            // Use unweighted exact quartiles
            self.unsorted_stats.as_mut().and_then(|v| match typ {
                TInteger | TFloat | TDate | TDateTime => {
                    if self.which.quartiles {
                        v.quartiles()
                    } else {
                        None
                    }
                },
                _ => None,
            })
        };

        match quartiles_result {
            None => {
                // quartile_pieces already initialized with empty strings if --quartiles is set
            },
            Some((q1, q2, q3)) => {
                existing_median = Some(q2);
                let iqr = q3 - q1;

                // use fused multiply add (mul_add)
                // fused mul_add is more accurate & is more performant if the
                // target architecture has a dedicated `fma` CPU instruction
                // https://doc.rust-lang.org/std/primitive.f64.html#method.mul_add

                // lower_outer_fence = "q1 - (3.0 * iqr)"
                let lof = 3.0f64.mul_add(-iqr, q1);
                // lower_inner_fence = "q1 - (1.5 * iqr)"
                let lif = 1.5f64.mul_add(-iqr, q1);

                // upper inner fence = "q3 + (1.5 * iqr)"
                let uif = 1.5_f64.mul_add(iqr, q3);
                // upper_outer_fence = "q3 + (3.0 * iqr)"
                let uof = 3.0_f64.mul_add(iqr, q3);

                // calculate skewness using Quantile-based measures
                // https://en.wikipedia.org/wiki/Skewness#Quantile-based_measures
                // https://blogs.sas.com/content/iml/2017/07/19/quantile-skewness.html
                // quantile skewness = ((q3 - q2) - (q2 - q1)) / iqr;
                // which is also (q3 - (2.0 * q2) + q1) / iqr
                // which in turn, is the basis of the fused multiply add version below
                let skewness = (2.0f64.mul_add(-q2, q3) + q1) / iqr;

                // Clear and replace quartile_pieces with actual values
                quartile_pieces.clear();
                quartile_pieces.reserve(9);
                if typ == TDateTime || typ == TDate {
                    // casting from f64 to i64 is OK, per
                    // https://doc.rust-lang.org/reference/expressions/operator-expr.html#numeric-cast
                    // as values larger/smaller than what i64 can handle will automatically
                    // saturate to i64 max/min values.
                    quartile_pieces.extend_from_slice(&[
                        timestamp_ms_to_rfc3339(lof as i64, typ),
                        timestamp_ms_to_rfc3339(lif as i64, typ),
                        timestamp_ms_to_rfc3339(q1 as i64, typ),
                        timestamp_ms_to_rfc3339(q2 as i64, typ), // q2 = median
                        timestamp_ms_to_rfc3339(q3 as i64, typ),
                        // return iqr in days - there are 86,400,000 ms in a day
                        util::round_num(
                            (q3 - q1) / MS_IN_DAY,
                            u32::max(round_places, DAY_DECIMAL_PLACES),
                        ),
                        timestamp_ms_to_rfc3339(uif as i64, typ),
                        timestamp_ms_to_rfc3339(uof as i64, typ),
                    ]);
                } else {
                    quartile_pieces.extend_from_slice(&[
                        util::round_num(lof, round_places),
                        util::round_num(lif, round_places),
                        util::round_num(q1, round_places),
                        util::round_num(q2, round_places), // q2 = median
                        util::round_num(q3, round_places),
                        util::round_num(iqr, round_places),
                        util::round_num(uif, round_places),
                        util::round_num(uof, round_places),
                    ]);
                }
                quartile_pieces.push(util::round_num(skewness, round_places));
            },
        }

        // median
        // Only add median field if --median is set but --quartiles is NOT set
        // (when --quartiles is set, median is included as q2_median in quartile fields)
        // Note: self.which.median is only true when !flag_quartiles, so we don't need to check
        // !self.which.quartiles
        if self.which.median {
            let median_value = if let Some(weighted_data) = sorted_weighted_data.as_ref() {
                // Use weighted median
                match typ {
                    TNull | TString => None,
                    _ => weighted_median(weighted_data),
                }
            } else if let Some(ref mut td) = self.tdigest.0 {
                // Approx median via t-digest.
                if let TNull | TString = typ {
                    None
                } else {
                    td.quantile(0.50)
                        .ok()
                        .flatten()
                        .map(|v| snap_approx_date(v, typ))
                }
            } else {
                // Use unweighted exact median
                self.unsorted_stats.as_mut().and_then(|v| {
                    if let TNull | TString = typ {
                        None
                    } else {
                        v.median()
                    }
                })
            };

            // Set existing_median for MAD calculation
            if median_value.is_some() {
                existing_median = median_value;
            }

            if let Some(v) = median_value {
                if typ == TDateTime || typ == TDate {
                    // median rfc3339 timestamp
                    record.push_field(&timestamp_ms_to_rfc3339(v as i64, typ));
                } else {
                    // median as a floating point number
                    record.push_field(&util::round_num(v, round_places));
                }
            } else {
                record.push_field(EMPTY_STR);
            }
        }

        // median absolute deviation (MAD)
        if self.which.mad {
            let mad_value = if let Some(weighted_data) = sorted_weighted_data.as_ref() {
                // Use weighted MAD
                match typ {
                    TNull | TString => None,
                    _ => {
                        // Get the weighted median for MAD calculation
                        existing_median
                            .or_else(|| weighted_median(weighted_data))
                            .and_then(|weighted_median_val| {
                                weighted_mad(weighted_data, weighted_median_val)
                            })
                    },
                }
            } else {
                // Use unweighted MAD
                self.unsorted_stats.as_mut().and_then(|v| {
                    if let TNull | TString = typ {
                        None
                    } else {
                        v.mad(existing_median)
                    }
                })
            };

            if let Some(v) = mad_value {
                if typ == TDateTime || typ == TDate {
                    // like stddev, return MAD in days when the type is a date or datetime
                    record.push_field(&util::round_num(
                        v / MS_IN_DAY,
                        u32::max(round_places, DAY_DECIMAL_PLACES),
                    ));
                } else {
                    record.push_field(&util::round_num(v, round_places));
                }
            } else {
                record.push_field(EMPTY_STR);
            }
        }

        // quartiles
        // append it here to preserve legacy ordering of columns
        for field in &quartile_pieces {
            record.push_field(field);
        }

        // mode/modes/antimodes & cardinality
        // append it here to preserve legacy ordering of columns
        for field in &mc_pieces {
            record.push_field(field);
        }

        // Add percentiles after quartiles
        // Only add percentiles field if which.percentiles is true (matching header generation)
        if self.which.percentiles {
            match typ {
                TInteger | TFloat | TDate | TDateTime => {
                    // Parse the percentile list into the u8 percentiles to compute and the
                    // labels to emit. The label is DERIVED from the truncated percentile, not
                    // from the token as typed, so the two can never disagree.
                    let (percentile_labels, percentile_list): (Vec<String>, Vec<u8>) = self
                        .which
                        .percentile_list
                        .split(',')
                        .filter_map(|p: &str| {
                            fast_float2::parse(p.trim()).ok().map(|p_val: f64| {
                                // Label the percentile ACTUALLY computed, not the token as
                                // typed. The value is selected by this truncating cast, so
                                // keeping the original string made the label disagree with it:
                                // `--percentile-list 99.9` on 1000 rows emitted the p99 value
                                // (990) under a "99.9" label, and `010` under an "010" label.
                                // run() has already rejected anything outside 1..=100, so this
                                // cast cannot saturate.
                                let pct = p_val as u8;
                                (pct.to_string(), pct)
                            })
                        })
                        .unzip();

                    let percentile_values =
                        if let Some(weighted_data) = sorted_weighted_data.as_ref() {
                            // Use weighted percentiles
                            weighted_percentiles(weighted_data, &percentile_list)
                        } else if let Some(ref mut td) = self.tdigest.0 {
                            // Approx percentiles via t-digest, one centroid scan for all ranks.
                            // Semantics match the exact path: `Unsorted::custom_percentiles`
                            // returns None only when there's no data, never partial output, and
                            // `quantiles` returns `Ok(None)` only for an empty digest. `Err` is
                            // unreachable: --percentile-list is validated to 1..=100, so every
                            // rank is in [0.01, 1.0].
                            let ranks: Vec<f64> = percentile_list
                                .iter()
                                .map(|p| f64::from(*p) / 100.0)
                                .collect();
                            td.quantiles(&ranks).ok().flatten().map(|vals| {
                                vals.into_iter().map(|v| snap_approx_date(v, typ)).collect()
                            })
                        } else {
                            // Use unweighted exact percentiles
                            self.unsorted_stats
                                .as_mut()
                                .and_then(|v| v.custom_percentiles(&percentile_list))
                        };

                    if let Some(percentile_vals) = percentile_values {
                        let formatted_values = if typ == TDateTime || typ == TDate {
                            percentile_labels
                                .iter()
                                .zip(percentile_vals.iter())
                                .map(|(label, p)| {
                                    // Explicitly cast f64 to i64 for timestamp conversion
                                    #[allow(clippy::cast_possible_truncation)]
                                    let ts = p.round() as i64;
                                    let formatted_value = timestamp_ms_to_rfc3339(ts, typ);
                                    format!("{label}: {formatted_value}")
                                })
                                .collect::<Vec<_>>()
                        } else {
                            percentile_labels
                                .iter()
                                .zip(percentile_vals.iter())
                                .map(|(label, p)| {
                                    let formatted_value = util::round_num(*p, round_places);
                                    format!("{label}: {formatted_value}")
                                })
                                .collect::<Vec<_>>()
                        };
                        record.push_field(&formatted_values.join(stats_separator));
                    } else {
                        record.push_field(EMPTY_STR);
                    }
                },
                _ => record.push_field(EMPTY_STR),
            }
        }

        // zero_padded_numeric (last optional column, matching stats_headers ordering).
        // "true" when leading/padding zeros would be lost if the column were cast to a number;
        // empty otherwise. Qualifies when every non-null value is numeric-shaped (all-digit
        // integer, zero-padded decimal code, or plain float) AND the inferred type is String —
        // which from_sample() yields only when at least one value carries a leading zero (zip
        // codes, padded IDs, and zero-padded decimal codes like 007.1 / 05.10). Plain numeric
        // columns stay Integer/Float and are not flagged.
        if self.which.zero_padded_numeric {
            let is_zpn = self.zpn_has_value && !self.zpn_disqualified && typ == TString;
            record.push_field(if is_zpn { "true" } else { EMPTY_STR });
        }

        record
    }
}

impl Commute for Stats {
    #[inline]
    fn merge(&mut self, other: Stats) {
        self.typ.merge(other.typ);
        self.is_ascii &= other.is_ascii;
        // modes_dropped is sticky: if either chunk gave up on mode-tracking, the merged
        // result also gives up (we can't recover what was dropped). The actual clearing
        // of `modes` / `weighted_modes` happens AFTER the standard `Option::merge` calls
        // below so we don't have to special-case the merge plumbing — the post-merge
        // block at the bottom of this function nukes both fields when modes_dropped fires.
        self.modes_dropped |= other.modes_dropped;
        // zero_padded_numeric accumulators: disqualification is sticky across chunks, and a
        // qualifying value seen in any chunk counts.
        self.zpn_disqualified |= other.zpn_disqualified;
        self.zpn_has_value |= other.zpn_has_value;
        self.max_precision = self.max_precision.max(other.max_precision);
        self.which.merge(other.which);
        self.nullcount += other.nullcount;
        self.weighted_mode_rows += other.weighted_mode_rows;
        self.sum.merge(other.sum);
        self.modes.merge(other.modes);
        self.unsorted_stats.merge(other.unsorted_stats);
        // Merge t-digest engines: TDigestMut::merge(&other) is associative and does not
        // modify the input. Note: it is NOT chunk-count-invariant nor merge-order-invariant
        // — outputs may differ by ~1% across runs with different --jobs values, and
        // theoretically across runs with the same --jobs >= 2 if chunk completion order
        // differs. Tests pin --jobs 1, which routes through `sequential_stats` (no merge
        // at all — see the dispatch in run() around line 1456) and is therefore exactly
        // reproducible. Determinism for --jobs >= 2 is intentionally not guaranteed; the
        // --quantile-method help text documents the caveat for users.
        //
        // Skipped on big-endian targets: `TDigestSlot` is always `Default` (the inner
        // `Option<TDigestStub>` is always `None`) since Apache DataSketches is
        // unavailable, so there's no inner state to merge.
        #[cfg(not(target_endian = "big"))]
        match (&mut self.tdigest.0, other.tdigest.0) {
            // weighted runs use UDDSketch, whose merge IS order-invariant (see QuantileSketch)
            (Some(s), Some(o)) => s.merge(&o),
            (slot @ None, Some(o)) => *slot = Some(o),
            _ => {},
        }
        // Merge HLL sketches via a transient HllUnion. The merged estimate is NOT merge-order-
        // nor chunk-count-invariant: from roughly 400 to a few thousand distinct values, it
        // can vary by a few percent with how the rows were split and the order the sketches
        // are folded in. `merge_chunks_in_order` folds them in file order, so runs with the same
        // chunk boundaries are reproducible. Those follow --jobs, but on large files can also
        // shift with available memory (`calculate_dynamic_chunk_size`). The lg_k here MUST match
        // the HLL_LG_K used in `Stats::new`; reading from the same constant prevents a silent
        // precision downgrade if one site is bumped.
        //
        // Skipped on big-endian targets: `HllSlot` is always `Default` (the inner
        // `Option<HllSketchStub>` is always `None`) since Apache DataSketches is
        // unavailable, so there's no inner state to merge.
        #[cfg(not(target_endian = "big"))]
        match (&mut self.hll.0, other.hll.0) {
            (Some(s), Some(o)) => {
                let mut union = datasketches::hll::HllUnion::new(HLL_LG_K)
                    .expect("HLL_LG_K is within the supported lg_max_k range of [4, 21]");
                union.update(s);
                union.update(&o);
                *s = union.to_sketch(datasketches::hll::HllType::Hll8);
            },
            (slot @ None, Some(o)) => *slot = Some(o),
            _ => {},
        }
        self.online.merge(other.online);
        self.online_len.merge(other.online_len);
        self.minmax.merge(other.minmax);

        // Merge weighted statistics
        if let Some(ref mut wos) = self.weighted_online {
            if let Some(ref other_wos) = other.weighted_online {
                wos.merge(other_wos);
            }
        } else if other.weighted_online.is_some() {
            self.weighted_online = other.weighted_online;
        }

        if let Some(ref mut wus) = self.weighted_unsorted_stats {
            if let Some(mut other_wus) = other.weighted_unsorted_stats {
                wus.append(&mut other_wus);
            }
        } else if other.weighted_unsorted_stats.is_some() {
            self.weighted_unsorted_stats = other.weighted_unsorted_stats;
        }

        // Merge weighted modes
        if let Some(ref mut wm) = self.weighted_modes {
            if let Some(other_wm) = other.weighted_modes {
                for (value, weight) in other_wm {
                    *wm.entry(value).or_insert(0.0) += weight;
                }
            }
        } else if other.weighted_modes.is_some() {
            self.weighted_modes = other.weighted_modes;
        }

        // --mode-cardinality-cap: if either chunk dropped its tracker, the post-merge
        // result must also be empty (we can't reconstruct the lost samples). Also re-check
        // the cap on the merged result, since two chunks below the cap can together
        // cross it.
        if self.modes_dropped {
            self.modes = None;
            self.weighted_modes = None;
        } else {
            let cap = self.which.mode_cardinality_cap;
            if cap > 0 {
                let over = self.modes.as_ref().is_some_and(|m| m.len() as u64 > cap)
                    || self
                        .weighted_modes
                        .as_ref()
                        .is_some_and(|m| m.len() as u64 > cap);
                if over {
                    self.modes = None;
                    self.weighted_modes = None;
                    self.modes_dropped = true;
                }
            }
        }
    }
}

#[allow(clippy::enum_variant_names)]
#[allow(clippy::unsafe_derive_deserialize)]
#[derive(Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
enum FieldType {
    // The default - TNull, is the most specific type.
    // Type inference proceeds by assuming the most specific type and then
    // relaxing the type as counter-examples are found.
    #[default]
    TNull,
    TString,
    TFloat,
    TInteger,
    TDate,
    TDateTime,
}

/// Returns true when `sample` is a decimal float whose integer part is zero-padded, i.e. a
/// leading `0` immediately followed by another digit (`007.1`, `05.10`, `02.03`, `0601.10`).
/// This mirrors the leading-zero rule the integer path uses to keep zip codes as text: such a
/// value already parses as a number, so it is kept as a String to preserve the padding (ICD-9,
/// Dewey Decimal & Harmonized System classification codes). A single `0` before the dot is
/// intentionally NOT padding, so ordinary fractions like `0.5`/`0.25` are excluded. Requires
/// exactly one `.` with digits on both sides and nothing else, so exponents (`0e5`) and multi-dot
/// codes (`0601.10.00`, which aren't floats anyway) are rejected. An optional leading sign is
/// tolerated, though codes are typically unsigned. Pure trailing-zero codes (`7.10`) are out of
/// scope by design — they're indistinguishable from rounded measurements without the original
/// string.
///
/// A decimal point is NOT required: `+007` is as padded as `007.1`. It reaches this function
/// because `atoi_simd` rejects a leading `+` (`SKIP_PLUS` is false) so the integer path - and its
/// leading-zero check - never sees it. When a dot IS present it must still have digits after it,
/// so `007.` stays rejected.
#[inline]
fn is_zero_padded_number(sample: &[u8]) -> bool {
    let b = match sample.first() {
        Some(b'+' | b'-') => &sample[1..],
        _ => sample,
    };
    // An all-zero integer (`00`, `-000`) is the number 0, not padding: the integer path in
    // from_sample() types it Integer, and this check must agree, or the type would depend on
    // whether the column had already widened to Float when the value arrived.
    if b.iter().all(|&c| c == b'0') {
        return false;
    }
    // integer part must be '0' followed by another digit
    match b {
        [b'0', d, ..] if d.is_ascii_digit() => {},
        _ => return false,
    }
    let mut seen_dot = false;
    let mut frac_len = 0_usize;
    for &c in b {
        match c {
            b'.' if !seen_dot => seen_dot = true,
            b'.' => return false, // a second dot: not a float
            _ if c.is_ascii_digit() => {
                if seen_dot {
                    frac_len += 1;
                }
            },
            _ => return false, // any other byte disqualifies
        }
    }
    // A dot is not required. `+007` reaches this function because atoi_simd rejects a leading
    // '+' (SKIP_PLUS is false) while fast_float2 accepts it, so the integer path above - and its
    // padding check - never sees it. Requiring a fraction here let `+007` fall through as the
    // float 7.0, silently numeric-izing a padded code. When a dot IS present it must still have
    // fraction digits, so `007.` stays disqualified.
    !seen_dot || frac_len > 0
}

impl FieldType {
    /// infer data type from a given sample & current type inference
    /// `infer_dates` signals if date inference should be attempted
    /// returns the inferred type and if `infer_dates` is true,
    /// the date in ms since the epoch if the type is a date or datetime
    /// otherwise, 0
    /// it also returns the float value if the sample is a number
    #[allow(clippy::inline_always)]
    #[inline(always)]
    pub fn from_sample(
        infer_dates: bool,
        prefer_dmy: bool,
        sample: &[u8],
        current_type: FieldType,
    ) -> (FieldType, i64, f64) {
        // faster than sample.len() == 0 or sample.is_empty() per microbenchmarks
        if b"" == sample {
            return (FieldType::TNull, 0, 0.0);
        }

        // no need to do type checking if current_type is already a String
        if current_type == FieldType::TString {
            return (FieldType::TString, 0, 0.0);
        }

        // an int can be a float, but once we've seen a float, we can't go back to an int
        if current_type != FieldType::TFloat
            && let Ok(samp_int) = atoi_simd::parse::<i64, false, false>(sample)
        {
            // Check for integer, with leading zero check for strings like zip codes.
            //
            // The sign is stripped first, mirroring `is_zero_padded_number`'s prefix handling: a
            // sign is not part of the padding, so `-007` is as zero-padded as `007`. Testing
            // byte 0 directly saw `b'-'`, concluded "not padded", and typed `-007` as the
            // integer -7 - dropping the padding from min/max and from --zero-padded-numeric.
            let unsigned = match sample.first() {
                Some(b'+' | b'-') => &sample[1..],
                _ => sample,
            };
            if samp_int == 0 || unsigned.first().is_none_or(|&b| b != b'0') {
                // note that we still return samp_int as f64 even if it's an integer
                // as the qsv-stats crate expects a float value for integer fields
                #[allow(clippy::cast_precision_loss)]
                return (FieldType::TInteger, samp_int, samp_int as f64);
            }
            // If starts with '0' and a valid integer != 0, it's a string with a leading zero
            return (FieldType::TString, 0, 0.0);
        }

        // Check for float
        // we use fast_float2 as it doesn't need to validate the sample as UTF-8 first
        if let Ok(float_sample) = fast_float2::parse::<f64, &[u8]>(sample) {
            // Zero-padded floats (007.1, 05.10 — ICD-9 / Dewey / HS codes) are kept as String
            // to preserve their leading zeros, mirroring the zero-padded-integer rule above (a
            // 0-then-digit integer part is padding; a plain 0.5 / 7.1 is a real number). The
            // first-byte check inside is_zero_padded_number() makes the common (non-padded) case
            // a couple of byte comparisons.
            if is_zero_padded_number(sample) {
                return (FieldType::TString, 0, 0.0);
            }
            return (FieldType::TFloat, 0, float_sample);
        }

        // Only attempt UTF-8 validation and date parsing if infer_dates is true
        if !infer_dates {
            return (FieldType::TString, 0, 0.0);
        }

        // Check if valid UTF-8 first, return early if not.
        // On real data the Ok arm dominates; mark the Err arm cold so LLVM keeps the
        // hot date-parse path contiguous in the instruction cache.
        if let Ok(s) = simdutf8::basic::from_utf8(sample) {
            // Try date parsing
            if let Ok(parsed_date) = parse_with_preference(s, prefer_dmy) {
                let ts_val = parsed_date.timestamp_millis();
                return if ts_val % MS_IN_DAY_INT == 0 {
                    // if the date is a whole number of days, return as a date
                    (FieldType::TDate, ts_val, 0.0)
                } else {
                    // otherwise, return as a datetime
                    (FieldType::TDateTime, ts_val, 0.0)
                };
            }
        } else {
            cold_path();
            // If not valid UTF-8, it's a binary string, return as TString
            return (FieldType::TString, 0, 0.0);
        }

        // Default to TString if none of the above conditions are met
        (FieldType::TString, 0, 0.0)
    }
}

impl Commute for FieldType {
    #[inline]
    #[allow(clippy::match_same_arms)]
    // we allow match_same_arms because we want are optimizing for
    // performance and not readability, as match arms are evaluated in order
    // so we want to put the most common cases first
    fn merge(&mut self, other: FieldType) {
        *self = match (*self, other) {
            (TString, TString) => TString,
            (TFloat, TFloat) => TFloat,
            (TInteger, TInteger) => TInteger,
            // Null does not impact the type.
            (TNull, any) | (any, TNull) => any,
            // Integers can degrade to floats.
            (TFloat, TInteger) | (TInteger, TFloat) => TFloat,
            // date data types
            (TDate, TDate) => TDate,
            (TDateTime | TDate, TDateTime) | (TDateTime, TDate) => TDateTime,
            // anything else is a String
            (_, _) => TString,
        };
    }
}

const NULL_FTYPE: &str = "NULL";
const STRING_FTYPE: &str = "String";
const FLOAT_FTYPE: &str = "Float";
const INTEGER_FTYPE: &str = "Integer";
const DATE_FTYPE: &str = "Date";
const DATETIME_FTYPE: &str = "DateTime";

impl fmt::Display for FieldType {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            TNull => write!(f, "{NULL_FTYPE}"),
            TString => write!(f, "{STRING_FTYPE}"),
            TFloat => write!(f, "{FLOAT_FTYPE}"),
            TInteger => write!(f, "{INTEGER_FTYPE}"),
            TDate => write!(f, "{DATE_FTYPE}"),
            TDateTime => write!(f, "{DATETIME_FTYPE}"),
        }
    }
}

impl fmt::Debug for FieldType {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            TNull => write!(f, "{NULL_FTYPE}"),
            TString => write!(f, "{STRING_FTYPE}"),
            TFloat => write!(f, "{FLOAT_FTYPE}"),
            TInteger => write!(f, "{INTEGER_FTYPE}"),
            TDate => write!(f, "{DATE_FTYPE}"),
            TDateTime => write!(f, "{DATETIME_FTYPE}"),
        }
    }
}

impl FieldType {
    pub const fn as_str(&self) -> &str {
        match self {
            TNull => NULL_FTYPE,
            TString => STRING_FTYPE,
            TFloat => FLOAT_FTYPE,
            TInteger => INTEGER_FTYPE,
            TDate => DATE_FTYPE,
            TDateTime => DATETIME_FTYPE,
        }
    }
}

/// `TypedSum` keeps a rolling sum of the data seen.
/// It sums integers until it sees a float, at which point it sums floats.
/// It also counts the total length of strings.
#[allow(clippy::unsafe_derive_deserialize)]
#[derive(Clone, Default, Serialize, Deserialize, PartialEq)]
struct TypedSum {
    float:      Option<f64>,
    // i128 so that an intermediate total past i64 range can come back in range exactly: a
    // saturating i64 sum was order-dependent and printed plausible wrong totals
    integer:    i128,
    stotlen:    u64, // sum of the total length of strings
    // false while only NaN cells were seen: skipping them leaves nothing summed, and that must
    // print as no sum (like the mean), not as a total of 0
    #[serde(default)]
    has_number: bool,
}

impl TypedSum {
    #[allow(clippy::inline_always)]
    #[inline(always)]
    fn add_with_parsed(&mut self, typ: FieldType, sample: &[u8], float_val: f64, int_val: i64) {
        // Always track byte-length sum — the column type can widen to TString
        // mid-stream (e.g. --infer-dates with dates + a non-date value, or
        // Integer/Float/Date/DateTime → String), and sum_length / avg_length
        // must include earlier rows that were processed under a more specific
        // type. show() still gates emission on the final typ == TString, so
        // pure-typed columns incur the tracking cost but no output change.
        //
        // Caller invariant: Stats::add only calls this inside `if b"" !=
        // sample`, and FieldType::from_sample returns TNull only for empty
        // samples, so we never get here with `typ == TNull` AND a non-empty
        // sample — no need to special-case TNull below.
        self.stotlen = self.stotlen.saturating_add(sample.len() as u64);

        #[allow(clippy::cast_precision_loss)]
        match typ {
            TInteger => {
                self.has_number = true;
                if let Some(ref mut f) = self.float {
                    *f += float_val;
                } else {
                    self.integer += i128::from(int_val);
                }
            },
            TFloat => {
                // a "NaN" cell is skipped, as the mean skips it - it would turn the whole sum
                // into NaN. It still switches the sum to floats, carrying the integer total.
                let addend = if float_val.is_nan() {
                    0.0
                } else {
                    self.has_number = true;
                    float_val
                };
                if let Some(ref mut f) = self.float {
                    *f += addend;
                } else {
                    self.float = Some((self.integer as f64) + addend);
                }
            },
            // TString length captured above; TNull / TDate / TDateTime have no
            // sum, so no per-arm work needed.
            _ => {},
        }
    }

    fn show(&self, typ: FieldType) -> Option<(u64, String)> {
        match typ {
            TNull | TDate | TDateTime => None,
            TInteger => {
                // the total is reported only while it fits the column's i64 type
                match i64::try_from(self.integer) {
                    Ok(sum) => Some((self.stotlen, itoa::Buffer::new().format(sum).to_owned())),
                    Err(_) if self.integer > 0 => Some((self.stotlen, OVERFLOW_STRING.to_string())),
                    Err(_) => Some((self.stotlen, UNDERFLOW_STRING.to_string())),
                }
            },
            TFloat if !self.has_number => Some((self.stotlen, String::new())),
            TFloat => Some((
                self.stotlen,
                zmij::Buffer::new()
                    .format(self.float.unwrap_or(0.0))
                    .to_owned(),
            )),
            TString => Some((self.stotlen, String::new())),
        }
    }
}

impl Commute for TypedSum {
    #[inline]
    fn merge(&mut self, other: TypedSum) {
        #[allow(clippy::cast_precision_loss)]
        match (self.float, other.float) {
            (Some(f1), Some(f2)) => self.float = Some(f1 + f2),
            (Some(f1), None) => self.float = Some(f1 + (other.integer as f64)),
            (None, Some(f2)) => self.float = Some((self.integer as f64) + f2),
            (None, None) => self.integer += other.integer,
        }
        self.stotlen = self.stotlen.saturating_add(other.stotlen);
        self.has_number |= other.has_number;
    }
}

/// `TypedMinMax` keeps track of `minimum/maximum/range/sort_order` values for each possible type
/// where `min/max/range/sort_order` makes sense.
#[allow(clippy::unsafe_derive_deserialize)]
#[derive(Clone, Default, Serialize, Deserialize, PartialEq)]
struct TypedMinMax {
    floats:   MinMax<f64>,
    integers: MinMax<i64>,
    dates:    MinMax<i64>,
    strings:  MinMax<Vec<u8>>,
    str_len:  MinMax<usize>,
}

impl TypedMinMax {
    /// Add a sample with pre-parsed values to avoid redundant parsing
    #[inline]
    fn add_with_parsed(&mut self, typ: FieldType, sample: &[u8], float_val: f64, int_val: i64) {
        let sample_len = sample.len();
        if sample_len == 0 {
            self.str_len.add(0);
            return;
        }

        // Always track string length and lexical min/max — the column type can
        // widen to TString mid-stream (e.g. --infer-dates with dates + a
        // non-date value, or Integer/Float/Date/DateTime → String), and
        // min_length / max_length / lex min / lex max / sort_order / sortiness
        // must include earlier rows that were processed under a more specific
        // type. show() still gates emission on the final typ == TString, so
        // pure-typed columns are unaffected in output.
        self.str_len.add(sample_len);
        self.strings.add_bytes(sample);

        match typ {
            TInteger => {
                self.integers.add(int_val);
                self.floats.add(float_val);
            },
            TFloat => {
                // a "NaN" cell is skipped, as the mean skips it: MinMax seeds min AND max from
                // the first sample, and every later `<`/`>` against NaN is false, so a leading
                // NaN would pin both at NaN (and make chunk merges order-dependent).
                if !float_val.is_nan() {
                    self.floats.add(float_val);
                }
            },
            // TString length & lex captured above.
            TString | TNull => {},
            // it must be a TDate or TDateTime
            // we use "_" here instead of "TDate | TDateTime" for the match to avoid
            // the overhead of matching on the OR value, however minor
            _ => {
                // No `int_val != 0` guard: timestamp 0 is 1970-01-01T00:00:00Z, a real date and
                // a common placeholder in real data. Skipping it dropped the epoch from date
                // min/max/range and from the sort_order/sortiness sample, so a column holding
                // ["1970-01-01", "2020-06-15"] reported min=2020-06-15 with range 0.
                //
                // 0 cannot mean "no value" HERE, which is what made the guard look necessary:
                //   - an empty sample returns above, before this match
                //   - `from_sample` only reports TDate/TDateTime when a date actually parsed, and
                //     only ever pairs them with that date's timestamp
                //   - any non-date sample merges the column type OUT of this arm - both (TDate,
                //     TInteger) and (TDate, TString) fall through to TString - and TNull leaves the
                //     type alone but is unreachable here per the first point
                // so reaching this arm means a date parsed, and 0 means exactly the epoch.
                self.dates.add(int_val);
            },
        }
    }

    fn len_range(&self) -> Option<(String, String)> {
        if let (Some(min), Some(max)) = (self.str_len.min(), self.str_len.max()) {
            Some((
                itoa::Buffer::new().format(*min).to_owned(),
                itoa::Buffer::new().format(*max).to_owned(),
            ))
        } else {
            None
        }
    }

    #[inline]
    fn show(
        &self,
        typ: FieldType,
        round_places: u32,
        visualize_ws: bool,
    ) -> Option<(String, String, String, String, String)> {
        match typ {
            TNull => None,
            TString => {
                if let (Some(min), Some(max), sort_order, sortiness) = (
                    self.strings.min(),
                    self.strings.max(),
                    self.strings.sort_order(),
                    self.strings.sortiness(),
                ) {
                    let min_str = util::bytes_to_cow_str(min).into_owned();
                    let max_str = util::bytes_to_cow_str(max).into_owned();

                    let max_length = STATS_STRING_MAX_LENGTH.get_or_init(|| {
                        std::env::var("QSV_STATS_STRING_MAX_LENGTH")
                            .ok()
                            .and_then(|s| {
                                atoi_simd::parse::<usize, false, false>(s.as_bytes()).ok()
                            })
                    });

                    let (min_str, max_str) = if let Some(max_len) = *max_length {
                        // Truncate on a char boundary at or below max_len. Slicing at a raw
                        // byte index panics when the min/max value is multibyte UTF-8.
                        let truncate_at_boundary = |mut s: String| -> String {
                            if s.len() > max_len {
                                let boundary = s.floor_char_boundary(max_len);
                                s.truncate(boundary);
                                s.push_str("...");
                            }
                            s
                        };
                        (truncate_at_boundary(min_str), truncate_at_boundary(max_str))
                    } else {
                        (min_str, max_str)
                    };

                    let (min_display, max_display) = if visualize_ws {
                        (
                            util::visualize_whitespace(&min_str),
                            util::visualize_whitespace(&max_str),
                        )
                    } else {
                        (min_str, max_str)
                    };
                    Some((
                        min_display,
                        max_display,
                        String::new(),
                        sort_order.to_string(),
                        util::round_num(sortiness, round_places),
                    ))
                } else {
                    None
                }
            },
            TInteger => {
                if let (Some(min), Some(max), sort_order, sortiness) = (
                    self.integers.min(),
                    self.integers.max(),
                    self.integers.sort_order(),
                    self.integers.sortiness(),
                ) {
                    Some((
                        itoa::Buffer::new().format(*min).to_owned(),
                        itoa::Buffer::new().format(*max).to_owned(),
                        // subtract in i128: a column spanning more than i64::MAX
                        // (e.g. i64::MIN..=i64::MAX) overflows a raw i64 subtraction,
                        // which panics under overflow-checks and wraps to -1 in release
                        itoa::Buffer::new()
                            .format(i128::from(*max) - i128::from(*min))
                            .to_owned(),
                        sort_order.to_string(),
                        util::round_num(sortiness, round_places),
                    ))
                } else {
                    None
                }
            },
            TFloat => {
                if let (Some(min), Some(max), sort_order, sortiness) = (
                    self.floats.min(),
                    self.floats.max(),
                    self.floats.sort_order(),
                    self.floats.sortiness(),
                ) {
                    Some((
                        zmij::Buffer::new().format(*min).to_owned(),
                        zmij::Buffer::new().format(*max).to_owned(),
                        util::round_num(*max - *min, round_places),
                        sort_order.to_string(),
                        util::round_num(sortiness, round_places),
                    ))
                } else {
                    None
                }
            },
            TDateTime | TDate => {
                if let (Some(min), Some(max), sort_order, sortiness) = (
                    self.dates.min(),
                    self.dates.max(),
                    self.dates.sort_order(),
                    self.dates.sortiness(),
                ) {
                    Some((
                        timestamp_ms_to_rfc3339(*min, typ),
                        timestamp_ms_to_rfc3339(*max, typ),
                        // return in days, not timestamp in milliseconds
                        #[allow(clippy::cast_precision_loss)]
                        util::round_num(
                            (*max - *min) as f64 / MS_IN_DAY,
                            u32::max(round_places, DAY_DECIMAL_PLACES),
                        ),
                        sort_order.to_string(),
                        util::round_num(sortiness, round_places),
                    ))
                } else {
                    None
                }
            },
        }
    }
}

impl Commute for TypedMinMax {
    #[inline]
    fn merge(&mut self, other: TypedMinMax) {
        self.floats.merge(other.floats);
        self.integers.merge(other.integers);
        self.dates.merge(other.dates);
        self.strings.merge(other.strings);
        self.str_len.merge(other.str_len);
    }
}

#[cfg(test)]
mod tests {
    use stats::Commute;

    use super::{
        MAX_ANTIMODES, WhichStats, format_antimodes, format_modes, merge_chunks_in_order,
        mode_memory_warning, null_aware_str,
    };
    use crate::util;

    /// Minimal `Commute` stand-in: merging sums, so the merged total tells us exactly which
    /// chunks were folded in. Using a toy type rather than `Stats` keeps the test about the
    /// merge loop's completeness accounting, which is what F3 is about.
    #[derive(Debug, PartialEq)]
    struct Count(u64);

    impl Commute for Count {
        fn merge(&mut self, other: Self) {
            self.0 += other.0;
        }
    }

    /// Send `chunks` as (index, one-column vec) pairs, then close the channel.
    fn chunks_channel(chunks: &[(usize, u64)]) -> crossbeam_channel::Receiver<(usize, Vec<Count>)> {
        let (send, recv) = crossbeam_channel::bounded(chunks.len().max(1));
        for &(i, v) in chunks {
            send.send((i, vec![Count(v)])).unwrap();
        }
        drop(send);
        recv
    }

    #[test]
    fn mode_memory_warning_only_when_exact_tracking_does_not_fit() {
        const GIB: u64 = 1 << 30;
        let modes = WhichStats {
            mode: true,
            ..WhichStats::default()
        };
        // 10 GiB estimate vs 8 GiB available: over the 80% budget -> warn, with both sizes
        let warning = mode_memory_warning(10 * GIB, 8 * GIB, &modes).expect("should warn");
        assert!(
            warning.contains("~10.0 GiB") && warning.contains("~8.0 GiB"),
            "{warning}"
        );
        assert!(warning.contains("--mode-cardinality-cap"), "{warning}");
        // fits within 80% of available -> silent; just over 80% -> warns
        assert_eq!(mode_memory_warning(6 * GIB, 8 * GIB, &modes), None);
        assert!(mode_memory_warning(7 * GIB, 8 * GIB, &modes).is_some());
        // unknown available memory -> silent
        assert_eq!(mode_memory_warning(10 * GIB, 0, &modes), None);

        // a cap already bounds the tracker -> silent
        let capped = WhichStats {
            mode: true,
            mode_cardinality_cap: 10_000,
            ..WhichStats::default()
        };
        assert_eq!(mode_memory_warning(10 * GIB, 8 * GIB, &capped), None);

        // exact cardinality alone builds the tracker -> warns; approx cardinality alone
        // uses HyperLogLog and builds none -> silent
        let exact_card = WhichStats {
            cardinality: true,
            ..WhichStats::default()
        };
        assert!(mode_memory_warning(10 * GIB, 8 * GIB, &exact_card).is_some());
        let approx_card = WhichStats {
            cardinality: true,
            approx_cardinality: true,
            ..WhichStats::default()
        };
        assert_eq!(mode_memory_warning(10 * GIB, 8 * GIB, &approx_card), None);

        // no mode/cardinality at all -> silent
        assert_eq!(
            mode_memory_warning(10 * GIB, 8 * GIB, &WhichStats::default()),
            None
        );
    }

    #[test]
    fn merge_chunks_in_order_merges_every_chunk() {
        // all 4 chunks present, delivered OUT of order - the merge must still be in chunk order
        // and must fold in all of them
        let recv = chunks_channel(&[(2, 4), (0, 1), (3, 8), (1, 2)]);
        let merged = merge_chunks_in_order(&recv, 4).unwrap();
        assert_eq!(merged, vec![Count(15)], "1+2+4+8: every chunk merged");
    }

    #[test]
    fn merge_chunks_in_order_rejects_a_missing_middle_chunk() {
        // chunk 2 never arrives - the worker panicked. Chunk 3 is stranded in `pending`, and
        // the old code returned the 0..=1 PREFIX with exit 0, which run() then cached.
        let recv = chunks_channel(&[(0, 1), (1, 2), (3, 8)]);
        let err = merge_chunks_in_order(&recv, 4)
            .expect_err("a missing chunk must not yield a partial result");
        let msg = err.to_string();
        assert!(
            msg.contains("only 2 of 4 chunks"),
            "the error should say how much of the file was actually merged, got: {msg}"
        );
        assert!(
            msg.contains("1 arrived but could not be merged"),
            "the error should account for stranded chunks, got: {msg}"
        );
    }

    #[test]
    fn merge_chunks_in_order_rejects_a_missing_first_chunk() {
        // the worst case: chunk 0 died, so `merged` stays None and the old
        // `merged.unwrap_or_default()` returned an EMPTY Vec<Stats> - statistics for zero rows,
        // written and cached with exit code 0.
        let recv = chunks_channel(&[(1, 2), (2, 4)]);
        let err = merge_chunks_in_order(&recv, 3)
            .expect_err("a missing first chunk must not yield an empty result");
        assert!(err.to_string().contains("only 0 of 3 chunks"), "got: {err}");
    }

    #[test]
    fn merge_chunks_in_order_rejects_a_missing_last_chunk() {
        // the subtlest case: every chunk that arrives merges cleanly and `pending` is EMPTY at
        // the end, so nothing looks wrong locally - only the count reveals the truncation.
        let recv = chunks_channel(&[(0, 1), (1, 2)]);
        let err = merge_chunks_in_order(&recv, 3).expect_err("a truncated tail must be caught");
        assert!(err.to_string().contains("only 2 of 3 chunks"), "got: {err}");
    }

    #[test]
    fn merge_chunks_in_order_accepts_a_single_chunk() {
        let recv = chunks_channel(&[(0, 42)]);
        assert_eq!(
            merge_chunks_in_order(&recv, 1).unwrap(),
            vec![Count(42)],
            "the common small-file case must not trip the completeness check"
        );
    }

    /// What the OOM fallback auto-enables for a given command line. The fallback itself
    /// only fires on a real memory-check failure, which the `#[ignore]`d `stats_oom_*` tests
    /// need a multi-GB file and a small-RAM machine to reach; this exercises its decision.
    #[cfg(not(target_endian = "big"))]
    fn oom_fallback_enables(argv: &[&str]) -> (Vec<&'static str>, bool, String) {
        let mut full = vec!["qsv", "stats"];
        full.extend_from_slice(argv);
        full.push("data.csv");
        let mut args: super::Args = crate::util::get_args(super::USAGE, &full).unwrap();
        let unbounded = super::modes_keep_unbounded_exact_table(&args);
        let mut stats_args = super::StatsArgs::default();
        let enabled = super::try_enable_approx_sketches(&mut args, &mut stats_args, false, false);
        (enabled, unbounded, args.flag_cardinality_method)
    }

    #[test]
    #[cfg(not(target_endian = "big"))]
    fn oom_fallback_records_the_estimators_it_enables_in_the_cache_sidecar() {
        // the sidecar snapshot is taken from `args` BEFORE the fallback runs; a stale snapshot
        // labels t-digest/HLL results `exact`, so later exact requests are served the approx cache
        let argv = [
            "qsv",
            "stats",
            "--cardinality",
            "--quartiles",
            "--mad",
            "data.csv",
        ];
        let mut args: super::Args = crate::util::get_args(super::USAGE, &argv).unwrap();
        let mut stats_args = super::StatsArgs {
            flag_quantile_method: args.flag_quantile_method.clone(),
            flag_cardinality_method: args.flag_cardinality_method.clone(),
            flag_mad: args.flag_mad,
            ..Default::default()
        };
        let enabled = super::try_enable_approx_sketches(&mut args, &mut stats_args, false, false);
        assert_eq!(
            enabled,
            [
                "--quantile-method approx (MAD disabled)",
                "--cardinality-method approx"
            ]
        );
        assert_eq!(stats_args.flag_quantile_method, "approx");
        assert_eq!(stats_args.flag_cardinality_method, "approx");
        assert!(
            !stats_args.flag_mad,
            "MAD was disabled, so the sidecar must not claim it"
        );
    }

    #[test]
    #[cfg(not(target_endian = "big"))]
    fn oom_fallback_skips_approx_cardinality_when_modes_keep_the_exact_table() {
        for argv in [&["--everything"][..], &["--mode", "--cardinality"][..]] {
            let (enabled, unbounded, method) = oom_fallback_enables(argv);
            assert!(unbounded, "{argv:?}: modes keep an unbounded exact table");
            assert!(
                !enabled.contains(&"--cardinality-method approx"),
                "{argv:?}: approx cardinality saves nothing here, got {enabled:?}"
            );
            assert_eq!(method, "exact", "{argv:?}");
        }
    }

    #[test]
    #[cfg(not(target_endian = "big"))]
    fn oom_fallback_enables_approx_cardinality_when_it_bounds_memory() {
        for argv in [
            &["--everything", "--mode-cardinality-cap", "1000"][..],
            &["--cardinality", "--quartiles"][..],
        ] {
            let (enabled, unbounded, method) = oom_fallback_enables(argv);
            assert!(!unbounded, "{argv:?}");
            assert!(
                enabled.contains(&"--cardinality-method approx"),
                "{argv:?}: got {enabled:?}"
            );
            assert_eq!(method, "approx", "{argv:?}");
        }
    }

    /// `format_antimodes` as it was before it stopped copying early: join every value, then
    /// truncate. The early stop must give the same output for every `max_len`.
    fn format_antimodes_full_join(
        antimodes: &[&[u8]],
        antimodes_count: usize,
        separator: &str,
        max_len: usize,
        visualize_ws: bool,
    ) -> String {
        let mut list = String::new();
        if antimodes_count > MAX_ANTIMODES {
            list.push_str("*PREVIEW: ");
        }
        let values: Vec<_> = antimodes.iter().map(|v| null_aware_str(v)).collect();
        list.push_str(&values.join(separator));
        if list.len() > max_len {
            util::utf8_truncate(&mut list, max_len + 1);
            list.push_str("...");
        }
        if visualize_ws {
            util::visualize_whitespace(&list)
        } else {
            list
        }
    }

    #[test]
    fn format_antimodes_early_stop_matches_full_join() {
        let value_sets: [&[&[u8]]; 4] = [
            // NULL (empty) first, so the joined string starts with "NULL"
            &[b"", b"x", b"yz"],
            // 2-, 3- and 4-byte chars, so the copy's cut lands inside each of them
            &["日本".as_bytes(), "é".as_bytes(), b"a b", "𝄞𝄞".as_bytes()],
            // invalid UTF-8 grows under lossy conversion; a tab grows under visualization
            &[b"\xff\xfeab", "ü".as_bytes(), b"\t"],
            &[b"   ", b"q"],
        ];
        // every max_len up to past the longest joined string, so the cut hits every byte
        // offset, including exactly max_len + 1 bytes (which utf8_truncate leaves whole)
        let max_lens = (1..=64).chain([usize::MAX]);
        for values in value_sets {
            for max_len in max_lens.clone() {
                for count in [values.len(), MAX_ANTIMODES + 1] {
                    for separator in ["|", "‖"] {
                        for visualize_ws in [false, true] {
                            assert_eq!(
                                format_antimodes(values, count, separator, max_len, visualize_ws),
                                format_antimodes_full_join(
                                    values,
                                    count,
                                    separator,
                                    max_len,
                                    visualize_ws
                                ),
                                "values={values:?} max_len={max_len} count={count} \
                                 separator={separator:?} visualize_ws={visualize_ws}"
                            );
                        }
                    }
                }
            }
        }
    }

    /// Mode lists as they were built before `format_modes`: render each value to its own
    /// String, then join.
    fn format_modes_per_value(modes: &[&[u8]], separator: &str, visualize_ws: bool) -> String {
        let values: Vec<String> = modes
            .iter()
            .map(|v| {
                if visualize_ws {
                    util::visualize_whitespace(&null_aware_str(v))
                } else {
                    null_aware_str(v).into_owned()
                }
            })
            .collect();
        values.join(separator)
    }

    #[test]
    fn format_modes_matches_per_value_join() {
        let mode_sets: [&[&[u8]]; 6] = [
            &[],
            &[b"only"],
            // NULL (empty) values at the start, the middle and the end
            &[b"", b"x", b"", b"y", b""],
            // all-spaces, mixed-space, tab and newline values
            &[b"   ", b"a b", b"a\tb", b"line\n"],
            // invalid UTF-8 is lossy-converted, which lengthens it past its byte length
            &[b"\xff\xfeab", b"\xc3", b"ok"],
            &[
                "日本".as_bytes(),
                "é".as_bytes(),
                "𝄞".as_bytes(),
                "\u{00A0}".as_bytes(),
            ],
        ];
        for modes in mode_sets {
            for separator in ["|", "‖", ", "] {
                for visualize_ws in [false, true] {
                    assert_eq!(
                        format_modes(modes, separator, visualize_ws),
                        format_modes_per_value(modes, separator, visualize_ws),
                        "modes={modes:?} separator={separator:?} visualize_ws={visualize_ws}"
                    );
                }
            }
        }

        // spot checks against literal output, so this doesn't only test self-consistency
        let modes: &[&[u8]] = &[b"", b"   ", b"a\tb", b"\xff"];
        assert_eq!(format_modes(modes, "|", false), "NULL|   |a\tb|\u{FFFD}");
        assert_eq!(
            format_modes(modes, "|", true),
            "NULL|《_》《_》《_》|a《→》b|\u{FFFD}"
        );
    }
}
