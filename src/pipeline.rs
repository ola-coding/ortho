//! A view, from what it exposes to its SVG, or for a table of requirements its Markdown.
use crate::diagrams::deployment::extract_deployment_graph;
use crate::diagrams::implementation::extract_folded_implementation_graph;
use crate::diagrams::logical::extract_folded_logical_graph;
use crate::diagrams::physical::extract_folded_physical_graph;
use crate::diagrams::requirements::{documentation, extract_requirements, has_derivation, has_verification_case};
use crate::diagrams::sequence::extract_sequence_model;
use crate::diagrams::states::extract_folded_state_graph;
use crate::diagrams::use_case::extract_use_case_graph;
use crate::layout::elk::{Algorithm, LayoutOptions, grid_width, layout_graph};
use crate::layout::stack::line_up_stack;
use crate::layout::tree::layout_closed_tree;
use crate::layout::use_case::layout_use_cases;
use crate::layout::{SourceMark, ViewLink};
use crate::model::graph::{GraphNode, MARK_ROOM, NodeShape};
use crate::model::views::{
    DiagramKind, Levels, StandardView, declared_views, diagram_kind, exposed_elements, exposes_every_level,
    name_seen_from, standard_view, view_file_name, view_heading, why_undrawable,
};
use crate::parser::ast::{NodeId, Prop};
use crate::parser::workspace::Workspace;
use crate::render::page::{page_warning, svg_size};
use crate::render::requirements::{Specification, render_requirements_markdown, requirements_summary};
use crate::render::sequence::render_sequence_svg;
use crate::render::svg::{DiagramTitle, mark_width, marked_with_kind, render_svg};
use crate::render::theme::Theme;
use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};

pub struct RenderResult {
    /// The SVG, or for a table of requirements the Markdown.
    pub content: String,
    pub summary: String,
}

/// How a diagram is laid out: by ortho itself, for the use case and logical views,
/// whose shape is fully determined, or else by ELK.
enum Layout {
    UseCases,
    Tree,
    Elk(LayoutOptions),
}

