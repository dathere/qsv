/**
 * Unit tests for file-operations.ts
 *
 * Tests path resolution, auto-indexing, temp file decisions,
 * format tool results, param aliases, and file-not-found error building.
 */

import { test, describe, beforeEach, afterEach } from "node:test";
import assert from "node:assert";
import { writeFile, stat, mkdir, symlink, realpath } from "node:fs/promises";
import { FilesystemResourceProvider } from "../src/mcp-filesystem.js";
import { dirname, join, resolve, sep } from "node:path";
import { homedir } from "node:os";
import {
  buildConversionArgs,
  mapSchemaType,
  autoIndexIfNeeded,
  shouldUseTempFile,
  buildSkillExecParams,
  resolveParamAliases,
  paramKeyToFlag,
  looksLikeFilePath,
  collectAdditionalInputFiles,
  resolveFilePathParams,
  canonicalFlag,
  skillTakesOutputFile,
  formatToolResult,
} from "../src/file-operations.js";
import {
  FILE_PATH_INPUT_OPTIONS,
  FILE_PATH_OUTPUT_OPTIONS,
  OTHER_PATH_OPTIONS,
  PATH_LIST_OPTIONS,
  FILE_PREFIX_OPTIONS,
  PATH_OR_REMOTE,
  COMMAND_PATH_OPTIONS,
  FILENAME_PART_OPTIONS,
  DIRECTORY_PATH_ARGS,
} from "../src/tool-constants.js";
import { SkillLoader } from "../src/loader.js";
import { withFakeHome } from "./test-helpers.js";
import type { FilesystemProviderExtended } from "../src/types.js";
import { createTestDir, cleanupTestDir, createTestCSV, QSV_AVAILABLE } from "./test-helpers.js";
import type { QsvSkill } from "../src/types.js";

// ============================================================================
// buildConversionArgs
// ============================================================================

describe("buildConversionArgs", () => {
  test("builds standard conversion args", () => {
    const args = buildConversionArgs("excel", "/tmp/data.xlsx", "/tmp/data.csv");
    assert.deepStrictEqual(args, ["excel", "/tmp/data.xlsx", "--output", "/tmp/data.csv"]);
  });

  test("builds parquet conversion args with SQL and read_parquet", () => {
    const args = buildConversionArgs("parquet", "/tmp/data.parquet", "/tmp/data.csv");
    assert.strictEqual(args[0], "sqlp");
    assert.strictEqual(args[1], "SKIP_INPUT");
    assert.ok(args[2].includes("read_parquet"));
    assert.ok(args[2].includes("/tmp/data.parquet"));
    assert.strictEqual(args[3], "--output");
    assert.strictEqual(args[4], "/tmp/data.csv");
  });

  test("parquet conversion normalizes Windows backslashes", () => {
    const args = buildConversionArgs("parquet", "C:\\Users\\data.parquet", "/tmp/out.csv");
    assert.ok(args[2].includes("C:/Users/data.parquet"));
    assert.ok(!args[2].includes("\\"));
  });

  test("parquet conversion escapes single quotes in path", () => {
    const args = buildConversionArgs("parquet", "/tmp/it's data.parquet", "/tmp/out.csv");
    assert.ok(args[2].includes("it''s data.parquet"));
  });
});

// ============================================================================
// mapSchemaType
// ============================================================================

describe("mapSchemaType", () => {
  test("maps number to number", () => {
    assert.strictEqual(mapSchemaType("number"), "number");
  });

  test("maps file to string", () => {
    assert.strictEqual(mapSchemaType("file"), "string");
  });

  test("maps regex to string", () => {
    assert.strictEqual(mapSchemaType("regex"), "string");
  });

  test("maps string to string", () => {
    assert.strictEqual(mapSchemaType("string"), "string");
  });

  test("maps unknown type to string", () => {
    assert.strictEqual(mapSchemaType("unknown"), "string");
  });
});

// ============================================================================
// autoIndexIfNeeded
// ============================================================================

