//! Intercambio con otras herramientas mediante XMI 2.1 (UML 2), un estándar abierto.
use crate::model::*;
use crate::scene::esc;
use std::collections::HashMap;
use std::fmt::Write;

const MAP: &[(&str, &str)] = &[
    ("Class", "uml:Class"), ("Interface", "uml:Interface"), ("Enumeration", "uml:Enumeration"), ("DataType", "uml:DataType"), ("Signal", "uml:Signal"),
    ("Component", "uml:Component"), ("Node", "uml:Node"), ("Device", "uml:Device"), ("ExecutionEnvironment", "uml:ExecutionEnvironment"), ("Artifact", "uml:Artifact"),
    ("Actor", "uml:Actor"), ("UseCase", "uml:UseCase"), ("Collaboration", "uml:Collaboration"), ("Object", "uml:InstanceSpecification"), ("Activity", "uml:Activity"),
];

pub fn export(m: &Model) -> String {
    let mut o = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xmi:XMI xmi:version=\"2.1\" xmlns:uml=\"http://schema.omg.org/spec/UML/2.1\" xmlns:xmi=\"http://schema.omg.org/spec/XMI/2.1\">\n  <xmi:Documentation exporter=\"Diagramer\" exporterVersion=\"1.0\"/>\n");
    let _ = writeln!(o, "  <uml:Model xmi:type=\"uml:Model\" xmi:id=\"model\" name=\"{}\" visibility=\"public\">", esc(&m.name));
    let kids = m.children_index();
    if let Some(r) = kids.packages.get(&0) { for p in r { pack(m, &kids, *p, 2, &mut o) } }
    for c in m.connectors.values() { link(m, c, &mut o) }
    o.push_str("  </uml:Model>\n</xmi:XMI>\n");
    o
}
fn note(o: &mut String, i: &str, id: Id, t: &str) {
    if !t.is_empty() { let _ = writeln!(o, "{i}<ownedComment xmi:type=\"uml:Comment\" xmi:id=\"NOTE_{id}\" body=\"{}\"><annotatedElement xmi:idref=\"EL_{id}\"/></ownedComment>", esc(t).replace('\n', "&#10;")); }
}
fn pack(m: &Model, k: &Children, id: Id, d: usize, o: &mut String) {
    let i = "  ".repeat(d);
    let p = &m.packages[&id];
    let _ = writeln!(o, "{i}<packagedElement xmi:type=\"uml:Package\" xmi:id=\"EL_{id}\" name=\"{}\" visibility=\"public\">", esc(&p.name));
    note(o, &format!("{i}  "), id, &p.notes);
    for c in k.packages.get(&id).into_iter().flatten() { pack(m, k, *c, d + 1, o) }
    for e in k.elements.get(&id).into_iter().flatten() { elem(m, k, *e, d + 1, o) }
    let _ = writeln!(o, "{i}</packagedElement>");
}
fn vis(v: Vis) -> &'static str {
    match v { Vis::Public => "public", Vis::Private => "private", Vis::Protected => "protected", Vis::Package => "package" }
}
fn elem(m: &Model, k: &Children, id: Id, d: usize, o: &mut String) {
    let e = &m.elements[&id];
    let i = "  ".repeat(d);
    // Lo que UML no define viaja como clase con el tipo original en el estereotipo.
    let t = MAP.iter().find(|x| x.0 == e.kind).map(|x| x.1).unwrap_or("uml:Class");
    if e.kind == "Note" {
        let _ = writeln!(o, "{i}<ownedComment xmi:type=\"uml:Comment\" xmi:id=\"EL_{id}\" body=\"{}\"/>", esc(&e.notes));
        return;
    }
    let _ = writeln!(o, "{i}<packagedElement xmi:type=\"{t}\" xmi:id=\"EL_{id}\" name=\"{}\" visibility=\"public\"{}>", esc(&e.name), if e.is_abstract { " isAbstract=\"true\"" } else { "" });
    note(o, &format!("{i}  "), id, &e.notes);
    if t == "uml:Class" && e.kind != "Class" { let _ = writeln!(o, "{i}  <xmi:Extension extender=\"Diagramer\"><kind value=\"{}\"/></xmi:Extension>", e.kind); }
    for (n, a) in e.attrs.iter().enumerate() {
        if e.kind == "Enumeration" { let _ = writeln!(o, "{i}  <ownedLiteral xmi:type=\"uml:EnumerationLiteral\" xmi:id=\"AT_{id}_{n}\" name=\"{}\"/>", esc(&a.name)); continue }
        let ty = m.elements.values().find(|x| x.name == a.ty && !a.ty.is_empty()).map(|x| format!("<type xmi:idref=\"EL_{}\"/>", x.id)).unwrap_or_else(|| if a.ty.is_empty() { String::new() } else { format!("<type xmi:type=\"uml:PrimitiveType\" href=\"http://schema.omg.org/spec/UML/2.1/uml.xml#{}\"/>", esc(&a.ty)) });
        let def = if a.default.is_empty() { String::new() } else { format!("<defaultValue xmi:type=\"uml:LiteralString\" xmi:id=\"DV_{id}_{n}\" value=\"{}\"/>", esc(&a.default)) };
        let _ = writeln!(o, "{i}  <ownedAttribute xmi:type=\"uml:Property\" xmi:id=\"AT_{id}_{n}\" name=\"{}\" visibility=\"{}\"{}>{ty}{def}</ownedAttribute>", esc(&a.name), vis(a.vis), if a.is_static { " isStatic=\"true\"" } else { "" });
    }
    for (n, p) in e.ops.iter().enumerate() {
        let _ = writeln!(o, "{i}  <ownedOperation xmi:id=\"OP_{id}_{n}\" name=\"{}\" visibility=\"{}\"{}{}>", esc(&p.name), vis(p.vis), if p.is_static { " isStatic=\"true\"" } else { "" }, if p.is_abstract { " isAbstract=\"true\"" } else { "" });
        let rows = p.params.iter().map(|q| (q.name.as_str(), q.ty.as_str(), "in")).chain((!p.ret.is_empty()).then_some(("return", p.ret.as_str(), "return")));
        for (j, (nm, ty, dir)) in rows.enumerate() { let _ = writeln!(o, "{i}    <ownedParameter xmi:id=\"PA_{id}_{n}_{j}\" name=\"{}\" direction=\"{dir}\"><type xmi:type=\"uml:PrimitiveType\" href=\"http://schema.omg.org/spec/UML/2.1/uml.xml#{}\"/></ownedParameter>", esc(nm), esc(ty)); }
        let _ = writeln!(o, "{i}  </ownedOperation>");
    }
    for c in m.connectors.values().filter(|c| c.src == id) {
        let _ = match c.kind.as_str() {
            "Generalization" => writeln!(o, "{i}  <generalization xmi:type=\"uml:Generalization\" xmi:id=\"CN_{}\" general=\"EL_{}\"/>", c.id, c.dst),
            "Include" if e.kind == "UseCase" => writeln!(o, "{i}  <include xmi:type=\"uml:Include\" xmi:id=\"CN_{}\" addition=\"EL_{}\"/>", c.id, c.dst),
            "Extend" if e.kind == "UseCase" => writeln!(o, "{i}  <extend xmi:type=\"uml:Extend\" xmi:id=\"CN_{}\" extendedCase=\"EL_{}\"/>", c.id, c.dst),
            _ => Ok(()),
        };
    }
    for c in k.elements.get(&id).into_iter().flatten() { elem(m, k, *c, d + 1, o) }
    let _ = writeln!(o, "{i}</packagedElement>");
}
fn mult(o: &mut String, id: Id, s: &str, t: &str) {
    if t.is_empty() { return }
    let (a, b) = t.split_once("..").unwrap_or(if t == "*" { ("0", "*") } else { (t, t) });
    let _ = write!(o, "<lowerValue xmi:type=\"uml:LiteralInteger\" xmi:id=\"LO_{id}_{s}\" value=\"{}\"/><upperValue xmi:type=\"uml:LiteralUnlimitedNatural\" xmi:id=\"UP_{id}_{s}\" value=\"{}\"/>", esc(a), esc(b));
}
fn link(m: &Model, c: &Connector, o: &mut String) {
    let _ = m;
    let t = match c.kind.as_str() {
        "Association" | "DirectedAssociation" | "Aggregation" | "Composition" | "CommunicationPath" => {
            // El rombo queda en el extremo destino, el «todo».
            let agg = match c.kind.as_str() { "Aggregation" => " aggregation=\"shared\"", "Composition" => " aggregation=\"composite\"", _ => "" };
            let _ = write!(o, "    <packagedElement xmi:type=\"uml:Association\" xmi:id=\"CN_{0}\" name=\"{1}\"><memberEnd xmi:idref=\"EN_{0}_s\"/><memberEnd xmi:idref=\"EN_{0}_d\"/><ownedEnd xmi:type=\"uml:Property\" xmi:id=\"EN_{0}_s\" name=\"{2}\" association=\"CN_{0}\"{agg}><type xmi:idref=\"EL_{3}\"/>", c.id, esc(&c.name), esc(&c.src_role), c.src);
            mult(o, c.id, "s", &c.src_mult);
            let _ = write!(o, "</ownedEnd><ownedEnd xmi:type=\"uml:Property\" xmi:id=\"EN_{0}_d\" name=\"{1}\" association=\"CN_{0}\"><type xmi:idref=\"EL_{2}\"/>", c.id, esc(&c.dst_role), c.dst);
            mult(o, c.id, "d", &c.dst_mult);
            let nav = if c.kind == "DirectedAssociation" { format!("<navigableOwnedEnd xmi:idref=\"EN_{}_d\"/>", c.id) } else { String::new() };
            let _ = writeln!(o, "</ownedEnd>{nav}</packagedElement>");
            return;
        }
        "Realization" => "uml:Realization",
        "Usage" => "uml:Usage",
        "Dependency" | "Satisfy" | "Verify" | "Deployment" => "uml:Dependency",
        "Trace" => "uml:Abstraction",
        _ => return,
    };
    let _ = writeln!(o, "    <packagedElement xmi:type=\"{t}\" xmi:id=\"CN_{}\" name=\"{}\" client=\"EL_{}\" supplier=\"EL_{}\"/>", c.id, esc(&c.name), c.src, c.dst);
}

