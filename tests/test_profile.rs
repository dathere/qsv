use serde_json::{Value, json};

use crate::workdir::Workdir;

const DRUF_SPEC: &str = include_str!("resources/profile/dataset-druf.yaml");

/// Drop a 5-row geo CSV into the workdir.
fn seed_geo_csv(wrk: &Workdir) {
    wrk.create(
        "in.csv",
        vec![
            svec!["id", "name", "created_at", "latitude", "longitude", "kind"],
            svec!["1", "Alpha", "2024-01-15", "40.7128", "-74.0060", "store"],
            svec!["2", "Bravo", "2024-02-20", "34.0522", "-118.2437", "store"],
            svec![
                "3",
                "Charlie",
                "2024-03-10",
                "41.8781",
                "-87.6298",
                "office"
            ],
            svec!["4", "Delta", "2024-04-25", "29.7604", "-95.3698", "store"],
            svec!["5", "Echo", "2024-05-30", "33.4484", "-112.0740", "office"],
        ],
    );
}

fn write_spec(wrk: &Workdir, name: &str) -> std::path::PathBuf {
    let path = wrk.path(name);
    std::fs::write(&path, DRUF_SPEC).unwrap();
    path
}

fn read_output(wrk: &Workdir, name: &str) -> Value {
    let raw = std::fs::read_to_string(wrk.path(name)).unwrap();
    serde_json::from_str(&raw).unwrap()
}

/// Strip the only path-dependent field (qsv:sourcePath) from a dcat
/// block so it matches the goldens captured by jq normalization in
/// Stage 2 of the YAML-engine migration.
fn normalize_dcat_for_parity(mut dcat: Value) -> Value {
    fn strip_dist(dist_array: &mut Value) {
        if let Some(arr) = dist_array.as_array_mut() {
            for d in arr {
                if let Some(o) = d.as_object_mut() {
                    o.remove("qsv:sourcePath");
                }
            }
        }
    }
    if let Some(obj) = dcat.as_object_mut() {
        if let Some(d) = obj.get_mut("distribution") {
            strip_dist(d);
        }
        // Catalog mode nests the Dataset under dataset[0].
        if let Some(Value::Array(arr)) = obj.get_mut("dataset") {
            for ds in arr {
                if let Some(ds_obj) = ds.as_object_mut()
                    && let Some(d) = ds_obj.get_mut("distribution")
                {
                    strip_dist(d);
                }
            }
        }
    }
    dcat
}

#[test]
fn dcat_us_v3_golden_parity_dataset() {
    for fix in ["nyc-311-subset", "usda-soil-subset", "wprdc-311-subset"] {
        let wrk = Workdir::new(&format!("parity_dataset_{fix}"));
        let src = format!("tests/resources/profile/golden/{fix}.csv");
        let abs_src = std::env::current_dir().unwrap().join(&src);
        std::fs::copy(&abs_src, wrk.path("in.csv")).expect("copy fixture");
        let ic_src = std::env::current_dir()
            .unwrap()
            .join("tests/resources/profile/dcat-init-context.json");
        std::fs::copy(&ic_src, wrk.path("ic.json")).expect("copy ic");

        let mut cmd = wrk.command("profile");
        cmd.args([
            "in.csv",
            "--profile",
            "dcat-us-v3",
            "--initial-context",
            "ic.json",
            "-o",
            "out.json",
        ]);
        wrk.assert_success(&mut cmd);

        let out = read_output(&wrk, "out.json");
        let actual = normalize_dcat_for_parity(out["projection"].clone());
        let golden_path = format!("tests/resources/profile/golden/{fix}.dataset.expected.json");
        let golden_raw =
            std::fs::read_to_string(std::env::current_dir().unwrap().join(&golden_path))
                .expect("read golden");
        let golden: Value = serde_json::from_str(&golden_raw).expect("parse golden");
        assert_eq!(actual, golden, "dcat-us-v3 dataset parity drift on `{fix}`");
    }
}

#[test]
fn dcat_us_v3_golden_parity_catalog() {
    for fix in ["nyc-311-subset", "usda-soil-subset", "wprdc-311-subset"] {
        let wrk = Workdir::new(&format!("parity_catalog_{fix}"));
        let src = format!("tests/resources/profile/golden/{fix}.csv");
        let abs_src = std::env::current_dir().unwrap().join(&src);
        std::fs::copy(&abs_src, wrk.path("in.csv")).expect("copy fixture");
        let ic_src = std::env::current_dir()
            .unwrap()
            .join("tests/resources/profile/dcat-init-context.json");
        std::fs::copy(&ic_src, wrk.path("ic.json")).expect("copy ic");

        let mut cmd = wrk.command("profile");
        cmd.args([
            "in.csv",
            "--profile",
            "dcat-us-v3",
            "--catalog",
            "--initial-context",
            "ic.json",
            "-o",
            "out.json",
        ]);
        wrk.assert_success(&mut cmd);

        let out = read_output(&wrk, "out.json");
        let actual = normalize_dcat_for_parity(out["projection"].clone());
        let golden_path = format!("tests/resources/profile/golden/{fix}.catalog.expected.json");
        let golden_raw =
            std::fs::read_to_string(std::env::current_dir().unwrap().join(&golden_path))
                .expect("read golden");
        let golden: Value = serde_json::from_str(&golden_raw).expect("parse golden");
        assert_eq!(actual, golden, "dcat-us-v3 catalog parity drift on `{fix}`");
    }
}

// =========================================================================
// DCAT-AP v3 profile smoke tests
// =========================================================================

#[test]
fn dcat_ap_v3_emits_no_dcat_us_extensions() {
    // DCAT-AP intentionally drops dcat-us:* extensions (bureauCode,
    // programCode, accessLevel, purpose, liabilityStatement). The
    // profile must not surface them even when the initial-context
    // would have provided values.
    let wrk = Workdir::new("dcat_ap_v3_no_us_ext");
    let src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/golden/nyc-311-subset.csv");
    std::fs::copy(&src, wrk.path("in.csv")).expect("copy fixture");
    let ic_src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/dcat-init-context.json");
    std::fs::copy(&ic_src, wrk.path("ic.json")).expect("copy ic");

    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--profile",
        "dcat-ap-v3",
        "--initial-context",
        "ic.json",
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    let dcat_keys: Vec<String> = out
        .pointer("/projection")
        .and_then(|v| v.as_object())
        .map_or_default(|o| o.keys().cloned().collect());
    let us_keys: Vec<&String> = dcat_keys
        .iter()
        .filter(|k| k.starts_with("dcat-us:"))
        .collect();
    assert!(
        us_keys.is_empty(),
        "DCAT-AP must not surface dcat-us:* extensions, found: {us_keys:?}",
    );
}

#[test]
fn dcat_ap_v3_distribution_carries_access_url() {
    // DCAT-AP mandates dcat:accessURL on every Distribution.
    let wrk = Workdir::new("dcat_ap_v3_access_url");
    let src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/golden/nyc-311-subset.csv");
    std::fs::copy(&src, wrk.path("in.csv")).expect("copy fixture");
    let ic_src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/dcat-init-context.json");
    std::fs::copy(&ic_src, wrk.path("ic.json")).expect("copy ic");

    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--profile",
        "dcat-ap-v3",
        "--initial-context",
        "ic.json",
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    let access_url = out
        .pointer("/projection/dcat:distribution/0/dcat:accessURL")
        .and_then(|v| v.as_str())
        .expect("dcat:accessURL on Distribution[0]");
    assert!(
        access_url.starts_with("http"),
        "dcat:accessURL must be an absolute IRI, got `{access_url}`",
    );
}

#[test]
fn dcat_ap_v3_conforms_to_targets_spec_url() {
    // dct:conformsTo must point at the DCAT-AP v3 release URL — that's
    // how downstream consumers detect the profile.
    let wrk = Workdir::new("dcat_ap_v3_conforms_to");
    let src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/golden/nyc-311-subset.csv");
    std::fs::copy(&src, wrk.path("in.csv")).expect("copy fixture");

    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "--profile", "dcat-ap-v3", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    let conforms = out
        .pointer("/projection/dct:conformsTo/0/@id")
        .and_then(|v| v.as_str())
        .expect("dct:conformsTo[0].@id");
    assert!(
        conforms.contains("semiceu.github.io/DCAT-AP"),
        "dct:conformsTo target must reference DCAT-AP spec, got `{conforms}`",
    );
}

#[test]
fn dcat_ap_v3_validation_is_disabled_noop() {
    // DCAT-AP ships SHACL, not JSON Schema. --validate with this
    // profile must succeed without producing schema-level violations
    // (in-projection required_level warnings are still allowed).
    let wrk = Workdir::new("dcat_ap_v3_validation_off");
    let src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/golden/nyc-311-subset.csv");
    std::fs::copy(&src, wrk.path("in.csv")).expect("copy fixture");
    let ic_src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/dcat-init-context.json");
    std::fs::copy(&ic_src, wrk.path("ic.json")).expect("copy ic");

    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--profile",
        "dcat-ap-v3",
        "--initial-context",
        "ic.json",
        "--validate",
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    let warnings = out
        .get("projection_warnings")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    // Filter out the "minijinja could not render X" / required-level
    // warnings — those aren't schema validation noise. We just want
    // no schema-validator errors to slip through.
    let schema_warnings: Vec<_> = warnings
        .iter()
        .filter(|w| {
            w.get("field")
                .and_then(|v| v.as_str())
                .is_some_and(|f| f == "dcat_validate")
        })
        .collect();
    assert!(
        schema_warnings.is_empty(),
        "DCAT-AP profile must not invoke JSON Schema validator, got: {schema_warnings:#?}",
    );
}

// =========================================================================
// Geoconnex profile smoke tests
// =========================================================================
// Phase 1 dataset-level projection only (DatasetShape / ProviderShape /
// PublisherShape / DistributionShape from the upstream SHACL). The
// row-per-feature LocationOrientedShape is deferred to a follow-up PR
// that introduces a `for_each_row` projection mode.
//
// Gated behind the `geoconnex` cargo feature — present in qsv (via
// `distrib_features`) and as an opt-in for qsvdp; absent from qsvlite
// / qsvmcp. The test runner picks up these tests only when the
// integration-test crate is built with the feature on.

#[cfg(feature = "geoconnex")]
#[test]
fn geoconnex_emits_schema_dataset_type() {
    // Phase 1 emits a schema.org-rooted Dataset, NOT a Dataset.
    // The SHACL DatasetShape targets schema:Dataset by class, so the
    // top-level @type is what triggers SHACL evaluation downstream.
    let wrk = Workdir::new("geoconnex_dataset_type");
    let src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/golden/nyc-311-subset.csv");
    std::fs::copy(&src, wrk.path("in.csv")).expect("copy fixture");

    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "--profile", "geoconnex", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    assert_eq!(
        out.pointer("/projection/@type").and_then(|v| v.as_str()),
        Some("schema:Dataset"),
        "Geoconnex Dataset @type must be schema:Dataset",
    );
}

#[cfg(feature = "geoconnex")]
#[test]
fn geoconnex_context_declares_schema_org_with_trailing_slash() {
    // pyshacl expands prefixes by literal concatenation, so the
    // schema.org IRI in @context MUST have the trailing slash —
    // `https://schema.org/` exactly. A missing slash would make
    // every schema:* triple un-matchable against the SHACL graph
    // (which uses the same `@prefix schema: <https://schema.org/>`
    // declaration).
    let wrk = Workdir::new("geoconnex_context_trailing_slash");
    let src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/golden/nyc-311-subset.csv");
    std::fs::copy(&src, wrk.path("in.csv")).expect("copy fixture");

    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "--profile", "geoconnex", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    let context = out
        .pointer("/projection/@context")
        .and_then(|v| v.as_object())
        .expect("@context object");
    assert_eq!(
        context.get("schema").and_then(|v| v.as_str()),
        Some("https://schema.org/"),
        "Geoconnex @context.schema must be `https://schema.org/` (trailing slash is load-bearing)",
    );
    // dc: must resolve to dcterms — same IRI DCAT uses for `dct:`
    // (the SHACL Turtle uses the `dc:` prefix shorthand).
    assert_eq!(
        context.get("dc").and_then(|v| v.as_str()),
        Some("http://purl.org/dc/terms/"),
        "Geoconnex @context.dc must be `http://purl.org/dc/terms/`",
    );
}

#[cfg(feature = "geoconnex")]
#[test]
fn geoconnex_provider_is_always_emitted() {
    // SHACL DatasetShape has `sh:property [ sh:path schema:provider;
    // sh:minCount 1 ]` — provider is mandatory. The profile emits an
    // "Unknown" fallback when no publisher/author is available so the
    // SHACL constraint always passes structurally; users supplying
    // their own publisher info via --initial-context override the
    // fallback. ProviderShape itself requires only schema:name
    // (minCount 1), which the fallback satisfies.
    let wrk = Workdir::new("geoconnex_provider_always");
    let src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/golden/nyc-311-subset.csv");
    std::fs::copy(&src, wrk.path("in.csv")).expect("copy fixture");

    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "--profile", "geoconnex", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    let provider = out
        .pointer("/projection/schema:provider")
        .expect("schema:provider must be emitted unconditionally");
    let provider_type = provider
        .pointer("/@type")
        .and_then(|v| v.as_str())
        .expect("provider @type");
    assert_eq!(
        provider_type, "schema:Organization",
        "provider @type must be schema:Organization (one of the SHACL-allowed classes)",
    );
    assert!(
        provider
            .pointer("/schema:name")
            .and_then(|v| v.as_str())
            .is_some_and(|s| !s.is_empty()),
        "provider must carry a non-empty schema:name to satisfy ProviderShape minCount 1",
    );
}

#[cfg(feature = "geoconnex")]
#[test]
fn geoconnex_validation_is_disabled_noop() {
    // Geoconnex ships SHACL upstream, not JSON Schema. --validate
    // with this profile must succeed without producing any
    // dcat_validate-field warnings (the in-process JSON-Schema
    // validator is gated by validation.enabled = false). pyshacl-side
    // findings, if any, surface under `external_validate`; we don't
    // assert on those here because pyshacl may not be installed in CI.
    let wrk = Workdir::new("geoconnex_validation_off");
    let src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/golden/nyc-311-subset.csv");
    std::fs::copy(&src, wrk.path("in.csv")).expect("copy fixture");

    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--profile",
        "geoconnex",
        "--validate",
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    let warnings = out
        .get("projection_warnings")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let schema_warnings: Vec<_> = warnings
        .iter()
        .filter(|w| {
            w.get("field")
                .and_then(|v| v.as_str())
                .is_some_and(|f| f == "dcat_validate")
        })
        .collect();
    assert!(
        schema_warnings.is_empty(),
        "Geoconnex profile must not invoke JSON Schema validator, got: {schema_warnings:#?}",
    );
}

#[cfg(feature = "geoconnex")]
#[test]
fn geoconnex_catalog_uses_schema_org_keys_not_dcat() {
    // Roborev #2531 (Medium): the catalog wrapper used to hard-code
    // `title` and `dataset`, which break the JSON-LD envelope
    // for profiles whose @context doesn't declare those prefixes. The
    // geoconnex profile pins `title_key: schema:name` and
    // `dataset_key: schema:dataset` so the envelope's keys land in the
    // same namespace as everything else under @context. This test locks
    // that wiring in.
    let wrk = Workdir::new("geoconnex_catalog_schema_keys");
    let src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/golden/nyc-311-subset.csv");
    std::fs::copy(&src, wrk.path("in.csv")).expect("copy fixture");

    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--profile",
        "geoconnex",
        "--catalog",
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    let catalog = out
        .pointer("/projection")
        .and_then(|v| v.as_object())
        .expect("catalog envelope object");

    assert_eq!(
        catalog.get("@type").and_then(|v| v.as_str()),
        Some("schema:DataCatalog"),
    );
    assert!(
        catalog.contains_key("schema:name"),
        "catalog title must land at schema:name, got keys: {:?}",
        catalog.keys().collect::<Vec<_>>(),
    );
    assert!(
        catalog.contains_key("schema:dataset"),
        "inner Dataset must land at schema:dataset, got keys: {:?}",
        catalog.keys().collect::<Vec<_>>(),
    );
    // DCAT/DCT keys must NOT leak onto a schema.org-rooted envelope.
    assert!(
        !catalog.contains_key("title"),
        "envelope must not carry title when @context has no dct: prefix",
    );
    assert!(
        !catalog.contains_key("dataset"),
        "envelope must not carry dataset when @context has no dcat: prefix",
    );

    // Inner Dataset still has its own schema:Dataset typing intact.
    assert_eq!(
        out.pointer("/projection/schema:dataset/0/@type")
            .and_then(|v| v.as_str()),
        Some("schema:Dataset"),
    );
}

#[cfg(feature = "geoconnex")]
#[test]
fn geoconnex_publisher_falls_through_empty_maintainer_to_publisher() {
    // Roborev #2535 (Low): the schema:publisher template uses `or`
    // (not `| default`) so a CKAN package with maintainer="" (defined
    // but empty — common when only `publisher` is populated) falls
    // through to pkg.publisher rather than dropping the publisher
    // block entirely. Regression-guards the #2531 Low fix.
    let wrk = Workdir::new("geoconnex_publisher_falls_through");
    let src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/golden/nyc-311-subset.csv");
    std::fs::copy(&src, wrk.path("in.csv")).expect("copy fixture");

    let ic = serde_json::json!({
        "package": {
            "maintainer": "",
            "publisher": "Agency",
            "maintainer_email": "contact@agency.gov"
        }
    });
    std::fs::write(
        wrk.path("ic.json"),
        serde_json::to_string_pretty(&ic).unwrap(),
    )
    .expect("write initial-context");

    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--profile",
        "geoconnex",
        "--initial-context",
        "ic.json",
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    let publisher_name = out
        .pointer("/projection/schema:publisher/schema:name")
        .and_then(|v| v.as_str())
        .expect(
            "schema:publisher must be emitted when maintainer is blank but publisher + email are \
             set",
        );
    assert_eq!(
        publisher_name, "Agency",
        "blank maintainer must fall through to pkg.publisher, got `{publisher_name}`",
    );
    // Sanity: the email side of the AND-guard also wired through.
    assert_eq!(
        out.pointer("/projection/schema:publisher/schema:email")
            .and_then(|v| v.as_str()),
        Some("contact@agency.gov"),
    );
}

// =========================================================================
// Croissant 1.0 profile smoke tests
// =========================================================================

#[test]
fn croissant_uses_schema_org_context_and_sc_dataset_type() {
    let wrk = Workdir::new("croissant_schema_org");
    let src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/golden/nyc-311-subset.csv");
    std::fs::copy(&src, wrk.path("in.csv")).expect("copy fixture");

    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "--profile", "croissant", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    assert_eq!(
        out.pointer("/projection/@type").and_then(|v| v.as_str()),
        Some("sc:Dataset"),
        "Croissant Dataset @type must be sc:Dataset",
    );
    let context = out
        .pointer("/projection/@context")
        .and_then(|v| v.as_object())
        .expect("@context object");
    assert_eq!(
        context.get("@vocab").and_then(|v| v.as_str()),
        Some("https://schema.org/"),
        "Croissant @context.@vocab must be schema.org",
    );
    // Final Croissant 1.1 canonical context terms (spec Appendix 1 +
    // mlcroissant 1.1.1's 1.1 context) must be aliased to the cr: vocabulary.
    for term in [
        "annotation",
        "arrayShape",
        "citeAs",
        "containedIn",
        "excludes",
        "isArray",
        "readLines",
        "sdVersion",
        "unArchive",
        "value",
    ] {
        assert_eq!(
            context.get(term).and_then(|v| v.as_str()),
            Some(format!("cr:{term}").as_str()),
            "Croissant 1.1 @context must map `{term}` to cr:{term}",
        );
    }
}

#[test]
fn croissant_conforms_to_targets_mlcommons_spec() {
    let wrk = Workdir::new("croissant_conforms_to");
    let src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/golden/nyc-311-subset.csv");
    std::fs::copy(&src, wrk.path("in.csv")).expect("copy fixture");

    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "--profile", "croissant", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    let conforms = out
        .pointer("/projection/conformsTo")
        .and_then(|v| v.as_str())
        .expect("conformsTo");
    assert!(
        conforms.contains("mlcommons.org/croissant"),
        "conformsTo must reference Croissant spec, got `{conforms}`",
    );
}

#[test]
fn croissant_emits_recordset_with_one_field_per_csv_column() {
    let wrk = Workdir::new("croissant_recordset");
    let src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/golden/nyc-311-subset.csv");
    std::fs::copy(&src, wrk.path("in.csv")).expect("copy fixture");

    // --croissant-frequency opts the value-frequency RecordSets in
    // (off by default); the schema RecordSet + stat annotations are always
    // emitted regardless.
    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--profile",
        "croissant",
        "--croissant-frequency",
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    let record_sets = out
        .pointer("/projection/recordSet")
        .and_then(|v| v.as_array())
        .expect("recordSet array");

    // The first RecordSet is the schema RecordSet (one cr:Field per
    // column); the rest are per-column value-frequency RecordSets.
    let main = &record_sets[0];
    assert_eq!(main.get("@id").and_then(|v| v.as_str()), Some("main-table"));
    assert_eq!(
        main.get("@type").and_then(|v| v.as_str()),
        Some("cr:RecordSet")
    );

    // RecordSet-level count annotation (Wikidata Cardinality term).
    let count_ann = main
        .pointer("/annotation/0")
        .expect("main-table count annotation");
    assert_eq!(
        count_ann.get("dataType").and_then(|v| v.as_str()),
        Some("http://www.wikidata.org/entity/Q4049983"), /* DevSkim: ignore DS137138 — Wikidata
                                                          * IRI assertion, not a fetched
                                                          * endpoint */
    );
    assert!(
        count_ann
            .get("value")
            .and_then(serde_json::Value::as_u64)
            .is_some(),
        "count annotation must carry a numeric row count",
    );

    let fields = main
        .get("field")
        .and_then(|v| v.as_array())
        .expect("recordSet[0].field array");
    // nyc-311-subset.csv has 10 columns.
    assert_eq!(fields.len(), 10, "must emit one cr:Field per CSV column");
    // All fields are cr:Field with a schema.org dataType and a
    // descriptive-statistics annotation array (min/max/mean/...).
    for f in fields {
        assert_eq!(
            f.get("@type").and_then(|v| v.as_str()),
            Some("cr:Field"),
            "every field entry must be cr:Field",
        );
        let dtype = f
            .get("dataType")
            .and_then(|v| v.as_str())
            .expect("field.dataType");
        assert!(
            dtype.starts_with("sc:"),
            "dataType must use schema.org vocab, got `{dtype}`",
        );
        let annotations = f
            .get("annotation")
            .and_then(|v| v.as_array())
            .expect("field.annotation array");
        // Every column has at least min + max stats from the schema pass.
        assert!(
            !annotations.is_empty(),
            "each field must carry descriptive-statistics annotations",
        );
        for ann in annotations {
            assert!(
                ann.get("@id").is_some()
                    && ann.get("value").is_some()
                    && ann.get("dataType").is_some(),
                "each stat annotation needs @id, value and dataType",
            );
        }
    }

    // Per-column value-frequency RecordSets follow the schema RecordSet.
    let freq_sets: Vec<&serde_json::Value> = record_sets
        .iter()
        .filter(|rs| {
            rs.get("@id")
                .and_then(|v| v.as_str())
                .is_some_and(|id| id.ends_with("-frequency"))
        })
        .collect();
    assert!(
        !freq_sets.is_empty(),
        "must emit per-column value-frequency RecordSets",
    );
    let fs = freq_sets[0];
    assert_eq!(
        fs.get("@type").and_then(|v| v.as_str()),
        Some("cr:RecordSet")
    );
    let fnames: Vec<&str> = fs
        .get("field")
        .and_then(|v| v.as_array())
        .expect("frequency field array")
        .iter()
        .filter_map(|f| f.get("name").and_then(|v| v.as_str()))
        .collect();
    assert_eq!(fnames, vec!["value", "count", "percentage"]);
    let data = fs
        .get("data")
        .and_then(|v| v.as_array())
        .expect("frequency data array");
    assert!(
        !data.is_empty(),
        "frequency RecordSet must carry inline data rows"
    );
}

