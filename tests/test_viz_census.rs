//! Request-level tests for `viz --geojson auto` against a mock `TIGERweb` service.
//!
//! These assert things that cannot be observed from the rendered output: which states were
//! actually requested, and that a repeated run issues NO request at all. Pointing qsv at a local
//! mock (via `QSV_CENSUS_TIGERWEB_URL`) rather than the live Census service also keeps the suite
//! hermetic — the assertions are about qsv's behavior, not the Bureau's uptime.

use std::{
    net::SocketAddr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
};

use actix_web::{App, HttpRequest, HttpResponse, HttpServer, dev::ServerHandle, rt, web};
use serial_test::serial;

use crate::workdir::Workdir;

const BIND_HOST: &str = "127.0.0.1";

/// Read one percent-encoded query parameter. Hand-rolled rather than pulled from a crate so the
/// test does not depend on an optional dependency being enabled by the feature set under test.
fn query_param(query: &str, want: &str) -> String {
    for pair in query.split('&') {
        let Some((k, v)) = pair.split_once('=') else {
            continue;
        };
        if k != want {
            continue;
        }
        let bytes = v.as_bytes();
        let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
        let mut i = 0;
        while i < bytes.len() {
            match bytes[i] {
                b'%' if i + 2 < bytes.len() => {
                    if let Ok(b) = u8::from_str_radix(&v[i + 1..i + 3], 16) {
                        out.push(b);
                        i += 3;
                    } else {
                        out.push(bytes[i]);
                        i += 1;
                    }
                },
                b'+' => {
                    out.push(b' ');
                    i += 1;
                },
                b => {
                    out.push(b);
                    i += 1;
                },
            }
        }
        return String::from_utf8_lossy(&out).into_owned();
    }
    String::new()
}

/// What the mock observed: how many requests arrived, and every `where` clause it was asked for.
#[derive(Clone, Default)]
pub(crate) struct Observed {
    pub(crate) requests:       Arc<AtomicUsize>,
    pub(crate) where_clauses:  Arc<Mutex<Vec<String>>>,
    /// raw query strings of county-layer requests, for asserting on paging/generalization params
    pub(crate) county_queries: Arc<Mutex<Vec<String>>>,
    /// raw query strings of States-layer requests (#4681)
    pub(crate) state_queries:  Arc<Mutex<Vec<String>>>,
}

/// `TIGERweb`'s firewall page, byte for byte as the live service sent it (#4682): HTTP 200,
/// `text/html`, served in place of a response it judges too large.
const WAF_REJECTED_BODY: &str = "<html><head><title>Request Rejected</title></head><body>The \
                                 requested URL was rejected. Please consult with your \
                                 administrator.<br><br>Your support ID is: \
                                 13427891564991414132</body></html>";

fn waf_rejected() -> HttpResponse {
    HttpResponse::Ok()
        .content_type("text/html; charset=utf-8")
        .body(WAF_REJECTED_BODY)
}

/// The service catalog: one ACS vintage.
async fn serve_catalog(o: web::Data<Observed>) -> HttpResponse {
    o.requests.fetch_add(1, Ordering::SeqCst);
    HttpResponse::Ok().json(serde_json::json!({
        "services": [
            {"name": "TIGERweb/tigerWMS_ACS2023", "type": "MapServer"},
            {"name": "TIGERweb/tigerWMS_ACS2019", "type": "MapServer"}
        ]
    }))
}

/// Layer catalog. Deliberately uses ids that are NOT the live service's, so a test that passes
/// here could not be relying on a hardcoded id.
async fn serve_mapserver(o: web::Data<Observed>) -> HttpResponse {
    o.requests.fetch_add(1, Ordering::SeqCst);
    HttpResponse::Ok().json(serde_json::json!({
        "layers": [
            {"id": 77, "name": "Counties"},
            {"id": 88, "name": "2020 Census ZIP Code Tabulation Areas"},
            // The ZCTA layer's name must be matched on a SUBSTRING (it carries the delineation
            // year), so its Labels sibling contains that substring too. Left UNROUTED: if the
            // matcher ever selects it, every ZCTA resolution 404s instead of silently doubling
            // the probe count and merging label points into the boundary set (roborev 4562).
            {"id": 89, "name": "2020 Census ZIP Code Tabulation Areas Labels"},
            {"id": 99, "name": "Census Tracts"},
            // A Census place is a union of two catalog entries (#4540). Each has a `... Labels`
            // sibling carrying label POINTS; those ids are deliberately left UNROUTED below, so
            // selecting one 404s and fails the test loudly instead of silently drawing nothing.
            {"id": 28, "name": "Incorporated Places"},
            {"id": 29, "name": "Incorporated Places Labels"},
            {"id": 30, "name": "Census Designated Places"},
            {"id": 31, "name": "Census Designated Places Labels"},
            // #4681. The Labels sibling is left UNROUTED, like every other one here.
            {"id": 55, "name": "States"},
            {"id": 56, "name": "States Labels"}
        ]
    }))
}

/// Build a county feature for a GEOID, with a tiny square polygon.
fn county_feature(geoid: &str, x: f64) -> serde_json::Value {
    serde_json::json!({
        "type": "Feature",
        // AREALAND in square metres, as TIGERweb publishes it — the fetch declares that unit so
        // `--denominator-key properties.AREALAND` needs no --denominator-unit (issue #4414)
        "properties": {"GEOID": geoid, "NAME": format!("County {geoid}"), "AREALAND": 1_500_000_000_i64},
        "geometry": {
            "type": "Polygon",
            "coordinates": [[[x, 0.0], [x, 1.0], [x + 1.0, 1.0], [x + 1.0, 0.0], [x, 0.0]]]
        }
    })
}

/// One place polygon. The two place layers share a 7-digit numbering space and are disjoint, so
/// the fixture's ids are enough to tell which layer answered.
fn place_feature(geoid: &str, name: &str, x: f64) -> serde_json::Value {
    serde_json::json!({
        "type": "Feature",
        "properties": {"GEOID": geoid, "NAME": name, "AREALAND": 1_000_000_i64},
        "geometry": {
            "type": "Polygon",
            "coordinates": [[[x, 0.0], [x, 1.0], [x + 1.0, 1.0], [x + 1.0, 0.0], [x, 0.0]]]
        }
    })
}

/// The fixture's place universe, split across the two catalog entries exactly as Census splits
/// it. Deliberately CDP-majority: an incorporated-only resolver scores 1/4 on this column, which
/// is below `LAYER_PROBE_MIN_RATIO` (0.5), so `--geojson auto` refuses it outright. That refusal
/// is the user-visible #4540 bug, and it is what the auto test below pins.
const INCORPORATED_PLACES: [(&str, &str); 1] = [("4214584", "Coaldale borough")];
const DESIGNATED_PLACES: [(&str, &str); 3] = [
    ("4228360", "Ganister CDP"),
    ("4270020", "Shelltown CDP"),
    ("4201234", "Sample CDP"),
];

/// Answer a place query from one half of the universe: echo back only the ids this layer owns
/// that the `where` clause actually asked for. A fixed response regardless of the query would
/// make every probe score 1/1 and hide the ratio the layer choice turns on.
fn place_response(
    o: &web::Data<Observed>,
    req: &HttpRequest,
    universe: &[(&str, &str)],
) -> HttpResponse {
    o.requests.fetch_add(1, Ordering::SeqCst);
    let where_clause = query_param(req.query_string(), "where");
    o.where_clauses.lock().unwrap().push(where_clause.clone());

    // `STATE IN (...)` is the geometry fetch (every id this layer owns); `GEOID IN (...)` is the
    // probe (only the ids named).
    let features: Vec<serde_json::Value> = universe
        .iter()
        .enumerate()
        .filter(|(_, (geoid, _))| {
            where_clause.starts_with("STATE IN") || where_clause.contains(&format!("'{geoid}'"))
        })
        .map(|(i, (geoid, name))| {
            #[allow(clippy::cast_precision_loss)]
            place_feature(geoid, name, i as f64 * 2.0)
        })
        .collect();
    HttpResponse::Ok().json(serde_json::json!({
        "type": "FeatureCollection", "features": features
    }))
}

/// `Incorporated Places` (id 28) — half of the place union.
async fn serve_incorporated_places_query(o: web::Data<Observed>, req: HttpRequest) -> HttpResponse {
    place_response(&o, &req, &INCORPORATED_PLACES)
}

/// `Census Designated Places` (id 30) — the half that resolved against nothing before #4540.
async fn serve_cdp_query(o: web::Data<Observed>, req: HttpRequest) -> HttpResponse {
    place_response(&o, &req, &DESIGNATED_PLACES)
}

/// The county layer. Records the `where` clause, and returns the two Pennsylvania counties the
/// fixture uses whenever state 42 is requested.
async fn serve_county_query(o: web::Data<Observed>, req: HttpRequest) -> HttpResponse {
    o.requests.fetch_add(1, Ordering::SeqCst);
    let where_clause = query_param(req.query_string(), "where");
    o.where_clauses.lock().unwrap().push(where_clause.clone());
    o.county_queries
        .lock()
        .unwrap()
        .push(req.query_string().to_string());

    // #4682: the firewall refuses by response SIZE. State 36's geometry fetch is refused while a
    // page asks for more than 100 records and honoured (with real paging) below that; state 37's
    // is refused at every size. Probes (`GEOID IN`, no geometry) always pass, as on the live
    // service — which is exactly why the failure was charged to the column rather than the fetch.
    if where_clause.contains("'36") || where_clause.contains("'37") {
        let is_ny = where_clause.contains("'36");
        let all: Vec<&str> = if is_ny {
            vec!["36001", "36047", "36061"]
        } else {
            vec!["37119", "37183"]
        };
        if where_clause.starts_with("STATE IN") {
            let count: usize = query_param(req.query_string(), "resultRecordCount")
                .parse()
                .unwrap_or(usize::MAX);
            if !is_ny || count > 100 {
                return waf_rejected();
            }
            let offset: usize = query_param(req.query_string(), "resultOffset")
                .parse()
                .unwrap_or(0);
            let page: Vec<serde_json::Value> = all
                .iter()
                .enumerate()
                .skip(offset)
                .take(count)
                .map(|(i, g)| county_feature(g, 30.0 + 2.0 * i as f64))
                .collect();
            let more = offset + page.len() < all.len();
            return HttpResponse::Ok().json(serde_json::json!({
                "type": "FeatureCollection",
                "features": page,
                "exceededTransferLimit": more
            }));
        }
        let features: Vec<serde_json::Value> = all
            .iter()
            .filter(|g| where_clause.contains(&format!("'{g}'")))
            .map(|g| county_feature(g, 30.0))
            .collect();
        return HttpResponse::Ok().json(serde_json::json!({
            "type": "FeatureCollection",
            "features": features
        }));
    }

    // The county NAME table (issue #4417 Part B): `where=1=1`, no geometry. The fixture carries
    // the three collision shapes the resolver must handle — a name unique nationally, a name
    // shared ACROSS states (Washington), and a BASENAME shared WITHIN one state (Baltimore
    // County vs Baltimore city, which no state hint can separate).
    if where_clause == "1=1" {
        let row = |geoid: &str, name: &str, basename: &str, state: &str| {
            serde_json::json!({
                "type": "Feature",
                "geometry": serde_json::Value::Null,
                "properties": {
                    "GEOID": geoid, "NAME": name, "BASENAME": basename, "STATE": state
                }
            })
        };
        return HttpResponse::Ok().json(serde_json::json!({
            "type": "FeatureCollection",
            "features": [
                row("42003", "Allegheny County", "Allegheny", "42"),
                row("42101", "Philadelphia County", "Philadelphia", "42"),
                row("42125", "Washington County", "Washington", "42"),
                row("24043", "Washington County", "Washington", "24"),
                row("24005", "Baltimore County", "Baltimore", "24"),
                row("24510", "Baltimore city", "Baltimore", "24"),
                row("25013", "Hampden County", "Hampden", "25"),
            ]
        }));
    }

    // State 06 exists as far as a geometry-free PROBE is concerned, but its geometry fetch comes
    // back empty. That split lets a test drive a candidate column that ranks well and then cannot
    // be fetched — the fall-through case in `resolve_smart_auto_geojson`. Empty rather than a 5xx
    // on purpose: a 5xx is classified TRANSIENT and must abort the whole run (a service outage is
    // not a reason to silently draw a different column's map), so it would model the wrong thing.
    // geometry-free probe vs. the real fetch — both answer from the same fixture
    // State 12 answers probes but its geometry fetch is UNWELL (5xx -> transient). Distinct from
    // state 06's empty-but-healthy answer, so the two failure classes can be told apart.
    // State 53: an ELONGATED state — eight counties in a row and one far along the same line, the
    // shape of Florida's panhandle. Every county is the data's own, so the extent-outlier check
    // must not report any of them. Same nine features for the probe and the fetch: the fixture's
    // data names all nine, so the probe scores exactly 1.0.
    if where_clause.contains("'53") {
        let mut features: Vec<serde_json::Value> = (0..8)
            .map(|i| county_feature(&format!("530{:02}", 2 * i + 1), f64::from(i)))
            .collect();
        features.push(county_feature("53017", 40.0));
        return HttpResponse::Ok().json(serde_json::json!({
            "type": "FeatureCollection",
            "features": features
        }));
    }
    if where_clause.starts_with("STATE IN") && where_clause.contains("12") {
        return HttpResponse::InternalServerError().body("boom");
    }
    let features = if where_clause.contains("12") {
        vec![county_feature("12086", 12.0), county_feature("12099", 14.0)]
    } else if where_clause.contains("06") {
        if where_clause.starts_with("GEOID IN") {
            vec![county_feature("06001", 8.0), county_feature("06075", 10.0)]
        } else {
            vec![]
        }
    } else if where_clause.contains("24") {
        let mut features = vec![
            county_feature("24005", 16.0),
            county_feature("24510", 18.0),
            county_feature("24043", 20.0),
        ];
        // a multi-state fetch must serve BOTH states, or a test's coverage gate fails for a
        // reason that has nothing to do with what it is testing
        if where_clause.contains("42") {
            features.push(county_feature("42003", 0.0));
            features.push(county_feature("42101", 2.0));
            features.push(county_feature("42125", 6.0));
        }
        features
    } else if where_clause.contains("42") {
        let mut features = vec![county_feature("42003", 0.0), county_feature("42101", 2.0)];
        // Only a STATE-scoped FETCH gets the extra county. A geometry-free PROBE counts what it
        // gets back, so answering a two-code `GEOID IN` probe with a third county would score
        // that candidate above 1.0 and silently re-rank every smart-path candidate test.
        if where_clause.starts_with("STATE IN") {
            features.push(county_feature("42125", 6.0));
        }
        // a geocode-hinted Springfield MA resolves to Hampden County; serve it whenever state 25
        // rides along with 42 (the geocode-auto tests span both states in one fetch)
        if where_clause.contains("25") {
            features.push(county_feature("25013", 4.0));
        }
        features
    } else if where_clause.contains("25") {
        vec![county_feature("25013", 4.0)]
    } else {
        vec![]
    };
    HttpResponse::Ok().json(serde_json::json!({
        "type": "FeatureCollection",
        "features": features
    }))
}