/// Lee texto en UTF-8 o, si no lo es, en la codificación occidental de Windows.
pub fn read_text(path: &std::path::Path) -> Result<String, String> {
    let b = std::fs::read(path).map_err(|e| format!("No se pudo leer el archivo: {e}"))?;
    let b = b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&b).to_vec();
    Ok(String::from_utf8(b).unwrap_or_else(|e| e.into_bytes().iter().map(|c| *c as char).collect()))
}

type N<'a, 'b> = roxmltree::Node<'a, 'b>;
fn at<'a>(n: N<'a, '_>, k: &str) -> &'a str {
    n.attributes().find(|a| a.name() == k).map(|a| a.value()).unwrap_or("")
}
fn at_type<'a>(n: N<'a, '_>) -> &'a str {
    // Hay dos «type»: el de XMI (con prefijo uml:) y el tipo del atributo.
    n.attributes().find(|a| a.name() == "type" && a.value().starts_with("uml:")).map(|a| a.value()).unwrap_or("")
}
fn type_ref(n: N) -> String {
    if let Some(a) = n.attributes().find(|a| a.name() == "type" && !a.value().starts_with("uml:")) { return a.value().to_string() }
    n.children().find(|c| c.has_tag_name("type") || c.tag_name().name() == "type").map(|t| {
        let i = at(t, "idref");
        if !i.is_empty() { i.to_string() } else { at(t, "href").rsplit('#').next().unwrap_or("").to_string() }
    }).unwrap_or_default()
}
fn vis_of(s: &str) -> Vis {
    match s { "private" => Vis::Private, "protected" => Vis::Protected, "package" => Vis::Package, _ => Vis::Public }
}
fn mult_of(n: N) -> String {
    let g = |t: &str| n.children().find(|c| c.tag_name().name() == t).map(|c| at(c, "value").to_string());
    match (g("lowerValue"), g("upperValue")) {
        (Some(a), Some(b)) => { let b = if b == "-1" { "*".to_string() } else { b }; let a = if a.is_empty() { "0".into() } else { a }; if a == b { a } else { format!("{a}..{b}") } }
        (None, Some(b)) => if b == "-1" { "*".into() } else { b },
        _ => String::new(),
    }
}