describe("autoIndexIfNeeded", () => {
  let testDir: string;

  beforeEach(async () => {
    testDir = await createTestDir("file-ops-idx");
  });

  afterEach(async () => {
    await cleanupTestDir(testDir);
  });

  test("skips non-indexable file extensions", async () => {
    const jsonFile = join(testDir, "data.json");
    await writeFile(jsonFile, "{}");
    await autoIndexIfNeeded(jsonFile, 0); // minSize=0 to bypass size check
    // No .idx file should be created
    try {
      await stat(jsonFile + ".idx");
      assert.fail("Should not have created an index for JSON file");
    } catch (err: unknown) {
      assert.strictEqual((err as NodeJS.ErrnoException).code, "ENOENT");
    }
  });

  test("skips small CSV files", async () => {
    const csvFile = await createTestCSV(testDir, "small.csv", "a,b\n1,2\n");
    await autoIndexIfNeeded(csvFile, 100); // 100MB threshold
    try {
      await stat(csvFile + ".idx");
      assert.fail("Should not have created an index for small file");
    } catch (err: unknown) {
      assert.strictEqual((err as NodeJS.ErrnoException).code, "ENOENT");
    }
  });

  test("skips if index already exists", { skip: !QSV_AVAILABLE }, async () => {
    const csvFile = await createTestCSV(testDir, "has-idx.csv", "a,b\n1,2\n3,4\n");
    // Pre-create the index file
    await writeFile(csvFile + ".idx", "fake index");
    await autoIndexIfNeeded(csvFile, 0);
    // Index should still be the fake one (not overwritten)
    const { readFile } = await import("node:fs/promises");
    const content = await readFile(csvFile + ".idx", "utf-8");
    assert.strictEqual(content, "fake index");
  });

  test("handles non-existent file gracefully", async () => {
    // Should not throw
    await autoIndexIfNeeded(join(testDir, "nonexistent.csv"), 0);
  });

  test("recognizes TSV and SSV as indexable", async () => {
    const tsvFile = join(testDir, "data.tsv");
    await writeFile(tsvFile, "a\tb\n1\t2\n");
    // Should not throw for TSV (even though it won't actually create index without qsv)
    await autoIndexIfNeeded(tsvFile, 100);

    const ssvFile = join(testDir, "data.ssv");
    await writeFile(ssvFile, "a;b\n1;2\n");
    await autoIndexIfNeeded(ssvFile, 100);
  });
});

// ============================================================================
// shouldUseTempFile
// ============================================================================

describe("shouldUseTempFile", () => {
  let testDir: string;

  beforeEach(async () => {
    testDir = await createTestDir("file-ops-tmp");
  });

  afterEach(async () => {
    await cleanupTestDir(testDir);
  });

  test("returns false for metadata commands (count, headers, index, sniff)", async () => {
    const csvFile = await createTestCSV(testDir, "data.csv", "a\n1\n");
    assert.strictEqual(await shouldUseTempFile("count", csvFile), false);
    assert.strictEqual(await shouldUseTempFile("headers", csvFile), false);
    assert.strictEqual(await shouldUseTempFile("index", csvFile), false);
    assert.strictEqual(await shouldUseTempFile("sniff", csvFile), false);
  });

  test("returns true for always-file commands", async () => {
    const csvFile = await createTestCSV(testDir, "data.csv", "a\n1\n");
    assert.strictEqual(await shouldUseTempFile("stats", csvFile), true);
    assert.strictEqual(await shouldUseTempFile("frequency", csvFile), true);
    assert.strictEqual(await shouldUseTempFile("sort", csvFile), true);
    assert.strictEqual(await shouldUseTempFile("sqlp", csvFile), true);
  });

  test("size-based decision for unknown commands with small files", async () => {
    const csvFile = await createTestCSV(testDir, "tiny.csv", "a\n1\n");
    const result = await shouldUseTempFile("sometool", csvFile);
    // In TSV mode, all non-metadata tabular commands use temp files.
    // In CSV mode, small files use stdout.
    // Either way, this should not throw.
    assert.strictEqual(typeof result, "boolean");
  });

  test("size-based decision for non-existent input files", async () => {
    const result = await shouldUseTempFile("sometool", join(testDir, "nope.csv"));
    // In TSV mode returns true (forced temp file); in CSV mode returns false (stat failed)
    assert.strictEqual(typeof result, "boolean");
  });
});

// ============================================================================
// paramKeyToFlag
// ============================================================================

describe("paramKeyToFlag", () => {
  test("converts underscore keys to dashed flags", () => {
    assert.strictEqual(paramKeyToFlag("dupes_output"), "--dupes-output");
  });

  test("leaves already-flagged keys unchanged", () => {
    assert.strictEqual(paramKeyToFlag("--already-flagged"), "--already-flagged");
  });

  test("converts simple key", () => {
    assert.strictEqual(paramKeyToFlag("select"), "--select");
  });
});

// ============================================================================
// looksLikeFilePath
// ============================================================================