#[test]
fn croissant_frequency_off_by_default_extended_stats_on_fresh_run() {
    // Without --croissant-frequency, no value-frequency RecordSets are
    // emitted (only the schema RecordSet). And on a fresh run (no
    // pre-built --everything stats cache), the extended descriptive
    // statistics — median, quartiles and mode — still surface, because
    // `profile` uses the ProfileSchema stats mode (Schema + quartiles +
    // mode).
    let wrk = Workdir::new("croissant_freq_default");
    let src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/golden/nyc-311-subset.csv");
    std::fs::copy(&src, wrk.path("in.csv")).expect("copy fixture");

    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "--profile", "croissant", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    let record_sets = out
        .pointer("/projection/recordSet")
        .and_then(|v| v.as_array())
        .expect("recordSet array");
    // No frequency RecordSets by default.
    assert!(
        record_sets.iter().all(|rs| !rs
            .get("@id")
            .and_then(|v| v.as_str())
            .is_some_and(|id| id.ends_with("-frequency"))),
        "frequency RecordSets must be opt-in via --croissant-frequency",
    );

    // At least one numeric column must carry the extended stats. Collect
    // every termCode seen across all fields' annotations.
    let mut term_codes: std::collections::HashSet<String> = std::collections::HashSet::new();
    for f in record_sets[0]
        .get("field")
        .and_then(|v| v.as_array())
        .expect("field array")
    {
        if let Some(anns) = f.get("annotation").and_then(|v| v.as_array()) {
            for a in anns {
                if let Some(tc) = a.pointer("/dataType/termCode").and_then(|v| v.as_str()) {
                    term_codes.insert(tc.to_string());
                }
            }
        }
    }
    for expected in ["Median", "FirstQuartile", "ThirdQuartile", "Mode"] {
        assert!(
            term_codes.contains(expected),
            "extended stat `{expected}` must surface on a fresh run; saw {term_codes:?}",
        );
    }
}

#[test]
fn croissant_annotations_are_typed_cr_field() {
    // Croissant 1.1 "Annotating Data": annotations are cr:Field nodes.
    // mlcroissant 1.1.1 rejects an untyped annotation with
    // `"<unknown node>" should have an attribute "@type": ".../Field"`.
    let wrk = Workdir::new("croissant_annotations_typed");
    let src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/golden/nyc-311-subset.csv");
    std::fs::copy(&src, wrk.path("in.csv")).expect("copy fixture");

    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "--profile", "croissant", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    let record_set = out
        .pointer("/projection/recordSet/0")
        .expect("schema RecordSet");
    let mut annotations: Vec<&serde_json::Value> = record_set
        .get("annotation")
        .and_then(|v| v.as_array())
        .expect("RecordSet annotation array")
        .iter()
        .collect();
    for f in record_set
        .get("field")
        .and_then(|v| v.as_array())
        .expect("field array")
    {
        if let Some(anns) = f.get("annotation").and_then(|v| v.as_array()) {
            annotations.extend(anns);
        }
    }
    assert!(
        annotations.len() > 1,
        "expected field-level stat annotations"
    );
    for a in annotations {
        assert_eq!(
            a.get("@type").and_then(|v| v.as_str()),
            Some("cr:Field"),
            "every Croissant annotation must be typed cr:Field, got {a}",
        );
    }
}

// Primes the cache with `qsv schema`, which is only built into feature_capable
// binaries (qsv) — not qsvdp, which enables `profile` but not `schema`.
#[cfg(feature = "feature_capable")]
#[test]
fn croissant_extended_stats_survive_lean_stats_cache_reuse() {
    // Regression for the mode-aware cache-reuse fix: `qsv schema` writes a
    // lean stats cache (StatsMode::Schema — no quartiles/mode). A
    // subsequent `qsv profile` (no --force) must NOT silently reuse that
    // lean cache and drop the extended-stat annotations; the ProfileSchema
    // mode detects the cache is insufficient and regenerates with
    // quartiles + mode.
    let wrk = Workdir::new("croissant_lean_cache");
    let src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/golden/nyc-311-subset.csv");
    std::fs::copy(&src, wrk.path("in.csv")).expect("copy fixture");

    // 1. Prime a lean cache via `qsv schema`.
    let mut schema_cmd = wrk.command("schema");
    schema_cmd.arg("in.csv");
    wrk.assert_success(&mut schema_cmd);

    // 2. Profile WITHOUT --force, so cache reuse is in play.
    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "--profile", "croissant", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    let record_sets = out
        .pointer("/projection/recordSet")
        .and_then(|v| v.as_array())
        .expect("recordSet array");
    let mut term_codes: std::collections::HashSet<String> = std::collections::HashSet::new();
    for f in record_sets[0]
        .get("field")
        .and_then(|v| v.as_array())
        .expect("field array")
    {
        if let Some(anns) = f.get("annotation").and_then(|v| v.as_array()) {
            for a in anns {
                if let Some(tc) = a.pointer("/dataType/termCode").and_then(|v| v.as_str()) {
                    term_codes.insert(tc.to_string());
                }
            }
        }
    }
    for expected in ["Median", "FirstQuartile", "ThirdQuartile", "Mode"] {
        assert!(
            term_codes.contains(expected),
            "extended stat `{expected}` must survive lean-cache reuse; saw {term_codes:?}",
        );
    }
}

#[test]
fn croissant_all_unique_dataset_reuses_profileschema_cache() {
    // Regression for the mode-detection fix (roborev #2581/#2582): for an
    // all-unique dataset `stats --mode` leaves `mode` empty (None) even
    // though --mode ran, so cache-sufficiency must key off `mode_count`
    // (which stays Some(0)) rather than `mode`. Otherwise a freshly
    // generated ProfileSchema cache is wrongly judged insufficient and
    // regenerated on every run. Reverting the predicate to `mode.is_some()`
    // makes this test fail (the cache mtime would advance on the 2nd run).
    let wrk = Workdir::new("croissant_all_unique_cache");
    // Every value in every column is unique → no column has a mode value,
    // but the numeric column still has quartiles.
    wrk.create_from_string(
        "in.csv",
        "id,measure\n1,10.5\n2,20.5\n3,30.5\n4,40.5\n5,50.5\n",
    );

    // Cache reuse requires `cache_mtime > input_mtime` (strict). On coarse
    // (1s) filesystem timestamp resolution the input and the first-run
    // cache could land in the same tick, forcing a regeneration on run 2
    // and making this test flaky. Sleep so the input is strictly older
    // than the cache the first run generates.
    std::thread::sleep(std::time::Duration::from_millis(1100));

    let cache = wrk.path("in.stats.csv.data.jsonl");

    // Run 1: generates the ProfileSchema stats cache.
    let mut cmd1 = wrk.command("profile");
    cmd1.args(["in.csv", "--profile", "croissant", "-o", "out1.json"]);
    wrk.assert_success(&mut cmd1);
    let mtime1 = std::fs::metadata(&cache)
        .expect("stats cache must exist after first run")
        .modified()
        .expect("cache mtime");

    // Sleep past coarse (1s) filesystem mtime resolution so a regeneration
    // on the second run would be detectable.
    std::thread::sleep(std::time::Duration::from_millis(1100));

    // Run 2 (no --force): must REUSE the cache, not regenerate it.
    let mut cmd_2 = wrk.command("profile");
    cmd_2.args(["in.csv", "--profile", "croissant", "-o", "out2.json"]);
    wrk.assert_success(&mut cmd_2);
    let mtime2 = std::fs::metadata(&cache)
        .expect("stats cache still present")
        .modified()
        .expect("cache mtime");

    assert_eq!(
        mtime1, mtime2,
        "ProfileSchema cache for an all-unique dataset must be reused, not regenerated",
    );

    // Extended stats still surface (the numeric all-unique column has
    // quartiles even though no column has a mode value).
    let out = read_output(&wrk, "out2.json");
    let mut term_codes: std::collections::HashSet<String> = std::collections::HashSet::new();
    for f in out
        .pointer("/projection/recordSet/0/field")
        .and_then(|v| v.as_array())
        .expect("field array")
    {
        if let Some(anns) = f.get("annotation").and_then(|v| v.as_array()) {
            for a in anns {
                if let Some(tc) = a.pointer("/dataType/termCode").and_then(|v| v.as_str()) {
                    term_codes.insert(tc.to_string());
                }
            }
        }
    }
    for expected in ["Median", "FirstQuartile", "ThirdQuartile"] {
        assert!(
            term_codes.contains(expected),
            "extended stat `{expected}` must be present for an all-unique numeric column; saw \
             {term_codes:?}",
        );
    }
}

#[test]
fn croissant_uses_bare_distribution_key_not_dcat_namespaced() {
    // Croissant's @vocab=schema.org resolves bare `distribution` →
    // schema.org/distribution. DCAT-namespaced `distribution`
    // would break the JSON-LD interpretation.
    let wrk = Workdir::new("croissant_distribution_key");
    let src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/golden/nyc-311-subset.csv");
    std::fs::copy(&src, wrk.path("in.csv")).expect("copy fixture");

    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "--profile", "croissant", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    assert!(
        out.pointer("/projection/distribution").is_some(),
        "Croissant Dataset must carry bare `distribution`",
    );
    assert!(
        out.pointer("/projection/dcat:distribution").is_none(),
        "Croissant Dataset must not carry dcat:distribution",
    );
}

#[test]
fn croissant_distribution_uses_file_object_type() {
    let wrk = Workdir::new("croissant_file_object");
    let src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/golden/nyc-311-subset.csv");
    std::fs::copy(&src, wrk.path("in.csv")).expect("copy fixture");

    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "--profile", "croissant", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    let file_obj_type = out
        .pointer("/projection/distribution/0/@type")
        .and_then(|v| v.as_str())
        .expect("distribution[0].@type");
    // Croissant 1.1: FileObject is in the cr: vocabulary, not sc:.
    assert_eq!(file_obj_type, "cr:FileObject");
}

#[test]
fn croissant_distribution_emits_canonical_sha256_not_legacy_fingerprint() {
    // Croissant 1.1 puts the file hash in a direct `sha256` property
    // on cr:FileObject (the algorithm mlcroissant validates against).
    // The pre-1.1 `cr:fileFingerprint` + `cr:Checksum` nested shape is
    // explicitly retired in this profile; assert both halves so a
    // future YAML edit can't silently regress back to the 1.0 layout.
    let wrk = Workdir::new("croissant_sha256");
    let src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/golden/nyc-311-subset.csv");
    std::fs::copy(&src, wrk.path("in.csv")).expect("copy fixture");

    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "--profile", "croissant", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    let sha256 = out
        .pointer("/projection/distribution/0/sha256")
        .and_then(|v| v.as_str())
        .expect("distribution[0].sha256 must be present");
    assert_eq!(
        sha256.len(),
        64,
        "sha256 must be 64 hex chars, got `{sha256}` (len={})",
        sha256.len(),
    );
    // `is_ascii_hexdigit()` alone accepts uppercase A-F, which would
    // let a regression to uppercase digests slip past this check.
    // `sha256_of` emits lowercase hex; enforce that explicitly.
    assert!(
        sha256
            .chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)),
        "sha256 must be lowercase hex, got `{sha256}`",
    );
    // Pre-1.1 fingerprint shape must be gone — both as a direct key
    // on the FileObject and anywhere under the projection root.
    assert!(
        out.pointer("/projection/distribution/0/cr:fileFingerprint")
            .is_none(),
        "cr:fileFingerprint must not be emitted in 1.1 projection",
    );
    let projection_str =
        serde_json::to_string(out.pointer("/projection").unwrap()).expect("serialize projection");
    assert!(
        !projection_str.contains("cr:fileFingerprint"),
        "cr:fileFingerprint must not appear anywhere in the 1.1 projection",
    );
    assert!(
        !projection_str.contains("cr:Checksum"),
        "cr:Checksum (the legacy nested fingerprint shape) must not appear in the 1.1 projection",
    );
}

#[test]
fn croissant_recordset_fields_wire_source_to_file_object() {
    // Croissant 1.1: every cr:Field carries a `source` block pointing
    // back to a FileObject (`fileObject.@id`) and an extract directive
    // (`extract.column`). That's how Croissant ties schema metadata to
    // actual bytes. Without this assertion, the YAML's per-Field
    // template could silently drop the source block and tests would
    // still pass on field count / type / dataType alone.
    let wrk = Workdir::new("croissant_field_source");
    let src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/golden/nyc-311-subset.csv");
    std::fs::copy(&src, wrk.path("in.csv")).expect("copy fixture");

    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "--profile", "croissant", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");

    // Sanity: the FileObject @id every Field references must exist.
    let file_object_id = out
        .pointer("/projection/distribution/0/@id")
        .and_then(|v| v.as_str())
        .expect("distribution[0].@id (Field.source.fileObject must reference this)");

    let fields = out
        .pointer("/projection/recordSet/0/field")
        .and_then(|v| v.as_array())
        .expect("recordSet[0].field");
    assert!(!fields.is_empty(), "must emit at least one cr:Field");

    for f in fields {
        let name = f.get("name").and_then(|v| v.as_str()).expect("field.name");
        let file_obj_ref = f
            .pointer("/source/fileObject/@id")
            .and_then(|v| v.as_str())
            .unwrap_or_else(|| panic!("field `{name}` missing source.fileObject.@id"));
        assert_eq!(
            file_obj_ref, file_object_id,
            "field `{name}` source.fileObject.@id must reference the FileObject @id",
        );
        let column = f
            .pointer("/source/extract/column")
            .and_then(|v| v.as_str())
            .unwrap_or_else(|| panic!("field `{name}` missing source.extract.column"));
        assert_eq!(
            column, name,
            "field `{name}` source.extract.column must equal field.name (canonical 1.1 mapping)",
        );
    }
}

// =========================================================================
// Roborev #2490 regression guards
// =========================================================================

#[test]
fn catalog_envelope_omits_context_for_dcat_us_v3() {
    // Inverted from the original Roborev #2490 finding #2 guard, which
    // required the envelope to carry an @context because it was keyed
    // with CURIEs. DCAT-US v3 is plain JSON validated by JSON Schema:
    // GSA removed the JSON-LD context upstream, Catalog.json declares
    // no `@context` property, and migration Step 14 says to delete the
    // key from the catalog object outright. The context URI the old
    // assertion accepted (doi-do.github.io) is a dead 404 besides.
    //
    // Nested Datasets must not re-declare one either.
    let wrk = Workdir::new("catalog_context_guard");
    seed_geo_csv(&wrk);
    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "--catalog", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    assert!(
        out.pointer("/projection/@context").is_none(),
        "DCAT-US v3 Catalog must not carry @context, got: {:?}",
        out.pointer("/projection/@context"),
    );
    assert!(
        out.pointer("/projection/dataset/0/@context").is_none(),
        "nested Dataset must not re-declare @context",
    );
}

#[test]
fn catalog_envelope_still_carries_context_for_curie_profiles() {
    // Counterpart to the guard above: the profiles that DO declare a
    // `context:` still emit it on the envelope, so dropping @context
    // for DCAT-US v3 must not have removed it for everyone. Croissant
    // is the check because it ships an inline @context map (dcat-ap-v3
    // declares no `context:` at all, so it would pass vacuously).
    let wrk = Workdir::new("catalog_context_curie");
    seed_geo_csv(&wrk);
    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--profile",
        "croissant",
        "--catalog",
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    assert!(
        out.pointer("/projection/@context").is_some(),
        "profiles declaring `context:` must still carry @context on the Catalog envelope",
    );
}

#[test]
fn catalog_mode_merges_discovered_into_inner_dataset_not_envelope() {
    // Finding #1: in Catalog mode, discovered metadata must land on
    // the inner Dataset (dataset[0]), not on the outer Catalog
    // envelope. The test runs through the orchestrator end-to-end;
    // since seed_geo_csv has no URL-discovered DCAT it's a structural
    // assertion that envelope keys don't accidentally pick up
    // Dataset-only fields (`contactPoint`, `keyword`, etc).
    let wrk = Workdir::new("catalog_merge_target");
    seed_geo_csv(&wrk);
    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "--catalog", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    // Outer envelope keys: @context, @type, title, conformsTo,
    // dataset, plus optionally publisher.
    let envelope_keys: Vec<String> = out
        .pointer("/projection")
        .and_then(|v| v.as_object())
        .map_or_default(|o| o.keys().cloned().collect());
    let leaked = envelope_keys.iter().find(|k| {
        matches!(
            k.as_str(),
            "contactPoint" | "keyword" | "theme" | "spatial" | "temporal"
        )
    });
    assert!(
        leaked.is_none(),
        "Catalog envelope must not carry Dataset-only keys (found `{leaked:?}`)",
    );
    // The Dataset keys must live in dataset[0].
    let inner_ds = out
        .pointer("/projection/dataset/0")
        .and_then(|v| v.as_object())
        .expect("dataset[0] missing");
    assert!(
        inner_ds.contains_key("title"),
        "inner Dataset must carry title",
    );
}

#[test]
fn spatial_field_suppressed_when_no_lat_lon_columns() {
    // Finding #3: bbox_from_dpps returning UNDEFINED previously
    // rendered as the literal string "null" via `| tojson` because
    // coerce_json_or_string left non-{,[ strings alone. The
    // emit_when guard now suppresses the field entirely. Fixture:
    // usda-soil-subset.csv has no lat/lon columns.
    let wrk = Workdir::new("spatial_no_latlon");
    let src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/golden/usda-soil-subset.csv");
    std::fs::copy(&src, wrk.path("in.csv")).expect("copy fixture");
    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    assert!(
        out.pointer("/projection/spatial").is_none(),
        "spatial must be absent when no bbox is available; got `{:?}`",
        out.pointer("/projection/spatial"),
    );
}