struct Ctx { ids: HashMap<String, Id>, made: Vec<Id>, pkgs: Vec<Id>, types: Vec<(Id, usize, bool, String)> }

/// Agrega el contenido de un XMI dentro de `into`. Devuelve los paquetes y los elementos creados.
pub fn import(m: &mut Model, text: &str, into: Id) -> Result<(Vec<Id>, Vec<Id>), String> {
    let opt = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    let doc = roxmltree::Document::parse_with_options(text, opt).map_err(|e| format!("El archivo XMI no se pudo leer: {e}"))?;
    let root = doc.descendants().find(|n| n.tag_name().name() == "Model" && n.children().any(|c| c.is_element())).ok_or("El archivo no contiene un modelo UML 2 (XMI 2.x).")?;
    let mut c = Ctx { ids: HashMap::new(), made: vec![], pkgs: vec![], types: vec![] };
    let p = m.add_package(if at(root, "name").is_empty() { "Importado" } else { at(root, "name") }, into);
    c.pkgs.push(p);
    walk(m, root, p, &mut c);
    // Los tipos y los conectores se resuelven al final, cuando ya existe todo.
    let clean = |s: &str| s.trim_start_matches("EAJava_").trim_start_matches("EAnone_").trim_start_matches("EACSharp_").to_string();
    for (id, i, _, t) in std::mem::take(&mut c.types) {
        let name = c.ids.get(&t).map(|x| m.name_of(*x)).unwrap_or_else(|| clean(&t));
        if let Some(a) = m.elements.get_mut(&id).and_then(|e| e.attrs.get_mut(i)) { a.ty = name }
    }
    let mut ends: HashMap<&str, N> = HashMap::new();
    for n in root.descendants() { if matches!(n.tag_name().name(), "ownedEnd" | "ownedAttribute") { ends.insert(at(n, "id"), n); } }
    let get = |c: &Ctx, s: &str| c.ids.get(s.split_whitespace().next().unwrap_or("")).copied();
    for n in root.descendants().filter(|n| n.is_element()) {
        let (tag, ty) = (n.tag_name().name(), at_type(n));
        let owner = || n.parent().and_then(|p| c.ids.get(at(p, "id")).copied());
        let child = |t: &str| { let a = at(n, t); if a.is_empty() { n.children().find(|x| x.tag_name().name() == t).map(|x| at(x, "idref")).unwrap_or("") } else { a } };
        let pair = match tag {
            "generalization" => owner().zip(get(&c, child("general"))).map(|p| ("Generalization", p)),
            "interfaceRealization" => owner().zip(get(&c, { let s = child("supplier"); if s.is_empty() { child("contract") } else { s } })).map(|p| ("Realization", p)),
            "include" => owner().zip(get(&c, child("addition"))).map(|p| ("Include", p)),
            "extend" => owner().zip(get(&c, child("extendedCase"))).map(|p| ("Extend", p)),
            _ => {
                let k = match ty { "uml:Realization" => "Realization", "uml:Usage" => "Usage", "uml:Dependency" => "Dependency", "uml:Abstraction" => "Trace", _ => "" };
                if k.is_empty() { None } else { get(&c, child("client")).zip(get(&c, child("supplier"))).map(|p| (k, p)) }
            }
        };
        if let Some((k, (a, b))) = pair { let i = m.add_connector(k, a, b); if tag == "packagedElement" { m.connectors.get_mut(&i).unwrap().name = at(n, "name").into() } continue }
        if ty == "uml:Association" {
            let mut e: Vec<N> = n.children().filter(|x| x.tag_name().name() == "memberEnd").filter_map(|x| ends.get(at(x, "idref")).copied()).collect();
            if e.len() < 2 { e = at(n, "memberEnd").split_whitespace().filter_map(|x| ends.get(x).copied()).collect() }
            if e.len() < 2 { e = n.children().filter(|x| x.tag_name().name() == "ownedEnd").collect() }
            if e.len() < 2 { continue }
            let (mut s, mut d) = (e[0], e[1]);
            // En nuestro modelo el «todo» va en el destino, y el rombo se marca en el extremo de la parte.
            if matches!(at(d, "aggregation"), "shared" | "composite") { std::mem::swap(&mut s, &mut d) }
            if let (Some(a), Some(b)) = (c.ids.get(&type_ref(s)).copied(), c.ids.get(&type_ref(d)).copied()) {
                let k = match at(s, "aggregation") { "shared" => "Aggregation", "composite" => "Composition", _ => if n.children().any(|x| x.tag_name().name() == "navigableOwnedEnd") { "DirectedAssociation" } else { "Association" } };
                let i = m.add_connector(k, a, b);
                let q = m.connectors.get_mut(&i).unwrap();
                q.name = at(n, "name").into();
                (q.src_role, q.dst_role) = (at(s, "name").into(), at(d, "name").into());
                (q.src_mult, q.dst_mult) = (mult_of(s), mult_of(d));
            }
        }
    }
    Ok((c.pkgs, c.made))
}

