from cadquery import Workplane as WP
import cadquery as cq
from math import sin, cos, asin, pi
import cq_threads

# Bought parts. Supplier codes looked up December 2026: check them, and the stock, before ordering.
#
# 2  return spring    Smalley CM06-M9 crest-to-crest wave spring, carbon steel (CM06-M9-S17: 17-7 stainless)
#                     6 bore, 4 shaft, 6.6 free, 12 N at 3.18 high, 3.51 N/mm      https://www.smalley.com/wave-spring/cm06-m9
# 1  thrust bearing   F6-12M, 6 x 12 x 4.5, grooved races
#                     EZO F6-12M: Zoro G2401570, or 123bearing F6-12-M-EZO
# 1  wing bolt        DIN 316 M6x30, full thread, A2 stainless, rounded wings 33 across, 13 under the head
#                     Aspen Fasteners ME258-610X30 (sold in bulk)
#                     American Form, wings a little different from the model: Accu SWI-M6-30-A2 (32 across), Westfield Fasteners WF49315
# 1  roller screw     ISO 14581 M3x12 countersunk, T10, A2 stainless
#                     Accu SHK-M3-12-V2-A2, Westfield Fasteners WF26612, TC Fixings A2MSTC03012
# 1  stop screw       ISO 4026 (DIN 913) M4x16 set screw, flat point, 2 hexagon socket, A2 stainless
#                     Accu SSF-M4-16-A2, Fuller Fasteners S040-004-0016
# 1  pivot pin        ISO 8734 (DIN 6325) 4 m6 x 16 dowel pin, hardened steel; tight in one plate only, or it holds the jaws apart
#                     Elesa+Ganter DIN 6325-4M6-16-ST, Metric Threaded Products 6325004016, Spaenaur 238-128

L = 150
W2 = 30
rampW = 16
innerW = 8
wall = 2
outerW = innerW + wall*2
padL = 20
plungerL = 35
plungerD = 4
bodyZ = 5                   # where the front of outerHandle is: its pockets, holes and slot stay with the parts they are for
# lever: pivots on the inner part, pushes the plungers with a brass roller each side
plungerTop = plungerL-5     # released
plungerTravel = 3
springFree = 6.6            # return springs, down to 3.18 high
springPreload = 0.3         # squeezed by this when released
headL = plungerTop-padL-(springFree-springPreload)      # the plunger's head, above the spring standing on the grip pad
rollerR = 4
pinD = 4
thickIn,thickOut = rampW/2,W2/2        # the thick part of the plates beside the ramps, from the middle
pivotYZ = ((thickIn+thickOut)/2,plungerTop+rollerR-plungerTravel/2)      # half the travel each side of level, so the rollers hardly slide

hingePlate = WP().rect(L,W2).extrude(wall/2,both=True).translate((L/2,0,0))
hingePlate = hingePlate.cut(WP().rect(100,10).extrude(10,both=True)).edges("|Z").fillet(1)

pullBlock = WP().rect(innerW,W2).circle(5/2).extrude(10)

# jaws: jawGap apart when open, gripGap apart after gripPull of pull, of which the first bit takes up padClearance
jawGap = 3
gripGap = 1
gripPull = 5
padClearance = 0.25         # between the pads' ramps and outerHandle's
rampSlope = ((jawGap-gripGap)/2+padClearance)/gripPull
padT = (innerW-jawGap)/2
x2 = 5                      # plungers, from the middle
ribX = 8                    # outside of the rib round the plunger, and of the thick part of the plates round the pin and stop screw
rampX = 8                   # outside of the ramps at the front of outerHandle, bodyZ up
def padZ(fromMiddle):       # a distance from the middle of the assembly, as a height on the pad
    return fromMiddle-jawGap/2
gripPad = WP().rect(padL,W2).extrude(padT).edges("|Z").fillet(1)
rampEnds = [padZ(rampX+rampSlope*(bodyZ-at)) for at in (0,padL)]       # at the pad's front and back
gripPad = gripPad.union(WP("XZ").polyline([(padL/2,0),(padL/2,rampEnds[0]),(-padL/2,rampEnds[1]),(-padL/2,0)]).close().extrude(rampW/2,both=True))
gripPad = gripPad.union(WP().rect(padL,6).extrude(padZ(ribX)))
gripPad = gripPad.cut(WP("YZ").moveTo(0,padZ(x2)).circle(4.1/2).extrude(50,both=True))
# (its ramp's front corners are rounded once it is part of fusedInner)
#engraving
depth = 0.2
N = 20
engravingForm = WP().workplane(offset=depth).lineTo(0,W2).close().offset2D(0.1).extrude(-0.3,taper=-15)
for n in range(N):
    theta = (360.0*n)/N
    gripPad = gripPad.cut(engravingForm.rotate((0,0,0),(0,0,1),theta))
    gripPad = gripPad.cut(engravingForm.translate((0,7,0)).rotate((0,0,0),(0,0,1),theta+(360/N/2)))

