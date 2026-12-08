/**
 * Centralized Configuration
 *
 * Manages all configurable settings with environment variable support.
 * Supports both legacy MCP server and Desktop Extension modes.
 */

import { homedir, tmpdir } from "node:os";
import { join } from "node:path";
import { execFileSync } from "node:child_process";
import { statSync } from "node:fs";
import { compareVersions, getErrorMessage } from "./utils.js";
import { DEFAULT_MAX_OUTPUT_SIZE, BINARY_VALIDATION_TIMEOUT_MS } from "./tool-constants.js";
import { resolveProjectRoot, readMinimumQsvVersionFromManifest } from "./version.js";

/**
 * Expand template variables in strings
 * Supports: ${HOME}, ${USERPROFILE}, ${DESKTOP}, ${DOCUMENTS}, ${DOWNLOADS}, ${TEMP}, ${TMPDIR}, ${PWD}
 */
export function expandTemplateVars(value: string): string {
  if (!value) return value;

  const home = homedir();
  const temp = tmpdir();
  const vars: Record<string, string> = {
    HOME: home,
    USERPROFILE: home,
    DESKTOP: join(home, "Desktop"),
    DOCUMENTS: join(home, "Documents"),
    DOWNLOADS: join(home, "Downloads"),
    TEMP: temp,
    TMPDIR: temp,
    PWD: process.cwd(),
  };

  return value.replace(/\$\{(\w+)\}/g, (match, key: string) => vars[key] ?? match);
}

/**
 * Parse numeric value from environment variable with validation
 * Supports both integer and float parsing via the parser parameter
 */
function parseNumericEnv(
  envVar: string,
  defaultValue: number,
  parser: (s: string) => number,
  opts?: { min?: number; max?: number },
): number {
  const value = process.env[envVar];
  if (!value) return defaultValue;

  const parsed = parser(value);
  if (isNaN(parsed) || !Number.isFinite(parsed)) {
    console.error(
      `[Config] Invalid value for ${envVar}: ${value}, using default: ${defaultValue}`,
    );
    return defaultValue;
  }

  if (opts?.min !== undefined && parsed < opts.min) {
    console.error(
      `[Config] Value for ${envVar} (${parsed}) is below minimum (${opts.min}), using default: ${defaultValue}`,
    );
    return defaultValue;
  }

  if (opts?.max !== undefined && parsed > opts.max) {
    console.error(
      `[Config] Value for ${envVar} (${parsed}) exceeds maximum (${opts.max}), using default: ${defaultValue}`,
    );
    return defaultValue;
  }

  return parsed;
}

/** Parse integer from environment variable with validation */
function parseIntEnv(envVar: string, defaultValue: number, min?: number, max?: number): number {
  return parseNumericEnv(envVar, defaultValue, (s) => {
    const n = parseInt(s, 10);
    if (!Number.isSafeInteger(n)) return NaN; // reject unsafe integers
    return n;
  }, { min, max });
}

/** Parse float from environment variable with validation */
function parseFloatEnv(envVar: string, defaultValue: number, min?: number, max?: number): number {
  return parseNumericEnv(envVar, defaultValue, parseFloat, { min, max });
}

/**
 * Regular expression to detect unexpanded template variables from Claude Desktop
 * Matches ${user_config.*} patterns that indicate an empty/unset configuration field
 */
const UNEXPANDED_TEMPLATE_REGEX = /\$\{user_config\.[^}]+\}/;

/**
 * Get string from environment variable with default
 * Expands template variables like ${HOME}, ${USERPROFILE}, etc.
 * Uses nullish coalescing (??) to allow empty strings while falling back for undefined/null
 * Also treats empty strings and unexpanded template vars as missing values for user convenience
 */
function getStringEnv(envVar: string, defaultValue: string): string {
  const value = process.env[envVar];
  // Treat empty string, null, undefined, or unexpanded template as missing - use default
  // Unexpanded template happens when Claude Desktop config field is empty
  if (!value || value.trim() === "" || UNEXPANDED_TEMPLATE_REGEX.test(value)) {
    return expandTemplateVars(defaultValue);
  }
  return expandTemplateVars(value);
}

/**
 * Get string array from environment variable (split by delimiter)
 * Expands template variables in each path
 */
function getStringArrayEnv(
  envVar: string,
  defaultValue: string[],
  delimiter: string,
): string[] {
  const value = process.env[envVar];
  if (!value) return defaultValue;
  return value
    .split(delimiter)
    .filter((s) => s.length > 0)
    .map((s) => expandTemplateVars(s));
}

/**
 * Get platform-appropriate path delimiter
 */
function getPathDelimiter(): string {
  return process.platform === "win32" ? ";" : ":";
}

/**
 * Parse boolean from environment variable
 */
