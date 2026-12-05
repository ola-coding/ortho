use super::number::{Js, hypot};
use super::text_metrics::{Weight, measure_text};
use super::theme::{Theme, radius_attrs};
use crate::layout::{
    FLOW_ARROW, FLOW_LABEL_FONT, LaidOutDiagram, LaidOutEdge, LaidOutFlow, LaidOutNode, PORT_LABEL_FONT, PORT_SIZE,
    Point, SourceMark, ViewLink,
};
use crate::model::graph::{
    BOX_HEADER_HEIGHT as HEADER_HEIGHT, COMPARTMENT_LINE_HEIGHT as LINE_HEIGHT, COMPARTMENT_PADDING,
    COMPARTMENT_TITLE_HEIGHT, EdgeKind, MARK_ROOM, NodeShape, STATE_ACTIONS, USAGE_RADIUS,
};

pub const PAD_X: f64 = 24.0;
/// The tab of a package that holds others, or lists its members, with its name in it.
pub const PACKAGE_TAB_HEIGHT: f64 = 18.0;
pub const PAD_TOP: f64 = 48.0;
/// Room below the drawing, clear of the frame's corner compartment.
const PAD_BOTTOM: f64 = 30.0;
pub const FONT: &str = "Arial, Helvetica, Liberation Sans, DejaVu Sans, sans-serif";

/// A port is a usage too, at a port's size.
const PORT_RADIUS: f64 = 2.0;

pub fn escape_xml(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '«' => escaped.push_str("&#171;"),
            '»' => escaped.push_str("&#187;"),
            c => escaped.push(c),
        }
    }
    escaped
}

/// What the frame says: the view's name in its tab, and the model file that declares
/// the view in its bottom-right corner (everything-as-code: every SVG names the file
/// that generated it).
pub struct DiagramTitle {
    /// The view's name; empty for an unnamed view.
    pub heading: String,
    /// Its view definition, as written: `GeneralView`. The tab shows it only for an unnamed view.
    pub definition: Option<String>,
    pub source: String,
}

/// The frame's inset from the page, and its corners: a view is a usage.
const FRAME_INSET: f64 = 8.0;
const FRAME_RADIUS: f64 = 10.0;
const TAB_HEIGHT: f64 = 22.0;
const TAB_RADIUS: f64 = 8.0;
const INFO_HEIGHT: f64 = 15.0;
const INFO_RADIUS: f64 = 6.0;

