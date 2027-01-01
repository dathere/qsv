use std::{env, process::Command, sync::OnceLock};

use serial_test::serial;

use crate::workdir::Workdir;

/* NOTE: If you want to run these tests, set QSV_TEST_DESCRIBEGPT=1 and install
LM Studio (https://lmstudio.ai), then load the openai/gpt-oss-20b model with
context window set to at least 10,000 tokens.

Additionally, the four model-selection tests (describegpt_env_var_overrides,
describegpt_different_model, describegpt_model_precedence_cli_over_env and
describegpt_model_precedence_env_over_default) explicitly request a
deepseek/deepseek-r1-* model and are skipped unless one is also loaded.
*/

// Set QSV_TIMEOUT=0 for all tests to disable timeouts
// Set QSV_LLM_BASE_URL to localhost:1234/v1
// Set QSV_LLM_API_KEY to empty string
fn set_describegpt_testing_envvars(cmd: &mut std::process::Command) {
    cmd.env("QSV_TIMEOUT", "0")
        .env("QSV_LLM_BASE_URL", "http://localhost:1234/v1")
        .env("QSV_LLM_API_KEY", "");
}

// Probe the local LLM once and cache which of the required models are loaded.
// Returns (has_openai, has_deepseek). Any failure of the base gate
// (QSV_TEST_DESCRIBEGPT unset, non-localhost base URL, server unreachable,
// unparseable model list) yields (false, false).
fn loaded_models() -> (bool, bool) {
    static LOADED_MODELS: OnceLock<(bool, bool)> = OnceLock::new();

    *LOADED_MODELS.get_or_init(|| {
        // check if QSV_TEST_DESCRIBEGPT is set to enable these tests
        if env::var("QSV_TEST_DESCRIBEGPT").is_err() {
            return (false, false);
        }

        // check if QSV_LLM_BASE_URL is set and its on localhost
        if let Ok(base_url) = env::var("QSV_LLM_BASE_URL") {
            if base_url.contains("localhost") {
                // check if local LLM is listening by checking the model list
                let mut cmd = Command::new("curl");
                cmd.arg(format!("{}/models", base_url.trim_end_matches('/')));
                match cmd.output() {
                    Ok(output) => {
                        if !output.status.success() {
                            return (false, false);
                        }

                        // Parse the JSON response to check for required models
                        if let Ok(response_str) = String::from_utf8(output.stdout)
                            && let Ok(json_value) =
                                serde_json::from_str::<serde_json::Value>(&response_str)
                            && let Some(data) = json_value.get("data")
                            && let Some(models) = data.as_array()
                        {
                            let mut has_deepseek = false;
                            let mut has_openai = false;

                            for model in models {
                                if let Some(id) = model.get("id").and_then(|v| v.as_str()) {
                                    if id.contains("deepseek/deepseek-r1") {
                                        has_deepseek = true;
                                    }
                                    if id.contains("openai/gpt-oss") {
                                        has_openai = true;
                                    }
                                }
                            }

                            return (has_openai, has_deepseek);
                        }
                        (false, false)
                    },
                    Err(_) => (false, false),
                }
            } else {
                (false, false)
            }
        } else {
            (false, false)
        }
    })
}

// The vast majority of the live tests run against the built-in default model
// (openai/gpt-oss-20b), so only that model is required here.
fn is_local_llm_available() -> bool {
    loaded_models().0
}

// Only the handful of model-selection tests that explicitly ask for
// deepseek/deepseek-r1-* need this.
fn is_deepseek_available() -> bool {
    let (has_openai, has_deepseek) = loaded_models();
    if has_openai && !has_deepseek {
        eprintln!(
            "SKIPPING: this test requires a deepseek/deepseek-r1 model to be loaded in the local \
             LLM."
        );
    }
    has_deepseek
}

// Providing an invalid API key with --api-key without
// the environment variable set should result in an error
#[test]
fn describegpt_invalid_api_key() {
    if is_local_llm_available() {
        // skip test if local LLM is available as they often
        // dont require API keys
        return;
    }
    let wrk = Workdir::new("describegpt");
    // Create a CSV file with sample data
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Run the command
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.env("QSV_LLM_BASE_URL", "")
        .arg("in.csv")
        .arg("--all")
        .args(["--format", "json"])
        .args(["--api-key", "INVALIDKEY"])
        .args(["--max-tokens", "100"])
        .arg("--no-cache");

    wrk.assert_err(&mut cmd);
}

// Verify --user-agent is passed to LLM API
#[test]
#[serial]
fn describegpt_user_agent() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt");
    // Create a CSV file with sample data
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Run the command
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--all")
        .args(["--format", "json"])
        .args([
            "--user-agent",
            "Mozilla/5.0 (platform; rv:geckoversion) Gecko/geckotrail Firefox/firefoxversion",
        ]);

    // Check that the command ran successfully
    wrk.assert_success(&mut cmd);
}

// Valid use of describegpt
#[test]
#[serial]
fn describegpt_valid() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt");

    // Create a CSV file with sample data
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Run the command
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv").arg("--all");

    // Check that the command ran successfully
    wrk.assert_success(&mut cmd);
}

// Valid use of describegpt with --json
#[test]
#[serial]
fn describegpt_valid_json() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt");

    // Create a CSV file with sample data
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Run the command
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv").arg("--all").args(["--format", "json"]);

    // Check that the output is valid JSON
    let got = wrk.stdout_on_success::<String>(&mut cmd);
    match serde_json::from_str::<serde_json::Value>(&got) {
        Ok(_) => (),
        Err(e) => panic!("Error parsing JSON: {e}"),
    }

    // Check that the command ran successfully
}
// Test individual flags: --description
#[test]
#[serial]
fn describegpt_description_flag() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt");

    // Create a CSV file with sample data
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Run the command with only --description

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv").arg("--description");

    // Check that the command ran successfully
    wrk.assert_success(&mut cmd);
}

// Test individual flags: --dictionary
#[test]
#[serial]
fn describegpt_dictionary_flag() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt");

    // Create a CSV file with sample data
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Run the command with only --dictionary
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv").arg("--dictionary").arg("--no-cache");

    // Check that the command ran successfully
    wrk.assert_success(&mut cmd);
}

// Test that --context-file injects its contents into the rendered prompt as the
// `{{ context }}` template variable. Uses --prepare-context so no LLM is needed:
// the prompts are rendered and emitted as JSON without calling the model.
#[test]
fn describegpt_context_file_injects_into_prompt() {
    let wrk = Workdir::new("describegpt_context");

    wrk.create(
        "in.csv",
        vec![svec!["id", "city"], svec!["1", "NYC"], svec!["2", "LA"]],
    );
    wrk.create_from_string(
        "context.md",
        "# Provenance\nData from the 2020 municipal survey. The city field uses IATA-style \
         codes.\n",
    );

    // With --context-file, the rendered system prompt must contain the context block.
    // Capture Output once and assert success before inspecting stdout, so a non-zero
    // exit that still emits partial output can't mask a failure.
    let mut cmd = wrk.command("describegpt");
    cmd.arg("in.csv")
        .arg("--dictionary")
        .arg("--prepare-context")
        .args(["--context-file", "context.md"])
        .arg("--no-cache");
    let output = cmd.output().expect("describegpt should run");
    assert!(
        output.status.success(),
        "describegpt exited non-zero\nstderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let got = String::from_utf8(output.stdout).expect("describegpt stdout should be UTF-8");
    assert!(
        got.contains("ADDITIONAL CONTEXT"),
        "context block missing from prepared prompt"
    );
    assert!(
        got.contains("municipal survey"),
        "context file contents missing from prepared prompt"
    );

    // Without --context-file, the context block must be absent.
    let mut cmd_no_ctx = wrk.command("describegpt");
    cmd_no_ctx
        .arg("in.csv")
        .arg("--dictionary")
        .arg("--prepare-context")
        .arg("--no-cache");
    let output_no_ctx = cmd_no_ctx.output().expect("describegpt should run");
    assert!(
        output_no_ctx.status.success(),
        "describegpt exited non-zero\nstderr: {}",
        String::from_utf8_lossy(&output_no_ctx.stderr)
    );
    let got_no_ctx =
        String::from_utf8(output_no_ctx.stdout).expect("describegpt stdout should be UTF-8");
    assert!(
        !got_no_ctx.contains("ADDITIONAL CONTEXT"),
        "context block should be absent when --context-file is not set"
    );
}

// Test that a missing --context-file is a hard error.
#[test]
fn describegpt_context_file_missing_errors() {
    let wrk = Workdir::new("describegpt_context_err");

    wrk.create("in.csv", vec![svec!["id"], svec!["1"]]);

    let mut cmd = wrk.command("describegpt");
    cmd.arg("in.csv")
        .arg("--dictionary")
        .arg("--prepare-context")
        .args(["--context-file", "does_not_exist.md"])
        .arg("--no-cache");

    // Run once and check both exit status and stderr, avoiding a duplicate invocation.
    let output = cmd.output().expect("describegpt should run");
    assert!(
        !output.status.success(),
        "describegpt should fail on a missing --context-file"
    );
    let got = String::from_utf8_lossy(&output.stderr);
    assert!(
        got.contains("Failed to read --context-file"),
        "expected context-file read error, got: {got}"
    );
}

// Test that a text --context-file is injected into the USER message, NOT the system prompt
// (the historical behavior was to inject into the system prompt).
#[test]
fn describegpt_context_file_moves_to_user_role() {
    let wrk = Workdir::new("describegpt_context_user_role");

    wrk.create(
        "in.csv",
        vec![svec!["id", "city"], svec!["1", "NYC"], svec!["2", "LA"]],
    );
    wrk.create_from_string(
        "context.md",
        "# Provenance\nData from the 2020 municipal survey.\n",
    );

    let mut cmd = wrk.command("describegpt");
    cmd.arg("in.csv")
        .arg("--dictionary")
        .arg("--prepare-context")
        .args(["--context-file", "context.md"])
        .arg("--no-cache");
    let output = cmd.output().expect("describegpt should run");
    assert!(
        output.status.success(),
        "describegpt exited non-zero\nstderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let got = String::from_utf8(output.stdout).expect("describegpt stdout should be UTF-8");
    let v: serde_json::Value = serde_json::from_str(&got).expect("prepare-context emits JSON");
    let phase = &v["phases"][0];
    let sys = phase["system_prompt"].as_str().expect("system_prompt");
    let usr = phase["user_prompt"].as_str().expect("user_prompt");

    assert!(
        usr.contains("ADDITIONAL CONTEXT") && usr.contains("municipal survey"),
        "context must be injected into the user prompt, got: {usr}"
    );
    assert!(
        !sys.contains("ADDITIONAL CONTEXT") && !sys.contains("municipal survey"),
        "context must NOT be in the system prompt, got: {sys}"
    );
}

// Test that a PDF --context-file is detected and surfaces an attachment MARKER in the user
// prompt (the base64 bytes ride in a separate content block built only at inference time, so
// they don't appear in --prepare-context output).
#[test]
fn describegpt_context_file_pdf_attachment_marker() {
    let wrk = Workdir::new("describegpt_context_pdf");

    wrk.create("in.csv", vec![svec!["id", "city"], svec!["1", "NYC"]]);

    // A minimal but well-formed PDF (the "%PDF-" signature drives MIME detection).
    wrk.create_from_string(
        "notes.pdf",
        "%PDF-1.4\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages \
         /Kids [3 0 R] /Count 1 >>\nendobj\n3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 \
         612 792] >>\nendobj\nxref\n0 4\n0000000000 65535 f \ntrailer\n<< /Root 1 0 R /Size 4 \
         >>\nstartxref\n0\n%%EOF\n",
    );

    let mut cmd = wrk.command("describegpt");
    cmd.arg("in.csv")
        .arg("--dictionary")
        .arg("--prepare-context")
        .args(["--context-file", "notes.pdf"])
        .arg("--no-cache");
    let output = cmd.output().expect("describegpt should run");
    assert!(
        output.status.success(),
        "describegpt exited non-zero\nstderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let got = String::from_utf8(output.stdout).expect("describegpt stdout should be UTF-8");
    let v: serde_json::Value = serde_json::from_str(&got).expect("prepare-context emits JSON");
    let phase = &v["phases"][0];
    let usr = phase["user_prompt"].as_str().expect("user_prompt");

    assert!(
        usr.contains("notes.pdf") && usr.contains("Attached document"),
        "PDF attachment marker must appear in the user prompt, got: {usr}"
    );
    // The raw base64 file bytes must NOT leak into the rendered prompt text.
    assert!(
        !usr.contains("base64,"),
        "base64 data must not appear in the prepared prompt text, got: {usr}"
    );
}

// Test that --dictionary --infer-content-type infers inter-column relationships
// and emits them as a structurally-valid `relationships` array (consumed by
// `synthesize` to preserve inter-column structure).
#[test]
#[serial]
fn describegpt_dictionary_relationships() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt");

    // A dataset with three obvious inter-column relationships: a date ordering
    // (created <= closed), a numeric ordering (subtotal <= total), and a
    // categorical functional dependency (city -> state).
    wrk.create_indexed(
        "in.csv",
        vec![
            svec![
                "created_date",
                "closed_date",
                "city",
                "state",
                "subtotal",
                "total"
            ],
            svec!["2023-01-05", "2023-01-20", "Boston", "MA", "100", "108"],
            svec!["2023-02-10", "2023-03-15", "Chicago", "IL", "250", "270"],
            svec!["2023-03-01", "2023-03-05", "Boston", "MA", "50", "54"],
            svec!["2023-04-12", "2023-06-01", "Chicago", "IL", "500", "540"],
            svec!["2023-05-20", "2023-05-28", "Boston", "MA", "75", "81"],
            svec!["2023-06-15", "2023-08-22", "Chicago", "IL", "320", "346"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--dictionary")
        .arg("--infer-content-type")
        .args(["--format", "JSON"])
        .arg("--no-cache");

    // Capture and assert success on the same run, so a non-zero exit that
    // still emits parseable JSON on stdout cannot mask a failure.
    let output = cmd.output().expect("describegpt should run");
    assert!(
        output.status.success(),
        "describegpt exited non-zero\nstderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).expect("describegpt stdout should be UTF-8");
    let parsed: serde_json::Value =
        serde_json::from_str(&stdout).expect("describegpt JSON output should parse");
    let response = parsed
        .get("Dictionary")
        .and_then(|d| d.get("response"))
        .expect("describegpt JSON should have Dictionary.response");
    let relationships = response
        .get("relationships")
        .and_then(|v| v.as_array())
        .expect("dictionary should carry a relationships array for an obviously-related dataset");

    assert!(
        !relationships.is_empty(),
        "the LLM should infer at least one relationship for this dataset"
    );
    for rel in relationships {
        let kind = rel.get("kind").and_then(|v| v.as_str()).unwrap_or_default();
        assert!(
            matches!(kind, "joint" | "ordered" | "correlated"),
            "unexpected relationship kind in {rel}"
        );
        let members = rel
            .get("members")
            .and_then(|v| v.as_array())
            .expect("every relationship must have a members array");
        assert!(members.len() >= 2, "relationship needs >= 2 members: {rel}");
        assert!(
            members.iter().all(serde_json::Value::is_string),
            "relationship members must be strings: {rel}"
        );
    }
}

// Test individual flags: --tags
#[test]
#[serial]
fn describegpt_tags_flag() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt");

    // Create a CSV file with sample data
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Run the command with only --tags
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv").arg("--tags").arg("--no-cache");

    // Check that the command ran successfully
    wrk.assert_success(&mut cmd);
}

// Test --tags with --tag-vocab CSV file
#[test]
#[serial]
fn describegpt_tags_with_tag_vocab() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt");

    // Create a CSV file with sample data
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Create a tag vocabulary CSV file with headers
    let tag_vocab_content = r#"tag,description
alphabetical_data,Data containing letters or alphabetical characters
numerical_data,Data containing numbers or numerical values
test_data,Sample or test data used for demonstration
"#;
    wrk.create_from_string("tag_vocab.csv", tag_vocab_content);

    // Run the command with --tags and --tag-vocab
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--tags")
        .args(["--tag-vocab", "tag_vocab.csv"])
        .arg("--no-cache");

    // Check that the command ran successfully
    wrk.assert_success(&mut cmd);
}

// Test --tags with --tag-vocab CSV file (invalid CSV - missing description column)
#[test]
#[serial]
fn describegpt_tags_with_invalid_tag_vocab() {
    let wrk = Workdir::new("describegpt");

    // Create a CSV file with sample data
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
        ],
    );

    // Create an invalid tag vocabulary CSV file (only one column)
    let tag_vocab_content = r#"tag
alphabetical_data
numerical_data
"#;
    wrk.create_from_string("tag_vocab_invalid.csv", tag_vocab_content);

    // Run the command with --tags and --tag-vocab
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--tags")
        .args(["--tag-vocab", "tag_vocab_invalid.csv"])
        .arg("--no-cache");

    wrk.assert_err(&mut cmd);
}

// Test --tags with --tag-vocab CSV file (non-existent file)
#[test]
#[serial]
fn describegpt_tags_with_missing_tag_vocab() {
    let wrk = Workdir::new("describegpt");

    // Create a CSV file with sample data
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
        ],
    );

    // Run the command with --tags and --tag-vocab pointing to non-existent file
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--tags")
        .args(["--tag-vocab", "nonexistent.csv"])
        .arg("--no-cache");

    wrk.assert_err(&mut cmd);
}

// Test custom prompt with --prompt
#[test]
#[serial]
fn describegpt_custom_prompt() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt");

    // Create a CSV file with sample data
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Run the command with custom prompt
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .args(["--prompt", "What is the main theme of this dataset?"])
        .arg("--no-cache");

    // Check that the command ran successfully
    wrk.assert_success(&mut cmd);
}

// Test custom prompt with variable substitution
#[test]
#[serial]
fn describegpt_custom_prompt_with_variables() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt");

    // Create a CSV file with sample data
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Run the command with custom prompt using variables
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .args([
            "--prompt",
            "Based on {stats} and {frequency}, what patterns do you see?",
        ])
        .arg("--no-cache");

    // Check that the command ran successfully
    wrk.assert_success(&mut cmd);
}

// Test max tokens limit
#[test]
#[serial]
fn describegpt_max_tokens() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt");

    // Create a CSV file with sample data
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Run the command with max tokens limit
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--description")
        .args(["--max-tokens", "200"])
        .arg("--no-cache");

    // Check that the command ran successfully
    wrk.assert_err(&mut cmd);
}

// Test max tokens set to 0 (no limit)
#[test]
#[serial]
fn describegpt_max_tokens_zero() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt");

    // Create a CSV file with sample data
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Run the command with max tokens set to 0
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--description")
        .args(["--max-tokens", "0"])
        .arg("--no-cache");

    // Check that the command ran successfully
    wrk.assert_success(&mut cmd);
}

// Test timeout setting
#[test]
#[serial]
fn describegpt_timeout() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt");

    // Create a CSV file with sample data
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Run the command with custom timeout
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--description")
        .args(["--timeout", "60"])
        .arg("--no-cache");

    // Check that the command ran successfully
    wrk.assert_success(&mut cmd);
}

// Test output to file
#[test]
#[serial]
fn describegpt_output_to_file() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt");

    // Create a CSV file with sample data
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Run the command with output to file
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--description")
        .args(["--output", "output.txt"])
        .arg("--no-cache");

    // Check that the command ran successfully
    wrk.assert_success(&mut cmd);

    // Check that the output file was created
    assert!(wrk.path("output.txt").exists());
}

// Test output to file with JSON
#[test]
#[serial]
fn describegpt_output_to_file_json() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt");

    // Create a CSV file with sample data
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Run the command with output to file and JSON
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--description")
        .args(["--format", "json"])
        .args(["--output", "output.json"])
        .arg("--no-cache");

    // Check that the command ran successfully
    wrk.assert_success(&mut cmd);

    // Check that the output file was created
    assert!(wrk.path("output.json").exists());

    // Check that the output file contains valid JSON
    let output_content = std::fs::read_to_string(wrk.path("output.json")).unwrap();
    match serde_json::from_str::<serde_json::Value>(&output_content) {
        Ok(_) => (),
        Err(e) => panic!("Error parsing JSON from output file: {e}"),
    }
}

// Test quiet mode
#[test]
#[serial]
fn describegpt_quiet_mode() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt");

    // Create a CSV file with sample data
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Run the command with quiet mode
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--description")
        .arg("--quiet")
        .arg("--no-cache");

    // Check that the command ran successfully
    wrk.assert_success(&mut cmd);
}

