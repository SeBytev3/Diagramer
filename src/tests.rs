use crate::model::*;
use crate::{calc, codegen, db, eaproj, kinds, layout, mcp, publish, report, sample, schema, script, sim::Sim, team, transform, xmi};

#[test]
fn project_round_trip() {
    let (m, _) = sample::build();
    let b = Model::from_json(&m.to_json()).unwrap();
    assert!(Model::diff(&m, &b).is_empty());
    assert_eq!(m.to_json(), b.to_json());
    assert!(Model::from_json("{no").is_err());
}
#[test]
fn xmi_round_trip() {
    let (m, _) = sample::build();
    let mut n = Model::new("x");
    let r = n.root();
    let (_, els) = xmi::import(&mut n, &xmi::export(&m), r).unwrap();
    assert_eq!(els.len(), m.elements.len());
    let ped = n.elements.values().find(|e| e.name == "Pedido" && e.kind == "Class").unwrap();
    assert_eq!(ped.attrs.len(), 3);
    assert_eq!(ped.attrs[0].ty, "Integer");
    assert_eq!(ped.ops[0].params.len(), 2);
    let c = n.connectors.values().find(|c| c.kind == "Composition").unwrap();
    assert_eq!((n.name_of(c.src).as_str(), n.name_of(c.dst).as_str()), ("LineaPedido", "Pedido"));
    assert_eq!((c.src_mult.as_str(), c.dst_mult.as_str()), ("1..*", "1"));
    for k in ["Generalization", "Realization", "Include", "Extend", "Usage"] {
        assert_eq!(n.connectors.values().filter(|c| c.kind == k).count(), m.connectors.values().filter(|c| c.kind == k).count(), "{k}");
    }
    assert!(n.elements.values().any(|e| e.kind == "Table"));
}
#[test]
fn code_and_back() {
    let (m, _) = sample::build();
    let ids: Vec<&Element> = ["Pedido", "Persona", "Pagable", "PagoTarjeta", "EstadoPedido", "Cliente"].iter().map(|n| m.elements.values().find(|e| e.name == *n && codegen::is_code(e)).unwrap()).collect();
    for (lang, ext) in codegen::LANGS { for e in &ids { let s = codegen::generate(&m, e, lang); assert!(s.contains(&codegen::ident(&e.name)), "{lang} {ext}"); } }
    for lang in ["Java", "C#", "Python", "TypeScript"] {
        let files: Vec<(String, String)> = ids.iter().map(|e| (format!("{}.{}", e.name, codegen::ext(lang)), codegen::generate(&m, e, lang))).collect();
        let mut n = Model::new("x");
        let r = n.root();
        let got = codegen::import_code(&mut n, &files, r);
        assert_eq!(got.len(), 6, "{lang}");
        let f = |s: &str| n.elements.values().find(|e| e.name == s).unwrap();
        assert!(f("Pedido").attrs.len() >= 3, "{lang} {:?}", f("Pedido").attrs);
        assert!(f("Pedido").ops.iter().any(|o| o.name.to_lowercase() == "agregar" && o.params.len() == 2), "{lang} {:?}", f("Pedido").ops);
        assert_eq!(f("EstadoPedido").attrs.len(), 4, "{lang}");
        assert_eq!(f("EstadoPedido").kind, "Enumeration");
        assert!(n.connectors.values().any(|c| c.kind == "Generalization" && c.src == f("Cliente").id && c.dst == f("Persona").id), "{lang}");
    }
}
#[test]
fn sql_and_back() {
    let (m, _) = sample::build();
    let ids: Vec<Id> = m.elements.values().filter(|e| e.kind == "Table").map(|e| e.id).collect();
    for db in codegen::DBS {
        let sql = codegen::ddl(&m, &ids, db);
        let mut n = Model::new("x");
        let r = n.root();
        assert_eq!(codegen::import_ddl(&mut n, &sql, r).len(), 4, "{db}");
        assert_eq!(n.connectors.len(), 3, "{db}\n{sql}");
        for e in n.elements.values() { assert_eq!(e.attrs.len(), 4, "{db}"); assert_eq!(e.attrs.iter().filter(|a| a.pk).count(), 1, "{db}"); }
    }
    // El SQL generado se ejecuta de verdad en SQLite.
    let c = rusqlite::Connection::open_in_memory().unwrap();
    c.execute_batch(&codegen::ddl(&m, &ids, "SQLite")).unwrap();
    let mut m = m;
    let r = m.root();
    let cls: Vec<Id> = m.elements.values().filter(|e| e.kind == "Class").map(|e| e.id).collect();
    let t = codegen::classes_to_tables(&mut m, &cls, r);
    assert_eq!(t.len(), cls.len());
    rusqlite::Connection::open_in_memory().unwrap().execute_batch(&codegen::ddl(&m, &t, "SQLite")).unwrap();
}
#[test]
fn simulation() {
    let (m, _) = sample::build();
    for k in ["State", "Activity", "Bpmn", "Sequence"] {
        let d = m.diagrams.values().find(|d| d.kind == k).unwrap().id;
        let mut s = Sim::default();
        s.start(&m, d).unwrap();
        for _ in 0..60 { s.step(&m, true) }
        assert!(!s.running, "{k} no termina: {:?}", s.log);
        assert!(s.log.last().unwrap().contains("Fin"), "{k} {:?}", s.log);
    }
}
#[test]
fn layouts_do_not_overlap() {
    let (mut m, _) = sample::build();
    let ds: Vec<Id> = m.diagrams.values().filter(|d| !matches!(d.kind.as_str(), "Sequence" | "Bpmn" | "UseCase")).map(|d| d.id).collect();
    for d in ds { for s in [layout::Style::Layers, layout::Style::LayersH, layout::Style::Grid, layout::Style::Circle] {
        layout::arrange(&mut m, d, s);
        let r: Vec<_> = m.diagrams[&d].nodes.iter().map(crate::shapes::node_rect).collect();
        for i in 0..r.len() { for j in 0..i { assert!(!r[i].shrink(1.0).intersects(r[j].shrink(1.0)), "{}", m.diagrams[&d].name) } }
    } }
}
#[test]
fn csv_lists() {
    let (m, _) = sample::build();
    let mut n = Model::new("x");
    let r = n.root();
    let v = report::import_csv(&mut n, &report::csv(&m), r).unwrap();
    assert_eq!(v.len(), m.elements.values().filter(|e| !e.name.is_empty()).count());
    assert!(report::import_csv(&mut n, "a,b\n1,2", r).is_err());
}
#[test]
fn delete_keeps_model_sound() {
    let (mut m, _) = sample::build();
    let p = m.packages.values().find(|p| p.name == "Dominio").unwrap().id;
    m.delete(Item::Package(p));
    assert!(m.connectors.values().all(|c| m.elements.contains_key(&c.src) && m.elements.contains_key(&c.dst)));
    assert!(m.diagrams.values().all(|d| d.nodes.iter().all(|n| m.elements.contains_key(&n.el))));
    let r = m.root();
    let a = m.packages.values().find(|p| p.parent == r).unwrap().id;
    let b = m.add_package("hijo", a);
    assert!(!m.move_into(Item::Package(a), b));
}

