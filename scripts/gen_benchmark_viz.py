#!/usr/bin/env python3
"""Regenerate benchmarks/index.html — an interactive `qsv viz` benchmark Data Schematic.

This dogfoods qsv itself: it reads the CSVs that `scripts/benchmarks.sh` produces
in `scripts/results/`, shapes them with qsv (`search`/`sort`/`slice`/`sqlp`/`luau`),
renders each chart with `qsv viz`, and assembles them into one page under
`benchmarks/` that is deployed to GitHub Pages by `viz-gallery-pages.yml`
(https://dathere.github.io/qsv/benchmarks/).

The Data Schematic doubles as a `viz` showcase: it spans bar, grouped-bar, line, heatmap,
treemap, box and scatter-bubble traces, each chosen to fit its story. Every `qsv viz`
run sets QSV_VIZ_CDN=1 (plotly loaded from CDN, so the committed HTML stays small) and
QSV_VIZ_NO_COMPRESS=1 (plain-text output).

Usage (from the repo root), after a fresh benchmark run updates scripts/results/:

    cargo build --bin qsv -F all_features
    python3 scripts/gen_benchmark_viz.py
    git add benchmarks && git commit   # Pages redeploys on push to master

Set QSV_BIN to point at a specific binary; otherwise target/{debug,release}/qsv or a
`qsv` on PATH is used.

A static PNG (benchmarks/hero.png) for the Wiki thumbnail — the "long view" chart — is a
best-effort headless-Chrome screenshot of benchmarks/trend.html (set BROWSER_PATH for a
non-default Chrome/Chromium); it's skipped gracefully if no browser is found.

Publishing the Wiki "Benchmarks" page is a separate MANUAL step (the wiki is its own
repo and interactive Plotly can't render in wiki markdown, which strips <script>):

    git clone https://github.com/dathere/qsv.wiki.git
    # copy benchmarks/Benchmarks.wiki.md (a ready-to-use starter page is written there)
    cp benchmarks/Benchmarks.wiki.md qsv.wiki/Benchmarks.md
    git -C qsv.wiki add Benchmarks.md && git -C qsv.wiki commit && git -C qsv.wiki push

NOTE on the historical trend/heatmap: cross-version numbers are NOT strictly
apples-to-apples — commands gain features over time (see scripts/results/README.md),
so the Data Schematic carries that caveat prominently. The trend line spans the FULL release
history and draws each command TWICE — its plain scan and its `_index` variant as separate
series on a log axis — so the index advantage reads release by release (search/searchset only
gained index support at 10.0.0, so those two `_index` lines start there). The heatmap keeps a
recent window for legibility and is the only chart that still folds a command's variants into
one line via merge_index(). `count` is excluded from the shared-scale throughput charts (it
just reads the row count from the .idx — tens of millions of "records/sec") but appears in
the per-row-normalized heatmap.
"""
import csv
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import textwrap
from html import escape as html_escape

SCRIPTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(SCRIPTS)
RESULTS = os.path.join(SCRIPTS, "results")
OUT = os.path.join(REPO, "benchmarks")
LATEST = os.path.join(RESULTS, "latest_results.csv")
HISTORY = os.path.join(RESULTS, "benchmark_results.csv")
RUN_INFO = os.path.join(RESULTS, "latest_run_info.tsv")

# Recent-release window for the heatmap (the trend line uses the FULL history).
HEATMAP_VERSIONS = 15

PAGES_URL = "https://dathere.github.io/qsv/benchmarks/"
# Deep-link base for the per-chart "see the qsv viz command" shortcut (line range appended).
SOURCE_URL = "https://github.com/dathere/qsv/blob/master/scripts/gen_benchmark_viz.py"

# Index-advantage chart: commands whose _index variant is a decisive win. Genuinely flat pairs
# stay out — an index barely helps a streaming command (sample_100000, exclude and
# frequency_sorted all sit at ~1.0x). validate was one of those for most of its history (~1.06x
# from launch through 22.0.1) and joined once #4508/#4509 — which took the serde_json::Value
# conversion out of the batch-parallel validation path — roughly doubled its indexed throughput
# (2.28x at 23.0.1). It was dropped again at 24.0.0: the plain scan caught up (~2x faster), so
# the pair fell back to 1.24x — a real win for everyone, but no longer an index story.
INDEX_PAIR_COMMANDS = ["stats", "frequency", "search", "searchset", "tojsonl"]
# Full-history trend: each marquee command's PLAIN and `_index` variant as SEPARATE series, so
# the index advantage reads release by release. Each entry below is expanded to `<name>` and
# `<name>_index` by prep_trend(). stats is represented by its heavier `--everything` pass.
# search/searchset only gained index support at 10.0.0, so those two `_index` lines start there;
# validate's pair ran together (~1x) for most of its history; its index gap opened at 23.0.x and
# narrowed again at 24.0.0 when the plain scan caught up.
TREND_PAIRS = ["stats_everything", "frequency", "search", "searchset", "validate"]
# Heatmap: marquee commands shown with their index variant wherever it exists, folded into one
# line per command by merge_index() (the base variant is used before index support was added).
# `count` is in the heatmap only (per-row normalized); it's excluded from the trend line and
# the shared-scale charts because its ~90M "records/sec" index read would squash everything.
HEATMAP_NAMES = ["count", "stats", "frequency", "search", "searchset"]
# Flagship deep-dives: variant sets whose growth-since-first-release shows throughput held (or
# improved) even as the flagship commands gained features over ~60 releases.
STATS_GROWTH = ["stats", "stats_index", "stats_everything", "stats_everything_index"]
FREQ_GROWTH = ["frequency", "frequency_index", "frequency_no_limit", "frequency_sorted"]
# validate deep-dive: full JSON-Schema validation (base + index) vs the fast no-schema
# structural path (base + index). no_schema runs ~3x faster in absolute terms, but each series
# is normalized to its own launch, so the growth trajectories are directly comparable.
VALIDATE_GROWTH = ["validate", "validate_index", "validate_no_schema", "validate_no_schema_index"]
# moarstats deep-dive: the four bivariate variants — base and --advanced, each in the default
# and --bivariate-stats all battery — every one normalized to its own launch. The two UNIVARIATE
# variants (moarstats_index, moarstats_advanced_index) are omitted because their benchmark numbers
# don't reflect real throughput: moarstats persists its computed columns into the .stats.csv and
# skips any statistic whose column is already present (the column_exists guard in
# src/cmd/moarstats.rs), so the suite's repeated timed runs short-circuit the scan and report a
# nominal ~90-100M recs/sec of skipped work (above GROWTH_CEILING, so prep_growth drops them anyway).
# The univariate paths DO scan the original CSV (outliers always; kurtosis/Gini/Atkinson/entropy
# under --advanced); only the separate bivariate computation is redone every run, so the bivariate
# variants are the ones with a real per-row story. That ~90M scale is also why moarstats stays out of
# TREND_PAIRS (it would squash the trend's shared axis like count) — a deep-dive-only feature.
MOARSTATS_GROWTH = ["moarstats_bivariate_index", "moarstats_advanced_bivariate_index",
                    "moarstats_bivariate_all_index", "moarstats_advanced_bivariate_all_index"]
# "Index superpowers": commands whose index win is not just skipping the opening scan but doing
# an order of magnitude less work — seeking straight to the wanted rows (slice, sample) or reusing
# cached statistics (schema). Shown as a speedup FACTOR so the biggest multiple reads as the
# tallest bar, which an absolute axis would bury under slice's larger raw throughput. Which command
# leads shifts between releases (schema led at 78x once, slice_one_middle does now), so the prose
# reads the leader from the data rather than naming one here.
SUPERPOWER_COMMANDS = ["schema", "slice_one_middle", "slice_last_1k", "slice_last_1k_json",
                       "sample_10", "sample_1000", "frequency_ignorecase"]
