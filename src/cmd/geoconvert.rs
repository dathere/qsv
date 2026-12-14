pub(crate) static USAGE: &str = r#"
Convert between various spatial formats and CSV/SVG including GeoJSON, SHP, and more.

For example to convert a GeoJSON file into CSV data:

  $ qsv geoconvert file.geojson geojson csv

To use stdin as input instead of a file path, use a dash "-":

  $ qsv prompt -m "Choose a GeoJSON file" -F geojson | qsv geoconvert - geojson csv

To convert a CSV file into GeoJSON data, specify the WKT geometry column with the --geometry flag:

  $ qsv geoconvert file.csv csv geojson --geometry geometry

Alternatively specify the latitude and longitude columns with the --latitude and --longitude flags:

  $ qsv geoconvert file.csv csv geojson --latitude lat --longitude lon

Convert latitude/longitude columns into a WKT geometry column, reading a TSV file:

  $ qsv geoconvert file.tsv csv csv --latitude lat --longitude lon

For CSV input, rows whose geometry cannot be used are skipped: an empty geometry, latitude
or longitude cell, WKT that does not parse, a latitude or longitude that is not a finite
number, a latitude outside -90..90 or longitude outside -180..180 (when the coordinates
are longitude/latitude - see REPROJECTION below), or a coordinate that cannot be reprojected.
A warning on stderr counts the skipped rows and gives the line of the first one. If EVERY row
is skipped, geoconvert fails instead, as the columns are then most likely wrong - swapped, or
holding projected coordinates such as State Plane feet without the --from-crs that names
their CRS. Latitude and longitude values may be padded with spaces.

Swapped latitude/longitude columns are only caught when the swapped values fall out of
range (e.g. US West Coast longitudes near -122). Where both values are within +/-90
(e.g. New York: 40.7, -74), swapped columns are NOT detected - check a few rows on a map.

A shapefile needs its .shp, .shx and .dbf files side by side. If its .prj file describes a
projected coordinate system (e.g. NY State Plane) and no CRS option is given, geoconvert
warns: the coordinates are output unchanged, so they are not the WGS-84 longitude/latitude
that GeoJSON requires. Add --to-crs EPSG:4326 to reproject them from the .prj's CRS.

ELEVATION

Z (elevation) values are kept: from 3D WKT (POINT Z (1 2 3)), 3D GeoJSON positions,
shapefiles with Z (PointZ, PolylineZ, ...) and CSV input's --elevation column. GeoJSON and
GeoJSONL output them as a third position value, and CSV output as 3D WKT (POINT Z (1 2 3)).
SVG output is 2D. M (measure) values are dropped. See REPROJECTION for how Z is reprojected.

REPROJECTION

The --from-crs and --to-crs options reproject coordinates from one coordinate reference
system (CRS) to another, for every input and output format. For example, to turn NY State
Plane Long Island (US feet) easting/northing columns into GeoJSON longitude/latitude:

  $ qsv geoconvert file.csv csv geojson -x easting -y northing --from-crs EPSG:2263

To output a shapefile's features in Web Mercator, reprojecting from its .prj's CRS:

  $ qsv geoconvert file.shp shp geojson --to-crs EPSG:3857

A CRS is an EPSG code (EPSG:2263), a PROJ string (+proj=utm +zone=18 +datum=WGS84), or
WKT such as the contents of a .prj file. Nearly 6,000 EPSG codes are built in; ones that
need datum-shift grid files (e.g. NAD27) are not supported. If the source CRS is not given
with --from-crs, it is the .prj's CRS for SHP input, and EPSG:4326
(WGS-84 longitude/latitude) for CSV and GeoJSON input. The target CRS defaults to EPSG:4326.
With a projected source CRS, the --longitude and --latitude columns hold eastings and
northings, in the CRS's units.

Reprojection is built in (proj4rs, a pure-Rust port of PROJ.4) and works offline. Within
a CRS's area of use it agrees with PROJ to within millimetres, but datum shifts use the
CRS's PROJ.4 parameters, not grid files, so a coordinate can differ by up to a few metres
from what PROJ computes with grids. A coordinate that cannot
be reprojected skips its row for CSV input, and fails the conversion for SHP and GeoJSON
input - except a vertex at a pole (latitude 90 or -90) that the target CRS cannot represent
(e.g. Antarctica in Web Mercator, EPSG:3857): its feature is skipped, with a warning.
GeoJSON output in a CRS other than EPSG:4326 does not follow RFC 7946, which requires
WGS-84 longitude/latitude.

Reprojection leaves Z values unchanged, as PROJ does for a horizontal CRS - including
across datums, and with a CRS in feet: a Z value is not a horizontal coordinate. Only a
geocentric CRS (e.g. EPSG:4978) transforms it, taking a missing Z as 0. So a height above
sea level stays one; to convert between vertical datums, use a tool with geoid grids.

Coordinates are converted as 64-bit floating point numbers, which hold 15-17 significant
digits in all (whole and decimal digits together). A coordinate written with more digits
than that is output shortened, and its last digit may change: 40.123456789012345 becomes
40.123456789012344, and the longitude -122.123456789012345 becomes -122.12345678901235.
The difference is far below what GPS can measure; 7 decimal places is already about 1 cm.

See also https://github.com/dathere/qsv/wiki/Geospatial#geoconvert

Usage:
    qsv geoconvert [options] (<input>) (<input-format>) (<output-format>)
    qsv geoconvert --help

geoconvert REQUIRED arguments:
    <input>           The spatial file to convert. To use stdin instead, use a dash "-".
                      Note: SHP input must be a path to a .shp file and cannot use stdin.
    <input-format>    Valid values are "geojson", "shp", and "csv"
    <output-format>   Valid values are:
                      - For GeoJSON input: "csv", "svg", and "geojsonl"
                      - For SHP input: "csv", "geojson", "geojsonl", and "svg"
                      - For CSV input: "geojson", "geojsonl", "svg", and "csv"
                        (CSV output has the geometry as a WKT column)

geoconvert options:
                                 REQUIRED FOR CSV INPUT
    -g, --geometry <geometry>    The name of the column that has WKT geometry.
                                 Alternative to --latitude and --longitude.
    -y, --latitude <col>         The name of the column with latitude values
                                 (northing, with a projected source CRS).
    -x, --longitude <col>        The name of the column with longitude values
                                 (easting, with a projected source CRS).
    -z, --elevation <col>        The name of the column with elevation (Z) values.
                                 Optional, with --latitude and --longitude. A row
                                 with an empty elevation gets a 2D point.

                                 REPROJECTION
    --from-crs <crs>             The CRS of the input coordinates: EPSG:<code>, a PROJ
                                 string or WKT. See REPROJECTION above for defaults.
    --to-crs <crs>               The CRS to output coordinates in: EPSG:<code>, a PROJ
                                 string or WKT. (default: EPSG:4326)

    -l, --max-length <length>    The maximum column length in bytes when the output format
                                 is CSV. Oftentimes, the geometry column is too long to fit
                                 in a CSV file, causing other tools like Python & PostgreSQL
                                 to fail. If a column is too long, it will be truncated to
                                 the specified length and an ellipsis ("...") will be
                                 appended, so a truncated value is up to 3 bytes longer.

Common options:
    -h, --help                   Display this message
    -o, --output <file>          Write output to <file> instead of stdout.
    -d, --delimiter <arg>        The field delimiter for reading CSV input.
                                 Must be a single character. (default: ,)
"#;

use std::{
    cell::RefCell,
    collections::BTreeSet,
    fs::{self, File},
    io::{self, BufRead, BufReader, BufWriter, Read, Seek, Write},
    path::Path,
    rc::Rc,
};

use csv::{Reader, StringRecord, Writer};
use geozero::{
    ColumnValue, CoordDimensions, FeatureProcessor, GeomProcessor, GeozeroDatasource,
    ProcessorSink, PropertyProcessor,
    geojson::{GeoJsonLineWriter, GeoJsonWriter},
    svg::SvgWriter,
};
use serde::Deserialize;
use tempfile::NamedTempFile;

use crate::{
    CliError, CliResult,
    config::{Config, Delimiter},
    util,
};

/// Truncate a string at the nearest char boundary <= `max_len` bytes,
/// then append an ellipsis. Avoids panicking on multi-byte UTF-8.
///
/// Precondition: `max_len > 0`. Callers in this module only invoke this when
/// `value.len() > max_len`, so a zero `max_len` is meaningless here. We
/// debug-assert it to catch any future misuse during development.
fn truncate_with_ellipsis(value: &str, max_len: usize) -> String {
    debug_assert!(max_len > 0, "truncate_with_ellipsis requires max_len > 0");
    let mut boundary = max_len;
    while boundary > 0 && !value.is_char_boundary(boundary) {
        boundary -= 1;
    }
    format!("{}...", &value[..boundary])
}

/// Helper function to handle CSV output with `max_length` truncation.
/// Buffers geozero's CSV output to a tempfile, then re-emits truncated rows.
/// The tempfile is cleaned up automatically on both success and error paths.
fn process_csv_with_max_length<F>(
    wtr: &mut Box<dyn Write>,
    max_len: usize,
    process_fn: F,
) -> CliResult<()>
where
    F: FnOnce(&mut Box<dyn Write>) -> CliResult<()>,
{
    let temp_file = NamedTempFile::new()?;

    // Write the CSV output to the temporary file. We flush explicitly so a
    // failed flush surfaces as an error here instead of being swallowed by
    // BufWriter's Drop, which would let the reader below silently see a
    // truncated file.
    {
        let temp_writer = BufWriter::new(temp_file.reopen()?);
        let mut temp_box: Box<dyn Write> = Box::new(temp_writer);
        process_fn(&mut temp_box)?;
        temp_box.flush()?;
    }

    // Read the temporary file and truncate columns that exceed the max length
    let mut rdr = Reader::from_path(temp_file.path())?;
    let headers = rdr.headers()?.clone();

    // Create a new CSV writer for the final output
    let mut csv_writer = Writer::from_writer(wtr);
    csv_writer.write_record(&headers)?;

    // Process each record and truncate columns that exceed the max length
    for result in rdr.records() {
        let record = result?;
        let mut truncated_record = Vec::with_capacity(record.len());

        for value in &record {
            if value.len() > max_len {
                truncated_record.push(truncate_with_ellipsis(value, max_len));
            } else {
                truncated_record.push(value.to_string());
            }
        }

        csv_writer.write_record(&truncated_record)?;
    }

    // Flush explicitly so any buffered CSV write errors are surfaced here
    // instead of being silently dropped when callers early-return before
    // the module-level wtr.flush() at the end of run().
    csv_writer.flush()?;

    // temp_file is dropped here, removing the underlying file.
    Ok(())
}