function getBooleanEnv(envVar: string, defaultValue: boolean): boolean {
  const value = process.env[envVar];
  if (!value) return defaultValue;

  const lower = value.toLowerCase();
  if (lower === "true" || lower === "1" || lower === "yes") return true;
  if (lower === "false" || lower === "0" || lower === "no") return false;

  console.error(
    `[Config] Invalid boolean value for ${envVar}: ${value}, using default: ${defaultValue}`,
  );
  return defaultValue;
}

/**
 * Parse optional boolean from environment variable
 * Returns undefined if not set, allowing auto-detection behavior
 */
function getOptionalBooleanEnv(envVar: string): boolean | undefined {
  const value = process.env[envVar];
  if (!value || value.trim() === "") return undefined;

  const lower = value.toLowerCase();
  if (lower === "true" || lower === "1" || lower === "yes") return true;
  if (lower === "false" || lower === "0" || lower === "no") return false;

  console.error(
    `[Config] Invalid boolean value for ${envVar}: ${value}, treating as unset`,
  );
  return undefined;
}

/**
 * Minimum required qsv version.
 *
 * Sourced at module load from manifest.json's
 * `_meta["com.dathere.qsv"].minimum_qsv_version` field — the single source of
 * truth shared with the cowork SessionStart hook. If the manifest can't be
 * read (e.g. a broken packaging), we log and fall back to "0.0.0" so the
 * server still starts; the version check will then be a no-op rather than a
 * crash. Update the floor by editing manifest.json, not this file.
 */
function loadMinimumQsvVersion(): string {
  const version = readMinimumQsvVersionFromManifest(resolveProjectRoot());
  if (version) return version;
  console.error(
    "[Config] Could not read _meta.com.dathere.qsv.minimum_qsv_version from manifest.json — " +
      "falling back to '0.0.0' (qsv version check effectively disabled). " +
      "This usually indicates a packaging error.",
  );
  return "0.0.0";
}

export const MINIMUM_QSV_VERSION = loadMinimumQsvVersion();

/**
 * Validation result interface
 */
export interface QsvValidationResult {
  valid: boolean;
  version?: string;
  path?: string;
  error?: string;
  totalMemory?: string; // e.g., "64.00 GiB"
  totalMemoryBytes?: number; // Numeric value in bytes for comparisons
  polarsVersion?: string; // e.g., "0.53.0" — present when Polars is enabled
  availableCommands?: string[]; // List of available qsv commands
  commandCount?: number; // Number of installed commands
}

// Global diagnostic info for auto-detection
let lastDetectionDiagnostics: {
  whichAttempted: boolean;
  whichResult?: string;
  whichError?: string;
  locationsChecked: Array<{
    path: string;
    exists: boolean;
    isFile?: boolean;
    executable?: boolean;
    error?: string;
    version?: string;
  }>;
} = {
  whichAttempted: false,
  locationsChecked: [],
};

/**
 * Get diagnostic information about the last auto-detection attempt
 */
export function getDetectionDiagnostics() {
  return lastDetectionDiagnostics;
}

/**
 * Yield candidate absolute paths to a qsv binary, in preference order:
 * 1. Every PATH match from 'which -a' ('where' on Windows) for qsvmcp, then qsv
 * 2. Common installation locations that run `--version`
 */
