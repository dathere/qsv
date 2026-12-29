# geocode

> Geocodes a location against an updatable local copy of the [Geonames](https://www.geonames.org/) cities & the [Maxmind GeoLite2](https://www.maxmind.com/en/geolite-free-ip-geolocation-data) databases — with caching and multi-threading, this offline path geocodes up to 360,000 records/sec! Can also geocode online (forward & reverse) via the [OpenCage](https://opencagedata.com) geocoder, geocode New York City addresses, BBLs and BINs via NYC's [Geoclient](https://github.com/mlipper/geoclient) API, which also returns NYC attributes such as council districts and census tracts, and geocode US addresses & coordinates via the free [US Census Geocoder](https://geocoding.geo.census.gov/geocoder/) - single or batch - returning Census state, county, tract, block group & block GEOIDs for Census data enrichment.

**[Table of Contents](TableOfContents.md)** | **Source: [src/cmd/geocode.rs](https://github.com/dathere/qsv/blob/master/src/cmd/geocode.rs)** | [📇](TableOfContents.md#legend "uses an index when available.")[🧠](TableOfContents.md#legend "expensive operations are memoized with available inter-session Redis/Disk caching for fetch commands.")[🚀](TableOfContents.md#legend "multithreaded even without an index.")[🌐](TableOfContents.md#legend "has web-aware options.")[🔣](TableOfContents.md#legend "requires UTF-8 encoded input.")[👆](TableOfContents.md#legend "has powerful column selector support. See `select` for syntax.")[🌎](TableOfContents.md#legend "has geospatial capabilities.")

<a name="nav"></a>
[Description](#description) | [Examples](#examples) | [Usage](#usage) | [Arguments](#arguments) | [Geocode Options](#geocode-options) | [Suggest Only Options](#suggest-only-options) | [Reverse Only Option](#reverse-only-option) | [Opencage, Geoclient & Census Options](#opencage,-geoclient-&-census-options) | [Opencage Only Options](#opencage-only-options) | [Geoclient Only Options](#geoclient-only-options) | [Census Only Options](#census-only-options) | [Dynamic Formatting Options](#dynamic-formatting-options) | [Cache-Prune Only Option](#cache-prune-only-option) | [Index-Update Only Options](#index-update-only-options) | [Common Options](#common-options)

<a name="description"></a>

## Description [↩](#nav)

Geocodes a location in CSV data using one of five geocoders:  
* Geonames  - OFFLINE. Matches partial city names, WGS-84 coordinates and country codes
against a local, updatable index of Geonames cities, downloaded
automatically on first use. Multithreaded and cached.
* GeoIP2    - OFFLINE. Locates IP addresses and URLs using a local copy of the MaxMind
GeoLite2 City database, which you download manually.
* OpenCage  - ONLINE. Worldwide forward geocoding of free-form street addresses and
reverse geocoding of coordinates, using the OpenCage API. Requires an
OpenCage API key.
* Geoclient - ONLINE. Geocodes New York City addresses, BBLs, BINs, intersections and
places using NYC's Geoclient API, returning NYC-specific attributes such
as council districts and census tracts. Requires a free NYC API key.
* Census    - ONLINE. Geocodes US addresses and coordinates using the free, keyless US
Census Geocoder, returning Census geographies (state, county, tract,
block group and block GEOIDs, and more) for Census data enrichment.

The major subcommands are:  
* suggest      - (Geonames) given a partial city name, return the closest city.
* reverse      - (Geonames) given a WGS-84 coordinate, return the nearest city.
* countryinfo  - (Geonames) given an ISO 3166-1 alpha-2 country code, return the
country's information.
* iplookup     - (GeoIP2) given an IP address or URL, return its city.
* opencage     - (OpenCage) forward or reverse geocode an address or coordinate.
* geoclient    - (Geoclient) geocode a New York City location.
* census       - (Census) geocode a US address or coordinate.
* index-*      - manage the local Geonames cities index.
(index-check, index-update, index-load & index-reset)
* cache-*      - manage the persistent on-disk OpenCage, Geoclient and Census result
caches.
(cache-clear, cache-prune & cache-info)

Each geocoding subcommand has a "now" variant - suggestnow, reversenow, countryinfonow,
iplookupnow, opencagenow, geoclientnow and censusnow - that geocodes a single location
given on the command line instead of a CSV column.

### Geonames
The suggest, reverse and countryinfo subcommands use a local Geonames cities index. Two
prebuilt, English-only indexes, built from the Geonames Gazetteer cities files, are
distributed on the qsv GitHub repo:  

* cities15000 - cities with populations > 15,000 (about ~26k cities). The default.
* cities1000  - cities with populations > 1,000 (about ~140k cities). Resolves small
towns the default omits, at ~4x the index size.

The first time you run one of these subcommands, qsv downloads the default cities15000
index and uses it going forward. To switch to cities1000, run `qsv geocode index-load 1000`.
See <https://download.geonames.org/export/dump/> for more information.
Use the index-* operations (see "index-* operations" below) to update the index, rebuild it
with other languages or more cities, or load another one.

#### suggest
Suggest a Geonames city based on a partial city name. It returns the closest Geonames
city record based on the Jaro-Winkler distance between the partial city name and the
Geonames city name.

The geocoded information is formatted based on --formatstr, returning it in
'%location' format (i.e. "(lat, long)") if not specified.

Use the --new-column option if you want to keep the location column, e.g.

Geocode file.csv city column and set the geocoded value to a new column named lat_long.

```console
$ qsv geocode suggest city --new-column lat_long file.csv
```


Limit suggestions to the US, Canada and Mexico.

```console
$ qsv geocode suggest city --country us,ca,mx file.csv
```


Limit suggestions to New York State and California, with matches in New York state
having higher priority as its listed first.

```console
$ qsv geocode suggest city --country us --admin1 "New York,US.CA" file.csv
```


If we use admin1 codes, we can omit --country as it will be inferred from the admin1 code prefix.

```console
$ qsv geocode suggest city --admin1 "US.NY,US.CA" file.csv
```


Geocode file.csv city column with --formatstr=%state and set the
geocoded value a new column named state.

```console
$ qsv geocode suggest city --formatstr %state --new-column state file.csv
```


Use dynamic formatting to create a custom format.

```console
$ qsv geocode suggest city -f "{name}, {admin1}, {country} in {timezone}" file.csv
```


Using French place names. You'll need to rebuild the index with the --languages option first

```console
$ qsv geocode suggest city -f "{name}, {admin1}, {country} in {timezone}" -l fr file.csv
```


#### suggestnow
Accepts the same options as suggest, but does not require an input file.
Its default format is more verbose - "{name}, {admin1} {country}: {latitude}, {longitude}"

```console
$ qsv geocode suggestnow "New York"
```

```console
$ qsv geocode suggestnow --country US -f %cityrecord "Paris"
```

```console
$ qsv geocode suggestnow --admin1 "US.OH" "Athens"
```


#### reverse
Reverse geocode a WGS 84 coordinate to the nearest City. It returns the closest Geonames
city record based on the Euclidean distance between the coordinate and the nearest city.
It accepts "lat, long" or "(lat, long)" format.

The geocoded information is formatted based on --formatstr, returning it in
'%city-admin1' format if not specified, e.g.

Reverse geocode file.csv LatLong column. Set the geocoded value to a new column named City.

```console
$ qsv geocode reverse LatLong -c City file.csv
```


Reverse geocode file.csv LatLong column and set the geocoded value to a new column
named CityState, output to a file named file_with_citystate.csv.

```console
$ qsv geocode reverse LatLong -c CityState file.csv -o file_with_citystate.csv
```


The same as above, but get the timezone instead of the city and state.

```console
$ qsv geocode reverse LatLong -f %timezone -c tz file.csv -o file_with_tz.csv
```


#### reversenow
Accepts the same options as reverse, but does not require an input file.

```console
$ qsv geocode reversenow "40.71427, -74.00597"
```

```console
$ qsv geocode reversenow --country US -f %cityrecord "40.71427, -74.00597"
```

```console
$ qsv geocode reversenow "(39.32924, -82.10126)"
```


#### countryinfo
Returns the country information for the specified ISO-3166 2-letter country code.

```console
$ qsv geocode countryinfo country_col data.csv
```

```console
$ qsv geocode countryinfo --formatstr "%json" country_col data.csv
```

```console
$ qsv geocode countryinfo -f "%continent" country_col data.csv
```

```console
$ qsv geocode countryinfo -f "{country_name} ({fips}) in {continent}" country_col data.csv
```


#### countryinfonow
Accepts the same options as countryinfo, but does not require an input file.

```console
$ qsv geocode countryinfonow US
```

```console
$ qsv geocode countryinfonow --formatstr "%pretty-json" US
```

```console
$ qsv geocode countryinfonow -f "%continent" US
```

```console
$ qsv geocode countryinfonow -f "{country_name} ({fips}) in {continent}" US
```


#### index-* operations
Manage the local Geonames cities index used by the Geonames and GeoIP2 subcommands.

It has four operations:  
* check  - checks if the local Geonames index is up-to-date compared to the Geonames website.
returns the index file's metadata JSON to stdout.
* update - updates the local Geonames index with the latest changes from the Geonames website.
use this command judiciously as it downloads about ~200mb of data from Geonames
and rebuilds the index from scratch using the --languages option.
If you don't need a language other than English, use the index-load subcommand instead
as it's faster and will not download any data from Geonames.
* reset  - resets the local Geonames index to the default prebuilt, English-only Geonames cities
index (cities15000) - downloading it from the qsv GitHub repo for the current qsv version.
* load   - load a Geonames cities index from a file, making it the default index going forward.
If set to a published population floor (15000 or 1000), it will download that
prebuilt English-only Geonames index rkyv file from the qsv GitHub repo for the
current qsv version. cities1000 (~140k cities) resolves small towns the default
cities15000 (~26k) omits, at ~4x the index size.

Update the Geonames cities index with the latest changes.

```console
$ qsv geocode index-update
```


Rebuild the index using the latest Geonames data w/ English, French, German & Spanish place names

```console
$ qsv geocode index-update --languages en,fr,de,es
```


Load an alternative Geonames cities index from a file, making it the default index going forward.

```console
$ qsv geocode index-load my_geonames_index.rkyv
```


### GeoIP2
The iplookup subcommand locates an IP address - or the IP address a URL's host resolves
to - using a local copy of the MaxMind GeoLite2 City database, then returns that city's
record from the local Geonames cities index. It therefore supports the same --formatstr
formats as the Geonames subcommands. If the IP address cannot be located, or its city is
not in the Geonames index (e.g. a small town not in the default cities15000 index), the
IP address itself is returned.

The GeoLite2 City database will need to be MANUALLY downloaded from MaxMind. Though it is
free, you will need to create a MaxMind account to download the GeoIP2 Binary database (mmdb)
from <https://www.maxmind.com/en/accounts/current/geoip/downloads>.
Copy the GeoLite2-City.mmdb file to the ~/.qsv-cache/ directory or point to it using the
QSV_GEOIP2_FILENAME environment variable.

#### iplookup
Given an IP address or URL, return its city's location metadata. The default format is
'%city-admin1-country' (e.g. "San Francisco, California US").

```console
$ qsv geocode iplookup IP_col data.csv
```

```console
$ qsv geocode iplookup --formatstr "%json" IP_col data.csv
```

```console
$ qsv geocode iplookup -f "%cityrecord" IP_col data.csv
```


#### iplookupnow
Accepts the same options as iplookup, but does not require an input file.

```console
$ qsv geocode iplookupnow 140.174.222.253
```

```console
$ qsv geocode iplookupnow https://amazon.com
```

```console
$ qsv geocode iplookupnow --formatstr "%json" 140.174.222.253
```

```console
$ qsv geocode iplookupnow -f "%cityrecord" 140.174.222.253
```


### OpenCage
Online forward or reverse geocoding using the OpenCage Geocoding API
(<https://opencagedata.com>). Unlike the suggest/reverse subcommands which use the
local Geonames index, opencage geocodes real street addresses online.

Compared with more popular commercial geocoders such as Google Maps, OpenCage is
built on open data, chiefly OpenStreetMap, so its results come with far fewer strings:  
* you may store results as long as you like - even after you stop being a customer -
which is what makes qsv's persistent result cache permissible.
* results can be displayed on any map.
* results may be used commercially, behind a firewall or publicly.
* pricing is a flat monthly or annual fee. A free trial (2,500 requests/day) lets you
test it, but is not for production use, which needs a paid plan.
* bad results can be fixed at the source by correcting OpenStreetMap.

See <https://opencagedata.com/why-use-open-data>.

Requires an OpenCage API key. Set it with --api-key or the QSV_OPENCAGE_API_KEY
environment variable (the --api-key flag takes precedence). Get a free key at
<https://opencagedata.com/users/sign_up>.

OpenCage's Terms of Service explicitly allow caching, so results are cached in a
persistent on-disk cache (see --cache-ttl & --no-cache). Re-runs and duplicate
queries do NOT re-hit the API. The free trial allows 2,500 requests/day at 1
request/second; rows are processed sequentially and rate-limited (see --rate-limit).

#### opencage
The &lt;column&gt; may contain either a free-form address (forward geocoding) or a
"lat, long" / "(lat, long)" WGS-84 coordinate (reverse geocoding). The mode is
auto-detected per row; pass --reverse to force reverse geocoding.

The --country option, if set, restricts results to the given ISO 3166-1 alpha-2
country code(s). The --timeout, --language, --invalid-result, --new-column, --rename
and --output options behave as they do for the other subcommands.

The --formatstr option supports these OpenCage-specific formats:  
* '%+' | '%formatted'   - the OpenCage formatted address (default)
* '%lat-long'           - &lt;latitude&gt;, &lt;longitude&gt;
* '%location'           - (&lt;latitude&gt;, &lt;longitude&gt;)
* '%city'               - the city/town/village
* '%state' | '%admin1'  - the state/province
* '%county' | '%admin2' - the county
* '%country'            - the ISO 3166-1 alpha-2 country code
* '%country_name'       - the country name
* '%postcode'           - the postal code
* '%confidence'         - the OpenCage confidence score (0-10)
* '%json'               - the first OpenCage result as JSON
* '%pretty-json'        - the first OpenCage result as pretty JSON
Dynamic formatting is also supported, using dotted keys, e.g.
"{components.city}, {components.country}" or "{annotations.timezone.name}".
Available keys: formatted, lat, lng, confidence, components.&lt;name&gt; and
annotations.&lt;dotted.path&gt;.

The special "%dyncols:" format is also supported, adding multiple columns to the
output CSV. Set --formatstr to "%dyncols:" followed by a comma-delimited list of
"{col_name:key}" pairs, where key is one of the dynamic keys above, e.g.
"%dyncols: {city:components.city}, {tz:annotations.timezone.name}"
Like the other subcommands, "%dyncols:" cannot be combined with --new-column.

```console
$ qsv geocode opencage address --api-key YOURKEY file.csv
```

```console
$ qsv geocode opencage address --country us -f '%json' file.csv
```

```console
$ qsv geocode opencage coord_col --reverse -c city file.csv
```

```console
$ qsv geocode opencage address -f '{components.city}, {components.country}' file.csv
```

```console
$ qsv geocode opencage address -f '%dyncols: {city:components.city}, {pc:components.postcode}' file.csv
```


#### opencagenow
Accepts the same options as opencage, but does not require an input file.

```console
$ qsv geocode opencagenow --api-key YOURKEY "Brooklyn, NY"
```

```console
$ qsv geocode opencagenow "40.71427, -74.00597"
```

```console
$ qsv geocode opencagenow -f '%pretty-json' "Eiffel Tower, Paris"
```


### Geoclient
Online geocoding of New York City locations using NYC's Geoclient v2 API
(<https://api-portal.nyc.gov>), a REST wrapper around the NYC Department of City
Planning's Geosupport system. Besides coordinates, it returns NYC-specific attributes
such as the BBL, BIN, community district, city council district, census tracts, NTA
and ZIP code. It only geocodes locations in the five boroughs.

The public API requires a free subscription key: sign up at <https://api-portal.nyc.gov>
and subscribe to the "Geoclient V2 User" product. Set the key with --api-key or the
QSV_GEOCLIENT_API_KEY environment variable (--api-key takes precedence).
To use a self-hosted Geoclient (<https://github.com/mlipper/geoclient>), set
QSV_GEOCLIENT_API_URL to its base URL (e.g. <http://localhost:8080/geoclient/v2>) -
no key is needed then.

The public API allows 100 requests/second per IP, 2,500 requests/minute and 500,000
requests/day. Requests are sent concurrently (see --jobs) behind a rate limiter that
defaults to 40 requests/second, to stay under the per-minute cap (see --rate-limit).
Requests that are rate-limited or fail on the server are retried up to 3 times. If 10
requests in a row still fail, the run is aborted, as the quota is likely exhausted.
Results are cached in a persistent on-disk cache (see --cache-ttl & --no-cache), and
duplicate locations are only looked up once.

#### geoclient
The --endpoint option selects the kind of lookup:  
* search       - (default) a free-form NYC location in &lt;column&gt;, e.g.
"314 W 100 St Manhattan", "Empire State Building" or a BBL/BIN.
* bin          - a Building Identification Number in &lt;column&gt;.
* bbl          - a Borough-Block-Lot in &lt;column&gt;, either as 10 digits (1000670001)
or delimited (1-67-1, 1/00067/0001).
* normalize    - a street name in &lt;column&gt;, returned in Geosupport's normalized
form ("w 100 st" -> "WEST  100 STREET"). It only standardizes the
name: it does not check that the street exists. By default, numbers
are padded for sorting ("WEST    1 STREET"), the same spacing as the
street names in other Geoclient results; to compare with
single-spaced data, add --params format=C ("WEST 1 STREET").
* streetcode   - a Geosupport street code in &lt;column&gt; (the borough digit plus a 5-,
7- or 10-digit code: 6, 8 or 11 digits, e.g. 11361001), returned as
the street's name. Other values are left unchanged, not sent.
* address, addresspoint, intersection, place, blockface - structured lookups whose
inputs come from several columns, mapped with --params.

For the structured endpoints, --params maps Geoclient parameters to input columns
("name={Column}") or to fixed values ("name=value"), comma-separated. Parameter names
are case-sensitive:  
* address, addresspoint - houseNumber, street, and borough or zip
* intersection - crossStreetOne, crossStreetTwo, borough
(optional: boroughCrossStreetTwo, compassDirection)
* place        - name, and borough or zip
* blockface    - onStreet, crossStreetOne, crossStreetTwo, borough
(optional: boroughCrossStreetOne, boroughCrossStreetTwo, compassDirection)
The borough may be a name (Manhattan), an abbreviation (MN) or a number (1-5).
With a structured endpoint, &lt;column&gt; is not sent to the API: it is only the column that
is replaced with the result (or that --rename applies to). For search, --params may
set fixed search options, e.g. "exactMatchMaxLevel=5". For normalize and streetcode,
it may set format - S (sort, the default) pads numbers so names sort numerically
("WEST    1 STREET"), C (compact) does not ("WEST 1 STREET") - and length (4-32,
default 32), which abbreviates names to fit (length=10: "W 100 ST").

A location that Geoclient cannot geocode is left unchanged (or set to --invalid-result).
So is a search that matches in MORE than one borough - typically a street address
without its borough, e.g. "100 Broadway" exists in Manhattan, Brooklyn, Queens and
Staten Island - rather than silently picking one; add the borough or ZIP code to the
input. (If one of the matches is an exact match, it is used.) A warning reports how
many rows were ambiguous.

Why a location did not geocode is available through %dyncols keys starting with
"_reject." - filled only on those rows, e.g. {why:_reject.message} gives Geosupport's
reason (e.g. "ADDRESS NUMBER OUT OF RANGE") or, for an ambiguous search, the boroughs
matched - marked "[street only]" where only the street's address range matched, not a
property. Other useful keys are _reject.reasonCode, _reject.message2 (the second
message of address and place lookups) and _reject._resultCount. With geoclientnow,
the JSON formats print the reject under "_reject". So that rejected searches carry
their reason, search sends returnRejections=true unless it is set in --params.

The --formatstr option supports these Geoclient-specific formats:  
* '%+' | '%lat-long'    - &lt;latitude&gt;, &lt;longitude&gt; (default). For normalize and
streetcode, which return no coordinates: the street name
(firstStreetNameNormalized).
* '%location'           - (&lt;latitude&gt;, &lt;longitude&gt;)
* '%bbl'                - the BBL
* '%bin'                - the BIN (buildingIdentificationNumber)
* '%normalized-address' - the address on one line, single-spaced, e.g.
"314 WEST 100 STREET, NEW YORK, NY 10025". Empty unless
the result has a house number (address and search results).
* '%nyc-districts'      - 11 columns, as with "%dyncols:": borough,
community_district, council_district, assembly_district,
state_senate_district, congressional_district,
police_precinct, school_district, nta2020,
census_tract2020 and zip_code. Filled for address,
intersection, place and search results; bbl, bin and
addresspoint results only have the borough.
* '%json'               - the full Geoclient result as JSON
* '%pretty-json'        - the full Geoclient result as pretty JSON
Dynamic formatting is also supported, using any Geoclient result field, e.g.
"{bbl} - council district {cityCouncilDistrict}". Commonly used fields include
latitude, longitude, bbl, buildingIdentificationNumber, communityDistrict,
cityCouncilDistrict, censusTract2020, nta2020, zipCode, xCoordinate, yCoordinate and
uspsPreferredCityName. A field missing from a result renders empty.
Two fields are added by qsv: _resultCount (how many results geocoded successfully)
and, for search, _level (the Geosupport search level of the result used).
For bbl and bin lookups, latitude/longitude are the building's internal label point.

The "%dyncols:" format is also supported, e.g.
"%dyncols: {bbl:bbl}, {council:cityCouncilDistrict}, {tract:censusTract2020}"
"%dyncols: {lat:latitude}, {lng:longitude}, {why:_reject.message}"

```console
$ qsv geocode geoclient address --api-key YOURKEY nyc_311.csv
```

```console
$ qsv geocode geoclient bbl --endpoint bbl -f '%dyncols: {lat:latitude}, {lng:longitude}' pluto.csv
```

```console
$ qsv geocode geoclient Street --endpoint address -c latlong --params "houseNumber={HouseNo},street={Street},borough={Borough}" file.csv
```


#### geoclientnow
Accepts the same options as geoclient (search, bin, bbl, normalize and streetcode
endpoints only), but does not require an input file.

```console
$ qsv geocode geoclientnow "350 5th Ave Manhattan"
```

```console
$ qsv geocode geoclientnow --endpoint bbl -f '%pretty-json' 1008350041
```

```console
$ qsv geocode geoclientnow --endpoint normalize "w 100 st"
```


### Census
Online geocoding of US addresses and coordinates using the US Census Geocoder
(<https://geocoding.geo.census.gov/geocoder>). It is free and needs no API key. Besides
coordinates and the matched address, it returns the Census geographies a location falls
in - state, county, tract, block group and block, and more (places, county subdivisions,
congressional and state legislative districts, urban areas, ZCTAs, etc.) - with their
GEOIDs, which is what joining Census statistics to your data needs.

To use a caching proxy that speaks the same API (e.g.
<https://github.com/dathere/uscensus-caching-geocoder>), set QSV_CENSUS_GEOCODER_URL to its
base URL (e.g. <http://localhost:8080/geocoder>). As the proxy caches results itself, using
the --no-cache option is then suggested.

#### census
There are three kinds of input:  
* a one-line address in &lt;column&gt; (the default), e.g.
"4600 Silver Hill Rd, Washington, DC 20233".
* an address in several columns, mapped with --params to the parts street, city,
state and zip ("name={Column}" or a fixed "name=value"), e.g.
"street={Street},city={City},state=MD,zip={Zip}". The Census Geocoder
needs a street plus a ZIP code, or a street plus city and state: a row without
them is not sent, and is left unchanged (or set to --invalid-result). &lt;column&gt; is
then only the column the result goes in.
* a "lat, long" WGS 84 coordinate in &lt;column&gt;, with --reverse. It returns the Census
geographies at that point (there is no matched address).

The --benchmark (address ranges release) and --vintage (geography release) options
select what Census matches against. The defaults, Public_AR_Current and
Current_Current, are the latest. Use e.g. --vintage Census2020_Current for 2020 Census
geographies or ACS2026_Current for the ones the ACS uses. See
<https://geocoding.geo.census.gov/geocoder/vintages?benchmark=Public_AR_Current>.

Census has single-record and batch endpoints. A single lookup returns everything; a batch
lookup (up to 2,000 addresses per upload, one upload at a time) is much faster for large
files, but only returns the matched address, coordinates, TIGER line and match type, and
the state, county, tract, block group and block. By default (--census-mode auto), each
read chunk of rows (see --batch) is geocoded in batch when the --formatstr only needs
those fields and at least 50 of its locations are not cached yet; otherwise one request
per location is sent, 5 per second (see --rate-limit). Batch lookups are only used with
Current_* vintages.
An address the batch endpoint matches to more than one address (a "Tie") is not
geocoded; a warning counts them. --census-mode single geocodes them with the first match.
Connecticut batch matches are looked up again one by one: in Current vintages, its
counties are its planning regions, which batch results do not carry. Otherwise, batch
and single results are the same, except that coordinates can differ in their last
digit (~1e-12 degrees), as Census rounds them differently in the two.

A location that Census cannot geocode is left unchanged (or set to --invalid-result).
Requests that are rate-limited or fail on the server are retried up to 3 times. If 10
requests (or batch uploads) in a row still fail, the run is aborted. An HTTP 400 answer
(e.g. an invalid --benchmark or --vintage) stops the run. Results are cached in a
persistent on-disk cache (see --cache-ttl & --no-cache), and duplicate locations are only
looked up once. Batch no-matches and ties are not cached, as batch matching varies with
the load on the Census servers.

The --formatstr option supports these Census-specific formats:  
* '%+' | '%lat-long'    - &lt;latitude&gt;, &lt;longitude&gt; (default)
* '%location'           - (&lt;latitude&gt;, &lt;longitude&gt;)
* '%matched-address'    - the matched address, e.g.
"4600 SILVER HILL RD, WASHINGTON, DC, 20233"
* '%census-geoids'      - 5 columns, as with "%dyncols:": census_state,
census_county, census_tract, census_blockgroup and
census_block - the GEOIDs of the location's state (24),
county (24033), tract (24033802405), block group
(240338024052) and block (240338024052004). ACS vintages
have no blocks, so census_block is empty for them.
* '%json'               - the full result as JSON
* '%pretty-json'        - the full result as pretty JSON
The result qsv returns (and prints for %json) has these fields: matchedAddress,
coordinates.x (longitude), coordinates.y (latitude), tigerLine.tigerLineId,
tigerLine.side, addressComponents (address searches), geographies (Census's own,
verbatim: one array of features per layer) and flat - the first feature of each layer,
e.g. flat.Counties.GEOID, flat.Census Tracts.TRACT or
flat.120th Congressional Districts.BASENAME. qsv adds _resultCount (how many addresses
matched; the first is used), _matchType (Exact or Non_Exact, batch lookups only) and
_source (single or batch). A field missing from a result renders empty.
Dynamic formatting is also supported, e.g. "{matchedAddress} ({tigerLine.side})".
As layer names contain spaces, the flat fields can only be used with "%dyncols:", e.g.
"%dyncols: {tract:flat.Census Tracts.GEOID}, {cd:flat.120th Congressional Districts.GEOID}"
Layer names vary by vintage (e.g. "2020 Census Blocks" in Current vintages, "Census
Blocks" in Census2020 ones); run censusnow with -f %pretty-json to see them.

```console
$ qsv geocode census Address -f %census-geoids addresses.csv
```

```console
$ qsv geocode census Address --params "street={Street},city={City},state={State},zip={Zip}" -c latlong file.csv
```

```console
$ qsv geocode census LatLong --reverse -f '%dyncols: {tract:flat.Census Tracts.GEOID}' points.csv
```


#### censusnow
Accepts the same options as census (except --params), but does not require an
input file.

```console
$ qsv geocode censusnow "4600 Silver Hill Rd, Washington, DC 20233"
```

```console
$ qsv geocode censusnow -f %pretty-json "1600 Pennsylvania Ave NW, Washington, DC 20500"
```

```console
$ qsv geocode censusnow --reverse -f %census-geoids "38.84601, -76.92744"
```


### OpenCage, Geoclient & Census result caches

#### cache-* operations
Manage the persistent on-disk result caches used by the opencage, geoclient and census
subcommands. They are separate from the Geonames cities index, and live in
{cache-dir}/geocode-opencage_v3.redb, {cache-dir}/geocode-geoclient_v3.redb and
{cache-dir}/geocode-censusgeocoder_v3.redb.
Each operation applies to all three caches; cache-info prints one JSON line per cache.

It has three operations:  
* clear  - wipe the entire disk caches, removing all cached results.
* prune  - delete cache entries older than the --older-than value. The value is either
an absolute date/datetime (e.g. 2025-01-31, "2025-01-31 12:00:00") or a
relative age with a unit suffix - s(econds), m(inutes), h(ours), d(ays) or
w(eeks). e.g. 30d, 2w, 48h, 90m, 3600s.
* info   - report the cache directory, entry count, on-disk size and the oldest/newest
cached entry timestamps. Emits a JSON summary to stdout.

Wipe the entire OpenCage, Geoclient and Census caches.

```console
$ qsv geocode cache-clear
```


Delete cached entries older than 30 days.

```console
$ qsv geocode cache-prune --older-than 30d
```


Delete cached entries created before a specific date.

```console
$ qsv geocode cache-prune --older-than 2025-01-01
```


Show cache statistics.

```console
$ qsv geocode cache-info
```



<a name="examples"></a>

## Examples [↩](#nav)

> For US locations, you can retrieve the us_state_fips_code and us_county_fips_code fields of a US City
> to help with Census data enrichment.

```console
qsv geocode suggest city_col --country US -f \
"%dyncols: {geocoded_city_col:name}, {state_col:admin1}, {county_col:admin2},  {state_fips_code:us_state_fips_code}, {county_fips_code:us_county_fips_code}"\
input_data.csv -o output_data_with_fips.csv
```

> For US locations, you can reverse geocode the us_state_fips_code and us_county_fips_code fields of a WGS 84 coordinate
> to help with Census data enrichment. The coordinate can be in "lat, long" or "(lat, long)" format.

```console
qsv geocode reverse wgs84_coordinate_col --country US -f \
"%dyncols: {geocoded_city_col:name}, {state_col:admin1}, {county_col:admin2},  {state_fips_code:us_state_fips_code}, {county_fips_code:us_county_fips_code}"\
input_data.csv -o output_data_with_fips.csv
```

For more examples, see [tests](https://github.com/dathere/qsv/blob/master/tests/test_geocode.rs).

See also <https://github.com/dathere/qsv/wiki/Geospatial#geocode>

<a name="usage"></a>

## Usage [↩](#nav)

```console
qsv geocode suggest [--formatstr=<string>] [options] <column> [<input>]
qsv geocode suggestnow [options] <location>
qsv geocode reverse [--formatstr=<string>] [options] <column> [<input>]
qsv geocode reversenow [options] <location>
qsv geocode countryinfo [options] <column> [<input>]
qsv geocode countryinfonow [options] <location>
qsv geocode iplookup [options] <column> [<input>]
qsv geocode iplookupnow [options] <location>
qsv geocode opencage [--formatstr=<string>] [options] <column> [<input>]
qsv geocode opencagenow [options] <location>
qsv geocode geoclient [--formatstr=<string>] [options] <column> [<input>]
qsv geocode geoclientnow [options] <location>
qsv geocode census [--formatstr=<string>] [options] <column> [<input>]
qsv geocode censusnow [options] <location>
qsv geocode index-load [--timeout=<seconds>] <index-file>
qsv geocode index-check
qsv geocode index-update [--languages=<lang>] [--cities-url=<url>] [--force] [--timeout=<seconds>]
qsv geocode index-reset [--timeout=<seconds>]
qsv geocode cache-clear [options]
qsv geocode cache-prune --older-than=<val> [options]
qsv geocode cache-info [options]
qsv geocode --help
```

<a name="arguments"></a>

## Arguments [↩](#nav)

| &nbsp;&nbsp;&nbsp;Argument&nbsp;&nbsp;&nbsp; | Description |
|----------|-------------|
| &nbsp;`<input>`&nbsp; | The input file to read from. If not specified, reads from stdin. |
| &nbsp;`<column>`&nbsp; | The column to geocode. Used by suggest, reverse & countryinfo subcommands. For suggest, it must be a column with a City string pattern. For reverse, it must be a column using WGS 84 coordinates in "lat, long" or "(lat, long)" format. For countryinfo, it must be a column with a ISO 3166-1 alpha-2 country code. For iplookup, it must be a column with an IP address or a URL. For opencage, it may be a free-form address OR a WGS 84 coordinate. For geoclient, it is the NYC location, BIN, BBL, street name or street code (see --endpoint). For census, it is a one-line US address or, with --reverse, a WGS 84 coordinate (with --params, the column the result goes in). Note that you can use column selector syntax to select the column, but only the first column will be used. See `select --help` for more information. |
| &nbsp;`<location>`&nbsp; | The location to geocode for suggestnow, reversenow, countryinfonow and iplookupnow subcommands. For suggestnow, its a City string pattern. For reversenow, it must be a WGS 84 coordinate. For countryinfonow, it must be a ISO 3166-1 alpha-2 code. For iplookupnow, it must be an IP address or a URL. For opencagenow, it must be an address OR a WGS 84 coordinate. For geoclientnow, it is a NYC location, BIN, BBL, street name or street code. For censusnow, it is a one-line US address or, with --reverse, a WGS 84 coordinate. |
| &nbsp;`<index-file>`&nbsp; | The alternate geonames index file to use. It must be a .rkyv file. For convenience, if this is set to a published population floor (15000 or 1000), it will download that prebuilt English-only Geonames index rkyv file from the qsv GitHub repo for the current qsv version and use it. Only used by the index-load subcommand. |

<a name="geocode-options"></a>

## Geocode Options [↩](#nav)

| &nbsp;&nbsp;&nbsp;&nbsp;&nbsp;Option&nbsp;&nbsp;&nbsp;&nbsp;&nbsp; | Type | Description | Default |
|--------|------|-------------|--------|
| &nbsp;`‑c,`<br>`‑‑new‑column`&nbsp; | string | Put the transformed values in a new column instead. Not valid when using the '%dyncols:' --formatstr option. |  |
| &nbsp;`‑r,`<br>`‑‑rename`&nbsp; | string | New name for the transformed column. |  |
| &nbsp;`‑‑country`&nbsp; | string | The comma-delimited, case-insensitive list of countries to filter for. Country is specified as a ISO 3166-1 alpha-2 (two-letter) country code. <https://en.wikipedia.org/wiki/ISO_3166-2> |  |

<a name="suggest-only-options"></a>

## Suggest Only Options [↩](#nav)

| &nbsp;&nbsp;&nbsp;&nbsp;&nbsp;Option&nbsp;&nbsp;&nbsp;&nbsp;&nbsp; | Type | Description | Default |
|--------|------|-------------|--------|
| &nbsp;`‑‑min‑score`&nbsp; | float | The minimum Jaro-Winkler distance score. | `0.8` |
| &nbsp;`‑‑admin1`&nbsp; | string | The comma-delimited, case-insensitive list of admin1s to filter for. Only a place inside one of them is returned. A value with no match inside them is left unchanged (or set to the invalid-result value), and the number of such values is reported on stderr. |  |

<a name="reverse-only-option"></a>

## Reverse Only Option [↩](#nav)

| &nbsp;&nbsp;&nbsp;&nbsp;&nbsp;Option&nbsp;&nbsp;&nbsp;&nbsp;&nbsp; | Type | Description | Default |
|--------|------|-------------|--------|
| &nbsp;`‑k,`<br>`‑‑k‑weight`&nbsp; | float | Use population-weighted distance for reverse subcommand. (i.e. nearest.distance - k * city.population) Larger values will favor more populated cities. The distance is in squared degrees, so use very small weights: 1e-9 only favors a much bigger city that is close by, and 1e-7 generally returns the main city of a metropolitan area. The 100 nearest cities are considered, so with much larger weights the result can be a big city that is far away. If not set (default), the population is not used and the nearest city is returned. |  |

<a name="opencage,-geoclient-&-census-options"></a>

## Opencage, Geoclient & Census Options [↩](#nav)

| &nbsp;&nbsp;&nbsp;&nbsp;&nbsp;Option&nbsp;&nbsp;&nbsp;&nbsp;&nbsp; | Type | Description | Default |
|--------|------|-------------|--------|
| &nbsp;`‑‑api‑key`&nbsp; | string | The API key for the opencage and geoclient subcommands. If set, it takes precedence over the QSV_OPENCAGE_API_KEY (opencage) or QSV_GEOCLIENT_API_KEY (geoclient) environment variable. Get a free OpenCage key at <https://opencagedata.com/users/sign_up>, or a Geoclient subscription key at <https://api-portal.nyc.gov>. |  |
| &nbsp;`‑‑rate‑limit`&nbsp; | integer | Maximum number of API requests per second. Defaults to 1 for opencage (its free trial allows 1 request/second, 2,500/day), 40 for geoclient (the public API allows 100/second per IP but only 2,500/minute, so 41.6/second sustained, and 500,000/day) and 5 for census (single-record lookups; batch uploads are paced separately). |  |
| &nbsp;`‑‑cache‑ttl`&nbsp; | integer | Time-to-live for the persistent on-disk result cache. A value of 0 disables time-based expiration (entries are cached indefinitely). Use --no-cache to disable caching entirely. | `1209600` |
| &nbsp;`‑‑no‑cache`&nbsp; | flag | Disable the persistent on-disk result cache. Duplicate queries within a run are still de-duplicated (for geoclient and census, within each --batch). |  |

<a name="opencage-only-options"></a>

## Opencage Only Options [↩](#nav)

| &nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;Option&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp; | Type | Description | Default |
|--------|------|-------------|--------|
| &nbsp;`‑‑reverse`&nbsp; | flag | Force reverse geocoding for opencage/opencagenow (treat the query as a "lat, long" WGS-84 coordinate). If not set, forward and reverse mode is auto-detected per row. For census/censusnow, &lt;column&gt; holds "lat, long" coordinates and the Census geographies at that point are returned. |  |
| &nbsp;`‑‑no‑annotations`&nbsp; | flag | Omit OpenCage annotations (timezone, currency, etc.) from the result and from %json output. |  |

<a name="geoclient-only-options"></a>

## Geoclient Only Options [↩](#nav)

| &nbsp;&nbsp;&nbsp;&nbsp;&nbsp;Option&nbsp;&nbsp;&nbsp;&nbsp;&nbsp; | Type | Description | Default |
|--------|------|-------------|--------|
| &nbsp;`‑‑endpoint`&nbsp; | string | The Geoclient lookup: search (default), bin, bbl, normalize, streetcode, address, addresspoint, intersection, place or blockface. See GEOCLIENT above. |  |
| &nbsp;`‑‑params`&nbsp; | string | Comma-separated Geoclient parameters for the structured endpoints, each "name={Column}" or "name=value", e.g. "houseNumber={HouseNo},street={Street},borough={Boro}". For search, only fixed options are allowed, e.g. "exactMatchMaxLevel=5". Also used by census to read an address from several columns: see CENSUS only options. |  |

<a name="census-only-options"></a>

## Census Only Options [↩](#nav)

| &nbsp;&nbsp;&nbsp;&nbsp;&nbsp;Option&nbsp;&nbsp;&nbsp;&nbsp;&nbsp; | Type | Description | Default |
|--------|------|-------------|--------|
| &nbsp;`‑‑benchmark`&nbsp; | string | The Census Geocoder benchmark (address ranges release). Default: Public_AR_Current. |  |
| &nbsp;`‑‑vintage`&nbsp; | string | The Census Geocoder vintage (geography release), e.g. Current_Current, Census2020_Current or ACS2026_Current. Default: Current_Current. |  |
| &nbsp;`‑‑census‑mode`&nbsp; | string | Whether to use the Census batch endpoints: auto   - (default) batch when the output only needs batch fields and at least 50 rows of a --batch still need a lookup. batch  - always batch. An output that needs more than the batch fields (e.g. %json) is an error. single - one request per location. The address parts for census --params are street, city, state and zip, e.g. "street={Street},city={City},state=NY". A street needs a zip, or a city and state. |  |

<a name="dynamic-formatting-options"></a>

## Dynamic Formatting Options [↩](#nav)

| &nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;Option&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp; | Type | Description | Default |
|--------|------|-------------|--------|
| &nbsp;`‑l,`<br>`‑‑language`&nbsp; | string | The language to use when geocoding. The language is specified as a ISO 639-1 code. Note that the Geonames index must have been built with the specified language using the `index-update` subcommand with the --languages option. If the language is not available, the first language in the index is used. | `en` |
| &nbsp;`‑‑invalid‑result`&nbsp; | string | The string to return when the geocode result is empty/invalid. If not set, the original value is used. |  |
| &nbsp;`‑j,`<br>`‑‑jobs`&nbsp; | integer | The number of jobs to run in parallel. When not set, the number of jobs is set to the number of CPUs detected. For geoclient and census, it is the number of requests in flight at once. |  |
| &nbsp;`‑b,`<br>`‑‑batch`&nbsp; | integer | The number of rows per batch to load into memory, before running in parallel. Set to 0 to load all rows in one batch. | `50000` |
| &nbsp;`‑‑timeout`&nbsp; | integer | Timeout for downloading Geonames cities index. Also applies to each Geonames source file downloaded when rebuilding the index with index-update, and to the prebuilt index downloaded by index-load and index-reset - raise it on slow connections. For opencage, geoclient and census, it is the timeout for each API request. | `120` |
| &nbsp;`‑‑cache‑dir`&nbsp; | string | The directory to use for caching the Geonames cities index and the persistent on-disk OpenCage, Geoclient and Census result caches. If the directory does not exist, qsv will attempt to create it. If the QSV_CACHE_DIR envvar is set, it will be used instead. The index file is named for the qsv release, so each upgrade downloads a new one. When it does, qsv deletes the index files of all but the 5 most recent releases found in this directory. | `~/.qsv-cache` |

<a name="cache-prune-only-option"></a>

## Cache-Prune Only Option [↩](#nav)

| &nbsp;&nbsp;&nbsp;&nbsp;&nbsp;Option&nbsp;&nbsp;&nbsp;&nbsp;&nbsp; | Type | Description | Default |
|--------|------|-------------|--------|
| &nbsp;`‑‑older‑than`&nbsp; | string | Delete OpenCage, Geoclient and Census cache entries older than this value. Accepts an absolute date/datetime (e.g. 2025-01-31) or a relative age with a unit suffix (s/m/h/d/w = seconds, minutes, hours, days or weeks; e.g. 30d, 2w, 48h). Required by the cache-prune subcommand. |  |

<a name="index-update-only-options"></a>

## Index-Update Only Options [↩](#nav)

| &nbsp;&nbsp;&nbsp;&nbsp;&nbsp;Option&nbsp;&nbsp;&nbsp;&nbsp;&nbsp; | Type | Description | Default |
|--------|------|-------------|--------|
| &nbsp;`‑‑languages`&nbsp; | string | The comma-delimited, case-insensitive list of languages to use when building the Geonames cities index. The languages are specified as Geonames language codes - the ISO 639-1 2-letter code where one exists (e.g. en,fr,de,es), else the ISO 639-2/3 code. See <https://download.geonames.org/export/dump/iso-languagecodes.txt> to look up codes and <https://download.geonames.org/export/dump/alternatenames/> for the supported language files. 253 languages are currently supported. If not set, the languages the current index was built with are used (en if there is no current index). Setting it to a different list than the current index's forces a rebuild. |  |
| &nbsp;`‑‑cities‑url`&nbsp; | string | The URL to download the Geonames cities file from. There are several available at <https://download.geonames.org/export/dump/>. cities500.zip   - cities with populations > 500; ~200k cities, 56mb cities1000.zip  - population > 1000; ~140k cities, 44mb cities5000.zip  - population > 5000; ~53k cities, 21mb cities15000.zip - population > 15000; ~26k cities, 13mb Note that the more cities are included, the larger the local index file will be, lookup times will be slower, and the search results will be different. For convenience, if this is set to 500, 1000, 5000 or 15000, it will be converted to a geonames cities URL. If not set, the cities file the current index was built from is used (cities15000.zip if there is no current index). Setting it to a different URL than the current index's forces a rebuild. |  |
| &nbsp;`‑‑force`&nbsp; | flag | Force update the Geonames cities index. If not set, qsv will check if there are updates available at Geonames.org before updating the index. With --force, the index is built even if there is no current index. |  |

<a name="common-options"></a>

## Common Options [↩](#nav)

| &nbsp;&nbsp;&nbsp;&nbsp;&nbsp;Option&nbsp;&nbsp;&nbsp;&nbsp;&nbsp; | Type | Description | Default |
|--------|------|-------------|--------|
| &nbsp;`‑h,`<br>`‑‑help`&nbsp; | flag | Display this message |  |
| &nbsp;`‑o,`<br>`‑‑output`&nbsp; | string | Write output to &lt;file&gt; instead of stdout. |  |
| &nbsp;`‑d,`<br>`‑‑delimiter`&nbsp; | string | The field delimiter for reading CSV data. Must be a single character. (default: ,) |  |
| &nbsp;`‑p,`<br>`‑‑progressbar`&nbsp; | flag | Show progress bars. Will also show the cache hit rate upon completion. Not valid for stdin. |  |

---
**Source:** [`src/cmd/geocode.rs`](https://github.com/dathere/qsv/blob/master/src/cmd/geocode.rs)
| **[Table of Contents](TableOfContents.md)** | **[README](../../README.md)**
