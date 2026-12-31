//! Pantallas de análisis, automatización y trabajo en equipo.
use crate::app::{Act, App, Tab};
use crate::model::*;
use crate::team::{self, Job, Out};
use crate::ui::{self, bold, combo, pal, panel_title};
use crate::views::{primary, title, tone};
use crate::{calc, codegen, db, kinds, schema, script, transform};
use egui::{pos2, vec2, Align2, Color32, FontId, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::collections::BTreeMap;

pub struct ToolState {
    deep: bool, sql: String, name: String, table: Option<Result<db::Table, String>>,
    from: Id, to: Id,
    code: String, code_name: String, log: Vec<String>,
    tpl: usize, tpl_name: String, tpl_ext: String, tpl_body: String,
    vals: Vec<String>, hits: Option<Vec<usize>>,
    proc_dia: Id, cases: usize, every: f64, outcome: Option<Result<calc::Outcome, String>>,
    eqs: String, known: String, solved: Option<Result<(BTreeMap<String, f64>, Vec<String>), String>>, sweep: (String, f64, f64, String),
    conn: String, conn_sql: String, engine: String, found: Option<Result<db::Schema, String>>, diff: Option<(Vec<(String, String)>, String)>, rows: Option<Result<db::Table, String>>,
    filter: String, month: Option<(i64, u32)>, note: String,
    versions: Option<Result<Vec<team::Version>, String>>, repo: Option<bool>, commit: String, compare: Vec<(&'static str, String, String)>, asked: bool,
    probe: Option<Result<String, String>>, ai_file: bool,
    fmt: String, lang: String, text: String, text_name: String, target: String,
}
impl Default for ToolState {
    fn default() -> Self {
        ToolState {
            deep: true, sql: db::SEARCHES[0].1.into(), name: String::new(), table: None, from: 0, to: 0, code: script::SAMPLES[0].1.into(), code_name: script::SAMPLES[0].0.into(), log: vec![],
            tpl: 0, tpl_name: transform::TEMPLATES[0].0.into(), tpl_ext: transform::TEMPLATES[0].1.into(), tpl_body: transform::TEMPLATES[0].2.into(), vals: vec![], hits: None,
            proc_dia: 0, cases: 200, every: 10.0, outcome: None, eqs: "fuerza = masa * aceleracion\nenergia = 0.5 * masa * velocidad^2".into(), known: "masa = 2\nfuerza = 19.6\nvelocidad = 3".into(), solved: None, sweep: ("velocidad".into(), 0.0, 10.0, "energia".into()),
            conn: String::new(), conn_sql: String::new(), engine: "PostgreSQL".into(), found: None, diff: None, rows: None, filter: String::new(), month: None, note: String::new(),
            versions: None, repo: None, commit: String::new(), compare: vec![], asked: false, probe: None, ai_file: false,
            fmt: "XSD".into(), lang: "Java".into(), text: "class Cliente {\n  -nombre: String\n  +comprar()\n}\nclass Pedido {\n  -fecha: Date\n}\ninterface Pagable\nCliente \"1\" --> \"0..*\" Pedido : realiza\nPedido ..|> Pagable".into(), text_name: "Diagrama desde texto".into(), target: transform::TARGETS[0].0.into(),
        }
    }
}

/// Recibe lo que terminó en segundo plano.
pub fn receive(a: &mut App, o: Out) {
    match o {
        Out::Table(t) => a.ts.rows = Some(t),
        Out::Schema(s) => { a.ts.diff = None; a.ts.found = Some(s) }
        Out::Text(t) => a.ts.probe = Some(t),
        _ => {}
    }
}
// ---- Fechas ----
fn civil(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (m <= 2) as i64, m as u32, (doy - (153 * mp + 2) / 5 + 1) as u32)
}
fn days(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) as i64 + 2) / 5 + d as i64 - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}
pub fn parse_date(s: &str) -> Option<i64> {
    let v: Vec<i64> = s.trim().split('-').map(|x| x.parse().ok()).collect::<Option<_>>()?;
    let [y, m, d] = v[..] else { return None };
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || !(1900..3000).contains(&y) { return None }
    let z = days(y, m as u32, d as u32);
    (civil(z) == (y, m as u32, d as u32)).then_some(z)
}
fn today() -> i64 { parse_date(&now_text()[..10]).unwrap_or(0) }
const MONTHS: [&str; 12] = ["Enero", "Febrero", "Marzo", "Abril", "Mayo", "Junio", "Julio", "Agosto", "Septiembre", "Octubre", "Noviembre", "Diciembre"];

