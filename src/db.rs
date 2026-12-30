//! Búsquedas del modelo con SQL y conexión a bases de datos reales (SQLite y ODBC).
use crate::codegen;
use crate::model::*;
use rusqlite::{params, types::ValueRef, Connection};
use std::collections::BTreeMap;

pub type Table = (Vec<String>, Vec<Vec<String>>);
const LIMIT: usize = 2000;

fn select(c: &Connection, sql: &str) -> Result<Table, String> {
    let mut st = c.prepare(sql).map_err(|e| e.to_string())?;
    let cols: Vec<String> = st.column_names().iter().map(|s| s.to_string()).collect();
    if cols.is_empty() { let n = st.execute([]).map_err(|e| e.to_string())?; return Ok((vec!["Resultado".into()], vec![vec![format!("{n} filas cambiadas")]])) }
    let mut rows = st.query([]).map_err(|e| e.to_string())?;
    let mut v = vec![];
    while let Some(r) = rows.next().map_err(|e| e.to_string())? {
        v.push((0..cols.len()).map(|i| match r.get_ref(i) { Ok(ValueRef::Integer(i)) => i.to_string(), Ok(ValueRef::Real(f)) => f.to_string(), Ok(ValueRef::Text(t)) => String::from_utf8_lossy(t).to_string(), Ok(ValueRef::Blob(b)) => format!("({} bytes)", b.len()), _ => String::new() }).collect());
        if v.len() >= LIMIT { break }
    }
    Ok((cols, v))
}
/// Una sola consulta de lectura. Ante la duda responde que no.
pub fn reads_only(sql: &str) -> bool {
    let s = sql.trim().trim_end_matches(';').to_uppercase();
    (s.starts_with("SELECT") || s.starts_with("WITH")) && !s.contains(';')
        && !s.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| matches!(w, "INSERT" | "UPDATE" | "DELETE" | "DROP" | "ALTER" | "CREATE" | "TRUNCATE" | "MERGE" | "INTO" | "EXEC" | "EXECUTE" | "CALL" | "GRANT" | "REVOKE"))
}
/// Busca en el modelo con SQL. Las tablas usan los nombres habituales de los repositorios de modelado.
pub fn search(m: &Model, sql: &str) -> Result<Table, String> {
    if !reads_only(sql) { return Err("Las búsquedas empiezan con SELECT.".into()) }
    let mut c = Connection::open_in_memory().map_err(|e| e.to_string())?;
    (|| -> rusqlite::Result<()> {
        let t = c.transaction()?;
        t.execute_batch("CREATE TABLE t_package(Package_ID INTEGER, Name TEXT, Parent_ID INTEGER, Notes TEXT);
CREATE TABLE t_object(Object_ID INTEGER, Object_Type TEXT, Name TEXT, Alias TEXT, Stereotype TEXT, Package_ID INTEGER, ParentID INTEGER, Status TEXT, Priority TEXT, Difficulty TEXT, Author TEXT, Version TEXT, Phase TEXT, Note TEXT, GenType TEXT, Abstract INTEGER, Keywords TEXT);
CREATE TABLE t_attribute(Object_ID INTEGER, Name TEXT, Type TEXT, Scope TEXT, [Default] TEXT, Notes TEXT);
CREATE TABLE t_operation(Object_ID INTEGER, Name TEXT, Type TEXT, Scope TEXT, Params TEXT, Notes TEXT);
CREATE TABLE t_connector(Connector_ID INTEGER, Connector_Type TEXT, Name TEXT, Stereotype TEXT, Start_Object_ID INTEGER, End_Object_ID INTEGER, SourceCard TEXT, DestCard TEXT, Notes TEXT);
CREATE TABLE t_diagram(Diagram_ID INTEGER, Diagram_Type TEXT, Name TEXT, Package_ID INTEGER, Notes TEXT);
CREATE TABLE t_diagramobjects(Diagram_ID INTEGER, Object_ID INTEGER, RectLeft REAL, RectTop REAL, Width REAL, Height REAL);
CREATE TABLE t_objectproperties(Object_ID INTEGER, Property TEXT, Value TEXT);
CREATE TABLE t_objectconstraint(Object_ID INTEGER, [Constraint] TEXT, ConstraintType TEXT, Status TEXT, Notes TEXT);
CREATE TABLE t_objecttests(Object_ID INTEGER, Test TEXT, Status TEXT);
CREATE TABLE t_task(Task_ID INTEGER, Name TEXT, Type TEXT, Status TEXT, Owner TEXT, PercentComplete INTEGER, Object_ID INTEGER);")?;
        for p in m.packages.values() { t.execute("INSERT INTO t_package VALUES(?,?,?,?)", params![p.id as i64, p.name, p.parent as i64, p.notes])?; }
        for e in m.elements.values() {
            let id = e.id as i64;
            t.execute("INSERT INTO t_object VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)", params![id, e.kind, e.name, e.alias, e.stereotype, m.package_of(e.id) as i64, e.parent as i64, e.status, e.priority, e.difficulty, e.author, e.version, e.phase, e.notes, e.language, e.is_abstract, e.keywords])?;
            for a in &e.attrs { t.execute("INSERT INTO t_attribute VALUES(?,?,?,?,?,?)", params![id, a.name, a.ty, a.vis.label(), a.default, a.notes])?; }
            for o in &e.ops { t.execute("INSERT INTO t_operation VALUES(?,?,?,?,?,?)", params![id, o.name, o.ret, o.vis.label(), o.params_text(), o.notes])?; }
            for x in &e.tags { t.execute("INSERT INTO t_objectproperties VALUES(?,?,?)", params![id, x.0, x.1])?; }
            for r in &e.rules { t.execute("INSERT INTO t_objectconstraint VALUES(?,?,?,?,?)", params![id, r.name, r.kind, r.state, r.text])?; }
        }
        for k in m.connectors.values() { t.execute("INSERT INTO t_connector VALUES(?,?,?,?,?,?,?,?,?)", params![k.id as i64, k.kind, k.name, k.stereotype, k.src as i64, k.dst as i64, k.src_mult, k.dst_mult, k.notes])?; }
        for d in m.diagrams.values() {
            t.execute("INSERT INTO t_diagram VALUES(?,?,?,?,?)", params![d.id as i64, d.kind, d.name, m.package_of(d.parent) as i64, d.notes])?;
            for n in &d.nodes { t.execute("INSERT INTO t_diagramobjects VALUES(?,?,?,?,?,?)", params![d.id as i64, n.el as i64, n.x, n.y, n.w, n.h])?; }
        }
        for x in &m.tests { t.execute("INSERT INTO t_objecttests VALUES(?,?,?)", params![x.element as i64, x.name, x.result])?; }
        for x in &m.tasks { t.execute("INSERT INTO t_task VALUES(?,?,?,?,?,?,?)", params![x.id as i64, x.title, x.kind, x.state, x.owner, x.percent, x.element as i64])?; }
        t.commit()
    })().map_err(|e| e.to_string())?;
    select(&c, sql)
}
pub const SEARCHES: &[(&str, &str)] = &[
    ("Elementos sin notas", "SELECT Object_ID, Name, Object_Type FROM t_object WHERE Note = '' AND Name <> '' ORDER BY Name"),
    ("Elementos que no están en ningún diagrama", "SELECT o.Object_ID, o.Name, o.Object_Type FROM t_object o LEFT JOIN t_diagramobjects d ON d.Object_ID = o.Object_ID WHERE d.Object_ID IS NULL"),
    ("Clases con más atributos", "SELECT o.Object_ID, o.Name, COUNT(*) AS Atributos FROM t_object o JOIN t_attribute a ON a.Object_ID = o.Object_ID GROUP BY o.Object_ID ORDER BY Atributos DESC"),
    ("Requisitos por estado", "SELECT Status, COUNT(*) AS Total FROM t_object WHERE Object_Type LIKE '%Req%' GROUP BY Status"),
    ("Elementos más conectados", "SELECT o.Object_ID, o.Name, COUNT(*) AS Relaciones FROM t_object o JOIN t_connector c ON o.Object_ID IN (c.Start_Object_ID, c.End_Object_ID) GROUP BY o.Object_ID ORDER BY Relaciones DESC LIMIT 20"),
    ("Pruebas que no pasan", "SELECT t.Object_ID, o.Name, t.Test, t.Status FROM t_objecttests t JOIN t_object o ON o.Object_ID = t.Object_ID WHERE t.Status <> 'Aprobada'"),
];

/// Ejecuta un programa sin mostrar una ventana negra.
pub fn quiet(p: &str) -> std::process::Command {
    #[allow(unused_mut)]
    let mut c = std::process::Command::new(p);
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    c
}

/// `sqlite:ruta` o una cadena de conexión ODBC.
fn odbc(conn: &str, script: &str, sql: &str) -> Result<serde_json::Value, String> {
    if !cfg!(windows) { return Err("La conexión ODBC solo funciona en Windows.".into()) }
    let ps = format!("$ErrorActionPreference='Stop';[Console]::OutputEncoding=[Text.Encoding]::UTF8;$c=New-Object System.Data.Odbc.OdbcConnection $env:DG_CONN;$c.ConnectionTimeout=15;$c.Open();try{{{script}}}finally{{$c.Close()}}");
    // La cadena y la consulta viajan aparte del guion, así nada de su contenido se ejecuta.
    let o = quiet("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", &ps]).env("DG_CONN", conn).env("DG_SQL", sql).output().map_err(|e| e.to_string())?;
    if !o.status.success() {
        let e = String::from_utf8_lossy(&o.stderr);
        return Err(format!("La base de datos respondió: {}", e.lines().map(|l| l.trim()).find(|l| !l.is_empty()).unwrap_or("no se pudo conectar")));
    }
    let t = String::from_utf8_lossy(&o.stdout);
    let t = t.trim().trim_start_matches('\u{feff}');
    if t.is_empty() { return Ok(serde_json::json!({"c": [], "r": []})) }
    serde_json::from_str(t).map_err(|e| format!("Respuesta inesperada de la base de datos: {e}"))
}
fn table(v: &serde_json::Value) -> Table {
    let list = |v: &serde_json::Value| -> Vec<String> { v.as_array().map(|a| a.iter().map(|x| match x { serde_json::Value::String(s) => s.clone(), serde_json::Value::Null => String::new(), o => o.to_string() }).collect()).unwrap_or_default() };
    (list(&v["c"]), v["r"].as_array().map(|a| a.iter().map(list).collect()).unwrap_or_default())
}
const PS_QUERY: &str = "$k=$c.CreateCommand();$k.CommandText=$env:DG_SQL;$k.CommandTimeout=60;$r=$k.ExecuteReader();$cols=@();for($i=0;$i -lt $r.FieldCount;$i++){$cols+=$r.GetName($i)};$rows=New-Object System.Collections.ArrayList;while($rows.Count -lt 2000 -and $r.Read()){$x=@();for($i=0;$i -lt $r.FieldCount;$i++){$x+=[string]$r.GetValue($i)};[void]$rows.Add($x)};if($cols.Count -eq 0){$cols=@('Resultado');[void]$rows.Add(@([string]$r.RecordsAffected+' filas cambiadas'))};ConvertTo-Json -Compress -Depth 4 @{c=@($cols);r=@($rows)}";
pub fn query(conn: &str, sql: &str) -> Result<Table, String> {
    if let Some(p) = conn.strip_prefix("sqlite:") {
        if !std::path::Path::new(p).exists() { return Err("Ese archivo no existe.".into()) }
        return select(&Connection::open(p).map_err(|e| e.to_string())?, sql);
    }
    Ok(table(&odbc(conn, PS_QUERY, sql)?))
}
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Col { pub name: String, pub ty: String, pub pk: bool, pub not_null: bool, pub fk: Option<(String, String)> }
pub type Schema = BTreeMap<String, Vec<Col>>;
/// Lee las tablas de una base real, sin cambiar nada en ella.
pub fn schema(conn: &str) -> Result<Schema, String> {
    let mut s = Schema::new();
    if let Some(p) = conn.strip_prefix("sqlite:") {
        let c = Connection::open_with_flags(p, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|e| format!("No se pudo abrir: {e}"))?;
        let names = select(&c, "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'")?.1;
        for n in names.into_iter().flatten() {
            let q = n.replace('"', "\"\"");
            let fk = select(&c, &format!("PRAGMA foreign_key_list(\"{q}\")"))?.1;
            let cols = select(&c, &format!("PRAGMA table_info(\"{q}\")"))?.1.into_iter().map(|r| Col { fk: fk.iter().find(|f| f[3] == r[1]).map(|f| (f[2].clone(), f[4].clone())), name: r[1].clone(), ty: r[2].clone(), not_null: r[3] == "1" || r[5] != "0", pk: r[5] != "0" }).collect();
            s.insert(n, cols);
        }
        return Ok(s);
    }
    let one = |t: &str, cols: &str| format!("$t=$c.GetSchema('{t}');$n=@({cols});$rows=New-Object System.Collections.ArrayList;foreach($x in $t.Rows){{$y=@();foreach($k in $n){{if($t.Columns.Contains($k)){{$y+=[string]$x[$k]}}else{{$y+=''}}}};[void]$rows.Add($y)}};ConvertTo-Json -Compress -Depth 4 @{{c=@($n);r=@($rows)}}");
    let ts: std::collections::HashSet<(String, String)> = table(&odbc(conn, &one("Tables", "'TABLE_NAME','TABLE_SCHEM','TABLE_TYPE'"), "")?).1.into_iter().filter(|r| r[2].is_empty() || r[2] == "TABLE").filter(|r| !matches!(r[1].to_lowercase().as_str(), "sys" | "information_schema" | "pg_catalog")).map(|r| (r[0].clone(), r[1].clone())).collect();
    for r in table(&odbc(conn, &one("Columns", "'TABLE_NAME','TABLE_SCHEM','COLUMN_NAME','TYPE_NAME','COLUMN_SIZE','NULLABLE'"), "")?).1 {
        if !ts.contains(&(r[0].clone(), r[1].clone())) { continue }
        let t = r[3].to_uppercase();
        let ty = if t.contains("CHAR") && !r[4].is_empty() && r[4].len() < 6 { format!("{t}({})", r[4]) } else { t };
        s.entry(r[0].clone()).or_default().push(Col { name: r[2].clone(), ty, not_null: r[5] == "0", ..Default::default() });
    }
    // Las claves no están en la vista general; no todos los motores las publican.
    if let Ok(t) = query(conn, "SELECT k.TABLE_NAME, k.COLUMN_NAME, c.CONSTRAINT_TYPE FROM INFORMATION_SCHEMA.KEY_COLUMN_USAGE k JOIN INFORMATION_SCHEMA.TABLE_CONSTRAINTS c ON c.CONSTRAINT_NAME = k.CONSTRAINT_NAME AND c.TABLE_NAME = k.TABLE_NAME AND c.TABLE_SCHEMA = k.TABLE_SCHEMA WHERE c.CONSTRAINT_TYPE = 'PRIMARY KEY'") {
        for r in t.1 { if let Some(c) = s.get_mut(&r[0]).and_then(|v| v.iter_mut().find(|c| c.name == r[1])) { c.pk = true; c.not_null = true } }
    }
    if let Ok(t) = query(conn, "SELECT a.TABLE_NAME, a.COLUMN_NAME, b.TABLE_NAME, b.COLUMN_NAME FROM INFORMATION_SCHEMA.REFERENTIAL_CONSTRAINTS r JOIN INFORMATION_SCHEMA.KEY_COLUMN_USAGE a ON a.CONSTRAINT_NAME = r.CONSTRAINT_NAME AND a.CONSTRAINT_SCHEMA = r.CONSTRAINT_SCHEMA JOIN INFORMATION_SCHEMA.KEY_COLUMN_USAGE b ON b.CONSTRAINT_NAME = r.UNIQUE_CONSTRAINT_NAME AND b.CONSTRAINT_SCHEMA = r.UNIQUE_CONSTRAINT_SCHEMA AND b.ORDINAL_POSITION = a.ORDINAL_POSITION") {
        for r in t.1 { let to = (r[2].clone(), r[3].clone()); if let Some(c) = s.get_mut(&r[0]).and_then(|v| v.iter_mut().find(|c| c.name == r[1])) { c.fk = Some(to) } }
    }
    Ok(s)
}
pub fn import(m: &mut Model, s: &Schema, pkg: Id) -> Vec<Id> {
    let mut ids = BTreeMap::new();
    for (n, cols) in s {
        let id = m.add_element("Table", n, pkg);
        m.elements.get_mut(&id).unwrap().attrs = cols.iter().map(|c| Attribute { name: c.name.clone(), ty: if c.ty.is_empty() { "TEXT".into() } else { c.ty.clone() }, pk: c.pk, not_null: c.not_null, ..Default::default() }).collect();
        ids.insert(n.clone(), id);
    }
    for (n, cols) in s { for c in cols { if let Some(to) = c.fk.as_ref().and_then(|f| ids.get(&f.0)) { let k = m.add_connector("ForeignKey", ids[n], *to); m.connectors.get_mut(&k).unwrap().src_role = c.name.clone(); } } }
    ids.into_values().collect()
}
/// Compara el modelo con la base y propone el SQL para que la base quede como el modelo.
pub fn compare(m: &Model, s: &Schema, db: &str) -> (Vec<(String, String)>, String) {
    let mut out = vec![];
    let mut sql = String::new();
    let low = |x: &str| x.trim().to_lowercase();
    let mut new = vec![];
    for t in m.elements.values().filter(|e| e.kind == "Table") {
        let Some((n, cols)) = s.iter().find(|x| low(x.0) == low(&t.name)) else { out.push((t.name.clone(), "La tabla está en el modelo y falta en la base".into())); new.push(t.id); continue };
        for a in &t.attrs {
            match cols.iter().find(|c| low(&c.name) == low(&a.name)) {
                None => { out.push((t.name.clone(), format!("Falta la columna {}", a.name))); sql += &format!("ALTER TABLE {} ADD {} {};\n", codegen::quote(db, n), codegen::quote(db, &a.name), codegen::sql_type(db, &a.ty)) }
                Some(c) => {
                    let base = |x: &str| x.split('(').next().unwrap_or("").trim().to_uppercase();
                    if base(&codegen::sql_type(db, &a.ty)) != base(&codegen::sql_type(db, &c.ty)) { out.push((t.name.clone(), format!("{}: el modelo dice {} y la base {}", a.name, a.ty, c.ty))) }
                }
            }
        }
        for c in cols { if !t.attrs.iter().any(|a| low(&a.name) == low(&c.name)) { out.push((t.name.clone(), format!("La columna {} está en la base y no en el modelo", c.name))) } }
    }
    for n in s.keys() { if !m.elements.values().any(|e| e.kind == "Table" && low(&e.name) == low(n)) { out.push((n.clone(), "La tabla está en la base y no en el modelo".into())) } }
    if !new.is_empty() { sql += &codegen::ddl(m, &new, db) }
    (out, sql)
}