/// One state polygon, carrying both keys the States layer offers (#4681).
fn state_feature(geoid: &str, stusab: &str, name: &str, x: f64) -> serde_json::Value {
    serde_json::json!({
        "type": "Feature",
        "properties": {"GEOID": geoid, "STUSAB": stusab, "NAME": name, "AREALAND": 100_000_000_000_i64},
        "geometry": {
            "type": "Polygon",
            "coordinates": [[[x, 10.0], [x, 11.0], [x + 1.0, 11.0], [x + 1.0, 10.0], [x, 10.0]]]
        }
    })
}

/// The States layer (#4681): answers `GEOID IN (...)` from a fixture that includes an island area
/// (GU), whose polygon exists though the ACS has no population for it.
async fn serve_state_query(o: web::Data<Observed>, req: HttpRequest) -> HttpResponse {
    o.requests.fetch_add(1, Ordering::SeqCst);
    let where_clause = query_param(req.query_string(), "where");
    o.where_clauses.lock().unwrap().push(where_clause.clone());
    o.state_queries
        .lock()
        .unwrap()
        .push(req.query_string().to_string());
    let features: Vec<serde_json::Value> = [
        ("06", "CA", "California", 40.0),
        ("24", "MD", "Maryland", 38.0),
        ("36", "NY", "New York", 42.0),
        ("42", "PA", "Pennsylvania", 44.0),
        ("66", "GU", "Guam", 46.0),
        // TIGERweb's own spellings, which differ from everyday use (#4694)
        (
            "69",
            "MP",
            "Commonwealth of the Northern Mariana Islands",
            48.0,
        ),
        ("78", "VI", "United States Virgin Islands", 50.0),
        // far from the rest, so it is an extent outlier once 8+ states are drawn (#4735)
        ("02", "AK", "Alaska", -150.0),
        // with the states above, a states-only set of 8+ regions that includes Alaska and Hawaii
        ("09", "CT", "Connecticut", 52.0),
        ("25", "MA", "Massachusetts", 54.0),
        ("34", "NJ", "New Jersey", 56.0),
        ("15", "HI", "Hawaii", -157.0),
    ]
    .iter()
    .filter(|(geoid, ..)| where_clause.contains(&format!("'{geoid}'")))
    .map(|(geoid, usps, name, x)| state_feature(geoid, usps, name, *x))
    .collect();
    HttpResponse::Ok().json(serde_json::json!({
        "type": "FeatureCollection",
        "features": features
    }))
}

/// The ZCTA and tract layers never match this fixture's codes, so the probe rejects them.
async fn serve_empty_query(o: web::Data<Observed>, req: HttpRequest) -> HttpResponse {
    o.requests.fetch_add(1, Ordering::SeqCst);
    o.where_clauses
        .lock()
        .unwrap()
        .push(query_param(req.query_string(), "where"));
    HttpResponse::Ok().json(serde_json::json!({
        "type": "FeatureCollection",
        "features": []
    }))
}

/// The Census DATA API (issue #4395) — a different service from `TIGERweb`: tabular ACS estimates,
/// returned as an array of arrays whose first row names the columns.
async fn serve_acs(o: web::Data<Observed>, req: HttpRequest) -> HttpResponse {
    o.requests.fetch_add(1, Ordering::SeqCst);
    let q = req.query_string();
    o.where_clauses
        .lock()
        .unwrap()
        .push(format!("acs?{}", query_param(q, "for")));
    // an API key must never be required — and when one IS set, it must arrive
    let for_clause = query_param(q, "for");
    // What the live API does for a county query `in=` a state it has no rows for — an island area
    // the ACS does not cover, or no state at all: 204 with an EMPTY body (#4680).
    if for_clause.starts_with("county") && query_param(q, "in") == "state:60" {
        return HttpResponse::NoContent().finish();
    }
    if for_clause.starts_with("county") {
        HttpResponse::Ok().json(serde_json::json!([
            ["B01003_001E", "NAME", "state", "county"],
            ["1250578", "Allegheny County, Pennsylvania", "42", "003"],
            ["1603797", "Philadelphia County, Pennsylvania", "42", "101"]
        ]))
    } else {
        HttpResponse::Ok().json(serde_json::json!([
            ["B01003_001E", "NAME", "state"],
            ["12989208", "Pennsylvania", "42"],
            ["19571216", "New York", "36"]
        ]))
    }
}

/// What the Bureau actually serves for a missing or invalid key: a 302 to `missing_key.html`,
/// which answers **HTTP 200 with HTML**. Not an error status — which is precisely why the raw
/// failure is "response is not valid JSON" rather than anything about credentials.
async fn serve_missing_key(o: web::Data<Observed>) -> HttpResponse {
    o.requests.fetch_add(1, Ordering::SeqCst);
    HttpResponse::Ok()
        .content_type("text/html")
        .body("<html><head><title>Missing Key</title></head><body>Missing Key</body></html>")
}

async fn run_webserver(
    tx: std::sync::mpsc::Sender<Result<(ServerHandle, SocketAddr), String>>,
    observed: Observed,
) -> std::io::Result<()> {
    let server_builder = HttpServer::new(move || {
        App::new()
            .app_data(web::Data::new(observed.clone()))
            .service(web::resource("/TIGERweb").to(serve_catalog))
            .service(web::resource("/TIGERweb/tigerWMS_ACS2023/MapServer").to(serve_mapserver))
            .service(web::resource("/TIGERweb/tigerWMS_ACS2019/MapServer").to(serve_mapserver))
            .service(
                web::resource("/TIGERweb/tigerWMS_ACS2023/MapServer/77/query")
                    .to(serve_county_query),
            )
            .service(
                web::resource("/TIGERweb/tigerWMS_ACS2023/MapServer/88/query")
                    .to(serve_empty_query),
            )
            .service(
                web::resource("/TIGERweb/tigerWMS_ACS2023/MapServer/99/query")
                    .to(serve_empty_query),
            )
            // Only the two POLYGON place layers are routed. Their `Labels` siblings (29, 31) are
            // deliberately unrouted: a matcher that ever selects one gets a 404, not a quiet
            // boundary-free map.
            .service(
                web::resource("/TIGERweb/tigerWMS_ACS2023/MapServer/28/query")
                    .to(serve_incorporated_places_query),
            )
            .service(
                web::resource("/TIGERweb/tigerWMS_ACS2023/MapServer/30/query").to(serve_cdp_query),
            )
            .service(
                web::resource("/TIGERweb/tigerWMS_ACS2023/MapServer/55/query")
                    .to(serve_state_query),
            )
            // the Data API lives under its own root; only 2023 is "published" here, so the
            // vintage probe has to walk back to find it
            .service(web::resource("/data/2023/acs/acs5").to(serve_acs))
            // a vintage that answers like an unkeyed request, so the key hint can be observed
            .service(web::resource("/data/2019/acs/acs5").to(serve_missing_key))
    });
    let bound = match server_builder.bind((BIND_HOST, 0)) {
        Ok(b) => b,
        Err(e) => {
            let _ = tx.send(Err(format!("bind failed: {e}")));
            return Err(e);
        },
    };
    let addr = match bound.addrs().into_iter().next() {
        Some(a) => a,
        None => {
            let _ = tx.send(Err("bind succeeded but no address reported".to_string()));
            return Err(std::io::Error::other("addrs() empty"));
        },
    };
    let server = bound.run();
    let _ = tx.send(Ok((server.handle(), addr)));
    server.await
}

/// Start the mock, run `f` with its base URL, then shut it down.
pub(crate) fn with_mock_tigerweb<F: FnOnce(&str, &Observed)>(f: F) {
    let observed = Observed::default();
    let server_observed = observed.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    let handle =
        thread::spawn(move || rt::System::new().block_on(run_webserver(tx, server_observed)));
    let (server_handle, addr) = rx
        .recv()
        .expect("mock server thread died")
        .expect("mock server failed to bind");

    let base = format!("http://{BIND_HOST}:{}", addr.port());
    f(&base, &observed);

    rt::System::new().block_on(server_handle.stop(true));
    let _ = handle.join();
}

// `--geojson auto` must request ONLY the states the data names. A nationwide fetch is the failure
// this guards: the ZCTA layer alone runs to hundreds of MB, and a national county layer is a
// pointless download for a two-county dataset. Also proves the layer id is read from the catalog
// rather than hardcoded — the mock serves Counties as layer 77, which the live service never uses.
#[test]
#[serial]
fn viz_geojson_auto_scopes_the_fetch_to_the_states_present() {
    let wrk = Workdir::new("viz_geojson_auto_scopes_the_fetch_to_the_states_present");
    wrk.create_from_string("pa.csv", "fips,cases\n42003,10\n42101,20\n");

    with_mock_tigerweb(|base, observed| {
        let mut cmd = wrk.command("viz");
        cmd.args([
            "choropleth",
            "pa.csv",
            "--locations",
            "fips",
            "--value",
            "cases",
            "--location-mode",
            "geojson-id",
            "--geojson",
            "auto",
        ])
        .env("QSV_CENSUS_TIGERWEB_URL", base)
        .env(
            "QSV_CACHE_DIR",
            wrk.path("boundary-cache").to_string_lossy().to_string(),
        );
        let out = wrk.output(&mut cmd);
        assert!(out.status.success(), "auto resolution failed");

        let clauses = observed.where_clauses.lock().unwrap().clone();
        assert!(!clauses.is_empty(), "no query reached the service");

        // the geometry fetch is state-scoped, and to state 42 ONLY
        let state_scoped: Vec<&String> = clauses
            .iter()
            .filter(|c| c.starts_with("STATE IN"))
            .collect();
        assert!(
            !state_scoped.is_empty(),
            "no state-scoped county query was issued, got: {clauses:?}"
        );
        for clause in state_scoped {
            assert_eq!(
                clause, "STATE IN ('42')",
                "fetch was not scoped to the data's states"
            );
        }
        // nothing may ask for every feature
        assert!(
            !clauses
                .iter()
                .any(|c| c.trim() == "1=1" || c.trim().is_empty()),
            "a nationwide (unfiltered) query was issued: {clauses:?}"
        );
    });
}

// A Census place is an incorporated place OR a census designated place, and one column routinely
// holds both (#4540). Before the union, `census:place` resolved only the incorporated half and
// every CDP row silently dropped out of the map. Asserts the MERGE: both layers are queried and
// both features land in one boundary set.
#[test]
#[serial]
fn viz_geojson_census_place_unions_incorporated_and_designated_places() {
    let wrk = Workdir::new("viz_geojson_census_place_unions_incorporated_and_designated_places");
    // 4214584 = Coaldale borough (incorporated), 4228360 = Ganister CDP
    wrk.create_from_string("places.csv", "place,cases\n4214584,10\n4228360,20\n");
    let cache = wrk.path("boundary-cache").to_string_lossy().to_string();

    with_mock_tigerweb(|base, observed| {
        let mut cmd = wrk.command("viz");
        cmd.args([
            "choropleth",
            "places.csv",
            "--locations",
            "place",
            "--value",
            "cases",
            "--location-mode",
            "geojson-id",
            "--geojson",
            "census:place",
        ])
        .env("QSV_CENSUS_TIGERWEB_URL", base)
        .env("QSV_CACHE_DIR", &cache);
        let out = wrk.output(&mut cmd);
        assert!(out.status.success(), "census:place resolution failed");

        // Both halves were asked for. A resolver that stops at the first catalog match issues
        // only one of these.
        let requested = observed.where_clauses.lock().unwrap().clone();
        assert!(
            requested.iter().any(|c| c.starts_with("STATE IN")),
            "no state-scoped place query was issued: {requested:?}"
        );

        // ...and both halves' features are merged into ONE cached boundary set.
        let mut found = String::new();
        for entry in std::fs::read_dir(&cache).expect("cache dir").flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "geojson") {
                found = std::fs::read_to_string(&path).expect("read cached geojson");
                break;
            }
        }
        assert!(
            !found.is_empty(),
            "no boundary set was cached under {cache}"
        );
        assert!(
            found.contains("4214584"),
            "the incorporated place is missing from the union: {found}"
        );
        assert!(
            found.contains("4228360"),
            "the CDP is missing from the union — this is the #4540 bug: {found}"
        );
    });
}

