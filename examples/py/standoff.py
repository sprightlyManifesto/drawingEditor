from cadquery import Workplane as WP
import cadquery as cq
from pathlib import Path

STEP = Path(__file__).resolve().parent.parent / "step"   # examples/step, wherever this is run from

a = WP().circle(10/2).circle(5/2).extrude(10)

cq.exporters.export(a,str(STEP / "standoff.step"))