// Test prompt file functionality
#[test]
#[serial]
fn describegpt_prompt_file() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt");

    // Create a CSV file with sample data
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Create a prompt file
    let prompt_file_content = r#"name = "Test Prompt File"
        description = "A test prompt file for describegpt"
        author = "Test Author"
        version = "1.0.0"
        tokens = 6000
        system_prompt = "You are a helpful assistant."
        dictionary_prompt = "Create a data dictionary for this dataset."
        description_prompt = "Describe this dataset in detail{json_add} based on the following summary statistics and frequency data.\n\nSummary Statistics:\n\n{stats}\n\nFrequency:\n\n{frequency}"
        tags_prompt = "Generate tags for this dataset."
        prompt = "What is this dataset about?"
        custom_prompt_guidance = "Provide a clear and concise answer."
        base_url = "http://localhost:1234/v1"
        model = "gpt-oss-20b"
        timeout = 60
        format = "markdown"
        language = "en"
        duckdb_sql_guidance = "Use the following DuckDB SQL syntax to generate a SQL query: {duckdb_sql_guidance}"
        polars_sql_guidance = "Use the following Polars SQL syntax to generate a SQL query: {polars_sql_guidance}"
        dd_fewshot_examples = "Use the following DuckDB few-shot examples: {dd_fewshot_examples}"
        p_fewshot_examples = "Use the following Polars SQL few-shot examples: {p_fewshot_examples}""#;
    wrk.create_from_string("prompt.toml", prompt_file_content);

    // Run the command with prompt file
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--description")
        .args(["--prompt-file", "prompt.toml"])
        .arg("--no-cache");

    // Check that the command ran successfully
    wrk.assert_success(&mut cmd);
}

// Test error: no input file specified
#[test]
fn describegpt_no_input_file() {
    let wrk = Workdir::new("describegpt");

    // Run the command without input file
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("--description").arg("--no-cache");

    wrk.assert_err(&mut cmd);
}

// Test error: no inference options specified
#[test]
fn describegpt_no_inference_options() {
    let wrk = Workdir::new("describegpt");

    // Create a CSV file with sample data
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Run the command without any inference options
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv");

    wrk.assert_err(&mut cmd);
}

// Test error: --all with other inference flags
#[test]
fn describegpt_all_with_other_flags() {
    let wrk = Workdir::new("describegpt");

    // Create a CSV file with sample data
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Run the command with --all and --description (should fail)
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv").arg("--all").arg("--description");

    wrk.assert_err(&mut cmd);
}

// Test error: non-existent prompt file
#[test]
fn describegpt_nonexistent_prompt_file() {
    let wrk = Workdir::new("describegpt");

    // Create a CSV file with sample data
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Run the command with non-existent prompt file
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--description")
        .args(["--prompt-file", "nonexistent.toml"]);

    wrk.assert_err(&mut cmd);
}

// Test error: invalid prompt file TOML
#[test]
fn describegpt_invalid_prompt_file_toml() {
    let wrk = Workdir::new("describegpt");

    // Create a CSV file with sample data
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Create an invalid TOML prompt file
    wrk.create_from_string("invalid.toml", "This is not valid JSON");

    // Run the command with invalid prompt file
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--description")
        .args(["--prompt-file", "invalid.toml"]);

    wrk.assert_err(&mut cmd);
}

// Test with larger dataset
#[test]
#[serial]
fn describegpt_larger_dataset() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt");

    // Create a larger CSV file with more varied data
    let mut rows = vec![svec!["name", "age", "city", "salary", "department"]];
    for i in 1..=50 {
        rows.push(vec![
            format!("Person{}", i),
            (20 + (i % 40)).to_string(),
            if i % 3 == 0 {
                "New York".to_string()
            } else if i % 3 == 1 {
                "Los Angeles".to_string()
            } else {
                "Chicago".to_string()
            },
            (50000 + (i * 1000) % 50000).to_string(),
            if i % 4 == 0 {
                "Engineering".to_string()
            } else if i % 4 == 1 {
                "Sales".to_string()
            } else if i % 4 == 2 {
                "Marketing".to_string()
            } else {
                "HR".to_string()
            },
        ]);
    }
    wrk.create_indexed("in.csv", rows);

    // Run the command
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--all")
        .args(["--format", "json"])
        .args(["--max-tokens", "0"])
        .arg("--no-cache");

    // Check that the output is valid JSON
    let got = wrk.stdout_on_success::<String>(&mut cmd);
    match serde_json::from_str::<serde_json::Value>(&got) {
        Ok(_) => (),
        Err(e) => panic!("Error parsing JSON: {e}"),
    }

    // Check that the command ran successfully
}

// Test with dataset containing special characters
#[test]
#[serial]
fn describegpt_special_characters() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt");

    // Create a CSV file with special characters
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["text", "number", "symbol"],
            svec!["Hello, World!", "42", "€"],
            svec!["Test\nLine", "3.14", "©"],
            svec!["Quote\"Test", "100", "™"],
            svec!["Tab\tTest", "999", "®"],
        ],
    );

    // Run the command
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv").arg("--description").arg("--no-cache");

    // Check that the command ran successfully
    wrk.assert_success(&mut cmd);
}

// Test with empty dataset (header row only, zero data rows)
#[test]
#[serial]
fn describegpt_empty_dataset() {
    let wrk = Workdir::new("describegpt");
    wrk.create_indexed("in.csv", vec![svec!["header1", "header2", "header3"]]);

    // rejected before the LLM is contacted, so this doesn't need one
    for args in [
        &["--description"][..],
        &["--all", "--prepare-context"],
        &["--prompt", "How many rows?"],
    ] {
        let mut cmd = wrk.command("describegpt");
        set_describegpt_testing_envvars(&mut cmd);
        cmd.arg("in.csv").args(args).arg("--no-cache");

        let stderr = wrk.stderr_on_error(&mut cmd);
        assert!(stderr.contains("it has no data rows"), "stderr: {stderr}");
    }
}

// Test with dataset containing null values
#[test]
#[serial]
fn describegpt_null_values() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt");

    // Create a CSV file with null values
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["name", "age", "city"],
            svec!["John", "25", "New York"],
            svec!["", "30", ""],
            svec!["Jane", "", "Los Angeles"],
            svec!["Bob", "35", ""],
        ],
    );

    // Run the command
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv").arg("--description").arg("--no-cache");

    // Check that the command ran successfully
    wrk.assert_success(&mut cmd);
}

// Test environment variable overrides
#[test]
#[serial]
fn describegpt_env_var_overrides() {
    if !is_deepseek_available() {
        return;
    }
    let wrk = Workdir::new("describegpt");

    // Create a CSV file with sample data
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Run the command
    let mut cmd = wrk.command("describegpt");
    cmd.env("QSV_LLM_MODEL", "deepseek/deepseek-r1-0528-qwen3-8b")
        .env("QSV_LLM_BASE_URL", "http://localhost:1234/v1")
        .arg("in.csv")
        .arg("--description")
        .arg("--no-cache");

    // Check that the command ran successfully
    wrk.assert_success(&mut cmd);
}

// Test with different model specification
#[test]
#[serial]
fn describegpt_different_model() {
    if !is_deepseek_available() {
        return;
    }
    let wrk = Workdir::new("describegpt");

    // Create a CSV file with sample data
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Run the command with a different model
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--description")
        .args(["--model", "deepseek/deepseek-r1-0528-qwen3-8b"])
        .arg("--no-cache");

    // Check that the command ran successfully
    wrk.assert_success(&mut cmd);
}

// Test with different base URL
#[test]
#[serial]
fn describegpt_different_base_url() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt");

    // Create a CSV file with sample data
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Run the command with a different base URL
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--description")
        .args(["--base-url", "http://localhost:11434/v1"])
        .arg("--no-cache");

    wrk.assert_err(&mut cmd);
}

// Test that --prompt does not output dictionary
#[test]
#[serial]
fn describegpt_prompt_no_dictionary_output() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt");

    // Create a CSV file with sample data
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Run the command with --prompt
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .args(["--prompt", "What is the main theme of this dataset?"])
        .arg("--no-cache");

    // Check that the command ran successfully

    // Get the output and verify that it does not contain dictionary output
    let output = wrk.stdout_on_success::<String>(&mut cmd);

    // The output should not contain typical dictionary markers
    // Dictionary output typically contains structured JSON with field definitions
    // Look for dictionary-specific patterns rather than just column names
    assert!(
        !output.contains("\"Name\":"),
        "Dictionary output should not be present when using --prompt"
    );
    assert!(
        !output.contains("\"Type\":"),
        "Dictionary output should not be present when using --prompt"
    );
    assert!(
        !output.contains("\"Label\":"),
        "Dictionary output should not be present when using --prompt"
    );
    assert!(
        !output.contains("\"Description\":"),
        "Dictionary output should not be present when using --prompt"
    );

    // The output should contain the prompt response
    assert!(!output.is_empty(), "Output should not be empty");
}

#[test]
fn test_base_url_flag_is_respected_issue_2976() {
    // This test verifies that the --base-url flag is properly used
    // when provided, fixing the Together AI authentication issue.

    // Create a simple CSV file for testing
    let wrk = Workdir::new("describegpt_base_url_test_issue_2976");
    wrk.create(
        "test.csv",
        vec![
            svec!["name", "age"],
            svec!["Alice", "25"],
            svec!["Bob", "30"],
        ],
    );

    // Test with a custom base URL (this will fail due to invalid URL, but we're testing
    // that the base URL is being used rather than the default OpenAI URL)
    let mut cmd = wrk.command("describegpt");
    cmd.arg("test.csv")
        .arg("--base-url")
        .arg("https://api.together.xyz/v1")
        .arg("--api-key")
        .arg("test-key")
        .arg("--dictionary")
        .arg("--no-cache");

    let output = cmd.output().expect("Failed to execute command");
    let stderr = String::from_utf8(output.stderr).unwrap();

    // The error should mention the Together AI URL, not OpenAI's URL
    // This confirms that the base URL flag is being respected
    if stderr.contains("together") || stderr.contains("HTTP") {
        // The base URL is being used correctly (respected)
    } else if stderr.contains("openai") {
        panic!("Base URL flag is not being respected - still using OpenAI URL");
    } else {
        // Some other error occurred, which is fine for this test (base URL flag appears to be
        // working)
    }
}

// Test that CLI --base-url flag takes precedence over QSV_LLM_BASE_URL env var
#[test]
fn describegpt_baseurl_precedence_cli_over_env() {
    let wrk = Workdir::new("describegpt_baseurl_precedence");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    // Set env var to one URL
    cmd.env("QSV_LLM_BASE_URL", "http://env-var-url.example.com/v1")
        // But explicitly override with CLI flag - this should take precedence
        .args(["--base-url", "http://cli-flag-url.example.com/v1"])
        .arg("in.csv")
        .arg("--all")
        .arg("--no-cache")
        .args(["--api-key", "test"]);

    let got = wrk.output_stderr(&mut cmd);
    // The error should mention the CLI flag URL, not the env var URL
    assert!(
        got.contains("cli-flag-url.example.com"),
        "CLI --base-url flag should take precedence over QSV_LLM_BASE_URL env var.\nGot: {}",
        got
    );
    assert!(
        !got.contains("env-var-url.example.com"),
        "Should not use env var URL when CLI flag is provided.\nGot: {}",
        got
    );
}

// Test that QSV_LLM_BASE_URL env var is used when CLI flag uses default value
#[test]
fn describegpt_baseurl_precedence_env_over_default() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt_baseurl_env");
    wrk.create_indexed(
        "in.csv",
        vec![svec!["letter", "number"], svec!["alpha", "13"]],
    );

    let mut cmd = wrk.command("describegpt");
    // Set env var, don't pass --base-url flag (will use env var)
    cmd.env("QSV_LLM_BASE_URL", "http://env-url.example.com/v1")
        .arg("in.csv")
        .arg("--all")
        .arg("--no-cache")
        .args(["--api-key", "test"]);

    let got = wrk.output_stderr(&mut cmd);
    // Should use env var URL, not the default OpenAI URL
    assert!(
        got.contains("env-url.example.com"),
        "Should use QSV_LLM_BASE_URL env var when --base-url not explicitly provided.\nGot: {}",
        got
    );
    assert!(
        !got.contains("api.openai.com"),
        "Should not use default OpenAI URL when env var is set.\nGot: {}",
        got
    );
}

// Regression test for codex review job 2363: an explicit `--base-url`
// that happens to match the documented default URL must still beat
// QSV_LLM_BASE_URL. Before the fix, the sentinel-based precedence
// couldn't tell the explicit-default-URL case from "no CLI flag" — both
// produced `flag_base_url == Some(DEFAULT_BASE_URL)` — so the env var
// silently overrode the explicit CLI flag.
#[test]
fn describegpt_baseurl_precedence_cli_default_over_env() {
    let wrk = Workdir::new("describegpt_baseurl_cli_default_over_env");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    // Env var points at a URL that would be obviously wrong if it leaked
    // through. The CLI flag explicitly pins the documented default
    // localhost URL — the precedence MUST honor it.
    cmd.env("QSV_LLM_BASE_URL", "http://env-url.example.com/v1")
        .args(["--base-url", "http://localhost:1234/v1"])
        .arg("in.csv")
        .arg("--all")
        .arg("--no-cache")
        .args(["--api-key", "test"]);

    let got = wrk.output_stderr(&mut cmd);
    assert!(
        !got.contains("env-url.example.com"),
        "Explicit --base-url http://localhost:1234/v1 must override QSV_LLM_BASE_URL even when \
         its value equals the documented default.\nGot: {}",
        got
    );
}

// Regression test for codex review job 2372: when --prompt-file points
// at a non-localhost provider and neither --base-url nor QSV_LLM_BASE_URL
// is set, the api-key gate MUST require an API key (the request will go
// to the prompt-file URL, not localhost). Before the fix, the localhost
// gate read the CLI > env > built-in-default URL only — which was
// "http://localhost:1234/v1" — passed the localhost check, and allowed
// describegpt to fire unauthenticated requests at the prompt-file URL.
#[test]
fn describegpt_baseurl_remote_prompt_file_requires_api_key() {
    let wrk = Workdir::new("describegpt_baseurl_remote_prompt_file");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
        ],
    );

    // Prompt file pointing at a non-localhost provider. We never actually
    // hit the URL — the api-key gate runs before any request — but its
    // host is what determines whether the gate fires. Every field on
    // PromptFile (other than dictionary_refine_prompt, which has a
    // serde default) is required by the TOML deserializer, so populate
    // them all here.
    let prompt_file_content = r#"name = "test"
description = "test prompt file pointing at a remote provider"
author = "test"
version = "1.0"
tokens = 0
base_url = "https://api.openai.com/v1"
model = "openai/gpt-oss-20b"
timeout = 30
format = "markdown"
language = ""
system_prompt = "test"
dictionary_prompt = "test"
description_prompt = "test"
tags_prompt = "test"
prompt = ""
custom_prompt_guidance = ""
duckdb_sql_guidance = ""
polars_sql_guidance = ""
dd_fewshot_examples = ""
p_fewshot_examples = ""
"#;
    wrk.create_from_string("prompt.toml", prompt_file_content);

    let mut cmd = wrk.command("describegpt");
    // Deliberately don't set QSV_LLM_BASE_URL or pass --base-url; don't
    // pass --api-key either. The prompt_file's base_url is remote, so
    // the api-key gate MUST fire and reject the run.
    cmd.env_remove("QSV_LLM_BASE_URL")
        .env_remove("QSV_LLM_APIKEY")
        .args(["--prompt-file", "prompt.toml"])
        .arg("in.csv")
        .arg("--all")
        .arg("--no-cache");

    let got = wrk.stderr_on_error(&mut cmd);
    assert!(
        got.contains("QSV_LLM_APIKEY") || got.to_lowercase().contains("api"),
        "Remote prompt-file URL must trigger the missing-API-key error.\nGot: {}",
        got
    );
}

// Regression test for codex review job 2373: --prepare-context emits
// prompt/context JSON locally and never calls the LLM API, so it must
// NOT require credentials even when the prompt-file points at a
// non-localhost provider. Before the fix, the api-key gate ran ahead of
// the --prepare-context branch and rejected the run.
#[test]
fn describegpt_prepare_context_remote_prompt_file_no_api_key() {
    let wrk = Workdir::new("describegpt_prepare_context_remote_prompt_file");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
        ],
    );

    let prompt_file_content = r#"name = "test"
description = "test prompt file pointing at a remote provider"
author = "test"
version = "1.0"
tokens = 0
base_url = "https://api.openai.com/v1"
model = "openai/gpt-oss-20b"
timeout = 30
format = "markdown"
language = ""
system_prompt = "test"
dictionary_prompt = "test"
description_prompt = "test"
tags_prompt = "test"
prompt = ""
custom_prompt_guidance = ""
duckdb_sql_guidance = ""
polars_sql_guidance = ""
dd_fewshot_examples = ""
p_fewshot_examples = ""
"#;
    wrk.create_from_string("prompt.toml", prompt_file_content);

    let mut cmd = wrk.command("describegpt");
    cmd.env_remove("QSV_LLM_BASE_URL")
        .env_remove("QSV_LLM_APIKEY")
        .args(["--prompt-file", "prompt.toml"])
        .arg("--prepare-context")
        .arg("in.csv")
        .arg("--all")
        .arg("--no-cache");

    wrk.assert_success(&mut cmd);
}

// Test that CLI --model flag takes precedence over QSV_LLM_MODEL env var
#[test]
fn describegpt_model_precedence_cli_over_env() {
    if !is_deepseek_available() {
        return;
    }
    let wrk = Workdir::new("describegpt_model_precedence");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    // Set env var to one model
    cmd.env("QSV_LLM_MODEL", "env-var-model")
        // But explicitly override with CLI flag - this should take precedence
        .args(["--model", "deepseek/deepseek-r1-0528-qwen3-8b"])
        .arg("in.csv")
        .arg("--dictionary")
        .arg("--no-cache");

    // If the command succeeds or fails with model validation,
    // it means it tried to use the CLI flag model, not the env var model
    let got = wrk.output_stderr(&mut cmd);
    // Should reference the CLI model or succeed
    if got.contains("env-var-model") {
        panic!(
            "CLI --model flag should take precedence over QSV_LLM_MODEL env var.\nGot: {}",
            got
        );
    }
}

// Test that QSV_LLM_MODEL env var is used when CLI flag uses default value
#[test]
#[serial]
fn describegpt_model_precedence_env_over_default() {
    if !is_deepseek_available() {
        return;
    }
    let wrk = Workdir::new("describegpt_model_env");
    wrk.create_indexed(
        "in.csv",
        vec![svec!["letter", "number"], svec!["alpha", "13"]],
    );

    let mut cmd = wrk.command("describegpt");
    cmd.env("QSV_TIMEOUT", "0")
        .env("QSV_LLM_BASE_URL", "http://localhost:1234/v1")
        // Set model via env var, don't pass --model flag
        .env("QSV_LLM_MODEL", "deepseek/deepseek-r1-0528-qwen3-8b")
        .env("QSV_LLM_API_KEY", "")
        .arg("in.csv")
        .arg("--dictionary")
        .arg("--no-cache");

    // Should succeed using the env var model
    wrk.assert_success(&mut cmd);
}

// Test that CLI --api-key flag takes precedence over QSV_LLM_APIKEY env var
#[test]
fn describegpt_apikey_precedence_cli_over_env() {
    let wrk = Workdir::new("describegpt_apikey_precedence");
    wrk.create_indexed(
        "in.csv",
        vec![svec!["letter", "number"], svec!["alpha", "13"]],
    );

    let mut cmd = wrk.command("describegpt");
    // Set env var to NONE (which would suppress API key)
    cmd.env("QSV_LLM_APIKEY", "NONE")
        // But explicitly provide an API key via CLI - this should take precedence
        .args(["--api-key", "cli-api-key"])
        .args(["--base-url", "https://api.example.com/v1"])
        .arg("in.csv")
        .arg("--all")
        .arg("--no-cache");

    // Command should attempt to use the CLI api key (and fail with connection error)
    // rather than treating it as NONE from env var
    let got = wrk.output_stderr(&mut cmd);
    // Should show it tried to connect (using the API key), not refuse due to NONE
    assert!(
        got.contains("api.example.com") || got.contains("HTTP"),
        "CLI --api-key should take precedence over QSV_LLM_APIKEY env var.\nGot: {}",
        got
    );
}

// Test that localhost base URL allows empty API key even when env var is not set
#[test]
fn describegpt_localhost_allows_empty_apikey() {
    let wrk = Workdir::new("describegpt_localhost_empty_key");
    wrk.create_indexed(
        "in.csv",
        vec![svec!["letter", "number"], svec!["alpha", "13"]],
    );

    let mut cmd = wrk.command("describegpt");
    // Don't set any API key env vars, use localhost URL
    cmd.args(["--base-url", "http://localhost:9999/v1"])
        .arg("in.csv")
        .arg("--all")
        .arg("--no-cache");

    // Should not complain about missing API key since it's localhost
    let got = wrk.output_stderr(&mut cmd);
    assert!(
        !got.contains("QSV_LLM_APIKEY"),
        "Localhost base URL should allow empty API key.\nGot: {}",
        got
    );
    assert!(
        !got.contains("api-key"),
        "Localhost base URL should not require API key.\nGot: {}",
        got
    );
}

