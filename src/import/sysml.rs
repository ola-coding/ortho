//! From what a ReqIF file holds to SysML v2 text. Each specification is a package
//! of requirements and each heading a package in it; each requirement has its ID as
//! its short name, its title, where the tool gives one, as its name, and its text as
//! its `doc`; derivations and refinements join them; and each test case that verifies
//! them, or each method planned for them, is a verification case. What SysML v2 has
//! no place for is left out, and said.
use super::reqif::{Hierarchy, Object, ReqIf, Value, one_line};
use crate::model::library::LIBRARY;
use crate::parser::{quoted_name, written_name};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write;

/// What the import writes, and what it left out.
pub struct Model {
    /// `requirements.sysml`.
    pub requirements: String,
    /// `verification.sysml`, when a test case or a planned method gives it a case.
    pub verification: Option<String>,
    pub report: Report,
}

/// The model from a ReqIF file, `source` naming the file in the comment that heads
/// each file written.
pub fn model(reqif: &ReqIf, source: &str) -> Model {
    let mut importer = Importer::new(reqif);
    let base = if reqif.title.is_empty() { stem(source) } else { reqif.title.clone() };
    let mut top = Names::default();
    let mut packages = Vec::new();
    for specification in &reqif.specifications {
        let title = specification.long_name.as_deref().map(one_line).filter(|name| !name.is_empty());
        let title = title.or_else(|| specification.line("ReqIF.Name")).unwrap_or_else(|| base.clone());
        let name = importer.top_name(&mut top, &title);
        let mut section = Section { name: name.clone(), doc: Vec::new(), items: Vec::new() };
        if let Some(description) = specification.line("ReqIF.Description") {
            section.doc.push(description);
        }
        importer.package = packages.len();
        let mut names = Names::inside(&name);
        let nodes = specification.children.iter().collect();
        importer.section_items(nodes, &written_name(&name), &mut names, &mut section.items);
        if !section.items.is_empty() {
            packages.push(section);
        } else {
            importer.tally.empty_specifications.push(title);
        }
    }
    // Items no specification lists, such as those DOORS exports through another tool.
    let listed: HashSet<&str> = reqif.specifications.iter().flat_map(|spec| all_objects(&spec.children)).collect();
    let strays: Vec<&Object> =
        reqif.objects.iter().filter(|object| !listed.contains(object.identifier.as_str())).collect();
    if !strays.is_empty() {
        let name = importer.top_name(&mut top, &base);
        let mut section = Section { name: name.clone(), doc: Vec::new(), items: Vec::new() };
        importer.package = packages.len();
        let mut names = Names::inside(&name);
        for object in strays {
            match importer.kind_of(object) {
                Kind::Requirement(object) => {
                    let mut lifted = Vec::new();
                    let requirement =
                        importer.requirement(None, object, &written_name(&name), "::", &mut names, &mut lifted);
                    section.items.push(Item::Requirement(requirement));
                }
                Kind::Heading(..) => importer.tally.headings_outside += 1,
                Kind::Skip(skip) | Kind::Lift(skip) => importer.note(object, skip),
            }
        }
        if !section.items.is_empty() {
            packages.push(section);
        }
    }

    let links = importer.links();
    let verification_name = importer.top_name(&mut top, &format!("{base} verification"));
    let verification = importer.verification(&verification_name, &links.verified, source);
    importer.attributes_left_out();
    let requirements = write_requirements(&packages, &links, &importer, source);
    Model { requirements, verification, report: importer.report() }
}

/// A package of requirements: a specification, or a heading in one.
struct Section {
    name: String,
    doc: Vec<String>,
    items: Vec<Item>,
}

enum Item {
    Section(Section),
    Requirement(Requirement),
}

struct Requirement {
    id: String,
    name: Option<String>,
    doc: Vec<String>,
    status: Option<&'static str>,
    children: Vec<Requirement>,
}

/// What an item is written as.
enum Kind<'r> {
    Requirement(&'r Object),
    /// A heading, with its title.
    Heading(&'r Object, String),
    /// Left out, with everything below it.
    Skip(Skip),
    /// Left out, what is below it taking its place.
    Lift(Skip),
}

/// Why an item is left out.
#[derive(Clone, Copy)]
enum Skip {
    TableCell,
    Missing,
    Twice,
    Deleted,
    Rejected,
    Empty,
    /// A test case, written in the verification instead.
    TestCase,
}

/// The names already given beside each other, which must differ: SysML v2 tells
/// the members of a package or a requirement apart by name and short name.
#[derive(Default)]
struct Names(HashSet<String>);

impl Names {
    /// The names for the members of a package at the top, which are kept from its own
    /// name and its view's: a member of that name would hide the package from what in
    /// it names the package, such as its view.
    fn inside(package: &str) -> Self {
        let mut names = Names::default();
        names.claim(package);
        names.claim(&view_name(package));
        names
    }

    fn free(&self, name: &str) -> bool {
        !self.0.contains(name)
    }

    fn claim(&mut self, name: &str) {
        self.0.insert(name.to_string());
    }

    /// The name, or the name with (2), (3)… after it when one beside it has it.
    fn distinct(&mut self, name: &str) -> String {
        let mut distinct = name.to_string();
        let mut count = 1;
        while !self.free(&distinct) {
            count += 1;
            distinct = format!("{name} ({count})");
        }
        self.claim(&distinct);
        distinct
    }
}

/// The links written: derivations by original, refinements, and what each test case
/// verifies.
#[derive(Default)]
struct Links {
    /// Each original requirement with those derived from it, in the package of the
    /// original.
    derivations: Vec<(usize, String, Vec<String>)>,
    /// Each refining requirement and the one it refines, in the package of the first.
    refinements: Vec<(usize, String, String)>,
    /// Each test case's identifier with the requirements it verifies.
    verified: Vec<(String, Vec<String>)>,
}

struct Importer<'r> {
    reqif: &'r ReqIf,
    objects: HashMap<&'r str, &'r Object>,
    /// The specification each item is first listed in, for the prefix DOORS puts
    /// before an item's number.
    specification_of: HashMap<&'r str, usize>,
    /// The items that are test cases: each that verifies an item in the file.
    cases: HashSet<&'r str>,
    /// The items written, so each is written once.
    written: HashSet<&'r str>,
    /// Each requirement written, the qualified name that reaches it, and the package
    /// it is written in.
    paths: HashMap<&'r str, (String, usize)>,
    /// Each requirement's ID, as written.
    ids: HashMap<&'r str, String>,
    /// The methods each requirement plans for its verification, in the order written.
    planned: Vec<(&'r str, Vec<&'static str>)>,
    /// The package being written.
    package: usize,
    /// The packages that need `ModelingMetadata`.
    metadata: BTreeSet<usize>,
    tally: Tally,
}