# Command families with several benchmarks each → readable per-family box.
FAMILY_BOX = ["apply", "exclude", "frequency", "luau", "sample", "search", "slice",
              "split", "sqlp", "stats", "tojsonl", "validate"]
# Deltas beyond this magnitude are treated as measurement variance / changed-benchmark
# artifacts (see README caveat) and dropped from the change charts so they stay readable.
DELTA_CLAMP = 100.0
# Plausibility ceiling for the normalized flagship growth charts: any non-`count` command
# reporting more than this many recs/sec is a glitch run (only count's .idx read exceeds it),
# and an unfiltered upward spike would rescale the whole normalized chart. See prep_growth.
GROWTH_CEILING = 10_000_000

# A caveat about ONE release's deltas, gated on the release it describes so it retires itself on the
# next run rather than quietly becoming a false claim about newer numbers. Set to None (or bump the
# version and rewrite) when a newer run supersedes it. Standing behaviour does NOT belong here — it
# goes in the affected chart's own description, which every future run keeps rendering.
RELEASE_NOTE_VERSION = "25.0.0"
_PR = "https://github.com/dathere/qsv/pull/"
RELEASE_NOTE_HTML = (
    " <b>25.0.0 — PGO is back.</b> The Apple Silicon prebuilt is profile-guided again "
    f'(<a href="{_PR}4757">#4757</a>), and the median benchmark held level with 24.0.0. '
    "<code>sortcheck_unsorted</code> is back to ~11 ms, and <code>split_chunks_index_j1</code> and "
    "<code>stats_index</code> are back in their 23.0.1 range. <code>extdedup</code> and "
    "<code>snappy_compress</code> did not recover. They are still 19-31% slower than on 23.0.1. "
    f'The big wins: <code>writestat</code> is 35-50x faster (<a href="{_PR}4747">#4747</a>, which takes '
    f'column types from the stats cache instead of Polars inference). Polars 2.0 (<a href="{_PR}4760">#4760</a>) makes '
    "<code>pivotp</code> ~5x, <code>joinp</code> ~2.6x and plain <code>sqlp</code> ~2x faster. CSV &rarr; GeoJSON "
    f'<code>geoconvert</code> is ~3x faster now that it streams (<a href="{_PR}4800">#4800</a>), and '
    f'<code>template</code> is 21% faster on MiniJinja 3.0 (<a href="{_PR}4785">#4785</a>). On the other side, '
    "<code>count</code> and <code>flatten</code> slowed 13-17%. The 19 benchmarks new in suite 9.9.0 have no "
    "earlier baseline, so they don't appear in the change charts. <b>The sqlp_format_*, "
    "sqlp_lowmemory, sqlp_nooptimizations and sqlp_tryparsedates* benchmarks have no 25.0.0 "
    "numbers:</b> a schema cache leaked from another benchmark, so their runs timed a "
    f'cached-schema read (<a href="{_PR}4812">#4812</a>). Those rows were removed and will be '
    "back on the next run. Historical rows too fast to be real were removed for good: a full "
    "scan of the 520 MB file in under 0.1 s for <code>sqlp</code> and <code>frequency</code>, "
    f'or geocoding 1M rows in under 0.2 s (<a href="{_PR}4823">#4823</a>).')
RELEASE_NOTE_MD = (
    "\n> [!NOTE]\n"
    f"> **25.0.0 — PGO is back.** The Apple Silicon prebuilt is profile-guided again ([#4757]({_PR}4757)),\n"
    "> and the median benchmark held level with 24.0.0. `sortcheck_unsorted` is back to ~11 ms, and\n"
    "> `split_chunks_index_j1` and `stats_index` are back in their 23.0.1 range. `extdedup` and\n"
    "> `snappy_compress` did not recover. They are still 19-31% slower than on 23.0.1. The big wins:\n"
    f"> `writestat` is 35-50x faster ([#4747]({_PR}4747), which takes column types from the stats cache\n"
    f"> instead of Polars inference). Polars 2.0 ([#4760]({_PR}4760)) makes `pivotp` ~5x, `joinp` ~2.6x\n"
    "> and plain `sqlp` ~2x faster. CSV → GeoJSON `geoconvert` is ~3x faster now that it streams\n"
    f"> ([#4800]({_PR}4800)), and `template` is 21% faster on MiniJinja 3.0 ([#4785]({_PR}4785)). On the\n"
    "> other side, `count` and `flatten` slowed 13-17%. The 19 benchmarks new in suite 9.9.0 have no\n"
    "> earlier baseline, so they don't appear in the change charts.\n"
    ">\n"
    "> **The `sqlp_format_*`, `sqlp_lowmemory`, `sqlp_nooptimizations` and `sqlp_tryparsedates*`\n"
    "> benchmarks have no 25.0.0 numbers:** a schema cache leaked from another benchmark, so their runs\n"
    f"> timed a cached-schema read ([#4812]({_PR}4812)). Those rows were removed and will be back on the\n"
    "> next run. Historical rows too fast to be real were removed for good: a full scan of the 520 MB\n"
    "> file in under 0.1 s for `sqlp` and `frequency`, or geocoding 1M rows in under 0.2 s\n"
    f"> ([#4823]({_PR}4823)).\n")


def find_qsv():
    if os.environ.get("QSV_BIN"):
        return os.environ["QSV_BIN"]
    for rel in ("target/debug/qsv", "target/release/qsv"):
        cand = os.path.join(REPO, rel)
        if os.path.exists(cand):
            return cand
    found = shutil.which("qsv")
    if found:
        return found
    sys.exit("qsv binary not found: build it (cargo build --bin qsv -F all_features) or set QSV_BIN")


QSV = find_qsv()
TMP = tempfile.mkdtemp(prefix="benchviz_")


def tmp(name):
    return os.path.join(TMP, name)


def qsv(args, out, stdin=None):
    """Run `qsv <args>`, writing stdout to file `out`. `stdin` is an optional input file path.

    The subcommand's own input file (if any) is passed inside `args`; `stdin` is only for the
    piped stages that read from stdin. Returns `out` for easy chaining."""
    with open(out, "w", encoding="utf-8") as fh:
        fin = open(stdin, "r", encoding="utf-8") if stdin else None
        try:
            subprocess.run([QSV, *args], check=True, stdout=fh, stdin=fin,
                           stderr=subprocess.PIPE, text=True)
        except subprocess.CalledProcessError as e:
            sys.exit(f"qsv {' '.join(args)} failed:\n{e.stderr}")
        finally:
            if fin:
                fin.close()
    return out


def set_log_y(html, y_title):
    """Switch a rendered chart's y-axis to a log scale.

    `qsv viz`'s explicit subcommands take no log-axis flag (`--log-scale` is `smart`-only), so the
    plotly layout is patched after rendering. The match is anchored on the `--y-title` we passed, so
    it cannot hit another axis, and is asserted to fire exactly once — silently not matching would
    ship a linear chart that the prose describes as logarithmic.
    """
    title_json = json.dumps(y_title)
    old = f'"yaxis":{{"title":{{"text":{title_json}}}}}'
    if html.count(old) != 1:
        sys.exit(f"set_log_y: expected exactly 1 yaxis match for {y_title!r}, found "
                 f"{html.count(old)} — qsv viz's layout JSON changed; update this patch")
    return html.replace(old, f'"yaxis":{{"type":"log","title":{{"text":{title_json}}}}}')


