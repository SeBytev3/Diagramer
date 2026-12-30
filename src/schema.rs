//! Esquemas XSD, WSDL y JSON, y diagramas escritos como texto (PlantUML y Mermaid).
use crate::codegen::{fields, ident};
use crate::kinds;
use crate::model::*;
use crate::scene::esc;
use std::collections::HashMap;
use std::fmt::Write;

fn like_class(e: &Element) -> bool { matches!(e.kind.as_str(), "Class" | "DataType" | "Block" | "EntityClass" | "XsdComplex" | "Interface" | "Signal" | "WsMessage") && !e.name.is_empty() }
fn xsd_type(m: &Model, t: &str) -> String {
    let k = match t.to_lowercase().as_str() { "string" | "str" | "text" | "" => "string", "integer" | "int" => "int", "long" => "long", "decimal" | "money" => "decimal", "double" | "float" | "real" => "double", "boolean" | "bool" => "boolean", "date" => "date", "datetime" => "dateTime", _ => "" };
    if !k.is_empty() { return format!("xs:{k}") }
    if m.elements.values().any(|e| e.name == t) { ident(t) } else { "xs:string".into() }
}
pub fn xsd(m: &Model, ids: &[Id]) -> String {
    let mut o = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xs:schema xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" elementFormDefault=\"qualified\">\n");
    let es: Vec<&Element> = ids.iter().filter_map(|i| m.el(*i)).collect();
    for e in es.iter().filter(|e| matches!(e.kind.as_str(), "Enumeration" | "XsdSimple") && !e.name.is_empty()) {
        let _ = writeln!(o, "  <xs:simpleType name=\"{}\">\n    <xs:restriction base=\"xs:string\">", esc(&ident(&e.name)));
        for a in &e.attrs { let _ = writeln!(o, "      <xs:enumeration value=\"{}\"/>", esc(&a.name)); }
        o.push_str("    </xs:restriction>\n  </xs:simpleType>\n");
    }
    for e in es.iter().filter(|e| like_class(e)) {
        let base = m.parents_by(e.id, "Generalization").first().map(|p| ident(&m.name_of(*p)));
        let _ = writeln!(o, "  <xs:element name=\"{0}\" type=\"{0}\"/>\n  <xs:complexType name=\"{0}\"{1}>", esc(&ident(&e.name)), if e.is_abstract { " abstract=\"true\"" } else { "" });
        if !e.notes.is_empty() { let _ = writeln!(o, "    <xs:annotation><xs:documentation>{}</xs:documentation></xs:annotation>", esc(&e.notes)); }
        let p = if let Some(b) = &base { let _ = writeln!(o, "    <xs:complexContent>\n    <xs:extension base=\"{}\">", esc(b)); "      " } else { "    " };
        let _ = writeln!(o, "{p}<xs:sequence>");
        for f in fields(m, e) {
            let (t, many) = match f.ty.strip_suffix("[]") { Some(t) => (t.to_string(), true), None => (f.ty.clone(), false) };
            let _ = writeln!(o, "{p}  <xs:element name=\"{}\" type=\"{}\"{}/>", esc(&f.name), esc(&xsd_type(m, &t)), if many { " minOccurs=\"0\" maxOccurs=\"unbounded\"" } else { "" });
        }
        let _ = writeln!(o, "{p}</xs:sequence>");
        if base.is_some() { o.push_str("    </xs:extension>\n    </xs:complexContent>\n") }
        o.push_str("  </xs:complexType>\n");
    }
    o + "</xs:schema>\n"
}
pub fn import_xsd(m: &mut Model, s: &str, pkg: Id) -> Result<Vec<Id>, String> {
    let d = roxmltree::Document::parse(s).map_err(|e| format!("El archivo no es XML válido: {e}"))?;
    let root = d.root_element();
    if root.tag_name().name() != "schema" { return Err("El archivo no es un esquema XSD.".into()) }
    let local = |t: &str| t.rsplit(':').next().unwrap_or(t).to_string();
    let std = |t: &str| match local(t).as_str() { "string" | "normalizedString" | "token" | "anyURI" | "ID" => "String".into(), "int" | "integer" | "short" | "positiveInteger" | "nonNegativeInteger" => "Integer".into(), "long" => "Long".into(), "decimal" => "Decimal".into(), "double" | "float" => "Double".into(), "boolean" => "Boolean".into(), "date" => "Date".into(), "dateTime" => "DateTime".into(), o => o.to_string() };
    let mut ids: HashMap<String, Id> = HashMap::new();
    let mut out = vec![];
    let mut todo = vec![];
    for n in root.children().filter(|n| n.is_element()) {
        let Some(name) = n.attribute("name") else { continue };
        let inner = if n.tag_name().name() == "element" { n.children().find(|c| matches!(c.tag_name().name(), "complexType" | "simpleType")) } else { Some(n) };
        let Some(body) = inner else { continue };
        match body.tag_name().name() {
            "simpleType" => {
                let id = m.add_element("Enumeration", name, pkg);
                let e = m.elements.get_mut(&id).unwrap();
                e.attrs = body.descendants().filter(|x| x.tag_name().name() == "enumeration").filter_map(|x| x.attribute("value")).map(|v| Attribute { name: v.into(), ..Default::default() }).collect();
                if e.attrs.is_empty() { e.kind = "XsdSimple".into() }
                ids.insert(name.into(), id);
                out.push(id);
            }
            "complexType" | "group" => { let id = m.add_element("XsdComplex", name, pkg); m.elements.get_mut(&id).unwrap().is_abstract = body.attribute("abstract") == Some("true"); ids.insert(name.into(), id); out.push(id); todo.push((id, body)) }
            _ => {}
        }
    }
    for (id, body) in todo {
        if let Some(b) = body.descendants().find(|x| x.tag_name().name() == "extension").and_then(|x| x.attribute("base")) { if let Some(p) = ids.get(&local(b)) { m.add_connector("Generalization", id, *p); } }
        if let Some(t) = body.descendants().find(|x| x.tag_name().name() == "documentation").and_then(|x| x.text()) { m.elements.get_mut(&id).unwrap().notes = t.trim().into() }
        for x in body.descendants().filter(|x| matches!(x.tag_name().name(), "element" | "attribute") && *x != body) {
            let Some(n) = x.attribute("name").or(x.attribute("ref")) else { continue };
            let t = x.attribute("type").or(x.attribute("ref")).unwrap_or("xs:string");
            let many = x.attribute("maxOccurs").is_some_and(|v| v != "1" && v != "0");
            if let Some(to) = ids.get(&local(t)).copied().filter(|t| m.el(*t).is_some_and(|e| e.kind == "XsdComplex")) {
                let c = m.add_connector("DirectedAssociation", id, to);
                let c = m.connectors.get_mut(&c).unwrap();
                c.dst_role = local(n);
                c.dst_mult = format!("{}..{}", x.attribute("minOccurs").unwrap_or("1"), if many { "*" } else { "1" }).replace("1..1", "1");
            } else { m.elements.get_mut(&id).unwrap().attrs.push(Attribute { name: local(n), ty: format!("{}{}", std(t), if many { "[]" } else { "" }), ..Default::default() }) }
        }
    }
    if out.is_empty() { Err("El esquema no define tipos con nombre.".into()) } else { Ok(out) }
}
pub fn json_schema(m: &Model, ids: &[Id]) -> String {
    let mut defs = serde_json::Map::new();
    for e in ids.iter().filter_map(|i| m.el(*i)) {
        if e.kind == "Enumeration" { defs.insert(ident(&e.name), serde_json::json!({"enum": e.attrs.iter().map(|a| a.name.clone()).collect::<Vec<_>>()})); continue }
        if !like_class(e) { continue }
        let mut props = serde_json::Map::new();
        for f in fields(m, e) {
            let (t, many) = match f.ty.strip_suffix("[]") { Some(t) => (t.to_string(), true), None => (f.ty.clone(), false) };
            let x = xsd_type(m, &t);
            let v = match x.strip_prefix("xs:") { Some("int" | "long") => serde_json::json!({"type": "integer"}), Some("decimal" | "double") => serde_json::json!({"type": "number"}), Some("boolean") => serde_json::json!({"type": "boolean"}), Some("date") => serde_json::json!({"type": "string", "format": "date"}), Some("dateTime") => serde_json::json!({"type": "string", "format": "date-time"}), Some(_) => serde_json::json!({"type": "string"}), None => serde_json::json!({"$ref": format!("#/$defs/{x}")}) };
            props.insert(f.name.clone(), if many { serde_json::json!({"type": "array", "items": v}) } else { v });
        }
        let own = serde_json::json!({"type": "object", "properties": props});
        let sup: Vec<_> = m.parents_by(e.id, "Generalization").iter().map(|p| serde_json::json!({"$ref": format!("#/$defs/{}", ident(&m.name_of(*p)))})).collect();
        defs.insert(ident(&e.name), if sup.is_empty() { own } else { serde_json::json!({"allOf": sup.into_iter().chain([own]).collect::<Vec<_>>()}) });
    }
    serde_json::to_string_pretty(&serde_json::json!({"$schema": "https://json-schema.org/draft/2020-12/schema", "$defs": defs})).unwrap_or_default()
}
/// WSDL 1.1 a partir de una interfaz: cada operación se vuelve un par de mensajes.
pub fn wsdl(m: &Model, e: &Element) -> String {
    let n = ident(&e.name);
    let ns = format!("urn:diagramer:{n}");
    let mut o = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<definitions name=\"{n}\" targetNamespace=\"{ns}\" xmlns=\"http://schemas.xmlsoap.org/wsdl/\" xmlns:tns=\"{ns}\" xmlns:soap=\"http://schemas.xmlsoap.org/wsdl/soap/\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\">\n");
    let t = |t: &str| { let x = xsd_type(m, t); if x.starts_with("xs:") { x } else { "xs:anyType".into() } };
    for p in &e.ops {
        let q = ident(&p.name);
        let _ = writeln!(o, "  <message name=\"{q}Request\">");
        for a in &p.params { let _ = writeln!(o, "    <part name=\"{}\" type=\"{}\"/>", esc(&ident(&a.name)), t(&a.ty)); }
        let _ = writeln!(o, "  </message>\n  <message name=\"{q}Response\">");
        if !p.ret.is_empty() { let _ = writeln!(o, "    <part name=\"return\" type=\"{}\"/>", t(&p.ret)); }
        o.push_str("  </message>\n");
    }
    let _ = writeln!(o, "  <portType name=\"{n}PortType\">");
    for p in &e.ops { let q = ident(&p.name); let _ = writeln!(o, "    <operation name=\"{q}\"><input message=\"tns:{q}Request\"/><output message=\"tns:{q}Response\"/></operation>"); }
    let _ = writeln!(o, "  </portType>\n  <binding name=\"{n}Binding\" type=\"tns:{n}PortType\">\n    <soap:binding style=\"rpc\" transport=\"http://schemas.xmlsoap.org/soap/http\"/>");
    for p in &e.ops { let q = ident(&p.name); let _ = writeln!(o, "    <operation name=\"{q}\"><soap:operation soapAction=\"{ns}#{q}\"/><input><soap:body use=\"literal\" namespace=\"{ns}\"/></input><output><soap:body use=\"literal\" namespace=\"{ns}\"/></output></operation>"); }
    let _ = write!(o, "  </binding>\n  <service name=\"{n}\">\n    <port name=\"{n}Port\" binding=\"tns:{n}Binding\"><soap:address location=\"http://localhost/{n}\"/></port>\n  </service>\n</definitions>\n");
    o
}