// The half of #4540 the explicit-selector test above does NOT reach: `--geojson auto`, which
// goes probe_scores -> choose_layer -> Layer::ALL and consumes the SUMMED union score.
//
// The fixture column is CDP-majority (1 incorporated, 3 CDPs) on purpose. An incorporated-only
// resolver scores Place 1/4 = 0.25, below LAYER_PROBE_MIN_RATIO (0.5), so `auto` finds NO viable
// layer and errors out — the user-visible failure the issue reports. With the union it scores
// 4/4 and Place wins.
#[test]
#[serial]
fn viz_geojson_auto_resolves_a_cdp_majority_place_column() {
    let wrk = Workdir::new("viz_geojson_auto_resolves_a_cdp_majority_place_column");
    wrk.create_from_string(
        "places.csv",
        "place,cases\n4214584,10\n4228360,20\n4270020,30\n4201234,40\n",
    );
    let cache = wrk.path("boundary-cache").to_string_lossy().to_string();

    with_mock_tigerweb(|base, observed| {
        let mut cmd = wrk.command("viz");
        cmd.args([
            "choropleth",
            "places.csv",
            "--locations",
            "place",
            "--value",
            "cases",
            "--location-mode",
            "geojson-id",
            "--geojson",
            "auto",
        ])
        .env("QSV_CENSUS_TIGERWEB_URL", base)
        .env("QSV_CACHE_DIR", &cache);
        let out = wrk.output(&mut cmd);
        assert!(
            out.status.success(),
            "auto refused a CDP-majority place column - this is the #4540 bug: {}",
            String::from_utf8_lossy(&out.stderr)
        );

        // auto chose the place layer, and the boundary set carries BOTH halves
        let mut found = String::new();
        for entry in std::fs::read_dir(&cache).expect("cache dir").flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "geojson") {
                found = std::fs::read_to_string(&path).expect("read cached geojson");
                break;
            }
        }
        assert!(
            !found.is_empty(),
            "no boundary set was cached under {cache}"
        );
        assert!(
            found.contains("\"layer\":\"census:place\""),
            "auto did not resolve to the place layer: {found}"
        );
        for geoid in ["4214584", "4228360", "4270020", "4201234"] {
            assert!(
                found.contains(geoid),
                "{geoid} is missing from the auto-resolved union: {found}"
            );
        }

        // the probe asked BOTH halves for the codes, not just the incorporated one
        let clauses = observed.where_clauses.lock().unwrap().clone();
        let probes: Vec<&String> = clauses
            .iter()
            .filter(|c| c.starts_with("GEOID IN"))
            .collect();
        assert!(
            probes.len() >= 2,
            "the place probe did not query both catalog entries: {clauses:?}"
        );
    });
}

// The issue's "second run = zero network" criterion, asserted rather than timed: the second
// invocation must not reach the service at all — not even for the service catalog.
#[test]
#[serial]
fn viz_geojson_auto_second_run_makes_no_requests() {
    let wrk = Workdir::new("viz_geojson_auto_second_run_makes_no_requests");
    wrk.create_from_string("pa.csv", "fips,cases\n42003,10\n42101,20\n");
    let cache = wrk.path("boundary-cache").to_string_lossy().to_string();

    with_mock_tigerweb(|base, observed| {
        let run = || {
            let mut cmd = wrk.command("viz");
            cmd.args([
                "choropleth",
                "pa.csv",
                "--locations",
                "fips",
                "--value",
                "cases",
                "--location-mode",
                "geojson-id",
                "--geojson",
                "auto",
            ])
            .env("QSV_CENSUS_TIGERWEB_URL", base)
            .env("QSV_CACHE_DIR", &cache);
            let out = wrk.output(&mut cmd);
            assert!(out.status.success());
        };

        run();
        let after_first = observed.requests.load(Ordering::SeqCst);
        assert!(after_first > 0, "the first run should have fetched");

        run();
        assert_eq!(
            observed.requests.load(Ordering::SeqCst),
            after_first,
            "the second run must be served entirely from cache"
        );
    });
}

// A cache entry is keyed on the inputs, so a DIFFERENT dataset must not be served the previous
// one's boundaries — the failure mode a key built from a summary (rather than the scope itself)
// would have introduced.
#[test]
#[serial]
fn viz_geojson_auto_different_codes_refetch() {
    let wrk = Workdir::new("viz_geojson_auto_different_codes_refetch");
    wrk.create_from_string("a.csv", "fips,cases\n42003,10\n42101,20\n");
    wrk.create_from_string("b.csv", "fips,cases\n42003,10\n");
    let cache = wrk.path("boundary-cache").to_string_lossy().to_string();

    with_mock_tigerweb(|base, observed| {
        let run = |file: &str| {
            let mut cmd = wrk.command("viz");
            cmd.args([
                "choropleth",
                file,
                "--locations",
                "fips",
                "--value",
                "cases",
                "--location-mode",
                "geojson-id",
                "--geojson",
                "auto",
            ])
            .env("QSV_CENSUS_TIGERWEB_URL", base)
            .env("QSV_CACHE_DIR", &cache);
            let out = wrk.output(&mut cmd);
            assert!(out.status.success());
        };

        run("a.csv");
        let after_first = observed.requests.load(Ordering::SeqCst);
        run("b.csv");
        assert!(
            observed.requests.load(Ordering::SeqCst) > after_first,
            "a different code set must not be served the previous dataset's cache entry"
        );
    });
}

/// A dictionary tagging `fips` as a county-FIPS region column — what `viz smart` reads to find its
/// region column, since a concept only ever comes from a dictionary.
const COUNTY_DICT: &str = r#"{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "type": "object",
  "properties": {
    "fips": { "type": "string", "x-qsv": { "qsv_type": "String", "role": "dimension", "concept": "geo.county_fips" } },
    "cases": { "type": "number", "x-qsv": { "qsv_type": "Integer", "role": "measure", "concept": "measure.amount" } }
  }
}"#;

// The headline of issue #4416: `viz smart --geojson auto` with no boundary asset supplied. The
// region column is not named on the command line — it comes from the dictionary — so this can only
// work if resolution is DEFERRED until after stats and column semantics exist.
#[test]
#[serial]
fn viz_smart_geojson_auto_resolves_from_the_dictionary_region_column() {
    let wrk = Workdir::new("viz_smart_geojson_auto_resolves_from_the_dictionary_region_column");
    wrk.create_from_string(
        "pa.csv",
        "fips,cases\n42003,10\n42003,20\n42101,30\n42101,40\n42101,50\n",
    );
    wrk.create_from_string("dict.schema.json", COUNTY_DICT);

    with_mock_tigerweb(|base, observed| {
        let mut cmd = wrk.command("viz");
        cmd.args(["smart", "pa.csv", "--geojson", "auto", "--dictionary"])
            .arg(wrk.path("dict.schema.json"))
            .env("QSV_CENSUS_TIGERWEB_URL", base)
            .env(
                "QSV_CACHE_DIR",
                wrk.path("boundary-cache").to_string_lossy().to_string(),
            );
        let out = wrk.output(&mut cmd);
        assert!(out.status.success(), "deferred auto resolution failed");
        let html = String::from_utf8_lossy(&out.stdout);

        // a region choropleth keyed off the fetched boundaries, not a bare frequency bar
        assert!(
            html.contains(r#""featureidkey":"properties.GEOID""#),
            "expected the auto-resolved feature-id key: {html}"
        );
        assert!(
            html.contains("count by fips"),
            "expected the summary choropleth panel: {html}"
        );

        // the fetch was scoped to the state the data names, exactly as on the --locations path
        let clauses = observed.where_clauses.lock().unwrap().clone();
        assert!(
            clauses.iter().any(|c| c == "STATE IN ('42')"),
            "fetch was not scoped to the data's states: {clauses:?}"
        );
    });
}

// The zero-network criterion on the smart path. With a single region-code candidate there is
// nothing to choose between, so no probe is issued for the choice at all and the second run is
// served entirely from the boundary cache.
#[test]
#[serial]
fn viz_smart_geojson_auto_second_run_makes_no_requests() {
    let wrk = Workdir::new("viz_smart_geojson_auto_second_run_makes_no_requests");
    wrk.create_from_string("pa.csv", "fips,cases\n42003,10\n42101,20\n42101,30\n");
    wrk.create_from_string("dict.schema.json", COUNTY_DICT);
    let cache = wrk.path("boundary-cache").to_string_lossy().to_string();

    with_mock_tigerweb(|base, observed| {
        let run = || {
            let mut cmd = wrk.command("viz");
            cmd.args(["smart", "pa.csv", "--geojson", "auto", "--dictionary"])
                .arg(wrk.path("dict.schema.json"))
                .env("QSV_CENSUS_TIGERWEB_URL", base)
                .env("QSV_CACHE_DIR", &cache);
            let out = wrk.output(&mut cmd);
            assert!(out.status.success());
        };

        run();
        let after_first = observed.requests.load(Ordering::SeqCst);
        assert!(after_first > 0, "the first run should have fetched");

        run();
        assert_eq!(
            observed.requests.load(Ordering::SeqCst),
            after_first,
            "the second run must be served entirely from cache"
        );
    });
}

// Candidate selection has to be honest: with more than one region-tagged column, the boundaries
// cannot be fetched for an arbitrary one and the columns then scored against them — for a
// code-set-scoped layer that set is DERIVED from the column it was fetched for, so whichever
// column was picked would score perfectly by construction. The decoy here is tagged as a region
// column (the only way in) and holds well-formed 5-digit codes that simply do not exist, so only
// a geometry-free probe of BOTH columns can tell them apart.
#[test]
#[serial]
fn viz_smart_geojson_auto_decoy_region_column_does_not_win() {
    let wrk = Workdir::new("viz_smart_geojson_auto_decoy_region_column_does_not_win");
    wrk.create_from_string(
        "pa.csv",
        "decoy,fips,cases\n99998,42003,10\n99998,42003,20\n99999,42101,30\n99999,42101,40\n99999,\
         42101,50\n",
    );
    wrk.create_from_string(
        "dict.schema.json",
        r#"{
          "$schema": "https://json-schema.org/draft/2020-12/schema",
          "type": "object",
          "properties": {
            "decoy": { "type": "string", "x-qsv": { "qsv_type": "String", "role": "dimension", "concept": "geo.zip_code" } },
            "fips": { "type": "string", "x-qsv": { "qsv_type": "String", "role": "dimension", "concept": "geo.county_fips" } },
            "cases": { "type": "number", "x-qsv": { "qsv_type": "Integer", "role": "measure", "concept": "measure.amount" } }
          }
        }"#,
    );

    with_mock_tigerweb(|base, observed| {
        let mut cmd = wrk.command("viz");
        cmd.args(["smart", "pa.csv", "--geojson", "auto", "--dictionary"])
            .arg(wrk.path("dict.schema.json"))
            .env("QSV_CENSUS_TIGERWEB_URL", base)
            .env(
                "QSV_CACHE_DIR",
                wrk.path("boundary-cache").to_string_lossy().to_string(),
            );
        let out = wrk.output(&mut cmd);
        assert!(out.status.success(), "auto resolution failed");
        let html = String::from_utf8_lossy(&out.stdout);

        // the real column drove the fetch AND the panel
        assert!(
            html.contains("count by fips"),
            "the decoy column should not have won: {html}"
        );

        // the decoy's codes were PROBED (that is how it lost) but never fetched geometry for:
        // no state-scoped query may name a state the decoy implies
        let clauses = observed.where_clauses.lock().unwrap().clone();
        assert!(
            clauses.iter().any(|c| c.contains("99998")),
            "the decoy column was never probed, so it did not lose on evidence: {clauses:?}"
        );
        for clause in clauses.iter().filter(|c| c.starts_with("STATE IN")) {
            assert_eq!(
                clause, "STATE IN ('42')",
                "geometry was fetched for something other than the winning column"
            );
        }
    });
}

// A candidate can rank first and still be unusable: ranking is a geometry-free probe, so a column
// whose codes exist but whose boundary FETCH fails (a service error, an unpublished layer, a
// sampled head that flatters a bad tail) is only discovered afterwards. Committing to the winner
// would abort the run with a perfectly good sibling column unexamined — on this path the column
// choice is qsv's, not the user's, so a bad guess must cost another attempt, not the Data
// Schematic. Here `ca` probes clean (state 06 answers GEOID probes) but its geometry fetch 500s.
// (roborev 4255.)
#[test]
#[serial]
fn viz_smart_geojson_auto_falls_through_to_the_next_candidate() {
    let wrk = Workdir::new("viz_smart_geojson_auto_falls_through_to_the_next_candidate");
    // `ca` sits at column 0, so on the exact probe tie (2/2 each) the stable sort ranks it first.
    wrk.create_from_string(
        "two.csv",
        "ca,fips,cases\n06001,42003,10\n06001,42003,20\n06075,42101,30\n06075,42101,40\n06075,\
         42101,50\n",
    );
    wrk.create_from_string(
        "dict.schema.json",
        r#"{
          "$schema": "https://json-schema.org/draft/2020-12/schema",
          "type": "object",
          "properties": {
            "ca": { "type": "string", "x-qsv": { "qsv_type": "String", "role": "dimension", "concept": "geo.county_fips" } },
            "fips": { "type": "string", "x-qsv": { "qsv_type": "String", "role": "dimension", "concept": "geo.county_fips" } },
            "cases": { "type": "number", "x-qsv": { "qsv_type": "Integer", "role": "measure", "concept": "measure.amount" } }
          }
        }"#,
    );

    with_mock_tigerweb(|base, observed| {
        let mut cmd = wrk.command("viz");
        cmd.args(["smart", "two.csv", "--geojson", "auto", "--dictionary"])
            .arg(wrk.path("dict.schema.json"))
            .env("QSV_CENSUS_TIGERWEB_URL", base)
            .env(
                "QSV_CACHE_DIR",
                wrk.path("boundary-cache").to_string_lossy().to_string(),
            );
        let out = wrk.output(&mut cmd);
        assert!(
            out.status.success(),
            "a failing top candidate must not abort the run: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let html = String::from_utf8_lossy(&out.stdout);
        assert!(
            html.contains("count by fips"),
            "the surviving sibling column should have carried the map: {html}"
        );

        // the failed attempt really happened — otherwise this passes for the wrong reason
        // (`ca` never ranking first at all)
        let clauses = observed.where_clauses.lock().unwrap().clone();
        assert!(
            clauses.iter().any(|c| c == "STATE IN (\'06\')"),
            "the top candidate was never fetched, so nothing fell through: {clauses:?}"
        );
        assert!(
            clauses.iter().any(|c| c == "STATE IN (\'42\')"),
            "the surviving candidate was never fetched: {clauses:?}"
        );
    });
}