#[test]
fn dcat_legacy_license_emits_dataset_level_license() {
    // Finding #4: --dcat-legacy-license previously parsed but didn't
    // thread into the projection context. With the flag set, the
    // YAML's gated license template must emit on the Dataset
    // alongside the Distribution-level copy.
    let wrk = Workdir::new("dcat_legacy_license");
    seed_geo_csv(&wrk);
    let ctx_path = wrk.path("init.json");
    std::fs::write(&ctx_path, r#"{"package": {"license_id": "cc-by"}}"#).unwrap();
    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--dcat-legacy-license",
        "--initial-context",
        ctx_path.to_str().unwrap(),
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let dataset_license = out
        .pointer("/projection/license")
        .and_then(|v| v.as_str())
        .expect("--dcat-legacy-license must emit license on Dataset");
    assert!(
        dataset_license.contains("creativecommons.org"),
        "Dataset-level license must be the resolved IRI, got `{dataset_license}`",
    );
    // Distribution-level license must STILL be there (v3 mandate).
    assert!(
        out.pointer("/projection/distribution/0/license").is_some(),
        "Distribution-level license must also be present (strict v3)",
    );
}

#[test]
fn dcat_legacy_license_off_keeps_license_distribution_only() {
    // Companion to the above: without --dcat-legacy-license, the
    // Dataset must NOT carry license (strict v3 default).
    let wrk = Workdir::new("dcat_legacy_license_off");
    seed_geo_csv(&wrk);
    let ctx_path = wrk.path("init.json");
    std::fs::write(&ctx_path, r#"{"package": {"license_id": "cc-by"}}"#).unwrap();
    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--initial-context",
        ctx_path.to_str().unwrap(),
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    assert!(
        out.pointer("/projection/license").is_none(),
        "strict v3 must NOT emit license on Dataset by default",
    );
}

#[test]
fn forced_package_publisher_flows_through_profile_template() {
    // Finding #5: forcing package.publisher previously wrote a raw
    // string to publisher (bypassing the Organization wrapper). The
    // fix routes CKAN-side forces through normal projection so the
    // template still wraps the value as an Agent object.
    let wrk = Workdir::new("force_publisher_shape");
    seed_geo_csv(&wrk);
    let ctx_path = wrk.path("init.json");
    std::fs::write(
        &ctx_path,
        r#"{"package": {"publisher": {"value": "Forced Publisher", "force": true}}}"#,
    )
    .unwrap();
    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--initial-context",
        ctx_path.to_str().unwrap(),
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let publisher = out
        .pointer("/projection/publisher")
        .expect("publisher must be emitted");
    assert!(
        publisher.is_object(),
        "forced publisher must be a Organization object, got: {publisher:?}",
    );
    assert_eq!(
        publisher.pointer("/name").and_then(|v| v.as_str()),
        Some("Forced Publisher"),
    );
    assert_eq!(
        publisher.pointer("/@type").and_then(|v| v.as_str()),
        Some("Organization"),
    );
}

#[test]
fn forced_package_field_survives_formula_overwrite() {
    // Roborev #2491: regression for the #5 fix. A `force: true` value
    // on `package.title` must NOT be overwritten by a spec formula
    // that targets the same field. merge_formula_results now skips
    // fields recorded in `analysis.forced_package_fields`.
    let wrk = Workdir::new("force_beats_formula");
    seed_geo_csv(&wrk);

    // Spec with a dataset-scope formula that, absent the force, would
    // replace `package.title` with `"Formula Wins"`. The forced
    // initial-context value must beat it.
    let spec_path = wrk.path("spec.yaml");
    std::fs::write(
        &spec_path,
        r#"
scheming_version: 2
dataset_type: test
dataset_fields:
  - field_name: title
    formula: '"Formula Wins"'
"#,
    )
    .unwrap();

    let ctx_path = wrk.path("init.json");
    std::fs::write(
        &ctx_path,
        r#"{"package": {"title": {"value": "Forced Title", "force": true}}}"#,
    )
    .unwrap();

    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--spec",
        spec_path.to_str().unwrap(),
        "--initial-context",
        ctx_path.to_str().unwrap(),
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    let title = out
        .pointer("/projection/title")
        .and_then(|v| v.as_str())
        .expect("title");
    assert_eq!(
        title, "Forced Title",
        "force:true must beat a spec formula targeting the same field",
    );
}

#[test]
fn forced_author_locks_publisher_alias() {
    // Roborev #2493: package.author and package.publisher both map to
    // /dcat/publisher. Forcing one must lock the other — a
    // formula writing `publisher` mustn't be able to overwrite a
    // forced `author` value before projection.
    let wrk = Workdir::new("force_alias_publisher");
    seed_geo_csv(&wrk);

    let spec_path = wrk.path("spec.yaml");
    std::fs::write(
        &spec_path,
        r#"
scheming_version: 2
dataset_type: test
dataset_fields:
  - field_name: publisher
    formula: '"Formula Publisher"'
"#,
    )
    .unwrap();

    let ctx_path = wrk.path("init.json");
    std::fs::write(
        &ctx_path,
        r#"{"package": {"author": {"value": "Forced Author", "force": true}}}"#,
    )
    .unwrap();

    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--spec",
        spec_path.to_str().unwrap(),
        "--initial-context",
        ctx_path.to_str().unwrap(),
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    let publisher_name = out
        .pointer("/projection/publisher/name")
        .and_then(|v| v.as_str())
        .expect("publisher.name");
    assert_eq!(
        publisher_name, "Forced Author",
        "forced package.author must lock the publisher alias against formula overwrite",
    );
}

#[test]
fn forced_license_id_locks_license_alias() {
    // Roborev #2493: resource.license and resource.license_id both
    // map to /dcat/distribution/0/license. Forcing one
    // must lock the other against formula overwrite.
    let wrk = Workdir::new("force_alias_license");
    seed_geo_csv(&wrk);

    let spec_path = wrk.path("spec.yaml");
    std::fs::write(
        &spec_path,
        r#"
scheming_version: 2
dataset_type: test
resource_fields:
  - field_name: license
    formula: '"cc-by-sa"'
"#,
    )
    .unwrap();

    let ctx_path = wrk.path("init.json");
    std::fs::write(
        &ctx_path,
        r#"{"resource": {"license_id": {"value": "cc-by", "force": true}}}"#,
    )
    .unwrap();

    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--spec",
        spec_path.to_str().unwrap(),
        "--initial-context",
        ctx_path.to_str().unwrap(),
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    let license = out
        .pointer("/projection/distribution/0/license")
        .and_then(|v| v.as_str())
        .expect("Distribution.license");
    // cc-by resolves to the CC-BY 4.0 IRI; cc-by-sa would resolve to
    // a different IRI. The forced cc-by must win.
    assert!(
        license.contains("creativecommons.org/licenses/by/4.0"),
        "forced resource.license_id (cc-by) must lock the license alias against formula \
         overwrite, got `{license}`",
    );
}

#[test]
fn profile_spec_less_emits_dpp_block() {
    let wrk = Workdir::new("profile_spec_less");
    seed_geo_csv(&wrk);

    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");

    // formulas_evaluated is false in spec-less mode.
    assert_eq!(out.get("formulas_evaluated"), Some(&Value::Bool(false)));

    // dpp.LAT_FIELD / LON_FIELD / DATE_FIELDS are inferred even without a spec.
    assert_eq!(
        out.pointer("/dpp/LAT_FIELD"),
        Some(&Value::String("latitude".into()))
    );
    assert_eq!(
        out.pointer("/dpp/LON_FIELD"),
        Some(&Value::String("longitude".into()))
    );
    let date_fields = out.pointer("/dpp/DATE_FIELDS").unwrap().as_array().unwrap();
    assert_eq!(date_fields, &vec![Value::String("created_at".into())]);
    assert_eq!(
        out.pointer("/dpp/dataset_stats/row_count"),
        Some(&serde_json::json!(5))
    );
    assert_eq!(
        out.pointer("/dpp/dataset_stats/column_count"),
        Some(&serde_json::json!(6))
    );

    // No spec -> no formula_results entries.
    let results = out.get("formula_results").unwrap().as_array().unwrap();
    assert!(
        results.is_empty(),
        "expected empty formula_results, got {results:?}"
    );

    // DCAT block is emitted by default. spatial is an array of
    // Location per DCAT-US v3; the bbox-derived POLYGON lives at
    // index 0 when no formula has run.
    let spatial = out.pointer("/projection/spatial").expect("spatial");
    assert!(spatial.is_array(), "spatial must be an array");
    let bbox = spatial
        .pointer("/0/bbox")
        .and_then(|v| v.as_str())
        .expect("spatial[0].bbox str");
    assert!(
        bbox.contains("POLYGON"),
        "expected POLYGON bbox, got {bbox:?}"
    );

    // tableSchema includes one column per CSV header.
    let cols = out
        .pointer("/projection/distribution/0/csvw:tableSchema/columns")
        .and_then(|v| v.as_array())
        .expect("csvw:tableSchema.columns");
    assert_eq!(cols.len(), 6);
    // CSVW `datatype` is an object (`{base, minimum, ...}`) when the
    // column carries derived constraints, a bare string otherwise.
    let datatypes: Vec<&str> = cols
        .iter()
        .filter_map(|c| {
            let dt = c.get("datatype")?;
            dt.as_str().or_else(|| dt.get("base")?.as_str())
        })
        .collect();
    assert!(datatypes.contains(&"integer"));
    assert!(datatypes.contains(&"double"));
    assert!(datatypes.contains(&"date"));
    assert!(datatypes.contains(&"string"));
}

#[test]
fn profile_with_druf_spec_evaluates_spatial_extent_wkt() {
    let wrk = Workdir::new("profile_druf_spatial_extent");
    seed_geo_csv(&wrk);
    let spec_path = write_spec(&wrk, "dataset-druf.yaml");

    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--spec",
        spec_path.to_str().unwrap(),
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    assert_eq!(out.get("formulas_evaluated"), Some(&Value::Bool(true)));

    // spatial_extent suggestion_formula must have rendered, no error.
    let results = out.get("formula_results").unwrap().as_array().unwrap();
    let se = results
        .iter()
        .find(|r| r.get("field_name").and_then(|v| v.as_str()) == Some("spatial_extent"))
        .expect("spatial_extent result");
    assert_eq!(se.get("error"), Some(&Value::Null));
    let value = se
        .get("value")
        .and_then(|v| v.as_str())
        .expect("rendered value");
    assert!(value.starts_with("SRID=4326;POLYGON(("));
    // Bounding box: longitude span -118.2437..-74.006, latitude 29.7604..41.8781
    assert!(value.contains("-118.2437"));
    assert!(value.contains("41.8781"));

    // Suggestion is merged into package.dpp_suggestions.
    let merged = out
        .pointer("/ckan/package/dpp_suggestions/spatial_extent/value")
        .and_then(|v| v.as_str())
        .expect("dpp_suggestions.spatial_extent.value");
    assert_eq!(merged, value);

    // spatial picks up the WKT now that the suggestion populated it.
    // spatial is an array per v3 and the WKT Location lives at index 0;
    // GSA Location.json takes a bare WKT string in `geometry`.
    let wkt = out
        .pointer("/projection/spatial/0/geometry")
        .and_then(|v| v.as_str())
        .expect("spatial wkt");
    assert_eq!(wkt, value);
}

#[test]
fn profile_no_dcat_flag_skips_dcat_block() {
    let wrk = Workdir::new("profile_no_dcat");
    seed_geo_csv(&wrk);

    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "--no-projection", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    assert!(
        out.get("projection").is_none(),
        "expected no projection block"
    );
    assert!(
        out.get("ckan").is_some(),
        "ckan block should still be present"
    );
}

#[test]
fn profile_no_ckan_flag_skips_ckan_block() {
    let wrk = Workdir::new("profile_no_ckan");
    seed_geo_csv(&wrk);

    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "--no-ckan", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    assert!(out.get("ckan").is_none(), "expected no ckan block");
    assert!(
        out.get("projection").is_some(),
        "dcat block should still be present"
    );
}

#[test]
fn profile_stdin_input_is_accepted() {
    // §5.6: stdin is materialized to a tempfile internally so the rest of
    // the pipeline sees a normal file path. Pipe a small CSV in, assert
    // the command succeeds, and check that the output JSON labels the
    // input as "stdin" (rather than leaking the random tempfile path)
    // and lands at the default "stdin.metadata.json" in the workdir.
    //
    // Regression for roborev #2453: also assert the DCAT distribution's
    // `qsv:sourcePath` reads "stdin" — that field previously kept the
    // tempfile path even after the top-level `input` label was fixed.
    //
    // Regression for roborev #2454: also assert `byteSize` is
    // populated for stdin. An earlier attempt at the #2453 fix passed
    // the display label to `dcat::build` for the metadata read too,
    // which silently dropped byte-size info; the proper fix splits
    // `local_path` (real file for fs::metadata) from `source_label`
    // (display).
    let wrk = Workdir::new("profile_stdin");
    let mut cmd = wrk.command("profile");
    cmd.arg("-");
    cmd.stdin(std::process::Stdio::piped());
    let mut child = cmd.spawn().expect("spawn qsv profile");
    let payload = b"id,name\n1,alpha\n2,bravo\n3,charlie\n";
    {
        use std::io::Write;
        let stdin = child.stdin.as_mut().expect("child stdin");
        stdin.write_all(payload).expect("write stdin");
    }
    let output = child.wait_with_output().expect("wait qsv profile");
    assert!(
        output.status.success(),
        "expected success on stdin input, got status: {:?}\nstderr: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr),
    );
    let out_path = wrk.path("stdin.metadata.json");
    assert!(
        out_path.exists(),
        "expected stdin.metadata.json to be written, missing at {out_path:?}",
    );
    let body = std::fs::read_to_string(&out_path).expect("read out");
    let parsed: serde_json::Value = serde_json::from_str(&body).expect("parse out");
    assert_eq!(
        parsed.get("input").and_then(|v| v.as_str()),
        Some("stdin"),
        "expected output.input to be \"stdin\" (no tempfile leak), got: {}",
        parsed
            .get("input")
            .map_or("<missing>".to_string(), |v| v.to_string()),
    );
    // dpp block (inferred metadata) is always emitted.
    assert!(parsed.get("dpp").is_some(), "missing dpp block: {body}");

    // DCAT distribution's qsv:sourcePath must also read "stdin", not the
    // tempfile path. This is the specific roborev #2453 regression check.
    let source_path = parsed
        .pointer("/projection/distribution/0/qsv:sourcePath")
        .and_then(|v| v.as_str());
    assert_eq!(
        source_path,
        Some("stdin"),
        "expected distribution[0].qsv:sourcePath to be \"stdin\" (no tempfile leak), got: \
         {source_path:?}\nfull body: {body}",
    );

    // roborev #2454 regression: byteSize must still reflect the
    // materialized tempfile, even though the display label is "stdin".
    // Emitted as a string per GSA Distribution.json's
    // type=["null","string"] (xsd:nonNegativeInteger stored as string).
    let byte_size = parsed
        .pointer("/projection/distribution/0/byteSize")
        .and_then(serde_json::Value::as_str)
        .and_then(|s| s.parse::<u64>().ok());
    assert_eq!(
        byte_size,
        Some(payload.len() as u64),
        "expected byteSize == {} (piped payload size), got: {byte_size:?}\nfull body: {body}",
        payload.len(),
    );
}

#[test]
fn profile_initial_context_seeds_package_and_overrides_via_dataset_info() {
    let wrk = Workdir::new("profile_init_context");
    seed_geo_csv(&wrk);

    // Minimal init-context: seeds package fields the projection reads,
    // then forces a JSON-Pointer override into the final output.
    let ctx_path = wrk.path("init.json");
    std::fs::write(
        &ctx_path,
        r#"{
            "package": {
                "title":        "Seeded From Init",
                "notes":        "loaded via --initial-context",
                "license_id":   "cc-by",
                "language":     "en-US",
                "metadata_modified": "R/P1Y"
            },
            "dataset_info": {
                "/projection/title": "Final Override Wins"
            }
        }"#,
    )
    .unwrap();

    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--initial-context",
        ctx_path.to_str().unwrap(),
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");

    // dataset_info override is last-write-wins.
    assert_eq!(
        out.pointer("/projection/title").and_then(|v| v.as_str()),
        Some("Final Override Wins"),
        "dataset_info JSON-Pointer override must win over the package seed"
    );

    // package.notes flows into the projection as description.
    assert_eq!(
        out.pointer("/projection/description")
            .and_then(|v| v.as_str()),
        Some("loaded via --initial-context")
    );

    // language is normalized en-US → en (Phase 2d behaviour).
    assert_eq!(
        out.pointer("/projection/language").and_then(|v| v.as_str()),
        Some("en"),
    );

    // metadata_modified was a repeating-interval ("R/P1Y"); Phase 2e
    // sanitizer drops it so modified is absent (frequency goes to
    // accrualPeriodicity, queued for Phase 5).
    assert!(
        out.pointer("/projection/modified").is_none(),
        "ISO 8601 interval must be rejected from modified"
    );

    // license moved to Distribution in Phase 2c — must not appear on
    // the Dataset by default.
    assert!(
        out.pointer("/projection/license").is_none(),
        "license must live on Distribution in strict v3"
    );
    let dist_license = out
        .pointer("/projection/distribution/0/license")
        .and_then(|v| v.as_str())
        .expect("license on Distribution");
    assert!(dist_license.contains("creativecommons.org"));
}

#[test]
fn profile_with_full_initial_context_emits_all_recommended_v3_fields() {
    let wrk = Workdir::new("profile_full_v3");
    seed_geo_csv(&wrk);

    let ctx_path = wrk.path("init.json");
    std::fs::write(
        &ctx_path,
        r#"{
            "package": {
                "title":              "Demo Dataset",
                "notes":              "Full DCAT-US v3 population.",
                "name":               "demo-dataset",
                "license_id":         "cc-by",
                "publisher":          "Demo Agency",
                "metadata_modified":  "2024-12-15",
                "language":           "en-US",
                "contact_point":      {"fn": "Jane Doe", "hasEmail": "jane@example.gov"},
                "bureauCode":         ["015:11"],
                "programCode":        ["015:000"],
                "accrualPeriodicity": "annually",
                "accessRights":       "public",
                "rights":             "U.S. Government Work",
                "landing_page":       "https://example.gov/dataset",
                "describedBy":        "https://example.gov/dataset/schema.json",
                "purpose":            "Track example metric.",
                "scopeNote":          "Years 2020-2024 only.",
                "liabilityStatement": "As-is.",
                "inSeries":           "https://example.gov/series"
            },
            "resource": {
                "accessURL":          "https://example.gov/dataset",
                "last_modified":      "2024-12-15T08:30:00",
                "rights":             "U.S. Government Work",
                "access_restriction": {"type": "none"}
            }
        }"#,
    )
    .unwrap();

    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--initial-context",
        ctx_path.to_str().unwrap(),
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");

    // Mandatory v3 fields.
    for path in [
        "/projection/title",
        "/projection/description",
        "/projection/identifier",
        "/projection/publisher",
        "/projection/contactPoint",
    ] {
        assert!(
            out.pointer(path).is_some(),
            "mandatory v3 field missing at {path}: {out:#}"
        );
    }
    // Recommended v3 fields added in Phase 5.
    for path in [
        "/projection/landingPage",
        "/projection/describedBy",
        "/projection/rights",
        "/projection/accessRights",
        "/projection/dcat-us:bureauCode",
        "/projection/dcat-us:programCode",
        "/projection/accrualPeriodicity",
        "/projection/purpose",
        "/projection/scopeNote",
        "/projection/liabilityStatement",
        // NOTE: `inSeries` is deliberately absent. GSA removed it from
        // Dataset.json upstream (bundle commit 1ca074b6), so qsv no
        // longer emits it — see the negative assertion below.
        "/projection/language",
        "/projection/conformsTo",
    ] {
        assert!(
            out.pointer(path).is_some(),
            "recommended v3 field missing at {path}: {out:#}"
        );
    }
    // Distribution-level v3 additions.
    for path in [
        "/projection/distribution/0/license",
        "/projection/distribution/0/accessURL",
        "/projection/distribution/0/modified",
        "/projection/distribution/0/rights",
        "/projection/distribution/0/accessRestriction",
    ] {
        assert!(
            out.pointer(path).is_some(),
            "distribution v3 addition missing at {path}: {out:#}"
        );
    }
    // Properties upstream has REMOVED must not reappear. Without this,
    // re-adding `inSeries` would silently pass: nothing in the bundle
    // sets `additionalProperties`, so an undeclared key validates.
    assert!(
        out.pointer("/projection/inSeries").is_none(),
        "`inSeries` was removed from DCAT-US v3 and must not be emitted",
    );
    // No dcat_warnings expected — every mandatory/recommended slot was seeded.
    assert!(
        out.get("projection_warnings").is_none(),
        "expected no dcat_warnings when everything is populated, got: {:?}",
        out.get("projection_warnings"),
    );
}

#[test]
fn profile_warns_when_contactpoint_missing() {
    let wrk = Workdir::new("profile_warn_contact");
    seed_geo_csv(&wrk);
    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let warnings = out
        .get("projection_warnings")
        .and_then(|v| v.as_array())
        .expect("dcat_warnings array");
    let cp = warnings
        .iter()
        .find(|w| w.get("field").and_then(|v| v.as_str()) == Some("contactPoint"))
        .expect("contactPoint warning");
    assert_eq!(
        cp.get("severity").and_then(|v| v.as_str()),
        Some("required")
    );
}

#[test]
fn profile_runs_validation_when_spec_declares_validators() {
    // §5.8: when the scheming spec declares one or more `validators`,
    // profile should invoke `qsv validate` against the input and merge
    // any RFC4180 failures into dcat_warnings. The presence of
    // validators is the trigger; their string content isn't
    // interpreted yet (auto-generating a JSON Schema from declared
    // types + validators is a future enhancement).
    //
    // This test uses a clean CSV so we assert two things:
    //   1. The helper *ran* — stderr shows the `ran `validate`` marker (mirroring the existing `ran
    //      `frequency`` / `ran `count`` status lines).
    //   2. The clean CSV produces NO `qsv:validation` entry under dcat_warnings (validation
    //      succeeded).
    let wrk = Workdir::new("profile_validation_trigger");
    seed_geo_csv(&wrk);
    std::fs::copy(
        "tests/resources/profile/dataset-druf.yaml",
        wrk.path("spec.yaml"),
    )
    .expect("copy spec fixture");

    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "--spec", "spec.yaml", "-o", "out.json"]);
    let output = cmd.output().expect("spawn qsv profile");
    assert!(
        output.status.success(),
        "profile with validators failed: {}",
        String::from_utf8_lossy(&output.stderr),
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("ran `validate`"),
        "expected stderr to confirm validate was invoked, got: {stderr}",
    );

    let out = read_output(&wrk, "out.json");
    let warnings = out
        .get("projection_warnings")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let validation_warnings: Vec<_> = warnings
        .iter()
        .filter(|w| w.get("field").and_then(|f| f.as_str()) == Some("qsv:validation"))
        .collect();
    assert!(
        validation_warnings.is_empty(),
        "expected no qsv:validation warnings on clean CSV, got: {validation_warnings:?}",
    );
}

#[test]
fn profile_validation_honors_forwarded_delimiter_flag() {
    // §5.8 regression: `run_profile_validation` must forward
    // `--delimiter` to the spawned `qsv validate`. Without the
    // forwarding, validate would parse this semicolon-delimited input
    // as comma-separated and the row "store, retail" would split the
    // record into more fields than the 1-field header, yielding an
    // RFC4180 failure surfaced as a `qsv:validation` dcat_warning.
    //
    // With the forwarding wired correctly, validate parses on `;` and
    // sees six consistent fields per row, so NO `qsv:validation`
    // warning is emitted. The assertion below would fail if the flag
    // were ever dropped or misordered.
    let wrk = Workdir::new("profile_validation_delimiter_forwarding");
    wrk.create_from_string(
        "in.csv",
        "id;name;created_at;latitude;longitude;kind\n1;Alpha;2024-01-15;40.7128;-74.0060;store, \
         retail\n2;Bravo;2024-02-20;34.0522;-118.2437;office, \
         hq\n3;Charlie;2024-03-10;41.8781;-87.6298;office, branch\n",
    );
    std::fs::copy(
        "tests/resources/profile/dataset-druf.yaml",
        wrk.path("spec.yaml"),
    )
    .expect("copy spec fixture");

    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--spec",
        "spec.yaml",
        "--delimiter",
        ";",
        "-o",
        "out.json",
    ]);
    let output = cmd.output().expect("spawn qsv profile");
    assert!(
        output.status.success(),
        "profile with --delimiter ; failed: {}",
        String::from_utf8_lossy(&output.stderr),
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("ran `validate`"),
        "expected stderr to confirm validate was invoked, got: {stderr}",
    );

    let out = read_output(&wrk, "out.json");
    let warnings = out
        .get("projection_warnings")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let validation_warnings: Vec<_> = warnings
        .iter()
        .filter(|w| w.get("field").and_then(|f| f.as_str()) == Some("qsv:validation"))
        .collect();
    assert!(
        validation_warnings.is_empty(),
        "expected no qsv:validation warnings when --delimiter ; is forwarded to validate, got: \
         {validation_warnings:?}",
    );
}

#[test]
fn dataset_info_force_blocks_discovered_overlay_at_forced_path() {
    // §5.4: when a dataset_info entry is wrapped {"value": ..., "force": true},
    // the corresponding DCAT path is recorded as "forced" and discovered-DCAT
    // merging is forbidden from overlaying it — even when inferred is absent.
    //
    // This test stages a custom initial-context with two interesting wrappers:
    //   * /dcat/license set to {"value": "MIT", "force": true} — the value lands via the
    //     pointer-override pass.
    //   * /dcat/rights set to {"value": null, "force": true} — the null wrapper unwraps to a
    //     `null`, and the FORCE half means "don't let any future merge fill this in either".
    // Discovered DCAT isn't simulated here (no URL input) so we only
    // assert the static wiring: forced paths are collected, the
    // override applies, and the per-test workdir output reads back
    // the expected shape.
    let wrk = Workdir::new("profile_force_semantics");
    seed_geo_csv(&wrk);
    let ic = serde_json::json!({
        "package": {
            "title":             "Forced Title",
            "notes":             "An abstract",
            "contact_point":     {"fn": "Data Steward", "hasEmail": "ds@example.gov"},
            "publisher":         {"name": "Forced Agency"},
            "metadata_modified": "2024-12-01"
        },
        "resource": {"name": "data"},
        "dataset_info": {
            "/projection/license": {"value": "https://creativecommons.org/licenses/by/4.0/", "force": true},
            "/projection/rights":  {"value": null, "force": true}
        }
    });
    wrk.create_from_string("ic.json", &serde_json::to_string_pretty(&ic).unwrap());

    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "--initial-context", "ic.json", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    // 1. Pointer-override-wrapped license lands as the inner string.
    assert_eq!(
        out.pointer("/projection/license").and_then(|v| v.as_str()),
        Some("https://creativecommons.org/licenses/by/4.0/"),
        "forced-with-value license must land as the inner value (no wrapper leak), got: {}",
        out.pointer("/projection/license")
            .map_or_default(ToString::to_string),
    );
    // 2. The {value: null, force: true} wrapper unwraps to literal null; pointer-override writes
    //    that null at the path. Round-trip check.
    assert_eq!(
        out.pointer("/projection/rights"),
        Some(&serde_json::Value::Null),
        "forced-null rights must round-trip to literal null, got: {:?}",
        out.pointer("/projection/rights"),
    );
}

#[test]
fn profile_skips_validation_when_spec_has_no_validators() {
    // §5.8 negative: spec-less profile must NOT spawn `qsv validate`.
    // Inverse signal: the stderr "ran `validate`" marker is absent.
    let wrk = Workdir::new("profile_no_validation_trigger");
    seed_geo_csv(&wrk);

    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "-o", "out.json"]);
    let output = cmd.output().expect("spawn qsv profile");
    assert!(
        output.status.success(),
        "spec-less profile failed: {}",
        String::from_utf8_lossy(&output.stderr),
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !stderr.contains("ran `validate`"),
        "expected validate to NOT run without spec validators, got stderr: {stderr}",
    );
}

#[test]
fn validate_passes_on_full_initial_context() {
    let wrk = Workdir::new("profile_validate_pass");
    seed_geo_csv(&wrk);
    let ctx_path = wrk.path("init.json");
    std::fs::write(
        &ctx_path,
        r#"{
            "package": {
                "title":         "Valid Dataset",
                "notes":         "Passes the minimal v3 schema.",
                "name":          "valid-dataset",
                "license_id":    "cc-by",
                "publisher":     "Demo Agency",
                "contact_point": {"fn": "Jane Doe", "hasEmail": "jane@example.gov"},
                "bureauCode":    ["015:11"],
                "programCode":   ["015:000"]
            }
        }"#,
    )
    .unwrap();
    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--initial-context",
        ctx_path.to_str().unwrap(),
        "--validate",
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    // No schema-violation warnings expected — all mandatory keys populated.
    let warnings = out
        .get("projection_warnings")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let schema_warnings: Vec<_> = warnings
        .iter()
        .filter(|w| {
            let msg = w.get("message").and_then(|v| v.as_str()).unwrap_or("");
            // schema violations come from jsonschema; in-projection
            // warnings have human-readable messages like "DCAT-US v3
            // mandatory field missing".
            !msg.starts_with("DCAT-US v3")
        })
        .collect();
    assert!(
        schema_warnings.is_empty(),
        "expected no schema warnings, got: {schema_warnings:#?}",
    );
}

#[test]
fn validate_flags_missing_contactpoint() {
    let wrk = Workdir::new("profile_validate_missing_cp");
    seed_geo_csv(&wrk);
    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "--validate", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let warnings = out
        .get("projection_warnings")
        .and_then(|v| v.as_array())
        .expect("dcat_warnings array");
    // The contact-point warning from the in-projection check fires
    // either way; schema validation also fires its own. At minimum one
    // entry should mention contactPoint.
    assert!(
        warnings.iter().any(|w| w
            .get("message")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .contains("contactPoint")),
        "expected a contactPoint warning, got: {warnings:#?}",
    );
}