// Test that non-localhost URL requires API key
#[test]
fn describegpt_non_localhost_requires_apikey() {
    let wrk = Workdir::new("describegpt_requires_apikey");
    wrk.create_indexed(
        "in.csv",
        vec![svec!["letter", "number"], svec!["alpha", "13"]],
    );

    let mut cmd = wrk.command("describegpt");
    // Use non-localhost URL without API key - should fail
    cmd.args(["--base-url", "https://api.example.com/v1"])
        .arg("in.csv")
        .arg("--all")
        .arg("--no-cache");

    let got = wrk.output_stderr(&mut cmd);
    // Should complain about missing API key
    assert!(
        got.contains("QSV_LLM_APIKEY") || got.contains("QSV_LLM_BASE_URL"),
        "Non-localhost base URL should require API key.\nGot: {}",
        got
    );
}

// Test --freq-options with custom limit
#[test]
#[serial]
fn describegpt_freq_options_custom_limit() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt_freq_opts_limit");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number", "color"],
            svec!["alpha", "13", "red"],
            svec!["beta", "24", "blue"],
            svec!["gamma", "37", "green"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--dictionary")
        .args(["--freq-options", "--limit 5 --rank-strategy min"]);

    // Check that the command ran successfully
    wrk.assert_success(&mut cmd);
}

// Test --freq-options with column selection
#[test]
#[serial]
fn describegpt_freq_options_column_selection() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt_freq_opts_select");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["id", "name", "city"],
            svec!["1", "Alice", "NYC"],
            svec!["2", "Bob", "LA"],
            svec!["3", "Charlie", "NYC"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--dictionary")
        .args(["--freq-options", "--select !id --limit 10"]);

    // Check that the command ran successfully
    wrk.assert_success(&mut cmd);
}

// Test --freq-options without --limit uses --enum-threshold
#[test]
#[serial]
fn describegpt_freq_options_uses_enum_threshold() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt_freq_opts_enum");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--dictionary")
        .args(["--enum-threshold", "20"])
        .args(["--freq-options", "--rank-strategy dense"]);

    // Check that the command ran successfully
    // The --enum-threshold of 20 should be used since --freq-options
    // doesn't contain --limit
    wrk.assert_success(&mut cmd);
}

// Test --freq-options with --limit overrides --enum-threshold
#[test]
#[serial]
fn describegpt_freq_options_overrides_enum_threshold() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt_freq_opts_override");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--dictionary")
        .args(["--enum-threshold", "20"])
        .args(["--freq-options", "--limit 5 --asc"]);

    // Check that the command ran successfully
    // The --limit 5 from --freq-options should override --enum-threshold 20
    wrk.assert_success(&mut cmd);
}

// Test --freq-options with -l short flag
#[test]
#[serial]
fn describegpt_freq_options_short_limit() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt_freq_opts_short");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--dictionary")
        .args(["--enum-threshold", "20"])
        .args(["--freq-options", "-l 3"]);

    // Check that the command ran successfully
    // The -l 3 from --freq-options should override --enum-threshold 20
    wrk.assert_success(&mut cmd);
}

// Test --stats-options with file: prefix to read stats from a file
#[test]
#[serial]
fn describegpt_stats_options_file_prefix() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt_stats_file");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Create a pre-existing stats file
    let stats_content = r#"field,type,is_ascii,sum,min,max,range,sort_order,min_length,max_length,sum_length,avg_length,mean,sem,geometric_mean,harmonic_mean,stddev,variance,cv,nullcount,max_precision,sparsity,mad,lower_outer_fence,lower_inner_fence,q1,q2_median,q3,iqr,upper_inner_fence,upper_outer_fence,skewness,cardinality,mode,mode_count,mode_occurrences,antimode,antimode_count,antimode_occurrences,sortiness
letter,String,true,,alpha,gamma,,Ascending,4,5,14,4.67,,,,,,,,0,0,0,0,,,,,,,,,,3,alpha,1,1,alpha,1,1,1
number,Integer,true,74,13,37,24,Ascending,2,2,6,2,24.67,6.94,22.66,20.54,12.01,144.33,0.49,0,0,0,0,-25.5,-7.5,10.5,24,34.5,24,70.5,106.5,0.1,3,13,1,1,13,1,1,1
"#;
    wrk.create_from_string("stats.csv", stats_content);

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--dictionary")
        .args(["--stats-options", "file:stats.csv"])
        .arg("--no-cache");

    wrk.assert_success(&mut cmd);
}

// Test --freq-options with file: prefix to read frequency from a file
#[test]
#[serial]
fn describegpt_freq_options_file_prefix() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt_freq_file");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Create a pre-existing frequency file
    let freq_content = r#"field,value,count,percentage,rank
letter,alpha,1,33.33,1
letter,beta,1,33.33,1
letter,gamma,1,33.33,1
number,13,1,33.33,1
number,24,1,33.33,1
number,37,1,33.33,1
"#;
    wrk.create_from_string("freq.csv", freq_content);

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--dictionary")
        .args(["--freq-options", "file:freq.csv"])
        .arg("--no-cache");

    wrk.assert_success(&mut cmd);
}

// Test both --stats-options and --freq-options with file: prefix
#[test]
#[serial]
fn describegpt_both_file_prefixes() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt_both_files");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Create pre-existing stats file
    let stats_content = r#"field,type,is_ascii,sum,min,max,range,sort_order,min_length,max_length,sum_length,avg_length,mean,sem,geometric_mean,harmonic_mean,stddev,variance,cv,nullcount,max_precision,sparsity,mad,lower_outer_fence,lower_inner_fence,q1,q2_median,q3,iqr,upper_inner_fence,upper_outer_fence,skewness,cardinality,mode,mode_count,mode_occurrences,antimode,antimode_count,antimode_occurrences,sortiness
letter,String,true,,alpha,gamma,,Ascending,4,5,14,4.67,,,,,,,,0,0,0,0,,,,,,,,,,3,alpha,1,1,alpha,1,1,1
number,Integer,true,74,13,37,24,Ascending,2,2,6,2,24.67,6.94,22.66,20.54,12.01,144.33,0.49,0,0,0,0,-25.5,-7.5,10.5,24,34.5,24,70.5,106.5,0.1,3,13,1,1,13,1,1,1
"#;
    wrk.create_from_string("stats.csv", stats_content);

    // Create pre-existing frequency file
    let freq_content = r#"field,value,count,percentage,rank
letter,alpha,1,33.33,1
letter,beta,1,33.33,1
letter,gamma,1,33.33,1
number,13,1,33.33,1
number,24,1,33.33,1
number,37,1,33.33,1
"#;
    wrk.create_from_string("freq.csv", freq_content);

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--dictionary")
        .args(["--stats-options", "file:stats.csv"])
        .args(["--freq-options", "file:freq.csv"])
        .arg("--no-cache");

    wrk.assert_success(&mut cmd);
}

// Test --stats-options with file: prefix pointing to non-existent file (should error)
#[test]
fn describegpt_stats_options_file_not_found() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt_stats_file_notfound");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--dictionary")
        .args(["--stats-options", "file:nonexistent_stats.csv"])
        .arg("--no-cache");

    wrk.assert_err(&mut cmd);
}

// Test --freq-options with file: prefix pointing to non-existent file (should error)
#[test]
fn describegpt_freq_options_file_not_found() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt_freq_file_notfound");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--dictionary")
        .args(["--freq-options", "file:nonexistent_freq.csv"])
        .arg("--no-cache");

    wrk.assert_err(&mut cmd);
}

// Test that frequency bucket "Other" entries get "…" suffix to disambiguate
// from literal "Other" values in the Examples column
#[test]
#[serial]
fn describegpt_other_bucket_disambiguation() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt_other_disambig");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["pickup_location", "value"],
            svec!["JFK Airport", "1"],
            svec!["Other", "2"],
            svec!["LaGuardia", "3"],
        ],
    );

    // Create a frequency file where "Other (5)" has rank=0 (bucket entry)
    // and literal "Other" has rank=2 (actual data value)
    let freq_content = r#"field,value,count,percentage,rank
pickup_location,Other (5),10,50.0,0
pickup_location,Other,4,20.0,2
pickup_location,JFK Airport,3,15.0,1
pickup_location,LaGuardia,3,15.0,1
value,1,1,33.33,1
value,2,1,33.33,1
value,3,1,33.33,1
"#;
    wrk.create_from_string("freq.csv", freq_content);

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--dictionary")
        .args(["--freq-options", "file:freq.csv"])
        .args(["--format", "json"])
        .arg("--no-cache");

    let got = wrk.stdout::<String>(&mut cmd);

    // The bucket "Other (5)" should become "Other…" (stripped parens + ellipsis)
    assert!(
        got.contains("Other…"),
        "Bucket 'Other' entry should have '…' suffix for disambiguation.\nGot: {got}"
    );
    // The literal "Other" value should remain as-is (no ellipsis)
    assert!(
        got.contains("Other [4]"),
        "Literal 'Other' value should not have '…' suffix.\nGot: {got}"
    );
}

// ====== MCP Sampling Mode Tests ======
// These tests verify the --prepare-context and --process-response flags
// without requiring an LLM.

#[test]
fn describegpt_prepare_context_dictionary() {
    let wrk = Workdir::new("describegpt_prepare_context_dict");
    wrk.create_indexed(
        "data.csv",
        vec![svec!["name", "age", "city"], svec!["Alice", "30", "NYC"]],
    );

    let mut cmd = wrk.command("describegpt");
    cmd.arg("--prepare-context")
        .arg("--dictionary")
        .arg("--no-cache")
        .arg("data.csv");

    let got: String = wrk.stdout(&mut cmd);
    let json: serde_json::Value = serde_json::from_str(&got).unwrap();

    // Verify top-level structure
    assert!(json.get("phases").is_some(), "Should have phases");
    assert!(
        json.get("analysis_results").is_some(),
        "Should have analysis_results"
    );
    assert!(json.get("model").is_some(), "Should have model");
    assert!(json.get("max_tokens").is_some(), "Should have max_tokens");

    // Verify phase structure
    let phases = json["phases"].as_array().unwrap();
    assert_eq!(phases.len(), 1, "Should have 1 phase for --dictionary");
    assert_eq!(phases[0]["kind"], "Dictionary");
    assert!(
        phases[0]["system_prompt"].is_string(),
        "Should have system_prompt"
    );
    assert!(
        phases[0]["user_prompt"].is_string(),
        "Should have user_prompt"
    );
    assert!(phases[0]["cache_key"].is_string(), "Should have cache_key");
    assert!(
        phases[0]["cached_response"].is_null(),
        "Should have null cached_response with --no-cache"
    );
}

#[test]
fn describegpt_prepare_context_all() {
    let wrk = Workdir::new("describegpt_prepare_context_all");
    wrk.create_indexed(
        "data.csv",
        vec![
            svec!["name", "age"],
            svec!["Alice", "30"],
            svec!["Bob", "25"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    cmd.arg("--prepare-context")
        .arg("--all")
        .arg("--no-cache")
        .arg("data.csv");

    let got: String = wrk.stdout(&mut cmd);
    let json: serde_json::Value = serde_json::from_str(&got).unwrap();

    let phases = json["phases"].as_array().unwrap();
    assert_eq!(phases.len(), 3, "Should have 3 phases for --all");

    let kinds: Vec<&str> = phases.iter().map(|p| p["kind"].as_str().unwrap()).collect();
    assert!(kinds.contains(&"Dictionary"), "Should include Dictionary");
    assert!(kinds.contains(&"Description"), "Should include Description");
    assert!(kinds.contains(&"Tags"), "Should include Tags");
}

#[test]
fn describegpt_prepare_context_and_process_response_mutually_exclusive() {
    let wrk = Workdir::new("describegpt_mutual_exclusive");
    wrk.create_indexed("data.csv", vec![svec!["a", "b"], svec!["1", "2"]]);

    let mut cmd = wrk.command("describegpt");
    cmd.arg("--prepare-context")
        .arg("--process-response")
        .arg("--dictionary")
        .arg("data.csv");

    wrk.assert_err(&mut cmd);
}

#[test]
fn describegpt_process_response_produces_output() {
    let wrk = Workdir::new("describegpt_process_response");
    wrk.create_indexed(
        "data.csv",
        vec![
            svec!["name", "age", "city"],
            svec!["Alice", "30", "NYC"],
            svec!["Bob", "25", "LA"],
        ],
    );

    // Phase 1: Get prepare-context output
    let mut cmd = wrk.command("describegpt");
    cmd.arg("--prepare-context")
        .arg("--description")
        .arg("--no-cache")
        .arg("data.csv");

    let prep_json: String = wrk.stdout(&mut cmd);
    let prep: serde_json::Value = serde_json::from_str(&prep_json).unwrap();

    // Build process-response input with mock LLM responses
    let phases: Vec<serde_json::Value> = prep["phases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            serde_json::json!({
                "kind": p["kind"],
                "response": if p["kind"] == "Dictionary" {
                    "Field: name\nLabel: Name\nDescription: Person name\n\nField: age\nLabel: Age\nDescription: Person age\n\nField: city\nLabel: City\nDescription: City name"
                } else {
                    "This dataset contains demographic information about people."
                },
                "reasoning": "Test reasoning",
                "token_usage": {"prompt": 100, "completion": 50, "total": 150, "elapsed": 500}
            })
        })
        .collect();

    let process_input = serde_json::json!({
        "phases": phases,
        "analysis_results": prep["analysis_results"],
        "model": prep["model"]
    });

    // Phase 2: Run --process-response with mock data via stdin
    // Use std::process::Command with stdin piping
    use std::{io::Write, process::Stdio};

    let mut cmd_2 = wrk.command("describegpt");
    cmd_2
        .arg("--process-response")
        .arg("--description")
        .arg("--no-cache")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd_2.spawn().unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(process_input.to_string().as_bytes())
        .unwrap();

    let output = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "process-response should succeed. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!stdout.is_empty(), "Should produce output");
    assert!(
        stdout.contains("Description") || stdout.contains("dataset"),
        "Output should contain description content. Got: {stdout}"
    );
}

/// Issue #4689: single-symbol LaTeX spans in a Description are rewritten to Unicode on the
/// shared output path, so an MCP `--process-response` gets the same cleanup as a direct run.
/// `\$` is left alone: it is a valid Markdown escape.
#[test]
fn describegpt_process_response_description_replaces_latex_symbols() {
    use std::{io::Write, process::Stdio};

    let wrk = Workdir::new("describegpt_process_response_description_latex");
    wrk.create_indexed(
        "data.csv",
        vec![
            svec!["name", "age", "city"],
            svec!["Alice", "30", "NYC"],
            svec!["Bob", "25", "LA"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    cmd.arg("--prepare-context")
        .arg("--description")
        .arg("--no-cache")
        .arg("data.csv");
    let prep: serde_json::Value = serde_json::from_str(&wrk.stdout::<String>(&mut cmd)).unwrap();

    let phases: Vec<serde_json::Value> = prep["phases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            serde_json::json!({
                "kind": p["kind"],
                "response": r"728 records (52 states $\times$ 7 years), median ($\approx$\$179.73).",
                "reasoning": "",
                "token_usage": {"prompt": 1, "completion": 1, "total": 2, "elapsed": 1}
            })
        })
        .collect();
    let process_input = serde_json::json!({
        "phases": phases,
        "analysis_results": prep["analysis_results"],
        "model": prep["model"]
    });

    let mut cmd_2 = wrk.command("describegpt");
    cmd_2
        .arg("--process-response")
        .arg("--description")
        .arg("--no-cache")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd_2.spawn().unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(process_input.to_string().as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.contains(r"728 records (52 states × 7 years), median (≈\$179.73)."),
        "Got: {stdout}"
    );
    assert!(!stdout.contains(r"$\times$"), "Got: {stdout}");
}

