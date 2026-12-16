"""Cosmetic threads for CadQuery: a fluent ``Workplane.thread()``.

    import cadquery as cq
    import cq_threads                       # adds the methods to cq.Workplane

    part = (cq.Workplane().box(60, 40, 20)
            .faces(">Z").workplane().pushPoints([(-15, 0), (15, 0)]).hole(6.8)
            .thread("%CYLINDER"))           # M8x1.25-6H, right through
    part.exportThreaded("part.step")

The holes and shafts stay plain cylinders. Each threaded face is named in the STEP file, with
``Assembly.addSubshape``, and put on the layer COSMETIC_THREAD:

    THREAD|M8x1.25-6H|DEPTH=16|ID=T1|START=-15,0,10|MAJOR=8|PITCH=1.25

DEPTH is the full thread's length from START, the point on the axis level with the mouth, or
THRU for the whole length of the feature. Lengths are in mm. Holes of one ``thread()`` call with
the same thread share an ID. stepdraw draws these threads by itself.

What isn't given is worked out:

    start   the open end
    type    "metric" (ISO 261 sizes); "UNC" and "UNF" are there too
    size    from the diameter: a hole is taken as the tap drill (6.8 -> M8), a shaft as the
            nominal size
    pitch   the standard (coarse) pitch of the size
    length  a through feature: all of it. A blind one: its length from the start less
            5 pitches; if that leaves less than one pitch it is an error, and you give it
"""
from __future__ import annotations

import math
import os
import re
import tempfile
import warnings
from dataclasses import dataclass
from pathlib import Path
from typing import Dict, List, Optional, Tuple, Union

import cadquery as cq
from cadquery import Face, Vector, Workplane
try:
    from cadquery.occ_impl.exporters.assembly import exportStepMeta
except ImportError:
    exportStepMeta = None
from OCP.BRepAdaptor import BRepAdaptor_Surface
from OCP.ShapeUpgrade import ShapeUpgrade_RemoveLocations

__all__ = ["Thread", "thread", "threads", "threadAssembly", "exportThreaded"]

LAYER = "COSMETIC_THREAD"
RUNOUT = 5            # pitches left unthreaded at the bottom of a blind feature
TOL = 1e-4

# ISO 261 / 262: size -> pitches, the coarse one first
METRIC: Dict[float, Tuple[float, ...]] = {
    1: (.25, .2), 1.2: (.25, .2), 1.4: (.3, .2), 1.6: (.35, .2), 1.8: (.35, .2), 2: (.4, .25), 2.2: (.45, .25),
    2.5: (.45, .35), 3: (.5, .35), 3.5: (.6, .35), 4: (.7, .5), 5: (.8, .5), 6: (1, .75), 7: (1, .75),
    8: (1.25, 1, .75), 10: (1.5, 1.25, 1, .75), 12: (1.75, 1.5, 1.25, 1), 14: (2, 1.5, 1.25, 1), 16: (2, 1.5, 1),
    18: (2.5, 2, 1.5, 1), 20: (2.5, 2, 1.5, 1), 22: (2.5, 2, 1.5, 1), 24: (3, 2, 1.5, 1), 27: (3, 2, 1.5, 1),
    30: (3.5, 3, 2, 1.5, 1), 33: (3.5, 3, 2, 1.5), 36: (4, 3, 2, 1.5), 39: (4, 3, 2, 1.5), 42: (4.5, 4, 3, 2, 1.5),
    45: (4.5, 4, 3, 2, 1.5), 48: (5, 4, 3, 2, 1.5), 52: (5, 4, 3, 2, 1.5), 56: (5.5, 4, 3, 2, 1.5),
    60: (5.5, 4, 3, 2, 1.5), 64: (6, 4, 3, 2, 1.5),
}
# the sizes to prefer when the size is worked out from a diameter (ISO 261 first choice)
FIRST_CHOICE = {1, 1.2, 1.6, 2, 2.5, 3, 4, 5, 6, 8, 10, 12, 16, 20, 24, 30, 36, 42, 48, 56, 64}

