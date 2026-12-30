//! Abre proyectos .qea/.qeax (SQLite) y .eap/.eapx (Access) a partir de su estructura de tablas pública.
//! Siempre se trabaja sobre una copia temporal: el archivo original no se toca.
use crate::kinds;
use crate::model::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const EXTS: &[&str] = &["qea", "qeax", "eap", "eapx", "feap"];
type Row = HashMap<String, String>;
type Tables = HashMap<String, Vec<Row>>;
const TABLES: &[&str] = &["t_package", "t_object", "t_attribute", "t_operation", "t_operationparams", "t_connector", "t_diagram", "t_diagramobjects", "t_diagramlinks", "t_objectproperties", "t_glossary", "t_objecttests"];

struct Temp(PathBuf);
impl std::ops::Drop for Temp {
    fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); }
}

pub fn open(path: &Path) -> Result<Model, String> {
    let mut head = [0u8; 20];
    let n = std::fs::File::open(path).and_then(|mut f| std::io::Read::read(&mut f, &mut head)).map_err(|e| format!("No se pudo leer el archivo: {e}"))?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let dir = Temp(std::env::temp_dir().join(format!("diagramer-{}-{stamp}", std::process::id())));
    std::fs::create_dir_all(&dir.0).map_err(|e| e.to_string())?;
    // El contenido manda sobre la extensión.
    let t = if head.starts_with(b"SQLite format 3") {
        let c = dir.0.join("copia.db");
        std::fs::copy(path, &c).map_err(|e| format!("No se pudo copiar el archivo: {e}"))?;
        for s in ["-wal", "-shm"] { let mut o = path.as_os_str().to_owned(); o.push(s); let _ = std::fs::copy(PathBuf::from(o), dir.0.join(format!("copia.db{s}"))); }
        sqlite(&c)?
    } else if n >= 19 && &head[4..19] == b"Standard Jet DB" {
        let c = dir.0.join("copia.mdb");
        std::fs::copy(path, &c).map_err(|e| format!("No se pudo copiar el archivo: {e}"))?;
        jet(&c, &dir.0)?
    } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("feap")) {
        return Err("Los proyectos .feap todavía no se pueden abrir. Guárdalo como .qea o exporta a XMI desde el programa original.".into());
    } else {
        return Err("El archivo no parece un proyecto local. Si es un acceso directo a un servidor, exporta el modelo a XMI.".into());
    };
    let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Proyecto".into());
    build(&t, &name)
}

fn sqlite(p: &Path) -> Result<Tables, String> {
    use rusqlite::types::ValueRef;
    let db = rusqlite::Connection::open(p).map_err(|e| format!("No se pudo abrir el proyecto: {e}"))?;
    let mut out = Tables::new();
    for t in TABLES {
        let Ok(mut st) = db.prepare(&format!("SELECT * FROM {t}")) else { continue };
        let cols: Vec<String> = st.column_names().iter().map(|c| c.to_lowercase()).collect();
        let mut rows = st.query([]).map_err(|e| e.to_string())?;
        let mut v = vec![];
        while let Some(r) = rows.next().map_err(|e| format!("El proyecto está dañado: {e}"))? {
            let mut m = Row::new();
            for (i, c) in cols.iter().enumerate() {
                let s = match r.get_ref(i) { Ok(ValueRef::Integer(i)) => i.to_string(), Ok(ValueRef::Real(f)) => f.to_string(), Ok(ValueRef::Text(t)) => String::from_utf8_lossy(t).to_string(), _ => continue };
                m.insert(c.clone(), s);
            }
            v.push(m);
        }
        out.insert(t.to_string(), v);
    }
    Ok(out)
}