describe("looksLikeFilePath", () => {
  test("recognizes absolute Unix paths", () => {
    assert.strictEqual(looksLikeFilePath("/home/user/script.lua"), true);
    assert.strictEqual(looksLikeFilePath("/tmp/data.csv"), true);
  });

  test("recognizes relative paths", () => {
    assert.strictEqual(looksLikeFilePath("./script.lua"), true);
    assert.strictEqual(looksLikeFilePath("../data/file.csv"), true);
  });

  test("recognizes home-relative paths", () => {
    assert.strictEqual(looksLikeFilePath("~/scripts/run.lua"), true);
  });

  test("recognizes Windows paths", () => {
    assert.strictEqual(looksLikeFilePath("C:\\Users\\script.lua"), true);
    assert.strictEqual(looksLikeFilePath(".\\script.lua"), true);
    assert.strictEqual(looksLikeFilePath("..\\data\\file.csv"), true);
  });

  test("recognizes file: URIs", () => {
    assert.strictEqual(looksLikeFilePath("file:///tmp/script.lua"), true);
  });

  test("recognizes .lua and .luau extensions", () => {
    assert.strictEqual(looksLikeFilePath("script.lua"), true);
    assert.strictEqual(looksLikeFilePath("script.luau"), true);
  });

  test("recognizes multi-segment slash paths", () => {
    assert.strictEqual(looksLikeFilePath("path/to/file.lua"), true);
  });

  test("rejects inline Luau code", () => {
    assert.strictEqual(looksLikeFilePath("col.A / col.B"), false);
    assert.strictEqual(looksLikeFilePath("return x + 1"), false);
  });

  test("rejects single-slash bare paths (Luau division ambiguity)", () => {
    assert.strictEqual(looksLikeFilePath("a/b"), false);
  });
});

// ============================================================================
// resolveParamAliases
// ============================================================================

describe("resolveParamAliases", () => {
  test("resolves input_file and output_file", () => {
    const result = resolveParamAliases({
      input_file: "data.csv",
      output_file: "out.csv",
    });
    assert.strictEqual(result.inputFile, "data.csv");
    assert.strictEqual(result.outputFile, "out.csv");
  });

  test("falls back to input/output aliases", () => {
    const result = resolveParamAliases({
      input: "data.csv",
      output: "out.csv",
    });
    assert.strictEqual(result.inputFile, "data.csv");
    assert.strictEqual(result.outputFile, "out.csv");
  });

  test("canonical names take precedence over aliases", () => {
    const result = resolveParamAliases({
      input_file: "canonical.csv",
      input: "alias.csv",
    });
    assert.strictEqual(result.inputFile, "canonical.csv");
  });

  test("ignores non-string values", () => {
    const result = resolveParamAliases({
      input: 42,
      output: true,
    });
    assert.strictEqual(result.inputFile, undefined);
    assert.strictEqual(result.outputFile, undefined);
  });

  test("trims whitespace from values", () => {
    const result = resolveParamAliases({
      input_file: "  data.csv  ",
    });
    assert.strictEqual(result.inputFile, "data.csv");
  });

  test("treats empty strings as undefined", () => {
    const result = resolveParamAliases({
      input_file: "",
      output_file: "   ",
    });
    assert.strictEqual(result.inputFile, undefined);
    assert.strictEqual(result.outputFile, undefined);
  });
});

// ============================================================================
// buildSkillExecParams
// ============================================================================

describe("buildSkillExecParams", () => {
  const baseSkill: QsvSkill = {
    name: "qsv-stats",
    version: "19.0.0",
    description: "Stats",
    category: "aggregation",
    command: {
      subcommand: "stats",
      args: [{ name: "input", type: "file" as const, required: true, description: "Input CSV" }],
      options: [
        { flag: "--select", type: "string" as const, description: "Select columns" },
        { flag: "--cardinality", type: "flag" as const, description: "Compute cardinality" },
      ],
    },
  };

  test("adds input file as input arg", () => {
    const result = buildSkillExecParams(baseSkill, {}, "/tmp/data.csv", undefined, false);
    assert.strictEqual(result.args.input, "/tmp/data.csv");
  });

  test("maps options to --flag format", () => {
    const result = buildSkillExecParams(
      baseSkill,
      { select: "1,2,3", cardinality: true },
      "/tmp/data.csv",
      undefined,
      false,
    );
    assert.strictEqual(result.options["--select"], "1,2,3");
    assert.strictEqual(result.options["--cardinality"], true);
  });

  test("adds output file as --output option", () => {
    const result = buildSkillExecParams(baseSkill, {}, "/tmp/data.csv", "/tmp/out.csv", false);
    assert.strictEqual(result.options["--output"], "/tmp/out.csv");
  });

  test("adds help flag when isHelpRequest is true", () => {
    const result = buildSkillExecParams(baseSkill, {}, undefined, undefined, true);
    assert.strictEqual(result.options["help"], true);
  });

  test("skips input_file, output_file, input, output, help meta params", () => {
    const result = buildSkillExecParams(
      baseSkill,
      { input_file: "skip.csv", output_file: "skip.csv", help: true },
      "/tmp/data.csv",
      undefined,
      false,
    );
    assert.strictEqual(result.options["--input_file"], undefined);
    assert.strictEqual(result.options["--output_file"], undefined);
  });

  test("converts underscore param keys to dashed flags", () => {
    const result = buildSkillExecParams(
      baseSkill,
      { stats_jsonl: true },
      "/tmp/data.csv",
      undefined,
      false,
    );
    assert.strictEqual(result.options["--stats-jsonl"], true);
  });
});