/// Run --prepare-context then --process-response for `phase_args` (e.g. `--tags`), with each
/// phase's canned LLM response produced by `response(kind)`. `extra_args` go to BOTH steps. Returns
/// stdout.
fn process_response_phase_stdout(
    wrk: &Workdir,
    phase_args: &[&str],
    response: impl Fn(&str) -> String,
    extra_args: &[&str],
) -> String {
    use std::{io::Write, process::Stdio};

    let mut cmd = wrk.command("describegpt");
    cmd.arg("--prepare-context")
        .args(phase_args)
        .arg("--no-cache")
        .args(extra_args)
        .arg("data.csv");
    let prep: serde_json::Value = serde_json::from_str(&wrk.stdout::<String>(&mut cmd)).unwrap();

    let phases: Vec<serde_json::Value> = prep["phases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            serde_json::json!({
                "kind": p["kind"],
                "response": response(p["kind"].as_str().unwrap()),
                "reasoning": "",
                "token_usage": {"prompt": 1, "completion": 1, "total": 2, "elapsed": 1}
            })
        })
        .collect();
    let process_input = serde_json::json!({
        "phases": phases,
        "analysis_results": prep["analysis_results"],
        "model": prep["model"]
    });

    let mut cmd_2 = wrk.command("describegpt");
    cmd_2
        .arg("--process-response")
        .args(phase_args)
        .arg("--no-cache")
        .args(extra_args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd_2.spawn().unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(process_input.to_string().as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// The default description/tags prompts ask the LLM to end with {GENERATED_BY_SIGNATURE}. The
/// live path substitutes it right after the LLM call; --process-response (MCP sampling) must
/// too, or the placeholder leaks verbatim into the final output.
#[test]
fn describegpt_process_response_substitutes_signature() {
    let wrk = Workdir::new("describegpt_procresp_signature");
    wrk.create_indexed(
        "data.csv",
        vec![
            svec!["name", "age", "city"],
            svec!["Alice", "30", "NYC"],
            svec!["Bob", "25", "LA"],
        ],
    );

    for (phase_flag, format, warning) in [
        (
            "--description",
            "markdown",
            "WARNING: Description generated by an LLM",
        ),
        (
            "--description",
            "json",
            "WARNING: Description generated by an LLM",
        ),
        ("--tags", "json", "WARNING: Tags generated by an LLM"),
    ] {
        let stdout = process_response_phase_stdout(
            &wrk,
            &[phase_flag],
            |_| "A small people dataset.\n\n{GENERATED_BY_SIGNATURE}".to_string(),
            &["--format", format],
        );
        assert!(
            !stdout.contains("{GENERATED_BY_SIGNATURE}"),
            "{phase_flag} {format}: placeholder leaked: {stdout}"
        );
        assert!(
            stdout.contains("describegpt") && stdout.contains(warning),
            "{phase_flag} {format}: attribution missing: {stdout}"
        );
    }
}

/// The tags prompt asks for the placeholder as a JSON string value. The attribution carries the
/// command line, so a quote in an argument must be JSON-escaped or it ends the string, the
/// object fails to parse, and the extractor falls back to the nested tags array. That holds
/// whether the JSON is bare, fenced, or surrounded by the LLM's own prose (including a
/// bracketed `[3]` that is itself valid JSON but does not hold the placeholder).
#[test]
fn describegpt_process_response_json_tags_signature_is_escaped() {
    let wrk = Workdir::new("describegpt_procresp_json_tags_escaped");
    wrk.create_indexed(
        "data.csv",
        vec![
            svec!["name", "age", "city"],
            svec!["Alice", "30", "NYC"],
            svec!["Bob", "25", "LA"],
        ],
    );

    let tags_json = r#"{"tags": ["people"], "attribution": "{GENERATED_BY_SIGNATURE}"}"#;
    for llm_response in [
        tags_json.to_string(),
        format!("```\n{tags_json}\n```"),
        format!("{tags_json}\nDone."),
        format!("Here are [3] tags for the data:\n```json\n{tags_json}\n```\nLet me know!"),
    ] {
        let stdout = process_response_phase_stdout(
            &wrk,
            &["--tags"],
            |_| llm_response.clone(),
            &["--format", "json", "--addl-props", r#"{"temperature": 0}"#],
        );
        let json: serde_json::Value = serde_json::from_str(&stdout).unwrap();
        let response = &json["Tags"]["response"];
        assert_eq!(response["tags"], serde_json::json!(["people"]), "{stdout}");
        let attribution = response["attribution"].as_str().unwrap_or_default();
        assert!(
            attribution.contains(r#"--addl-props {"temperature": 0}"#)
                && attribution.contains("WARNING: Tags generated by an LLM"),
            "attribution: {attribution:?}"
        );
    }
}

/// Only a response that is actually JSON gets the escaped attribution. Prose that merely starts
/// with `[` (a Markdown link) must keep real line breaks, not literal `\n` sequences.
#[test]
fn describegpt_process_response_markdown_link_description_keeps_raw_signature() {
    let wrk = Workdir::new("describegpt_procresp_md_link_signature");
    wrk.create_indexed(
        "data.csv",
        vec![
            svec!["name", "age", "city"],
            svec!["Alice", "30", "NYC"],
            svec!["Bob", "25", "LA"],
        ],
    );

    let stdout = process_response_phase_stdout(
        &wrk,
        &["--description"],
        |_| {
            "[People](https://example.com) lists names and ages.\n\n{GENERATED_BY_SIGNATURE}"
                .to_string()
        },
        &["--format", "json"],
    );
    let json: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let description = json["Description"]["response"].as_str().unwrap_or_default();
    assert!(
        description.contains("\nModel: ") && !description.contains(r"\n"),
        "description: {description:?}"
    );
}

/// A multi-line --prompt appears in the attribution's command line. In a SQL comment, every line
/// of it needs the `--` marker, or the rest of the prompt lands in the query as SQL.
#[test]
fn describegpt_process_response_sql_signature_multiline_prompt() {
    let wrk = Workdir::new("describegpt_procresp_sql_multiline_prompt");
    wrk.create_indexed(
        "data.csv",
        vec![
            svec!["name", "age", "city"],
            svec!["Alice", "30", "NYC"],
            svec!["Bob", "25", "LA"],
        ],
    );

    let stdout = process_response_phase_stdout(
        &wrk,
        &["--prompt", "How many people\nlive in NYC?"],
        |kind| {
            if kind == "Prompt" {
                "```sql\n-- {GENERATED_BY_SIGNATURE}\nSELECT COUNT(*) FROM \
                 read_csv_auto('data.csv');\n```"
                    .to_string()
            } else {
                "{}".to_string()
            }
        },
        &["--sql-results", "results.csv"],
    );
    let sql: Vec<&str> = stdout
        .lines()
        .skip_while(|l| !l.starts_with("```sql"))
        .skip(1)
        .take_while(|l| !l.starts_with("```"))
        .filter(|l| !l.trim().is_empty())
        .collect();
    assert!(
        sql.iter().any(|l| l.starts_with("SELECT")),
        "no SQL block found: {stdout}"
    );
    for line in &sql {
        assert!(
            line.starts_with("--") || line.starts_with("SELECT"),
            "uncommented non-SQL line {line:?} in: {stdout}"
        );
    }
}

/// With the signature now substituted into a description-only --process-response, its Language
/// line must agree with the --prepare-context run: detection has to run even without a
/// Dictionary phase.
#[test]
#[cfg(feature = "whatlang")]
fn describegpt_process_response_description_attribution_uses_detected_language() {
    let wrk = Workdir::new("describegpt_procresp_desc_detected_lang");
    wrk.create_indexed("data.csv", spanish_rows());

    let stdout = process_response_phase_stdout(
        &wrk,
        &["--description"],
        |_| "Un conjunto de datos.\n\n{GENERATED_BY_SIGNATURE}".to_string(),
        &["--language", "0.9"],
    );
    let language_line = stdout
        .lines()
        .find(|l| l.starts_with("Language:"))
        .unwrap_or("");
    assert!(
        language_line.contains("Spanish") && language_line.contains("dataset-detected"),
        "description attribution should report the detected language: {language_line:?}"
    );
}

/// Run --prepare-context then --process-response (with a canned Dictionary response)
/// on `data.csv` in `wrk`, returning the parsed total JSON output. LLM-free.
#[cfg(feature = "whatlang")]
fn process_response_dictionary_output(wrk: &Workdir, format: &str) -> serde_json::Value {
    process_response_dictionary_output_with(wrk, format, &[])
}

/// As above, but passes `extra_args` to BOTH the --prepare-context and --process-response
/// runs, so flags like --language are exercised on the same path a real invocation takes.
fn process_response_dictionary_output_with(
    wrk: &Workdir,
    format: &str,
    extra_args: &[&str],
) -> serde_json::Value {
    use std::{io::Write, process::Stdio};

    let mut cmd = wrk.command("describegpt");
    cmd.arg("--prepare-context")
        .arg("--dictionary")
        .arg("--no-cache");
    for arg in extra_args {
        cmd.arg(arg);
    }
    cmd.arg("data.csv");

    let prep_json: String = wrk.stdout(&mut cmd);
    let prep: serde_json::Value = serde_json::from_str(&prep_json).unwrap();

    let phases: Vec<serde_json::Value> = prep["phases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            serde_json::json!({
                "kind": p["kind"],
                "response": "Field: a\nLabel: A\nDescription: First column",
                "reasoning": "Test reasoning",
                "token_usage": {"prompt": 100, "completion": 50, "total": 150, "elapsed": 500}
            })
        })
        .collect();

    let process_input = serde_json::json!({
        "phases": phases,
        "analysis_results": prep["analysis_results"],
        "model": prep["model"]
    });

    let mut cmd_2 = wrk.command("describegpt");
    cmd_2
        .arg("--process-response")
        .arg("--dictionary")
        .arg("--format")
        .arg(format)
        .arg("--no-cache");
    for arg in extra_args {
        cmd_2.arg(arg);
    }
    cmd_2
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd_2.spawn().unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(process_input.to_string().as_bytes())
        .unwrap();

    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "process-response should succeed. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[cfg(feature = "whatlang")]
fn spanish_rows() -> Vec<Vec<String>> {
    vec![
        svec!["comentario", "id"],
        svec![
            "El rápido zorro marrón salta sobre el perro perezoso todos los días",
            "1"
        ],
        svec![
            "La biblioteca municipal abre todos los días excepto los domingos",
            "2"
        ],
        svec![
            "Los estudiantes presentaron sus proyectos durante la reunión anual",
            "3"
        ],
    ]
}

#[test]
#[cfg(feature = "whatlang")]
fn describegpt_dictionary_detects_dataset_language() {
    let wrk = Workdir::new("describegpt_dict_lang");
    wrk.create_indexed("data.csv", spanish_rows());

    let json = process_response_dictionary_output(&wrk, "json");
    let response = &json["Dictionary"]["response"];

    assert_eq!(response["detected_language"], "Spanish");
    assert_eq!(response["detected_language_code"], "spa");
    let confidence = response["detected_language_confidence"].as_f64().unwrap();
    assert!(
        confidence > 0.0 && confidence <= 1.0,
        "confidence out of range: {confidence}"
    );
}

#[test]
#[cfg(feature = "whatlang")]
fn describegpt_dictionary_no_language_fields_when_undetectable() {
    let wrk = Workdir::new("describegpt_dict_lang_none");
    // No String columns and headers under the 10-char detection minimum:
    // detection deterministically yields nothing, so the legacy output shape
    // is preserved with no detected_language fields.
    wrk.create_indexed(
        "data.csv",
        vec![svec!["a", "b"], svec!["1", "2"], svec!["3", "4"]],
    );

    let json = process_response_dictionary_output(&wrk, "json");
    let response = json["Dictionary"]["response"].as_object().unwrap();

    assert!(!response.contains_key("detected_language"));
    assert!(!response.contains_key("detected_language_code"));
    assert!(!response.contains_key("detected_language_confidence"));
}

#[test]
#[cfg(feature = "whatlang")]
fn describegpt_dictionary_jsonschema_language_in_x_qsv() {
    let wrk = Workdir::new("describegpt_dict_lang_schema");
    wrk.create_indexed("data.csv", spanish_rows());

    // With --format jsonschema, stdout is the (meta-validated) schema document itself.
    let schema = process_response_dictionary_output(&wrk, "jsonschema");

    // The language fields live in the dataset-level x-qsv object, keeping the
    // document a valid draft 2020-12 schema at the root.
    assert_eq!(schema["x-qsv"]["detected_language"], "Spanish");
    assert_eq!(schema["x-qsv"]["detected_language_code"], "spa");
    assert!(schema["x-qsv"]["detected_language_confidence"].is_f64());
    assert!(
        !schema
            .as_object()
            .unwrap()
            .contains_key("detected_language")
    );
}

// ====== --tour-audience tests ======
// All LLM-free: --prepare-context asserts the rendered prompt; --process-response
// feeds a crafted LLM response and asserts the emitted x-qsv.tour envelope.

/// Like `process_response_dictionary_output_with`, but the synthesized LLM
/// response body is caller-controlled so tests can feed a JSON dictionary
/// carrying a top-level "tour" object.
fn process_dictionary_with_response_body(
    wrk: &Workdir,
    format: &str,
    response_body: &str,
    extra_args: &[&str],
) -> serde_json::Value {
    use std::{io::Write, process::Stdio};

    let mut cmd = wrk.command("describegpt");
    cmd.arg("--prepare-context")
        .arg("--dictionary")
        .arg("--no-cache");
    for arg in extra_args {
        cmd.arg(arg);
    }
    cmd.arg("data.csv");

    let prep_json: String = wrk.stdout(&mut cmd);
    let prep: serde_json::Value = serde_json::from_str(&prep_json).unwrap();

    let phases: Vec<serde_json::Value> = prep["phases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            serde_json::json!({
                "kind": p["kind"],
                "response": response_body,
                "reasoning": "Test reasoning",
                "token_usage": {"prompt": 100, "completion": 50, "total": 150, "elapsed": 500}
            })
        })
        .collect();

    let process_input = serde_json::json!({
        "phases": phases,
        "analysis_results": prep["analysis_results"],
        "model": prep["model"]
    });

    let mut cmd_2 = wrk.command("describegpt");
    cmd_2
        .arg("--process-response")
        .arg("--dictionary")
        .arg("--format")
        .arg(format)
        .arg("--no-cache");
    for arg in extra_args {
        cmd_2.arg(arg);
    }
    cmd_2
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd_2.spawn().unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(process_input.to_string().as_bytes())
        .unwrap();

    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "process-response should succeed. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn tour_test_rows() -> Vec<Vec<String>> {
    vec![
        svec!["status", "amount"],
        svec!["Open", "10"],
        svec!["Closed", "25"],
        svec!["Open", "31"],
    ]
}

/// The LLM response the tour tests feed back: a JSON dictionary for the two
/// columns plus a "tour" object that exercises the filtering rules (an unknown
/// step id and a panel key that is not a real column must be dropped).
const TOUR_TEST_RESPONSE: &str = r#"{
  "status": {"label": "Status", "description": "Request state"},
  "amount": {"label": "Amount", "description": "Dollars requested"},
  "tour": {
    "overrides": {
      "intro": "Welcome, explorer!",
      "made-up-step": "must be dropped",
      "conclusion": "Now go explore!"
    },
    "panels": {
      "status": "Most requests are Open.",
      "not_a_column": "must be dropped"
    }
  }
}"#;

#[test]
fn describegpt_tour_audience_renders_tour_prompt_section() {
    let wrk = Workdir::new("describegpt_tour_prompt");
    let phases = prepare_context_phases(
        &wrk,
        tour_test_rows(),
        &[
            "--dictionary",
            "--format",
            "jsonschema",
            "--tour-audience",
            "Explain like I'm 10",
        ],
    );

    let dictionary = phases
        .iter()
        .find(|p| p["kind"] == "Dictionary")
        .expect("Dictionary phase");
    let prompt = dictionary["user_prompt"].as_str().unwrap();
    assert!(
        prompt.contains("Audience: Explain like I'm 10"),
        "tour section should carry the audience:\n{prompt}"
    );
    // one distinctive step id from the enumerated contract list
    assert!(
        prompt.contains("dict-omissions"),
        "tour section should enumerate the step ids:\n{prompt}"
    );
    assert!(
        prompt.contains(r#"a top-level "tour" object"#),
        "output-shape sentence should ask for the tour object:\n{prompt}"
    );
}

#[test]
fn describegpt_no_tour_audience_no_tour_prompt_section() {
    let wrk = Workdir::new("describegpt_no_tour_prompt");
    let phases = prepare_context_phases(
        &wrk,
        tour_test_rows(),
        &["--dictionary", "--format", "jsonschema"],
    );

    let dictionary = phases
        .iter()
        .find(|p| p["kind"] == "Dictionary")
        .expect("Dictionary phase");
    let prompt = dictionary["user_prompt"].as_str().unwrap();
    assert!(
        !prompt.contains("guided-tour") && !prompt.contains("Audience:"),
        "flag-less prompt must not carry the tour section:\n{prompt}"
    );
}

#[test]
fn describegpt_tour_audience_not_rendered_for_non_jsonschema_formats() {
    // The tour only ever ships in the JSONSchema output, so for every other
    // format the flag must not render the tour section — "ignored otherwise"
    // is literal: no tokens are spent on narration that would be discarded.
    let wrk = Workdir::new("describegpt_tour_prompt_format_gate");
    let phases = prepare_context_phases(
        &wrk,
        tour_test_rows(),
        &[
            "--dictionary",
            "--format",
            "json",
            "--tour-audience",
            "Explain like I'm 10",
        ],
    );

    let dictionary = phases
        .iter()
        .find(|p| p["kind"] == "Dictionary")
        .expect("Dictionary phase");
    let prompt = dictionary["user_prompt"].as_str().unwrap();
    assert!(
        !prompt.contains("guided-tour") && !prompt.contains("Audience:"),
        "non-jsonschema prompt must not carry the tour section:\n{prompt}"
    );
}

#[test]
fn describegpt_tour_audience_emits_x_qsv_tour_in_jsonschema() {
    let wrk = Workdir::new("describegpt_tour_schema");
    wrk.create_indexed("data.csv", tour_test_rows());

    let schema = process_dictionary_with_response_body(
        &wrk,
        "jsonschema",
        TOUR_TEST_RESPONSE,
        &["--tour-audience", "Explain like I'm 10"],
    );

    let tour = &schema["x-qsv"]["tour"];
    // The envelope is Rust-built: version must be the INTEGER 1 (viz's
    // parse_tour_spec discards the whole block otherwise).
    assert_eq!(tour["version"].as_i64(), Some(1));
    assert!(tour["version"].is_i64());
    assert_eq!(tour["audience"], "Explain like I'm 10");
    assert!(
        tour["generated_by"]
            .as_str()
            .unwrap()
            .starts_with("qsv describegpt v"),
        "generated_by should carry provenance: {tour}"
    );
    // LLM prose survives, filtered against the contract
    assert_eq!(tour["overrides"]["intro"], "Welcome, explorer!");
    assert_eq!(tour["overrides"]["conclusion"], "Now go explore!");
    assert!(tour["overrides"].get("made-up-step").is_none());
    assert_eq!(tour["panels"]["status"], "Most requests are Open.");
    assert!(tour["panels"].get("not_a_column").is_none());
}

#[test]
fn describegpt_no_tour_audience_omits_x_qsv_tour() {
    // Even when the LLM volunteers a "tour" object, a flag-less run must not
    // emit it — flag-less output stays byte-identical to pre-tour qsv.
    let wrk = Workdir::new("describegpt_no_tour_schema");
    wrk.create_indexed("data.csv", tour_test_rows());

    let schema = process_dictionary_with_response_body(&wrk, "jsonschema", TOUR_TEST_RESPONSE, &[]);

    assert!(
        schema["x-qsv"].get("tour").is_none(),
        "x-qsv.tour must be absent without --tour-audience: {}",
        schema["x-qsv"]
    );
}

// ====== Output-language resolution tests ======
// All LLM-free: --prepare-context emits the prompts that WOULD be sent, so we can
// assert on the rendered `language` clause without an API key.

/// Run `--prepare-context` with the given extra args and return the phases array.
fn prepare_context_phases(
    wrk: &Workdir,
    rows: Vec<Vec<String>>,
    extra_args: &[&str],
) -> Vec<serde_json::Value> {
    wrk.create_indexed("data.csv", rows);

    let mut cmd = wrk.command("describegpt");
    cmd.arg("--prepare-context").arg("--no-cache");
    for arg in extra_args {
        cmd.arg(arg);
    }
    cmd.arg("data.csv");

    let got: String = wrk.stdout(&mut cmd);
    let json: serde_json::Value = serde_json::from_str(&got).unwrap();
    json["phases"].as_array().unwrap().clone()
}

#[test]
#[cfg(feature = "whatlang")]
fn describegpt_inference_language_follows_dataset_detection() {
    let wrk = Workdir::new("describegpt_lang_follows_detection");
    let phases = prepare_context_phases(&wrk, spanish_rows(), &["--all"]);

    assert!(!phases.is_empty(), "expected at least one phase");
    for phase in &phases {
        let prompt = phase["user_prompt"].as_str().unwrap();
        assert!(
            prompt.contains("Spanish"),
            "phase {} prompt should request Spanish output:\n{prompt}",
            phase["kind"]
        );
    }
}

#[test]
#[cfg(feature = "whatlang")]
fn describegpt_description_only_gets_detected_language() {
    // Proves detection no longer depends on the dictionary phase running.
    let wrk = Workdir::new("describegpt_lang_description_only");
    let phases = prepare_context_phases(&wrk, spanish_rows(), &["--description"]);

    assert_eq!(phases.len(), 1);
    assert_eq!(phases[0]["kind"], "Description");
    let prompt = phases[0]["user_prompt"].as_str().unwrap();
    assert!(
        prompt.contains("Spanish"),
        "Description prompt should request Spanish output:\n{prompt}"
    );
}

#[test]
fn describegpt_language_threshold_float_does_not_leak_into_prompts() {
    // A bare threshold float must never reach the prompt as an output "language".
    // Undetectable data (numeric columns, sub-10-char headers) so this is
    // deterministic with AND without the whatlang feature.
    let wrk = Workdir::new("describegpt_lang_float_no_leak");
    let phases = prepare_context_phases(
        &wrk,
        vec![svec!["a", "b"], svec!["1", "2"], svec!["3", "4"]],
        &["--all", "--language", "0.9"],
    );

    assert!(!phases.is_empty(), "expected at least one phase");
    for phase in &phases {
        let prompt = phase["user_prompt"].as_str().unwrap();
        // Anchor on the rendered template clause, not a bare "0.9" — the embedded
        // summary statistics legitimately contain numbers like 0.9.
        assert!(
            !prompt.contains("Generate 0.9"),
            "threshold float leaked into phase {} prompt:\n{prompt}",
            phase["kind"]
        );
    }

    let dictionary = phases
        .iter()
        .find(|p| p["kind"] == "Dictionary")
        .expect("Dictionary phase");
    let prompt = dictionary["user_prompt"].as_str().unwrap();
    assert!(
        prompt.contains("Generate Labels"),
        "Dictionary prompt should have no language clause:\n{prompt}"
    );
}

#[test]
#[cfg(feature = "whatlang")]
fn describegpt_explicit_language_wins_over_detection() {
    let wrk = Workdir::new("describegpt_lang_explicit_wins");
    let phases = prepare_context_phases(&wrk, spanish_rows(), &["--all", "--language", "Klingon"]);

    assert!(!phases.is_empty(), "expected at least one phase");
    for phase in &phases {
        let prompt = phase["user_prompt"].as_str().unwrap();
        assert!(
            prompt.contains("Klingon"),
            "phase {} prompt should request Klingon output:\n{prompt}",
            phase["kind"]
        );
        assert!(
            !prompt.contains("Spanish"),
            "detection should not override an explicit --language:\n{prompt}"
        );
    }
}

#[test]
#[cfg(feature = "whatlang")]
fn describegpt_language_custom_threshold_honored() {
    let wrk = Workdir::new("describegpt_lang_custom_threshold");
    let phases =
        prepare_context_phases(&wrk, spanish_rows(), &["--dictionary", "--language", "0.1"]);

    assert_eq!(phases.len(), 1);
    let prompt = phases[0]["user_prompt"].as_str().unwrap();
    assert!(
        prompt.contains("Spanish"),
        "a lowered threshold should still yield Spanish:\n{prompt}"
    );
}

/// The attribution block reports the output language. It must NOT show a bare detection
/// threshold there either — `--process-response` returns before run()'s language-resolution
/// block, so the raw `--language` value is still a float on that path.
///
/// Ungated: with or without whatlang, a float must never surface as a language.
#[test]
fn describegpt_attribution_never_shows_threshold_float() {
    let wrk = Workdir::new("describegpt_attr_no_float");
    wrk.create_indexed(
        "data.csv",
        vec![svec!["a", "b"], svec!["1", "2"], svec!["3", "4"]],
    );

    let json = process_response_dictionary_output_with(&wrk, "json", &["--language", "0.9"]);
    let attribution = json["Dictionary"]["response"]["attribution"]
        .as_str()
        .unwrap();
    let language_line = attribution
        .lines()
        .find(|l| l.starts_with("Language:"))
        .unwrap_or("");

    assert!(
        !language_line.contains("0.9"),
        "threshold float leaked into the attribution language line: {language_line:?}"
    );
}

/// In the MCP two-step flow, --prepare-context resolves a detection threshold to the detected
/// language and builds the prompt in it. --process-response must reach the same conclusion, so
/// the attribution on the final output names the language the step-1 prompt actually asked for
/// rather than falling back to the prompt file's language.
#[test]
#[cfg(feature = "whatlang")]
fn describegpt_process_response_attribution_uses_detected_language() {
    let wrk = Workdir::new("describegpt_procresp_detected_lang");
    wrk.create_indexed("data.csv", spanish_rows());

    let json = process_response_dictionary_output_with(&wrk, "json", &["--language", "0.9"]);
    let attribution = json["Dictionary"]["response"]["attribution"]
        .as_str()
        .unwrap();
    let language_line = attribution
        .lines()
        .find(|l| l.starts_with("Language:"))
        .unwrap_or("");

    assert!(
        language_line.contains("Spanish") && language_line.contains("dataset-detected"),
        "process-response should report the detected language: {language_line:?}"
    );
}

/// An explicit --language must not be annotated as dataset-detected, and must SUPPRESS the
/// recorded detection entirely (#4406). The detected_language_code field is what `viz smart`
/// localizes the Data Schematic from, so recording a detection alongside a pinned language
/// would let viz render in the detected language instead of the pinned one - which made
/// `--language English` only a partial workaround for the original bug.
#[test]
#[cfg(feature = "whatlang")]
fn describegpt_attribution_explicit_language_not_marked_detected() {
    let wrk = Workdir::new("describegpt_attr_explicit_lang");
    wrk.create_indexed("data.csv", spanish_rows());

    let json = process_response_dictionary_output_with(&wrk, "json", &["--language", "Spanish"]);
    let response = &json["Dictionary"]["response"];

    // detection is suppressed under an explicit --language, even though this data IS Spanish
    let response_obj = response.as_object().unwrap();
    for key in [
        "detected_language",
        "detected_language_code",
        "detected_language_confidence",
    ] {
        assert!(
            !response_obj.contains_key(key),
            "an explicit --language must suppress {key}"
        );
    }

    let attribution = response["attribution"].as_str().unwrap();
    let language_line = attribution
        .lines()
        .find(|l| l.starts_with("Language:"))
        .unwrap_or("");
    assert!(
        !language_line.contains("dataset-detected"),
        "an explicit --language must not be labeled dataset-detected: {language_line:?}"
    );
    assert!(
        language_line.contains("Spanish"),
        "the explicit language should still be reported: {language_line:?}"
    );
}

/// The jsonschema `x-qsv` block is the exact path `viz smart` reads to localize the Data
/// Schematic, so the explicit-language suppression must be pinned HERE and not only on the
/// json dictionary - covering the json format alone would leave the #4406 blast radius open.
#[test]
#[cfg(feature = "whatlang")]
fn describegpt_explicit_language_suppresses_detection_in_jsonschema() {
    let wrk = Workdir::new("describegpt_explicit_lang_jsonschema");
    wrk.create_indexed("data.csv", spanish_rows());

    let schema =
        process_response_dictionary_output_with(&wrk, "jsonschema", &["--language", "Spanish"]);
    let x_qsv = schema["x-qsv"].as_object().unwrap();

    for key in [
        "detected_language",
        "detected_language_code",
        "detected_language_confidence",
    ] {
        assert!(
            !x_qsv.contains_key(key),
            "x-qsv.{key} must be absent under an explicit --language"
        );
    }
}

/// Detection now happens in `run()` rather than in `run_dictionary_phase`, so this pins the
/// seam between the two: a LIVE inference run must still emit the detected_language fields,
/// which are injected at output time from the `DATASET_LANGUAGE` OnceLock that `run()` sets.
/// The other language tests cover the halves separately — `--prepare-context` proves `run()`
/// populates the OnceLock, and the `--process-response` tests cover the injection — but only
/// a live run exercises both together.
///
/// The asserted fields are computed locally by whatlang, not by the LLM, so they are
/// deterministic even though the surrounding dictionary content is not.
///
/// NOTE: like every other live-LLM test in this file, this SKIPS unless QSV_TEST_DESCRIBEGPT
/// is set and a local LLM answers on QSV_LLM_BASE_URL. It does not run in CI.
#[test]
#[serial]
#[cfg(feature = "whatlang")]
fn describegpt_dictionary_language_fields_on_live_run() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt_live_lang_fields");
    wrk.create_indexed("data.csv", spanish_rows());

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("data.csv")
        .arg("--dictionary")
        .args(["--format", "json"])
        .arg("--no-cache");

    // stdout_on_success asserts and captures in ONE run — wrk.stdout followed by
    // wrk.assert_success would spawn the command twice, doubling the live LLM request
    // and asserting against a different run than the JSON being inspected.
    let got: String = wrk.stdout_on_success(&mut cmd);
    let json: serde_json::Value = serde_json::from_str(&got)
        .unwrap_or_else(|e| panic!("dictionary output should be JSON: {e}\n{got}"));
    let response = &json["Dictionary"]["response"];

    assert_eq!(response["detected_language"], "Spanish");
    assert_eq!(response["detected_language_code"], "spa");
    let confidence = response["detected_language_confidence"].as_f64().unwrap();
    assert!(
        confidence > 0.0 && confidence <= 1.0,
        "confidence out of range: {confidence}"
    );
}