// The other half of the fall-through rule: a TRANSIENT failure is a statement about the service,
// not about the column, so it must abort rather than quietly promote the next candidate. Silently
// drawing a different column's map because one fetch timed out would make the output depend on
// network weather — the same run would produce different maps on different days, with nothing
// said. It must also stay classified as a network failure rather than being rewrapped as a usage
// error. (roborev 4257.)
#[test]
#[serial]
fn viz_smart_geojson_auto_transient_failure_aborts_rather_than_switching_columns() {
    let wrk = Workdir::new(
        "viz_smart_geojson_auto_transient_failure_aborts_rather_than_switching_columns",
    );
    // `fl` sits at column 0, so on the exact probe tie it ranks first; its geometry fetch 5xxs.
    wrk.create_from_string(
        "two.csv",
        "fl,fips,cases\n12086,42003,10\n12086,42003,20\n12099,42101,30\n12099,42101,40\n",
    );
    wrk.create_from_string(
        "dict.schema.json",
        r#"{
          "$schema": "https://json-schema.org/draft/2020-12/schema",
          "type": "object",
          "properties": {
            "fl": { "type": "string", "x-qsv": { "qsv_type": "String", "role": "dimension", "concept": "geo.county_fips" } },
            "fips": { "type": "string", "x-qsv": { "qsv_type": "String", "role": "dimension", "concept": "geo.county_fips" } },
            "cases": { "type": "number", "x-qsv": { "qsv_type": "Integer", "role": "measure", "concept": "measure.amount" } }
          }
        }"#,
    );

    with_mock_tigerweb(|base, observed| {
        let mut cmd = wrk.command("viz");
        cmd.args(["smart", "two.csv", "--geojson", "auto", "--dictionary"])
            .arg(wrk.path("dict.schema.json"))
            .env("QSV_CENSUS_TIGERWEB_URL", base)
            .env(
                "QSV_CACHE_DIR",
                wrk.path("boundary-cache").to_string_lossy().to_string(),
            );
        let out = wrk.output(&mut cmd);
        assert!(
            !out.status.success(),
            "a service outage must not be papered over with another column's map"
        );
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains("Census request to") && stderr.contains("failed"),
            "the outage must be reported as itself, not as a usage error: {stderr}"
        );

        // and the run stopped there — the sibling column was never fetched
        let clauses = observed.where_clauses.lock().unwrap().clone();
        assert!(
            !clauses.iter().any(|c| c == "STATE IN (\'42\')"),
            "the run continued to another column after a transient failure: {clauses:?}"
        );
    });
}

// issue #4414's acceptance case, reachable only because #4416 landed: auto-fetched boundaries
// carry land area in square METRES, so without a unit declaration the density map reads
// "per 1,000,000,000 AREALAND". `fetch_layer` stamps the unit onto the document it builds, so the
// user passes no unit flag at all. The declaration rides in the GeoJSON rather than beside it
// precisely so it survives the cache: asserted here by running twice, warm the second time.
#[test]
#[serial]
fn viz_geojson_auto_declares_its_area_unit_and_the_cache_keeps_it() {
    let wrk = Workdir::new("viz_geojson_auto_declares_its_area_unit_and_the_cache_keeps_it");
    wrk.create_from_string("pa.csv", "fips,cases\n42003,600\n42003,700\n42101,800\n");
    let cache = wrk.path("boundary-cache").to_string_lossy().to_string();

    with_mock_tigerweb(|base, observed| {
        let run = || {
            let mut cmd = wrk.command("viz");
            cmd.args([
                "choropleth",
                "pa.csv",
                "--locations",
                "fips",
                "--value",
                "cases",
                "--location-mode",
                "geojson-id",
                "--geojson",
                "auto",
                "--denominator-key",
                "properties.AREALAND",
            ])
            .env("QSV_CENSUS_TIGERWEB_URL", base)
            .env("QSV_CACHE_DIR", &cache);
            let out = wrk.output(&mut cmd);
            assert!(out.status.success(), "auto + area denominator failed");
            String::from_utf8_lossy(&out.stdout).into_owned()
        };

        let cold = run();
        assert!(
            cold.contains("km²") && !cold.contains("AREALAND:"),
            "the fetch should declare its own unit, with no --denominator-unit passed: {cold}"
        );
        let after_first = observed.requests.load(Ordering::SeqCst);

        // the same command, served from cache, must label the map identically — a declaration
        // stored beside the document rather than in it would make run 2 say "AREALAND"
        let warm = run();
        assert_eq!(
            observed.requests.load(Ordering::SeqCst),
            after_first,
            "the second run should have been served from cache"
        );
        let rate_phrase = |h: &str| {
            h.split("per ")
                .filter(|s| s.starts_with("km²") || s.starts_with("1,"))
                .map(|s| s.chars().take(24).collect::<String>())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            rate_phrase(&cold),
            rate_phrase(&warm),
            "a warm cache labelled the same map differently"
        );
    });
}

// issue #4395: `--denominator census` fetches per-region population from the Census Data API and
// divides by it, so a raw-count map becomes a per-capita rate with nothing supplied. Asserted
// against the mock rather than the live Bureau: what matters is that qsv asks for the right
// geography, joins on FIPS, states which release it divided by, and does not ask twice.
#[test]
#[serial]
fn viz_denominator_census_fetches_population_and_states_its_release() {
    let wrk = Workdir::new("viz_denominator_census_fetches_population_and_states_its_release");
    wrk.create_from_string("pa.csv", "fips,cases\n42003,600\n42003,700\n42101,800\n");
    let cache = wrk.path("census-cache").to_string_lossy().to_string();

    with_mock_tigerweb(|base, observed| {
        let run = || {
            let mut cmd = wrk.command("viz");
            cmd.args([
                "choropleth",
                "pa.csv",
                "--locations",
                "fips",
                "--location-mode",
                "geojson-id",
                "--geojson",
                "auto",
                "--denominator",
                "census",
            ])
            .env("QSV_CENSUS_TIGERWEB_URL", base)
            .env("QSV_CENSUS_API_URL", format!("{base}/data"))
            .env("QSV_CACHE_DIR", &cache);
            let out = wrk.output(&mut cmd);
            assert!(
                out.status.success(),
                "census denominator failed: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            String::from_utf8_lossy(&out.stdout).into_owned()
        };

        let html = run();
        // a per-capita rate, named in people rather than by a raw field name
        assert!(
            html.contains("residents"),
            "expected a per-capita rate: {html}"
        );
        // the release is stated — a rate means something different against a different vintage
        assert!(
            html.contains("ACS") && html.contains("B01003"),
            "the ACS release must be stated beneath the map: {html}"
        );
        // it asked for COUNTY population, because the codes are 5-digit county FIPS
        let asked = observed.where_clauses.lock().unwrap().clone();
        assert!(
            asked.iter().any(|c| c.starts_with("acs?county")),
            "expected a county-level ACS request, got: {asked:?}"
        );
        // ONE county request per STATE, not per county: both counties are in PA, and each
        // response covers the whole state (issue #4698 -- one request per county took ~210 s)
        assert_eq!(
            asked.iter().filter(|c| c.starts_with("acs?county")).count(),
            1,
            "two PA counties must share one state request, got: {asked:?}"
        );

        // and a repeated command makes no further request — the Data Schematic's offline promise
        let after_first = observed.requests.load(Ordering::SeqCst);
        run();
        assert_eq!(
            observed.requests.load(Ordering::SeqCst),
            after_first,
            "the second run must be served entirely from cache"
        );
    });
}

// `--denominator census` is accepted on `viz smart` too (issue #4395), which the pre-existing gate
// rejected for every `--denominator` value. The rule it enforces — a denominator COLUMN must be
// constant within a region, so it can only be read where a region key is read from the same row —
// simply does not reach a source qsv fetches itself.
#[test]
#[serial]
fn viz_smart_accepts_the_census_denominator() {
    let wrk = Workdir::new("viz_smart_accepts_the_census_denominator");
    wrk.create_from_string(
        "pa.csv",
        "fips,cases\n42003,600\n42003,700\n42101,800\n42101,900\n",
    );
    wrk.create_from_string("dict.schema.json", COUNTY_DICT);

    with_mock_tigerweb(|base, _observed| {
        let mut cmd = wrk.command("viz");
        cmd.args([
            "smart",
            "pa.csv",
            "--geojson",
            "auto",
            "--denominator",
            "census",
            "--dictionary",
        ])
        .arg(wrk.path("dict.schema.json"))
        .env("QSV_CENSUS_TIGERWEB_URL", base)
        .env("QSV_CENSUS_API_URL", format!("{base}/data"))
        .env(
            "QSV_CACHE_DIR",
            wrk.path("census-cache").to_string_lossy().to_string(),
        );
        let out = wrk.output(&mut cmd);
        assert!(
            out.status.success(),
            "`viz smart --denominator census` was rejected: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let html = String::from_utf8_lossy(&out.stdout);
        assert!(
            html.contains("residents"),
            "expected a rate panel beside the count panel: {html}"
        );
        assert!(
            html.contains("ACS"),
            "the rate panel must carry the release it divided by: {html}"
        );
    });
}

// A denominator column NAMED "census" is not a way to opt out: the value is reserved, and the help
// text says so. This pins the reservation rather than leaving it to prose.
#[test]
fn viz_denominator_census_is_reserved() {
    let wrk = Workdir::new("viz_denominator_census_is_reserved");
    wrk.create_from_string("rg.csv", "region,census,val\nAB,100,10\nCD,200,20\n");
    // a local boundary file that matches AB/CD, so boundary resolution succeeds and the run
    // reaches denominator handling. With `--geojson auto` the codes were rejected first, and that
    // error satisfied the old assertion whether or not `census` was reserved.
    let square = |x: i32| {
        format!(
            r#"{{"type":"Polygon","coordinates":[[[{x},0],[{x1},0],[{x1},1],[{x},1],[{x},0]]]}}"#,
            x1 = x + 1
        )
    };
    wrk.create_from_string(
        "rg.geojson",
        &format!(
            r#"{{"type":"FeatureCollection","features":[{{"type":"Feature","id":"AB","properties":{{}},"geometry":{}}},{{"type":"Feature","id":"CD","properties":{{}},"geometry":{}}}]}}"#,
            square(0),
            square(2)
        ),
    );

    let mut cmd = wrk.command("viz");
    cmd.args([
        "choropleth",
        "rg.csv",
        "--locations",
        "region",
        "--value",
        "val",
        "--location-mode",
        "geojson-id",
        "--geojson",
        "rg.geojson",
        "--denominator",
        "census",
    ])
    .env("QSV_CENSUS_API_URL", "http://127.0.0.1:1/data");
    let out = wrk.output(&mut cmd);
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    // it tried to FETCH population for the region codes rather than reading the `census` column
    // (which would have succeeded: it holds 100 and 200)
    assert!(
        stderr.contains("--denominator census: none of the 2 location values are US state codes"),
        "the reserved value should have been treated as a source, not a column: {stderr}"
    );
}

// The `--denominator census` exception is for `viz smart` ONLY. Exempting it from the
// non-choropleth check everywhere let a mistyped subcommand pass validation and then silently
// ignore the flag — worse than the error it replaced, which at least said so. And on `viz smart`
// it needs a --geojson, or there is no region map for a rate to become. (roborev 4264.)
#[test]
fn viz_denominator_census_is_rejected_where_nothing_can_use_it() {
    let wrk = Workdir::new("viz_denominator_census_is_rejected_where_nothing_can_use_it");
    wrk.create_from_string("t.csv", "a,b\nx,1\ny,2\n");

    // a subcommand that has no region map at all
    let mut cmd = wrk.command("viz");
    cmd.args([
        "bar",
        "t.csv",
        "--x",
        "a",
        "--y",
        "b",
        "--denominator",
        "census",
    ]);
    let out = wrk.output(&mut cmd);
    assert!(
        !out.status.success(),
        "`viz bar --denominator census` must not silently ignore the flag"
    );
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("only applies to `viz choropleth`"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    // `viz smart` builds its region choropleth only when a boundary set is in play
    wrk.create_from_string("fips.csv", "fips,cases\n42003,10\n42101,20\n");
    let mut cmd = wrk.command("viz");
    cmd.args(["smart", "fips.csv", "--denominator", "census"]);
    let out = wrk.output(&mut cmd);
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("needs a --geojson"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

// The key hint has to be observable, or the wrapper that centralizes it can be quietly unwound.
// This is the path that motivated it: a PINNED vintage skips the newest-vintage probe entirely, so
// before the wrapper existed it surfaced the bare "response is not valid JSON" — verified by hand
// against the live Bureau, and unpinned by any test until now. (roborev 4266.)
#[test]
#[serial]
fn viz_denominator_census_reports_a_key_problem_rather_than_bad_json() {
    let wrk = Workdir::new("viz_denominator_census_reports_a_key_problem_rather_than_bad_json");
    wrk.create_from_string("pa.csv", "fips,cases\n42003,600\n42101,800\n");

    with_mock_tigerweb(|base, _observed| {
        let mut cmd = wrk.command("viz");
        cmd.args([
            "choropleth",
            "pa.csv",
            "--locations",
            "fips",
            "--location-mode",
            "geojson-id",
            "--geojson",
            "auto",
            // pinned, so the vintage probe (where the hint used to live) never runs
            "--denominator",
            "census@2019",
        ])
        .env("QSV_CENSUS_TIGERWEB_URL", base)
        .env("QSV_CENSUS_API_URL", format!("{base}/data"))
        .env("QSV_CENSUS_API_KEY", "test-key-not-a-real-credential")
        .env(
            "QSV_CACHE_DIR",
            wrk.path("census-cache").to_string_lossy().to_string(),
        );
        let out = wrk.output(&mut cmd);
        assert!(!out.status.success());
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains("QSV_CENSUS_API_KEY") && stderr.contains("key_signup"),
            "an HTML answer must be diagnosed as a key problem, not as bad JSON: {stderr}"
        );
    });
}

// The redaction, end to end rather than as a helper: a network failure quotes the request URL, and
// reqwest's error Display carries the whole query string — which is how a real key reached stderr
// in the first place. The unit test covers the function; this covers the wiring.
#[test]
#[serial]
fn viz_denominator_census_never_prints_the_api_key() {
    let wrk = Workdir::new("viz_denominator_census_never_prints_the_api_key");
    wrk.create_from_string("pa.csv", "fips,cases\n42003,600\n42101,800\n");

    with_mock_tigerweb(|base, _observed| {
        let mut cmd = wrk.command("viz");
        cmd.args([
            "choropleth",
            "pa.csv",
            "--locations",
            "fips",
            "--location-mode",
            "geojson-id",
            "--geojson",
            "auto",
            "--denominator",
            "census",
        ])
        .env("QSV_CENSUS_TIGERWEB_URL", base)
        // a port nothing is listening on: the failure quotes the URL, key and all
        .env("QSV_CENSUS_API_URL", "http://127.0.0.1:1/data")
        .env("QSV_CENSUS_API_KEY", "sup3rs3cret-census-key-value")
        .env(
            "QSV_CACHE_DIR",
            wrk.path("census-cache").to_string_lossy().to_string(),
        );
        let out = wrk.output(&mut cmd);
        assert!(!out.status.success());
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            !stderr.contains("sup3rs3cret"),
            "the API key must never reach stderr: {stderr}"
        );
        assert!(
            stderr.contains("key=REDACTED"),
            "the redaction should be visible where the key was: {stderr}"
        );
    });
}

/// The `STATE IN` (geometry) requests among the county-layer queries, as raw query strings.
fn geometry_fetches(observed: &Observed) -> Vec<String> {
    observed
        .county_queries
        .lock()
        .unwrap()
        .iter()
        .filter(|q| query_param(q, "where").starts_with("STATE IN"))
        .cloned()
        .collect()
}

// #4682: TIGERweb's firewall answers an oversized geometry page with HTTP 200 + an HTML "Request
// Rejected" page. The pager must answer that by halving its page size at the SAME offset until
// the service accepts, then page normally — and every geometry fetch must ask for server-side
// generalization, which is what keeps real pages under the firewall's limit in the first place.
#[test]
#[serial]
fn viz_geojson_auto_shrinks_pages_when_the_census_firewall_refuses() {
    let wrk = Workdir::new("viz_geojson_auto_shrinks_pages_when_the_census_firewall_refuses");
    wrk.create_from_string("ny.csv", "fips,cases\n36001,10\n36047,20\n36061,30\n");

    with_mock_tigerweb(|base, observed| {
        let mut cmd = wrk.command("viz");
        cmd.args([
            "choropleth",
            "ny.csv",
            "--locations",
            "fips",
            "--value",
            "cases",
            "--location-mode",
            "geojson-id",
            "--geojson",
            "census:county",
            "-o",
            "ny.html",
        ])
        .env("QSV_CENSUS_TIGERWEB_URL", base)
        .env(
            "QSV_CACHE_DIR",
            wrk.path("boundary-cache").to_string_lossy().to_string(),
        );
        let out = wrk.output(&mut cmd);
        assert!(
            out.status.success(),
            "a refused page must be retried smaller, not fail the run: {}",
            String::from_utf8_lossy(&out.stderr)
        );

        let fetches = geometry_fetches(observed);
        let sizes: Vec<String> = fetches
            .iter()
            .map(|q| query_param(q, "resultRecordCount"))
            .collect();
        let offsets: Vec<String> = fetches
            .iter()
            .map(|q| query_param(q, "resultOffset"))
            .collect();
        assert_eq!(
            sizes,
            ["500", "250", "125", "62"],
            "the pager must halve until accepted"
        );
        assert!(
            offsets.iter().all(|o| o == "0"),
            "a refused page must be retried at the same offset: {offsets:?}"
        );
        for q in &fetches {
            assert_eq!(
                query_param(q, "maxAllowableOffset"),
                "0.0005",
                "county geometry must be generalized server-side: {q}"
            );
        }

        let html = std::fs::read_to_string(wrk.path("ny.html")).unwrap();
        for geoid in ["36001", "36047", "36061"] {
            assert!(html.contains(geoid), "{geoid} missing from the map");
        }
    });
}

// #4682: when even the smallest page is refused, say so — name the firewall, not "not valid
// JSON" — and stop at the floor rather than halving forever.
#[test]
#[serial]
fn viz_geojson_auto_reports_a_persistent_census_firewall_refusal() {
    let wrk = Workdir::new("viz_geojson_auto_reports_a_persistent_census_firewall_refusal");
    wrk.create_from_string("nc.csv", "fips,cases\n37119,10\n37183,20\n");

    with_mock_tigerweb(|base, observed| {
        let mut cmd = wrk.command("viz");
        cmd.args([
            "choropleth",
            "nc.csv",
            "--locations",
            "fips",
            "--value",
            "cases",
            "--location-mode",
            "geojson-id",
            "--geojson",
            "census:county",
        ])
        .env("QSV_CENSUS_TIGERWEB_URL", base)
        .env(
            "QSV_CACHE_DIR",
            wrk.path("boundary-cache").to_string_lossy().to_string(),
        );
        let out = wrk.output(&mut cmd);
        assert!(!out.status.success(), "a refused fetch cannot draw a map");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains("TIGERweb firewall rejected the request")
                && stderr.contains("support ID 13427891564991414132")
                && stderr.contains("Pages of 25 records were still refused"),
            "the refusal must be named as such: {stderr}"
        );
        assert!(
            !stderr.contains("not valid JSON"),
            "the firewall page must not be reported as a JSON error: {stderr}"
        );
        let sizes: Vec<String> = geometry_fetches(observed)
            .iter()
            .map(|q| query_param(q, "resultRecordCount"))
            .collect();
        assert_eq!(sizes, ["500", "250", "125", "62", "31", "25"]);
    });
}

// #4682: the probe of every candidate column succeeds and only the shared geometry fetch is
// refused, so the refusal says nothing about the column. It must abort the run as itself, not be
// charged to each candidate in turn and summarized as "no region column resolved".
#[test]
#[serial]
fn viz_smart_census_firewall_refusal_is_not_blamed_on_the_column() {
    let wrk = Workdir::new("viz_smart_census_firewall_refusal_is_not_blamed_on_the_column");
    wrk.create_from_string(
        "two.csv",
        "nc,fips,cases\n37119,42003,10\n37119,42003,20\n37183,42101,30\n37183,42101,40\n",
    );
    wrk.create_from_string(
        "dict.schema.json",
        r#"{
          "$schema": "https://json-schema.org/draft/2020-12/schema",
          "type": "object",
          "properties": {
            "nc": { "type": "string", "x-qsv": { "qsv_type": "String", "role": "dimension", "concept": "geo.county_fips" } },
            "fips": { "type": "string", "x-qsv": { "qsv_type": "String", "role": "dimension", "concept": "geo.county_fips" } },
            "cases": { "type": "number", "x-qsv": { "qsv_type": "Integer", "role": "measure", "concept": "measure.amount" } }
          }
        }"#,
    );

    with_mock_tigerweb(|base, observed| {
        let mut cmd = wrk.command("viz");
        cmd.args(["smart", "two.csv", "--geojson", "auto", "--dictionary"])
            .arg(wrk.path("dict.schema.json"))
            .env("QSV_CENSUS_TIGERWEB_URL", base)
            .env(
                "QSV_CACHE_DIR",
                wrk.path("boundary-cache").to_string_lossy().to_string(),
            );
        let out = wrk.output(&mut cmd);
        assert!(!out.status.success());
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains("TIGERweb firewall rejected the request")
                && !stderr.contains("no region column resolved"),
            "the refusal must be reported as itself: {stderr}"
        );
        let clauses = observed.where_clauses.lock().unwrap().clone();
        assert!(
            !clauses.iter().any(|c| c == "STATE IN ('42')"),
            "the run moved on to another column after a service refusal: {clauses:?}"
        );
    });
}