// ============================================================================
// collectAdditionalInputFiles
// ============================================================================

describe("collectAdditionalInputFiles", () => {
  test("collects file-type positional args (excluding input)", () => {
    const skill: QsvSkill = {
      name: "qsv-join",
      version: "19.0.0",
      description: "Join",
      category: "joining",
      command: {
        subcommand: "join",
        args: [
          { name: "input", type: "file" as const, required: true, description: "Left input" },
          { name: "right_input", type: "file" as const, required: true, description: "Right input" },
        ],
        options: [],
      },
    };

    const files = collectAdditionalInputFiles(skill, {
      input: "left.csv",
      right_input: "/tmp/right.csv",
    });
    assert.strictEqual(files.length, 1);
    assert.strictEqual(files[0].file, "/tmp/right.csv");
    assert.strictEqual(files[0].param, "right_input");
  });

  test("returns empty array when no additional files", () => {
    const skill: QsvSkill = {
      name: "qsv-stats",
      version: "19.0.0",
      description: "Stats",
      category: "aggregation",
      command: {
        subcommand: "stats",
        args: [{ name: "input", type: "file" as const, required: true, description: "Input" }],
        options: [],
      },
    };

    const files = collectAdditionalInputFiles(skill, { input: "data.csv" });
    assert.strictEqual(files.length, 0);
  });
});

// ============================================================================
// Path confinement: every path a call names must pass the filesystem provider
// ============================================================================

