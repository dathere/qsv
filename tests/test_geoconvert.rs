use crate::workdir::Workdir;

#[test]
fn geoconvert_geojson_to_csv_basic() {
    let wrk = Workdir::new("geojson_to_csv_basic");
    wrk.create_from_string(
        "data.geojson",
        r#"{
  "type": "Feature",
  "geometry": {
    "type": "Point",
    "coordinates": [125.6, 10.1]
  },
  "properties": {
    "name": "Dinagat Islands"
  }
}"#,
    );
    let mut cmd = wrk.command("geoconvert");
    cmd.arg("data.geojson").arg("geojson").arg("csv");

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["geometry", "name"],
        svec!["POINT(125.6 10.1)", "Dinagat Islands"],
    ];
    assert_eq!(got, expected);
}

#[test]
#[ignore = "requires large TX_Cities.geojson fixture removed to reduce repo size"]
fn geoconvert_geojson_to_csv() {
    let wrk = Workdir::new("geoconvert_geojson_to_csv");
    let txcities_geojson = wrk.load_test_file("TX_Cities.geojson");
    let txcities_csv = wrk.path("TX_cities.csv").to_string_lossy().to_string();

    let mut cmd = wrk.command("geoconvert");
    cmd.arg(txcities_geojson)
        .arg("geojson")
        .arg("csv")
        .args(["--output", &txcities_csv]);

    wrk.assert_success(&mut cmd);

    let txcities_csv_first5 = wrk
        .path("TX_cities-first5.csv")
        .to_string_lossy()
        .to_string();

    let mut cmd = wrk.command("slice");
    cmd.arg(txcities_csv)
        .args(["--len", "5"])
        .args(["--output", &txcities_csv_first5]);

    wrk.assert_success(&mut cmd);

    let mut cmd = wrk.command("select");
    cmd.args(["name,Shape_Length,Shape_Area"])
        .arg(&txcities_csv_first5);

    let got: String = wrk.stdout(&mut cmd);
    let expected = r#"name,Shape_Length,Shape_Area
Abbott,0,0
Abernathy,0,0
Abilene,0,0
Ackerly,0,0
Addison,0,0"#;
    assert_eq!(got, expected);
}

#[test]
fn geoconvert_csv_to_geojson_latlon_order() {
    // Regression: GeoJSON RFC 7946 §3.1.1 requires coordinates as [longitude, latitude].
    // A prior version of the --latitude/--longitude path emitted [lat, lon].
    let wrk = Workdir::new("geoconvert_csv_to_geojson_latlon_order");
    wrk.create(
        "data.csv",
        vec![
            svec!["name", "lat", "lon"],
            svec!["Dinagat Islands", "10.1", "125.6"],
        ],
    );

    let mut cmd = wrk.command("geoconvert");
    cmd.arg("data.csv")
        .arg("csv")
        .arg("geojson")
        .args(["--latitude", "lat"])
        .args(["--longitude", "lon"]);

    let got: String = wrk.stdout_on_success(&mut cmd);
    let geojson: serde_json::Value = serde_json::from_str(&got).unwrap();
    let feature = &geojson["features"][0];
    // Coordinates must be [longitude, latitude]: longitude (125.6) first.
    assert_eq!(
        feature["geometry"],
        serde_json::json!({"type": "Point", "coordinates": [125.6, 10.1]}),
        "expected [lon, lat] order, got: {got}"
    );
    // the latitude/longitude columns become the geometry, not properties
    assert_eq!(
        feature["properties"],
        serde_json::json!({"name": "Dinagat Islands"})
    );
}

#[test]
fn geoconvert_geojson_to_csv_max_length_inline() {
    // Regression: --max-length must not panic on multi-byte UTF-8 in property values
    // and must truncate values >max_len to "<first max_len bytes>...".
    let wrk = Workdir::new("geoconvert_geojson_to_csv_max_length_inline");
    // "Café — Île" has multi-byte UTF-8 chars near byte 5 ('é' is 2 bytes).
    wrk.create_from_string(
        "data.geojson",
        r#"{
  "type": "Feature",
  "geometry": { "type": "Point", "coordinates": [125.6, 10.1] },
  "properties": { "name": "Café — Île de Dinagat" }
}"#,
    );

    let mut cmd = wrk.command("geoconvert");
    cmd.arg("data.geojson")
        .arg("geojson")
        .arg("csv")
        .args(["--max-length", "5"]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    // Header row plus the truncated data row.
    assert_eq!(got[0], svec!["geometry", "name"]);
    // geometry "POINT(125.6 10.1)" is longer than 5, so it must be truncated to <=5 bytes + "...".
    assert!(got[1][0].ends_with("..."));
    assert!(got[1][0].len() <= 5 + 3);
    // name: first 5 bytes of "Café — Île de Dinagat" land mid-char on é if naive byte slicing
    // is used; verify it didn't panic and ends with the ellipsis.
    assert!(got[1][1].ends_with("..."));
}

#[test]
fn geoconvert_geojson_to_csv_properties_in_different_order() {
    // geozero's CsvWriter takes the columns from the first feature and panicked
    // ("CSV features must all have the same column names") when a later feature
    // listed the same properties in another order.
    let wrk = Workdir::new("geoconvert_geojson_to_csv_properties_in_different_order");
    wrk.create_from_string(
        "data.geojson",
        r#"{"type": "FeatureCollection", "features": [
  {"type": "Feature", "geometry": {"type": "Point", "coordinates": [1, 2]},
   "properties": {"name": "a", "pop": 1}},
  {"type": "Feature", "geometry": {"type": "Point", "coordinates": [3, 4]},
   "properties": {"pop": 2, "name": "b"}}
]}"#,
    );
    let mut cmd = wrk.command("geoconvert");
    cmd.args(["data.geojson", "geojson", "csv"]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["geometry", "name", "pop"],
        svec!["POINT(1 2)", "a", "1"],
        svec!["POINT(3 4)", "b", "2"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn geoconvert_geojson_to_csv_missing_and_null_properties() {
    // A property can be absent or null in some features, a feature's properties
    // can be null, and a property can first appear after the first feature. Every
    // property becomes a column (in the order first seen), and is empty where a
    // feature has no value for it. geozero's CsvWriter used to fail with "found
    // record with 2 fields, but the previous record has 3 fields", or panic
    // with an index out of bounds.
    let wrk = Workdir::new("geoconvert_geojson_to_csv_missing_and_null_properties");
    wrk.create_from_string(
        "data.geojson",
        r#"{"type": "FeatureCollection", "features": [
  {"type": "Feature", "geometry": {"type": "Point", "coordinates": [1, 2]},
   "properties": {"name": "a", "pop": null}},
  {"type": "Feature", "geometry": {"type": "Point", "coordinates": [3, 4]},
   "properties": {"name": "b", "pop": 2, "area": 5.5}},
  {"type": "Feature", "geometry": {"type": "Point", "coordinates": [5, 6]},
   "properties": {"area": 7.5}},
  {"type": "Feature", "geometry": {"type": "Point", "coordinates": [7, 8]},
   "properties": null}
]}"#,
    );
    let expected = vec![
        svec!["geometry", "name", "pop", "area"],
        svec!["POINT(1 2)", "a", "", ""],
        svec!["POINT(3 4)", "b", "2", "5.5"],
        svec!["POINT(5 6)", "", "", "7.5"],
        svec!["POINT(7 8)", "", "", ""],
    ];

    let mut cmd = wrk.command("geoconvert");
    cmd.args(["data.geojson", "geojson", "csv"]);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, expected);

    // same from stdin, and through the --max-length path
    let mut cmd = wrk.command("geoconvert");
    cmd.args(["-", "geojson", "csv", "--max-length", "3"])
        .stdin(std::fs::File::open(wrk.path("data.geojson")).unwrap());
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got[0], expected[0]);
    assert_eq!(got[2], svec!["POI...", "b", "2", "5.5"]);
    assert_eq!(got[4], svec!["POI...", "", "", ""]);
}