_NUMBERED = {"#%d" % n: .060 + .013 * n for n in (0, 1, 2, 3, 4, 5, 6, 8, 10, 12)}
_INCH = {"1/4": 1 / 4, "5/16": 5 / 16, "3/8": 3 / 8, "7/16": 7 / 16, "1/2": 1 / 2, "9/16": 9 / 16, "5/8": 5 / 8,
         "3/4": 3 / 4, "7/8": 7 / 8, "1": 1.0}
_UN_D = {**_NUMBERED, **_INCH}
# ASME B1.1: size -> threads per inch
UNC = {"#1": 64, "#2": 56, "#3": 48, "#4": 40, "#5": 40, "#6": 32, "#8": 32, "#10": 24, "#12": 24, "1/4": 20, "5/16": 18,
       "3/8": 16, "7/16": 14, "1/2": 13, "9/16": 12, "5/8": 11, "3/4": 10, "7/8": 9, "1": 8}
UNF = {"#0": 80, "#1": 72, "#2": 64, "#3": 56, "#4": 48, "#5": 44, "#6": 40, "#8": 36, "#10": 32, "#12": 28, "1/4": 28,
       "5/16": 24, "3/8": 24, "7/16": 20, "1/2": 20, "9/16": 18, "5/8": 18, "3/4": 16, "7/8": 14, "1": 12}


def _num(x: float, places: int = 4) -> str:
    s = f"{x:.{places}f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


@dataclass(frozen=True)
class Thread:
    """One cosmetic thread on one hole or shaft."""

    id: str
    designation: str          # "M8x1.25-6H"
    major: float              # mm
    pitch: float              # mm
    length: float             # mm, from `start`
    thru: bool                # the whole length of the feature
    internal: bool
    radius: float             # of the cylinder it is on
    start: Vector             # on the axis, level with the mouth
    direction: Vector         # along the axis, into the feature
    color: cq.Color
    layer: str

    @property
    def name(self) -> str:
        """The name its faces get in the STEP file."""
        depth = "THRU" if self.thru else _num(self.length)
        at = ",".join(_num(c) for c in self.start.toTuple())
        return f"THREAD|{self.designation}|DEPTH={depth}|ID={self.id}|START={at}|MAJOR={_num(self.major)}|PITCH={_num(self.pitch)}"


# ---------------------------------------------------------------------------- sizes


def _standards(kind: str) -> List[Tuple[str, float, Tuple[float, ...], bool]]:
    """(name, major, pitches, preferred) of every size of a type, in mm."""
    if kind == "metric":
        return [("M" + _num(d), float(d), tuple(float(p) for p in ps), d in FIRST_CHOICE) for d, ps in METRIC.items()]
    table = UNC if kind == "unc" else UNF
    return [(n, _UN_D[n] * 25.4, (25.4 / tpi,), n not in ("#1", "#3", "#12")) for n, tpi in table.items()]


def _kind(type: str, size) -> str:
    k = str(type).strip().lower()
    if k in ("metric", "m", "iso"):
        if isinstance(size, str) and re.search(r"UN[CF]", size, re.I):
            return "unc" if re.search("UNC", size, re.I) else "unf"
        return "metric"
    if k in ("unc", "unf"):
        return k
    raise ValueError(f"thread type {type!r}: use \"metric\", \"UNC\" or \"UNF\"")