// ------------------------------------------------------------------------------------------------
// #4681: `census:state`, and #4680: territories under `--denominator census`
// ------------------------------------------------------------------------------------------------

/// Every choropleth trace in a rendered page (run with `QSV_VIZ_NO_COMPRESS` so figures are plain
/// JSON), in document order.
pub(crate) fn choropleth_traces(html: &str) -> Vec<serde_json::Value> {
    let mut out = Vec::new();
    for chunk in html.split("Plotly.newPlot(").skip(1) {
        let Some(comma) = chunk.find(", ") else {
            continue;
        };
        let mut vals = serde_json::Deserializer::from_str(&chunk[comma + 2..])
            .into_iter::<serde_json::Value>();
        let Some(Ok(fig)) = vals.next() else {
            continue;
        };
        for t in fig["data"].as_array().into_iter().flatten() {
            if t["type"]
                .as_str()
                .is_some_and(|ty| ty.starts_with("choropleth"))
            {
                out.push(t.clone());
            }
        }
    }
    out
}

/// `location -> z` for one trace.
pub(crate) fn z_by_location(trace: &serde_json::Value) -> std::collections::HashMap<String, f64> {
    let locs = trace["locations"].as_array().cloned().unwrap_or_default();
    let z = trace["z"].as_array().cloned().unwrap_or_default();
    locs.iter()
        .zip(z.iter())
        .filter_map(|(l, z)| Some((l.as_str()?.to_string(), z.as_f64()?)))
        .collect()
}

fn state_choropleth(wrk: &Workdir, base: &str, csv: &str) -> std::process::Output {
    state_choropleth_with(wrk, base, csv, "auto", &[])
}

fn state_choropleth_with(
    wrk: &Workdir,
    base: &str,
    csv: &str,
    geojson: &str,
    extra: &[&str],
) -> std::process::Output {
    let mut cmd = wrk.command("viz");
    cmd.args([
        "choropleth",
        csv,
        "--locations",
        "state",
        "--value",
        "cases",
        "--location-mode",
        "geojson-id",
        "--geojson",
        geojson,
    ])
    .args(extra)
    .env("QSV_VIZ_NO_COMPRESS", "1")
    .env("QSV_CENSUS_TIGERWEB_URL", base)
    .env(
        "QSV_CACHE_DIR",
        wrk.path("boundary-cache").to_string_lossy().to_string(),
    );
    wrk.output(&mut cmd)
}