/// Los archivos de Access se leen con el motor de 32 bits que trae Windows.
fn jet(p: &Path, dir: &Path) -> Result<Tables, String> {
    if !cfg!(windows) { return Err("Los proyectos .eap solo se pueden abrir en Windows. Usa .qea o XMI.".into()) }
    let script = r#"
$ErrorActionPreference = 'Stop'
$c = New-Object System.Data.OleDb.OleDbConnection ("Provider=Microsoft.Jet.OLEDB.4.0;Data Source=" + $env:DGM_DB)
$c.Open()
$ser = New-Object System.Web.Script.Serialization.JavaScriptSerializer
$ser.MaxJsonLength = [int]::MaxValue
$w = New-Object System.IO.StreamWriter ($env:DGM_OUT, $false, (New-Object System.Text.UTF8Encoding $false))
foreach ($t in $env:DGM_TABLES.Split(',')) {
  try { $q = $c.CreateCommand(); $q.CommandText = "SELECT * FROM [$t]"; $r = $q.ExecuteReader() } catch { continue }
  while ($r.Read()) {
    $d = New-Object 'System.Collections.Generic.Dictionary[string,object]'
    $d['#t'] = $t
    for ($i = 0; $i -lt $r.FieldCount; $i++) {
      if ($r.IsDBNull($i)) { continue }
      $v = $r.GetValue($i)
      if ($v -is [byte[]]) { continue }
      if ($v -is [bool]) { $v = [int]$v }
      $d[$r.GetName($i).ToLower()] = [Convert]::ToString($v, [Globalization.CultureInfo]::InvariantCulture)
    }
    $w.WriteLine($ser.Serialize($d))
  }
  $r.Close()
}
$w.Close(); $c.Close()
"#;
    let full = format!("Add-Type -AssemblyName System.Web.Extensions\n{script}");
    let file = dir.join("leer.ps1");
    std::fs::write(&file, full).map_err(|e| e.to_string())?;
    let out = dir.join("datos.jsonl");
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    let mut cmd = std::process::Command::new(format!("{root}\\SysWOW64\\WindowsPowerShell\\v1.0\\powershell.exe"));
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"]).arg(&file).env("DGM_DB", p).env("DGM_OUT", &out).env("DGM_TABLES", TABLES.join(","));
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; cmd.creation_flags(0x0800_0000); }
    let r = cmd.output().map_err(|e| format!("No se pudo usar el lector de Access de Windows: {e}"))?;
    if !r.status.success() { return Err(format!("No se pudo abrir el proyecto de Access. Puedes guardarlo como .qea o exportarlo a XMI. ({})", String::from_utf8_lossy(&r.stderr).lines().next().unwrap_or("").trim())) }
    let text = std::fs::read_to_string(&out).map_err(|e| e.to_string())?;
    let mut t = Tables::new();
    for l in text.lines() {
        let mut m: Row = serde_json::from_str(l).map_err(|e| e.to_string())?;
        if let Some(n) = m.remove("#t") { t.entry(n).or_default().push(m) }
    }
    Ok(t)
}

fn s<'a>(r: &'a Row, k: &str) -> &'a str { r.get(k).map(|x| x.trim()).unwrap_or("") }
fn num(r: &Row, k: &str) -> f32 { s(r, k).parse().unwrap_or(0.0) }
fn int(r: &Row, k: &str) -> i64 { s(r, k).parse::<f64>().unwrap_or(0.0) as i64 }
fn yes(r: &Row, k: &str) -> bool { !matches!(s(r, k), "" | "0" | "False" | "false") }
fn vis(t: &str) -> Vis { match t.to_lowercase().as_str() { "private" => Vis::Private, "protected" => Vis::Protected, "package" => Vis::Package, _ => Vis::Public } }
/// Las notas guardan formato con etiquetas sencillas; aquí se dejan como texto.
fn plain(t: &str) -> String {
    let mut o = String::new();
    let mut r = t;
    while let Some(i) = r.find('<') {
        o.push_str(&r[..i]);
        let tail = &r[i..];
        let is_tag = ["<b>", "</b>", "<i>", "</i>", "<u>", "</u>", "<ul>", "</ul>", "<ol>", "</ol>", "<li>", "</li>", "<sup>", "</sup>", "<sub>", "</sub>", "</font>", "</a>", "<font ", "<a "].iter().any(|x| tail.to_lowercase().starts_with(x));
        match tail.find('>').filter(|_| is_tag) { Some(e) => { if tail.starts_with("<li>") { o.push_str("• ") } r = &tail[e + 1..] } None => { o.push('<'); r = &tail[1..] } }
    }
    o.push_str(r);
    o.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&").replace("\r\n", "\n").trim().to_string()
}