impl<'r> Importer<'r> {
    fn new(reqif: &'r ReqIf) -> Self {
        let mut objects = HashMap::new();
        let mut tally = Tally::default();
        for object in &reqif.objects {
            if objects.insert(object.identifier.as_str(), object).is_some() {
                tally.same_identifier += 1;
            }
        }
        let mut specification_of = HashMap::new();
        for (index, specification) in reqif.specifications.iter().enumerate() {
            for object in all_objects(&specification.children) {
                specification_of.entry(object).or_insert(index);
            }
        }
        let mut cases = HashSet::new();
        for relation in &reqif.relations {
            if let Link::Verify { case_is_source } = link_kind(relation.type_name.as_deref()) {
                let (case, requirement) = ends(relation, case_is_source);
                if case != requirement && objects.contains_key(case) && objects.contains_key(requirement) {
                    cases.insert(case);
                }
            }
        }
        Importer {
            reqif,
            objects,
            specification_of,
            cases,
            written: HashSet::new(),
            paths: HashMap::new(),
            ids: HashMap::new(),
            planned: Vec::new(),
            package: 0,
            metadata: BTreeSet::new(),
            tally,
        }
    }

    /// The name of a package at the top: distinct from the others, and from the
    /// standard library's, which it would hide.
    fn top_name(&mut self, top: &mut Names, title: &str) -> String {
        let mut name = title.to_string();
        if LIBRARY.iter().any(|package| package.name == name) {
            name = format!("{title} specification");
            self.tally.library_names.push((title.to_string(), name.clone()));
        }
        let distinct = top.distinct(&name);
        if distinct != name {
            *self.tally.shared_names.entry(name).or_default() += 1;
        }
        distinct
    }

