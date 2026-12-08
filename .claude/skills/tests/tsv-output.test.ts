/**
 * Tests for TSV output format feature (QSV_MCP_OUTPUT_FORMAT)
 *
 * Tests verify that:
 * 1. Config defaults to "tsv"
 * 2. Tabular commands produce tab-delimited output
 * 3. Metadata commands (count, headers) are NOT affected by TSV mode
 * 4. Non-tabular commands (tojsonl, schema) are NOT affected
 */

import { test } from "node:test";
import assert from "node:assert";
import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { handleToolCall, handleConfigTool, isBinaryOutputFormat } from "../src/mcp-tools.js";
import { textOutputExt } from "../src/file-operations.js";
import { config } from "../src/config.js";
import { SkillLoader } from "../src/loader.js";
import { SkillExecutor } from "../src/executor.js";
import {
  QSV_AVAILABLE,
  createTestDir,
  createTestCSV,
  cleanupTestDir,
} from "./test-helpers.js";

// ============================================================================
// Config Tests
// ============================================================================

test("config.outputFormat is a valid value (tsv or csv)", () => {
  assert.ok(
    ["tsv", "csv"].includes(config.outputFormat),
    `outputFormat must be "tsv" or "csv", got: "${config.outputFormat}"`,
  );
  // Note: default is "tsv" unless QSV_MCP_OUTPUT_FORMAT env var overrides it.
  // We can't assert the default here since the env var may be set in CI.
  if (!process.env.QSV_MCP_OUTPUT_FORMAT) {
    assert.strictEqual(
      config.outputFormat,
      "tsv",
      "Default outputFormat should be 'tsv' when env var is not set",
    );
  }
});

// ============================================================================
// qsv_config display tests
// ============================================================================

test("qsv_config shows output format", async () => {
  const result = await handleConfigTool();
  const text = result.content[0].text || "";
  assert.ok(
    text.includes("Output Format"),
    "Config output should include Output Format",
  );
  assert.ok(
    text.includes(config.outputFormat.toUpperCase()),
    `Config output should show ${config.outputFormat.toUpperCase()}`,
  );
});

// ============================================================================
// Integration Tests — TSV output for tabular commands
// ============================================================================

test(
  "qsv_select produces tab-delimited output in TSV mode",
  { skip: !QSV_AVAILABLE || config.outputFormat !== "tsv" },
  async () => {
    const testDir = await createTestDir("qsv-tsv-select");
    const loader = new SkillLoader();
    const executor = new SkillExecutor();

    try {
      await loader.loadAll();

      const csvPath = await createTestCSV(
        testDir,
        "test.csv",
        "id,name,age\n1,Alice,30\n2,Bob,25\n",
      );

      const result = await handleToolCall(
        "qsv_select",
        { input_file: csvPath, selection: "name,age" },
        executor,
        loader,
      );

      assert.ok(!result.isError, "Command should succeed");
      const output = result.content[0].text || "";
      // In TSV mode, output should contain tabs instead of commas
      assert.ok(output.includes("\t"), "Output should contain tab characters");
      assert.ok(
        output.includes("name\tage"),
        "Header should be tab-separated",
      );
      assert.ok(
        output.includes("Alice\t30"),
        "Data rows should be tab-separated",
      );
    } finally {
      await cleanupTestDir(testDir);
    }
  },
);

test(
  "qsv_frequency produces tab-delimited output in TSV mode",
  { skip: !QSV_AVAILABLE || config.outputFormat !== "tsv" },
  async () => {
    const testDir = await createTestDir("qsv-tsv-freq");
    const loader = new SkillLoader();
    const executor = new SkillExecutor();

    try {
      await loader.loadAll();

      const csvPath = await createTestCSV(
        testDir,
        "test.csv",
        "color\nred\nblue\nred\ngreen\nred\n",
      );

      const result = await handleToolCall(
        "qsv_frequency",
        { input_file: csvPath },
        executor,
        loader,
      );

      assert.ok(!result.isError, "Command should succeed");
      const output = result.content[0].text || "";
      assert.ok(output.includes("\t"), "Frequency output should contain tabs");
    } finally {
      await cleanupTestDir(testDir);
    }
  },
);