fn kind_of(r: &Row) -> (&'static str, bool) {
    let st = s(r, "stereotype").to_lowercase();
    let key = |k: &str| kinds::KINDS.iter().find(|x| x.key == k).map(|x| x.key);
    // El estereotipo de un perfil dice más que el tipo base.
    let by_st = match st.as_str() {
        "table" => "Table", "view" => "View", "procedure" => "Procedure", "enumeration" => "Enumeration", "interface" => "Interface", "boundary" => "BoundaryClass", "control" => "ControlClass", "entity" => "EntityClass",
        "startevent" => "BpmnStart", "endevent" => "BpmnEnd", "intermediateevent" => "BpmnMid", "gateway" => "GatewayX", "pool" | "lane" => "Pool", "dataobject" => "DataObject", "datastore" => "DataStore",
        "block" => "Block", "constraintblock" => "ConstraintBlock", "valuetype" => "ValueType", "functional" => "FunctionalReq",
        "activity" if s(r, "object_type") == "Activity" => "BpmnTask", "device" => "Device", "executionenvironment" => "ExecutionEnvironment", "mindmaptopic" => "Topic", _ => "",
    };
    if !by_st.is_empty() { return (key(by_st).unwrap_or("Class"), true) }
    let k = match (s(r, "object_type"), int(r, "ntype")) {
        ("StateNode", 3 | 100) => "Initial", ("StateNode", 4 | 101 | 12) => "ActivityFinal", ("StateNode", 102) => "FlowFinal", ("StateNode", 5 | 15) => "History", ("StateNode", _) => "Decision",
        ("Synchronization", _) => "Fork", ("Decision" | "MergeNode", _) => "Decision", ("StateMachine", _) => "State", ("Sequence", _) => "Lifeline", ("InteractionFragment", _) => "Fragment",
        ("ActivityPartition", _) => "Partition", ("Text", _) => "Note", ("Screen", _) => "UiWindow", ("GUIElement", _) => "UiButton", ("CentralBufferNode" | "DataStore", _) => "DataStore", ("RequiredInterface", _) => "ProvidedInterface",
        ("PrimitiveType", _) => "DataType", ("Event", 0) => "SendSignal", ("Event", _) => "ReceiveSignal", ("Part" | "Port", _) => "Object",
        (t, _) => return key(t).map(|k| (k, true)).unwrap_or(("Class", matches!(t, "Entity"))),
    };
    (k, true)
}

