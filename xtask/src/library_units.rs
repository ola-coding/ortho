//! Reads the units and quantities of OMG's standard library into `src/model/units.rs`,
//! so that ortho can compute with `1.5 [kW]` without loading the library. Run after
//! `cargo xtask omg-models` has fetched the library.
//!
//! Only facts are kept, read with ortho's own parser: each unit's names, dimension and
//! size in the coherent SI unit of its dimension, from its conversion or its value
//! (`watt = J/s`); each quantity value type's dimension, from the power factors of its
//! unit type; and each quantity's value type, `mass` a `MassValue`.
use crate::{Result, read, write};
use ortho::parser::ast::{Ast, NodeId, Prop, Type};
use std::collections::{BTreeSet, HashMap, HashSet};

const DIR: &str = ".omg-models/sysml.library/Domain Libraries/Quantities and Units";
const OUT: &str = "src/model/units.rs";

/// The base quantities, in the order ISQ lists them (ISQBase's `baseQuantities`).
const BASE: [&str; 7] = ["L", "M", "T", "I", "Θ", "N", "J"];
/// The coherent SI unit of each base quantity, `si`'s `baseUnits`.
const COHERENT: [&str; 7] = ["m", "kg", "s", "A", "K", "mol", "cd"];
/// The packages that declare units, in the order a name is looked up.
const SYSTEMS: &[&str] = &["SI", "USCustomaryUnits"];
/// Conversion factors OMG's library gets wrong, put right: `tonne` is `1.0e-3` of
/// `kg` there, and `ua` `149597870691e11` of `m`.
const CORRECTED: &[(&str, f64)] = &[("tonne", 1.0e3), ("astronomical unit", 1.495_978_706_91e11)];

type Dimension = [i32; 7];
/// A quantity value type's unit type, and its dimension.
type ValueType = (String, Dimension);

/// What a library file declares, as ortho parses it.
struct Library {
    ast: Ast,
    /// Each package's own members, by package name.
    packages: Vec<(String, NodeId)>,
}

impl Library {
    fn load() -> Result<Library> {
        let mut paths: Vec<_> = std::fs::read_dir(DIR)
            .map_err(|error| format!("{DIR}: {error}; run cargo xtask omg-models"))?
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.extension().is_some_and(|e| e == "sysml"))
            .collect();
        paths.sort();
        let mut ast = Ast::default();
        let mut packages = Vec::new();
        for path in &paths {
            let root = ortho::parser::parse(&mut ast, &read(path)?)
                .map_err(|error| format!("{}: {}", path.display(), error.message))?;
            for package in ast.children(root, Prop::Packages) {
                packages.push((ast.text(package, Prop::Name).unwrap_or("").to_string(), package));
            }
        }
        Ok(Library { ast, packages })
    }

    /// The members of every package whose name passes `wanted`, with the package's name.
    fn members(&self, wanted: impl Fn(&str) -> bool) -> Vec<(&str, NodeId)> {
        let mut members = Vec::new();
        for (name, package) in self.packages.iter().filter(|(name, _)| wanted(name)) {
            members.extend(self.ast.children(*package, Prop::Members).map(|member| (name.as_str(), member)));
        }
        members
    }

    fn of_type(&self, wanted: impl Fn(&str) -> bool, ty: Type) -> Vec<(&str, NodeId)> {
        self.members(wanted).into_iter().filter(|(_, n)| self.ast[*n].ty == ty).collect()
    }

    fn name(&self, node: NodeId) -> &str {
        self.ast.text(node, Prop::Name).unwrap_or("")
    }

    /// The attribute in `node`'s body that redefines `name`: `:>> exponent = 1;`.
    fn redefinition(&self, node: NodeId, name: &str) -> Option<NodeId> {
        self.ast.children(node, Prop::Members).find(|member| {
            self.ast.texts(*member, Prop::Redefines).any(|redefined| redefined.rsplit("::").next() == Some(name))
        })
    }

    fn value_of(&self, node: NodeId, name: &str) -> Option<NodeId> {
        self.redefinition(node, name).and_then(|attribute| self.ast.child(attribute, Prop::Value))
    }

    /// The types a usage is written with: `: A, B`.
    fn types(&self, node: NodeId) -> Vec<&str> {
        self.ast.text(node, Prop::Type).into_iter().chain(self.ast.texts(node, Prop::Types)).collect()
    }

    /// `alias A for B;` in the packages `wanted` passes, as (A, B).
    fn aliases(&self, wanted: impl Fn(&str) -> bool) -> Vec<(&str, &str)> {
        let packages = self.packages.iter().filter(|(name, _)| wanted(name));
        let aliases = packages.flat_map(|(_, package)| self.ast.children(*package, Prop::Aliases));
        aliases.filter_map(|n| Some((self.ast.text(n, Prop::Name)?, self.ast.text(n, Prop::Target)?))).collect()
    }
}