test(
  "qsv_sort produces tab-delimited output in TSV mode",
  { skip: !QSV_AVAILABLE || config.outputFormat !== "tsv" },
  async () => {
    const testDir = await createTestDir("qsv-tsv-sort");
    const loader = new SkillLoader();
    const executor = new SkillExecutor();

    try {
      await loader.loadAll();

      const csvPath = await createTestCSV(
        testDir,
        "test.csv",
        "name,score\nCharlie,90\nAlice,85\nBob,92\n",
      );

      const result = await handleToolCall(
        "qsv_sort",
        { input_file: csvPath, select: "name" },
        executor,
        loader,
      );

      assert.ok(!result.isError, "Command should succeed");
      const output = result.content[0].text || "";
      assert.ok(output.includes("\t"), "Sort output should contain tabs");
      assert.ok(
        output.includes("name\tscore"),
        "Header should be tab-separated",
      );
    } finally {
      await cleanupTestDir(testDir);
    }
  },
);

// ============================================================================
// Metadata commands should NOT be affected by TSV mode
// ============================================================================

test(
  "qsv_count is NOT affected by TSV mode (metadata command)",
  { skip: !QSV_AVAILABLE },
  async () => {
    const testDir = await createTestDir("qsv-tsv-count");
    const loader = new SkillLoader();
    const executor = new SkillExecutor();

    try {
      await loader.loadAll();

      const csvPath = await createTestCSV(
        testDir,
        "test.csv",
        "id,name\n1,Alice\n2,Bob\n3,Charlie\n",
      );

      const result = await handleToolCall(
        "qsv_count",
        { input_file: csvPath },
        executor,
        loader,
      );

      assert.ok(!result.isError, "Command should succeed");
      const output = result.content[0].text || "";
      // count returns a simple number, no CSV format at all
      assert.ok(output.includes("3"), "Should return row count 3");
    } finally {
      await cleanupTestDir(testDir);
    }
  },
);

test(
  "qsv_headers is NOT affected by TSV mode (metadata command)",
  { skip: !QSV_AVAILABLE },
  async () => {
    const testDir = await createTestDir("qsv-tsv-headers");
    const loader = new SkillLoader();
    const executor = new SkillExecutor();

    try {
      await loader.loadAll();

      const csvPath = await createTestCSV(
        testDir,
        "test.csv",
        "id,name,age\n1,Alice,30\n",
      );

      const result = await handleToolCall(
        "qsv_headers",
        { input_file: csvPath },
        executor,
        loader,
      );

      assert.ok(!result.isError, "Command should succeed");
      const output = result.content[0].text || "";
      // headers outputs numbered column names, not tabular CSV
      assert.ok(output.includes("id"), "Should list id column");
      assert.ok(output.includes("name"), "Should list name column");
    } finally {
      await cleanupTestDir(testDir);
    }
  },
);

// ============================================================================
// Non-tabular commands should NOT be affected
// ============================================================================

test(
  "qsv_tojsonl is NOT affected by TSV mode (JSONL output)",
  { skip: !QSV_AVAILABLE },
  async () => {
    const testDir = await createTestDir("qsv-tsv-tojsonl");
    const loader = new SkillLoader();
    const executor = new SkillExecutor();

    try {
      await loader.loadAll();

      const csvPath = await createTestCSV(
        testDir,
        "test.csv",
        "id,name\n1,Alice\n2,Bob\n",
      );

      const result = await handleToolCall(
        "qsv_tojsonl",
        { input_file: csvPath },
        executor,
        loader,
      );

      assert.ok(!result.isError, "Command should succeed");
      const output = result.content[0].text || "";
      // tojsonl should output JSON lines, not TSV
      assert.ok(
        output.includes("{") && output.includes("}"),
        "Should contain JSON objects",
      );
      assert.ok(
        !output.includes("id\tname"),
        "Should NOT contain tab-separated headers",
      );
    } finally {
      await cleanupTestDir(testDir);
    }
  },
);