#[test]
fn geoconvert_geojson_to_csv_null_before_other_properties() {
    // Even when every feature has the same properties, a null one that is not the
    // last made geozero's CsvWriter panic (index out of bounds) from the second
    // feature on: the reader skips nulls but still counts them in the property
    // index. A property that is null in every feature gets no column, as before.
    let wrk = Workdir::new("geoconvert_geojson_to_csv_null_before_other_properties");
    wrk.create_from_string(
        "data.geojson",
        r#"{"type": "FeatureCollection", "features": [
  {"type": "Feature", "geometry": {"type": "Point", "coordinates": [1, 2]},
   "properties": {"name": "a", "pop": null, "area": 1.5}},
  {"type": "Feature", "geometry": {"type": "Point", "coordinates": [3, 4]},
   "properties": {"name": "b", "pop": null, "area": 2.5}}
]}"#,
    );
    let mut cmd = wrk.command("geoconvert");
    cmd.args(["data.geojson", "geojson", "csv"]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let expected = vec![
        svec!["geometry", "name", "area"],
        svec!["POINT(1 2)", "a", "1.5"],
        svec!["POINT(3 4)", "b", "2.5"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn geoconvert_csv_partial_latlon_flag_errors() {
    // Regression: only one of --latitude/--longitude must produce a clear error,
    // not the generic "specify --geometry or --latitude/--longitude" message.
    let wrk = Workdir::new("geoconvert_csv_partial_latlon_flag_errors");
    wrk.create(
        "data.csv",
        vec![svec!["name", "lat", "lon"], svec!["x", "10.1", "125.6"]],
    );

    let mut cmd = wrk.command("geoconvert");
    cmd.arg("data.csv")
        .arg("csv")
        .arg("geojson")
        .args(["--latitude", "lat"]);

    let got = wrk.stderr_on_error(&mut cmd);
    assert!(
        got.contains("--latitude and --longitude must be used together"),
        "expected partial-flag error, got: {got}"
    );
}

#[test]
#[ignore = "requires large TX_Cities.geojson fixture removed to reduce repo size"]
fn geoconvert_geojson_to_csv_max_length() {
    let wrk = Workdir::new("geoconvert_geojson_to_csv_max_length");
    let txcities_geojson = wrk.load_test_file("TX_Cities.geojson");
    let txcities_csv = wrk
        .path("TX_cities_max_length.csv")
        .to_string_lossy()
        .to_string();

    // Convert GeoJSON to CSV with max-length option set to 10
    let mut cmd = wrk.command("geoconvert");
    cmd.arg(txcities_geojson)
        .arg("geojson")
        .arg("csv")
        .args(["--max-length", "10"])
        .args(["--output", &txcities_csv]);

    wrk.assert_success(&mut cmd);

    let mut cmd = wrk.command("slice");
    cmd.arg(txcities_csv).args(["--len", "5"]);

    let got: String = wrk.stdout_on_success(&mut cmd);

    let expected = r#"geometry,OBJECTID,name,Shape_Length,Shape_Area
POLYGON((-...,1,Abbott,0,0
MULTIPOLYG...,2,Abernathy,0,0
POLYGON((-...,3,Abilene,0,0
POLYGON((-...,4,Ackerly,0,0
POLYGON((-...,5,Addison,0,0"#;
    assert_eq!(got, expected);
}

/// Parse geoconvert's GeoJSON output and return each feature's `name` property.
fn feature_names(geojson: &str) -> Vec<String> {
    let value: serde_json::Value = serde_json::from_str(geojson)
        .unwrap_or_else(|e| panic!("output is not valid JSON ({e}): {geojson}"));
    value["features"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["properties"]["name"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn geoconvert_csv_latlon_skips_unusable_rows() {
    // The FIRST data row is unusable: skipped rows must not leave a gap in the
    // feature indexes, or GeoJsonWriter emits `"features": [,{...}` (invalid JSON).
    let wrk = Workdir::new("geoconvert_csv_latlon_skips_unusable_rows");
    wrk.create(
        "data.csv",
        vec![
            svec!["name", "lat", "lon"],
            svec!["empty", "", ""],
            svec!["A", " 40.7 ", " -74.0 "],
            svec!["nan", "NaN", "inf"],
            svec!["text", "abc", "1"],
            svec!["range", "200", "500"],
            svec!["B", "41", "-73"],
        ],
    );
    let mut cmd = wrk.command("geoconvert");
    cmd.args(["data.csv", "csv", "geojson", "-y", "lat", "-x", "lon"]);

    let output = wrk.output(&mut cmd);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    // padded values are trimmed and kept; everything else is skipped
    assert_eq!(feature_names(&stdout), vec!["A", "B"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains(
            "Skipped 4 of 6 rows with unusable geometry (1 empty, 2 invalid coordinates, 1 out of \
             range; first at line 2)."
        ),
        "got: {stderr}"
    );
    assert!(!stderr.contains("swapped"), "got: {stderr}");
}

#[test]
fn geoconvert_csv_latlon_swapped_hint() {
    let wrk = Workdir::new("geoconvert_csv_latlon_swapped_hint");
    wrk.create(
        "data.csv",
        vec![
            svec!["name", "lat", "lon"],
            svec!["ok", "37.77", "-122.42"],
            svec!["swapped1", "-122.42", "37.77"],
            svec!["swapped2", "-118.24", "34.05"],
        ],
    );
    let mut cmd = wrk.command("geoconvert");
    cmd.args(["data.csv", "csv", "geojson", "-y", "lat", "-x", "lon"]);

    let output = wrk.output(&mut cmd);
    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("2 out of range") && stderr.contains("swapped?"),
        "got: {stderr}"
    );
}

#[test]
fn geoconvert_csv_latlon_all_skipped_is_an_error() {
    // State Plane feet in the lat/lon columns: every row is out of range, which
    // must fail rather than exit 0 with an empty FeatureCollection.
    let wrk = Workdir::new("geoconvert_csv_latlon_all_skipped_is_an_error");
    wrk.create(
        "data.csv",
        vec![
            svec!["name", "lat", "lon"],
            svec!["A", "221000", "992000"],
            svec!["B", "183000", "999000"],
        ],
    );
    let mut cmd = wrk.command("geoconvert");
    cmd.args(["data.csv", "csv", "geojson", "-y", "lat", "-x", "lon"]);

    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(
        stderr.contains("All 2 rows were skipped") && stderr.contains("projected coordinates"),
        "got: {stderr}"
    );
}

#[test]
fn geoconvert_csv_wkt_skips_unusable_rows() {
    let wrk = Workdir::new("geoconvert_csv_wkt_skips_unusable_rows");
    wrk.create(
        "data.csv",
        vec![
            svec!["name", "geometry"],
            svec!["A", "POINT(-74 40.7)"],
            svec!["bad", "NOT WKT"],
            svec!["empty", ""],
            svec!["B", "LINESTRING(1 2, 3 4)"],
        ],
    );
    let mut cmd = wrk.command("geoconvert");
    cmd.args(["data.csv", "csv", "geojson", "-g", "geometry"]);

    let output = wrk.output(&mut cmd);
    assert!(output.status.success());
    assert_eq!(
        feature_names(&String::from_utf8_lossy(&output.stdout)),
        vec!["A", "B"]
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Skipped 2 of 4 rows") && stderr.contains("1 empty, 1 invalid WKT"),
        "got: {stderr}"
    );
}

#[test]
fn geoconvert_csv_missing_column_writes_no_output() {
    // A misnamed column must fail before the output file is created.
    let wrk = Workdir::new("geoconvert_csv_missing_column_writes_no_output");
    wrk.create(
        "data.csv",
        vec![svec!["name", "geometry"], svec!["A", "POINT(1 2)"]],
    );
    let mut cmd = wrk.command("geoconvert");
    cmd.args([
        "data.csv",
        "csv",
        "geojson",
        "-g",
        "nope",
        "-o",
        "out.geojson",
    ]);

    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(
        stderr.contains("Geometry column 'nope' not found"),
        "got: {stderr}"
    );
    assert!(!wrk.path("out.geojson").exists());
}

#[test]
fn geoconvert_csv_wkt_to_csv() {
    // CSV-to-CSV no longer requires --max-length in --geometry mode
    let wrk = Workdir::new("geoconvert_csv_wkt_to_csv");
    wrk.create(
        "data.csv",
        vec![svec!["name", "geometry"], svec!["A", "POINT(1 2)"]],
    );
    let mut cmd = wrk.command("geoconvert");
    cmd.args(["data.csv", "csv", "csv", "-g", "geometry"]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![svec!["geometry", "name"], svec!["POINT(1 2)", "A"]]
    );
}

#[test]
fn geoconvert_tsv_and_delimiter_input() {
    let wrk = Workdir::new("geoconvert_tsv_and_delimiter_input");
    wrk.create_from_string("data.tsv", "name\tlat\tlon\nA\t40.7\t-74\n");
    wrk.create_from_string("semicolons.csv", "name;lat;lon\nA;40.7;-74\n");
    let expected = vec![svec!["geometry", "name"], svec!["POINT(-74 40.7)", "A"]];

    let mut cmd = wrk.command("geoconvert");
    cmd.args(["data.tsv", "csv", "csv", "-y", "lat", "-x", "lon"]);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, expected);

    let mut cmd = wrk.command("geoconvert");
    cmd.args([
        "semicolons.csv",
        "csv",
        "csv",
        "-y",
        "lat",
        "-x",
        "lon",
        "-d",
        ";",
    ]);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got, expected);
}

#[test]
fn geoconvert_csv_to_geojsonl_and_svg() {
    let wrk = Workdir::new("geoconvert_csv_to_geojsonl_and_svg");
    wrk.create(
        "data.csv",
        vec![svec!["name", "lat", "lon"], svec!["A", "40.7", "-74"]],
    );

    let mut cmd = wrk.command("geoconvert");
    cmd.args(["data.csv", "csv", "geojsonl", "-y", "lat", "-x", "lon"]);
    let got: String = wrk.stdout_on_success(&mut cmd);
    let feature: serde_json::Value = serde_json::from_str(got.trim()).unwrap();
    assert_eq!(
        feature["geometry"]["coordinates"],
        serde_json::json!([-74, 40.7])
    );
    assert_eq!(feature["properties"]["name"], "A");

    let mut cmd = wrk.command("geoconvert");
    cmd.args(["data.csv", "csv", "svg", "-y", "lat", "-x", "lon"]);
    let got: String = wrk.stdout_on_success(&mut cmd);
    assert!(got.contains(r#"<path d="M -74 40.7 Z"/>"#), "got: {got}");
}

/// Copy a test shapefile's .shp/.shx/.dbf/.prj into the workdir and return the
/// .shp path. Fixtures were generated with pyshp (MIT) from made-up data:
/// three NYC borough points in WGS-84 (Queens has a null `pop`), and two in
/// NY State Plane Long Island (EPSG:2263, US feet).
fn load_shapefile(wrk: &Workdir, stem: &str) -> String {
    for ext in ["shx", "dbf", "prj"] {
        wrk.load_test_file(&format!("{stem}.{ext}"));
    }
    wrk.load_test_file(&format!("{stem}.shp"))
}

#[test]
fn geoconvert_shp_to_csv_keeps_dbf_column_order() {
    // geozero yields a record's fields in HashMap order and drops nulls, so
    // CsvWriter used to panic ("CSV features must all have the same column names").
    // Repeat to catch a lucky HashMap order.
    let wrk = Workdir::new("geoconvert_shp_to_csv_keeps_dbf_column_order");
    let shp = load_shapefile(&wrk, "geoconvert_points_wgs84");
    let expected = vec![
        svec!["geometry", "name", "pop"],
        svec!["POINT(-73.9712 40.7831)", "Manhattan", "1694251"],
        svec!["POINT(-73.9442 40.6782)", "Brooklyn", "2736074"],
        svec!["POINT(-73.7949 40.7282)", "Queens", ""],
    ];
    for _ in 0..5 {
        let mut cmd = wrk.command("geoconvert");
        cmd.arg(&shp).args(["shp", "csv"]);
        let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
        assert_eq!(got, expected);
    }

    let mut cmd = wrk.command("geoconvert");
    cmd.arg(&shp).args(["shp", "csv", "--max-length", "12"]);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got[1], svec!["POINT(-73.97...", "Manhattan", "1694251"]);
}

#[test]
fn geoconvert_shp_to_geojson_geojsonl_svg() {
    let wrk = Workdir::new("geoconvert_shp_to_geojson_geojsonl_svg");
    let shp = load_shapefile(&wrk, "geoconvert_points_wgs84");

    let mut cmd = wrk.command("geoconvert");
    cmd.arg(&shp).args(["shp", "geojson"]);
    let output = wrk.output(&mut cmd);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(
        feature_names(&stdout),
        vec!["Manhattan", "Brooklyn", "Queens"]
    );
    // properties come out in .dbf field order
    assert!(
        stdout.contains(r#""properties": {"name": "Manhattan", "pop": 1694251}"#),
        "got: {stdout}"
    );
    // a WGS-84 .prj is not warned about
    assert!(
        output.stderr.is_empty(),
        "{:?}",
        String::from_utf8_lossy(&output.stderr)
    );

    let mut cmd = wrk.command("geoconvert");
    cmd.arg(&shp).args(["shp", "geojsonl"]);
    let got: String = wrk.stdout_on_success(&mut cmd);
    assert_eq!(got.lines().count(), 3);

    let mut cmd = wrk.command("geoconvert");
    cmd.arg(&shp).args(["shp", "svg"]);
    let got: String = wrk.stdout_on_success(&mut cmd);
    assert_eq!(got.matches("<path ").count(), 3, "got: {got}");
}

#[test]
fn geoconvert_shp_projected_prj_warns() {
    let wrk = Workdir::new("geoconvert_shp_projected_prj_warns");
    let shp = load_shapefile(&wrk, "geoconvert_points_nysp");

    let mut cmd = wrk.command("geoconvert");
    cmd.arg(&shp).args(["shp", "geojsonl"]);
    let output = wrk.output(&mut cmd);
    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr
            .contains(r#"projected CRS "NAD_1983_StatePlane_New_York_Long_Island_FIPS_3104_Feet""#),
        "got: {stderr}"
    );
}

#[test]
fn geoconvert_shp_missing_component_names_file() {
    let wrk = Workdir::new("geoconvert_shp_missing_component_names_file");
    wrk.load_test_file("geoconvert_points_wgs84.shp");
    wrk.load_test_file("geoconvert_points_wgs84.shx");

    let mut cmd = wrk.command("geoconvert");
    cmd.args([
        "geoconvert_points_wgs84.shp",
        "shp",
        "geojson",
        "-o",
        "out.geojson",
    ]);
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(
        stderr.contains("Shapefile component 'geoconvert_points_wgs84.dbf' not found"),
        "got: {stderr}"
    );
    assert!(!wrk.path("out.geojson").exists());
}

/// Every number in `text` (WKT or JSON), rounded to `dp` decimal places, so
/// reprojected coordinates can be compared exactly.
fn round_numbers(text: &str, dp: usize) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_ascii_digit() || (c == '-' && chars.peek().is_some_and(char::is_ascii_digit)) {
            let mut token = String::from(c);
            while let Some(&next) = chars.peek() {
                if next.is_ascii_digit() || matches!(next, '.' | 'e' | 'E' | '+' | '-') {
                    token.push(next);
                    chars.next();
                } else {
                    break;
                }
            }
            let value: f64 = token.parse().unwrap();
            out.push_str(&format!("{value:.dp$}"));
        } else {
            out.push(c);
        }
    }
    out
}

// Expected coordinates below were cross-checked against PROJ 9 (the C library):
// proj4rs agrees with it to 1e-9 degrees for these CRSs.

#[test]
fn geoconvert_csv_reproject_state_plane_to_geojson() {
    let wrk = Workdir::new("geoconvert_csv_reproject_state_plane_to_geojson");
    wrk.create(
        "data.csv",
        vec![
            svec!["name", "easting", "northing"],
            svec!["Manhattan", "984000", "204000"],
            svec!["empty", "", ""],
            // far outside the projection's domain: "succeeds" forward onto the
            // South Pole, but must be skipped
            svec!["absurd", "1e12", "1e12"],
        ],
    );
    let mut cmd = wrk.command("geoconvert");
    cmd.args([
        "data.csv",
        "csv",
        "geojson",
        "-x",
        "easting",
        "-y",
        "northing",
        "--from-crs",
        "EPSG:2263",
    ]);

    let output = wrk.output(&mut cmd);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(feature_names(&stdout), vec!["Manhattan"]);
    assert!(
        round_numbers(&stdout, 6).contains("[-74.000902,40.726610]"),
        "got: {stdout}"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Skipped 2 of 3 rows") && stderr.contains("1 not reprojectable"),
        "got: {stderr}"
    );
}

#[test]
fn geoconvert_csv_reproject_wkt_crs_matches_epsg() {
    // --from-crs as WKT: an ESRI .prj's NY State Plane (EPSG:2263) definition.
    let wrk = Workdir::new("geoconvert_csv_reproject_wkt_crs_matches_epsg");
    wrk.create(
        "data.csv",
        vec![
            svec!["name", "easting", "northing"],
            svec!["Manhattan", "984000", "204000"],
        ],
    );
    let prj = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("resources/test/geoconvert_points_nysp.prj"),
    )
    .unwrap();
    assert!(prj.starts_with("PROJCS["), "got: {prj}");

    let mut cmd = wrk.command("geoconvert");
    cmd.args(["data.csv", "csv", "csv", "-x", "easting", "-y", "northing"])
        .args(["--from-crs", &prj]);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(round_numbers(&got[1][0], 6), "POINT(-74.000902 40.726610)");
}

#[test]
fn geoconvert_shp_reproject_to_svg() {
    let wrk = Workdir::new("geoconvert_shp_reproject_to_svg");
    let shp = load_shapefile(&wrk, "geoconvert_points_wgs84");

    let mut cmd = wrk.command("geoconvert");
    cmd.arg(&shp).args(["shp", "svg", "--to-crs", "EPSG:3857"]);
    let got: String = wrk.stdout_on_success(&mut cmd);
    let paths: Vec<String> = got
        .lines()
        .filter(|line| line.starts_with("<path"))
        .map(|line| round_numbers(line, 2))
        .collect();
    assert_eq!(
        paths,
        vec![
            r#"<path d="M -8234436.32 4980401.41 Z"/>"#,
            r#"<path d="M -8231430.69 4964991.48 Z"/>"#,
            r#"<path d="M -8214810.69 4972333.51 Z"/>"#,
        ]
    );
}

#[test]
fn geoconvert_csv_reproject_wkt_utm_to_csv() {
    // lowercase epsg: prefix, and every vertex of a LINESTRING is reprojected
    let wrk = Workdir::new("geoconvert_csv_reproject_wkt_utm_to_csv");
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "geom"],
            svec!["1", "POINT (583959.37 4507350.99)"],
            svec!["2", "LINESTRING (583959.37 4507350.99, 584000 4507400)"],
            // parses, but cannot be reprojected: skipped before any of it is written
            svec!["3", "LINESTRING (583959.37 4507350.99, 1e12 1e12)"],
        ],
    );
    let mut cmd = wrk.command("geoconvert");
    cmd.args([
        "data.csv",
        "csv",
        "csv",
        "-g",
        "geom",
        "--from-crs",
        "epsg:32618",
    ]);

    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let got: Vec<Vec<String>> = got
        .into_iter()
        .map(|row| vec![round_numbers(&row[0], 6), row[1].clone()])
        .collect();
    assert_eq!(
        got,
        vec![
            svec!["geometry", "id"],
            svec!["POINT(-74.006000 40.712800)", "1"],
            svec!["LINESTRING(-74.006000 40.712800,-74.005513 40.713237)", "2"],
        ]
    );
}

#[test]
fn geoconvert_csv_reproject_proj_string_matches_epsg() {
    let wrk = Workdir::new("geoconvert_csv_reproject_proj_string_matches_epsg");
    wrk.create(
        "data.csv",
        vec![
            svec!["id", "geom"],
            svec!["1", "POINT (583959.37 4507350.99)"],
        ],
    );
    let run = |crs: &str| -> String {
        let mut cmd = wrk.command("geoconvert");
        cmd.args([
            "data.csv",
            "csv",
            "geojsonl",
            "-g",
            "geom",
            "--from-crs",
            crs,
        ]);
        wrk.stdout(&mut cmd)
    };
    let from_epsg = run("EPSG:32618");
    assert!(
        round_numbers(&from_epsg, 6).contains("[-74.006000,40.712800]"),
        "got: {from_epsg}"
    );
    assert_eq!(run("+proj=utm +zone=18 +datum=WGS84 +units=m"), from_epsg);
}

#[test]
fn geoconvert_csv_reproject_latlon_to_web_mercator() {
    // --to-crs alone: the source is EPSG:4326, so its range check still applies
    let wrk = Workdir::new("geoconvert_csv_reproject_latlon_to_web_mercator");
    wrk.create(
        "data.csv",
        vec![
            svec!["name", "lat", "lon"],
            svec!["A", "40.7128", "-74.006"],
            svec!["B", "95", "10"],
        ],
    );
    let mut cmd = wrk.command("geoconvert");
    cmd.args([
        "data.csv",
        "csv",
        "csv",
        "-y",
        "lat",
        "-x",
        "lon",
        "--to-crs",
        "EPSG:3857",
    ]);

    let output = wrk.output(&mut cmd);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(
        round_numbers(&stdout, 2),
        "geometry,name\nPOINT(-8238310.24 4970071.58),A\n"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Skipped 1 of 2 rows") && stderr.contains("1 out of range"),
        "got: {stderr}"
    );
}

#[test]
fn geoconvert_csv_reproject_all_unreprojectable_is_an_error() {
    let wrk = Workdir::new("geoconvert_csv_reproject_all_unreprojectable_is_an_error");
    wrk.create(
        "data.csv",
        vec![
            svec!["name", "x", "y"],
            svec!["A", "1e12", "1e12"],
            svec!["B", "-1e12", "1e12"],
        ],
    );
    let mut cmd = wrk.command("geoconvert");
    cmd.args([
        "data.csv",
        "csv",
        "geojson",
        "-x",
        "x",
        "-y",
        "y",
        "--from-crs",
        "EPSG:2263",
    ]);

    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(
        stderr.contains("All 2 rows were skipped")
            && stderr.contains("2 not reprojectable")
            && stderr.contains("--from-crs"),
        "got: {stderr}"
    );
}

#[test]
fn geoconvert_reproject_bad_crs_is_a_usage_error() {
    let wrk = Workdir::new("geoconvert_reproject_bad_crs_is_a_usage_error");
    wrk.create(
        "data.csv",
        vec![svec!["name", "lat", "lon"], svec!["A", "40.7", "-74"]],
    );
    for (flag, crs, message) in [
        ("--from-crs", "foo", "is not EPSG:<code>, a PROJ string"),
        (
            "--to-crs",
            "EPSG:1",
            "EPSG:1 is not a known coordinate reference system",
        ),
        // beyond the u16 the built-in EPSG definitions are keyed by
        (
            "--to-crs",
            "EPSG:99999",
            "EPSG:99999 is not a known coordinate reference system",
        ),
        ("--to-crs", "EPSG:abc", "'abc' is not an EPSG code"),
        ("--from-crs", "PROJCS[nonsense", "unsupported WKT"),
        // NAD27 UTM 18N: a built-in code, but it needs NADCON grids
        (
            "--from-crs",
            "EPSG:26718",
            "EPSG:26718 needs datum-shift grid files",
        ),
    ] {
        let mut cmd = wrk.command("geoconvert");
        cmd.args([
            "data.csv", "csv", "csv", "-y", "lat", "-x", "lon", flag, crs,
        ]);
        let output = wrk.output(&mut cmd);
        assert_eq!(output.status.code(), Some(2), "{flag} {crs}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains(&format!("{flag}: ")) && stderr.contains(message),
            "{flag} {crs} got: {stderr}"
        );
    }
}

#[test]
fn geoconvert_shp_reproject_uses_prj_as_source() {
    let wrk = Workdir::new("geoconvert_shp_reproject_uses_prj_as_source");
    let shp = load_shapefile(&wrk, "geoconvert_points_nysp");

    let mut cmd = wrk.command("geoconvert");
    cmd.arg(&shp)
        .args(["shp", "geojsonl", "--to-crs", "EPSG:4326"]);
    let output = wrk.output(&mut cmd);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let rounded = round_numbers(&stdout, 6);
    assert!(
        rounded.contains("[-73.972019,40.773267]") && rounded.contains("[-73.946830,40.668957]"),
        "got: {stdout}"
    );
    // reprojecting, so no "output unchanged" warning
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("projected CRS"), "got: {stderr}");
}

#[test]
fn geoconvert_shp_reproject_from_crs_overrides_prj() {
    // An explicit --from-crs wins over the .prj. Here it is wrong (State Plane
    // feet are not longitude/latitude), which must fail, not write nonsense.
    let wrk = Workdir::new("geoconvert_shp_reproject_from_crs_overrides_prj");
    let shp = load_shapefile(&wrk, "geoconvert_points_nysp");

    let mut cmd = wrk.command("geoconvert");
    cmd.arg(&shp).args([
        "shp",
        "csv",
        "--from-crs",
        "EPSG:4326",
        "--to-crs",
        "EPSG:3857",
    ]);
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(
        stderr.contains("Cannot reproject the coordinate (992000, 221000)"),
        "got: {stderr}"
    );
}

#[test]
fn geoconvert_shp_reproject_wgs84_to_web_mercator() {
    let wrk = Workdir::new("geoconvert_shp_reproject_wgs84_to_web_mercator");
    let shp = load_shapefile(&wrk, "geoconvert_points_wgs84");

    let mut cmd = wrk.command("geoconvert");
    cmd.arg(&shp).args(["shp", "csv", "--to-crs", "EPSG:3857"]);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let got: Vec<String> = got.iter().map(|row| round_numbers(&row[0], 2)).collect();
    assert_eq!(
        got,
        vec![
            "geometry",
            "POINT(-8234436.32 4980401.41)",
            "POINT(-8231430.69 4964991.48)",
            "POINT(-8214810.69 4972333.51)",
        ]
    );
}

#[test]
fn geoconvert_geojson_reproject_to_utm() {
    let wrk = Workdir::new("geoconvert_geojson_reproject_to_utm");
    wrk.create_from_string(
        "data.geojson",
        r#"{"type":"FeatureCollection","features":[{"type":"Feature","properties":{"name":"A"},"geometry":{"type":"Point","coordinates":[-74.006,40.7128]}}]}"#,
    );
    let mut cmd = wrk.command("geoconvert");
    cmd.args(["data.geojson", "geojson", "csv", "--to-crs", "EPSG:32618"]);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(round_numbers(&got[1][0], 2), "POINT(583959.37 4507351.00)");
}

#[test]
fn geoconvert_geojson_to_geojsonl_every_line_is_valid() {
    // geozero's GeoJSON reader passes each feature's index as its geometry's,
    // and GeoJsonLineWriter wrote `"geometry": ,{` for every feature after the
    // first (#5201). Nested members must keep their separators.
    let wrk = Workdir::new("geoconvert_geojson_to_geojsonl_every_line_is_valid");
    let geometries = [
        r#"{"type":"Point","coordinates":[0,0]}"#,
        r#"{"type":"Polygon","coordinates":[[[0,0],[1,0],[1,1],[0,0]],[[0.2,0.2],[0.3,0.2],[0.3,0.3],[0.2,0.2]]]}"#,
        r#"{"type":"GeometryCollection","geometries":[{"type":"Point","coordinates":[1,2]},{"type":"MultiPolygon","coordinates":[[[[0,0],[1,0],[1,1],[0,0]]],[[[5,5],[6,5],[6,6],[5,5]]]]}]}"#,
        r#"{"type":"MultiLineString","coordinates":[[[0,0],[1,1]],[[2,2],[3,3]]]}"#,
    ];
    let features: Vec<String> = geometries
        .iter()
        .enumerate()
        .map(|(i, geometry)| {
            format!(r#"{{"type":"Feature","properties":{{"id":{i}}},"geometry":{geometry}}}"#)
        })
        .collect();
    wrk.create_from_string(
        "data.geojson",
        &format!(
            r#"{{"type":"FeatureCollection","features":[{}]}}"#,
            features.join(",")
        ),
    );

    let mut cmd = wrk.command("geoconvert");
    cmd.args(["data.geojson", "geojson", "geojsonl"]);
    let got: String = wrk.stdout_on_success(&mut cmd);
    let lines: Vec<&str> = got.lines().collect();
    assert_eq!(lines.len(), geometries.len(), "got: {got}");
    for (line, geometry) in lines.iter().zip(geometries) {
        let feature: serde_json::Value =
            serde_json::from_str(line).unwrap_or_else(|e| panic!("{e}: {line}"));
        let expected: serde_json::Value = serde_json::from_str(geometry).unwrap();
        assert_eq!(feature["geometry"], expected, "line: {line}");
    }
}

fn elevation_csv(wrk: &Workdir) {
    wrk.create(
        "data.csv",
        vec![
            svec!["name", "lat", "lon", "elev"],
            svec!["A", "52.0", "-1.0", "100"],
            // an empty elevation gives a 2D point
            svec!["B", "40.7", "-74.0", ""],
            svec!["C", "10", "10", "high"],
        ],
    );
}

#[test]
fn geoconvert_csv_elevation_keeps_z() {
    let wrk = Workdir::new("geoconvert_csv_elevation_keeps_z");
    elevation_csv(&wrk);
    let latlon = ["-y", "lat", "-x", "lon", "-z", "elev"];

    // the elevation column is geometry, not a property
    let mut cmd = wrk.command("geoconvert");
    cmd.args(["data.csv", "csv", "csv"]).args(latlon);
    let output = wrk.output(&mut cmd);
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "geometry,name\nPOINT Z (-1 52 100),A\nPOINT(-74 40.7),B\n"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Skipped 1 of 3 rows") && stderr.contains("1 invalid coordinates"),
        "got: {stderr}"
    );

    let mut cmd = wrk.command("geoconvert");
    cmd.args(["data.csv", "csv", "geojsonl"]).args(latlon);
    let got: String = wrk.stdout_on_success(&mut cmd);
    let coordinates: Vec<String> = got
        .lines()
        .map(|line| {
            let feature: serde_json::Value = serde_json::from_str(line).unwrap();
            feature["geometry"]["coordinates"].to_string()
        })
        .collect();
    assert_eq!(coordinates, vec!["[-1,52,100]", "[-74,40.7]"]);

    // SVG is 2D, but the point must not be lost
    let mut cmd = wrk.command("geoconvert");
    cmd.args(["data.csv", "csv", "svg"]).args(latlon);
    let got: String = wrk.stdout_on_success(&mut cmd);
    assert!(got.contains(r#"<path d="M -1 52 Z"/>"#), "got: {got}");
    assert!(got.contains(r#"<path d="M -74 40.7 Z"/>"#), "got: {got}");
}

#[test]
fn geoconvert_csv_elevation_usage_errors() {
    let wrk = Workdir::new("geoconvert_csv_elevation_usage_errors");
    elevation_csv(&wrk);

    let mut cmd = wrk.command("geoconvert");
    cmd.args(["data.csv", "csv", "csv", "-g", "lat", "-z", "elev"]);
    let got = wrk.stderr_on_error(&mut cmd);
    assert!(
        got.contains("--elevation must be used with --latitude and --longitude"),
        "got: {got}"
    );

    let mut cmd = wrk.command("geoconvert");
    cmd.args([
        "data.csv", "csv", "csv", "-y", "lat", "-x", "lon", "-z", "nope",
    ]);
    let got = wrk.stderr_on_error(&mut cmd);
    assert!(
        got.contains("Elevation column 'nope' not found"),
        "got: {got}"
    );
}

#[test]
fn geoconvert_csv_wkt_z_round_trips() {
    // CSV output writes ISO WKT (POINT Z (1 2 3)), which geozero's reader -
    // and so qsv's own CSV input - requires: it rejects POINT(1 2 3). M values
    // are dropped, so POINT M (1 2 4) must not come out as a Z of 4.
    let wrk = Workdir::new("geoconvert_csv_wkt_z_round_trips");
    wrk.create(
        "data.csv",
        vec![
            svec!["name", "geometry"],
            svec!["P", "POINT Z (1 2 3)"],
            svec!["L", "LINESTRING Z (0 0 1, 1 1 2)"],
            svec!["G", "POLYGON Z ((0 0 1, 1 0 1, 1 1 1, 0 0 1))"],
            svec!["M", "POINT M (1 2 4)"],
            svec!["ZM", "POINT ZM (1 2 3 4)"],
            svec!["flat", "POINT (8 9)"],
        ],
    );
    let mut cmd = wrk.command("geoconvert");
    cmd.args(["data.csv", "csv", "csv", "-g", "geometry", "-o", "out.csv"]);
    wrk.assert_success(&mut cmd);
    let got: Vec<Vec<String>> = wrk.read_csv("out.csv");
    // read_csv leaves out the header row
    let expected = vec![
        svec!["POINT Z (1 2 3)", "P"],
        svec!["LINESTRING Z (0 0 1,1 1 2)", "L"],
        svec!["POLYGON Z ((0 0 1,1 0 1,1 1 1,0 0 1))", "G"],
        svec!["POINT(1 2)", "M"],
        svec!["POINT Z (1 2 3)", "ZM"],
        svec!["POINT(8 9)", "flat"],
    ];
    assert_eq!(got, expected);

    let mut cmd = wrk.command("geoconvert");
    cmd.args(["out.csv", "csv", "csv", "-g", "geometry"]);
    let output = wrk.output(&mut cmd);
    assert!(output.status.success());
    assert!(
        output.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let reread: Vec<Vec<String>> = csv::Reader::from_reader(output.stdout.as_slice())
        .records()
        .map(|r| r.unwrap().iter().map(String::from).collect())
        .collect();
    assert_eq!(reread, expected);
}

#[test]
fn geoconvert_shp_z_keeps_elevation() {
    // PointZ: "summit" (-71.3033, 44.2706, 1916.6), "shore" (-70.2553, 43.6591, 2.5)
    let wrk = Workdir::new("geoconvert_shp_z_keeps_elevation");
    let shp = load_shapefile(&wrk, "geoconvert_points_z");

    let mut cmd = wrk.command("geoconvert");
    cmd.arg(&shp).args(["shp", "csv"]);
    let got: String = wrk.stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        "geometry,name\nPOINT Z (-71.3033 44.2706 1916.6),summit\nPOINT Z (-70.2553 43.6591 \
         2.5),shore"
    );

    // reprojecting to UTM leaves Z unchanged
    let mut cmd = wrk.command("geoconvert");
    cmd.arg(&shp)
        .args(["shp", "geojsonl", "--to-crs", "EPSG:32619"]);
    let got: String = wrk.stdout_on_success(&mut cmd);
    let coordinates: Vec<String> = got
        .lines()
        .map(|line| {
            let feature: serde_json::Value = serde_json::from_str(line).unwrap();
            round_numbers(&feature["geometry"]["coordinates"].to_string(), 2)
        })
        .collect();
    assert_eq!(
        coordinates,
        vec![
            "[316175.00,4904508.43,1916.60]",
            "[398782.59,4834776.50,2.50]"
        ]
    );
}

#[test]
fn geoconvert_geojson_z_to_csv() {
    let wrk = Workdir::new("geoconvert_geojson_z_to_csv");
    wrk.create_from_string(
        "data.geojson",
        r#"{"type":"FeatureCollection","features":[
{"type":"Feature","properties":{"name":"A"},"geometry":{"type":"LineString","coordinates":[[1,2,3],[4,5,6]]}},
{"type":"Feature","properties":{"name":"B"},"geometry":{"type":"Point","coordinates":[7,8]}}]}"#,
    );
    let mut cmd = wrk.command("geoconvert");
    cmd.args(["data.geojson", "geojson", "csv"]);
    let got: String = wrk.stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        "geometry,name\n\"LINESTRING Z (1 2 3,4 5 6)\",A\nPOINT(7 8),B"
    );
}

#[test]
fn geoconvert_mixed_z_falls_back_to_2d_wkt() {
    // WKT can't mix 2D and 3D coordinates in one geometry, so a feature that
    // does is written 2D - and qsv must be able to read it back.
    let wrk = Workdir::new("geoconvert_mixed_z_falls_back_to_2d_wkt");
    wrk.create_from_string(
        "data.geojson",
        r#"{"type":"FeatureCollection","features":[
{"type":"Feature","properties":{"n":"mixed"},"geometry":{"type":"GeometryCollection","geometries":[{"type":"Point","coordinates":[1,2,3]},{"type":"Point","coordinates":[4,5]}]}},
{"type":"Feature","properties":{"n":"line"},"geometry":{"type":"LineString","coordinates":[[1,2,3],[4,5]]}},
{"type":"Feature","properties":{"n":"3d"},"geometry":{"type":"LineString","coordinates":[[1,2,3],[4,5,6]]}}]}"#,
    );
    let mut cmd = wrk.command("geoconvert");
    cmd.args(["data.geojson", "geojson", "csv", "-o", "out.csv"]);
    wrk.assert_success(&mut cmd);
    let expected = vec![
        svec!["GEOMETRYCOLLECTION(POINT(1 2),POINT(4 5))", "mixed"],
        svec!["LINESTRING(1 2,4 5)", "line"],
        svec!["LINESTRING Z (1 2 3,4 5 6)", "3d"],
    ];
    assert_eq!(wrk.read_csv("out.csv"), expected);

    let mut cmd = wrk.command("geoconvert");
    cmd.args(["out.csv", "csv", "csv", "-g", "geometry"]);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(got[1..], expected);
}

#[test]
fn geoconvert_shp_non_finite_z() {
    // PointZ: "nanz" (1, 2, NaN), "z" (3, 4, 5), "nanx" (NaN, 6, 7).
    // A NaN Z is no elevation, and the Z tag must not mangle a NaN ordinate.
    let wrk = Workdir::new("geoconvert_shp_non_finite_z");
    let shp = load_shapefile(&wrk, "geoconvert_points_z_nan");

    let mut cmd = wrk.command("geoconvert");
    cmd.arg(&shp).args(["shp", "csv"]);
    let got: String = wrk.stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        "geometry,name\nPOINT(1 2),nanz\nPOINT Z (3 4 5),z\nPOINT Z (NaN 6 7),nanx"
    );

    let mut cmd = wrk.command("geoconvert");
    cmd.arg(&shp).args(["shp", "geojsonl"]);
    let got: String = wrk.stdout_on_success(&mut cmd);
    let first: serde_json::Value = serde_json::from_str(got.lines().next().unwrap()).unwrap();
    assert_eq!(first["geometry"]["coordinates"].to_string(), "[1,2]");
}

#[test]
fn geoconvert_reproject_keeps_z_across_datums() {
    // WGS-84 -> British National Grid (OSGB36) is a datum shift. PROJ leaves Z
    // at 100; proj4rs would make it 52.22, the height above OSGB36's ellipsoid.
    let wrk = Workdir::new("geoconvert_reproject_keeps_z_across_datums");
    elevation_csv(&wrk);
    let mut cmd = wrk.command("geoconvert");
    cmd.args([
        "data.csv", "csv", "csv", "-y", "lat", "-x", "lon", "-z", "elev",
    ])
    .args(["--to-crs", "EPSG:27700"]);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        round_numbers(&got[1][0], 2),
        "POINT Z (468748.56 233978.34 100.00)"
    );
}

#[test]
fn geoconvert_reproject_geocentric_transforms_z() {
    // A geocentric CRS (EPSG:4978) does transform Z, and gives a 2D point one
    // (from a height of 0). PROJ gives (3934422.7099, -68675.6039, 5002882.1466)
    // and (1334741.3418, -4654796.2343, 4137222.7169).
    let wrk = Workdir::new("geoconvert_reproject_geocentric_transforms_z");
    elevation_csv(&wrk);
    let mut cmd = wrk.command("geoconvert");
    cmd.args([
        "data.csv", "csv", "csv", "-y", "lat", "-x", "lon", "-z", "elev",
    ])
    .args(["--to-crs", "EPSG:4978"]);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    let got: Vec<String> = got[1..]
        .iter()
        .map(|row| round_numbers(&row[0], 2))
        .collect();
    assert_eq!(
        got,
        vec![
            "POINT Z (3934422.71 -68675.60 5002882.15)",
            "POINT Z (1334741.34 -4654796.23 4137222.72)",
        ]
    );
}

// geoconvert_points_poles: "south" (0,-90), "origin" (0,0), "north" (45,90), "east" (10,10)
const POLE_WARNING: &str = "Skipped 2 feature(s) with a vertex at a pole (latitude 90 or -90), \
                            which the target CRS (--to-crs) cannot represent.";

#[test]
fn geoconvert_shp_reproject_skips_pole_features() {
    // Web Mercator cannot represent either pole. The first feature is skipped,
    // so the GeoJSON must not start its features with a comma.
    let wrk = Workdir::new("geoconvert_shp_reproject_skips_pole_features");
    let shp = load_shapefile(&wrk, "geoconvert_points_poles");

    let mut cmd = wrk.command("geoconvert");
    cmd.arg(&shp)
        .args(["shp", "geojson", "--to-crs", "EPSG:3857"]);
    let output = wrk.output(&mut cmd);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let geojson: serde_json::Value = serde_json::from_str(&stdout).expect("valid GeoJSON");
    let features: Vec<(String, String)> = geojson["features"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["properties"]["name"].as_str().unwrap().to_string(),
                round_numbers(&f["geometry"]["coordinates"].to_string(), 2),
            )
        })
        .collect();
    assert_eq!(
        features,
        vec![
            ("origin".to_string(), "[0.00,0.00]".to_string()),
            ("east".to_string(), "[1113194.91,1118889.97]".to_string()),
        ]
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(POLE_WARNING), "got: {stderr}");
}

#[test]
fn geoconvert_shp_reproject_skips_only_unrepresentable_poles() {
    // Antarctic polar stereographic has the South Pole at its origin, but not
    // the North Pole; without --to-crs, nothing is reprojected or skipped.
    let wrk = Workdir::new("geoconvert_shp_reproject_skips_only_unrepresentable_poles");
    let shp = load_shapefile(&wrk, "geoconvert_points_poles");

    let mut cmd = wrk.command("geoconvert");
    cmd.arg(&shp).args(["shp", "csv", "--to-crs", "EPSG:3031"]);
    let output = wrk.output(&mut cmd);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let got: Vec<String> = stdout.lines().map(|line| round_numbers(line, 2)).collect();
    assert_eq!(
        got,
        vec![
            "geometry,name",
            "POINT(0.00 0.00),south",
            "POINT(0.00 12367396.22),origin",
            "POINT(2556407.53 14498107.53),east",
        ]
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Skipped 1 feature(s) with a vertex at a pole"),
        "got: {stderr}"
    );

    let mut cmd = wrk.command("geoconvert");
    cmd.arg(&shp).args(["shp", "csv"]);
    let output = wrk.output(&mut cmd);
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "geometry,name\nPOINT(0 -90),south\nPOINT(0 0),origin\nPOINT(45 90),north\nPOINT(10 \
         10),east\n"
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn geoconvert_geojson_reproject_skips_pole_features() {
    // A world dataset's Antarctica polygon reaches latitude -90.
    let wrk = Workdir::new("geoconvert_geojson_reproject_skips_pole_features");
    wrk.create_from_string(
        "data.geojson",
        r#"{"type":"FeatureCollection","features":[
{"type":"Feature","properties":{"name":"A"},"geometry":{"type":"Point","coordinates":[0,0]}},
{"type":"Feature","properties":{"name":"Antarctica"},"geometry":{"type":"Polygon","coordinates":[[[-180,-90],[180,-90],[180,-80],[-180,-80],[-180,-90]]]}},
{"type":"Feature","properties":{"name":"B"},"geometry":{"type":"Point","coordinates":[10,10]}}]}"#,
    );
    let mut cmd = wrk.command("geoconvert");
    cmd.args(["data.geojson", "geojson", "csv", "--to-crs", "EPSG:3857"]);
    let output = wrk.output(&mut cmd);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let got: Vec<String> = stdout.lines().map(|line| round_numbers(line, 2)).collect();
    assert_eq!(
        got,
        vec![
            "geometry,name",
            "POINT(0.00 0.00),A",
            "POINT(1113194.91 1118889.97),B"
        ]
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Skipped 1 feature(s) with a vertex at a pole"),
        "got: {stderr}"
    );
}

#[test]
fn geoconvert_geojson_reproject_non_pole_failure_still_fails() {
    // Only pole vertices are skipped; any other failure still stops the conversion.
    let wrk = Workdir::new("geoconvert_geojson_reproject_non_pole_failure_still_fails");
    wrk.create_from_string(
        "data.geojson",
        r#"{"type":"FeatureCollection","features":[
{"type":"Feature","properties":{"name":"A"},"geometry":{"type":"Point","coordinates":[0,-90]}},
{"type":"Feature","properties":{"name":"B"},"geometry":{"type":"Point","coordinates":[0,-91]}}]}"#,
    );
    let mut cmd = wrk.command("geoconvert");
    cmd.args(["data.geojson", "geojson", "csv", "--to-crs", "EPSG:3857"]);
    let stderr = wrk.stderr_on_error(&mut cmd);
    assert!(
        stderr.contains("Cannot reproject the coordinate (0, -91)"),
        "got: {stderr}"
    );
}