def _parse_size(kind: str, size) -> Tuple[str, float, Optional[float], Optional[float]]:
    """(name, major, standard pitch, pitch in the text) of a size such as "M8", 8, "M10x1.25", "1/4-20"."""
    if kind == "metric":
        m = re.fullmatch(r"\s*M?\s*(\d+(?:\.\d+)?)\s*(?:[x×*]\s*(\d*\.?\d+))?\s*", str(size), re.I)
        if not m or float(m[1]) <= 0 or (m[2] and float(m[2]) <= 0):
            raise ValueError(f"thread size {size!r}: give a metric size such as \"M8\", 8 or \"M10x1.25\"")
        d = float(m[1])
        return "M" + _num(d), d, float(METRIC[d][0]) if d in METRIC else None, float(m[2]) if m[2] else None
    m = re.fullmatch(r"\s*(#\d+|\d+/\d+|1)\"?\s*(?:-\s*(\d+))?\s*(?:UN[CF])?\s*", str(size), re.I)
    table = UNC if kind == "unc" else UNF
    if not m or m[1] not in table:
        raise ValueError(f"thread size {size!r}: {kind.upper()} sizes are {', '.join(table)}")
    return m[1], _UN_D[m[1]] * 25.4, 25.4 / table[m[1]], 25.4 / int(m[2]) if m[2] else None


def _guess_size(kind: str, diameter: float, pitch: Optional[float], internal: bool) -> Tuple[str, float, float]:
    """The standard thread a hole is drilled for, or a shaft is turned for."""
    found = []
    for name, major, pitches, first in _standards(kind):
        for p in pitches[:1] if pitch is None else [q for q in pitches if abs(q - pitch) < 1e-3]:
            if internal:
                # from the basic minor diameter to a bit over the usual tap drill
                off = abs(diameter - (major - p))
                ok = major - 1.0825 * p - .05 * p - .01 <= diameter <= major - p + .15 * p + .03
            else:
                off = abs(diameter - major)
                ok = off <= .12 * p + .005
            if ok:
                found.append((not first, off, name, major, p))
    if found:
        return min(found)[2:]
    with_pitch = "" if pitch is None else f" with a pitch of {_num(pitch)}"
    what = f"a Ø{_num(diameter, 3)} hole isn't the tap drill" if internal else f"a Ø{_num(diameter, 3)} shaft isn't the diameter"
    raise ValueError(f"{what} of a standard {kind} thread{with_pitch}: give the size, e.g. size=\"M8\" "
                     "(or the diameter, if it isn't one to thread)")


def _designate(kind: str, name: str, major: float, pitch: float, tolerance: Optional[str], internal: bool, left: bool) -> str:
    if kind == "metric":
        d, cls = f"{name}x{_num(pitch)}", tolerance or ("6H" if internal else "6g")
    else:
        d, cls = f"{name}-{_num(25.4 / pitch)} {kind.upper()}", tolerance or ("2B" if internal else "2A")
    return f"{d}-{cls}" + ("-LH" if left else "")


# ---------------------------------------------------------------------------- geometry


@dataclass
class _Cylinder:
    """A hole or shaft: its coaxial faces that touch, and its ends along the axis."""

    o: Vector
    z: Vector
    r: float
    internal: bool
    faces: List[Face]
    t0: float
    t1: float

    def t(self, p: Vector) -> float:
        return (p - self.o).dot(self.z)

    def rad(self, p: Vector) -> float:
        w = p - self.o
        return (w - self.z * w.dot(self.z)).Length

    def turn(self) -> float:
        """How much of the full circle there is (a corner fillet is a quarter)."""
        return sum(f.Area() for f in self.faces) / max(2 * math.pi * self.r * (self.t1 - self.t0), 1e-9)

    def coaxial(self, o: Vector, z: Vector) -> bool:
        return self.z.cross(z).Length < 1e-6 and self.rad(o) < TOL


def _surface(face: Face) -> BRepAdaptor_Surface:
    """The face's surface (of a fused part it may be a trimmed one, which hides its axis and radius)."""
    return BRepAdaptor_Surface(face.wrapped)


def _points(face: Face) -> List[Vector]:
    """Points along the face's edges."""
    return [p for e in face.Edges() for p in e.positions([i / 32 for i in range(33)])]