fn walk(m: &mut Model, n: N, parent: Id, c: &mut Ctx) {
    for x in n.children().filter(|x| x.is_element()) {
        let tag = x.tag_name().name();
        if !matches!(tag, "packagedElement" | "ownedMember" | "nestedClassifier" | "ownedBehavior" | "ownedUseCase" | "ownedComment") { continue }
        let ty = at_type(x);
        let name = at(x, "name");
        if tag == "ownedComment" {
            let body = { let b = at(x, "body"); if b.is_empty() { x.children().find(|k| k.tag_name().name() == "body").and_then(|k| k.text()).unwrap_or("") } else { b } };
            let annot = x.children().any(|k| k.tag_name().name() == "annotatedElement");
            if annot || body.is_empty() {
                if let Some(e) = m.elements.get_mut(&parent) { e.notes = body.into() } else if let Some(p) = m.packages.get_mut(&parent) { p.notes = body.into() }
            } else { let id = m.add_element("Note", "", parent); m.elements.get_mut(&id).unwrap().notes = body.into(); c.made.push(id); c.ids.insert(at(x, "id").into(), id); }
            continue;
        }
        if ty == "uml:Package" || ty == "uml:Model" {
            let in_pkg = if m.packages.contains_key(&parent) { parent } else { m.package_of(parent) };
            let id = m.add_package(name, in_pkg);
            c.ids.insert(at(x, "id").into(), id);
            c.pkgs.push(id);
            walk(m, x, id, c);
            continue;
        }
        let Some(k) = MAP.iter().find(|k| k.1 == ty).map(|k| k.0) else { continue };
        let k = x.children().find(|k| k.tag_name().name() == "Extension").and_then(|e| e.children().find(|k| k.tag_name().name() == "kind")).map(|v| at(v, "value")).filter(|v| crate::kinds::KINDS.iter().any(|z| z.key == *v)).unwrap_or(k);
        let id = m.add_element(k, name, parent);
        c.ids.insert(at(x, "id").into(), id);
        c.made.push(id);
        let mut attrs = vec![];
        let mut ops = vec![];
        for q in x.children().filter(|q| q.is_element()) {
            match q.tag_name().name() {
                "ownedLiteral" => attrs.push(Attribute { name: at(q, "name").into(), ..Default::default() }),
                // Los atributos que son extremo de una asociación ya se ven como línea.
                "ownedAttribute" if at(q, "association").is_empty() => {
                    c.types.push((id, attrs.len(), false, type_ref(q)));
                    let def = q.children().find(|z| z.tag_name().name() == "defaultValue").map(|z| at(z, "value").to_string()).unwrap_or_default();
                    attrs.push(Attribute { name: at(q, "name").into(), vis: vis_of(at(q, "visibility")), is_static: at(q, "isStatic") == "true", default: def, ..Default::default() });
                }
                "ownedOperation" => {
                    let mut o = Operation { name: at(q, "name").into(), vis: vis_of(at(q, "visibility")), is_static: at(q, "isStatic") == "true", is_abstract: at(q, "isAbstract") == "true", ..Default::default() };
                    for p in q.children().filter(|p| p.tag_name().name() == "ownedParameter") {
                        let t = type_ref(p);
                        let t = t.split_once('_').filter(|z| z.0.starts_with("EA")).map(|z| z.1.to_string()).unwrap_or(t);
                        if at(p, "direction") == "return" { o.ret = if t == "void" { String::new() } else { t } } else { o.params.push(Param { name: at(p, "name").into(), ty: t }) }
                    }
                    ops.push(o);
                }
                _ => {}
            }
        }
        let e = m.elements.get_mut(&id).unwrap();
        e.attrs = attrs;
        e.ops = ops;
        e.is_abstract = at(x, "isAbstract") == "true";
        walk(m, x, id, c);
    }
}
