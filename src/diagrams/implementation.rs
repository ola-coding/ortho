//! The implementation view: packages of software modules, and what they import.
use super::connector_ends::{behaviour_compartments, box_size, type_name};
use crate::model::graph::{
    Compartment, DiagramGraph, EdgeKind, GraphEdge, GraphNode, NodeShape, box_of, compartments_height, qualified_name,
};
use crate::model::packages::collect_packages;
use crate::parser::ast::{Ast, NodeId, Prop, Type};
use crate::render::svg::PACKAGE_TAB_HEIGHT;
use crate::render::text_metrics::{Weight, measure_text};
use std::collections::HashSet;

/// A module's API, as the spec's *ports* compartment (Table 10): one line per port,
/// `name : PortDef`, and `~PortDef` where the port is conjugated, the API the module
/// needs rather than the one it offers (§7.12.3). No squares on the border: that is
/// how a port is drawn where a wire lands on it, and this view draws no wires
/// between modules.
fn ports_compartment(ast: &Ast, def: NodeId) -> Vec<Compartment> {
    let ports = ast.children(def, Prop::Members).filter(|member| ast[*member].ty == Type::PortUsage);
    let lines: Vec<String> = ports
        .map(|port| {
            let name = ast.text(port, Prop::Name).unwrap_or("");
            match type_name(ast, port) {
                Some(ty) => {
                    let conjugated = if ast.flag(port, Prop::Conjugated) { "~" } else { "" };
                    format!("{name} : {conjugated}{ty}")
                }
                None => name.to_string(),
            }
        })
        .collect();
    if lines.is_empty() { Vec::new() } else { vec![Compartment { title: Some("ports".to_string()), lines }] }
}

/// A module's heading as declared (§8.2.3.6): its name, and what it specializes,
/// such as the vendor's service it is built on: `OrderTable :> DynamoDB`.
fn module_heading(ast: &Ast, def: NodeId) -> String {
    let name = ast.text(def, Prop::Name).unwrap_or("");
    let supertypes: Vec<&str> = ast
        .references_of(def, Prop::Supertypes)
        .into_iter()
        .map(|reference| {
            let named = ast.reference_target(reference).and_then(|target| ast.text(target, Prop::Name));
            named.unwrap_or_else(|| ast.reference_text(reference))
        })
        .collect();
    if supertypes.is_empty() { name.to_string() } else { format!("{name} :> {}", supertypes.join(", ")) }
}

fn module_node(ast: &Ast, def: NodeId) -> GraphNode {
    let members: Vec<NodeId> = ast.children(def, Prop::Members).collect();
    let mut compartments = behaviour_compartments(ast, &members);
    compartments.extend(ports_compartment(ast, def));
    let (shape, keyword) = box_of(ast, def);
    let name = module_heading(ast, def);
    let (width, height) = box_size(&name, &compartments, 120.0, 40.0, keyword);
    GraphNode {
        element: Some(def),
        opens: None,
        id: qualified_name(ast, def),
        shape,
        keyword: keyword.to_string(),
        name,
        compartments,
        ports: Vec::new(),
        children: None,
        width,
        height,
    }
}

/// A package this view draws: one holding something part-like, a module or a
/// deployable part, at any depth. The view is rendered with `logical.sysml`
/// alongside, because the modules name the functions they perform, and a package of
/// functions, or of requirements, is not software.
fn holds_parts(ast: &Ast, package: NodeId) -> bool {
    ast.children(package, Prop::Members).any(|member| match ast[member].ty {
        Type::PartDef | Type::PartUsage => true,
        Type::PackageDecl => holds_parts(ast, member),
        _ => false,
    })
}

/// A package box, with its sub-packages and the modules it declares drawn inside it.
/// A module is a part def. A package-level part usage is an instance, the tree of
/// deployable parts the deployment view allocates from, not a module, so it is left
/// off this view. As a layer of a stack, `layer`, a package is drawn as a band, its
/// members in a row. A package in `folded` has a view of its own, which draws what
/// it holds in full: as a band it shows its members by name; anywhere else it is
/// drawn closed.
fn package_node(ast: &Ast, package: NodeId, folded: &HashSet<NodeId>, layer: bool) -> GraphNode {
    let by_name = folded.contains(&package);
    if by_name && !layer {
        return closed_package_node(ast, package);
    }
    let mut children = Vec::new();
    for member in ast.children(package, Prop::Members) {
        match ast[member].ty {
            Type::PackageDecl if holds_parts(ast, member) && by_name => children.push(named_package_node(ast, member)),
            Type::PackageDecl if holds_parts(ast, member) => children.push(package_node(ast, member, folded, false)),
            Type::PartDef if by_name => children.push(named_module_node(ast, member)),
            Type::PartDef => children.push(module_node(ast, member)),
            _ => {}
        }
    }
    let name = ast.text(package, Prop::Name).unwrap_or("");
    GraphNode {
        element: Some(package),
        opens: None,
        id: qualified_name(ast, package),
        shape: if layer { NodeShape::Band } else { NodeShape::Package },
        keyword: String::new(),
        name: name.to_string(),
        compartments: Vec::new(),
        ports: Vec::new(),
        children: if children.is_empty() { None } else { Some(children) },
        width: 130f64.max(measure_text(name, 12.0, Weight::Bold) + 50.0),
        height: 60.0,
    }
}

