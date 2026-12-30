//! Estado de la aplicación, órdenes, cinta de opciones y ventanas de diálogo.
use crate::canvas::{CanvasState, Tool};
use crate::layout::Style as Arrange;
use crate::model::*;
use crate::scene::Scene;
use crate::shapes;
use crate::sim::Sim;
use crate::ui::{self, bold, pal};
use crate::{codegen, kinds, report, xmi};
pub use crate::ribbon::RIBBON;
use egui::{pos2, vec2, Align2, Color32, Key, Modifiers, Rect, Sense, Stroke, Ui, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab {
    Start, Diagram(Id), Matrix, List, Board, Gantt, Code, Sql, Glossary, Baselines, Stats, Tests,
    Trace, Query, Gaps, Scripts, Templates, Decide, Process, Math, DbLink, Commands, Audit, People, Stereos, Calendar, Reviews, Patterns, Team, Ai, Schemas, States, Text, Transform, Setup,
}
/// Las vistas fijas: (vista, nombre corto para las capturas, título).
pub const TABS: &[(Tab, &str, &str)] = &[
    (Tab::Start, "start", "Página inicial"), (Tab::Matrix, "matrix", "Matriz de relaciones"), (Tab::List, "list", "Lista de elementos"), (Tab::Board, "board", "Tablero"), (Tab::Gantt, "gantt", "Cronograma"), (Tab::Code, "code", "Código"), (Tab::Sql, "sql", "SQL"),
    (Tab::Glossary, "glossary", "Glosario"), (Tab::Baselines, "baselines", "Líneas base"), (Tab::Stats, "stats", "Indicadores"), (Tab::Tests, "tests", "Pruebas"), (Tab::Trace, "trace", "Trazabilidad"), (Tab::Query, "query", "Buscar con SQL"), (Tab::Gaps, "gaps", "Brechas"),
    (Tab::Scripts, "scripts", "Guiones"), (Tab::Templates, "templates", "Plantillas de código"), (Tab::Decide, "decide", "Tablas de decisión"), (Tab::Process, "process", "Tiempos y costos"), (Tab::Math, "math", "Ecuaciones"), (Tab::DbLink, "dblink", "Base de datos"), (Tab::Commands, "commands", "Programas"),
    (Tab::Audit, "audit", "Auditoría"), (Tab::People, "people", "Personas"), (Tab::Stereos, "stereos", "Estereotipos propios"), (Tab::Calendar, "calendar", "Calendario"), (Tab::Reviews, "reviews", "Conversación y revisiones"), (Tab::Patterns, "patterns", "Patrones y marcos"), (Tab::Team, "team", "Compartir"),
    (Tab::Ai, "ai", "Asistente de IA"), (Tab::Schemas, "schemas", "Esquemas y texto"), (Tab::States, "states", "Estados a código"), (Tab::Text, "text", "Diagrama desde texto"), (Tab::Transform, "transform", "Transformar"), (Tab::Setup, "setup", "Datos del proyecto"),
];

/// Lo que se puede arrastrar entre paneles.
pub enum Drop { Tool(String), Item(Item) }

#[derive(Clone, PartialEq)]
pub enum Act {
    New, OpenFile, OpenPath(PathBuf), Save, SaveAs, Undo, Redo, Copy, Cut, Paste, Duplicate, SelectAll, Find, Remove, DeleteModel, DeleteItem(Item),
    Open(Tab), NewPackage(Option<Id>), NewDiagram(Option<Id>), NewElement(Option<Id>), Rename, ShowProps(usize), Reveal(Id), InsertRelated, ToggleFeatures(bool), FitSize, Order(bool),
    Reverse, SetRoute(Route), Straighten, HideConn, ShowConns, Layout(Arrange), Fit, Align(u8), Distribute(bool), SameSize, AddAt(String), Color(Option<[u8; 3]>),
    ExportPng, ExportSvg, CopyImage, ExportXmi, ImportXmi, ExportCsv, ImportCsv, Report, ImportCode, ImportSql, ToTables, Validate, SimStart, SimStep, SimAuto, SimStop,
    TogglePanel(u8), Theme, About, Keys, Sample,
    BrowseTab(usize), ShowOut(usize), Lock, Favorite, Hand, ImportXsd, Print, Break, NewTask, RunCommand(&'static str), StopJob, ResetPanels, Perspective(usize), Style(usize), Arrangement(usize),
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Config {
    pub dark: bool, pub snap: bool, pub grid: bool, pub minimap: bool, pub toolbox: bool, pub browser: bool, pub props: bool, pub output: bool,
    pub recent: Vec<PathBuf>, pub author: String, pub perspective: usize,
    /// Color de la ventana, según `ui::STYLES`.
    pub style: usize,
    /// Distribución, según `ui::LAYOUTS`. Sin elegir, cada color usa la que traía en la versión 1.0.
    pub layout: Option<usize>,
}
impl Default for Config {
    fn default() -> Self {
        Config { dark: false, snap: true, grid: true, minimap: true, toolbox: true, browser: true, props: true, output: true, recent: vec![], author: String::new(), perspective: 0, style: 0, layout: None }
    }
}
/// El proyecto que se usó la última vez; lo abre el asistente de IA si no se le indica otro.
pub fn last_project() -> Option<PathBuf> { home().and_then(|h| std::fs::read(h.join("config.json")).ok()).and_then(|b| serde_json::from_slice::<Config>(&b).ok()).and_then(|c| c.recent.into_iter().find(|p| p.exists())) }
fn home() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("Diagramer")).or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".config/diagramer")))
}

pub enum Dialog {
    Diagram { parent: Id, kind: usize, name: String },
    Element { parent: Id, kind: String, name: String, filter: String },
    New { name: String, picks: Vec<bool> },
    Delete(Item),
    Unsaved(Box<Act>, bool),
    Report { root: Id, format: usize, diagrams: bool, details: bool, glossary: bool, management: bool },
    Task(Task, bool),
    About,
    Keys,
    Recover(PathBuf),
}

pub struct App {
    pub m: Model,
    pub cfg: Config,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    undo: Vec<Model>,
    redo: Vec<Model>,
    key: (String, f64),
    pub tabs: Vec<Tab>,
    pub tab: usize,
    pub views: HashMap<Id, (Vec2, f32)>,
    pub cv: CanvasState,
    pub sel: Vec<Id>,
    pub sel_conn: Option<Id>,
    pub focus_item: Option<Item>,
    pub route: Route,
    pub ribbon: usize,
    pub prop_tab: usize,
    pub out_tab: usize,
    pub sim: Sim,
    pub issues: Vec<(report::Level, String, Item)>,
    pub log: Vec<String>,
    pub dialog: Option<Dialog>,
    pub reveal: Option<Id>,
    pub tree_filter: String,
    pub tree_rename: Option<(Item, String, bool)>,
    pub find: Option<(String, bool)>,
    pub box_kind: Option<String>,
    pub box_filter: String,
    pub vs: crate::views::ViewState,
    clip: Option<(Vec<Element>, Vec<Connector>, Vec<Node>, Vec<LinkView>)>,
    pub toast: Option<(String, f64)>,
    pub time: f64,
    /// Última copia conocida del archivo, para unir lo que cambien otras personas o el asistente de IA.
    pub base: Model,
    disk: crate::team::Stamp,
    looked: f64,
    /// Copia de lo bloqueado: si algo lo cambia, se devuelve a su lugar.
    locks: HashMap<Id, (Option<Element>, Option<Package>, Option<Diagram>)>,
    pub job: Option<crate::team::Job>,
    pub job_out: Vec<String>,
    pub ts: crate::tools::ToolState,
    pub browse: usize,
    logo: [egui::TextureHandle; 2],
    web: [egui::TextureHandle; 2],
    shot: Option<(PathBuf, u32)>,
    quit: bool,
    saved_at: f64,
}

const SPIDER: &[u8] = include_bytes!("../assets/spider.png");
const WEB: &[u8] = include_bytes!("../assets/spider-web.png");
/// Lee la araña; para el modo oscuro se invierten los colores y el trazo queda blanco.
fn spider(b: &[u8], white: bool) -> image::RgbaImage {
    let mut i = image::load_from_memory(b).expect("imagen incluida").to_rgba8();
    if white { image::imageops::invert(&mut i) }
    i
}
/// La araña chica; blanca se aclara un poco más para que no se vea gris al reducirla.
fn small_spider(white: bool) -> image::RgbaImage {
    let mut i = spider(SPIDER, white);
    if white { for p in i.pixels_mut() { for c in &mut p.0[..3] { *c = (255.0 * (*c as f32 / 255.0).powf(0.45)) as u8 } } }
    i
}
fn load_png(ctx: &egui::Context, name: &str, i: image::RgbaImage) -> egui::TextureHandle {
    ctx.load_texture(name, egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw()), egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR })
}