plunger = WP().circle(plungerD/2).extrude(plungerL)
plunger = plunger.union(WP().workplane(offset=plungerL).circle(6/2).extrude(-headL))

def waveSpring(height):
    """bought: Smalley CM06-M9 at a height: 13 turns of 0.15 x 0.61 strip, 2.5 waves a turn, standing on z 0"""
    turns, waves, st, ri, ro = 13, 2.5, 0.15, 2.29, 2.9
    n = int(turns*waves*8)
    def mid(p):         # the strip's height along it; crests of one turn 0.005 off the next one's
        return [p*turns*i/n+(p-st-0.005)/2*sin(2*pi*waves*turns*i/n) for i in range(n+1)]
    lo,hi = st,1
    for i in range(40):
        p = (lo+hi)/2
        lo,hi = (p,hi) if max(mid(p))-min(mid(p))+st < height else (lo,p)
    zs = mid(p)
    def edge(r,dz):
        return cq.Edge.makeSpline([cq.Vector(r*cos(2*pi*turns*i/n),r*sin(2*pi*turns*i/n),h-min(zs)+dz) for i,h in enumerate(zs)])
    e = [edge(ri,0),edge(ro,0),edge(ro,st),edge(ri,st)]
    faces = [cq.Face.makeRuledSurface(e[k],e[(k+1)%4]) for k in range(4)]
    for at in (0,1):
        faces.append(cq.Face.makeFromWires(cq.Wire.makePolygon([c.positionAt(at) for c in e],close=True)))
    return WP(obj=cq.Solid.makeSolid(cq.Shell.makeShell(faces)))

# bought: dowel pin ISO 8734 4x16
pin = WP("YZ").circle(pinD/2).extrude(ribX,both=True).edges().chamfer(0.5)

y,z = pivotYZ
rollerYZ = (0.1131,plungerTop-plungerTravel+rollerR)        # lever parallel, plungers pushed in
loadArm = ((y-rollerYZ[0])**2+(z-rollerYZ[1])**2)**0.5      # pivot to rollers; the mechanical advantage is the hand's distance from the pivot over this
leverOpen = 2*asin(plungerTravel/2/loadArm)*180/pi          # degrees from parallel with the body to plungers released
leverT = 3
leverOut = 7                # how far it stands out of outerHandle when parallel with it
# the stop: an M4x16 set screw (ISO 4026) across the inner part, in a closed slot in the lever that holds it at both ends of its travel
stopR = 25                  # from the pivot
stopYZ = (y,z+stopR)
stopD = 4
rearGap = 5                 # left behind the inner part when it is pulled in flush with the front of outerHandle
pullMax = bodyZ+rearGap     # how far the inner part, and the lever with it, can be pulled back in outerHandle

def slotAt(angle):           # where the screw is along the slot, the lever opened by this many degrees
    a = angle*pi/180
    return (y+(stopYZ[0]-y)*cos(a)-(stopYZ[1]-z)*sin(a), z+(stopYZ[0]-y)*sin(a)+(stopYZ[1]-z)*cos(a))
outY = (W2+12)/2+leverOut
# the lever's outline, parallel with the body: nose, below the pivot, knuckle, end (outside and back corners), behind the slot.
# Fixed, whatever the pivot and slot do. Its back edge stays inside outerHandle when released, so no gap opens between them
backY,backZ = -8.954,120.5
leverTop = z+((backY-y)**2+(backZ-z)**2)**0.5+2     # as high as it reaches as it swings
handle = cq.Sketch()
for cy,cz,cr in ((*rollerYZ,3.5),(10,32.5,6),(outY-7,46,7),(outY-4,118.5,4),(backY,backZ,2),(3.546,56.652,6.5)):
    handle = handle.arc((cy,cz),cr,0,360)
