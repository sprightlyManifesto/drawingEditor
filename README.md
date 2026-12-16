# stepdraw

stepdraw makes ISO engineering drawings from 3D CAD. You give it a STEP part (or an assembly)
and a drawing JSON that says which views to show and what to dimension; it works out the views,
hidden lines and sections itself and writes an SVG drawing sheet with border, title block,
dimensions, tolerances and GD&T. The same binary serves a browser editor in which you build and
lay out drawings with the mouse, while the drawing stays a plain JSON file you can diff, script
and keep next to the CAD (for example CadQuery scripts that write the STEP files).

It is written in Rust with no dependencies beyond serde: its own STEP reader, B-rep, hidden-line
removal and SVG output.

## What it draws

- **Views:** base views from any direction (standard or isometric), projected views (third or
  first angle), section views with hatching (each part of an assembly hatched on its own,
  fasteners and pins left plain), and detail views (circle or ellipse, at any scale). Hidden
  lines, centre lines and centre marks, tangent edges as thin lines.
- **Dimensions:** linear (horizontal, vertical, aligned), ordinate, angle, diameter and radius,
  on model geometry, section outlines or construction geometry. Tolerances: ±, limits, ISO 286
  fits (`H7`, `f7`), basic (boxed) and reference (bracketed) values, chosen decimal places.
- **GD&T (ISO 1101):** feature control frames of every characteristic, with modifiers and datum
  references, on a feature or on a dimension; datum symbols and datum targets; frames, notes,
  threads and a datum merged onto one leader.
