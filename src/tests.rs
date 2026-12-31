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
    for lang in ["Java", "C#", "Python", "TypeScript", "Kotlin", "Go", "Rust", "Visual Basic", "Delphi"] {
        let files: Vec<(String, String)> = ids.iter().map(|e| (format!("{}.{}", e.name, codegen::ext(lang)), codegen::generate(&m, e, lang))).collect();
        let mut n = Model::new("x");
        let r = n.root();
        let got = codegen::import_code(&mut n, &files, r);
        assert_eq!(got.len(), 6, "{lang}");
        let f = |s: &str| n.elements.values().find(|e| e.name == s).unwrap_or_else(|| panic!("{lang}: falta {s}"));
        assert!(f("Pedido").attrs.len() >= 3, "{lang} {:?}", f("Pedido").attrs);
        assert!(f("Pedido").ops.iter().any(|o| o.name.to_lowercase() == "agregar" && o.params.len() == 2), "{lang} {:?}", f("Pedido").ops);
        assert_eq!(f("EstadoPedido").attrs.len(), 4, "{lang}");
        assert_eq!(f("EstadoPedido").kind, "Enumeration");
        assert_eq!(f("Pagable").kind, "Interface", "{lang}");
        assert!(n.connectors.values().any(|c| c.kind == "Realization" && c.src == f("PagoTarjeta").id && c.dst == f("Pagable").id), "{lang}");
        assert!(n.connectors.values().any(|c| c.kind == if *lang == *"Rust" { "DirectedAssociation" } else { "Generalization" } && c.src == f("Cliente").id && c.dst == f("Persona").id), "{lang}");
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
    let t = n(go(&mut s, "add_task", json!({"title": "Revisar", "element": a})).unwrap());
    go(&mut s, "update_task", json!({"id": t, "state": "En curso", "percent": 40, "days": 9})).unwrap();
    let l = go(&mut s, "list_tasks", json!({"element": a})).unwrap();
    assert_eq!((l[0]["title"].as_str(), l[0]["state"].as_str(), l[0]["percent"].as_u64(), l[0]["days"].as_u64()), (Some("Revisar"), Some("En curso"), Some(40), Some(9)));
    go(&mut s, "delete_task", json!({"id": t})).unwrap();
    assert!(go(&mut s, "delete_task", json!({"id": t})).is_err());
    let c = e["relations"][0]["id"].as_u64().unwrap();
    go(&mut s, "update_relation", json!({"id": c, "type": "Composition", "name": "contiene", "source_multiplicity": "1", "target_role": "obras"})).unwrap();
    let x = &go(&mut s, "get_element", json!({"id": a})).unwrap()["relations"][0];
    assert_eq!((x["type"].as_str(), x["name"].as_str(), x["source_multiplicity"].as_str(), x["target_multiplicity"].as_str(), x["target_role"].as_str()), (Some("Composition"), Some("contiene"), Some("1"), Some("0..*"), Some("obras")));
    let z = go(&mut s, "move_in_diagram", json!({"diagram": g, "element": a, "x": 700, "y": 900})).unwrap();
    assert_eq!((z["x"].as_f64(), z["y"].as_f64(), z["overlaps"].as_array().unwrap().len()), (Some(700.0), Some(900.0), 0));
    go(&mut s, "remove_from_diagram", json!({"diagram": g, "elements": [r]})).unwrap();
    assert!(go(&mut s, "get_element", json!({"id": r})).is_ok() && go(&mut s, "remove_from_diagram", json!({"diagram": g, "elements": [r]})).is_err());
    go(&mut s, "update_diagram", json!({"id": g, "name": "Clases del dominio"})).unwrap();
    go(&mut s, "update_package", json!({"id": p, "name": "Núcleo"})).unwrap();
    let v = go(&mut s, "project_info", json!({})).unwrap();
    assert!(v["diagrams"].as_array().unwrap().iter().any(|d| d["name"] == "Clases del dominio") && v["packages"].as_array().unwrap().iter().any(|d| d["path"].as_str().unwrap().ends_with("Núcleo")) && v["warning"].is_null());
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
    let mut seen = std::collections::HashSet::new();
    let steps = [("Modo claro", (0, true, 0)), ("Cielo", (1, true, 0)), ("Modo oscuro", (1, false, 0)), ("Amplia", (1, false, 1)), ("Jade", (2, false, 1)), ("Modo claro", (2, true, 1)), ("Compacta", (2, true, 0)), ("Ámbar", (0, true, 0)), ("Modo oscuro", (0, false, 0))];
    for (b, want) in steps {
        let p = u.find(b);
        u.click(p);
        assert_eq!(state(&u), want, "{b}");
        u.app.art.borrow_mut().clear();
        u.go(vec![]);
        assert!(!u.app.art.borrow().is_empty() && u.app.art.borrow().keys().all(|k| k.1 == want.1), "la araña es blanca solo en modo oscuro");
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
/// Vuelve a crear los iconos del programa desde el SVG: `cargo test make_icons -- --ignored`.
#[test]
#[ignore]
fn make_icons() {
    use crate::spider::{draw, Part};
    let v: Vec<Vec<u8>> = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256].iter().map(|s| { let mut o = std::io::Cursor::new(vec![]); draw(if *s < 128 { Part::Spider } else { Part::Full }, *s, false).write_to(&mut o, image::ImageFormat::Png).unwrap(); o.into_inner() }).collect();
    // Un archivo .ico es una lista de imágenes PNG con su tamaño y su lugar.
    let mut o: Vec<u8> = vec![0, 0, 1, 0, v.len() as u8, 0];
    let mut at = 6 + 16 * v.len();
    for p in &v {
        let w = p[19];
        o.extend([w, w, 0, 0, 1, 0, 32, 0]);
        o.extend((p.len() as u32).to_le_bytes());
        o.extend((at as u32).to_le_bytes());
        at += p.len();
    }
    for p in v { o.extend(p) }
    std::fs::write("assets/icon.ico", o).unwrap();
    draw(Part::Full, 512, false).save("assets/spider.png").unwrap();
}
#[test]
fn spider_is_sharp_at_any_size() {
    use crate::spider::{draw, Part};
    for part in [Part::Spider, Part::Full] { for px in [16, 28, 140, 420] { for white in [false, true] {
        let i = draw(part, px, white);
        assert_eq!((i.width(), i.height()), (px, px));
        assert_eq!(i.get_pixel(0, 0)[3], 0, "sin fondo");
        let seen = i.pixels().filter(|p| p[3] > 40).count() as f32 / (px * px) as f32;
        assert!((0.08..0.8).contains(&seen), "{part:?} {px} {white}: {seen}");
        if white { assert!(i.pixels().all(|p| p[0] == 255)) } else { assert!(i.pixels().any(|p| p[3] > 140 && p[0] < 90) && i.pixels().any(|p| p[3] > 140 && p[0] > 130), "trazo negro y cuerpo claro") }
    } } }
}

// ---- Fallas que encontró la prueba completa del asistente ----
fn server(dir: &std::path::Path) -> mcp::Server { let mut s = mcp::Server::new(None); ask(&mut s, "new_project", json!({"path": dir.join("p.dgm"), "name": "Prueba"})).unwrap(); s }
fn id_of(v: Result<Value, String>) -> u64 { v.unwrap()["id"].as_u64().unwrap() }
fn class(s: &mut mcp::Server, n: &str) -> u64 { id_of(ask(s, "create_element", json!({"type": "Class", "name": n}))) }
fn rect_of(s: &mut mcp::Server, d: u64, e: u64) -> Rect {
    let v = ask(s, "get_diagram", json!({"id": d})).unwrap();
    let n = v["elements"].as_array().unwrap().iter().find(|n| n["id"] == e).unwrap().clone();
    let f = |k: &str| n[k].as_f64().unwrap() as f32;
    Rect::from_min_size(egui::pos2(f("x"), f("y")), vec2(f("w"), f("h")))
}
fn lock(s: &mut mcp::Server, i: u64) { let p = s.path.clone().unwrap(); let b = team::read(&p).unwrap(); let mut m = b.clone(); if let Some(e) = m.elements.get_mut(&i) { e.locked = true } if let Some(e) = m.packages.get_mut(&i) { e.locked = true } if let Some(e) = m.diagrams.get_mut(&i) { e.locked = true } team::save_merged(&p, &b, &m, "Ana", false).unwrap(); }
#[test]
fn boxes_grow_with_new_attributes() {
    let d = scratch("crece");
    let mut s = server(&d);
    let (a, b) = (class(&mut s, "Arriba"), class(&mut s, "Abajo"));
    let g = id_of(ask(&mut s, "create_diagram", json!({"type": "Class", "name": "D", "elements": [a, b]})));
    ask(&mut s, "move_in_diagram", json!({"diagram": g, "element": a, "x": 100, "y": 100})).unwrap();
    ask(&mut s, "move_in_diagram", json!({"diagram": g, "element": b, "x": 100, "y": 220})).unwrap();
    let old = rect_of(&mut s, g, a);
    let at: Vec<Value> = (0..9).map(|i| json!({"name": format!("atributo_{i}"), "type": "String"})).collect();
    ask(&mut s, "update_element", json!({"id": a, "attributes": at})).unwrap();
    let (x, y) = (rect_of(&mut s, g, a), rect_of(&mut s, g, b));
    assert!(x.height() > old.height() + 80.0 && x.bottom() < y.top(), "{x:?} {y:?}");
    let u = Ui::new();
    let svg = report::diagram_scene(&u.ctx, &s.m, &s.m.diagrams[&g]).to_svg("D");
    for i in 0..9 { assert!(svg.contains(&format!("atributo_{i}")), "se ve el atributo {i}") }
    // Un diagrama dañado antes de este arreglo se corrige al ordenarlo.
    s.m.diagrams.get_mut(&g).unwrap().nodes.iter_mut().for_each(|n| n.h = 40.0);
    std::fs::write(s.path.as_ref().unwrap(), s.m.to_json()).unwrap();
    ask(&mut s, "arrange_diagram", json!({"id": g})).unwrap();
    assert_eq!(rect_of(&mut s, g, a).height(), x.height());
    // Con el diagrama bloqueado no se toca, pero se avisa.
    lock(&mut s, g);
    let r = s.call("update_element", &json!({"id": b, "attributes": at})).unwrap();
    assert!(r.len() == 2 && r[1]["text"].as_str().unwrap().contains("locked"));
    std::fs::remove_dir_all(&d).unwrap();
}
#[test]
fn lines_go_around_boxes() {
    // Ningún tramo toca una caja ajena, en cuadrículas de varias medidas y con todas las parejas.
    let u = Ui::new();
    let size = App::sizer(&u.ctx);
    for n in [3usize, 6, 9, 12] {
        let mut m = Model::new("x");
        let r = m.root();
        let v: Vec<Id> = (0..n).map(|i| { let e = m.add_element("Class", &format!("C{i}"), r); m.elements.get_mut(&e).unwrap().attrs = vec![Attribute { name: "a".into(), ..Default::default() }; i % 4]; e }).collect();
        for i in 0..n { for j in 0..i { m.add_connector("Composition", v[i], v[j]); } }
        let d = codegen::diagram_for(&mut m, &v, r, "D", "Class", &size);
        for st in [layout::Style::Grid, layout::Style::Layers, layout::Style::LayersH, layout::Style::Circle] {
            layout::arrange(&mut m, d, st);
            let g = &m.diagrams[&d];
            let idx = crate::shapes::index(g);
            for l in &g.links {
                let c = &m.connectors[&l.conn];
                let p = crate::shapes::path(&m, g, &idx, l).unwrap();
                for o in g.nodes.iter().filter(|o| o.el != c.src && o.el != c.dst) { assert!(!crate::route::crosses(&p, crate::shapes::node_rect(o)), "{n} cajas: {} → {} pasa por {}: {p:?}", m.name_of(c.src), m.name_of(c.dst), m.name_of(o.el)) }
                assert!(p.windows(2).all(|w| (w[0].x - w[1].x).abs() < 0.2 || (w[0].y - w[1].y).abs() < 0.2), "{p:?}");
                for (e, q) in [(c.src, p[0]), (c.dst, *p.last().unwrap())] { let r = crate::shapes::node_rect(idx[&e]); assert!(r.expand(0.5).contains(q) && !r.shrink(0.5).contains(q), "sale del borde") }
            }
        }
    }
}
#[test]
fn locks_cannot_be_avoided() {
    let d = scratch("candados");
    let mut s = server(&d);
    let p = id_of(ask(&mut s, "create_package", json!({"name": "P"})));
    let q = id_of(ask(&mut s, "create_package", json!({"name": "Q", "parent": p})));
    let a = id_of(ask(&mut s, "create_element", json!({"type": "Class", "name": "Fijo", "package": q})));
    let b = class(&mut s, "Libre");
    let c = class(&mut s, "Otro");
    let g = id_of(ask(&mut s, "create_diagram", json!({"type": "Class", "name": "D", "elements": [a, b]})));
    let l = id_of(ask(&mut s, "connect", json!({"type": "Association", "source": a, "target": b})));
    lock(&mut s, a);
    let e = ask(&mut s, "delete_item", json!({"id": p})).unwrap_err();
    assert!(e.contains("Fijo"), "{e}");
    assert!(s.m.elements.contains_key(&a) && s.m.packages.contains_key(&p));
    for (t, x) in [("connect", json!({"type": "Association", "source": a, "target": c})), ("connect", json!({"type": "Association", "source": c, "target": a})), ("update_relation", json!({"id": l, "name": "x"})), ("delete_item", json!({"id": l})), ("update_element", json!({"id": a, "name": "x"})), ("run_script", json!({"code": "modelo.relacionar('Association', modelo.buscar('Fijo'), modelo.buscar('Otro'))"})), ("run_script", json!({"code": "modelo.eliminar(modelo.buscar('P'))"}))] { assert!(ask(&mut s, t, x.clone()).is_err(), "{t} {x}") }
    lock(&mut s, g);
    ask(&mut s, "project_info", json!({})).unwrap();
    let before = s.m.clone();
    let r = id_of(ask(&mut s, "create_element", json!({"type": "Requirement", "name": "R"})));
    for (t, x) in [("arrange_diagram", json!({"id": g})), ("add_to_diagram", json!({"diagram": g, "elements": [c]})), ("remove_from_diagram", json!({"diagram": g, "elements": [b]})), ("move_in_diagram", json!({"diagram": g, "element": b, "x": 1})), ("update_diagram", json!({"id": g, "name": "x"})), ("delete_item", json!({"id": g})), ("delete_item", json!({"id": b})), ("add_requirement_link", json!({"element": a, "requirement": r}))] { let e = ask(&mut s, t, x.clone()).expect_err(t); assert!(e.contains("locked"), "{t}: {e}") }
    assert_eq!(s.m.diagrams[&g], before.diagrams[&g]);
    lock(&mut s, q);
    for (t, x) in [("create_element", json!({"type": "Class", "name": "x", "package": q})), ("create_package", json!({"name": "x", "parent": q})), ("create_diagram", json!({"type": "Class", "name": "x", "package": q})), ("import_sql", json!({"sql": "CREATE TABLE x (id INTEGER);", "package": q})), ("update_element", json!({"id": c, "package": q})), ("update_package", json!({"id": q, "name": "x"})), ("run_script", json!({"code": "modelo.crearElemento('Class', 'x', modelo.buscar('Q'))"}))] { assert!(ask(&mut s, t, x).is_err(), "{t}") }
    std::fs::remove_dir_all(&d).unwrap();
}
#[test]
fn scripts_leave_visible_boxes() {
    let d = scratch("guiones");
    let mut s = server(&d);
    ask(&mut s, "run_script", json!({"code": "const p=modelo.raiz();const d=modelo.crearDiagrama('Class','G',p);const v=['A','B'].map((n,i)=>{const c=modelo.crearElemento('Class',n,p);modelo.atributo(c,'uno','String');modelo.mostrar(d,c,50+i*300,60);return c});modelo.relacionar('Association',v[0],v[1])"})).unwrap();
    let g = s.m.diagrams.values().next().unwrap();
    assert!(g.nodes.len() == 2 && g.nodes.iter().all(|n| n.w > 100.0 && n.h > 40.0) && g.links.len() == 1, "{g:?}");
    // Un proyecto que ya tenía cajas sin tamaño se ve bien al abrirlo.
    let mut m = s.m.clone();
    m.diagrams.values_mut().for_each(|g| g.nodes.iter_mut().for_each(|n| (n.w, n.h) = (0.0, 0.0)));
    let f = d.join("viejo.dgm");
    std::fs::write(&f, m.to_json()).unwrap();
    let mut s = mcp::Server::new(Some(f));
    assert!(s.m.diagrams.values().all(|g| g.nodes.iter().all(|n| n.w > 100.0 && n.h > 40.0)));
    assert!(ask(&mut s, "project_info", json!({})).unwrap()["warning"].is_null());
    std::fs::remove_dir_all(&d).unwrap();
}
#[test]
fn sequence_keeps_notes_and_shows_their_links() {
    let d = scratch("secuencia");
    let mut s = server(&d);
    let mut el = |t: &str, n: &str| id_of(ask(&mut s, "create_element", json!({"type": t, "name": n, "notes": "texto"})));
    let (a, b, n) = (el("Lifeline", "Ana"), el("Lifeline", "Tienda"), el("Note", ""));
    let g = id_of(ask(&mut s, "create_diagram", json!({"type": "Sequence", "name": "S", "elements": [a, b, n]})));
    let h = rect_of(&mut s, g, n).height();
    let ms: Vec<u64> = (0..12).map(|i| id_of(ask(&mut s, "connect", json!({"type": "Message", "source": a, "target": b, "name": format!("m{i}()"), "diagram": g})))).collect();
    assert_eq!(rect_of(&mut s, g, n).height(), h, "la nota no se estira");
    let end = s.m.connectors.values().map(|c| c.seq_y).fold(0.0, f32::max);
    assert!(rect_of(&mut s, g, a).bottom() > end && rect_of(&mut s, g, b).bottom() > end);
    let l = id_of(ask(&mut s, "connect", json!({"type": "NoteLink", "source": n, "target": a})));
    assert!(s.m.diagrams[&g].links.iter().any(|x| x.conn == l), "el enlace a la nota se ve");
    ask(&mut s, "update_relation", json!({"id": ms[11], "position": 1})).unwrap();
    let mut v: Vec<&Connector> = s.m.connectors.values().filter(|c| c.seq_diagram == g).collect();
    v.sort_by(|a, b| a.seq_y.total_cmp(&b.seq_y));
    assert_eq!((v[0].id, v[1].id, v.len()), (ms[11], ms[0], 12));
    assert!(ask(&mut s, "connect", json!({"type": "Message", "source": a, "target": b})).is_err(), "un mensaje necesita su diagrama");
    std::fs::remove_dir_all(&d).unwrap();
}
#[test]
fn assistant_rejects_wrong_data() {
    let d = scratch("datos");
    let mut s = server(&d);
    let a = class(&mut s, "A");
    let g = id_of(ask(&mut s, "create_diagram", json!({"type": "Class", "name": "D", "elements": [a]})));
    let t = id_of(ask(&mut s, "add_task", json!({"title": "T"})));
    let p = id_of(ask(&mut s, "create_package", json!({"name": "P"})));
    let old = s.m.to_json();
    for (t, x) in [
        ("create_element", json!({"type": "Class", "name": ""})), ("create_element", json!({"type": "Class", "name": "  "})), ("create_element", json!({"type": "Class"})), ("create_package", json!({"name": ""})), ("create_diagram", json!({"type": "Class", "name": ""})), ("update_element", json!({"id": a, "name": ""})), ("update_diagram", json!({"id": g, "name": ""})), ("update_package", json!({"id": p, "name": " "})), ("add_task", json!({"title": ""})),
        ("update_element", json!({"id": a, "status": "Inventado"})), ("update_element", json!({"id": a, "priority": "Urgentísima"})), ("arrange_diagram", json!({"id": g, "style": "espiral"})), ("add_task", json!({"title": "x", "kind": "Nada"})), ("update_task", json!({"id": t, "state": "Nada"})), ("update_task", json!({"id": t, "percent": 101})), ("diagram_to_text", json!({"id": g, "format": "nada"})), ("search", json!({"text": "", "type": "Nada"})), ("list_types", json!({"diagram_type": "Nada"})),
        ("add_to_diagram", json!({"diagram": g, "elements": [99999]})), ("create_diagram", json!({"type": "Class", "name": "x", "elements": [a, 99999]})), ("transform", json!({"target": "Java", "elements": [99999]})), ("add_task", json!({"title": "x", "element": 99999})), ("create_element", json!({"type": "Class", "name": "x", "package": 99999})), ("create_element", json!({"type": "Class", "name": "x", "package": "raíz"})), ("create_element", json!({"type": "Class", "name": "x", "diagram": 99999})), ("update_package", json!({"id": p, "parent": p})), ("move_in_diagram", json!({"diagram": g, "element": 99999, "x": 1})),
        ("update_element", json!({"id": a, "attributes": [{"name": ""}]})), ("update_element", json!({"id": a, "attributes": [{"name": "x", "visibility": "secreta"}]})), ("update_element", json!({"id": a, "attributes": [{"name": "x", "tipo": "y"}]})), ("update_element", json!({"id": a, "attributes": "x"})), ("update_element", json!({"id": a, "nombre": "x"})), ("add_requirement_link", json!({"element": a, "requirement": a})), ("import_code", json!({"file_name": "x.rb", "code": "class A end"})),
    ] { assert!(ask(&mut s, t, x.clone()).is_err(), "{t} {x}") }
    assert_eq!(s.m.to_json(), old, "un error no cambia nada");
    assert!(ask(&mut s, "import_code", json!({"file_name": "x.rb", "code": "x"})).unwrap_err().contains(".java"));
    // Lo que se dibuja sin nombre sí puede no tenerlo.
    for k in ["Note", "Initial", "Decision"] { ask(&mut s, "create_element", json!({"type": k, "name": ""})).unwrap(); }
    std::fs::remove_dir_all(&d).unwrap();
}
#[test]
fn missing_file_is_told_at_once() {
    let d = scratch("falta");
    let mut s = mcp::Server::new(Some(d.join("no-existe.dgm")));
    let r = s.handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}})).unwrap();
    assert!(r["result"]["instructions"].as_str().unwrap().contains("no-existe.dgm"));
    assert!(ask(&mut s, "project_info", json!({})).unwrap()["warning"].as_str().unwrap().contains("no-existe.dgm"));
    assert!(ask(&mut s, "create_package", json!({"name": "x"})).unwrap_err().contains("no-existe.dgm"), "no se cambia algo que se perdería");
    ask(&mut s, "new_project", json!({"path": d.join("si.dgm"), "name": "Sí"})).unwrap();
    ask(&mut s, "create_package", json!({"name": "x"})).unwrap();
    assert!(ask(&mut s, "project_info", json!({})).unwrap()["warning"].is_null());
    let mut s = mcp::Server::new(None);
    assert!(ask(&mut s, "project_info", json!({})).unwrap()["warning"].as_str().unwrap().contains("memory"));
    std::fs::remove_dir_all(&d).unwrap();
}
/// Lee un archivo y lo resume: «Clase(-atributo: Tipo; +operación(param: Tipo): Tipo)» y las relaciones.
fn read_code(file: &str, src: &str) -> String {
    let mut m = Model::new("x");
    let r = m.root();
    let v = codegen::import_code(&mut m, &[(file.into(), src.into())], r);
    let mut o: Vec<String> = v.iter().map(|i| { let e = &m.elements[i]; format!("{}{} {}({})", if e.is_abstract { "abstract " } else { "" }, e.kind, e.name, e.attrs.iter().map(|a| format!("{}{}{}", a.vis.sign(), a.name, if a.ty.is_empty() { String::new() } else { format!(": {}", a.ty) })).chain(e.ops.iter().map(|o| format!("{}{}", o.vis.sign(), o.signature()))).collect::<Vec<_>>().join("; ")) }).collect();
    let mut c: Vec<String> = m.connectors.values().filter(|c| c.kind != "DirectedAssociation").map(|c| format!("{} {}>{}", c.kind, m.name_of(c.src), m.name_of(c.dst))).collect();
    c.sort();
    o.extend(c);
    o.join("\n")
}
#[test]
fn reads_handwritten_kotlin() {
    assert_eq!(read_code("a.kt", r#"
package tienda // comentario { raro
import java.util.*
interface Pagable { fun pagar(monto: Double): Boolean; val moneda: String }
enum class Estado(val texto: String) { ABIERTO("a"), CERRADO("c"); fun esFinal() = this == CERRADO }
data class Punto(val x: Int, val y: Int = 0)
@Entity(name = "x")
abstract class Base(protected val id: Long, nombre: String)
class Pedido(
    val numero: Int,
    private var total: Double = 0.0,
) : Base(1, "x"), Pagable {
    private val lineas: MutableList<Map<String, Punto>> = mutableListOf()
    var estado = Estado.ABIERTO
        private set
    override val moneda: String
        get() = "USD"
    init { println("hola }") }
    override fun pagar(monto: Double): Boolean {
        if (monto > 0) { return true }
        return false
    }
    fun <T> buscar(clave: T, f: (Int) -> String): List<T>? = emptyList<T>()
        .filter { true }
    internal suspend fun enviar() = Unit
    companion object { const val MAX = 10; fun crear(): Pedido = Pedido(1) }
}
fun suelta(a: Int) {}
"#), "Interface Pagable(+moneda: String; +pagar(monto: Double): Boolean)\nEnumeration Estado(+ABIERTO; +CERRADO; +esFinal())\nClass Punto(+x: Int; +y: Int)\nabstract Class Base(#id: Long)\nClass Pedido(+numero: Int; -total: Double; -lineas: MutableList<Map<String, Punto>>; +estado: Estado; +moneda: String; +MAX: Int; +pagar(monto: Double): Boolean; +buscar(clave: T, f: (Int) -> String): List<T>?; ~enviar(); +crear(): Pedido)\nGeneralization Pedido>Base\nRealization Pedido>Pagable");
}
#[test]
fn reads_handwritten_go() {
    assert_eq!(read_code("a.go", r#"
package tienda
import "fmt"
type Estado int
const (
	EstadoAbierto Estado = iota
	EstadoCerrado
)
type (
	Pagable interface {
		Pagar(monto float64) (bool, error)
	}
	Base struct { ID int64 `json:"id"` }
)
// Pedido { no confunde
type Pedido struct {
	Base
	Numero, Anio int
	total  float64 `json:"total"`
	Lineas []*Linea
	datos  map[string]int
	aviso  func(int) error
}
type Linea struct{ Cantidad int }
func (p *Pedido) Pagar(monto float64) (bool, error) {
	if monto > 0 { return true, nil }
	fmt.Println("}")
	return false, nil
}
func (p Pedido) sumar(a, b int, nombre string) int { return a + b }
func suelta() {}
"#), "Interface Pagable(+Pagar(monto: float64): bool, error)\nClass Base(+ID: int64)\nClass Pedido(+Numero: int; +Anio: int; -total: float64; +Lineas: []*Linea; -datos: map[string]int; -aviso: func(int)error; +Pagar(monto: float64): bool, error; -sumar(a: int, b: int, nombre: string): int)\nClass Linea(+Cantidad: int)\nEnumeration Estado(+Abierto; +Cerrado)\nGeneralization Pedido>Base\nRealization Pedido>Pagable");
}
#[test]
fn reads_handwritten_rust() {
    assert_eq!(read_code("a.rs", r#"
use std::collections::HashMap;
#[derive(Debug, Clone)]
pub enum Estado { Abierto, Cerrado { motivo: String }, Otro(u8) }
pub trait Pagable: Clone { fn pagar(&mut self, monto: f64) -> Result<bool, String>; fn nombre(&self) -> &'static str { "{" } }
/// Pedido
#[derive(Debug)]
pub struct Pedido<'a, T: Clone> where T: Copy {
    pub numero: u32,
    pub(crate) datos: HashMap<String, Vec<T>>,
    letra: char,
    #[serde(skip)]
    texto: &'a str,
}
pub struct Par(pub i32, String);
struct Vacio;
impl<'a, T: Clone> Pedido<'a, T> where T: Copy {
    pub fn new(numero: u32) -> Self { let c = '{'; Self { numero } }
    fn sumar(&self, a: i32, mut b: i32) -> i32 { a + b }
}
impl<'a, T: Clone> Pagable for Pedido<'a, T> { fn pagar(&mut self, monto: f64) -> Result<bool, String> { Ok(true) } }
#[cfg(test)]
mod tests { struct No; }
"#), "Enumeration Estado(+Abierto; +Cerrado; +Otro)\nInterface Pagable(+pagar(monto: f64): Result<bool, String>; +nombre(): &str)\nClass Pedido(+numero: u32; ~datos: HashMap<String, Vec<T>>; -letra: char; -texto: &str; +new(numero: u32): Self; -sumar(a: i32, b: i32): i32; +pagar(monto: f64): Result<bool, String>)\nClass Par(+campo1: i32; -campo2: String)\nClass Vacio()\nRealization Pedido>Pagable");
}
#[test]
fn reads_handwritten_basic() {
    assert_eq!(read_code("a.vb", r#"
Imports System
Namespace Tienda
Public Enum Estado
    Abierto = 1 ' Class falsa
    Cerrado
End Enum
Public Interface IPagable
    Function Pagar(ByVal monto As Decimal) As Boolean
    ReadOnly Property Moneda As String
End Interface
<Serializable()>
Public MustInherit Class Base
    Protected id As Long
    Public MustOverride Sub Guardar()
End Class
Public Class Pedido
    Inherits Base
    Implements IPagable
    Private _total As Decimal = 0D, _nota As String
    Dim lineas As New List(Of String)
    Public Const Max As Integer = 10
    Public Property Numero As Integer
    Public Property Total() As Decimal
        Get
            Return _total
        End Get
        Set(ByVal value As Decimal)
            _total = value
        End Set
    End Property
    Public ReadOnly Property Moneda As String Implements IPagable.Moneda
        Get
            Return "Class X"
        End Get
    End Property
    Public Sub New(numero As Integer)
        Dim x As Integer = 1
    End Sub
    Public Function Pagar(ByVal monto As Decimal, _
        Optional nota As String = "a, b") As Boolean Implements IPagable.Pagar
        If monto > 0 Then
            Return True
        End If
    End Function
    Friend Shared Sub Limpiar()
    End Sub
    Public Overrides Sub Guardar()
    End Sub
End Class
End Namespace
"#), "Enumeration Estado(+Abierto; +Cerrado)\nInterface IPagable(+Moneda: String; +Pagar(monto: Decimal): Boolean)\nabstract Class Base(#id: Long; +Guardar())\nClass Pedido(-_total: Decimal; -_nota: String; -lineas: List(Of String); +Max: Integer; +Numero: Integer; +Total: Decimal; +Moneda: String; +Pagar(monto: Decimal, nota: String): Boolean; ~Limpiar(); +Guardar())\nGeneralization Pedido>Base\nRealization Pedido>IPagable");
}
#[test]
fn reads_handwritten_delphi() {
    assert_eq!(read_code("a.pas", r#"
unit Tienda;
interface
uses SysUtils, Classes;
const Max = 10;
type
  TPedido = class; { adelantada }
  TEstado = (Abierto, Cerrado);
  IPagable = interface(IInterface)
    ['{11111111-1111-1111-1111-111111111111}']
    function Pagar(const Monto: Currency): Boolean;
  end;
  TBase = class abstract(TObject)
  protected
    FId: Int64;
    procedure Guardar; virtual; abstract;
  end;
  TPedido = class(TBase, IPagable)
  private
    FTotal, FDescuento: Currency;
    FLineas: TList<TPedido>;
    function GetTotal: Currency;
  public
    Estado: TEstado;
    constructor Create(ANumero: Integer);
    destructor Destroy; override;
    procedure Guardar; override;
    function Pagar(const Monto: Currency): Boolean; overload;
    class procedure Limpiar(A, B: Integer; var C: string); static;
    property Total: Currency read GetTotal write FTotal;
    property Items[Indice: Integer]: string read GetItem; default;
  end;
  TPunto = packed record X, Y: Integer; end;
  TAviso = procedure(Sender: TObject) of object;
var Unico: TPedido;
implementation
type TOculto = class end;
end.
"#), "Enumeration Estado(+Abierto; +Cerrado)\nInterface IPagable(+Pagar(Monto: Currency): Boolean)\nabstract Class Base(#FId: Int64; #Guardar())\nClass Pedido(-FDescuento: Currency; -FLineas: TList<Pedido>; +Estado: Estado; +Total: Currency; +Items: string; -GetTotal(): Currency; +Guardar(); +Pagar(Monto: Currency): Boolean; +Limpiar(A: Integer, B: Integer, C: string))\nClass Punto(+X: Integer; +Y: Integer)\nGeneralization Pedido>Base\nRealization Pedido>IPagable");
}
#[test]
fn broken_code_does_not_hang() {
    let good = ["class A(val b: Int { fun c(", "type A struct { b int\nfunc (", "pub struct A<T { b: Vec<", "Public Class A\nPublic Sub B(", "type TA = class(TB private F: ("];
    for x in codegen::SOURCES { for g in good { for n in 0..=g.len() { let mut m = Model::new("x"); let r = m.root(); codegen::import_code(&mut m, &[(format!("a.{x}"), g[..n].to_string())], r); } } }
}
#[test]
fn different_lines_do_not_overlap() {
    // El caso del informe: seis clases en rejilla. Dos relaciones distintas no comparten tramo.
    let u = Ui::new();
    let mut m = Model::new("x");
    let r = m.root();
    let v: Vec<Id> = (0..6).map(|i| m.add_element("Class", &format!("C{i}"), r)).collect();
    for (k, a, b) in [("Association", 0, 1), ("Composition", 3, 1), ("DirectedAssociation", 3, 2), ("Association", 4, 5), ("Dependency", 5, 0), ("Usage", 4, 1)] { m.add_connector(k, v[a], v[b]); }
    let d = codegen::diagram_for(&mut m, &v, r, "D", "Class", App::sizer(&u.ctx));
    for st in [layout::Style::Grid, layout::Style::Layers, layout::Style::LayersH, layout::Style::Circle] {
        layout::arrange(&mut m, d, st);
        let g = &m.diagrams[&d];
        let idx = crate::shapes::index(g);
        let p: Vec<_> = g.links.iter().map(|l| (l.conn, crate::shapes::path(&m, g, &idx, l).unwrap())).collect();
        for i in 0..p.len() { for j in 0..i { let c = crate::route::clash(&p[i].1, &p[j].1); assert!(c < 1.0, "{} y {}: {c}\n{:?}\n{:?}", m.connectors[&p[i].0].kind, m.connectors[&p[j].0].kind, p[i].1, p[j].1) } }
    }
}
#[test]
fn big_diagrams_draw_fast() {
    let u = Ui::new();
    for (n, k) in [(40u64, 60u64), (150, 300)] {
        let mut m = Model::new("x");
        let r = m.root();
        let v: Vec<Id> = (0..n).map(|i| m.add_element("Class", &format!("C{i}"), r)).collect();
        for i in 0..k { let (a, b) = ((i * 7919) % n, (i * 104729 + 13) % n); if a != b { m.add_connector(if i % 2 == 0 { "Association" } else { "Dependency" }, v[a as usize], v[b as usize]); } }
        let d = codegen::diagram_for(&mut m, &v, r, "D", "Class", App::sizer(&u.ctx));
        layout::arrange(&mut m, d, layout::Style::Grid);
        let t = std::time::Instant::now();
        report::diagram_scene(&u.ctx, &m, &m.diagrams[&d]);
        let one = t.elapsed();
        let t = std::time::Instant::now();
        report::diagram_scene(&u.ctx, &m, &m.diagrams[&d]);
        println!("{n} cajas, {k} líneas: {one:?} la primera vez, {:?} después", t.elapsed());
        assert!(one.as_secs() < 8, "{one:?}");
    }
}
#[test]
fn window_and_assistant_share_a_project() {
    let d = scratch("juntos");
    let mut s = server(&d);
    let (a, b) = (class(&mut s, "Pedido"), class(&mut s, "Cliente"));
    let g = id_of(ask(&mut s, "create_diagram", json!({"type": "Class", "name": "D", "elements": [a, b]})));
    let mut u = Ui::new();
    u.app.open_path(s.path.clone().unwrap());
    // La ventana tiene un cambio sin guardar mientras el asistente escribe.
    u.app.m.elements.get_mut(&b).unwrap().notes = "de la ventana".into();
    u.app.dirty = true;
    ask(&mut s, "update_element", json!({"id": a, "attributes": [{"name": "uno"}, {"name": "dos"}, {"name": "tres"}, {"name": "cuatro"}]})).unwrap();
    let t = id_of(ask(&mut s, "create_element", json!({"type": "Class", "name": "Nuevo", "diagram": g})));
    u.app.sync();
    assert_eq!((u.app.m.elements[&a].attrs.len(), u.app.m.elements[&b].notes.as_str()), (4, "de la ventana"));
    assert!(u.app.m.elements.contains_key(&t) && u.app.m.diagrams[&g] == s.m.diagrams[&g]);
    let ctx = u.ctx.clone();
    u.app.run(&ctx, Act::Save);
    assert_eq!(ask(&mut s, "get_element", json!({"id": b})).unwrap()["notes"], "de la ventana");
    assert!(ask(&mut s, "get_element", json!({"id": t})).is_ok());
    std::fs::remove_dir_all(&d).unwrap();
}
