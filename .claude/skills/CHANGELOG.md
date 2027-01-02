# Changelog

All notable changes to the qsv Agent Skills (MCP Server) project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed
- **`qsv_geocode`: `k_weight` now works.** It was ignored before. The parameter name is unchanged; the skill's flag is now `--k-weight`, and its description gives the useful range (about `1e-9` to `1e-7`). ([#5273](https://github.com/dathere/qsv/pull/5273))
- **`qsv-stats`: `--quantile-method approx` now works with `--weight`.** It was rejected before. Weighted runs use UDDSketch instead of t-digest. Skill regenerated from the USAGE text. ([#5189](https://github.com/dathere/qsv/pull/5189))
- Build: TypeScript 7.1 (from 5.9). `tsconfig.json` now uses `NodeNext` module resolution, because TypeScript 7 removed the old `node` setting. The upgrade itself does not change the compiled JavaScript. ([#5319](https://github.com/dathere/qsv/pull/5319))
- MCP Apps support is now detected from the client capabilities the MCP SDK reports. The server used to intercept incoming messages to read them, because older SDK versions dropped the `extensions` field. Behavior is unchanged. ([#5319](https://github.com/dathere/qsv/pull/5319))

### Fixed
- **`qsv_joinp`: `left_by` and `right_by` were ignored**, so asof joins matched across subgroups. They now restrict matches to the subgroup, and must be given together. The `data-join` skill and the `policy-analyst` agent recommend them, so check past results: a row whose right-side subgroup column (e.g. `ticker_right`) isn't blank and differs from the left's is a wrong match. Rerun the join if there are any, or if the result was filtered or aggregated after it, or lost that column. The parameter names are unchanged; the skill's flags are now `--left-by` and `--right-by`. ([#5272](https://github.com/dathere/qsv/pull/5272))
- **`qsv_synthesize` with `format=parquet` and no `output_file` returned garbage as success.** With the default TSV output setting the server routed the result to an auto-created `.tsv` temp file, so qsv wrote Parquet bytes into it and the server read them back as UTF-8 text. Parquet from `synthesize` now counts as binary output, like `sqlp`'s: it needs an `output_file`, and the call is refused with a clear message without one. JSONL output that the server saves to a file now gets a `.jsonl` extension instead of `.tsv`/`.csv`, and `synthesize` always writes to a file (its output size follows `--rows`, not the input's size). ([#5178](https://github.com/dathere/qsv/pull/5178))
- **`qsv_synthesize` with `model` (generate from a saved model) was always refused** with "input_file parameter is required", although qsv refuses an input together with `--model`. A call with `model` and no `input_file` now runs, and its `output_file` is still checked against the allowed directories. ([#5178](https://github.com/dathere/qsv/pull/5178))
- **An outdated `qsvmcp` on PATH shadowed a compatible `qsv`.** Auto-detection stopped at the first binary it found, so with qsvmcp 29.0.0 and qsv 30.0.0 both installed the Desktop extension listed only its setup tools. Detection now tries each candidate in preference order (every `qsvmcp` on PATH, then every `qsv`, then the common install locations) and uses the first that passes the version and Polars checks. A `QSV_MCP_BIN_PATH` you set is still used as is. ([#5178](https://github.com/dathere/qsv/pull/5178))
- Stale counts: 287 usage examples in the README (was 263/286) and 71/81 commands in qsvmcp/qsv in the Desktop bundle guide (was 70/80); the 29.0.1 and 29.0.2 entries now point to the 30.0.0 section for the `qsv-synthesize` options. ([#5178](https://github.com/dathere/qsv/pull/5178))

## [30.0.0] - 2026-11-30
Companion release to qsv 30.0.0, "The Data Twins & Time Buckets Release". The MCP server tracks the qsv binary version per the policy adopted in 20.0.0, and `minimum_qsv_version` is raised to 30.0.0 because the regenerated skills describe a command and options that only the new binary has: the new `qsv-timebucketp` skill, and `qsv-synthesize`'s `--target`, `--quantiles`, `--format`, `--save-model`/`--model`, `--shard` and `--report`. The skill count rises from 57 to **58**. Update your qsv binary first.

### Added
- **`qsv-timebucketp`**: new skill for the new `timebucketp` command, which buckets time-series data into time windows (`--every`/`--period`/`--offset`, per `--by` group, several `func:column` aggregations, `--fill-gaps`) or rolling look-back windows (`--rolling`). It writes its output to a file like `pivotp`, and has `COMMAND_GUIDANCE`. The skill count goes from 57 to 58 (71 commands in qsvmcp, 81 in full qsv) ([#5112](https://github.com/dathere/qsv/pull/5112)).
- **`qsv-synthesize`: `--discover-relationships` is CLI-only for now.** The new `synthesize --discover-relationships <file>` option (finds `joint`, `correlated` and `ordered` groups and writes them to a dictionary file) is left out of the skill: the MCP server doesn't check that file's path against its allowed directories, so it could be written outside them. ([#5085](https://github.com/dathere/qsv/pull/5085))
- **`qsv-synthesize --target <col>`**: conditional generation. Each row draws a class of `<col>` (at most 50 distinct values, or a numeric column's quantile buckets) in proportion to its source rows, after dropping classes seen in fewer than `--min-count` rows, then fills the other columns from that class's own profile; `stats` and `frequency` run once more per class. Skill regenerated from the USAGE text. ([#5084](https://github.com/dathere/qsv/pull/5084))
- **`qsv-synthesize --quantiles <n>`**: 2, 4, 5, 10, 20, 25, 50 or 100 equal-share buckets for numeric/date columns and `ordered` gaps (default 4, the quartiles, unchanged output); more buckets keep long tails. Skill regenerated from the USAGE text. ([#5078](https://github.com/dathere/qsv/pull/5078))
- **`qsv-synthesize`: `--rows-per-file` is CLI-only for now.** The new `synthesize --rows-per-file` option and its USAGE example are left out of the skill: the MCP server checks only the literal `{}` output template against its allowed directories and would report the template as the written file. The generator's per-command skip list now also drops examples that use a skipped option. ([#5077](https://github.com/dathere/qsv/pull/5077))
- **`qsv-synthesize --format csv|jsonl|parquet`**: typed JSONL and Parquet output (integers, floats, Parquet dates, nulls; booleans when `--stats-options=--infer-boolean` types the column Boolean and its values are `true`/`false`); zero-padded codes stay text. Parquet needs `--output`. Skill regenerated from the USAGE text. ([#5075](https://github.com/dathere/qsv/pull/5075))
- **`qsv-synthesize --save-model <file>` / `--model <file>`**: save the fitted model once, then generate from it without the source (`<input>` is now optional, and omitted with `--model`). Same `--rows` and `--seed` give the same rows as the fitting run, including across `--shard` slices. Skill regenerated from the USAGE text. ([#5074](https://github.com/dathere/qsv/pull/5074))
- **`qsv-synthesize --shard <k/N>`**: generate slice k of N of a seeded dataset (needs `--seed`; refuses `--infer-content-type` without a shared `--dictionary`); slices joined in order with `qsv-cat rows` equal one unsharded run, unless `stats` or `frequency` on some slice warns that it switched to approximate estimators for lack of memory. Skill regenerated from the USAGE text. ([#5073](https://github.com/dathere/qsv/pull/5073))
- **`qsv-synthesize --report <file>`**: JSON report with the exact-match rate of synthetic rows against the source and what `--min-count` suppressed. Skill regenerated from the USAGE text. ([#5068](https://github.com/dathere/qsv/pull/5068))
- **`qsv-synthesize --min-count` trims numeric/date ranges**: range ends become the k-th smallest / largest values, so a lone outlier can't reappear. Skill regenerated from the USAGE text. ([#5067](https://github.com/dathere/qsv/pull/5067))
- **`qsv-synthesize --min-count`**: privacy threshold (default 5). Values and `joint` tuples seen fewer than k times in the source are dropped from the real values it samples. Skill regenerated from the USAGE text. ([#5066](https://github.com/dathere/qsv/pull/5066))

### Changed
- **`qsv-synthesize --seed` is the same at any `--jobs`**: rows are now generated in parallel, in fixed 8,192-row blocks, so a seed gives the same rows whatever `--jobs` is (unless `stats` uses approximate estimators, whether requested via `--stats-options` or switched on automatically when the input won't fit in memory), though different rows than qsv 29.0.0. Skill regenerated from the USAGE text. ([#5069](https://github.com/dathere/qsv/pull/5069))
- **`qsv-synthesize` warns that its output is not anonymized** ([#5064](https://github.com/dathere/qsv/pull/5064)): synthetic output can contain real source values. The skill description was regenerated from the README command table.

### Fixed
- **Path-classification test: `stats --quote` and `validate --quote` are not paths.** Since #5104 the test that every skill option whose description mentions files is classified failed on every PR: these options take a quote character, and their descriptions mention the file being read. They are now listed with the other options that aren't paths. Test-only change. ([#5115](https://github.com/dathere/qsv/pull/5115))

## [29.0.2] - 2026-11-23
Patch release of the MCP server and the Claude Cowork / Claude Code plugin, for use with qsv 29.0.0 (`minimum_qsv_version` stays 29.0.0). It carries the security fixes below, published as advisory [GHSA-5763-32xg-7rh3](https://github.com/dathere/qsv/security/advisories/GHSA-5763-32xg-7rh3); update now. As in 29.0.1, the bundled skill files also describe `qsv-synthesize` options from the next qsv release (listed under [30.0.0]); with qsv 29.0.0 those options are rejected as unknown flags.

### Security
- **Input and output paths can no longer reach credential directories or shell startup files.** The protected home directories (`~/.ssh`, `~/.aws`, `~/.gnupg`, `~/.kube`, ...) were enforced only for `qsv_set_working_dir` and directory browsing, not for the paths a tool call names (`input_file`, `output_file`, path options). With the home directory allowed (the default when `QSV_MCP_ALLOWED_DIRS` is unset) or in plugin mode, a tool call could write to `~/.ssh/authorized_keys`. Every path now gets the same check, applied before plugin mode adds a directory to the allowed list, including output directories a command creates. Also newly protected: `~/.config/gh`; places where a written file runs code at login or in the next agent session (`~/Library/LaunchAgents`, `~/.config/systemd`, `~/.config/autostart`, `~/.config/fish`, the Windows Startup folder, `~/.claude`); and home dotfiles that run code or hold credentials (`.bashrc`, `.zshrc`, `.profile` and the other bash/zsh startup files, `.gitconfig`, `.git-credentials`, `.netrc`, `.npmrc`, `.pypirc`). This is a denylist, not a sandbox: other locations under the home directory (for example `~/bin`) stay writable. To confine the server, set `QSV_MCP_ALLOWED_DIRS` (and `QSV_MCP_WORKING_DIR`, which is always allowed). (#5102)
- **`QSV_MCP_ALLOWED_DIRS` now confines plugin mode too.** In plugin mode (Claude Code, Cowork) the server added the directory of any path outside its allowed list to that list, so setting `QSV_MCP_ALLOWED_DIRS` had no effect there. When it is set, paths outside it are now refused, as in other modes, except in the directory the server started in (`QSV_MCP_WORKING_DIR`, or in plugin mode the launch directory), which stays allowed even after a working-directory change. With it unset (the default), or set to a blank value or an unexpanded `${user_config.<field>}` placeholder, plugin mode still adds directories as before. `qsv_config` reports which applies. (#5102)
- **On Linux, a directory whose name starts with `..` (e.g. `..archive`) inside an allowed directory is no longer refused** as a parent-directory escape. (#5102)

### Fixed
- **Commands that write only their own files no longer report an error.** The `split`, `partition`, `to` and `validate` skills have no `--output`, but in TSV output mode (the default) or on large inputs the server still gave them a temp output file, then failed reading it back (`Error processing output from temp file: ENOENT`) although the command had succeeded. `extdedup --no-output` and `schema --stdout` failed the same way. The server now uses a temp file only for skills with `--output` or a positional output, and returns stdout when a command didn't write its temp file. A successful command with no stdout reports that it completed, with qsv's own summary (for example `Wrote 2 chunk/s to …`, cut to 4,000 characters) (#5089).
- **`output_file` no longer loses the result of commands that can't write one.** Passing it to `count`, `headers`, `split` or another skill without an output option reported "Successfully wrote output to" a file qsv never wrote, and dropped what qsv printed. The server now ignores `output_file` for these commands, returns the result and adds a note saying so in a separate content block (#5089, #5092).
- **A qsv binary that fails to start is reported as an error.** If the configured binary was removed or lost its execute permission after the server started, the spawn error was treated as exit code 0 (#5089).

## [29.0.1] - 2026-11-21
Patch release of the MCP server and the Claude Cowork / Claude Code plugin, for use with qsv 29.0.0 (`minimum_qsv_version` stays 29.0.0). It carries the security fixes below, published as advisory [GHSA-vm54-v922-fpq5](https://github.com/dathere/qsv/security/advisories/GHSA-vm54-v922-fpq5); update now. The bundled skill files also describe `qsv-synthesize` options from the next qsv release (listed under [30.0.0]); with qsv 29.0.0 those options are rejected as unknown flags.

### Security
- **DuckDB runs sandboxed in plugin mode (#5082).** With SQL file writes off (plugin mode: Cowork, Claude Code plugin), `qsv_sqlp`'s DuckDB route now has DuckDB confine itself to the MCP allowed directories plus the input file. Parquet output (`format=parquet`) is written by `sqlp` in this mode, so DuckDB writes no query results (it still writes the server's own Parquet cache of the input file): the server's `COPY (<sql>) TO '<output>'` wrapper could otherwise be closed early by the SQL to redirect the write to another allowed file. It sets `allowed_directories` / `allowed_paths`, turns off `enable_external_access` and locks the configuration, so no SQL can lift it. `ATTACH 'new.db'` (which creates the file), `EXPORT DATABASE`, `COPY ... TO` and `INSTALL` can no longer reach files outside those directories, whatever the SQL text looks like. `ATTACH` is also added to the keyword check that sends such SQL to Polars `sqlp`. Needs DuckDB 1.2.0+; with an older DuckDB, plugin-mode SQL runs on `sqlp`. The sandbox covers DuckDB only: SQL that names files itself can still read them on the `sqlp` route. ([#5083](https://github.com/dathere/qsv/pull/5083))
- **Stricter path handling.** Every path-taking option and positional argument (including short flags, comma-separated path lists, and directory arguments such as `outdir`) is now resolved against the allowed directories, and a call is rejected when one is refused. A raw `--output`/`-o` option is handled like `output_file`. Options that name part of an output filename (`--filename`, `--valid`, `--invalid`, `--outfilename`, `--table`) can't contain a path separator or `..`. `qsv_sqlp` parquet/arrow/avro output now needs `output_file`, and `SKIP_INPUT` is passed to `sqlp` as is (it was resolved as a file path, which broke such queries off the DuckDB route). A test now fails if a skill gains a path-like option that isn't classified. Broken symbolic links are refused, since a write would follow them. ([#5083](https://github.com/dathere/qsv/pull/5083))
- **Hardened the DuckDB CLI invocation**: the script passed to `duckdb -c` now always starts with a server statement, and SQL starting with `.` is left to `sqlp`. On macOS and Linux, paths keep their backslashes when written into DuckDB SQL. A backslash is an ordinary filename character there, and turning it into `/` could make DuckDB open a different file than the one the server approved; only Windows separators are converted now. ([#5083](https://github.com/dathere/qsv/pull/5083))

### Fixed
- **`qsv_sqlp` runs `.sql` script files when DuckDB is installed.** A `sql` value with a `.sql` extension went to DuckDB, which parsed the path as SQL and failed; such scripts now run on Polars `sqlp`, which reads the file. ([#5087](https://github.com/dathere/qsv/pull/5087))
- **Output directories with several missing levels**: a `~/`-relative `outdir`, and a `to parquet` destination directory, may now have more than one missing level, as qsv creates them all. The nearest existing ancestor is still checked against the allowed directories. ([#5087](https://github.com/dathere/qsv/pull/5087))
- **`extsort` / `extdedup` can't empty a file through `output_file`.** Since `output_file` is now passed to their positional output (#5083), an `output_file` naming the input file would have emptied the input before it was read: the call is now refused. With `extdedup --no-output`, `output_file` is no longer passed on, since opening it emptied it even though nothing is written there. ([#5086](https://github.com/dathere/qsv/pull/5086))

### Added
- **SQL file writes are off in plugin mode (Cowork, Claude Code plugin).** The next qsv release's Polars SQL has `COPY (<query>) TO '<file>'`, where the query rather than `output_file` picks the target (qsv 29.0.0's `sqlp` refuses it). In plugin mode the server sets `QSV_SQL_DISABLE_FILE_WRITES=1` for qsv, and `qsv_sqlp` never sends SQL that may contain `COPY ... TO` or `EXPORT DATABASE` to DuckDB: it runs on Polars `sqlp`, which refuses a real `COPY ... TO`. A `.env` file can't lift the switch, for qsv or the qsv subprocesses it spawns. Other MCP clients and the Desktop extension keep them. New `QSV_MCP_SQL_FILE_WRITES` overrides the default either way. `qsv-sqlp` skill regenerated from the USAGE text. ([#5081](https://github.com/dathere/qsv/pull/5081))

## [29.0.0] - 2026-11-15
Companion release to qsv 29.0.0, "The Trust the numbers Release". The MCP server tracks the qsv binary version per the policy adopted in 20.0.0, and `minimum_qsv_version` is raised to 29.0.0 because the regenerated skills describe options and behavior that only the new binary has: `qsv-validate --sarif`, and `qsv-sqlp --format avro` converting the types Avro can't write. The skill count stays at **57**. Update your qsv binary first.

### Added
- **`qsv-validate` describes `--sarif <file>`** ([#5031](https://github.com/dathere/qsv/pull/5031)): in JSON Schema mode, it writes the validation errors as a SARIF 2.1.0 log for code scanning tools. The skill was regenerated from the qsv USAGE. It needs a qsv binary with the option.

### Changed
- **`qsv-sqlp` describes how `--format avro` converts types** ([#5024](https://github.com/dathere/qsv/pull/5024)): Avro has fewer types than Polars, so small and unsigned integers become int or long (a value above 2^63-1 is an error), zoned timestamps become UTC, nanosecond timestamps become microseconds, and TIME and durations become strings (durations in ISO 8601).
- **`qsv-sqlp` and `qsv-joinp` corrections** ([#5046](https://github.com/dathere/qsv/pull/5046)): `<=>` is described as the NULL-safe equality operator (same as `IS NOT DISTINCT FROM`), not a three-way comparison, and the `--cache-schema` text names the right Polars schema file.
- **`qsv-viz` documents stdin input** ([#5018](https://github.com/dathere/qsv/pull/5018)): pass `-` to chart piped CSV with every chart type except `smart`, which needs a file. A piped-input example was added.

### Fixed
- **The `.mcpb` no longer ships development-only packages** ([#5014](https://github.com/dathere/qsv/pull/5014)). The packager zipped all of `node_modules`, so the 28.0.0 bundle included typescript, c8, archiver and 116 other packages the server never loads, among them three minimatch copies flagged by GHSA-g3hv-75wg-m249. Packages that `package-lock.json` marks dev-only are now skipped, as is `node_modules/.bin`, and the download shrinks from 11.4 MB to 5.6 MB. `verify-bundles` checks that none of them is bundled.
- **security: `hono` 4.13.18 and `@hono/node-server` 2.1.8** (from 4.13.13 and 2.1.5; [#5043](https://github.com/dathere/qsv/pull/5043), [#5042](https://github.com/dathere/qsv/pull/5042)). These Dependabot bumps pick up upstream security fixes, which are listed in the PRs.
- **CI: the macOS tests run on `macos-latest`** ([#5014](https://github.com/dathere/qsv/pull/5014)). GitHub retired the `macos-14` runner image, so the three macOS jobs were rejected before they started ("The configuration 'macos-14-arm64-us-default' is not supported").

## [28.0.0] - 2026-11-02
Companion release to qsv 28.0.0, "The DCAT-US v3.0 neuro-symbolic FAIRification Release". The MCP server tracks the qsv binary version per the policy adopted in 20.0.0, and `minimum_qsv_version` is raised to 28.0.0 because the regenerated `qsv-describegpt` skill describes `--forget` as removing the cached answers of the selected phases, which only the new binary does (27.0.1's `--forget` removed nothing). No options were added or removed, and the skill count stays at **57**. Update your qsv binary first.

### Changed
- **`qsv-describegpt` redescribes `--forget`** ([#4971](https://github.com/dathere/qsv/pull/4971), [#4978](https://github.com/dathere/qsv/pull/4978), [#4980](https://github.com/dathere/qsv/pull/4980)): it removes the cached LLM answers of the selected phases (all phases when none is selected) and exits without calling the LLM, so a client should pass the other options of the run whose answers it is forgetting. It used to say only "Remove a cached response if it exists", and until qsv 28.0.0 it removed nothing.
- **Node.js builtins are imported with the `node:` protocol** ([#4958](https://github.com/dathere/qsv/pull/4958)), and unused imports, variables and the `ConvertedFileCache` type alias are removed ([#4957](https://github.com/dathere/qsv/pull/4957)). No behavior change.
- Build: bump `@hono/node-server` ([#4956](https://github.com/dathere/qsv/pull/4956)).

## [27.0.1] - 2026-10-27
Companion release to qsv 27.0.1, "The Live Data Schematics Release". The MCP server tracks the qsv binary version per the policy adopted in 20.0.0, and `minimum_qsv_version` is raised to 27.0.1 because the regenerated skill JSONs advertise options that only exist in the new binary (`qsv-viz --no-daemon-bridge`, `qsv-validate --offline`, `qsv-pivotp --no-moarstats`) and no longer offer `--low-memory` on `qsv-sqlp`, `qsv-joinp` and `qsv-count`, which the new binary rejects. The skill count stays at **57**. Update your qsv binary first.

### Added
- **`qsv-viz` gains `--no-daemon-bridge`** ([#4848](https://github.com/dathere/qsv/pull/4848), [#4902](https://github.com/dathere/qsv/pull/4902)): it leaves the qsv-clientd bridge script out of a `smart` Data Schematic. The description explains what the bridge does by default (one "hello" request to 127.0.0.1, a "Live data" chip only if a qsv-clientd daemon answers) and that the recorded arguments omit the source URL of a `dc:` input.
- **`qsv-validate` gains `--offline`** ([#4886](https://github.com/dathere/qsv/pull/4886)): a schema with `$ref`s to other schemas, whether URLs or local files, fails to compile instead of fetching them. Recommended for JSON Schemas the client does not trust; the schema file itself and `dynamicEnum` lookups still load.

### Changed
- **`qsv-validate` redescribes `--no-format-validation`** ([#4886](https://github.com/dathere/qsv/pull/4886)): without it, a `format` qsv does not know (e.g. a typo like `emial`) is not checked, and `validate` now warns about it.
- **`qsv-frequency` redescribes `--ignore-case`, `--sketch-method` and `--frequency-jsonl`** ([#4894](https://github.com/dathere/qsv/pull/4894), [#4895](https://github.com/dathere/qsv/pull/4895), [#4896](https://github.com/dathere/qsv/pull/4896)): `--ignore-case` counts all-unique text columns in full rather than short-circuiting them to `<ALL_UNIQUE>`, which can use memory proportional to the row count (exclude such columns with `-s`); `frequent_items` counts NULLs exactly, outside the sketch; the frequency cache stores a `NON_UTF8` sentinel for columns with invalid UTF-8 and recomputes them on reuse.
- **`qsv-schema` redescribes `--polars` and `--strict-formats`** ([#4908](https://github.com/dathere/qsv/pull/4908)): `--polars` needs an input file and cannot be combined with `--stdout`; `--strict-formats` only infers hostnames that contain a dot, so columns of single words are no longer tagged as hostnames.
- **`qsv-viz` redescribes `--location-mode` and drops its fixed `iso3` default** ([#4877](https://github.com/dathere/qsv/pull/4877)): the default now follows the region source, `geojson-id` when a `--geojson` is given (without `--geocode`), else `iso3`. A client that sent `--locations` + `--geojson` and relied on the default used to get a blank choropleth.
- **`qsv-pivotp` redescribes `--maintain-order` and its input** ([#4871](https://github.com/dathere/qsv/pull/4871)): output is always in first-appearance order, so `--maintain-order` is accepted only for compatibility; `.sz` input/output, `QSV_COMMENT_CHAR`, `QSV_POLARS_FLOAT_PRECISION` and `QSV_OUTPUT_BOM` are documented.
- **`qsv-pivotp` gains `--no-moarstats`** ([#4870](https://github.com/dathere/qsv/pull/4870)): with a single `--values` column, `--agg smart` now enriches the input's stats cache with `moarstats --advanced` (one extra pass over the file, reused afterwards); `--no-moarstats` skips it. The `--agg smart` description covers the new bimodality cut (0.60) and the positive-data-only ratios.
- **`qsv-pivotp` redescribes `--agg smart` and `--delimiter`** ([#4869](https://github.com/dathere/qsv/pull/4869)): high variability now means CV above 100%, skewness comes from moment skewness (G1) with Pearson as the fallback, and a single-value column gets `first` instead of `item`; the description recommends an explicit `--agg` to pin results. `--delimiter` documents `QSV_DEFAULT_DELIMITER` and the `.tsv`/`.tab`/`.ssv` extensions.
- **`qsv-joinp` redescribes `--streaming`** ([#4867](https://github.com/dathere/qsv/pull/4867)): it now writes the join result batch by batch, using less memory but more time; an `--output` file appears only once the join succeeds.
- **`qsv-joinp` and `qsv-count` drop `--low-memory`** ([#4866](https://github.com/dathere/qsv/pull/4866)), which had no effect; a client that still sends it gets an unknown-flag error.
- **`qsv-sqlp` drops `--low-memory` and redescribes `--streaming`** ([#4865](https://github.com/dathere/qsv/pull/4865)), following the `sqlp` change. `--low-memory` had no effect on Polars' streaming engine and was removed from `sqlp`, so a client that still sends it gets an unknown-flag error. `--streaming` now writes `csv`, `jsonl`, `parquet` and `arrow` results batch by batch instead of collecting them first; an `--output` file appears only once the query succeeds.

## [26.0.0] - 2026-10-19

Companion release to qsv 26.0.0, "The New Angles Release". The MCP server tracks the qsv binary version per the policy adopted in 20.0.0, and `minimum_qsv_version` is raised to 26.0.0 because the regenerated skill JSONs advertise subcommands and options that only exist in the new binary (`viz barpolar`, `ternary` and `parcoords`, `funnel --area`, `--degrees`, `--no-parcoords`, and `sqlp`'s `read_ndjson()` named options). The headline for MCP/Cowork users is **`qsv-viz`'s new chart types**: wind roses, ternary plots, parallel coordinates and funnel areas. The skill count stays at **57**. Update your qsv binary first.

### Changed
- **`qsv-sqlp` gains three `read_ndjson()` examples** for the named options it takes since the polars bump ([#4846](https://github.com/dathere/qsv/pull/4846), [#4847](https://github.com/dathere/qsv/pull/4847)): `infer_schema_length => NULL` to infer from the whole file, `schema_overrides` to type a column or read a nested object as JSON text (CSV output can't hold nested data), and `schema` with `ignore_errors` and `include_file_paths`.
- **`qsv-viz` skill regenerated for the new `funnel --area` option** ([#4842](https://github.com/dathere/qsv/pull/4842)), which draws a funnel as a funnel area sized by each stage's share of the total. A usage example was added.
- **`qsv-viz` skill regenerated for the new `ternary` subcommand** ([#4841](https://github.com/dathere/qsv/pull/4841)): a ternary plot of three parts of a whole, taken from exactly three numeric `--cols`. The `--cols`, `--series`, `--color` and `--size` descriptions cover it, and a usage example was added.
- **`qsv-viz` skill regenerated for the new `barpolar` subcommand** ([#4840](https://github.com/dathere/qsv/pull/4840)): a polar bar chart (wind rose) of `--x` categories, sized by `--y`/`--agg` or row counts. The `--series` and `--agg` descriptions cover it, the new `--degrees` option places numeric bearings at their true angle, and two usage examples were added.
- **`qsv-viz` skill regenerated for the new `parcoords` subcommand** ([#4839](https://github.com/dathere/qsv/pull/4839)): parallel coordinates across numeric `--cols`, with `--color` coloring the lines. The `--cols` and `--color` descriptions cover it, and a usage example was added. New `--no-parcoords` option turns off the matching `smart` panel, and the `--max-charts` description now says auto draws up to 65 panels.
- **`--delimiter` no longer has a default value in six tool schemas** ([#4817](https://github.com/dathere/qsv/pull/4817), [#4819](https://github.com/dathere/qsv/pull/4819)): `qsv-count`, `qsv-excel`, `qsv-jsonl`, `qsv-readstat`, `qsv-sqlp` and `qsv-template`. The skills declared `"default": ","`, which the MCP server passes into each tool's input schema, so a client or agent that fills in schema defaults sent an explicit comma that overrode a `.tsv`/`.ssv` extension or `QSV_DEFAULT_DELIMITER`. The comma is now only mentioned in the description.
- **`qsv-schema`'s `--ignore-case` description** follows the `schema` fixes ([#4830](https://github.com/dathere/qsv/pull/4830), [#4831](https://github.com/dathere/qsv/pull/4831)): String columns are checked against the enum threshold case-insensitively, and their `enum`/`const` values are written as case-insensitive patterns, so `validate` accepts the data the schema was inferred from.

## [25.0.0] - 2026-10-14

Companion release to qsv 25.0.0, "The Spatiotemporal Release". The MCP server tracks the qsv binary version per the policy adopted in 20.0.0, and `minimum_qsv_version` is raised to 25.0.0 because the regenerated skill JSONs advertise subcommands and options that only exist in the new binary (`geocode census`/`geoclient`, `sqlp`'s `read_csv()` named options and `generate_series()`/`range()`). The headline for MCP/Cowork users is **`qsv-geocode`'s two new online geocoders**: the keyless US Census Geocoder (with vintages, so you get *when* as well as *where*) and NYC's Geoclient. The skill count stays at **57**. Update your qsv binary first.

### Changed
- **`qsv-geocode` skill regenerated for the new `census`/`censusnow` subcommands** ([#4804](https://github.com/dathere/qsv/pull/4804)), which geocode US addresses and coordinates with the free, keyless US Census Geocoder and return Census GEOIDs. It now documents the `--benchmark`, `--vintage` and `--census-mode` options, and `--params` for census address columns. No key is needed; `QSV_CENSUS_GEOCODER_URL` in the MCP server's environment points it at a caching proxy.
- **`qsv-geocode` skill regenerated for the new `geoclient`/`geoclientnow` subcommands** ([#4789](https://github.com/dathere/qsv/pull/4789)), which geocode New York City locations through NYC's Geoclient API. It now documents the `--endpoint` and `--params` options. Using them against the public API requires a NYC API subscription key in `QSV_GEOCLIENT_API_KEY` in the MCP server's environment. Regenerated again for the `normalize` and `streetcode` endpoints ([#4797](https://github.com/dathere/qsv/pull/4797)).
- **`qsv-geocode` option descriptions refreshed** for the restructured USAGE ([#4799](https://github.com/dathere/qsv/pull/4799)) and the Geonames index fixes ([#4762](https://github.com/dathere/qsv/pull/4762), [#4776](https://github.com/dathere/qsv/pull/4776), [#4786](https://github.com/dathere/qsv/pull/4786)). The cache options (`--cache-dir`, `--cache-ttl`, `--no-cache`, `--prune-before`) now cover the OpenCage, Geoclient and Census caches, `--rate-limit` gives per-geocoder defaults, `--timeout` also covers index downloads, and `--languages` documents Geonames' language codes.
- **`qsv-sqlp` gains two examples** from the polars bump ([#4810](https://github.com/dathere/qsv/pull/4810)): `read_csv()` takes Polars' `scan_csv` options as named arguments (`separator => ';'`, `comment_prefix => '#'`, `has_header => false`), and `generate_series()`/`range()` generate integer columns. Its `--cache-schema` description notes that Float columns are typed Float64 ([#4752](https://github.com/dathere/qsv/issues/4752)) and unparseable dates String ([#4751](https://github.com/dathere/qsv/pull/4751)).
- **`qsv-stats`' `--cardinality-algo` and OOM-check descriptions** follow the approx-cardinality fixes ([#4806](https://github.com/dathere/qsv/pull/4806), [#4808](https://github.com/dathere/qsv/pull/4808)).
- **Corrected option descriptions** carried over from the binary's usage text: `qsv-to`'s `--all-strings` skips type inference for parquet ([#4807](https://github.com/dathere/qsv/pull/4807)), `qsv-validate`'s `--split-ragged` writes compressed inputs' split files next to them ([#4784](https://github.com/dathere/qsv/pull/4784)), `qsv-cat`'s `--group` values ([#4777](https://github.com/dathere/qsv/pull/4777), [#4782](https://github.com/dathere/qsv/pull/4782)), `qsv-viz`'s `--feature-id-key` with `--geojson auto` ([#4763](https://github.com/dathere/qsv/pull/4763)) and its moarstats enrichment ([#4750](https://github.com/dathere/qsv/pull/4750)), and `qsv-describegpt`'s TOON output, which now follows the TOON v4 spec.
- **`@modelcontextprotocol/sdk` bumped to 1.32.1** ([#4749](https://github.com/dathere/qsv/pull/4749)).

## [24.0.0] - 2026-10-15

Companion release to qsv 24.0.0, "The Evidence Act Release". The MCP server tracks the qsv binary version per the policy adopted in 20.0.0, and `minimum_qsv_version` is raised to 24.0.0 because the regenerated skill JSONs advertise a command and options that only exist in the new binary (`writestat`, and eleven new `readstat` options). The headline for MCP/Cowork users is the **`readstat` ↔ `writestat` round trip** for SAS, Stata and SPSS files, which takes the skill count to **57**. Update your qsv binary first.

### Added
- **New `qsv-writestat` skill** ([#4728](https://github.com/dathere/qsv/issues/4728)). Exposes the new `writestat` command, the inverse of `qsv-readstat`: it writes a CSV as an SPSS (`.sav`, `.por`), Stata (`.dta`) or SAS transport (`.xpt`) file, restoring variable labels, value labels and missing values from the JSON Schema data dictionary `readstat --dictionary` wrote. Categorized as `conversion`, alongside `readstat`. As its output is a binary file, a call without an `output_file` is refused with a message naming the extensions, rather than writing into the auto-created text temp file other commands use. Skill count 56 -> 57 (qsvmcp 69 -> 70 commands, full qsv 79 -> 80).

### Changed
- **`qsv-readstat` gains eleven options**, all new in the 24.0.0 binary: `--dictionary` (a JSON Schema data dictionary from the file's own metadata, which `qsv-writestat`, `qsv-validate` and `qsv-viz` read), partial reads with `--select`, `--offset`, `--limit`, `--sample` and `--seed`, user-defined missing values with `--sentinels-as`, `--sentinels-columns` and `--sentinels-embedded`, SAS format catalogs with `--sas7bcat`, and `--compress-numeric`.
- **`qsv-moarstats` describes 73 statistical measures, up from 56**: moment skewness, L-moment ratios, lag-1 autocorrelation, the Hoover index and Benford MAD under `advanced`, plus Cramér's V and OLS regression under `bivariate-stats`. Its cardinality threshold now also gates `cramersv`.
- **`qsv-stats` and `qsv-frequency` gain `--flexible`**, to read CSVs with ragged records instead of refusing them. `qsv-stats`' `everything` option now warns that mode and cardinality tracking dominates memory on large files and points to `--mode-cardinality-cap`.
- **Corrected option descriptions** carried over from the binary's usage text: `qsv-extsort`'s `memory-limit` is a byte budget for each in-memory chunk, `qsv-geocode`'s `admin1` filter returns only places inside the listed admin1s, and `qsv-joinp`'s `maintain-order` defaults to `none`. `qsv-describegpt`, `qsv-pivotp`, `qsv-validate` and `qsv-viz` descriptions are refreshed to match the binary as well.
- **The qsv binary can now print these tool definitions itself** ([#4638](https://github.com/dathere/qsv/issues/4638)): `<command> --help --format json` emits a command's definition in the same schema as the skill JSONs here, and `--export-tool-definitions <dir>` writes them for every installed command. The binary's tests assert its output is byte-identical to the committed skills.

## [23.0.1] - 2026-09-13

Companion release to qsv 23.0.1, "The Context is King Release". The MCP server tracks the qsv binary version per the policy adopted in 20.0.0, and `minimum_qsv_version` is raised to 23.0.0 because the regenerated skill JSONs advertise flags that only exist in the new binary (`--tour-steps`, `readstat`). The headline for MCP/Cowork users is the new **`qsv-readstat`** skill - SAS, Stata and SPSS files become queryable without a licence - which takes the skill count to **56**. Beyond that, this is largely a *correctness* release for the agent-facing surface: six generator defects that had been quietly shipping mangled or generic `<input>` descriptions are fixed, and `visual-data-dictionary` is caught up with 23.0.0's Census geo work, where its Stage 3 had been actively steering users away from a working map.

### Changed
- **BREAKING (tool schemas): option and positional types now come from the struct qsv deserializes its arguments into, not from prose in the description** ([#4596](https://github.com/dathere/qsv/issues/4596)). The skill generator decided whether an option was `number` or `string` by scanning its *description* for a literal `<number>` or `<int>`. The argument it actually declares never reaches that text, so the heuristic was reading the wrong thing and was wrong in both directions: exactly **1 of 761** options across the 56 skills was typed `number`, and it was a false positive - `sample --ts-interval`, whose description reads `Format: <number><unit>` and which takes `1h`. Every genuinely numeric option - `--seed`, `--bins`, `--timeout`, `--infer-len` - was advertised to agents as a string.

  Inferring from the argument placeholder instead was tried and abandoned: it cannot see the many numeric options declared `--pad <arg>`, `--chunks <arg>`, `--memory-limit <arg>`, `--batch <size>` or `--scale <f>`, so any allowlist of placeholder names is whack-a-mole that still misses every `<arg>`. The type now comes from the deserialized args struct, which is exact - `flag_timeout: u16` IS the contract, since docopt itself refuses a non-number for that field. The struct is identified by the `util::get_args` call's type annotation rather than assumed to be `struct Args`, so commands deserializing into something else (`schema`) and files declaring several `*Args` structs (`stats`) need no special case.

  **What changes for MCP clients:** **110 options** are now typed `number` instead of `string`, and `sample --ts-interval` is corrected to `string`. `type: "number"` is enforced strictly - the executor requires `typeof value === "number"` - so those options now require `30` and reject `"30"`, exactly inverting what they accepted before. `"30"` did work end-to-end previously, since it is passed through to the CLI and parsed there; what changes is that the advertised schema now tells the truth, an agent sending a bare `30` is no longer turned away, and non-numeric junk is caught at the MCP boundary instead of surfacing later as a qsv usage error. Agents that construct arguments from the tool schema need no change; anything hardcoding stringified numbers for these options does.

  Their **defaults are retyped to match**: **74** options carried a default, and a `number` option advertising `"default": "32"` is a self-contradictory schema, since the tool definition copies an option's default straight into the published contract - a client applying the advertised default would send the one form that is now rejected. Numeric defaults are therefore emitted as JSON numbers. Note that nine of them are `0` (`--max-charts`, `--pad`, `--insert`, `--mode-cardinality-cap`, `--lmt-threshold`, `--cache-schema`, `--bivariate-batch`, `--start`, `--heatmap-density`), which is falsy: the schema builder now tests `!== undefined` rather than truthiness so those survive, and `QsvSkillOption.default` widens to `string | number`. A default that does not parse as a number keeps its raw text rather than failing generation; no such case exists today.

  Positionals had the identical defect and are fixed the same way, which also settles a disagreement between two spellings of the same argument: `select <selection>` was typed `regex` purely because its description mentions selecting "by regex", while `fill <selection>` was a `string`. Both are `string` now. `file` and `regex` remain name-based, since nothing in the struct distinguishes a path or a pattern from any other `String`.

  An option whose struct field cannot be resolved is now a hard generation error rather than a silent `string`, so a future rename fails the build instead of quietly un-typing every option in that command.

### Added
- **New `qsv-readstat` skill** ([#4542](https://github.com/dathere/qsv/issues/4542)). Exposes the new `readstat` command, which converts SAS (`.sas7bdat`, `.xpt`), Stata (`.dta`) and SPSS (`.sav`, `.zsav`, `.por`) files to CSV and can dump their variable metadata - variable labels, value labels, missing-value codes - with `--metadata`. Categorized as `conversion`, alongside `to`/`excel`/`json`/`jsonl`. This is the first skill that lets an agent read the binary formats statistical agencies and research archives publish in, which is also the half of the FAIRification story the metadata dump serves. Skill count 55 -> 56.

### Changed
- **`visual-data-dictionary`: Stage 3c now asks `qsv viz --check-geojson-key` instead of scoring the join itself.** The region-key half of the feature-id discovery script was a Python reimplementation of `viz.rs`'s `RegionMatcher::from_features` + `match_region_code` - raw feature ids, ASCII-only numeric widths and case folding, ambiguous folds dropped - kept in parity with the Rust by hand and by comment. That parity could only rot, and rotting in the generous direction advertises a join the user will not get. The new `--check-geojson-key` mode does the scoring inside qsv, beside the matcher, so the compiler keeps it honest; the skill now runs one command and takes its ranking. The `joins()` scorer, the distinct-region-values temp file and its `mktemp`/`trap` plumbing are gone (about 60 lines). The script that remains is scoped to the **point-in-polygon** path, where there is no join to test and the question is which property makes a readable label - a judgement about the boundary file alone. That script now mirrors exactly one rule from `viz` - `build_pip_features` skips features lacking Polygon/MultiPolygon geometry, so it ranks over those only; previously it ranked over every raw feature, which reported a key as non-unique whenever a skipped point duplicated it and then declared the file unkeyable. A single geometry check is a far smaller parity surface than the match tiers it replaced, but it is not zero.
- **`visual-data-dictionary` catches up with 23.0.0's geo work, and Stage 3 no longer talks users out of a working map.** The skill was last touched at [#4529](https://github.com/dathere/qsv/pull/4529) while `viz` kept moving, and Stage 3a had gone from incomplete to **actively wrong**: it described `viz smart`'s region binning as point-in-polygon only ("Without a coordinate pair there is nothing to bin") and instructed the agent to *tell the user the GeoJSON will have no effect*. Since [#4394](https://github.com/dathere/qsv/issues/4394)/[#4397](https://github.com/dathere/qsv/issues/4397)/[#4417](https://github.com/dathere/qsv/issues/4417) a region **key or name** column maps with no coordinates at all, so that advice steered users off the feature on exactly the datasets it was built for. Stage 3a now probes for both paths and only declares a dead end when neither exists. Stage 3b gains the fourth `--geojson` source form - `auto`/`census`, which fetches county/ZCTA/tract/place boundaries from Census TIGERweb, sets `--feature-id-key` to `properties.GEOID` itself and makes Stage 3c unnecessary - and 3c's "same three source forms" claim is corrected to cover file sources only. Four follow-on corrections from review (roborev 4672): Stage 4 no longer welds `--feature-id-key` to `--geojson` in one `${GEOJSON:+...}` expansion - with Stage 3c skipped that passed an EMPTY `--feature-id-key`, and since mere presence of the flag in argv counts as explicit, it suppressed the auto-resolved `properties.GEOID` and failed validation; Stage 3a now reads the dictionary's `geo.*` concepts as the authoritative region-column check (a header regex cannot spell `tract`, `zcta`, `municipality` or `iso3`, and `viz smart` itself selects the region column from concepts, not headers); Stage 3c warns that "meaningful to a human" is the point-in-polygon rule only - on the region-key path the feature id must JOIN the CSV's region values, with labels going to `--feature-name-key`; and the `--denominator census` suggestion is scoped to county/state maps, which are the only two geographies `DenominatorGeography` has, and notes the fetch hard-errors without `QSV_CENSUS_API_KEY`.
- **`visual-data-dictionary`: the hand-edited key table gains `x-qsv.unit`, and the tour panel cap is no longer hardcoded 6** ([#4525](https://github.com/dathere/qsv/issues/4525), [#4389](https://github.com/dathere/qsv/issues/4389)). "Six keys" is now seven: `x-qsv.unit` takes a curated UCUM code, is matched **byte-exactly** (UCUM is case-sensitive - `Cel`, not `cel`), silently vanishes when off-table, and is cleared by the guardrail when a measure is downgraded. `panel_order`'s cap was documented as 6 in two places; it is now the `--tour-steps` budget, default 8. The `x-qsv.denominator` row documents its `level` sub-key - with the warning NOT to add a `geo_level` key to the measure column, since describegpt copies it and a second copy is free to drift - plus the two rejections added since: a `level` naming a different geography than the region key ([#4526](https://github.com/dathere/qsv/issues/4526)) and a denominator constant across every region ([#4547](https://github.com/dathere/qsv/issues/4547)).
- **`qsv-viz` skill regenerated for `--tour-steps`, which replaces `--no-tour`** ([#4389](https://github.com/dathere/qsv/issues/4389)). The guided tour's panel budget is now a flag rather than a hardcoded constant: `viz smart --tour-steps <n>` sets how many chart panels the tour spotlights (default 8), and `--tour-steps 0` suppresses the tour - and its new first-visit hint beacons - entirely. **The `--no-tour` flag it replaces is gone**, but nothing needs migrating: that flag only ever existed in this same unreleased cycle (the entry below describes its introduction), so no published skill JSON shipped with it. Worth knowing when an agent picks a value: `<n>` budgets the per-panel spotlights only, not the whole walk (the introduction, Data Dictionary chapter, data viewer chapter and conclusion are always included), a dictionary's `x-qsv.tour.panel_order` is capped by the same number, and an explicitly-passed budget is a HARD cap while the default is soft - a page that would otherwise spotlight no frequency distribution gains one extra step rather than losing an overview panel. Skill count unchanged at 56.
- **`visual-data-dictionary`'s description no longer calls the artifact a "Visual Data Dictionary"** ([#4530](https://github.com/dathere/qsv/pull/4530)). That PR established the distinction and purged the phrase from the gallery: the RENDERING is a **Data Schematic**, while the INPUT stays a **Data Dictionary**. The skill's frontmatter was the last live prose carrier of the old name anywhere in the repo (the only other hits are immutable changelog history and a `gen_gallery.py` comment explaining why the published anchor ids still contain it), and it led with the wrong name before correcting itself in parentheses one clause later. Now reads "Build a Data Schematic with its Data Dictionary beside it", which is what the skill actually produces. The phrase is deliberately KEPT in the "use when the user asks for…" clause — that half of the description is invocation-matching text, and users do say "visual data dictionary", so the skill must still match it. The skill's directory, its `/visual-data-dictionary` command name and `edit_dictionary.py` are all unchanged: those are stable identifiers, the category #4530 deliberately preserved (its four `fig-…-visual-data-dictionary` anchor ids and six `*-visual-datadic.webp` screenshots), and `edit_dictionary.py` in particular edits the Data Dictionary — renaming it would make it less accurate, not more.
- **`visual-data-dictionary` learns the region-level concepts and the derived `x-qsv.denominator`** ([#4523](https://github.com/dathere/qsv/issues/4523)). `describegpt` now emits two new `CONCEPT_VOCAB` tokens — `measure.population` and `measure.area`, for a value that describes the REGION a sibling geo column names rather than the row — and DERIVES a per-field `x-qsv.denominator` from the population one, which `viz smart` has read since [#4394](https://github.com/dathere/qsv/issues/4394) but nothing ever wrote. Tagging one column `measure.population` beside a region column is now the whole user-facing cost of a **per-capita rate map**; previously it needed a hand-edited sidecar or a `--denominator census` network fetch of a number the file already carried. `edit_dictionary.py`'s `CONCEPT_VOCAB` mirror gains both tokens — without which the TUI flags a correctly-tagged population column as vocabulary drift and its concept picker cannot offer the token that unlocks the map. The skill's "two dictionary hints that unlock extra panels" becomes three (and the third is the first qsv derives rather than the LLM proposing), the Stage 2 verification heredoc reports derived denominators alongside gauges, and `x-qsv.denominator` — undocumented in this skill until now — joins the hand-edited-keys table and the Guardrails exception list as the sixth TUI-less key.
- **`visual-data-dictionary` documents the region-level aggregation exception** ([#4528](https://github.com/dathere/qsv/issues/4528)). A column whose value describes the REGION rather than the row repeats identically on every row of that region, and `viz smart` used to sum it — a 12x "Total Population" KPI, and a `Population by County` bar reading 3,778,176 for a county of 314,848. It now collapses such a column to one value per owning region before aggregating, and omits its KPI tile when regions repeat. Two skill corrections follow: the `x-qsv.aggregation` note claimed an explicit aggregation overrides qsv "in both directions", which now has exactly one exception worth naming — the region-level collapse outranks it, so writing `aggregation: sum` on a population column does *not* restore a row-wise total (#4401's precedence is about what a measure MEANS; this is about the data's SHAPE). Stage 5 gains the matching reporting note, since a deliberately absent KPI tile otherwise reads as a regression. `edit_dictionary.py`'s `honored_agg` docstring gains a caveat: it still mirrors viz's read gate faithfully, but for a region-level column the gate is no longer the last word, and the TUI can see neither the row count nor the data. The Stage 5 note deliberately does NOT promise a grouped bar for such a column: `viz smart` draws at most one measure-by-dimension panel, gated on an eta-squared threshold, so a region-level column frequently has none — the reporter is told to check what rendered rather than assume.
- **`visual-data-dictionary` gains an optional Stage 6 — Tour refinement (browser)** ([#4389](https://github.com/dathere/qsv/issues/4389)). Stage 2 now asks who the guided Tour is for and passes `--tour-audience` (default "Explain like I'm 10") to `describegpt`, which writes a dataset-level `x-qsv.tour` narration into the dictionary in that register. The new Stage 6 closes the loop the LLM cannot: using whatever browser-automation MCP is available (Playwright MCP, claude-in-chrome, … — the stage is tool-agnostic, specified by selector/anchor), it replays the Tour, judges each narration against what actually rendered, and refines the schema's tour block — the only pass that may set `@kind` panel tokens and `panel_order`, since it can see which panels were drawn. `x-qsv.tour` joins the hand-edited-keys table as the fifth TUI-less key (with its load-bearing rules: `version` stays the integer `1`, `language` stays BCP-47, plain text only), the Guardrails exception list is extended to match, and the Stage 2/5 verification heredocs check for the tour block and the rendered `qsv-tour-config`/`qsv-dict-tour` anchors.
- **`qsv-viz` and `qsv-describegpt` skills regenerated for the new `--tour-audience` flags** ([#4389](https://github.com/dathere/qsv/issues/4389)). `describegpt --tour-audience <text>` has the LLM also write the `x-qsv.tour` guided-tour narration (prose only — the version/audience/language/provenance envelope is built by qsv) into the JSONSchema dictionary; `viz smart --tour-audience` forwards it on a fresh `--dictionary infer` (defaulting to "Explain like I'm 10"), so every freshly inferred Data Schematic dictionary now carries a tour. Skill count unchanged at 55.
- **`qsv-viz` skill regenerated for the new guided Tour** ([#4389](https://github.com/dathere/qsv/issues/4389)). `viz smart` HTML dashboards now ship a guided tour (vendored driver.js) that auto-starts on a reader's first visit and walks the Data Dictionary drawer, the data viewer and the summary panels with context-sensitive explanations of why each chart was chosen; `--tour-steps 0` suppresses it. The narration can be refined via a dictionary's dataset-level `x-qsv.tour` object (`overrides` by step id, `panels` by raw field name or `@kind` token, `panel_order` for spotlight selection) — the contract an agent (or a future `--tour-audience` LLM pass) writes into `<stem>.schema.json`. Skill count unchanged at 55.
- **`qsv-viz` skill regenerated for the new `x-qsv.aggregation` dictionary hint** ([#4401](https://github.com/dathere/qsv/issues/4401)). A fourth optional per-field KPI hint declares how a numeric measure combines across a group — `sum` or `mean`. Use `mean` for anything per-unit or per-record (a unit price, a rating, a temperature, a duration), `sum` only for a quantity each row contributes. Without it `viz smart` falls back to a heuristic over the column NAME, which is lexical and therefore English-first; the hint is the language-neutral signal and overrides that heuristic in **both** directions. `--dictionary infer` emits it for numeric measures, and `describegpt` keeps a proposed value only when the column is a numeric measure (the same propose-then-verify discipline as `gauge_range` and `currency`). Skill count unchanged at 55; `qsv-describegpt` needed no regeneration (its USAGE text did not change — the new instruction lives in the prompt file).
- **`visual-data-dictionary` skill documents `x-qsv.aggregation`** in its hand-editable hint table, alongside `gauge_range`, `target` and `currency`.
- **`visual-data-dictionary`'s fine-tune TUI can now set `x-qsv.aggregation`** ([#4407](https://github.com/dathere/qsv/issues/4407)). `edit_dictionary.py` gains a fifth editable field, bound to `a`: a `sum`/`mean`/clear picker (the entire vocabulary qsv accepts — `Agg::Min`/`Max` have no KPI headline form), with clearing removing the key rather than blanking it. The route preview and `--summary` grew an `AGG` column and now honor an explicit aggregation, but only on a route that already resolves to `Measure`, mirroring `derive_semantics`. An aggregation on a column that does not route to a measure is flagged `!`, since `viz` drops it on read — an approximate check, as the preview cannot see `qsv_type`, but it catches the common case. `x-qsv.aggregation` accordingly moves out of the hand-edited-in-JSON table, which is back to four keys (`gauge_range`, `target`, `currency`, `relationships`); the "three keys" prose and the Guardrails exception list, both stale since those rows were added, are corrected.
- **`visual-data-dictionary` frames Stage 2.5 as the reproducibility step, not just a polish pass** ([#4407](https://github.com/dathere/qsv/issues/4407)). Re-inferring a dictionary over the same data can return different `role`/`concept` assignments, and `role` decides panel selection — so an inferred sidecar is a draft, and the reviewed-and-kept copy is what makes a later render reproducible. Declining the fine-tune is still fine; the skill now says out loud what that leaves you with.

### Fixed
- **A second self-referential copy of the elicitation-exemption set, in `mcp-app.test.ts`** (roborev 4690). The same defect as the `elicitation.test.ts` one, in a test whose stated subject is that `qsv_browse_directory` is exempt: it declared a local six-entry `Set` under the comment "Mirror the server's exempt tools set" and then asserted that Set contained `qsv_browse_directory`, which it had just inserted - so it confirmed the copy against itself, and the copy had already drifted out of `qsv_setup`. It now reads the production `ELICITATION_EXEMPT_TOOLS`. The assertion is worth keeping separately from the elicitation-test coverage because the reason differs: `browse_directory` is the MCP Apps directory picker, so prompting for a working directory before the user may browse for one is circular. Mutation-verified: removing `qsv_browse_directory` from the production set now fails this test.
- **The `ELICITATION_EXEMPT_TOOLS` test could not fail.** It declared its own `Set` of five tool names and then asserted that Set contained the names it had just put in - self-referential, and true regardless of what the server does. It was also stale: production exempts **seven** tools, and the copy had drifted out of `qsv_setup` and `qsv_browse_directory`, so the two tools most likely to be wrongly prompted were the two it did not check. The set moves from a `private static` on `QsvMcpServer` to `tool-constants.ts` and is now imported by both the server and the test. A size assertion is included deliberately, so exempting a new tool - which means that tool no longer prompts for a working directory - requires a decision here rather than passing silently. Mutation-verified: dropping `qsv_browse_directory` from the set, and wrongly exempting `qsv_stats`, each fail the suite; the old version detected neither.
- **`elicitation.test.ts` re-implemented three `WorkingDirManager` methods, and two of its tests asserted a capability gate production does not have.** The file carried its own `discoverDirectories`, `buildDirectorySuggestions` and `elicitWorkingDirectory`, under a note that they "must be kept in sync with the server implementation. If these tests diverge from production, bugs may go undetected." They had diverged, and the note was right about the consequence. Production's gate is `if (capabilities && !capabilities.elicitation)`; the copy checked `!capabilities?.elicitation?.form`. So the copy claimed that a client sending **no** capabilities short-circuits to the suggestion text (production asks anyway, and turns the resulting throw into that text) and that `elicitation: { form: false }` short-circuits too (production treats any truthy `elicitation` as support - deliberately, since some clients advertise the key with no details). Both premises were fictional; they are replaced by three tests pinning the real three-way split. The copy's `discoverDirectories` also hardcoded `~/Downloads`, `~/Documents`, `~/Desktop` and `~`, where production reads the filesystem provider's allowed-directory list - those four are still that list's DEFAULT (`config.ts` `allowedDirs`), so the suggestions users see did not change, but the list is overridable via `QSV_MCP_ALLOWED_DIRS` and the copy could not see an override. The tests now construct a real `WorkingDirManager` with doubles typed `Pick<Server, ...>` / `Pick<FilesystemResourceProvider, ...>`, so a changed collaborator signature is a compile error rather than a silently-satisfied fake. Coverage went 13 tests -> 18: eleven transferred unchanged, two gate tests became three, and five are new on `discoverDirectories`/`buildDirectorySuggestions`, which previously were only ever exercised through the copy. Verified non-tautological by mutating production four ways - removing the capability gate, replacing the `basename` label, dropping the `custom_path` override, removing path dedup - each of which fails the suite and none of which the copy could have noticed. The copy predated the extraction of `WorkingDirManager` from `mcp-server.ts`, which calls `main()` at module scope and genuinely cannot be imported; the manager is an ordinary exported class, so that justification no longer applied.
- **`tool-filtering.test.ts` drove a simulation of the tool filter, not the filter.** Its local `filterCommands` carried the comment "Simulates the tool filtering logic from mcp-server.ts" - and a simulation can keep agreeing with itself while production drifts, which is the one regression these tests exist to catch. The filter is now `filterAvailableCommands` in `tool-constants.ts`, called by `mcp-server.ts`'s deferred-loading path and imported by the test. Verified non-tautological by mutation: inverting the helper's `undefined` fallback fails the suite, which the copy could not have noticed. The extraction is behaviour-neutral on purpose - production consumes only the surviving command list, so that is all the helper returns and the test derives the skipped complement itself, rather than widening the production signature (or adding a log line) for the tests' benefit. The falsiness check became `=== undefined`, which is equivalent here and better: `availableCommands` is typed `string[] | undefined`, and an EMPTY array is a real answer ("no commands available") that must filter everything out rather than fall back to all.
- **A second, staler test mirror of the core-tool set** (roborev 4686). Centralising `CORE_TOOLS` fixed the copy in `deferred-loading.test.ts` but left one in `mcp-server.test.ts`, carrying the comment "not importable since the class is not exported" — true of the server class, not of the constant. It listed **10** entries, omitted `qsv_browse_directory`, and asserted `length === 10`, so it pinned a set that disagreed with production and would have kept passing while the real one changed. Now imported, with the two numbers separated because they answer different questions: `CORE_TOOLS.length` is how many core tools are CONFIGURED (11), `coreToolCount(false)` how many a session without MCP Apps EXPOSES (10). Mutation-verified both ways — removing `qsv_browse_directory` from `CORE_TOOLS` now fails to COMPILE (`TS2367`, no overlap with `APP_ONLY_CORE_TOOL`), so the type system rejects the stale mirror's exact shape, and making `coreToolCount` ignore its flag fails two tests. Also removed a shadowing bug the previous commit introduced: a local `const coreToolCount = CORE_TOOLS.length` inside the token-reduction test masked the imported function of the same name; it now calls `coreToolCount(false)`, which is the number that actually determines the token cost. Remaining mirrors of production logic in `tests/` — `tool-filtering.test.ts`'s `filterCommands` and `elicitation.test.ts`'s three re-implemented helpers — are the same anti-pattern and are NOT touched here; they are reported rather than folded in silently.
- **A third usage-example count, and a regression test that tested nothing** (roborev 4685). Correcting the statistics block and the footer to 262 usage examples left the overview bullet at line 32 still saying 221 — the SAME derived-views mistake, one round after writing a changelog paragraph about it. Fixed, and a sweep confirms it was the last one. Separately, the test added for the derived core-tool count was tautological: it copied `CORE_TOOLS`, re-declared `APP_ONLY_CORE_TOOL` and reimplemented the counting expression locally, so it asserted arithmetic about its own copy and would have passed unchanged if the server regressed to a hardcoded literal. The root cause is structural — `mcp-server.ts` calls `main()` at module scope, so importing it starts a server, which is why `tests/` had accumulated hand-maintained mirrors (`tool-filtering.test.ts` still opens with "Simulates the tool filtering logic from mcp-server.ts"). `CORE_TOOLS`, `APP_ONLY_CORE_TOOL` and `coreToolCount()` now live in `tool-constants.ts`, a pure importable module; `mcp-server.ts` imports them, the test imports the same production symbols, and the test file's duplicated array is deleted. Proven non-tautological by mutation: hardcoding `coreToolCount` to 10 makes the suite fail with "with MCP Apps the core set is 11", where the previous version stayed green.
- **The skill-count correction was only half applied** (roborev 4683). Bumping the three "55" headings to 56 left the category table beneath them summing to **55**, so the file contradicted itself — and the table was independently wrong in ways a count bump could never fix: it listed `luau`, which has no skill JSON at all, and omitted **`viz` and `readstat`**, the two headline commands of this very release. `conversion` was also undercounted at 6. The table is now REGENERATED from the committed JSONs (every one carries a `category`), so its rows, counts and membership match `qsv/qsv-*.json` exactly and each row's number equals the skills listed in it. The derived statistics beneath it were stale too and came from the generator's own tally: usage examples 221 -> **262**, options 658 -> **760**, arguments 98 -> **97**. `GEMINI.md` and `docs/guides/GEMINI_CLI.md` still advertised 55 (one as "55+") and are now 56. The lesson this repeats: a count has DERIVED VIEWS — a table, a tree tail, a statistics block, sibling guides — and fixing the headline number while hand-trusting the views is how a file ends up disagreeing with itself. Regenerate every view, and grep the whole tree rather than the files a finding happens to name.
- **The core-tool count in the mode logs was a literal, so it undercounted app-capable clients** (roborev 4684). `qsv_browse_directory` is the one `CORE_TOOLS` entry gated on MCP Apps — which are ON by default (`QSV_MCP_ENABLE_APPS`) and gated only on client support — so a normal app-capable session registers 11 core tools and 24 at startup while the freshly-corrected logs still said 10 and 23. That is the same log-vs-reality mismatch the previous fix existed to remove, reintroduced one release-note earlier in the very case its comment described. The count is now DERIVED by filtering `CORE_TOOLS` against the identical `config.enableMcpApps && clientSupportsApps()` guard the conditional registration uses, so the two cannot disagree by construction; the messages also say "up to", because `index`, `stats` and the common commands are each filtered against what the qsv binary actually supports, and they name the startup total. Pinned by a new test asserting 10/23 without MCP Apps and 11/24 with, so the literal cannot creep back.
- **`mcp-server.ts` and `config.ts` claimed NINE core tools in six places.** Two of them were runtime log lines, so a server operator was told "Using 9 core tools only" on every start. The number predates the promotion of `index` and `stats` into the core set and matched nothing afterwards — not the 10 tools that register unconditionally, and not `CORE_TOOLS`' 11 entries. Established by MEASUREMENT rather than by counting `tools.push` sites: driving a real server over stdio with `tools/list` returns exactly **10** under `QSV_MCP_EXPOSE_ALL_TOOLS=false` (`qsv_command`, `qsv_config`, `qsv_get_working_dir`, `qsv_index`, `qsv_list_files`, `qsv_log`, `qsv_search_tools`, `qsv_set_working_dir`, `qsv_stats`, `qsv_to_parquet`) and **23** by default. All six sites now say 10, the deferred-mode log names the 13 common commands it also registers, and the mode comment records why `CORE_TOOLS` holds 11 — `qsv_browse_directory` is registered on top of the ten only when MCP Apps are available. The same measurement independently confirmed `README-MCP.md`'s "23 tools at startup (10 core + 13 commonly-used commands)", which had looked wrong for the same reason and was correctly left alone.
- **Stale generated-skill counts in the MCP docs** (roborev 4673). `README.md` still advertised **55** auto-generated skill definitions in three places (the feature list, the "Generated Skills" heading and the project tree) and closed its tree with `... (52 more)`, all carried over from 22.0.1; the directory holds **56**, and with three files shown by name the tail is **53**. `README-MCP.md`'s deferred-loading note also still said the remaining **32** tools load on demand. That number was never just stale arithmetic — it is 56 command skills minus the 13 pre-registered common commands minus `index` and `stats`, which `mcp-server.ts` promotes into the core set, so the correct figure is **41**. The note now says so explicitly, and scopes itself to COMMAND tools, because the previous wording read as if it counted every deferred MCP tool. Counts were measured (`ls qsv/qsv-*.json`, `CORE_TOOLS`/`COMMON_COMMANDS` in source, both pinned by `deferred-loading.test.ts`) rather than incremented. The neighbouring "23 tools at startup (10 core + 13 commonly-used commands; +1 app-only tool when MCP Apps available)" was checked at the same time and is CORRECT: exactly ten tools register unconditionally, and `qsv_browse_directory` — the eleventh entry in `CORE_TOOLS` — is gated on MCP Apps, which is what the "+1" already accounts for.
- **`visual-data-dictionary`: Stage 3a's probe contradicted its own prose** (roborev 4678). The narrative above the probe was corrected earlier in this release to say that city/town/municipality columns need a geocode-enabled **BUILD** and that `viz smart` never needs the `--geocode` **FLAG** — but the executable probe below it still carried `# need --geocode` on its `CITY` set and printed `# --geocode only`, and the stage's closing condition still recognised a city column only on the `--geojson auto` path, contradicting the documented DIRECT route where a custom GeoJSON keyed by those very names joins with no aliases at all. Fixed all three. The printed caveat also moved off the empty case, where it never applied: the probe reads the data dictionary, so an empty city list means nothing is tagged `geo.city` — it says nothing about the build. It now fires only when city columns are actually found, which is the one time it is actionable.
- **`qsv-join`'s `<columns1>` description is no longer a mangled fragment** ([#4583](https://github.com/dathere/qsv/issues/4583)). `join`'s USAGE declares two positionals on one line - `<columns1> & <columns2> are the columns to join on for each input.` - and the extractor read only the first name, handing `<columns1>` the remainder verbatim (`"& <columns2> are the columns to join on for each input."`, a description opening with `&` and naming the wrong argument) while `<columns2>` silently fell through to the generic. Declaration lines are now parsed for *all* the names they declare. The shared text describes the PAIR, so it cannot be split between them and names neither individually - it is dropped, and both arguments take the generic `"Column selection for the first/second input. See 'qsv select --help' for the selection syntax."` That is symmetric, and strictly more informative than the fragment: it carries the select-syntax pointer the shared line lacks. Assigning the shared text to both was the other option and was rejected - it would have left the two arguments with identical descriptions that distinguish neither, and dropped `<columns2>`'s existing pointer.
- **`qsv-sqlp`'s `<input>` and `<sql>` descriptions now come from USAGE instead of the generic fallback** ([#4583](https://github.com/dathere/qsv/issues/4583)). The extractor keyed positional lookups on the `<angle>` spelling, and `sqlp` is the one command that documents its positionals with **bare** names in its `sqlp arguments:` block - so both descriptions were discarded despite existing, and `<input>` shipped as the bare `"Input CSV file."` Bare names are now honored, but ONLY inside a `<command> arguments:` block and only in the `name<2+ spaces>description` shape, which is what keeps the explanatory paragraphs that share those blocks out (`join`'s block alone contributes four prose shapes, all covered by regression tests). They are keyed under `<name>`, so every lookup site - including the per-command overrides above - is unchanged, and USAGE-extracted text keeps winning over an override. `<input>` gains the directory / `.infile-list` / snappy-decompression / `SKIP_INPUT` / `pschema.json` behaviors (803 chars, in-band with the 29 descriptions already >=800); `<sql>` gains `_t_N` table naming, `.sql` script files and `--` comments. Nothing enforced the `<angle>` convention, so the next USAGE author writing a bare name would have hit the same silent drop.
- **The skill generator no longer hardcodes "Input CSV file" onto commands that do not take CSV** ([#4581](https://github.com/dathere/qsv/issues/4581)). The generic positional fallback added in [#4488](https://github.com/dathere/qsv/issues/4488) described every optional `<input>` as "Input CSV file. If not specified, reads from stdin.", which landed verbatim in 31 of the 56 skill JSONs - including ones where both halves are wrong. `qsv-readstat` was the worst case: `readstat` takes a **binary** statistical-package file identified by its extension and rejects stdin outright, so an agent following the contract would pipe CSV into it and always fail. `qsv-json` and `qsv-jsonl` advertised CSV for JSON and JSONL input, and `qsv-blake3` advertised CSV for a command that hashes any file type and accepts several paths at once (a plurality the JSON schema has no way to express, so it has to be said in the description). `qsv-extsort`/`qsv-extdedup` were merely incomplete - their LINE MODE (no `--select`) works on any text file. Fixed generator-side with a per-command override consulted between the USAGE-extracted description and the generic fallback, so precedence is USAGE > per-command > generic. Deliberately **not** fixed by editing USAGE strings or by making `<input>` required: `readstat`'s docopt usage is `[<input>]` on purpose so the command can emit its own actionable error rather than docopt's generic one, and its `"required": false` is correct and unchanged. 6 skill JSONs regenerated; skill count unchanged at 56. Guarded by two unit tests, one of which asserts every override key names a command that is actually generated - a typo'd key would otherwise compile, pass, and silently ship the wrong generic text.
- **The skill generator no longer emits empty flag/argument descriptions** ([#4488](https://github.com/dathere/qsv/issues/4488)). 65 entries across 41 of the 55 skill JSONs carried `"description": ""`, so an MCP agent saw a name with no explanation of what it does. Four independent causes, all in `src/mcp_skills_gen.rs`: (1) when a flag plus its argument is too wide for the description column, qsv's USAGE convention wraps the description onto the following lines — the parser gated everything on an inline two-space separator, so those declarations were skipped entirely (`viz --denominator-unit`, `--geocode-admin1`, `--geocode-country`; `moarstats --bivariate-stats`, `--cardinality-threshold`, `--join-inputs`, `--join-keys`, `--join-type`). The new branch uses **indentation** to decide where a wrapped description ends, so a section header sitting at the flag column is not swallowed; (2) the `--flag=<value>` docopt spelling was keyed on the whole token while every lookup used the bare `--flag` (`datefmt --formatstr`/`--input-tz`/`--output-tz`/`--default-tz`, `geocode --formatstr`) — flag tokens are now normalized to their bare form; (3) qsv-docopt parses the ASCII separator rules in `validate`'s USAGE prose as long options, so `qsv-validate.json` advertised two flags made entirely of dashes — non-flag long atoms are now dropped; (4) positional arguments (`<input>`, `<output>`, `<columns1>`, `<sql>`, …) are described in USAGE prose rather than in an extractable `<name>  description` line, so there was no text to extract — the 12 well-known positional names now fall back to a generic description, phrased per whether the argument is required (a required `<input>` does not claim it reads from stdin). Skill count unchanged at 55. Guarded by 14 unit tests over the USAGE parser plus `tests/test_mcp_skills.rs`, which asserts that no committed skill JSON has an empty description or a malformed flag.
- **`qsv-datefmt`'s `--formatstr` description no longer repeats itself.** Its USAGE text carried a duplicated sentence ("The date format to use for the datefmt operation. The date format to use. For formats, see …"); harmless while the description was empty, but newly visible once the parser started extracting it. Also corrects `qsv datefmt --help`.
- **Two stale skill descriptions refreshed.** `qsv-geocode`'s `<index-file>` and `qsv-moarstats`'s `--pct-thresholds` had drifted from their USAGE text — their source USAGE was edited without regenerating the skills.

## [22.0.1] - 2026-08-08

Companion release to qsv 22.0.1, "The Data Schematic Release". The MCP server tracks the qsv binary version per the policy adopted in 20.0.0. The headline for MCP/Cowork users is **`qsv-viz` joining the skill set as skill #55**, making Plotly charting and `viz smart` Data Schematics reachable from agent workflows for the first time. The minimum qsv binary is raised to 22.0.1, so update your qsv binary first. Note that `qsvmcp` is now a leaner build: it drops the `get` command, cloud sources, and the webdriver-backed static-export path — none of which were reachable over MCP.

### Removed
- **`qsvmcp` no longer ships the `get` command or cloud sources.** `get` and `get_cloud` were both dropped from the `qsvmcp` Cargo feature (removing only `get` would be a no-op — `get_cloud = ["get", ...]` re-enables it). MCP callers lose `qsv get`, `dc:` cache-prefix inputs, and `s3://`/`gs://`/`az://` sources; HTTP/HTTPS, `dathere://` and `ckan://` still work, and compressed-source auto-decompression is unaffected (those codecs come from `feature_capable`). `get` was never exposed as an MCP skill, so no skill JSON changes and the count stays at 55. Driven by Windows build time: `get_cloud` enables `object_store`'s aws/azure/gcp backends, the biggest resolved-feature difference between the qsvmcp and qsv builds.

### Changed
- **Minimum qsv version raised to 22.0.1** — single-sourced in `manifest.json` (`_meta.com.dathere.qsv.minimum_qsv_version`); `src/config.ts` and `scripts/cowork-setup.cjs` read it dynamically at runtime. Required because the regenerated skills advertise 22.0.1-only flags (`qsv-moarstats`'s `--bivariate-batch`, `qsv-extdedup`'s corrected `--memory-limit` default). No 22.0.0 binary was ever published, so anyone already on 22.x satisfies the new floor.
- **Skill JSONs regenerated from qsv 22.0.1 USAGE text.** Skill count unchanged at 55. Materially updated skills:
  - **`qsv-viz`** — flag descriptions (`--dict-info`, `--grid-cols`, `--language`, `--max-charts`, `--preview-threshold`, `--smarter`, `--dataset-pid`) reworded for the "Data Schematic" branding of the `viz smart` artifact.
  - **`qsv-moarstats`** — new `--bivariate-batch <n>` flag, which bounds `--bivariate` peak memory (previously `O(columns²)`) ([#4365](https://github.com/dathere/qsv/pull/4365)).
  - **`qsv-extdedup`** — `--memory-limit` default corrected to 100 MB; the docopt `[default: 10]` had made the documented 10%-of-RAM default dead code ([#4358](https://github.com/dathere/qsv/pull/4358)).
  - **`qsv-describegpt`** — `--infer-content-type` description refined.
  - All other skill JSONs carry a version-stamp bump to 22.0.1.
- **MCP command counts corrected in `README-MCP.md`** — `qsvmcp` exposes **68** commands and the full `qsv` binary **78**. Resolved by evaluating each `#[cfg]` on the `Command` enum in `src/main.rs` (79 variants) against the transitively-resolved feature sets: `all_features` enables all but `py` → **78**; `qsvmcp` additionally excludes `apply`, `clipboard`, `color`, `fetch`, `fetchpost`, `foreach`, `get`, `lens`, `luau`, `prompt` → **68**. The previously documented 69 was correct when written but went stale one commit later, when `get`/`get_cloud` were dropped from the `qsvmcp` feature. Also corrected in `manifest.json`'s `_meta` features array (which ships inside both the `.mcpb` and the `.plugin`, and still advertised "75 CLI commands") and in the four further occurrences in `docs/desktop/README-MCPB.md`. The skill-based command count is a separate, smaller number and remains 55.
- **`README-MCP.md` corrected to reflect that `qsvmcp` no longer ships `get` or cloud sources.** The "Features included" line still advertised disk-cache `get` including cloud sources; `get` is now listed among the excluded commands and a **Source limitations** note spells out that `dc:` cache-prefix inputs and `s3://`/`gs://`/`az://` are unavailable, while HTTP/HTTPS, `dathere://`, `ckan://` and auto-decompression still work.
- **`qsvmcp` now builds with plain `viz` instead of `viz_static`.** No functional change for MCP callers: `tool-handlers.ts` already rejects a non-HTML `--output` (`.png/.svg/.pdf/.jpeg/.webp`) *before* qsv runs, so the browser/webdriver-backed static-export path was never reachable over MCP — it remains CLI-only. The build-side effect is that `plotly_static`, `fantoccini`, `webdriver-downloader`, `native-tls` and ~50 other crates are no longer compiled into `qsvmcp`, which is what makes the binary buildable on the Windows publish targets: `publish.yml` builds qsvmcp with `--features=qsvmcp`, and `viz_static` does not finish a Windows release build inside GitHub's 6h job cap ([run 31243109948](https://github.com/dathere/qsv/actions/runs/31243109948)). Skill count unchanged at 55; no skill JSON regeneration needed (`viz`'s USAGE is not feature-gated).
- **`qsv-viz` skill regenerated for the new `--preview-threshold` flag** ([#4283](https://github.com/dathere/qsv/issues/4283)). `viz smart` HTML dashboards gain an interactive data viewer: next to the rowcount in the dashboard metadata, an "(Explore)" link (dataset ≤ threshold; all rows embedded) or "(Preview)" link (first `<n>` rows embedded) opens the underlying table in a bottom DataTables drawer with global search, per-column filters, and a stats-configured SearchBuilder. `--preview-threshold <n>` (default 50000) sets the cut; `0` disables the viewer. The regen also picked up the previously-unregenerated `funnel` subcommand and pipeline-relationship docs from [#4281](https://github.com/dathere/qsv/pull/4281)/[#4282](https://github.com/dathere/qsv/pull/4282) (viz + describegpt skills). Skill count unchanged at 55.
- **`qsv-viz` skill regenerated for the new `choropleth` chart type** ([#302](https://github.com/dathere/qsv/issues/302)). `viz` gains a `choropleth` subcommand that fills geographic regions colored by a value (or per-region row count), and `viz smart` auto-adds a per-country choropleth panel beside the point map when coordinates resolve to ≥2 countries. Regions are matched by `--location-mode` (`iso3`, `usa-states`, `country-names`, or a GeoJSON feature id via `geojson-id`); `--map` switches from the token-free geo projection to a MapLibre basemap, using `--geojson` (local file or remote URL) + `--feature-id-key`. When qsv is built with the `geocode` feature, `--geocode` derives region codes from the local Geonames index — reverse from `--lat`/`--lon`, or forward from a place/country-name column. Skill count unchanged at 55.
- **`qsv-viz` skill regenerated for `viz smart` reverse-geocoded spatial-extent metadata** ([#302](https://github.com/dathere/qsv/issues/302)). When qsv is built with the `geocode` feature, a `viz smart` dashboard that detects a lat/long pair now reverse-geocodes the map's spatial extent — the 4 bounding-box corners + center — against the local Geonames index and draws it on the map as a bounding box with labeled points, plus a consolidated location summary below the map (e.g. "New York & New Jersey, United States"). In HTML the points reveal city/state/country on hover; static image exports show the box without hover. Degrades gracefully (the map renders without the overlay) when geocoding is unavailable, and skips extents spanning the antimeridian. Skill count unchanged at 55.
- **`qsv-viz` skill regenerated for the new `--no-nulls` / `--no-other` flags** ([#302](https://github.com/dathere/qsv/issues/302)). `viz smart` frequency bar charts now show a `(NULL)` bar for empty cells and an `Other (N)` aggregate bar collecting the categories beyond `--limit` (N = how many distinct categories were rolled up), matching `qsv frequency`'s default output; both aggregate bars are drawn in a muted grey so they read as summaries. `--no-nulls` and `--no-other` suppress the respective bars. Skill count unchanged at 55.
- **`qsv-viz` skill regenerated for the new `--theme` flag** ([#302](https://github.com/dathere/qsv/issues/302)). `viz` gains a `--theme <name>` option that applies a Plotly built-in theme (`default`, `plotly_white`, `plotly_dark`, `seaborn`, `seaborn_whitegrid`, `seaborn_dark`, `matplotlib`, `plotnine`; case-insensitive, hyphens accepted) to all chart types including `smart` dashboards. The theme drives backgrounds, fonts and axis chrome; dark themes also drive the inline dashboard's page chrome. Skill count unchanged at 55.
- **`qsv-describegpt` skill regenerated for multimodal `--context-file`**. The `--context-file` description now advertises non-text context: CSV and Excel/ODS spreadsheets are extracted to text locally, while PDF and image files (JPEG/PNG/WebP/GIF) are sent to the LLM as a base64 multimodal attachment (needs a multimodal model & endpoint; ~32 MB max); Word/PowerPoint are rejected. The file type is sniffed from contents, and context is injected into the user message. Skill count unchanged at 55.
- **`qsv-describegpt` skill regenerated for the new `--format okf` output** ([#4018](https://github.com/dathere/qsv/issues/4018)). The describegpt skill now advertises **OKF (Open Knowledge Format)** as a `--format` choice alongside SemanticMd — a leaner, vendor-neutral plain-markdown-plus-YAML-frontmatter Data Dictionary document (`type`/`title`/`description`/`resource`/`timestamp`/`tags` frontmatter + a `Column | Type | Description` Schema table). Adds the `--okf-type` flag (sets the required `type` frontmatter key, default `"CSV Table"`); `--ds-source`/`--ds-updated` additionally map to OKF's `resource`/`timestamp`. Skill count unchanged at 55.

### Added
- **New `visual-data-dictionary` repo-local agent skill** (NOT packaged — it lives at the top of `.claude/skills/` beside `build-dashboard`/`release-prep`, which `package-plugin.js` does not archive; only `.claude/skills/skills/` ships). It drives the **qsv CLI** directly rather than the `mcp__qsv__*` tools, so it needs `Bash` + `python3` and is available when working in the qsv repo. `/visual-data-dictionary <input.csv>` builds an interactive `viz smart` dashboard whose panels are routed by an LLM-inferred JSON Schema data dictionary, with that dictionary embedded beside the charts. Four stages, in order: `denull` (blank null sentinels so numeric columns are actually numeric) → `describegpt --dictionary --description --two-pass --infer-content-type --format JSONSchema` → optional GeoJSON feature-id-key discovery → `viz smart --smarter --bivariate --dictionary <schema> --dict-info`. The order is load-bearing: a dictionary built from dirty data documents a `String` column that is really a number, and `viz smart` then charts it as a category or skips it. Detects a local LLM endpoint (LM Studio / ollama / `QSV_LLM_BASE_URL`) and prompts only when none is found. The GeoJSON step inspects the file and ranks candidate `--feature-id-key` properties by uniqueness *and* meaningfulness, demoting geometry/bookkeeping fields (`shape_area`, `intptlon10`, `last_edited_date`) that are unique but useless as region labels. Passing `--dictionary` explicitly is required because `--bivariate` otherwise implies `--dictionary infer`, costing a second LLM call.
- **"Data Schematic" adopted as the name for the `viz smart` artifact**, applied consistently across the packaged agent skills (`data-quality`, `data-viz`, `genai-disclaimer`) and the repo-local `build-dashboard` / `visual-data-dictionary` skills. `viz smart` remains the command you run; a Data Schematic is the artifact it produces — the command is not renamed.
- **`qsv-viz` exposed as an MCP skill** ([#302](https://github.com/dathere/qsv/issues/302)). The Plotly charting/auto-dashboard command (subcommands `smart`, `bar`, `line`, `scatter`, `histogram`, `box`, `pie`, `heatmap`, `candlestick`, `ohlc`, `sankey`, `radar`, `map`) is now generated as a skill and is **search-discoverable** via `qsv_search_tools` (not preloaded in `COMMON_COMMANDS`). Skill count grows 54 → 55. Output is **HTML-only** over MCP: viz produces a self-contained interactive HTML artifact that is **always saved to the working directory** (never inlined into chat or deleted, regardless of size) and its `.html` path returned. A non-HTML `--output` (`.png/.svg/.pdf/.jpeg/.webp`) is **rejected** before viz runs, so MCP callers can't trigger the browser/webdriver-backed static-export path — static export remains CLI-only. `viz` is registered in `ALWAYS_FILE_COMMANDS` and `NON_TABULAR_COMMANDS`; the auto-created output file and the saved working-dir artifact both use the `.html` extension so the chart is correctly typed.

### Fixed
- **Packaging scripts repaired for archiver 8 — neither release artifact had been buildable.** `archiver` was bumped `^7.0.0` → `^8.0.0` in [#4241](https://github.com/dathere/qsv/pull/4241) without migrating `scripts/package-mcpb.js` and `scripts/package-plugin.js`. archiver 8 is a pure-ESM rewrite that exports only named classes, so `import archiver from 'archiver'` threw `SyntaxError: does not provide an export named 'default'` and **both `npm run mcpb:package` and `npm run plugin:package` failed outright** — which is why no 22.0.0 `.mcpb`/`.plugin` were ever produced. Both scripts now use `import { ZipArchive } from 'archiver'` and `new ZipArchive({ zlib: { level: 9 } })`. Note the constructor signature changed: archiver 7's `archiver('zip', opts)` took a format string, while archiver 8's `ZipArchive` takes **only** the options object — passing `'zip'` positionally silently swallows the options (and with them the compression level). The abstract `Archiver` base class is not a drop-in replacement; it leaves `_module` unset and fails at `finalize()`.
- **The "Data Schematic" terminology sweep had broken executable identifiers in the `build-dashboard` skill template.** The rename was applied textually to the skill's embedded HTML/CSS/JS, emitting non-runnable code — `class Data Schematic`, `const Data Schematic = new Data Schematic(DATA)`, `class="Data Schematic-container"`. Identifiers are now `class DataSchematic` / `const dataSchematic` / `data-schematic-*`, while user-visible display text still reads "Data Schematic".

### Packaging & Publishing (post-tag)

> These landed **after the `22.0.1` tag (`0dbd4c50`)** and ship in the 22.0.1 bundle. The published `qsv-mcp-server-22.0.1.mcpb` is the post-fix bundle: its size matches the repaired 11.11 MB packaging, not the 15.26 MB one that shipped the dead `node_modules` weight.

- **CI now packages and verifies the release artifacts** ([#4378](https://github.com/dathere/qsv/issues/4378)). A new `package` job in `mcp-server-ci.yml` builds both the `.mcpb` and the `.plugin` and runs `npm run verify:bundles`. Nothing previously exercised this path, which is how `archiver` `^7`→`^8` ([#4241](https://github.com/dathere/qsv/pull/4241)) left both packagers hard-broken for weeks with every check green — no 22.0.0 artifact was ever produced. New `scripts/verify-bundles.js` (also runnable locally via `npm run verify:bundles`, or `npm run package:all` to build-and-verify in one step) checks version agreement across `package.json`/`manifest.json`/`plugin.json`/`marketplace.json`, payload completeness, and the skill-JSON count against the source tree rather than a hardcoded number. The load-bearing check **starts the server from the unpacked `.mcpb`** exactly as Claude Desktop would — a bundle missing a runtime dependency still builds and still installs, and only fails on the user's machine. Deliberately a single ubuntu/Node-22 cell: this asks "is the bundle well-formed", which is not OS- or Node-version-dependent.
- **`package-mcpb.js` was shipping 4 MB of dead weight in every bundle** ([#4379](https://github.com/dathere/qsv/issues/4379)). The `node_modules` exclusion was passed as `archive.directory(dir, dest, { filter: fn })`, but archiver's third argument is entry *data*: an object is merged into each entry's metadata, and only a **function** acts as the filter hook. The callback therefore never ran. This predates the archiver 8 migration — it has never worked. Now passes a function, shrinking the `.mcpb` **15.26 MB → 11.11 MB (-27.2%)**. The predicate was also rewritten to match complete path **segments** rather than substrings: the old one tested `name.includes('test')`, which would equally have matched `latest`, `contest` and `testable`, and over-exclusion here is silent. Plain `.ts` is deliberately still included (only ~0.6 MB, and a package may resolve TypeScript at runtime), as are `server/` source maps (~0.27 MB, useful for mapping user-reported stack traces back to source).

## [21.1.0] - 2026-06-14

Companion release to qsv 21.1.0 ("Leaner & Faster"). The MCP server tracks the qsv binary version per the policy adopted in 20.0.0. A performance-and-polish release: no new MCP skills and no MSRV or Polars bump. The minimum qsv binary is raised to 21.1.0, so update your qsv binary first; existing pipelines are otherwise unaffected.

### Changed
- **Minimum qsv version raised to 21.1.0** — single-sourced in `manifest.json` (`_meta.com.dathere.qsv.minimum_qsv_version`); `src/config.ts` and `scripts/cowork-setup.cjs` read it dynamically at runtime. Required because the regenerated skills advertise 21.1.0-only flags.
- **Skill JSONs regenerated from qsv 21.1.0 USAGE text.** Skill count unchanged at 54 (no new top-level commands). Materially updated skills:
  - **`qsv-diff`** — new `--drop-equal-columns` flag (drop columns with no differences anywhere; combinable with `--drop-equal-fields`), plus examples ([#2000](https://github.com/dathere/qsv/issues/2000); [#3998](https://github.com/dathere/qsv/pull/3998)).
  - **`qsv-safenames`** — new "safer" `s`/`S` modes plus `--collapse` and `--unicode` flags for finer header-sanitization control ([#1921](https://github.com/dathere/qsv/issues/1921); [#3975](https://github.com/dathere/qsv/pull/3975)).
  - **`qsv-describegpt`** — new `--context-file` option to enrich prompts with additional dataset context ([#3969](https://github.com/dathere/qsv/issues/3969); [#3972](https://github.com/dathere/qsv/pull/3972)).
  - **`qsv-stats`** — description refreshed for the faster, leaner stats engine (~40% faster unindexed, ~42% faster indexed `--everything`, ~43% less peak memory) ([#3970](https://github.com/dathere/qsv/pull/3970)).
  - **`qsv-sample`** — minor description/flag refinements.
  - All other skill JSONs carry a version-stamp bump to 21.1.0.

### Notes
- **Transparent auto-decompression now benefits MCP/Cowork users.** qsv 21.1.0 auto-detects and decompresses `.zip` inputs and lookup tables (local) plus compressed remote sources (`.gz`/`.zlib`/`.zst`) for lookup tables and `get`/`dc:` ingests — no pre-processing step ([#1417](https://github.com/dathere/qsv/issues/1417)). `get`/`fetch` remain intentionally NOT exposed as MCP skills.

## [21.0.0] - 2026-06-07

Companion release to qsv 21.0.0. The MCP server tracks the qsv binary version per the policy adopted in 20.0.0.

### Added
- **Environment-variables documentation** — `README-MCP.md` now documents the `QSV_MCP_*` environment variables supported by the qsv MCP server.

### Changed
- **Minimum qsv version raised to 21.0.0** — single-sourced in `manifest.json` (`_meta.com.dathere.qsv.minimum_qsv_version`); `src/config.ts` and `scripts/cowork-setup.cjs` read it dynamically at runtime ([#3897](https://github.com/dathere/qsv/pull/3897) made it a single source of truth).
- **Minimum Node.js version raised to 20.0.0** (from 18.0.0); all docs swept for the Node 18 → 20 change.
- **Command counts: qsvmcp 64 → 65, full `qsv` binary 73 → 74** — the new `get` command (disk-cache fetch with cloud sources, qsv [#2263](https://github.com/dathere/qsv/issues/2263)) joins both the `qsvmcp` and full `qsv` feature sets; reflected in `manifest.json`, `README-MCP.md`, and `README-MCPB.md`. `get`/`fetch` are intentionally NOT exposed as MCP skills, so the skill count is unaffected.
- **Skill count: 55 → 54** — reflected in `manifest.json`, `.claude-plugin/plugin.json`, root `.claude-plugin/marketplace.json`, `README-MCP.md`, `README.md`, `README-MCPB.md`, `GEMINI.md`, `cowork-CLAUDE.md`, and `skills/csv-wrangling/SKILL.md`.
- **Skill JSONs regenerated from qsv USAGE text** — beyond dropping `luau`, the regeneration synced two drifted skills: `qsv-describegpt.json` (neuro-symbolic rename) and `qsv-sniff.json` (`--sample` distributed-sampling note when a CSV index is present), plus an updated `stats` skill description.

### Fixed
- **Symlink bypass closed + Parquet fallback warning sanitized** — hardened input path handling against a symlink-based bypass and sanitized the Parquet fallback warning message.

### Removed
- **`luau` skill dropped from qsvmcp** — the `qsvmcp` binary no longer enables the `luau` feature, so `qsv-luau.json` is no longer part of the generated skill set. Luau requires `panic = "unwind"`, which is incompatible with qsvmcp's `panic = "abort"` release build (a Luau callback error would abort the process instead of surfacing — see qsv [#3937](https://github.com/dathere/qsv/issues/3937)). The `luau` command remains available in the full `qsv` binary.

## [20.1.0] - 2026-05-18

Companion release to qsv 20.1.0 ("Synthetic Data"). MCP server tracks the qsv binary version per the policy adopted in 20.0.0.

### Added
- **`synthesize` command skill** — new `qsv-synthesize.json` (category: `generation`), exposing the 20.1.0 `qsv synthesize` command for statistically-faithful synthetic CSV generation, including `--locale` for 14 fake-rs locales, `--consistent-fakes` for stable source→fake mapping, string-length stats for unstructured text columns, and Content Type inference (street_name, license_plate, industry, profession, ipv6_address, etc.) when paired with `describegpt`. Skill JSONs auto-regenerated from qsv 20.1.0 USAGE text.

### Changed
- **Minimum qsv version raised to 20.1.0** across all three enforcement points (`src/config.ts`, `manifest.json`, `scripts/cowork-setup.cjs`); required for the `synthesize` skill and the `describegpt --infer-content-type` / `--two-pass` features it builds on.
- **Skill count: 54 → 55** — reflected in `manifest.json`, `.claude-plugin/plugin.json`, root `.claude-plugin/marketplace.json`, `README-MCP.md`, `README.md`, `cowork-CLAUDE.md`, and `skills/csv-wrangling/SKILL.md`.
- **qsv CLI command count: 72 → 73** in `manifest.json` features array (qsvmcp 63 → 64); the new `synthesize` command joins `distrib_features` and the `qsvmcp` feature set.
- **`feat(mcp): Compute qsv skill count dynamically`** (65af4bf65) — skill count is now derived at build time rather than hardcoded.
- **`chore(mcp): update luau skill JSON with Luau version`** (d384893fc) — pin Luau 0.720 in skill metadata.
- **README.md totals refreshed** — examples 174 → 221, options 604 → 658, arguments 87 → 98; new `generation` category row; `utility` 23 → 24 (includes `implode`).

### Fixed
- **Version drift fixed across publish artifacts** — `.claude-plugin/plugin.json` and the repo-root `.claude-plugin/marketplace.json` (both `metadata.version` and `plugins[0].version`) were stale at 20.0.0 after the qsv 20.1.0 binary bump; now aligned at 20.1.0.
- **`MINIMUM_QSV_VERSION` enforcement points re-synced** — `src/config.ts` and `scripts/cowork-setup.cjs` were stale at 20.0.0 while `manifest.json` had already moved to 20.1.0; all three now agree.

## [20.0.0] - 2026-05-03

### Added
- **`implode` command skill** — inverse of `explode`; auto-regenerated from qsv 20.0.0 USAGE text (#3733)

### Changed
- **BREAKING: MCP server version synced to qsv binary** — versioning policy change. MCP server and qsv binary versions now advance together starting at 20.0.0. Consumers pinning the MCP server independently (e.g., `^19.1.0`) will see a major-version jump from 19.1.1 → 20.0.0.
- **Minimum qsv version raised to 20.0.0** across all three enforcement points (`src/config.ts`, `manifest.json`, `scripts/cowork-setup.cjs`); required for the `implode` command and other 20.0.0 features
- **Regenerated all skill JSONs from qsv 20.0.0 USAGE text** — beyond adding `implode`, the regeneration also picked up examples-parser fixes (#3802) for `qsv-sqlp`, `qsv-split`, `qsv-exclude` and minor description/argument refinements across other skills (#3793, #3734)
- **Hardened MCP loader, executor, concurrency, and audit logging** (#3801) — pre-abort signal to avoid unrefed-timer hang in CI, async binary lookup so hook hard-timeout actually fires, child-process kill on hook timeout
- **Sharpened agent definitions and unbroken plugin marketplace install** (#3811) — fixes fresh marketplace installs and reconciles command counts
- **Command counts updated** for qsv 20.0.0 — `qsv` 71→72, `qsvmcp` 62→63 in README-MCP.md and manifest.json (skill-based count remains 54)
- **README category table rebuilt** from skill JSON categories (#3716 follow-up); doc-drift fixes in MCP guidance
- **Guidance made data-driven** with truncated-log markers (#3716)

### Fixed
- **Examples parser alignment and pipe-prefixed commands** (#3802) — corrects `extract_examples` parsing of multi-line examples and pipe chains; shell-escapes the apostrophe in the sqlp dollar-quoting example
- **Notification buffering** until handlers attach (#3711 follow-up)

## [19.1.1] - 2026-04-14

### Changed
- **Minimum qsv version raised to 19.1.0** across all enforcement points (config.ts, cowork-setup.cjs, manifest.json)
- **Full MCP-qualified tool names** in skill/agent content for correct Cowork/plugin resolution (#3711)
- **Compact allowed-tools lists** in SKILL.md files
- **Command guidance migrated to YAML** file for easier maintenance (#3708)

### Fixed
- **Command count discrepancies** — reconciled stale counts (51, 70, "53+") to actual 53 skill-based commands across plugin.json, marketplace.json, cowork-CLAUDE.md, csv-wrangling, and manifest.json
- **Agent version drift** — bumped agent frontmatter from 19.0.0 to 19.1.1
- **Author field inconsistency** — harmonized plugin.json and marketplace.json to include both `url` and `email`
- **Stale MINIMUM_QSV_VERSION comment** removed from config.ts
- **Release prep skill** updated with missing checklist items (agent versions, config.ts minimum version, package-lock sync, command count verification)

## [19.1.0] - 2026-04-13

### Added
- **`blake3` and `to` skills** added; `pivotp` & `moarstats` skills updated (#3703)

### Changed
- **Command guidance migrated to YAML** — extracted inline guidance objects to `qsv/command-guidance.yaml` for easier maintenance (#3708)
- **Server decomposition** — centralized constants, added error sanitization, extracted modules from `mcp-server.ts` (#3705)
- **Executor refactor** — extracted `spawnWithTimeout`, gated debug logging behind `QSV_MCP_DEBUG` (#3694)
- **Dedicated Serena config** for MCP Cowork project (#3704)
- **Documentation** — added AI tools rationale, StatsSighting link, qsv MCP tools README, streamlined quick-start, updated pivotp/sortcheck skill docs, Rationale in FAQ

### Dependencies
- Bumped `hono` 4.12.7 → 4.12.12 and `@hono/node-server`

## [19.0.0] - 2026-04-06

### Added
- **FBI Crime Data MCP Server** integration with CDE homepage summary & spillover tools (#3673, #3675)
- **Project reproducibility manifest** for Cowork plugin (#3657)

### Changed
- **Modular refactor** — split `mcp-tools.ts` into focused modules (#3682)
- **Parquet conversion** — replaced sqlp fallback with `to parquet` (#3681)
- **Guards and logging** added to MCP tools/sampling
- **`data-profile` skill** improved (#3668)
- **`tojsonl` skill** updated
- **Plugin agents** — policy-analyst uses MoarStats and BLS MCP Server (#3634, #3638); replaced b3sum dependency with built-in qsv blake3 (#3659)
- **Plugin skills** — migrated commands to skills (#3655); refined joinp asof guidance (#3633)
- **Documentation** — updated tool counts, Census/BLS/FBI jurisdictional notes, Cowork troubleshooting links, spreadsheet format clarification, intentional use of low-level Server API documented

### Fixed
- **Plugin** — corrected plugin wording and skill count in START_HERE guide; policy-analyst references infer-ontology workflow directly; use quadruple backticks for ONTOLOGY.md template

## [18.0.5] - 2026-03-27

### Added
- **WebSearch/WebFetch logging** — log results for citation tracking (#3645)
- **Stop and SessionEnd hooks** — log each turn and session for observability (#3643)
- **`review-respond` skill** — batch-process PR review comments in a single pass

### Changed
- **DuckDB support enabled by default** — no longer requires explicit opt-in
- **UserPrompt logging** refactored to use hooks for more reliable capture (#3642)
- **Documentation** — simplified MCPB install flow (6 steps → 3), replaced CLI-based Cowork plugin install with GUI marketplace workflow, consolidated and audited docs for accuracy (#3646)
- **Plugin agents** — agents now check for ONTOLOGY.md and skip redundant profiling; policy-analyst ontology compilation refined

### Fixed
- **START_HERE.md** — corrected "qsv tab" wording to "qsv plugin"; fixed domain skill count from 5 to 6 (added missing bls-query)
- **Plugin** — corrected data-analyst ontology skip target (step 6 → step 7); inlined unreachable skill/command references into agent prompts
- **Documentation version footers** — updated footer/version blocks from 18.0.4 → 18.0.5 in `README.md`, `docs/reference/AUTO_UPDATE.md`, and `docs/reference/UPDATE_SYSTEM.md`

## [18.0.4] - 2026-03-23

### Changed
- **Tool dispatch refactored** from if-else cascade to dispatch map in `mcp-server.ts` — extracted `handleSetup`, `handleListFiles`, `handleSetWorkingDir`, `handleBrowseDirectoryDispatch` private methods; adding new tools now requires only a map entry + handler method
- **Version module refactored** — extracted `resolveProjectRoot` and `readVersionFromJson` helpers from monolithic `getVersion()`; both exported for testability
- **Documentation** consolidated install guides into single START_HERE.md (#3641)
- **data-profile command** replaced describegpt with LLM-based profiling docs
- **data-analyst agent** no longer uses describegpt
- **policy-analyst agent** now infers ontology by default, references infer-ontology workflow directly

### Fixed
- **Version sync validation** — `version.ts` now validates `manifest.json` version matches `package.json` at startup, logging a warning on mismatch and a diagnostic when `manifest.json` is absent (suppressed in test runs via `NODE_TEST` guard)
- **Version test skip pattern** — manifest sync test uses `{ skip: !MANIFEST_AVAILABLE }` instead of silent early return, consistent with project test conventions

### Added
- **`infer-ontology` command** for plugin — infers domain ontology from data
- **9 version module tests** covering `resolveProjectRoot`, `readVersionFromJson` edge cases (missing file, invalid JSON, non-string version, empty version), and package.json/manifest.json sync validation

## [18.0.3] - 2026-03-23

### Added
- **Cowork/plugin-mode server instructions** — conditional COWORK/PLUGIN-MODE NOTES appended to server instructions when running in plugin mode, covering host path architecture, sequential operations, large file guidance, and context window management

### Changed
- **Workflow guide deployment** moved from SessionStart hook (which doesn't fire in Cowork) to MCP server startup as a fire-and-forget operation; deploys `CLAUDE.md` and `.cowork-instructions.md` to working directory
- **Workflow guide deployer** refactored: static imports for `readFile`/`writeFile`, extracted `deployIfMissing` helper to deduplicate logic
- **Documentation** updated stale claims: command counts (65 qsvmcp / 75 qsv), core tools count (11), smart commands list (added describegpt/moarstats, removed diff), manifest description (75 commands)

### Fixed
- **completedDirResult** returned when MCP Apps enabled (browse directory)
- **package.json** included in MCPB archive for runtime version detection
- **Hardcoded timeout** in plugin-mode notes now says "default 10 min, configurable via QSV_MCP_OPERATION_TIMEOUT_MS"

## [18.0.2] - 2026-03-22

### Added
- **Policy analyst agent** for evidence-based policymaking with BLS MCP Server integration
- **BLS query skill** (`bls-query`) for querying Bureau of Labor Statistics data series
- **Build dashboard skill** documentation for interactive HTML dashboard creation
- **Cowork plugin support** with Quick Start guides, marketplace, and setup hooks (#3621)
- **MCP Apps support** — inline App SDK shim, macOS Finder and Windows PowerShell native directory pickers (#3604, #3605, #3617)
- **qsv auto-installer** — automatic download and installation of qsvmcp and MCP binaries (#3608, #3609, #3613)
- **scoresql** added to MCP server as COMMON_COMMAND (#3614)
- **describegpt LLM passthrough** for direct LLM API access (#3581)
- **PII/PHI screening** in data-profile command with regex-based detection
- **Plugin commands, skills & agents** — data-profile, data-describe, csv-query, data-join, data-clean, data-convert (#3630)

### Changed
- **Policy analyst agent** now uses moarstats for enhanced statistical analysis (#3634)
- **joinp asof guidance** refined for clearer usage patterns (#3633)
- **Consolidate data-quality into data-profile** and trim agent duplication
- **Guidance alignment** — refine stats-aware SQL, exclude unbundled commands (#3623, #3625)
- **describegpt LLM passthrough** tweaks (#3582, #3585)
- **Suppress index --output option** from agent view
- **Parse polars with multi-part suffixes** for version detection
- **Plugin binary validation** — detect qsv binary and warn if missing, validate env parsing
- **Documentation** — consolidate getting started guides, fix 25 stale claims (#3620, #3628), doc audit (#3586)
- **Markdown frontmatter** fully populated across all skill/command/agent files
- **MCP/Plugin publish skill** updated

### Fixed
- **LAUS series ID prefix** and BLS MCP server key corrected in policy analyst configuration
- **PII regex patterns** hardened — add word boundaries to Amex, IBAN, and email patterns
- **Relative path** in data-profile and skill file links in agent docs
- **App picker** prevented when setting working directory
- **Cowork plugin** — fix loading and sync marketplace version

## [17.0.0] - 2026-03-03

### Added
- **TSV output format** for token-efficient agent responses (configurable via `QSV_MCP_OUTPUT_FORMAT`)
- **`qsv_log` tool** and comprehensive audit logging with `QSV_MCP_LOG_LEVEL` env var
- **DuckDB-powered CSV-to-Parquet conversion** when DuckDB binary available
- **Auto-run `moarstats`** after `stats` execution for enriched statistical context
- **Reserved cache filename guard** prevents `--output` from overwriting `.stats.csv` and `.freq.csv` cache files
- **Interactive directory picker via MCP Elicitation**: Call `qsv_set_working_dir` without arguments to show a form-based directory picker (when the MCP client supports elicitation)
  - Discovers well-known directories (Downloads, Documents, Desktop, Home) and offers them as selectable options
  - Includes a custom path field for arbitrary directory entry
  - First-tool-use trigger: automatically prompts for directory selection before the first data-processing tool call when no working directory has been confirmed
  - Gracefully falls back to existing behavior when the client doesn't support elicitation
- **Stats/frequency cache-aware guidance** for `sqlp`, `joinp`, `pivotp`
- **Asof join guidance** for `joinp` command
- **Polars SQL engine header** for clear engine differentiation
- **Auto-deploy CLAUDE.md** to Cowork working folder on session start
- **Require Polars feature** in qsv binary validation
- **Operation timeout guidance** in server instructions
- **Show complete command line** in error messages for agent diagnostics

### Changed
- **Optimize skills for qsvmcp binary**: Removed 5 non-qsvmcp commands (`apply`, `fetch`, `fetchpost`, `foreach`, `to`) from skill generation and TypeScript hardcoded references, reducing skill count from 56 to 51
- Rust skill generator now auto-cleans stale `qsv-*.json` files after generation
- Updated `qsv_command` generic tool description to reference `luau` instead of `apply`
- **Deduplicate utilities**, extract shared pipeline, remove dead code
- **SQL translation hardening** — unique `_tbl_N` aliases, string literal protection, pre-scan qualified refs
- **Fine-tune Parquet conversion logic**
- **Comprehensive logging** across all tool handlers
- **Absolute path resolution** for all file-path arguments

### Fixed
- `translateSql` — remove double-parens, prevent alias collision, protect string literals
- Accept `"input"`/`"output"` as aliases for `input_file`/`output_file` parameters
- Correct server instructions and tool guidance inaccuracies
- Ensure CWD is set to qsv Working Directory for `runQsvSimple` helper
- Harden TSV output logic and skip binary output formats
- Harden moarstats auto-run with null checks and robust content lookup
- Make `QsvSkill.examples` optional and strengthen type guard
- Consistent engine header ordering for sqlp results

### Removed
- 5 non-qsvmcp commands from skill generation (`apply`, `fetch`, `fetchpost`, `foreach`, `to`)

## [16.1.2] - 2026-02-18

### Added
- **Auto-sync working directory from MCP client roots** — Automatically detects the client's root directory via MCP `roots/list` protocol and sets it as the working directory, eliminating manual `qsv_set_working_dir` calls when using Claude Cowork's "Work in a folder" feature
  - Listens for mid-session root changes via `RootsListChangedNotification`
  - Manual `qsv_set_working_dir` overrides auto-sync; pass `"auto"` to re-enable
  - Re-entrancy guard and retry cap (max 3) prevent unbounded recursion from rapid notification bursts
  - Directory validation, `file://` URI parsing, and robust JSON-RPC error code handling

### Removed
- Census integration prompt (`qsv_census_integration`) and complementary server hints from tool descriptions

### Fixed
- Harden roots sync error handling: validate root path is a directory, normalize JSON-RPC error codes, wrap pending re-sync in try/catch
- Remove `sqlp` reference for UNPIVOT (not supported in Polars SQL); document DuckDB UNPIVOT as external tool for wide-to-long reshape
- Correct inaccurate command references in SKILL.md files (`fixlengths`, `apply emptyreplace` arg order, replaced `to parquet` with `to ods/xlsx`)
- Clarify `fixlengths` behavior (pads short rows) and add `--frequency-jsonl` cache hint
- Fix download URL version in README-MCPB

### Tests
- 9 roots sync contract tests covering directory validation, URI parsing, error code normalization, manual override, re-entrancy guard, and retry cap

### Dependencies
- Bumped `ajv` from 8.17.1 to 8.18.0

## [16.1.1] - 2026-02-17

### Added
- **DuckDB integration** — Automatic DuckDB routing for SQL queries when DuckDB binary is detected
  - New `src/duckdb.ts` module with lazy detection, SQL translation, and query execution
  - Parquet-first strategy: CSV inputs are auto-converted to Parquet before SQL execution
  - DuckDB preferred for PostgreSQL-compatible SQL; falls back to Polars SQL (sqlp) when unavailable
  - Unsupported output formats (Arrow, Avro) automatically fall back to sqlp
  - New env vars: `QSV_MCP_DUCKDB_BIN_PATH`, `QSV_MCP_USE_DUCKDB`
  - DuckDB status shown in `qsv_config` output
  - Engine indicator (`🦆 Engine: DuckDB vX.Y.Z`) prepended to DuckDB query results
  - MCPB Desktop Extension: DuckDB settings exposed in user config UI (`duckdb_path`, `use_duckdb`)

### Fixed
- CSV truncated-read edge case in file parsing
- AM/PM date format detection in Polars schema generation

### Tests
- DuckDB live integration tests with self-contained NYC 311 fixture (8 tests)

### Docs
- macOS Quick Start guide for installing Claude Desktop with qsv, Census, and Wikidata MCP servers
- Wikidata MCP Server section added to Quick Start guide

## [16.1.0] - 2026-02-15

### Added
- **pragmastat skill** - New `qsv-pragmastat.json` skill with examples and `--memcheck` flag for conservative memory pre-checks
- **Auto-enable --frequency-jsonl** for frequency command (version guard for qsv >= 16.1.0, skips stdin)
- **Frequency cache options** added to `qsv-frequency.json` skill definition
- **Comprehensive mcp-server test suite** - `mcp-server.test.ts` with 35 tests
- **Google Gemini CLI support** - Extended plugin mode detection + `QSV_MCP_PLUGIN_MODE` override
- **c8 code coverage** - `test:coverage` script
- **Stderr size limit** - Prevents memory issues from excessive error output

### Changed
- **Comprehensive code deduplication** — Refactored MCP server removing ~625 lines across 19 files
  - Consolidated 3 `runQsv` implementations into shared `runQsvSimple` with `onSpawn`/`onExit` callbacks
  - Merged 7 guidance tables into single `COMMAND_GUIDANCE` map
  - Decomposed `handleToolCall` into 4 focused functions
  - Extracted `errorResult`/`successResult` helpers and shared test helpers
  - Optimized SkillLoader with parallel reads and single-pass `getStats`
  - Replaced `Record<string, any>` with `unknown` for type safety
  - Removed dead code (`getFileContent`, `pipelineToShellScript`)
- **Renamed 'analysis' category to 'documentation'** for AI-powered documentation commands
- **Removed unused `binary` field** from CommandSpec type
- **Extracted filesystem tools** into `mcp-filesystem.ts` module
- **Improved COMMAND_GUIDANCE** — Enhanced per-command guidance hints
- **Hardcoded min version** for frequency-jsonl guard (16.1.0)
- **Regenerated skills** with normalized USAGE text, sans unused binary property
- **Minimum qsv version** set to 16.0.0 in manifest metadata

### Fixed
- Skip stats/frequency cache when reading from stdin
- Non-null assertion removal in executeWithFile
- normalizeOptionKey edge case for already-prefixed options
- NaN for invalid versions instead of incorrect comparison
- Stale documentation (core tool counts, pipeline references, artifact counts)
- Timing-dependent test fixes and tightened error assertions
- Windows 8.3 path compatibility in plugin mode tests
- Copilot review fixes for plugin mode validation
- Typo: `diretory` → `directory`

### Dependencies
- Bumped `qs` from 6.14.1 to 6.14.2

### Removed
- `qsv_pipeline` tool — agents should call tools sequentially for better error visibility, or use `qsv_sqlp` for multi-step queries
- `QSV_MCP_MAX_PIPELINE_STEPS` environment variable
- `pipeline.ts` fluent API and `mcp-pipeline.ts` tool handler
- Stale documentation: `PROFILE_CACHE.md`, `COPILOT_REVIEW_FIXES*.md`, `CHANGELOG_FILESYSTEM.md`, `examples/pipeline.js`

## [16.0.0] - 2026-02-08

### Added
- **CSV-to-Parquet Core Tool** - New `qsv_to_parquet` tool converts CSV files to Parquet format for optimized SQL operations
  - Auto-generates stats and Polars schema (`.pschema.json`) for correct data type inference
  - Sniffs CSV for Date/DateTime columns via `--infer-dates --dates-whitelist sniff` for automatic temporal type detection
  - Skips stats/schema regeneration when already up-to-date (checks file modification times)
  - Supports comprehensive CSV dialect coverage (delimiter, quoting, encoding)
  - Outputs Snappy-compressed Parquet with same file stem in working directory
  - Active guidance recommends Parquet for CSV files >10MB needing SQL queries
- **Server Instructions** - MCP Server Instructions sent during initialization for cross-tool workflow guidance
  - Covers workflow ordering, stats cache acceleration, file handling, tool composition, and memory limits
  - Injected into system prompt by compatible MCP clients (Claude Desktop, Claude Code, etc.)
  - Configurable via `QSV_MCP_SERVER_INSTRUCTIONS` env var or MCPB settings; empty = built-in defaults
- **Claude Plugin Layer** - Full Claude Code and Cowork integration via plugin manifest
  - Plugin manifest (`.claude-plugin/plugin.json`) for plugin discovery
  - MCP server config (`.mcp.json`) with server key `"qsv"` and `QSV_MCP_EXPOSE_ALL_TOOLS=true`
  - 5 slash commands: `/data-profile`, `/data-clean`, `/csv-query`, `/data-convert`, `/data-join`
  - 2 subagents: `data-analyst` (read-only analysis), `data-wrangler` (data transformation)
  - 3 domain knowledge skills: `csv-wrangling`, `data-quality`, `qsv-performance`
  - Commands include `allowed-tools` restrictions and `argument-hint` for natural invocation
  - Agents have explicit tool lists and reference domain knowledge skills
  - Skills are concise reference tables optimized for Claude scanning
- **Active Context-Sensitive Guidance** - Beyond passive tool descriptions, added structured guidance dictionaries
  - `WHEN_TO_USE_GUIDANCE`: Per-command hints for when to choose each tool (e.g., sqlp vs joinp, join vs joinp)
  - `COMMON_PATTERNS`: Workflow composition patterns (e.g., "index → stats → frequency", "convert to Parquet → query with DuckDB")
  - `ERROR_PREVENTION_HINTS`: Proactive warnings about common mistakes (OOM on large files, high-cardinality columns, subcommand requirements)
  - `COMPLEMENTARY_SERVERS`: Cross-server integration hints (Census MCP for geocoded US data)
  - Moarstats bivariate stats: guidance clarifies `--bivariate` writes to separate `<FILESTEM>.stats.bivariate.csv` file
- **Promoted `qsv_index` and `qsv_stats` to Core Tools** - Core tools increased from 7 to 10
  - `qsv_index`, `qsv_stats`, and `qsv_to_parquet` join the 7 existing core tools
  - Skill definitions properly loaded for deferred/core-only modes
  - These foundational tools are now always available without search discovery
- **Executor Timeout Handling** - `runQsv()` now enforces timeout on spawned qsv processes
  - Default timeout: 10 minutes via `config.operationTimeoutMs` (per-call override via `params.timeoutMs`)
  - Graceful termination: sends SIGTERM, then SIGKILL after 1 second
  - Returns exit code 124 (standard timeout code) with descriptive error message
  - Prevents hanging processes from blocking the MCP server
- **Gemini CLI Integration** - New documentation and support for Google's Gemini CLI
  - Integration guide at `docs/guides/GEMINI_CLI.md`
  - Template variable expansion support for `${PWD}`

### Changed
- **Reduced MCP Skills** - Excluded `behead`, `edit`, `flatten`, `pro`, and `snappy` commands from MCP skills generation, reducing from 60 to 55 skills
  - `behead` - trivial header removal, not needed for AI agent workflows
  - `edit` - interactive command not suitable for AI agent use
  - `flatten` - not suitable for AI agent use
  - `pro` - contains interactive/terminal-dependent subcommands (lens, workflow)
  - `snappy` - compression utility not needed for AI agents
- **Signal Termination Handling** - Proper signal handling in executor close handler
  - Maps signal termination to conventional exit codes (128 + signal number)
  - SIGTERM→143, SIGKILL→137, SIGINT→130, SIGHUP→129, SIGQUIT→131
  - Signal information added to stderr for debugging
- **Tool Guidance Updates** - Updated command categorization for better accuracy
  - `ALWAYS_FILE_COMMANDS` expanded to 25 commands: added slice, sample, template, geocode, schema, validate, diff, cat, transpose, partition, split, explode
  - `METADATA_COMMANDS` refined to 4 commands: count, headers, index, sniff
  - Enhanced guidance for sqlp (Parquet-first workflow for large CSVs), moarstats (bivariate stats), and geocode (FIPS examples)
- **Reduced Default Concurrent Operations** - `QSV_MCP_MAX_CONCURRENT_OPERATIONS` default changed from 10 to 1
- **Skill Version Sync** - Updated all 55 skill JSON files to version 16.0.0
- **Comprehensive Code Deduplication** - Refactored MCP server codebase removing 625 lines across 19 files
  - Consolidated 3 `runQsv` implementations into shared `runQsvSimple` with `onSpawn`/`onExit` callbacks
  - Merged 7 guidance tables into single `COMMAND_GUIDANCE` map
  - Decomposed `handleToolCall` into 4 focused functions
  - Extracted `errorResult`/`successResult` helpers and shared test helpers
  - Optimized SkillLoader with parallel reads and single-pass `getStats`
  - Replaced `Record<string, any>` with `unknown` for type safety
  - Removed dead code (`getFileContent`, `pipelineToShellScript`)

### Fixed
- **Cowork Compatibility via Plugin Mode** - MCP server now works correctly inside Claude Cowork's VM
  - Cowork mounts workspace at a VM-internal path via symlink, causing `realpathSync()` to resolve
    to a canonical path outside the configured `allowedDirs`, blocking all file operations
  - Added **plugin mode** detection: active when `CLAUDE_PLUGIN_ROOT` env var is set AND
    `MCPB_EXTENSION_MODE` is NOT enabled (i.e., running as a Claude Plugin, not a Desktop Extension)
  - In plugin mode, directories are auto-added to `allowedDirs` instead of being rejected,
    since Cowork/Code already provides filesystem isolation
  - Working directory defaults to `${PWD}` in plugin mode (vs `${DOWNLOADS}` otherwise)
  - `qsv_config` tool now shows three deployment modes: Plugin, Extension, and Legacy
- **isTemporaryFile regex fix** - Corrected regex to match 16-char hex filenames (not 36-char UUID)
- **Process tracking for shutdown** - Restored `Set<ChildProcess>` tracking so graceful shutdown kills active processes
- **Concurrency counter scope** - Moved counter to wrap entire `handleToolCall` body for accurate limiting
- **Version comparison with pre-release metadata** - `compareVersions` now strips pre-release/build metadata
- **Non-blocking path validation** - `isPathAllowed` uses `isDirectory` hint to avoid blocking `statSync`
- **Already-prefixed option keys** - `buildSkillExecParams` handles options that already have `--` prefix
- **Cross-device file moves** - Added EXDEV fallback for file moves across filesystem boundaries
- **Moarstats help guard** - Bivariate stats block now guarded for `--help` requests without `input_file`
- **Search guidance typo** - Fixed "to to" duplicate word in search tool guidance

### Security
- **Windows Cross-Drive Path Traversal Fix** - Security fix for path validation on Windows
  - `path.relative()` returns absolute path when comparing paths on different drives
  - Added `isAbsolute()` validation in `setWorkingDirectory()`, `resolvePath()`, and `validatePath()`
  - Prevents potential path traversal attacks across drive boundaries

### Removed
- **Removed client-detector.ts** - Eliminated client auto-detection that bypassed deferred loading
  - Previously, Claude clients were auto-detected and got all tools exposed immediately
  - Now deferred loading is consistent for ALL clients (~85% token reduction by default)
  - Users who want all tools immediately can set `QSV_MCP_EXPOSE_ALL_TOOLS=true`
  - Simplifies codebase and matches 15.3.0 documentation
- **Removed `qsv_data_profile` tool** - The tool produced ~60KB output for a 40-column file, filling Claude's context window and making it impractical
  - Tool guidance now recommends using `qsv stats --cardinality --stats-jsonl` instead
  - Removed profile cache manager and related configuration options
- **Removed `QSV_MCP_TIMEOUT_MS`** - Dead code with 5-minute default removed
  - Consolidated to single timeout source: `QSV_MCP_OPERATION_TIMEOUT_MS` (10-minute default)
  - Removed profile cache environment variables: `QSV_MCP_PROFILE_CACHE_ENABLED`, `QSV_MCP_PROFILE_CACHE_SIZE_MB`, `QSV_MCP_PROFILE_CACHE_TTL_MS`

### Dependencies
- Bumped `@modelcontextprotocol/sdk` from ^1.25.2 to ^1.26.0

## [15.3.0] - 2026-01-31

### Added
- **BM25 Search Integration** - Upgraded tool search from substring matching to BM25 relevance ranking
  - Uses `wink-bm25-text-search` library for proper probabilistic information retrieval
  - Field-weighted search: name (3x), category (2x), description (1x), examples (0.5x)
  - Text preprocessing with stemming, lowercasing, and negation propagation
  - Falls back to substring search if BM25 index not yet built
- **Deferred Tool Loading** - Implements Anthropic's Tool Search Tool pattern
  - Only 7 core tools loaded initially (reduces token usage ~85%)
  - Tools discovered via `qsv_search_tools` are dynamically added to tool list
  - Core tools (always loaded): `qsv_search_tools`, `qsv_config`, `qsv_set_working_dir`, `qsv_get_working_dir`, `qsv_list_files`, `qsv_pipeline`, `qsv_command`
  - Searched tools are marked as loaded and appear in subsequent ListTools responses

### Changed
- **SkillLoader BM25 Integration** - `search()` method now uses BM25 with limit parameter
  - `isBM25Indexed()` method to check if index is ready
  - BM25 index built automatically after `loadAll()`
- **handleSearchToolsCall** - Now marks found tools as loaded for deferred loading pattern

### Dependencies
- Added `wink-bm25-text-search` ^3.0.0 (MIT licensed) for BM25 search algorithm
- Added `wink-nlp-utils` ^2.1.0 for text preprocessing (stemming, tokenization)

## [15.2.0] - 2026-01-31

### Added
- **Dataset Profiling** - New `qsv_data_profile` tool profiles CSV files to help Claude make informed decisions
  - Uses `qsv frequency --toon` to generate column statistics in TOON format (token-efficient for LLMs)
  - Shows data types, cardinality, uniqueness_ratio, null counts, sparsity, sort_order, and value distributions
  - Helps Claude optimize operations across multiple commands:
    - `sqlp`: Choose optimal JOIN order, GROUP BY columns, WHERE selectivity
    - `joinp`: Determine optimal table order (smaller cardinality on right)
    - `frequency`: Identify high-cardinality columns (`<ALL_UNIQUE>`) to exclude
    - `dedup`: Check if uniqueness_ratio=1 (dedup would be a no-op for that key)
    - `sort`: Check if data is already sorted (sort_order field)
    - `pivotp`: Verify pivot column cardinality to avoid overly wide output
- **Profile Caching** - Configurable cache for TOON profiles to avoid redundant profiling
  - `QSV_MCP_PROFILE_CACHE_ENABLED` - Enable/disable caching (default: true)
  - `QSV_MCP_PROFILE_CACHE_SIZE_MB` - Maximum cache size (default: 10 MB)
  - `QSV_MCP_PROFILE_CACHE_TTL_MS` - Cache TTL (default: 1 hour)
- **Profile-Aware Tool Guidance** - Tool descriptions now include 📊 hints recommending `qsv_data_profile` first

### Changed
- **Documentation Reorganization** - Consolidated markdown files into organized `docs/` subdirectories
  - `docs/guides/` - User guides (QUICK_START, CLAUDE_CODE, DESKTOP_EXTENSION, FILESYSTEM_USAGE)
  - `docs/reference/` - Technical reference (AUTO_UPDATE, CI, SKILLS_API, UPDATE_SYSTEM)
  - `docs/desktop/` - Desktop extension docs (README-MCPB)
  - Root now contains only README.md, README-MCP.md, CLAUDE.md, and CHANGELOG.md

## [15.1.1] - 2026-01-28

### Changed
- **Skill Version Sync** - Updated all 56 skill JSON files to version 15.1.1 to align with MCP server release
- **Documentation Update** - Revised README-MCP.md installation instructions to reference latest MCPB version 15.1.1
- `sniff` is now properly recognized as a METADATA_COMMAND (i.e. uses stdout as they're short outputs)

## [15.1.0] - 2026-01-27

### Changed
- **Simplified Tool Guidance** - Removed redundant feature requirement hints (Polars, Luau) from tool descriptions
- **DuckDB Fallback** - Added guidance to use DuckDB as an alternative when sqlp encounters errors with complex queries
- **Expanded Error Prevention** - Added cat, dedup, sort, and searchset to commands with common mistake warnings
- **Streamlined Descriptions** - Removed verbose optimization hints that are now handled automatically

## [15.0.0] - 2026-01-26

### Added
- **Tool Search Support** - New `qsv_search_tools` for discovering qsv commands by keyword, category, or regex
- **Expose-All-Tools Mode** - Auto-detects Claude clients (Desktop, Code, Cowork) for automatic tool exposure
- **US Census MCP Integration** - Census MCP server awareness with integration guides
- **Agent-Understandable Examples** - Improved usage examples optimized for AI agent comprehension

### Changed
- **Token Optimization** - 66-76% reduction in tool description token usage
- **Streaming Executor** - Uses `spawn` instead of `execFileSync` for better output handling
- **Output Size Limits** - 50MB stdout limit prevents memory issues on large outputs
- **Added `cat` and `geocode` to common tools** - More robust subcommand handling

### Fixed
- Critical MCP server stability errors resolved
- Windows EPERM retry logic with exponential backoff for file locking
- Pass working directory to spawned qsv processes
- Cross-platform test runner improvements

### Removed
- qsv UI commands that are not useful for MCP server (e.g., `lens`, `prompt`)

## [14.1.0] - 2026-01-13

### Added
- Versioned MCPB packaging - `.mcpb` files now include version in filename (e.g., `qsv-mcp-server-14.1.0.mcpb`)
- Version display in packaging script output for better release tracking
- Retry logic with exponential backoff for Windows EPERM errors in cache save operations

### Changed
- Optimized tool definition token consumption by 66-76% through more concise descriptions
- Removed `test_file` fields from skill JSON files to reduce token usage
- MCPB packaging script now reads version from `package.json` automatically

### Fixed
- Resolved critical MCP server errors affecting stability
- Removed redundant semicolons in code for cleaner formatting
- Fixed flaky Windows CI test by adding retry logic for file rename operations (EPERM errors)

## [14.0.0] - 2026-01-12

### Added
- **MCP Desktop Extension (MCPB)** - One-click installation bundle for Claude Desktop
  - Auto-detection of qsv binary path
  - Template variable expansion (`$HOME`, `${HOME}`) in configuration paths
  - Cross-platform support (macOS, Windows, Linux)
  - User-friendly installation workflow
- **Enhanced Tool Descriptions** - Intelligent guidance system for optimal tool selection
  - 💡 USE WHEN - Specific use-case recommendations
  - 📋 COMMON PATTERNS - Workflow patterns and command combinations
  - ⚠️ CAUTION - Memory limits, file size constraints, feature requirements
  - 🚀 PERFORMANCE - Index acceleration tips and cache strategies
- **Stats Cache Auto-Generation** - Automatically enables `--stats-jsonl` when running stats command
- **Production CI/CD** - Comprehensive testing across Node.js 20, 22, 24 on all platforms
- **Update Checker** - Monitors qsv binary versions and notifies of available updates
- **qsv Command Detection** - Automatically detects available qsv commands at runtime
- **Total Memory Context** - Exposes system memory information to help LLM with planning
- **Graceful Shutdown** - Proper cleanup and shutdown handling for MCP server
- **MCP Prompts** - Welcome message and examples prompt for better user onboarding
- Comprehensive documentation in `README-MCPB.md` for Desktop Extension
- Claude Code integration guide in `CLAUDE_CODE.md`

### Changed
- **Token Optimization** - Concise descriptions extracted from README command table instead of verbose USAGE text
- **Security Enhancement** - Replaced `execSync` with `execFileSync` to prevent command injection attacks
- Improved file metadata display when listing supported files
- Enhanced installer experience with better validation and error messages
- Optimized for local file access with improved directory restrictions
- More robust output processing using temp output files and intelligent stdout handling
- Improved error handling and validation throughout codebase
- Updated to `@modelcontextprotocol/sdk` v1.25.2

### Fixed
- Cross-platform test runner compatibility for Node.js 20
- Windows-specific CI test issues
- Promise-based deduplication for metadata cache to prevent race conditions
- Lock file cleanup in converted file cache system
- Template variable expansion in config paths
- Manifest.json compliance with MCP Bundle spec v0.3
- Various issues identified in GitHub Copilot reviews

### Removed
- `applydp` skill (deprecated command)
- Old Phase implementation comments from LIFO converted file cache
- Unnecessary null byte checks
- Unreachable code after cache size cap implementation

## [13.0.0 to 14.0.0] - Development Phase

### Added
- **Initial MCP Server Implementation** - Full Model Context Protocol server for qsv
  - 25 MCP Tools: 20 common commands + 1 generic + 1 pipeline + 3 filesystem tools
  - Natural language interface for all 67 qsv commands
  - Local file access with directory restrictions via `QSV_MCP_ALLOWED_DIRS`
- **Skills Auto-Generation System**
  - Integrated `qsv --update-mcp-skill` command (requires `mcp` feature flag)
  - Automatic parsing of qsv USAGE text using qsv-docopt
  - Performance hint extraction (📇 indexed, 🤯 memory-intensive, 😣 proportional)
  - Concise descriptions from README command table
- **Multi-Format Support**
  - Native: CSV, TSV, SSV, Snappy-compressed variants
  - Auto-converted: Excel (.xls, .xlsx, .xlsm, .xlsb), OpenDocument (.ods), JSONL/NDJSON
  - Transparent file conversion with format auto-detection
- **Pipeline System** - Chain multiple qsv commands into efficient workflows
  - Automatic intermediate file management
  - Automatic indexing between steps
  - Atomic operations with rollback on failure
  - Performance optimization
- **Converted File Manager**
  - LIFO (Last In, First Out) cache for converted files
  - Configurable cache size (default 1GB, range 0.1-100GB)
  - Automatic cleanup of oldest conversions
  - Conversion metadata tracking
- **Filesystem Tools**
  - `qsv_list_files` - List tabular data files in directories
  - `qsv_set_working_dir` - Change working directory
  - `qsv_get_working_dir` - Get current working directory
- **Resource Limits** - DoS prevention and resource management
  - Operation timeout (default 120s)
  - Max file listings (default 1000)
  - Max pipeline steps (default 50)
  - Max concurrent operations (default 10)
- **20 Common Command Tools**
  - `qsv_select`, `qsv_stats`, `qsv_frequency`, `qsv_search`, `qsv_sort`
  - `qsv_dedup`, `qsv_join`, `qsv_count`, `qsv_headers`, `qsv_slice`
  - `qsv_apply`, `qsv_rename`, `qsv_schema`, `qsv_validate`, `qsv_sample`
  - `qsv_moarstats`, `qsv_index`, `qsv_template`, `qsv_diff`, `qsv_cat`
- **Generic Command Tool** - `qsv_command` for remaining 47 qsv commands
- Configuration system with environment variables
- Automated installation script (`scripts/install-mcp.js`)
- MCPB packaging script (`scripts/package-mcpb.js`)
- Comprehensive test suite with cross-platform support
- Example scripts demonstrating usage patterns

### Changed
- Architecture optimized for local file access
- Improved qsv binary discovery with timeout
- Enhanced error messages for better troubleshooting
- More robust parameter handling and validation
- Smart pagination per MCP specification
- Deterministic example generation with IndexMap
- Shell-safe argument formatting for CLI commands

### Security
- Command injection prevention via `execFileSync`
- Directory access control with path validation
- Symlink resolution and `..` traversal prevention
- Resource limits to prevent DoS attacks
- Binary trust verification requirements

### Documentation
- Added comprehensive `README-MCP.md` for MCP Server
- Added `CLAUDE.md` with development guidelines
- Added `FILESYSTEM_USAGE.md` for file operations
- Added `AUTO_UPDATE.md` for update system
- Added design documentation in `docs/design/`
- Added API documentation for Agent Skills

## Version Numbering

The qsv Agent Skills project follows qsv's version numbering scheme. Version numbers match the qsv release they are designed to work with:

- **14.0.x** - Compatible with qsv 14.0.x
- **13.0.x** - Compatible with qsv 13.0.x

Patch versions (x.y.Z) may be released independently for bug fixes and minor improvements to the MCP server without requiring a qsv update.

## Links

- [qsv Repository](https://github.com/dathere/qsv)
- [MCP Specification](https://modelcontextprotocol.io/)
- [Claude Desktop](https://claude.ai/desktop)
- [NPM Package](https://www.npmjs.com/package/@qsv/agent-skills) (future)

---

**Note**: This changelog covers changes to the qsv Agent Skills / MCP Server component specifically. For changes to the main qsv toolkit, see the [qsv CHANGELOG](../../CHANGELOG.md).