fn soft(ui: &mut Ui, t: impl Into<String>) { let c = pal(ui).soft; ui.label(egui::RichText::new(t).color(c)); }
fn bad(ui: &mut Ui, t: &str) { ui.label(egui::RichText::new(t).color(if ui.visuals().dark_mode { Color32::from_rgb(244, 150, 134) } else { tone("Fallida") })); }
fn pack(ui: &mut Ui, m: &Model, id: &str, v: &mut Id) {
    if !m.packages.contains_key(v) { *v = m.root() }
    egui::ComboBox::from_id_salt(id).width(260.0).height(340.0).selected_text(m.path_of(*v)).show_ui(ui, |ui| for k in m.packages.keys() { ui.selectable_value(v, *k, m.path_of(*k)); });
}
/// Caja de texto grande con letra de código.
fn editor(ui: &mut Ui, id: &str, t: &mut String, h: f32) -> egui::Response {
    egui::ScrollArea::vertical().id_salt(id).max_height(h).show(ui, |ui| {
        let mut lay = |ui: &Ui, s: &dyn egui::TextBuffer, w: f32| { let j = ui::highlight(ui, s.as_str(), w); ui.ctx().fonts_mut(|f| f.layout_job(j)) };
        ui.add(egui::TextEdit::multiline(t).id(egui::Id::unique(id)).code_editor().desired_width(f32::INFINITY).desired_rows(((h / 17.0) as usize).max(3)).layouter(&mut lay))
    }).inner
}
/// Tabla de resultados. Devuelve el elemento elegido si hay una columna Object_ID.
fn results(ui: &mut Ui, id: &str, t: &db::Table) -> Option<Id> {
    let mut go = None;
    let key = t.0.iter().position(|c| c.eq_ignore_ascii_case("Object_ID"));
    soft(ui, format!("{} filas{}", t.1.len(), if key.is_some() { ". Haz clic en un número para ver el elemento." } else { "" }));
    egui::ScrollArea::both().id_salt(id).auto_shrink([false, false]).show(ui, |ui| egui::Grid::new(("t", id)).striped(true).spacing([18.0, 4.0]).show(ui, |ui| {
        for c in &t.0 { ui.label(ui::strong(c)); }
        ui.end_row();
        for r in t.1.iter().take(1000) { for (i, c) in r.iter().enumerate() { if Some(i) == key { if ui.link(c).clicked() { go = c.parse().ok() } } else { ui.label(if c.chars().count() > 120 { c.chars().take(119).collect::<String>() + "…" } else { c.clone() }); } } ui.end_row(); }
    }));
    go
}
fn to_csv(t: &db::Table) -> String {
    let q = |s: &String| if s.contains([',', '"', '\n', ';']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.clone() };
    let mut o = String::from("\u{feff}");
    for r in std::iter::once(&t.0).chain(&t.1) { o += &r.iter().map(q).collect::<Vec<_>>().join(","); o += "\r\n" }
    o
}
/// Gráfica de línea sencilla con sus valores extremos.
fn plot(ui: &mut Ui, v: &[(f64, f64)], x: &str, y: &str) {
    let p = pal(ui);
    let v: Vec<(f64, f64)> = v.iter().copied().filter(|q| q.0.is_finite() && q.1.is_finite()).collect();
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width().min(760.0), 220.0), Sense::hover());
    let a = Rect::from_min_max(r.min + vec2(70.0, 10.0), r.max - vec2(14.0, 34.0));
    let pt = ui.painter();
    pt.rect(a, 0, p.card, Stroke::new(1.0, p.line), StrokeKind::Middle);
    if v.len() < 2 { return }
    let ext = |f: &dyn Fn(&(f64, f64)) -> f64| { let (a, b) = v.iter().map(f).fold((f64::MAX, f64::MIN), |s, x| (s.0.min(x), s.1.max(x))); if a == b { (a - 1.0, b + 1.0) } else { (a, b) } };
    let (x0, x1) = ext(&|q| q.0);
    let (y0, y1) = ext(&|q| q.1);
    for i in 0..=4 {
        let k = i as f32 / 4.0;
        pt.hline(a.x_range(), a.bottom() - a.height() * k, Stroke::new(0.6, p.line));
        pt.text(pos2(a.left() - 6.0, a.bottom() - a.height() * k), Align2::RIGHT_CENTER, short(y0 + (y1 - y0) * k as f64), FontId::proportional(10.5), p.soft);
        pt.text(pos2(a.left() + a.width() * k, a.bottom() + 9.0), Align2::CENTER_CENTER, short(x0 + (x1 - x0) * k as f64), FontId::proportional(10.5), p.soft);
    }
    pt.line(v.iter().map(|q| pos2(a.left() + a.width() * ((q.0 - x0) / (x1 - x0)) as f32, a.bottom() - a.height() * ((q.1 - y0) / (y1 - y0)) as f32)).collect(), Stroke::new(2.0, p.accent));
    pt.text(pos2(a.center().x, r.bottom() - 7.0), Align2::CENTER_CENTER, format!("{y} según {x}"), FontId::proportional(11.5), p.text);
}
fn short(x: f64) -> String { let t = if x.abs() >= 1000.0 { format!("{x:.0}") } else if x.abs() >= 10.0 { format!("{x:.1}") } else { format!("{x:.3}") }; if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').into() } else { t } }

impl App {
    pub fn tool_view(&mut self, ui: &mut Ui, t: Tab) {
        match t {
            Tab::Trace => self.t_trace(ui), Tab::Query => self.t_query(ui), Tab::Gaps => self.t_gaps(ui), Tab::Scripts => self.t_scripts(ui), Tab::Templates => self.t_templates(ui), Tab::Decide => self.t_decide(ui), Tab::Process => self.t_process(ui), Tab::Math => self.t_math(ui),
            Tab::DbLink => self.t_db(ui), Tab::Commands => self.t_commands(ui), Tab::Audit => self.t_audit(ui), Tab::People => self.t_people(ui), Tab::Stereos => self.t_stereos(ui), Tab::Calendar => self.t_calendar(ui), Tab::Reviews => self.t_reviews(ui), Tab::Patterns => self.t_patterns(ui),
            Tab::Team => self.t_team(ui), Tab::Ai => self.t_ai(ui), Tab::Schemas => self.t_schemas(ui), Tab::States => self.t_states(ui), Tab::Text => self.t_text(ui), Tab::Transform => self.t_transform(ui), Tab::Setup => self.t_setup(ui), _ => {}
        }
    }

    // ---- Análisis ----
    fn t_trace(&mut self, ui: &mut Ui) {
        title(ui, "Trazabilidad", "Qué llega a un elemento y qué sale de él, nivel por nivel. Elige otro en el explorador para cambiar.");
        let mut go = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if let Some(Item::Element(id)) = self.focus_item.filter(|i| matches!(i, Item::Element(e) if self.m.elements.contains_key(e))) {
                ui.horizontal(|ui| { ui.label(egui::RichText::new(self.m.name_of(id)).font(bold(16.0))); soft(ui, kinds::label(&self.m.elements[&id].kind)); ui.checkbox(&mut self.ts.deep, "Todos los niveles"); });
                let deep = if self.ts.deep { 5 } else { 1 };
                ui.columns(2, |c| for (i, (t, out)) in [("Lo que llega aquí", false), ("Lo que sale de aquí", true)].into_iter().enumerate() {
                    let ui = &mut c[i];
                    panel_title(ui, t);
                    let mut seen = vec![id];
                    let n = branch(ui, &self.m, id, out, 0, deep, &mut seen, &mut go);
                    if n == 0 { soft(ui, "Nada todavía") }
                });
            } else { soft(ui, "Elige un elemento en el explorador o en un diagrama.") }
            ui.add_space(16.0);
            ui.heading("Cobertura de los requisitos");
            let rs: Vec<&Element> = self.m.elements.values().filter(|e| e.kind.contains("Req")).collect();
            if rs.is_empty() { soft(ui, "Este proyecto no tiene requisitos.") }
            egui::Grid::new("cob").striped(true).num_columns(4).spacing([20.0, 5.0]).show(ui, |ui| {
                if !rs.is_empty() { for t in ["Requisito", "Estado", "Lo realiza", "Pruebas"] { ui.label(ui::strong(t)); } ui.end_row(); }
                for r in rs {
                    if ui.link(self.m.name_of(r.id)).clicked() { go = Some(r.id) }
                    ui.label(&r.status);
                    let by: Vec<Id> = self.m.connectors.values().filter(|c| c.dst == r.id && matches!(c.kind.as_str(), "Realization" | "Satisfy" | "Trace")).map(|c| c.src).collect();
                    if by.is_empty() { bad(ui, "Nadie todavía") } else { ui.label(by.iter().map(|i| self.m.name_of(*i)).collect::<Vec<_>>().join(", ")); }
                    let ts: Vec<&TestCase> = self.m.tests.iter().filter(|t| t.element == r.id || by.contains(&t.element)).collect();
                    ui.label(if ts.is_empty() { "Ninguna".to_string() } else { format!("{} de {} aprobadas", ts.iter().filter(|t| t.result == "Aprobada").count(), ts.len()) });
                    ui.end_row();
                }
            });
        });
        if let Some(i) = go { self.focus_item = Some(Item::Element(i)); self.reveal = Some(i) }
    }
    fn t_query(&mut self, ui: &mut Ui) {
        title(ui, "Buscar con SQL", "Pregunta lo que quieras sobre el modelo. Solo lee: nunca cambia nada.");
        ui.horizontal(|ui| {
            ui.menu_button("Búsquedas guardadas  ▾", |ui| {
                ui.set_min_width(300.0);
                for (n, s) in db::SEARCHES { if ui.button(*n).clicked() { self.ts.sql = s.to_string(); self.ts.table = Some(db::search(&self.m, s)) } }
                if !self.m.searches.is_empty() { ui.separator(); }
                for s in &self.m.searches { if ui.button(&s.name).clicked() { self.ts.sql = s.body.clone(); self.ts.table = Some(db::search(&self.m, &s.body)) } }
            });
            if ui.add(primary(ui, "Buscar")).clicked() { self.ts.table = Some(db::search(&self.m, &self.ts.sql)) }
            ui.add(egui::TextEdit::singleline(&mut self.ts.name).hint_text("Nombre para guardarla").desired_width(180.0));
            if ui.add_enabled(!self.ts.name.trim().is_empty(), egui::Button::new("Guardar búsqueda")).clicked() { self.snap(); let n = self.ts.name.trim().to_string(); self.m.searches.retain(|s| s.name != n); self.m.searches.push(Script { name: n, body: self.ts.sql.clone() }); self.toast("Búsqueda guardada") }
            if let Some(Ok(t)) = &self.ts.table { let t = to_csv(t); if ui.button("Exportar resultado").clicked() { self.export("Exportar resultado", "Resultado", "csv", t.into_bytes()) } }
        });
        editor(ui, "sql-modelo", &mut self.ts.sql, 90.0);
        soft(ui, "Tablas: t_object, t_package, t_attribute, t_operation, t_connector, t_diagram, t_diagramobjects, t_objectproperties, t_objectconstraint, t_objecttests, t_task");
        ui.add_space(6.0);
        let go = match &self.ts.table { Some(Ok(t)) => results(ui, "consulta", t), Some(Err(e)) => { bad(ui, e); None } None => None };
        if let Some(i) = go { self.goto(Item::Element(i)) }
    }
    fn t_gaps(&mut self, ui: &mut Ui) {
        title(ui, "Brechas", "Compara la situación actual con la deseada: qué se mantiene, qué sobra y qué falta crear.");
        ui.horizontal(|ui| { ui.label("Hoy"); pack(ui, &self.m, "gap-a", &mut self.ts.from); ui.add_space(10.0); ui.label("Después"); pack(ui, &self.m, "gap-b", &mut self.ts.to); });
        ui.add_space(8.0);
        if self.ts.from == self.ts.to { soft(ui, "Elige dos paquetes distintos."); return }
        let m = &self.m;
        let get = |p: Id| -> Vec<&Element> { m.elements.values().filter(|e| m.inside(e.id, p) && !e.name.is_empty() && e.kind != "Note").collect() };
        let (a, b) = (get(self.ts.from), get(self.ts.to));
        let same = |x: &Element, y: &Element| x.id == y.id || (x.kind == y.kind && x.name.trim().eq_ignore_ascii_case(y.name.trim())) || m.connectors.values().any(|c| (c.src == x.id && c.dst == y.id) || (c.src == y.id && c.dst == x.id));
        let mut rows: Vec<(&str, String, String, Id)> = vec![];
        for x in &a { match b.iter().find(|y| same(x, y)) { Some(y) => rows.push(("Se mantiene", x.name.clone(), if x.name == y.name { String::new() } else { format!("pasa a {}", y.name) }, x.id)), None => rows.push(("Se retira", x.name.clone(), kinds::label(&x.kind).into(), x.id)) } }
        for y in &b { if !a.iter().any(|x| same(x, y)) { rows.push(("Falta crear", y.name.clone(), kinds::label(&y.kind).into(), y.id)) } }
        let mut go = None;
        ui.horizontal(|ui| for s in ["Se mantiene", "Se retira", "Falta crear"] { ui.label(egui::RichText::new(format!("{s}: {}", rows.iter().filter(|r| r.0 == s).count())).font(bold(13.0)).color(gap(s))); ui.add_space(12.0); });
        let mut task = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| egui::Grid::new("gaps").striped(true).num_columns(4).spacing([20.0, 5.0]).show(ui, |ui| for (s, n, d, i) in &rows {
            ui.label(egui::RichText::new(*s).color(gap(s))); if ui.link(n).clicked() { go = Some(*i) } ui.label(d);
            if *s != "Se mantiene" { if ui.small_button("Crear tarea").clicked() { task = Some((format!("{}: {n}", if *s == "Se retira" { "Retirar" } else { "Crear" }), *i)) } } else { ui.label(""); }
            ui.end_row();
        }));
        if let Some((t, e)) = task { self.snap(); let id = self.m.fresh(); self.m.tasks.push(Task { id, title: t, kind: "Cambio".into(), element: e, ..Default::default() }); self.toast("Tarea creada en el tablero") }
        if let Some(i) = go { self.goto(Item::Element(i)) }
    }

    // ---- Automatizar ----
    fn t_scripts(&mut self, ui: &mut Ui) {
        title(ui, "Guiones", "Programa cambios en JavaScript. Trabajan sobre el modelo abierto, se pueden deshacer y no tocan archivos ni internet.");
        let mut pick = None;
        ui.horizontal(|ui| {
            ui.menu_button("Abrir un guion  ▾", |ui| {
                ui.set_min_width(260.0);
                for s in &self.m.scripts { if ui.button(&s.name).clicked() { pick = Some((s.name.clone(), s.body.clone())) } }
                if !self.m.scripts.is_empty() { ui.separator(); }
                for (n, b) in script::SAMPLES { if ui.button(*n).clicked() { pick = Some((n.to_string(), b.to_string())) } }
            });
            ui.add(egui::TextEdit::singleline(&mut self.ts.code_name).hint_text("Nombre").desired_width(230.0));
            if ui.add(primary(ui, "Ejecutar")).clicked() {
                let e = match self.focus_item { Some(Item::Element(i)) => i, _ => 0 };
                match script::run(&self.m, &self.ts.code, e) {
                    Ok((mut m, log)) => { crate::layout::settle(&self.m, &mut m, &Self::sizer(ui.ctx())); let n = Model::diff(&self.m, &m).len(); self.ts.log = log; self.ts.log.push(format!("Terminó: {n} cambios en el modelo")); if m.to_json() != self.m.to_json() { self.snap(); self.m = m; self.restored() } }
                    Err(e) => self.ts.log = e.lines().map(|l| l.to_string()).collect(),
                }
            }
            if ui.add_enabled(!self.ts.code_name.trim().is_empty(), egui::Button::new("Guardar en el proyecto")).clicked() { self.snap(); let n = self.ts.code_name.trim().to_string(); self.m.scripts.retain(|s| s.name != n); self.m.scripts.push(Script { name: n, body: self.ts.code.clone() }); self.toast("Guion guardado en el proyecto") }
            if self.m.scripts.iter().any(|s| s.name == self.ts.code_name) && ui.button("Quitar").clicked() { self.snap(); let n = self.ts.code_name.clone(); self.m.scripts.retain(|s| s.name != n) }
        });
        if let Some((n, b)) = pick { self.ts.code_name = n; self.ts.code = b; self.ts.log.clear() }
        ui.add_space(6.0);
        let h = ui.available_height();
        editor(ui, "guion", &mut self.ts.code, h * 0.52);
        soft(ui, "modelo.elementos('Class') · modelo.buscar('Pedido') · modelo.crearElemento(tipo, nombre, paquete) · modelo.atributo(e, nombre, tipo) · modelo.relacionar(tipo, a, b) · modelo.crearDiagrama(tipo, nombre) · modelo.mostrar(diagrama, e, x, y) · modelo.eliminar(e) · escribir(texto)");
        ui.add_space(4.0);
        panel_title(ui, "Resultado");
        egui::ScrollArea::vertical().id_salt("res-guion").auto_shrink([false, false]).show(ui, |ui| for l in &self.ts.log { ui.label(egui::RichText::new(l).monospace()); });
    }
    fn t_templates(&mut self, ui: &mut Ui) {
        title(ui, "Plantillas de código", "Escribe una vez cómo debe verse el código y úsalo con todas tus clases.");
        let ids: Vec<Id> = self.m.elements.values().filter(|e| codegen::is_code(e) && !e.name.is_empty()).map(|e| e.id).collect();
        let cur = match self.focus_item { Some(Item::Element(i)) if ids.contains(&i) => Some(i), _ => ids.first().copied() };
        ui.horizontal(|ui| {
            ui.menu_button("Abrir plantilla  ▾", |ui| {
                ui.set_min_width(260.0);
                for (i, (n, x, b)) in transform::TEMPLATES.iter().map(|t| (t.0.to_string(), t.1.to_string(), t.2.to_string())).chain(self.m.templates.iter().map(|t| (t.name.clone(), t.ext.clone(), t.body.clone()))).enumerate() { if ui.button(&n).clicked() { (self.ts.tpl, self.ts.tpl_name, self.ts.tpl_ext, self.ts.tpl_body) = (i, n, x, b) } }
            });
            ui.add(egui::TextEdit::singleline(&mut self.ts.tpl_name).desired_width(210.0));
            ui.label("Archivos ."); ui.add(egui::TextEdit::singleline(&mut self.ts.tpl_ext).desired_width(46.0));
            if ui.button("Guardar plantilla").clicked() { self.snap(); let t = Template { name: self.ts.tpl_name.trim().into(), ext: self.ts.tpl_ext.trim().into(), body: self.ts.tpl_body.clone() }; self.m.templates.retain(|x| x.name != t.name); self.m.templates.push(t); self.toast("Plantilla guardada en el proyecto") }
            if ui.add_enabled(!ids.is_empty(), primary(ui, "Crear todos los archivos…")).clicked() {
                if let Some(d) = rfd::FileDialog::new().set_title("Elige la carpeta").pick_folder() {
                    let ext = crate::app::clean_name(self.ts.tpl_ext.trim());
                    let v: Vec<_> = ids.iter().map(|i| (d.join(format!("{}.{ext}", codegen::ident(&self.m.elements[i].name))), transform::render(&self.m, &self.m.elements[i], &self.ts.tpl_body))).collect();
                    let n = v.iter().filter(|f| f.0.exists()).count();
                    if n == 0 || rfd::MessageDialog::new().set_title("Reemplazar archivos").set_description(format!("{n} archivos ya existen en esa carpeta. ¿Reemplazarlos?")).set_buttons(rfd::MessageButtons::YesNo).show() == rfd::MessageDialogResult::Yes { let bad = v.iter().filter(|f| std::fs::write(&f.0, &f.1).is_err()).count(); self.toast(if bad == 0 { format!("Se guardaron {} archivos", v.len()) } else { format!("No se pudieron guardar {bad} archivos") }) }
                }
            }
        });
        soft(ui, "Marcas: {{nombre}} {{Nombre}} {{nombre_bajo}} {{notas}} {{padre}} {{paquete}} · {{#atributos}}…{{/atributos}} con {{nombre}} {{tipo}} {{valor}} {{coma}} · {{#operaciones}}…{{/operaciones}} · {{#si padre}}…{{/si}}");
        ui.add_space(6.0);
        let h = ui.available_height() - 24.0;
        ui.columns(2, |c| {
            panel_title(&mut c[0], "Plantilla");
            editor(&mut c[0], "plantilla", &mut self.ts.tpl_body, h);
            panel_title(&mut c[1], &cur.map(|i| format!("Así queda {}", self.m.name_of(i))).unwrap_or("Crea una clase para ver el resultado".into()));
            if let Some(i) = cur { Self::code_view(&mut c[1], "tpl-res", &transform::render(&self.m, &self.m.elements[&i], &self.ts.tpl_body)) }
        });
    }
    fn t_commands(&mut self, ui: &mut Ui) {
        title(ui, "Programas", "Usa las herramientas que ya tienes instaladas para compilar, ejecutar o probar. Se guardan con el proyecto.");
        let mut v = self.m.commands.clone();
        ui.horizontal(|ui| {
            for n in ["Compilar", "Ejecutar", "Probar"] { if !v.iter().any(|c| c.name == n) && ui.button(format!("Agregar «{n}»")).clicked() { v.push(Command { name: n.into(), ..Default::default() }) } }
            if ui.button("Agregar otro").clicked() { v.push(Command { name: format!("Programa {}", v.len() + 1), ..Default::default() }) }
        });
        ui.add_space(8.0);
        let (mut gone, mut go) = (None, None);
        for (i, c) in v.iter_mut().enumerate() { ui.push_id(i, |ui| ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut c.name).desired_width(110.0));
            ui.add(egui::TextEdit::singleline(&mut c.line).hint_text("Orden, por ejemplo: mvn package").desired_width(300.0));
            ui.add(egui::TextEdit::singleline(&mut c.dir).hint_text("Carpeta").desired_width(230.0));
            if ui::icon_button(ui, "folder-open", "Elegir carpeta", false).clicked() { if let Some(d) = rfd::FileDialog::new().pick_folder() { c.dir = d.display().to_string() } }
            if ui.add_enabled(!c.line.trim().is_empty() && self.job.is_none(), primary(ui, "Ejecutar")).clicked() { go = Some(c.clone()) }
            if ui::icon_button(ui, "xmark", "Quitar", false).clicked() { gone = Some(i) }
        })); }
        if let Some(i) = gone { v.remove(i); }
        if v != self.m.commands { self.snap_key("ordenes"); self.m.commands = v }
        soft(ui, "Revisa las órdenes de un proyecto que te hayan enviado antes de ejecutarlas: usan tu computadora con tus permisos.");
        if let Some(c) = go { self.start_job(&c) }
        ui.add_space(8.0);
        ui.horizontal(|ui| { panel_title(ui, "Lo que respondió"); if self.job.as_ref().is_some_and(|j| j.can_stop()) && ui.button("Detener").clicked() { self.run(&ui.ctx().clone(), Act::StopJob) } });
        egui::ScrollArea::both().id_salt("salida-prog").auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| for l in &self.job_out { ui.label(egui::RichText::new(l).monospace()); });
    }
    fn t_transform(&mut self, ui: &mut Ui) {
        title(ui, "Transformar", "Crea una copia convertida en un paquete nuevo y deja anotado de dónde salió cada cosa.");
        let src: Vec<Id> = if !self.sel.is_empty() { self.sel.clone() } else { match self.focus_item { Some(Item::Element(e)) => vec![e], Some(Item::Diagram(d)) if self.m.diagrams.contains_key(&d) => self.m.diagrams[&d].nodes.iter().map(|n| n.el).collect(), _ => { let p = self.target_package(); self.m.elements.values().filter(|e| self.m.inside(e.id, p)).map(|e| e.id).collect() } } };
        ui.label(format!("{}: {}{}", if src.len() == 1 { "Se usará 1 elemento".to_string() } else { format!("Se usarán {} elementos", src.len()) }, src.iter().take(6).map(|i| self.m.name_of(*i)).collect::<Vec<_>>().join(", "), if src.len() > 6 { "…" } else { "" }));
        soft(ui, "Elige un paquete, un diagrama o un elemento en el explorador para cambiar la lista.");
        ui.add_space(8.0);
        for (n, t) in transform::TARGETS { ui.horizontal(|ui| { if ui.radio(self.ts.target == *n, *n).clicked() { self.ts.target = n.to_string() } soft(ui, *t); }); }
        ui.add_space(10.0);
        if ui.add(primary(ui, "Transformar")).clicked() {
            self.snap();
            let r = self.m.root();
            let t = self.ts.target.clone();
            let p = self.m.add_package(&format!("{t} (generado)"), r);
            if t == "Actividades desde escenarios" {
                let mut last = None;
                for e in src { for i in 0..self.m.el(e).map(|e| e.scenarios.len()).unwrap_or(0) { let n = self.m.elements[&e].scenarios[i].name.clone(); let v = transform::scenario_activity(&mut self.m, e, i, p); if !v.is_empty() { last = Some(codegen::diagram_for(&mut self.m, &v, p, &n, "Activity", Self::sizer(ui.ctx()))) } } }
                match last { Some(d) => self.open(Tab::Diagram(d)), None => { self.run(&ui.ctx().clone(), Act::Undo); self.toast("Ninguno tiene escenarios. Se escriben en las propiedades del elemento.") } }
                return;
            }
            let (v, k) = transform::apply(&mut self.m, &src, &t, p);
            if v.is_empty() { self.run(&ui.ctx().clone(), Act::Undo); self.toast("Nada de lo elegido se puede convertir así"); return }
            let n = v.len();
            let d = codegen::diagram_for(&mut self.m, &v, p, &t, k, Self::sizer(ui.ctx()));
            self.open(Tab::Diagram(d));
            self.toast(format!("Se crearon {n} elementos"));
        }
    }

    // ---- Reglas, procesos y ecuaciones ----
    fn t_decide(&mut self, ui: &mut Ui) {
        title(ui, "Tablas de decisión", "Cada fila es una regla. Escribe condiciones como >= 100, [1..5], oro; plata o un guion si da igual.");
        let ids: Vec<Id> = self.m.elements.values().filter(|e| e.decision.is_some()).map(|e| e.id).collect();
        let cur = match self.focus_item { Some(Item::Element(i)) if ids.contains(&i) => Some(i), _ => ids.first().copied() };
        ui.horizontal(|ui| {
            if let Some(c) = cur { let mut s = c; egui::ComboBox::from_id_salt("dec").width(230.0).selected_text(self.m.name_of(c)).show_ui(ui, |ui| for i in &ids { ui.selectable_value(&mut s, *i, self.m.name_of(*i)); }); if s != c { self.focus_item = Some(Item::Element(s)); self.ts.hits = None } }
            if ui.add(primary(ui, "Nueva tabla")).clicked() {
                self.snap();
                let p = self.target_package();
                let n = self.m.unique_name("Decisión ");
                let i = self.m.add_element("DmnDecision", &n, p);
                self.m.elements.get_mut(&i).unwrap().decision = Some(Decision { inputs: vec!["monto".into(), "cliente".into()], outputs: vec!["descuento".into()], rows: vec![vec![">= 1000".into(), "oro".into(), "15 %".into()], vec![">= 1000".into(), "-".into(), "10 %".into()], vec!["-".into(), "-".into(), "0 %".into()]], all: false });
                self.focus_item = Some(Item::Element(i));
                self.ts.hits = None;
                self.ts.vals = vec!["1200".into(), "oro".into()];
            }
        });
        let Some(id) = cur else { soft(ui, "Todavía no hay tablas de decisión en este proyecto."); return };
        let old = self.m.elements[&id].decision.clone().unwrap();
        let mut d = old.clone();
        let hidden = calc::hidden(&d);
        let (ni, no) = (d.inputs.len(), d.outputs.len());
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button("Agregar dato").clicked() { d.inputs.push(format!("dato{}", ni + 1)); for r in &mut d.rows { r.insert(ni.min(r.len()), "-".into()) } }
            if ui.button("Agregar resultado").clicked() { d.outputs.push(format!("resultado{}", no + 1)); for r in &mut d.rows { r.push(String::new()) } }
            if ui.button("Agregar regla").clicked() { let mut r = vec!["-".to_string(); d.inputs.len()]; r.extend(vec![String::new(); d.outputs.len()]); d.rows.push(r) }
            if ni > 1 && ui.button("Quitar último dato").clicked() { d.inputs.pop(); for r in &mut d.rows { if r.len() > ni - 1 { r.remove(ni - 1); } } }
            if no > 1 && ui.button("Quitar último resultado").clicked() { d.outputs.pop(); for r in &mut d.rows { r.truncate(ni + no - 1) } }
            ui.checkbox(&mut d.all, "Aplicar todas las reglas que se cumplan");
        });
        let (ni, no) = (d.inputs.len(), d.outputs.len());
        for r in &mut d.rows { r.resize(ni + no, String::new()) }
        ui.add_space(6.0);
        let mut gone = None;
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new(("decision", id)).striped(true).spacing([8.0, 5.0]).show(ui, |ui| {
                ui.label("");
                for (i, t) in d.inputs.iter_mut().chain(d.outputs.iter_mut()).enumerate() { ui.push_id(("h", i), |ui| ui.add(egui::TextEdit::singleline(t).font(bold(13.0)).desired_width(130.0).text_color(if i < ni { pal(ui).accent } else { pal(ui).text }))); }
                ui.end_row();
                for (j, r) in d.rows.iter_mut().enumerate() {
                    let hit = self.ts.hits.as_ref().is_some_and(|h| h.contains(&j));
                    ui.label(if hit { egui::RichText::new(format!("▶ {}", j + 1)).font(bold(13.0)).color(pal(ui).accent) } else { egui::RichText::new((j + 1).to_string()) });
                    for (i, c) in r.iter_mut().enumerate() { ui.push_id((j, i), |ui| ui.add(egui::TextEdit::singleline(c).desired_width(130.0))); }
                    ui.horizontal(|ui| { if ui::icon_button(ui, "xmark", "Quitar regla", false).clicked() { gone = Some(j) } if hidden.contains(&j) { bad(ui, "Nunca se usa: otra regla anterior la tapa") } });
                    ui.end_row();
                }
            });
            ui.add_space(14.0);
            ui.heading("Probar la tabla");
            self.ts.vals.resize(ni, String::new());
            ui.horizontal(|ui| { for (i, n) in d.inputs.iter().enumerate() { ui.label(n); if ui.add(egui::TextEdit::singleline(&mut self.ts.vals[i]).desired_width(90.0)).changed() { self.ts.hits = None } } if ui.add(primary(ui, "Probar")).clicked() { self.ts.hits = Some(calc::decide(&d, &self.ts.vals)) } });
            if let Some(h) = &self.ts.hits { if h.is_empty() { bad(ui, "Ninguna regla se cumple con esos datos") } for j in h { if let Some(r) = d.rows.get(*j) { ui.label(ui::strong(format!("Regla {}: {}", j + 1, d.outputs.iter().zip(&r[ni..]).map(|(n, v)| format!("{n} = {v}")).collect::<Vec<_>>().join(", ")))); } } }
        });
        if let Some(j) = gone { d.rows.remove(j); self.ts.hits = None }
        if d != old { self.snap_key("decision"); self.m.elements.get_mut(&id).unwrap().decision = Some(d) }
    }
    fn t_process(&mut self, ui: &mut Ui) {
        title(ui, "Tiempos y costos", "Repite un proceso muchas veces para saber cuánto tarda, cuánto cuesta y dónde se forman colas.");
        let ds: Vec<Id> = self.m.diagrams.values().filter(|d| d.nodes.iter().any(|n| self.m.el(n.el).is_some_and(|e| matches!(e.kind.as_str(), "Initial" | "BpmnStart"))) && d.kind != "State").map(|d| d.id).collect();
        if ds.is_empty() { soft(ui, "Crea un diagrama de actividades o de procesos con un inicio y un fin."); return }
        if !ds.contains(&self.ts.proc_dia) { self.ts.proc_dia = self.current().filter(|c| ds.contains(c)).or_else(|| ds.iter().copied().find(|d| self.m.diagrams[d].kind == "Bpmn")).unwrap_or(ds[0]); self.ts.outcome = None }
        let mut d = self.ts.proc_dia;
        let mut work = self.m.process.clone();
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("proc").width(240.0).selected_text(self.m.name_of(d)).show_ui(ui, |ui| for i in &ds { ui.selectable_value(&mut d, *i, self.m.name_of(*i)); });
            ui.label("Casos"); ui.add(egui::DragValue::new(&mut self.ts.cases).range(1..=5000));
            ui.label("Uno nuevo cada"); ui.add(egui::DragValue::new(&mut self.ts.every).range(0.0..=100000.0).suffix(" min"));
            if ui.add(primary(ui, "Simular")).clicked() { self.ts.outcome = Some(calc::process(&self.m, d, self.ts.cases, self.ts.every, 7)) }
        });
        if d != self.ts.proc_dia { self.ts.proc_dia = d; self.ts.outcome = None }
        let g = self.m.diagrams[&d].clone();
        ui.add_space(8.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if let Some(o) = &self.ts.outcome { match o {
                Err(e) => bad(ui, e),
                Ok(o) => {
                    ui.horizontal(|ui| for (t, v) in [("Duración media", format!("{:.1} min", o.avg)), ("La más corta", format!("{:.1} min", o.min)), ("La más larga", format!("{:.1} min", o.max)), ("9 de cada 10 en menos de", format!("{:.1} min", o.p90)), ("Costo por caso", format!("{:.2}", o.cost))] {
                        egui::Frame::new().fill(pal(ui).panel).stroke(Stroke::new(1.0, pal(ui).line)).corner_radius(5).inner_margin(10).show(ui, |ui| ui.vertical(|ui| { soft(ui, t); ui.label(egui::RichText::new(v).font(bold(17.0))); }));
                    });
                    if o.unfinished > 0 { bad(ui, &format!("{} casos no llegaron al final", o.unfinished)) }
                    ui.add_space(6.0);
                    egui::Grid::new("proc-res").striped(true).spacing([20.0, 4.0]).show(ui, |ui| {
                        for t in ["Paso", "Veces", "Trabajo", "Espera media", "Costo", "Ocupación"] { ui.label(ui::strong(t)); } ui.end_row();
                        for r in &o.rows { ui.label(self.m.name_of(r.id)); ui.label(r.times.to_string()); ui.label(format!("{:.0} min", r.work)); let w = r.wait / r.times.max(1) as f64; if w > 5.0 { bad(ui, &format!("{w:.1} min")) } else { ui.label(format!("{w:.1} min")); } ui.label(format!("{:.2}", r.cost)); ui.label(format!("{:.0} %", r.busy * 100.0)); ui.end_row(); }
                    });
                    ui.add_space(8.0);
                    plot(ui, &o.series.iter().enumerate().map(|(i, x)| ((i + 1) as f64, *x)).collect::<Vec<_>>(), "caso", "Duración (min)");
                    ui.add_space(12.0);
                }
            } }
            ui.heading("Datos de cada paso");
            egui::Grid::new("proc-dat").striped(true).spacing([14.0, 5.0]).show(ui, |ui| {
                for t in ["Paso", "Mínimo (min)", "Máximo (min)", "Costo por vez", "Personas"] { ui.label(ui::strong(t)); } ui.end_row();
                for n in &g.nodes {
                    let Some(e) = self.m.el(n.el) else { continue };
                    if kinds::is_container(&e.kind) || matches!(e.kind.as_str(), "Initial" | "ActivityFinal" | "BpmnStart" | "BpmnEnd" | "Note" | "Decision" | "Fork" | "FlowFinal") || e.kind.starts_with("Gateway") { continue }
                    let mut w = work.get(&e.id).cloned().unwrap_or_default();
                    let was = w.clone();
                    ui.push_id(e.id, |ui| ui.label(self.m.name_of(e.id)));
                    ui.push_id((e.id, 1), |ui| ui.add(egui::DragValue::new(&mut w.min).range(0.0..=100000.0)));
                    ui.push_id((e.id, 2), |ui| ui.add(egui::DragValue::new(&mut w.max).range(0.0..=100000.0)));
                    ui.push_id((e.id, 3), |ui| ui.add(egui::DragValue::new(&mut w.cost).range(0.0..=100000.0).speed(0.1)));
                    ui.push_id((e.id, 4), |ui| ui.add(egui::DragValue::new(&mut w.people).range(0..=500)).on_hover_text("0 significa sin límite"));
                    ui.end_row();
                    if w != was { work.insert(e.id, w); }
                }
            });
            let cs: Vec<&Connector> = g.links.iter().filter_map(|l| self.m.connectors.get(&l.conn)).filter(|c| matches!(c.kind.as_str(), "Flow" | "SequenceFlow" | "ObjectFlow")).collect();
            let split: Vec<&&Connector> = cs.iter().filter(|c| cs.iter().filter(|o| o.src == c.src).count() > 1 && self.m.el(c.src).is_some_and(|e| !matches!(e.kind.as_str(), "Fork" | "GatewayPlus"))).collect();
            if !split.is_empty() {
                ui.add_space(10.0);
                ui.heading("Probabilidad de cada camino");
                for c in split { ui.push_id(c.id, |ui| ui.horizontal(|ui| { let mut w = work.get(&c.id).cloned().unwrap_or_default(); if ui.add(egui::DragValue::new(&mut w.chance).range(0.0..=100.0).suffix(" %")).changed() { work.insert(c.id, w); } let t = crate::shapes::conn_text(c); ui.label(format!("{} → {}{}", self.m.name_of(c.src), self.m.name_of(c.dst), if t.is_empty() { String::new() } else { format!("  ({t})") })); })); }
                soft(ui, "Si los dejas en 0, todos los caminos tienen la misma probabilidad.");
            }
        });
        if work != self.m.process { self.snap_key("proceso"); self.m.process = work }
    }
    fn t_math(&mut self, ui: &mut Ui) {
        title(ui, "Ecuaciones", "Escribe las relaciones y lo que ya sabes. Se despeja lo que falte, en cualquier dirección.");
        let parse = |s: &str| -> BTreeMap<String, f64> { s.lines().filter_map(|l| { let (a, b) = l.split_once('=')?; Some((a.trim().to_string(), b.trim().replace(',', ".").parse().ok()?)) }).collect() };
        let run = |eqs: &str, k: &BTreeMap<String, f64>| calc::solve(&eqs.lines().map(|s| s.to_string()).collect::<Vec<_>>(), &k.iter().map(|(a, b)| (a.clone(), *b)).collect()).map(|(v, n)| (v.into_iter().collect::<BTreeMap<_, _>>(), n));
        ui.columns(2, |c| {
            panel_title(&mut c[0], "Ecuaciones"); editor(&mut c[0], "ecuaciones", &mut self.ts.eqs, 130.0);
            panel_title(&mut c[1], "Lo que ya sabes"); editor(&mut c[1], "conocidos", &mut self.ts.known, 130.0);
        });
        ui.horizontal(|ui| {
            if ui.add(primary(ui, "Resolver")).clicked() { self.ts.solved = Some(run(&self.ts.eqs, &parse(&self.ts.known))) }
            if ui.button("Traer del modelo").on_hover_text("Usa las reglas y valores de los bloques de restricción").clicked() {
                let mut e = vec![]; let mut k = vec![];
                for x in self.m.elements.values().filter(|e| matches!(e.kind.as_str(), "ConstraintBlock" | "Block")) { e.extend(x.rules.iter().flat_map(|r| [&r.text, &r.name]).filter(|t| t.contains('=')).cloned()); k.extend(x.attrs.iter().filter(|a| a.default.trim().replace(',', ".").parse::<f64>().is_ok()).map(|a| format!("{} = {}", a.name, a.default))) }
                if e.is_empty() { self.toast("Ningún bloque tiene reglas con ecuaciones") } else { self.ts.eqs = e.join("\n"); self.ts.known = k.join("\n"); self.ts.solved = None }
            }
            soft(ui, "Funciones: sin, cos, tan, sqrt, ln, exp, min, max, pow. Potencia con ^.");
        });
        ui.add_space(8.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            match &self.ts.solved {
                Some(Ok((v, n))) => {
                    let k = parse(&self.ts.known);
                    egui::Grid::new("sol").striped(true).spacing([24.0, 4.0]).show(ui, |ui| for (a, b) in v { ui.label(ui::strong(a)); ui.label(short6(*b)); ui.label(if k.contains_key(a) { "dato" } else { "calculado" }); ui.end_row(); });
                    for x in n { bad(ui, x) }
                }
                Some(Err(e)) => bad(ui, e),
                None => {}
            }
            ui.add_space(12.0);
            ui.heading("Gráfica");
            let (x, a, b, y) = &mut self.ts.sweep;
            ui.horizontal(|ui| { ui.label("Mover"); ui.add(egui::TextEdit::singleline(x).desired_width(100.0)); ui.label("desde"); ui.add(egui::DragValue::new(a).speed(0.1)); ui.label("hasta"); ui.add(egui::DragValue::new(b).speed(0.1)); ui.label("y ver"); ui.add(egui::TextEdit::singleline(y).desired_width(100.0)); });
            let (x, a, b, y) = self.ts.sweep.clone();
            let mut k = parse(&self.ts.known);
            k.remove(&y);
            let key = egui::Id::unique("grafica");
            let sig = format!("{}|{}|{x}|{a}|{b}|{y}", self.ts.eqs, self.ts.known);
            // Solo se vuelve a calcular cuando cambia algún dato.
            let old = ui.data(|d| d.get_temp::<(String, Vec<(f64, f64)>)>(key));
            let pts = match old { Some((s, v)) if s == sig => v, _ => { let v: Vec<(f64, f64)> = (0..=60).filter_map(|i| { let t = a + (b - a) * i as f64 / 60.0; let mut k = k.clone(); k.insert(x.clone(), t); run(&self.ts.eqs, &k).ok().and_then(|r| r.0.get(&y).map(|v| (t, *v))) }).collect(); ui.data_mut(|d| d.insert_temp(key, (sig, v.clone()))); v } };
            if pts.len() > 1 { plot(ui, &pts, &x, &y) } else { soft(ui, "No se puede calcular con estos datos.") }
        });
    }

    // ---- Datos ----
    fn t_db(&mut self, ui: &mut Ui) {
        title(ui, "Base de datos", "Lee las tablas de una base real, compáralas con el modelo o consulta sus datos.");
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.ts.conn).hint_text("sqlite:C:\\datos\\ventas.db   o   Driver={PostgreSQL Unicode};Server=…;Database=…;Uid=…;Pwd=…").desired_width((ui.available_width() - 330.0).max(200.0)));
            if ui.button("Archivo SQLite…").clicked() { if let Some(f) = rfd::FileDialog::new().add_filter("SQLite", &["db", "sqlite", "sqlite3", "db3"]).add_filter("Todos", &["*"]).pick_file() { self.ts.conn = format!("sqlite:{}", f.display()); self.ts.engine = "SQLite".into() } }
            let c = self.ts.conn.trim().to_string();
            if ui.add_enabled(self.job.is_none() && !c.is_empty(), primary(ui, "Leer las tablas")).clicked() { self.ts.found = None; self.job = Some(Job::work("Leyendo la base", move || Out::Schema(db::schema(&c)))) }
        });
        soft(ui, "La conexión no se guarda en ningún lado, para que una contraseña nunca quede dentro del proyecto. Leer y comparar no cambian nada en la base.");
        ui.add_space(6.0);
        if self.job.is_some() { ui.horizontal(|ui| { ui.spinner(); ui.label("Trabajando…"); }); }
        let mut act = 0;
        match &self.ts.found {
            Some(Err(e)) => bad(ui, e),
            Some(Ok(s)) => {
                ui.horizontal(|ui| {
                    ui.label(ui::strong(format!("{} tablas, {} columnas", s.len(), s.values().map(|c| c.len()).sum::<usize>())));
                    if ui.button("Traer al modelo").clicked() { act = 1 }
                    if ui.button("Comparar con el modelo").clicked() { act = 2 }
                    ui.label("Motor"); combo(ui, "mot", &mut self.ts.engine, codegen::DBS, 120.0);
                });
                ui.label(s.keys().take(40).cloned().collect::<Vec<_>>().join(", "));
            }
            None => {}
        }
        if let (true, Some(Ok(s))) = (act > 0, self.ts.found.clone()) {
            if act == 1 { self.snap(); let p = self.target_package(); let v = db::import(&mut self.m, &s, p); self.imported(&ui.ctx().clone(), v, p, "Base de datos", "Database", "tablas"); return }
            self.ts.diff = Some(db::compare(&self.m, &s, &self.ts.engine));
        }
        if let Some((d, sql)) = &self.ts.diff {
            ui.add_space(6.0);
            if d.is_empty() { ui.label(ui::strong("La base y el modelo son iguales.")); }
            egui::ScrollArea::vertical().id_salt("dbd").max_height(170.0).show(ui, |ui| egui::Grid::new("dbdiff").striped(true).spacing([20.0, 4.0]).show(ui, |ui| for (t, x) in d { ui.label(ui::strong(t)); ui.label(x); ui.end_row(); }));
            if !sql.is_empty() && ui.button("Poner abajo el SQL que falta en la base").clicked() { self.ts.conn_sql = sql.clone() }
        }
        ui.add_space(8.0);
        panel_title(ui, "Consultar la base");
        editor(ui, "sql-base", &mut self.ts.conn_sql, 90.0);
        ui.horizontal(|ui| {
            let (c, q) = (self.ts.conn.trim().to_string(), self.ts.conn_sql.trim().to_string());
            let reads = db::reads_only(&q);
            let empty = q.is_empty();
            if ui.add_enabled(self.job.is_none() && !c.is_empty() && !empty, primary(ui, "Ejecutar")).clicked() {
                // Todo lo que no sea una lectura pide confirmación: cambia datos reales.
                if reads || rfd::MessageDialog::new().set_title("Cambiar la base de datos").set_description("Esta orden puede cambiar o borrar datos reales. ¿Ejecutarla?").set_buttons(rfd::MessageButtons::YesNo).show() == rfd::MessageDialogResult::Yes { self.ts.rows = None; self.job = Some(Job::work("Consultando la base", move || Out::Table(db::query(&c, &q)))) }
            }
            if !reads && !empty { bad(ui, "Esta orden puede cambiar datos: se pedirá confirmación") }
        });
        match &self.ts.rows { Some(Ok(t)) => { results(ui, "base", t); } Some(Err(e)) => bad(ui, e), None => {} }
    }
    fn t_schemas(&mut self, ui: &mut Ui) {
        title(ui, "Esquemas y texto", "Escribe el modelo en formatos que leen otras herramientas.");
        let mut scope = self.ts.from;
        if scope == 0 { scope = self.target_package() }
        ui.horizontal(|ui| {
            for f in ["XSD", "JSON Schema", "WSDL", "PlantUML", "Mermaid"] { ui.selectable_value(&mut self.ts.fmt, f.into(), f); }
            ui.add_space(12.0);
            if !matches!(self.ts.fmt.as_str(), "PlantUML" | "Mermaid") { ui.label("De"); pack(ui, &self.m, "sch", &mut scope); }
        });
        self.ts.from = scope;
        let ids: Vec<Id> = self.m.elements.values().filter(|e| self.m.inside(e.id, scope) && (codegen::is_code(e) || e.kind == "Table" || e.kind.starts_with("Xsd"))).map(|e| e.id).collect();
        let did = self.current().or_else(|| self.tabs.iter().rev().find_map(|t| match t { Tab::Diagram(d) => Some(*d), _ => None })).filter(|d| self.m.diagrams.contains_key(d));
        let (text, ext, name) = match self.ts.fmt.as_str() {
            "XSD" => (schema::xsd(&self.m, &ids), "xsd", self.m.name_of(scope)),
            "JSON Schema" => (schema::json_schema(&self.m, &ids), "json", self.m.name_of(scope)),
            "WSDL" => match self.m.elements.values().find(|e| self.m.inside(e.id, scope) && !e.ops.is_empty() && matches!(e.kind.as_str(), "Interface" | "PortType" | "WsdlPortType")).or_else(|| self.m.elements.values().find(|e| self.m.inside(e.id, scope) && !e.ops.is_empty())) { Some(e) => (schema::wsdl(&self.m, e), "wsdl", e.name.clone()), None => ("Este paquete no tiene interfaces con operaciones.".into(), "", String::new()) },
            f => match did { Some(d) => { let d = &self.m.diagrams[&d]; (if f == "Mermaid" { schema::mermaid(&self.m, d) } else { schema::plantuml(&self.m, d) }, if f == "Mermaid" { "mmd" } else { "puml" }, d.name.clone()) } None => ("Abre primero un diagrama.".into(), "", String::new()) },
        };
        ui.horizontal(|ui| {
            if ui.add_enabled(!ext.is_empty(), primary(ui, "Guardar archivo")).clicked() { self.export("Guardar", &name, ext, text.clone().into_bytes()) }
            if ui.button("Copiar").clicked() { ui.ctx().copy_text(text.clone()); self.toast("Copiado") }
            if ui.button("Importar un XSD…").clicked() { self.run(&ui.ctx().clone(), Act::ImportXsd) }
            if ui.button("Crear un diagrama desde texto").clicked() { self.open(Tab::Text) }
        });
        ui.add_space(6.0);
        Self::code_view(ui, "esquema", &text);
    }
    fn t_states(&mut self, ui: &mut Ui) {
        title(ui, "Estados a código", "La tabla de cambios de una máquina de estados y el código que la hace funcionar.");
        let ds: Vec<Id> = self.m.diagrams.values().filter(|d| d.kind == "State").map(|d| d.id).collect();
        let Some(first) = ds.first().copied() else { soft(ui, "Crea un diagrama de estados para ver aquí su código."); return };
        let mut d = if ds.contains(&self.ts.to) { self.ts.to } else { first };
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("est-d").width(230.0).selected_text(self.m.name_of(d)).show_ui(ui, |ui| for i in &ds { ui.selectable_value(&mut d, *i, self.m.name_of(*i)); });
            combo(ui, "est-l", &mut self.ts.lang, &["Java", "C#", "Python", "JavaScript"], 120.0);
        });
        self.ts.to = d;
        let g = &self.m.diagrams[&d];
        let (start, states, ts) = transform::transitions(&self.m, g);
        let code = transform::state_code(&self.m, g, &self.ts.lang);
        let mut evs: Vec<String> = ts.iter().map(|t| t.1.clone()).collect();
        evs.sort(); evs.dedup();
        ui.add_space(8.0);
        egui::ScrollArea::horizontal().id_salt("est-t").show(ui, |ui| egui::Grid::new("estados").striped(true).spacing([18.0, 5.0]).show(ui, |ui| {
            ui.label(ui::strong("Estado")); for e in &evs { ui.label(ui::strong(e)); } ui.end_row();
            for s in &states { ui.label(if *s == start { format!("{s} (inicial)") } else { s.clone() }); for e in &evs { ui.label(ts.iter().filter(|t| t.0 == *s && t.1 == *e).map(|t| if t.2.is_empty() { t.3.clone() } else { format!("{} [{}]", t.3, t.2) }).collect::<Vec<_>>().join(", ")); } ui.end_row(); }
        }));
        ui.add_space(8.0);
        let (ext, name) = (codegen::ext(&self.ts.lang).to_string(), codegen::ident(&g.name));
        ui.horizontal(|ui| { if ui.add(primary(ui, "Guardar archivo")).clicked() { self.export("Guardar código", &name, &ext, code.clone().into_bytes()) } if ui.button("Copiar").clicked() { ui.ctx().copy_text(code.clone()) } });
        Self::code_view(ui, "est-c", &code);
    }
    fn t_text(&mut self, ui: &mut Ui) {
        title(ui, "Diagrama desde texto", "Escribe palabras y flechas, o pega un registro con líneas «A -> B: mensaje», y obtén el diagrama.");
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.ts.text_name).desired_width(240.0));
            if ui.add(primary(ui, "Crear diagrama")).clicked() {
                let p = self.target_package();
                let mut m = self.m.clone();
                match crate::mcp::text_diagram(&mut m, &self.ts.text, self.ts.text_name.trim(), p, Self::sizer(ui.ctx())) { Ok(d) => { self.snap(); self.m = m; self.open(Tab::Diagram(d)) } Err(e) => self.toast(e) }
            }
            ui.menu_button("Ejemplos  ▾", |ui| for (n, t) in [("Clases", "class Cliente {\n  -nombre: String\n}\nclass Pedido\nCliente \"1\" --> \"0..*\" Pedido : realiza"), ("Secuencia", "actor Cliente\nparticipant Tienda\nparticipant Banco\nCliente -> Tienda: comprar()\nTienda -> Banco: cobrar(monto)\nBanco --> Tienda: aprobado\nTienda --> Cliente: recibo"), ("Casos de uso", "actor Vendedor\nusecase Registrar_venta\nusecase Consultar_precio\nVendedor --> Registrar_venta\nRegistrar_venta ..> Consultar_precio : include"), ("Estados", "state Nuevo\nstate Pagado\nstate Enviado\nNuevo --> Pagado : pagar\nPagado --> Enviado : enviar")] { if ui.button(n).clicked() { self.ts.text = t.into(); self.ts.text_name = n.into() } });
        });
        ui.add_space(6.0);
        let h = ui.available_height() - 30.0;
        editor(ui, "texto-dia", &mut self.ts.text, h);
        soft(ui, "Tipos: class, interface, enum, actor, usecase, component, database, node, state, participant. Flechas: -->, ..>, --|>, ..|>, *--, o--.");
    }

    // ---- Equipo ----
    fn t_audit(&mut self, ui: &mut Ui) {
        title(ui, "Auditoría", "Cada vez que se guarda queda anotado quién cambió qué.");
        let mut on = self.m.audit_on;
        ui.horizontal(|ui| {
            if ui.checkbox(&mut on, "Anotar los cambios").changed() { self.snap(); self.m.audit_on = on }
            ui.add(egui::TextEdit::singleline(&mut self.ts.filter).hint_text("Filtrar").desired_width(200.0));
            if !self.m.audit.is_empty() { let t: db::Table = (["Fecha", "Quién", "Cambio", "Tipo", "Nombre"].map(String::from).to_vec(), self.m.audit.iter().map(|a| vec![a.when.clone(), a.who.clone(), a.action.clone(), a.kind.clone(), a.name.clone()]).collect()); if ui.button("Exportar").clicked() { self.export("Exportar auditoría", "Auditoría", "csv", to_csv(&t).into_bytes()) } }
        });
        ui.add_space(8.0);
        if self.m.audit.is_empty() { soft(ui, if self.m.audit_on { "Las anotaciones aparecerán al guardar." } else { "Activa la casilla para empezar." }) }
        let f = self.ts.filter.to_lowercase();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| egui::Grid::new("aud").striped(true).spacing([20.0, 4.0]).show(ui, |ui| for a in self.m.audit.iter().rev().filter(|a| f.is_empty() || [&a.who, &a.kind, &a.name, &a.action].iter().any(|s| s.to_lowercase().contains(&f))).take(500) { ui.label(&a.when); ui.label(&a.who); ui.label(egui::RichText::new(&a.action).color(diff_tone(&a.action))); ui.label(&a.kind); ui.label(&a.name); ui.end_row(); }));
    }
    fn t_people(&mut self, ui: &mut Ui) {
        title(ui, "Personas", "Quién participa y cuánto trabajo tiene asignado.");
        let mut v = self.m.people.clone();
        ui.horizontal(|ui| {
            if ui.add(primary(ui, "Agregar persona")).clicked() { v.push(Person { name: String::new(), role: String::new(), hours: 40.0 }) }
            let miss: Vec<String> = { let mut m: Vec<String> = self.m.tasks.iter().map(|t| t.owner.clone()).filter(|o| !o.is_empty() && !v.iter().any(|p| p.name == *o)).collect(); m.sort(); m.dedup(); m };
            if !miss.is_empty() && ui.button("Traer a los responsables de las tareas").clicked() { v.extend(miss.into_iter().map(|n| Person { name: n, role: String::new(), hours: 40.0 })) }
        });
        ui.add_space(8.0);
        let mut gone = None;
        if v.is_empty() { soft(ui, "Todavía no hay personas. Agrégalas para repartir las tareas y ver la carga de cada una."); }
        else { egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| egui::Grid::new("per").striped(true).spacing([14.0, 6.0]).show(ui, |ui| {
            for t in ["Nombre", "Función", "Horas por semana", "Pendientes", "Días de trabajo", ""] { ui.label(ui::strong(t)); } ui.end_row();
            for (i, p) in v.iter_mut().enumerate() {
                ui.push_id((i, 0), |ui| ui.add(egui::TextEdit::singleline(&mut p.name).desired_width(190.0)));
                ui.push_id((i, 1), |ui| ui.add(egui::TextEdit::singleline(&mut p.role).desired_width(170.0)));
                ui.push_id((i, 2), |ui| ui.add(egui::DragValue::new(&mut p.hours).range(0.0..=168.0)));
                let ts: Vec<&Task> = self.m.tasks.iter().filter(|t| t.owner == p.name && t.state != "Terminada").collect();
                ui.label(ts.len().to_string());
                // Días que faltan, ajustados a las horas que trabaja cada semana.
                let d: f32 = ts.iter().map(|t| t.days as f32 * (100 - t.percent.min(100)) as f32 / 100.0).sum::<f32>() * 40.0 / p.hours.max(1.0);
                let (r, _) = ui.allocate_exact_size(vec2(180.0, 20.0), Sense::hover());
                ui.painter().rect_filled(Rect::from_min_size(r.min + vec2(0.0, 4.0), vec2((d * 5.0).min(130.0), 12.0)), 3, if d > 20.0 { tone("Fallida") } else { pal(ui).accent });
                ui.painter().text(pos2(r.left() + (d * 5.0).min(130.0) + 6.0, r.center().y), Align2::LEFT_CENTER, format!("{d:.0}"), FontId::proportional(12.0), pal(ui).text);
                if ui::icon_button(ui, "xmark", "Quitar", false).clicked() { gone = Some(i) }
                ui.end_row();
            }
        })); }
        if let Some(i) = gone { v.remove(i); }
        if v != self.m.people { self.snap_key("personas"); self.m.people = v }
    }
    fn t_stereos(&mut self, ui: &mut Ui) {
        title(ui, "Estereotipos propios", "Crea tus propias figuras a partir de las que ya existen. Aparecen al final de las herramientas en todos los diagramas.");
        let mut v = self.m.stereos.clone();
        if ui.add(primary(ui, "Agregar estereotipo")).clicked() { v.push(Stereo { name: format!("propio{}", v.len() + 1), base: "Class".into(), fill: [222, 234, 243], tags: String::new() }) }
        ui.add_space(8.0);
        let mut gone = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| for (i, s) in v.iter_mut().enumerate() { ui.push_id(i, |ui| ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut s.name).desired_width(150.0));
            ui.label("basado en");
            egui::ComboBox::from_id_salt("b").width(190.0).height(380.0).selected_text(kinds::label(&s.base)).show_ui(ui, |ui| for k in kinds::KINDS { ui.selectable_value(&mut s.base, k.key.to_string(), k.label); });
            ui.color_edit_button_srgb(&mut s.fill);
            ui.add(egui::TextEdit::singleline(&mut s.tags).hint_text("Etiquetas: dueño, costo=0").desired_width(260.0));
            if ui::icon_button(ui, "xmark", "Quitar", false).clicked() { gone = Some(i) }
        })); });
        if let Some(i) = gone { v.remove(i); }
        if v != self.m.stereos { self.snap_key("estereos"); self.m.stereos = v }
    }
    fn t_calendar(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        title(ui, "Calendario", "Las tareas en su fecha. El primer día se cambia en Datos del proyecto.");
        let start = parse_date(&self.m.start).unwrap_or_else(today);
        let (y, m, _) = civil(today());
        let (y, m) = *self.ts.month.get_or_insert((y, m));
        ui.horizontal(|ui| {
            if ui.button("‹ Anterior").clicked() { self.ts.month = Some(if m == 1 { (y - 1, 12) } else { (y, m - 1) }) }
            ui.label(egui::RichText::new(format!("{} {y}", MONTHS[m as usize - 1])).font(bold(16.0)));
            if ui.button("Siguiente ›").clicked() { self.ts.month = Some(if m == 12 { (y + 1, 1) } else { (y, m + 1) }) }
            if ui.button("Hoy").clicked() { self.ts.month = None }
            if ui.button("Nueva tarea").clicked() { self.new_task() }
        });
        ui.add_space(6.0);
        let first = days(y, m, 1);
        let lead = (first + 3).rem_euclid(7); // 1970-01-01 fue jueves; la semana empieza en lunes.
        let last = days(if m == 12 { y + 1 } else { y }, if m == 12 { 1 } else { m + 1 }, 1);
        let rows = ((lead + last - first) as f32 / 7.0).ceil();
        let area = ui.available_rect_before_wrap();
        let (w, h) = (area.width() / 7.0, ((area.height() - 24.0) / rows).max(60.0));
        for (i, n) in ["Lunes", "Martes", "Miércoles", "Jueves", "Viernes", "Sábado", "Domingo"].iter().enumerate() { ui.painter().text(area.min + vec2(w * i as f32 + 6.0, 10.0), Align2::LEFT_CENTER, n, bold(12.0), p.soft); }
        let mut ed = None;
        for d in first..last {
            let k = lead + d - first;
            let r = Rect::from_min_size(area.min + vec2((k % 7) as f32 * w, 24.0 + (k / 7) as f32 * h), vec2(w, h));
            ui.painter().rect(r, 0, if d == today() { p.tint } else if k % 7 > 4 { p.panel } else { p.card }, Stroke::new(1.0, p.line), StrokeKind::Middle);
            ui.painter().text(r.min + vec2(7.0, 11.0), Align2::LEFT_CENTER, (d - first + 1).to_string(), bold(12.0), p.text);
            let ts: Vec<&Task> = self.m.tasks.iter().filter(|t| (start + t.start as i64..start + (t.start + t.days) as i64).contains(&d)).collect();
            let fit = (((h - 22.0) / 18.0) as usize).max(1);
            for (i, t) in ts.iter().take(fit).enumerate() {
                let q = Rect::from_min_size(r.min + vec2(3.0, 21.0 + i as f32 * 18.0), vec2(w - 6.0, 16.0));
                let resp = ui.interact(q, ui.scope_id().with((d, t.id)), Sense::click());
                ui.painter().rect_filled(q, 3, tone(&t.state));
                ui.painter().with_clip_rect(q).text(q.left_center() + vec2(5.0, 0.0), Align2::LEFT_CENTER, &t.title, FontId::proportional(11.0), Color32::WHITE);
                if resp.on_hover_text(format!("{} · {}", t.title, if t.owner.is_empty() { "Sin responsable" } else { &t.owner })).clicked() { ed = Some((*t).clone()) }
            }
            if ts.len() > fit { ui.painter().text(r.right_top() + vec2(-6.0, 11.0), Align2::RIGHT_CENTER, format!("+{}", ts.len() - fit), FontId::proportional(11.0), p.soft); }
        }
        if let Some(t) = ed { self.dialog = Some(crate::app::Dialog::Task(t, false)) }
    }
    fn t_reviews(&mut self, ui: &mut Ui) {
        title(ui, "Conversación y revisiones", "Todo lo que se ha comentado sobre los elementos. Las revisiones quedan abiertas hasta que alguien las resuelve.");
        if let Some(Item::Element(id)) = self.focus_item.filter(|i| matches!(i, Item::Element(e) if self.m.elements.contains_key(e))) {
            ui.horizontal(|ui| {
                ui.label(format!("Sobre «{}»:", self.m.name_of(id)));
                ui.add(egui::TextEdit::singleline(&mut self.ts.note).hint_text("Escribe un comentario").desired_width(380.0));
                let ok = !self.ts.note.trim().is_empty();
                for (t, r) in [("Comentar", false), ("Pedir revisión", true)] { if ui.add_enabled(ok, egui::Button::new(t)).clicked() { self.comment(id, r) } }
            });
        } else { soft(ui, "Elige un elemento para comentarlo.") }
        ui.checkbox(&mut self.ts.deep, "Ver también lo resuelto");
        ui.add_space(8.0);
        let (mut go, mut done) = (None, None);
        let mut v: Vec<(Id, usize, &Comment)> = self.m.elements.values().flat_map(|e| e.talk.iter().enumerate().map(move |(i, c)| (e.id, i, c))).filter(|x| self.ts.deep || (x.2.review && !x.2.done)).collect();
        v.sort_by(|a, b| b.2.when.cmp(&a.2.when));
        if v.is_empty() { soft(ui, "No hay nada pendiente.") }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| for (id, i, c) in v {
            egui::Frame::new().fill(pal(ui).panel).stroke(Stroke::new(1.0, pal(ui).line)).corner_radius(5).inner_margin(10).show(ui, |ui| {
                ui.set_width(ui.available_width() - 4.0);
                ui.horizontal(|ui| { if ui.link(self.m.name_of(id)).clicked() { go = Some(id) } soft(ui, format!("{} · {}", c.who, c.when)); if c.review { ui.label(egui::RichText::new(if c.done { "Resuelta" } else { "Revisión pendiente" }).color(if c.done { tone("Terminada") } else { tone("Fallida") })); if ui.small_button(if c.done { "Abrir de nuevo" } else { "Resolver" }).clicked() { done = Some((id, i)) } } });
                ui.label(&c.text);
            });
        });
        if let Some((e, i)) = done { self.snap(); let c = &mut self.m.elements.get_mut(&e).unwrap().talk[i]; c.done = !c.done }
        if let Some(i) = go { self.goto(Item::Element(i)) }
    }
    fn comment(&mut self, id: Id, review: bool) {
        let c = Comment { who: self.who(), when: now_text(), text: std::mem::take(&mut self.ts.note).trim().into(), review, done: false };
        self.snap();
        self.m.elements.get_mut(&id).unwrap().talk.push(c);
    }
    fn t_patterns(&mut self, ui: &mut Ui) {
        title(ui, "Patrones y marcos", "Agrega de una vez un diseño conocido o la estructura completa de un proyecto.");
        ui.add(egui::TextEdit::singleline(&mut self.ts.filter).hint_text("Filtrar").desired_width(240.0));
        let f = self.ts.filter.to_lowercase();
        let (mut pat, mut fw) = (None, None);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.columns(2, |c| {
                let mut g = "";
                for (i, (n, gr, t, _)) in transform::PATTERNS.iter().enumerate() {
                    if !f.is_empty() && !format!("{n} {gr} {t}").to_lowercase().contains(&f) { continue }
                    if *gr != g { g = gr; panel_title(&mut c[0], g) }
                    c[0].horizontal(|ui| { if ui.button("Agregar").clicked() { pat = Some(i) } ui.vertical(|ui| { ui.label(ui::strong(*n)); soft(ui, *t); }); });
                }
                panel_title(&mut c[1], "Marcos de trabajo");
                for (i, (n, t, v)) in transform::FRAMEWORKS.iter().enumerate() {
                    if !f.is_empty() && !format!("{n} {t}").to_lowercase().contains(&f) { continue }
                    c[1].horizontal(|ui| { if ui.button("Agregar").clicked() { fw = Some(i) } ui.vertical(|ui| { ui.label(ui::strong(*n)); soft(ui, format!("{t}. {} paquetes.", v.len())); }); });
                }
            });
        });
        if let Some(i) = pat {
            let (n, _, _, t) = transform::PATTERNS[i];
            self.snap();
            let r = self.target_package();
            let p = self.m.add_package(n, r);
            match crate::mcp::text_diagram(&mut self.m, t, n, p, Self::sizer(ui.ctx())) { Ok(d) => self.open(Tab::Diagram(d)), Err(e) => { self.run(&ui.ctx().clone(), Act::Undo); self.toast(e) } }
        }
        if let Some(i) = fw { let (n, _, v) = transform::FRAMEWORKS[i]; self.snap(); let r = self.m.root(); let p = self.m.add_package(n, r); for x in v { let k = self.m.add_package(x, p); self.m.add_diagram("Package", x, k); } self.focus_item = Some(Item::Package(p)); self.reveal = Some(p); self.cfg.browser = true; self.toast(format!("Se creó «{n}» en el explorador")) }
    }
    fn t_team(&mut self, ui: &mut Ui) {
        title(ui, "Compartir", "Varias personas pueden trabajar en el mismo archivo, y cada versión puede quedar guardada en un historial.");
        let Some(p) = self.path.clone() else { ui.label("Guarda primero el proyecto en un archivo."); if ui.add(primary(ui, "Guardar proyecto")).clicked() { self.run(&ui.ctx().clone(), Act::Save) } return };
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.heading("Archivo compartido");
            ui.label("Pon el proyecto en una carpeta que todos puedan abrir (red, OneDrive, Google Drive o Dropbox) y ábranlo desde ahí. Lo que guarde una persona aparece en las ventanas de las demás en uno o dos segundos, y los cambios de todos se unen solos.");
            ui.horizontal(|ui| { soft(ui, p.display().to_string()); if ui.button("Abrir la carpeta").clicked() { if let Some(d) = p.parent() { let _ = open::that(d); } } if ui.button("Revisar cambios ahora").clicked() { self.sync() } });
            ui.add_space(14.0);
            ui.heading("Historial con Git");
            if !self.ts.asked { self.ts.asked = true; let r = team::has_repo(&p); self.ts.repo = Some(r); if r { self.ts.versions = Some(team::versions(&p)) } }
            if self.ts.repo != Some(true) {
                ui.label("La carpeta del proyecto todavía no guarda su historial.");
                if ui.add(primary(ui, "Empezar un historial en esa carpeta")).clicked() { match p.parent().ok_or("Sin carpeta".to_string()).and_then(|d| team::git(d, &["init"])) { Ok(_) => self.ts.asked = false, Err(e) => self.toast(e) } }
                return;
            }
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.ts.commit).hint_text("Qué cambió en esta versión").desired_width(360.0));
                if ui.add_enabled(!self.ts.commit.trim().is_empty(), primary(ui, "Guardar versión")).clicked() { self.run(&ui.ctx().clone(), Act::Save); if !self.dirty { match team::commit(&p, self.ts.commit.trim(), &self.who()) { Ok(_) => { self.ts.commit.clear(); self.ts.asked = false; self.toast("Versión guardada en el historial") } Err(e) => self.toast(e) } } }
                for (t, a, d) in [("Recibir", "pull", "Trae las versiones de la dirección que ya tiene configurada la carpeta"), ("Enviar", "push", "Publica tus versiones en la dirección que ya tiene configurada la carpeta")] { if ui.button(t).on_hover_text(d).clicked() { let args: &[&str] = if a == "pull" { &["pull", "--ff-only"] } else { &["push"] }; match team::git(p.parent().unwrap(), args) { Ok(_) => { self.ts.asked = false; self.sync(); self.toast("Listo") } Err(e) => self.toast(e.lines().last().unwrap_or("No se pudo").to_string()) } } }
            });
            ui.add_space(6.0);
            let (mut cmp, mut old) = (None, None);
            match &self.ts.versions {
                Some(Ok(v)) if v.is_empty() => soft(ui, "Todavía no hay versiones."),
                Some(Ok(v)) => { egui::Grid::new("git").striped(true).spacing([16.0, 5.0]).show(ui, |ui| for x in v { ui.label(&x.when); ui.label(&x.who); ui.label(ui::strong(&x.text)); if ui.small_button("Comparar").clicked() { cmp = Some(x.hash.clone()) } if ui.small_button("Volver a esta").clicked() { old = Some(x.hash.clone()) } ui.end_row(); }); }
                Some(Err(e)) => bad(ui, e),
                None => {}
            }
            if let Some(h) = cmp { match team::old(&p, &h) { Ok(o) => { self.ts.compare = Model::diff(&o, &self.m); if self.ts.compare.is_empty() { self.toast("Es igual a lo que tienes abierto") } } Err(e) => self.toast(e) } }
            if let Some(h) = old { match team::old(&p, &h) { Ok(o) => { self.snap(); self.m = o; self.restored(); self.toast("Se recuperó esa versión. Puedes deshacer con Ctrl+Z.") } Err(e) => self.toast(e) } }
            if !self.ts.compare.is_empty() { ui.add_space(8.0); ui.heading("Cambios desde esa versión"); egui::Grid::new("gitd").striped(true).spacing([18.0, 4.0]).show(ui, |ui| for (a, t, n) in self.ts.compare.iter().take(300) { ui.label(egui::RichText::new(*a).color(diff_tone(a))); ui.label(t); ui.label(n); ui.end_row(); }); }
        });
    }
    fn t_ai(&mut self, ui: &mut Ui) {
        title(ui, "Asistente de IA (MCP)", "Un asistente como Claude puede leer tu proyecto, crear diagramas y corregirlos mientras los ves cambiar en esta ventana.");
        let exe = std::env::current_exe().unwrap_or_default();
        let file = if self.ts.ai_file { self.path.clone() } else { None };
        let cfg = serde_json::to_string_pretty(&serde_json::json!({"mcpServers": {"diagramer": crate::mcp::config(&exe, file.as_deref())}})).unwrap_or_default();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.heading("1. Comprueba que funciona");
            ui.horizontal(|ui| {
                if ui.add_enabled(self.job.is_none(), primary(ui, "Probar la conexión")).clicked() { self.ts.probe = None; let (e, f) = (exe.clone(), file.clone().or_else(|| self.path.clone())); self.job = Some(Job::work("Probando el asistente", move || Out::Text(crate::mcp::probe(&e, f.as_deref())))) }
                if self.job.is_some() { ui.spinner(); }
                match &self.ts.probe { Some(Ok(t)) => { ui.label(egui::RichText::new(t).color(if ui.visuals().dark_mode { Color32::from_rgb(130, 205, 140) } else { tone("Terminada") })); } Some(Err(e)) => bad(ui, e), None => {} }
            });
            ui.add_space(12.0);
            ui.heading("2. Conéctalo");
            if self.path.is_some() { ui.checkbox(&mut self.ts.ai_file, "Usar siempre este proyecto (si no, el asistente abre el último que hayas guardado)"); } else { soft(ui, "El asistente trabaja con proyectos guardados. Guarda este para que pueda verlo.") }
            let app = std::env::var_os("APPDATA").map(|d| std::path::PathBuf::from(d).join("Claude"));
            ui.horizontal(|ui| {
                let there = app.as_ref().is_some_and(|d| d.is_dir());
                if ui.add_enabled(there, primary(ui, "Agregarlo a Claude de escritorio")).on_disabled_hover_text("Claude de escritorio no está instalado en esta computadora").clicked() { match crate::mcp::install(&app.clone().unwrap().join("claude_desktop_config.json"), &exe, file.as_deref()) { Ok(_) => self.toast("Listo. Cierra Claude por completo y vuelve a abrirlo."), Err(e) => self.toast(e) } }
                if ui.button("Copiar los ajustes").on_hover_text("Para cualquier otro programa que acepte MCP").clicked() { ui.ctx().copy_text(cfg.clone()); self.toast("Ajustes copiados") }
                if ui.button("Copiar la orden para Claude Code").clicked() { ui.ctx().copy_text(format!("claude mcp add diagramer -- \"{}\" --mcp{}", exe.display(), file.as_ref().map(|f| format!(" \"{}\"", f.display())).unwrap_or_default())); self.toast("Orden copiada") }
            });
            ui.add_space(6.0);
            let mut c = cfg.as_str();
            ui.add(egui::TextEdit::multiline(&mut c).code_editor().desired_rows(8).desired_width(720.0));
            ui.add_space(12.0);
            ui.heading("3. Pídele cosas");
            for t in ["«Revisa mi proyecto y dime qué requisitos no tienen quién los realice»", "«Crea un diagrama de clases para una biblioteca y ordénalo»", "«Convierte estas clases en tablas de PostgreSQL»"] { ui.label(t); }
            ui.add_space(12.0);
            let tools = crate::mcp::tools();
            egui::CollapsingHeader::new(format!("Lo que puede hacer ({} funciones)", tools.len())).show(ui, |ui| egui::Grid::new("mcp-t").striped(true).spacing([18.0, 4.0]).show(ui, |ui| for t in &tools { ui.label(egui::RichText::new(t["name"].as_str().unwrap_or("")).monospace()); ui.label(if t["annotations"]["readOnlyHint"] == true { "Solo lee" } else { "Cambia el proyecto" }); ui.end_row(); }));
            soft(ui, "El asistente respeta los candados, y lo que cambie se puede deshacer aquí con Ctrl+Z.");
        });
    }
    fn t_setup(&mut self, ui: &mut Ui) {
        title(ui, "Datos del proyecto", "Lo que identifica al proyecto y cómo se numeran las cosas nuevas.");
        let (mut n, mut a, mut s, mut c) = (self.m.name.clone(), self.m.author.clone(), self.m.start.clone(), self.m.counters.clone());
        egui::Grid::new("dat").spacing([14.0, 8.0]).show(ui, |ui| {
            ui.label("Nombre"); ui.add(egui::TextEdit::singleline(&mut n).desired_width(320.0)); ui.end_row();
            ui.label("Autor de lo nuevo"); ui.add(egui::TextEdit::singleline(&mut a).desired_width(320.0)); ui.end_row();
            ui.label("Tu nombre"); ui.add(egui::TextEdit::singleline(&mut self.cfg.author).hint_text("Aparece en comentarios y auditoría").desired_width(320.0)); ui.end_row();
            ui.label("Primer día"); ui.horizontal(|ui| { ui.add(egui::TextEdit::singleline(&mut s).hint_text("AAAA-MM-DD").desired_width(110.0)); if ui.button("Hoy").clicked() { s = now_text()[..10].into() } if !s.is_empty() && parse_date(&s).is_none() { bad(ui, "Escríbelo como 2026-03-15") } }); ui.end_row();
        });
        ui.add_space(14.0);
        ui.heading("Numeración automática");
        soft(ui, "Los elementos nuevos de estos tipos reciben su número antes del nombre, por ejemplo REQ-001.");
        let mut gone = None;
        for (i, (k, p, x)) in c.iter_mut().enumerate() { ui.push_id(i, |ui| ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("k").width(200.0).height(380.0).selected_text(kinds::label(k)).show_ui(ui, |ui| for q in kinds::KINDS { ui.selectable_value(k, q.key.to_string(), q.label); });
            ui.add(egui::TextEdit::singleline(p).hint_text("REQ-").desired_width(90.0));
            ui.label("último número"); ui.add(egui::DragValue::new(x));
            if ui::icon_button(ui, "xmark", "Quitar", false).clicked() { gone = Some(i) }
        })); }
        if let Some(i) = gone { c.remove(i); }
        if ui.button("Agregar numeración").clicked() { c.push(("Requirement".into(), "REQ-".into(), 0)) }
        if n != self.m.name || a != self.m.author || s != self.m.start || c != self.m.counters { self.snap_key("proy"); self.m.name = n; self.m.author = a; self.m.start = s; self.m.counters = c }
    }

    // ---- Pestañas de propiedades ----
    pub fn more_props(&mut self, ui: &mut Ui, e: &mut Element, tab: usize) {
        match tab {
            5 => {
                let mut gone = None;
                for (i, r) in e.rules.iter_mut().enumerate() { ui.push_id(i, |ui| {
                    ui.horizontal(|ui| { ui.add(egui::TextEdit::singleline(&mut r.name).hint_text("Regla").desired_width(ui.available_width() - 40.0)); if ui::icon_button(ui, "xmark", "Quitar", false).clicked() { gone = Some(i) } });
                    ui.horizontal(|ui| { combo(ui, "t", &mut r.kind, &["Invariante", "Precondición", "Poscondición", "Proceso", "Ecuación"], 120.0); combo(ui, "s", &mut r.state, &["Propuesta", "Aprobada", "Validada"], 105.0); });
                    ui.add(egui::TextEdit::multiline(&mut r.text).hint_text("Qué debe cumplirse").desired_rows(2).desired_width(f32::INFINITY));
                    ui.separator();
                }); }
                if let Some(i) = gone { e.rules.remove(i); }
                if ui.button("Agregar regla").clicked() { e.rules.push(Rule { name: "Regla nueva".into(), kind: "Invariante".into(), state: "Propuesta".into(), text: String::new() }) }
            }
            6 => {
                let mut gone = None;
                let mut act = None;
                for (i, s) in e.scenarios.iter_mut().enumerate() { ui.push_id(i, |ui| {
                    ui.horizontal(|ui| { ui.add(egui::TextEdit::singleline(&mut s.name).hint_text("Escenario").desired_width(ui.available_width() - 150.0)); combo(ui, "t", &mut s.kind, &["Básico", "Alterno", "Excepción"], 90.0); if ui::icon_button(ui, "xmark", "Quitar", false).clicked() { gone = Some(i) } });
                    let mut del = None;
                    for (j, x) in s.steps.iter_mut().enumerate() { ui.push_id(j, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(format!("{}.", j + 1));
                            if ui::icon_button(ui, if x.system { "laptop-code" } else { "user-tie" }, if x.system { "Lo hace el sistema (clic para cambiar)" } else { "Lo hace la persona (clic para cambiar)" }, false).clicked() { x.system = !x.system }
                            ui.add(egui::TextEdit::singleline(&mut x.text).hint_text("Qué pasa").desired_width(ui.available_width() - 40.0));
                            if ui::icon_button(ui, "xmark", "Quitar paso", false).clicked() { del = Some(j) }
                        });
                        ui.horizontal(|ui| { ui.add_space(46.0); ui.add(egui::TextEdit::singleline(&mut x.branch).hint_text("Y si no… (opcional)").desired_width(ui.available_width() - 40.0)); });
                    }); }
                    if let Some(j) = del { s.steps.remove(j); }
                    ui.horizontal(|ui| { if ui.button("Agregar paso").clicked() { let sys = s.steps.last().is_some_and(|x| !x.system); s.steps.push(Step { system: sys, ..Default::default() }) } if !s.steps.is_empty() { if ui.button("Crear diagrama").clicked() { act = Some(i) } } });
                    ui.separator();
                }); }
                if let Some(i) = gone { e.scenarios.remove(i); }
                ui.horizontal(|ui| {
                    if ui.button("Agregar escenario").clicked() { e.scenarios.push(Scenario { name: if e.scenarios.is_empty() { "Flujo básico".into() } else { format!("Alternativa {}", e.scenarios.len()) }, kind: if e.scenarios.is_empty() { "Básico".into() } else { "Alterno".into() }, steps: vec![Step::default()] }) }
                    if !e.scenarios.is_empty() && ui.button("Crear pruebas").clicked() { self.snap(); let n = transform::scenario_tests(&mut self.m, e.id); self.toast(format!("Se crearon {n} pruebas")) }
                });
                if let Some(i) = act { self.snap(); let p = self.m.package_of(e.id); let n = e.scenarios[i].name.clone(); let v = transform::scenario_activity(&mut self.m, e.id, i, p); if !v.is_empty() { let d = codegen::diagram_for(&mut self.m, &v, p, &n, "Activity", Self::sizer(ui.ctx())); self.open(Tab::Diagram(d)) } }
            }
            7 => {
                let mut gone = None;
                for (i, f) in e.files.iter_mut().enumerate() { ui.push_id(i, |ui| ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut f.name).desired_width(ui.available_width() - 100.0)).on_hover_text(&f.path);
                    if ui.button("Abrir").clicked() { if open::that(&f.path).is_err() { self.toast = Some(("No se pudo abrir ese archivo".into(), self.time + 3.0)) } }
                    if ui::icon_button(ui, "xmark", "Quitar", false).clicked() { gone = Some(i) }
                })); }
                if let Some(i) = gone { e.files.remove(i); }
                ui.horizontal(|ui| {
                    if ui.button("Agregar archivo…").clicked() { for f in rfd::FileDialog::new().pick_files().unwrap_or_default() { e.files.push(LinkedFile { name: f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), path: f.display().to_string() }) } }
                    ui.add(egui::TextEdit::singleline(&mut self.ts.note).hint_text("o una dirección web").desired_width(ui.available_width() - 80.0));
                    let web = self.ts.note.trim().to_string();
                    if ui.add_enabled(web.starts_with("http://") || web.starts_with("https://"), egui::Button::new("Agregar")).clicked() { e.files.push(LinkedFile { name: web.clone(), path: web }); self.ts.note.clear() }
                });
            }
            8 => {
                for (i, c) in e.talk.iter_mut().enumerate() { ui.push_id(i, |ui| { ui.horizontal(|ui| { ui.label(ui::strong(&c.who)); soft(ui, &c.when); if c.review && ui.small_button(if c.done { "Resuelta" } else { "Resolver" }).clicked() { c.done = !c.done } }); ui.label(&c.text); ui.separator(); }); }
                ui.add(egui::TextEdit::multiline(&mut self.ts.note).hint_text("Escribe un comentario").desired_rows(2).desired_width(f32::INFINITY));
                let ok = !self.ts.note.trim().is_empty();
                let who = self.who();
                ui.horizontal(|ui| for (t, r) in [("Comentar", false), ("Pedir revisión", true)] { if ui.add_enabled(ok, egui::Button::new(t)).clicked() { e.talk.push(Comment { who: who.clone(), when: now_text(), text: std::mem::take(&mut self.ts.note).trim().into(), review: r, done: false }) } });
            }
            _ => { soft(ui, "Texto largo que acompaña al elemento en los documentos."); ui.add(egui::TextEdit::multiline(&mut e.doc).desired_rows(12).desired_width(f32::INFINITY)); }
        }
    }
}
fn short6(x: f64) -> String { let t = format!("{x:.6}"); t.trim_end_matches('0').trim_end_matches('.').into() }
fn gap(s: &str) -> Color32 { match s { "Se mantiene" => tone("Terminada"), "Se retira" => tone("Fallida"), _ => tone("En curso") } }
pub fn diff_tone(a: &str) -> Color32 { match a { "Agregado" => tone("Terminada"), "Eliminado" => tone("Fallida"), _ => tone("En curso") } }
fn branch(ui: &mut Ui, m: &Model, id: Id, out: bool, depth: usize, max: usize, seen: &mut Vec<Id>, go: &mut Option<Id>) -> usize {
    if depth >= max { return 0 }
    let v: Vec<(&Connector, Id)> = m.connectors.values().filter(|c| c.kind != "NoteLink" && (if out { c.src } else { c.dst }) == id && c.src != c.dst).map(|c| (c, if out { c.dst } else { c.src })).collect();
    for (c, o) in &v {
        let again = seen.contains(o);
        ui.horizontal(|ui| {
            ui.add_space(depth as f32 * 22.0);
            let (q, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
            ui::mini(ui.painter(), q, m.el(*o).map(|e| e.kind.as_str()).unwrap_or("Class"), if ui.visuals().dark_mode { Color32::from_rgb(150, 160, 175) } else { pal(ui).text });
            if ui.link(m.name_of(*o)).clicked() { *go = Some(*o) }
            soft(ui, format!("{}{}", kinds::conn_label(&c.kind).to_lowercase(), if again { " (ya apareció)" } else { "" }));
        });
        if !again { seen.push(*o); branch(ui, m, *o, out, depth + 1, max, seen, go); }
    }
    v.len()
}