def viz(subcmd, src, flags, slug, title, desc, log_y=False):
    """Render one chart to benchmarks/<slug>.html and return its figure descriptor."""
    out = os.path.join(OUT, f"{slug}.html")
    env = {**os.environ, "QSV_VIZ_CDN": "1", "QSV_VIZ_NO_COMPRESS": "1", "QSV_PROGRESSBAR": "0"}
    try:
        subprocess.run([QSV, "viz", subcmd, src, *flags, "-o", out],
                       check=True, capture_output=True, text=True, env=env)
    except subprocess.CalledProcessError as e:
        sys.exit(f"qsv viz {subcmd} ({slug}) failed:\n{e.stderr}")
    with open(out, encoding="utf-8") as fh:
        html = fh.read()
    if log_y:
        html = set_log_y(html, flags[flags.index("--y-title") + 1])
    with open(out, "w", encoding="utf-8") as fh:
        fh.write(inject_resize_reporter(html))
    return {"slug": slug, "title": title, "desc": desc}


# postMessage height reporter injected into each chart iframe so the parent page can size it
# exactly to its content (no inner scrollbar, no trailing whitespace). Mirrors examples/viz.
RESIZE_REPORTER_JS = (
    "<script>(function(){function r(){parent.postMessage("
    "{qsvVizHeight:document.documentElement.scrollHeight},\"*\");}"
    "addEventListener(\"load\",r);addEventListener(\"resize\",r);"
    "if(window.ResizeObserver)new ResizeObserver(r).observe(document.body);"
    "setTimeout(r,200);setTimeout(r,800);})();</script>")

RESIZE_LISTENER_JS = (
    "<script>addEventListener(\"message\",function(e){"
    "var h=e.data&&e.data.qsvVizHeight;if(typeof h!==\"number\")return;"
    "var f=document.getElementsByClassName(\"chart\");"
    "for(var i=0;i<f.length;i++)if(f[i].contentWindow===e.source){"
    "if(Math.abs(f[i].clientHeight-h)>1)f[i].style.height=h+\"px\";break;}});</script>")


# Attribution for the third-party software this Data Schematic loads. The benchmark charts are
# `qsv viz` output rendered with QSV_VIZ_CDN=1, so plotly.js is referenced from the version-pinned
# CDN rather than embedded; no DataTables drawer and no MapLibre basemap appear on these pages.
# Kept in step with `third_party_comment`/`third_party_footer` in src/cmd/viz.rs.
THIRD_PARTY_NOTICES_URL = "https://github.com/dathere/qsv/blob/master/THIRD_PARTY_NOTICES.md"
THIRD_PARTY_COMMENT = (
    "<!-- Third-party software used by this page:\n"
    "     plotly.js 3.7.0 - (c) 2012-2026 Plotly, Inc. - MIT\n"
    "       (bundles MapLibre GL JS - BSD-3-Clause)\n"
    f"     Full texts: {THIRD_PARTY_NOTICES_URL} -->"
)
THIRD_PARTY_STYLE = (
    "<style>\n"
    "  #qsv-credits { font-size: 11px; line-height: 1.6; text-align: center; padding: 10px 16px 12px; color: var(--qsv-geo-meta, #5b6673); }\n"
    "  #qsv-credits a, #qsv-credits a:visited { color: var(--qsv-link, #0a5fb4); text-decoration: none; }\n"
    "  #qsv-credits a:hover, #qsv-credits a:focus-visible { color: var(--qsv-link-hover, #084b8f); text-decoration: underline; }\n"
    "</style>"
)
THIRD_PARTY_FOOTER = (
    '<footer id="qsv-credits">'
    'Charts: <a href="https://plotly.com/javascript/" target="_blank" rel="noopener">plotly.js</a> (MIT)'
    f' &middot; <a href="{THIRD_PARTY_NOTICES_URL}" target="_blank" rel="noopener">notices</a>'
    "</footer>"
)


def inject_resize_reporter(html):
    html = re.sub(r"<script>[^<]*qsvVizHeight[^<]*</script>\n?", "", html)
    idx = html.rfind("</body>")
    if idx == -1:
        return html + RESIZE_REPORTER_JS
    return html[:idx] + RESIZE_REPORTER_JS + "\n" + html[idx:]


def read_run_info():
    with open(RUN_INFO, encoding="utf-8") as fh:
        rows = list(csv.DictReader(fh, delimiter="\t"))
    return rows[0] if rows else {}


def recent_versions(n):
    """The n most-recent distinct versions. benchmark_results.csv is newest-first, so take
    the first n distinct `version` values in file order."""
    seen, out = set(), []
    with open(HISTORY, encoding="utf-8") as fh:
        for row in csv.DictReader(fh):
            v = row["version"]
            if v not in seen:
                seen.add(v)
                out.append(v)
                if len(out) >= n:
                    break
    return out


def latest_with_prev_baseline():
    """LATEST restricted to benchmarks that also have a row for the previous release. A
    benchmark's `delta (%)` is measured against its last archived run, which for a benchmark that
    is new or was pruned for a release can be many releases back (e.g. the sqlp_format_* series vs
    15.0.1 in the 26.0.0 run) — charting that as "vs previous version" misattributes the gain."""
    vers = recent_versions(2)
    prev = vers[1] if len(vers) > 1 else None
    with open(HISTORY, encoding="utf-8") as fh:
        prev_names = {r["name"] for r in csv.DictReader(fh) if r["version"] == prev}
    out = tmp("latest_prev_baseline.csv")
    with open(LATEST, encoding="utf-8", newline="") as src, \
            open(out, "w", encoding="utf-8", newline="") as dst:
        reader = csv.DictReader(src)
        writer = csv.DictWriter(dst, fieldnames=reader.fieldnames)
        writer.writeheader()
        writer.writerows(r for r in reader if r["name"] in prev_names)
    return out


def alt(names):
    """A qsv regex alternation matching any of `names` exactly (dots escaped)."""
    return "^(" + "|".join(re.escape(x) for x in names) + ")$"


def latest_rps():
    """`{benchmark name: recs_per_sec}` for the current run, so a chart description can cite the
    real numbers instead of hardcoding figures that go stale the next time the suite runs."""
    vals = {}
    with open(LATEST, encoding="utf-8") as fh:
        for r in csv.DictReader(fh):
            try:
                vals[r["name"]] = float(r["recs_per_sec"])
            except (KeyError, ValueError):
                pass
    return vals


def millions(v):
    """Compact records/sec for prose: 1_046_025 -> "1.0M", 100_000_000 -> "100M"."""
    m = v / 1e6
    return f"{m:.0f}M" if m >= 10 else f"{m:.1f}M"


def release_note(info, fmt):
    """The release-specific caveat, or "" when it does not apply to the run being charted."""
    if RELEASE_NOTE_VERSION and info.get("version") == RELEASE_NOTE_VERSION:
        return RELEASE_NOTE_HTML if fmt == "html" else RELEASE_NOTE_MD
    return ""


# ---------------------------------------------------------------------------- data prep

def prep_index():
    # add `command` (name minus trailing _index) and `index_status`, then keep the marquee pairs
    f1 = qsv(["luau", "map", "command",
              'local n=name; if n:sub(-6)=="_index" then return n:sub(1,#n-6) else return n end',
              LATEST], tmp("idx1.csv"))
    f2 = qsv(["luau", "map", "index_status",
              '(name:sub(-6)=="_index") and "with index" or "no index"', f1], tmp("idx2.csv"))
    return qsv(["search", "-s", "command", alt(INDEX_PAIR_COMMANDS), f2], tmp("index.csv"))


def prep_count():
    # `count` on its own axis: with an index it reads the precomputed row count → effectively
    # instant (an order of magnitude or more over the plain scan), a range far too wide for the
    # shared charts.
    f = qsv(["search", "-s", "name", r"^count(_index)?$", LATEST], tmp("cnt0.csv"))
    return qsv(["luau", "map", "index_status",
                '(name:sub(-6)=="_index") and "with index" or "no index"', f], tmp("count.csv"))


