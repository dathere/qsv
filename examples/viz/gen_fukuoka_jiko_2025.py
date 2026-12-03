#!/usr/bin/env python3
"""Build examples/viz/fukuoka_jiko_2025.csv: Fukuoka Prefecture's 2025 injury road accidents.

Source: 福岡県 「２０２５年交通事故情報」 on BODIK ODCS, a CKAN portal that hosts open data for
Kyushu prefectures and municipalities.
  dataset   https://data.bodik.jp/dataset/400009_2025
  resource  80a4b6f0-fd5f-42c4-9faf-854ed1330f0d (r7.1-12.csv, the full-year CSV)
  licence   CC BY 4.0 -- attribution: 福岡県 (Fukuoka Prefecture)
  retrieved 2026-12-02 (resource last_modified 2026-05-20)

The download URL is resolved through CKAN's `resource_show` action rather than hard-coded, so
the provenance recorded here is the portal's own resource id.

Transformations, and nothing else:
  * CP932 (Shift_JIS) -> UTF-8.
  * keep the rows whose 発生年月日 falls in 2025. The resource is the 2025 RECORDING year, so it
    also carries ~980 accidents that occurred in 2022-2024 and were recorded late.
  * 発生年月日 YYYYMMDD -> YYYY-MM-DD, and 発生時 "07" -> 7.
  * blank 死者数 / 負傷者数 -> 0 (blank means none in this file).
  * trailing spaces stripped from the coordinates.
  * 17 of the source's columns kept, headers unchanged (Japanese).

December looks thin (857 accidents against ~1,400 in other months) because the source is
organised by recording year: late-December accidents land in the next year's file, just as this
one holds 674 from December 2024. It is not a download problem.
"""
import csv
import io
import json
import os
import sys
import urllib.request

CKAN = "https://data.bodik.jp/api/3/action/resource_show?id="
RESOURCE_ID = "80a4b6f0-fd5f-42c4-9faf-854ed1330f0d"
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "fukuoka_jiko_2025.csv")
KEEP = ["事故内容", "発生年月日", "発生時", "発生曜日", "発生場所市区町村", "道路形状", "事故類型",
        "当事者種別（当事者A）", "年齢（当事者A）", "当事者種別（当事者B）", "年齢（当事者B）",
        "昼夜", "天候", "死者数", "負傷者数", "発生場所緯度", "発生場所経度"]


def fetch(url):
    req = urllib.request.Request(url, headers={"User-Agent": "qsv-gallery"})
    with urllib.request.urlopen(req, timeout=120) as resp:
        return resp.read()


def main():
    meta = json.loads(fetch(CKAN + RESOURCE_ID))
    if not meta.get("success"):
        sys.exit(f"resource_show failed: {meta.get('error')}")
    raw = fetch(meta["result"]["url"]).decode("cp932")
    n = 0
    with open(OUT, "w", encoding="utf-8", newline="") as out:
        w = csv.writer(out, lineterminator="\n")
        w.writerow(KEEP)
        for row in csv.DictReader(io.StringIO(raw, newline="")):
            d = row["発生年月日"]
            if not d.startswith("2025"):
                continue
            row["発生年月日"] = f"{d[:4]}-{d[4:6]}-{d[6:]}"
            row["発生時"] = str(int(row["発生時"]))
            row["死者数"] = row["死者数"] or "0"
            row["負傷者数"] = row["負傷者数"] or "0"
            row["発生場所緯度"] = row["発生場所緯度"].strip()
            row["発生場所経度"] = row["発生場所経度"].strip()
            w.writerow([row[k] for k in KEEP])
            n += 1
    print(f"wrote {n} rows to {OUT}")


if __name__ == "__main__":
    main()