fn conn_kind(r: &Row) -> &'static str {
    let (sub, st) = (s(r, "subtype").to_lowercase(), s(r, "stereotype").to_lowercase());
    match s(r, "connector_type") {
        "Aggregation" => if sub == "strong" || int(r, "destisaggregate") == 2 || int(r, "sourceisaggregate") == 2 { "Composition" } else { "Aggregation" },
        "Association" => if st == "fk" { "ForeignKey" } else if int(r, "destisaggregate").max(int(r, "sourceisaggregate")) == 2 { "Composition" } else if int(r, "destisaggregate").max(int(r, "sourceisaggregate")) == 1 { "Aggregation" } else if s(r, "direction") == "Source -> Destination" { "DirectedAssociation" } else { "Association" },
        "Generalization" => "Generalization", "Realisation" | "Realization" => "Realization", "NoteLink" => "NoteLink", "Nesting" => "Nesting",
        "UseCase" => if sub.starts_with("include") || st == "include" { "Include" } else if sub.starts_with("extend") || st == "extend" { "Extend" } else { "Association" },
        "Usage" => "Usage", "Abstraction" => if st == "trace" { "Trace" } else { "Dependency" }, "Deployment" => "Deployment", "CommunicationPath" => "CommunicationPath", "Assembly" | "Delegate" => "Assembly",
        "StateFlow" => "Transition", "ControlFlow" => if st == "sequenceflow" { "SequenceFlow" } else if st == "messageflow" { "MessageFlow" } else { "Flow" }, "ObjectFlow" => "ObjectFlow", "InformationFlow" => "ObjectFlow",
        "Sequence" => if s(r, "pdata4") == "1" { "Reply" } else if s(r, "pdata1") == "Asynchronous" { "AsyncMessage" } else { "Message" },
        "Dependency" => match st.as_str() { "trace" => "Trace", "satisfy" => "Satisfy", "verify" => "Verify", "include" => "Include", "extend" => "Extend", _ => "Dependency" },
        _ => "Association",
    }
}
fn diagram_kind(r: &Row) -> &'static str {
    let style = s(r, "styleex").to_lowercase();
    for (t, k) in [("bpmn2.0::choreography", "BpmnChoreo"), ("bpmn2.0::conversation", "BpmnChoreo"), ("bpmn2.0::collaboration", "BpmnCollab"), ("dmn", "Dmn"), ("cmmn", "Cmmn"), ("data flow", "DataFlow"), ("dfd", "DataFlow"), ("whiteboard", "Whiteboard"), ("roadmap", "Roadmap"), ("kanban", "Kanban"), ("wsdl", "Wsdl"), ("xsd", "Xsd"), ("entity relationship", "Erd"), ("erd", "Erd"), ("epc", "Epc"), ("strategicmodeling", "Strategy"), ("orgchart", "OrgChart"), ("sysml1.4::internalblock", "SysmlIbd"), ("internalblock", "SysmlIbd"), ("parametric", "SysmlPar"), ("flowchart", "Flowchart"), ("uaf", "Uaf"), ("soaml", "Soa"), ("spem", "Spem"), ("gml", "Geo"), ("threat", "ThreatModel")] { if style.contains(t) { return k } }
    if style.contains("bpmn") { return "Bpmn" }
    if style.contains("data modeling") || style.contains("data modelling") { return "Database" }
    if style.contains("mindmap") || style.contains("mind mapping") { return "MindMap" }
    if style.contains("archimate") { return "Archi" }
    if style.contains("sysml") && style.contains("requirement") { return "SysmlReq" }
    if style.contains("sysml") && s(r, "diagram_type") == "Logical" { return "SysmlBlock" }
    if style.contains("requirement") { return "Requirements" }
    match s(r, "diagram_type") {
        "Use Case" => "UseCase", "Activity" => "Activity", "InteractionOverview" => "InteractionOverview", "Timing" => "Timing", "CompositeStructure" => "Composite", "Statechart" => "State", "Sequence" => "Sequence", "Collaboration" => "Communication", "Component" => "Component",
        "Deployment" => "Deployment", "Object" => "Object", "Package" => "Package", "Custom" => "Requirements", "Analysis" => "Robustness", _ => "Class",
    }
}