/// A module by its heading alone, as a band of a layer draws it: its view draws its
/// functions and its API. A view may show a box without its compartments.
fn named_module_node(ast: &Ast, def: NodeId) -> GraphNode {
    let (shape, keyword) = box_of(ast, def);
    let name = module_heading(ast, def);
    let (width, height) = box_size(&name, &[], 90.0, 40.0, keyword);
    GraphNode {
        element: Some(def),
        opens: None,
        id: qualified_name(ast, def),
        shape,
        keyword: keyword.to_string(),
        name,
        compartments: Vec::new(),
        ports: Vec::new(),
        children: None,
        width,
        height,
    }
}

/// A package by its name alone, as a band of a layer draws one inside it.
fn named_package_node(ast: &Ast, package: NodeId) -> GraphNode {
    let name = ast.text(package, Prop::Name).unwrap_or("");
    GraphNode {
        element: Some(package),
        opens: None,
        id: qualified_name(ast, package),
        shape: NodeShape::Package,
        keyword: String::new(),
        name: name.to_string(),
        compartments: Vec::new(),
        ports: Vec::new(),
        children: None,
        width: 90f64.max(measure_text(name, 12.0, Weight::Bold) + 30.0),
        height: 50.0,
    }
}

/// A package drawn closed, since a view of its own draws what it holds one level
/// down: its name in its tab, and its modules, and any packages of them, listed by
/// name in a *members* compartment (§8.2.3.5) instead of drawn, as a closed part
/// lists its parts.
fn closed_package_node(ast: &Ast, package: NodeId) -> GraphNode {
    let lines: Vec<String> = ast
        .children(package, Prop::Members)
        .filter_map(|member| match ast[member].ty {
            Type::PartDef => Some(module_heading(ast, member)),
            Type::PackageDecl if holds_parts(ast, member) => {
                Some(format!("package {}", ast.text(member, Prop::Name).unwrap_or("")))
            }
            _ => None,
        })
        .collect();
    let compartments =
        if lines.is_empty() { Vec::new() } else { vec![Compartment { title: Some("members".to_string()), lines }] };
    let name = ast.text(package, Prop::Name).unwrap_or("");
    let mut width = 130f64.max(measure_text(name, 12.0, Weight::Bold) + 50.0);
    for compartment in &compartments {
        for line in &compartment.lines {
            width = width.max(measure_text(line, 11.0, Weight::Regular) + 16.0);
        }
    }
    let height = if compartments.is_empty() { 60.0 } else { PACKAGE_TAB_HEIGHT + compartments_height(&compartments) };
    GraphNode {
        element: Some(package),
        opens: None,
        id: qualified_name(ast, package),
        shape: NodeShape::Package,
        keyword: String::new(),
        name: name.to_string(),
        compartments,
        ports: Vec::new(),
        children: None,
        width,
        height,
    }
}

/// An import's keyword (§8.2.3.5): «import» for one element, «import»* for a
/// namespace's members, «import»** for its members' members too.
fn import_label(ast: &Ast, import: NodeId) -> &'static str {
    if ast.flag(import, Prop::Recursive) {
        "«import»**"
    } else if ast.flag(import, Prop::Wildcard) {
        "«import»*"
    } else {
        "«import»"
    }
}

/// The package an import points at: `Pkg::Element` imports from `Pkg`.
fn imported_package(ast: &Ast, import: NodeId) -> Option<NodeId> {
    let mut at = ast.target(import, Prop::Target);
    while let Some(node) = at {
        if ast[node].ty == Type::PackageDecl {
            return Some(node);
        }
        at = ast[node].parent;
    }
    None
}