describe("path confinement", () => {
  const ALLOWED = resolve(sep, "allowed");
  const OUTSIDE = resolve(sep, "elsewhere", "x.csv");
  // Mimics FilesystemResourceProvider: the path or its parent must exist, and be allowed
  const EXISTING = new Set([resolve(sep), ALLOWED, resolve(sep, "elsewhere")]);
  const provider = {
    getWorkingDirectory: () => ALLOWED,
    resolvePath: async (p: string) => {
      const r = resolve(ALLOWED, p);
      if (!EXISTING.has(r) && !EXISTING.has(dirname(r))) {
        throw new Error(`Path does not exist and parent directory is inaccessible: ${p}`);
      }
      if (r !== ALLOWED && !r.startsWith(ALLOWED + sep)) {
        throw new Error(`Access denied: ${p} is outside allowed directories`);
      }
      return r;
    },
  } as unknown as FilesystemProviderExtended;
  const skill = (
    subcommand: string,
    args: QsvSkill["command"]["args"] = [],
  ): QsvSkill => ({
    name: `qsv-${subcommand}`,
    version: "29.0.0",
    description: subcommand,
    category: "test",
    command: { subcommand, args, options: [] },
  });
  const refused = (params: Record<string, unknown>, s: QsvSkill) =>
    assert.rejects(resolveFilePathParams(params, s, provider), /Invalid (path|value) for/);

  test("raw --output and -o keys are output_file aliases, never forwarded as is", () => {
    assert.strictEqual(resolveParamAliases({ "--output": "a.csv" }).outputFile, "a.csv");
    assert.strictEqual(resolveParamAliases({ "-o": "b.csv" }).outputFile, "b.csv");
    assert.strictEqual(resolveParamAliases({ output_file: "c.csv", "-o": "b.csv" }).outputFile, "c.csv");
    const { options } = buildSkillExecParams(
      skill("select"),
      { "--output": OUTSIDE, "-o": OUTSIDE },
      "/in.csv",
      "/allowed/out.csv",
      false,
    );
    assert.strictEqual(options["-o"], undefined);
    assert.strictEqual(options["--output"], "/allowed/out.csv");
  });

  test("a refused option path is an error, not passed through", async () => {
    await refused({ dupes_output: OUTSIDE }, skill("dedup"));
    await refused({ sarif: OUTSIDE }, skill("validate"));
    await refused({ cache_dir: OUTSIDE }, skill("geocode"));
  });

  test("short flags of path options are checked", async () => {
    assert.strictEqual(canonicalFlag("-D", "dedup"), "--dupes-output");
    assert.strictEqual(canonicalFlag("-o", "select"), "--output");
    await refused({ "-D": OUTSIDE }, skill("dedup"));
    await refused({ "-t": OUTSIDE }, skill("template"));
  });

  test("positional path args are checked; URLs are left alone", async () => {
    await refused({ input2: OUTSIDE }, skill("join", [
      { name: "input2", type: "file", required: true, description: "right" },
    ]));
    const outdir = skill("split", [{ name: "outdir", type: "string", required: true, description: "dir" }]);
    await refused({ outdir: resolve(sep, "elsewhere") }, outdir);
    const params: Record<string, unknown> = { outdir: "parts" };
    await resolveFilePathParams(params, outdir, provider);
    assert.strictEqual(params.outdir, join(ALLOWED, "parts"));

    const to = skill("to", [{ name: "destination", type: "string", required: true, description: "dest" }]);
    const url: Record<string, unknown> = { subcommand: "postgres", destination: "postgres://localhost/db" };
    await resolveFilePathParams(url, to, provider);
    assert.strictEqual(url.destination, "postgres://localhost/db");
    await refused({ destination: OUTSIDE }, to);
  });

  test("path lists, path-or-URL options and per-command path options", async () => {
    const list: Record<string, unknown> = { join_inputs: "a.csv, b.csv" };
    await resolveFilePathParams(list, skill("moarstats"), provider);
    assert.strictEqual(list.join_inputs, `${join(ALLOWED, "a.csv")},${join(ALLOWED, "b.csv")}`);
    await refused({ join_inputs: `a.csv,${OUTSIDE}` }, skill("moarstats"));

    await refused({ geojson: OUTSIDE }, skill("viz"));
    // a comma in a resolved path (here, the working directory's name) would split
    // one checked path into others
    const commaDir = {
      getWorkingDirectory: () => resolve(sep, "al,lowed"),
      resolvePath: async (p: string) => resolve(sep, "al,lowed", p),
    } as unknown as FilesystemProviderExtended;
    await assert.rejects(
      resolveFilePathParams({ sketch_in: "s.bin" }, skill("sample"), commaDir),
      /can't contain a comma/,
    );

    await refused({ model: OUTSIDE }, skill("synthesize"));
    // describegpt's --model is an LLM name, not a path
    const llm: Record<string, unknown> = { model: "gpt-4o" };
    await resolveFilePathParams(llm, skill("describegpt"), provider);
    assert.strictEqual(llm.model, "gpt-4o");
  });

  test("filename parts can't leave their directory; '-' and inline luau stay as is", async () => {
    await refused({ filename: "../{}.csv" }, skill("split"));
    await refused({ invalid: "x/../../y" }, skill("validate"));
    await refused({ outfilename: "a\\b.txt" }, skill("template"));
    const ok: Record<string, unknown> = { filename: "part-{}.csv", valid_output: "-" };
    await resolveFilePathParams(ok, skill("split"), provider);
    assert.deepStrictEqual(ok, { filename: "part-{}.csv", valid_output: "-" });

    await refused({ begin: OUTSIDE.replace(/\.csv$/, ".luau") }, skill("luau"));
    const inline: Record<string, unknown> = { begin: "tot = 0" };
    await resolveFilePathParams(inline, skill("luau"), provider);
    assert.strictEqual(inline.begin, "tot = 0");
  });

  test("documented remote forms and selectors stay as is; other values are local paths", async () => {
    const keep: Array<[string, Record<string, unknown>, QsvSkill]> = [
      ["viz", { geojson: "https://example.com/r.geojson", dictionary: "infer" }, skill("viz")],
      ["viz census", { geojson: "census:county@2021" }, skill("viz")],
      ["viz shortcut", { geojson: "nyc_boroughs" }, skill("viz")],
      ["tag-vocab", { tag_vocab: "ckan://resource-id" }, skill("describegpt")],
      ["stats-options", { stats_options: "--everything --infer-dates" }, skill("describegpt")],
    ];
    for (const [what, params, s] of keep) {
      const before = { ...params };
      await resolveFilePathParams(params, s, provider);
      assert.deepStrictEqual(params, before, what);
    }
    const to = skill("to", [{ name: "destination", type: "string", required: true, description: "dest" }]);
    for (const destination of ["postgres://localhost/db", "env=PG_URL"]) {
      const p: Record<string, unknown> = { subcommand: "postgres", destination };
      await resolveFilePathParams(p, to, provider);
      assert.strictEqual(p.destination, destination);
    }
    // the connection-string forms are local file names in every other mode
    for (const p of [
      { subcommand: "sqlite", destination: "env=PG_URL" },
      { subcommand: "postgres", dump: true, destination: "env=PG_URL" },
      { subcommand: "postgres", "-u": true, destination: "env=PG_URL" },
    ] as Array<Record<string, unknown>>) {
      await resolveFilePathParams(p, to, provider);
      assert.strictEqual(p.destination, join(ALLOWED, "env=PG_URL"), JSON.stringify(p));
    }

    // a Windows drive path is never a URL, and file: options name a local file
    await refused({ geojson: "C://elsewhere/r.geojson" }, skill("viz"));
    // (drive-relative resolution depends on the runner's drive, so only check it is resolved)
    const seen: string[] = [];
    const spy = {
      ...provider,
      resolvePath: async (p: string) => {
        seen.push(p);
        return `resolved:${p}`;
      },
    };
    const drive: Record<string, unknown> = { geojson: "C:regions" };
    await resolveFilePathParams(drive, skill("viz"), spy as FilesystemProviderExtended);
    assert.deepStrictEqual(seen, ["C:regions"], "a drive-relative path is not a selector");
    assert.strictEqual(drive.geojson, "resolved:C:regions");
    await refused({ stats_options: `file:${OUTSIDE}` }, skill("describegpt"));
    const fileOpt: Record<string, unknown> = { freq_options: "file:freq.csv" };
    await resolveFilePathParams(fileOpt, skill("describegpt"), provider);
    assert.strictEqual(fileOpt.freq_options, `file:${join(ALLOWED, "freq.csv")}`);
    // sqlp runs a lone .sql argument as a script file
    const sqlp = skill("sqlp", [{ name: "sql", type: "string", required: true, description: "sql" }]);
    await refused({ sql: OUTSIDE.replace(/\.csv$/, ".sql") }, sqlp);
    // sqlp only looks at the extension, so spaces and punctuation don't make it inline SQL
    await refused({ sql: OUTSIDE.replace(/x\.csv$/, "a b;'c.sql") }, sqlp);
    // describegpt reads --stats_options as --stats-options, and file:- is a file named "-"
    await refused({ "--stats_options": `file:${OUTSIDE}` }, skill("describegpt"));
    const dash: Record<string, unknown> = { freq_options: "file:-" };
    await resolveFilePathParams(dash, skill("describegpt"), provider);
    assert.strictEqual(dash.freq_options, `file:${join(ALLOWED, "-")}`);
    const inlineSql: Record<string, unknown> = { sql: "SELECT * FROM _t_1" };
    await resolveFilePathParams(inlineSql, sqlp, provider);
    assert.strictEqual(inlineSql.sql, "SELECT * FROM _t_1");
  });

  test("a path can't be smuggled in an array, and short flags are passed on in long form", async () => {
    await assert.rejects(
      resolveFilePathParams({ dupes_output: [OUTSIDE] }, skill("dedup"), provider),
      /must be a string/,
    );
    const short: Record<string, unknown> = { "-D": "dupes.csv" };
    await resolveFilePathParams(short, skill("dedup"), provider);
    assert.deepStrictEqual(short, { "--dupes-output": join(ALLOWED, "dupes.csv") });
  });

  test("a bare-word selector that names an existing file is checked as that file", {
    skip: process.platform === "win32" ? "symlinks need extra privileges on Windows" : false,
  }, async () => {
    const root = await createTestDir("selector-file");
    try {
      const allowed = join(root, "allowed");
      const outside = join(root, "outside");
      await mkdir(allowed);
      await mkdir(outside);
      await writeFile(join(outside, "dict.json"), "{}");
      await writeFile(join(allowed, "regions"), "{}");
      await symlink(join(outside, "dict.json"), join(allowed, "dictlink"));
      const real = new FilesystemResourceProvider({ workingDirectory: allowed, allowedDirectories: [allowed] });
      const viz = skill("viz");
      await assert.rejects(resolveFilePathParams({ dictionary: "dictlink" }, viz, real), /Invalid path for/);
      const local: Record<string, unknown> = { geojson: "regions", dictionary: "infer" };
      await resolveFilePathParams(local, viz, real);
      assert.strictEqual(local.geojson, await realpath(join(allowed, "regions")));
      assert.strictEqual(local.dictionary, "infer");
    } finally {
      await cleanupTestDir(root);
    }
  });

  test("a directory the command creates may have several missing levels", async () => {
    const outdir = skill("split", [{ name: "outdir", type: "string", required: true, description: "dir" }]);
    const p: Record<string, unknown> = { outdir: "out/parts/2026" };
    await resolveFilePathParams(p, outdir, provider);
    assert.strictEqual(p.outdir, join(ALLOWED, "out", "parts", "2026"));
    await refused({ outdir: resolve(sep, "elsewhere", "new", "parts") }, outdir);

    // `to parquet` creates its destination directory too
    const to = skill("to", [{ name: "destination", type: "string", required: true, description: "dest" }]);
    const parquet: Record<string, unknown> = { subcommand: "parquet", destination: "out/pq/2026" };
    await resolveFilePathParams(parquet, to, provider);
    assert.strictEqual(parquet.destination, join(ALLOWED, "out", "pq", "2026"));
    await refused({ subcommand: "parquet", destination: resolve(sep, "elsewhere", "new", "pq") }, to);
  });

  test("a home-relative directory may have several missing levels", async () => {
    // only the home directory exists, and it is the allowed directory
    const home = homedir();
    const homeProvider = {
      getWorkingDirectory: () => home,
      resolvePath: async (p: string) => {
        const r = resolve(home, p.replace(/^~(?=$|[\\/])/, home));
        if (r !== home && dirname(r) !== home) {
          throw new Error(`Path does not exist and parent directory is inaccessible: ${p}`);
        }
        return r;
      },
    } as unknown as FilesystemProviderExtended;
    const outdir = skill("split", [{ name: "outdir", type: "string", required: true, description: "dir" }]);
    const p: Record<string, unknown> = { outdir: "~/out/parts/2026" };
    await resolveFilePathParams(p, outdir, homeProvider);
    assert.strictEqual(p.outdir, join(home, "out", "parts", "2026"));
    // `~\` is home too, as the provider expands it, even where `\` isn't a separator
    const back: Record<string, unknown> = { outdir: "~\\out" };
    await resolveFilePathParams(back, outdir, homeProvider);
    assert.strictEqual(back.outdir, join(home, "out"));
  });

  test("a positional output arg receives the validated output file", () => {
    const extsort = skill("extsort", [
      { name: "input", type: "file", required: true, description: "in" },
      { name: "output", type: "string", required: false, description: "Output file." },
    ]);
    const { args, options } = buildSkillExecParams(extsort, {}, "/in.csv", "/allowed/out.csv", false);
    assert.strictEqual(args.output, "/allowed/out.csv");
    assert.strictEqual(options["--output"], undefined);

    // extdedup --no-output writes nothing there, but opening the file would empty it
    const quiet = buildSkillExecParams(extsort, { no_output: true }, "/in.csv", "/allowed/out.csv", false);
    assert.strictEqual(quiet.args.output, undefined);
  });

  test("every skill option or arg that looks like a path is classified", async () => {
    // Options/args whose description mentions files or paths but whose value isn't one
    const NOT_A_PATH = new Set([
      "--agg", "--align", "--cardinality-method", "--cities-url", "--compression", "--delimiter", "--denominator-key",
      "--denominator-unit", "--error-format", "--feature-id-key", "--feature-name-key", "--filter",
      "--group", "--languages", "--quantile-method", "--quote", "--rnull-values", "--select", "--sentinels-as", "--shard",
      "--table-name", "--template",
      // handled elsewhere: the output_file alias, and luau's inline-or-path scripts
      "--output", "--begin", "--end",
      // extdedup/extsort's positional output is the output_file alias
      "output",
    ]);
    const classified = (name: string, command: string) =>
      NOT_A_PATH.has(name) ||
      FILE_PATH_INPUT_OPTIONS.has(name) || FILE_PATH_OUTPUT_OPTIONS.has(name) ||
      OTHER_PATH_OPTIONS.has(name) || PATH_LIST_OPTIONS.has(name) || FILE_PREFIX_OPTIONS.has(name) ||
      name in PATH_OR_REMOTE || FILENAME_PART_OPTIONS.has(name) || DIRECTORY_PATH_ARGS.has(name) ||
      (command === "sqlp" && name === "sql") ||
      (COMMAND_PATH_OPTIONS[command]?.has(name) ?? false);
    const looksLikePath = /\b(file|files|path|directory|dir)\b/i;
    const missing: string[] = [];
    for (const s of (await new SkillLoader().loadAll()).values()) {
      const cmd = s.command.subcommand;
      for (const o of s.command.options) {
        if (o.type === "string" && looksLikePath.test(o.description) && !classified(o.flag, cmd)) {
          missing.push(`${cmd} ${o.flag}`);
        }
      }
      for (const a of s.command.args) {
        if (a.type === "string" && /dir|path|file|output|dest/i.test(a.description) && !classified(a.name, cmd)) {
          missing.push(`${cmd} <${a.name}>`);
        }
      }
    }
    assert.deepStrictEqual(missing, [], "classify these in tool-constants.ts (path kind) or NOT_A_PATH here");
  });
});

