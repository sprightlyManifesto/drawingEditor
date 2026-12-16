"""Silent (roller clutch) ratchet spanner: a 6082 handle, a CZ121 brass core and a 6082 lid,
held together with M2 button head screws (ISO 7380).

How it works: the core has the nut's hex through it and, round its outside, one flat ramp per
pin. The pins (hardened dowels, ISO 8734) sit between a ramp and the handle's plain bore. Turned
one way, the bore drags each pin into the narrowing gap between ramp and bore and it wedges:
the spanner drives. Turned back, the pins roll out of the wedge and it free-wheels with no
clicks. A short piece of silicone O-ring cord in a notch behind each pin keeps it lightly
in the wedge. Viewed on the lid, turning the handle clockwise drives (tightens a right-hand
thread); turn the spanner over to loosen.

Made on a 3-axis router with one 1/8" (3.175) end mill per part, each part a single program
from the top of plate stock: every inside radius is at least 1.7. The M2 holes are too
small for the tool: the program spot-marks them and they are drilled (and tapped) by hand.

usage: python py/ratchet_spanner.py [--af 10] [--pin-d 3] [--pins 6]
writes step/ratchet_handle.step, ratchet_core.step, ratchet_lid.step, ratchet_assembly.step
"""
import argparse
import math
import sys

import cadquery as cq
from pathlib import Path

STEP = Path(__file__).resolve().parent.parent / "step"   # examples/step, wherever this is run from
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "python"))
sys.modules.pop("cq_threads", None)   # a viewer that stays running would keep an old copy
import cq_threads  # noqa: E402,F401  (adds Workplane.thread and exportThreaded)
from cadquery import Workplane as WP

TOOL_R = 3.175 / 2       # 1/8" end mill
MIN_R = 1.7              # smallest inside radius we draw (tool radius + margin)


class Design:
    """All the sizes, worked out from the three inputs."""

    def __init__(self, af=10.0, pin_d=3.0, pins=6, wedge_deg=6.0, length=140.0):
        self.af, self.pin_d, self.n, self.length = af, pin_d, pins, length
        self.alpha = math.radians(wedge_deg)       # angle between ramp and bore tangent at the pin
        # stock: core and handle from standard plate / flat bar
        self.core_t = 8.0 if af <= 13 else 10.0    # CZ121 flat
        self.handle_t = self.core_t + 4.0          # 6082 plate: 12 (or 14)
        self.lid_t = 2.0                           # 6082 sheet
        self.axial_clr = 0.15                      # core / pins below the lid
        self.pocket_d = self.core_t + self.axial_clr
        self.lip_t = self.handle_t - self.pocket_d
        # hex: a little over the nut, its corners relieved with tool-size circles
        self.hex_af = af + 0.15
        self.hex_e = self.hex_af / math.cos(math.radians(30))
        self.relief_r = MIN_R + 0.05                    # (unlike the notches: drawings can pick each by size)
        self.relief_out = self.hex_e / 2 + 0.15            # how far the reliefs reach
        self.relief_c = self.relief_out - self.relief_r    # their centres from the axis
        self.hole_r = up(self.relief_out + 0.5, 0.05)      # lid and lip holes: the bolt passes
        # pins and cords
        self.rp = pin_d / 2
        self.cord_d = max(pin_d, 2.0)                      # silicone O-ring cord
        self.rc = self.cord_d / 2
        self.notch_r = max(self.rc + 0.2, MIN_R)
        self.land_clr = 0.05                               # core lands to bore, radial
        self.wall = 2.0                                    # least brass round the hex
        self.size_bore()
        # screws: M2 x 6 button head, on a circle round the bore
        self.screws = 4
        self.screw_tap_d, self.screw_clr_d = 1.6, 2.4   # ISO 273 medium: holds Ø0.2 position on each part
        self.screw_pcd_r = up(self.rb + 2.6, 0.05)
        self.head_r = up(self.screw_pcd_r + 3.0, 0.1)
        self.shank_w = max(14.0, up(1.2 * self.head_r, 0.5))
        self.hang_d = 6.0

    def ramp(self, rb):
        """Ramp geometry for bore radius rb: (h, phi, psi, cord_angle, notch_half) for pin 0,
        angles in radians from the pin's centre line."""
        rp_c = rb - self.rp                               # pin centre radius
        h = rp_c * math.cos(self.alpha) - self.rp         # ramp line's distance from the axis
        rl = rb - self.land_clr
        psi = math.acos(h / rl)                           # half the chord's angle on the lands
        rcc = rb - self.rc                                # cord centre radius
        # cord just touching the pin
        cos_t = (rp_c ** 2 + rcc ** 2 - (self.rp + self.rc) ** 2) / (2 * rp_c * rcc)
        cord = math.acos(max(-1.0, min(1.0, cos_t)))
        notch_half = math.asin(min(1.0, self.notch_r / rcc))
        return h, self.alpha, psi, cord, notch_half

    def size_bore(self):
        """The smallest bore that keeps the brass wall round the hex and fits the pins round."""
        rb = up(self.relief_out + self.wall + self.cord_d + self.notch_r - self.rc + 0.5, 0.05)   # round sizes for the drawings
        while True:
            h, phi, psi, cord, notch_half = self.ramp(rb)
            inner = min(h, rb - self.rc - self.notch_r)
            span = (cord + notch_half) - (phi - psi)        # angle one ramp + notch takes
            land = 2 * math.pi / self.n - span               # left for the land between
            # the notch must swallow the end of the ramp cut (no step there)
            r_end = h / math.cos(cord - phi)
            if inner >= self.relief_out + self.wall and land * rb >= 1.0 and r_end >= rb - self.rc - self.notch_r + 0.05:
                break
            rb += 0.25
        self.rb = rb
        self.h, self.phi, self.psi, self.cord, self.notch_half = h, phi, psi, cord, notch_half
        self.land_r = rb - self.land_clr

    def report(self):
        d = self
        return "\n".join([
            f"AF {d.af}: hex {d.hex_af:.2f} AF, corner reliefs R{d.relief_r} reaching Ø{2 * d.relief_out:.2f}",
            f"pins {d.n} x Ø{d.pin_d} x {d.core_t:g} (ISO 8734), cords Ø{d.cord_d:g} silicone",
            f"bore Ø{2 * d.rb:.2f}, core lands Ø{2 * d.land_r:.2f}, ramps {d.h:.3f} from the axis, wedge {math.degrees(d.alpha):g}°",
            f"head Ø{2 * d.head_r:.1f}, screws {d.screws} x M2 on Ø{2 * d.screw_pcd_r:.1f}, handle {d.length:g} long, {d.shank_w:.1f} wide",
            f"stock: handle {d.handle_t:g} 6082, core {d.core_t:g} CZ121, lid {d.lid_t:g} 6082",
            f"pocket {d.pocket_d:.2f} deep, lip {d.lip_t:.2f}, lid / lip hole Ø{2 * d.hole_r:.2f}",
        ])


