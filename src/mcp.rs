//! Servidor MCP: deja que un asistente de IA lea y modifique un proyecto por la entrada y salida estándar.
//! Cada cambio se une al archivo del disco, así la ventana abierta y el asistente pueden trabajar a la vez.
use crate::model::*;
use crate::{codegen, db, kinds, layout, publish, report, schema, script, transform, xmi};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

pub struct Server {
    pub path: Option<PathBuf>, pub m: Model, base: Model, ctx: egui::Context,
    /// Por qué no se abrió el archivo pedido. Mientras exista no se cambia nada: se perdería.
    lost: Option<String>,
}

fn sc(p: &[(&str, &str, &str)], req: &[&str]) -> Value {
    let mut o = serde_json::Map::new();
    for (n, t, d) in p { o.insert(n.to_string(), match *t {
        "id" => json!({"type": "integer", "minimum": 1, "description": d}),
        "ids" => json!({"type": "array", "items": {"type": "integer", "minimum": 1}, "description": d}),
        "objects" => json!({"type": "array", "items": {"type": "object"}, "description": d}),
        t => match t.strip_prefix("enum:") { Some(v) => json!({"type": "string", "enum": v.split('|').collect::<Vec<_>>(), "description": d}), None => json!({"type": t, "description": d}) },
    }); }
    json!({"type": "object", "properties": o, "required": req})
}
const TASK_KINDS: &str = "enum:Tarea|Defecto|Cambio|Riesgo|Problema";
/// Revisa los datos recibidos contra lo que declara la herramienta: nada desconocido o mal escrito pasa en silencio.
fn check(tool: &str, a: &Value) -> Result<(), String> {
    let all = tools();
    let Some(t) = all.iter().find(|t| t["name"] == tool) else { return Err(format!("Unknown tool: {tool}")) };
    let p = t["inputSchema"]["properties"].as_object().unwrap();
    let none = serde_json::Map::new();
    let o = match a { Value::Null => &none, Value::Object(o) => o, _ => return Err("The arguments must be an object.".into()) };
    for (k, v) in o.iter().filter(|x| !x.1.is_null()) {
        let Some(d) = p.get(k) else { return Err(format!("Unknown argument «{k}». {tool} accepts: {}", if p.is_empty() { "nothing".into() } else { p.keys().cloned().collect::<Vec<_>>().join(", ") })) };
        let whole = |v: &Value, d: &Value| { let n = v.as_i64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())); n.is_some_and(|n| d["minimum"].as_i64().is_none_or(|m| n >= m)) };
        let (ok, want) = match d["type"].as_str().unwrap_or("") {
            "string" => (v.is_string(), "a text"), "integer" => (whole(v, d), "a whole number"), "number" => (v.as_f64().is_some_and(|x| x.is_finite()), "a number"), "boolean" => (v.is_boolean(), "true or false"), "object" => (v.is_object(), "an object"),
            _ if d["items"]["type"] == "integer" => (v.as_array().is_some_and(|v| v.iter().all(|x| whole(x, &d["items"]))), "a list of ids"),
            _ => (v.is_array(), "a list"),
        };
        if !ok { return Err(format!("«{k}» must be {want}.")) }
        if let Some(e) = d["enum"].as_array() { if !e.contains(v) { return Err(format!("«{}» is not valid for {k}. Use one of: {}", v.as_str().unwrap_or(""), e.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", "))) } }
    }
    match t["inputSchema"]["required"].as_array().unwrap().iter().filter_map(|r| r.as_str()).find(|r| o.get(*r).is_none_or(|v| v.is_null())) { Some(r) => Err(format!("Missing «{r}».")), None => Ok(()) }
}
/// Figuras que se dibujan sin nombre: inicios, fines, decisiones, eventos y notas.
fn nameless(kind: &str) -> bool {
    use kinds::Shape::*;
    matches!(kinds::kind(kind).shape, Note | Initial | Final | FlowFinal | Bar | Diamond | GwX | GwO | GwPlus | EvStart | EvMid | EvEnd | Timer | Port | Square | Hourglass | ImageUi)
}
fn named(s: String, what: &str) -> Result<String, String> { if s.trim().is_empty() { Err(format!("The {what} cannot be empty.")) } else { Ok(s) } }
pub fn tools() -> Vec<Value> {
    let t = |n: &str, d: &str, ro: bool, s: Value| json!({"name": n, "description": d, "inputSchema": s, "annotations": {"readOnlyHint": ro, "destructiveHint": n.starts_with("delete_"), "openWorldHint": false}});
    let list = |v: Vec<&str>| format!("enum:{}", v.join("|"));
    let (status, level, state) = (list(kinds::STATUSES.to_vec()), list(kinds::LEVELS.to_vec()), list(crate::views::STATES.to_vec()));
    let (langs, dbs, targets) = (list(codegen::LANGS.iter().map(|l| l.0).collect()), list(codegen::DBS.to_vec()), list(transform::TARGETS.iter().map(|t| t.0).collect()));
    let (status, level, state, langs, dbs, targets) = (status.as_str(), level.as_str(), state.as_str(), langs.as_str(), dbs.as_str(), targets.as_str());
    let mut v = vec![
        t("project_info", "Summary of the open Diagramer project: file, counts, packages and diagrams with their ids. Call this first.", true, sc(&[], &[])),
        t("open_project", "Open a project file: .dgm (read and write) or .qea, .qeax, .eap, .eapx (opened as a copy; save it with save_project_as).", false, sc(&[("path", "string", "Absolute path of the file")], &["path"])),
        t("new_project", "Create a new empty .dgm project and open it. Fails if the file already exists.", false, sc(&[("path", "string", "Absolute path ending in .dgm"), ("name", "string", "Project name")], &["path", "name"])),
        t("save_project_as", "Save the open project to another new .dgm file and keep working on that one.", false, sc(&[("path", "string", "Absolute path ending in .dgm; must not exist")], &["path"])),
        t("list_types", "Element types, connector types and diagram types that can be used, with their labels.", true, sc(&[("diagram_type", "string", "Only the elements and connectors usual in this diagram type")], &[])),
        t("search", "Find elements, packages and diagrams whose name, notes, attributes or operations contain a text.", true, sc(&[("text", "string", "Text to find; empty lists everything"), ("type", "string", "Only this element type, e.g. Class"), ("limit", "integer", "Maximum results, default 100")], &[])),
        t("get_element", "Everything about one element: attributes, operations, tags, rules, scenarios, relations and diagrams.", true, sc(&[("id", "id", "Element id")], &["id"])),
        t("get_diagram", "Elements (with position and size) and relations shown in a diagram.", true, sc(&[("id", "id", "Diagram id")], &["id"])),
        t("render_diagram", "Picture (PNG) of a diagram, to look at the result.", true, sc(&[("id", "id", "Diagram id"), ("scale", "number", "Size factor from 0.3 to 3, default 1.2")], &["id"])),
        t("query_sql", "Search the model with a SELECT over t_object, t_package, t_attribute, t_operation, t_connector, t_diagram, t_diagramobjects, t_objectproperties, t_objecttests and t_task.", true, sc(&[("sql", "string", "One SELECT statement (SQLite)")], &["sql"])),
        t("create_package", "Create a package (folder).", false, sc(&[("name", "string", "Name"), ("parent", "id", "Parent package id; default the root")], &["name"])),
        t("create_element", "Create an element, optionally with its content, and optionally show it in a diagram.", false, sc(&[("type", "string", "Element type from list_types, e.g. Class"), ("name", "string", "Name"), ("package", "id", "Package id; default the root"), ("notes", "string", "Notes"), ("stereotype", "string", "Stereotype"), ("attributes", "objects", "List of {name, type, default, visibility: public|private|protected|package, pk, not_null, unique, static, notes}"), ("operations", "objects", "List of {name, params: \"a: Integer, b: String\", returns, visibility, abstract, static, notes}"), ("tags", "object", "Tagged values as {name: value}"), ("diagram", "id", "Diagram id where it should be shown")], &["type", "name"])),
        t("update_element", "Change an element. Only the given fields change; attributes, operations and tags replace the whole list.", false, sc(&[("id", "id", "Element id"), ("name", "string", "Name"), ("type", "string", "Type"), ("notes", "string", "Notes"), ("stereotype", "string", "Stereotype"), ("status", status, "Status"), ("priority", level, "Priority"), ("abstract", "boolean", "Abstract"), ("package", "id", "Move to this package"), ("attributes", "objects", "See create_element"), ("operations", "objects", "See create_element"), ("tags", "object", "See create_element")], &["id"])),
        t("connect", "Create a relation between two elements; it is shown in every diagram that has both.", false, sc(&[("type", "string", "Connector type from list_types, e.g. Association"), ("source", "id", "Source element id"), ("target", "id", "Target element id"), ("name", "string", "Name"), ("source_multiplicity", "string", "e.g. 1"), ("target_multiplicity", "string", "e.g. 0..*"), ("source_role", "string", "Role of the source end"), ("target_role", "string", "Role of the target end"), ("guard", "string", "Condition for flows and transitions"), ("notes", "string", "Notes"), ("stereotype", "string", "Stereotype"), ("diagram", "id", "For messages: the sequence diagram")], &["type", "source", "target"])),
        t("delete_item", "Delete an element, relation, diagram or package (with everything inside) from the project.", false, sc(&[("id", "id", "Id of the item")], &["id"])),
        t("create_diagram", "Create a diagram, optionally with elements already in it, arranged automatically.", false, sc(&[("type", "string", "Diagram type from list_types, e.g. Class"), ("name", "string", "Name"), ("package", "id", "Package id"), ("elements", "ids", "Element ids to show")], &["type", "name"])),
        t("add_to_diagram", "Show existing elements in a diagram, with their relations.", false, sc(&[("diagram", "id", "Diagram id"), ("elements", "ids", "Element ids")], &["diagram", "elements"])),
        t("arrange_diagram", "Arrange a diagram automatically.", false, sc(&[("id", "id", "Diagram id"), ("style", "enum:layers|side|circle|grid", "Default layers")], &["id"])),
        t("diagram_from_text", "Create a diagram from PlantUML-like text: class, interface, enum, actor, usecase, component, state, participant and arrows such as A --> B : name, A <|-- B.", false, sc(&[("text", "string", "The text"), ("name", "string", "Diagram name"), ("package", "id", "Package id")], &["text", "name"])),
        t("diagram_to_text", "Write a diagram as PlantUML or Mermaid text.", true, sc(&[("id", "id", "Diagram id"), ("format", "enum:plantuml|mermaid", "Default plantuml")], &["id"])),
        t("generate_code", "Source code of one element (or of a state machine diagram).", true, sc(&[("id", "id", "Element or state diagram id"), ("language", langs, "Language")], &["id", "language"])),
        t("import_code", "Create classes from source code: Java, C#, C++, Python, TypeScript, JavaScript, PHP, Kotlin, Go, Rust, Visual Basic or Delphi.", false, sc(&[("file_name", "string", "File name with its extension, e.g. Cliente.java"), ("code", "string", "Source code"), ("package", "id", "Package id")], &["file_name", "code"])),
        t("generate_sql", "SQL script that creates the tables of the model.", true, sc(&[("engine", dbs, "Database")], &["engine"])),
        t("import_sql", "Create tables from CREATE TABLE statements.", false, sc(&[("sql", "string", "SQL script"), ("package", "id", "Package id")], &["sql"])),
        t("transform", "Create a transformed copy of elements in a new package.", false, sc(&[("target", targets, "What to create"), ("elements", "ids", "Element ids")], &["target", "elements"])),
        t("add_task", "Add a task, defect, change or risk to the project.", false, sc(&[("title", "string", "Title"), ("kind", TASK_KINDS, "Kind"), ("state", state, "State"), ("priority", level, "Priority"), ("notes", "string", "Notes"), ("percent", "integer", "Progress from 0 to 100"), ("owner", "string", "Person in charge"), ("element", "id", "Related element id"), ("start", "integer", "Start day"), ("days", "integer", "Duration in days")], &["title"])),
        t("add_requirement_link", "Mark that an element realizes a requirement.", false, sc(&[("element", "id", "Element id"), ("requirement", "id", "Requirement id")], &["element", "requirement"])),
        t("validate_model", "Check the model and list errors and warnings.", true, sc(&[], &[])),
        t("run_script", "Run JavaScript over the model. Global `modelo` offers elementos(tipo), buscar(nombre), crearPaquete, crearElemento(tipo, nombre, paquete), crearDiagrama, relacionar(tipo, a, b), atributo(e, nombre, tipo), operacion, mostrar(diagrama, elemento, x, y), eliminar. No file or network access.", false, sc(&[("code", "string", "JavaScript")], &["code"])),
        t("export_document", "Write the whole project as a document file.", false, sc(&[("path", "string", "Absolute path of a new file ending in .pdf, .docx, .html, .rtf, .xmi or .csv; must not exist")], &["path"])),
        t("update_relation", "Change a relation. Only the given fields change.", false, sc(&[("id", "id", "Relation id"), ("type", "string", "Connector type from list_types"), ("source", "id", "New source element id"), ("target", "id", "New target element id"), ("name", "string", "Name"), ("source_multiplicity", "string", "e.g. 1"), ("target_multiplicity", "string", "e.g. 0..*"), ("source_role", "string", "Role of the source end"), ("target_role", "string", "Role of the target end"), ("guard", "string", "Condition for flows and transitions"), ("effect", "string", "Code run by simulations"), ("notes", "string", "Notes"), ("stereotype", "string", "Stereotype"), ("position", "integer", "For messages: place in the sequence, 1 is the first")], &["id"])),
        t("update_diagram", "Rename a diagram, change its notes or move it to another package.", false, sc(&[("id", "id", "Diagram id"), ("name", "string", "Name"), ("notes", "string", "Notes"), ("package", "id", "Move to this package")], &["id"])),
        t("update_package", "Rename a package, change its notes or move it inside another one.", false, sc(&[("id", "id", "Package id"), ("name", "string", "Name"), ("notes", "string", "Notes"), ("parent", "id", "Move inside this package")], &["id"])),
        t("move_in_diagram", "Move or resize an element inside a diagram. A frame moves with what it contains. The answer lists the elements it overlaps.", false, sc(&[("diagram", "id", "Diagram id"), ("element", "id", "Element id"), ("x", "number", "Left side"), ("y", "number", "Top side"), ("width", "number", "Width; never smaller than its content"), ("height", "number", "Height; never smaller than its content")], &["diagram", "element"])),
        t("remove_from_diagram", "Take elements out of a diagram without deleting them from the project. In a sequence diagram their messages are deleted.", false, sc(&[("diagram", "id", "Diagram id"), ("elements", "ids", "Element ids")], &["diagram", "elements"])),
        t("list_tasks", "Tasks, defects, changes and risks of the project with all their data.", true, sc(&[("element", "id", "Only those of this element")], &[])),
        t("update_task", "Change a task. Only the given fields change.", false, sc(&[("id", "id", "Task id"), ("title", "string", "Title"), ("kind", TASK_KINDS, "Kind"), ("state", state, "State"), ("priority", level, "Priority"), ("owner", "string", "Person in charge"), ("percent", "integer", "Progress from 0 to 100"), ("element", "integer", "Related element id; 0 for none"), ("start", "integer", "Start day"), ("days", "integer", "Duration in days"), ("notes", "string", "Notes")], &["id"])),
        t("delete_task", "Delete a task, defect, change or risk.", false, sc(&[("id", "id", "Task id")], &["id"])),
    ];
    // Primero las que solo leen, para que el asistente las vea juntas.
    v.sort_by_key(|t| t["name"] != "project_info" && t["annotations"]["readOnlyHint"] != true);
    v
}

