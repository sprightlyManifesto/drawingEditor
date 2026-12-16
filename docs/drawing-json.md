# Drawing JSON reference

A drawing is one JSON file: the STEP part to draw, the sheet and title block, and a list of views. Each view holds its annotations (dimensions, GD&T frames, datums, notes, threads) and the views made from it (projected, section and detail views).

- **Units:** model sizes and points are in model millimetres. Sheet positions are in sheet millimetres from the bottom-left corner of the sheet.
- **Selectors:** geometry is picked with CadQuery-style selector strings such as `faces('%CYLINDER').faces('<X')`. See [Selectors](#selectors).
- **Optional fields:** everything not marked *required* can be left out.
- **Editor keys:** see [Keyboard shortcuts](#keyboard-shortcuts).

## Smallest drawing

To start from a generated drawing instead, use **New from STEP…** in the editor, or `stepdraw auto part.step`: it writes a drawing with the views, overall dimensions and hole diameters and positions filled in.

One view of the part, looking at it from the front, with nothing on it:

```json
{
  "step_file": "part.step",
  "views": [
    { "name": "front", "direction": [0, -1, 0] }
  ]
}
```

A front view with the top and right views projected from it, and an overall length:

```json
{
  "step_file": "part.step",
  "views": [
    {
      "name": "front",
      "direction": [0, -1, 0],
      "up": [0, 0, 1],
      "scale": 2,
      "projected": [ { "position": "top" }, { "position": "right" } ],
      "dimensions": [
        { "type": "linear", "from": "faces('<X')", "to": "faces('>X')" }
      ]
    }
  ]
}
```

## Top level

| field | type | default | meaning |
|---|---|---|---|
| `step_file` | string | | The STEP part, relative to the JSON file; if it isn't there, a file of that name next to the JSON, in a `step` folder there, or (for a JSON in a `json` folder) in the folder above or its `step` folder. It can be given on the command line instead. |
| `projection` | `"third"` or `"first"` | config.json (`"third"`) | Projection system. `"3rd"`, `"third_angle"`, `"1st"` and `"first_angle"` also work. |
| `line_weights` | object | config.json | Line widths of this drawing in mm: `{ "visible": 0.5, "hidden": 0.25, "thin": 0.25, "border": 0.7 }`; any left out come from config.json. In the editor: right-click (or click) the title block. |
| `sheet` | object | A3 landscape | `{ "size": "A0".."A4", "orientation": "landscape" or "portrait", "border": false }`. `"border": false` leaves out the drawing border and the title block; the views may then use their space. |
| `title` | object | | Title block text (also accepted as `title_block`). See [Title block](#title-block). |
| `views` | list | *required* | Base views. See [Base views](#base-views). |

```json
{
  "step_file": "bracket.step",
  "projection": "first",
  "sheet": { "size": "A2", "orientation": "portrait" },
  "title": { "drawing_number": "BR-0001", "description": "BRACKET" },
  "views": [ { "name": "front", "direction": [0, -1, 0] } ]
}
```

## Title block

All fields are text and all are optional.

| field | shown as |
|---|---|
| `drawing_number` | drawing number (large) |
| `description` | description |
| `material`, `finish` | material, finish |
| `notes` | the notes box; long text wraps |
| `revision`, `issue` | revision and issue boxes |
| `drawn_by`, `date` | drawn by, date |
| `general_tolerances` | the general tolerances row (the right 3/5 of the title block). Two or more spaces separate its columns. Default `UNLESS STATED:  X.X ±0.4    X.XX ±0.15    ANGLES ±0.5°` |
| `marking` | the two marking boxes, 2/5 of the title block's width and without a label: one left of the general tolerances, one in the top left corner of the frame. Bold, the size of the drawing number. Default config.json `"marking"`, `-`; new drawings record it here |

The scale shown is the first base view's `scale`. The sheet size and projection symbol are filled in for you.

```json
"title": {
  "drawing_number": "TP-0001",
  "marking": "-",
  "description": "TURNED PART",
  "material": "EN1A",
  "finish": "ZINC PLATE",
  "notes": "REMOVE ALL BURRS AND SHARP EDGES. FILLETS R1.",
  "revision": "A",
  "drawn_by": "R",
  "date": "2026-11-15",
  "general_tolerances": "UNLESS STATED:  X.X ±0.2    X.XX ±0.05    ANGLES ±0.5°"
}
```

## Base views

A base view looks at the part from a direction you give. The views made from it are aligned with it.

| field | type | default | meaning |
|---|---|---|---|
| `name` | string | *required* | View name; also the SVG group id. |
| `direction` | [x, y, z] | *required* | Vector from the part towards the viewer. |
| `up` | [x, y, z] | Z, or Y for views along Z | Model direction that points up on the sheet. |
| `scale` | number | 1 | Drawing scale (2 = twice full size). The first base view's scale is the sheet scale shown in the title block; a view at another scale is labelled "SCALE: 2:1" (a section gets it as a second line under "SECTION A-A"). |
| `location` | [x, y] | a fixed slot | Sheet position of the view centre (mm from the bottom left). Views stay where the JSON puts them; see [Layout](#layout-and-view-places). |
| `hidden_lines` | true / false | config.json (false) | Draw hidden edges dashed. |
| `title_offset` | [x, y] | [0, 0] | Moves the view's "SCALE: 2:1" label from its place under the view (sheet mm). The label is shown when the view is not at the sheet scale (the first base view's scale, shown in the title block). |
| `projected` | list | | [Projected views](#projected-views) made from this view. |
| `sections` | list | | [Section views](#section-views) cut from this view. |
| `details` | list | | [Detail views](#detail-views) of parts of this view. |
| `dimensions`, `gdt`, `datums`, `datum_targets`, `notes`, `threads` | lists | | [Annotations](#annotations) shown in this view. |
| `constructedGeometry` | list | | [Construction points](#construction-points) of this view, which annotations can refer to. |
| `axes` | list of selectors | | Curves whose centre mark (seen end-on) or axis (seen side-on) is drawn although they get none by themselves: arcs, rounded corners, part cylinders. An arc's mark reaches past it only where it has material. |
| `hidden_axes` | list of selectors | | Features whose centre line (or centre mark) is left out of this view. |

Common orientations (Z up in the model):

| view | `direction` | `up` |
|---|---|---|
| front | `[0, -1, 0]` | `[0, 0, 1]` |
| back | `[0, 1, 0]` | `[0, 0, 1]` |
| right | `[1, 0, 0]` | `[0, 0, 1]` |
| left | `[-1, 0, 0]` | `[0, 0, 1]` |
| top | `[0, 0, 1]` | `[0, 1, 0]` |
| bottom | `[0, 0, -1]` | `[0, -1, 0]` |
| isometric | `[1, -1, 1]` | `[0, 0, 1]` |

A drawing can have more than one base view, for example a front view and an isometric:

```json
"views": [
  { "name": "front", "direction": [0, -1, 0], "up": [0, 0, 1], "scale": 1.5, "location": [130, 170] },
  { "name": "iso", "direction": [1, -1, 1], "up": [0, 0, 1], "scale": 1, "location": [320, 200] }
]
```

## Layout and view places

Views stay where the JSON puts them (`location`, `distance`), so they don't move when the drawing changes; a view without them gets a fixed default from the views' geometry. The views are fitted to the sheet, and their places written into the JSON, only when a drawing is generated (**New from STEP…**, `stepdraw auto`) or with `stepdraw fit drawing.json`.

## Projected views

A projected view looks at its parent view from one side and stays aligned with it. It takes the parent's scale. In third angle the view from the right goes on the right and the view from above on top; first angle swaps them.

| field | type | default | meaning |
|---|---|---|---|
| `position` | string | *required* | `top`, `bottom`, `left`, `right` or `rear` (`above`/`plan`, `below`/`underside` and `back` also work). |
| `name` | string | `<parent>_<position>` | View name. |
| `distance` | number | 1.5 × `view_gap` beyond the parent's geometry | Sheet mm from the parent's centre along the projection axis. Set when you move the view in the editor. |
| `title_offset` | [x, y] | [0, 0] | Moves the view's "SCALE: 2:1" label from its place under the view (sheet mm). The label is shown when the view is not at the sheet scale (the first base view's scale, shown in the title block). |
| `hidden_lines` | true / false | as the parent | Draw hidden edges. |
| `projected`, `sections`, `details` | lists | | Views made from this one. |
| annotation lists | lists | | As for base views. |

```json
"projected": [
  { "position": "top", "distance": 90,
    "dimensions": [ { "type": "linear", "from": "faces('<Y')", "to": "faces('>Y')" } ] },
  { "position": "right", "hidden_lines": true }
]
```

Projected views can chain. This is the view from the right of the top view:

```json
"projected": [ { "position": "top", "projected": [ { "position": "right" } ] } ]
```

## Section views

A section view cuts the part with a plane and looks at the cut. The plane is square to the side the section is looked at from. The parent view shows the cutting-plane line with arrows and the letter at each end, and the section is titled "SECTION A-A".

| field | type | default | meaning |
|---|---|---|---|
| `label` | string | *required* | Section letter, e.g. `"A"`. |
| `position` | string | *required* | Side of the parent it is looked at from, as for projected views. |
| `through` | selector | | The plane passes through this feature's reference point (e.g. a hole's axis). |
| `point` | [x, y, z] | centre of the part | The plane passes through this model point (instead of `through`). |
| `name` | string | `section_<label>` | View name. |
| `distance` | number | as for projected views | As for projected views. |
| `hidden_lines` | true / false | false | Hidden edges behind the cut. |
| `hatch_angle`, `hatch_spacing` | numbers | config.json (45°, 3 mm) | Hatching of the cut faces. An area too small for two lines is hatched at half the spacing, or a quarter, ... (not under 0.7 mm). |
| `unhatched` | list of selectors | | Assemblies: parts left unhatched, as fasteners, shafts and pins are by convention. Each selector picks any face of the parts it means, e.g. `"faces('%CYLINDER').faces('>Z[1]')"` for the screw heads. |
| `title_offset` | [x, y] | [0, 0] | Moves the "SECTION A-A" label from its place under the view (sheet mm). |
| `projected` | list | | Views projected from the section. They show the whole part, not cut, and can't have sections. |
| `details` | list | | Details of the section; they keep its hatching. |
| annotation lists | lists | | As for base views. |

```json
"sections": [
  { "label": "A", "position": "left", "through": "faces('%CYLINDER').faces('<X[1]')",
    "dimensions": [ { "type": "diameter", "of": "faces('%CYLINDER').faces('<X[1]')" } ] }
]
```

- **The section view:** material in front of the plane is removed, the cut faces are outlined and hatched, and anything behind them is hidden. Centre lines are drawn only for holes and other round features the plane cuts through.
- **Placement:** like a projected view looked at from the same side, so in third angle a section looked at from the left goes on the left.
- **Assemblies:** a STEP file of several solids (each its own shell, e.g. CadQuery's `cq.Compound.makeCompound([...])` of the placed parts) is drawn as it is placed in the file. In a section each part is hatched on its own: the first at `hatch_angle`, the next at right angles to it, then the same two at closer spacing, so parts that touch are told apart. `unhatched` leaves parts out (screws, pins).
- **Surfaces:** the cut outline is computed for planes, cylinders, cones, spheres, tori (fillets), B-spline surfaces, and extruded and revolved curves. Other surface types (offset surfaces) are bridged with a curve tangent to the faces either side.

A section through a point, with closer hatching:

```json
"sections": [ { "label": "B", "position": "top", "point": [0, 0, 5], "hatch_spacing": 2 } ]
```

An assembly section through two screws, the screws not hatched:

```json
"sections": [ { "label": "A", "position": "bottom", "point": [50, 8, 10], "unhatched": ["faces('%CYLINDER').faces('>Z[1]')"] } ]
```

## Detail views

A detail view enlarges a circular or elliptical region of its parent view. The parent shows the circle with the letter, and the detail is titled "DETAIL D (2:1)".

| field | type | default | meaning |
|---|---|---|---|
| `label` | string | *required* | Detail letter. |
| `center` | selector | | The detail is centred on this feature's reference point. |
| `point` | [x, y, z] | centre of the part | Centre as a model point (instead of `center`). |
| `radius` | number | about 1/8 of the part | Radius of the circle in model mm; for an ellipse the semi-axis along `angle`. |
| `shape` | `"circle"` or `"ellipse"` | `"circle"` | Shape of the boundary. |
| `radius2` | number | 0.6 × `radius` | Ellipse: the other semi-axis. |
| `angle` | number | 0 | Ellipse: angle of `radius` on the sheet, degrees anticlockwise from horizontal. |
| `scale` | number | twice the parent's | Scale of the detail. |
| `location` | [x, y] | nearest free space | Sheet position of the detail's centre. |
| `border` | true / false | true | Draw the boundary around the detail view. |
| `hidden_lines` | true / false | as the parent | Draw hidden edges. |
| `name` | string | `detail_<label>` | View name. |
| `title_offset` | [x, y] | [0, 0] | Moves the label from its place under the view. |
| annotation lists | lists | | As for base views. |

```json
"details": [
  { "label": "D", "center": "faces('>Z').faces('>(0.86603,0.5,0)')", "radius": 24, "scale": 1.5,
    "dimensions": [ { "type": "radius", "of": "faces('%CYLINDER').faces('>Y')", "text": "R<> TYP" } ] }
]
```

An angled elliptical detail:

```json
"details": [ { "label": "E", "point": [40, 0, 10], "shape": "ellipse", "radius": 12, "radius2": 6, "angle": 30 } ]
```

## Construction points

A view's `constructedGeometry` lists construction geometry made from its features, which annotations in the same view can refer to (in `from`, `to`, `of`, `attach`, `origin`, `targets` and so on) and which is drawn thin:

- **Points** (`cpoint('P1')`): where two lines of the view meet, extended if need be, such as the virtual sharp of a chamfered or rounded corner (the lines are straight edges, flat faces seen edge-on, or construction lines; drawn as a small cross, with thin extensions of the two lines running to it), a point on a circle (`on`) at an `angle` round it, or a point at a centre (`center`).
- **Lines** (`cline('L1')`): between two items, dashed: each end at an item's reference point (a vertex, a circle's centre, an edge's midpoint, a face's centre, a construction point, the centre of a construction circle or the middle of a construction line).
- **Circles** (`ccircle('C1')`): round a centre, or centred on another circle (`on`) at an `angle` round it, through a point or with a `diameter` (or `radius`), dashed, in the plane of the view. A diameter or radius dimension can be put on one: e.g. a pitch circle round a boss, and a hole circle on it at 90°.

Wherever an item is made from an arc (an arc edge, a part cylinder, a fillet), the arc stands for the centre of its radius, not the middle of its extent. A fillet (torus face) seen side on, as on a turned part, shows as two arcs, one each side of the axis: its centre is that of the arc with more of the face, or of the arc nearest `near`. The editor sets `near` to where a fillet was picked.

Items are made in order, so an item can use those listed before it. Places and sizes can also be given directly as numbers (`at`, `to`, `length`, `angle`, `diameter`, `radius`), alone or mixed with references (a line from a hole's centre, 30 mm at 45°).

| field | type | default | meaning |
|---|---|---|---|
| `name` | string | *required* | Name annotations use: `cpoint('P1')`, `cline('L1')`, `ccircle('C1')`. |
| `type` | `"point"`, `"line"` or `"circle"` | `"point"` | What it is. |
| `intersect` | two selectors | | Point: the two items it is where they meet: two straight lines (extended if need be), a line and a circle or arc, or two circles or arcs. Lines are taken as endless and arcs as whole circles; a circle or arc must be seen end on (an edge, a cylinder, a fillet seen side on, a construction circle). |
| `where` | `"max"` / `"min"` / `"center"` | `"center"` | Point with `intersect` on a circle or arc: which of the two places where they cross, as `fromPoint` / `toPoint` of a dimension. `max`: the one further right or up, `min`: further left or down (along the way the two crossings are furthest apart), `center`: midway between them. Where they only touch (a line tangent to the circle, or two circles touching) the point is there, whatever this says. The editor writes `"max"`. |
| `through` | selectors | | Line: its two points. Circle: a point it passes through. |
| `center` | selector | | Circle: its centre. Point: placed there (a vertex, the centre of a circle, arc or fillet, a construction point). |
| `on` | selector | | Point: the circle it is on (a circle or arc edge, a cylinder, a fillet seen side on, a construction circle), instead of `intersect`. Circle: the circle its centre is on, instead of `center`. |
| `angle` | number | 0 | With `on`: where round that circle, degrees anticlockwise from the view's +x. |
| `diameter` | number | | Circle: its diameter in model mm, instead of `through`. |
| `radius` | number | | Circle: its radius in model mm, instead of `through`. |
| `at` | [x, y] | | Given directly, in model mm in the view's plane from the view's centre (the centre of the part's bounding box; x right, y up): a point's place, a circle's centre, a line's start. |
| `to` | [x, y] | | Line: its end, given directly (as `at`). |
| `length` | number | | Line: its length in model mm from its start, in the direction `angle` (degrees anticlockwise from the view's +x, default 0). |
| `near` | [x, y] | | Which arc of a fillet seen side on to use (it shows two): the one nearest this place (as `at`). |
| `hidden` | true / false | false | Not drawn; annotations can still refer to it (e.g. a pitch circle used only to place holes). In the editor, **Hidden geometry** in the header shows hidden items faded, and a construction item's click menu has **Hide** / **Show**. |

```json
"constructedGeometry": [
  { "name": "P1", "type": "point", "intersect": ["faces('>Y')", "faces('>X')"] },
  { "name": "L1", "type": "line", "through": ["cpoint('P1')", "edges('%CIRCLE').edges('<X')"] },
  { "name": "P9", "type": "point", "intersect": ["cline('L1')", "faces('%CYLINDER').faces('<X')"], "where": "max" },
  { "name": "C1", "type": "circle", "center": "edges('%CIRCLE').edges('>X')", "through": ["cpoint('P1')"] },
  { "name": "C2", "type": "circle", "center": "edges('%CIRCLE').edges('<X')", "diameter": 40 },
  { "name": "P2", "type": "point", "on": "ccircle('C2')", "angle": 45 },
  { "name": "C3", "type": "circle", "on": "ccircle('C2')", "angle": 90, "diameter": 6 },
  { "name": "P3", "type": "point", "at": [25, 0] },
  { "name": "P4", "type": "point", "center": "faces('%TORUS')", "near": [40, 20] },
  { "name": "C4", "type": "circle", "at": [0, 0], "diameter": 20 },
  { "name": "L2", "type": "line", "at": [-50, 30], "length": 100 },
  { "name": "L3", "type": "line", "through": ["edges('%CIRCLE').edges('<X')"], "length": 30, "angle": 45 },
  { "name": "L4", "type": "line", "at": [-50, -30], "to": [50, 30] }
],
"dimensions": [
  { "type": "linear", "from": "faces('<X')", "to": "cpoint('P1')", "direction": "horizontal" },
  { "type": "diameter", "of": "ccircle('C1')" }
]
```

[`examples/json/construction.json`](../examples/json/construction.json) uses every way of placing points, lines and circles on the example plate (`example.step`).

In the editor, in Geometry mode: pick two straight lines, or one circle (you give the angle), and press **Construct › Point**; any two items (geometry or construction geometry) and press **Construct › Line**; two points (centred on the first), one point (you give the diameter) or one construction circle (you give the angle and diameter) and press **Construct › Circle**. Construction items are picked in Geometry mode like other geometry (click on the cross or the dashes) and dimensioned with **Dimension**; in Annotations mode clicking one opens its JSON, with buttons for a line's length and angle to another line, **Hide** / **Show** and **Delete**.

## Annotations

Every view (base, projected, section or detail) can hold these lists. Annotations are placed in free space around their view; in the editor they can be dragged.

| list | holds |
|---|---|
| `dimensions` | [Dimensions](#dimensions) |
| `gdt` | [GD&T frames](#gdt-frames) |
| `datums` | [Datum feature symbols](#datums) |
| `datum_targets` | [Datum targets](#datum-targets) |
| `notes` | [Notes](#notes) |
| `threads` | [Cosmetic threads](#threads) |

## Dimensions

| `type` | fields | measures |
|---|---|---|
| `linear` | `from`, `to`, `direction`, `side` | Distance between two features. |
| `diameter` | `of` | A circle, arc, cylinder or fillet. Seen end-on: a leader to the circle (on an arc, one arrow with the line running past the centre). Seen side-on: a dimension across it. |
| `radius` | `of` | The same features, measured as a radius: a leader from the centre, or side-on a dimension from the axis. |
| `angle` | `from`, `to` | Angle between two straight edges, or two flat faces seen edge-on. |
| `ordinate` | `origin`, `targets`, `direction`, `side` | Distances of several features from one origin. |

Fields for all dimension types:

| field | type | default | meaning |
|---|---|---|---|
| `type` | string | *required* | One of the types above. |
| `from`, `to` | selector | | `linear` and `angle`: the two features. |
| `location` | [x, y] | placed for you | Where the dimension's text centre goes: sheet mm from the view's centre, y up. A linear or aligned dimension's line moves across to it (the side of the feature it is on) and its text slides along to it, the line running on to text beyond the extension lines; a diameter / radius leader runs out to it; an angle's arc takes the radius that puts its text there. The editor sets it when you move a dimension. Not used by `ordinate`. A placed dimension still takes the room of the place stepdraw would give it, so moving it never moves any other annotation. |
| `flipArrows` | true / false | false | `angle`: the arrows outside the arc, pointing in at the two lines, on short arcs beyond its ends. `linear`, and `diameter` / `radius` seen side-on: the arrows the other way round. Where they would sit inside the extension lines they go outside, pointing in, and where they would be outside (a short dimension) they go inside, pointing out. The text stays where it was. |
| `fromPoint`, `toPoint` | `"center"` / `"max"` / `"min"` | `"center"` | `linear`: where the dimension meets the `from` / `to` feature. `center`: its reference point (a circle's centre, an edge's midpoint, a face's centre). `max`: its point that makes the dimension largest; `min`: the one that makes it smallest. On a circle, arc or cylinder that is its edge across the measuring direction; on any other feature its extreme point along it (an end of an edge, a corner of a face). A linear dimension whose `from` and `to` are the same straight line (an edge, a section outline line) gives the line's length, end to end. |
| `of` | selector | | `diameter` and `radius`: the feature: a circle or arc edge, a cylindrical face, or a fillet (torus) face where it shows in profile. Either type works on any of these, so a radius can be shown as a diameter and the other way round (in the editor, **→ Radius** / **→ Diameter** in the dimension's JSON window, which also swaps `R<>` / `Ø<>` in `text`). |
| `origin`, `targets` | selector, list of selectors | | `ordinate`: the zero and the features measured from it. Each can instead be a list `[selector, tip, corner, text]`: where that label's leader starts (tip), where it bends (corner), and the centre of its text, each `[x, y]` sheet mm from the view's centre, y up, or `null` for where stepdraw puts it (the leader runs tip → corner → a short jog into the text). The tip and corner move only at right angles to the group's `direction`: of their `[x, y]` only the coordinate across it is used (y for an `x` group, x for a `y` group). The editor writes this list when you move a label or drag the handles on its leader's tip and corner; double-click the label to go back to the plain selector. The older `{ "of": selector, "gap": mm }` sets only how far from the feature its leader starts (sheet mm; default `ext_gap` in config.json, 1). |
| `direction` | string | the larger offset | `linear`: `horizontal`, `vertical` or `aligned`. `ordinate`: `x` or `y`. Every linear dimension measures in the view's plane: `aligned` between two points at different depths gives the distance seen in the view, not the true 3D distance. |
| `side` | string | the side of the view's centre the feature is on | `above`, `below` (horizontal), `left` or `right` (vertical) of the view. |
| `text` | string | the value | Text; `<>` stands for the measured value, e.g. `"2X Ø<> THRU"`. Without `<>` the text replaces the value. |
| `prefix`, `suffix` | string | `Ø` / `R` for diameters and radii | Text before and after the value (ignored when `text` is given). |
| `decimals` | number | config.json (2); with a tolerance, the fewest that show it | Decimal places, always shown: 2 gives `10.00`, 1 gives `10.0`, 0 gives `10`. Without it, a dimension with a numeric tolerance shows the value and tolerance with the fewest places that show both exactly (`1.1 ±0.1`, `10.00 ±0.05`, `Ø30 H8`). |
| `tolerance` | see [Tolerances](#tolerances) | | Tolerance after the value. |
| `id` | string | | Name other items use to attach to this dimension. |
| `gdt` | list | | GD&T frames on this dimension (no `attach` needed). |
| `notes` | list | | Notes merged onto this dimension, `{ "text": "..." }` each: their text goes under the dimension text. See [Merged callouts](#merged-callouts). |
| `datum` | string | | A datum feature symbol on this dimension, e.g. `"A"`. |

Linear dimensions are stacked for you: shorter ones nearest the view, and a dimension moves out a level when it would overlap another. Ordinate labels are spread apart with jogged leaders. Each ordinate leader starts just short of its feature (`gap`, default `ext_gap`) on the side toward the labels: the edge of a circle or hole, the end of a line or of a hole seen side on. Annotations placed by the JSON (`location`, or an ordinate label's tip, corner and text) are laid out by the others as if they were where stepdraw would put them, so moving one moves nothing else. Diameter and radius leaders go in the nearest free space, with one arrow on the near side of the circle. Leaders placed for you (dimensions, notes, GD&T frames, datums) don't end where another leader already ends on the feature.

What a feature contributes to a measurement: a vertex gives its point, a straight edge its midpoint, a circle or arc its centre, a flat face its centre, and a cylinder a point on its axis. Any feature can instead give the point that makes the dimension largest (`fromPoint` / `toPoint` `"max"`) or smallest (`"min"`): a circle's edge, an edge's end, a face's corner.

```json
"dimensions": [
  { "type": "linear", "from": "faces('<X')", "to": "faces('>X')", "direction": "horizontal", "side": "below" },
  { "type": "linear", "from": "edges('<Z')", "to": "edges('>Z')", "direction": "vertical", "tolerance": 0.1 },
  { "type": "diameter", "of": "faces('%CYLINDER').faces('<X')", "tolerance": "h7" },
  { "type": "diameter", "of": "edges('%CIRCLE').edges('>Z')", "text": "4X Ø<> THRU" },
  { "type": "radius", "of": "faces('%CYLINDER').faces('>Y')", "text": "R<> TYP" },
  { "type": "linear", "from": "faces('<X')", "to": "faces('%CYLINDER').faces('<Y')", "toPoint": "max", "direction": "horizontal" },
  { "type": "linear", "from": "faces('<Z')", "to": "faces('>Z')", "direction": "vertical", "flipArrows": true },
  { "type": "linear", "from": "faces('%CYLINDER').faces('<Y')", "to": "faces('%CYLINDER').faces('<Y[1]')", "fromPoint": "min", "toPoint": "min", "direction": "vertical" },
  { "type": "angle", "from": "edges('%LINE').edges('<X')", "to": "edges('%LINE').edges('>Y')" },
  { "type": "ordinate", "origin": "faces('<X')", "targets": ["faces('%CYLINDER').faces('<X')", ["faces('%CYLINDER').faces('>X')", [25, 10], [32, -36], [32, -45]]],
    "direction": "x", "side": "below", "tolerance": "basic" }
]
```

### Tolerances

| `tolerance` | drawn as |
|---|---|
| `0.1` or `{ "type": "symmetric", "value": 0.1 }` | `25 ±0.1` |
| `{ "type": "asymmetric", "plus": 0.2, "minus": -0.1 }` | `25` with `+0.2` over `-0.1` |
| `{ "plus": 0.2, "minus": 0 }` | asymmetric, as above (a zero deviation is drawn as `0`) |
| `{ "type": "limits", "plus": 0.1, "minus": 0 }` | `25.1` over `25.0` |
| `{ "type": "limits", "upper": 25.1, "lower": 25 }` | `25.1` over `25.0` |
| `"basic"` | the value in a box (theoretically exact) |
| `"reference"` | the value in brackets, `(25)` |
| a fit class, e.g. `"H7"`, `"g6"` | `Ø10 H7` with its deviations for that size, `+0.015` over `0` |
| any other text | added after the value |

- **Signs:** `plus` and `minus` are signed deviations from the nominal, so `"minus": -0.05` means 0.05 under.
- **Fit classes:** capitals are holes (`H7`, `JS9`), lower case shafts (`g6`, `js6`). The deviations come from `named_fits.json` (ISO 286-2, sizes up to 500 mm). A class or size not in the table is drawn as plain text, with a warning.
- **Fit classes in the built-in table:** holes D8–D11, E7–E9, F6–F8, G6–G7, H5–H11, JS6–JS9, K6–K7, M6–M7, N6–N7, P6–P7; shafts d8–d11, e7–e9, f6–f8, g5–g7, h5–h11, js5–js9, k5–k7, m5–m7, n5–n7, p5–p7, r5–r7, s5–s7. To change them, put your own `named_fits.json` beside `config.json` (copy the one in the repository).
- **Decimals:** the value and its tolerance get the same number of decimal places: the fewest that show both exactly, so `1.10 ±0.1` is written `1.1 ±0.1` and `10 ±0.05` is `10.00 ±0.05` (both limits likewise: `5.1` / `5.0`). A value with a named fit is shown with the places it needs (`Ø30 H8`); the fit's deviations keep three. A dimension's own `decimals` overrides this. `basic` and `reference` dimensions use the usual places.
- **Placement:** deviations go straight after the value, before any text that follows `<>` (in `Ø<> x 5 DEEP`, before ` x 5 DEEP`).
- **Angles:** angle dimensions take the same tolerances, in degrees.
- **Ordinates:** the tolerance applies to every value; typically `"basic"`.

## GD&T frames

A feature control frame, on its own leader to a feature, or on a dimension.

| field | type | default | meaning |
|---|---|---|---|
| `characteristic` | string | *required* | `straightness`, `flatness`, `circularity`, `cylindricity`, `profile_line`, `profile_surface`, `angularity`, `perpendicularity`, `parallelism`, `position`, `concentricity`, `symmetry`, `circular_runout`, `total_runout`. Other names accepted: `roundness`, `profile_of_a_line`, `profile_of_a_surface`, `true_position`, `coaxiality`, `runout`. |
| `tolerance` | number or text | *required* | Tolerance value, e.g. `0.05`. |
| `attach` | selector | | The feature the leader points to. |
| `dimension` | string | | Instead of `attach`: the `id` of a dimension to put the frame on. |
| `diameter` | true / false | false | Ø before the tolerance (cylindrical zone). |
| `modifier` | text or list | | After the tolerance: `M`, `L`, `F`, `T`, `S`, `E` (circled), `P12`, `U0.2` (circled letter and value), `ST` (hexagon), or plain text such as `CZ`. |
| `datums` | list | | Datum references, with modifiers in brackets: `"A"`, `"B(M)"`, `"A-B"`. |
| `all_around` | true / false | false | The all-around circle on the leader's bend (frames on their own leader only). |
| `location` | [x, y] | placed for you | With `attach`: where the frame's centre goes, sheet mm from the view's centre, y up (as a datum symbol's `location`); the leader runs from the feature to it. Use it where stepdraw finds no free place, e.g. for a pocket wall, whose leader must come from inside the pocket. The editor sets it when you move a frame; double-click removes it. On a frame with merged items it places the whole callout. Like other placed annotations it moves nothing else. |
| `datum` | string | | A datum feature symbol on the frame: the controlled feature is that datum. |
| `id` | string | | Name datums and merged items use to refer to this frame. |
| `merge` | string | | Put this frame on the leader of the item with this `id`. See [Merged callouts](#merged-callouts). |
| `notes` | list | | Notes merged onto this frame, `{ "text": "..." }` each: their text goes above it on its leader. |

```json
"gdt": [
  { "attach": "faces('>Z')", "characteristic": "flatness", "tolerance": 0.05 },
  { "attach": "faces('%CYLINDER')", "characteristic": "position", "tolerance": 0.1,
    "diameter": true, "modifier": "M", "datums": ["A", "B(M)"] },
  { "attach": "faces('%PLANE').faces('#Z')", "characteristic": "profile_surface", "tolerance": 0.1,
    "datums": ["A"], "all_around": true }
]
```

A frame on a dimension, which is how a feature of size (hole, shaft, slot width) is toleranced:

```json
{ "type": "diameter", "of": "faces('%CYLINDER').faces('>X')",
  "gdt": [ { "characteristic": "total_runout", "tolerance": 0.1, "datums": ["A-B"] } ] }
```

The same, with the frame kept in the view's `gdt` list and pointing at the dimension by `id`:

```json
"dimensions": [ { "id": "boss", "type": "diameter", "of": "faces('%CYLINDER').faces('>Z')" } ],
"gdt": [ { "dimension": "boss", "characteristic": "perpendicularity", "tolerance": 0.02, "diameter": true, "datums": ["A"] } ]
```

## Datums

A datum feature symbol: a letter in a box with a filled triangle on the feature.

| field | type | meaning |
|---|---|---|
| `label` | string | *Required.* The datum letter. |
| `attach` | selector | The datum feature. |
| `dimension` | string | Instead of `attach`: the `id` of a dimension (a datum feature of size, e.g. a shaft's axis). |
| `gdt` | string | Instead of `attach`: the `id` of a GD&T frame; the symbol hangs on the frame. |
| `location` | [x, y] | With `attach`: where the symbol's centre goes, sheet mm from the view's centre, y up (as a dimension's `location`). The leader runs from the feature to it: square to an edge seen edge-on, radial to a circle, from the same point on a face seen face-on. Set by the editor when the symbol is moved; without it stepdraw finds a free place. |

```json
"datums": [
  { "label": "A", "attach": "faces('<Z')" },
  { "label": "B", "dimension": "bore" },
  { "label": "C", "gdt": "base" }
]
```

The shortest way to make a diameter a datum is `"datum"` on the dimension itself:

```json
{ "type": "diameter", "of": "faces('%CYLINDER').faces('<X')", "datum": "A" }
```

## Datum targets

A datum target symbol (target size above, label below) with a leader to a point, line or area on the part.

| field | type | default | meaning |
|---|---|---|---|
| `label` | string | *required* | e.g. `"A1"`. |
| `attach` | selector | *required* | The surface, edge or vertex the target is on. |
| `kind` | string | `point` | `point` (an X), `line` (an X and a phantom line), or `area` (a hatched circle). |
| `size` | text | | Shown in the upper half, e.g. `"Ø6"`; also the drawn size of a line or area. |
| `point` | [x, y, z] | nearest suitable spot | Exact model position of the target. |

```json
"datum_targets": [
  { "label": "A1", "kind": "point", "attach": "faces('<Z')", "point": [15, 30, 0] },
  { "label": "C1", "kind": "area", "attach": "faces('>X')", "point": [100, 20, 10], "size": "Ø6" }
]
```

## Notes

| field | type | default | meaning |
|---|---|---|---|
| `text` | string | *required* | Note text. |
| `attach` | selector | | A leader to this feature. Without it, the note goes in free space near the view. |
| `boxed` | true / false | true | Draw a box round the text. |
| `id` | string | | Name merged items use to refer to this note. |
| `merge` | string | | Put this note on the leader of the item with this `id`. |
| `location` | [x, y] | placed for you | Where the note's centre goes, sheet mm from the view's centre, y up. With `attach` the leader runs from the feature to it (as a frame's `location`); a note without `attach` is just put there. The editor sets it when you move a note; double-click removes it. On a note that heads a [merged callout](#merged-callouts), it places the whole callout. Like other placed annotations it moves nothing else. |

```json
"notes": [
  { "text": "2 HOLES THRU", "attach": "faces('%CYLINDER')" },
  { "text": "BREAK ALL EDGES 0.5 MAX", "boxed": false },
  { "text": "5  T40 L-KEY", "attach": "faces('<X')", "location": [-110, 40] }
]
```

- **Order:** notes without a `location` are placed in list order, each in the best free place left, so an earlier note gets the first choice.

## Threads

A cosmetic thread (ISO 6410) on a hole or shaft, with an optional callout. Seen end-on it is drawn as a thin ¾ circle; seen side-on, as thin lines with a thick line where the thread ends.

| field | type | default | meaning |
|---|---|---|---|
| `of` | selector | *required* | The threaded cylinder, or any edge of it. A circle or arc picks the cylinder it bounds; a circle that bounds no cylinder (e.g. the outer rim of a chamfer or countersink) picks the coaxial cylinder nearest it. |
| `size` | text | | `"M6"` (coarse pitch) or `"M10x1.25"`. |
| `major`, `pitch` | numbers | | Instead of `size`: major diameter and pitch in mm. |
| `depth` | number | 70% of a blind hole; the whole of a through hole or shaft | Thread length from the open end. |
| `all_alike` | true / false | false | Also every hole or shaft with the same diameter, length and direction. |
| `callout` | true / false | true | A leader note such as `2X M6 x 8 DEEP`. |
| `text` | string | | Callout text instead of the automatic one. |
| `location` | `[x, y]` | stepdraw's choice | Where the callout's centre goes, sheet mm from the view's centre, y up. Set when you drag it. |
| `kind` | `"internal"` or `"external"` | from the face | Hole or shaft. |
| `id`, `merge` | string | | As for notes. |

- **Hole or shaft:** a hole should be modelled at its tap-drill size (you get a warning if it isn't smaller than the thread); its thread is drawn at the major diameter. A shaft's thread is drawn at the minor diameter.
- **Seen side-on:** a hole's thread lines are dashed unless a section cuts through it, and left out if the view has no hidden lines.
- **Open end:** the thread starts at the end that opens onto a face looking outwards, or onto a chamfer (a countersink on a hole, a narrowing chamfer on a shaft).
- **Seen end-on:** drawn only when the threaded end faces the viewer. In other directions (e.g. isometric views) threads are not drawn.

```json
"threads": [
  { "of": "faces('%CYLINDER').faces('<Y[1]')", "size": "M6", "depth": 8, "all_alike": true },
  { "of": "faces('%CYLINDER').faces('>X')", "size": "M20x1.5", "depth": 12, "kind": "external" }
]
```

### Threads in the STEP file

A part can bring its own threads. A cylindrical face named `THREAD|M8x1.25-6H|DEPTH=16|ID=T1` in the STEP file is drawn as that thread in every view where it shows, with nothing in the JSON. `python/cq_threads.py` adds `Workplane.thread()` to CadQuery, which writes such names.

Its size, pitch, class, length and kind belong to the part and can't be changed here. An entry with `step` in a view's `threads` changes only how it looks in that view:

| field | type | default | meaning |
|---|---|---|---|
| `step` | string | *required* | The thread's ID, e.g. `"T1"`. `stepdraw probe part.step` lists them. |
| `show` | true / false | true | `false`: not drawn in this view. |
| `callout` | true / false | in one view | Whether this view shows the callout, e.g. `2X M8x1.25-6H THRU`. |
| `text` | string | `"<>"` | Callout text. `<>` is the usual callout; `<size>`, `<class>` and `<depth>` are its parts. It has to contain `<>` or `<size>`. |
| `location` | `[x, y]` | stepdraw's choice | Where the callout's centre goes, sheet mm from the view's centre, y up. Set when you drag it. |
| `id` | string | the thread's ID | Name other items can be merged onto. |
| `merge` | string | | As for notes. |

- **Which view has the callout:** the first view where a hole is seen from its mouth, or a shaft from the side; failing that, the best view there is. An entry with `callout: true`, `text`, `location` or `merge` shows it in that view instead. `callout: false` only hides it; it doesn't go to another view.
- **Values are refused:** `size`, `major`, `pitch`, `depth`, `kind`, `all_alike` and `of` in a `step` entry are ignored with a warning. So is an ordinary `of` thread on a face that has a STEP thread.
- **Selector:** `thread('T1')` picks the thread's faces, e.g. to dimension or position them.
- **Merging:** other items can use the thread's ID, e.g. `"merge": "T1"`.

```json
"threads": [
  { "step": "T1", "text": "<> BOTH SIDES", "location": [-60, 35] },
  { "step": "T2", "callout": false }
]
```

The name's parts are separated by `|`: the designation, then `KEY=value` in any order, lengths in mm.

| key | meaning |
|---|---|
| `DEPTH` | Thread length from the start, or `THRU` for the whole hole or shaft (also when left out). |
| `ID` | Name of the thread. Faces of one part with the same ID, designation and depth are one thread (`2X`). In an assembly, a second part's `T1` is `T1@1`, where 1 is its part number. |
| `START` | `x,y,z`: the point on the axis where the thread starts. Without it, the cylinder's open end. |
| `MAJOR`, `PITCH` | Needed only when the designation doesn't give them (`M8x1.25` and `1/4-20 UNC` do). |

## Merged callouts

A diameter or radius dimension, threads, GD&T frames and notes on the same feature can share one leader.

- **Frames and notes go inside the head:** a dimension lists its frames in `gdt` and its notes in `notes`; a frame (heading a leader without a dimension) lists its notes in `notes`. These need no `attach`, `merge` or `id`.
- **Threads, and other frames on a frame, merge by id:** the head gets an `id`, and the others name it in `merge`.

In the editor, **Merge with…** does this for you: a frame or note merged with a dimension moves into the dimension's JSON, and a note merged with a frame moves into the frame's. A datum symbol merged with a dimension or frame becomes its `datum`. Merging an item that has others merged onto it attaches each of them to the new head separately (a frame's `notes` and `datum` move up into the dimension; threads get the dimension's `id` in `merge`). **Unmerge** puts frames, notes and the datum back into the view's lists, each on its own leader at the head's feature.

```json
"dimensions": [ { "id": "hole1", "type": "diameter", "of": "faces('%CYLINDER').faces('<Y[1]')", "text": "Ø<> x 5 DEEP",
                  "notes": [ { "text": "SPOTFACE BOTH SIDES" } ],
                  "gdt": [ { "characteristic": "position", "tolerance": "0.1", "diameter": true, "datums": ["A"] } ] } ],
"threads": [ { "of": "faces('%CYLINDER').faces('<Y[1]')", "size": "M4", "depth": 4, "merge": "hole1" } ],
"gdt": [ { "attach": "faces('%CYLINDER').faces('>X')", "characteristic": "perpendicularity", "tolerance": "0.05", "datums": ["A"],
           "notes": [ { "text": "4 HOLES" } ] } ]
```

- **Old style:** a note or frame on its own with `"merge": "<id>"` (and an `attach`) still works the same way.
- **Order:** the head's text, then thread callouts, then notes, one per line, then the frames.
- **Head:** when a dimension is in the group, it heads it (only one dimension per group). Otherwise a frame, thread or note can head it.
- **Chains:** `merge` may name an item that is itself merged; they all end on the same leader.

## Leaders

GD&T frames, datum symbols, datum targets and notes attached to geometry share one leader style: a short horizontal shoulder (`leader_shoulder` in config.json, 4 mm) out of the symbol, then a straight leader that meets the feature square.

- **Face or edge seen edge-on:** the leader follows the face's outward normal and can slide along the edge to find free space.
- **Circle seen face-on:** the leader is radial.
- **Cylinder seen side-on:** the leader is square to its outline lines.
- **Surface seen face-on:** the leader ends in a dot.
- **Ends:** an arrow for frames and notes, a filled triangle for datum symbols, an X for datum targets.

Symbols never overlap text, frames, dimension lines or the view, and leaders never cross text or frames.

## Selectors

Selectors use CadQuery's syntax. `faces(...)`, `edges(...)` and `vertices(...)` can be chained, each step narrowing the previous one. Quote the selector inside the call with single quotes, so the JSON string needs no escaping.

| selector | picks |
|---|---|
| `>X`, `<Y`, `>Z` | the item(s) furthest along +X, −Y, +Z |
| `>X[1]`, `<Z[-1]` | the n-th group from that end (`[0]` is the furthest) |
| `>(1,1,0)` | furthest along any direction |
| `\|Z` | straight edges along Z; flat faces facing ±Z |
| `#Z` | straight edges square to Z; flat faces whose normal is square to Z (side faces) |
| `+Z`, `-Z` | flat faces facing +Z / −Z; straight edges running +Z / −Z |
| `%PLANE`, `%CYLINDER`, `%CONE`, `%SPHERE`, `%TORUS`, `%BSPLINE`, `%EXTRUSION`, `%REVOLUTION` | faces of that surface type (the last two: a curve extruded or revolved) |
| `%LINE`, `%CIRCLE`, `%ELLIPSE`, `%BSPLINE` | edges of that curve type |
| `r(1.13)`, `d(30)` | items of that radius / diameter, to within 0.001: cylinders, spheres, fillets (a torus' tube radius) and circles. Unlike `>Z[2]`, it doesn't change when features are added elsewhere on the part |
| `@12` | item 12 of the STEP model, as the editor shows it (only stable while the STEP file doesn't change) |
| `cpoint('P1')`, `cline('L1')`, `ccircle('C1')` | construction geometry of the view (see [Construction points](#construction-points)); on its own, not chained |
| `thread('T1')` | the faces of a thread named in the STEP file (see [Threads in the STEP file](#threads-in-the-step-file)); can be chained, e.g. `thread('T1').edges('>Z')` |
| `cut(faces('<Z'), 0)` | section views: a line or arc of the cut outline, where the cutting plane cuts the face(s); `0`, `1`, … is which of a face's cut curves (a hole cut along its axis gives two lines); without it, all of them. A straight one acts as a line, an arc or circle as a circle (its centre, for a radius or diameter). The editor writes these when an outline line is picked in Geometry mode. |
| `and`, `or`, `not`, `exc`, `( )` | combine selectors |

```json
"faces('>Z')"
"faces('%CYLINDER').faces('<X[1]')"
"edges('%CIRCLE').edges('>Z')"
"faces('not(>Z or <Z)')"
"faces('%PLANE').faces('#Z')"
"faces('<Y[1] or <X[3]')"
"faces('%CYLINDER').faces('d(30)')"
"faces('%TORUS').faces('r(1)')"
```

- **Checking a selector:** `stepdraw probe part.step "faces('%CYLINDER').faces('>Z[1]')"` (or the drawing JSON in place of the STEP file) lists what each selector picks: index, type and size, centre, a plane's normal and, in an assembly, which part. Without selectors it counts the faces of each part by type. `STEPDRAW_DEBUG=1` prints the same for every selector a render uses.
- **Groups shift:** `>Z[2]` counts groups of items by position, so adding a feature to the part (or a part to an assembly) can move an item to another group. After changing the STEP file, probe the selectors again; `r(...)`, `d(...)` and the `+Z` / `%TYPE` filters are steadier.
- **From the editor:** in Geometry mode, pick faces, edges or points and the selection panel shows a selector that matches exactly those items.

## Complete example

A turned shaft: a front view with a right-hand end view, diameters with a fit, runout to a common datum axis, lengths, and a thread.

```json
{
  "step_file": "turnedPart.step",
  "title": {
    "drawing_number": "TP-0001",
    "description": "TURNED PART",
    "material": "EN1A",
    "notes": "REMOVE ALL BURRS AND SHARP EDGES. FILLETS R1.",
    "revision": "A",
    "drawn_by": "R",
    "date": "2026-11-15"
  },
  "views": [
    {
      "name": "front",
      "direction": [0, -1, 0],
      "up": [0, 0, 1],
      "scale": 2,
      "projected": [ { "position": "right" } ],
      "dimensions": [
        { "type": "diameter", "of": "faces('%CYLINDER').faces('<X')", "tolerance": "h7", "datum": "A" },
        { "type": "diameter", "of": "faces('%CYLINDER').faces('<X[1]')", "tolerance": "H8",
          "gdt": [ { "characteristic": "total_runout", "tolerance": 0.1, "datums": ["A-B"] } ] },
        { "type": "diameter", "of": "faces('%CYLINDER').faces('<X[2]')" },
        { "type": "diameter", "of": "faces('%CYLINDER').faces('>X')", "tolerance": "h7", "datum": "B" },
        { "type": "linear", "from": "faces('%PLANE').faces('<X')", "to": "faces('%PLANE').faces('>X')", "side": "below" },
        { "type": "linear", "from": "faces('%PLANE').faces('<X')", "to": "faces('%PLANE').faces('<X[1]')", "side": "below" }
      ],
      "threads": [
        { "of": "faces('%CYLINDER').faces('>X')", "size": "M20x1.5", "depth": 10 }
      ],
      "notes": [
        { "text": "CENTRE DRILL BOTH ENDS", "boxed": false }
      ]
    }
  ]
}
```

## Keyboard shortcuts

The editor's keys and mouse actions. Keys on the drawing don't act while you type in a field or while the JSON editor is open (except where it says so).

| Key / mouse | Does |
|---|---|
| `F1` | Open or close this help; in the JSON editor, at the section for what is being edited |
| `Tab` / `Shift+Tab` | Next / previous selection mode (Annotations, Views, Geometry) |
| `Ctrl+Z` / `Ctrl+Shift+Z`, `Ctrl+Y` | Undo / redo (moves, adds, deletions, merges, JSON edits) |
| `Ctrl+S` / `Ctrl+Shift+S` | Save the drawing JSON / save it as a new file |
| `F` | Fit the sheet in the window |
| `R` | Re-render the drawing |
| `J` | Open the JSON of what is selected (annotation, view, section arrows, detail circle, construction item) |
| `E` | Edit the selected annotation (also an annotation just added in Geometry mode) |
| `Del` | Delete the selected item (a centre line: hide it in its view) |
| `Esc` | Clear the selection; cancel a merge or a reference change; close the JSON editor if nothing in it was edited (a completion list or other popup closes first); close the help |
| Arrow keys | Move the selected annotation 0.5 mm (`Shift`: 5 mm) |
| `D` `O` `G` `U` `N` `T` `A` | Geometry mode, selection panel shown: Dimension, Ordinate, GD&T, Datum, Note, Thread, Axis (the underlined letter on each button) |
| `P` `L` `C` | Geometry mode, selection panel shown: construction Point, Line, Circle |
| `Ctrl+Enter` | In the JSON editor: Apply |
| `Ctrl+Space` | In the JSON editor: completion (fields, values, selectors, the drawing's construction items) |
| `Enter` | In the help's Find box: next match; in a view's menu or scale box: accept |
| Click | Select (Geometry mode: pick a face, edge, point or construction item) |
| `Ctrl+click` | Geometry mode: add to or remove from the picks; Merge with…: pick several (merged when `Ctrl` is released) |
| Right-click | Annotations mode: edit an annotation; on a view: its menu (Add view, detail view…); on the title block: edit it; Geometry mode: edit the annotation just added |
| Double-click | Put a moved annotation, view, view title or ordinate label back where stepdraw places it |
| Drag | Move the selected annotation, view, cutting plane or handle; on empty sheet (or any drag in Geometry mode): pan |
| `Shift`+drag | A linear dimension: move it out only, without sliding along; an angle: change only its radius |
| Wheel | Zoom about the pointer |
