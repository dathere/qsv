//! Neuro-symbolic data dictionary: parsing `stats` / `frequency` CSVs into
//! records, deterministically generating dictionary entries, and merging them
//! with the LLM-produced Label + Description + Content Type.
//!
//! Fields on these structs are `pub(super)` so sibling submodules (e.g.
//! `formatters`) can read them; all types themselves remain crate-private.

use foldhash::{HashMap, HashMapExt, HashSet};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use super::{CliError, CliResult, extract_json_from_output};

/// Curated, documented vocabulary of semantic Content Type tokens. Each token is
/// intended to map cleanly to a `fake-rs` faker for a future `synthesize` command.
///
/// Primitive numeric/boolean types (`integer`, `decimal`, `boolean`) are
/// deliberately excluded — they are redundant with the dictionary's deterministic
/// `type` column. `synthesize` falls back to `type` + `min`/`max` for plain
/// numeric fields whose `content_type` is `unknown`.
///
/// `time` (time-of-day, e.g. `HH:MM:SS`) and `duration` (elapsed time) ARE
/// included because qsv's stats reports them as `String`, so the deterministic
/// `type` column doesn't cover them; without these tokens `synthesize` would
/// fall through to lorem text for fields that are clearly temporal. They map
/// to `fake::faker::time::en::Time` and `Duration` respectively.
///
/// `date` and `datetime` are stamped DETERMINISTICALLY by
/// `generate_code_based_dictionary` from the stats `Type` column (`Date` /
/// `DateTime`); the LLM never classifies them. They carry an optional `:<fmt>`
/// suffix holding an LLM-inferred chrono strftime format (e.g.
/// `"datetime:%m/%d/%Y %I:%M:%S %p"`) describing the column's on-disk format.
/// The suffix is syntactically validated by `normalize_datetime_token`,
/// semantically validated against real frequency samples by
/// `validate_date_formats`, and consumed by
/// `synthesize::faker_map::parse_date_format`. A bare `date`/`datetime` falls
/// back to `synthesize`'s hardcoded `%Y-%m-%d` / RFC3339 output.
///
/// `downgrade_all_midnight_datetime_columns` reclassifies a `datetime` column
/// as `date` (stripping the time specifiers from `<fmt>`) when every
/// frequency-sampled value falls on midnight — `stats` reports `DateTime`
/// whenever any single value carries a time, which over-reports columns that
/// are plainly dates stored with a zero time-of-day.
///
/// `duration` accepts an optional `:N` suffix carrying an LLM-inferred
/// upper bound in seconds (e.g. `"duration:3600"` for an hour cap). The
/// suffix is normalized by `normalize_duration_token` and consumed by
/// `synthesize::faker_map::parse_duration_cap`. Bare `"duration"` falls
/// back to a 24-hour default at generation time.
///
/// `unique_id` marks fields where every row has a distinct non-null value
/// (i.e. stats `cardinality == rowcount`, no nulls — primary keys, surrogate
/// keys, sequence numbers). It is set DETERMINISTICALLY by
/// `generate_code_based_dictionary` via a structural check on the field's
/// frequency table (single row whose `count == cardinality`), independent of
/// the literal sentinel text, and overrides any token the LLM produced for
/// that field. The vocabulary entry is still exposed to the LLM so its
/// classification stays consistent, but the deterministic check is
/// authoritative — and LLM-supplied `unique_id` is rejected by
/// `parse_llm_dictionary_response` and `combine_dictionary_entries` to keep
/// the contract one-way.
///
/// NOTE on spellings:
/// - `license_plate` uses the AMERICAN spelling in the vocab (the user-facing surface), but maps to
///   fake-rs's `automotive::LicencePlate` (British) at the faker layer in `synthesize::faker_map`.
///   The vocab spelling is what the LLM sees and what users author by hand.
/// - `ipv6_address` mirrors the existing `ip_address` (which is IPv4 today); keeping the explicit
///   version in the token avoids ambiguity for the LLM.
pub(crate) const CONTENT_TYPE_VOCAB: &[&str] = &[
    // person / identity
    "first_name",
    "last_name",
    "full_name",
    "username",
    "password",
    "email",
    "phone",
    // address / location
    "street_address",
    "street_name",
    "building_number",
    "secondary_address",
    "city",
    "state",
    "state_abbr",
    "zip_code",
    "country",
    "country_code",
    "latitude",
    "longitude",
    "time_zone",
    // company / job
    "company_name",
    "industry",
    "job_title",
    "profession",
    // identifiers / technical
    "unique_id",
    "uuid",
    "credit_card",
    "currency_code",
    // the AMOUNT, as distinct from `currency_code` (the ISO code that names the currency the
    // amount is denominated in). The vocabulary's only NUMERIC token: it implies `role: measure`
    // (see `role_from_content_type`) and seeds `concept: measure.money`.
    "money",
    "isbn",
    "ip_address",
    "ipv6_address",
    "mac_address",
    "url",
    "user_agent",
    "file_name",
    "file_path",
    "mime_type",
    "color_hex",
    "license_plate",
    // temporal (`date`/`datetime` carry an optional LLM-inferred chrono
    // strftime `:<fmt>` suffix and are stamped deterministically from the
    // stats `Type` column - see `normalize_datetime_token`)
    "date",
    "datetime",
    "time",
    "duration",
    // generic / fallback
    "category",
    "lorem_word",
    "lorem_sentence",
    "lorem_paragraph",
    "free_text",
    "unknown",
];

/// Render `CONTENT_TYPE_VOCAB` as a comma-separated string for prompt injection.
pub(super) fn content_type_vocab_list() -> String {
    CONTENT_TYPE_VOCAB.join(", ")
}

/// Closed set of analytical column `role` tokens. Unlike `content_type` (which
/// describes the *kind of value* for synthesis/PII) and `concept` (which gives a
/// *cross-dataset semantic identity* for joining), `role` describes how an agent
/// should USE the column in a query: `dimension` (group/filter by it), `measure`
/// (aggregate it), `identifier` (a key naming an entity), or `timestamp` (a
/// date/time axis). `identifier` and `timestamp` are stamped deterministically
/// (from `is_unique_id` and the stats `Date`/`DateTime` type); `dimension` vs
/// `measure` is the LLM's call, falling back to a type-based default.
pub(crate) const ROLE_VOCAB: &[&str] = &["dimension", "measure", "identifier", "timestamp"];

/// Catalog-wide, namespaced `concept` vocabulary. A concept is the column's
/// real-world semantic identity; two columns in *different* datasets that carry
/// the SAME concept ID denote the same thing and are join-compatible. This is the
/// mechanism by which an agent correlates datasets across a catalog (decision:
/// "shared concept vocabulary only" — no explicit cross-dataset foreign keys).
///
/// Concept is distinct from `content_type`: `content_type` drives `synthesize`
/// (fake-rs fakers) and PII handling; `concept` drives catalog join discovery and
/// is hierarchical/namespaced. Many concepts are SEEDED deterministically from
/// `content_type` (see `concept_from_content_type`) so a `--infer-content-type`
/// run gets concepts for free; the LLM fills/refines the rest from this list.
///
/// Namespaces:
///   * `geo.*`   — spatial identity (join keys for places)
///   * `time.*`  — temporal axes
///   * `id.*`    — entity keys (`id.surrogate_key` is deterministic, tied to `is_unique_id`)
///   * `org.*`   — organizations
///   * `pii.*`   — sensitive personal data (drives the PII quality flag; not a join target)
///   * `measure.*`, `category.*` — quantities / categoricals (not join targets)
///   * domain prefixes (e.g. `nyc.*`) — catalog-specific shared keys
pub(crate) const CONCEPT_VOCAB: &[&str] = &[
    // spatial
    // a MAILING ZIP code. Routes to the ZCTA boundary layer, which is an approximation rather
    // than the same thing -- see `geo.zcta` -- so `viz smart` stamps a caveat into the map's
    // provenance when a column carrying THIS concept is drawn on ZCTA polygons.
    "geo.zip_code",
    // a ZIP Code Tabulation Area: the Census's own areal approximation of a ZIP code, and the key
    // of TIGERweb's ZCTA layer. Split from `geo.zip_code` in issue #4524 because the two are not
    // the same identity: a ZIP is a mail-delivery ROUTE set, a ZCTA is a TABULATION area, PO-box
    // and point ZIPs have no ZCTA at all, and the boundaries differ where they do correspond.
    // Both route to `Layer::Zcta`; tagging a column `geo.zcta` asserts it already holds tabulation
    // codes (Census-derived data), which is what suppresses the approximation caveat.
    "geo.zcta",
    "geo.city",
    "geo.county",
    "geo.county_fips",
    "geo.state",
    "geo.state_fips",
    // a 7-digit place GEOID (2-digit state + 5-digit place). Distinct from `geo.city`, which is a
    // NAME needing forward geocoding to key a polygon; a place FIPS keys one directly. Issue #4524
    // -- `viz_census::Layer::Place` was fully implemented and probed by `--geojson auto`, but no
    // dictionary could nominate a column for it.
    //
    // Census places span INCORPORATED places and CENSUS DESIGNATED places, and `Layer::Place` is
    // the union of both catalog entries, so a column holding either kind (or a mix, which a
    // state's place list routinely is) draws. The two share one per-state place-FIPS numbering
    // space and are disjoint sets, which is what lets the union merge them without ambiguity.
    // Issue #4540 -- before it, `Layer::Place` matched only "Incorporated Places" and a
    // CDP-majority column was refused outright by `--geojson auto`.
    //
    // Note the concept still describes the DATA and remains broader than what `--geojson auto`
    // can necessarily draw, as `geo.country` does -- a region concept with no Census layer at
    // all. Coverage is not what makes the concept correct.
    "geo.place_fips",
    "geo.country",
    // the ISO-3166 alpha-2 code, as distinct from `geo.country` (the name). Split for the same
    // reason `geo.state`/`geo.state_fips` and `geo.county`/`geo.county_fips` are: "US" and "United
    // States" denote the same country but are NOT join-compatible, and `geocode countryinfo` takes
    // the alpha-2 form only. Issue #4524.
    "geo.country_code",
    "geo.latitude",
    "geo.longitude",
    "geo.coordinate_pair",
    "geo.street_address",
    "geo.census_tract",
    "geo.crs_stateplane_x",
    "geo.crs_stateplane_y",
    // an IP address. Spatial because `qsv geocode iplookup` resolves one to a city and a
    // lat/long, so on a geocode-enabled build it is a locatable dimension rather than an opaque
    // key -- and even where viz never consumes it, the concept tells an agent which qsv command
    // applies. Issue #4524.
    //
    // Linkable, like every `geo.*` concept, and simultaneously sensitive: many jurisdictions
    // treat an IP as personal data. Those are not in tension here, because the codebase already
    // has the pattern -- `geo.street_address` is likewise linkable and carries a `PII-location`
    // quality flag (`formatters::…`), which `geo.ip_address` joins. The `pii.*` namespace was the
    // alternative and was rejected: it routes to `Route::Skip` and drops the geo identity, which
    // is the entire point of having the concept.
    "geo.ip_address",
    // an IANA tz database zone ("America/New_York"). Spatial rather than temporal: it names a
    // REGION that observes a clock rule, and it is the region — not the clock — that another
    // dataset joins on. Seeded from the `time_zone` content_type. Issue #4524.
    "geo.timezone",
    // a Geonames feature id, the join key of the gazetteer `qsv geocode` indexes. The one concept
    // here with no `content_type` to seed it (a Geonames id is an undistinguished integer), so it
    // arrives only from a hand-authored sidecar or a literally-named column. Issue #4524.
    "geo.geonames_id",
    // temporal
    "time.event_timestamp",
    "time.created_at",
    "time.closed_at",
    "time.updated_at",
    "time.due_at",
    "time.date",
    "time.duration",
    // identifiers
    "id.surrogate_key",
    "id.natural_key",
    "id.foreign_key",
    "id.uuid",
    // organizations
    "org.agency",
    "org.company",
    "org.industry",
    // sensitive personal data
    "pii.email",
    "pii.phone",
    "pii.full_name",
    "pii.address",
    // quantities / categoricals
    "measure.count",
    "measure.amount",
    // a currency-denominated amount. More specific than `measure.amount` (which covers any
    // additive quantity); pairs with the per-field `currency` annotation carrying the ISO-4217
    // code. Aggregates like `measure.amount`, and NOTHING about the concept says whether a given
    // money column is additive: a `unit_price` is intensive, a `shipping_cost` is not. That
    // question is answered by `x-qsv.aggregation` (authoritative, language-neutral) and, failing
    // that, by viz's `is_intensive_measure` label heuristic. Issue #4401 -- this comment
    // previously claimed the heuristic already averaged `unit_price`; it did not, which is the
    // bug that issue fixed.
    "measure.money",
    "measure.ratio",
    // a count of PEOPLE (or households) living in the region a sibling geo column names.
    // More specific than `measure.count`, and the reason the extra specificity earns its keep:
    // `verify_denominators` uses it to derive the per-field `denominator` hint that lets
    // `viz smart` chart a PER-CAPITA rate map beside the raw count map (issue #4394), without
    // the user hand-authoring the sidecar or paying for a `--denominator census` network fetch
    // for a number the file already carries.
    "measure.population",
    // the geographic EXTENT of the region a sibling geo column names (land area, water area).
    // Deliberately NOT wired into `verify_denominators` yet: an area denominator is only
    // readable once its UNIT is known (`x-qsv.denominator.unit`), and nothing in the dictionary
    // supplies one today -- an emitted area hint would divide by raw m2 and label the result
    // with the column's own noun. It becomes emittable when a per-field unit annotation exists
    // (issue #4525). The concept is still worth having now: it routes and documents the column.
    "measure.area",
    "category.status",
    "category.type",
    "category.channel",
    // NYC-domain extension (illustrative shared catalog keys)
    "nyc.bbl",
    "nyc.borough",
    "nyc.community_board",
    "nyc.complaint_type",
    // fallback
    "unknown",
];

/// Controlled vocabulary for the dataset-level temporal cadence token
/// (`x-qsv.cadence`). Unlike `CONCEPT_VOCAB`, this is NOT injected into any LLM
/// prompt: cadence is computed deterministically from cached stats
/// (`formatters::infer_cadence`) — a machine token, never prose (the PR #4321
/// discipline). The const exists so producers (`infer_cadence`) and consumers
/// (`viz smart`'s trend-bucket floor, issue #4216) share one authoritative
/// token list; a unit test pins `infer_cadence`'s outputs to it. The sibling
/// vocabulary in `qsv profile` is dcat-us-v3.yaml's accrualPeriodicity slugs.
pub(super) const CADENCE_VOCAB: &[&str] = &["daily", "weekly", "monthly", "quarterly", "annual"];

/// Controlled vocabulary for `x-qsv.aggregation` — how a numeric MEASURE combines across a group
/// (issue #4401).
///
/// This is the language-neutral, authoritative answer to a question `viz`'s label heuristic can
/// only guess at: whether a measure is EXTENSIVE (adds up — revenue, units, shipping cost) or
/// INTENSIVE (does not — a unit price, a temperature, a rating). The heuristic reads column NAMES,
/// so it is lexical by construction and cannot work in every language; the LLM sees the column's
/// description and sample values, so it can judge per-unit vs per-record directly.
///
/// Consumed by `viz smart --dictionary`, where an explicit token OVERRIDES `is_intensive_measure`
/// in both directions — it can force `mean` on a name the heuristic reads as additive, and equally
/// force `sum` on one the heuristic would wrongly average.
///
/// Deliberately only `sum`/`mean`, though viz's `Agg` also has `Min`/`Max`. Those two are wired for
/// GROUPED panels but not for the KPI overview row, which has exactly two headline forms
/// (`kpi_total`/`kpi_mean`) across all eight locale catalogs — an advertised `max` whose KPI tile
/// silently rendered the MEAN would be worse than not offering it at all. The
/// extensive-vs-intensive question this annotation exists to answer needs only these two.
pub(super) const AGG_VOCAB: &[&str] = &["sum", "mean"];

/// Curated UCUM subset for `x-qsv.unit` — the physical unit a numeric MEASURE is expressed in
/// (issue #4525), as `(UCUM code, display symbol)`.
///
/// UCUM (<https://ucum.org/ucum>) is the unit standard behind FHIR/HL7, and what schema.org's
/// `QuantitativeValue.unitCode` is most often mapped from. It is machine-parseable and
/// unambiguous, unlike a free-text "degrees". This is a CURATED SUBSET, deliberately not a UCUM
/// parser: a few dozen codes covering what a tabular dataset actually carries. An off-table code
/// is DROPPED, never half-honored.
///
/// The display symbol is what a reader sees (`°C`, not `Cel`). It is also rendered into the prompt
/// by [`unit_vocab_list`], which is what lets a model tell `[lb_av]` from `[oz_av]` without
/// knowing UCUM's bracketed customary-unit notation.
///
/// ⚠️ **UCUM is CASE-SENSITIVE** — `m` is metre, `K` is kelvin, and the `k`/`M` prefixes differ by
/// case alone. So unlike the `currency` (uppercased) and `aggregation` (lowercased) arms beside
/// it, the parse-stage check for this vocabulary trims but MUST NOT case-fold. See
/// [`is_ucum_unit`].
///
/// ⚠️ **INJECTED INTO THE DICTIONARY PROMPT**, so it joins `vocab_fingerprint` in `describegpt.rs`
/// — editing this table must move the prompt cache key, or a warm cache serves an answer produced
/// under the OLD vocabulary (issue #4538). This is the opposite of `CADENCE_VOCAB`, which is
/// computed from stats, never injected, and correctly absent from that fingerprint.
pub(super) const UCUM_UNIT_VOCAB: &[(&str, &str)] = &[
    // temperature
    ("Cel", "°C"),
    ("[degF]", "°F"),
    ("K", "K"),
    // length / distance
    ("m", "m"),
    ("km", "km"),
    ("cm", "cm"),
    ("mm", "mm"),
    ("[mi_i]", "mi"),
    ("[ft_i]", "ft"),
    ("[in_i]", "in"),
    // mass
    ("kg", "kg"),
    ("g", "g"),
    ("mg", "mg"),
    ("t", "t"),
    ("[lb_av]", "lb"),
    ("[oz_av]", "oz"),
    // time / duration
    ("s", "s"),
    ("min", "min"),
    ("h", "h"),
    ("d", "d"),
    ("wk", "wk"),
    ("mo", "mo"),
    ("a", "yr"),
    // energy
    ("J", "J"),
    ("kJ", "kJ"),
    ("kW.h", "kWh"),
    ("cal", "cal"),
    ("kcal", "kcal"),
    // power
    ("W", "W"),
    ("kW", "kW"),
    ("MW", "MW"),
    // speed
    ("m/s", "m/s"),
    ("km/h", "km/h"),
    ("[mi_i]/h", "mph"),
    // digital storage
    ("By", "B"),
    ("kBy", "kB"),
    ("MBy", "MB"),
    ("GBy", "GB"),
    ("TBy", "TB"),
    // mass concentration (water quality, air quality, lab results). UCUM's micro prefix is `u`.
    ("mg/L", "mg/L"),
    ("ug/L", "µg/L"),
    // dimensionless
    ("%", "%"),
    // volume
    ("L", "L"),
    ("mL", "mL"),
    ("m3", "m³"),
    ("[gal_us]", "gal"),
];

/// Render `CONCEPT_VOCAB` as a comma-separated string for prompt injection.
pub(super) fn concept_vocab_list() -> String {
    CONCEPT_VOCAB.join(", ")
}

/// Render `ROLE_VOCAB` as a comma-separated string for prompt injection.
pub(super) fn role_vocab_list() -> String {
    ROLE_VOCAB.join(", ")
}

/// Render `AGG_VOCAB` as a comma-separated string for prompt injection.
pub(super) fn agg_vocab_list() -> String {
    AGG_VOCAB.join(", ")
}

/// Render `UCUM_UNIT_VOCAB` as a comma-separated string for prompt injection, glossing a code with
/// its display symbol only when the two DIFFER (`Cel (°C)`, but a plain `km`). The gloss exists to
/// disambiguate UCUM's bracketed customary codes; repeating an identical symbol would only pad the
/// prompt.
pub(super) fn unit_vocab_list() -> String {
    UCUM_UNIT_VOCAB
        .iter()
        .map(|(code, symbol)| {
            if code == symbol {
                (*code).to_string()
            } else {
                format!("{code} ({symbol})")
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Whether `code` is in the curated UCUM subset — the parse-stage membership test for
/// `x-qsv.unit`.
///
/// Compared BYTE-EXACTLY after trimming, with no case folding, because UCUM is case-sensitive:
/// `m` is metre, `K` is kelvin, and the `k` (kilo) / `M` (mega) prefixes are distinguished by case
/// alone. Folding — as the `currency` and `aggregation` arms beside this one legitimately do for
/// their own closed ASCII sets — would accept `CEL` or `KM` as though they were valid UCUM, which
/// they are not.
pub(super) fn is_ucum_unit(code: &str) -> bool {
    ucum_display_symbol(code).is_some()
}

/// The display symbol for a curated UCUM code (`Cel` → `°C`, `[mi_i]` → `mi`), or `None` when the
/// code is off-table.
///
/// `pub(crate)` because `viz smart` resolves the symbol at its own consumption site rather than
/// having describegpt bake it into the sidecar: an `x-qsv.unit` is hand-editable and may never have
/// passed through this crate's verification at all, so viz re-derives the symbol from the same
/// authoritative table — the discipline `xq_currency`/`currency_prefix` already follow for
/// `x-qsv.currency`. Storing the symbol in the dictionary instead would let the two drift.
///
/// Matched byte-exactly, for the case-sensitivity reason in [`UCUM_UNIT_VOCAB`].
pub(crate) fn ucum_display_symbol(code: &str) -> Option<&'static str> {
    UCUM_UNIT_VOCAB
        .iter()
        .find(|(c, _)| *c == code)
        .map(|(_, symbol)| *symbol)
}

/// Concept namespaces that denote a shared real-world entity an agent can join
/// ON across datasets. `pii.*`, `measure.*`, `category.*`, and `unknown` are
/// excluded: they are sensitive, additive, or not stable identities.
const LINKABLE_CONCEPT_PREFIXES: &[&str] = &["geo.", "time.", "id.", "org.", "nyc."];

/// True when `concept` names a cross-dataset-joinable identity (drives the
/// schema-table `Join?` hint and the per-column join line).
pub(super) fn is_linkable_concept(concept: &str) -> bool {
    !concept.is_empty()
        && concept != "unknown"
        && LINKABLE_CONCEPT_PREFIXES
            .iter()
            .any(|p| concept.starts_with(p))
}

/// Deterministic seed mapping from a (base) `content_type` token to a catalog
/// `concept`, so a `--infer-content-type` run gets concepts without extra LLM
/// work. Returns `None` for tokens with no obvious 1:1 concept (the LLM fills
/// those). Caller passes the bare token (no `:<fmt>`/`:N` suffix).
pub(super) fn concept_from_content_type(content_type_base: &str) -> Option<&'static str> {
    Some(match content_type_base {
        "unique_id" => "id.surrogate_key",
        "uuid" => "id.uuid",
        "zip_code" => "geo.zip_code",
        "city" => "geo.city",
        "state" | "state_abbr" => "geo.state",
        "country" => "geo.country",
        "country_code" => "geo.country_code",
        "time_zone" => "geo.timezone",
        // both address families: `geocode iplookup` parses `std::net::IpAddr`, which accepts
        // v4 and v6 alike, so an IPv6 column is exactly as locatable -- and exactly as sensitive
        // -- as an IPv4 one. One concept rather than two: the real-world identity is "an IP
        // address", and the vocabulary does not split identities by representation width.
        "ip_address" | "ipv6_address" => "geo.ip_address",
        "latitude" => "geo.latitude",
        "longitude" => "geo.longitude",
        "street_address" | "street_name" => "geo.street_address",
        "email" => "pii.email",
        "phone" => "pii.phone",
        "first_name" | "last_name" | "full_name" => "pii.full_name",
        "money" => "measure.money",
        "company_name" => "org.company",
        "industry" => "org.industry",
        "date" => "time.date",
        "datetime" => "time.event_timestamp",
        _ => return None,
    })
}

/// Temporal `content_type` base tokens whose `role` must be `timestamp` (a clock
/// time / calendar date is never a quantity to aggregate). `duration` is
/// deliberately excluded — `duration:N` is a magnitude you sum/average, so it is
/// measure-admissible. See issue #4177.
fn is_temporal_content_type(base: &str) -> bool {
    matches!(base, "date" | "datetime" | "time")
}

/// id-family `content_type` base tokens where a stray `role: measure` should be
/// corrected to `identifier` rather than `dimension` (these name an entity, they
/// are not categorical group-by attributes). See issue #4177.
fn is_identifier_content_type(base: &str) -> bool {
    matches!(
        base,
        "unique_id"
            | "uuid"
            | "isbn"
            | "credit_card"
            | "ip_address"
            | "ipv6_address"
            | "mac_address"
            | "license_plate"
    )
}

/// The `role` a `content_type` base token reliably implies, or `None` when it does
/// not constrain role at all. `unknown`, `duration`, and any out-of-vocabulary token
/// return `None` — numeric measures legitimately carry `content_type: unknown` and
/// `duration:N` is a magnitude you aggregate, so role/concept are left as inferred.
/// Anchors both the `role` coercion (#4177) and the `concept` reconciliation (#4176).
///
/// `money` is the one token that implies `measure` rather than `dimension`, and the arm is
/// LOAD-BEARING rather than cosmetic: the `dimension` catch-all below matches every in-vocab
/// token, so without this branch a correctly-typed money column would be DEMOTED to `dimension`
/// by `coerce_role_concept`. That demotion is silent — routing survives via the concept
/// backfill — but `verify_gauge_range` and `verify_currency` both gate on `role == "measure"`,
/// so both annotations would vanish with no error anywhere.
fn role_from_content_type(base: &str) -> Option<&'static str> {
    if is_temporal_content_type(base) {
        Some("timestamp")
    } else if is_identifier_content_type(base) {
        Some("identifier")
    } else if base == "money" {
        Some("measure")
    } else if base != "unknown" && base != "duration" && CONTENT_TYPE_VOCAB.contains(&base) {
        Some("dimension")
    } else {
        None
    }
}

/// The `role` a catalog `concept`'s namespace implies (the segment before the first
/// `.`), or `None` for `unknown` and any namespace with no role mapping. Used to
/// detect a `concept` that contradicts a reliable `content_type` signal (#4176).
fn role_from_concept_namespace(concept: &str) -> Option<&'static str> {
    Some(match concept.split('.').next().unwrap_or_default() {
        "measure" => "measure",
        "time" => "timestamp",
        "id" => "identifier",
        "geo" | "org" | "pii" | "category" | "nyc" => "dimension",
        _ => return None,
    })
}

/// Merge an LLM-supplied `concept` onto the (possibly deterministically seeded)
/// `current` value. `id.surrogate_key` is deterministic (tied to `is_unique_id`)
/// and never overridden. Otherwise the LLM fills an empty slot, and on the
/// refine pass (`allow_override`) may replace a non-authoritative seed.
fn merge_concept(current: &str, llm: &str, allow_override: bool) -> String {
    if current == "id.surrogate_key" {
        return current.to_string();
    }
    if !llm.is_empty() && llm != "id.surrogate_key" && (current.is_empty() || allow_override) {
        return llm.to_string();
    }
    current.to_string()
}

/// Merge an LLM-supplied `role` onto the (possibly deterministically seeded)
/// `current` value. `identifier` and `timestamp` are stamped deterministically
/// and never overridden; `dimension`/`measure` come from the LLM (or the
/// type-based fallback applied in `combine_dictionary_entries`).
fn merge_role(current: &str, llm: &str, allow_override: bool) -> String {
    if current == "identifier" || current == "timestamp" {
        return current.to_string();
    }
    if ROLE_VOCAB.contains(&llm) && (current.is_empty() || allow_override) {
        return llm.to_string();
    }
    current.to_string()
}

/// Normalize the `duration` content type, optionally with an LLM-inferred
/// per-field upper-bound suffix.
///
/// Accepts:
///   * `"duration"` → returns `Some("duration")` (synthesize falls back to its default 24-hour cap)
///   * `"duration:N"` where N is a positive integer → returns `Some("duration:N")` (whitespace
///     around N is tolerated)
///   * `"duration:<malformed>"` (non-numeric / zero) → returns `Some("duration")` so a bad suffix
///     degrades gracefully to the unbounded form rather than dropping the classification entirely
///
/// Returns `None` for anything that isn't a duration token, so the caller can
/// fall back to the regular `CONTENT_TYPE_VOCAB` membership check.
///
/// Caller is responsible for lowercasing / outer-trimming the input first.
pub(super) fn normalize_duration_token(raw: &str) -> Option<String> {
    if raw == "duration" {
        return Some("duration".to_string());
    }
    let suffix = raw.strip_prefix("duration:")?;
    match suffix.trim().parse::<u64>() {
        Ok(n) if n > 0 => Some(format!("duration:{n}")),
        _ => Some("duration".to_string()),
    }
}

/// True if `fmt` is a syntactically valid chrono strftime format string, i.e.
/// it contains no unrecognized `%` specifiers. A plain literal with no `%` is
/// considered valid here; semantic mismatches are caught later by
/// `validate_date_formats` parsing a real sample value.
pub(crate) fn is_valid_strftime(fmt: &str) -> bool {
    use chrono::format::{Item, StrftimeItems};
    StrftimeItems::new(fmt).all(|item| !matches!(item, Item::Error))
}

/// Normalize a `date` / `datetime` content type, optionally carrying an
/// LLM-inferred chrono strftime format suffix.
///
/// Accepts:
///   * `"date"` / `"datetime"` → returns the bare token
///   * `"date:<fmt>"` / `"datetime:<fmt>"` → returns the token verbatim when `<fmt>` is a
///     syntactically valid chrono strftime string; an empty or malformed `<fmt>` degrades to the
///     bare token (mirroring how `normalize_duration_token` degrades a bad `:N`)
///
/// Returns `None` for anything that is not a date/datetime token, so the caller
/// can fall back to the regular `CONTENT_TYPE_VOCAB` membership check.
///
/// Unlike `normalize_duration_token`, the input must NOT be fully lowercased by
/// the caller: chrono strftime specifiers are case-sensitive (`%m` month vs
/// `%M` minute, `%p` AM/PM). Only the token prefix (before the first `:`) is
/// case-folded here; the `<fmt>` suffix is preserved verbatim. Splitting on the
/// first `:` keeps colons inside the format (e.g. `%H:%M:%S`) intact.
pub(super) fn normalize_datetime_token(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let (head, fmt) = match raw.split_once(':') {
        Some((h, f)) => (h, Some(f)),
        None => (raw, None),
    };
    let token = match head.to_ascii_lowercase().as_str() {
        "date" => "date",
        "datetime" => "datetime",
        _ => return None,
    };
    match fmt {
        Some(fmt) if !fmt.is_empty() && is_valid_strftime(fmt) => Some(format!("{token}:{fmt}")),
        _ => Some(token.to_string()),
    }
}

/// Returns the bare-token prefix of a `content_type`, i.e. the part before the
/// first `:` (`"datetime:%F"` → `"datetime"`, `"duration:3600"` → `"duration"`).
/// Non-suffixed tokens are returned unchanged.
pub(crate) fn content_type_base(token: &str) -> &str {
    token.split(':').next().unwrap_or(token)
}

/// Extract the strftime format suffix from a `date`/`datetime` `content_type`,
/// when present and syntactically valid (e.g. `"date:%m/%d/%Y"` →
/// `Some("%m/%d/%Y")`). Bare tokens and non-date content types yield `None`.
pub(crate) fn content_type_date_format(content_type: &str) -> Option<&str> {
    let fmt = content_type
        .strip_prefix("datetime:")
        .or_else(|| content_type.strip_prefix("date:"))?;
    (!fmt.is_empty() && is_valid_strftime(fmt)).then_some(fmt)
}

/// Reformat an (RFC 3339-normalized) date string `value` using the strftime
/// format carried by `content_type`, when present. Returns `value` unchanged
/// when there is no inferred format, the value is empty, or it cannot be parsed.
///
/// This mirrors the markdown dictionary template's `datefmt` filter so the
/// JSON/TOON/JSONSchema outputs present date Min/Max in the same inferred
/// format as the markdown dictionary, instead of qsv's normalized RFC 3339.
pub(super) fn format_date_value<'a>(
    content_type: &str,
    value: &'a str,
) -> std::borrow::Cow<'a, str> {
    use std::borrow::Cow;
    if value.is_empty() {
        return Cow::Borrowed(value);
    }
    let Some(fmt) = content_type_date_format(content_type) else {
        return Cow::Borrowed(value);
    };
    // Disambiguate the parse using the inferred format's own field order: when
    // `%d` precedes `%m` the column is day-first, so an ambiguous value like
    // "01/02/2020" under `date:%d/%m/%Y` parses as 1 Feb (not 2 Jan) and
    // round-trips unchanged instead of being silently swapped. Min/Max are
    // RFC3339 (preference-invariant), so this only matters for raw Examples.
    match qsv_dateparser::parse_with_preference(
        value,
        strftime_dmy_preference(fmt).unwrap_or(false),
    ) {
        Ok(dt) => Cow::Owned(dt.format(fmt).to_string()),
        Err(_) => Cow::Borrowed(value),
    }
}

/// The DMY-vs-MDY preference a strftime format expresses, as understood by
/// `qsv_dateparser::parse_with_preference`:
///
/// - `Some(true)`  — day-first: the numeric day field precedes the numeric month.
/// - `Some(false)` — month-first: the numeric month precedes the numeric day, in a layout the
///   preference bit can actually act on.
/// - `None`        — the format expresses no *actionable* preference, so callers should fall back
///   to their own default (e.g. `QSV_PREFER_DMY`).
///
/// `None` covers two cases: formats with no numeric day and/or month (`%H:%M:%S`,
/// `%b %d, %Y`), and **year-leading** layouts (`%Y-%m-%d`, `%F`, `%y-%m-%d`).
/// The latter matters because `qsv_dateparser` only consults the preference bit for
/// slash-separated `d/m` values (its `slash_mdy_family`, regex `^\d{1,2}/\d{1,2}`);
/// year-leading values are read unambiguously regardless, so claiming "month-first"
/// there would override a caller's default for no reason.
///
/// Parses the format with chrono's `StrftimeItems` so every day/month padding
/// variant (`%d`, `%e`, `%-d`, `%0d`, `%_d`, `%m`, `%-m`, `%0m`, `%_m`, …) and every
/// compound specifier (`%F` → `%Y-%m-%d`, `%D` → `%m/%d/%y`) is recognized.
pub(crate) fn strftime_dmy_preference(fmt: &str) -> Option<bool> {
    use chrono::format::{Item, Numeric, StrftimeItems};
    let mut day_idx = None;
    let mut month_idx = None;
    let mut year_idx = None;
    for (i, item) in StrftimeItems::new(fmt).enumerate() {
        match item {
            Item::Numeric(Numeric::Day, _) if day_idx.is_none() => day_idx = Some(i),
            Item::Numeric(Numeric::Month, _) if month_idx.is_none() => month_idx = Some(i),
            Item::Numeric(Numeric::Year | Numeric::YearMod100 | Numeric::IsoYear, _)
                if year_idx.is_none() =>
            {
                year_idx = Some(i);
            },
            _ => {},
        }
    }
    let (d, m) = (day_idx?, month_idx?);
    if d < m {
        return Some(true);
    }
    // month-first, but a leading year makes the value unambiguous to the parser.
    // Keep this check gated on `m < d` so `%Y/%d/%m` stays day-first.
    if year_idx.is_some_and(|y| y < m) {
        return None;
    }
    Some(false)
}

