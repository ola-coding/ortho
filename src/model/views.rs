//! Which views a model declares, and how ortho draws each.
use crate::model::graph::DiagramGraph;
use crate::parser::ast::{Ast, NodeId, Prop, Type};
use std::collections::HashMap;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// The standard view definitions ortho renders (§9.2.20).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StandardView {
    GeneralView,
    InterconnectionView,
    SequenceView,
    GridView,
}

impl StandardView {
    pub fn name(self) -> &'static str {
        match self {
            StandardView::GeneralView => "GeneralView",
            StandardView::InterconnectionView => "InterconnectionView",
            StandardView::SequenceView => "SequenceView",
            StandardView::GridView => "GridView",
        }
    }

    /// Whether a view of this definition may expose `element`.
    pub fn may_expose(self, ast: &Ast, element: NodeId) -> bool {
        let ty = ast[element].ty;
        match self {
            StandardView::GeneralView => {
                matches!(ty, Type::PackageDecl | Type::ActionDef | Type::UseCaseDef | Type::UseCaseUsage)
                    || is_sub_function(ast, element)
            }
            StandardView::InterconnectionView => ty == Type::PartUsage,
            // A scenario: an `occurrence def`, or an `action def`, which is one too.
            StandardView::SequenceView => {
                ty == Type::ActionDef
                    || (ty == Type::OtherDefinition && ast.text(element, Prop::Kind) == Some("occurrence"))
            }
            StandardView::GridView => ty == Type::PackageDecl || is_requirement(ast, element),
        }
    }

    /// What a view of this definition may expose, as its error says it.
    fn exposes(self) -> &'static str {
        match self {
            StandardView::GeneralView => "packages, action definitions, the actions in them, or use cases",
            StandardView::InterconnectionView => "parts",
            StandardView::SequenceView => "an occurrence definition",
            StandardView::GridView => "packages or requirements",
        }
    }
}

/// Whether `element` is a function inside a function tree, `action a1;` in
/// `action def A { action a { action a1; } }`: an action of its own, not a use of an
/// `action def`. A view exposing one draws its branch of the tree alone, so a tree
/// too big for a page can be split into a view for each branch.
pub fn is_sub_function(ast: &Ast, element: NodeId) -> bool {
    ast[element].ty == Type::ActionUsage && ast.text(element, Prop::Type).is_none()
}

/// Whether `element` is a requirement, `requirement <'REQ-1'> 'Brew time';`, not its definition.
pub fn is_requirement(ast: &Ast, element: NodeId) -> bool {
    ast[element].ty == Type::OtherUsage && ast.text(element, Prop::Kind) == Some("requirement")
}

/// Which of ortho's views a view is, one of its six diagrams or its table of
/// requirements, in the order a model's views are written and shown: the diagrams from
/// what is asked of the system to how it runs, then the table.
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum DiagramKind {
    UseCase,
    Logical,
    Implementation,
    Physical,
    Deployment,
    Process,
    Requirements,
}

impl DiagramKind {
    /// Its name as text.
    pub fn name(self) -> &'static str {
        match self {
            DiagramKind::Requirements => "requirements",
            DiagramKind::UseCase => "use-case",
            DiagramKind::Logical => "logical",
            DiagramKind::Implementation => "implementation",
            DiagramKind::Physical => "physical",
            DiagramKind::Deployment => "deployment",
            DiagramKind::Process => "process",
        }
    }
}

/// The standard view a view is defined by, matched by its last name, since the
/// standard library is not loaded.
pub fn standard_view(ast: &Ast, view: NodeId) -> Option<StandardView> {
    standard_view_named(ast.text(view, Prop::Definition)?)
}

fn standard_view_named(definition: &str) -> Option<StandardView> {
    match definition.rsplit("::").next()? {
        "GeneralView" => Some(StandardView::GeneralView),
        "InterconnectionView" => Some(StandardView::InterconnectionView),
        "SequenceView" => Some(StandardView::SequenceView),
        "GridView" => Some(StandardView::GridView),
        _ => None,
    }
}

/// What a view exposes and is found.
pub fn exposed_elements(ast: &Ast, view: NodeId) -> Vec<NodeId> {
    ast.children(view, Prop::Exposes).filter_map(|expose| ast.target(expose, Prop::Element)).collect()
}

/// Why ortho cannot draw a view, or nothing when it can. A model may declare any
/// view; one other than these is skipped, for this reason.
pub fn why_undrawable(ast: &Ast, view: NodeId) -> Option<String> {
    let Some(definition) = standard_view(ast, view) else {
        let written = ast.text(view, Prop::Definition).unwrap_or("");
        return Some(format!(
            "ortho renders a GeneralView, an InterconnectionView, a SequenceView or a GridView, not '{written}'."
        ));
    };
    let article = if definition == StandardView::InterconnectionView { "An" } else { "A" };
    exposed_elements(ast, view)
        .into_iter()
        .any(|element| !definition.may_expose(ast, element))
        .then(|| format!("{article} {} exposes {}.", definition.name(), definition.exposes()))
}