// ---- Texto ----
const ARROWS: &[(&str, &str, bool)] = &[("<|--", "Generalization", true), ("<|..", "Realization", true), ("--|>", "Generalization", false), ("..|>", "Realization", false), ("*--", "Composition", true), ("--*", "Composition", false), ("o--", "Aggregation", true), ("--o", "Aggregation", false), ("..>", "Dependency", false), ("<..", "Dependency", true), ("-->", "DirectedAssociation", false), ("<--", "DirectedAssociation", true), ("->", "DirectedAssociation", false), ("--", "Association", false), ("..", "NoteLink", false)];
/// Escribe un diagrama en PlantUML.
pub fn plantuml(m: &Model, d: &Diagram) -> String {
    let mut o = format!("@startuml\ntitle {}\n", d.name);
    let al = |i: Id| format!("E{i}");
    let nm = |e: &Element| m.name_of(e.id).replace('"', "'").replace('\n', " ");
    if d.kind == "Sequence" {
        for n in &d.nodes { if let Some(e) = m.el(n.el).filter(|e| e.kind.contains("ifeline") || e.kind == "Actor") { let _ = writeln!(o, "{} \"{}\" as {}", if e.kind.contains("Actor") { "actor" } else { "participant" }, nm(e), al(e.id)); } }
        let mut v: Vec<&Connector> = m.connectors.values().filter(|c| c.seq_diagram == d.id).collect();
        v.sort_by(|a, b| a.seq_y.total_cmp(&b.seq_y));
        for c in v { let _ = writeln!(o, "{} {} {} : {}", al(c.src), match c.kind.as_str() { "Reply" => "-->", "AsyncMessage" => "->>", _ => "->" }, al(c.dst), crate::shapes::conn_text(c)); }
        return o + "@enduml\n";
    }
    let state = matches!(d.kind.as_str(), "State" | "Activity" | "Bpmn");
    for e in d.nodes.iter().filter_map(|n| m.el(n.el)) {
        let (a, n) = (al(e.id), nm(e));
        if e.kind == "Note" { let _ = writeln!(o, "note \"{}\" as {a}", e.notes.replace('"', "'").replace('\n', "\\n")); continue }
        if state { if !matches!(e.kind.as_str(), "Initial" | "BpmnStart" | "ActivityFinal" | "BpmnEnd") { let _ = writeln!(o, "state \"{n}\" as {a}{}", if e.kind == "Decision" || e.kind.starts_with("Gateway") { " <<choice>>" } else { "" }); } continue }
        let k = match e.kind.as_str() { "Interface" => "interface", "Enumeration" => "enum", "Actor" => "actor", "UseCase" => "usecase", "Component" => "component", "Node" | "Device" | "ExecutionEnvironment" => "node", "Artifact" => "artifact", "Package" => "package", "DataStore" => "database", _ if kinds::has_features(&e.kind) => "class", _ => "rectangle" };
        let _ = write!(o, "{}{k} \"{n}\" as {a}", if e.is_abstract && k == "class" { "abstract " } else { "" });
        if matches!(k, "class" | "interface" | "enum") && !(e.attrs.is_empty() && e.ops.is_empty()) {
            o.push_str(" {\n");
            for x in &e.attrs { let _ = writeln!(o, "  {}", crate::shapes::attr_text(e, x)); }
            for x in &e.ops { let _ = writeln!(o, "  {} {}", x.vis.sign(), x.signature()); }
            o.push('}');
        }
        o.push('\n');
    }
    for c in d.links.iter().filter_map(|l| m.connectors.get(&l.conn)) {
        let t = crate::shapes::conn_text(c);
        let t = if t.is_empty() { t } else { format!(" : {t}") };
        if state {
            let end = |i: Id| match m.el(i).map(|e| e.kind.as_str()) { Some("Initial" | "BpmnStart" | "ActivityFinal" | "BpmnEnd") => "[*]".into(), _ => al(i) };
            let _ = writeln!(o, "{} --> {}{t}", end(c.src), end(c.dst));
        } else {
            let a = match c.kind.as_str() { "Generalization" => "--|>", "Realization" => "..|>", "Composition" => "--*", "Aggregation" => "--o", "NoteLink" => "..", "Association" => "--", _ if kinds::conn(&c.kind).dashed => "..>", _ => "-->" };
            let q = |s: &str| if s.is_empty() { String::new() } else { format!(" \"{s}\"") };
            let _ = writeln!(o, "{}{} {a}{} {}{t}", al(c.src), q(&c.src_mult), q(&c.dst_mult), al(c.dst));
        }
    }
    o + "@enduml\n"
}
pub fn mermaid(m: &Model, d: &Diagram) -> String {
    let al = |i: Id| format!("E{i}");
    let nm = |i: Id| m.name_of(i).replace(['"', '\n'], " ");
    let mut o = String::new();
    match d.kind.as_str() {
        "Sequence" => {
            o.push_str("sequenceDiagram\n");
            for n in &d.nodes { if m.el(n.el).is_some_and(|e| e.kind.contains("ifeline")) { let _ = writeln!(o, "  participant {} as {}", al(n.el), nm(n.el)); } }
            let mut v: Vec<&Connector> = m.connectors.values().filter(|c| c.seq_diagram == d.id).collect();
            v.sort_by(|a, b| a.seq_y.total_cmp(&b.seq_y));
            for c in v { let _ = writeln!(o, "  {}{}{}: {}", al(c.src), if c.kind == "Reply" { "-->>" } else { "->>" }, al(c.dst), crate::shapes::conn_text(c)); }
        }
        "Class" | "Database" | "Composite" | "SysmlBlock" => {
            o.push_str("classDiagram\n");
            for e in d.nodes.iter().filter_map(|n| m.el(n.el)).filter(|e| e.kind != "Note") {
                let _ = writeln!(o, "  class {}[\"{}\"] {{", al(e.id), nm(e.id));
                for a in &e.attrs { let _ = writeln!(o, "    {}{} {}", a.vis.sign(), a.ty, a.name); }
                for a in &e.ops { let _ = writeln!(o, "    {}{}({}) {}", a.vis.sign(), a.name, a.params.iter().map(|p| p.name.clone()).collect::<Vec<_>>().join(", "), a.ret); }
                o.push_str("  }\n");
            }
            for c in d.links.iter().filter_map(|l| m.connectors.get(&l.conn)).filter(|c| c.kind != "NoteLink") { let q = |s: &str| if s.is_empty() { String::new() } else { format!("\"{}\" ", s.replace('"', "'")) }; let t = c.name.replace('\n', " "); let _ = writeln!(o, "  {} {}{} {}{}{}", al(c.src), q(&c.src_mult), match c.kind.as_str() { "Generalization" => "--|>", "Realization" => "..|>", "Composition" => "--*", "Aggregation" => "--o", "Dependency" | "Usage" | "Trace" => "..>", "Association" => "--", _ => "-->" }, q(&c.dst_mult), al(c.dst), if t.is_empty() { t } else { format!(" : {t}") }); }
        }
        _ => {
            o.push_str("flowchart TD\n");
            for e in d.nodes.iter().filter_map(|n| m.el(n.el)) { let t = if e.kind == "Note" { e.notes.replace(['"', '\n'], " ") } else { nm(e.id) }; let (a, b) = match e.kind.as_str() { "Decision" | "FcDecision" | "GatewayX" | "GatewayPlus" | "GatewayO" => ("{\"", "\"}"), "Initial" | "ActivityFinal" | "BpmnStart" | "BpmnEnd" | "UseCase" => ("([\"", "\"])"), _ => ("[\"", "\"]") }; let _ = writeln!(o, "  {}{a}{t}{b}", al(e.id)); }
            for c in d.links.iter().filter_map(|l| m.connectors.get(&l.conn)) { let t = crate::shapes::conn_text(c).replace(['"', '|'], " "); let _ = writeln!(o, "  {} -->{} {}", al(c.src), if t.is_empty() { String::new() } else { format!("|\"{t}\"|") }, al(c.dst)); }
        }
    }
    o
}
/// Lee texto con la notación habitual de clases, casos de uso y secuencias. Devuelve (elementos, es una secuencia, mensajes).
pub fn from_text(m: &mut Model, s: &str, pkg: Id) -> Result<(Vec<Id>, bool), String> {
    let mut ids: HashMap<String, Id> = HashMap::new();
    let mut out: Vec<Id> = vec![];
    let mut open: Option<Id> = None;
    let seq = s.lines().any(|l| l.trim_start().starts_with("participant ")) || (s.contains("->") && !s.lines().any(|l| ["class ", "interface ", "abstract ", "enum ", "usecase ", "component ", "state ", "node ", "table "].iter().any(|k| l.trim_start().starts_with(k)) || l.contains("|>") || l.contains("<|") || l.contains("-->") && l.contains("[*]")) && s.lines().any(|l| l.contains("->") && l.contains(':')));
    let mut y = 90.0;
    let clean = |t: &str| t.trim().trim_matches('"').trim().to_string();
    fn get(m: &mut Model, ids: &mut HashMap<String, Id>, out: &mut Vec<Id>, n: &str, kind: &str, pkg: Id) -> Id {
        if let Some(i) = ids.get(n) { return *i }
        let (k, t) = if n.starts_with('(') && n.ends_with(')') { ("UseCase", n.trim_matches(['(', ')'])) } else if n.starts_with(':') && n.ends_with(':') { ("Actor", n.trim_matches(':')) } else { (kind, n) };
        let i = m.add_element(k, t, pkg);
        ids.insert(n.into(), i);
        out.push(i);
        i
    }
    let base = if seq { "Lifeline" } else { "Class" };
    for raw in s.lines() {
        let l = raw.trim();
        if l.is_empty() || l.starts_with(['\'', '@', '#']) || l.starts_with("//") || l.starts_with("title") || l.starts_with("skinparam") || l.starts_with("hide ") || l == "{" { if let (Some(id), true) = (open, l.starts_with('#')) { member(m, id, l) } continue }
        if l.starts_with('}') { open = None; continue }
        if let Some(id) = open { member(m, id, l); continue }
        let (abs, l) = match l.strip_prefix("abstract ") { Some(r) => (true, r.trim()), None => (false, l) };
        const DECL: &[(&str, &str)] = &[("class ", "Class"), ("interface ", "Interface"), ("enum ", "Enumeration"), ("actor ", "Actor"), ("usecase ", "UseCase"), ("component ", "Component"), ("node ", "Node"), ("participant ", "Lifeline"), ("table ", "Table"), ("entity ", "EntityClass"), ("state ", "State"), ("database ", "DataStore"), ("package ", "Package"), ("artifact ", "Artifact"), ("rectangle ", "FcProcess")];
        let decl = DECL.iter().find_map(|(p, k)| l.strip_prefix(p).map(|r| (*k, r))).or_else(|| abs.then_some(("Class", l)));
        if let Some((k, rest)) = decl {
            let k = if k == "Actor" && seq { "ActorLifeline" } else { k };
            let brace = rest.trim_end().ends_with('{');
            let r = rest.trim_end().trim_end_matches('{').trim();
            let (r, st) = match r.split_once("<<") { Some((a, b)) => (a.trim(), b.trim_end_matches(">>").trim().to_string()), None => (r, String::new()) };
            let (n, alias) = match r.split_once(" as ") { Some((a, b)) => if b.trim().starts_with('"') { (clean(b), clean(a)) } else { (clean(a), clean(b)) }, None => { let n = clean(r); (n.clone(), n) } };
            let (n, sup) = match n.split_once(" extends ") { Some((a, b)) => (a.trim().to_string(), Some(b.trim().to_string())), None => (n, None) };
            let key = if sup.is_some() { n.clone() } else { alias };
            let id = get(m, &mut ids, &mut out, &key, k, pkg);
            let e = m.elements.get_mut(&id).unwrap();
            e.kind = k.into(); e.name = n; e.is_abstract |= abs; e.stereotype = st;
            if let Some(p) = sup { let q = get(m, &mut ids, &mut out, &p, k, pkg); m.add_connector("Generalization", id, q); }
            if brace { open = Some(id) }
            continue;
        }
        let (body, label) = match l.split_once(" : ") { Some((a, b)) => (a.trim(), b.trim().to_string()), None => (l, String::new()) };
        // Se busca la flecha más a la izquierda y, si empatan, la más larga.
        let Some((at, a)) = ARROWS.iter().filter_map(|a| body.find(a.0).map(|i| (i, a))).min_by_key(|x| (x.0, std::cmp::Reverse(x.1.0.len()))) else { continue };
        let (left, mut right) = (body[..at].trim(), body[at + a.0.len()..].trim());
        if right.starts_with('>') { right = right[1..].trim() }
        // También se acepta «A -> B: mensaje», sin espacio antes de los dos puntos.
        let mut label = label;
        if label.is_empty() && !right.starts_with(':') { if let Some((a, b)) = right.split_once(':') { label = b.trim().into(); right = a.trim() } }
        let split = |t: &str, end: bool| -> (String, String) { let t = t.trim(); if end { if let Some(r) = t.strip_suffix('"') { if let Some(i) = r.rfind('"') { if i > 0 { return (clean(&r[..i]), r[i + 1..].to_string()) } } } } else if let Some(r) = t.strip_prefix('"') { if let Some(i) = r.find('"') { if !r[i + 1..].trim().is_empty() { return (clean(&r[i + 1..]), r[..i].to_string()) } } } (clean(t), String::new()) };
        let ((x, xm), (y2, ym)) = (split(left, true), split(right, false));
        if x.is_empty() || y2.is_empty() { return Err(format!("No se entiende esta línea: {l}")) }
        let state = x == "[*]" || y2 == "[*]" || ids.values().any(|i| m.el(*i).is_some_and(|e| e.kind == "State"));
        let kind = if state { "State" } else { base };
        let end = |m: &mut Model, ids: &mut HashMap<String, Id>, out: &mut Vec<Id>, n: &str, first: bool| if n == "[*]" { let i = get(m, ids, out, if first { "[inicio]" } else { "[fin]" }, if first { "Initial" } else { "ActivityFinal" }, pkg); m.elements.get_mut(&i).unwrap().name = if first { "Inicio" } else { "Fin" }.into(); i } else { get(m, ids, out, n, kind, pkg) };
        let (p, q) = (end(m, &mut ids, &mut out, &x, true), end(m, &mut ids, &mut out, &y2, false));
        let k = if state { "Transition" } else if seq { if a.0.contains("--") || a.0.contains("..") { "Reply" } else { "Message" } } else { a.1 };
        let c = if a.2 && !seq { m.add_connector(k, q, p) } else { m.add_connector(k, p, q) };
        let c = m.connectors.get_mut(&c).unwrap();
        (c.src_mult, c.dst_mult) = if a.2 && !seq { (ym, xm) } else { (xm, ym) };
        c.name = label;
        if seq { y += 42.0; c.seq_y = y }
    }
    if out.is_empty() { return Err("No se encontró nada que dibujar. Prueba con: class Cliente, o Cliente --> Pedido : hace".into()) }
    Ok((out, seq))
}
fn member(m: &mut Model, id: Id, l: &str) {
    let e = m.elements.get_mut(&id).unwrap();
    let l = l.trim().trim_end_matches([',', ';']);
    if e.kind == "Enumeration" { e.attrs.push(Attribute { name: l.into(), ..Default::default() }); return }
    let (st, l) = if let Some(r) = l.strip_prefix("{static}") { (true, r.trim()) } else { (false, l) };
    let (vis, r) = match l.chars().next() { Some('+') => (Vis::Public, &l[1..]), Some('-') => (Vis::Private, &l[1..]), Some('#') => (Vis::Protected, &l[1..]), Some('~') => (Vis::Package, &l[1..]), _ => (if e.kind == "Interface" { Vis::Public } else { Vis::Private }, l) };
    let r = r.trim();
    if let (Some(a), Some(b)) = (r.find('('), r.rfind(')')) {
        e.ops.push(Operation { name: r[..a].trim().into(), params: Operation::parse_params(&r[a + 1..b]), ret: r[b + 1..].trim().trim_start_matches(':').trim().into(), vis, is_static: st, ..Default::default() });
    } else {
        let (n, t) = r.split_once(':').unwrap_or((r, ""));
        let (t, d) = t.split_once('=').unwrap_or((t, ""));
        let pk = n.trim().starts_with("PK ");
        e.attrs.push(Attribute { name: n.trim().trim_start_matches("PK ").into(), ty: t.trim().into(), default: d.trim().into(), vis, is_static: st, pk, not_null: pk, ..Default::default() });
    }
}