fn build(t: &Tables, name: &str) -> Result<Model, String> {
    let empty = vec![];
    let tb = |n: &str| t.get(n).unwrap_or(&empty);
    if tb("t_package").is_empty() || !t.contains_key("t_object") { return Err("El archivo no contiene un modelo.".into()) }
    let mut m = Model::new(name);
    let root = m.root();
    m.packages.get_mut(&root).unwrap().name = name.into();
    // Cada tabla numera por su cuenta: se asignan identificadores nuevos.
    let (mut pk, mut ob, mut cn, mut dg) = (HashMap::new(), HashMap::new(), HashMap::new(), HashMap::new());
    for r in tb("t_package") { let id = m.add_package(s(r, "name"), root); m.packages.get_mut(&id).unwrap().notes = plain(s(r, "notes")); pk.insert(int(r, "package_id"), id); }
    for r in tb("t_package") { if let Some(p) = pk.get(&int(r, "parent_id")).filter(|_| int(r, "parent_id") != int(r, "package_id")) { m.packages.get_mut(&pk[&int(r, "package_id")]).unwrap().parent = *p } }
    // Un ciclo en datos dañados dejaría paquetes invisibles.
    for id in pk.values() { if !m.inside(*id, root) { m.packages.get_mut(id).unwrap().parent = root } }

    for r in tb("t_object") {
        let oid = int(r, "object_id");
        let kind = s(r, "object_type");
        let parent = *pk.get(&int(r, "package_id")).unwrap_or(&root);
        let (k, known) = kind_of(r);
        let mut nm = s(r, "name").to_string();
        // El nombre de una nota es su texto; el de los nodos sin nombre se deja vacío.
        if k == "Note" { nm.clear() } else if nm.is_empty() { nm = match k { "Initial" => "Inicio".into(), "ActivityFinal" => "Fin".into(), _ => nm } }
        let id = m.add_element(k, &nm, parent);
        let e = m.elements.get_mut(&id).unwrap();
        e.notes = plain(s(r, "note"));
        if k == "Note" && e.notes.is_empty() { e.notes = s(r, "name").into() }
        let st = s(r, "stereotype");
        e.stereotype = if !known { if st.is_empty() { kind.to_lowercase() } else { st.into() } } else if st.eq_ignore_ascii_case(kinds::kind(k).stereo) || ["startevent", "endevent", "intermediateevent", "gateway", "pool", "lane", "dataobject", "activity", "boundary", "control", "entity", "mindmaptopic", "datastore"].contains(&st.to_lowercase().as_str()) { String::new() } else { st.into() };
        e.is_abstract = yes(r, "abstract");
        e.author = s(r, "author").into();
        for (f, k) in [(&mut e.version, "version"), (&mut e.phase, "phase")] { if !s(r, k).is_empty() { *f = s(r, k).into() } }
        e.status = match s(r, "status").to_lowercase().as_str() { "approved" => "Aprobado", "implemented" => "Implementado", "validated" => "Validado", "mandatory" => "Aprobado", _ => "Propuesto" }.into();
        e.language = match s(r, "gentype") { "C#" | "csharp" => "C#", "C++" => "C++", "Python" => "Python", "PHP" => "PHP", "VBNet" | "VB.Net" => "Visual Basic", "Delphi" => "Delphi", _ => "Java" }.into();
        let c = int(r, "backcolor");
        // El color viene en orden azul-verde-rojo; -1 es «el normal».
        if c > 0 && c <= 0xFF_FFFF { e.fill = Some([(c & 255) as u8, (c >> 8 & 255) as u8, (c >> 16 & 255) as u8]) }
        if k == "Fragment" { e.stereotype = match int(r, "ntype") { 1 => "opt", 2 => "break", 3 => "par", 4 => "loop", _ => "alt" }.into() }
        ob.insert(oid, id);
    }
    // Un elemento anidado en otro; los paquetes también tienen su fila en esta tabla.
    for r in tb("t_object") {
        if let (Some(e), Some(p)) = (ob.get(&int(r, "object_id")), ob.get(&int(r, "parentid"))) { if !m.inside(*p, *e) { m.elements.get_mut(e).unwrap().parent = *p } }
    }
    let mut sorted: Vec<&Row> = tb("t_attribute").iter().collect();
    sorted.sort_by_key(|r| (int(r, "pos"), int(r, "id")));
    for r in sorted {
        let Some(e) = ob.get(&int(r, "object_id")).and_then(|i| m.elements.get_mut(i)) else { continue };
        let table = kinds::is_table(&e.kind);
        let mut ty = s(r, "type").to_string();
        if table {
            let (l, p, c) = (int(r, "length"), int(r, "precision"), int(r, "scale"));
            if !ty.contains('(') { if l > 0 { ty = format!("{ty}({l})") } else if p > 0 { ty = if c > 0 { format!("{ty}({p},{c})") } else { format!("{ty}({p})") } } }
        }
        e.attrs.push(Attribute { name: s(r, "name").into(), ty, vis: vis(s(r, "scope")), default: s(r, "default").into(), notes: plain(s(r, "notes")), is_static: !table && yes(r, "isstatic"), pk: table && yes(r, "isordered"), not_null: table && yes(r, "allowduplicates"), unique: table && yes(r, "isstatic") });
    }
    let mut params: HashMap<i64, Vec<&Row>> = HashMap::new();
    for r in tb("t_operationparams") { params.entry(int(r, "operationid")).or_default().push(r) }
    let mut sorted: Vec<&Row> = tb("t_operation").iter().collect();
    sorted.sort_by_key(|r| (int(r, "pos"), int(r, "operationid")));
    for r in sorted {
        let Some(e) = ob.get(&int(r, "object_id")).and_then(|i| m.elements.get_mut(i)) else { continue };
        // En una tabla, las «operaciones» son sus claves e índices.
        if kinds::is_table(&e.kind) { continue }
        let mut ps = params.remove(&int(r, "operationid")).unwrap_or_default();
        ps.sort_by_key(|p| int(p, "pos"));
        let ret = s(r, "type");
        // En un estado, «type» indica cuándo ocurre la acción (entry, do, exit).
        let nm = if e.kind == "State" && ["entry", "do", "exit"].contains(&ret.to_lowercase().as_str()) { format!("{} / {}", ret.to_lowercase(), s(r, "name")) } else { s(r, "name").to_string() };
        e.ops.push(Operation { name: nm, ret: if ret == "void" || e.kind == "State" { String::new() } else { ret.into() }, vis: vis(s(r, "scope")), notes: plain(s(r, "notes")), is_static: yes(r, "isstatic"), is_abstract: yes(r, "abstract"), params: ps.iter().map(|p| Param { name: s(p, "name").into(), ty: s(p, "type").into() }).collect() });
    }
    for r in tb("t_objectproperties") { if let Some(e) = ob.get(&int(r, "object_id")).and_then(|i| m.elements.get_mut(i)) { let v = s(r, "value"); e.tags.push((s(r, "property").into(), if v == "<memo>" { plain(s(r, "notes")) } else { v.into() })) } }

    for r in tb("t_diagram") {
        let p = ob.get(&int(r, "parentid")).or(pk.get(&int(r, "package_id"))).copied().unwrap_or(root);
        let id = m.add_diagram(diagram_kind(r), s(r, "name"), p);
        m.diagrams.get_mut(&id).unwrap().notes = plain(s(r, "notes"));
        dg.insert(int(r, "diagram_id"), id);
    }
    for r in tb("t_connector") {
        let (Some(a), Some(b)) = (ob.get(&int(r, "start_object_id")), ob.get(&int(r, "end_object_id"))) else { continue };
        let k = conn_kind(r);
        let id = m.add_connector(k, *a, *b);
        let c = m.connectors.get_mut(&id).unwrap();
        c.name = s(r, "name").into();
        c.notes = plain(s(r, "notes"));
        let st = s(r, "stereotype");
        if !st.is_empty() && !kinds::conn(k).text.contains(&st.to_lowercase()) && !["fk", "sequenceflow", "messageflow"].contains(&st.to_lowercase().as_str()) { c.stereotype = st.into() }
        (c.src_mult, c.dst_mult) = (s(r, "sourcecard").into(), s(r, "destcard").into());
        (c.src_role, c.dst_role) = (s(r, "sourcerole").into(), s(r, "destrole").into());
        if k == "ForeignKey" { (c.src_role, c.dst_role) = (String::new(), String::new()); if let Some((x, _)) = c.name.trim_matches(['(', ')']).split_once('=') { c.src_role = x.trim().into(); c.name.clear() } }
        match k {
            "Transition" | "Flow" | "SequenceFlow" | "ObjectFlow" => { c.guard = s(r, "pdata2").into(); if k == "Transition" && c.name.is_empty() { c.name = s(r, "pdata1").into() } }
            "Message" | "AsyncMessage" | "Reply" => if let Some(d) = dg.get(&int(r, "diagramid")) { c.seq_diagram = *d; c.seq_y = -num(r, "ptstarty") }
            _ => {}
        }
        // Aquí el «todo» siempre va en el destino.
        if matches!(k, "Aggregation" | "Composition") && int(r, "sourceisaggregate") > 0 { std::mem::swap(&mut c.src, &mut c.dst); std::mem::swap(&mut c.src_mult, &mut c.dst_mult); std::mem::swap(&mut c.src_role, &mut c.dst_role) }
        cn.insert(int(r, "connector_id"), id);
    }
    let mut objs: Vec<&Row> = tb("t_diagramobjects").iter().collect();
    // El número de secuencia más alto queda detrás.
    objs.sort_by_key(|r| std::cmp::Reverse(int(r, "sequence")));
    for r in objs {
        let (Some(d), Some(e)) = (dg.get(&int(r, "diagram_id")), ob.get(&int(r, "object_id"))) else { continue };
        let (x, y) = (num(r, "rectleft"), -num(r, "recttop"));
        let n = Node { el: *e, x, y, w: (num(r, "rectright") - x).max(8.0), h: (-num(r, "rectbottom") - y).max(6.0), ..Default::default() };
        let g = m.diagrams.get_mut(d).unwrap();
        if g.nodes.iter().all(|o| o.el != *e) { g.nodes.push(n) }
    }
    for r in tb("t_diagramlinks") {
        let (Some(d), Some(c)) = (dg.get(&int(r, "diagramid")), cn.get(&int(r, "connectorid"))) else { continue };
        let bends: Vec<(f32, f32)> = s(r, "path").split(';').filter_map(|p| { let (x, y) = p.split_once(':')?; Some((x.trim().parse().ok()?, -y.trim().parse::<f32>().ok()?)) }).collect();
        let st = s(r, "style");
        let route = if st.contains("TREE=B") { Route::Curve } else if st.contains("TREE=") || st.contains("Mode=2") { Route::Ortho } else { Route::Direct };
        let g = m.diagrams.get_mut(d).unwrap();
        if g.links.iter().all(|l| l.conn != *c) { g.links.push(LinkView { conn: *c, route, bends, hidden: yes(r, "hidden") }) }
    }
    // Los conectores que el archivo no describe para un diagrama se ven igual si sus dos extremos están ahí.
    let all: Vec<(Id, Id, Id, Id)> = m.connectors.values().map(|c| (c.id, c.src, c.dst, c.seq_diagram)).collect();
    for g in m.diagrams.values_mut() {
        let here: std::collections::HashSet<Id> = g.nodes.iter().map(|n| n.el).collect();
        let have: std::collections::HashSet<Id> = g.links.iter().map(|l| l.conn).collect();
        for (c, a, b, sd) in &all { if (*sd == 0 || *sd == g.id) && here.contains(a) && here.contains(b) && !have.contains(c) { g.links.push(LinkView { conn: *c, ..Default::default() }) } }
        if g.kind == "Sequence" {
            let low = all.iter().filter(|c| c.3 == g.id).filter_map(|c| m.connectors.get(&c.0)).map(|c| c.seq_y).fold(0.0, f32::max) + 40.0;
            for n in &mut g.nodes { if m.elements.get(&n.el).is_some_and(|e| e.kind == "Lifeline") { n.h = n.h.max(low - n.y) } }
        }
    }
    for r in tb("t_glossary") { m.glossary.push(Term { term: s(r, "term").into(), meaning: plain(s(r, "meaning")) }) }
    for r in tb("t_objecttests") { if let Some(e) = ob.get(&int(r, "object_id")) { let id = m.fresh(); m.tests.push(TestCase { id, element: *e, name: s(r, "test").into(), input: plain(s(r, "inputdata")), expected: plain(s(r, "acceptancecriteria")), result: match s(r, "status") { "Pass" => "Aprobada", "Fail" => "Fallida", _ => "Sin ejecutar" }.into(), ..Default::default() }) } }
    m.tidy();
    Ok(m)
}