    /// What the item at this place in a specification is written as.
    fn kind(&self, node: &Hierarchy) -> Kind<'r> {
        if node.table_internal {
            return Kind::Skip(Skip::TableCell);
        }
        let Some(object) = self.objects.get(node.object.as_str()) else {
            return Kind::Lift(Skip::Missing);
        };
        if self.written.contains(node.object.as_str()) {
            return Kind::Lift(Skip::Twice);
        }
        self.kind_of(object)
    }

    fn kind_of(&self, object: &'r Object) -> Kind<'r> {
        if object.line("ReqIF.ForeignDeleted").is_some_and(|deleted| deleted.eq_ignore_ascii_case("true")) {
            return Kind::Skip(Skip::Deleted);
        }
        if matches!(status(object), Status::Reject) {
            return Kind::Skip(Skip::Rejected);
        }
        if self.cases.contains(object.identifier.as_str()) {
            return Kind::Lift(Skip::TestCase);
        }
        let text = text(object);
        let heading = heading(object);
        let typed_heading = object.type_name.as_deref().is_some_and(|name| name.trim().eq_ignore_ascii_case("heading"));
        match heading {
            Some(title) if typed_heading || text.is_empty() => Kind::Heading(object, title),
            _ if typed_heading || text.is_empty() => Kind::Lift(Skip::Empty),
            _ => Kind::Requirement(object),
        }
    }

    /// Notes an item left out.
    fn note(&mut self, object: &Object, skip: Skip) {
        match skip {
            Skip::TableCell => self.tally.table_cells += 1,
            Skip::Missing => self.tally.missing += 1,
            Skip::Twice => self.tally.twice += 1,
            Skip::Empty => self.tally.empty += 1,
            Skip::TestCase => {}
            Skip::Deleted => self.tally.deleted.push(self.id(object)),
            Skip::Rejected => {
                let label = status_label(object).unwrap_or_default();
                self.tally.rejected.push(format!("{} ({label})", self.id(object)));
            }
        }
    }

    /// The items at these places, written into a package whose qualified name is
    /// `path`. A heading below a requirement is written after it, since a package in
    /// a requirement is no part of it.
    fn section_items(&mut self, nodes: Vec<&'r Hierarchy>, path: &str, names: &mut Names, items: &mut Vec<Item>) {
        for node in nodes {
            match self.kind(node) {
                Kind::Skip(skip) => self.note_node(node, skip),
                Kind::Lift(skip) => {
                    self.note_node(node, skip);
                    self.section_items(node.children.iter().collect(), path, names, items);
                }
                Kind::Heading(object, title) => {
                    self.written.insert(&object.identifier);
                    let name = names.distinct(&title);
                    if name != title {
                        *self.tally.shared_names.entry(title).or_default() += 1;
                    }
                    let inner = format!("{path}::{}", written_name(&name));
                    let mut section = Section { name, doc: text(object), items: Vec::new() };
                    let mut inner_names = Names::default();
                    self.section_items(node.children.iter().collect(), &inner, &mut inner_names, &mut section.items);
                    self.tally.sections += 1;
                    items.push(Item::Section(section));
                }
                Kind::Requirement(object) => {
                    let mut lifted = Vec::new();
                    let requirement = self.requirement(Some(node), object, path, "::", names, &mut lifted);
                    items.push(Item::Requirement(requirement));
                    self.section_items(lifted, path, names, items);
                }
            }
        }
    }

    fn note_node(&mut self, node: &Hierarchy, skip: Skip) {
        match self.objects.get(node.object.as_str()) {
            Some(object) => self.note(object, skip),
            None => self.tally.missing += 1,
        }
    }

    /// A requirement and those below it, reached from its package or requirement by
    /// `parent` and `separator`: `::` from a package, `.` from a requirement, since a
    /// requirement nested in another is a feature of it.
    fn requirement(
        &mut self,
        node: Option<&'r Hierarchy>,
        object: &'r Object,
        parent: &str,
        separator: &str,
        names: &mut Names,
        lifted: &mut Vec<&'r Hierarchy>,
    ) -> Requirement {
        self.written.insert(&object.identifier);
        let own = self.id(object);
        if own_id(object).is_none() {
            self.tally.no_own_id += 1;
        }
        let id = names.distinct(&own);
        if id != own {
            *self.tally.shared_ids.entry(own.clone()).or_default() += 1;
        }
        let title = self.title(object, &own);
        let name = match title {
            Some(title) if names.free(&title) => Some(title),
            Some(_) => {
                self.tally.shared_titles.push(id.clone());
                None
            }
            None => None,
        };
        if let Some(name) = &name {
            names.claim(name);
        }
        let path = format!("{parent}{separator}{}", quoted_name(&id));
        self.paths.insert(&object.identifier, (path.clone(), self.package));
        self.ids.insert(&object.identifier, id.clone());
        let status = match status(object) {
            Status::Is(kind) => {
                self.metadata.insert(self.package);
                Some(kind)
            }
            Status::Unknown(label) => {
                *self.tally.unknown_statuses.entry(label).or_default() += 1;
                None
            }
            Status::Settled | Status::Reject => None,
        };
        let methods = self.methods(object);
        if !methods.is_empty() {
            self.planned.push((&object.identifier, methods));
        }
        self.tally.requirements += 1;
        let mut children = Vec::new();
        if let Some(node) = node {
            let mut inner = Names::default();
            self.requirement_children(node.children.iter().collect(), &path, &mut inner, &mut children, lifted);
        }
        Requirement { id, name, doc: text(object), status, children }
    }

    fn requirement_children(
        &mut self,
        nodes: Vec<&'r Hierarchy>,
        path: &str,
        names: &mut Names,
        children: &mut Vec<Requirement>,
        lifted: &mut Vec<&'r Hierarchy>,
    ) {
        for node in nodes {
            match self.kind(node) {
                Kind::Skip(skip) => self.note_node(node, skip),
                Kind::Lift(skip) => {
                    self.note_node(node, skip);
                    self.requirement_children(node.children.iter().collect(), path, names, children, lifted);
                }
                Kind::Heading(..) => lifted.push(node),
                Kind::Requirement(object) => {
                    children.push(self.requirement(Some(node), object, path, ".", names, lifted));
                }
            }
        }
    }

    /// An item's ID: its `ReqIF.ForeignID`, a number after its module's prefix as
    /// DOORS shows it, or else the identifier the file gives it.
    fn id(&self, object: &Object) -> String {
        let Some(id) = own_id(object) else {
            return object.identifier.clone();
        };
        if id.chars().all(|c| c.is_ascii_digit()) {
            let specification = self.specification_of.get(object.identifier.as_str());
            let prefix = specification.and_then(|index| self.reqif.specifications[*index].line("ReqIF.Prefix"));
            if let Some(prefix) = prefix {
                return format!("{prefix}{id}");
            }
        }
        id
    }

    /// An item's title: its `ReqIF.ChapterName`, as Polarion writes a work item's
    /// title, its `ReqIF.Name` or its `LONG-NAME`, whichever comes first and is
    /// neither its ID nor the start of its text, which Polarion makes a title of
    /// when none is given.
    fn title(&self, object: &Object, id: &str) -> Option<String> {
        let own = own_id(object);
        let text = text(object).join(" ");
        let long_name = object.long_name.as_deref().map(one_line);
        let named = TITLE.iter().map(|name| object.line(name));
        std::iter::once(heading(object)).chain(named).chain(std::iter::once(long_name)).flatten().find(|title| {
            let start = title.trim_end_matches(['.', '…']).trim_end();
            let repeats = *title == text || start.len() < title.len() && text.starts_with(start);
            !title.is_empty() && title != id && Some(title) != own.as_ref() && *title != object.identifier && !repeats
        })
    }

    /// The verification methods an item names, as `VerificationMethodKind` names them.
    fn methods(&mut self, object: &Object) -> Vec<&'static str> {
        let attribute = object.attributes.iter().find(|(name, _)| is_method_attribute(name));
        let labels: Vec<String> = match attribute.map(|(_, value)| value) {
            Some(Value::Labels(labels)) => labels.clone(),
            Some(value) => value.line().split([',', ';', '/']).map(|label| label.trim().to_string()).collect(),
            None => Vec::new(),
        };
        let mut methods = Vec::new();
        for label in labels {
            match method(&label) {
                Method::Is(kind) if !methods.contains(&kind) => methods.push(kind),
                Method::Is(_) | Method::None => {}
                Method::Unknown => *self.tally.unknown_methods.entry(label).or_default() += 1,
            }
        }
        methods
    }

    /// The links between requirements written, and what each test case verifies;
    /// each other link is counted by its type.
    fn links(&mut self) -> Links {
        let mut links = Links::default();
        for relation in &self.reqif.relations {
            let type_name = relation.type_name.clone().unwrap_or_else(|| "unnamed".to_string());
            let kind = link_kind(relation.type_name.as_deref());
            if matches!(kind, Link::Other) {
                *self.tally.unmatched_links.entry(type_name).or_default() += 1;
                continue;
            }
            if !self.objects.contains_key(relation.source.as_str())
                || !self.objects.contains_key(relation.target.as_str())
            {
                *self.tally.outside_links.entry(type_name).or_default() += 1;
                continue;
            }
            let source = self.paths.get(relation.source.as_str()).cloned();
            let target = self.paths.get(relation.target.as_str()).cloned();
            match kind {
                Link::Derive { derived_is_source } => match in_order(source, target, derived_is_source) {
                    (Some((derived, _)), Some((original, package))) if derived != original => {
                        let at = links.derivations.iter().position(|(_, own, _)| *own == original);
                        let at = at.unwrap_or_else(|| {
                            links.derivations.push((package, original, Vec::new()));
                            links.derivations.len() - 1
                        });
                        if !links.derivations[at].2.contains(&derived) {
                            links.derivations[at].2.push(derived);
                            self.tally.derivations += 1;
                        }
                        if type_name.to_lowercase().contains("satisf") {
                            *self.tally.satisfies_links.entry(type_name).or_default() += 1;
                        }
                    }
                    _ => *self.tally.unwritten_links.entry(type_name).or_default() += 1,
                },
                Link::Refine => match (source, target) {
                    (Some((refining, package)), Some((refined, _))) if refining != refined => {
                        self.metadata.insert(package);
                        links.refinements.push((package, refining, refined));
                        self.tally.refinements += 1;
                    }
                    _ => *self.tally.unwritten_links.entry(type_name).or_default() += 1,
                },
                Link::Verify { case_is_source } => {
                    let (case, requirement) = ends(relation, case_is_source);
                    let path = if case_is_source { target } else { source };
                    match path {
                        Some((path, _)) if case != requirement => {
                            let at = links.verified.iter().position(|(own, _)| own == case);
                            let at = at.unwrap_or_else(|| {
                                links.verified.push((case.to_string(), Vec::new()));
                                links.verified.len() - 1
                            });
                            if !links.verified[at].1.contains(&path) {
                                links.verified[at].1.push(path);
                            }
                        }
                        _ => *self.tally.unwritten_links.entry(type_name).or_default() += 1,
                    }
                }
                Link::Other => unreachable!("counted above"),
            }
        }
        links
    }

    /// `verification.sysml`: a verification case for each test case in the file, and
    /// one for each requirement whose planned method no test case stands for.
    fn verification(&mut self, name: &str, verified: &[(String, Vec<String>)], source: &str) -> Option<String> {
        let mut cases = String::new();
        let mut names = Names::default();
        let mut covered: HashSet<String> = HashSet::new();
        let reqif = self.reqif;
        for object in &reqif.objects {
            if !self.cases.contains(object.identifier.as_str()) {
                continue;
            }
            let own = self.id(object);
            let Some((_, requirements)) = verified.iter().find(|(case, _)| *case == object.identifier) else {
                self.tally.cases_verifying_nothing.push(own);
                continue;
            };
            if own_id(object).is_none() {
                self.tally.no_own_id += 1;
            }
            let id = names.distinct(&own);
            let title = self.title(object, &own).filter(|title| names.free(title));
            if let Some(title) = &title {
                names.claim(title);
            }
            let methods = self.methods(object);
            covered.extend(requirements.iter().cloned());
            let heading = match &title {
                Some(title) => format!("verification def {} {}", short_name(&id), written_name(title)),
                None => format!("verification def {}", short_name(&id)),
            };
            write_case(&mut cases, &heading, &text(object), &methods, requirements);
            self.tally.test_cases += 1;
        }
        for (requirement, methods) in std::mem::take(&mut self.planned) {
            let (path, _) = &self.paths[requirement];
            let id = &self.ids[requirement];
            if covered.contains(path) {
                self.tally.methods_unused.push(format!("{id} ({})", methods.join(", ")));
                continue;
            }
            let heading = format!("verification def {}", written_name(&names.distinct(&format!("Verify {id}"))));
            write_case(&mut cases, &heading, &[], &methods, std::slice::from_ref(path));
            self.tally.planned_cases += 1;
        }
        if cases.is_empty() {
            return None;
        }
        let mut text = header(self.reqif, source);
        writeln!(text, "package {} {{", written_name(name)).unwrap();
        writeln!(text, "    private import VerificationCases::*;").unwrap();
        text.push_str(&cases);
        text.push_str("}\n");
        Some(text)
    }

    /// Notes each attribute with a value that nothing is written from.
    fn attributes_left_out(&mut self) {
        for object in &self.reqif.objects {
            let used = used_attributes(object);
            for (name, value) in &object.attributes {
                if !used.iter().any(|used| used.eq_ignore_ascii_case(name)) && !value.line().is_empty() {
                    self.tally.attributes.insert(name.clone());
                }
            }
        }
    }

    fn report(self) -> Report {
        Report { tally: self.tally, pictures: self.reqif.pictures }
    }
}

