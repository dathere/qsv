/**
 * Tests for MCP App (directory picker) functionality.
 *
 * Validates:
 * - _meta.ui presence in tool definitions
 * - clientSupportsApps() capability detection logic
 * - Resource handler returning valid HTML for ui://qsv/directory-picker
 * - qsv_browse_directory handler with temp directory tree
 */

import { describe, test, beforeEach, afterEach } from "node:test";
import assert from "node:assert";
import { writeFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import { EXTENSION_ID, getUiCapability, RESOURCE_MIME_TYPE } from "@modelcontextprotocol/ext-apps/server";
import { fileURLToPath } from "node:url";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { getDefaultEnvironment, StdioClientTransport } from "@modelcontextprotocol/sdk/client/stdio.js";
import type { ClientCapabilities } from "@modelcontextprotocol/sdk/types.js";
import { ELICITATION_EXEMPT_TOOLS } from "../src/tool-constants.js";
import { createTestDir, cleanupTestDir, QSV_AVAILABLE } from "./test-helpers.js";

describe("MCP App tool definitions", () => {
  test("qsv_set_working_dir includes _meta.ui when enableMcpApps is true", async () => {
    const { createSetWorkingDirTool } = await import("../src/mcp-tools.js");
    const { config } = await import("../src/config.js");
    const mutableConfig = config as { -readonly [K in keyof typeof config]: (typeof config)[K] };
    const original = mutableConfig.enableMcpApps;
    try {
      mutableConfig.enableMcpApps = true;
      const tool = createSetWorkingDirTool();
      assert.ok(tool._meta, "tool should have _meta when apps enabled");
      const ui = tool._meta!.ui as Record<string, unknown>;
      assert.ok(ui, "tool._meta should have ui");
      assert.strictEqual(ui.resourceUri, "ui://qsv/directory-picker");
    } finally {
      mutableConfig.enableMcpApps = original;
    }
  });

  test("qsv_set_working_dir omits _meta when enableMcpApps is false", async () => {
    const { createSetWorkingDirTool } = await import("../src/mcp-tools.js");
    const { config } = await import("../src/config.js");
    const mutableConfig = config as { -readonly [K in keyof typeof config]: (typeof config)[K] };
    const original = mutableConfig.enableMcpApps;
    try {
      mutableConfig.enableMcpApps = false;
      const tool = createSetWorkingDirTool();
      assert.strictEqual(tool._meta, undefined, "tool should not have _meta when apps disabled");
    } finally {
      mutableConfig.enableMcpApps = original;
    }
  });

  test("qsv_browse_directory has _meta.ui.visibility: ['app']", async () => {
    const { createBrowseDirectoryTool } = await import("../src/mcp-tools.js");
    const tool = createBrowseDirectoryTool();

    assert.ok(tool._meta, "tool should have _meta");
    const ui = tool._meta!.ui as Record<string, unknown>;
    assert.ok(ui, "tool._meta should have ui");
    assert.deepStrictEqual(ui.visibility, ["app"]);
  });

  test("qsv_browse_directory directory param is optional", async () => {
    const { createBrowseDirectoryTool } = await import("../src/mcp-tools.js");
    const tool = createBrowseDirectoryTool();

    const required = tool.inputSchema.required;
    assert.ok(!required || !required.includes("directory"), "directory should not be required");
  });
});

describe("McpToolDefinition _meta type", () => {
  test("_meta field is optional on McpToolDefinition", async () => {
    // Import and create a tool without _meta to verify the type allows it
    const { createGetWorkingDirTool } = await import("../src/mcp-tools.js");
    const tool = createGetWorkingDirTool();

    // Tools that don't declare _meta should not have the property
    const hasMeta = Object.prototype.hasOwnProperty.call(tool as object, "_meta");
    assert.strictEqual(hasMeta, false, "tool without _meta should not define _meta at runtime");
  });
});

describe("clientSupportsApps detection", () => {
  // These tests mirror the detection logic from mcp-server.ts
  // using the ext-apps SDK's getUiCapability directly.

  test("returns undefined when capabilities are undefined", () => {
    const result = getUiCapability(undefined);
    assert.strictEqual(result, undefined);
  });

  test("returns undefined when no extensions field", () => {
    const result = getUiCapability({});
    assert.strictEqual(result, undefined);
  });

  test("returns undefined when extensions exist but no ui extension", () => {
    const result = getUiCapability({ extensions: { "some.other": {} } });
    assert.strictEqual(result, undefined);
  });

  test("returns capability when ui extension is present with correct MIME type", () => {
    const caps = {
      extensions: {
        [EXTENSION_ID]: {
          mimeTypes: [RESOURCE_MIME_TYPE],
        },
      },
    };
    const result = getUiCapability(caps);
    assert.ok(result, "should return capability object");
    assert.ok(result!.mimeTypes?.includes(RESOURCE_MIME_TYPE));
  });
});

describe("MCP Apps support over a real connection", { skip: !QSV_AVAILABLE }, () => {
  const serverPath = fileURLToPath(new URL("../src/mcp-server.js", import.meta.url));
  let testDir: string;

  beforeEach(async () => {
    testDir = await createTestDir("qsv-mcp-apps");
  });

  afterEach(async () => {
    await cleanupTestDir(testDir);
  });

  async function browseDirectoryAs(capabilities: ClientCapabilities, enableApps = "true") {
    const env: Record<string, string> = {
      ...getDefaultEnvironment(),
      QSV_MCP_WORKING_DIR: testDir,
      QSV_MCP_ALLOWED_DIRS: testDir,
      QSV_MCP_ENABLE_APPS: enableApps,
    };
    if (process.env.QSV_MCP_BIN_PATH) env.QSV_MCP_BIN_PATH = process.env.QSV_MCP_BIN_PATH;

    const client = new Client({ name: "mcp-app-test", version: "1.0.0" }, { capabilities });
    try {
      await client.connect(
        new StdioClientTransport({ command: process.execPath, args: [serverPath], env, cwd: testDir, stderr: "ignore" }),
      );
      const { tools } = await client.listTools();
      const result = await client.callTool({ name: "qsv_browse_directory", arguments: { directory: testDir } });
      return {
        listed: tools.some((tool) => tool.name === "qsv_browse_directory"),
        refused: result.isError === true,
      };
    } finally {
      await client.close();
    }
  }

  const appsCapable = { extensions: { [EXTENSION_ID]: { mimeTypes: [RESOURCE_MIME_TYPE] } } };

  test("a client that declares the ui extension can use qsv_browse_directory", async () => {
    assert.deepStrictEqual(await browseDirectoryAs(appsCapable), { listed: true, refused: false });
  });

  test("a client without the ui extension cannot", async () => {
    assert.deepStrictEqual(await browseDirectoryAs({}), { listed: false, refused: true });
  });

  test("a ui extension without the MCP App MIME type is not enough", async () => {
    const capabilities = { extensions: { [EXTENSION_ID]: { mimeTypes: ["text/html"] } } };
    assert.deepStrictEqual(await browseDirectoryAs(capabilities), { listed: false, refused: true });
  });

  test("QSV_MCP_ENABLE_APPS=false turns it off for a capable client", async () => {
    assert.deepStrictEqual(await browseDirectoryAs(appsCapable, "false"), { listed: false, refused: true });
  });
});

describe("directory picker HTML resource", () => {
  test("getDirectoryPickerHtml returns valid HTML", async () => {
    const { getDirectoryPickerHtml } = await import("../src/ui/directory-picker-html.js");
    const html = getDirectoryPickerHtml();

    assert.ok(html.includes("<!DOCTYPE html>"), "should be an HTML document");
    assert.ok(html.includes("qsv Directory Picker"), "should have title");
    assert.ok(html.includes("qsv_browse_directory"), "should reference browse tool");
    assert.ok(html.includes("qsv_set_working_dir"), "should reference set_working_dir tool");
    assert.ok(html.includes("class App"), "should include inline App SDK shim");
    assert.ok(html.includes("applyDocumentTheme"), "should support theming");
    assert.ok(html.includes("applyHostStyleVariables"), "should apply host style variables");
  });

  test("HTML includes App connection and tool input handler", async () => {
    const { getDirectoryPickerHtml } = await import("../src/ui/directory-picker-html.js");
    const html = getDirectoryPickerHtml();

    assert.ok(html.includes("app.connect()"), "should connect to host");
    assert.ok(html.includes("app.ontoolresult"), "should handle tool result");
    assert.ok(html.includes("app.callServerTool"), "should call server tools");
  });
});

describe("RESOURCE_MIME_TYPE", () => {
  test("is text/html;profile=mcp-app", () => {
    assert.strictEqual(RESOURCE_MIME_TYPE, "text/html;profile=mcp-app");
  });
});

describe("scanDirectory (extracted from qsv_browse_directory handler)", () => {
  let testDir: string;

  beforeEach(async () => {
    testDir = await createTestDir("qsv-browse");

    // Create a directory tree:
    // testDir/
    //   data/
    //     sales.csv
    //     report.xlsx
    //     subdir/
    //   empty/
    //   .hidden/
    //     secret.csv
    //   readme.txt
    //   prices.csv

    mkdirSync(join(testDir, "data"));
    mkdirSync(join(testDir, "data", "subdir"));
    mkdirSync(join(testDir, "empty"));
    mkdirSync(join(testDir, ".hidden"));

    writeFileSync(join(testDir, "data", "sales.csv"), "a,b\n1,2\n");
    writeFileSync(join(testDir, "data", "report.xlsx"), "fake");
    writeFileSync(join(testDir, ".hidden", "secret.csv"), "x\n1\n");
    writeFileSync(join(testDir, "readme.txt"), "hello");
    writeFileSync(join(testDir, "prices.csv"), "x,y\n3,4\n");
  });

  afterEach(async () => {
    await cleanupTestDir(testDir);
  });

  test("returns correct subdirectories and tabular file count", async () => {
    const { scanDirectory } = await import("../src/browse-directory.js");
    const result = await scanDirectory(testDir);

    assert.strictEqual(result.currentPath, testDir);
    assert.ok(result.parent !== null, "non-root dir should have a parent");

    // Top-level tabular files: prices.csv (readme.txt is not tabular)
    assert.strictEqual(result.tabularFileCount, 1, "should count 1 tabular file at top level");

    // Visible subdirectories: data, empty  (.hidden is filtered out)
    const dirNames = result.subdirectories.map(d => d.name).sort();
    assert.deepStrictEqual(dirNames, ["data", "empty"]);
    assert.ok(!dirNames.includes(".hidden"), ".hidden should be filtered out");
  });

  test("counts tabular files and subdirs inside subdirectories", async () => {
    const { scanDirectory } = await import("../src/browse-directory.js");
    const result = await scanDirectory(testDir);

    const dataDir = result.subdirectories.find(d => d.name === "data");
    assert.ok(dataDir, "should include data directory");
    assert.strictEqual(dataDir!.tabularFileCount, 2, "data/ has sales.csv and report.xlsx");
    assert.strictEqual(dataDir!.subdirCount, 1, "data/ has subdir/");

    const emptyDir = result.subdirectories.find(d => d.name === "empty");
    assert.ok(emptyDir, "should include empty directory");
    assert.strictEqual(emptyDir!.tabularFileCount, 0);
    assert.strictEqual(emptyDir!.subdirCount, 0);
  });

  test("subdirectories are sorted alphabetically (case-insensitive)", async () => {
    mkdirSync(join(testDir, "Zebra"));
    mkdirSync(join(testDir, "alpha"));

    const { scanDirectory } = await import("../src/browse-directory.js");
    const result = await scanDirectory(testDir);

    const names = result.subdirectories.map(d => d.name);
    // Expected order: alpha, data, empty, Zebra
    assert.strictEqual(names[0], "alpha");
    assert.strictEqual(names[names.length - 1], "Zebra");
  });

  test("throws for non-existent directory", async () => {
    const { scanDirectory } = await import("../src/browse-directory.js");
    await assert.rejects(
      () => scanDirectory(join(testDir, "nonexistent")),
      /no such file|not accessible|ENOENT/i,
    );
  });

  test("throws for a file path (not a directory)", async () => {
    const { scanDirectory } = await import("../src/browse-directory.js");
    await assert.rejects(
      () => scanDirectory(join(testDir, "readme.txt")),
      /not a directory/i,
    );
  });

  test("TABULAR_EXTS covers expected extensions", async () => {
    const { TABULAR_EXTS } = await import("../src/browse-directory.js");
    for (const ext of [".csv", ".tsv", ".tab", ".ssv", ".parquet", ".pq", ".pqt", ".jsonl", ".ndjson", ".json", ".xlsx", ".xls", ".xlsm", ".xlsb", ".ods"]) {
      assert.ok(TABULAR_EXTS.has(ext), `should include ${ext}`);
    }
    assert.ok(!TABULAR_EXTS.has(".txt"), "should not include .txt");
    assert.ok(!TABULAR_EXTS.has(".pdf"), "should not include .pdf");
  });
});

describe("ELICITATION_EXEMPT_TOOLS includes browse_directory", () => {
  // This asserted against a locally declared Set under the comment "Mirror the server's exempt
  // tools set" -- so it confirmed only that the copy contained what the copy had just listed, and
  // the copy had already drifted out of qsv_setup. It now reads the production set.
  test("qsv_browse_directory is exempt from first-use elicitation", () => {
    // browse_directory is the MCP Apps directory picker: prompting for a working directory before
    // the user may browse for one is circular, which is why this tool in particular is exempt.
    assert.ok(
      ELICITATION_EXEMPT_TOOLS.has("qsv_browse_directory"),
      "the app-mode directory picker must not itself trigger the directory prompt",
    );
  });
});