describe("commands that write their own files", () => {
  test("only a skill with --output or a positional output gets a temp output file", async () => {
    const loader = new SkillLoader();
    await loader.loadAll();
    for (const name of ["split", "partition", "to", "validate", "index"]) {
      const s = await loader.load(`qsv-${name}`);
      assert.ok(s, name);
      assert.strictEqual(skillTakesOutputFile(s), false, name);
    }
    for (const name of ["select", "sort", "extsort"]) {
      const s = await loader.load(`qsv-${name}`);
      assert.ok(s, name);
      assert.strictEqual(skillTakesOutputFile(s), true, name);
    }
  });

  test("a successful command with no stdout reports completion and its stderr summary", async () => {
    const result = {
      success: true,
      output: "",
      stderr: "Wrote 'in.parquet' (1 rows)\n",
      metadata: { command: "qsv to parquet out in.csv", duration: 5, exitCode: 0 },
    };
    const formatted = await formatToolResult(result, "to", "/in.csv", undefined, false, {});
    assert.ok(!formatted.isError);
    const text = formatted.content[0].text ?? "";
    assert.match(text, /qsv to completed; it printed no output/);
    assert.match(text, /Wrote 'in\.parquet' \(1 rows\)/);
  });

  test("an auto temp file the command never wrote falls back to its stdout", async () => {
    const base = {
      success: true,
      stderr: "2 duplicates\n",
      metadata: { command: "qsv x", duration: 5, exitCode: 0 },
    };
    const missing = join(homedir(), `qsv-never-written-${Date.now()}.tsv`);
    const json = await formatToolResult({ ...base, output: '{"a":1}' }, "schema", "/in.csv", missing, true, {});
    assert.ok(!json.isError, json.content[0].text);
    assert.strictEqual(json.content[0].text, '{"a":1}');
    const empty = await formatToolResult({ ...base, output: "" }, "extdedup", "/in.csv", missing, true, {});
    assert.ok(!empty.isError, empty.content[0].text);
    assert.match(empty.content[0].text ?? "", /qsv extdedup completed[^]*2 duplicates/);
  });

  test("a long stderr summary is truncated", async () => {
    const result = {
      success: true,
      output: "",
      stderr: "x".repeat(100_000),
      metadata: { command: "qsv split", duration: 5, exitCode: 0 },
    };
    const text = (await formatToolResult(result, "split", "/in.csv", undefined, false, {})).content[0].text ?? "";
    assert.ok(text.length < 5000, String(text.length));
    assert.match(text, /\[stderr truncated\]$/);
  });
});

