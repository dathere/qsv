#!/usr/bin/env python3
"""Build examples/viz/hk_marine_wq_2025.csv: Hong Kong's 2025 marine water quality samples.

Source: 环境保护署 (Environmental Protection Department) 「过去海水水质数据 (简体中文版)」 on
DATA.GOV.HK, the Hong Kong Government's CKAN portal. EPD publishes the file in Simplified Chinese
itself; nothing here is translated.
  dataset   https://data.gov.hk/sc-data/dataset/hk-epd-marineteam-marine-water-quality-historical-data-sc
  resource  7d98f0f7-387c-415d-84da-160c02635d43 (海水水质数据 2025 (简体中文版))
  stations  CSDI Portal WFS, dataset epd_rcd_1631502576516_76070
            (过去海水水质数据 - 空间数据), one WGS84 point per monitoring station
  terms     DATA.GOV.HK and CSDI Portal terms and conditions: free use, including commercial,
            with attribution -- source: 香港特别行政区政府 (Government of the HKSAR), 环境保护署,
            DATA.GOV.HK and the CSDI Portal
  retrieved 2026-12-03

The CSV download URL is resolved through CKAN's `resource_show` action rather than hard-coded, so
the provenance recorded here is the portal's own resource id.

Transformations, and nothing else:
  * UTF-8 BOM dropped.
  * 13 of the source's 24 measures kept, plus 水质管制区, 监测站, 日期 and 深度 (headers unchanged,
    including the publisher's 大肠桿菌 and 酸硷值). 样本编号 is dropped: it is 1 on every row.
  * below-detection values ("<x") are replaced by their detection limit x, so a mean over such a
    column is an UPPER BOUND. In the kept columns this touches 大肠桿菌 (1,011 "<1" and one "<10",
    i.e. no colonies found), 叶绿素-a (21), 悬浮固体 (13), 总磷 (10) and 无机氮 (4). The other
    eight kept measures have no censored values; the source's most-censored measures (非离子氨氮,
    亚硝酸盐氮, 粪大肠菌群, 脱镁色素, 五天生化需氧量 ...) are among those dropped.
  * 纬度 / 经度 joined from the CSDI station points on 监测站 (all 94 stations match; a station
    missing from the WFS is a hard error, not a silently unmapped row).
"""
import csv
import io
import json
import os
import sys
import urllib.request

CKAN = "https://data.gov.hk/sc-data/api/3/action/resource_show?id="
RESOURCE_ID = "7d98f0f7-387c-415d-84da-160c02635d43"
WFS = ("https://portal.csdi.gov.hk/server/services/common/epd_rcd_1631502576516_76070/MapServer/"
       "WFSServer?service=wfs&version=2.0.0&request=GetFeature"
       "&typenames=csdi:HistoricalMarineWaterQualityData&outputFormat=geojson&srsName=EPSG:4326")
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "hk_marine_wq_2025.csv")
KEEP = ["水质管制区", "监测站", "日期", "深度",
        "温度 (摄氏)", "盐度 (psu)", "酸硷值", "溶解氧 (毫克/升)", "溶解氧饱和百分率 (百分率)",
        "透明度 (米)", "混浊度 (NTU)", "悬浮固体 (毫克/升)", "叶绿素-a (微克/升)",
        "总氮 (毫克/升)", "无机氮 (毫克/升)", "总磷 (毫克/升)", "大肠桿菌 (菌落数/100毫升)"]
LAT, LON = "纬度", "经度"


def fetch(url):
    req = urllib.request.Request(url, headers={"User-Agent": "qsv-gallery"})
    with urllib.request.urlopen(req, timeout=120) as resp:
        return resp.read()


def main():
    meta = json.loads(fetch(CKAN + RESOURCE_ID))
    if not meta.get("success"):
        sys.exit(f"resource_show failed: {meta.get('error')}")
    raw = fetch(meta["result"]["url"]).decode("utf-8-sig")

    points = {}
    for f in json.loads(fetch(WFS))["features"]:
        lon, lat = f["geometry"]["coordinates"]
        points[f["properties"]["A_Station"]] = (f"{lat:.6f}", f"{lon:.6f}")

    n = censored = 0
    with open(OUT, "w", encoding="utf-8", newline="") as out:
        w = csv.writer(out, lineterminator="\n")
        w.writerow(KEEP + [LAT, LON])
        for row in csv.DictReader(io.StringIO(raw, newline="")):
            station = row["监测站"]
            if station not in points:
                sys.exit(f"station {station!r} has no CSDI point")
            vals = []
            for k in KEEP:
                v = row[k].strip()
                if v.startswith("<"):
                    v = v[1:]
                    censored += 1
                vals.append(v)
            w.writerow(vals + list(points[station]))
            n += 1
    print(f"wrote {n} samples ({censored} below-detection values set to their limit) to {OUT}")


if __name__ == "__main__":
    main()