/// Supported input formats for spatial data conversion
#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum InputFormat {
    Geojson,
    Shp,
    Csv,
}

/// Supported output formats for spatial data conversion
#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum OutputFormat {
    Csv,
    Svg,
    Geojson,
    Geojsonl,
}

#[derive(Deserialize)]
struct Args {
    arg_input:         Option<String>,
    arg_input_format:  InputFormat,
    arg_output_format: OutputFormat,
    flag_latitude:     Option<String>,
    flag_longitude:    Option<String>,
    flag_elevation:    Option<String>,
    flag_from_crs:     Option<String>,
    flag_to_crs:       Option<String>,
    flag_geometry:     Option<String>,
    flag_output:       Option<String>,
    flag_max_length:   Option<usize>,
    flag_delimiter:    Option<Delimiter>,
}

impl From<geozero::error::GeozeroError> for CliError {
    fn from(err: geozero::error::GeozeroError) -> CliError {
        match err {
            geozero::error::GeozeroError::GeometryFormat => {
                CliError::IncorrectUsage("Invalid geometry format".to_string())
            },
            geozero::error::GeozeroError::Dataset(msg) => {
                CliError::Other(format!("Dataset error: {msg}"))
            },
            _ => CliError::Other(format!("Geozero error: {err:?}")),
        }
    }
}

impl From<geozero::shp::Error> for CliError {
    fn from(err: geozero::shp::Error) -> CliError {
        CliError::Other(format!("Geozero Shapefile error: {err:?}"))
    }
}

/// Validates that the input file exists and is readable
fn validate_input_file(path: &str) -> CliResult<()> {
    if !Path::new(path).exists() {
        return fail_clierror!("Input file '{}' does not exist", path);
    }
    Ok(())
}

/// Open a buffered input reader from a file path, "-", or stdin (None).
fn open_input_reader(input: Option<&str>) -> CliResult<Box<dyn BufRead>> {
    Ok(match input {
        Some("-") | None => Box::new(io::stdin().lock()),
        Some(path) => {
            validate_input_file(path)?;
            Box::new(BufReader::new(File::open(path)?))
        },
    })
}

/// Create the output writer. Callers validate their input first, so a failed
/// conversion setup does not leave an empty or partial output file behind.
fn create_writer(output: Option<&str>) -> CliResult<Box<dyn Write>> {
    Ok(match output {
        Some(path) => Box::new(BufWriter::new(File::create(path)?)),
        None => Box::new(BufWriter::new(io::stdout().lock())),
    })
}

/// Where a CSV row's geometry comes from.
enum GeomSource {
    Wkt(usize),
    LatLon {
        lat:       usize,
        lon:       usize,
        elevation: Option<usize>,
    },
}

impl GeomSource {
    const fn is_geometry_column(&self, idx: usize) -> bool {
        match *self {
            GeomSource::Wkt(geom) => idx == geom,
            GeomSource::LatLon {
                lat,
                lon,
                elevation,
            } => idx == lat || idx == lon || matches!(elevation, Some(z) if z == idx),
        }
    }
}

/// A CSV row's usable geometry.
enum RowGeometry<'a> {
    /// (longitude, latitude, elevation)
    Point(f64, f64, Option<f64>),
    Wkt(&'a str),
}

/// Why a CSV row was skipped.
enum SkipReason {
    Empty,
    Invalid,
    OutOfRange,
    Reprojection,
}

/// Decide whether a CSV row has usable geometry. WKT is first parsed into a
/// no-op processor (through the reprojection, if any), so a malformed or
/// unreprojectable cell is skipped before anything is written for its row,
/// instead of failing after half a feature has been emitted. The returned
/// geometry is still in the source CRS: the output's `Reproject` converts it.
fn row_geometry<'a>(
    record: &'a StringRecord,
    source: &GeomSource,
    transformer: Option<&Transformer>,
) -> Result<RowGeometry<'a>, SkipReason> {
    match *source {
        GeomSource::Wkt(idx) => {
            let wkt = record.get(idx).unwrap_or_default().trim();
            if wkt.is_empty() {
                return Err(SkipReason::Empty);
            }
            let mut bytes = wkt.as_bytes();
            let mut sink = ProcessorSink;
            let mut check = Reproject::new(&mut sink, transformer, &NO_SKIP);
            if geozero::wkt::read_wkt(&mut bytes, &mut check).is_err() {
                return Err(check.failure.map_or(SkipReason::Invalid, |f| f.kind.into()));
            }
            Ok(RowGeometry::Wkt(wkt))
        },
        GeomSource::LatLon {
            lat,
            lon,
            elevation,
        } => {
            let lat_str = record.get(lat).unwrap_or_default().trim();
            let lon_str = record.get(lon).unwrap_or_default().trim();
            if lat_str.is_empty() || lon_str.is_empty() {
                return Err(SkipReason::Empty);
            }
            let (Ok(y), Ok(x)) = (lat_str.parse::<f64>(), lon_str.parse::<f64>()) else {
                return Err(SkipReason::Invalid);
            };
            // "NaN" and "inf" parse, but are not coordinates (serde_json would
            // even serialize them as null).
            if !y.is_finite() || !x.is_finite() {
                return Err(SkipReason::Invalid);
            }
            // An empty elevation cell gives a 2D point.
            let z = match elevation.map(|idx| record.get(idx).unwrap_or_default().trim()) {
                None | Some("") => None,
                Some(z) => match z.parse::<f64>() {
                    Ok(z) if z.is_finite() => Some(z),
                    _ => return Err(SkipReason::Invalid),
                },
            };
            match transformer {
                Some(transformer) => {
                    transformer.convert(x, y, z).map_err(SkipReason::from)?;
                },
                None if y.abs() > 90.0 || x.abs() > 180.0 => {
                    return Err(SkipReason::OutOfRange);
                },
                None => {},
            }
            Ok(RowGeometry::Point(x, y, z))
        },
    }
}

/// Counts of CSV rows written and skipped.
#[derive(Default)]
struct SkipStats {
    rows:               u64,
    written:            u64,
    empty:              u64,
    invalid:            u64,
    out_of_range:       u64,
    reprojection:       u64,
    first_skipped_line: Option<u64>,
}

impl SkipStats {
    fn skip(&mut self, reason: &SkipReason, line: u64) {
        match reason {
            SkipReason::Empty => self.empty += 1,
            SkipReason::Invalid => self.invalid += 1,
            SkipReason::OutOfRange => self.out_of_range += 1,
            SkipReason::Reprojection => self.reprojection += 1,
        }
        self.first_skipped_line.get_or_insert(line);
    }

    /// Warn about skipped rows. Fails if every row was skipped, as the geometry
    /// columns are then almost certainly wrong.
    fn report(&self, source: &GeomSource) -> CliResult<()> {
        let skipped = self.empty + self.invalid + self.out_of_range + self.reprojection;
        if skipped == 0 {
            return Ok(());
        }
        let latlon = matches!(source, GeomSource::LatLon { .. });
        let mut reasons = Vec::with_capacity(4);
        if self.empty > 0 {
            reasons.push(format!("{} empty", self.empty));
        }
        if self.invalid > 0 {
            let what = if latlon { "coordinates" } else { "WKT" };
            reasons.push(format!("{} invalid {what}", self.invalid));
        }
        if self.out_of_range > 0 {
            reasons.push(format!("{} out of range", self.out_of_range));
        }
        if self.reprojection > 0 {
            reasons.push(format!("{} not reprojectable", self.reprojection));
        }
        let reasons = reasons.join(", ");
        let first = self.first_skipped_line.unwrap_or_default();

        if self.written == 0 {
            let hint = if latlon && self.out_of_range > 0 {
                " Are --latitude and --longitude swapped, or do they hold projected coordinates \
                 (e.g. State Plane)? Name a projected CRS with --from-crs."
            } else if self.reprojection > 0 {
                " Is --from-crs the CRS the coordinates are in?"
            } else {
                ""
            };
            return fail_clierror!(
                "All {} rows were skipped for unusable geometry ({reasons}; first at line \
                 {first}).{hint}",
                self.rows
            );
        }

        let hint = if latlon && self.out_of_range * 2 > self.rows {
            " Are --latitude and --longitude swapped?"
        } else {
            ""
        };
        wwarn!(
            "Skipped {skipped} of {} rows with unusable geometry ({reasons}; first at line \
             {first}).{hint}",
            self.rows
        );
        Ok(())
    }
}

/// An opened CSV input, with its geometry columns resolved.
struct CsvInput {
    rdr:     csv::Reader<Box<dyn io::Read + Send>>,
    headers: StringRecord,
    source:  GeomSource,
}