fn isq(package: &str) -> bool {
    package.starts_with("ISQ") || package == "MeasurementReferences"
}

/// Each unit type's dimension, from its power factors:
/// `private attribute lengthPF: QuantityPowerFactor[1] { :>> quantity = isq.L; :>> exponent = 2; }`.
fn unit_types(library: &Library) -> Result<HashMap<String, Dimension>> {
    let ast = &library.ast;
    let mut found = HashMap::new();
    let definitions = library.of_type(isq, Type::AttributeDef);
    for (_, def) in definitions.iter().filter(|(_, n)| library.name(*n).ends_with("Unit")) {
        let mut dimension = [0; 7];
        let factors = ast.children(*def, Prop::Members).filter(|m| library.types(*m) == ["QuantityPowerFactor"]);
        for factor in factors {
            let quantity = library.value_of(factor, "quantity").and_then(|q| ast.text(q, Prop::Member));
            let at = BASE.iter().position(|base| Some(*base) == quantity);
            let exponent = library.value_of(factor, "exponent").and_then(|e| number(ast, e));
            let (Some(at), Some(exponent)) = (at, exponent) else {
                return Err(format!("{}: a power factor ortho cannot read", library.name(*def)));
            };
            dimension[at] += exponent as i32;
        }
        found.insert(library.name(*def).to_string(), dimension);
    }
    for (alias, target) in library.aliases(isq) {
        if let Some(dimension) = found.get(target).copied() {
            found.insert(alias.to_string(), dimension);
        }
    }
    Ok(found)
}

/// Each scalar quantity value type's dimension: its unit type's, named by
/// `attribute :>> mRef: LengthUnit[1];`, or for a `DimensionOneValue` none.
fn value_types(library: &Library, unit_types: &HashMap<String, Dimension>) -> HashMap<String, ValueType> {
    let ast = &library.ast;
    let one = ("DimensionOneUnit".to_string(), [0; 7]);
    let mut found = HashMap::from([("DimensionOneValue".to_string(), one)]);
    // A value type may specialize one declared after it.
    let definitions = library.of_type(isq, Type::AttributeDef);
    loop {
        let before = found.len();
        for (_, def) in &definitions {
            let name = library.name(*def);
            if found.contains_key(name) {
                continue;
            }
            let unit = library.redefinition(*def, "mRef").and_then(|m| ast.text(m, Prop::Type));
            let value_type = match unit {
                Some(unit) => unit_types.get(unit).map(|dimension| (unit.to_string(), *dimension)),
                None => ast.texts(*def, Prop::Supertypes).find_map(|supertype| found.get(supertype).cloned()),
            };
            if let Some(value_type) = value_type {
                found.insert(name.to_string(), value_type);
            }
        }
        if found.len() == before {
            break;
        }
    }
    for (alias, target) in library.aliases(isq) {
        if let Some(value_type) = found.get(target).cloned() {
            found.insert(alias.to_string(), value_type);
        }
    }
    found
}