// #4681: a USPS-coded state column resolves against the States layer, is fetched by exact code set,
// and keys the map on STUSAB (the data's spelling), including a lower-case code.
#[test]
#[serial]
fn viz_geojson_auto_resolves_usps_state_codes() {
    let wrk = Workdir::new("viz_geojson_auto_resolves_usps_state_codes");
    wrk.create_from_string("st.csv", "state,cases\nPA,10\nNY,20\npa,5\n");

    with_mock_tigerweb(|base, observed| {
        let out = state_choropleth(&wrk, base, "st.csv");
        assert!(
            out.status.success(),
            "USPS state codes must resolve: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let html = String::from_utf8_lossy(&out.stdout);
        let traces = choropleth_traces(&html);
        assert_eq!(traces.len(), 1, "one choropleth trace expected");
        assert_eq!(traces[0]["featureidkey"], "properties.STUSAB");
        let z = z_by_location(&traces[0]);
        assert_eq!(z.get("PA"), Some(&15.0), "pa/PA must aggregate: {z:?}");
        assert_eq!(z.get("NY"), Some(&20.0));

        let fetches: Vec<String> = observed
            .state_queries
            .lock()
            .unwrap()
            .iter()
            .filter(|q| query_param(q, "returnGeometry") == "true")
            .cloned()
            .collect();
        assert_eq!(fetches.len(), 1, "one geometry fetch expected: {fetches:?}");
        assert_eq!(query_param(&fetches[0], "where"), "GEOID IN ('36','42')");
        assert_eq!(query_param(&fetches[0], "maxAllowableOffset"), "0.001");
        assert!(
            query_param(&fetches[0], "outFields").contains("STUSAB"),
            "STUSAB must be fetched or the key cannot resolve"
        );
    });
}

// #4681: a numeric state-FIPS column that dropped its leading zero (`6`) keys on GEOID.
#[test]
#[serial]
fn viz_geojson_auto_resolves_state_fips_with_a_dropped_zero() {
    let wrk = Workdir::new("viz_geojson_auto_resolves_state_fips_with_a_dropped_zero");
    wrk.create_from_string("st.csv", "state,cases\n6,10\n42,20\n");

    with_mock_tigerweb(|base, _observed| {
        let out = state_choropleth(&wrk, base, "st.csv");
        assert!(
            out.status.success(),
            "state FIPS must resolve: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let traces = choropleth_traces(&String::from_utf8_lossy(&out.stdout));
        assert_eq!(traces[0]["featureidkey"], "properties.GEOID");
        let z = z_by_location(&traces[0]);
        assert_eq!(z.get("06"), Some(&10.0), "6 must pad to 06: {z:?}");
        assert_eq!(z.get("42"), Some(&20.0));
    });
}

// #4694: a column of full state NAMES resolves against the States layer, keyed on GEOID through
// an alias map, while the hover keeps the boundary's own name.
#[test]
#[serial]
fn viz_geojson_auto_resolves_full_state_names() {
    let wrk = Workdir::new("viz_geojson_auto_resolves_full_state_names");
    wrk.create_from_string(
        "st.csv",
        "state,cases\nPennsylvania,10\nNew York,20\npennsylvania,5\n",
    );

    with_mock_tigerweb(|base, observed| {
        let out = state_choropleth(&wrk, base, "st.csv");
        assert!(
            out.status.success(),
            "state names must resolve: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let traces = choropleth_traces(&String::from_utf8_lossy(&out.stdout));
        assert_eq!(traces.len(), 1, "one choropleth trace expected");
        assert_eq!(traces[0]["featureidkey"], "properties.GEOID");
        let z = z_by_location(&traces[0]);
        assert_eq!(z.get("42"), Some(&15.0), "Pennsylvania/pennsylvania: {z:?}");
        assert_eq!(z.get("36"), Some(&20.0));
        let hover = traces[0]["hovertext"].to_string();
        assert!(
            hover.contains("Pennsylvania"),
            "hover lost the name: {hover}"
        );

        let fetches: Vec<String> = observed
            .state_queries
            .lock()
            .unwrap()
            .iter()
            .filter(|q| query_param(q, "returnGeometry") == "true")
            .cloned()
            .collect();
        assert_eq!(fetches.len(), 1, "one geometry fetch expected: {fetches:?}");
        assert_eq!(query_param(&fetches[0], "where"), "GEOID IN ('36','42')");
    });
}

// #4694: a column read as state NAMES that leaves values unmatched may really be bare county names
// (Washington, Delaware and Franklin are all county names), so the omission line says how to ask
// for counties. A USPS column with a miss gets no such hint.
#[test]
#[serial]
fn viz_geojson_auto_state_name_misses_point_at_region_state() {
    let wrk = Workdir::new("viz_geojson_auto_state_name_misses_point_at_region_state");
    wrk.create_from_string(
        "names.csv",
        "state,cases\nPennsylvania,1\nNew York,2\nFranklin,3\n",
    );
    wrk.create_from_string("codes.csv", "state,cases\nPA,1\nNY,2\nTX,3\n");

    with_mock_tigerweb(|base, _observed| {
        let out = state_choropleth(&wrk, base, "names.csv");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{stderr}");
        assert!(stderr.contains("e.g. Franklin"), "{stderr}");
        assert!(
            stderr.contains("read as state names") && stderr.contains("--region-state"),
            "the county remedy must be named: {stderr}"
        );

        // with the State layer pinned, the county route needs the layer changed as well
        let out = state_choropleth_with(&wrk, base, "names.csv", "census:state", &[]);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{stderr}");
        assert!(
            stderr.contains("use --geojson census:county (or auto) with --region-state"),
            "a pinned layer needs the layer named: {stderr}"
        );

        let out = state_choropleth(&wrk, base, "codes.csv");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{stderr}");
        assert!(stderr.contains("e.g. TX"), "{stderr}");
        assert!(
            !stderr.contains("read as state names"),
            "a USPS column must not get the names hint: {stderr}"
        );
    });
}

// #4694: the island areas whose TIGERweb NAME differs from everyday use resolve from either
// spelling.
#[test]
#[serial]
fn viz_geojson_auto_resolves_island_area_name_aliases() {
    let wrk = Workdir::new("viz_geojson_auto_resolves_island_area_name_aliases");
    wrk.create_from_string(
        "st.csv",
        "state,cases\nGuam,1\nNorthern Mariana Islands,2\nU.S. Virgin Islands,3\nUS Virgin \
         Islands,4\nCommonwealth of the Northern Mariana Islands,8\n",
    );

    with_mock_tigerweb(|base, _observed| {
        let out = state_choropleth(&wrk, base, "st.csv");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "island areas must resolve: {stderr}");
        assert!(!stderr.contains("omitted"), "nothing should drop: {stderr}");
        let z = z_by_location(&choropleth_traces(&String::from_utf8_lossy(&out.stdout))[0]);
        assert_eq!(z.get("66"), Some(&1.0), "{z:?}");
        assert_eq!(z.get("69"), Some(&10.0), "both MP spellings: {z:?}");
        assert_eq!(z.get("78"), Some(&7.0), "both VI spellings: {z:?}");
    });
}

// #4694: a column mixing USPS codes and names matches EVERY value, keyed on the majority
// spelling (STUSAB here) with the names aliased onto it.
#[test]
#[serial]
fn viz_geojson_auto_mixed_state_codes_and_names_all_match() {
    let wrk = Workdir::new("viz_geojson_auto_mixed_state_codes_and_names_all_match");
    wrk.create_from_string("st.csv", "state,cases\nPA,10\nNY,20\nCalifornia,5\n");

    with_mock_tigerweb(|base, _observed| {
        let out = state_choropleth(&wrk, base, "st.csv");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "mixed column must resolve: {stderr}");
        assert!(
            !stderr.contains("omitted"),
            "the name must not drop: {stderr}"
        );
        let traces = choropleth_traces(&String::from_utf8_lossy(&out.stdout));
        assert_eq!(traces[0]["featureidkey"], "properties.STUSAB");
        let z = z_by_location(&traces[0]);
        assert_eq!(z.get("CA"), Some(&5.0), "California must key as CA: {z:?}");
        assert_eq!(z.get("PA"), Some(&10.0));
    });
}

// #4694 (roborev 5041): a NAME-majority column keys on GEOID, so its stray USPS code must be
// aliased too, or Pennsylvania drops out of a map whose boundary was fetched.
#[test]
#[serial]
fn viz_geojson_auto_name_majority_column_keeps_its_usps_codes() {
    let wrk = Workdir::new("viz_geojson_auto_name_majority_column_keeps_its_usps_codes");
    wrk.create_from_string("st.csv", "state,cases\nPA,10\nCalifornia,20\nNew York,30\n");

    with_mock_tigerweb(|base, _observed| {
        let out = state_choropleth(&wrk, base, "st.csv");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{stderr}");
        assert!(!stderr.contains("omitted"), "PA must not drop: {stderr}");
        let traces = choropleth_traces(&String::from_utf8_lossy(&out.stdout));
        assert_eq!(traces[0]["featureidkey"], "properties.GEOID");
        let z = z_by_location(&traces[0]);
        assert_eq!(z.get("42"), Some(&10.0), "PA must key as 42: {z:?}");
        assert_eq!(z.get("06"), Some(&20.0));
        assert_eq!(z.get("36"), Some(&30.0));
    });
}

// #4694 (roborev 5041): an explicit --feature-id-key wins when the map renders, so the aliases and
// the coverage gate must use it too. Names then join onto STUSAB; and a code column that cannot
// match the explicit key is refused rather than rendered as a map that shades nothing.
#[test]
#[serial]
fn viz_geojson_auto_honors_an_explicit_feature_id_key() {
    let wrk = Workdir::new("viz_geojson_auto_honors_an_explicit_feature_id_key");
    wrk.create_from_string("names.csv", "state,cases\nPennsylvania,10\nNew York,30\n");
    wrk.create_from_string("fips.csv", "state,cases\n42,10\n36,30\n");
    let key = ["--feature-id-key", "properties.STUSAB"];

    with_mock_tigerweb(|base, _observed| {
        let out = state_choropleth_with(&wrk, base, "names.csv", "census:state", &key);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{stderr}");
        let traces = choropleth_traces(&String::from_utf8_lossy(&out.stdout));
        assert_eq!(traces[0]["featureidkey"], "properties.STUSAB");
        let z = z_by_location(&traces[0]);
        assert_eq!(
            z.get("PA"),
            Some(&10.0),
            "names must join onto STUSAB: {z:?}"
        );
        assert_eq!(z.get("NY"), Some(&30.0));

        let out = state_choropleth_with(&wrk, base, "fips.csv", "census:state", &key);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success(),
            "FIPS codes cannot match STUSAB; the gate must refuse: {stderr}"
        );
        assert!(stderr.contains("only 0 of 2"), "{stderr}");
    });
}