/// Open the CSV input and resolve its geometry columns. This runs before the
/// output is created, so a misnamed column fails without leaving partial
/// output behind.
fn open_csv_input(args: &Args) -> CliResult<CsvInput> {
    if args.flag_geometry.is_some()
        && (args.flag_latitude.is_some() || args.flag_longitude.is_some())
    {
        return fail_clierror!("Cannot use --geometry flag with --latitude or --longitude.");
    }
    if args.flag_geometry.is_none() && args.flag_latitude.is_some() != args.flag_longitude.is_some()
    {
        return fail_clierror!("--latitude and --longitude must be used together.");
    }
    if args.flag_elevation.is_some() && args.flag_latitude.is_none() {
        return fail_incorrectusage_clierror!(
            "--elevation must be used with --latitude and --longitude."
        );
    }
    if args.flag_geometry.is_none() && args.flag_latitude.is_none() {
        return fail_clierror!(
            "Please specify a geometry column with the --geometry option or longitude/latitude \
             with the --latitude and --longitude options."
        );
    }

    if let Some(path) = args.arg_input.as_deref()
        && path != "-"
    {
        validate_input_file(path)?;
    }
    let mut rdr = Config::new(args.arg_input.as_ref())
        .delimiter(args.flag_delimiter)
        .no_headers(false)
        .reader()?;
    let headers = rdr.headers()?.clone();

    let column = |name: &str, kind: &str| -> CliResult<usize> {
        headers
            .iter()
            .position(|h| h == name)
            .ok_or_else(|| CliError::IncorrectUsage(format!("{kind} column '{name}' not found")))
    };
    let source = match (
        &args.flag_geometry,
        &args.flag_latitude,
        &args.flag_longitude,
    ) {
        (Some(geometry), ..) => GeomSource::Wkt(column(geometry, "Geometry")?),
        (None, Some(lat), Some(lon)) => GeomSource::LatLon {
            lat:       column(lat, "Latitude")?,
            lon:       column(lon, "Longitude")?,
            elevation: args
                .flag_elevation
                .as_deref()
                .map(|elevation| column(elevation, "Elevation"))
                .transpose()?,
        },
        _ => unreachable!("geometry flag combinations are validated above"),
    };

    Ok(CsvInput {
        rdr,
        headers,
        source,
    })
}

/// Stream CSV rows into a geozero feature processor (one of the output
/// writers), skipping rows without usable geometry. Feature indexes count
/// written features, not input rows: `GeoJsonWriter` writes the separating
/// comma for any index > 0, so a skipped first row must not leave a gap.
fn write_csv_features<P: FeatureProcessor>(
    input: &mut CsvInput,
    processor: &mut P,
    transformer: Option<&Transformer>,
    stats: &mut SkipStats,
) -> CliResult<()> {
    processor.dataset_begin(None)?;
    let mut record = StringRecord::new();
    while input.rdr.read_record(&mut record)? {
        stats.rows += 1;
        // the header is line 1
        let line = record
            .position()
            .map_or(stats.rows + 1, csv::Position::line);
        let geometry = match row_geometry(&record, &input.source, transformer) {
            Ok(geometry) => geometry,
            Err(reason) => {
                stats.skip(&reason, line);
                continue;
            },
        };

        let idx = stats.written;
        processor.feature_begin(idx)?;
        processor.properties_begin()?;
        let mut property_idx = 0;
        for (col_idx, (name, value)) in input.headers.iter().zip(record.iter()).enumerate() {
            if input.source.is_geometry_column(col_idx) {
                continue;
            }
            processor.property(property_idx, name, &ColumnValue::String(value))?;
            property_idx += 1;
        }
        processor.properties_end()?;

        processor.geometry_begin()?;
        match geometry {
            RowGeometry::Point(x, y, z) => {
                processor.point_begin(0)?;
                match z {
                    Some(z) => processor.coordinate(x, y, Some(z), None, None, None, 0)?,
                    None => processor.xy(x, y, 0)?,
                }
                processor.point_end(0)?;
            },
            RowGeometry::Wkt(wkt) => {
                let mut bytes = wkt.as_bytes();
                geozero::wkt::read_wkt(&mut bytes, processor)?;
            },
        }
        processor.geometry_end()?;
        processor.feature_end(idx)?;
        stats.written += 1;
    }
    processor.dataset_end()?;
    Ok(())
}

/// The name of the projected coordinate system a shapefile's .prj (WKT)
/// describes, or None if it is geographic (or unrecognized).
fn projected_crs_name(prj: &str) -> Option<&str> {
    let wkt = prj.trim_start();
    let head = wkt.get(..8).unwrap_or(wkt).to_ascii_uppercase();
    if !(head.starts_with("PROJCS[") || head.starts_with("PROJCRS[")) {
        return None;
    }
    Some(wkt.split('"').nth(1).unwrap_or("unknown"))
}

/// A --from-crs/--to-crs coordinate transform. Coordinates in a geographic
/// (longitude/latitude) CRS are in degrees; proj4rs works in radians.
struct Transformer {
    from: proj4rs::Proj,
    to:   proj4rs::Proj,
}

/// Why a coordinate could not be reprojected.
#[derive(Clone, Copy)]
enum TransformErrorKind {
    /// A longitude/latitude outside -180..180/-90..90, in a geographic source CRS.
    OutOfRange,
    Failed,
}

impl From<TransformErrorKind> for SkipReason {
    fn from(kind: TransformErrorKind) -> Self {
        match kind {
            TransformErrorKind::OutOfRange => SkipReason::OutOfRange,
            TransformErrorKind::Failed => SkipReason::Reprojection,
        }
    }
}

impl Transformer {
    /// Whether (x, y) is a longitude/latitude at a pole, where longitude is undefined.
    fn at_pole(&self, y: f64) -> bool {
        self.from.is_latlong() && (0.0..=1e-9).contains(&(90.0 - y.abs()))
    }

    /// Reproject (x, y) and elevation `z`. Like PROJ, a horizontal CRS leaves
    /// `z` unchanged, even across a datum shift (proj4rs would turn it into a
    /// height above the other datum's ellipsoid); only a geocentric CRS
    /// transforms it, and then a missing `z` is taken as 0.
    fn convert(
        &self,
        x: f64,
        y: f64,
        z: Option<f64>,
    ) -> Result<(f64, f64, Option<f64>), TransformErrorKind> {
        if !x.is_finite() || !y.is_finite() || z.is_some_and(|z| !z.is_finite()) {
            return Err(TransformErrorKind::Failed);
        }
        let geocentric = self.from.is_geocent() || self.to.is_geocent();
        let z_in = if geocentric { z.unwrap_or(0.0) } else { 0.0 };
        let from_latlong = self.from.is_latlong();
        let mut point = if from_latlong {
            // proj4rs silently wraps an out-of-range longitude instead of failing.
            if y.abs() > 90.0 || x.abs() > 180.0 {
                return Err(TransformErrorKind::OutOfRange);
            }
            (x.to_radians(), y.to_radians(), z_in)
        } else {
            (x, y, z_in)
        };
        proj4rs::transform::transform(&self.from, &self.to, &mut point)
            .map_err(|_| TransformErrorKind::Failed)?;
        let output = point;

        // A coordinate far outside its projection's domain can still "succeed":
        // 1e12 State Plane feet lands on the South Pole. Such a point does not
        // survive the inverse transform, while a real one comes back within
        // ~0.2mm (datum shifts included), so require it back to within ~1cm.
        proj4rs::transform::transform(&self.to, &self.from, &mut point)
            .map_err(|_| TransformErrorKind::Failed)?;
        let round_trips = if from_latlong {
            let (back_x, back_y) = (point.0.to_degrees(), point.1.to_degrees());
            // Longitudes are compared modulo 360 (180 can come back as -180),
            // and not at all at a pole, where longitude is undefined.
            let lon_diff = (back_x - x + 180.0).rem_euclid(360.0) - 180.0;
            (back_y - y).abs() <= 1e-7 && (self.at_pole(y) || lon_diff.abs() <= 1e-7)
        } else {
            (point.0 - x).abs() <= 1e-2 && (point.1 - y).abs() <= 1e-2
        };
        if !round_trips {
            return Err(TransformErrorKind::Failed);
        }

        let (x, y) = if self.to.is_latlong() {
            (output.0.to_degrees(), output.1.to_degrees())
        } else {
            (output.0, output.1)
        };
        let z = if geocentric { Some(output.2) } else { z };
        if !x.is_finite()
            || !y.is_finite()
            || z.is_some_and(|z| !z.is_finite())
            || (self.to.is_latlong() && (y.abs() > 90.0 || x.abs() > 180.0))
        {
            return Err(TransformErrorKind::Failed);
        }
        Ok((x, y, z))
    }
}

/// Parse a CRS given as EPSG:<code>, a PROJ string (+proj=...) or WKT.
fn parse_crs(spec: &str) -> Result<proj4rs::Proj, String> {
    let spec = spec.trim();
    if let Some(code) = spec
        .get(..5)
        .filter(|prefix| prefix.eq_ignore_ascii_case("EPSG:"))
        .map(|_| spec[5..].trim())
    {
        let unknown = || format!("EPSG:{code} is not a known coordinate reference system");
        let code = code
            .parse::<u32>()
            .map_err(|_| format!("'{code}' is not an EPSG code"))?;
        // the built-in EPSG definitions are keyed by u16
        let code = u16::try_from(code).map_err(|_| unknown())?;
        proj4rs::Proj::from_epsg_code(code).map_err(|e| match e {
            proj4rs::errors::Error::ProjectionNotFound => unknown(),
            proj4rs::errors::Error::NadGridNotAvailable => format!(
                "EPSG:{code} needs datum-shift grid files (e.g. NAD27), which are not supported"
            ),
            e => format!("EPSG:{code} is not supported: {e}"),
        })
    } else if spec.starts_with('+') {
        proj4rs::Proj::from_proj_string(spec).map_err(|e| format!("invalid PROJ string: {e}"))
    } else if spec.contains('[') {
        let projstring =
            proj4wkt::wkt_to_projstring(spec).map_err(|e| format!("unsupported WKT: {e}"))?;
        proj4rs::Proj::from_proj_string(&projstring)
            .map_err(|e| format!("unsupported WKT ({projstring}): {e}"))
    } else {
        Err(format!(
            "'{spec}' is not EPSG:<code>, a PROJ string (+proj=...) or WKT"
        ))
    }
}