#[test]
fn describegpt_prepare_context_analysis_results_structure() {
    let wrk = Workdir::new("describegpt_prep_analysis");
    wrk.create_indexed(
        "data.csv",
        vec![svec!["x", "y"], svec!["1", "2"], svec!["3", "4"]],
    );

    let mut cmd = wrk.command("describegpt");
    cmd.arg("--prepare-context")
        .arg("--dictionary")
        .arg("--no-cache")
        .arg("data.csv");

    let got: String = wrk.stdout(&mut cmd);
    let json: serde_json::Value = serde_json::from_str(&got).unwrap();

    let ar = &json["analysis_results"];
    assert!(
        ar["stats"].is_string(),
        "analysis_results should have stats"
    );
    assert!(
        ar["frequency"].is_string(),
        "analysis_results should have frequency"
    );
    assert!(
        ar["headers"].is_string(),
        "analysis_results should have headers"
    );
    assert!(
        ar["file_hash"].is_string(),
        "analysis_results should have file_hash"
    );
}

// =========================================================================
// scoresql integration tests (--no-score-sql, --score-threshold, --score-max-retries)
// =========================================================================

fn is_duckdb_available() -> bool {
    std::env::var("QSV_DUCKDB_PATH").is_ok_and(|val| !val.is_empty())
}

