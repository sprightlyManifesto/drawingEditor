---
name: drawing-work
description: Making or changing stepdraw drawings and their parts - editing a drawing JSON (views, dimensions, GD&T, notes, sections, details), writing or changing the CadQuery scripts in examples/ that make the STEP parts and assemblies, and checking the rendered sheets. Use it for any "dimension / tolerance / lay out / add a view to / update the drawing" request, and after any change to a part that has drawings.
---

# Drawing work in stepdraw

Work in a loop: change, render, look, fix. Never call a drawing done from the JSON alone:
render it, read the warnings, and look at the sheet.

Scripts (in `.claude/skills/drawing-work/scripts/`, run from `examples/`):

| script | does |
|---|---|
| `render.sh [-o dir] [json/x.json ...]` | renders (default: every `json/*.json`), prints each drawing's warnings, screenshots each sheet to a PNG (default dir `$TMPDIR/stepdraw-shots`) and prints its path: Read the PNG |
| `zoom.py svg/x.svg --view section_B` or `--at X,Y` `[--zoom 3] [-o out.png]` | close-up PNG of part of a sheet: a view (its centre) or a sheet point (mm from the bottom left, y up, as a view's `location`) |
| `compare.sh save` / `compare.sh check` | renders every drawing into a baseline folder / renders again and lists the drawings whose SVG changed (CLAUDE.md's before/after check for renderer changes) |
| `cq.sh bracket.py ...` | runs CadQuery scripts in `examples/py/` with the CadQuery venv (`$CQ_PYTHON`, default `/home/r/test/.venv-cq/bin/python`) |

And the binary itself: `../target/release/stepdraw probe json/x.json "faces('%CYLINDER').faces('>Z[1]')"`.

## Selectors

- **Probe before you write one, and again after the part changes.** `stepdraw probe <step or json> "<sel>" ...`
  lists each match: index, type and size, centre, plane normal, part number in an assembly.
  With no selector it counts faces per part and type.
- **Index groups shift.** `>Z[2]` counts groups by centre position, so any new feature (a socket,
  a flat, a chamfer) or a new part in an assembly can renumber them, and a label silently moves
  to another part. After changing a STEP file, re-probe every index selector of every drawing
  of that part (and of assemblies that contain it), then look at the sheet.
- **Steadier selectors:** `r(1.13)` / `d(30)` (radius / diameter: cylinders, spheres, fillets,
  circles), normal filters `+Z` / `-X`, type filters `%PLANE`, and the far end of a chain,
  e.g. `faces('%PLANE').faces('+Z').faces('>Z[3]')` rather than `faces('>Z[3]')`.
- Partial faces (a cylinder with a flat on it) have off-axis centres; that is fine for
  grouping but probe to be sure.

## Placing annotations

- Dimensions, datum symbols, GD&T frames and notes take `location`: the centre of the text /
  box, sheet mm from the **view centre**, y up. The leader runs from the feature to it. Placed
  items keep the room of stepdraw's own place, so moving one moves nothing else.
- Without `location`, items are placed in list order, so the first note gets the best spot:
  reorder notes to fix a crowded layout before reaching for `location`.
- A frame on an inward-facing wall (a pocket side) can't be auto-placed: give it a `location`.
- Views: base and detail `location` is sheet mm from the sheet's **bottom left** (detail: its
  centre); projected / section views take `distance` from the parent's centre. A detail's
  `scale` and `radius` decide its size; its title goes about 1.3 radii below.
- `stepdraw fit json/x.json` re-lays the views and **overwrites** their `location` / `distance`;
  use it after a scale change, then fine-tune by hand. It doesn't move annotations.
- Warnings to clear: views overlapping each other / the title block / the marking box, a view
  or detail off the frame, "annotations of view … run off the drawing frame", "could not place …".

## Tolerances and text

- `tolerance`: a number (±), `"H7"` / `"f7"` (named fits), `"basic"` (boxed TED), `"reference"`
  (brackets), or `{ "plus": 0.05, "minus": 0 }`; **`minus` is signed**: 0 / −0.05 is
  `{ "plus": 0, "minus": -0.05 }`.
- `text` with `<>` for the measured value, e.g. `"4X Ø<> THRU"`.
- Before giving fits, do the worst-case arithmetic (MMC ± position) and tell the user when
  a fit is not worst-case safe.

## Assemblies

- An assembly STEP is one compound of placed solids (`cq.Compound.makeCompound`); stepdraw
  draws it as placed and ignores assembly structure. In sections each part is hatched
  separately; `unhatched` takes a selector of any face of the parts to leave plain (screws,
  shafts, tools).
- Overall dimensions of an assembly should run to the parts, not to tools or bought-in items
  shown in use: pick the faces explicitly (`'<X[1]'` …) rather than `'<X'` / `'>X'`.
- Keep an interference check in the assembly script (pairwise `intersect().Volume()`), and
  print the numbers that matter (end play, engagement).

## CadQuery

- The scripts live in `examples/py/` and import each other (`from bracket import ...`); each
  writes `examples/step/*.step` through `STEP = Path(__file__).resolve().parent.parent / "step"`,
  so they run from any folder (`cq.sh` takes bare names). New scripts go there and do the same. Re-run the dependants after changing a part:
  `bracket.py`, `turnedPart.py`, `torx_key.py`, then `bracket_assembly.py`.
- `WP().workplane(offset=...).add(wire)` ignores the offset: build at z 0 and `.translate`.
- Unioning solids that only touch end to end can give many solids: sweep one section along a
  path (`lineTo` / `threePointArc` wire) instead. Check `len(shape.val().Solids()) == 1`
  and `isValid()`.
- A `try: fillet except: pass` hides whether the fillet happened: probe the STEP (B-spline
  or torus faces where the fillet should be) rather than assuming.
- Mating parts must not overlap: check `intersect` volume and look at where the slivers are.

- Threads belong in the part: `import cq_threads` (in `python/`), `.thread("%CYLINDER", diameter=6.8)`,
  `.exportThreaded(path)`; see `threaded_block.py`. stepdraw draws them by itself, so the JSON only
  has `{ "step": "T1", ... }` entries for looks (`callout`, `text`, `location`, `show`).
  `stepdraw probe` lists the threads of a STEP file.

## Process

- `tools/editor.html` and `docs/drawing-json.md` are compiled into the binary: `cargo build
  --release` after editing them. After any rebuild restart the editor: `pkill -f "[s]tepdraw serve"`
  in a Bash call of its own (it otherwise kills its own shell), then
  `cd examples && (nohup ../target/release/stepdraw serve . --port 8080 > /dev/null 2>&1 &)`.
- Before overwriting a drawing JSON, check its modification time: the user may have edited it in
  the editor since you last did; keep their edits.
- User-visible renderer or editor features update `docs/drawing-json.md` and the README
  (CLAUDE.md); editor changes are tested in headless Chrome against a scratch copy (port 81xx).

## Done means

1. No warnings from `render.sh` for the drawings you touched (or each remaining one explained).
2. You have looked at every touched sheet's PNG (and `zoom.py` for small features: gaps,
   chamfers, leaders landing on the right part).
3. Selectors re-probed if a STEP file changed; assembly drawings of a changed part re-checked.
4. The report says what was decided for the user (interpretations, numbers you chose, sources).