/// The --from-crs/--to-crs transform, or None if neither option is given.
/// `prj` is a shapefile's .prj path: its CRS is the source when --from-crs is
/// not given. Without either, the source is EPSG:4326, as is the target
/// without --to-crs.
fn build_transformer(args: &Args, prj: Option<&Path>) -> CliResult<Option<Transformer>> {
    if args.flag_from_crs.is_none() && args.flag_to_crs.is_none() {
        return Ok(None);
    }
    let from = match (&args.flag_from_crs, prj) {
        (Some(spec), _) => {
            parse_crs(spec).map_err(|e| CliError::IncorrectUsage(format!("--from-crs: {e}")))?
        },
        (None, Some(prj)) if prj.is_file() => {
            parse_crs(&fs::read_to_string(prj)?).map_err(|e| {
                CliError::Other(format!(
                    "{}: {e}. Give the source CRS with --from-crs.",
                    prj.display()
                ))
            })?
        },
        (None, _) => parse_crs("EPSG:4326").map_err(CliError::Other)?,
    };
    let to = parse_crs(args.flag_to_crs.as_deref().unwrap_or("EPSG:4326"))
        .map_err(|e| CliError::IncorrectUsage(format!("--to-crs: {e}")))?;
    Ok(Some(Transformer { from, to }))
}

/// Whether an output writer writes the Z (elevation) of a coordinate it gets
/// through `GeomProcessor::coordinate`. `Reproject` asks readers for Z only
/// for one that does: the default `coordinate` discards the whole coordinate.
trait KeepsZ {
    const KEEPS_Z: bool;
}

impl<W: Write> KeepsZ for GeoJsonWriter<W> {
    const KEEPS_Z: bool = true;
}

impl<W: Write> KeepsZ for GeoJsonLineWriter<W> {
    const KEEPS_Z: bool = true;
}

impl<W: Write> KeepsZ for CsvWktWriter<W> {
    const KEEPS_Z: bool = true;
}

/// SVG is 2D.
impl<W: Write> KeepsZ for SvgWriter<W> {
    const KEEPS_Z: bool = false;
}

/// A `Write` into a buffer that its owner can also read.
#[derive(Clone, Default)]
struct SharedBuf(Rc<RefCell<Vec<u8>>>);

impl Write for SharedBuf {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// CSV output: a WKT `geometry` column, then the properties, as geozero's
/// `CsvWriter` writes them - except that a geometry with Z is ISO WKT,
/// `POINT Z (1 2 3)`. geozero writes `POINT(1 2 3)`, which its own WKT reader
/// (and so qsv's CSV input) rejects.
struct CsvWktWriter<W: Write> {
    csv:            csv::Writer<W>,
    headers:        Vec<String>,
    header_written: bool,
    properties:     Vec<String>,
    wkt:            geozero::wkt::WktWriter<SharedBuf>,
    wkt_out:        SharedBuf,
    has_z:          bool,
    /// The feature also has a coordinate without Z.
    has_2d:         bool,
}

impl<W: Write> CsvWktWriter<W> {
    fn new(out: W) -> Self {
        let wkt_out = SharedBuf::default();
        Self {
            csv: csv::Writer::from_writer(out),
            headers: vec!["geometry".to_string()],
            header_written: false,
            properties: Vec::new(),
            wkt: geozero::wkt::WktWriter::with_dims(wkt_out.clone(), CoordDimensions::xyz()),
            wkt_out,
            has_z: false,
            has_2d: false,
        }
    }

    /// 0 for a row's first geometry call, so it isn't prefixed with a comma.
    fn geometry_idx(&self, idx: usize) -> usize {
        if self.wkt_out.0.borrow().is_empty() {
            0
        } else {
            idx
        }
    }
}

fn csv_error(err: csv::Error) -> geozero::error::GeozeroError {
    geozero::error::GeozeroError::IoError(io::Error::other(err))
}

/// The geometry type keywords that `tag_wkt_z` tags.
const WKT_TYPES: [&[u8]; 15] = [
    b"POINT",
    b"LINESTRING",
    b"POLYGON",
    b"MULTIPOINT",
    b"MULTILINESTRING",
    b"MULTIPOLYGON",
    b"GEOMETRYCOLLECTION",
    b"CIRCULARSTRING",
    b"COMPOUNDCURVE",
    b"CURVEPOLYGON",
    b"MULTICURVE",
    b"MULTISURFACE",
    b"TRIANGLE",
    b"POLYHEDRALSURFACE",
    b"TIN",
];

/// Add ISO WKT's Z tag to every geometry type in `wkt`, as written by geozero's
/// `WktWriter`: `POINT(1 2 3)` becomes `POINT Z (1 2 3)`, and `POINT EMPTY`
/// `POINT Z EMPTY`. Only the geometry types are tagged, not `EMPTY` or a
/// coordinate's `NaN`/`inf`.
fn tag_wkt_z(wkt: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(wkt.len() + 8);
    let mut i = 0;
    while i < wkt.len() {
        let start = i;
        while i < wkt.len() && wkt[i].is_ascii_alphabetic() {
            i += 1;
        }
        if i == start {
            out.push(wkt[i]);
            i += 1;
            continue;
        }
        let word = &wkt[start..i];
        out.extend_from_slice(word);
        if WKT_TYPES.contains(&word) {
            out.extend_from_slice(b" Z");
            if wkt.get(i) == Some(&b'(') {
                out.push(b' ');
            }
        }
    }
    out
}

/// Drop the Z from every 3D coordinate in `wkt`, as written by geozero's
/// `WktWriter` (`x y z`, between `(`, `,` and `)`): `LINESTRING(1 2 3,4 5)`
/// becomes `LINESTRING(1 2,4 5)`.
fn strip_wkt_z(wkt: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(wkt.len());
    for part in wkt.split_inclusive(|b| matches!(b, b'(' | b')' | b',')) {
        let (body, delimiter) = match part.split_last() {
            Some((last, body)) if matches!(last, b'(' | b')' | b',') => {
                (body, std::slice::from_ref(last))
            },
            _ => (part, &[][..]),
        };
        let ordinates: Vec<&[u8]> = body.split(|&b| b == b' ').collect();
        let is_3d_coordinate = ordinates.len() == 3
            && ordinates.iter().all(|ordinate| {
                std::str::from_utf8(ordinate).is_ok_and(|o| o.parse::<f64>().is_ok())
            });
        if is_3d_coordinate {
            out.extend_from_slice(ordinates[0]);
            out.push(b' ');
            out.extend_from_slice(ordinates[1]);
        } else {
            out.extend_from_slice(body);
        }
        out.extend_from_slice(delimiter);
    }
    out
}

impl<W: Write> FeatureProcessor for CsvWktWriter<W> {
    fn feature_end(&mut self, _idx: u64) -> geozero::error::Result<()> {
        if !self.header_written {
            self.header_written = true;
            self.csv.write_record(&self.headers).map_err(csv_error)?;
        }
        let wkt = std::mem::take(&mut *self.wkt_out.0.borrow_mut());
        // WKT has no way to mix 2D and 3D coordinates (e.g. a GeoJSON LineString
        // [[1,2,3],[4,5]]), so such a feature is written 2D, as it was before Z
        // was kept.
        let geometry = match (self.has_z, self.has_2d) {
            (true, false) => tag_wkt_z(&wkt),
            (true, true) => strip_wkt_z(&wkt),
            (false, _) => wkt,
        };
        self.has_z = false;
        self.has_2d = false;
        self.csv.write_field(geometry).map_err(csv_error)?;
        for value in &self.properties {
            self.csv.write_field(value).map_err(csv_error)?;
        }
        self.csv.write_record(None::<&[u8]>).map_err(csv_error)?;
        self.properties.clear();
        Ok(())
    }
}

impl<W: Write> PropertyProcessor for CsvWktWriter<W> {
    fn property(
        &mut self,
        idx: usize,
        name: &str,
        value: &ColumnValue,
    ) -> geozero::error::Result<bool> {
        if !self.header_written {
            self.headers.push(name.to_string());
        } else if self.headers.get(idx + 1).map(String::as_str) != Some(name) {
            return Err(geozero::error::GeozeroError::Property(format!(
                "CSV features must all have the same columns: '{name}' is not column {}",
                idx + 2
            )));
        }
        self.properties.push(value.to_string());
        Ok(false)
    }
}

/// Forward `GeomProcessor` methods whose last argument is `idx` to `self.wkt`.
macro_rules! to_wkt {
    ($($method:ident($($arg:ident: $ty:ty),*);)*) => {
        $(
            fn $method(&mut self, $($arg: $ty,)* idx: usize) -> geozero::error::Result<()> {
                let idx = self.geometry_idx(idx);
                self.wkt.$method($($arg,)* idx)
            }
        )*
    };
}

impl<W: Write> GeomProcessor for CsvWktWriter<W> {
    to_wkt! {
        empty_point();
        point_begin();
        point_end();
        multipoint_begin(size: usize);
        multipoint_end();
        linestring_begin(tagged: bool, size: usize);
        linestring_end(tagged: bool);
        multilinestring_begin(size: usize);
        multilinestring_end();
        polygon_begin(tagged: bool, size: usize);
        polygon_end(tagged: bool);
        multipolygon_begin(size: usize);
        multipolygon_end();
        geometrycollection_begin(size: usize);
        geometrycollection_end();
        circularstring_begin(size: usize);
        circularstring_end();
        compoundcurve_begin(size: usize);
        compoundcurve_end();
        curvepolygon_begin(size: usize);
        curvepolygon_end();
        multicurve_begin(size: usize);
        multicurve_end();
        multisurface_begin(size: usize);
        multisurface_end();
        triangle_begin(tagged: bool, size: usize);
        triangle_end(tagged: bool);
        polyhedralsurface_begin(size: usize);
        polyhedralsurface_end();
        tin_begin(size: usize);
        tin_end();
    }