impl App {
    pub fn new(ctx: &egui::Context, shot: Option<PathBuf>, view: Option<String>, file: Option<PathBuf>) -> App {
        ui::install_fonts(ctx);
        let testing = shot.is_some();
        // En modo de captura no se lee ni se escribe nada de la persona.
        let mut cfg: Config = if testing { Config::default() } else { home().and_then(|h| std::fs::read(h.join("config.json")).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() };
        cfg.perspective = cfg.perspective.min(kinds::GROUPS.len());
        cfg.style = cfg.style.min(ui::STYLES.len() - 1);
        // Desde aquí el color y la distribución se eligen por separado.
        cfg.layout = Some(cfg.layout.unwrap_or(cfg.style).min(ui::LAYOUTS.len() - 1));
        let (m, first) = crate::sample::build();
        let mut a = App {
            base: m.clone(), disk: None, looked: 0.0, locks: HashMap::new(), job: None, job_out: vec![], ts: Default::default(), browse: 0, m, path: None, dirty: false, undo: vec![], redo: vec![], key: (String::new(), 0.0), tabs: vec![Tab::Start, Tab::Diagram(first)], tab: 1, views: HashMap::new(),
            cv: CanvasState { fit: true, ..Default::default() }, sel: vec![], sel_conn: None, focus_item: Some(Item::Diagram(first)), route: Route::Ortho, ribbon: 0, prop_tab: 0, out_tab: 0,
            sim: Sim::default(), issues: vec![], log: vec!["Listo. Este es un proyecto de ejemplo; puedes cambiarlo o crear uno nuevo.".into()], dialog: None, reveal: Some(first), tree_filter: String::new(), tree_rename: None,
            find: None, box_kind: None, box_filter: String::new(), vs: Default::default(), clip: None, toast: None, time: 0.0,
            logo: [false, true].map(|w| load_png(ctx, "logo", small_spider(w))), web: [false, true].map(|w| load_png(ctx, "web", spider(WEB, w))),
            shot: shot.map(|p| (p, 0)), quit: false, saved_at: 0.0, cfg,
        };
        a.issues = report::validate(&a.m);
        a.look(ctx);
        if let Some(p) = file.or_else(|| if testing { None } else { a.cfg.recent.first().filter(|p| p.exists()).cloned() }) { a.open_path(p) }
        if !testing { if let Some(r) = home().map(|h| h.join("recuperado.dgm")).filter(|r| r.exists()) { a.dialog = Some(Dialog::Recover(r)) } }
        if let Some(v) = view { a.demo(ctx, &v) }
        a
    }
    pub fn layout(&self) -> usize { self.cfg.layout.unwrap_or(0) }
    /// Aplica el color, el modo y la distribución elegidos a la ventana y a su icono.
    fn look(&self, ctx: &egui::Context) {
        ui::apply_theme(ctx, self.cfg.style, self.cfg.dark);
        ui::set_layout(ctx, self.layout());
        let i = small_spider(self.cfg.dark);
        ctx.send_viewport_cmd(egui::ViewportCommand::Icon(Some(std::sync::Arc::new(egui::IconData { width: i.width(), height: i.height(), rgba: i.into_raw() }))));
    }
    /// La araña del encabezado y la que lleva telaraña, negras o blancas según el modo.
    pub fn logo(&self) -> egui::TextureId { self.logo[self.cfg.dark as usize].id() }
    pub fn web(&self) -> egui::TextureId { self.web[self.cfg.dark as usize].id() }
    /// Abre una vista concreta; se usa para revisar cada pantalla con capturas.
    fn demo(&mut self, ctx: &egui::Context, v: &str) {
        for w in v.split(',') {
            if let Some(d) = self.m.diagrams.values().find(|d| d.kind.eq_ignore_ascii_case(w)).map(|d| d.id) { self.open(Tab::Diagram(d)); continue }
            if let Some(t) = TABS.iter().find(|t| t.1 == w) {
                self.focus_item = self.m.elements.values().find(|e| e.name == if w == "trace" { "Realizar pedido" } else { "Pedido" }).map(|e| Item::Element(e.id));
                if w == "baselines" { crate::views::add_baseline(self) }
                self.open(t.0);
                continue;
            }
            match w {
                "sim" => { self.run(ctx, Act::SimStart); self.run(ctx, Act::SimStep); self.run(ctx, Act::SimStep) }
                "select" => if let Some(e) = self.m.elements.values().find(|e| e.name == "Pedido").map(|e| e.id) { self.select_one(e); self.prop_tab = 1 },
                "dark" => { self.cfg.dark = true; self.look(ctx) }
                "cielo" => { self.cfg.style = 1; self.look(ctx) }
                "jade" => { self.cfg.style = 2; self.look(ctx) }
                "amplia" => { self.cfg.layout = Some(1); self.look(ctx) }
                "newdiagram" => self.run(ctx, Act::NewDiagram(None)), "new" => self.run(ctx, Act::New), "about" => self.run(ctx, Act::About), "find" => self.find = Some(("pedido".into(), false)), "report" => self.run(ctx, Act::Report),
                "layers" => self.run(ctx, Act::Layout(Arrange::Layers)),
                _ => if let Some(n) = w.strip_prefix("ribbon").and_then(|n| n.parse().ok()) { self.ribbon = n } else if let Some(n) = w.strip_prefix("props").and_then(|n| n.parse().ok()) { self.prop_tab = n } else if let Some(n) = w.strip_prefix("browse").and_then(|n| n.parse().ok()) { self.browse = n },
            }
        }
    }

    /// En las pruebas no hay captura pendiente, pero tampoco se tocan los archivos de la persona.
    #[cfg(test)]
    pub fn testing_off_shot(&mut self) { self.shot = Some((PathBuf::new(), 100_000)) }

    // ---- Historial ----
    pub fn snap(&mut self) {
        self.undo.push(self.m.clone());
        if self.undo.len() > 80 { self.undo.remove(0); }
        self.redo.clear();
        self.dirty = true;
        self.key.0.clear();
    }
    /// Igual que `snap`, pero junta en un solo paso los cambios seguidos sobre lo mismo (escribir un nombre, por ejemplo).
    pub fn snap_key(&mut self, k: &str) {
        if self.key.0 != k || self.time - self.key.1 > 1.5 { self.snap(); self.key.0 = k.into() }
        self.key.1 = self.time;
        self.dirty = true;
    }
    fn after_restore(&mut self) {
        let m = &self.m;
        self.sel.retain(|i| m.elements.contains_key(i));
        self.sel_conn = self.sel_conn.filter(|c| m.connectors.contains_key(c));
        self.tabs.retain(|t| !matches!(t, Tab::Diagram(d) if !m.diagrams.contains_key(d)));
        if self.tabs.is_empty() { self.tabs.push(Tab::Start) }
        self.tab = self.tab.min(self.tabs.len() - 1);
        self.focus_item = self.focus_item.filter(|i| match i { Item::Element(e) => m.elements.contains_key(e), Item::Package(e) => m.packages.contains_key(e), Item::Diagram(e) => m.diagrams.contains_key(e), Item::Connector(e) => m.connectors.contains_key(e) });
        if self.sim.running && !m.diagrams.contains_key(&self.sim.diagram) { self.sim.stop() }
        self.cv.rename = None;
        self.cv.pending = None;
        self.relock();
    }
    pub fn can_undo(&self) -> bool { !self.undo.is_empty() }
    pub fn can_redo(&self) -> bool { !self.redo.is_empty() }
    pub fn has_clip(&self) -> bool { self.clip.is_some() }

    // ---- Bloqueos y favoritos ----
    fn focus_id(&self) -> Option<Id> { match self.focus_item { Some(Item::Package(i) | Item::Element(i) | Item::Diagram(i)) => Some(i), _ => None } }
    pub fn focus_locked(&self) -> bool { self.focus_id().is_some_and(|i| self.m.is_locked(i)) }
    pub fn focus_fav(&self) -> bool { self.focus_id().is_some_and(|i| self.m.favorites.contains(&i)) }
    fn relock(&mut self) {
        let m = &self.m;
        self.locks = m.elements.keys().chain(m.packages.keys()).chain(m.diagrams.keys()).filter(|i| m.is_locked(**i)).map(|i| (*i, (m.elements.get(i).cloned(), m.packages.get(i).cloned(), m.diagrams.get(i).cloned()))).collect();
    }
    /// Devuelve lo bloqueado a como estaba si algo lo cambió en este cuadro.
    fn guard(&mut self) {
        if self.locks.is_empty() { return }
        let mut bad = false;
        for (i, (e, p, d)) in &self.locks {
            if let Some(e) = e { if self.m.elements.get(i) != Some(e) { self.m.elements.insert(*i, e.clone()); bad = true } }
            if let Some(p) = p { if self.m.packages.get(i) != Some(p) { self.m.packages.insert(*i, p.clone()); bad = true } }
            if let Some(d) = d { if self.m.diagrams.get(i) != Some(d) { self.m.diagrams.insert(*i, d.clone()); bad = true } }
        }
        if bad { self.m.tidy(); self.toast = Some(("Está bloqueado. Quita el candado para cambiarlo.".into(), self.time + 3.0)) }
    }

    // ---- Trabajo compartido ----
    pub fn who(&self) -> String { [&self.cfg.author, &self.m.author].into_iter().find(|s| !s.trim().is_empty()).cloned().unwrap_or_else(|| "Yo".into()) }
    /// Une a lo que está abierto los cambios que otra persona o el asistente guardó en el archivo.
    pub fn sync(&mut self) {
        let Some(p) = self.path.clone() else { return };
        let now = crate::team::stamp(&p);
        if now.is_none() || now == self.disk { return }
        // Si el archivo está a medio escribir, se intenta de nuevo en la próxima revisión.
        let Ok(d) = crate::team::read(&p) else { return };
        self.disk = now;
        if d.to_json() == self.base.to_json() { return }
        let was = self.dirty;
        let (m, clash) = if was { Model::merge(&self.base, &self.m, &d) } else { (d.clone(), vec![]) };
        self.snap();
        self.m = m;
        self.base = d;
        self.dirty = was;
        self.after_restore();
        self.toast(if clash.is_empty() { "El proyecto recibió cambios de otra persona o del asistente".to_string() } else { format!("Se unieron los cambios. Se conservó tu versión de: {}", clash.join(", ")) });
    }
    pub fn start_job(&mut self, c: &Command) {
        if self.job.is_some() { self.toast("Espera a que termine el programa actual"); return }
        self.job_out = vec![format!("> {}", c.line)];
        match crate::team::Job::command(&c.name, &c.line, &c.dir) { Ok(j) => { self.job = Some(j); self.cfg.output = true; self.out_tab = 4 } Err(e) => self.toast(e) }
    }
    fn poll(&mut self, ctx: &egui::Context) {
        use crate::team::Out;
        let Some(j) = &self.job else { return };
        ctx.request_repaint_after(std::time::Duration::from_millis(80));
        let mut end = false;
        let mut got = vec![];
        for _ in 0..2000 { match j.rx.try_recv() { Ok(o) => got.push(o), Err(std::sync::mpsc::TryRecvError::Empty) => break, Err(_) => { end = true; break } } }
        for o in got { match o {
            Out::Line(l) => { self.job_out.push(l); if self.job_out.len() > 5000 { self.job_out.drain(..1000); } }
            Out::End(ok) => { self.job_out.push(if ok { "Terminó bien" } else { "Terminó con errores" }.into()); end = true }
            o => { crate::tools::receive(self, o); end = true }
        } }
        if end { self.job = None }
    }
    /// Después de cambiar el modelo entero (guion, versión anterior): limpia lo que ya no existe.
    pub fn restored(&mut self) { self.after_restore() }
    pub fn toast(&mut self, t: impl Into<String>) {
        let t = t.into();
        self.log.push(t.clone());
        self.toast = Some((t, self.time + 3.5));
    }
    pub fn select_one(&mut self, id: Id) { self.sel = vec![id]; self.sel_conn = None; self.focus_item = Some(Item::Element(id)) }
    pub fn open(&mut self, t: Tab) {
        self.tab = self.tabs.iter().position(|x| *x == t).unwrap_or_else(|| { self.tabs.push(t); self.tabs.len() - 1 });
        self.sel.clear();
        self.sel_conn = None;
        if let Tab::Diagram(d) = t { if !self.views.contains_key(&d) { self.cv.fit = true } self.focus_item = Some(Item::Diagram(d)); self.reveal = Some(d); self.box_kind = None }
    }
    pub fn current(&self) -> Option<Id> {
        match self.tabs.get(self.tab) { Some(Tab::Diagram(d)) if self.m.diagrams.contains_key(d) => Some(*d), _ => None }
    }
    /// Paquete donde conviene crear cosas según lo que esté elegido.
    pub fn target_package(&self) -> Id {
        let id = match self.focus_item { Some(Item::Package(i) | Item::Element(i) | Item::Diagram(i)) => i, _ => self.current().unwrap_or(self.m.root()) };
        self.m.package_of(id)
    }

    // ---- Archivos ----
    fn load(&mut self, m: Model, path: Option<PathBuf>) {
        self.m = m;
        self.path = path;
        self.dirty = false;
        self.undo.clear();
        self.redo.clear();
        self.views.clear();
        self.sel.clear();
        self.sel_conn = None;
        self.focus_item = None;
        self.sim = Sim::default();
        self.vs = Default::default();
        self.cv = CanvasState { fit: true, ..Default::default() };
        self.base = self.m.clone();
        self.disk = self.path.as_deref().and_then(crate::team::stamp);
        self.ts = Default::default();
        self.relock();
        self.tabs = vec![Tab::Start];
        self.tab = 0;
        if let Some(d) = self.m.diagrams.values().next().map(|d| d.id) { self.open(Tab::Diagram(d)) }
        self.issues = report::validate(&self.m);
    }
    pub fn open_path(&mut self, p: PathBuf) {
        let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if crate::eaproj::EXTS.contains(&ext.as_str()) {
            match crate::eaproj::open(&p) {
                // Sin ruta propia: al guardar se crea un proyecto nuevo y el original queda intacto.
                Ok(m) => { let n = (m.elements.len(), m.diagrams.len()); self.load(m, None); self.dirty = true; self.toast(format!("Proyecto abierto: {} elementos y {} diagramas. Al guardar se crea un archivo nuevo.", n.0, n.1)) }
                Err(e) => self.toast(e),
            }
            return;
        }
        match xmi::read_text(&p).and_then(|s| Model::from_json(&s)) {
            Ok(m) => { self.load(m, Some(p.clone())); self.remember(p) }
            Err(e) => { self.cfg.recent.retain(|r| *r != p); self.toast(e) }
        }
    }
    fn remember(&mut self, p: PathBuf) {
        self.cfg.recent.retain(|r| *r != p);
        self.cfg.recent.insert(0, p);
        self.cfg.recent.truncate(8);
        self.save_config();
    }
    fn save_config(&self) {
        if self.shot.is_some() { return }
        if let Some(h) = home() { let _ = std::fs::create_dir_all(&h); let _ = std::fs::write(h.join("config.json"), serde_json::to_vec_pretty(&self.cfg).unwrap_or_default()); }
    }
    fn save(&mut self, ask: bool) -> bool {
        self.finish_rename();
        let p = match (&self.path, ask) {
            (Some(p), false) => p.clone(),
            _ => match rfd::FileDialog::new().set_title("Guardar proyecto").add_filter("Proyecto de Diagramer", &["dgm"]).set_file_name(format!("{}.dgm", clean_name(&self.m.name))).save_file() { Some(p) => p, None => return false },
        };
        // En un archivo distinto la persona ya aceptó reemplazar lo que hubiera: ahí no se une nada.
        match crate::team::save_merged(&p, &self.base, &self.m, &self.who(), self.path.as_ref() != Some(&p)) {
            Ok((m, clash)) => {
                if m.to_json() != self.m.to_json() { self.m = m; self.after_restore() }
                self.base = self.m.clone();
                self.disk = crate::team::stamp(&p);
                self.path = Some(p.clone());
                self.dirty = false;
                self.remember(p);
                self.drop_recovery();
                self.toast(if clash.is_empty() { "Proyecto guardado".to_string() } else { format!("Guardado. Otra persona cambió lo mismo y se conservó tu versión de: {}", clash.join(", ")) });
                true
            }
            Err(e) => { self.toast(e); false }
        }
    }
    fn drop_recovery(&self) { if self.shot.is_none() { if let Some(h) = home() { let _ = std::fs::remove_file(h.join("recuperado.dgm")); } } }
    pub fn export(&mut self, title: &str, name: &str, ext: &str, data: Vec<u8>) {
        if let Some(p) = rfd::FileDialog::new().set_title(title).add_filter(ext.to_uppercase(), &[ext]).set_file_name(format!("{}.{ext}", clean_name(name))).save_file() {
            match std::fs::write(&p, data) { Ok(_) => { self.toast(format!("Guardado en {}", p.display())); if matches!(ext, "html" | "rtf" | "pdf" | "docx") { let _ = open::that(&p); } } Err(e) => self.toast(format!("No se pudo guardar: {e}")) }
        }
    }
    pub fn pick(&mut self, title: &str, name: &str, ext: &[&str]) -> Option<(PathBuf, String)> {
        let p = rfd::FileDialog::new().set_title(title).add_filter(name, ext).pick_file()?;
        match xmi::read_text(&p) { Ok(s) => Some((p, s)), Err(e) => { self.toast(e); None } }
    }
    pub fn sizer(ctx: &egui::Context) -> impl Fn(&Element, &Node) -> (f32, f32) {
        let sc = Scene::new(ctx);
        move |e, n| { let s = shapes::natural_size(&sc, e, n); let k = kinds::kind(&e.kind); (s.x.max(k.w), if kinds::has_features(&e.kind) { s.y } else { s.y.max(k.h) }) }
    }

    // ---- Órdenes ----
    fn with_link(&mut self, f: impl Fn(&mut LinkView)) {
        if let (Some(d), Some(c)) = (self.current(), self.sel_conn) { self.snap(); if let Some(l) = self.m.diagrams.get_mut(&d).and_then(|d| d.links.iter_mut().find(|l| l.conn == c)) { f(l) } }
    }
    fn with_nodes(&mut self, least: usize, f: impl FnOnce(&mut Vec<&mut Node>)) {
        let Some(d) = self.current() else { return };
        if self.sel.len() < least { self.toast(if least > 1 { format!("Elige al menos {least} elementos") } else { "Elige un elemento primero".into() }); return }
        self.snap();
        let sel = self.sel.clone();
        // El primero elegido manda: los demás se ajustan a él.
        let g = self.m.diagrams.get_mut(&d).unwrap();
        let mut v: Vec<&mut Node> = g.nodes.iter_mut().filter(|n| sel.contains(&n.el)).collect();
        v.sort_by_key(|n| sel.iter().position(|s| *s == n.el));
        if !v.is_empty() { f(&mut v) }
    }
    fn copy(&mut self) -> bool {
        let Some(d) = self.current().map(|d| &self.m.diagrams[&d]) else { return false };
        if self.sel.is_empty() { return false }
        let inn = |i: &Id| self.sel.contains(i);
        let cs: Vec<Connector> = self.m.connectors.values().filter(|c| inn(&c.src) && inn(&c.dst) && (c.seq_diagram == 0 || c.seq_diagram == d.id)).cloned().collect();
        self.clip = Some((self.sel.iter().filter_map(|i| self.m.el(*i).cloned()).collect(), cs.clone(), d.nodes.iter().filter(|n| inn(&n.el)).cloned().collect(), d.links.iter().filter(|l| cs.iter().any(|c| c.id == l.conn)).cloned().collect()));
        true
    }
    fn paste(&mut self, at: Option<egui::Pos2>) {
        let (Some(did), Some((es, cs, ns, ls))) = (self.current(), self.clip.clone()) else { return };
        self.snap();
        let parent = self.m.diagrams[&did].parent;
        let mut map = HashMap::new();
        for mut e in es { let id = self.m.fresh(); map.insert(e.id, id); e.id = id; e.parent = parent; self.m.elements.insert(id, e); }
        let mut cm = HashMap::new();
        for mut c in cs { let id = self.m.fresh(); cm.insert(c.id, id); c.id = id; c.src = map[&c.src]; c.dst = map[&c.dst]; if c.seq_diagram != 0 { c.seq_diagram = did } self.m.connectors.insert(id, c); }
        let (x0, y0) = ns.iter().fold((f32::MAX, f32::MAX), |a, n| (a.0.min(n.x), a.1.min(n.y)));
        let (dx, dy) = at.map(|p| (p.x - x0, p.y - y0)).unwrap_or((30.0, 30.0));
        let g = self.m.diagrams.get_mut(&did).unwrap();
        self.sel = map.values().copied().collect();
        self.sel_conn = None;
        for mut n in ns { n.el = map[&n.el]; n.x += dx; n.y += dy; g.nodes.push(n) }
        for mut l in ls { l.conn = cm[&l.conn]; for b in &mut l.bends { b.0 += dx; b.1 += dy } g.links.push(l) }
    }
    fn image(&mut self, ctx: &egui::Context) -> Option<(String, String)> {
        let Some(d) = self.current() else { self.toast("Abre un diagrama primero"); return None };
        let d = &self.m.diagrams[&d];
        Some((d.name.clone(), report::diagram_scene(ctx, &self.m, d).to_svg(&d.name)))
    }
    pub fn imported(&mut self, ctx: &egui::Context, ids: Vec<Id>, pkg: Id, name: &str, kind: &str, what: &str) {
        if ids.is_empty() { self.toast(format!("No se encontraron {what} en el archivo")); return }
        let n = ids.len();
        let d = codegen::diagram_for(&mut self.m, &ids, pkg, name, kind, Self::sizer(ctx));
        self.open(Tab::Diagram(d));
        self.toast(format!("Se importaron {n} {what}"));
    }
    pub fn delete_item(&mut self, i: Item) {
        if matches!(i, Item::Package(p) if p == self.m.root()) { self.toast("El paquete principal no se puede eliminar"); return }
        if let Item::Package(k) | Item::Element(k) | Item::Diagram(k) = i { if self.locks.keys().any(|l| self.m.inside(*l, k)) { self.toast("Hay algo bloqueado ahí. Quita el candado primero."); return } }
        self.snap();
        self.m.delete(i);
        self.after_restore();
    }

    pub fn run(&mut self, ctx: &egui::Context, a: Act) {
        let did = self.current();
        match a {
            Act::New | Act::OpenFile | Act::OpenPath(_) | Act::Sample if self.dirty => self.dialog = Some(Dialog::Unsaved(Box::new(a), false)),
            Act::New => self.dialog = Some(Dialog::New { name: "Proyecto nuevo".into(), picks: vec![false; crate::views::TEMPLATES.len()] }),
            Act::OpenFile => if let Some(p) = rfd::FileDialog::new().set_title("Abrir proyecto").add_filter("Todos los proyectos", &["dgm", "qea", "qeax", "eap", "eapx", "feap"]).add_filter("Proyecto de Diagramer", &["dgm"]).add_filter("Proyectos QEA y EAP", crate::eaproj::EXTS).pick_file() { self.open_path(p) },
            Act::OpenPath(p) => self.open_path(p),
            Act::Sample => { let (m, d) = crate::sample::build(); self.load(m, None); self.open(Tab::Diagram(d)) }
            Act::Save => { self.save(false); }
            Act::SaveAs => { self.save(true); }
            Act::Undo => if let Some(m) = self.undo.pop() { self.redo.push(std::mem::replace(&mut self.m, m)); self.key.0.clear(); self.dirty = true; self.after_restore() },
            Act::Redo => if let Some(m) = self.redo.pop() { self.undo.push(std::mem::replace(&mut self.m, m)); self.key.0.clear(); self.dirty = true; self.after_restore() },
            Act::Copy => { if self.copy() { self.toast("Copiado") } }
            Act::Cut => if self.copy() { self.run(ctx, Act::Remove) },
            Act::Paste => { let at = self.cv.menu_at; self.paste(if at != egui::Pos2::ZERO { Some(at) } else { None }); self.cv.menu_at = egui::Pos2::ZERO }
            Act::Duplicate => { let keep = self.clip.take(); if self.copy() { self.paste(None) } self.clip = keep }
            Act::SelectAll => if let Some(d) = did { self.sel = self.m.diagrams[&d].nodes.iter().map(|n| n.el).collect(); self.sel_conn = None },
            Act::Find => self.find = Some((String::new(), true)),
            Act::Remove => {
                if self.sel_conn.is_some() { return self.run(ctx, Act::DeleteModel) }
                if let (Some(d), false) = (did, self.sel.is_empty()) {
                    self.snap();
                    let sel = std::mem::take(&mut self.sel);
                    let cs: Vec<Id> = self.m.connectors.values().filter(|c| sel.contains(&c.src) || sel.contains(&c.dst)).map(|c| c.id).collect();
                    self.m.connectors.retain(|_, c| !(c.seq_diagram == d && (sel.contains(&c.src) || sel.contains(&c.dst))));
                    let g = self.m.diagrams.get_mut(&d).unwrap();
                    g.nodes.retain(|n| !sel.contains(&n.el));
                    g.links.retain(|l| !cs.contains(&l.conn));
                    self.focus_item = Some(Item::Diagram(d));
                }
            }
            Act::DeleteModel => {
                if let Some(c) = self.sel_conn.take() { self.snap(); self.m.delete(Item::Connector(c)); self.after_restore() }
                else if self.sel.iter().any(|s| self.locks.keys().any(|l| self.m.inside(*l, *s))) { self.toast("Hay algo bloqueado. Quita el candado primero.") }
                else if !self.sel.is_empty() { self.snap(); for s in std::mem::take(&mut self.sel) { self.m.delete(Item::Element(s)) } self.after_restore() }
            }
            Act::DeleteItem(i) => self.dialog = Some(Dialog::Delete(i)),
            Act::Open(t) => self.open(t),
            Act::NewPackage(p) => { let p = p.unwrap_or(self.target_package()); self.snap(); let id = self.m.add_package("Paquete nuevo", p); self.reveal = Some(id); self.focus_item = Some(Item::Package(id)); self.tree_rename = Some((Item::Package(id), "Paquete nuevo".into(), true)); self.cfg.browser = true }
            Act::NewDiagram(p) => self.dialog = Some(Dialog::Diagram { parent: p.unwrap_or(self.target_package()), kind: kinds::DIAGRAMS.iter().position(|d| self.cfg.perspective == 0 || d.group == kinds::GROUPS[self.cfg.perspective - 1]).unwrap_or(0), name: String::new() }),
            Act::NewElement(p) => self.dialog = Some(Dialog::Element { parent: p.unwrap_or(self.target_package()), kind: "Class".into(), name: String::new(), filter: String::new() }),
            Act::Rename => { if let [s] = self.sel[..] { self.start_rename(s) } else if let Some(i @ (Item::Package(k) | Item::Element(k) | Item::Diagram(k))) = self.focus_item { self.tree_rename = Some((i, self.m.name_of(k), true)); self.reveal = Some(k) } }
            Act::ShowProps(i) => { self.cfg.props = true; self.prop_tab = i }
            Act::Reveal(i) => { self.cfg.browser = true; self.reveal = Some(i); self.tree_filter.clear() }
            Act::InsertRelated => if let (Some(d), [s]) = (did, &self.sel[..]) {
                let s = *s;
                let here: Vec<Id> = self.m.diagrams[&d].nodes.iter().map(|n| n.el).collect();
                let mut near: Vec<Id> = self.m.connectors.values().filter(|c| c.seq_diagram == 0 && (c.src == s || c.dst == s)).map(|c| if c.src == s { c.dst } else { c.src }).filter(|i| !here.contains(i)).collect();
                near.sort(); near.dedup();
                if near.is_empty() { self.toast("Todo lo relacionado ya está en el diagrama"); return }
                self.snap();
                let n = self.m.diagrams[&d].nodes.iter().find(|n| n.el == s).cloned().unwrap_or_default();
                for (i, e) in near.into_iter().enumerate() { self.place_existing(ctx, d, e, pos2(n.x + n.w + 80.0, n.y + i as f32 * 110.0)) }
            },
            Act::ToggleFeatures(at) => { self.with_nodes(1, |v| for n in v { if at { n.hide_attrs = !n.hide_attrs } else { n.hide_ops = !n.hide_ops } }); self.fit_size(ctx) }
            Act::FitSize => { if !self.sel.is_empty() { self.snap(); self.fit_size(ctx) } else { self.toast("Elige un elemento primero") } }
            Act::Order(front) => if let (Some(d), false) = (did, self.sel.is_empty()) { self.snap(); let sel = self.sel.clone(); self.m.diagrams.get_mut(&d).unwrap().nodes.sort_by_key(|n| sel.contains(&n.el) == front) },
            Act::Reverse => if let Some(c) = self.sel_conn { self.snap(); let c = self.m.connectors.get_mut(&c).unwrap(); std::mem::swap(&mut c.src, &mut c.dst); std::mem::swap(&mut c.src_mult, &mut c.dst_mult); std::mem::swap(&mut c.src_role, &mut c.dst_role) },
            Act::SetRoute(r) => { self.route = r; if self.sel_conn.is_some() { self.with_link(|l| l.route = r) } else if let Some(d) = did { self.snap(); let sel = self.sel.clone(); let cs: Vec<Id> = self.m.connectors.values().filter(|c| sel.is_empty() || sel.contains(&c.src) || sel.contains(&c.dst)).map(|c| c.id).collect(); for l in &mut self.m.diagrams.get_mut(&d).unwrap().links { if cs.contains(&l.conn) { l.route = r } } } }
            Act::Straighten => self.with_link(|l| l.bends.clear()),
            Act::HideConn => { self.with_link(|l| l.hidden = true); self.sel_conn = None }
            Act::ShowConns => if let Some(d) = did {
                self.snap();
                let g = self.m.diagrams.get_mut(&d).unwrap();
                for l in &mut g.links { l.hidden = false }
                let here: Vec<Id> = g.nodes.iter().map(|n| n.el).collect();
                for c in self.m.connectors.values().filter(|c| c.seq_diagram == 0 && here.contains(&c.src) && here.contains(&c.dst)) { if !g.links.iter().any(|l| l.conn == c.id) { g.links.push(LinkView { conn: c.id, route: self.route, ..Default::default() }) } }
            },
            Act::Layout(s) => if let Some(d) = did { self.snap(); crate::layout::arrange(&mut self.m, d, s); self.cv.fit = true } else { self.toast("Abre un diagrama primero") },
            Act::Fit => self.cv.fit = true,
            Act::Align(k) => self.with_nodes(2, |v| {
                let r = shapes::node_rect(v[0]);
                for n in v { match k { 0 => n.x = r.left(), 1 => n.x = r.center().x - n.w / 2.0, 2 => n.x = r.right() - n.w, 3 => n.y = r.top(), 4 => n.y = r.center().y - n.h / 2.0, _ => n.y = r.bottom() - n.h } }
            }),
            Act::Distribute(h) => self.with_nodes(3, |v| {
                let get = |n: &Node| if h { (n.x, n.w) } else { (n.y, n.h) };
                v.sort_by(|a, b| get(a).0.total_cmp(&get(b).0));
                let (a, z) = (get(v[0]).0, { let l = get(v[v.len() - 1]); l.0 + l.1 });
                let used: f32 = v.iter().map(|n| get(n).1).sum();
                let gap = (z - a - used) / (v.len() - 1) as f32;
                let mut p = a;
                for n in v { let w = get(n).1; if h { n.x = p } else { n.y = p } p += w + gap }
            }),
            Act::SameSize => self.with_nodes(2, |v| { let (w, h) = (v[0].w, v[0].h); for n in v { n.w = w; n.h = h } }),
            Act::AddAt(k) => if let Some(d) = did { self.snap(); let id = self.place_new(ctx, d, &k, self.cv.menu_at); self.select_one(id); self.start_rename(id) },
            Act::Color(c) => if !self.sel.is_empty() { self.snap_key("color"); for s in self.sel.clone() { if let Some(e) = self.m.elements.get_mut(&s) { e.fill = c } } } else { self.toast("Elige un elemento primero") },
            Act::ExportPng => if let Some((n, s)) = self.image(ctx) { match crate::scene::svg_to_png(&s, 2.0) { Ok(b) => self.export("Guardar imagen", &n, "png", b), Err(e) => self.toast(e) } },
            Act::ExportSvg => if let Some((n, s)) = self.image(ctx) { self.export("Guardar imagen", &n, "svg", s.into_bytes()) },
            Act::CopyImage => if let Some((_, s)) = self.image(ctx) {
                match crate::scene::svg_to_png(&s, 2.0).and_then(|b| image::load_from_memory(&b).map_err(|e| e.to_string())) {
                    Ok(i) => { let i = i.to_rgba8(); ctx.copy_image(egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw())); self.toast("Imagen copiada") }
                    Err(e) => self.toast(e),
                }
            },
            Act::ExportXmi => { let s = xmi::export(&self.m); let n = self.m.name.clone(); self.export("Exportar XMI", &n, "xmi", s.into_bytes()) }
            Act::ImportXmi => if let Some((_, s)) = self.pick("Importar XMI", "XMI", &["xmi", "xml", "uml"]) {
                let p = self.target_package();
                self.snap();
                match xmi::import(&mut self.m, &s, p) {
                    Ok((pk, el)) => {
                        // Un diagrama por paquete, porque el estándar no describe cómo se veía cada uno.
                        let mut last = None;
                        for k in pk { let ids: Vec<Id> = el.iter().copied().filter(|e| self.m.package_of(*e) == k).collect(); if !ids.is_empty() { let n = self.m.name_of(k); last = Some(codegen::diagram_for(&mut self.m, &ids, k, &n, "Class", Self::sizer(ctx))) } }
                        if let Some(d) = last { self.open(Tab::Diagram(d)) }
                        self.toast(format!("Se importaron {} elementos", el.len()))
                    }
                    Err(e) => { self.undo.pop(); self.toast(e) }
                }
            },
            Act::ExportCsv => { let s = report::csv(&self.m); let n = self.m.name.clone(); self.export("Exportar lista", &n, "csv", s.into_bytes()) }
            Act::ImportCsv => if let Some((_, s)) = self.pick("Importar lista", "CSV", &["csv", "txt"]) { let p = self.target_package(); self.snap(); match report::import_csv(&mut self.m, &s, p) { Ok(v) => { self.focus_item = Some(Item::Package(p)); self.open(Tab::List); self.toast(format!("Se importaron {} elementos", v.len())) } Err(e) => { self.undo.pop(); self.toast(e) } } },
            Act::Report => self.dialog = Some(Dialog::Report { root: self.m.root(), format: 0, diagrams: true, details: true, glossary: true, management: true }),
            Act::ImportCode => if let Some(v) = rfd::FileDialog::new().set_title("Importar código").add_filter("Código fuente", &["java", "cs", "py", "ts", "tsx", "js", "h", "hpp", "cpp", "cc", "php", "kt"]).pick_files() {
                let files: Vec<(String, String)> = v.iter().filter_map(|p| Some((p.file_name()?.to_string_lossy().to_string(), xmi::read_text(p).ok()?))).collect();
                let p = self.target_package();
                self.snap();
                let ids = codegen::import_code(&mut self.m, &files, p);
                self.imported(ctx, ids, p, "Código importado", "Class", "clases");
            },
            Act::ImportSql => if let Some((_, s)) = self.pick("Importar esquema", "SQL", &["sql", "ddl", "txt"]) { let p = self.target_package(); self.snap(); let ids = codegen::import_ddl(&mut self.m, &s, p); self.imported(ctx, ids, p, "Esquema importado", "Database", "tablas") },
            Act::ToTables => {
                let src: Vec<Id> = if !self.sel.is_empty() { self.sel.clone() } else if let Some(d) = did { self.m.diagrams[&d].nodes.iter().map(|n| n.el).collect() } else { let p = self.target_package(); self.m.elements.values().filter(|e| e.parent == p).map(|e| e.id).collect() };
                if !src.iter().any(|i| self.m.el(*i).is_some_and(|e| matches!(e.kind.as_str(), "Class" | "EntityClass" | "Block"))) { self.toast("Elige clases o abre un diagrama de clases"); return }
                self.snap();
                let r = self.m.root();
                let p = self.m.add_package("Tablas generadas", r);
                let ids = codegen::classes_to_tables(&mut self.m, &src, p);
                self.imported(ctx, ids, p, "Tablas generadas", "Database", "tablas");
            }
            Act::Validate => { self.issues = report::validate(&self.m); self.cfg.output = true; self.out_tab = 1; self.toast(format!("Revisión terminada: {} avisos", self.issues.len())) }
            Act::SimStart => { let d = did.unwrap_or(0); match self.sim.start(&self.m, d) { Ok(_) => { self.cfg.output = true; self.out_tab = 2 } Err(e) => self.toast(e) } }
            Act::SimStep => { if !self.sim.running { self.run(ctx, Act::SimStart) } else { self.sim.step(&self.m, false); if !self.sim.choices(&self.m).is_empty() { self.out_tab = 2 } } }
            Act::SimAuto => { if !self.sim.running { self.run(ctx, Act::SimStart) } self.sim.auto = !self.sim.auto; self.sim.next_at = self.time + 0.4 }
            Act::SimStop => self.sim.stop(),
            Act::TogglePanel(k) => { let c = &mut self.cfg; let b = match k { 0 => &mut c.toolbox, 1 => &mut c.browser, 2 => &mut c.props, 3 => &mut c.output, 4 => &mut c.grid, 5 => &mut c.snap, _ => &mut c.minimap }; *b = !*b; self.save_config() }
            Act::BrowseTab(i) => { self.cfg.browser = true; self.browse = i }
            Act::ShowOut(i) => { self.cfg.output = true; self.out_tab = i }
            Act::Lock => if let Some(i) = self.focus_id() {
                let on = !self.m.is_locked(i);
                self.snap();
                if let Some(e) = self.m.elements.get_mut(&i) { e.locked = on } else if let Some(p) = self.m.packages.get_mut(&i) { p.locked = on } else if let Some(d) = self.m.diagrams.get_mut(&i) { d.locked = on }
                if !on && self.m.is_locked(i) { self.toast("El candado está en el paquete que lo contiene") } else { self.toast(if on { "Bloqueado: nadie lo cambiará por error" } else { "Desbloqueado" }) }
                self.relock();
            } else { self.toast("Elige algo primero") },
            Act::Favorite => if let Some(i) = self.focus_id() { self.snap(); if let Some(k) = self.m.favorites.iter().position(|f| *f == i) { self.m.favorites.remove(k); } else { self.m.favorites.push(i); self.toast("Agregado a favoritos") } } else { self.toast("Elige algo primero") },
            Act::Hand => if let Some(d) = did { self.snap(); let g = self.m.diagrams.get_mut(&d).unwrap(); g.hand = !g.hand },
            Act::ImportXsd => if let Some((_, s)) = self.pick("Importar esquema XML", "XSD", &["xsd", "xml"]) { let p = self.target_package(); self.snap(); match crate::schema::import_xsd(&mut self.m, &s, p) { Ok(ids) => self.imported(ctx, ids, p, "Esquema XML", "Class", "tipos"), Err(e) => { self.undo.pop(); self.toast(e) } } },
            Act::Print => if let Some((n, s)) = self.image(ctx) {
                let f = std::env::temp_dir().join(format!("Diagramer - {}.pdf", clean_name(&n)));
                let r = crate::scene::svg_to_png(&s, 2.0).and_then(|b| { let i = image::load_from_memory(&b).map_err(|e| e.to_string())?; let v = [crate::publish::Block::Title(1, n.clone()), crate::publish::Block::Image(b, i.width(), i.height(), String::new())]; std::fs::write(&f, crate::publish::pdf(&self.m, &v)).map_err(|e| e.to_string()) });
                match r { Ok(_) => { if self.shot.is_none() { let _ = open::that(&f); } self.toast("El diagrama se abrió como PDF, listo para imprimir") } Err(e) => self.toast(e) }
            },
            Act::Break => for s in self.sel.clone() { if !self.sim.stops.remove(&s) { self.sim.stops.insert(s); } },
            Act::NewTask => self.new_task(),
            Act::RunCommand(n) => self.command(n),
            Act::StopJob => if let Some(j) = &self.job { j.stop() },
            Act::ResetPanels => { let c = &mut self.cfg; (c.toolbox, c.browser, c.props, c.output) = (true, true, true, true); ctx.data_mut(|d| for k in ["toolbox", "side", "props", "output"] { d.remove::<egui::PanelState>(egui::Id::unique(k)) }); self.save_config() }
            Act::Perspective(i) => { self.cfg.perspective = i; self.save_config() }
            Act::Theme => { self.cfg.dark = !self.cfg.dark; self.look(ctx); self.save_config() }
            Act::Style(i) => { self.cfg.style = i; self.look(ctx); self.save_config() }
            Act::Arrangement(i) => { self.cfg.layout = Some(i); self.look(ctx); self.save_config() }
            Act::About => self.dialog = Some(Dialog::About),
            Act::Keys => self.dialog = Some(Dialog::Keys),
        }
    }
    fn fit_size(&mut self, ctx: &egui::Context) {
        let Some(d) = self.current() else { return };
        let f = Self::sizer(ctx);
        let sel = self.sel.clone();
        for n in self.m.diagrams.get_mut(&d).unwrap().nodes.iter_mut().filter(|n| sel.contains(&n.el)) { if let Some(e) = self.m.elements.get(&n.el) { let e = e.clone(); (n.w, n.h) = f(&e, n) } }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        use Modifiers as M;
        if self.dialog.is_some() { return }
        let cs = M::COMMAND | M::SHIFT;
        let keys: &[(M, Key, Act)] = &[(cs, Key::S, Act::SaveAs), (M::COMMAND, Key::S, Act::Save), (M::COMMAND, Key::O, Act::OpenFile), (M::COMMAND, Key::N, Act::New), (M::COMMAND, Key::F, Act::Find),
            (M::NONE, Key::F9, Act::ShowProps(1)), (M::NONE, Key::F10, Act::ShowProps(1)), (M::NONE, Key::F11, Act::Open(Tab::Code)), (M::NONE, Key::F1, Act::Keys), (M::NONE, Key::F5, Act::SimStart), (M::NONE, Key::F6, Act::SimStep), (M::NONE, Key::F7, Act::Validate)];
        for (m, k, a) in keys { if ctx.input_mut(|i| i.consume_key(*m, *k)) { self.run(ctx, a.clone()) } }
        if ctx.text_edit_focused() || self.cv.rename.is_some() { return }
        let keys: &[(M, Key, Act)] = &[(cs, Key::Z, Act::Redo), (M::COMMAND, Key::Z, Act::Undo), (M::COMMAND, Key::Y, Act::Redo), (M::COMMAND, Key::D, Act::Duplicate), (M::COMMAND, Key::A, Act::SelectAll), (M::COMMAND, Key::Delete, Act::DeleteModel), (M::NONE, Key::Delete, Act::Remove), (M::NONE, Key::F2, Act::Rename), (M::COMMAND, Key::Num0, Act::Fit), (M::ALT, Key::Enter, Act::ShowProps(0))];
        for (m, k, a) in keys { if ctx.input_mut(|i| i.consume_key(*m, *k)) { self.run(ctx, a.clone()) } }
        if ctx.input_mut(|i| i.consume_key(M::ALT, Key::G)) { if let [s] = self.sel[..] { self.run(ctx, Act::Reveal(s)) } }
        if ctx.input(|i| i.key_pressed(Key::Escape)) { self.cv.tool = Tool::Select; self.sel.clear(); self.sel_conn = None }
        for e in ctx.input(|i| i.events.clone()) { match e { egui::Event::Copy => self.run(ctx, Act::Copy), egui::Event::Cut => self.run(ctx, Act::Cut), egui::Event::Paste(_) => { self.cv.menu_at = egui::Pos2::ZERO; self.run(ctx, Act::Paste) } _ => {} } }
        if let (Some(d), false) = (self.current(), self.sel.is_empty()) {
            let s = ctx.input(|i| if i.modifiers.shift { 1.0 } else { 10.0 });
            let dl = ctx.input_mut(|i| { let mut v = Vec2::ZERO; for (k, x, y) in [(Key::ArrowLeft, -1.0, 0.0), (Key::ArrowRight, 1.0, 0.0), (Key::ArrowUp, 0.0, -1.0), (Key::ArrowDown, 0.0, 1.0)] { if i.key_pressed(k) { v += vec2(x, y) } } v }) * s;
            if dl != Vec2::ZERO { self.snap_key("mover"); let sel = self.sel.clone(); for n in &mut self.m.diagrams.get_mut(&d).unwrap().nodes { if sel.contains(&n.el) { n.x += dl.x; n.y += dl.y } } }
        }
    }