def prep_superpowers():
    """CSV of `(command, speedup)` — the index speedup FACTOR for the seek/reuse-tier commands,
    sorted so the biggest multiple is the first (tallest) bar. Returns (path, sorted_rows) so the
    prose can cite the top multiples. Computed in Python because it needs each command's index vs
    non-index ratio, an awkward pivot to express in one qsv pass."""
    vals = latest_rps()
    rows = []
    for cmd in SUPERPOWER_COMMANDS:
        base, idx = vals.get(cmd), vals.get(cmd + "_index")
        if base and idx and base > 0:
            rows.append((cmd, idx / base))
    rows.sort(key=lambda r: -r[1])
    dst = tmp("superpowers.csv")
    with open(dst, "w", encoding="utf-8", newline="") as fh:
        w = csv.writer(fh)
        w.writerow(["command", "speedup"])
        for cmd, ratio in rows:
            w.writerow([cmd, f"{ratio:.1f}"])
    return dst, rows


def prep_sqlp():
    # schema-cache knob only — the *_vs_duckdb variants are a different (engine) comparison.
    f = qsv(["search", "-s", "name",
             r"^sqlp(_aggregations(_expensive)?(_use_schema_cache|_streaming)?)?$",
             LATEST], tmp("sqlp0.csv"))
    return qsv(["sort", "-s", "recs_per_sec", "-N", "-R", f], tmp("sqlp.csv"))


def merge_index(commands, dst):
    """Full-history long CSV `(command, version, tstamp, recs_per_sec)` where each command uses
    its `_index` variant for every release that has one, else the base variant — so a series
    stays continuous across the release where index support was added (the jump is the story)."""
    pat = "^(" + "|".join(re.escape(c) + "(_index)?" for c in commands) + ")$"
    f = qsv(["search", "-s", "name", pat, HISTORY], tmp("mi0.csv"))
    f = qsv(["luau", "map", "command",
             'local n=name; if n:sub(-6)=="_index" then return n:sub(1,#n-6) else return n end',
             f], tmp("mi1.csv"))
    f = qsv(["luau", "map", "has_index", '(name:sub(-6)=="_index") and 1 or 0', f], tmp("mi2.csv"))
    # One row per (command, version): prefer the index variant (has_index DESC), and among the
    # runs of the chosen variant take the LATEST (tstamp DESC) — not MAX(recs_per_sec), which on a
    # re-benchmarked release would report the fastest run rather than the current one.
    return qsv(["sqlp", f,
                "SELECT command, version, tstamp, recs_per_sec FROM ("
                "SELECT command, version, tstamp, recs_per_sec, ROW_NUMBER() OVER "
                "(PARTITION BY command, version ORDER BY has_index DESC, tstamp DESC) AS rn "
                "FROM _t_1) WHERE rn = 1 ORDER BY tstamp"], dst)


def prep_trend():
    """Full-history long CSV `(name, version, tstamp, recs_per_sec)`: every command in
    TREND_PAIRS as TWO series, its plain scan and its `_index` variant, so the index advantage is
    visible across releases instead of being folded into one merged line. NOT merge_index() —
    that strips the `_index` suffix, which would collapse each pair back into a single line.

    A release benchmarked more than once is collapsed to its LATEST run (not MAX(recs_per_sec),
    which on a re-benchmarked release would report the fastest run rather than the current one)."""
    names = [n for c in TREND_PAIRS for n in (c, f"{c}_index")]
    f = qsv(["search", "-s", "name", alt(names), HISTORY], tmp("trend_m.csv"))
    return qsv(["sqlp", f,
                "SELECT name, version, tstamp, recs_per_sec FROM ("
                "SELECT name, version, tstamp, recs_per_sec, ROW_NUMBER() OVER "
                "(PARTITION BY name, version ORDER BY tstamp DESC) AS rn "
                "FROM _t_1) WHERE rn = 1 ORDER BY tstamp"], tmp("trend.csv"))


def prep_heatmap(versions):
    f = merge_index(HEATMAP_NAMES, tmp("hm_m.csv"))
    f = qsv(["search", "-s", "version", alt(versions), f], tmp("hm1.csv"))
    # normalize each command to its own recent peak so between-command scale differences don't
    # wash out the per-command trajectory (the "relative to peak" story)
    return qsv(["sqlp", f,
                "SELECT command AS name, version, CAST(recs_per_sec AS DOUBLE) / "
                "MAX(CAST(recs_per_sec AS DOUBLE)) OVER (PARTITION BY command) AS rel FROM _t_1"],
               tmp("heatmap.csv"))


def prep_growth(names, dst):
    """Per variant, throughput normalized to its own first benchmarked release (=1.0), so the
    growth multiple is directly readable and unequal scales don't hide any series' trajectory.

    The historical data has occasional glitch rows — a benchmark that errored/short-circuited
    records an impossible recs_per_sec (e.g. frequency_sorted @ 6.0.1 = 52M/s, mean 18ms). On a
    normalized axis a single such spike flattens every real line, so drop physically-impossible
    rows: no non-`count` command approaches GROWTH_CEILING, and `count` is never in a growth set.
    Applied inside the WHERE so the =1.0 baseline is a real release, not a glitch.

    A release that was benchmarked more than once (the history has duplicate `(name, version)`
    rows) is collapsed to its LATEST run first, so the growth story is per-release, not per-run —
    the normalization and `last_rel()` see one point per version, not duplicated x-axis points."""
    f = qsv(["search", "-s", "name", alt(names), HISTORY], tmp("gr0.csv"))
    f = qsv(["sort", "-s", "tstamp", f], tmp("gr1.csv"))
    return qsv(["sqlp", f,
                "SELECT name, version, tstamp, CAST(recs_per_sec AS DOUBLE) / "
                "FIRST_VALUE(CAST(recs_per_sec AS DOUBLE)) OVER "
                "(PARTITION BY name ORDER BY tstamp) AS rel FROM ("
                "SELECT name, version, tstamp, recs_per_sec, ROW_NUMBER() OVER "
                "(PARTITION BY name, version ORDER BY tstamp DESC) AS rn FROM _t_1 "
                f"WHERE CAST(recs_per_sec AS DOUBLE) < {GROWTH_CEILING}) "
                "WHERE rn = 1 ORDER BY tstamp"], dst)


def prep_treemap():
    return qsv(["luau", "map", "family", 'name:match("^[^_]+")', LATEST], tmp("treemap.csv"))


def prep_gainers():
    f = qsv(["search", "-s", "delta (%)", r"^\d", latest_with_prev_baseline()], tmp("g0.csv"))  # positive deltas only
    # the *_vs_duckdb rows time DuckDB, not qsv: a DuckDB upgrade would show up as a qsv gain
    f = qsv(["search", "-v", "-s", "name", "_vs_duckdb$", f], tmp("g0b.csv"))
    # live calls to NYC's rate-limited Geoclient API: its delta is the network's, not qsv's
    f = qsv(["search", "-v", "-s", "name", "^geocode_geoclient_nocache$", f], tmp("g0c.csv"))
    f = qsv(["sort", "-s", "delta (%)", "-N", "-R", f], tmp("g1.csv"))
    return qsv(["slice", "--len", "15", f], tmp("gainers.csv"))


def prep_delta_box():
    f1 = qsv(["luau", "map", "family", 'name:match("^[^_]+")', latest_with_prev_baseline()],
             tmp("db0.csv"))
    f2 = qsv(["search", "-s", "family", alt(FAMILY_BOX), f1], tmp("db1.csv"))
    # the *_vs_duckdb rows time DuckDB, not qsv: their delta is DuckDB's run-to-run noise
    f2 = qsv(["search", "-v", "-s", "name", "_vs_duckdb$", f2], tmp("db1b.csv"))
    # drop rows with no delta or an out-of-range artifact delta
    f3 = qsv(["search", "-s", "delta (%)", r"^-?\d", f2], tmp("db2.csv"))
    return qsv(["luau", "filter",
                f'local d = tonumber(col["delta (%)"]); return d ~= nil and math.abs(d) <= {DELTA_CLAMP}',
                f3], tmp("delta_box.csv"))