    fn dimensions(&self) -> CoordDimensions {
        CoordDimensions::xyz()
    }

    fn xy(&mut self, x: f64, y: f64, idx: usize) -> geozero::error::Result<()> {
        self.has_2d = true;
        self.wkt.xy(x, y, idx)
    }

    fn coordinate(
        &mut self,
        x: f64,
        y: f64,
        z: Option<f64>,
        _m: Option<f64>,
        _t: Option<f64>,
        _tm: Option<u64>,
        idx: usize,
    ) -> geozero::error::Result<()> {
        // Only Z is kept: the WKT reader passes M even when it isn't asked for,
        // and WktWriter would print an M with no Z as if it were Z.
        self.has_z |= z.is_some();
        self.has_2d |= z.is_none();
        self.wkt.coordinate(x, y, z, None, None, None, idx)
    }
}

/// Validating CSV WKT: Z takes part in a geocentric transform.
impl KeepsZ for ProcessorSink {
    const KEEPS_Z: bool = true;
}

/// For a `Reproject` that drops no features.
static NO_SKIP: BTreeSet<u64> = BTreeSet::new();

/// The first coordinate a `Reproject` could not reproject.
struct TransformFailure {
    kind: TransformErrorKind,
    x:    f64,
    y:    f64,
}

/// Sits in front of an output writer and reprojects every coordinate with
/// `transformer`; without one, it passes everything through unchanged. Some
/// readers (the shapefile reader) discard processor errors, so the first
/// failure is also kept, for `take_error`.
///
/// The features in `skip` (see `pole_features`) are dropped, and the rest
/// renumbered so the output stays contiguous.
struct Reproject<'a, P> {
    inner:       &'a mut P,
    transformer: Option<&'a Transformer>,
    skip:        &'a BTreeSet<u64>,
    skipping:    bool,
    skipped:     u64,
    /// How deeply nested the current geometry call is (see `geometry_idx`).
    depth:       usize,
    failure:     Option<TransformFailure>,
}

impl<'a, P> Reproject<'a, P> {
    const fn new(
        inner: &'a mut P,
        transformer: Option<&'a Transformer>,
        skip: &'a BTreeSet<u64>,
    ) -> Self {
        Self {
            inner,
            transformer,
            skip,
            skipping: false,
            skipped: 0,
            depth: 0,
            failure: None,
        }
    }

    fn convert(
        &mut self,
        x: f64,
        y: f64,
        z: Option<f64>,
    ) -> geozero::error::Result<(f64, f64, Option<f64>)> {
        let Some(transformer) = self.transformer else {
            return Ok((x, y, z));
        };
        transformer.convert(x, y, z).map_err(|kind| {
            self.failure.get_or_insert(TransformFailure { kind, x, y });
            geozero::error::GeozeroError::Geometry(format!("cannot reproject ({x}, {y})"))
        })
    }

    /// The index to give a geometry: 0 for a top-level one. geozero's GeoJSON
    /// reader passes a feature's index as its geometry's, and `GeoJsonLineWriter`
    /// then writes a separating comma before every feature's geometry but the
    /// first, breaking the JSON (#5201). A feature's top-level geometry is its
    /// only one, as other readers have it.
    const fn geometry_idx(&self, idx: usize) -> usize {
        if self.depth == 0 { 0 } else { idx }
    }

    fn take_error(&mut self) -> CliResult<()> {
        let Some(TransformFailure { kind, x, y }) = self.failure.take() else {
            return Ok(());
        };
        let why = match kind {
            TransformErrorKind::OutOfRange => {
                "it is not a longitude/latitude within -180..180/-90..90"
            },
            TransformErrorKind::Failed => "the transformation failed",
        };
        fail_clierror!(
            "Cannot reproject the coordinate ({x}, {y}): {why}. Is the source CRS (--from-crs) \
             the one the coordinates are in?"
        )
    }
}

/// Run `convert` with `writer` behind a `Reproject`. A reprojection failure is
/// reported in preference to the error it caused, or that the reader swallowed.
fn with_reprojection<P: FeatureProcessor + KeepsZ>(
    writer: &mut P,
    transformer: Option<&Transformer>,
    skip: &BTreeSet<u64>,
    convert: impl FnOnce(&mut Reproject<'_, P>) -> CliResult<()>,
) -> CliResult<()> {
    let mut reproject = Reproject::new(writer, transformer, skip);
    let result = convert(&mut reproject);
    reproject.take_error()?;
    result
}

/// Finds the features with a vertex at a pole that the target CRS cannot
/// represent (e.g. latitude -90 in Web Mercator), for `pole_features`.
struct PoleScan<'a> {
    transformer: &'a Transformer,
    feature:     Option<u64>,
    found:       BTreeSet<u64>,
}

impl PoleScan<'_> {
    fn check(&mut self, x: f64, y: f64) {
        if let Some(idx) = self.feature
            && self.transformer.at_pole(y)
            && self.transformer.convert(x, y, None).is_err()
        {
            self.found.insert(idx);
        }
    }
}

impl PropertyProcessor for PoleScan<'_> {
    fn property(&mut self, _: usize, _: &str, _: &ColumnValue) -> geozero::error::Result<bool> {
        Ok(false)
    }
}

impl FeatureProcessor for PoleScan<'_> {
    fn feature_begin(&mut self, idx: u64) -> geozero::error::Result<()> {
        self.feature = Some(idx);
        Ok(())
    }

    fn feature_end(&mut self, _idx: u64) -> geozero::error::Result<()> {
        self.feature = None;
        Ok(())
    }
}

impl GeomProcessor for PoleScan<'_> {
    fn xy(&mut self, x: f64, y: f64, _idx: usize) -> geozero::error::Result<()> {
        self.check(x, y);
        Ok(())
    }

    fn coordinate(
        &mut self,
        x: f64,
        y: f64,
        _z: Option<f64>,
        _m: Option<f64>,
        _t: Option<f64>,
        _tm: Option<u64>,
        _idx: usize,
    ) -> geozero::error::Result<()> {
        self.check(x, y);
        Ok(())
    }
}

/// The indexes of the features `Reproject` should drop rather than fail on:
/// those with a vertex at a pole that the target CRS cannot represent, such as
/// a world dataset's Antarctica (latitude -90) in Web Mercator. `scan` runs a
/// reader over the input. Only a geographic-to-projected transform has them.
fn pole_features(
    transformer: Option<&Transformer>,
    scan: impl FnOnce(&mut PoleScan<'_>) -> CliResult<()>,
) -> CliResult<BTreeSet<u64>> {
    let Some(transformer) = transformer.filter(|t| t.from.is_latlong() && !t.to.is_latlong())
    else {
        return Ok(BTreeSet::new());
    };
    let mut pole_scan = PoleScan {
        transformer,
        feature: None,
        found: BTreeSet::new(),
    };
    scan(&mut pole_scan)?;
    Ok(pole_scan.found)
}

fn warn_skipped_pole_features(skip: &BTreeSet<u64>) {
    if !skip.is_empty() {
        wwarn!(
            "Skipped {} feature(s) with a vertex at a pole (latitude 90 or -90), which the target \
             CRS (--to-crs) cannot represent.",
            skip.len()
        );
    }
}

/// Forward a geometry's `*_begin` methods (whose last argument is `idx`) to
/// `self.inner`, one level deeper.
macro_rules! forward_begin {
    ($($method:ident($($arg:ident: $ty:ty),*);)*) => {
        $(
            fn $method(&mut self, $($arg: $ty,)* idx: usize) -> geozero::error::Result<()> {
                if self.skipping {
                    return Ok(());
                }
                let idx = self.geometry_idx(idx);
                self.depth += 1;
                self.inner.$method($($arg,)* idx)
            }
        )*
    };
}

/// Forward a geometry's `*_end` methods (whose last argument is `idx`) to
/// `self.inner`, one level up.
macro_rules! forward_end {
    ($($method:ident($($arg:ident: $ty:ty),*);)*) => {
        $(
            fn $method(&mut self, $($arg: $ty,)* idx: usize) -> geozero::error::Result<()> {
                if self.skipping {
                    return Ok(());
                }
                self.depth = self.depth.saturating_sub(1);
                let idx = self.geometry_idx(idx);
                self.inner.$method($($arg,)* idx)
            }
        )*
    };
}

/// Forward `GeomProcessor`/`FeatureProcessor` methods to `self.inner`.
macro_rules! forward {
    ($($method:ident($($arg:ident: $ty:ty),*);)*) => {
        $(
            fn $method(&mut self, $($arg: $ty),*) -> geozero::error::Result<()> {
                if self.skipping {
                    return Ok(());
                }
                self.inner.$method($($arg),*)
            }
        )*
    };
}

impl<P: FeatureProcessor + KeepsZ> PropertyProcessor for Reproject<'_, P> {
    fn property(
        &mut self,
        idx: usize,
        name: &str,
        value: &ColumnValue,
    ) -> geozero::error::Result<bool> {
        if self.skipping {
            return Ok(false);
        }
        self.inner.property(idx, name, value)
    }
}