def _cylinder(face: Face) -> _Cylinder:
    ax = _surface(face).Cylinder()
    pos = ax.Axis()
    o, z = Vector(pos.Location()), Vector(pos.Direction())
    pts = _points(face)
    c = _Cylinder(o, z, ax.Radius(), False, [face], 0, 0)
    ts = [c.t(p) for p in pts]
    c.t0, c.t1 = min(ts), max(ts)
    w = pts[0] - o
    c.internal = face.normalAt(pts[0]).dot(w - z * w.dot(z)) < 0
    return c


def _cylinders(faces: List[Face]) -> List[_Cylinder]:
    """The holes and shafts the faces belong to (one may be in two halves)."""
    out: List[_Cylinder] = []
    for f in faces:
        n = _cylinder(f)
        merged = True
        while merged:
            merged = False
            for c in out:
                a, b = sorted((n.t(c.o + c.z * c.t0), n.t(c.o + c.z * c.t1)))
                if abs(c.r - n.r) < TOL and c.internal == n.internal and n.coaxial(c.o, c.z) and b > n.t0 - TOL and a < n.t1 + TOL:
                    n.faces = c.faces + n.faces
                    n.t0, n.t1 = min(a, n.t0), max(b, n.t1)
                    out.remove(c)
                    merged = True
                    break
        out.append(n)
    return out


class _Topology:
    """Which faces meet at each edge of a shape."""

    def __init__(self, shape: cq.Shape):
        self._at: Dict[int, List[Tuple[cq.Edge, List[Face]]]] = {}
        for f in shape.Faces():
            for e in f.Edges():
                row = self._at.setdefault(e.hashCode(), [])
                for k, fs in row:
                    if k.isSame(e):
                        fs.append(f)
                        break
                else:
                    row.append((e, [f]))

    def across(self, face: Face, edge: cq.Edge) -> List[Face]:
        fs = next((fs for k, fs in self._at.get(edge.hashCode(), []) if k.isSame(edge)), [])
        return [f for f in fs if not f.isSame(face)]


def _is_round(face: Face, c: _Cylinder) -> bool:
    """Is the face a chamfer or round on the cylinder's own axis?"""
    g, a = face.geomType(), _surface(face)
    if g not in ("CONE", "TORUS"):
        return False
    ax = (a.Cone() if g == "CONE" else a.Torus()).Axis()
    return c.coaxial(Vector(ax.Location()), Vector(ax.Direction()))


def _neighbours(top: _Topology, c: _Cylinder, upper: bool) -> List[Face]:
    """The faces round one end of the cylinder."""
    t = c.t1 if upper else c.t0
    out = []
    for f in c.faces:
        for e in f.Edges():
            if any(abs(c.t(p) - t) < 1e-3 for p in e.positions([i / 32 for i in range(33)])):
                out += [g for g in top.across(f, e) if not any(g.isSame(h) for h in c.faces) and not any(g.isSame(h) for h in out)]
    return out


def _mouth(top: _Topology, c: _Cylinder, upper: bool) -> Optional[float]:
    """Where along the axis the flat face is that this end of the cylinder meets square on,
    directly or past its chamfers and rounds (None: it meets no such face)."""
    seen: List[Face] = []
    ring = _neighbours(top, c, upper)
    for _ in range(4):
        for g in ring:
            if g.geomType() == "PLANE" and abs(g.normalAt().dot(c.z)) > .999:
                return c.t(g.Center())
        seen += ring
        ring = [h for g in ring if _is_round(g, c) for e in g.Edges() for h in top.across(g, e)
                if not any(h.isSame(k) for k in seen) and not any(h.isSame(k) for k in c.faces)]
    return None


def _is_open(top: _Topology, c: _Cylinder, upper: bool) -> bool:
    """Does the hole or shaft run out at this end (not onto a bottom or a shoulder)?"""
    s = c.z if upper else c.z * -1
    for g in _neighbours(top, c, upper):
        if g.geomType() == "PLANE":
            n = g.normalAt()
            if n.dot(s) > .5 or (abs(n.dot(c.z)) < .999 and n.dot(s) > 1e-6):
                return True
        elif _is_round(g, c):
            rad = [c.rad(p) for p in _points(g)]
            if (max(rad) > c.r * 1.01) if c.internal else (min(rad) < c.r * .99 and max(rad) < c.r * 1.001):
                return True
        elif c.internal and g.geomType() in ("CYLINDER", "SPHERE", "CONE", "TORUS"):
            ax = getattr(_surface(g), g.geomType().capitalize())().Position().Axis()
            if not c.coaxial(Vector(ax.Location()), Vector(ax.Direction())):
                return True                                  # it breaks out through a round wall
    return False


