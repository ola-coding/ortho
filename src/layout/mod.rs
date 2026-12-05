pub mod elk;
pub mod flow_labels;
pub mod stack;
pub mod tree;
pub mod use_case;

use crate::model::graph::{Compartment, EdgeKind, NodeShape};
use crate::parser::ast::NodeId;

pub const PORT_SIZE: f64 = 10.0;
/// Port labels' font size.
pub const PORT_LABEL_FONT: f64 = 9.0;
/// What flows along a line: a little larger than a line's own label, since it is
/// what the reader follows through the product.
pub const FLOW_LABEL_FONT: f64 = 10.0;
/// How long a flow's arrowhead is.
pub const FLOW_ARROW: f64 = 10.0;

pub struct LaidOutPort {
    pub id: String,
    pub label: String,
    pub x: f64,
    pub y: f64,
    /// Top-left of the label's box, relative to the port, as ELK placed it.
    pub label_at: Option<(f64, f64)>,
    /// The `port` it stands for, from its graph port, and where that is declared.
    pub element: Option<NodeId>,
    pub source: Option<SourceMark>,
}

pub struct LaidOutNode {
    pub id: String,
    pub shape: NodeShape,
    pub keyword: String,
    pub name: String,
    pub compartments: Vec<Compartment>,
    pub ports: Vec<LaidOutPort>,
    pub has_children: bool,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// The element the box stands for, from its graph node.
    pub element: Option<NodeId>,
    /// Where that element is declared, written into the SVG so a viewer can open it.
    pub source: Option<SourceMark>,
    /// The view one level down the box opens, when it has one, from its graph node.
    pub opens: Option<ViewLink>,
}

pub use crate::model::graph::ViewLink;

/// A file and a line, 1-based, as ortho reports a problem at.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SourceMark {
    pub file: String,
    pub line: usize,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// The box ELK reserved for an edge's label, in root coordinates.
pub struct LabelBox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

pub struct LaidOutEdge {
    pub id: String,
    pub kind: EdgeKind,
    pub source_id: String,
    pub target_id: String,
    pub label: Option<String>,
    pub points: Vec<Point>,
    pub label_box: Option<LabelBox>,
    /// The flows drawn on the line, each with where its label goes.
    pub flows: Vec<LaidOutFlow>,
    /// What draws the line, from its graph edge, and where that is declared.
    pub element: Option<NodeId>,
    pub source: Option<SourceMark>,
}

/// A flow on a connection's line: an arrowhead on the line, beside its label.
pub struct LaidOutFlow {
    pub label: String,
    /// Whether it runs the way the line's points do.
    pub forward: bool,
    /// The box kept for the label, by ELK or in free space after it; without one
    /// it sits at the line's middle.
    pub label_box: Option<LabelBox>,
    /// The arrowhead's centre on the line and the way the line's points run there,
    /// when it was placed with the label in free space.
    pub arrow: Option<(Point, Point)>,
    /// The `flow` it stands for, from its graph flow, and where that is declared.
    pub element: Option<NodeId>,
    pub source: Option<SourceMark>,
}

pub struct LaidOutDiagram {
    pub width: f64,
    pub height: f64,
    pub nodes: Vec<LaidOutNode>,
    pub edges: Vec<LaidOutEdge>,
}