    // ---- Ventana ----
    fn tab_title(&self, t: Tab) -> String {
        match t { Tab::Diagram(d) => self.m.name_of(d), t => TABS.iter().find(|x| x.0 == t).map(|x| x.2.to_string()).unwrap_or_default() }
    }
    fn tab_strip(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        let mut close = None;
        let mut go = None;
        egui::Panel::top("tabs").exact_size(30.0).frame(egui::Frame::new().fill(if ui::compact(ui) { p.panel } else { p.tabs }).inner_margin(egui::Margin { left: 4, right: 4, top: 3, bottom: 0 })).show_separator_line(false).show(ui, |ui| {
            egui::ScrollArea::horizontal().scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (i, t) in self.tabs.iter().enumerate() {
                    let on = i == self.tab;
                    let mut name = self.tab_title(*t);
                    if name.chars().count() > 30 { name = name.chars().take(29).collect::<String>() + "…" }
                    let g = ui.painter().layout_no_wrap(name, if on { bold(12.5) } else { egui::FontId::proportional(12.5) }, p.text);
                    let can = *t != Tab::Start;
                    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + if can { 40.0 } else { 24.0 }, 27.0), Sense::click());
                    let cr = egui::CornerRadius { nw: 5, ne: 5, sw: 0, se: 0 };
                    if on { ui.painter().rect_filled(r, cr, p.card); ui.painter().hline(r.x_range().shrink(4.0), r.top() + 1.0, Stroke::new(2.0, p.accent)); } else if resp.hovered() { ui.painter().rect_filled(r, cr, p.hover); }
                    ui.painter().galley(pos2(r.left() + 12.0, r.center().y - g.size().y / 2.0), g, p.text);
                    if can {
                        let x = Rect::from_center_size(pos2(r.right() - 13.0, r.center().y), Vec2::splat(17.0));
                        let xr = ui.interact(x, ui.scope_id().with(("cerrar", i)), Sense::click());
                        if xr.hovered() { ui.painter().rect_filled(x, 3, p.line); }
                        ui::icon(ui.painter(), x.center(), "xmark", 8.5, p.soft);
                        if xr.on_hover_text("Cerrar").clicked() || resp.middle_clicked() { close = Some(i) }
                    }
                    if resp.clicked() { go = Some(*t) }
                }
            }));
        });
        if let Some(t) = go { self.open(t) }
        if let Some(i) = close { self.tabs.remove(i); if self.tab >= i && self.tab > 0 { self.tab -= 1 } self.tab = self.tab.min(self.tabs.len().saturating_sub(1)); let t = self.tabs[self.tab]; self.open(t) }
    }
    /// Franja con el nombre, el tipo y la ruta del diagrama abierto.
    fn path_bar(&mut self, ui: &mut Ui) {
        let Some(d) = self.current() else { return };
        let p = pal(ui);
        // En la compacta el lienzo empieza bajo las pestañas; estas órdenes están en la cinta.
        if ui::compact(ui) { return }
        let mut act = None;
        egui::Panel::top("path").exact_size(26.0).frame(egui::Frame::new().fill(p.cap).inner_margin(egui::Margin::symmetric(8, 0))).show_separator_line(false).show(ui, |ui| ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let g = &self.m.diagrams[&d];
            ui::icon(ui.painter(), ui.cursor().left_center() + vec2(8.0, 0.0), "duo-diagram-project", 13.0, p.accent);
            ui.add_space(20.0);
            ui.label(egui::RichText::new(format!("{}: {}", kinds::diagram(&g.kind).label, g.name)).font(bold(12.5)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for (i, t, a, on) in [("expand", "Ver todo el diagrama", Act::Fit, false), ("sitemap", "Ordenar automáticamente", Act::Layout(Arrange::Layers), false), ("pen-ruler", "Trazo a mano", Act::Hand, g.hand), ("image", "Guardar como imagen", Act::ExportPng, false), ("play", "Simular", Act::SimStart, self.sim.running)] { if ui::icon_button(ui, i, t, on).clicked() { act = Some(a) } }
                if self.m.is_locked(d) { ui::icon(ui.painter(), ui.cursor().right_center() - vec2(10.0, 0.0), "lock", 12.0, p.accent); ui.add_space(20.0); }
                ui.add(egui::Label::new(egui::RichText::new(self.m.path_of(g.parent)).size(11.5).color(p.soft)).truncate());
            });
        }));
        if let Some(a) = act { self.run(&ui.ctx().clone(), a) }
    }
    fn status(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        egui::Panel::bottom("status").exact_size(25.0).frame(egui::Frame::new().fill(p.bar).inner_margin(egui::Margin::symmetric(10, 0))).show_separator_line(false).show(ui, |ui| ui.horizontal_centered(|ui| {
            ui.visuals_mut().override_text_color = Some(p.bar_text);
            let t = match (&self.cv.tool, self.focus_item) {
                (Tool::Element(k), _) => format!("Haz clic en el lienzo para colocar: {}. Mantén Mayús para colocar varios; Esc cancela.", k.strip_prefix('@').unwrap_or(kinds::label(k))),
                (Tool::Conn(k), _) => format!("{}: arrastra de un elemento a otro. Esc cancela.", kinds::conn_label(k)),
                (_, Some(Item::Connector(c))) => self.m.connectors.get(&c).map(|c| format!("{}: {} → {}", kinds::conn_label(&c.kind), self.m.name_of(c.src), self.m.name_of(c.dst))).unwrap_or_default(),
                (_, Some(Item::Element(i) | Item::Package(i) | Item::Diagram(i))) => self.m.path_of(i),
                _ => String::new(),
            };
            ui.add(egui::Label::new(egui::RichText::new(t).size(12.0)).truncate());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let (Some(d), true) = (self.current(), self.current().is_some_and(|d| self.views.contains_key(&d))) {
                    let mut z = self.views[&d].1 * 100.0;
                    ui.spacing_mut().slider_width = 110.0;
                    ui.visuals_mut().widgets.inactive.bg_fill = p.bar_text.gamma_multiply(0.35);
                    ui.label(egui::RichText::new(format!("{z:.0} %")).size(12.0));
                    if ui.add(egui::Slider::new(&mut z, 10.0..=400.0).logarithmic(true).show_value(false)).on_hover_text("Tamaño del diagrama").changed() { let k = z / 100.0 / self.views[&d].1; self.zoom_by(d, k) }
                    ui.separator();
                }
                ui.label(egui::RichText::new(format!("{} elementos · {} diagramas", self.m.elements.len(), self.m.diagrams.len())).size(12.0));
                if let Some(j) = &self.job { ui.separator(); ui.label(egui::RichText::new(format!("En curso: {}", j.name)).size(12.0)); }
            });
        }));
    }

    fn dialogs(&mut self, ui: &mut Ui) {
        let Some(mut dlg) = self.dialog.take() else { return };
        let ctx = ui.ctx().clone();
        let p = pal(ui);
        let mut keep = true;
        let mut after: Option<Act> = None;
        let title = match &dlg { Dialog::Diagram { .. } => "Nuevo diagrama", Dialog::Element { .. } => "Nuevo elemento", Dialog::New { .. } => "Nuevo proyecto", Dialog::Delete(_) => "Eliminar del modelo", Dialog::Unsaved(..) => "Guardar los cambios", Dialog::Report { .. } => "Crear documento", Dialog::Task(_, true) => "Nueva tarea", Dialog::Task(..) => "Editar tarea", Dialog::About => "Acerca de Diagramer", Dialog::Keys => "Atajos de teclado", Dialog::Recover(_) => "Recuperar trabajo" };
        let m = egui::Modal::new(egui::Id::unique("dialog")).frame(egui::Frame::popup(ui.style()).inner_margin(20)).show(&ctx, |ui| {
            ui.set_width(match &dlg { Dialog::Diagram { .. } => 660.0, Dialog::New { .. } => 560.0, Dialog::Keys => 520.0, _ => 430.0 });
            ui.heading(title);
            ui.add_space(8.0);
            let enter = ui.input(|i| i.key_pressed(Key::Enter));
            let buttons = |ui: &mut Ui, ok: &str, en: bool| -> (bool, bool) {
                ui.add_space(12.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let a = ui.add_enabled(en, egui::Button::new(egui::RichText::new(ok).font(bold(13.0)).color(Color32::WHITE)).fill(pal(ui).primary).min_size(vec2(92.0, 29.0))).clicked();
                    let b = ui.add(egui::Button::new("Cancelar").min_size(vec2(84.0, 29.0))).clicked();
                    (a, b)
                }).inner
            };
            match &mut dlg {
                Dialog::Diagram { parent, kind, name } => {
                    ui.horizontal_top(|ui| {
                        egui::ScrollArea::vertical().max_height(400.0).auto_shrink([false, false]).max_width(320.0).show(ui, |ui| {
                            ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                                let mut g = "";
                                for (i, d) in kinds::DIAGRAMS.iter().enumerate().filter(|d| self.cfg.perspective == 0 || d.1.group == kinds::GROUPS[self.cfg.perspective - 1]) {
                                    if d.group != g { g = d.group; ui::panel_title(ui, g) }
                                    if ui.selectable_label(*kind == i, format!("   {}", d.label)).clicked() { *kind = i }
                                }
                            });
                        });
                        ui.add_space(14.0);
                        ui.vertical(|ui| {
                            let d = &kinds::DIAGRAMS[*kind];
                            ui.label(ui::strong(d.label));
                            ui.label(d.about);
                            ui.add_space(8.0);
                            for r in d.elements.chunks(7).take(2) { ui.horizontal(|ui| for e in r { let (q, x) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover()); ui::mini(ui.painter(), q.shrink(3.0), e, p.text); x.on_hover_text(kinds::label(e)); }); }
                            ui.add_space(12.0);
                            ui.label("Nombre");
                            let r = ui::field(ui, name, d.label);
                            if name.is_empty() && !r.has_focus() && ui.memory(|m| m.focused().is_none()) { r.request_focus() }
                            ui.add_space(6.0);
                            ui.label("Se guarda en");
                            let mut cur = *parent;
                            egui::ComboBox::from_id_salt("dg-parent").width(280.0).selected_text(self.m.path_of(cur)).show_ui(ui, |ui| for k in self.m.packages.keys() { ui.selectable_value(&mut cur, *k, self.m.path_of(*k)); });
                            *parent = cur;
                        });
                    });
                    let (ok, no) = buttons(ui, "Crear", true);
                    if ok || enter {
                        self.snap();
                        let d = &kinds::DIAGRAMS[*kind];
                        let id = self.m.add_diagram(d.key, if name.trim().is_empty() { d.label } else { name.trim() }, *parent);
                        self.open(Tab::Diagram(id));
                        self.cfg.toolbox = true;
                    }
                    keep = !(ok || no || enter);
                }
                Dialog::Element { parent, kind, name, filter } => {
                    ui.label("Nombre");
                    let r = ui::field(ui, name, "Nombre del elemento");
                    if name.is_empty() && ui.memory(|m| m.focused().is_none()) { r.request_focus() }
                    ui.add_space(4.0);
                    ui.label("Tipo");
                    ui::field(ui, filter, "Filtrar tipos");
                    egui::ScrollArea::vertical().max_height(220.0).auto_shrink([false, false]).show(ui, |ui| for k in kinds::KINDS {
                        if !filter.is_empty() && !k.label.to_lowercase().contains(&filter.to_lowercase()) { continue }
                        ui.horizontal(|ui| { let (q, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover()); ui::mini(ui.painter(), q, k.key, p.text); if ui.selectable_label(kind == k.key, k.label).clicked() { *kind = k.key.into() } });
                    });
                    ui.label(egui::RichText::new(format!("Se guarda en {}", self.m.path_of(*parent))).color(p.soft));
                    let (ok, no) = buttons(ui, "Crear", !name.trim().is_empty());
                    let go = ok || (enter && !name.trim().is_empty());
                    if go { self.snap(); let id = self.m.add_element(kind, name.trim(), *parent); self.focus_item = Some(Item::Element(id)); self.reveal = Some(id) }
                    keep = !(go || no);
                }
                Dialog::New { name, picks } => {
                    ui.label("Nombre del proyecto");
                    ui::field(ui, name, "");
                    ui.add_space(8.0);
                    ui.label("Elige con qué empezar. Cada opción crea su paquete y su primer diagrama.");
                    ui.add_space(4.0);
                    ui.columns(2, |c| for (i, t) in crate::views::TEMPLATES.iter().enumerate() { let u = &mut c[i % 2]; u.checkbox(&mut picks[i], t.0).on_hover_text(kinds::diagram(t.1).about); });
                    let (ok, no) = buttons(ui, "Crear proyecto", !name.trim().is_empty());
                    if ok { let m = crate::views::from_templates(name.trim(), picks); self.load(m, None); self.reveal = Some(self.m.root()); }
                    keep = !(ok || no);
                }
                Dialog::Delete(i) => {
                    let (n, extra) = match i { Item::Package(k) => (self.m.name_of(*k), "Se elimina también todo lo que contiene."), Item::Element(k) => (self.m.name_of(*k), "Se quita de todos los diagramas, junto con sus relaciones."), Item::Diagram(k) => (self.m.name_of(*k), "Los elementos que muestra se conservan en el modelo."), Item::Connector(_) => ("la relación".into(), "") };
                    ui.label(format!("¿Eliminar «{n}»?"));
                    ui.label(egui::RichText::new(extra).color(p.soft));
                    let (ok, no) = buttons(ui, "Eliminar", true);
                    if ok || enter { self.delete_item(*i) }
                    keep = !(ok || no || enter);
                }
                Dialog::Unsaved(next, quit) => {
                    ui.label(format!("«{}» tiene cambios sin guardar.", self.m.name));
                    ui.add_space(12.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut go = false;
                        if ui.add(egui::Button::new(egui::RichText::new("Guardar").font(bold(13.0)).color(Color32::WHITE)).fill(pal(ui).primary)).clicked() { go = self.save(false); keep = !go }
                        if ui.button("No guardar").clicked() { go = true }
                        if ui.button("Cancelar").clicked() { keep = false }
                        if go { keep = false; self.dirty = false; if *quit { self.quit = true; ctx.send_viewport_cmd(egui::ViewportCommand::Close) } else { after = Some((**next).clone()) } }
                    });
                }
                Dialog::Report { root, format, diagrams, details, glossary, management } => {
                    ui.label("Formato");
                    ui.horizontal(|ui| for (i, t) in ["PDF", "Word (DOCX)", "Página web", "Texto enriquecido (RTF)"].iter().enumerate() { ui.selectable_value(format, i, *t); });
                    ui.add_space(6.0);
                    ui.label("Contenido");
                    let mut cur = *root;
                    egui::ComboBox::from_id_salt("rep-root").width(380.0).selected_text(self.m.path_of(cur)).show_ui(ui, |ui| for k in self.m.packages.keys() { ui.selectable_value(&mut cur, *k, self.m.path_of(*k)); });
                    *root = cur;
                    ui.add_space(4.0);
                    ui.checkbox(diagrams, "Diagramas");
                    ui.checkbox(details, "Detalle de cada elemento");
                    ui.checkbox(glossary, "Glosario");
                    ui.checkbox(management, "Tareas del proyecto");
                    let (ok, no) = buttons(ui, "Crear", true);
                    if ok {
                        let o = report::Options { diagrams: *diagrams, details: *details, glossary: *glossary, management: *management };
                        let n = self.m.name.clone();
                        let (ext, data) = match *format { 0 => ("pdf", crate::publish::pdf(&self.m, &crate::publish::blocks(&ctx, &self.m, *root, &o))), 1 => ("docx", crate::publish::docx(&self.m, &crate::publish::blocks(&ctx, &self.m, *root, &o))), 2 => ("html", report::html(&ctx, &self.m, *root, &o).into_bytes()), _ => ("rtf", report::rtf(&ctx, &self.m, *root, &o).into_bytes()) };
                        self.export("Guardar documento", &n, ext, data);
                    }
                    keep = !(ok || no);
                }
                Dialog::Task(t, new) => {
                    crate::views::task_form(ui, &self.m, t);
                    if !*new && ui.button("Eliminar tarea").clicked() { self.snap(); let id = t.id; self.m.tasks.retain(|x| x.id != id); keep = false; return }
                    let (ok, no) = buttons(ui, "Guardar", !t.title.trim().is_empty());
                    if ok { self.snap(); if *new { t.id = self.m.fresh(); self.m.tasks.push(t.clone()) } else if let Some(x) = self.m.tasks.iter_mut().find(|x| x.id == t.id) { *x = t.clone() } }
                    keep = !(ok || no);
                }
                Dialog::About => {
                    ui.vertical_centered(|ui| {
                        ui.add(egui::Image::new((self.web(), Vec2::splat(230.0))));
                        ui.label(egui::RichText::new(concat!("Diagramer ", env!("CARGO_PKG_VERSION"))).font(bold(20.0)));
                        ui.label("Modelado visual libre: UML, BPMN, SysML, ArchiMate, requisitos, bases de datos y código.");
                        ui.label("Sin costo, sin registro y sin conexión. El código de la aplicación es libre (MIT).");
                        ui.label(egui::RichText::new("Iconos: Font Awesome Pro, con su propia licencia.").size(11.5).color(p.soft));
                        ui.add_space(8.0);
                        if ui.add(egui::Button::new("Cerrar").min_size(vec2(90.0, 29.0))).clicked() { keep = false }
                    });
                }
                Dialog::Keys => {
                    egui::Grid::new("keys").num_columns(4).spacing([18.0, 7.0]).show(ui, |ui| {
                        for (i, (k, t)) in [("Ctrl+N / O / S", "Nuevo, abrir, guardar"), ("Ctrl+Z / Y", "Deshacer, rehacer"), ("Ctrl+C / X / V", "Copiar, cortar, pegar"), ("Ctrl+D", "Duplicar"), ("Ctrl+F", "Buscar"), ("Ctrl+A", "Seleccionar todo"), ("F2 o doble clic", "Cambiar nombre"), ("F9", "Atributos"), ("F11", "Generar código"), ("F7", "Revisar modelo"), ("F5 / F6", "Simular, paso"), ("Supr", "Quitar del diagrama"), ("Ctrl+Supr", "Eliminar del modelo"), ("Flechas", "Mover lo elegido"), ("Rueda", "Desplazar"), ("Ctrl+rueda", "Ampliar"), ("Espacio+arrastrar", "Mover el lienzo"), ("Ctrl+0", "Ver todo")].iter().enumerate() {
                            ui.label(ui::strong(*k)); ui.label(*t); if i % 2 == 1 { ui.end_row() }
                        }
                    });
                    ui.add_space(8.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| if ui.button("Cerrar").clicked() { keep = false });
                }
                Dialog::Recover(f) => {
                    ui.label("La última vez la aplicación se cerró sin guardar. ¿Quieres recuperar ese trabajo?");
                    let (ok, no) = buttons(ui, "Recuperar", true);
                    if ok { match xmi::read_text(f).and_then(|s| Model::from_json(&s)) { Ok(m) => { self.load(m, None); self.dirty = true } Err(e) => self.toast(e) } }
                    if ok || no { let _ = std::fs::remove_file(&*f); keep = false }
                }
            }
        });
        // Clic fuera o Esc cierran, menos cuando se perdería una decisión sobre el trabajo.
        if m.should_close() && !matches!(dlg, Dialog::Recover(_)) { keep = false }
        if keep && self.dialog.is_none() { self.dialog = Some(dlg) }
        if let Some(a) = after { self.run(&ctx, a) }
    }

    fn find_box(&mut self, ui: &mut Ui) {
        let Some((mut q, first)) = self.find.take() else { return };
        let p = pal(ui);
        let mut keep = true;
        let mut go = None;
        let mut order = None;
        let m = egui::Modal::new(egui::Id::unique("find")).frame(egui::Frame::popup(ui.style()).inner_margin(14)).show(ui.ctx(), |ui| {
            ui.set_width(520.0);
            let r = ui.add(egui::TextEdit::singleline(&mut q).hint_text("Busca una orden, un elemento, una nota, un atributo…").desired_width(f32::INFINITY).font(egui::FontId::proportional(15.0)));
            if first { r.request_focus() }
            let s = q.trim().to_lowercase();
            if s.is_empty() { return }
            let mut v: Vec<(u8, Item, String, String)> = vec![];
            for d in self.m.diagrams.values() { if d.name.to_lowercase().contains(&s) { v.push((1, Item::Diagram(d.id), d.name.clone(), format!("Diagrama de {}", kinds::diagram(&d.kind).label.to_lowercase()))) } }
            for k in self.m.packages.values() { if k.name.to_lowercase().contains(&s) { v.push((1, Item::Package(k.id), k.name.clone(), "Paquete".into())) } }
            for e in self.m.elements.values() {
                let l = kinds::label(&e.kind);
                if e.name.to_lowercase().contains(&s) { v.push((if e.name.to_lowercase() == s { 0 } else { 1 }, Item::Element(e.id), e.name.clone(), l.into())) }
                else if let Some(a) = e.attrs.iter().map(|a| &a.name).chain(e.ops.iter().map(|o| &o.name)).find(|n| n.to_lowercase().contains(&s)) { v.push((2, Item::Element(e.id), format!("{}.{a}", e.name), l.into())) }
                else if e.notes.to_lowercase().contains(&s) { v.push((3, Item::Element(e.id), self.m.name_of(e.id), format!("{l}, en sus notas"))) }
            }
            v.sort_by_key(|x| x.0);
            let cmds = self.find_commands(&s);
            if !cmds.is_empty() {
                ui::panel_title(ui, "Órdenes");
                for (icon, l, w, a) in &cmds {
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, *l));
                    if resp.hovered() || resp.has_focus() { ui.painter().rect_filled(r, 4, p.hover); }
                    ui::icon(ui.painter(), r.left_center() + vec2(15.0, 0.0), icon, 13.0, p.accent);
                    ui.painter().text(r.left_center() + vec2(30.0, 0.0), Align2::LEFT_CENTER, l, egui::FontId::proportional(13.0), p.text);
                    ui.painter().text(r.right_center() - vec2(8.0, 0.0), Align2::RIGHT_CENTER, w, egui::FontId::proportional(11.5), p.soft);
                    if resp.clicked() { order = Some(a.clone()) }
                }
            }
            ui::panel_title(ui, "En el modelo");
            ui.label(egui::RichText::new(if v.is_empty() { "Sin resultados".into() } else { format!("{} resultados", v.len()) }).color(p.soft));
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| for (_, i, n, t) in v.iter().take(200) {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 27.0), Sense::click());
                if resp.hovered() { ui.painter().rect_filled(r, 4, p.hover); }
                ui.painter().with_clip_rect(r).text(r.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, n, egui::FontId::proportional(13.0), p.text);
                ui.painter().text(r.right_center() - vec2(8.0, 0.0), Align2::RIGHT_CENTER, t, egui::FontId::proportional(11.5), p.soft);
                if resp.clicked() { go = Some(*i) }
            });
            if ui.input(|i| i.key_pressed(Key::Enter)) { if let Some(x) = v.first() { go = Some(x.1) } else { order = cmds.first().map(|c| c.3.clone()) } }
        });
        if m.should_close() { keep = false }
        if let Some(a) = order { self.run(&ui.ctx().clone(), a) } else if let Some(i) = go { self.goto(i) } else if keep { self.find = Some((q, false)) }
    }
    /// Muestra algo del modelo: abre su diagrama y lo señala en el explorador.
    pub fn goto(&mut self, i: Item) {
        match i {
            Item::Diagram(d) => self.open(Tab::Diagram(d)),
            Item::Package(p) => { self.focus_item = Some(i); self.reveal = Some(p) }
            Item::Element(e) => {
                let cur = self.current().filter(|d| self.m.diagrams[d].nodes.iter().any(|n| n.el == e));
                if let Some(d) = cur.or_else(|| self.m.diagrams.values().find(|d| d.nodes.iter().any(|n| n.el == e)).map(|d| d.id)) { self.open(Tab::Diagram(d)); self.center_on(d, e) }
                self.select_one(e);
                self.reveal = Some(e);
            }
            Item::Connector(c) => {
                if let Some(d) = self.m.diagrams.values().find(|d| d.links.iter().any(|l| l.conn == c)).map(|d| d.id) { self.open(Tab::Diagram(d)) }
                self.sel_conn = Some(c);
                self.focus_item = Some(i);
            }
        }
    }
    fn center_on(&mut self, d: Id, e: Id) {
        if let (Some(v), Some(r), Some(n)) = (self.views.get_mut(&d), self.cv.rect, self.m.diagrams[&d].nodes.iter().find(|n| n.el == e)) { v.0 = r.size() / 2.0 - shapes::node_rect(n).center().to_vec2() * v.1 }
    }
}
pub fn clean_name(s: &str) -> String {
    let t: String = s.chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { '-' } else { c }).collect();
    let t = t.trim().trim_end_matches('.').to_string();
    if t.is_empty() { "Proyecto".into() } else { t }
}