/// Every item a tree lists, at any depth.
fn all_objects(nodes: &[Hierarchy]) -> Vec<&str> {
    let mut objects = Vec::new();
    for node in nodes {
        objects.push(node.object.as_str());
        objects.extend(all_objects(&node.children));
    }
    objects
}

/// What a link type is written as, by its name: `DeriveReqt` as MagicDraw names it,
/// Enterprise Architect's *Derive Requirement Relationship* and *Refine Relationship*,
/// Polarion's `verifies` and DOORS Next's *Validated By*.
///
/// *Satisfies* between requirements, as DOORS has it from a lower level to the one
/// above, is a derivation: in SysML v2 it is the design that satisfies a requirement.
enum Link {
    /// One requirement derived from the other.
    Derive {
        derived_is_source: bool,
    },
    /// The source refining the target.
    Refine,
    /// A test case verifying a requirement, the case at one end.
    Verify {
        case_is_source: bool,
    },
    Other,
}

fn link_kind(name: Option<&str>) -> Link {
    let name: String =
        name.unwrap_or_default().chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    match name.as_str() {
        "derive"
        | "derivereqt"
        | "deriverequirement"
        | "deriverequirementrelationship"
        | "derivedfrom"
        | "isderivedfrom"
        | "derivesfrom" => Link::Derive { derived_is_source: true },
        "satisfy" | "satisfies" => Link::Derive { derived_is_source: true },
        "satisfiedby" | "issatisfiedby" => Link::Derive { derived_is_source: false },
        "refine" | "refines" | "refinerelationship" | "refinement" => Link::Refine,
        "verify" | "verifies" | "validates" => Link::Verify { case_is_source: true },
        "verifiedby" | "isverifiedby" | "validatedby" | "isvalidatedby" => Link::Verify { case_is_source: false },
        _ => Link::Other,
    }
}