def up(x, step):
    """x rounded up to a multiple of step."""
    return math.ceil(round(x / step, 6)) * step


def pol(r, a):
    return (r * math.cos(a), r * math.sin(a))


def core(d: Design):
    """The brass core: lands at bore size less a little, ramps and cord notches, the hex."""
    body = WP().circle(d.land_r).extrude(d.core_t)
    big = d.rb + 5
    for i in range(d.n):
        t = 2 * math.pi * i / d.n
        phi = t + d.phi
        a0, a1 = phi - d.psi, t + d.cord                 # from where the ramp leaves the land to the notch
        p0 = pol(d.h / math.cos(a0 - phi), a0)
        p1 = pol(d.h / math.cos(a1 - phi), a1)
        cut = WP().polyline([p0, p1, pol(big, a1), pol(big, a0)]).close().extrude(d.core_t)
        body = body.cut(cut)
        notch = WP().center(*pol(d.rb - d.rc, a1)).circle(d.notch_r).extrude(d.core_t)
        body = body.cut(notch)
    hexagon = WP().polygon(6, d.hex_e).extrude(d.core_t)
    for k in range(6):
        hexagon = hexagon.union(WP().center(*pol(d.relief_c, math.radians(60 * k))).circle(d.relief_r).extrude(d.core_t))
    return body.cut(hexagon)