impl App {
    /// Un cuadro completo de la ventana.
    pub fn frame(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.time = ctx.input(|i| i.time);
        if let Some((p, n)) = &mut self.shot {
            *n += 1;
            ctx.request_repaint();
            if *n == 120 {
                let p = p.clone();
                let c2 = ctx.clone();
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                    let px: Vec<u8> = img.pixels().iter().flat_map(|c| [c.r(), c.g(), c.b(), 255]).collect();
                    if let Some(d) = p.parent().filter(|d| !d.as_os_str().is_empty()) { let _ = std::fs::create_dir_all(d); }
                    let ok = image::save_buffer_with_format(&p, &px, img.width() as u32, img.height() as u32, image::ExtendedColorType::Rgba8, image::ImageFormat::Png);
                    if let Err(e) = ok { eprintln!("No se pudo guardar la captura: {e}"); std::process::exit(2) }
                    c2.send_viewport_cmd(egui::ViewportCommand::Close);
                    c2.request_repaint();
                })));
            }
            // Si la captura no llega, no se queda abierta para siempre.
            if *n > 2000 && *n < 90_000 { std::process::exit(3) }
        }
        if ctx.input(|i| i.viewport().close_requested()) && self.dirty && !self.quit && self.shot.is_none() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.dialog = Some(Dialog::Unsaved(Box::new(Act::Fit), true));
        }
        if self.shot.is_none() && self.dirty && self.time - self.saved_at > 45.0 {
            self.saved_at = self.time;
            if let Some(h) = home() { let _ = std::fs::create_dir_all(&h); let _ = std::fs::write(h.join("recuperado.dgm"), self.m.to_json()); }
        }
        if self.sim.running && self.sim.auto {
            if self.time >= self.sim.next_at { self.sim.step(&self.m, true); self.sim.next_at = self.time + 1.1 / self.sim.speed.max(0.1) as f64 }
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }
        // Cada segundo se revisa si otra persona o el asistente cambió el archivo; nunca a mitad de un arrastre.
        if self.shot.is_none() && self.path.is_some() {
            if self.time - self.looked > 1.0 && !ctx.input(|i| i.pointer.any_down()) { self.looked = self.time; self.sync() }
            ctx.request_repaint_after(std::time::Duration::from_millis(1100));
        }
        self.poll(&ctx);
        self.shortcuts(&ctx);
        self.title_bar(ui);
        self.ribbon_ui(ui);
        self.status(ui);
        let p = pal(ui);
        let side = egui::Frame::new().fill(p.panel).inner_margin(egui::Margin { left: 8, right: 8, top: 0, bottom: 5 });
        if self.cfg.toolbox { egui::Panel::left("toolbox").default_size(206.0).size_range(150.0..=380.0).resizable(true).frame(side).show(ui, |ui| self.toolbox(ui)); }
        if self.cfg.browser || self.cfg.props {
            egui::Panel::right("side").default_size(336.0).size_range(230.0..=560.0).resizable(true).frame(side).show(ui, |ui| {
                if self.cfg.browser && self.cfg.props {
                    let h = ui.available_height();
                    egui::Panel::bottom("props").default_size(h * 0.55).size_range(120.0..=(h - 110.0).max(130.0)).resizable(true).frame(egui::Frame::new()).show(ui, |ui| { ui.set_clip_rect(ui.clip_rect().expand2(vec2(8.0, 0.0))); self.props(ui) });
                }
                if self.cfg.browser { self.browser(ui) } else { self.props(ui) }
            });
        }
        if self.cfg.output { egui::Panel::bottom("output").default_size(142.0).size_range(70.0..=460.0).resizable(true).frame(side).show(ui, |ui| self.output(ui)); }
        self.tab_strip(ui);
        self.path_bar(ui);
        let t = self.tabs.get(self.tab).copied().unwrap_or(Tab::Start);
        let frame = egui::Frame::new().fill(p.card).inner_margin(if matches!(t, Tab::Diagram(_)) { 0 } else { 14 });
        egui::CentralPanel::no_frame().frame(frame).show(ui, |ui| match t {
            Tab::Diagram(d) if self.m.diagrams.contains_key(&d) => self.canvas(ui, d),
            Tab::Diagram(_) => {}
            t => self.view(ui, t),
        });
        self.dialogs(ui);
        self.find_box(ui);
        self.guard();
        if let Some((t, until)) = &self.toast {
            if self.time < *until {
                egui::Area::new(egui::Id::unique("toast")).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -46.0)).order(egui::Order::Tooltip).interactable(false).show(&ctx, |ui| {
                    egui::Frame::new().fill(Color32::from_rgb(38, 38, 42)).corner_radius(7).inner_margin(egui::Margin::symmetric(16, 9)).show(ui, |ui| ui.label(egui::RichText::new(t).color(Color32::from_rgb(250, 246, 238))));
                });
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            } else { self.toast = None }
        }
        let title = format!("{}{} - Diagramer", if self.dirty { "• " } else { "" }, self.m.name);
        if ctx.input(|i| i.viewport().title.as_deref() != Some(title.as_str())) { ctx.send_viewport_cmd(egui::ViewportCommand::Title(title)) }
    }
}
impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _f: &mut eframe::Frame) { self.frame(ui) }
    fn on_exit(&mut self) {
        self.save_config();
        self.drop_recovery();
    }
}
