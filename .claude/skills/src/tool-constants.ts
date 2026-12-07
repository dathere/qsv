/**
 * Pure constants for MCP tool definitions and handlers.
 * Zero internal dependencies — this module can be imported by any other module.
 */

// ── Pipeline Metadata (for reproducibility manifest) ─────────────────────────

/**
 * Well-known Symbols for attaching pipeline metadata to MCP tool results.
 * Symbol properties are invisible to JSON.stringify, so they never leak
 * into the MCP protocol response.
 */
export const PIPELINE_METADATA = Symbol.for("qsv.pipelineMetadata");
export const FINAL_OUTPUT_FILE = Symbol.for("qsv.finalOutputFile");

/**
 * Metadata about a tool invocation's inputs/outputs, attached to the result
 * via the PIPELINE_METADATA symbol so the server can record it in the manifest.
 */
export interface PipelineMetadata {
  inputFile?: string;
  outputFile?: string;
  commandLine?: string;
  durationMs?: number;
  success: boolean;
  additionalInputFiles?: Array<{ file: string; param: string }>;
}

/**
 * Maximum length for qsv_log messages (in characters).
 * Messages exceeding this limit are truncated and suffixed with an
 * ellipsis ("…") so downstream readers can tell the message was cut.
 */
export const MAX_LOG_MESSAGE_LEN = 4096;

/**
 * Commands that always return full CSV data and should use temp files
 */
export const ALWAYS_FILE_COMMANDS = new Set([
  "stats",
  "moarstats",
  "frequency",
  "slice",
  "sample",
  "template",
  "geocode",
  "sort",
  "dedup",
  "join",
  "joinp",
  "select",
  "search",
  "searchset",
  "schema",
  "validate",
  "diff",
  "cat",
  "transpose",
  "partition",
  "split",
  "explode",
  "pseudo",
  "rename",
  "replace",
  "datefmt",
  "reverse",
  "safenames",
  "sqlp",
  "pivotp",
  "timebucketp",
  "pragmastat",
  "tojsonl",
  "viz",
  // output size follows -n, not the input's size (and --model has no input)
  "synthesize",
]);

/**
 * Commands that return small metadata (not full CSV) and should use stdout
 */
export const METADATA_COMMANDS = new Set(["count", "headers", "index", "sniff"]);

/** Commands whose output is NOT tabular CSV — skip TSV conversion */
export const NON_TABULAR_COMMANDS = new Set([
  ...METADATA_COMMANDS,  // count, headers, index, sniff
  "tojsonl",             // JSONL output
  "template",            // Free-form text
  "schema",              // JSON Schema output
  "validate",            // Validation messages, not CSV data
  "describegpt",         // Markdown output (data dictionaries, descriptions, tags)
  "viz",                 // Interactive HTML chart/Data Schematic artifact
]);

/** Binary output formats (sqlp, synthesize) that should never get a .tsv extension */
export const BINARY_OUTPUT_FORMATS = new Set(["parquet", "arrow", "avro"]);

/**
 * Options that accept file paths as input (read from).
 * Values are resolved to absolute paths via filesystemProvider.resolvePath().
 */
export const FILE_PATH_INPUT_OPTIONS = new Set([
  "--context-file",
  "--dictionary-context",
  "--globals-json",
  "--markdown-template",
  "--prompt-file",
  "--sas7bcat",
  "--template-file",
]);

/**
 * Options that accept file paths as output (written to).
 * Values are resolved to absolute paths via filesystemProvider.resolvePath()
 * and checked against reserved cache paths.
 */
export const FILE_PATH_OUTPUT_OPTIONS = new Set([
  "--dupes-output",
  "--export-prompt",
  "--keys-output",
  "--report",
  "--sarif",
  "--save-model",
  "--save-urlsample",
  "--sketch-out",
  "--sql-results",
  "--stats-csv",
  "--unmatched-output",
  "--valid-output",
]);