test("a created output dir under a missing sensitive home dir is refused", async () => {
  await withFakeHome(async (home) => {
    const provider = new FilesystemResourceProvider({ workingDirectory: home, allowedDirectories: [home] });
    const split = {
      name: "qsv-split",
      version: "29.0.0",
      description: "split",
      category: "test",
      command: {
        subcommand: "split",
        args: [{ name: "outdir", type: "string", required: true, description: "dir" }],
        options: [],
      },
    } as QsvSkill;
    // ~/.config does not exist, so the provider only ever sees the ancestor
    // ~/.config (not protected) and never the re-appended gh/parts
    await assert.rejects(
      resolveFilePathParams({ outdir: "~/.config/gh/parts" }, split, provider),
      /"\.config\/gh", which is protected/,
    );
    const ok: Record<string, unknown> = { outdir: "~/data/new/parts" };
    await resolveFilePathParams(ok, split, provider);
    assert.strictEqual(ok.outdir, join(home, "data", "new", "parts"));
  });
});

test("a refused output dir whose name says 'does not exist' is not treated as missing", { skip: process.platform === "win32" }, async () => {
  await withFakeHome(async (home) => {
    await symlink(join(home, ".ssh"), join(home, "data", "Path does not exist"));
    const provider = new FilesystemResourceProvider({ workingDirectory: join(home, "data"), allowedDirectories: [home] });
    const split = {
      name: "qsv-split",
      version: "29.0.0",
      description: "split",
      category: "test",
      command: {
        subcommand: "split",
        args: [{ name: "outdir", type: "string", required: true, description: "dir" }],
        options: [],
      },
    } as QsvSkill;
    await assert.rejects(
      resolveFilePathParams({ outdir: "Path does not exist" }, split, provider),
      /"\.ssh", which is protected/,
    );
  });
});
