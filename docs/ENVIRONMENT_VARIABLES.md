# Environment Variables

| Variable | Description |
| --- | --- |
| `QSV_DOTENV_PATH` | The full pathname of the dotenv file to load, OVERRIDING existing environment variables. This takes precedence over any other dotenv files in the filesystem. Set to "<NONE>" to disable dotenv processing. |
| `QSV_DEFAULT_DELIMITER` | single ascii character to use as delimiter when reading stdin or a file without a recognized extension. Files ending in `.csv`, `.tsv`/`.tab` or `.ssv` (or their `.sz` snappy variants) are always read with comma, tab or semicolon respectively, and the `--delimiter` option overrides this variable. Defaults to "," (comma) when not set. Note that this will also set the delimiter for qsv's output to stdout.<br>However, using the `--output` option, regardless of this environment variable, will automatically change the delimiter used in the generated file based on the file extension - i.e. comma for `.csv`; tab for `.tsv` & `.tab` ; and semicolon for `.ssv` files.<br>Exception: `joinp`, `sqlp`, `scoresql` and `readstat` always use tab for a `.tsv`/`.tab` path and semicolon for an `.ssv` path, whether reading it or writing it with `--output`, even when `--delimiter` is given. |
| `QSV_STDIN_SPOOL` | Set by qsv itself, not by users: when qsv copies piped stdin to a temp `stdin.csv` and then runs qsv subprocesses on it (e.g. `describegpt`, `moarstats`, `profile`), it passes the temp file's path in this variable so the subprocesses also read it with stdin's delimiter (`QSV_DEFAULT_DELIMITER`) rather than the comma its `.csv` name implies. |
| `QSV_STATS_CACHE_REQUIRED` | `moarstats` and `pragmastat` set this internally on the `stats` subprocess because they read `<FILESTEM>.stats.csv` from disk. With it, `stats` rejects `--help`, `--weight` and cache-discarding thresholds, and fails if it cannot write the required cache (e.g. in a read-only directory). |
| `QSV_SNIFF_DELIMITER` | if set, the delimiter is automatically detected. Overrides `QSV_DEFAULT_DELIMITER` and the file extension; the `--delimiter` option still takes precedence. Note that this does not work with stdin. Only inputs are sniffed: an existing output file being replaced doesn't set the delimiter qsv writes with. |
| `QSV_SNIFF_PREAMBLE` | if set, qsv sniffs the preamble rows above the header (a title or a "generated on" line, say) and skips them, so the header is the first row read. It also sniffs the delimiter, as `QSV_SNIFF_DELIMITER` does. Only files are sniffed, not stdin. The Polars-based commands (`sqlp`, `joinp`, `pivotp`, `to parquet`, …) and the DuckDB queries of `scoresql` and `describegpt` skip the rows too, but Polars SQL's `read_csv()` table function reads the file as stored. A file with a preamble is never read through its index, and `qsv index` still indexes the file as stored. Stats caches and Polars schemas are kept apart for the two modes: a schema of the rows past an N-line preamble is `<file>.skip<N>.pschema.json`. |
| `QSV_NO_HEADERS` | if set, the first row will **NOT** be interpreted as headers. Supersedes `QSV_TOGGLE_HEADERS`. |
| `QSV_TOGGLE_HEADERS` | if set to a true value (`1`, `true`, `yes`, `on`, ...), toggles header setting - i.e. inverts qsv header behavior, with no headers being the default, & setting `--no-headers` will actually mean headers will not be ignored. |
| `QSV_ANTIMODES_LEN` | set to the maximum number of characters when listing "antimodes" in `stats`. Otherwise, the default is 100. Set to 0 to disable length limiting. |
| `QSV_AUTOINDEX_SIZE` | if set, specifies the minimum file size (in bytes) of a CSV file before an index is automatically created. Note that stale indices are automatically updated regardless of this setting. |
| `QSV_STATSCACHE_MODE` | Specifies how the stats cache is used by "smart" commands. Valid values are:<br />  * auto - use the stats cache if it's valid (the stats-jsonl file exists and is current) - default.<br />  * force - if the cache does not exist, create it by running stats.<br />  * none - do not use the stats cache, even if it exists. `schema`, `tojsonl`, `profile` and `viz smart` can't work without stats, so they compute them without the cache. |
| `QSV_STATS_STRING_MAX_LENGTH` | Specifies the maximum string length for the "min"/"max" stats column. Some CSVs can have very long string columns that can cause other parsers to fail (e.g. Python's CSV reader can only accommodate 128kb strings by default) and when converting spatial formats like GeoJSON or Shapefile to CSV, the geometry column can easily be larger than this. When set, truncates the "min"/"max" columns of type String at the specified length and then appends an ellipsis (...). |
| `QSV_STATS_CHUNK_MEMORY_MB` | Controls memory-aware chunk sizing for parallel statistics processing. When set to a positive number, limits the maximum memory per chunk (in MB). When set to `0`, dynamically estimates chunk size by sampling records and available system memory. When unset, automatically enables dynamic sizing for non-streaming statistics (median, quartiles, modes, cardinality) and uses CPU-based chunking (dividing work by number of CPU cores) for streaming statistics only. Dynamic sizing means chunk sizes are determined based on available memory and sampled record sizes, allowing efficient processing of large files without exceeding system resources, while CPU-based chunking divides work evenly among CPU cores for streaming statistics. When set to -1, forces CPU-based chunking. This allows processing arbitrarily large files by creating smaller chunks that fit in available memory. |
| `QSV_FREQ_CHUNK_MEMORY_MB` | Controls memory-aware chunk sizing for frequency distribution processing. Set to 0 for dynamic sizing, or a positive number for a fixed memory limit per chunk, or -1 for CPU-based chunking (chunk size = num records / number of CPUs). This allows processing arbitrarily large files by creating smaller chunks that fit in available memory. |
| `QSV_FREQ_HIGH_CARD_THRESHOLD` | Absolute cardinality threshold for HIGH_CARDINALITY classification in the frequency cache (`--frequency-jsonl`). Columns with cardinality exceeding this value (or `QSV_FREQ_HIGH_CARD_PCT` of rowcount, whichever is smaller) get a single HIGH_CARDINALITY sentinel entry instead of full frequency data. Only used as a fallback when the `--high-card-threshold` CLI value still equals its default (100). **Precedence caveat:** because docopt does not distinguish a flag left at its default from one explicitly passed at the default value, running with `--high-card-threshold 100` is indistinguishable from omitting the flag, so this env var will still override. To force the value 100 and ignore the env var, unset `QSV_FREQ_HIGH_CARD_THRESHOLD` (or set it to `100`). |
| `QSV_FREQ_HIGH_CARD_PCT` | Percentage of rowcount threshold for HIGH_CARDINALITY classification in the frequency cache (`--frequency-jsonl`). Columns with cardinality exceeding this percentage of the total row count (or `QSV_FREQ_HIGH_CARD_THRESHOLD`, whichever is smaller) get a single HIGH_CARDINALITY sentinel entry. Only used as a fallback when the `--high-card-pct` CLI value still equals its default (90). **Precedence caveat:** because docopt does not distinguish a flag left at its default from one explicitly passed at the default value, running with `--high-card-pct 90` is indistinguishable from omitting the flag, so this env var will still override. To force the value 90 and ignore the env var, unset `QSV_FREQ_HIGH_CARD_PCT` (or set it to `90`). |
| `QSV_CACHE_DIR` | The directory qsv uses for its persistent caches. (default: `~/.qsv-cache`). It takes precedence over the `--cache-dir` option of `describegpt`, `geocode`, `get`, `luau`, `template` and `validate`. It holds:<br>* lookup tables downloaded by `luau` (the qsv_register_lookup() helper), `template` and `validate`<br>* `geocode`'s Geonames index and its online OpenCage, Geoclient and Census result caches<br>* `get`'s download cache<br>* `describegpt`'s downloaded tag vocabularies (its LLM completion cache is set separately by `--disk-cache-dir`, default `~/.qsv-cache/describegpt`)<br>* `viz`'s Census boundary and population caches |
| `QSV_CKAN_API` | The CKAN Action API endpoint to use with the `luau` qsv_register_lookup() helper function when using the "ckan://" scheme. |
| `QSV_CKAN_TOKEN`| The CKAN token to use with the `luau` qsv_register_lookup() helper function when using the "ckan://" scheme. Only required to access private resources. |
| `QSV_LUAU_EAGER_BINDING` | if set to true (default: false), `luau` copies every column of every row into `col` and the column globals before running the MAIN script, as it did in qsv 29.0.0 and earlier. By default a value only reaches Lua when a script reads it, which is much faster; set this if a script behaves differently under that lazy binding. |
| `QSV_GET_PART_SIZE` | the byte size of each part when the `get` command downloads a remote object — over HTTP(s) or from cloud storage (`s3://`, `gs://`, `az://`). Objects larger than this are fetched as parallel byte-ranges and streamed into the cache; objects this size or smaller are fetched in a single request (no overhead). (default (bytes): 8388608 (8 MiB)). Requires the `get` feature. |
| `QSV_GET_CONCURRENCY` | the maximum number of concurrent range GETs for a single `get` download, whether over HTTP(s) or from cloud storage (clamped to 1-64). Peak extra memory is roughly `QSV_GET_CONCURRENCY` × `QSV_GET_PART_SIZE`, independent of the total object size. (default: 4). Requires the `get` feature. |
| `QSV_COMMENT_CHAR` | set to an ascii character. If set, any lines(including the header) that start with this character are ignored. This is the only way to set a comment character for commands that do not have their own `--comment` option (e.g. `validate`, `fixlengths`). |
| `QSV_MAX_JOBS` | number of jobs to use for multithreaded commands (currently `apply`, `applydp`, `blake3`, `datefmt`, `dedup`, `diff`, `excel`, `extsort`, `frequency`, `geocode`, `joinp`, `jsonl`, `moarstats`, `pragmastat`, `replace`, `schema`, `search`, `searchset`, `snappy`, `sort`, `split`, `sqlp`, `stats`, `template`, `to`, `tojsonl`, `validate` & `writestat`; also `pivotp` and `sample` when they generate a missing stats cache). If not set, max_jobs is set to the detected number of logical processors.  See [Multithreading](PERFORMANCE.md#multithreading) for more info. |
| `QSV_NO_UPDATE` | if set, prohibit self-update version check for the latest qsv release published on GitHub. |
| `QSV_LLM_BASE_URL` | The LLM API URL to use with the `describegpt` command. |
| `QSV_LLM_APIKEY` | The API key of the supported LLM service to use with the `describegpt` command. |
| `QSV_LLM_MODEL` | The LLM Model to use with the `describegpt` command (e.g. openai/gpt-oss-20b, openai/gpt-oss-120b, google/gemma-4-31b, google/gemma-4-e4b). |
| `QSV_DUCKDB_PATH` | The fully qualified path to the DuckDB binary. In `describegpt`, when set, DuckDB is used instead of the default Polars SQL engine and all loaded DuckDB extensions are sent as additional context to the LLM. In `scoresql`, the `--duckdb` flag is required to use DuckDB; the env var only supplies the binary path (if unset, `scoresql` looks for `duckdb` in PATH). |
| `QSV_TEST_EXTSORT_BUFFER_BYTES` | For testing only. Overrides `extsort`'s `--memory-limit` with an exact per-chunk budget in bytes, so tests can force a multi-chunk external sort (`--memory-limit` cannot go below 1% of total memory). |
| `QSV_TEST_READSTAT_SPSS_COUNT_MAX_BYTES` | For testing only. Overrides the size cutoff (about 128 MB of uncompressed data) above which `readstat`'s sentinel check names the SPSS variables that declare missing values instead of counting the sentinels, so tests can force either mode with small files. |
| `QSV_TEST_DESCRIBEGPT` | If set, enables `describegpt` command tests. Requires LM Studio with openai/gpt-oss-20b model loaded. |
| `QSV_OUTPUT_BOM` | if set, the output will have a Byte Order Mark (BOM) at the beginning. This is used to generate Excel-friendly CSVs on Windows. |
| `QSV_FORCE_COLOR` | if set, forces colorized output even when redirecting or running in CI. Used by the `color` command to override automatic color detection. |
| `QSV_THEME` | sets the color theme for the `color` command. Valid values are DARK or LIGHT (case-insensitive). If not set, the theme is automatically detected based on the terminal background color. |
| `QSV_TERMWIDTH` | overrides the detected terminal width for the `color` command. Must be a value between 1 and 1000. If not set, the terminal width is automatically detected or defaults to 80 when output is redirected. |
| `QSV_POLARS_FLOAT_PRECISION` | The precision to use when converting Polars-enabled formats (Avro, Arrow, Parquet, JSON and JSONL) to CSV. gz, zlib & zst compressed CSV files are decompressed as-is, so it doesn't apply to them. If set, this will also override the --float-precision option of the `sqlp` command. |
| `QSV_SQL_DISABLE_FILE_WRITES` | if set, Polars SQL can't write files itself: `COPY (<query>) TO '<file>'` fails with "writing files is disabled by QSV_SQL_DISABLE_FILE_WRITES" in `sqlp`, `joinp --sql-filter`, `profile` and `scoresql`. Reading files (`read_csv()` etc.) and `--output` are unaffected. The qsv MCP server sets it in plugin mode. |
| `QSV_POLARS_DECIMAL_SCALE`  | The scale to use when using the Polars Decimal type. If not set, this defaults to 5. |
| `QSV_PREFER_DMY` | if set, date parsing will use DMY format. Otherwise, use MDY format (used with `datefmt`, `frequency`, `joinp`, `moarstats`, `pivotp`, `sample`, `schema`, `sniff`, `stats`, `timebucketp`, `tojsonl` & `viz` commands). For `viz smart --dictionary`, this is the *fallback*: a column whose dictionary entry declares its own date format (e.g. `content_type: "date:%m/%d/%Y"`) is parsed per that declaration, and this variable applies only where the dictionary is silent. |
| `QSV_REGEX_UNICODE` | if set, makes `search`, `searchset` & `replace` commands unicode-aware. For increased performance, these commands are not unicode-aware by default & will ignore unicode values when matching & will abort when unicode characters are used in the regex. Note that the `apply operations regex_replace` operation is always unicode-aware. |
| `QSV_RDR_BUFFER_CAPACITY` | reader buffer size (default - 128k (bytes): 131072) |
| `QSV_SKIP_FORMAT_CHECK` | if set, skips mime-type checking of input files. Set this when optimizing for performance and when encountering false positives as a format check involves scanning the input file to infer the mime-type/format. |
| `QSV_STATS_SEPARATOR` | the separator to use to delimit multiple MODE/ANTIMODE and PERCENTILE values. |
| `QSV_WTR_BUFFER_CAPACITY` | writer buffer size (default - 512k (bytes): 524288) |
| `QSV_FREEMEMORY_HEADROOM_PCT` | the percentage of free available memory required when running qsv in "non-streaming" mode (i.e. the entire file needs to be loaded into memory). If the incoming file is greater than the available memory after the headroom is subtracted, qsv will not proceed. Set to 0 to skip memory check. See [Memory Management](PERFORMANCE.md#memory-management) for more info. (default: (percent) 20 )  Any non-zero value is clamped to the range 10-90, so `5` silently becomes 10 and `95` becomes 90. Set to 0 to skip the check entirely. |
| `QSV_MEMORY_CHECK` | if set, enables CONSERVATIVE memory check mode when running in "non-streaming" mode. In CONSERVATIVE mode, qsv computes total available memory by adding the current available memory and free swap space, applies a platform-specific multiplier (1.3x on macOS, 1.15x on Linux, 1.0x on Windows), then subtracts the headroom percentage. If the input file size exceeds this adjusted value, qsv will abort with an error. Otherwise (NORMAL mode), qsv will only check if the input file size < TOTAL memory - HEADROOM. This is done to prevent Out-of-Memory errors. See [Memory Management](PERFORMANCE.md#memory-management) for more info. |
| `QSV_NO_ALLOC_TUNING` | if set, disables qsv's automatic allocator tuning (jemalloc and mimalloc builds). By default qsv enables jemalloc `background_thread` purging where supported (Linux) at no extra memory cost, and on platforms without it (e.g. macOS) retains freed pages during parallel, hashmap-heavy commands (`stats`, `frequency`, `schema`, `moarstats`) to cut `madvise` syscall overhead — trading higher peak RSS (~+16%) for speed (~3-9% faster). Set this to opt out (e.g. in RSS-constrained environments or for diagnostics). Power users can still override jemalloc directly via `MALLOC_CONF`/`_RJEM_MALLOC_CONF`. In mimalloc builds (the Windows MSVC prebuilts), qsv sets mimalloc's `purge_delay` to 0 so freed memory goes back to the OS immediately: mimalloc's 1000 ms default raised `stats -E` peak memory ~60% on Windows. A `MIMALLOC_PURGE_DELAY` value in the environment or `.env` takes precedence. |
| `QSV_ERROR_FORMAT` | set to `json` to report a failed run's final error as a single JSON line on stderr - `{"error":{"kind","level","message","exit_code","command","qsv_version"}}` - instead of free text. `kind` is one of `usage`, `csv`, `io`, `broken_pipe`, `no_match`, `network`, `out_of_memory`, `encoding`, `inference`, `other` or `write`. Unlike text mode, a `no_match` exit (e.g. `search` with no hits) also emits a line, so every non-zero exit is self-describing. Intended for programs that drive qsv as a subprocess; mid-run warnings, top-level option parse errors and crash reports stay plain text. Use `qsv --capabilities` to discover the binary's version, features and commands as JSON. Default: text. |
| `QSV_LOG_LEVEL` | desired level for `qsv_rCURRENT.log` (`error`, `warn`, `info`, `trace`, `debug`). Default: `off` for `qsv`/`qsvlite`/`qsvdp`; `info` for `qsvmcp` to capture process-level START/END entries. Note: this is separate from the MCP audit trail (`qsvmcp.log`), which is controlled by `QSV_MCP_LOG_LEVEL`. |
| `QSV_LOG_DIR` | when logging is enabled, the directory where the log files will be stored. If the specified directory does not exist, qsv will attempt to create it. If not set, the log files are created in the directory where qsv was started. See [Logging](Logging.md#logging) for more info. |
| `QSV_LOG_UNBUFFERED` | if set, log messages are written directly to disk, without buffering. Otherwise, log messages are buffered before being written to the log file (8k buffer, flushing every second). See [flexi_logger](https://docs.rs/flexi_logger/latest/flexi_logger/enum.WriteMode.html) for details. |
| `QSV_PROGRESSBAR` | if set, enable the --progressbar option on the `apply`, `datefmt`, `fetch`, `fetchpost`, `foreach`, `geocode`, `luau`, `moarstats`, `py`, `replace`, `search`, `searchset`, `snappy`, `sniff`, `sortcheck`, `template` & `validate` commands (`sample`'s URL downloads also honor it). **`viz` is the exception — its spinner is ON by default**, and setting this variable to a falsy value (`""`, `false`, `f`, `0`, `no`, `n`, `off`) *disables* it.  |
| `QSV_DISKCACHE_TTL_SECS` | set time-to-live of diskcache cached values (default (seconds): 2419200 (28 days)). |
| `QSV_DISKCACHE_TTL_REFRESH`| if set, enables cache hits to refresh TTL of diskcache cached values. |
| `QSV_REDIS_CONNSTR` | the `fetch` command can use [Redis](https://redis.io/) to cache responses. Set to connect to the desired Redis instance. (default: `redis://127.0.0.1:6379/1`). For more info on valid Redis connection string formats, click [here](https://docs.rs/redis/latest/redis/#connection-parameters). |
| `QSV_FP_REDIS_CONNSTR` | the `fetchpost` command can also use Redis to cache responses (default: `redis://127.0.0.1:6379/2`). |
| `QSV_DG_REDIS_CONNSTR` | the `describegpt` command can also use Redis to cache responses (default: `redis://127.0.0.1:6379/3`). |
| `QSV_REDIS_MAX_POOL_SIZE` | the maximum Redis connection pool size. (default: 20). |
| `QSV_REDIS_TTL_SECS` | set time-to-live of Redis cached values (default (seconds): 2419200 (28 days)). |
| `QSV_REDIS_TTL_REFRESH`| if set, enables cache hits to refresh TTL of Redis cached values. |
| `QSV_TIMEOUT`| for commands with a --timeout option (`describegpt`, `fetch`, `fetchpost`, `geocode`, `luau`, `sample`, `snappy`, `sniff`, `template` & `validate`), the number of seconds before a web request times out (default: 30). `viz` has no --timeout option but honors this variable for its Census requests. |
| `QSV_USER_AGENT`| the user-agent to use for web requests. When specifying a custom user agent. It supports the following variables - $QSV_VERSION, $QSV_TARGET, $QSV_BIN_NAME, $QSV_KIND and $QSV_COMMAND. Try to conform to the [IETF RFC 7231 standard](https://tools.ietf.org/html/rfc7231#section-5.5.3). See [here](https://developer.mozilla.org/en-US/docs/Web/HTTP/Headers/User-Agent) for examples.<br>(default: $QSV_BIN_NAME/$QSV_VERSION ($QSV_TARGET; $QSV_COMMAND; $QSV_KIND; https://github.com/dathere/qsv) - e.g.<br>`qsv/21.1.0 (x86_64-unknown-linux; fetch; prebuilt; https://github.com/dathere/qsv)`).|
| `QSV_OPENCAGE_API_KEY`| the OpenCage API key used by the `geocode opencage`/`opencagenow` subcommands for online forward/reverse geocoding. Can also be set with the `--api-key` option. |
| `QSV_GEOCLIENT_API_KEY`| the NYC Geoclient subscription key used by the `geocode geoclient`/`geoclientnow` subcommands to geocode New York City locations. Can also be set with the `--api-key` option, which takes precedence. Get a free key at <https://api-portal.nyc.gov> by subscribing to the "Geoclient V2 User" product. qsv sends it in the `Ocp-Apim-Subscription-Key` request header, never in the URL. Required for the public API, but not for a self-hosted Geoclient (see `QSV_GEOCLIENT_API_URL`). |
| `QSV_GEOCLIENT_API_URL`| the base URL of the Geoclient v2 API used by `geocode geoclient`/`geoclientnow`, for a self-hosted [Geoclient](https://github.com/mlipper/geoclient), e.g. `http://localhost:8080/geoclient/v2`. When set, no subscription key is required. (default: `https://api.nyc.gov/geoclient/v2`) |
| `QSV_GEOCLIENT_RETRY_BASE_MS` | For testing only. The base delay, in milliseconds, of `geocode geoclient`'s exponential backoff between retries of rate-limited or failed requests, so tests can exercise retries quickly. A `Retry-After` header from the server takes precedence. (default: 1000) |
| `QSV_CENSUS_GEOCODER_URL`| the base URL of the US Census Geocoder used by `geocode census`/`censusnow`, e.g. a caching proxy that speaks the same API such as [ucgeocoder](https://github.com/dathere/uscensus-caching-geocoder) (`http://localhost:8080/geocoder`). It must be an http(s) URL; a trailing `/` is ignored. When it is set to anything but the default, qsv prints a warning naming the host, as the locations being geocoded are sent there (it may come from a `.env` file). Any `user:password@` in it is left out of messages and cache keys. (default: `https://geocoding.geo.census.gov/geocoder`) |
| `QSV_CENSUS_GEOCODER_RETRY_BASE_MS` | For testing only. The base delay, in milliseconds, of `geocode census`'s exponential backoff between retries of rate-limited or failed requests; the pause between batch uploads is twice this value. Capped at 60000. A `Retry-After` header from the server takes precedence. (default: 1000) |
| `QSV_CENSUS_GEOCODER_BATCH_CHUNK` | For testing only. The number of rows per `geocode census` batch upload (1-10,000). (default: 2000) |
| `QSV_OPENCAGE_API_URL` | For testing only. Overrides the OpenCage geocoding endpoint (`https://api.opencagedata.com/geocode/v1/json`) used by `geocode opencage`/`opencagenow`, so tests can run the response handling against a local mock. Only a loopback address (`localhost`, `127.0.0.1`, `::1`) is honored; any other value is ignored with a warning, because OpenCage sends the API key in the URL. |
| `QSV_GEOIP2_FILENAME` | the filename of the GeoIP2 database to use for the `geocode iplookup*` commands. (default: `GeoLite2-City.mmdb`) |
| `QSV_GEOCODE_INDEX_FILENAME` | The filename of the Geonames index file to use for the `geocode` command. If not set, the default index file for that qsv version is downloaded and saved to `QSV_CACHE_DIR`. Set this only if you have a custom Geonames index file. |
| `QSV_VIZ_MAX_POINTS` | the maximum number of data points `viz smart` embeds per panel (map, time-series, correlated-pair scatter, 3D scatter); above this, points are uniformly downsampled. The violin sample budget derives from this (one-fifth — 30,000 at the default): the fixed 10,000 point-overlay cutoff is unaffected, but the violin "(sampled)" boundary and sample size scale with it. An advanced knob: larger values embed more points for higher fidelity at the cost of a heavier, slower-to-render HTML; smaller values keep the output leaner. A non-numeric or zero value falls back to the default. (default: 150000). Requires the `viz` feature. |
| `QSV_VIZ_CARTO_KEY` | Public CARTO Basemaps key for CARTO styles in `viz map`, `viz choropleth --map`, and smart tile maps. The key is visible in generated map HTML. Use your deployment’s own key. Restrict it to your website when the page can identify its host. With [ckanext-webpageviewplus](https://github.com/dathere/ckanext-webpageviewplus) and a separate content (uploads) origin, schematics are framed with `allow-same-origin`, so a restricted key works if its allowlist includes the content origin’s host, not CKAN’s. In an opaque iframe (no `allow-same-origin`, e.g. a CKAN site without a content origin), CARTO rejects website-restricted keys and the map renders blank: leave the key unset or use an unrestricted key. [CARTO Basemaps](https://docs.carto.com/faqs/carto-basemaps) |
| `QSV_VIZ_CDN` | if set, `viz` HTML output loads the plotly.js runtime from the CDN (`<script src="https://cdn.plot.ly/...">`, pinned to the same version qsv would otherwise embed) instead of embedding it. This shrinks a page by ~1.9 MB - a single chart drops to a few KB - but the page then requires network access **when it is viewed**, so the output is no longer offline-capable. Intended for charts published to the web. Governs only the plotly.js bundle: figure payloads still follow `QSV_VIZ_NO_COMPRESS`. Does not affect the size of the qsv binary itself. Requires the `viz` feature. |
| `QSV_VIZ_NO_COMPRESS` | if set, `viz` HTML output is fully readable plain text: plotly.js and large map-panel figures embed inline instead of as gzip+base64 payloads inflated in-browser via the native `DecompressionStream` API, and map coordinate/size arrays stay decimal JSON instead of base64 float32 typed arrays. Compression (the default) cuts a self-contained page by ~3 MB (plotly.js 4.8 MB → 1.9 MB) and shrinks map payloads 3-4x, but needs a 2023+ browser and, for strict-CSP embeds, `unsafe-eval`. Set this for old browsers, strict-CSP iframe embeds, or when grepping/debugging the emitted HTML. Note that `QSV_VIZ_CDN` also sidesteps the `unsafe-eval` requirement on its own (there is no bundle to inflate and install), though gzipped map figures still need `DecompressionStream`. Requires the `viz` feature. |
| `QSV_CLIENTD_PORT` | the loopback port of the [qsv-clientd](https://github.com/dathere/qsv-client/blob/main/docs/DAEMON.md) daemon that a `viz smart` HTML Data Schematic's bridge script probes (`http://127.0.0.1:<port>/v1/hello`) when the page is opened. Read when the schematic is rendered and baked into the page. A non-numeric or zero value falls back to the default. (default: 14470). See [Live mode](DATA_SCHEMATIC.md#live-mode-optional). Requires the `viz` feature. |
| `QSV_VIZ_NO_DAEMON` | if set, `viz smart` HTML output leaves out the qsv-clientd bridge script, exactly like `--no-daemon-bridge`. Without a running daemon the bridge is inert anyway (the page stays self-contained); set this for pages that must never contact `127.0.0.1`. The `qsv-schematic-source` provenance JSON is still embedded, but without the input fingerprint, which saves a full extra read of the input. Requires the `viz` feature. |
| `QSV_VIZ_DICT_FRESH` | if set, `viz smart --dictionary infer` forces a genuinely FRESH Data Dictionary inference. Two layers cache an inferred dictionary and this bypasses BOTH: the `<stem>.schema.json` sidecar beside the input (normally reused as-is, skipping the LLM entirely) **and** `describegpt`'s own completion cache (`~/.qsv-cache/describegpt`, its `--disk-cache-dir` default, 28-day TTL), by passing it `--fresh`. Defeating only one leaves the other silently serving the old dictionary. Intended for regenerating dictionary-driven artifacts (e.g. the `examples/viz` gallery) after a model or prompt-file change. Note a successful re-infer OVERWRITES the sidecar, including a hand-edited one; a failed one leaves it untouched and soft-falls back to the stats-only Data Schematic. Off by default - reuse is the cheap, documented behavior. Requires the `viz` feature. |
| `QSV_CENSUS_API_KEY` | the US Census Data API key used by `viz choropleth --denominator census` (and the `viz smart` rate panel it drives) to fetch ACS population denominators. REQUIRED for that path - the Census Bureau redirects unkeyed requests to a "Missing Key" HTML page rather than refusing them, so qsv asks for the key up front rather than failing obscurely later. Request a free one at <https://api.census.gov/data/key_signup.html>. Requires the `viz` feature. |
| `QSV_VIZ_BOUNDARY_CACHE_TTL_DAYS` | how many days a boundary set fetched by `viz --geojson auto` (Census TIGERweb county/ZCTA/tract/place polygons) stays fresh in `QSV_CACHE_DIR` before it is re-fetched. A repeated command within the TTL makes no network request at all. (default: 30). Requires the `viz` feature. |
| `QSV_VIZ_DENOMINATOR_CACHE_TTL_DAYS` | how many days a population denominator fetched by `viz --denominator census` stays fresh in `QSV_CACHE_DIR` before it is re-fetched. (default: 30). Requires the `viz` feature. |
| `QSV_GEOJSON_SHORTCUTS` | a JSON map of shortcut name to `{path, id}` used to resolve the `viz --geojson` option by name instead of a full path/URL. When `--geojson <name>` matches a shortcut, its `path` supplies the GeoJSON source and its `id` sets `--feature-id-key` (unless you pass `--feature-id-key` explicitly). Used for region maps and point-in-polygon binning. Requires the `viz` feature. |

Several dependencies also have environment variables that influence qsv's performance & behavior:

* Memory Allocator   
  When incorporating qsv into a data pipeline that runs in batch mode, particularly with very large CSV files using qsv commands that load entire CSV files into memory, you can fine tune qsv's memory allocator run-time behavior using the environment variables for the allocator you're using:

  * [mimalloc](https://github.com/microsoft/mimalloc#environment-options)

  * [jemalloc](https://jemalloc.net/jemalloc.3.html#environment)

    qsv's automatic jemalloc tuning (see `QSV_NO_ALLOC_TUNING` above) covers the two levers from jemalloc's [TUNING.md](https://github.com/jemalloc/jemalloc/blob/dev/TUNING.md) that consistently help qsv's batch workloads: `background_thread` purging and per-command dirty/muzzy page retention. Two other TUNING.md levers were **evaluated and deliberately left off by default** — on a high-cardinality stress workload (8M rows, multi-million-cardinality columns, Linux THP `always`) neither was a clear win:
      * `metadata_thp:auto` — put jemalloc's internal metadata on Transparent Huge Pages. Mixed: `frequency` ~4% faster but `stats` ~3% slower, at ~+5% peak RSS. Since it's a process-global, startup-only option it can't be scoped to just the command it helps, so qsv does not bake it in.
      * `percpu_arena:percpu` — no measurable, RSS-safe win (rayon worker threads migrate, so the locality premise doesn't hold).

    Power users can still opt into either directly via `_RJEM_MALLOC_CONF` / `MALLOC_CONF` (e.g. `_RJEM_MALLOC_CONF=metadata_thp:auto,percpu_arena:percpu`). The manual `Bench jemalloc metadata_thp` GitHub Actions workflow reproduces the A/B/C comparison on a Linux runner if you want to re-measure for your own data shapes.

* Network Access ([reqwest](https://docs.rs/reqwest/latest/reqwest/))   
  qsv uses reqwest and will honor [proxy settings](https://docs.rs/reqwest/latest/reqwest/index.html#proxies) set through the `HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY` & `NO_PROXY` environment variables.

* Polars   
  qsv uses [polars](https://github.com/pola.rs/polars) for several commands - currently `color`, `count`, `joinp`, `lens`, `pivotp`, `prompt`, `schema`, `scoresql`, `sqlp` and `timebucketp`. Polars has its own set of environment variables that can be set to influence its behavior (see [here](https://github.com/pola-rs/polars/blob/dd1fc86b65ae39b741f46edc6da01d024bed50b6/crates/polars/src/lib.rs#L366-L408)). The most relevant ones are:

  * `POLARS_VERBOSE` - if set to 1, polars will output logging messages to stderr.
  * `POLARS_PANIC_ON_ERR` - if set to 1, panics on polars-related errors, instead of returning an error.
  * `POLARS_BACKTRACE_IN_ERR` - if set to 1, includes backtrace in polars-related error messages.
  * `POLARS_OOC_DISK_BUDGET_MB` - the most temporary disk space, in MB (1 MB = 1,000,000 bytes), polars' streaming engine may use to spill data that doesn't fit in memory (e.g. `sqlp`/`joinp` with `--streaming`). If not set, the budget is 80% of the free space on the spill directory's disk, or 64000 (64 GB) if that can't be measured. (Before qsv's Polars 8aad316 bump, the default was a fixed 256000.)
  * `POLARS_OOC_MIN_FREE_DISK_MB` - the least disk space, in MB, spilling always leaves free on the spill directory's disk. Defaults to 1000 (1 GB).
  
> ℹ️ **NOTE:** To get a list of all active qsv-relevant environment variables, run `qsv --envlist`.
> Beyond the `QSV_*` and proxy variables, `--envlist` also reports `_RJEM_MALLOC_CONF` and — in
> polars-enabled builds — every `POLARS_*` variable that is set.
Relevant env vars always include anything that starts with `QSV_` & the proxy variables listed above. Allocator-specific env vars are build-dependent: `MIMALLOC_` vars are included when qsv is built with mimalloc support, and `JEMALLOC_` & `MALLOC_CONF` vars are included when qsv is built with jemalloc support.

## Third-party Environment Variables

These are **not** `QSV_*` variables and will not appear in `qsv --envlist` - they are read
directly by [`plotly_static`](https://crates.io/crates/plotly_static), the crate behind `viz`
static image export (the `viz_static` feature). They only matter when writing a chart to
PNG/SVG/PDF/JPEG/WebP.

| Variable | Description |
| --- | --- |
| `WEBDRIVER_PATH` | full path to the `chromedriver` executable to drive the headless browser with. qsv only consults this for image output; when it is unset - **or points at a file that does not exist** - qsv probes `$WEBDRIVER_INSTALL_PATH`, `~/.local/bin`, your `PATH`, and then `/opt/homebrew/bin`, `/usr/local/bin`, `/usr/bin`, and sets this variable to the first `chromedriver` it finds. This repairs prebuilt binaries, which carry an absolute path baked in from the machine that built them (issue #4620). Firefox/`geckodriver` is not supported - `viz_static` compiles against `plotly_static/chromedriver`, and the chromedriver/geckodriver features are mutually exclusive upstream. The chromedriver MAJOR version must match your installed Chrome; get a matched pair from [Chrome for Testing](https://googlechromelabs.github.io/chrome-for-testing/). |
| `BROWSER_PATH` | full path to a Chrome/Chromium binary, when the one to render with is not the system default. Passed straight through as the WebDriver `binary` capability. |

## Benchmark Script Environment Variables

These configure [`scripts/benchmarks.sh`](../scripts/benchmarks.sh), not qsv itself. They are **not** `QSV_*` variables, so qsv ignores them and `qsv --envlist` does not list them.

| Variable | Description |
| --- | --- |
| `QSVBM_SPREAD_MAX` | the largest slowest/fastest ratio allowed across a benchmark's timed runs. A wider spread usually means the command did its work on only some of the runs, so the benchmark is quarantined in `results/suspect_results.csv` instead of being recorded. (default: 3) |
| `QSVBM_SPEEDUP_PCT` | quarantine a benchmark whose mean time is below this percentage of its most recent archived mean. A failed run looks like a huge speedup. (default: 33) |
| `QSVBM_MEM_DROP_PCT` | quarantine a benchmark whose peak memory is below this percentage of its most recent archived peak memory. (default: 25) |
| `QSVBM_GEOCLIENT_RATE_LIMIT` | the `--rate-limit` (requests per second) the `geocode_geoclient_nocache_selfhosted` benchmark passes to `geocode geoclient` when `QSV_GEOCLIENT_API_URL` points at a self-hosted Geoclient. The public API's 2,500 requests/minute quota doesn't apply there. (default: 100000, effectively unthrottled) |
| `QSVBM_RECORD_SELFHOSTED` | set to `1` to record a run against a self-hosted Geoclient in `results/` like any other run. Otherwise, a run with `QSV_GEOCLIENT_API_URL` set is private: `results/` is restored when the script exits, and that run's results are kept in `results/private_latest_*`. |

The `geocode_geoclient_*` benchmarks also read `QSV_GEOCLIENT_API_KEY` or `QSV_GEOCLIENT_API_URL` (see above). They are skipped when neither is set. Set the key in the shell that runs the script: the geoclient benchmarks run with `QSV_DOTENV_PATH='<NONE>'`, so a `.env` file is never read.

## MCP Server Environment Variables

The qsv MCP (Model Context Protocol) Server exposes qsv's capabilities to AI agents like Claude. It can be used as a standalone MCP server or as a Claude Desktop Extension (MCPB).

These environment variables configure the MCP server behavior:

### Core Configuration

| Variable | Description | Default |
| --- | --- | --- |
| `QSV_MCP_BIN_PATH` | Full path to the qsv binary (`qsvmcp` preferred over `qsv`). If not set, auto-detects from PATH and common installation locations. | Auto-detect |
| `QSV_MCP_WORKING_DIR` | Default working directory for file operations. Supports template variables like `${HOME}`, `${DOWNLOADS}`, `${DOCUMENTS}`, `${PWD}`. | `${PWD}` (plugin mode) / `${DOWNLOADS}` (extension & legacy modes) |
| `QSV_MCP_ALLOWED_DIRS` | Additional directories where qsv can access files (colon-separated on Unix, semicolon on Windows, or JSON array). File access is restricted to working directory and these directories only. | Empty (working dir only) |

### Performance Tuning

| Variable | Description | Default | Range |
| --- | --- | --- | --- |
| `QSV_MCP_OPERATION_TIMEOUT_MS` | Operation timeout in milliseconds for qsv command execution. | 600,000 (10 min) | 1,000 - 1,800,000 |
| `QSV_MCP_MAX_OUTPUT_SIZE` | Maximum output size in bytes before results are automatically saved to disk. | 52,428,800 (50 MB) | 1,048,576 - 104,857,600 |
| `QSV_MCP_CONVERTED_LIFO_SIZE_GB` | Maximum size for the converted file cache (Excel→CSV, JSONL→CSV) in GB. Uses LIFO eviction. | 1.0 | 0.1 - 100.0 |
| `QSV_MCP_MAX_FILES_PER_LISTING` | Maximum number of files returned in a single directory listing. | 1,000 | 1 - 100,000 |
| `QSV_MCP_MAX_CONCURRENT_OPERATIONS` | Maximum number of concurrent qsv operations. | 3 (plugin mode) / 1 (extension & legacy modes) | 1 - 100 |
| `QSV_MCP_MAX_EXAMPLES` | Maximum number of examples to include in MCP tool descriptions. Set to 0 to disable examples. | 5 | 0 - 20 |

### Advanced Configuration

| Variable | Description | Default |
| --- | --- | --- |
| `QSV_MCP_LOG_LEVEL` | MCP audit log level controlling the `qsvmcp.log` audit trail. Valid values: `"info"` (log all tool invocations), `"error"` (log only failed invocations), `"off"` (disable audit logging). This is separate from the Rust binary's `QSV_LOG_LEVEL`. | `info` |
| `QSV_MCP_PLUGIN_MODE` | Override for plugin mode detection. Set to `true` when using non-Claude AI CLI agents (e.g., Gemini CLI) to relax directory security (since the host environment provides filesystem isolation). | Auto-detect |
| `QSV_MCP_CONCURRENCY_WAIT_TIMEOUT_MS` | Timeout in milliseconds when waiting for a concurrency slot. If all concurrent operation slots are in use, new requests wait up to this duration before being rejected. Set to 0 for immediate rejection. | 120,000 (2 min) |
| `QSV_MCP_SERVER_INSTRUCTIONS` | Custom server instructions that override built-in workflow guidance. Leave empty to use built-in defaults. | `""` (empty) |
| `QSV_MCP_EXPOSE_ALL_TOOLS` | When set to `true`, expose all tools at startup instead of using deferred loading (core tools only). Useful for AI clients that don't support deferred tool loading. | Auto-detect |
| `QSV_MCP_DUCKDB_BIN_PATH` | Full path to the DuckDB binary. If not set, auto-detects from PATH. | `""` (auto-detect) |
| `QSV_MCP_SQL_FILE_WRITES` | Whether SQL run through the MCP server may write files itself (`COPY ... TO '<file>'`, DuckDB `EXPORT DATABASE`), where the query rather than `output_file` picks the target. When `false`, the server sets `QSV_SQL_DISABLE_FILE_WRITES=1` for qsv and sends SQL that may contain them (or `ATTACH`) to Polars `sqlp` instead of DuckDB, so Polars refuses them. DuckDB itself runs sandboxed to the MCP allowed directories plus the input file, and parquet output is written by `sqlp`, so DuckDB writes no query results, only the server's own Parquet cache of the input (DuckDB 1.2.0+; with an older DuckDB, all SQL runs on `sqlp` while writes are off). The sandbox covers DuckDB only: SQL that names files itself can still read them on the `sqlp` route. | `false` in plugin mode (Cowork, Claude Code plugin), else `true` |
| `QSV_MCP_USE_DUCKDB` | Enable DuckDB for SQL queries when available. When `false`, always uses `sqlp` (Polars SQL). | `true` |
| `QSV_MCP_OUTPUT_FORMAT` | Output format for qsv command results. Valid values: `"tsv"` or `"csv"`. | `tsv` |
| `QSV_MCP_ENABLE_APPS` | Enable MCP Apps UI features (e.g., `qsv_browse_directory` interactive directory browser). | `true` |
| `QSV_MCP_SANITIZE_ERRORS` | Strip absolute paths (usernames, directory layout) from command and error output before returning it to the client. Set to `false` to opt out (e.g., for local debugging). Sanitization protects hosted/shared deployments. | `true` |

### Update Checking

| Variable | Description | Default |
| --- | --- | --- |
| `QSV_MCP_CHECK_UPDATES_ON_STARTUP` | Check for new qsv releases on GitHub at startup. | `true` |
| `QSV_MCP_NOTIFY_UPDATES` | Display update notifications in server logs when new versions are available. | `true` |
| `QSV_MCP_AUTO_REGENERATE_SKILLS` | Automatically regenerate skill definitions when qsv version changes. Runs `qsv --update-mcp-skills`. | `false` |
| `QSV_MCP_GITHUB_REPO` | GitHub repository for update checks. | `dathere/qsv` |

### Desktop Extension Mode

| Variable | Description | Default |
| --- | --- | --- |
| `MCPB_EXTENSION_MODE` | Set automatically by Claude Desktop when running as an extension. Enables stricter validation (requires fully qualified qsv path, version >= 17.0.0). | `false` |

### Cowork Plugin Setup

| Variable | Description | Default |
| --- | --- | --- |
| `QSV_NO_COWORK_SETUP` | When set to `1`, disables the Cowork plugin's auto-deployment of the workflow-guidance `CLAUDE.md`. Set in your shell before launching Claude Code. | Unset (auto-deploy enabled) |

### Template Variables

The following template variables can be used in `QSV_MCP_WORKING_DIR` and `QSV_MCP_ALLOWED_DIRS`:

| Variable | Expands To |
| --- | --- |
| `${HOME}` | User's home directory |
| `${USERPROFILE}` | User's home directory (Windows alias) |
| `${DESKTOP}` | User's Desktop folder |
| `${DOCUMENTS}` | User's Documents folder |
| `${DOWNLOADS}` | User's Downloads folder |
| `${TEMP}` / `${TMPDIR}` | System temporary directory |
| `${PWD}` | Current working directory |

### Example Configuration

**Legacy MCP mode** (claude_desktop_config.json):
```json
{
  "mcpServers": {
    "qsv": {
      "command": "node",
      "args": ["/path/to/.claude/skills/dist/mcp-server.js"],
      "env": {
        "QSV_MCP_BIN_PATH": "/usr/local/bin/qsv",
        "QSV_MCP_WORKING_DIR": "${DOWNLOADS}",
        "QSV_MCP_ALLOWED_DIRS": "${DOCUMENTS}:${DESKTOP}",
        "QSV_MCP_CHECK_UPDATES_ON_STARTUP": "true"
      }
    }
  }
}
```

**Desktop Extension mode**: Configuration is managed through Claude Desktop Settings → Extensions → qsv, which sets these environment variables automatically.

## .env File Support
qsv supports the use of `.env` files to set environment variables. The `.env` file is a simple text file that contains key-value pairs, one per line. 

It processes `.env` files as follows:

* Upon invocation, qsv will check if the `QSV_DOTENV_PATH` environment variable is set. If it is, it will look for the file specified by the variable. If the file is found, it will be processed.
* If the `QSV_DOTENV_PATH` environment variable is not set, qsv will look for a file named `.env` in the current working directory. If one is found, it will be processed.
* If no `.env` file is not found in the current working directory, qsv will next look for an `.env` file with the same filestem as the binary in the directory where the binary is (e.g. if `qsv`/`qsvmcp`/`qsvlite`/`qsvdp` is in `/usr/local/bin`, it will look for `/usr/local/bin/qsv.env`, `/usr/local/bin/qsvmcp.env`, `/usr/local/bin/qsvlite.env` or `/usr/local/bin/qsvdp.env` respectively).
* If no `.env` files are found, qsv will proceed with its default settings and the current environment variables, which may include "QSV_" variables.

When processing `.env` files, qsv will:
* overwrite any existing environment variables with the same name
* where multiple declarations of the same variable exist, the last one will be used
* ignore any lines that start with `#` (comments)

To facilitate the use of `.env` files, a [`dotenv.template`](../dotenv.template) file is included in the qsv distribution. This file contains all the environment variables that qsv recognizes, along with their default values. Copy the template to a file named '.env' and modify it to suit your needs.