/// Reformat the value part of each `"value [count]"` example line to the
/// `content_type`'s inferred date format, so the Examples column reads
/// consistently with the date-formatted Min/Max. Passthrough when
/// `content_type` carries no date format and on the `<ALL_UNIQUE>` sentinel.
/// The trailing ` [count]` suffix is preserved verbatim, and values that
/// cannot be parsed (frequency aggregation buckets like `Other…`/`(NULL)…`,
/// truncated `value…` entries) are left unchanged by `format_date_value`.
pub(super) fn format_date_examples(content_type: &str, examples: &str) -> String {
    if examples == "<ALL_UNIQUE>" || content_type_date_format(content_type).is_none() {
        return examples.to_string();
    }
    examples
        .lines()
        .map(|line| {
            // Split off a trailing " [count]" suffix (rfind so values that
            // themselves contain "[" aren't truncated mid-value), reformat the
            // value, then rejoin value + suffix.
            if let Some(idx) = line.rfind(" [")
                && line.ends_with(']')
            {
                let (value, suffix) = line.split_at(idx);
                format!("{}{suffix}", format_date_value(content_type, value))
            } else {
                format_date_value(content_type, line).into_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// LLM-inferred fields for a single dictionary column, keyed by field name in the
/// map returned by `parse_llm_dictionary_response`. `content_type` stays empty
/// unless `--infer-content-type` is set.
#[derive(Debug, Clone, Default)]
pub(super) struct LlmDictField {
    pub(super) label:        String,
    pub(super) description:  String,
    pub(super) content_type: String,
    /// Catalog concept ID (e.g. `geo.zip_code`); empty unless concept inference
    /// is on. Validated against `CONCEPT_VOCAB` in `parse_llm_dictionary_response`.
    pub(super) concept:      String,
    /// Analytical role (`dimension`/`measure`/`identifier`/`timestamp`); empty
    /// unless concept inference is on. Validated against `ROLE_VOCAB`.
    pub(super) role:         String,
    /// RAW null-sentinel tokens proposed by the LLM (e.g. `NULL`, `N/A`, `-999`).
    /// Deliberately unclassified here: the model proposes, `classify_null_values`
    /// (which alone can see the column's type and observed values) decides which
    /// are verifiable. Empty unless the dictionary prompt asked for them.
    pub(super) null_values:  Vec<String>,
    /// RAW `[min, max]` gauge scale proposed by the LLM for a numeric measure.
    /// `None` unless the dictionary prompt asked for it (under `--infer-content-type`)
    /// and the model returned a well-formed 2-number array with `min < max`. The
    /// role/stats VERIFICATION happens later in `combine_dictionary_entries`, not
    /// here — this struct only carries the model's raw proposal.
    pub(super) gauge_range:  Option<[f64; 2]>,
    /// RAW ISO-4217 alpha-3 currency code proposed by the LLM for a monetary measure,
    /// already trimmed, uppercased and checked against the ISO register in
    /// `parse_llm_dictionary_response`. `None` unless the dictionary prompt asked for it
    /// (under `--infer-content-type`). Whether the FIELD is really money (numeric + role
    /// measure + money-ish concept) is decided later by `verify_currency`, which alone sees
    /// the finalized role.
    pub(super) currency:     Option<String>,
    /// RAW UCUM unit code proposed by the LLM for a numeric measure, already trimmed and checked
    /// against `UCUM_UNIT_VOCAB` in `parse_llm_dictionary_response`. `None` unless the dictionary
    /// prompt asked for it (under `--infer-content-type`). Whether the FIELD is really a numeric
    /// measure — and whether it is a MONEY measure, whose unit is the currency instead — is
    /// decided later by `verify_unit`, which alone sees the finalized role and the verified
    /// currency.
    pub(super) unit:         Option<String>,
    /// RAW aggregation token proposed by the LLM for a numeric measure, already trimmed,
    /// lower-cased and checked against `AGG_VOCAB` in `parse_llm_dictionary_response`. `None`
    /// unless the dictionary prompt asked for it (under `--infer-content-type`). Whether the FIELD
    /// is really an aggregatable measure is decided later by `verify_aggregation`, which alone
    /// sees the finalized role.
    pub(super) aggregation:  Option<String>,
    /// RAW `DENOMINATOR_REGION_CONCEPTS` token proposed by the LLM for a numeric measure, naming
    /// the geography this column's VALUES describe — `geo.state` for a `state_pop` column (issue
    /// #4571). Already trimmed and checked against that list in `parse_llm_dictionary_response`.
    /// `None` unless the dictionary prompt asked for it (under `--infer-content-type`).
    ///
    /// Note this is a different question from the column's own `concept`, which for that same
    /// column is `measure.population` — the concept says what the values ARE, this says what
    /// geography they are defined AT. Whether the FIELD is really a numeric measure is decided
    /// later by `verify_geo_level`, which alone sees the finalized role.
    pub(super) geo_level:    Option<String>,
}

pub(crate) struct StatsRecord {
    pub(crate) field:       String,
    pub(crate) r#type:      String,
    pub(crate) cardinality: u64,
    pub(crate) nullcount:   u64,
    pub(crate) min:         String, // Empty string if not available
    pub(crate) max:         String, // Empty string if not available
    pub(crate) addl_cols:   IndexMap<String, String>, // Additional columns (preserves CSV order)
}

pub(crate) struct FrequencyRecord {
    pub(crate) field:      String,
    pub(crate) value:      String,
    pub(crate) count:      u64,
    pub(crate) percentage: f64,
    pub(crate) rank:       f64,
}

/// One weighted frequency sample for a field, carrying the qsv-computed
/// `percentage` and `rank` that the flat `examples` string discards. Populated
/// for the same top-N values shown in `examples`; consumed by the `SemanticMd`
/// formatter to render richer Frequency tables. `value` is already display-
/// formatted (bucket "…" suffix + `truncate_str` truncation) to match `examples`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct FreqDetail {
    pub(super) value:      String,
    pub(super) count:      u64,
    pub(super) percentage: f64,
    /// Dense rank from `frequency`; `0.0` for aggregation buckets (`Other…`/`(NULL)…`).
    pub(super) rank:       f64,
}

/// One row in the generated data dictionary. `label`, `description` and
/// `content_type` start empty and are filled by the LLM pass (`content_type`
/// only when `--infer-content-type` is set); all other fields are populated
/// deterministically from `StatsRecord` + `FrequencyRecord`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct DictionaryEntry {
    pub(super) name:                  String,
    pub(super) r#type:                String,
    pub(super) label:                 String,
    pub(super) description:           String,
    pub(super) content_type:          String, /* Curated semantic token; empty unless
                                               * --infer-content-type */
    pub(super) min:                   String, // Empty string if not available
    pub(super) max:                   String, // Empty string if not available
    pub(super) cardinality:           u64,
    pub(super) enumeration:           String, /* Empty if not enumerable, otherwise one value
                                               * per line */
    pub(super) null_count:            u64,
    pub(super) addl_cols:             IndexMap<String, String>, // Preserves column order
    pub(super) examples:              String,                   /* Format: "val1 [cnt1]\nval2
                                                                 * [cnt2]…"
                                                                 * or
                                                                 * "<ALL_UNIQUE>" */
    /// `examples` without the `--truncate-str` truncation (bucket "…" suffixes and the
    /// `<ALL_UNIQUE>` sentinel are identical in both). Truncation exists to bound the LLM
    /// prompt, so it still governs `examples` — which feeds the prompt and the CSV/JSON/
    /// semantic-md dictionaries — while the machine-facing JSON Schema output emits these
    /// exact values. `#[serde(default)]` keeps older cached dictionaries (written before this
    /// field existed) deserializable; an empty value falls back to `examples`.
    #[serde(default)]
    pub(super) examples_full:         String,
    /// Structured counterpart to `examples`, retaining per-value percentage and rank.
    /// `#[serde(default)]` keeps older cached dictionaries (written before this field
    /// existed) deserializable.
    #[serde(default)]
    pub(super) freq_details:          Vec<FreqDetail>,
    /// Structural "every row carries a distinct non-null value" flag (`cardinality ==
    /// rowcount`, no nulls), computed deterministically at generation time. Distinct
    /// from the overloaded `examples == "<ALL_UNIQUE>"` sentinel (which is also set for
    /// constant-value and `HIGH_CARDINALITY` columns at 100% frequency). Consumed by the
    /// `SemanticMd` formatter for primary-key inference. `#[serde(default)]` for cache
    /// backward-compatibility.
    #[serde(default)]
    pub(super) is_unique_id:          bool,
    /// Catalog-wide semantic identity used for cross-dataset join discovery
    /// (e.g. `geo.zip_code`). Deterministically seeded from `content_type` and
    /// refined by the LLM; empty unless content-type/concept inference is on.
    /// `#[serde(default)]` for cache backward-compatibility.
    #[serde(default)]
    pub(super) concept:               String,
    /// Analytical role: `dimension`, `measure`, `identifier`, or `timestamp`.
    /// `identifier`/`timestamp` are deterministic; the rest are LLM-filled with a
    /// type-based fallback. `#[serde(default)]` for cache backward-compatibility.
    #[serde(default)]
    pub(super) role:                  String,
    /// Null sentinels the LLM proposed AND that qsv independently confirmed are
    /// present as literal values in this `String` column. The confirmation is one
    /// of PRESENCE, not of meaning: qsv verifies the literal occurs here; that it
    /// stands for "missing" remains the LLM's judgment. Spellings are the ones
    /// OBSERVED in the data (every casing), not the model's echo of them.
    ///
    /// Strictly wider than what `qsv denull` reports: denull confirms only columns
    /// that would promote to a numeric type once blanked, so a purely categorical
    /// column (`status` = ok/pending/NULL) is confirmed here and ignored there.
    /// `#[serde(default)]` for cache backward-compatibility.
    #[serde(default)]
    pub(super) null_values:           Vec<String>,
    /// Null sentinels the LLM proposed that qsv CANNOT confirm by scanning —
    /// numeric/date placeholders (`-999`, `9999`, `9999-12-31`) that parse as
    /// valid values of the column's type, or tokens never observed in the data.
    /// These are unfalsifiable by construction: `-999` is a legal integer and no
    /// scan can distinguish it from a real reading. Emitted with
    /// `confirm_required: true` so no consumer can auto-apply a guess.
    /// `#[serde(default)]` for cache backward-compatibility.
    #[serde(default)]
    pub(super) null_candidates:       Vec<String>,
    /// Optional `[min, max]` canonical scale for a KPI gauge on a numeric MEASURE
    /// (e.g. `[0, 100]` for a percent, `[0, 5]` for a rating). The LLM proposes it
    /// only under `--infer-content-type`; `combine_dictionary_entries` then keeps it
    /// ONLY when the column's finalized `role` is `measure` AND the observed
    /// `[min, max]` lies inside the proposed range — an unfalsifiable or
    /// out-of-scale range is dropped, mirroring the propose-then-verify discipline
    /// of `null_values`. Consumed by `viz smart --dictionary` to draw a gauge tile
    /// (`x-qsv.gauge_range`). `#[serde(default)]` for cache backward-compatibility.
    #[serde(default)]
    pub(super) gauge_range:           Option<[f64; 2]>,
    /// Optional ISO-4217 alpha-3 code (e.g. `USD`) naming the currency a monetary MEASURE is
    /// denominated in. The LLM proposes it only under `--infer-content-type`;
    /// `verify_currency` then keeps it ONLY when the column is a numeric measure that reads as
    /// money — the same propose-then-verify discipline as `gauge_range`. Consumed by
    /// `viz smart --dictionary` (`x-qsv.currency`) to prefix the column's KPI tile with the
    /// currency symbol and name the currency in its panel subtitle.
    /// `#[serde(default)]` for cache backward-compatibility.
    #[serde(default)]
    pub(super) currency:              Option<String>,
    /// Optional curated-UCUM code (e.g. `Cel`, `kW.h`) naming the physical unit a numeric MEASURE
    /// is expressed in. The LLM proposes it only under `--infer-content-type`; `verify_unit` then
    /// keeps it ONLY when the column is a numeric measure that is not already denominated in a
    /// currency — the same propose-then-verify discipline as `gauge_range` and `currency`.
    /// Consumed by `viz smart --dictionary` (`x-qsv.unit`), which names the unit in the column's
    /// panel SUBTITLE and suffixes its KPI tile with the display symbol. Not an axis title:
    /// `viz smart`'s distribution panels are deliberately title-less on both axes to keep the
    /// cells compact, so the panel title + subtitle is where a column's identity is stated.
    /// `#[serde(default)]` for cache backward-compatibility.
    #[serde(default)]
    pub(super) unit:                  Option<String>,
    /// Optional `AGG_VOCAB` token (`sum`/`mean`) declaring how this numeric MEASURE
    /// combines across a group. The LLM proposes it only under `--infer-content-type`;
    /// `verify_aggregation` then keeps it ONLY when the column is a numeric measure — the same
    /// propose-then-verify discipline as `gauge_range` and `currency`. Consumed by
    /// `viz smart --dictionary` (`x-qsv.aggregation`), where it OVERRIDES the
    /// `is_intensive_measure` label heuristic — the language-neutral signal that a per-unit
    /// price must not be summed (issue #4401). `#[serde(default)]` for cache
    /// backward-compatibility.
    #[serde(default)]
    pub(super) aggregation:           Option<String>,
    /// Optional name of the column holding this REGION column's denominator, emitted as
    /// `x-qsv.denominator.column` and read by `viz smart --dictionary` to chart a rate map
    /// beside the raw count map (issue #4394).
    ///
    /// Unlike every other optional annotation here, this one is NOT proposed by the LLM:
    /// `verify_denominators` DERIVES it from the finalized concepts of the dictionary as a
    /// whole — the LLM's only contribution is tagging one column `measure.population`. It is
    /// therefore a cross-column fact, which is why it cannot be computed inside the per-entry
    /// verify loop (when `entries[0]` is being finalized, `entries[5]`'s concept is not yet
    /// final) and instead runs as a second pass that is the field's SOLE writer.
    /// `#[serde(default)]` for cache backward-compatibility.
    #[serde(default)]
    pub(super) denominator:           Option<String>,
    /// On a MEASURE column: the geography this column's own VALUES describe, as a
    /// `DENOMINATOR_REGION_CONCEPTS` token — `geo.state` on a `state_pop` column (issue #4571).
    ///
    /// Distinct from `concept`, which on that same column is `measure.population`: the concept
    /// says what the values ARE, this says what geography they are defined AT. There was no slot
    /// for the latter before this field, which is why `verify_denominators` had to infer
    /// granularity from cardinality — the KNOWN HOLE its doc comment describes.
    ///
    /// The LLM proposes it only under `--infer-content-type`; `verify_geo_level` then keeps it
    /// ONLY when the column is a numeric measure — the same propose-then-verify discipline as
    /// `gauge_range`, `currency` and `unit`.
    ///
    /// NEVER EMITTED. It exists to be read by `verify_denominators`, which copies it onto the
    /// REGION columns as `denominator_geo_level`; that copy is what reaches the sidecar. A level
    /// on the measure column would be a second copy of the same fact, free to drift from the
    /// first under hand-editing.
    /// `#[serde(default)]` for cache backward-compatibility.
    #[serde(default)]
    pub(super) geo_level:             Option<String>,
    /// On a REGION column: the geography the column named by `denominator` is defined at, copied
    /// from that column's `geo_level` and emitted as `x-qsv.denominator.level` (issue #4571).
    ///
    /// Same value as `geo_level` above, on a different row and meaning a different thing — there
    /// it is the measure's own level, here it is the level of the measure this region points at.
    /// Read `viz smart --dictionary`-side against the region column's own concept: a denominator
    /// from a COARSER geography than the region key produces a confident, wrong rate map, and
    /// cardinality cannot tell that case from a legitimate one (issue #4526).
    ///
    /// ⚠️ NOT CANONICALIZED. This is the raw accepted token, so encoding-equivalent spellings of
    /// one areal unit stay distinct — a `geo.state` level against a `geo.state_fips` region names
    /// the same geography and must still compare equal. Collapsing them HERE would not help: the
    /// region side of that comparison is the column's own concept, which this producer does not
    /// author, so the consumer needs an alias map either way and a producer-side collapse would
    /// only discard what the model actually said (never emitted anywhere else) while sharpening
    /// nothing. That map now lives on the consumer as `viz::geo_level_class` (issue #4526), which
    /// is the right home for it — deliberately, because the pairs are not all obvious:
    /// `geo.zip_code` and `geo.zcta` are NOT interchangeable, and issue #4524 split them for
    /// exactly that reason, so `geo_level_class` keeps them in separate classes.
    ///
    /// DERIVED, not proposed, and written by the same sole-writer pass as `denominator` — the two
    /// are cleared and set together, so a region can never carry a level for a hint it no longer
    /// has. `#[serde(default)]` for cache backward-compatibility.
    #[serde(default)]
    pub(super) denominator_geo_level: Option<String>,
}

/// Parse the `stats` CSV into structured records, returning the records plus
/// the ordered list of additional (non-standard) column names in CSV order.
pub(crate) fn parse_stats_csv(stats_csv: &str) -> CliResult<(Vec<StatsRecord>, Vec<String>)> {
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_csv.as_bytes());

    let headers = rdr.headers()?.clone();

    let std_cols: HashSet<&str> = ["field", "type", "cardinality", "nullcount", "min", "max"]
        .iter()
        .copied()
        .collect();

    let field_idx = headers
        .iter()
        .position(|h| h == "field")
        .ok_or_else(|| CliError::Other("Stats CSV missing 'field' column".to_string()))?;

    let type_idx = headers
        .iter()
        .position(|h| h == "type")
        .ok_or_else(|| CliError::Other("Stats CSV missing 'type' column".to_string()))?;

    let cardinality_idx = headers.iter().position(|h| h == "cardinality");
    let nullcount_idx = headers
        .iter()
        .position(|h| h == "nullcount")
        .ok_or_else(|| CliError::Other("Stats CSV missing 'nullcount' column".to_string()))?;
    let min_idx = headers.iter().position(|h| h == "min");
    let max_idx = headers.iter().position(|h| h == "max");

    let addl_col_indices: Vec<(usize, String)> = headers
        .iter()
        .enumerate()
        .filter_map(|(idx, header)| {
            if std_cols.contains(header) {
                None
            } else {
                Some((idx, header.to_string()))
            }
        })
        .collect();

    let mut records = Vec::new();

    for result in rdr.records() {
        let record = result?;
        let field = record
            .get(field_idx)
            .ok_or_else(|| CliError::Other("Stats CSV record missing field value".to_string()))?
            .to_string();

        let r#type = record
            .get(type_idx)
            .ok_or_else(|| CliError::Other("Stats CSV record missing type value".to_string()))?
            .to_string();

        let cardinality = cardinality_idx
            .and_then(|idx| record.get(idx))
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);

        let nullcount = record
            .get(nullcount_idx)
            .ok_or_else(|| CliError::Other("Stats CSV record missing nullcount value".to_string()))?
            .parse::<u64>()
            .map_err(|e| CliError::Other(format!("Failed to parse nullcount: {e}")))?;

        let min = min_idx
            .and_then(|idx| record.get(idx))
            .map(std::string::ToString::to_string)
            .unwrap_or_default();

        let max = max_idx
            .and_then(|idx| record.get(idx))
            .map(std::string::ToString::to_string)
            .unwrap_or_default();

        let mut addl_cols = IndexMap::new();
        for (idx, col_name) in &addl_col_indices {
            let value = record
                .get(*idx)
                .map(std::string::ToString::to_string)
                .unwrap_or_default();
            addl_cols.insert(col_name.clone(), value);
        }

        records.push(StatsRecord {
            field,
            r#type,
            cardinality,
            nullcount,
            min,
            max,
            addl_cols,
        });
    }

    let ordered_col_names: Vec<String> =
        addl_col_indices.into_iter().map(|(_, name)| name).collect();

    Ok((records, ordered_col_names))
}

/// Parse the `frequency` CSV into structured records.
pub(crate) fn parse_frequency_csv(frequency_csv: &str) -> CliResult<Vec<FrequencyRecord>> {
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(true)
        .from_reader(frequency_csv.as_bytes());

    let headers = rdr.headers()?.clone();

    let field_idx = headers
        .iter()
        .position(|h| h == "field")
        .ok_or_else(|| CliError::Other("Frequency CSV missing 'field' column".to_string()))?;

    let value_idx = headers
        .iter()
        .position(|h| h == "value")
        .ok_or_else(|| CliError::Other("Frequency CSV missing 'value' column".to_string()))?;

    let count_idx = headers
        .iter()
        .position(|h| h == "count")
        .ok_or_else(|| CliError::Other("Frequency CSV missing 'count' column".to_string()))?;

    let percentage_idx = headers
        .iter()
        .position(|h| h == "percentage")
        .ok_or_else(|| CliError::Other("Frequency CSV missing 'percentage' column".to_string()))?;

    let rank_idx = headers
        .iter()
        .position(|h| h == "rank")
        .ok_or_else(|| CliError::Other("Frequency CSV missing 'rank' column".to_string()))?;

    let mut records = Vec::new();

    for result in rdr.records() {
        let record = result?;
        let field = record
            .get(field_idx)
            .ok_or_else(|| CliError::Other("Frequency CSV record missing field value".to_string()))?
            .to_string();

        let value = record
            .get(value_idx)
            .ok_or_else(|| CliError::Other("Frequency CSV record missing value".to_string()))?
            .to_string();

        let count = record
            .get(count_idx)
            .ok_or_else(|| CliError::Other("Frequency CSV record missing count".to_string()))
            .and_then(|s| {
                if s.is_empty() {
                    Ok(0)
                } else {
                    s.parse::<u64>().map_err(|e| {
                        CliError::Other(format!("Failed to parse count in frequency CSV: {e}"))
                    })
                }
            })?;

        let percentage = record
            .get(percentage_idx)
            .ok_or_else(|| CliError::Other("Frequency CSV record missing percentage".to_string()))
            .and_then(|s| {
                if s.is_empty() {
                    Ok(0.0)
                } else {
                    s.parse::<f64>().map_err(|e| {
                        CliError::Other(format!("Failed to parse percentage in frequency CSV: {e}"))
                    })
                }
            })?;

        let rank = record
            .get(rank_idx)
            .ok_or_else(|| CliError::Other("Frequency CSV record missing rank".to_string()))
            .and_then(|s| {
                if s.is_empty() {
                    Ok(0.0)
                } else {
                    s.parse::<f64>().map_err(|e| {
                        CliError::Other(format!("Failed to parse rank in frequency CSV: {e}"))
                    })
                }
            })?;

        records.push(FrequencyRecord {
            field,
            value,
            count,
            percentage,
            rank,
        });
    }

    Ok(records)
}

/// Generate dictionary entries deterministically from `stats` + `frequency`
/// data. Label and Description are left empty for the LLM pass to fill.
///
/// When `infer_content_type` is set, `content_type` is also deterministically
/// pre-set to `"unique_id"` for fields where `cardinality == rowcount` with no
/// nulls. The detection is structural (single frequency row whose
/// `count == cardinality`), not text-matching, so it works regardless of the
/// `frequency --all-unique-text` setting and won't be confused by fields whose
/// values literally contain the string `<ALL_UNIQUE>`. All other fields'
/// `content_type` stays empty and is filled by the LLM pass.
pub(super) fn generate_code_based_dictionary(
    stats_records: &[StatsRecord],
    frequency_records: &[FrequencyRecord],
    enum_threshold: usize,
    num_examples: u16,
    truncate_str: usize,
    addl_cols: &[String],
    infer_content_type: bool,
) -> Vec<DictionaryEntry> {
    let mut frequency_by_field: HashMap<String, Vec<&FrequencyRecord>> = HashMap::new();
    for freq_record in frequency_records {
        frequency_by_field
            .entry(freq_record.field.clone())
            .or_default()
            .push(freq_record);
    }

    let mut dictionary_entries = Vec::new();

    for stats_record in stats_records {
        let field_name = &stats_record.field;
        let field_frequencies = frequency_by_field
            .get(field_name)
            .cloned()
            .unwrap_or_default();

        let enumeration = if stats_record.cardinality <= enum_threshold as u64 {
            // Check for rank=0 "Other" bucket or <ALL_UNIQUE> sentinel
            let has_other = field_frequencies
                .iter()
                .any(|f| f.rank == 0.0 && !f.value.contains("<ALL_UNIQUE>"));
            if has_other {
                String::new()
            } else {
                let mut enum_values: Vec<String> = field_frequencies
                    .iter()
                    .filter(|f| !f.value.contains("<ALL_UNIQUE>"))
                    .map(|f| f.value.clone())
                    .collect();
                enum_values.sort();
                enum_values.join("\n")
            }
        } else {
            String::new()
        };

        let (examples, examples_full, freq_details) = if field_frequencies
            .iter()
            .any(|f| (f.percentage - 100.0).abs() < 0.0001)
        {
            (
                "<ALL_UNIQUE>".to_string(),
                "<ALL_UNIQUE>".to_string(),
                Vec::new(),
            )
        } else {
            let mut sorted_freqs = field_frequencies.clone();
            sorted_freqs.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.value.cmp(&b.value)));

            let mut top_n: Vec<String> = Vec::new();
            let mut top_n_full: Vec<String> = Vec::new();
            let mut details: Vec<FreqDetail> = Vec::new();
            for f in sorted_freqs.iter().take(num_examples as usize) {
                // For frequency bucket entries (rank == 0.0), strip the redundant
                // "(n)" count and append "…" to disambiguate from literal values with
                // the same name (e.g. bucket "Other… [4,091]" vs literal "Other [2,006]")
                let raw_value = if f.rank == 0.0 {
                    let base = if let Some(pos) = f.value.rfind(" (") {
                        &f.value[..pos]
                    } else {
                        &f.value
                    };
                    format!("{base}…")
                } else {
                    f.value.clone()
                };

                let v = if truncate_str > 0 && raw_value.chars().count() > truncate_str {
                    let mut s = raw_value.chars().take(truncate_str).collect::<String>();
                    s.push('…');
                    s
                } else {
                    raw_value.clone()
                };
                top_n.push(format!("{} [{}]", v, f.count));
                // untruncated counterpart — the bucket "…" suffix above is already applied, so
                // only the `truncate_str` step is skipped. Consumed by the JSON Schema output
                // (machine-facing, and what `viz --dict-info` renders); the prompt and the
                // CSV/JSON/semantic-md dictionaries keep the truncated `examples`.
                top_n_full.push(format!("{raw_value} [{}]", f.count));
                details.push(FreqDetail {
                    value:      v,
                    count:      f.count,
                    percentage: f.percentage,
                    rank:       f.rank,
                });
            }

            (top_n.join("\n"), top_n_full.join("\n"), details)
        };

        let mut entry_addl_cols = IndexMap::new();
        for col_name in addl_cols {
            if let Some(value) = stats_record.addl_cols.get(col_name) {
                entry_addl_cols.insert(col_name.clone(), value.clone());
            }
        }

        // Deterministically classify fields where every row carries a distinct
        // non-null value as `unique_id`. qsv's frequency command emits an
        // ALL_UNIQUE sentinel row exactly when `cardinality == rowcount` (a
        // single row with `count == rowcount` and `percentage == 100.0`). We
        // detect that structurally — `len() == 1` + `count == cardinality` —
        // rather than matching the literal `<ALL_UNIQUE>` text so that:
        //   - a real field whose values literally contain the string "<ALL_UNIQUE>" isn't
        //     mislabeled (constants have `cardinality == 1`; mixed fields produce more than one
        //     frequency row);
        //   - a custom `frequency --all-unique-text` sentinel is still detected correctly (the text
        //     doesn't matter, only the structural cardinality==count invariant does);
        //   - HIGH_CARDINALITY sentinel rows (also single-row, percentage 100.0, count == rowcount)
        //     are excluded because for them `cardinality < rowcount == count`.
        // Also requires `cardinality > 1` and `nullcount == 0` to enforce
        // the semantic contract (every row has a distinct non-null value), and that the
        // single row covers the whole column (`percentage == 100.0`). The percentage
        // guard rejects truncated/custom frequency data (e.g. `--limit 1 --no-other` or a
        // `file:` frequency CSV) where the lone emitted top row's `count` coincidentally
        // equals the column cardinality even though the column is not unique.
        // Pre-set value takes precedence over whatever the LLM returns (see
        // `combine_dictionary_entries`). Only populate when `--infer-content-type`
        // is on; otherwise the `content_type` column is suppressed entirely.
        //
        // `Float` is exempt: keys are integers, strings or timestamps, whereas a continuous
        // measurement at full precision (a price, a coordinate, a duration) is all-unique as a
        // matter of course. Stamping those `unique_id` made `viz smart --bivariate` (which infers a
        // dictionary) route every such measure to Skip, dropping it from all panels (#4653).
        let is_all_unique = stats_record.cardinality > 1
            && stats_record.nullcount == 0
            && stats_record.r#type != "Float"
            && field_frequencies.len() == 1
            && field_frequencies[0].count == stats_record.cardinality
            && (field_frequencies[0].percentage - 100.0).abs() < 0.0001;
        // Deterministically stamp the bare `content_type` token. `unique_id`
        // keeps priority over `date`/`datetime` (a unique timestamp key is
        // still a key). `date`/`datetime` are derived from the stats `Type`
        // column; the LLM later supplies only the optional strftime `:<fmt>`
        // suffix (merged in `combine_dictionary_entries`).
        let content_type = if !infer_content_type {
            String::new()
        } else if is_all_unique {
            "unique_id".to_string()
        } else {
            match stats_record.r#type.as_str() {
                "Date" => "date".to_string(),
                "DateTime" => "datetime".to_string(),
                _ => String::new(),
            }
        };

        // Deterministically seed `concept` + `role`, gated on the same flag as
        // `content_type`. `concept` seeds from the content_type token (e.g.
        // `zip_code` → `geo.zip_code`); `role` from the structural unique-id flag
        // (`identifier`) and the stats Date/DateTime type (`timestamp`). The LLM
        // fills/refines empty or non-authoritative values in
        // `combine_dictionary_entries`.
        let (concept, role) = if infer_content_type {
            let concept = concept_from_content_type(content_type_base(&content_type))
                .map(ToString::to_string)
                .unwrap_or_default();
            let role = if is_all_unique {
                "identifier".to_string()
            } else {
                match stats_record.r#type.as_str() {
                    "Date" | "DateTime" => "timestamp".to_string(),
                    _ => String::new(),
                }
            };
            (concept, role)
        } else {
            (String::new(), String::new())
        };

        dictionary_entries.push(DictionaryEntry {
            name: stats_record.field.clone(),
            r#type: stats_record.r#type.clone(),
            label: String::new(),       // Filled by LLM
            description: String::new(), // Filled by LLM
            content_type,               /* Pre-set to "unique_id" for ALL_UNIQUE fields;
                                         * otherwise filled by LLM */
            min: stats_record.min.clone(),
            max: stats_record.max.clone(),
            cardinality: stats_record.cardinality,
            enumeration,
            null_count: stats_record.nullcount,
            addl_cols: entry_addl_cols,
            examples,
            examples_full,
            freq_details,
            is_unique_id: is_all_unique,
            concept,
            role,
            // Filled by the LLM pass via `classify_null_values`; there is no
            // deterministic seed, since proposing a sentinel requires judgment.
            null_values: Vec::new(),
            null_candidates: Vec::new(),
            // Proposed by the LLM pass (measure gauges) and verified against the
            // observed min/max in `combine_dictionary_entries`; no deterministic seed.
            gauge_range: None,
            // Likewise proposed by the LLM pass and verified in `verify_currency`. Nothing in
            // the stats can reveal the currency of a bare number, so there is no seed.
            currency: None,
            // Likewise proposed by the LLM pass and verified in `verify_unit`. A unit is a fact
            // about what the number MEASURES, and the stats see only its magnitude -- a column of
            // values around 20 is as plausibly °C as it is km or kg.
            unit: None,
            // Likewise proposed by the LLM pass and verified in `verify_aggregation`. Extensive
            // vs intensive is a question about what the number MEANS, which the stats cannot
            // answer -- `sum` is not a safe seed, since assuming additivity is the very bug
            // this field exists to fix (issue #4401).
            aggregation: None,
            // Derived, not proposed: `verify_denominators` is the sole writer, and it needs the
            // FINALIZED concepts of every column, which do not exist yet at this point.
            denominator: None,
            geo_level: None,
            denominator_geo_level: None,
        });
    }

    dictionary_entries
}

/// Merge a single LLM-supplied `content_type` onto the (possibly
/// deterministically pre-stamped) `current` value, returning the value the
/// entry should hold. Encodes the whole `content_type` merge contract:
///
/// * A code-stamped `date`/`datetime` column (`current` base is `date`/`datetime`) only accepts an
///   LLM value that agrees on the base token AND carries a strftime `:<fmt>` suffix — the LLM may
///   add or correct the format but never reclassify the column or wipe a known format back to bare.
/// * `unique_id` is deterministic — the LLM can never override it.
/// * The LLM may never introduce a `date`/`datetime` token onto a column the stats did not type as
///   such (only the deterministic stamp may), and never supply `unique_id`.
/// * Otherwise an LLM token is written into an empty slot; when `allow_override` is set (the refine
///   pass) it may also replace an existing non-`unique_id`, non-date token.
fn merge_content_type(current: &str, llm: &str, allow_override: bool) -> String {
    let current_base = content_type_base(current);
    if current_base == "date" || current_base == "datetime" {
        if llm.contains(':') && content_type_base(llm) == current_base {
            return llm.to_string();
        }
        return current.to_string();
    }
    if current == "unique_id" {
        return current.to_string();
    }
    if !llm.is_empty()
        && llm != "unique_id"
        && !matches!(content_type_base(llm), "date" | "datetime")
        && (current.is_empty() || allow_override)
    {
        return llm.to_string();
    }
    current.to_string()
}

/// Merge code-generated dictionary entries with the LLM-generated fields (Label,
/// Description and, when `--infer-content-type` is set, Content Type) keyed by
/// field name.
///
/// `content_type` merge contract — see `merge_content_type`:
/// - Code-derived `content_type` always wins. `generate_code_based_dictionary` stamps `"unique_id"`
///   on `<ALL_UNIQUE>` fields and bare `"date"`/`"datetime"` on `Date`/`DateTime`-typed fields.
/// - For a code-stamped `date`/`datetime` field the LLM may only contribute the strftime `:<fmt>`
///   suffix; it can neither reclassify the column nor introduce a `date`/`datetime` token on a
///   non-date column.
/// - LLM-supplied `"unique_id"` is refused (defense in depth — the parser also strips it).
///
/// When `infer_content_type` is set, this is the single point that guarantees
/// every entry has a non-empty `content_type`: any field the LLM classified
/// with an invalid token, omitted the `content_type` key for, or left out of
/// its response entirely falls back to `"unknown"`.
/// Split one field's raw null-sentinel proposals into a VERIFIABLE bucket and an
/// UNVERIFIABLE one. The model proposes; this function - which alone sees the
/// column's type and the values actually present in it - decides. The model cannot
/// promote its own guess into the trusted bucket, mirroring the deterministic-only
/// contract that makes `parse_llm_dictionary_response` refuse an LLM `unique_id`.
///
/// "Trusted" means only that the literal is PRESENT in the column. Whether it
/// actually denotes a missing value is the model's call, and nothing downstream
/// acts on it automatically.
///
/// `null_text` is `frequency`'s label for the already-empty cells it aggregates into
/// the null row (default `(NULL)`). That label is DISPLAY, not data - yet it is right
/// there in the Frequency Distribution the model reads, and models do propose it
/// (observed on real data, on a file `denull --apply` had just cleaned). A proposal
/// that merely echoes the label is dropped outright rather than demoted, because it
/// describes cells qsv ALREADY counts as null. It is dropped only when the token is
/// not among `observed`: a column that genuinely holds the literal text `(NULL)` as a
/// value still confirms it normally.
///
/// A proposal is trusted only when BOTH hold:
///   * `qsv_type` is `String` - the only type whose sentinels are detectable at all. A `-999` in an
///     `Integer` column parses as a valid integer; no scan can tell it from a real reading (and a
///     well-depth column legitimately reaches `-140`), so it can never be confirmed.
///   * the token appears in `observed`, the column's real values.
///
/// `observed` must be the FULL set of raw frequency values for the column (see
/// `usable_samples_by_field`), never the display `examples`/`freq_details` subset:
/// those are capped at `--num-examples` and are truncated for display, so a
/// sentinel at rank 6 - or a long one rendered as `NOT APPLICAB…` - would be
/// falsely demoted, or worse, a truncated prefix confirmed.
///
/// Matching is ASCII-case-insensitive (models don't reliably echo casing), but the
/// emitted spellings are the ones found IN THE DATA, never the model's echo - and
/// every observed casing is emitted, because a consumer must know every spelling it
/// would have to blank. Everything else falls through to `null_candidates`, carrying
/// the model's raw token for a human to confirm.
fn classify_null_values(
    qsv_type: &str,
    observed: &[&str],
    proposed: &[String],
    null_text: &str,
) -> (Vec<String>, Vec<String>) {
    let is_string_col = qsv_type == "String";

    let mut confirmed: Vec<String> = Vec::new();
    let mut candidates: Vec<String> = Vec::new();

    for token in proposed {
        let token = token.trim();
        if token.is_empty() {
            continue;
        }
        let matches: Vec<&str> = if is_string_col {
            observed
                .iter()
                .filter(|v| v.eq_ignore_ascii_case(token))
                .copied()
                .collect()
        } else {
            Vec::new()
        };
        // The model echoed frequency's null-row LABEL, and no real value matches it.
        // Those cells are already null; reporting the label as a sentinel would be
        // noise on data that has none. Checked after `matches` so a column genuinely
        // holding the literal text still confirms it.
        if matches.is_empty() && token.eq_ignore_ascii_case(null_text) {
            continue;
        }
        // A non-numeric token cannot occur in a numeric column: if a single cell held the
        // text "NULL", `stats` could not have typed the column Integer/Float. Such a
        // proposal is IMPOSSIBLE, not merely unconfirmable, so drop it instead of asking a
        // human to confirm a cell that cannot exist. A numeric placeholder (-999) parses
        // fine and still rides through as a candidate - that is the whole point.
        if (qsv_type == "Integer" || qsv_type == "Float") && token.parse::<f64>().is_err() {
            continue;
        }
        if matches.is_empty() {
            if !candidates.iter().any(|c| c == token) {
                candidates.push(token.to_string());
            }
        } else {
            for m in matches {
                if !confirmed.iter().any(|c| c == m) {
                    confirmed.push(m.to_string());
                }
            }
        }
    }
    (confirmed, candidates)
}