// Test that --no-score-sql disables scoring and the command still works with --prompt +
// --sql-results
#[test]
#[serial]
fn describegpt_no_score_sql_flag() {
    if !is_local_llm_available() {
        eprintln!("Skipping: local LLM not available");
        return;
    }
    let wrk = Workdir::new("describegpt_no_score_sql");
    wrk.create_indexed(
        "data.csv",
        vec![
            svec!["name", "age", "score"],
            svec!["Alice", "30", "85"],
            svec!["Bob", "25", "92"],
            svec!["Carol", "35", "78"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("data.csv")
        .args([
            "--prompt",
            "Write a SQL query to select all rows where age > 28. Return ONLY a SQL query in a \
             ```sql code block.",
        ])
        .args(["--sql-results", "results.csv"])
        .arg("--no-score-sql")
        .arg("--no-cache");

    let got = wrk.output(&mut cmd);
    let stderr = String::from_utf8_lossy(&got.stderr);

    // Command should succeed
    assert!(
        got.status.success(),
        "Command should succeed with --no-score-sql. stderr: {stderr}"
    );
    // Should NOT contain any SQL score messages
    assert!(
        !stderr.contains("SQL score:"),
        "Expected no scoring output with --no-score-sql, but got: {stderr}"
    );
}

// Test that scoring is enabled by default when --prompt + --sql-results are used
// and that stderr contains scoring status messages (polars feature enabled)
#[test]
#[serial]
fn describegpt_score_sql_enabled_by_default() {
    if !is_local_llm_available() {
        eprintln!("Skipping: local LLM not available");
        return;
    }
    let wrk = Workdir::new("describegpt_score_enabled");
    wrk.create_indexed(
        "data.csv",
        vec![
            svec!["name", "age", "score"],
            svec!["Alice", "30", "85"],
            svec!["Bob", "25", "92"],
            svec!["Carol", "35", "78"],
            svec!["Dave", "28", "95"],
            svec!["Eve", "32", "88"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("data.csv")
        .args([
            "--prompt",
            "Write a SQL query to select all rows where age > 28. Return ONLY a SQL query in a \
             ```sql code block.",
        ])
        .args(["--sql-results", "results.csv"])
        .arg("--no-cache");

    let got = wrk.output(&mut cmd);
    let stderr = String::from_utf8_lossy(&got.stderr);

    // Command should succeed
    assert!(
        got.status.success(),
        "Command should succeed with default scoring. stderr: {stderr}"
    );
    // Should contain SQL score output since scoring is enabled by default
    assert!(
        stderr.contains("SQL score:"),
        "Expected scoring output by default, stderr: {stderr}"
    );
    // Should contain attempt indicator
    assert!(
        stderr.contains("[attempt"),
        "Expected attempt indicator in scoring output, stderr: {stderr}"
    );
}

// Test that --score-threshold 0 accepts any query immediately (no retries)
#[test]
#[serial]
fn describegpt_score_threshold_zero_accepts_immediately() {
    if !is_local_llm_available() {
        eprintln!("Skipping: local LLM not available");
        return;
    }
    let wrk = Workdir::new("describegpt_score_threshold_zero");
    wrk.create_indexed(
        "data.csv",
        vec![
            svec!["name", "age", "score"],
            svec!["Alice", "30", "85"],
            svec!["Bob", "25", "92"],
            svec!["Carol", "35", "78"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("data.csv")
        .args([
            "--prompt",
            "Write a SQL query to select all rows where age > 28. Return ONLY a SQL query in a \
             ```sql code block.",
        ])
        .args(["--sql-results", "results.csv"])
        .args(["--score-threshold", "0"])
        .arg("--no-cache");

    let got = wrk.output(&mut cmd);
    let stderr = String::from_utf8_lossy(&got.stderr);

    // Command should succeed
    assert!(
        got.status.success(),
        "Command should succeed with threshold 0. stderr: {stderr}"
    );
    // With threshold 0, the first attempt should be accepted (score >= 0 is always true)
    assert!(
        stderr.contains("[attempt 1]"),
        "Expected attempt 1 in output, stderr: {stderr}"
    );
    // Should NOT have attempt 2 since threshold 0 accepts any score
    assert!(
        !stderr.contains("[attempt 2]"),
        "Expected no retry with threshold 0, stderr: {stderr}"
    );
}

// Test that --score-max-retries 0 scores once and does not retry
#[test]
#[serial]
fn describegpt_score_max_retries_zero() {
    if !is_local_llm_available() {
        eprintln!("Skipping: local LLM not available");
        return;
    }
    let wrk = Workdir::new("describegpt_score_max_retries_zero");
    wrk.create_indexed(
        "data.csv",
        vec![
            svec!["name", "age", "score"],
            svec!["Alice", "30", "85"],
            svec!["Bob", "25", "92"],
            svec!["Carol", "35", "78"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("data.csv")
        .args([
            "--prompt",
            "Write a SQL query to select all rows where age > 28. Return ONLY a SQL query in a \
             ```sql code block.",
        ])
        .args(["--sql-results", "results.csv"])
        .args(["--score-max-retries", "0"])
        .arg("--no-cache");

    let got = wrk.output(&mut cmd);
    let stderr = String::from_utf8_lossy(&got.stderr);

    // Command should succeed
    assert!(
        got.status.success(),
        "Command should succeed with max-retries 0. stderr: {stderr}"
    );
    // With max-retries 0, the loop runs once (attempt 1 only)
    assert!(
        stderr.contains("[attempt 1]"),
        "Expected attempt 1 in output, stderr: {stderr}"
    );
    // Should NOT have attempt 2
    assert!(
        !stderr.contains("[attempt 2]"),
        "Expected no retry with max-retries 0, stderr: {stderr}"
    );
}

// Test that a high threshold triggers retries
#[test]
#[serial]
fn describegpt_score_high_threshold_triggers_retries() {
    if !is_local_llm_available() {
        eprintln!("Skipping: local LLM not available");
        return;
    }
    let wrk = Workdir::new("describegpt_score_high_threshold");
    wrk.create_indexed(
        "data.csv",
        vec![
            svec!["name", "age", "score"],
            svec!["Alice", "30", "85"],
            svec!["Bob", "25", "92"],
            svec!["Carol", "35", "78"],
            svec!["Dave", "28", "95"],
            svec!["Eve", "32", "88"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("data.csv")
        .args([
            "--prompt",
            "Write a SQL query using SELECT * FROM data. Return ONLY a SQL query in a ```sql code \
             block.",
        ])
        .args(["--sql-results", "results.csv"])
        // Use threshold 101 (above max score of 100) to guarantee retry/warning
        .args(["--score-threshold", "101"])
        .args(["--score-max-retries", "1"])
        .arg("--no-cache");

    let got = wrk.output(&mut cmd);
    let stderr = String::from_utf8_lossy(&got.stderr);

    // Command should still succeed (uses best query even when threshold not met)
    assert!(
        got.status.success(),
        "Command should succeed even with unreachable threshold. stderr: {stderr}"
    );
    // With threshold 101 (impossible to reach), must retry and show warning
    assert!(
        stderr.contains("[attempt 1]"),
        "Expected attempt 1 in output, stderr: {stderr}"
    );
    // With threshold 101, attempt 1 can never be accepted, so the loop always
    // starts a second iteration. Any of these messages proves the retry path
    // ran — which exact one appears depends on the (non-deterministic) refined
    // query: it may score ([attempt 2] / below threshold), fail to validate
    // (scoresql failed on all attempts), or come back with no SQL block.
    let has_retry_or_warning = stderr.contains("[attempt 2]")
        || stderr.contains("below threshold")
        || stderr.contains("scoresql failed on")
        || stderr.contains("LLM refinement had no SQL block");
    assert!(
        has_retry_or_warning,
        "Expected retry/threshold evidence with score-threshold 101, stderr: {stderr}"
    );
}

// Test scoring with DuckDB backend when QSV_DUCKDB_PATH is available
#[test]
#[serial]
fn describegpt_score_sql_with_duckdb() {
    if !is_local_llm_available() || !is_duckdb_available() {
        eprintln!("Skipping: local LLM or DuckDB not available");
        return;
    }
    let wrk = Workdir::new("describegpt_score_duckdb");
    wrk.create_indexed(
        "data.csv",
        vec![
            svec!["name", "age", "score"],
            svec!["Alice", "30", "85"],
            svec!["Bob", "25", "92"],
            svec!["Carol", "35", "78"],
            svec!["Dave", "28", "95"],
            svec!["Eve", "32", "88"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    // Pass QSV_DUCKDB_PATH through to the subprocess
    if let Ok(duckdb_path) = env::var("QSV_DUCKDB_PATH") {
        cmd.env("QSV_DUCKDB_PATH", duckdb_path);
    }
    cmd.arg("data.csv")
        .args([
            "--prompt",
            "Write a SQL query to find the average age. Return ONLY a SQL query in a ```sql code \
             block.",
        ])
        .args(["--sql-results", "results.csv"])
        .args(["--score-threshold", "0"])
        .arg("--no-cache");

    let got = wrk.output(&mut cmd);
    let stderr = String::from_utf8_lossy(&got.stderr);

    // Scoring should work with DuckDB
    assert!(
        stderr.contains("SQL score:"),
        "Expected scoring output with DuckDB, stderr: {stderr}"
    );
    // Should succeed on first attempt with threshold 0
    assert!(
        got.status.success(),
        "Command should succeed with DuckDB scoring. stderr: {stderr}"
    );
}

// Test that the SQL results file is actually created when scoring is enabled
#[test]
#[serial]
fn describegpt_score_sql_produces_results_file() {
    if !is_local_llm_available() {
        eprintln!("Skipping: local LLM not available");
        return;
    }
    let wrk = Workdir::new("describegpt_score_results_file");
    wrk.create_indexed(
        "data.csv",
        vec![
            svec!["name", "age", "score"],
            svec!["Alice", "30", "85"],
            svec!["Bob", "25", "92"],
            svec!["Carol", "35", "78"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("data.csv")
        .args([
            "--prompt",
            "Write a SQL query to select name and age where age > 25. Return ONLY a SQL query in \
             a ```sql code block.",
        ])
        .args(["--sql-results", "results.csv"])
        // Use threshold 0 to accept any query and proceed to execution
        .args(["--score-threshold", "0"])
        .arg("--no-cache");

    wrk.assert_success(&mut cmd);

    // Verify the results file was created
    let results_path = wrk.path("results.csv");
    assert!(
        results_path.exists(),
        "SQL results file should be created at {}",
        results_path.display()
    );

    // Verify the file has content
    let content = std::fs::read_to_string(&results_path).unwrap();
    assert!(!content.is_empty(), "SQL results file should not be empty");
}

// Test scoring with DuckDB and high threshold triggers retries
#[test]
#[serial]
fn describegpt_score_duckdb_high_threshold_retries() {
    if !is_local_llm_available() || !is_duckdb_available() {
        eprintln!("Skipping: local LLM or DuckDB not available");
        return;
    }
    let wrk = Workdir::new("describegpt_score_duckdb_retries");
    wrk.create_indexed(
        "data.csv",
        vec![
            svec!["name", "age", "score"],
            svec!["Alice", "30", "85"],
            svec!["Bob", "25", "92"],
            svec!["Carol", "35", "78"],
            svec!["Dave", "28", "95"],
            svec!["Eve", "32", "88"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    if let Ok(duckdb_path) = env::var("QSV_DUCKDB_PATH") {
        cmd.env("QSV_DUCKDB_PATH", duckdb_path);
    }
    cmd.arg("data.csv")
        .args([
            "--prompt",
            "Write a SQL query using SELECT * FROM data. Return ONLY a SQL query in a ```sql code \
             block.",
        ])
        .args(["--sql-results", "results.csv"])
        // Use threshold 101 (above max score of 100) to guarantee retry/warning
        .args(["--score-threshold", "101"])
        .args(["--score-max-retries", "2"])
        .arg("--no-cache");

    let got = wrk.output(&mut cmd);
    let stderr = String::from_utf8_lossy(&got.stderr);

    // Command should still succeed (uses best query even when threshold not met)
    assert!(
        got.status.success(),
        "Command should succeed even with unreachable DuckDB threshold. stderr: {stderr}"
    );
    // With threshold 101 and DuckDB, must attempt scoring and retry
    assert!(
        stderr.contains("SQL score:"),
        "Expected scoring output with DuckDB and high threshold, stderr: {stderr}"
    );
    // Should see warning or multiple attempts
    let has_retry_activity = stderr.contains("[attempt 2]") || stderr.contains("below threshold");
    assert!(
        has_retry_activity,
        "Expected retry activity with threshold 101, stderr: {stderr}"
    );
}

// --format jsonschema CLI validation: rejects when neither --dictionary nor --all is set.
// Non-LLM test (validation runs before any LLM call).
#[test]
fn describegpt_jsonschema_requires_dictionary() {
    let wrk = Workdir::new("describegpt_jsonschema_requires_dictionary");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .args(["--format", "jsonschema"])
        .arg("--description")
        .arg("--no-cache");

    let got = wrk.output(&mut cmd);
    assert!(
        !got.status.success(),
        "Expected --format jsonschema without --dictionary to fail"
    );
    let stderr = String::from_utf8_lossy(&got.stderr);
    assert!(
        stderr.contains("--format jsonschema requires --dictionary"),
        "stderr did not mention the dictionary requirement: {stderr}"
    );
}

// --format semanticmd CLI validation: rejects when neither --dictionary nor --all is set.
// Non-LLM test (validation runs before any LLM call).
#[test]
fn describegpt_semanticmd_requires_dictionary() {
    let wrk = Workdir::new("describegpt_semanticmd_requires_dictionary");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .args(["--format", "semanticmd"])
        .arg("--description")
        .arg("--no-cache");

    let got = wrk.output(&mut cmd);
    assert!(
        !got.status.success(),
        "Expected --format semanticmd without --dictionary to fail"
    );
    let stderr = String::from_utf8_lossy(&got.stderr);
    assert!(
        stderr.contains("--format semanticmd requires --dictionary"),
        "stderr did not mention the dictionary requirement: {stderr}"
    );
}

// --format semanticmd is incompatible with --prompt. Non-LLM test.
#[test]
fn describegpt_semanticmd_prompt_incompatible() {
    let wrk = Workdir::new("describegpt_semanticmd_prompt_incompatible");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
        ],
    );

    // --dictionary satisfies the dictionary-required check so the prompt-incompatibility
    // check is the one that fires.
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .args(["--format", "semanticmd"])
        .arg("--dictionary")
        .args(["--prompt", "What is this?"])
        .arg("--no-cache");

    let got = wrk.output(&mut cmd);
    assert!(
        !got.status.success(),
        "Expected --format semanticmd with --prompt to fail"
    );
    let stderr = String::from_utf8_lossy(&got.stderr);
    assert!(
        stderr.contains("--format semanticmd is not compatible with --prompt"),
        "stderr did not mention the prompt incompatibility: {stderr}"
    );
}

// --format semanticmd with --dictionary emits a semantic-md data dictionary document.
#[test]
#[serial]
fn describegpt_semanticmd_dictionary() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt_semanticmd_dictionary");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--dictionary")
        .args(["--format", "semanticmd"])
        .arg("--no-cache");

    let got = wrk.stdout::<String>(&mut cmd);

    // Frontmatter + structural section anchors. Placeholders must be resolved
    // (no --description/--tags here => description blank, no tags block).
    assert!(
        got.starts_with("---\nsemantic-md: datadict.yaml\n"),
        "missing/incorrect frontmatter:\n{got}"
    );
    assert!(
        !got.contains("{DATASET_DESCRIPTION}"),
        "unsubstituted description placeholder:\n{got}"
    );
    assert!(
        !got.contains("{SEMANTICMD_TAGS}"),
        "unsubstituted tags placeholder:\n{got}"
    );
    assert!(
        got.contains("# Dataset in"),
        "missing # Dataset section:\n{got}"
    );
    assert!(
        got.contains("| Resource | Schema | Title |"),
        "missing dataset table:\n{got}"
    );
    assert!(
        got.contains("# Schema `in`"),
        "missing # Schema section:\n{got}"
    );
    assert!(
        got.contains("| Column | Type | Role | Concept | Join? | Null | Label |"),
        "missing column table:\n{got}"
    );
    assert!(
        got.contains("# Resource `in.csv`"),
        "missing # Resource section:\n{got}"
    );
    assert!(
        got.contains("## Statistics"),
        "missing ## Statistics section:\n{got}"
    );
    assert!(
        got.contains("## Column `letter`") && got.contains("## Column `number`"),
        "missing per-column subsections:\n{got}"
    );
}

// --format okf CLI validation: rejects when neither --dictionary nor --all is set.
// Non-LLM test (validation runs before any LLM call).
#[test]
fn describegpt_okf_requires_dictionary() {
    let wrk = Workdir::new("describegpt_okf_requires_dictionary");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .args(["--format", "okf"])
        .arg("--description")
        .arg("--no-cache");

    let got = wrk.output(&mut cmd);
    assert!(
        !got.status.success(),
        "Expected --format okf without --dictionary to fail"
    );
    let stderr = String::from_utf8_lossy(&got.stderr);
    assert!(
        stderr.contains("--format okf requires --dictionary"),
        "stderr did not mention the dictionary requirement: {stderr}"
    );
}

// --format okf is incompatible with --prompt. Non-LLM test.
#[test]
fn describegpt_okf_prompt_incompatible() {
    let wrk = Workdir::new("describegpt_okf_prompt_incompatible");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
        ],
    );

    // --dictionary satisfies the dictionary-required check so the prompt-incompatibility
    // check is the one that fires.
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .args(["--format", "okf"])
        .arg("--dictionary")
        .args(["--prompt", "What is this?"])
        .arg("--no-cache");

    let got = wrk.output(&mut cmd);
    assert!(
        !got.status.success(),
        "Expected --format okf with --prompt to fail"
    );
    let stderr = String::from_utf8_lossy(&got.stderr);
    assert!(
        stderr.contains("--format okf is not compatible with --prompt"),
        "stderr did not mention the prompt incompatibility: {stderr}"
    );
}

// --format okf with --dictionary emits an Open Knowledge Format document.
#[test]
#[serial]
fn describegpt_okf_dictionary() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt_okf_dictionary");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--dictionary")
        .args(["--format", "okf"])
        .arg("--no-cache");

    let got = wrk.stdout::<String>(&mut cmd);

    // OKF frontmatter: required `type` (default), plus resolved placeholders
    // (no --description/--tags here => description blank, no tags block).
    assert!(
        got.starts_with("---\ntype: \"CSV Table\"\n"),
        "missing/incorrect frontmatter:\n{got}"
    );
    assert!(
        got.contains("title:"),
        "missing title frontmatter key:\n{got}"
    );
    assert!(
        !got.contains("{DATASET_DESCRIPTION}") && !got.contains("{DATASET_DESCRIPTION_FM}"),
        "unsubstituted description placeholder:\n{got}"
    );
    assert!(
        !got.contains("{OKF_TAGS}"),
        "unsubstituted tags placeholder:\n{got}"
    );
    assert!(got.contains("# Schema"), "missing # Schema section:\n{got}");
    assert!(
        got.contains("| Column | Type | Content Type | Description | Enumeration |"),
        "missing schema table:\n{got}"
    );
    // Lean OKF: no semantic-md profile line nor Role/Concept/Join schema columns.
    assert!(
        !got.contains("semantic-md:") && !got.contains("Join?"),
        "OKF output leaked semantic-md structure:\n{got}"
    );
}

// --format okf honors --okf-type for the required `type` frontmatter key.
#[test]
#[serial]
fn describegpt_okf_custom_type() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt_okf_custom_type");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--dictionary")
        .args(["--format", "okf"])
        .args(["--okf-type", "BigQuery Table"])
        .arg("--no-cache");

    let got = wrk.stdout::<String>(&mut cmd);
    assert!(
        got.starts_with("---\ntype: \"BigQuery Table\"\n"),
        "--okf-type did not set the type frontmatter key:\n{got}"
    );
}

// --format jsonschema with --dictionary emits a valid draft 2020-12 schema.
#[test]
#[serial]
fn describegpt_jsonschema_dictionary() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt_jsonschema_dictionary");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--dictionary")
        .args(["--format", "jsonschema"])
        .arg("--no-cache");

    let got = wrk.stdout::<String>(&mut cmd);
    let schema: serde_json::Value = serde_json::from_str(&got)
        .unwrap_or_else(|e| panic!("Output is not valid JSON: {e}\noutput: {got}"));

    // Root-level shape.
    assert_eq!(
        schema.get("$schema").and_then(|v| v.as_str()),
        Some("https://json-schema.org/draft/2020-12/schema")
    );
    assert_eq!(schema.get("type").and_then(|v| v.as_str()), Some("object"));
    assert_eq!(
        schema.get("additionalProperties").and_then(|v| v.as_bool()),
        Some(false),
        "additionalProperties should default to false"
    );
    let required = schema
        .get("required")
        .and_then(|v| v.as_array())
        .expect("required array");
    assert_eq!(required.len(), 2, "required should list every column");

    // Per-property x-qsv extras present.
    let properties = schema
        .get("properties")
        .and_then(|v| v.as_object())
        .expect("properties object");
    for col in ["letter", "number"] {
        let prop = properties
            .get(col)
            .unwrap_or_else(|| panic!("missing property {col}"));
        let x_qsv = prop
            .get("x-qsv")
            .and_then(|v| v.as_object())
            .unwrap_or_else(|| panic!("missing x-qsv on {col}"));
        assert!(
            x_qsv.contains_key("cardinality"),
            "{col} x-qsv missing cardinality"
        );
        assert!(
            x_qsv.contains_key("null_count"),
            "{col} x-qsv missing null_count"
        );
        assert!(
            x_qsv.contains_key("qsv_type"),
            "{col} x-qsv missing qsv_type"
        );
    }

    // Schema must compile under jsonschema (which implicitly meta-validates against 2020-12).
    jsonschema::Validator::options()
        .build(&schema)
        .expect("emitted schema must be a valid draft 2020-12 JSON Schema");
}

// --allow-extra-cols flips additionalProperties to true.
#[test]
#[serial]
fn describegpt_jsonschema_allow_extra_cols() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt_jsonschema_allow_extra_cols");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--dictionary")
        .args(["--format", "jsonschema"])
        .arg("--allow-extra-cols")
        .arg("--no-cache");

    let got = wrk.stdout::<String>(&mut cmd);
    let schema: serde_json::Value =
        serde_json::from_str(&got).expect("output should be valid JSON");
    assert_eq!(
        schema.get("additionalProperties").and_then(|v| v.as_bool()),
        Some(true),
        "additionalProperties should be true with --allow-extra-cols"
    );
}

// Emitted schema actually validates the source CSV when piped through `qsv validate`.
#[test]
#[serial]
fn describegpt_jsonschema_roundtrip() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt_jsonschema_roundtrip");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["letter", "number"],
            svec!["alpha", "13"],
            svec!["beta", "24"],
            svec!["gamma", "37"],
        ],
    );

    // Emit schema to file.
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--dictionary")
        .args(["--format", "jsonschema"])
        .args(["--output", "in.schema.json"])
        .arg("--no-cache");
    wrk.assert_success(&mut cmd);

    // Use `qsv validate` to assert the schema describes the data.
    let mut validate_cmd = wrk.command("validate");
    validate_cmd.arg("in.csv").arg("in.schema.json");
    wrk.assert_success(&mut validate_cmd);
}

// Regression: a CSV with a permissively-inferred Date column (e.g.
// "June 27, 1968") must produce a schema that `qsv validate` accepts. Without
// this guarantee, re-introducing an unconditional `format: "date"` emission in
// `map_qsv_type` / `build_property_schema` would silently break the roundtrip
// for real-world date data. Also asserts the date property does NOT carry a
// `format` keyword by default.
#[test]
#[serial]
fn describegpt_jsonschema_roundtrip_permissive_dates() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt_jsonschema_roundtrip_permissive_dates");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["name", "birth_date"],
            svec!["Alice", "June 27, 1968"],
            svec!["Bob", "March 3, 1972"],
            svec!["Carol", "November 11, 1981"],
            svec!["Dave", "April 18, 1990"],
        ],
    );

    // Emit schema with default settings (no --strict-dates).
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--dictionary")
        .args(["--format", "jsonschema"])
        .args(["--output", "in.schema.json"])
        .arg("--no-cache");
    wrk.assert_success(&mut cmd);

    // Schema must not emit `format` on the permissively-inferred date column.
    let schema_str: String = wrk.from_str(&wrk.path("in.schema.json"));
    let schema: serde_json::Value =
        serde_json::from_str(&schema_str).expect("output should be valid JSON");
    let birth_date = schema
        .get("properties")
        .and_then(|p| p.get("birth_date"))
        .and_then(|v| v.as_object())
        .expect("birth_date property");
    assert!(
        !birth_date.contains_key("format"),
        "permissive-date column should NOT emit a `format` keyword by default; doing so would \
         break the validate roundtrip on non-RFC-3339 dates. birth_date schema: {birth_date:?}"
    );

    // qsv validate must accept the schema for the source CSV.
    let mut validate_cmd = wrk.command("validate");
    validate_cmd.arg("in.csv").arg("in.schema.json");
    wrk.assert_success(&mut validate_cmd);
}

// --strict-dates re-enables `format: "date"` / `"date-time"` emission for
// columns whose stats type is Date / DateTime. Verifies feature parity with
// `qsv schema --strict-dates`.
#[test]
#[serial]
fn describegpt_jsonschema_strict_dates_flag() {
    if !is_local_llm_available() {
        return;
    }
    let wrk = Workdir::new("describegpt_jsonschema_strict_dates_flag");
    wrk.create_indexed(
        "in.csv",
        vec![
            svec!["name", "birth_date"],
            svec!["Alice", "1968-06-27"],
            svec!["Bob", "1972-03-03"],
            svec!["Carol", "1981-11-11"],
        ],
    );

    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.arg("in.csv")
        .arg("--dictionary")
        .args(["--format", "jsonschema"])
        .arg("--strict-dates")
        .arg("--no-cache");

    let got = wrk.stdout::<String>(&mut cmd);
    let schema: serde_json::Value =
        serde_json::from_str(&got).expect("output should be valid JSON");
    let birth_date = schema
        .get("properties")
        .and_then(|p| p.get("birth_date"))
        .and_then(|v| v.as_object())
        .expect("birth_date property");
    assert_eq!(
        birth_date.get("format").and_then(|v| v.as_str()),
        Some("date"),
        "--strict-dates should emit `format: \"date\"` on Date columns"
    );
}

/// End-to-end proof, through the public `--prepare-context` / `--process-response`
/// interface, of the ONE property that makes `--infer-null-values` safe: the LLM
/// proposes a flat list, and qsv - not the model - decides what may be trusted.
///
/// The canned response proposes the same token shape for two columns:
///   * `status` (String)  - "null", which the data really does contain (as NULL/null/NuLl)
///   * `depth`  (Integer) - "-999", which the data really does contain too
///
/// Only `status` may reach `null_values`. `-999` is a legal integer that no scan can
/// distinguish from a real reading, so it must be demoted to a `confirm_required`
/// candidate even though it IS present in the data. This also pins the CHANGELOG's
/// claim that this complements `denull`: `status` is a purely categorical column that
/// `denull` deliberately never reports, because blanking it promotes nothing.
#[test]
fn describegpt_infer_null_values_confirms_strings_and_demotes_numerics() {
    use std::{io::Write, process::Stdio};

    let wrk = Workdir::new("describegpt_infer_null_values");
    // Repeats matter: a column whose cardinality equals the row count is <ALL_UNIQUE>,
    // which carries no frequency detail and would demote everything by default.
    let mut rows = vec![svec!["status", "depth"]];
    for i in 0..30 {
        let status = match i % 5 {
            0 => "NULL",
            1 => "null",
            2 => "NuLl",
            3 => "ok",
            _ => "pending",
        };
        let depth = if i % 3 == 0 { "-999" } else { "42" };
        rows.push(svec![status, depth]);
    }
    wrk.create_indexed("data.csv", rows);

    let mut cmd = wrk.command("describegpt");
    cmd.arg("--prepare-context")
        .arg("--dictionary")
        .arg("--infer-null-values")
        .arg("--no-cache")
        .arg("data.csv");
    let prep: serde_json::Value = serde_json::from_str(&wrk.stdout::<String>(&mut cmd)).unwrap();

    // The model echoes lowercase "null", proposes an unseen "N/A", and proposes the
    // numeric placeholder "-999".
    let llm_response = serde_json::json!({
        "status": {"label": "Status", "description": "Record status.",
                   "null_values": ["null", "N/A"]},
        "depth":  {"label": "Depth",  "description": "Depth reading.",
                   "null_values": ["-999"]},
    })
    .to_string();

    let phases: Vec<serde_json::Value> = prep["phases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            serde_json::json!({
                "kind": p["kind"],
                "response": llm_response,
                "reasoning": "",
                "token_usage": {"prompt": 1, "completion": 1, "total": 2, "elapsed": 1}
            })
        })
        .collect();
    let process_input = serde_json::json!({
        "phases": phases,
        "analysis_results": prep["analysis_results"],
        "model": prep["model"],
    });

    let mut cmd_2 = wrk.command("describegpt");
    cmd_2
        .arg("--process-response")
        .arg("--dictionary")
        .arg("--infer-null-values")
        .arg("--no-cache")
        .arg("--format")
        .arg("JSONSchema")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd_2.spawn().unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(process_input.to_string().as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "process-response failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let schema: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&output.stdout)).unwrap();
    let status_x = &schema["properties"]["status"]["x-qsv"];
    let depth_x = &schema["properties"]["depth"]["x-qsv"];

    // Every observed casing is confirmed, spelled as it appears in the DATA - not the
    // model's lowercase echo.
    let confirmed: Vec<&str> = status_x["null_values"]
        .as_array()
        .expect("status must have confirmed null_values")
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(confirmed.len(), 3, "got {confirmed:?}");
    for casing in ["NULL", "null", "NuLl"] {
        assert!(
            confirmed.contains(&casing),
            "missing {casing} in {confirmed:?}"
        );
    }

    // The unseen token is demoted, and carries the confirm flag.
    assert_eq!(
        status_x["null_candidates"],
        serde_json::json!([{"value": "N/A", "confirm_required": true}])
    );

    // THE load-bearing assertion: -999 is present in the data, yet an Integer column can
    // never confirm a sentinel. It must be a candidate, never a confirmed null_value.
    assert!(
        depth_x.get("null_values").is_none(),
        "a numeric column must never confirm a sentinel, got {:?}",
        depth_x.get("null_values")
    );
    assert_eq!(
        depth_x["null_candidates"],
        serde_json::json!([{"value": "-999", "confirm_required": true}]),
        "-999 must be reported as requiring human confirmation"
    );
}

/// End-to-end proof of the geo-level chain WITHOUT an LLM (issue #4571): a canned response tags a
/// state population with `geo_level: geo.state`, and the emitted JSON Schema must carry that level
/// on the DERIVED denominator hint of the region column — `{"column": "state_pop", "level":
/// "geo.state"}`.
///
/// Asserts PROVENANCE, not just shape. `geo_level` is verified but never emitted on the field
/// itself, so the sidecar is the only place the level appears and nothing records where it came
/// from. This pins that the level on the hint is the level of the column the hint NAMES — the one
/// property a reader cannot check for themselves, and the one a future refactor could silently
/// break by copying some other column's level.
///
/// `#4550` shipped `x-qsv.unit` with no end-to-end test at all; this closes that gap for the
/// sibling key.
#[test]
fn describegpt_geo_level_rides_the_derived_denominator_hint() {
    use std::{io::Write, process::Stdio};

    let wrk = Workdir::new("describegpt_geo_level_denominator");
    // The shape #4526's repro turns on: a county-keyed extract that joined in STATE population and
    // carries no `state` column, so cardinality alone cannot tell the level.
    let mut rows = vec![svec!["county_fips", "state_pop", "calls"]];
    for i in 0..40 {
        rows.push(vec![
            format!("060{:02}", i % 8),
            // repeats, so it is constant within each county and its cardinality stays under the
            // region's -- the `>=` half of verify_denominators' rule
            format!("{}", 1_000_000 + (i % 4) * 500_000),
            format!("{}", i % 9),
        ]);
    }
    wrk.create_indexed("data.csv", rows);

    let mut cmd = wrk.command("describegpt");
    cmd.arg("--prepare-context")
        .arg("--dictionary")
        .arg("--infer-content-type")
        .arg("--no-cache")
        .arg("data.csv");
    let prep: serde_json::Value = serde_json::from_str(&wrk.stdout::<String>(&mut cmd)).unwrap();

    let llm_response = serde_json::json!({
        "county_fips": {"label": "County FIPS", "description": "County code.",
                        "content_type": "unknown", "role": "dimension",
                        "concept": "geo.county_fips"},
        // the level the model reads off the COLUMN's own values -- geo.state, not the
        // geo.county_fips of the column the hint will land on
        "state_pop":   {"label": "State Population", "description": "Population of the state.",
                        "content_type": "unknown", "role": "measure",
                        "concept": "measure.population", "geo_level": "geo.state"},
        "calls":       {"label": "Calls", "description": "Calls logged.",
                        "content_type": "unknown", "role": "measure",
                        "concept": "measure.count", "geo_level": "geo.county"},
    })
    .to_string();

    let phases: Vec<serde_json::Value> = prep["phases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            serde_json::json!({
                "kind": p["kind"],
                "response": llm_response,
                "reasoning": "",
                "token_usage": {"prompt": 1, "completion": 1, "total": 2, "elapsed": 1}
            })
        })
        .collect();
    let process_input = serde_json::json!({
        "phases": phases,
        "analysis_results": prep["analysis_results"],
        "model": prep["model"],
    });

    let mut cmd_2 = wrk.command("describegpt");
    cmd_2
        .arg("--process-response")
        .arg("--dictionary")
        .arg("--infer-content-type")
        .arg("--no-cache")
        .arg("--format")
        .arg("JSONSchema")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd_2.spawn().unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(process_input.to_string().as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "process-response failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let schema: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&output.stdout)).unwrap();

    let hint = &schema["properties"]["county_fips"]["x-qsv"]["denominator"];
    assert_eq!(
        hint["column"], "state_pop",
        "fixture check: the hint must be derived at all, or the level assertion below is vacuous"
    );
    assert_eq!(
        hint["level"], "geo.state",
        "the hint carries the level of the column it NAMES -- not the level of the region column \
         it sits on (geo.county_fips), and not the level proposed on the unrelated `calls` \
         measure (geo.county). Both wrong answers are present in this fixture on purpose."
    );

    // the level is never emitted on the field that declared it: one copy, in the hint
    assert!(
        schema["properties"]["state_pop"]["x-qsv"]
            .get("geo_level")
            .is_none(),
        "geo_level is a parse-stage input, not part of the sidecar contract -- a second copy \
         could drift from the first under hand-editing"
    );
    assert!(
        schema["properties"]["calls"]["x-qsv"]
            .get("geo_level")
            .is_none(),
        "not emitted even on a measure that never became a denominator"
    );
}

