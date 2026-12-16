//! Application configuration (config.json) and drawing specification types.

use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Projection {
    #[serde(alias = "3rd", alias = "third_angle")]
    Third,
    #[serde(alias = "1st", alias = "first_angle")]
    First,
}

/// How smooth (tangent) edges are drawn, e.g. where a fillet meets the face
/// it blends into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TangentEdges {
    /// Not drawn.
    None,
    /// Thin grey witness lines (default).
    Thin,
    /// Like any other visible edge.
    Visible,
}

impl<'de> Deserialize<'de> for TangentEdges {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        // "none" | "thin" | "visible", or true (visible) / false (none)
        match serde_json::Value::deserialize(d)? {
            serde_json::Value::Bool(b) => Ok(if b { TangentEdges::Visible } else { TangentEdges::None }),
            serde_json::Value::String(s) => match s.to_ascii_lowercase().as_str() {
                "none" | "off" | "hide" | "hidden" => Ok(TangentEdges::None),
                "thin" | "witness" | "grey" | "gray" => Ok(TangentEdges::Thin),
                "visible" | "on" | "show" => Ok(TangentEdges::Visible),
                o => Err(serde::de::Error::custom(format!("tangent_edges: expected \"none\", \"thin\" or \"visible\", not \"{}\"", o))),
            },
            o => Err(serde::de::Error::custom(format!("tangent_edges: expected \"none\", \"thin\" or \"visible\", not {}", o))),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Add an invisible layer of pickable faces / edges / vertices to each
    /// view (for the drawing editor; not read from config.json).
    #[serde(skip)]
    pub pick_layer: bool,
    /// Limit deviations of named fits (H7, g6, ...): named_fits.json.
    #[serde(skip)]
    pub fits: std::sync::Arc<NamedFits>,
    pub projection: Projection,
    pub font_family: String,
    /// Dimension / note text height (mm).
    pub text_height: f64,
    /// Title block label text height (mm).
    pub label_height: f64,
    pub line_visible: f64,
    pub line_hidden: f64,
    pub line_thin: f64,
    pub line_border: f64,
    pub hidden_lines: bool,
    pub centre_lines: bool,
    /// Smooth (tangent) edges, e.g. where a fillet meets a face: "thin"
    /// (default, thin grey witness lines), "none" or "visible".
    pub tangent_edges: TangentEdges,
    pub arrow_length: f64,
    pub arrow_width: f64,
    /// Distance from the geometry to the first dimension line.
    pub dim_offset: f64,
    /// Distance between stacked dimension lines.
    pub dim_spacing: f64,
    pub ext_gap: f64,
    pub ext_overshoot: f64,
    pub decimals: usize,
    pub trim_zeros: bool,
    pub angle_decimals: usize,
    /// Minimum clear space between views (mm).
    pub view_gap: f64,
    pub frame_height: f64,
    /// Length of the horizontal shoulder between a GD&T symbol and its leader.
    pub leader_shoulder: f64,
    /// Section hatching: angle (deg) and line spacing (mm).
    pub hatch_angle: f64,
    pub hatch_spacing: f64,
    /// Default text of the marking boxes (title block and top left of the
    /// frame) when the drawing's title doesn't give "marking".
    pub marking: String,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            pick_layer: false,
            fits: Default::default(),
            projection: Projection::Third,
            font_family: "osifont, 'ISOCPEUR', 'DejaVu Sans', Arial, sans-serif".into(),
            text_height: 3.5,
            label_height: 2.0,
            line_visible: 0.5,
            line_hidden: 0.25,
            line_thin: 0.25,
            line_border: 0.7,
            hidden_lines: false,
            centre_lines: true,
            tangent_edges: TangentEdges::Thin,
            arrow_length: 3.0,
            arrow_width: 1.0,
            dim_offset: 10.0,
            dim_spacing: 8.0,
            ext_gap: 1.0,
            ext_overshoot: 2.0,
            decimals: 2,
            trim_zeros: false,
            angle_decimals: 2,
            view_gap: 20.0,
            frame_height: 7.0,
            leader_shoulder: 4.0,
            hatch_angle: 45.0,
            hatch_spacing: 3.0,
            marking: "-".into(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct TitleBlock {
    pub drawing_number: String,
    pub description: String,
    pub material: String,
    pub finish: String,
    pub notes: String,
    pub revision: String,
    pub issue: String,
    /// General tolerances box (default "UNLESS STATED: X.X ±0.4  X.XX ±0.15  ANGLES ±0.5°").
    pub general_tolerances: Option<String>,
    /// Text of the marking boxes (default config.json "marking", "-").
    pub marking: Option<String>,
    pub drawn_by: String,
    pub date: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Tolerance {
    /// ±value
    Sym(f64),
    /// {"type": "symmetric" | "asymmetric" | "limits" | "basic" | "reference", ...}
    Spec(TolSpec),
    /// free text; "basic" / "reference" are recognised
    Text(String),
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct TolSpec {
    /// symmetric | asymmetric (default when plus/minus are given) | limits | basic | reference
    #[serde(rename = "type")]
    pub kind: Option<String>,
    /// symmetric: the ± value
    pub value: Option<f64>,
    /// signed deviations from the nominal (asymmetric, limits)
    pub plus: Option<f64>,
    pub minus: Option<f64>,
    /// limits given directly
    pub upper: Option<f64>,
    pub lower: Option<f64>,
}

/// A string or a list of strings.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

impl OneOrMany {
    pub fn list(&self) -> Vec<String> {
        match self {
            OneOrMany::One(s) => s.split_whitespace().map(String::from).collect(),
            OneOrMany::Many(v) => v.clone(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct DimSpec {
    /// linear | diameter | radius | angle | ordinate
    #[serde(rename = "type")]
    pub kind: String,
    pub from: Option<String>,
    pub to: Option<String>,
    /// Linear: where the dimension meets a circle / cylinder at `from` / `to`
    /// ("fromPoint" / "toPoint"): "center" (default), "max" (its far side: the
    /// largest distance) or "min" (its near side: the smallest).
    #[serde(rename = "fromPoint")]
    pub from_point: Option<String>,
    #[serde(rename = "toPoint")]
    pub to_point: Option<String>,
    /// Feature for diameter / radius.
    pub of: Option<String>,
    /// Linear (and side-on diameter / radius): arrows the other way round:
    /// outside the extension lines pointing in where they would be inside,
    /// inside pointing out where they would be outside.
    #[serde(rename = "flipArrows")]
    pub flip_arrows: bool,
    /// Where the dimension's text centre goes: [x, y] sheet mm from the
    /// view's centre (y up); set when the dimension is moved in the editor.
    pub location: Option<[f64; 2]>,
    /// Ordinate: the zero point, and the features dimensioned from it.
    pub origin: Option<OrdRef>,
    pub targets: Vec<OrdRef>,
    /// horizontal | vertical | aligned (linear); x | y (ordinate)
    pub direction: Option<String>,
    /// above | below | left | right
    pub side: Option<String>,
    pub text: Option<String>,
    pub prefix: Option<String>,
    pub suffix: Option<String>,
    pub tolerance: Option<Tolerance>,
    pub decimals: Option<usize>,
    /// Name other annotations can refer to with "dimension": "<id>".
    pub id: Option<String>,
    /// Feature control frames attached to this dimension (no "attach" needed).
    pub gdt: Vec<GdtSpec>,
    /// Notes merged onto this dimension: their text goes under the dimension text.
    pub notes: Vec<NoteSpec>,
    /// Datum feature symbol attached to this dimension (feature of size).
    pub datum: Option<String>,
    /// Lines merged under the dimension text (notes, thread callouts merged into it).
    #[serde(skip)]
    pub extra: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct GdtSpec {
    /// Geometry selector the frame's leader points to ...
    pub attach: String,
    /// ... or the id of a dimension the frame is attached to.
    pub dimension: Option<String>,
    /// straightness, flatness, circularity, cylindricity, profile_line,
    /// profile_surface, angularity, perpendicularity, parallelism, position,
    /// concentricity, symmetry, circular_runout, total_runout
    pub characteristic: String,
    pub tolerance: serde_json::Value,
    pub diameter: bool,
    /// Modifiers after the tolerance value: M (MMC), L (LMC), F (free state),
    /// P (projected zone, e.g. "P12"), T (tangent plane), U (unequal profile, e.g. "U0.2"),
    /// S (RFS), E (envelope), ST (statistical), or plain text such as CZ. A string or a list.
    pub modifier: Option<OneOrMany>,
    /// Datum references; modifiers in brackets, e.g. "A", "B(M)", "A-B", "C(L)(P)"
    pub datums: Vec<String>,
    /// All around: a circle at the leader's bend (the tolerance applies all
    /// around the profile in the view). Only for a frame on a leader.
    pub all_around: bool,
    /// Datum feature symbol attached to the frame (the frame's feature is that datum).
    pub datum: Option<String>,
    /// Name datum symbols (and merged items) can refer to with "gdt": "<id>".
    pub id: Option<String>,
    /// Merged onto the leader of the dimension, frame, note or thread with this id.
    pub merge: Option<String>,
    /// Notes merged onto this frame: their text goes above the frame on its leader.
    pub notes: Vec<NoteSpec>,
    /// With `attach`: where the frame's centre goes, sheet mm from the view's centre (y up);
    /// the leader runs from the feature to it. Without it stepdraw finds a free place.
    pub location: Option<[f64; 2]>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct DatumSpec {
    pub label: String,
    /// Geometry selector, or
    pub attach: String,
    /// the id of a dimension (datum feature of size), or
    pub dimension: Option<String>,
    /// the id of a GD&T frame the symbol is attached to.
    pub gdt: Option<String>,
    /// Where the symbol's centre goes: sheet mm from the view's centre, y up
    /// (set by the editor when it is moved); the leader runs from the feature to it.
    pub location: Option<[f64; 2]>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct DatumTargetSpec {
    /// e.g. "A1"
    pub label: String,
    /// Surface / edge / vertex the target lies on.
    pub attach: String,
    /// point | line | area
    pub kind: String,
    /// Target area size shown in the upper half, e.g. "Ø6" (also sets the drawn size).
    pub size: Option<String>,
    /// Exact target location in model coordinates (optional).
    pub point: Option<[f64; 3]>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct NoteSpec {
    pub text: String,
    pub attach: Option<String>,
    pub boxed: bool,
    /// Name other items can be merged onto with "merge": "<id>".
    pub id: Option<String>,
    /// Merged onto the leader of the dimension, frame, note or thread with this id.
    pub merge: Option<String>,
    /// Where the note's centre goes: sheet mm from the view centre, y up.
    pub location: Option<[f64; 2]>,
}

impl Default for NoteSpec {
    fn default() -> Self {
        NoteSpec { text: String::new(), attach: None, boxed: true, id: None, merge: None, location: None }
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct Annotations {
    pub dimensions: Vec<DimSpec>,
    pub gdt: Vec<GdtSpec>,
    pub datums: Vec<DatumSpec>,
    pub datum_targets: Vec<DatumTargetSpec>,
    pub notes: Vec<NoteSpec>,
    pub threads: Vec<ThreadSpec>,
    /// Centre lines and centre marks left out: the features (selectors) whose axes are deleted.
    pub hidden_axes: Vec<String>,
    /// Centre lines and centre marks added: features (arcs, part cylinders) that get none by
    /// themselves.
    pub axes: Vec<String>,
    /// Construction geometry of the view (points annotations can refer to as `cpoint('P1')`).
    #[serde(rename = "constructedGeometry")]
    pub constructed: Vec<ConstructedSpec>,
}

/// An item of a view's construction geometry: a point where two lines of
/// the view meet (extended if need be), a line between two points, or a
/// circle round a centre. Points are vertices, circle centres or other
/// construction points; lines are straight edges, flat faces seen edge-on or
/// construction lines.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct ConstructedSpec {
    /// Name annotations refer to it by: `cpoint('<name>')`, `cline(..)`, `ccircle(..)`.
    pub name: String,
    /// "point" (default), "line" or "circle"
    #[serde(rename = "type")]
    pub kind: String,
    /// point: the two items it is the intersection of: straight lines,
    /// circles or arcs (lines taken as endless, arcs as whole circles).
    pub intersect: Vec<String>,
    /// point on a circle or arc of `intersect`, which of the two places
    /// where they cross: "max" / "min" (the one further right or up / left or
    /// down, along the way the two are furthest apart), or "center" (default:
    /// midway between them). Where they only touch (a tangent) the point is
    /// there whatever this says.
    #[serde(rename = "where")]
    pub where_: Option<String>,
    /// line: its two points; circle: a point it passes through.
    pub through: Vec<String>,
    /// circle: its centre; point: placed there (a vertex, the centre of a
    /// circle, an arc or a fillet's arc, a construction point).
    pub center: Option<String>,
    /// circle: its radius (model mm), instead of a point it passes through.
    pub radius: Option<f64>,
    /// circle: its diameter (model mm), instead of a point it passes through.
    pub diameter: Option<f64>,
    /// point: a circle it is on (the circumference), instead of `intersect`;
    /// circle: a circle its centre is on, instead of `center`.
    pub on: Option<String>,
    /// with `on`: where on that circle, degrees anticlockwise from the view's
    /// +x direction (default 0).
    pub angle: Option<f64>,
    /// Not drawn (annotations can still refer to it).
    pub hidden: bool,
    /// Given directly, in model mm in the view's plane from the view's centre
    /// (x right, y up): a point's place, a circle's centre, a line's start.
    pub at: Option<[f64; 2]>,
    /// line: its end, given directly (as `at`).
    pub to: Option<[f64; 2]>,
    /// line: its length (model mm) from its start, at `angle` (degrees
    /// anticlockwise from the view's +x, default 0).
    pub length: Option<f64>,
    /// A fillet (torus) seen side on shows two arcs: use the one nearest this
    /// place (model mm in the view's plane from its centre, as `at`).
    pub near: Option<[f64; 2]>,
}

/// Line widths for the drawing (mm), over config.json.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct LineWeights {
    pub visible: Option<f64>,
    pub hidden: Option<f64>,
    pub thin: Option<f64>,
    pub border: Option<f64>,
}

/// A cosmetic thread on a hole (internal) or a shaft (external).
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct ThreadSpec {
    /// The threaded cylindrical face (or a circular edge of it).
    pub of: String,
    /// Instead of `of`: the ID of a thread named in the STEP file. Its size, pitch, length
    /// and kind are the part's and can't be given here.
    pub step: Option<String>,
    /// false: a STEP thread not drawn in this view.
    pub show: Option<bool>,
    /// Where the callout's centre goes: sheet mm from the view centre, y up.
    pub location: Option<[f64; 2]>,
    /// The STEP thread `step` is (its index in the model).
    #[serde(skip)]
    pub fixed: Option<usize>,
    /// Designation: "M6", "M10x1.25" (sets the major diameter and pitch).
    pub size: Option<String>,
    /// Major diameter (mm) when there is no metric size.
    pub major: Option<f64>,
    pub pitch: Option<f64>,
    /// Thread length from the open end (default: the whole hole / shaft).
    pub depth: Option<f64>,
    /// Also every alike hole / shaft: same diameter, length and direction.
    pub all_alike: bool,
    /// Leader note with the designation (default true).
    pub callout: Option<bool>,
    /// Callout text instead of the automatic one.
    pub text: Option<String>,
    /// "internal" or "external" (default: hole or shaft, from the face).
    pub kind: Option<String>,
    /// Name other items can be merged onto with "merge": "<id>".
    pub id: Option<String>,
    /// Callout merged onto the leader of the dimension, frame, note or thread with this id.
    pub merge: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DetailSpec {
    /// Detail letter, e.g. "D" -> "DETAIL D (2:1)".
    pub label: String,
    pub name: Option<String>,
    /// Centre of the detail: a selector (its reference point) ...
    pub center: Option<String>,
    /// ... or a model point (default: the centre of the part).
    pub point: Option<[f64; 3]>,
    /// Radius of the detail circle in model units (mm); for an ellipse the
    /// semi-axis along `angle`. Default: about an eighth of the part's size.
    #[serde(default)]
    pub radius: f64,
    /// "circle" (default) or "ellipse".
    pub shape: Option<String>,
    /// Ellipse: the other semi-axis (mm), square to `angle` (default 0.6 x radius).
    pub radius2: Option<f64>,
    /// Ellipse: angle of the `radius` axis on the sheet, degrees anticlockwise from horizontal.
    pub angle: Option<f64>,
    /// Scale of the detail view (default: twice the parent's).
    pub scale: Option<f64>,
    /// Sheet position of the detail centre (mm from bottom-left); default:
    /// nearest free space.
    pub location: Option<Vec<f64>>,
    pub hidden_lines: Option<bool>,
    /// Draw the detail circle as the boundary of the detail view (default true).
    pub border: Option<bool>,
    /// Move of the "DETAIL D (2:1)" label from its default place under the view [x, y] (sheet mm).
    pub title_offset: Option<[f64; 2]>,
    #[serde(flatten)]
    pub ann: Annotations,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SectionSpec {
    /// Section letter, e.g. "A" -> "SECTION A-A".
    pub label: String,
    pub name: Option<String>,
    /// Side of the parent view the section is looked at from (as for
    /// projected views): right | left | top | bottom | rear. The cutting plane
    /// is normal to that direction.
    pub position: String,
    /// The cutting plane passes through this feature (selector) ...
    pub through: Option<String>,
    /// ... or through this model point (default: the centre of the part).
    pub point: Option<[f64; 3]>,
    /// Hidden lines behind the cut (default false).
    pub hidden_lines: Option<bool>,
    /// Distance (sheet mm) from the parent view's origin along the projection
    /// axis; default: 1.5 x view_gap beyond the parent's geometry.
    pub distance: Option<f64>,
    pub hatch_angle: Option<f64>,
    pub hatch_spacing: Option<f64>,
    /// Solids not hatched (fasteners, shafts, pins in an assembly): any face of each, as selectors.
    #[serde(default)]
    pub unhatched: Vec<String>,
    /// Move of the "SECTION A-A" label from its default place under the view [x, y] (sheet mm).
    pub title_offset: Option<[f64; 2]>,
    /// Views projected from the section view, aligned with it (not sectioned).
    #[serde(default)]
    pub projected: Vec<ProjectedSpec>,
    #[serde(default)]
    pub details: Vec<DetailSpec>,
    #[serde(flatten)]
    pub ann: Annotations,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProjectedSpec {
    pub name: Option<String>,
    /// Move of the view's "SCALE: 2:1" label (when not at the sheet scale) from under the view [x, y] (sheet mm).
    pub title_offset: Option<[f64; 2]>,
    /// top | bottom | left | right | rear : the side the view is looked at from.
    pub position: String,
    pub hidden_lines: Option<bool>,
    /// Distance (sheet mm) from the parent view's origin along the projection
    /// axis; default: 1.5 x view_gap beyond the parent's geometry.
    pub distance: Option<f64>,
    /// Views projected from this one, aligned with it.
    #[serde(default)]
    pub projected: Vec<ProjectedSpec>,
    #[serde(default)]
    pub sections: Vec<SectionSpec>,
    #[serde(default)]
    pub details: Vec<DetailSpec>,
    #[serde(flatten)]
    pub ann: Annotations,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ViewSpec {
    pub name: String,
    /// Move of the view's "SCALE: 2:1" label (when not at the sheet scale) from under the view [x, y] (sheet mm).
    pub title_offset: Option<[f64; 2]>,
    /// View direction: vector from the part towards the viewer.
    pub direction: [f64; 3],
    /// Vector that should point up on the sheet.
    pub up: Option<[f64; 3]>,
    /// Sheet position (mm from bottom-left corner) of the view centre. The z
    /// component, if given, is ignored.
    pub location: Option<Vec<f64>>,
    #[serde(default = "one")]
    pub scale: f64,
    pub hidden_lines: Option<bool>,
    #[serde(default)]
    pub projected: Vec<ProjectedSpec>,
    #[serde(default)]
    pub sections: Vec<SectionSpec>,
    #[serde(default)]
    pub details: Vec<DetailSpec>,
    #[serde(flatten)]
    pub ann: Annotations,
}

fn one() -> f64 {
    1.0
}

/// Limit deviations of named fits (ISO 286 tolerance classes), by size range.
#[derive(Debug, Clone, Deserialize)]
pub struct NamedFits {
    pub fits: std::collections::HashMap<String, Vec<FitRange>>,
}

/// Deviations (mm) of a fit for nominal sizes over `over` up to and including `to`.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct FitRange {
    pub over: f64,
    pub to: f64,
    pub upper: f64,
    pub lower: f64,
}

/// The copy of named_fits.json built into stepdraw.
pub const BUILTIN_FITS: &str = include_str!("../named_fits.json");

impl Default for NamedFits {
    fn default() -> Self {
        serde_json::from_str(BUILTIN_FITS).expect("built-in named_fits.json")
    }
}

impl NamedFits {
    /// (upper, lower) deviations of fit `name` (case matters: H7 hole, h7 shaft) for nominal size `size`.
    pub fn lookup(&self, name: &str, size: f64) -> Option<(f64, f64)> {
        let s = size.abs();
        self.fits.get(name)?.iter().find(|r| (r.over < s || (r.over == 0.0 && s == 0.0)) && s <= r.to + 1e-9).map(|r| (r.upper, r.lower))
    }
}

/// Sheet size: "A0" .. "A4", landscape (default) or portrait.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct SheetSpec {
    pub size: String,
    pub orientation: String,
    /// false: no drawing border and no title block
    pub border: bool,
}

impl Default for SheetSpec {
    fn default() -> Self {
        SheetSpec { size: "A3".into(), orientation: "landscape".into(), border: true }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct DrawingSpec {
    pub step_file: Option<String>,
    pub projection: Option<Projection>,
    /// Sheet size and orientation (default A3 landscape).
    pub sheet: Option<SheetSpec>,
    #[serde(default, alias = "title_block")]
    pub title: TitleBlock,
    /// Line widths of this drawing (default config.json).
    pub line_weights: Option<LineWeights>,
    pub views: Vec<ViewSpec>,
}

/// A feature of an ordinate dimension: a selector; `[selector, tip, corner,
/// text]` with where its label's leader starts and bends and where the label
/// goes; or `{ "of": selector, "gap": mm }` with the gap between the feature
/// and the start of its leader (sheet mm; default config `ext_gap`).
#[derive(Debug, Clone, Default)]
pub struct OrdRef {
    pub of: String,
    pub gap: Option<f64>,
    /// Where its label's leader starts, where it bends, and the label's
    /// centre: [x, y] sheet mm from the view's centre, y up (the list form
    /// `[selector, tip, corner, text]`; any can be null).
    pub tip: Option<[f64; 2]>,
    pub corner: Option<[f64; 2]>,
    pub text: Option<[f64; 2]>,
}

impl<'de> Deserialize<'de> for OrdRef {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Sel(String),
            Obj { of: String, #[serde(default)] gap: Option<f64> },
            List(Vec<serde_json::Value>),
        }
        const MSG: &str = "an ordinate feature is a selector, [selector, tip, corner, text] (each [x, y] or null) or { \"of\": selector, \"gap\": mm }";
        let err = || serde::de::Error::custom(MSG);
        Ok(match Raw::deserialize(d).map_err(|_| err())? {
            Raw::Sel(of) => OrdRef { of, ..Default::default() },
            Raw::Obj { of, gap } => OrdRef { of, gap, ..Default::default() },
            Raw::List(v) => {
                if v.is_empty() || v.len() > 4 {
                    return Err(err());
                }
                let of = v[0].as_str().ok_or_else(err)?.to_string();
                let at = |i: usize| -> Result<Option<[f64; 2]>, D::Error> {
                    match v.get(i) {
                        None | Some(serde_json::Value::Null) => Ok(None),
                        Some(x) => serde_json::from_value::<[f64; 2]>(x.clone()).map(Some).map_err(|_| err()),
                    }
                };
                OrdRef { of, gap: None, tip: at(1)?, corner: at(2)?, text: at(3)? }
            }
        })
    }
}