impl<P: FeatureProcessor + KeepsZ> FeatureProcessor for Reproject<'_, P> {
    forward! {
        dataset_begin(name: Option<&str>);
        dataset_end();
        properties_begin();
        properties_end();
        geometry_begin();
        geometry_end();
    }

    fn feature_begin(&mut self, idx: u64) -> geozero::error::Result<()> {
        if self.skip.contains(&idx) {
            self.skipping = true;
            return Ok(());
        }
        // GeoJsonWriter writes a separating comma before every feature but idx 0.
        self.inner.feature_begin(idx - self.skipped)
    }

    fn feature_end(&mut self, idx: u64) -> geozero::error::Result<()> {
        if self.skipping {
            self.skipping = false;
            self.skipped += 1;
            return Ok(());
        }
        self.inner.feature_end(idx - self.skipped)
    }
}

impl<P: FeatureProcessor + KeepsZ> GeomProcessor for Reproject<'_, P> {
    forward_begin! {
        point_begin();
        multipoint_begin(size: usize);
        linestring_begin(tagged: bool, size: usize);
        multilinestring_begin(size: usize);
        polygon_begin(tagged: bool, size: usize);
        multipolygon_begin(size: usize);
        geometrycollection_begin(size: usize);
        circularstring_begin(size: usize);
        compoundcurve_begin(size: usize);
        curvepolygon_begin(size: usize);
        multicurve_begin(size: usize);
        multisurface_begin(size: usize);
        triangle_begin(tagged: bool, size: usize);
        polyhedralsurface_begin(size: usize);
        tin_begin(size: usize);
    }

    forward_end! {
        point_end();
        multipoint_end();
        linestring_end(tagged: bool);
        multilinestring_end();
        polygon_end(tagged: bool);
        multipolygon_end();
        geometrycollection_end();
        circularstring_end();
        compoundcurve_end();
        curvepolygon_end();
        multicurve_end();
        multisurface_end();
        triangle_end(tagged: bool);
        polyhedralsurface_end();
        tin_end();
    }

    fn empty_point(&mut self, idx: usize) -> geozero::error::Result<()> {
        if self.skipping {
            return Ok(());
        }
        let idx = self.geometry_idx(idx);
        self.inner.empty_point(idx)
    }

    // Readers send Z only when asked for it (see `KeepsZ`).
    fn dimensions(&self) -> CoordDimensions {
        if P::KEEPS_Z {
            CoordDimensions::xyz()
        } else {
            self.inner.dimensions()
        }
    }

    fn multi_dim(&self) -> bool {
        P::KEEPS_Z || self.inner.multi_dim()
    }

    fn srid(&mut self, srid: Option<i32>) -> geozero::error::Result<()> {
        if self.skipping {
            return Ok(());
        }
        // A reprojected geometry is no longer in its input SRID.
        self.inner.srid(if self.transformer.is_some() {
            None
        } else {
            srid
        })
    }

    fn xy(&mut self, x: f64, y: f64, idx: usize) -> geozero::error::Result<()> {
        if self.skipping {
            return Ok(());
        }
        match self.convert(x, y, None)? {
            // a geocentric target gives a 2D input a Z
            (x, y, Some(z)) if P::KEEPS_Z => {
                self.inner.coordinate(x, y, Some(z), None, None, None, idx)
            },
            (x, y, _) => self.inner.xy(x, y, idx),
        }
    }

    fn coordinate(
        &mut self,
        x: f64,
        y: f64,
        z: Option<f64>,
        m: Option<f64>,
        t: Option<f64>,
        tm: Option<u64>,
        idx: usize,
    ) -> geozero::error::Result<()> {
        if self.skipping {
            return Ok(());
        }
        // A NaN or infinite Z (a shapefile can hold one) is no elevation, and
        // would be invalid JSON in GeoJSON output.
        let (x, y, z) = self.convert(x, y, z.filter(|z| z.is_finite()))?;
        if P::KEEPS_Z {
            self.inner.coordinate(x, y, z, m, t, tm, idx)
        } else {
            // e.g. a CSV --elevation point: SvgWriter's `coordinate` would drop it
            self.inner.xy(x, y, idx)
        }
    }
}

/// An owned copy of a geozero property value, so a feature's properties can be
/// buffered and re-emitted in a fixed order.
enum OwnedValue {
    Byte(i8),
    UByte(u8),
    Bool(bool),
    Short(i16),
    UShort(u16),
    Int(i32),
    UInt(u32),
    Long(i64),
    ULong(u64),
    Float(f32),
    Double(f64),
    String(String),
    Json(String),
    DateTime(String),
    Binary(Vec<u8>),
}

impl From<&ColumnValue<'_>> for OwnedValue {
    fn from(value: &ColumnValue<'_>) -> Self {
        match *value {
            ColumnValue::Byte(v) => Self::Byte(v),
            ColumnValue::UByte(v) => Self::UByte(v),
            ColumnValue::Bool(v) => Self::Bool(v),
            ColumnValue::Short(v) => Self::Short(v),
            ColumnValue::UShort(v) => Self::UShort(v),
            ColumnValue::Int(v) => Self::Int(v),
            ColumnValue::UInt(v) => Self::UInt(v),
            ColumnValue::Long(v) => Self::Long(v),
            ColumnValue::ULong(v) => Self::ULong(v),
            ColumnValue::Float(v) => Self::Float(v),
            ColumnValue::Double(v) => Self::Double(v),
            ColumnValue::String(v) => Self::String(v.to_owned()),
            ColumnValue::Json(v) => Self::Json(v.to_owned()),
            ColumnValue::DateTime(v) => Self::DateTime(v.to_owned()),
            ColumnValue::Binary(v) => Self::Binary(v.to_vec()),
        }
    }
}

impl OwnedValue {
    fn as_column_value(&self) -> ColumnValue<'_> {
        match self {
            Self::Byte(v) => ColumnValue::Byte(*v),
            Self::UByte(v) => ColumnValue::UByte(*v),
            Self::Bool(v) => ColumnValue::Bool(*v),
            Self::Short(v) => ColumnValue::Short(*v),
            Self::UShort(v) => ColumnValue::UShort(*v),
            Self::Int(v) => ColumnValue::Int(*v),
            Self::UInt(v) => ColumnValue::UInt(*v),
            Self::Long(v) => ColumnValue::Long(*v),
            Self::ULong(v) => ColumnValue::ULong(*v),
            Self::Float(v) => ColumnValue::Float(*v),
            Self::Double(v) => ColumnValue::Double(*v),
            Self::String(v) => ColumnValue::String(v),
            Self::Json(v) => ColumnValue::Json(v),
            Self::DateTime(v) => ColumnValue::DateTime(v),
            Self::Binary(v) => ColumnValue::Binary(v),
        }
    }
}

/// Sits between a geozero reader and an output writer, and re-emits each
/// feature's properties in a fixed field order. `CsvWriter` takes its columns from
/// the first feature, and panics unless every later feature has the same columns
/// in the same order, but:
/// - the shapefile reader yields each record's fields in `HashMap` order, which differs from record
///   to record, and leaves out null fields. The field order is the .dbf's.
/// - GeoJSON features can list their properties in any order, leave some out, have them null (the
///   reader leaves those out) or have no properties at all. The field order is every property name,
///   in the order first seen (see `geojson_property_names`).
///
/// So each feature's properties are buffered and re-emitted in field order; with
/// `fill_missing` (CSV), a missing field is written as an empty string.
///
/// The shapefile reader also discards the result of most writer calls (`.ok()`), so a failed
/// write would go unnoticed. The first error is kept for `take_error`.
struct FieldOrder<'a, P> {
    inner:              &'a mut P,
    fields:             Vec<String>,
    values:             Vec<Option<OwnedValue>>,
    fill_missing:       bool,
    properties_written: bool,
    error:              Option<geozero::error::GeozeroError>,
}

impl<'a, P: FeatureProcessor> FieldOrder<'a, P> {
    fn new(inner: &'a mut P, fields: Vec<String>, fill_missing: bool) -> Self {
        let values = fields.iter().map(|_| None).collect();
        Self {
            inner,
            fields,
            values,
            fill_missing,
            properties_written: false,
            error: None,
        }
    }

    /// Write the buffered properties to `inner`, in field order.
    fn write_properties(&mut self) -> geozero::error::Result<()> {
        self.properties_written = true;
        let mut idx = 0;
        for (name, value) in self.fields.iter().zip(&self.values) {
            match value {
                Some(value) => self.inner.property(idx, name, &value.as_column_value())?,
                None if self.fill_missing => {
                    self.inner.property(idx, name, &ColumnValue::String(""))?
                },
                None => continue,
            };
            idx += 1;
        }
        Ok(())
    }

    fn track(&mut self, result: geozero::error::Result<()>) -> geozero::error::Result<()> {
        if let Err(err) = result
            && self.error.is_none()
        {
            self.error = Some(err);
        }
        Ok(())
    }

    fn take_error(&mut self) -> CliResult<()> {
        match self.error.take() {
            Some(err) => Err(err.into()),
            None => Ok(()),
        }
    }
}

impl<P: FeatureProcessor> PropertyProcessor for FieldOrder<'_, P> {
    fn property(
        &mut self,
        _idx: usize,
        name: &str,
        value: &ColumnValue,
    ) -> geozero::error::Result<bool> {
        if let Some(pos) = self.fields.iter().position(|field| field == name) {
            self.values[pos] = Some(value.into());
        }
        Ok(false)
    }
}

