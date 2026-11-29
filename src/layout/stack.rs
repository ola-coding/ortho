//! A stack of layers on the implementation view, lined up: every top package a
//! band, one above the other in one column, as a stack is drawn.
//!
//! ELK lays the stack out first. Where an import skips a layer, ELK makes room for
//! its line beside the layer it passes, and moves that layer aside, so the bands
//! no longer stand in line. Here they are put back in line, each import between
//! two neighbouring layers runs straight down between them, and one that skips a
//! layer runs down beside the stack, on its right, or on its left where it leads
//! back up.
use super::{LabelBox, LaidOutDiagram, Point};
use crate::model::graph::NodeShape;
use crate::render::text_metrics::{Weight, measure_text};

/// Between two layers: an «import» arrow, its label beside it.
const GAP: f64 = 36.0;
/// From a band's side to the first line beside the stack, and between such lines.
const LANE: f64 = 24.0;
/// Between a line and the label beside it.
const LABEL_OFFSET: f64 = 2.0;
/// Clearance round the drawing, as ELK keeps.
const MARGIN: f64 = 12.0;
/// The size of an import's label, as the renderer writes it.
const LABEL_FONT: f64 = 9.0;
const LABEL_HEIGHT: f64 = 12.0;

/// Lines up `diagram` when every box at its top is a band, a layer of a stack.
pub fn line_up_stack(diagram: &mut LaidOutDiagram) {
    let is_member =
        |id: &str, of: &str| id.len() > of.len() + 2 && id.starts_with(of) && id[of.len()..].starts_with("::");
    let tops: Vec<usize> = (0..diagram.nodes.len())
        .filter(|&i| !diagram.nodes.iter().any(|other| is_member(&diagram.nodes[i].id, &other.id)))
        .collect();
    if tops.len() < 2 || tops.iter().any(|&i| diagram.nodes[i].shape != NodeShape::Band) {
        return;
    }
    let mut bands = tops;
    bands.sort_by(|a, b| diagram.nodes[*a].y.total_cmp(&diagram.nodes[*b].y));

    // One column, each band's members carried with it.
    let left = bands.iter().map(|&i| diagram.nodes[i].x).fold(f64::INFINITY, f64::min);
    let mut top = diagram.nodes[bands[0]].y;
    for &band in &bands {
        let (id, x, y, height) = {
            let n = &diagram.nodes[band];
            (n.id.clone(), n.x, n.y, n.height)
        };
        let (dx, dy) = (left - x, top - y);
        for node in diagram.nodes.iter_mut().filter(|n| n.id == id || is_member(&n.id, &id)) {
            node.x += dx;
            node.y += dy;
        }
        top += height + GAP;
    }

    let width = diagram.nodes[bands[0]].width;
    let (right, centre) = (left + width, left + width / 2.0);
    let level = |id: &str| bands.iter().position(|&i| diagram.nodes[i].id == id);
    let box_of = |i: usize| {
        let n = &diagram.nodes[bands[i]];
        (n.y, n.y + n.height, n.y + n.height / 2.0)
    };
    let (mut rightward, mut leftward) = (0.0, 0.0);
    let mut extent = (left, right);
    for edge in &mut diagram.edges {
        let (Some(from), Some(to)) = (level(&edge.source_id), level(&edge.target_id)) else { continue };
        let ((_, from_bottom, from_middle), (to_top, _, to_middle)) = (box_of(from), box_of(to));
        let label_width = edge
            .label_box
            .as_ref()
            .map(|b| b.width)
            .or_else(|| edge.label.as_deref().map(|l| measure_text(l, LABEL_FONT, Weight::Regular) + 4.0))
            .unwrap_or(0.0);
        // The label beside a line running down at `x` from `a` to `b`, on `side`.
        let label_at = |x: f64, a: f64, b: f64, side: f64| {
            let x = if side > 0.0 { x + LABEL_OFFSET } else { x - LABEL_OFFSET - label_width };
            LabelBox { x, y: (a + b) / 2.0 - LABEL_HEIGHT / 2.0, width: label_width, height: LABEL_HEIGHT }
        };
        let (points, label) = if to == from + 1 {
            // Straight down the middle, from one layer to the next.
            let points = vec![Point { x: centre, y: from_bottom }, Point { x: centre, y: to_top }];
            (points, label_at(centre, from_bottom, to_top, -1.0))
        } else {
            // Beside the stack: down its right, or back up its left.
            let down = to > from;
            let (side, edge_x) = if down { (1.0, right) } else { (-1.0, left) };
            let taken = if down { &mut rightward } else { &mut leftward };
            *taken += LANE;
            let lane = edge_x + side * *taken;
            let points = vec![
                Point { x: edge_x, y: from_middle },
                Point { x: lane, y: from_middle },
                Point { x: lane, y: to_middle },
                Point { x: edge_x, y: to_middle },
            ];
            (points, label_at(lane, from_middle, to_middle, side))
        };
        extent = (extent.0.min(label.x).min(points[1].x), extent.1.max(label.x + label.width).max(points[1].x));
        edge.points = points;
        edge.label_box = Some(label);
    }

    // The drawing round all of it, moved right where a line runs left of the stack.
    let shift = (MARGIN - extent.0).max(0.0);
    if shift > 0.0 {
        for node in &mut diagram.nodes {
            node.x += shift;
        }
        for edge in &mut diagram.edges {
            edge.points.iter_mut().for_each(|p| p.x += shift);
            if let Some(b) = edge.label_box.as_mut() {
                b.x += shift;
            }
        }
    }
    diagram.width = extent.1 + shift + MARGIN;
    diagram.height = top - GAP + MARGIN;
}