function* qsvBinaryCandidates(): Generator<string> {
  // Reset diagnostics
  lastDetectionDiagnostics = {
    whichAttempted: true,
    locationsChecked: [],
  };
  const seen = new Set<string>();

  // Try using which/where first — prefer qsvmcp, then fall back to qsv. Every
  // PATH match is a candidate (`where` lists them all; `which` needs -a), so an
  // outdated copy earlier on PATH doesn't hide a compatible one of the same name.
  const isWindows = process.platform === "win32";
  for (const binName of ["qsvmcp", "qsv"]) {
    let paths: string[] = [];
    try {
      const result = execFileSync(isWindows ? "where" : "which", isWindows ? [binName] : ["-a", binName], {
        encoding: "utf8",
        stdio: ["ignore", "pipe", "ignore"],
      });
      paths = result.trim().split(/\r?\n/); // Trim full output first, then split for Windows \r\n
    } catch (error: unknown) {
      // Preserve errors from all attempts for diagnostics
      const errMsg = getErrorMessage(error);
      lastDetectionDiagnostics.whichError = lastDetectionDiagnostics.whichError
        ? `${lastDetectionDiagnostics.whichError}; ${binName}: ${errMsg}`
        : `${binName}: ${errMsg}`;
    }
    for (const path of paths) {
      if (path && !seen.has(path)) {
        seen.add(path);
        lastDetectionDiagnostics.whichResult ??= path;
        yield path;
      }
    }
  }

  // Check common installation locations
  // This helps when running in desktop apps (like Claude Desktop) that don't have full PATH
  const commonLocations =
    process.platform === "win32"
      ? [
        "C:\\Program Files\\qsv\\qsvmcp.exe",
        "C:\\Program Files\\qsv\\qsv.exe",
        "C:\\qsv\\qsvmcp.exe",
        "C:\\qsv\\qsv.exe",
        join(homedir(), "scoop", "shims", "qsvmcp.exe"),
        join(homedir(), "scoop", "shims", "qsv.exe"),
        join(homedir(), "AppData", "Local", "Programs", "qsv", "qsvmcp.exe"),
        join(homedir(), "AppData", "Local", "Programs", "qsv", "qsv.exe"),
      ]
      : [
        "/usr/local/bin/qsvmcp",
        "/usr/local/bin/qsv",
        "/opt/homebrew/bin/qsvmcp", // Apple Silicon homebrew
        "/opt/homebrew/bin/qsv",
        "/usr/bin/qsvmcp",
        "/usr/bin/qsv",
        join(homedir(), ".cargo", "bin", "qsvmcp"),
        join(homedir(), ".cargo", "bin", "qsv"),
        join(homedir(), ".local", "bin", "qsvmcp"),
        join(homedir(), ".local", "bin", "qsv"),
      ];

  // Try each common location
  for (const location of commonLocations) {
    if (seen.has(location)) continue;
    const diagnostic: {
      path: string;
      exists: boolean;
      isFile?: boolean;
      executable?: boolean;
      error?: string;
      version?: string;
    } = { path: location, exists: false };
    let runs = false;

    try {
      // Check if file exists and is executable
      const stats = statSync(location);
      diagnostic.exists = true;
      diagnostic.isFile = stats.isFile();

      if (stats.isFile()) {
        // Verify it's actually qsv by trying to run it
        try {
          const versionOutput = execFileSync(location, ["--version"], {
            encoding: "utf8",
            stdio: ["ignore", "pipe", "ignore"],
            timeout: BINARY_VALIDATION_TIMEOUT_MS,
          });
          diagnostic.executable = true;
          diagnostic.version = versionOutput.split(/\r?\n/)[0]?.trim();
          runs = true;
        } catch (execError) {
          diagnostic.executable = false;
          diagnostic.error =
            execError instanceof Error ? execError.message : String(execError);
        }
      }
    } catch (statError) {
      diagnostic.error =
        statError instanceof Error ? statError.message : String(statError);
    }

    lastDetectionDiagnostics.locationsChecked.push(diagnostic);
    if (runs) {
      seen.add(location);
      yield location;
    }
  }
}

/**
 * Pick the first candidate that validates, so an outdated binary found first
 * (e.g. an old qsvmcp on PATH) doesn't shadow a compatible one found later.
 * With none valid, returns the first candidate and its failed validation, so the
 * error names the binary the user most likely meant; null when there are none.
 * Candidates are consumed lazily: nothing after the first valid one is probed.
 */
export function pickFirstValidBinary(
  candidates: Iterable<string>,
  validate: (path: string) => QsvValidationResult,
): { path: string; validation: QsvValidationResult } | null {
  let first: { path: string; validation: QsvValidationResult } | null = null;
  for (const path of candidates) {
    const validation = validate(path);
    if (validation.valid) return { path, validation };
    first ??= { path, validation };
  }
  return first;
}

/**
 * Parse version string from qsv --version output
 * Examples:
 *   "qsv 0.135.0" -> "0.135.0"
 *   "qsv 0.135.0-alpha.1" -> "0.135.0-alpha.1"
 *   "qsv 0.135.0+build.123" -> "0.135.0+build.123"
 */
export function parseQsvVersion(versionOutput: string): string | null {
  // Match semantic version with optional pre-release and build metadata
  // Recognizes qsv and qsvmcp variant names (qsvlite/qsvdp no longer supported)
  const match = versionOutput.match(
    /qsv(?:mcp)?\s+(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?)/,
  );
  return match ? match[1] : null;
}

/**
 * Parse memory unit string to bytes
 * Supports: B, KiB, MiB, GiB, TiB
 * Exported for testing
 */
export function parseMemoryToBytes(memoryStr: string): number | null {
  const match = memoryStr.match(/^([\d.]+)\s*(B|KiB|MiB|GiB|TiB)$/i);
  if (!match) return null;

  const value = parseFloat(match[1]);
  // Validate parsed value
  if (isNaN(value) || !isFinite(value) || value < 0) return null;

  const unit = match[2].toLowerCase();

  const multipliers: Record<string, number> = {
    b: 1,
    kib: 1024,
    mib: 1024 * 1024,
    gib: 1024 * 1024 * 1024,
    tib: 1024 * 1024 * 1024 * 1024,
  };

  return value * (multipliers[unit] || 1);
}