def _is_clear(shape: cq.Shape, c: _Cylinder, upper: bool) -> bool:
    """Is none of the part in the way beyond this end: can a tap or a nut get to it?"""
    s = c.z if upper else c.z * -1
    at = c.o + c.z * (c.t1 if upper else c.t0)
    if c.internal:
        return not shape.facesIntersectedByLine(at, s, direction="AlongAxis")
    # a shaft's own end face is on its axis: look just outside it, all round
    u = c.z.cross(Vector(1, 0, 0) if abs(c.z.x) < .9 else Vector(0, 1, 0)).normalized()
    v = c.z.cross(u)
    hits = 0
    for k in range(8):
        a = .3 + k * math.pi / 4
        p = at + (u * math.cos(a) + v * math.sin(a)) * (c.r * 1.02)
        hits += bool(shape.facesIntersectedByLine(p, s, direction="AlongAxis"))
    return hits < 4


def _start_end(shape: cq.Shape, top: _Topology, c: _Cylinder, start: Optional[str]) -> bool:
    """The end the thread starts at: True for the one at c.t1."""
    # ">" is the far end along the axis, taken to point towards +Z (or +X / +Y, whichever it is nearest)
    main = max((c.z.z, c.z.x, c.z.y), key=lambda x: round(abs(x), 6))
    far = main > 0
    opened = {up: _is_open(top, c, up) for up in (False, True)}
    if start is not None:
        up = far if start == ">" else not far
        if not opened[up] and opened[not up]:
            raise ValueError(f"thread: {_where(c)} is closed at its \"{start}\" end; leave start out, or use \"{'<' if start == '>' else '>'}\"")
        return up
    # the open end; of two, the one that can be got at, then the one in a flat face, then ">"
    ends = [up for up in (far, not far) if opened[up]]
    if len(ends) != 1:
        clear = [up for up in ends or (far, not far) if _is_clear(shape, c, up)]
        if not ends and len(clear) != 1:
            raise ValueError(f"thread: can't tell which end of {_where(c)} is open: give start, \">\" or \"<\"")
        ends = clear or ends
        ends = [up for up in ends if _mouth(top, c, up) is not None] or ends
    return ends[0]


def _where(c: _Cylinder) -> str:
    mid = c.o + c.z * ((c.t0 + c.t1) / 2)
    return f"the Ø{_num(2 * c.r, 3)} {'hole' if c.internal else 'shaft'} at ({', '.join(_num(v, 2) for v in mid.toTuple())})"


def _pick(shape: cq.Shape, sel) -> List[Face]:
    """The faces a selector string, Selector, Face, list of Faces or Workplane picks."""
    if isinstance(sel, (str, cq.Selector)):
        try:
            got = cq.Workplane(obj=shape).faces(sel).vals()
        except IndexError:                                   # CadQuery's "Nth" selectors, when nothing suits them
            got = []
    elif isinstance(sel, Workplane):
        got = sel.vals()
    else:
        got = list(sel) if isinstance(sel, (list, tuple)) else [sel]
    faces = [f for f in got if isinstance(f, Face)]
    if not faces or len(faces) != len(got):
        raise ValueError(f"thread: the threaded surface {sel!r} picks {'no face' if not faces else 'something that is not a face'}")
    every = shape.Faces()
    if not isinstance(sel, (str, cq.Selector)) and not all(any(f.isSame(g) for g in every) for f in faces):
        raise ValueError("thread: the threaded surface is not a face of this part as it is now")
    return faces