/// Renders the diagram `view`, a view of `kind`, or why ELK could not lay it out. A
/// box with a view of its own one level down links to that view's file.
fn render_diagram(
    workspace: &Workspace,
    view: NodeId,
    kind: DiagramKind,
    title: &DiagramTitle,
    theme: &Theme,
) -> Result<RenderResult, String> {
    let ast = &workspace.ast;
    let exposed = &exposed_elements(ast, view);
    let levels = Levels::new(ast, &model_views(workspace));
    // A part, a branch of functions or a package of software with a view of its own
    // one level down is drawn closed, unless the view asks for every level.
    let folding = matches!(kind, DiagramKind::Physical | DiagramKind::Logical | DiagramKind::Implementation);
    let folded = if folding && !exposes_every_level(ast, view) { levels.closed(view) } else { HashSet::new() };
    let (mut graph, layout) = match kind {
        DiagramKind::Requirements => return Err("A table of requirements is no diagram.".to_string()),
        DiagramKind::Process => {
            let mut sequence = extract_sequence_model(ast, exposed);
            for lifeline in &mut sequence.lifelines {
                lifeline.source = source_mark(workspace, lifeline.element);
            }
            for message in &mut sequence.messages {
                message.source = source_mark(workspace, message.element);
            }
            return Ok(RenderResult {
                content: marked_with_kind(&render_sequence_svg(&sequence, title, theme), kind.name()),
                summary: format!("{} lifeline(s), {} message(s)", sequence.lifelines.len(), sequence.messages.len()),
            });
        }
        DiagramKind::UseCase => (extract_use_case_graph(ast, exposed), Layout::UseCases),
        DiagramKind::Logical if standard_view(ast, view) == Some(StandardView::StateTransitionView) => (
            extract_folded_state_graph(ast, exposed, &folded),
            Layout::Elk(LayoutOptions { rightwards: true, labelled_lines: true, ..LayoutOptions::default() }),
        ),
        DiagramKind::Logical => {
            (extract_folded_logical_graph(ast, exposed, &workspace.packages(), &folded), Layout::Tree)
        }
        DiagramKind::Implementation => (
            extract_folded_implementation_graph(ast, exposed, &folded),
            Layout::Elk(LayoutOptions { grid_leaves: true, labelled_lines: true, ..LayoutOptions::default() }),
        ),
        DiagramKind::Physical => {
            let options = LayoutOptions { landscape: true, ..LayoutOptions::default() };
            (extract_folded_physical_graph(ast, exposed, &folded), Layout::Elk(options))
        }
        DiagramKind::Deployment => (
            extract_deployment_graph(ast, exposed, &workspace.packages()),
            Layout::Elk(LayoutOptions { algorithm: Algorithm::RectPacking, ..LayoutOptions::default() }),
        ),
    };
    // A box drawn closed names the view that draws what it holds.
    // A box drawn inside a closed one, as a layer's band shows its members, opens
    // nothing: the closed box opens the level below, one level at a time.
    let inside_folded = |element: NodeId| {
        std::iter::successors(ast[element].parent, |at| ast[*at].parent).any(|at| folded.contains(&at))
    };
    let links: HashMap<NodeId, ViewLink> = levels
        .opened(view, &graph)
        .into_iter()
        .filter(|(element, _)| !inside_folded(*element))
        .map(|(element, below)| {
            let heading = view_heading(ast, below);
            let name = folded.contains(&element).then(|| name_seen_from(view_heading(ast, view), heading));
            (element, ViewLink { file: view_file_name(ast, below), heading: heading.to_string(), name })
        })
        .collect();
    make_room_for_marks(&mut graph.nodes, &links);
    if kind == DiagramKind::Implementation {
        stand_bands_equally_wide(&mut graph.nodes);
    }
    let mut laid_out = match layout {
        Layout::UseCases => layout_use_cases(&graph),
        Layout::Tree => {
            // A closed branch is set out in a row with its siblings, as a branch is.
            let closed: HashSet<String> = graph
                .nodes
                .iter()
                .filter(|n| n.element.is_some_and(|e| folded.contains(&e)))
                .map(|n| n.id.clone())
                .collect();
            layout_closed_tree(&graph, &closed)
        }
        Layout::Elk(options) => layout_graph(&graph, options)?,
    };
    if kind == DiagramKind::Implementation {
        line_up_stack(&mut laid_out);
    }
    for node in &mut laid_out.nodes {
        node.source = source_mark(workspace, node.element);
        for port in &mut node.ports {
            port.source = source_mark(workspace, port.element);
        }
    }
    for edge in &mut laid_out.edges {
        edge.source = source_mark(workspace, edge.element);
        for flow in &mut edge.flows {
            flow.source = source_mark(workspace, flow.element);
        }
    }
    Ok(RenderResult {
        content: marked_with_kind(&render_svg(&laid_out, title, theme), kind.name()),
        summary: format!("{} node(s), {} edge(s)", laid_out.nodes.len(), graph.edges.len()),
    })
}

/// Every view the model declares, in the order declared: file by file, as the files were given.
fn model_views(workspace: &Workspace) -> Vec<NodeId> {
    workspace.documents.iter().flat_map(|document| declared_views(&workspace.ast, document.root)).collect()
}

/// Each box that opens a view gets it, and room under its name for its mark and the
/// name of the view: across, and down where it holds nothing else. A box holding
/// others has the layout leave the room above them.
fn make_room_for_marks(nodes: &mut [GraphNode], links: &HashMap<NodeId, ViewLink>) {
    for node in nodes {
        node.opens = node.element.and_then(|element| links.get(&element)).cloned();
        if let Some(link) = &node.opens {
            node.width = node.width.max(mark_width(link));
        }
        match node.children.as_deref_mut() {
            Some(children) if !children.is_empty() => make_room_for_marks(children, links),
            _ if node.opens.is_some() => node.height += MARK_ROOM,
            _ => {}
        }
    }
}