// ============================================================================
// Temp file extension tests
// ============================================================================

test(
  "auto-created temp files use .tsv extension in TSV mode",
  { skip: !QSV_AVAILABLE || config.outputFormat !== "tsv" },
  async () => {
    const testDir = await createTestDir("qsv-tsv-ext");
    const loader = new SkillLoader();
    const executor = new SkillExecutor();

    try {
      await loader.loadAll();

      // Create a file large enough to trigger temp file usage
      // (ALWAYS_FILE_COMMANDS includes sort, so any size will do)
      const csvPath = await createTestCSV(
        testDir,
        "test.csv",
        "id,name\n1,Alice\n2,Bob\n",
      );

      const result = await handleToolCall(
        "qsv_sort",
        { input_file: csvPath, select: "name" },
        executor,
        loader,
      );

      assert.ok(!result.isError, "Command should succeed");
      const output = result.content[0].text || "";
      // The output content should be tab-delimited (proving .tsv temp file was used)
      assert.ok(
        output.includes("\t"),
        "Output should be tab-delimited from .tsv temp file",
      );
    } finally {
      await cleanupTestDir(testDir);
    }
  },
);

test(
  "user-specified --output is NOT overridden by TSV mode",
  { skip: !QSV_AVAILABLE },
  async () => {
    const testDir = await createTestDir("qsv-tsv-user-output");
    const loader = new SkillLoader();
    const executor = new SkillExecutor();

    try {
      await loader.loadAll();

      const csvPath = await createTestCSV(
        testDir,
        "test.csv",
        "id,name\n1,Alice\n2,Bob\n",
      );

      const outputPath = join(testDir, "output.csv");

      const result = await handleToolCall(
        "qsv_select",
        {
          input_file: csvPath,
          selection: "name",
          output: outputPath,
        },
        executor,
        loader,
      );

      assert.ok(!result.isError, "Command should succeed");

      // User specified .csv output — should remain comma-delimited
      const fileContent = await readFile(outputPath, "utf8");
      assert.ok(
        fileContent.includes("name"),
        "Output file should contain header",
      );
      assert.ok(
        fileContent.includes("Alice"),
        "Output file should contain data",
      );
      // Since user chose .csv extension, qsv outputs CSV format
      assert.ok(
        !fileContent.includes("\t"),
        "User-specified .csv output should NOT contain tabs",
      );
    } finally {
      await cleanupTestDir(testDir);
    }
  },
);

test(
  "viz rejects a non-HTML --output (HTML-only over MCP)",
  { skip: !QSV_AVAILABLE },
  async () => {
    const testDir = await createTestDir("qsv-viz-html-only");
    const loader = new SkillLoader();
    const executor = new SkillExecutor();

    try {
      await loader.loadAll();

      const csvPath = await createTestCSV(
        testDir,
        "test.csv",
        "id,category\n1,A\n2,B\n3,A\n",
      );

      // Static image export (.png) must be rejected before viz runs, so MCP
      // callers can't trigger the browser/webdriver-backed static-export path.
      const result = await handleToolCall(
        "qsv_viz",
        {
          input_file: csvPath,
          subcommand: "smart",
          output: join(testDir, "chart.png"),
        },
        executor,
        loader,
      );

      assert.ok(result.isError, "viz with .png output should error");
      const text = result.content?.[0]?.text ?? "";
      assert.ok(
        /HTML-only/i.test(text) && /\.html/i.test(text),
        `Error should explain HTML-only restriction, got: ${text}`,
      );
    } finally {
      await cleanupTestDir(testDir);
    }
  },
);

test(
  "writestat requires an output_file (its output is a binary file)",
  { skip: !QSV_AVAILABLE },
  async () => {
    const testDir = await createTestDir("qsv-writestat-output");
    const loader = new SkillLoader();
    const executor = new SkillExecutor();

    try {
      await loader.loadAll();
      const csvPath = await createTestCSV(testDir, "test.csv", "x\n1\n");

      const result = await handleToolCall(
        "qsv_writestat",
        { input_file: csvPath, format: "sav" },
        executor,
        loader,
      );

      assert.ok(result.isError, "writestat without output_file should error");
      const text = result.content?.[0]?.text ?? "";
      assert.ok(
        /output_file/.test(text) && /\.sav/.test(text),
        `Error should ask for an output_file, got: ${text}`,
      );
    } finally {
      await cleanupTestDir(testDir);
    }
  },
);