# ---------------------------------------------------------------------------- the Workplane methods


def threads(self: Workplane) -> List[Thread]:
    """The cosmetic threads put on this part so far."""
    out: List[Thread] = []
    w = self
    while w is not None:
        out = list(getattr(w, "_cosmetic_threads", ())) + out
        w = w.parent
    return out


def thread(
    self: Workplane,
    surface,
    start: Optional[str] = None,
    type: str = "metric",
    size: Union[str, float, None] = None,
    pitch: Optional[float] = None,
    length: Union[float, str, None] = None,
    tolerance: Optional[str] = None,
    id: Optional[str] = None,
    left: bool = False,
    color: Union[cq.Color, str] = "orange",
    diameter: Optional[float] = None,
) -> Workplane:
    """Put a cosmetic thread on holes or shafts of the part. The geometry isn't changed.

    :param surface: selector of the cylindrical faces to thread, e.g. "%CYLINDER" with a
        ``diameter``. Each hole and shaft picked gets the thread (corner fillets are passed over).
    :param start: the end the thread starts at: ">" the far end of the hole or shaft along its
        axis, "<" the near one. The axis points towards +Z, or +X / +Y if it is nearer that, so ">"
        is the top of an upright hole. Default: the open end. Where both are open, the one that
        can be got at from outside, then the one in a flat face, then ">".
    :param type: "metric" (default), "UNC" or "UNF".
    :param size: "M8", 8, "M10x1.25", "1/4". Default: worked out from the diameter.
    :param pitch: mm. Default: the size's standard (coarse) pitch.
    :param length: full thread from the start, mm, or "thru". Default: all of a through
        feature; a blind one's length less 5 pitches.
    :param tolerance: class, default 6H / 6g (2B / 2A for UN threads).
    :param id: name of the thread in the drawing, default T1, T2, ...
    :param left: a left-hand thread.
    :param color: colour of the threaded faces in the STEP file.
    :param diameter: only the holes and shafts modelled at this diameter, mm (the tap drill of a
        hole, not the thread's size). Default: any.
    :raises ValueError: when something can't be worked out, or the thread doesn't fit the feature.

    The surface may also be a Selector object, Faces or a Workplane of faces. The stack stays as
    it is, so the chain goes on as before. Export with :meth:`exportThreaded`.
    """
    shape = self.findSolid()
    if shape is None:
        raise ValueError("thread: there is no solid to thread yet")
    if start not in (None, "<", ">"):
        raise ValueError(f"thread start {start!r}: use \">\" or \"<\" for the far or near end along the axis, or leave it out "
                         "for the open end. The threaded surface comes first: thread(\"%CYLINDER\", \">\")")
    faces = _pick(shape, surface)
    for f in faces:
        if f.geomType() != "CYLINDER":
            raise ValueError(f"thread: the threaded surface {surface!r} picks a {f.geomType().lower()} face; threads go on cylinders")
    if id is not None and not re.fullmatch(r"[A-Za-z0-9_-]+", id):
        raise ValueError(f"thread id {id!r}: use letters, digits, - and _")
    if tolerance is not None and not re.fullmatch(r"[A-Za-z0-9]+", tolerance):
        raise ValueError(f"thread tolerance {tolerance!r}: use a class such as \"6H\"")
    if pitch is not None and not pitch > 0:
        raise ValueError("thread: the pitch has to be above 0")
    if diameter is not None and not diameter > 0:
        raise ValueError("thread: the diameter has to be above 0")
    if isinstance(length, str) and length.strip().lower() not in ("thru", "through"):
        raise ValueError(f"thread length {length!r}: give a length in mm or \"thru\"")
    if isinstance(length, (int, float)) and not length > 0:
        raise ValueError("thread: the length has to be above 0")
    kind = _kind(type, size)
    top = _Topology(shape)
    have = threads(self)
    said: List[str] = []
    say = lambda text: None if text in said else said.append(text)
    new: List[Thread] = []
    ids: Dict[tuple, str] = {}
    cyls = [c for c in _cylinders(faces) if c.turn() > .4]   # not the corner fillets
    if not cyls:
        raise ValueError(f"thread: the threaded surface {surface!r} picks only part cylinders (fillets), no hole or shaft")
    if diameter is not None:
        there = sorted({round(2 * c.r, 3) for c in cyls})
        cyls = [c for c in cyls if abs(2 * c.r - diameter) < 1e-3]
        if not cyls:
            raise ValueError(f"thread: the threaded surface {surface!r} has nothing of Ø{_num(diameter, 3)}; "
                             f"there is {', '.join('Ø' + _num(d, 3) for d in there)}")
    for c in cyls:
        where = _where(c)
        if any(_threaded(t, c) for t in have):
            raise ValueError(f"thread: {where} has a thread already")
        up = _start_end(shape, top, c, start)
        into = c.z * -1 if up else c.z
        end = _mouth(top, c, up)
        if end is None:
            end = c.t1 if up else c.t0
        p0 = c.o + c.z * end
        full = abs((c.t0 if up else c.t1) - end)
        # size and pitch
        if size is None:
            name, major, p = _guess_size(kind, 2 * c.r, pitch, c.internal)
        else:
            name, major, std, given = _parse_size(kind, size)
            if pitch is not None and given is not None and abs(pitch - given) > 1e-3:
                raise ValueError(f"thread: the size {size!r} and the pitch {pitch} disagree")
            p = pitch or given or std
            if p is None:
                raise ValueError(f"thread: {name} is not a standard size, give its pitch")
            if kind == "metric" and major in METRIC and not any(abs(p - q) < 1e-3 for q in METRIC[major]):
                say(f"thread: {name}x{_num(p)} is not a standard pitch (ISO 261: {', '.join(map(_num, METRIC[major]))})")
        if p >= major / 2:
            raise ValueError(f"thread: a pitch of {_num(p)} is too coarse for {name}")
        if c.internal:
            if 2 * c.r > major - .2 * p:
                raise ValueError(f"thread: {where} is too big for {name}x{_num(p)}; model it at the tap drill size, Ø{_num(major - p, 2)}")
            if 2 * c.r < major - 1.4 * p:
                say(f"thread: {where} is small for {name}x{_num(p)}: the tap drill is Ø{_num(major - p, 2)}")
        elif abs(2 * c.r - major) > .25 * p:
            raise ValueError(f"thread: {where} doesn't suit {name}x{_num(p)}; model it at Ø{_num(major)}")
        # length
        runs_out = _is_open(top, c, not up)
        if length is None:
            thru = runs_out
            depth = full if thru else round(full - RUNOUT * p, 4)
            if depth < p:
                raise ValueError(f"thread: {where} is blind and {_num(full, 2)} long, too short to leave {RUNOUT} pitches "
                                 f"({_num(RUNOUT * p, 2)}) below {name}x{_num(p)}: give the thread's length")
        elif isinstance(length, str):
            thru, depth = True, full
        else:
            if length > full + 1e-3:
                raise ValueError(f"thread: a length of {_num(length)} is more than {where} has from its start ({_num(full, 3)})")
            thru, depth = runs_out and abs(length - full) < 1e-3, float(length)
        desig = _designate(kind, name, major, p, tolerance, c.internal, left)
        # one ID for the holes of this call that are threaded alike
        key = (desig, thru, None if thru else round(depth, 3))
        if key not in ids:
            used = {t.id for t in have} | set(ids.values())
            if id is None:
                n = 1
                while f"T{n}" in used:
                    n += 1
                ids[key] = f"T{n}"
            elif ids:
                raise ValueError(f"thread: the surfaces picked for {id!r} get different threads or lengths; thread them separately")
            elif id in used:
                raise ValueError(f"thread: there is a thread {id!r} already")
            else:
                ids[key] = id
        new.append(Thread(ids[key], desig, major, p, depth, thru, c.internal, c.r, p0, into,
                          cq.Color(color) if isinstance(color, str) else color, LAYER))
    for text in said:
        warnings.warn(text, stacklevel=2)
    out = self.newObject(self.objects)
    out._cosmetic_threads = tuple(new)
    return out