/// Whether `count` packages, with these imports between them by index, stand in one
/// column as layered by their imports: each a level of its own, every level held
/// by one. A package nothing imports from and that imports nothing stands beside the
/// rest, and two that import from the same one stand side by side, so neither is a
/// stack. An import that closes a cycle is set aside, the later-declared package
/// standing lower.
fn stacked(count: usize, imports: &[(usize, usize)]) -> bool {
    if count < 2 {
        return false;
    }
    // Set aside each import that leads back up a path being followed, in declared
    // order, as ELK breaks a cycle.
    let mut kept = Vec::new();
    let mut state = vec![0u8; count];
    fn visit(at: usize, imports: &[(usize, usize)], state: &mut [u8], kept: &mut Vec<(usize, usize)>) {
        state[at] = 1;
        for &(from, to) in imports.iter().filter(|(from, _)| *from == at) {
            match state[to] {
                0 => {
                    kept.push((from, to));
                    visit(to, imports, state, kept);
                }
                2 => kept.push((from, to)),
                _ => {}
            }
        }
        state[at] = 2;
    }
    for start in 0..count {
        if state[start] == 0 {
            visit(start, imports, &mut state, &mut kept);
        }
    }
    // Each package's level: one below the lowest that imports it.
    let mut level = vec![0usize; count];
    for _ in 0..count {
        for &(from, to) in &kept {
            level[to] = level[to].max(level[from] + 1);
        }
    }
    let mut levels: Vec<usize> = level.clone();
    levels.sort_unstable();
    levels.dedup();
    levels.len() == count
}

/// The Implementation view: the exposed packages that hold software, each a box with
/// its sub-packages and modules inside, and an «import» arrow wherever one of them
/// imports from another on the view.
pub fn extract_implementation_graph(ast: &Ast, exposed: &[NodeId]) -> DiagramGraph {
    extract_folded_implementation_graph(ast, exposed, &HashSet::new())
}

/// The implementation view with the packages in `folded` drawn closed, as a view per
/// layer splits the software: each shows its modules by name alone, which its own
/// view draws in full one level down: as a band when the packages at the top of this
/// view form a stack, one above the other, and as a list otherwise. An import from or
/// to a package inside a closed one is drawn at the closed one.
pub fn extract_folded_implementation_graph(ast: &Ast, exposed: &[NodeId], folded: &HashSet<NodeId>) -> DiagramGraph {
    let drawn: Vec<NodeId> = exposed
        .iter()
        .copied()
        .filter(|element| ast[*element].ty == Type::PackageDecl && holds_parts(ast, *element))
        .collect();

    // Imports are drawn between the packages on this view; one reaching outside it,
    // such as a module's import of the function tree, or a package of requirements,
    // is not.
    let all_packages: Vec<NodeId> =
        collect_packages(ast, &drawn).into_iter().filter(|package| holds_parts(ast, *package)).collect();
    let package_ids: HashSet<String> = all_packages.iter().map(|package| qualified_name(ast, *package)).collect();
    // The box a package is drawn as: its own, or the outermost closed one it is in.
    let shown = |package: NodeId| {
        let mut outermost = package;
        let mut above = ast[package].parent;
        while let Some(at) = above {
            if folded.contains(&at) && all_packages.contains(&at) {
                outermost = at;
            }
            above = ast[at].parent;
        }
        qualified_name(ast, outermost)
    };

    // The packages at the top of the view, and which of them imports which.
    let top_of =
        |package: NodeId| std::iter::successors(Some(package), |at| ast[*at].parent).find(|at| drawn.contains(at));
    let mut stacking: Vec<(usize, usize)> = Vec::new();
    for package in &all_packages {
        for import in ast.children(*package, Prop::Imports) {
            let target = imported_package(ast, import).and_then(top_of);
            let (Some(from), Some(to)) = (top_of(*package), target) else { continue };
            let at = |p: NodeId| drawn.iter().position(|d| *d == p).unwrap();
            if from != to && !stacking.contains(&(at(from), at(to))) {
                stacking.push((at(from), at(to)));
            }
        }
    }
    let layered = stacked(drawn.len(), &stacking);
    let nodes = drawn.iter().map(|package| package_node(ast, *package, folded, layered)).collect();

    let mut edges: Vec<GraphEdge> = Vec::new();
    let mut seen = HashSet::new();
    for package in &all_packages {
        let source_id = shown(*package);
        for import in ast.children(*package, Prop::Imports) {
            let target_id = imported_package(ast, import)
                .filter(|target| package_ids.contains(&qualified_name(ast, *target)))
                .map(shown);
            let Some(target_id) = target_id else {
                continue;
            };
            if target_id != source_id && seen.insert(format!("{source_id}->{target_id}")) {
                let mut edge =
                    GraphEdge::new(format!("e{}", edges.len()), EdgeKind::Import, source_id.clone(), target_id);
                edge.label = Some(import_label(ast, import).to_string());
                edge.element = Some(import);
                edges.push(edge);
            }
        }
    }
    DiagramGraph { nodes, edges }
}