# ---------------------------------------------------------------------------- assembly

PAGE_CSS = """
:root{--fg:#1f2733;--muted:#5b6673;--bg:#ffffff;--card:#fbfcfe;--border:#e6e9f0;--accent:#2a6df4}
*{box-sizing:border-box}
body{margin:0;font:15px/1.55 -apple-system,BlinkMacSystemFont,"Segoe UI",Roboto,Helvetica,Arial,sans-serif;
color:var(--fg);background:var(--bg)}
header{max-width:1180px;margin:0 auto;padding:34px 22px 8px}
h1{margin:0 0 6px;font-size:26px}
.sub{color:var(--muted);margin:0 0 16px}
.meta{display:flex;flex-wrap:wrap;gap:8px 18px;font-size:13px;color:var(--muted);
border:1px solid var(--border);background:var(--card);border-radius:8px;padding:12px 16px}
.meta b{color:var(--fg);font-weight:600}
.caveat{max-width:1180px;margin:16px auto 0;padding:12px 16px;font-size:13.5px;color:#7a5b00;
background:#fff8e6;border:1px solid #f2e2ad;border-radius:8px}
main{max-width:1180px;margin:0 auto;padding:8px 22px 60px}
section{margin-top:30px}
h2{font-size:19px;margin:0 0 4px;scroll-margin-top:12px}
h1{scroll-margin-top:12px}
a.anchor{color:var(--muted);text-decoration:none;font-weight:400;margin-left:.35em;opacity:0;
transition:opacity .12s}
h1:hover a.anchor,h2:hover a.anchor,a.anchor:focus-visible{opacity:1}
a.anchor:hover{color:var(--accent)}
@media (hover:none){a.anchor{opacity:.45}}
.desc{color:var(--muted);margin:0 0 12px;font-size:14px}
iframe.chart{width:100%;border:1px solid var(--border);border-radius:8px;height:420px;display:block;
background:var(--card)}
footer{max-width:1180px;margin:0 auto;padding:0 22px 50px;color:var(--muted);font-size:13px}
a{color:var(--accent)}
code{background:#eef1f6;border-radius:4px;padding:1px 5px;font-size:12.5px}
details.vizsrc{margin-top:10px;font-size:13px}
details.vizsrc summary{cursor:pointer;color:var(--accent);user-select:none;width:max-content}
details.vizsrc pre{overflow-x:auto;background:var(--card);border:1px solid var(--border);
border-radius:8px;padding:12px 14px;margin:10px 0 8px;font-size:12.5px;line-height:1.45;
font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,monospace}
details.vizsrc pre code{background:none;padding:0;font-size:inherit}
details.vizsrc .srclink{font-size:12.5px}
"""


def viz_source_blocks(slugs):
    """Map each chart slug → (dedented_snippet, start_lineno, end_lineno) for its
    `figs.append(viz(...))` block in this file's OWN source — powering the per-chart "see the qsv
    viz command" shortcut (inline snippet + a GitHub #L range). A slug appears as the literal
    `"<slug>", "` (quoted, then comma-quote for the title) only at its `viz()` call site, never in
    prose, so it uniquely locates the block; from that anchor walk back to the `figs.append(viz(`
    opener and forward to the block's closing `))` line."""
    with open(os.path.abspath(__file__), encoding="utf-8") as fh:
        lines = fh.read().splitlines()
    blocks = {}
    for slug in slugs:
        needle = f'"{slug}", "'
        anchor = next((i for i, ln in enumerate(lines) if needle in ln), None)
        if anchor is None:
            continue
        start = anchor
        while start >= 0 and "figs.append(viz(" not in lines[start]:
            start -= 1
        end = anchor
        while end < len(lines) and not lines[end].rstrip().endswith("))"):
            end += 1
        if start < 0 or end >= len(lines):
            continue
        snippet = textwrap.dedent("\n".join(lines[start:end + 1]))
        blocks[slug] = (snippet, start + 1, end + 1)  # 1-based, inclusive
    return blocks


def anchor_link(slug, title):
    """Hover-revealed permalink beside a heading. Anchors are keyed to the chart slug — not the
    heading text — so reworded titles don't break links people have already shared. The label
    names the section so a screen reader's link list doesn't read as N identical entries."""
    return (f"<a class=anchor href='#{slug}' "
            f"aria-label='Permalink to “{html_escape(title, quote=True)}”'>#</a>")


def build_index(figs, info):
    ver = info.get("version", "?")
    plat = info.get("platform", "?")
    cores = info.get("cores", "?")
    mem_bytes = info.get("mem", "")
    mem = f"{round(int(mem_bytes) / 2**30)} GiB" if mem_bytes.isdigit() else mem_bytes
    binfo = info.get("version_info", "")
    chip = ""
    m = re.search(r"(Apple [^-;)]+)", binfo)
    if m:
        chip = m.group(1).strip()

    parts = ["<!doctype html>", THIRD_PARTY_COMMENT,
             "<html lang=en><head><meta charset=utf-8>",
             "<meta name=viewport content='width=device-width,initial-scale=1'>",
             "<title>qsv benchmark Data Schematic</title>",
             f"<style>{PAGE_CSS}</style>{THIRD_PARTY_STYLE}</head><body>"]
    parts.append("<header>")
    parts.append(f"<h1 id=top>qsv benchmark Data Schematic"
                 f"{anchor_link('top', 'qsv benchmark Data Schematic')}</h1>")
    parts.append(f"<p class=sub>Interactive charts of the qsv benchmark suite, rendered with "
                 f"<code>qsv viz</code> — a live showcase of the command charting its own performance.</p>")
    meta = [f"<span><b>qsv</b> {html_escape(ver)}</span>",
            f"<span><b>Platform</b> {html_escape(plat)}</span>",
            f"<span><b>CPU</b> {html_escape(chip or '?')} ({html_escape(cores)} cores)</span>",
            f"<span><b>RAM</b> {html_escape(mem)}</span>",
            f"<span><b>Build</b> {html_escape(info.get('kind', '?'))}</span>",
            "<span><b>Dataset</b> NYC 311 — 1M rows × 41 cols (520 MB)</span>"]
    parts.append("<div class=meta>" + "".join(meta) + "</div>")
    parts.append("</header>")
    parts.append(
        "<div class=caveat><b>Read me first.</b> Throughput is records/sec = the rows a benchmark "
        "reads ÷ the mean of 3 runs (2 warmups) via hyperfine. That is the full 1M rows for almost "
        "every benchmark; <code>geoconvert_csv2geojsonl</code> (745,305 rows), <code>to_ods</code> "
        "(500,000), the <code>pragmastat_50k*</code> series (50,000) and the geoclient benchmarks "
        "(NYC addresses: <code>geocode_geoclient_cache</code> 100,000, "
        "<code>geocode_geoclient_nocache</code> 10,000) read a smaller or different dataset. "
        "<code>geocode_geoclient_nocache</code> makes live calls to NYC's Geoclient API, which qsv "
        "deliberately paces at about 40 requests/sec to stay under the API's quota, so its "
        "throughput is set by that rate limit, not by qsv's speed; "
        "<code>geocode_geoclient_cache</code> is the measure of qsv's own geocoding speed. "
        "Cross-version numbers are <b>not strictly "
        "apples-to-apples</b> — commands gain features over time, so a command's benchmark in an "
        "old release may do less work than today's. Read the historical charts (the trend, the "
        "flagship deep-dives and the heatmap) as broad trajectory, not exact speedup. "
        "<code>count</code> gets its own panel below (not the shared-scale charts) because with an "
        "index it just reads a stored row count (tens of millions of records/sec) and would flatten "
        "every other bar." + release_note(info, "html") + "</div>")
    src_blocks = viz_source_blocks([f["slug"] for f in figs])
    parts.append("<main>")
    for f in figs:
        parts.append("<section>")
        parts.append(f"<h2 id={f['slug']}>{html_escape(f['title'])}"
                     f"{anchor_link(f['slug'], f['title'])}</h2>")
        parts.append(f"<p class=desc>{html_escape(f['desc'])}</p>")
        parts.append(f"<iframe class=chart loading=lazy scrolling=no src='{f['slug']}.html'></iframe>")
        blk = src_blocks.get(f["slug"])
        if blk:
            snippet, start, end = blk
            parts.append(
                "<details class=vizsrc><summary>see the qsv viz command</summary>"
                f"<pre><code>{html_escape(snippet)}</code></pre>"
                f"<a class=srclink href='{SOURCE_URL}#L{start}-L{end}' target=_blank rel=noopener>"
                f"view on GitHub ↗ (gen_benchmark_viz.py, lines {start}–{end})</a></details>")
        parts.append("</section>")
    parts.append("</main>")
    parts.append(
        "<footer>Regenerated by <code>scripts/gen_benchmark_viz.py</code> from "
        "<code>scripts/results/*.csv</code>. Charts are interactive — hover for values, drag to zoom, "
        "use the toolbar to pan or download a PNG. Under each chart, "
        "<b>see the qsv viz command</b> reveals the exact <code>qsv viz</code> call that produced it. "
        f"Source benchmarks: <a href='https://github.com/dathere/qsv/blob/master/scripts/results/'>"
        "scripts/results</a>.</footer>")
    parts.append(RESIZE_LISTENER_JS)
    parts.append(THIRD_PARTY_FOOTER)
    parts.append("</body></html>")
    with open(os.path.join(OUT, "index.html"), "w", encoding="utf-8") as fh:
        fh.write("\n".join(parts))


