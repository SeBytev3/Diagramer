//! Documentación, listas en CSV y revisión del modelo.
use crate::kinds;
use crate::model::*;
use crate::scene::{esc, svg_to_png, Scene};
use crate::shapes;
use std::fmt::Write;

pub fn diagram_scene(ctx: &egui::Context, m: &Model, d: &Diagram) -> Scene {
    let mut s = Scene::new(ctx);
    shapes::draw_diagram(&mut s, m, d, &|_| false, None);
    s
}
pub struct Options { pub diagrams: bool, pub details: bool, pub glossary: bool, pub management: bool }

fn order(m: &Model) -> Vec<(Id, usize)> {
    fn go(k: &Children, id: Id, d: usize, v: &mut Vec<(Id, usize)>) {
        v.push((id, d));
        for c in k.packages.get(&id).into_iter().flatten() { go(k, *c, d + 1, v) }
    }
    let k = m.children_index();
    let mut v = vec![];
    for r in k.packages.get(&0).into_iter().flatten() { go(&k, *r, 0, &mut v) }
    v
}

pub fn html(ctx: &egui::Context, m: &Model, root: Id, op: &Options) -> String {
    let mut o = String::new();
    let _ = write!(o, r#"<!doctype html><html lang="es"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>{0}</title><style>
body{{font:15px/1.55 "Segoe UI",system-ui,sans-serif;color:#26262a;margin:0;display:grid;grid-template-columns:270px 1fr;background:#fbfaf7}}
nav{{position:sticky;top:0;height:100vh;overflow:auto;padding:22px;box-sizing:border-box;background:#26262a}}nav a{{color:#f3ede1;text-decoration:none;display:block;padding:3px 0}}nav a:hover{{color:#f0b366}}
main{{padding:34px 48px;max-width:1050px}}h1{{margin-top:0}}h2{{border-bottom:2px solid #c4741c;padding-bottom:4px;margin-top:44px}}h4{{margin-bottom:4px}}figure{{margin:18px 0;overflow:auto;background:#fff;border:1px solid #ddd6c8;padding:10px}}figure svg{{max-width:100%;height:auto}}figcaption{{color:#6e6a64}}
table{{border-collapse:collapse;width:100%;margin:8px 0}}td,th{{border:1px solid #ddd6c8;padding:5px 9px;text-align:left;vertical-align:top}}th{{background:#f3ede1}}.k{{color:#6e6a64;font-size:13px}}@media(max-width:800px){{body{{display:block}}nav{{position:static;height:auto}}main{{padding:20px}}}}@media print{{nav{{display:none}}body{{display:block}}}}
</style></head><body><nav>"#, esc(&m.name));
    let ps: Vec<(Id, usize)> = order(m).into_iter().filter(|p| m.inside(p.0, root)).collect();
    for (p, d) in &ps { let _ = write!(o, "<a href=\"#p{p}\" style=\"padding-left:{}px\">{}</a>", d * 14, esc(&m.packages[p].name)); }
    if op.glossary && !m.glossary.is_empty() { o.push_str("<a href=\"#g\">Glosario</a>") }
    if op.management && !m.tasks.is_empty() { o.push_str("<a href=\"#t\">Gestión</a>") }
    let _ = write!(o, "</nav><main><h1>{}</h1><p class=\"k\">Generado el {} · {} elementos · {} diagramas</p>", esc(&m.name), now_text(), m.elements.len(), m.diagrams.len());
    for (p, _) in &ps {
        let pk = &m.packages[p];
        let _ = write!(o, "<h2 id=\"p{p}\">{}</h2>", esc(&pk.name));
        if !pk.notes.is_empty() { let _ = write!(o, "<p>{}</p>", esc(&pk.notes)); }
        if op.diagrams { for d in m.diagrams.values().filter(|d| m.package_of(d.parent) == *p) {
            let _ = write!(o, "<figure>{}<figcaption>{} · {}</figcaption></figure>", diagram_scene(ctx, m, d).to_svg(&d.name), esc(&d.name), kinds::diagram(&d.kind).label);
            if !d.notes.is_empty() { let _ = write!(o, "<p>{}</p>", esc(&d.notes)); }
        } }
        if op.details { for e in m.elements.values().filter(|e| m.package_of(e.parent) == *p && listed(e)) {
            let _ = write!(o, "<h4 id=\"e{}\">{}</h4><p class=\"k\">{} · {} · versión {}</p>", e.id, esc(&e.name), kinds::label(&e.kind), esc(&e.status), esc(&e.version));
            if !e.notes.is_empty() { let _ = write!(o, "<p>{}</p>", esc(&e.notes).replace('\n', "<br>")); }
            if !e.attrs.is_empty() { o.push_str("<table><tr><th>Atributo</th><th>Tipo</th><th>Notas</th></tr>"); for a in &e.attrs { let _ = write!(o, "<tr><td>{} {}</td><td>{}</td><td>{}</td></tr>", a.vis.sign(), esc(&a.name), esc(&a.ty), esc(&a.notes)); } o.push_str("</table>") }
            if !e.ops.is_empty() { o.push_str("<table><tr><th>Operación</th><th>Notas</th></tr>"); for a in &e.ops { let _ = write!(o, "<tr><td>{} {}</td><td>{}</td></tr>", a.vis.sign(), esc(&a.signature()), esc(&a.notes)); } o.push_str("</table>") }
            let rel = relations(m, e.id);
            if !rel.is_empty() { o.push_str("<table><tr><th>Relación</th><th>Con</th></tr>"); for (k, x, id) in rel { let _ = write!(o, "<tr><td>{}</td><td><a href=\"#e{id}\">{}</a></td></tr>", esc(&k), esc(&x)); } o.push_str("</table>") }
        } }
    }
    if op.glossary && !m.glossary.is_empty() { o.push_str("<h2 id=\"g\">Glosario</h2><table>"); for t in &m.glossary { let _ = write!(o, "<tr><th>{}</th><td>{}</td></tr>", esc(&t.term), esc(&t.meaning)); } o.push_str("</table>") }
    if op.management && !m.tasks.is_empty() { o.push_str("<h2 id=\"t\">Gestión del proyecto</h2><table><tr><th>Título</th><th>Tipo</th><th>Estado</th><th>Responsable</th><th>Avance</th></tr>"); for t in &m.tasks { let _ = write!(o, "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{} %</td></tr>", esc(&t.title), esc(&t.kind), esc(&t.state), esc(&t.owner), t.percent); } o.push_str("</table>") }
    o.push_str("</main></body></html>");
    o
}
fn listed(e: &Element) -> bool {
    !e.name.is_empty() && !matches!(e.kind.as_str(), "Initial" | "ActivityFinal" | "FlowFinal" | "Fork" | "Note")
}
pub fn relations(m: &Model, id: Id) -> Vec<(String, String, Id)> {
    m.connectors.values().filter(|c| c.src == id || c.dst == id).map(|c| {
        let out = c.src == id;
        let o = if out { c.dst } else { c.src };
        (format!("{} {}", if out { "→" } else { "←" }, kinds::conn_label(&c.kind)), m.name_of(o), o)
    }).collect()
}

fn rt(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        match c { '\\' | '{' | '}' => { o.push('\\'); o.push(c) } '\n' => o.push_str("\\line "), c if c.is_ascii() => o.push(c),
            c => { let mut b = [0u16; 2]; for u in c.encode_utf16(&mut b) { let _ = write!(o, "\\u{}?", *u as i16); } } }
    }
    o
}
/// Documento que abren Word y LibreOffice.
pub fn rtf(ctx: &egui::Context, m: &Model, root: Id, op: &Options) -> String {
    let mut o = String::from("{\\rtf1\\ansi\\deff0{\\fonttbl{\\f0 Segoe UI;}}{\\colortbl;\\red38\\green38\\blue42;\\red110\\green106\\blue100;}\\paperw12240\\paperh15840\\margl1200\\margr1200\\f0\\fs22\n");
    let _ = writeln!(o, "{{\\fs48\\b {}\\par}}{{\\cf2 Generado el {}\\par}}\\par", rt(&m.name), now_text());
    for (p, d) in order(m).into_iter().filter(|p| m.inside(p.0, root)) {
        let pk = &m.packages[&p];
        let _ = writeln!(o, "{{\\pard\\outlinelevel{}\\sb300\\sa80\\fs{}\\b {}\\par}}", d.min(8), 36 - d.min(5) * 3, rt(&pk.name));
        if !pk.notes.is_empty() { let _ = writeln!(o, "{}\\par", rt(&pk.notes)); }
        if op.diagrams { for d in m.diagrams.values().filter(|d| m.package_of(d.parent) == p) {
            let sc = diagram_scene(ctx, m, d);
            let b = sc.bounds().expand(20.0);
            if let Ok(png) = svg_to_png(&sc.to_svg(&d.name), 1.6) {
                // El ancho útil de la página es de 9840 twips.
                let w = (b.width() * 15.0).min(9840.0);
                let mut hexs = String::with_capacity(png.len() * 2);
                for x in png { let _ = write!(hexs, "{x:02x}"); }
                let _ = writeln!(o, "{{\\pard\\qc{{\\pict\\pngblip\\picwgoal{:.0}\\pichgoal{:.0} {hexs}}}\\par}}{{\\pard\\qc\\cf2\\fs18 {}\\par}}", w, w * b.height() / b.width(), rt(&d.name));
            }
        } }
        if op.details { for e in m.elements.values().filter(|e| m.package_of(e.parent) == p && listed(e)) {
            let _ = writeln!(o, "{{\\pard\\sb160\\b {}\\par}}{{\\cf2\\fs18 {} \\u183? {}\\par}}", rt(&e.name), rt(kinds::label(&e.kind)), rt(&e.status));
            if !e.notes.is_empty() { let _ = writeln!(o, "{}\\par", rt(&e.notes)); }
            for a in &e.attrs { let _ = writeln!(o, "{{\\pard\\li360\\fs20 {} {}: {}\\par}}", a.vis.sign(), rt(&a.name), rt(&a.ty)); }
            for a in &e.ops { let _ = writeln!(o, "{{\\pard\\li360\\fs20 {} {}\\par}}", a.vis.sign(), rt(&a.signature())); }
            for (k, x, _) in relations(m, e.id) { let _ = writeln!(o, "{{\\pard\\li360\\fs18\\cf2 {}: {}\\par}}", rt(&k), rt(&x)); }
        } }
    }
    if op.glossary && !m.glossary.is_empty() { o.push_str("{\\pard\\outlinelevel0\\sb300\\fs36\\b Glosario\\par}"); for t in &m.glossary { let _ = writeln!(o, "{{\\b {}}}: {}\\par", rt(&t.term), rt(&t.meaning)); } }
    if op.management && !m.tasks.is_empty() { let _ = writeln!(o, "{{\\pard\\outlinelevel0\\sb300\\fs36\\b {}\\par}}", rt("Gestión del proyecto")); for t in &m.tasks { let _ = writeln!(o, "{} ({}, {}, {} %)\\par", rt(&t.title), rt(&t.state), rt(&t.owner), t.percent); } }
    o.push('}');
    o
}

fn q(s: &str) -> String {
    // Una celda que empieza como fórmula se neutraliza para que la hoja de cálculo no la ejecute.
    let s = if s.starts_with(['=', '+', '-', '@']) { format!("'{s}") } else { s.to_string() };
    format!("\"{}\"", s.replace('"', "\"\""))
}
pub fn csv(m: &Model) -> String {
    let mut o = String::from("\u{feff}Nombre,Tipo,Estereotipo,Paquete,Estado,Prioridad,Versión,Autor,Notas\r\n");
    for e in m.elements.values().filter(|e| !e.name.is_empty()) {
        let v = [&e.name, kinds::label(&e.kind), &e.stereotype, &m.name_of(m.package_of(e.id)), &e.status, &e.priority, &e.version, &e.author, &e.notes].map(q);
        let _ = write!(o, "{}\r\n", v.join(","));
    }
    o
}
fn parse_csv(s: &str) -> Vec<Vec<String>> {
    let first = s.lines().next().unwrap_or("");
    let sep = if first.matches(';').count() > first.matches(',').count() { ';' } else { ',' };
    let (mut rows, mut row, mut cell, mut inq) = (vec![], vec![], String::new(), false);
    let mut it = s.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = it.next() {
        if inq { if c == '"' { if it.peek() == Some(&'"') { cell.push('"'); it.next(); } else { inq = false } } else { cell.push(c) } }
        else if c == '"' { inq = true } else if c == sep { row.push(std::mem::take(&mut cell)) }
        else if c == '\n' { row.push(std::mem::take(&mut cell)); rows.push(std::mem::take(&mut row)) }
        else if c != '\r' { cell.push(c) }
    }
    if !cell.is_empty() || !row.is_empty() { row.push(cell); rows.push(row) }
    rows
}
/// Columnas: Nombre y, si están, Tipo, Notas, Estado, Prioridad y Estereotipo.
pub fn import_csv(m: &mut Model, s: &str, pkg: Id) -> Result<Vec<Id>, String> {
    let rows = parse_csv(s);
    let head: Vec<String> = rows.first().ok_or("El archivo está vacío.")?.iter().map(|x| x.trim().to_lowercase()).collect();
    let col = |n: &[&str]| head.iter().position(|h| n.contains(&h.as_str()));
    let name = col(&["nombre", "name"]).ok_or("Falta la columna «Nombre».")?;
    let (ty, no, st, pr, se) = (col(&["tipo", "type"]), col(&["notas", "notes"]), col(&["estado", "status"]), col(&["prioridad", "priority"]), col(&["estereotipo", "stereotype"]));
    let mut out = vec![];
    for r in &rows[1..] {
        let g = |i: Option<usize>| i.and_then(|i| r.get(i)).map(|s| s.trim().to_string()).unwrap_or_default();
        let n = g(Some(name));
        if n.is_empty() { continue }
        let t = g(ty).to_lowercase();
        let k = kinds::KINDS.iter().find(|k| k.label.to_lowercase() == t || k.key.to_lowercase() == t).map(|k| k.key).unwrap_or("Requirement");
        let id = m.add_element(k, &n, pkg);
        let e = m.elements.get_mut(&id).unwrap();
        e.notes = g(no);
        e.stereotype = g(se);
        if !g(st).is_empty() { e.status = g(st) }
        if !g(pr).is_empty() { e.priority = g(pr) }
        out.push(id);
    }
    Ok(out)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Level { Error, Warn, Info }

pub fn validate(m: &Model) -> Vec<(Level, String, Item)> {
    let mut v = vec![];
    for e in m.elements.values() {
        let it = Item::Element(e.id);
        let l = kinds::label(&e.kind);
        if e.name.trim().is_empty() && !matches!(e.kind.as_str(), "Note" | "Initial" | "ActivityFinal" | "FlowFinal" | "Fork" | "Decision" | "History" | "GatewayX" | "GatewayO" | "GatewayPlus" | "BpmnMid" | "ProvidedInterface") { v.push((Level::Warn, format!("{l} sin nombre"), it)) }
        if kinds::has_features(&e.kind) && !e.name.is_empty() && m.elements.values().any(|o| o.id < e.id && o.parent == e.parent && o.kind == e.kind && o.name == e.name) { v.push((Level::Error, format!("Nombre repetido en el mismo paquete: {}", e.name), it)) }
        for (i, a) in e.attrs.iter().enumerate() { if e.attrs[..i].iter().any(|b| b.name == a.name) { v.push((Level::Error, format!("{}: atributo repetido «{}»", e.name, a.name), it)) } }
        if e.kind == "Interface" && !e.attrs.is_empty() { v.push((Level::Info, format!("La interfaz {} tiene atributos", e.name), it)) }
        if e.kind == "Table" && !e.attrs.iter().any(|a| a.pk) { v.push((Level::Warn, format!("La tabla {} no tiene clave primaria", e.name), it)) }
        if e.kind.contains("Req") && !m.connectors.values().any(|c| c.dst == e.id && matches!(c.kind.as_str(), "Realization" | "Satisfy")) { v.push((Level::Warn, format!("Requisito sin nada que lo realice: {}", e.name), it)) }
        if e.kind == "UseCase" && !m.connectors.values().any(|c| c.src == e.id || c.dst == e.id) { v.push((Level::Warn, format!("Caso de uso sin conexiones: {}", e.name), it)) }
        if e.kind == "Class" && !e.is_abstract && e.ops.iter().any(|o| o.is_abstract) { v.push((Level::Error, format!("{} tiene operaciones abstractas pero no es abstracta", e.name), it)) }
        // Ciclos de herencia
        let (mut cur, mut n) = (m.parents_by(e.id, "Generalization"), 0);
        while let Some(p) = cur.pop() { if p == e.id { v.push((Level::Error, format!("Herencia circular en {}", e.name), it)); break } cur.extend(m.parents_by(p, "Generalization")); n += 1; if n > 500 { break } }
    }
    for c in m.connectors.values() {
        let it = Item::Connector(c.id);
        let (Some(a), Some(b)) = (m.el(c.src), m.el(c.dst)) else { continue };
        if c.kind == "Realization" && b.kind == "Class" && a.kind == "Class" { v.push((Level::Info, format!("{} realiza a {}, que no es una interfaz", a.name, b.name), it)) }
        if matches!(c.kind.as_str(), "Transition" | "Flow" | "SequenceFlow") && matches!(b.kind.as_str(), "Initial" | "BpmnStart") { v.push((Level::Error, "Un flujo no puede entrar en un inicio".to_string(), it)) }
        if matches!(c.kind.as_str(), "Transition" | "Flow" | "SequenceFlow") && matches!(a.kind.as_str(), "ActivityFinal" | "BpmnEnd") { v.push((Level::Error, "Un flujo no puede salir de un fin".to_string(), it)) }
    }
    for d in m.diagrams.values() {
        if d.nodes.is_empty() { v.push((Level::Info, format!("Diagrama vacío: {}", d.name), Item::Diagram(d.id))) }
        if matches!(d.kind.as_str(), "State" | "Activity" | "Bpmn") && !d.nodes.is_empty() && !d.nodes.iter().any(|n| m.el(n.el).is_some_and(|e| matches!(e.kind.as_str(), "Initial" | "BpmnStart"))) { v.push((Level::Warn, format!("{} no tiene un punto de inicio", d.name), Item::Diagram(d.id))) }
    }
    v.sort_by_key(|x| match x.0 { Level::Error => 0, Level::Warn => 1, Level::Info => 2 });
    v
}