/// The layers of a stack, each a band of what it holds by name, stand equally wide,
/// as a stack is drawn, each band's contents centred in it.
fn stand_bands_equally_wide(nodes: &mut [GraphNode]) {
    let band = |node: &GraphNode| node.shape == NodeShape::Band;
    let widest = nodes.iter().filter(|node| band(node)).map(grid_width).fold(0.0, f64::max);
    for node in nodes.iter_mut().filter(|node| band(node)) {
        node.width = node.width.max(widest);
    }
}

/// Where an element a box stands for is declared, the file named from the working
/// folder as the diagram's title names it.
fn source_mark(workspace: &Workspace, element: Option<NodeId>) -> Option<SourceMark> {
    let (file, line) = workspace.declared_at(element?)?;
    Some(SourceMark { file: relative_to_working_folder(file), line })
}

/// Renders a view as the diagram its kind calls for, of what it exposes, or as a
/// table of requirements whose links lead from the folder `out` it is written to.
pub fn render_view(
    workspace: &Workspace,
    view: NodeId,
    title: &DiagramTitle,
    theme: &Theme,
    out: &str,
) -> Result<RenderResult, String> {
    let ast = &workspace.ast;
    match diagram_kind(ast, view) {
        DiagramKind::Requirements => Ok(render_requirements(workspace, view, out)),
        kind => render_diagram(workspace, view, kind, title, theme),
    }
}

/// A GridView of requirements as Markdown, written to the folder `out`, each
/// element that satisfies a requirement linked to its line in the model.
fn render_requirements(workspace: &Workspace, view: NodeId, out: &str) -> RenderResult {
    let ast = &workspace.ast;
    let roots: Vec<NodeId> = workspace.documents.iter().map(|document| document.root).collect();
    let rows = extract_requirements(ast, &roots, &exposed_elements(ast, view));
    let link = |element: NodeId| {
        let (file, line) = workspace.declared_at(element)?;
        Some(format!("{}#L{line}", link_path(file, out)))
    };
    let file = workspace.declared_at(view).map_or("", |(file, _)| file);
    let name = file.rsplit(['/', '\\']).next().unwrap_or(file);
    let specification = Specification {
        heading: view_heading(ast, view),
        source: (name, link_path(file, out)),
        introduction: documentation(ast, view),
        verification: has_verification_case(ast, &roots),
        derivation: has_derivation(ast, &roots),
    };
    RenderResult {
        content: render_requirements_markdown(&specification, &rows, &link),
        summary: requirements_summary(&rows, specification.verification),
    }
}

/// A file as a Markdown link in the folder `out` leads to it, a space or a bracket
/// in its name escaped: `../my%20model.sysml`.
fn link_path(file: &str, out: &str) -> String {
    relative_path(file, out).replace(' ', "%20").replace('(', "%28").replace(')', "%29")
}

/// A view rendered to the file named after it.
pub struct RenderedView {
    pub view: NodeId,
    /// The file it is written to, named after the view.
    pub file: String,
    pub result: RenderResult,
    /// Why it is unreadable on landscape A4, when it is.
    pub warning: Option<String>,
}

/// A view ortho does not draw, and why.
pub struct SkippedView {
    pub view: NodeId,
    pub reason: String,
}

pub struct ModelRendering {
    pub rendered: Vec<RenderedView>,
    pub skipped: Vec<SkippedView>,
}