const SCHEMA: &[&str] = &[
    "CREATE TABLE t_package (Package_ID INTEGER, Name VARCHAR(255), Parent_ID INTEGER, Notes MEMO)",
    "CREATE TABLE t_object (Object_ID INTEGER, Object_Type VARCHAR(255), Name VARCHAR(255), Author VARCHAR(255), Version VARCHAR(50), [Note] MEMO, Package_ID INTEGER, Stereotype VARCHAR(255), NType INTEGER, Status VARCHAR(50), Abstract VARCHAR(1), GenType VARCHAR(50), Phase VARCHAR(50), ParentID INTEGER, Backcolor INTEGER)",
    "CREATE TABLE t_attribute (ID INTEGER, Object_ID INTEGER, Name VARCHAR(255), Scope VARCHAR(50), Pos INTEGER, [Type] VARCHAR(255), [Default] MEMO, IsStatic INTEGER, IsOrdered INTEGER, AllowDuplicates INTEGER, Length INTEGER, [Precision] INTEGER, Scale INTEGER)",
    "CREATE TABLE t_operation (OperationID INTEGER, Object_ID INTEGER, Name VARCHAR(255), Scope VARCHAR(50), [Type] VARCHAR(255), Pos INTEGER, IsStatic VARCHAR(1))",
    "CREATE TABLE t_operationparams (OperationID INTEGER, Name VARCHAR(255), [Type] VARCHAR(255), Pos INTEGER)",
    "CREATE TABLE t_connector (Connector_ID INTEGER, Name VARCHAR(255), Direction VARCHAR(50), Connector_Type VARCHAR(50), SubType VARCHAR(50), SourceCard VARCHAR(50), DestCard VARCHAR(50), DestIsAggregate INTEGER, SourceIsAggregate INTEGER, Start_Object_ID INTEGER, End_Object_ID INTEGER, PtStartY INTEGER, DiagramID INTEGER, PDATA1 VARCHAR(50), PDATA2 MEMO, PDATA4 VARCHAR(50))",
    "CREATE TABLE t_diagram (Diagram_ID INTEGER, Package_ID INTEGER, ParentID INTEGER, Diagram_Type VARCHAR(50), Name VARCHAR(255), StyleEx MEMO)",
    "CREATE TABLE t_diagramobjects (Diagram_ID INTEGER, Object_ID INTEGER, RectTop INTEGER, RectLeft INTEGER, RectRight INTEGER, RectBottom INTEGER, [Sequence] INTEGER)",
    "CREATE TABLE t_diagramlinks (DiagramID INTEGER, ConnectorID INTEGER, Path MEMO, Style VARCHAR(255), Hidden INTEGER)",
    "INSERT INTO t_package VALUES (1, 'Model', 0, '')", "INSERT INTO t_package VALUES (2, 'Dominio', 1, 'Nota <b>fuerte</b>')",
    "INSERT INTO t_object VALUES (10, 'Class', 'Niño', 'Ana', '2.0', 'a &lt; b', 2, '', 0, 'Approved', '1', 'C#', '1.0', 0, 255)",
    "INSERT INTO t_object VALUES (11, 'Class', 'Parte', '', '1.0', '', 2, '', 0, 'Proposed', '0', 'Java', '1.0', 0, -1)",
    "INSERT INTO t_object VALUES (12, 'Class', 'cliente', '', '1.0', '', 2, 'table', 0, 'Proposed', '0', '', '1.0', 0, -1)",
    "INSERT INTO t_object VALUES (13, 'StateNode', '', '', '1.0', '', 2, '', 100, 'Proposed', '0', '', '1.0', 0, -1)",
    "INSERT INTO t_attribute VALUES (1, 10, 'edad', 'Private', 0, 'int', '3', 0, 0, 0, 0, 0, 0)", "INSERT INTO t_attribute VALUES (2, 12, 'nombre', 'Public', 1, 'varchar', '', 0, 0, 1, 50, 0, 0)", "INSERT INTO t_attribute VALUES (3, 12, 'id', 'Public', 0, 'integer', '', 0, 1, 1, 0, 0, 0)",
    "INSERT INTO t_operation VALUES (5, 10, 'crecer', 'Public', 'void', 0, '0')", "INSERT INTO t_operationparams VALUES (5, 'n', 'int', 0)",
    "INSERT INTO t_connector VALUES (7, 'tiene', 'Unspecified', 'Aggregation', 'Strong', '1', '0..*', 0, 2, 10, 11, 0, 0, '', '', '')",
    "INSERT INTO t_diagram VALUES (3, 2, 0, 'Logical', 'Vista', '')",
    "INSERT INTO t_diagramobjects VALUES (3, 10, -100, 50, 200, -180, 1)", "INSERT INTO t_diagramobjects VALUES (3, 11, -300, 50, 200, -380, 2)",
    "INSERT INTO t_diagramlinks VALUES (3, 7, '250:-200;250:-300;', 'Mode=3;TREE=OS;', 0)",
];
fn check_import(m: &Model) {
    let f = |s: &str| m.elements.values().find(|e| e.name == s).unwrap_or_else(|| panic!("falta {s}"));
    let n = f("Niño");
    assert!(n.is_abstract && n.language == "C#" && n.status == "Aprobado" && n.fill == Some([255, 0, 0]) && n.notes == "a < b");
    assert_eq!((n.attrs[0].name.as_str(), n.attrs[0].vis, n.attrs[0].default.as_str()), ("edad", Vis::Private, "3"));
    assert_eq!(n.ops[0].signature(), "crecer(n: int)");
    let t = f("cliente");
    assert_eq!(t.kind, "Table");
    assert!(t.attrs[0].pk && t.attrs[0].name == "id" && t.attrs[1].ty == "varchar(50)" && t.attrs[1].not_null);
    let c = m.connectors.values().next().unwrap();
    assert_eq!((c.kind.as_str(), m.name_of(c.src).as_str(), m.name_of(c.dst).as_str(), c.src_mult.as_str()), ("Composition", "Parte", "Niño", "0..*"));
    let d = m.diagrams.values().next().unwrap();
    let r = d.nodes.iter().find(|x| x.el == n.id).unwrap();
    assert_eq!((r.x, r.y, r.w, r.h), (50.0, 100.0, 150.0, 80.0));
    assert_eq!((d.links[0].bends.clone(), d.links[0].route), (vec![(250.0, 200.0), (250.0, 300.0)], Route::Ortho));
    assert!(m.elements.values().any(|e| e.kind == "Initial"));
    assert_eq!(m.packages.values().find(|p| p.name == "Dominio").unwrap().notes, "Nota fuerte");
}
#[test]
fn opens_qea() {
    let p = std::env::temp_dir().join(format!("dgm-prueba-{}.qea", std::process::id()));
    let _ = std::fs::remove_file(&p);
    let c = rusqlite::Connection::open(&p).unwrap();
    for s in SCHEMA { c.execute_batch(s).unwrap() }
    drop(c);
    let before = std::fs::read(&p).unwrap();
    let m = eaproj::open(&p);
    assert_eq!(before, std::fs::read(&p).unwrap());
    let _ = std::fs::remove_file(&p);
    check_import(&m.unwrap());
}
#[cfg(windows)]
#[test]
fn opens_eap() {
    let d = std::env::temp_dir();
    let (p, s, q) = (d.join(format!("dgm-prueba-{}.eap", std::process::id())), d.join(format!("dgm-prueba-{}.ps1", std::process::id())), d.join(format!("dgm-prueba-{}.txt", std::process::id())));
    let _ = std::fs::remove_file(&p);
    std::fs::write(&q, SCHEMA.join("\n")).unwrap();
    std::fs::write(&s, "$ErrorActionPreference='Stop'\n$cs='Provider=Microsoft.Jet.OLEDB.4.0;Data Source='+$env:P\n(New-Object -ComObject ADOX.Catalog).Create($cs) | Out-Null\n$c=New-Object System.Data.OleDb.OleDbConnection $cs\n$c.Open()\nforeach($l in [IO.File]::ReadAllLines($env:Q)){$k=$c.CreateCommand();$k.CommandText=$l;[void]$k.ExecuteNonQuery()}\n$c.Close()").unwrap();
    let o = std::process::Command::new("C:\\Windows\\SysWOW64\\WindowsPowerShell\\v1.0\\powershell.exe").args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(&s).env("P", &p).env("Q", &q).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let m = eaproj::open(&p);
    for f in [&p, &s, &q] { let _ = std::fs::remove_file(f); }
    check_import(&m.unwrap());
}
#[test]
fn rejects_other_files() {
    let p = std::env::temp_dir().join(format!("dgm-malo-{}.qea", std::process::id()));
    std::fs::write(&p, "hola").unwrap();
    let r = eaproj::open(&p);
    let _ = std::fs::remove_file(&p);
    assert!(r.is_err());
}