/**
 * Options naming a directory, which the command creates if needed (so only the
 * nearest existing ancestor has to exist). Resolved like the two sets above.
 */
export const OTHER_PATH_OPTIONS = new Set([
  "--cache-dir",
  "--disk-cache-dir",
  "--temp-dir",
  "--tmp-dir",
]);

/** Options holding a comma-separated list of local file paths. */
export const PATH_LIST_OPTIONS = new Set(["--join-inputs", "--sketch-in"]);

/** Options whose value is an ordinary string, or a local file path after a `file:` prefix. */
export const FILE_PREFIX_OPTIONS = new Set(["--freq-options", "--stats-options"]);

/**
 * Options and positional args that take a local path or one of the remote or
 * remote forms the command documents (left as is). Any other value is
 * resolved as a local path.
 */
export const PATH_OR_REMOTE: Readonly<Record<string, RegExp>> = {
  "--dictionary": /^$/,
  "--geojson": /^https?:\/\//i,
  "--tag-vocab": /^(https?|ckan|dathere):\/\//i,
  "destination": /^(postgres(ql)?:\/\/|env=)/i,
  "json-schema": /^https?:\/\//i,
};

/**
 * PATH_OR_REMOTE options that also take a bare-word selector, such as viz's
 * `auto`, `infer`, `census:county@2021` or a shortcut name. A bare word (no
 * `.`, `/` or `\`, and not a Windows drive) stays a selector unless a file by
 * that name exists, since qsv opens the file first.
 */
export const SELECTOR_OPTIONS = new Set(["--dictionary", "--geojson"]);

/** Path options that only one command has; the same flag means something else elsewhere. */
export const COMMAND_PATH_OPTIONS: Readonly<Record<string, ReadonlySet<string>>> = {
  synthesize: new Set(["--model"]),
};

/**
 * Options whose value becomes part of an output filename inside a directory
 * the server has resolved, so it must not contain a path separator or `..`.
 */
export const FILENAME_PART_OPTIONS = new Set([
  "--filename",
  "--invalid",
  "--outfilename",
  "--table",
  "--valid",
]);

/** Short flags of path options, per command (`-o` is `--output` everywhere). */
export const SHORT_PATH_FLAGS: Readonly<Record<string, Readonly<Record<string, string>>>> = {
  dedup: { "-D": "--dupes-output" },
  extdedup: { "-D": "--dupes-output" },
  luau: { "-B": "--begin", "-E": "--end" },
  moarstats: { "-J": "--join-inputs" },
  template: { "-J": "--globals-json", "-t": "--template-file" },
  to: { "-c": "--stats-csv" },
};

/** Positional args (not typed "file" in the skill JSONs) that name a directory the command creates. */
export const DIRECTORY_PATH_ARGS = new Set(["outdir"]);

/**
 * Check if the command+params produce binary output (not tabular text).
 * Used to skip auto temp file creation and prevent .tsv extensions for
 * binary formats (parquet/arrow/avro, and writestat's SPSS/Stata/SAS files)
 * that can't be read back as UTF-8.
 */
export function isBinaryOutputFormat(commandName: string, params: Record<string, unknown>): boolean {
  if (commandName === "writestat") return true;
  return (commandName === "sqlp" || commandName === "synthesize") &&
    BINARY_OUTPUT_FORMATS.has(String(params.format ?? "").toLowerCase());
}

/**
 * Input file size threshold (in bytes) for auto temp file
 */
export const LARGE_FILE_THRESHOLD_BYTES = 10 * 1024 * 1024; // 10MB

/**
 * Maximum size for MCP response (in bytes)
 * Outputs larger than this will be saved to working directory instead of returned directly
 * Claude Desktop has a 1MB limit, so we use 850KB to stay safely under
 */
export const MAX_MCP_RESPONSE_SIZE = 850 * 1024; // 850KB - safe for Claude Desktop (< 1MB limit)