handle = WP("YZ").placeSketch(handle.hull()).extrude(leverT/2,both=True)
handle = handle.cut(WP("YZ").center(y,z).circle(pinD/2).extrude(10,both=True))
handle = handle.cut(WP("YZ").center(*rollerYZ).circle(3.2/2).extrude(10,both=True))
# the closed slot, 0.2 wider than the screw, which meets its ends with the lever parallel and with the plungers released
slotPlay = 0.1
trim = slotPlay/stopR*180/pi      # its ends' centres come in by the play, so that they touch the screw
for a in (trim,leverOpen-trim):
    handle = handle.cut(WP("YZ").center(*slotAt(a)).circle(stopD/2+slotPlay).extrude(10,both=True))
def slotSide(d):             # a point each end and the middle, d further from the pivot than the screw
    k = (stopR+d)/stopR
    return [(y+(q[0]-y)*k,z+(q[1]-z)*k) for q in (slotAt(trim),slotAt(leverOpen/2),slotAt(leverOpen-trim))]
o,i = slotSide(stopD/2+slotPlay),slotSide(-stopD/2-slotPlay)
handle = handle.cut(WP("YZ").moveTo(*o[0]).threePointArc(o[1],o[2]).lineTo(*i[2]).threePointArc(i[1],i[0]).close().extrude(10,both=True))
# room for the plungers' heads, which come in as the jaws close: 0.5 clear, pushed in and released
def leverAt(w,angle):
    return w.rotate((0,y,z),(1,y,z),-angle)
heads = WP("XY").rect(20,7.6).extrude(-30)
handle = handle.cut(heads.translate((0,0,plungerTop-plungerTravel+0.5)))
handle = handle.cut(heads.translate((0,0,plungerTop+0.5)).rotate((0,10,32.5),(1,10,32.5),17.254))

# the rollers: two brass cylinders held to the lever by an M3x12 countersunk screw through one into the other
rollerL = outerW/2-leverT/2
rollerCsk = WP("YZ").circle(rollerR).extrude(rollerL).cut(WP("YZ").circle(3.2/2).extrude(rollerL))
rollerCsk = rollerCsk.faces(">X").edges("%CIRCLE").edges(cq.selectors.RadiusNthSelector(0)).chamfer((6.3-3.2)/2)
rollerCsk = rollerCsk.translate((leverT/2,0,0))
rollerTapped = WP("YZ").circle(rollerR).circle(2.5/2).extrude(-rollerL).translate((-leverT/2,0,0))      # M3

clearance  = 0.5
t = wall*2 + innerW + clearance
endWall = 6         # what the wing bolt pulls against
outerL = L + pullMax - bodyZ + endWall
rearZ = bodyZ + outerL
slotW = 3.5
outerHandle = WP().workplane(offset=bodyZ).rect(t+12,W2+12).extrude(outerL)
outerHandle = outerHandle.edges("|Z").fillet(5)
outerHandle = outerHandle.faces("<Z").chamfer(10,2)      # front: 2 in from the sides, 10 back
outerHandle = outerHandle.cut(WP().rect(t,W2+clearance).extrude(rearZ-endWall))
# slot for the lever, for all of its swing and of the pull
slotZ = (19.5,leverTop+pullMax+1)
outerHandle = outerHandle.cut(cq.Workplane(obj=cq.Solid.makeBox(slotW,50,slotZ[1]-slotZ[0],cq.Vector(-slotW/2,W2/2-1,slotZ[0]))))
# holes to fit the pivot pin, the rollers and the stop screw through: in line only with the wing bolt out and the inner part 6.5 forward
fitZ = -6.5
outerHandle = outerHandle.cut(WP("YZ").center(y,z+fitZ).circle(pinD/2+0.1).extrude(50,both=True))
outerHandle = outerHandle.cut(WP("YZ").center(0,plungerTop+rollerR+fitZ).circle(rollerR+0.25).extrude(50,both=True))
outerHandle = outerHandle.cut(WP("YZ").center(stopYZ[0],stopYZ[1]+fitZ).circle(stopD/2+0.2).extrude(50))
# M6 clearance for the wing bolt
outerHandle = outerHandle.cut(WP().circle(6.6/2).extrude(rearZ))
# bought: set screw ISO 4026 M4x16
stopScrew = WP("YZ").circle(stopD/2).extrude(ribX,both=True).cut(WP("YZ").workplane(offset=ribX).polygon(6,2/cos(pi/6)).extrude(-2))