/// End-to-end proof of the money/currency chain WITHOUT an LLM: a canned response claims
/// `content_type: money` but contradicts itself with `role: dimension`, and proposes a lowercase
/// currency code. The emitted JSON Schema must show the role COERCED to `measure` (the
/// `role_from_content_type` arm) and the currency NORMALIZED and kept.
///
/// The `role: dimension` contradiction is the load-bearing part: it is exactly what silently
/// disqualified the column from `verify_currency` before `money` got its own role arm, and the
/// failure is invisible — the currency simply never appears.
#[test]
fn describegpt_money_content_type_coerces_role_and_keeps_currency() {
    use std::{io::Write, process::Stdio};

    let wrk = Workdir::new("describegpt_money_currency");
    let mut rows = vec![svec!["spent", "fee", "widgets", "ccy"]];
    // Values must REPEAT: a column whose cardinality equals the row count is stamped
    // `content_type: unique_id` deterministically, and that stamp is authoritative — it
    // outranks anything the model says, so a money claim on it would never be reached.
    for i in 0..30 {
        rows.push(vec![
            format!("{}", 1000 + (i % 10) * 37),
            format!("{}.50", 20 + (i % 6)),
            format!("{}", i % 7),
            "USD".to_string(),
        ]);
    }
    wrk.create_indexed("data.csv", rows);

    let mut cmd = wrk.command("describegpt");
    cmd.arg("--prepare-context")
        .arg("--dictionary")
        .arg("--infer-content-type")
        .arg("--no-cache")
        .arg("data.csv");
    let prep: serde_json::Value = serde_json::from_str(&wrk.stdout::<String>(&mut cmd)).unwrap();

    let llm_response = serde_json::json!({
        // contradicts itself: `money` content_type but `dimension` role, and a lowercase code
        "spent":   {"label": "Total Spent", "description": "Dollars disbursed.",
                    "content_type": "money", "role": "dimension",
                    "concept": "measure.money", "currency": "usd"},
        // a money column still tagged with the OLDER generic concept, as every dictionary
        // authored before `measure.money` existed would be
        "fee":     {"label": "Fee", "description": "Service fee.",
                    "content_type": "unknown", "role": "measure",
                    "concept": "measure.amount", "currency": "EUR"},
        // NOT money: a currency on a plain count must be dropped
        "widgets": {"label": "Widgets", "description": "Units shipped.",
                    "content_type": "unknown", "role": "measure",
                    "concept": "measure.count", "currency": "USD"},
        // the column that NAMES the currency is a dimension, never an amount
        "ccy":     {"label": "Currency", "description": "ISO code.",
                    "content_type": "currency_code", "role": "dimension",
                    "concept": "unknown", "currency": "USD"},
    })
    .to_string();

    let phases: Vec<serde_json::Value> = prep["phases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            serde_json::json!({
                "kind": p["kind"],
                "response": llm_response,
                "reasoning": "",
                "token_usage": {"prompt": 1, "completion": 1, "total": 2, "elapsed": 1}
            })
        })
        .collect();
    let process_input = serde_json::json!({
        "phases": phases,
        "analysis_results": prep["analysis_results"],
        "model": prep["model"],
    });

    let mut cmd_2 = wrk.command("describegpt");
    cmd_2
        .arg("--process-response")
        .arg("--dictionary")
        .arg("--infer-content-type")
        .arg("--no-cache")
        .arg("--format")
        .arg("JSONSchema")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd_2.spawn().unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(process_input.to_string().as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "process-response failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let schema: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&output.stdout)).unwrap();

    let spent = &schema["properties"]["spent"]["x-qsv"];
    assert_eq!(
        spent["role"], "measure",
        "content_type `money` must force role measure, else verify_currency drops the code"
    );
    assert_eq!(spent["concept"], "measure.money");
    assert_eq!(
        spent["currency"], "USD",
        "the code is uppercased on the way in"
    );

    // the generic concept qualifies too, so pre-`measure.money` dictionaries keep working
    assert_eq!(schema["properties"]["fee"]["x-qsv"]["currency"], "EUR");

    // ...but a non-money measure and a categorical code column both lose it
    assert!(
        schema["properties"]["widgets"]["x-qsv"]
            .get("currency")
            .is_none(),
        "a count is not money"
    );
    assert!(
        schema["properties"]["ccy"]["x-qsv"]
            .get("currency")
            .is_none(),
        "the column naming the currency is a dimension, not an amount"
    );
}

// describegpt computes its context in qsv subprocesses (stats, frequency...), which could not
// tell that the temp `stdin.csv` holds piped stdin, so they read it with a comma and saw one
// merged `a|b` column. Uses --prepare-context so no LLM is needed.
#[test]
fn describegpt_stdin_default_delimiter_env() {
    use std::io::Write;

    let wrk = Workdir::new("describegpt_stdin_default_delimiter_env");
    for mode in ["auto", "none"] {
        let mut cmd = wrk.command("describegpt");
        cmd.env("QSV_DEFAULT_DELIMITER", "|")
            .env("QSV_STATSCACHE_MODE", mode)
            .args(["-", "--dictionary", "--prepare-context", "--no-cache"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        let mut child = cmd.spawn().unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(b"a|b\n1|x\n2|y\n3|z\n")
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(
            output.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let got = String::from_utf8_lossy(&output.stdout);
        // the summary statistics in the prompt hold one row per real column
        assert!(got.contains(r"\na,Integer"), "column `a` missing: {got}");
        assert!(got.contains(r"\nb,String"), "column `b` missing: {got}");
        assert!(
            !got.contains("a|b,"),
            "stdin was read as one merged column: {got}"
        );
    }
}

// ---- disk cache behavior, against a scripted OpenAI-compatible mock (no real LLM) ----

/// A minimal OpenAI-compatible server: `GET /models` lists `mock-model`, and every
/// `POST /chat/completions` answers with the current contents of the returned
/// `Mutex<String>` and bumps the returned counter. Answers separated by `\x1e` are served
/// one per request, the last one repeating.
fn start_llm_mock() -> (
    String,
    std::sync::Arc<std::sync::Mutex<String>>,
    std::sync::Arc<std::sync::atomic::AtomicUsize>,
) {
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
        sync::{
            Arc, Mutex,
            atomic::{AtomicUsize, Ordering},
        },
    };

    let listener = TcpListener::bind("127.0.0.1:0").unwrap(); // DevSkim: ignore DS162092
    let base_url = format!("http://{}/v1", listener.local_addr().unwrap()); // DevSkim: ignore DS137138
    let answer = Arc::new(Mutex::new(String::new()));
    let calls = Arc::new(AtomicUsize::new(0));
    let (answer_srv, calls_srv) = (Arc::clone(&answer), Arc::clone(&calls));
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut request_line = String::new();
            if reader.read_line(&mut request_line).is_err() {
                continue;
            }
            let mut content_length = 0;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() || line.trim().is_empty() {
                    break;
                }
                if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    content_length = v.trim().parse().unwrap_or(0);
                }
            }
            let mut body = vec![0; content_length];
            let _ = reader.read_exact(&mut body);
            let payload = if request_line.contains("/models") {
                serde_json::json!({ "data": [{ "id": "mock-model" }] })
            } else {
                calls_srv.fetch_add(1, Ordering::SeqCst);
                serde_json::json!({
                    "choices": [{ "message": { "content": next_answer(&answer_srv) } }],
                    "usage": { "prompt_tokens": 1, "completion_tokens": 1, "total_tokens": 2 },
                })
            }
            .to_string();
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: \
                 {}\r\nConnection: close\r\n\r\n{payload}",
                payload.len()
            );
        }
    });
    (base_url, answer, calls)
}

fn next_answer(answer: &std::sync::Mutex<String>) -> String {
    let mut answer = answer.lock().unwrap();
    match answer.split_once('\x1e') {
        Some((first, rest)) => {
            let first = first.to_string();
            *answer = rest.to_string();
            first
        },
        None => answer.clone(),
    }
}

fn mock_describegpt_cmd(wrk: &Workdir, base_url: &str) -> std::process::Command {
    let mut cmd = wrk.command("describegpt");
    cmd.env("QSV_TIMEOUT", "0")
        .env("QSV_LLM_APIKEY", "mock")
        .env_remove("QSV_LLM_BASE_URL")
        .env_remove("QSV_LLM_MODEL")
        .arg("in.csv")
        .args(["--base-url", base_url, "--model", "mock-model"])
        .args(["--disk-cache-dir", &wrk.path("cache").to_string_lossy()]);
    cmd
}

fn mock_dictionary_answer(label: &str) -> String {
    serde_json::json!({
        "a": { "label": format!("{label} A"), "description": "first column" },
        "b": { "label": format!("{label} B"), "description": "second column" },
    })
    .to_string()
}

fn mock_dictionary_label_a(wrk: &Workdir, out: &str) -> String {
    let json: serde_json::Value = serde_json::from_str(&wrk.read_to_string(out).unwrap()).unwrap();
    json["Dictionary"]["response"]["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["name"] == "a")
        .and_then(|f| f["label"].as_str())
        .unwrap_or_default()
        .to_string()
}

#[test]
#[serial]
fn describegpt_cache_drops_an_unusable_dictionary_answer() {
    use std::sync::atomic::Ordering;
    let wrk = Workdir::new("describegpt_cache_unusable");
    wrk.create_from_string("in.csv", "a,b\n1,x\n2,y\n");
    let (base_url, answer, calls) = start_llm_mock();
    *answer.lock().unwrap() = "Sorry, I cannot produce that JSON.".to_string();

    let mut cmd = mock_describegpt_cmd(&wrk, &base_url);
    cmd.args(["--dictionary", "--format", "json", "--output", "out1.json"]);
    let got = wrk.output_stderr(&mut cmd);
    assert!(
        got.contains("Removed the unusable Dictionary answer"),
        "{got}"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    // the unusable answer was not kept: the re-run asks the LLM again
    *answer.lock().unwrap() = mock_dictionary_answer("Good");
    let mut cmd = mock_describegpt_cmd(&wrk, &base_url);
    cmd.args(["--dictionary", "--format", "json", "--output", "out2.json"]);
    wrk.assert_success(&mut cmd);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert_eq!(mock_dictionary_label_a(&wrk, "out2.json"), "Good A");
}

#[test]
#[serial]
fn describegpt_fresh_makes_one_call_and_replaces_the_cached_answer() {
    use std::sync::atomic::Ordering;
    let wrk = Workdir::new("describegpt_cache_fresh");
    wrk.create_from_string("in.csv", "a,b\n1,x\n2,y\n");
    let (base_url, answer, calls) = start_llm_mock();

    // --fresh on an empty cache: one LLM call, not one plus a second to fill the cache
    *answer.lock().unwrap() = mock_dictionary_answer("First");
    let mut cmd = mock_describegpt_cmd(&wrk, &base_url);
    cmd.args([
        "--dictionary",
        "--fresh",
        "--format",
        "json",
        "--output",
        "out1.json",
    ]);
    wrk.assert_success(&mut cmd);
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    // --fresh over a cached answer replaces it ...
    *answer.lock().unwrap() = mock_dictionary_answer("Second");
    let mut cmd = mock_describegpt_cmd(&wrk, &base_url);
    cmd.args([
        "--dictionary",
        "--fresh",
        "--format",
        "json",
        "--output",
        "out2.json",
    ]);
    wrk.assert_success(&mut cmd);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert_eq!(mock_dictionary_label_a(&wrk, "out2.json"), "Second A");

    // ... so a normal run replays the fresh answer, not the first one
    *answer.lock().unwrap() = mock_dictionary_answer("Third");
    let mut cmd = mock_describegpt_cmd(&wrk, &base_url);
    cmd.args(["--dictionary", "--format", "json", "--output", "out3.json"]);
    wrk.assert_success(&mut cmd);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert_eq!(mock_dictionary_label_a(&wrk, "out3.json"), "Second A");
}

#[test]
#[serial]
fn describegpt_json_rerun_replays_every_phase_from_the_cache() {
    use std::sync::atomic::Ordering;
    let wrk = Workdir::new("describegpt_cache_all_phases");
    wrk.create_from_string("in.csv", "a,b\n1,x\n2,y\n");
    let (base_url, answer, calls) = start_llm_mock();
    *answer.lock().unwrap() = mock_dictionary_answer("Same");

    for out in ["out1.json", "out2.json"] {
        let mut cmd = mock_describegpt_cmd(&wrk, &base_url);
        cmd.args([
            "--dictionary",
            "--description",
            "--format",
            "json",
            "--output",
            out,
        ]);
        wrk.assert_success(&mut cmd);
    }
    // two phases asked once each; the identical second run is served from the cache
    // (the Description key fingerprints the dictionary, which must not carry the
    // per-run attribution timestamp)
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[test]
#[serial]
fn describegpt_forget_removes_the_cached_dictionary_answer() {
    use std::sync::atomic::Ordering;
    let wrk = Workdir::new("describegpt_forget_dictionary");
    wrk.create_from_string("in.csv", "a,b\n1,x\n2,y\n");
    let (base_url, answer, calls) = start_llm_mock();
    *answer.lock().unwrap() = mock_dictionary_answer("First");

    let mut cmd = mock_describegpt_cmd(&wrk, &base_url);
    cmd.args(["--dictionary", "--format", "json", "--output", "out1.json"]);
    wrk.assert_success(&mut cmd);
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    let mut cmd = mock_describegpt_cmd(&wrk, &base_url);
    cmd.args(["--dictionary", "--forget"]);
    let got = wrk.output_stderr(&mut cmd);
    assert!(
        got.contains("Removed the cached Dictionary answer"),
        "{got}"
    );
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "--forget must not call the LLM"
    );

    *answer.lock().unwrap() = mock_dictionary_answer("Second");
    let mut cmd = mock_describegpt_cmd(&wrk, &base_url);
    cmd.args(["--dictionary", "--format", "json", "--output", "out2.json"]);
    wrk.assert_success(&mut cmd);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert_eq!(mock_dictionary_label_a(&wrk, "out2.json"), "Second A");
}

// `--forget` with no phase selected forgets every phase, as USAGE says; it
// must not be rejected as "No inference options specified." (27.0.1 accepted
// it; moving --forget after language resolution in #4971 put it behind that
// check).
#[test]
#[serial]
fn describegpt_forget_without_a_phase_forgets_every_phase() {
    use std::sync::atomic::Ordering;
    let wrk = Workdir::new("describegpt_forget_bare");
    wrk.create_from_string("in.csv", "a,b\n1,x\n2,y\n");
    let (base_url, answer, calls) = start_llm_mock();
    *answer.lock().unwrap() = mock_dictionary_answer("First");

    let mut cmd = mock_describegpt_cmd(&wrk, &base_url);
    cmd.args(["--dictionary", "--format", "json", "--output", "out1.json"]);
    wrk.assert_success(&mut cmd);

    let mut cmd = mock_describegpt_cmd(&wrk, &base_url);
    cmd.arg("--forget");
    let out = wrk.output(&mut cmd);
    let got = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{got}");
    assert!(
        got.contains("Removed the cached Dictionary answer"),
        "{got}"
    );
    // every phase is reported, not only the one that was cached
    assert!(got.contains("No cached Description answer found"), "{got}");
    assert!(got.contains("No cached Tags answer found"), "{got}");
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "--forget must not call the LLM"
    );
}

/// describegpt over the mock with an explicit `--model`, for the `--forget` model lookup.
fn mock_describegpt_cmd_with_model(
    wrk: &Workdir,
    base_url: &str,
    model: &str,
) -> std::process::Command {
    let mut cmd = wrk.command("describegpt");
    cmd.env("QSV_TIMEOUT", "0")
        .env("QSV_LLM_APIKEY", "mock")
        .env_remove("QSV_LLM_BASE_URL")
        .env_remove("QSV_LLM_MODEL")
        .arg("in.csv")
        .args(["--base-url", base_url, "--model", model])
        .args(["--disk-cache-dir", &wrk.path("cache").to_string_lossy()]);
    cmd
}

// A run resolves a short --model to the endpoint's full id ("model" -> "mock-model") and
// keys its cache by that, so --forget must resolve it too.
#[test]
#[serial]
fn describegpt_forget_resolves_a_short_model_name() {
    use std::sync::atomic::Ordering;
    let wrk = Workdir::new("describegpt_forget_short_model");
    wrk.create_from_string("in.csv", "a,b\n1,x\n2,y\n");
    let (base_url, answer, calls) = start_llm_mock();
    *answer.lock().unwrap() = mock_dictionary_answer("First");

    let mut cmd = mock_describegpt_cmd_with_model(&wrk, &base_url, "model");
    cmd.args(["--dictionary", "--format", "json", "--output", "out1.json"]);
    wrk.assert_success(&mut cmd);
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    let mut cmd = mock_describegpt_cmd_with_model(&wrk, &base_url, "model");
    cmd.args(["--dictionary", "--forget"]);
    let got = wrk.output_stderr(&mut cmd);
    assert!(
        got.contains("Removed the cached Dictionary answer"),
        "{got}"
    );
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "--forget must not call the LLM"
    );
}

// An unreachable endpoint must not stop --forget: the name is used as given, with a note.
#[test]
#[serial]
fn describegpt_forget_uses_the_model_as_given_when_the_api_is_unreachable() {
    let wrk = Workdir::new("describegpt_forget_offline_model");
    wrk.create_from_string("in.csv", "a,b\n1,x\n2,y\n");
    let dead = "http://127.0.0.1:9/v1"; // DevSkim: ignore DS137138,DS162092
    let mut cmd = mock_describegpt_cmd_with_model(&wrk, dead, "model");
    cmd.env_remove("QSV_LLM_APIKEY")
        .args(["--dictionary", "--forget"]);
    let got = wrk.output_stderr(&mut cmd);
    assert!(
        got.contains("--forget: could not look up the model `model`"),
        "{got}"
    );
    assert!(got.contains("No cached Dictionary answer found"), "{got}");
}

/// A `/models`-only server recording each request's `Authorization` header ("" when absent).
fn start_models_auth_recorder() -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
        sync::{Arc, Mutex},
    };

    let listener = TcpListener::bind("127.0.0.1:0").unwrap(); // DevSkim: ignore DS137138,DS162092
    let base_url = format!("http://{}/v1", listener.local_addr().unwrap()); // DevSkim: ignore DS137138,DS162092
    let seen = Arc::new(Mutex::new(Vec::new()));
    let seen_srv = Arc::clone(&seen);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut auth = String::new();
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() || line.trim().is_empty() {
                    break;
                }
                if let Some(v) = line.to_ascii_lowercase().strip_prefix("authorization:") {
                    auth = v.trim().to_string();
                }
            }
            seen_srv.lock().unwrap().push(auth);
            let payload = serde_json::json!({ "data": [{ "id": "mock-model" }] }).to_string();
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: \
                 {}\r\nConnection: close\r\n\r\n{payload}",
                payload.len()
            );
        }
    });
    (base_url, seen)
}

// roborev 6201: `--api-key NONE` means no key, even when QSV_LLM_APIKEY holds one — the
// --forget model lookup must not send the environment's credential to this endpoint.
#[test]
#[serial]
fn describegpt_forget_model_lookup_honors_api_key_none() {
    let wrk = Workdir::new("describegpt_forget_api_key_none");
    wrk.create_from_string("in.csv", "a,b\n1,x\n2,y\n");
    let (base_url, seen) = start_models_auth_recorder();

    for (api_key, expected) in [
        (Some("NONE"), ""),
        (Some("cli-key"), "bearer cli-key"),
        (None, "bearer env-secret"),
    ] {
        seen.lock().unwrap().clear();
        let mut cmd = mock_describegpt_cmd_with_model(&wrk, &base_url, "model");
        cmd.env("QSV_LLM_APIKEY", "env-secret")
            .args(["--dictionary", "--forget"]);
        if let Some(k) = api_key {
            cmd.args(["--api-key", k]);
        }
        let got = wrk.output_stderr(&mut cmd);
        let auths = seen.lock().unwrap().clone();
        assert_eq!(auths, [expected], "--api-key {api_key:?}: {got}");
    }
}