def _threaded(t: Thread, c: _Cylinder) -> bool:
    """Is thread `t` on cylinder `c`?"""
    if t.internal != c.internal or abs(t.radius - c.r) > TOL or not c.coaxial(t.start, t.direction):
        return False
    a, b = sorted((c.t(t.start), c.t(t.start + t.direction * t.length)))
    return b > c.t0 + TOL and a < c.t1 - TOL


def threadAssembly(self: Workplane, name: str = "part", color: Optional[cq.Color] = None) -> cq.Assembly:
    """The part as a ``cq.Assembly`` with its threaded faces named, coloured and on their layer."""
    shape = self.findSolid()
    if shape is None:
        raise ValueError("there is no solid to export")
    # holes made with one tool can be the same face placed twice, and XDE loses the name of a
    # placed face: give each its own, in place
    flat = ShapeUpgrade_RemoveLocations()
    flat.Remove(shape.wrapped)
    shape = cq.Shape.cast(flat.GetResult())
    assy = cq.Assembly(shape, name=name, color=color)
    # the faces as they are now: later cuts and fillets make new ones
    cyls = _cylinders([f for f in shape.Faces() if f.geomType() == "CYLINDER"])
    for t in threads(self):
        on = [c for c in cyls if _threaded(t, c)]
        if not on:
            raise ValueError(f"thread {t.id} ({t.designation}): its Ø{_num(2 * t.radius, 3)} cylinder is not in the part any more. "
                             "Call thread() after moving, rotating or mirroring the part")
        for c in on:
            for f in c.faces:
                assy.addSubshape(f, name=t.name, color=t.color, layer=t.layer)
    return assy


