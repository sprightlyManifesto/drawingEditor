from cadquery import Workplane as WP
import cadquery as cq
from math import sin, cos, pi
L = 150
W = 45
W2 = 30
rampW = 16
innerW = 8
wall = 2
outerW = innerW + wall*2
padL = 20
plungerL = 35
plungerD = 4
clearance = 0.1
pivotYZ = (19,plungerL-4)

hingePlate = WP().rect(L,W2).extrude(wall/2,both=True).translate((L/2,0,0))
hingePlate = hingePlate.cut(WP().rect(padL*2,16.2).extrude(wall).translate((0,0,-1)))
a,b  = padL/4, (W2+rampW)/4
padMountPts = [(a,b),(-a,b),(0,b),(0,-b),(a,-b),(-a,-b)]
a  = W2/3
pullBlockMountPts = [(5,a),(5,-a)]
hingePlate = hingePlate.cut(WP().center(padL/2,0).pushPoints(padMountPts).circle(2.2/2).extrude(10,both=True))
hingePlate = hingePlate.cut(WP().center(L-10,0).pushPoints(pullBlockMountPts).circle(2.2/2).extrude(10,both=True))
hingePlate = hingePlate.cut(WP().rect(100,10).extrude(10,both=True))
hingePlate = hingePlate.faces(">Z").edges("%CIRCLE").chamfer(0.9)
hingePlate = hingePlate.edges("|Z").fillet(1)

pullBlock = WP().rect(innerW,W2).circle(5/2).extrude(10)

padT = 2
gripPad = WP().rect(padL,W2).extrude(padT)
gripPad = gripPad.union(WP().rect(padL,rampW).extrude(6))
gripPad = gripPad.cut(WP("YZ").moveTo(0,3).circle(4.1/2).extrude(50,both=True))
gripPad = gripPad.edges("|Z").fillet(1)
gripPad = gripPad.cut(WP("XZ").workplane(offset=3).moveTo(-padL/2,4).lineTo(padL/2-5,6).lineTo(-padL/2,6).close().extrude(10))
gripPad = gripPad.cut(WP("XZ").workplane(offset=-3).moveTo(-padL/2,4).lineTo(padL/2-5,6).lineTo(-padL/2,6).close().extrude(-10))
gripPad = gripPad.cut(WP().pushPoints(padMountPts).circle(1.6/2).extrude(10))

#engraving
depth = 0.2
N = 20
engravingForm = WP().workplane(offset=depth).lineTo(0,W2).close().offset2D(0.1).extrude(-0.3,taper=-15)
for n in range(N):
    theta = (360.0*n)/N
    gripPad = gripPad.cut(engravingForm.rotate((0,0,0),(0,0,1),theta))
    gripPad = gripPad.cut(engravingForm.translate((0,7,0)).rotate((0,0,0),(0,0,1),theta+(360/N/2)))

pts = [(0,1,-0.1)]

plunger = WP().circle(plungerD/2).extrude(plungerL)
plunger = plunger.union(WP().workplane(offset=plungerL).circle(6/2).extrude(-5))

pin = WP("YZ").circle(6/2).extrude(25/2,both=True).edges().chamfer(1)

y,z = pivotYZ
x = 6
handle = WP().rect(100,25).extrude(3/2,both=True).translate((-40,0,0))
#handle = handle.faces("<X").edges("|Z").fillet(2)
handle = handle.edges(">Y and >X").fillet(17)
handle = handle.edges("<Y and >X").fillet(2)
handle = handle.edges("|Z and <X").fillet(2)
handle = handle.union(WP().moveTo(-8,0).lineTo(-80,0).lineTo(-5,-18).close().offset2D(4).extrude(3/2,both=True))
handle = handle.rotate((0,0,0),(0,1,0),90)

bodyL = 150
bodyLeft = WP("YZ").rect(W,bodyL).extrude(15).translate((0,0,bodyL/2+5)).faces(">X").edges("|Z").fillet(10)
cutOutL = 145
bodyLeft = bodyLeft.cut(WP("YZ").rect(W2+0.5,cutOutL).extrude(outerW/2+0.1,both=True).translate((0,0,cutOutL/2+5)).edges("|X").fillet(2))

case

x2 = 5
assy = cq.Assembly()
assy.add(plunger.translate((x2,0,0)),color= cq.Color(0.0,0.7,0.7),name="plungerLeft")
assy.add(pullBlock.translate((0,0,L-10)),color= cq.Color(0.0,0.7,0.7),name="pullerBlock")
assy.add(plunger.translate((-x2,0,0)),color= cq.Color(0.0,0.7,0.7),name="plungerRight")
assy.add(pin.translate((0,y,z)),color= cq.Color(0.0,0.7,0.7),name="pin")
assy.add(handle.rotate((0,0,0),(1,0,0),-10).translate((0,y,z)),color= cq.Color(0.0,0.7,0.7),name="handle")
assy.add(WP().circle(17/2),name="diaSketch")
assy.add(hingePlate.rotate((0,0,0),(0,1,0),-90).translate((5,0,0)),color= cq.Color(0.7,0.7,0),name="hingePlateL")
assy.add(gripPad.rotate((0,0,0),(0,1,0),90).translate((innerW/2-padT,0,padL/2)),name= "gripPadL")
assy.add(hingePlate.rotate((0,0,0),(0,1,0),-90).translate((-5,0,0)),color= cq.Color(0.7,0.7,0),name="hingePlateR")
assy.add(gripPad.rotate((0,0,0),(0,1,0),90).translate((innerW/2-padT,0,padL/2)).rotate((0,0,0),(0,0,1),180),name= "gripPadR")
show_object(assy)