// #4735: extent outliers must be recorded under the key the map RENDERS with. A state-name column
// auto-keys on GEOID, so before the fix Alaska was recorded as `02` while the frame compared the
// drawn features' STUSAB ids — `AK` was never excluded, though the note said it was.
#[test]
#[serial]
fn viz_geojson_auto_outliers_use_an_explicit_feature_id_key() {
    let wrk = Workdir::new("viz_geojson_auto_outliers_use_an_explicit_feature_id_key");
    wrk.create_from_string(
        "names.csv",
        "state,cases\nCalifornia,1\nMaryland,2\nNew York,3\nPennsylvania,4\nGuam,5\nCommonwealth \
         of the Northern Mariana Islands,6\nUnited States Virgin Islands,7\nAlaska,8\n",
    );
    let key = ["--feature-id-key", "properties.STUSAB"];

    with_mock_tigerweb(|base, _observed| {
        let out = state_choropleth_with(&wrk, base, "names.csv", "census:state", &key);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{stderr}");
        let html = String::from_utf8_lossy(&out.stdout);
        assert!(
            html.contains("1 region(s) lie far outside the rest (AK)"),
            "Alaska must be recorded under the render key"
        );
        // the set includes territories, which `albers usa` cannot draw, so it keeps extent framing
        assert!(
            !html.contains(r#""type":"albers usa""#),
            "territories must not be dropped"
        );
    });
}

// A set of US states that includes Alaska or Hawaii is drawn on `albers usa` with their insets.
// Extent framing could not place them (the Aleutians cross the antimeridian, Hawaii's islands
// reach -178°): a national set fell back to a world view, and a small cluster cropped Alaska away
// with a note calling it "far outside" a set it belongs to.
#[test]
#[serial]
fn viz_geojson_auto_state_set_with_alaska_uses_albers_usa() {
    let wrk = Workdir::new("viz_geojson_auto_state_set_with_alaska_uses_albers_usa");
    wrk.create_from_string(
        "st.csv",
        "state,cases\nCA,1\nMD,2\nNY,3\nPA,4\nCT,5\nMA,6\nNJ,7\nAK,8\nHI,9\n",
    );

    with_mock_tigerweb(|base, _observed| {
        let out = state_choropleth(&wrk, base, "st.csv");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let html = String::from_utf8_lossy(&out.stdout);
        assert!(
            html.contains(r#""projection":{"type":"albers usa"}"#),
            "a state set with AK/HI must use albers usa"
        );
        assert!(
            html.contains(r#""scope":"usa""#),
            "albers usa needs the usa scope"
        );
        assert!(
            !html.contains("lie far outside the rest"),
            "Alaska is drawn in its inset, so no region is left out of the frame"
        );
    });
}

// `--map` draws on the tile basemap, which has no `albers usa`, so the same set keeps the
// extent-outlier check there: Alaska is reported and the tiles frame the others.
#[test]
#[serial]
fn viz_geojson_auto_state_set_with_alaska_on_tiles_keeps_the_outlier_note() {
    let wrk =
        Workdir::new("viz_geojson_auto_state_set_with_alaska_on_tiles_keeps_the_outlier_note");
    wrk.create_from_string(
        "st.csv",
        "state,cases\nCA,1\nMD,2\nNY,3\nPA,4\nCT,5\nMA,6\nNJ,7\nAK,8\n",
    );

    with_mock_tigerweb(|base, _observed| {
        let out = state_choropleth_with(&wrk, base, "st.csv", "auto", &["--map"]);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let html = String::from_utf8_lossy(&out.stdout);
        assert!(
            html.contains("1 region(s) lie far outside the rest (AK)"),
            "tiles cannot draw an inset, so Alaska must still be reported"
        );
    });
}

// The same for a `viz smart` region panel, which frames its choropleth separately.
#[test]
#[serial]
fn viz_smart_auto_state_set_with_alaska_uses_albers_usa() {
    let wrk = Workdir::new("viz_smart_auto_state_set_with_alaska_uses_albers_usa");
    wrk.create_from_string(
        "st.csv",
        "state,cases\nCA,1\nMD,2\nNY,3\nPA,4\nCT,5\nMA,6\nNJ,7\nAK,8\nHI,9\nCA,10\n",
    );
    wrk.create_from_string(
        "dict.schema.json",
        r#"{
          "$schema": "https://json-schema.org/draft/2020-12/schema",
          "type": "object",
          "properties": {
            "state": { "type": "string", "x-qsv": { "qsv_type": "String", "role": "dimension", "concept": "geo.state" } },
            "cases": { "type": "number", "x-qsv": { "qsv_type": "Integer", "role": "measure", "concept": "measure.amount" } }
          }
        }"#,
    );

    with_mock_tigerweb(|base, _observed| {
        let mut cmd = wrk.command("viz");
        cmd.args([
            "smart",
            "st.csv",
            "--geojson",
            "auto",
            "-o",
            "m.html",
            "--dictionary",
        ])
        .arg(wrk.path("dict.schema.json"))
        .env("QSV_VIZ_NO_COMPRESS", "1")
        .env("QSV_CENSUS_TIGERWEB_URL", base)
        .env(
            "QSV_CACHE_DIR",
            wrk.path("boundary-cache").to_string_lossy().to_string(),
        );
        let out = wrk.output(&mut cmd);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let html = std::fs::read_to_string(wrk.path("m.html")).unwrap();
        // both region panels (count, and total by region)
        assert_eq!(
            html.matches(r#""projection":{"type":"albers usa"}"#)
                .count(),
            2,
            "the smart region panels must use albers usa for a state set with AK/HI"
        );
        assert_eq!(html.matches(r#""scope":"usa""#).count(), 2);
        assert!(!html.contains("lie far outside the rest"));
    });
}

// A county set is fetched as every county of the states the data names, so none of them is a
// stray: the extent-outlier check used to crop an elongated state's own edge counties (all 67
// Florida counties -> Escambia/Santa Rosa reported "far outside" and cut from the frame).
#[test]
#[serial]
fn viz_geojson_auto_county_set_reports_no_extent_outliers() {
    let wrk = Workdir::new("viz_geojson_auto_county_set_reports_no_extent_outliers");
    let mut rows = String::from("fips,cases\n");
    for (i, g) in [
        "53001", "53003", "53005", "53007", "53009", "53011", "53013", "53015", "53017",
    ]
    .iter()
    .enumerate()
    {
        rows.push_str(&format!("{g},{}\n", i + 1));
    }
    wrk.create_from_string("wa.csv", &rows);

    with_mock_tigerweb(|base, _observed| {
        let mut cmd = wrk.command("viz");
        cmd.args([
            "choropleth",
            "wa.csv",
            "--locations",
            "fips",
            "--value",
            "cases",
            "--geojson",
            "auto",
        ])
        .env("QSV_CENSUS_TIGERWEB_URL", base)
        .env(
            "QSV_CACHE_DIR",
            wrk.path("boundary-cache").to_string_lossy().to_string(),
        );
        let out = wrk.output(&mut cmd);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{stderr}");
        let html = String::from_utf8_lossy(&out.stdout);
        assert!(html.contains("53017"), "the far county must be drawn");
        assert!(
            !html.contains("lie far outside the rest"),
            "a state-scoped county set has no strays to report"
        );
    });
}

// #4735: in `viz smart`, an explicit --feature-id-key that a candidate's layer does not carry
// (STUSAB on counties) is a statement about THAT candidate: the next column must still be tried,
// not the whole run aborted.
#[test]
#[serial]
fn viz_smart_explicit_feature_id_key_falls_through_to_a_column_that_carries_it() {
    let wrk =
        Workdir::new("viz_smart_explicit_feature_id_key_falls_through_to_a_column_that_carries_it");
    wrk.create_from_string(
        "mixed.csv",
        "st,fips,cases\nPA,42003,10\nNY,42101,20\nPA,42003,30\nNY,42101,40\n",
    );
    wrk.create_from_string(
        "dict.schema.json",
        r#"{
          "$schema": "https://json-schema.org/draft/2020-12/schema",
          "type": "object",
          "properties": {
            "st": { "type": "string", "x-qsv": { "qsv_type": "String", "role": "dimension", "concept": "geo.state" } },
            "fips": { "type": "string", "x-qsv": { "qsv_type": "String", "role": "dimension", "concept": "geo.county_fips" } },
            "cases": { "type": "number", "x-qsv": { "qsv_type": "Integer", "role": "measure", "concept": "measure.amount" } }
          }
        }"#,
    );

    with_mock_tigerweb(|base, _observed| {
        let mut cmd = wrk.command("viz");
        cmd.args([
            "smart",
            "mixed.csv",
            "--geojson",
            "auto",
            "--feature-id-key",
            "properties.STUSAB",
            "-o",
            "m.html",
            "--dictionary",
        ])
        .arg(wrk.path("dict.schema.json"))
        .env("QSV_VIZ_NO_COMPRESS", "1")
        .env("QSV_CENSUS_TIGERWEB_URL", base)
        .env(
            "QSV_CACHE_DIR",
            wrk.path("boundary-cache").to_string_lossy().to_string(),
        );
        let out = wrk.output(&mut cmd);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{stderr}");
        let html = std::fs::read_to_string(wrk.path("m.html")).unwrap();
        let traces = choropleth_traces(&html);
        assert!(!traces.is_empty(), "no region map drawn");
        assert_eq!(traces[0]["featureidkey"], "properties.STUSAB");
        assert!(
            z_by_location(&traces[0]).contains_key("PA"),
            "the state column must draw the map"
        );
    });
}

// #4694: `viz smart` with only a state-NAME column draws the count map and a per-resident rate
// map from STATE population.
#[test]
#[serial]
fn viz_smart_state_name_column_draws_a_census_rate_map() {
    let wrk = Workdir::new("viz_smart_state_name_column_draws_a_census_rate_map");
    wrk.create_from_string(
        "st.csv",
        "state,cases\nPennsylvania,100\nPennsylvania,300\nNew York,200\nNew York,400\n",
    );
    wrk.create_from_string(
        "dict.schema.json",
        r#"{
          "$schema": "https://json-schema.org/draft/2020-12/schema",
          "type": "object",
          "properties": {
            "state": { "type": "string", "title": "Recipient State Name", "x-qsv": { "qsv_type": "String", "role": "dimension", "concept": "geo.state" } },
            "cases": { "type": "number", "x-qsv": { "qsv_type": "Integer", "role": "measure", "concept": "measure.amount" } }
          }
        }"#,
    );

    with_mock_tigerweb(|base, observed| {
        let mut cmd = wrk.command("viz");
        cmd.args([
            "smart",
            "st.csv",
            "--geojson",
            "auto",
            "--denominator",
            "census",
            "-o",
            "st.html",
            "--dictionary",
        ])
        .arg(wrk.path("dict.schema.json"))
        .env("QSV_VIZ_NO_COMPRESS", "1")
        .env("QSV_CENSUS_TIGERWEB_URL", base)
        .env("QSV_CENSUS_API_URL", format!("{base}/data"))
        .env(
            "QSV_CACHE_DIR",
            wrk.path("boundary-cache").to_string_lossy().to_string(),
        );
        let out = wrk.output(&mut cmd);
        assert!(
            out.status.success(),
            "state-name smart + census denominator must render: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let html = std::fs::read_to_string(wrk.path("st.html")).unwrap();
        let traces = choropleth_traces(&html);
        assert!(
            traces.len() >= 2,
            "expected a count map and a rate map, got {} choropleth traces",
            traces.len()
        );
        assert!(
            html.contains("residents"),
            "the rate map must be per resident"
        );
        let z = z_by_location(&traces[0]);
        assert!(
            z.contains_key("42") && z.contains_key("36"),
            "names must key onto the GEOIDs: {z:?}"
        );
        let asked = observed.where_clauses.lock().unwrap().clone();
        assert!(
            asked.iter().any(|c| c.starts_with("acs?state")),
            "expected a STATE-level ACS request: {asked:?}"
        );
    });
}

// The #4681 repro: `viz smart --geojson auto --denominator census` on state-level data had no path
// at all ("none of this dataset's region columns ... resolve"). It must draw the count map AND the
// per-resident rate map, and the error-free run must fetch STATE population.
#[test]
#[serial]
fn viz_smart_state_column_draws_a_census_rate_map() {
    let wrk = Workdir::new("viz_smart_state_column_draws_a_census_rate_map");
    wrk.create_from_string("st.csv", "state,cases\nPA,100\nPA,300\nNY,200\nNY,400\n");
    wrk.create_from_string(
        "dict.schema.json",
        r#"{
          "$schema": "https://json-schema.org/draft/2020-12/schema",
          "type": "object",
          "properties": {
            "state": { "type": "string", "title": "Recipient State Code", "x-qsv": { "qsv_type": "String", "role": "dimension", "concept": "geo.state" } },
            "cases": { "type": "number", "x-qsv": { "qsv_type": "Integer", "role": "measure", "concept": "measure.amount" } }
          }
        }"#,
    );

    with_mock_tigerweb(|base, observed| {
        let mut cmd = wrk.command("viz");
        cmd.args([
            "smart",
            "st.csv",
            "--geojson",
            "auto",
            "--denominator",
            "census",
            "-o",
            "st.html",
            "--dictionary",
        ])
        .arg(wrk.path("dict.schema.json"))
        .env("QSV_VIZ_NO_COMPRESS", "1")
        .env("QSV_CENSUS_TIGERWEB_URL", base)
        .env("QSV_CENSUS_API_URL", format!("{base}/data"))
        .env(
            "QSV_CACHE_DIR",
            wrk.path("boundary-cache").to_string_lossy().to_string(),
        );
        let out = wrk.output(&mut cmd);
        assert!(
            out.status.success(),
            "state-level smart + census denominator must render: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let html = std::fs::read_to_string(wrk.path("st.html")).unwrap();
        let traces = choropleth_traces(&html);
        assert!(
            traces.len() >= 2,
            "expected a count map and a rate map, got {} choropleth traces",
            traces.len()
        );
        assert!(
            html.contains("residents"),
            "the rate map must be per resident"
        );
        let asked = observed.where_clauses.lock().unwrap().clone();
        assert!(
            asked.iter().any(|c| c.starts_with("acs?state")),
            "expected a STATE-level ACS request: {asked:?}"
        );
    });
}

// #4680: `--denominator census` used to REFUSE the whole map when the region column held any code
// that is not one of the 52 ACS states (here GU, which has a polygon, and AA, a military "state"
// that has none). `--denominator`'s help promises "Uncovered regions are excluded and reported":
// the run must render, name the excluded codes, and leave every real state's rate exactly what it
// is without them.
#[test]
#[serial]
fn viz_denominator_census_excludes_and_reports_territories() {
    let wrk = Workdir::new("viz_denominator_census_excludes_and_reports_territories");
    let states_geojson = serde_json::json!({
        "type": "FeatureCollection",
        "features": [
            state_feature("42", "PA", "Pennsylvania", 44.0),
            state_feature("36", "NY", "New York", 42.0),
            state_feature("66", "GU", "Guam", 46.0),
            state_feature("60", "AS", "American Samoa", 48.0),
        ]
    });
    wrk.create_from_string("states.geojson", &states_geojson.to_string());
    wrk.create_from_string(
        "with.csv",
        "state,cases\nPA,100\nNY,200\nGU,5\nAS,3\nAA,1\n",
    );
    wrk.create_from_string("without.csv", "state,cases\nPA,100\nNY,200\n");

    with_mock_tigerweb(|base, _observed| {
        let run = |csv: &str| {
            let mut cmd = wrk.command("viz");
            cmd.args([
                "choropleth",
                csv,
                "--locations",
                "state",
                "--value",
                "cases",
                "--location-mode",
                "geojson-id",
                "--geojson",
                "states.geojson",
                "--feature-id-key",
                "properties.STUSAB",
                "--denominator",
                "census",
            ])
            .env("QSV_VIZ_NO_COMPRESS", "1")
            .env("QSV_CENSUS_API_URL", format!("{base}/data"))
            .env(
                "QSV_CACHE_DIR",
                wrk.path(&format!("cache-{csv}"))
                    .to_string_lossy()
                    .to_string(),
            );
            wrk.output(&mut cmd)
        };

        let with = run("with.csv");
        let stderr = String::from_utf8_lossy(&with.stderr);
        assert!(
            with.status.success(),
            "territory codes must be excluded, not fatal: {stderr}"
        );
        assert!(
            stderr.contains("excluded from the rate")
                && stderr.contains("GU")
                && stderr.contains("AS"),
            "the excluded regions must be reported: {stderr}"
        );

        let without = run("without.csv");
        assert!(without.status.success());
        let z_with = z_by_location(&choropleth_traces(&String::from_utf8_lossy(&with.stdout))[0]);
        let z_without =
            z_by_location(&choropleth_traces(&String::from_utf8_lossy(&without.stdout))[0]);
        for st in ["PA", "NY"] {
            assert!(
                z_without.contains_key(st),
                "{st} missing from the baseline: {z_without:?}"
            );
            assert_eq!(
                z_with.get(st),
                z_without.get(st),
                "{st}'s rate must not change because territories were present"
            );
        }
        for st in ["GU", "AS", "AA"] {
            assert!(
                !z_with.contains_key(st),
                "{st} has no population and must not be shaded as a rate: {z_with:?}"
            );
        }
    });
}

// #4680, county side: the Data API answers a county query `in=` a state it has no rows for (an
// island area) with 204 and an EMPTY body. That used to parse as "not valid JSON", be misreported
// as a bad API key, and abort the run; it must exclude-and-report like any uncovered region.
#[test]
#[serial]
fn viz_denominator_census_excludes_an_uncovered_state_s_counties() {
    let wrk = Workdir::new("viz_denominator_census_excludes_an_uncovered_state_s_counties");
    let counties = serde_json::json!({
        "type": "FeatureCollection",
        "features": [
            {"type": "Feature", "properties": {"GEOID": "42003"},
             "geometry": {"type": "Polygon", "coordinates": [[[0.0,0.0],[0.0,1.0],[1.0,1.0],[1.0,0.0],[0.0,0.0]]]}},
            {"type": "Feature", "properties": {"GEOID": "42101"},
             "geometry": {"type": "Polygon", "coordinates": [[[2.0,0.0],[2.0,1.0],[3.0,1.0],[3.0,0.0],[2.0,0.0]]]}},
            {"type": "Feature", "properties": {"GEOID": "60010"},
             "geometry": {"type": "Polygon", "coordinates": [[[4.0,0.0],[4.0,1.0],[5.0,1.0],[5.0,0.0],[4.0,0.0]]]}}
        ]
    });
    wrk.create_from_string("counties.geojson", &counties.to_string());
    wrk.create_from_string("c.csv", "fips,cases\n42003,10\n42101,20\n60010,3\n");

    with_mock_tigerweb(|base, _observed| {
        let mut cmd = wrk.command("viz");
        cmd.args([
            "choropleth",
            "c.csv",
            "--locations",
            "fips",
            "--value",
            "cases",
            "--location-mode",
            "geojson-id",
            "--geojson",
            "counties.geojson",
            "--feature-id-key",
            "properties.GEOID",
            "--denominator",
            "census",
        ])
        .env("QSV_VIZ_NO_COMPRESS", "1")
        .env("QSV_CENSUS_API_URL", format!("{base}/data"))
        .env(
            "QSV_CACHE_DIR",
            wrk.path("cache").to_string_lossy().to_string(),
        );
        let out = wrk.output(&mut cmd);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            out.status.success(),
            "an uncovered state's counties must be excluded, not fatal: {stderr}"
        );
        assert!(
            !stderr.contains("QSV_CENSUS_API_KEY"),
            "a 204 must not be reported as a key problem: {stderr}"
        );
        assert!(
            stderr.contains("excluded from the rate") && stderr.contains("60010"),
            "the uncovered county must be reported: {stderr}"
        );
    });
}

// #4681's guard: a state column resolves near 100% by construction, so it must NOT outrank a finer
// region column in the same dataset. The county map stays; the States layer is never even asked.
// (The gallery's county-name dashboards carry exactly this shape: a county column plus a state
// column kept for disambiguation.)
/// Run `viz smart --geojson auto` over a dataset whose FIRST column holds state codes tagged
/// `state_concept`, beside a county-FIPS column, and assert the county column keeps the map.
fn assert_county_column_outranks_state_column(
    test_name: &str,
    st_values: &[&str],
    state_concept: &str,
) {
    let wrk = Workdir::new(test_name);
    // the state column comes FIRST, so column order cannot be what keeps the county map; the
    // county column holds exactly two counties whatever the number of rows
    let mut csv = String::from("st,fips,cases\n");
    for (i, st) in st_values.iter().enumerate() {
        let fips = if i % 2 == 0 { "42003" } else { "42101" };
        csv.push_str(&format!("{st},{fips},{}\n", 10 * (i + 1)));
    }
    wrk.create_from_string("mixed.csv", &csv);
    wrk.create_from_string(
        "dict.schema.json",
        &r#"{
          "$schema": "https://json-schema.org/draft/2020-12/schema",
          "type": "object",
          "properties": {
            "st": { "type": "string", "x-qsv": { "qsv_type": "String", "role": "dimension", "concept": "CONCEPT" } },
            "fips": { "type": "string", "x-qsv": { "qsv_type": "String", "role": "dimension", "concept": "geo.county_fips" } },
            "cases": { "type": "number", "x-qsv": { "qsv_type": "Integer", "role": "measure", "concept": "measure.amount" } }
          }
        }"#
        .replace("CONCEPT", state_concept),
    );

    with_mock_tigerweb(|base, observed| {
        let mut cmd = wrk.command("viz");
        cmd.args([
            "smart",
            "mixed.csv",
            "--geojson",
            "auto",
            "-o",
            "m.html",
            "--dictionary",
        ])
        .arg(wrk.path("dict.schema.json"))
        .env("QSV_VIZ_NO_COMPRESS", "1")
        .env("QSV_CENSUS_TIGERWEB_URL", base)
        .env(
            "QSV_CACHE_DIR",
            wrk.path("boundary-cache").to_string_lossy().to_string(),
        );
        let out = wrk.output(&mut cmd);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let html = std::fs::read_to_string(wrk.path("m.html")).unwrap();
        let traces = choropleth_traces(&html);
        assert!(!traces.is_empty(), "no region map drawn");
        assert_eq!(
            traces[0]["featureidkey"], "properties.GEOID",
            "the county column must keep the map ({state_concept})"
        );
        assert!(
            z_by_location(&traces[0]).contains_key("42003"),
            "the map must be keyed by county ({state_concept})"
        );
        // no GEOMETRY fetch from the States layer (a probe of an untagged column is fine)
        let state_fetches: Vec<String> = observed
            .state_queries
            .lock()
            .unwrap()
            .iter()
            .filter(|q| query_param(q, "returnGeometry") == "true")
            .cloned()
            .collect();
        assert!(
            state_fetches.is_empty(),
            "state boundaries must not be fetched while a county column resolves: \
             {state_fetches:?}"
        );
    });
}

// #4681's guard: a state column resolves near 100% by construction, so it must NOT outrank a finer
// region column in the same dataset. A column TAGGED geo.state is pulled out of the probe and
// tried last. (The gallery's county-name dashboards carry exactly this shape.)
#[test]
#[serial]
fn viz_smart_state_column_does_not_outrank_a_county_column() {
    assert_county_column_outranks_state_column(
        "viz_smart_state_column_does_not_outrank_a_county_column",
        &["PA", "PA", "NY", "NY"],
        "geo.state",
    );
}

// The second net: an UNTAGGED column (generic geo.fips) whose values are only a MINORITY of state
// FIPS is not classified as a state column by shape, so it is probed like any code column. Its
// state-shaped values still resolve 100% against the States layer, tying the county column, and it
// would win on column order - unless a probe winner whose best layer is State is demoted behind
// every finer candidate.
#[test]
#[serial]
fn viz_smart_generic_fips_state_column_does_not_outrank_a_county_column() {
    assert_county_column_outranks_state_column(
        "viz_smart_generic_fips_state_column_does_not_outrank_a_county_column",
        &["42", "36", "x1", "x2", "x3"],
        "geo.fips",
    );
}

// REGRESSION (roborev 4931): an untagged state-FIPS column that is the ONLY probe slot skipped the
// probe, so it was tried as-is ahead of a county-NAME column and drew a state map. It must be
// classified as a state column by its values and tried last; the county names keep the map.
// (Before #4681 a 2-digit column normalized to nothing for every layer, so the names always won.)
#[test]
#[serial]
fn viz_smart_lone_state_fips_column_does_not_outrank_county_names() {
    let wrk = Workdir::new("viz_smart_lone_state_fips_column_does_not_outrank_county_names");
    // names unique nationally in the mock's name table, so no state hint is needed to resolve them
    wrk.create_from_string(
        "c.csv",
        "stfp,county,cases\n42,Allegheny County,10\n42,Philadelphia County,20\n24,Baltimore \
         County,30\n24,Baltimore County,40\n",
    );
    wrk.create_from_string(
        "dict.schema.json",
        r#"{
          "$schema": "https://json-schema.org/draft/2020-12/schema",
          "type": "object",
          "properties": {
            "stfp": { "type": "string", "x-qsv": { "qsv_type": "String", "role": "dimension", "concept": "geo.fips" } },
            "county": { "type": "string", "x-qsv": { "qsv_type": "String", "role": "dimension", "concept": "geo.county" } },
            "cases": { "type": "number", "x-qsv": { "qsv_type": "Integer", "role": "measure", "concept": "measure.amount" } }
          }
        }"#,
    );

    with_mock_tigerweb(|base, observed| {
        let mut cmd = wrk.command("viz");
        cmd.args([
            "smart",
            "c.csv",
            "--geojson",
            "auto",
            "-o",
            "c.html",
            "--dictionary",
        ])
        .arg(wrk.path("dict.schema.json"))
        .env("QSV_VIZ_NO_COMPRESS", "1")
        .env("QSV_CENSUS_TIGERWEB_URL", base)
        .env(
            "QSV_CACHE_DIR",
            wrk.path("boundary-cache").to_string_lossy().to_string(),
        );
        let out = wrk.output(&mut cmd);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let html = std::fs::read_to_string(wrk.path("c.html")).unwrap();
        let traces = choropleth_traces(&html);
        assert!(!traces.is_empty(), "no region map drawn");
        let z = z_by_location(&traces[0]);
        assert!(
            z.contains_key("42003") && z.contains_key("24005"),
            "the county names must keep the map: {z:?}"
        );
        let state_fetches: Vec<String> = observed
            .state_queries
            .lock()
            .unwrap()
            .iter()
            .filter(|q| query_param(q, "returnGeometry") == "true")
            .cloned()
            .collect();
        assert!(
            state_fetches.is_empty(),
            "state boundaries must not be fetched while county names resolve: {state_fetches:?}"
        );
    });
}

// #4681: failure messages named candidate columns by dictionary TITLE only ("Recipient State
// Code"), which is not a header anywhere in the CSV. Quote the column too.
#[test]
#[serial]
fn viz_smart_auto_failure_names_columns_not_just_titles() {
    let wrk = Workdir::new("viz_smart_auto_failure_names_columns_not_just_titles");
    // alphanumeric junk normalizes to nothing for every layer, so both candidates score None
    wrk.create_from_string("junk.csv", "zc1,zc2,cases\nx1,y1,1\nx2,y2,2\nx3,y3,3\n");
    wrk.create_from_string(
        "dict.schema.json",
        r#"{
          "$schema": "https://json-schema.org/draft/2020-12/schema",
          "type": "object",
          "properties": {
            "zc1": { "type": "string", "title": "Owner ZIP", "x-qsv": { "qsv_type": "String", "role": "dimension", "concept": "geo.zip_code" } },
            "zc2": { "type": "string", "title": "Clinic ZIP", "x-qsv": { "qsv_type": "String", "role": "dimension", "concept": "geo.zip_code" } },
            "cases": { "type": "number", "x-qsv": { "qsv_type": "Integer", "role": "measure", "concept": "measure.amount" } }
          }
        }"#,
    );

    with_mock_tigerweb(|base, _observed| {
        let mut cmd = wrk.command("viz");
        cmd.args(["smart", "junk.csv", "--geojson", "auto", "--dictionary"])
            .arg(wrk.path("dict.schema.json"))
            .env("QSV_CENSUS_TIGERWEB_URL", base)
            .env(
                "QSV_CACHE_DIR",
                wrk.path("boundary-cache").to_string_lossy().to_string(),
            );
        let out = wrk.output(&mut cmd);
        assert!(!out.status.success());
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains("Owner ZIP (zc1)") && stderr.contains("Clinic ZIP (zc2)"),
            "candidates must be named by title AND column: {stderr}"
        );
    });
}