#[test]
fn geoconvert_geojson_reproject_failure_is_an_error() {
    let wrk = Workdir::new("geoconvert_geojson_reproject_failure_is_an_error");
    wrk.create_from_string(
        "data.geojson",
        r#"{"type":"FeatureCollection","features":[{"type":"Feature","properties":{"name":"A"},"geometry":{"type":"Point","coordinates":[-74,95]}}]}"#,
    );
    for output_format in ["csv", "geojsonl", "svg"] {
        let mut cmd = wrk.command("geoconvert");
        cmd.args([
            "data.geojson",
            "geojson",
            output_format,
            "--to-crs",
            "EPSG:3857",
        ]);
        let stderr = wrk.stderr_on_error(&mut cmd);
        assert!(
            stderr.contains("Cannot reproject the coordinate (-74, 95)"),
            "{output_format} got: {stderr}"
        );
    }
}

#[test]
fn geoconvert_csv_reproject_identity_keeps_coordinates() {
    // --to-crs EPSG:4326 on longitude/latitude input is a no-op transform
    let wrk = Workdir::new("geoconvert_csv_reproject_identity_keeps_coordinates");
    wrk.create(
        "data.csv",
        vec![
            svec!["name", "lat", "lon"],
            svec!["A", "10", "180"],
            svec!["B", "-10", "-180"],
        ],
    );
    let mut cmd = wrk.command("geoconvert");
    cmd.args([
        "data.csv",
        "csv",
        "csv",
        "-y",
        "lat",
        "-x",
        "lon",
        "--to-crs",
        "EPSG:4326",
    ]);
    let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
    assert_eq!(
        got,
        vec![
            svec!["geometry", "name"],
            svec!["POINT(180 10)", "A"],
            svec!["POINT(-180 -10)", "B"],
        ]
    );
}

