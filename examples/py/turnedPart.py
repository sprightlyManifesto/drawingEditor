"""The turned part (TP-0001): a shaft on an axis along X, Ø20 (datum A) / Ø30 / Ø40 x 5
collar / Ø20 (datum B), 50 long from x 10 to x 60, R1 root fillets.

- Datum B end (x 60): a Torx T40 (ISO 10664 hexalobular) socket, 5 deep.
- Datum A end (x 10): a flat on top (+Z), 4 long from the end face, 18 across from the flat
  to the far side of the Ø20.

Writes step/turnedPart.step (bracket_assembly.py stands it on end).
"""
import math

import cadquery as cq
from pathlib import Path

STEP = Path(__file__).resolve().parent.parent / "step"   # examples/step, wherever this is run from
from cadquery import Workplane as WP
from cadquery.selectors import RadiusNthSelector as NthR

pts = [(0,0),(10,0),(10,10),(20,10),(20,15),(40,15),(40,20),(45,20),(45,10),(60,10),(60,0)]

a = WP().polyline(pts).close().revolve(360,(0,0),(1,0))

a = a.faces(">X[1]").edges(NthR(0)).fillet(1)
a = a.faces(">X[2]").edges(NthR(0)).fillet(1)
a = a.faces(">X[3]").edges(NthR(0)).fillet(1)

# Torx T40 socket (ISO 10664: A 5.58 point to point, B 3.99 across the flanks), 5 deep:
# a Ø A disc less six Ø 2*RI flank cutters centred between the lobes, lobe tips rounded RE
T40_A, T40_B, RI, RE = 5.58, 3.99, 1.13, 0.43
SOCKET_DEPTH = 5.0
END_B = 60.0
socket = cq.Solid.makeCylinder(T40_A / 2, SOCKET_DEPTH, cq.Vector(END_B - SOCKET_DEPTH, 0, 0), cq.Vector(1, 0, 0))
for k in range(6):
    t = math.radians(30 + 60 * k)
    c = T40_B / 2 + RI
    cutter = cq.Solid.makeCylinder(RI, SOCKET_DEPTH + 1, cq.Vector(END_B - SOCKET_DEPTH - 0.5, c * math.cos(t), c * math.sin(t)), cq.Vector(1, 0, 0))
    socket = socket.cut(cutter)
sock = WP().add(socket)
try:  # round the lobe tips (the edges along X where the disc meets the flank cutters)
    sock = sock.edges("|X").fillet(RE)
except Exception:
    pass
a = a.cut(sock)

# flat on the datum A end: 4 long from the end face (x 10), 18 from the flat to the far side
END_A, FLAT_L, ACROSS = 10.0, 4.0, 18.0
h = ACROSS - 10.0                     # the flat's height above the axis
a = a.cut(WP().box(FLAT_L + 1, 22, 5, centered=(False, True, False)).translate((END_A - 1, 0, h)))

if __name__ == "__main__":
    print(f"turned part: volume {a.val().Volume():.1f}, faces {len(a.faces().vals())}")
    cq.exporters.export(a, str(STEP / "turnedPart.step"))