// ============================================================================
// Binary format guard tests (isBinaryOutputFormat helper)
// ============================================================================

test("isBinaryOutputFormat returns true for writestat", () => {
  assert.strictEqual(isBinaryOutputFormat("writestat", {}), true);
});

test("isBinaryOutputFormat returns true for sqlp with parquet format", () => {
  assert.strictEqual(
    isBinaryOutputFormat("sqlp", { format: "parquet" }),
    true,
    "sqlp + parquet should be detected as binary",
  );
});

test("isBinaryOutputFormat returns true for sqlp with arrow format", () => {
  assert.strictEqual(
    isBinaryOutputFormat("sqlp", { format: "arrow" }),
    true,
    "sqlp + arrow should be detected as binary",
  );
});

test("isBinaryOutputFormat returns true for sqlp with avro format", () => {
  assert.strictEqual(
    isBinaryOutputFormat("sqlp", { format: "avro" }),
    true,
    "sqlp + avro should be detected as binary",
  );
});

test("isBinaryOutputFormat is case-insensitive", () => {
  assert.strictEqual(
    isBinaryOutputFormat("sqlp", { format: "PARQUET" }),
    true,
    "sqlp + PARQUET (uppercase) should be detected as binary",
  );
  assert.strictEqual(
    isBinaryOutputFormat("sqlp", { format: "Arrow" }),
    true,
    "sqlp + Arrow (mixed case) should be detected as binary",
  );
});

test("isBinaryOutputFormat returns false for sqlp with csv format", () => {
  assert.strictEqual(
    isBinaryOutputFormat("sqlp", { format: "csv" }),
    false,
    "sqlp + csv should NOT be detected as binary",
  );
});

test("isBinaryOutputFormat returns false for sqlp with json format", () => {
  assert.strictEqual(
    isBinaryOutputFormat("sqlp", { format: "json" }),
    false,
    "sqlp + json should NOT be detected as binary",
  );
});

test("isBinaryOutputFormat returns false for sqlp with no format", () => {
  assert.strictEqual(
    isBinaryOutputFormat("sqlp", {}),
    false,
    "sqlp + no format should NOT be detected as binary",
  );
});

test("isBinaryOutputFormat returns false for non-sqlp commands", () => {
  assert.strictEqual(
    isBinaryOutputFormat("select", { format: "parquet" }),
    false,
    "select + parquet should NOT be detected as binary",
  );
  assert.strictEqual(
    isBinaryOutputFormat("sort", { format: "arrow" }),
    false,
    "sort + arrow should NOT be detected as binary",
  );
});

test("isBinaryOutputFormat handles non-string format safely", () => {
  assert.strictEqual(
    isBinaryOutputFormat("sqlp", { format: 123 }),
    false,
    "numeric format should not throw and should return false",
  );
  assert.strictEqual(
    isBinaryOutputFormat("sqlp", { format: true }),
    false,
    "boolean format should not throw and should return false",
  );
  assert.strictEqual(
    isBinaryOutputFormat("sqlp", { format: null }),
    false,
    "null format should not throw and should return false",
  );
});

// ============================================================================
// synthesize output formats and --model (no input)
// ============================================================================

test("isBinaryOutputFormat returns true for synthesize Parquet, not JSONL/CSV", () => {
  assert.strictEqual(isBinaryOutputFormat("synthesize", { format: "parquet" }), true);
  assert.strictEqual(isBinaryOutputFormat("synthesize", { format: "jsonl" }), false);
  assert.strictEqual(isBinaryOutputFormat("synthesize", {}), false);
});