/// The views a file declares.
pub fn declared_views(ast: &Ast, root: NodeId) -> Vec<NodeId> {
    ast.with_all_contents(root).into_iter().skip(1).filter(|node| ast[*node].ty == Type::ViewUsage).collect()
}

/// A diagram's heading is its view's name (§7.26.5), or for a view without one its definition's.
pub fn view_heading(ast: &Ast, view: NodeId) -> &str {
    ast.text(view, Prop::Name).or_else(|| ast.text(view, Prop::Definition)).unwrap_or("")
}

/// The file a view is rendered to: its short name, or else its name, in lower case
/// with hyphens. `view 'Logical view — Coffee Machine'` is written to
/// logical-view-coffee-machine.svg, `view <logical> 'Logical view'` to logical.svg,
/// and a table of requirements to a Markdown file, requirements.md.
pub fn view_file_name(ast: &Ast, view: NodeId) -> String {
    let named = ast.text(view, Prop::ShortName).unwrap_or_else(|| view_heading(ast, view));
    let lower: String = named.nfkd().filter(|c| !is_combining_mark(*c)).collect::<String>().to_lowercase();
    let mut slug = String::new();
    for c in lower.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    let extension = if diagram_kind(ast, view) == DiagramKind::Requirements { "md" } else { "svg" };
    format!("{}.{extension}", if slug.is_empty() { "view" } else { slug })
}

/// Which of ortho's views a view of `definition` exposing `exposed` is. A GridView
/// is the table of requirements, an InterconnectionView the physical view and a
/// SequenceView the process view. A
/// GeneralView presents whatever it exposes, so its content decides: a function
/// tree, with any use cases it refines, use cases, allocations, or else packages of
/// software.
pub fn diagram_kind_of(ast: &Ast, definition: Option<StandardView>, exposed: &[NodeId]) -> DiagramKind {
    match definition {
        Some(StandardView::InterconnectionView) => return DiagramKind::Physical,
        Some(StandardView::SequenceView) => return DiagramKind::Process,
        Some(StandardView::GridView) => return DiagramKind::Requirements,
        _ => {}
    }
    if exposed.iter().any(|element| ast[*element].ty == Type::ActionDef || is_sub_function(ast, *element)) {
        return DiagramKind::Logical;
    }
    let contents: Vec<Type> =
        exposed.iter().flat_map(|element| ast.with_all_contents(*element)).map(|node| ast[node].ty).collect();
    if contents.iter().any(|ty| matches!(ty, Type::UseCaseDef | Type::UseCaseUsage)) {
        DiagramKind::UseCase
    } else if contents.contains(&Type::AllocationUsage) {
        DiagramKind::Deployment
    } else {
        DiagramKind::Implementation
    }
}

/// Which of ortho's views a view is.
pub fn diagram_kind(ast: &Ast, view: NodeId) -> DiagramKind {
    diagram_kind_of(ast, standard_view(ast, view), &exposed_elements(ast, view))
}

/// Which view a box opens, one level down. A big model is split into levels by a view
/// per level: `expose system;` draws the whole system and `expose system::drone;` the
/// drone, and a branch of a function tree or a package of software has a view of its
/// own the same way. SysML v2 defines no navigation, but views nest (§7.26.5), so the
/// model's own views say where the levels are.
pub struct Levels {
    /// The views that draw a diagram, in the order declared, each with what it exposes.
    views: Vec<(NodeId, Vec<NodeId>)>,
}

impl Levels {
    /// The levels of a model's `views`, given in the order declared. A table of
    /// requirements, which draws no box, and a view ortho does not draw open nothing.
    pub fn new(ast: &Ast, views: &[NodeId]) -> Levels {
        let views = views
            .iter()
            .filter(|view| {
                why_undrawable(ast, **view).is_none() && diagram_kind(ast, **view) != DiagramKind::Requirements
            })
            .map(|view| (*view, exposed_elements(ast, *view)))
            .collect();
        Levels { views }
    }

    /// The view each box of `graph`, the diagram `view` draws, opens, by the box's
    /// element: another view that exposes the element and stands a level below. A box
    /// drawn inside another, or below it in a tree, opens any view that exposes it, as
    /// `expose system::drone;` is below `expose system;`. A box at the top of the
    /// diagram opens a view that exposes only some of the boxes there, as the view of
    /// one package of software is below the view of all of them; a view of the same
    /// boxes stands beside it, and one of more above it. Of two views below, the one
    /// declared first opens the box.
    pub fn opened(&self, view: NodeId, graph: &DiagramGraph) -> HashMap<NodeId, NodeId> {
        let top = graph.top_elements();
        let fewer = |exposes: &[NodeId]| {
            exposes.iter().all(|element| top.contains(element)) && top.iter().any(|element| !exposes.contains(element))
        };
        let mut opened = HashMap::new();
        for element in graph.elements() {
            let below = self.views.iter().find(|(other, exposes)| {
                *other != view && exposes.contains(&element) && (!top.contains(&element) || fewer(exposes))
            });
            if let Some((below, _)) = below {
                opened.insert(element, *below);
            }
        }
        opened
    }
}