/**
 * 13 most essential qsv commands exposed as individual MCP tools
 * Optimized for token efficiency while maintaining high-value tool access
 *
 * Commands promoted to CORE_TOOLS (always loaded):
 * stats, index
 *
 * Commands moved to qsv_command generic tool:
 * join, sort, dedup, rename, validate, sample, template, diff, schema
 */
/**
 * Core tools that are always available (defer_loading: false).
 * These are the essential utility tools that enable tool discovery and session management,
 * plus the `index` and `stats` command tools, which are promoted into the core set.
 *
 * Lives here rather than in mcp-server.ts so tests can import the REAL set: mcp-server.ts calls
 * main() at module scope, so importing it would start a server, which is why test files had been
 * keeping hand-maintained copies of this array.
 */
export const CORE_TOOLS = [
  "qsv_search_tools",
  "qsv_config",
  "qsv_set_working_dir",
  "qsv_get_working_dir",
  "qsv_browse_directory",
  "qsv_list_files",
  "qsv_log",
  "qsv_command",
  "qsv_to_parquet",
  "qsv_index",
  "qsv_stats",
] as const;

/**
 * The one CORE_TOOLS entry that is NOT registered unconditionally: it appears only when MCP Apps
 * are enabled AND the connected client supports them.
 */
export const APP_ONLY_CORE_TOOL = "qsv_browse_directory";

/**
 * How many core tools a session actually exposes.
 *
 * Derived, never a literal: CORE_TOOLS holds 11 entries but only 10 register unconditionally,
 * and MCP Apps are enabled by DEFAULT (QSV_MCP_ENABLE_APPS), gated only on client support -- so
 * an app-capable client really does get 11. Hardcoding 10 made the mode logs contradict the
 * server's own "Registered N tools" line for exactly those clients.
 */
export function coreToolCount(appToolExposed: boolean): number {
  return CORE_TOOLS.filter((name) => name !== APP_ONLY_CORE_TOOL || appToolExposed).length;
}

export const COMMON_COMMANDS = [
  "select", // Column selection (most frequently used)
  "moarstats", // Comprehensive statistics with data type inference
  "search", // Pattern-based filtering
  "frequency", // Value distribution
  "headers", // Header operations (quick discovery)
  "count", // Row counting (instant with index)
  "slice", // Row selection
  "sniff", // Format detection (referenced by all command workflows)
  "sqlp", // SQL queries (Polars engine)
  "joinp", // High-performance joins (Polars engine)
  "cat", // Concatenate CSV files (rows/columns)
  "geocode", // Geocoding operations
  "describegpt", // AI-powered data description and documentation
] as const;

/**
 * Keep only the commands the qsv binary on this host actually supports.
 *
 * `availableCommands` is `undefined` when binary probing did not produce a command list; in that
 * case every command is kept, because suppressing all tools on a failed probe is worse than
 * offering one that may error on use. An EMPTY array is a real answer ("no commands available")
 * and filters everything out -- so the check is `undefined`, not falsiness.
 *
 * Order follows `commands`, not `availableCommands`: tool registration order is user-visible.
 *
 * Returns just the surviving list, which is all the server needs; a caller wanting the
 * complement can filter `commands` against the result.
 */
export function filterAvailableCommands(
  availableCommands: readonly string[] | undefined,
  commands: readonly string[] = COMMON_COMMANDS,
): string[] {
  if (availableCommands === undefined) return [...commands];
  return commands.filter((cmd) => availableCommands.includes(cmd));
}

/**
 * Tools that must NOT trigger the first-use working-directory elicitation.
 *
 * Configuration, discovery and logging tools: prompting for a working directory before the user
 * can even inspect or set one would deadlock the very tools that resolve the prompt.
 */
export const ELICITATION_EXEMPT_TOOLS = new Set([
  "qsv_config",
  "qsv_setup",
  "qsv_log",
  "qsv_search_tools",
  "qsv_set_working_dir",
  "qsv_get_working_dir",
  "qsv_browse_directory",
]);

/** Valid entry types for qsv_log */
export const LOG_ENTRY_TYPES = new Set([
  "agent_reasoning",
  "agent_action",
  "result_summary",
  "note",
]);