/// A link's two ends, the source first or, for a link named from its other end, last.
fn in_order<T>(source: T, target: T, source_first: bool) -> (T, T) {
    if source_first { (source, target) } else { (target, source) }
}

/// A verifying link's ends: the test case, then the requirement.
fn ends(relation: &super::reqif::Relation, case_is_source: bool) -> (&str, &str) {
    if case_is_source { (&relation.source, &relation.target) } else { (&relation.target, &relation.source) }
}

/// What a tool's status says, as `StatusKind` in `ModelingMetadata` puts it.
enum Status {
    /// Settled, such as approved: no status, since a reviewed change is approved.
    Settled,
    Is(&'static str),
    /// Rejected, obsolete or deleted: not imported.
    Reject,
    Unknown(String),
}

fn status_label(object: &Object) -> Option<String> {
    match object.get("Status")? {
        Value::Labels(labels) => labels.first().cloned(),
        value => Some(value.line()),
    }
}

fn status(object: &Object) -> Status {
    let Some(label) = status_label(object) else {
        return Status::Settled;
    };
    match label.trim().to_lowercase().as_str() {
        "" | "--" | "not set" | "approved" | "accepted" | "implemented" | "verified" => Status::Settled,
        "draft" | "preliminary" | "in process" | "new" | "in progress" | "postponed" | "open" => Status::Is("open"),
        "proposed" | "reviewed" | "tbc" => Status::Is("tbc"),
        "tbd" => Status::Is("tbd"),
        "tbr" => Status::Is("tbr"),
        "done" => Status::Is("done"),
        "closed" => Status::Is("closed"),
        "rejected" | "obsoleted" | "obsolete" | "deleted" => Status::Reject,
        _ => Status::Unknown(label),
    }
}

/// What a tool's verification method is, as `VerificationMethodKind` in
/// `VerificationCases` names it.
enum Method {
    Is(&'static str),
    /// None set.
    None,
    Unknown,
}

fn method(label: &str) -> Method {
    match label.trim().to_lowercase().as_str() {
        "inspection" | "inspect" => Method::Is("inspect"),
        "analysis" | "analyze" | "analyse" => Method::Is("analyze"),
        "demonstration" | "demo" => Method::Is("demo"),
        "test" => Method::Is("test"),
        "" | "--" | "n/a" | "not set" | "none" => Method::None,
        _ => Method::Unknown,
    }
}

fn is_method_attribute(name: &str) -> bool {
    let name: String = name.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    name == "verificationmethod" || name == "verificationmethods"
}

/// The names a tool may give an item's ID, text, heading and title: those of the
/// ProSTEP iViP implementation guide, which DOORS, Polarion and most tools write,
/// then those of tools that keep their own.
const ID: &[&str] = &["ReqIF.ForeignID", "ID", "Identifier", "Object ID", "Object Identifier"];
pub const TEXT: &[&str] = &["ReqIF.Text", "Object Text", "Primary Text", "Text", "Description"];
const HEADING: &[&str] = &["ReqIF.ChapterName", "Object Heading"];
const TITLE: &[&str] = &["ReqIF.Name", "Title", "Name"];

fn first_named<'n>(object: &Object, names: &[&'n str]) -> Option<&'n str> {
    names.iter().copied().find(|name| object.line(name).is_some())
}