impl<P: FeatureProcessor> FeatureProcessor for FieldOrder<'_, P> {
    fn dataset_begin(&mut self, name: Option<&str>) -> geozero::error::Result<()> {
        let result = self.inner.dataset_begin(name);
        self.track(result)
    }

    fn dataset_end(&mut self) -> geozero::error::Result<()> {
        let result = self.inner.dataset_end();
        self.track(result)
    }

    fn feature_begin(&mut self, idx: u64) -> geozero::error::Result<()> {
        self.properties_written = false;
        let result = self.inner.feature_begin(idx);
        self.track(result)
    }

    fn feature_end(&mut self, idx: u64) -> geozero::error::Result<()> {
        // A GeoJSON feature with no properties never calls properties_begin/end, but
        // with fill_missing its row still needs a (blank) value for every field.
        let mut result = Ok(());
        if self.fill_missing && !self.properties_written && !self.fields.is_empty() {
            self.values.iter_mut().for_each(|value| *value = None);
            result = self
                .inner
                .properties_begin()
                .and_then(|()| self.write_properties())
                .and_then(|()| self.inner.properties_end());
        }
        let result = result.and_then(|()| self.inner.feature_end(idx));
        self.track(result)
    }

    fn properties_begin(&mut self) -> geozero::error::Result<()> {
        self.values.iter_mut().for_each(|value| *value = None);
        let result = self.inner.properties_begin();
        self.track(result)
    }

    fn properties_end(&mut self) -> geozero::error::Result<()> {
        let result = self
            .write_properties()
            .and_then(|()| self.inner.properties_end());
        self.track(result)
    }

    fn geometry_begin(&mut self) -> geozero::error::Result<()> {
        let result = self.inner.geometry_begin();
        self.track(result)
    }

    fn geometry_end(&mut self) -> geozero::error::Result<()> {
        let result = self.inner.geometry_end();
        self.track(result)
    }
}

impl<P: FeatureProcessor> GeomProcessor for FieldOrder<'_, P> {
    fn dimensions(&self) -> CoordDimensions {
        self.inner.dimensions()
    }

    fn multi_dim(&self) -> bool {
        self.inner.multi_dim()
    }

    fn srid(&mut self, srid: Option<i32>) -> geozero::error::Result<()> {
        self.inner.srid(srid)
    }

    fn xy(&mut self, x: f64, y: f64, idx: usize) -> geozero::error::Result<()> {
        self.inner.xy(x, y, idx)
    }

    fn coordinate(
        &mut self,
        x: f64,
        y: f64,
        z: Option<f64>,
        m: Option<f64>,
        t: Option<f64>,
        tm: Option<u64>,
        idx: usize,
    ) -> geozero::error::Result<()> {
        self.inner.coordinate(x, y, z, m, t, tm, idx)
    }

    fn empty_point(&mut self, idx: usize) -> geozero::error::Result<()> {
        self.inner.empty_point(idx)
    }

    fn point_begin(&mut self, idx: usize) -> geozero::error::Result<()> {
        self.inner.point_begin(idx)
    }

    fn point_end(&mut self, idx: usize) -> geozero::error::Result<()> {
        self.inner.point_end(idx)
    }

    fn multipoint_begin(&mut self, size: usize, idx: usize) -> geozero::error::Result<()> {
        self.inner.multipoint_begin(size, idx)
    }

    fn multipoint_end(&mut self, idx: usize) -> geozero::error::Result<()> {
        self.inner.multipoint_end(idx)
    }

    fn linestring_begin(
        &mut self,
        tagged: bool,
        size: usize,
        idx: usize,
    ) -> geozero::error::Result<()> {
        self.inner.linestring_begin(tagged, size, idx)
    }

    fn linestring_end(&mut self, tagged: bool, idx: usize) -> geozero::error::Result<()> {
        self.inner.linestring_end(tagged, idx)
    }

    fn multilinestring_begin(&mut self, size: usize, idx: usize) -> geozero::error::Result<()> {
        self.inner.multilinestring_begin(size, idx)
    }

    fn multilinestring_end(&mut self, idx: usize) -> geozero::error::Result<()> {
        self.inner.multilinestring_end(idx)
    }

    fn polygon_begin(
        &mut self,
        tagged: bool,
        size: usize,
        idx: usize,
    ) -> geozero::error::Result<()> {
        self.inner.polygon_begin(tagged, size, idx)
    }

    fn polygon_end(&mut self, tagged: bool, idx: usize) -> geozero::error::Result<()> {
        self.inner.polygon_end(tagged, idx)
    }

    fn multipolygon_begin(&mut self, size: usize, idx: usize) -> geozero::error::Result<()> {
        self.inner.multipolygon_begin(size, idx)
    }

    fn multipolygon_end(&mut self, idx: usize) -> geozero::error::Result<()> {
        self.inner.multipolygon_end(idx)
    }

    fn geometrycollection_begin(&mut self, size: usize, idx: usize) -> geozero::error::Result<()> {
        self.inner.geometrycollection_begin(size, idx)
    }

    fn geometrycollection_end(&mut self, idx: usize) -> geozero::error::Result<()> {
        self.inner.geometrycollection_end(idx)
    }

    fn circularstring_begin(&mut self, size: usize, idx: usize) -> geozero::error::Result<()> {
        self.inner.circularstring_begin(size, idx)
    }

    fn circularstring_end(&mut self, idx: usize) -> geozero::error::Result<()> {
        self.inner.circularstring_end(idx)
    }

    fn compoundcurve_begin(&mut self, size: usize, idx: usize) -> geozero::error::Result<()> {
        self.inner.compoundcurve_begin(size, idx)
    }

    fn compoundcurve_end(&mut self, idx: usize) -> geozero::error::Result<()> {
        self.inner.compoundcurve_end(idx)
    }

    fn curvepolygon_begin(&mut self, size: usize, idx: usize) -> geozero::error::Result<()> {
        self.inner.curvepolygon_begin(size, idx)
    }

    fn curvepolygon_end(&mut self, idx: usize) -> geozero::error::Result<()> {
        self.inner.curvepolygon_end(idx)
    }

    fn multicurve_begin(&mut self, size: usize, idx: usize) -> geozero::error::Result<()> {
        self.inner.multicurve_begin(size, idx)
    }

    fn multicurve_end(&mut self, idx: usize) -> geozero::error::Result<()> {
        self.inner.multicurve_end(idx)
    }

    fn multisurface_begin(&mut self, size: usize, idx: usize) -> geozero::error::Result<()> {
        self.inner.multisurface_begin(size, idx)
    }

    fn multisurface_end(&mut self, idx: usize) -> geozero::error::Result<()> {
        self.inner.multisurface_end(idx)
    }

    fn triangle_begin(
        &mut self,
        tagged: bool,
        size: usize,
        idx: usize,
    ) -> geozero::error::Result<()> {
        self.inner.triangle_begin(tagged, size, idx)
    }

    fn triangle_end(&mut self, tagged: bool, idx: usize) -> geozero::error::Result<()> {
        self.inner.triangle_end(tagged, idx)
    }

    fn polyhedralsurface_begin(&mut self, size: usize, idx: usize) -> geozero::error::Result<()> {
        self.inner.polyhedralsurface_begin(size, idx)
    }

    fn polyhedralsurface_end(&mut self, idx: usize) -> geozero::error::Result<()> {
        self.inner.polyhedralsurface_end(idx)
    }

    fn tin_begin(&mut self, size: usize, idx: usize) -> geozero::error::Result<()> {
        self.inner.tin_begin(size, idx)
    }

    fn tin_end(&mut self, idx: usize) -> geozero::error::Result<()> {
        self.inner.tin_end(idx)
    }
}

/// Stream a shapefile's features into an output writer, with each feature's
/// properties in the .dbf's field order (see `FieldOrder`).
fn convert_shp<T: Read + Seek, P: FeatureProcessor>(
    reader: geozero::shp::ShpReader<T>,
    writer: &mut P,
    fields: Vec<String>,
    fill_missing: bool,
) -> CliResult<()> {
    let mut ordered = FieldOrder::new(writer, fields, fill_missing);
    for feature in reader.iter_features(&mut ordered)? {
        feature?;
    }
    ordered.take_error()
}

/// The CSV columns for a GeoJSON document's properties: every property name that
/// has a non-null value in at least one feature, in the order first seen. A
/// property that is null everywhere is left out, as geozero's reader skips null
/// values. If the document isn't valid JSON, this returns no names and geozero's
/// reader reports the parse error.
fn geojson_property_names(geojson: &str) -> Vec<String> {
    let Ok(doc) = serde_json::from_str::<serde_json::Value>(geojson) else {
        return Vec::new();
    };
    let features = match doc.get("type").and_then(serde_json::Value::as_str) {
        Some("FeatureCollection") => match doc.get("features") {
            Some(serde_json::Value::Array(features)) => features.iter().collect(),
            _ => Vec::new(),
        },
        Some("Feature") => vec![&doc],
        _ => Vec::new(),
    };
    let mut names = indexmap::IndexSet::new();
    for feature in features {
        if let Some(serde_json::Value::Object(properties)) = feature.get("properties") {
            for (name, value) in properties {
                if !value.is_null() && !names.contains(name.as_str()) {
                    names.insert(name.clone());
                }
            }
        }
    }
    names.into_iter().collect()
}

/// Convert a GeoJSON document to CSV, with every feature's properties in the
/// same columns (see `FieldOrder`).
fn convert_geojson_to_csv<W: Write>(
    geojson: &str,
    wtr: W,
    transformer: Option<&Transformer>,
    skip: &BTreeSet<u64>,
) -> CliResult<()> {
    let mut csv_writer = CsvWktWriter::new(wtr);
    with_reprojection(&mut csv_writer, transformer, skip, |writer| {
        let mut ordered = FieldOrder::new(writer, geojson_property_names(geojson), true);
        geozero::geojson::GeoJson(geojson).process(&mut ordered)?;
        ordered.take_error()
    })
}

