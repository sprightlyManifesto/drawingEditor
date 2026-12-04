#!/usr/bin/env python3
"""Close-up PNG of part of a stepdraw sheet.

usage: zoom.py svg/x.svg (--view NAME | --at X,Y) [--zoom 3] [--size 900x650] [-o out.png]

--view centres on a view (its inkscape:label, e.g. top, section_B, detail_C);
--at on a sheet point in mm from the bottom left, y up (as a view's "location").
"""
import argparse, os, re, subprocess, sys, tempfile

ap = argparse.ArgumentParser()
ap.add_argument("svg")
g = ap.add_mutually_exclusive_group(required=True)
g.add_argument("--view")
g.add_argument("--at")
ap.add_argument("--zoom", type=float, default=3.0)
ap.add_argument("--size", default="900x650")
ap.add_argument("-o", "--out")
a = ap.parse_args()

svg = os.path.abspath(a.svg)
text = open(svg, encoding="utf-8").read()
vb = re.search(r'viewBox="0 0 ([\d.]+) ([\d.]+)"', text)
if not vb:
    sys.exit("no viewBox in " + svg)
W, H = float(vb.group(1)), float(vb.group(2))
if a.view:
    m = re.search(r'<g [^>]*inkscape:label="%s"[^>]*>' % re.escape(a.view), text)
    if not m:
        names = re.findall(r'class="view[^"]*" inkscape:label="([^"]+)"', text)
        sys.exit("no view '%s'; views: %s" % (a.view, ", ".join(names)))
    # a base or detail view's centre is its data-loc (sheet mm, y up); a projected or
    # section view's, its translate (SVG, y down)
    loc = re.search(r'data-loc="([-\d.]+),([-\d.]+)"', m.group(0))
    t = re.search(r'translate\(([-\d.]+)[ ,]([-\d.]+)\)', m.group(0))
    if loc:
        x, y = float(loc.group(1)), H - float(loc.group(2))
    else:
        x, y = float(t.group(1)), float(t.group(2))
else:
    x, yu = (float(v) for v in a.at.split(","))
    y = H - yu
w, h = (int(v) for v in a.size.split("x"))
ppm = 4.0 * a.zoom                                        # px per sheet mm
left, top = w / 2 - x * ppm, h / 2 - y * ppm
html = ('<body style="margin:0;background:#fff"><div style="width:%dpx;height:%dpx;overflow:hidden;position:relative">'
        '<img src="file://%s" style="position:absolute;width:%.1fpx;left:%.1fpx;top:%.1fpx"></div></body>'
        % (w, h, svg, W * ppm, left, top))
fd, page = tempfile.mkstemp(suffix=".html")
os.write(fd, html.encode()); os.close(fd)
out = os.path.abspath(a.out or os.path.join(os.environ.get("TMPDIR", "/tmp"), "stepdraw-zoom.png"))
if os.path.exists(out):
    os.unlink(out)
# Chrome keeps a socket in $TMPDIR, which must be a short path
subprocess.run(["google-chrome", "--headless=new", "--disable-gpu", "--hide-scrollbars",
                "--allow-file-access-from-files", "--screenshot=" + out, "--window-size=%d,%d" % (w, h),
                "file://" + page], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=False,
               env=dict(os.environ, TMPDIR="/tmp"))
os.unlink(page)
if not os.path.exists(out):
    sys.exit("screenshot failed (run google-chrome by hand to see why)")
print(out)