#[test]
fn geoconvert_csv_reproject_antimeridian_and_poles() {
    // The round-trip check must not reject valid points whose longitude comes
    // back as its +/-180 twin, or is undefined (at a pole). Expected values are
    // PROJ's, rounded.
    let wrk = Workdir::new("geoconvert_csv_reproject_antimeridian_and_poles");
    for (crs, lon, lat, expected) in [
        ("EPSG:32601", "180", "10", "POINT(171071.26 1106908.85)"),
        ("EPSG:32601", "-180", "10", "POINT(171071.26 1106908.85)"),
        ("EPSG:3035", "-180", "-45", "POINT(13659732.80 11813070.50)"),
        ("EPSG:3031", "45", "-90", "POINT(0.00 0.00)"),
        ("EPSG:3413", "100", "90", "POINT(0.00 0.00)"),
    ] {
        wrk.create(
            "data.csv",
            vec![svec!["name", "lat", "lon"], svec!["A", lat, lon]],
        );
        let mut cmd = wrk.command("geoconvert");
        cmd.args([
            "data.csv", "csv", "csv", "-y", "lat", "-x", "lon", "--to-crs", crs,
        ]);
        let got: Vec<Vec<String>> = wrk.read_stdout_on_success(&mut cmd);
        assert_eq!(
            round_numbers(&got[1][0], 2).replace("-0.00", "0.00"),
            expected,
            "{crs} ({lon}, {lat})"
        );
    }
}
