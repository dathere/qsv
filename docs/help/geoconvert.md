# geoconvert

> Convert between various spatial formats and CSV/SVG including GeoJSON, SHP, and more.

**[Table of Contents](TableOfContents.md)** | **Source: [src/cmd/geoconvert.rs](https://github.com/dathere/qsv/blob/master/src/cmd/geoconvert.rs)** | [🌎](TableOfContents.md#legend "has geospatial capabilities.")

<a name="nav"></a>
[Description](#description) | [Usage](#usage) | [Arguments](#arguments) | [Geoconvert Options](#geoconvert-options) | [Common Options](#common-options)

<a name="description"></a>

## Description [↩](#nav)

Convert between various spatial formats and CSV/SVG including GeoJSON, SHP, and more.

For example to convert a GeoJSON file into CSV data:  

```console
$ qsv geoconvert file.geojson geojson csv
```


To use stdin as input instead of a file path, use a dash "-":  

```console
$ qsv prompt -m "Choose a GeoJSON file" -F geojson | qsv geoconvert - geojson csv
```


To convert a CSV file into GeoJSON data, specify the WKT geometry column with the --geometry flag:  

```console
$ qsv geoconvert file.csv csv geojson --geometry geometry
```


Alternatively specify the latitude and longitude columns with the --latitude and --longitude flags:  

```console
$ qsv geoconvert file.csv csv geojson --latitude lat --longitude lon
```


Convert latitude/longitude columns into a WKT geometry column, reading a TSV file:  

```console
$ qsv geoconvert file.tsv csv csv --latitude lat --longitude lon
```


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

### Elevation

Z (elevation) values are kept: from 3D WKT (POINT Z (1 2 3)), 3D GeoJSON positions,
shapefiles with Z (PointZ, PolylineZ, ...) and CSV input's --elevation column. GeoJSON and
GeoJSONL output them as a third position value, and CSV output as 3D WKT (POINT Z (1 2 3)).
SVG output is 2D. M (measure) values are dropped. See REPROJECTION for how Z is reprojected.

### Reprojection

The --from-crs and --to-crs options reproject coordinates from one coordinate reference
system (CRS) to another, for every input and output format. For example, to turn NY State
Plane Long Island (US feet) easting/northing columns into GeoJSON longitude/latitude:  

```console
$ qsv geoconvert file.csv csv geojson -x easting -y northing --from-crs EPSG:2263
```


To output a shapefile's features in Web Mercator, reprojecting from its .prj's CRS:  

```console
$ qsv geoconvert file.shp shp geojson --to-crs EPSG:3857
```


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

See also <https://github.com/dathere/qsv/wiki/Geospatial#geoconvert>


<a name="usage"></a>

## Usage [↩](#nav)

```console
qsv geoconvert [options] (<input>) (<input-format>) (<output-format>)
qsv geoconvert --help
```

<a name="arguments"></a>

## Arguments [↩](#nav)

| &nbsp;&nbsp;&nbsp;&nbsp;Argument&nbsp;&nbsp;&nbsp;&nbsp;&nbsp; | Description |
|----------|-------------|
| &nbsp;`<input>`&nbsp; | The spatial file to convert. To use stdin instead, use a dash "-". Note: SHP input must be a path to a .shp file and cannot use stdin. |
| &nbsp;`<input-format>`&nbsp; | Valid values are "geojson", "shp", and "csv" |
| &nbsp;`<output-format>`&nbsp; | Valid values are:<ul><li>For GeoJSON input: "csv", "svg", and "geojsonl"</li><li>For SHP input: "csv", "geojson", "geojsonl", and "svg"</li><li>For CSV input: "geojson", "geojsonl", "svg", and "csv" (CSV output has the geometry as a WKT column)</li></ul> |

<a name="geoconvert-options"></a>

## Geoconvert Options [↩](#nav)

| &nbsp;&nbsp;&nbsp;&nbsp;&nbsp;Option&nbsp;&nbsp;&nbsp;&nbsp;&nbsp; | Type | Description | Default |
|--------|------|-------------|--------|
| &nbsp;`‑g,`<br>`‑‑geometry`&nbsp; | string | The name of the column that has WKT geometry. Alternative to --latitude and --longitude. |  |
| &nbsp;`‑y,`<br>`‑‑latitude`&nbsp; | string | The name of the column with latitude values (northing, with a projected source CRS). |  |
| &nbsp;`‑x,`<br>`‑‑longitude`&nbsp; | string | The name of the column with longitude values (easting, with a projected source CRS). |  |
| &nbsp;`‑z,`<br>`‑‑elevation`&nbsp; | string | The name of the column with elevation (Z) values. Optional, with --latitude and --longitude. A row with an empty elevation gets a 2D point. |  |
| &nbsp;`‑‑from‑crs`&nbsp; | string | The CRS of the input coordinates: EPSG:&lt;code&gt;, a PROJ string or WKT. See REPROJECTION above for defaults. |  |
| &nbsp;`‑‑to‑crs`&nbsp; | string | The CRS to output coordinates in: EPSG:&lt;code&gt;, a PROJ string or WKT. (default: EPSG:4326) |  |
| &nbsp;`‑l,`<br>`‑‑max‑length`&nbsp; | integer | The maximum column length in bytes when the output format is CSV. Oftentimes, the geometry column is too long to fit in a CSV file, causing other tools like Python & PostgreSQL to fail. If a column is too long, it will be truncated to the specified length and an ellipsis ("...") will be appended, so a truncated value is up to 3 bytes longer. |  |

<a name="common-options"></a>

## Common Options [↩](#nav)

| &nbsp;&nbsp;&nbsp;&nbsp;&nbsp;Option&nbsp;&nbsp;&nbsp;&nbsp;&nbsp; | Type | Description | Default |
|--------|------|-------------|--------|
| &nbsp;`‑h,`<br>`‑‑help`&nbsp; | flag | Display this message |  |
| &nbsp;`‑o,`<br>`‑‑output`&nbsp; | string | Write output to &lt;file&gt; instead of stdout. |  |
| &nbsp;`‑d,`<br>`‑‑delimiter`&nbsp; | string | The field delimiter for reading CSV input. Must be a single character. (default: ,) |  |

---
**Source:** [`src/cmd/geoconvert.rs`](https://github.com/dathere/qsv/blob/master/src/cmd/geoconvert.rs)
| **[Table of Contents](TableOfContents.md)** | **[README](../../README.md)**