/**
 * Parse total memory from qsv --version output
 * Memory info format: maxInputSize-freeSwap-availableMemory-totalMemory
 * Example: "51.20 GiB-0 B-13.94 GiB-64.00 GiB"
 * Exported for testing
 */
export function parseQsvMemoryInfo(
  versionOutput: string,
): { totalMemory: string; totalMemoryBytes: number } | null {
  // Pattern: captures 4 memory values before the parentheses with system info
  const memoryPattern =
    /([\d.]+\s*(?:B|KiB|MiB|GiB|TiB))-([\d.]+\s*(?:B|KiB|MiB|GiB|TiB))-([\d.]+\s*(?:B|KiB|MiB|GiB|TiB))-([\d.]+\s*(?:B|KiB|MiB|GiB|TiB))\s*\(/i;

  const match = versionOutput.match(memoryPattern);
  if (!match) return null;

  const totalMemoryStr = match[4].trim();
  const totalMemoryBytes = parseMemoryToBytes(totalMemoryStr);

  if (totalMemoryBytes === null) return null;

  return { totalMemory: totalMemoryStr, totalMemoryBytes };
}

/**
 * Parse Polars version from qsv --version output
 * The version output contains a semicolon-separated feature list that includes
 * "polars-X.Y.Z:HASH" when Polars is enabled.
 * Examples:
 *   "...;polars-0.53.0:54c9168;..." -> "0.53.0"
 *   "...;polars-0.53.0;..."         -> "0.53.0" (no git hash suffix)
 * Returns null if Polars is not present in the feature list.
 * Exported for testing
 */
export function parsePolarsVersion(versionOutput: string): string | null {
  // Match polars-X.Y.Z optionally followed by colon-separated suffixes
  // In qsv --version output, features are semicolon-separated (e.g. "apply;polars-0.53.0:54c9168;self_update")
  // polars must be preceded by ;, whitespace, or digit-dash (count separator like "315-polars-...")
  // but NOT by a letter-dash (to avoid matching e.g. "non-polars-...")
  // Suffix formats:
  //   polars-0.53.0                       (no suffix)
  //   polars-0.53.0:54c9168               (git hash only)
  //   polars-0.53.0:py-1.39.2:4c4c029     (py version + git hash, since qsv 18.0.0)
  const match = versionOutput.match(/(?:;|\s|\d-)polars-(\d+\.\d+\.\d+)(?::[^;\s]+)?(?:;|\s|$)/);
  return match ? match[1] : null;
}

/**
 * Parse available commands from qsv --list output
 * Handles both formats:
 *   qsv/qsvmcp: "Installed commands (63):"
 *   legacy:     "Installed commands:" (no count)
 * Example output:
 *       apply       Apply series of transformations to a column
 *       behead      Drop header from CSV file
 *       ...
 * Exported for testing
 */
export function parseQsvCommandList(
  listOutput: string,
): { commands: string[]; count: number } | null {
  // Extract command count from header line (optional - some formats omit the count)
  const headerMatch = listOutput.match(/Installed commands(?: \((\d+)\))?:/);
  if (!headerMatch) {
    console.error("[Config] Could not parse qsv --list output: header line not found");
    return null;
  }

  const reportedCount = headerMatch[1] ? parseInt(headerMatch[1], 10) : 0;

  // Extract command names (first word of each indented line)
  const commands: string[] = [];
  const lines = listOutput.split(/\r?\n/);

  for (const line of lines) {
    // Match lines that start with any whitespace followed by a command name
    // Using \s+ instead of \s{4} for resilience to formatting variations
    const match = line.match(/^\s+(\w+)\s+/);
    if (match) {
      commands.push(match[1]);
    }
  }

  if (commands.length === 0) {
    console.error("[Config] Could not parse qsv --list output: no command lines found");
    return null;
  }

  // Use reported count if available, otherwise use parsed count
  return { commands, count: reportedCount || commands.length };
}


/**
 * Validate qsv binary at given path
 * Runs 'qsv --version' to check if binary exists and meets minimum version
 */
export function validateQsvBinary(binPath: string): QsvValidationResult {
  try {
    // Use execFileSync instead of execSync to prevent command injection
    const result = execFileSync(binPath, ["--version"], {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
      timeout: BINARY_VALIDATION_TIMEOUT_MS,
    });

    const version = parseQsvVersion(result);
    if (!version) {
      return {
        valid: false,
        error: `Could not parse version from qsv output: ${result.trim()}`,
      };
    }

    const versionComparison = compareVersions(version, MINIMUM_QSV_VERSION);
    if (Number.isNaN(versionComparison)) {
      return {
        valid: false,
        version,
        path: binPath,
        error: `Could not parse version "${version}" for comparison`,
      };
    }
    if (versionComparison < 0) {
      return {
        valid: false,
        version,
        path: binPath,
        error: `qsv version ${version} found, but ${MINIMUM_QSV_VERSION} or higher is required`,
      };
    }

    // Parse memory information from version output
    const memoryInfo = parseQsvMemoryInfo(result);

    // Parse Polars version — Polars is required for sqlp, joinp, pivotp, etc.
    const polarsVersion = parsePolarsVersion(result);
    if (!polarsVersion) {
      return {
        valid: false,
        version,
        path: binPath,
        error:
          `qsv binary at "${binPath}" does not have the Polars feature enabled. ` +
          `The MCP server requires Polars-powered commands (sqlp, joinp, pivotp, etc.). ` +
          `Please install the qsvmcp or full qsv binary from https://github.com/dathere/qsv#installation`,
      };
    }

    // Get list of available commands
    let commandInfo: { commands: string[]; count: number } | null = null;
    try {
      const listResult = execFileSync(binPath, ["--list"], {
        encoding: "utf8",
        stdio: ["ignore", "pipe", "pipe"],
        timeout: BINARY_VALIDATION_TIMEOUT_MS,
      });
      commandInfo = parseQsvCommandList(listResult);
    } catch (listError: unknown) {
      console.error("[Config] qsv --list failed (non-critical):",
        listError instanceof Error ? listError.message : String(listError));
    }

    return {
      valid: true,
      version,
      path: binPath,
      polarsVersion,
      totalMemory: memoryInfo?.totalMemory,
      totalMemoryBytes: memoryInfo?.totalMemoryBytes,
      availableCommands: commandInfo?.commands,
      commandCount: commandInfo?.count,
    };
  } catch (error: unknown) {
    const errorMessage = getErrorMessage(error);
    return {
      valid: false,
      error: `Failed to execute qsv binary at "${binPath}": ${errorMessage}`,
    };
  }
}

/**
 * Initialize qsv binary path with auto-detection and validation
 *
 * This function runs at server startup and validates the qsv binary.
 * In Extension Mode, Claude Desktop restarts the server whenever the user
 * changes the qsv binary path setting, so validation occurs on every change.
 *
 * Priority:
 * 1. Explicit QSV_MCP_BIN_PATH environment variable (user-configured path)
 * 2. Auto-detected path from system PATH (via which/where command)
 * 3. Fall back to 'qsv' (legacy MCP mode only)
 *
 * In Extension Mode, always requires a fully qualified path and valid qsv binary
 * (version >= 13.0.0). Invalid paths or versions will fail validation with clear
 * error messages shown in server logs.
 */
function initializeQsvBinaryPath(): {
  path: string;
  validation: QsvValidationResult;
} {
  const inExtensionMode = getBooleanEnv("MCPB_EXTENSION_MODE", false);
  const explicitPath = process.env["QSV_MCP_BIN_PATH"];

  // If user explicitly configured a path (non-empty), use it
  if (
    explicitPath &&
    explicitPath.trim() !== "" &&
    !UNEXPANDED_TEMPLATE_REGEX.test(explicitPath)
  ) {
    const expanded = expandTemplateVars(explicitPath);
    const validation = validateQsvBinary(expanded);
    return { path: expanded, validation };
  }

  // Try to auto-detect from PATH
  const detected = pickFirstValidBinary(qsvBinaryCandidates(), validateQsvBinary);
  if (detected?.validation.valid) {
    return detected;
  }
  // Detected but invalid version - continue to fallback
  const detectedPath = detected?.path ?? null;

  // Extension mode requires fully qualified, valid qsv binary
  if (inExtensionMode) {
    return {
      path: detectedPath || "qsvmcp",
      validation: {
        valid: false,
        error: detectedPath
          ? `qsv binary found at ${detectedPath} but version validation failed. Please install qsvmcp or qsv ${MINIMUM_QSV_VERSION} or higher from https://github.com/dathere/qsv#installation`
          : `qsvmcp/qsv binary not found in PATH. Extension mode requires qsvmcp or qsv to be installed. Please install from https://github.com/dathere/qsv#installation and ensure it's in your system PATH.`,
      },
    };
  }

  // Legacy MCP mode: Fall back to 'qsvmcp' first, then 'qsv'
  let lastValidation = validateQsvBinary("qsvmcp");
  if (lastValidation.valid) {
    return { path: "qsvmcp", validation: lastValidation };
  }
  lastValidation = validateQsvBinary("qsv");
  if (lastValidation.valid) {
    return { path: "qsv", validation: lastValidation };
  }
  // Neither found — return last attempt result
  return { path: "qsv", validation: lastValidation };
}

/**
 * Detect if running in Desktop Extension mode
 * Desktop extensions set MCPB_EXTENSION_MODE=true
 */
export function isExtensionMode(): boolean {
  return getBooleanEnv("MCPB_EXTENSION_MODE", false);
}

/**
 * Detect if running in Claude Plugin mode (Claude Code or Cowork)
 *
 * Plugin mode is active when:
 * 1. QSV_MCP_PLUGIN_MODE is explicitly set to true/false (takes precedence), OR
 * 2. CLAUDE_PLUGIN_ROOT is set AND MCPB_EXTENSION_MODE is not enabled
 *
 * In plugin mode, directory security is relaxed because the host environment
 * (Cowork VM or Claude Code) already provides filesystem isolation.
 * Users of other AI CLI agents (e.g., Gemini CLI) can set QSV_MCP_PLUGIN_MODE=true.
 */
export function isPluginMode(): boolean {
  // Explicit override via environment variable (e.g., for Gemini CLI or other AI agents)
  const pluginOverride = getOptionalBooleanEnv("QSV_MCP_PLUGIN_MODE");
  if (pluginOverride !== undefined) {
    return pluginOverride;
  }

  const hasPluginRoot = !!process.env["CLAUDE_PLUGIN_ROOT"];
  const inExtensionMode = getBooleanEnv("MCPB_EXTENSION_MODE", false);

  return hasPluginRoot && !inExtensionMode;
}

/**
 * Whether QSV_MCP_ALLOWED_DIRS was actually set (not unset, blank, or an
 * unexpanded `${user_config...}` template). An explicit list confines plugin
 * mode too: the provider then refuses paths outside it instead of auto-adding.
 */
export function hasExplicitAllowedDirs(): boolean {
  const envValue = process.env["QSV_MCP_ALLOWED_DIRS"];
  return !!envValue && envValue.trim() !== "" && !UNEXPANDED_TEMPLATE_REGEX.test(envValue);
}

export function isPluginAutoAddDirs(): boolean {
  return isPluginMode() && !hasExplicitAllowedDirs();
}

/**
 * Pass the SQL file-write policy on to qsv child processes, which inherit process.env.
 * qsv's Polars SQL contexts (sqlp, joinp --sql-filter, profile, scoresql) honor
 * QSV_SQL_DISABLE_FILE_WRITES. When writes are allowed, the environment is left as is.
 */
export function applySqlFileWritePolicy(
  allowWrites: boolean,
  env: NodeJS.ProcessEnv = process.env,
): void {
  // Authoritative when off: an inherited QSV_SQL_DISABLE_FILE_WRITES=0 must not keep
  // writes on while the server reports them disabled (QSV_MCP_SQL_FILE_WRITES is the knob).
  if (!allowWrites) {
    env.QSV_SQL_DISABLE_FILE_WRITES = "1";
  }
}

/**
 * Initialize qsv binary path with auto-detection
 */
const qsvBinaryInit = initializeQsvBinaryPath();

/**
 * Configuration object with all configurable settings
 */
export const config = {
  /**
   * Path to qsv binary
   * Auto-detected from PATH if not explicitly configured
   */
  qsvBinPath: qsvBinaryInit.path,

  /**
   * Validation result for qsv binary
   * Contains version info and any errors
   */
  qsvValidation: qsvBinaryInit.validation,

  /**
   * Working directory for relative paths
   * Default: ${PWD} in plugin mode (Cowork/Code), ${DOWNLOADS} otherwise
   */
  workingDir: getStringEnv("QSV_MCP_WORKING_DIR", isPluginMode() ? "${PWD}" : "${DOWNLOADS}"),

  /**
   * Allowed directories for file access
   * Can be either:
   * - Colon/semicolon-separated paths (legacy MCP)
   * - JSON array (Desktop extension with directory type)
   * Default: Platform-specific well-known dirs (Downloads, Documents, Desktop, Home)
   */
  allowedDirs: (() => {
    const envValue = process.env["QSV_MCP_ALLOWED_DIRS"];
    // When unset/empty, default to well-known user directories
    if (!envValue || !hasExplicitAllowedDirs()) {
      const home = homedir();
      const defaults = [
        join(home, "Downloads"),
        join(home, "Documents"),
        join(home, "Desktop"),
        home,
      ];
      // On Windows, also add USERPROFILE if it differs from homedir()
      if (process.platform === "win32") {
        const userProfile = process.env["USERPROFILE"];
        if (userProfile && userProfile !== home) defaults.push(userProfile);
      }
      // Filter out directories that don't exist (e.g. headless Linux servers)
      return defaults.filter((dir) => {
        try {
          return statSync(dir).isDirectory();
        } catch {
          return false;
        }
      });
    }

    // Try parsing as JSON array first (Desktop extension mode)
    try {
      const parsed = JSON.parse(envValue);
      if (Array.isArray(parsed)) {
        return parsed.map((p) => expandTemplateVars(p));
      }
    } catch {
      // Not JSON, treat as delimited string (expected for legacy colon-delimited format)
    }

    // Fall back to delimited string (legacy MCP mode)
    return getStringArrayEnv("QSV_MCP_ALLOWED_DIRS", [], getPathDelimiter());
  })(),

  /**
   * Maximum size for converted file cache in GB
   * Default: 1 GB
   */
  convertedLifoSizeGB: parseFloatEnv(
    "QSV_MCP_CONVERTED_LIFO_SIZE_GB",
    1.0, // 1 GB
    0.1, // Minimum: 0.1 GB
    100.0, // Maximum: 100 GB
  ),

  /**
   * Operation timeout in milliseconds
   * Default: 10 minutes (allows for large file processing)
   */
  operationTimeoutMs: parseIntEnv(
    "QSV_MCP_OPERATION_TIMEOUT_MS",
    10 * 60 * 1000, // 10 minutes
    1000, // Minimum: 1 second
    30 * 60 * 1000, // Maximum: 30 minutes
  ),

  /**
   * Maximum number of files to return in a single listing
   * Default: 1000 files
   */
  maxFilesPerListing: parseIntEnv(
    "QSV_MCP_MAX_FILES_PER_LISTING",
    1000,
    1, // Minimum: 1 file
    100000, // Maximum: 100k files
  ),

  /**
   * Maximum number of concurrent operations
   * Default: 3 in plugin mode (Cowork/Code), 1 otherwise
   */
  maxConcurrentOperations: parseIntEnv(
    "QSV_MCP_MAX_CONCURRENT_OPERATIONS",
    isPluginMode() ? 3 : 1,
    1, // Minimum: 1 operation
    100, // Maximum: 100 operations
  ),

  /**
   * Timeout in milliseconds for waiting to acquire a concurrency slot.
   * When all slots are busy, operations queue and wait up to this duration.
   * Default: 120 seconds (2 minutes)
   */
  concurrencyWaitTimeoutMs: parseIntEnv(
    "QSV_MCP_CONCURRENCY_WAIT_TIMEOUT_MS",
    120_000, // 2 minutes
    0, // Minimum: 0 (no waiting, immediate rejection)
    600_000, // Maximum: 10 minutes
  ),

  /**
   * Maximum output size in bytes
   * Large outputs are automatically saved to disk
   * Default: 50 MB
   */
  maxOutputSize: parseIntEnv(
    "QSV_MCP_MAX_OUTPUT_SIZE",
    DEFAULT_MAX_OUTPUT_SIZE,
    1 * 1024 * 1024, // Minimum: 1 MB
    100 * 1024 * 1024, // Maximum: 100 MB
  ),

  /**
   * Auto-regenerate skills when qsv version changes
   * Default: false (manual regeneration)
   */
  autoRegenerateSkills: getBooleanEnv("QSV_MCP_AUTO_REGENERATE_SKILLS", false),

  /**
   * Check for qsv updates on startup
   * Default: true
   */
  checkUpdatesOnStartup: getBooleanEnv(
    "QSV_MCP_CHECK_UPDATES_ON_STARTUP",
    true,
  ),

  /**
   * Show update notifications in logs
   * Default: true
   */
  notifyUpdates: getBooleanEnv("QSV_MCP_NOTIFY_UPDATES", true),

  /**
   * Strip absolute paths from qsv error messages before returning to client.
   * Default: true. Set to false to preserve full paths for debugging.
   *
   * When true, both "Unexpected error" (thrown) and "Error executing <cmd>"
   * (qsv non-zero exit) messages are run through sanitizeErrorForClient,
   * which replaces absolute paths with their basename. This prevents leaking
   * usernames and directory layout to MCP clients (relevant for hosted/shared
   * deployments). Set to false in private/local setups where richer diagnostics
   * are preferred.
   */
  sanitizeErrors: getBooleanEnv("QSV_MCP_SANITIZE_ERRORS", true),

  /**
   * Custom server instructions sent during MCP initialization.
   * Overrides built-in workflow guidance when non-empty.
   * Leave empty (default) to use built-in defaults.
   */
  serverInstructions: getStringEnv("QSV_MCP_SERVER_INSTRUCTIONS", ""),

  /**
   * Maximum number of examples to show in tool descriptions
   * More examples = better understanding but higher token usage
   * Set to 0 to disable examples in descriptions
   * Default: 5
   */
  maxExamples: parseIntEnv(
    "QSV_MCP_MAX_EXAMPLES",
    5, // Default: 5 examples
    0, // Minimum: 0 (disabled)
    20, // Maximum: 20 examples
  ),

  /**
   * Detect if running in Desktop Extension mode
   * Desktop extensions set MCPB_EXTENSION_MODE=true
   */
  isExtensionMode: isExtensionMode(),

  /**
   * Detect if running in Claude Plugin mode (Claude Code or Cowork)
   * When true, directory security is relaxed (auto-expand allowedDirs)
   * because the host environment provides filesystem isolation
   */
  isPluginMode: isPluginMode(),

  /**
   * Whether a path outside allowedDirs gets its directory auto-added instead
   * of being refused: plugin mode, unless QSV_MCP_ALLOWED_DIRS is explicit.
   */
  pluginAutoAddDirs: isPluginAutoAddDirs(),

  /**
   * Whether SQL may write files itself (`COPY ... TO '<file>'`, DuckDB `EXPORT DATABASE`).
   * The query, not output_file, picks the target, so this is off in plugin mode
   * (Cowork / Claude Code plugin) and on elsewhere. Override with QSV_MCP_SQL_FILE_WRITES.
   * When off, qsv children get QSV_SQL_DISABLE_FILE_WRITES=1 (see applySqlFileWritePolicy)
   * and the DuckDB route hands SQL that may contain them to sqlp instead.
   */
  sqlFileWrites: getOptionalBooleanEnv("QSV_MCP_SQL_FILE_WRITES") ?? !isPluginMode(),

  /**
   * Expose all tools mode
   *
   * Three-state configuration:
   * - true: Always expose all 58 qsv command tools
   * - false: Always expose only the core tools -- 10, or 11 when MCP Apps are
   *   available (overrides auto-detect)
   * - undefined: Auto-detect based on client (Claude clients get all tools)
   *
   * Auto-detection is enabled for:
   * - Claude Desktop
   * - Claude Code
   * - Claude Cowork
   * - Other Claude clients
   *
   * Default: undefined (auto-detect)
   */
  exposeAllTools: getOptionalBooleanEnv("QSV_MCP_EXPOSE_ALL_TOOLS"),

  /**
   * Path to DuckDB binary
   * Auto-detected from PATH if not explicitly configured
   * Default: "" (auto-detect)
   */
  duckDbBinPath: getStringEnv("QSV_MCP_DUCKDB_BIN_PATH", ""),

  /**
   * Whether to use DuckDB for SQL queries when available
   * When true (default), SQL queries are routed through DuckDB if detected
   * When false, always use sqlp (Polars SQL)
   * Default: true (DuckDB is auto-detected; disable with QSV_MCP_USE_DUCKDB=false)
   */
  useDuckDb: getBooleanEnv("QSV_MCP_USE_DUCKDB", true),

  /**
   * MCP audit log level controlling the qsvmcp.log audit trail.
   * - "info" (default): Log all tool invocations (start/end with timing)
   * - "off": Disable MCP audit logging entirely
   * - "error": Log only failed tool invocations
   * - "debug": Like "info" but also enables verbose executor/process logging to stderr
   */
  mcpLogLevel: (() => {
    const val = getStringEnv("QSV_MCP_LOG_LEVEL", "info").toLowerCase();
    const valid = ["off", "error", "info", "debug"];
    if (!valid.includes(val)) {
      console.error(`[Config] Invalid QSV_MCP_LOG_LEVEL: "${val}", using default: "info"`);
      return "info" as const;
    }
    return val as "off" | "error" | "info" | "debug";
  })(),

  /**
   * Enable MCP Apps (interactive UI) for the directory picker.
   * MCP Apps require an HTTP transport to render in Claude Desktop;
   * Enables MCP App UI features (interactive directory picker, etc.).
   * Set to false to disable if your client does not support MCP Apps.
   * Default: true
   */
  enableMcpApps: getBooleanEnv("QSV_MCP_ENABLE_APPS", true),

  /**
   * Output format for tabular data returned to MCP clients.
   * "tsv" is more token-efficient for AI agents (tabs = single tokens, no quoting).
   * "csv" preserves original comma-delimited format.
   * Default: "tsv"
   */
  outputFormat: (() => {
    const val = getStringEnv("QSV_MCP_OUTPUT_FORMAT", "tsv");
    if (val !== "csv" && val !== "tsv") {
      console.error(`[Config] Invalid QSV_MCP_OUTPUT_FORMAT: "${val}", using default: "tsv"`);
      return "tsv" as const;
    }
    return val as "csv" | "tsv";
  })(),
} as const;

/**
 * Re-run qsv binary detection and validation.
 * Called after a successful installation to refresh the config state.
 * Returns the new path and validation result.
 */
export function revalidateQsvBinary(): {
  path: string;
  validation: QsvValidationResult;
} {
  const result = initializeQsvBinaryPath();

  // Update config via type-cast assignment. This works because `as const`
  // only produces a deeply-readonly TypeScript type — it does NOT call
  // Object.freeze() at runtime, so the object remains mutable in JS.
  (config as { qsvBinPath: string }).qsvBinPath = result.path;
  (config as { qsvValidation: QsvValidationResult }).qsvValidation = result.validation;

  return result;
}