/// Each quantity, `attribute mass: MassValue[*] nonunique :> scalarQuantities;`, and its value type.
fn quantities(library: &Library, value_types: &HashMap<String, ValueType>) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    for (_, usage) in library.of_type(isq, Type::AttributeUsage) {
        if let [value_type] = library.types(usage)[..]
            && value_types.contains_key(value_type)
        {
            found.push((library.name(usage).to_string(), value_type.to_string()));
        }
    }
    for (alias, target) in library.aliases(isq) {
        if let Some((_, value_type)) = found.iter().find(|(name, _)| name == target).cloned() {
            found.push((alias.to_string(), value_type));
        }
    }
    found.sort();
    found.dedup();
    found
}

fn number(ast: &Ast, node: NodeId) -> Option<f64> {
    match ast[node].ty {
        Type::LiteralExpression => ast.text(node, Prop::Value)?.parse().ok(),
        Type::PrefixExpression if ast.text(node, Prop::Operator) == Some("-") => {
            Some(-number(ast, ast.child(node, Prop::Operand)?)?)
        }
        _ => None,
    }
}

/// A unit's size in the library's own base units, which have gram for mass, and its dimension.
type Size = (f64, Dimension);

struct Units<'a> {
    library: &'a Library,
    unit_types: &'a HashMap<String, Dimension>,
    prefixes: HashMap<&'a str, f64>,
    /// Each unit by each name it answers to.
    declared: HashMap<&'a str, NodeId>,
    sizes: HashMap<NodeId, Option<Size>>,
    sizing: HashSet<NodeId>,
}

impl<'a> Units<'a> {
    fn kind(&self, unit: NodeId) -> Option<Dimension> {
        self.library.types(unit).first().and_then(|kind| self.unit_types.get(*kind).copied())
    }

    fn size_of(&mut self, name: &str) -> Option<Size> {
        if name == "one" {
            return Some((1.0, [0; 7]));
        }
        let unit = *self.declared.get(name)?;
        if let Some(size) = self.sizes.get(&unit) {
            return *size;
        }
        if !self.sizing.insert(unit) {
            return None;
        }
        let size = self.size(unit);
        self.sizes.insert(unit, size);
        size
    }

    /// As its value says, `= J/s`, or its conversion, or else a base unit.
    fn size(&mut self, unit: NodeId) -> Option<Size> {
        let (library, ast) = (self.library, &self.library.ast);
        let declared = self.kind(unit)?;
        let size = if let Some(value) = ast.child(unit, Prop::Value) {
            self.evaluate(value)?
        } else if let Some(conversion) = library.redefinition(unit, "unitConversion") {
            let (reference, dimension) = self.evaluate(library.value_of(conversion, "referenceUnit")?)?;
            let factor = match library.value_of(conversion, "prefix") {
                Some(prefix) => *self.prefixes.get(ast.text(prefix, Prop::Name)?)?,
                None => self.evaluate(library.value_of(conversion, "conversionFactor")?)?.0,
            };
            let factor = CORRECTED.iter().find(|(name, _)| *name == library.name(unit)).map_or(factor, |c| c.1);
            (factor * reference, dimension)
        } else {
            (1.0, declared)
        };
        // A unit whose value is of another dimension than its type has no size.
        (size.1 == declared).then_some(size)
    }