#[test]
fn strict_fails_command_on_violation() {
    let wrk = Workdir::new("profile_strict");
    seed_geo_csv(&wrk);
    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "--validate", "--strict", "-o", "out.json"]);
    let output = cmd.output().expect("spawn qsv profile");
    assert!(
        !output.status.success(),
        "expected non-zero exit under --strict with missing fields, got: {:?}",
        output.status,
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--strict") && stderr.contains("violation"),
        "expected --strict violation message in stderr, got: {stderr}"
    );
    // out.json must not exist when the command failed.
    assert!(
        !wrk.path("out.json").exists(),
        "out.json should not be written when --strict fails"
    );
}

fn contactpoint_warnings(out: &Value) -> Vec<Value> {
    out.get("projection_warnings")
        .and_then(|v| v.as_array())
        .map_or_default(|a| {
            a.iter()
                .filter(|w| {
                    w.get("field")
                        .and_then(|v| v.as_str())
                        .is_some_and(|f| f.contains("contactPoint"))
                        || w.get("message")
                            .and_then(|v| v.as_str())
                            .is_some_and(|m| m.contains("contactPoint"))
                })
                .cloned()
                .collect()
        })
}

#[test]
fn validate_dedupes_missing_required_dataset_mode() {
    // #4739: the template stage and the schema validator both flagged a
    // missing contactPoint; only the schema finding should remain, and
    // it must name the property rather than the (root) parent `""`.
    let wrk = Workdir::new("profile_dedupe_required_dataset");
    seed_geo_csv(&wrk);
    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "--validate", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let cp = contactpoint_warnings(&out);
    assert_eq!(
        cp.len(),
        1,
        "expected one contactPoint warning, got: {cp:#?}"
    );
    assert_eq!(cp[0]["field"], "contactPoint");
    assert_eq!(cp[0]["severity"], "required");
    let warnings = out["projection_warnings"].as_array().unwrap();
    assert!(
        !warnings
            .iter()
            .any(|w| w["severity"] == "required" && w["field"] == ""),
        "no Required finding may have an empty field, got: {warnings:#?}",
    );
}

#[test]
fn validate_dedupes_missing_required_catalog_mode() {
    let wrk = Workdir::new("profile_dedupe_required_catalog");
    seed_geo_csv(&wrk);
    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "--validate", "--catalog", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let cp = contactpoint_warnings(&out);
    assert_eq!(
        cp.len(),
        1,
        "expected one contactPoint warning, got: {cp:#?}"
    );
    assert_eq!(cp[0]["field"], "dataset/0/contactPoint");
    assert_eq!(cp[0]["severity"], "required");
}

#[test]
fn strict_count_matches_required_warnings() {
    let wrk = Workdir::new("profile_strict_count_matches");
    seed_geo_csv(&wrk);
    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "--validate", "--catalog", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let required = out["projection_warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|w| w["severity"] == "required")
        .count();
    assert!(required > 0, "fixture must have Required findings");

    let mut strict = wrk.command("profile");
    strict.args([
        "in.csv",
        "--validate",
        "--strict",
        "--catalog",
        "-o",
        "strict.json",
    ]);
    let output = strict.output().expect("spawn qsv profile");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains(&format!("{required} schema violation(s)")),
        "--strict count must equal the {required} Required warnings, got: {stderr}",
    );
}

#[test]
fn catalog_dataset_info_override_clears_stale_warnings() {
    // In --catalog mode the Dataset lives at `dataset/0`; the stale
    // build-time filter must look there, not only at the envelope root.
    let wrk = Workdir::new("profile_clear_stale_catalog");
    seed_geo_csv(&wrk);
    let ctx_path = wrk.path("init.json");
    std::fs::write(
        &ctx_path,
        r#"{
            "dataset_info": {
                "/projection/dataset/0/contactPoint": {
                    "@type":    "Kind",
                    "fn":       "Override",
                    "hasEmail": "mailto:o@x.gov"
                }
            }
        }"#,
    )
    .unwrap();
    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--catalog",
        "--initial-context",
        ctx_path.to_str().unwrap(),
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    assert_eq!(
        out.pointer("/projection/dataset/0/contactPoint/fn")
            .and_then(|v| v.as_str()),
        Some("Override"),
    );
    let cp = contactpoint_warnings(&out);
    assert!(
        cp.is_empty(),
        "stale contactPoint warning must be filtered out, got: {cp:#?}"
    );
}

#[test]
fn catalog_field_warning_not_cleared_by_same_named_dataset_field() {
    // A required `catalog.fields` entry that renders empty must keep its
    // `missing X` warning even when the inner Dataset has a populated
    // field of the same name: the warning is scoped to the envelope.
    let wrk = Workdir::new("profile_catalog_field_scope");
    seed_geo_csv(&wrk);
    let base = std::fs::read_to_string(
        std::env::current_dir()
            .unwrap()
            .join("resources/profiles/dcat-us-v3.yaml"),
    )
    .unwrap();
    let anchor = "  dataset_key: \"dataset\"\n";
    assert_eq!(base.matches(anchor).count(), 1, "profile anchor moved");
    let custom = base.replace(
        anchor,
        &format!(
            "{anchor}  fields:\n    - path: \"description\"\n      template: ''\n      \
             required_level: required\n"
        ),
    );
    std::fs::write(wrk.path("custom.yaml"), custom).unwrap();
    std::fs::write(
        wrk.path("init.json"),
        r#"{"package": {"title": "X", "notes": "Dataset notes", "name": "x"}}"#,
    )
    .unwrap();
    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--profile",
        "custom.yaml",
        "--catalog",
        "--initial-context",
        "init.json",
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    assert_eq!(
        out.pointer("/projection/dataset/0/description")
            .and_then(|v| v.as_str()),
        Some("Dataset notes"),
    );
    assert!(out.pointer("/projection/description").is_none());
    let warnings = out["projection_warnings"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(
        warnings
            .iter()
            .any(|w| w["field"] == "description" && w["message"] == "missing description"),
        "catalog-scoped missing description must survive, got: {warnings:#?}",
    );
}

#[test]
fn dataset_info_override_supplies_field_before_strict_validation() {
    // Roborev finding 2439#4: validation must run AFTER dataset_info
    // overrides. A user who supplies a missing mandatory field via a
    // JSON-Pointer override should not be blocked by --strict.
    let wrk = Workdir::new("profile_strict_with_override");
    seed_geo_csv(&wrk);
    let ctx_path = wrk.path("init.json");
    // Note: NO contact_point in package — would normally fail
    // --strict. The dataset_info override supplies it directly.
    std::fs::write(
        &ctx_path,
        r#"{
            "package": {"title": "X", "notes": "Y", "name": "x", "publisher": "P"},
            "dataset_info": {
                "/projection/contactPoint": {
                    "@type":          "Kind",
                    "fn":       "Override",
                    "hasEmail": "mailto:override@example.gov"
                }
            }
        }"#,
    )
    .unwrap();
    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--initial-context",
        ctx_path.to_str().unwrap(),
        "--validate",
        "--strict",
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    assert_eq!(
        out.pointer("/projection/contactPoint/fn")
            .and_then(|v| v.as_str()),
        Some("Override"),
        "dataset_info override must apply before validation"
    );
}

#[test]
fn dataset_info_override_clears_stale_warnings() {
    // Roborev 2440#1: when dataset_info supplies a missing field,
    // the stale build-time "missing X" warning must NOT survive into
    // the final dcat_warnings array.
    let wrk = Workdir::new("profile_clear_stale");
    seed_geo_csv(&wrk);
    let ctx_path = wrk.path("init.json");
    std::fs::write(
        &ctx_path,
        r#"{
            "dataset_info": {
                "/projection/contactPoint": {
                    "@type":          "Kind",
                    "fn":       "Override",
                    "hasEmail": "mailto:o@x.gov"
                }
            }
        }"#,
    )
    .unwrap();
    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--initial-context",
        ctx_path.to_str().unwrap(),
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let warnings: Vec<Value> = out
        .get("projection_warnings")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    assert!(
        !warnings
            .iter()
            .any(|w| w.get("field").and_then(|v| v.as_str()) == Some("contactPoint")),
        "stale contactPoint warning must be filtered out, got: {warnings:#?}",
    );
}

#[test]
fn wrapped_dataset_info_override_rescues_strict_validation() {
    // Roborev 2440#2: dataset_info entries written in the
    // {"value": ..., "force": true} wrapper form must unwrap to their
    // inner value before being applied. With the unwrap in place,
    // a wrapped override of a mandatory field rescues --strict.
    let wrk = Workdir::new("profile_wrapped_strict");
    seed_geo_csv(&wrk);
    let ctx_path = wrk.path("init.json");
    std::fs::write(
        &ctx_path,
        r#"{
            "package": {"title": "X", "notes": "Y", "name": "x", "publisher": "P"},
            "dataset_info": {
                "/projection/contactPoint": {
                    "value": {
                        "@type":          "Kind",
                        "fn":       "Wrapped",
                        "hasEmail": "mailto:wrapped@example.gov"
                    },
                    "force": true
                }
            }
        }"#,
    )
    .unwrap();
    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--initial-context",
        ctx_path.to_str().unwrap(),
        "--validate",
        "--strict",
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    // Wrapper unwrapped → inner Kind landed at the
    // contactPoint slot, validation passed (otherwise --strict
    // would have aborted).
    assert_eq!(
        out.pointer("/projection/contactPoint/fn")
            .and_then(|v| v.as_str()),
        Some("Wrapped"),
        "wrapper must unwrap; the {{value, force}} object itself must NOT become the contactPoint \
         value"
    );
}

fn quality_measurements(out: &serde_json::Value) -> &Vec<serde_json::Value> {
    out.pointer("/projection/dataset/0/hasQualityMeasurement")
        .and_then(|v| v.as_array())
        .expect("hasQualityMeasurement array")
}

/// `projection_warnings` entries reporting an unapplied override (their
/// `field` is the override's key).
fn override_warnings(out: &serde_json::Value) -> Vec<(String, String, String)> {
    out.get("projection_warnings")
        .and_then(|v| v.as_array())
        .map_or_default(|ws| {
            ws.iter()
                .filter(|w| {
                    w.get("message")
                        .and_then(|m| m.as_str())
                        .is_some_and(|m| m.starts_with("--initial-context override"))
                })
                .map(|w| {
                    let s = |k: &str| w.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
                    (s("field"), s("severity"), s("message"))
                })
                .collect()
        })
}

const AGENCY_MEASUREMENT: &str = r#"{
    "@type": "QualityMeasurement",
    "isMeasurementOf": {"@type": "Metric", "definition": "Meets the agency's IQG."},
    "value": "true"
}"#;

#[test]
fn dataset_info_dash_appends_to_computed_array() {
    // #4991: `-` appends to an array profile computed, instead of the
    // override being dropped without a word.
    let wrk = Workdir::new("profile_override_dash_append");
    seed_geo_csv(&wrk);
    let ctx_path = wrk.path("init.json");
    std::fs::write(
        &ctx_path,
        format!(
            r#"{{"dataset_info": {{"/projection/dataset/0/hasQualityMeasurement/-": {AGENCY_MEASUREMENT}}}}}"#
        ),
    )
    .unwrap();
    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--validate",
        "--catalog",
        "--initial-context",
        ctx_path.to_str().unwrap(),
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let qm = quality_measurements(&out);
    // The 5 computed measurements are kept, the agency's comes last.
    assert_eq!(qm.len(), 6, "{qm:#?}");
    assert_eq!(
        qm[5]
            .pointer("/isMeasurementOf/definition")
            .and_then(|v| v.as_str()),
        Some("Meets the agency's IQG.")
    );
    assert!(
        qm[..5]
            .iter()
            .all(|m| m.pointer("/isMeasurementOf/definition")
                != Some(&serde_json::json!("Meets the agency's IQG."))),
        "computed measurements must stay: {qm:#?}"
    );
    assert_eq!(override_warnings(&out), vec![]);
}

#[test]
fn forced_dataset_info_dash_appends_once() {
    // A {value, force: true} entry is applied by the forced pass only;
    // applying it in the plain dataset_info pass too appended it twice.
    let wrk = Workdir::new("profile_override_forced_dash_once");
    seed_geo_csv(&wrk);
    let ctx_path = wrk.path("init.json");
    std::fs::write(
        &ctx_path,
        format!(
            r#"{{"dataset_info": {{"/projection/dataset/0/hasQualityMeasurement/-":
                {{"value": {AGENCY_MEASUREMENT}, "force": true}}}}}}"#
        ),
    )
    .unwrap();
    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--validate",
        "--catalog",
        "--initial-context",
        ctx_path.to_str().unwrap(),
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    assert_eq!(quality_measurements(&out).len(), 6);
}

#[test]
fn unapplied_dataset_info_overrides_are_reported() {
    // #4991: each override that cannot be applied gets a
    // projection_warnings entry naming the key and the reason.
    let wrk = Workdir::new("profile_override_unapplied_reported");
    seed_geo_csv(&wrk);
    let ctx_path = wrk.path("init.json");
    std::fs::write(
        &ctx_path,
        r#"{
            "dataset_info": {
                "/projection/dataset/1/title": "second dataset",
                "/projection/dataset/title": "not an index",
                "/projection/dataset/0/keywordz/-": "nothing to append to",
                "title": "not a pointer"
            }
        }"#,
    )
    .unwrap();
    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--catalog",
        "--initial-context",
        ctx_path.to_str().unwrap(),
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let expected = [
        (
            "/projection/dataset/0/keywordz/-",
            "`/projection/dataset/0/keywordz` does not exist, so there is nothing to append to",
        ),
        (
            "/projection/dataset/1/title",
            "index 1 is out of range: `/projection/dataset` has 1 item(s)",
        ),
        (
            "/projection/dataset/title",
            "`/projection/dataset` is an array, so `title` must be an index or `-` (append)",
        ),
        ("title", "not a JSON Pointer (it must start with `/`)"),
    ];
    let mut got = override_warnings(&out);
    got.sort();
    assert_eq!(got.len(), expected.len(), "{got:#?}");
    for ((field, severity, message), (ptr, reason)) in got.iter().zip(expected) {
        assert_eq!(field, ptr);
        assert_eq!(severity, "required");
        assert_eq!(
            message,
            &format!("--initial-context override `{ptr}` was not applied: {reason}")
        );
    }
    // Nothing was half-written: no second Dataset, no `keywordz` object.
    assert_eq!(
        out.pointer("/projection/dataset")
            .and_then(|v| v.as_array())
            .map(Vec::len),
        Some(1)
    );
    assert!(out.pointer("/projection/dataset/0/keywordz").is_none());
}

#[test]
fn unapplied_dataset_info_override_fails_strict_without_validate() {
    let wrk = Workdir::new("profile_override_unapplied_strict");
    seed_geo_csv(&wrk);
    let ctx_path = wrk.path("init.json");
    std::fs::write(
        &ctx_path,
        r#"{"dataset_info": {"/projection/distribution/3/title": "x"}}"#,
    )
    .unwrap();
    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--strict",
        "--initial-context",
        ctx_path.to_str().unwrap(),
        "-o",
        "out.json",
    ]);
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(
        stderr.contains(
            "qsv profile --strict: 1 --initial-context override(s) not applied:\n  - \
             /projection/distribution/3/title: index 3 is out of range: \
             `/projection/distribution` has 1 item(s)"
        ),
        "{stderr}"
    );
}

#[test]
fn unapplied_dataset_info_override_warns_on_stderr_without_projection() {
    // With --no-projection there is no projection_warnings array, so the
    // report goes to stderr instead.
    let wrk = Workdir::new("profile_override_unapplied_no_projection");
    seed_geo_csv(&wrk);
    let ctx_path = wrk.path("init.json");
    std::fs::write(&ctx_path, r#"{"dataset_info": {"title": "x"}}"#).unwrap();
    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--no-projection",
        "--initial-context",
        ctx_path.to_str().unwrap(),
        "-o",
        "out.json",
    ]);
    let stderr = wrk.output_stderr(&mut cmd);
    assert!(
        stderr.contains(
            "qsv profile: warning: --initial-context override `title` was not applied: not a JSON \
             Pointer (it must start with `/`)"
        ),
        "{stderr}"
    );
    assert!(read_output(&wrk, "out.json").get("projection").is_none());
}

/// A CSV that `qsv validate` rejects (invalid UTF-8) but `stats` reads.
fn seed_invalid_utf8_csv(wrk: &Workdir) {
    std::fs::write(wrk.path("bad.csv"), b"a,b\n1,x\xff\n2,y\n").unwrap();
}

fn full_seed_path() -> String {
    format!(
        "{}/tests/resources/profile/dcat-init-context.json",
        env!("CARGO_MANIFEST_DIR")
    )
}

#[test]
fn validate_pass_failure_is_a_required_warning() {
    // Before, a file failing --validate's `qsv validate` pass left only
    // a syntacticValidity "false" measurement, with no warning.
    let wrk = Workdir::new("profile_validate_pass_failure_warns");
    seed_invalid_utf8_csv(&wrk);
    let mut cmd = wrk.command("profile");
    cmd.args([
        "bad.csv",
        "--validate",
        "--initial-context",
        &full_seed_path(),
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let ws: Vec<_> = out
        .get("projection_warnings")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter(|w| w.get("field").and_then(|f| f.as_str()) == Some("syntacticValidity"))
        .collect();
    assert_eq!(ws.len(), 1, "{out:#}");
    assert_eq!(
        ws[0].get("severity").and_then(|v| v.as_str()),
        Some("required")
    );
}

#[test]
fn validate_pass_failure_fails_strict() {
    let wrk = Workdir::new("profile_validate_pass_failure_strict");
    seed_invalid_utf8_csv(&wrk);
    let mut cmd = wrk.command("profile");
    cmd.args([
        "bad.csv",
        "--validate",
        "--strict",
        "--initial-context",
        &full_seed_path(),
        "-o",
        "out.json",
    ]);
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(
        stderr.contains("qsv profile --strict: the input failed `qsv validate`"),
        "{stderr}"
    );
}

#[test]
fn validate_pass_success_adds_no_syntax_warning() {
    let wrk = Workdir::new("profile_validate_pass_success");
    seed_geo_csv(&wrk);
    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--validate",
        "--strict",
        "--initial-context",
        &full_seed_path(),
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    assert!(
        !out.get("projection_warnings")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
            .any(|w| w.get("field").and_then(|f| f.as_str()) == Some("syntacticValidity")),
        "{out:#}"
    );
}

#[test]
fn validate_with_no_projection_warns_that_it_is_ignored() {
    // --validate checks the projection block, so with --no-projection it
    // runs nothing; say so rather than exit 0 as if the file was checked.
    let wrk = Workdir::new("profile_validate_no_projection_warns");
    seed_invalid_utf8_csv(&wrk);
    let mut cmd = wrk.command("profile");
    cmd.args([
        "bad.csv",
        "--validate",
        "--strict",
        "--no-projection",
        "-o",
        "out.json",
    ]);
    let stderr = wrk.stderr_on_success(&mut cmd);
    assert!(
        stderr.contains(
            "qsv profile: warning: --validate is ignored with --no-projection: there is no \
             projection to validate"
        ),
        "{stderr}"
    );
}

#[test]
fn validate_without_no_projection_does_not_warn_it_is_ignored() {
    let wrk = Workdir::new("profile_validate_projection_no_ignore_warning");
    seed_geo_csv(&wrk);
    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "--validate", "-o", "out.json"]);
    let stderr = wrk.stderr_on_success(&mut cmd);
    assert!(!stderr.contains("--validate is ignored"), "{stderr}");
}

// =============================================================================
// DCAT-US v3 comprehensive coverage (--catalog, force overrides, new fields,
// GSA bundle validation).
// =============================================================================

#[test]
fn profile_catalog_flag_wraps_dataset() {
    let wrk = Workdir::new("profile_catalog");
    seed_geo_csv(&wrk);

    let mut cmd = wrk.command("profile");
    cmd.arg("in.csv").arg("--catalog");
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "in.csv.metadata.json");
    assert_eq!(
        out.pointer("/projection/@type").and_then(|v| v.as_str()),
        Some("Catalog"),
        "expected Catalog envelope when --catalog is set: {out:#}"
    );
    assert!(
        out.pointer("/projection/dataset")
            .and_then(|v| v.as_array())
            .is_some_and(|a| a.len() == 1),
        "Catalog must carry exactly one Dataset"
    );
    assert_eq!(
        out.pointer("/projection/dataset/0/@type")
            .and_then(|v| v.as_str()),
        Some("Dataset"),
        "inner element of dataset must keep its Dataset shape"
    );
    // modified must NOT be auto-emitted on the Catalog envelope
    // (single-CSV inputs have no independent catalog-level mtime).
    assert!(
        out.pointer("/projection/modified").is_none(),
        "Catalog envelope must omit modified for single-CSV runs"
    );
}

#[test]
fn profile_omits_catalog_wrapper_by_default() {
    // Regression: without --catalog the dcat block stays a Dataset.
    let wrk = Workdir::new("profile_no_catalog");
    seed_geo_csv(&wrk);
    let mut cmd = wrk.command("profile");
    cmd.arg("in.csv");
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "in.csv.metadata.json");
    assert_eq!(
        out.pointer("/projection/@type").and_then(|v| v.as_str()),
        Some("Dataset"),
        "default mode must keep Dataset shape: {out:#}"
    );
}

#[test]
fn profile_emits_checksum_for_local_file() {
    use std::io::Read;

    let wrk = Workdir::new("profile_checksum");
    seed_geo_csv(&wrk);

    let mut cmd = wrk.command("profile");
    cmd.arg("in.csv");
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "in.csv.metadata.json");
    let alg = out
        .pointer("/projection/distribution/0/checksum/algorithm")
        .and_then(|v| v.as_str());
    assert_eq!(alg, Some("SHA-256"));
    let emitted = out
        .pointer("/projection/distribution/0/checksum/checksumValue")
        .and_then(|v| v.as_str())
        .expect("checksumValue present");
    assert_eq!(emitted.len(), 64, "SHA-256 hex is 64 chars: got {emitted}");
    assert!(
        emitted
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
        "checksumValue must be lowercase hex per GSA Checksum schema"
    );
    // Independently compute SHA-256 of the on-disk file and compare.
    use sha2::{Digest, Sha256};
    let mut f = std::fs::File::open(wrk.path("in.csv")).unwrap();
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes).unwrap();
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let want = hasher.finalize();
    let want_hex: String = want.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(emitted, want_hex, "checksum mismatch");
}

#[test]
fn profile_emits_compress_format_for_csv_gz_input() {
    // Drop a plain CSV, gzip it, then profile the .csv.gz file.
    let wrk = Workdir::new("profile_compress_gz");
    seed_geo_csv(&wrk);
    // Spawn `gzip` to keep the test free of compression deps.
    let csv_path = wrk.path("in.csv");
    let status = std::process::Command::new("gzip")
        .arg("-9")
        .arg(&csv_path)
        .status()
        .expect("spawn gzip");
    assert!(status.success(), "gzip exited non-zero");
    let gz_path = wrk.path("in.csv.gz");
    assert!(gz_path.exists(), "expected in.csv.gz at {gz_path:?}");

    let mut cmd = wrk.command("profile");
    cmd.arg(gz_path.to_str().unwrap());
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "in.csv.gz.metadata.json");
    assert_eq!(
        out.pointer("/projection/distribution/0/compressFormat")
            .and_then(|v| v.as_str()),
        Some("application/gzip"),
        "expected compressFormat=application/gzip for .csv.gz input: {out:#}"
    );
    assert!(
        out.pointer("/projection/distribution/0/packageFormat")
            .is_none(),
        "single-file compression must NOT also emit packageFormat"
    );
}