// ---- Uso real con ratón y teclado, sin abrir ninguna ventana ----
use crate::app::{Act, App, Tab};
use egui::{pos2, vec2, Event, Key, Modifiers, PointerButton, Pos2, Rect};

struct Ui { ctx: egui::Context, app: App, t: f64, mods: Modifiers, w: f32 }
impl Ui {
    fn new() -> Ui {
        let ctx = egui::Context::default();
        let app = App::new(&ctx, Some("no-se-usa.png".into()), None, None);
        let mut u = Ui { ctx, app, t: 0.0, mods: Modifiers::NONE, w: 1440.0 };
        u.app.testing_off_shot();
        for _ in 0..4 { u.go(vec![]) }
        u
    }
    fn go(&mut self, events: Vec<Event>) {
        self.t += 0.05;
        let i = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(self.w, 880.0))), time: Some(self.t), events, focused: true, ..Default::default() };
        let app = &mut self.app;
        let mut o = self.ctx.clone().run_ui(i, |ui| app.frame(ui));
        o.textures_delta.clear();
    }
    fn btn(&mut self, p: Pos2, down: bool, b: PointerButton) { let m = self.mods; self.go(vec![Event::PointerMoved(p), Event::PointerButton { pos: p, button: b, pressed: down, modifiers: m }]) }
    fn click(&mut self, p: Pos2) { self.go(vec![Event::PointerMoved(p)]); self.btn(p, true, PointerButton::Primary); self.btn(p, false, PointerButton::Primary); self.t += 0.6; self.go(vec![]) }
    fn drag(&mut self, a: Pos2, b: Pos2) {
        self.go(vec![Event::PointerMoved(a)]);
        self.btn(a, true, PointerButton::Primary);
        for i in 1..=6 { self.go(vec![Event::PointerMoved(a + (b - a) * (i as f32 / 6.0))]) }
        self.btn(b, false, PointerButton::Primary);
        self.t += 0.6;
        self.go(vec![]);
    }
    fn key(&mut self, k: Key, m: Modifiers) {
        self.mods = m;
        for pressed in [true, false] { self.go(vec![Event::ModifiersChanged(m), Event::Key { key: k, physical_key: None, pressed, repeat: false, modifiers: m }]) }
        self.mods = Modifiers::NONE;
        self.go(vec![Event::ModifiersChanged(Modifiers::NONE)]);
    }
    /// Centro de un control por su nombre, tal como quedó dibujado.
    fn find(&self, n: &str) -> Pos2 { self.ctx.data(|d| d.get_temp::<Rect>(egui::Id::unique(("marca", n.to_string())))).unwrap_or_else(|| panic!("no se ve {n}")).center() }
    fn text(&mut self, s: &str) { self.go(vec![Event::Text(s.into())]) }
    fn el(&self, n: &str) -> Id { self.app.m.elements.values().find(|e| e.name == n && e.kind == "Class").unwrap().id }
    fn at(&self, id: Id) -> Pos2 {
        let d = self.app.current().unwrap();
        let (pan, z) = self.app.views[&d];
        let n = self.app.m.diagrams[&d].nodes.iter().find(|n| n.el == id).unwrap();
        self.app.cv.rect.unwrap().min + pan + vec2(n.x + n.w / 2.0, n.y + 14.0) * z
    }
}
#[test]
fn mouse_select_move_undo() {
    let mut u = Ui::new();
    let p = u.el("Persona");
    let d = u.app.current().unwrap();
    let pos = |u: &Ui| { let n = u.app.m.diagrams[&d].nodes.iter().find(|n| n.el == p).unwrap(); (n.x, n.y) };
    let a = u.at(p);
    u.click(a);
    assert_eq!(u.app.sel, vec![p]);
    let old = pos(&u);
    u.drag(a, a + vec2(45.0, 31.0));
    assert_ne!(old, pos(&u));
    u.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(old, pos(&u));
    u.key(Key::Y, Modifiers::COMMAND);
    assert_ne!(old, pos(&u));
    let b = pos(&u);
    for _ in 0..3 { u.key(Key::ArrowRight, Modifiers::NONE) }
    assert_eq!((b.0 + 30.0, b.1), pos(&u));
    u.key(Key::A, Modifiers::COMMAND);
    assert!(u.app.sel.len() > 5);
}
#[test]
fn mouse_place_rename_connect_delete() {
    let mut u = Ui::new();
    let n = u.app.m.elements.len();
    let p = u.find("Clase");
    u.click(p);
    let r = u.app.cv.rect.unwrap();
    let spot = pos2(r.left() + 330.0, r.bottom() - 60.0);
    u.click(spot);
    assert_eq!(u.app.m.elements.len(), n + 1);
    u.text("Factura");
    u.key(Key::Enter, Modifiers::NONE);
    let f = u.el("Factura");
    let p = u.find("Generalización");
    u.click(p);
    let (a, b) = (u.at(f), u.at(u.el("Persona")));
    let c = u.app.m.connectors.len();
    u.drag(a, b);
    assert_eq!(u.app.m.connectors.len(), c + 1);
    let k = u.app.m.connectors.values().last().unwrap();
    assert_eq!((k.kind.as_str(), k.src, k.dst), ("Generalization", f, u.el("Persona")));
    let a = u.at(f);
    u.click(a);
    u.key(Key::Delete, Modifiers::NONE);
    assert!(u.app.m.elements.contains_key(&f), "Supr solo quita del diagrama");
    assert!(!u.app.m.diagrams[&u.app.current().unwrap()].nodes.iter().any(|x| x.el == f));
    u.key(Key::Z, Modifiers::COMMAND);
    let a = u.at(f);
    u.click(a);
    u.key(Key::Delete, Modifiers::COMMAND);
    assert!(!u.app.m.elements.contains_key(&f));
}
#[test]
fn mouse_drag_from_toolbox_and_quick_link() {
    let mut u = Ui::new();
    let n = u.app.m.elements.len();
    let r = u.app.cv.rect.unwrap();
    let p = u.find("Clase");
    u.drag(p, pos2(r.left() + 330.0, r.bottom() - 60.0));
    assert_eq!(u.app.m.elements.len(), n + 1);
    u.key(Key::Enter, Modifiers::NONE);
    // La flecha junto al elemento elegido crea una relación al arrastrarla.
    let p = u.el("Producto");
    let a = u.at(p);
    u.click(a);
    let d = u.app.current().unwrap();
    let (pan, z) = u.app.views[&d];
    let nd = u.app.m.diagrams[&d].nodes.iter().find(|x| x.el == p).unwrap().clone();
    let corner = u.app.cv.rect.unwrap().min + pan + vec2(nd.x + nd.w, nd.y) * z;
    let to = u.at(u.el("Persona"));
    u.drag(corner + vec2(20.0, 6.0), to);
    assert!(u.app.cv.pending.is_some());
    let c = u.app.m.connectors.len();
    u.click(to + vec2(30.0, 52.0));
    assert_eq!(u.app.m.connectors.len(), c + 1);
}
#[test]
fn every_view_and_dialog_draws() { draws_all(0) }
#[test]
fn every_view_and_dialog_draws_in_the_wide_layout() { draws_all(1) }
fn draws_all(style: usize) {
    let mut u = Ui::new();
    let ctx = u.ctx.clone();
    u.app.run(&ctx, Act::Style(style * 2));
    u.app.run(&ctx, Act::Arrangement(style));
    let ds: Vec<Id> = u.app.m.diagrams.keys().copied().collect();
    for d in ds { u.app.open(Tab::Diagram(d)); u.go(vec![]); u.go(vec![]) }
    for t in crate::app::TABS.iter().map(|t| t.0) { u.app.open(t); u.go(vec![]); u.go(vec![]) }
    let ctx = u.ctx.clone();
    for a in [Act::New, Act::NewDiagram(None), Act::NewElement(None), Act::About, Act::Keys, Act::Report, Act::Validate, Act::Theme] { u.app.run(&ctx, a); u.go(vec![]); u.go(vec![]); u.app.dialog = None }
    for r in 0..crate::app::RIBBON.len() { u.app.ribbon = r; u.go(vec![]) }
    let ids: Vec<Id> = u.app.m.elements.keys().copied().collect();
    for id in ids { u.app.focus_item = Some(Item::Element(id)); for t in 0..10 { u.app.prop_tab = t; u.go(vec![]) } }
    let c: Vec<Id> = u.app.m.connectors.keys().copied().collect();
    for id in c { u.app.focus_item = Some(Item::Connector(id)); u.go(vec![]) }
}
#[test]
fn pictures_and_documents() {
    let u = Ui::new();
    let op = report::Options { diagrams: true, details: true, glossary: true, management: true };
    let h = report::html(&u.ctx, &u.app.m, u.app.m.root(), &op);
    assert_eq!(h.matches("<svg").count(), 10);
    for d in u.app.m.diagrams.values() { let s = report::diagram_scene(&u.ctx, &u.app.m, d).to_svg(&d.name); let b = crate::scene::svg_to_png(&s, 1.0).unwrap(); assert!(image::load_from_memory(&b).unwrap().width() > 200) }
    let r = report::rtf(&u.ctx, &u.app.m, u.app.m.root(), &op);
    assert_eq!(r.matches("\\pngblip").count(), 10);
    assert_eq!(r.replace("\\{", "").matches('{').count(), r.replace("\\}", "").matches('}').count());
}

