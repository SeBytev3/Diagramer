//! Vistas a pantalla completa: inicio, matriz, tablero, cronograma, código, SQL, glosario, líneas base, indicadores y pruebas.
use crate::app::{Act, App, Dialog, Tab};
use crate::codegen;
use crate::kinds;
use crate::model::*;
use crate::ui::{self, bold, combo, field, pal, panel_title};
use egui::{pos2, vec2, Align2, Color32, FontId, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::collections::BTreeMap;

pub struct ViewState {
    src: String, dst: String, conn: String, lang: String, db: String, code_pick: Option<Id>, filter: String, scope: Option<Id>, cmp: Option<usize>, diff: Vec<(&'static str, String, String)>, base_name: String, owner: String,
}
impl Default for ViewState {
    fn default() -> Self {
        ViewState { src: String::new(), dst: "FunctionalReq".into(), conn: "Realization".into(), lang: String::new(), db: "PostgreSQL".into(), code_pick: None, filter: String::new(), scope: None, cmp: None, diff: vec![], base_name: String::new(), owner: String::new() }
    }
}

/// (texto, tipo de diagrama, paquete)
pub const TEMPLATES: &[(&str, &str, &str)] = &[
    ("Requisitos", "Requirements", "Requisitos"), ("Casos de uso", "UseCase", "Casos de uso"), ("Clases", "Class", "Dominio"), ("Secuencia", "Sequence", "Interacciones"), ("Actividades", "Activity", "Actividades"), ("Máquina de estados", "State", "Estados"),
    ("Procesos BPMN", "Bpmn", "Procesos de negocio"), ("Base de datos", "Database", "Base de datos"), ("Componentes", "Component", "Componentes"), ("Despliegue", "Deployment", "Despliegue"), ("Arquitectura empresarial", "Archi", "Arquitectura"), ("Bloques SysML", "SysmlBlock", "Sistema"), ("Mapa mental", "MindMap", "Ideas"), ("Bocetos de pantalla", "Wireframe", "Pantallas"),
];
pub fn from_templates(name: &str, picks: &[bool]) -> Model {
    let mut m = Model::new(name);
    let r = m.root();
    for (t, _) in TEMPLATES.iter().zip(picks).filter(|x| *x.1) { let p = m.add_package(t.2, r); m.add_diagram(t.1, t.0, p); }
    m
}
const STATES: [&str; 4] = ["Pendiente", "En curso", "Bloqueada", "Terminada"];
const RESULTS: &[&str] = &["Sin ejecutar", "Aprobada", "Fallida"];

pub fn title(ui: &mut Ui, t: &str, sub: &str) {
    ui.label(egui::RichText::new(t).font(bold(20.0)));
    ui.label(egui::RichText::new(sub).color(pal(ui).soft));
    ui.add_space(8.0);
}
pub fn primary<'a>(ui: &Ui, t: &str) -> egui::Button<'a> {
    egui::Button::new(egui::RichText::new(t).font(bold(13.0)).color(Color32::WHITE)).fill(pal(ui).primary).min_size(vec2(0.0, 28.0))
}
pub fn tone(s: &str) -> Color32 {
    match s { "Terminada" | "Aprobada" => Color32::from_rgb(72, 130, 78), "En curso" => Color32::from_rgb(66, 122, 161), "Bloqueada" | "Fallida" => Color32::from_rgb(190, 72, 52), _ => Color32::from_rgb(140, 134, 124) }
}

pub fn task_form(ui: &mut Ui, m: &Model, t: &mut Task) {
    let w = 260.0;
    egui::Grid::new("tarea").num_columns(2).spacing([12.0, 7.0]).show(ui, |ui| {
        ui.label("Título"); ui.add(egui::TextEdit::singleline(&mut t.title).desired_width(w)); ui.end_row();
        ui.label("Tipo"); combo(ui, "tk", &mut t.kind, &["Tarea", "Defecto", "Cambio", "Riesgo", "Problema"], w); ui.end_row();
        ui.label("Estado"); if combo(ui, "ts", &mut t.state, &STATES, w) && t.state == "Terminada" { t.percent = 100 } ui.end_row();
        ui.label("Prioridad"); combo(ui, "tp", &mut t.priority, kinds::LEVELS, w); ui.end_row();
        ui.label("Responsable"); ui.add(egui::TextEdit::singleline(&mut t.owner).desired_width(w)); ui.end_row();
        ui.label("Avance"); ui.add(egui::Slider::new(&mut t.percent, 0..=100).suffix(" %")); ui.end_row();
        ui.label("Empieza el día"); ui.add(egui::DragValue::new(&mut t.start).range(0..=3000)); ui.end_row();
        ui.label("Duración"); ui.add(egui::DragValue::new(&mut t.days).range(1..=999).suffix(" días")); ui.end_row();
        ui.label("Elemento");
        egui::ComboBox::from_id_salt("te").width(w).height(300.0).selected_text(if t.element == 0 { "Ninguno".into() } else { m.name_of(t.element) }).show_ui(ui, |ui| {
            ui.selectable_value(&mut t.element, 0, "Ninguno");
            for e in m.elements.values().filter(|e| !e.name.is_empty()) { ui.selectable_value(&mut t.element, e.id, &e.name); }
        });
        ui.end_row();
        ui.label("Notas"); ui.add(egui::TextEdit::multiline(&mut t.notes).desired_rows(3).desired_width(w)); ui.end_row();
    });
}
pub fn add_baseline(a: &mut App) {
    let mut c = a.m.clone();
    c.baselines.clear();
    let n = if a.vs.base_name.trim().is_empty() { format!("Versión {}", a.m.baselines.len() + 1) } else { a.vs.base_name.trim().to_string() };
    a.snap();
    a.m.baselines.push(Baseline { name: n, when: now_text(), data: c.to_json() });
    a.vs.base_name.clear();
}
pub fn tests_of(a: &mut App, ui: &mut Ui, id: Id) {
    let mut ts = a.m.tests.clone();
    let mut gone = None;
    for (i, t) in ts.iter_mut().enumerate().filter(|t| t.1.element == id) {
        ui.push_id(i, |ui| {
            ui.horizontal(|ui| { ui.add(egui::TextEdit::singleline(&mut t.name).hint_text("Prueba").desired_width(ui.available_width() - 42.0)); if ui::icon_button(ui, "xmark", "Quitar", false).clicked() { gone = Some(i) } });
            field(ui, &mut t.input, "Datos de entrada");
            field(ui, &mut t.expected, "Resultado esperado");
            combo(ui, "res", &mut t.result, RESULTS, 150.0);
            ui.separator();
        });
    }
    if let Some(i) = gone { ts.remove(i); }
    if ui.button("Agregar prueba").clicked() { let n = a.m.fresh(); ts.push(TestCase { id: n, element: id, name: "Prueba nueva".into(), ..Default::default() }) }
    if ts != a.m.tests { a.snap_key("pruebas"); a.m.tests = ts }
}

impl App {
    pub fn view(&mut self, ui: &mut Ui, t: Tab) {
        match t {
            Tab::Start => self.v_start(ui), Tab::Matrix => self.v_matrix(ui), Tab::List => self.v_list(ui), Tab::Board => self.v_board(ui), Tab::Gantt => self.v_gantt(ui), Tab::Code => self.v_code(ui),
            Tab::Sql => self.v_sql(ui), Tab::Glossary => self.v_glossary(ui), Tab::Baselines => self.v_base(ui), Tab::Stats => self.v_stats(ui), Tab::Tests => self.v_tests(ui), Tab::Diagram(_) => {}
            t => self.tool_view(ui, t),
        }
    }

    fn v_start(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        let mut act = None;
        let mut make = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                let (r, _) = ui.allocate_exact_size(Vec2::splat(120.0), Sense::hover());
                ui.painter().image(self.web(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                ui.add_space(20.0);
                ui.vertical(|ui| {
                    ui.add_space(12.0);
                    ui.label(egui::RichText::new("Diagramer").font(bold(28.0)));
                    ui.label(egui::RichText::new("Modela sistemas, procesos y datos. Libre, sin licencias y sin conexión.").size(14.0).color(p.soft));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.add(primary(ui, "Nuevo proyecto")).clicked() { act = Some(Act::New) }
                        if ui.add(egui::Button::new("Abrir proyecto").min_size(vec2(0.0, 28.0))).clicked() { act = Some(Act::OpenFile) }
                        if ui.add(egui::Button::new("Ver el ejemplo").min_size(vec2(0.0, 28.0))).clicked() { act = Some(Act::Sample) }
                    });
                });
            });
            ui.add_space(12.0);
            ui.heading("Empezar por área");
            ui.label(egui::RichText::new("Elige un tipo de diagrama para agregarlo a este proyecto.").color(p.soft));
            ui.add_space(6.0);
            let w = ui.available_width();
            let cols = ((w / 250.0) as usize).clamp(1, 5);
            egui::Grid::new("areas").num_columns(cols).spacing([10.0, 10.0]).show(ui, |ui| for (i, g) in kinds::GROUPS.iter().enumerate() {
                egui::Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.line)).corner_radius(5).inner_margin(9).show(ui, |ui| ui.vertical(|ui| {
                    ui.set_width((w / cols as f32 - 34.0).min(300.0));
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(egui::RichText::new(*g).font(bold(13.5)).color(p.accent));
                    let v: Vec<_> = kinds::DIAGRAMS.iter().filter(|d| d.group == *g).collect();
                    for d in v.iter().take(4) { ui.horizontal(|ui| { let (r, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover()); ui::mini(ui.painter(), r, d.elements[0], if ui.visuals().dark_mode { Color32::from_rgb(150, 160, 175) } else { p.text }); if ui.link(d.label).on_hover_text(d.about).clicked() { make = Some(d.key) } }); }
                    if v.len() > 4 { ui.menu_button(egui::RichText::new(format!("{} más  ▾", v.len() - 4)).color(p.soft).size(12.0), |ui| for d in v.iter().skip(4) { if ui.button(d.label).on_hover_text(d.about).clicked() { make = Some(d.key) } }); } else { ui.add_space(24.0); }
                }));
                if i % cols == cols - 1 { ui.end_row() }
            });
            ui.add_space(16.0);
            ui.horizontal_top(|ui| {
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.set_width(330.0);
                    ui.heading("Proyectos recientes");
                    ui.add_space(4.0);
                    if self.cfg.recent.is_empty() { ui.label(egui::RichText::new("Aquí verás los proyectos que guardes.").color(p.soft)); }
                    for f in self.cfg.recent.clone() {
                        let n = f.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                        if ui.link(n).on_hover_text(f.display().to_string()).clicked() { act = Some(Act::OpenPath(f)) }
                    }
                });
                ui.add_space(24.0);
                ui.vertical(|ui| {
                    ui.heading("Diagramas de este proyecto");
                    ui.add_space(4.0);
                    for d in self.m.diagrams.values().take(24) {
                        ui.horizontal(|ui| { if ui.link(&d.name).clicked() { act = Some(Act::Open(Tab::Diagram(d.id))) } ui.label(egui::RichText::new(kinds::diagram(&d.kind).label).color(p.soft).size(12.0)); });
                    }
                    if self.m.diagrams.is_empty() { ui.label(egui::RichText::new("Todavía no hay diagramas.").color(p.soft)); if ui.button("Nuevo diagrama").clicked() { act = Some(Act::NewDiagram(None)) } }
                });
            });
        });
        if let Some(k) = make { self.snap(); let p = self.target_package(); let d = self.m.add_diagram(k, kinds::diagram(k).label, p); self.cfg.toolbox = true; self.open(Tab::Diagram(d)) }
        if let Some(a) = act { self.run(&ui.ctx().clone(), a) }
    }

    fn kinds_used(&self) -> Vec<&'static str> {
        let mut v: Vec<&str> = kinds::KINDS.iter().map(|k| k.key).filter(|k| self.m.elements.values().any(|e| e.kind == *k)).collect();
        v.retain(|k| !matches!(*k, "Note" | "Initial" | "ActivityFinal" | "Fork" | "FlowFinal"));
        v
    }
    fn v_matrix(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        title(ui, "Matriz de relaciones", "Haz clic en una celda para crear o quitar la relación entre la fila y la columna.");
        let used = self.kinds_used();
        if !used.contains(&self.vs.src.as_str()) { self.vs.src = if used.contains(&"UseCase") { "UseCase" } else { used.first().copied().unwrap_or("Class") }.into() }
        if !used.contains(&self.vs.dst.as_str()) { self.vs.dst = used.last().copied().unwrap_or("Class").into() }
        ui.horizontal_wrapped(|ui| {
            for (t, v) in [("Filas", 0), ("Columnas", 1)] {
                ui.label(t);
                let cur = if v == 0 { &mut self.vs.src } else { &mut self.vs.dst };
                egui::ComboBox::from_id_salt(("mx", v)).width(170.0).height(340.0).selected_text(kinds::label(cur)).show_ui(ui, |ui| for k in &used { ui.selectable_value(cur, k.to_string(), kinds::label(k)); });
                ui.add_space(8.0);
            }
            ui.label("Relación");
            egui::ComboBox::from_id_salt("mx-c").width(150.0).height(340.0).selected_text(kinds::conn_label(&self.vs.conn)).show_ui(ui, |ui| for k in kinds::CONNS.iter().filter(|k| !kinds::is_message(k.key)) { ui.selectable_value(&mut self.vs.conn, k.key.to_string(), k.label); });
        });
        ui.add_space(8.0);
        let get = |k: &str| { let mut v: Vec<(Id, String)> = self.m.elements.values().filter(|e| e.kind == k).map(|e| (e.id, self.m.name_of(e.id))).collect(); v.sort_by_key(|x| x.1.to_lowercase()); v };
        let (rows, cols) = (get(&self.vs.src), get(&self.vs.dst));
        if rows.is_empty() || cols.is_empty() { ui.label("No hay elementos de ese tipo."); return }
        let mut links: std::collections::HashMap<(Id, Id), Id> = Default::default();
        for c in self.m.connectors.values().filter(|c| c.kind == self.vs.conn) { links.insert((c.src, c.dst), c.id); }
        let mut hit = None;
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            let (cw, ch, left, top) = (34.0, 28.0, 230.0, 150.0);
            let (r, resp) = ui.allocate_exact_size(vec2(left + cols.len() as f32 * cw + 110.0, top + rows.len() as f32 * ch + 8.0), Sense::click());
            let pt = ui.painter();
            let hov = resp.hover_pos().and_then(|q| { let (x, y) = ((q.x - r.left() - left) / cw, (q.y - r.top() - top) / ch); (x >= 0.0 && y >= 0.0 && (x as usize) < cols.len() && (y as usize) < rows.len()).then_some((x as usize, y as usize)) });
            for (i, (_, n)) in cols.iter().enumerate() {
                let x = r.left() + left + i as f32 * cw;
                let n = if n.chars().count() > 24 { n.chars().take(23).collect::<String>() + "…" } else { n.clone() };
                let g = pt.layout_no_wrap(n, if hov.is_some_and(|h| h.0 == i) { bold(12.0) } else { FontId::proportional(12.0) }, p.text);
                pt.add(egui::epaint::TextShape::new(pos2(x + 8.0, r.top() + top - 16.0), g, p.text).with_angle(-0.95));
            }
            for (j, (a, n)) in rows.iter().enumerate() {
                let y = r.top() + top + j as f32 * ch;
                if j % 2 == 0 { pt.rect_filled(Rect::from_min_size(pos2(r.left(), y), vec2(left + cols.len() as f32 * cw, ch)), 0, p.hover.gamma_multiply(0.5)); }
                pt.with_clip_rect(Rect::from_min_size(pos2(r.left(), y), vec2(left - 8.0, ch)).intersect(ui.clip_rect())).text(pos2(r.left() + 6.0, y + ch / 2.0), Align2::LEFT_CENTER, n, if hov.is_some_and(|h| h.1 == j) { bold(12.5) } else { FontId::proportional(12.5) }, p.text);
                for (i, (b, _)) in cols.iter().enumerate() {
                    let c = Rect::from_min_size(pos2(r.left() + left + i as f32 * cw, y), vec2(cw, ch));
                    pt.rect(c, 0, if hov == Some((i, j)) { p.tint } else { Color32::TRANSPARENT }, Stroke::new(1.0, p.line), StrokeKind::Middle);
                    let (f, k) = (links.contains_key(&(*a, *b)), links.contains_key(&(*b, *a)));
                    if f || k { ui::icon(pt, c.center(), if f { "arrow-up" } else { "arrow-down" }, 14.0, p.accent); }
                }
            }
            if resp.clicked() { hit = hov.map(|(i, j)| (rows[j].0, cols[i].0)) }
        });
        if let Some((a, b)) = hit {
            self.snap();
            if let Some(c) = links.get(&(a, b)) { self.m.delete(Item::Connector(*c)) } else if a != b { let k = self.vs.conn.clone(); let c = self.m.add_connector(&k, a, b); for d in self.m.diagrams.values_mut() { if d.kind != "Sequence" && [a, b].iter().all(|i| d.nodes.iter().any(|n| n.el == *i)) { d.links.push(LinkView { conn: c, route: self.route, ..Default::default() }) } } }
        }
    }

    fn v_list(&mut self, ui: &mut Ui) {
        let pkg = self.target_package();
        let scope = *self.vs.scope.get_or_insert(if self.m.elements.values().any(|e| e.parent == pkg) { pkg } else { self.m.root() });
        let scope = if self.m.packages.contains_key(&scope) { scope } else { self.m.root() };
        title(ui, "Lista de elementos", "Edita varios elementos a la vez, como en una hoja de cálculo.");
        ui.horizontal(|ui| {
            let mut s = scope;
            egui::ComboBox::from_id_salt("ls").width(280.0).height(340.0).selected_text(self.m.path_of(s)).show_ui(ui, |ui| for k in self.m.packages.keys() { ui.selectable_value(&mut s, *k, self.m.path_of(*k)); });
            self.vs.scope = Some(s);
            ui.add(egui::TextEdit::singleline(&mut self.vs.filter).hint_text("Filtrar").desired_width(180.0));
            if ui.button("Agregar elemento").clicked() { self.dialog = Some(Dialog::Element { parent: s, kind: "Requirement".into(), name: String::new(), filter: String::new() }) }
        });
        ui.add_space(6.0);
        let f = self.vs.filter.to_lowercase();
        let ids: Vec<Id> = self.m.elements.values().filter(|e| self.m.inside(e.id, scope) && !e.name.is_empty() && (f.is_empty() || e.name.to_lowercase().contains(&f) || kinds::label(&e.kind).to_lowercase().contains(&f))).map(|e| e.id).collect();
        let mut chg = None;
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| egui::Grid::new("lista").striped(true).num_columns(6).spacing([10.0, 5.0]).show(ui, |ui| {
            for t in ["Nombre", "Tipo", "Estado", "Prioridad", "Versión", "Notas"] { ui.label(ui::strong(t)); }
            ui.end_row();
            for id in ids.iter().take(400) {
                let old = &self.m.elements[id];
                let mut e = old.clone();
                ui.push_id(id, |ui| { let r = ui.add_sized([230.0, 25.0], egui::TextEdit::singleline(&mut e.name)); if r.gained_focus() { self.focus_item = Some(Item::Element(*id)) } });
                ui.label(kinds::label(&e.kind));
                combo(ui, ("s", id), &mut e.status, kinds::STATUSES, 118.0);
                combo(ui, ("p", id), &mut e.priority, kinds::LEVELS, 80.0);
                ui.push_id((id, 'v'), |ui| ui.add_sized([44.0, 25.0], egui::TextEdit::singleline(&mut e.version)));
                ui.push_id((id, 'n'), |ui| ui.add_sized([ui.available_width().clamp(265.0, 600.0), 25.0], egui::TextEdit::singleline(&mut e.notes)));
                ui.end_row();
                if e != *old { chg = Some(e) }
            }
        }));
        if let Some(e) = chg { self.snap_key(&format!("l{}", e.id)); self.m.elements.insert(e.id, e); }
    }

    fn v_board(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        title(ui, "Tablero de trabajo", "Arrastra una tarjeta para cambiar su estado; haz clic para editarla.");
        ui.horizontal(|ui| {
            if ui.add(primary(ui, "Nueva tarea")).clicked() { self.dialog = Some(Dialog::Task(Task::default(), true)) }
            let mut own: Vec<String> = self.m.tasks.iter().map(|t| t.owner.clone()).filter(|o| !o.is_empty()).collect();
            own.sort(); own.dedup();
            ui.add_space(8.0);
            egui::ComboBox::from_id_salt("own").selected_text(if self.vs.owner.is_empty() { "Todos los responsables" } else { &self.vs.owner }).show_ui(ui, |ui| { ui.selectable_value(&mut self.vs.owner, String::new(), "Todos los responsables"); for o in own { ui.selectable_value(&mut self.vs.owner, o.clone(), o); } });
        });
        ui.add_space(8.0);
        let (mut mv, mut ed) = (None, None);
        let h = ui.available_height();
        ui.columns(4, |cols| for (i, st) in STATES.iter().enumerate() {
            let ui = &mut cols[i];
            let area = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), h));
            let zone = ui.interact(area, ui.scope_id().with(("col", i)), Sense::hover());
            let over = zone.dnd_hover_payload::<Id>().is_some();
            ui.painter().rect(area, 8, if over { p.tint } else { p.panel }, Stroke::new(1.0, p.line), StrokeKind::Inside);
            let ts: Vec<&Task> = self.m.tasks.iter().filter(|t| t.state == *st && (self.vs.owner.is_empty() || t.owner == self.vs.owner)).collect();
            ui.painter().circle_filled(area.min + vec2(16.0, 18.0), 4.5, tone(st));
            ui.painter().text(area.min + vec2(28.0, 18.0), Align2::LEFT_CENTER, format!("{st}  {}", ts.len()), bold(13.0), p.text);
            ui.add_space(36.0);
            egui::ScrollArea::vertical().id_salt(("bs", i)).max_height(h - 44.0).auto_shrink([false, false]).show(ui, |ui| for t in ts {
                let w = ui.available_width() - 18.0;
                let g = ui.painter().layout(t.title.clone(), bold(13.0), p.text, w - 22.0);
                let el = if t.element != 0 { self.m.name_of(t.element) } else { String::new() };
                let (r, resp) = ui.allocate_exact_size(vec2(w + 18.0, g.size().y + if el.is_empty() { 56.0 } else { 72.0 }), Sense::click_and_drag());
                let r = Rect::from_min_size(r.min + vec2(9.0, 0.0), vec2(w, r.height() - 6.0));
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &t.title));
                ui.painter().rect(r, 6, p.card, Stroke::new(1.0, if resp.hovered() { p.accent } else { p.line }), StrokeKind::Inside);
                let gh = g.size().y;
                ui.painter().galley(r.min + vec2(11.0, 8.0), g, p.text);
                let mut y = r.top() + 12.0 + gh;
                if !el.is_empty() { let mut j = egui::text::LayoutJob::simple_singleline(el, FontId::proportional(11.5), p.accent); j.wrap = egui::text::TextWrapping::truncate_at_width(w - 22.0); let g = ui.ctx().fonts_mut(|f| f.layout_job(j)); ui.painter().galley(pos2(r.left() + 11.0, y), g, p.accent); y += 16.0 }
                let _ = y;
                ui.painter().text(r.left_bottom() + vec2(11.0, -20.0), Align2::LEFT_CENTER, format!("{} · {}{}", t.kind, if t.owner.is_empty() { "Sin responsable" } else { &t.owner }, if t.priority == "Alta" { " · Alta" } else { "" }), FontId::proportional(11.5), p.soft);
                let bar = Rect::from_min_size(r.left_bottom() + vec2(11.0, -9.0), vec2(w - 22.0, 3.0));
                ui.painter().rect_filled(bar, 1, p.line);
                ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * t.percent as f32 / 100.0, 3.0)), 1, tone(st));
                resp.dnd_set_drag_payload(t.id);
                if resp.dragged() { if let Some(q) = ui.input(|i| i.pointer.latest_pos()) { let pt = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("carta"))); pt.rect(Rect::from_min_size(q + vec2(8.0, 8.0), vec2(190.0, 30.0)), 6, p.card, Stroke::new(1.0, p.accent), StrokeKind::Inside); pt.text(q + vec2(18.0, 23.0), Align2::LEFT_CENTER, t.title.chars().take(26).collect::<String>(), FontId::proportional(12.5), p.text); } }
                if resp.clicked() { ed = Some(t.clone()) }
            });
            if let Some(id) = zone.dnd_release_payload::<Id>() { mv = Some((*id, *st)) }
        });
        if let Some(t) = ed { self.dialog = Some(Dialog::Task(t, false)) }
        if let Some((id, st)) = mv { if self.m.tasks.iter().any(|t| t.id == id && t.state != st) { self.snap(); let t = self.m.tasks.iter_mut().find(|t| t.id == id).unwrap(); t.state = st.into(); if st == "Terminada" { t.percent = 100 } } }
    }

    fn v_gantt(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        title(ui, "Cronograma", "Arrastra una barra para moverla o su borde derecho para alargarla. Los días cuentan desde el inicio del proyecto.");
        if ui.add(primary(ui, "Nueva tarea")).clicked() { self.dialog = Some(Dialog::Task(Task::default(), true)) }
        ui.add_space(8.0);
        if self.m.tasks.is_empty() { ui.label("Todavía no hay tareas."); return }
        let last = self.m.tasks.iter().map(|t| t.start + t.days).max().unwrap_or(10).max(20) + 4;
        let (mut chg, mut ed) = (None, None);
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            let left = 250.0;
            let dw = ((ui.available_width() - left - 20.0) / last as f32).clamp(14.0, 40.0);
            let (r, _) = ui.allocate_exact_size(vec2(left + dw * last as f32, 34.0 + self.m.tasks.len() as f32 * 36.0), Sense::hover());
            let pt = ui.painter().clone();
            let step = if dw < 24.0 { 5 } else { 2 };
            for d in 0..=last { let x = r.left() + left + d as f32 * dw; if d % step == 0 { pt.vline(x, r.top() + 22.0..=r.bottom(), Stroke::new(1.0, p.line)); if x + 46.0 < r.right() { pt.text(pos2(x + 2.0, r.top() + 11.0), Align2::LEFT_CENTER, format!("Día {d}"), FontId::proportional(11.0), p.soft); } } }
            for (i, t) in self.m.tasks.iter().enumerate() {
                let y = r.top() + 30.0 + i as f32 * 36.0;
                pt.with_clip_rect(Rect::from_min_size(pos2(r.left(), y), vec2(left - 8.0, 34.0)).intersect(ui.clip_rect())).text(pos2(r.left(), y + 11.0), Align2::LEFT_CENTER, &t.title, bold(12.5), p.text);
                pt.text(pos2(r.left(), y + 25.0), Align2::LEFT_CENTER, format!("{} · {}", if t.owner.is_empty() { "Sin responsable" } else { &t.owner }, t.state), FontId::proportional(11.0), p.soft);
                let b = Rect::from_min_size(pos2(r.left() + left + t.start as f32 * dw, y + 6.0), vec2(t.days as f32 * dw, 22.0));
                let c = tone(&t.state);
                let id = ui.scope_id().with(("g", t.id));
                let edge = ui.interact(Rect::from_min_max(pos2(b.right() - 7.0, b.top()), b.max), id.with("e"), Sense::drag()).on_hover_and_drag_cursor(egui::CursorIcon::ResizeHorizontal);
                let resp = ui.interact(b.with_max_x(b.right() - 7.0), id, Sense::click_and_drag());
                pt.rect_filled(b, 5, c.gamma_multiply(0.38));
                pt.rect_filled(b.with_max_x(b.left() + b.width() * t.percent as f32 / 100.0), 5, c);
                pt.text(pos2(b.right() + 6.0, b.center().y), Align2::LEFT_CENTER, format!("{} %", t.percent), FontId::proportional(11.0), p.soft);
                if resp.clicked() { ed = Some(t.clone()) }
                for (k, x) in [(0, &resp), (1, &edge)] {
                    if x.drag_started() { ui.data_mut(|d| d.insert_temp(id, (t.start, t.days, 0.0f32))); }
                    if x.dragged() { if let Some((s, l, a)) = ui.data(|d| d.get_temp::<(i32, i32, f32)>(id)) { let a = a + x.drag_delta().x; ui.data_mut(|d| d.insert_temp(id, (s, l, a))); let n = (a / dw).round() as i32; let mut t = t.clone(); if k == 0 { t.start = (s + n).max(0) } else { t.days = (l + n).max(1) } chg = Some(t) } }
                }
            }
        });
        if let Some(t) = ed { self.dialog = Some(Dialog::Task(t, false)) }
        if let Some(t) = chg { if self.m.tasks.iter().any(|x| x.id == t.id && *x != t) { self.snap_key("gantt"); if let Some(x) = self.m.tasks.iter_mut().find(|x| x.id == t.id) { *x = t } } }
    }

    pub fn code_view(ui: &mut Ui, id: &str, mut text: &str) {
        let p = pal(ui);
        egui::Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.line)).corner_radius(6).inner_margin(10).show(ui, |ui| {
            egui::ScrollArea::both().id_salt(id).auto_shrink([false, false]).show(ui, |ui| {
                let mut lay = |ui: &Ui, s: &dyn egui::TextBuffer, _w: f32| { let j = ui::highlight(ui, s.as_str(), f32::INFINITY); ui.ctx().fonts_mut(|f| f.layout_job(j)) };
                ui.add(egui::TextEdit::multiline(&mut text).code_editor().desired_width(f32::INFINITY).frame(egui::Frame::NONE).background_color(Color32::TRANSPARENT).layouter(&mut lay));
            });
        });
    }
    fn v_code(&mut self, ui: &mut Ui) {
        title(ui, "Código", "El código se escribe a partir del modelo. Cambia el lenguaje y guarda uno o todos los archivos.");
        let mut ids: Vec<Id> = self.m.elements.values().filter(|e| codegen::is_code(e) && !e.name.is_empty()).map(|e| e.id).collect();
        ids.sort_by_key(|i| self.m.name_of(*i).to_lowercase());
        if ids.is_empty() { ui.label("Crea una clase para ver aquí su código."); return }
        if let Some(Item::Element(e)) = self.focus_item { if ids.contains(&e) { self.vs.code_pick = Some(e) } }
        let cur = self.vs.code_pick.filter(|c| ids.contains(c)).unwrap_or(ids[0]);
        let e = self.m.elements[&cur].clone();
        let lang = if self.vs.lang.is_empty() { e.language.clone() } else { self.vs.lang.clone() };
        let text = codegen::generate(&self.m, &e, &lang);
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("lg").height(340.0).selected_text(if self.vs.lang.is_empty() { format!("El de la clase ({lang})") } else { lang.clone() }).show_ui(ui, |ui| { ui.selectable_value(&mut self.vs.lang, String::new(), "El de cada clase"); for l in codegen::LANGS { ui.selectable_value(&mut self.vs.lang, l.0.into(), l.0); } });
            if ui.add(primary(ui, "Guardar este archivo")).clicked() { let n = codegen::ident(&e.name); self.export("Guardar código", &n, codegen::ext(&lang), text.clone().into_bytes()) }
            if ui.button("Guardar todos en una carpeta…").clicked() {
                if let Some(d) = rfd::FileDialog::new().set_title("Elige la carpeta para el código").pick_folder() {
                    let files: Vec<(std::path::PathBuf, String)> = ids.iter().map(|i| { let e = &self.m.elements[i]; let l = if self.vs.lang.is_empty() { &e.language } else { &self.vs.lang }; (d.join(format!("{}.{}", codegen::ident(&e.name), codegen::ext(l))), codegen::generate(&self.m, e, l)) }).collect();
                    let n = files.iter().filter(|f| f.0.exists()).count();
                    // Nunca se pisa trabajo ajeno sin preguntar.
                    let go = n == 0 || rfd::MessageDialog::new().set_title("Reemplazar archivos").set_description(format!("{n} archivos ya existen en esa carpeta. ¿Reemplazarlos?")).set_buttons(rfd::MessageButtons::YesNo).show() == rfd::MessageDialogResult::Yes;
                    if go { let bad = files.iter().filter(|f| std::fs::write(&f.0, &f.1).is_err()).count(); self.toast(if bad == 0 { format!("Se guardaron {} archivos", files.len()) } else { format!("No se pudieron guardar {bad} archivos") }) }
                }
            }
            if ui.button("Copiar").clicked() { ui.ctx().copy_text(text.clone()); self.toast("Código copiado") }
        });
        ui.add_space(8.0);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(vec2(200.0, ui.available_height()), egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                ui.set_width(200.0);
                egui::ScrollArea::vertical().id_salt("cls").auto_shrink([false, false]).show(ui, |ui| for i in &ids { if ui.selectable_label(*i == cur, self.m.name_of(*i)).clicked() { self.vs.code_pick = Some(*i); self.focus_item = Some(Item::Element(*i)) } });
            });
            Self::code_view(ui, "codigo", &text);
        });
    }
    fn v_sql(&mut self, ui: &mut Ui) {
        title(ui, "SQL", "Crea las tablas, claves y vistas del modelo en el motor que elijas.");
        let ids: Vec<Id> = self.m.elements.values().filter(|e| matches!(e.kind.as_str(), "Table" | "View")).map(|e| e.id).collect();
        if ids.is_empty() { ui.label("Todavía no hay tablas en el modelo."); if ui.button("Crear tablas a partir de las clases").clicked() { self.run(&ui.ctx().clone(), Act::ToTables) } return }
        let text = codegen::ddl(&self.m, &ids, &self.vs.db);
        ui.horizontal(|ui| {
            combo(ui, "db", &mut self.vs.db, codegen::DBS, 140.0);
            if ui.add(primary(ui, "Guardar archivo SQL")).clicked() { let n = self.m.name.clone(); self.export("Guardar SQL", &n, "sql", text.clone().into_bytes()) }
            if ui.button("Copiar").clicked() { ui.ctx().copy_text(text.clone()); self.toast("SQL copiado") }
        });
        ui.add_space(8.0);
        Self::code_view(ui, "sql", &text);
    }

    fn v_glossary(&mut self, ui: &mut Ui) {
        title(ui, "Glosario", "Las palabras del proyecto y lo que significan para todos.");
        let mut g = self.m.glossary.clone();
        if ui.add(primary(ui, "Agregar término")).clicked() { g.insert(0, Term::default()) }
        ui.add_space(8.0);
        let mut gone = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| for (i, t) in g.iter_mut().enumerate() {
            ui.push_id(i, |ui| ui.horizontal_top(|ui| {
                ui.add(egui::TextEdit::singleline(&mut t.term).hint_text("Término").desired_width(200.0));
                ui.add(egui::TextEdit::multiline(&mut t.meaning).hint_text("Significado").desired_rows(2).desired_width((ui.available_width() - 60.0).min(640.0)));
                if ui::icon_button(ui, "xmark", "Quitar", false).clicked() { gone = Some(i) }
            }));
            ui.add_space(4.0);
        });
        if let Some(i) = gone { g.remove(i); }
        if g != self.m.glossary { self.snap_key("glosario"); self.m.glossary = g }
    }

    fn v_base(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        title(ui, "Líneas base", "Guarda una copia del modelo en un momento dado, compárala con el actual o vuelve a ella.");
        ui.horizontal(|ui| { ui.add(egui::TextEdit::singleline(&mut self.vs.base_name).hint_text("Nombre de la línea base").desired_width(240.0)); if ui.add(primary(ui, "Guardar línea base")).clicked() { add_baseline(self) } });
        ui.add_space(10.0);
        let (mut cmp, mut back, mut del) = (None, None, None);
        for (i, b) in self.m.baselines.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(ui::strong(&b.name));
                ui.label(egui::RichText::new(&b.when).color(p.soft));
                if ui.button("Comparar").clicked() { cmp = Some(i) }
                if ui.button("Volver a esta").clicked() { back = Some(i) }
                if ui.button("Eliminar").clicked() { del = Some(i) }
            });
        }
        if self.m.baselines.is_empty() { ui.label(egui::RichText::new("Todavía no hay ninguna.").color(p.soft)); }
        if let Some(i) = cmp { match Model::from_json(&self.m.baselines[i].data) { Ok(o) => { self.vs.diff = Model::diff(&o, &self.m); self.vs.cmp = Some(i) } Err(e) => self.toast(e) } }
        if let Some(i) = back { match Model::from_json(&self.m.baselines[i].data) { Ok(mut o) => { self.snap(); o.baselines = std::mem::take(&mut self.m.baselines); o.next = o.next.max(self.m.next); self.m = o; self.tabs.retain(|t| !matches!(t, Tab::Diagram(d) if !self.m.diagrams.contains_key(d))); self.tab = self.tabs.iter().position(|t| *t == Tab::Baselines).unwrap_or(0); self.focus_item = None; self.vs.cmp = None; self.toast("Se recuperó la línea base. Puedes deshacer con Ctrl+Z.") } Err(e) => self.toast(e) } }
        if let Some(i) = del { self.snap(); self.m.baselines.remove(i); self.vs.cmp = None }
        let mut undo = None;
        if let Some(b) = self.vs.cmp.and_then(|i| self.m.baselines.get(i)) {
            ui.add_space(12.0);
            ui.heading(format!("Cambios desde «{}»", b.name));
            if self.vs.diff.is_empty() { ui.label("No hay cambios."); }
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| egui::Grid::new("dif").num_columns(3).striped(true).spacing([18.0, 5.0]).show(ui, |ui| for (a, t, n) in &self.vs.diff {
                ui.label(egui::RichText::new(*a).color(match *a { "Agregado" => tone("Terminada"), "Eliminado" => tone("Fallida"), _ => tone("En curso") })); ui.label(t); ui.label(n);
                // Se puede recuperar un solo cambio sin volver atrás con todo lo demás.
                if ui.small_button("Dejar como estaba").clicked() { undo = Some((b.data.clone(), n.clone(), t.clone())) }
                ui.end_row();
            }));
        }
        if let Some((data, n, t)) = undo { if let Ok(o) = Model::from_json(&data) { self.snap(); if self.m.restore(&o, &t, &n) { self.restored(); self.vs.diff = Model::diff(&o, &self.m); } } }
    }

    fn v_stats(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        title(ui, "Indicadores", "Un vistazo al tamaño y al avance del proyecto.");
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let m = &self.m;
            let done = m.tasks.iter().filter(|t| t.state == "Terminada").count();
            let reqs: Vec<&Element> = m.elements.values().filter(|e| e.kind.contains("Req")).collect();
            let ok = reqs.iter().filter(|r| m.connectors.values().any(|c| c.dst == r.id && matches!(c.kind.as_str(), "Realization" | "Satisfy"))).count();
            egui::Grid::new("num").num_columns(2).spacing([26.0, 6.0]).show(ui, |ui| for (t, v) in [
                ("Elementos", m.elements.len().to_string()), ("Relaciones", m.connectors.len().to_string()), ("Diagramas", m.diagrams.len().to_string()), ("Requisitos con algo que los realiza", format!("{ok} de {}", reqs.len())),
                ("Tareas terminadas", format!("{done} de {}", m.tasks.len())), ("Pruebas aprobadas", format!("{} de {}", m.tests.iter().filter(|t| t.result == "Aprobada").count(), m.tests.len()))] { ui.label(t); ui.label(ui::strong(v)); ui.end_row(); });
            ui.add_space(14.0);
            let count = |f: &dyn Fn(&Element) -> String| { let mut b: BTreeMap<String, usize> = BTreeMap::new(); for e in m.elements.values().filter(|e| !e.name.is_empty()) { *b.entry(f(e)).or_default() += 1 } let mut v: Vec<_> = b.into_iter().collect(); v.sort_by_key(|x| std::cmp::Reverse(x.1)); v.truncate(14); v };
            let tasks = { let mut v: Vec<(String, usize)> = STATES.iter().map(|s| (s.to_string(), m.tasks.iter().filter(|t| t.state == *s).count())).collect(); v.retain(|x| x.1 > 0); v };
            ui.columns(2, |c| {
                bars(&mut c[0], "Elementos por tipo", &count(&|e| kinds::label(&e.kind).into()), &|_| p.accent);
                bars(&mut c[1], "Elementos por estado", &count(&|e| e.status.clone()), &|s| crate::shapes::status_color(s));
                c[1].add_space(16.0);
                bars(&mut c[1], "Tareas", &tasks, &tone);
            });
        });
    }
    fn v_tests(&mut self, ui: &mut Ui) {
        title(ui, "Pruebas", "Todas las pruebas del modelo. Para agregar una, elige un elemento y abre su pestaña Pruebas.");
        let mut ts = self.m.tests.clone();
        ui.horizontal(|ui| for r in RESULTS { ui.label(egui::RichText::new(format!("{r}: {}", ts.iter().filter(|t| t.result == *r).count())).color(tone(r)).font(bold(13.0))); ui.add_space(14.0); });
        ui.add_space(8.0);
        let mut go = None;
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| egui::Grid::new("pru").striped(true).num_columns(5).spacing([14.0, 6.0]).show(ui, |ui| {
            for t in ["Elemento", "Prueba", "Entrada", "Resultado esperado", "Resultado"] { ui.label(ui::strong(t)); }
            ui.end_row();
            for t in &mut ts {
                if ui.link(self.m.name_of(t.element)).clicked() { go = Some(t.element) }
                ui.push_id((t.id, 0), |ui| ui.add_sized([220.0, 25.0], egui::TextEdit::singleline(&mut t.name)));
                ui.push_id((t.id, 1), |ui| ui.add_sized([200.0, 25.0], egui::TextEdit::singleline(&mut t.input)));
                ui.push_id((t.id, 2), |ui| ui.add_sized([200.0, 25.0], egui::TextEdit::singleline(&mut t.expected)));
                combo(ui, ("r", t.id), &mut t.result, RESULTS, 120.0);
                ui.end_row();
            }
        }));
        if ts != self.m.tests { self.snap_key("pruebas"); self.m.tests = ts }
        if let Some(e) = go { self.goto(Item::Element(e)) }
    }
}
fn bars(ui: &mut Ui, t: &str, v: &[(String, usize)], col: &dyn Fn(&str) -> Color32) {
    let p = pal(ui);
    panel_title(ui, t);
    let max = v.iter().map(|x| x.1).max().unwrap_or(1) as f32;
    for (n, k) in v {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
        ui.painter().with_clip_rect(r.with_max_x(r.left() + 150.0)).text(r.left_center(), Align2::LEFT_CENTER, n, FontId::proportional(12.5), p.text);
        let w = (r.width() - 200.0).max(20.0) * *k as f32 / max;
        ui.painter().rect_filled(Rect::from_min_size(pos2(r.left() + 156.0, r.top() + 4.0), vec2(w, 14.0)), 3, col(n));
        ui.painter().text(pos2(r.left() + 162.0 + w, r.center().y), Align2::LEFT_CENTER, k.to_string(), FontId::proportional(12.0), p.soft);
    }
}
