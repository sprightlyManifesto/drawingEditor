# stepdraw

Rust (edition 2024, deps: serde, serde_json only) renderer of engineering drawings (SVG) from a STEP part plus a drawing JSON, with a browser editor served by the same binary.

## Layout

- `src/` — `main.rs` (CLI), `server.rs` (`stepdraw serve`, HTTP API on 127.0.0.1), `annot.rs` (dimensions, GD&T, notes, datums, construction geometry), `view.rs` (views, pick layer), `hlr.rs` (hidden lines, section cut outline), `section.rs` (plane cuts, hatching), `selector.rs` (CadQuery-style selectors), `config.rs` (serde specs of the drawing JSON), `files.rs` (where json/step/svg files live), `autodraw.rs` (`stepdraw auto`, New from STEP), `step.rs`/`brep.rs` (STEP reader, B-rep), `threads.rs` (cosmetic threads named in the STEP file).
- `python/cq_threads.py` — CadQuery extension, `Workplane.thread()` / `exportThreaded()`. Writes the `THREAD|…` face names that `threads.rs` reads; keep the two in step.
- `tools/editor.html` — the whole editor (one file, Monaco for JSON). It is compiled into the binary with `include_str!`, so **rebuild after editing it**.
- `docs/drawing-json.md` — the drawing JSON reference; also compiled in and shown by the editor's Help (F1).
- `config.json` (drawing defaults), `named_fits.json` (ISO 286 fits).
- `examples/` — a project folder: `json/` drawings, `step/` parts, `svg/` rendered output, `py/` CadQuery scripts that export to `step/` (paths are relative to the script, so run them from anywhere).

## Build and run

```
cargo build --release
./target/release/stepdraw examples/json/bracket.json        # -> examples/svg/bracket.svg
./target/release/stepdraw serve examples --port 8080          # editor at http://127.0.0.1:8080/
```

The server keeps the binary loaded: after a rebuild, restart the `serve` process to see changes (`pkill -f "stepdraw serve"`, then start it again from the folder).

## Conventions

- **Every user-visible feature updates the docs**: the field tables and examples in `docs/drawing-json.md`, and the editor section of `README.md`.
- Coordinates: the Rust 2D frame is y-up; SVG attributes negate y (and angles). Dimension / datum `location` is sheet mm from the view centre, y up. Construction `at`/`to`/`near` are model mm in the view plane from the view centre.
- Selectors: model `faces(...)`/`edges(...)`/`vertices(...)`, a STEP thread `thread('T1')`, construction `cpoint('P1')`/`cline('L1')`/`ccircle('C1')`, section outline `cut(<faces>, k)`.
- The editor writes the JSON through small helpers (`spliceSpec`, `appendSpec`, `writeSpec`) so edits stay undoable; keep using them.
- Version: `version` in `Cargo.toml`, shown in the editor's page title. Bump it when asked to "inc issue".
- Commits go straight to `main` (no PR workflow) and only when asked.

## Testing

- Drawing and part work (drawing JSONs, the CadQuery scripts, checking sheets): the `drawing-work` skill (`.claude/skills/drawing-work/`) has the loop and scripts to render and screenshot, zoom, compare before/after, and run CadQuery; `stepdraw probe` lists what selectors pick.
- No unit test suite. Check renderer changes by re-rendering `examples/json/*.json` and comparing with renders from before the change; differences should be explained.
- Check changes to sections (cuts, hatching) with `/home/r/test/.venv-cq/bin/python tools/check_sections.py examples/json/sections.json` (also `--scale 1 5`, `--x 0.8 1.4`): it compares them with CadQuery's own cut.
- Check editor changes in headless Chrome over the DevTools protocol (`google-chrome --headless=new --remote-debugging-port=...`, Node script driving `Runtime.evaluate` and `Input.dispatchMouseEvent`), against a test server on a spare port (81xx) serving a scratch copy of the files, so the examples are not modified.