def _missing(path: Path, threads: List[Thread]) -> List[str]:
    """IDs of the threads whose names are not in a STEP file."""
    if not path.exists():
        return sorted({t.id for t in threads})
    text = path.read_text(errors="replace").replace("\n", "").replace("\r", "")
    return sorted({t.id for t in threads if t.name not in text})


def exportThreaded(self: Workplane, path: str, name: str = "part", color: Optional[cq.Color] = None, **kwargs) -> Workplane:
    """Write the part and its cosmetic threads to a STEP file (``kwargs`` go to ``Assembly.export``)."""
    if not re.search(r"\.(step|stp)$", str(path), re.I):
        raise ValueError(f"{path}: cosmetic threads are kept in STEP files only (.step, .stp)")
    assy = self.threadAssembly(name, color)
    threads = self.threads()
    path = Path(path)
    # written beside it first, so a failed export leaves the file there as it was
    with tempfile.TemporaryDirectory(dir=path.parent, prefix=".cq_threads_") as tmp:
        out = Path(tmp) / ("part" + path.suffix)
        assy.export(str(out), **kwargs)
        if _missing(out, threads) and exportStepMeta:
            # CadQuery before 2.7: Assembly.export leaves out what addSubshape gave the faces
            # (its exportStepMeta writes them, for the children of an assembly)
            whole = cq.Assembly(name=name).add(assy.obj, name=f"{name}_part", color=color)
            for face, label in assy._subshape_names.items():
                whole.addSubshape(face, label, assy._subshape_colors.get(face), assy._subshape_layers.get(face))
            exportStepMeta(whole, str(out), **{k: v for k, v in kwargs.items() if k in ("write_pcurves", "precision_mode")})
        lost = _missing(out, threads)
        if lost:
            raise RuntimeError(f"{path} not written: CadQuery {cq.__version__} leaves the names of faces out of STEP files "
                               f"(thread {', '.join(lost)}); use CadQuery 2.7 or later")
        os.replace(out, path)
    return self


for _f in (thread, threads, threadAssembly, exportThreaded):
    setattr(Workplane, _f.__name__, _f)
