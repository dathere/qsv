#!/usr/bin/env python3
"""Build examples/viz/strassenbaeume_altona.csv: Hamburg's street trees in the Altona district.

Source: "Straßenbaumkataster Hamburg" on the Hamburg Transparenzportal, a CKAN portal.
  dataset   https://suche.transparenz.hamburg.de/dataset/strassenbaumkataster-hamburg33
            (CKAN package id 20a74096-c6a1-446f-9fc9-c25c1763aa89)
  resource  c8ce26ea-4732-4d88-9eb9-ad9d892b5617, "Download Straßenbaumkataster Hamburg (CSV)"
  licence   Datenlizenz Deutschland - Namensnennung - 2.0 (dl-de/by-2-0)
            attribution: Freie und Hansestadt Hamburg, Behörde für Umwelt, Klima, Energie und
            Agrarwirtschaft (BUKEA)
  retrieved 2026-12-02 (snapshot data year 2025)

The Transparenzportal harvests a new package (…-hamburg33, …-hamburg34, …) for each update, and
its resource URLs point into a versioned archive (`…_snap_10.zip`), so ARCHIVE_URL below is a
fixed snapshot rather than a moving "latest".

Transformations, and nothing else:
  * read the WGS84 file of the archive (EPSG:4326), `;`-delimited, UTF-8 with BOM.
  * keep the rows whose `bezirk` is Altona (23,253 of the city's 229,013 trees).
  * `geom` "MULTIPOINT (lon lat)" -> `breitengrad` / `laengengrad`. A row without a parseable
    point is dropped and counted in the script's output (none were in the 2026-12-02 snapshot).
  * keep 7 attribute columns; German genus/species names are used rather than Latin ones.

Planting years are as published, including a handful of obvious data-entry errors (1720,
2104); they are left in rather than silently corrected.
"""
import csv
import io
import os
import re
import urllib.request
import zipfile

ARCHIVE_URL = ("https://archiv.transparenz.hamburg.de/hmbtgarchive/HMDK/"
               "strassenbaumkataster_csv_243190_snap_10.zip")
MEMBER = "de_hh_up_strassenbaumkataster_EPSG_4326.csv"
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "strassenbaeume_altona.csv")
HEADER = ["gattung", "art", "pflanzjahr", "kronendurchmesser", "stammumfang", "strasse",
          "stadtteil", "breitengrad", "laengengrad"]
POINT = re.compile(r"MULTIPOINT \(([-\d.]+) ([-\d.]+)\)")


def main():
    req = urllib.request.Request(ARCHIVE_URL, headers={"User-Agent": "qsv-gallery"})
    with urllib.request.urlopen(req, timeout=300) as resp:
        archive = zipfile.ZipFile(io.BytesIO(resp.read()))
    text = archive.read(MEMBER).decode("utf-8-sig")
    n = dropped = 0
    with open(OUT, "w", encoding="utf-8", newline="") as out:
        w = csv.writer(out, lineterminator="\n")
        w.writerow(HEADER)
        for row in csv.DictReader(io.StringIO(text, newline=""), delimiter=";"):
            if row["bezirk"] != "Altona":
                continue
            m = POINT.fullmatch(row["geom"].strip())
            if not m:
                dropped += 1
                continue
            w.writerow([row["gattung_deutsch"], row["art_deutsch"], row["pflanzjahr"],
                        row["kronendurchmesser"], row["stammumfang"], row["strasse"],
                        row["stadtteil"], m[2], m[1]])
            n += 1
    print(f"wrote {n} rows to {OUT}; dropped {dropped} Altona rows without a parseable point")


if __name__ == "__main__":
    main()
