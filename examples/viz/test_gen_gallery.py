"""Offline regressions for CARTO keys and attribution in the generated gallery.

Run from the repository root: python3 examples/viz/test_gen_gallery.py
"""
import io
import json
import os
import tempfile
import unittest
from contextlib import ExitStack, redirect_stderr
from pathlib import Path
from unittest.mock import patch

import gen_gallery as gallery

KEY = "gallery-test-value"
KEYED_STYLE = "https://basemaps.cartocdn.com/gl/positron-gl-style/style.json?key=" + KEY


def map_html(style):
    figure = {"data": [{"type": "scattermap"}], "layout": {"map": {"style": style}}}
    return f"<script>Plotly.newPlot(graph_div, {json.dumps(figure)});</script>"


class CartoGalleryTest(unittest.TestCase):
    def setUp(self):
        contexts = ExitStack()
        self.addCleanup(contexts.close)
        self.directory = Path(contexts.enter_context(tempfile.TemporaryDirectory()))
        self.frame = self.directory / "gallery.html"
        self.frame.write_text('<!doctype html>\n<head><style></style></head><body><div class="grid">', encoding="utf-8")
        (self.directory / "wpa_211_requests.csv").touch()  # generator's dataset preflight
        contexts.enter_context(patch.multiple(gallery, VIZ_DIR=str(self.directory),
                                              GALLERY=str(self.frame), SCREENSHOTS=[]))
        contexts.enter_context(patch.dict(os.environ, QSV_BIN="qsv", QSV_VIZ_REGEN_LLM="0",
                                         QSV_VIZ_CARTO_KEY=KEY))
        contexts.enter_context(patch.object(gallery, "check_readme_claims"))
        contexts.enter_context(patch.object(gallery.subprocess, "run",
                                            side_effect=AssertionError("unexpected qsv invocation")))
        contexts.enter_context(redirect_stderr(io.StringIO()))

    def test_shell_key_is_removed_from_fresh_output(self):
        # Stand in for qsv writing its -o file with the environment from the generator.
        def render(args, *, env, **kwargs):
            style = KEYED_STYLE if env.get("QSV_VIZ_CARTO_KEY") else "carto-positron"
            Path(args[-1]).write_text(map_html(style), encoding="utf-8")

        with patch.object(gallery.subprocess, "run", render):
            result = gallery.run_html("qsv", ["map", "places.csv"])
        self.assertEqual(gallery.extract_fig_json(result)["layout"]["map"]["style"], "carto-positron")

    def test_keyed_fresh_output_is_rejected(self):
        # A qsv .env override can put a key in the output even if the shell setting was cleared.
        def render_with_override(args, **kwargs):
            Path(args[-1]).write_text(map_html(KEYED_STYLE), encoding="utf-8")

        with patch.object(gallery.subprocess, "run", render_with_override), self.assertRaisesRegex(
            ValueError, "QSV_VIZ_CARTO_KEY"
        ) as error:
            gallery.run_html("qsv", ["map", "places.csv"])
        self.assertNotIn(KEY, str(error.exception))

    def test_keyed_reused_dashboard_is_rejected_before_writing(self):
        figure = next(f for f in gallery.FIGURES if gallery.SMART_IFRAME.get(f[0]) in gallery.PREGENERATED)
        iframe = self.directory / gallery.SMART_IFRAME[figure[0]]
        original = self.frame.read_bytes()
        iframe.write_text(map_html(KEYED_STYLE), encoding="utf-8")
        with patch.object(gallery, "FIGURES", [figure]), self.assertRaisesRegex(
            ValueError, "QSV_VIZ_CARTO_KEY"
        ) as error:
            gallery.main()
        self.assertNotIn(KEY, str(error.exception))
        self.assertEqual(self.frame.read_bytes(), original)
        self.assertEqual(iframe.read_text(encoding="utf-8"), map_html(KEYED_STYLE))

    def test_only_carto_plots_get_the_expanded_attribution(self):
        figures = [("Points", "", False, ["map", "points.csv"]),
                   ("Dashboard", "", True, ["smart", "points.csv"])]

        def plot(style):
            return gallery.extract_fig_json(map_html(style))

        district_map = plot("light")
        district_map["layout"]["height"] = 540
        results = [{"fig": plot("carto-positron")},
                   {"panels": [plot("open-street-map"), district_map]}]
        with patch.multiple(gallery, FIGURES=figures, SMART_IFRAME={}), \
             patch.object(gallery, "run_fig", side_effect=results):
            gallery.main()
        html = self.frame.read_text(encoding="utf-8")
        self.assertRegex(html, r'<div id="g0"[^>]* data-carto>')
        self.assertIn('<div id="g1-p0" style="height:340px"></div>', html)
        self.assertIn('<div id="g1-p1" style="height:540px" data-carto></div>', html)
        self.assertRegex(html, r"\[data-carto\][^{]*\.maplibregl-ctrl-attrib-inner\s*\{\s*display:\s*block")


if __name__ == "__main__":
    unittest.main()