fn own_id(object: &Object) -> Option<String> {
    first_named(object, ID).and_then(|name| object.line(name))
}

fn text(object: &Object) -> Vec<String> {
    first_named(object, TEXT).map(|name| object.paragraphs(name)).unwrap_or_default()
}

fn heading(object: &Object) -> Option<String> {
    first_named(object, HEADING).and_then(|name| object.line(name))
}

/// The attributes of an item something is written from.
fn used_attributes(object: &Object) -> Vec<&str> {
    let mut used = vec!["ReqIF.ForeignDeleted", "Status"];
    used.extend(
        [first_named(object, ID), first_named(object, TEXT), first_named(object, HEADING)].into_iter().flatten(),
    );
    used.extend(first_named(object, TITLE));
    let method = object.attributes.iter().find(|(name, _)| is_method_attribute(name));
    used.extend(method.map(|(name, _)| name.as_str()));
    used
}

fn short_name(id: &str) -> String {
    format!("<{}>", quoted_name(id))
}

/// A file's name without its folder and extension.
fn stem(source: &str) -> String {
    let path = std::path::Path::new(source);
    path.file_stem().map_or_else(|| source.to_string(), |stem| stem.to_string_lossy().into_owned())
}

/// The comment that heads each file written.
fn header(reqif: &ReqIf, source: &str) -> String {
    let file = std::path::Path::new(source).file_name().map_or(source.into(), |name| name.to_string_lossy());
    match reqif.tool.as_str() {
        "" => format!("// Imported by ortho from {file}.\n"),
        tool => format!("// Imported by ortho from {file}, exported by {tool}.\n"),
    }
}

/// The widest a line of a `doc` is written, as the examples write them.
const WIDTH: usize = 80;