// REGRESSION (roborev 4932): the value-shape rule that files a lone state-FIPS column as a state
// candidate must not claim a COUNTY column that merely contains a placeholder. Distinct values
// `["0", "1", "42003", "42101"]` are half state-shaped placeholders, but the two real codes resolve
// as counties and clear the 50% coverage gate on their own, so the column must keep its normal
// place ahead of the county-name candidate. The two columns name DIFFERENT counties (PA vs MD/MA),
// so the map shows which one won. Two real codes, not one: a single matched region draws no map,
// which would hide the ordering entirely.
#[test]
#[serial]
fn viz_smart_county_code_column_with_a_placeholder_is_not_a_state_column() {
    let wrk = Workdir::new("viz_smart_county_code_column_with_a_placeholder_is_not_a_state_column");
    wrk.create_from_string(
        "c.csv",
        "fips,county,cases\n0,Baltimore County,10\n42003,Hampden County,20\n1,Baltimore \
         County,30\n42101,Hampden County,40\n",
    );
    wrk.create_from_string(
        "dict.schema.json",
        r#"{
          "$schema": "https://json-schema.org/draft/2020-12/schema",
          "type": "object",
          "properties": {
            "fips": { "type": "string", "x-qsv": { "qsv_type": "String", "role": "dimension", "concept": "geo.county_fips" } },
            "county": { "type": "string", "x-qsv": { "qsv_type": "String", "role": "dimension", "concept": "geo.county" } },
            "cases": { "type": "number", "x-qsv": { "qsv_type": "Integer", "role": "measure", "concept": "measure.amount" } }
          }
        }"#,
    );

    with_mock_tigerweb(|base, _observed| {
        let mut cmd = wrk.command("viz");
        cmd.args([
            "smart",
            "c.csv",
            "--geojson",
            "auto",
            "-o",
            "c.html",
            "--dictionary",
        ])
        .arg(wrk.path("dict.schema.json"))
        .env("QSV_VIZ_NO_COMPRESS", "1")
        .env("QSV_CENSUS_TIGERWEB_URL", base)
        .env(
            "QSV_CACHE_DIR",
            wrk.path("boundary-cache").to_string_lossy().to_string(),
        );
        let out = wrk.output(&mut cmd);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let html = std::fs::read_to_string(wrk.path("c.html")).unwrap();
        let traces = choropleth_traces(&html);
        assert!(!traces.is_empty(), "no region map drawn");
        let z = z_by_location(&traces[0]);
        assert!(
            z.contains_key("42003") && z.contains_key("42101") && !z.contains_key("24005"),
            "the county-code column must keep the map, not the county names: {z:?}"
        );
    });
}

// REGRESSION (roborev 4933): a lone code column skipped the probe, so no layer was known and a
// column that resolves only as STATES was tried ahead of county names whenever the value-shape
// rule could not classify it - here a state-FIPS column carrying a finer-shaped placeholder
// (`99999` could be a county or a ZCTA). With a county-name slot queued behind it, the lone column
// must be probed and, resolving best as States, tried last.
#[test]
#[serial]
fn viz_smart_lone_mixed_state_column_is_probed_and_tried_last() {
    let wrk = Workdir::new("viz_smart_lone_mixed_state_column_is_probed_and_tried_last");
    wrk.create_from_string(
        "c.csv",
        "stfp,county,cases\n42,Baltimore County,10\n24,Baltimore city,20\n99999,Baltimore \
         County,30\n24,Baltimore city,40\n",
    );
    wrk.create_from_string(
        "dict.schema.json",
        r#"{
          "$schema": "https://json-schema.org/draft/2020-12/schema",
          "type": "object",
          "properties": {
            "stfp": { "type": "string", "x-qsv": { "qsv_type": "String", "role": "dimension", "concept": "geo.fips" } },
            "county": { "type": "string", "x-qsv": { "qsv_type": "String", "role": "dimension", "concept": "geo.county" } },
            "cases": { "type": "number", "x-qsv": { "qsv_type": "Integer", "role": "measure", "concept": "measure.amount" } }
          }
        }"#,
    );

    with_mock_tigerweb(|base, observed| {
        let mut cmd = wrk.command("viz");
        cmd.args([
            "smart",
            "c.csv",
            "--geojson",
            "auto",
            "-o",
            "c.html",
            "--dictionary",
        ])
        .arg(wrk.path("dict.schema.json"))
        .env("QSV_VIZ_NO_COMPRESS", "1")
        .env("QSV_CENSUS_TIGERWEB_URL", base)
        .env(
            "QSV_CACHE_DIR",
            wrk.path("boundary-cache").to_string_lossy().to_string(),
        );
        let out = wrk.output(&mut cmd);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let html = std::fs::read_to_string(wrk.path("c.html")).unwrap();
        let traces = choropleth_traces(&html);
        assert!(!traces.is_empty(), "no region map drawn");
        let z = z_by_location(&traces[0]);
        assert!(
            z.contains_key("24005") && z.contains_key("24510"),
            "the county names must keep the map: {z:?}"
        );
        let state_fetches: Vec<String> = observed
            .state_queries
            .lock()
            .unwrap()
            .iter()
            .filter(|q| query_param(q, "returnGeometry") == "true")
            .cloned()
            .collect();
        assert!(
            state_fetches.is_empty(),
            "state boundaries must not be fetched while county names resolve: {state_fetches:?}"
        );
    });
}