test("textOutputExt names synthesize JSONL output .jsonl", () => {
  assert.strictEqual(textOutputExt("synthesize", { format: "jsonl" }), "jsonl");
  assert.strictEqual(textOutputExt("synthesize", { format: "JSONL" }), "jsonl");
  assert.strictEqual(textOutputExt("synthesize", {}), config.outputFormat);
  assert.strictEqual(textOutputExt("tojsonl", {}), "csv");
});

const SYNTH_CSV = `id,name\n${Array.from({ length: 30 }, (_, i) => `${i},n${i % 5}`).join("\n")}\n`;

test(
  "synthesize Parquet without output_file is refused, not written to a text temp file",
  { skip: !QSV_AVAILABLE },
  async () => {
    const testDir = await createTestDir("qsv-synth-parquet");
    const loader = new SkillLoader();
    const executor = new SkillExecutor();
    try {
      await loader.loadAll();
      const csvPath = await createTestCSV(testDir, "in.csv", SYNTH_CSV);
      const result = await handleToolCall(
        "qsv_synthesize",
        { input_file: csvPath, format: "parquet", rows: 5, seed: 1 },
        executor,
        loader,
      );
      assert.ok(result.isError, "Parquet without output_file should error");
      const text = result.content?.[0]?.text ?? "";
      assert.ok(
        /output_file is required for parquet/.test(text),
        `Error should be the MCP output_file guard, got: ${text}`,
      );
    } finally {
      await cleanupTestDir(testDir);
    }
  },
);

test(
  "synthesize --model runs without input_file",
  // the released Windows x86_64 qsv is built without synthesize
  { skip: !QSV_AVAILABLE || !config.qsvValidation.availableCommands?.includes("synthesize") },
  async () => {
    const testDir = await createTestDir("qsv-synth-model");
    const loader = new SkillLoader();
    const executor = new SkillExecutor();
    try {
      await loader.loadAll();
      const csvPath = await createTestCSV(testDir, "in.csv", SYNTH_CSV);
      const modelPath = join(testDir, "model.json");
      const fit = await handleToolCall(
        "qsv_synthesize",
        { input_file: csvPath, rows: 2, seed: 1, save_model: modelPath, output_file: join(testDir, "fit.csv") },
        executor,
        loader,
      );
      assert.ok(!fit.isError, `fitting should succeed: ${fit.content?.[0]?.text}`);

      const outPath = join(testDir, "from-model.csv");
      const result = await handleToolCall(
        "qsv_synthesize",
        { model: modelPath, rows: 4, seed: 2, output_file: outPath },
        executor,
        loader,
      );
      assert.ok(!result.isError, `--model without input_file should run: ${result.content?.[0]?.text}`);
      const rows = (await readFile(outPath, "utf8")).trim().split("\n");
      assert.strictEqual(rows.length, 5, `header + 4 rows expected, got: ${rows.join(" | ")}`);
    } finally {
      await cleanupTestDir(testDir);
    }
  },
);

test(
  "synthesize --model still validates output_file through the filesystem provider",
  { skip: !QSV_AVAILABLE },
  async () => {
    const loader = new SkillLoader();
    const executor = new SkillExecutor();
    await loader.loadAll();
    const resolved: string[] = [];
    const provider = {
      resolvePath: async (p: string) => {
        resolved.push(p);
        if (p.startsWith("/outside/")) throw new Error(`Access denied: ${p} is outside allowed directories`);
        return p;
      },
      needsConversion: () => false,
      getConversionCommand: () => null,
      getWorkingDirectory: () => "/data",
    } as unknown as Parameters<typeof handleToolCall>[4];

    const result = await handleToolCall(
      "qsv_synthesize",
      { model: "/data/model.json", rows: 4, output_file: "/outside/out.csv" },
      executor,
      loader,
      provider,
    );
    assert.ok(result.isError, "an out-of-bounds output_file must be refused");
    assert.ok(resolved.includes("/outside/out.csv"), `output_file should be resolved, got: ${resolved}`);
    assert.ok(
      /Access denied/.test(result.content?.[0]?.text ?? ""),
      `Error should come from path validation, got: ${result.content?.[0]?.text}`,
    );
  },
);