// ---- Motores nuevos ----
fn scratch(n: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("dgm-prueba-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn find<'a>(m: &'a Model, k: &str, n: &str) -> &'a Element { m.elements.values().find(|e| e.name == n && e.kind == k).unwrap_or_else(|| panic!("falta {k} {n}")) }
#[test]
fn every_diagram_kind_works() {
    let mut u = Ui::new();
    let ctx = u.ctx.clone();
    let r = u.app.m.root();
    assert!(kinds::DIAGRAMS.len() >= 60);
    for d in kinds::DIAGRAMS {
        assert!(kinds::GROUPS.contains(&d.group), "{}", d.key);
        for k in d.elements { assert!(kinds::KINDS.iter().any(|x| x.key == *k), "{} pide {k}", d.key) }
        for k in d.conns { assert!(kinds::CONNS.iter().any(|x| x.key == *k), "{} pide {k}", d.key) }
        let id = u.app.m.add_diagram(d.key, d.label, r);
        u.app.open(Tab::Diagram(id));
        for (i, k) in d.elements.iter().enumerate() { u.app.place_new(&ctx, id, k, pos2(60.0 + (i % 5) as f32 * 260.0, 60.0 + (i / 5) as f32 * 220.0)); }
        let v: Vec<Id> = u.app.m.diagrams[&id].nodes.iter().map(|n| n.el).collect();
        for (i, k) in d.conns.iter().enumerate() { u.app.connect(id, k, v[i % v.len()], v[(i + 1) % v.len()], 160.0 + i as f32 * 40.0); }
        u.go(vec![]); u.go(vec![]);
        let s = report::diagram_scene(&u.ctx, &u.app.m, &u.app.m.diagrams[&id]).to_svg(d.label);
        assert!(crate::scene::svg_to_png(&s, 0.4).is_ok(), "{}", d.key);
    }
    // Todo lo creado sobrevive a guardar y abrir.
    assert!(Model::diff(&u.app.m, &Model::from_json(&u.app.m.to_json()).unwrap()).is_empty());
}
#[test]
fn every_ribbon_order_runs() {
    let mut u = Ui::new();
    let ctx = u.ctx.clone();
    let e = u.el("Pedido");
    let mut n = 0;
    for t in 0..crate::app::RIBBON.len() { for (_, bs) in u.app.groups(t) { for b in bs {
        // Se omiten las que abren ventanas de Windows para elegir archivos.
        if matches!(b.act, Act::OpenFile | Act::Save | Act::SaveAs | Act::ExportPng | Act::ExportSvg | Act::ExportXmi | Act::ImportXmi | Act::ExportCsv | Act::ImportCsv | Act::ImportCode | Act::ImportSql | Act::ImportXsd | Act::CopyImage | Act::Print) { continue }
        u.app.select_one(e);
        u.app.run(&ctx, b.act);
        u.go(vec![]);
        u.app.dialog = None;
        if !u.app.m.elements.contains_key(&e) { u.app.run(&ctx, Act::Undo) }
        n += 1;
    } } }
    assert!(n > 80);
    assert!(u.app.find_commands("trazab").iter().any(|c| c.3 == Act::Open(Tab::Trace)));
}
#[test]
fn locks_hold() {
    let mut u = Ui::new();
    let ctx = u.ctx.clone();
    let p = u.el("Persona");
    u.app.select_one(p);
    u.app.run(&ctx, Act::Lock);
    u.app.snap();
    u.app.m.elements.get_mut(&p).unwrap().name = "Otro".into();
    u.go(vec![]);
    assert_eq!(u.app.m.elements[&p].name, "Persona");
    u.app.select_one(p);
    u.app.run(&ctx, Act::DeleteModel);
    assert!(u.app.m.elements.contains_key(&p));
    assert!(script::run(&u.app.m, "modelo.buscar('Persona').name='X'", 0).is_err());
    u.app.select_one(p);
    u.app.run(&ctx, Act::Lock);
    u.app.m.elements.get_mut(&p).unwrap().name = "Otro".into();
    u.go(vec![]);
    assert_eq!(u.app.m.elements[&p].name, "Otro");
}
#[test]
fn own_stereotypes_place() {
    let mut u = Ui::new();
    let ctx = u.ctx.clone();
    u.app.m.stereos.push(Stereo { name: "servicio".into(), base: "Component".into(), fill: [1, 2, 3], tags: "dueño, costo=5".into() });
    let d = u.app.current().unwrap();
    let id = u.app.place_new(&ctx, d, "@servicio", pos2(0.0, 0.0));
    let e = &u.app.m.elements[&id];
    assert_eq!((e.kind.as_str(), e.stereotype.as_str(), e.fill, e.tags.len(), e.tags[1].1.as_str()), ("Component", "servicio", Some([1, 2, 3]), 2, "5"));
    u.go(vec![]);
}
#[test]
fn merge_two_people() {
    let (base, _) = sample::build();
    let (mut a, mut b) = (base.clone(), base.clone());
    let (p, c) = (find(&base, "Class", "Pedido").id, find(&base, "Class", "Cliente").id);
    a.elements.get_mut(&p).unwrap().notes = "de A".into();
    b.elements.get_mut(&c).unwrap().notes = "de B".into();
    let r = a.root();
    let (na, nb) = (a.add_element("Class", "NuevaA", r), b.add_element("Class", "NuevaB", r));
    assert_eq!(na, nb, "las dos copias usan el mismo número");
    let (m, clash) = Model::merge(&base, &a, &b);
    assert!(clash.is_empty(), "{clash:?}");
    assert_eq!((m.elements[&p].notes.as_str(), m.elements[&c].notes.as_str()), ("de A", "de B"));
    find(&m, "Class", "NuevaA"); find(&m, "Class", "NuevaB");
    b.elements.get_mut(&p).unwrap().notes = "también B".into();
    let (m, clash) = Model::merge(&base, &a, &b);
    assert_eq!((clash.len(), m.elements[&p].notes.as_str()), (1, "de A"));
}
#[test]
fn shared_file_and_audit() {
    let d = scratch("equipo");
    let f = d.join("compartido.dgm");
    let (mut base, _) = sample::build();
    base.audit_on = true;
    let (m, _) = team::save_merged(&f, &base, &base, "Ana", false).unwrap();
    let mut u = Ui::new();
    u.app.open_path(f.clone());
    let p = find(&m, "Class", "Pedido").id;
    // Otra persona guarda mientras aquí hay cambios pendientes.
    let mut other = m.clone();
    other.elements.get_mut(&p).unwrap().notes = "de otra persona".into();
    team::save_merged(&f, &m, &other, "Beto", false).unwrap();
    let c = u.el("Cliente");
    u.app.snap();
    u.app.m.elements.get_mut(&c).unwrap().notes = "mío".into();
    u.app.sync();
    assert_eq!((u.app.m.elements[&p].notes.as_str(), u.app.m.elements[&c].notes.as_str(), u.app.dirty), ("de otra persona", "mío", true));
    let ctx = u.ctx.clone();
    u.app.run(&ctx, Act::Save);
    assert!(!u.app.dirty);
    let z = team::read(&f).unwrap();
    assert_eq!((z.elements[&p].notes.as_str(), z.elements[&c].notes.as_str()), ("de otra persona", "mío"));
    assert!(z.audit.iter().any(|a| a.who == "Beto" && a.name == "Pedido") && z.audit.iter().any(|a| a.name == "Cliente"), "{:?}", z.audit);
    assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1, "no quedan archivos temporales");
    std::fs::remove_dir_all(&d).unwrap();
}
#[test]
fn git_history() {
    let d = scratch("git");
    let f = d.join("proyecto con ñ.dgm");
    if team::git(&d, &["init"]).is_err() { return }
    assert!(team::has_repo(&f) && team::versions(&f).unwrap().is_empty());
    let (mut m, _) = sample::build();
    std::fs::write(&f, m.to_json()).unwrap();
    team::commit(&f, "Primera versión", "Ana").unwrap();
    let r = m.root();
    m.add_package("Segundo", r);
    std::fs::write(&f, m.to_json()).unwrap();
    team::commit(&f, "Con otro paquete", "Ana").unwrap();
    assert!(team::commit(&f, "Nada", "Ana").is_err());
    let v = team::versions(&f).unwrap();
    assert_eq!((v.len(), v[0].text.as_str(), v[1].text.as_str()), (2, "Con otro paquete", "Primera versión"));
    let o = team::old(&f, &v[1].hash).unwrap();
    assert_eq!(Model::diff(&o, &m).len(), 1);
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn external_programs() {
    let j = team::Job::command("x", if cfg!(windows) { "echo hola mundo & echo mal 1>&2 & exit /b 3" } else { "echo hola mundo; echo mal 1>&2; exit 3" }, "").unwrap();
    let v: Vec<team::Out> = j.rx.iter().collect();
    let mut t: Vec<&str> = v.iter().filter_map(|o| match o { team::Out::Line(l) => Some(l.trim()), _ => None }).collect();
    t.sort();
    assert_eq!(t, ["hola mundo", "mal"]);
    assert!(matches!(v.last(), Some(team::Out::End(false))));
    assert!(team::Job::command("x", "echo", "Z:\\no\\existe").is_err());
}
#[test]
fn decision_tables() {
    for (c, v, ok) in [("-", "x", true), (">= 10", "10", true), ("< 3,5", "3.6", false), ("[1..5)", "5", false), ("oro; plata", "Plata", true), ("no(oro)", "oro", false), ("!= a", "b", true)] { assert_eq!(calc::cell(c, v), ok, "{c} {v}") }
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let mut d = Decision { inputs: s(&["monto", "tipo"]), outputs: s(&["d"]), rows: vec![s(&[">= 100", "-", "10"]), s(&["-", "-", "0"]), s(&["> 1", "oro", "5"])], all: false };
    assert_eq!(calc::decide(&d, &s(&["150", "oro"])), [0]);
    assert_eq!(calc::decide(&d, &s(&["50", "oro"])), [1]);
    assert_eq!(calc::hidden(&d), [2]);
    d.all = true;
    assert_eq!(calc::decide(&d, &s(&["150", "oro"])), [0, 1, 2]);
}
#[test]
fn process_times() {
    let mut m = Model::new("p");
    let r = m.root();
    let v: Vec<Id> = [("Initial", "I"), ("Action", "A"), ("Decision", ""), ("Action", "B"), ("ActivityFinal", "F")].iter().map(|(k, n)| m.add_element(k, n, r)).collect();
    let d = m.add_diagram("Activity", "d", r);
    let mut cs = vec![];
    for (a, b) in [(0, 1), (1, 2), (2, 3), (2, 4), (3, 4)] { let c = m.add_connector("Flow", v[a], v[b]); cs.push(c); m.diagrams.get_mut(&d).unwrap().links.push(LinkView { conn: c, ..Default::default() }) }
    m.diagrams.get_mut(&d).unwrap().nodes = v.iter().map(|i| Node { el: *i, ..Default::default() }).collect();
    m.process.insert(v[1], Work { min: 10.0, max: 10.0, cost: 2.0, people: 1, chance: 0.0 });
    m.process.insert(v[3], Work { min: 20.0, max: 20.0, ..Default::default() });
    m.process.insert(cs[2], Work { chance: 25.0, ..Default::default() });
    m.process.insert(cs[3], Work { chance: 75.0, ..Default::default() });
    let m = Model::from_json(&m.to_json()).unwrap();
    assert_eq!(m.process.len(), 4, "las probabilidades de los caminos se conservan");
    let o = calc::process(&m, d, 4000, 100.0, 3).unwrap();
    assert!((o.min, o.max, o.unfinished) == (10.0, 30.0, 0) && (o.avg - 15.0).abs() < 0.8, "{} {} {}", o.min, o.max, o.avg);
    assert!((o.cost - 2.0).abs() < 0.01, "{}", o.cost);
    // Si llegan más rápido de lo que una persona atiende, se forma cola.
    let q = calc::process(&m, d, 200, 5.0, 3).unwrap();
    assert!(q.rows.iter().find(|r| r.id == v[1]).unwrap().wait > 1000.0);
}
#[test]
fn equations_solve_both_ways() {
    let k = |v: &[(&str, f64)]| v.iter().map(|(a, b)| (a.to_string(), *b)).collect::<std::collections::HashMap<_, _>>().into_iter().collect();
    let e = vec!["fuerza = masa * aceleracion".to_string(), "energia = 0.5 * masa * velocidad^2".into()];
    let (v, n) = calc::solve(&e, &k(&[("masa", 2.0), ("fuerza", 19.6), ("energia", 9.0)])).unwrap();
    assert!(n.is_empty() && (v["aceleracion"] - 9.8).abs() < 1e-6 && (v["velocidad"] - 3.0).abs() < 1e-6, "{v:?} {n:?}");
    assert!(!calc::solve(&["a = b + c".into()], &k(&[("a", 1.0)])).unwrap().1.is_empty());
}
#[test]
fn guards_choose_the_path() {
    let (mut m, _) = sample::build();
    let r = m.root();
    let v: Vec<Id> = ["Initial", "Action", "Action", "Action", "ActivityFinal"].iter().enumerate().map(|(i, k)| m.add_element(k, &format!("n{i}"), r)).collect();
    let d = m.add_diagram("Activity", "g", r);
    for (a, b, g, x) in [(0, 1, "", "monto = monto - 60"), (1, 2, "monto > 100", ""), (1, 3, "sino", ""), (2, 4, "", ""), (3, 4, "", "")] { let c = m.add_connector("Flow", v[a], v[b]); let k = m.connectors.get_mut(&c).unwrap(); (k.guard, k.effect) = (g.into(), x.into()); m.diagrams.get_mut(&d).unwrap().links.push(LinkView { conn: c, ..Default::default() }) }
    m.diagrams.get_mut(&d).unwrap().nodes = v.iter().map(|i| Node { el: *i, ..Default::default() }).collect();
    for (monto, hit) in [(150, 3), (500, 2)] {
        let mut s = Sim::default();
        s.setup = format!("monto = {monto}");
        s.start(&m, d).unwrap();
        for _ in 0..8 { s.step(&m, false) }
        assert!(!s.running && s.visited.contains(&v[hit]) && !s.visited.contains(&v[5 - hit]), "{monto} {:?}", s.log);
    }
    let mut s = Sim::default();
    s.stops.insert(v[1]);
    s.start(&m, d).unwrap();
    s.auto = true;
    s.step(&m, true);
    assert!(!s.auto, "se detiene en el punto de pausa");
}
#[test]
fn scripts_change_a_copy() {
    let (m, _) = sample::build();
    for (n, s) in script::SAMPLES { script::run(&m, s, 0).unwrap_or_else(|e| panic!("{n}: {e}")); }
    let (n, log) = script::run(&m, script::SAMPLES[3].1, 0).unwrap();
    assert_eq!(Model::diff(&m, &n).len(), 7, "{log:?}");
    assert!(script::run(&m, "while(true){}", 0).is_err() && script::run(&m, "no existe", 0).is_err());
}
#[test]
fn search_the_model() {
    let (m, _) = sample::build();
    for (n, s) in db::SEARCHES { db::search(&m, s).unwrap_or_else(|e| panic!("{n}: {e}")); }
    assert_eq!(db::search(&m, "SELECT COUNT(*) FROM t_object").unwrap().1[0][0], m.elements.len().to_string());
    for s in ["DELETE FROM t_object", "SELECT 1; DROP TABLE t_object", "WITH x AS (SELECT 1) DELETE FROM t_object"] { assert!(db::search(&m, s).is_err(), "{s}") }
}
#[test]
fn real_database() {
    let d = scratch("base");
    let f = d.join("t.db");
    let (m, _) = sample::build();
    let ids: Vec<Id> = m.elements.values().filter(|e| e.kind == "Table").map(|e| e.id).collect();
    rusqlite::Connection::open(&f).unwrap().execute_batch(&codegen::ddl(&m, &ids, "SQLite")).unwrap();
    let c = format!("sqlite:{}", f.display());
    let s = db::schema(&c).unwrap();
    assert_eq!(s.len(), 4);
    let (diff, _) = db::compare(&m, &s, "SQLite");
    assert!(diff.is_empty(), "{diff:?}");
    let mut n = Model::new("x");
    let r = n.root();
    assert_eq!((db::import(&mut n, &s, r).len(), n.connectors.len()), (4, 3));
    // Una columna nueva en el modelo produce el SQL que la agrega, y ese SQL funciona.
    let t = n.elements.values().next().unwrap().id;
    n.elements.get_mut(&t).unwrap().attrs.push(Attribute { name: "extra".into(), ty: "INTEGER".into(), ..Default::default() });
    let (diff, sql) = db::compare(&n, &s, "SQLite");
    assert_eq!(diff.len(), 1, "{diff:?}");
    db::query(&c, sql.trim()).unwrap();
    assert!(db::compare(&n, &db::schema(&c).unwrap(), "SQLite").0.is_empty());
    assert!(db::query("sqlite:Z:\\nada.db", "SELECT 1").is_err());
    std::fs::remove_dir_all(&d).unwrap();
}
#[test]
fn schemas_and_text() {
    let (m, first) = sample::build();
    let ids: Vec<Id> = m.elements.values().filter(|e| codegen::is_code(e)).map(|e| e.id).collect();
    let x = schema::xsd(&m, &ids);
    roxmltree::Document::parse(&x).unwrap();
    let mut n = Model::new("x");
    let r = n.root();
    schema::import_xsd(&mut n, &x, r).unwrap();
    assert!(n.elements.values().find(|e| e.name == "Pedido").unwrap().attrs.len() >= 3);
    serde_json::from_str::<serde_json::Value>(&schema::json_schema(&m, &ids)).unwrap();
    roxmltree::Document::parse(&schema::wsdl(&m, find(&m, "Interface", "Pagable"))).unwrap();
    let g = &m.diagrams[&first];
    let (els, seq) = schema::from_text(&mut n, &schema::plantuml(&m, g), r).unwrap();
    assert!(!seq && els.len() >= 7, "{}", els.len());
    assert!(schema::mermaid(&m, g).starts_with("classDiagram"));
    let u = Ui::new();
    let d = mcp::text_diagram(&mut n, "actor Ana\nparticipant Tienda\nAna -> Tienda: comprar()\nTienda --> Ana: recibo", "s", r, App::sizer(&u.ctx)).unwrap();
    assert_eq!((n.diagrams[&d].kind.as_str(), n.diagrams[&d].nodes.len(), n.connectors.values().filter(|c| c.seq_diagram == d).count()), ("Sequence", 2, 2));
    for (p, _, _, t) in transform::PATTERNS { let mut m = Model::new("x"); let r = m.root(); let d = mcp::text_diagram(&mut m, t, p, r, App::sizer(&u.ctx)).unwrap_or_else(|e| panic!("{p}: {e}")); assert!(!m.diagrams[&d].nodes.is_empty() && !m.diagrams[&d].links.is_empty(), "{p}") }
}
#[test]
fn transformations() {
    let (m, _) = sample::build();
    let cls: Vec<Id> = m.elements.values().filter(|e| matches!(e.kind.as_str(), "Class" | "Interface" | "Enumeration")).map(|e| e.id).collect();
    let tab: Vec<Id> = m.elements.values().filter(|e| e.kind == "Table").map(|e| e.id).collect();
    for (t, _) in transform::TARGETS.iter().filter(|t| t.0 != "Actividades desde escenarios") {
        let mut n = m.clone();
        let r = n.root();
        let p = n.add_package("x", r);
        let (v, k) = transform::apply(&mut n, if *t == "Clases desde tablas" { &tab } else { &cls }, t, p);
        assert!(!v.is_empty() && kinds::DIAGRAMS.iter().any(|d| d.key == k), "{t}");
    }
    for (n, _, b) in transform::TEMPLATES { let s = transform::render(&m, find(&m, "Class", "Pedido"), b); assert!(!s.contains("{{") && s.to_lowercase().contains("pedido"), "{n}\n{s}") }
    let d = m.diagrams.values().find(|d| d.kind == "State").unwrap();
    for l in ["Java", "C#", "Python", "JavaScript"] { assert!(transform::state_code(&m, d, l).len() > 200, "{l}") }
    let mut m = m;
    let u = find(&m, "UseCase", &m.elements.values().find(|e| e.kind == "UseCase").unwrap().name.clone()).id;
    m.elements.get_mut(&u).unwrap().scenarios = vec![Scenario { name: "Básico".into(), kind: "Básico".into(), steps: vec![Step { system: false, text: "Pide".into(), branch: "Avisa".into() }, Step { system: true, text: "Responde".into(), branch: String::new() }] }];
    let r = m.root();
    assert_eq!(transform::scenario_activity(&mut m, u, 0, r).len(), 7);
    assert_eq!(transform::scenario_tests(&mut m, u), 2);
}
#[test]
fn restore_one_change() {
    let (old, _) = sample::build();
    let mut m = old.clone();
    let (a, b) = (find(&m, "Class", "Pedido").id, find(&m, "Class", "Cliente").id);
    m.elements.get_mut(&a).unwrap().notes = "x".into();
    m.elements.get_mut(&b).unwrap().notes = "y".into();
    assert!(m.restore(&old, "Clase", "Pedido"));
    assert_eq!((m.elements[&a].notes.clone(), m.elements[&b].notes.as_str()), (old.elements[&a].notes.clone(), "y"));
}
#[test]
fn pdf_and_word() {
    let u = Ui::new();
    let op = report::Options { diagrams: true, details: true, glossary: true, management: true };
    let b = publish::blocks(&u.ctx, &u.app.m, u.app.m.root(), &op);
    let p = publish::pdf(&u.app.m, &b);
    assert!(p.starts_with(b"%PDF-1.5") && p.ends_with(b"%%EOF\n"));
    // Cada entrada de la tabla apunta al objeto que dice.
    let at = |n: &[u8], from: usize| p[from..].windows(n.len()).position(|w| w == n).map(|i| i + from);
    let x = p.windows(9).rposition(|w| w == b"startxref").unwrap();
    let x: usize = String::from_utf8_lossy(&p[x + 10..]).lines().next().unwrap().parse().unwrap();
    assert!(p[x..].starts_with(b"xref"));
    let t = String::from_utf8_lossy(&p[x..]).to_string();
    let rows: Vec<usize> = t.lines().filter(|l| l.ends_with(" n ")).map(|l| l[..10].parse().unwrap()).collect();
    assert!(rows.len() > 40 && at(b"/Outlines", 0).is_some());
    for (i, o) in rows.iter().enumerate() { assert!(p[*o..].starts_with(format!("{} 0 obj", i + 1).as_bytes()), "objeto {}", i + 1) }
    let w = publish::docx(&u.app.m, &b);
    assert!(w.starts_with(b"PK"));
    let dir = scratch("docs");
    std::fs::write(dir.join("a.zip"), &w).unwrap();
    std::fs::write(dir.join("a.pdf"), &p).unwrap();
    // Windows trae tar, que comprueba el archivo comprimido; el XML se revisa aparte.
    if let Ok(o) = std::process::Command::new("tar").current_dir(&dir).args(["-xf", "a.zip"]).output() { if o.status.success() { for f in ["word/document.xml", "word/styles.xml", "[Content_Types].xml", "word/_rels/document.xml.rels"] { let s = std::fs::read_to_string(dir.join(f)).unwrap(); roxmltree::Document::parse(&s).unwrap_or_else(|e| panic!("{f}: {e}")); } } }
    std::fs::remove_dir_all(&dir).unwrap();
}

// ---- Asistente de IA ----
use serde_json::{json, Value};
fn ask(s: &mut mcp::Server, tool: &str, a: Value) -> Result<Value, String> {
    let r = s.handle(&json!({"jsonrpc": "2.0", "id": 9, "method": "tools/call", "params": {"name": tool, "arguments": a}})).unwrap();
    assert_eq!((r["id"].as_u64(), r["jsonrpc"].as_str()), (Some(9), Some("2.0")));
    let c = &r["result"]["content"][0];
    if r["result"]["isError"] == true { return Err(c["text"].as_str().unwrap().into()) }
    Ok(if c["type"] == "image" { c.clone() } else { serde_json::from_str(c["text"].as_str().unwrap()).unwrap_or(c["text"].clone()) })
}
#[test]
fn assistant_uses_every_tool() {
    let d = scratch("mcp");
    let f = d.join("ia.dgm");
    let mut s = mcp::Server::new(None);
    let mut used = std::collections::BTreeSet::new();
    let mut go = |s: &mut mcp::Server, t: &str, a: Value| { used.insert(t.to_string()); ask(s, t, a) };
    go(&mut s, "new_project", json!({"path": f, "name": "Biblioteca"})).unwrap();
    assert!(go(&mut s, "new_project", json!({"path": f, "name": "Otra"})).is_err(), "no pisa archivos");
    let n = |v: Value| v["id"].as_u64().unwrap();
    let p = n(go(&mut s, "create_package", json!({"name": "Dominio"})).unwrap());
    let a = n(go(&mut s, "create_element", json!({"type": "Class", "name": "Libro", "package": p, "attributes": [{"name": "titulo", "type": "String"}], "operations": [{"name": "prestar", "params": "dias: Integer", "returns": "Boolean"}], "tags": {"origen": "ia"}})).unwrap());
    let b = n(go(&mut s, "create_element", json!({"type": "Class", "name": "Socio", "package": p})).unwrap());
    assert!(go(&mut s, "create_element", json!({"type": "Nada", "name": "x"})).is_err());
    let g = n(go(&mut s, "create_diagram", json!({"type": "Class", "name": "Clases", "package": p, "elements": [a, b]})).unwrap());
    go(&mut s, "connect", json!({"type": "Association", "source": b, "target": a, "name": "pide", "target_multiplicity": "0..*"})).unwrap();
    go(&mut s, "update_element", json!({"id": a, "name": "Obra", "status": "Aprobado"})).unwrap();
    let e = go(&mut s, "get_element", json!({"id": a})).unwrap();
    assert_eq!((e["name"].as_str(), e["status"].as_str(), e["attrs"][0]["name"].as_str(), e["relations"].as_array().unwrap().len()), (Some("Obra"), Some("Aprobado"), Some("titulo"), 1));
    let v = go(&mut s, "get_diagram", json!({"id": g})).unwrap();
    assert_eq!((v["elements"].as_array().unwrap().len(), v["relations"].as_array().unwrap().len()), (2, 1));
    let r = n(go(&mut s, "create_element", json!({"type": "Requirement", "name": "Prestar libros"})).unwrap());
    go(&mut s, "add_to_diagram", json!({"diagram": g, "elements": [r]})).unwrap();
    go(&mut s, "add_requirement_link", json!({"element": a, "requirement": r})).unwrap();
    go(&mut s, "arrange_diagram", json!({"id": g, "style": "side"})).unwrap();
    let i = go(&mut s, "render_diagram", json!({"id": g})).unwrap();
    use base64::Engine;
    assert!(image::load_from_memory(&base64::engine::general_purpose::STANDARD.decode(i["data"].as_str().unwrap()).unwrap()).unwrap().width() > 200);
    assert_eq!(go(&mut s, "query_sql", json!({"sql": "SELECT Name FROM t_object WHERE Object_Type='Class' ORDER BY Name"})).unwrap()["rows"], json!([["Obra"], ["Socio"]]));
    assert!(go(&mut s, "list_types", json!({"diagram_type": "Class"})).unwrap()["elements"].as_array().unwrap().len() > 4);
    assert_eq!(go(&mut s, "search", json!({"text": "prestar"})).unwrap()["total"], 2);
    go(&mut s, "diagram_from_text", json!({"text": "class A\nclass B\nA --> B", "name": "Texto"})).unwrap();
    assert!(go(&mut s, "diagram_to_text", json!({"id": g, "format": "plantuml"})).unwrap().as_str().unwrap().contains("Obra"));
    assert!(go(&mut s, "generate_code", json!({"id": a, "language": "Java"})).unwrap().as_str().unwrap().contains("class Obra"));
    go(&mut s, "import_code", json!({"file_name": "Autor.java", "code": "public class Autor { private String nombre; }"})).unwrap();
    go(&mut s, "import_sql", json!({"sql": "CREATE TABLE prestamo (id INTEGER PRIMARY KEY);"})).unwrap();
    assert!(go(&mut s, "generate_sql", json!({"engine": "PostgreSQL"})).unwrap().as_str().unwrap().contains("prestamo"));
    go(&mut s, "transform", json!({"target": "Tablas", "elements": [a, b]})).unwrap();
    go(&mut s, "add_task", json!({"title": "Revisar", "element": a})).unwrap();
    go(&mut s, "validate_model", json!({})).unwrap();
    go(&mut s, "run_script", json!({"code": "escribir(modelo.elementos('Class').length)"})).unwrap();
    for x in ["pdf", "docx", "html", "rtf", "xmi", "csv"] { let q = d.join(format!("doc.{x}")); go(&mut s, "export_document", json!({"path": q})).unwrap(); assert!(std::fs::metadata(&q).unwrap().len() > 100); assert!(go(&mut s, "export_document", json!({"path": q})).is_err()) }
    // Lo que se cambia en la ventana mientras tanto no se pierde.
    let base = team::read(&f).unwrap();
    let mut m = base.clone();
    m.elements.get_mut(&b).unwrap().notes = "desde la ventana".into();
    m.elements.get_mut(&a).unwrap().locked = true;
    team::save_merged(&f, &base, &m, "Ana", false).unwrap();
    assert_eq!(go(&mut s, "get_element", json!({"id": b})).unwrap()["notes"], "desde la ventana");
    assert!(go(&mut s, "update_element", json!({"id": a, "name": "No"})).is_err(), "respeta los candados");
    assert!(go(&mut s, "delete_item", json!({"id": a})).is_err());
    go(&mut s, "delete_item", json!({"id": b})).unwrap();
    assert!(!team::read(&f).unwrap().elements.contains_key(&b));
    go(&mut s, "save_project_as", json!({"path": d.join("copia.dgm")})).unwrap();
    go(&mut s, "open_project", json!({"path": f})).unwrap();
    assert_eq!(go(&mut s, "project_info", json!({})).unwrap()["name"], "Biblioteca");
    let all: std::collections::BTreeSet<String> = mcp::tools().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect();
    assert_eq!(all, used, "todas las funciones se probaron");
    std::fs::remove_dir_all(&d).unwrap();
}
#[test]
fn assistant_protocol() {
    let mut s = mcp::Server::new(None);
    let mut q = |v: Value| s.handle(&v);
    let r = q(json!({"jsonrpc": "2.0", "id": "a", "method": "initialize", "params": {"protocolVersion": "2025-03-26"}})).unwrap();
    assert_eq!((r["id"].as_str(), r["result"]["protocolVersion"].as_str()), (Some("a"), Some("2025-03-26")));
    assert!(q(json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).is_none());
    assert_eq!(q(json!({"jsonrpc": "2.0", "id": 1, "method": "nada"})).unwrap()["error"]["code"], -32601);
    assert_eq!(q(json!({"jsonrpc": "2.0", "id": 1, "method": "ping"})).unwrap()["result"], json!({}));
    for t in mcp::tools() { assert!(t["description"].as_str().unwrap().len() > 15 && t["inputSchema"]["type"] == "object" && t["inputSchema"]["required"].as_array().unwrap().iter().all(|r| !t["inputSchema"]["properties"][r.as_str().unwrap()].is_null()), "{t}") }
}
#[test]
fn assistant_settings_keep_the_rest() {
    let d = scratch("ajustes");
    let f = d.join("claude_desktop_config.json");
    let exe = std::path::Path::new("C:\\x\\diagramer.exe");
    std::fs::write(&f, "{\"tema\": \"claro\", \"mcpServers\": {\"otro\": {\"command\": \"a\"}}}").unwrap();
    mcp::install(&f, exe, None).unwrap();
    let v: Value = serde_json::from_slice(&std::fs::read(&f).unwrap()).unwrap();
    assert_eq!((v["tema"].as_str(), v["mcpServers"]["otro"]["command"].as_str(), v["mcpServers"]["diagramer"]["args"][0].as_str()), (Some("claro"), Some("a"), Some("--mcp")));
    assert!(d.join("claude_desktop_config.json.bak").exists());
    std::fs::write(&f, "{roto").unwrap();
    assert!(mcp::install(&f, exe, None).is_err());
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "{roto");
    std::fs::remove_dir_all(&d).unwrap();
}
#[test]
fn color_mode_and_layout_change_from_the_ribbon() {
    let mut u = Ui::new();
    let state = |u: &Ui| (u.app.cfg.style, u.app.cfg.dark, u.app.layout());
    assert_eq!(state(&u), (0, false, 0), "se empieza como la versión 1.0");
    let black = u.app.logo();
    let mut seen = std::collections::HashSet::new();
    let steps = [("Modo claro", (0, true, 0)), ("Cielo", (1, true, 0)), ("Modo oscuro", (1, false, 0)), ("Amplia", (1, false, 1)), ("Jade", (2, false, 1)), ("Modo claro", (2, true, 1)), ("Compacta", (2, true, 0)), ("Ámbar", (0, true, 0)), ("Modo oscuro", (0, false, 0))];
    for (b, want) in steps {
        let p = u.find(b);
        u.click(p);
        assert_eq!(state(&u), want, "{b}");
        assert_eq!(u.app.logo() != black, want.1, "la araña cambia solo en modo oscuro");
        seen.insert(format!("{:?}", u.ctx.global_style().visuals.panel_fill));
    }
    assert_eq!(seen.len(), 6, "tres colores, claro y oscuro");
}
#[test]
fn mode_button_shows_the_active_mode() {
    let mut u = Ui::new();
    for dark in [false, true, false] {
        for tab in [0, 9] {
            let g = u.app.groups(tab);
            let b = g.iter().flat_map(|g| &g.1).find(|b| b.act == Act::Theme).unwrap();
            assert_eq!((b.icon, b.label), if dark { ("moon", "Modo oscuro") } else { ("sun", "Modo claro") });
        }
        let ctx = u.ctx.clone();
        u.app.run(&ctx, Act::Theme);
        u.go(vec![]);
    }
}
#[test]
fn settings_from_version_1_0_keep_working() {
    let c: crate::app::Config = serde_json::from_str(r#"{"dark":true,"perspective":9}"#).unwrap();
    assert_eq!((c.style, c.dark, c.layout), (0, true, None));
}
#[test]
fn compact_bar_fits_in_a_narrow_window() {
    let mut u = Ui::new();
    for w in [1440.0, 1100.0, 900.0] {
        u.w = w;
        for _ in 0..3 { u.go(vec![]) }
        let r = |n: &str| u.ctx.data(|d| d.get_temp::<Rect>(egui::Id::unique(("marca", n.to_string())))).unwrap();
        let p = r("Perspectiva: Todas las perspectivas");
        assert!(r("Configurar").right() <= p.left() && p.right() <= w, "a {w}: {:?} {p:?}", r("Configurar"));
        assert!(r("Inicio").top() < 1.0);
    }
    let p = u.find("Configurar");
    u.click(p);
    assert_eq!(u.app.ribbon, 9);
}
