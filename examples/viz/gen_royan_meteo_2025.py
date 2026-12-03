#!/usr/bin/env python3
"""Build examples/viz/royan_meteo_2025.csv: hourly weather and sea-state readings at the port of Royan.

Source: "Données météo du port de Royan" on data.agglo-royan.fr, the CKAN portal of the
Communauté d'Agglomération Royan Atlantique.
  dataset   https://data.agglo-royan.fr/dataset/datas-port-royan
            (CKAN package id 2b47fa06-eddf-4373-a5ad-81f1923fbb22)
  resource  a42e636c-09c2-4df1-82a9-a718a4a91117, the 2025 file (10-minute readings)
  publisher Syndicat Mixte Portuaire Estuaire Royan Océan La Palmyre
  licence   Licence Ouverte / Open Licence (Etalab)
  retrieved 2026-12-02

The portal adds one CSV resource per year. The 2025 resource stops at 2025-11-06 08:20: the
station then went quiet until 2026-02-12, which is where the next (live) resource resumes.
The download URL is resolved through CKAN's `resource_show` action.

Transformations, and nothing else:
  * keep the on-the-hour readings (minute 00): 6,488 of the 39,097 rows.
  * sort ascending by time (the source is newest-first).
  * "Pas de données disponibles" -> blank.
  * headers unchanged (French, as published -- including "Vitesse de vent (... en m)",
    whose unit the source does not state more precisely).
"""
import csv
import io
import json
import os
import sys
import urllib.request

CKAN = "https://data.agglo-royan.fr/api/3/action/resource_show?id="
RESOURCE_ID = "a42e636c-09c2-4df1-82a9-a718a4a91117"
NA = "Pas de données disponibles"
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "royan_meteo_2025.csv")


def fetch(url):
    # the portal answers urllib's default User-Agent with 403
    req = urllib.request.Request(url, headers={"User-Agent": "curl/8 (qsv-gallery)"})
    with urllib.request.urlopen(req, timeout=120) as resp:
        return resp.read()


def main():
    meta = json.loads(fetch(CKAN + RESOURCE_ID))
    if not meta.get("success"):
        sys.exit(f"resource_show failed: {meta.get('error')}")
    rows = csv.reader(io.StringIO(fetch(meta["result"]["url"]).decode("utf-8"), newline=""))
    header = next(rows)
    hourly = sorted((r for r in rows if r and r[0][14:16] == "00"), key=lambda r: r[0])
    with open(OUT, "w", encoding="utf-8", newline="") as out:
        w = csv.writer(out, lineterminator="\n")
        w.writerow(header)
        for r in hourly:
            w.writerow(["" if v == NA else v for v in r])
    print(f"wrote {len(hourly)} rows to {OUT}")


if __name__ == "__main__":
    main()