#[test]
fn profile_emits_dataset_level_created_version_versionnotes() {
    let wrk = Workdir::new("profile_dataset_extras");
    seed_geo_csv(&wrk);
    let ctx_path = wrk.path("init.json");
    std::fs::write(
        &ctx_path,
        r#"{
          "package": {
            "title":        "Foo",
            "notes":        "Bar",
            "publisher":    "Agency",
            "created":      "2023-06-15",
            "version":      "1.2.0",
            "versionNotes": "Q3 refresh"
          },
          "resource": {}
        }"#,
    )
    .unwrap();
    let mut cmd = wrk.command("profile");
    cmd.arg("in.csv")
        .arg("--initial-context")
        .arg(ctx_path.to_str().unwrap());
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "in.csv.metadata.json");
    assert_eq!(
        out.pointer("/projection/created").and_then(|v| v.as_str()),
        Some("2023-06-15")
    );
    assert_eq!(
        out.pointer("/projection/version").and_then(|v| v.as_str()),
        Some("1.2.0")
    );
    assert_eq!(
        out.pointer("/projection/versionNotes")
            .and_then(|v| v.as_str()),
        Some("Q3 refresh")
    );
}

#[test]
fn profile_emits_distribution_language_and_conformsto() {
    let wrk = Workdir::new("profile_distribution_extras");
    seed_geo_csv(&wrk);
    let ctx_path = wrk.path("init.json");
    std::fs::write(
        &ctx_path,
        r#"{
          "package":  {"title":"Foo","notes":"Bar","publisher":"Agency"},
          "resource": {
            "language":   "en",
            "conformsTo": "https://www.w3.org/TR/tabular-data-model/"
          }
        }"#,
    )
    .unwrap();
    let mut cmd = wrk.command("profile");
    cmd.arg("in.csv")
        .arg("--initial-context")
        .arg(ctx_path.to_str().unwrap());
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "in.csv.metadata.json");
    assert_eq!(
        out.pointer("/projection/distribution/0/language")
            .and_then(|v| v.as_str()),
        Some("en")
    );
    // conformsTo is an array of Standard objects per v3 cardinality.
    assert_eq!(
        out.pointer("/projection/distribution/0/conformsTo/0/@type")
            .and_then(|v| v.as_str()),
        Some("Standard")
    );
    assert_eq!(
        out.pointer("/projection/distribution/0/conformsTo/0/identifier")
            .and_then(|v| v.as_str()),
        Some("https://www.w3.org/TR/tabular-data-model/")
    );
}

#[test]
fn profile_force_on_package_title_flows_via_ckan_to_dcat() {
    let wrk = Workdir::new("profile_force_package_title");
    seed_geo_csv(&wrk);
    let ctx_path = wrk.path("init.json");
    // Note: `title` carries a wrapper; the inner value lands at
    // /dcat/title (translated by ckan_to_dcat) and must beat any
    // inferred value.
    std::fs::write(
        &ctx_path,
        r#"{
          "package": {
            "title":     {"value": "FORCED VIA PACKAGE", "force": true},
            "notes":     "Bar",
            "publisher": "Agency"
          },
          "resource": {}
        }"#,
    )
    .unwrap();
    let mut cmd = wrk.command("profile");
    cmd.arg("in.csv")
        .arg("--initial-context")
        .arg(ctx_path.to_str().unwrap());
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "in.csv.metadata.json");
    assert_eq!(
        out.pointer("/projection/title").and_then(|v| v.as_str()),
        Some("FORCED VIA PACKAGE"),
        "package.title force=true must land at /dcat/title: {out:#}"
    );
}

#[test]
fn profile_force_on_resource_url_translates_to_download_url() {
    let wrk = Workdir::new("profile_force_resource_url");
    seed_geo_csv(&wrk);
    let ctx_path = wrk.path("init.json");
    std::fs::write(
        &ctx_path,
        r#"{
          "package":  {"title":"Foo","notes":"Bar","publisher":"Agency"},
          "resource": {
            "url": {"value":"https://forced.example.gov/data.csv","force":true}
          }
        }"#,
    )
    .unwrap();
    let mut cmd = wrk.command("profile");
    cmd.arg("in.csv")
        .arg("--initial-context")
        .arg(ctx_path.to_str().unwrap());
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "in.csv.metadata.json");
    assert_eq!(
        out.pointer("/projection/distribution/0/downloadURL")
            .and_then(|v| v.as_str()),
        Some("https://forced.example.gov/data.csv"),
        "resource.url force=true must land at /dcat/distribution/0/downloadURL: {out:#}"
    );
}

#[test]
fn profile_force_on_dataset_info_beats_plain_dataset_info() {
    // Two dataset_info entries target the same path; the forced one
    // is applied LAST and wins.
    let wrk = Workdir::new("profile_force_dataset_info");
    seed_geo_csv(&wrk);
    let ctx_path = wrk.path("init.json");
    std::fs::write(
        &ctx_path,
        r#"{
          "package":      {"title":"Plain","notes":"Bar","publisher":"Agency"},
          "resource":     {},
          "dataset_info": {
            "/projection/title": {"value": "Forced via dataset_info", "force": true}
          }
        }"#,
    )
    .unwrap();
    let mut cmd = wrk.command("profile");
    cmd.arg("in.csv")
        .arg("--initial-context")
        .arg(ctx_path.to_str().unwrap());
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "in.csv.metadata.json");
    assert_eq!(
        out.pointer("/projection/title").and_then(|v| v.as_str()),
        Some("Forced via dataset_info"),
        "dataset_info force=true must beat inferred: {out:#}"
    );
}

#[test]
fn profile_validate_catalog_runs_catalog_overlay() {
    // With --catalog --validate, the validator picks the Catalog
    // overlay schema by @type. A minimal-but-valid Catalog (one
    // fully-populated Dataset inside) must validate clean against the
    // GSA Catalog schema — no Required-severity warnings.
    let wrk = Workdir::new("profile_validate_catalog");
    seed_geo_csv(&wrk);
    let ctx_path = wrk.path("init.json");
    std::fs::write(
        &ctx_path,
        r#"{
          "package": {
            "title":       "Catalog Test",
            "notes":       "Bar",
            "name":        "catalog-test-001",
            "publisher":   "Agency",
            "bureauCode":  ["015:11"],
            "programCode": ["015:001"],
            "contact_point": {"fn":"X","hasEmail":"x@y.gov"}
          },
          "resource": {
            "url": "https://x.gov/d.csv"
          }
        }"#,
    )
    .unwrap();
    let mut cmd = wrk.command("profile");
    cmd.arg("in.csv")
        .arg("--initial-context")
        .arg(ctx_path.to_str().unwrap())
        .arg("--catalog")
        .arg("--validate");
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "in.csv.metadata.json");
    assert_eq!(
        out.pointer("/projection/@type").and_then(|v| v.as_str()),
        Some("Catalog"),
        "--catalog must produce a Catalog envelope"
    );
    // No Required-severity warnings — Catalog overlay required keys are
    // satisfied. Recommended-severity warnings would surface as
    // best-practice nudges; this test guards the strict bar.
    let required_warnings: Vec<&Value> = out
        .get("projection_warnings")
        .and_then(|v| v.as_array())
        .map_or_default(|arr| {
            arr.iter()
                .filter(|w| w.get("severity").and_then(|s| s.as_str()) == Some("required"))
                .collect()
        });
    assert!(
        required_warnings.is_empty(),
        "expected no Required-severity schema warnings, got: {required_warnings:?}",
    );
}

// =============================================================================
// Vendored DCAT-US v3 schema bundle pin guard.
// =============================================================================

/// Recompute the SHA-256 of every file listed in
/// `resources/dcat-us-v3/MANIFEST.json` and assert each matches the
/// hash recorded in the manifest. Guards against silent edits to the
/// vendored upstream schemas — the refresh procedure in
/// `resources/dcat-us-v3/README.md` is the only blessed way to update
/// them.
#[test]
fn dcat_us_v3_bundle_pin_manifest_matches_files() {
    use std::io::Read;

    use sha2::{Digest, Sha256};

    let manifest_path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/dcat-us-v3/MANIFEST.json");
    let bundle_root = manifest_path.parent().unwrap();
    let raw = std::fs::read_to_string(&manifest_path)
        .unwrap_or_else(|e| panic!("could not read {}: {e}", manifest_path.display()));
    let manifest: serde_json::Value = serde_json::from_str(&raw).expect("manifest is valid JSON");
    // Two vendored lists, both hashed here. `files` are the schemas the
    // validator compiles; `examples` are upstream's own conformance fixtures
    // driving the gsa_conformance tests. The fixtures need the same pin
    // protection as the schemas — a fixture that drifted from the schema it
    // was authored against would quietly stop testing what it claims to.
    let mut entries: Vec<&serde_json::Value> = Vec::new();
    for key in ["files", "examples"] {
        let list = manifest
            .get(key)
            .and_then(|v| v.as_array())
            .unwrap_or_else(|| panic!("MANIFEST.json must carry an `{key}` array"));
        assert!(!list.is_empty(), "MANIFEST.json `{key}` array is empty");
        entries.extend(list);
    }

    // The hash loop below only proves that everything the manifest LISTS is
    // unchanged. It says nothing about a file on disk that the manifest omits
    // — and `load_fixtures` reads the examples DIRECTORY, not the manifest, so
    // an unlisted fixture would be exercised by gsa_conformance while sitting
    // entirely outside the pin protection this test claims to provide. Compare
    // both directions before hashing.
    {
        fn collect_json(dir: &std::path::Path, prefix: &str, out: &mut Vec<String>) {
            let Ok(rd) = std::fs::read_dir(dir) else {
                return;
            };
            for e in rd.filter_map(Result::ok) {
                let path = e.path();
                let name = e.file_name().to_string_lossy().to_string();
                if path.is_dir() {
                    collect_json(&path, &format!("{prefix}{name}/"), out);
                } else if path.extension().is_some_and(|x| x == "json") {
                    out.push(format!("{prefix}{name}"));
                }
            }
        }
        let mut on_disk: Vec<String> = Vec::new();
        collect_json(
            &bundle_root.join("definitions"),
            "definitions/",
            &mut on_disk,
        );
        collect_json(&bundle_root.join("examples"), "examples/", &mut on_disk);
        on_disk.sort();

        let mut listed: Vec<String> = entries
            .iter()
            .filter_map(|e| e.get("path").and_then(|v| v.as_str()).map(str::to_string))
            .collect();
        listed.sort();

        let unlisted: Vec<&String> = on_disk.iter().filter(|p| !listed.contains(p)).collect();
        assert!(
            unlisted.is_empty(),
            "vendored file(s) on disk but absent from MANIFEST.json, so unprotected by the pin \
             (and, under examples/, silently exercised by gsa_conformance): {unlisted:?}",
        );
        let missing: Vec<&String> = listed.iter().filter(|p| !on_disk.contains(p)).collect();
        assert!(
            missing.is_empty(),
            "MANIFEST.json lists file(s) that are not on disk: {missing:?}",
        );
    }

    for entry in entries {
        let rel_path = entry
            .get("path")
            .and_then(|v| v.as_str())
            .expect("each file entry must carry a `path`");
        let want_sha = entry
            .get("sha256")
            .and_then(|v| v.as_str())
            .expect("each file entry must carry a `sha256`");

        let abs_path = bundle_root.join(rel_path);
        let mut f = std::fs::File::open(&abs_path)
            .unwrap_or_else(|e| panic!("could not open vendored file {}: {e}", abs_path.display()));
        let mut hasher = Sha256::new();
        let mut buf = [0u8; 64 * 1024];
        loop {
            let n = f.read(&mut buf).unwrap_or_else(|e| {
                panic!("could not read vendored file {}: {e}", abs_path.display())
            });
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        let got: String = hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(
            got, want_sha,
            "SHA-256 mismatch for vendored DCAT-US v3 schema `{rel_path}`: re-vendor via \
             resources/dcat-us-v3/README.md procedure or restore the file"
        );
    }
}

// =========================================================================
// External validator trust gate (Roborev #2509)
// =========================================================================
// The `validation.external` block can spawn arbitrary commands. Bundled
// profiles are vetted at qsv release time and run frictionlessly; file-
// loaded profiles must opt in via `--allow-external-validator`. These
// tests lock in the gate so a future refactor can't silently regress
// the security boundary.

/// Write a minimal profile YAML to the workdir that declares a
/// stderr-emitting `validation.external` command (so we can both
/// confirm the spawn happened and see the parsed finding). Returns
/// the path the test should pass via `--profile`.
fn write_external_validator_profile(wrk: &Workdir, label: &str) -> std::path::PathBuf {
    // sh -c '...; exit 1' is portable on macOS and Linux CI runners.
    // The findings include a recognizable marker string so the test
    // can verify the validator actually ran.
    let yaml = format!(
        r#"name: ext-gate-test
dataset:
  type: Dataset
  fields:
    - path: title
      template: "{{{{ pkg.title | default('Untitled') }}}}"
validation:
  enabled: false
  external:
    command: "sh"
    args: ["-c", "echo SPAWNED-{label} 1>&2; exit 1"]
    label: "{label}"
    default_severity: "recommended"
"#
    );
    let path = wrk.path("ext-gate.yaml");
    std::fs::write(&path, yaml).expect("write ext-gate.yaml");
    path
}

#[cfg(unix)]
#[test]
fn external_validator_gated_for_file_loaded_profile_without_flag() {
    let wrk = Workdir::new("ext_gate_file_no_flag");
    let src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/golden/nyc-311-subset.csv");
    std::fs::copy(&src, wrk.path("in.csv")).expect("copy fixture");
    let yaml_path = write_external_validator_profile(&wrk, "fake-validator");

    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--profile",
        yaml_path.to_str().unwrap(),
        "--validate",
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    let warnings = out
        .get("projection_warnings")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    // The gate warning must be present.
    let gate_warning = warnings.iter().find(|w| {
        w.get("field").and_then(|v| v.as_str()) == Some("external_validate")
            && w.get("message").and_then(|v| v.as_str()).is_some_and(|m| {
                m.contains("was NOT run") && m.contains("--allow-external-validator")
            })
    });
    assert!(
        gate_warning.is_some(),
        "file-loaded profile must emit the gate warning explaining the opt-in; got warnings: \
         {warnings:#?}"
    );

    // The validator must NOT have spawned — no SPAWNED- marker anywhere.
    let any_spawn_evidence = warnings.iter().any(|w| {
        w.get("message")
            .and_then(|v| v.as_str())
            .is_some_and(|m| m.contains("SPAWNED-"))
    });
    assert!(
        !any_spawn_evidence,
        "validator command must NOT have been spawned without --allow-external-validator; got \
         warnings: {warnings:#?}"
    );
}

#[cfg(unix)]
#[test]
fn external_validator_runs_for_file_loaded_profile_with_flag() {
    let wrk = Workdir::new("ext_gate_file_with_flag");
    let src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/golden/nyc-311-subset.csv");
    std::fs::copy(&src, wrk.path("in.csv")).expect("copy fixture");
    let yaml_path = write_external_validator_profile(&wrk, "fake-validator");

    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--profile",
        yaml_path.to_str().unwrap(),
        "--validate",
        "--allow-external-validator",
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    let warnings = out
        .get("projection_warnings")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    // The gate warning must NOT be present.
    let any_gate_warning = warnings.iter().any(|w| {
        w.get("message")
            .and_then(|v| v.as_str())
            .is_some_and(|m| m.contains("was NOT run") && m.contains("--allow-external-validator"))
    });
    assert!(
        !any_gate_warning,
        "opt-in flag must skip the gate warning; got warnings: {warnings:#?}"
    );

    // Validator output must surface with the `<label>: <line>` format
    // and the stable `external_validate` field.
    let finding = warnings.iter().find(|w| {
        w.get("field").and_then(|v| v.as_str()) == Some("external_validate")
            && w.get("message")
                .and_then(|v| v.as_str())
                .is_some_and(|m| m == "fake-validator: SPAWNED-fake-validator")
    });
    assert!(
        finding.is_some(),
        "validator must have spawned and produced a finding; got warnings: {warnings:#?}"
    );
}

#[cfg(unix)]
#[test]
fn external_validator_strict_fails_on_file_loaded_findings() {
    // With --strict AND --allow-external-validator, non-Info
    // findings (Recommended/Required) from an external validator
    // must fail the command the same way schema violations do.
    let wrk = Workdir::new("ext_gate_strict");
    let src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/golden/nyc-311-subset.csv");
    std::fs::copy(&src, wrk.path("in.csv")).expect("copy fixture");
    let yaml_path = write_external_validator_profile(&wrk, "fake-validator");

    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--profile",
        yaml_path.to_str().unwrap(),
        "--validate",
        "--allow-external-validator",
        "--strict",
        "-o",
        "out.json",
    ]);
    let got_err = wrk.output_stderr(&mut cmd);
    assert!(
        got_err.contains("external validator finding"),
        "strict mode must surface the external validator failure: got `{got_err}`"
    );
}

#[test]
fn external_validator_embedded_profile_skips_gate_warning() {
    // Embedded profiles (Croissant ships `validation.external` for
    // mlcroissant) MUST NOT emit the file-loaded gate warning. The
    // mlcroissant binary itself may or may not be installed on CI;
    // either outcome is acceptable here — we're locking in that the
    // gate doesn't accidentally apply to vetted bundled profiles.
    let wrk = Workdir::new("ext_gate_embedded");
    let src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/golden/nyc-311-subset.csv");
    std::fs::copy(&src, wrk.path("in.csv")).expect("copy fixture");

    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--profile",
        "croissant",
        "--validate",
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    let warnings = out
        .get("projection_warnings")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let gate_warning_present = warnings.iter().any(|w| {
        w.get("message")
            .and_then(|v| v.as_str())
            .is_some_and(|m| m.contains("was NOT run") && m.contains("--allow-external-validator"))
    });
    assert!(
        !gate_warning_present,
        "embedded profile must not trip the file-loaded gate; got warnings: {warnings:#?}"
    );
}

// ---------------------------------------------------------------------
// DCAT-US v3 conformance guards
// ---------------------------------------------------------------------

#[test]
fn strict_does_not_abort_on_recommended_only_findings() {
    // Companion to `strict_fails_command_on_violation`. --strict now
    // gates on Required severity, so without this the other test could
    // pass for the wrong reason: any regression that made EVERY
    // finding Required (or that reverted the gate to "non-empty")
    // would still look green over there.
    //
    // A bogus top-level key trips the unknown-key lint, which is
    // Recommended by construction. The command must still succeed and
    // still report it.
    let wrk = Workdir::new("strict_recommended_only");
    seed_geo_csv(&wrk);
    let ctx_path = wrk.path("init.json");
    std::fs::write(
        &ctx_path,
        r#"{
            "package": {
                "title":         "Valid Dataset",
                "notes":         "Mandatory slots all populated.",
                "name":          "valid-dataset",
                "publisher":     "Demo Agency",
                "contact_point": {"fn": "Jane Doe", "hasEmail": "jane@example.gov"}
            },
            "dataset_info": {
                "/projection/totallyNotAV3Property": "tripwire"
            }
        }"#,
    )
    .unwrap();
    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--initial-context",
        ctx_path.to_str().unwrap(),
        "--validate",
        "--strict",
        "-o",
        "out.json",
    ]);
    // Must NOT abort: the only finding is Recommended.
    wrk.assert_success(&mut cmd);

    let out = read_output(&wrk, "out.json");
    let warnings = out
        .get("projection_warnings")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    assert!(
        warnings.iter().any(|w| {
            w.get("field").and_then(|v| v.as_str()) == Some("totallyNotAV3Property")
                && w.get("severity").and_then(|v| v.as_str()) == Some("recommended")
        }),
        "unknown key must surface as a Recommended finding, got: {warnings:#?}",
    );
}

#[test]
fn unknown_key_lint_flags_undeclared_properties() {
    // The GSA bundle sets `additionalProperties` nowhere, so an
    // undeclared key validates silently. This lint is the only thing
    // that reports it — the pre-conformance `dcat:describedBy` /
    // `dcat:versionNotes` / dead-`@context` bugs all lived in exactly
    // this blind spot.
    let wrk = Workdir::new("unknown_key_lint");
    seed_geo_csv(&wrk);
    let ctx_path = wrk.path("init.json");
    std::fs::write(
        &ctx_path,
        r#"{
            "package": {
                "title":         "Lint Subject",
                "notes":         "n",
                "name":          "lint-subject",
                "contact_point": {"fn": "J", "hasEmail": "j@example.gov"}
            },
            "dataset_info": {
                "/projection/dct:title":   "wrong namespace",
                "/projection/describedByType": "removed upstream"
            }
        }"#,
    )
    .unwrap();
    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--initial-context",
        ctx_path.to_str().unwrap(),
        "--validate",
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let fields: Vec<String> = out
        .get("projection_warnings")
        .and_then(|v| v.as_array())
        .map_or_default(|a| {
            a.iter()
                .filter_map(|w| w.get("field").and_then(|v| v.as_str()).map(str::to_string))
                .collect()
        });
    for expected in ["dct:title", "describedByType"] {
        assert!(
            fields.iter().any(|f| f == expected),
            "lint must flag `{expected}`, got fields: {fields:?}",
        );
    }
}

#[test]
fn unknown_key_lint_allows_deliberate_qsv_extensions() {
    // Mutation guard for the test above: the lint must not fire on the
    // five keys qsv emits on purpose. Without this, tightening the
    // allowlist to nothing would still leave the lint test green.
    let wrk = Workdir::new("unknown_key_allowlist");
    seed_geo_csv(&wrk);
    let ic_src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/dcat-init-context.json");
    std::fs::copy(&ic_src, wrk.path("ic.json")).expect("copy ic");
    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--initial-context",
        "ic.json",
        "--validate",
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let projection = out.get("projection").expect("projection");
    // The fixture really does exercise the extensions we're asserting
    // are tolerated — otherwise this passes vacuously.
    for ext in [
        "dcat-us:bureauCode",
        "dcat-us:programCode",
        "dcat-us:accessLevel",
    ] {
        assert!(
            projection.get(ext).is_some(),
            "fixture must emit `{ext}` for this test to mean anything",
        );
    }
    assert!(
        out.get("projection_warnings").is_none(),
        "deliberate qsv extensions must not trip the lint, got: {:?}",
        out.get("projection_warnings"),
    );
}

#[test]
fn dcat_us_v3_profile_paths_match_the_vendored_schema() {
    // Static counterpart to the runtime unknown-key lint.
    //
    // The lint only sees keys that a given run actually emits, so a
    // misnamed field sitting behind an `emit_when` no fixture triggers
    // would never be reported. This walks every `path:` the profile
    // declares and checks it against the vendored definitions, so an
    // upstream rename or removal (as happened to `inSeries`) fails
    // here the moment the bundle is refreshed, not whenever some
    // fixture happens to populate the slot.
    fn declared(def: &str) -> std::collections::HashSet<String> {
        let raw = std::fs::read_to_string(
            std::env::current_dir()
                .unwrap()
                .join(format!("resources/dcat-us-v3/definitions/{def}.json")),
        )
        .expect("read definition");
        let schema: Value = serde_json::from_str(&raw).expect("parse definition");
        schema
            .get("properties")
            .and_then(|p| p.as_object())
            .map_or_default(|p| p.keys().cloned().collect())
    }

    // Mirrors dcat_validate::EXTENSION_KEYS.
    const EXTENSIONS: &[&str] = &[
        "dcat-us:bureauCode",
        "dcat-us:programCode",
        "dcat-us:accessLevel",
        "qsv:sourcePath",
        "csvw:tableSchema",
    ];

    let yaml = std::fs::read_to_string(
        std::env::current_dir()
            .unwrap()
            .join("resources/profiles/dcat-us-v3.yaml"),
    )
    .expect("read profile");

    let dataset_props = declared("Dataset");
    let dist_props = declared("Distribution");

    // The `distribution:` block starts the Distribution field list;
    // everything before it belongs to `dataset:`.
    let split = yaml
        .find("\ndistribution:")
        .expect("profile must declare a distribution block");
    let mut checked = 0_usize;
    for (section, props, label) in [
        (&yaml[..split], &dataset_props, "Dataset"),
        (&yaml[split..], &dist_props, "Distribution"),
    ] {
        for line in section.lines() {
            let trimmed = line.trim();
            let Some(rest) = trimmed.strip_prefix("- path: \"") else {
                continue;
            };
            let Some(path) = rest.strip_suffix('"') else {
                continue;
            };
            if EXTENSIONS.contains(&path) {
                checked += 1;
                continue;
            }
            assert!(
                props.contains(path),
                "profile declares `{path}` but DCAT-US v3 {label} has no such property. Either \
                 the property was renamed/removed upstream, or it belongs in the extension \
                 allowlist.",
            );
            checked += 1;
        }
    }
    // Guard against the loop silently matching nothing (e.g. if the
    // YAML indentation style changes) and passing vacuously.
    assert!(
        checked > 30,
        "expected to check 30+ declared paths, only saw {checked} — the parser is probably not \
         matching the YAML any more",
    );
}