def cskScrew(length):
    """bought: ISO 14581 M3 countersunk screw with a T10 hexalobular socket (ISO 10664), top of the head at z 0"""
    d, dk, k = 3, 5.5, 1.65
    A, B, t, Ri, Re = 2.8, 2.05, 0.8, 0.6, 0.2      # socket across the lobes, across the flanks, depth, flank and lobe tip radii
    s = WP("XZ").lineTo(dk/2,0).lineTo(dk/2,-(k-(dk-d)/2)).lineTo(d/2,-k).lineTo(d/2,-length).lineTo(0,-length).close().revolve(360,(0,0,0),(0,1,0))
    flanks = [((B/2+Ri)*cos(n*pi/3),(B/2+Ri)*sin(n*pi/3)) for n in range(6)]
    socket = cq.Sketch().circle(A/2).push(flanks).circle(Ri,mode="s").reset().vertices().fillet(Re)
    return s.cut(WP().placeSketch(socket).extrude(-t))

def threaded(w,d):
    """cosmetic thread all along the cylinders of this diameter (tap drill of a hole, outside of a screw); a thread doesn't follow the part, so place it first"""
    return w.thread("%CYLINDER",diameter = d,length = "thru")

insertD = 7
insertSq = 4        # thickness of its square
def threadedInsert():
    """brass M6 insert for the pull block, its rear end at z 0; the 7.9 square bears on the block's front and can't turn between the plates"""
    s = WP().circle(insertD/2).extrude(-10).union(WP().workplane(offset=-10).rect(innerW-0.1,innerW-0.1).extrude(-insertSq))
    s = s.faces("<Z").edges().chamfer(0.4)
    return s.cut(WP().circle(5/2).extrude(-10-insertSq))

bearingH = 4.5
def thrustBearing():
    """bought: F6-12M thrust ball bearing, 6 x 12 x 4.5, standing on z 0, without its cage"""
    ballD, pitchR, race = 2.381, 4.55, 1.45
    balls = WP().workplane(offset=bearingH/2).polarArray(pitchR,0,360,8).sphere(ballD/2)
    groove = WP("XZ").center(pitchR,bearingH/2).circle(ballD/2).revolve(360,(-pitchR,0,0),(-pitchR,1,0))
    washers = [WP().workplane(offset=h).circle(12/2).circle(bore/2).extrude(race).cut(groove) for h,bore in ((0,6.2),(bearingH-race,6))]
    return WP(obj=cq.Compound.makeCompound([x for w in (*washers,balls) for x in w.solids().vals()]))

def wingBolt(length):
    """bought: DIN 316 M6 wing screw, simplified: underside of the head at z 0, wings along Y"""
    d, d2, d3, e, h, m, g = 6, 13, 11, 33, 17, 6, 2.7
    lobe = 5.5
    w = WP().circle(d2/2).workplane(offset=m).circle(d3/2).loft().union(WP().circle(d/2).extrude(-length))
    a,b = e/2-lobe, h-lobe
    c = (b**2+a**2)**0.5
    n = (b/c*lobe,-a/c*lobe)       # from the lobe's centre, square to its arm
    for k in (1,-1):
        arm = WP("YZ").polyline([(0,0.5),(k*d3/2,0.5),(k*(a+n[0]),b+n[1]),(k*(a-n[0]),b-n[1]),(0,m)]).close().extrude(g/2,both=True)
        w = w.union(arm).union(WP("YZ").center(k*a,b).circle(lobe).extrude(g/2,both=True))
    return w

def plateR(w):
    return w.rotate((0,0,0),(0,1,0),-90).translate((-5,0,0))

def plateL(w):
    return plateR(w).rotate((0,0,0),(0,0,1),180)

def gripPadAt(w):
    return w.rotate((0,0,0),(0,1,0),90).translate((innerW/2-padT,0,padL/2))

# the inner part: hinge plates, pull block and grip pads as one piece
fusedInner = pullBlock.translate((0,0,L-10))
for w in (plateL(hingePlate), gripPadAt(gripPad)):
    fusedInner = fusedInner.union(w).union(w.rotate((0,0,0),(0,0,1),180))
# thicker plates both sides of the ramps, to bear the pivot pin and the stop screw on the lever's side: from the front to just behind the screw
thickZ = stopYZ[1]+stopD/2+3
thick = WP("XZ").polyline([(innerW/2+1,0),(ribX,0),(ribX,thickZ),(outerW/2,thickZ+ribX-outerW/2),(innerW/2+1,thickZ+ribX-outerW/2)]).close().extrude(-(thickOut-thickIn))
thick = thick.translate((0,thickIn,0)).edges("|X and >Y and <Z").fillet(1)
for w in (thick,thick.mirror("XZ")):
    fusedInner = fusedInner.union(w).union(w.mirror("YZ"))