/// Renders every view a model declares, in the order of their kinds, each to a file named after it, headed by its
/// name and naming the file that declares it, relative to the working folder. A view
/// ortho does not draw is passed over with the reason; two views that would be written
/// to the same file are an error. A table of requirements links to the model from
/// the folder `out` it is written to.
pub fn render_views(workspace: &Workspace, theme: &Theme, out: &str) -> Result<ModelRendering, String> {
    let ast = &workspace.ast;
    let mut skipped = Vec::new();
    let mut by_file: Vec<(String, NodeId, &str)> = Vec::new();
    for document in &workspace.documents {
        for view in declared_views(ast, document.root) {
            let file = view_file_name(ast, view);
            if let Some(reason) = why_undrawable(ast, view) {
                skipped.push(SkippedView { view, reason });
            } else if let Some((_, other, _)) = by_file.iter().find(|(taken, _, _)| *taken == file) {
                return Err(format!(
                    "'{}' and '{}' would both be written to {file}; give one a short name, view <name> '...'.",
                    view_heading(ast, *other),
                    view_heading(ast, view)
                ));
            } else {
                by_file.push((file, view, &document.path));
            }
        }
    }
    // Written, and so listed and shown, use case view first and process view last,
    // whatever the files are called; views of one kind keep their files' order.
    by_file.sort_by_key(|(_, view, _)| diagram_kind(ast, *view));
    let mut rendered = Vec::with_capacity(by_file.len());
    for (file, view, path) in by_file {
        let title = DiagramTitle {
            heading: ast.text(view, Prop::Name).unwrap_or("").to_string(),
            definition: ast.text(view, Prop::Definition).map(String::from),
            source: relative_to_working_folder(path),
        };
        let result = render_view(workspace, view, &title, theme, out)?;
        let warning = (diagram_kind(ast, view) != DiagramKind::Requirements)
            .then(|| {
                let (width, height) = svg_size(&result.content);
                page_warning(view_heading(ast, view), width, height)
            })
            .flatten();
        rendered.push(RenderedView { view, file, result, warning });
    }
    Ok(ModelRendering { rendered, skipped })
}

/// A path as seen from the working folder, with forward slashes on every system, as
/// Node's `path.relative` gives it: `examples/coffee-machine/logical.sysml`, or
/// `../other/model.sysml` for one outside it.
pub fn relative_to_working_folder(path: &str) -> String {
    relative_path(path, ".")
}

/// A path as seen from the folder `from`, both relative to the working folder unless
/// absolute, with forward slashes on every system. A path that leaves the folder only
/// because one of the two is reached through a link, as macOS's `/var` is
/// `/private/var`, is compared by the folders' real paths instead.
pub fn relative_path(path: &str, from: &str) -> String {
    let (Ok(path), Ok(working)) = (std::path::absolute(path), std::path::absolute(from)) else {
        return path.replace('\\', "/");
    };
    let named = relative_parts(&path, &working);
    if !named.starts_with("..") {
        return named;
    }
    let real = relative_parts(&real_path(&path), &real_path(&working));
    let climbs = |relative: &str| relative.split('/').take_while(|part| *part == "..").count();
    // Kept as named when the real paths are on different drives, given whole.
    if !Path::new(&real).is_absolute() && climbs(&real) < climbs(&named) { real } else { named }
}

/// A path with the links in its folders followed, as far as they exist; the file
/// itself, and the parts not made yet, kept as named.
fn real_path(path: &Path) -> PathBuf {
    let path: PathBuf = normal(path).iter().collect();
    let mut folder = path.parent();
    while let Some(existing) = folder {
        if let Ok(real) = existing.canonicalize() {
            return real.join(path.strip_prefix(existing).unwrap_or(&path));
        }
        folder = existing.parent();
    }
    path
}

/// `path` as seen from the folder `working`, both absolute.
fn relative_parts(path: &Path, working: &Path) -> String {
    let (path, working) = (normal(path), normal(working));
    // A file on another drive has no relative path; Node gives it whole.
    if path.first() != working.first() {
        return path.iter().collect::<PathBuf>().to_string_lossy().replace('\\', "/");
    }
    let shared = path.iter().zip(&working).take_while(|(a, b)| a == b).count();
    let mut parts: Vec<String> = vec!["..".to_string(); working.len() - shared];
    parts.extend(path[shared..].iter().map(|part| part.as_os_str().to_string_lossy().into_owned()));
    parts.join("/")
}

/// A path's parts without `.`, and with each `..` taking the part before it away.
fn normal(path: &Path) -> Vec<Component<'_>> {
    let mut parts: Vec<Component> = Vec::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir if matches!(parts.last(), Some(Component::Normal(_))) => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    parts
}