    fn evaluate(&mut self, node: NodeId) -> Option<Size> {
        let ast = &self.library.ast;
        match ast[node].ty {
            Type::LiteralExpression | Type::PrefixExpression => Some((number(ast, node)?, [0; 7])),
            Type::FeatureReferenceExpression => self.size_of(ast.text(node, Prop::Name)?),
            Type::SequenceExpression => match ast.children(node, Prop::Items).collect::<Vec<_>>()[..] {
                [item] => self.evaluate(item),
                _ => None,
            },
            Type::OperatorExpression => {
                let (left, right) = (ast.child(node, Prop::Left)?, ast.child(node, Prop::Right)?);
                let (a, da) = self.evaluate(left)?;
                let (b, db) = self.evaluate(right)?;
                let combined = |sign: i32| std::array::from_fn(|i| da[i] + sign * db[i]);
                match ast.text(node, Prop::Operator)? {
                    "*" => Some((a * b, combined(1))),
                    "/" => Some((a / b, combined(-1))),
                    "^" | "**" if db == [0; 7] && b.fract() == 0.0 => {
                        Some((a.powf(b), da.map(|power| power * b as i32)))
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

struct Unit {
    package: String,
    names: Vec<String>,
    kind: String,
    dimension: Dimension,
    factor: f64,
}

/// SIPrefixes' prefixes: each one's symbol, name and factor.
type Prefix<'a> = (&'a str, &'a str, f64);

fn prefixes<'a>(library: &'a Library, unit_types: &'a HashMap<String, Dimension>) -> Result<Vec<Prefix<'a>>> {
    let mut found = Vec::new();
    for (_, prefix) in library.of_type(|package| package == "SIPrefixes", Type::AttributeUsage) {
        let mut sizer = Units {
            library,
            unit_types,
            prefixes: HashMap::new(),
            declared: HashMap::new(),
            sizes: HashMap::new(),
            sizing: HashSet::new(),
        };
        let factor = library.value_of(prefix, "conversionFactor").and_then(|value| sizer.evaluate(value));
        let symbol = library.value_of(prefix, "symbol").and_then(|value| library.ast.text(value, Prop::Value));
        let (Some((factor, _)), Some(symbol)) = (factor, symbol) else {
            return Err(format!("{}: a prefix ortho cannot read", library.name(prefix)));
        };
        found.push((symbol, library.name(prefix), factor));
    }
    Ok(found)
}

fn units(library: &Library, unit_types: &HashMap<String, Dimension>, prefixes: &[Prefix]) -> Result<Vec<Unit>> {
    let ast = &library.ast;
    let mut declared = HashMap::new();
    let mut listed = Vec::new();
    for (package, usage) in library.of_type(|package| SYSTEMS.contains(&package), Type::AttributeUsage) {
        if library.types(usage).first().is_some_and(|kind| unit_types.contains_key(*kind)) {
            let mut names: Vec<&str> = ast.text(usage, Prop::ShortName).into_iter().collect();
            names.push(library.name(usage));
            names.dedup();
            for name in &names {
                declared.entry(*name).or_insert(usage);
            }
            listed.push((package, usage, names));
        }
    }
    for (alias, target) in library.aliases(|package| SYSTEMS.contains(&package)) {
        if let Some(unit) = declared.get(target).copied() {
            declared.insert(alias, unit);
            if let Some((_, _, names)) = listed.iter_mut().find(|(_, usage, _)| *usage == unit) {
                names.push(alias);
            }
        }
    }
    let prefixes = prefixes.iter().map(|(_, name, factor)| (*name, *factor)).collect();
    let mut sizer = Units { library, unit_types, prefixes, declared, sizes: HashMap::new(), sizing: HashSet::new() };
    // Sized in the library's base units, which have gram for mass; then each base made coherent.
    let mut coherent = [1.0; 7];
    for (i, unit) in COHERENT.iter().enumerate() {
        coherent[i] = sizer.size_of(unit).ok_or(format!("no size for {unit}"))?.0;
    }
    let mut units = Vec::new();
    let mut left_out = Vec::new();
    for (package, usage, names) in listed {
        let Some((size, dimension)) = sizer.size_of(library.name(usage)) else {
            left_out.push(library.name(usage).to_string());
            continue;
        };
        let base: f64 = (0..7).map(|i| coherent[i].powi(dimension[i])).product();
        units.push(Unit {
            package: package.to_string(),
            names: names.iter().map(|name| name.to_string()).collect(),
            kind: library.types(usage)[0].to_string(),
            dimension,
            factor: size / base,
        });
    }
    if !left_out.is_empty() {
        println!("Left out, as their value is of another dimension than their type: {}", left_out.join(", "));
    }
    Ok(units)
}

fn dimension(dimension: &Dimension) -> String {
    format!("[{}]", dimension.map(|power| power.to_string()).join(", "))
}

fn list(names: impl IntoIterator<Item = impl AsRef<str>>) -> String {
    let quoted: Vec<String> = names.into_iter().map(|name| format!("{:?}", name.as_ref())).collect();
    format!("&[{}]", quoted.join(", "))
}

pub fn run() -> Result {
    let library = Library::load()?;
    let unit_types = unit_types(&library)?;
    let value_types = value_types(&library, &unit_types);
    let quantities = quantities(&library, &value_types);
    let prefixes = prefixes(&library, &unit_types)?;
    let units = units(&library, &unit_types, &prefixes)?;
    let prefix_lines: String = prefixes
        .iter()
        .map(|(symbol, name, factor)| {
            format!("    Prefix {{ symbol: {symbol:?}, name: {name:?}, factor: {factor:?} }},\n")
        })
        .collect();

    let unit_lines: String = units
        .iter()
        .map(|unit| {
            format!(
                "    Unit {{ package: {:?}, names: {}, kind: {:?}, dimension: {}, factor: {:?} }},\n",
                unit.package,
                list(&unit.names),
                unit.kind,
                dimension(&unit.dimension),
                unit.factor
            )
        })
        .collect();
    let sorted: BTreeSet<(&String, &ValueType)> = value_types.iter().collect();
    let value_type_lines: String = sorted
        .iter()
        .map(|(name, (unit, d))| {
            format!("    QuantityValueType {{ name: {name:?}, unit: {unit:?}, dimension: {} }},\n", dimension(d))
        })
        .collect();
    let quantity_lines: String = quantities
        .iter()
        .map(|(name, value_type)| format!("    Quantity {{ name: {name:?}, value_type: {value_type:?} }},\n"))
        .collect();
    write(
        OUT,
        &format!(
            "// Generated by `cargo xtask library-units` from OMG's standard library, release\n\
             // 2026-09; do not edit. Run it again to regenerate this file.\n\
             \n\
             /// A dimension, as ISO 80000 writes one: the powers of length, mass, time, electric\n\
             /// current, thermodynamic temperature, amount of substance and luminous intensity,\n\
             /// L M T I Θ N J.\n\
             pub type Dimension = [i32; 7];\n\
             \n\
             /// A unit of the library's SI or USCustomaryUnits: the names it answers to, its short\n\
             /// name first; its unit type; its dimension; and how many of the coherent SI unit of\n\
             /// that dimension it is, `1000.0` for `kW`.\n\
             pub struct Unit {{\n    pub package: &'static str,\n    pub names: &'static [&'static str],\n    \
             pub kind: &'static str,\n    pub dimension: Dimension,\n    pub factor: f64,\n}}\n\
             \n\
             /// A prefix of the library's SIPrefixes, such as `kilo`.\n\
             pub struct Prefix {{\n    pub symbol: &'static str,\n    pub name: &'static str,\n    pub factor: f64,\n}}\n\
             \n\
             /// A scalar quantity value type, such as `PowerValue`, the unit type its units\n\
             /// have, `PowerUnit`, and its dimension.\n\
             pub struct QuantityValueType {{\n    pub name: &'static str,\n    pub unit: &'static str,\n    \
             pub dimension: Dimension,\n}}\n\
             \n\
             /// A quantity, such as `mass`, and its value type.\n\
             pub struct Quantity {{\n    pub name: &'static str,\n    pub value_type: &'static str,\n}}\n\
             \n\
             #[rustfmt::skip]\n\
             pub const UNITS: &[Unit] = &[\n{unit_lines}];\n\
             \n\
             #[rustfmt::skip]\n\
             pub const PREFIXES: &[Prefix] = &[\n{prefix_lines}];\n\
             \n\
             #[rustfmt::skip]\n\
             pub const QUANTITY_VALUE_TYPES: &[QuantityValueType] = &[\n{value_type_lines}];\n\
             \n\
             #[rustfmt::skip]\n\
             pub const QUANTITIES: &[Quantity] = &[\n{quantity_lines}];\n"
        ),
    )?;
    println!(
        "Wrote {OUT}: {} units, {} quantity value types, {} quantities",
        units.len(),
        value_types.len(),
        quantities.len()
    );
    Ok(())
}