/// A `doc` comment of these paragraphs, its lines wrapped, an empty line between
/// paragraphs, and any `*/` in the text parted so it does not end the comment.
fn write_doc(out: &mut String, indent: usize, paragraphs: &[String]) {
    if paragraphs.is_empty() {
        return;
    }
    let mut lines: Vec<String> = Vec::new();
    for paragraph in paragraphs {
        if !lines.is_empty() {
            lines.push(String::new());
        }
        let mut line = String::new();
        for word in paragraph.replace("*/", "* /").split(' ') {
            let length = line.chars().count() + 1 + word.chars().count();
            if !line.is_empty() && indent + 7 + length > WIDTH {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        lines.push(line);
    }
    let pad = " ".repeat(indent);
    let star = " ".repeat(indent + 5);
    for (index, line) in lines.iter().enumerate() {
        match (index, line.is_empty()) {
            (0, _) => write!(out, "{pad}doc /* {line}").unwrap(),
            (_, true) => write!(out, "\n{star}*").unwrap(),
            (_, false) => write!(out, "\n{star}* {line}").unwrap(),
        }
    }
    out.push_str(" */\n");
}

fn write_requirements(packages: &[Section], links: &Links, importer: &Importer, source: &str) -> String {
    let mut out = header(importer.reqif, source);
    for (index, package) in packages.iter().enumerate() {
        if index > 0 {
            out.push('\n');
        }
        writeln!(out, "package {} {{", written_name(&package.name)).unwrap();
        write_doc(&mut out, 4, &package.doc);
        if importer.metadata.contains(&index) {
            out.push_str("    private import ModelingMetadata::*;\n");
        }
        let derivations: Vec<_> = links.derivations.iter().filter(|(at, _, _)| *at == index).collect();
        if !derivations.is_empty() {
            out.push_str("    private import RequirementDerivation::*;\n");
        }
        out.push_str("    private import StandardViewDefinitions::*;\n");
        out.push('\n');
        write_items(&mut out, 4, &package.items);
        let refinements: Vec<_> = links.refinements.iter().filter(|(at, _, _)| *at == index).collect();
        if !derivations.is_empty() || !refinements.is_empty() {
            out.push('\n');
        }
        for (_, original, derived) in derivations {
            out.push_str("    #derivation connection {\n");
            writeln!(out, "        end #original ::> {original};").unwrap();
            for derived in derived {
                writeln!(out, "        end #derive ::> {derived};").unwrap();
            }
            out.push_str("    }\n");
        }
        for (_, refining, refined) in refinements {
            writeln!(out, "    #refinement dependency {refining} to {refined};").unwrap();
        }
        out.push('\n');
        writeln!(out, "    view {} : GridView {{", written_name(&view_name(&package.name))).unwrap();
        writeln!(out, "        expose {};", written_name(&package.name)).unwrap();
        out.push_str("    }\n}\n");
    }
    out
}

/// The name of a package's view, as the examples name theirs.
fn view_name(package: &str) -> String {
    format!("Requirements — {package}")
}

/// The members of a package: requirements one after another, a section set apart by
/// an empty line.
fn write_items(out: &mut String, indent: usize, items: &[Item]) {
    let pad = " ".repeat(indent);
    for (index, item) in items.iter().enumerate() {
        let apart = matches!(item, Item::Section(_)) || index > 0 && matches!(items[index - 1], Item::Section(_));
        if index > 0 && apart {
            out.push('\n');
        }
        match item {
            Item::Requirement(requirement) => write_requirement(out, indent, requirement),
            Item::Section(section) if section.doc.is_empty() && section.items.is_empty() => {
                writeln!(out, "{pad}package {};", written_name(&section.name)).unwrap();
            }
            Item::Section(section) => {
                writeln!(out, "{pad}package {} {{", written_name(&section.name)).unwrap();
                write_doc(out, indent + 4, &section.doc);
                if !section.doc.is_empty() && !section.items.is_empty() {
                    out.push('\n');
                }
                write_items(out, indent + 4, &section.items);
                writeln!(out, "{pad}}}").unwrap();
            }
        }
    }
}

fn write_requirement(out: &mut String, indent: usize, requirement: &Requirement) {
    let pad = " ".repeat(indent);
    let name = requirement.name.as_deref().map(|name| format!(" {}", written_name(name))).unwrap_or_default();
    writeln!(out, "{pad}requirement {}{name} {{", short_name(&requirement.id)).unwrap();
    write_doc(out, indent + 4, &requirement.doc);
    if let Some(status) = requirement.status {
        writeln!(out, "{pad}    @StatusInfo {{ status = StatusKind::{status}; }}").unwrap();
    }
    if !requirement.children.is_empty() {
        out.push('\n');
    }
    for child in &requirement.children {
        write_requirement(out, indent + 4, child);
    }
    writeln!(out, "{pad}}}").unwrap();
}

fn write_case(out: &mut String, heading: &str, doc: &[String], methods: &[&str], requirements: &[String]) {
    writeln!(out, "\n    {heading} {{").unwrap();
    write_doc(out, 8, doc);
    if !methods.is_empty() {
        let kinds: Vec<String> = methods.iter().map(|kind| format!("VerificationMethodKind::{kind}")).collect();
        let kinds = if kinds.len() == 1 { kinds[0].clone() } else { format!("({})", kinds.join(", ")) };
        writeln!(out, "        @VerificationMethod {{ kind = {kinds}; }}").unwrap();
    }
    out.push_str("        objective {\n");
    for requirement in requirements {
        writeln!(out, "            verify {requirement};").unwrap();
    }
    out.push_str("        }\n    }\n");
}

/// What the import counted as it went, for the report.
#[derive(Default)]
struct Tally {
    requirements: usize,
    sections: usize,
    derivations: usize,
    refinements: usize,
    test_cases: usize,
    planned_cases: usize,
    /// Links by which a requirement satisfies another, written as derivations.
    satisfies_links: BTreeMap<String, usize>,
    /// Link types SysML v2 has nothing for, with how many links of each.
    unmatched_links: BTreeMap<String, usize>,
    /// Links with an end in no item of the file.
    outside_links: BTreeMap<String, usize>,
    /// Links with an end left out, such as a rejected requirement or a heading.
    unwritten_links: BTreeMap<String, usize>,
    rejected: Vec<String>,
    deleted: Vec<String>,
    unknown_statuses: BTreeMap<String, usize>,
    unknown_methods: BTreeMap<String, usize>,
    /// Requirements whose planned method a test case in the file stands for.
    methods_unused: Vec<String>,
    cases_verifying_nothing: Vec<String>,
    attributes: BTreeSet<String>,
    table_cells: usize,
    empty: usize,
    missing: usize,
    twice: usize,
    same_identifier: usize,
    headings_outside: usize,
    no_own_id: usize,
    /// IDs written without their title, which one beside them has.
    shared_titles: Vec<String>,
    /// IDs one beside them has too, with how many times each was given (2), (3)….
    shared_ids: BTreeMap<String, usize>,
    /// Names of packages one beside them has too, likewise.
    shared_names: BTreeMap<String, usize>,
    /// Names changed from the standard library's.
    library_names: Vec<(String, String)>,
    empty_specifications: Vec<String>,
}

/// What the import wrote and left out, for the person who ran it.
pub struct Report {
    tally: Tally,
    pictures: usize,
}

impl Report {
    pub fn requirements(&self) -> usize {
        self.tally.requirements
    }

    /// What `requirements.sysml` holds, for the line saying it was written.
    pub fn requirements_summary(&self) -> String {
        let t = &self.tally;
        let mut parts = vec![count(t.requirements, "requirement")];
        if t.sections > 0 {
            parts.push(count(t.sections, "section"));
        }
        if t.derivations > 0 {
            parts.push(count(t.derivations, "derivation"));
        }
        if t.refinements > 0 {
            parts.push(count(t.refinements, "refinement"));
        }
        parts.join(", ")
    }

    /// What `verification.sysml` holds.
    pub fn verification_summary(&self) -> String {
        let t = &self.tally;
        let mut parts = Vec::new();
        if t.test_cases > 0 {
            parts.push(format!("{} from the file", count(t.test_cases, "test case")));
        }
        if t.planned_cases > 0 {
            parts.push(format!("{} for a planned method", count(t.planned_cases, "case")));
        }
        parts.join(", ")
    }

    /// What was left out or changed, a line each, for the person to look through.
    pub fn left_out(&self) -> Vec<String> {
        let t = &self.tally;
        let mut lines = Vec::new();
        let by_type = |links: &BTreeMap<String, usize>| {
            links.iter().map(|(name, n)| format!("{name} ({n})")).collect::<Vec<_>>().join(", ")
        };
        let total = |links: &BTreeMap<String, usize>| links.values().sum::<usize>();
        if !t.unmatched_links.is_empty() {
            let n = total(&t.unmatched_links);
            lines.push(format!("{} SysML v2 has nothing for: {}", count(n, "link"), by_type(&t.unmatched_links)));
        }
        if !t.outside_links.is_empty() {
            let n = total(&t.outside_links);
            lines.push(format!("{} to an item not in the file: {}", count(n, "link"), by_type(&t.outside_links)));
        }
        if !t.unwritten_links.is_empty() {
            let n = total(&t.unwritten_links);
            lines.push(format!(
                "{} to an item not written as a requirement: {}",
                count(n, "link"),
                by_type(&t.unwritten_links)
            ));
        }
        if !t.rejected.is_empty() {
            lines.push(format!("Rejected, obsolete or deleted, with what is below: {}", t.rejected.join(", ")));
        }
        if !t.deleted.is_empty() {
            lines.push(format!("Deleted in the tool: {}", t.deleted.join(", ")));
        }
        if !t.unknown_statuses.is_empty() {
            lines.push(format!("Statuses with no match in StatusKind: {}", by_type(&t.unknown_statuses)));
        }
        if !t.unknown_methods.is_empty() {
            lines.push(format!(
                "Verification methods with no match in VerificationMethodKind: {}",
                by_type(&t.unknown_methods)
            ));
        }
        if !t.methods_unused.is_empty() {
            lines.push(format!(
                "Planned methods of requirements a test case in the file verifies: {}",
                t.methods_unused.join(", ")
            ));
        }
        if !t.cases_verifying_nothing.is_empty() {
            lines.push(format!(
                "{} verifying no requirement written: {}",
                count(t.cases_verifying_nothing.len(), "test case"),
                t.cases_verifying_nothing.join(", ")
            ));
        }
        if !t.attributes.is_empty() {
            let names: Vec<&str> = t.attributes.iter().map(String::as_str).collect();
            lines.push(format!("{} SysML v2 has no place for: {}", count(names.len(), "attribute"), names.join(", ")));
        }
        if self.pictures > 0 {
            lines.push(count(self.pictures, "picture"));
        }
        if t.table_cells > 0 {
            lines.push(count(t.table_cells, "table cell"));
        }
        if t.empty > 0 {
            lines.push(format!("{} with neither text nor a heading", count(t.empty, "item")));
        }
        if t.headings_outside > 0 {
            lines.push(format!("{} in no specification", count(t.headings_outside, "heading")));
        }
        if t.missing > 0 {
            lines.push(format!("{} to an item the file does not hold", count(t.missing, "place in a specification")));
        }
        if t.twice > 0 {
            lines.push(format!("{} listed a second time, written at the first place", count(t.twice, "item")));
        }
        if t.same_identifier > 0 {
            lines.push(format!("{} with the identifier of one before it", count(t.same_identifier, "item")));
        }
        if !t.empty_specifications.is_empty() {
            lines.push(format!("Specifications with no requirement: {}", t.empty_specifications.join(", ")));
        }
        lines
    }

    /// What was written differently from the tool, a line each.
    pub fn changed(&self) -> Vec<String> {
        let t = &self.tally;
        let mut lines = Vec::new();
        if !t.satisfies_links.is_empty() {
            let links =
                t.satisfies_links.iter().map(|(name, n)| format!("{name} ({n})")).collect::<Vec<_>>().join(", ");
            lines.push(format!("Links between requirements written as derivations: {links}"));
        }
        if t.no_own_id > 0 {
            lines.push(format!(
                "{} with no ID of their own, given the identifier the file gives them",
                count(t.no_own_id, "item")
            ));
        }
        if !t.shared_titles.is_empty() {
            lines.push(format!(
                "Written with their ID only, as one beside them has their title: {}",
                t.shared_titles.join(", ")
            ));
        }
        let times = |names: &BTreeMap<String, usize>| {
            let times = |n: usize| if n == 1 { "once".to_string() } else { format!("{n} times") };
            names.iter().map(|(name, n)| format!("'{name}' ({})", times(*n))).collect::<Vec<_>>().join(", ")
        };
        if !t.shared_ids.is_empty() {
            lines.push(format!(
                "IDs given (2), (3)… after them, as one beside them has the same: {}",
                times(&t.shared_ids)
            ));
        }
        if !t.shared_names.is_empty() {
            lines.push(format!(
                "Headings given (2), (3)… after them, as one beside them has the same: {}",
                times(&t.shared_names)
            ));
        }
        for (from, to) in &t.library_names {
            lines.push(format!("'{from}' written as '{to}', since the standard library has a package of that name"));
        }
        lines
    }
}

/// A count and its noun, plural unless one.
fn count(n: usize, noun: &str) -> String {
    if n == 1 { format!("1 {noun}") } else { format!("{n} {noun}s") }
}