WIKI_MD = """\
# Benchmarks

qsv's benchmark suite runs {total} benchmarks on a **1,000,000-row × 41-column, 520 MB**
sample of NYC's 311 data, timed with [hyperfine](https://github.com/sharkdp/hyperfine)
(2 warmups + 3 timed runs each). See
[`scripts/results/README.md`](https://github.com/dathere/qsv/blob/master/scripts/results/README.md)
for the methodology and the raw CSVs.
{release_note}
> Looking for the **full per-command timing tables**? See the classic
> [tabular benchmarks at qsv.dathere.com](https://qsv.dathere.com/benchmarks). This page is the
> interactive, visual companion to it.

## 📊 Interactive Data Schematic

**➡️ [Open the interactive benchmark Data Schematic]({url})**

The Data Schematic is rendered by qsv's own `viz` command and is fully interactive (hover for
values, zoom, download PNGs). It covers the with/without-index advantage, the `sqlp`
schema-cache knob, throughput across every release, deep-dives into four flagship
commands (`stats`, `frequency`, `validate` and `moarstats`) showing they grew features
without losing speed, and this release's biggest speedups.

[![qsv benchmark Data Schematic]({url}hero.png)]({url}#trend)

> **Note:** cross-version numbers are not strictly apples-to-apples — commands gain features
> over time. Treat the historical trend as a broad trajectory, not an exact speedup.

_Last generated for qsv {version} ({platform}). Regenerate with
`python3 scripts/gen_benchmark_viz.py` and copy this page's link — the Data Schematic itself
redeploys to GitHub Pages automatically on push to `master`._
"""


def write_wiki_stub(info, total):
    md = WIKI_MD.format(url=PAGES_URL, version=info.get("version", "?"),
                        platform=info.get("platform", "?"), total=total,
                        release_note=release_note(info, "md"))
    with open(os.path.join(OUT, "Benchmarks.wiki.md"), "w", encoding="utf-8") as fh:
        fh.write(md)


def find_chrome():
    """BROWSER_PATH (the same override `qsv viz` honors), the macOS app bundle, then PATH."""
    candidates = [os.environ.get("BROWSER_PATH"),
                  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
                  *(shutil.which(n) for n in ("google-chrome", "google-chrome-stable",
                                              "chromium", "chromium-browser", "chrome"))]
    return next((c for c in candidates if c and os.access(c, os.X_OK)), None)


def render_hero():
    """Best-effort static PNG (benchmarks/hero.png) for the Wiki thumbnail — a headless-Chrome
    screenshot of the rendered "long view" chart (trend.html). A screenshot rather than a
    `qsv viz ... -o hero.png` render, because the trend chart's log y-axis is patched into its HTML
    after rendering (see set_log_y) and `viz line` has no flag for it. Skipped gracefully when no
    Chrome/Chromium is found (the interactive Data Schematic never needs it)."""
    out = os.path.join(OUT, "hero.png")
    chrome = find_chrome()
    if not chrome:
        print("NOTE: skipped hero.png (no Chrome/Chromium found; set BROWSER_PATH)")
        return
    # 470 px tall stops just below the x-axis title, leaving out the page's notices footer.
    # trend.html loads plotly.js from its CDN, so the budget covers that fetch plus the render.
    cmd = [chrome, "--headless=new", "--disable-gpu", "--hide-scrollbars",
           "--window-size=1200,470", "--virtual-time-budget=15000", f"--screenshot={out}",
           "file://" + os.path.abspath(os.path.join(OUT, "trend.html"))]
    try:
        subprocess.run(cmd, check=True, capture_output=True, text=True, timeout=120)
    except (subprocess.CalledProcessError, subprocess.TimeoutExpired) as e:
        print(f"NOTE: skipped hero.png (headless Chrome screenshot failed): {e}")
        return
    print("Wrote hero.png (static PNG of the long-view chart for the Wiki)")


def count_rows(path):
    with open(path, encoding="utf-8") as fh:
        return sum(1 for _ in fh) - 1


def col_range(csv_path, column):
    """Observed (min, max) of a numeric column, ignoring non-numeric cells.

    Lets an axis window follow the data. A hardcoded window fitted to one run silently clips the
    next one's real results — the 22.0.1 run put 9 points outside the old [-10, 55], including the
    two biggest gainers of the release.
    """
    vals = []
    with open(csv_path, encoding="utf-8") as fh:
        for row in csv.DictReader(fh):
            try:
                vals.append(float(row[column]))
            except (TypeError, ValueError):
                pass
    return (min(vals), max(vals)) if vals else (None, None)


def last_rel(csv_path, name):
    """Final (latest-release) `rel` value for a series in a prep_growth output — i.e. its total
    growth multiple vs its first benchmarked release. Lets the prose cite exact, never-stale
    multiples computed from the data being charted."""
    val = None
    with open(csv_path, encoding="utf-8") as fh:
        for row in csv.DictReader(fh):
            if row["name"] == name:
                val = float(row["rel"])
    return val