/// The view frame (§8.2.3.26): a rounded border, a tab in its top-left corner reading
/// «view» and the view's name, and an info compartment in its bottom-right corner
/// holding the source file. The view's definition is optional there, and stands in
/// only for a missing name.
pub fn render_frame(width: f64, height: f64, title: &DiagramTitle, t: &Theme) -> String {
    let Some(frame_fill) = t.frame_fill else {
        return String::new();
    };
    let left = FRAME_INSET;
    let top = FRAME_INSET;
    let right = width - FRAME_INSET;
    let bottom = height - FRAME_INSET;
    let name = if title.heading.is_empty() { String::new() } else { format!(" {}", title.heading) };
    let definition = match &title.definition {
        Some(definition) if title.heading.is_empty() && !definition.is_empty() => format!(" : {definition}"),
        _ => String::new(),
    };
    let tab_right = left
        + 22.0
        + measure_text("«view»", 11.0, Weight::Regular)
        + measure_text(&name, 11.0, Weight::Bold)
        + measure_text(&definition, 11.0, Weight::Regular);
    let tab_bottom = top + TAB_HEIGHT;
    let info_left = right - measure_text(&title.source, 9.0, Weight::Regular) - 16.0;
    let info_top = bottom - INFO_HEIGHT;
    format!(
        r#"
  <rect x="{left}" y="{top}" width="{frame_width}" height="{frame_height}"{radius} fill="{frame_fill}" {line} />
  <path d="M{left},{tab_bottom} L{left},{top_arc} A{fr},{fr} 0 0 1 {left_arc},{top} L{tab_right},{top} L{tab_right},{tab_arc} A{tr},{tr} 0 0 1 {tab_end},{tab_bottom} Z"
        fill="{tint}" {line} />
  <text x="{text_x}" y="{text_y}" font-size="11" fill="{text}"><tspan font-style="italic" fill="{keyword}">&#171;view&#187;</tspan><tspan font-weight="600">{name}</tspan>{definition}</text>
  <path d="M{info_left},{bottom} L{info_left},{info_arc} A{ir},{ir} 0 0 1 {info_end},{info_top} L{right},{info_top} L{right},{bottom_arc} A{fr},{fr} 0 0 1 {corner_x},{bottom} Z"
        fill="{tint}" {line} />
  <text x="{source_x}" y="{source_y}" text-anchor="end" font-size="9" fill="{provenance}">{source}</text>"#,
        left = Js(left),
        top = Js(top),
        right = Js(right),
        bottom = Js(bottom),
        frame_width = Js(right - left),
        frame_height = Js(bottom - top),
        radius = radius_attrs(FRAME_RADIUS),
        line = format!(r#"stroke="{}" stroke-width="1.25""#, t.box_stroke),
        tint = t.name_fill.unwrap_or(t.fill),
        tab_bottom = Js(tab_bottom),
        top_arc = Js(top + FRAME_RADIUS),
        fr = Js(FRAME_RADIUS),
        left_arc = Js(left + FRAME_RADIUS),
        tab_right = Js(tab_right),
        tab_arc = Js(tab_bottom - TAB_RADIUS),
        tr = Js(TAB_RADIUS),
        tab_end = Js(tab_right - TAB_RADIUS),
        text_x = Js(left + 10.0),
        text_y = Js(top + 15.0),
        text = t.text,
        keyword = t.keyword,
        name = escape_xml(&name),
        definition = escape_xml(&definition),
        info_left = Js(info_left),
        info_arc = Js(info_top + INFO_RADIUS),
        ir = Js(INFO_RADIUS),
        info_end = Js(info_left + INFO_RADIUS),
        info_top = Js(info_top),
        bottom_arc = Js(bottom - FRAME_RADIUS),
        corner_x = Js(right - FRAME_RADIUS),
        source_x = Js(right - 8.0),
        source_y = Js(bottom - 4.0),
        provenance = t.provenance_text,
        source = escape_xml(&title.source),
    )
}

/// An SVG marked with which of ortho's views it is, `data-kind="physical"` on its
/// root, so a viewer can give each kind of view one tab and show its levels there.
pub fn marked_with_kind(svg: &str, kind: &str) -> String {
    svg.replacen("<svg ", &format!("<svg data-kind=\"{kind}\" "), 1)
}

/// The SVG's `<title>`: the view, and the file it was generated from.
pub fn title_text(title: &DiagramTitle) -> String {
    let name = if title.heading.is_empty() { title.definition.as_deref().unwrap_or("") } else { &title.heading };
    format!("{name} (generated from {})", title.source)
}

fn render_node(n: &LaidOutNode, t: &Theme) -> String {
    let marks = source_marks(n.source.as_ref());
    match n.shape {
        NodeShape::Actor => render_actor_node(n, &marks, t),
        NodeShape::Package | NodeShape::Band => render_package_node(n, &marks, t),
        NodeShape::Definition | NodeShape::Usage => render_box_node(n, &marks, t),
        NodeShape::Start | NodeShape::Done => render_point_node(n, &marks, t),
    }
}

/// Where a state machine starts, a filled dot, or where it is done, a bullseye
/// (§8.2.3.18, Table 17).
fn render_point_node(n: &LaidOutNode, marks: &str, t: &Theme) -> String {
    let (cx, cy) = (Js(n.x + PAD_X + n.width / 2.0), Js(n.y + PAD_TOP + n.height / 2.0));
    let radius = n.width.min(n.height) / 2.0;
    let shape = if n.shape == NodeShape::Start {
        format!(r#"<circle cx="{cx}" cy="{cy}" r="{r}" fill="{fill}" />"#, r = Js(radius), fill = t.stroke)
    } else {
        format!(
            r#"<circle cx="{cx}" cy="{cy}" r="{outer}" fill="none" stroke="{stroke}" stroke-width="1.25" />
      <circle cx="{cx}" cy="{cy}" r="{inner}" fill="{stroke}" />"#,
            outer = Js(radius - 0.625),
            inner = Js(radius - 4.0),
            stroke = t.stroke,
        )
    };
    format!("\n    <g{marks}>{shape}</g>")
}

/// The attributes that mark a box's group with where its element is declared,
/// ` data-file="examples/coffee-machine/logical.sysml" data-line="12"`, so a viewer
/// such as the VS Code extension can open that line when the box is clicked.
pub fn source_marks(source: Option<&SourceMark>) -> String {
    source.map_or_else(String::new, |source| {
        format!(r#" data-file="{}" data-line="{}""#, escape_xml(&source.file), source.line)
    })
}

/// How wide the stroke is that catches a click on a line.
const HIT_WIDTH: f64 = 8.0;

/// An unseen stroke along `points`, as a polyline's are written, wider than the line,
/// so a click near the line lands on it. A viewer may show it on hover.
pub fn hit_stroke(points: &str, t: &Theme) -> String {
    format!(
        r#"
    <polyline class="hit" points="{points}" fill="none" stroke="{stroke}" stroke-opacity="0" stroke-width="{width}" stroke-linejoin="round" />"#,
        stroke = t.stroke,
        width = Js(HIT_WIDTH),
    )
}

/// `content` in a group marked with where `source` is declared, with an unseen
/// stroke along `points` to catch a click; as it was, without a source.
fn marked_line(content: String, source: Option<&SourceMark>, points: &str, t: &Theme) -> String {
    match source {
        Some(_) => format!(
            "\n    <g{marks}>{hit}{content}\n    </g>",
            marks = source_marks(source),
            hit = hit_stroke(points, t),
        ),
        None => content,
    }
}

fn render_actor_node(n: &LaidOutNode, marks: &str, t: &Theme) -> String {
    let cx = n.x + PAD_X + n.width / 2.0;
    let top = n.y + PAD_TOP;
    format!(
        r#"
    <g{marks} stroke="{stroke}" stroke-width="1.5" fill="none">
      <circle cx="{cx}" cy="{head}" r="8" fill="{actor_fill}" />
      <line x1="{cx}" y1="{neck}" x2="{cx}" y2="{hip}" />
      <line x1="{arm_left}" y1="{arm}" x2="{arm_right}" y2="{arm}" />
      <line x1="{cx}" y1="{hip}" x2="{leg_left}" y2="{foot}" />
      <line x1="{cx}" y1="{hip}" x2="{leg_right}" y2="{foot}" />
      <text x="{cx}" y="{label}" text-anchor="middle" stroke="none"
          font-size="11" fill="{text}">{name}</text>
    </g>"#,
        stroke = t.stroke,
        actor_fill = t.actor_fill,
        text = t.text,
        cx = Js(cx),
        head = Js(top + 9.0),
        neck = Js(top + 17.0),
        hip = Js(top + 36.0),
        arm_left = Js(cx - 13.0),
        arm = Js(top + 24.0),
        arm_right = Js(cx + 13.0),
        leg_left = Js(cx - 11.0),
        foot = Js(top + 52.0),
        leg_right = Js(cx + 11.0),
        label = Js(top + 68.0),
        name = escape_xml(&n.name),
    )
}

/// A package (§8.2.3.5): a tabbed box. One holding others carries its name in its tab,
/// above what it holds, and so does one drawn closed, listing its members below it;
/// one holding nothing drawn carries its name inside, under an empty tab.
fn render_package_node(n: &LaidOutNode, marks: &str, t: &Theme) -> String {
    let x = n.x + PAD_X;
    let y = n.y + PAD_TOP;
    let name_width = measure_text(&n.name, 11.0, Weight::Bold);
    let named_in_tab = n.has_children || !n.compartments.is_empty();
    let (tab_width, tab_height) = if named_in_tab {
        (name_width + 16.0, PACKAGE_TAB_HEIGHT)
    } else {
        ((name_width + 20.0).clamp(46.0, 90.0), 12.0)
    };
    let tint = t.name_fill.unwrap_or(t.fill);
    let mut members = Vec::new();
    render_compartments(n, x, y + tab_height, false, &mut members, t);
    let members = members.iter().map(|part| format!("\n      {part}")).collect::<String>();
    let name = if named_in_tab {
        format!(
            r#"<text x="{x}" y="{y}" font-size="11" font-weight="600" fill="{text}">{name}</text>"#,
            x = Js(x + 8.0),
            y = Js(y + 13.0),
            text = t.text,
            name = escape_xml(&n.name),
        )
    } else {
        format!(
            r#"<text x="{x}" y="{y}" text-anchor="middle"
          font-size="12" font-weight="600" fill="{text}">{name}</text>"#,
            x = Js(x + n.width / 2.0),
            y = Js(y + tab_height + (n.height - tab_height - mark_room(n)) / 2.0 + 4.0),
            text = t.text,
            name = escape_xml(&n.name),
        )
    };
    // A package has no ports, so its mark stands in the bottom-right corner, where
    // UML and Enterprise Architect put theirs, clear of its name and members.
    let mark = n.opens.as_ref().map_or_else(String::new, |opens| {
        opens_mark(n, x + n.width - 8.0 - mark_line_width(opens), y + n.height - 11.0, t)
    });
    format!(
        r#"
    <g{marks}><rect x="{x}" y="{y}" width="{tab_width}" height="{tab_height}"
          fill="{tint}" stroke="{stroke}" stroke-width="1.25" />
      <rect x="{x}" y="{body_y}" width="{width}" height="{body_height}"
          fill="{body}" stroke="{stroke}" stroke-width="1.25" />{gloss}
      {name}{members}{mark}</g>"#,
        x = Js(x),
        y = Js(y),
        tab_width = Js(tab_width),
        tab_height = Js(tab_height),
        stroke = t.box_stroke,
        body_y = Js(y + tab_height),
        width = Js(n.width),
        body_height = Js(n.height - tab_height),
        body = if named_in_tab { t.fill } else { tint },
        gloss = t.gloss_over(x, y + tab_height, n.width, n.height - tab_height, 0.0),
    )
}

/// A line across a box at `at`, between its compartments.
fn divider(n: &LaidOutNode, x: f64, at: f64, t: &Theme) -> String {
    format!(
        r#"<line x1="{x1}" y1="{at}" x2="{x2}" y2="{at}"
          stroke="{stroke}" stroke-width="1" />"#,
        x1 = Js(x),
        x2 = Js(x + n.width),
        at = Js(at),
        stroke = t.box_stroke,
    )
}

/// A box's compartments from `top` down, each its title, small and centred, over
/// its lines, and a divider above each, the first one too when `first_divided`.
/// Returns where the last one ends.
fn render_compartments(
    n: &LaidOutNode,
    x: f64,
    top: f64,
    first_divided: bool,
    parts: &mut Vec<String>,
    t: &Theme,
) -> f64 {
    let mut compartment_top = top;
    for (index, compartment) in n.compartments.iter().enumerate() {
        if index > 0 || first_divided {
            parts.push(divider(n, x, compartment_top, t));
        }
        let mut lines_top = compartment_top;
        if let Some(title) = &compartment.title {
            parts.push(format!(
                r#"<text x="{center}" y="{y}" text-anchor="middle"
          font-size="9" font-style="italic" fill="{keyword}">{title}</text>"#,
                center = Js(x + n.width / 2.0),
                y = Js(compartment_top + 11.0),
                keyword = t.keyword,
                title = escape_xml(title),
            ));
            lines_top += COMPARTMENT_TITLE_HEIGHT;
        }
        // A state's actions each begin with when it runs, `do heatWater`, a keyword.
        let keyworded = compartment.title.as_deref() == Some(STATE_ACTIONS);
        for (i, line) in compartment.lines.iter().enumerate() {
            let line = match line.split_once(' ').filter(|_| keyworded) {
                Some((keyword, rest)) => format!(
                    r#"<tspan font-style="italic" fill="{fill}">{keyword}</tspan> {rest}"#,
                    fill = t.keyword,
                    keyword = escape_xml(keyword),
                    rest = escape_xml(rest),
                ),
                None => escape_xml(line),
            };
            parts.push(format!(
                r#"<text x="{x}" y="{y}"
          font-size="11" fill="{text}">{line}</text>"#,
                x = Js(x + 8.0),
                y = Js(lines_top + 12.0 + i as f64 * LINE_HEIGHT),
                text = t.text,
            ));
        }
        compartment_top += COMPARTMENT_PADDING
            + if compartment.title.is_some() { COMPARTMENT_TITLE_HEIGHT } else { 0.0 }
            + compartment.lines.len() as f64 * LINE_HEIGHT;
    }
    compartment_top
}

/// A name compartment's tint, `height` down from the box's top, up to its outline.
fn name_band(x: f64, y: f64, width: f64, height: f64, radius: f64, fill: &str) -> String {
    let inset = 0.5;
    let r = (radius - inset).max(0.0);
    let left = x + inset;
    let right = x + width - inset;
    let top = y + inset;
    let bottom = y + height;
    let corner = |to_x: f64, to_y: f64| {
        if r > 0.0 { format!("A{r},{r} 0 0 1 {},{} ", Js(to_x), Js(to_y), r = Js(r)) } else { String::new() }
    };
    format!(
        r#"<path d="M{left},{bottom} L{left},{start} {first}L{end},{top} {second}L{right},{bottom} Z" fill="{fill}" />"#,
        left = Js(left),
        bottom = Js(bottom),
        start = Js(top + r),
        first = corner(left + r, top),
        end = Js(right - r),
        top = Js(top),
        second = corner(right, top + r),
        right = Js(right),
    )
}

/// A definition or a usage: a box with square or rounded corners, its keyword above
/// its name, compartments below and ports on its border.
fn render_box_node(n: &LaidOutNode, marks: &str, t: &Theme) -> String {
    let x = n.x + PAD_X;
    let y = n.y + PAD_TOP;
    let radius = if n.shape == NodeShape::Usage { USAGE_RADIUS } else { 0.0 };
    let mut parts: Vec<String> = Vec::new();
    let center = Js(x + n.width / 2.0);
    let name = escape_xml(&n.name);

    // The name compartment is tinted, and it is the whole box when the box holds
    // nothing else.
    let holds_more = !n.compartments.is_empty() || n.has_children;
    let body = if n.has_children { t.container_fill } else { t.fill };
    parts.push(format!(
        r#"<rect x="{x}" y="{y}" width="{width}" height="{height}"{radius}{lift}
          fill="{fill}" stroke="{stroke}" stroke-width="1.25" />"#,
        x = Js(x),
        y = Js(y),
        width = Js(n.width),
        height = Js(n.height),
        radius = radius_attrs(radius),
        lift = t.lift(),
        fill = if holds_more { body } else { t.name_fill.unwrap_or(body) },
        stroke = t.box_stroke,
    ));
    if holds_more && let Some(name_fill) = t.name_fill {
        parts.push(name_band(x, y, n.width, HEADER_HEIGHT + mark_room(n), radius, name_fill));
    }
    let gloss = t.gloss_over(x, y, n.width, n.height, radius);
    if !gloss.is_empty() {
        parts.push(gloss.trim().to_string());
    }

    // The keyword, the name and the mark's line under it are centred in the name
    // compartment.
    let room = mark_room(n);
    let header = if holds_more { HEADER_HEIGHT + room } else { n.height };
    let top = y + (header - HEADER_HEIGHT - room) / 2.0;
    let baseline = if !n.keyword.is_empty() {
        top + 26.0
    } else if room > 0.0 {
        top + 20.0
    } else {
        top + 21.0
    };
    if !n.keyword.is_empty() {
        parts.push(format!(
            r#"<text x="{center}" y="{y}" text-anchor="middle"
          font-size="9" font-style="italic" fill="{keyword}">&#171;{word}&#187;</text>"#,
            y = Js(top + 13.0),
            keyword = t.keyword,
            word = escape_xml(&n.keyword),
        ));
    }
    parts.push(format!(
        r#"<text x="{center}" y="{y}" text-anchor="middle"
          font-size="12" font-weight="600" fill="{text}">{name}</text>"#,
        y = Js(baseline),
        text = t.text,
    ));
    let mark = centred_mark(n, x + n.width / 2.0, baseline + MARK_BELOW_NAME, t);
    if !mark.is_empty() {
        parts.push(mark);
    }

    let compartment_top = render_compartments(n, x, y + HEADER_HEIGHT + room, true, &mut parts, t);
    if n.has_children {
        parts.push(divider(n, x, compartment_top, t));
    }

    for port in &n.ports {
        parts.push(format!(
            r#"<rect x="{x}" y="{y}" width="{size}" height="{size}"{radius}
          fill="{fill}" stroke="{stroke}" stroke-width="1.25" />"#,
            x = Js(x + port.x),
            y = Js(y + port.y),
            size = Js(PORT_SIZE),
            radius = radius_attrs(PORT_RADIUS),
            fill = t.port_fill,
            stroke = t.box_stroke,
        ));
    }

    format!("\n    <g{marks}>{}</g>", parts.join("\n      "))
}

/// The room a box keeps for its mark's line: under its name, or at the bottom of a
/// package holding nothing drawn, where a package holding others has room below them
/// already; none for a box without a mark.
fn mark_room(n: &LaidOutNode) -> f64 {
    let boxed = matches!(n.shape, NodeShape::Definition | NodeShape::Usage);
    if n.opens.is_some() && (boxed || !n.has_children) { MARK_ROOM } else { 0.0 }
}

/// How wide the chevron is.
const MARK_GLYPH: f64 = 5.0;
/// The gap between the name of the view and the chevron after it.
const MARK_GAP: f64 = 4.0;
/// The size of the name of the view beside the mark.
const MARK_NAME_FONT: f64 = 9.0;
/// From the baseline of a box's name to the middle of the mark's line under it.
const MARK_BELOW_NAME: f64 = 11.0;

/// How wide the line is that holds a box's mark and, when it names its view, the name.
fn mark_line_width(link: &ViewLink) -> f64 {
    MARK_GLYPH + link.name.as_ref().map_or(0.0, |name| MARK_GAP + measure_text(name, MARK_NAME_FONT, Weight::Regular))
}

/// How wide a box has to be for its mark's line, clear of both its sides.
pub fn mark_width(link: &ViewLink) -> f64 {
    mark_line_width(link) + 16.0
}

/// A box's mark centred on `centre`, its line's middle at `middle`.
fn centred_mark(n: &LaidOutNode, centre: f64, middle: f64, t: &Theme) -> String {
    let width = n.opens.as_ref().map_or(0.0, mark_line_width);
    opens_mark(n, centre - width / 2.0, middle, t)
}

/// The mark of a box with a view of its own, one level down, from `left`, its
/// middle at `middle`: the name of that view, small, for a reader on paper, where
/// the box is drawn closed, and a chevron, as a tree marks a node it can open and
/// the previews' path steps from one level to the next. Mark and name are a link to
/// that view's file, beside this one's, the way down in a browser, where the link's
/// area reaches past them so it is easy to hit; the previews read the levels from
/// it, and open one on a double-click on the box. A box that opens no view has none.
fn opens_mark(n: &LaidOutNode, left: f64, middle: f64, t: &Theme) -> String {
    let Some(opens) = &n.opens else {
        return String::new();
    };
    let (name, chevron) = match &opens.name {
        Some(name) => (
            format!(
                r#"
        <text x="{left}" y="{baseline}" font-size="{size}" font-style="italic" fill="{keyword}">{heading}</text>"#,
                left = Js(left),
                baseline = Js(middle + 3.0),
                size = Js(MARK_NAME_FONT),
                keyword = t.keyword,
                heading = escape_xml(name),
            ),
            left + measure_text(name, MARK_NAME_FONT, Weight::Regular) + MARK_GAP,
        ),
        None => (String::new(), left),
    };
    format!(
        r##"<a href="{file}"><title>Open {heading}</title>
        <rect x="{area_x}" y="{area_y}" width="{area}" height="18" fill="#000" fill-opacity="0" />{name}
        <g fill="none" stroke="{stroke}" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M{back},{top} L{tip},{middle} L{back},{bottom}" /></g></a>"##,
        file = escape_xml(&opens.file),
        heading = escape_xml(&opens.heading),
        area_x = Js(left - 4.0),
        area_y = Js(middle - 9.0),
        area = Js(mark_line_width(opens) + 8.0),
        stroke = t.box_stroke,
        back = Js(chevron + 0.5),
        tip = Js(chevron + 4.5),
        top = Js(middle - 4.0),
        bottom = Js(middle + 4.0),
        middle = Js(middle),
    )
}

/// Port labels are painted after every edge, so a line passing a port never strikes
/// through its name. ELK places them (outside the box, beside the port, on whichever
/// side avoids a neighbour); the fallback only covers a port ELK returned no label
/// position for.
fn render_port_labels(n: &LaidOutNode, t: &Theme) -> String {
    let x = n.x + PAD_X;
    let y = n.y + PAD_TOP;
    let halo = format!(
        r#"font-size="{font}" fill="{text}" paint-order="stroke" stroke="{halo}" stroke-width="2.5""#,
        font = Js(PORT_LABEL_FONT),
        text = t.text,
        halo = t.halo,
    );
    let mut labels = String::new();
    for port in &n.ports {
        let px = x + port.x;
        let py = y + port.y;
        let label = escape_xml(&port.label);
        let text = if let Some((label_x, label_y)) = port.label_at {
            format!(
                "\n    <text x=\"{}\" y=\"{}\" {halo}>{label}</text>",
                Js(px + label_x),
                Js(py + label_y + PORT_LABEL_FONT),
            )
        } else {
            let label_width = measure_text(&port.label, PORT_LABEL_FONT, Weight::Regular);
            let rightwards = port.x + PORT_SIZE + 6.0 + label_width <= n.width;
            let label_x = if rightwards { px + PORT_SIZE + 4.0 } else { px - 4.0 };
            format!(
                "\n    <text x=\"{}\" y=\"{}\"{anchor} {halo}>{label}</text>",
                Js(label_x),
                Js(py + PORT_SIZE / 2.0 + 3.0),
                anchor = if rightwards { "" } else { " text-anchor=\"end\"" },
            )
        };
        // A port opens its `port`: an unseen square over it, drawn above the lines
        // that end at it, catches the click, with its label.
        match &port.source {
            Some(source) => labels.push_str(&format!(
                r#"
    <g{marks}>
    <rect class="hit" x="{x}" y="{y}" width="{size}" height="{size}" fill="{fill}" fill-opacity="0" />{text}
    </g>"#,
                marks = source_marks(Some(source)),
                x = Js(px),
                y = Js(py),
                size = Js(PORT_SIZE),
                fill = t.box_stroke,
            )),
            None => labels.push_str(&text),
        }
    }
    labels
}

fn point_at_fraction(points: &[Point], fraction: f64) -> (f64, f64) {
    let lengths: Vec<f64> = points.windows(2).map(|p| hypot(p[1].x - p[0].x, p[1].y - p[0].y)).collect();
    let total = lengths.iter().fold(0.0, |sum, length| sum + length);
    let mut remaining = total * fraction;
    for (i, length) in lengths.iter().enumerate() {
        if remaining <= *length {
            let t = if *length == 0.0 { 0.0 } else { remaining / length };
            let (from, to) = (&points[i], &points[i + 1]);
            return (from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
        }
        remaining -= length;
    }
    let last = &points[points.len() - 1];
    (last.x, last.y)
}

fn render_edge(e: &LaidOutEdge, t: &Theme) -> String {
    if e.points.len() < 2 {
        return String::new();
    }
    let points: Vec<String> = e.points.iter().map(|p| format!("{},{}", Js(p.x + PAD_X), Js(p.y + PAD_TOP))).collect();
    let points = points.join(" ");
    // «include», «import», a dependency and a transition carry an open arrowhead; the
    // second and third are dashed (§8.2.3.3, §8.2.3.5), an «include» and a transition
    // solid (§8.2.3.25, §8.2.3.18). A branch of the function tree is owned by its
    // parent: a filled diamond at the parent's end (§8.2.3.6). A flow ends in a filled
    // arrowhead (§8.2.3.16). Every other line is plain: a connection, or a use case's line.
    let dashed = matches!(e.kind, EdgeKind::Import | EdgeKind::Dependency);
    let dash = if dashed { r#" stroke-dasharray="6 4""# } else { "" };
    let markers = if dashed || matches!(e.kind, EdgeKind::Include | EdgeKind::Transition) {
        r#" marker-end="url(#openArrow)""#
    } else if e.kind == EdgeKind::Decomposition {
        r#" marker-start="url(#diamond)""#
    } else {
        ""
    };
    let mut svg = format!(
        r#"
    <polyline points="{points}" fill="none" stroke="{stroke}" stroke-width="1.25"{dash}{markers} />"#,
        stroke = t.stroke,
    );
    if let Some(label) = &e.label {
        let read_along = matches!(e.kind, EdgeKind::Flow | EdgeKind::Transition);
        // A label ELK placed is centred in the box ELK reserved for it. Any other sits
        // just above the line's midpoint.
        let (text_x, text_y) = match &e.label_box {
            Some(b) => (b.x + b.width / 2.0 + PAD_X, b.y + b.height / 2.0 + 3.0 + PAD_TOP),
            None => {
                let (x, y) = point_at_fraction(&e.points, 0.5);
                (x + PAD_X, y + PAD_TOP - 5.0)
            }
        };
        svg.push_str(&format!(
            r#"
    <text x="{x}" y="{y}" text-anchor="middle" font-size="{size}"
          fill="{fill}" paint-order="stroke" stroke="{halo}" stroke-width="3">{label}</text>"#,
            x = Js(text_x),
            y = Js(text_y),
            // What flows is written alike on a line of its own and on a connection, and
            // what a transition waits for as large: both are what the reader follows.
            size = if read_along { FLOW_LABEL_FONT } else { 9.0 },
            fill = if read_along { t.text } else { t.edge_label },
            halo = t.halo,
            label = escape_xml(label),
        ));
    }
    if e.kind == EdgeKind::Flow {
        // Its tip on the line's end, drawn here and not as a marker, so a diagram
        // without flows is written as it was.
        let (tip, before) = (&e.points[e.points.len() - 1], &e.points[e.points.len() - 2]);
        let length = hypot(tip.x - before.x, tip.y - before.y).max(1.0);
        let way = ((tip.x - before.x) / length, (tip.y - before.y) / length);
        let at = (tip.x - way.0 * FLOW_ARROW / 2.0, tip.y - way.1 * FLOW_ARROW / 2.0);
        svg.push_str(&arrowhead(at, way, t));
    }
    for (i, flow) in e.flows.iter().enumerate() {
        let drawn = render_flow(e, i, flow, t);
        match &flow.source {
            Some(source) => svg.push_str(&format!("\n    <g{}>{drawn}\n    </g>", source_marks(Some(source)))),
            None => svg.push_str(&drawn),
        }
    }
    marked_line(svg, e.source.as_ref(), &points, t)
}

/// A filled arrowhead centred on `at`, pointing along `way`.
fn arrowhead(at: (f64, f64), way: (f64, f64), t: &Theme) -> String {
    let (half, wide) = (FLOW_ARROW / 2.0, FLOW_ARROW * 0.4);
    let corner = |along: f64, across: f64| {
        format!(
            "{},{}",
            Js(at.0 + way.0 * along - way.1 * across + PAD_X),
            Js(at.1 + way.1 * along + way.0 * across + PAD_TOP)
        )
    };
    format!(
        r#"
    <path d="M{} L{} L{} z" fill="{}" />"#,
        corner(half, 0.0),
        corner(-half, wide),
        corner(-half, -wide),
        t.stroke
    )
}

/// Where on a line the arrowhead of a label goes, and the way the line runs there.
/// The label's box is `width` by `height` around `(x, y)`: the arrowhead goes on
/// the stretch nearest to that box, of those that pass it and are long enough to
/// carry an arrowhead, or else on the nearest of any, kept off its ends.
fn nearest_on(points: &[Point], (x, y): (f64, f64), (width, height): (f64, f64)) -> ((f64, f64), (f64, f64)) {
    let mut best = ((points[0].x, points[0].y), (0.0, 1.0), f64::INFINITY);
    for pair in points.windows(2) {
        let (dx, dy) = (pair[1].x - pair[0].x, pair[1].y - pair[0].y);
        let length = hypot(dx, dy);
        if length == 0.0 {
            continue;
        }
        let margin = (FLOW_ARROW / length).min(0.5);
        let passing = ((x - pair[0].x) * dx + (y - pair[0].y) * dy) / (length * length);
        let along = passing.clamp(margin, 1.0 - margin);
        let at = (pair[0].x + dx * along, pair[0].y + dy * along);
        // A bend or a short jog is a poor place: count it as far away.
        let beside = along == passing && length >= FLOW_ARROW * 3.0;
        let outside = (((at.0 - x).abs() - width / 2.0).max(0.0), ((at.1 - y).abs() - height / 2.0).max(0.0));
        let distance = hypot(outside.0, outside.1) + if beside { 0.0 } else { 1000.0 };
        if distance < best.2 {
            best = (at, (dx / length, dy / length), distance);
        }
    }
    (best.0, best.1)
}

/// A flow on a connection (§8.2.3.16): a filled arrowhead on the line, pointing
/// the way the flow goes, beside its label. Both were placed in free space after
/// the layout, or the label is where ELK kept room for it and the arrowhead on the
/// line next to that.
fn render_flow(e: &LaidOutEdge, index: usize, flow: &LaidOutFlow, t: &Theme) -> String {
    let middle = point_at_fraction(&e.points, 0.5);
    let centre = flow.label_box.as_ref().map(|b| (b.x + b.width / 2.0, b.y + b.height / 2.0));
    let size = flow.label_box.as_ref().map_or((0.0, 0.0), |b| (b.width, b.height));
    // Placed in free space with its label, or else on the line nearest the label.
    let (mut at, way) = match flow.arrow {
        Some((at, way)) => ((at.x, at.y), (way.x, way.y)),
        None => nearest_on(&e.points, centre.unwrap_or(middle), size),
    };
    // Each stands beside its own label; with no place kept for the labels, the
    // flows of one line stand one after the other at its middle.
    if centre.is_none() {
        let shift = (index as f64 - (e.flows.len() as f64 - 1.0) / 2.0) * (FLOW_ARROW + 4.0);
        at = (at.0 + way.0 * shift, at.1 + way.1 * shift);
    }
    let wide = FLOW_ARROW * 0.4;
    let mut svg = arrowhead(at, if flow.forward { way } else { (-way.0, -way.1) }, t);
    if flow.label.is_empty() {
        return svg;
    }
    // Beside a line going up or down, the label starts or ends clear of the
    // arrowhead; above or below one going sideways, it is centred on it.
    let (x, y, anchor) = match centre {
        Some((cx, cy)) if way.0.abs() < 0.5 => {
            let right = cx >= at.0;
            let x = if right { at.0 + wide + 4.0 } else { at.0 - wide - 4.0 };
            (x, cy + 3.5, if right { "start" } else { "end" })
        }
        Some((_, cy)) => (at.0, cy + 3.5, "middle"),
        None if way.0.abs() < 0.5 => (at.0 + wide + 4.0, at.1 + 3.5, "start"),
        None => (at.0, at.1 - wide - 4.0, "middle"),
    };
    svg.push_str(&format!(
        r#"
    <text x="{x}" y="{y}" text-anchor="{anchor}" font-size="{size}"
          fill="{fill}" paint-order="stroke" stroke="{halo}" stroke-width="3">{label}</text>"#,
        x = Js(x + PAD_X),
        y = Js(y + PAD_TOP),
        size = FLOW_LABEL_FONT,
        fill = t.text,
        halo = t.halo,
        label = escape_xml(&flow.label),
    ));
    svg
}

pub fn render_svg(diagram: &LaidOutDiagram, title: &DiagramTitle, t: &Theme) -> String {
    let width = diagram.width + PAD_X * 2.0;
    let height = diagram.height + PAD_TOP + PAD_BOTTOM;

    let nodes: String = diagram.nodes.iter().map(|n| render_node(n, t)).collect();
    let edges: String = diagram.edges.iter().map(|e| render_edge(e, t)).collect();
    let port_labels: String = diagram.nodes.iter().map(|n| render_port_labels(n, t)).collect();

    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}"
     viewBox="0 0 {w} {h}" font-family="{FONT}">
  <title>{title_text}</title>
  <defs>{defs}
    <marker id="openArrow" markerWidth="12" markerHeight="12" refX="10" refY="5"
            orient="auto" markerUnits="userSpaceOnUse">
      <path d="M0,0 L10,5 L0,10" fill="none" stroke="{stroke}" stroke-width="1.25" />
    </marker>
    <marker id="diamond" markerWidth="12" markerHeight="8" refX="0" refY="4"
            orient="auto" markerUnits="userSpaceOnUse">
      <path d="M0,4 L6,0 L12,4 L6,8 z" fill="{stroke}" />
    </marker>
  </defs>
  {page}{frame}
  {nodes}
  {edges}{port_labels}
</svg>
"##,
        w = Js(width),
        h = Js(height),
        title_text = escape_xml(&title_text(title)),
        defs = t.defs,
        stroke = t.stroke,
        page = page(width, height, t),
        frame = render_frame(width, height, title, t),
        port_labels = if port_labels.is_empty() { String::new() } else { format!("\n  {port_labels}") },
    )
}

/// The page behind a diagram, when the theme has one.
pub(super) fn page(width: f64, height: f64, t: &Theme) -> String {
    match t.page {
        Some(fill) => format!(r#"<rect x="0" y="0" width="{}" height="{}" fill="{fill}" />"#, Js(width), Js(height)),
        None => String::new(),
    }
}