fusedInner = fusedInner.clean()
# the ramps' front corners, down to the thick parts
fusedInner = fusedInner.edges(cq.selectors.BoxSelector((-50,-rampW/2-.1,-.1),(50,rampW/2+.1,.1))).edges("|X").edges("<Y or >Y").fillet(1)
fusedInner = fusedInner.cut(WP().workplane(offset=L-15).circle(insertD/2+0.05).extrude(20))      # for the threaded insert
fusedInner = fusedInner.cut(WP("YZ").center(*pivotYZ).circle(pinD/2).extrude(50,both=True))      # pivot pin
# stop screw: tapped in one plate only and free in the other, so it doesn't hold the jaws apart
fusedInner = fusedInner.cut(WP("YZ").center(*stopYZ).circle(stopD/2+0.15).extrude(50)).cut(WP("YZ").center(*stopYZ).circle(3.3/2).extrude(-50))
fusedInner = threaded(fusedInner,3.3)

# pockets in outerHandle for the grip pads where they sit, 0.25 clear of their faces in the YZ plane (and the ramps)
padForm = gripPadAt(gripPad.union(WP().rect(padL,5).extrude(padZ(ribX))))    # plunger bore filled, or a sliver is left in it
for w in (padForm, padForm.translate((padClearance,0,0))):
    outerHandle = outerHandle.cut(w).cut(w.rotate((0,0,0),(0,0,1),180))
# room for the thick parts of the plates
thickTop = thickZ+ribX-outerW/2+pullMax+padClearance
y0,y1 = thickIn-padClearance,(W2+clearance)/2
for yy in (y0,-y1):
    outerHandle = outerHandle.cut(cq.Workplane(obj=cq.Solid.makeBox(2*(ribX+padClearance),y1-y0,thickTop,cq.Vector(-ribX-padClearance,yy,0))))
# room above the pads' centre ribs (6 wide) for them and the plungers' heads to move back by pullMax
outerHandle = outerHandle.cut(WP().workplane(offset=padL/2).rect(2*(ribX+padClearance),6).extrude(plungerTop+pullMax+0.25-padL/2))



assy = cq.Assembly()
assy.add(plunger.translate((x2,0,-5)),color= cq.Color(0.0,0.7,0.7),name="plungerLeft")
assy.add(fusedInner,color= cq.Color(0.7,0.7,0),name="fusedInner")
assy.add(plunger.translate((-x2,0,-5)),color= cq.Color(0.0,0.7,0.7),name="plungerRight")
assy.add(pin.translate((0,y,z)),color= cq.Color(0.0,0.7,0.7),name="pin")
# lever and plungers as released; leverAt(...,0) is parallel with the body, the plungers then 3 further in
for k,n in ((1,"springLeft"),(-1,"springRight")):
    assy.add(waveSpring(springFree-springPreload).translate((k*x2,0,padL)),color= cq.Color(0.6,0.6,0.65),name=n)
brass = cq.Color(0.85,0.65,0.2)
assy.add(leverAt(handle,leverOpen),color= cq.Color(0.0,0.7,0.7),name="handle")
assy.add(leverAt(rollerCsk.translate((0,*rollerYZ)),leverOpen),color= brass,name="rollerCsk")
assy.add(threaded(leverAt(rollerTapped.translate((0,*rollerYZ)),leverOpen),2.5),color= brass,name="rollerTapped")
assy.add(threaded(leverAt(cskScrew(12).rotate((0,0,0),(0,1,0),90).translate((outerW/2,*rollerYZ)),leverOpen),3),color= cq.Color(0.3,0.3,0.3),name="rollerScrew")
assy.add(WP().circle(17/2),name="diaSketch")
assy.add(outerHandle,name="outerHandle",color=cq.Color(0.2,0.2,0.2,0.2))
assy.add(threaded(stopScrew.translate((0,*stopYZ)),stopD),color= cq.Color(0.3,0.3,0.3),name="stopScrew")
assy.add(threaded(threadedInsert().translate((0,0,L)),5),color= brass,name="threadedInsert")
assy.add(thrustBearing().translate((0,0,rearZ)),color= cq.Color(0.8,0.8,0.85),name="thrustBearing")
assy.add(threaded(wingBolt(30).translate((0,0,rearZ+bearingH)),6),color= cq.Color(0.7,0.7,0.7),name="wingBolt")

show_object(assy)