def main():
    os.makedirs(OUT, exist_ok=True)
    info = read_run_info()
    all_vers = recent_versions(10_000)          # newest-first, every release in the history
    first_release, latest_release = all_vers[-1], all_vers[0]
    n_releases = len(all_vers)
    hm_versions = recent_versions(HEATMAP_VERSIONS)
    total = count_rows(LATEST)
    vals = latest_rps()

    figs = []
    index_src = prep_index()
    # Cite this run's own spread; which command leads shifts between releases, so a hardcoded
    # multiple here would quietly go stale the next time the suite runs.
    ip_ratios = {c: vals[f"{c}_index"] / vals[c] for c in INDEX_PAIR_COMMANDS
                 if vals.get(c) and vals.get(f"{c}_index")}
    if ip_ratios:
        ip_hi = max(ip_ratios, key=ip_ratios.get)
        ip_lo = min(ip_ratios, key=ip_ratios.get)
        ip_span = (f"{ip_ratios[ip_hi]:.1f}x for {ip_hi} down to {ip_ratios[ip_lo]:.1f}x for "
                   f"{ip_lo}")
    else:
        ip_span = "several times over for some commands"
    figs.append(viz("bar", index_src,
                    ["--x", "command", "--y", "recs_per_sec", "--series", "index_status",
                     "--title", "The index advantage", "--y-title", "records/sec"],
                    "index_advantage", "The index advantage",
                    "Build an index once and qsv can skip the opening scan on every run after. "
                    f"The payoff is lopsided — {ip_span} on this run, and next to nothing for "
                    "streaming commands, so only the pairs where an index actually moves the "
                    "needle are shown here."))
    # Cite the run's own numbers — this callout is exactly where hardcoded figures went stale.
    c_base, c_idx = vals.get("count"), vals.get("count_index")
    if c_base and c_idx and c_base > 0:
        c_jump = (f"a ~{c_idx / c_base:.0f}x jump from ~{millions(c_base)} to "
                  f"~{millions(c_idx)} rows/sec")
    else:
        c_jump = "orders of magnitude faster"
    figs.append(viz("bar", prep_count(),
                    ["--x", "index_status", "--y", "recs_per_sec",
                     "--title", "count: the index-read superpower", "--y-title", "records/sec"],
                    "count_callout", "count with an index is effectively instant",
                    "The index advantage at its extreme. With an index, count doesn't scan at all — "
                    f"it reads a row count qsv already stored, {c_jump}. It sits on its own axis "
                    "precisely because that number would flatten every other bar on the page. The "
                    "un-indexed bar scans the file to count it, so it tracks whatever the current "
                    "scan path costs; the indexed bar reads the stored count and does not."))
    sp_src, sp_rows = prep_superpowers()
    sp_top_cmd, sp_top_x = (sp_rows[0] if sp_rows else ("schema", 0.0))
    # cite the rest of the tier's real range: it isn't uniformly "tens of times" faster
    # (frequency_ignorecase sat at ~7x in 25.0.0 while the others ran 20-49x)
    sp_rest = [x for _, x in sp_rows[1:]] or [sp_top_x]
    figs.append(viz("bar", sp_src,
                    ["--x", "command", "--y", "speedup",
                     "--title", "The index superpowers — times faster with an index",
                     "--y-title", "× faster with an index"],
                    "index_superpowers", "The index superpowers",
                    "Some commands don't just skip the opening scan with an index — they skip almost "
                    "all the work. slice and sample seek straight to the rows they need; schema reuses "
                    f"cached statistics. That's a different order of magnitude: {sp_top_cmd} leads at "
                    f"{sp_top_x:.0f}x faster, with the rest of the seek-and-reuse tier "
                    f"{min(sp_rest):.0f}x to {max(sp_rest):.0f}x faster — versus the low single "
                    "digits for the scan-skippers above."))
    sc_base, sc_cached = vals.get("sqlp_aggregations"), vals.get("sqlp_aggregations_use_schema_cache")
    sc_gain = (f"about {sc_cached / sc_base:.1f}x the throughput on the same aggregation"
               if sc_base and sc_cached else "a throughput gain on these aggregations")
    figs.append(viz("bar", prep_sqlp(),
                    ["--x", "name", "--y", "recs_per_sec",
                     "--title", "sqlp tuning: the Polars schema-cache knob",
                     "--y-title", "records/sec"],
                    "sqlp_tuning", "sqlp tuning: the schema-cache knob",
                    "sqlp infers a schema before it runs. Cache that schema and the re-inference "
                    f"cost disappears on the next query — {sc_gain}, for a one-line option."))
    # Cite this run's own index ratios — which pair leads shifts between releases, so naming a
    # multiple here would go stale the next time the suite runs.
    tr_ratios = {c: vals[f"{c}_index"] / vals[c] for c in TREND_PAIRS
                 if vals.get(c) and vals.get(f"{c}_index")}
    if tr_ratios:
        tr_hi = max(tr_ratios, key=tr_ratios.get)
        tr_lo = min(tr_ratios, key=tr_ratios.get)
        tr_gap = (f"On the current release the widest gap is {tr_hi} at {tr_ratios[tr_hi]:.1f}x "
                  f"and the narrowest {tr_lo} at {tr_ratios[tr_lo]:.1f}x. ")
    else:
        tr_gap = ""
    figs.append(viz("line", prep_trend(),
                    ["--x", "version", "--y", "recs_per_sec", "--series", "name",
                     "--title", "Throughput across every release, plain vs indexed "
                                f"({first_release} → {latest_release})",
                     "--y-title", "records/sec"],
                    "trend", "The long view — every release",
                    f"Records/sec for the marquee commands across all {n_releases} releases since "
                    f"{first_release}, each shown twice: the plain scan and its indexed variant. "
                    f"The gap between a pair is what an index buys you. {tr_gap}"
                    "search and searchset only learned to use an index at 10.0.0, so those two "
                    "_index lines start there. validate is the exception — its pair runs together "
                    "for most of the history; an index gap opened at 23.0.x and narrowed at 24.0.0 "
                    "when the plain scan roughly doubled in speed. "
                    "Release builds were PGO-optimized from 21.1.0 through 23.0.1; 24.0.0's Apple "
                    "Silicon build was not (#4740), so a dip at 24.0.0 may be the build, not the code. "
                    "stats is shown as the heavier --everything pass. The y-axis is logarithmic: "
                    "ten lines this far apart would pile up along the bottom of a linear axis, and "
                    "on a log axis a constant multiple reads as a constant vertical gap. Broad "
                    "trajectory only (see the note above); count and moarstats are omitted for "
                    "scale.",
                    log_y=True))
    stats_src = prep_growth(STATS_GROWTH, tmp("stats_growth.csv"))
    freq_src = prep_growth(FREQ_GROWTH, tmp("freq_growth.csv"))
    validate_src = prep_growth(VALIDATE_GROWTH, tmp("validate_growth.csv"))
    moarstats_src = prep_growth(MOARSTATS_GROWTH, tmp("moarstats_growth.csv"))
    s_base, s_heavy = last_rel(stats_src, "stats"), last_rel(stats_src, "stats_everything_index")
    f_base, f_idx = last_rel(freq_src, "frequency"), last_rel(freq_src, "frequency_index")
    v_idx = last_rel(validate_src, "validate_index")
    v_ns_idx = last_rel(validate_src, "validate_no_schema_index")
    m_biv = last_rel(moarstats_src, "moarstats_bivariate_index")
    m_all = last_rel(moarstats_src, "moarstats_bivariate_all_index")
    figs.append(viz("line", stats_src,
                    ["--x", "version", "--y", "rel", "--series", "name",
                     "--title", "Flagship deep-dive: stats got richer AND faster",
                     "--y-title", "speed vs first release (1.0 = launch)"],
                    "stats_growth", "Flagship deep-dive: stats",
                    "qsv's most-used command, indexed to its own launch speed. Over the years stats "
                    "kept adding statistics — cardinality, quartiles, MAD, skewness — yet never got "
                    f"slower: plain stats now runs {s_base:.1f}x its first-release speed, and the "
                    f"full --everything pass with an index {s_heavy:.1f}x. Features grew; the curve "
                    "still points up. (The odd single-release dip is a failed benchmark run, not a "
                    "regression.)"))
    figs.append(viz("line", freq_src,
                    ["--x", "version", "--y", "rel", "--series", "name",
                     "--title", "Flagship deep-dive: frequency held its ground",
                     "--y-title", "speed vs first release (1.0 = launch)"],
                    "freq_growth", "Flagship deep-dive: frequency",
                    "The same story for qsv's second flagship. As frequency gained sorted, "
                    "case-insensitive and unlimited modes, throughput climbed rather than eroded — "
                    f"base frequency is now {f_base:.1f}x its launch speed and the indexed run "
                    f"{f_idx:.1f}x. Newer modes join partway, each measured from its own debut; the "
                    "transient dips are measurement artifacts, not regressions."))
    figs.append(viz("line", validate_src,
                    ["--x", "version", "--y", "rel", "--series", "name",
                     "--title", "Flagship deep-dive: validate",
                     "--y-title", "speed vs first release (1.0 = launch)"],
                    "validate_growth", "Flagship deep-dive: validate",
                    "qsv's data-quality workhorse, each variant indexed to its own launch speed. As "
                    "validate gained modes — the fast no-schema structural pass, batch validation, "
                    "dynamic-enum lookups, newer JSON Schema drafts — full JSON-Schema validation kept "
                    f"pace: validate_index now runs {v_idx:.1f}x its first-release speed. The no-schema "
                    "structural path — the most parse-bound variant — dipped ~40% below launch from "
                    "17.0.0 through 21.0.0, when qsv's CSV parser (the csv-nose fork) moved to its 1.0.x "
                    "line, then recovered sharply in 21.1.0 once csv-nose 1.1.0 landed SIMD UTF-8 "
                    f"validation and memchr-based scanning, and holds at {v_ns_idx:.1f}x (above launch) "
                    f"in {latest_release}. Full-schema "
                    "and no-schema paths are shown base vs index, each normalized to its own debut. (The "
                    "sharp single-release spikes down — e.g. at 1.0.0 and 2.2.1 — are failed benchmark "
                    "runs, not regressions.)"))
    figs.append(viz("line", moarstats_src,
                    ["--x", "version", "--y", "rel", "--series", "name",
                     "--title", "Flagship deep-dive: moarstats",
                     "--y-title", "speed vs first release (1.0 = launch)"],
                    "moarstats_growth", "Flagship deep-dive: moarstats",
                    "qsv's advanced-statistics command — moarstats is designed to run right AFTER stats, "
                    "extending the stats CSV that stats produces. Only its bivariate variants are charted "
                    "here. The two univariate variants (moarstats and moarstats --advanced) are left out "
                    "because their benchmark numbers don't reflect real throughput: moarstats persists its "
                    "computed columns into the .stats.csv and skips any statistic whose column is already "
                    "present, so the suite's repeated timed runs short-circuit the work and report a "
                    "nominal ~90M recs/sec that measures skipped work, not per-row cost. Those univariate "
                    "paths do genuinely scan the original data — always for the outlier statistics, and "
                    "for kurtosis, Gini/Atkinson and entropy under --advanced. The bivariate computation, "
                    "by contrast, is recomputed on every run, so it carries a real throughput-over-time "
                    "story. Each charted variant is indexed to its own launch speed. moarstats does real "
                    "pairwise work — through 21.x the default bivariate pass ran at hundreds of thousands "
                    "of records/sec and the full --bivariate-stats all battery at a few thousand — so "
                    "unlike stats or frequency there is genuine per-row cost to hold down. It held: the "
                    f"default bivariate pass now runs {m_biv:.1f}x its first-release speed, stepping up "
                    "at 17.0.0, again at 20.0.0, and sharply at 22.0.1 and 23.0.1. The full all battery is heavier and "
                    "choppier — it climbed to a ~6k-recs/sec peak around 19.x-20.x, then dipped through "
                    f"21.0.0-21.1.0, before leaping to {m_all:.1f}x launch once dictionary-encoding of "
                    "the joint keys cut the per-pair cost of the --bivariate-stats all battery by well "
                    "over an order of magnitude. All four lines are base vs --advanced, "
                    "each normalized to its own debut. Note the LOG y-axis: that last jump is large enough "
                    "that a linear scale would flatten every earlier step into the baseline.",
                    log_y=True))
    figs.append(viz("heatmap", prep_heatmap(hm_versions),
                    ["--x", "version", "--y", "name", "--z", "rel",
                     "--title", "Relative throughput vs each command's recent peak"],
                    "heatmap", "Relative throughput heatmap",
                    "The indexed marquee commands over the recent window, each row normalized to its "
                    "own peak (1.0 = that command's fastest release). Normalizing per row lets a "
                    "90M-rows/sec count and a 600k-rows/sec frequency share one canvas — the colour "
                    "shows trajectory, not absolute speed. 24.0.0's Apple Silicon build skipped PGO "
                    "(#4740), unlike 21.1.0-23.0.1, so read a cooler 24.0.0 cell with that in mind."))
    figs.append(viz("treemap", prep_treemap(),
                    ["--cols", "family,name", "--value", "mean", "--agg", "sum",
                     "--title", "Where the suite spends time (mean run time)"],
                    "time_spent", "Where the suite spends its time",
                    "The whole suite by wall-clock, family then benchmark. The biggest tiles are "
                    "where a speedup would move the needle most — a map of where the optimization "
                    "effort is best spent."))
    figs.append(viz("scatter", prep_gainers(),
                    ["--x", "name", "--y", "delta (%)", "--size", "delta (%)", "--color", "delta (%)",
                     "--title", "Biggest speedups this release", "--y-title", "% faster vs previous version"],
                    "gainers", "Biggest speedups this release",
                    "The 15 benchmarks that improved most over the previous release. Bigger, brighter "
                    "bubbles are larger wins — the percentage cut in mean run time from one version "
                    "to the next. Benchmarks with no run in the previous release (new, or back after "
                    "a gap) are left out, since their change would span several releases, as are "
                    "the sqlp_*_vs_duckdb reference runs, which time DuckDB rather than qsv, and "
                    "the live Geoclient run, which mostly times NYC's API and the network."))
    delta_box_src = prep_delta_box()
    # Fit the axis to the charted data rather than a fixed window. DELTA_CLAMP has already dropped
    # the measurement artifacts, so everything left is a real result and none of it should be
    # clipped — a window hardcoded to one release's spread goes stale the moment the numbers move.
    d_lo, d_hi = col_range(delta_box_src, "delta (%)")
    d_pad = max(2.0, (d_hi - d_lo) * 0.08)
    figs.append(viz("box", delta_box_src,
                    ["--y", "delta (%)", "--x", "family",
                     "--title", "Release-over-release change by command family",
                     "--y-title", "% faster vs previous version",
                     f"--y-range={d_lo - d_pad:.0f}:{d_hi + d_pad:.0f}"],
                    "change_by_family", "Change distribution by family",
                    "The wider view behind the speedups: the spread of per-release change within each "
                    "family (above zero = faster, below zero = slower). A family whose box straddles "
                    "zero is holding steady; small shifts of a few percent are within run-to-run noise. "
                    f"Extreme outliers (|Δ| > {int(DELTA_CLAMP)}%, usually "
                    "measurement noise) are omitted, as are the sqlp_*_vs_duckdb reference runs, "
                    "which time DuckDB rather than qsv, and benchmarks with no run in the previous "
                    "release. The y-axis follows the remaining data, so "
                    "every point charted here is visible."))

    build_index(figs, info)
    render_hero()
    write_wiki_stub(info, total)
    shutil.rmtree(TMP, ignore_errors=True)
    print(f"Wrote {len(figs)} charts + index.html to {OUT}")
    print(f"Preview: (cd {OUT} && python3 -m http.server 8000) then open http://localhost:8000/")


if __name__ == "__main__":
    main()