/**
 * Auto-indexing threshold in MB
 */
export const AUTO_INDEX_SIZE_MB = 10;

/**
 * Grace period (ms) between SIGTERM and SIGKILL when killing timed-out processes.
 */
export const KILL_GRACE_PERIOD_MS = 1000;

/**
 * Default max output size per stdout/stderr stream (50 MB).
 * Used by spawn-utils, executor, and config as the baseline cap.
 */
export const DEFAULT_MAX_OUTPUT_SIZE = 50 * 1024 * 1024;

/**
 * Max stderr buffer for lightweight helper processes (DuckDB, Parquet bridge).
 * Smaller than DEFAULT_MAX_OUTPUT_SIZE since these are short-lived validation
 * or conversion processes, not full data pipelines.
 */
export const MAX_HELPER_STDERR_SIZE = 1024 * 1024; // 1 MB

/**
 * Timeout for binary validation (qsv --version, duckdb --version).
 */
export const BINARY_VALIDATION_TIMEOUT_MS = 5000;


/**
 * Home-relative directories that should never be browsed or used as the
 * working directory. Covers SSH/GPG/cloud-CLI credential stores, K8s configs,
 * password managers, the Docker daemon socket directory, and login/agent
 * autostart locations (LaunchAgents, systemd user units, XDG autostart, the
 * Windows Startup folder, fish config, Claude Code's ~/.claude).
 *
 * Enforced by `mcp-server.handleBrowseDirectory`,
 * `FilesystemResourceProvider.setWorkingDirectory` and
 * `FilesystemResourceProvider.resolvePath` (every input/output path), all via
 * `findSensitiveHomeEntry` so the entry points can't drift apart.
 */
export const SENSITIVE_HOME_DIRS = [
  ".ssh",
  ".gnupg",
  ".gpg",
  ".pki",
  ".aws",
  ".azure",
  ".config/gcloud",
  ".kube",
  ".password-store",
  ".local/share/keyrings",
  ".docker",
  ".config/gh",
  // writing here runs code at login / on the next agent session
  "Library/LaunchAgents",
  ".config/systemd",
  ".config/autostart",
  ".config/fish",
  "AppData/Roaming/Microsoft/Windows/Start Menu/Programs/Startup",
  ".claude",
];

/**
 * Home-relative files that must never be read or written through an MCP path
 * argument (`input_file`, `output_file`, ...). Shell startup files are code
 * execution if overwritten; the rest hold credentials that a read would leak.
 * Enforced by `FilesystemResourceProvider.resolvePath` alongside
 * SENSITIVE_HOME_DIRS.
 */
export const SENSITIVE_HOME_FILES = [
  ".bashrc",
  ".bash_profile",
  ".bash_login",
  ".bash_logout",
  ".profile",
  ".zshrc",
  ".zshenv",
  ".zprofile",
  ".zlogin",
  ".zlogout",
  ".gitconfig",
  ".git-credentials",
  ".netrc",
  ".npmrc",
  ".pypirc",
];


/**
 * Whether the host filesystem is case-insensitive.
 *
 * macOS (APFS by default) and Windows treat paths case-insensitively even
 * though Node returns them with their original case. SENSITIVE_HOME_DIRS
 * matching and allowed-dir prefix checks must therefore lowercase both sides
 * on those platforms.
 *
 * Cached at module load so platform isn't re-evaluated on every comparison.
 */
export const PLATFORM_CASE_INSENSITIVE_FS =
  process.platform === "darwin" || process.platform === "win32";

/**
 * Lowercase a path on case-insensitive filesystems, return it unchanged
 * elsewhere. Shared helper so the (case-fold) pattern isn't duplicated at
 * every SENSITIVE_HOME_DIRS check site.
 */
export function normalizeForCaseFs(path: string): string {
  if (PLATFORM_CASE_INSENSITIVE_FS) {
    return path.toLowerCase();
  }
  return path;
}
