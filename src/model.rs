//! El modelo: paquetes, elementos, conectores, diagramas y datos de gestión.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

pub type Id = u64;

#[derive(Clone, Serialize, Deserialize, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Attribute {
    pub name: String,
    pub ty: String,
    pub vis: Vis,
    pub default: String,
    pub is_static: bool,
    /// Clave primaria, no nulo y único solo se usan en tablas.
    pub pk: bool,
    pub not_null: bool,
    pub unique: bool,
    pub notes: String,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Param {
    pub name: String,
    pub ty: String,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Operation {
    pub name: String,
    pub ret: String,
    pub params: Vec<Param>,
    pub vis: Vis,
    pub is_static: bool,
    pub is_abstract: bool,
    pub notes: String,
}

impl Operation {
    pub fn signature(&self) -> String {
        let p: Vec<String> = self
            .params
            .iter()
            .map(|p| if p.ty.is_empty() { p.name.clone() } else { format!("{}: {}", p.name, p.ty) })
            .collect();
        let r = if self.ret.is_empty() { String::new() } else { format!(": {}", self.ret) };
        format!("{}({}){}", self.name, p.join(", "), r)
    }
    pub fn params_text(&self) -> String {
        self.params
            .iter()
            .map(|p| if p.ty.is_empty() { p.name.clone() } else { format!("{}: {}", p.name, p.ty) })
            .collect::<Vec<_>>()
            .join(", ")
    }
    pub fn parse_params(s: &str) -> Vec<Param> {
        s.split(',')
            .map(|x| x.trim())
            .filter(|x| !x.is_empty())
            .map(|x| match x.split_once(':') {
                Some((n, t)) => Param { name: n.trim().into(), ty: t.trim().into() },
                None => Param { name: x.into(), ty: String::new() },
            })
            .collect()
    }
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default, Debug)]
pub enum Vis {
    #[default]
    Public,
    Private,
    Protected,
    Package,
}
impl Vis {
    pub const ALL: [Vis; 4] = [Vis::Public, Vis::Private, Vis::Protected, Vis::Package];
    pub fn sign(self) -> &'static str {
        match self { Vis::Public => "+", Vis::Private => "-", Vis::Protected => "#", Vis::Package => "~" }
    }
    pub fn label(self) -> &'static str {
        match self { Vis::Public => "Público", Vis::Private => "Privado", Vis::Protected => "Protegido", Vis::Package => "Paquete" }
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Rule { pub name: String, pub kind: String, pub state: String, pub text: String }
#[derive(Clone, Serialize, Deserialize, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Step { pub system: bool, pub text: String, pub branch: String }
#[derive(Clone, Serialize, Deserialize, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Scenario { pub name: String, pub kind: String, pub steps: Vec<Step> }
#[derive(Clone, Serialize, Deserialize, PartialEq, Default, Debug)]
#[serde(default)]
pub struct LinkedFile { pub name: String, pub path: String }
#[derive(Clone, Serialize, Deserialize, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Comment { pub who: String, pub when: String, pub text: String, pub review: bool, pub done: bool }
/// Tabla de decisión: entradas, salidas y una fila de condiciones por regla.
#[derive(Clone, Serialize, Deserialize, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Decision { pub inputs: Vec<String>, pub outputs: Vec<String>, pub rows: Vec<Vec<String>>, pub all: bool }
#[derive(Clone, Serialize, Deserialize, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Audit { pub when: String, pub who: String, pub action: String, pub kind: String, pub name: String }
/// Estereotipo propio: aparece en las herramientas como un tipo más.
#[derive(Clone, Serialize, Deserialize, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Stereo { pub name: String, pub base: String, pub fill: [u8; 3], pub tags: String }
#[derive(Clone, Serialize, Deserialize, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Template { pub name: String, pub ext: String, pub body: String }
#[derive(Clone, Serialize, Deserialize, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Script { pub name: String, pub body: String }
#[derive(Clone, Serialize, Deserialize, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Person { pub name: String, pub role: String, pub hours: f32 }
#[derive(Clone, Serialize, Deserialize, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Command { pub name: String, pub line: String, pub dir: String }
#[derive(Clone, Serialize, Deserialize, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Work { pub min: f32, pub max: f32, pub cost: f32, pub people: u32, pub chance: f32 }

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Element {
    pub id: Id,
    pub kind: String,
    pub name: String,
    pub stereotype: String,
    pub parent: Id,
    pub notes: String,
    pub is_abstract: bool,
    pub attrs: Vec<Attribute>,
    pub ops: Vec<Operation>,
    pub tags: Vec<(String, String)>,
    pub status: String,
    pub priority: String,
    pub author: String,
    pub version: String,
    pub phase: String,
    pub difficulty: String,
    pub language: String,
    /// Color de relleno propio del elemento.
    pub fill: Option<[u8; 3]>,
    pub alias: String,
    pub keywords: String,
    pub locked: bool,
    /// Documento propio del elemento, aparte de sus notas.
    pub doc: String,
    pub rules: Vec<Rule>,
    pub scenarios: Vec<Scenario>,
    pub files: Vec<LinkedFile>,
    pub talk: Vec<Comment>,
    pub decision: Option<Decision>,
}
impl Default for Element {
    fn default() -> Self {
        Element {
            id: 0, kind: "Class".into(), name: String::new(), stereotype: String::new(), parent: 0, notes: String::new(),
            is_abstract: false, attrs: vec![], ops: vec![], tags: vec![], status: "Propuesto".into(), priority: "Media".into(),
            author: String::new(), version: "1.0".into(), phase: "1.0".into(), difficulty: "Media".into(), language: "Java".into(), fill: None,
            alias: String::new(), keywords: String::new(), locked: false, doc: String::new(), rules: vec![], scenarios: vec![], files: vec![], talk: vec![], decision: None,
        }
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Package {
    pub id: Id,
    pub name: String,
    pub parent: Id,
    pub notes: String,
    pub locked: bool,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Connector {
    pub id: Id,
    pub kind: String,
    pub name: String,
    pub stereotype: String,
    pub src: Id,
    pub dst: Id,
    pub src_mult: String,
    pub dst_mult: String,
    pub src_role: String,
    pub dst_role: String,
    /// Condición de una transición o de un flujo.
    pub guard: String,
    /// Código que se ejecuta al recorrer la relación durante una simulación.
    pub effect: String,
    pub notes: String,
    /// Orden del mensaje en un diagrama de secuencia (solo ahí) y diagrama al que pertenece.
    pub seq_diagram: Id,
    pub seq_y: f32,
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Default, Debug)]
pub enum Route {
    #[default]
    Direct,
    Ortho,
    Curve,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Node {
    pub el: Id,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub hide_attrs: bool,
    pub hide_ops: bool,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Default, Debug)]
#[serde(default)]
pub struct LinkView {
    pub conn: Id,
    pub route: Route,
    pub bends: Vec<(f32, f32)>,
    pub hidden: bool,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Diagram {
    pub id: Id,
    pub name: String,
    pub kind: String,
    pub parent: Id,
    pub notes: String,
    pub nodes: Vec<Node>,
    pub links: Vec<LinkView>,
    pub locked: bool,
    /// Trazo a mano, para bocetos.
    pub hand: bool,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Task {
    pub id: Id,
    pub title: String,
    pub kind: String,
    pub state: String,
    pub owner: String,
    pub priority: String,
    pub percent: u8,
    pub element: Id,
    /// Día de inicio relativo al comienzo del proyecto y duración en días.
    pub start: i32,
    pub days: i32,
    pub notes: String,
}
impl Default for Task {
    fn default() -> Self {
        Task {
            id: 0, title: String::new(), kind: "Tarea".into(), state: "Pendiente".into(), owner: String::new(),
            priority: "Media".into(), percent: 0, element: 0, start: 0, days: 5, notes: String::new(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct TestCase {
    pub id: Id,
    pub element: Id,
    pub name: String,
    pub class: String,
    pub input: String,
    pub expected: String,
    pub result: String,
}
impl Default for TestCase {
    fn default() -> Self {
        TestCase { id: 0, element: 0, name: String::new(), class: "Unidad".into(), input: String::new(), expected: String::new(), result: "Sin ejecutar".into() }
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Term {
    pub term: String,
    pub meaning: String,
}

#[derive(Clone, Serialize, Deserialize, Default, Debug)]
#[serde(default)]
pub struct Baseline {
    pub name: String,
    pub when: String,
    /// Copia del modelo en ese momento, como texto.
    pub data: String,
}

#[derive(Clone, Serialize, Deserialize, Default, Debug)]
#[serde(default)]
pub struct Model {
    pub format: u32,
    pub name: String,
    pub author: String,
    pub next: Id,
    pub packages: BTreeMap<Id, Package>,
    pub elements: BTreeMap<Id, Element>,
    pub connectors: BTreeMap<Id, Connector>,
    pub diagrams: BTreeMap<Id, Diagram>,
    pub tasks: Vec<Task>,
    pub tests: Vec<TestCase>,
    pub glossary: Vec<Term>,
    pub baselines: Vec<Baseline>,
    pub audit_on: bool,
    pub audit: Vec<Audit>,
    pub stereos: Vec<Stereo>,
    pub templates: Vec<Template>,
    pub scripts: Vec<Script>,
    pub people: Vec<Person>,
    pub commands: Vec<Command>,
    pub searches: Vec<Script>,
    pub favorites: Vec<Id>,
    /// Día en que empieza el proyecto (AAAA-MM-DD), para el calendario.
    pub start: String,
    /// Texto que se antepone al nombre de lo nuevo, por tipo: (tipo, prefijo, siguiente número).
    pub counters: Vec<(String, String, u32)>,
    /// Parámetros de la simulación de procesos, por elemento.
    pub process: BTreeMap<Id, Work>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Item {
    Package(Id),
    Element(Id),
    Diagram(Id),
    Connector(Id),
}

impl Model {
    pub fn new(name: &str) -> Model {
        let mut m = Model { format: 1, name: name.into(), next: 1, ..Default::default() };
        m.add_package("Modelo", 0);
        m
    }
    pub fn fresh(&mut self) -> Id {
        self.next += 1;
        self.next
    }
    pub fn root(&self) -> Id {
        self.packages.values().find(|p| p.parent == 0).map(|p| p.id).unwrap_or(0)
    }
    pub fn add_package(&mut self, name: &str, parent: Id) -> Id {
        let id = self.fresh();
        self.packages.insert(id, Package { id, name: name.into(), parent, ..Default::default() });
        id
    }
    pub fn add_element(&mut self, kind: &str, name: &str, parent: Id) -> Id {
        let id = self.fresh();
        let author = self.author.clone();
        // Numeración automática, si la persona la configuró para este tipo.
        let auto = self.counters.iter_mut().find(|c| c.0 == kind && !c.1.is_empty()).map(|c| { c.2 += 1; format!("{}{:03} ", c.1, c.2) }).unwrap_or_default();
        let name = &format!("{auto}{name}");
        self.elements.insert(id, Element { id, kind: kind.into(), name: name.into(), parent, author, ..Default::default() });
        id
    }
    pub fn add_diagram(&mut self, kind: &str, name: &str, parent: Id) -> Id {
        let id = self.fresh();
        self.diagrams.insert(id, Diagram { id, name: name.into(), kind: kind.into(), parent, ..Default::default() });
        id
    }
    pub fn add_connector(&mut self, kind: &str, src: Id, dst: Id) -> Id {
        let id = self.fresh();
        self.connectors.insert(id, Connector { id, kind: kind.into(), src, dst, ..Default::default() });
        id
    }
    pub fn el(&self, id: Id) -> Option<&Element> {
        self.elements.get(&id)
    }
    pub fn name_of(&self, id: Id) -> String {
        if let Some(e) = self.elements.get(&id) {
            if e.name.is_empty() { format!("({})", crate::kinds::label(&e.kind)) } else { e.name.clone() }
        } else if let Some(p) = self.packages.get(&id) {
            p.name.clone()
        } else if let Some(d) = self.diagrams.get(&id) {
            d.name.clone()
        } else {
            String::new()
        }
    }
    /// Paquete que contiene a un elemento, aunque esté anidado en otro.
    pub fn package_of(&self, mut id: Id) -> Id {
        for _ in 0..64 {
            if self.packages.contains_key(&id) { return id }
            match self.elements.get(&id) {
                Some(e) => id = e.parent,
                None => match self.diagrams.get(&id) {
                    Some(d) => id = d.parent,
                    None => return self.root(),
                },
            }
        }
        self.root()
    }
    pub fn path_of(&self, id: Id) -> String {
        let mut v = vec![];
        let mut cur = id;
        for _ in 0..64 {
            let up = if let Some(e) = self.elements.get(&cur) { e.parent }
                else if let Some(p) = self.packages.get(&cur) { p.parent }
                else if let Some(d) = self.diagrams.get(&cur) { d.parent }
                else { break };
            v.push(self.name_of(cur));
            cur = up;
        }
        v.reverse();
        v.join(" › ")
    }
    pub fn unique_name(&self, base: &str) -> String {
        let used: HashSet<&str> = self.elements.values().map(|e| e.name.as_str()).collect();
        for i in 1.. {
            let n = format!("{base}{i}");
            if !used.contains(n.as_str()) { return n }
        }
        base.into()
    }
    /// ¿`id` está dentro de `anc` (o es el mismo)?
    pub fn inside(&self, id: Id, anc: Id) -> bool {
        let mut cur = id;
        for _ in 0..64 {
            if cur == anc { return true }
            if cur == 0 { return false }
            cur = if let Some(p) = self.packages.get(&cur) { p.parent }
                else if let Some(e) = self.elements.get(&cur) { e.parent }
                else if let Some(d) = self.diagrams.get(&cur) { d.parent }
                else { return false };
        }
        false
    }
    pub fn delete(&mut self, item: Item) {
        match item {
            Item::Connector(c) => {
                self.connectors.remove(&c);
                for d in self.diagrams.values_mut() { d.links.retain(|l| l.conn != c) }
            }
            Item::Diagram(d) => {
                self.diagrams.remove(&d);
                self.connectors.retain(|_, c| c.seq_diagram != d);
            }
            Item::Element(e) | Item::Package(e) => {
                let gone: HashSet<Id> = self.elements.keys().chain(self.packages.keys()).chain(self.diagrams.keys())
                    .copied().filter(|i| self.inside(*i, e)).collect();
                self.elements.retain(|i, _| !gone.contains(i));
                self.packages.retain(|i, _| !gone.contains(i));
                self.diagrams.retain(|i, _| !gone.contains(i));
                self.tidy();
            }
        }
    }
    /// Quita referencias a cosas que ya no existen.
    pub fn tidy(&mut self) {
        let ids: HashSet<Id> = self.elements.keys().copied().collect();
        let dias: HashSet<Id> = self.diagrams.keys().copied().collect();
        self.connectors.retain(|_, c| ids.contains(&c.src) && ids.contains(&c.dst) && (c.seq_diagram == 0 || dias.contains(&c.seq_diagram)));
        let con: HashSet<Id> = self.connectors.keys().copied().collect();
        for d in self.diagrams.values_mut() {
            d.nodes.retain(|n| ids.contains(&n.el));
            d.links.retain(|l| con.contains(&l.conn));
        }
        for t in &mut self.tasks { if !ids.contains(&t.element) { t.element = 0 } }
        self.tests.retain(|t| ids.contains(&t.element));
        self.favorites.retain(|f| ids.contains(f) || dias.contains(f) || self.packages.contains_key(f));
        self.process.retain(|k, _| ids.contains(k) || con.contains(k));
    }
    pub fn move_into(&mut self, item: Item, target: Id) -> bool {
        let id = match item { Item::Package(i) | Item::Element(i) | Item::Diagram(i) => i, _ => return false };
        if self.inside(target, id) { return false }
        let to_pkg = self.packages.contains_key(&target);
        match item {
            Item::Package(i) if to_pkg => {
                if self.packages.get(&i).map(|p| p.parent) == Some(0) { return false }
                if let Some(p) = self.packages.get_mut(&i) { p.parent = target }
            }
            Item::Element(i) => if let Some(e) = self.elements.get_mut(&i) { e.parent = target },
            Item::Diagram(i) => if let Some(d) = self.diagrams.get_mut(&i) { d.parent = target },
            _ => return false,
        }
        true
    }
    /// ¿Está protegido, él o alguno de los paquetes que lo contienen?
    pub fn is_locked(&self, id: Id) -> bool {
        let mut cur = id;
        for _ in 0..64 {
            if self.elements.get(&cur).is_some_and(|e| e.locked) || self.packages.get(&cur).is_some_and(|p| p.locked) || self.diagrams.get(&cur).is_some_and(|d| d.locked) { return true }
            cur = if let Some(e) = self.elements.get(&cur) { e.parent } else if let Some(p) = self.packages.get(&cur) { p.parent } else if let Some(d) = self.diagrams.get(&cur) { d.parent } else { return false };
        }
        false
    }
    fn ids(&self) -> impl Iterator<Item = Id> + '_ { self.elements.keys().chain(self.packages.keys()).chain(self.diagrams.keys()).copied() }
    fn parent_of(&self, i: Id) -> Option<Id> { self.elements.get(&i).map(|e| e.parent).or_else(|| self.packages.get(&i).map(|p| p.parent)).or_else(|| self.diagrams.get(&i).map(|d| d.parent)) }
    /// Lo primero que esté bloqueado en `id` o dentro de él.
    pub fn locked_inside(&self, id: Id) -> Option<Id> { self.ids().find(|i| self.is_locked(*i) && self.inside(*i, id)) }
    /// Compara con `after` y devuelve algo bloqueado que se haya cambiado: su contenido, sus relaciones o lo que hay dentro.
    pub fn lock_broken(&self, after: &Model) -> Option<Id> {
        let locked: HashSet<Id> = self.ids().filter(|i| self.is_locked(*i)).collect();
        if locked.is_empty() { return None }
        let same = |i: &Id| self.elements.get(i) == after.elements.get(i) && self.packages.get(i) == after.packages.get(i) && self.diagrams.get(i) == after.diagrams.get(i);
        let mut v: Vec<Id> = locked.iter().copied().filter(|i| !same(i)).collect();
        v.sort();
        if let Some(i) = v.first() { return Some(*i) }
        for k in self.connectors.keys().chain(after.connectors.keys()) {
            let (a, b) = (self.connectors.get(k), after.connectors.get(k));
            if a == b { continue }
            // Al borrar un elemento libre se van también sus relaciones, aunque la otra punta esté bloqueada.
            if let (Some(a), None) = (a, b) { if !after.elements.contains_key(&a.src) || !after.elements.contains_key(&a.dst) || (a.seq_diagram != 0 && !after.diagrams.contains_key(&a.seq_diagram)) { continue } }
            if let Some(i) = a.into_iter().chain(b).flat_map(|c| [c.src, c.dst]).find(|i| locked.contains(i)) { return Some(i) }
        }
        after.ids().filter(|i| after.parent_of(*i) != self.parent_of(*i)).filter_map(|i| after.parent_of(i)).find(|p| locked.contains(p))
    }
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
    pub fn from_json(s: &str) -> Result<Model, String> {
        let mut m: Model = serde_json::from_str(s).map_err(|e| format!("El archivo no es un proyecto válido ({e})"))?;
        if m.packages.is_empty() { m.add_package("Modelo", 0); }
        let top = m.packages.keys().chain(m.elements.keys()).chain(m.connectors.keys()).chain(m.diagrams.keys())
            .copied().chain(m.tasks.iter().map(|t| t.id)).chain(m.tests.iter().map(|t| t.id)).max().unwrap_or(1);
        m.next = m.next.max(top);
        m.tidy();
        Ok(m)
    }
    /// Padres directos por generalización o realización.
    pub fn parents_by(&self, id: Id, kind: &str) -> Vec<Id> {
        self.connectors.values().filter(|c| c.src == id && c.kind == kind).map(|c| c.dst).collect()
    }
    pub fn children_index(&self) -> Children {
        let mut c = Children::default();
        for p in self.packages.values() { c.packages.entry(p.parent).or_default().push(p.id) }
        for e in self.elements.values() { c.elements.entry(e.parent).or_default().push(e.id) }
        for d in self.diagrams.values() { c.diagrams.entry(d.parent).or_default().push(d.id) }
        for v in c.elements.values_mut() { v.sort_by_key(|i| self.elements[i].name.to_lowercase()) }
        c
    }
    /// Une los cambios de dos copias que salieron de la misma base. Devuelve el resultado y los choques.
    /// Si las dos cambiaron lo mismo, gana `mine` y se avisa.
    pub fn merge(base: &Model, mine: &Model, theirs: &Model) -> (Model, Vec<String>) {
        let mut mine = mine.clone();
        // Lo nuevo de cada copia puede usar el mismo número: lo mío recibe números libres.
        let used = |m: &Model| -> HashSet<Id> { m.packages.keys().chain(m.elements.keys()).chain(m.connectors.keys()).chain(m.diagrams.keys()).copied().chain(m.tasks.iter().map(|t| t.id)).chain(m.tests.iter().map(|t| t.id)).collect() };
        let (b, t) = (used(base), used(theirs));
        let mut next = mine.next.max(theirs.next);
        let map: HashMap<Id, Id> = used(&mine).into_iter().filter(|i| !b.contains(i) && t.contains(i)).map(|i| { next += 1; (i, next) }).collect();
        if !map.is_empty() { mine.renumber(&map) }
        let mut out = theirs.clone();
        out.next = next;
        let mut clash = vec![];
        fn join<T: PartialEq + Clone>(b: &BTreeMap<Id, T>, m: &BTreeMap<Id, T>, o: &mut BTreeMap<Id, T>, clash: &mut Vec<String>, name: impl Fn(&T) -> String) {
            for (k, v) in m {
                if b.get(k) == Some(v) { continue }
                // Cambió de mi lado: ¿también del otro?
                if b.contains_key(k) && o.get(k) != b.get(k) && o.get(k) != Some(v) { clash.push(name(v)) }
                o.insert(*k, v.clone());
            }
            for k in b.keys() { if !m.contains_key(k) { o.remove(k); } }
        }
        join(&base.packages, &mine.packages, &mut out.packages, &mut clash, |p| format!("Paquete {}", p.name));
        join(&base.elements, &mine.elements, &mut out.elements, &mut clash, |e| format!("{} {}", crate::kinds::label(&e.kind), e.name));
        join(&base.connectors, &mine.connectors, &mut out.connectors, &mut clash, |c| format!("Relación {}", crate::kinds::conn_label(&c.kind)));
        join(&base.diagrams, &mine.diagrams, &mut out.diagrams, &mut clash, |d| format!("Diagrama {}", d.name));
        join(&base.process, &mine.process, &mut out.process, &mut clash, |_| "Datos de simulación".into());
        fn by_id<T: PartialEq + Clone>(v: &[T], id: impl Fn(&T) -> Id) -> BTreeMap<Id, T> { v.iter().map(|x| (id(x), x.clone())).collect() }
        let mut ts = by_id(&out.tasks, |t| t.id);
        join(&by_id(&base.tasks, |t| t.id), &by_id(&mine.tasks, |t| t.id), &mut ts, &mut clash, |t| format!("Tarea {}", t.title));
        out.tasks = ts.into_values().collect();
        let mut ts = by_id(&out.tests, |t| t.id);
        join(&by_id(&base.tests, |t| t.id), &by_id(&mine.tests, |t| t.id), &mut ts, &mut clash, |t| format!("Prueba {}", t.name));
        out.tests = ts.into_values().collect();
        // Listas sin número propio: se suman mis altas y se quitan mis bajas.
        fn list<T: PartialEq + Clone>(b: &[T], m: &[T], o: &mut Vec<T>) {
            o.retain(|x| !b.contains(x) || m.contains(x));
            for x in m { if !b.contains(x) && !o.contains(x) { o.push(x.clone()) } }
        }
        list(&base.glossary, &mine.glossary, &mut out.glossary);
        list(&base.audit, &mine.audit, &mut out.audit);
        list(&base.stereos, &mine.stereos, &mut out.stereos);
        list(&base.templates, &mine.templates, &mut out.templates);
        list(&base.scripts, &mine.scripts, &mut out.scripts);
        list(&base.people, &mine.people, &mut out.people);
        list(&base.commands, &mine.commands, &mut out.commands);
        list(&base.searches, &mine.searches, &mut out.searches);
        list(&base.favorites, &mine.favorites, &mut out.favorites);
        for x in &mine.baselines { if !out.baselines.iter().any(|y| y.name == x.name && y.when == x.when) && !base.baselines.iter().any(|y| y.name == x.name && y.when == x.when) { out.baselines.push(x.clone()) } }
        if mine.name != base.name { out.name = mine.name.clone() }
        if mine.author != base.author { out.author = mine.author.clone() }
        if mine.start != base.start { out.start = mine.start.clone() }
        if mine.counters != base.counters { out.counters = mine.counters.clone() }
        if mine.audit_on != base.audit_on { out.audit_on = mine.audit_on }
        // Algo que se eliminó de un lado y se usó del otro no puede quedar a medias.
        let root = out.root();
        let keep: HashSet<Id> = out.packages.keys().chain(out.elements.keys()).copied().collect();
        for p in out.packages.values_mut() { if p.parent != 0 && !keep.contains(&p.parent) { p.parent = root } }
        for e in out.elements.values_mut() { if !keep.contains(&e.parent) { e.parent = root } }
        for d in out.diagrams.values_mut() { if !keep.contains(&d.parent) { d.parent = root } }
        out.tidy();
        (out, clash)
    }
    fn renumber(&mut self, map: &HashMap<Id, Id>) {
        let f = |i: &mut Id| if let Some(n) = map.get(i) { *i = *n };
        self.packages = std::mem::take(&mut self.packages).into_values().map(|mut p| { f(&mut p.id); f(&mut p.parent); (p.id, p) }).collect();
        self.elements = std::mem::take(&mut self.elements).into_values().map(|mut p| { f(&mut p.id); f(&mut p.parent); (p.id, p) }).collect();
        self.connectors = std::mem::take(&mut self.connectors).into_values().map(|mut c| { f(&mut c.id); f(&mut c.src); f(&mut c.dst); f(&mut c.seq_diagram); (c.id, c) }).collect();
        self.diagrams = std::mem::take(&mut self.diagrams).into_values().map(|mut d| { f(&mut d.id); f(&mut d.parent); for n in &mut d.nodes { f(&mut n.el) } for l in &mut d.links { f(&mut l.conn) } (d.id, d) }).collect();
        for t in &mut self.tasks { f(&mut t.id); f(&mut t.element) }
        for t in &mut self.tests { f(&mut t.id); f(&mut t.element) }
        for t in &mut self.favorites { f(t) }
        self.process = std::mem::take(&mut self.process).into_iter().map(|(mut k, v)| { f(&mut k); (k, v) }).collect();
    }
    /// Devuelve un solo cambio a como estaba en `old`, buscándolo por tipo y nombre como los muestra `diff`.
    pub fn restore(&mut self, old: &Model, kind: &str, name: &str) -> bool {
        let el = |m: &Model| m.elements.values().filter(|e| crate::kinds::label(&e.kind) == kind && e.name == name).map(|e| e.id).collect::<Vec<_>>();
        let con = |m: &Model| m.connectors.values().filter(|c| crate::kinds::conn_label(&c.kind) == kind && format!("{} → {}", m.name_of(c.src), m.name_of(c.dst)) == name).map(|c| c.id).collect::<Vec<_>>();
        let pk = |m: &Model| m.packages.values().filter(|p| kind == "Paquete" && p.name == name).map(|p| p.id).collect::<Vec<_>>();
        let di = |m: &Model| m.diagrams.values().filter(|p| kind == "Diagrama" && p.name == name).map(|p| p.id).collect::<Vec<_>>();
        let mut hit = false;
        for i in el(self).into_iter().chain(el(old)) { if self.elements.get(&i) != old.elements.get(&i) { hit = true; match old.elements.get(&i) { Some(e) => { self.elements.insert(i, e.clone()); } None => self.delete(Item::Element(i)) } } }
        for i in con(self).into_iter().chain(con(old)) { if self.connectors.get(&i) != old.connectors.get(&i) { hit = true; match old.connectors.get(&i) { Some(e) => { self.connectors.insert(i, e.clone()); } None => self.delete(Item::Connector(i)) } } }
        for i in pk(self).into_iter().chain(pk(old)) { if self.packages.get(&i) != old.packages.get(&i) { hit = true; match old.packages.get(&i) { Some(e) => { self.packages.insert(i, e.clone()); } None => self.delete(Item::Package(i)) } } }
        for i in di(self).into_iter().chain(di(old)) { if self.diagrams.get(&i) != old.diagrams.get(&i) { hit = true; match old.diagrams.get(&i) { Some(e) => { self.diagrams.insert(i, e.clone()); } None => self.delete(Item::Diagram(i)) } } }
        // Si el paquete que lo contenía ya no existe, vuelve al principal.
        let root = self.root();
        let keep: HashSet<Id> = self.packages.keys().chain(self.elements.keys()).copied().collect();
        for e in self.elements.values_mut() { if !keep.contains(&e.parent) { e.parent = root } }
        for p in self.packages.values_mut() { if p.parent != 0 && !keep.contains(&p.parent) { p.parent = root } }
        for d in self.diagrams.values_mut() { if !keep.contains(&d.parent) { d.parent = root } }
        self.tidy();
        hit
    }
    /// Diferencias entre una línea base y el modelo actual: (cambio, tipo, nombre).
    pub fn diff(old: &Model, new: &Model) -> Vec<(&'static str, String, String)> {
        let mut out = vec![];
        fn cmp<T: PartialEq>(out: &mut Vec<(&'static str, String, String)>, a: &BTreeMap<Id, T>, b: &BTreeMap<Id, T>, d: impl Fn(&T, bool) -> (String, String)) {
            for (k, v) in b {
                match a.get(k) {
                    None => { let (t, n) = d(v, true); out.push(("Agregado", t, n)) }
                    Some(o) if o != v => { let (t, n) = d(v, true); out.push(("Modificado", t, n)) }
                    _ => {}
                }
            }
            for (k, v) in a { if !b.contains_key(k) { let (t, n) = d(v, false); out.push(("Eliminado", t, n)) } }
        }
        cmp(&mut out, &old.packages, &new.packages, |p, _| ("Paquete".into(), p.name.clone()));
        cmp(&mut out, &old.elements, &new.elements, |e, _| (crate::kinds::label(&e.kind).into(), e.name.clone()));
        cmp(&mut out, &old.connectors, &new.connectors, |c, is_new| {
            let m = if is_new { new } else { old };
            (crate::kinds::conn_label(&c.kind).into(), format!("{} → {}", m.name_of(c.src), m.name_of(c.dst)))
        });
        cmp(&mut out, &old.diagrams, &new.diagrams, |d, _| ("Diagrama".into(), d.name.clone()));
        out
    }
}

#[derive(Default)]
pub struct Children {
    pub packages: HashMap<Id, Vec<Id>>,
    pub elements: HashMap<Id, Vec<Id>>,
    pub diagrams: HashMap<Id, Vec<Id>>,
}

/// Fecha y hora UTC legible, sin depender de otra biblioteca.
pub fn now_text() -> String {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let (days, sec) = (s.div_euclid(86400), s.rem_euclid(86400));
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + (m <= 2) as i64;
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02} UTC", sec / 3600, sec % 3600 / 60)
}