#[test]
#[serial]
fn describegpt_forget_finds_a_description_cached_under_its_dictionary() {
    use std::sync::atomic::Ordering;
    let wrk = Workdir::new("describegpt_forget_description");
    wrk.create_from_string("in.csv", "a,b\n1,x\n2,y\n");
    let (base_url, answer, calls) = start_llm_mock();
    *answer.lock().unwrap() = mock_dictionary_answer("Same");

    for out in ["out1.json", "out2.json"] {
        let mut cmd = mock_describegpt_cmd(&wrk, &base_url);
        cmd.args([
            "--dictionary",
            "--description",
            "--format",
            "json",
            "--output",
            out,
        ]);
        wrk.assert_success(&mut cmd);
    }
    assert_eq!(calls.load(Ordering::SeqCst), 2);

    // only the Description: its key includes the dictionary, rebuilt from the cache
    let mut cmd = mock_describegpt_cmd(&wrk, &base_url);
    cmd.args(["--description", "--forget"]);
    let got = wrk.output_stderr(&mut cmd);
    assert!(
        got.contains("Removed the cached Description answer"),
        "{got}"
    );
    assert!(
        !got.contains("Removed the cached Dictionary answer"),
        "{got}"
    );

    // the Description is asked again; the Dictionary is still served from the cache
    let mut cmd = mock_describegpt_cmd(&wrk, &base_url);
    cmd.args([
        "--dictionary",
        "--description",
        "--format",
        "json",
        "--output",
        "out3.json",
    ]);
    wrk.assert_success(&mut cmd);
    assert_eq!(calls.load(Ordering::SeqCst), 3);
}

#[test]
#[serial]
fn describegpt_forget_reports_when_nothing_is_cached_and_needs_no_api_key() {
    let wrk = Workdir::new("describegpt_forget_nothing");
    wrk.create_from_string("in.csv", "a,b\n1,x\n2,y\n");
    let (base_url, _answer, _calls) = start_llm_mock();

    let mut cmd = mock_describegpt_cmd(&wrk, &base_url);
    cmd.env_remove("QSV_LLM_APIKEY")
        .args(["--dictionary", "--forget"]);
    let got = wrk.output_stderr(&mut cmd);
    assert!(got.contains("No cached Dictionary answer found"), "{got}");
    assert!(!got.contains("Removed"), "{got}");
}

#[test]
#[serial]
fn describegpt_forget_finds_a_description_cached_without_a_dictionary() {
    use std::sync::atomic::Ordering;
    let wrk = Workdir::new("describegpt_forget_description_alone");
    wrk.create_from_string("in.csv", "a,b\n1,x\n2,y\n");
    let (base_url, answer, calls) = start_llm_mock();
    *answer.lock().unwrap() = "A small table of two columns.".to_string();

    // --description alone runs no dictionary phase, so its key carries no dictionary
    let mut cmd = mock_describegpt_cmd(&wrk, &base_url);
    cmd.args(["--description", "--format", "json", "--output", "out1.json"]);
    wrk.assert_success(&mut cmd);
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    let mut cmd = mock_describegpt_cmd(&wrk, &base_url);
    cmd.args(["--description", "--forget"]);
    let got = wrk.output_stderr(&mut cmd);
    assert!(
        got.contains("Removed the cached Description answer"),
        "{got}"
    );

    let mut cmd = mock_describegpt_cmd(&wrk, &base_url);
    cmd.args(["--description", "--format", "json", "--output", "out2.json"]);
    wrk.assert_success(&mut cmd);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[test]
#[serial]
fn describegpt_prompt_rerun_is_served_from_the_cache() {
    use std::sync::atomic::Ordering;
    let wrk = Workdir::new("describegpt_cache_prompt");
    wrk.create_from_string("in.csv", "a,b\n1,x\n2,y\n");
    let (base_url, answer, calls) = start_llm_mock();
    *answer.lock().unwrap() = mock_dictionary_answer("Same");

    for out in ["out1.md", "out2.md"] {
        let mut cmd = mock_describegpt_cmd(&wrk, &base_url);
        cmd.args(["--prompt", "How many rows are there?", "--output", out]);
        wrk.assert_success(&mut cmd);
    }
    // the dictionary (for context) and the prompt, once each: the Prompt key includes the
    // dictionary, which must not carry the per-run attribution timestamp
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[test]
#[serial]
fn describegpt_forget_removes_every_selected_phase() {
    use std::sync::atomic::Ordering;
    let wrk = Workdir::new("describegpt_forget_phases");
    wrk.create_from_string("in.csv", "a,b\n1,x\n2,y\n");
    let (base_url, answer, calls) = start_llm_mock();
    *answer.lock().unwrap() = mock_dictionary_answer("Same");

    let mut cmd = mock_describegpt_cmd(&wrk, &base_url);
    cmd.args([
        "--dictionary",
        "--description",
        "--format",
        "json",
        "--output",
        "out1.json",
    ]);
    wrk.assert_success(&mut cmd);
    assert_eq!(calls.load(Ordering::SeqCst), 2);

    // both phases, not just the first flag given
    let mut cmd = mock_describegpt_cmd(&wrk, &base_url);
    cmd.args(["--dictionary", "--description", "--forget"]);
    let got = wrk.output_stderr(&mut cmd);
    assert!(
        got.contains("Removed the cached Dictionary answer"),
        "{got}"
    );
    assert!(
        got.contains("Removed the cached Description answer"),
        "{got}"
    );

    let mut cmd = mock_describegpt_cmd(&wrk, &base_url);
    cmd.args([
        "--dictionary",
        "--description",
        "--format",
        "json",
        "--output",
        "out2.json",
    ]);
    wrk.assert_success(&mut cmd);
    assert_eq!(calls.load(Ordering::SeqCst), 4);
}

#[test]
#[serial]
fn describegpt_forget_finds_a_description_cached_under_a_two_pass_dictionary() {
    use std::sync::atomic::Ordering;
    let wrk = Workdir::new("describegpt_forget_two_pass");
    wrk.create_from_string("in.csv", "a,b\n1,x\n2,y\n");
    let (base_url, answer, calls) = start_llm_mock();
    // first pass, refine pass, description: the refine answer differs from the first pass,
    // so the description is keyed on the MERGED dictionary, which --forget must rebuild
    *answer.lock().unwrap() = format!(
        "{}\x1e{}\x1eA small table.",
        mock_dictionary_answer("First"),
        mock_dictionary_answer("Refined")
    );
    let two_pass = [
        "--dictionary",
        "--two-pass",
        "--description",
        "--format",
        "json",
    ];

    let mut cmd = mock_describegpt_cmd(&wrk, &base_url);
    cmd.args(two_pass).args(["--output", "out1.json"]);
    wrk.assert_success(&mut cmd);
    assert_eq!(calls.load(Ordering::SeqCst), 3);
    assert_eq!(mock_dictionary_label_a(&wrk, "out1.json"), "Refined A");

    let mut cmd = mock_describegpt_cmd(&wrk, &base_url);
    cmd.args(["--description", "--two-pass", "--forget"]);
    let got = wrk.output_stderr(&mut cmd);
    assert!(
        got.contains("Removed the cached Description answer"),
        "{got}"
    );

    // both dictionary passes still served from the cache; only the description is asked
    let mut cmd = mock_describegpt_cmd(&wrk, &base_url);
    cmd.args(two_pass).args(["--output", "out2.json"]);
    wrk.assert_success(&mut cmd);
    assert_eq!(calls.load(Ordering::SeqCst), 4);
}

#[test]
#[serial]
fn describegpt_forget_removes_a_prompt_answer_and_keeps_its_dictionary() {
    use std::sync::atomic::Ordering;
    let wrk = Workdir::new("describegpt_forget_prompt");
    wrk.create_from_string("in.csv", "a,b\n1,x\n2,y\n");
    let (base_url, answer, calls) = start_llm_mock();
    *answer.lock().unwrap() = mock_dictionary_answer("Same");
    let prompt = ["--prompt", "How many rows are there?"];

    let mut cmd = mock_describegpt_cmd(&wrk, &base_url);
    cmd.args(prompt).args(["--output", "out1.md"]);
    wrk.assert_success(&mut cmd);
    assert_eq!(calls.load(Ordering::SeqCst), 2);

    let mut cmd = mock_describegpt_cmd(&wrk, &base_url);
    cmd.args(prompt).arg("--forget");
    let got = wrk.output_stderr(&mut cmd);
    assert!(got.contains("Removed the cached Prompt answer"), "{got}");
    assert!(
        !got.contains("Removed the cached Dictionary answer"),
        "{got}"
    );

    let mut cmd = mock_describegpt_cmd(&wrk, &base_url);
    cmd.args(prompt).args(["--output", "out2.md"]);
    wrk.assert_success(&mut cmd);
    assert_eq!(calls.load(Ordering::SeqCst), 3);
}

/// With QSV_TOGGLE_HEADERS, the only record is data, not a header.
#[test]
fn describegpt_accepts_one_headerless_record() {
    let wrk = Workdir::new("describegpt_one_headerless_record");
    wrk.create_from_string("in.csv", "1,x\n");
    let mut cmd = wrk.command("describegpt");
    set_describegpt_testing_envvars(&mut cmd);
    cmd.env("QSV_TOGGLE_HEADERS", "1").arg("in.csv").args([
        "--description",
        "--prepare-context",
        "--no-cache",
    ]);
    wrk.assert_success(&mut cmd);
}

/// A file stem that only parses quoted: a valid query runs without an LLM repair, and a repaired
/// query that quotes the table name runs too.
#[test]
#[serial]
#[cfg(feature = "polars")]
fn describegpt_sql_results_with_a_file_name_that_needs_quoting() {
    use std::sync::atomic::Ordering;
    let wrk = Workdir::new("describegpt_sql_quoted_stem");
    wrk.create_from_string("boston311-100.csv", "a,b\n1,x\n2,from boston311-100\n");
    let query = |select: &str, table: &str| {
        format!("```sql\n{select} SUM(a) AS n\nFROM {table}\nWHERE a > 0\n```")
    };
    let good = query("SELECT", "{INPUT_TABLE_NAME}");
    let quoted = query("SELECT", "\"{INPUT_TABLE_NAME}\"");
    let bad = query("PICK", "{INPUT_TABLE_NAME}");
    let repaired = query("SELECT", "\"boston311-100\"");

    // `from boston311-100` in a literal isn't the table
    let literal = good.replace("a > 0", "b <> 'from boston311-100'");
    let defaults = ["--score-max-retries", "3"];
    let retry_all = ["--score-max-retries", "2", "--score-threshold", "101"];

    // the first call is for the dictionary
    let mut cases = vec![
        (vec![&good], &defaults[..], 2, 3),
        (vec![&literal], &defaults, 2, 1),
        (vec![&quoted], &defaults, 2, 3),
        (vec![&quoted], &["--no-score-sql"], 2, 3),
    ];
    // qsvdp has no scoresql, so it doesn't ask for repairs
    if cfg!(feature = "feature_capable") {
        cases.push((vec![&bad, &repaired], &defaults, 3, 3));
        // the repair that scored is run, although the refinement after it is invalid
        cases.push((vec![&bad, &repaired, &bad], &retry_all, 4, 3));
    }
    for (answers, score_args, expected_calls, expected_sum) in cases {
        let (base_url, answer, calls) = start_llm_mock();
        let answers: Vec<&str> = answers.into_iter().map(String::as_str).collect();
        *answer.lock().unwrap() = format!(
            "{}\x1e{}",
            mock_dictionary_answer("Same"),
            answers.join("\x1e")
        );

        let mut cmd = wrk.command("describegpt");
        cmd.env("QSV_TIMEOUT", "0")
            .env("QSV_LLM_APIKEY", "mock")
            .env_remove("QSV_LLM_BASE_URL")
            .env_remove("QSV_LLM_MODEL")
            .env_remove("QSV_DUCKDB_PATH")
            .arg("boston311-100.csv")
            .args(["--base-url", &base_url, "--model", "mock-model"])
            .args(["--prompt", "What is the sum of a?"])
            .args(["--sql-results", "results.csv", "--no-cache"])
            .args(score_args);
        wrk.assert_success(&mut cmd);

        assert_eq!(calls.load(Ordering::SeqCst), expected_calls);
        assert_eq!(
            wrk.read_to_string("results.csv").unwrap().trim_end(),
            format!("n\n{expected_sum}")
        );
        std::fs::remove_file(wrk.path("results.csv")).unwrap();
    }
}

/// `DuckDB` mode has to run the query that was scored, whichever way the LLM names the input, and
/// not bypass the filter of a CTE that is named after the file.
#[cfg(all(feature = "polars", feature = "feature_capable"))]
#[test]
fn describegpt_duckdb_runs_the_sql_that_was_scored() {
    use std::sync::atomic::Ordering;
    let duckdb_name = format!("duckdb{}", std::env::consts::EXE_SUFFIX);
    let Some(duckdb) = std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|dir| dir.join(&duckdb_name))
            .find(|path| path.is_file())
    }) else {
        eprintln!("Skipping: duckdb not found in PATH");
        return;
    };

    let wrk = Workdir::new("describegpt_duckdb_runs_scored_sql");
    for file in ["data.csv", "nyc-311.csv"] {
        wrk.create_from_string(file, "a,b\n1,x\n2,y\n3,z\n");
    }
    let filtered = |cte: &str, table: &str| {
        format!("WITH {cte} AS (SELECT a FROM {table} WHERE a > 1)\nSELECT SUM(a) AS n FROM {cte}")
    };
    let read_csv = "read_csv_auto({INPUT_TABLE_NAME})";
    let both = format!(
        "WITH data AS (SELECT a FROM main.\"data\" WHERE a > 1)\nSELECT COUNT(*) AS n, (SELECT \
         COUNT(*) FROM {read_csv}) AS total FROM data"
    );

    for (file, sql, expected) in [
        ("data.csv", filtered("data", "\"data\""), "n\n5"),
        ("data.csv", filtered("data", "data"), "n\n5"),
        ("data.csv", filtered("data", "main.\"data\""), "n\n5"),
        ("data.csv", filtered("data", read_csv), "n\n5"),
        ("data.csv", filtered("filtered", "\"data\""), "n\n5"),
        // the CTE and the whole file
        ("data.csv", both, "n,total\n2,3"),
        (
            "data.csv",
            "SELECT SUM(a) AS n\nFROM _t_1".to_string(),
            "n\n6",
        ),
        (
            "data.csv",
            "SELECT SUM({INPUT_TABLE_NAME}.a) AS n\nFROM {INPUT_TABLE_NAME}".to_string(),
            "n\n6",
        ),
        (
            "nyc-311.csv",
            "SELECT SUM(nyc-311.a) AS n\nFROM nyc-311".to_string(),
            "n\n6",
        ),
    ] {
        // as the first answer, and as the repair of an invalid one
        for first in ["", "```sql\nPICK 1\nFROM {INPUT_TABLE_NAME}\n```\x1e"] {
            let (base_url, answer, calls) = start_llm_mock();
            *answer.lock().unwrap() = format!(
                "{}\x1e{first}```sql\n{sql}\n```",
                mock_dictionary_answer("Same")
            );

            let mut cmd = wrk.command("describegpt");
            cmd.env("QSV_TIMEOUT", "0")
                .env("QSV_LLM_APIKEY", "mock")
                .env("QSV_DUCKDB_PATH", &duckdb)
                .env_remove("QSV_LLM_BASE_URL")
                .env_remove("QSV_LLM_MODEL")
                .arg(file)
                .args(["--base-url", &base_url, "--model", "mock-model"])
                .args(["--prompt", "What is the sum of a?"])
                .args(["--sql-results", "results.csv", "--no-cache"]);
            wrk.assert_success(&mut cmd);

            let expected_calls = if first.is_empty() { 2 } else { 3 };
            assert_eq!(calls.load(Ordering::SeqCst), expected_calls, "{sql}");
            assert_eq!(
                wrk.read_to_string("results.csv").unwrap().trim_end(),
                expected,
                "{sql}"
            );
            std::fs::remove_file(wrk.path("results.csv")).unwrap();
        }
    }
}

// QSV_STATSCACHE_MODE=none was ignored, so the analysis wrote a stats cache beside the input,
// replacing one that was already there.
#[test]
fn describegpt_statscache_mode_none() {
    let wrk = Workdir::new("describegpt_statscache_mode_none");
    // the index is what lets date sniffing see these late dates
    let mut rows = vec![svec!["id", "when"]];
    for i in 0..5_000 {
        let when = if i < 4_000 {
            String::new()
        } else {
            format!("2024-01-{:02}", i % 28 + 1)
        };
        rows.push(vec![i.to_string(), when]);
    }
    wrk.create_indexed("in.csv", rows);
    let artifacts = [
        "in.stats.csv",
        "in.stats.csv.json",
        "in.stats.csv.data.jsonl",
    ];

    // plain stats, and moarstats, which returns its results through the stats cache
    for addl_cols in [None, Some("moar")] {
        let stats = |mode: &str| -> String {
            let mut cmd = wrk.command("describegpt");
            cmd.env("QSV_STATSCACHE_MODE", mode).args([
                "in.csv",
                "--dictionary",
                "--prepare-context",
                "--no-cache",
            ]);
            if let Some(list) = addl_cols {
                cmd.args(["--addl-cols-list", list]);
            }
            let got: String = wrk.stdout_on_success(&mut cmd);
            let json: serde_json::Value = serde_json::from_str(&got).unwrap();
            json["analysis_results"]["stats"]
                .as_str()
                .unwrap()
                .to_string()
        };

        // no stats cache is left beside the input
        for artifact in artifacts {
            let _ = std::fs::remove_file(wrk.path(artifact));
        }
        let without_cache = stats("none");
        for artifact in artifacts {
            assert!(!wrk.path(artifact).exists(), "{artifact} was created");
        }
        assert!(without_cache.contains("when,Date,"), "{without_cache}");
        assert_eq!(without_cache, stats("auto"));

        // an existing one is neither used nor changed
        for artifact in artifacts {
            std::fs::write(wrk.path(artifact), "not a stats cache").unwrap();
        }
        assert_eq!(without_cache, stats("none"));
        for artifact in artifacts {
            assert_eq!(
                std::fs::read_to_string(wrk.path(artifact)).unwrap(),
                "not a stats cache",
                "{artifact} was changed"
            );
        }
    }
}

// A stale index that can't be rebuilt isn't used, and must not pass for a current one when the
// analysis runs on a link to the input.
#[test]
#[cfg(unix)]
fn describegpt_statscache_mode_none_stale_index() {
    use std::{io::Write, os::unix::fs::PermissionsExt};

    let wrk = Workdir::new("describegpt_statscache_mode_none_stale_index");
    let dir = wrk.path("data");
    std::fs::create_dir(&dir).unwrap();
    let rows: String = (0..1_000).map(|i| format!("{i}\n")).collect();
    wrk.create_from_string("data/in.csv", &format!("id\n{rows}"));
    let mut index_cmd = wrk.command("index");
    index_cmd.arg("data/in.csv");
    wrk.assert_success(&mut index_cmd);

    std::thread::sleep(std::time::Duration::from_millis(50));
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(dir.join("in.csv"))
        .unwrap();
    // many rows, as the last chunk of an indexed read can still pick up a few
    file.write_all("987654\n".repeat(1_000).as_bytes()).unwrap();
    drop(file);
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();

    let mut cmd = wrk.command("describegpt");
    cmd.env("QSV_STATSCACHE_MODE", "none").args([
        "data/in.csv",
        "--dictionary",
        "--prepare-context",
        "--no-cache",
    ]);
    let output = wrk.output(&mut cmd);
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let stats = json["analysis_results"]["stats"].as_str().unwrap();
    // 0 + 1 + ... + 999, and the appended rows
    assert!(
        stats.contains(",988153500,"),
        "appended rows missed: {stats}"
    );
}

// A JSONL input is read with the schema beside it, also when the analysis runs on a link to it.
#[test]
#[cfg(feature = "polars")]
fn describegpt_statscache_mode_none_jsonl_schema() {
    let wrk = Workdir::new("describegpt_statscache_mode_none_jsonl_schema");
    wrk.create_from_string("in.jsonl", "{\"a\":1,\"b\":\"x\"}\n{\"a\":2,\"b\":\"y\"}\n");
    wrk.create_from_string(
        "in.jsonl.pschema.json",
        r#"{"fields":{"a":"Float64","b":"String"},"metadata":null}"#,
    );
    let stats = |mode: &str| -> String {
        let mut cmd = wrk.command("describegpt");
        cmd.env("QSV_STATSCACHE_MODE", mode).args([
            "in.jsonl",
            "--dictionary",
            "--prepare-context",
            "--no-cache",
        ]);
        let got: String = wrk.stdout_on_success(&mut cmd);
        let json: serde_json::Value = serde_json::from_str(&got).unwrap();
        json["analysis_results"]["stats"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let without_cache = stats("none");
    assert!(without_cache.contains("a,Float,"), "{without_cache}");
    assert_eq!(without_cache, stats("auto"));
}