impl Server {
    pub fn new(path: Option<PathBuf>) -> Server {
        let ctx = egui::Context::default();
        crate::ui::install_fonts(&ctx);
        // Un cuadro vacío deja listas las letras para medir y dibujar.
        for _ in 0..2 { let mut o = ctx.run_ui(Default::default(), |_| {}); o.textures_delta.clear(); }
        let mut s = Server { path: None, m: Model::new("Proyecto"), base: Model::new("Proyecto"), ctx, lost: None };
        if let Some(p) = path { if let Err(e) = s.open(&p) { let e = format!("The project file {} could not be opened: {e}", p.display()); eprintln!("{e}"); s.lost = Some(e) } }
        s
    }
    /// Lo que el asistente debe saber del archivo antes de empezar.
    fn trouble(&self) -> Option<String> {
        if let Some(e) = &self.lost { Some(format!("{e}. No changes are accepted until you open another project with open_project or create one with new_project.")) }
        else if self.path.is_none() { Some("There is no project file: changes stay in memory and are lost at the end. Use new_project, open_project or save_project_as.".into()) } else { None }
    }
    fn open(&mut self, p: &Path) -> Result<(), String> {
        let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if crate::eaproj::EXTS.contains(&ext.as_str()) { self.m = crate::eaproj::open(p)?; self.path = None } else { self.m = Model::from_json(&xmi::read_text(p)?)?; self.path = Some(p.into()) }
        self.base = self.m.clone();
        self.lost = None;
        self.heal();
        Ok(())
    }
    /// Da tamaño a las cajas que un guion antiguo dejó sin él.
    fn heal(&mut self) {
        let f = crate::app::App::sizer(&self.ctx);
        let v: Vec<Id> = self.m.diagrams.values().filter(|d| d.nodes.iter().any(|n| !(n.w > 0.0 && n.h > 0.0))).map(|d| d.id).collect();
        for d in v { layout::heal(&mut self.m, d, &f) }
    }
    /// Trae los cambios que se hayan guardado desde la ventana.
    fn refresh(&mut self) {
        if let Some(d) = self.path.as_ref().and_then(|p| std::fs::read(p).ok()).and_then(|b| Model::from_json(&String::from_utf8_lossy(&b)).ok()) { self.m = d.clone(); self.base = d; self.heal() }
    }
    fn commit(&mut self) -> Result<String, String> {
        let Some(p) = self.path.clone() else { return Ok("Not saved to a file yet: use save_project_as.".into()) };
        let (m, clash) = crate::team::save_merged(&p, &self.base, &self.m, "Asistente de IA", false)?;
        self.m = m.clone();
        self.base = m;
        Ok(if clash.is_empty() { String::new() } else { format!("Conflicts, this version was kept: {}", clash.join(", ")) })
    }
    /// Usa una herramienta; si falla, el proyecto queda como estaba.
    pub fn call(&mut self, name: &str, a: &Value) -> Result<Vec<Value>, String> {
        let back = (self.path.clone(), self.m.clone(), self.base.clone());
        let r = check(name, a).and_then(|_| match &self.lost {
            Some(_) if !["project_info", "list_types", "open_project", "new_project"].contains(&name) => Err(self.trouble().unwrap_or_default()),
            _ => self.apply(name, a),
        });
        if r.is_err() { (self.path, self.m, self.base) = back }
        r
    }
    fn apply(&mut self, name: &str, a: &Value) -> Result<Vec<Value>, String> {
        let text = |s: String| Ok(vec![json!({"type": "text", "text": s})]);
        let js = |v: Value| Ok(vec![json!({"type": "text", "text": serde_json::to_string_pretty(&v).unwrap_or_default()})]);
        let s = |k: &str| a[k].as_str().unwrap_or("").to_string();
        let id = |k: &str| a[k].as_u64().or_else(|| a[k].as_str().and_then(|x| x.parse().ok()));
        // Lista de elementos: todos tienen que existir.
        let ids = |m: &Model, k: &str| -> Result<Vec<Id>, String> {
            let v: Vec<Id> = a[k].as_array().map(|v| v.iter().filter_map(|x| x.as_u64().or_else(|| x.as_str().and_then(|t| t.trim().parse().ok()))).collect()).unwrap_or_default();
            let bad: Vec<String> = v.iter().filter(|i| !m.elements.contains_key(i)).map(|i| i.to_string()).collect();
            if bad.is_empty() { Ok(v) } else { Err(format!("There are no elements with these ids: {}. Nothing was changed.", bad.join(", "))) }
        };
        let int = |k: &str| a[k].as_i64().or_else(|| a[k].as_str().and_then(|x| x.trim().parse().ok()));
        if self.path.is_some() { self.refresh() }
        let before = self.m.clone();
        let read = tools().iter().any(|t| t["name"] == name && t["annotations"]["readOnlyHint"] == true);
        let root = self.m.root();
        let pkg = match id("package") { Some(p) if self.m.packages.contains_key(&p) => p, Some(p) => return Err(format!("There is no package with id {p}")), None => root };
        let new_file = |p: &str, ext: &[&str]| -> Result<PathBuf, String> { let q = PathBuf::from(p); let e = q.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default(); if !q.is_absolute() { Err("Use an absolute path.".into()) } else if !ext.contains(&e.as_str()) { Err(format!("The file must end in: {}", ext.join(", "))) } else if q.exists() { Err("That file already exists; choose another name.".into()) } else { Ok(q) } };
        let el = |m: &Model, k: &str| -> Result<Id, String> { let i = id(k).ok_or(format!("Missing {k}"))?; if m.elements.contains_key(&i) { Ok(i) } else { Err(format!("There is no element with id {i}")) } };
        let dg = |m: &Model, k: &str| -> Result<Id, String> { let i = id(k).ok_or(format!("Missing {k}"))?; if m.diagrams.contains_key(&i) { Ok(i) } else { Err(format!("There is no diagram with id {i}")) } };
        let sizer = crate::app::App::sizer(&self.ctx);
        let trouble = self.trouble();
        let mut notes: Vec<String> = vec![];
        let m = &mut self.m;
        if !read && id("package").is_some() && m.is_locked(pkg) { return Err(locked(m, pkg)) }
        let done: Value = match name {
            "project_info" => return js(json!({"warning": trouble, "file": self.path.as_ref().map(|p| p.display().to_string()), "name": m.name, "elements": m.elements.len(), "relations": m.connectors.len(), "tasks": m.tasks.len(), "packages": m.packages.values().map(|p| json!({"id": p.id, "path": m.path_of(p.id)})).collect::<Vec<_>>(), "diagrams": m.diagrams.values().map(|d| json!({"id": d.id, "name": d.name, "type": d.kind, "package": d.parent})).collect::<Vec<_>>()})),
            "open_project" => { let p = PathBuf::from(s("path")); self.open(&p)?; return text(format!("Opened «{}»: {} elements, {} diagrams", self.m.name, self.m.elements.len(), self.m.diagrams.len())) }
            "new_project" => { let p = new_file(&s("path"), &["dgm"])?; self.m = Model::new(&named(s("name"), "name")?); self.base = self.m.clone(); self.path = Some(p); self.commit()?; self.lost = None; return text("Project created and open".into()) }
            "save_project_as" => { let p = new_file(&s("path"), &["dgm"])?; self.path = Some(p); self.commit()?; return text("Saved; from now on this file is used".into()) }
            "list_types" => {
                let one = kinds::DIAGRAMS.iter().find(|d| d.key == s("diagram_type"));
                if one.is_none() && !s("diagram_type").is_empty() { return Err(format!("Unknown diagram type «{}». Call list_types without arguments to see them.", s("diagram_type"))) }
                return js(json!({"elements": kinds::KINDS.iter().filter(|k| one.is_none_or(|d| d.elements.contains(&k.key))).map(|k| json!([k.key, k.label])).collect::<Vec<_>>(), "connectors": kinds::CONNS.iter().filter(|k| one.is_none_or(|d| d.conns.contains(&k.key))).map(|k| json!([k.key, k.label])).collect::<Vec<_>>(), "diagrams": kinds::DIAGRAMS.iter().map(|k| json!([k.key, k.label])).collect::<Vec<_>>()}));
            }
            "search" => {
                let (q, t) = (s("text").to_lowercase(), s("type"));
                if !t.is_empty() && !kinds::KINDS.iter().any(|x| x.key == t) { return Err(format!("Unknown type «{t}». Use list_types.")) }
                let has = |x: &str| x.to_lowercase().contains(&q);
                let mut v: Vec<Value> = m.elements.values().filter(|e| (t.is_empty() || e.kind == t) && (has(&e.name) || has(&e.notes) || e.attrs.iter().any(|x| has(&x.name)) || e.ops.iter().any(|x| has(&x.name)))).map(|e| json!({"id": e.id, "type": e.kind, "name": e.name, "path": m.path_of(e.id)})).collect();
                if t.is_empty() { v.extend(m.packages.values().filter(|p| has(&p.name)).map(|p| json!({"id": p.id, "type": "Package (folder)", "name": p.name}))); v.extend(m.diagrams.values().filter(|p| has(&p.name)).map(|p| json!({"id": p.id, "type": "Diagram", "name": p.name}))) }
                let n = v.len();
                v.truncate(int("limit").unwrap_or(100).max(0) as usize);
                return js(json!({"total": n, "results": v}));
            }
            "get_element" => { let i = el(m, "id")?; let mut v = serde_json::to_value(&m.elements[&i]).unwrap_or_default(); v["path"] = json!(m.path_of(i)); v["relations"] = json!(m.connectors.values().filter(|c| c.src == i || c.dst == i).map(|c| json!({"id": c.id, "type": c.kind, "name": c.name, "source": c.src, "source_name": m.name_of(c.src), "source_multiplicity": c.src_mult, "source_role": c.src_role, "target": c.dst, "target_name": m.name_of(c.dst), "target_multiplicity": c.dst_mult, "target_role": c.dst_role, "guard": c.guard, "stereotype": c.stereotype, "notes": c.notes})).collect::<Vec<_>>()); v["diagrams"] = json!(m.diagrams.values().filter(|d| d.nodes.iter().any(|n| n.el == i)).map(|d| json!({"id": d.id, "name": d.name})).collect::<Vec<_>>()); return js(v) }
            "get_diagram" => { let i = dg(m, "id")?; let d = &m.diagrams[&i]; return js(json!({"id": i, "name": d.name, "type": d.kind, "notes": d.notes, "elements": d.nodes.iter().map(|n| json!({"id": n.el, "name": m.name_of(n.el), "type": m.el(n.el).map(|e| e.kind.clone()), "x": n.x, "y": n.y, "w": n.w, "h": n.h})).collect::<Vec<_>>(), "relations": d.links.iter().filter_map(|l| m.connectors.get(&l.conn)).map(|c| json!({"id": c.id, "type": c.kind, "name": c.name, "source": c.src, "target": c.dst})).collect::<Vec<_>>()})) }
            "render_diagram" => {
                use base64::Engine;
                let i = dg(m, "id")?;
                let png = crate::scene::svg_to_png(&report::diagram_scene(&self.ctx, m, &m.diagrams[&i]).to_svg(&m.diagrams[&i].name), a["scale"].as_f64().unwrap_or(1.2).clamp(0.3, 3.0) as f32)?;
                return Ok(vec![json!({"type": "image", "data": base64::engine::general_purpose::STANDARD.encode(png), "mimeType": "image/png"})]);
            }
            "query_sql" => { let (c, r) = db::search(m, &s("sql"))?; return js(json!({"columns": c, "rows": r})) }
            "diagram_to_text" => { let i = dg(m, "id")?; return text(if s("format") == "mermaid" { schema::mermaid(m, &m.diagrams[&i]) } else { schema::plantuml(m, &m.diagrams[&i]) }) }
            "generate_code" => { let i = id("id").ok_or("Missing id")?; let l = s("language"); if !codegen::LANGS.iter().any(|x| x.0 == l) { return Err(format!("Unknown language. Use one of: {}", codegen::LANGS.iter().map(|l| l.0).collect::<Vec<_>>().join(", "))) } if let Some(d) = m.diagrams.get(&i) { return text(transform::state_code(m, d, &l)) } let e = m.el(i).ok_or(format!("There is nothing with id {i}"))?; return text(codegen::generate(m, e, &l)) }
            "generate_sql" => { let v: Vec<Id> = m.elements.values().filter(|e| matches!(e.kind.as_str(), "Table" | "View")).map(|e| e.id).collect(); let d = s("engine"); if !codegen::DBS.contains(&d.as_str()) { return Err(format!("Unknown engine. Use one of: {}", codegen::DBS.join(", "))) } return text(codegen::ddl(m, &v, &d)) }
            "validate_model" => return js(json!(report::validate(m).into_iter().map(|(l, t, i)| json!({"level": match l { report::Level::Error => "error", report::Level::Warn => "warning", report::Level::Info => "info" }, "text": t, "id": match i { Item::Package(i) | Item::Element(i) | Item::Diagram(i) | Item::Connector(i) => i }})).collect::<Vec<_>>())),
            "export_document" => {
                let p = new_file(&s("path"), &["pdf", "docx", "html", "rtf", "xmi", "csv"])?;
                let op = report::Options { diagrams: true, details: true, glossary: true, management: true };
                let ext = p.extension().unwrap().to_string_lossy().to_lowercase();
                let b = match ext.as_str() { "pdf" => publish::pdf(m, &publish::blocks(&self.ctx, m, root, &op)), "docx" => publish::docx(m, &publish::blocks(&self.ctx, m, root, &op)), "html" => report::html(&self.ctx, m, root, &op).into_bytes(), "rtf" => report::rtf(&self.ctx, m, root, &op).into_bytes(), "xmi" => xmi::export(m).into_bytes(), _ => report::csv(m).into_bytes() };
                std::fs::write(&p, b).map_err(|e| e.to_string())?;
                return text(format!("Written: {}", p.display()));
            }
            "create_package" => { let p = id("parent").unwrap_or(root); if !m.packages.contains_key(&p) { return Err(format!("There is no package with id {p}")) } if m.is_locked(p) { return Err(locked(m, p)) } json!({"id": m.add_package(&named(s("name"), "name")?, p)}) }
            "create_element" => {
                let k = s("type");
                if !kinds::KINDS.iter().any(|x| x.key == k) { return Err(format!("Unknown type «{k}». Use list_types.")) }
                if m.is_locked(pkg) { return Err(locked(m, pkg)) }
                let i = m.add_element(&k, &s("name"), pkg);
                fill(m, i, a, true)?;
                if id("diagram").is_some() { let d = dg(m, "diagram")?; if m.is_locked(d) { return Err(locked(m, d)) } show(m, d, &[i], &sizer) }
                json!({"id": i})
            }
            "update_element" => { let i = el(m, "id")?; if m.is_locked(i) { return Err(locked(m, i)) } if id("package").is_some() && !m.move_into(Item::Element(i), pkg) { return Err("The element cannot be moved there.".into()) } fill(m, i, a, false)?; json!({"id": i, "updated": true}) }
            "connect" => {
                let (k, x, y) = (s("type"), el(m, "source")?, el(m, "target")?);
                if !kinds::CONNS.iter().any(|c| c.key == k) { return Err(format!("Unknown relation «{k}». Use list_types.")) }
                if let Some(i) = [x, y].into_iter().find(|i| m.is_locked(*i)) { return Err(locked(m, i)) }
                let msg = kinds::is_message(&k);
                let only = if msg || id("diagram").is_some() { Some(dg(m, "diagram")?) } else { None };
                if let Some(d) = only {
                    if m.is_locked(d) { return Err(locked(m, d)) }
                    if let Some(i) = [x, y].iter().find(|i| !m.diagrams[&d].nodes.iter().any(|n| n.el == **i)) { return Err(format!("«{}» is not in that diagram; use add_to_diagram first.", m.name_of(*i))) }
                }
                let c = m.add_connector(&k, x, y);
                relation(m, c, a);
                // Las demás relaciones se dibujan solas donde estén sus dos puntas.
                if let (true, Some(d)) = (msg, only) { layout::message(m, d, c) }
                json!({"id": c})
            }
            "update_relation" => {
                let c = id("id").filter(|i| m.connectors.contains_key(i)).ok_or("There is no relation with that id.")?;
                let old = m.connectors[&c].clone();
                let k = if a["type"].is_string() { s("type") } else { old.kind.clone() };
                if !kinds::CONNS.iter().any(|c| c.key == k) { return Err(format!("Unknown relation «{k}». Use list_types.")) }
                if kinds::is_message(&k) != kinds::is_message(&old.kind) { return Err("A message cannot become another kind of relation, or the other way round.".into()) }
                let x = if id("source").is_some() { el(m, "source")? } else { old.src };
                let y = if id("target").is_some() { el(m, "target")? } else { old.dst };
                if let Some(i) = [old.src, old.dst, x, y, old.seq_diagram].into_iter().find(|i| m.is_locked(*i)) { return Err(locked(m, i)) }
                if let Some(d) = m.diagrams.get(&old.seq_diagram) { if let Some(i) = [x, y].iter().find(|i| !d.nodes.iter().any(|n| n.el == **i)) { return Err(format!("«{}» is not in the diagram of that message; use add_to_diagram first.", m.name_of(*i))) } }
                let o = m.connectors.get_mut(&c).unwrap();
                (o.kind, o.src, o.dst) = (k, x, y);
                relation(m, c, a);
                if let Some(n) = int("position") {
                    if old.seq_diagram == 0 { return Err("Only messages have a position.".into()) }
                    let mut v: Vec<(f32, Id)> = m.connectors.values().filter(|c| c.seq_diagram == old.seq_diagram).map(|c| (c.seq_y, c.id)).collect();
                    v.sort_by(|a, b| a.0.total_cmp(&b.0));
                    if n < 1 || n as usize > v.len() { return Err(format!("position must be from 1 to {}.", v.len())) }
                    let ys: Vec<f32> = v.iter().map(|x| x.0).collect();
                    let mut o: Vec<Id> = v.iter().map(|x| x.1).filter(|i| *i != c).collect();
                    o.insert(n as usize - 1, c);
                    for (i, y) in o.iter().zip(ys) { m.connectors.get_mut(i).unwrap().seq_y = y }
                }
                json!({"id": c, "updated": true})
            }
            "update_diagram" => {
                let i = dg(m, "id")?;
                if m.is_locked(i) { return Err(locked(m, i)) }
                if id("package").is_some() { m.move_into(Item::Diagram(i), pkg); }
                let d = m.diagrams.get_mut(&i).unwrap();
                if a["name"].is_string() { d.name = named(s("name"), "name")? }
                if a["notes"].is_string() { d.notes = s("notes") }
                json!({"id": i, "updated": true})
            }
            "update_package" => {
                let i = id("id").filter(|i| m.packages.contains_key(i)).ok_or("There is no package with that id.")?;
                if m.is_locked(i) { return Err(locked(m, i)) }
                if let Some(p) = id("parent") {
                    if !m.packages.contains_key(&p) { return Err(format!("There is no package with id {p}")) }
                    if !m.move_into(Item::Package(i), p) { return Err(if i == root { "The root package cannot be moved." } else { "A package cannot be moved inside itself." }.into()) }
                }
                let d = m.packages.get_mut(&i).unwrap();
                if a["name"].is_string() { d.name = named(s("name"), "name")? }
                if a["notes"].is_string() { d.notes = s("notes") }
                json!({"id": i, "updated": true})
            }
            "move_in_diagram" => {
                let (d, i) = (dg(m, "diagram")?, el(m, "element")?);
                if m.is_locked(d) { return Err(locked(m, d)) }
                let Some(at) = m.diagrams[&d].nodes.iter().position(|n| n.el == i) else { return Err(format!("«{}» is not in that diagram; use add_to_diagram.", m.name_of(i))) };
                let num = |k: &str| a[k].as_f64().map(|x| x as f32);
                if ["x", "y"].iter().any(|k| num(k).is_some_and(|x| x.abs() > 100_000.0)) || ["width", "height"].iter().any(|k| num(k).is_some_and(|x| !(5.0..=20_000.0).contains(&x))) { return Err("x and y go from -100000 to 100000; width and height, from 5 to 20000.".into()) }
                let e = m.elements[&i].clone();
                let old = m.diagrams[&d].nodes[at].clone();
                let mut n = old.clone();
                (n.x, n.y, n.w, n.h) = (num("x").unwrap_or(n.x), num("y").unwrap_or(n.y), num("width").unwrap_or(n.w), num("height").unwrap_or(n.h));
                if matches!(kinds::kind(&e.kind).shape, kinds::Shape::Class | kinds::Shape::Object | kinds::Shape::Note) {
                    let w = sizer(&e, &n);
                    if n.w < w.0 || n.h < w.1 { if num("width").is_some() || num("height").is_some() { notes.push("The box was kept large enough to show its content.".into()) } (n.w, n.h) = (n.w.max(w.0), n.h.max(w.1)) }
                }
                let (dx, dy) = (n.x - old.x, n.y - old.y);
                let inside = |r: egui::Rect| kinds::is_container(&e.kind) && crate::shapes::node_rect(&old).contains_rect(r);
                let kids: Vec<Id> = m.diagrams[&d].nodes.iter().filter(|o| o.el != i && inside(crate::shapes::node_rect(o))).map(|o| o.el).collect();
                let g = m.diagrams.get_mut(&d).unwrap();
                for o in g.nodes.iter_mut().filter(|o| kids.contains(&o.el)) { o.x += dx; o.y += dy }
                g.nodes[at] = n.clone();
                let r = crate::shapes::node_rect(&n);
                let over: Vec<Value> = if kinds::is_container(&e.kind) { vec![] } else { m.diagrams[&d].nodes.iter().filter(|o| o.el != i && crate::shapes::node_rect(o).shrink(1.0).intersects(r) && m.el(o.el).is_some_and(|e| !kinds::is_container(&e.kind))).map(|o| json!({"id": o.el, "name": m.name_of(o.el)})).collect() };
                json!({"element": i, "x": n.x, "y": n.y, "w": n.w, "h": n.h, "overlaps": over})
            }
            "remove_from_diagram" => {
                let (d, v) = (dg(m, "diagram")?, ids(m, "elements")?);
                if m.is_locked(d) { return Err(locked(m, d)) }
                if let Some(i) = v.iter().find(|i| !m.diagrams[&d].nodes.iter().any(|n| n.el == **i)) { return Err(format!("«{}» is not in that diagram. Nothing was changed.", m.name_of(*i))) }
                let own = |c: &Connector| v.contains(&c.src) || v.contains(&c.dst);
                let msgs = m.connectors.values().filter(|c| c.seq_diagram == d && own(c)).count();
                let cs: Vec<Id> = m.connectors.values().filter(|c| own(c)).map(|c| c.id).collect();
                m.connectors.retain(|_, c| c.seq_diagram != d || !own(c));
                let g = m.diagrams.get_mut(&d).unwrap();
                g.nodes.retain(|n| !v.contains(&n.el));
                g.links.retain(|l| !cs.contains(&l.conn));
                json!({"id": d, "elements": g.nodes.len(), "messages_deleted": msgs})
            }
            "delete_item" => {
                let i = id("id").ok_or("Missing id")?;
                let it = if m.elements.contains_key(&i) { Item::Element(i) } else if m.connectors.contains_key(&i) { Item::Connector(i) } else if m.diagrams.contains_key(&i) { Item::Diagram(i) } else if m.packages.contains_key(&i) { Item::Package(i) } else { return Err(format!("There is nothing with id {i}")) };
                if i == root { return Err("The root package cannot be deleted.".into()) }
                if let Some(l) = m.locked_inside(i) { return Err(if l == i || m.is_locked(i) { locked(m, i) } else { format!("«{}» contains something locked: «{}». Nothing was deleted; unlock it in the window first.", m.name_of(i), m.name_of(l)) }) }
                m.delete(it);
                json!({"deleted": i})
            }
            "create_diagram" => { let k = s("type"); if !kinds::DIAGRAMS.iter().any(|d| d.key == k) { return Err(format!("Unknown diagram type «{k}». Use list_types.")) } let mut v = ids(m, "elements")?; let mut seen = std::collections::HashSet::new(); v.retain(|i| seen.insert(*i)); let d = codegen::diagram_for(m, &v, pkg, &named(s("name"), "name")?, &k, &sizer); json!({"id": d}) }
            "add_to_diagram" => { let d = dg(m, "diagram")?; if m.is_locked(d) { return Err(locked(m, d)) } let v = ids(m, "elements")?; show(m, d, &v, &sizer); json!({"id": d, "elements": m.diagrams[&d].nodes.len()}) }
            "arrange_diagram" => { let d = dg(m, "id")?; if m.is_locked(d) { return Err(locked(m, d)) } layout::grow(m, d, &|_| true, true, &sizer); layout::arrange(m, d, match s("style").as_str() { "side" => layout::Style::LayersH, "circle" => layout::Style::Circle, "grid" => layout::Style::Grid, _ => layout::Style::Layers }); json!({"id": d}) }
            "diagram_from_text" => { let d = text_diagram(m, &s("text"), &named(s("name"), "name")?, pkg, &sizer)?; json!({"diagram": d, "elements": m.diagrams[&d].nodes.iter().map(|n| json!({"id": n.el, "name": m.name_of(n.el)})).collect::<Vec<_>>()}) }
            "import_code" => { let n = s("file_name"); let x = n.rsplit_once('.').map(|x| x.1.to_lowercase()).unwrap_or_default(); if !codegen::SOURCES.contains(&x.as_str()) { return Err(format!("«{n}» cannot be read: the file name must end in one of these: .{}", codegen::SOURCES.join(", ."))) } let v = codegen::import_code(m, &[(s("file_name"), s("code"))], pkg); if v.is_empty() { return Err("No classes were found in that code.".into()) } json!({"elements": v}) }
            "import_sql" => { let v = codegen::import_ddl(m, &s("sql"), pkg); if v.is_empty() { return Err("No CREATE TABLE statements were found.".into()) } json!({"elements": v}) }
            "transform" => { let t = s("target"); if !transform::TARGETS.iter().any(|x| x.0 == t) { return Err(format!("Unknown target. Use one of: {}", transform::TARGETS.iter().map(|t| t.0).collect::<Vec<_>>().join(", "))) } let p = m.add_package(&format!("{t} (generado)"), root); let (v, k) = transform::apply(m, &ids(&before, "elements")?, &t, p); if v.is_empty() { return Err("Those elements cannot be transformed that way.".into()) } let d = codegen::diagram_for(m, &v, p, &t, k, &sizer); json!({"package": p, "diagram": d, "elements": v}) }
            "list_tasks" => { let e = if id("element").is_some() { el(m, "element")? } else { 0 }; return js(json!(m.tasks.iter().filter(|t| e == 0 || t.element == e).collect::<Vec<_>>())) }
            "add_task" | "update_task" => {
                let new = name == "add_task";
                let mut t = if new { Task { id: m.fresh(), ..Default::default() } } else { m.tasks.iter().find(|t| Some(t.id) == id("id")).cloned().ok_or("There is no task with that id; use list_tasks.")? };
                if new || a["title"].is_string() { t.title = named(s("title"), "title")? }
                for (k, f) in [("kind", &mut t.kind), ("state", &mut t.state), ("priority", &mut t.priority), ("owner", &mut t.owner), ("notes", &mut t.notes)] { if a[k].is_string() { *f = s(k) } }
                if let Some(e) = int("element") { t.element = if e == 0 && !new { 0 } else { el(m, "element")? } }
                for (k, f, lo) in [("start", &mut t.start, 0), ("days", &mut t.days, 1)] { if let Some(v) = int(k) { if !(lo..=36500).contains(&v) { return Err(format!("{k} must be from {lo} to 36500.")) } *f = v as i32 } }
                if let Some(v) = int("percent") { if !(0..=100).contains(&v) { return Err("percent must be from 0 to 100.".into()) } t.percent = v as u8 }
                let i = t.id;
                match m.tasks.iter_mut().find(|x| x.id == i) { Some(x) => *x = t, None => m.tasks.push(t) }
                if new { json!({"id": i}) } else { json!({"id": i, "updated": true}) }
            }
            "delete_task" => { let i = id("id"); let n = m.tasks.len(); m.tasks.retain(|t| Some(t.id) != i); if n == m.tasks.len() { return Err("There is no task with that id; use list_tasks.".into()) } json!({"deleted": i}) }
            "add_requirement_link" => {
                let (x, y) = (el(m, "element")?, el(m, "requirement")?);
                if !matches!(kinds::kind(&m.elements[&y].kind).shape, kinds::Shape::Requirement) && m.elements[&y].kind != "MotRequirement" { return Err(format!("«{}» is not a requirement.", m.name_of(y))) }
                match m.connectors.values().find(|c| c.kind == "Realization" && c.src == x && c.dst == y).map(|c| c.id) { Some(c) => { notes.push("That link already existed.".into()); json!({"id": c}) } None => json!({"id": m.add_connector("Realization", x, y)}) }
            }
            "run_script" => { let (n, log) = script::run(m, &s("code"), 0)?; *m = n; json!({"output": log}) }
            _ => return Err(format!("Unknown tool: {name}")),
        };
        debug_assert!(!read);
        // Los diagramas siguen mostrando lo que dice el modelo, y lo bloqueado queda como estaba.
        for d in layout::settle(&before, m, &sizer) { notes.push(format!("The diagram «{}» is locked, so the box was not enlarged there and part of its content is hidden.", m.name_of(d))) }
        if let Some(i) = before.lock_broken(m) { return Err(locked(m, i)) }
        let note = self.commit()?;
        if !note.is_empty() { notes.push(note) }
        // Los avisos van aparte para que los datos sigan siendo JSON válido.
        let mut v = vec![json!({"type": "text", "text": done.to_string()})];
        v.extend(notes.into_iter().map(|n| json!({"type": "text", "text": n})));
        Ok(v)
    }
    /// Atiende un mensaje. Las notificaciones no llevan respuesta.
    pub fn handle(&mut self, q: &Value) -> Option<Value> {
        let id = q.get("id")?.clone();
        let r: Result<Value, (i32, String)> = match q["method"].as_str().unwrap_or("") {
            "initialize" => { let v = q["params"]["protocolVersion"].as_str().filter(|v| ["2024-11-05", "2025-03-26", "2025-06-18"].contains(v)).unwrap_or("2025-06-18"); Ok(json!({"protocolVersion": v, "capabilities": {"tools": {}, "resources": {}}, "serverInfo": {"name": "diagramer", "version": env!("CARGO_PKG_VERSION")}, "instructions": format!("Read and edit a Diagramer modelling project (UML, BPMN, requirements, databases). Start with project_info. Ids are numbers. Changes are saved at once and appear in the open window.{}", self.trouble().map(|t| format!(" WARNING: {t}")).unwrap_or_default())})) }
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({"tools": tools()})),
            "tools/call" => { let n = q["params"]["name"].as_str().unwrap_or("").to_string(); let a = q["params"]["arguments"].clone(); match self.call(&n, &a) { Ok(c) => Ok(json!({"content": c, "isError": false})), Err(e) => Ok(json!({"content": [{"type": "text", "text": e}], "isError": true})) } }
            "resources/list" => { if self.path.is_some() { self.refresh() } Ok(json!({"resources": self.m.diagrams.values().map(|d| json!({"uri": format!("diagramer://diagram/{}", d.id), "name": d.name, "mimeType": "image/svg+xml"})).collect::<Vec<_>>()})) }
            "resources/read" => match q["params"]["uri"].as_str().and_then(|u| u.strip_prefix("diagramer://diagram/")).and_then(|i| i.parse::<Id>().ok()).and_then(|i| self.m.diagrams.get(&i)) { Some(d) => Ok(json!({"contents": [{"uri": q["params"]["uri"], "mimeType": "image/svg+xml", "text": report::diagram_scene(&self.ctx, &self.m, d).to_svg(&d.name)}]})), None => Err((-32002, "Resource not found".into())) },
            "resources/templates/list" => Ok(json!({"resourceTemplates": []})),
            x => Err((-32601, format!("Method not found: {x}"))),
        };
        Some(match r { Ok(v) => json!({"jsonrpc": "2.0", "id": id, "result": v}), Err((c, t)) => json!({"jsonrpc": "2.0", "id": id, "error": {"code": c, "message": t}}) })
    }
    pub fn serve(mut self) {
        let mut out = std::io::stdout();
        for l in std::io::stdin().lock().lines() {
            let Ok(l) = l else { break };
            if l.trim().is_empty() { continue }
            let r = match serde_json::from_str::<Value>(l.trim_start_matches('\u{feff}')) {
                Ok(Value::Array(v)) => { let r: Vec<Value> = v.iter().filter_map(|q| self.handle(q)).collect(); if r.is_empty() { None } else { Some(Value::Array(r)) } }
                Ok(q) => self.handle(&q),
                Err(e) => Some(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": format!("Parse error: {e}")}})),
            };
            if let Some(r) = r { if writeln!(out, "{r}").and_then(|_| out.flush()).is_err() { break } }
        }
    }
}
fn locked(m: &Model, i: Id) -> String { format!("«{}» is locked in the project; unlock it in the window first. Nothing was changed.", m.name_of(i)) }
/// Copia a una relación solo los datos recibidos.
fn relation(m: &mut Model, c: Id, a: &Value) {
    let Some(o) = m.connectors.get_mut(&c) else { return };
    for (k, f) in [("name", &mut o.name), ("source_multiplicity", &mut o.src_mult), ("target_multiplicity", &mut o.dst_mult), ("source_role", &mut o.src_role), ("target_role", &mut o.dst_role), ("guard", &mut o.guard), ("effect", &mut o.effect), ("notes", &mut o.notes), ("stereotype", &mut o.stereotype)] { if let Some(v) = a[k].as_str() { *f = v.into() } }
}
/// Revisa una lista de atributos u operaciones: todos con nombre, visibilidad conocida y sin datos mal escritos.
fn rows(a: &Value, what: &str, keys: &[&str]) -> Result<(), String> {
    for (n, x) in a[what].as_array().into_iter().flatten().enumerate() {
        let at = format!("{what}[{n}]");
        let name = match x { Value::String(s) => s.as_str(), Value::Object(o) => { if let Some(k) = o.keys().find(|k| !keys.contains(&k.as_str())) { return Err(format!("Unknown field «{k}» in {at}. Use: {}", keys.join(", "))) } x["name"].as_str().unwrap_or("") } _ => return Err(format!("{at} must be an object with a name.")) };
        if name.trim().is_empty() { return Err(format!("{at} has no name.")) }
        if let Some(v) = x.get("visibility").filter(|v| !v.is_null()) { if !["public", "private", "protected", "package"].contains(&v.as_str().unwrap_or("")) { return Err(format!("{v} is not a valid visibility in {at}. Use: public, private, protected, package")) } }
    }
    Ok(())
}
fn fill(m: &mut Model, i: Id, a: &Value, new: bool) -> Result<(), String> {
    rows(a, "attributes", &["name", "type", "default", "notes", "visibility", "pk", "not_null", "unique", "static"])?;
    rows(a, "operations", &["name", "params", "parameters", "returns", "return", "type", "notes", "visibility", "abstract", "static"])?;
    let vis = |x: &Value, d: Vis| match x["visibility"].as_str().unwrap_or("") { "public" => Vis::Public, "private" => Vis::Private, "protected" => Vis::Protected, "package" => Vis::Package, _ => d };
    let st = |x: &Value, k: &[&str]| k.iter().find_map(|k| x[*k].as_str()).unwrap_or("").to_string();
    if let Some(k) = a["type"].as_str() { if !kinds::KINDS.iter().any(|x| x.key == k) { return Err(format!("Unknown type «{k}». Use list_types.")) } }
    let e = m.elements.get_mut(&i).unwrap();
    if a["name"].as_str().is_some_and(|n| n.trim().is_empty()) && !nameless(a["type"].as_str().unwrap_or(&e.kind)) { return Err("The name cannot be empty.".into()) }
    for (k, f) in [("name", &mut e.name), ("type", &mut e.kind), ("notes", &mut e.notes), ("stereotype", &mut e.stereotype), ("status", &mut e.status), ("priority", &mut e.priority)] { if let Some(v) = a[k].as_str() { if new && k == "name" { continue } *f = v.into() } }
    if let Some(b) = a["abstract"].as_bool() { e.is_abstract = b }
    if let Some(v) = a["attributes"].as_array() { let d = if e.kind == "Table" || e.kind == "Enumeration" { Vis::Public } else { Vis::Private }; e.attrs = v.iter().map(|x| Attribute { name: x.as_str().map(|s| s.to_string()).unwrap_or_else(|| st(x, &["name"])), ty: st(x, &["type"]), default: st(x, &["default"]), notes: st(x, &["notes"]), vis: vis(x, d), pk: x["pk"] == true, not_null: x["not_null"] == true || x["pk"] == true, unique: x["unique"] == true, is_static: x["static"] == true }).collect() }
    if let Some(v) = a["operations"].as_array() { e.ops = v.iter().map(|x| Operation { name: x.as_str().map(|s| s.to_string()).unwrap_or_else(|| st(x, &["name"])), params: Operation::parse_params(&st(x, &["params", "parameters"])), ret: st(x, &["returns", "return", "type"]), notes: st(x, &["notes"]), vis: vis(x, Vis::Public), is_abstract: x["abstract"] == true, is_static: x["static"] == true }).collect() }
    if let Some(v) = a["tags"].as_object() { e.tags = v.iter().map(|(k, x)| (k.clone(), x.as_str().map(|s| s.to_string()).unwrap_or_else(|| x.to_string()))).collect() }
    Ok(())
}
/// Agrega elementos existentes debajo de lo que ya hay, sin mover nada.
pub fn show(m: &mut Model, d: Id, v: &[Id], size: &dyn Fn(&Element, &Node) -> (f32, f32)) {
    let mut y = m.diagrams[&d].nodes.iter().map(|n| n.y + n.h + 40.0).fold(50.0, f32::max);
    let (mut x, mut row) = (50.0f32, 0.0f32);
    for i in v {
        let Some(e) = m.el(*i).cloned() else { continue };
        if m.diagrams[&d].nodes.iter().any(|n| n.el == *i) { continue }
        let mut n = Node { el: *i, x, y, ..Default::default() };
        (n.w, n.h) = size(&e, &n);
        if x > 60.0 && x + n.w > 950.0 { x = 50.0; y += row + 40.0; row = 0.0; (n.x, n.y) = (x, y) }
        x += n.w + 50.0;
        row = row.max(n.h);
        m.diagrams.get_mut(&d).unwrap().nodes.push(n);
    }
    let g = &m.diagrams[&d];
    let new: Vec<LinkView> = m.connectors.values().filter(|c| layout::shows(m, g, c) && g.nodes.iter().any(|n| n.el == c.src) && g.nodes.iter().any(|n| n.el == c.dst) && !g.links.iter().any(|l| l.conn == c.id)).map(|c| LinkView { conn: c.id, route: Route::Ortho, ..Default::default() }).collect();
    m.diagrams.get_mut(&d).unwrap().links.extend(new);
}
pub fn text_diagram(m: &mut Model, t: &str, name: &str, pkg: Id, size: impl Fn(&Element, &Node) -> (f32, f32)) -> Result<Id, String> {
    let (ids, seq) = schema::from_text(m, t, pkg)?;
    let has = |k: &[&str]| ids.iter().any(|i| m.el(*i).is_some_and(|e| k.contains(&e.kind.as_str())));
    let k = if seq { "Sequence" } else if has(&["UseCase"]) { "UseCase" } else if has(&["State"]) { "State" } else if has(&["Table"]) { "Database" } else if has(&["Component", "Node"]) { "Component" } else { "Class" };
    let set: std::collections::HashSet<Id> = ids.iter().copied().collect();
    let d = codegen::diagram_for(m, &ids, pkg, name, k, size);
    if seq {
        let cs: Vec<Id> = m.connectors.values().filter(|c| c.seq_diagram == 0 && kinds::is_message(&c.kind) && set.contains(&c.src) && set.contains(&c.dst)).map(|c| c.id).collect();
        let g = m.diagrams.get_mut(&d).unwrap();
        g.links = cs.iter().map(|c| LinkView { conn: *c, ..Default::default() }).collect();
        for c in &cs { m.connectors.get_mut(c).unwrap().seq_diagram = d }
        layout::arrange(m, d, layout::Style::Layers);
    }
    Ok(d)
}
/// Ajustes que pide un programa de IA para conectarse.
pub fn config(exe: &Path, file: Option<&Path>) -> Value {
    let mut a = vec![json!("--mcp")];
    if let Some(f) = file { a.push(json!(f.display().to_string())) }
    json!({"command": exe.display().to_string(), "args": a})
}
/// Agrega la conexión a un archivo de ajustes sin perder lo que ya tenía; deja una copia del anterior.
pub fn install(cfg: &Path, exe: &Path, file: Option<&Path>) -> Result<(), String> {
    let old = std::fs::read(cfg).ok();
    let mut v: Value = match &old { Some(b) if !b.iter().all(|c| c.is_ascii_whitespace()) => serde_json::from_slice(b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(b)).map_err(|_| "El archivo de ajustes tiene un error y no se tocó.".to_string())?, _ => json!({}) };
    if !v.is_object() || v.get("mcpServers").is_some_and(|x| !x.is_object()) { return Err("El archivo de ajustes tiene una forma inesperada y no se tocó.".into()) }
    v["mcpServers"]["diagramer"] = config(exe, file);
    if let Some(d) = cfg.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())? }
    if let Some(b) = old { std::fs::write(cfg.with_extension("json.bak"), b).map_err(|e| e.to_string())? }
    std::fs::write(cfg, serde_json::to_vec_pretty(&v).unwrap_or_default()).map_err(|e| e.to_string())
}
/// Arranca el servidor como lo haría un asistente y comprueba que responda.
pub fn probe(exe: &Path, file: Option<&Path>) -> Result<String, String> {
    use std::io::BufReader;
    let mut c = db::quiet(&exe.display().to_string());
    c.arg("--mcp");
    if let Some(f) = file { c.arg(f); }
    let mut p = c.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn().map_err(|e| format!("No arrancó: {e}"))?;
    let (tx, rx) = std::sync::mpsc::channel();
    let (mut i, o) = (p.stdin.take().unwrap(), p.stdout.take().unwrap());
    std::thread::spawn(move || for l in BufReader::new(o).lines().map_while(Result::ok) { if tx.send(l).is_err() { break } });
    let r = (|| {
        for q in [json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "prueba", "version": "1"}}}), json!({"jsonrpc": "2.0", "method": "notifications/initialized"}), json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}), json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "project_info", "arguments": {}}})] { writeln!(i, "{q}").map_err(|e| e.to_string())? }
        i.flush().map_err(|e| e.to_string())?;
        let mut got = vec![];
        while got.len() < 3 { got.push(serde_json::from_str::<Value>(&rx.recv_timeout(std::time::Duration::from_secs(20)).map_err(|_| "El servidor no respondió a tiempo.")?).map_err(|e| e.to_string())?) }
        let n = got[1]["result"]["tools"].as_array().map(|a| a.len()).unwrap_or(0);
        if n == 0 || got[2]["result"]["isError"] != false || (file.is_some() && !got[2]["result"]["content"][0]["text"].as_str().unwrap_or("").contains("\"warning\": null")) { return Err("El servidor respondió, pero no pudo leer el proyecto.".to_string()) }
        Ok(format!("Funciona: respondió con {n} funciones y leyó el proyecto."))
    })();
    drop(i);
    let _ = p.kill();
    let _ = p.wait();
    r
}