#[test]
fn overlay_rejects_malformed_bureau_code() {
    // `dcat-us:bureauCode` is not a GSA property; it only validates
    // because qsv-overlay-dataset.json declares it with an
    // `^[0-9]{3}:[0-9]{2}$` pattern. Since it is also on the lint's
    // extension allowlist, a broken overlay would leave it completely
    // unchecked and nothing else would notice.
    let wrk = Workdir::new("overlay_bureau_code");
    seed_geo_csv(&wrk);
    let ctx_path = wrk.path("init.json");
    std::fs::write(
        &ctx_path,
        r#"{
            "package": {
                "title":         "Bad Codes",
                "notes":         "n",
                "name":          "bad-codes",
                "contact_point": {"fn": "J", "hasEmail": "j@example.gov"},
                "bureauCode":    ["not-a-bureau-code"]
            }
        }"#,
    )
    .unwrap();
    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--initial-context",
        ctx_path.to_str().unwrap(),
        "--validate",
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let warnings = out
        .get("projection_warnings")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    assert!(
        warnings.iter().any(|w| {
            w.get("field")
                .and_then(|v| v.as_str())
                .is_some_and(|f| f.starts_with("dcat-us:bureauCode"))
        }),
        "overlay pattern must reject a malformed bureauCode, got: {warnings:#?}",
    );
}

#[test]
fn severity_is_class_qualified_not_name_qualified() {
    // `modified` is Recommended on Dataset but Mandatory on
    // CatalogRecord. A flat property-name index would take the
    // strongest level found anywhere in the bundle and escalate an
    // ordinary Dataset date problem to Required — which under
    // --strict aborts the run. Severity must be resolved against the
    // class that actually owns the path.
    let wrk = Workdir::new("severity_class_qualified");
    seed_geo_csv(&wrk);
    let ctx_path = wrk.path("init.json");
    std::fs::write(
        &ctx_path,
        r#"{
            "package": {
                "title":         "T",
                "notes":         "n",
                "name":          "id",
                "contact_point": {"fn": "J", "hasEmail": "j@example.gov"}
            },
            "dataset_info": { "/projection/modified": "not-a-real-timestamp" }
        }"#,
    )
    .unwrap();
    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--initial-context",
        ctx_path.to_str().unwrap(),
        "--validate",
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let warnings = out
        .get("projection_warnings")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let modified = warnings
        .iter()
        .find(|w| w.get("field").and_then(|v| v.as_str()) == Some("modified"))
        .expect("bad `modified` format must be reported at all");
    assert_eq!(
        modified.get("severity").and_then(|v| v.as_str()),
        Some("recommended"),
        "Dataset.modified is Recommended; CatalogRecord's Mandatory `modified` must not leak \
         across classes. Got: {modified:#?}",
    );
}

#[test]
fn validate_asserts_string_formats() {
    // JSON Schema 2020-12 treats `format` as an annotation by
    // default, so without `should_validate_formats(true)` a malformed
    // date-time passes here while data.gov's own validator rejects
    // it — which is exactly what happened to a naive
    // `2024-12-15T08:30:00` before this was switched on.
    let wrk = Workdir::new("validate_formats");
    seed_geo_csv(&wrk);
    let ctx_path = wrk.path("init.json");
    std::fs::write(
        &ctx_path,
        r#"{
            "package": {
                "title":         "T",
                "notes":         "n",
                "name":          "id",
                "contact_point": {"fn": "J", "hasEmail": "j@example.gov"}
            },
            "dataset_info": { "/projection/issued": "15-12-2024" }
        }"#,
    )
    .unwrap();
    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--initial-context",
        ctx_path.to_str().unwrap(),
        "--validate",
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let warnings = out
        .get("projection_warnings")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    assert!(
        warnings
            .iter()
            .any(|w| w.get("field").and_then(|v| v.as_str()) == Some("issued")),
        "a malformed `issued` must be reported — format assertion is off if it is not. Got: \
         {warnings:#?}",
    );
}

#[test]
fn distribution_modified_is_normalized_to_utc_zulu() {
    // Migration Steps 12/15. CKAN's `last_modified` is an offset-less
    // datetime, which matches none of the forms the v3 schema accepts
    // (date-time, date, YYYY, YYYY-MM). data.gov's validator rejected
    // exactly this value; qsv now stamps the Z.
    let wrk = Workdir::new("dist_modified_zulu");
    seed_geo_csv(&wrk);
    let ctx_path = wrk.path("init.json");
    std::fs::write(
        &ctx_path,
        r#"{
            "package": {
                "title":         "T",
                "notes":         "n",
                "name":          "id",
                "contact_point": {"fn": "J", "hasEmail": "j@example.gov"}
            },
            "resource": { "last_modified": "2024-12-15T08:30:00" }
        }"#,
    )
    .unwrap();
    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--initial-context",
        ctx_path.to_str().unwrap(),
        "--validate",
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    assert_eq!(
        out.pointer("/projection/distribution/0/modified")
            .and_then(|v| v.as_str()),
        Some("2024-12-15T08:30:00Z"),
    );
    assert!(
        out.get("projection_warnings").is_none(),
        "normalized timestamp must validate cleanly, got: {:?}",
        out.get("projection_warnings"),
    );
}

#[test]
fn iso_8601_interval_in_modified_does_not_abort_strict() {
    // `metadata_modified: "R/P1Y"` is exactly the shape migration
    // Step 1 says agencies are moving away from, so it is common real
    // input from legacy CKAN instances.
    //
    // `sanitize_iso_8601_interval` returns minijinja UNDEFINED for it.
    // When `dcat_us_date` took a `&str`, minijinja could not coerce
    // that and raised "invalid operation: value is not a string",
    // which `emit_field` reports at Required severity — and once
    // --strict began gating on Required, that aborted the whole
    // command over one optional date. The field must simply be
    // omitted.
    let wrk = Workdir::new("interval_modified_strict");
    seed_geo_csv(&wrk);
    let ctx_path = wrk.path("init.json");
    std::fs::write(
        &ctx_path,
        r#"{
            "package": {
                "title":             "T",
                "notes":             "n",
                "name":              "id",
                "contact_point":     {"fn": "J", "hasEmail": "j@example.gov"},
                "metadata_modified": "R/P1Y"
            }
        }"#,
    )
    .unwrap();
    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--initial-context",
        ctx_path.to_str().unwrap(),
        "--validate",
        "--strict",
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    assert!(
        out.pointer("/projection/modified").is_none(),
        "an interval must be suppressed, not emitted: {out:#}",
    );
    assert!(
        out.get("projection_warnings").is_none(),
        "suppressing an interval must not warn, got: {:?}",
        out.get("projection_warnings"),
    );
}

#[test]
fn date_normalization_preserves_fractional_seconds() {
    // Stamping the UTC Z must not cost precision: a fixed
    // "%Y-%m-%dT%H:%M:%SZ" format silently truncated
    // `...T08:30:00.123456` to `...T08:30:00Z`.
    let wrk = Workdir::new("frac_seconds");
    seed_geo_csv(&wrk);
    let ctx_path = wrk.path("init.json");
    std::fs::write(
        &ctx_path,
        r#"{
            "package": {
                "title":         "T",
                "notes":         "n",
                "name":          "id",
                "contact_point": {"fn": "J", "hasEmail": "j@example.gov"}
            },
            "resource": { "last_modified": "2024-12-15T08:30:00.123456" }
        }"#,
    )
    .unwrap();
    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--initial-context",
        ctx_path.to_str().unwrap(),
        "--validate",
        "--strict",
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    assert_eq!(
        out.pointer("/projection/distribution/0/modified")
            .and_then(|v| v.as_str()),
        Some("2024-12-15T08:30:00.123456Z"),
    );
}

#[test]
fn third_party_notices_pin_matches_the_manifest() {
    // The pin lives in three places: MANIFEST.json (source of truth)
    // and two spellings in THIRD_PARTY_NOTICES.md — a short 7-char
    // form in the summary table and the full SHA in the detail
    // section. The existing pin test re-hashes the vendored files but
    // says nothing about the notices, so a refresh that updates the
    // manifest leaves SHIPPED PROVENANCE pointing at the previous
    // commit, which is a licensing/attribution claim rather than a
    // cosmetic one. This closes that gap.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest: Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("resources/dcat-us-v3/MANIFEST.json"))
            .expect("read MANIFEST.json"),
    )
    .expect("MANIFEST.json is valid JSON");
    let commit = manifest
        .get("commit")
        .and_then(|v| v.as_str())
        .expect("MANIFEST.json must carry a `commit`");
    let short = &commit[..7];

    let notices = std::fs::read_to_string(root.join("THIRD_PARTY_NOTICES.md"))
        .expect("read THIRD_PARTY_NOTICES.md");
    assert!(
        notices.contains(commit),
        "THIRD_PARTY_NOTICES.md must cite the full pinned commit `{commit}`",
    );
    // The short form needs its OWN anchored assertion. A bare
    // `contains(short)` is vacuous: the short SHA is a prefix of the
    // full one, so the detail section alone satisfies it and a stale
    // summary table sails through — which is the exact drift this
    // test exists to catch. Match the table cell instead.
    let table_cell = format!("commit `{short}`");
    assert!(
        notices.contains(&table_cell),
        "THIRD_PARTY_NOTICES.md's summary table must cite the short pinned commit as \
         `{table_cell}`",
    );
}

#[test]
fn profile_dcat_us_v3_splits_comma_separated_codes() {
    // CKAN also stores bureauCode/programCode as comma-separated strings;
    // the dcat-us-v3 templates split them with Python's `str.split`.
    let wrk = Workdir::new("profile_dcat_us_v3_split_codes");
    seed_geo_csv(&wrk);

    let ctx_path = wrk.path("init.json");
    std::fs::write(
        &ctx_path,
        r#"{"package": {"title": "T", "notes": "N", "name": "t",
            "bureauCode": "015:11, 015:12", "programCode": "015:000"}}"#,
    )
    .unwrap();

    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--initial-context",
        ctx_path.to_str().unwrap(),
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");

    assert_eq!(
        out.pointer("/projection/dcat-us:bureauCode"),
        Some(&serde_json::json!(["015:11", "015:12"])),
        "{out:#}"
    );
    assert_eq!(
        out.pointer("/projection/dcat-us:programCode"),
        Some(&serde_json::json!(["015:000"])),
        "{out:#}"
    );
}

// =========================================================================
// Stats-derived DCAT-US v3 properties (derive.rs) and the inferred tier
// =========================================================================

/// 6-row event log: DateTime-only temporal columns, an all-empty
/// column, a 2-value enumeration, a unique id.
fn seed_events_csv(wrk: &Workdir) {
    wrk.create(
        "in.csv",
        vec![
            svec!["id", "opened", "status", "lat", "lon", "photo"],
            svec![
                "1",
                "2024-03-01 08:15:00",
                "Open",
                "40.7128",
                "-74.0060",
                ""
            ],
            svec![
                "2",
                "2024-03-01 08:45:00",
                "Closed",
                "40.7130",
                "-74.0050",
                ""
            ],
            svec![
                "3",
                "2024-03-02 13:00:00",
                "Open",
                "40.7200",
                "-74.0100",
                ""
            ],
            svec![
                "4",
                "2024-03-04 09:30:00",
                "Closed",
                "40.7150",
                "-74.0020",
                ""
            ],
            svec![
                "5",
                "2024-03-05 17:05:00",
                "Open",
                "40.7110",
                "-74.0080",
                ""
            ],
            svec![
                "6",
                "2024-03-09 11:20:00",
                "Open",
                "40.7190",
                "-74.0030",
                ""
            ],
        ],
    );
}

fn profile_projection(wrk: &Workdir, extra: &[&str]) -> Value {
    let mut cmd = wrk.command("profile");
    cmd.args(["in.csv", "-o", "out.json"]).args(extra);
    wrk.assert_success(&mut cmd);
    read_output(wrk, "out.json")
}

fn warnings_for<'a>(out: &'a Value, field: &str) -> Vec<&'a Value> {
    out["projection_warnings"]
        .as_array()
        .map_or_default(|a| a.iter().filter(|w| w["field"] == field).collect())
}

#[test]
fn profile_temporal_covers_datetime_only_columns() {
    // Regression: temporal_from_dpps read only DATE_FIELDS, so a dataset
    // whose dates are all timestamps got no `temporal` at all.
    let wrk = Workdir::new("profile_temporal_datetime_only");
    seed_events_csv(&wrk);
    let out = profile_projection(&wrk, &[]);
    assert_eq!(
        out.pointer("/projection/temporal/0/startDate")
            .and_then(Value::as_str),
        Some("2024-03-01T08:15:00+00:00")
    );
    assert_eq!(
        out.pointer("/projection/temporal/0/endDate")
            .and_then(Value::as_str),
        Some("2024-03-09T11:20:00+00:00")
    );
    // Irregular events: the recording precision (whole minutes), not
    // the smallest gap between two events (a sampling accident).
    assert_eq!(out["projection"]["temporalResolution"], "PT1M");
    // Event timestamps are not an update schedule.
    assert!(out["projection"].get("accrualPeriodicity").is_none());
}

#[test]
fn profile_generated_description_is_disclosed_and_flagged() {
    let wrk = Workdir::new("profile_generated_description");
    seed_events_csv(&wrk);
    let out = profile_projection(&wrk, &[]);
    let desc = out["projection"]["description"]
        .as_str()
        .expect("description");
    assert!(
        desc.starts_with("Tabular data (CSV) with 6 rows and 6 columns"),
        "{desc}"
    );
    // File order, not key-sorted.
    assert!(
        desc.contains("Columns: id, opened, status, lat, lon, photo."),
        "{desc}"
    );
    assert!(
        desc.ends_with(
            "WARNING: Description generated automatically by qsv profile from summary statistics; \
             not reviewed by a person. Verify before using!"
        ),
        "{desc}"
    );
    let notes = warnings_for(&out, "description");
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0]["severity"], "recommended");
    assert_eq!(out["projection_provenance"]["/description"], "inferred");
}

#[test]
fn profile_supplied_description_suppresses_fallback() {
    let wrk = Workdir::new("profile_supplied_description");
    seed_events_csv(&wrk);
    wrk.create_from_string(
        "ic.json",
        r#"{"package": {"notes": "Hand-written description."}}"#,
    );
    let out = profile_projection(&wrk, &["--initial-context", "ic.json"]);
    assert_eq!(
        out["projection"]["description"],
        "Hand-written description."
    );
    assert!(warnings_for(&out, "description").is_empty());
    assert!(
        out.pointer("/projection_provenance/~1description")
            .is_none()
    );
}

#[test]
fn profile_override_of_inferred_value_drops_review_note() {
    // A dataset_info override replaces the generated description after
    // projection; its review note and "inferred" provenance must go.
    let wrk = Workdir::new("profile_override_inferred");
    seed_events_csv(&wrk);
    wrk.create_from_string(
        "ic.json",
        r#"{"dataset_info": {"/projection/description": "Override."}}"#,
    );
    let out = profile_projection(&wrk, &["--initial-context", "ic.json"]);
    assert_eq!(out["projection"]["description"], "Override.");
    assert!(warnings_for(&out, "description").is_empty());
    assert_eq!(out["projection_provenance"]["/description"], "replaced");
}

#[test]
fn profile_quality_measurements_and_csvw_constraints() {
    let wrk = Workdir::new("profile_quality_csvw");
    seed_events_csv(&wrk);
    let out = profile_projection(&wrk, &[]);
    let qm = out["projection"]["hasQualityMeasurement"]
        .as_array()
        .expect("hasQualityMeasurement");
    let value_of = |def: &str| {
        qm.iter()
            .find(|m| m["isMeasurementOf"]["definition"] == def)
            .map(|m| m["value"].clone())
    };
    // 6 cols x 6 rows, `photo` all empty: 30/36 = 83.33%.
    assert_eq!(
        value_of("Percentage of non-empty cells in the dataset."),
        Some(json!("83.33"))
    );
    assert_eq!(
        value_of("Number of columns with no non-empty values."),
        Some(json!("1"))
    );
    // No --validate: neither the full-row duplicate scan nor RFC 4180
    // validity runs, so neither is asserted either way.
    assert!(value_of("Number of rows that exactly duplicate an earlier row.").is_none());
    assert!(
        value_of(
            "Whether the file is well-formed delimited text (consistent field counts and quoting) \
             encoded as UTF-8 (qsv validate)."
        )
        .is_none()
    );

    let schema = &out["projection"]["distribution"][0]["csvw:tableSchema"];
    let names: Vec<&str> = schema["columns"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["id", "opened", "status", "lat", "lon", "photo"]);
    assert_eq!(schema["primaryKey"], "id");
    let status = &schema["columns"][2];
    assert_eq!(status["datatype"]["format"], "^(?:Closed|Open)$");
    assert_eq!(status["required"], true);
    assert!(schema["columns"][5].get("required").is_none());
    // lat carries 4 decimals but lon only 3 (`-74.0060` is -74.006):
    // the coarser east-west axis bounds the resolution,
    // 111 320 m * cos(40.71°) * 10^-3 = 84.4 m.
    assert_eq!(
        out["projection"]["distribution"][0]["spatialResolutionInMeters"],
        "84.4"
    );
}

#[test]
fn profile_utf8_and_validity_only_with_validate() {
    let wrk = Workdir::new("profile_rfc4180_validate");
    seed_events_csv(&wrk);
    let plain = profile_projection(&wrk, &[]);
    let dist = &plain["projection"]["distribution"][0];
    assert!(dist.get("conformsTo").is_none());
    assert!(dist.get("characterEncoding").is_none());

    let validated = profile_projection(&wrk, &["--validate"]);
    let dist = &validated["projection"]["distribution"][0];
    // qsv validate is lenient (LF endings, any delimiter), so passing it
    // proves UTF-8 + well-formedness, never strict RFC 4180.
    assert!(dist.get("conformsTo").is_none(), "{:?}", dist["conformsTo"]);
    assert_eq!(dist["characterEncoding"], json!(["UTF-8"]));
    let qm = validated["projection"]["hasQualityMeasurement"]
        .as_array()
        .unwrap();
    assert!(qm.iter().any(|m| m["isMeasurementOf"]["inDimension"]
        == "http://www.w3.org/2016/05/ldqd#syntacticValidity" // DevSkim: ignore DS137138
        && m["value"] == "true"));
    assert!(qm.iter().any(|m| m["isMeasurementOf"]["inDimension"]
        == "http://www.w3.org/2016/05/ldqd#conciseness" // DevSkim: ignore DS137138
        && m["value"] == "0"));
}

#[test]
fn profile_tsv_is_not_declared_rfc4180() {
    let wrk = Workdir::new("profile_tsv_rfc4180");
    wrk.create_from_string("in.tsv", "id\tname\n1\tAlpha\n2\tBravo\n3\tCharlie\n");
    let mut cmd = wrk.command("profile");
    cmd.args(["in.tsv", "--validate", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let dist = &out["projection"]["distribution"][0];
    // Well-formed and UTF-8; never claimed as RFC 4180.
    assert_eq!(dist["characterEncoding"], json!(["UTF-8"]));
    assert!(dist.get("conformsTo").is_none(), "{:?}", dist["conformsTo"]);
    // The SQL backend reads the resolved tab delimiter: 2 columns.
    assert_eq!(
        dist["csvw:tableSchema"]["columns"].as_array().map(Vec::len),
        Some(2)
    );
}

#[test]
fn profile_no_headers_keeps_column_identities_aligned() {
    let wrk = Workdir::new("profile_no_headers_align");
    wrk.create_from_string("in.csv", "red,cat\nblue,dog\nred,dog\n");
    let out = profile_projection(&wrk, &["--no-headers"]);
    let cols = out["projection"]["distribution"][0]["csvw:tableSchema"]["columns"]
        .as_array()
        .unwrap();
    assert_eq!(cols[0]["name"], "0");
    assert_eq!(cols[0]["datatype"]["format"], "^(?:blue|red)$");
    assert_eq!(cols[1]["name"], "1");
    assert_eq!(cols[1]["datatype"]["format"], "^(?:cat|dog)$");
    let desc = out["projection"]["description"].as_str().unwrap();
    assert!(desc.contains("Columns: 0, 1."), "{desc}");
}

#[test]
fn profile_no_headers_croissant_frequency_uses_stats_identities() {
    let wrk = Workdir::new("profile_no_headers_croissant_freq");
    wrk.create_from_string("in.csv", "red,cat\nblue,dog\nred,dog\n");
    let out = profile_projection(
        &wrk,
        &[
            "--no-headers",
            "--profile",
            "croissant",
            "--croissant-frequency",
        ],
    );
    let text = serde_json::to_string(&out["projection"]).unwrap();
    // Column 0's histogram is present and holds column 0's values.
    let rs: Vec<&Value> = out["projection"]["recordSet"]
        .as_array()
        .map_or_default(|a| a.iter().collect());
    let freq0 = rs
        .iter()
        .find(|r| {
            r["@id"]
                .as_str()
                .is_some_and(|id| id.ends_with("0-frequency"))
        })
        .unwrap_or_else(|| panic!("no column-0 frequency RecordSet: {text}"));
    let s0 = serde_json::to_string(freq0).unwrap();
    assert!(s0.contains("red") && !s0.contains("cat"), "{s0}");
}

#[test]
fn profile_duplicate_rows_compare_text_not_inferred_values() {
    let wrk = Workdir::new("profile_dupes_text");
    wrk.create_from_string("in.csv", "code\n001\n1\n01\n");
    let out = profile_projection(&wrk, &["--validate"]);
    let qm = out["projection"]["hasQualityMeasurement"]
        .as_array()
        .unwrap();
    let dupes = qm
        .iter()
        .find(|m| {
            m["isMeasurementOf"]["definition"]
                == "Number of rows that exactly duplicate an earlier row."
        })
        .map(|m| m["value"].clone());
    assert_eq!(dupes, Some(json!("0")));
}

#[test]
fn profile_daily_series_infers_accrual_periodicity() {
    let wrk = Workdir::new("profile_daily_series");
    let mut rows = vec![svec!["date", "reading"]];
    for d in 1..=20 {
        rows.push(vec![format!("2024-01-{d:02}"), format!("{}", 10 + d % 3)]);
    }
    wrk.create("in.csv", rows);
    let out = profile_projection(&wrk, &[]);
    assert_eq!(out["projection"]["accrualPeriodicity"], "daily");
    assert_eq!(out["projection"]["temporalResolution"], "P1D");
    assert_eq!(
        out["projection_provenance"]["/accrualPeriodicity"],
        "inferred"
    );
}

/// The `accrualPeriodicity` profile infers for a one-column series of
/// `dates` (`Null` when it asserts none).
fn accrual_for(name: &str, dates: &[String]) -> serde_json::Value {
    let wrk = Workdir::new(name);
    let mut rows = vec![svec!["date", "reading"]];
    for (i, d) in dates.iter().enumerate() {
        rows.push(vec![d.clone(), (i % 3).to_string()]);
    }
    wrk.create("in.csv", rows);
    profile_projection(&wrk, &[])["projection"]["accrualPeriodicity"].clone()
}

#[test]
fn profile_accrual_periodicity_documented_thresholds() {
    // Pins what the USAGE/wiki document: at least 4 distinct dates, at
    // least 90% of the gaps one exact calendar step, and only the 8
    // mapped steps.
    let days =
        |ds: &[u32]| -> Vec<String> { ds.iter().map(|d| format!("2024-01-{d:02}")).collect() };
    let null = serde_json::Value::Null;

    // 3 distinct dates (2 gaps) are too few; 4 are enough.
    assert_eq!(accrual_for("accrual_three_dates", &days(&[1, 2, 3])), null);
    assert_eq!(
        accrual_for("accrual_four_dates", &days(&[1, 2, 3, 4])),
        "daily"
    );

    // 10 gaps: 9 one-day steps (90%) pass, 8 (80%) do not.
    assert_eq!(
        accrual_for(
            "accrual_share_90",
            &days(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12])
        ),
        "daily"
    );
    assert_eq!(
        accrual_for(
            "accrual_share_80",
            &days(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 11, 13])
        ),
        null
    );

    // Mapped steps.
    assert_eq!(
        accrual_for("accrual_weekly", &days(&[1, 8, 15, 22, 29])),
        "weekly"
    );
    let months = |ms: &[(u32, u32)]| -> Vec<String> {
        ms.iter().map(|(y, m)| format!("{y}-{m:02}-01")).collect()
    };
    assert_eq!(
        accrual_for(
            "accrual_quarterly",
            &months(&[(2023, 1), (2023, 4), (2023, 7), (2023, 10), (2024, 1)])
        ),
        "quarterly"
    );
    assert_eq!(
        accrual_for(
            "accrual_annually",
            &months(&[(2020, 1), (2021, 1), (2022, 1), (2023, 1), (2024, 1)])
        ),
        "annually"
    );

    // A regular step that is not one of the 8 (every 3 days) gets none.
    assert_eq!(
        accrual_for("accrual_every_3_days", &days(&[1, 4, 7, 10, 13])),
        null
    );
}