/// The raw null-sentinel proposals to classify, per field.
///
/// For a `--two-pass` run, `refine` wins only where it actually re-states a field's
/// sentinels: the refine prompt never asks for them, so an empty refine list means
/// "not re-stated", NOT "retracted". Taking it unconditionally would wipe the first
/// pass's sentinels on every two-pass run - the same invariant that guards
/// Label/Description in `combine_dictionary_entries_with_baseline`.
pub(super) fn null_value_proposals(
    baseline: &HashMap<String, LlmDictField>,
    refine: Option<&HashMap<String, LlmDictField>>,
) -> HashMap<String, Vec<String>> {
    let mut proposals: HashMap<String, Vec<String>> = baseline
        .iter()
        .filter(|(_, f)| !f.null_values.is_empty())
        .map(|(name, f)| (name.clone(), f.null_values.clone()))
        .collect();
    if let Some(refine) = refine {
        for (name, f) in refine {
            if !f.null_values.is_empty() {
                proposals.insert(name.clone(), f.null_values.clone());
            }
        }
    }
    proposals
}

/// Stamp each entry's `null_values` / `null_candidates` from the LLM's raw proposals,
/// classified against the column's real values.
///
/// Deliberately a separate pass rather than part of `combine_dictionary_entries`:
/// classification needs the frequency records (for the full observed-value set) and
/// `null_text`, neither of which the combine step has - and building the sample map
/// once here is cheaper than rebuilding it per entry.
///
/// A no-op when the LLM proposed nothing, which is the case whenever the dictionary
/// prompt did not ask (i.e. without `--infer-null-values`).
pub(super) fn apply_null_value_classification(
    entries: &mut [DictionaryEntry],
    proposals: &HashMap<String, Vec<String>>,
    frequency_records: &[FrequencyRecord],
    null_text: &str,
) {
    if proposals.is_empty() {
        return;
    }
    // Excludes the rank-0 "Other" bucket, the `<ALL_UNIQUE>` sentinel and the emitted
    // null row, and yields RAW (untruncated) values - exactly the confirmation set.
    let samples_by_field = usable_samples_by_field(frequency_records, entries, null_text);
    for entry in entries.iter_mut() {
        let Some(proposed) = proposals.get(&entry.name) else {
            continue;
        };
        let observed: &[&str] = samples_by_field
            .get(entry.name.as_str())
            .map_or(&[], Vec::as_slice);
        let (confirmed, candidates) =
            classify_null_values(&entry.r#type, observed, proposed, null_text);
        entry.null_values = confirmed;
        entry.null_candidates = candidates;
    }
}

pub(super) fn combine_dictionary_entries(
    mut code_entries: Vec<DictionaryEntry>,
    llm_fields: &HashMap<String, LlmDictField>,
    infer_content_type: bool,
) -> Vec<DictionaryEntry> {
    for entry in &mut code_entries {
        if let Some(llm) = llm_fields.get(&entry.name) {
            entry.label = llm.label.clone();
            entry.description = llm.description.clone();
            entry.content_type = merge_content_type(&entry.content_type, &llm.content_type, false);
            entry.concept = merge_concept(&entry.concept, &llm.concept, false);
            entry.role = merge_role(&entry.role, &llm.role, false);
            entry.gauge_range = llm.gauge_range;
            entry.currency = llm.currency.clone();
            entry.unit = llm.unit.clone();
            entry.aggregation = llm.aggregation.clone();
            entry.geo_level = llm.geo_level.clone();
        }
        if infer_content_type {
            if entry.content_type.is_empty() {
                entry.content_type = "unknown".to_string();
            }
            coerce_role_concept(entry);
            // AFTER role is finalized: keep the proposed gauge scale only if the
            // column is a measure and its observed range fits inside it.
            verify_gauge_range(entry);
            // AFTER role AND concept are finalized: keep the proposed currency only if the
            // column is a numeric measure that reads as money.
            verify_currency(entry);
            // AFTER role is finalized AND the currency is verified: keep the proposed unit only
            // if the column is a numeric measure that is not already money (currency IS the unit
            // for money). Must follow `verify_currency` so a REJECTED currency cannot suppress it.
            verify_unit(entry);
            // AFTER role is finalized: keep the proposed aggregation only if the column is a
            // numeric measure (the only thing an aggregation verb can describe).
            verify_aggregation(entry);
            // AFTER role is finalized: keep the proposed geo level only if the column is a
            // numeric measure (the only thing that can be measured over a geography).
            verify_geo_level(entry);
        }
    }
    // AFTER every entry's role and concept are final: a denominator is a statement about a PAIR
    // of columns, so it cannot be derived inside the loop above (issue #4394).
    if infer_content_type {
        verify_denominators(&mut code_entries);
    }
    code_entries
}

fn coerce_role_concept(entry: &mut DictionaryEntry) {
    // Backfill the deterministic concept mapping from the now-merged `content_type`
    // before defaulting to "unknown". This recovers the documented mapping when a
    // model (or an older cached response, or a custom prompt) returns a valid
    // `content_type` like `zip_code` but supplies no concept — either omitting it
    // (empty) or emitting the literal `"unknown"` (a valid vocab token). The seed in
    // `generate_code_based_dictionary` only sees the pre-LLM (deterministic)
    // content_type, so this is the merge path's chance to apply it.
    if entry.concept.is_empty() || entry.concept == "unknown" {
        entry.concept = concept_from_content_type(content_type_base(&entry.content_type))
            .map_or_else(|| "unknown".to_string(), ToString::to_string);
    }
    if entry.role.is_empty() {
        entry.role = if entry.r#type == "Integer" || entry.r#type == "Float" {
            "measure".to_string()
        } else {
            "dimension".to_string()
        };
    }

    let base = content_type_base(&entry.content_type);

    // issue #4177: `content_type` constrains `role`. The LLM infers `content_type`,
    // `role`, and `concept` independently, so it can emit contradictions like a
    // `time` column tagged `role: measure` (a clock time is not a quantity to
    // aggregate). Downstream consumers (e.g. `viz smart`'s `derive_semantics`) route
    // on `role`, so the contradiction becomes a visible defect. Reconcile here — the
    // single coercion choke point shared by both merge paths:
    //   - a temporal content_type is always a `timestamp` (overrides any role);
    //   - `money` is always a `measure` (overrides any role) - it is the vocabulary's only numeric
    //     token, and a model that emits `content_type: money` with `role: dimension` would
    //     otherwise keep `dimension`, silently disqualifying the column from the `verify_currency`
    //     / `verify_gauge_range` gates (both require `role == "measure"`);
    //   - any other recognized (non-numeric) content_type must not be a `measure`, so a stray
    //     `measure` becomes `identifier` (id-family) or `dimension`.
    // `unknown`/`duration` yield no constraint (measure-admissible), so a numeric
    // measure is left untouched.
    match role_from_content_type(base) {
        Some("timestamp") => entry.role = "timestamp".to_string(),
        Some("measure") => entry.role = "measure".to_string(),
        Some(required) if entry.role == "measure" => entry.role = required.to_string(),
        _ => {},
    }

    // issue #4176: `concept` must not contradict a reliable `content_type`. describegpt
    // infers concept independently, so it can emit e.g. `concept: measure.ratio` on a
    // column whose `content_type` (`category`) and `role` (`dimension`) both say
    // categorical. `viz`'s `derive_semantics` prefers concept over role, so the lone
    // dissenting concept silently misroutes (and can drop) the column — charting it
    // WORSE than with no dictionary at all. Reconcile at two granularities:
    //   1. When the content_type pins a deterministic concept (`concept_from_content_type`),
    //      require an EXACT match by default — most mappings are exact (a `city` is `geo.city`, an
    //      `email` is `pii.email`), so any other concept is a real contradiction: `geo.city` tagged
    //      `geo.country` corrupts join identity (both are linkable), and `geo.city` on a `latitude`
    //      column would suppress `Route::MapCoord`. A few content_types map COARSELY to a generic
    //      placeholder that has legitimate more-specific siblings; for those,
    //      `admissible_refinements` lists the EXACT set the LLM may substitute. A namespace-wide
    //      check was too broad — e.g. `company_name` → `org.company` admits `org.agency` (a
    //      government "Agency Name" column has no `agency_name` content_type) but NOT
    //      `org.industry` (a classification, not an org name); `date` admits the `time.*` event
    //      points but not `time.duration` (a span). Any concept outside the admissible set is reset
    //      to the deterministic value.
    //   2. Otherwise, when the content_type still constrains the role, a concept whose namespace
    //      implies a different role is the dissenter → drop to "unknown".
    // `content_type: unknown` pins neither, so a specific concept like `geo.census_tract`
    // on an untyped numeric column is deliberately left to win — that override is why
    // `route_from_concept` exists.
    //
    // Coarse content_types → the exact concepts a model may substitute for the deterministic
    // seed. A content_type absent here is EXACT (only its deterministic concept is admissible).
    fn admissible_refinements(base: &str) -> &'static [&'static str] {
        match base {
            // a date/datetime is a point-in-time event, so any temporal event concept fits,
            // but NOT `time.duration` (a span) or `time.date` vs `time.*` distinctions.
            "date" | "datetime" => &[
                "time.date",
                "time.event_timestamp",
                "time.created_at",
                "time.closed_at",
                "time.updated_at",
                "time.due_at",
            ],
            // a uuid is a key; it may be a surrogate/natural/foreign key (id.surrogate_key is
            // reserved+deterministic and handled upstream, so it is not offered here).
            "uuid" => &["id.uuid", "id.natural_key", "id.foreign_key"],
            // a money amount is a quantity: the generic `measure.amount` is as defensible as the
            // specific `measure.money`, and every money column in a dictionary authored before
            // `measure.money` existed carries the former. Admitting it avoids churning those.
            // `measure.count` and `measure.ratio` are NOT admitted - a currency-denominated
            // column is neither a tally nor a rate.
            "money" => &["measure.money", "measure.amount"],
            // an org-name column may be a company or a (government) agency, never an industry.
            "company_name" => &["org.company", "org.agency"],
            _ => &[],
        }
    }
    if let Some(deterministic) = concept_from_content_type(base) {
        let admissible = admissible_refinements(base);
        let contradicts = if admissible.is_empty() {
            entry.concept != deterministic
        } else {
            !admissible.contains(&entry.concept.as_str())
        };
        if contradicts {
            entry.concept = deterministic.to_string();
        }
    } else if let Some(ct_role) = role_from_content_type(base)
        && let Some(concept_role) = role_from_concept_namespace(&entry.concept)
        && ct_role != concept_role
    {
        entry.concept = "unknown".to_string();
    }
}

