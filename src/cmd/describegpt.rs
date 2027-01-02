pub(crate) static USAGE: &str = r#"
Create a "neuro-symbolic" Data Dictionary and/or infer Description & Tags about a Dataset
using an OpenAI API-compatible Large Language Model (LLM).

It does this by compiling Summary Statistics & a Frequency Distribution of the Dataset,
and then prompting the LLM with detailed, configurable, MiniJinja-templated prompts with
these extended statistical context.

The Data Dictionary is "neuro-symbolic" as it uses a hybrid approach. It's primarily populated
deterministically using Summary Statistics & Frequency Distribution, and only the human-friendly
Label and Description (plus Content Type when --infer-content-type is set) are populated by the
"neural network" LLM using the same statistical context.

CHAT MODE:
You can also use the --prompt option to ask a natural language question about the Dataset.

If the question can be answered by solely using the Dataset's Summary Statistics and
Frequency Distribution data, the LLM will return the answer directly.

CHAT SQL RETRIEVAL-AUGMENTED GENERATION (RAG) SUB-MODE:
If the question cannot be answered using the Dataset's Summary Statistics & Frequency Distribution,
it will first create a Data Dictionary and a small random sample (default: 100 rows) of the Dataset
and provide it to the LLM as additional context to help it generate a SQL query that DETERMINISTICALLY
answers the natural language question.

Two SQL dialects are currently supported - DuckDB (highly recommended) & Polars. If the
QSV_DUCKDB_PATH environment variable is set to the absolute path of the DuckDB binary,
DuckDB will be used to answer the question. Otherwise, if the "polars" feature is enabled,
Polars SQL will be used.

If neither DuckDB nor Polars is available, the SQL query will be returned in a Markdown code block,
along with the reasoning behind the query.

Even in "SQL RAG" mode, though the SQL query is guaranteed to be deterministic, the query itself
may not be correct. In the event of a SQL query execution failure, run the same --prompt with
the --fresh option to request the LLM to generate a new SQL query.

When using DuckDB, all loaded DuckDB extensions will be sent as additional context to the LLM to let
it know what functions (even UDFs!) it can use in the SQL queries it generates. If you want a
specific function or technique to be used in the SQL query, mention it in the prompt.

SUPPORTED MODELS & LLM PROVIDERS:
OpenAI's open-weights gpt-oss model (both 20b and 120b variants) was used during development &
is recommended for most use cases.
It was also tested with OpenAI, TogetherAI, OpenRouter and Google Gemini cloud providers.
For Gemini, use the base URL "https://generativelanguage.googleapis.com/v1beta/openai".
Local LLMs tested include Ollama, Jan, LM Studio, Rapid-MLX and dory2-metal.

NOTE: LLMs are prone to inaccurate information being produced. Verify output results before using them.

CACHING:
As LLM inferencing takes time and can be expensive, describegpt caches the LLM inferencing results
in a either a disk cache (default) or a Redis cache. It does so by calculating the BLAKE3 hash of the
input file and using it as the primary cache key along with the prompt type, model and every flag that
influences the rendered prompt (including prompt-file, context-file, language, tag-vocab, num-tags,
enum-threshold, infer-content-type, sample-size, fewshot-examples, the QSV_DUCKDB_PATH toggle and the
generated Data Dictionary), so changing any of them produces a fresh LLM call rather than stale cached output.

The default disk cache is stored in the ~/.qsv-cache/describegpt directory with a default TTL of 28 days
and cache hits NOT refreshing an existing cached value's TTL.
Adjust the QSV_DISKCACHE_TTL_SECS & QSV_DISKCACHE_TTL_REFRESH env vars to change disk cache settings.
A QSV_DISKCACHE_TTL_SECS of 0 disables time-based expiration (entries are cached indefinitely).

Alternatively a Redis cache can be used instead of the disk cache. This is especially useful if you want
to share the cache across the network with other users or computers.
The Redis cache is stored in database 3 by default with a TTL of 28 days and cache hits NOT refreshing
an existing cached value's TTL. Adjust the QSV_DG_REDIS_CONNSTR, QSV_REDIS_MAX_POOL_SIZE,
QSV_REDIS_TTL_SECS & QSV_REDIS_TTL_REFRESH env vars to change Redis cache settings.
A QSV_REDIS_TTL_SECS of 0 disables expiration (entries are cached indefinitely).

Examples:

  # Generate a Data Dictionary, Description & Tags of data.csv using the bundled defaults
  # (a local LLM on http://localhost:1234/v1 running the google/gemma-4-26b-a4b model)
  qsv describegpt data.csv --all

  # Same, but against OpenAI's cloud API instead of a local LLM
  # (replace <API_KEY> with your OpenAI API key)
  qsv describegpt data.csv --base-url https://api.openai.com/v1 --api-key <API_KEY> --model openai/gpt-oss-20b --all

  # Generate a Data Dictionary of data.csv using the DeepSeek R1:14b model on a local Ollama instance
  qsv describegpt data.csv -u http://localhost:11434/v1 --model deepseek-r1:14b --dictionary

  # Generate a Data Dictionary that also infers a semantic Content Type for each field
  # (e.g. email, city, latitude) so the dictionary can later drive synthetic data generation
  qsv describegpt data.csv --dictionary --infer-content-type

  # Ask questions about the sample NYC 311 dataset using LM Studio with the default gemma-4-26b-a4b model.
  # Questions that can be answered using the Summary Statistics & Frequency Distribution of the dataset.
  qsv describegpt NYC_311.csv --prompt "What is the most common complaint?"

  # Ask detailed natural language questions that require SQL queries and auto-invoke SQL RAG mode
  # Generate a DuckDB SQL query to answer the question
  QSV_DUCKDB_PATH=/path/to/duckdb \
  qsv describegpt NYC_311.csv -p "What's the breakdown of complaint types by borough descending order?"
  
  # Prompt requires a natural language query. Convert query to SQL using the LLM and save results to
  # a file with the --sql-results option.  If generated SQL query runs successfully,
  # the file is "results.csv". Otherwise, it is "results.sql".
  qsv describegpt NYC_311.csv -p "Aggregate complaint types by community board" --sql-results results

  # Cache Dictionary, Description & Tags inference results using the Redis cache instead of the disk cache
  qsv describegpt data.csv --all --redis-cache

  # Get fresh Description & Tags inference results from the LLM and refresh disk cache entries for both
  qsv describegpt data.csv --description --tags --fresh

  # Get fresh inference results from the LLM and refresh the Redis cache entries for all three
  qsv describegpt data.csv --all --redis-cache --fresh

  # Forget a cached response for data.csv's data dictionary if it exists and then exit
  qsv describegpt data.csv --dictionary --forget

  # Flush/Remove ALL cached entries in the disk cache
  qsv describegpt --flush-cache

  # Flush/Remove ALL cached entries in the Redis cache
  qsv describegpt --redis-cache --flush-cache

  # Generate Data Dictionary but exclude ID columns from frequency analysis to reduce overhead
  qsv describegpt data.csv --dictionary --freq-options "--select '!id,!uuid' --limit 20"

  # Generate Data Dictionary, Description & Tags but reduce frequency context
  # by showing only top 5 values per field
  qsv describegpt data.csv --all --freq-options "--limit 5"

  # Generate Description using weighted frequencies with ascending sort
  qsv describegpt data.csv --description --freq-options "--limit 50 --asc --weight count_column"

  # Generate a Data Dictionary, Description & Tags using a previously compiled stats CSV file and
  # frequency CSV file instead of running the stats and frequency commands
  qsv describegpt data.csv --all --stats-options "file:my_stats.csv" --freq-options "file:my_freq.csv"

For more examples, see https://github.com/dathere/qsv/blob/master/tests/test_describegpt.rs.

For more detailed info on how describegpt works and how to prepare a prompt file,
see https://github.com/dathere/qsv/blob/master/docs/Describegpt.md and
https://github.com/dathere/qsv/wiki/AI-and-Documentation#describegpt

Usage:
    qsv describegpt [options] [<input>]
    qsv describegpt --prepare-context [options] [<input>]
    qsv describegpt --process-response [options] [<input>]
    qsv describegpt (--redis-cache) (--flush-cache)
    qsv describegpt --help

describegpt options:
                           DATA ANALYSIS/INFERENCING OPTIONS:
    --dictionary           Create a Data Dictionary using a hybrid "neuro-symbolic" pipeline - i.e.
                           the Dictionary is populated deterministically using Summary Statistics and
                           Frequency Distribution data, and only the human-friendly Label and Description
                           (and Content Type when --infer-content-type is set) are populated by the LLM
                           using the same statistical context.
                           The dataset's content language is also auto-detected locally (using
                           whatlang, not the LLM) from sampled values of its text columns,
                           and emitted as detected_language, detected_language_code (ISO 639-3) and
                           detected_language_confidence in the JSON dictionary (top-level) and JSON
                           Schema ("x-qsv" object) outputs. A language is only recorded when the
                           full sample AND each of 3 disjoint sub-samples independently agree on
                           it - text genuinely written in one language is stable across its own
                           sub-samples, while a table of proper nouns (city, country and person
                           names) is not. The confidence is reported but does not decide, as it
                           measures the margin between the top two candidate languages rather
                           than whether the text is in either of them. The fields are omitted
                           when the sub-samples disagree, and also when an explicit language is
                           given with the --language option. When a language IS recorded, the LLM
                           is also asked to generate its output (Labels, Descriptions, Tags and
                           the dataset Description) in it.
                           The Dictionary is a DRAFT for a human to review. The deterministic half
                           is reproducible, but the LLM half is not: inferring twice over the same
                           data can return different Labels, and (under --infer-content-type)
                           different roles and concepts. So save it, review it, correct it, and
                           keep the corrected copy - that file, not the model, is what makes a
                           later run reproducible. "qsv viz smart --dictionary infer" builds this
                           same dictionary and does exactly that, saving it beside the input as
                           <stem>.schema.json and reusing it on every later run.
    --description          Infer a general Description of the dataset based on detailed statistical context.
                           An Attribution signature is embedded in the Description.
    --tags                 Infer Tags that categorize the dataset based on detailed statistical context.
                           Useful for grouping datasets and filtering.
    -A, --all              Shortcut for --dictionary --description --tags.

                           DICTIONARY OPTIONS:
    --num-examples <n>     The number of Example values to include in the dictionary.
                           [default: 5]
    --truncate-str <n>     The maximum length of an Example value in the dictionary.
                           An ellipsis is appended to the truncated value.
                           If zero, no truncation is performed.
                           Bounds the prompt sent to the LLM, and applies to the
                           csv/json/semantic-md dictionary output. The jsonschema
                           output is machine-facing, so it always carries the full,
                           untruncated Example values.
                           [default: 25]
    --infer-content-type   Also have the LLM classify each field's semantic "Content Type", mapped to a
                           curated, documented vocabulary (e.g. email, city, category, name, credit card, etc.)
                           see https://github.com/dathere/qsv/blob/master/src/cmd/synthesize/faker_map.rs.
                           Adds a "Content Type" column/field to the Data Dictionary output.
                           Fields where cardinality equals the row count (i.e. every row has a distinct
                           non-null value - primary keys, surrogate keys, sequence numbers) are
                           deterministically classified as "unique_id", overriding any token the LLM
                           returned for that field. Float fields are exempt: a full-precision
                           measurement (a price, a coordinate) is all-unique without being a key.
                           For Date/DateTime fields, the LLM also infers the column's strftime date
                           format (e.g. "date:%m/%d/%Y"); the Markdown, JSON & JSON Schema dictionaries
                           then render Min/Max AND Examples in that inferred format so they match how
                           the dates actually appear in the data, instead of qsv's normalized form.
                           (TSV output keeps Min/Max & Examples in qsv's raw normalized form.)
                           For a CONTINUOUS numeric measure on a canonical scale (a percentage, a
                           0-1 ratio/probability, a bounded index), the LLM also proposes an
                           "x-qsv.gauge_range" [min, max]; qsv keeps it only when the field is a
                           numeric measure AND the observed data lies within it, so that a
                           "viz smart" dictionary-driven Data Schematic draws that KPI tile as a GAUGE.
                           (A KPI "vs target" delta uses "x-qsv.target", which is a GOAL you
                           hand-author - never inferred.)
                           For a MONETARY measure the LLM also proposes an "x-qsv.currency": the
                           ISO-4217 alpha-3 code (e.g. "USD") the amounts are denominated in.
                           Codes are validated against the ISO register, and qsv keeps one only
                           when the field is a numeric measure that reads as money, so a currency
                           on a count or on the column that NAMES the currency (that column is a
                           "currency_code" dimension) is dropped. Money columns are also tagged
                           with the "money" content type and the "measure.money" concept.
                           "qsv viz smart --dictionary" reads the code to prefix that column's
                           KPI tile with the currency's symbol.
                           For a NON-MONETARY numeric measure the LLM also proposes an
                           "x-qsv.unit": the UCUM code for the physical unit the values are
                           expressed in ("Cel", "[degF]", "km", "kg", "kW.h", "m/s", "%", ...).
                           UCUM (https://ucum.org/ucum) is the unit standard behind FHIR/HL7 and
                           what schema.org's unitCode is usually mapped from, so the annotation is
                           machine-parseable rather than free text. Codes are validated against a
                           curated subset of a few dozen common units - qsv is not a UCUM parser,
                           and an off-table code is dropped rather than half-honored. qsv keeps one
                           only when the field is a numeric measure that is NOT already money: for
                           money the "x-qsv.currency" above IS the unit, so a field never carries
                           both. Unlike "--denominator-unit", this unit never CONVERTS a value -
                           it only labels one - which is why it is proposed-and-verified rather
                           than declare-only.
                           When the dictionary carries exactly ONE "measure.population" field
                           (a count of people or households IN a region that another column
                           names), qsv DERIVES an "x-qsv.denominator" of {"column": "<that
                           field>"} on every region column able to hold it constantly. A
                           dictionary-driven "qsv viz smart" Data Schematic then charts a
                           PER-CAPITA rate map beside the raw count map, with no hand-edited
                           sidecar and no Census network fetch for a number the file already
                           carries. This one is DERIVED, not proposed: the LLM's only job is
                           tagging the population field. Two population fields are an ambiguity
                           qsv refuses rather than guesses at, and an explicit denominator flag
                           still outranks the hint. "measure.area" is a sibling concept the LLM
                           may tag, but qsv does not derive an area denominator from it yet - an
                           area divisor is unreadable without its unit.
                           For a numeric measure the LLM also proposes an "x-qsv.geo_level": the
                           AREAL unit its values are measured over ("geo.state" on a state
                           population), which is a different question from the field's own
                           "concept" ("measure.population" - what the values ARE, not the area
                           each covers). Only areal "geo." tokens are accepted; a latitude, a
                           street address, a timezone or a gazetteer id points at a spot rather
                           than bounding a region, so none of them can be a level. It is kept
                           only on a numeric measure, and it is never emitted on the field
                           itself: qsv copies the level of the field it DERIVED a denominator
                           from onto that hint, as {"column": "<field>", "level": "<token>"}.
                           This is what lets a consumer reject a denominator declared from a
                           COARSER geography than the region it is charted against - county
                           counts over state populations is a confidently wrong rate map, and no
                           amount of counting distinct values can tell it from a correct one.
                           The LLM also infers dataset-level INTER-COLUMN RELATIONSHIPS, emitted
                           as a "relationships" array (top-level in the JSON dictionary, and in
                           the dataset-level "x-qsv" object of the JSON Schema one). Each entry
                           has a "kind" of "joint", "ordered", "correlated" or "pipeline", plus a
                           "members" list of the field names involved.
                           A "pipeline" is a process whose stages narrow monotonically - planned
                           to committed to spent, impressions to clicks to conversions. Its stages
                           may be separate COLUMNS (listed in "members", upstream first - the
                           opposite direction from "ordered", which ascends) or the VALUES of one
                           category column (via "stage_column", an ordered "stages" list, and an
                           optional "value_column" to sum). "qsv viz smart --dictionary" reads
                           these to draw its pipeline funnel panel; edit them in the saved schema
                           to correct or add one.
    --infer-null-values    Also have the LLM propose each field's null sentinels - literal values
                           that stand in for "missing" (e.g. NULL, N/A, -999, 9999-12-31).
                           Emitted into the JSON Schema dictionary's per-property "x-qsv" object,
                           split into two lists that carry different warranties.
                           * "null_values" - proposed by the LLM AND independently confirmed by
                             qsv to occur as a literal value in that String column. Every observed
                             casing is listed.
                           * "null_candidates" - proposed by the LLM but NOT confirmable by any
                             scan; numeric/date placeholders that parse as valid values of the
                             column's own type (-999 is a legal integer), or tokens never seen in
                             the data. Each carries "confirm_required": true.
                           A proposal that is IMPOSSIBLE is dropped rather than reported: a
                           non-numeric token in a numeric column (no cell could hold it, or the
                           column would not have typed as numeric), and an echo of the null
                           placeholder the Frequency Distribution displays for cells qsv already
                           counts as empty.
                           A confirmed "null_values" entry means only that the literal is PRESENT
                           in the column; the judgment that it MEANS "missing" remains the LLM's.
                           This complements "qsv denull", which reports a narrower set - only the
                           columns that would promote to a numeric type once their sentinels are
                           blanked. A purely categorical column (status = ok/pending/NULL) is
                           outside denull's remit.
                           Sentinels are REPORTED, never applied - qsv does not modify your data
                           on an LLM's say-so. Only "qsv denull --apply" masks values, and only in
                           the columns it independently confirmed.
                           Only rendered by "--format JSONSchema"; the other formats ignore them.
    --two-pass             Run a second LLM call that takes the full first-pass Data Dictionary
                           as JSON context and refines each field's Label, Description and
                           (when --infer-content-type is set) Content Type using cross-field
                           awareness. The LLM can then relate fields that belong together
                           (e.g. street_no + street_name + city + state + zip describing a single
                           mailing address; first_name + last_name naming a single person;
                           lat + lng forming a coordinate pair). The refined dictionary becomes the
                           emitted output and is also what downstream Description, Tags and Prompt
                           inference phases see as dictionary context.
                           Roughly doubles dictionary LLM cost and latency, so opt-in.
                           Most useful when combined with --infer-content-type.
                           Allowed with the --dictionary, --all and --prompt inference flags.
                           Mutually exclusive with --prepare-context and --process-response
                           (MCP sampling is single-turn per inference phase).
    --addl-cols            Add additional columns to the dictionary from the Summary Statistics.
  --addl-cols-list <list>  A comma-separated list of additional stats columns to add to the dictionary.
                           The columns must be present in the Summary Statistics.
                           If the columns are not present in the Summary Statistics or already in the
                           dictionary, they will be ignored.
                           These values are case-insensitive and automatically set the --addl-cols option to true.
                           "everything" can be used to add all 45 "available" statistics columns.
                           You can adjust the available columns with --stats-options.
                           "everything!" automatically sets --stats-options to compute "all" 51 supported stats.
                           The 6 addl cols are the mode/s & antimode/s stats with each having counts & occurrences.
                           "moar" gets you even moar stats, with detailed outliers info.
                           "moar!" gets you even moar with --advanced stats (Kurtosis, Gini Coefficient & Shannon Entropy)
                           [default: sort_order, sortiness, mean, median, mad, stddev, variance, cv]

                           TAG OPTIONS:
    --num-tags <n>         The maximum number of tags to infer when the --tags option is used.
                           Maximum allowed value is 50.
                           [default: 10]
    --tag-vocab <file>     The CSV file containing the tag vocabulary to use for inferring tags.
                           If no tag vocabulary file is provided, the model will use free-form tags.
                           Supports local files, remote URLs (http/https), CKAN resources (ckan://),
                           and dathere:// scheme. Remote resources are cached locally.
                           The CSV file must have two columns with headers: first column is the tag,
                           second column is the description. Note that qsvlite only supports local files.
    --cache-dir <dir>      The directory to use for caching downloaded tag vocabulary resources.
                           If the directory does not exist, qsv will attempt to create it.
                           If the QSV_CACHE_DIR envvar is set, it will be used instead.
                           [default: ~/.qsv-cache]
    --ckan-api <url>       The URL of the CKAN API to use for downloading tag vocabulary resources
                           with the "ckan://" scheme.
                           If the QSV_CKAN_API envvar is set, it will be used instead.
                           [default: https://data.dathere.com/api/3/action]
    --ckan-token <token>   The CKAN API token to use. Only required if downloading private resources.
                           If the QSV_CKAN_TOKEN envvar is set, it will be used instead.

                           STATS/FREQUENCY OPTIONS:
    --stats-options <arg>  Options for the stats command used to generate summary statistics.
                           If it starts with "file:" prefix, the statistics are read from the
                           specified CSV file instead of running the stats command.
                           e.g. "file:my_custom_stats.csv"
                           No stats cache is used or left beside the input when the
                           QSV_STATSCACHE_MODE environment variable is set to none.
                           In that mode, the input is copied to the temp directory if that
                           is on another file system, which needs as much free space there
                           as the input's size (or memory, if it is a RAM disk).
                           [default: --infer-dates --infer-boolean --mad --quartiles --percentiles --force --stats-jsonl]
    --freq-options <arg>   Options for the frequency command used to generate frequency distributions.
                           You can use this to exclude certain variable types from frequency analysis
                           (e.g., --select '!id,!uuid'), limit results differently per use case, or
                           control output format. If --limit is specified here, it takes precedence
                           over --enum-threshold.
                           If it starts with "file:" prefix, the frequency data is read from the
                           specified CSV file instead of running the frequency command.
                           e.g. "file:my_custom_frequency.csv"
                           A "file:"-backed CSV is assumed to use frequency's default "(NULL)"
                           null text; a custom --null-text in a file-supplied CSV is not
                           recognized when validating inferred date/datetime formats.
                           [default: --rank-strategy dense]
    --enum-threshold <n>   The threshold for compiling Enumerations with the frequency command
                           before bucketing other unique values into the "Other" category.
                           This is a convenience shortcut for --freq-options --limit <n>.
                           If --freq-options contains --limit, this flag is ignored.
                           [default: 10]

                           CUSTOM PROMPT OPTIONS:
    -p, --prompt <prompt>  Custom prompt to answer questions about the dataset.
                           The prompt will be answered based on the dataset's Summary Statistics,
                           Frequency data & Data Dictionary. If the prompt CANNOT be answered by looking
                           at these metadata, a SQL query will be generated to answer the question.
                           If the "polars" or the "QSV_DUCKDB_PATH" environment variable is set
                           & the `--sql-results` option is used, the SQL query will be automatically
                           executed and its results returned.
                           Otherwise, the SQL query will be returned along with the reasoning behind it.
                           If it starts with "file:" prefix, the prompt is read from the file specified.
                           e.g. "file:my_long_prompt.txt"
    --sql-results <file>   The file to save the SQL query results to.
                           Only valid if the --prompt option is used & the "polars" or the
                           "QSV_DUCKDB_PATH" environment variable is set.
                           If the SQL query executes successfully, the results will be saved with a
                           ".csv" extension. Otherwise, it will be saved with a ".sql" extension so
                           the user can inspect why it failed and modify it.
    --prompt-file <file>   The configurable TOML file containing prompts to use for inferencing.
                           If no file is provided, default prompts will be used.
                           The prompt file uses the MiniJinja template engine (https://docs.rs/minijinja)
                           See https://github.com/dathere/qsv/blob/master/resources/describegpt_defaults.toml
    --context-file <file>  Path to a file with additional context about the dataset - e.g.
                           variable/code labels, provenance & domain notes - injected into the
                           prompts as the {{ context }} MiniJinja variable. The file TYPE is
                           sniffed from its contents (not its extension). Supported types:
                           plain text, Markdown, CSV, Excel/ODS spreadsheets (extracted to CSV),
                           and PDF or image files (JPEG/PNG/WebP/GIF) sent to the LLM as a
                           multimodal attachment (needs a multimodal model & endpoint; max ~32 MB).
                           Word/PowerPoint (docx/pptx) are NOT supported - convert to PDF or text.
                           By default qsv injects this context into the USER message; custom prompt
                           file templates may reference {{ context }} anywhere to place it instead.
                           If the option is unset or the file is empty, {{ context }} renders as an
                           empty string and the prompts are unaffected. The file's contents are part
                           of the cache key, so editing it produces a fresh LLM call.
                           Name any column you ADDED to the source data (a lookup, join or
                           computed field) and how it was made. Otherwise its gaps read as
                           defects of the source: e.g. "County_FIPS and County_Name are not in
                           the source file; they were added by looking up each ZIP code, and a
                           blank means the ZIP had no match". With such a line, descriptions
                           call those blanks enrichment gaps rather than missing source data.
    --markdown-template <file>  TOML file with MiniJinja templates for Markdown output. The TOML
                           contains four wrapper templates - one per inference kind:
                           dictionary_md_template, description_md_template, tags_md_template
                           and custom_prompt_md_template - plus a dictionary_md_body_template
                           that drives the per-field dictionary table that fills the
                           dictionary wrapper's {{ llm_response }}.
                           All template fields are optional; any omitted field falls back to
                           the embedded default, so a minimal TOML can override just the
                           templates you want to change.
                           Custom MiniJinja filters (pipe_escape, br_replace, human_count,
                           dict_cell, humanize_examples) and template variables are documented
                           inline in the default TOML referenced below.
                           If no file is provided, built-in defaults are used (matching legacy output).
                           See https://github.com/dathere/qsv/blob/master/resources/describegpt_md_defaults.toml
    --sample-size <n>      The number of rows to randomly sample from the input file for the sample data.
                           Uses the INDEXED sampling method with the qsv sample command.
                           [default: 100]
    --fewshot-examples     By default, few-shot examples are NOT included in the LLM prompt when
                           generating SQL queries. When this option is set, few-shot examples in the default
                           prompt file are included.
                           Though this will increase the quality of the generated SQL, it comes at
                           a cost - increased LLM API call cost in terms of tokens and execution time.
                           See https://en.wikipedia.org/wiki/Prompt_engineering for more info.
    --session <name>       Enable stateful session mode for iterative SQL RAG refinement.
                           The session name is the file path of the markdown file where session messages
                           will be stored. When used with --prompt, subsequent queries in the same session
                           will refine the baseline SQL query. SQL query results (10-row sample) and errors
                           are automatically included in subsequent messages for context.
    --session-len <n>      Maximum number of recent messages to keep in session context before
                           summarizing older messages. Only used when --session is specified.
                           [default: 10]
    --no-score-sql         Disable scoresql validation of generated SQL queries before execution.
                           By default, when --prompt generates a SQL query and --sql-results is set,
                           the query is scored and iteratively improved if below threshold.
                           Builds without the scoresql command (e.g. qsvdp) never score queries,
                           so the scoring options have no effect there.
    --score-threshold <n>  Minimum scoresql score for a SQL query to be accepted.
                           Typical range is 0-100; values >100 will always trigger retries
                           and the below-threshold warning.
                           [default: 50]
    --score-max-retries <n>  Max LLM re-prompts to improve a low-scoring SQL query.
                           [default: 3]

                           LLM API OPTIONS:
    -u, --base-url <url>   The LLM API URL. Supports APIs & local LLMs compatible with
                           the OpenAI API specification. Some common base URLs:
                             OpenAI: https://api.openai.com/v1
                             Gemini: https://generativelanguage.googleapis.com/v1beta/openai
                             TogetherAI: https://api.together.ai/v1
                           Local LLMs:
                             Ollama: http://localhost:11434/v1
                             Jan: https://localhost:1337/v1
                             LM Studio: http://localhost:1234/v1
                             Rapid-MLX: http://localhost:8000/v1
                             dory2-metal: http://localhost:8427/v1
                           Precedence: explicit CLI flag > QSV_LLM_BASE_URL env var > prompt file
                           base_url > built-in default (http://localhost:1234/v1).
                           NOTE: no docopt default — the absence of an explicit flag is what
                           lets the env var and the prompt file actually take effect.
    -m, --model <model>    The model to use for inferencing. This model must be compatible with OpenAI API spec.
                           Works with both cloud LLM providers and local LLMs.
                           Tested open weights models include OpenAI's gpt-oss-20b and gpt-oss-120b;
                           Google's Gemma family of open models; and Mistral's Magistral reasoning models.
                           Precedence: explicit CLI flag > QSV_LLM_MODEL env var > prompt file model
                           > built-in default (google/gemma-4-26b-a4b). No docopt default — same
                           rationale as --base-url above.
    --language <lang>      The output language/dialect/tone to use for the response. (e.g., "Spanish", "French",
                           "Hindi", "Mandarin", "Italian", "Castilian", "Franglais", "Taglish", "Pig Latin",
                           "Valley Girl", "Pirate", "Shakespearean English", "Chavacano", "Gen Z", "Yoda", etc.)
                           If set to a string, that language/dialect is ALWAYS used for the response,
                           overriding auto-detection AND suppressing the recorded detection entirely,
                           so the detected_language fields are omitted. If set to a float (0.0 to 1.0),
                           it specifies a minimum confidence floor. If not set, inference mode applies
                           no confidence floor (see below) and chat mode uses 80%.

                             INFERENCE MODE (--dictionary, --description & --tags) DETECTION:
                             The dataset's content language is auto-detected locally (using whatlang,
                             not the LLM) from sampled values of its text columns. A language is only
                             adopted when the full sample AND each of 3 disjoint sub-samples agree on
                             it; otherwise the model's default language is used. Confidence is NOT the
                             gate - it measures the margin between the top two candidates, not whether
                             the text is in either - so a float here is only an ADDITIONAL floor that
                             can further reject, never accept.

                             CHAT MODE (--prompt) DETECTION:
                             The language of the prompt itself is auto-detected, gated on an 80%
                             confidence threshold (a prompt is free-flowing prose, whatlang's actual
                             design domain, so the sub-sample agreement test does not apply). If the
                             threshold is met, it will specify the detected language in its response.
                             Note that LLMs often detect the language independently, but will often respond
                             in the model's default language. This option is here to ensure responses are
                             in the detected language of the prompt.
    --tour-audience <text>  Also write an "x-qsv.tour" guided-tour narration for the qsv
                           viz smart Data Schematic into the generated dictionary, addressed
                           to the given audience (e.g. "Explain like I'm 10", "a board of
                           directors", "data journalists"). Only meaningful with --dictionary
                           when the format is jsonschema; ignored otherwise. The audience
                           shapes ONLY the tour prose - field labels & descriptions keep
                           their normal register. "qsv viz smart --dictionary infer" forwards
                           this flag automatically (defaulting to "Explain like I'm 10").
    --addl-props <json>    Additional model properties to pass to the LLM chat/completion API.
                           Various models support different properties beyond the standard ones.
                           For instance, gpt-oss-20b supports the "reasoning_effort" property.
                           e.g. to set the "reasoning_effort" property to "high" & "temperature"
                           to 0.5, use '{"reasoning_effort": "high", "temperature": 0.5}'
    -k, --api-key <key>    The API key to use. If set, takes precedence over the QSV_LLM_APIKEY envvar.
                           Required when the base URL is not localhost.
                           Set to NONE to suppress sending the API key.
    -t, --max-tokens <n>   Limits the number of generated tokens in the output.
                           Set to 0 to disable token limits.
                           If the --base-url is localhost, indicating a local LLM,
                           the default is automatically set to 0.
                           [default: 10000]
    --timeout <secs>       Timeout for completions in seconds. If 0, no timeout is used.
                           Defaults to 300 if not set. If the --base-url is localhost,
                           indicating a local LLM, the timeout is automatically disabled
                           unless you set --timeout (or the QSV_TIMEOUT envvar) explicitly.
    --user-agent <agent>   Specify custom user agent. It supports the following variables -
                           $QSV_VERSION, $QSV_TARGET, $QSV_BIN_NAME, $QSV_KIND and $QSV_COMMAND.
                           Try to follow the syntax here -
                           https://developer.mozilla.org/en-US/docs/Web/HTTP/Headers/User-Agent
  --export-prompt <file>   Export the default prompts to the specified file that
                           can be used with the --prompt-file option.
                           The file will be saved with a .toml extension.
                           If the file already exists, it will be overwritten.
                           It will exit after exporting the prompts.

                           CACHING OPTIONS:
    --no-cache             Disable default disk cache.
  --disk-cache-dir <dir>   The directory to store the disk cache. Note that if the directory does not exist,
                           it will be created. If the directory exists, it will be used as is, and will not
                           be flushed. This option allows you to maintain several disk caches for different
                           describegpt jobs (e.g. one for a data portal, another for internal data exchange).
                           [default: ~/.qsv-cache/describegpt]
    --redis-cache          Use Redis instead of the default disk cache to cache LLM completions.
                           It connects to "redis://127.0.0.1:6379/3" by default, with a connection pool
                           size of 20, with a TTL of 28 days, and cache hits NOT refreshing an existing
                           cached value's TTL.
                           This option automatically disables the disk cache.
    --fresh                Send a fresh request to the LLM API, refreshing a cached response if it exists.
                           When a --prompt SQL query fails, you can also use this option to request the
                           LLM to generate a new SQL query.
    --forget               Remove the cached LLM answers of the selected phases (all
                           phases when none is selected) and then exit, without calling
                           the LLM. Pass the other options of the run whose answers
                           you are forgetting (model, language, tag options and so on),
                           since they are part of the cache key. A short model name
                           (e.g. gpt-oss-20b) is completed from the LLM server's model
                           list, as a run completes it; when the server cannot be
                           reached, the name is used as given, so pass the full one.
                           A Description, Tags or Prompt answer cached with a
                           dictionary is found only while that dictionary's answer is
                           still cached.
    --flush-cache          Flush the current cache entries on startup.
                           WARNING: This operation is irreversible.

                           MCP SAMPLING OPTIONS:
    --prepare-context      Output the prompt context as JSON to stdout without calling the LLM.
                           JSON includes system/user prompts, cache state, and analysis results
                           for each inference phase. Useful for inspecting prompts or piping to
                           custom LLM integrations. Used by the MCP server for sampling mode.
    --process-response     Process LLM responses provided as JSON via stdin. Takes the output
                           format from --prepare-context with LLM responses filled in, and
                           produces the final output (dictionary, description, tags, or prompt
                           results). Used by the MCP server for sampling mode.

Common options:
    -h, --help             Display this message
    --format <format>      Output format: Markdown, TSV, JSON, TOON, JSONSchema, SemanticMd, or OKF.
                           TOON is a compact, human-readable encoding of the JSON data model for LLM prompts.
                           Output conforms to the latest TOON v4 spec.
                           See https://toonformat.dev/ & https://toonformat.dev/guide/whats-new-in-v4.html
                           JSONSchema emits the Data Dictionary as a JSON Schema (draft 2020-12)
                           document, enriched with LLM-inferred Label, Description and Content Type
                           (the latter only when the infer-content-type flag is set). qsv- and LLM-
                           specific metadata not modeled by the JSON Schema spec (cardinality,
                           null_count, weighted example counts, content_type, null_values,
                           null_candidates, addl stats columns)
                           is preserved via a single x-qsv annotation object per property; unknown
                           keywords are ignored by validators per the 2020-12 spec.
                           The JSONSchema format requires the dictionary inference phase
                           (the dictionary or all flag). The description inference, when also run,
                           becomes the schema's top-level description; tags, when also run, are
                           embedded at x-qsv.tags. The prompt inference is not supported.
                           SemanticMd emits the Data Dictionary as a Semantic Markdown document
                           (https://semanticmd.org/) - human-readable markdown with light,
                           agent-parseable conventions that a companion converter turns into JSON.
                           It enriches each column with a catalog-wide Concept ID (for cross-dataset
                           join discovery), an analytical Role (dimension/measure/identifier/timestamp),
                           join keys & cardinality, data-quality flags, and a richer per-column
                           statistics block; it also emits a dataset grain and a temporal/spatial
                           envelope.
                           To populate Concept/Role/grain, SemanticMd implies --infer-content-type.
                           Like JSONSchema, it requires the dictionary inference phase (the
                           dictionary or all flag). The description inference, when also run, becomes
                           the '# Dataset' description; tags, when also run, are embedded in the
                           document frontmatter. The prompt inference is not supported.
                           OKF emits the Data Dictionary as an Open Knowledge Format document
                           (https://github.com/GoogleCloudPlatform/knowledge-catalog/tree/main/okf) -
                           a leaner, vendor-neutral plain-markdown-plus-YAML-frontmatter format. It
                           emits frontmatter (type/title/description/resource/timestamp/tags) and a
                           Schema section with a Column/Type/Content Type/Description/Enumeration
                           table. The type frontmatter key is set via the okf-type flag (default
                           "CSV Table"); ds-source maps to resource and ds-updated maps to timestamp.
                           Like SemanticMd, OKF implies infer-content-type, requires the dictionary
                           inference phase (the dictionary or all flag), folds the description
                           inference into the body prose and a single-sentence frontmatter
                           description, and embeds tags in the frontmatter. The prompt inference is
                           not supported.
                           [default: Markdown]
    --allow-extra-cols     When the format is JSONSchema, emit additionalProperties as true at the
                           schema root (default is false, strict). Only meaningful with the
                           JSONSchema format; ignored otherwise.
    --strict-dates         When the format is JSONSchema, emit format date or date-time for
                           columns that stats infers as Date or DateTime. Off by default because
                           qsv's --infer-dates is permissive (accepts strings like
                           "June 27, 1968") and JSON Schema's date formats require RFC 3339, so
                           the validate roundtrip would otherwise fail. Set this only when your
                           source columns are guaranteed to be RFC 3339 full-date / date-time.
                           Mirrors the same flag on the schema command.
    --ds-source <text>     For the SemanticMd & OKF formats only: the dataset source/provenance
                           recorded in the document frontmatter (e.g. a source URL or publisher).
                           For OKF this populates the `resource` key. Optional; the frontmatter key
                           is omitted when unset. Ignored by other formats.
    --ds-updated <text>    For the SemanticMd & OKF formats only: the dataset's last-updated date
                           recorded in the document frontmatter. For OKF this populates the
                           `timestamp` key. Optional. Ignored by other formats.
    --ds-license <text>    For the SemanticMd format only: the dataset license recorded in the
                           document frontmatter. Optional. Ignored by other formats.
    --okf-type <text>      For the OKF format only: the value of the required `type` frontmatter key
                           (e.g. "CSV Table", "BigQuery Table"). Optional; defaults to "CSV Table".
                           Ignored by other formats.
    -o, --output <file>    Write output to <file> instead of stdout. If --format is set to TSV,
                           separate files will be created for each prompt type with the pattern
                           {filestem}.{kind}.tsv (e.g., output.dictionary.tsv, output.tags.tsv).
    -q, --quiet            Do not print status messages to stderr.
"#;

use std::{
    env, fmt, fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        LazyLock, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use cached::{ConcurrentCached, RedbCache, RedisCache, Return, macros::concurrent_cached};
use foldhash::{HashMap, HashMapExt, HashSet};
use indexmap::IndexSet;
use minijinja::{Environment, context, syntax::SyntaxConfig, value::Serde};
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;
use strum_macros::{Display, EnumString};
use toml;
use toon_format::{EncodeOptions, encode};
#[cfg(feature = "whatlang")]
use whatlang::detect;

use crate::{
    CliError, CliResult,
    config::Config,
    llmutil, regex_oncelock, util,
    util::{QUIET_FLAG, print_status, process_input, run_qsv_cmd},
};
#[cfg(feature = "feature_capable")]
use crate::{lookup, lookup::LookupTableOptions};

pub(crate) mod dictionary;
mod duckdb_sql;
mod formatters;
mod session;

use dictionary::{
    combine_dictionary_entries, combine_dictionary_entries_with_baseline,
    generate_code_based_dictionary, parse_frequency_csv, parse_llm_dictionary_response,
    parse_llm_dictionary_response_quiet, parse_stats_csv,
};
use duckdb_sql::{
    build_score_refinement_prompt, extract_sql_sample, handle_sql_error, input_table_ref,
    restore_table_placeholder, run_duckdb_query, score_sql_query, should_use_duckdb,
    to_scoring_sql, unquote_table_placeholder,
};
use session::{
    SessionMessage, SessionState, apply_sliding_window, check_message_relevance, load_session,
    normalize_session_path, save_session, track_sql_error_in_session,
    update_session_after_sql_success,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, EnumString, Display)]
#[strum(ascii_case_insensitive)]
enum PromptType {
    Dictionary,
    DictionaryRefine,
    Description,
    Tags,
    Prompt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AttributionFormat {
    Markdown,
    SqlComment,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OutputFormat {
    Markdown,
    Tsv,
    Json,
    Toon,
    JsonSchema,
    SemanticMd,
    Okf,
}
#[derive(Debug, Deserialize)]
struct Args {
    arg_input:               Option<String>,
    flag_dictionary:         bool,
    flag_description:        bool,
    flag_tags:               bool,
    flag_all:                bool,
    flag_num_tags:           u16,
    flag_tag_vocab:          Option<String>,
    #[allow(dead_code)]
    flag_cache_dir:          String,
    #[allow(dead_code)]
    flag_ckan_api:           String,
    #[allow(dead_code)]
    flag_ckan_token:         Option<String>,
    flag_stats_options:      String,
    flag_freq_options:       String,
    flag_enum_threshold:     usize,
    flag_num_examples:       u16,
    flag_truncate_str:       usize,
    flag_prompt:             Option<String>,
    flag_sql_results:        Option<String>,
    flag_prompt_file:        Option<String>,
    flag_context_file:       Option<String>,
    flag_markdown_template:  Option<String>,
    flag_sample_size:        u16,
    flag_fewshot_examples:   bool,
    flag_base_url:           Option<String>,
    flag_model:              Option<String>,
    flag_language:           Option<String>,
    flag_tour_audience:      Option<String>,
    flag_addl_props:         Option<String>,
    flag_api_key:            Option<String>,
    flag_max_tokens:         u32,
    flag_timeout:            Option<u16>,
    flag_user_agent:         Option<String>,
    flag_export_prompt:      Option<String>,
    flag_no_cache:           bool,
    flag_disk_cache_dir:     Option<String>,
    flag_redis_cache:        bool,
    flag_fresh:              bool,
    flag_forget:             bool,
    flag_flush_cache:        bool,
    flag_prepare_context:    bool,
    flag_process_response:   bool,
    flag_format:             Option<String>,
    flag_allow_extra_cols:   bool,
    flag_strict_dates:       bool,
    flag_output:             Option<String>,
    flag_quiet:              bool,
    flag_addl_cols:          bool,
    flag_addl_cols_list:     Option<String>,
    flag_infer_content_type: bool,
    flag_infer_null_values:  bool,
    flag_two_pass:           bool,
    flag_session:            Option<String>,
    flag_session_len:        usize,
    flag_no_score_sql:       bool,
    flag_score_threshold:    u32,
    flag_score_max_retries:  u32,
    flag_ds_source:          Option<String>,
    flag_ds_updated:         Option<String>,
    flag_ds_license:         Option<String>,
    flag_okf_type:           Option<String>,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct PromptFile {
    name:                     String,
    description:              String,
    author:                   String,
    version:                  String,
    tokens:                   u32,
    system_prompt:            String,
    dictionary_prompt:        String,
    /// Refine-pass prompt template for `--two-pass`. Added in a later qsv version after
    /// existing user `--prompt-file` TOMLs were already in the wild — make it optional via
    /// `#[serde(default)]` so those TOMLs keep parsing. When the field is absent, the
    /// built-in default (mirroring `resources/describegpt_defaults.toml`) is used.
    #[serde(default = "default_dictionary_refine_prompt")]
    dictionary_refine_prompt: String,
    description_prompt:       String,
    tags_prompt:              String,
    prompt:                   String,
    format:                   String,
    language:                 String,
    base_url:                 String,
    model:                    String,
    timeout:                  u32,
    custom_prompt_guidance:   String,
    duckdb_sql_guidance:      String,
    polars_sql_guidance:      String,
    dd_fewshot_examples:      String, //DuckDB few-shot examples
    p_fewshot_examples:       String, //Polars SQL few-shot examples
}

#[derive(Debug, Deserialize)]
struct MarkdownTemplateFile {
    // Metadata fields are deserialized for round-tripping but never read by code.
    // (No `#[serde(default)]` needed here — the embedded default TOML always supplies them,
    //  and user overrides go through `MarkdownTemplateOverride` which IS optional.)
    #[allow(dead_code)]
    name: String,
    #[allow(dead_code)]
    description: String,
    #[allow(dead_code)]
    author: String,
    #[allow(dead_code)]
    version: String,
    dictionary_md_body_template: String,
    dictionary_md_template: String,
    description_md_template: String,
    tags_md_template: String,
    custom_prompt_md_template: String,
    semanticmd_md_body_template: String,
    okf_md_body_template: String,
}

/// User-supplied `--markdown-template` overrides. Every field is optional so a user can
/// drop in a TOML containing just the one template they want to change — the rest fall
/// back to the embedded defaults. Errors only surface for genuinely malformed TOML or
/// fields whose declared type doesn't match (e.g. a number where a string is expected).
#[derive(Debug, Default, Deserialize)]
struct MarkdownTemplateOverride {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    author: Option<String>,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    dictionary_md_body_template: Option<String>,
    #[serde(default)]
    dictionary_md_template: Option<String>,
    #[serde(default)]
    description_md_template: Option<String>,
    #[serde(default)]
    tags_md_template: Option<String>,
    #[serde(default)]
    custom_prompt_md_template: Option<String>,
    #[serde(default)]
    semanticmd_md_body_template: Option<String>,
    #[serde(default)]
    okf_md_body_template: Option<String>,
}

impl MarkdownTemplateOverride {
    /// Per-field overlay: any `Some` field replaces the corresponding `base` field;
    /// `None` keeps the base (embedded default) value.
    fn apply_to(self, base: MarkdownTemplateFile) -> MarkdownTemplateFile {
        MarkdownTemplateFile {
            name: self.name.unwrap_or(base.name),
            description: self.description.unwrap_or(base.description),
            author: self.author.unwrap_or(base.author),
            version: self.version.unwrap_or(base.version),
            dictionary_md_body_template: self
                .dictionary_md_body_template
                .unwrap_or(base.dictionary_md_body_template),
            dictionary_md_template: self
                .dictionary_md_template
                .unwrap_or(base.dictionary_md_template),
            description_md_template: self
                .description_md_template
                .unwrap_or(base.description_md_template),
            tags_md_template: self.tags_md_template.unwrap_or(base.tags_md_template),
            custom_prompt_md_template: self
                .custom_prompt_md_template
                .unwrap_or(base.custom_prompt_md_template),
            semanticmd_md_body_template: self
                .semanticmd_md_body_template
                .unwrap_or(base.semanticmd_md_body_template),
            okf_md_body_template: self
                .okf_md_body_template
                .unwrap_or(base.okf_md_body_template),
        }
    }
}

// The base_url / model values these constants represent are also baked
// into the bundled default prompt file (resources/describegpt_defaults.toml).
// At runtime, the effective URL/model is resolved by `get_prompt_file`
// with CLI > env > prompt_file precedence — and the prompt_file's own
// fields fall back to these constants via the bundled TOML when no
// custom --prompt-file is given. The constants are therefore not used
// as direct runtime fallbacks; they're kept here for tests that build
// an `Args` struct manually and need a sensible default to plug in.
//
// Crucially, neither --base-url nor --model carries a docopt
// `[default: ...]` — that would make flag_base_url/flag_model always
// Some and erase the "user passed nothing" signal `get_prompt_file`'s
// precedence depends on (codex review job 2363).
#[allow(dead_code)]
const DEFAULT_BASE_URL: &str = "http://localhost:1234/v1";
#[allow(dead_code)]
const DEFAULT_MODEL: &str = "openai/gpt-oss-20b";
const LLM_APIKEY_ERROR: &str = r#"Error: Neither QSV_LLM_BASE_URL nor QSV_LLM_APIKEY environment variables are set.
Either set `--base-url` to an address with "localhost" in it (indicating a local LLM), or set `--api-key`.
If your Local LLM is not running on localhost, set QSV_LLM_APIKEY or `--api-key` to NONE.

Note that this command uses LLMs for inferencing and is therefore prone to inaccurate information being produced.
Verify output results before using them."#;

const INPUT_TABLE_NAME: &str = "{INPUT_TABLE_NAME}";

// 80% default confidence threshold for --prompt CHAT MODE language detection ONLY.
// Dataset-content detection deliberately has NO default confidence floor - it is gated on
// cross-chunk agreement instead (see `detect_language_in_text`).
#[cfg(feature = "whatlang")]
const DEFAULT_LANGDETECTION_THRESHOLD: f64 = 0.8;

/// Minimum characters for any text to be worth language-detecting. Shared by the full-sample
/// guard, the per-chunk agreement guard, and `build_language_detection_sample`.
#[cfg(feature = "whatlang")]
const MIN_SAMPLE_CHARS: usize = 10;

/// Disjoint chunks the detection sample is split into for the agreement gate. 3 is the
/// smallest ODD count that yields a majority; it is deliberately NOT tuned against any
/// dataset corpus.
#[cfg(feature = "whatlang")]
const LANGDETECT_CHUNKS: usize = 3;
static DETECTED_LANGUAGE: OnceLock<String> = OnceLock::new();
static DETECTED_LANGUAGE_CONFIDENCE: OnceLock<f64> = OnceLock::new();

static DUCKDB_PATH: OnceLock<String> = OnceLock::new();
static SAMPLE_FILE: OnceLock<String> = OnceLock::new();

static DATA_DICTIONARY_JSON: OnceLock<String> = OnceLock::new();

/// Dataset-content language detection result for --dictionary output, as
/// (English name, ISO 639-3 code, confidence). `Some(None)` = detection ran but the sample's
/// chunks did not agree on a language; unset = never ran (whatlang feature absent, a
/// non-dictionary invocation, or an explicit `--language` suppressed it). Deliberately
/// separate from `DETECTED_LANGUAGE`/`_CONFIDENCE` above, which are first-set-wins and feed
/// the --prompt attribution display.
static DATASET_LANGUAGE: OnceLock<Option<(String, String, f64)>> = OnceLock::new();

/// True only when the output language was set FROM dataset-content detection, as opposed to
/// an explicit `--language`. Detection is SKIPPED entirely under an explicit `--language`
/// (see `detect_dataset_language`), so `DATASET_LANGUAGE` being set now implies detection;
/// this flag is retained as a defensive discriminator for the attribution display.
static LANGUAGE_FROM_DETECTION: AtomicBool = AtomicBool::new(false);

/// Maximum `--context-file` size (bytes) accepted. Mirrors the OpenAI ~32 MB per-request
/// file-content ceiling for multimodal inputs; larger files are rejected with guidance.
const CONTEXT_FILE_MAX_BYTES: u64 = 32 * 1024 * 1024;

// Office/spreadsheet MIME types recognized at the `--context-file` read site. Spreadsheets
// are extracted to CSV text locally (calamine); Word/PowerPoint are rejected (no Chat
// Completions ingestion path) with guidance to convert to PDF or text first.
const XLSX_MIME: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
const XLS_MIME: &str = "application/vnd.ms-excel";
const ODS_MIME: &str = "application/vnd.oasis.opendocument.spreadsheet";
const DOCX_MIME: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
const PPTX_MIME: &str = "application/vnd.openxmlformats-officedocument.presentationml.presentation";
const DOC_MIME: &str = "application/msword";
const PPT_MIME: &str = "application/vnd.ms-powerpoint";

/// A classified `--context-file` payload, produced once by `load_context_file` and consumed
/// when building prompts. Text payloads (plain text / markdown / CSV, plus spreadsheets
/// extracted to CSV) are injected as framed text into the user turn; binary payloads (PDF /
/// images) ride as a base64 Chat Completions content block in that same user turn.
#[derive(Clone, Debug)]
enum ContextFile {
    /// UTF-8 text contents (text/markdown/CSV, or a spreadsheet extracted to CSV).
    Text(String),
    /// A base64-encoded binary attachment (PDF or image) sent as a content block.
    Attachment {
        mime:     String,
        filename: String,
        b64:      String,
        kind:     AttachmentKind,
    },
}

/// How a binary `--context-file` attachment is encoded as a Chat Completions content block.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum AttachmentKind {
    /// Sent as an `image_url` data-URL block (JPEG/PNG/WebP/GIF).
    Image,
    /// Sent as a `file` block with base64 `file_data` (PDF).
    File,
}

impl ContextFile {
    /// The text shown to the LLM as `{{ context }}` and in the appended ADDITIONAL CONTEXT
    /// block. Text payloads return their contents; attachments return a short marker (the
    /// actual bytes ride in a separate content block built by `build_inference_messages`).
    fn context_text(&self) -> String {
        match self {
            ContextFile::Text(s) => s.clone(),
            ContextFile::Attachment {
                filename,
                mime,
                kind,
                ..
            } => {
                let what = match kind {
                    AttachmentKind::Image => "image",
                    AttachmentKind::File => "document",
                };
                format!(
                    "[Attached {what}: {filename} ({mime}) - provided as an attached {what} in \
                     this message. Use its contents as additional context.]"
                )
            },
        }
    }
}

/// The classified `--context-file`, loaded once in `run()` before any prompt is built and
/// reused across every inference phase (so the file is read and base64-encoded only once).
/// `Some(None)` / unset both mean "no context". Mirrors the `SAMPLE_FILE` /
/// `DATA_DICTIONARY_JSON` one-shot globals so the payload need not be threaded through every
/// `get_prompt` / `build_inference_messages` call site.
static CONTEXT_FILE: OnceLock<Option<ContextFile>> = OnceLock::new();

/// First-pass Data Dictionary JSON, used as `{{ first_pass_dictionary }}` context only when
/// rendering `PromptType::DictionaryRefine` during a `--two-pass` run. Cleared (set to `None`)
/// otherwise. `RwLock<Option<String>>` rather than `OnceLock` because the slot is
/// per-invocation: it gets populated before the refine prompt is rendered and reset on the
/// next first pass, so multiple in-process runs (and the test harness) need to overwrite it.
/// `DATA_DICTIONARY_JSON` (the `{{ dictionary }}` ctx var read by description / tags / prompt
/// phases) is populated separately, from the REFINED dictionary, only after the refine pass
/// succeeds — so downstream phases always see the better dictionary.
static FIRST_PASS_DICT_JSON: std::sync::RwLock<Option<String>> = std::sync::RwLock::new(None);

/// RAII guard that clears `FIRST_PASS_DICT_JSON` on drop. Built via `seed()` which sets the
/// slot and returns the guard; the slot is cleared when the guard goes out of scope, whether
/// the caller returns `Ok` or short-circuits with `?` on an error from the refine LLM call.
/// Without this guard, an error path between the manual seed and manual clear in
/// `run_dictionary_phase` would leave the slot populated for the rest of the process
/// lifetime — fine for a one-shot CLI run, but a leak in the documented test-harness /
/// repeated-invocation case where a subsequent first pass would briefly see stale data
/// before overwriting it.
struct FirstPassDictGuard;

impl FirstPassDictGuard {
    /// Seed `FIRST_PASS_DICT_JSON` with the given JSON string and return a guard that
    /// clears the slot on drop. Panics if the lock is poisoned, matching the write side
    /// in `get_prompt` — a poisoned lock means a panic already broke an invariant somewhere
    /// and silently continuing would mask the problem.
    fn seed(json: String) -> Self {
        let mut guard = FIRST_PASS_DICT_JSON
            .write()
            .expect("FIRST_PASS_DICT_JSON write-lock poisoned");
        *guard = Some(json);
        Self
    }
}

impl Drop for FirstPassDictGuard {
    fn drop(&mut self) {
        // Best-effort clear on drop. If the lock is poisoned (a panic broke an invariant
        // somewhere else), there's nothing useful to do from a Drop — panicking during
        // unwind would abort the process. The next `seed()` call (or the test-only direct
        // write) will overwrite the slot anyway.
        if let Ok(mut guard) = FIRST_PASS_DICT_JSON.write() {
            *guard = None;
        }
    }
}

#[cfg(feature = "feature_capable")]
static TAG_VOCAB_CACHE_DIR: OnceLock<String> = OnceLock::new();
#[cfg(feature = "feature_capable")]
static TAG_VOCAB_CKAN_API: OnceLock<String> = OnceLock::new();
#[cfg(feature = "feature_capable")]
static TAG_VOCAB_CKAN_TOKEN: OnceLock<Option<String>> = OnceLock::new();

#[allow(dead_code)]
#[derive(Default, Serialize, Deserialize, Clone, PartialEq, Eq, Hash)]
struct TokenUsage {
    prompt:     u64,
    completion: u64,
    total:      u64,
    elapsed:    u64,
}

impl TokenUsage {
    /// Completion tokens per second, rounded to 2 decimals.
    /// Returns 0.0 when `elapsed` is 0 to avoid division by zero.
    fn completion_tps(&self) -> f64 {
        if self.elapsed == 0 {
            0.0
        } else {
            ((self.completion as f64 * 1000.0 / self.elapsed as f64) * 100.0).round() / 100.0
        }
    }
}

// Custom Debug so the user-visible `## TOKEN USAGE` line includes a computed
// completion_tps (completion tokens/sec). The struct stores only integer fields
// (preserving Serialize/Eq/Hash and the disk/Redis cache format); tps is derived
// on the fly. elapsed is in milliseconds. See issue #4051.
impl fmt::Debug for TokenUsage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "TokenUsage {{ prompt: {}, completion: {}, total: {}, elapsed: {}, completion_tps: \
             {:.2} }}",
            self.prompt,
            self.completion,
            self.total,
            self.elapsed,
            self.completion_tps()
        )
    }
}

#[derive(Debug, Default, PartialEq, Eq, Clone)]
pub enum CacheType {
    #[default]
    None,
    Disk,
    Redis,
    Fresh, // Forces fresh API call but still updates cache
}

#[derive(Debug, Default, Serialize, Deserialize, Clone, PartialEq, Eq, Hash)]
struct CompletionResponse {
    response:    String,
    reasoning:   String,
    token_usage: TokenUsage,
}

#[derive(Debug, Default, Serialize, Deserialize, Clone, PartialEq, Eq, Hash)]
struct AnalysisResults {
    stats:     String,
    frequency: String,
    headers:   String,
    file_hash: String,
    delimiter: char,
}

/// JSON interchange format for --prepare-context output.
/// Contains all prompts and cache state for each inference phase.
#[derive(Debug, Serialize, Deserialize)]
struct PrepareContextOutput {
    phases:           Vec<PhaseContext>,
    analysis_results: AnalysisResults,
    model:            String,
    max_tokens:       u32,
}

/// Context for a single inference phase (dictionary, description, tags, or prompt).
#[derive(Debug, Serialize, Deserialize)]
struct PhaseContext {
    kind:            String,
    system_prompt:   String,
    user_prompt:     String,
    max_tokens:      u32,
    cache_key:       String,
    cached_response: Option<CompletionResponse>,
}

/// JSON interchange format for --process-response input (read from stdin).
/// Contains LLM responses for each phase that needed inference.
#[derive(Debug, Serialize, Deserialize)]
struct ProcessResponseInput {
    phases:           Vec<PhaseResponse>,
    analysis_results: AnalysisResults,
    model:            String,
}

/// Response for a single inference phase from the MCP server.
#[derive(Debug, Serialize, Deserialize)]
struct PhaseResponse {
    kind:        String,
    response:    String,
    reasoning:   String,
    token_usage: TokenUsage,
}

// environment variables
static QSV_REDIS_CONNSTR_ENV: &str = "QSV_DG_REDIS_CONNSTR";
static QSV_REDIS_MAX_POOL_SIZE_ENV: &str = "QSV_REDIS_MAX_POOL_SIZE";
static QSV_REDIS_TTL_SECS_ENV: &str = "QSV_REDIS_TTL_SECS";
static QSV_REDIS_TTL_REFRESH_ENV: &str = "QSV_REDIS_TTL_REFRESH";
static QSV_DUCKDB_PATH_ENV: &str = "QSV_DUCKDB_PATH";

// Shared regex for matching read_csv_auto function calls
static READ_CSV_AUTO_REGEX: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    // a `)` inside a quoted argument (`'data(1).csv'`) doesn't end the call
    regex::Regex::new(r#"(?i)\bread_csv_auto\s*\((?:'[^']*'|"[^"]*"|[^)'"])*\)"#)
        .expect("Invalid regex pattern")
});

static DEFAULT_REDIS_CONN_STRING: OnceLock<String> = OnceLock::new();
static DEFAULT_REDIS_TTL_SECS: u64 = 60 * 60 * 24 * 28; // 28 days in seconds
static DEFAULT_REDIS_POOL_SIZE: u32 = 20;

// disk cache TTL is also 28 days by default
static DEFAULT_DISKCACHE_TTL_SECS: u64 = 60 * 60 * 24 * 28;

static DISKCACHE_DIR: OnceLock<String> = OnceLock::new();
static REDISCONFIG: OnceLock<RedisConfig> = OnceLock::new();
static DISKCACHECONFIG: OnceLock<DiskCacheConfig> = OnceLock::new();

#[derive(Debug)]
struct RedisConfig {
    conn_str:      String,
    max_pool_size: u32,
    ttl_secs:      Duration,
    ttl_refresh:   bool,
}
impl RedisConfig {
    fn new() -> RedisConfig {
        Self {
            conn_str:      std::env::var(QSV_REDIS_CONNSTR_ENV)
                .unwrap_or_else(|_| DEFAULT_REDIS_CONN_STRING.get().unwrap().to_string()),
            max_pool_size: std::env::var(QSV_REDIS_MAX_POOL_SIZE_ENV)
                .unwrap_or_else(|_| DEFAULT_REDIS_POOL_SIZE.to_string())
                .parse()
                .unwrap_or(DEFAULT_REDIS_POOL_SIZE),
            ttl_secs:      Duration::from_secs(
                std::env::var(QSV_REDIS_TTL_SECS_ENV)
                    .unwrap_or_else(|_| DEFAULT_REDIS_TTL_SECS.to_string())
                    .parse()
                    .unwrap_or(DEFAULT_REDIS_TTL_SECS),
            ),
            ttl_refresh:   util::get_envvar_flag(QSV_REDIS_TTL_REFRESH_ENV),
        }
    }
}

#[derive(Debug)]
struct DiskCacheConfig {
    ttl_secs:    Duration,
    ttl_refresh: bool,
}
impl DiskCacheConfig {
    fn new() -> DiskCacheConfig {
        Self {
            ttl_secs:    Duration::from_secs(
                std::env::var("QSV_DISKCACHE_TTL_SECS")
                    .unwrap_or_else(|_| DEFAULT_DISKCACHE_TTL_SECS.to_string())
                    .parse()
                    .unwrap_or(DEFAULT_DISKCACHE_TTL_SECS),
            ),
            ttl_refresh: util::get_envvar_flag("QSV_DISKCACHE_TTL_REFRESH"),
        }
    }
}

static FILE_HASH: OnceLock<String> = OnceLock::new();
// NOTE: PROMPT_FILE and MD_TEMPLATE_FILE are process-wide singletons whose content is derived
// from `args.flag_prompt_file` / `args.flag_markdown_template`. In the CLI process this is a
// non-issue (there is exactly one Args). In the test binary the FIRST test to call
// `get_prompt_file` / `get_md_template_file` pins the value for the rest of the binary, so any
// future test that exercises a CUSTOM template must run in its own process (e.g. via
// `#[test_with::process]` or by running with `--test-threads=1` *and* a separate test binary)
// or refactor the loaders to thread the parsed templates through call sites instead of caching.
static PROMPT_FILE: OnceLock<PromptFile> = OnceLock::new();
static MD_TEMPLATE_FILE: OnceLock<MarkdownTemplateFile> = OnceLock::new();
static PROMPT_VALIDITY_FLAGS: std::sync::LazyLock<std::sync::Mutex<HashMap<String, String>>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(HashMap::new()));

/// Detect language from prompt text using whatlang
/// Returns the detected language name if confidence >= threshold, otherwise None
/// Default threshold is 0.8 (80%)
#[cfg(feature = "whatlang")]
fn detect_language_from_prompt(prompt: &str, threshold: f64) -> Option<String> {
    let lang_info = detect(prompt)?;
    let detected_lang = lang_info.lang().eng_name();
    let lang_confidence = lang_info.confidence();

    // We only care about capturing the first detected language and confidence;
    // ignore errors if they were already set by a previous call.
    let _ = DETECTED_LANGUAGE.set(detected_lang.to_string());
    let _ = DETECTED_LANGUAGE_CONFIDENCE.set(lang_confidence);

    (lang_confidence >= threshold).then(|| detected_lang.to_string())
}

/// Build the text sample used for dataset-content language detection from the
/// already-gathered analysis results (zero extra I/O): the top frequent values of
/// String-typed columns (skipping frequency aggregation bucket rows — rank == 0.0,
/// i.e. "Other…"/NULL/`<ALL_UNIQUE>` buckets), plus each String column's min/max values
/// from stats. The stats min/max matter because high-cardinality free-text columns —
/// exactly where language detection is most useful — collapse to an `<ALL_UNIQUE>`
/// bucket in frequency output and would otherwise contribute nothing. Falls back to
/// the headers when the collected text is trivially short (e.g. an all-numeric
/// dataset) or when parsing fails (detection is best-effort; errors are never
/// propagated). Each distinct value is included once.
#[cfg(feature = "whatlang")]
fn build_language_detection_sample(analysis_results: &AnalysisResults) -> String {
    const MAX_SAMPLE_BYTES: usize = 8_192;

    // Retained deliberately. Bare column names will essentially never survive the 3-chunk
    // agreement gate in `detect_language_in_text`, so this fallback is now effectively dead
    // AS A DETECTION SOURCE - which is correct: headers were never evidence of the CONTENT's
    // language. It still gives the caller a non-empty string rather than "".
    let header_fallback = || {
        analysis_results
            .headers
            .replace(analysis_results.delimiter, " ")
    };

    let Ok((stats_records, _)) = parse_stats_csv(&analysis_results.stats) else {
        return header_fallback();
    };
    let Ok(freq_records) = parse_frequency_csv(&analysis_results.frequency) else {
        return header_fallback();
    };

    let string_fields: HashSet<&str> = stats_records
        .iter()
        .filter(|r| r.r#type == "String")
        .map(|r| r.field.as_str())
        .collect();

    let mut sample = String::with_capacity(4_096);
    // Each distinct value contributes once. The detector's only safeguard is
    // that disjoint chunks of the sample AGREE, and repeated text defeats it:
    // a column holding just "Central Park" (frequency entry + stats min +
    // max) made three identical chunks that trivially agreed - on Spanish.
    let mut seen: HashSet<String> = HashSet::default();
    let mut push_value = |value: &str| {
        if sample.len() >= MAX_SAMPLE_BYTES
            || value.is_empty()
            || !seen.insert(value.trim().to_string())
        {
            return;
        }
        if !sample.is_empty() {
            sample.push(' ');
        }
        // Enforce the byte budget while appending: a single oversized value must not
        // blow past the cap, and truncation must land on a UTF-8 char boundary.
        let remaining = MAX_SAMPLE_BYTES.saturating_sub(sample.len());
        if value.len() <= remaining {
            sample.push_str(value);
        } else {
            let mut end = remaining;
            while end > 0 && !value.is_char_boundary(end) {
                end -= 1;
            }
            sample.push_str(&value[..end]);
        }
    };

    for record in &freq_records {
        if record.rank == 0.0 || !string_fields.contains(record.field.as_str()) {
            continue;
        }
        push_value(&record.value);
    }
    for record in &stats_records {
        if record.r#type == "String" {
            push_value(&record.min);
            push_value(&record.max);
        }
    }

    if sample.chars().count() < MIN_SAMPLE_CHARS {
        return header_fallback();
    }
    sample
}

/// Letters that are part of a word: alphabetic characters in runs of at least two. `n12` and
/// `A7` contribute none, while a sentence in a script written without spaces (Japanese,
/// Chinese, Thai) is one long run and counts in full.
#[cfg(feature = "whatlang")]
fn word_letters(text: &str) -> usize {
    let (mut total, mut run) = (0, 0);
    for c in text.chars() {
        if c.is_alphabetic() {
            run += 1;
        } else {
            if run >= 2 {
                total += run;
            }
            run = 0;
        }
    }
    if run >= 2 {
        total += run;
    }
    total
}

/// Split `text` into `k` disjoint, contiguous chunks at whitespace-token boundaries.
///
/// Splitting on tokens rather than byte offsets keeps every chunk char-boundary-safe and
/// avoids cutting a word mid-n-gram, which would corrupt exactly the signal whatlang reads.
/// The remainder is spread across the leading chunks (11 tokens with k=3 gives 4/4/3, not
/// 3/3/5) so no single chunk disproportionately resembles the full sample.
///
/// Returns `None` when the sample cannot yield `k` chunks that each clear `MIN_SAMPLE_CHARS`
/// — fail-closed, because a sample too small to corroborate itself must not be detected.
#[cfg(feature = "whatlang")]
fn split_into_chunks(text: &str, k: usize) -> Option<Vec<String>> {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    if k == 0 || tokens.len() < k {
        return None;
    }

    let base = tokens.len() / k;
    let remainder = tokens.len() % k;
    let mut chunks = Vec::with_capacity(k);
    let mut start = 0;
    for i in 0..k {
        let len = base + usize::from(i < remainder);
        let chunk = tokens[start..start + len].join(" ");
        if chunk.chars().count() < MIN_SAMPLE_CHARS {
            return None;
        }
        chunks.push(chunk);
        start += len;
    }
    Some(chunks)
}

/// Detect the natural language of `text`, gated on CHUNK AGREEMENT.
///
/// whatlang's `confidence` is the MARGIN between its top two candidates, not evidence that
/// the text IS that language, so it cannot serve as a correctness gate. A table of city and
/// country proper nouns scores Italian at 0.93 (issue #4406) because the margin happened to
/// be wide, while genuinely Portuguese data scores 0.39 because Spanish is a close - and
/// correct - runner-up. No threshold separates those two: raising it loses Portuguese,
/// lowering it keeps Italian. `Info::is_reliable()` is literally `confidence > 0.9` and is
/// useless for the same reason.
///
/// Instead, split the sample into `LANGDETECT_CHUNKS` disjoint chunks and require EVERY chunk
/// to agree with the full-sample verdict on `Lang`. Text genuinely written in one language is
/// stable across its own subsamples; incidental n-gram noise is not. Agreement is a NECESSARY
/// condition, not a sufficient one - a long, homogeneous proper-noun table could in principle
/// return the same wrong `Lang` in every chunk.
///
/// `min_confidence`, when `Some`, is an ADDITIONAL floor applied to the full-sample confidence
/// after agreement (the `--language <float>` knob). It can only reject, never accept, so it
/// cannot re-open the bug. Confidence is always computed and returned so it can be recorded.
///
/// Returns (English name, ISO 639-3 code, confidence).
#[cfg(feature = "whatlang")]
pub(crate) fn detect_language_in_text(
    text: &str,
    min_confidence: Option<f64>,
) -> Option<(String, String, f64)> {
    if text.chars().count() < MIN_SAMPLE_CHARS {
        return None;
    }
    let lang_info = detect(text)?;
    let full_lang = lang_info.lang();

    let chunks = split_into_chunks(text, LANGDETECT_CHUNKS)?;
    // A chunk whose detect() returns None (all dates/numbers/punctuation) counts as
    // DISAGREEMENT, and so does one without words: identifier-like values (`n1 n2 ... n20`)
    // give whatlang the same lone letters in every chunk, which then agree on a language they
    // never contained (Welsh, here). Note `is_some_and` rather than
    // `detect(c)?.lang() == full_lang`: inside a closure `?` returns from the CLOSURE, so a
    // None chunk would silently read as agreement.
    if !chunks.iter().all(|chunk| {
        word_letters(chunk) >= MIN_SAMPLE_CHARS
            && detect(chunk).is_some_and(|info| info.lang() == full_lang)
    }) {
        return None;
    }

    let confidence = lang_info.confidence();
    if min_confidence.is_some_and(|floor| confidence < floor) {
        return None;
    }

    Some((
        full_lang.eng_name().to_string(),
        full_lang.code().to_string(),
        confidence,
    ))
}

/// Detect the dataset's content language from the analysis results and record it in
/// `DATASET_LANGUAGE` for structured dictionary output.
///
/// NO-OP when an explicit `--language` was given. The recorded `detected_language_code` is what
/// `viz smart` localizes the Data Schematic from, so recording a detection under a pinned
/// language would make viz render in the DETECTED language rather than the pinned one - the
/// partial-workaround half of issue #4406. Returning early leaves `DATASET_LANGUAGE` unset, so
/// `inject_detected_language` stays a no-op and the three fields are absent entirely.
///
/// Takes the raw `--language` flag rather than a pre-parsed threshold so that both callers
/// (the live path and `--process-response`) route through one decision point and cannot drift.
#[cfg(feature = "whatlang")]
fn detect_dataset_language(analysis_results: &AnalysisResults, language_opt: Option<&String>) {
    let (is_autodetect, min_confidence, _) = parse_language_option(language_opt);
    if !is_autodetect {
        return;
    }
    let sample = build_language_detection_sample(analysis_results);
    let _ = DATASET_LANGUAGE.set(detect_language_in_text(&sample, min_confidence));
}

/// Resolve `flag_language` into the actual output language for the inference phases,
/// consuming any dataset-content detection result already recorded in `DATASET_LANGUAGE`.
///
/// Shared by the live path and `--process-response` so the two cannot drift. Must be called
/// AFTER detection and BEFORE any prompt or attribution is built. Idempotent in practice:
/// re-parsing an already-resolved explicit language yields the same value.
///
/// - explicit `--language <string>` always wins over detection
/// - unset or a bare threshold float resolves to the detected language, or to `None` (the model
///   default) when detection did not clear the threshold — this is what keeps a threshold float
///   from leaking into prompts and attribution
fn resolve_output_language(args: &mut Args) {
    let (is_autodetect, _, explicit_language) = parse_language_option(args.flag_language.as_ref());
    if is_autodetect {
        args.flag_language = None;
        #[cfg(feature = "whatlang")]
        if let Some(Some((name, _, _))) = DATASET_LANGUAGE.get() {
            args.flag_language = Some(name.clone());
            LANGUAGE_FROM_DETECTION.store(true, Ordering::Relaxed);
        }
    } else {
        args.flag_language = explicit_language;
    }
}

/// Parse the --language option: if it's autodetect, a threshold, or an explicit language
/// Returns (`is_autodetect`, `min_confidence`, `explicit_language`)
/// - `is_autodetect`: true if language should be auto-detected
/// - `min_confidence`: `Some` ONLY when the user explicitly passed a float (0.0-1.0). There is no
///   default floor - dataset-content detection is gated on cross-chunk agreement, not on
///   confidence. Callers that still want the legacy 0.8 (i.e. `--prompt` chat mode) apply
///   `.unwrap_or(DEFAULT_LANGDETECTION_THRESHOLD)` themselves.
/// - `explicit_language`: Some(language) if an explicit language was specified, None otherwise
fn parse_language_option(language: Option<&String>) -> (bool, Option<f64>, Option<String>) {
    if let Some(lang) = language {
        // Try to parse as a number (threshold)
        if let Ok(threshold_float) = lang.parse::<f64>() {
            // Float 0.0-1.0
            if (0.0..=1.0).contains(&threshold_float) {
                (true, Some(threshold_float), None)
            } else {
                // Invalid float, treat as explicit language
                (false, None, Some(lang.clone()))
            }
        } else {
            // Not a number, treat as explicit language string
            (false, None, Some(lang.clone()))
        }
    } else {
        (true, None, None)
    }
}

/// Validates the provided model against available models from the API endpoint.
///
/// # Arguments
///
/// * `client` - The HTTP client used to make API requests
/// * `api_key` - Optional API key for authentication
/// * `args` - Command line arguments containing model and configuration options
///
/// # Returns
///
/// Returns a valid model string, either exactly matching the provided model or a suffix match.
///
/// # Details
///
/// This function:
/// 1. Gets the base URL and model from prompt file or command line args
/// 2. Makes a GET request to the /models endpoint
/// 3. Checks for an exact match of the provided model
/// 4. If no exact match, tries to find a model ending with the provided string
/// 5. Returns the first matching model found
///
/// # Errors
///
/// Returns a `CliError` if:
/// * The API request fails
/// * The response cannot be parsed as JSON
/// * No matching model is found (includes list of valid models in error)
fn check_model(client: &Client, api_key: Option<&str>, args: &Args) -> CliResult<String> {
    // Get prompt file if --prompt-file is used, otherwise get default prompt file
    let prompt_file = get_prompt_file(args)?;
    let models_endpoint = "/models";
    // get_prompt_file already applied CLI > env > prompt_file precedence
    // (the prompt_file's own base_url falls back to the built-in default
    // via the bundled default prompt TOML when no --prompt-file is given),
    // so prompt_file.base_url IS the effective URL. Use it for both the
    // --prompt-file and no-flag cases — codex review job 2372 flagged the
    // previous branch where the no-flag case skipped the prompt-file
    // fallback.
    let base_url = prompt_file.base_url.clone();
    let response = llmutil::send_request(
        client,
        api_key,
        None,
        "GET",
        format!("{base_url}{models_endpoint}").as_str(),
    );

    // Get response and parse JSON
    let response = response?;
    let response_json: serde_json::Value = response.json()?;

    // Handle both OpenAI format (with "data" field) and Together format (direct array)
    let models = if let Some(data_array) = response_json["data"].as_array() {
        data_array //OpenAI
    } else if let Some(direct_array) = response_json.as_array() {
        direct_array //Together AI
    } else {
        return fail_clierror!(
            "Invalid response: expected either 'data' field with array or direct array\n\n{}",
            simd_json::to_string_pretty(&response_json).unwrap_or_default()
        );
    };

    let given_model = prompt_file.model.clone();

    // Check for exact model match
    for model in models {
        if let Some(model_id) = model["id"].as_str()
            && model_id == given_model
        {
            return Ok(given_model);
        }
    }

    // Check for partial model match (suffix matching)
    for model in models {
        if let Some(model_id) = model["id"].as_str()
            && model_id.ends_with(&given_model)
        {
            print_status(&format!("  Using model: {model_id}"), None);
            return Ok(model_id.to_string());
        }
    }

    // Otherwise, fail with list of valid models
    let models_list = models
        .iter()
        .filter_map(|m| m["id"].as_str())
        .collect::<Vec<_>>()
        .join(", ");
    fail_clierror!("Invalid model: {given_model}\n  Valid models: {models_list}")
}

/// Built-in fallback for the `dictionary_refine_prompt` `PromptFile` field. Used when a user
/// supplies a `--prompt-file` TOML that pre-dates `--two-pass` and therefore lacks the field.
/// Kept byte-identical to the `dictionary_refine_prompt` block in
/// `resources/describegpt_defaults.toml` (the active default for new users); the two MUST be
/// kept in sync — `tests::default_dictionary_refine_prompt_matches_resource` enforces it.
fn default_dictionary_refine_prompt() -> String {
    DEFAULT_DICTIONARY_REFINE_PROMPT.to_string()
}

/// String constant mirroring the `dictionary_refine_prompt` block from
/// `resources/describegpt_defaults.toml`. Defined here so `default_dictionary_refine_prompt`
/// (the `#[serde(default)]` fallback) doesn't need to parse the TOML at deserialize time.
// No leading newline: TOML's triple-quoted string spec trims the newline that
// immediately follows the opening `"""`, so a byte-identical const must also start
// directly with `R` (not with a `\n`). `default_dictionary_refine_prompt_matches_resource`
// catches any drift from the TOML block.
const DEFAULT_DICTIONARY_REFINE_PROMPT: &str = r#"Refine the previously-generated Data Dictionary using full cross-field context.

You are given the FIRST-PASS DATA DICTIONARY below, which already contains a Label{% if infer_content_type %}, Description and Content Type{% else %} and Description{% endif %} for every field. The first pass produced these field-by-field without seeing the dictionary as a coherent whole, so it may have missed obvious cross-field relationships.

Look at all fields together and identify groups that semantically belong to a single higher-level concept, for example:
- street number + street name + unit + city + state/region + postal code = a single MAILING ADDRESS
- first name + middle initial/name + last name + suffix = a single PERSON NAME
- latitude + longitude (and optionally altitude) = a GEOGRAPHIC COORDINATE
- start date + end date (or begin/end timestamps) = a DATE RANGE / DURATION
- date column + time column = a single TIMESTAMP split across two columns
- price/cost + currency code = a MONEY value
- quantity + unit-of-measure = a MEASUREMENT

Then re-emit Label{% if infer_content_type %}, Description and Content Type{% else %} and Description{% endif %} for EVERY field, not just the ones you change. For fields that belong to a composite concept, mention the relationship in the Description (e.g. "Street name component of the mailing address; combine with street_no, city, state and zip to form the full address.") and refine the Label to make the role explicit.

{% set headers_list = headers|split(",")|list %}
The Dataset has {{ headers_list|length }} field{{ headers_list|length | pluralize }}:
{%- for header in headers_list %}
  {{ loop.index }}. {{ header | trim }}
{%- endfor %}

FIRST-PASS DATA DICTIONARY (JSON):
{{ first_pass_dictionary }}

{% if infer_content_type %}For Content Type, the same rules from the first pass apply:
- Choose exactly ONE token from the fixed vocabulary (lowercased; the ":<fmt>" suffix on
  date/datetime tokens is case-sensitive chrono strftime syntax).
- The `duration:N` suffix form is allowed (seconds upper bound).
- "date"/"datetime" tokens carry a chrono strftime ":<fmt>" suffix matching the column's raw
  values (e.g. "datetime:%m/%d/%Y %I:%M:%S %p"). The token itself is re-derived deterministically
  by qsv from the Type column; you may correct or add the ":<fmt>" suffix using cross-field
  context, but must NOT reclassify a Date/DateTime column to a non-date token.
- "unique_id" is RESERVED and set deterministically by qsv based on cardinality; for any field
  whose first-pass Content Type is "unique_id", OMIT the `content_type` key entirely from your
  output for that field — qsv will re-apply the deterministic value. Do not echo "unique_id"
  yourself; it will be stripped.
- Use cross-field context to pick a BETTER token when warranted. For example, a column named
  "street1" originally classified as "free_text" should become "address_street" once you see
  the sibling city / state / zip columns.
- If you genuinely cannot improve a field's Content Type, keep the first-pass value verbatim.
Allowed Content Type tokens: {{ content_type_vocab }} (plus the optional "duration:N" and
"date:<fmt>" / "datetime:<fmt>" suffix forms).

{% endif %}Return the results in the SAME JSON shape as the first pass:
{% raw %}{
  "field_name_1": {
    "label": "Refined human-friendly label",
    "description": "Refined full description, referencing cross-field relationships when applicable"{% endraw %}{% if infer_content_type %},
    "content_type": "address_street"{% endif %}{% raw %}
  },
  "field_name_2": {
    "label": "...",
    "description": "..."{% endraw %}{% if infer_content_type %},
    "content_type": "..."{% endif %}{% raw %}
  }
}{% endraw %}
{%- if language %}

IMPORTANT: Write every Label and Description in this language: {{ language|trim|title }}. This applies to ALL fields, including the ones you carry over unchanged from the first pass.
{%- endif %}

Let's think step by step, correcting yourself as needed.
"#;

/// Returns the default prompt file content as a string.
const fn get_default_prompt_file_content() -> &'static str {
    include_str!("../../resources/describegpt_defaults.toml")
}

/// Retrieves or initializes a prompt file configuration from either a provided file or defaults.
///
/// # Arguments
///
/// * `args` - Command line arguments containing prompt file path and other configuration options
///
/// # Returns
///
/// Returns a reference to the global `PromptFile` configuration
///
/// # Details
///
/// This function:
/// 1. Checks if a prompt file is already loaded in the global `PROMPT_FILE`
/// 2. If not, loads either a custom prompt file or the default one
/// 3. Applies any overrides from environment variables or command line flags
/// 4. Updates the configuration with max tokens, model, and system prompt settings
/// 5. Stores the result in the global `PROMPT_FILE`
///
/// Environment variables that affect behavior:
/// * `QSV_LLM_BASE_URL` - Override the base URL for API calls
/// * `QSV_LLM_MODEL` - Override the model to use
///
/// # Errors
///
/// Returns a `CliError` if:
/// * The prompt file cannot be read
/// * The TOML parsing fails
/// * The global `PROMPT_FILE` cannot be set
fn get_prompt_file(args: &Args) -> CliResult<&PromptFile> {
    if let Some(prompt_file) = PROMPT_FILE.get() {
        Ok(prompt_file)
    } else {
        let prompt_file_content = if let Some(ref prompt_file) = args.flag_prompt_file {
            &fs::read_to_string(prompt_file)?
        } else {
            // If no prompt file is provided, use the default prompt file
            get_default_prompt_file_content()
        };

        // Try to parse prompt file as TOML
        let mut prompt_file: PromptFile = match toml::from_str(prompt_file_content) {
            Ok(val) => val,
            Err(e) => {
                return fail_clierror!("Prompt file parsing error: {e}");
            },
        };

        // Priority: Explicit CLI flag > Env var > Prompt file base_url
        // With no docopt default on --base-url, flag_base_url is Some
        // ONLY when the user explicitly passed the flag — so a plain
        // Some/None check correctly distinguishes "CLI explicit" from
        // "fall through to env/prompt_file" (codex review job 2363).
        if let Some(cli_base_url) = args.flag_base_url.as_ref() {
            prompt_file.base_url.clone_from(cli_base_url);
        } else if let Ok(env_base_url) = env::var("QSV_LLM_BASE_URL") {
            prompt_file.base_url = env_base_url;
        }
        // else: keep the base_url from the prompt file

        // Priority: Explicit CLI flag > Env var > Prompt file model.
        // Same rationale as --base-url above.
        let model_to_use = if let Some(cli_model) = args.flag_model.as_ref() {
            cli_model.clone()
        } else if let Ok(env_model) = env::var("QSV_LLM_MODEL") {
            env_model
        } else {
            prompt_file.model.clone()
        };

        prompt_file.model = model_to_use;

        // If max_tokens is 0 or the base URL contains "localhost", disable max_tokens limit
        prompt_file.tokens =
            if args.flag_max_tokens == 0 || prompt_file.base_url.contains("localhost") {
                0
            } else {
                args.flag_max_tokens
            };
        prompt_file.system_prompt = prompt_file
            .system_prompt
            .replace("{TOP_N}", &args.flag_enum_threshold.to_string());

        // Set the global prompt file. Ignore Err: another thread may have set it
        // concurrently; that's fine — the value is the same and we just use the winner.
        let _ = PROMPT_FILE.set(prompt_file);
        Ok(PROMPT_FILE.get().unwrap())
    }
}

/// Returns the embedded default markdown template TOML content.
const fn get_default_md_template_content() -> &'static str {
    include_str!("../../resources/describegpt_md_defaults.toml")
}

fn get_md_template_file(args: &Args) -> CliResult<&MarkdownTemplateFile> {
    if let Some(file) = MD_TEMPLATE_FILE.get() {
        return Ok(file);
    }
    // Normalize CRLF -> LF so rendered output is byte-identical across platforms. Windows
    // checkouts bundle the embedded default TOML with CRLF (via include_str!), and a
    // user's --markdown-template file may also have CRLF — without normalization, every
    // template line break in the rendered Markdown would carry the platform line ending,
    // diverging from the legacy LF-only `format!()` output and breaking the byte-identity
    // tests on Windows.
    #[allow(clippy::items_after_statements)]
    fn normalize_line_endings(s: &str) -> String {
        s.replace("\r\n", "\n")
    }

    // Always parse the embedded default first — it serves as the per-field fallback for
    // any field a user-supplied --markdown-template TOML omits, so users can drop in a
    // TOML containing only the templates they want to change.
    let base: MarkdownTemplateFile =
        toml::from_str(&normalize_line_endings(get_default_md_template_content()))
            .expect("embedded default markdown template TOML must parse");

    let resolved = if let Some(ref path) = args.flag_markdown_template {
        let content = fs::read_to_string(path).map_err(|e| {
            CliError::Other(format!(
                "Could not read --markdown-template file '{path}': {e}"
            ))
        })?;
        let overlay: MarkdownTemplateOverride = toml::from_str(&normalize_line_endings(&content))
            .map_err(|e| {
            CliError::Other(format!("Markdown template parsing error in '{path}': {e}"))
        })?;
        overlay.apply_to(base)
    } else {
        base
    };

    // Ignore Err: another thread may have set it concurrently; that's fine.
    let _ = MD_TEMPLATE_FILE.set(resolved);
    Ok(MD_TEMPLATE_FILE.get().unwrap())
}

/// Per-phase render context shared across the dictionary body template and the wrapper
/// template. Computed once per `process_phase_output` call so the body footer's attribution
/// timestamp matches the wrapper's `{{ timestamp }}` and `{{ generated_by_signature }}`
/// timestamps in the same rendered document.
struct SharedRenderCtx {
    /// Rendered Markdown attribution block (already substituted for `{GENERATED_BY_SIGNATURE}`).
    attribution: String,
    /// RFC3339 UTC timestamp string, captured once per phase.
    timestamp:   String,
}

impl SharedRenderCtx {
    fn new(args: &Args, model: &str, base_url: &str, kind: PromptType) -> Self {
        Self {
            attribution: replace_attribution_placeholder(
                "{GENERATED_BY_SIGNATURE}",
                args,
                model,
                base_url,
                AttributionFormat::Markdown,
                kind,
            ),
            timestamp:   chrono::Utc::now().to_rfc3339(),
        }
    }
}

fn make_describegpt_md_env() -> &'static Environment<'static> {
    use indicatif::HumanCount;

    static ENV: LazyLock<Environment<'static>> = LazyLock::new(|| {
        let mut env = Environment::new();
        minijinja_contrib::add_to_environment(&mut env);
        crate::minijinja_filters::register(&mut env);
        // Preserve trailing newlines so default templates byte-match the legacy
        // `format!()` output.
        env.set_syntax(
            SyntaxConfig::builder()
                .keep_trailing_newline(true)
                .build()
                .expect("default delimiters are valid"),
        );

        env.add_filter("pipe_escape", |v: String| v.replace('|', "\\|"));
        // Render a string as a YAML scalar safe for the semantic-md frontmatter
        // (plain when safe, else double-quoted+escaped) — same helper used for `tags:`.
        env.add_filter("yaml_scalar", |v: String| yaml_scalar(&v));
        env.add_filter("br_replace", |v: String| v.replace('\n', "<br>"));
        env.add_filter("human_count", |v: u64| HumanCount(v).to_string());
        env.add_filter("dict_cell", |v: String, col: String| -> String {
            if col == "percentiles" {
                v.replace(['|', '\n'], "<br>")
            } else {
                v.replace('|', "\\|").replace('\n', "<br>")
            }
        });
        env.add_filter(
            "humanize_examples",
            |examples: String, content_type: Option<String>| -> String {
                if examples == "<ALL_UNIQUE>" {
                    return examples;
                }
                // When a date content_type is supplied, reformat example values to
                // the inferred date format first, so they read consistently with
                // the date-formatted Min/Max. Only call format_date_examples when
                // the content_type actually carries a date format — otherwise keep
                // the already-owned `examples` to avoid a needless clone.
                let examples = match content_type {
                    Some(ct) if dictionary::content_type_date_format(&ct).is_some() => {
                        dictionary::format_date_examples(&ct, &examples)
                    },
                    _ => examples,
                };
                examples
                    .lines()
                    .map(|line| {
                        if let Some(pos) = line.rfind(" [") {
                            let (value_part, count_part) = line.split_at(pos + 2);
                            if let Some(end_pos) = count_part.find(']')
                                && let Ok(count) = count_part[..end_pos].parse::<u64>()
                            {
                                return format!(
                                    "{} [{}]",
                                    value_part.trim_end_matches(" ["),
                                    HumanCount(count)
                                );
                            }
                        }
                        line.to_string()
                    })
                    .collect::<Vec<String>>()
                    .join("<br>")
            },
        );

        env
    });

    &ENV
}

fn render_dictionary_md_body(
    args: &Args,
    entries: &[dictionary::DictionaryEntry],
    addl_col_names: &[String],
    model: &str,
    base_url: &str,
    shared: &SharedRenderCtx,
) -> CliResult<String> {
    let md_file = get_md_template_file(args)?;
    let env = make_describegpt_md_env();

    let ctx = context! {
        entries => Serde(entries),
        addl_col_names => Serde(addl_col_names),
        infer_content_type => args.flag_infer_content_type,
        kind => PromptType::Dictionary.to_string(),
        generated_by_signature => &shared.attribution,
        model => model,
        base_url => base_url,
        input_filename => args.arg_input.as_deref().unwrap_or("stdin"),
        timestamp => &shared.timestamp,
    };

    env.render_str(&md_file.dictionary_md_body_template, &ctx)
        .map_err(|e| CliError::Other(format!("Dictionary body template render error: {e}")))
}

/// The semantic-md schema/profile reference emitted in the frontmatter `semantic-md:` key.
/// Kept as a single named constant so it is easy to bump when the spec versions it.
const SEMANTICMD_PROFILE: &str = "datadict.yaml";

/// Derive the (`resource_name`, `dataset_id`, `schema_id`, `dataset_title`) tuple from the input
/// path. `arg_input` is `None` for stdin, in which case everything falls back to "input".
fn semanticmd_ids(arg_input: Option<&str>) -> (String, String, String, String) {
    let resource_name = arg_input
        .and_then(|p| {
            std::path::Path::new(p)
                .file_name()
                .and_then(|n| n.to_str())
                .map(ToString::to_string)
        })
        .unwrap_or_else(|| "input".to_string());
    let stem = arg_input
        .and_then(|p| {
            std::path::Path::new(p)
                .file_stem()
                .and_then(|n| n.to_str())
                .map(ToString::to_string)
        })
        .unwrap_or_else(|| "input".to_string());
    let schema_id: String = stem
        .to_lowercase()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    let schema_id = if schema_id.is_empty() {
        "input".to_string()
    } else {
        schema_id
    };
    let dataset_title: String = stem
        .replace(['_', '-', '.'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let dataset_title = if dataset_title.is_empty() {
        stem.clone()
    } else {
        dataset_title
    };
    (resource_name, stem, schema_id, dataset_title)
}

/// Render the semantic-md data dictionary document from the dictionary entries.
///
/// The output carries two placeholders — `{DATASET_DESCRIPTION}` and `{SEMANTICMD_TAGS}` —
/// that `finalize_structured_output` substitutes once the Description / Tags phases have run.
fn render_semanticmd_body(
    args: &Args,
    entries: &[dictionary::DictionaryEntry],
    grain: Option<&str>,
    model: &str,
    base_url: &str,
    shared: &SharedRenderCtx,
) -> CliResult<String> {
    let md_file = get_md_template_file(args)?;
    let env = make_describegpt_md_env();

    let (resource_name, dataset_id, schema_id, dataset_title) =
        semanticmd_ids(args.arg_input.as_deref());
    let data = formatters::build_semanticmd_data(entries, grain.map(str::to_string));

    let ctx = context! {
        profile => SEMANTICMD_PROFILE,
        dataset_id => dataset_id,
        dataset_title => dataset_title,
        schema_id => schema_id,
        resource_name => resource_name,
        primary_key => data.primary_key,
        row_count => data.row_count,
        grain => data.grain,
        concepts => data.concepts,
        temporal_coverage => Serde(data.temporal_coverage),
        spatial => Serde(data.spatial),
        ds_source => args.flag_ds_source.as_deref().unwrap_or_default(),
        ds_updated => args.flag_ds_updated.as_deref().unwrap_or_default(),
        ds_license => args.flag_ds_license.as_deref().unwrap_or_default(),
        entries => Serde(data.entries),
        kind => PromptType::Dictionary.to_string(),
        generated_by_signature => &shared.attribution,
        model => model,
        base_url => base_url,
        input_filename => args.arg_input.as_deref().unwrap_or("stdin"),
        timestamp => &shared.timestamp,
    };

    env.render_str(&md_file.semanticmd_md_body_template, &ctx)
        .map_err(|e| CliError::Other(format!("SemanticMd body template render error: {e}")))
}

/// Render an Open Knowledge Format (OKF) data dictionary document from the dictionary entries.
///
/// OKF (<https://github.com/GoogleCloudPlatform/knowledge-catalog/tree/main/okf>) is a leaner,
/// vendor-neutral sibling of the semantic-md format: YAML frontmatter (`type`/`title`/
/// `description`/`resource`/`timestamp`/`tags`) plus a `# Schema` Column|Type|Description table.
/// It reuses the same `build_semanticmd_data` context; the OKF template just consumes a subset.
///
/// The output carries three placeholders — `{DATASET_DESCRIPTION}` (body prose),
/// `{DATASET_DESCRIPTION_FM}` (flattened single-line frontmatter description) and `{OKF_TAGS}` —
/// that `finalize_structured_output` substitutes once the Description / Tags phases have run.
fn render_okf_body(
    args: &Args,
    entries: &[dictionary::DictionaryEntry],
    grain: Option<&str>,
    model: &str,
    base_url: &str,
    shared: &SharedRenderCtx,
) -> CliResult<String> {
    let md_file = get_md_template_file(args)?;
    let env = make_describegpt_md_env();

    let (resource_name, dataset_id, schema_id, dataset_title) =
        semanticmd_ids(args.arg_input.as_deref());
    let data = formatters::build_semanticmd_data(entries, grain.map(str::to_string));

    let ctx = context! {
        okf_type => args.flag_okf_type.as_deref().unwrap_or("CSV Table"),
        profile => SEMANTICMD_PROFILE,
        dataset_id => dataset_id,
        dataset_title => dataset_title,
        schema_id => schema_id,
        resource_name => resource_name,
        primary_key => data.primary_key,
        row_count => data.row_count,
        grain => data.grain,
        concepts => data.concepts,
        temporal_coverage => Serde(data.temporal_coverage),
        spatial => Serde(data.spatial),
        ds_source => args.flag_ds_source.as_deref().unwrap_or_default(),
        ds_updated => args.flag_ds_updated.as_deref().unwrap_or_default(),
        ds_license => args.flag_ds_license.as_deref().unwrap_or_default(),
        entries => Serde(data.entries),
        kind => PromptType::Dictionary.to_string(),
        generated_by_signature => &shared.attribution,
        model => model,
        base_url => base_url,
        input_filename => args.arg_input.as_deref().unwrap_or("stdin"),
        timestamp => &shared.timestamp,
    };

    env.render_str(&md_file.okf_md_body_template, &ctx)
        .map_err(|e| CliError::Other(format!("OKF body template render error: {e}")))
}

fn render_markdown_template(
    kind: PromptType,
    args: &Args,
    response_body: &str,
    reasoning: &str,
    token_usage: &TokenUsage,
    model: &str,
    base_url: &str,
    shared: &SharedRenderCtx,
) -> CliResult<String> {
    let md_file = get_md_template_file(args)?;
    let template_str: &str = match kind {
        // DictionaryRefine reuses the Dictionary markdown wrapper — the refine pass only
        // differs in *how* the dictionary fields are produced, not in how they're rendered.
        // In practice, run_dictionary_phase always invokes the output path with
        // PromptType::Dictionary even after a successful refine, so this arm is defensive
        // exhaustiveness rather than a hot code path.
        PromptType::Dictionary | PromptType::DictionaryRefine => &md_file.dictionary_md_template,
        PromptType::Description => &md_file.description_md_template,
        PromptType::Tags => &md_file.tags_md_template,
        PromptType::Prompt => &md_file.custom_prompt_md_template,
    };

    let env = make_describegpt_md_env();

    // Pre-format token_usage with Debug to preserve byte-identical legacy default output.
    // Users who want structured access can use {{ token_usage_struct.prompt }}, etc.
    let token_usage_debug = format!("{token_usage:?}");

    let ctx = context! {
        llm_response => response_body,
        kind => kind.to_string(),
        reasoning => reasoning,
        token_usage => token_usage_debug,
        token_usage_struct => Serde(token_usage),
        generated_by_signature => &shared.attribution,
        model => model,
        base_url => base_url,
        input_filename => args.arg_input.as_deref().unwrap_or("stdin"),
        timestamp => &shared.timestamp,
    };

    env.render_str(template_str, &ctx)
        .map_err(|e| CliError::Other(format!("Markdown template render error: {e}")))
}

/// Extract a single JSON value from an LLM response.
///
/// Strategy (in order):
/// 1. If a markdown code fence (```json … ``` or ``` … ```) is present, try to parse the content
///    inside it.
/// 2. Starting at the first `{` or `[` in the response, use `serde_json`'s streaming parser so
///    balanced braces/brackets are matched correctly even when the JSON contains `}` or `]` inside
///    string values. The streaming parser also allows trailing explanation text after the JSON.
/// 3. As a last resort, run `try_fix_json` (which escapes unescaped newlines / tabs / CRs inside
///    strings) on the same substring and re-parse.
fn extract_json_from_output(output: &str) -> CliResult<serde_json::Value> {
    fn parse_first_value(s: &str) -> Option<serde_json::Value> {
        serde_json::Deserializer::from_str(s)
            .into_iter::<serde_json::Value>()
            .next()
            .and_then(Result::ok)
    }

    /// Repair the two malformations LLMs actually emit in otherwise-valid JSON:
    /// literal newlines / CRs / tabs inside string values, and a STRAY BACKSLASH in
    /// structural position (e.g. `"role":\\ "measure",` — observed from
    /// google/gemma-4-26b-a4b). Only runs when strict parsing fails, so already-valid
    /// JSON is untouched.
    ///
    /// A backslash outside a string is never valid JSON — it can only be noise — so it
    /// is dropped. Inside a string it is a real escape and is preserved along with the
    /// character it escapes. Without the `in_string` guard the stray-backslash case is
    /// passed through unchanged and the whole response fails to parse, which then falls
    /// through to the brace scan below and silently yields a NESTED FRAGMENT instead of
    /// the intended top-level object (see `parse_llm_dictionary_response`'s zero-match
    /// warning).
    fn try_fix_json(json_str: &str) -> String {
        let mut result = String::with_capacity(json_str.len());
        let mut in_string = false;
        let mut escape_next = false;

        for ch in json_str.chars() {
            if escape_next {
                result.push(ch);
                escape_next = false;
                continue;
            }
            match ch {
                // Structural position: a bare backslash cannot be valid here, so drop it
                // rather than preserving it and failing the parse.
                '\\' if !in_string => {},
                '\\' => {
                    result.push(ch);
                    escape_next = true;
                },
                '"' => {
                    result.push(ch);
                    in_string = !in_string;
                },
                '\n' if in_string => result.push_str("\\n"),
                '\r' if in_string => result.push_str("\\r"),
                '\t' if in_string => result.push_str("\\t"),
                _ => result.push(ch),
            }
        }
        result
    }

    fn attempt(candidate: &str) -> Option<serde_json::Value> {
        if let Some(v) = parse_first_value(candidate) {
            return Some(v);
        }
        parse_first_value(&try_fix_json(candidate))
    }

    // Accept ```json\n…\n``` or ```\n…\n```. The fence inner can contain any text.
    let fence_re = regex_oncelock!(r"(?s)```(?:json)?\s*\n(.*?)\n\s*```");
    if let Some(caps) = fence_re.captures(output)
        && let Some(m) = caps.get(1)
        && let Some(v) = attempt(m.as_str().trim())
    {
        return Ok(v);
    }

    // Scan every `{`/`[` in the response, not just the first — the LLM may
    // precede the actual JSON with markdown bullet points (`- {thing}`) or
    // other text that contains a bare `{`. Return the first position that
    // yields a valid parse.
    for (idx, ch) in output.char_indices() {
        if (ch == '{' || ch == '[')
            && let Some(v) = attempt(&output[idx..])
        {
            return Ok(v);
        }
    }

    fail_clierror!(
        "Failed to extract JSON content from LLM response. Output: {}",
        if output.is_empty() { "<empty>" } else { output }
    )
}

/// Stands in for a secret option value in the provenance command line.
const REDACTED_ARG: &str = "[REDACTED]";

fn provenance_command_line() -> String {
    normalize_command_line(std::env::args())
}

/// The pure half of [`provenance_command_line`], split out so it is testable without mutating the
/// process's own argv.
///
/// The values of secret-bearing options (`-k`/`--api-key`, `--ckan-token`) are replaced with
/// [`REDACTED_ARG`]: the command line is copied into every generated artifact, which is meant to be
/// shared. qsv's docopt rejects abbreviated long options, but accepts `--opt=value` and stuck or
/// clustered short options (`-kKEY`, `-Ak KEY`), so all of those spellings are covered.
fn normalize_command_line<I: Iterator<Item = String>>(mut args: I) -> String {
    const SECRET_LONG_OPTS: [&str; 2] = ["--api-key", "--ckan-token"];
    const SECRET_SHORT_OPT: char = 'k';
    // describegpt's short options that take a value; in a cluster, the rest of the token (or the
    // next argument) is that value
    const VALUE_SHORT_OPTS: &str = "kmoptu";

    let Some(argv0) = args.next() else {
        return String::new();
    };
    // `file_name` is None for an empty argv[0] (and for a path ending in `..`), so fall back to
    // the original rather than dropping the program from the line entirely.
    let program = std::path::Path::new(&argv0)
        .file_name()
        .map_or_else(|| argv0.clone(), |n| n.to_string_lossy().into_owned());

    let mut out = vec![program];
    let mut redact_next = false;
    let mut positional_only = false;
    for arg in args {
        if redact_next {
            out.push(REDACTED_ARG.to_string());
            redact_next = false;
        } else if positional_only || arg == "-" || !arg.starts_with('-') {
            out.push(arg);
        } else if arg == "--" {
            positional_only = true;
            out.push(arg);
        } else if arg.starts_with("--") {
            let (name, value) = arg
                .split_once('=')
                .map_or((arg.as_str(), None), |(n, v)| (n, Some(v)));
            if SECRET_LONG_OPTS.contains(&name) {
                if value.is_some() {
                    out.push(format!("{name}={REDACTED_ARG}"));
                } else {
                    out.push(arg);
                    redact_next = true;
                }
            } else {
                out.push(arg);
            }
        } else {
            // a short option cluster, e.g. `-q`, `-kKEY`, `-Ak KEY` or `-m` `model`
            let mut redacted = None;
            for (i, c) in arg.char_indices().skip(1) {
                if !VALUE_SHORT_OPTS.contains(c) {
                    continue;
                }
                if c == SECRET_SHORT_OPT {
                    let end = i + c.len_utf8();
                    if end == arg.len() {
                        redact_next = true;
                    } else {
                        redacted = Some(format!("{}{REDACTED_ARG}", &arg[..end]));
                    }
                }
                break;
            }
            out.push(redacted.unwrap_or(arg));
        }
    }
    out.join(" ")
}

/// Substitute `{GENERATED_BY_SIGNATURE}` in a raw LLM response. Shared by the live path and
/// `--process-response` (MCP sampling) so both render the attribution the prompts ask for.
fn substitute_response_attribution(
    response: &str,
    kind: PromptType,
    args: &Args,
    model: &str,
    base_url: &str,
) -> String {
    let format = if kind == PromptType::Prompt && args.flag_prompt.is_some() {
        AttributionFormat::SqlComment
    } else {
        AttributionFormat::Markdown
    };
    replace_attribution_placeholder(response, args, model, base_url, format, kind)
}

/// Replace {`GENERATED_BY_SIGNATURE`} placeholder with actual attribution
fn replace_attribution_placeholder(
    text: &str,
    args: &Args,
    model: &str,
    base_url: &str,
    format: AttributionFormat,
    prompt_type: PromptType,
) -> String {
    const ATTRIBUTION_BORDER: &str =
        "===============================================================================";

    let prompt_file = get_prompt_file(args).ok();
    let (prompt_file_kind, prompt_file_ver, prompt_file_lang) =
        if let Some(prompt_file) = prompt_file {
            let prompt_file_kind = if let Some(prompt_file_path) = args.flag_prompt_file.as_ref() {
                format!("Custom (file: {prompt_file_path})")
            } else {
                "Default".to_string()
            };
            (
                prompt_file_kind,
                prompt_file.version.clone(),
                prompt_file.language.clone(),
            )
        } else {
            ("Default".to_string(), "unknown".to_string(), String::new())
        };

    // detected language with confidence if available, otherwise use model default
    let detected_lang = DETECTED_LANGUAGE
        .get()
        .map_or_else(|| prompt_file_lang.clone(), String::to_string);
    let detected_confidence = DETECTED_LANGUAGE_CONFIDENCE.get().copied().unwrap_or(0.0);

    // Compute the display language string for attribution.
    //
    // - For PromptType::Prompt:
    //      * If the detected language matches the language specified in the prompt file, simply use
    //        the prompt file's language.
    //      * If the detected language differs from the prompt file's language, display the detected
    //        language with the confidence score as a percentage (one decimal). e.g., "Spanish
    //        (85.0%)"
    //      This exposes to the user both the auto-detected language and how confident describegpt
    // is in detection.
    //
    // - For other prompt types (Dictionary, Description, Tags), just use the prompt file's
    //   language.
    //
    // This enables clearer reporting in attribution blocks and helps users quickly determine
    // which language/dialect is being used in LLM responses and what confidence describegpt had
    // in the detection case.
    let lang_display = if prompt_type == PromptType::Prompt {
        if detected_lang == prompt_file_lang {
            prompt_file_lang
        } else {
            format!("{detected_lang} ({:.1}%)", detected_confidence * 100.0)
        }
    } else if LANGUAGE_FROM_DETECTION.load(Ordering::Relaxed)
        && let Some(lang) = args.flag_language.as_ref()
        && let Some(Some((_, _, conf))) = DATASET_LANGUAGE.get()
    {
        // Only annotate as dataset-detected when detection actually chose the output
        // language — detection also runs when an explicit --language is given, so an
        // explicit language equal to the detected one must not be labeled as detected.
        format!("{lang} (dataset-detected, {:.1}%)", conf * 100.0)
    } else if let Some(lang) = args.flag_language.as_ref()
        && let (false, _, Some(explicit)) = parse_language_option(Some(lang))
    {
        // An explicit language. Routing through parse_language_option keeps a bare
        // detection threshold (e.g. `--language 0.9`) out of the attribution on paths
        // that return before run()'s language resolution, such as --process-response.
        explicit
    } else {
        prompt_file_lang
    };

    // Custom warning message based on PromptType
    let warning_message = match prompt_type {
        // DictionaryRefine reuses the Dictionary warning — the refine pass produces the same
        // shape of output (Label / Description / Content Type), just informed by cross-field
        // context. This arm is defensive: run_dictionary_phase emits with PromptType::Dictionary
        // even after a successful refine. Content Type is only LLM-inferred when
        // --infer-content-type is set, so only flag it as LLM-generated in that case.
        PromptType::Dictionary | PromptType::DictionaryRefine => {
            if args.flag_infer_content_type {
                "WARNING: Label, Description and Content Type generated by an LLM and may contain \
                 inaccuracies. Verify before using!"
            } else {
                "WARNING: Label and Description generated by an LLM and may contain inaccuracies. \
                 Verify before using!"
            }
        },
        PromptType::Description => {
            "WARNING: Description generated by an LLM and may contain inaccuracies. Verify before \
             using!"
        },
        PromptType::Tags => {
            "WARNING: Tags generated by an LLM and may contain inaccuracies. Verify before using!"
        },
        PromptType::Prompt => {
            "WARNING: Generated by an LLM and may contain inaccuracies. Verify before using!"
        },
    };

    // Handle prompt info wrapping for SQL comment format
    let (prompt_info, att_prefix, extra_separator) = if format == AttributionFormat::SqlComment
        && let Some(prompt) = &args.flag_prompt
    {
        let wrapped_prompt = textwrap::fill(
            prompt,
            textwrap::Options::new(75).subsequent_indent("--         "),
        );
        (
            format!(
                r"{ATTRIBUTION_BORDER}
-- Prompt: {wrapped_prompt}
--"
            ),
            "-- ",
            format!("-- {ATTRIBUTION_BORDER}\n--"),
        )
    } else {
        (String::new(), "", String::new())
    };

    let attribution = format!(
        r"{prompt_info_display}{att_prefix}Generated by {qsv_variant} v{qsv_version} describegpt
{att_prefix}Command line: {command_line}
{att_prefix}Prompt file: {prompt_file_kind} v{prompt_file_ver}
{att_prefix}Model: {model}
{att_prefix}LLM API URL: {base_url}
{att_prefix}Language: {lang_display}
{att_prefix}Timestamp: {ts}
{att_prefix}
{att_prefix}{warning_message}
{extra_separator}",
        prompt_info_display = if prompt_info.is_empty() {
            String::new()
        } else {
            format!("{prompt_info}\n")
        },
        qsv_variant = util::CARGO_BIN_NAME,
        qsv_version = util::CARGO_PKG_VERSION,
        // A multi-line --prompt is in the command line verbatim; in a SQL comment, each of its
        // lines needs the comment marker or the rest of the prompt becomes SQL.
        command_line = provenance_command_line().replace('\n', &format!("\n{att_prefix}")),
        ts = chrono::Utc::now().to_rfc3339(),
    );

    // In a JSON response the placeholder sits inside a string literal (e.g. the tags prompt's
    // "attribution" key), so the attribution must be JSON-escaped there: a quote in the command
    // line would otherwise end the string and break the object. Only the JSON value holding the
    // placeholder is escaped; prose around it (an LLM's preamble, a code fence, a closing
    // remark) and prose that merely starts with `[` or `{` keep the raw attribution.
    if let Some((start, end)) = json_value_span_containing(text, "{GENERATED_BY_SIGNATURE}") {
        let quoted = serde_json::to_string(&attribution).unwrap_or_default();
        let escaped = quoted
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .unwrap_or(&quoted);
        return format!(
            "{}{}{}",
            text[..start].replace("{GENERATED_BY_SIGNATURE}", &attribution),
            text[start..end].replace("{GENERATED_BY_SIGNATURE}", escaped),
            text[end..].replace("{GENERATED_BY_SIGNATURE}", &attribution),
        );
    }
    text.replace("{GENERATED_BY_SIGNATURE}", &attribution)
}

/// Byte span of the first JSON object or array in `text` that contains `needle`, wherever it
/// sits in surrounding prose (mirrors `extract_json_from_output`, which also tolerates text
/// before and after the JSON). Only starts before the first `needle` can qualify, and attempts
/// are capped so a long bracket-heavy response stays cheap.
fn json_value_span_containing(text: &str, needle: &str) -> Option<(usize, usize)> {
    const MAX_ATTEMPTS: usize = 64;
    let first_needle = text.find(needle)?;
    text[..first_needle]
        .match_indices(['{', '['])
        .take(MAX_ATTEMPTS)
        .find_map(|(start, _)| {
            let mut stream =
                serde_json::Deserializer::from_str(&text[start..]).into_iter::<serde_json::Value>();
            match stream.next() {
                Some(Ok(serde_json::Value::Object(_) | serde_json::Value::Array(_))) => {
                    let end = start + stream.byte_offset();
                    (end > first_needle).then_some((start, end))
                },
                _ => None,
            }
        })
}

/// Format token usage and reasoning as comment lines for TSV
fn format_token_usage_comments(reasoning: &str, token_usage: &TokenUsage) -> String {
    format!(
        "# REASONING\n# {}\n# TOKEN USAGE\n# prompt: {}\n# completion: {}\n# total: {}\n# \
         elapsed: {} ms\n# completion_tps: {:.2}\n",
        reasoning.replace('\n', "\n# "),
        token_usage.prompt,
        token_usage.completion,
        token_usage.total,
        token_usage.elapsed,
        token_usage.completion_tps()
    )
}

/// Format tags as TSV (single row with columns: tag, reasoning, `token_usage` fields)
#[rustfmt::skip]
fn format_tags_tsv(
    tags_json: &serde_json::Value,
    reasoning: &str,
    token_usage: &TokenUsage,
) -> String {
    // Extract tags from JSON - tags might be an array or an object with a tags field
    let tags_vec = if let Some(tags_array) = tags_json.as_array() {
        tags_array
            .iter()
            .filter_map(|v| v.as_str())
            .collect::<Vec<&str>>()
    } else if let Some(obj) = tags_json.as_object() {
        if let Some(tags_array) = obj.get("tags").and_then(|v| v.as_array()) {
            tags_array
                .iter()
                .filter_map(|v| v.as_str())
                .collect::<Vec<&str>>()
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };

    let tags_str = tags_vec.join(", ");
    // Escape tabs and newlines
    let tags_escaped = tags_str.replace(['\t', '\n', '\r'], " ");
    let reasoning_escaped = reasoning.replace(['\t', '\n', '\r'], " ");

    format!(
        "tags\treasoning\ttoken_prompt\ttoken_completion\ttoken_total\telapsed\ttoken_completion_tps\n{}\t{}\t{}\t{}\t{}\t{}\t{:.2}\n",
        tags_escaped,
        reasoning_escaped,
        token_usage.prompt,
        token_usage.completion,
        token_usage.total,
        token_usage.elapsed,
        token_usage.completion_tps()
    )
}

/// Format description as TSV (single row with columns: response, reasoning, `token_usage` fields)
#[rustfmt::skip]
fn format_description_tsv(response: &str, reasoning: &str, token_usage: &TokenUsage) -> String {
    // Escape tabs and newlines
    let response_escaped = response.replace(['\t', '\n', '\r'], " ");
    let reasoning_escaped = reasoning.replace(['\t', '\n', '\r'], " ");

    format!(
        "response\treasoning\ttoken_prompt\ttoken_completion\ttoken_total\telapsed\ttoken_completion_tps\n{}\t{}\t{}\t{}\t{}\t{}\t{:.2}\n",
        response_escaped,
        reasoning_escaped,
        token_usage.prompt,
        token_usage.completion,
        token_usage.total,
        token_usage.elapsed,
        token_usage.completion_tps()
    )
}

/// Format prompt as TSV - delegates to `format_description_tsv` (same format)
fn format_prompt_tsv(response: &str, reasoning: &str, token_usage: &TokenUsage) -> String {
    format_description_tsv(response, reasoning, token_usage)
}

/// Read, validate, and classify the optional `--context-file`.
///
/// Branches on the MIME type sniffed from the file's BYTES (via the `sniff` command's
/// detector - never trusting the extension):
/// - text / markdown / CSV (or any UTF-8-decodable file)  -> `ContextFile::Text`
/// - xlsx / xls / ods                                     -> `ContextFile::Text` (calamine -> CSV)
/// - pdf                                                  -> `ContextFile::Attachment{ File }`
/// - jpeg / png / webp / gif                              -> `ContextFile::Attachment{ Image }`
/// - docx / pptx / doc / ppt                              -> hard error (convert to PDF/text)
/// - anything else that is not valid UTF-8                -> hard error (unsupported type)
///
/// Returns `Ok(None)` when `--context-file` is unset.
fn load_context_file(args: &Args) -> CliResult<Option<ContextFile>> {
    let Some(path) = args.flag_context_file.as_deref() else {
        return Ok(None);
    };

    // Reject an oversized file BEFORE loading it into memory. fs::metadata follows symlinks
    // and returns the target's size; if metadata is unavailable (e.g. a named pipe), fall
    // through and rely on the post-read length check below.
    if let Ok(meta) = fs::metadata(path)
        && meta.len() > CONTEXT_FILE_MAX_BYTES
    {
        return fail_clierror!(
            "--context-file '{path}' is {} bytes, exceeding the {CONTEXT_FILE_MAX_BYTES}-byte \
             (~32 MB) limit for LLM file inputs.",
            meta.len()
        );
    }

    let bytes = fs::read(path)
        .map_err(|e| CliError::Other(format!("Failed to read --context-file '{path}': {e}")))?;

    // Defense-in-depth: also reject if the in-memory size exceeds the cap (metadata was
    // unavailable above, or the file grew between the metadata check and the read).
    if bytes.len() as u64 > CONTEXT_FILE_MAX_BYTES {
        return fail_clierror!(
            "--context-file '{path}' is {} bytes, exceeding the {CONTEXT_FILE_MAX_BYTES}-byte \
             (~32 MB) limit for LLM file inputs.",
            bytes.len()
        );
    }

    // An empty file renders no context - matches the historical `{% if context %}` guard and
    // the cache-key collapse for empty context files.
    if bytes.is_empty() {
        return Ok(Some(ContextFile::Text(String::new())));
    }

    let filename = Path::new(path)
        .file_name()
        .map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned());

    // sniff the MIME from bytes; normalize away any "; charset=..." parameter and case.
    let (mime, _label, _score) = crate::cmd::sniff::detect_mime_from_bytes(&bytes);
    let mime = mime
        .split(';')
        .next()
        .unwrap_or(&mime)
        .trim()
        .to_ascii_lowercase();

    classify_context_file(&mime, &bytes, path, filename).map(Some)
}

/// Map a sniffed MIME type + file bytes to a [`ContextFile`]. Factored out of
/// `load_context_file` so it can be unit-tested directly.
fn classify_context_file(
    mime: &str,
    bytes: &[u8],
    path: &str,
    filename: String,
) -> CliResult<ContextFile> {
    use base64_simd::STANDARD as BASE64;

    // images -> image_url block
    if matches!(
        mime,
        "image/jpeg" | "image/png" | "image/webp" | "image/gif"
    ) {
        return Ok(ContextFile::Attachment {
            mime: mime.to_string(),
            filename,
            b64: BASE64.encode_to_string(bytes),
            kind: AttachmentKind::Image,
        });
    }

    // pdf -> file block
    if mime == "application/pdf" {
        return Ok(ContextFile::Attachment {
            mime: "application/pdf".to_string(),
            filename,
            b64: BASE64.encode_to_string(bytes),
            kind: AttachmentKind::File,
        });
    }

    // spreadsheets -> extract to CSV text locally (no API office-format dependency)
    if matches!(mime, XLSX_MIME | XLS_MIME | ODS_MIME) {
        return Ok(ContextFile::Text(extract_spreadsheet_to_csv(path)?));
    }

    // Word / PowerPoint: no Chat Completions ingestion path - reject with guidance.
    if matches!(mime, DOCX_MIME | PPTX_MIME | DOC_MIME | PPT_MIME) {
        return fail_incorrectusage_clierror!(
            "--context-file '{path}' is a Word/PowerPoint document ({mime}), which is not \
             supported. Convert it to PDF or plain text first."
        );
    }

    // text-ish: an explicit text MIME, or any file whose bytes decode as UTF-8 (covers
    // markdown/CSV/JSON/YAML and a sniffer that returns octet-stream for real text). This
    // preserves the historical read-as-text behavior for all textual context files.
    if mime.starts_with("text/") || matches!(mime, "application/csv" | "application/json") {
        return match std::str::from_utf8(bytes) {
            Ok(s) => Ok(ContextFile::Text(s.to_string())),
            Err(_) => {
                fail_clierror!(
                    "--context-file '{path}' was detected as '{mime}' but is not valid UTF-8 text."
                )
            },
        };
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return Ok(ContextFile::Text(s.to_string()));
    }

    fail_incorrectusage_clierror!(
        "--context-file '{path}' has unsupported type '{mime}'. Supported types: PDF, JPEG, PNG, \
         WebP, GIF, CSV, plain text, Markdown, and Excel/ODS spreadsheets."
    )
}

/// Extract a spreadsheet (xlsx/xls/ods) into a CSV-ish text representation for use as
/// `{{ context }}`. Each sheet is prefixed with a `# Sheet: <name>` header; cells are
/// comma-joined per row. Intended as LLM context, not a strict RFC-4180 CSV, so cell values
/// are not quote-escaped.
///
/// The accumulated output is capped at `CONTEXT_FILE_MAX_BYTES`: a compressed spreadsheet can
/// be well under the raw 32 MB input limit yet expand into a far larger prompt payload, so the
/// extraction aborts with a clear error once the limit is exceeded. Cells are appended
/// incrementally (no per-row intermediate `Vec`/`String`) and the cap is checked after EVERY
/// append - cell, row delimiter, and sheet delimiter - so the returned text never exceeds the
/// bound and even a single very wide/large row can't allocate far beyond it.
fn extract_spreadsheet_to_csv(path: &str) -> CliResult<String> {
    use std::fmt::Write as _;

    use calamine::{Reader, open_workbook_auto};

    let mut wb = open_workbook_auto(path).map_err(|e| {
        CliError::Other(format!(
            "Failed to open spreadsheet --context-file '{path}': {e}"
        ))
    })?;

    let cap = CONTEXT_FILE_MAX_BYTES as usize;
    let over_cap = || {
        fail_clierror!(
            "--context-file '{path}' expands to more than {CONTEXT_FILE_MAX_BYTES} bytes (~32 MB) \
             of extracted spreadsheet text, exceeding the limit for LLM file inputs. Reduce the \
             spreadsheet or pre-extract the relevant rows/columns."
        )
    };

    let mut out = String::new();
    for sheet in wb.sheet_names() {
        let Ok(range) = wb.worksheet_range(&sheet) else {
            continue;
        };
        if range.is_empty() {
            continue;
        }
        out.push_str(&format!("# Sheet: {sheet}\n"));
        if out.len() > cap {
            return over_cap();
        }
        for row in range.rows() {
            for (i, cell) in row.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                // write! a Display straight into `out` - no per-cell/per-row intermediate.
                let _ = write!(out, "{cell}");
                if out.len() > cap {
                    return over_cap();
                }
            }
            out.push('\n');
            if out.len() > cap {
                return over_cap();
            }
        }
        out.push('\n');
        if out.len() > cap {
            return over_cap();
        }
    }
    Ok(out)
}

/// Wrap user-supplied context in the ADDITIONAL CONTEXT framing appended to the user prompt.
/// This is the same framing the default system prompt used before context moved to the user
/// turn, so prompt wording is unchanged - only the message role differs.
fn format_additional_context(context: &str) -> String {
    format!(
        "\n\nThe user has also provided the following ADDITIONAL CONTEXT about this specific \
         Dataset (e.g. variable or code labels, provenance, and other domain knowledge). Use it \
         to enrich and improve the accuracy of your response, giving it precedence over \
         inferences drawn solely from the statistics when they conflict:\n\nBEGIN ADDITIONAL \
         CONTEXT\n{context}\nEND ADDITIONAL CONTEXT"
    )
}

/// Generates a prompt for a given prompt type based on either a custom prompt file or default
/// prompts. Uses the MiniJinja template engine to render prompt templates with variables.
///
/// # Arguments
///
/// * `prompt_type` - The type of prompt to generate (Dictionary, Description, Tags, or Custom
///   Prompt)
/// * `analysis_results` - Optional analysis results containing stats, frequency data, headers and
///   delimiter
/// * `args` - Command line arguments
///
/// # Returns
///
/// Returns a tuple containing:
/// * The generated prompt string (rendered from MiniJinja template)
/// * The system prompt string (rendered from MiniJinja template)
/// * Whether the SOURCE template referenced `{{ dictionary }}` (any whitespace variation). The
///   Description / Tags / Prompt phase callers use this to avoid the redundant chat-message-side
///   dictionary injection in `build_inference_messages` when the template already inlines
///   `DATA_DICTIONARY_JSON`. Custom `--prompt-file` users whose templates DON'T reference `{{
///   dictionary }}` continue to receive the dictionary via the chat-message path unchanged.
///
/// # Errors
///
/// Returns a `CliError` if:
/// * Analysis results are missing when required
/// * SQL guidelines markers cannot be found in the prompt template
/// * `DuckDB` query execution fails when getting extension info
/// * MiniJinja template rendering fails
fn get_prompt(
    prompt_type: PromptType,
    analysis_results: Option<&AnalysisResults>,
    args: &Args,
) -> CliResult<(String, String, bool)> {
    // Get prompt file if --prompt-file is used, otherwise get default prompt file
    let prompt_file = get_prompt_file(args)?;

    // Get prompt from prompt file
    let mut prompt = match prompt_type {
        PromptType::Dictionary => prompt_file.dictionary_prompt.clone(),
        PromptType::DictionaryRefine => prompt_file.dictionary_refine_prompt.clone(),
        PromptType::Description => prompt_file.description_prompt.clone(),
        PromptType::Tags => prompt_file.tags_prompt.clone(),
        PromptType::Prompt => {
            let working_prompt = args
                .flag_prompt
                .clone()
                .unwrap_or_else(|| prompt_file.prompt.clone());
            format!(
                "User's Prompt: {working_prompt}\n\n{}",
                prompt_file.custom_prompt_guidance
            )
        },
    };

    let (stats, frequency, headers, delimiter) = match analysis_results {
        Some(ar) => (&ar.stats, &ar.frequency, &ar.headers, &ar.delimiter),
        None => {
            return fail!("Analysis results required for prompt generation.");
        },
    };

    let mut duckdb_version = String::new();

    // If custom prompt and DuckDB should be used, modify SQL generation guidelines
    if prompt_type == PromptType::Prompt {
        // Look for the SQL query generation guidelines section & replace it with DuckDB guidance
        let sql_guidelines_start = "SQL Query Generation Guidelines:\n";
        let sql_guidelines_end = "\nEND SQL Query Generation Guidelines\n";

        let start_pos = prompt.find(sql_guidelines_start).ok_or_else(|| {
            CliError::Other("Could not find SQL guidelines start marker in prompt".to_string())
        })?;
        let end_pos = start_pos
            + prompt[start_pos..]
                .find(sql_guidelines_end)
                .ok_or_else(|| {
                    CliError::Other(
                        "Could not find SQL guidelines end marker in prompt".to_string(),
                    )
                })?;
        let before_guidelines = &prompt[..start_pos];
        let after_guidelines = &prompt[(end_pos + sql_guidelines_end.len())..];

        if should_use_duckdb() {
            // call DuckDB to get the list of valid extensions
            let duckdb_query = "SELECT extension_name FROM duckdb_extensions() where loaded = true";
            let duckdb_response = run_duckdb_query(duckdb_query, "", "")?;
            // duckdb_response.0 is a CSV with a header row, so skip the header row
            // and convert to a comma-separated list
            let valid_extensions = duckdb_response
                .0
                .lines()
                .skip(1) // Skip header row
                .collect::<Vec<_>>()
                .join(", ");

            // get the DuckDB minor version
            let duckdb_version_query = "SELECT version()";
            let duckdb_version_response = run_duckdb_query(duckdb_version_query, "", "")?;
            duckdb_version = duckdb_version_response
                .0
                .lines()
                .next()
                .unwrap_or("")
                .to_string();
            // extract only up to the minor version
            duckdb_version = duckdb_version
                .split('.')
                .take(2)
                .collect::<Vec<_>>()
                .join(".");
            log::debug!("DuckDB minor version: {duckdb_version}");

            let duckdb_sql_guidance = prompt_file.duckdb_sql_guidance.trim_end().to_string();

            // Generate prompt for DuckDB SQL
            prompt = format!(
                "{before_guidelines}{sql_guidelines_start}{duckdb_sql_guidance}\n- Only use \
                 functions from the following Loaded DuckDB extensions: \
                 {valid_extensions}\n{after_guidelines}",
            );

            if args.flag_fewshot_examples {
                prompt = format!(
                    "{prompt}\n\n{dd_fewshot_examples}",
                    dd_fewshot_examples = prompt_file.dd_fewshot_examples
                );
            }
            log::debug!("DuckDB SQL prompt:\n{prompt}");
        } else {
            // Generate prompt for Polars SQL
            prompt = format!(
                "{before_guidelines}{sql_guidelines_start}{polars_sql_guidance}{after_guidelines}",
                polars_sql_guidance = prompt_file.polars_sql_guidance.trim_end(),
            );
            if args.flag_fewshot_examples {
                prompt = format!(
                    "{prompt}\n\n{p_fewshot_examples}",
                    p_fewshot_examples = prompt_file.p_fewshot_examples
                );
            }
            log::debug!("Polars SQL prompt:\n{prompt}");
        }
    }

    let tag_vocab = if prompt_type == PromptType::Tags
        && let Some(ref tag_vocab_uri) = args.flag_tag_vocab
    {
        // Load tag vocabulary CSV using lookup support
        // (handles local files, remote URLs, ckan:// and dathere:// schemes)
        let tag_vocab_filepath = {
            #[cfg(feature = "feature_capable")]
            {
                if tag_vocab_uri.to_lowercase().starts_with("http")
                    || tag_vocab_uri.starts_with("ckan://")
                    || tag_vocab_uri.starts_with("dathere://")
                {
                    // Use lookup to download/cache remote CSV resources
                    let cache_dir = TAG_VOCAB_CACHE_DIR.get().ok_or_else(|| {
                        CliError::Other(
                            "Tag vocabulary cache directory not initialized".to_string(),
                        )
                    })?;
                    let lookup_opts = LookupTableOptions {
                        name:           "tag_vocab".to_string(),
                        uri:            tag_vocab_uri.clone(),
                        cache_dir:      cache_dir.clone(),
                        cache_age_secs: 3600, // Default 1 hour cache
                        delimiter:      None,
                        ckan_api_url:   TAG_VOCAB_CKAN_API.get().cloned(),
                        ckan_token:     TAG_VOCAB_CKAN_TOKEN
                            .get()
                            .and_then(std::clone::Clone::clone),
                        timeout_secs:   args.flag_timeout.unwrap_or(300),
                    };
                    let lookup_result = lookup::load_lookup_table(&lookup_opts).map_err(|e| {
                        CliError::Other(format!(
                            "Failed to load tag vocabulary from {tag_vocab_uri}: {e}",
                        ))
                    })?;
                    lookup_result.filepath
                } else {
                    // Local file - check if it exists
                    if fs::metadata(tag_vocab_uri).map_or(true, |m| !m.is_file()) {
                        return fail_incorrectusage_clierror!(
                            "Tag vocabulary file does not exist or is not a file: {tag_vocab_uri}"
                        );
                    }
                    tag_vocab_uri.clone()
                }
            }
            #[cfg(not(feature = "feature_capable"))]
            {
                // Lite build: only support local files
                if tag_vocab_uri.to_lowercase().starts_with("http")
                    || tag_vocab_uri.starts_with("ckan://")
                    || tag_vocab_uri.starts_with("dathere://")
                {
                    return fail_incorrectusage_clierror!(
                        "Remote tag vocabulary URLs are not supported in qsvlite. Please use a \
                         local CSV file."
                    );
                }
                // Local file - check if it exists
                if fs::metadata(tag_vocab_uri).map_or(true, |m| !m.is_file()) {
                    return fail_incorrectusage_clierror!(
                        "Tag vocabulary file does not exist or is not a file: {tag_vocab_uri}"
                    );
                }
                tag_vocab_uri.clone()
            }
        };

        // Validate tag vocabulary CSV file
        let conf = Config::new(Some(tag_vocab_filepath.clone()).as_ref()).no_headers(false);
        let mut rdr = conf
            .reader()
            .map_err(|e| CliError::Other(format!("Failed to read tag vocabulary CSV: {e}")))?;

        // validate that the tag vocabulary CSV file has at least 2 columns and have the expected
        // column names
        let headers = rdr.headers()?.clone();
        if headers.len() != 2
            || headers.get(0).unwrap_or("").trim() != "tag"
            || headers.get(1).unwrap_or("").trim() != "description"
        {
            return fail_incorrectusage_clierror!(
                "Tag vocabulary CSV must have exactly 2 columns (tag and description)"
            );
        }

        // scan the tag vocabulary CSV file to see if each record is valid
        for rec_iter in rdr.records() {
            let record = rec_iter.map_err(|e| {
                CliError::Other(format!("Failed to parse tag vocabulary CSV record: {e}"))
            })?;
            if record.len() < 2 {
                return fail_incorrectusage_clierror!(
                    "Tag vocabulary CSV must have at least 2 columns (tag and description)"
                );
            }
        }
        // close the reader
        drop(rdr);

        // and just load the tag vocabulary CSV file into a string
        fs::read_to_string(tag_vocab_filepath)
            .map_err(|e| CliError::Other(format!("Failed to read tag vocabulary CSV file: {e}")))?
    } else {
        String::new()
    };

    // The optional --context-file is loaded and classified once in `run()` into the
    // CONTEXT_FILE global. Text payloads contribute their UTF-8 contents; binary attachments
    // (PDF/image) contribute a short marker (their bytes ride as a content block added later
    // in `build_inference_messages`). Empty string when unset so templates guarded with
    // `{% if context %}` render unchanged. Direct callers that never populate the global
    // (e.g. unit tests) see no context.
    let context_content = CONTEXT_FILE
        .get()
        .and_then(Option::as_ref)
        .map_or_else(String::new, ContextFile::context_text);

    // Set up MiniJinja environment for template rendering
    let mut env = Environment::new();

    // add all the MiniJinja contrib filters to the environment
    minijinja_contrib::add_to_environment(&mut env);
    crate::minijinja_filters::register(&mut env);

    // Build context with all variables needed for template rendering
    let json_add = match get_output_format(args)? {
        // SemanticMd and OKF fold the Tags response into the document frontmatter as a YAML
        // list, so request JSON (a clean {"tags": [...]} array) rather than free-form Markdown.
        OutputFormat::Json | OutputFormat::SemanticMd | OutputFormat::Okf => {
            " (in valid, pretty-printed JSON format, ensuring string values are properly escaped)"
        },
        OutputFormat::Toon => " (in TOON format)",
        _ => " (in Markdown format)",
    };

    // The tour narration only ever ships in the JSONSchema output (`x-qsv.tour`), so
    // only ask the LLM for it there — for every other format the USAGE-documented
    // "ignored otherwise" is literal: no tour section is rendered, no tokens spent on
    // narration that would be discarded (roborev 4449).
    let tour_audience = effective_tour_audience(args).unwrap_or("");

    let ctx = context! {
        stats => stats,
        frequency => frequency,
        dictionary => DATA_DICTIONARY_JSON.get().map_or("", |s| s.as_str()),
        json_add => json_add,
        duckdb_version => duckdb_version.as_str(),
        top_n => args.flag_enum_threshold,
        num_tags => args.flag_num_tags,
        tag_vocab => tag_vocab,
        language => args.flag_language.as_ref().map_or("", |s| s.as_str()),
        tour_audience => tour_audience,
        headers => headers,
        delimiter => delimiter.to_string(),
        input_table_name => INPUT_TABLE_NAME,
        sample_file => SAMPLE_FILE.get().map_or("", |s| s.as_str()),
        sample_size => args.flag_sample_size.to_string(),
        infer_content_type => args.flag_infer_content_type,
        infer_null_values => args.flag_infer_null_values,
        content_type_vocab => dictionary::content_type_vocab_list(),
        concept_vocab => dictionary::concept_vocab_list(),
        role_vocab => dictionary::role_vocab_list(),
        agg_vocab => dictionary::agg_vocab_list(),
        unit_vocab => dictionary::unit_vocab_list(),
        // Empty string unless we're rendering PromptType::DictionaryRefine during a
        // --two-pass run, where run_dictionary_phase seeds FIRST_PASS_DICT_JSON with the
        // first-pass dictionary JSON before calling get_prompt.
        //
        // `.expect("...poisoned")` matches `FirstPassDictGuard::seed`'s write-side
        // behavior: a poisoned RwLock means a panic broke an invariant elsewhere and
        // silently coercing to an empty string here would render the refine prompt with
        // no first-pass context, wasting the refine LLM call with no signal to the user.
        // Fail loud instead.
        first_pass_dictionary => FIRST_PASS_DICT_JSON
            .read()
            .expect("FIRST_PASS_DICT_JSON read-lock poisoned")
            .clone()
            .unwrap_or_default(),
        generated_by_signature => "{GENERATED_BY_SIGNATURE}",
        context => context_content.as_str(),
    };

    // Render prompt using MiniJinja
    let mut rendered_prompt = env
        .render_str(&prompt, &ctx)
        .map_err(|e| CliError::Other(format!("Failed to render prompt template: {e}")))?;

    // Also render system_prompt if it contains template variables
    let rendered_system_prompt = env
        .render_str(&prompt_file.system_prompt, &ctx)
        .map_err(|e| CliError::Other(format!("Failed to render system_prompt template: {e}")))?;

    // Move user-supplied --context-file into the USER turn (it used to live in the system
    // prompt). If a custom template already references `{{ context }}` in EITHER the user or
    // system template, honor that explicit placement and don't double-inject; otherwise, when
    // context is present, append a framed ADDITIONAL CONTEXT block to the rendered user
    // prompt. Binary attachments additionally ride as a content block added by
    // `build_inference_messages`; the marker text injected here tells the model to use it.
    let context_re = regex_oncelock!(r"\{\{\s*context\s*\}\}");
    let template_inlines_context =
        context_re.is_match(&prompt) || context_re.is_match(&prompt_file.system_prompt);
    if !template_inlines_context && !context_content.is_empty() {
        rendered_prompt.push_str(&format_additional_context(&context_content));
    }

    if log::log_enabled!(log::Level::Debug) {
        log::debug!("Prompt Type: {prompt_type}");
        log::debug!("Rendered system prompt: {rendered_system_prompt}");
        log::debug!("Rendered prompt: {rendered_prompt}");
    }

    // Check the SOURCE template (post-selection, pre-render) for `{{ dictionary }}` so
    // callers can avoid the redundant chat-message-side injection in
    // `build_inference_messages`. The regex tolerates `{{ dictionary }}`,
    // `{{dictionary}}`, `{{  dictionary  }}`, etc.
    let template_inlines_dictionary =
        regex_oncelock!(r"\{\{\s*dictionary\s*\}\}").is_match(&prompt);

    Ok((
        rendered_prompt,
        rendered_system_prompt,
        template_inlines_dictionary,
    ))
}

/// An empty or whitespace-only completion is a failed inference, not a valid result.
/// Pure fn so it can be unit-tested without a live LLM.
#[inline]
fn is_blank_completion(content: &str) -> bool {
    content.trim().is_empty()
}

fn get_completion(
    args: &Args,
    client: &Client,
    model: &str,
    api_key: &str,
    messages: &serde_json::Value,
    kind: PromptType,
) -> CliResult<CompletionResponse> {
    let prompt_file = get_prompt_file(args)?;

    let base_url = prompt_file.base_url.clone();

    let max_tokens = (prompt_file.tokens > 0).then_some(prompt_file.tokens);

    // Validate client-side request construction (notably --addl-props JSON) up front, BEFORE
    // the inference call below, so a usage/config error stays a fatal error rather than being
    // mistagged as a degradable CliError::Inference. build_request's only failure mode is an
    // invalid --addl-props value; every failure of chat_completion after this point is a
    // genuine inference failure (transport, API error, malformed/empty response).
    llmutil::build_request(model, max_tokens, messages, args.flag_addl_props.as_deref())?;

    // Delegate the HTTP request/response plumbing to the shared llmutil helper.
    let llm_response = llmutil::chat_completion(
        client,
        &base_url,
        api_key,
        model,
        max_tokens,
        messages,
        args.flag_addl_props.as_deref(),
    )
    // Tag every chat_completion failure as CliError::Inference so callers can degrade on a
    // failed inference while still propagating infrastructure errors (cache backend, IO).
    .map_err(|e| {
        // A PDF --context-file rides as a Chat Completions `file` content block, which only
        // some OpenAI-compatible endpoints accept (OpenAI does; many local servers like LM
        // Studio only accept `text`/`image_url`). When such an endpoint rejects the request,
        // append an actionable hint rather than leaving only the raw API error.
        if matches!(
            CONTEXT_FILE.get().and_then(Option::as_ref),
            Some(ContextFile::Attachment {
                kind: AttachmentKind::File,
                ..
            })
        ) {
            CliError::Inference(format!(
                "{e}\n\nHint: the --context-file is a PDF sent as a 'file' attachment, but the \
                 LLM endpoint may not support PDF file inputs. Use an OpenAI-compatible endpoint \
                 that supports 'file' content blocks (e.g. OpenAI), or convert the PDF to images \
                 or text first."
            ))
        } else {
            CliError::Inference(e.to_string())
        }
    })?;

    // An empty/whitespace-only body is a failed inference: some OpenAI-compatible
    // endpoints return HTTP 200 with empty content. Reject BEFORE attribution rewriting
    // so the cache wrappers (which call get_completion via `?`) never persist it.
    // CliError::Inference (not fail_clierror!/Other) so a Fix-1-tolerated phase can degrade
    // it without an ERROR log line on top of its wwarn!; fatal cases still surface once via
    // the top-level handler.
    if is_blank_completion(&llm_response.content) {
        return Err(CliError::Inference(format!(
            "The LLM ({model}) returned an empty response. This is treated as a failed inference \
             and is not cached. Retry, or try a different model or prompt."
        )));
    }

    let token_usage = TokenUsage {
        prompt:     llm_response.prompt_tokens,
        completion: llm_response.completion_tokens,
        total:      llm_response.total_tokens,
        elapsed:    llm_response.elapsed_ms,
    };

    let completion =
        substitute_response_attribution(&llm_response.content, kind, args, model, &base_url);

    Ok(CompletionResponse {
        response: completion,
        reasoning: llm_response.reasoning,
        token_usage,
    })
}

fn get_cache_key(args: &Args, kind: PromptType, actual_model: &str) -> String {
    // For prompt kind, include the currently-stored validity flag so an invalidated
    // prompt misses the cache. Other kinds are always "valid".
    let validity_flag = if kind == PromptType::Prompt {
        get_prompt_validity_flag(args, args.flag_prompt.as_ref())
    } else {
        "valid".to_string()
    };
    get_cache_key_with_flag(args, kind, actual_model, &validity_flag)
}

/// Per-process memo of `path_fingerprint` results, keyed by `"<path>:<mtime_nanos>:<size>"`.
/// `get_cache_key_with_flag` runs once per phase lookup (and again on invalidation paths), so
/// without memoization a ~100MB `DuckDB` binary would be re-hashed several times per run.
/// Keying on stat metadata as well as path means in-place edits (which bump mtime and/or size)
/// still produce a cache miss and fresh hash; we only short-circuit when the file is
/// demonstrably unchanged on disk. `stat` is ~microseconds while `hash_blake3_file` on a big
/// binary is ~tens of milliseconds, so the stat probe is essentially free.
static PATH_FINGERPRINT_CACHE: std::sync::OnceLock<std::sync::Mutex<HashMap<String, String>>> =
    std::sync::OnceLock::new();

/// Content fingerprint of a local file as a short BLAKE3 hex prefix, or empty string if
/// `path` is empty, a remote URL (`http://`, `https://`, `ckan://`, `dathere://` —
/// case-insensitive), or unreadable. Used to catch in-place edits of files inlined into the
/// rendered prompt (the tag-vocabulary CSV, the `DuckDB` binary). Content hashing is preferred
/// over `stat(mtime, size)` alone because same-second same-size rewrites (possible on
/// HFS+ / FAT / NFS mtime granularity) would otherwise collide; `hash_blake3_file` uses
/// mmap + rayon so even a ~100MB `DuckDB` binary hashes in tens of milliseconds. Results are
/// memoized per `(path, mtime, size)` tuple via `PATH_FINGERPRINT_CACHE`, so cache-key
/// rebuilds in the same process are free when the file is unchanged.
fn path_fingerprint(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    let lower = path.to_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("ckan://")
        || lower.starts_with("dathere://")
    {
        return String::new();
    }
    let Ok(meta) = fs::metadata(path) else {
        return String::new();
    };
    let mtime_nanos = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    let memo_key = format!("{path}:{mtime_nanos}:{}", meta.len());
    let cache = PATH_FINGERPRINT_CACHE.get_or_init(|| std::sync::Mutex::new(HashMap::new()));
    if let Some(cached) = cache.lock().unwrap().get(&memo_key) {
        return cached.clone();
    }
    let fp = match util::hash_blake3_file(Path::new(path)) {
        Ok(hex) => hex[..16].to_string(),
        Err(_) => String::new(),
    };
    cache.lock().unwrap().insert(memo_key, fp.clone());
    fp
}

/// Content fingerprint of a `--stats-options` / `--freq-options` value that uses the
/// `file:<path>` form, whose file CONTENTS `perform_analysis` reads and injects verbatim as
/// `{{ stats }}` / `{{ frequency }}`. Empty for the ordinary flag form, where the options
/// themselves already describe the output and the input file's own hash covers the data.
///
/// Both cache keys need this: the completion key so a re-run against edited stats is not
/// answered from the old completion, and the ANALYSIS key so the re-run is not then handed
/// the stale `AnalysisResults` cached under the unchanged path (roborev 4556).
fn file_option_fingerprint(flag: &str) -> String {
    flag.strip_prefix("file:")
        .map_or(String::new(), path_fingerprint)
}

/// BLAKE3 fingerprint of the prompt templates, over BOTH sources they can come from.
///
/// `resolved_source_fp` fingerprints the TOML actually in play — a custom `--prompt-file`'s
/// bytes, or the compiled-in `resources/describegpt_defaults.toml`. `refine_default` is
/// `DEFAULT_DICTIONARY_REFINE_PROMPT`, the `#[serde(default)]` filler for
/// `PromptFile::dictionary_refine_prompt`: a custom TOML written before `--two-pass` existed
/// omits that field and silently renders its refine prompt from this Rust const, which no
/// fingerprint of the user's file can see. Both must be in the key or a future edit to
/// either replays completions rendered from the old template.
fn prompt_template_fingerprint(resolved_source_fp: &str, refine_default: &str) -> String {
    let joined = format!("{resolved_source_fp}\x1f{refine_default}");
    blake3::hash(joined.as_bytes()).to_hex()[..16].to_string()
}

/// BLAKE3 fingerprint of the five closed vocabularies that `get_prompt` renders into the
/// prompts from Rust constants. Separated by the unit separator (U+001F), which cannot occur
/// in a vocabulary token, so two different sets of vocabularies can never re-split to the
/// same joined string (`["a,b"], []` vs `["a"], ["b"]` stay distinct).
fn vocab_fingerprint(
    content_type: &str,
    concept: &str,
    role: &str,
    agg: &str,
    unit: &str,
) -> String {
    let joined = format!("{content_type}\x1f{concept}\x1f{role}\x1f{agg}\x1f{unit}");
    blake3::hash(joined.as_bytes()).to_hex()[..16].to_string()
}

/// Build a cache key with an explicit validity flag. Used by both `get_cache_key`
/// (which reads the current flag) and cache-invalidation paths (which need to
/// reconstruct keys for both "valid" and "invalid" flags to purge stored entries).
///
/// The key incorporates every input that affects the rendered prompt so the cache
/// never returns output that was produced under different flags. When adding a
/// new template-affecting flag, append it here and add a unit-test assertion.
fn get_cache_key_with_flag(
    args: &Args,
    kind: PromptType,
    actual_model: &str,
    validity_flag: &str,
) -> String {
    let file_hash = FILE_HASH.get().map_or("", String::as_str);
    // Only include prompt content in cache key for "prompt" kind
    let prompt_content = if kind == PromptType::Prompt {
        args.flag_prompt.as_ref()
    } else {
        None
    };
    // Short fingerprint of the relevant dictionary JSON. For description / tags / prompt
    // kinds it's the FINAL (refined-when-two-pass) dictionary stashed in
    // `DATA_DICTIONARY_JSON`, which gets injected as the `{{ dictionary }}` template var.
    // For DictionaryRefine, `DATA_DICTIONARY_JSON` is not yet populated at cache-key
    // computation time (it's only set after the refine pass succeeds), so read from
    // `FIRST_PASS_DICT_JSON` instead — that's the JSON the refine prompt actually saw via
    // `{{ first_pass_dictionary }}`. This ties the refine cache entry to the exact
    // first-pass content; if the first pass output changes, the refine entry invalidates.
    let dictionary_fingerprint = if kind == PromptType::DictionaryRefine {
        // Consistent with the get_prompt read side: panic loudly on a poisoned lock
        // rather than silently producing an empty fingerprint (which would let the refine
        // cache return stale entries keyed against a missing first-pass JSON).
        FIRST_PASS_DICT_JSON
            .read()
            .expect("FIRST_PASS_DICT_JSON read-lock poisoned")
            .as_deref()
            .map(|s| blake3::hash(s.as_bytes()).to_hex()[..16].to_string())
    } else {
        DATA_DICTIONARY_JSON
            .get()
            .map(|s| blake3::hash(s.as_bytes()).to_hex()[..16].to_string())
    };
    let duckdb_enabled = should_use_duckdb();
    // The tag-vocab CSV contents are inlined into the Tags prompt; track local-file
    // edits by BLAKE3 content hash. Remote URLs (http://, https://, ckan://, dathere://)
    // return empty here and are fingerprinted by URL via `tag_vocab`.
    let tag_vocab_fp = args
        .flag_tag_vocab
        .as_deref()
        .map_or(String::new(), path_fingerprint);
    // The --context-file contents reach the LLM (as injected user-turn text for text/CSV/
    // spreadsheet files, or as a base64 content block for PDF/image attachments), so track
    // local-file edits by content fingerprint. `path_fingerprint` BLAKE3-hashes the raw bytes,
    // so swapping in a file of a different type (or different contents) already busts the key.
    // The key collapses to the unset (suffix-less) key in exactly TWO cases, and keeps a
    // path-specific suffix otherwise:
    //  1. Unset (None): an unconditional suffix would change the key for every run that doesn't use
    //     --context-file, busting describegpt caches (keyed on file content, not qsv version, so
    //     they're meant to survive upgrades) despite identical rendered prompts.
    //  2. Set to a readable file whose contents are EMPTY: it renders no context (an empty string),
    //     so its prompt is byte-for-byte identical to the unset case and its key must match too.
    //     The check mirrors load_context_file's empty-file handling so the cache decision matches
    //     what is actually rendered: only a real, readable, empty file collapses. A binary
    //     attachment never reads back as empty UTF-8 (read_to_string fails on non-UTF-8 bytes), so
    //     it always keeps a path+fingerprint suffix. A zero-byte directory or a perms-denied path
    //     fails read_to_string and does NOT collapse, even though its metadata length reads as 0.
    // Any path that does not read back as empty content is NOT collapsed: the inference path's
    // `get_prompt` reads the file first and errors out before any lookup, but cache-removal/
    // inspection paths (--forget, invalidate_cache_entry) compute this key WITHOUT reading the
    // file. Collapsing a typo'd, deleted, or unreadable path onto the unset key there would
    // forget/inspect the wrong (no-context) entry, so it keeps a path-specific suffix
    // (path_fingerprint returns "" for a missing/unreadable file, leaving the quoted path alone -
    // still distinct from the suffix-less unset key).
    let context_suffix = match args.flag_context_file.as_deref() {
        None => String::new(),
        Some(path) if fs::read_to_string(path).is_ok_and(|s| s.is_empty()) => String::new(),
        Some(path) => format!(";{path:?};{fp}", fp = path_fingerprint(path)),
    };
    // When DuckDB is enabled, `get_prompt` queries the binary for version() and loaded
    // extensions and bakes them into the SQL guidance. Fingerprint the binary so a
    // binary swap / upgrade invalidates cached prompts. `should_use_duckdb()` is true
    // iff `QSV_DUCKDB_PATH` is set and non-empty, so the env var is guaranteed present
    // here — no PATH-resolved default path exists for describegpt. The env var *value*
    // is included in the key alongside the content fingerprint so different paths never
    // collide under a single cache slot even if hashing the binary fails (permission
    // error, binary removed between lookup and hash, etc.).
    let (duckdb_path, duckdb_binary_fp) = if duckdb_enabled {
        let p = std::env::var(QSV_DUCKDB_PATH_ENV).unwrap_or_default();
        let fp = path_fingerprint(&p);
        (p, fp)
    } else {
        (String::new(), String::new())
    };

    // Fingerprint of the MiniJinja templates the prompts are rendered from. The templates
    // live either in a user-supplied --prompt-file or in the compiled-in
    // `resources/describegpt_defaults.toml`; both reach the LLM verbatim, so both must be
    // in the key. One field with two sources (rather than a conditionally-present one)
    // keeps the key's shape constant no matter how the template was resolved.
    //
    // Custom file: BLAKE3 of its bytes, so editing your own prompt file no longer returns
    // the completion cached under the previous revision (the path alone was tracked by
    // `{prompt_file:?}` and never changed on an edit). --prompt-file is read with
    // `fs::read_to_string`, so it is always a local path — no remote form to fall through
    // `path_fingerprint`'s URL guard. An unreadable/missing path fingerprints as "" here,
    // which is correct for the cache-removal paths (--forget, invalidate_cache_entry) that
    // rebuild this key WITHOUT reading the file: the quoted path in `{prompt_file:?}` still
    // keeps it distinct from the compiled-in-default key.
    //
    // Default: BLAKE3 of the compiled-in TOML, so editing a shipped prompt (or upgrading
    // to a qsv whose prompts changed) invalidates entries whose prompt actually moved,
    // while leaving the key qsv-version-agnostic otherwise (#4538).
    let resolved_prompt_source_fp = match args.flag_prompt_file.as_deref() {
        Some(path) => path_fingerprint(path),
        None => {
            blake3::hash(get_default_prompt_file_content().as_bytes()).to_hex()[..16].to_string()
        },
    };
    let prompt_template_fp =
        prompt_template_fingerprint(&resolved_prompt_source_fp, DEFAULT_DICTIONARY_REFINE_PROMPT);
    // --stats-options / --freq-options select and shape the `qsv stats` / `qsv frequency`
    // output that `get_prompt` injects as `{{ stats }}` and `{{ frequency }}`, so changing
    // either changes the rendered prompt. `get_analysis_cache_key` already treats them as
    // cache-relevant; the completion key must too, or a re-run with different options is
    // answered from the completion generated against the old ones. Both accept a
    // `file:<path>` form whose CONTENTS are injected verbatim, so fingerprint that file the
    // same way --tag-vocab and --context-file are: the flag string alone does not change
    // when the file it points at is edited in place.
    let stats_options_fp = file_option_fingerprint(&args.flag_stats_options);
    let freq_options_fp = file_option_fingerprint(&args.flag_freq_options);
    // The five closed vocabularies are rendered into the prompts from Rust constants
    // (`content_type_vocab` / `concept_vocab` / `role_vocab` / `agg_vocab` / `unit_vocab` in
    // `get_prompt`'s context), not from the template file, so the template fingerprint above
    // does NOT cover them. Adding a token to `CONCEPT_VOCAB` changes what the LLM is asked to
    // choose from and must invalidate; without this, a cached completion keyed on unchanged
    // file content is replayed and the new token can never be emitted (#4538). Likewise for
    // `UCUM_UNIT_VOCAB` (#4525), whose rendering also carries each code's DISPLAY SYMBOL, so a
    // symbol-only edit moves the key too -- correctly, since the symbol is part of the prompt.
    // `CADENCE_VOCAB` is deliberately absent: it is computed deterministically from stats and
    // never injected into a prompt. The unit separator can't occur in a vocabulary token, so
    // distinct vocabularies can't collide by re-splitting across the joins.
    //
    // Only the COMPLETION key carries this. `get_analysis_cache_key` deliberately does NOT: it
    // keys the cached stats/frequency `AnalysisResults`, which no vocabulary can shape. The two
    // keys overlap only on the `file:` option fingerprints (roborev 4556) -- do not "restore"
    // symmetry here.
    let vocab_fp = vocab_fingerprint(
        &dictionary::content_type_vocab_list(),
        &dictionary::concept_vocab_list(),
        &dictionary::role_vocab_list(),
        &dictionary::agg_vocab_list(),
        &dictionary::unit_vocab_list(),
    );

    format!(
        "{file_hash};{prompt_file:?};{prompt_template_fp};{vocab_fp};{prompt_content:?};\
         {stats_options:?};{stats_options_fp};{freq_options:?};{freq_options_fp};{max_tokens};\
         {addl_props:?};{actual_model};{kind};{validity_flag};{language:?};{tag_vocab:?};\
         {tag_vocab_fp};{num_tags};{enum_threshold};{infer_content_type};{infer_null_values};\
         {sample_size};{fewshot_examples};{duckdb_enabled};{duckdb_path};{duckdb_binary_fp};\
         {tour_audience:?};{dictionary_fingerprint:?}{context_suffix}",
        prompt_file = args.flag_prompt_file,
        max_tokens = args.flag_max_tokens,
        addl_props = args.flag_addl_props,
        language = args.flag_language,
        // The EFFECTIVE (format-gated) audience, not the raw flag: an audience the
        // prompt ignores must share the no-audience key (identical prompt), and a
        // jsonschema run must never be satisfied by a no-tour completion cached
        // under another format (roborev 4454).
        tour_audience = effective_tour_audience(args),
        tag_vocab = args.flag_tag_vocab,
        num_tags = args.flag_num_tags,
        enum_threshold = args.flag_enum_threshold,
        infer_content_type = args.flag_infer_content_type,
        infer_null_values = args.flag_infer_null_values,
        sample_size = args.flag_sample_size,
        stats_options = args.flag_stats_options,
        freq_options = args.flag_freq_options,
        fewshot_examples = args.flag_fewshot_examples,
    )
}

fn get_analysis_cache_key(args: &Args, file_hash: &str) -> String {
    // The `file:<path>` form of --stats-options / --freq-options makes `perform_analysis`
    // read that file and store its CONTENTS in the cached `AnalysisResults`, but the flag
    // string does not change when the file it points at is edited. Without these
    // fingerprints an edited stats/frequency file keeps hitting the analysis cache, so a
    // completion-cache miss (which the content fingerprint in `get_cache_key_with_flag`
    // now correctly produces) would re-ask the LLM with the STALE analysis and store the
    // answer under a key asserting the new contents (roborev 4556).
    format!(
        "analysis_{:?}{:?}{:?}{:?}{}{}",
        file_hash,
        args.flag_stats_options,
        args.flag_freq_options,
        args.flag_enum_threshold,
        file_option_fingerprint(&args.flag_stats_options),
        file_option_fingerprint(&args.flag_freq_options),
    )
}

// Get the validity flag for a prompt
fn get_prompt_validity_flag(args: &Args, prompt_content: Option<&String>) -> String {
    let flags = PROMPT_VALIDITY_FLAGS.lock().unwrap();

    // Create a key for this prompt
    let prompt_key = if let Some(content) = prompt_content {
        format!("{:?}{:?}{}", args.arg_input, args.flag_prompt_file, content)
    } else {
        format!("{:?}{:?}", args.arg_input, args.flag_prompt_file)
    };

    // Return the validity flag, or "valid" if not found
    flags
        .get(&prompt_key)
        .cloned()
        .unwrap_or_else(|| "valid".to_string())
}

// Invalidate the validity flag for a prompt
fn invalidate_prompt_validity_flag(args: &Args, prompt_content: Option<&String>) {
    let mut flags = PROMPT_VALIDITY_FLAGS.lock().unwrap();

    // Create a key for this prompt
    let prompt_key = if let Some(content) = prompt_content {
        format!("{:?}{:?}{}", args.arg_input, args.flag_prompt_file, content)
    } else {
        format!("{:?}{:?}", args.arg_input, args.flag_prompt_file)
    };

    // Simply mark as invalid - no need for timestamps
    flags.insert(prompt_key, "invalid".to_string());
}

// this is a disk cache that can be used across qsv sessions
#[concurrent_cached(
    disk = true,
    ty = "cached::RedbCache<String, CompletionResponse>",
    key = "String",
    convert = r##"{ get_cache_key(args, kind, model) }"##,
    create = r##"{
        let cache_dir = DISKCACHE_DIR.get().unwrap();
        let diskcache_config = DISKCACHECONFIG.get().unwrap();
        let mut diskcache_builder = RedbCache::builder("describegpt")
            .disk_dir(cache_dir)
            .refresh_on_hit(diskcache_config.ttl_refresh)
            .durable(true);
        // A zero TTL disables time-based expiration (entries are cached
        // indefinitely). v3's RedbCache builder rejects .ttl(0), so only set a
        // TTL when it is non-zero; leaving it unset means "never expire".
        if !diskcache_config.ttl_secs.is_zero() {
            diskcache_builder = diskcache_builder.ttl(diskcache_config.ttl_secs);
        }
        let diskcache: RedbCache<String, CompletionResponse> = diskcache_builder
            .build()
            .expect("error building diskcache");
        log::info!("Disk cache created - dir: {cache_dir} - ttl: {ttl_secs:?}",
            ttl_secs = diskcache_config.ttl_secs);
        diskcache
    }"##,
    map_error = r##"|e| CliError::Other(format!("Diskcache Error: {e:?}"))"##,
    with_cached_flag = true
)]
fn get_diskcache_completion(
    args: &Args,
    client: &Client,
    model: &str,
    api_key: &str,
    // this unused_variable lint is a false positive as we use kind in the concurrent_cached macro
    #[allow(unused_variables)] kind: PromptType,
    messages: &serde_json::Value,
) -> Result<Return<CompletionResponse>, CliError> {
    Ok(Return::new(get_completion(
        args, client, model, api_key, messages, kind,
    )?))
}

// this is a redis cache that can be used across qsv sessions
#[concurrent_cached(
    ty = "cached::RedisCache<String, CompletionResponse>",
    key = "String",
    convert = r##"{ get_cache_key(args, kind, model) }"##,
    create = r##" {
        let redis_config = REDISCONFIG.get().unwrap();
        let mut rediscache_builder = RedisCache::builder("f")
            .namespace("descq")
            .refresh_on_hit(redis_config.ttl_refresh)
            .connection_string(&redis_config.conn_str)
            .connection_pool_max_size(redis_config.max_pool_size);
        // A zero TTL disables expiry (entries are cached indefinitely). v3's
        // RedisCache builder rejects .ttl(0); leaving it unset means "never expire".
        if !redis_config.ttl_secs.is_zero() {
            rediscache_builder = rediscache_builder.ttl(redis_config.ttl_secs);
        }
        let rediscache: RedisCache<String, CompletionResponse> = rediscache_builder
            .build()
            .expect("error building redis cache");
        log::info!("Redis cache created - conn_str: {conn_str} - refresh: {ttl_refresh} - ttl: {ttl_secs:?} - pool_size: {pool_size}",
            conn_str = redis_config.conn_str,
            ttl_refresh = redis_config.ttl_refresh,
            ttl_secs = redis_config.ttl_secs,
            pool_size = redis_config.max_pool_size);
        rediscache
    } "##,
    map_error = r##"|e| CliError::Other(format!("Redis Error: {e:?}"))"##,
    with_cached_flag = true
)]
fn get_redis_completion(
    args: &Args,
    client: &Client,
    model: &str,
    api_key: &str,
    #[allow(unused_variables)] kind: PromptType,
    messages: &serde_json::Value,
) -> Result<Return<CompletionResponse>, CliError> {
    Ok(Return::new(get_completion(
        args, client, model, api_key, messages, kind,
    )?))
}

// Cached analysis results for disk cache
#[concurrent_cached(
    disk = true,
    ty = "cached::RedbCache<String, AnalysisResults>",
    key = "String",
    convert = r##"{ get_analysis_cache_key(args, file_hash) }"##,
    create = r##"{
        let cache_dir = DISKCACHE_DIR.get().unwrap();
        let diskcache_config = DISKCACHECONFIG.get().unwrap();
        let mut diskcache_builder = RedbCache::builder("describegpt_analysis")
            .disk_dir(cache_dir)
            .refresh_on_hit(diskcache_config.ttl_refresh)
            .durable(true);
        // A zero TTL disables time-based expiration (entries are cached
        // indefinitely). v3's RedbCache builder rejects .ttl(0), so only set a
        // TTL when it is non-zero; leaving it unset means "never expire".
        if !diskcache_config.ttl_secs.is_zero() {
            diskcache_builder = diskcache_builder.ttl(diskcache_config.ttl_secs);
        }
        let diskcache: RedbCache<String, AnalysisResults> = diskcache_builder
            .build()
            .expect("error building analysis diskcache");
        log::info!("Analysis disk cache created - dir: {cache_dir} - ttl: {ttl_secs:?}",
            ttl_secs = diskcache_config.ttl_secs);
        diskcache
    }"##,
    map_error = r##"|e| CliError::Other(format!("Analysis Diskcache Error: {e:?}"))"##,
    with_cached_flag = true
)]
fn get_diskcache_analysis(
    args: &Args,
    #[allow(unused_variables)] file_hash: &str,
    input_path: &str,
) -> Result<Return<AnalysisResults>, CliError> {
    Ok(Return::new(perform_analysis(args, input_path)?))
}

// Cached analysis results for redis cache
#[concurrent_cached(
    ty = "cached::RedisCache<String, AnalysisResults>",
    key = "String",
    convert = r##"{ get_analysis_cache_key(args, file_hash) }"##,
    create = r##" {
        let redis_config = REDISCONFIG.get().unwrap();
        let mut rediscache_builder = RedisCache::builder("analysis")
            .namespace("descq")
            .refresh_on_hit(redis_config.ttl_refresh)
            .connection_string(&redis_config.conn_str)
            .connection_pool_max_size(redis_config.max_pool_size);
        // A zero TTL disables expiry (entries are cached indefinitely). v3's
        // RedisCache builder rejects .ttl(0); leaving it unset means "never expire".
        if !redis_config.ttl_secs.is_zero() {
            rediscache_builder = rediscache_builder.ttl(redis_config.ttl_secs);
        }
        let rediscache: RedisCache<String, AnalysisResults> = rediscache_builder
            .build()
            .expect("error building analysis redis cache");
        log::info!("Analysis Redis cache created - conn_str: {conn_str} - refresh: {ttl_refresh} - ttl: {ttl_secs:?} - pool_size: {pool_size}",
            conn_str = redis_config.conn_str,
            ttl_refresh = redis_config.ttl_refresh,
            ttl_secs = redis_config.ttl_secs,
            pool_size = redis_config.max_pool_size);
        rediscache
    } "##,
    map_error = r##"|e| CliError::Other(format!("Analysis Redis Error: {e:?}"))"##,
    with_cached_flag = true
)]
fn get_redis_analysis(
    args: &Args,
    #[allow(unused_variables)] file_hash: &str,
    input_path: &str,
) -> Result<Return<AnalysisResults>, CliError> {
    Ok(Return::new(perform_analysis(args, input_path)?))
}

/// Look up a cached completion response without triggering an API call.
/// Returns Some(CompletionResponse) on cache hit, None on cache miss.
fn lookup_cache(cache_type: &CacheType, cache_key: &str) -> Option<CompletionResponse> {
    let key = cache_key.to_string();
    match cache_type {
        CacheType::Disk | CacheType::Fresh => {
            GET_DISKCACHE_COMPLETION.cache_get(&key).ok().flatten()
        },
        CacheType::Redis => GET_REDIS_COMPLETION.cache_get(&key).ok().flatten(),
        CacheType::None => None,
    }
}

// Get output format (markdown is default)
fn get_output_format(args: &Args) -> CliResult<OutputFormat> {
    // Command-line flags take precedence over prompt file settings
    let format_str = if let Some(fmt) = &args.flag_format {
        fmt.clone()
    } else {
        get_prompt_file(args)?.format.clone()
    };

    match format_str.to_lowercase().as_str() {
        "markdown" | "md" => Ok(OutputFormat::Markdown),
        "tsv" => Ok(OutputFormat::Tsv),
        "json" => Ok(OutputFormat::Json),
        "toon" => Ok(OutputFormat::Toon),
        "jsonschema" | "json-schema" | "json_schema" => Ok(OutputFormat::JsonSchema),
        "semanticmd" | "semantic-md" | "semantic_md" => Ok(OutputFormat::SemanticMd),
        "okf" | "open-knowledge-format" | "open_knowledge_format" => Ok(OutputFormat::Okf),
        _ => fail_incorrectusage_clierror!(
            "Invalid format '{format_str}'. Must be one of: Markdown, TSV, JSON, TOON, \
             JSONSchema, SemanticMd, OKF"
        ),
    }
}

/// The tour audience the rendered prompt ACTUALLY carries: the `--tour-audience`
/// value only when the output format is `JSONSchema` (the only format that ships
/// `x-qsv.tour`), `None` otherwise. The single source of truth shared by prompt
/// rendering, the cache key and the emission gate, so a prompt and its cache
/// entry can never disagree about whether narration was requested — keying the
/// cache on the raw flag while rendering on the gated value would let a
/// no-tour completion cached under `--format json` satisfy a later
/// `--format jsonschema` run, silently dropping the tour (roborev 4454). An
/// unparseable `--format` maps to `None`; it hard-errors before any completion
/// anyway.
fn effective_tour_audience(args: &Args) -> Option<&str> {
    if matches!(get_output_format(args), Ok(OutputFormat::JsonSchema)) {
        args.flag_tour_audience.as_deref()
    } else {
        None
    }
}

// Generate TSV output file path for a given PromptKind
// Extracts filestem from base output path and appends .{kind}.tsv
fn get_tsv_output_path(base_output: &str, kind: PromptType) -> String {
    let path = Path::new(base_output);
    let filestem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(base_output);
    let kind_str = kind.to_string().to_lowercase();
    let filename = format!("{filestem}.{kind_str}.tsv");

    path.parent()
        .map(|p| p.join(&filename).to_string_lossy().to_string())
        .unwrap_or(filename)
}

// Unified function to handle cached completions
fn get_cached_completion(
    args: &Args,
    client: &Client,
    model: &str,
    api_key: &str,
    cache_type: &CacheType,
    kind: PromptType,
    messages: &serde_json::Value,
) -> CliResult<CompletionResponse> {
    match cache_type {
        CacheType::Disk => {
            let dc_result = get_diskcache_completion(args, client, model, api_key, kind, messages)?;
            if dc_result.was_cached() {
                print_status("    Disk cache hit!", None);
            }
            Ok(dc_result.into_inner())
        },
        CacheType::Redis => {
            let rc_result = get_redis_completion(args, client, model, api_key, kind, messages)?;
            if rc_result.was_cached() {
                print_status("    Redis cache hit!", None);
            }
            Ok(rc_result.into_inner())
        },
        CacheType::Fresh => {
            let fresh_result = get_completion(args, client, model, api_key, messages, kind)?;
            // Write the fresh answer over the cached one. Calling the cached function here
            // instead would keep a stale entry (a hit is never overwritten) or, on a miss,
            // make a second LLM call and cache that answer rather than this one.
            store_cached_completion(args, kind, model, &fresh_result);
            Ok(fresh_result)
        },
        CacheType::None => get_completion(args, client, model, api_key, messages, kind),
    }
}

/// Overwrite the cache entry for `kind` with `completion` (disk or Redis, whichever is active).
fn store_cached_completion(
    args: &Args,
    kind: PromptType,
    model: &str,
    completion: &CompletionResponse,
) {
    let key = get_cache_key(args, kind, model);
    let stored = if args.flag_redis_cache {
        GET_REDIS_COMPLETION
            .cache_set(key, completion.clone())
            .map(|_| ())
            .map_err(|e| format!("{e:?}"))
    } else {
        GET_DISKCACHE_COMPLETION
            .cache_set(key, completion.clone())
            .and_then(|_| GET_DISKCACHE_COMPLETION.flush())
            .map_err(|e| format!("{e:?}"))
    };
    if let Err(e) = stored {
        print_status(
            &format!("Warning: Cannot update cache entry for {kind}: {e}"),
            None,
        );
    }
}

/// Drop the cached `kind` completion when the LLM's dictionary answer matched none of the
/// columns, so a re-run asks the LLM again instead of replaying the unusable answer.
fn forget_unusable_dictionary(
    args: &Args,
    kind: PromptType,
    model: &str,
    cache_type: &CacheType,
    analysis_results: &AnalysisResults,
    completion: &CompletionResponse,
) {
    if cache_type == &CacheType::None {
        return;
    }
    // the same column names `build_combined_dictionary_entries` matches the answer against
    let Ok((stats_records, _)) = parse_stats_csv(&analysis_results.stats) else {
        return;
    };
    let field_names: Vec<String> = stats_records.into_iter().map(|r| r.field).collect();
    let unusable = !field_names.is_empty()
        && parse_llm_dictionary_response_quiet(
            &completion.response,
            &field_names,
            args.flag_infer_content_type,
        )
        .map_or(true, |fields| fields.is_empty());
    if unusable {
        remove_cache_entry_by_key(
            &get_cache_key(args, kind, model),
            args,
            kind,
            &format!(
                "Removed the unusable {kind} answer from the cache; a re-run asks the LLM again"
            ),
        );
    }
}

/// Unescape literal escape sequences emitted by the LLM (\n, \t, \", \', \`) and
/// append trailing blank lines. Used before rendering an LLM response as Markdown.
fn unescape_llm_output_str(s: &str) -> String {
    s.replace("\\n", "\n")
        .replace("\\t", "\t")
        .replace("\\\"", "\"")
        .replace("\\'", "'")
        .replace("\\`", "`")
        + "\n\n"
}

/// The `--null-text` configured for the `frequency` command via `--freq-options`,
/// or `frequency`'s default (`(NULL)`) when none is set. `frequency` writes the
/// null row's `value` with exactly this text; the dictionary date-format checks
/// pair it with the column null count to recognize that row.
///
/// When frequency data is supplied via a `file:`, the configured null text is
/// unknown, so the default `(NULL)` is assumed. A `file:`-backed CSV generated
/// with BOTH a custom `--null-text` AND `--pct-nulls` may therefore leave its
/// ranked null row among the date-format samples — a documented limitation of
/// `file:` input (see the `--freq-options` help).
fn configured_null_text(freq_options: &str) -> &str {
    let mut tokens = freq_options.split_whitespace();
    while let Some(tok) = tokens.next() {
        if let Some(val) = tok.strip_prefix("--null-text=") {
            return val;
        }
        if tok == "--null-text"
            && let Some(val) = tokens.next()
        {
            return val;
        }
    }
    "(NULL)"
}

fn build_combined_dictionary_entries(
    args: &Args,
    analysis_results: &AnalysisResults,
    completion_response: &CompletionResponse,
) -> CliResult<(
    Vec<dictionary::DictionaryEntry>,
    Vec<serde_json::Value>,
    Option<String>,
    Option<String>,
    Option<dictionary::TourProse>,
)> {
    let (stats_records, ordered_col_names) = parse_stats_csv(&analysis_results.stats)?;
    let frequency_records = parse_frequency_csv(&analysis_results.frequency)?;
    let avail_cols: IndexSet<String> = ordered_col_names.iter().cloned().collect();
    let addl_cols = determine_addl_cols(args, &avail_cols);
    let code_entries = generate_code_based_dictionary(
        &stats_records,
        &frequency_records,
        args.flag_enum_threshold,
        args.flag_num_examples,
        args.flag_truncate_str,
        &addl_cols,
        args.flag_infer_content_type,
    );
    let field_names: Vec<String> = code_entries.iter().map(|e| e.name.clone()).collect();
    let llm_fields = parse_llm_dictionary_response(
        &completion_response.response,
        &field_names,
        args.flag_infer_content_type,
    )
    .unwrap_or_default();
    let mut entries =
        combine_dictionary_entries(code_entries, &llm_fields, args.flag_infer_content_type);
    let null_text = configured_null_text(&args.flag_freq_options);
    // Classify the LLM's null-sentinel proposals against each column's real values.
    // A no-op unless the dictionary prompt asked for them (--infer-null-values).
    dictionary::apply_null_value_classification(
        &mut entries,
        &dictionary::null_value_proposals(&llm_fields, None),
        &frequency_records,
        null_text,
    );
    if args.flag_infer_content_type {
        // strip any LLM-inferred date/datetime strftime suffix that does not
        // actually parse the column's real values
        dictionary::validate_date_formats(&mut entries, &frequency_records, null_text);
        // reclassify a datetime column as date when its frequency-sampled
        // values are all at midnight (a date stored with a zero time-of-day)
        dictionary::downgrade_all_midnight_datetime_columns(
            &mut entries,
            &frequency_records,
            null_text,
        );
    }
    // LLM-inferred inter-column relationships, validated structurally against the
    // real field names. `synthesize` re-validates them against the data.
    let relationships =
        dictionary::parse_llm_relationships(&completion_response.response, &field_names);
    // Dataset-level grain (one-sentence "one row = one X") from the same response, plus the bare
    // entity noun viz renders in chart titles (issue #4321).
    let grain = dictionary::parse_llm_grain(&completion_response.response);
    let grain_unit = dictionary::parse_llm_grain_unit(&completion_response.response);
    // Guided-tour narration (--tour-audience) rides the same response; prose only,
    // filtered against the known step ids and real field names.
    let tour = dictionary::parse_llm_tour(&completion_response.response, &field_names);
    Ok((entries, relationships, grain, grain_unit, tour))
}

/// Two-pass variant: parse stats/frequency, parse BOTH the baseline (first-pass) and refine
/// (second-pass) LLM responses, then merge via `combine_dictionary_entries_with_baseline`
/// so the final entries inherit baseline Label/Description for any field the refine pass
/// omitted. Used by `run_dictionary_phase`'s `--two-pass` branch.
///
/// Relationships are taken from the FIRST-PASS response: the first pass renders the
/// relationship-aware `dictionary_prompt`, while the refine prompt only revisits
/// per-field Label/Description/Content Type.
fn build_combined_dictionary_entries_two_pass(
    args: &Args,
    analysis_results: &AnalysisResults,
    baseline_completion: &CompletionResponse,
    refine_completion: &CompletionResponse,
) -> CliResult<(
    Vec<dictionary::DictionaryEntry>,
    Vec<serde_json::Value>,
    Option<String>,
    Option<String>,
    Option<dictionary::TourProse>,
)> {
    let (stats_records, ordered_col_names) = parse_stats_csv(&analysis_results.stats)?;
    let frequency_records = parse_frequency_csv(&analysis_results.frequency)?;
    let avail_cols: IndexSet<String> = ordered_col_names.iter().cloned().collect();
    let addl_cols = determine_addl_cols(args, &avail_cols);
    let code_entries = generate_code_based_dictionary(
        &stats_records,
        &frequency_records,
        args.flag_enum_threshold,
        args.flag_num_examples,
        args.flag_truncate_str,
        &addl_cols,
        args.flag_infer_content_type,
    );
    let field_names: Vec<String> = code_entries.iter().map(|e| e.name.clone()).collect();
    let baseline_fields = parse_llm_dictionary_response(
        &baseline_completion.response,
        &field_names,
        args.flag_infer_content_type,
    )
    .unwrap_or_default();
    let refine_fields = parse_llm_dictionary_response(
        &refine_completion.response,
        &field_names,
        args.flag_infer_content_type,
    )
    .unwrap_or_default();
    let mut entries = combine_dictionary_entries_with_baseline(
        code_entries,
        &baseline_fields,
        &refine_fields,
        args.flag_infer_content_type,
    );
    // The refine prompt never asks for null sentinels, so an omitted list there means
    // "not re-stated", not "retracted" - `null_value_proposals` keeps the baseline's.
    dictionary::apply_null_value_classification(
        &mut entries,
        &dictionary::null_value_proposals(&baseline_fields, Some(&refine_fields)),
        &frequency_records,
        configured_null_text(&args.flag_freq_options),
    );
    if args.flag_infer_content_type {
        let null_text = configured_null_text(&args.flag_freq_options);
        // strip any LLM-inferred date/datetime strftime suffix that does not
        // actually parse the column's real values
        dictionary::validate_date_formats(&mut entries, &frequency_records, null_text);
        // reclassify a datetime column as date when its frequency-sampled
        // values are all at midnight (a date stored with a zero time-of-day)
        dictionary::downgrade_all_midnight_datetime_columns(
            &mut entries,
            &frequency_records,
            null_text,
        );
    }
    let relationships =
        dictionary::parse_llm_relationships(&baseline_completion.response, &field_names);
    // Grain, like relationships, is taken from the first-pass (relationship-aware) response.
    // The refine prompt never revisits either, so `grain_unit` — and the guided-tour
    // narration (--tour-audience) — must come from the same pass.
    let grain = dictionary::parse_llm_grain(&baseline_completion.response);
    let grain_unit = dictionary::parse_llm_grain_unit(&baseline_completion.response);
    let tour = dictionary::parse_llm_tour(&baseline_completion.response, &field_names);
    Ok((entries, relationships, grain, grain_unit, tour))
}

/// Produce the prettified first-pass dictionary JSON string used as `{{ first_pass_dictionary }}`
/// context for the refine prompt AND as the input to the `DictionaryRefine` cache-key
/// fingerprint.
///
/// Critically, this STRIPS the `attribution` field that `format_dictionary_json` always emits.
/// `format_dictionary_json` sets `attribution` to the literal placeholder
/// `"{GENERATED_BY_SIGNATURE}"`, and the user-facing emit paths
/// (`format_dictionary_phase` / `emit_dictionary_context_only`) expand it via
/// `replace_attribution_placeholder`, which injects a live `chrono::Utc::now()` timestamp
/// and the full process `command_line`. If we did the same expansion here, every invocation
/// would produce a different `FIRST_PASS_DICT_JSON` string even for byte-identical first-pass
/// dictionary content — and since the refine-cache key is fingerprinted from that string,
/// the refine cache would effectively never hit, forcing a fresh second LLM call on every run.
///
/// Stripping the field entirely (rather than leaving the unexpanded placeholder) also keeps
/// the JSON the LLM sees free of bookkeeping noise — attribution metadata is for the
/// user-facing output, not the refine prompt context.
fn build_first_pass_dictionary_json_string(
    args: &Args,
    combined_entries: &[dictionary::DictionaryEntry],
) -> String {
    // The intermediate first-pass JSON the refine prompt sees never carries
    // relationships — they are inferred once and emitted only in the final output.
    let mut dictionary_json = formatters::format_dictionary_json(
        combined_entries,
        args.flag_enum_threshold,
        args.flag_num_examples,
        args.flag_truncate_str,
        args.flag_infer_content_type,
        &[],
    );
    if let Some(obj) = dictionary_json.as_object_mut() {
        obj.remove("attribution");
    }
    serde_json::to_string_pretty(&dictionary_json).unwrap_or_default()
}

/// Insert `detected_language` / `detected_language_code` / `detected_language_confidence`
/// into a dictionary JSON object when dataset-content language detection succeeded.
/// No-op otherwise, preserving byte-identical legacy output (same contract as the
/// conditional `relationships` emission).
fn inject_detected_language(obj: &mut serde_json::Map<String, serde_json::Value>) {
    inject_detected_language_value(obj, DATASET_LANGUAGE.get().and_then(Option::as_ref));
}

/// Map a resolved `--language` value (an English language name like "Spanish", a
/// whatlang ISO 639-3 detection code like "spa", or a BCP-47 tag) to the BCP-47
/// tag of one of viz's curated UI locales. `x-qsv.tour.language` must be BCP-47:
/// viz honors tour overrides only when the tag prefix-matches the active UI
/// locale (`tour_spec_language_matches` in viz.rs) — writing "Spanish" there
/// would silently drop ALL overrides. Unmappable values ("Pirate", "Valley
/// Girl") yield `None` and the field is omitted; viz treats an absent language
/// as "en", the right default for English-register novelty dialects.
///
/// describegpt is compiled without viz (e.g. the qsvdp binary), so this cannot
/// call `viz_i18n`; the inline table mirrors `viz_i18n::LOCALES` (`bcp47` +
/// `english_name` + aliases) and is cross-checked against it by a cfg-gated unit
/// test so drift is caught in any `all_features` test run.
fn tour_language_bcp47(language: Option<&str>) -> Option<&'static str> {
    const LANG_TO_BCP47: [(&str, &[&str]); 8] = [
        ("en", &["english", "eng"]),
        ("es", &["spanish", "spa", "espanol", "español"]),
        ("fr", &["french", "fra", "francais", "français"]),
        ("de", &["german", "deu", "deutsch"]),
        ("it", &["italian", "ita", "italiano"]),
        (
            "pt-BR",
            &[
                "brazilian portuguese",
                "portuguese",
                "por",
                "pt",
                "portugues",
                "português",
            ],
        ),
        ("ja", &["japanese", "jpn"]),
        (
            "zh-CN",
            &["simplified chinese", "chinese", "zho", "cmn", "zh"],
        ),
    ];
    // Normalize before matching: case-insensitive, underscore-form tags ("pt_BR")
    // folded to hyphens (roborev 4449). A regional tag with no curated entry falls
    // back to its base subtag ("es-MX" -> "es"), but the fallback matches curated
    // BCP-47 tags ONLY, never aliases — the same load-bearing restriction as
    // viz_i18n::parse_lang: following aliases would stamp "pt-PT" as pt-BR and
    // "zh-Hant" as zh-CN, silently claiming a dialect/script the prose isn't in.
    // Those fall through to None (language omitted) instead (roborev 4454).
    let needle = language?.trim().to_lowercase().replace('_', "-");
    LANG_TO_BCP47
        .iter()
        .find(|(bcp47, aliases)| {
            bcp47.to_lowercase() == needle || aliases.contains(&needle.as_str())
        })
        .map(|(bcp47, _)| *bcp47)
        .or_else(|| {
            let (base, _) = needle.split_once('-')?;
            LANG_TO_BCP47
                .iter()
                .find(|(bcp47, _)| bcp47.to_lowercase() == base)
                .map(|(bcp47, _)| *bcp47)
        })
}

/// Assemble the `x-qsv.tour` object from LLM prose plus a Rust-built envelope.
/// `version` MUST be the integer `1`: viz's `parse_tour_spec` discards the whole
/// block on any other type or value (deliberately — a contract revision can
/// never half-apply). Map insertion order is preserved (`serde_json`
/// `preserve_order`), so overrides emit in on-screen step order and panels in
/// dataset column order — regenerated sidecars diff cleanly.
fn build_tour_value(
    audience: &str,
    language: Option<&'static str>,
    generated_by: &str,
    prose: &dictionary::TourProse,
) -> serde_json::Value {
    let prose_map = |pairs: &[(String, String)]| {
        serde_json::Value::Object(
            pairs
                .iter()
                .map(|(k, v)| (k.clone(), json!(v)))
                .collect::<serde_json::Map<String, serde_json::Value>>(),
        )
    };
    let mut tour = serde_json::Map::new();
    tour.insert("version".to_string(), json!(1_i64));
    tour.insert("audience".to_string(), json!(audience));
    if let Some(lang) = language {
        tour.insert("language".to_string(), json!(lang));
    }
    tour.insert("generated_by".to_string(), json!(generated_by));
    if !prose.overrides.is_empty() {
        tour.insert("overrides".to_string(), prose_map(&prose.overrides));
    }
    if !prose.panels.is_empty() {
        tour.insert("panels".to_string(), prose_map(&prose.panels));
    }
    serde_json::Value::Object(tour)
}

/// Pure worker for `inject_detected_language`, split out so unit tests can exercise
/// both branches without setting the process-wide `DATASET_LANGUAGE` `OnceLock`.
fn inject_detected_language_value(
    obj: &mut serde_json::Map<String, serde_json::Value>,
    detected: Option<&(String, String, f64)>,
) {
    if let Some((lang, code, confidence)) = detected {
        obj.insert("detected_language".to_string(), json!(lang));
        obj.insert("detected_language_code".to_string(), json!(code));
        obj.insert(
            "detected_language_confidence".to_string(),
            json!((confidence * 10_000.0).round() / 10_000.0),
        );
    }
}

/// Build the user-facing dictionary JSON document: the `format_dictionary_json` shape
/// plus the conditionally-emitted dataset-language fields. All user-facing dictionary
/// emit paths go through this; `build_first_pass_dictionary_json_string` deliberately
/// does NOT (the refine-prompt context and its cache-key fingerprint must stay free of
/// bookkeeping fields).
fn build_output_dictionary_json(
    args: &Args,
    combined_entries: &[dictionary::DictionaryEntry],
    relationships: &[serde_json::Value],
) -> serde_json::Value {
    let mut dictionary_json = formatters::format_dictionary_json(
        combined_entries,
        args.flag_enum_threshold,
        args.flag_num_examples,
        args.flag_truncate_str,
        args.flag_infer_content_type,
        relationships,
    );
    if let Some(obj) = dictionary_json.as_object_mut() {
        inject_detected_language(obj);
    }
    dictionary_json
}

fn emit_dictionary_context_only(
    args: &Args,
    combined_entries: &[dictionary::DictionaryEntry],
    relationships: &[serde_json::Value],
) -> CliResult<()> {
    // The attribution placeholder is left unfilled, as every format's stash does: the filled-in
    // attribution carries the command line and a timestamp, and this JSON is fingerprinted
    // into the Prompt cache key, so a --prompt answer would never be served from the cache.
    let dictionary_json = build_output_dictionary_json(args, combined_entries, relationships);
    DATA_DICTIONARY_JSON.get_or_init(|| serde_json::to_string_pretty(&dictionary_json).unwrap());
    Ok(())
}

/// Full Dictionary phase output across JSON/TOON/TSV/Markdown/JSONSchema formats.
///
/// Takes pre-built `combined_entries` rather than re-parsing `analysis_results +
/// completion_response` so the same emit path serves both the single-pass flow
/// (`process_phase_output` builds entries from one completion) and the two-pass flow
/// (`run_dictionary_phase` builds entries by merging baseline + refine completions via
/// `combine_dictionary_entries_with_baseline`).
///
/// `relationships` carries the LLM-inferred inter-column relationships; it is empty
/// unless the dictionary prompt inferred any.
///
/// `grain_unit` is the bare entity noun behind `grain` ("311 service request"), which
/// `viz smart` renders verbatim in chart titles. It rides only in the JSON Schema output —
/// the SemanticMd/OKF documents render the human-readable `grain` sentence instead, and
/// viz consumes JSON Schema.
///
/// `tour` is the LLM-authored guided-tour narration (`--tour-audience`); like
/// `grain_unit` it rides only in the JSON Schema output, as `x-qsv.tour`.
#[allow(clippy::too_many_arguments)]
fn format_dictionary_phase(
    kind: PromptType,
    args: &Args,
    combined_entries: &[dictionary::DictionaryEntry],
    relationships: &[serde_json::Value],
    grain: Option<&str>,
    grain_unit: Option<&str>,
    tour: Option<&dictionary::TourProse>,
    completion_response: &CompletionResponse,
    total_json_output: &mut serde_json::Value,
    model: &str,
    base_url: &str,
    output_format: OutputFormat,
) -> CliResult<()> {
    if matches!(output_format, OutputFormat::SemanticMd | OutputFormat::Okf) {
        // Render the semantic-md or OKF data dictionary document. The dataset description
        // (from --description) and tags frontmatter (from --tags) are folded in by
        // `finalize_structured_output`, which substitutes the `{DATASET_DESCRIPTION}`
        // and `{SEMANTICMD_TAGS}`/`{OKF_TAGS}` placeholders the template leaves behind.
        let shared = SharedRenderCtx::new(args, model, base_url, PromptType::Dictionary);
        let mut semanticmd_output = if output_format == OutputFormat::Okf {
            render_okf_body(args, combined_entries, grain, model, base_url, &shared)?
        } else {
            render_semanticmd_body(args, combined_entries, grain, model, base_url, &shared)?
        };
        // Belt-and-suspenders: also substitute any literal {GENERATED_BY_SIGNATURE} that
        // may have leaked through from a custom template.
        semanticmd_output = replace_attribution_placeholder(
            &semanticmd_output,
            args,
            model,
            base_url,
            AttributionFormat::Markdown,
            PromptType::Dictionary,
        );
        // Downstream Description/Tags prompts read `DATA_DICTIONARY_JSON` as the
        // `{{ dictionary }}` Mini-Jinja variable, whose contract is the dictionary-entries
        // shape from `format_dictionary_json` — cache it regardless of output format so
        // `--description`/`--tags --format semanticmd` feed the LLM the same context.
        let dictionary_json = build_output_dictionary_json(args, combined_entries, relationships);
        DATA_DICTIONARY_JSON
            .get_or_init(|| serde_json::to_string_pretty(&dictionary_json).unwrap());
        // Stash the rendered doc for `finalize_structured_output` to post-process and emit.
        total_json_output[kind.to_string()] = json!({
            "response": semanticmd_output,
            "reasoning": completion_response.reasoning,
            "token_usage": completion_response.token_usage,
        });
    } else if output_format == OutputFormat::JsonSchema {
        // Build the draft 2020-12 JSON Schema base. The final emission (with any
        // --description / --tags integration) happens in `finalize_structured_output`,
        // which reads back what we stash under `total_json_output[kind]["response"]`.
        let input_filename = args.arg_input.as_deref().map_or("input", |p| {
            std::path::Path::new(p)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(p)
        });
        let schema_value = formatters::format_dictionary_jsonschema(
            combined_entries,
            input_filename,
            args.flag_enum_threshold,
            args.flag_num_examples,
            args.flag_truncate_str,
            args.flag_infer_content_type,
            args.flag_allow_extra_cols,
            args.flag_strict_dates,
            grain,
            grain_unit,
            relationships,
        );
        let attribution = replace_attribution_placeholder(
            "{GENERATED_BY_SIGNATURE}",
            args,
            model,
            base_url,
            AttributionFormat::Markdown,
            PromptType::Dictionary,
        );
        // Re-emit the schema with the attribution baked into `x-qsv.generated_by`
        // (the formatter writes the literal placeholder; replace it once here so we
        // don't have to thread args/model/base_url through the formatter).
        let mut schema_value = schema_value;
        if let Some(x_qsv) = schema_value
            .get_mut("x-qsv")
            .and_then(serde_json::Value::as_object_mut)
        {
            x_qsv.insert("generated_by".to_string(), json!(attribution));
            inject_detected_language(x_qsv);
            // Guided-tour narration (--tour-audience). The LLM contributed prose only;
            // the envelope (integer version 1, audience, BCP-47 language, provenance)
            // is built here so a model can never poison it. Gated on the flag AND on
            // usable prose so a flag-less run stays byte-identical.
            if let (Some(audience), Some(prose)) = (effective_tour_audience(args), tour) {
                x_qsv.insert(
                    "tour".to_string(),
                    build_tour_value(
                        audience,
                        tour_language_bcp47(args.flag_language.as_deref()),
                        &format!(
                            "qsv describegpt v{version} · {model}",
                            version = util::CARGO_PKG_VERSION
                        ),
                        prose,
                    ),
                );
            }
        }
        // Downstream Description/Tags prompts read `DATA_DICTIONARY_JSON` as the
        // `{{ dictionary }}` Mini-Jinja variable, and that variable's contract is the
        // dictionary-entries shape produced by `format_dictionary_json` — NOT a JSON
        // Schema scaffold. Cache that shape regardless of the chosen output format
        // so `--description --format jsonschema` and `--tags --format jsonschema`
        // feed the LLM the same context every other format does. The schema document
        // stays in `total_json_output[Dictionary]["response"]` for
        // `finalize_structured_output` to consume.
        let dictionary_json = build_output_dictionary_json(args, combined_entries, relationships);
        DATA_DICTIONARY_JSON
            .get_or_init(|| serde_json::to_string_pretty(&dictionary_json).unwrap());
        total_json_output[kind.to_string()] = json!({
            "response": schema_value,
            "reasoning": completion_response.reasoning,
            "token_usage": completion_response.token_usage,
        });
    } else if output_format == OutputFormat::Json || output_format == OutputFormat::Toon {
        let mut dictionary_json =
            build_output_dictionary_json(args, combined_entries, relationships);
        // Stash before the attribution placeholder is filled in, as every other format
        // does: the filled-in attribution carries the command line and a timestamp, and
        // this JSON is fingerprinted into the Description/Tags/Prompt cache keys, so those
        // phases would never hit the cache.
        DATA_DICTIONARY_JSON
            .get_or_init(|| serde_json::to_string_pretty(&dictionary_json).unwrap());
        if let Some(attribution) = dictionary_json.get_mut("attribution")
            && let Some(attr_str) = attribution.as_str()
        {
            *attribution = json!(replace_attribution_placeholder(
                attr_str,
                args,
                model,
                base_url,
                AttributionFormat::Markdown,
                PromptType::Dictionary
            ));
        }
        total_json_output[kind.to_string()] = json!({
            "response": dictionary_json,
            "reasoning": completion_response.reasoning,
            "token_usage": completion_response.token_usage,
        });
    } else if output_format == OutputFormat::Tsv {
        let mut tsv_output =
            formatters::format_dictionary_tsv(combined_entries, args.flag_infer_content_type);
        tsv_output.push_str(&format_token_usage_comments(
            &completion_response.reasoning,
            &completion_response.token_usage,
        ));
        let dictionary_json = build_output_dictionary_json(args, combined_entries, relationships);
        DATA_DICTIONARY_JSON
            .get_or_init(|| serde_json::to_string_pretty(&dictionary_json).unwrap());
        if let Some(output) = &args.flag_output {
            let tsv_path = get_tsv_output_path(output, kind);
            fs::write(&tsv_path, tsv_output.as_bytes())?;
        } else {
            print!("{tsv_output}");
        }
    } else {
        let addl_col_names = formatters::extract_ordered_addl_cols(combined_entries);
        // Compute attribution + timestamp once per phase so the body footer's attribution
        // matches the wrapper's `{{ generated_by_signature }}` / `{{ timestamp }}` byte for byte.
        let shared = SharedRenderCtx::new(args, model, base_url, PromptType::Dictionary);
        let mut markdown_output = render_dictionary_md_body(
            args,
            combined_entries,
            &addl_col_names,
            model,
            base_url,
            &shared,
        )?;
        // Belt-and-suspenders: also substitute any literal {GENERATED_BY_SIGNATURE} that may
        // have leaked through from a custom dictionary prompt or template.
        markdown_output = replace_attribution_placeholder(
            &markdown_output,
            args,
            model,
            base_url,
            AttributionFormat::Markdown,
            PromptType::Dictionary,
        );
        let formatted_output = render_markdown_template(
            kind,
            args,
            &markdown_output,
            &completion_response.reasoning,
            &completion_response.token_usage,
            model,
            base_url,
            &shared,
        )?;
        let dictionary_json = build_output_dictionary_json(args, combined_entries, relationships);
        DATA_DICTIONARY_JSON
            .get_or_init(|| serde_json::to_string_pretty(&dictionary_json).unwrap());
        if let Some(output) = &args.flag_output {
            fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(output)?
                .write_all(formatted_output.as_bytes())?;
        } else {
            println!("{formatted_output}");
        }
    }
    Ok(())
}

/// Non-dictionary phase output to JSON (accumulates into `total_json_output`).
fn format_phase_json(
    kind: PromptType,
    args: &Args,
    completion_response: &CompletionResponse,
    total_json_output: &mut serde_json::Value,
) {
    total_json_output[kind.to_string()] =
        if kind == PromptType::Description || kind == PromptType::Prompt {
            json!({
                "response": completion_response.response,
                "reasoning": completion_response.reasoning,
                "token_usage": completion_response.token_usage,
            })
        } else {
            let mut output_value =
                if let Ok(json_value) = extract_json_from_output(&completion_response.response) {
                    json!({
                        "response": json_value,
                        "reasoning": completion_response.reasoning,
                        "token_usage": completion_response.token_usage,
                    })
                } else {
                    json!({
                        "response": completion_response.response,
                        "reasoning": completion_response.reasoning,
                        "token_usage": completion_response.token_usage,
                    })
                };
            if kind == PromptType::Tags
                && let Some(obj) = output_value.as_object_mut()
            {
                obj.insert("num_tags".to_string(), json!(args.flag_num_tags));
                obj.insert(
                    "tag_vocab".to_string(),
                    match &args.flag_tag_vocab {
                        Some(path) => json!(path.as_str()),
                        None => serde_json::Value::Null,
                    },
                );
            }
            output_value
        };
}

/// Non-dictionary phase output to TSV.
fn format_phase_tsv(
    kind: PromptType,
    args: &Args,
    completion_response: &CompletionResponse,
) -> CliResult<()> {
    let tsv_output = if kind == PromptType::Description {
        format_description_tsv(
            &completion_response.response,
            &completion_response.reasoning,
            &completion_response.token_usage,
        )
    } else if kind == PromptType::Prompt {
        format_prompt_tsv(
            &completion_response.response,
            &completion_response.reasoning,
            &completion_response.token_usage,
        )
    } else if kind == PromptType::Tags {
        let tags_json = match extract_json_from_output(&completion_response.response) {
            Ok(json_value) => json_value,
            Err(_) => json!({"tags": []}),
        };
        format_tags_tsv(
            &tags_json,
            &completion_response.reasoning,
            &completion_response.token_usage,
        )
    } else {
        format_description_tsv(
            &completion_response.response,
            &completion_response.reasoning,
            &completion_response.token_usage,
        )
    };
    if let Some(output) = &args.flag_output {
        let tsv_path = get_tsv_output_path(output, kind);
        fs::write(&tsv_path, tsv_output.as_bytes())?;
    } else {
        print!("{tsv_output}");
    }
    Ok(())
}

/// Non-dictionary phase output to TOON (accumulates into `total_json_output`;
/// TOON encoding happens later by the caller).
fn format_phase_toon(
    kind: PromptType,
    args: &Args,
    completion_response: &CompletionResponse,
    total_json_output: &mut serde_json::Value,
    model: &str,
    base_url: &str,
) {
    total_json_output[kind.to_string()] = if kind == PromptType::Description
        || kind == PromptType::Prompt
    {
        json!({
            "response": completion_response.response,
            "reasoning": completion_response.reasoning,
            "token_usage": completion_response.token_usage,
        })
    } else {
        let mut response_value = completion_response.response.clone();
        let mut attribution_value = serde_json::Value::Null;
        if kind == PromptType::Tags {
            if let Some(attr_start) = response_value.find("Generated by") {
                let attribution_text = response_value[attr_start..].trim().to_string();
                response_value = response_value[..attr_start].trim().to_string();
                attribution_value = json!(attribution_text);
            } else if response_value.contains("{GENERATED_BY_SIGNATURE}") {
                let attribution_text = replace_attribution_placeholder(
                    "{GENERATED_BY_SIGNATURE}",
                    args,
                    model,
                    base_url,
                    AttributionFormat::Markdown,
                    PromptType::Tags,
                );
                response_value = response_value
                    .replace("{GENERATED_BY_SIGNATURE}", "")
                    .trim()
                    .to_string();
                attribution_value = json!(attribution_text);
            }
        }
        let mut output_value = if let Ok(json_value) = extract_json_from_output(&response_value) {
            json!({
                "response": json_value,
                "reasoning": completion_response.reasoning,
                "token_usage": completion_response.token_usage,
            })
        } else {
            json!({
                "response": response_value,
                "reasoning": completion_response.reasoning,
                "token_usage": completion_response.token_usage,
            })
        };
        if kind == PromptType::Tags
            && let Some(obj) = output_value.as_object_mut()
        {
            obj.insert("num_tags".to_string(), json!(args.flag_num_tags));
            obj.insert(
                "tag_vocab".to_string(),
                match &args.flag_tag_vocab {
                    Some(path) => json!(path.as_str()),
                    None => serde_json::Value::Null,
                },
            );
            if attribution_value != serde_json::Value::Null {
                obj.insert("attribution".to_string(), attribution_value);
            }
        }
        output_value
    };
}

fn format_phase_markdown(
    kind: PromptType,
    args: &Args,
    completion_response: &CompletionResponse,
    is_sql_response: bool,
    model: &str,
    base_url: &str,
) -> CliResult<()> {
    debug_assert!(
        !is_sql_response || kind == PromptType::Prompt,
        "is_sql_response must only be set for PromptType::Prompt, got kind={kind:?}"
    );
    let mut formatted_output = unescape_llm_output_str(&completion_response.response);
    if kind == PromptType::Prompt && is_sql_response {
        formatted_output = {
            let input_path = args.arg_input.as_deref().unwrap_or("input.csv");
            if READ_CSV_AUTO_REGEX.is_match(&formatted_output) {
                READ_CSV_AUTO_REGEX
                    .replace_all(
                        &formatted_output,
                        // a path can contain `$`
                        regex::NoExpand(&crate::config::duckdb_read_csv_call(Path::new(
                            input_path,
                        ))),
                    )
                    .into_owned()
            } else {
                formatted_output.replace(INPUT_TABLE_NAME, "_t_1")
            }
        };
    }
    let shared = SharedRenderCtx::new(args, model, base_url, kind);
    let rendered = render_markdown_template(
        kind,
        args,
        &formatted_output,
        &completion_response.reasoning,
        &completion_response.token_usage,
        model,
        base_url,
        &shared,
    )?;
    if let Some(output) = &args.flag_output {
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(output)?
            .write_all(rendered.as_bytes())?;
    } else {
        println!("{rendered}");
    }
    Ok(())
}

/// Process the output of a single inference phase.
/// Extracted from `run_inference_options::process_output` for reuse by --process-response.
///
/// Dictionary kinds build `combined_entries` from the single `completion_response` here
/// (the single-pass and `--process-response` flows). The two-pass flow does NOT route the
/// refined output through this function: `run_dictionary_phase` calls the refactored
/// `format_dictionary_phase` / `emit_dictionary_context_only` directly with pre-merged
/// baseline+refine entries, because routing through here would lose the baseline values
/// for any field the refine pass omitted.
#[allow(clippy::too_many_arguments)]
fn process_phase_output(
    kind: PromptType,
    completion_response: &CompletionResponse,
    total_json_output: &mut serde_json::Value,
    args: &Args,
    analysis_results: &AnalysisResults,
    model: &str,
    base_url: &str,
    output_format: OutputFormat,
) -> CliResult<()> {
    // A description is shown as plain text (the viz Data Schematic drawer, a catalog's abstract),
    // where a `$\times$` from an LLM that writes LaTeX reads as noise (issue #4689). Cleaned here,
    // the one point every Description passes through: a fresh completion, a cache replay and an
    // MCP `--process-response` alike.
    let cleaned;
    let completion_response = if kind == PromptType::Description {
        cleaned = CompletionResponse {
            response: replace_latex_symbols(&completion_response.response),
            ..completion_response.clone()
        };
        &cleaned
    } else {
        completion_response
    };
    // Dictionary when --prompt is active: generate dictionary JSON for prompt context, no output.
    if kind == PromptType::Dictionary && args.flag_prompt.is_some() {
        let (combined_entries, relationships, _grain, _grain_unit, _tour) =
            build_combined_dictionary_entries(args, analysis_results, completion_response)?;
        return emit_dictionary_context_only(args, &combined_entries, &relationships);
    }

    if kind == PromptType::Dictionary {
        let (combined_entries, relationships, grain, grain_unit, tour) =
            build_combined_dictionary_entries(args, analysis_results, completion_response)?;
        return format_dictionary_phase(
            kind,
            args,
            &combined_entries,
            &relationships,
            grain.as_deref(),
            grain_unit.as_deref(),
            tour.as_ref(),
            completion_response,
            total_json_output,
            model,
            base_url,
            output_format,
        );
    }

    let is_sql_response = kind == PromptType::Prompt
        && args.flag_sql_results.is_some()
        && completion_response.response.contains("```sql");

    // SQL responses (for any requested output format) always fall through to the markdown
    // helper, which renders the SQL block and handles the read_csv_auto / INPUT_TABLE_NAME
    // rewrite. Markdown requests also land there. The match is exhaustive on (OutputFormat,
    // is_sql_response) so adding a new OutputFormat variant is a compile error here,
    // forcing an explicit routing decision.
    match (output_format, is_sql_response) {
        (
            OutputFormat::Json
            | OutputFormat::JsonSchema
            | OutputFormat::SemanticMd
            | OutputFormat::Okf,
            false,
        ) => {
            // JsonSchema, SemanticMd and OKF reuse the JSON accumulator for Description/Tags so
            // `finalize_structured_output` can fold their LLM responses into the schema's
            // top-level `description` / `x-qsv.tags` (JsonSchema) or the document's
            // `# Dataset` description / frontmatter tags (SemanticMd / OKF).
            format_phase_json(kind, args, completion_response, total_json_output);
            Ok(())
        },
        (OutputFormat::Tsv, false) => format_phase_tsv(kind, args, completion_response),
        (OutputFormat::Toon, false) => {
            format_phase_toon(
                kind,
                args,
                completion_response,
                total_json_output,
                model,
                base_url,
            );
            Ok(())
        },
        (OutputFormat::Markdown, _)
        | (
            OutputFormat::Json
            | OutputFormat::Tsv
            | OutputFormat::Toon
            | OutputFormat::JsonSchema
            | OutputFormat::SemanticMd
            | OutputFormat::Okf,
            true,
        ) => format_phase_markdown(
            kind,
            args,
            completion_response,
            is_sql_response,
            model,
            base_url,
        ),
    }
}

/// Build the messages JSON array sent to the LLM API for a single inference phase.
/// Incorporates the system prompt, optional data-dictionary context, optional session
/// state (for refinement / follow-up prompts), and the user prompt.
fn build_inference_messages(
    prompt: &str,
    system_prompt: &str,
    dictionary_completion: &str,
    session_state: Option<&SessionState>,
) -> serde_json::Value {
    let mut messages: Vec<serde_json::Value> = Vec::new();

    // Start with system prompt
    messages.push(json!({"role": "system", "content": system_prompt}));

    // Add dictionary completion if present
    if !dictionary_completion.is_empty() {
        messages.push(json!({
            "role": "assistant",
            "content": format!("The following is the Data Dictionary for the Dataset:\n\n{dictionary_completion}")
        }));
    }

    // Add session context if present
    if let Some(session) = session_state {
        // Add summary if present
        if let Some(ref summary) = session.summary {
            messages.push(json!({
                "role": "system",
                "content": format!("Previous conversation summary:\n\n{summary}")
            }));
        }

        let is_refinement = !session.messages.is_empty();

        // Add baseline SQL if this is a refinement request
        if is_refinement {
            let baseline_sql_used = if let Some(ref baseline_sql) = session.baseline_sql
                && !baseline_sql.trim().is_empty()
            {
                messages.push(json!({
                    "role": "assistant",
                    "content": format!("The baseline SQL query we are refining is:\n\n```sql\n{baseline_sql}\n```\n\nIMPORTANT: You must refine and modify this existing SQL query based on the user's request. Do NOT create a completely new query. Modify the baseline query to incorporate the requested changes.")
                }));
                true
            } else {
                false
            };

            // If no baseline SQL in state but we have messages, try to extract it from the last
            // assistant message
            if !baseline_sql_used
                && let Some(last_msg) = session
                    .messages
                    .iter()
                    .rev()
                    .find(|m| m.role == "assistant")
                && let Some(sql) = regex_oncelock!(r"(?s)```sql\s*\n(.*?)\n\s*```")
                    .captures(&last_msg.content)
                    .and_then(|caps| caps.get(1).map(|m| m.as_str().trim().to_string()))
                && !sql.is_empty()
            {
                messages.push(json!({
                    "role": "assistant",
                    "content": format!("The baseline SQL query we are refining is:\n\n```sql\n{sql}\n```\n\nIMPORTANT: You must refine and modify this existing SQL query based on the user's request. Do NOT create a completely new query. Modify the baseline query to incorporate the requested changes.")
                }));
            }
        }

        // Add recent messages (within sliding window)
        for msg in &session.messages {
            messages.push(json!({
                "role": msg.role,
                "content": msg.content
            }));
        }

        // Add SQL results if available (for refinement context)
        if is_refinement && let Some(ref results) = session.sql_results {
            messages.push(json!({
                "role": "assistant",
                "content": format!("Here are the first 10 rows from the last successful SQL query execution:\n\n```csv\n{results}\n```")
            }));
        }

        // Add SQL errors if any (for refinement context)
        if is_refinement && !session.sql_errors.is_empty() {
            let errors_text = session.sql_errors.join("\n");
            messages.push(json!({
                "role": "assistant",
                "content": format!("Previous SQL execution errors encountered:\n\n{errors_text}")
            }));
        }

        // Modify the prompt to emphasize refinement
        if is_refinement {
            let refined_prompt = format!(
                "User request: {prompt}\n\nPlease refine the baseline SQL query above to address \
                 this request. Return the complete refined SQL query that modifies the baseline \
                 query."
            );
            messages
                .push(json!({"role": "user", "content": user_message_content(&refined_prompt)}));
        } else {
            messages.push(json!({"role": "user", "content": user_message_content(prompt)}));
        }
    } else {
        // No session, just add the prompt
        messages.push(json!({"role": "user", "content": user_message_content(prompt)}));
    }

    serde_json::Value::Array(messages)
}

/// Build the `content` value for the final user message. When a binary `--context-file`
/// attachment (PDF or image) is present in the `CONTEXT_FILE` global, the content becomes a
/// Chat Completions block array `[{text}, {image_url|file}]` so the file rides alongside the
/// prompt; otherwise it stays a plain string (backward compatible). Text context files need
/// no block here - their contents are already appended to `text` by `get_prompt`.
fn user_message_content(text: &str) -> serde_json::Value {
    match CONTEXT_FILE.get().and_then(Option::as_ref) {
        Some(ContextFile::Attachment {
            mime,
            filename,
            b64,
            kind,
        }) => {
            let attachment = match kind {
                AttachmentKind::Image => json!({
                    "type": "image_url",
                    "image_url": { "url": format!("data:{mime};base64,{b64}") }
                }),
                AttachmentKind::File => json!({
                    "type": "file",
                    "file": {
                        "filename": filename,
                        "file_data": format!("data:{mime};base64,{b64}")
                    }
                }),
            };
            json!([{ "type": "text", "text": text }, attachment])
        },
        _ => serde_json::Value::String(text.to_string()),
    }
}

/// Run the Data Dictionary inference phase. Returns the completion the downstream phases
/// (Description / Tags / Prompt) should treat as the dictionary context.
///
/// In `--two-pass` mode, a second LLM call refines the first-pass dictionary with full
/// cross-field context (the LLM sees the entire first-pass dictionary JSON via
/// `{{ first_pass_dictionary }}` and can recognize that, for example, fields like
/// `street_no`, `street_name`, city, state and zip together describe a single mailing
/// address). The returned `CompletionResponse` then carries the REFINED response text
/// (so downstream phases see the better dictionary as `{{ dictionary }}` context), the
/// concatenated reasoning trace from both passes, and the SUMMED token usage. The
/// first-pass response is intentionally not emitted to the user — only the refined
/// dictionary appears in the output.
#[allow(clippy::too_many_arguments)]
fn run_dictionary_phase(
    args: &Args,
    client: &reqwest::blocking::Client,
    model: &str,
    api_key: &str,
    cache_type: &CacheType,
    analysis_results: &AnalysisResults,
    total_json_output: &mut serde_json::Value,
    base_url: &str,
    output_format: OutputFormat,
) -> CliResult<CompletionResponse> {
    // --- Pass 1: existing single-pass behavior, prompt = PromptType::Dictionary. ---
    let (prompt, system_prompt, _) =
        get_prompt(PromptType::Dictionary, Some(analysis_results), args)?;
    let pass1_start = Instant::now();
    print_status(
        if args.flag_two_pass {
            "  Inferring Data Dictionary (pass 1/2)..."
        } else {
            "  Inferring Data Dictionary..."
        },
        None,
    );
    let messages = build_inference_messages(&prompt, &system_prompt, "", None);

    // Special case: if --prompt is used with --fresh, force non-Fresh cache for the
    // dictionary so the prompt phase can reuse it without re-inferring.
    // Gate on caching actually being enabled — otherwise `--no-cache --prompt X --fresh`
    // would silently re-enable Disk/Redis caching just for the dictionary phase.
    let dictionary_cache_type =
        if args.flag_prompt.is_some() && args.flag_fresh && cache_type != &CacheType::None {
            if args.flag_redis_cache {
                &CacheType::Redis
            } else {
                &CacheType::Disk
            }
        } else {
            cache_type
        };

    let data_dict = get_cached_completion(
        args,
        client,
        model,
        api_key,
        dictionary_cache_type,
        PromptType::Dictionary,
        &messages,
    )?;
    forget_unusable_dictionary(
        args,
        PromptType::Dictionary,
        model,
        dictionary_cache_type,
        analysis_results,
        &data_dict,
    );
    print_status(
        &format!(
            "   Received {}dictionary inference.\n   {:?}\n  ",
            if args.flag_two_pass {
                "first-pass "
            } else {
                ""
            },
            data_dict.token_usage
        ),
        Some(pass1_start.elapsed()),
    );

    if !args.flag_two_pass {
        // Single-pass: existing behavior, emit and return.
        process_phase_output(
            PromptType::Dictionary,
            &data_dict,
            total_json_output,
            args,
            analysis_results,
            model,
            base_url,
            output_format,
        )?;
        return Ok(data_dict);
    }

    // --- Two-pass: build first-pass entries (without emitting), seed
    // --- FIRST_PASS_DICT_JSON, render the refine prompt, and call the LLM again. ---
    // First-pass relationships are discarded here; the final ones are re-parsed
    // from the (relationship-aware) first-pass response by the two-pass builder.
    let (first_pass_entries, _, _, _, _) =
        build_combined_dictionary_entries(args, analysis_results, &data_dict)?;
    let first_pass_json = build_first_pass_dictionary_json_string(args, &first_pass_entries);
    // Seed the global the refine prompt template reads via `{{ first_pass_dictionary }}`.
    // The returned guard's `Drop` impl clears `FIRST_PASS_DICT_JSON` on ALL exit paths from
    // this point onward — both the Ok path below and any `?`-propagated error from
    // `get_prompt`, `get_cached_completion`, or `build_combined_dictionary_entries_two_pass`.
    // Without the guard, an error path would leave the slot populated for the rest of the
    // process lifetime (harmless in CLI one-shot, but a leak in the test-harness /
    // repeated-invocation case the static's doc comment calls out).
    let _first_pass_guard = FirstPassDictGuard::seed(first_pass_json);

    let (refine_prompt, refine_system_prompt, _) =
        get_prompt(PromptType::DictionaryRefine, Some(analysis_results), args)?;
    let pass2_start = Instant::now();
    print_status(
        "  Refining Data Dictionary with cross-field context (pass 2/2)...",
        None,
    );
    let refine_messages = build_inference_messages(&refine_prompt, &refine_system_prompt, "", None);

    let refine_completion = get_cached_completion(
        args,
        client,
        model,
        api_key,
        dictionary_cache_type,
        PromptType::DictionaryRefine,
        &refine_messages,
    )?;
    forget_unusable_dictionary(
        args,
        PromptType::DictionaryRefine,
        model,
        dictionary_cache_type,
        analysis_results,
        &refine_completion,
    );
    print_status(
        &format!(
            "   Received refined dictionary.\n   {:?}\n  ",
            refine_completion.token_usage
        ),
        Some(pass2_start.elapsed()),
    );

    // Note: FIRST_PASS_DICT_JSON is cleared automatically when `_first_pass_guard` goes
    // out of scope at the end of this function. The guard's `Drop` impl handles both the
    // success path here and any `?`-propagated error above.

    // Merge baseline + refine via the baseline-preserving combine so refine omissions
    // don't wipe first-pass Label/Description. Then emit using the SAME format functions
    // the single-pass flow uses — process_phase_output is bypassed here because routing
    // back through it would re-parse only the refine response and lose the baseline.
    let (merged_entries, relationships, grain, grain_unit, tour) =
        build_combined_dictionary_entries_two_pass(
            args,
            analysis_results,
            &data_dict,
            &refine_completion,
        )?;

    // Synthesize the CompletionResponse that emit functions receive: response text comes
    // from the refine pass (it's what gets shown in the output's `response` JSON field
    // for --format json/toon), reasoning concatenates both traces, token_usage sums both
    // calls so the reported total reflects actual cost.
    let combined_completion = CompletionResponse {
        response:    refine_completion.response.clone(),
        reasoning:   format!(
            "FIRST PASS REASONING:\n{}\n\nREFINE PASS REASONING:\n{}",
            data_dict.reasoning, refine_completion.reasoning,
        ),
        token_usage: TokenUsage {
            prompt:     data_dict.token_usage.prompt + refine_completion.token_usage.prompt,
            completion: data_dict.token_usage.completion + refine_completion.token_usage.completion,
            total:      data_dict.token_usage.total + refine_completion.token_usage.total,
            elapsed:    data_dict.token_usage.elapsed + refine_completion.token_usage.elapsed,
        },
    };

    if args.flag_prompt.is_some() {
        // --prompt mode: stash refined dictionary JSON for downstream SQL RAG context, no
        // user-visible dictionary output.
        emit_dictionary_context_only(args, &merged_entries, &relationships)?;
    } else {
        format_dictionary_phase(
            PromptType::Dictionary,
            args,
            &merged_entries,
            &relationships,
            grain.as_deref(),
            grain_unit.as_deref(),
            tour.as_ref(),
            &combined_completion,
            total_json_output,
            model,
            base_url,
            output_format,
        )?;
    }

    Ok(combined_completion)
}

/// Run the Description inference phase.
#[allow(clippy::too_many_arguments)]
fn run_description_phase(
    args: &Args,
    client: &reqwest::blocking::Client,
    model: &str,
    api_key: &str,
    cache_type: &CacheType,
    analysis_results: &AnalysisResults,
    dictionary_response: &str,
    total_json_output: &mut serde_json::Value,
    base_url: &str,
    output_format: OutputFormat,
    // When true, a failed LLM completion (only) is downgraded to a warning and the phase
    // returns Ok(None) so the run can still emit earlier successful phases' output. Prompt
    // rendering and output formatting/writing errors always propagate regardless.
    degradable: bool,
) -> CliResult<Option<CompletionResponse>> {
    let (prompt, system_prompt, template_inlines_dictionary) =
        get_prompt(PromptType::Description, Some(analysis_results), args)?;
    // If the description template already inlines `{{ dictionary }}`, skip the redundant
    // chat-message-side injection. Templates that don't reference it (custom prompt files
    // authored before the default added the dictionary section) still get the chat-message
    // path, preserving backward compatibility.
    let chat_dict_injection = if template_inlines_dictionary {
        ""
    } else {
        dictionary_response
    };
    let messages = build_inference_messages(&prompt, &system_prompt, chat_dict_injection, None);
    let start_time = Instant::now();
    print_status("  Inferring Description...", None);
    let completion_response = match get_cached_completion(
        args,
        client,
        model,
        api_key,
        cache_type,
        PromptType::Description,
        &messages,
    ) {
        Ok(cr) => cr,
        // Only a failed LLM inference (CliError::Inference) is degradable, and only when an
        // earlier phase succeeded: warn, add nothing to total_json_output, and let the caller
        // keep going. Infrastructure errors (cache backend, IO) stay CliError::Other and
        // propagate as fatal even here.
        Err(e) if degradable && matches!(e, CliError::Inference(_)) => {
            wwarn!("Description inference failed; continuing with available output: {e}");
            return Ok(None);
        },
        Err(e) => return Err(e),
    };
    print_status(
        format!(
            "   Received Description Inference.\n   {:?}\n  ",
            completion_response.token_usage
        )
        .as_str(),
        Some(start_time.elapsed()),
    );
    process_phase_output(
        PromptType::Description,
        &completion_response,
        total_json_output,
        args,
        analysis_results,
        model,
        base_url,
        output_format,
    )?;
    Ok(Some(completion_response))
}

/// Run the Tags inference phase.
#[allow(clippy::too_many_arguments)]
fn run_tags_phase(
    args: &Args,
    client: &reqwest::blocking::Client,
    model: &str,
    api_key: &str,
    cache_type: &CacheType,
    analysis_results: &AnalysisResults,
    dictionary_context: &str,
    total_json_output: &mut serde_json::Value,
    base_url: &str,
    output_format: OutputFormat,
    // When true, a failed LLM completion (only) is downgraded to a warning and the phase
    // returns Ok(None) so the run can still emit earlier successful phases' output. Prompt
    // rendering and output formatting/writing errors always propagate regardless.
    degradable: bool,
) -> CliResult<Option<CompletionResponse>> {
    let (prompt, system_prompt, template_inlines_dictionary) =
        get_prompt(PromptType::Tags, Some(analysis_results), args)?;
    // Skip the redundant chat-message-side dictionary injection when the tags template
    // already inlines `{{ dictionary }}` (the default since the dictionary-in-template
    // change). Custom prompt files without `{{ dictionary }}` keep the chat-message path.
    let chat_dict_injection = if template_inlines_dictionary {
        ""
    } else {
        dictionary_context
    };
    let messages = build_inference_messages(&prompt, &system_prompt, chat_dict_injection, None);
    let start_time = Instant::now();
    if let Some(ref tag_vocab_uri) = args.flag_tag_vocab {
        print_status(
            &format!("  Inferring Tags with Tag Vocabulary ({tag_vocab_uri})..."),
            None,
        );
    } else {
        print_status("  Inferring Tags...", None);
    }
    let completion_response = match get_cached_completion(
        args,
        client,
        model,
        api_key,
        cache_type,
        PromptType::Tags,
        &messages,
    ) {
        Ok(cr) => cr,
        // Only a failed LLM inference (CliError::Inference) is degradable, and only when an
        // earlier phase succeeded: warn, add nothing to total_json_output, and let the caller
        // keep going. Infrastructure errors (cache backend, IO) stay CliError::Other and
        // propagate as fatal even here.
        Err(e) if degradable && matches!(e, CliError::Inference(_)) => {
            wwarn!("Tags inference failed; continuing with available output: {e}");
            return Ok(None);
        },
        Err(e) => return Err(e),
    };
    print_status(
        &format!(
            "   Received Tags inference.\n   {:?}\n  ",
            completion_response.token_usage
        ),
        Some(start_time.elapsed()),
    );
    process_phase_output(
        PromptType::Tags,
        &completion_response,
        total_json_output,
        args,
        analysis_results,
        model,
        base_url,
        output_format,
    )?;
    Ok(Some(completion_response))
}

/// Outcome of the custom-prompt phase, returned to `run_inference_options` so it can
/// apply the max-tokens check and optionally route into `execute_sql_query_phase`.
struct PromptPhaseOutcome {
    completion_response: CompletionResponse,
    has_sql_query:       bool,
    session_state:       Option<SessionState>,
    system_prompt:       String,
}

/// Run the Custom Prompt inference phase. Handles session loading, relevance check against
/// the baseline SQL, sliding-window trimming, LLM call, and appending the new user / assistant
/// turn to the in-memory session state (the session file is persisted by the caller).
/// Does NOT execute any embedded SQL query — that's `execute_sql_query_phase`.
#[allow(clippy::too_many_arguments)]
fn run_prompt_phase(
    args: &Args,
    user_prompt: &str,
    client: &reqwest::blocking::Client,
    model: &str,
    api_key: &str,
    cache_type: &CacheType,
    analysis_results: &AnalysisResults,
    dictionary_response: &str,
    normalized_session_path: Option<&str>,
    total_json_output: &mut serde_json::Value,
    base_url: &str,
    output_format: OutputFormat,
) -> CliResult<PromptPhaseOutcome> {
    let mut session_state: Option<SessionState> = None;

    // Handle session if --session is provided
    if let Some(normalized_path) = normalized_session_path {
        let session_path = Path::new(normalized_path);
        // `flag_session_len == 0` is a sentinel that collapses "user did not set it"
        // and "user explicitly set 0" into the default window size (10). Preserved
        // from the pre-refactor behavior; if we ever want to distinguish them, move
        // to `Option<usize>` at the arg level.
        let session_len = if args.flag_session_len == 0 {
            10
        } else {
            args.flag_session_len
        };

        session_state = Some(load_session(session_path)?);
        if let Some(ref mut state) = session_state
            && !state.messages.is_empty()
        {
            if let Some(ref baseline_sql) = state.baseline_sql
                && !check_message_relevance(user_prompt, baseline_sql, args, client, api_key)?
            {
                return fail_clierror!(
                    "The current message does not appear to be related to refining the baseline \
                     SQL query. Please start a new session for unrelated queries."
                );
            }
            apply_sliding_window(state, session_len, args, client, api_key)?;
        }
    }

    let (prompt, system_prompt, template_inlines_dictionary) =
        get_prompt(PromptType::Prompt, Some(analysis_results), args)?;
    let start_time = Instant::now();
    print_status("  Answering Custom Prompt...", None);
    // `custom_prompt_guidance` (the default body for PromptType::Prompt) inlines
    // `{{ dictionary }}` for SQL RAG mode, so skip the chat-message-side injection in
    // that case. Custom prompt files without the placeholder still get the chat-message
    // path so they aren't silently regressed.
    let chat_dict_injection = if template_inlines_dictionary {
        ""
    } else {
        dictionary_response
    };
    let messages = build_inference_messages(
        &prompt,
        &system_prompt,
        chat_dict_injection,
        session_state.as_ref(),
    );
    let completion_response = get_cached_completion(
        args,
        client,
        model,
        api_key,
        cache_type,
        PromptType::Prompt,
        &messages,
    )?;
    print_status(
        &format!(
            "   Received Custom Prompt Answer.\n   {:?}\n  ",
            completion_response.token_usage
        ),
        Some(start_time.elapsed()),
    );
    let has_sql_query = completion_response.response.contains("```sql");
    if has_sql_query {
        print_status(
            &format!(
                "  Cannot answer the prompt using just Summary Statistics & Frequency \
                 Distribution data.\n  Generated a {} SQL query to answer the prompt \
                 deterministically.",
                if should_use_duckdb() {
                    "DuckDB"
                } else {
                    "Polars"
                }
            ),
            None,
        );
    }

    // Append the new user / assistant turn to the session (not saved yet — caller persists
    // after SQL execution to avoid overwriting multiple times per run).
    if let Some(ref mut state) = session_state {
        state.messages.push(SessionMessage {
            role:      "user".to_string(),
            content:   user_prompt.to_string(),
            timestamp: chrono::Utc::now().to_rfc3339(),
        });
        state.messages.push(SessionMessage {
            role:      "assistant".to_string(),
            content:   completion_response.response.clone(),
            timestamp: chrono::Utc::now().to_rfc3339(),
        });
    }

    process_phase_output(
        PromptType::Prompt,
        &completion_response,
        total_json_output,
        args,
        analysis_results,
        model,
        base_url,
        output_format,
    )?;

    Ok(PromptPhaseOutcome {
        completion_response,
        has_sql_query,
        session_state,
        system_prompt,
    })
}

/// Execute the SQL query embedded in a Custom Prompt response:
/// 1. Validate the SQL-results file is writable.
/// 2. Extract the ```sql ... ``` fence from the LLM response.
/// 3. Optionally score the SQL via `scoresql` and refine via the LLM up to N times.
/// 4. Run the final query through `DuckDB` (when `QSV_DUCKDB_PATH` is set) or Polars (`sqlp`).
/// 5. Track the outcome (success / error rows) in the session state for future refinements.
#[allow(clippy::too_many_arguments)]
fn execute_sql_query_phase(
    input_path: &str,
    args: &Args,
    client: &reqwest::blocking::Client,
    model: &str,
    api_key: &str,
    cache_type: &CacheType,
    completion_response: &CompletionResponse,
    system_prompt: &str,
    sql_results: &str,
    session_state: &mut Option<SessionState>,
    normalized_session_path: Option<&str>,
) -> CliResult<()> {
    // Bind once so the error-path track_sql_error_in_session call sites below
    // pass a borrow instead of allocating a fresh String each time.
    let session_path_owned: Option<String> = normalized_session_path.map(String::from);

    // Check that the primary SQL-results path is writable, or can be created. Also probe
    // the `.csv` sibling the Polars path renames to (DuckDB writes directly to
    // `sql_results`, so the sibling may not exist there — read-only detection is
    // best-effort and only fires if the sibling already exists).
    let sql_results_path = Path::new(sql_results);
    let sql_results_csv_path = sql_results_path.with_extension("csv");
    for candidate in [sql_results_path, sql_results_csv_path.as_path()] {
        if candidate.exists() && fs::metadata(candidate)?.permissions().readonly() {
            return fail_clierror!(
                "SQL results file exists but is not writable: {}",
                candidate.display()
            );
        }
    }
    if !sql_results_path.exists() {
        match fs::File::create(sql_results_path) {
            Ok(_) => {
                fs::remove_file(sql_results_path)?;
            },
            Err(e) => {
                return fail_clierror!(
                    "Cannot create SQL results file {}: {}",
                    sql_results_path.display(),
                    e
                );
            },
        }
    }

    let sql_query_start = Instant::now();
    print_status(
        &format!(
            "\nSQL results file specified.\n  Executing SQL query and saving results to \
             {sql_results}..."
        ),
        None,
    );

    // Extract SQL query code block using regex
    let Some(mut sql_query) = regex_oncelock!(r"(?s)```sql\s*\n(.*?)\n\s*```")
        .captures(&completion_response.response)
        .and_then(|caps| caps.get(1).map(|m| m.as_str().trim().to_string()))
    else {
        // Invalidate the prompt cache entry so user can try again without reinferring
        // the dictionary
        if cache_type != &CacheType::None {
            let _ = invalidate_cache_entry(args, PromptType::Prompt);
        }
        return fail_clierror!("Failed to extract SQL query from custom prompt response");
    };

    sql_query = unquote_table_placeholder(&sql_query);

    // Score SQL before execution (enabled by default, disable with --no-score-sql)
    // Only in builds that have the scoresql command, which qsvdp doesn't. Without it, every attempt
    // fails and costs an LLM call.
    let can_score =
        cfg!(all(feature = "polars", feature = "feature_capable")) && !args.flag_no_score_sql;

    if can_score {
        let use_duckdb = should_use_duckdb();
        let threshold = args.flag_score_threshold;
        let max_retries = args.flag_score_max_retries.min(100);
        if args.flag_score_max_retries > 100 {
            print_status(
                &format!(
                    "  Warning: --score-max-retries {} clamped to 100.",
                    args.flag_score_max_retries
                ),
                None,
            );
        }

        let file_stem = Path::new(input_path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("input");
        let table_name = input_table_ref(file_stem, use_duckdb);
        // DuckDB runs a repair as it was scored. Putting the placeholder back would also replace
        // references to a CTE named after the stem, silently bypassing its filters.
        let to_candidate_sql = |scoring_sql: &str| {
            if use_duckdb {
                scoring_sql.to_string()
            } else {
                restore_table_placeholder(scoring_sql, file_stem)
            }
        };
        // The query to run is kept beside the one to score, as converting back is lossy
        let mut candidate_sql = sql_query.clone();
        let mut scoring_sql = to_scoring_sql(&sql_query, file_stem, use_duckdb);
        let mut best_sql_template = sql_query.clone();
        let mut best_score: u32 = 0;

        for attempt in 1..=max_retries.saturating_add(1) {
            match score_sql_query(input_path, &scoring_sql, use_duckdb) {
                Ok((score, rating, report_json)) => {
                    print_status(
                        &format!("  SQL score: {score}/100 ({rating}) [attempt {attempt}]"),
                        None,
                    );

                    if score > best_score {
                        best_score = score;
                        best_sql_template.clone_from(&candidate_sql);
                    }

                    if score >= threshold || attempt > max_retries {
                        if score < threshold {
                            print_status(
                                &format!(
                                    "  Warning: Best SQL score {best_score}/100 below threshold \
                                     {threshold} after {max_retries} retries. Using best query."
                                ),
                                None,
                            );
                        }
                        break;
                    }

                    // Ask LLM to improve — use the quoted stem as the table name so the LLM
                    // returns SQL we can score directly.
                    let refinement_prompt = build_score_refinement_prompt(
                        &scoring_sql,
                        &report_json,
                        attempt,
                        max_retries,
                        &table_name,
                    );
                    let refinement_messages = json!([
                        {"role": "system", "content": system_prompt},
                        {"role": "user", "content": refinement_prompt}
                    ]);

                    match get_completion(
                        args,
                        client,
                        model,
                        api_key,
                        &refinement_messages,
                        PromptType::Prompt,
                    ) {
                        Ok(response) => {
                            if let Some(new_sql) = regex_oncelock!(r"(?s)```sql\s*\n(.*?)\n\s*```")
                                .captures(&response.response)
                                .and_then(|caps| caps.get(1).map(|m| m.as_str().trim().to_string()))
                            {
                                scoring_sql = to_scoring_sql(&new_sql, file_stem, use_duckdb);
                                candidate_sql = to_candidate_sql(&scoring_sql);
                            } else {
                                print_status(
                                    "  LLM refinement had no SQL block. Using best query.",
                                    None,
                                );
                                break;
                            }
                        },
                        Err(e) => {
                            log::warn!("SQL refinement LLM call failed: {e}");
                            break;
                        },
                    }
                },
                Err(e) => {
                    // scoresql itself failed — SQL is likely invalid, counts as score=0
                    log::warn!("scoresql failed: {e}");
                    if attempt > max_retries {
                        print_status(
                            if best_score > 0 {
                                "  scoresql failed on the last attempt. Using best query."
                            } else {
                                "  scoresql failed on all attempts. Proceeding with original query."
                            },
                            None,
                        );
                        break;
                    }
                    // Feed the error to the LLM as feedback
                    let error_prompt = format!(
                        "The SQL query failed validation:\n```sql\n{scoring_sql}\n```\n\nError: \
                         {e}\n\nFix the SQL query. Use `{table_name}` as the table name. Return \
                         ONLY the corrected SQL in a ```sql code block."
                    );
                    let error_messages = json!([
                        {"role": "system", "content": system_prompt},
                        {"role": "user", "content": error_prompt}
                    ]);
                    match get_completion(
                        args,
                        client,
                        model,
                        api_key,
                        &error_messages,
                        PromptType::Prompt,
                    ) {
                        Ok(response) => {
                            if let Some(new_sql) = regex_oncelock!(r"(?s)```sql\s*\n(.*?)\n\s*```")
                                .captures(&response.response)
                                .and_then(|caps| caps.get(1).map(|m| m.as_str().trim().to_string()))
                            {
                                scoring_sql = to_scoring_sql(&new_sql, file_stem, use_duckdb);
                                candidate_sql = to_candidate_sql(&scoring_sql);
                            } else {
                                break;
                            }
                        },
                        Err(_) => break,
                    }
                },
            }
        }

        // the original query, if none could be scored
        sql_query = best_sql_template;
    }

    if should_use_duckdb() {
        let file_stem = Path::new(input_path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("input");
        sql_query = to_scoring_sql(&sql_query, file_stem, true);
        let query_with_view = format!(
            "{}\n{sql_query}",
            crate::config::duckdb_views(&[(file_stem, Path::new(input_path))])
        );
        log::debug!("DuckDB SQL query:\n{query_with_view}");

        let (_, stderr) =
            match run_duckdb_query(&query_with_view, sql_results, "  DuckDB SQL query issued.") {
                Ok((stdout, stderr)) => {
                    if stderr.to_ascii_lowercase().contains(" error:") {
                        track_sql_error_in_session(
                            session_state.as_mut(),
                            session_path_owned.as_ref(),
                            format!("DuckDB SQL query execution failed: {stderr}"),
                        );
                        if cache_type != &CacheType::None {
                            let _ = invalidate_cache_entry(args, PromptType::Prompt);
                        }
                        return fail_clierror!("DuckDB SQL query execution failed: {stderr}");
                    }
                    (stdout, stderr)
                },
                Err(e) => {
                    track_sql_error_in_session(
                        session_state.as_mut(),
                        session_path_owned.as_ref(),
                        format!("DuckDB SQL query execution failed: {e}"),
                    );
                    if cache_type != &CacheType::None {
                        let _ = invalidate_cache_entry(args, PromptType::Prompt);
                    }
                    return Err(e);
                },
            };

        update_session_after_sql_success(session_state.as_mut(), sql_results, &sql_query);

        print_status(
            &format!("DuckDB SQL query successful. Saved results to {sql_results} {stderr}"),
            Some(sql_query_start.elapsed()),
        );
        return Ok(());
    }

    #[cfg(feature = "polars")]
    {
        sql_query = sql_query.replace(INPUT_TABLE_NAME, "_t_1");
        log::debug!("SQL query:\n{sql_query}");

        // Clone sql_query before moving it into fs::write, so we can use it later for
        // baseline SQL
        let sql_query_for_baseline = sql_query.clone();

        // Save SQL query to a temporary file with a .sql extension. tempfile is
        // deleted automatically when dropped.
        let sql_query_file = tempfile::Builder::new().suffix(".sql").tempfile()?;
        fs::write(&sql_query_file, sql_query)?;

        let (_, stderr) = match run_qsv_cmd(
            "sqlp",
            &[
                &sql_query_file.path().display().to_string(),
                "--try-parsedates",
                "--infer-len",
                "10000",
                "--output",
                sql_results,
            ],
            input_path,
            "  Polars SQL query issued.",
        ) {
            Ok((stdout, stderr)) => {
                if stderr.to_ascii_lowercase().contains("error:") {
                    track_sql_error_in_session(
                        session_state.as_mut(),
                        session_path_owned.as_ref(),
                        format!("Polars SQL query error detected: {stderr}"),
                    );
                    return handle_sql_error(
                        args,
                        cache_type,
                        sql_query_file.path(),
                        sql_results_path,
                        &format!("Polars SQL query error detected: {stderr}"),
                    );
                }
                // Polars writes to sql_results, then we rename to *.csv
                let csv_path = sql_results_path.with_extension("csv");
                let _ = fs::rename(sql_results_path, &csv_path);

                // Track successful execution in session. We can't use
                // update_session_after_sql_success here because Polars renames the file.
                if let Some(state) = session_state.as_mut() {
                    if csv_path.exists()
                        && let Ok(sample) = extract_sql_sample(&csv_path)
                    {
                        state.sql_results = Some(sample);
                        state.sql_errors.clear();
                    }
                    // Store baseline SQL only after successful execution.
                    if state.baseline_sql.is_none() {
                        state.baseline_sql = Some(sql_query_for_baseline);
                    }
                }

                (stdout, stderr)
            },
            Err(e) => {
                track_sql_error_in_session(
                    session_state.as_mut(),
                    session_path_owned.as_ref(),
                    format!("Polars SQL query execution failed: {e}"),
                );
                return handle_sql_error(
                    args,
                    cache_type,
                    sql_query_file.path(),
                    sql_results_path,
                    &format!("Polars SQL query execution failed: {e}"),
                );
            },
        };

        if stderr.starts_with("Failed to execute query:") {
            track_sql_error_in_session(
                session_state.as_mut(),
                session_path_owned.as_ref(),
                stderr.clone(),
            );
            return handle_sql_error(
                args,
                cache_type,
                sql_query_file.path(),
                sql_results_path,
                &stderr,
            );
        }
        print_status(
            &format!("Polars SQL query successful. Saved results to {sql_results} {stderr}"),
            Some(sql_query_start.elapsed()),
        );
        Ok(())
    }

    #[cfg(not(feature = "polars"))]
    {
        if cache_type != &CacheType::None {
            let _ = invalidate_cache_entry(args, PromptType::Prompt);
        }
        fail_clierror!(
            "Cannot answer the prompt using just Summary Statistics & Frequency Distribution \
             data. However, \"SQL RAG\" mode is only supported when the `polars` feature is \
             enabled, or when using DuckDB via the QSV_DUCKDB_PATH environment variable."
        )
    }
}

/// Emit the accumulated JSON / TOON output, if the configured `OutputFormat` produces one.
/// Markdown / TSV phases wrote to stdout or a file inline, so this is a no-op for those.
fn finalize_structured_output(
    args: &Args,
    total_json_output: &serde_json::Value,
    output_format: OutputFormat,
) -> CliResult<()> {
    match output_format {
        OutputFormat::Json => {
            let json_output = &simd_json::to_string_pretty(total_json_output)?;
            if let Some(output_file_path) = &args.flag_output {
                fs::write(output_file_path, json_output)?;
            } else {
                println!("{json_output}");
            }
        },
        OutputFormat::Toon => {
            let opts = EncodeOptions::new();
            let toon_output = encode(total_json_output, &opts)
                .map_err(|e| CliError::Other(format!("Failed to encode to TOON: {e}")))?;
            if let Some(output_file_path) = &args.flag_output {
                fs::write(output_file_path, toon_output)?;
            } else {
                println!("{toon_output}");
            }
        },
        OutputFormat::JsonSchema => {
            // Pull the schema base emitted by `format_dictionary_phase`. Required —
            // run() rejects --format jsonschema without --dictionary/--all, so this
            // entry must exist by the time we get here.
            let mut schema = total_json_output
                .get(PromptType::Dictionary.to_string())
                .and_then(|v| v.get("response"))
                .cloned()
                .ok_or_else(|| {
                    CliError::Other(
                        "--format jsonschema: dictionary schema missing from phase output. This \
                         is a bug — please report it."
                            .to_string(),
                    )
                })?;

            // Fold the Description phase response (if it ran) into the schema's
            // top-level `description`, overriding the placeholder set by the formatter.
            if let Some(desc_value) = total_json_output
                .get(PromptType::Description.to_string())
                .and_then(|v| v.get("response"))
                && let Some(desc_str) = desc_value.as_str()
                && !desc_str.is_empty()
                && let Some(obj) = schema.as_object_mut()
            {
                obj.insert("description".to_string(), json!(desc_str));
            }

            // Fold the Tags phase response (if it ran) into `x-qsv.tags`.
            if let Some(tags_value) = total_json_output
                .get(PromptType::Tags.to_string())
                .and_then(|v| v.get("response"))
                && !tags_value.is_null()
                && let Some(obj) = schema.as_object_mut()
                && let Some(x_qsv) = obj
                    .get_mut("x-qsv")
                    .and_then(serde_json::Value::as_object_mut)
            {
                x_qsv.insert("tags".to_string(), tags_value.clone());
            }

            // Meta-validate the emitted schema against the draft 2020-12 meta-schema
            // (auto-detected from the embedded `$schema` URL). Converts authoring bugs
            // into immediate, loud failures rather than silently producing schemas that
            // downstream consumers reject.
            if let Err(e) = jsonschema::meta::validate(&schema) {
                return fail_clierror!(
                    "Emitted JSON Schema failed meta-validation against draft 2020-12: {e}"
                );
            }

            let schema_output = serde_json::to_string_pretty(&schema)?;
            if let Some(output_file_path) = &args.flag_output {
                fs::write(output_file_path, schema_output)?;
            } else {
                println!("{schema_output}");
            }
        },
        OutputFormat::SemanticMd => {
            // Pull the semantic-md document rendered by `format_dictionary_phase`. Required —
            // run() rejects --format semanticmd without --dictionary/--all, so this entry
            // must exist by the time we get here.
            let mut doc = total_json_output
                .get(PromptType::Dictionary.to_string())
                .and_then(|v| v.get("response"))
                .and_then(|v| v.as_str())
                .map(ToString::to_string)
                .ok_or_else(|| {
                    CliError::Other(
                        "--format semanticmd: dictionary document missing from phase output. This \
                         is a bug — please report it."
                            .to_string(),
                    )
                })?;

            // Substitute the `# Dataset` description from the Description phase (if it ran).
            // The LLM response carries the rendered attribution footer (the description prompt
            // always appends it); strip it so the doc's single attribution stays at the bottom.
            let description = total_json_output
                .get(PromptType::Description.to_string())
                .and_then(|v| v.get("response"))
                .and_then(|v| v.as_str())
                .map_or_default(strip_attribution_block);
            doc = doc.replace("{DATASET_DESCRIPTION}", &description);

            // Substitute the frontmatter tags block from the Tags phase (if it ran).
            let tags_block = total_json_output
                .get(PromptType::Tags.to_string())
                .and_then(|v| v.get("response"))
                .map_or_else(String::new, build_semanticmd_tags_frontmatter);
            doc = doc.replace("{SEMANTICMD_TAGS}", &tags_block);

            if let Some(output_file_path) = &args.flag_output {
                fs::write(output_file_path, doc)?;
            } else {
                println!("{doc}");
            }
        },
        OutputFormat::Okf => {
            // Pull the OKF document rendered by `format_dictionary_phase`. Required —
            // run() rejects --format okf without --dictionary/--all, so this entry
            // must exist by the time we get here.
            let mut doc = total_json_output
                .get(PromptType::Dictionary.to_string())
                .and_then(|v| v.get("response"))
                .and_then(|v| v.as_str())
                .map(ToString::to_string)
                .ok_or_else(|| {
                    CliError::Other(
                        "--format okf: dictionary document missing from phase output. This is a \
                         bug — please report it."
                            .to_string(),
                    )
                })?;

            // The Description phase (if it ran) feeds both the `# <title>` body prose and the
            // single-line frontmatter `description:` key. Strip the attribution footer the
            // description prompt appends so the doc's single attribution stays at the bottom.
            let description = total_json_output
                .get(PromptType::Description.to_string())
                .and_then(|v| v.get("response"))
                .and_then(|v| v.as_str())
                .map_or_default(strip_attribution_block);
            // OKF's spec wants `description` to be a single-sentence summary, so the
            // frontmatter key gets just the first sentence of the prose (the body keeps
            // the full description). yaml_scalar quotes/escapes it for the YAML frontmatter.
            let description_fm = yaml_scalar(&okf_short_description(&description));
            doc = doc.replace("{DATASET_DESCRIPTION_FM}", &description_fm);
            doc = doc.replace("{DATASET_DESCRIPTION}", &description);

            // OKF's recommended `tags` is a YAML list — identical shape to semanticmd's,
            // so reuse the same builder. Empty/missing tags collapse the placeholder cleanly.
            let tags_block = total_json_output
                .get(PromptType::Tags.to_string())
                .and_then(|v| v.get("response"))
                .map_or_else(String::new, build_semanticmd_tags_frontmatter);
            doc = doc.replace("{OKF_TAGS}", &tags_block);

            if let Some(output_file_path) = &args.flag_output {
                fs::write(output_file_path, doc)?;
            } else {
                println!("{doc}");
            }
        },
        OutputFormat::Markdown | OutputFormat::Tsv => {
            // Already written inline by per-phase helpers.
        },
    }
    Ok(())
}

/// Single-symbol LaTeX math spans an LLM writes in prose, and their Unicode equivalents.
const LATEX_SYMBOLS: &[(&str, &str)] = &[
    ("times", "×"),
    ("approx", "≈"),
    ("le", "≤"),
    ("leq", "≤"),
    ("ge", "≥"),
    ("geq", "≥"),
    ("pm", "±"),
    ("ne", "≠"),
    ("neq", "≠"),
    ("cdot", "·"),
    ("div", "÷"),
    ("to", "→"),
    ("rightarrow", "→"),
    ("infty", "∞"),
];

/// Replace whole `$\cmd$` spans (e.g. `$\times$`, `$\approx$`) with their Unicode symbol (issue
/// #4689). Only a span that is exactly one known command between two dollar signs is rewritten:
/// a bare `$` (a currency amount), `\$` (a Markdown-escaped dollar, which renders correctly and
/// keeps GitHub from reading two amounts as a math span) and any other LaTeX are left alone.
fn replace_latex_symbols(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(pos) = rest.find("$\\") {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + 2..];
        let name_len = after.bytes().take_while(u8::is_ascii_alphabetic).count();
        let replacement = (name_len > 0 && after[name_len..].starts_with('$'))
            .then(|| {
                LATEX_SYMBOLS
                    .iter()
                    .find(|(name, _)| *name == &after[..name_len])
                    .map(|(_, sym)| *sym)
            })
            .flatten();
        match replacement {
            Some(sym) => {
                out.push_str(sym);
                rest = &after[name_len + 1..];
            },
            None => {
                out.push_str("$\\");
                rest = after;
            },
        }
    }
    out.push_str(rest);
    out
}

/// Strip the rendered attribution footer (and any preceding `---` separator) from an
/// LLM phase response. Mirrors the `"Generated by"` anchor used by `format_phase_toon`;
/// also handles the unsubstituted `{GENERATED_BY_SIGNATURE}` placeholder.
pub(crate) fn strip_attribution_block(s: &str) -> String {
    let cut = s.find("Generated by").map_or(s, |idx| &s[..idx]);
    let mut out = cut.replace("{GENERATED_BY_SIGNATURE}", "");
    out = out.trim_end().to_string();
    // Cutting at "Generated by" can leave trailing attribution scaffolding the LLM (or the
    // footer template) emitted just above the signature: a bare "Attribution" heading in any
    // markdown form ("*Attribution:" markdown footer, "Attribution:" toon footer,
    // "**Attribution**"/"## Attribution" the LLM sometimes writes) and/or a horizontal rule.
    // Strip them iteratively so none dangle before the following section (e.g. the OKF
    // `# Schema` heading).
    loop {
        let trimmed = out.trim_end();
        let (rest, last) = match trimmed.rfind('\n') {
            Some(idx) => (trimmed[..idx].trim_end(), trimmed[idx + 1..].trim()),
            None => ("", trimmed.trim()),
        };
        let bare = last
            .trim_start_matches('#')
            .trim()
            .trim_matches('*')
            .trim()
            .trim_end_matches(':')
            .trim();
        let is_attribution = bare.eq_ignore_ascii_case("attribution");
        let is_rule = last.len() >= 3 && last.chars().all(|c| matches!(c, '-' | '*' | '_'));
        if is_attribution || is_rule {
            out = rest.to_string();
            continue;
        }
        break;
    }
    out
}

/// Extract a single-sentence summary from the (attribution-stripped) Description response
/// for OKF's frontmatter `description:` key — OKF's spec calls for a single-sentence summary,
/// while the document body keeps the full prose. The Description response is structured as
/// lead prose followed by a "Notable Characteristics" section, so we keep only the leading
/// prose (dropping any "**Description**"-style header the LLM emits) and return its first
/// sentence, flattened onto one line.
fn okf_short_description(full: &str) -> String {
    let mut prose = full.trim();

    // Keep only the lead prose: cut at the "Notable Characteristics" section or a
    // horizontal rule, whichever comes first.
    let mut cut = prose.len();
    for marker in ["Notable Characteristics", "\n---", "\n***", "\n___"] {
        if let Some(idx) = prose.find(marker) {
            cut = cut.min(idx);
        }
    }
    prose = prose[..cut].trim();

    // Drop a leading "Description" header line (e.g. "**Description**", "# Description",
    // "Description:") the LLM sometimes prefixes.
    let Some(first) = prose.lines().find(|l| !l.trim().is_empty()) else {
        return String::new();
    };
    let bare = first
        .trim()
        .trim_start_matches('#')
        .trim()
        .trim_matches('*')
        .trim()
        .trim_end_matches(':')
        .trim();
    if bare.eq_ignore_ascii_case("description") {
        prose = prose[prose.find(first).map_or(0, |i| i + first.len())..].trim_start();
    }

    // Flatten whitespace/newlines so the sentence reads cleanly on one frontmatter line.
    let flat: String = prose.split_whitespace().collect::<Vec<_>>().join(" ");

    // Return the first sentence: text up to the first '.', '!' or '?' that is followed by
    // a space or end-of-string. A minimum length guards against early cuts on abbreviations
    // (e.g. "U.S."). ASCII-only terminator checks keep byte indices on char boundaries.
    const MIN_SENTENCE_LEN: usize = 40;
    let bytes = flat.as_bytes();
    for (i, &c) in bytes.iter().enumerate() {
        if matches!(c, b'.' | b'!' | b'?') {
            let end = i + 1;
            let at_boundary = end >= bytes.len() || bytes[end] == b' ';
            if at_boundary && end >= MIN_SENTENCE_LEN {
                return flat[..end].to_string();
            }
        }
    }
    flat
}

/// Build the frontmatter `tags:` YAML block from the Tags phase response.
///
/// Accepts a JSON object with a `tags` array (the JSON-format Tags response), a bare
/// JSON array, or a free-form string (comma- and/or newline-separated, tolerant of
/// leading list markers). Returns an empty string when there are no tags, so the
/// `{SEMANTICMD_TAGS}` placeholder collapses cleanly.
fn build_semanticmd_tags_frontmatter(tags: &serde_json::Value) -> String {
    use std::fmt::Write as _;

    // The JSON-format Tags response is `{"tags": [...], "attribution": "..."}`; unwrap to
    // the inner array so we list the tags, not the wrapper keys.
    if let Some(inner) = tags.get("tags") {
        return build_semanticmd_tags_frontmatter(inner);
    }
    let items: Vec<String> = match tags {
        serde_json::Value::Array(arr) => arr
            .iter()
            .filter_map(|v| match v {
                serde_json::Value::String(s) => Some(s.trim().to_string()),
                serde_json::Value::Null => None,
                other => Some(other.to_string()),
            })
            .filter(|s| !s.is_empty())
            .collect(),
        serde_json::Value::String(s) => s
            .split(['\n', ','])
            .map(|t| t.trim().trim_start_matches(['-', '*', ' ']).trim())
            .filter(|t| !t.is_empty())
            .map(ToString::to_string)
            .collect(),
        _ => Vec::new(),
    };
    if items.is_empty() {
        return String::new();
    }
    let mut block = String::from("tags:\n");
    for item in items {
        let _ = writeln!(block, "  - {}", yaml_scalar(&item));
    }
    block
}

/// Render a string as a YAML scalar safe for the semantic-md frontmatter
/// (`tags:`, `dataset:` fields, the concept index, …).
///
/// A "plain" scalar (alphanumeric start, then only `[A-Za-z0-9_.-]`) is emitted
/// bare — covering the `lowercase_underscore` tags describegpt normally produces.
/// Anything else (colons, spaces, `#`, newlines, leading indicators, quotes, …)
/// is emitted as a double-quoted scalar with the YAML escapes applied, so it can't
/// produce invalid or structurally different frontmatter.
///
/// Values that LOOK plain but that YAML would parse as a non-string implicit type
/// (`123`, `1.5`, `true`/`false`/`yes`/`no`/`null`/`~`, `.inf`/`.nan`, or a
/// `YYYY-MM-DD` timestamp) are also quoted, so a string value like `2026-01-01`
/// or `123` reaches consumers as a string rather than a date / number / bool.
fn yaml_scalar(s: &str) -> String {
    let is_plain = !s.is_empty()
        && s.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
        && !is_yaml_implicit_typed(s);
    if is_plain {
        return s.to_string();
    }
    let escaped = s
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t");
    format!("\"{escaped}\"")
}

/// True when `s` would be parsed by a YAML consumer as a non-string implicit
/// scalar (bool, null, integer, float, or `YYYY-MM-DD` timestamp), so a string
/// value must be quoted to preserve its type. Uses the liberal YAML 1.1 bool/null
/// set; numeric detection covers plain decimals (via Rust's `i64`/`f64` parsers,
/// which also handle `inf`/`nan`), YAML `_` digit separators (`1_000`,
/// `1_000.5`), and radix-prefixed integers (`0xFF`, `0o17`, `0b1010`).
fn is_yaml_implicit_typed(s: &str) -> bool {
    // YAML 1.1 booleans / nulls (case-insensitive), plus the `~` null indicator.
    if matches!(
        s.to_ascii_lowercase().as_str(),
        "null" | "~" | "true" | "false" | "yes" | "no" | "on" | "off" | "y" | "n"
    ) {
        return true;
    }
    // Decimal integer or float, including YAML's `_` digit separators (e.g.
    // `1_000`, `1_000.5`): Rust's parsers reject underscores, so retry on the
    // underscore-stripped form. Stripping a non-numeric identifier like
    // `v_1` -> `v1` still fails to parse, so this won't over-quote.
    if s.parse::<i64>().is_ok() || s.parse::<f64>().is_ok() {
        return true;
    }
    if s.contains('_') {
        let bare = s.replace('_', "");
        if bare.parse::<i64>().is_ok() || bare.parse::<f64>().is_ok() {
            return true;
        }
    }
    // Radix-prefixed integers (YAML/programmer forms), allowing `_` separators.
    let radix = |prefixes: [&str; 2], valid: fn(char) -> bool| {
        prefixes.iter().any(|p| {
            s.strip_prefix(p).is_some_and(|rest| {
                let digits = rest.replace('_', "");
                !digits.is_empty() && digits.chars().all(valid)
            })
        })
    };
    if radix(["0x", "0X"], |c| c.is_ascii_hexdigit())
        || radix(["0o", "0O"], |c| ('0'..='7').contains(&c))
        || radix(["0b", "0B"], |c| c == '0' || c == '1')
    {
        return true;
    }
    // `YYYY-MM-DD` prefix — the canonical YAML !!timestamp / ISO date form.
    // Single-pass over the first 10 bytes: '-' at positions 4 and 7, digits elsewhere.
    let b = s.as_bytes();
    b.len() >= 10
        && b.iter().take(10).enumerate().all(|(i, &c)| {
            if matches!(i, 4 | 7) {
                c == b'-'
            } else {
                c.is_ascii_digit()
            }
        })
}

/// Decide whether describegpt should auto-disable the completion timeout for a
/// localhost (local LLM) base URL.
///
/// Precedence: an explicit `--timeout` (`flag_timeout.is_some()`) or the
/// `QSV_TIMEOUT` env override (`qsv_timeout_env_set`) are explicit timeout sources
/// that always win. Only when neither is set AND the base URL points at a local LLM
/// (contains "localhost") do we disable the timeout — local models can take a long
/// time to load/respond and the 300s default would otherwise abort legitimate runs.
///
/// Pure (no env reads) so the behavior matrix is deterministically testable.
fn should_disable_localhost_timeout(
    flag_timeout: Option<u16>,
    qsv_timeout_env_set: bool,
    base_url: &str,
) -> bool {
    flag_timeout.is_none() && !qsv_timeout_env_set && base_url.contains("localhost")
}

/// Top-level orchestrator for all inference phases. Thin: runs `check_model`, dispatches
/// to the per-phase helpers in `Dictionary → Description → Tags → Prompt` order, applies
/// the max-tokens gate against the final phase's token usage, routes any SQL response
/// through `execute_sql_query_phase`, emits the accumulated JSON/TOON output, and persists
/// the session file.
fn run_inference_options(
    input_path: &str,
    args: &Args,
    api_key: &str,
    cache_type: &CacheType,
    analysis_results: &AnalysisResults,
) -> CliResult<()> {
    let llm_start = Instant::now();

    // Read the effective base URL FIRST so we can hand it to the
    // reqwest client (for retry host classification — reqwest's
    // `for_host` matches this against actual request hosts). The
    // effective URL is CLI > env > prompt_file > built-in default;
    // get_prompt_file applies that precedence and stores the result in
    // prompt_file.base_url. Using resolve_base_url(args) here would
    // skip the prompt_file fallback — codex review job 2372.
    let base_url = get_prompt_file(args)?.base_url.clone();

    // Resolve the completion timeout. An explicit --timeout, or the QSV_TIMEOUT
    // env override, always wins — even on localhost. Only when neither is set does a
    // localhost base URL (local LLM) disable the timeout entirely, since local models
    // can take a long time to load/respond and the 300s default would otherwise abort
    // legitimate runs. Mirrors the --max-tokens localhost auto-disable above.
    // util::timeout_secs reads QSV_TIMEOUT, so it is consulted whenever an explicit
    // timeout source exists. unwrap_or 0 because 0 is a valid timeout per the usage
    // text (it means "no timeout").
    let timeout_secs = if should_disable_localhost_timeout(
        args.flag_timeout,
        env::var("QSV_TIMEOUT").is_ok(),
        &base_url,
    ) {
        0
    } else {
        util::timeout_secs(args.flag_timeout.unwrap_or(300)).unwrap_or(0) as u16
    };

    let client = util::create_reqwest_blocking_client(
        args.flag_user_agent.clone(),
        timeout_secs,
        Some(base_url.clone()),
    )?;

    let model = check_model(&client, Some(api_key), args)?;
    let output_format = get_output_format(args)?;

    let mut total_json_output: serde_json::Value = json!({});
    let mut data_dict = CompletionResponse::default();
    let mut last_completion = CompletionResponse::default();
    let mut any_phase_ok = false;
    let mut has_sql_query = false;
    let mut session_state: Option<SessionState> = None;
    let mut prompt_system_prompt = String::new();

    let normalized_session_path: Option<String> = args
        .flag_session
        .as_ref()
        .map(|p| normalize_session_path(p));

    if args.flag_dictionary || args.flag_all || args.flag_prompt.is_some() {
        data_dict = run_dictionary_phase(
            args,
            &client,
            &model,
            api_key,
            cache_type,
            analysis_results,
            &mut total_json_output,
            &base_url,
            output_format,
        )?;
        // Intentionally do NOT update `last_completion` here: the original
        // behavior is that the max-tokens gate only fires against a
        // description/tags/prompt completion, so a dictionary-only run with
        // high token usage is not treated as an error.
        any_phase_ok = true;
    }

    if args.flag_description || args.flag_all {
        // `any_phase_ok` is passed as `degradable`: a description LLM completion failure is
        // downgraded to a warning (returns Ok(None)) only when an earlier phase already
        // produced emittable output. Prompt-render and output-write errors still propagate.
        if let Some(cr) = run_description_phase(
            args,
            &client,
            &model,
            api_key,
            cache_type,
            analysis_results,
            &data_dict.response,
            &mut total_json_output,
            &base_url,
            output_format,
            any_phase_ok,
        )? {
            last_completion = cr;
            any_phase_ok = true;
        }
    }

    if args.flag_tags || args.flag_all {
        // Only include dictionary context if dictionary was actually generated
        let dictionary_context = if args.flag_dictionary || args.flag_all {
            data_dict.response.as_str()
        } else {
            ""
        };
        // Same as the description phase: only a tags LLM completion failure is degradable
        // (when an earlier phase succeeded); render/output errors still propagate. Tags is
        // the last phase that consults `any_phase_ok` (Prompt stays fatal), so there is no
        // need to update it on success.
        if let Some(cr) = run_tags_phase(
            args,
            &client,
            &model,
            api_key,
            cache_type,
            analysis_results,
            dictionary_context,
            &mut total_json_output,
            &base_url,
            output_format,
            any_phase_ok,
        )? {
            last_completion = cr;
        }
    }

    if let Some(ref user_prompt) = args.flag_prompt {
        let outcome = run_prompt_phase(
            args,
            user_prompt,
            &client,
            &model,
            api_key,
            cache_type,
            analysis_results,
            &data_dict.response,
            normalized_session_path.as_deref(),
            &mut total_json_output,
            &base_url,
            output_format,
        )?;
        last_completion = outcome.completion_response;
        has_sql_query = outcome.has_sql_query;
        session_state = outcome.session_state;
        prompt_system_prompt = outcome.system_prompt;
    }

    // If --max-tokens is set and the last phase's completion token usage exceeded it,
    // fail now. This matches the pre-refactor behavior of checking against whichever
    // phase ran last.
    if args.flag_max_tokens > 0
        && last_completion.token_usage.completion >= args.flag_max_tokens as u64
    {
        return fail_clierror!(
            "Completion token usage is greater than or equal to --max-tokens ({}): {}",
            args.flag_max_tokens,
            last_completion.token_usage.completion,
        );
    }

    print_status("LLM inference/s completed.", Some(llm_start.elapsed()));

    if let Some(output) = &args.flag_output {
        // TSV mode doesn't write a single file at the --output path; per-phase helpers
        // derive per-kind siblings via `get_tsv_output_path` (e.g. `{filestem}.tags.tsv`).
        // Surface that in the status so users don't look for `output` verbatim.
        let message = if output_format == OutputFormat::Tsv {
            format!(
                "TSV output written using {output} as the base path (one derived file per phase, \
                 e.g. {{filestem}}.{{kind}}.tsv)"
            )
        } else {
            format!("Output written to {output}")
        };
        print_status(&message, None);
    }

    if let Some(sql_results) = &args.flag_sql_results
        && has_sql_query
    {
        execute_sql_query_phase(
            input_path,
            args,
            &client,
            &model,
            api_key,
            cache_type,
            &last_completion,
            &prompt_system_prompt,
            sql_results,
            &mut session_state,
            normalized_session_path.as_deref(),
        )?;
    }

    finalize_structured_output(args, &total_json_output, output_format)?;

    if let Some(ref state) = session_state
        && let Some(ref normalized_path) = normalized_session_path
    {
        save_session(Path::new(normalized_path), state)?;
    }

    Ok(())
}

/// The model a run with these arguments used for its cache keys. A run resolves the model
/// through `check_model`, so a short `--model gpt-oss-20b` is keyed as the endpoint's full
/// `openai/gpt-oss-20b`; `--forget` must resolve it the same way or find nothing. Best-effort,
/// because `--forget` needs no API key and may run offline: when the lookup fails, the name is
/// kept as given, with a note.
fn forget_model(args: &Args) -> CliResult<String> {
    let prompt_file = get_prompt_file(args)?;
    let given = prompt_file.model.clone();
    // --api-key wins over QSV_LLM_APIKEY, and `NONE` means NO key: resolve the
    // precedence before filtering, or `--api-key NONE` would fall through to
    // the environment's key and send it to this endpoint.
    let api_key = match args.flag_api_key.as_deref() {
        Some(k) if k.eq_ignore_ascii_case("NONE") => None,
        Some(k) => Some(k.to_string()),
        None => env::var("QSV_LLM_APIKEY").ok(),
    }
    .filter(|k| !k.is_empty());
    let resolved = util::create_reqwest_blocking_client(
        args.flag_user_agent.clone(),
        10,
        Some(prompt_file.base_url.clone()),
    )
    .and_then(|client| check_model(&client, api_key.as_deref(), args));
    Ok(resolved.unwrap_or_else(|e| {
        print_status(
            &format!(
                "--forget: could not look up the model `{given}` at the LLM API ({e}); using the \
                 name as given. If the cached run used a short model name, pass the full one."
            ),
            None,
        );
        given
    }))
}

fn forget_cached_answers(
    args: &Args,
    cache_type: &CacheType,
    analysis_results: &AnalysisResults,
) -> CliResult<()> {
    if cache_type == &CacheType::None {
        return fail_incorrectusage_clierror!(
            "--forget has no cache to remove from with --no-cache."
        );
    }
    let model = forget_model(args)?;
    let cached = |key: &str| {
        let key = key.to_string();
        if args.flag_redis_cache {
            GET_REDIS_COMPLETION.cache_get(&key).ok().flatten()
        } else {
            GET_DISKCACHE_COMPLETION.cache_get(&key).ok().flatten()
        }
    };

    let all = args.flag_all
        || !(args.flag_dictionary
            || args.flag_description
            || args.flag_tags
            || args.flag_prompt.is_some());
    let mut later_kinds = Vec::new();
    if all || args.flag_description {
        later_kinds.push(PromptType::Description);
    }
    if all || args.flag_tags {
        later_kinds.push(PromptType::Tags);
    }
    if args.flag_prompt.is_some() {
        later_kinds.push(PromptType::Prompt);
    }
    let forget_dictionary = all || args.flag_dictionary;
    let mut removed: HashMap<PromptType, bool> = HashMap::new();
    let mut remove = |kind: PromptType, key: Option<&str>| {
        let msg = format!("Removed the cached {kind} answer");
        let found = match key {
            Some(key) => remove_cache_entry_by_key(key, args, kind, &msg),
            None => remove_prompt_cache_entries_for_both_flags(args, kind, &model, &msg),
        };
        *removed.entry(kind).or_default() |= found;
    };
    let key_of = |kind: PromptType| get_cache_key(args, kind, &model);

    // Read before anything is removed: the dictionary answer is needed below even when it is
    // being forgotten itself.
    let dictionary_key = key_of(PromptType::Dictionary);
    let first_pass = cached(&dictionary_key);

    // A later phase is cached under the dictionary its run produced, or without one when that
    // run did not run the dictionary phase (e.g. `--description` alone). Remove both forms:
    // first the dictionary-less keys, while no dictionary is known, as in such a run.
    if forget_dictionary {
        remove(PromptType::Dictionary, Some(&dictionary_key));
    }
    for &kind in &later_kinds {
        if kind == PromptType::Prompt {
            remove(kind, None);
        } else {
            remove(kind, Some(&key_of(kind)));
        }
    }

    // Then rebuild that dictionary from its cached answer, as run_dictionary_phase builds it,
    // and remove the keys that include it.
    // keeps FIRST_PASS_DICT_JSON, which the refine key embeds, seeded until the end
    let mut _first_pass_guard = None;
    let mut dictionary_found = false;
    if let Some(first_pass) = first_pass {
        let built = if args.flag_two_pass {
            let (first_pass_entries, ..) =
                build_combined_dictionary_entries(args, analysis_results, &first_pass)?;
            _first_pass_guard = Some(FirstPassDictGuard::seed(
                build_first_pass_dictionary_json_string(args, &first_pass_entries),
            ));
            let refine_key = key_of(PromptType::DictionaryRefine);
            let refined = cached(&refine_key);
            if forget_dictionary {
                remove(PromptType::DictionaryRefine, Some(&refine_key));
            }
            match refined {
                Some(refine) => {
                    let (entries, relationships, ..) = build_combined_dictionary_entries_two_pass(
                        args,
                        analysis_results,
                        &first_pass,
                        &refine,
                    )?;
                    Some((entries, relationships))
                },
                None => None,
            }
        } else {
            let (entries, relationships, ..) =
                build_combined_dictionary_entries(args, analysis_results, &first_pass)?;
            Some((entries, relationships))
        };
        if let Some((entries, relationships)) = built {
            let dictionary_json = build_output_dictionary_json(args, &entries, &relationships);
            DATA_DICTIONARY_JSON
                .get_or_init(|| serde_json::to_string_pretty(&dictionary_json).unwrap());
            dictionary_found = true;
            for &kind in &later_kinds {
                if kind == PromptType::Prompt {
                    remove(kind, None);
                } else {
                    remove(kind, Some(&key_of(kind)));
                }
            }
        }
    }

    let mut reported: Vec<PromptType> = Vec::new();
    if forget_dictionary {
        reported.push(PromptType::Dictionary);
    }
    reported.extend(&later_kinds);
    for kind in reported {
        if removed.get(&kind).copied().unwrap_or_default() {
            continue;
        }
        if kind != PromptType::Dictionary && !dictionary_found {
            print_status(
                &format!(
                    "No cached {kind} answer found. One cached with a dictionary can only be \
                     located while that dictionary's answer is still cached."
                ),
                None,
            );
        } else {
            print_status(&format!("No cached {kind} answer found"), None);
        }
    }
    Ok(())
}

/// Remove a cache entry by key from whichever backend is active, printing `success_msg`
/// only when an entry was there to remove. Returns whether one was.
///
/// Backend selection mirrors `run`'s match on `(flag_no_cache, flag_redis_cache)`:
/// `--redis-cache` wins over the default disk cache, and `--no-cache` is a
/// no-op. Previously this always took the disk path when `--no-cache` was
/// false, so `--forget` / SQL-failure invalidation silently did nothing on
/// Redis installations.
fn remove_cache_entry_by_key(key: &str, args: &Args, kind: PromptType, success_msg: &str) -> bool {
    let key_string = key.to_string();
    let removed = if args.flag_redis_cache {
        // Through the cache store, not a raw `DEL <key>`: RedisCache stores entries under
        // an escaped `{namespace}:{prefix}:{key}`, which a raw key never matches.
        GET_REDIS_COMPLETION
            .cache_remove(&key_string)
            .map_err(|e| format!("{e:?}"))
    } else if !args.flag_no_cache {
        GET_DISKCACHE_COMPLETION
            .cache_remove(&key_string)
            .map_err(|e| format!("{e:?}"))
    } else {
        return false;
    };
    match removed {
        Err(e) => {
            print_status(
                &format!("Warning: Cannot remove cache entry for {kind}: {e}"),
                None,
            );
            false
        },
        Ok(None) => false,
        Ok(Some(_)) => {
            print_status(success_msg, None);
            if !args.flag_redis_cache
                && let Err(e) = GET_DISKCACHE_COMPLETION.flush()
            {
                print_status(&format!("Warning: Cannot flush disk cache: {e:?}"), None);
            }
            true
        },
    }
}

// Helper function to invalidate a specific cache entry by modifying the cache key
fn invalidate_cache_entry(args: &Args, kind: PromptType) -> CliResult<()> {
    let prompt_file = get_prompt_file(args)?;

    if kind == PromptType::Prompt {
        // Invalidate the validity flag so future cache lookups miss.
        invalidate_prompt_validity_flag(args, args.flag_prompt.as_ref());

        // The stored key encodes whichever flag was active at write time, so purge
        // both "valid" and "invalid" variants via the same helper used to build keys.
        remove_prompt_cache_entries_for_both_flags(
            args,
            kind,
            &prompt_file.model,
            &format!("Removed cache entry for {kind} due to SQL execution failure"),
        );
    } else {
        // For other kinds, remove the cache entry directly
        let key = get_cache_key(args, kind, &prompt_file.model);
        remove_cache_entry_by_key(
            &key,
            args,
            kind,
            &format!("Removed cache entry for {kind} due to SQL execution failure"),
        );
    }

    Ok(())
}

/// Remove `PromptType::Prompt` cache entries for both "valid" and "invalid" validity
/// flags, since the stored key is whichever flag was current at the time it was cached.
/// Returns whether either was there to remove.
fn remove_prompt_cache_entries_for_both_flags(
    args: &Args,
    kind: PromptType,
    actual_model: &str,
    success_msg: &str,
) -> bool {
    let mut removed = false;
    for flag in ["valid", "invalid"] {
        let key = get_cache_key_with_flag(args, kind, actual_model, flag);
        removed |= remove_cache_entry_by_key(&key, args, kind, success_msg);
    }
    removed
}

/// Determine which additional columns to include based on args
/// Returns a vector of column names in the order they should appear
/// Adds columns when `--addl-cols` is set; also retains a richer default stats
/// set on the `--format semanticmd` path so the per-column `### Statistics` block
/// has data without requiring `--addl-cols`.
/// `available_columns`: `IndexSet` of all additional columns (preserves CSV order)
fn determine_addl_cols(args: &Args, avail_cols: &IndexSet<String>) -> Vec<String> {
    // Default list of additional columns
    const DEFAULT_COLUMNS: &[&str] = &[
        "sort_order",
        "sortiness",
        "mean",
        "median",
        "mad",
        "stddev",
        "variance",
        "cv",
    ];

    // Richer default retained for the semantic-md `### Statistics` block. These
    // names match qsv stats headers exactly: the always-streaming set
    // (mean/stddev/variance/sparsity/{min,max}_length) plus the `--quartiles` set
    // (q1/q2_median/q3/iqr/inner-fences/skewness) — both describegpt defaults.
    // `uniqueness_ratio` is retained when available (requires --cardinality).
    const SEMANTICMD_DEFAULT_COLUMNS: &[&str] = &[
        "mean",
        "q2_median",
        "stddev",
        "variance",
        "q1",
        "q3",
        "iqr",
        "skewness",
        "lower_inner_fence",
        "upper_inner_fence",
        "mad",
        "sparsity",
        "uniqueness_ratio",
        "min_length",
        "max_length",
    ];

    // Standard columns that should never be included as additional columns
    let std_cols: HashSet<&str> = ["field", "type", "cardinality", "nullcount", "min", "max"]
        .iter()
        .copied()
        .collect();

    // An explicit `--addl-cols` (with or without `--addl-cols-list`) always wins.
    // Otherwise the semantic-md path retains the richer default set so its stats
    // block isn't empty; every other format with `--addl-cols` off retains nothing.
    let cols_to_include: Vec<String> = if args.flag_addl_cols {
        if let Some(list_str) = &args.flag_addl_cols_list {
            // Parse comma-separated list
            if list_str.trim().to_lowercase().starts_with("everything")
                || list_str.trim().to_lowercase().starts_with("moar")
            {
                // note that we use starts_with("everything") to match "everything" and
                // "everything!" the same is true for "moar" and "moar!"
                // Include all available columns except standard ones, preserving CSV order
                // IndexSet preserves insertion order, so we can iterate directly
                avail_cols
                    .iter()
                    .filter(|col| !std_cols.contains(col.as_str()))
                    .cloned()
                    .collect::<Vec<String>>()
            } else {
                // Parse comma-separated list
                list_str
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect()
            }
        } else {
            // Use default list when --addl-cols is set but --addl-cols-list is not provided
            DEFAULT_COLUMNS
                .iter()
                .map(std::string::ToString::to_string)
                .collect()
        }
    } else if matches!(get_output_format(args), Ok(OutputFormat::SemanticMd)) {
        SEMANTICMD_DEFAULT_COLUMNS
            .iter()
            .map(std::string::ToString::to_string)
            .collect()
    } else {
        return Vec::new();
    };

    // Filter to only include columns that exist in avail_cols and are not std cols,
    // preserving user-specified order for custom lists, CSV order for "everything"
    cols_to_include
        .into_iter()
        .filter(|col| avail_cols.contains(col) && !std_cols.contains(col.as_str()))
        .collect()
}

pub fn run(argv: &[&str]) -> CliResult<()> {
    let start_time = Instant::now();
    let mut args: Args = util::get_args(USAGE, argv)?;

    // Initialize Redis default connection string to localhost, using database 3 by default
    // when --redis-cache is enabled
    // describegpt uses db 3 by default, fetch uses db 1, and fetchpost uses db 2
    DEFAULT_REDIS_CONN_STRING
        .set("redis://127.0.0.1:6379/3".to_string())
        .unwrap();

    // Initialize the global quiet flag
    QUIET_FLAG.store(args.flag_quiet, std::sync::atomic::Ordering::Relaxed);

    // If --export-prompt is set, export the default prompts and exit
    if let Some(file_path) = &args.flag_export_prompt {
        let default_prompts = get_default_prompt_file_content();

        // Ensure the file path has a .toml extension
        let output_path = Path::new(file_path);
        let output_path = if output_path.extension().and_then(|ext| ext.to_str()) == Some("toml") {
            output_path.to_path_buf()
        } else {
            output_path.with_extension("toml")
        };

        // Write the default prompts to the file
        fs::write(&output_path, default_prompts)?;

        print_status(
            &format!("Exported default prompts to: {}", output_path.display()),
            None,
        );

        return Ok(());
    }

    // If --format tsv is used, require --output option
    if get_output_format(&args)? == OutputFormat::Tsv && args.flag_output.is_none() {
        return fail_incorrectusage_clierror!(
            "--format tsv requires the --output option to be specified."
        );
    }

    // --format jsonschema specific validation: schema is dictionary-centric, so require
    // a dictionary phase. --description/--tags piggyback on the dictionary schema (their
    // outputs become top-level `description` and `x-qsv.tags`); --prompt produces a
    // natural-language/SQL answer which is conceptually separate from a schema.
    // SemanticMd is likewise dictionary-centric: it emits a semantic-md data-dictionary
    // markdown document. --description becomes the `# Dataset` description and --tags are
    // embedded in the frontmatter; --prompt is conceptually separate and unsupported.
    let output_format_check = get_output_format(&args)?;
    if output_format_check == OutputFormat::JsonSchema {
        if !(args.flag_dictionary || args.flag_all) {
            return fail_incorrectusage_clierror!(
                "--format jsonschema requires --dictionary (or --all)."
            );
        }
        if args.flag_prompt.is_some() {
            return fail_incorrectusage_clierror!(
                "--format jsonschema is not compatible with --prompt."
            );
        }
    } else if output_format_check == OutputFormat::SemanticMd {
        if !(args.flag_dictionary || args.flag_all) {
            return fail_incorrectusage_clierror!(
                "--format semanticmd requires --dictionary (or --all)."
            );
        }
        if args.flag_prompt.is_some() {
            return fail_incorrectusage_clierror!(
                "--format semanticmd is not compatible with --prompt."
            );
        }
        // SemanticMd's per-column Concept ID + Role and the dataset grain are produced by
        // the content-type LLM pass (concept seeds from content_type). Auto-enable it so a
        // plain `--dictionary --format semanticmd` yields the full semantic document; this
        // is the documented gating ("SemanticMd implies --infer-content-type").
        args.flag_infer_content_type = true;
    } else if output_format_check == OutputFormat::Okf {
        // OKF is dictionary-centric like SemanticMd: it emits an Open Knowledge Format
        // markdown document. --description becomes the body prose + frontmatter description
        // and --tags are embedded in the frontmatter; --prompt is conceptually separate
        // and unsupported.
        if !(args.flag_dictionary || args.flag_all) {
            return fail_incorrectusage_clierror!("--format okf requires --dictionary (or --all).");
        }
        if args.flag_prompt.is_some() {
            return fail_incorrectusage_clierror!("--format okf is not compatible with --prompt.");
        }
        // Auto-enable content-type inference for parity with SemanticMd: it enriches the
        // per-column Description (and seeds Concept/Role used internally), giving a plain
        // `--dictionary --format okf` the same quality of column descriptions.
        args.flag_infer_content_type = true;
    } else if args.flag_allow_extra_cols && !args.flag_quiet {
        wwarn!("--allow-extra-cols is only meaningful with --format jsonschema; ignoring.");
    }

    // --prompt specific parameter validation
    if let Some(mut prompt) = args.flag_prompt.take() {
        // Check if prompt is a file path and read its contents if so
        if prompt.starts_with(util::FILE_PATH_PREFIX) {
            let prompt_file = prompt.strip_prefix(util::FILE_PATH_PREFIX).unwrap();
            prompt = fs::read_to_string(prompt_file)?;
        }
        args.flag_prompt = Some(prompt);

        // Now handle language auto-detection or explicit setting if necessary
        #[allow(unused)] // whatlang threshold is not used in qsvlite
        let (is_autodetect, threshold, explicit_language) =
            parse_language_option(args.flag_language.as_ref());

        if is_autodetect {
            #[cfg(feature = "whatlang")]
            {
                if let Some(prompt_text) = &args.flag_prompt {
                    // Chat mode keeps the legacy 0.8 confidence gate: it detects the language
                    // of the user's own prose PROMPT - free-flowing natural language, which is
                    // whatlang's actual design domain - not a proper-noun data table. It never
                    // writes x-qsv, so it is outside the #4406 blast radius, and a one-line
                    // prompt would fail the 3-chunk agreement split anyway.
                    let threshold = threshold.unwrap_or(DEFAULT_LANGDETECTION_THRESHOLD);
                    if let Some(detected_lang) = detect_language_from_prompt(prompt_text, threshold)
                    {
                        args.flag_language = Some(detected_lang);
                        if log::log_enabled!(log::Level::Debug) {
                            log::debug!(
                                "Auto-detected language from prompt: {}",
                                args.flag_language.as_ref().unwrap()
                            );
                        }
                    } else {
                        // Detection failed or confidence below threshold, clear language to use
                        // model default
                        args.flag_language = None;
                        if log::log_enabled!(log::Level::Debug) {
                            log::debug!(
                                "Language detection failed or confidence below threshold \
                                 ({:.1}%), using model default",
                                threshold * 100.0
                            );
                        }
                    }
                }
            }
            #[cfg(not(feature = "whatlang"))]
            {
                // whatlang feature not available, clear language to use model default
                args.flag_language = None;
            }
        } else if let Some(explicit_lang) = explicit_language {
            // Explicit language specified, use it as-is
            args.flag_language = Some(explicit_lang);
        }

        // now validate sample size
        if args.flag_sample_size < 10 {
            return fail_incorrectusage_clierror!("--sample-size must be at least 10.");
        }
    }

    // Initialize cache variables unconditionally
    // even when --no-cache is set as we need to initialize the cache variables
    // to prevent panics in the #[io_cached] macros.
    let diskcache_dir = if let Some(dir) = &args.flag_disk_cache_dir {
        if dir.starts_with('~') {
            util::expand_tilde(dir)
                .ok_or_else(|| {
                    CliError::Other(format!(
                        "Cannot expand tilde in --disk-cache-dir '{dir}': HOME is not set",
                    ))
                })?
                .to_string_lossy()
                .to_string()
        } else {
            dir.to_string()
        }
    } else {
        util::expand_tilde("~/.qsv-cache/describegpt")
            .ok_or_else(|| {
                CliError::Other(
                    "Cannot resolve default disk cache directory: HOME is not set".to_string(),
                )
            })?
            .to_string_lossy()
            .to_string()
    };

    // Initialize DiskCache Config unconditionally
    // safety: we're setting these OnceLocks unconditionally with guaranteed valid values
    DISKCACHE_DIR.set(diskcache_dir.clone()).unwrap();
    DISKCACHECONFIG.set(DiskCacheConfig::new()).unwrap();

    let cache_type = match (args.flag_no_cache, args.flag_redis_cache) {
        (false, false) => {
            // DISK CACHE
            // if --flush-cache is set, flush the cache directory
            if args.flag_flush_cache {
                if fs::metadata(&diskcache_dir).is_ok() {
                    if let Err(e) = fs::remove_dir_all(&diskcache_dir) {
                        return fail_clierror!(
                            r#"Cannot remove cache directory "{diskcache_dir}": {e:?}"#
                        );
                    }
                    print_status(
                        &format!("Flushed DiskCache directory: {diskcache_dir}"),
                        None,
                    );
                } else {
                    print_status(
                        &format!("Warning: DiskCache directory does not exist: {diskcache_dir}"),
                        None,
                    );
                }
                return Ok(());
            }

            // check if the cache directory exists, if it doesn't, create it
            if !diskcache_dir.is_empty()
                && let Err(e) = fs::create_dir_all(&diskcache_dir)
            {
                return fail_clierror!(r#"Cannot create cache directory "{diskcache_dir}": {e:?}"#);
            }

            if args.flag_fresh {
                CacheType::Fresh
            } else {
                CacheType::Disk
            }
        },
        (false, true) => {
            // REDIS CACHE
            // initialize Redis Config
            REDISCONFIG.set(RedisConfig::new()).unwrap();

            // check if redis connection is valid
            let conn_str = &REDISCONFIG.get().unwrap().conn_str;
            let redis_client = match redis::Client::open(conn_str.to_string()) {
                Ok(rc) => rc,
                Err(e) => {
                    return fail_incorrectusage_clierror!(
                        r#"Invalid Redis connection string "{conn_str}": {e:?}"#
                    );
                },
            };

            let mut redis_conn = match redis_client.get_connection() {
                Err(e) => {
                    return fail_clierror!(r#"Cannot connect to Redis using "{conn_str}": {e:?}"#);
                },
                Ok(x) => x,
            };

            if args.flag_flush_cache {
                redis::cmd("FLUSHDB")
                    .exec(&mut redis_conn)
                    .map_err(|_| "Cannot flush Redis cache")?;
                print_status("Flushed Redis database.", None);
                return Ok(());
            }

            if args.flag_fresh {
                CacheType::Fresh
            } else {
                CacheType::Redis
            }
        },
        (true, false) => CacheType::None,
        (true, true) => {
            // This case shouldn't be possible due to CLI arg validation,
            // but handle it gracefully just in case
            CacheType::None
        },
    };
    log::info!("Cache Type: {cache_type:?}");

    // Validate MCP sampling flags
    if args.flag_prepare_context && args.flag_process_response {
        return fail_incorrectusage_clierror!(
            "--prepare-context and --process-response are mutually exclusive."
        );
    }

    // --process-response mode: read LLM responses from stdin, process and output results
    // This branch is early because it doesn't need an input file or analysis step.
    if args.flag_process_response {
        // 50 MB limit to prevent unbounded memory usage from malformed input
        const MAX_STDIN_SIZE: u64 = 50 * 1024 * 1024;
        let stdin_data = {
            let mut buf = String::new();
            std::io::stdin()
                .take(MAX_STDIN_SIZE)
                .read_to_string(&mut buf)?;
            buf
        };
        if stdin_data.len() as u64 >= MAX_STDIN_SIZE {
            return fail_clierror!(
                "--process-response input exceeds {MAX_STDIN_SIZE} byte limit. Provide smaller \
                 JSON input on stdin."
            );
        }
        let input: ProcessResponseInput = serde_json::from_str(&stdin_data).map_err(|e| {
            CliError::Other(format!(
                "Failed to parse --process-response JSON from stdin: {e}"
            ))
        })?;

        let prompt_file = get_prompt_file(&args)?;
        let base_url = if prompt_file.base_url.is_empty() {
            "MCP sampling (no direct API call)".to_string()
        } else {
            prompt_file.base_url.clone()
        };
        let model = &input.model;
        let output_format = get_output_format(&args)?;

        let mut total_json_output: serde_json::Value = json!({});

        // Mirror the live path's detection & output-language resolution so --process-response
        // (MCP sampling) agrees with the --prepare-context run that produced these responses:
        // the dictionary output carries the dataset-language fields, and attribution reports
        // the same language the step-1 prompt asked for.
        //
        // Detection is ungated, as on the live path: every phase's attribution block (the
        // dictionary's, and the {GENERATED_BY_SIGNATURE} substituted into description/tags/
        // prompt responses below) reports the resolved language. Resolution also keeps a bare
        // threshold float out of attribution.
        #[cfg(feature = "whatlang")]
        detect_dataset_language(&input.analysis_results, args.flag_language.as_ref());
        resolve_output_language(&mut args);

        for phase in &input.phases {
            let kind: PromptType = phase
                .kind
                .parse()
                .map_err(|_| CliError::Other(format!("Unknown phase kind: {}", phase.kind)))?;

            let completion = CompletionResponse {
                response:    substitute_response_attribution(
                    &phase.response,
                    kind,
                    &args,
                    model,
                    &base_url,
                ),
                reasoning:   phase.reasoning.clone(),
                token_usage: phase.token_usage.clone(),
            };

            // In --process-response mode, FILE_HASH is not initialized, so updating the cache
            // here would use an inconsistent cache key. We intentionally skip cache updates
            // in this mode; the MCP server can re-run the full flow when needed.

            // Process the output for this phase
            process_phase_output(
                kind,
                &completion,
                &mut total_json_output,
                &args,
                &input.analysis_results,
                model,
                &base_url,
                output_format,
            )?;
        }

        // Delegate accumulated-output emission to the same finalizer the live
        // inference path uses so every accumulating format (Json, Toon,
        // JsonSchema, …) gets emitted consistently. Markdown/TSV are inline
        // emit-as-you-go and finalize_structured_output is a no-op for them.
        finalize_structured_output(&args, &total_json_output, output_format)?;

        return Ok(());
    }

    // Initialize tag vocabulary cache directory and CKAN settings if tag vocabulary is used
    #[cfg(feature = "feature_capable")]
    if args.flag_tag_vocab.is_some() {
        let qsv_cache_dir = lookup::set_qsv_cache_dir(&args.flag_cache_dir)?;
        TAG_VOCAB_CACHE_DIR.set(qsv_cache_dir)?;

        // Check the QSV_CKAN_API environment variable
        TAG_VOCAB_CKAN_API.set(if let Ok(api) = std::env::var("QSV_CKAN_API") {
            api
        } else {
            args.flag_ckan_api.clone()
        })?;

        // Check the QSV_CKAN_TOKEN environment variable
        TAG_VOCAB_CKAN_TOKEN
            .set(if let Ok(token) = std::env::var("QSV_CKAN_TOKEN") {
                Some(token)
            } else {
                args.flag_ckan_token.clone()
            })
            // safety: This OnceLock is being set unconditionally with a valid value before any
            // concurrent access, so unwrap is safe here.
            .unwrap();
    }

    // Resolve the EFFECTIVE base URL — the actual host the API request
    // will go to. This MUST include the prompt-file's base_url in the
    // precedence: CLI > env > prompt_file > built-in default. Using
    // resolve_base_url(args) here would skip the prompt_file fallback
    // and, with --prompt-file pointing at a remote provider and no
    // CLI/env URL, leave us reading "http://localhost:1234/v1" — passing
    // the localhost gate below and allowing an unauthenticated request
    // to the remote provider (codex review job 2372). get_prompt_file
    // applies the same precedence and writes the result into
    // prompt_file.base_url, so reading it here is the canonical value.
    //
    // (The earlier fix for codex review job 2363 — removing the docopt
    // default for --base-url — is what lets get_prompt_file's
    // Some-iff-explicit check on args.flag_base_url work correctly.)
    let effective_base_url = get_prompt_file(&args)?.base_url.clone();

    // Priority: CLI flag > Env var > default/error
    //
    // --prepare-context only emits prompt/context JSON and never calls
    // the LLM API, so skip the api-key requirement for that mode —
    // requiring credentials for a remote prompt-file URL would block a
    // legitimate no-network use case (codex review job 2373). The
    // --process-response branch above already returns before reaching
    // here, so it's not affected. `api_key` is unused on the
    // --prepare-context path; the empty string is a typed placeholder.
    // neither --prepare-context nor --forget calls the LLM
    let api_key: String = if args.flag_prepare_context || args.flag_forget {
        String::new()
    } else if effective_base_url.contains("localhost") {
        // Allow empty API key for localhost
        // Priority: CLI flag > Env var > empty
        args.flag_api_key
            .clone()
            .or_else(|| env::var("QSV_LLM_APIKEY").ok())
            .unwrap_or_default()
    } else {
        // Require API key for non-localhost
        // Priority: CLI flag > Env var > error
        if let Some(api_key) = &args.flag_api_key {
            // Allow "NONE" to suppress the API key
            if api_key.eq_ignore_ascii_case("NONE") {
                String::new()
            } else {
                api_key.clone()
            }
        } else if let Ok(val) = env::var("QSV_LLM_APIKEY") {
            val
        } else {
            return fail!(LLM_APIKEY_ERROR);
        }
    };

    // Check if num_tags is between 1 and 50
    if args.flag_num_tags < 1 || args.flag_num_tags > 50 {
        return fail_incorrectusage_clierror!("The --num-tags option must be between 1 and 50.");
    }

    // Check if addl-cols-list is set to "everything" or "everything!"
    if let Some(list_str) = &args.flag_addl_cols_list {
        // as a convenience, if addl-cols-list starts with "everything" or "moar"
        // set addl-cols to true
        let addl_cols_list = list_str.trim().to_lowercase();
        if addl_cols_list.starts_with("everything") || addl_cols_list.starts_with("moar") {
            args.flag_addl_cols = true;
        }

        // further, if addl-cols-list is set to "everything!" (exclamation point)
        // set stats-options to use --everything to force stats to compute "all" supported stats
        // we don't need to do this for "moar" as it will automatically compute all supported stats
        if list_str.trim().eq_ignore_ascii_case("everything!") {
            args.flag_stats_options =
                "--infer-dates --infer-boolean --everything --force --stats-jsonl".to_string();
        }
    }

    // Check if user gives arg_input
    if args.arg_input.is_none() {
        return fail_incorrectusage_clierror!("No input file specified.");
    }

    // Process input file
    // support stdin and auto-decompress snappy file
    // stdin/decompressed file is written to a temporary file in tmpdir
    // which is automatically deleted after the command finishes
    let tmpdir = tempfile::tempdir()?;
    let work_input = process_input(
        vec![PathBuf::from(
            // if no input file is specified, read from stdin "-"
            args.arg_input.as_deref().unwrap_or("-"),
        )],
        &tmpdir,
        "",
    )?;
    // safety: we just checked that there is at least one input file
    let input_path = work_input[0]
        .canonicalize()?
        .into_os_string()
        .into_string()
        // safety: canonicalize() ensures the path is valid
        .unwrap();

    // If no inference flags specified, print error message. `--forget` alone selects every
    // phase (forget_cached_answers), as USAGE says.
    if !args.flag_all
        && !args.flag_dictionary
        && !args.flag_description
        && !args.flag_tags
        && args.flag_prompt.is_none()
        && !args.flag_forget
    {
        return fail_incorrectusage_clierror!("No inference options specified.");
    // If --all flag is specified, but other inference flags are also set, print error message.
    } else if args.flag_all
        && (args.flag_dictionary
            || args.flag_description
            || args.flag_tags
            || args.flag_prompt.is_some())
    {
        return fail_incorrectusage_clierror!(
            "--all option cannot be specified with other inference flags."
        );
    } else if args.flag_prompt.is_some()
        && (args.flag_dictionary || args.flag_description || args.flag_tags)
    {
        return fail_incorrectusage_clierror!(
            "--prompt cannot be specified together with --dictionary, --description, or --tags."
        );
    }

    // --two-pass requires a dictionary-producing inference flag (--dictionary, --all, or
    // --prompt, which internally builds a dictionary for SQL RAG context).
    // With --forget, --two-pass says how the forgotten run built its dictionary (a later
    // phase's key includes that dictionary), so `--description --two-pass --forget` is valid.
    if args.flag_two_pass
        && !args.flag_dictionary
        && !args.flag_all
        && args.flag_prompt.is_none()
        && !args.flag_forget
    {
        return fail_incorrectusage_clierror!(
            "--two-pass requires --dictionary, --all, or --prompt."
        );
    }

    // --two-pass is incompatible with the MCP sampling flags. The refine pass needs the
    // first-pass LLM response as input, but --prepare-context emits prompts without ever
    // calling the LLM and --process-response consumes a single phase response per kind,
    // so neither can plumb the two-call dependency in this iteration.
    if args.flag_two_pass && (args.flag_prepare_context || args.flag_process_response) {
        return fail_incorrectusage_clierror!(
            "--two-pass cannot be used with --prepare-context or --process-response. MCP sampling \
             is single-turn per phase; the refine pass requires the first-pass LLM response and \
             is not currently supported in MCP mode."
        );
    }

    // --two-pass doubles dictionary LLM cost and latency. Without caching, every invocation
    // pays both passes; warn so the user doesn't accidentally burn tokens on retries.
    if args.flag_two_pass && args.flag_no_cache {
        print_status(
            "Warning: --two-pass with --no-cache will issue two uncached LLM calls per run (first \
             pass + refine). Consider omitting --no-cache to amortize cost across runs.",
            None,
        );
    }

    // There's nothing to infer from a file without data rows. Checked here and not in
    // perform_analysis, as cached analysis results skip that. `--forget` only clears cache entries.
    if !args.flag_forget
        && !Config::new(Some(&input_path))
            // as stats and frequency do, for QSV_TOGGLE_HEADERS
            .no_headers_flag(false)
            .reader()?
            .read_byte_record(&mut csv::ByteRecord::new())?
    {
        return fail_clierror!("Cannot describe the input: it has no data rows.");
    }

    // Calculate BLAKE3 hash of the input file early for cache key generation
    print_status(&format!("Calculating BLAKE3 hash of {input_path}..."), None);
    let start_hash_time = Instant::now();
    let file_hash = util::hash_blake3_file(Path::new(&input_path))?;
    FILE_HASH.set(file_hash.clone()).unwrap();
    print_status(
        &format!("(elapsed: {:.2?})", start_hash_time.elapsed()),
        None,
    );

    // Perform analysis
    print_status("Analyzing data...", None);
    let analysis_start = Instant::now();
    let analysis_results = if cache_type == CacheType::None {
        // No caching enabled, perform analysis directly
        perform_analysis(&args, &input_path)?
    } else {
        // Caching enabled, check cache
        print_status("  Checking analysis cache...", None);
        if let Some(results) = get_cached_analysis(&args, &cache_type, &file_hash, &input_path)? {
            // Cache hit, return cached results
            results
        } else {
            print_status("  Analysis cache miss. Performing data analysis...", None);
            let analysis_cachemiss_start = Instant::now();
            let results = perform_analysis(&args, &input_path)?;
            print_status("Analyzed data.", Some(analysis_cachemiss_start.elapsed()));
            results
        }
    };

    // get a random sample of the input file
    // only do this if --prompt is set
    let sample_file = tempfile::Builder::new()
        .prefix("qsv_sample_")
        .suffix(".csv")
        .tempfile()?;
    let sample_file_path = sample_file.path().display().to_string();
    if args.flag_prompt.is_some() {
        let sample_size = args.flag_sample_size.to_string();
        let sample_result = run_qsv_cmd(
            "sample",
            &[&sample_size, "--output", &sample_file_path],
            &input_path,
            &format!("Getting {sample_size} row sample data..."),
        );

        // If sample command fails, try slice as fallback
        if sample_result.is_err() {
            run_qsv_cmd(
                "slice",
                &["--len", &sample_size, "--output", &sample_file_path],
                &input_path,
                &format!("Getting {sample_size} row sample data (using slice)..."),
            )?;
        } else {
            sample_result?;
        }

        let _ = sample_file.keep();
        SAMPLE_FILE.set(sample_file_path)?;
    } else {
        SAMPLE_FILE.set(String::new())?;
    }

    print_status("Analyzed data.", Some(analysis_start.elapsed()));

    // Load and classify the optional --context-file ONCE, before any prompt is built, so every
    // inference phase (and the --prepare-context branch) reuses the same payload without
    // re-reading/re-encoding the file. A set-but-unreadable/oversized/unsupported file is a
    // hard error here. `.set` only fails if already set (run() is once-per-process); ignore.
    let _ = CONTEXT_FILE.set(load_context_file(&args)?);

    // Dataset-content language detection & output-language resolution.
    // Runs ONCE here — after analysis, before any prompt is built — so every prompt-building
    // path (--prepare-context and the live --dictionary/--description/--tags phases) sees the
    // same resolved output language, and the dictionary output's detected_language/_code/
    // _confidence fields are populated regardless of which phases run.
    #[cfg(feature = "whatlang")]
    detect_dataset_language(&analysis_results, args.flag_language.as_ref());

    // Resolve the output `language` template variable for the inference phases.
    // Chat mode (--prompt) already resolved it from the prompt text above.
    if args.flag_prompt.is_none() {
        resolve_output_language(&mut args);
    }

    // Here, not at cache setup: the cache keys include the file hash, the resolved output
    // language and the dictionary the forgotten run produced, all known only from this point.
    if args.flag_forget {
        return forget_cached_answers(&args, &cache_type, &analysis_results);
    }

    // --prepare-context mode: output prompts and cache state as JSON, then exit
    if args.flag_prepare_context {
        let prompt_file = get_prompt_file(&args)?;
        let model = args
            .flag_model
            .clone()
            .unwrap_or_else(|| prompt_file.model.clone());
        let cache_key_model = &model;

        let mut phases = Vec::new();

        // Determine which phases to run
        let run_dictionary = args.flag_dictionary || args.flag_all || args.flag_prompt.is_some();
        let run_description = args.flag_description || args.flag_all;
        let run_tags = args.flag_tags || args.flag_all;
        let run_prompt = args.flag_prompt.is_some();

        if run_dictionary {
            let (user_prompt, system_prompt, _) =
                get_prompt(PromptType::Dictionary, Some(&analysis_results), &args)?;
            let cache_key = get_cache_key(&args, PromptType::Dictionary, cache_key_model);
            let cached = lookup_cache(&cache_type, &cache_key);
            phases.push(PhaseContext {
                kind: PromptType::Dictionary.to_string(),
                system_prompt,
                user_prompt,
                max_tokens: args.flag_max_tokens,
                cache_key,
                cached_response: cached,
            });
        }
        if run_description {
            let (user_prompt, system_prompt, _) =
                get_prompt(PromptType::Description, Some(&analysis_results), &args)?;
            let cache_key = get_cache_key(&args, PromptType::Description, cache_key_model);
            let cached = lookup_cache(&cache_type, &cache_key);
            phases.push(PhaseContext {
                kind: PromptType::Description.to_string(),
                system_prompt,
                user_prompt,
                max_tokens: args.flag_max_tokens,
                cache_key,
                cached_response: cached,
            });
        }
        if run_tags {
            let (user_prompt, system_prompt, _) =
                get_prompt(PromptType::Tags, Some(&analysis_results), &args)?;
            let cache_key = get_cache_key(&args, PromptType::Tags, cache_key_model);
            let cached = lookup_cache(&cache_type, &cache_key);
            phases.push(PhaseContext {
                kind: PromptType::Tags.to_string(),
                system_prompt,
                user_prompt,
                max_tokens: args.flag_max_tokens,
                cache_key,
                cached_response: cached,
            });
        }
        if run_prompt {
            let (user_prompt, system_prompt, _) =
                get_prompt(PromptType::Prompt, Some(&analysis_results), &args)?;
            let cache_key = get_cache_key(&args, PromptType::Prompt, cache_key_model);
            let cached = lookup_cache(&cache_type, &cache_key);
            phases.push(PhaseContext {
                kind: PromptType::Prompt.to_string(),
                system_prompt,
                user_prompt,
                max_tokens: args.flag_max_tokens,
                cache_key,
                cached_response: cached,
            });
        }

        let output = PrepareContextOutput {
            phases,
            analysis_results,
            model,
            max_tokens: args.flag_max_tokens,
        };

        let json_output = serde_json::to_string_pretty(&output)?;
        println!("{json_output}");
        return Ok(());
    }

    print_status("\nInteracting with LLM...", None);

    // Run inference options
    run_inference_options(&input_path, &args, &api_key, &cache_type, &analysis_results)?;

    // Print total elapsed time
    print_status("\ndescribegpt DONE!", Some(start_time.elapsed()));

    // if using a Diskcache, explicitly flush it to ensure entries are written to disk
    if cache_type == CacheType::Disk || (!args.flag_no_cache && cache_type == CacheType::Fresh) {
        GET_DISKCACHE_COMPLETION
            .flush()
            .map_err(|e| CliError::Other(format!("Error flushing DiskCache: {e}")))?;

        // Also flush the analysis cache
        GET_DISKCACHE_ANALYSIS
            .flush()
            .map_err(|e| CliError::Other(format!("Error flushing Analysis DiskCache: {e}")))?;
    }

    // cleanup the sample file
    if let Some(sample_file_path) = SAMPLE_FILE.get()
        && !sample_file_path.is_empty()
    {
        // ignore failure to remove the file
        let _ = fs::remove_file(sample_file_path);
    }

    Ok(())
}

/// Makes `input_path` available in a temporary directory of its own, so that the stats cache
/// files of commands run on it stay apart from the ones beside the original. Its index comes
/// along, as date sniffing samples an indexed file throughout. `config` is the one the caller
/// already resolved for `input_path`, so a special format isn't converted once more.
fn link_input_without_stats_cache(
    input_path: &str,
    config: &Config,
) -> CliResult<(tempfile::TempDir, String)> {
    let input_path = Path::new(input_path);
    let mut builder = tempfile::Builder::new();
    // the input's own directory may be private
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o700));
    }
    let tmpdir = builder.tempdir()?;
    let linked_path = tmpdir
        .path()
        .join(input_path.file_name().ok_or("The input has no file name")?);
    // a hard link costs nothing, but doesn't work across file systems
    if fs::hard_link(input_path, &linked_path).is_err() {
        fs::copy(input_path, &linked_path)?;
    }
    // Only an index that can be used: a copy gets a new modification time on some platforms
    // (e.g. Linux), so a stale one that could not be rebuilt would no longer look stale. It is
    // copied and not linked, as an index older than a copied input would be stale.
    if matches!(config.index_files(), Ok(Some(_))) {
        let linked_index_path = util::idx_path(&linked_path);
        if fs::copy(util::idx_path(input_path), &linked_index_path).is_err() {
            let _ = fs::remove_file(&linked_index_path);
        }
    }
    // JSON and JSONL inputs are read with the schema beside them
    #[cfg(feature = "polars")]
    if matches!(
        crate::config::get_special_format(input_path),
        crate::config::SpecialFormat::Json | crate::config::SpecialFormat::Jsonl
    ) {
        let pschema_path = util::pschema_path(input_path);
        if pschema_path.exists() {
            fs::copy(pschema_path, util::pschema_path(&linked_path))?;
        }
    }
    let linked_path = linked_path.to_string_lossy().into_owned();
    Ok((tmpdir, linked_path))
}

// Perform the actual data analysis (stats, frequency, headers)
fn perform_analysis(args: &Args, input_path: &str) -> CliResult<AnalysisResults> {
    // check if the input file is indexed, if not, index it for performance
    let config = Config::new(Some(&input_path.to_string()));
    if config.index_files().is_err() {
        let _ = run_qsv_cmd("index", &[], input_path, "  Indexed")?;
    }

    // get the delimiter of the input file
    let delimiter = config.get_delimiter();

    // Check if stats should be read from a file (file: prefix)
    let stats = if let Some(stats_file) = args.flag_stats_options.strip_prefix("file:") {
        let stats_path = Path::new(stats_file);
        print_status(
            &format!("  Reading Summary Statistics from file '{stats_file}'..."),
            None,
        );
        fs::read_to_string(stats_path).map_err(|e| {
            CliError::Other(format!(
                "Failed to read stats file '{}': {e}",
                stats_path.display()
            ))
        })?
    } else {
        // stats and moarstats leave a stats cache beside the file they read, and can reuse one
        // that is already there. moarstats even returns its results through it. Spooled stdin is
        // already in a temporary directory, and is only recognized by its own path.
        let uncached_input = if env::var("QSV_STATSCACHE_MODE")
            .is_ok_and(|mode| mode.eq_ignore_ascii_case("none"))
            && !crate::config::is_stdin_spool(Path::new(input_path))
        {
            Some(link_input_without_stats_cache(input_path, &config)?)
        } else {
            None
        };
        let input_path = uncached_input
            .as_ref()
            .map_or(input_path, |(_, path)| path.as_str());

        // Decide if we want to use moarstats or stats
        let (stats_output, _) = match args
            .flag_addl_cols_list
            .as_deref()
            .map(|s| s.trim().to_lowercase())
        {
            Some(ref addl) if addl == "moar" || addl == "moar!" => {
                // Use moarstats when requested
                let stats_cmd: Vec<&str> = if addl == "moar!" {
                    vec!["--advanced"] // also get gini coefficient, kurtosis, and shannon entropy
                } else {
                    vec![]
                };
                print_status(
                    &format!("  Compiling Summary Statistics (options: '{addl}')..."),
                    None,
                );
                // moarstats writes output to <input>.stats.csv
                run_qsv_cmd("moarstats", &stats_cmd, input_path, " ")?;
                let stats_csv_path = Path::new(input_path).with_extension("stats.csv");
                let stats = fs::read_to_string(&stats_csv_path).map_err(|e| {
                    CliError::Other(format!(
                        "Failed to read moarstats output file '{}': {e}",
                        stats_csv_path.display()
                    ))
                })?;
                (stats, String::new())
            },
            _ => {
                // Use regular stats
                print_status(
                    &format!(
                        "  Compiling Summary Statistics (options: '{}')...",
                        args.flag_stats_options
                    ),
                    None,
                );
                let stats_args_vec: Vec<&str> =
                    args.flag_stats_options.split_whitespace().collect();
                run_qsv_cmd("stats", &stats_args_vec, input_path, " ")?
            },
        };
        stats_output
    };

    // Check if frequency should be read from a file (file: prefix)
    let frequency = if let Some(freq_file) = args.flag_freq_options.strip_prefix("file:") {
        let freq_path = Path::new(freq_file);
        print_status(
            &format!("  Reading Frequency Distribution from file '{freq_file}'..."),
            None,
        );
        fs::read_to_string(freq_path).map_err(|e| {
            CliError::Other(format!(
                "Failed to read frequency file '{}': {e}",
                freq_path.display()
            ))
        })?
    } else {
        // Build frequency command arguments with smart merging
        // If --freq-options contains --limit, use it as-is
        // Otherwise, prepend --limit from --enum-threshold for backward compatibility
        let frequency_args_vec: Vec<String> = args
            .flag_freq_options
            .split_whitespace()
            .map(std::string::ToString::to_string)
            .collect();

        let contains_limit = frequency_args_vec
            .iter()
            .any(|arg| arg == "--limit" || arg == "-l");

        let final_frequency_args: Vec<String> = if contains_limit {
            frequency_args_vec
        } else {
            // Prepend --limit <enum_threshold> if not present
            let mut combined = vec!["--limit".to_string(), args.flag_enum_threshold.to_string()];
            combined.extend(frequency_args_vec);
            combined
        };

        print_status(
            &format!(
                "  Compiling Frequency Distribution (options: '{}')...",
                final_frequency_args.join(" ")
            ),
            None,
        );

        let frequency_args_str: Vec<&str> = final_frequency_args
            .iter()
            .map(std::string::String::as_str)
            .collect();

        let (freq_output, _) = run_qsv_cmd("frequency", &frequency_args_str, input_path, " ")?;
        freq_output
    };

    // this is instantaneous, so no need to print start/end status
    let (headers, _) = run_qsv_cmd(
        "slice",
        &["--len", "1", "--no-headers"],
        input_path,
        "  Headers retrieved",
    )?;

    // Get the file hash that was already calculated
    let file_hash = FILE_HASH.get().unwrap_or(&String::new()).clone();

    Ok(AnalysisResults {
        stats,
        frequency,
        headers,
        file_hash,
        delimiter: delimiter as char,
    })
}

// Get cached analysis results
fn get_cached_analysis(
    args: &Args,
    cache_type: &CacheType,
    file_hash: &str,
    input_path: &str,
) -> CliResult<Option<AnalysisResults>> {
    match cache_type {
        CacheType::Disk => {
            let result = get_diskcache_analysis(args, file_hash, input_path)?;
            if result.was_cached() {
                print_status("    Analysis disk cache hit!", None);
            }
            // Always return the result, whether it was cached or not,
            // since the cache function has already performed the analysis
            Ok(Some(result.into_inner()))
        },
        CacheType::Redis => {
            let result = get_redis_analysis(args, file_hash, input_path)?;
            if result.was_cached() {
                print_status("    Analysis Redis cache hit!", None);
            }
            // Always return the result, whether it was cached or not,
            // since the cache function has already performed the analysis
            Ok(Some(result.into_inner()))
        },
        CacheType::Fresh => {
            // Always use cached analysis results, even with --fresh
            // as the file hash guarantees the cached analysis results are valid
            let result = if args.flag_redis_cache {
                get_redis_analysis(args, file_hash, input_path)?
            } else {
                get_diskcache_analysis(args, file_hash, input_path)?
            };
            if result.was_cached() {
                print_status("    Analysis cache hit!", None);
            }
            Ok(Some(result.into_inner()))
        },
        CacheType::None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ODD_STEMS: [&str; 8] = [
        "boston311",
        "boston311-100",
        "2024",
        "order",
        "my data",
        "a.b",
        "data(1)",
        "a$1",
    ];

    #[test]
    fn scoring_sql_round_trips_the_table_placeholder() {
        let template = "SELECT COUNT(*) AS n\nFROM {INPUT_TABLE_NAME}\nWHERE x IN (SELECT y FROM \
                        {INPUT_TABLE_NAME}) AND z = 1";
        for stem in ODD_STEMS {
            let scoring = to_scoring_sql(template, stem, false);
            assert_eq!(
                scoring,
                template.replace(INPUT_TABLE_NAME, &format!("\"{stem}\""))
            );
            assert_eq!(restore_table_placeholder(&scoring, stem), template);
        }
        assert_eq!(input_table_ref(r#"a"b"#, false), r#""a""b""#);
        let scoring = to_scoring_sql(template, r#"a"b"#, false);
        assert_eq!(restore_table_placeholder(&scoring, r#"a"b"#), template);
    }

    /// The LLM picks how to write the table name in a refined query. A closing quote left behind
    /// makes the query unparseable.
    #[test]
    fn restore_table_placeholder_consumes_both_quotes() {
        for stem in ODD_STEMS {
            for quote in ["\"", "'", "`", ""] {
                for next in ["\nWHERE x", " WHERE x", ";", ")", ""] {
                    assert_eq!(
                        restore_table_placeholder(
                            &format!("SELECT 1 from {quote}{stem}{quote}{next}"),
                            stem
                        ),
                        format!("SELECT 1 from {INPUT_TABLE_NAME}{next}"),
                    );
                }
            }
        }
        // only table positions, and only whole names
        let sql = "SELECT 'boston311', \"boston311\" FROM boston3112";
        assert_eq!(restore_table_placeholder(sql, "boston311"), sql);
    }

    #[test]
    fn to_scoring_sql_accepts_a_placeholder_the_llm_quoted() {
        for quote in ["\"", "'", "`"] {
            assert_eq!(
                to_scoring_sql(
                    &format!("SELECT 1 FROM {quote}{INPUT_TABLE_NAME}{quote}\nWHERE x"),
                    "a-b",
                    false
                ),
                "SELECT 1 FROM \"a-b\"\nWHERE x"
            );
        }
        assert_eq!(
            to_scoring_sql(
                r#"SELECT "{INPUT_TABLE_NAME}".x FROM "{INPUT_TABLE_NAME}""#,
                "a-b",
                false
            ),
            r#"SELECT "a-b".x FROM "a-b""#
        );
    }

    /// `read_csv_auto(<placeholder>)` is what the `DuckDB` guidance asks for, but `scoresql` can't
    /// plan it, as the file stem isn't a path.
    #[test]
    fn to_scoring_sql_replaces_read_csv_auto_in_duckdb_mode() {
        for call in [
            "read_csv_auto({INPUT_TABLE_NAME})",
            "read_csv_auto('{INPUT_TABLE_NAME}')",
            "READ_CSV_AUTO (\"a-b\")",
            "read_csv_auto(\"a(1)\", header = true)",
        ] {
            let sql = format!("SELECT 1\nFROM {call}\nWHERE x");
            let scoring = to_scoring_sql(&sql, "a-b", true);
            assert_eq!(scoring, "SELECT 1\nFROM main.\"a-b\"\nWHERE x");
            // it's applied again to the query to run
            assert_eq!(to_scoring_sql(&scoring, "a-b", true), scoring);
        }
        // a bare name that needs quoting is quoted, but may be a CTE's if it doesn't
        assert_eq!(
            to_scoring_sql("SELECT a-b.x FROM a-b WHERE y <> 'from a-b'", "a-b", true),
            r#"SELECT "a-b".x FROM "a-b" WHERE y <> 'from a-b'"#
        );
        assert_eq!(
            to_scoring_sql("SELECT x FROM data", "data", true),
            "SELECT x FROM data"
        );
    }

    /// A Data Dictionary is a SHARED artifact, so its provenance command line must not disclose
    /// the author's directory layout through `argv[0]`.
    #[test]
    fn normalize_command_line_strips_only_the_binary_directory() {
        let line = |v: &[&str]| normalize_command_line(v.iter().map(ToString::to_string));

        // the actual leak: an absolute path to the built binary
        assert_eq!(
            line(&[
                "/Users/someone/GitHub/qsv/target/debug/qsv",
                "describegpt",
                "sales.csv"
            ]),
            "qsv describegpt sales.csv"
        );
        // relative invocations normalize to the same thing
        assert_eq!(
            line(&["../../target/debug/qsv", "describegpt"]),
            "qsv describegpt"
        );
        // the variant name is preserved -- it is not always "qsv"
        assert_eq!(line(&["/opt/bin/qsvlite", "stats"]), "qsvlite stats");
        // a bare name is already normalized
        assert_eq!(line(&["qsv", "describegpt"]), "qsv describegpt");

        // USER arguments are left verbatim, including an absolute input path: which file was
        // described is meaningful provenance, and a line labelled "Command line" must still
        // reproduce the command that ran.
        assert_eq!(
            line(&["/x/y/qsv", "describegpt", "/Users/someone/Downloads/in.csv"]),
            "qsv describegpt /Users/someone/Downloads/in.csv"
        );

        // degenerate argv: no panic, no dropped program
        assert_eq!(line(&[]), "");
        assert_eq!(line(&[""]), "");
        assert_eq!(line(&["..", "x"]), ".. x");
    }

    /// The provenance command line is copied into every generated (shareable) artifact, so the
    /// values of secret-bearing options must never appear in it, however they were spelled.
    #[test]
    fn normalize_command_line_redacts_secret_option_values() {
        let line = |v: &[&str]| normalize_command_line(v.iter().map(ToString::to_string));
        let key = "sk-or-v1-0123456789abcdef";

        for (argv, expected) in [
            (
                vec!["qsv", "describegpt", "in.csv", "--api-key", key, "--all"],
                "qsv describegpt in.csv --api-key [REDACTED] --all",
            ),
            (
                vec![
                    "qsv",
                    "describegpt",
                    "in.csv",
                    "--api-key=sk-or-v1-0123456789abcdef",
                ],
                "qsv describegpt in.csv --api-key=[REDACTED]",
            ),
            (
                vec!["qsv", "describegpt", "-k", key, "in.csv"],
                "qsv describegpt -k [REDACTED] in.csv",
            ),
            (
                vec![
                    "qsv",
                    "describegpt",
                    "-ksk-or-v1-0123456789abcdef",
                    "in.csv",
                ],
                "qsv describegpt -k[REDACTED] in.csv",
            ),
            // `-A` is a flag, so `-Ak` is `--all` followed by `-k`
            (
                vec!["qsv", "describegpt", "-Ak", key, "in.csv"],
                "qsv describegpt -Ak [REDACTED] in.csv",
            ),
            (
                vec![
                    "qsv",
                    "describegpt",
                    "-qAksk-or-v1-0123456789abcdef",
                    "in.csv",
                ],
                "qsv describegpt -qAk[REDACTED] in.csv",
            ),
            (
                vec![
                    "qsv",
                    "describegpt",
                    "--ckan-token",
                    "tok-123",
                    "--ckan-token=tok-456",
                ],
                "qsv describegpt --ckan-token [REDACTED] --ckan-token=[REDACTED]",
            ),
        ] {
            let got = line(&argv);
            assert_eq!(got, expected, "{argv:?}");
            assert!(
                !got.contains("sk-or-v1") && !got.contains("tok-"),
                "{argv:?}"
            );
        }

        // not secrets: values of other options, including ones containing a `k`, are verbatim
        for argv in [
            // `-m` takes a value, so the `k` in `-mkimi` is part of the model name
            vec![
                "qsv",
                "describegpt",
                "-mkimi-k2",
                "-u",
                "http://localhost:1234/v1",
            ],
            vec!["qsv", "describegpt", "-p", "rank by kWh", "--model", "k"],
            // only exact option names: `--ckan-api` is not `--ckan-token`
            vec![
                "qsv",
                "describegpt",
                "--ckan-api",
                "https://ckan.example/api/3/action",
            ],
            vec!["qsv", "describegpt", "in.csv", "-"],
        ] {
            assert_eq!(line(&argv), argv.join(" "), "{argv:?}");
        }

        // after `--`, everything is a positional argument
        assert_eq!(
            line(&["qsv", "describegpt", "--", "-k", "--api-key"]),
            "qsv describegpt -- -k --api-key"
        );
        // a trailing secret option with no value: nothing to redact, and no panic
        assert_eq!(
            line(&["qsv", "describegpt", "--api-key"]),
            "qsv describegpt --api-key"
        );
    }

    #[test]
    fn parse_language_option_classifies_thresholds_and_explicit_languages() {
        // unset -> autodetect with NO confidence floor (agreement is the gate)
        assert_eq!(parse_language_option(None), (true, None, None));

        // in-range floats are optional extra confidence floors, never output languages
        for (input, expected) in [("0.9", 0.9_f64), ("0.0", 0.0), ("1.0", 1.0)] {
            let (is_autodetect, min_confidence, explicit) =
                parse_language_option(Some(&input.to_string()));
            assert!(is_autodetect, "{input} should enable autodetection");
            let floor = min_confidence.expect("an explicit float must yield Some(floor)");
            assert!((floor - expected).abs() < f64::EPSILON, "{input}");
            assert!(explicit.is_none(), "{input} must not become a language");
        }

        // out-of-range floats and plain strings are explicit languages
        for input in ["1.5", "-0.1", "Spanish", "Pirate"] {
            assert_eq!(
                parse_language_option(Some(&input.to_string())),
                (false, None, Some(input.to_string())),
                "{input} should be treated as an explicit language"
            );
        }
    }

    #[test]
    fn is_blank_completion_detects_empty_and_whitespace() {
        assert!(is_blank_completion(""));
        assert!(is_blank_completion("   "));
        assert!(is_blank_completion("\n\t \r\n"));
        assert!(!is_blank_completion("x"));
        assert!(!is_blank_completion("  hello  "));
    }

    #[test]
    fn token_usage_completion_tps_math() {
        // issue #4051 example: 10000 completion tokens over 267842 ms -> 37.34 tps
        let tu = TokenUsage {
            prompt:     24606,
            completion: 10000,
            total:      34606,
            elapsed:    267842,
        };
        assert_eq!(tu.completion_tps(), 37.34);
    }

    #[test]
    fn token_usage_completion_tps_zero_elapsed_guard() {
        // elapsed == 0 must not divide by zero
        let tu = TokenUsage {
            prompt:     12,
            completion: 34,
            total:      46,
            elapsed:    0,
        };
        assert_eq!(tu.completion_tps(), 0.0);
    }

    #[test]
    fn token_usage_debug_includes_completion_tps() {
        // 34 completion tokens over 789 ms -> 43.09 tps
        let tu = TokenUsage {
            prompt:     12,
            completion: 34,
            total:      46,
            elapsed:    789,
        };
        assert_eq!(
            format!("{tu:?}"),
            "TokenUsage { prompt: 12, completion: 34, total: 46, elapsed: 789, completion_tps: \
             43.09 }"
        );
    }

    #[test]
    fn extract_json_handles_fenced_json() {
        let out = "Here is the result:\n```json\n{\"a\": 1, \"b\": \"x\"}\n```\nTrailing text.";
        let v = extract_json_from_output(out).unwrap();
        assert_eq!(v["a"], 1);
        assert_eq!(v["b"], "x");
    }

    #[test]
    fn classify_context_file_text_payloads() {
        // explicit text MIME -> Text
        let cf = classify_context_file(
            "text/plain",
            b"hello world",
            "notes.txt",
            "notes.txt".into(),
        )
        .expect("text/plain should classify");
        assert!(matches!(cf, ContextFile::Text(ref s) if s == "hello world"));

        // markdown -> Text
        let cf = classify_context_file("text/markdown", b"# Title", "notes.md", "notes.md".into())
            .expect("markdown should classify");
        assert!(matches!(cf, ContextFile::Text(_)));

        // octet-stream that is really UTF-8 text falls back to Text (preserves legacy behavior)
        let cf = classify_context_file("application/octet-stream", b"plain", "f", "f".into())
            .expect("utf-8 octet-stream should classify as text");
        assert!(matches!(cf, ContextFile::Text(ref s) if s == "plain"));
    }

    #[test]
    fn classify_context_file_binary_attachments() {
        let cf = classify_context_file(
            "image/png",
            &[0x89, b'P', b'N', b'G'],
            "c.png",
            "c.png".into(),
        )
        .expect("png should classify");
        match cf {
            ContextFile::Attachment {
                mime,
                kind,
                b64,
                filename,
            } => {
                assert_eq!(mime, "image/png");
                assert_eq!(kind, AttachmentKind::Image);
                assert_eq!(filename, "c.png");
                assert!(!b64.is_empty());
            },
            ContextFile::Text(_) => panic!("expected image attachment"),
        }

        let cf = classify_context_file("application/pdf", b"%PDF-1.4", "r.pdf", "r.pdf".into())
            .expect("pdf should classify");
        match cf {
            ContextFile::Attachment { mime, kind, .. } => {
                assert_eq!(mime, "application/pdf");
                assert_eq!(kind, AttachmentKind::File);
            },
            ContextFile::Text(_) => panic!("expected file attachment"),
        }
    }

    #[test]
    fn classify_context_file_rejects_office_and_unknown_binary() {
        // Word/PowerPoint are explicitly unsupported (no read of the file needed).
        let err =
            classify_context_file(DOCX_MIME, b"PK\x03\x04", "d.docx", "d.docx".into()).unwrap_err();
        assert!(err.to_string().contains("Word/PowerPoint"), "got: {err}");

        let err =
            classify_context_file(PPTX_MIME, b"PK\x03\x04", "s.pptx", "s.pptx".into()).unwrap_err();
        assert!(err.to_string().contains("Word/PowerPoint"), "got: {err}");

        // Unknown binary (unrecognized MIME, not valid UTF-8) is rejected.
        let err =
            classify_context_file("application/x-thing", &[0xff, 0xfe, 0x00], "x", "x".into())
                .unwrap_err();
        assert!(err.to_string().contains("unsupported type"), "got: {err}");
    }

    #[test]
    fn context_file_attachment_marker_text() {
        let cf = classify_context_file(
            "image/png",
            &[0x89, b'P', b'N', b'G'],
            "chart.png",
            "chart.png".into(),
        )
        .unwrap();
        let marker = cf.context_text();
        assert!(marker.contains("chart.png"), "got: {marker}");
        assert!(marker.contains("image"), "got: {marker}");

        let cf = classify_context_file(
            "application/pdf",
            b"%PDF-1.4",
            "report.pdf",
            "report.pdf".into(),
        )
        .unwrap();
        let marker = cf.context_text();
        assert!(marker.contains("report.pdf"), "got: {marker}");
        assert!(marker.contains("document"), "got: {marker}");
    }

    #[test]
    fn extract_spreadsheet_to_csv_reads_xlsx() {
        let csv = extract_spreadsheet_to_csv("resources/test/excel-xlsx.xlsx")
            .expect("should extract xlsx fixture");
        assert!(
            csv.contains("# Sheet:"),
            "expected a sheet header, got: {csv}"
        );
        assert!(!csv.trim().is_empty());
    }

    #[test]
    fn localhost_timeout_disable_matrix() {
        // (flag_timeout, qsv_timeout_env_set, base_url, expect_disable)
        let cases = [
            // unset + localhost, no env override => auto-disable
            (None, false, "http://localhost:1234/v1", true),
            (None, false, "http://127.0.0.1:11434/v1", false), // only "localhost" literal triggers
            // unset + non-localhost => keep default timeout
            (None, false, "https://api.openai.com/v1", false),
            // explicit --timeout overrides localhost auto-disable
            (Some(30), false, "http://localhost:1234/v1", false),
            (Some(0), false, "http://localhost:1234/v1", false),
            // QSV_TIMEOUT env override also wins over localhost auto-disable
            (None, true, "http://localhost:1234/v1", false),
            // explicit + env on non-localhost are never "disable" decisions
            (Some(30), true, "https://api.openai.com/v1", false),
        ];
        for (flag_timeout, env_set, base_url, expect_disable) in cases {
            assert_eq!(
                should_disable_localhost_timeout(flag_timeout, env_set, base_url),
                expect_disable,
                "flag_timeout={flag_timeout:?} env_set={env_set} base_url={base_url}"
            );
        }
    }

    #[test]
    fn extract_json_handles_unfenced_with_trailing_text() {
        let out = "{\"k\": 42}\n\nThe value is 42.";
        let v = extract_json_from_output(out).unwrap();
        assert_eq!(v["k"], 42);
    }

    #[test]
    fn extract_json_handles_braces_inside_strings() {
        // The old non-greedy regex would stop at the first `}`, truncating and
        // corrupting this. The streaming parser handles it correctly.
        let out = r#"Response: {"sql": "SELECT * FROM t WHERE x = '}'", "ok": true}"#;
        let v = extract_json_from_output(out).unwrap();
        assert_eq!(v["sql"], "SELECT * FROM t WHERE x = '}'");
        assert_eq!(v["ok"], true);
    }

    #[test]
    fn extract_json_handles_array() {
        let out = "The tags are:\n[\"one\", \"two\", \"three\"]";
        let v = extract_json_from_output(out).unwrap();
        assert_eq!(v.as_array().unwrap().len(), 3);
    }

    #[test]
    fn extract_json_repairs_unescaped_newlines_in_string() {
        // Actual newline between "line1" and "line2" inside a JSON string — invalid JSON,
        // but try_fix_json should escape it and allow parsing.
        let out = "{\"s\": \"line1\nline2\"}";
        let v = extract_json_from_output(out).unwrap();
        assert_eq!(v["s"], "line1\nline2");
    }

    #[test]
    fn extract_json_errors_on_non_json() {
        let err = extract_json_from_output("no json here").unwrap_err();
        assert!(format!("{err}").contains("Failed to extract JSON"));
    }

    #[test]
    fn extract_json_skips_earlier_non_json_brace() {
        // The LLM preceded the real JSON with a markdown-style mention like
        // `use {thing}` — a bare `{` that doesn't open valid JSON. The old code
        // gave up after failing at the first `{`; the fix scans subsequent
        // positions until one parses successfully.
        let out = "Per RFC {thing}, the answer is:\n{\"k\": 1}";
        let v = extract_json_from_output(out).unwrap();
        assert_eq!(v["k"], 1);
    }

    #[test]
    fn cache_key_round_trip_preserves_format() {
        // get_cache_key and get_cache_key_with_flag must produce matching keys
        // so that invalidation can reconstruct the stored key.
        let mut args = default_args_for_test();
        args.arg_input = Some("foo.csv".to_string());
        args.flag_prompt = Some("ask".to_string());
        args.flag_max_tokens = 1000;
        args.flag_language = Some("en".to_string());

        let key_via_get = get_cache_key(&args, PromptType::Prompt, "gpt-x");
        let key_via_flag = get_cache_key_with_flag(&args, PromptType::Prompt, "gpt-x", "valid");
        assert_eq!(key_via_get, key_via_flag);
    }

    #[test]
    fn cache_key_reflects_template_affecting_flags() {
        // Every flag that feeds into the rendered prompt must change the cache key,
        // otherwise tweaking the flag silently returns stale cached output.
        let args = default_args_for_test();
        let baseline = get_cache_key_with_flag(&args, PromptType::Tags, "gpt-x", "valid");

        let cases: Vec<(&str, Box<dyn Fn(&mut Args)>)> = vec![
            (
                "flag_tag_vocab",
                Box::new(|a| a.flag_tag_vocab = Some("vocab.csv".to_string())),
            ),
            ("flag_num_tags", Box::new(|a| a.flag_num_tags = 7)),
            (
                "flag_enum_threshold",
                Box::new(|a| a.flag_enum_threshold = 42),
            ),
            (
                "flag_infer_content_type",
                Box::new(|a| a.flag_infer_content_type = true),
            ),
            ("flag_sample_size", Box::new(|a| a.flag_sample_size = 99)),
            (
                "flag_fewshot_examples",
                Box::new(|a| a.flag_fewshot_examples = true),
            ),
            (
                // The cache keys on the EFFECTIVE audience, which is only non-None
                // under jsonschema output — so the case must set both (roborev 4454).
                "flag_tour_audience (jsonschema)",
                Box::new(|a| {
                    a.flag_format = Some("jsonschema".to_string());
                    a.flag_tour_audience = Some("Explain like I'm 10".to_string());
                }),
            ),
            // flag_context_file is covered by the dedicated cache_key_reflects_context_file_*
            // tests below — its key contribution is gated on the file existing & being
            // non-empty, which a bare-string closure here can't set up.
        ];

        for (label, mutate) in cases {
            let mut mutated = default_args_for_test();
            mutate(&mut mutated);
            let key = get_cache_key_with_flag(&mutated, PromptType::Tags, "gpt-x", "valid");
            assert_ne!(key, baseline, "{label} did not change the cache key");
        }

        // Restoring defaults must reproduce the baseline key exactly.
        let restored = default_args_for_test();
        let restored_key = get_cache_key_with_flag(&restored, PromptType::Tags, "gpt-x", "valid");
        assert_eq!(restored_key, baseline);

        // An audience the prompt IGNORES (non-jsonschema format) must share the
        // no-audience key: the rendered prompt is byte-identical, so splitting the
        // cache would only bust entries for nothing (roborev 4454).
        let mut ignored = default_args_for_test();
        ignored.flag_tour_audience = Some("Explain like I'm 10".to_string());
        let ignored_key = get_cache_key_with_flag(&ignored, PromptType::Tags, "gpt-x", "valid");
        assert_eq!(
            ignored_key, baseline,
            "a format-gated (ignored) tour audience must not change the cache key"
        );
    }

    #[test]
    fn tour_language_bcp47_maps_names_codes_and_tags() {
        // English names (what viz forwards), whatlang ISO 639-3 detection codes,
        // and BCP-47 tags themselves must all resolve; case-insensitively.
        assert_eq!(tour_language_bcp47(Some("Spanish")), Some("es"));
        assert_eq!(tour_language_bcp47(Some("spa")), Some("es"));
        assert_eq!(
            tour_language_bcp47(Some("Brazilian Portuguese")),
            Some("pt-BR")
        );
        assert_eq!(tour_language_bcp47(Some("Portuguese")), Some("pt-BR"));
        assert_eq!(tour_language_bcp47(Some("pt-br")), Some("pt-BR"));
        assert_eq!(
            tour_language_bcp47(Some("Simplified Chinese")),
            Some("zh-CN")
        );
        assert_eq!(tour_language_bcp47(Some("English")), Some("en"));
        // underscore-form tags fold to hyphens; a regional tag with no curated
        // entry falls back to its base subtag (roborev 4449)
        assert_eq!(tour_language_bcp47(Some("pt_BR")), Some("pt-BR"));
        assert_eq!(tour_language_bcp47(Some("es-MX")), Some("es"));
        assert_eq!(tour_language_bcp47(Some("fr_CA")), Some("fr"));
        assert_eq!(tour_language_bcp47(Some("xx-YY")), None);
        // ...but the regional fallback matches curated BCP-47 tags ONLY, never
        // aliases — otherwise pt-PT would claim pt-BR and zh-Hant would claim
        // zh-CN, mislabeling dialect/script (roborev 4454)
        assert_eq!(tour_language_bcp47(Some("pt-PT")), None);
        assert_eq!(tour_language_bcp47(Some("zh-Hant")), None);
        // Novelty dialects and unknowns -> None: the tour block then omits
        // `language`, which viz treats as "en" (the right default for
        // English-register dialects like these).
        assert_eq!(tour_language_bcp47(Some("Pirate")), None);
        assert_eq!(tour_language_bcp47(Some("Valley Girl")), None);
        assert_eq!(tour_language_bcp47(None), None);
    }

    /// Guards the inline table in `tour_language_bcp47` against drift from
    /// `viz_i18n::LOCALES` (which describegpt cannot reference at runtime —
    /// it is compiled into builds without viz, e.g. qsvdp).
    #[cfg(all(feature = "viz", feature = "feature_capable"))]
    #[test]
    fn tour_language_bcp47_matches_viz_i18n_locales() {
        for row in crate::cmd::viz_i18n::LOCALES {
            assert_eq!(
                tour_language_bcp47(Some(row.english_name)),
                Some(row.bcp47),
                "english_name {:?} must map to {:?}",
                row.english_name,
                row.bcp47
            );
            for alias in row.aliases {
                assert_eq!(
                    tour_language_bcp47(Some(alias)),
                    Some(row.bcp47),
                    "alias {alias:?} must map to {:?}",
                    row.bcp47
                );
            }
            assert_eq!(tour_language_bcp47(Some(row.bcp47)), Some(row.bcp47));
        }
    }

    #[test]
    fn build_tour_value_builds_the_viz_contract_envelope() {
        let prose = dictionary::TourProse {
            overrides: vec![("intro".to_string(), "Hi!".to_string())],
            panels:    vec![("status".to_string(), "Look here.".to_string())],
        };
        let v = build_tour_value(
            "Explain like I'm 10",
            Some("en"),
            "qsv describegpt vX",
            &prose,
        );
        // version must be the INTEGER 1 — viz's parse_tour_spec discards the
        // whole block on any other type or value.
        assert_eq!(v["version"].as_i64(), Some(1));
        assert!(v["version"].is_i64());
        assert_eq!(v["audience"], "Explain like I'm 10");
        assert_eq!(v["language"], "en");
        assert_eq!(v["generated_by"], "qsv describegpt vX");
        assert_eq!(v["overrides"]["intro"], "Hi!");
        assert_eq!(v["panels"]["status"], "Look here.");

        // no mappable language -> the key is OMITTED entirely (never null)
        let v = build_tour_value("kids", None, "qsv", &prose);
        assert!(v.get("language").is_none());

        // empty maps are omitted, not emitted as {}
        let empty = dictionary::TourProse {
            overrides: vec![],
            panels:    vec![("status".to_string(), "x".to_string())],
        };
        let v = build_tour_value("kids", None, "qsv", &empty);
        assert!(v.get("overrides").is_none());
        assert!(v.get("panels").is_some());
    }

    #[test]
    fn cache_key_reflects_tag_vocab_file_contents() {
        // Editing a local tag-vocab CSV in place must change the cache key so the
        // cache doesn't return output generated against different vocabulary.
        // Uses tempfile for RAII cleanup — tmpfile drops even if the assert panics.
        use std::io::Write;
        let mut tmp = tempfile::Builder::new()
            .prefix("qsv_describegpt_vocab_")
            .suffix(".csv")
            .tempfile()
            .expect("create vocab tmpfile");
        writeln!(tmp, "tag,description\nfoo,first version").expect("write v1");
        tmp.flush().expect("flush v1");

        let mut args = default_args_for_test();
        args.flag_tag_vocab = Some(tmp.path().to_string_lossy().into_owned());
        let key_v1 = get_cache_key_with_flag(&args, PromptType::Tags, "gpt-x", "valid");

        // Rewrite in place with different bytes. Content hashing (not mtime) detects
        // this, so no mtime-tick sleep needed.
        let mut f = fs::File::create(tmp.path()).expect("rewrite vocab tmpfile");
        writeln!(f, "tag,description\nbar,different contents entirely").expect("write v2");
        f.flush().expect("flush v2");
        drop(f);

        let key_v2 = get_cache_key_with_flag(&args, PromptType::Tags, "gpt-x", "valid");
        assert_ne!(
            key_v1, key_v2,
            "in-place vocab edit must change the cache key"
        );
    }

    #[test]
    fn cache_key_reflects_prompt_file_contents() {
        // Editing a custom --prompt-file in place must change the cache key. Before #4538
        // only the PATH was in the key, so revising your own prompt template silently
        // replayed the completion generated by the previous revision.
        use std::io::Write;
        let mut tmp = tempfile::Builder::new()
            .prefix("qsv_describegpt_prompts_")
            .suffix(".toml")
            .tempfile()
            .expect("create prompt tmpfile");
        write!(tmp, "{}", get_default_prompt_file_content()).expect("write v1");
        tmp.flush().expect("flush v1");

        let mut args = default_args_for_test();
        args.flag_prompt_file = Some(tmp.path().to_string_lossy().into_owned());
        let key_v1 = get_cache_key_with_flag(&args, PromptType::Dictionary, "gpt-x", "valid");

        // Rewrite in place. Content hashing (not mtime) detects this, so no mtime tick needed.
        let mut f = fs::File::create(tmp.path()).expect("rewrite prompt tmpfile");
        write!(
            f,
            "{}\n# a materially different instruction to the model\n",
            get_default_prompt_file_content()
        )
        .expect("write v2");
        f.flush().expect("flush v2");
        drop(f);

        let key_v2 = get_cache_key_with_flag(&args, PromptType::Dictionary, "gpt-x", "valid");
        assert_ne!(
            key_v1, key_v2,
            "an in-place --prompt-file edit must change the cache key"
        );
    }

    #[test]
    fn cache_key_fingerprints_the_compiled_in_default_prompts() {
        // With no --prompt-file the templates come from the compiled-in TOML, which must
        // still be fingerprinted (#4538) — otherwise a shipped-prompt revision replays
        // completions rendered from the old template. Both branches of the resolution are
        // exercised: the default's fingerprint must be non-empty and must differ from a
        // custom file whose contents differ from the default.
        use std::io::Write;
        let args_default = default_args_for_test();
        assert!(
            args_default.flag_prompt_file.is_none(),
            "fixture must exercise the compiled-in default branch"
        );
        // The contract, stated independently of how the key computes it: with no
        // --prompt-file the key carries a fingerprint of the shipped prompt TOML, folded
        // together with the serde-default refine prompt.
        let default_fp = prompt_template_fingerprint(
            &blake3::hash(get_default_prompt_file_content().as_bytes()).to_hex()[..16],
            DEFAULT_DICTIONARY_REFINE_PROMPT,
        );
        let key_default =
            get_cache_key_with_flag(&args_default, PromptType::Dictionary, "gpt-x", "valid");
        assert!(
            key_default.contains(&default_fp) && !default_fp.is_empty(),
            "the default-prompt key must carry a non-empty template fingerprint:\n{key_default}"
        );

        let mut tmp = tempfile::Builder::new()
            .prefix("qsv_describegpt_custom_prompts_")
            .suffix(".toml")
            .tempfile()
            .expect("create prompt tmpfile");
        write!(tmp, "# not the shipped defaults at all\n").expect("write custom");
        tmp.flush().expect("flush custom");
        let mut args_custom = default_args_for_test();
        args_custom.flag_prompt_file = Some(tmp.path().to_string_lossy().into_owned());
        let key_custom =
            get_cache_key_with_flag(&args_custom, PromptType::Dictionary, "gpt-x", "valid");
        assert!(
            !key_custom.contains(&default_fp),
            "a custom prompt file must not be keyed under the default's template \
             fingerprint:\n{key_custom}"
        );
    }

    #[test]
    fn cache_key_reflects_the_serde_default_refine_prompt() {
        // `PromptFile::dictionary_refine_prompt` is `#[serde(default)]`: a custom --prompt-file
        // written before --two-pass existed omits the field and renders its refine prompt from
        // DEFAULT_DICTIONARY_REFINE_PROMPT, a Rust const no fingerprint of the user's own file
        // can see. Editing that const must still move the key (#4538).
        let source_fp = "deadbeefdeadbeef";
        assert_ne!(
            prompt_template_fingerprint(source_fp, DEFAULT_DICTIONARY_REFINE_PROMPT),
            prompt_template_fingerprint(source_fp, "a materially different refine prompt"),
            "a changed serde-default refine prompt must change the template fingerprint"
        );
        assert_ne!(
            prompt_template_fingerprint("aaaaaaaaaaaaaaaa", DEFAULT_DICTIONARY_REFINE_PROMPT),
            prompt_template_fingerprint("bbbbbbbbbbbbbbbb", DEFAULT_DICTIONARY_REFINE_PROMPT),
            "a changed template source must change the template fingerprint"
        );
        assert_ne!(
            prompt_template_fingerprint("a\x1fb", ""),
            prompt_template_fingerprint("a", "b"),
            "sources must not collide by re-splitting across the separator"
        );
    }

    #[test]
    fn cache_key_reflects_stats_and_freq_options() {
        // --stats-options / --freq-options shape the `{{ stats }}` and `{{ frequency }}` text
        // injected into every prompt, so a re-run with different options must not be answered
        // from the completion generated against the old ones (#4538).
        let base = default_args_for_test();
        let base_key = get_cache_key_with_flag(&base, PromptType::Dictionary, "gpt-x", "valid");

        let mut stats_changed = default_args_for_test();
        stats_changed.flag_stats_options = "--everything --infer-dates".to_string();
        assert_ne!(
            base_key,
            get_cache_key_with_flag(&stats_changed, PromptType::Dictionary, "gpt-x", "valid"),
            "a changed --stats-options must change the cache key"
        );

        let mut freq_changed = default_args_for_test();
        freq_changed.flag_freq_options = "--limit 5".to_string();
        assert_ne!(
            base_key,
            get_cache_key_with_flag(&freq_changed, PromptType::Dictionary, "gpt-x", "valid"),
            "a changed --freq-options must change the cache key"
        );
    }

    #[test]
    fn analysis_cache_key_reflects_file_option_contents() {
        // `perform_analysis` reads the `file:<path>` form's CONTENTS into the cached
        // AnalysisResults, so an in-place edit must miss the analysis cache too. Otherwise the
        // completion-cache miss that the content fingerprint now correctly produces re-asks
        // the LLM with the STALE analysis and stores the answer under a key that asserts the
        // new contents (roborev 4556).
        use std::io::Write;
        let mut tmp = tempfile::Builder::new()
            .prefix("qsv_describegpt_analysis_")
            .suffix(".jsonl")
            .tempfile()
            .expect("create tmpfile");
        writeln!(tmp, r#"{{"field":"id","type":"Integer"}}"#).expect("write v1");
        tmp.flush().expect("flush v1");
        let path = tmp.path().to_string_lossy().into_owned();

        for which in ["stats", "freq"] {
            let mut args = default_args_for_test();
            if which == "stats" {
                args.flag_stats_options = format!("file:{path}");
            } else {
                args.flag_freq_options = format!("file:{path}");
            }
            let key_v1 = get_analysis_cache_key(&args, "filehash");

            let mut f = fs::File::create(&path).expect("rewrite tmpfile");
            writeln!(
                f,
                r#"{{"field":"email","type":"String","which":"{which}"}}"#
            )
            .expect("write v2");
            f.flush().expect("flush v2");
            drop(f);

            assert_ne!(
                key_v1,
                get_analysis_cache_key(&args, "filehash"),
                "an in-place edit of a file: {which} source must change the analysis cache key"
            );
        }

        // The ordinary (non-file:) flag form must not gain a fingerprint suffix, so existing
        // analysis cache entries are not disturbed by this change.
        let mut plain = default_args_for_test();
        plain.flag_stats_options = "--everything".to_string();
        assert!(
            file_option_fingerprint(&plain.flag_stats_options).is_empty(),
            "a non-file: options string must not be fingerprinted"
        );
    }

    #[test]
    fn cache_key_reflects_stats_options_file_contents() {
        // The `file:<path>` form injects that file's CONTENTS as `{{ stats }}`, so an in-place
        // edit must move the key even though the flag string is unchanged — the same defect
        // the --prompt-file path had.
        use std::io::Write;
        let mut tmp = tempfile::Builder::new()
            .prefix("qsv_describegpt_stats_")
            .suffix(".jsonl")
            .tempfile()
            .expect("create stats tmpfile");
        writeln!(tmp, r#"{{"field":"id","type":"Integer"}}"#).expect("write v1");
        tmp.flush().expect("flush v1");

        let mut args = default_args_for_test();
        args.flag_stats_options = format!("file:{}", tmp.path().to_string_lossy());
        let key_v1 = get_cache_key_with_flag(&args, PromptType::Dictionary, "gpt-x", "valid");

        let mut f = fs::File::create(tmp.path()).expect("rewrite stats tmpfile");
        writeln!(f, r#"{{"field":"email","type":"String","cardinality":42}}"#).expect("write v2");
        f.flush().expect("flush v2");
        drop(f);

        assert_ne!(
            key_v1,
            get_cache_key_with_flag(&args, PromptType::Dictionary, "gpt-x", "valid"),
            "an in-place edit of a file: stats source must change the cache key"
        );
    }

    #[test]
    fn cache_key_reflects_the_injected_vocabularies() {
        // The five vocabularies are injected into the prompts from Rust constants, not from
        // the template file, so the template fingerprint does not cover them. Adding a token
        // to CONCEPT_VOCAB changes what the LLM may choose from and must invalidate (#4538);
        // otherwise the cached completion is replayed and the new token can never appear.
        // `UCUM_UNIT_VOCAB` joined them in #4525 for the same reason.
        // Exercises the production `vocab_fingerprint` rather than restating its formula.
        let base = vocab_fingerprint("ct", "concept", "role", "agg", "unit");
        for (label, changed) in [
            (
                "content_type",
                vocab_fingerprint("ct2", "concept", "role", "agg", "unit"),
            ),
            (
                "concept",
                vocab_fingerprint("ct", "concept2", "role", "agg", "unit"),
            ),
            (
                "role",
                vocab_fingerprint("ct", "concept", "role2", "agg", "unit"),
            ),
            (
                "agg",
                vocab_fingerprint("ct", "concept", "role", "agg2", "unit"),
            ),
            (
                "unit",
                vocab_fingerprint("ct", "concept", "role", "agg", "unit2"),
            ),
        ] {
            assert_ne!(
                base, changed,
                "a changed {label} vocabulary must change the fingerprint"
            );
        }
        // The joins must not let one vocabulary's tokens migrate into another's slot.
        assert_ne!(
            vocab_fingerprint("a,b", "", "role", "agg", "unit"),
            vocab_fingerprint("a", "b", "role", "agg", "unit"),
            "vocabularies must not collide by re-splitting across the separator"
        );
        assert_ne!(
            vocab_fingerprint("ct", "concept", "role", "agg,unit", ""),
            vocab_fingerprint("ct", "concept", "role", "agg", "unit"),
            "the unit vocabulary must not collide with the agg vocabulary either"
        );

        // And the key must actually carry it — this is the wiring that makes the above matter.
        let args = default_args_for_test();
        let live = vocab_fingerprint(
            &dictionary::content_type_vocab_list(),
            &dictionary::concept_vocab_list(),
            &dictionary::role_vocab_list(),
            &dictionary::agg_vocab_list(),
            &dictionary::unit_vocab_list(),
        );
        let key = get_cache_key_with_flag(&args, PromptType::Dictionary, "gpt-x", "valid");
        assert!(
            key.contains(&live),
            "the cache key must embed the live vocabulary fingerprint:\n{key}"
        );
    }

    #[test]
    fn cache_key_is_stable_across_identical_calls() {
        // The failure mode that would be invisible in a passing suite: a fingerprint that
        // recomputes to a different value each call would key every run to a fresh slot and
        // silently destroy caching for everyone, while every "a change moves the key"
        // assertion above still passed. Same inputs must give a byte-identical key, for the
        // compiled-in-default and custom --prompt-file resolutions alike.
        use std::io::Write;
        let args = default_args_for_test();
        assert_eq!(
            get_cache_key_with_flag(&args, PromptType::Dictionary, "gpt-x", "valid"),
            get_cache_key_with_flag(&args, PromptType::Dictionary, "gpt-x", "valid"),
            "identical inputs must produce an identical key (compiled-in defaults)"
        );

        let mut tmp = tempfile::Builder::new()
            .prefix("qsv_describegpt_stable_prompts_")
            .suffix(".toml")
            .tempfile()
            .expect("create prompt tmpfile");
        write!(tmp, "{}", get_default_prompt_file_content()).expect("write prompts");
        tmp.flush().expect("flush prompts");
        let mut args_custom = default_args_for_test();
        args_custom.flag_prompt_file = Some(tmp.path().to_string_lossy().into_owned());
        assert_eq!(
            get_cache_key_with_flag(&args_custom, PromptType::Dictionary, "gpt-x", "valid"),
            get_cache_key_with_flag(&args_custom, PromptType::Dictionary, "gpt-x", "valid"),
            "identical inputs must produce an identical key (custom --prompt-file)"
        );
    }

    #[test]
    fn cache_key_reflects_context_file_contents() {
        // Editing a local --context-file in place must change the cache key so the
        // cache doesn't return output generated against different context.
        use std::io::Write;
        let mut tmp = tempfile::Builder::new()
            .prefix("qsv_describegpt_context_")
            .suffix(".md")
            .tempfile()
            .expect("create context tmpfile");
        writeln!(tmp, "# Provenance\nFirst version of the context.").expect("write v1");
        tmp.flush().expect("flush v1");

        let mut args = default_args_for_test();
        args.flag_context_file = Some(tmp.path().to_string_lossy().into_owned());
        let key_v1 = get_cache_key_with_flag(&args, PromptType::Dictionary, "gpt-x", "valid");

        // Rewrite in place with different bytes; content hashing detects this.
        let mut f = fs::File::create(tmp.path()).expect("rewrite context tmpfile");
        writeln!(f, "# Provenance\nCompletely different context contents.").expect("write v2");
        f.flush().expect("flush v2");
        drop(f);

        let key_v2 = get_cache_key_with_flag(&args, PromptType::Dictionary, "gpt-x", "valid");
        assert_ne!(
            key_v1, key_v2,
            "in-place context-file edit must change the cache key"
        );
    }

    #[test]
    fn cache_key_empty_context_file_matches_unset() {
        // An empty --context-file renders no `{{ context }}` block, so its prompt is
        // identical to the unset case and its cache key must match too — otherwise an
        // empty context file would bust caches despite a byte-for-byte identical prompt.
        let tmp = tempfile::Builder::new()
            .prefix("qsv_describegpt_empty_context_")
            .suffix(".md")
            .tempfile()
            .expect("create empty context tmpfile");
        // tmp is created empty (zero bytes) and left empty.

        let unset = default_args_for_test();
        let key_unset = get_cache_key_with_flag(&unset, PromptType::Dictionary, "gpt-x", "valid");

        let mut empty = default_args_for_test();
        empty.flag_context_file = Some(tmp.path().to_string_lossy().into_owned());
        let key_empty = get_cache_key_with_flag(&empty, PromptType::Dictionary, "gpt-x", "valid");

        assert_eq!(
            key_unset, key_empty,
            "empty context-file must produce the same cache key as no context-file"
        );
    }

    #[test]
    fn cache_key_missing_context_file_differs_from_unset() {
        // A missing/typo'd --context-file must NOT collapse onto the unset key. The inference
        // path errors in get_prompt before any lookup, but cache-removal paths (--forget,
        // invalidate_cache_entry) compute the key WITHOUT reading the file; collapsing onto the
        // unset key there would forget/inspect the wrong (no-context) cache entry.
        let unset = default_args_for_test();
        let key_unset = get_cache_key_with_flag(&unset, PromptType::Dictionary, "gpt-x", "valid");

        let mut missing = default_args_for_test();
        missing.flag_context_file = Some("this_context_file_does_not_exist.md".to_string());
        let key_missing =
            get_cache_key_with_flag(&missing, PromptType::Dictionary, "gpt-x", "valid");

        assert_ne!(
            key_unset, key_missing,
            "a missing context-file must not share the unset cache key"
        );
    }

    #[test]
    fn cache_key_unreadable_context_file_differs_from_unset() {
        // A path that exists but is NOT a readable file (here a directory) must not collapse
        // onto the unset key just because its metadata length may report as 0. The collapse
        // condition reads the file (fs::read_to_string), which fails for a directory, so the
        // path keeps a distinct, path-specific suffix — protecting the cache-removal paths.
        let dir = tempfile::Builder::new()
            .prefix("qsv_describegpt_ctx_dir_")
            .tempdir()
            .expect("create context tmpdir");

        let unset = default_args_for_test();
        let key_unset = get_cache_key_with_flag(&unset, PromptType::Dictionary, "gpt-x", "valid");

        let mut as_dir = default_args_for_test();
        as_dir.flag_context_file = Some(dir.path().to_string_lossy().into_owned());
        let key_dir = get_cache_key_with_flag(&as_dir, PromptType::Dictionary, "gpt-x", "valid");

        assert_ne!(
            key_unset, key_dir,
            "an unreadable (directory) context-file path must not share the unset cache key"
        );
    }

    #[test]
    fn path_fingerprint_is_empty_for_remote_or_missing() {
        assert_eq!(path_fingerprint(""), "");
        assert_eq!(path_fingerprint("http://example.com/vocab.csv"), "");
        assert_eq!(path_fingerprint("https://example.com/vocab.csv"), "");
        assert_eq!(path_fingerprint("HTTPS://Example.com/vocab.csv"), "");
        assert_eq!(path_fingerprint("ckan://some-resource"), "");
        assert_eq!(path_fingerprint("CKAN://Some-Resource"), "");
        assert_eq!(path_fingerprint("dathere://some-dataset"), "");
        assert_eq!(path_fingerprint("Dathere://Some-Dataset"), "");
        assert_eq!(
            path_fingerprint("/path/that/definitely/does/not/exist.csv"),
            ""
        );
    }

    #[test]
    fn path_fingerprint_returns_hex_for_local_file() {
        // Positive-path assertion: a readable local file yields a 16-char hex fingerprint.
        // Guards against a regression that makes path_fingerprint always return empty,
        // which would silently neutralize the tag-vocab and DuckDB binary cache-key fields.
        use std::io::Write;
        let mut tmp = tempfile::NamedTempFile::new().expect("create tmpfile");
        writeln!(tmp, "payload").expect("write payload");
        tmp.flush().expect("flush");
        let fp = path_fingerprint(&tmp.path().to_string_lossy());
        assert_eq!(fp.len(), 16, "expected 16-char hex prefix, got {fp:?}");
        assert!(
            fp.chars().all(|c| c.is_ascii_hexdigit()),
            "expected hex chars, got {fp:?}"
        );
    }

    #[test]
    fn cache_key_reflects_dictionary_fingerprint() {
        // The generated Data Dictionary JSON is injected into description/tags prompts.
        // If the key doesn't track it, dictionary-aware and naked outputs would share
        // a cache slot. `OnceLock::set` can only succeed once per process, so we check
        // whichever state is live for this test-binary run and assert the key reflects it.
        let args = default_args_for_test();
        let key = get_cache_key_with_flag(&args, PromptType::Tags, "gpt-x", "valid");
        match DATA_DICTIONARY_JSON.get() {
            Some(dict) => {
                let expected_prefix = &blake3::hash(dict.as_bytes()).to_hex()[..16];
                assert!(
                    key.contains(expected_prefix),
                    "key {key:?} should contain fingerprint {expected_prefix:?}"
                );
            },
            None => {
                // With --context-file unset (the default test args) the context suffix is
                // empty, so the key still ends with the dictionary fingerprint serialized
                // as None — unchanged from before --context-file was added.
                assert!(
                    key.ends_with(";None"),
                    "unset dictionary should serialize as None: {key}"
                );
            },
        }
    }

    #[test]
    fn dictionary_refine_cache_key_differs_from_dictionary_cache_key() {
        // The refine pass must NEVER share a cache slot with the first pass. The
        // distinct PromptType variant is what guarantees this — the `{kind}` field
        // appears in the cache key format string.
        let args = default_args_for_test();
        let first_pass_key =
            get_cache_key_with_flag(&args, PromptType::Dictionary, "gpt-x", "valid");
        let refine_key =
            get_cache_key_with_flag(&args, PromptType::DictionaryRefine, "gpt-x", "valid");
        assert_ne!(
            first_pass_key, refine_key,
            "Dictionary and DictionaryRefine must produce distinct cache keys, otherwise two-pass \
             would silently return the first-pass cached completion as the refine output (or vice \
             versa)"
        );
    }

    #[test]
    fn two_pass_flag_does_not_change_first_pass_cache_key() {
        // The first-pass cache key is intentionally identical whether or not --two-pass
        // is set: the first pass renders the same `dictionary_prompt` template regardless,
        // and we want first-pass cache hits to be reusable across --two-pass toggles.
        // Refining is gated by a separate cache entry under PromptType::DictionaryRefine.
        let mut args_off = default_args_for_test();
        args_off.flag_two_pass = false;
        let mut args_on = default_args_for_test();
        args_on.flag_two_pass = true;

        let key_off = get_cache_key_with_flag(&args_off, PromptType::Dictionary, "gpt-x", "valid");
        let key_on = get_cache_key_with_flag(&args_on, PromptType::Dictionary, "gpt-x", "valid");
        assert_eq!(
            key_off, key_on,
            "flipping --two-pass must NOT change the first-pass cache key — first-pass prompt \
             content is identical and cache reuse across toggles is intentional"
        );
    }

    /// Test-only mutex serializing tests that mutate `FIRST_PASS_DICT_JSON`. Cargo runs
    /// unit tests in the same binary in parallel by default, so tests that
    /// read-then-mutate-then-read would otherwise race and observe each other's writes.
    /// Lock this BEFORE reading or writing `FIRST_PASS_DICT_JSON` and HOLD it for the
    /// full sequence of operations.
    static FIRST_PASS_DICT_JSON_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn dictionary_refine_cache_key_reflects_first_pass_dict_json() {
        // When kind == DictionaryRefine, the dictionary_fingerprint is sourced from
        // FIRST_PASS_DICT_JSON (not DATA_DICTIONARY_JSON, which isn't populated yet at
        // refine-cache-key computation time). This ties the refine cache entry to the
        // exact first-pass content; a different first-pass output must miss the cache.
        let _guard = FIRST_PASS_DICT_JSON_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let args = default_args_for_test();
        // Save the current FIRST_PASS_DICT_JSON to restore after — other tests in this
        // binary may have set it. RwLock allows overwrite, so this is safe.
        let saved = FIRST_PASS_DICT_JSON.read().ok().and_then(|g| g.clone());

        // Refine key with FIRST_PASS_DICT_JSON = None.
        {
            let mut guard = FIRST_PASS_DICT_JSON.write().unwrap();
            *guard = None;
        }
        let key_empty =
            get_cache_key_with_flag(&args, PromptType::DictionaryRefine, "gpt-x", "valid");

        // Refine key with FIRST_PASS_DICT_JSON = Some(content_A).
        {
            let mut guard = FIRST_PASS_DICT_JSON.write().unwrap();
            *guard = Some(r#"{"f": "first-pass A"}"#.to_string());
        }
        let key_a = get_cache_key_with_flag(&args, PromptType::DictionaryRefine, "gpt-x", "valid");

        // Refine key with FIRST_PASS_DICT_JSON = Some(content_B) (different content).
        {
            let mut guard = FIRST_PASS_DICT_JSON.write().unwrap();
            *guard = Some(r#"{"f": "first-pass B"}"#.to_string());
        }
        let key_b = get_cache_key_with_flag(&args, PromptType::DictionaryRefine, "gpt-x", "valid");

        // Restore prior state so we don't leak state into sibling tests.
        {
            let mut guard = FIRST_PASS_DICT_JSON.write().unwrap();
            *guard = saved;
        }

        assert_ne!(
            key_empty, key_a,
            "refine key must differ when FIRST_PASS_DICT_JSON goes from None to Some"
        );
        assert_ne!(
            key_a, key_b,
            "refine key must differ when first-pass content differs"
        );
    }

    #[test]
    fn dictionary_refine_prompt_renders_first_pass_dictionary_var() {
        // The refine prompt template MUST reference `{{ first_pass_dictionary }}` and the
        // renderer MUST surface FIRST_PASS_DICT_JSON's value. If either link breaks, the
        // LLM never sees the first-pass dictionary during the refine pass — silent
        // regression to a useless second LLM call. Save/restore FIRST_PASS_DICT_JSON so
        // this test doesn't poison sibling tests in the same binary run.
        let _guard = FIRST_PASS_DICT_JSON_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let saved = FIRST_PASS_DICT_JSON.read().ok().and_then(|g| g.clone());

        let sentinel = "SENTINEL_FIRST_PASS_PAYLOAD_42";
        {
            let mut guard = FIRST_PASS_DICT_JSON.write().unwrap();
            *guard = Some(format!(r#"{{"some_field": "{sentinel}"}}"#));
        }

        let analysis = AnalysisResults {
            stats: "field,type\nname,String\n".to_string(),
            frequency: "field,value,count,percentage,rank\n".to_string(),
            headers: "name".to_string(),
            ..AnalysisResults::default()
        };
        let mut args = default_args_for_test();
        args.flag_two_pass = true;
        // get_prompt -> get_prompt_file unwraps flag_base_url whenever it differs from
        // DEFAULT_BASE_URL, so populate it with the default to avoid the unwrap-on-None
        // panic in tests that bypass `util::get_args`'s docopt-default population.
        args.flag_base_url = Some(DEFAULT_BASE_URL.to_string());
        args.flag_model = Some(DEFAULT_MODEL.to_string());

        let result = get_prompt(PromptType::DictionaryRefine, Some(&analysis), &args);

        // Restore before any assertion so a failure doesn't leak state.
        {
            let mut guard = FIRST_PASS_DICT_JSON.write().unwrap();
            *guard = saved;
        }

        let (rendered, _system, _inlines_dict) = result.expect("refine prompt should render");
        assert!(
            rendered.contains(sentinel),
            "refine prompt must surface FIRST_PASS_DICT_JSON contents via {{{{ \
             first_pass_dictionary }}}}; got:\n{rendered}"
        );
    }

    #[test]
    fn get_prompt_signals_when_template_inlines_dictionary() {
        // The default Description and Tags templates now include `{{ dictionary }}`
        // (gated on `{% if dictionary %}`), so get_prompt's third return value MUST be
        // true for them. The Description / Tags / Prompt phase callers rely on this
        // flag to skip the redundant chat-message-side dictionary injection.
        //
        // Also asserts the negative path: the Dictionary first-pass template (which
        // never inlines the dictionary — that would be self-referential) returns false.
        let mut args = default_args_for_test();
        args.flag_base_url = Some(DEFAULT_BASE_URL.to_string());
        args.flag_model = Some(DEFAULT_MODEL.to_string());

        let analysis = AnalysisResults {
            stats: "field,type\nname,String\n".to_string(),
            frequency: "field,value,count,percentage,rank\n".to_string(),
            headers: "name".to_string(),
            ..AnalysisResults::default()
        };

        let (_p, _s, dict_in_desc) = get_prompt(PromptType::Description, Some(&analysis), &args)
            .expect("Description prompt");
        assert!(
            dict_in_desc,
            "default description_prompt now references `{{{{ dictionary }}}}` — the signal MUST \
             be true"
        );

        let (_p, _s, dict_in_tags) =
            get_prompt(PromptType::Tags, Some(&analysis), &args).expect("Tags prompt");
        assert!(
            dict_in_tags,
            "default tags_prompt now references `{{{{ dictionary }}}}` — the signal MUST be true"
        );

        let (_p, _s, dict_in_dict) =
            get_prompt(PromptType::Dictionary, Some(&analysis), &args).expect("Dictionary prompt");
        assert!(
            !dict_in_dict,
            "dictionary_prompt does NOT reference `{{{{ dictionary }}}}` (it would be \
             self-referential) — the signal MUST be false"
        );
    }

    #[test]
    fn prompt_file_without_dictionary_refine_prompt_field_still_parses() {
        // Backward compat: any user --prompt-file TOML authored before --two-pass was
        // introduced will not have a `dictionary_refine_prompt` field. The
        // #[serde(default = "default_dictionary_refine_prompt")] attribute must make
        // serde fall back to the built-in template instead of failing the parse.
        // Build a minimal TOML missing only that field.
        let toml_without_refine = r#"
name = "test"
description = "test"
author = "test"
version = "1.0"
tokens = 1000
system_prompt = "system"
dictionary_prompt = "dictionary"
description_prompt = "description"
tags_prompt = "tags"
prompt = "prompt"
format = "markdown"
language = ""
base_url = "http://localhost"
model = "test-model"
timeout = 30
custom_prompt_guidance = ""
duckdb_sql_guidance = ""
polars_sql_guidance = ""
dd_fewshot_examples = ""
p_fewshot_examples = ""
"#;
        let parsed: Result<PromptFile, _> = toml::from_str(toml_without_refine);
        let pf = parsed.expect(
            "PromptFile must parse even without a `dictionary_refine_prompt` field — pre-existing \
             user prompt files would break without the serde(default)",
        );
        assert!(
            !pf.dictionary_refine_prompt.is_empty(),
            "fallback `dictionary_refine_prompt` must be non-empty so --two-pass works \
             out-of-the-box for users on older prompt files"
        );
        assert!(
            pf.dictionary_refine_prompt
                .contains("first_pass_dictionary"),
            "fallback refine prompt must reference `{{{{ first_pass_dictionary }}}}` — otherwise \
             the refine LLM call never sees the first-pass dictionary"
        );
    }

    #[test]
    fn first_pass_dictionary_json_is_stable_across_invocations() {
        // Regression guard against the cache-busting bug: if
        // `build_first_pass_dictionary_json_string` ever re-introduces attribution
        // expansion (live timestamp / command line) into the first-pass JSON, the
        // DictionaryRefine cache key would change on every invocation and the refine
        // cache would never hit. The string MUST be byte-identical across calls with
        // the same inputs. Sleep a hair between calls so that any latent
        // chrono::Utc::now() in the call chain would observably differ.
        use std::{thread::sleep, time::Duration};
        let args = default_args_for_test();
        let entries = vec![dictionary::DictionaryEntry {
            name:          "f".to_string(),
            r#type:        "String".to_string(),
            label:         "F".to_string(),
            description:   "d".to_string(),
            content_type:  String::new(),
            min:           String::new(),
            max:           String::new(),
            cardinality:   10,
            enumeration:   String::new(),
            null_count:    0,
            addl_cols:     indexmap::IndexMap::new(),
            examples:      String::new(),
            examples_full: String::new(),
            freq_details:  Vec::new(),
            is_unique_id:  false,
            concept:       String::new(),
            role:          String::new(),

            null_values:           Vec::new(),
            null_candidates:       Vec::new(),
            gauge_range:           None,
            currency:              None,
            unit:                  None,
            aggregation:           None,
            denominator:           None,
            geo_level:             None,
            denominator_geo_level: None,
        }];
        let first = build_first_pass_dictionary_json_string(&args, &entries);
        sleep(Duration::from_millis(10));
        let second = build_first_pass_dictionary_json_string(&args, &entries);
        assert_eq!(
            first, second,
            "first-pass JSON must be byte-identical across runs — any drift busts the \
             DictionaryRefine cache fingerprint and forces a fresh second LLM call every \
             invocation"
        );
        assert!(
            !first.contains("\"attribution\""),
            "first-pass JSON must NOT contain an `attribution` field — that field is for the \
             user-facing emit path and includes a live timestamp / command line that would \
             destabilize the cache fingerprint"
        );
        assert!(
            !first.contains("{GENERATED_BY_SIGNATURE}"),
            "first-pass JSON must NOT leave the unexpanded attribution placeholder either — strip \
             the field outright"
        );
    }

    #[test]
    fn default_dictionary_refine_prompt_matches_resource() {
        // The const DEFAULT_DICTIONARY_REFINE_PROMPT (used as the #[serde(default)] fallback)
        // MUST be byte-identical to the dictionary_refine_prompt block in
        // resources/describegpt_defaults.toml. The TOML is the active default for users
        // who let the defaults load via include_str!; the const is the fallback for users
        // on older --prompt-file TOMLs. Both audiences must see the same template.
        let toml: PromptFile =
            toml::from_str(get_default_prompt_file_content()).expect("default TOML must parse");
        assert_eq!(
            toml.dictionary_refine_prompt,
            default_dictionary_refine_prompt(),
            "DEFAULT_DICTIONARY_REFINE_PROMPT const drifted from the \
             resources/describegpt_defaults.toml `dictionary_refine_prompt` block — keep them in \
             sync (or two cohorts of users will see different refine prompts)"
        );
    }

    /// Minimal Args for unit tests: zero-values everywhere.
    fn default_args_for_test() -> Args {
        Args {
            arg_input:               None,
            flag_dictionary:         false,
            flag_description:        false,
            flag_tags:               false,
            flag_all:                false,
            flag_num_tags:           0,
            flag_tag_vocab:          None,
            flag_cache_dir:          String::new(),
            flag_ckan_api:           String::new(),
            flag_ckan_token:         None,
            flag_stats_options:      String::new(),
            flag_freq_options:       String::new(),
            flag_enum_threshold:     0,
            flag_num_examples:       0,
            flag_truncate_str:       0,
            flag_prompt:             None,
            flag_sql_results:        None,
            flag_prompt_file:        None,
            flag_context_file:       None,
            flag_markdown_template:  None,
            flag_sample_size:        0,
            flag_fewshot_examples:   false,
            flag_base_url:           None,
            flag_model:              None,
            flag_language:           None,
            flag_tour_audience:      None,
            flag_addl_props:         None,
            flag_api_key:            None,
            flag_max_tokens:         0,
            flag_timeout:            None,
            flag_user_agent:         None,
            flag_export_prompt:      None,
            flag_no_cache:           true,
            flag_disk_cache_dir:     None,
            flag_redis_cache:        false,
            flag_fresh:              false,
            flag_forget:             false,
            flag_flush_cache:        false,
            flag_prepare_context:    false,
            flag_process_response:   false,
            flag_format:             None,
            flag_allow_extra_cols:   false,
            flag_strict_dates:       false,
            flag_output:             None,
            flag_quiet:              false,
            flag_addl_cols:          false,
            flag_addl_cols_list:     None,
            flag_infer_content_type: false,
            flag_infer_null_values:  false,
            flag_two_pass:           false,
            flag_session:            None,
            flag_session_len:        0,
            flag_no_score_sql:       false,
            flag_score_threshold:    0,
            flag_score_max_retries:  0,
            flag_ds_source:          None,
            flag_ds_updated:         None,
            flag_ds_license:         None,
            flag_okf_type:           None,
        }
    }

    /// Verifies that the default `describegpt_md_defaults.toml` produces byte-identical
    /// output to the legacy hardcoded `format!("# {}\n{}\n## REASONING\n\n{}\n## TOKEN \
    /// USAGE\n\n{:?}\n---\n", ...)` wrapper for every `PromptType`. If this test breaks,
    /// the default template was edited in a way that changes legacy output — either
    /// fix the template or bump the major version and document the change.
    #[test]
    fn markdown_default_template_byte_identical_to_legacy() {
        let mut args = default_args_for_test();
        // get_prompt_file (called transitively via replace_attribution_placeholder)
        // expects these to be populated as docopt would at runtime.
        args.flag_base_url = Some(DEFAULT_BASE_URL.to_string());
        args.flag_model = Some(DEFAULT_MODEL.to_string());
        let response_body = "Hello, *world*.";
        let reasoning = "Some reasoning here.";
        let token_usage = TokenUsage {
            prompt:     12,
            completion: 34,
            total:      46,
            elapsed:    789,
        };
        let model = "openai/gpt-oss-20b";
        let base_url = "http://localhost:11434/v1";

        for kind in [
            PromptType::Dictionary,
            PromptType::Description,
            PromptType::Tags,
            PromptType::Prompt,
        ] {
            let legacy = format!(
                "# {}\n{}\n## REASONING\n\n{}\n## TOKEN USAGE\n\n{:?}\n---\n",
                kind, response_body, reasoning, token_usage
            );
            let shared = SharedRenderCtx::new(&args, model, base_url, kind);
            let rendered = render_markdown_template(
                kind,
                &args,
                response_body,
                reasoning,
                &token_usage,
                model,
                base_url,
                &shared,
            )
            .unwrap();
            assert_eq!(
                rendered, legacy,
                "default markdown template diverged from legacy output for kind={kind:?}"
            );
            // Reset cached template between iterations is unnecessary because the same
            // default templates are used for all kinds; OnceLock is set once and reused.
        }
    }

    #[test]
    fn dictionary_body_default_template_byte_identical_to_legacy() {
        use indexmap::IndexMap;

        let mut args = default_args_for_test();
        args.flag_base_url = Some(DEFAULT_BASE_URL.to_string());
        args.flag_model = Some(DEFAULT_MODEL.to_string());
        let model = "openai/gpt-oss-20b";
        let base_url = "http://localhost:11434/v1";

        // Fixture: two entries, with a "percentiles" addl_col and a regular "mean" addl_col.
        let mut addl1 = IndexMap::new();
        addl1.insert("mean".to_string(), "12.5".to_string());
        addl1.insert(
            "percentiles".to_string(),
            "p25: 10\np50: 12\np75: 15".to_string(),
        );
        let mut addl2 = IndexMap::new();
        addl2.insert("mean".to_string(), "0".to_string());
        addl2.insert("percentiles".to_string(), String::new());

        let entries = vec![
            dictionary::DictionaryEntry {
                name:          "id".to_string(),
                r#type:        "Integer".to_string(),
                label:         "ID".to_string(),
                description:   "Unique identifier\nfor the row.".to_string(),
                content_type:  String::new(),
                min:           "1".to_string(),
                max:           "1000".to_string(),
                cardinality:   1000,
                enumeration:   String::new(),
                null_count:    0,
                addl_cols:     addl1,
                examples:      "<ALL_UNIQUE>".to_string(),
                examples_full: String::new(),
                freq_details:  Vec::new(),
                is_unique_id:  false,
                concept:       String::new(),
                role:          String::new(),

                null_values:           Vec::new(),
                null_candidates:       Vec::new(),
                gauge_range:           None,
                currency:              None,
                unit:                  None,
                aggregation:           None,
                denominator:           None,
                geo_level:             None,
                denominator_geo_level: None,
            },
            dictionary::DictionaryEntry {
                name:          "category|raw".to_string(),
                r#type:        "String".to_string(),
                label:         "Category".to_string(),
                description:   "Top-level grouping.".to_string(),
                content_type:  String::new(),
                min:           String::new(),
                max:           String::new(),
                cardinality:   3,
                enumeration:   "alpha\nbeta\ngamma".to_string(),
                null_count:    12_345,
                addl_cols:     addl2,
                examples:      "alpha [9000]\nbeta [1234]".to_string(),
                examples_full: String::new(),
                freq_details:  Vec::new(),
                is_unique_id:  false,
                concept:       String::new(),
                role:          String::new(),

                null_values:           Vec::new(),
                null_candidates:       Vec::new(),
                gauge_range:           None,
                currency:              None,
                unit:                  None,
                aggregation:           None,
                denominator:           None,
                geo_level:             None,
                denominator_geo_level: None,
            },
        ];

        // Build a single SharedRenderCtx (one attribution + timestamp). Threaded into
        // render_dictionary_md_body AND used to construct the expected string, so
        // byte-equality holds without timestamp masking.
        let shared = SharedRenderCtx::new(&args, model, base_url, PromptType::Dictionary);

        // Hand-rolled expected output that mirrors the legacy table format precisely:
        //   - pipe in "category|raw" escaped to "\|"
        //   - newlines in description and enumeration become "<br>"
        //   - cardinality and null_count humanized via thousands separator
        //   - percentiles column collapses pipes AND newlines to "<br>"
        //   - "<ALL_UNIQUE>" passes through unchanged
        //   - "alpha [9000]" gets count humanized to "alpha [9,000]"
        //   - row-count separator pieces match column count
        //   - footer is "*Attribution: <rendered attribution block>*"
        let expected = format!(
            "| Name | Type | Label | Description | Min | Max | Cardinality | Enumeration | Null \
             Count | mean | percentiles | Examples |\n|------|------|-------|-------------|-----|-\
             ----|-------------|-------------|------------|----------|----------|----------|\n| \
             **id** | Integer | ID | Unique identifier<br>for the row. | 1 | 1000 | 1,000 |  | 0 \
             | 12.5 | p25: 10<br>p50: 12<br>p75: 15 | <ALL_UNIQUE> |\n| **category\\|raw** | \
             String | Category | Top-level grouping. |  |  | 3 | alpha<br>beta<br>gamma | 12,345 \
             | 0 |  | alpha [9,000]<br>beta [1,234] |\n\n*Attribution: {}*\n",
            shared.attribution,
        );

        let addl_col_names = formatters::extract_ordered_addl_cols(&entries);
        let rendered =
            render_dictionary_md_body(&args, &entries, &addl_col_names, model, base_url, &shared)
                .unwrap();

        assert_eq!(
            rendered, expected,
            "default dictionary_md_body_template diverged from legacy table output"
        );
    }

    #[test]
    fn semanticmd_body_default_template() {
        use indexmap::IndexMap;

        let mut args = default_args_for_test();
        args.flag_base_url = Some(DEFAULT_BASE_URL.to_string());
        args.flag_model = Some(DEFAULT_MODEL.to_string());
        args.arg_input = Some("data/NYC_311.csv".to_string());
        let model = "openai/gpt-oss-20b";
        let base_url = "http://localhost:11434/v1";

        // Numeric stats for the Unique Key column drive the per-column ### Statistics block.
        let mut uk_stats = IndexMap::new();
        uk_stats.insert("mean".to_string(), "500.5".to_string());
        uk_stats.insert("q2_median".to_string(), "500".to_string());
        uk_stats.insert("stddev".to_string(), "288.8".to_string());
        uk_stats.insert("q1".to_string(), "250".to_string());
        uk_stats.insert("q3".to_string(), "750".to_string());
        uk_stats.insert("skewness".to_string(), "0.0".to_string());
        uk_stats.insert("lower_inner_fence".to_string(), "-500".to_string());
        uk_stats.insert("upper_inner_fence".to_string(), "1500".to_string());
        uk_stats.insert("sparsity".to_string(), "0.0".to_string());

        let entries = vec![
            dictionary::DictionaryEntry {
                name:          "Unique Key".to_string(),
                r#type:        "Integer".to_string(),
                label:         "Record Identifier".to_string(),
                description:   "A unique numeric identifier for each record.".to_string(),
                content_type:  "unique_id".to_string(),
                min:           "1".to_string(),
                max:           "1000".to_string(),
                cardinality:   1000,
                enumeration:   String::new(),
                null_count:    0,
                addl_cols:     uk_stats,
                examples:      "<ALL_UNIQUE>".to_string(),
                examples_full: String::new(),
                freq_details:  Vec::new(),
                is_unique_id:  true,
                concept:       "id.surrogate_key".to_string(),
                role:          "identifier".to_string(),

                null_values:           Vec::new(),
                null_candidates:       Vec::new(),
                gauge_range:           None,
                currency:              None,
                unit:                  None,
                aggregation:           None,
                denominator:           None,
                geo_level:             None,
                denominator_geo_level: None,
            },
            dictionary::DictionaryEntry {
                name:          "Status".to_string(),
                r#type:        "String".to_string(),
                label:         "Complaint Status".to_string(),
                description:   "Current processing status.".to_string(),
                content_type:  "category".to_string(),
                min:           "Assigned".to_string(),
                max:           "Open".to_string(),
                cardinality:   3,
                enumeration:   "Assigned\nClosed\nOpen".to_string(),
                null_count:    50,
                addl_cols:     IndexMap::new(),
                examples:      "Closed [800]\nOpen [150]".to_string(),
                examples_full: String::new(),
                freq_details:  vec![
                    dictionary::FreqDetail {
                        value:      "Closed".to_string(),
                        count:      800,
                        percentage: 84.21,
                        rank:       1.0,
                    },
                    dictionary::FreqDetail {
                        value:      "Open".to_string(),
                        count:      150,
                        percentage: 15.79,
                        rank:       2.0,
                    },
                ],
                is_unique_id:  false,
                concept:       "category.status".to_string(),
                role:          "dimension".to_string(),

                null_values:           Vec::new(),
                null_candidates:       Vec::new(),
                gauge_range:           None,
                currency:              None,
                unit:                  None,
                aggregation:           None,
                denominator:           None,
                geo_level:             None,
                denominator_geo_level: None,
            },
        ];

        let shared = SharedRenderCtx::new(&args, model, base_url, PromptType::Dictionary);
        let rendered = render_semanticmd_body(
            &args,
            &entries,
            Some("one row = one 311 service request"),
            model,
            base_url,
            &shared,
        )
        .unwrap();

        // Structured frontmatter + placeholders that finalize substitutes later.
        assert!(rendered.starts_with("---\nsemantic-md: datadict.yaml\n"));
        assert!(rendered.contains("dataset:\n  id: NYC_311\n"));
        assert!(rendered.contains("  row_count: 1000\n"));
        assert!(rendered.contains("  grain: \"one row = one 311 service request\"\n"));
        // The concept index lists used concepts, sorted, "unknown" excluded.
        assert!(rendered.contains("concepts:\n  - category.status\n  - id.surrogate_key\n"));
        assert!(rendered.contains("{SEMANTICMD_TAGS}"));
        assert!(rendered.contains("{DATASET_DESCRIPTION}"));
        // Dataset, grain, resource (now with a Rows column), schema sections.
        assert!(rendered.contains("# Dataset NYC_311"));
        assert!(rendered.contains("## Grain\n\none row = one 311 service request"));
        assert!(rendered.contains("| Resource | Schema | Title | Rows |"));
        assert!(rendered.contains("# Schema `nyc311`"));
        // Extended schema table with Role / Concept / Join? / Null columns.
        assert!(rendered.contains("| Column | Type | Role | Concept | Join? | Null | Label |"));
        assert!(rendered.contains(
            "| `Unique Key` | required integer | identifier | `id.surrogate_key` | PK | 0 | \
             Record Identifier |"
        ));
        // Nullable categorical: no `required`, blank Join? cell, null count 50.
        assert!(rendered.contains(
            "| `Status` | text | dimension | `category.status` |  | 50 | Complaint Status |"
        ));
        assert!(rendered.contains("| Primary key |"));
        // Per-column bold-key bullets.
        assert!(rendered.contains("## Column `Unique Key`"));
        assert!(rendered.contains("- **Concept:** `id.surrogate_key`"));
        assert!(rendered.contains("- **Role:** identifier"));
        assert!(rendered.contains("- **Join:** primary key; cardinality 1:1; not nullable"));
        // Extended validation (min AND max) for the numeric column.
        assert!(rendered.contains("### Validation\n\n- Values >= 1\n- Values <= 1000"));
        // Rich per-column statistics block for the numeric column.
        assert!(rendered.contains(
            "| Mean | Median | StdDev | Q1 | Q3 | Skew | Lower fence | Upper fence | Sparsity |"
        ));
        assert!(rendered.contains("| 500.5 | 500 | 288.8 | 250 | 750 | 0.0 | -500 | 1500 | 0.0 |"));
        // Choices from the low-cardinality enumeration.
        assert!(rendered.contains("### Choices"));
        assert!(rendered.contains("- Assigned"));
        // Example Queries section has been removed from semantic markdown.
        assert!(!rendered.contains("# Example Queries"));
        // Resource + statistics + frequency.
        assert!(rendered.contains("# Resource `NYC_311.csv`"));
        assert!(rendered.contains("| Column | Min | Max | Cardinality | Null Count |"));
        assert!(rendered.contains("### Frequency for `Status`"));
        assert!(rendered.contains("| Choice | Frequency | Percentage | Rank |"));
        assert!(rendered.contains("| Closed | 800 | 84.21% | 1 |"));
        assert!(rendered.contains("| Open | 150 | 15.79% | 2 |"));
    }

    #[test]
    fn okf_body_default_template() {
        use indexmap::IndexMap;

        let mut args = default_args_for_test();
        args.flag_base_url = Some(DEFAULT_BASE_URL.to_string());
        args.flag_model = Some(DEFAULT_MODEL.to_string());
        args.arg_input = Some("data/NYC_311.csv".to_string());
        args.flag_ds_source = Some("https://data.cityofnewyork.us/311".to_string());
        args.flag_ds_updated = Some("2026-06-20".to_string());
        let model = "openai/gpt-oss-20b";
        let base_url = "http://localhost:11434/v1";

        let entries = vec![
            dictionary::DictionaryEntry {
                name:          "Unique Key".to_string(),
                r#type:        "Integer".to_string(),
                label:         "Record Identifier".to_string(),
                description:   "A unique numeric identifier for each record.".to_string(),
                content_type:  "unique_id".to_string(),
                min:           "1".to_string(),
                max:           "1000".to_string(),
                cardinality:   1000,
                enumeration:   String::new(),
                null_count:    0,
                addl_cols:     IndexMap::new(),
                examples:      "<ALL_UNIQUE>".to_string(),
                examples_full: String::new(),
                freq_details:  Vec::new(),
                is_unique_id:  true,
                concept:       "id.surrogate_key".to_string(),
                role:          "identifier".to_string(),

                null_values:           Vec::new(),
                null_candidates:       Vec::new(),
                gauge_range:           None,
                currency:              None,
                unit:                  None,
                aggregation:           None,
                denominator:           None,
                geo_level:             None,
                denominator_geo_level: None,
            },
            dictionary::DictionaryEntry {
                name:          "Status".to_string(),
                r#type:        "String".to_string(),
                label:         "Complaint Status".to_string(),
                description:   "Current processing status.".to_string(),
                content_type:  "category".to_string(),
                min:           "Assigned".to_string(),
                max:           "Open".to_string(),
                cardinality:   3,
                enumeration:   "Assigned\nClosed\nOpen".to_string(),
                null_count:    50,
                addl_cols:     IndexMap::new(),
                examples:      "Closed [800]\nOpen [150]".to_string(),
                examples_full: String::new(),
                freq_details:  Vec::new(),
                is_unique_id:  false,
                concept:       "category.status".to_string(),
                role:          "dimension".to_string(),

                null_values:           Vec::new(),
                null_candidates:       Vec::new(),
                gauge_range:           None,
                currency:              None,
                unit:                  None,
                aggregation:           None,
                denominator:           None,
                geo_level:             None,
                denominator_geo_level: None,
            },
        ];

        let shared = SharedRenderCtx::new(&args, model, base_url, PromptType::Dictionary);
        let rendered = render_okf_body(
            &args,
            &entries,
            Some("one row = one 311 service request"),
            model,
            base_url,
            &shared,
        )
        .unwrap();

        // OKF frontmatter: required `type` (default), title, ds-source->resource,
        // ds-updated->timestamp, and the placeholders finalize substitutes later.
        assert!(rendered.starts_with("---\ntype: \"CSV Table\"\n"));
        assert!(rendered.contains("title: \"NYC 311\"\n"));
        assert!(rendered.contains("description: {DATASET_DESCRIPTION_FM}\n"));
        assert!(rendered.contains("resource: \"https://data.cityofnewyork.us/311\"\n"));
        assert!(rendered.contains("timestamp: \"2026-06-20\"\n"));
        assert!(rendered.contains("{OKF_TAGS}"));
        assert!(rendered.contains("{DATASET_DESCRIPTION}"));
        // Body: # title + Schema table (Column | Type | Content Type | Description |
        // Enumeration), using the sem_type vocabulary, content_type, Description and
        // the enumeration choices (joined with <br>; blank for high-cardinality columns).
        assert!(rendered.contains("# NYC 311"));
        assert!(rendered.contains("# Schema"));
        assert!(rendered.contains("| Column | Type | Content Type | Description | Enumeration |"));
        assert!(rendered.contains(
            "| `Unique Key` | integer | unique_id | A unique numeric identifier for each record. \
             |  |"
        ));
        assert!(rendered.contains(
            "| `Status` | text | category | Current processing status. | \
             Assigned<br>Closed<br>Open |"
        ));
        // Lean format: no semantic-md profile line, no Role/Concept/Join schema columns.
        assert!(!rendered.contains("semantic-md:"));
        assert!(!rendered.contains("Join?"));
    }

    #[test]
    fn okf_body_custom_type() {
        use indexmap::IndexMap;

        let mut args = default_args_for_test();
        args.flag_base_url = Some(DEFAULT_BASE_URL.to_string());
        args.flag_model = Some(DEFAULT_MODEL.to_string());
        args.arg_input = Some("data/orders.csv".to_string());
        args.flag_okf_type = Some("BigQuery Table".to_string());
        let model = "openai/gpt-oss-20b";
        let base_url = "http://localhost:11434/v1";

        let entries = vec![dictionary::DictionaryEntry {
            name:          "order_id".to_string(),
            r#type:        "String".to_string(),
            label:         "Order ID".to_string(),
            description:   "Unique order identifier.".to_string(),
            content_type:  "unique_id".to_string(),
            min:           "A".to_string(),
            max:           "Z".to_string(),
            cardinality:   100,
            enumeration:   String::new(),
            null_count:    0,
            addl_cols:     IndexMap::new(),
            examples:      "<ALL_UNIQUE>".to_string(),
            examples_full: String::new(),
            freq_details:  Vec::new(),
            is_unique_id:  true,
            concept:       "id.surrogate_key".to_string(),
            role:          "identifier".to_string(),

            null_values:           Vec::new(),
            null_candidates:       Vec::new(),
            gauge_range:           None,
            currency:              None,
            unit:                  None,
            aggregation:           None,
            denominator:           None,
            geo_level:             None,
            denominator_geo_level: None,
        }];

        let shared = SharedRenderCtx::new(&args, model, base_url, PromptType::Dictionary);
        let rendered = render_okf_body(&args, &entries, None, model, base_url, &shared).unwrap();

        // --okf-type overrides the default `type` frontmatter key.
        assert!(rendered.starts_with("---\ntype: \"BigQuery Table\"\n"));
        // No --ds-updated: timestamp falls back to the generated render timestamp.
        assert!(rendered.contains("timestamp: "));
        // No --ds-source: the resource frontmatter key is omitted.
        assert!(!rendered.contains("resource:"));
    }

    #[test]
    fn okf_short_description_first_sentence() {
        // Lead prose + Notable Characteristics section + stray attribution: the short
        // form keeps only the first sentence of the lead prose.
        let full = "**Description**\n\nThis dataset contains one million NYC 311 complaint \
                    records, each uniquely identified by an integer key. The complaints span 2010 \
                    to 2020.\n\n---\n\n### Notable Characteristics\n- Unique Key is truly \
                    unique.\n- High missingness in Due Date.";
        assert_eq!(
            okf_short_description(full),
            "This dataset contains one million NYC 311 complaint records, each uniquely \
             identified by an integer key."
        );

        // No header, no Notable Characteristics: still just the first sentence.
        let plain = "A simple catalog of widgets with prices and stock levels. Updated daily.";
        assert_eq!(
            okf_short_description(plain),
            "A simple catalog of widgets with prices and stock levels."
        );

        // No sentence terminator: returns the whole flattened prose.
        let no_period = "Short blurb with no terminator at all here";
        assert_eq!(okf_short_description(no_period), no_period);

        // Empty / whitespace-only input collapses to empty.
        assert_eq!(okf_short_description("   \n  "), "");
    }

    #[test]
    fn semanticmd_sparsity_only_stats_and_single_sided_length_render() {
        use indexmap::IndexMap;

        // Regression coverage for two review-driven edge cases:
        //   1. a numeric column whose ONLY retained stat is `sparsity` must still render the
        //      per-column ### Statistics block (has_stats gating), and
        //   2. a text column with only one of min_length / max_length must render a single-sided
        //      Length constraint (the template's elif branches), never an empty ### Validation
        //      block.
        let mut args = default_args_for_test();
        args.flag_base_url = Some(DEFAULT_BASE_URL.to_string());
        args.flag_model = Some(DEFAULT_MODEL.to_string());
        args.arg_input = Some("data/edge.csv".to_string());
        let model = "openai/gpt-oss-20b";
        let base_url = "http://localhost:11434/v1";

        let mut sparsity_only = IndexMap::new();
        sparsity_only.insert("sparsity".to_string(), "0.42".to_string());
        let mut min_len_only = IndexMap::new();
        min_len_only.insert("min_length".to_string(), "3".to_string());
        let mut max_len_only = IndexMap::new();
        max_len_only.insert("max_length".to_string(), "50".to_string());

        let entries = vec![
            // Numeric column with only `sparsity` retained (no mean/median/etc.).
            dictionary::DictionaryEntry {
                name:          "score".to_string(),
                r#type:        "Integer".to_string(),
                label:         "Score".to_string(),
                description:   "A numeric score.".to_string(),
                content_type:  String::new(),
                min:           String::new(),
                max:           String::new(),
                cardinality:   500,
                enumeration:   String::new(),
                null_count:    0,
                addl_cols:     sparsity_only,
                examples:      String::new(),
                examples_full: String::new(),
                freq_details:  Vec::new(),
                is_unique_id:  false,
                concept:       String::new(),
                role:          String::new(),

                null_values:           Vec::new(),
                null_candidates:       Vec::new(),
                gauge_range:           None,
                currency:              None,
                unit:                  None,
                aggregation:           None,
                denominator:           None,
                geo_level:             None,
                denominator_geo_level: None,
            },
            // Text column with only `min_length` retained.
            dictionary::DictionaryEntry {
                name:          "code".to_string(),
                r#type:        "String".to_string(),
                label:         "Code".to_string(),
                description:   "A short code.".to_string(),
                content_type:  String::new(),
                min:           String::new(),
                max:           String::new(),
                cardinality:   20,
                enumeration:   String::new(),
                null_count:    0,
                addl_cols:     min_len_only,
                examples:      String::new(),
                examples_full: String::new(),
                freq_details:  Vec::new(),
                is_unique_id:  false,
                concept:       String::new(),
                role:          String::new(),

                null_values:           Vec::new(),
                null_candidates:       Vec::new(),
                gauge_range:           None,
                currency:              None,
                unit:                  None,
                aggregation:           None,
                denominator:           None,
                geo_level:             None,
                denominator_geo_level: None,
            },
            // Text column with only `max_length` retained.
            dictionary::DictionaryEntry {
                name:          "note".to_string(),
                r#type:        "String".to_string(),
                label:         "Note".to_string(),
                description:   "A free-text note.".to_string(),
                content_type:  String::new(),
                min:           String::new(),
                max:           String::new(),
                cardinality:   100,
                enumeration:   String::new(),
                null_count:    0,
                addl_cols:     max_len_only,
                examples:      String::new(),
                examples_full: String::new(),
                freq_details:  Vec::new(),
                is_unique_id:  false,
                concept:       String::new(),
                role:          String::new(),

                null_values:           Vec::new(),
                null_candidates:       Vec::new(),
                gauge_range:           None,
                currency:              None,
                unit:                  None,
                aggregation:           None,
                denominator:           None,
                geo_level:             None,
                denominator_geo_level: None,
            },
        ];

        let shared = SharedRenderCtx::new(&args, model, base_url, PromptType::Dictionary);
        let rendered =
            render_semanticmd_body(&args, &entries, None, model, base_url, &shared).unwrap();

        // 1. sparsity-only numeric column still emits the Statistics block, with the other (empty)
        //    stat cells collapsed and the sparsity value in place.
        assert!(
            rendered.contains("## Column `score`"),
            "score column section missing:\n{rendered}"
        );
        assert!(
            rendered.contains("### Statistics"),
            "sparsity-only numeric column must still render ### Statistics:\n{rendered}"
        );
        assert!(
            rendered.contains("|  |  |  |  |  |  |  |  | 0.42 |"),
            "sparsity-only statistics row not rendered as expected:\n{rendered}"
        );

        // 2a. min_length-only text column renders a single-sided lower bound.
        assert!(
            rendered.contains("### Validation\n\n- Length >= 3"),
            "min_length-only column must render `- Length >= 3`:\n{rendered}"
        );
        // 2b. max_length-only text column renders a single-sided upper bound.
        assert!(
            rendered.contains("### Validation\n\n- Length <= 50"),
            "max_length-only column must render `- Length <= 50`:\n{rendered}"
        );
        // Neither single-sided column should produce the both-bounds `Length a–b` form.
        assert!(
            !rendered.contains("- Length 3–"),
            "single-sided length must not emit the combined range form:\n{rendered}"
        );
    }

    #[test]
    fn semanticmd_pipe_in_column_name_is_escaped() {
        use indexmap::IndexMap;

        let mut args = default_args_for_test();
        args.flag_base_url = Some(DEFAULT_BASE_URL.to_string());
        args.flag_model = Some(DEFAULT_MODEL.to_string());
        args.arg_input = Some("data/pipes.csv".to_string());
        let model = "openai/gpt-oss-20b";
        let base_url = "http://localhost:11434/v1";

        // A valid CSV header containing a pipe must not break the markdown tables.
        // `<ALL_UNIQUE>` + null_count 0 also makes it the inferred primary key, so the
        // primary-key cell escaping is exercised too.
        let entries = vec![dictionary::DictionaryEntry {
            name:          "cat|raw".to_string(),
            r#type:        "String".to_string(),
            label:         "Category".to_string(),
            description:   "Raw category code.".to_string(),
            content_type:  String::new(),
            min:           String::new(),
            max:           String::new(),
            cardinality:   100,
            enumeration:   String::new(),
            null_count:    0,
            addl_cols:     IndexMap::new(),
            examples:      "<ALL_UNIQUE>".to_string(),
            examples_full: String::new(),
            freq_details:  Vec::new(),
            is_unique_id:  true,
            concept:       String::new(),
            role:          String::new(),

            null_values:           Vec::new(),
            null_candidates:       Vec::new(),
            gauge_range:           None,
            currency:              None,
            unit:                  None,
            aggregation:           None,
            denominator:           None,
            geo_level:             None,
            denominator_geo_level: None,
        }];

        let shared = SharedRenderCtx::new(&args, model, base_url, PromptType::Dictionary);
        let rendered =
            render_semanticmd_body(&args, &entries, None, model, base_url, &shared).unwrap();

        // Schema table row and Statistics table row escape the pipe in the cell.
        assert!(
            rendered.contains("| `cat\\|raw` | required text |"),
            "schema table cell not pipe-escaped:\n{rendered}"
        );
        assert!(
            rendered.contains("| `cat\\|raw` | "),
            "statistics table cell not pipe-escaped:\n{rendered}"
        );
        // Primary key cell (its own row) escapes the pipe.
        assert!(
            rendered.contains("| `cat\\|raw` |\n"),
            "primary key cell not pipe-escaped:\n{rendered}"
        );
        // The `## Column` heading is not a table cell, so the name is left literal.
        assert!(
            rendered.contains("## Column `cat|raw`"),
            "column heading should keep the literal name:\n{rendered}"
        );
    }

    #[test]
    fn semanticmd_tags_frontmatter_builder() {
        // JSON-format Tags response object: {"tags": [...], "attribution": "..."}.
        // The all-digit "311" is a YAML implicit integer, so it is quoted to stay a string.
        let obj = serde_json::json!({
            "tags": ["housing", "nyc", "311"],
            "attribution": "Generated by qsv ...",
        });
        assert_eq!(
            build_semanticmd_tags_frontmatter(&obj),
            "tags:\n  - housing\n  - nyc\n  - \"311\"\n"
        );
        // JSON array of tags.
        let arr = serde_json::json!(["housing", "nyc", "311"]);
        assert_eq!(
            build_semanticmd_tags_frontmatter(&arr),
            "tags:\n  - housing\n  - nyc\n  - \"311\"\n"
        );
        // Free-form string with list markers / commas.
        let s = serde_json::json!("- housing\n- nyc, 311");
        assert_eq!(
            build_semanticmd_tags_frontmatter(&s),
            "tags:\n  - housing\n  - nyc\n  - \"311\"\n"
        );
        // Tags needing YAML escaping are double-quoted; plain ones stay bare.
        let risky = serde_json::json!(["plain_tag", "key: value", "has \"quote\"", "a#b"]);
        assert_eq!(
            build_semanticmd_tags_frontmatter(&risky),
            "tags:\n  - plain_tag\n  - \"key: value\"\n  - \"has \\\"quote\\\"\"\n  - \"a#b\"\n"
        );
        // Empty / null collapse to nothing.
        assert_eq!(
            build_semanticmd_tags_frontmatter(&serde_json::Value::Null),
            ""
        );
        assert_eq!(
            build_semanticmd_tags_frontmatter(&serde_json::json!([])),
            ""
        );
    }

    #[test]
    fn yaml_scalar_quotes_implicit_typed_values() {
        // Clean identifiers stay plain.
        assert_eq!(yaml_scalar("nyc_311_complaints"), "nyc_311_complaints");
        assert_eq!(yaml_scalar("geo.zip_code"), "geo.zip_code");
        assert_eq!(yaml_scalar("Latitude"), "Latitude");
        // A dataset id with digits/dashes that isn't a date stays plain.
        assert_eq!(
            yaml_scalar("NYC_311_SR_2010-2020-sample-1M"),
            "NYC_311_SR_2010-2020-sample-1M"
        );
        // YAML implicit types must be quoted so they reach consumers as strings.
        assert_eq!(yaml_scalar("311"), "\"311\"");
        assert_eq!(yaml_scalar("1.5"), "\"1.5\"");
        assert_eq!(yaml_scalar("true"), "\"true\"");
        assert_eq!(yaml_scalar("False"), "\"False\"");
        assert_eq!(yaml_scalar("null"), "\"null\"");
        assert_eq!(yaml_scalar("2026-01-01"), "\"2026-01-01\"");
        // YAML integer forms that pass the plain char-set check but Rust's parser
        // misses: radix prefixes and `_` digit separators.
        assert_eq!(yaml_scalar("0xFF"), "\"0xFF\"");
        assert_eq!(yaml_scalar("0b1010"), "\"0b1010\"");
        assert_eq!(yaml_scalar("0o17"), "\"0o17\"");
        assert_eq!(yaml_scalar("1_000"), "\"1_000\"");
        assert_eq!(yaml_scalar("1_000.5"), "\"1_000.5\"");
        // Underscore / 0x-looking identifiers that aren't numbers stay plain.
        assert_eq!(yaml_scalar("v_1"), "v_1");
        assert_eq!(yaml_scalar("0xZZ_label"), "0xZZ_label");
        // Special chars are still quoted + escaped.
        assert_eq!(yaml_scalar("a: b"), "\"a: b\"");
    }

    #[test]
    fn replace_latex_symbols_rewrites_single_symbol_spans() {
        // the strings gemma-4-31b actually wrote (issue #4689)
        assert_eq!(
            replace_latex_symbols(
                r"728 records (52 states $\times$ 7 program years $\times$ 2 payment types)"
            ),
            "728 records (52 states × 7 program years × 2 payment types)"
        );
        assert_eq!(
            replace_latex_symbols(r"relatively low ($\approx$\$179.73), up to \$456 million"),
            r"relatively low (≈\$179.73), up to \$456 million"
        );
        assert_eq!(
            replace_latex_symbols(r"$\le$ 5, $\geq$ 2, $\pm$ 1"),
            "≤ 5, ≥ 2, ± 1"
        );
        // bare dollars, unknown commands, multi-token math and a dangling `$\` are untouched
        for keep in [
            "costs $5 and $10",
            r"$\alpha$ level",
            r"$52 \times 7$",
            r"$\timesX$",
            r"ends with $\",
            r"$\times",
        ] {
            assert_eq!(replace_latex_symbols(keep), keep);
        }
    }

    #[test]
    fn semanticmd_strip_attribution_block() {
        // Rendered attribution (anchored on "Generated by"), with a `---` separator.
        let s = "Some description.\n\n---\n\nGenerated by qsv v20.1.0 describegpt\nWARNING: ...";
        assert_eq!(strip_attribution_block(s), "Some description.");
        // Markdown footer form: "*Attribution: Generated by ...*". The dangling
        // "*Attribution:" opener must be removed, not just the "Generated by ..." tail.
        let s = "Some description.\n\n*Attribution: Generated by qsv v20.1.0 \
                 describegpt\nWARNING: ...*";
        assert_eq!(strip_attribution_block(s), "Some description.");
        // TOON footer form: "Attribution: Generated by ...".
        let s = "Some description.\n\nAttribution: Generated by qsv v20.1.0 describegpt";
        assert_eq!(strip_attribution_block(s), "Some description.");
        // Unsubstituted placeholder form.
        let s = "Some description.\n\n{GENERATED_BY_SIGNATURE}";
        assert_eq!(strip_attribution_block(s), "Some description.");
        // Bold "**Attribution**" heading the LLM sometimes writes above the signature,
        // preceded by a `---` rule — both must be stripped so nothing dangles (OKF body).
        let s = "Some description.\n\n---\n\n**Attribution**\n\nGenerated by qsv v20.1.0 \
                 describegpt\nWARNING: ...";
        assert_eq!(strip_attribution_block(s), "Some description.");
        // No attribution at all is left untouched (aside from trailing trim).
        assert_eq!(strip_attribution_block("Just text.\n"), "Just text.");
    }

    #[test]
    fn dictionary_body_template_with_content_type() {
        use indexmap::IndexMap;

        let mut args = default_args_for_test();
        args.flag_base_url = Some(DEFAULT_BASE_URL.to_string());
        args.flag_model = Some(DEFAULT_MODEL.to_string());
        args.flag_infer_content_type = true;
        let model = "openai/gpt-oss-20b";
        let base_url = "http://localhost:11434/v1";

        let mut addl = IndexMap::new();
        addl.insert("mean".to_string(), "12.5".to_string());

        let entries = vec![
            dictionary::DictionaryEntry {
                name:          "id".to_string(),
                r#type:        "Integer".to_string(),
                label:         "ID".to_string(),
                description:   "Unique identifier\nfor the row.".to_string(),
                content_type:  "uuid".to_string(),
                min:           "1".to_string(),
                max:           "1000".to_string(),
                cardinality:   1000,
                enumeration:   String::new(),
                null_count:    0,
                addl_cols:     addl.clone(),
                examples:      "<ALL_UNIQUE>".to_string(),
                examples_full: String::new(),
                freq_details:  Vec::new(),
                is_unique_id:  false,
                concept:       String::new(),
                role:          String::new(),

                null_values:           Vec::new(),
                null_candidates:       Vec::new(),
                gauge_range:           None,
                currency:              None,
                unit:                  None,
                aggregation:           None,
                denominator:           None,
                geo_level:             None,
                denominator_geo_level: None,
            },
            dictionary::DictionaryEntry {
                name:          "category".to_string(),
                r#type:        "String".to_string(),
                label:         "Category".to_string(),
                description:   "Top-level grouping.".to_string(),
                content_type:  "category".to_string(),
                min:           String::new(),
                max:           String::new(),
                cardinality:   3,
                enumeration:   "alpha\nbeta\ngamma".to_string(),
                null_count:    12_345,
                addl_cols:     addl,
                examples:      "alpha [9000]\nbeta [1234]".to_string(),
                examples_full: String::new(),
                freq_details:  Vec::new(),
                is_unique_id:  false,
                concept:       String::new(),
                role:          String::new(),

                null_values:           Vec::new(),
                null_candidates:       Vec::new(),
                gauge_range:           None,
                currency:              None,
                unit:                  None,
                aggregation:           None,
                denominator:           None,
                geo_level:             None,
                denominator_geo_level: None,
            },
        ];

        let shared = SharedRenderCtx::new(&args, model, base_url, PromptType::Dictionary);
        let addl_col_names = formatters::extract_ordered_addl_cols(&entries);
        let rendered =
            render_dictionary_md_body(&args, &entries, &addl_col_names, model, base_url, &shared)
                .unwrap();

        // The header and separator gain a "Content Type" column right after "Description".
        assert!(
            rendered.contains("| Description | Content Type | Min |"),
            "header missing Content Type column:\n{rendered}"
        );
        assert!(
            rendered.contains("|-------------|--------------|-----|"),
            "separator missing Content Type column:\n{rendered}"
        );
        // Each data row carries its content_type cell between description and min.
        assert!(
            rendered.contains("Unique identifier<br>for the row. | uuid | 1 |"),
            "row 1 missing content_type cell:\n{rendered}"
        );
        assert!(
            rendered.contains("Top-level grouping. | category |  |"),
            "row 2 missing content_type cell:\n{rendered}"
        );
    }

    #[test]
    fn dictionary_body_min_max_use_inferred_date_format() {
        use indexmap::IndexMap;

        let mut args = default_args_for_test();
        args.flag_base_url = Some(DEFAULT_BASE_URL.to_string());
        args.flag_model = Some(DEFAULT_MODEL.to_string());
        args.flag_infer_content_type = true;
        let model = "openai/gpt-oss-20b";
        let base_url = "http://localhost:11434/v1";

        let entries = vec![
            // date with an inferred `:<fmt>` suffix — Min/Max (normalized to
            // %Y-%m-%d by stats) must be reformatted to the inferred format.
            dictionary::DictionaryEntry {
                name:          "created".to_string(),
                r#type:        "Date".to_string(),
                label:         "Created".to_string(),
                description:   "Creation date.".to_string(),
                content_type:  "date:%m/%d/%Y".to_string(),
                min:           "2013-01-24".to_string(),
                max:           "2013-12-31".to_string(),
                cardinality:   100,
                enumeration:   String::new(),
                null_count:    0,
                addl_cols:     IndexMap::new(),
                // raw frequency values carry a time component; they must be
                // reformatted to the inferred date-only format like Min/Max.
                examples:      "01/24/2013 12:00:00 AM [5]\n01/07/2014 12:00:00 AM [3]".to_string(),
                examples_full: String::new(),
                freq_details:  Vec::new(),
                is_unique_id:  false,
                concept:       String::new(),
                role:          String::new(),

                null_values:           Vec::new(),
                null_candidates:       Vec::new(),
                gauge_range:           None,
                currency:              None,
                unit:                  None,
                aggregation:           None,
                denominator:           None,
                geo_level:             None,
                denominator_geo_level: None,
            },
            // datetime with an inferred format (contains colons) over an RFC3339 min/max.
            dictionary::DictionaryEntry {
                name:          "ts".to_string(),
                r#type:        "DateTime".to_string(),
                label:         "Timestamp".to_string(),
                description:   "Event time.".to_string(),
                content_type:  "datetime:%m/%d/%Y %I:%M:%S %p".to_string(),
                min:           "2013-01-24T00:00:00+00:00".to_string(),
                max:           "2013-01-24T13:30:00+00:00".to_string(),
                cardinality:   100,
                enumeration:   String::new(),
                null_count:    0,
                addl_cols:     IndexMap::new(),
                examples:      String::new(),
                examples_full: String::new(),
                freq_details:  Vec::new(),
                is_unique_id:  false,
                concept:       String::new(),
                role:          String::new(),

                null_values:           Vec::new(),
                null_candidates:       Vec::new(),
                gauge_range:           None,
                currency:              None,
                unit:                  None,
                aggregation:           None,
                denominator:           None,
                geo_level:             None,
                denominator_geo_level: None,
            },
            // bare `date` token (no inferred fmt) — Min/Max stay as-is.
            dictionary::DictionaryEntry {
                name:          "plain".to_string(),
                r#type:        "Date".to_string(),
                label:         "Plain".to_string(),
                description:   "No inferred format.".to_string(),
                content_type:  "date".to_string(),
                min:           "2013-01-24".to_string(),
                max:           "2013-12-31".to_string(),
                cardinality:   100,
                enumeration:   String::new(),
                null_count:    0,
                addl_cols:     IndexMap::new(),
                examples:      String::new(),
                examples_full: String::new(),
                freq_details:  Vec::new(),
                is_unique_id:  false,
                concept:       String::new(),
                role:          String::new(),

                null_values:           Vec::new(),
                null_candidates:       Vec::new(),
                gauge_range:           None,
                currency:              None,
                unit:                  None,
                aggregation:           None,
                denominator:           None,
                geo_level:             None,
                denominator_geo_level: None,
            },
            // non-date content type — Min/Max untouched even though numeric.
            dictionary::DictionaryEntry {
                name:          "amount".to_string(),
                r#type:        "Integer".to_string(),
                label:         "Amount".to_string(),
                description:   "A number.".to_string(),
                content_type:  "category".to_string(),
                min:           "1".to_string(),
                max:           "1000".to_string(),
                cardinality:   100,
                enumeration:   String::new(),
                null_count:    0,
                addl_cols:     IndexMap::new(),
                examples:      String::new(),
                examples_full: String::new(),
                freq_details:  Vec::new(),
                is_unique_id:  false,
                concept:       String::new(),
                role:          String::new(),

                null_values:           Vec::new(),
                null_candidates:       Vec::new(),
                gauge_range:           None,
                currency:              None,
                unit:                  None,
                aggregation:           None,
                denominator:           None,
                geo_level:             None,
                denominator_geo_level: None,
            },
        ];

        let shared = SharedRenderCtx::new(&args, model, base_url, PromptType::Dictionary);
        let addl_col_names = formatters::extract_ordered_addl_cols(&entries);
        let rendered =
            render_dictionary_md_body(&args, &entries, &addl_col_names, model, base_url, &shared)
                .unwrap();

        // date column: %Y-%m-%d Min/Max reformatted to %m/%d/%Y
        assert!(
            rendered.contains("| date:%m/%d/%Y | 01/24/2013 | 12/31/2013 |"),
            "date Min/Max not reformatted to inferred format:\n{rendered}"
        );
        // datetime column: RFC3339 Min/Max reformatted to the inferred datetime format
        assert!(
            rendered.contains(
                "| datetime:%m/%d/%Y %I:%M:%S %p | 01/24/2013 12:00:00 AM | 01/24/2013 01:30:00 \
                 PM |"
            ),
            "datetime Min/Max not reformatted to inferred format:\n{rendered}"
        );
        // bare date token: Min/Max unchanged
        assert!(
            rendered.contains("| date | 2013-01-24 | 2013-12-31 |"),
            "bare date Min/Max should be unchanged:\n{rendered}"
        );
        // non-date content type: Min/Max unchanged
        assert!(
            rendered.contains("| category | 1 | 1000 |"),
            "non-date Min/Max should be unchanged:\n{rendered}"
        );
        // date column: Examples reformatted to the inferred date-only format
        // (time component dropped), consistent with Min/Max, counts preserved.
        assert!(
            rendered.contains("| 01/24/2013 [5]<br>01/07/2014 [3] |"),
            "date Examples not reformatted to inferred format:\n{rendered}"
        );
    }

    /// A stray backslash in STRUCTURAL position is the malformation that actually shows up in
    /// LLM dictionary responses (observed from google/gemma-4-26b-a4b: `"role":\\ "measure",`).
    ///
    /// The failure mode this pins is NOT "returns an error" -- it is far worse. Before the
    /// `in_string` guard in `try_fix_json`, the whole object failed to parse,
    /// `extract_json_from_output` fell through to its brace scan, and the scan returned the
    /// first NESTED object that happened to parse: one field's `{label, description, ...}`
    /// body, silently standing in for the entire dictionary. Every real column lookup then
    /// missed, and `grain` / `relationships` vanished with no error anywhere.
    ///
    /// So this asserts the recovered value is the TOP-LEVEL dictionary -- an `is_ok()` check
    /// would pass on the fragment.
    #[test]
    fn extract_json_recovers_from_a_stray_structural_backslash() {
        let malformed = r#"```json
{
  "Regiao - Sigla": {
    "label": "Regiao",
    "description": "Sigla da regiao."
  },
  "Valor de Venda": {
    "label": "Valor de Venda",
    "role":\\ "measure",
    "concept": "measure.amount"
  },
  "grain": "cada linha representa um registro de coleta",
  "relationships": [{"kind": "joint", "members": ["Regiao - Sigla"]}]
}
```"#;
        let v = extract_json_from_output(malformed).expect("stray backslash must be repaired");

        // the TOP-LEVEL object, not an inner fragment
        let obj = v.as_object().expect("must recover an object");
        assert!(
            obj.contains_key("Regiao - Sigla") && obj.contains_key("Valor de Venda"),
            "recovered a FRAGMENT, not the dictionary: keys were {:?}",
            obj.keys().collect::<Vec<_>>()
        );
        // the sibling top-level keys that the fragment path silently drops
        assert_eq!(
            v["grain"].as_str(),
            Some("cada linha representa um registro de coleta")
        );
        assert!(v["relationships"].is_array(), "relationships must survive");
        // the repaired field itself still carries its value
        assert_eq!(v["Valor de Venda"]["role"].as_str(), Some("measure"));
    }

    /// The guard on the repair: a backslash INSIDE a string is a real escape and must be
    /// preserved, not dropped. Dropping it would corrupt Windows paths, regexes and the
    /// `\n` sequences that legitimately appear in descriptions.
    #[test]
    fn extract_json_preserves_escapes_inside_strings() {
        let v = extract_json_from_output(
            r#"{"a": "C:\\Users\\me", "b": "line1\nline2", "c": "q\"uoted"}"#,
        )
        .expect("valid JSON must parse untouched");
        assert_eq!(v["a"].as_str(), Some(r"C:\Users\me"));
        assert_eq!(v["b"].as_str(), Some("line1\nline2"));
        assert_eq!(v["c"].as_str(), Some(r#"q"uoted"#));
    }

    #[test]
    fn dictionary_prompt_gates_content_type_on_flag() {
        // The dictionary_prompt template interleaves {% raw %}/{% endraw %} with
        // {% if infer_content_type %} blocks; render it both ways to lock in that the
        // Content Type instruction, vocabulary, and JSON example key are gated correctly.
        let prompt_file: PromptFile = toml::from_str(get_default_prompt_file_content()).unwrap();

        let mut env = Environment::new();
        minijinja_contrib::add_to_environment(&mut env);

        let render = |infer: bool| {
            env.render_str(
                &prompt_file.dictionary_prompt,
                context! {
                    stats => "field,type\nid,Integer\n",
                    frequency => "field,value,count,percentage,rank\n",
                    headers => "id,email",
                    language => "",
                    infer_content_type => infer,
                    content_type_vocab => dictionary::content_type_vocab_list(),
                    concept_vocab => dictionary::concept_vocab_list(),
                    role_vocab => dictionary::role_vocab_list(),
                    agg_vocab => dictionary::agg_vocab_list(),
                    unit_vocab => dictionary::unit_vocab_list(),
                },
            )
            .unwrap()
        };

        // Extract the worked JSON example from a rendered prompt. The block opens on the line
        // that is exactly `{` following the "Return the results in JSON format" marker, and
        // closes on the first line after that which is exactly `}`.
        let example_block = |rendered: &str| -> String {
            let after_marker = rendered
                .split_once("Return the results in JSON format")
                .expect("rendered prompt must contain the JSON-example marker")
                .1;
            let mut block = String::new();
            for line in after_marker.lines().skip_while(|l| *l != "{") {
                block.push_str(line);
                block.push('\n');
                if line == "}" {
                    return block;
                }
            }
            panic!("could not delimit the worked JSON example:\n{after_marker}");
        };

        let off = render(false);
        assert!(
            !off.contains("Content Type:"),
            "flag-off prompt must not mention the Content Type instruction:\n{off}"
        );
        assert!(
            !off.contains("content_type"),
            "flag-off prompt must not include the content_type JSON key:\n{off}"
        );
        // Concept/Role/grain ride the same flag, so they must be absent when it's off.
        assert!(
            !off.contains("Concept:") && !off.contains("\"concept\"") && !off.contains("\"grain\""),
            "flag-off prompt must not mention Concept/Role/grain:\n{off}"
        );
        // gauge_range (the measure gauge hint for viz) rides the same flag.
        assert!(
            !off.contains("gauge_range") && !off.contains("Gauge Range"),
            "flag-off prompt must not mention gauge_range:\n{off}"
        );
        assert!(
            off.contains("\"label\" and \"description\" properties"),
            "flag-off prompt must keep the legacy properties sentence:\n{off}"
        );
        assert!(
            !off.contains("\"unit\":"),
            "flag-off prompt must NOT include the unit JSON key:\n{off}"
        );
        // The example is hand-fenced - {% raw %}/{% endraw %} interleaved with
        // {% if infer_content_type %} guards - and the comma separating the last field from
        // "grain" lives INSIDE that guard, so it moves whenever a field is appended. A misplaced
        // comma there ships a worked example that is not valid JSON, and no substring assertion
        // would notice. Parse it instead.
        //
        // NOTE: this test's `context!` omits `tour_audience` and `infer_null_values`, so those
        // arms render empty. This is a faithful check of the FENCING, not a byte-for-byte
        // stand-in for the prompt a production run sends.
        //
        // The parse IS the assertion here; the annotations' absence from this arm is already
        // pinned by the `!off.contains(...)` negatives above.
        serde_json::from_str::<serde_json::Value>(&example_block(&off))
            .unwrap_or_else(|e| panic!("flag-off worked example must be valid JSON: {e}\n{off}"));

        let on = render(true);
        assert!(
            on.contains("- Content Type: classify the SEMANTIC CONTENT"),
            "flag-on prompt must include the Content Type instruction:\n{on}"
        );
        assert!(
            on.contains("Allowed Content Type tokens: first_name"),
            "flag-on prompt must inject the curated vocabulary:\n{on}"
        );
        assert!(
            on.contains("\"content_type\": \"city\""),
            "flag-on prompt must include the content_type JSON example key:\n{on}"
        );
        assert!(
            on.contains(
                "\"content_type\", \"role\", \"concept\" and (for canonical-scale numeric \
                 measures only) an optional \"gauge_range\", plus (for monetary measures only) an \
                 optional \"currency\", (for non-monetary numeric measures only) an optional \
                 \"unit\" and (for numeric measures only) an optional \"aggregation\" and an \
                 optional \"geo_level\" properties"
            ),
            "flag-on prompt must list \
             content_type/role/concept/gauge_range/currency/unit/aggregation/geo_level in the \
             properties sentence:\n{on}"
        );
        // The Geo Level instruction and its worked example (issue #4571). Unlike Unit, it injects
        // NO vocabulary of its own: the acceptable tokens are the areal `geo.` members of the
        // Concept list already rendered above, so there is no second list here to drift out of
        // step with `DENOMINATOR_REGION_CONCEPTS`. The prose must therefore stay generic — assert
        // that it POINTS at the concept list rather than restating any token set.
        assert!(
            on.contains("- Geo Level (OPTIONAL, numeric MEASURE fields only)"),
            "flag-on prompt must include the Geo Level instruction:\n{on}"
        );
        assert!(
            on.contains("\"geo.\" token from the Concept list above that names an AREAL UNIT"),
            "the Geo Level instruction must point at the already-injected Concept list rather \
             than enumerating its own tokens — an enumeration here can drift from \
             DENOMINATOR_REGION_CONCEPTS and nothing would catch it:\n{on}"
        );
        assert!(
            on.contains("\"geo_level\": \"geo.state\""),
            "flag-on prompt must show geo_level in the worked JSON example — the example is what \
             a model copies, and `unit` shipped without one:\n{on}"
        );
        assert!(
            !off.contains("Geo Level (OPTIONAL"),
            "flag-off prompt must NOT mention the geo level:\n{off}"
        );
        // The Aggregation instruction, its vocabulary and its worked example (issue #4401).
        assert!(
            on.contains("- Aggregation (OPTIONAL, numeric MEASURE fields only)"),
            "flag-on prompt must include the Aggregation instruction:\n{on}"
        );
        assert!(
            on.contains("sum, mean"),
            "flag-on prompt must inject AGG_VOCAB:\n{on}"
        );
        assert!(
            on.contains("\"aggregation\": \"sum\""),
            "flag-on prompt must include the aggregation JSON example key:\n{on}"
        );
        assert!(
            !off.contains("- Aggregation (OPTIONAL"),
            "flag-off prompt must NOT include the Aggregation instruction:\n{off}"
        );
        // The Currency instruction and its worked example are injected when the flag is on.
        assert!(
            on.contains("- Currency (OPTIONAL, monetary MEASURE fields only)"),
            "flag-on prompt must include the Currency instruction:\n{on}"
        );
        assert!(
            on.contains("\"currency\": \"USD\"") && on.contains("\"concept\": \"measure.money\""),
            "flag-on prompt must include the money worked example:\n{on}"
        );
        assert!(
            !off.contains("Currency (OPTIONAL"),
            "flag-off prompt must NOT mention currency:\n{off}"
        );
        // The Unit instruction and its injected UCUM vocabulary (issue #4525).
        assert!(
            on.contains("- Unit (OPTIONAL, non-monetary numeric MEASURE fields only)"),
            "flag-on prompt must include the Unit instruction:\n{on}"
        );
        assert!(
            on.contains("Cel (°C)") && on.contains("[mi_i] (mi)"),
            "flag-on prompt must inject the curated UCUM vocabulary WITH its display-symbol \
             glosses — without them a model cannot tell the bracketed codes apart:\n{on}"
        );
        // ... and its worked example (issue #4573). #4550 shipped the instruction and the
        // vocabulary without one, and the example is the part of the prompt a model imitates most
        // literally - which matters more for UCUM than for the other annotations, since a model
        // left to itself writes "degC"/"°C" rather than the case-sensitive "Cel".
        //
        // There is deliberately NO `on.contains("\"unit\": \"Cel\"")` here to match the sibling
        // annotations' style: the Unit INSTRUCTION itself spells out `"unit": "Cel" for Celsius`,
        // so that substring is present whether or not the example carries a unit and the
        // assertion would pass vacuously (verified - it passes on the pre-#4573 file). The unit
        // is pinned structurally at the end of this test instead, against the parsed example.
        //
        // `mean` IS safe as a substring - it appears nowhere but the two new example fields - and
        // it doubles as the check that the example no longer implies every measure sums.
        assert!(
            on.contains("\"aggregation\": \"mean\""),
            "flag-on prompt must exercise BOTH aggregation tokens in the worked example - a \
             temperature that sums is nonsense:\n{on}"
        );
        assert!(
            !off.contains("Unit (OPTIONAL"),
            "flag-off prompt must NOT mention the unit:\n{off}"
        );
        // The Gauge Range instruction is injected when the flag is on.
        assert!(
            on.contains("- Gauge Range (OPTIONAL, CONTINUOUS numeric MEASURE fields only)"),
            "flag-on prompt must include the Gauge Range instruction:\n{on}"
        );
        // ... and its worked example (issue #4573), on the canonical percentage scale the
        // instruction leads with.
        assert!(
            on.contains("\"gauge_range\": [0, 100]"),
            "flag-on prompt must show a gauge_range in the worked JSON example:\n{on}"
        );
        // Concept + Role instructions and vocabularies are injected when the flag is on.
        assert!(
            on.contains("- Role: classify how this field is USED"),
            "flag-on prompt must include the Role instruction:\n{on}"
        );
        assert!(
            on.contains("Allowed Concept tokens: geo.zip_code"),
            "flag-on prompt must inject the concept vocabulary:\n{on}"
        );
        assert!(
            on.contains("top-level \"grain\" string"),
            "flag-on prompt must request the dataset grain:\n{on}"
        );
        assert!(
            on.contains("\"concept\": \"geo.city\""),
            "flag-on prompt must include the concept JSON example key:\n{on}"
        );

        // Same structural check as the flag-off arm, and the stronger half of the #4573
        // assertions: the annotations are read out of a PARSED object rather than matched as
        // substrings, so they are pinned to the field that carries them.
        let on_example: serde_json::Value = serde_json::from_str(&example_block(&on))
            .unwrap_or_else(|e| panic!("flag-on worked example must be valid JSON: {e}\n{on}"));
        assert_eq!(
            on_example["field_name_5"]["unit"], "Cel",
            "the UCUM unit must sit on the non-monetary numeric measure:\n{on_example:#}"
        );
        assert_eq!(
            on_example["field_name_6"]["gauge_range"],
            serde_json::json!([0, 100]),
            "the gauge_range must sit on the canonical-scale measure:\n{on_example:#}"
        );
        assert_eq!(
            on_example["field_name_6"]["unit"], "%",
            "the worked example must exercise the \"%\" carve-out the Unit instruction spells \
             out. It sits in a template-ACTIVE region (outside the {{% raw %}} fence), where a \
             bare `%` is literal text because minijinja's delimiter is `{{%` - verified by \
             rendering. Unrelated to plotly's hovertemplate `%{{...}}`, which is a different \
             layer:\n{on_example:#}"
        );
        assert!(
            on_example["field_name_3"]["unit"].is_null(),
            "the money field must NOT carry a unit - `currency` IS the unit for money, and the \
             example is what a model copies:\n{on_example:#}"
        );
    }

    /// Locks in that the four default wrapper templates are byte-identical to each other.
    /// They render the same `# {kind}` header and the same REASONING / TOKEN USAGE sections,
    /// only differing on the `{{ kind }}` substitution. If a future tweak edits one of them
    /// without updating the others, this test catches the drift before it ships.
    #[test]
    fn default_wrapper_templates_are_byte_identical() {
        // Read the embedded default TOML directly so this test is independent of
        // get_md_template_file's OnceLock cache and any test-ordering effects.
        let toml_text = get_default_md_template_content();
        let parsed: MarkdownTemplateFile = toml::from_str(toml_text).unwrap();

        assert_eq!(
            parsed.dictionary_md_template, parsed.description_md_template,
            "dictionary and description wrapper templates diverged"
        );
        assert_eq!(
            parsed.description_md_template, parsed.tags_md_template,
            "description and tags wrapper templates diverged"
        );
        assert_eq!(
            parsed.tags_md_template, parsed.custom_prompt_md_template,
            "tags and custom_prompt wrapper templates diverged"
        );
    }

    /// Verifies the partial-override fallback in `MarkdownTemplateOverride::apply_to`:
    /// any field a user TOML omits falls back to the embedded default, so a minimal
    /// override (one template field set, all others omitted) Just Works.
    #[test]
    fn markdown_template_override_falls_back_per_field() {
        let base: MarkdownTemplateFile = toml::from_str(get_default_md_template_content()).unwrap();
        let base_dict_md = base.dictionary_md_template.clone();
        let base_tags_md = base.tags_md_template.clone();
        let base_dict_body = base.dictionary_md_body_template.clone();
        let base_custom_md = base.custom_prompt_md_template.clone();

        // Minimal user TOML: override only `description_md_template`.
        let user_toml = r#"
description_md_template = "OVERRIDDEN: {{ llm_response }}"
"#;
        let overlay: MarkdownTemplateOverride = toml::from_str(user_toml).unwrap();
        let merged = overlay.apply_to(base);

        assert_eq!(
            merged.description_md_template,
            "OVERRIDDEN: {{ llm_response }}"
        );
        // All other template fields keep the embedded default value.
        assert_eq!(merged.dictionary_md_template, base_dict_md);
        assert_eq!(merged.tags_md_template, base_tags_md);
        assert_eq!(merged.dictionary_md_body_template, base_dict_body);
        assert_eq!(merged.custom_prompt_md_template, base_custom_md);
    }

    #[cfg(feature = "whatlang")]
    fn language_detection_fixture() -> AnalysisResults {
        AnalysisResults {
            stats:     "field,type,cardinality,nullcount,min,max\ncomentario,String,3,0,ayer \
                        llovió mucho,mañana saldrá el \
                        sol\nedad,Integer,10,0,18,65\nfecha,Date,10,0,2020-01-01,2024-12-31\n"
                .to_string(),
            frequency: "field,value,count,percentage,rank\ncomentario,el rápido zorro marrón \
                        salta sobre el perro perezoso,5,50.0,1\ncomentario,Other \
                        (3),3,30.0,0\nedad,42,4,40.0,1\nfecha,2024-01-01,4,40.0,1\n"
                .to_string(),
            headers:   "comentario,edad,fecha".to_string(),
            file_hash: String::new(),
            delimiter: ',',
        }
    }

    #[test]
    #[cfg(feature = "whatlang")]
    fn language_detection_sample_uses_string_columns_only() {
        let sample = build_language_detection_sample(&language_detection_fixture());
        assert!(sample.contains("el rápido zorro marrón"));
        // String columns also contribute their stats min/max values (vital for
        // high-cardinality free-text columns that frequency buckets as <ALL_UNIQUE>).
        assert!(sample.contains("ayer llovió mucho"));
        assert!(sample.contains("mañana saldrá el sol"));
        // Non-String columns and rank == 0.0 aggregation buckets are excluded.
        assert!(!sample.contains("42"));
        assert!(!sample.contains("18"));
        assert!(!sample.contains("2024-01-01"));
        assert!(!sample.contains("Other (3)"));
    }

    #[test]
    #[cfg(feature = "whatlang")]
    fn language_detection_sample_falls_back_to_headers() {
        // All-numeric dataset: no String columns -> trivially short sample -> headers.
        let analysis_results = AnalysisResults {
            stats:     "field,type,cardinality,nullcount\nedad,Integer,10,0\n".to_string(),
            frequency: "field,value,count,percentage,rank\nedad,42,4,40.0,1\n".to_string(),
            headers:   "edad,importe,cantidad".to_string(),
            file_hash: String::new(),
            delimiter: ',',
        };
        assert_eq!(
            build_language_detection_sample(&analysis_results),
            "edad importe cantidad"
        );
        // Unparseable analysis results also fall back to headers (best-effort).
        let broken = AnalysisResults {
            stats: "no field or type columns here\n".to_string(),
            ..analysis_results
        };
        assert_eq!(
            build_language_detection_sample(&broken),
            "edad importe cantidad"
        );
    }

    #[test]
    #[cfg(feature = "whatlang")]
    fn language_detection_sample_respects_byte_cap() {
        // A single oversized multibyte value must be truncated to the 8 KB cap on a
        // valid UTF-8 char boundary (a mid-char slice would panic in debug builds).
        let huge_value = "café con leche y churros calientes ".repeat(400); // ~14 KB
        let analysis_results = AnalysisResults {
            stats:     "field,type,cardinality,nullcount\ncomentario,String,1,0\n".to_string(),
            frequency: format!(
                "field,value,count,percentage,rank\ncomentario,\"{huge_value}\",5,50.0,1\n"
            ),
            headers:   "comentario".to_string(),
            file_hash: String::new(),
            delimiter: ',',
        };
        let sample = build_language_detection_sample(&analysis_results);
        assert!(
            sample.len() <= 8_192,
            "sample overflows cap: {}",
            sample.len()
        );
        assert!(sample.starts_with("café con leche"));
    }

    #[test]
    #[cfg(feature = "whatlang")]
    fn language_detection_sample_counts_each_value_once() {
        // A column holding one value contributes it three times - its
        // frequency entry and its stats min and max. Three identical chunks
        // trivially pass the chunk-agreement gate, which is the detector's
        // only safeguard: "Central Park" x3 read as Spanish. Each distinct
        // value now contributes once, leaving too little text to detect.
        let analysis_results = AnalysisResults {
            stats:     "field,type,cardinality,nullcount,min,max\npark,String,1,0,Central \
                        Park,Central Park\n"
                .to_string(),
            // a trailing-space variant is a separate frequency value, but the
            // same text
            frequency: "field,value,count,percentage,rank\npark,Central \
                        Park,8,88.9,1\npark,\"Central Park \",1,11.1,2\n"
                .to_string(),
            headers:   "park".to_string(),
            file_hash: String::new(),
            delimiter: ',',
        };
        let sample = build_language_detection_sample(&analysis_results);
        assert_eq!(sample.matches("Central Park").count(), 1, "{sample}");
        assert_eq!(detect_language_in_text(&sample, None), None, "{sample}");
    }

    #[test]
    #[cfg(feature = "whatlang")]
    fn language_detection_needs_words_not_codes() {
        // Identifier-like values carry no language: `n1 ... n20` - the
        // file-order sample of an all-unique `name` column - read as Welsh,
        // every chunk agreeing on the lone repeated letter.
        let codes = (1..=20)
            .map(|i| format!("n{i}"))
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(detect_language_in_text(&codes, None), None, "{codes}");
        let mixed_codes = (1..=20)
            .map(|i| format!("A{i}x B{i}"))
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(
            detect_language_in_text(&mixed_codes, None),
            None,
            "{mixed_codes}"
        );
        // Words in a script written without spaces are still words.
        let japanese = "今日は天気がとても良いので公園へ散歩に行きました \
                        明日は友達と一緒に映画を見に行く予定です \
                        週末には家族で海へ旅行に出かけるつもりです";
        assert!(
            detect_language_in_text(japanese, None).is_some(),
            "{japanese}"
        );
    }

    /// The exact sample `build_language_detection_sample` produces for
    /// `examples/viz/world_cities.csv` - the proper-noun table from issue #4406. whatlang reads
    /// it as Italian with 0.9308 confidence, which cleared the old 0.8 gate and flipped the
    /// whole `viz smart` Data Schematic to Italian. There is no Italian in it.
    #[cfg(feature = "whatlang")]
    const WORLD_CITIES_SAMPLE: &str = "Baoshan Barcelona Changsha Changzhi Fuzhou Gorakhpur \
                                       Hyderabad Puyang Sahiwal Suzhou China India Brazil United \
                                       States Mexico Russia Japan Nigeria Indonesia Pakistan Asia \
                                       Africa Europe North America South America Oceania Aba \
                                       Zunyi Afghanistan Zimbabwe Africa South America";

    #[test]
    #[cfg(feature = "whatlang")]
    fn detect_language_in_text_spanish_and_thresholds() {
        let spanish = "El rápido zorro marrón salta sobre el perro perezoso. La biblioteca \
                       municipal abre todos los días excepto los domingos y festivos.";
        let (lang, code, confidence) = detect_language_in_text(spanish, None).unwrap();
        assert_eq!(lang, "Spanish");
        assert_eq!(code, "spa");
        assert!((0.0..=1.0).contains(&confidence));

        // Trivially short text is never detected.
        assert_eq!(detect_language_in_text("hola", None), None);
        // An explicit floor above any possible confidence yields None.
        assert_eq!(detect_language_in_text(spanish, Some(1.1)), None);
    }

    /// Regression for #4406: a table of city/country/continent proper nouns carries letter
    /// statistics but no language, and its chunks disagree, so nothing is recorded. Asserts
    /// only the verdict - never the per-chunk language identities, which are split-dependent.
    #[test]
    #[cfg(feature = "whatlang")]
    fn detect_language_in_text_rejects_proper_noun_table() {
        assert_eq!(
            detect_language_in_text(WORLD_CITIES_SAMPLE, None),
            None,
            "a proper-noun table must not be reported as any language"
        );
    }

    /// A chunk whose `detect()` returns None (all dates/numbers) must count as DISAGREEMENT,
    /// not be skipped. Guards the `?`-inside-a-closure trap, which would read as agreement.
    #[test]
    #[cfg(feature = "whatlang")]
    fn detect_language_in_text_rejects_undetectable_chunk() {
        let mixed = "El rápido zorro marrón salta sobre el perro perezoso todos los días \
                     2024-01-01 2024-02-02 2024-03-03 2024-04-04 2024-05-05 2024-06-06 La \
                     biblioteca municipal abre todos los días excepto los domingos";
        assert_eq!(detect_language_in_text(mixed, None), None);
    }

    #[test]
    #[cfg(feature = "whatlang")]
    fn split_into_chunks_partitions_and_guards() {
        // Remainder is spread across the LEADING chunks: 11 tokens -> 4/4/3, not 3/3/5.
        let eleven = "alpha bravo charlie delta echo foxtrot golf hotel india juliet kilo";
        let chunks = split_into_chunks(eleven, 3).unwrap();
        let counts: Vec<usize> = chunks
            .iter()
            .map(|c| c.split_whitespace().count())
            .collect();
        assert_eq!(counts, vec![4, 4, 3]);
        // Token order is preserved across the concatenation.
        assert_eq!(chunks.join(" "), eleven);

        // Fewer tokens than chunks -> None.
        assert_eq!(split_into_chunks("solo duo", 3), None);
        // A single unspaced token (or a space-free script) -> None.
        assert_eq!(split_into_chunks("Baoshan", 3), None);
        // Any chunk under MIN_SAMPLE_CHARS -> None.
        assert_eq!(split_into_chunks("a b c d e f", 3), None);
        // k == 0 is rejected rather than panicking.
        assert_eq!(split_into_chunks(eleven, 0), None);
    }

    #[test]
    fn inject_detected_language_value_branches() {
        let base = json!({"fields": [], "attribution": "sig"});
        let base_obj = base.as_object().unwrap();

        // No detection -> byte-identical output (legacy shape preserved).
        let mut untouched = base_obj.clone();
        inject_detected_language_value(&mut untouched, None);
        assert_eq!(
            serde_json::to_string(&untouched).unwrap(),
            serde_json::to_string(base_obj).unwrap()
        );

        // Detection present -> the three fields appear, confidence rounded to 4 decimals.
        let mut injected = base_obj.clone();
        let detected = ("Spanish".to_string(), "spa".to_string(), 0.912_345_6_f64);
        inject_detected_language_value(&mut injected, Some(&detected));
        assert_eq!(injected["detected_language"], json!("Spanish"));
        assert_eq!(injected["detected_language_code"], json!("spa"));
        assert_eq!(injected["detected_language_confidence"], json!(0.9123));
    }
}