#[test]
fn profile_fixed_time_daily_series_is_daily_but_near_daily_is_not() {
    // A reading taken at 08:00 every day is a regular daily series.
    let wrk = Workdir::new("profile_fixed_time_daily");
    let mut rows = vec![svec!["reading_date", "value"]];
    for d in 1..=10 {
        rows.push(vec![format!("2024-05-{d:02} 08:00:00"), format!("{d}")]);
    }
    wrk.create("in.csv", rows);
    let out = profile_projection(&wrk, &[]);
    assert_eq!(out["projection"]["accrualPeriodicity"], "daily");
    // The series' step, not the hour-level recording precision (PT1H).
    assert_eq!(out["projection"]["temporalResolution"], "P1D");

    // ~27 h apart: whole-day truncation would call every gap "1 day";
    // none is an exact calendar step, so nothing is asserted.
    let wrk = Workdir::new("profile_near_daily");
    let mut rows = vec![svec!["reading_date", "value"]];
    for d in 0..10u32 {
        let total_hours = 8 + 27 * d;
        let (day, hour) = (1 + total_hours / 24, total_hours % 24);
        rows.push(vec![
            format!("2024-05-{day:02} {hour:02}:00:00"),
            format!("{d}"),
        ]);
    }
    wrk.create("in.csv", rows);
    let out = profile_projection(&wrk, &[]);
    // Guard against a vacuous pass: the column must be a datetime.
    assert_eq!(
        out.pointer("/stats/reading_date/stats/type")
            .and_then(Value::as_str),
        Some("DateTime")
    );
    assert!(
        out["projection"].get("accrualPeriodicity").is_none(),
        "{:?}",
        out["projection"]["accrualPeriodicity"]
    );

    // Mostly daily, but 2 of 9 gaps are 2 days (78% < 90%): declined.
    let wrk = Workdir::new("profile_mostly_daily");
    let mut rows = vec![svec!["reading_date", "value"]];
    for day in [1, 2, 3, 5, 6, 7, 9, 10, 11, 12] {
        rows.push(vec![format!("2024-05-{day:02}"), format!("{day}")]);
    }
    wrk.create("in.csv", rows);
    let out = profile_projection(&wrk, &[]);
    assert_eq!(
        out.pointer("/stats/reading_date/stats/type")
            .and_then(Value::as_str),
        Some("Date")
    );
    assert!(
        out["projection"].get("accrualPeriodicity").is_none(),
        "{:?}",
        out["projection"]["accrualPeriodicity"]
    );
}

#[test]
fn profile_monthly_series_uses_calendar_months() {
    let wrk = Workdir::new("profile_monthly_series");
    let mut rows = vec![svec!["report_date", "total"]];
    for m in 1..=12 {
        rows.push(vec![format!("2023-{m:02}-01"), format!("{}", m * 7)]);
    }
    wrk.create("in.csv", rows);
    let out = profile_projection(&wrk, &[]);
    // 28-31 day gaps are one calendar step, not "P28D".
    assert_eq!(out["projection"]["temporalResolution"], "P1M");
    assert_eq!(out["projection"]["accrualPeriodicity"], "monthly");
}

#[test]
fn profile_irregular_months_report_recording_precision() {
    // Month-aligned but irregular (1, 4 and 6 month gaps): no step.
    let wrk = Workdir::new("profile_irregular_months");
    wrk.create(
        "in.csv",
        vec![
            svec!["report_date", "n"],
            svec!["2024-01-01", "1"],
            svec!["2024-02-01", "2"],
            svec!["2024-06-01", "3"],
            svec!["2024-12-01", "4"],
        ],
    );
    let out = profile_projection(&wrk, &[]);
    assert_eq!(out["projection"]["temporalResolution"], "P1D");
}

#[test]
fn profile_bbox_excludes_null_island() {
    let wrk = Workdir::new("profile_null_island");
    seed_events_csv(&wrk);
    // Append a geocoder-failure row at (0, 0).
    let mut csv = wrk.read_to_string("in.csv").unwrap();
    csv.push_str("7,2024-03-10 10:00:00,Open,0,0,\n");
    wrk.create_from_string("in.csv", &csv);
    let out = profile_projection(&wrk, &[]);
    assert_eq!(
        out.pointer("/projection/spatial/0/bbox")
            .and_then(Value::as_str),
        Some(
            "POLYGON((-74.01 40.711, -74.01 40.72, -74.002 40.72, -74.002 40.711, -74.01 40.711))"
        )
    );
    let notes = warnings_for(&out, "spatial");
    assert!(
        notes.iter().any(|w| w["severity"] == "info"
            && w["message"]
                .as_str()
                .is_some_and(|m| m.starts_with("excluded 1 row(s)"))),
        "{notes:?}"
    );
}

#[cfg(feature = "whatlang")]
#[test]
fn profile_detects_content_language() {
    let wrk = Workdir::new("profile_language");
    wrk.create(
        "in.csv",
        vec![
            svec!["id", "comment"],
            svec![
                "1",
                "The water main on the corner has been leaking for three days now"
            ],
            svec![
                "2",
                "Please send someone to repair the broken streetlight near the school"
            ],
            svec![
                "3",
                "Garbage was not collected this week and the bins are overflowing"
            ],
            svec![
                "4",
                "A large pothole is damaging cars driving down the avenue every morning"
            ],
            svec![
                "5",
                "Neighbors are complaining about loud music playing late into the night"
            ],
            svec![
                "6",
                "The park benches were vandalized and need to be painted again soon"
            ],
        ],
    );
    let out = profile_projection(&wrk, &[]);
    assert_eq!(out["projection"]["language"], "en");
    assert_eq!(out["projection_provenance"]["/language"], "inferred");
}

// Identifier-like text carries no language: an all-unique `name` column of
// `n1 ... n40` is sampled in file order and was detected as Welsh.
#[cfg(feature = "whatlang")]
#[test]
fn profile_does_not_detect_a_language_in_codes() {
    let wrk = Workdir::new("profile_language_codes");
    let mut rows = vec![svec!["id", "name", "amount"]];
    for i in 1..=40 {
        rows.push(vec![i.to_string(), format!("n{i}"), (i * 10).to_string()]);
    }
    wrk.create("in.csv", rows);
    let out = profile_projection(&wrk, &[]);
    assert!(
        out["projection"].get("language").is_none(),
        "{}",
        out["projection"]["language"]
    );
}

// ---------------------------------------------------------------------------
// --locate
// ---------------------------------------------------------------------------

/// A minimal US Census Geocoder stand-in for `geographies/coordinates`:
/// north of 42.8 is Hillsborough County NH, north of 42.33 is Suffolk
/// County MA, anything else Norfolk County MA. One connection per request.
fn start_census_mock() -> (String, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
        sync::{Arc, atomic::AtomicUsize},
    };

    // Local mock-server bind address (not production code).
    let listener = TcpListener::bind("127.0.0.1:0").unwrap(); // DevSkim: ignore DS162092
    let addr = listener.local_addr().unwrap();
    let hits = Arc::new(AtomicUsize::new(0));
    let counter = hits.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut request_line = String::new();
            let _ = reader.read_line(&mut request_line);
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
            }
            let query = request_line
                .split_whitespace()
                .nth(1)
                .and_then(|path| path.split_once('?'))
                .map_or_default(|(_, q)| q.to_string());
            let param = |name: &str| -> f64 {
                query
                    .split('&')
                    .find_map(|kv| kv.strip_prefix(&format!("{name}=")))
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0.0)
            };
            let (x, y) = (param("x"), param("y"));
            let (st, stname, co, coname) = if y > 42.8 {
                ("33", "New Hampshire", "33011", "Hillsborough County")
            } else if y >= 42.33 {
                ("25", "Massachusetts", "25025", "Suffolk County")
            } else {
                ("25", "Massachusetts", "25021", "Norfolk County")
            };
            let body = json!({ "result": {
                "input": { "location": { "x": x, "y": y } },
                "geographies": {
                    "States": [{ "GEOID": st, "STATE": st, "NAME": stname }],
                    "Counties": [{ "GEOID": co, "STATE": st, "NAME": coname }],
                },
            }})
            .to_string();
            let mut stream = stream;
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: \
                 {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    (format!("http://{addr}/geocoder"), hits) // DevSkim: ignore DS137138
}

/// 80 rows downtown Boston (Suffolk), 15 in Norfolk County, 3 in New
/// Hampshire (3% — below the 5% region floor) and 2 (0, 0) placeholders.
fn seed_locate_csv(wrk: &Workdir) {
    let mut rows = vec![svec!["id", "latitude", "longitude"]];
    let mut push = |n: usize, lat: &str, lon: &str| {
        for _ in 0..n {
            let id = (rows.len()).to_string();
            rows.push(vec![id, lat.to_string(), lon.to_string()]);
        }
    };
    push(80, "42.3601", "-71.0589");
    push(15, "42.2500", "-71.1000");
    push(3, "42.9956", "-71.4548");
    push(2, "0", "0");
    wrk.create("loc.csv", rows);
}

fn census_locate_cmd(wrk: &Workdir, url: &str) -> std::process::Command {
    let mut cmd = wrk.command("profile");
    cmd.env("QSV_CENSUS_GEOCODER_URL", url)
        .env("QSV_CACHE_DIR", wrk.path("").to_string_lossy().to_string())
        .env("QSV_CENSUS_GEOCODER_RETRY_BASE_MS", "1")
        .arg("loc.csv")
        .args(["--locate", "census", "-o", "out.json"]);
    cmd
}

// needs the `qsv geocode` child process
#[cfg(feature = "geocode")]
#[test]
fn locate_census_adds_weighted_state_and_county_locations() {
    let wrk = Workdir::new("profile_locate_census");
    seed_locate_csv(&wrk);
    let (url, hits) = start_census_mock();
    let mut cmd = census_locate_cmd(&wrk, &url);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let spatial = out["projection"]["spatial"].as_array().unwrap();

    // the bbox Location stays first, gains the centroid of the valid rows
    assert!(spatial[0]["bbox"].is_string(), "{spatial:?}");
    assert_eq!(spatial[0]["centroid"]["type"], "Point");
    let lat = spatial[0]["centroid"]["coordinates"][1].as_f64().unwrap();
    let expected_lat = (80.0 * 42.3601 + 15.0 * 42.25 + 3.0 * 42.9956) / 98.0;
    assert!((lat - expected_lat).abs() < 1e-5, "{lat} vs {expected_lat}");

    // NH holds 3% of the rows: below the 5% floor, so neither it nor its
    // county is listed; Norfolk (15%) is
    let ids: Vec<&str> = spatial[1..]
        .iter()
        .map(|l| l["identifier"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["25", "25025", "25021"]);
    assert_eq!(spatial[2]["prefLabel"], "Suffolk County, Massachusetts");
    assert_eq!(spatial[2]["inScheme"]["@type"], "ConceptScheme");
    // three distinct cells, one lookup each — (0, 0) is never sent
    assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 3);
}