/// Verify (and otherwise drop) a proposed `gauge_range`. A KPI gauge is only
/// meaningful, and only non-misleading, when:
///
///   1. the column's qsv `type` is numeric (`Integer`/`Float`) — a gauge scale on a String/Date
///      column is nonsense even if the LLM mis-tagged it `role: measure` and its lexicographic
///      min/max happen to parse as floats, and
///   2. the column's FINALIZED `role` is `measure` (gauges are for quantities you aggregate — not
///      dimensions, identifiers, or timestamps), and
///   3. the column's OBSERVED `[min, max]` lies inside the proposed `[lo, hi]`.
///
/// Requirement 3 is the guardrail against a misleading gauge: `viz` renders the
/// measure's value against this scale, so a range that does not contain the data
/// would draw a needle pinned past the end. The shape (two finite numbers, `lo <
/// hi`) was already validated in `parse_llm_dictionary_response`; this is where the
/// SEMANTIC check happens, because only here are the merged role, the column type,
/// and the observed min/max all known. Anything that fails is reset to `None` — an
/// unverifiable gauge is simply not emitted (byte-identical to a run that never
/// proposed one).
///
/// Must be called AFTER `coerce_role_concept`, so `role` is final.
fn verify_gauge_range(entry: &mut DictionaryEntry) {
    let Some([lo, hi]) = entry.gauge_range else {
        return;
    };
    let keep = if matches!(entry.r#type.as_str(), "Integer" | "Float")
        && entry.role == "measure"
        && let Ok(obs_min) = entry.min.parse::<f64>()
        && let Ok(obs_max) = entry.max.parse::<f64>()
    {
        obs_min.is_finite() && obs_max.is_finite() && obs_min >= lo && obs_max <= hi
    } else {
        false
    };
    if !keep {
        entry.gauge_range = None;
    }
}

/// Verify (and otherwise drop) a proposed `currency`. An ISO-4217 code is only meaningful on a
/// column that actually holds monetary amounts:
///
///   1. the column's qsv `type` is numeric (`Integer`/`Float`) — a currency code on a String column
///      is describing the wrong thing entirely; that column is a `currency_code` DIMENSION (it
///      names a currency), not an amount denominated in one;
///   2. the column's FINALIZED `role` is `measure`; and
///   3. the column reads as money — `concept` is `measure.money` or `measure.amount`, or the
///      `content_type` base is `money`.
///
/// Requirement 3 deliberately admits the generic `measure.amount`, not just the specific
/// `measure.money`. Every money column in a dictionary authored before `measure.money` existed
/// carries `measure.amount`, and hand-adding a `currency` to one of those must work without also
/// re-tagging the concept. The code's SHAPE and register membership were already validated in
/// `parse_llm_dictionary_response`; this is the SEMANTIC check, because only here are the merged
/// role, concept and column type all known. Anything that fails is reset to `None` — an
/// unverifiable currency is simply not emitted.
///
/// Must be called AFTER `coerce_role_concept`, so `role` and `concept` are final.
fn verify_currency(entry: &mut DictionaryEntry) {
    if entry.currency.is_none() {
        return;
    }
    let money_ish = entry.concept == "measure.money"
        || entry.concept == "measure.amount"
        || content_type_base(&entry.content_type) == "money";
    if !(matches!(entry.r#type.as_str(), "Integer" | "Float")
        && entry.role == "measure"
        && money_ish)
    {
        entry.currency = None;
    }
}

/// Verify (and otherwise drop) a proposed `unit`. A UCUM code only describes a column that holds
/// a physical quantity:
///
///   1. the column's qsv `type` is numeric (`Integer`/`Float`) — a unit on a String column is
///      describing the wrong thing; that column NAMES a unit, it is not a quantity in one;
///   2. the column's FINALIZED `role` is `measure`; and
///   3. the column is not MONEY. `x-qsv.currency` is the unit for money (issue #4525's precedence
///      rule), so a money column carrying a physical unit too would hand `viz` two competing
///      suffixes for one number — or, worse, a bare `kg` on an amount of dollars.
///
/// Requirement 3 asks about the column's money IDENTITY, not merely whether a currency code
/// landed. A verified `currency` is one sufficient signal, but not the only one: the prompt
/// explicitly permits omitting a currency that cannot be determined from the data, and an
/// off-register proposal is dropped at parse — so a column can be unambiguously money and still
/// carry no code (roborev 4573). Two positive signals therefore also disqualify a unit:
/// `concept == "measure.money"`, and a `money` content-type base.
///
/// ⚠️ That positive test is deliberately NARROWER than `verify_currency`'s `money_ish`, which also
/// admits the generic `measure.amount`. `measure.amount` is exactly the concept a temperature, a
/// distance and an energy carry — the whole population this annotation exists for — so treating it
/// as money would defeat the feature. For an ambiguous `measure.amount` the only money signal is a
/// VERIFIED currency, which is why the `currency` arm is still read here, and read AFTER
/// `verify_currency` has run: a currency the LLM proposed and verification REJECTED must not
/// suppress a legitimate unit. That ordering is why this is called last of the three.
///
/// Beyond the money question this is NOT concept-gated the way `verify_currency` is: a physical
/// unit is concept-independent by construction, so any non-money numeric measure may carry one.
///
/// ## Why this is propose-then-verify, when `--denominator-unit` is declare-only
///
/// The apparent inconsistency with `parse_denominator_unit`'s "qsv never infers a unit" rule
/// (issue #4394, `viz.rs`) is deliberate, and the discriminator is whether the unit CHANGES
/// NUMBERS. A denominator unit carries a conversion `factor` that multiplies the values, so a
/// wrong token silently rescales a map by 1e6 — that one must be declared and an unknown token is
/// a hard error. This unit only LABELS a number that is already correct, exactly like `currency`,
/// so a wrong token mislabels rather than corrupts and an off-table code is silently dropped.
/// The #4394 rule also governs qsv's own Rust code guessing from a column NAME, which is a
/// different act from an LLM proposing a value that qsv then verifies.
///
/// The CODE was already validated against `UCUM_UNIT_VOCAB` in `parse_llm_dictionary_response`;
/// this is the SEMANTIC check, because only here are the merged role, column type and verified
/// currency all known. Anything that fails is reset to `None`.
///
/// Must be called AFTER `coerce_role_concept` (so `role` is final) and AFTER `verify_currency`
/// (so `currency` is final).
fn verify_unit(entry: &mut DictionaryEntry) {
    if entry.unit.is_none() {
        return;
    }
    // NOT `verify_currency`'s `money_ish`: that admits `measure.amount`, which is the concept a
    // temperature/distance/energy carries. Only unambiguous money identifiers count here, plus a
    // currency that actually verified.
    let is_money = entry.concept == "measure.money"
        || content_type_base(&entry.content_type) == "money"
        || entry.currency.is_some();
    if !(matches!(entry.r#type.as_str(), "Integer" | "Float")
        && entry.role == "measure"
        && !is_money)
    {
        entry.unit = None;
    }
}

/// Verify (and otherwise drop) a proposed `aggregation`. An aggregation verb only describes a
/// column you would actually aggregate:
///
///   1. the column's qsv `type` is numeric (`Integer`/`Float`) — "sum the status codes" is not a
///      statement about the data; and
///   2. the column's FINALIZED `role` is `measure`.
///
/// Deliberately NOT gated on `concept`, unlike `verify_currency`. Non-additivity is not a property
/// of any one concept namespace — a unit price (`measure.money`), a temperature
/// (`measure.amount`), a rating and a duration are all intensive — so requiring a money-ish
/// concept here would defeat the entire point of having a concept-independent signal.
///
/// The TOKEN was already validated against `AGG_VOCAB` in `parse_llm_dictionary_response`; this is
/// the SEMANTIC check, because only here are the merged role and column type both known. Anything
/// that fails is reset to `None` — an unverifiable aggregation is simply not emitted.
///
/// Must be called AFTER `coerce_role_concept`, so `role` is final.
fn verify_aggregation(entry: &mut DictionaryEntry) {
    if entry.aggregation.is_none() {
        return;
    }
    if !(matches!(entry.r#type.as_str(), "Integer" | "Float") && entry.role == "measure") {
        entry.aggregation = None;
    }
}

/// Verify (and otherwise drop) a proposed `geo_level` (issue #4571). The annotation names the
/// geography a numeric measure's VALUES are defined at — `geo.state` on a `state_pop` column — so
/// it only describes a column that holds a per-region quantity:
///
///   1. the column's qsv `type` is numeric (`Integer`/`Float`) — a level on a String column is
///      describing the wrong thing; that column NAMES a geography, it is not a quantity measured
///      over one, and its own `concept` already says so; and
///   2. the column's FINALIZED `role` is `measure`.
///
/// This is a POSITIVE ladder, and must stay one. The tempting formulation — "keep it unless the
/// column is obviously not geographic" — requires nothing at all, so an `x-qsv` carrying only a
/// `geo_level` would sail through. That is exactly how `xq_unit` v1 shipped a `(kg)` under a
/// category panel (roborev 4586): it inverted a positive requirement into a negative one and
/// inherited permissive arms that were only safe because the requirement they rested on was
/// positive.
///
/// Deliberately NOT gated on `concept == "measure.population"`, though that is the only concept
/// `verify_denominators` derives a hint from today. A land-area column is the other denominator
/// this family wants and it is blocked on a unit source, not on a level (issue #4525); gating to
/// population here would mean revisiting this function rather than just unblocking that one.
/// Nothing is emitted for a level `verify_denominators` does not select, so a level on a measure
/// that never becomes a denominator costs an unused field, not a wrong sidecar.
///
/// The TOKEN was already validated against `DENOMINATOR_REGION_CONCEPTS` in
/// `parse_llm_dictionary_response`; this is the SEMANTIC check, because only here is the merged
/// role known. Anything that fails is reset to `None`.
///
/// Must be called AFTER `coerce_role_concept`, so `role` is final.
fn verify_geo_level(entry: &mut DictionaryEntry) {
    if entry.geo_level.is_none() {
        return;
    }
    if !(matches!(entry.r#type.as_str(), "Integer" | "Float") && entry.role == "measure") {
        entry.geo_level = None;
    }
}

/// describegpt concepts naming a REGION a denominator can hang on — the dictionary-side mirror of
/// `viz`'s `REGION_CODE_LEAVES`, plus `geo.city` (which `viz smart` unions in as a GEOCODABLE
/// candidate). An explicit list rather than a `geo.` prefix test, because most `geo.*` concepts are
/// not regions at all: a latitude, a coordinate pair or a street address keys no polygon and can
/// carry no per-region denominator.
///
/// Deliberately errs toward hinting MORE columns than will chart. `viz` resolves the hint only for
/// the candidate that actually wins its region contest, and reports a problem only for that winner
/// ("a hint on a column that never charts is not the user's problem" — `viz.rs`), so a hint on a
/// losing candidate costs nothing while a missing one costs the rate map.
const DENOMINATOR_REGION_CONCEPTS: &[&str] = &[
    "geo.zip_code",
    // added with the concept in issue #4524: a ZCTA is a region a per-region denominator hangs
    // on exactly as a mailing-ZIP-keyed one is, and splitting the concept must not cost a
    // tabulation-code column its hint.
    "geo.zcta",
    "geo.census_tract",
    "geo.county",
    "geo.county_fips",
    "geo.state",
    "geo.state_fips",
    "geo.country",
    // both added with the `geo.place_fips` / `geo.country_code` concepts (issue #4524). A place is
    // a boundary region a per-region denominator hangs on exactly as a county is, and splitting
    // the country concept must not cost a code-form country column its hint. Consistent with this
    // list's stated bias toward hinting MORE columns than will chart.
    "geo.country_code",
    "geo.place_fips",
    "geo.city",
];

/// Derive the per-field `denominator` hint for the dictionary as a WHOLE (issue #4394), so a
/// dataset that already carries its own population column gets a PER-CAPITA rate map beside its
/// raw count map without the user hand-authoring the sidecar — or paying for a
/// `--denominator census` network fetch for a number the file already holds.
///
/// Structurally unlike its `verify_*` siblings, and deliberately so. `verify_gauge_range`,
/// `verify_currency` and `verify_aggregation` each take one `&mut DictionaryEntry` and run INSIDE
/// the per-entry loop, because everything they judge is a property of that one column. A
/// denominator is a statement about a PAIR of columns, so it cannot be decided there: while
/// `entries[0]` is being finalized, `entries[5]`'s concept has not been coerced yet. Hence a
/// second pass over the finished vec, and hence this function is the field's SOLE writer — it
/// clears before it derives, so the result depends only on this dictionary's finalized concepts
/// and never on whatever a cached or round-tripped entry carried in.
///
/// The LLM proposes nothing here. Its entire contribution is tagging one column
/// `measure.population`; every rule below is checked against the stats cache, with no data pass:
///
///   1. EXACTLY ONE verified `measure.population` column, or nothing at all. Two population-shaped
///      columns make the divisor a guess, and a wrong denominator draws a confident, wrong rate map
///      — the same "ambiguity is a refusal, not a best guess" discipline the county-name resolver
///      settled on (issue #4417).
///   2. numeric, `role == "measure"`, and observed `min >= 0` — a population cannot be negative.
///   3. of the region columns that could hold the candidate constantly (cardinality >= the
///      candidate's — a denominator is CONSTANT within a region, so it cannot take MORE distinct
///      values than the region key it hangs on), only the NEAREST ENCLOSING ones are hinted: those
///      at the SMALLEST such cardinality.
///
/// Rule 3's second half is the difference between a rate map and a confidently wrong one. A bare
/// `cardinality >= candidate` test admits every COARSER geography in the dataset: a `county_fips`
/// column (3143 values) beside a per-STATE population (50) passes it, and the resulting map
/// divides county counts by state populations. Taking only the smallest qualifying cardinality
/// sends that hint to the `state` column instead, where it is correct. The `>=` half still earns
/// its keep by tolerating TIES — a per-county population with a few duplicate values has slightly
/// fewer distinct values than there are counties, and an equality test would refuse the very
/// dataset this feature exists for.
///
/// The emitted hint also carries the candidate's `geo_level` as `denominator_geo_level`, whenever
/// the model supplied one (issue #4571). PROVENANCE, since nothing else records it: that level is
/// copied verbatim from the DENOMINATOR column's own `geo_level`, which is verified but never
/// itself emitted — so a sidecar reading `"level": "geo.county"` reports what the model said about
/// the column named in `"column"`, not anything this function inferred.
///
/// KNOWN HOLE, and it is still a hole HERE: this closes the case where the coarser region column
/// is PRESENT, not the case where it is absent. A county extract that joined in state population
/// for normalization but carries no `state` column (the state code being the first two digits of
/// the county FIPS) still gets the hint on `county_fips`. NO count expresses the difference —
/// not cardinality, and not a data pass either. The hint is only usable when the denominator is
/// CONSTANT within each region, and under constancy the number of distinct (region, denominator)
/// PAIRS is exactly the number of REGIONS, in the correct case and the coarse one alike: measured,
/// the legitimate `district_requests` fixture is 6 regions / 6 pairs and the #4526
/// coarse-geography repro is 4 regions / 4 pairs. Granularity is semantic information, and it is
/// absent from the data precisely when the coarser column is. This function is the best answer
/// available without that information, not a sound one.
///
/// What closes it downstream is the DECLARED level, not a count. A `geo.state` on the denominator
/// column, checked against the region column's own concept, catches exactly the case no count can
/// — and `viz` now makes that check (issue #4526, consuming the level #4571 emits): when
/// both sides resolve to a known areal unit and DISAGREE, the rate panel is refused outright;
/// when the level is undeclared or does not resolve, the panel still charts and says so in its
/// subtitle. So the hint this function emits on `county_fips` is still wrong in that scenario, but
/// it no longer draws a confident wrong map whenever the model supplied a level.
///
/// ⛔ Do NOT "finish" this with a fourth count-derived rule. The one that looks most promising —
/// a distinct-values / regions RATIO over `viz`'s `denom_by_cand` — was investigated on #4526 and
/// disproved with MEASURED data: a legitimate per-city denominator scores 0.227 while this bug
/// scores 0.500, so the classes are INVERTED and no threshold separates them. Three count-derived
/// rules have now been tried on this problem family and every one was reviewed as a defect.
///
/// `measure.area` is NOT wired in. An area denominator is only readable once its unit is known
/// (`x-qsv.denominator.unit`) and nothing in the dictionary supplies one yet, so an emitted area
/// hint would divide by raw m2 and name the result after the column. It becomes emittable when a
/// per-field unit annotation lands (issue #4525).
///
/// What `viz` DOES re-check at the consumption site is that the named column exists, is numeric,
/// is constant within each region, and — since #4526 — that a declared `level` names the same
/// geography as the region column, degrading to a skip note rather than taking the Data Schematic
/// down. Note that a denominator from a COARSER geography passes the constant-within-region test
/// honestly (a state population really is constant within each of its counties), which is why the
/// declared level, and not that test, is what catches it.
fn verify_denominators(entries: &mut [DictionaryEntry]) {
    for entry in entries.iter_mut() {
        entry.denominator = None;
        // Cleared with `denominator`, always: a region carrying a level for a hint it no longer
        // has would describe the geography of nothing.
        entry.denominator_geo_level = None;
    }

    // The candidate's own `geo_level` rides along, because the write loop below needs it and the
    // entry itself does not survive selection (issue #4571).
    let mut candidate: Option<(String, u64, Option<String>)> = None;
    for entry in entries.iter() {
        if entry.concept != "measure.population"
            || !matches!(entry.r#type.as_str(), "Integer" | "Float")
            || entry.role != "measure"
        {
            continue;
        }
        // `min` is the OBSERVED minimum from the stats cache, so this costs no data pass.
        if !entry
            .min
            .parse::<f64>()
            .is_ok_and(|m| m.is_finite() && m >= 0.0)
        {
            continue;
        }
        // `viz` resolves the hint by EXACT match against the stats field name
        // (`stats.iter().position(|s| s.field == name)`) after trimming the JSON string, so a name
        // carrying surrounding whitespace would emit a hint that can never resolve.
        if entry.name.is_empty() || entry.name.trim() != entry.name {
            continue;
        }
        if candidate.is_some() {
            // ambiguous: the clearing pass above already left every entry without a hint
            return;
        }
        candidate = Some((
            entry.name.clone(),
            entry.cardinality,
            entry.geo_level.clone(),
        ));
    }
    let Some((denom_name, denom_cardinality, denom_geo_level)) = candidate else {
        return;
    };

    // The NEAREST ENCLOSING region: the smallest region cardinality that can still hold the
    // denominator constant. Anything coarser is a different geography (see the doc comment).
    let Some(target_cardinality) = entries
        .iter()
        .filter(|e| {
            DENOMINATOR_REGION_CONCEPTS.contains(&e.concept.as_str())
                && e.name != denom_name
                && e.cardinality >= denom_cardinality
        })
        .map(|e| e.cardinality)
        .min()
    else {
        return;
    };

    for entry in entries.iter_mut() {
        // Membership in the filter above, restated: `!= target_cardinality` already implies the
        // `>= denom_cardinality` test, since `target_cardinality` is the minimum over that set.
        if !DENOMINATOR_REGION_CONCEPTS.contains(&entry.concept.as_str())
            || entry.name == denom_name
            || entry.cardinality != target_cardinality
        {
            continue;
        }
        entry.denominator = Some(denom_name.clone());
        // Copied from the candidate, never re-derived: the level is a property of the DENOMINATOR
        // column, and this region column is only borrowing it to state what its rate would be per.
        entry.denominator_geo_level = denom_geo_level.clone();
    }
}

/// Two-pass-aware merge: seed `code_entries` with the BASELINE LLM Label / Description /
/// Content Type (from the first pass) and then overlay the REFINE pass's LLM fields on top.
/// If the refine pass omits a field, the baseline Label / Description / Content Type are
/// preserved — this is the critical correctness invariant for `--two-pass`. Without it, a
/// refine response that returns a subset of fields would silently wipe the first-pass
/// human-friendly fields back to code-derived defaults.
///
/// The `content_type` merge contract from `combine_dictionary_entries` is preserved via
/// `merge_content_type`, applied once per pass. The baseline pass may only fill an empty
/// slot (`allow_override = false`); the refine pass may additionally upgrade an existing
/// non-`unique_id`, non-date token (`allow_override = true`). Neither pass can override the
/// deterministic `"unique_id"` stamp, reclassify a `date`/`datetime` column, or introduce a
/// `date`/`datetime` token onto a non-date column — only the strftime `:<fmt>` suffix may
/// be added or corrected on an already-date-typed column.
pub(super) fn combine_dictionary_entries_with_baseline(
    mut code_entries: Vec<DictionaryEntry>,
    baseline_llm_fields: &HashMap<String, LlmDictField>,
    refine_llm_fields: &HashMap<String, LlmDictField>,
    infer_content_type: bool,
) -> Vec<DictionaryEntry> {
    for entry in &mut code_entries {
        // Stage 1: apply baseline (first-pass) LLM values, mirroring
        // `combine_dictionary_entries`'s behavior for the single-pass case.
        if let Some(baseline) = baseline_llm_fields.get(&entry.name) {
            entry.label = baseline.label.clone();
            entry.description = baseline.description.clone();
            entry.content_type =
                merge_content_type(&entry.content_type, &baseline.content_type, false);
            entry.concept = merge_concept(&entry.concept, &baseline.concept, false);
            entry.role = merge_role(&entry.role, &baseline.role, false);
            entry.gauge_range = baseline.gauge_range;
            entry.currency = baseline.currency.clone();
            entry.unit = baseline.unit.clone();
            entry.aggregation = baseline.aggregation.clone();
            entry.geo_level = baseline.geo_level.clone();
        }
        // Stage 2: overlay refine-pass LLM values where present. Omitted fields keep their
        // baseline values from stage 1 — this is the whole point of the baseline merge.
        if let Some(refine) = refine_llm_fields.get(&entry.name) {
            if !refine.label.is_empty() {
                entry.label = refine.label.clone();
            }
            if !refine.description.is_empty() {
                entry.description = refine.description.clone();
            }
            entry.content_type =
                merge_content_type(&entry.content_type, &refine.content_type, true);
            entry.concept = merge_concept(&entry.concept, &refine.concept, true);
            entry.role = merge_role(&entry.role, &refine.role, true);
            // A refine pass that re-proposes a gauge scale overrides the baseline; one
            // that omits it keeps the baseline value (mirrors the label/description rule).
            if refine.gauge_range.is_some() {
                entry.gauge_range = refine.gauge_range;
            }
            // Same rule for the currency. The refine prompt never ASKS for one (currency is a
            // first-pass concern), so in practice this only ever carries the baseline forward
            // — but a custom --prompt-file can supply one, and an unconditional assignment
            // here would silently wipe a verified baseline currency on every --two-pass run.
            if refine.currency.is_some() {
                entry.currency = refine.currency.clone();
            }
            // Same rule for the unit, and for the same reason: the refine prompt never ASKS for
            // one, so `None` here means "not restated", NOT "retracted". An unconditional
            // assignment would wipe a verified baseline unit on every --two-pass run.
            if refine.unit.is_some() {
                entry.unit = refine.unit.clone();
            }
            // Same rule again for the aggregation: overlay only when the refine pass actually
            // proposed one, so an omitted field never wipes a verified baseline value.
            if refine.aggregation.is_some() {
                entry.aggregation = refine.aggregation.clone();
            }
            // Same rule again for the geo level: the refine prompt never ASKS for one, so `None`
            // here means "not restated", NOT "retracted". An unconditional assignment would wipe
            // a verified baseline level on every --two-pass run, and with it the
            // `x-qsv.denominator.level` that `verify_denominators` copies from it.
            if refine.geo_level.is_some() {
                entry.geo_level = refine.geo_level.clone();
            }
        }
        // Stage 3: same final "unknown"/fallback coercion as `combine_dictionary_entries` so
        // the two-pass output matches single-pass invariants.
        if infer_content_type {
            if entry.content_type.is_empty() {
                entry.content_type = "unknown".to_string();
            }
            coerce_role_concept(entry);
            verify_gauge_range(entry);
            verify_currency(entry);
            verify_unit(entry);
            verify_aggregation(entry);
            verify_geo_level(entry);
        }
    }
    // Same second pass as the single-pass path, for the same reason: the denominator depends on
    // the finalized concepts of OTHER columns. Recomputed from scratch here rather than carried
    // through the merge, so it needs no refine-merge rule of its own (issue #4394).
    if infer_content_type {
        verify_denominators(&mut code_entries);
    }
    code_entries
}

/// True if `sample` parses cleanly with the chrono strftime `fmt`. For
/// `datetime`, an offset-naive parse is tried first, then an offset-aware one
/// (`%z` / `%:z` formats are rejected by `NaiveDateTime`).
fn sample_parses_with_format(sample: &str, fmt: &str, is_datetime: bool) -> bool {
    use chrono::{DateTime, NaiveDate, NaiveDateTime};
    if is_datetime {
        NaiveDateTime::parse_from_str(sample, fmt).is_ok()
            || DateTime::parse_from_str(sample, fmt).is_ok()
    } else {
        NaiveDate::parse_from_str(sample, fmt).is_ok()
    }
}

/// Group usable raw frequency values by field name — every value except the
/// rank-0 rows (the "Other" bucket and the `<ALL_UNIQUE>` / `<HIGH_CARDINALITY>`
/// sentinels, all of which `frequency` stamps with rank `0.0`) and the emitted
/// null row.
///
/// The all-unique sentinel is excluded STRUCTURALLY, by its rank, never by matching
/// its literal text: `frequency --all-unique-text` is configurable, so a text match
/// would both miss a customized sentinel and — the reason this matters — wrongly drop
/// a real datum that merely contains the default `<ALL_UNIQUE>` string, silently
/// removing it from the observed-value set that `classify_null_values` confirms
/// against. (Contrast `generate_code_based_dictionary`, where a text check legitimately
/// disambiguates *between* two different rank-0 rows.)
///
/// The null row is identified by BOTH signals `frequency` guarantees for it,
/// never by either one alone:
///   * its `value` equals the configured `--null-text` (`null_text`, default `(NULL)`), and
///   * its `count` equals the column's null count (carried on `DictionaryEntry.null_count`).
///
/// Value alone is too broad — `frequency`'s null text is configurable, and a
/// real datum that merely reads as the null label would be dropped. Count
/// alone is also too broad — a real value that merely shares the column's null
/// count would be dropped, which can keep a bad date suffix or wrongly
/// downgrade a `datetime` column. Requiring both confines the exclusion to the
/// genuine null sentinel, even when `frequency --pct-nulls` gives that row a
/// real (non-zero) rank that a rank check alone would let through.
///
/// Borrows the sample strings from `frequency_records`.
fn usable_samples_by_field<'a>(
    frequency_records: &'a [FrequencyRecord],
    entries: &[DictionaryEntry],
    null_text: &str,
) -> HashMap<&'a str, Vec<&'a str>> {
    let null_count_by_field: HashMap<&str, u64> = entries
        .iter()
        .filter(|e| e.null_count > 0)
        .map(|e| (e.name.as_str(), e.null_count))
        .collect();

    let mut samples_by_field: HashMap<&str, Vec<&str>> = HashMap::new();
    for rec in frequency_records {
        if rec.rank == 0.0 {
            continue;
        }
        // the emitted null row: `frequency` writes it with `--null-text` as
        // its value AND a count equal to the column's null count
        if rec.value == null_text && null_count_by_field.get(rec.field.as_str()) == Some(&rec.count)
        {
            continue;
        }
        samples_by_field
            .entry(rec.field.as_str())
            .or_default()
            .push(rec.value.as_str());
    }
    samples_by_field
}

/// Semantically validate the LLM-inferred strftime `:<fmt>` suffix on every
/// `date`/`datetime` entry against the real on-disk sample values.
///
/// `normalize_datetime_token` only checks the suffix is *syntactically* valid
/// chrono strftime; a well-formed format can still mismatch the data (the LLM
/// guesses `%m/%d/%Y` for `%d/%m/%Y` data). For each date/datetime entry that
/// carries a suffix, this attempts to parse EVERY usable raw value from the
/// frequency records — skipping the rank-0 "Other" bucket and the
/// `<ALL_UNIQUE>` sentinel — with the inferred format. An ambiguous format can
/// parse an early sample (`01/02/2020`) yet be disproven by a later one
/// (`13/02/2020`), so all samples must parse; if any fails, the suffix is
/// stripped back to the bare token.
///
/// Entries with no usable sample (an `ALL_UNIQUE` date column, or one whose only
/// frequency row is the "Other" bucket) keep their suffix unchanged — there is
/// nothing to validate them against.
pub(super) fn validate_date_formats(
    entries: &mut [DictionaryEntry],
    frequency_records: &[FrequencyRecord],
    null_text: &str,
) {
    let samples_by_field = usable_samples_by_field(frequency_records, entries, null_text);

    for entry in entries {
        let base = content_type_base(&entry.content_type);
        if base != "date" && base != "datetime" {
            continue;
        }
        let Some(fmt) = entry
            .content_type
            .strip_prefix("datetime:")
            .or_else(|| entry.content_type.strip_prefix("date:"))
        else {
            continue; // bare token, nothing to validate
        };
        let Some(samples) = samples_by_field.get(entry.name.as_str()) else {
            continue; // no usable sample (e.g. ALL_UNIQUE) - accept as-is
        };
        // Every usable sample must parse: an ambiguous format can match the
        // first sample yet be disproven by a later one. If any fails, the
        // inferred format is wrong for this column - strip back to bare token.
        if !samples
            .iter()
            .all(|s| sample_parses_with_format(s, fmt, base == "datetime"))
        {
            entry.content_type = base.to_string();
        }
    }
}

/// Produce the date-only portion of a chrono strftime format by truncating at
/// the first time-related specifier (`%H`, `%I`, `%M`, `%S`, `%p`, `%z`, …).
///
/// Used when an all-midnight `datetime` column is reclassified as `date`: the
/// on-disk format `%m/%d/%Y %I:%M:%S %p` becomes the date-only `%m/%d/%Y`.
///
/// Returns `None` when there is no clean date-only prefix — a datetime-compound
/// specifier (`%c`, `%+`, `%s`) or a time-first layout — so the caller falls
/// back to a bare `date` token.
fn strip_time_from_format(fmt: &str) -> Option<String> {
    let bytes = fmt.as_bytes();
    let mut i = 0;
    let mut cut: Option<usize> = None;
    while i < bytes.len() {
        if bytes[i] != b'%' {
            i += 1;
            continue;
        }
        let pct = i;
        i += 1; // past '%'
        if i >= bytes.len() {
            break;
        }
        if bytes[i] == b'%' {
            i += 1; // literal "%%"
            continue;
        }
        // skip modifier chars (`-_0.:#` and digits) to reach the specifier letter
        while i < bytes.len() && matches!(bytes[i], b'-' | b'_' | b'0'..=b'9' | b'.' | b':' | b'#')
        {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let letter = bytes[i] as char;
        i += 1;
        match letter {
            // datetime-compound: no clean date-only prefix
            'c' | '+' | 's' => return None,
            // time-related specifier: the date part ends at this `%`
            'H' | 'k' | 'I' | 'l' | 'P' | 'p' | 'M' | 'S' | 'f' | 'R' | 'T' | 'X' | 'r' | 'Z'
            | 'z' => {
                cut = Some(pct);
                break;
            },
            // date specifier (or a harmless literal like `%n`/`%t`) — keep scanning
            _ => {},
        }
    }
    let date_part = cut.map_or(fmt, |c| &fmt[..c]);
    // trim the trailing date/time separator literal (whitespace, the ISO `T`,
    // or punctuation like `-` `/` `.` `:` `,` `_`) so a format such as
    // `%Y-%m-%d-%H:%M:%S` yields `%Y-%m-%d`, not `%Y-%m-%d-`
    let trimmed = date_part.trim_end_matches(|c: char| {
        c.is_whitespace() || matches!(c, 'T' | '-' | '/' | '.' | ':' | ',' | '_')
    });
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// `Some(true)` if `sample` parses with the chrono strftime `fmt` AND its
/// time-of-day is exactly midnight; `Some(false)` if it parses with a
/// non-midnight time; `None` if it does not parse at all (so the caller can
/// ignore it rather than treat it as evidence either way).
fn sample_time_at_midnight(sample: &str, fmt: &str) -> Option<bool> {
    use chrono::{DateTime, NaiveDateTime, Timelike};
    let time = NaiveDateTime::parse_from_str(sample, fmt)
        .map(|dt| dt.time())
        .or_else(|_| DateTime::parse_from_str(sample, fmt).map(|dt| dt.time()))
        .ok()?;
    Some(time.num_seconds_from_midnight() == 0 && time.nanosecond() == 0)
}

/// Reclassify a `datetime` column as `date` when every usable frequency sample
/// parses with the inferred format AND falls exactly on midnight — i.e. the
/// column holds dates stored with a zero time-of-day. `qsv stats` types a
/// column `DateTime` whenever ANY value has a non-midnight time, which
/// over-reports columns whose dominant pattern (per the frequency
/// distribution) is plainly a date.
///
/// Runs after `validate_date_formats`, so a surviving `datetime:<fmt>` suffix
/// is already format-validated. On downgrade the time specifiers are stripped
/// from `<fmt>` via `strip_time_from_format`, yielding `date:<date-fmt>` (or a
/// bare `date` when the format has no clean date-only prefix).
///
/// Bare `datetime` (no inferred format) is left unchanged — there is no format
/// to test the samples against. A sample that does NOT parse with the format
/// blocks the downgrade (the column stays `datetime`): a non-parsing real
/// value could carry a non-midnight time, so ignoring it would risk a wrong
/// downgrade. The emitted null row never reaches here — `usable_samples_by_field`
/// excludes it by `--null-text` value plus null count, even when
/// `frequency --pct-nulls` gives it a real rank.
pub(super) fn downgrade_all_midnight_datetime_columns(
    entries: &mut [DictionaryEntry],
    frequency_records: &[FrequencyRecord],
    null_text: &str,
) {
    let samples_by_field = usable_samples_by_field(frequency_records, entries, null_text);

    for entry in entries {
        let Some(fmt) = entry.content_type.strip_prefix("datetime:") else {
            continue; // bare `datetime`, or not a datetime column
        };
        let Some(samples) = samples_by_field.get(entry.name.as_str()) else {
            continue; // no usable sample to judge by
        };
        // EVERY usable sample must parse with the format: collecting into an
        // `Option<Vec<_>>` yields `None` if any sample fails to parse, which
        // keeps the column `datetime` rather than silently dropping a value
        // that might carry a non-midnight time.
        let Some(midnight_flags) = samples
            .iter()
            .map(|s| sample_time_at_midnight(s, fmt))
            .collect::<Option<Vec<bool>>>()
        else {
            continue;
        };
        if !midnight_flags.is_empty() && midnight_flags.iter().all(|&midnight| midnight) {
            entry.content_type = strip_time_from_format(fmt)
                .map_or_else(|| "date".to_string(), |date_fmt| format!("date:{date_fmt}"));
        }
    }
}

/// Extract the `{field_name: {label, description[, content_type]}}` map from the
/// LLM's JSON response, restricted to the given `field_names`. When
/// `infer_content_type` is set, `content_type` is validated against
/// `CONTENT_TYPE_VOCAB`; a missing, empty, or out-of-vocabulary value is left empty
/// here — `combine_dictionary_entries` is the single point that coerces any
/// still-empty `content_type` to `"unknown"`. When the flag is unset, `content_type`
/// is always empty.
///
/// Most tokens are lowercased before the vocab lookup, but `date`/`datetime` are
/// matched case-preserving via `normalize_datetime_token` because their optional
/// `:<fmt>` chrono strftime suffix is case-sensitive.
///
/// `unique_id` is in the vocab but is REJECTED from LLM input here: it is set
/// deterministically based on the `<ALL_UNIQUE>` frequency sentinel and the LLM
/// has no way to verify that condition, so accepting it would let non-ALL_UNIQUE
/// fields be misclassified.
pub(super) fn parse_llm_dictionary_response_quiet(
    llm_response: &str,
    field_names: &[String],
    infer_content_type: bool,
) -> CliResult<HashMap<String, LlmDictField>> {
    let json_value = extract_json_from_output(llm_response)?;

    let mut result = HashMap::new();

    if let Some(obj) = json_value.as_object() {
        for field_name in field_names {
            if let Some(field_obj) = obj.get(field_name)
                && let Some(field_map) = field_obj.as_object()
            {
                let label = field_map
                    .get("label")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();

                let description = field_map
                    .get("description")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();

                let content_type = if infer_content_type {
                    // `CONTENT_TYPE_VOCAB` is all lowercase and LLMs don't reliably echo
                    // casing (e.g. "Email", "First_Name"), so most tokens are case-folded
                    // before the vocab lookup. A missing, empty, or out-of-vocabulary value
                    // is left empty here; `combine_dictionary_entries` coerces any
                    // still-empty content_type to "unknown" when the flag is set.
                    //
                    // `date`/`datetime` are handled FIRST and case-preserving: they may
                    // carry a `:<fmt>` chrono strftime suffix (e.g. "datetime:%m/%d/%Y
                    // %I:%M:%S %p") whose specifiers are case-sensitive (%m vs %M, %p), so
                    // `normalize_datetime_token` lowercases only the token prefix.
                    //
                    // `duration` is special: the LLM may append an upper-bound suffix (e.g.
                    // "duration:3600") that isn't in `CONTENT_TYPE_VOCAB` literally, so
                    // route it through `normalize_duration_token`.
                    //
                    // `unique_id` is REJECTED here even though it is in the vocab: it is set
                    // deterministically by `generate_code_based_dictionary` based on the
                    // `<ALL_UNIQUE>` frequency sentinel (`cardinality == rowcount`), and the
                    // LLM has no way to verify that condition. Accepting it from LLM output
                    // would let non-ALL_UNIQUE fields be misclassified as `unique_id`,
                    // breaking the deterministic-only contract documented on
                    // `CONTENT_TYPE_VOCAB`.
                    let raw_trimmed = field_map
                        .get("content_type")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim();
                    if let Some(normalized) = normalize_datetime_token(raw_trimmed) {
                        normalized
                    } else {
                        let raw = raw_trimmed.to_ascii_lowercase();
                        if let Some(normalized) = normalize_duration_token(&raw) {
                            normalized
                        } else if raw == "unique_id" {
                            String::new()
                        } else if CONTENT_TYPE_VOCAB.contains(&raw.as_str()) {
                            raw
                        } else {
                            String::new()
                        }
                    }
                } else {
                    String::new()
                };

                // `concept` and `role` ride the same `infer_content_type` gate as
                // `content_type`. `concept` is validated against `CONCEPT_VOCAB`
                // (case-folded); `id.surrogate_key` is deterministic and refused
                // from LLM input, mirroring the `unique_id` content_type rejection.
                // `role` is validated against `ROLE_VOCAB`. Out-of-vocab / missing
                // values are left empty; `combine_dictionary_entries` applies the
                // deterministic seed and the final fallback.
                let (concept, role) = if infer_content_type {
                    let concept_raw = field_map
                        .get("concept")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_ascii_lowercase();
                    let concept = if concept_raw == "id.surrogate_key"
                        || !CONCEPT_VOCAB.contains(&concept_raw.as_str())
                    {
                        String::new()
                    } else {
                        concept_raw
                    };
                    let role_raw = field_map
                        .get("role")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_ascii_lowercase();
                    let role = if ROLE_VOCAB.contains(&role_raw.as_str()) {
                        role_raw
                    } else {
                        String::new()
                    };
                    (concept, role)
                } else {
                    (String::new(), String::new())
                };

                // Parsed unconditionally rather than behind a flag: when the dictionary
                // prompt never asks for null sentinels the key is simply absent and this
                // yields an empty vec, so no gate is needed here. Gating lives at the
                // prompt (what we ask) and at emit (`build_x_qsv` only writes non-empty
                // lists), which keeps a no-flag dictionary byte-identical while still
                // honoring a custom --prompt-file that elects to supply them.
                //
                // Only JSON strings are accepted; a stray number/object/null in the array
                // is skipped rather than stringified, so `-999` must arrive as "-999".
                let null_values = field_map
                    .get("null_values")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_str())
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(ToString::to_string)
                            .collect()
                    })
                    .unwrap_or_default();

                // `gauge_range` rides the same `infer_content_type` gate as role/concept
                // (a gauge only makes sense once the field is classed as a measure). We
                // accept only a well-formed `[min, max]` array of two FINITE numbers with
                // `min < max`; anything else (missing key, wrong arity, NaN/inf, min>=max)
                // yields `None`. This is purely SHAPE validation — whether the range is
                // appropriate (role == measure, observed data lies inside it) is decided
                // later in `combine_dictionary_entries`, the only place that sees the
                // finalized role and the column's observed min/max.
                let gauge_range = if infer_content_type {
                    field_map
                        .get("gauge_range")
                        .and_then(|v| v.as_array())
                        .and_then(|a| match a.as_slice() {
                            [lo, hi] => Some((lo.as_f64()?, hi.as_f64()?)),
                            _ => None,
                        })
                        .filter(|(lo, hi)| lo.is_finite() && hi.is_finite() && lo < hi)
                        .map(|(lo, hi)| [lo, hi])
                } else {
                    None
                };

                // `currency` rides the same `infer_content_type` gate. SHAPE + REGISTER
                // validation only: trim, uppercase, require exactly three ASCII letters, and
                // require the code to name a real ISO-4217 currency. The cheap length/case
                // pre-filter keeps the failure mode legible — a symbol ("$"), a name
                // ("dollars") or a two-letter country code never reaches the register lookup.
                // Whether the FIELD is money is decided later by `verify_currency`, the only
                // place that sees the finalized role and concept.
                let currency = if infer_content_type {
                    field_map
                        .get("currency")
                        .and_then(|v| v.as_str())
                        .map(|s| s.trim().to_ascii_uppercase())
                        .filter(|c| c.len() == 3 && c.bytes().all(|b| b.is_ascii_uppercase()))
                        .filter(|c| iso_currency::Currency::from_code(c).is_some())
                } else {
                    None
                };

                // `unit` rides the same `infer_content_type` gate. VOCAB validation only: trim,
                // then require a `UCUM_UNIT_VOCAB` code. Trimmed but NOT case-folded, unlike the
                // two arms above — UCUM is case-sensitive (`m` metre vs the `M` mega prefix), so
                // folding would accept `CEL`/`KM` as valid codes when they are not. Whether the
                // FIELD is a non-money numeric measure is decided later by `verify_unit`, the only
                // place that sees the finalized role and the VERIFIED currency.
                let unit = if infer_content_type {
                    field_map
                        .get("unit")
                        .and_then(|v| v.as_str())
                        .map(str::trim)
                        .filter(|u| is_ucum_unit(u))
                        .map(ToString::to_string)
                } else {
                    None
                };

                // `aggregation` rides the same `infer_content_type` gate. VOCAB validation only:
                // trim, lower-case, require an `AGG_VOCAB` token. Whether the FIELD is an
                // aggregatable numeric measure is decided later by `verify_aggregation`, the only
                // place that sees the finalized role.
                let aggregation = if infer_content_type {
                    field_map
                        .get("aggregation")
                        .and_then(|v| v.as_str())
                        // ASCII-only fold is correct BY CONSTRUCTION here, unlike the column-name
                        // tokenizer: `AGG_VOCAB` is a closed set of ASCII tokens, so there is no
                        // accented form to preserve.
                        .map(|s| s.trim().to_ascii_lowercase())
                        .filter(|a| AGG_VOCAB.contains(&a.as_str()))
                } else {
                    None
                };

                // `geo_level` rides the same `infer_content_type` gate. VOCAB validation only:
                // trim, then require a `DENOMINATOR_REGION_CONCEPTS` token — the areal units a
                // per-region denominator can hang on, which is why `geo.latitude`,
                // `geo.street_address`, `geo.timezone` and `geo.geonames_id` are absent from it.
                // Trimmed AND ASCII-lower-cased, mirroring the `concept` arm above, which folds
                // before testing `CONCEPT_VOCAB`. These are the SAME tokens, so `GEO.STATE` has
                // to resolve here exactly as it does there; an earlier version of this comment
                // claimed folding would accept spellings `concept` rejects, which was simply
                // wrong. ASCII-only folding is correct BY CONSTRUCTION — the list is a closed set
                // of ASCII tokens with no case-distinct members — the same reasoning as
                // `AGG_VOCAB` above, and the OPPOSITE of `unit`, whose UCUM codes are
                // case-SENSITIVE by the standard (`m` metre vs the `M` mega prefix).
                //
                // That list is an ACCEPTANCE list, not a prompt input, which is why — unlike
                // `CONCEPT_VOCAB` and `UCUM_UNIT_VOCAB` — it does NOT join `vocab_fingerprint`.
                // The fingerprint exists because an INJECTED vocabulary changes what the model is
                // asked, so a warm cache would replay an answer produced under a different
                // question. Nothing here reaches the prompt: the instruction points the model at
                // the already-injected concept list. Re-parsing a cached completion under an
                // edited acceptance list re-decides membership from the stored response text,
                // which is correct in both directions — a widened list newly accepts a token it
                // used to drop, a narrowed one drops a token it used to accept.
                //
                // Whether the FIELD is really a numeric measure is decided later by
                // `verify_geo_level`, the only place that sees the finalized role.
                let geo_level = if infer_content_type {
                    field_map
                        .get("geo_level")
                        .and_then(|v| v.as_str())
                        .map(|s| s.trim().to_ascii_lowercase())
                        .filter(|g| DENOMINATOR_REGION_CONCEPTS.contains(&g.as_str()))
                } else {
                    None
                };

                result.insert(
                    field_name.clone(),
                    LlmDictField {
                        label,
                        description,
                        content_type,
                        concept,
                        role,
                        null_values,
                        gauge_range,
                        currency,
                        unit,
                        aggregation,
                        geo_level,
                    },
                );
            }
        }
    }

    Ok(result)
}

/// [`parse_llm_dictionary_response_quiet`], warning when the response is unusable.
pub(super) fn parse_llm_dictionary_response(
    llm_response: &str,
    field_names: &[String],
    infer_content_type: bool,
) -> CliResult<HashMap<String, LlmDictField>> {
    let result =
        parse_llm_dictionary_response_quiet(llm_response, field_names, infer_content_type)?;
    // A response that parsed but matched NOT ONE of the real column names is a red flag, not
    // an empty dictionary. The usual cause is malformed JSON: `extract_json_from_output`
    // fails on the whole object, falls through to its brace scan, and returns the first
    // NESTED object that happens to parse -- typically one field's `{label, description,
    // ...}` body. Every lookup below then misses, and without this warning the run silently
    // produces a dictionary with no LLM labels at all (single-pass) or silently discards the
    // baseline pass (`--two-pass`), having already paid for the inference.
    //
    // Guarded on non-empty `field_names` so a genuinely column-less input stays quiet.
    if result.is_empty() && !field_names.is_empty() {
        wwarn!(
            "LLM response yielded no usable fields (none of the {} column name(s) matched). The \
             response was likely malformed JSON; any grain/relationships it carried were dropped \
             too. Re-run to retry the inference.",
            field_names.len()
        );
    }
    Ok(result)
}

/// Upper bound on declared stages in a row-encoded `pipeline`, so a malformed
/// response cannot declare a thousand-band funnel. `viz` applies its own, tighter
/// display cap separately; this is only a structural-sanity guard.
const MAX_DECLARED_STAGES: usize = 64;

/// Extract the optional top-level `relationships` array from the LLM's dictionary
/// response, validated against `field_names`. Each surviving entry is a clean
/// JSON object ready to embed in the dictionary output and consume from
/// `synthesize` and `viz smart`.
///
/// Recognized kinds are `joint` / `ordered` / `correlated` / `pipeline`. An entry
/// is dropped when its kind is unknown, when it has fewer than two members, or
/// when any member (or an `ordered` anchor) names a column not in `field_names`.
/// Anything that isn't well-formed JSON yields an empty list — relationship
/// inference is best-effort and never fails the dictionary phase.
///
/// `pipeline` (issue #4222) declares a process whose stages narrow monotonically,
/// in either of two encodings. Stages-as-COLUMNS uses `members` alone, listed
/// upstream-first — the OPPOSITE direction from `ordered`, which is ascending.
/// Stages-as-ROW-VALUES additionally carries `stage_column`, an ordered `stages`
/// array of that column's values, and an optional `value_column` to sum. The
/// presence of `stage_column` is what discriminates the two.
///
/// **Every emitted entry carries `members`, unconditionally.** `synthesize`'s
/// `SynthRelationship::members` has no serde default (unlike `anchor`) and the
/// dictionary is deserialized in a single pass, so an entry lacking it does not
/// degrade — it hard-errors `synthesize --dictionary`. For the row encoding the
/// members are therefore SYNTHESIZED here from `stage_column`/`value_column`
/// rather than taken from the LLM.
pub(super) fn parse_llm_relationships(
    llm_response: &str,
    field_names: &[String],
) -> Vec<serde_json::Value> {
    let Ok(json_value) = extract_json_from_output(llm_response) else {
        return Vec::new();
    };
    let Some(raw) = json_value.get("relationships").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let in_fields = |name: &str| field_names.iter().any(|f| f == name);
    let str_field = |obj: &serde_json::Map<String, serde_json::Value>, k: &str| {
        obj.get(k)
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
    };

    let mut result = Vec::new();
    for entry in raw {
        let Some(obj) = entry.as_object() else {
            continue;
        };
        let kind = obj.get("kind").and_then(|v| v.as_str()).unwrap_or_default();
        if !matches!(kind, "joint" | "ordered" | "correlated" | "pipeline") {
            continue;
        }

        // A `pipeline` carrying `stage_column` is the ROW encoding: its stages are
        // values inside one column, which `members` cannot describe, so `members`
        // is synthesized from the column references instead.
        if kind == "pipeline"
            && let Some(stage_column) = str_field(obj, "stage_column")
        {
            if !in_fields(&stage_column) {
                continue;
            }
            let stages: Vec<String> = obj
                .get("stages")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|s| s.as_str())
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(ToString::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let mut seen_stages = std::collections::HashSet::new();
            if stages.len() < 2
                || stages.len() > MAX_DECLARED_STAGES
                || !stages.iter().all(|s| seen_stages.insert(s.as_str()))
            {
                continue;
            }
            // An unusable `value_column` drops the WHOLE entry rather than falling
            // back to counting rows: silently turning a declared measure funnel
            // into a row-count funnel changes what the chart claims.
            let value_column = match obj.get("value_column") {
                Some(v) if !v.is_null() => {
                    let Some(vc) = v.as_str().map(str::trim).filter(|s| !s.is_empty()) else {
                        continue;
                    };
                    if !in_fields(vc) || vc == stage_column {
                        continue;
                    }
                    Some(vc.to_string())
                },
                _ => None,
            };

            let mut members = vec![stage_column.clone()];
            members.extend(value_column.clone());

            let mut clean = serde_json::Map::new();
            clean.insert("kind".to_string(), serde_json::json!(kind));
            clean.insert("members".to_string(), serde_json::json!(members));
            clean.insert("stage_column".to_string(), serde_json::json!(stage_column));
            clean.insert("stages".to_string(), serde_json::json!(stages));
            if let Some(vc) = value_column {
                clean.insert("value_column".to_string(), serde_json::json!(vc));
            }
            result.push(serde_json::Value::Object(clean));
            continue;
        }

        let members: Vec<String> = obj
            .get("members")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|m| m.as_str())
                    .map(ToString::to_string)
                    .collect()
            })
            .unwrap_or_default();
        if members.len() < 2 || !members.iter().all(|m| in_fields(m)) {
            continue;
        }
        // A pipeline naming the same column at two ranks is malformed; the other
        // kinds are unordered sets, where a repeat is merely redundant.
        if kind == "pipeline" {
            let mut seen = std::collections::HashSet::new();
            if !members.iter().all(|m| seen.insert(m.as_str())) {
                continue;
            }
        }

        let mut clean = serde_json::Map::new();
        clean.insert("kind".to_string(), serde_json::json!(kind));
        clean.insert("members".to_string(), serde_json::json!(members));
        // `anchor` is meaningful only for `ordered` groups; keep it when the LLM
        // supplied one that names a real column.
        if kind == "ordered"
            && let Some(anchor) = obj.get("anchor").and_then(|v| v.as_str())
            && in_fields(anchor)
        {
            clean.insert("anchor".to_string(), serde_json::json!(anchor));
        }
        result.push(serde_json::Value::Object(clean));
    }
    result
}

/// Extract the optional top-level `grain` string from the LLM's dictionary
/// response — a one-sentence statement of what a single row represents (e.g.
/// "one row = one 311 service request"). Best-effort and dataset-level (it is
/// NOT a per-field value, so it rides alongside `parse_llm_relationships` rather
/// than through `LlmDictField`): malformed JSON or a missing/blank `grain` yields
/// `None`, never failing the dictionary phase.
pub(super) fn parse_llm_grain(llm_response: &str) -> Option<String> {
    let json_value = extract_json_from_output(llm_response).ok()?;
    let grain = json_value.get("grain")?.as_str()?.trim();
    (!grain.is_empty()).then(|| grain.to_string())
}

/// The guided-tour step ids `viz smart` renders (in on-screen order). Must stay
/// in sync with the step builder in `src/cmd/viz.rs` (`build_tour_chrome`) — the
/// list there is the source of truth. Drift is fail-soft: viz ignores unknown
/// override ids, so a stale entry here can only lose prose, never break a page.
pub(super) const TOUR_STEP_IDS: [&str; 13] = [
    "intro",
    "dict-open",
    "dict-downloads",
    "dict-roles",
    "dict-fields",
    "dict-omissions",
    "data-open",
    "data-filter",
    "data-search",
    "data-colsearch",
    "data-export",
    "panels-intro",
    "conclusion",
];

/// Tour narration prose extracted from the LLM's dictionary response — the
/// model-authored half of the `x-qsv.tour` contract. The envelope (`version`,
/// `audience`, `language`, `generated_by`) is built Rust-side so a model can
/// never poison it. Entries keep deterministic order (overrides in
/// `TOUR_STEP_IDS` order, panels in dataset column order) so regenerated
/// sidecars diff cleanly.
pub(super) struct TourProse {
    pub overrides: Vec<(String, String)>,
    pub panels:    Vec<(String, String)>,
}

/// Extract the optional top-level `tour` object from the LLM's dictionary
/// response. Best-effort like `parse_llm_grain`: malformed JSON, a missing
/// `tour`, unknown step ids, panel keys that aren't dataset columns, and blank
/// prose are all dropped silently; `None` when nothing usable remains. Only
/// prose survives — structure is decided by qsv (see `TourProse`).
pub(super) fn parse_llm_tour(llm_response: &str, field_names: &[String]) -> Option<TourProse> {
    let json_value = extract_json_from_output(llm_response).ok()?;
    let tour = json_value.get("tour")?.as_object()?;
    let prose_of = |v: &serde_json::Value| {
        v.as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
    };

    let mut overrides = Vec::new();
    if let Some(raw) = tour.get("overrides").and_then(|v| v.as_object()) {
        for step_id in TOUR_STEP_IDS {
            if let Some(prose) = raw.get(step_id).and_then(prose_of) {
                overrides.push((step_id.to_string(), prose));
            }
        }
    }

    let mut panels = Vec::new();
    if let Some(raw) = tour.get("panels").and_then(|v| v.as_object()) {
        for field in field_names {
            if let Some(prose) = raw.get(field).and_then(prose_of) {
                panels.push((field.clone(), prose));
            }
        }
    }

    (!overrides.is_empty() || !panels.is_empty()).then_some(TourProse { overrides, panels })
}

/// Extract the optional top-level `grain_unit` string from the LLM's dictionary
/// response — the bare entity noun behind the `grain` sentence ("311 service
/// request"), which `viz smart` renders VERBATIM as the subject of its
/// count-over-time chart titles.
///
/// This exists so viz never has to parse a natural-language sentence: the older
/// path split `grain` on the English literal `" one "`, which silently leaked
/// English into otherwise-localized dashboards (issue #4321) and could not work
/// at all for languages that use neither articles nor spaces. Under
/// `--language xx` the prompt asks for this field in the target language, so it
/// can be interpolated directly into a localized title template.
///
/// Best-effort, exactly like `parse_llm_grain`: malformed JSON or a
/// missing/blank `grain_unit` yields `None`, never failing the dictionary phase.
pub(super) fn parse_llm_grain_unit(llm_response: &str) -> Option<String> {
    let json_value = extract_json_from_output(llm_response).ok()?;
    let grain_unit = json_value.get("grain_unit")?.as_str()?.trim();
    (!grain_unit.is_empty()).then(|| grain_unit.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every UCUM DISPLAY symbol must be inert inside a plotly hovertemplate (roborev 4611).
    ///
    /// `viz.rs`'s `unit_suffix` looks a symbol up here and interpolates it straight into a
    /// hovertemplate, so a symbol carrying `<`, `>`, `&` or `%{` would be read as MARKUP or as a
    /// plotly TOKEN rather than shown to the reader — the `<b>` renders, or `%{x}` is substituted
    /// away, and the unit silently disappears from the chart.
    ///
    /// This is a TABLE-WIDE invariant, checked on every entry, and that is the point. The browser
    /// rendering-contract test (`viz_static_hover_rendering_contract`) can only exercise the units
    /// its fixture happens to use — today just `%` — so it samples one row and cannot speak for
    /// the other 45. Running that browser job whenever this file changes does NOT close the gap
    /// either: it re-renders the fixture's `%`, not the symbol somebody just added. Only a check
    /// over the whole table does, and it needs no browser to do it.
    ///
    /// A bare `%` is deliberately allowed: plotly's tokens require the BRACE, so `%` alone is
    /// literal text. `%{` is what would be interpolated, and that is what this forbids.
    #[test]
    fn ucum_display_symbols_are_inert_in_a_hovertemplate() {
        let offenders: Vec<(&str, &str)> = UCUM_UNIT_VOCAB
            .iter()
            .filter(|(_, sym)| {
                sym.contains('<') || sym.contains('>') || sym.contains('&') || sym.contains("%{")
            })
            .copied()
            .collect();
        assert!(
            offenders.is_empty(),
            "these UCUM display symbols would be read as markup or as a plotly token instead of \
             being shown to the reader: {offenders:?}. Either pick a plain-text symbol, or teach \
             `unit_suffix` in src/cmd/viz.rs to escape it the way every other hovertemplate sink \
             does (`escape_template_token(&escape_hover(..))`)."
        );
        // guard the guard: if the table is ever emptied or renamed out from under this test, an
        // all-clear here would be meaningless
        assert!(
            UCUM_UNIT_VOCAB.len() >= 40,
            "the UCUM table shrank unexpectedly ({} entries); this invariant may be scanning \
             nothing",
            UCUM_UNIT_VOCAB.len()
        );
    }

    fn blank_entry(name: &str) -> DictionaryEntry {
        DictionaryEntry {
            name:                  name.to_string(),
            r#type:                "String".to_string(),
            label:                 String::new(),
            description:           String::new(),
            content_type:          String::new(),
            min:                   String::new(),
            max:                   String::new(),
            cardinality:           0,
            enumeration:           String::new(),
            null_count:            0,
            addl_cols:             IndexMap::new(),
            examples:              String::new(),
            examples_full:         String::new(),
            freq_details:          Vec::new(),
            is_unique_id:          false,
            concept:               String::new(),
            role:                  String::new(),
            null_values:           Vec::new(),
            null_candidates:       Vec::new(),
            gauge_range:           None,
            currency:              None,
            unit:                  None,
            aggregation:           None,
            denominator:           None,
            geo_level:             None,
            denominator_geo_level: None,
        }
    }

    /// Build an entry, apply the merge-path coercion, and return the resulting role.
    fn coerced_role(content_type: &str, role: &str, qsv_type: &str) -> String {
        let mut entry = blank_entry("col");
        entry.r#type = qsv_type.to_string();
        entry.content_type = content_type.to_string();
        entry.role = role.to_string();
        coerce_role_concept(&mut entry);
        entry.role
    }

    // issue #4177 — `content_type` constrains `role`. The matrix below makes the
    // precedence rule explicit across the four column families hiSandog called out:
    // temporal, identifier, categorical, and numeric.

    #[test]
    fn coerce_role_temporal_content_type_forces_timestamp() {
        // The reported repro: a `time` column the LLM tagged `role: measure`.
        assert_eq!(coerced_role("time", "measure", "String"), "timestamp");
        // A temporal content_type overrides ANY inferred role, and a `:fmt` suffix
        // is stripped before the check.
        for ct in [
            "date",
            "datetime",
            "time",
            "date:%Y-%m-%d",
            "datetime:%Y-%m-%dT%H:%M:%S",
        ] {
            for role in ["measure", "dimension", "timestamp", ""] {
                assert_eq!(
                    coerced_role(ct, role, "String"),
                    "timestamp",
                    "content_type={ct} role={role:?} should coerce to timestamp"
                );
            }
        }
    }

    #[test]
    fn coerce_role_identifier_content_type_forces_identifier() {
        // id-family content_types must never be a `measure`; a stray one becomes
        // `identifier` (an entity key), not `dimension`.
        for ct in [
            "uuid",
            "unique_id",
            "isbn",
            "credit_card",
            "ip_address",
            "ipv6_address",
            "mac_address",
            "license_plate",
        ] {
            assert_eq!(
                coerced_role(ct, "measure", "String"),
                "identifier",
                "content_type={ct} role=measure should coerce to identifier"
            );
        }
    }

    #[test]
    fn coerce_role_categorical_content_type_demotes_measure_to_dimension() {
        // A recognized non-numeric, non-id content_type tagged `measure` is a
        // contradiction — coerce it to `dimension`.
        for ct in ["category", "state", "country", "currency_code", "mime_type"] {
            assert_eq!(
                coerced_role(ct, "measure", "String"),
                "dimension",
                "content_type={ct} role=measure should coerce to dimension"
            );
            // A legitimate `dimension` role is left untouched.
            assert_eq!(coerced_role(ct, "dimension", "String"), "dimension");
        }
    }

    #[test]
    fn coerce_role_numeric_measure_is_not_over_coerced() {
        // Numeric measures legitimately carry `content_type: unknown` — role=measure
        // must survive, whether inferred by the LLM or filled from the qsv type.
        assert_eq!(coerced_role("unknown", "measure", "Integer"), "measure");
        assert_eq!(coerced_role("unknown", "measure", "Float"), "measure");
        assert_eq!(coerced_role("unknown", "", "Integer"), "measure");
        assert_eq!(coerced_role("unknown", "", "Float"), "measure");
        // `duration:N` is a magnitude you aggregate, so it is measure-admissible and
        // exempt from the temporal→timestamp and categorical→dimension coercions.
        assert_eq!(coerced_role("duration", "measure", "Integer"), "measure");
        assert_eq!(
            coerced_role("duration:3600", "measure", "Integer"),
            "measure"
        );
    }

    #[test]
    fn money_content_type_seeds_measure_money_concept() {
        assert_eq!(
            concept_from_content_type("money"),
            Some("measure.money"),
            "`money` must seed the specific money concept, not fall through to `unknown`"
        );
        // the sibling token names the CURRENCY, not an amount; it stays a plain dimension with
        // no concept of its own.
        assert_eq!(concept_from_content_type("currency_code"), None);
    }

    #[test]
    fn money_content_type_forces_measure_role() {
        // `money` is the vocabulary's only numeric token. Every other in-vocab token implies
        // `dimension`, so without an explicit arm in `role_from_content_type` this coercion
        // would DEMOTE a money column to `dimension` - silently disqualifying it from the
        // `verify_currency` and `verify_gauge_range` gates, both of which require `measure`.
        assert_eq!(coerced_role("money", "dimension", "Float"), "measure");
        assert_eq!(coerced_role("money", "", "Integer"), "measure");
        assert_eq!(coerced_role("money", "measure", "Float"), "measure");
    }

    #[test]
    fn coerce_role_concept_admits_measure_amount_on_money() {
        // the generic quantity concept is an admissible refinement of `money`: dictionaries
        // authored before `measure.money` existed carry it on every money column.
        assert_eq!(
            coerced_role_concept("money", "measure", "measure.amount", "Float"),
            ("measure".to_string(), "measure.amount".to_string())
        );
        assert_eq!(
            coerced_role_concept("money", "measure", "measure.money", "Float"),
            ("measure".to_string(), "measure.money".to_string())
        );
        // a currency-denominated column is neither a tally nor a rate, so these are reset to
        // the deterministic seed.
        assert_eq!(
            coerced_role_concept("money", "measure", "measure.count", "Integer"),
            ("measure".to_string(), "measure.money".to_string())
        );
        assert_eq!(
            coerced_role_concept("money", "measure", "measure.ratio", "Float"),
            ("measure".to_string(), "measure.money".to_string())
        );
    }

    /// Build an entry, apply the merge-path coercion, and return `(role, concept)`.
    fn coerced_role_concept(
        content_type: &str,
        role: &str,
        concept: &str,
        qsv_type: &str,
    ) -> (String, String) {
        let mut entry = blank_entry("col");
        entry.r#type = qsv_type.to_string();
        entry.content_type = content_type.to_string();
        entry.role = role.to_string();
        entry.concept = concept.to_string();
        coerce_role_concept(&mut entry);
        (entry.role, entry.concept)
    }

    #[test]
    fn coerce_concept_contradicting_content_type_is_reset() {
        // issue #4176 repro: content_type=category and role=dimension both say
        // categorical, only concept=measure.ratio dissents. content_type breaks the
        // tie: the concept is reset (category has no deterministic concept -> unknown),
        // and role is left categorical.
        let (role, concept) =
            coerced_role_concept("category", "dimension", "measure.ratio", "String");
        assert_eq!(role, "dimension");
        assert_eq!(concept, "unknown");

        // A concept whose content_type HAS a deterministic mapping is backfilled to the
        // consistent value rather than dropped to "unknown".
        let (_, concept) =
            coerced_role_concept("zip_code", "dimension", "measure.amount", "String");
        assert_eq!(concept, "geo.zip_code");

        // Temporal content_type with a stray measure concept: role forced to timestamp,
        // concept reset (time has no deterministic concept -> unknown).
        let (role, concept) = coerced_role_concept("time", "measure", "measure.count", "String");
        assert_eq!(role, "timestamp");
        assert_eq!(concept, "unknown");
    }

    #[test]
    fn coerce_concept_override_on_unknown_content_type_is_preserved() {
        // The signal `route_from_concept` exists for: a specific concept on an untyped
        // numeric column (content_type=unknown) must WIN, so it is NOT reset even though
        // its namespace (geo -> dimension) disagrees with a role-defaulted `measure`.
        let (role, concept) =
            coerced_role_concept("unknown", "measure", "geo.census_tract", "Integer");
        assert_eq!(role, "measure");
        assert_eq!(concept, "geo.census_tract");

        // A concept that AGREES with a recognized content_type is untouched.
        let (_, concept) = coerced_role_concept("email", "dimension", "pii.email", "String");
        assert_eq!(concept, "pii.email");
    }

    #[test]
    fn coerce_concept_same_role_bucket_cross_namespace_is_reset() {
        // A content_type that pins a deterministic concept must win against a concept in a
        // DIFFERENT namespace even when both share a role bucket. `email` -> `pii.email`
        // and a supplied `geo.city` are both the `dimension` bucket, so a role-only check
        // would miss it and leave a PII field falsely tagged as linkable geography.
        let (_, concept) = coerced_role_concept("email", "dimension", "geo.city", "String");
        assert_eq!(concept, "pii.email");

        // Same namespace but a different leaf is an LLM refinement, left untouched.
        let (_, concept) =
            coerced_role_concept("first_name", "dimension", "pii.full_name", "String");
        assert_eq!(concept, "pii.full_name");

        // A deterministic-concept content_type with a stray measure concept is corrected
        // to the deterministic value (not merely dropped to "unknown").
        let (_, concept) = coerced_role_concept("city", "dimension", "measure.amount", "String");
        assert_eq!(concept, "geo.city");
    }

    #[test]
    fn coerce_concept_coordinate_content_type_requires_exact_match() {
        // roborev #3584: coordinate concepts route to MapCoord, while other geo.* route to
        // Dimension, so a same-namespace sibling on a latitude/longitude column suppresses
        // map rendering. Unlike coarse mappings, these enforce the EXACT concept.
        let (_, concept) = coerced_role_concept("latitude", "dimension", "geo.city", "String");
        assert_eq!(concept, "geo.latitude");
        let (_, concept) = coerced_role_concept("longitude", "dimension", "geo.zip_code", "String");
        assert_eq!(concept, "geo.longitude");
        // A swapped coordinate concept is corrected too.
        let (_, concept) = coerced_role_concept("latitude", "measure", "geo.longitude", "Float");
        assert_eq!(concept, "geo.latitude");
        // The correct coordinate concept is preserved.
        let (_, concept) = coerced_role_concept("longitude", "measure", "geo.longitude", "Float");
        assert_eq!(concept, "geo.longitude");
    }

    #[test]
    fn coerce_concept_exact_namespace_sibling_is_reset() {
        // roborev #3587: geo/pii/org content_types map EXACTLY, so a same-namespace sibling
        // is a real contradiction (wrong join-compatible identity). `city` pins `geo.city`,
        // so a supplied `geo.country` (both linkable geo.*) is corrected, not preserved.
        assert_eq!(
            coerced_role_concept("city", "dimension", "geo.country", "String").1,
            "geo.city"
        );
        assert_eq!(
            coerced_role_concept("state", "dimension", "geo.city", "String").1,
            "geo.state"
        );
        assert_eq!(
            coerced_role_concept("email", "dimension", "pii.phone", "String").1,
            "pii.email"
        );
    }

    #[test]
    fn coerce_concept_refinable_namespace_sibling_is_preserved() {
        // A few content_types map coarsely to a generic concept, so a more specific concept
        // from the admissible set is a legitimate LLM refinement and is kept.
        assert_eq!(
            coerced_role_concept("date", "timestamp", "time.created_at", "Date").1,
            "time.created_at"
        );
        assert_eq!(
            coerced_role_concept("datetime", "timestamp", "time.due_at", "DateTime").1,
            "time.due_at"
        );
        assert_eq!(
            coerced_role_concept("uuid", "identifier", "id.foreign_key", "String").1,
            "id.foreign_key"
        );
        // roborev #3590: `company_name` -> `org.company` is coarse (a government "Agency Name"
        // column has no `agency_name` content_type), so a supplied `org.agency` is preserved.
        assert_eq!(
            coerced_role_concept("company_name", "dimension", "org.agency", "String").1,
            "org.agency"
        );
        // `industry` -> `org.industry` is EXACT: a same-namespace sibling is reset.
        assert_eq!(
            coerced_role_concept("industry", "dimension", "org.company", "String").1,
            "org.industry"
        );
        // A CROSS-namespace concept on a refinable mapping is still reset.
        assert_eq!(
            coerced_role_concept("uuid", "identifier", "geo.city", "String").1,
            "id.uuid"
        );
        assert_eq!(
            coerced_role_concept("company_name", "dimension", "geo.city", "String").1,
            "org.company"
        );
    }

    #[test]
    fn coerce_concept_same_namespace_non_admissible_refinement_is_reset() {
        // roborev #3593: refinability is an EXACT admissible set, not a whole namespace.
        // `company_name` admits org.company/org.agency but NOT org.industry (an industry is a
        // classification, not an organization's name) — both are linkable, so the mistag
        // corrupts join identity.
        assert_eq!(
            coerced_role_concept("company_name", "dimension", "org.industry", "String").1,
            "org.company"
        );
        // A `date` is a point-in-time event, so `time.duration` (a span) is not admissible.
        assert_eq!(
            coerced_role_concept("date", "timestamp", "time.duration", "Date").1,
            "time.date"
        );
        // The reserved `id.surrogate_key` is not offered as a `uuid` refinement.
        assert_eq!(
            coerced_role_concept("uuid", "identifier", "id.surrogate_key", "String").1,
            "id.uuid"
        );
    }

    #[test]
    fn format_date_examples_reformats_values_keeps_counts() {
        // DateTime values with a time component, inferred date-only format:
        // values are reformatted, " [count]" suffixes preserved verbatim.
        let out = format_date_examples(
            "date:%m/%d/%Y",
            "01/24/2013 12:00:00 AM [5]\n01/07/2014 12:00:00 AM [3]",
        );
        assert_eq!(out, "01/24/2013 [5]\n01/07/2014 [3]");
    }

    #[test]
    fn format_date_examples_idempotent_when_already_formatted() {
        let out = format_date_examples("date:%m/%d/%Y", "01/24/2013 [5]");
        assert_eq!(out, "01/24/2013 [5]");
    }

    #[test]
    fn format_date_examples_respects_day_first_format() {
        // Ambiguous "01/02/2020" under a day-first inferred format must parse as
        // 1 Feb and round-trip unchanged, NOT be swapped to "02/01/2020" by a
        // hardcoded month-first preference.
        assert_eq!(
            format_date_examples("date:%d/%m/%Y", "01/02/2020 [5]"),
            "01/02/2020 [5]"
        );
        // Month-first format keeps month-first interpretation.
        assert_eq!(
            format_date_examples("date:%m/%d/%Y", "01/02/2020 [5]"),
            "01/02/2020 [5]"
        );
        // `format_date_value` collapses the tri-state with `.unwrap_or(false)`;
        // these asserts pin that collapsed behavior (see the tri-state test below
        // for what each format actually expresses).
        let prefer_dmy = |fmt: &str| strftime_dmy_preference(fmt).unwrap_or(false);
        assert!(prefer_dmy("%d/%m/%Y"));
        assert!(!prefer_dmy("%m/%d/%Y"));
        assert!(!prefer_dmy("%Y-%m-%d")); // ISO is month-before-day
        // Padding/variant modifiers must be recognized via StrftimeItems, not
        // a fixed token list: %0d/%0m, %_d/%_m, %-d/%-m, %e all map to the
        // Day/Month numeric fields regardless of padding.
        assert!(prefer_dmy("%0d/%0m/%Y"));
        assert!(prefer_dmy("%_d/%_m/%Y"));
        assert!(prefer_dmy("%-d/%-m/%Y"));
        assert!(prefer_dmy("%e/%m/%Y"));
        assert!(!prefer_dmy("%0m/%0d/%Y"));
        assert!(!prefer_dmy("%H:%M:%S")); // no date fields → default month-first
        // End-to-end through format_date_examples with a padded day-first fmt.
        assert_eq!(
            format_date_examples("date:%0d/%0m/%Y", "01/02/2020 [5]"),
            "01/02/2020 [5]"
        );
    }

    #[test]
    fn strftime_dmy_preference_is_tri_state() {
        // day before month → day-first, whatever the padding.
        assert_eq!(strftime_dmy_preference("%d/%m/%Y"), Some(true));
        assert_eq!(strftime_dmy_preference("%-d/%-m/%Y"), Some(true));
        // the year guard is gated on month-before-day, so a year-leading
        // day-first layout stays day-first.
        assert_eq!(strftime_dmy_preference("%Y/%d/%m"), Some(true));

        // month before day, no leading year → month-first (the case the
        // preference bit actually acts on).
        assert_eq!(strftime_dmy_preference("%m/%d/%Y"), Some(false));
        assert_eq!(strftime_dmy_preference("%0m/%0d/%Y"), Some(false));
        // %D expands to %m/%d/%y.
        assert_eq!(strftime_dmy_preference("%D"), Some(false));

        // year-leading layouts are unambiguous to qsv_dateparser, so they
        // express no actionable preference and must NOT override the caller's.
        assert_eq!(strftime_dmy_preference("%Y-%m-%d"), None);
        assert_eq!(strftime_dmy_preference("%y-%m-%d"), None);
        // %F expands to %Y-%m-%d.
        assert_eq!(strftime_dmy_preference("%F"), None);
        assert_eq!(strftime_dmy_preference("%Y-%m-%dT%H:%M:%S"), None);

        // no numeric day and/or month at all.
        assert_eq!(strftime_dmy_preference("%H:%M:%S"), None);
        assert_eq!(strftime_dmy_preference("%b %d, %Y"), None);
        assert_eq!(strftime_dmy_preference(""), None);
    }

    #[test]
    fn format_date_examples_passthrough_cases() {
        // No inferred format → unchanged.
        assert_eq!(
            format_date_examples("date", "01/24/2013 12:00:00 AM [5]"),
            "01/24/2013 12:00:00 AM [5]"
        );
        // Non-date content type → unchanged.
        assert_eq!(
            format_date_examples("category", "alpha [9]\nbeta [3]"),
            "alpha [9]\nbeta [3]"
        );
        // <ALL_UNIQUE> sentinel and empty input → unchanged.
        assert_eq!(
            format_date_examples("date:%m/%d/%Y", "<ALL_UNIQUE>"),
            "<ALL_UNIQUE>"
        );
        assert_eq!(format_date_examples("date:%m/%d/%Y", ""), "");
        // Unparseable frequency-bucket values pass through, real dates still format.
        assert_eq!(
            format_date_examples("date:%m/%d/%Y", "Other… [4091]\n01/24/2013 12:00:00 AM [5]"),
            "Other… [4091]\n01/24/2013 [5]"
        );
    }

    #[test]
    fn parse_llm_response_ignores_content_type_when_flag_off() {
        let json = r#"{
            "name": {"label": "Name", "description": "the name", "content_type": "first_name"}
        }"#;
        let fields = vec!["name".to_string()];
        let parsed = parse_llm_dictionary_response(json, &fields, false).unwrap();
        let f = parsed.get("name").unwrap();
        assert_eq!(f.label, "Name");
        assert_eq!(f.description, "the name");
        assert!(
            f.content_type.is_empty(),
            "content_type must stay empty when infer_content_type is false"
        );
    }

    #[test]
    fn parse_llm_response_extracts_valid_content_type() {
        let json = r#"{
            "email_addr": {"label": "Email", "description": "an email", "content_type": "email"}
        }"#;
        let fields = vec!["email_addr".to_string()];
        let parsed = parse_llm_dictionary_response(json, &fields, true).unwrap();
        assert_eq!(parsed.get("email_addr").unwrap().content_type, "email");
    }

    #[test]
    fn parse_llm_response_normalizes_content_type_casing() {
        // LLMs don't reliably echo casing; a valid-but-differently-cased token must be
        // accepted and stored in its normalized lowercase form, not coerced to "unknown".
        let json = r#"{
            "a": {"label": "A", "description": "d", "content_type": "Email"},
            "b": {"label": "B", "description": "d", "content_type": "FIRST_NAME"},
            "c": {"label": "C", "description": "d", "content_type": "  Mac_Address  "}
        }"#;
        let fields = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        let parsed = parse_llm_dictionary_response(json, &fields, true).unwrap();
        assert_eq!(parsed.get("a").unwrap().content_type, "email");
        assert_eq!(parsed.get("b").unwrap().content_type, "first_name");
        assert_eq!(parsed.get("c").unwrap().content_type, "mac_address");
    }

    #[test]
    fn parse_llm_response_rejects_llm_supplied_unique_id() {
        // `unique_id` is in CONTENT_TYPE_VOCAB but must be REJECTED from LLM
        // output: it is only valid when stamped deterministically based on the
        // `<ALL_UNIQUE>` sentinel. Accepting it from LLM input would let
        // non-ALL_UNIQUE fields be misclassified. The parser drops it (empties
        // the field); combine_dictionary_entries then coerces to "unknown".
        let json = r#"{
            "a": {"label": "A", "description": "d", "content_type": "unique_id"},
            "b": {"label": "B", "description": "d", "content_type": "UNIQUE_ID"},
            "c": {"label": "C", "description": "d", "content_type": "  Unique_ID  "}
        }"#;
        let fields = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        let parsed = parse_llm_dictionary_response(json, &fields, true).unwrap();
        assert!(
            parsed.get("a").unwrap().content_type.is_empty(),
            "literal 'unique_id' must be stripped from LLM output"
        );
        assert!(
            parsed.get("b").unwrap().content_type.is_empty(),
            "uppercased 'UNIQUE_ID' must also be stripped (lowercased before check)"
        );
        assert!(
            parsed.get("c").unwrap().content_type.is_empty(),
            "padded/cased 'unique_id' must also be stripped after trim+lowercase"
        );
    }

    /// An `LlmDictField` carrying only null-sentinel proposals.
    fn llm_nulls(tokens: &[&str]) -> LlmDictField {
        LlmDictField {
            null_values: tokens.iter().map(ToString::to_string).collect(),
            gauge_range: None,
            currency: None,
            aggregation: None,
            ..Default::default()
        }
    }

    fn freq(field: &str, value: &str, count: u64, rank: f64) -> FrequencyRecord {
        FrequencyRecord {
            field: field.to_string(),
            value: value.to_string(),
            count,
            percentage: 1.0,
            rank,
        }
    }

    #[test]
    fn null_values_confirmed_only_for_observed_string_values() {
        // The happy path: a String column, a token the LLM proposed that qsv can
        // see in the data. This is the only combination that earns the trusted bucket.
        let (confirmed, candidates) = classify_null_values(
            "String",
            &["ok", "NULL", "pending"],
            &["NULL".to_string()],
            "(NULL)",
        );
        assert_eq!(confirmed, vec!["NULL"]);
        assert!(candidates.is_empty());
    }

    #[test]
    fn numeric_sentinel_is_never_confirmed_even_when_observed() {
        // THE load-bearing test. -999 is right there in the frequency distribution of
        // an Integer column, so a naive "did we see it?" check would confirm it. It
        // must NOT be: -999 parses as a valid integer and no scan can tell it from a
        // real reading. If this ever fails, a consumer could auto-blank real data.
        let (confirmed, candidates) = classify_null_values(
            "Integer",
            &["-999", "12", "45"],
            &["-999".to_string()],
            "(NULL)",
        );
        assert!(
            confirmed.is_empty(),
            "a numeric sentinel is structurally unconfirmable and must never reach null_values"
        );
        assert_eq!(candidates, vec!["-999"]);
    }

    #[test]
    fn unobserved_token_is_demoted_to_candidate() {
        // The model proposed a sentinel this column does not contain. qsv cannot
        // confirm it, so it is reported as a guess rather than silently trusted.
        let (confirmed, candidates) =
            classify_null_values("String", &["ok", "pending"], &["N/A".to_string()], "(NULL)");
        assert!(confirmed.is_empty());
        assert_eq!(candidates, vec!["N/A"]);
    }

    #[test]
    fn confirmation_emits_every_observed_casing_not_the_models_echo() {
        // A consumer must know every spelling it would have to blank, so the dictionary
        // names every observed casing - and names the spellings found IN THE DATA, never
        // the model's (here lowercase) echo of them.
        let (confirmed, candidates) = classify_null_values(
            "String",
            &["NULL", "null", "NuLl", "ok"],
            &["null".to_string()],
            "(NULL)",
        );
        assert_eq!(confirmed, vec!["NULL", "null", "NuLl"]);
        assert!(candidates.is_empty());
    }

    #[test]
    fn confirmation_sees_sentinels_beyond_the_displayed_examples() {
        // Regression (roborev 3559): confirmation must run against the FULL frequency
        // records, not the `--num-examples`-capped, display-truncated `freq_details`.
        // Here the sentinel sits at rank 7 - well past the default 5 examples - and is
        // long enough that the display copy would have been truncated with an ellipsis.
        // Sourcing from `examples` would falsely demote it to a candidate.
        let mut entries = vec![DictionaryEntry {
            r#type: "String".to_string(),
            ..blank_entry("status")
        }];
        let mut freqs: Vec<FrequencyRecord> = (1..=6)
            .map(|i| freq("status", &format!("value{i}"), 100 - i, i as f64))
            .collect();
        freqs.push(freq("status", "NOT APPLICABLE AT THIS SITE", 3, 7.0));
        let mut proposals = HashMap::new();
        proposals.insert(
            "status".to_string(),
            vec!["not applicable at this site".to_string()],
        );

        apply_null_value_classification(&mut entries, &proposals, &freqs, "(NULL)");
        assert_eq!(
            entries[0].null_values,
            vec!["NOT APPLICABLE AT THIS SITE"],
            "a sentinel past --num-examples, and longer than --truncate-str, must still confirm"
        );
        assert!(entries[0].null_candidates.is_empty());
    }

    #[test]
    fn aggregation_buckets_and_the_null_row_can_never_confirm_a_sentinel() {
        // `frequency` stamps aggregation buckets ("Other") with rank 0.0, and emits a
        // null row whose value is --null-text and whose count equals the column's null
        // count. Neither is a faithful datum: admitting either would let the literal
        // null label, or a rolled-up bucket name, masquerade as a confirmed sentinel.
        let mut entries = vec![DictionaryEntry {
            r#type: "String".to_string(),
            null_count: 3,
            ..blank_entry("status")
        }];
        let freqs = vec![
            freq("status", "ok", 90, 1.0),
            freq("status", "Other", 5, 0.0), // rank-0 aggregation bucket
            freq("status", "(NULL)", 3, 2.0), // the emitted null row (count == null_count)
        ];
        let mut proposals = HashMap::new();
        proposals.insert(
            "status".to_string(),
            vec!["Other".to_string(), "(NULL)".to_string()],
        );

        apply_null_value_classification(&mut entries, &proposals, &freqs, "(NULL)");
        assert!(
            entries[0].null_values.is_empty(),
            "neither an aggregation bucket nor the null row may confirm a sentinel, got {:?}",
            entries[0].null_values
        );
        // "Other" survives as an unconfirmable guess; "(NULL)" is frequency's label for
        // cells qsv already counts as null, so it is dropped rather than reported.
        assert_eq!(entries[0].null_candidates, vec!["Other"]);
    }

    #[test]
    fn a_proposal_echoing_frequencys_null_label_is_dropped_not_reported() {
        // Observed on real data: after `denull --apply` cleaned a column, the model saw
        // frequency's "(NULL)" null-row label in the Frequency Distribution and proposed
        // it as a sentinel for every cleaned column. Those cells are ALREADY null, so the
        // proposal is noise - drop it outright rather than emit a confirm_required
        // candidate against data that has no sentinels left.
        let mut entries = vec![DictionaryEntry {
            r#type: "String".to_string(),
            null_count: 5,
            ..blank_entry("depth")
        }];
        let freqs = vec![
            freq("depth", "12", 90, 1.0),
            freq("depth", "(NULL)", 5, 2.0),
        ];
        let mut proposals = HashMap::new();
        proposals.insert("depth".to_string(), vec!["(NULL)".to_string()]);

        apply_null_value_classification(&mut entries, &proposals, &freqs, "(NULL)");
        assert!(entries[0].null_values.is_empty());
        assert!(
            entries[0].null_candidates.is_empty(),
            "frequency's null label must be dropped, not reported as a candidate; got {:?}",
            entries[0].null_candidates
        );
    }

    #[test]
    fn a_non_numeric_proposal_for_a_numeric_column_is_impossible_and_dropped() {
        // Observed on real data: after cleaning, the model proposed "NULL" for the now
        // Integer-typed DataQuality. If any cell held that text, stats could not have typed
        // the column Integer - so it is impossible, not merely unobserved. Dropping it beats
        // asking a human to confirm a cell that cannot exist.
        let (confirmed, candidates) =
            classify_null_values("Integer", &["1", "2", "3"], &["NULL".to_string()], "(NULL)");
        assert!(confirmed.is_empty());
        assert!(
            candidates.is_empty(),
            "a non-numeric token cannot occur in a numeric column; got {candidates:?}"
        );
    }

    #[test]
    fn a_numeric_placeholder_for_a_numeric_column_still_rides_through_as_a_candidate() {
        // The impossibility guard must not swallow the case the whole feature exists for:
        // -999 parses as an integer, so it CAN occur, and only a human can confirm it.
        let (confirmed, candidates) = classify_null_values(
            "Integer",
            &["-999", "12"],
            &["-999".to_string(), "9999".to_string()],
            "(NULL)",
        );
        assert!(confirmed.is_empty());
        assert_eq!(candidates, vec!["-999", "9999"]);
    }

    #[test]
    fn a_column_genuinely_holding_the_null_label_as_a_value_still_confirms_it() {
        // The guard must not blanket-ban the token. A String column whose real, observed
        // value happens to be the literal text "(NULL)" - with a count that is NOT the
        // column's null count, so it is not frequency's null row - confirms normally.
        let mut entries = vec![DictionaryEntry {
            r#type: "String".to_string(),
            null_count: 0,
            ..blank_entry("tag")
        }];
        let freqs = vec![freq("tag", "ok", 90, 1.0), freq("tag", "(NULL)", 7, 2.0)];
        let mut proposals = HashMap::new();
        proposals.insert("tag".to_string(), vec!["(NULL)".to_string()]);

        apply_null_value_classification(&mut entries, &proposals, &freqs, "(NULL)");
        assert_eq!(
            entries[0].null_values,
            vec!["(NULL)"],
            "a real observed value must confirm even when it reads like the null label"
        );
    }

    #[test]
    fn a_custom_null_text_is_also_dropped_when_it_is_only_the_label() {
        // frequency's --null-text is configurable, so the guard keys off the configured
        // value, not the literal "(NULL)".
        let mut entries = vec![DictionaryEntry {
            r#type: "String".to_string(),
            null_count: 4,
            ..blank_entry("depth")
        }];
        let freqs = vec![
            freq("depth", "12", 90, 1.0),
            freq("depth", "<MISSING>", 4, 2.0),
        ];
        let mut proposals = HashMap::new();
        proposals.insert("depth".to_string(), vec!["<MISSING>".to_string()]);

        apply_null_value_classification(&mut entries, &proposals, &freqs, "<MISSING>");
        assert!(entries[0].null_values.is_empty());
        assert!(entries[0].null_candidates.is_empty());
    }

    #[test]
    fn a_real_value_containing_the_all_unique_text_can_still_confirm() {
        // Regression (roborev 3560): the observed-value set excluded any raw value
        // CONTAINING "<ALL_UNIQUE>", not just frequency's structural sentinel row. A
        // String column that literally holds that text could therefore never confirm it.
        // The sentinel is stamped rank 0.0 by `frequency`, so rank alone already excludes
        // it - the text match only ever produced this false positive.
        let mut entries = vec![DictionaryEntry {
            r#type: "String".to_string(),
            ..blank_entry("tag")
        }];
        let freqs = vec![
            freq("tag", "ok", 90, 1.0),
            freq("tag", "<ALL_UNIQUE>", 4, 2.0), // a real datum, ranked like any other
        ];
        let mut proposals = HashMap::new();
        proposals.insert("tag".to_string(), vec!["<ALL_UNIQUE>".to_string()]);

        apply_null_value_classification(&mut entries, &proposals, &freqs, "(NULL)");
        assert_eq!(
            entries[0].null_values,
            vec!["<ALL_UNIQUE>"],
            "a real value that merely reads like the sentinel must still be confirmable"
        );
    }

    #[test]
    fn the_all_unique_sentinel_row_is_still_excluded_by_its_rank() {
        // The other half of the same coin: frequency emits the all-unique sentinel with
        // rank 0.0 (both emit sites do), so dropping the text match must NOT let it into
        // the observed set. This also holds for a custom `--all-unique-text`, which a text
        // match would have missed entirely.
        let mut entries = vec![DictionaryEntry {
            r#type: "String".to_string(),
            ..blank_entry("id")
        }];
        let freqs = vec![
            freq("id", "<ALL_UNIQUE>", 100, 0.0),
            freq("id", "CUSTOM_UNIQUE_TEXT", 100, 0.0),
        ];
        let mut proposals = HashMap::new();
        proposals.insert(
            "id".to_string(),
            vec!["<ALL_UNIQUE>".to_string(), "CUSTOM_UNIQUE_TEXT".to_string()],
        );

        apply_null_value_classification(&mut entries, &proposals, &freqs, "(NULL)");
        assert!(
            entries[0].null_values.is_empty(),
            "a rank-0 sentinel row must never confirm, whatever its text; got {:?}",
            entries[0].null_values
        );
        assert_eq!(entries[0].null_candidates.len(), 2);
    }

    #[test]
    fn parse_llm_response_collects_null_values_and_skips_non_strings() {
        // Only JSON strings are accepted. A bare number -999 (rather than "-999") is
        // skipped, not stringified - otherwise the array's type discipline would
        // silently decide what counts as a sentinel token.
        let json = r#"{"a": {"label": "A", "description": "d",
                       "null_values": ["NULL", "  N/A  ", "", -999, null]}}"#;
        let fields = vec!["a".to_string()];
        let parsed = parse_llm_dictionary_response(json, &fields, false).unwrap();
        assert_eq!(
            parsed.get("a").unwrap().null_values,
            vec!["NULL".to_string(), "N/A".to_string()],
            "strings are trimmed and kept; empties, numbers and nulls are dropped"
        );
    }

    #[test]
    fn classification_pass_stamps_confirmed_and_candidate_onto_the_entry() {
        let mut entries = vec![DictionaryEntry {
            r#type: "String".to_string(),
            ..blank_entry("status")
        }];
        let freqs = vec![
            freq("status", "NULL", 10, 1.0),
            freq("status", "ok", 90, 2.0),
        ];
        let mut proposals = HashMap::new();
        proposals.insert(
            "status".to_string(),
            vec!["NULL".to_string(), "-999".to_string()],
        );
        apply_null_value_classification(&mut entries, &proposals, &freqs, "(NULL)");
        assert_eq!(entries[0].null_values, vec!["NULL"]);
        assert_eq!(
            entries[0].null_candidates,
            vec!["-999"],
            "an unobserved token rides along as a candidate on the same column"
        );
    }

    #[test]
    fn two_pass_refine_omitting_null_values_preserves_the_baseline() {
        // The refine prompt never asks for null sentinels, so its empty list means
        // "not re-stated", NOT "retracted". Taking it unconditionally would wipe the
        // first pass's sentinels on every --two-pass run.
        let mut baseline = HashMap::new();
        baseline.insert("status".to_string(), llm_nulls(&["NULL"]));
        let mut refine = HashMap::new();
        refine.insert(
            "status".to_string(),
            LlmDictField {
                label: "Status".to_string(),
                ..Default::default()
            },
        );
        let proposals = null_value_proposals(&baseline, Some(&refine));
        assert_eq!(
            proposals.get("status"),
            Some(&vec!["NULL".to_string()]),
            "a refine pass that omits null_values must not wipe the baseline's sentinels"
        );
    }

    #[test]
    fn two_pass_refine_restating_null_values_overrides_the_baseline() {
        let mut baseline = HashMap::new();
        baseline.insert("status".to_string(), llm_nulls(&["NULL"]));
        let mut refine = HashMap::new();
        refine.insert("status".to_string(), llm_nulls(&["N/A"]));
        let proposals = null_value_proposals(&baseline, Some(&refine));
        assert_eq!(proposals.get("status"), Some(&vec!["N/A".to_string()]));
    }

    #[test]
    fn combine_refuses_llm_supplied_unique_id_for_non_all_unique_field() {
        // Even if a future caller bypasses parse_llm_dictionary_response and
        // hands combine_dictionary_entries an LlmDictField with content_type =
        // "unique_id", combine must refuse to copy it onto a field whose
        // code-derived entry was empty (i.e. not ALL_UNIQUE). Such fields fall
        // through to "unknown" when the flag is on.
        let code_entries = vec![blank_entry("not_unique")];
        let mut llm = HashMap::new();
        llm.insert(
            "not_unique".to_string(),
            LlmDictField {
                label:        "X".to_string(),
                description:  "y".to_string(),
                content_type: "unique_id".to_string(),
                concept:      String::new(),
                role:         String::new(),
                null_values:  Vec::new(),
                gauge_range:  None,
                currency:     None,
                unit:         None,
                aggregation:  None,
                geo_level:    None,
            },
        );
        let combined = combine_dictionary_entries(code_entries, &llm, true);
        assert_eq!(
            combined[0].content_type, "unknown",
            "smuggled LLM 'unique_id' on a non-ALL_UNIQUE field must be rejected and fall back to \
             'unknown'"
        );
    }

    #[test]
    fn parse_gauge_range_shape_validation() {
        // Only a well-formed [min, max] of two finite numbers with min < max survives.
        let names: Vec<String> = ["a", "b", "c", "d", "e", "f"]
            .iter()
            .map(ToString::to_string)
            .collect();
        let resp = r#"{
            "a": {"label":"A","description":"d","gauge_range":[0,100]},
            "b": {"label":"B","description":"d","gauge_range":[100,0]},
            "c": {"label":"C","description":"d","gauge_range":[5]},
            "d": {"label":"D","description":"d"},
            "e": {"label":"E","description":"d","gauge_range":["x","y"]},
            "f": {"label":"F","description":"d","gauge_range":[0,0]}
        }"#;
        let got = parse_llm_dictionary_response(resp, &names, true).unwrap();
        assert_eq!(got["a"].gauge_range, Some([0.0, 100.0]));
        assert_eq!(got["b"].gauge_range, None, "min >= max rejected");
        assert_eq!(got["c"].gauge_range, None, "wrong arity rejected");
        assert_eq!(got["d"].gauge_range, None, "missing key -> None");
        assert_eq!(got["e"].gauge_range, None, "non-numeric rejected");
        assert_eq!(got["f"].gauge_range, None, "min == max rejected");
    }

    #[test]
    fn parse_gauge_range_gated_off_without_infer_content_type() {
        let names = vec!["a".to_string()];
        let resp = r#"{"a":{"label":"A","description":"d","gauge_range":[0,100]}}"#;
        let got = parse_llm_dictionary_response(resp, &names, false).unwrap();
        assert_eq!(got["a"].gauge_range, None);
    }

    /// A numeric MEASURE whose observed [min, max] fits inside the proposed scale keeps it.
    #[test]
    fn parse_llm_dictionary_response_normalizes_currency() {
        // Trimmed, uppercased, and checked against the ISO-4217 register. Anything that is not
        // a real 3-letter code — a symbol, a name, a country code, a non-string — is dropped
        // rather than passed downstream for `verify_currency` to puzzle over.
        let names: Vec<String> = ["a", "b", "c", "d", "e", "f", "g", "h"]
            .iter()
            .map(ToString::to_string)
            .collect();
        let resp = r#"{
            "a": {"label":"A","description":"d","currency":"  usd "},
            "b": {"label":"B","description":"d","currency":"EUR"},
            "c": {"label":"C","description":"d","currency":"US"},
            "d": {"label":"D","description":"d","currency":"usdd"},
            "e": {"label":"E","description":"d","currency":"ZZZ"},
            "f": {"label":"F","description":"d","currency":"$"},
            "g": {"label":"G","description":"d","currency":840},
            "h": {"label":"H","description":"d"}
        }"#;
        let got = parse_llm_dictionary_response(resp, &names, true).unwrap();
        assert_eq!(
            got["a"].currency.as_deref(),
            Some("USD"),
            "trimmed+uppercased"
        );
        assert_eq!(got["b"].currency.as_deref(), Some("EUR"));
        assert_eq!(got["c"].currency, None, "two letters rejected");
        assert_eq!(got["d"].currency, None, "four letters rejected");
        assert_eq!(got["e"].currency, None, "not an ISO-4217 code");
        assert_eq!(got["f"].currency, None, "a symbol is not a code");
        assert_eq!(got["g"].currency, None, "non-string rejected");
        assert_eq!(got["h"].currency, None, "missing key -> None");
    }

    #[test]
    fn parse_geo_level_validates_region_concepts() {
        // Trimmed, ASCII-lower-cased and checked against `DENOMINATOR_REGION_CONCEPTS` — the areal
        // units a per-region denominator can hang on. Folded because the `concept` arm folds
        // before testing `CONCEPT_VOCAB` and these are the SAME tokens; an unfolded `GEO.STATE`
        // would be dropped here while the identical spelling under `concept` was accepted.
        let names: Vec<String> = ["a", "b", "c", "d", "e", "f", "g", "h"]
            .iter()
            .map(ToString::to_string)
            .collect();
        let resp = r#"{
            "a": {"label":"A","description":"d","geo_level":"geo.state"},
            "b": {"label":"B","description":"d","geo_level":"  geo.county_fips  "},
            "c": {"label":"C","description":"d","geo_level":"geo.latitude"},
            "d": {"label":"D","description":"d","geo_level":"geo.street_address"},
            "e": {"label":"E","description":"d","geo_level":"GEO.STATE"},
            "f": {"label":"F","description":"d","geo_level":"measure.population"},
            "g": {"label":"G","description":"d","geo_level":42},
            "h": {"label":"H","description":"d"}
        }"#;
        let got = parse_llm_dictionary_response(resp, &names, true).unwrap();
        assert_eq!(got["a"].geo_level.as_deref(), Some("geo.state"));
        assert_eq!(
            got["b"].geo_level.as_deref(),
            Some("geo.county_fips"),
            "trimmed"
        );
        assert_eq!(
            got["c"].geo_level, None,
            "a latitude points at a spot; it bounds no region and can hold no denominator"
        );
        assert_eq!(
            got["d"].geo_level, None,
            "a street address is not an areal unit"
        );
        assert_eq!(
            got["e"].geo_level.as_deref(),
            Some("geo.state"),
            "ASCII-folded, exactly as the `concept` arm folds before testing `CONCEPT_VOCAB` — \
             the two read the same token space, so one must not reject a spelling the other \
             accepts"
        );
        assert_eq!(
            got["f"].geo_level, None,
            "a measure concept is not a geography"
        );
        assert_eq!(got["g"].geo_level, None, "non-string rejected");
        assert_eq!(got["h"].geo_level, None, "missing key -> None");
    }

    #[test]
    fn parse_geo_level_gated_off_without_infer_content_type() {
        let names = vec!["a".to_string()];
        let resp = r#"{"a":{"label":"A","description":"d","geo_level":"geo.state"}}"#;
        let got = parse_llm_dictionary_response(resp, &names, false).unwrap();
        assert_eq!(got["a"].geo_level, None);
    }

    #[test]
    fn denominator_region_concepts_are_all_in_concept_vocab() {
        // Reachability. `DENOMINATOR_REGION_CONCEPTS` is an ACCEPTANCE list and is deliberately
        // never injected into the prompt — the Geo Level instruction points the model at the
        // Concept list instead, which is what keeps this annotation out of `vocab_fingerprint`.
        // That only holds if everything acceptable is visible there: a token in the acceptance
        // list but absent from `CONCEPT_VOCAB` could never be proposed, so the accepting branch
        // would be dead code that reads as coverage.
        for token in DENOMINATOR_REGION_CONCEPTS {
            assert!(
                CONCEPT_VOCAB.contains(token),
                "{token} is accepted as a geo_level but is not in CONCEPT_VOCAB, so the model is \
                 never shown it and can never propose it"
            );
        }
    }

    /// Build an entry with the given signals, run the merge-path verification, and report whether
    /// the proposed geo level survived.
    fn geo_level_survives(qsv_type: &str, role: &str, concept: &str) -> bool {
        let mut e = blank_entry("q");
        e.r#type = qsv_type.to_string();
        let mut llm = HashMap::new();
        llm.insert(
            "q".to_string(),
            LlmDictField {
                role: role.to_string(),
                concept: concept.to_string(),
                geo_level: Some("geo.state".to_string()),
                ..Default::default()
            },
        );
        combine_dictionary_entries(vec![e], &llm, true)[0]
            .geo_level
            .is_some()
    }

    #[test]
    fn verify_geo_level_requires_a_numeric_measure() {
        // A numeric measure keeps it, whatever the concept — a level is concept-independent, and
        // gating it to `measure.population` would mean revisiting this the moment an area
        // denominator becomes emittable (issue #4525).
        assert!(geo_level_survives(
            "Integer",
            "measure",
            "measure.population"
        ));
        assert!(
            geo_level_survives("Float", "measure", "measure.amount"),
            "not gated to population: an area or household divisor is the same shape"
        );

        // The POSITIVE half of the ladder. Each of these fails a requirement rather than merely
        // not-being-something, which is the distinction roborev 4586 turned on: a gate phrased as
        // "unless obviously wrong" requires nothing, and an x-qsv carrying only a geo_level walks
        // straight through it.
        assert!(
            !geo_level_survives("String", "measure", "measure.population"),
            "a String column NAMES a geography, it is not a quantity measured over one"
        );
        assert!(
            !geo_level_survives("Integer", "dimension", "geo.state"),
            "the column that identifies the region is a dimension; its concept already says so"
        );
        assert!(
            !geo_level_survives("Integer", "identifier", "measure.population"),
            "an identifier is not measured over anything"
        );

        // The ABSENT case, not just the wrong-value case: an entry carrying NO role and NO type
        // signal at all. #4550's fixtures all supplied explicit role/qsv_type and so exercised
        // only the guard that worked, which is how its hole shipped.
        let mut bare = blank_entry("q");
        bare.r#type = String::new();
        let mut llm = HashMap::new();
        llm.insert(
            "q".to_string(),
            LlmDictField {
                geo_level: Some("geo.state".to_string()),
                ..Default::default()
            },
        );
        assert_eq!(
            combine_dictionary_entries(vec![bare], &llm, true)[0].geo_level,
            None,
            "an x-qsv carrying ONLY a geo_level must not survive on the strength of carrying \
             nothing that contradicts it"
        );
    }

    #[test]
    fn two_pass_preserves_baseline_geo_level() {
        // Same rule, same reason as the currency and unit above: the refine prompt never asks for
        // a geo level, so `None` on the refine side means "not restated", NOT "retracted". An
        // unconditional overlay would wipe a verified baseline on every --two-pass run — and with
        // it the `x-qsv.denominator.level` that `verify_denominators` copies from it.
        let mut e = blank_entry("pop");
        e.r#type = "Integer".to_string();
        e.cardinality = 50;
        let mut baseline = HashMap::new();
        baseline.insert(
            "pop".to_string(),
            LlmDictField {
                role: "measure".to_string(),
                concept: "measure.population".to_string(),
                geo_level: Some("geo.state".to_string()),
                ..Default::default()
            },
        );
        let mut refine = HashMap::new();
        refine.insert(
            "pop".to_string(),
            LlmDictField {
                label: "Population".to_string(),
                ..Default::default()
            },
        );
        let got = combine_dictionary_entries_with_baseline(vec![e], &baseline, &refine, true);
        assert_eq!(
            got[0].geo_level.as_deref(),
            Some("geo.state"),
            "a refine pass that does not restate the level must not retract it"
        );
    }

    #[test]
    fn parse_currency_gated_off_without_infer_content_type() {
        let names = vec!["a".to_string()];
        let resp = r#"{"a":{"label":"A","description":"d","currency":"USD"}}"#;
        let got = parse_llm_dictionary_response(resp, &names, false).unwrap();
        assert_eq!(got["a"].currency, None);
    }

    #[test]
    fn parse_llm_dictionary_response_validates_unit_codes() {
        // Trimmed and checked against `UCUM_UNIT_VOCAB` — but deliberately NOT case-folded, unlike
        // the `currency` and `aggregation` arms beside it. UCUM is case-sensitive, so accepting
        // `cel` or `KM` would be inventing codes the standard does not define.
        let names: Vec<String> = ["a", "b", "c", "d", "e", "f", "g", "h"]
            .iter()
            .map(ToString::to_string)
            .collect();
        let resp = r#"{
            "a": {"label":"A","description":"d","unit":"  Cel "},
            "b": {"label":"B","description":"d","unit":"[degF]"},
            "c": {"label":"C","description":"d","unit":"cel"},
            "d": {"label":"D","description":"d","unit":"KM"},
            "e": {"label":"E","description":"d","unit":"°C"},
            "f": {"label":"F","description":"d","unit":"furlong"},
            "g": {"label":"G","description":"d","unit":42},
            "h": {"label":"H","description":"d"}
        }"#;
        let got = parse_llm_dictionary_response(resp, &names, true).unwrap();
        assert_eq!(
            got["a"].unit.as_deref(),
            Some("Cel"),
            "trimmed, and kept in its original case"
        );
        assert_eq!(
            got["b"].unit.as_deref(),
            Some("[degF]"),
            "a bracketed customary code is kept verbatim"
        );
        assert_eq!(
            got["c"].unit, None,
            "UCUM is case-sensitive: `cel` is not `Cel`"
        );
        assert_eq!(
            got["d"].unit, None,
            "UCUM is case-sensitive: `KM` is not `km`"
        );
        assert_eq!(
            got["e"].unit, None,
            "the DISPLAY SYMBOL is not the code — the prompt shows it only as a gloss"
        );
        assert_eq!(
            got["f"].unit, None,
            "an off-table code is dropped, never half-honored"
        );
        assert_eq!(got["g"].unit, None, "non-string rejected");
        assert_eq!(got["h"].unit, None, "missing key -> None");
    }

    #[test]
    fn parse_unit_gated_off_without_infer_content_type() {
        let names = vec!["a".to_string()];
        let resp = r#"{"a":{"label":"A","description":"d","unit":"Cel"}}"#;
        let got = parse_llm_dictionary_response(resp, &names, false).unwrap();
        assert_eq!(got["a"].unit, None);
    }

    #[test]
    fn unit_vocab_list_glosses_only_divergent_symbols() {
        let list = unit_vocab_list();
        assert!(
            list.contains("Cel (°C)"),
            "a code that differs from its symbol is glossed so the model can read it: {list}"
        );
        assert!(list.contains("[mi_i] (mi)"), "{list}");
        assert!(
            !list.contains("km (km)"),
            "an identical symbol must not be repeated back: {list}"
        );
        // every code in the table is accepted by the membership test the parse stage uses, and
        // nothing outside it is
        assert!(UCUM_UNIT_VOCAB.iter().all(|(c, _)| is_ucum_unit(c)));
        assert!(!is_ucum_unit("furlong"));
        assert!(!is_ucum_unit(""), "an empty code is not a unit");
        // no duplicate codes: a repeat would make the injected prompt list ambiguous, and the
        // first-match lookup would silently shadow the second symbol
        let mut codes: Vec<&str> = UCUM_UNIT_VOCAB.iter().map(|(c, _)| *c).collect();
        let n = codes.len();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), n, "duplicate UCUM code in UCUM_UNIT_VOCAB");
    }

    /// Build an entry with the given signals, run the merge-path verification, and report whether
    /// the proposed unit survived. `currency` rides along because `verify_unit`'s money rule reads
    /// the VERIFIED currency, so the two can only be exercised together.
    fn unit_survives(
        qsv_type: &str,
        role: &str,
        concept: &str,
        content_type: &str,
        currency: Option<&str>,
    ) -> bool {
        let mut e = blank_entry("q");
        e.r#type = qsv_type.to_string();
        let mut llm = HashMap::new();
        llm.insert(
            "q".to_string(),
            LlmDictField {
                role: role.to_string(),
                concept: concept.to_string(),
                content_type: content_type.to_string(),
                currency: currency.map(ToString::to_string),
                unit: Some("Cel".to_string()),
                ..Default::default()
            },
        );
        combine_dictionary_entries(vec![e], &llm, true)[0]
            .unit
            .is_some()
    }

    #[test]
    fn verify_unit_requires_non_money_numeric_measure() {
        // a numeric measure keeps it, whatever the concept
        assert!(unit_survives(
            "Float",
            "measure",
            "measure.amount",
            "unknown",
            None
        ));
        assert!(unit_survives("Integer", "measure", "", "unknown", None));
        assert!(
            unit_survives("Float", "measure", "measure.ratio", "unknown", None),
            "unlike `currency`, a physical unit is NOT gated on a money-ish concept — a \
             temperature, a distance and an energy are all `measure.amount`"
        );
        // ...but not a non-numeric column, and not a dimension
        assert!(
            !unit_survives("String", "measure", "measure.amount", "unknown", None),
            "a column of \"km\"/\"mi\" strings NAMES a unit; it is not a quantity in one"
        );
        assert!(!unit_survives("Float", "dimension", "", "category", None));
        // ...and not a MONEY column: for money the currency IS the unit, and a field carrying
        // both hands viz two competing suffixes for one number
        assert!(!unit_survives(
            "Float",
            "measure",
            "measure.money",
            "money",
            Some("USD")
        ));
        // roborev 4573: money identity is what disqualifies a unit, NOT merely the presence of a
        // currency code. The prompt explicitly permits omitting a currency that cannot be
        // determined from the data, so an unambiguously monetary column routinely carries none —
        // and before this it kept a `kg` on an amount of dollars.
        assert!(
            !unit_survives("Float", "measure", "measure.money", "unknown", None),
            "a `measure.money` column with no currency code is still money"
        );
        assert!(
            !unit_survives("Float", "measure", "measure.amount", "money", None),
            "a `money` content type is still money even when `coerce_role_concept` leaves the \
             concept as the admissible generic `measure.amount`"
        );
        // ...but the money test stops there. `measure.amount` ALONE is the concept a temperature,
        // a distance and an energy carry, so it must NOT read as money — this is the assertion
        // that keeps the fix above from swallowing the whole feature.
        assert!(
            unit_survives("Float", "measure", "measure.amount", "unknown", None),
            "`measure.amount` without a money signal is the ordinary physical-quantity case"
        );
        // ORDERING, and the reason `verify_unit` runs AFTER `verify_currency`: a currency the LLM
        // proposed but verification REJECTED (here, a non-money concept) must not suppress a
        // perfectly good unit. Reading the raw proposal instead of the verified value breaks this.
        assert!(
            unit_survives("Float", "measure", "measure.ratio", "unknown", Some("USD")),
            "a currency that verification dropped must not suppress the unit"
        );
    }

    /// Build an entry with the given signals, run the merge-path verification, and report
    /// whether the proposed currency survived.
    fn currency_survives(qsv_type: &str, role: &str, concept: &str, content_type: &str) -> bool {
        let mut e = blank_entry("amt");
        e.r#type = qsv_type.to_string();
        let mut llm = HashMap::new();
        llm.insert(
            "amt".to_string(),
            LlmDictField {
                role: role.to_string(),
                concept: concept.to_string(),
                content_type: content_type.to_string(),
                currency: Some("USD".to_string()),
                ..Default::default()
            },
        );
        combine_dictionary_entries(vec![e], &llm, true)[0]
            .currency
            .is_some()
    }

    #[test]
    fn verify_currency_requires_numeric_measure_money() {
        // the specific concept, the generic one, and the money content_type all qualify.
        assert!(currency_survives(
            "Float",
            "measure",
            "measure.money",
            "unknown"
        ));
        assert!(
            currency_survives("Float", "measure", "measure.amount", "unknown"),
            "dictionaries authored before `measure.money` existed carry `measure.amount` on every \
             money column; hand-adding a currency to one of those must work"
        );
        assert!(currency_survives("Integer", "measure", "", "money"));
        // ...but a non-numeric column, a non-measure, or a non-money quantity does not.
        assert!(
            !currency_survives("String", "measure", "measure.money", "unknown"),
            "a currency CODE column is a dimension (`content_type: currency_code`), not an amount \
             denominated in one"
        );
        assert!(!currency_survives(
            "Float",
            "dimension",
            "measure.money",
            "category"
        ));
        assert!(!currency_survives(
            "Float",
            "measure",
            "measure.ratio",
            "unknown"
        ));
        assert!(!currency_survives(
            "Float",
            "measure",
            "measure.count",
            "unknown"
        ));
    }

    /// Build an entry with the given signals, run the merge-path verification, and report
    /// whether the proposed aggregation survived (issue #4401).
    fn aggregation_survives(qsv_type: &str, role: &str, concept: &str) -> bool {
        let mut e = blank_entry("val");
        e.r#type = qsv_type.to_string();
        let mut llm = HashMap::new();
        llm.insert(
            "val".to_string(),
            LlmDictField {
                role: role.to_string(),
                concept: concept.to_string(),
                aggregation: Some("mean".to_string()),
                ..Default::default()
            },
        );
        combine_dictionary_entries(vec![e], &llm, true)[0]
            .aggregation
            .is_some()
    }

    #[test]
    fn verify_aggregation_requires_a_numeric_measure() {
        assert!(aggregation_survives("Float", "measure", "measure.money"));
        assert!(aggregation_survives("Integer", "measure", "measure.amount"));
        // Deliberately concept-INDEPENDENT: non-additivity is not a property of one namespace.
        // A temperature is `measure.amount`, a rating is a score, a unit price is `measure.money`
        // -- all intensive. Gating on a money-ish concept the way `verify_currency` does would
        // defeat the whole point of a concept-independent signal.
        assert!(aggregation_survives("Float", "measure", "measure.ratio"));
        assert!(aggregation_survives("Integer", "measure", ""));
        // ...but an aggregation verb says nothing about a non-numeric column or a non-measure.
        assert!(
            !aggregation_survives("String", "measure", "measure.money"),
            "summing a String column is not a statement about the data"
        );
        assert!(!aggregation_survives("Float", "dimension", "category.type"));
        assert!(!aggregation_survives(
            "Integer",
            "identifier",
            "id.natural_key"
        ));
        assert!(!aggregation_survives("DateTime", "timestamp", "time.date"));
    }

    fn denom_entry(
        name: &str,
        concept: &str,
        qsv_type: &str,
        role: &str,
        min: &str,
        cardinality: u64,
    ) -> DictionaryEntry {
        let mut entry = blank_entry(name);
        entry.concept = concept.to_string();
        entry.r#type = qsv_type.to_string();
        entry.role = role.to_string();
        entry.min = min.to_string();
        entry.cardinality = cardinality;
        entry
    }

    /// The happy path (issue #4394): one verified `measure.population` column turns every
    /// region column with enough cardinality into a rate-map candidate.
    #[test]
    fn verify_denominators_hints_region_columns_from_a_lone_population() {
        let mut entries = vec![
            denom_entry(
                "county_fips",
                "geo.county_fips",
                "String",
                "dimension",
                "",
                100,
            ),
            // 50 distinct states cannot carry a 95-valued per-county population constantly, so
            // the cardinality rule correctly refuses this one.
            denom_entry("state", "geo.state", "String", "dimension", "", 50),
            denom_entry(
                "population",
                "measure.population",
                "Integer",
                "measure",
                "0",
                95,
            ),
            denom_entry("revenue", "measure.amount", "Float", "measure", "0", 900),
        ];
        verify_denominators(&mut entries);
        assert_eq!(entries[0].denominator.as_deref(), Some("population"));
        assert_eq!(
            entries[1].denominator, None,
            "a region with FEWER distinct values than the denominator cannot hold it constant"
        );
        assert_eq!(
            entries[2].denominator, None,
            "the population column is not itself a region"
        );
        assert_eq!(
            entries[3].denominator, None,
            "a non-region measure is never hinted"
        );
    }

    /// The discriminating case, and the reason rule 3 takes the SMALLEST qualifying cardinality
    /// rather than every column that clears the candidate's. A bare `cardinality >= candidate`
    /// test hints `county_fips` here, and viz's constant-within-region check does NOT catch it —
    /// a state population really is constant within each of its counties — so the map would
    /// silently divide county counts by state populations.
    #[test]
    fn verify_denominators_prefers_the_nearest_enclosing_region() {
        let mut entries = vec![
            denom_entry(
                "county_fips",
                "geo.county_fips",
                "String",
                "dimension",
                "",
                3143,
            ),
            denom_entry("state", "geo.state", "String", "dimension", "", 50),
            denom_entry(
                "state_pop",
                "measure.population",
                "Integer",
                "measure",
                "0",
                50,
            ),
        ];
        verify_denominators(&mut entries);
        assert_eq!(
            entries[1].denominator.as_deref(),
            Some("state_pop"),
            "the state population belongs to the state column"
        );
        assert_eq!(
            entries[0].denominator, None,
            "a coarser denominator must not be hinted onto a finer region — county counts over \
             state populations is a confidently wrong rate map"
        );
    }

    /// The `>=` half of rule 3 still earns its keep: a per-county population with duplicate
    /// values has FEWER distinct values than there are counties, and an equality test would
    /// refuse the flagship dataset. With no coarser region present, the tied column is still the
    /// nearest enclosing one.
    #[test]
    fn verify_denominators_tolerates_ties_in_the_denominator() {
        let mut entries = vec![
            denom_entry(
                "county_fips",
                "geo.county_fips",
                "String",
                "dimension",
                "",
                3143,
            ),
            denom_entry("pop", "measure.population", "Integer", "measure", "0", 3140),
        ];
        verify_denominators(&mut entries);
        assert_eq!(
            entries[0].denominator.as_deref(),
            Some("pop"),
            "3140 distinct populations across 3143 counties is ties, not a coarser geography"
        );
    }

    /// Ambiguity is a refusal, not a best guess — the discipline the county-name resolver
    /// settled on (issue #4417). A wrong divisor draws a confident, wrong rate map.
    #[test]
    fn verify_denominators_refuses_two_population_columns() {
        let mut entries = vec![
            denom_entry("zip", "geo.zip_code", "String", "dimension", "", 500),
            denom_entry(
                "pop_2020",
                "measure.population",
                "Integer",
                "measure",
                "0",
                480,
            ),
            denom_entry(
                "pop_2010",
                "measure.population",
                "Integer",
                "measure",
                "0",
                470,
            ),
        ];
        verify_denominators(&mut entries);
        assert!(
            entries.iter().all(|e| e.denominator.is_none()),
            "two population-shaped columns make the divisor a guess; emit nothing"
        );
    }

    /// Every candidate gate, one column at a time. Each of these is the ONLY population-tagged
    /// column in its dictionary, so a hint appears if and only if the gate passes.
    #[test]
    fn verify_denominators_rejects_unverifiable_candidates() {
        // (candidate entry, why it must be rejected)
        let bad = [
            (
                denom_entry("pop", "measure.population", "String", "measure", "0", 90),
                "a non-numeric column cannot divide",
            ),
            (
                denom_entry("pop", "measure.population", "Integer", "dimension", "0", 90),
                "role must be measure",
            ),
            (
                denom_entry("pop", "measure.population", "Integer", "measure", "-5", 90),
                "a population cannot be negative",
            ),
            (
                denom_entry("pop", "measure.population", "Integer", "measure", "", 90),
                "an unparseable min cannot be shown non-negative",
            ),
            (
                // viz resolves the hint by EXACT match on the stats field name after trimming
                // the JSON string, so an untrimmed name could never resolve.
                denom_entry(" pop ", "measure.population", "Integer", "measure", "0", 90),
                "an untrimmed name would emit a hint viz can never resolve",
            ),
            (
                denom_entry("pop", "measure.count", "Integer", "measure", "0", 90),
                "only measure.population is a denominator candidate",
            ),
            (
                // deliberately NOT wired in until a per-field unit annotation exists (#4525)
                denom_entry("land_area", "measure.area", "Float", "measure", "0", 90),
                "measure.area has no unit source yet, so it is not emitted",
            ),
        ];
        for (candidate, why) in bad {
            let mut entries = vec![
                denom_entry(
                    "county_fips",
                    "geo.county_fips",
                    "String",
                    "dimension",
                    "",
                    100,
                ),
                candidate,
            ];
            verify_denominators(&mut entries);
            assert_eq!(entries[0].denominator, None, "{why}");
        }

        // the same fixture with every gate satisfied DOES hint, so the assertions above are
        // testing the gates rather than a permanently-empty result
        let mut ok = vec![
            denom_entry(
                "county_fips",
                "geo.county_fips",
                "String",
                "dimension",
                "",
                100,
            ),
            denom_entry("pop", "measure.population", "Integer", "measure", "0", 90),
        ];
        verify_denominators(&mut ok);
        assert_eq!(ok[0].denominator.as_deref(), Some("pop"));
    }

    /// Only concepts that name a boundary region get a hint. Most `geo.*` concepts key no
    /// polygon, which is why the list is explicit rather than a `geo.` prefix test.
    #[test]
    fn verify_denominators_only_hints_region_concepts() {
        let mut entries = vec![
            denom_entry("lat", "geo.latitude", "Float", "measure", "", 900),
            denom_entry("addr", "geo.street_address", "String", "dimension", "", 900),
            denom_entry("city", "geo.city", "String", "dimension", "", 900),
            denom_entry("pop", "measure.population", "Integer", "measure", "0", 90),
        ];
        verify_denominators(&mut entries);
        assert_eq!(entries[0].denominator, None, "a latitude keys no polygon");
        assert_eq!(entries[1].denominator, None, "an address keys no polygon");
        assert_eq!(
            entries[2].denominator.as_deref(),
            Some("pop"),
            "a city IS a region candidate — viz unions geocodable city columns in"
        );
    }

    /// The pass is the field's SOLE writer, so a value carried in by a cached or round-tripped
    /// entry never survives a run whose concepts no longer justify it.
    #[test]
    fn verify_denominators_clears_a_stale_hint() {
        let mut entries = vec![
            denom_entry(
                "county_fips",
                "geo.county_fips",
                "String",
                "dimension",
                "",
                100,
            ),
            denom_entry("revenue", "measure.amount", "Float", "measure", "0", 900),
        ];
        entries[0].denominator = Some("population".to_string());
        entries[1].denominator = Some("population".to_string());
        verify_denominators(&mut entries);
        assert!(
            entries.iter().all(|e| e.denominator.is_none()),
            "no measure.population column remains, so no hint may survive"
        );
    }

    #[test]
    fn verify_denominators_carries_the_candidates_level() {
        // issue #4571: the level is the DENOMINATOR column's, copied onto every region column that
        // gets the hint. It is the only declared signal of the geography a denominator describes,
        // and the reason it exists is that the region set below cannot be told apart from a
        // correct one by counting anything.
        let mut entries = vec![
            denom_entry(
                "county_fips",
                "geo.county_fips",
                "String",
                "dimension",
                "",
                3143,
            ),
            denom_entry("state", "geo.state", "String", "dimension", "", 50),
            denom_entry(
                "state_pop",
                "measure.population",
                "Integer",
                "measure",
                "0",
                50,
            ),
        ];
        entries[2].geo_level = Some("geo.state".to_string());
        verify_denominators(&mut entries);

        assert_eq!(
            entries[1].denominator.as_deref(),
            Some("state_pop"),
            "fixture check: the hint must land on `state`, or this test asserts nothing"
        );
        assert_eq!(
            entries[1].denominator_geo_level.as_deref(),
            Some("geo.state"),
            "the region carrying the hint must also carry the denominator's declared level"
        );
        assert_eq!(
            entries[0].denominator_geo_level, None,
            "a region that got no hint must get no level either"
        );
        assert_eq!(
            entries[2].denominator_geo_level, None,
            "the denominator column keeps its own `geo_level`; it does not gain a \
             `denominator_geo_level`, which is a statement about a DIFFERENT column"
        );
        assert_eq!(
            entries[2].geo_level.as_deref(),
            Some("geo.state"),
            "the source annotation is read, not moved"
        );
    }

    #[test]
    fn verify_denominators_omits_the_level_when_none_was_declared() {
        // The level is optional and its absence must stay invisible: a dictionary whose model
        // proposed no level has to emit exactly what it emitted before #4571.
        let mut entries = vec![
            denom_entry("state", "geo.state", "String", "dimension", "", 50),
            denom_entry(
                "state_pop",
                "measure.population",
                "Integer",
                "measure",
                "0",
                50,
            ),
        ];
        verify_denominators(&mut entries);
        assert_eq!(entries[0].denominator.as_deref(), Some("state_pop"));
        assert_eq!(
            entries[0].denominator_geo_level, None,
            "no declared level means no level on the hint — not a guessed one"
        );
    }

    #[test]
    fn verify_denominators_clears_a_stale_level() {
        // The sole-writer property, for the level as well as the hint. `denominator_geo_level` is
        // `#[serde(default)]`, so a cached or round-tripped entry can arrive carrying one; if the
        // clearing pass missed it, a region would advertise the geography of a denominator it no
        // longer has — worse than the hint alone going stale, because a consumer checks the level
        // to decide whether the rate is honest.
        let mut entries = vec![
            denom_entry(
                "county_fips",
                "geo.county_fips",
                "String",
                "dimension",
                "",
                100,
            ),
            denom_entry("revenue", "measure.amount", "Float", "measure", "0", 900),
        ];
        entries[0].denominator = Some("population".to_string());
        entries[0].denominator_geo_level = Some("geo.state".to_string());
        verify_denominators(&mut entries);
        assert!(
            entries.iter().all(|e| e.denominator.is_none()),
            "no measure.population column remains, so no hint may survive"
        );
        assert!(
            entries.iter().all(|e| e.denominator_geo_level.is_none()),
            "and no level may survive its hint"
        );
    }

    #[test]
    fn parse_rejects_an_off_vocab_aggregation() {
        let resp = r#"{
            "good": {"label":"G","description":"d","role":"measure","aggregation":"MEAN"},
            "padded": {"label":"P","description":"d","role":"measure","aggregation":"  sum  "},
            "bogus": {"label":"B","description":"d","role":"measure","aggregation":"average"},
            "none": {"label":"N","description":"d","role":"measure"}
        }"#;
        let cols = ["good", "padded", "bogus", "none"].map(String::from);
        let got = parse_llm_dictionary_response(resp, &cols, true).unwrap();
        // trimmed + lower-cased into the vocabulary
        assert_eq!(got["good"].aggregation.as_deref(), Some("mean"));
        assert_eq!(got["padded"].aggregation.as_deref(), Some("sum"));
        // "average" is not an AGG_VOCAB token -- dropped rather than guessed at
        assert_eq!(got["bogus"].aggregation, None);
        assert_eq!(got["none"].aggregation, None);
    }

    #[test]
    fn two_pass_preserves_baseline_aggregation() {
        // Same rule as the currency: the refine pass omitting an aggregation means "not
        // re-stated", NOT "retracted". An unconditional overlay would wipe a verified baseline
        // value on every --two-pass run.
        let mut e = blank_entry("unit_price");
        e.r#type = "Float".to_string();
        let mut baseline = HashMap::new();
        baseline.insert(
            "unit_price".to_string(),
            LlmDictField {
                role: "measure".to_string(),
                concept: "measure.money".to_string(),
                aggregation: Some("mean".to_string()),
                ..Default::default()
            },
        );
        let mut refine = HashMap::new();
        refine.insert(
            "unit_price".to_string(),
            LlmDictField {
                label: "Unit Price".to_string(),
                role: "measure".to_string(),
                ..Default::default()
            },
        );
        let out = combine_dictionary_entries_with_baseline(vec![e], &baseline, &refine, true);
        assert_eq!(out[0].aggregation.as_deref(), Some("mean"));
    }

    #[test]
    fn two_pass_preserves_baseline_currency() {
        // The refine prompt never asks for a currency, so its `None` means "not re-stated",
        // NOT "retracted". Taking it unconditionally would wipe the first pass's verified
        // currency on every --two-pass run.
        let mut e = blank_entry("spent");
        e.r#type = "Float".to_string();
        let mut baseline = HashMap::new();
        baseline.insert(
            "spent".to_string(),
            LlmDictField {
                role: "measure".to_string(),
                concept: "measure.money".to_string(),
                currency: Some("USD".to_string()),
                ..Default::default()
            },
        );
        let mut refine = HashMap::new();
        refine.insert(
            "spent".to_string(),
            LlmDictField {
                label: "Total Spent".to_string(),
                ..Default::default()
            },
        );
        let out =
            combine_dictionary_entries_with_baseline(vec![e.clone()], &baseline, &refine, true);
        assert_eq!(out[0].currency.as_deref(), Some("USD"));

        // ...but a refine pass that DOES restate one overrides the baseline.
        let mut refine2 = HashMap::new();
        refine2.insert(
            "spent".to_string(),
            LlmDictField {
                currency: Some("EUR".to_string()),
                ..Default::default()
            },
        );
        let out2 = combine_dictionary_entries_with_baseline(vec![e], &baseline, &refine2, true);
        assert_eq!(out2[0].currency.as_deref(), Some("EUR"));
    }

    #[test]
    fn money_field_with_a_rejected_currency_still_drops_its_unit() {
        // roborev 4573, end-to-end through the real parse stage rather than a hand-built
        // `LlmDictField`: an off-ISO-register currency is dropped by
        // `parse_llm_dictionary_response`, so the entry reaches `verify_unit` as money carrying NO
        // code. That is precisely the case the old `currency.is_none()` test let through.
        let names = vec!["spent".to_string()];
        let resp = r#"{"spent":{"label":"Spent","description":"d","role":"measure",
            "concept":"measure.money","content_type":"money","currency":"ZZZ","unit":"kg"}}"#;
        let llm = parse_llm_dictionary_response(resp, &names, true).unwrap();
        assert_eq!(
            llm["spent"].currency, None,
            "precondition: an off-register code is dropped at parse"
        );
        assert_eq!(
            llm["spent"].unit.as_deref(),
            Some("kg"),
            "precondition: the unit itself is a valid UCUM code, so only the SEMANTIC check can \
             reject it"
        );
        let mut e = blank_entry("spent");
        e.r#type = "Float".to_string();
        let out = combine_dictionary_entries(vec![e], &llm, true);
        assert_eq!(out[0].currency, None);
        assert_eq!(
            out[0].unit, None,
            "a monetary column must not emit `x-qsv.unit: kg` just because its currency was \
             rejected"
        );
    }

    #[test]
    fn two_pass_preserves_baseline_unit() {
        // Same rule, same reason as the currency above: the refine prompt never asks for a unit,
        // so its `None` means "not re-stated", NOT "retracted". An unconditional assignment would
        // wipe the first pass's verified unit on every --two-pass run.
        let mut e = blank_entry("temp");
        e.r#type = "Float".to_string();
        let mut baseline = HashMap::new();
        baseline.insert(
            "temp".to_string(),
            LlmDictField {
                role: "measure".to_string(),
                concept: "measure.amount".to_string(),
                unit: Some("Cel".to_string()),
                ..Default::default()
            },
        );
        let mut refine = HashMap::new();
        refine.insert(
            "temp".to_string(),
            LlmDictField {
                label: "Air Temperature".to_string(),
                ..Default::default()
            },
        );
        let out =
            combine_dictionary_entries_with_baseline(vec![e.clone()], &baseline, &refine, true);
        assert_eq!(out[0].unit.as_deref(), Some("Cel"));

        // ...but a refine pass that DOES restate one overrides the baseline.
        let mut refine2 = HashMap::new();
        refine2.insert(
            "temp".to_string(),
            LlmDictField {
                unit: Some("[degF]".to_string()),
                ..Default::default()
            },
        );
        let out2 = combine_dictionary_entries_with_baseline(vec![e], &baseline, &refine2, true);
        assert_eq!(out2[0].unit.as_deref(), Some("[degF]"));
    }

    #[test]
    fn combine_keeps_gauge_range_for_measure_when_observed_fits() {
        let mut e = blank_entry("score");
        e.r#type = "Float".to_string();
        e.min = "10".to_string();
        e.max = "90".to_string();
        let mut llm = HashMap::new();
        llm.insert(
            "score".to_string(),
            LlmDictField {
                role: "measure".to_string(),
                gauge_range: Some([0.0, 100.0]),
                ..Default::default()
            },
        );
        let out = combine_dictionary_entries(vec![e], &llm, true);
        assert_eq!(out[0].role, "measure");
        assert_eq!(out[0].gauge_range, Some([0.0, 100.0]));
    }

    /// A range the observed data spills past is DROPPED (a misleading gauge is worse than none).
    #[test]
    fn combine_drops_gauge_range_when_observed_exceeds_scale() {
        let mut e = blank_entry("pct");
        e.r#type = "Float".to_string();
        e.min = "10".to_string();
        e.max = "90".to_string(); // spills past [0, 50]
        let mut llm = HashMap::new();
        llm.insert(
            "pct".to_string(),
            LlmDictField {
                role: "measure".to_string(),
                gauge_range: Some([0.0, 50.0]),
                ..Default::default()
            },
        );
        let out = combine_dictionary_entries(vec![e], &llm, true);
        assert_eq!(out[0].gauge_range, None);
    }

    /// A gauge on a non-measure (dimension) is DROPPED regardless of the numbers.
    #[test]
    fn combine_drops_gauge_range_for_non_measure() {
        let e = blank_entry("category"); // String -> coerces to dimension
        let mut llm = HashMap::new();
        llm.insert(
            "category".to_string(),
            LlmDictField {
                role: "dimension".to_string(),
                gauge_range: Some([0.0, 100.0]),
                ..Default::default()
            },
        );
        let out = combine_dictionary_entries(vec![e], &llm, true);
        assert_eq!(out[0].role, "dimension");
        assert_eq!(out[0].gauge_range, None);
    }

    /// A String column the LLM mis-tags `role: measure` must NOT keep a gauge, even when
    /// its lexicographic min/max happen to parse as floats (roborev #3606).
    #[test]
    fn combine_drops_gauge_range_for_non_numeric_type() {
        let mut e = blank_entry("code"); // r#type stays "String"
        e.min = "10".to_string(); // numeric-looking strings that parse as f64
        e.max = "90".to_string();
        let mut llm = HashMap::new();
        llm.insert(
            "code".to_string(),
            LlmDictField {
                role: "measure".to_string(),
                gauge_range: Some([0.0, 100.0]),
                ..Default::default()
            },
        );
        let out = combine_dictionary_entries(vec![e], &llm, true);
        assert_eq!(out[0].r#type, "String");
        assert_eq!(
            out[0].gauge_range, None,
            "a non-numeric column must not emit a gauge even if role==measure"
        );
    }

    #[test]
    fn parse_llm_response_drops_out_of_vocab_content_type() {
        // An out-of-vocabulary token is left empty by parsing; combine_dictionary_entries
        // is what coerces it to "unknown".
        let json = r#"{
            "mystery": {"label": "X", "description": "y", "content_type": "made_up_token"}
        }"#;
        let fields = vec!["mystery".to_string()];
        let parsed = parse_llm_dictionary_response(json, &fields, true).unwrap();
        assert!(parsed.get("mystery").unwrap().content_type.is_empty());
    }

    #[test]
    fn normalize_duration_token_handles_all_forms() {
        // Bare token is the trivial accept.
        assert_eq!(
            normalize_duration_token("duration").as_deref(),
            Some("duration")
        );
        // Well-formed positive integer suffix: preserved verbatim.
        assert_eq!(
            normalize_duration_token("duration:3600").as_deref(),
            Some("duration:3600")
        );
        // Whitespace around the number is tolerated.
        assert_eq!(
            normalize_duration_token("duration: 18000").as_deref(),
            Some("duration:18000")
        );
        // Malformed suffixes degrade gracefully to bare "duration" rather
        // than dropping the classification entirely — the LLM picked
        // "duration" correctly, only the cap is bad.
        assert_eq!(
            normalize_duration_token("duration:0").as_deref(),
            Some("duration")
        );
        assert_eq!(
            normalize_duration_token("duration:-5").as_deref(),
            Some("duration")
        );
        assert_eq!(
            normalize_duration_token("duration:abc").as_deref(),
            Some("duration")
        );
        assert_eq!(
            normalize_duration_token("duration:").as_deref(),
            Some("duration")
        );
        // Non-duration tokens return None so the caller falls through to
        // the regular vocab check.
        assert_eq!(normalize_duration_token("time"), None);
        assert_eq!(normalize_duration_token("email"), None);
        assert_eq!(normalize_duration_token(""), None);
    }

    #[test]
    fn parse_llm_response_accepts_duration_suffix() {
        let json = r#"{
            "elapsed":    {"label": "E", "description": "d", "content_type": "duration:3600"},
            "race_time":  {"label": "R", "description": "d", "content_type": "Duration: 18000"},
            "bare":       {"label": "B", "description": "d", "content_type": "duration"},
            "bad_cap":    {"label": "X", "description": "d", "content_type": "duration:0"},
            "bad_suffix": {"label": "Y", "description": "d", "content_type": "duration:abc"}
        }"#;
        let fields = vec![
            "elapsed".to_string(),
            "race_time".to_string(),
            "bare".to_string(),
            "bad_cap".to_string(),
            "bad_suffix".to_string(),
        ];
        let parsed = parse_llm_dictionary_response(json, &fields, true).unwrap();
        assert_eq!(parsed.get("elapsed").unwrap().content_type, "duration:3600");
        // Casing + inner whitespace normalized.
        assert_eq!(
            parsed.get("race_time").unwrap().content_type,
            "duration:18000"
        );
        assert_eq!(parsed.get("bare").unwrap().content_type, "duration");
        // Malformed suffix collapses to bare "duration" rather than empty.
        assert_eq!(parsed.get("bad_cap").unwrap().content_type, "duration");
        assert_eq!(parsed.get("bad_suffix").unwrap().content_type, "duration");
    }

    #[test]
    fn parse_llm_response_missing_content_type_is_empty() {
        // A missing content_type key is left empty by parsing; combine_dictionary_entries
        // coerces it to "unknown" when the flag is set.
        let json = r#"{ "f": {"label": "F", "description": "d"} }"#;
        let fields = vec!["f".to_string()];
        let parsed = parse_llm_dictionary_response(json, &fields, true).unwrap();
        assert!(parsed.get("f").unwrap().content_type.is_empty());
    }

    #[test]
    fn combine_copies_content_type_onto_entry() {
        let code_entries = vec![blank_entry("col_a"), blank_entry("col_b")];
        let mut llm = HashMap::new();
        llm.insert(
            "col_a".to_string(),
            LlmDictField {
                label:        "A".to_string(),
                description:  "desc a".to_string(),
                content_type: "city".to_string(),
                concept:      String::new(),
                role:         String::new(),
                null_values:  Vec::new(),
                gauge_range:  None,
                currency:     None,
                unit:         None,
                aggregation:  None,
                geo_level:    None,
            },
        );
        // infer_content_type = false: pure copy, no "unknown" coercion.
        let combined = combine_dictionary_entries(code_entries, &llm, false);
        assert_eq!(combined[0].label, "A");
        assert_eq!(combined[0].description, "desc a");
        assert_eq!(combined[0].content_type, "city");
        // col_b had no LLM entry, so its content_type stays empty when the flag is off.
        assert!(combined[1].content_type.is_empty());
    }

    #[test]
    fn combine_fills_unknown_for_empty_content_type_when_flag_on() {
        // With --infer-content-type set, every entry must end up with a non-empty
        // content_type: a valid token is kept; a field the LLM left empty (e.g. an
        // out-of-vocab token dropped by parsing) or omitted entirely falls back to "unknown".
        let code_entries = vec![
            blank_entry("kept"),
            blank_entry("emptied"),
            blank_entry("omitted"),
        ];
        let mut llm = HashMap::new();
        llm.insert(
            "kept".to_string(),
            LlmDictField {
                label:        "K".to_string(),
                description:  "d".to_string(),
                content_type: "city".to_string(),
                concept:      String::new(),
                role:         String::new(),
                null_values:  Vec::new(),
                gauge_range:  None,
                currency:     None,
                unit:         None,
                aggregation:  None,
                geo_level:    None,
            },
        );
        llm.insert(
            "emptied".to_string(),
            LlmDictField {
                label:        "E".to_string(),
                description:  "d".to_string(),
                content_type: String::new(),
                concept:      String::new(),
                role:         String::new(),
                null_values:  Vec::new(),
                gauge_range:  None,
                currency:     None,
                unit:         None,
                aggregation:  None,
                geo_level:    None,
            },
        );
        // "omitted" is intentionally absent from the LLM map.
        let combined = combine_dictionary_entries(code_entries, &llm, true);
        assert_eq!(combined[0].content_type, "city");
        assert_eq!(combined[1].content_type, "unknown");
        assert_eq!(combined[2].content_type, "unknown");
    }

    #[test]
    fn combine_preserves_preset_unique_id_over_llm_value() {
        // generate_code_based_dictionary stamps "unique_id" deterministically on
        // ALL_UNIQUE fields; combine_dictionary_entries must keep that value even
        // when the LLM returned a different (in-vocab) token for the same field.
        let mut preset = blank_entry("pk");
        preset.content_type = "unique_id".to_string();
        let code_entries = vec![preset, blank_entry("other")];
        let mut llm = HashMap::new();
        llm.insert(
            "pk".to_string(),
            LlmDictField {
                label:        "Primary Key".to_string(),
                description:  "row identifier".to_string(),
                content_type: "uuid".to_string(),
                concept:      String::new(),
                role:         String::new(),
                null_values:  Vec::new(),
                gauge_range:  None,
                currency:     None,
                unit:         None,
                aggregation:  None,
                geo_level:    None,
            },
        );
        llm.insert(
            "other".to_string(),
            LlmDictField {
                label:        "Other".to_string(),
                description:  "city field".to_string(),
                content_type: "city".to_string(),
                concept:      String::new(),
                role:         String::new(),
                null_values:  Vec::new(),
                gauge_range:  None,
                currency:     None,
                unit:         None,
                aggregation:  None,
                geo_level:    None,
            },
        );
        let combined = combine_dictionary_entries(code_entries, &llm, true);
        // Deterministic "unique_id" wins over the LLM's "uuid".
        assert_eq!(combined[0].content_type, "unique_id");
        // Label/Description still flow through from the LLM.
        assert_eq!(combined[0].label, "Primary Key");
        assert_eq!(combined[0].description, "row identifier");
        // Non-ALL_UNIQUE field gets the LLM's token unchanged.
        assert_eq!(combined[1].content_type, "city");
    }

    #[test]
    fn generate_marks_all_unique_field_as_unique_id() {
        // Field "id" has the <ALL_UNIQUE> sentinel in its frequency table, so
        // when infer_content_type is on, generate_code_based_dictionary must
        // pre-set its content_type to "unique_id". The peer field "category"
        // has a normal frequency distribution and must stay empty.
        let stats = vec![
            StatsRecord {
                field:       "id".to_string(),
                r#type:      "Integer".to_string(),
                cardinality: 1000,
                nullcount:   0,
                min:         "1".to_string(),
                max:         "1000".to_string(),
                addl_cols:   IndexMap::new(),
            },
            StatsRecord {
                field:       "category".to_string(),
                r#type:      "String".to_string(),
                cardinality: 2,
                nullcount:   0,
                min:         "a".to_string(),
                max:         "b".to_string(),
                addl_cols:   IndexMap::new(),
            },
        ];
        let frequencies = vec![
            FrequencyRecord {
                field:      "id".to_string(),
                value:      "<ALL_UNIQUE>".to_string(),
                count:      1000,
                percentage: 100.0,
                rank:       1.0,
            },
            FrequencyRecord {
                field:      "category".to_string(),
                value:      "a".to_string(),
                count:      600,
                percentage: 60.0,
                rank:       1.0,
            },
            FrequencyRecord {
                field:      "category".to_string(),
                value:      "b".to_string(),
                count:      400,
                percentage: 40.0,
                rank:       2.0,
            },
        ];
        let entries = generate_code_based_dictionary(&stats, &frequencies, 10, 5, 25, &[], true);
        assert_eq!(entries[0].name, "id");
        assert_eq!(entries[0].content_type, "unique_id");
        assert_eq!(entries[1].name, "category");
        assert!(
            entries[1].content_type.is_empty(),
            "non-ALL_UNIQUE field must leave content_type empty for LLM fill"
        );
    }

    #[test]
    fn generate_does_not_mark_an_all_unique_float_as_unique_id() {
        // A full-precision continuous measure is all-unique as a matter of course; it is not a
        // key. The Integer twin (same structural ALL_UNIQUE frequency) still is, so the exemption
        // is by type and not a side effect of the frequency shape.
        let stat = |field: &str, r#type: &str| StatsRecord {
            field:       field.to_string(),
            r#type:      r#type.to_string(),
            cardinality: 500,
            nullcount:   0,
            min:         "1".to_string(),
            max:         "99".to_string(),
            addl_cols:   IndexMap::new(),
        };
        let all_unique = |field: &str| FrequencyRecord {
            field:      field.to_string(),
            value:      "<ALL_UNIQUE>".to_string(),
            count:      500,
            percentage: 100.0,
            rank:       1.0,
        };
        let stats = vec![stat("price", "Float"), stat("id", "Integer")];
        let frequencies = vec![all_unique("price"), all_unique("id")];
        let entries = generate_code_based_dictionary(&stats, &frequencies, 10, 5, 25, &[], true);
        assert!(
            !entries[0].is_unique_id,
            "an all-unique Float must not be a unique id"
        );
        assert!(entries[0].content_type.is_empty());
        assert!(entries[0].role.is_empty());
        assert!(entries[0].concept.is_empty());
        assert!(
            entries[1].is_unique_id,
            "an all-unique Integer is still a unique id"
        );
        assert_eq!(entries[1].content_type, "unique_id");
    }

    #[test]
    fn generate_does_not_mark_truncated_frequency_as_unique_id() {
        // Truncated/custom frequency (e.g. `--limit 1 --no-other`) emits a single top
        // row whose `count` happens to equal the column cardinality, but `percentage`
        // is below 100 because the column is NOT unique. The structural detector must
        // require percentage == 100, so neither content_type nor is_unique_id is set.
        let stats = vec![StatsRecord {
            field:       "code".to_string(),
            r#type:      "String".to_string(),
            cardinality: 3,
            nullcount:   0,
            min:         "a".to_string(),
            max:         "c".to_string(),
            addl_cols:   IndexMap::new(),
        }];
        // Single emitted row: count(3) == cardinality(3) but percentage 30 (< 100),
        // i.e. the top value covers 3 of ~10 rows; the rest were truncated.
        let frequencies = vec![FrequencyRecord {
            field:      "code".to_string(),
            value:      "a".to_string(),
            count:      3,
            percentage: 30.0,
            rank:       1.0,
        }];
        let entries = generate_code_based_dictionary(&stats, &frequencies, 10, 5, 25, &[], true);
        assert_eq!(entries[0].name, "code");
        assert!(
            !entries[0].is_unique_id,
            "truncated single-row frequency with percentage < 100 must not be a unique id"
        );
        assert!(
            entries[0].content_type.is_empty(),
            "truncated single-row frequency must not be stamped unique_id"
        );
    }

    #[test]
    fn generate_skips_unique_id_when_infer_content_type_off() {
        // When --infer-content-type is OFF, the content_type column is suppressed
        // entirely, so we must not pre-set "unique_id" even for ALL_UNIQUE fields.
        let stats = vec![StatsRecord {
            field:       "id".to_string(),
            r#type:      "Integer".to_string(),
            cardinality: 100,
            nullcount:   0,
            min:         "1".to_string(),
            max:         "100".to_string(),
            addl_cols:   IndexMap::new(),
        }];
        let frequencies = vec![FrequencyRecord {
            field:      "id".to_string(),
            value:      "<ALL_UNIQUE>".to_string(),
            count:      100,
            percentage: 100.0,
            rank:       1.0,
        }];
        let entries = generate_code_based_dictionary(&stats, &frequencies, 10, 5, 25, &[], false);
        assert!(entries[0].content_type.is_empty());
    }

    #[test]
    fn generate_does_not_mislabel_constant_field_with_all_unique_value() {
        // Pathological: a field whose only value is literally the string
        // "<ALL_UNIQUE>". qsv frequency emits a single row with value=
        // "<ALL_UNIQUE>" and count==row_count, but stats.cardinality==1.
        // Structural detection (count == cardinality, cardinality > 1)
        // correctly excludes this.
        let stats = vec![StatsRecord {
            field:       "weird".to_string(),
            r#type:      "String".to_string(),
            cardinality: 1,
            nullcount:   0,
            min:         "<ALL_UNIQUE>".to_string(),
            max:         "<ALL_UNIQUE>".to_string(),
            addl_cols:   IndexMap::new(),
        }];
        let frequencies = vec![FrequencyRecord {
            field:      "weird".to_string(),
            value:      "<ALL_UNIQUE>".to_string(),
            count:      500,
            percentage: 100.0,
            rank:       1.0,
        }];
        let entries = generate_code_based_dictionary(&stats, &frequencies, 10, 5, 25, &[], true);
        assert!(
            entries[0].content_type.is_empty(),
            "a constant-value field whose value happens to be the string '<ALL_UNIQUE>' must NOT \
             be classified as unique_id"
        );
    }

    #[test]
    fn generate_detects_unique_id_with_custom_all_unique_text() {
        // If qsv frequency was run with `--all-unique-text` set to a custom
        // string (e.g. "<UNIQUE>"), the sentinel row's text differs but the
        // structural invariant (one row, count == cardinality, cardinality > 1,
        // no nulls) still holds. Detection must succeed regardless of the
        // sentinel text.
        let stats = vec![StatsRecord {
            field:       "pk".to_string(),
            r#type:      "Integer".to_string(),
            cardinality: 250,
            nullcount:   0,
            min:         "1".to_string(),
            max:         "250".to_string(),
            addl_cols:   IndexMap::new(),
        }];
        let frequencies = vec![FrequencyRecord {
            field:      "pk".to_string(),
            value:      "<UNIQUE>".to_string(), // user-customized sentinel text
            count:      250,
            percentage: 100.0,
            rank:       1.0,
        }];
        let entries = generate_code_based_dictionary(&stats, &frequencies, 10, 5, 25, &[], true);
        assert_eq!(
            entries[0].content_type, "unique_id",
            "text-independent detection must classify ALL_UNIQUE even when frequency's sentinel \
             text was customized"
        );
    }

    #[test]
    fn generate_does_not_misclassify_high_cardinality_as_unique_id() {
        // HIGH_CARDINALITY fields also produce a single frequency row with
        // count==row_count and percentage==100.0, but their cardinality is
        // strictly less than row_count (some values repeat). The
        // `count == cardinality` check correctly excludes them.
        let stats = vec![StatsRecord {
            field:       "city".to_string(),
            r#type:      "String".to_string(),
            cardinality: 800, // many distinct values, but with repeats
            nullcount:   0,
            min:         "Aachen".to_string(),
            max:         "Zurich".to_string(),
            addl_cols:   IndexMap::new(),
        }];
        let frequencies = vec![FrequencyRecord {
            field:      "city".to_string(),
            value:      "<HIGH_CARDINALITY>".to_string(),
            count:      10_000, // row_count >> cardinality
            percentage: 100.0,
            rank:       1.0,
        }];
        let entries = generate_code_based_dictionary(&stats, &frequencies, 10, 5, 25, &[], true);
        assert!(
            entries[0].content_type.is_empty(),
            "HIGH_CARDINALITY field must not be classified as unique_id"
        );
    }

    #[test]
    fn generate_does_not_mislabel_unique_id_when_nulls_present() {
        // Semantic contract: "every row has a distinct non-null value". A
        // field where cardinality == count but nullcount > 0 doesn't qualify
        // (some rows have no value at all). qsv frequency wouldn't emit the
        // ALL_UNIQUE sentinel for this case anyway, but the explicit
        // nullcount==0 check provides defense in depth for hand-crafted or
        // cached frequency input.
        let stats = vec![StatsRecord {
            field:       "maybe_id".to_string(),
            r#type:      "Integer".to_string(),
            cardinality: 95,
            nullcount:   5, // 5 rows are NULL
            min:         "1".to_string(),
            max:         "95".to_string(),
            addl_cols:   IndexMap::new(),
        }];
        let frequencies = vec![FrequencyRecord {
            field:      "maybe_id".to_string(),
            value:      "<ALL_UNIQUE>".to_string(),
            count:      95,
            percentage: 100.0,
            rank:       1.0,
        }];
        let entries = generate_code_based_dictionary(&stats, &frequencies, 10, 5, 25, &[], true);
        assert!(
            entries[0].content_type.is_empty(),
            "a field with nulls must NOT be classified as unique_id even if non-null cardinality \
             matches the frequency count"
        );
    }

    #[test]
    fn combine_with_baseline_preserves_baseline_when_refine_omits_field() {
        // The single biggest correctness pitfall for --two-pass: if the LLM's refine
        // response leaves out a field, that field's Label/Description must inherit the
        // first-pass values rather than reverting to code-derived defaults.
        let code_entries = vec![blank_entry("kept"), blank_entry("refined")];

        let mut baseline = HashMap::new();
        baseline.insert(
            "kept".to_string(),
            LlmDictField {
                label:        "Baseline Label".to_string(),
                description:  "Baseline description.".to_string(),
                content_type: "email".to_string(),
                concept:      String::new(),
                role:         String::new(),
                null_values:  Vec::new(),
                gauge_range:  None,
                currency:     None,
                unit:         None,
                aggregation:  None,
                geo_level:    None,
            },
        );
        baseline.insert(
            "refined".to_string(),
            LlmDictField {
                label:        "Old Label".to_string(),
                description:  "Old description.".to_string(),
                content_type: "free_text".to_string(),
                concept:      String::new(),
                role:         String::new(),
                null_values:  Vec::new(),
                gauge_range:  None,
                currency:     None,
                unit:         None,
                aggregation:  None,
                geo_level:    None,
            },
        );

        // Refine pass only returns "refined" — "kept" is intentionally absent.
        let mut refine = HashMap::new();
        refine.insert(
            "refined".to_string(),
            LlmDictField {
                label:        "New Label".to_string(),
                description:  "New description with cross-field context.".to_string(),
                content_type: "address_street".to_string(),
                concept:      String::new(),
                role:         String::new(),
                null_values:  Vec::new(),
                gauge_range:  None,
                currency:     None,
                unit:         None,
                aggregation:  None,
                geo_level:    None,
            },
        );

        let combined =
            combine_dictionary_entries_with_baseline(code_entries, &baseline, &refine, true);

        // "kept" inherits baseline values verbatim.
        assert_eq!(combined[0].label, "Baseline Label");
        assert_eq!(combined[0].description, "Baseline description.");
        assert_eq!(combined[0].content_type, "email");
        // "refined" gets refine-pass overrides.
        assert_eq!(combined[1].label, "New Label");
        assert_eq!(
            combined[1].description,
            "New description with cross-field context."
        );
        assert_eq!(combined[1].content_type, "address_street");
    }

    /// Two-pass: the refine prompt never asks for `gauge_range`, so the refine pass
    /// re-emits the measure field (label/description) but with NO gauge — exactly what
    /// the pipeline produces. The first-pass gauge scale MUST survive that overlay
    /// (this is the line most at risk from a future refactor of the baseline merge).
    #[test]
    fn two_pass_refine_omitting_gauge_range_preserves_the_baseline() {
        let mut score = blank_entry("score");
        score.r#type = "Float".to_string();
        score.min = "12".to_string();
        score.max = "88".to_string();
        let code_entries = vec![score];

        let mut baseline = HashMap::new();
        baseline.insert(
            "score".to_string(),
            LlmDictField {
                label: "Score".to_string(),
                description: "First-pass description.".to_string(),
                role: "measure".to_string(),
                gauge_range: Some([0.0, 100.0]),
                ..Default::default()
            },
        );

        // Refine RETURNS the field (present in the map) but omits gauge_range — the
        // realistic case, distinct from the field being absent entirely.
        let mut refine = HashMap::new();
        refine.insert(
            "score".to_string(),
            LlmDictField {
                label: "Score".to_string(),
                description: "Refined description.".to_string(),
                role: "measure".to_string(),
                gauge_range: None,
                currency: None,
                aggregation: None,
                ..Default::default()
            },
        );

        let combined =
            combine_dictionary_entries_with_baseline(code_entries, &baseline, &refine, true);
        assert_eq!(combined[0].description, "Refined description.");
        assert_eq!(
            combined[0].gauge_range,
            Some([0.0, 100.0]),
            "baseline gauge scale must survive a refine pass that omits it"
        );
    }

    /// Two-pass: a refine pass that DOES re-propose a gauge scale overrides the baseline
    /// (and is still verified against the observed range).
    #[test]
    fn two_pass_refine_restating_gauge_range_overrides_the_baseline() {
        let mut score = blank_entry("score");
        score.r#type = "Float".to_string();
        score.min = "1".to_string();
        score.max = "4".to_string();
        let code_entries = vec![score];

        let mut baseline = HashMap::new();
        baseline.insert(
            "score".to_string(),
            LlmDictField {
                role: "measure".to_string(),
                gauge_range: Some([0.0, 100.0]),
                ..Default::default()
            },
        );
        let mut refine = HashMap::new();
        refine.insert(
            "score".to_string(),
            LlmDictField {
                role: "measure".to_string(),
                gauge_range: Some([0.0, 5.0]),
                ..Default::default()
            },
        );

        let combined =
            combine_dictionary_entries_with_baseline(code_entries, &baseline, &refine, true);
        assert_eq!(combined[0].gauge_range, Some([0.0, 5.0]));
    }

    #[test]
    fn combine_with_baseline_rejects_refine_supplied_unique_id() {
        // The deterministic "unique_id" stamp (cardinality == rowcount) must survive
        // the refine pass even if the LLM tries to overwrite it with a different vocab
        // token — and the refine pass also cannot smuggle in a fabricated "unique_id"
        // for a non-ALL_UNIQUE field. Mirrors the single-pass guarantees in
        // combine_dictionary_entries.
        let mut pk = blank_entry("pk");
        pk.content_type = "unique_id".to_string();
        let code_entries = vec![pk, blank_entry("other")];

        // Baseline is empty: this asserts the refine pass is gated independently.
        let baseline = HashMap::new();

        let mut refine = HashMap::new();
        refine.insert(
            "pk".to_string(),
            LlmDictField {
                label:        "Primary Key".to_string(),
                description:  "row id".to_string(),
                // Refine pass tries to overwrite the deterministic stamp with "uuid".
                content_type: "uuid".to_string(),
                concept:      String::new(),
                role:         String::new(),
                null_values:  Vec::new(),
                gauge_range:  None,
                currency:     None,
                unit:         None,
                aggregation:  None,
                geo_level:    None,
            },
        );
        refine.insert(
            "other".to_string(),
            LlmDictField {
                label:        "Other".to_string(),
                description:  "not unique".to_string(),
                // Refine pass tries to smuggle "unique_id" onto a non-ALL_UNIQUE field.
                content_type: "unique_id".to_string(),
                concept:      String::new(),
                role:         String::new(),
                null_values:  Vec::new(),
                gauge_range:  None,
                currency:     None,
                unit:         None,
                aggregation:  None,
                geo_level:    None,
            },
        );

        let combined =
            combine_dictionary_entries_with_baseline(code_entries, &baseline, &refine, true);

        assert_eq!(
            combined[0].content_type, "unique_id",
            "deterministic 'unique_id' stamp must survive refine-pass overwrite"
        );
        assert_eq!(
            combined[1].content_type, "unknown",
            "refine-supplied 'unique_id' for a non-ALL_UNIQUE field must be rejected and coerced \
             to 'unknown' (the infer_content_type=true default)"
        );
    }

    #[test]
    fn combine_with_baseline_refine_overrides_valid_baseline_content_type() {
        // The whole point of --two-pass: the refine pass can upgrade a baseline content_type
        // to a better vocab token once it sees cross-field context (e.g. "free_text" ->
        // "address_street" after recognizing sibling city / state / zip columns).
        let code_entries = vec![blank_entry("street1")];

        let mut baseline = HashMap::new();
        baseline.insert(
            "street1".to_string(),
            LlmDictField {
                label:        "Street 1".to_string(),
                description:  "First street line".to_string(),
                content_type: "free_text".to_string(),
                concept:      String::new(),
                role:         String::new(),
                null_values:  Vec::new(),
                gauge_range:  None,
                currency:     None,
                unit:         None,
                aggregation:  None,
                geo_level:    None,
            },
        );

        let mut refine = HashMap::new();
        refine.insert(
            "street1".to_string(),
            LlmDictField {
                label:        "Street Address".to_string(),
                description:  "Street component of the mailing address.".to_string(),
                content_type: "address_street".to_string(),
                concept:      String::new(),
                role:         String::new(),
                null_values:  Vec::new(),
                gauge_range:  None,
                currency:     None,
                unit:         None,
                aggregation:  None,
                geo_level:    None,
            },
        );

        let combined =
            combine_dictionary_entries_with_baseline(code_entries, &baseline, &refine, true);
        assert_eq!(combined[0].content_type, "address_street");
        assert_eq!(combined[0].label, "Street Address");
    }

    #[test]
    fn combine_with_baseline_matches_single_pass_when_refine_empty() {
        // Sanity check: with an empty refine map, the baseline-preserving variant must
        // produce the same result as the single-pass combine. Guards against accidental
        // divergence between the two functions during future refactors.
        let mut pk = blank_entry("pk");
        pk.content_type = "unique_id".to_string();
        let code_entries = vec![pk, blank_entry("city")];

        let mut baseline = HashMap::new();
        baseline.insert(
            "city".to_string(),
            LlmDictField {
                label:        "City".to_string(),
                description:  "City name".to_string(),
                content_type: "city".to_string(),
                concept:      String::new(),
                role:         String::new(),
                null_values:  Vec::new(),
                gauge_range:  None,
                currency:     None,
                unit:         None,
                aggregation:  None,
                geo_level:    None,
            },
        );

        let single_pass = combine_dictionary_entries(code_entries.clone(), &baseline, true);
        let two_pass = combine_dictionary_entries_with_baseline(
            code_entries,
            &baseline,
            &HashMap::new(),
            true,
        );

        assert_eq!(single_pass.len(), two_pass.len());
        for (a, b) in single_pass.iter().zip(two_pass.iter()) {
            assert_eq!(a.name, b.name);
            assert_eq!(a.label, b.label);
            assert_eq!(a.description, b.description);
            assert_eq!(a.content_type, b.content_type);
        }
    }

    fn entry_with_content_type(name: &str, content_type: &str) -> DictionaryEntry {
        DictionaryEntry {
            content_type: content_type.to_string(),
            ..blank_entry(name)
        }
    }

    #[test]
    fn normalize_datetime_token_handles_all_forms() {
        // Bare tokens accepted.
        assert_eq!(normalize_datetime_token("date").as_deref(), Some("date"));
        assert_eq!(
            normalize_datetime_token("datetime").as_deref(),
            Some("datetime")
        );
        // The token prefix is case-folded.
        assert_eq!(
            normalize_datetime_token("DateTime").as_deref(),
            Some("datetime")
        );
        // A valid strftime suffix is preserved verbatim, including its case.
        assert_eq!(
            normalize_datetime_token("date:%Y-%m-%d").as_deref(),
            Some("date:%Y-%m-%d")
        );
        assert_eq!(
            normalize_datetime_token("datetime:%m/%d/%Y %I:%M:%S %p").as_deref(),
            Some("datetime:%m/%d/%Y %I:%M:%S %p")
        );
        // Colons inside the format survive — split_once only consumes the first ':'.
        assert_eq!(
            normalize_datetime_token("datetime:%H:%M:%S").as_deref(),
            Some("datetime:%H:%M:%S")
        );
        // A malformed strftime suffix degrades to the bare token.
        assert_eq!(normalize_datetime_token("date:%Q").as_deref(), Some("date"));
        // An empty suffix degrades to the bare token.
        assert_eq!(normalize_datetime_token("date:").as_deref(), Some("date"));
        // Non-date tokens return None so the caller falls through to the vocab check.
        assert_eq!(normalize_datetime_token("time"), None);
        assert_eq!(normalize_datetime_token("duration:3600"), None);
        assert_eq!(normalize_datetime_token("email"), None);
        assert_eq!(normalize_datetime_token(""), None);
    }

    #[test]
    fn parse_llm_response_preserves_date_format_casing() {
        // The date/datetime <fmt> suffix is case-sensitive (%m month vs %M minute,
        // %p AM/PM) and must survive the parser's general lowercasing.
        let json = r#"{
            "created": {"label": "C", "description": "d", "content_type": "datetime:%m/%d/%Y %I:%M:%S %p"},
            "born":    {"label": "B", "description": "d", "content_type": "DATE:%Y-%m-%d"}
        }"#;
        let fields = vec!["created".to_string(), "born".to_string()];
        let parsed = parse_llm_dictionary_response(json, &fields, true).unwrap();
        assert_eq!(
            parsed.get("created").unwrap().content_type,
            "datetime:%m/%d/%Y %I:%M:%S %p"
        );
        // token prefix case-folded, format suffix preserved verbatim
        assert_eq!(parsed.get("born").unwrap().content_type, "date:%Y-%m-%d");
    }

    #[test]
    fn parse_llm_relationships_extracts_and_validates() {
        let field_names = vec![
            "created_date".to_string(),
            "closed_date".to_string(),
            "city".to_string(),
            "state".to_string(),
        ];
        let response = r#"{
            "created_date": {"label": "Created", "description": "x"},
            "relationships": [
                {"kind": "ordered", "members": ["created_date", "closed_date"], "anchor": "created_date"},
                {"kind": "joint", "members": ["city", "state"]},
                {"kind": "bogus", "members": ["city", "state"]},
                {"kind": "joint", "members": ["city", "missing_col"]},
                {"kind": "correlated", "members": ["city"]}
            ]
        }"#;
        let rels = parse_llm_relationships(response, &field_names);
        // bogus kind, unknown member, and the 1-member group are all dropped.
        assert_eq!(rels.len(), 2);
        assert_eq!(rels[0]["kind"], "ordered");
        assert_eq!(
            rels[0]["members"],
            serde_json::json!(["created_date", "closed_date"])
        );
        assert_eq!(rels[0]["anchor"], "created_date");
        assert_eq!(rels[1]["kind"], "joint");
        // `anchor` is only kept for `ordered` groups.
        assert!(rels[1].get("anchor").is_none());
    }

    #[test]
    fn parse_llm_relationships_absent_is_empty() {
        let field_names = vec!["a".to_string(), "b".to_string()];
        let response = r#"{"a": {"label": "A", "description": "x"}}"#;
        assert!(parse_llm_relationships(response, &field_names).is_empty());
    }

    #[test]
    fn parse_llm_relationships_drops_invalid_anchor() {
        let field_names = vec!["lo".to_string(), "hi".to_string()];
        let response = r#"{
            "relationships": [
                {"kind": "ordered", "members": ["lo", "hi"], "anchor": "not_a_column"}
            ]
        }"#;
        let rels = parse_llm_relationships(response, &field_names);
        // The relationship survives (members are valid) but the bad anchor is dropped.
        assert_eq!(rels.len(), 1);
        assert!(rels[0].get("anchor").is_none());
    }

    #[test]
    fn parse_llm_relationships_accepts_column_shaped_pipeline() {
        let field_names = vec![
            "planned".to_string(),
            "committed".to_string(),
            "spent".to_string(),
        ];
        let response = r#"{
            "relationships": [
                {"kind": "pipeline", "members": ["planned", "committed", "spent"]}
            ]
        }"#;
        let rels = parse_llm_relationships(response, &field_names);
        assert_eq!(rels.len(), 1);
        assert_eq!(rels[0]["kind"], "pipeline");
        // member ORDER is the pipeline order and must survive verbatim -- reordering
        // it would invert the funnel.
        assert_eq!(
            rels[0]["members"],
            serde_json::json!(["planned", "committed", "spent"])
        );
        // a column-shaped pipeline carries none of the row-encoding keys
        assert!(rels[0].get("stage_column").is_none());
    }

    #[test]
    fn parse_llm_relationships_drops_a_pipeline_repeating_a_column() {
        let field_names = vec!["planned".to_string(), "spent".to_string()];
        let response = r#"{
            "relationships": [
                {"kind": "pipeline", "members": ["planned", "planned"]}
            ]
        }"#;
        assert!(parse_llm_relationships(response, &field_names).is_empty());
    }

    #[test]
    fn parse_llm_relationships_accepts_row_encoded_pipeline() {
        let field_names = vec!["status".to_string(), "amount".to_string()];
        let response = r#"{
            "relationships": [
                {"kind": "pipeline", "stage_column": "status",
                 "stages": ["Impression", "Click", "Conversion"],
                 "value_column": "amount"}
            ]
        }"#;
        let rels = parse_llm_relationships(response, &field_names);
        assert_eq!(rels.len(), 1);
        assert_eq!(rels[0]["stage_column"], "status");
        assert_eq!(rels[0]["value_column"], "amount");
        assert_eq!(
            rels[0]["stages"],
            serde_json::json!(["Impression", "Click", "Conversion"])
        );
        // members are SYNTHESIZED from the column references, never taken from the LLM
        assert_eq!(rels[0]["members"], serde_json::json!(["status", "amount"]));
    }

    #[test]
    fn parse_llm_relationships_row_pipeline_without_value_column_counts_rows() {
        let field_names = vec!["status".to_string(), "amount".to_string()];
        let response = r#"{
            "relationships": [
                {"kind": "pipeline", "stage_column": "status", "stages": ["Open", "Closed"]}
            ]
        }"#;
        let rels = parse_llm_relationships(response, &field_names);
        assert_eq!(rels.len(), 1);
        assert!(rels[0].get("value_column").is_none());
        assert_eq!(rels[0]["members"], serde_json::json!(["status"]));
    }

    #[test]
    fn parse_llm_relationships_drops_malformed_row_pipelines() {
        let field_names = vec!["status".to_string(), "amount".to_string()];
        for (case, response) in [
            (
                "stage_column is not a real column",
                r#"{"relationships":[{"kind":"pipeline","stage_column":"nope","stages":["a","b"]}]}"#,
            ),
            (
                "fewer than two stages",
                r#"{"relationships":[{"kind":"pipeline","stage_column":"status","stages":["a"]}]}"#,
            ),
            (
                "duplicate stages",
                r#"{"relationships":[{"kind":"pipeline","stage_column":"status","stages":["a","a"]}]}"#,
            ),
            (
                "value_column is not a real column",
                r#"{"relationships":[{"kind":"pipeline","stage_column":"status","stages":["a","b"],"value_column":"nope"}]}"#,
            ),
            (
                "value_column duplicates stage_column",
                r#"{"relationships":[{"kind":"pipeline","stage_column":"status","stages":["a","b"],"value_column":"status"}]}"#,
            ),
        ] {
            assert!(
                parse_llm_relationships(response, &field_names).is_empty(),
                "should have dropped the entry: {case}"
            );
        }
    }

    #[test]
    fn parse_llm_relationships_always_emits_members() {
        // `synthesize`'s SynthRelationship::members has no serde default, and the
        // dictionary is deserialized in a single pass -- an entry without `members`
        // does not degrade, it HARD-ERRORS `synthesize --dictionary`. Every emitted
        // relationship must therefore carry the key, including the row encoding,
        // where the LLM supplies no usable member list at all.
        let field_names = vec![
            "status".to_string(),
            "amount".to_string(),
            "lo".to_string(),
            "hi".to_string(),
        ];
        let response = r#"{
            "relationships": [
                {"kind": "pipeline", "stage_column": "status", "stages": ["a", "b"]},
                {"kind": "pipeline", "stage_column": "status", "stages": ["a", "b"],
                 "value_column": "amount"},
                {"kind": "pipeline", "members": ["lo", "hi"]},
                {"kind": "ordered", "members": ["lo", "hi"]},
                {"kind": "joint", "members": ["lo", "hi"]}
            ]
        }"#;
        let rels = parse_llm_relationships(response, &field_names);
        assert_eq!(rels.len(), 5);
        for rel in &rels {
            let members = rel
                .get("members")
                .unwrap_or_else(|| panic!("every relationship must carry `members`: {rel}"));
            assert!(
                members.as_array().is_some_and(|m| !m.is_empty()),
                "`members` must be a non-empty array: {rel}"
            );
        }
    }

    #[test]
    fn generate_stamps_date_datetime_from_stats_type() {
        let stats = vec![
            StatsRecord {
                field:       "created".to_string(),
                r#type:      "DateTime".to_string(),
                cardinality: 50,
                nullcount:   0,
                min:         "2020-01-01T00:00:00+00:00".to_string(),
                max:         "2020-12-31T00:00:00+00:00".to_string(),
                addl_cols:   IndexMap::new(),
            },
            StatsRecord {
                field:       "born".to_string(),
                r#type:      "Date".to_string(),
                cardinality: 50,
                nullcount:   0,
                min:         "1990-01-01".to_string(),
                max:         "1999-12-31".to_string(),
                addl_cols:   IndexMap::new(),
            },
            StatsRecord {
                field:       "name".to_string(),
                r#type:      "String".to_string(),
                cardinality: 50,
                nullcount:   0,
                min:         "a".to_string(),
                max:         "z".to_string(),
                addl_cols:   IndexMap::new(),
            },
        ];
        // non-ALL_UNIQUE frequency rows so nothing is stamped unique_id
        let frequencies = vec![
            FrequencyRecord {
                field:      "created".to_string(),
                value:      "x".to_string(),
                count:      10,
                percentage: 20.0,
                rank:       1.0,
            },
            FrequencyRecord {
                field:      "born".to_string(),
                value:      "y".to_string(),
                count:      10,
                percentage: 20.0,
                rank:       1.0,
            },
            FrequencyRecord {
                field:      "name".to_string(),
                value:      "z".to_string(),
                count:      10,
                percentage: 20.0,
                rank:       1.0,
            },
        ];
        let entries = generate_code_based_dictionary(&stats, &frequencies, 10, 5, 25, &[], true);
        assert_eq!(entries[0].content_type, "datetime");
        assert_eq!(entries[1].content_type, "date");
        assert!(entries[2].content_type.is_empty());

        // with infer_content_type off, nothing is stamped
        let off = generate_code_based_dictionary(&stats, &frequencies, 10, 5, 25, &[], false);
        assert!(off.iter().all(|e| e.content_type.is_empty()));
    }

    #[test]
    fn generate_unique_id_wins_over_date_stamp() {
        // An ALL_UNIQUE DateTime column (a unique timestamp key) is stamped
        // `unique_id`, not `datetime` — the `unique_id` stamp keeps priority.
        let stats = vec![StatsRecord {
            field:       "ts_pk".to_string(),
            r#type:      "DateTime".to_string(),
            cardinality: 1000,
            nullcount:   0,
            min:         "2020-01-01T00:00:00+00:00".to_string(),
            max:         "2020-12-31T00:00:00+00:00".to_string(),
            addl_cols:   IndexMap::new(),
        }];
        let frequencies = vec![FrequencyRecord {
            field:      "ts_pk".to_string(),
            value:      "<ALL_UNIQUE>".to_string(),
            count:      1000,
            percentage: 100.0,
            rank:       1.0,
        }];
        let entries = generate_code_based_dictionary(&stats, &frequencies, 10, 5, 25, &[], true);
        assert_eq!(entries[0].content_type, "unique_id");
    }

    #[test]
    fn combine_merges_date_format_suffix_onto_stamped_token() {
        // code stamped a bare "datetime"; the LLM contributes the strftime suffix
        let code = vec![entry_with_content_type("created", "datetime")];
        let mut llm = HashMap::new();
        llm.insert(
            "created".to_string(),
            LlmDictField {
                label:        "Created".to_string(),
                description:  "d".to_string(),
                content_type: "datetime:%m/%d/%Y".to_string(),
                concept:      String::new(),
                role:         String::new(),
                null_values:  Vec::new(),
                gauge_range:  None,
                currency:     None,
                unit:         None,
                aggregation:  None,
                geo_level:    None,
            },
        );
        let combined = combine_dictionary_entries(code, &llm, true);
        assert_eq!(combined[0].content_type, "datetime:%m/%d/%Y");
    }

    #[test]
    fn combine_keeps_bare_date_token_when_llm_base_mismatches() {
        // code stamped bare "date"; the LLM disagrees on the base token —
        // the deterministic classification wins, the mismatched suffix is dropped
        let code = vec![entry_with_content_type("born", "date")];
        let mut llm = HashMap::new();
        llm.insert(
            "born".to_string(),
            LlmDictField {
                label:        "Born".to_string(),
                description:  "d".to_string(),
                content_type: "datetime:%Y-%m-%dT%H:%M:%S".to_string(),
                concept:      String::new(),
                role:         String::new(),
                null_values:  Vec::new(),
                gauge_range:  None,
                currency:     None,
                unit:         None,
                aggregation:  None,
                geo_level:    None,
            },
        );
        let combined = combine_dictionary_entries(code, &llm, true);
        assert_eq!(combined[0].content_type, "date");
    }

    #[test]
    fn combine_drops_llm_date_token_on_non_date_column() {
        // the LLM may not introduce a date/datetime token onto a column the
        // stats did not type as such — only the deterministic stamp may
        let code = vec![entry_with_content_type("note", "")];
        let mut llm = HashMap::new();
        llm.insert(
            "note".to_string(),
            LlmDictField {
                label:        "Note".to_string(),
                description:  "d".to_string(),
                content_type: "date:%Y-%m-%d".to_string(),
                concept:      String::new(),
                role:         String::new(),
                null_values:  Vec::new(),
                gauge_range:  None,
                currency:     None,
                unit:         None,
                aggregation:  None,
                geo_level:    None,
            },
        );
        let combined = combine_dictionary_entries(code, &llm, true);
        // dropped → falls back to "unknown"
        assert_eq!(combined[0].content_type, "unknown");
    }

    #[test]
    fn combine_with_baseline_refine_corrects_date_format() {
        // the refine pass may correct the <fmt> suffix on an already-date-typed column
        let code = vec![entry_with_content_type("created", "datetime")];
        let mut baseline = HashMap::new();
        baseline.insert(
            "created".to_string(),
            LlmDictField {
                label:        "C".to_string(),
                description:  "d".to_string(),
                content_type: "datetime:%Y/%m/%d".to_string(),
                concept:      String::new(),
                role:         String::new(),
                null_values:  Vec::new(),
                gauge_range:  None,
                currency:     None,
                unit:         None,
                aggregation:  None,
                geo_level:    None,
            },
        );
        let mut refine = HashMap::new();
        refine.insert(
            "created".to_string(),
            LlmDictField {
                label:        "C".to_string(),
                description:  "d".to_string(),
                content_type: "datetime:%m/%d/%Y".to_string(),
                concept:      String::new(),
                role:         String::new(),
                null_values:  Vec::new(),
                gauge_range:  None,
                currency:     None,
                unit:         None,
                aggregation:  None,
                geo_level:    None,
            },
        );
        let combined = combine_dictionary_entries_with_baseline(code, &baseline, &refine, true);
        assert_eq!(combined[0].content_type, "datetime:%m/%d/%Y");
    }

    #[test]
    fn validate_date_formats_strips_mismatched_suffix() {
        // the entry claims %m/%d/%Y but the real sample is ISO → suffix stripped
        let mut entries = vec![entry_with_content_type("d", "date:%m/%d/%Y")];
        let freqs = vec![FrequencyRecord {
            field:      "d".to_string(),
            value:      "2020-01-15".to_string(),
            count:      5,
            percentage: 10.0,
            rank:       1.0,
        }];
        validate_date_formats(&mut entries, &freqs, "(NULL)");
        assert_eq!(entries[0].content_type, "date");
    }

    #[test]
    fn validate_date_formats_keeps_matching_suffix() {
        let mut entries = vec![entry_with_content_type(
            "d",
            "datetime:%m/%d/%Y %I:%M:%S %p",
        )];
        let freqs = vec![FrequencyRecord {
            field:      "d".to_string(),
            value:      "01/24/2013 12:00:00 AM".to_string(),
            count:      5,
            percentage: 10.0,
            rank:       1.0,
        }];
        validate_date_formats(&mut entries, &freqs, "(NULL)");
        assert_eq!(entries[0].content_type, "datetime:%m/%d/%Y %I:%M:%S %p");
    }

    #[test]
    fn validate_date_formats_accepts_offset_datetime() {
        // %z offset datetimes: NaiveDateTime rejects them, DateTime::parse_from_str accepts
        let mut entries = vec![entry_with_content_type("d", "datetime:%Y-%m-%dT%H:%M:%S%z")];
        let freqs = vec![FrequencyRecord {
            field:      "d".to_string(),
            value:      "2020-01-15T08:30:00+0000".to_string(),
            count:      5,
            percentage: 10.0,
            rank:       1.0,
        }];
        validate_date_formats(&mut entries, &freqs, "(NULL)");
        assert_eq!(entries[0].content_type, "datetime:%Y-%m-%dT%H:%M:%S%z");
    }

    #[test]
    fn validate_date_formats_keeps_suffix_when_no_sample() {
        // an ALL_UNIQUE column has only the <ALL_UNIQUE> sentinel row — there is
        // nothing to validate against, so the suffix is left unchanged.
        //
        // `rank: 0.0` is what `frequency` actually emits for this row (verified: both
        // emit sites hardcode it, for the default AND a custom --all-unique-text). The
        // fixture previously said 1.0, which never occurs, and the test passed only
        // because `usable_samples_by_field` also matched the sentinel's literal text —
        // a match that wrongly dropped real data (see roborev 3560).
        let mut entries = vec![entry_with_content_type("d", "date:%d/%m/%Y")];
        let freqs = vec![FrequencyRecord {
            field:      "d".to_string(),
            value:      "<ALL_UNIQUE>".to_string(),
            count:      100,
            percentage: 100.0,
            rank:       0.0,
        }];
        validate_date_formats(&mut entries, &freqs, "(NULL)");
        assert_eq!(entries[0].content_type, "date:%d/%m/%Y");
    }

    #[test]
    fn strip_time_from_format_keeps_date_drops_time() {
        assert_eq!(
            strip_time_from_format("%m/%d/%Y %I:%M:%S %p").as_deref(),
            Some("%m/%d/%Y")
        );
        assert_eq!(
            strip_time_from_format("%Y-%m-%dT%H:%M:%S").as_deref(),
            Some("%Y-%m-%d")
        );
        assert_eq!(
            strip_time_from_format("%d-%b-%Y %H:%M").as_deref(),
            Some("%d-%b-%Y")
        );
        // a timezone-bearing time part still truncates cleanly
        assert_eq!(
            strip_time_from_format("%Y-%m-%dT%H:%M:%S%z").as_deref(),
            Some("%Y-%m-%d")
        );
        // a `-` date/time separator is trimmed, not left dangling
        assert_eq!(
            strip_time_from_format("%Y-%m-%d-%H:%M:%S").as_deref(),
            Some("%Y-%m-%d")
        );
        // a pure-date format is returned unchanged
        assert_eq!(
            strip_time_from_format("%Y-%m-%d").as_deref(),
            Some("%Y-%m-%d")
        );
        // a pure-time format has no date prefix
        assert_eq!(strip_time_from_format("%H:%M:%S"), None);
        // datetime-compound specifiers have no clean date-only prefix
        assert_eq!(strip_time_from_format("%+"), None);
    }

    #[test]
    fn downgrade_reclassifies_all_midnight_datetime_as_date() {
        let mut entries = vec![entry_with_content_type(
            "created",
            "datetime:%m/%d/%Y %I:%M:%S %p",
        )];
        let freqs = vec![
            FrequencyRecord {
                field:      "created".to_string(),
                value:      "01/24/2013 12:00:00 AM".to_string(),
                count:      347,
                percentage: 0.03,
                rank:       1.0,
            },
            FrequencyRecord {
                field:      "created".to_string(),
                value:      "01/07/2014 12:00:00 AM".to_string(),
                count:      315,
                percentage: 0.03,
                rank:       2.0,
            },
        ];
        downgrade_all_midnight_datetime_columns(&mut entries, &freqs, "(NULL)");
        // every sample is at midnight → date, with the time stripped from <fmt>
        assert_eq!(entries[0].content_type, "date:%m/%d/%Y");
    }

    #[test]
    fn downgrade_keeps_datetime_when_a_sample_has_a_real_time() {
        let mut entries = vec![entry_with_content_type(
            "due",
            "datetime:%m/%d/%Y %I:%M:%S %p",
        )];
        let freqs = vec![
            FrequencyRecord {
                field:      "due".to_string(),
                value:      "04/08/2015 10:00:58 AM".to_string(),
                count:      214,
                percentage: 0.06,
                rank:       1.0,
            },
            FrequencyRecord {
                field:      "due".to_string(),
                value:      "05/02/2014 12:00:00 AM".to_string(),
                count:      183,
                percentage: 0.05,
                rank:       2.0,
            },
        ];
        downgrade_all_midnight_datetime_columns(&mut entries, &freqs, "(NULL)");
        // one sample carries a non-midnight time → stays datetime
        assert_eq!(entries[0].content_type, "datetime:%m/%d/%Y %I:%M:%S %p");
    }

    #[test]
    fn downgrade_keeps_datetime_when_a_sample_is_unparsable() {
        // a usable frequency value that does not parse with the inferred
        // format blocks the downgrade — a non-parsing real value could carry
        // a non-midnight time, so it must not be silently dropped
        let mut entries = vec![entry_with_content_type(
            "closed",
            "datetime:%m/%d/%Y %I:%M:%S %p",
        )];
        let freqs = vec![
            FrequencyRecord {
                field:      "closed".to_string(),
                value:      "11/15/2010 12:00:00 AM".to_string(),
                count:      384,
                percentage: 0.04,
                rank:       1.0,
            },
            FrequencyRecord {
                field:      "closed".to_string(),
                value:      "not-a-date".to_string(),
                count:      28619,
                percentage: 2.0,
                rank:       2.0,
            },
        ];
        downgrade_all_midnight_datetime_columns(&mut entries, &freqs, "(NULL)");
        assert_eq!(entries[0].content_type, "datetime:%m/%d/%Y %I:%M:%S %p");
    }

    #[test]
    fn downgrade_leaves_non_datetime_entries_alone() {
        let mut entries = vec![
            entry_with_content_type("bare_dt", "datetime"),
            entry_with_content_type("a_date", "date:%Y-%m-%d"),
            entry_with_content_type("contact", "email"),
        ];
        let freqs = vec![
            FrequencyRecord {
                field:      "bare_dt".to_string(),
                value:      "01/24/2013 12:00:00 AM".to_string(),
                count:      1,
                percentage: 0.1,
                rank:       1.0,
            },
            FrequencyRecord {
                field:      "a_date".to_string(),
                value:      "2013-01-24".to_string(),
                count:      1,
                percentage: 0.1,
                rank:       1.0,
            },
        ];
        downgrade_all_midnight_datetime_columns(&mut entries, &freqs, "(NULL)");
        // bare `datetime` has no format to test against → unchanged
        assert_eq!(entries[0].content_type, "datetime");
        // an already-`date` entry → unchanged
        assert_eq!(entries[1].content_type, "date:%Y-%m-%d");
        // a non-date token → unchanged
        assert_eq!(entries[2].content_type, "email");
    }

    #[test]
    fn downgrade_keeps_datetime_when_no_usable_sample() {
        // an ALL_UNIQUE datetime column has no usable frequency sample
        let mut entries = vec![entry_with_content_type(
            "ts",
            "datetime:%m/%d/%Y %I:%M:%S %p",
        )];
        let freqs = vec![FrequencyRecord {
            field:      "ts".to_string(),
            value:      "<ALL_UNIQUE>".to_string(),
            count:      1000,
            percentage: 100.0,
            rank:       1.0,
        }];
        downgrade_all_midnight_datetime_columns(&mut entries, &freqs, "(NULL)");
        assert_eq!(entries[0].content_type, "datetime:%m/%d/%Y %I:%M:%S %p");
    }

    #[test]
    fn validate_date_formats_checks_all_samples_not_just_first() {
        // `%m/%d/%Y` parses the first sample `01/02/2020` but a later sample
        // `13/02/2020` (unambiguously day-first) disproves it — validating
        // against only the first sample would wrongly keep the suffix.
        let mut entries = vec![entry_with_content_type("d", "date:%m/%d/%Y")];
        let freqs = vec![
            FrequencyRecord {
                field:      "d".to_string(),
                value:      "01/02/2020".to_string(),
                count:      5,
                percentage: 10.0,
                rank:       1.0,
            },
            FrequencyRecord {
                field:      "d".to_string(),
                value:      "13/02/2020".to_string(),
                count:      4,
                percentage: 8.0,
                rank:       2.0,
            },
        ];
        validate_date_formats(&mut entries, &freqs, "(NULL)");
        assert_eq!(entries[0].content_type, "date");
    }

    #[test]
    fn validate_date_formats_ignores_ranked_null_rows() {
        // `frequency --pct-nulls` emits the null row with a real (non-zero)
        // rank. It is identified by its `--null-text` value AND a count equal
        // to the column's null count, so it does not count as a sample —
        // otherwise it fails to parse and strips an otherwise-valid format.
        // The null label here is custom (`<MISSING>`), threaded in as
        // `null_text`, proving the check honors a configured `--null-text`.
        let mut entries = vec![DictionaryEntry {
            null_count: 5,
            ..entry_with_content_type("d", "date:%Y-%m-%d")
        }];
        let freqs = vec![
            FrequencyRecord {
                field:      "d".to_string(),
                value:      "2020-01-15".to_string(),
                count:      8,
                percentage: 61.5,
                rank:       1.0,
            },
            FrequencyRecord {
                field:      "d".to_string(),
                value:      "<MISSING>".to_string(),
                count:      5,
                percentage: 38.5,
                rank:       2.0,
            },
        ];
        validate_date_formats(&mut entries, &freqs, "<MISSING>");
        assert_eq!(entries[0].content_type, "date:%Y-%m-%d");
    }

    #[test]
    fn downgrade_ignores_ranked_null_rows() {
        // a ranked null row — its `--null-text` value plus a count equal to
        // the column's null count — must not count as a sample: it would fail
        // to parse and block the downgrade of an otherwise all-midnight
        // datetime column.
        let mut entries = vec![DictionaryEntry {
            null_count: 5,
            ..entry_with_content_type("closed", "datetime:%m/%d/%Y %I:%M:%S %p")
        }];
        let freqs = vec![
            FrequencyRecord {
                field:      "closed".to_string(),
                value:      "11/15/2010 12:00:00 AM".to_string(),
                count:      8,
                percentage: 61.5,
                rank:       1.0,
            },
            FrequencyRecord {
                field:      "closed".to_string(),
                value:      "(NULL)".to_string(),
                count:      5,
                percentage: 38.5,
                rank:       2.0,
            },
        ];
        downgrade_all_midnight_datetime_columns(&mut entries, &freqs, "(NULL)");
        assert_eq!(entries[0].content_type, "date:%m/%d/%Y");
    }

    #[test]
    fn validate_date_formats_keeps_real_sample_sharing_null_count() {
        // a real, non-null value whose count merely equals the column's null
        // count must still be validated — identifying the null row by count
        // alone would drop it. Here that sample (`2020-01-15`, ISO) disproves
        // the inferred `%m/%d/%Y` suffix; only the genuine `(NULL)` row, which
        // also matches `--null-text`, is excluded.
        let mut entries = vec![DictionaryEntry {
            null_count: 5,
            ..entry_with_content_type("d", "date:%m/%d/%Y")
        }];
        let freqs = vec![
            FrequencyRecord {
                field:      "d".to_string(),
                value:      "2020-01-15".to_string(),
                count:      5,
                percentage: 35.7,
                rank:       1.0,
            },
            FrequencyRecord {
                field:      "d".to_string(),
                value:      "(NULL)".to_string(),
                count:      5,
                percentage: 35.7,
                rank:       2.0,
            },
        ];
        validate_date_formats(&mut entries, &freqs, "(NULL)");
        assert_eq!(entries[0].content_type, "date");
    }

    #[test]
    fn downgrade_keeps_datetime_when_non_midnight_sample_shares_null_count() {
        // a real non-midnight value whose count merely equals the column's
        // null count must still block the downgrade — identifying the null row
        // by count alone would drop it and wrongly reclassify the column as
        // `date`. Only the genuine `(NULL)` row is excluded.
        let mut entries = vec![DictionaryEntry {
            null_count: 5,
            ..entry_with_content_type("closed", "datetime:%m/%d/%Y %I:%M:%S %p")
        }];
        let freqs = vec![
            FrequencyRecord {
                field:      "closed".to_string(),
                value:      "11/15/2010 12:00:00 AM".to_string(),
                count:      8,
                percentage: 44.4,
                rank:       1.0,
            },
            FrequencyRecord {
                field:      "closed".to_string(),
                value:      "04/08/2015 10:00:58 AM".to_string(),
                count:      5,
                percentage: 27.8,
                rank:       2.0,
            },
            FrequencyRecord {
                field:      "closed".to_string(),
                value:      "(NULL)".to_string(),
                count:      5,
                percentage: 27.8,
                rank:       3.0,
            },
        ];
        downgrade_all_midnight_datetime_columns(&mut entries, &freqs, "(NULL)");
        assert_eq!(entries[0].content_type, "datetime:%m/%d/%Y %I:%M:%S %p");
    }

    #[test]
    fn parse_llm_response_extracts_validated_role_and_concept() {
        let json = r#"{
          "zip": {"label":"ZIP","description":"postal code","content_type":"zip_code","role":"dimension","concept":"geo.zip_code"},
          "bad": {"label":"B","description":"d","role":"sideways","concept":"not.a.concept"},
          "sk":  {"label":"K","description":"key","concept":"id.surrogate_key","role":"identifier"}
        }"#;
        let fields = vec!["zip".to_string(), "bad".to_string(), "sk".to_string()];
        let parsed = parse_llm_dictionary_response(json, &fields, true).unwrap();
        assert_eq!(parsed["zip"].role, "dimension");
        assert_eq!(parsed["zip"].concept, "geo.zip_code");
        // Invalid role + out-of-vocab concept are dropped to empty (the seed/fallback fills them).
        assert_eq!(parsed["bad"].role, "");
        assert_eq!(parsed["bad"].concept, "");
        // `id.surrogate_key` is reserved/deterministic — rejected from LLM input (like unique_id).
        assert_eq!(parsed["sk"].concept, "");
        assert_eq!(parsed["sk"].role, "identifier");
    }

    #[test]
    fn parse_llm_response_ignores_role_concept_when_flag_off() {
        let json = r#"{"zip":{"label":"ZIP","description":"d","role":"dimension","concept":"geo.zip_code"}}"#;
        let fields = vec!["zip".to_string()];
        let parsed = parse_llm_dictionary_response(json, &fields, false).unwrap();
        assert_eq!(parsed["zip"].role, "");
        assert_eq!(parsed["zip"].concept, "");
    }

    #[test]
    fn parse_llm_grain_reads_top_level_string() {
        assert_eq!(
            parse_llm_grain(r#"{"grain":"one row = one trip"}"#).as_deref(),
            Some("one row = one trip")
        );
        assert_eq!(parse_llm_grain(r#"{"grain":"   "}"#), None);
        assert_eq!(parse_llm_grain(r#"{"foo":1}"#), None);
        assert_eq!(parse_llm_grain("not json at all"), None);
    }

    #[test]
    fn parse_llm_grain_unit_reads_top_level_string() {
        assert_eq!(
            parse_llm_grain_unit(r#"{"grain":"one row = one trip","grain_unit":"trip"}"#)
                .as_deref(),
            Some("trip")
        );
        // localized unit rides through verbatim -- the whole point of the field (issue #4321)
        assert_eq!(
            parse_llm_grain_unit(r#"{"grain_unit":"registro de coleta"}"#).as_deref(),
            Some("registro de coleta")
        );
        assert_eq!(parse_llm_grain_unit(r#"{"grain_unit":"  "}"#), None);
        // grain present but no grain_unit -> None, so viz falls back to parsing the sentence
        assert_eq!(
            parse_llm_grain_unit(r#"{"grain":"one row = one trip"}"#),
            None
        );
        assert_eq!(parse_llm_grain_unit("not json at all"), None);
    }

    #[test]
    fn parse_llm_tour_filters_and_orders() {
        let fields = vec!["status".to_string(), "amount".to_string()];
        // Deliberately scrambled input order + junk keys: unknown step id, panel key
        // that isn't a real column, blank prose, non-string prose.
        let response = r#"{
            "tour": {
                "overrides": {
                    "conclusion": "Bye!",
                    "made-up-step": "dropped",
                    "intro": "Hello!",
                    "dict-roles": "   ",
                    "panels-intro": 42
                },
                "panels": {
                    "amount": "Watch the big bars.",
                    "not_a_column": "dropped",
                    "status": "Most rows are Open."
                }
            }
        }"#;
        let tour = parse_llm_tour(response, &fields).unwrap();
        // overrides in TOUR_STEP_IDS (on-screen) order, not response order
        assert_eq!(
            tour.overrides,
            vec![
                ("intro".to_string(), "Hello!".to_string()),
                ("conclusion".to_string(), "Bye!".to_string()),
            ]
        );
        // panels in dataset column order, not response order
        assert_eq!(
            tour.panels,
            vec![
                ("status".to_string(), "Most rows are Open.".to_string()),
                ("amount".to_string(), "Watch the big bars.".to_string()),
            ]
        );
    }

    #[test]
    fn parse_llm_tour_rejects_unusable_input() {
        let fields = vec!["a".to_string()];
        assert!(parse_llm_tour("not json at all", &fields).is_none());
        assert!(parse_llm_tour(r#"{"grain":"one row = one x"}"#, &fields).is_none());
        // tour present but not an object
        assert!(parse_llm_tour(r#"{"tour":"a string"}"#, &fields).is_none());
        // tour object with nothing that survives filtering -> None, so the emit
        // side can gate on Some and never write an empty x-qsv.tour
        assert!(
            parse_llm_tour(
                r#"{"tour":{"overrides":{"bogus":"x"},"panels":{"b":"y"}}}"#,
                &fields
            )
            .is_none()
        );
    }

    #[test]
    fn tour_step_ids_match_the_public_contract() {
        // The 13 step ids are a public contract shared with viz's build_tour_chrome
        // (renaming one there is breaking). Pin the exact list so an accidental
        // edit here is caught even without a viz build.
        assert_eq!(
            TOUR_STEP_IDS,
            [
                "intro",
                "dict-open",
                "dict-downloads",
                "dict-roles",
                "dict-fields",
                "dict-omissions",
                "data-open",
                "data-filter",
                "data-search",
                "data-colsearch",
                "data-export",
                "panels-intro",
                "conclusion",
            ]
        );
    }

    #[test]
    fn concept_from_content_type_maps_known_tokens() {
        assert_eq!(concept_from_content_type("zip_code"), Some("geo.zip_code"));
        assert_eq!(
            concept_from_content_type("unique_id"),
            Some("id.surrogate_key")
        );
        assert_eq!(
            concept_from_content_type("datetime"),
            Some("time.event_timestamp")
        );
        assert_eq!(concept_from_content_type("free_text"), None);
    }

    #[test]
    fn concept_from_content_type_splits_country_name_from_country_code() {
        // issue #4524: a name and a code are not join-compatible, which is why the vocabulary
        // already splits `geo.state`/`geo.state_fips` and `geo.county`/`geo.county_fips`. Both
        // country content_types used to collapse onto `geo.country`.
        assert_eq!(concept_from_content_type("country"), Some("geo.country"));
        assert_eq!(
            concept_from_content_type("country_code"),
            Some("geo.country_code")
        );
        // a time zone names the REGION observing a clock rule, so it is a `geo.*` identity
        // rather than a `time.*` axis. It had no concept at all before #4524.
        assert_eq!(concept_from_content_type("time_zone"), Some("geo.timezone"));
    }

    #[test]
    fn every_deterministic_concept_is_in_the_vocabulary() {
        // `coerce_role_concept` writes a deterministic seed straight onto the entry without
        // re-validating it, and `parse_llm_dictionary_response` rejects any concept outside
        // `CONCEPT_VOCAB` — so a seed missing from the vocabulary would emit a token the
        // dictionary's own parser refuses to read back. Guards every future mapping, not just
        // the ones #4524 added.
        for &content_type in CONTENT_TYPE_VOCAB {
            if let Some(concept) = concept_from_content_type(content_type) {
                assert!(
                    CONCEPT_VOCAB.contains(&concept),
                    "content_type `{content_type}` seeds `{concept}`, which is not in \
                     CONCEPT_VOCAB"
                );
            }
        }
    }

    #[test]
    fn coerce_role_concept_resets_a_country_name_concept_on_a_country_code() {
        // the split only bites if the reconciliation enforces it: `country_code` has no
        // admissible refinements, so the name concept is a contradiction and is reset (#4524).
        assert_eq!(
            coerced_role_concept("country_code", "dimension", "geo.country", "String"),
            ("dimension".to_string(), "geo.country_code".to_string())
        );
        // ... and the reverse direction, so a code concept cannot squat on a name column.
        assert_eq!(
            coerced_role_concept("country", "dimension", "geo.country_code", "String"),
            ("dimension".to_string(), "geo.country".to_string())
        );
        // a time zone is a dimension, never a temporal axis: `is_temporal_content_type` matches
        // `time`, not `time_zone`, so a stray `time.*` concept is the dissenter here.
        assert_eq!(
            coerced_role_concept("time_zone", "dimension", "geo.timezone", "String"),
            ("dimension".to_string(), "geo.timezone".to_string())
        );
        // Seeding `time_zone` moved it from the namespace-mismatch branch to the deterministic
        // one, so this is the arm whose OUTPUT actually changed: a dissenting `time.*` concept
        // used to be reset to the routeless `"unknown"`, and is now reset to the specific
        // `geo.timezone`. Strictly better — the column keeps a routable identity — and the route
        // is `Route::Dimension` either way, so nothing downstream of viz moves.
        assert_eq!(
            coerced_role_concept("time_zone", "dimension", "time.event_timestamp", "String"),
            ("dimension".to_string(), "geo.timezone".to_string())
        );
    }

    #[test]
    fn concept_from_content_type_seeds_an_ip_address_as_a_geo_identity() {
        // issue #4524: `ip_address` had no concept at all. It is `geo.*` rather than `pii.*` so it
        // keeps a join identity and signals that `geocode iplookup` applies; the sensitivity is
        // carried by the PII-location quality flag instead (see formatters).
        assert_eq!(
            concept_from_content_type("ip_address"),
            Some("geo.ip_address")
        );
        // ... and it is linkable, exactly like the `geo.street_address` precedent it follows.
        assert!(is_linkable_concept("geo.ip_address"));
        assert!(is_linkable_concept("geo.street_address"));
        // IPv6 gets the SAME concept: `geocode iplookup` parses `std::net::IpAddr`, which accepts
        // both families, so an IPv6 column is equally locatable and equally sensitive. An earlier
        // draft of this test asserted it stayed concept-less, which codified the inconsistency.
        assert_eq!(
            concept_from_content_type("ipv6_address"),
            Some("geo.ip_address")
        );
        // a MAC address stays concept-less: it identifies a NIC, not a place, and no qsv command
        // resolves one to a location.
        assert_eq!(concept_from_content_type("mac_address"), None);
    }

    #[test]
    fn zcta_is_a_distinct_concept_from_a_mailing_zip() {
        // issue #4524: a ZIP is a mail-delivery route set, a ZCTA is a tabulation area. Both are
        // in the vocabulary and neither is seeded from the other's content_type -- `zip_code` is
        // a mailing ZIP, and no content_type asserts "these are tabulation codes".
        assert!(CONCEPT_VOCAB.contains(&"geo.zcta"));
        assert_eq!(concept_from_content_type("zip_code"), Some("geo.zip_code"));
        // both are regions a denominator can hang on
        assert!(DENOMINATOR_REGION_CONCEPTS.contains(&"geo.zcta"));
        assert!(DENOMINATOR_REGION_CONCEPTS.contains(&"geo.zip_code"));
    }

    #[test]
    fn denominator_region_concepts_cover_the_new_region_identities() {
        // a place is a boundary region a per-region denominator hangs on exactly as a county is,
        // and splitting the country concept must not cost a code-form column its hint (#4524).
        assert!(DENOMINATOR_REGION_CONCEPTS.contains(&"geo.place_fips"));
        assert!(DENOMINATOR_REGION_CONCEPTS.contains(&"geo.country_code"));
        // a timezone or a gazetteer id keys no polygon, so neither can carry a denominator.
        assert!(!DENOMINATOR_REGION_CONCEPTS.contains(&"geo.timezone"));
        assert!(!DENOMINATOR_REGION_CONCEPTS.contains(&"geo.geonames_id"));
    }

    #[test]
    fn is_linkable_concept_excludes_pii_and_unknown() {
        assert!(is_linkable_concept("geo.zip_code"));
        assert!(is_linkable_concept("nyc.bbl"));
        assert!(is_linkable_concept("id.foreign_key"));
        assert!(!is_linkable_concept("pii.email"));
        assert!(!is_linkable_concept("category.status"));
        assert!(!is_linkable_concept("unknown"));
        assert!(!is_linkable_concept(""));
    }

    #[test]
    fn generate_code_based_dictionary_seeds_concept_and_role() {
        let stats = vec![
            StatsRecord {
                field:       "id".to_string(),
                r#type:      "Integer".to_string(),
                cardinality: 3,
                nullcount:   0,
                min:         "1".to_string(),
                max:         "3".to_string(),
                addl_cols:   IndexMap::new(),
            },
            StatsRecord {
                field:       "created".to_string(),
                r#type:      "Date".to_string(),
                cardinality: 2,
                nullcount:   0,
                min:         "2020-01-01".to_string(),
                max:         "2020-12-31".to_string(),
                addl_cols:   IndexMap::new(),
            },
        ];
        let freqs = vec![
            FrequencyRecord {
                field:      "id".to_string(),
                value:      "<ALL_UNIQUE>".to_string(),
                count:      3,
                percentage: 100.0,
                rank:       1.0,
            },
            FrequencyRecord {
                field:      "created".to_string(),
                value:      "2020-01-01".to_string(),
                count:      1,
                percentage: 50.0,
                rank:       1.0,
            },
            FrequencyRecord {
                field:      "created".to_string(),
                value:      "2020-12-31".to_string(),
                count:      1,
                percentage: 50.0,
                rank:       2.0,
            },
        ];
        let entries = generate_code_based_dictionary(&stats, &freqs, 50, 5, 0, &[], true);

        let id = entries.iter().find(|e| e.name == "id").unwrap();
        assert!(id.is_unique_id);
        assert_eq!(id.concept, "id.surrogate_key");
        assert_eq!(id.role, "identifier");

        let created = entries.iter().find(|e| e.name == "created").unwrap();
        assert_eq!(created.concept, "time.date");
        assert_eq!(created.role, "timestamp");

        // With the flag off, no concept/role is seeded.
        let off = generate_code_based_dictionary(&stats, &freqs, 50, 5, 0, &[], false);
        assert_eq!(off.iter().find(|e| e.name == "id").unwrap().concept, "");
        assert_eq!(off.iter().find(|e| e.name == "id").unwrap().role, "");
    }

    #[test]
    fn combine_backfills_concept_from_content_type_when_llm_omits_it() {
        // A model returns a valid content_type ("zip_code") but omits "concept".
        // The merge path must backfill the deterministic concept mapping
        // ("geo.zip_code") rather than coercing straight to "unknown".
        let code = vec![blank_entry("zip")];
        let mut llm = HashMap::new();
        llm.insert(
            "zip".to_string(),
            LlmDictField {
                label:        "ZIP".to_string(),
                description:  "postal code".to_string(),
                content_type: "zip_code".to_string(),
                concept:      String::new(),
                role:         "dimension".to_string(),
                null_values:  Vec::new(),
                gauge_range:  None,
                currency:     None,
                unit:         None,
                aggregation:  None,
                geo_level:    None,
            },
        );
        let combined = combine_dictionary_entries(code, &llm, true);
        assert_eq!(combined[0].content_type, "zip_code");
        assert_eq!(
            combined[0].concept, "geo.zip_code",
            "concept must backfill from the merged content_type, not fall back to unknown"
        );

        // Same backfill when the model emits the literal "unknown" concept (a valid
        // vocab token) alongside a mappable content_type.
        let code = vec![blank_entry("zip2")];
        let mut llm = HashMap::new();
        llm.insert(
            "zip2".to_string(),
            LlmDictField {
                label:        "ZIP".to_string(),
                description:  "postal code".to_string(),
                content_type: "zip_code".to_string(),
                concept:      "unknown".to_string(),
                role:         "dimension".to_string(),
                null_values:  Vec::new(),
                gauge_range:  None,
                currency:     None,
                unit:         None,
                aggregation:  None,
                geo_level:    None,
            },
        );
        let combined = combine_dictionary_entries(code, &llm, true);
        assert_eq!(
            combined[0].concept, "geo.zip_code",
            "a literal \"unknown\" concept must still backfill from content_type"
        );

        // No content_type mapping → still "unknown".
        let code = vec![blank_entry("notes")];
        let mut llm = HashMap::new();
        llm.insert(
            "notes".to_string(),
            LlmDictField {
                label:        "Notes".to_string(),
                description:  "free text".to_string(),
                content_type: "free_text".to_string(),
                concept:      String::new(),
                role:         String::new(),
                null_values:  Vec::new(),
                gauge_range:  None,
                currency:     None,
                unit:         None,
                aggregation:  None,
                geo_level:    None,
            },
        );
        let combined = combine_dictionary_entries(code, &llm, true);
        assert_eq!(combined[0].concept, "unknown");
    }
}