pub fn run(argv: &[&str]) -> CliResult<()> {
    let args: Args = util::get_args(USAGE, argv)?;

    let max_length = args.flag_max_length;
    if max_length == Some(0) {
        return fail_incorrectusage_clierror!("--max-length must be greater than 0.");
    }
    if args.arg_input_format == InputFormat::Geojson
        && args.arg_output_format == OutputFormat::Geojson
    {
        return fail_clierror!("Converting GeoJSON to GeoJSON is not supported");
    }

    match args.arg_input_format {
        InputFormat::Geojson => {
            let transformer = build_transformer(&args, None)?;
            let transformer = transformer.as_ref();
            // geozero reads the whole document into memory anyway. Read it here, so
            // it can be scanned for pole features and (for CSV) property names first.
            let mut geojson = String::new();
            open_input_reader(args.arg_input.as_deref())?.read_to_string(&mut geojson)?;
            let skip = pole_features(transformer, |scan| {
                Ok(geozero::geojson::GeoJson(&geojson).process(scan)?)
            })?;
            let mut wtr = create_writer(args.flag_output.as_deref())?;

            match args.arg_output_format {
                OutputFormat::Csv => {
                    if let Some(max_len) = max_length {
                        process_csv_with_max_length(&mut wtr, max_len, |writer| {
                            convert_geojson_to_csv(&geojson, writer, transformer, &skip)
                        })?;
                    } else {
                        convert_geojson_to_csv(&geojson, &mut wtr, transformer, &skip)?;
                    }
                },
                OutputFormat::Svg => {
                    with_reprojection(
                        &mut SvgWriter::new(&mut wtr, false),
                        transformer,
                        &skip,
                        |w| Ok(geozero::geojson::GeoJson(&geojson).process(w)?),
                    )?;
                },
                OutputFormat::Geojsonl => {
                    with_reprojection(
                        &mut GeoJsonLineWriter::new(&mut wtr),
                        transformer,
                        &skip,
                        |w| Ok(geozero::geojson::GeoJson(&geojson).process(w)?),
                    )?;
                },
                OutputFormat::Geojson => unreachable!("rejected above"),
            }
            warn_skipped_pole_features(&skip);
            Ok(wtr.flush()?)
        },
        InputFormat::Shp => {
            let shp_input_path = match args.arg_input.as_deref() {
                Some("-") | None => {
                    return fail_clierror!("SHP input argument must be a path to a .shp file.");
                },
                Some(p) => Path::new(p),
            };
            let shx_path = shp_input_path.with_extension("shx");
            let dbf_path = shp_input_path.with_extension("dbf");
            for component in [shp_input_path, shx_path.as_path(), dbf_path.as_path()] {
                if !component.is_file() {
                    return fail_clierror!(
                        "Shapefile component '{}' not found. A shapefile needs its .shp, .shx and \
                         .dbf files side by side.",
                        component.display()
                    );
                }
            }
            let prj_path = shp_input_path.with_extension("prj");
            let transformer = build_transformer(&args, Some(&prj_path))?;
            let transformer = transformer.as_ref();
            if transformer.is_none()
                && let Ok(prj) = fs::read_to_string(&prj_path)
                && let Some(crs) = projected_crs_name(&prj)
            {
                wwarn!(
                    "{}: the coordinates are in the projected CRS \"{crs}\", not WGS-84 \
                     longitude/latitude, and are output unchanged. GeoJSON requires WGS-84 - add \
                     --to-crs EPSG:4326 to reproject them.",
                    prj_path.display()
                );
            }

            let open_shapefile = || -> CliResult<_> {
                let mut reader =
                    geozero::shp::ShpReader::new(BufReader::new(File::open(shp_input_path)?))?;
                reader.add_index_source(BufReader::new(File::open(&shx_path)?))?;
                reader.add_dbf_source(BufReader::new(File::open(&dbf_path)?))?;
                Ok(reader)
            };
            let skip = pole_features(transformer, |scan| {
                let reader = open_shapefile()?;
                // The header's bounding box spares a pass over a shapefile that
                // doesn't reach a pole, as most don't.
                let bbox = &reader.header().bbox;
                if !scan.transformer.at_pole(bbox.min.y) && !scan.transformer.at_pole(bbox.max.y) {
                    return Ok(());
                }
                for feature in reader.iter_features(scan)? {
                    feature?;
                }
                Ok(())
            })?;

            let mut shp_buf_reader = BufReader::new(File::open(shp_input_path)?);
            let mut reader = geozero::shp::ShpReader::new(&mut shp_buf_reader)?;
            let mut shx_reader = BufReader::new(File::open(&shx_path)?);
            let mut dbf_reader = BufReader::new(File::open(&dbf_path)?);
            reader.add_index_source(&mut shx_reader)?;
            reader.add_dbf_source(&mut dbf_reader)?;
            let fields: Vec<String> = reader
                .dbf_fields()?
                .iter()
                .map(|field| field.name().to_string())
                .collect();
            let mut wtr = create_writer(args.flag_output.as_deref())?;

            // Features are streamed directly into wtr, so large shapefiles are
            // not buffered. Per-feature errors are propagated (fail-fast) so
            // malformed SHP records don't silently produce truncated output.
            match args.arg_output_format {
                OutputFormat::Geojson => {
                    with_reprojection(
                        &mut GeoJsonWriter::new(&mut wtr),
                        transformer,
                        &skip,
                        |w| convert_shp(reader, w, fields, false),
                    )?;
                },
                OutputFormat::Geojsonl => {
                    with_reprojection(
                        &mut GeoJsonLineWriter::new(&mut wtr),
                        transformer,
                        &skip,
                        |w| convert_shp(reader, w, fields, false),
                    )?;
                },
                OutputFormat::Svg => {
                    with_reprojection(
                        &mut SvgWriter::new(&mut wtr, false),
                        transformer,
                        &skip,
                        |w| convert_shp(reader, w, fields, false),
                    )?;
                },
                OutputFormat::Csv => {
                    if let Some(max_len) = max_length {
                        process_csv_with_max_length(&mut wtr, max_len, |writer| {
                            with_reprojection(
                                &mut CsvWktWriter::new(writer),
                                transformer,
                                &skip,
                                |w| convert_shp(reader, w, fields, true),
                            )
                        })?;
                    } else {
                        with_reprojection(
                            &mut CsvWktWriter::new(&mut wtr),
                            transformer,
                            &skip,
                            |w| convert_shp(reader, w, fields, true),
                        )?;
                    }
                },
            }
            warn_skipped_pole_features(&skip);
            Ok(wtr.flush()?)
        },
        InputFormat::Csv => {
            let transformer = build_transformer(&args, None)?;
            let transformer = transformer.as_ref();
            let mut input = open_csv_input(&args)?;
            let mut wtr = create_writer(args.flag_output.as_deref())?;
            let mut stats = SkipStats::default();
            // CSV rows at a pole are skipped and counted by row_geometry instead.
            let skip = BTreeSet::new();

            // Rows that cannot be reprojected are skipped by row_geometry before they
            // are written, so the output's Reproject never fails on a CSV row.
            match args.arg_output_format {
                OutputFormat::Geojson => {
                    with_reprojection(
                        &mut GeoJsonWriter::new(&mut wtr),
                        transformer,
                        &skip,
                        |w| write_csv_features(&mut input, w, transformer, &mut stats),
                    )?;
                },
                OutputFormat::Geojsonl => {
                    with_reprojection(
                        &mut GeoJsonLineWriter::new(&mut wtr),
                        transformer,
                        &skip,
                        |w| write_csv_features(&mut input, w, transformer, &mut stats),
                    )?;
                },
                OutputFormat::Svg => {
                    with_reprojection(
                        &mut SvgWriter::new(&mut wtr, false),
                        transformer,
                        &skip,
                        |w| write_csv_features(&mut input, w, transformer, &mut stats),
                    )?;
                },
                OutputFormat::Csv => {
                    if let Some(max_len) = max_length {
                        process_csv_with_max_length(&mut wtr, max_len, |writer| {
                            with_reprojection(
                                &mut CsvWktWriter::new(writer),
                                transformer,
                                &skip,
                                |w| write_csv_features(&mut input, w, transformer, &mut stats),
                            )
                        })?;
                    } else {
                        with_reprojection(
                            &mut CsvWktWriter::new(&mut wtr),
                            transformer,
                            &skip,
                            |w| write_csv_features(&mut input, w, transformer, &mut stats),
                        )?;
                    }
                },
            }
            wtr.flush()?;
            stats.report(&input.source)
        },
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    /// Regression for the prior `String::replace(".shp", ...)` bug: paths that
    /// contain `.shp` in a directory component must not have those occurrences
    /// rewritten when computing sibling extensions. `Path::with_extension`
    /// only touches the file extension, so `archive.shp.bak/data.shp` is
    /// resolved correctly.
    #[test]
    fn shp_sibling_paths_with_extension() {
        let p = Path::new("archive.shp.bak/data.shp");
        assert_eq!(
            p.with_extension("shx"),
            Path::new("archive.shp.bak/data.shx")
        );
        assert_eq!(
            p.with_extension("dbf"),
            Path::new("archive.shp.bak/data.dbf")
        );

        let p2 = Path::new("/tmp/dir/file.shp");
        assert_eq!(p2.with_extension("shx"), Path::new("/tmp/dir/file.shx"));
    }

    #[test]
    fn truncate_with_ellipsis_ascii() {
        assert_eq!(truncate_with_ellipsis("abcdefghij", 5), "abcde...");
    }

    #[test]
    fn truncate_with_ellipsis_multibyte() {
        // 'é' is 2 bytes (0xC3 0xA9). In "Café au lait" the byte layout is
        // C=0 a=1 f=2 é=3..5 (boundary at 5). max_len=4 falls inside 'é';
        // naive byte-slicing would panic. We must walk back to byte 3.
        let got = truncate_with_ellipsis("Café au lait", 4);
        assert_eq!(got, "Caf...");
    }

    #[test]
    fn truncate_with_ellipsis_em_dash() {
        // '—' is 3 bytes (U+2014). max_len=2 lands inside it; walk back to 1.
        let got = truncate_with_ellipsis("a—b", 2);
        assert_eq!(got, "a...");
    }
}