#[test]
fn locate_census_outage_is_noted_and_keeps_the_bbox() {
    let wrk = Workdir::new("profile_locate_census_down");
    seed_locate_csv(&wrk);
    // nothing listens on port 9 (discard): every lookup fails
    let mut cmd = census_locate_cmd(&wrk, "http://127.0.0.1:9/geocoder"); // DevSkim: ignore DS137138,DS162092
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let spatial = out["projection"]["spatial"].as_array().unwrap();
    assert_eq!(spatial.len(), 1, "{spatial:?}");
    assert!(spatial[0]["bbox"].is_string());
    let notes: Vec<&str> = out["projection_warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|w| w["field"] == "spatial")
        .filter_map(|w| w["message"].as_str())
        .collect();
    assert!(
        notes.iter().any(|m| m.contains("lookup failed")),
        "{notes:?}"
    );
    assert!(
        !notes.iter().any(|m| m.contains("no sampled coordinate")),
        "{notes:?}"
    );
}

#[test]
fn locate_off_leaves_spatial_unchanged() {
    let wrk = Workdir::new("profile_locate_off");
    seed_locate_csv(&wrk);
    let mut cmd = wrk.command("profile");
    cmd.arg("loc.csv").args(["-o", "out.json"]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let spatial = out["projection"]["spatial"].as_array().unwrap();
    assert_eq!(spatial.len(), 1);
    assert!(spatial[0].get("centroid").is_none(), "{spatial:?}");
    assert!(spatial[0].get("prefLabel").is_none(), "{spatial:?}");
}

#[test]
fn locate_rejects_an_unknown_mode() {
    let wrk = Workdir::new("profile_locate_bad_mode");
    seed_locate_csv(&wrk);
    let mut cmd = wrk.command("profile");
    cmd.arg("loc.csv").args(["--locate", "tiger"]);
    wrk.assert_err(&mut cmd);
}

// state columns resolve through viz_census, which qsvdp does not build
#[cfg(all(feature = "viz", feature = "feature_capable"))]
#[test]
fn locate_census_uses_a_state_column_without_coordinates() {
    let wrk = Workdir::new("profile_locate_state_column");
    let mut rows = vec![svec!["id", "state", "amount"]];
    for i in 0..30 {
        let st = if i < 20 {
            "MA"
        } else if i < 29 {
            "New York"
        } else {
            "36"
        };
        rows.push(vec![i.to_string(), st.to_string(), (i * 10).to_string()]);
    }
    wrk.create("st.csv", rows);
    let mut cmd = wrk.command("profile");
    // no coordinates: no lookup is made, so a dead URL proves it
    cmd.env("QSV_CENSUS_GEOCODER_URL", "http://127.0.0.1:9/geocoder") // DevSkim: ignore DS137138,DS162092
        .arg("st.csv")
        .args(["--locate", "census", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let spatial = out["projection"]["spatial"].as_array().unwrap();
    let ids: Vec<&str> = spatial
        .iter()
        .map(|l| l["identifier"].as_str().unwrap())
        .collect();
    // "New York" and "36" are the same state
    assert_eq!(ids, ["25", "36"]);
    assert_eq!(spatial[1]["prefLabel"], "New York");
}

/// `--locate census` over `rows` (a header row first), against the mock
/// `TIGERweb` county name table; the dead geocoder URL proves no
/// coordinate lookup is made. Returns the `spatial` identifiers, the
/// `spatial` Locations and the `--locate` notes.
#[cfg(all(feature = "viz", feature = "feature_capable"))]
fn locate_region_columns(name: &str, rows: Vec<Vec<String>>) -> (Vec<String>, Vec<Value>, String) {
    let wrk = Workdir::new(name);
    wrk.create("regions.csv", rows);
    let mut result = None;
    crate::test_viz_census::with_mock_tigerweb(|base, _| {
        let mut cmd = wrk.command("profile");
        cmd.env("QSV_CENSUS_GEOCODER_URL", "http://127.0.0.1:9/geocoder") // DevSkim: ignore DS137138,DS162092
            .env("QSV_CENSUS_TIGERWEB_URL", base)
            .env(
                "QSV_CACHE_DIR",
                wrk.path("cache").to_string_lossy().to_string(),
            )
            .arg("regions.csv")
            .args(["--locate", "census", "-o", "out.json"]);
        wrk.assert_success(&mut cmd);
        result = Some(read_output(&wrk, "out.json"));
    });
    let out = result.unwrap();
    let spatial = out["projection"]["spatial"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let ids = spatial
        .iter()
        // the bbox Location carries no identifier
        .map(|l| l["identifier"].as_str().unwrap_or_default().to_string())
        .collect();
    let notes = out["projection_warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|w| w["message"].as_str())
        .filter(|m| m.starts_with("--locate"))
        .collect::<Vec<_>>()
        .join("\n");
    (ids, spatial, notes)
}

/// `n` copies of a `state,county` row, ids continuing from `rows`.
#[cfg(all(feature = "viz", feature = "feature_capable"))]
fn push_rows(rows: &mut Vec<Vec<String>>, n: usize, cells: &[&str]) {
    for _ in 0..n {
        let mut row = vec![rows.len().to_string()];
        row.extend(cells.iter().map(ToString::to_string));
        rows.push(row);
    }
}

// county columns resolve through viz_census, which qsvdp does not build
#[cfg(all(feature = "viz", feature = "feature_capable"))]
#[test]
fn locate_census_resolves_county_names_within_each_rows_state() {
    let mut rows = vec![svec!["id", "State", "County"]];
    push_rows(&mut rows, 10, &["PA", "Allegheny County"]);
    // "Washington" is a county in BOTH Pennsylvania and Maryland: only the
    // row's own state can tell them apart
    push_rows(&mut rows, 6, &["Pennsylvania", "Washington"]);
    push_rows(&mut rows, 4, &["MD", "Washington County"]);
    // Baltimore County and Baltimore city share the name within Maryland
    push_rows(&mut rows, 3, &["24", "Baltimore"]);
    // not a US state, so not a US county either: unskipped, this would
    // add Hampden County, Massachusetts (2 of 25 rows)
    push_rows(&mut rows, 2, &["ON", "Hampden County"]);
    let (ids, spatial, notes) = locate_region_columns("profile_locate_county_state", rows);

    assert_eq!(ids, ["42", "24", "42003", "42125", "24043"], "{notes}");
    assert_eq!(spatial[2]["prefLabel"], "Allegheny County, Pennsylvania");
    assert_eq!(spatial[3]["prefLabel"], "Washington County, Pennsylvania");
    assert_eq!(spatial[4]["prefLabel"], "Washington County, Maryland");
    assert!(
        notes.contains("states taken from the `State` column"),
        "{notes}"
    );
    assert!(
        notes.contains("counties taken from the `County` column"),
        "{notes}"
    );
    assert!(
        notes.contains("name more than one county (e.g. `Baltimore`)"),
        "{notes}"
    );
    assert!(!notes.contains("no state column"), "{notes}");
}

#[cfg(all(feature = "viz", feature = "feature_capable"))]
#[test]
fn locate_census_takes_states_from_the_counties_without_a_state_column() {
    let mut rows = vec![svec!["id", "county_name"]];
    push_rows(&mut rows, 5, &["Allegheny County"]);
    // a 5-digit GEOID is a county too
    push_rows(&mut rows, 3, &["25013"]);
    // without a state, Washington County is ambiguous (PA and MD)
    push_rows(&mut rows, 2, &["Washington County"]);
    let (ids, spatial, notes) = locate_region_columns("profile_locate_county_only", rows);

    assert_eq!(ids, ["42", "25", "42003", "25013"], "{notes}");
    assert_eq!(spatial[0]["prefLabel"], "Pennsylvania");
    assert_eq!(spatial[3]["prefLabel"], "Hampden County, Massachusetts");
    assert!(
        notes.contains("`Washington County`") && notes.contains("no state column"),
        "{notes}"
    );
}

#[cfg(all(feature = "viz", feature = "feature_capable"))]
#[test]
fn locate_census_ignores_a_county_column_that_names_no_counties() {
    let mut rows = vec![svec!["id", "county_status"]];
    push_rows(&mut rows, 9, &["pending"]);
    push_rows(&mut rows, 1, &["Allegheny County"]);
    let (ids, _, notes) = locate_region_columns("profile_locate_county_decoy", rows);

    assert!(ids.is_empty(), "{ids:?}");
    assert!(
        notes.contains("only 10.0% of the `county_status` values name a US county"),
        "{notes}"
    );
}

// roborev 6176 #1: a state column with too few US states to LIST states
// from must still narrow each row's county to its own row's state
#[cfg(all(feature = "viz", feature = "feature_capable"))]
#[test]
fn locate_census_narrows_counties_by_a_partly_non_us_state_column() {
    let mut rows = vec![svec!["id", "state", "county"]];
    push_rows(&mut rows, 4, &["PA", "Allegheny County"]);
    // Ontario rows are no US county, whatever their names match
    // nationwide — even when they are most of the column (roborev 6179)
    push_rows(&mut rows, 6, &["ON", "Hampden County"]);
    let (ids, _, notes) = locate_region_columns("profile_locate_county_partial_state", rows);

    assert!(
        !ids.iter().any(|id| id.starts_with("25")),
        "{ids:?} {notes}"
    );
    assert!(
        notes.contains("only 40.0% of the `county` values"),
        "{notes}"
    );
}

// roborev 6176 #3 and #4: a decoy county-like column must not hide the
// real one, and a rejected column explains its ambiguous names
#[cfg(all(feature = "viz", feature = "feature_capable"))]
#[test]
fn locate_census_tries_each_county_column_and_explains_ambiguity() {
    let mut rows = vec![svec!["id", "county_status", "County"]];
    push_rows(&mut rows, 5, &["pending", "Allegheny County"]);
    let (ids, _, notes) = locate_region_columns("profile_locate_county_second_column", rows);
    assert_eq!(ids, ["42", "42003"], "{notes}");
    assert!(notes.contains("from the `County` column"), "{notes}");

    let mut rows = vec![svec!["id", "county"]];
    push_rows(&mut rows, 4, &["Washington County"]);
    let (ids, _, notes) = locate_region_columns("profile_locate_county_all_ambiguous", rows);
    assert!(ids.is_empty(), "{ids:?}");
    assert!(
        notes.contains(
            "only 0.0% of the `county` values name a US county (100.0% of the `county` values \
             name more than one county and there is no state column"
        ),
        "{notes}"
    );
}

// Region columns name every row exactly; the coordinate lookup samples
// cells. With both, the columns supply the Census Locations — the dead
// geocoder URL proves the coordinate lookup is not made.
#[cfg(all(feature = "viz", feature = "feature_capable"))]
#[test]
fn locate_census_prefers_region_columns_over_sampled_coordinates() {
    let mut rows = vec![svec!["id", "latitude", "longitude", "State", "County"]];
    push_rows(&mut rows, 6, &["40.44", "-79.99", "PA", "Allegheny County"]);
    push_rows(
        &mut rows,
        4,
        &["39.96", "-75.16", "PA", "Philadelphia County"],
    );
    let (ids, spatial, notes) = locate_region_columns("profile_locate_columns_win", rows);

    // the bbox Location first (from the coordinates), then the regions
    assert!(spatial[0]["bbox"].is_string(), "{spatial:?}");
    assert_eq!(&ids[1..], ["42", "42003", "42101"], "{notes}");
    assert!(!notes.contains("Geocoder lookup failed"), "{notes}");
    assert!(
        notes.contains("counties taken from the `County` column"),
        "{notes}"
    );
}

// needs the `qsv geocode` child process
#[cfg(feature = "geocode")]
#[test]
fn locate_geonames_labels_the_bbox_with_the_shared_place() {
    let wrk = Workdir::new("profile_locate_geonames");
    let mut rows = vec![svec!["id", "latitude", "longitude"]];
    for i in 0..20 {
        rows.push(vec![
            i.to_string(),
            "42.3601".to_string(),
            "-71.0589".to_string(),
        ]);
    }
    wrk.create("bos.csv", rows);
    let mut cmd = wrk.command("profile");
    cmd.arg("bos.csv")
        .args(["--locate", "geonames", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let place = &out["projection"]["spatial"][0];
    assert_eq!(
        place["prefLabel"], "Boston, Massachusetts, United States",
        "{place}"
    );
    assert_eq!(place["identifier"], "https://sws.geonames.org/4930956/");
    assert_eq!(place["inScheme"]["title"], "GeoNames");
}

// needs the `qsv geocode` child process
#[cfg(feature = "geocode")]
#[test]
fn locate_samples_coordinates_whose_leading_rows_look_like_integers() {
    let wrk = Workdir::new("profile_locate_int_coords");
    let mut rows = vec![svec!["id", "latitude", "longitude"]];
    // more integer-looking rows than schema inference reads, then decimals
    for i in 0..150 {
        rows.push(vec![i.to_string(), "42".to_string(), "-71".to_string()]);
    }
    for i in 150..160 {
        rows.push(vec![
            i.to_string(),
            "42.3601".to_string(),
            "-71.0589".to_string(),
        ]);
    }
    wrk.create("int.csv", rows);
    let (url, hits) = start_census_mock();
    let mut cmd = wrk.command("profile");
    cmd.env("QSV_CENSUS_GEOCODER_URL", &url)
        .env("QSV_CACHE_DIR", wrk.path("").to_string_lossy().to_string())
        .env("QSV_CENSUS_GEOCODER_RETRY_BASE_MS", "1")
        .arg("int.csv")
        .args(["--locate", "census", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let spatial = out["projection"]["spatial"].as_array().unwrap();
    assert_eq!(spatial[0]["centroid"]["type"], "Point", "{spatial:?}");
    // both cells looked up: (42, -71) and (42.36, -71.059)
    assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 2);
}

#[test]
fn bbox_null_island_filter_survives_integer_looking_leading_rows() {
    let wrk = Workdir::new("profile_bbox_int_coords");
    let mut rows = vec![svec!["id", "latitude", "longitude"]];
    for i in 0..150 {
        rows.push(vec![i.to_string(), "42".to_string(), "-71".to_string()]);
    }
    rows.push(svec!["150", "42.3601", "-71.0589"]);
    // a (0, 0) row sends the bbox through its SQL filter
    rows.push(svec!["151", "0", "0"]);
    wrk.create("int.csv", rows);
    let mut cmd = wrk.command("profile");
    cmd.arg("int.csv").args(["-o", "out.json"]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    assert_eq!(
        out["projection"]["spatial"][0]["bbox"],
        "POLYGON((-71.0589 42, -71.0589 42.3601, -71 42.3601, -71 42, -71.0589 42))"
    );
}

// roborev 6195: the duplicate-row count must skip the preamble lines
// QSV_SNIFF_PREAMBLE detects, as the SQL backend does; two identical
// metadata lines are not a duplicate data row, the repeated data row is.
#[test]
fn duplicate_row_count_skips_a_sniffed_preamble() {
    let wrk = Workdir::new("profile_dup_rows_preamble");
    let mut csv = String::from(
        "Report generated 2026-10-24\nSource: city clerk\nSource: city clerk\nid,name,amount\n",
    );
    for i in 1..=40 {
        csv.push_str(&format!("{i},n{i},{}\n", i * 10));
    }
    // one real duplicate data row, so the count is not trivially 0
    csv.push_str("40,n40,400\n");
    wrk.create_from_string("p.csv", &csv);
    let mut cmd = wrk.command("profile");
    cmd.env("QSV_SNIFF_PREAMBLE", "1")
        .arg("p.csv")
        .args(["--validate", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let duplicates = out["projection"]["hasQualityMeasurement"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| {
            m["isMeasurementOf"]["definition"]
                .as_str()
                .is_some_and(|d| d.contains("duplicate"))
        })
        .map(|m| m["value"].clone());
    assert_eq!(duplicates, Some(json!("1")), "{}", out["projection"]);
}

/// Profile a one-column-of-locations CSV; returns the output document.
fn profile_points(name: &str, rows: &[&str]) -> Value {
    let wrk = Workdir::new(name);
    let mut csv = vec![svec!["id", "loc"]];
    for (i, r) in rows.iter().enumerate() {
        csv.push(vec![i.to_string(), (*r).to_string()]);
    }
    wrk.create("pts.csv", csv);
    let mut cmd = wrk.command("profile");
    cmd.arg("pts.csv").args(["-o", "out.json"]);
    wrk.assert_success(&mut cmd);
    read_output(&wrk, "out.json")
}

// Socrata exports locations as one WKT POINT (longitude latitude) column
#[test]
fn wkt_point_column_supplies_the_coordinates() {
    let mut rows = vec!["POINT (-122.33 47.61)"; 5];
    // no space before the parenthesis is a POINT too, and a POINT Z's
    // third number (elevation) is not its latitude
    rows.extend(["POINT(-122.1 47.5)"; 2]);
    // (it widens the bbox, so dropping it would show)
    rows.push("POINT Z (-122.4 47.7 120)");
    // tab-separated ordinates are a point too (and widen the bbox)
    rows.push("POINT (-122.05\t47.45)");
    // one ordinate is no point: not (45.1, 45.1) (roborev 6180)
    rows.push("POINT (45.1)");
    // runs of spaces, and padding inside the parentheses, still separate
    // two ordinates (Codacy on #4974); both widen the bbox, so a value
    // that failed to parse would show
    rows.push("POINT (  -122.5   47.8  )");
    rows.push("POINT (-122 \t 47.4)");
    // the geocoder-failure placeholder is excluded, as for lat/lon columns
    rows.push("POINT (0 0)");
    let out = profile_points("profile_wkt_point", &rows);

    assert_eq!(out["dpp"]["POINT_FIELD"], "loc");
    // longitude first: swapped, every latitude would be out of range
    assert_eq!(
        out["projection"]["spatial"][0]["bbox"],
        "POLYGON((-122.5 47.4, -122.5 47.8, -122 47.8, -122 47.4, -122.5 47.4))"
    );
    let notes = warnings_for(&out, "spatial");
    assert!(
        notes.iter().any(|w| w["message"]
            .as_str()
            .is_some_and(|m| m.starts_with("excluded 1 row(s) whose `loc` points"))),
        "{notes:?}"
    );
    // 2 decimal places: 0.01 degree of latitude, ~1.11 km
    assert_eq!(
        out["projection"]["distribution"][0]["spatialResolutionInMeters"],
        "1110"
    );
}

#[test]
fn wkt_point_detection_needs_the_parenthesis_and_lat_lon_columns_win() {
    // a column with empty points is still a POINT column (roborev 6180)
    let out = profile_points(
        "profile_wkt_point_empty",
        &[
            "POINT (-71.06 42.36)",
            "POINT EMPTY",
            "POINT (-71.05 42.35)",
        ],
    );
    assert_eq!(out["dpp"]["POINT_FIELD"], "loc");
    assert_eq!(
        out["projection"]["spatial"][0]["bbox"],
        "POLYGON((-71.06 42.35, -71.06 42.36, -71.05 42.36, -71.05 42.35, -71.06 42.35))"
    );

    // an all-empty POINT column must not shadow a later column of real
    // points (roborev 6183)
    let wrk = Workdir::new("profile_wkt_point_empty_first");
    wrk.create(
        "two.csv",
        vec![
            svec!["planned", "actual"],
            svec!["POINT EMPTY", "POINT (-71.06 42.36)"],
            svec!["POINT EMPTY", "POINT (-71.05 42.35)"],
        ],
    );
    let mut cmd = wrk.command("profile");
    cmd.arg("two.csv").args(["-o", "out.json"]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    assert_eq!(out["dpp"]["POINT_FIELD"], "actual");
    assert_eq!(
        out["projection"]["spatial"][0]["bbox"],
        "POLYGON((-71.06 42.35, -71.06 42.36, -71.05 42.36, -71.05 42.35, -71.06 42.35))"
    );

    // EWKT and GeoJSON text are not WKT POINT columns (documented scope)
    for (name, values) in [
        (
            "profile_wkt_point_ewkt",
            [
                "SRID=4326;POINT(-71.06 42.36)",
                "SRID=4326;POINT(-71.05 42.35)",
            ],
        ),
        (
            "profile_wkt_point_geojson",
            [
                r#"{"type":"Point","coordinates":[-71.06,42.36]}"#,
                r#"{"type":"Point","coordinates":[-71.05,42.35]}"#,
            ],
        ),
    ] {
        let out = profile_points(name, &values);
        assert!(
            out["dpp"].get("POINT_FIELD").is_none(),
            "{name}: {}",
            out["dpp"]
        );
        assert!(out["projection"].get("spatial").is_none(), "{name}");
    }

    // place names that merely start with "Point"
    let out = profile_points(
        "profile_wkt_point_decoy",
        &["Point Pleasant", "Point Reyes"],
    );
    assert!(out["dpp"].get("POINT_FIELD").is_none(), "{}", out["dpp"]);
    assert!(out["projection"].get("spatial").is_none());

    let wrk = Workdir::new("profile_wkt_point_and_lat_lon");
    wrk.create(
        "both.csv",
        vec![
            svec!["latitude", "longitude", "loc"],
            svec!["42.36", "-71.06", "POINT (-122.33 47.61)"],
            svec!["42.35", "-71.05", "POINT (-122.1 47.5)"],
        ],
    );
    let mut cmd = wrk.command("profile");
    cmd.arg("both.csv").args(["-o", "out.json"]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    assert!(out["dpp"].get("POINT_FIELD").is_none(), "{}", out["dpp"]);
    assert_eq!(
        out["projection"]["spatial"][0]["bbox"],
        "POLYGON((-71.06 42.35, -71.06 42.36, -71.05 42.36, -71.05 42.35, -71.06 42.35))"
    );
}

#[test]
fn wkt_point_column_that_never_parses_is_noted() {
    // out of range, and not numbers: a POINT column with no usable point
    let out = profile_points(
        "profile_wkt_point_unparsed",
        &["POINT (500 500)", "POINT (abc def)"],
    );
    assert_eq!(out["dpp"]["POINT_FIELD"], "loc");
    assert!(out["projection"].get("spatial").is_none());
    let notes = warnings_for(&out, "spatial");
    assert!(
        notes.iter().any(|w| w["message"]
            .as_str()
            .is_some_and(|m| m.contains("none of its values parse"))),
        "{notes:?}"
    );
}

// needs the `qsv geocode` child process
#[cfg(feature = "geocode")]
#[test]
fn locate_samples_a_wkt_point_column() {
    let wrk = Workdir::new("profile_locate_wkt_point");
    let mut rows = vec![svec!["id", "Location"]];
    for i in 0..20 {
        rows.push(vec![i.to_string(), "POINT (-71.0589 42.3601)".to_string()]);
    }
    wrk.create("bos.csv", rows);
    let mut cmd = wrk.command("profile");
    cmd.arg("bos.csv")
        .args(["--locate", "geonames", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let place = &out["projection"]["spatial"][0];
    assert_eq!(
        place["prefLabel"], "Boston, Massachusetts, United States",
        "{place}"
    );
    assert_eq!(
        place["centroid"]["coordinates"],
        json!([-71.0589, 42.3601]),
        "{place}"
    );
}

// ---------------------------------------------------------------------------
// --describegpt / --infer / --tag-vocab
// ---------------------------------------------------------------------------

/// Copy boston311-100.csv, the describegpt fixture and the tag
/// vocabulary into the workdir.
fn seed_llm_fixtures(wrk: &Workdir) {
    let root = std::env::current_dir().unwrap();
    for (src, dst) in [
        ("resources/test/boston311-100.csv", "in.csv"),
        (
            "tests/resources/profile/boston311-describegpt.json",
            "dg.json",
        ),
        (
            "tests/resources/profile/boston-themes.csv",
            "boston-themes.csv",
        ),
    ] {
        std::fs::copy(root.join(src), wrk.path(dst)).expect("copy fixture");
    }
}

#[test]
fn describegpt_description_replaces_the_stats_one_with_an_llm_disclosure() {
    let wrk = Workdir::new("profile_describegpt_description");
    seed_llm_fixtures(&wrk);
    let mut cmd = wrk.command("profile");
    cmd.arg("in.csv")
        .args(["--describegpt", "dg.json", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let desc = out["projection"]["description"].as_str().unwrap();
    assert!(
        desc.starts_with("A sample of 100 Boston 311 service requests"),
        "{desc}"
    );
    assert!(
        desc.ends_with(
            "WARNING: Description generated by an LLM (qsv describegpt, model openai/gpt-oss-20b) \
             and may contain inaccuracies. Verify before using!"
        ),
        "{desc}"
    );
    // the heading and describegpt's footer (command line, URL, timestamp) are not published
    for leaked in [
        "**Description**",
        "Generated by",
        "Command line:",
        "Timestamp:",
    ] {
        assert!(!desc.contains(leaked), "{leaked:?} in {desc}");
    }
    assert!(!desc.contains("Tabular data (CSV)"), "{desc}");
    // ... but kept in llm_attribution
    assert!(
        out["llm_attribution"]["Description"]
            .as_str()
            .unwrap()
            .contains("Command line: qsv describegpt")
    );
    let notes = warnings_for(&out, "description");
    assert!(
        notes.iter().any(|w| w["severity"] == "recommended"
            && w["message"]
                .as_str()
                .unwrap()
                .starts_with("description was generated by an LLM")),
        "{notes:?}"
    );
    assert_eq!(out["projection_provenance"]["/description"], "inferred");
}

#[test]
fn describegpt_supplied_description_still_wins() {
    let wrk = Workdir::new("profile_describegpt_supplied");
    seed_llm_fixtures(&wrk);
    wrk.create_from_string(
        "ic.json",
        r#"{"package": {"notes": "Curated by the City of Boston."}}"#,
    );
    let mut cmd = wrk.command("profile");
    cmd.arg("in.csv").args([
        "--describegpt",
        "dg.json",
        "--initial-context",
        "ic.json",
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    assert_eq!(
        out["projection"]["description"],
        "Curated by the City of Boston."
    );
    assert!(warnings_for(&out, "description").is_empty());
}

#[test]
fn describegpt_tags_become_keywords_without_a_vocabulary() {
    let wrk = Workdir::new("profile_describegpt_keywords");
    seed_llm_fixtures(&wrk);
    let mut cmd = wrk.command("profile");
    cmd.arg("in.csv")
        .args(["--describegpt", "dg.json", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    assert_eq!(
        out["projection"]["keyword"],
        json!([
            "city_services",
            "Street_Maintenance",
            "sanitation",
            "boston_neighborhoods"
        ])
    );
    assert!(out["projection"].get("theme").is_none());
}

#[test]
fn tag_vocab_keeps_members_as_themes_and_drops_the_rest() {
    let wrk = Workdir::new("profile_describegpt_tag_vocab");
    seed_llm_fixtures(&wrk);
    let mut cmd = wrk.command("profile");
    cmd.arg("in.csv").args([
        "--describegpt",
        "dg.json",
        "--tag-vocab",
        "boston-themes.csv",
        "--validate",
        "-o",
        "out.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    // vocabulary spelling; the off-vocabulary tag is gone and the decoy
    // (`parks_and_recreation`, in the vocabulary but not suggested) never appears
    assert_eq!(
        out["projection"]["keyword"],
        json!(["city_services", "street_maintenance", "sanitation"])
    );
    let themes = out["projection"]["theme"].as_array().unwrap();
    let labels: Vec<&str> = themes
        .iter()
        .map(|t| t["prefLabel"].as_str().unwrap())
        .collect();
    assert_eq!(
        labels,
        ["city_services", "street_maintenance", "sanitation"]
    );
    assert_eq!(themes[1]["@type"], "Concept");
    assert_eq!(
        themes[1]["definition"],
        "Potholes, sidewalks and street lights"
    );
    assert_eq!(themes[1]["inScheme"]["title"], "boston-themes");
    let dropped = warnings_for(&out, "keyword");
    assert!(
        dropped.iter().any(|w| w["severity"] == "info"
            && w["message"]
                .as_str()
                .unwrap()
                .contains("boston_neighborhoods")),
        "{dropped:?}"
    );
    // the Concepts validate against the DCAT-US v3 schema: a violation
    // would be reported against `theme/<n>`
    let violations: Vec<&Value> = out["projection_warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|w| {
            w["field"].as_str().unwrap().starts_with("theme") && w["severity"] == "required"
        })
        .collect();
    assert!(violations.is_empty(), "{violations:?}");
}

#[test]
fn describegpt_dictionary_annotates_csvw_columns() {
    let wrk = Workdir::new("profile_describegpt_dictionary");
    seed_llm_fixtures(&wrk);
    let mut cmd = wrk.command("profile");
    cmd.arg("in.csv")
        .args(["--describegpt", "dg.json", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let cols = out["projection"]["distribution"][0]["csvw:tableSchema"]["columns"]
        .as_array()
        .unwrap();
    let col = |n: &str| cols.iter().find(|c| c["name"] == n).unwrap();
    assert_eq!(
        col("case_enquiry_id")["titles"],
        json!(["case_enquiry_id", "Case ID"])
    );
    assert_eq!(
        col("case_enquiry_id")["dc:description"],
        "Unique identifier of each 311 service request."
    );
    // a column the dictionary does not describe is untouched
    assert_eq!(col("closed_dt")["titles"], json!(["closed_dt"]));
    assert!(col("closed_dt").get("dc:description").is_none());

    // the annotations are inferred values, listed in projection_provenance
    let idx = cols
        .iter()
        .position(|c| c["name"] == "case_enquiry_id")
        .unwrap();
    let base = format!("/distribution/0/csvw:tableSchema/columns/{idx}");
    let provenance = &out["projection_provenance"];
    assert_eq!(
        provenance[format!("{base}/titles")],
        "inferred",
        "{provenance}"
    );
    assert_eq!(
        provenance[format!("{base}/dc:description")],
        "inferred",
        "{provenance}"
    );
    let closed = cols.iter().position(|c| c["name"] == "closed_dt").unwrap();
    assert!(
        !provenance
            .as_object()
            .unwrap()
            .keys()
            .any(|k| k.contains(&format!("/columns/{closed}/"))),
        "{provenance}"
    );

    // ...and an override replaces one
    wrk.create_from_string(
        "seed.json",
        &json!({ "dataset_info": {
            format!("/projection{base}/dc:description"): "Request number assigned by the city."
        }})
        .to_string(),
    );
    let mut cmd = wrk.command("profile");
    cmd.arg("in.csv").args([
        "--describegpt",
        "dg.json",
        "--initial-context",
        "seed.json",
        "-o",
        "out2.json",
    ]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out2.json");
    let provenance = &out["projection_provenance"];
    assert_eq!(
        provenance[format!("{base}/dc:description")],
        "replaced",
        "{provenance}"
    );
    assert_eq!(
        provenance[format!("{base}/titles")],
        "inferred",
        "{provenance}"
    );
}

#[test]
fn describegpt_option_errors() {
    let wrk = Workdir::new("profile_describegpt_errors");
    seed_llm_fixtures(&wrk);
    wrk.create_from_string("bad.json", "not json");
    wrk.create_from_string("bad-vocab.csv", "label,description\na,b\n");
    for args in [
        vec!["--describegpt", "dg.json", "--infer"],
        vec!["--tag-vocab", "boston-themes.csv"],
        vec!["--describegpt", "bad.json"],
        vec!["--describegpt", "dg.json", "--tag-vocab", "bad-vocab.csv"],
    ] {
        let mut cmd = wrk.command("profile");
        cmd.arg("in.csv").args(&args);
        wrk.assert_err(&mut cmd);
    }
}

#[test]
fn infer_without_a_reachable_llm_warns_and_keeps_the_stats_description() {
    let wrk = Workdir::new("profile_infer_no_llm");
    seed_llm_fixtures(&wrk);
    let mut cmd = wrk.command("profile");
    // nothing listens on port 9: describegpt fails fast
    cmd.env("QSV_LLM_BASE_URL", "http://127.0.0.1:9/v1") // DevSkim: ignore DS137138,DS162092
        // a key, so describegpt gets as far as the (unreachable) server: 127.0.0.1 is not
        // "localhost", the only base URL it lets through without one
        .env("QSV_LLM_APIKEY", "unused")
        .arg("in.csv")
        .args(["--infer", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let desc = out["projection"]["description"].as_str().unwrap();
    assert!(desc.starts_with("Tabular data (CSV)"), "{desc}");
    assert!(
        warnings_for(&out, "description")
            .iter()
            .any(|w| w["severity"] == "recommended"
                && w["message"].as_str().unwrap().starts_with("--infer:")
                // describegpt's own error, not a generic "is an LLM configured?"
                && w["message"].as_str().unwrap().contains("127.0.0.1:9")), /* DevSkim: ignore DS137138,DS162092 */
        "{:?}",
        warnings_for(&out, "description")
    );
    assert!(out.get("llm_attribution").is_none());
}

#[test]
fn ckan_groups_become_theme_concepts_in_the_portals_group_scheme() {
    let wrk = Workdir::new("profile_ckan_group_themes");
    let src = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/golden/nyc-311-subset.csv");
    std::fs::copy(src, wrk.path("in.csv")).expect("copy fixture");
    let ic_path = std::env::current_dir()
        .unwrap()
        .join("tests/resources/profile/dcat-init-context.json");
    let mut ic: Value = serde_json::from_str(&std::fs::read_to_string(ic_path).unwrap()).unwrap();
    ic["package"]["groups"] = serde_json::json!([
        { "name": "transportation", "title": "Transportation",
          "description": "Roads, transit and parking" },
        { "name": "health", "title": "" },
    ]);
    // an uploaded resource: its URL is on the portal, under CKAN's /dataset/ path
    ic["resource"]["url"] =
        serde_json::json!("https://data.example.gov/dataset/311/resource/ab12/download/311.csv");
    wrk.create_from_string("ic.json", &ic.to_string());

    let mut cmd = wrk.command("profile");
    cmd.args([
        "in.csv",
        "--profile",
        "dcat-us-v3",
        "--initial-context",
        "ic.json",
    ])
    .args(["--validate", "-o", "out.json"]);
    wrk.assert_success(&mut cmd);
    let out = read_output(&wrk, "out.json");
    let scheme = serde_json::json!({ "@type": "ConceptScheme",
        "@id": "https://data.example.gov/group/", "title": "data.example.gov groups" });
    assert_eq!(
        out["projection"]["theme"],
        serde_json::json!([
            { "@type": "Concept", "prefLabel": "Transportation",
              "definition": "Roads, transit and parking", "inScheme": scheme },
            { "@type": "Concept", "prefLabel": "health", "inScheme": scheme },
        ])
    );
    assert!(
        !out["projection_warnings"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|w| w["field"].as_str().unwrap_or_default().starts_with("theme")),
        "{:?}",
        out["projection_warnings"]
    );
}

#[test]
fn profile_statscache_mode_none() {
    // QSV_STATSCACHE_MODE=none wrote a profile with no stats and a column_count of 0
    let wrk = Workdir::new("profile_statscache_mode_none");
    seed_geo_csv(&wrk);
    let profile = |mode: &str| -> Value {
        let mut cmd = wrk.command("profile");
        cmd.env("QSV_STATSCACHE_MODE", mode)
            .args(["in.csv", "-o", "out.json"]);
        wrk.assert_success(&mut cmd);
        read_output(&wrk, "out.json")
    };

    let without_cache = profile("none");
    assert_eq!(
        without_cache.pointer("/dpp/dataset_stats/column_count"),
        Some(&json!(6))
    );
    // no stats cache is left beside the input
    for artifact in [
        "in.stats.csv",
        "in.stats.csv.json",
        "in.stats.csv.data.jsonl",
    ] {
        assert!(!wrk.path(artifact).exists(), "{artifact} was created");
    }

    // the stats are the same as with the cache
    let with_cache = profile("auto");
    assert!(
        without_cache["stats"]
            .as_object()
            .is_some_and(|s| !s.is_empty())
    );
    assert_eq!(without_cache["stats"], with_cache["stats"]);
}