def handle(d: Design):
    """The handle: head with the bore pocket and lip, shank with a hanging hole."""
    w, L = d.shank_w / 2, d.length
    head = WP().circle(d.head_r).extrude(d.handle_t)
    shank = WP().center(L / 2, 0).rect(L, 2 * w).extrude(d.handle_t)
    end = WP().center(L, 0).circle(w).extrude(d.handle_t)
    body = head.union(shank).union(end)
    # the inside corners where the shank meets the head
    x0 = math.sqrt(d.head_r ** 2 - w ** 2)
    body = body.edges("|Z").edges(cq.selectors.BoxSelector((x0 - 0.5, -w - 0.5, -1), (x0 + 0.5, w + 0.5, d.handle_t + 1))).fillet(6)
    body = body.cut(WP().workplane(offset=d.lip_t).circle(d.rb).extrude(d.pocket_d))
    body = body.cut(WP().circle(d.hole_r).extrude(d.handle_t))
    body = body.cut(WP().center(L, 0).circle(d.hang_d / 2).extrude(d.handle_t))
    for k in range(d.screws):
        body = body.cut(WP().center(*pol(d.screw_pcd_r, math.radians(45 + 90 * k))).circle(d.screw_tap_d / 2).extrude(d.handle_t))
    # M2, tapped 6 deep from the lid's side (the drill goes through)
    return body.thread(">Z", "%CYLINDER", size="M2", diameter=d.screw_tap_d, length=6)


def lid(d: Design):
    body = WP().circle(d.head_r).extrude(d.lid_t).cut(WP().circle(d.hole_r).extrude(d.lid_t))
    for k in range(d.screws):
        body = body.cut(WP().center(*pol(d.screw_pcd_r, math.radians(45 + 90 * k))).circle(d.screw_clr_d / 2).extrude(d.lid_t))
    return body


def button_screw(length=6.0, dk=3.5, k=1.1, s=1.3):
    """ISO 7380 M2 button head screw, head up, its underside at z 0 (simplified, no thread)."""
    shank = WP().circle(1.0).extrude(-length)
    head = WP().circle(dk / 2).extrude(k).faces(">Z").edges().fillet(0.6)
    socket = WP().workplane(offset=k - 0.7).polygon(6, s / math.cos(math.radians(30))).extrude(0.7)
    return shank.union(head).cut(socket)


def assembly(d: Design):
    """The placed parts: handle at z 0, core on the lip, pins wedged, cords behind them, lid, screws."""
    z0 = d.lip_t
    parts = {"handle": handle(d), "core": core(d).translate((0, 0, z0)),
             "lid": lid(d).translate((0, 0, d.handle_t))}
    for i in range(d.n):
        t = 2 * math.pi * i / d.n
        parts[f"pin {i + 1}"] = WP().center(*pol(d.rb - d.rp, t)).circle(d.rp).extrude(d.core_t).translate((0, 0, z0))
        parts[f"cord {i + 1}"] = (WP().center(*pol(d.rb - d.rc, t + d.cord)).circle(d.rc - 0.01)
                                  .extrude(d.core_t - 0.5).translate((0, 0, z0 + 0.25)))
    for k in range(d.screws):
        x, y = pol(d.screw_pcd_r, math.radians(45 + 90 * k))
        parts[f"screw {k + 1}"] = button_screw().translate((x, y, d.handle_t + d.lid_t))
    return parts


def check(d: Design, parts):
    """Parts may touch, not overlap (screws in their tapped holes excepted)."""
    names = list(parts)
    bad = 0
    for i in range(len(names)):
        for j in range(i + 1, len(names)):
            a, b = names[i], names[j]
            if a == "handle" and b.startswith("screw"):
                continue
            v = parts[a].val().intersect(parts[b].val()).Volume()
            if v > 1e-4:
                print(f"overlap {a} / {b}: {v:.4f} mm³")
                bad += 1
    for n in ("handle", "core", "lid"):
        s = parts[n].val()
        assert s.isValid() and len(s.Solids()) == 1, f"{n}: not one valid solid"
    return bad


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--af", type=float, default=10.0, help="across flats of the nut / bolt head (mm)")
    ap.add_argument("--pin-d", type=float, default=3.0, help="pin (dowel) diameter (mm)")
    ap.add_argument("--pins", type=int, default=6, help="number of pins")
    ap.add_argument("--length", type=float, default=140.0, help="hex centre to hanging hole (mm)")
    a = ap.parse_args()
    d = Design(a.af, a.pin_d, a.pins, length=a.length)
    print(d.report())
    parts = assembly(d)
    bad = check(d, parts)
    print("no overlaps" if not bad else f"{bad} overlaps")
    handle(d).exportThreaded(str(STEP / "ratchet_handle.step"), name="ratchet_handle")
    cq.exporters.export(core(d), str(STEP / "ratchet_core.step"))
    cq.exporters.export(lid(d), str(STEP / "ratchet_lid.step"))
    cq.exporters.export(cq.Compound.makeCompound([p.val() for p in parts.values()]), str(STEP / "ratchet_assembly.step"))
    print("wrote step/ratchet_handle.step, ratchet_core.step, ratchet_lid.step, ratchet_assembly.step")