- **Notes and threads:** leader notes and free notes; cosmetic threads (ISO 6410) on holes and
  shafts with their callouts, from the drawing JSON or from the part itself (see
  [Threads from CadQuery](#threads-from-cadquery)).
- **Construction geometry:** points (intersections, centres, points on circles), lines and
  circles, drawn thin, to dimension virtual sharps, pitch circles and angles.
- **Sheet:** A0–A4, landscape or portrait, zone border, title block (drawing number, revision,
  material, finish, general tolerances, notes, projection symbol) and marking boxes.
- **Layout:** views stay where the JSON puts them; `stepdraw fit` lays them out to fit the sheet,
  and every render warns about views or annotations that overlap or leave the frame.

Features are picked with CadQuery-style selectors, e.g. `faces('%CYLINDER').faces('>Z')`, plus
`d(12)` / `r(6)` by size, `cpoint('P1')` for construction geometry and `cut(...)` for section
outlines; see [docs/drawing-json.md](docs/drawing-json.md) for the whole drawing format.

## Commands

```
cargo build --release
./target/release/stepdraw examples/json/bracket.json         # render: writes examples/svg/bracket.svg
./target/release/stepdraw drawing.json part.step -o out.svg -c config.json
./target/release/stepdraw serve examples --port 8080          # editor at http://127.0.0.1:8080/
./target/release/stepdraw auto examples/step/bracket.step     # a first drawing JSON for a part (--base: base view only)
./target/release/stepdraw fit examples/json/bracket.json      # lay the views out to fit the sheet (writes the JSON)
./target/release/stepdraw probe examples/step/bracket.step "faces('%CYLINDER').faces('d(12)')"   # what a selector picks
```

| command | does |
|---|---|
| `stepdraw <drawing.json> [part.step]` | renders the drawing to SVG; warnings (selectors that pick nothing, views that don't fit, ...) go to stderr and the SVG is still written |
| `serve [folder]` | the browser editor for the drawings in a project folder (127.0.0.1 only) |
| `auto <part.step>` | a starting drawing: views, overall dimensions, hole sizes and positions, shaft diameters |
| `fit <drawing.json>` | places the views to fit the sheet and writes their places into the JSON |
| `probe <part.step or drawing.json> [selector...]` | lists what each selector picks (type, size, centre, normal, part of an assembly); with none, counts the faces of each part by type |

## Project folders

A project folder keeps its drawing JSON files and STEP files either in the folder itself or in two subfolders, `json` and `step` (the examples use the subfolders):

```
examples/
  json/bracket.json      "step_file": "bracket.step"
  step/bracket.step
  svg/bracket.svg        written by stepdraw and the editor's Save SVG
```

The STEP file can be passed as the second argument or as `"step_file"` in the JSON. A `step_file` is looked for relative to the JSON file first, then by its file name next to the JSON and in a `step` folder there, and, for a JSON in a `json` folder, in the folder above and its `step` folder. So a drawing in `json/` can name its part `"bracket.step"`. `stepdraw auto` writes the JSON for a STEP file in a `step` folder to the `json` folder beside it (made if need be), and otherwise next to the STEP file. Without `-o`, the SVG goes in the project's `svg` folder (beside the `json` folder, or for a JSON elsewhere a `svg` folder next to it), made if need be.
`config.json` is read from `-c`, otherwise from the current directory, then next to the executable, otherwise built-in defaults.
Warnings (unmatched selectors, views that don't fit, etc.) go to stderr; the SVG is still written.

## Output

- ISO A0–A4 sheet, landscape or portrait (default A3 landscape), border with reference zones of about 50 mm: letters across the top and bottom, numbers down the sides (A–G and 1–5 on A3 landscape). A4 has narrower margins so the 180 mm title block fits.
- Title block (bottom right): drawing number, issue, revision, size, description, material, finish, general tolerances (default `UNLESS STATED: X.X ±0.4  X.XX ±0.15  ANGLES ±0.5°`, set with `general_tolerances`; two or more spaces separate its columns), notes, drawn by, date, scale, projection symbol. A marking box (`marking`, default `-` from config.json, bold like the drawing number) left of the general tolerances, and the same in a box at the top left of the frame; views are kept clear of both.
- One SVG group per view (`id` = view name), each containing `<name>-geometry`, `<name>-GDandT`, `<name>-dimensions`
  (also labelled `geometry`, `GDandT`, `dimensions` for Inkscape). Each view group is positioned by a single `translate`.

## The editor

```
./target/release/stepdraw serve examples          # project folder; --port 8080 by default
```

Then open http://127.0.0.1:8080/ in a browser. In short:

- open a drawing from the project, or start one from a STEP file (a bare base view or an
  automatic drawing), or create drawings for every part that has none;
- pick faces, edges and points on the sheet and add dimensions, GD&T, datums, notes, threads,
  centre lines and construction geometry from the selection panel; the editor writes the
  selectors for you;
- add, move, turn, rescale and convert views (projected, section, detail), move cutting planes
  and detail circles;
- drag dimensions, frames, notes and labels into place; the places are written to the JSON;
- edit any item's JSON in a code editor (completion, checking, hover help) with a live preview;
- undo and redo everything; save the JSON and the SVG; **Help** (<kbd>F1</kbd>) shows the
  drawing JSON reference and the keyboard shortcuts.

The details:

- **Opening a drawing:** pick a drawing JSON from the list (every `.json` with `views` in the served folder or its `json` subfolder), or open/drop one from elsewhere. The editor lists the STEP files in the served folder and its `step` subfolder; other subfolders are not searched. An opened JSON's STEP file is looked up by name in the served folder and its `step` folder. stepdraw renders it and the SVG is shown, with stepdraw's warnings behind the warnings button.
- **New from STEP…:** makes a new drawing for a STEP file in the folder and opens it. The STEP list shows how many drawings each file has already, and the ones of the chosen file are listed beside it (click one to open it instead). The dialog asks what to start with: **Base view only** (the default; `stepdraw auto --base`: the base view with nothing on it, to build up yourself) or an **Auto drawing** (as `stepdraw auto`, described below). The drawing JSON is written to the `json` folder when the STEP file is in the `step` folder (otherwise next to the STEP file) as `<part>.json`, or `<part>-auto.json` (`-auto-2`, …) if that exists; nothing is overwritten. What the auto drawing puts in:
- **Create drawings…** (the arrow beside **New from STEP…**): makes a drawing for every STEP file in the folder (and its `step` folder) that no drawing uses yet. They are listed, all ticked (untick any to skip), with the same choice of **Base view only** (the default) or **Auto drawing**; each drawing JSON is written where **New from STEP…** puts it, never over an existing file. A drawing "uses" a STEP file when its `step_file` finds it (see Project folders).
  - **Views:** a base view looking at the side with the most holes (the front if there are none), a projected view for each other side that has holes (left, right, top, bottom or back), and a side view for the depth if none of those shows it. The scale is the largest standard one that fits A3.
  - **Overall dimensions:** width and height in the base view and depth in a side view, between the part's outermost faces (or edges, or points). A round outline gets its diameter instead.
  - **Holes:** round holes along X, Y or Z, each shown in the view of a side it opens onto (a through hole in only one of them). One diameter per set of alike holes (`2X Ø<> THRU`, `Ø<> x 5 DEEP`) and ordinate positions across and up the view, from its left and bottom edges, or from the axis of a round part.
  - **Shafts and bosses:** the diameter of each, in a view that shows it from the side where there is one.

  It's a starting point: drag things into place, add tolerances and GD&T, and Save. Holes at an angle aren't dimensioned (the status bar says so).
- **Failed annotations:** an annotation that can't be drawn, or whose selector picks nothing (a note is then placed on its own), is shown in red in the middle of its view, with the reason (e.g. `⚠ linear dimension 2: unknown direction 'Q'`). Right-click it to fix its JSON, or <kbd>Del</kbd> to remove it; the red text goes when it is drawn properly. It is in the SVG too, so a drawing with a broken annotation is not mistaken for a finished one.
- **New items are selected:** anything added (a dimension, frame, note, datum, thread, construction point / line / circle, axis, base, projected, section or detail view, or a view converted to another kind) is selected once it is drawn, with **Select** switched to its kind (Annotations, or Views for views), so <kbd>J</kbd> opens its JSON and the arrow keys move it. An annotation added from the Selected geometry panel leaves **Select** on Geometry, with the geometry still picked and the new annotation selected: right-click it or press <kbd>E</kbd> to edit it.
- **Re-render** (<kbd>R</kbd>): after editing the JSON, renders it again. View moves are kept by view name. Annotation moves are kept if the drawing still has the same annotations in the same order.
- **Hidden geometry / Border** (header): **Hidden geometry** shows construction geometry marked `"hidden"` (faded) so it can be picked, and shown again with the **Show** button in its JSON window (**Hide** / **Show**); hidden items are left out of the downloaded SVG. **Border** switches the sheet border and title block on and off (the drawing's `"sheet": { "border": false }`).
- **Selection mode:** the **Select** list sets what a click picks, and <kbd>Tab</kbd> / <kbd>Shift</kbd>+<kbd>Tab</kbd> cycles through the options:
  - **Annotations:** dimensions, frames, datums and notes.
  - **Views:** a whole view, by clicking anywhere in its area.
  - **Geometry:** individual faces, edges and points (hidden edges too, where hidden lines are drawn), never whole views or annotations.
    - Click one to select it; <kbd>Ctrl</kbd>+click adds or removes; click empty space or press <kbd>Esc</kbd> to clear.
    - The selection is highlighted in every view and listed in a panel, with a selector that matches exactly the selected items (copy it, or insert it in the JSON editor).
    - Dragging pans the sheet; views don't move in this mode.
    - Below the selection, the panel's buttons sit in two frames: **Annotate** (Dimension, Ordinate, GD&T, Datum, Note, Thread, Axis) and **Construct** (Point, Line, Circle). A button is greyed out when it can't be used on the selection; its tooltip says why. While the panel is shown, a button's underlined letter on the keyboard presses it (its first letter: <kbd>D</kbd>imension, <kbd>O</kbd>rdinate, <kbd>G</kbd>D&T, Dat<kbd>u</kbd>m, <kbd>N</kbd>ote, <kbd>T</kbd>hread, <kbd>A</kbd>xis, <kbd>P</kbd>oint, <kbd>L</kbd>ine, <kbd>C</kbd>ircle); on a greyed-out button it says why in the status bar.
    - **Dimension** (in the selection panel's **Annotate** frame) adds the dimension below straight away to the view clicked last, and re-renders (<kbd>Ctrl</kbd>+<kbd>Z</kbd> removes it). Only if it can't be drawn (a selector that matches nothing, a dimension stepdraw can't place) does the JSON editor open on it, with the reason, so you can fix it and Apply.
    - **GD&T / Datum / Note / Thread** (also under **Annotate**) open the JSON editor on a new entry for the selection, in the view clicked last, with the selectors filled in. Apply adds it to that view's list.
      - **Dimension:** a circle, cylinder or cone gives a diameter, an arc a radius, a straight edge its length (between its end points), two straight lines (edges or construction lines) an angle unless they are parallel in the view (then the distance across them), a construction circle its diameter as a pitch circle (`Ø<> PCD`), any other two items the distance between them, and three or more equal holes `nX Ø<>`. It takes one or two items (or equal holes); for more it is greyed out.
      - **Ordinate** (two or more items): ordinate dimensions from the first item picked (the origin) to each of the others, along the direction they spread most.
      - **GD&T:** holes and bosses get position Ø0.1 Ⓜ to the drawing's datums; planes flatness (or parallelism to datum A once there are datums); straight edges straightness; cones circular runout; anything else surface profile.
      - **Datum:** the next free letter (I, O and Q are skipped). **Note:** `Ø5 THRU` / `2X Ø5 THRU` for holes, otherwise `NOTE`.
      - **Thread:** the metric size is worked out from the tap drill (Ø5 → M6, Ø3.3 → M4). It works on any hole or shaft: its cylinder (between its outline lines), a straight edge of it, or a circle or arc (seen end-on, or the rim of a chamfer, which picks the coaxial cylinder). A picked circle or arc is written as the cylinder it bounds, so the thread is drawn on that cylinder in the view (end-on or side-on). A blind hole is threaded to 70% of its depth unless `depth` says otherwise. With a flat face picked it is greyed out. On a hole or shaft whose thread is in the STEP file it opens that thread's `step` entry instead.
- **Moving views:** a view moves with its annotations. A projected or section view slides only along its projection axis and follows its parent view across it, so it stays aligned. Moving a view leaves the views aligned with it where they are on the sheet along their projection axis (their `distance` is adjusted when the move is written) and takes them along across it, so they stay aligned. Detail views and other base views move freely.
  - **Recorded in the JSON:** when you let go of a view (or stop nudging it), its place is written to the drawing JSON and the drawing re-renders with it there. A base view gets `"location"`, and a detail view gets `"location"` of its centre. A projected or section view gets `"distance"`, its distance from its parent along the projection axis, so it stays aligned with its parent. Views placed this way are not moved by stepdraw's own layout (they can overlap other views or the title block; you get a warning). <kbd>Ctrl</kbd>+<kbd>Z</kbd> undoes a move, and double-clicking a view placed this way removes its `location` / `distance` so stepdraw places it again.
- **Moving annotations:** dimensions, GD&T frames, datum symbols, datum targets and notes can be dragged. A moved dimension (ordinates: see below) has its place written to the JSON as `"location"` (its text centre, sheet mm from the view's centre) and is re-rendered there, so the move is kept in the file; double-click a dimension to remove it and let stepdraw place it again (<kbd>Ctrl</kbd>+<kbd>Z</kbd> undoes either). A moved datum symbol (on a feature), GD&T frame or note gets a `"location"` the same way (the centre of its box), with its leader square to the edge, radial to a circle or from the same point on a face, as it is drawn while you drag; sliding its end with the handle stays an editor move. Double-click one to let stepdraw place it again. Moving one annotation never moves any other: the others are laid out as if it were still where stepdraw put it. Other annotations' moves are kept in the downloaded SVG.
  - **Linear and aligned dimensions:** the dimension line moves square to the feature, and the extension lines stretch to follow. The text slides along the line; if it goes beyond the extension lines, the dimension line is extended to it. <kbd>Shift</kbd>-drag moves only the line.
  - **Leaders:** the symbol moves, and the leader stays on its feature. A selected leader that doesn't end in an arrow (datum triangle, a dot on a face, a datum-target cross) shows a handle on its end at the part. On an edge seen edge-on the end slides along the edge's line, and past the edge it gets a thin extension line (a datum on an extension line); on a face seen face-on it moves anywhere. The symbol stays put. On an edge seen edge-on, it slides along the edge, square to it. On a circle it stays radial (diameter and radius callouts too). On a face seen face-on, it keeps its point.
  - **Angle dimensions:** the number follows the pointer round the vertex: its distance sets the arc's radius, and it can go anywhere round the arc; past an end of the arc, the arc is extended to it. <kbd>Shift</kbd>-drag changes only the radius. The place is kept in the dimension's `location`, and `"flipArrows": true` puts the arrows outside the lines, pointing in.
  - **Ordinate labels:** each label moves with its jogged leader. A selected label shows two handles on its leader: the **tip** (the end nearest the feature), and the **corner** (where the leader bends). Both move only at right angles to the group's direction (along the feature's line). Letting go of a label or a handle writes that feature as `[selector, tip, corner, text]` in `origin` or `targets` (each place `[x, y]` sheet mm from the view's centre, y up) and re-renders; <kbd>Ctrl</kbd>+<kbd>Z</kbd> undoes it, and double-clicking the label puts it back to the plain selector so stepdraw places it again.
- **Editing an annotation's JSON:** in Annotations mode, right-click an annotation to open its entry from the drawing JSON in a code editor (Monaco, the VS Code editor), or select it and press <kbd>E</kbd>. <kbd>J</kbd> opens the JSON of whatever is selected: an annotation, a view, a section's cutting-plane arrows or a detail's circle (that view's entry), a view's label, or a construction item (also one picked in Geometry mode). Clicking (or right-clicking) a construction point, line or circle opens its JSON too, with a row of buttons for what can be done with it: the dimensions a line can have (length, angle to another line), **Hide** / **Show** and **Delete**. The preview shows the item being edited in orange, with anything merged onto the same leader; a view being edited gets a dashed orange box. The editor has:
  - **Completion** for property names, value lists (types, sides, characteristics, modifiers, tolerance types) and snippets (tolerances, common frames).
  - **Selector suggestions:** the selectors already used in the drawing, plus common ones.
  - **Hover help** for every property.
  - **Checking:** misspelt properties, bad values and missing required fields are marked.
  - **Comma fixing:** when you pause typing, commas missing at line ends are added and extra ones (before `}` / `]`, doubled) are removed, if that makes the JSON valid. A comma next to the cursor is left alone while you type. **Apply** always fixes them. <kbd>Ctrl</kbd>+<kbd>Z</kbd> undoes a fix.

  - **Preview:** beside the editor, the drawing is re-rendered with your edit as you type (not saved), zoomed to the annotation's view, with stepdraw's warnings. If the annotation can't be drawn, the preview says so.
  - **Highlighting:** the preview shows the geometry the edited item refers to (every selector in it: `from`, `to`, `of`, `attach`, `targets`, also in nested frames) in purple, and the geometry of the selector on the cursor's line in green, with a count above the preview ("at cursor: 2 edges", or the selector's error). A face seen edge-on lights up its edges.
  - **Selected geometry:** its selector comes first in the selector completions, and the **Insert** button puts it at the cursor.

  **Apply** (<kbd>Ctrl</kbd>+<kbd>Enter</kbd>) replaces just that entry in the drawing JSON, keeping the rest of its formatting, then re-renders, keeping your moves. The edit stays in the page (the file name shows "• unsaved") until you save it.
  - **Requirements:** the editor loads from cdn.jsdelivr.net on first use; offline, you get a plain text box without completion.
  - **Dimensions in three boxes:** a dimension's window is split into **Dimension** (its JSON without `gdt` / `notes`, 2/5 of the height), **GD&T** (its `gdt` frames, 2/5) and **Notes** (its `notes`, 1/5; old-style notes with `"merge": "<its id>"` show here too and move into it on Apply) and a one-line **Datum** box (its `datum` label, e.g. `A`; a datum symbol pointing at it with `"dimension": "<its id>"` shows here too and moves into it on Apply). Each box has its own completion and checking, and the preview and **Apply** use all of them. The GD&T, Notes and Datum bars each have an **Unmerge** button (enabled when the box has something in it): it applies the window's other edits and takes that section off the dimension, making each frame, note or datum an entry of its own on the same feature (the dimension's `of`); for a linear or angle dimension, frames and datums are tied to the dimension by its `id` (`"dimension": "dim1"`) and notes go on its `from` feature. <kbd>Ctrl</kbd>+<kbd>Z</kbd> undoes it. Clicking into a blank Notes box fills in the smallest note, `[ { "text": "" } ]`, with the cursor in its text (left as it is, it adds nothing). A blank GD&T box lists a ready-made frame for every characteristic as soon as you click into it (<kbd>Ctrl</kbd>+<kbd>Space</kbd> brings the list back); inside a list, the same frames are offered for each new entry. A frame that refers to a dimension by `id` (`"dimension": "dim1"`) is a separate entry and does not appear in the GD&T box.
  - **→ Radius / → Diameter:** in the JSON window of a diameter or radius dimension, switches it to the other kind in the editor (an `R<>` / `Ø<>` in its `text` is swapped too); the preview shows it and **Apply** puts it in the drawing. Any circle, arc, cylinder or fillet can be dimensioned either way.
  - **The window stays open:** only **Apply**, **Cancel** and **Merge with…** close it, and <kbd>Esc</kbd> when nothing in it has been edited (with edits, <kbd>Esc</kbd> only says so; a completion list or other popup in the code editor closes first). Its other buttons (**Unmerge**, a section's **Unmerge**, **Move to view…**, a construction item's buttons such as **Length** and **Hide**) apply any edit made in it, do their job and reload the window on the same item (after **Move to view…**, where it went); **Change reference…** and **Angle to…** hide it while you pick on the drawing and bring it back when you press **Use selection** or **Cancel**. **Delete** closes it, as the item is gone.
  - **Merge with…:** for a diameter / radius dimension, cosmetic thread, GD&T frame or note on a feature, this button puts other items on the same feature (same hole or shaft axis, same face or edge) in the same view onto its leader. Those items are highlighted in purple, with the one being edited in orange; click one to merge it, or <kbd>Ctrl</kbd>+click several and release <kbd>Ctrl</kbd> to merge them all (a banner above the drawing has **Merge** and **Cancel** too; <kbd>Esc</kbd> cancels). While you pick, the Selected geometry panel is hidden; it comes back, with its selection, when the merge ends. An edit made in the editor is applied first. A frame or note merged with a dimension moves into the dimension's JSON (its `gdt` / `notes`, edited in the dimension window's GD&T and Notes boxes), and a note merged with a frame moves into the frame's `notes`. A datum symbol on the feature can be merged too: it becomes the dimension's (or, without a dimension, the frame's) `datum` (one per item). Merging an item that already has things merged onto it attaches each of them to the new head separately: a frame's notes and datum go into the dimension's `notes` / `datum`, and threads merged onto it are re-pointed at the dimension; threads (and frames merged onto a frame) stay in their lists with `"merge": "<id>"`. A merged item has no leader of its own, so the editor of the item it is merged onto lists it under **Merged:** (click it to edit it) with an **Unmerge** button, which also takes frames, notes and the datum back out of the head's JSON onto their own leaders. <kbd>Ctrl</kbd>+<kbd>Z</kbd> undoes a merge or unmerge. See [Merged callouts](docs/drawing-json.md#merged-callouts).
- **Inserting a base view:** in Views mode, right-click empty sheet (away from the views) and pick which side the new view looks at (Front by default), then **Insert**: a base view is added there, at the scale of the first base view.
- **Converting a projected view to a base view:** a projected view's right-click popup has **Convert to base view**. The view becomes a base view looking the same way, at the same place and scale, taken out of its parent's projection group so it moves on its own; its annotations and the views made from it go with it. <kbd>Ctrl</kbd>+<kbd>Z</kbd> undoes it.
- **Adding projected views:** right-click a base, projected or section view (off its annotations) for a small pad of four arrows at the pointer; an arrow adds a projected view on that side of it on the sheet and re-renders (`"position"` follows the drawing's first / third angle `projection`; a side the view already has is greyed out). Detail views can't have projected views. In Geometry mode right-click does nothing.
- **Section on / off:** the same pad has a **Section view** checkbox. Ticking it on a projected view turns it into a section of its parent view: it moves from the parent's `projected` list to its `sections`, gets the next free letter, and the parent view shows the section arrows (the cutting plane goes through the centre of the part until you move it). Unticking a section turns it back into a projected view (its `label`, `through`, `point` and hatch settings are dropped). Its annotations and the views projected from it go along. Base and detail views can't be sections, nor can a view projected from a section. It's greyed out when it can't be done (the tooltip says why). <kbd>Ctrl</kbd>+<kbd>Z</kbd> undoes it.
- **Hidden lines:** every view's popup has a **Show hidden lines** checkbox (the detail popup has a **Hidden lines** box with its other settings). It sets that view's `"hidden_lines"` to `true` or `false`. <kbd>Ctrl</kbd>+<kbd>Z</kbd> undoes it.
- **Scale of a base view:** a base view's popup has a scale box. For the first base view it is labelled **Sheet scale**: that view's scale is the scale shown in the title block. Change the number and press <kbd>Enter</kbd> (or leave the box) to set the view's `"scale"` and re-render; its projected, section and detail views follow. <kbd>Ctrl</kbd>+<kbd>Z</kbd> undoes it.
- **Deleting one ordinate label:** with an ordinate label selected, <kbd>Del</kbd> removes just that feature from the dimension's `targets` (the other labels keep their moves). The origin's label, or the last one left, deletes the whole dimension.
- **Orientation of a base view:** a base view's popup also has a list of standard orientations: Front, Back, Right, Left, Top, Bottom and Isometric (model Z up; Top and Bottom have Y up and down). Next to it, ⟲ and ⟳ turn the view 90° on the sheet. These set the view's `"direction"` and `"up"`, and its projected, section and detail views follow. Its annotations keep their selectors, so some may no longer fit the new view; the status bar names any new warning. <kbd>Ctrl</kbd>+<kbd>Z</kbd> undoes it.
- **Detail views:** the view popup's **Add detail view** button adds a circular detail of that view centred where you right-clicked, with the next free letter, a radius of about a sixth of the view and twice the view's scale. In Views mode a detail's circle and letter on the parent view can be selected and dragged; when you let go the detail's `"point"` is set to the new centre (replacing `center`) and the drawing re-renders. Right-clicking a detail view, or its circle on the parent, opens a popup to change its **shape** (circle or ellipse), **radius**, the ellipse's **radius 2** and **angle**, and its **scale**. The drawing re-renders every time a value changes; **Accept** (or <kbd>Enter</kbd>) keeps the change, while **Cancel**, <kbd>Esc</kbd> or a click elsewhere puts the detail back as it was. <kbd>Ctrl</kbd>+<kbd>Z</kbd> undoes each of these.
- **View labels:** a view's label ("SECTION A-A", "DETAIL D (2:1)", or "SCALE: 2:1" on a view not at the sheet scale; a section not at the sheet scale has it as a second line) can be selected and dragged in Views or Annotations mode, anywhere relative to its view. When you let go, the move is written to the view's `"title_offset"` ([x, y] sheet mm from its usual place under the view) and the view's own place is recorded too (`location` / `distance`), so it doesn't shift because its label moved. The label goes with its view when the view moves. Double-click a label to put it back under its view; <kbd>Ctrl</kbd>+<kbd>Z</kbd> undoes a move.
- **Moving a cutting plane:** in Views mode the section arrows on a parent view (line, arrows and letters) can be selected and dragged. They move square to the cutting plane, and when you let go the section's `"point"` is set to the new place (replacing `through`) and the drawing re-renders, so the section view shows the new cut. <kbd>Ctrl</kbd>+<kbd>Z</kbd> undoes it.
- **Title block and sheet:** click the title block or the marking box at the top left (or right-click either) to edit its JSON; a drawing without `"marking"` gets the one shown filled in, so applying records it. The same window has the scale of the first base view (the one the title block shows) as a number, and the sheet size (A0–A4) and orientation, and **Hide border and title block** (`"sheet": { "border": false }`), the drawing's **line widths** (visible, hidden, thin and border, in mm; empty boxes use config.json's, shown greyed; written as `"line_weights"`), which leaves both out so the views can use their space; a faint dashed box (editor only, not in the downloaded SVG) shows where the title block was, and clicking it opens this window again. All four show in the preview and are applied with **Apply**. Views with a fixed `location` keep it when the sheet size changes, so you may need to move them.
- **Section outlines:** in a section view each line and arc of the cut outline (where the cutting plane cuts a face) can be picked in Geometry mode on its own, like an edge, and dimensioned: two lines give the distance across them (or the angle between them), one line its length, an arc its radius. They are written as `cut(<face selector>, k)`, `k` counting that face's cut curves (a hole cut along its axis has two lines).
- **Centre lines:** in Annotations mode a centre line or centre mark can be selected like an annotation; <kbd>Del</kbd> removes it from that view (its feature goes in the view's `hidden_axes`, or an added one comes out of `axes`; <kbd>Ctrl</kbd>+<kbd>Z</kbd> brings it back). In Geometry mode an axis can be picked: it stands for its centre (a mark) or its middle (an axis line), so **Construct › Circle** (round it, with a diameter) and **Construct › Line** work from it. **Annotate › Axis** on picked curves (circles, arcs, cylinders, cones, even part ones such as a rounded corner) draws their centre mark or axis (the view's `axes`).
- **Construction geometry:** in Geometry mode pick two straight lines of a view (<kbd>Ctrl</kbd>+click the second) and press **Construct › Point** (where they meet, extended if need be: a virtual sharp), or a straight line and a circle or arc, or two circles or arcs, and press **Construct › Point** (where they cross, lines taken as endless and arcs as whole circles; offered only when they do meet; `"where": "max"` / `"min"` / `"center"` picks which of the two crossings, and a tangent point is used whatever it says), or one circle or arc and press **Construct › Point** (on its circumference, at an angle you give, or at its centre if you leave the angle blank), or any two items (geometry or construction geometry) and press **Construct › Line** (between their reference points: a point, a circle's centre, an edge's midpoint, a face's centre), or two points (vertices, centres of circles and arcs, construction points) and press **Construct › Circle** (centred on the first point, through the second); **Construct › Circle** also takes one point (you give the diameter) or one construction circle (a circle centred on it at an angle, with a diameter: holes on a pitch circle). An arc (an arc edge, a part cylinder, a fillet) always stands for the centre of its radius, not the middle of its extent; a fillet seen side on shows two arcs, and the one picked is used (`near`). They go in the view's `constructedGeometry`, drawn thin (lines and circles dashed). In the JSON their places and sizes can also be given directly: `at` [x, y] (model mm from the view's centre), a line's `to` or `length` and `angle`, a circle's `diameter` or `radius`. Pick them in Geometry mode (the cross, or the dashes) to dimension them (`cpoint('P1')`, `cline('L1')`, `ccircle('C1')`; **Dimension** gives a circle's diameter and a line's length); in Annotations mode, clicking (or right-clicking) one opens its JSON window (its completion offers only the fields of its `type`, suggests the drawing's construction points, lines and circles where each field takes one, has a snippet for every way of placing a point, line or circle, and marks what is missing, e.g. "A circle needs a size: through, diameter or radius"), with a row of buttons above the editor: a line's **Length** (aligned, horizontal or vertical) and **Angle to…** another line; for **Angle to…** a banner asks you to pick the other line (in Geometry mode) and press **Use selection**. The row also has **Hide** / **Show** and **Delete** (a button closes the window first, asking if you have edited the JSON).
- **Threads of the STEP file** ([Threads from CadQuery](#threads-from-cadquery)) are drawn without a JSON entry. Right-click one to change how it looks in that view: `show`, `callout`, `text`, `location`. Its size, pitch and length can't be changed there; the editor marks them as errors and stepdraw ignores them. Drag the callout to place it (double-click puts it back). <kbd>Del</kbd> on the callout hides it in that view, and on the thread's lines hides the thread; the **Thread** button on the hole opens the entry again. **Merge with…** works as for other items, and **Move to view…** moves the callout.
- **Move to view…:** in an annotation's JSON window (dimensions, GD&T frames, datums, datum targets, notes, threads), this list moves the item to another view: it goes from this view's list to the end of the same list in the chosen view, with any items merged onto its leader. Its selectors pick model features, so they work in any view (a `cpoint('P1')` etc. needs that view to have the construction geometry). <kbd>Ctrl</kbd>+<kbd>Z</kbd> undoes it.
- **Change reference…:** in an annotation's JSON window, this button changes the feature it is attached to: the editor switches to Geometry mode with a banner; pick the new feature (choose which reference first, e.g. `from` or `to`, when it has several) and press **Use selection**. <kbd>Esc</kbd> or Cancel leaves it as it was; <kbd>Ctrl</kbd>+<kbd>Z</kbd> undoes it.
- **Deleting:** <kbd>Del</kbd> deletes the selected annotation or view (with everything in it) from the drawing JSON at once, without asking, and re-renders; the other items keep their moves. <kbd>Ctrl</kbd>+<kbd>Z</kbd> (or the Undo button) puts deleted items back, the last one first, in their old place in the JSON; moves made since the deletion are undone first. <kbd>Ctrl</kbd>+<kbd>Y</kbd> also puts deletions back (when there are none it redoes a move; <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd> always redoes). Deletions are unsaved edits like any other until you Save. The drawing's only view can't be deleted.
- **Editor controls:** undo/redo, double-click to reset an item, arrow keys to nudge, pan and zoom.
- **Saving the JSON:** **Save** (<kbd>Ctrl</kbd>+<kbd>S</kbd>) writes the edited drawing JSON back to its file. **Save as…** (<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd>) asks for a path inside the served folder (offering the `json` folder when there is one; asking before replacing a file); if the drawing's `step_file` wouldn't be found from the new place, it is changed to a path that is. A JSON opened from elsewhere is saved with Save as. The browser warns before you leave the page or open another drawing with unsaved edits. View moves are written to the JSON (see Moving views); annotation moves are not part of the JSON, and are kept in the downloaded SVG.
- **Saving the SVG:** **Save SVG** writes the edited drawing to the project's `svg` folder as `svg/<drawing>.svg` (made if need be); a drawing opened from outside the served folder is downloaded instead. The offsets are stored in the file.
- **Help** (<kbd>F1</kbd>): a panel with the drawing JSON reference ([docs/drawing-json.md](docs/drawing-json.md)), a contents list and a find box. Its last section, **Keyboard shortcuts**, is a cheat sheet of the editor's keys and mouse actions. Every example has a **Copy** button. In the JSON editor, **Help** (or <kbd>F1</kbd>) opens it at the section for the entry being edited, and the examples get an **Insert** button that puts them at the cursor.
- **Linking:** `?drawing=<path>` in the URL opens that drawing straight away.
- **Security:** the server listens on 127.0.0.1 only, reads files only inside the served folder, and refuses requests that don't come from a local host name.
- **Speed:** the server keeps each view's hidden-line result (by STEP file contents and the view's direction, scale and settings), so a re-render only computes views that changed; the curves of a view are classified on all CPU cores. `STEPDRAW_PROFILE=1` prints where a render spends its time.
- **Changing the page:** the editor page (`tools/editor.html`) is built into the binary, so rebuild after changing it.

Selectors for picked geometry:
- **Shortest chain:** the server searches for the shortest chain of up to three steps (`%TYPE`, `>X`, `<Y[n]`, `|Z`, `+Z`, directions of the picked items, and `a or b` within a step) that selects exactly the picked items. Two holes, for example, give `edges(">Z").edges("<Y[1] or >Y[5]")`.
- **Fallback:** if no chain matches, it uses item numbers, e.g. `faces("@3 or @7")`. `@n` is a selector atom (the n-th face / edge / vertex of the STEP model); it is only stable while the STEP file doesn't change.
- **Pick layer:** renders done by the server carry an invisible pick layer (`<g class="pick">`) for this. The command line output and **Save SVG** don't include it.

Each annotation is written as `<g class="ann" data-kind="linear|leader|angle|ordinate|free" data-src="/views/0/dimensions/3">`; `data-src` is the JSON pointer of its entry in the drawing JSON. Its `data-` attributes record what it is attached to, in the view's coordinates.

## Threads from CadQuery

`python/cq_threads.py` adds cosmetic threads to CadQuery's `Workplane`. The geometry stays plain cylinders; the threaded faces are named in the STEP file, and stepdraw draws and calls them out.

```python
import cadquery as cq
import cq_threads                       # adds the methods to cq.Workplane

part = (cq.Workplane().box(60, 40, 20)
        .faces(">Z").workplane().pushPoints([(-15, 0), (15, 0)]).hole(6.8)
        .thread("%CYLINDER"))           # 2X M8x1.25-6H THRU
part.exportThreaded("part.step")
```

Install it with `pip install ./python` into the Python that has CadQuery, or put the `python` folder on `sys.path`, as `examples/py/threaded_block.py` does.

`thread(surface, start=None, type="metric", size=None, pitch=None, length=None, tolerance=None, id=None, left=False, color="orange", diameter=None)`

| argument | default | meaning |
|---|---|---|
| `surface` | *required* | Selector of the cylinders to thread, e.g. `"%CYLINDER"`. Every hole and shaft it picks gets the thread; corner fillets are skipped. |
| `start` | the open end | The end the thread starts at: `">"` the far end of the hole or shaft along its axis, `"<"` the near one. The axis is taken to point towards +Z, or +X / +Y if it is nearer that, so `">"` is the top of an upright hole. Where both ends are open, the default is the one that can be reached from outside the part, then the one in a flat face, then `">"`. |
| `diameter` | any | Only holes and shafts modelled at this diameter, mm, e.g. `diameter=6.8` where the part has holes of several sizes. For a hole this is the drilled diameter, not the thread's size. |
| `type` | `"metric"` | `"metric"`, `"UNC"` or `"UNF"`. |
| `size` | from the diameter | `"M8"`, `8`, `"M10x1.25"`, `"1/4"`. A hole is taken as the tap drill (Ø6.8 → M8), a shaft as the nominal size. |
| `pitch` | the standard coarse pitch | mm. |
| `length` | through: all of it; blind: its length less 5 pitches | Full thread from the start, mm, or `"thru"`. |
| `tolerance` | `6H` / `6g` (`2B` / `2A`) | Thread class. |
| `id` | `T1`, `T2`, … | The thread's name in the drawing. Holes of one call with the same thread share it. |

- **Errors:** it raises `ValueError` when a blind feature is too short to leave 5 pitches and at least one pitch of thread (give `length`), when no standard size suits the diameter (give `size`), when the size doesn't fit the hole or shaft, when nothing picked has the given `diameter`, or when `start` is the closed end of a blind feature.
- **Later operations:** cuts and fillets after `thread()` are fine. Moving, rotating or mirroring the part is not; `exportThreaded` then raises an error.
- **Export:** `exportThreaded(path)` writes the STEP file. `threadAssembly()` gives the `cq.Assembly` instead, with each threaded face added by `addSubshape` (name, colour, layer `COSMETIC_THREAD`). A plain `cq.exporters.export` leaves the threads out. Tested with CadQuery 2.8 and 2.6; on 2.6 use `exportThreaded`, because there `Assembly.export` drops the names.

The names and the JSON fields are in [docs/drawing-json.md](docs/drawing-json.md#threads-in-the-step-file).

## config.json

| key | default | meaning |
|---|---|---|
| `projection` | `"third"` | `"third"` or `"first"`; the drawing JSON may override |
| `text_height` | 3.5 | dimension / note text height (mm) |
| `hidden_lines` | false | default for every view (`"hidden_lines": true` on a view turns them on) |
| `centre_lines` | true | default for every view; section views show only the axes of holes and other round features the cut passes through, with no centre marks |
| `tangent_edges` | `"thin"` | smooth (tangent) edges, such as where a fillet blends into a face: `"thin"` draws them as thin grey witness lines (class `tangent`), `"none"` leaves them out, `"visible"` draws them like any other edge |
| `dim_offset`, `dim_spacing` | 10, 8 | first dimension line distance from the view, spacing of stacked dimensions |
| `view_gap` | 20 | minimum gap between views |
| `decimals`, `trim_zeros`, `angle_decimals` | 2, false, 2 | number formatting: places shown (`10.00`; a toleranced dimension gets the fewest that show value and tolerance exactly, `1.1 ±0.1`); `trim_zeros` drops trailing zeros (`10`, `12.5`) unless a dimension sets its own `decimals` |
| `hatch_angle`, `hatch_spacing` | 45, 3 | section hatching |
| `marking` | `"-"` | text of the marking boxes when the drawing's title doesn't give `marking` |
| `leader_shoulder` | 4 | horizontal shoulder between a GD&T symbol and its leader |
| `font_family`, line widths, arrow size, `frame_height` | | styling |

## Drawing JSON

The full reference, with an example for every field, is in [docs/drawing-json.md](docs/drawing-json.md). The editor shows the same text under **Help** (<kbd>F1</kbd>).

```jsonc
{
  "step_file": "part.step",
  "projection": "third",                 // optional, overrides config
  "sheet": { "size": "A3", "orientation": "landscape" },
  "title": { "drawing_number": "", "description": "", "material": "" },
  "views": [
    {
      "name": "front",
      "direction": [0, -1, 0],            // from the part towards the viewer
      "up": [0, 0, 1],
      "scale": 1.5,
      "projected": [ { "position": "top" } ],
      "sections": [ { "label": "A", "position": "left", "through": "faces('%CYLINDER')" } ],
      "details": [ { "label": "D", "center": "edges('%CIRCLE').edges('>Z')", "radius": 10 } ],
      "dimensions": [ { "type": "linear", "from": "faces('<X')", "to": "faces('>X')" } ],
      "gdt": [], "datums": [], "datum_targets": [], "notes": [], "threads": []
    }
  ]
}
```

## Layout

Views stay where the drawing JSON puts them, so they don't jump about when the drawing changes (an annotation added, a view added or moved): base and detail views at their `location`, projected and section views at their `distance` from their parent along its projection axis. Moving a view in the editor writes these.

A view without them gets a fixed default that depends only on the views' geometry (not their annotations): a base view a slot across the sheet, a projected or section view 1.5 × `view_gap` beyond its parent's geometry (after any views already on that side), a detail view to the right of its parent, level with the part it enlarges.

The views are fitted to the sheet (projected views pushed apart along their projection axis, whole groups of views moved apart and clear of the title block, kept in the frame, details placed in free space near their circle) only when a drawing is generated (**New from STEP…**, `stepdraw auto`), or on request with `stepdraw fit drawing.json`; the places that gives are written into the JSON. Views that overlap, cover the title block or leave the frame get a warning, detail views included; a view whose geometry fits but whose annotations run off the frame gets "annotations of view … run off the drawing frame".

## Limitations

- Own STEP reader: AP203/AP214/AP242 B-rep (`ADVANCED_FACE`). Planes, cylinders, cones and spheres take part in hidden-line removal.
  Tori (e.g. fillets), B-spline surfaces (rational or not) and extruded or revolved curves are drawn with their edges and outline and hide what is behind them. Other surface types (offset surfaces, ...) are drawn by their edges only.
- Assemblies are drawn as the solids are placed in the STEP file (e.g. CadQuery's
  `cq.Compound.makeCompound` of placed parts); assembly structure and placement transforms
  are ignored.
- No balloons or parts-list table: label items with notes and list the parts in notes.
- Units: mm, m and inch length units are converted to mm.

## Test data

The parts in `examples/step/` are made by the CadQuery scripts in `examples/py/`; each writes to `examples/step/` wherever it is run from (e.g. `python examples/py/bracket.py`). The bracket set:

- `bracket.py` → `step/bracket.step`: the mounting bracket (BRK-0001), a plate with a chamfer, a rounded corner, two holes, four counterbores for M4 cap screws, and a Ø30 H7 bore with a Ø41 collar pocket underneath for the turned part.
- `bracket_assembly.py` → `step/bracket_assembly.step`: the bracket bolted to its mate (BRK-0002, made in the same script: a pocket the bracket sits in, locating bosses, M4 tapped holes and the other half of the collar pocket) with four M4 x 20 cap screws, the turned part (`turnedPart.py`, TP-0001: a T40 socket in one end, a flat on the other) sandwiched between them by its collar and free to turn in the bore, and a T40 L-key (`torx_key.py`, after the Wera 967 SL TORX HF TX 40 x 132) in its socket, as one compound of the placed parts (drawing `json/bracket_assembly.json`, BRK-0003, with sections hatched part by part and the screws and turned part left unhatched).

The silent ratchet spanner set, from `ratchet_spanner.py` (options `--af`, `--pin-d`, `--pins`, `--length`; it sizes the bore and head to suit and checks that no parts overlap). Each part is meant for a 3-axis router, one 1/8" end mill and one program from the top; the M2 holes are spot-marked and drilled by hand:

- `step/ratchet_handle.step`: the 6082 handle (`json/ratchet_handle.json`, RS-0001), with the bore pocket, lip, M2 tapped holes and hanging hole.
- `step/ratchet_core.step`: the CZ121 brass core (`json/ratchet_core.json`, RS-0002), with the nut hex and its corner reliefs, and round the outside the lands, flat wedge ramps and cord notches (basic dimensions to construction points and lines).
- `step/ratchet_lid.step`: the 6082 lid (`json/ratchet_lid.json`, RS-0003).
- `step/ratchet_assembly.step`: the parts with six dowel-pin rollers, silicone cord energisers and four M2 x 6 button head screws (`json/ratchet_assembly.json`, RS-0004: plan section through the core, cross section through two pins, detail of a pin on its ramp, parts list).

`sections.py` → `step/sections.step` is a test for section views: fifteen pieces of about 4 x 1.5 mm with awkward cuts (thin walls, text, springs, spline gears, cavities, crossing holes), drawn by `json/sections.json`.

`threaded_block.py` → `step/threaded_block.step` is an example of threads from CadQuery: through, blind and side tapped holes and a threaded stud, drawn by `json/threaded_block.json`, which has no thread entries.

`tools/make_test_step.py` writes the plain bracket without the counterbores, the shape it had before `bracket.py`.

## Development

- `src/`: `main.rs` (commands), `server.rs` (editor HTTP API), `step.rs` / `brep.rs` (STEP reader,
  B-rep), `view.rs` (views, layout), `hlr.rs` (hidden lines, section outlines), `section.rs`
  (cuts, hatching), `annot.rs` (dimensions, GD&T, notes, construction geometry), `selector.rs`,
  `config.rs` (the drawing JSON), `threads.rs` (threads named in the STEP file), `autodraw.rs`
  (`auto`).
- `python/cq_threads.py`: `Workplane.thread()` for CadQuery. It writes the face names
  `threads.rs` reads: change them together.
- `tools/editor.html` (the whole editor) and `docs/drawing-json.md` (the reference, shown by the
  editor's Help) are compiled into the binary: rebuild after changing them, and restart `serve`.
- There is no unit test suite: renderer changes are checked by re-rendering `examples/json/*.json`
  and comparing with renders from before; editor changes in headless Chrome against a scratch
  copy of the examples. The drawing-work skill (`.claude/skills/drawing-work/`) has scripts to
  render and screenshot sheets, zoom in, compare before and after, and run the CadQuery scripts.
- `tools/check_sections.py drawing.json` (run with a CadQuery Python) cuts the part with CadQuery at
  each section's plane and compares the faces with the drawn outline and hatching, solid by solid;
  `--scale` and `--x` try other scales and planes, `--png folder` saves an overlay.
- `config.json` holds the drawing defaults and `named_fits.json` the ISO 286 fits.
