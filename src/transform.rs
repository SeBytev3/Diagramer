//! Transformaciones de modelos, plantillas de código, escenarios, patrones y máquinas de estado como código.
use crate::codegen::{self, cap, ident, snake};
use crate::model::*;
use std::collections::HashMap;
use std::fmt::Write;

pub const TARGETS: &[(&str, &str)] = &[
    ("Java", "Clases Java con métodos para leer y cambiar cada dato"), ("C#", "Clases C# con sus propiedades"), ("Interfaces", "Una interfaz con lo público de cada clase"), ("Pruebas unitarias", "Una clase de prueba por clase, con una prueba por operación"),
    ("Tablas", "Modelo de datos con claves y relaciones"), ("Clases desde tablas", "Clases a partir de las tablas y sus claves"), ("Entidad-relación", "Modelo conceptual con entidades y atributos"), ("Esquema XML", "Tipos XSD listos para generar"), ("Servicio web", "Tipos de puerto con sus operaciones"), ("Actividades desde escenarios", "Un diagrama por cada escenario"),
];
/// Copia y convierte los elementos en un paquete nuevo, con trazabilidad hacia los originales.
/// Devuelve los elementos y el tipo de diagrama que mejor los muestra.
pub fn apply(m: &mut Model, src: &[Id], target: &str, pkg: Id) -> (Vec<Id>, &'static str) {
    let class = |e: &Element| matches!(e.kind.as_str(), "Class" | "EntityClass" | "Block" | "DataType" | "ControlClass" | "BoundaryClass");
    let es: Vec<Element> = src.iter().filter_map(|i| m.el(*i).cloned()).collect();
    let mut map: HashMap<Id, Id> = HashMap::new();
    let mut out = vec![];
    if target == "Tablas" { return (codegen::classes_to_tables(m, src, pkg), "Database") }
    let mut add = |m: &mut Model, e: &Element, kind: &str, name: &str| { let id = m.add_element(kind, name, pkg); m.add_connector("Trace", id, e.id); map.insert(e.id, id); out.push(id); id };
    match target {
        "Java" | "C#" => for e in es.iter().filter(|e| class(e) || matches!(e.kind.as_str(), "Interface" | "Enumeration")) {
            let k = if class(e) { "Class" } else { &e.kind };
            let id = add(m, e, k, &ident(&e.name));
            let n = m.elements.get_mut(&id).unwrap();
            (n.attrs, n.ops, n.notes, n.is_abstract, n.language) = (e.attrs.clone(), e.ops.clone(), e.notes.clone(), e.is_abstract, target.into());
            if k == "Class" { for a in &e.attrs {
                let mut o = vec![];
                if target == "Java" {
                    o.push(Operation { name: format!("{}{}", if a.ty.eq_ignore_ascii_case("boolean") { "is" } else { "get" }, cap(&ident(&a.name))), ret: a.ty.clone(), ..Default::default() });
                    o.push(Operation { name: format!("set{}", cap(&ident(&a.name))), params: vec![Param { name: "valor".into(), ty: a.ty.clone() }], ..Default::default() });
                } else { o.push(Operation { name: format!("Obtener{}", cap(&ident(&a.name))), ret: a.ty.clone(), ..Default::default() }) }
                for x in o { if n.ops.iter().all(|y| y.name != x.name) { n.ops.push(x) } }
            } }
        },
        "Interfaces" => for e in es.iter().filter(|e| class(e)) {
            let id = add(m, e, "Interface", &format!("I{}", cap(&ident(&e.name))));
            m.elements.get_mut(&id).unwrap().ops = e.ops.iter().filter(|o| o.vis == Vis::Public).cloned().collect();
            m.add_connector("Realization", e.id, id);
        },
        "Pruebas unitarias" => for e in es.iter().filter(|e| class(e)) {
            let id = add(m, e, "TestSuite", &format!("{}Prueba", ident(&e.name)));
            m.elements.get_mut(&id).unwrap().ops = [Operation { name: "preparar".into(), ..Default::default() }].into_iter().chain(e.ops.iter().map(|o| Operation { name: format!("prueba{}", cap(&ident(&o.name))), ..Default::default() })).collect();
            m.add_connector("Dependency", id, e.id);
            for o in &e.ops { let t = m.fresh(); m.tests.push(TestCase { id: t, element: e.id, name: format!("{} funciona como se espera", o.name), input: o.params_text(), expected: o.ret.clone(), ..Default::default() }) }
        },
        "Clases desde tablas" => for e in es.iter().filter(|e| e.kind == "Table") {
            let n: String = e.name.split('_').map(cap).collect();
            let id = add(m, e, "Class", &n);
            let fks: Vec<String> = codegen::fks(m, e.id).into_iter().map(|f| f.0).collect();
            m.elements.get_mut(&id).unwrap().attrs = e.attrs.iter().filter(|a| !fks.contains(&a.name)).map(|a| { let t = a.ty.to_uppercase(); Attribute { name: { let c = ident(&a.name.split('_').map(cap).collect::<String>()); let mut k = c.chars(); k.next().map(|f| f.to_lowercase().collect::<String>() + k.as_str()).unwrap_or_default() }, ty: if t.contains("BIGINT") { "Long" } else if t.contains("INT") { "Integer" } else if t.contains("DEC") || t.contains("NUM") { "Decimal" } else if t.contains("BOOL") || t == "BIT" { "Boolean" } else if t.contains("TIME") { "DateTime" } else if t.contains("DATE") { "Date" } else if t.contains("FLOAT") || t.contains("DOUBLE") || t.contains("REAL") { "Double" } else { "String" }.into(), vis: Vis::Private, ..Default::default() } }).collect();
        },
        "Entidad-relación" => for e in es.iter().filter(|e| class(e) || e.kind == "Table") {
            let id = add(m, e, "ErEntity", &e.name);
            let mut extra = vec![];
            for (i, a) in e.attrs.iter().enumerate() { let k = m.add_element(if a.pk || (i == 0 && !e.attrs.iter().any(|x| x.pk)) { "ErKey" } else { "ErAttr" }, &a.name, pkg); m.add_connector("Association", id, k); extra.push(k) }
            // Los atributos también van en el diagrama.
            for k in extra { m.elements.get_mut(&k).unwrap().tags.push(("entidad".into(), id.to_string())) }
        },
        "Esquema XML" => for e in es.iter().filter(|e| class(e) || e.kind == "Enumeration") { let id = add(m, e, if e.kind == "Enumeration" { "Enumeration" } else { "XsdComplex" }, &ident(&e.name)); let n = m.elements.get_mut(&id).unwrap(); n.attrs = e.attrs.clone(); for a in &mut n.attrs { a.vis = Vis::Public } },
        "Servicio web" => for e in es.iter().filter(|e| class(e) || e.kind == "Interface") { let id = add(m, e, "WsPort", &ident(&e.name)); m.elements.get_mut(&id).unwrap().ops = e.ops.iter().filter(|o| o.vis == Vis::Public).cloned().collect(); },
        _ => {}
    }
    // Las relaciones entre los elementos convertidos se repiten entre sus copias.
    let rel: Vec<Connector> = m.connectors.values().filter(|c| c.seq_diagram == 0 && map.contains_key(&c.src) && map.contains_key(&c.dst)).cloned().collect();
    for c in rel {
        let k = match (target, c.kind.as_str()) { ("Clases desde tablas", "ForeignKey") => "Association", ("Java" | "C#" | "Esquema XML", "Association" | "DirectedAssociation" | "Aggregation" | "Composition" | "Generalization" | "Realization" | "Dependency" | "Usage") => c.kind.as_str(), ("Interfaces", "Generalization") => "Generalization", ("Entidad-relación", "Association" | "DirectedAssociation" | "Aggregation" | "Composition" | "ForeignKey") => {
            let r = m.add_element("ErRel", if c.name.is_empty() { "tiene" } else { &c.name }, pkg);
            for (a, q) in [(map[&c.src], &c.src_mult), (map[&c.dst], &c.dst_mult)] { let k = m.add_connector("Association", a, r); m.connectors.get_mut(&k).unwrap().src_mult = q.clone(); }
            out.push(r);
            continue;
        } _ => continue };
        let id = m.add_connector(k, map[&c.src], map[&c.dst]);
        let n = m.connectors.get_mut(&id).unwrap();
        (n.name, n.src_mult, n.dst_mult, n.src_role, n.dst_role) = (c.name, c.src_mult, c.dst_mult, c.src_role, c.dst_role);
        if target == "Clases desde tablas" { (n.src_mult, n.dst_mult, n.src_role) = ("0..*".into(), "1".into(), String::new()) }
    }
    if target == "Entidad-relación" { let mine: Vec<String> = out.iter().map(|i| i.to_string()).collect(); let at: Vec<Id> = m.elements.values().filter(|e| e.tags.iter().any(|t| t.0 == "entidad" && mine.contains(&t.1))).map(|e| e.id).collect(); for i in &at { m.elements.get_mut(i).unwrap().tags.clear() } out.extend(at) }
    let d = match target { "Pruebas unitarias" => "Testing", "Entidad-relación" => "Erd", "Esquema XML" => "Xsd", "Servicio web" => "Wsdl", _ => "Class" };
    (out, d)
}

// ---- Escenarios ----
/// Dibuja los pasos de un escenario como un diagrama de actividades y devuelve lo creado.
pub fn scenario_activity(m: &mut Model, owner: Id, i: usize, pkg: Id) -> Vec<Id> {
    let Some(s) = m.el(owner).and_then(|e| e.scenarios.get(i)).cloned() else { return vec![] };
    let mut v = vec![m.add_element("Initial", "Inicio", pkg)];
    let mut last = v[0];
    let mut guard = String::new();
    let link = |m: &mut Model, a: Id, b: Id, g: &str| { let c = m.add_connector("Flow", a, b); m.connectors.get_mut(&c).unwrap().guard = g.into(); };
    for st in &s.steps {
        let a = m.add_element("Action", &st.text, pkg);
        m.elements.get_mut(&a).unwrap().stereotype = if st.system { "sistema" } else { "usuario" }.into();
        link(m, last, a, &std::mem::take(&mut guard));
        v.push(a);
        last = a;
        if !st.branch.is_empty() {
            let q = m.add_element("Decision", "", pkg);
            let alt = m.add_element("Action", &st.branch, pkg);
            let end = m.add_element("ActivityFinal", "Fin", pkg);
            link(m, a, q, ""); link(m, q, alt, "alternativa"); link(m, alt, end, "");
            v.extend([q, alt, end]);
            last = q;
            guard = "normal".into();
        }
    }
    let f = m.add_element("ActivityFinal", "Fin", pkg);
    link(m, last, f, &guard);
    v.push(f);
    v
}
pub fn scenario_tests(m: &mut Model, owner: Id) -> usize {
    let Some(e) = m.el(owner).cloned() else { return 0 };
    let mut n = 0;
    for s in &e.scenarios {
        let (u, sy): (Vec<&Step>, Vec<&Step>) = s.steps.iter().partition(|x| !x.system);
        let j = |v: Vec<&Step>| v.iter().map(|x| x.text.clone()).collect::<Vec<_>>().join("; ");
        let id = m.fresh();
        m.tests.push(TestCase { id, element: owner, name: format!("{}: {}", e.name, s.name), class: "Escenario".into(), input: j(u), expected: j(sy), ..Default::default() });
        n += 1;
        for b in s.steps.iter().filter(|x| !x.branch.is_empty()) { let id = m.fresh(); m.tests.push(TestCase { id, element: owner, name: format!("{}: {} (alternativa)", e.name, s.name), class: "Escenario".into(), input: b.text.clone(), expected: b.branch.clone(), ..Default::default() }); n += 1 }
    }
    n
}

// ---- Plantillas de código ----
type Bag = Vec<(String, String)>;
/// Escribe un elemento con una plantilla propia. Marcas: {{nombre}}, {{#atributos}}…{{/atributos}}, {{#operaciones}}…{{/operaciones}}, {{#si abstracta}}…{{/si}}.
pub fn render(m: &Model, e: &Element, body: &str) -> String {
    let b = |v: &[(&str, String)]| -> Bag { v.iter().map(|(k, x)| (k.to_string(), x.clone())).collect() };
    let yes = |x: bool| if x { "1".to_string() } else { String::new() };
    let up = |s: &str| cap(&ident(s));
    let sup = m.parents_by(e.id, "Generalization").first().map(|i| ident(&m.name_of(*i))).unwrap_or_default();
    let head = b(&[("nombre", e.name.clone()), ("Nombre", up(&e.name)), ("nombre_bajo", snake(&e.name)), ("tipo", crate::kinds::label(&e.kind).into()), ("notas", e.notes.clone()), ("paquete", m.name_of(m.package_of(e.id))), ("padre", sup), ("abstracta", yes(e.is_abstract)), ("autor", e.author.clone()), ("version", e.version.clone()), ("estereotipo", e.stereotype.clone()), ("lenguaje", e.language.clone())]);
    let ats: Vec<Bag> = codegen::fields(m, e).iter().map(|a| b(&[("nombre", a.name.clone()), ("Nombre", up(&a.name)), ("nombre_bajo", snake(&a.name)), ("tipo", a.ty.clone()), ("valor", a.def.clone()), ("notas", a.notes.clone()), ("visibilidad", a.vis.label().to_lowercase()), ("signo", a.vis.sign().into()), ("estatico", yes(a.stat))])).collect();
    let ops: Vec<Bag> = e.ops.iter().map(|o| b(&[("nombre", o.name.clone()), ("Nombre", up(&o.name)), ("nombre_bajo", snake(&o.name)), ("tipo", o.ret.clone()), ("parametros", o.params_text()), ("notas", o.notes.clone()), ("visibilidad", o.vis.label().to_lowercase()), ("signo", o.vis.sign().into()), ("abstracta", yes(o.is_abstract)), ("estatico", yes(o.is_static))])).collect();
    let tags: Vec<Bag> = e.tags.iter().map(|t| b(&[("nombre", t.0.clone()), ("valor", t.1.clone())])).collect();
    fn go(t: &str, cur: &Bag, lists: &[(&str, &Vec<Bag>)]) -> String {
        let mut o = String::new();
        let mut r = t;
        while let Some(i) = r.find("{{") {
            o.push_str(&r[..i]);
            let Some(j) = r[i..].find("}}") else { o.push_str(&r[i..]); return o };
            let k = r[i + 2..i + j].trim();
            r = &r[i + j + 2..];
            if let Some(k) = k.strip_prefix('#') {
                let k = k.trim();
                let word = k.split_whitespace().next().unwrap_or("");
                let end = format!("{{{{/{word}}}}}");
                // El salto de línea justo después de abrir o cerrar un bloque no se escribe.
                let Some(z) = r.find(&end) else { continue };
                let inner = r[..z].strip_prefix('\n').unwrap_or(&r[..z]);
                r = &r[z + end.len()..];
                if inner.ends_with('\n') { r = r.strip_prefix('\n').unwrap_or(r) }
                if word == "si" { let c = k[2..].trim(); let (neg, c) = match c.strip_prefix("no ") { Some(x) => (true, x.trim()), None => (false, c) }; if cur.iter().any(|x| x.0 == c && !x.1.is_empty()) != neg { o.push_str(&go(inner, cur, lists)) } }
                else if let Some(l) = lists.iter().find(|l| l.0 == word) { for (n, x) in l.1.iter().enumerate() { let mut x = x.clone(); x.push(("coma".into(), if n + 1 < l.1.len() { ",".into() } else { String::new() })); x.push(("numero".into(), (n + 1).to_string())); for y in cur { x.push((format!("clase.{}", y.0), y.1.clone())) } o.push_str(&go(inner, &x, lists)) } }
            } else if let Some(v) = cur.iter().find(|x| x.0 == k) { o.push_str(&v.1) } else if !k.starts_with('/') { let _ = write!(o, "{{{{{k}}}}}"); }
        }
        o + r
    }
    go(body, &head, &[("atributos", &ats), ("operaciones", &ops), ("etiquetas", &tags)])
}
pub const TEMPLATES: &[(&str, &str, &str)] = &[
    ("Clase Java con comentarios", "java", "/** {{notas}} */\npublic {{#si abstracta}}abstract {{/si}}class {{Nombre}}{{#si padre}} extends {{padre}}{{/si}} {\n{{#atributos}}\n    private {{tipo}} {{nombre}};\n{{/atributos}}\n{{#operaciones}}\n\n    public {{#si tipo}}{{tipo}}{{/si}}{{#si no tipo}}void{{/si}} {{nombre}}() {\n        // {{notas}}\n    }\n{{/operaciones}}\n}\n"),
    ("Ficha en Markdown", "md", "# {{nombre}}\n\n{{notas}}\n\n| Dato | Tipo |\n| --- | --- |\n{{#atributos}}\n| {{nombre}} | {{tipo}} |\n{{/atributos}}\n\n{{#operaciones}}\n- **{{nombre}}**({{parametros}})\n{{/operaciones}}\n"),
    ("Tabla SQL sencilla", "sql", "CREATE TABLE {{nombre_bajo}} (\n{{#atributos}}\n    {{nombre_bajo}} {{tipo}}{{coma}}\n{{/atributos}}\n);\n"),
];

// ---- Máquinas de estado ----
type Trans = (String, String, String, String);
pub fn transitions(m: &Model, d: &Diagram) -> (String, Vec<String>, Vec<Trans>) {
    let name = |i: Id| m.el(i).map(|e| if e.name.is_empty() { format!("Estado{i}") } else { e.name.clone() }).unwrap_or_default();
    let states: Vec<String> = d.nodes.iter().filter_map(|n| m.el(n.el)).filter(|e| matches!(e.kind.as_str(), "State" | "ActivityFinal")).map(|e| name(e.id)).collect();
    let cs: Vec<&Connector> = d.links.iter().filter_map(|l| m.connectors.get(&l.conn)).filter(|c| c.kind == "Transition").collect();
    let first = cs.iter().find(|c| m.el(c.src).is_some_and(|e| e.kind == "Initial")).map(|c| name(c.dst)).or_else(|| states.first().cloned()).unwrap_or_default();
    let t = cs.iter().filter(|c| m.el(c.src).is_some_and(|e| e.kind != "Initial")).map(|c| (name(c.src), if c.name.is_empty() { "continuar".into() } else { c.name.clone() }, c.guard.clone(), name(c.dst))).collect();
    (first, states, t)
}
pub fn state_code(m: &Model, d: &Diagram, lang: &str) -> String {
    let (first, states, ts) = transitions(m, d);
    let n = cap(&ident(&d.name));
    let up = |s: &str| snake(s).to_uppercase();
    let ev = |s: &str| ident(s.trim_end_matches("()"));
    let mut evs: Vec<String> = ts.iter().map(|t| ev(&t.1)).collect();
    evs.sort(); evs.dedup();
    let mut o = String::new();
    // La condición se deja como comentario: su texto lo escribió una persona, no siempre es código.
    match lang {
        "Python" => {
            let _ = writeln!(o, "from enum import Enum, auto\n\n\nclass Estado(Enum):");
            for s in &states { let _ = writeln!(o, "    {} = auto()", up(s)); }
            let _ = writeln!(o, "\n\nclass {n}:\n    def __init__(self):\n        self.estado = Estado.{}", up(&first));
            for e in &evs { let _ = writeln!(o, "\n    def {}(self):", snake(e)); let mut k = "if"; for t in ts.iter().filter(|t| ev(&t.1) == *e) { let _ = writeln!(o, "        {k} self.estado is Estado.{}:{}\n            self.estado = Estado.{}", up(&t.0), if t.2.is_empty() { String::new() } else { format!("  # si {}", t.2) }, up(&t.3)); k = "elif" } o.push_str("        else:\n            raise ValueError(\"Ese cambio no está permitido\")\n") }
        }
        "Java" | "C#" => {
            let cs = lang == "C#";
            let all: Vec<String> = states.iter().map(|s| up(s)).collect();
            let _ = writeln!(o, "public class {n} {{\n    public enum Estado {{ {} }}\n    private Estado estado = Estado.{};\n", all.join(", "), up(&first));
            let _ = writeln!(o, "{}", if cs { "    public Estado Actual => estado;" } else { "    public Estado getEstado() { return estado; }" });
            for e in &evs { let _ = writeln!(o, "\n    public void {}() {{\n        switch (estado) {{", if cs { cap(e) } else { e.clone() }); for t in ts.iter().filter(|t| ev(&t.1) == *e) { let _ = writeln!(o, "            case {}{}: estado = Estado.{}; break;{}", if cs { "Estado." } else { "" }, up(&t.0), up(&t.3), if t.2.is_empty() { String::new() } else { format!(" // si {}", t.2) }); } let _ = writeln!(o, "            default: throw new {}(\"Ese cambio no está permitido\");\n        }}\n    }}", if cs { "System.InvalidOperationException" } else { "IllegalStateException" }); }
            o.push_str("}\n");
        }
        _ => {
            let _ = writeln!(o, "class {n} {{\n  constructor() {{ this.estado = \"{first}\"; }}\n  static cambios = {{");
            for s in &states { let v: Vec<String> = ts.iter().filter(|t| t.0 == *s).map(|t| format!("{}: \"{}\"", ev(&t.1), t.3)).collect(); let _ = writeln!(o, "    \"{s}\": {{ {} }},", v.join(", ")); }
            let _ = writeln!(o, "  }};\n  enviar(evento) {{\n    const n = {n}.cambios[this.estado]?.[evento];\n    if (!n) throw new Error(`No se puede \"${{evento}}\" desde ${{this.estado}}`);\n    this.estado = n;\n    return n;\n  }}\n}}");
        }
    }
    o
}

// ---- Patrones ----
/// (nombre, grupo, para qué sirve, texto)
pub const PATTERNS: &[(&str, &str, &str, &str)] = &[
    ("Fábrica abstracta", "Creación", "Crea familias de objetos sin nombrar sus clases", "interface Fabrica {\n+crearA(): ProductoA\n+crearB(): ProductoB\n}\nclass Fabrica1\nclass Fabrica2\ninterface ProductoA\ninterface ProductoB\nFabrica1 ..|> Fabrica\nFabrica2 ..|> Fabrica\nclass ClienteFabrica\nClienteFabrica --> Fabrica\nFabrica1 ..> ProductoA\nFabrica2 ..> ProductoB"),
    ("Constructor", "Creación", "Arma un objeto complejo paso a paso", "class Director {\n+construir()\n}\ninterface Constructor {\n+parteA()\n+parteB()\n+resultado(): Producto\n}\nclass ConstructorConcreto\nclass Producto\nDirector --> Constructor\nConstructorConcreto ..|> Constructor\nConstructorConcreto ..> Producto"),
    ("Método de fábrica", "Creación", "Deja que las subclases decidan qué crear", "abstract class Creador {\n+operar()\n+crear(): Producto\n}\nclass CreadorConcreto {\n+crear(): Producto\n}\ninterface Producto\nclass ProductoConcreto\nCreadorConcreto --|> Creador\nProductoConcreto ..|> Producto\nCreadorConcreto ..> ProductoConcreto"),
    ("Prototipo", "Creación", "Crea objetos copiando otros", "interface Prototipo {\n+clonar(): Prototipo\n}\nclass PrototipoA\nclass PrototipoB\nPrototipoA ..|> Prototipo\nPrototipoB ..|> Prototipo\nclass UsuarioPrototipo\nUsuarioPrototipo --> Prototipo"),
    ("Instancia única", "Creación", "Garantiza que solo exista un objeto", "class Unico {\n{static} -instancia: Unico\n{static} +obtener(): Unico\n}\nUnico --> Unico"),
    ("Adaptador", "Estructura", "Hace compatibles dos interfaces", "interface Destino {\n+pedir()\n}\nclass Adaptador {\n+pedir()\n}\nclass Adaptado {\n+pedidoEspecial()\n}\nAdaptador ..|> Destino\nAdaptador --> Adaptado"),
    ("Puente", "Estructura", "Separa lo que hace de cómo lo hace", "class Abstraccion {\n+operar()\n}\nclass AbstraccionRefinada\ninterface Implementador {\n+hacer()\n}\nclass ImplementadorA\nclass ImplementadorB\nAbstraccionRefinada --|> Abstraccion\nAbstraccion --> Implementador\nImplementadorA ..|> Implementador\nImplementadorB ..|> Implementador"),
    ("Compuesto", "Estructura", "Trata igual a uno y a muchos", "abstract class Componente {\n+operar()\n}\nclass Hoja\nclass Compuesto {\n+agregar(c: Componente)\n+quitar(c: Componente)\n}\nHoja --|> Componente\nCompuesto --|> Componente\nComponente \"0..*\" --o Compuesto"),
    ("Decorador", "Estructura", "Agrega funciones sin cambiar la clase", "interface Pieza {\n+operar()\n}\nclass PiezaConcreta\nabstract class Decorador\nclass DecoradorConcreto\nPiezaConcreta ..|> Pieza\nDecorador ..|> Pieza\nDecorador --> Pieza\nDecoradorConcreto --|> Decorador"),
    ("Fachada", "Estructura", "Una entrada sencilla a un sistema complejo", "class Fachada {\n+hacerTodo()\n}\nclass SubsistemaA\nclass SubsistemaB\nclass SubsistemaC\nFachada --> SubsistemaA\nFachada --> SubsistemaB\nFachada --> SubsistemaC"),
    ("Peso ligero", "Estructura", "Comparte lo que muchos objetos repiten", "class FabricaLigera {\n+obtener(clave: String): Ligero\n}\ninterface Ligero {\n+operar(estado: String)\n}\nclass LigeroCompartido\nLigeroCompartido ..|> Ligero\nLigero \"0..*\" --o FabricaLigera"),
    ("Representante", "Estructura", "Controla el acceso a otro objeto", "interface Sujeto {\n+pedir()\n}\nclass SujetoReal\nclass Representante\nSujetoReal ..|> Sujeto\nRepresentante ..|> Sujeto\nRepresentante --> SujetoReal"),
    ("Cadena de responsabilidad", "Comportamiento", "Pasa una petición hasta que alguien la atienda", "abstract class Manejador {\n+atender()\n}\nclass ManejadorA\nclass ManejadorB\nManejadorA --|> Manejador\nManejadorB --|> Manejador\nManejador --> Manejador : siguiente"),
    ("Orden", "Comportamiento", "Convierte una acción en un objeto", "interface Orden {\n+ejecutar()\n+deshacer()\n}\nclass OrdenConcreta\nclass Invocador\nclass Receptor {\n+actuar()\n}\nOrdenConcreta ..|> Orden\nInvocador --> Orden\nOrdenConcreta --> Receptor"),
    ("Intérprete", "Comportamiento", "Evalúa frases de un lenguaje sencillo", "abstract class Expresion {\n+interpretar(c: Contexto)\n}\nclass Terminal\nclass NoTerminal\nclass Contexto\nTerminal --|> Expresion\nNoTerminal --|> Expresion\nExpresion \"1..*\" --o NoTerminal\nExpresion ..> Contexto"),
    ("Iterador", "Comportamiento", "Recorre una colección sin mostrar cómo está hecha", "interface Iterador {\n+siguiente(): Object\n+hayMas(): Boolean\n}\ninterface Coleccion {\n+iterador(): Iterador\n}\nclass IteradorConcreto\nclass ColeccionConcreta\nIteradorConcreto ..|> Iterador\nColeccionConcreta ..|> Coleccion\nIteradorConcreto --> ColeccionConcreta"),
    ("Mediador", "Comportamiento", "Centraliza cómo conversan varios objetos", "interface Mediador {\n+avisar()\n}\nclass MediadorConcreto\nabstract class Colega\nclass ColegaA\nclass ColegaB\nMediadorConcreto ..|> Mediador\nColegaA --|> Colega\nColegaB --|> Colega\nColega --> Mediador"),
    ("Recuerdo", "Comportamiento", "Guarda un estado para volver a él", "class Originador {\n+guardar(): Recuerdo\n+restaurar(r: Recuerdo)\n}\nclass Recuerdo {\n-estado: String\n}\nclass Cuidador\nOriginador ..> Recuerdo\nRecuerdo \"0..*\" --o Cuidador"),
    ("Observador", "Comportamiento", "Avisa a varios objetos cuando algo cambia", "class Observado {\n+suscribir(o: Observador)\n+avisar()\n}\ninterface Observador {\n+actualizar()\n}\nclass ObservadorConcreto\nObservado --> \"0..*\" Observador\nObservadorConcreto ..|> Observador"),
    ("Estado", "Comportamiento", "Cambia el comportamiento según el estado", "class ContextoEstado {\n+pedir()\n}\ninterface EstadoBase {\n+manejar()\n}\nclass EstadoA\nclass EstadoB\nContextoEstado --> EstadoBase\nEstadoA ..|> EstadoBase\nEstadoB ..|> EstadoBase"),
    ("Estrategia", "Comportamiento", "Intercambia algoritmos", "class ContextoEstrategia\ninterface Estrategia {\n+calcular()\n}\nclass EstrategiaA\nclass EstrategiaB\nContextoEstrategia --> Estrategia\nEstrategiaA ..|> Estrategia\nEstrategiaB ..|> Estrategia"),
    ("Método plantilla", "Comportamiento", "Fija los pasos y deja cambiar algunos", "abstract class Plantilla {\n+ejecutar()\n#paso1()\n#paso2()\n}\nclass PlantillaConcreta\nPlantillaConcreta --|> Plantilla"),
    ("Visitante", "Comportamiento", "Agrega operaciones sin tocar las clases", "interface Visitante {\n+visitarA(a: NodoA)\n+visitarB(b: NodoB)\n}\nclass VisitanteConcreto\ninterface NodoVisitable {\n+aceptar(v: Visitante)\n}\nclass NodoA\nclass NodoB\nVisitanteConcreto ..|> Visitante\nNodoA ..|> NodoVisitable\nNodoB ..|> NodoVisitable\nNodoVisitable ..> Visitante"),
    ("Modelo, vista y controlador", "Arquitectura", "Separa datos, pantalla y reglas", "class Modelo\nclass Vista {\n+mostrar()\n}\nclass Controlador {\n+atender()\n}\nControlador --> Modelo\nControlador --> Vista\nVista ..> Modelo"),
    ("Tres capas", "Arquitectura", "Presentación, negocio y datos", "component Presentacion\ncomponent Negocio\ncomponent Datos\ndatabase BaseDatos\nPresentacion ..> Negocio\nNegocio ..> Datos\nDatos ..> BaseDatos"),
    ("Microservicios", "Arquitectura", "Servicios pequeños detrás de una puerta de entrada", "component PuertaEntrada\ncomponent ServicioClientes\ncomponent ServicioPedidos\ncomponent ColaMensajes\ndatabase DatosClientes\ndatabase DatosPedidos\nPuertaEntrada ..> ServicioClientes\nPuertaEntrada ..> ServicioPedidos\nServicioClientes ..> DatosClientes\nServicioPedidos ..> DatosPedidos\nServicioPedidos ..> ColaMensajes\nServicioClientes ..> ColaMensajes"),
];
/// Paquetes de los marcos de trabajo más usados.
pub const FRAMEWORKS: &[(&str, &str, &[&str])] = &[
    ("Arquitectura empresarial por fases", "Las fases de un método iterativo de arquitectura", &["Preliminar", "A. Visión", "B. Negocio", "C. Datos y aplicaciones", "D. Tecnología", "E. Oportunidades y soluciones", "F. Migración", "G. Gobierno de la implantación", "H. Gestión del cambio", "Requisitos"]),
    ("Matriz de seis preguntas", "Qué, cómo, dónde, quién, cuándo y por qué, para cada punto de vista", &["Qué (datos)", "Cómo (funciones)", "Dónde (red)", "Quién (personas)", "Cuándo (tiempo)", "Por qué (motivos)"]),
    ("Vistas 4+1", "Lógica, procesos, desarrollo, física y escenarios", &["Vista lógica", "Vista de procesos", "Vista de desarrollo", "Vista física", "Escenarios"]),
    ("Ciclo de vida completo", "De los requisitos al despliegue", &["Requisitos", "Análisis", "Diseño", "Construcción", "Pruebas", "Despliegue", "Mantenimiento"]),
    ("Contexto, contenedores, componentes y código", "Cuatro niveles de detalle", &["1. Contexto", "2. Contenedores", "3. Componentes", "4. Código"]),
    ("Gobierno de la información", "Cumplimiento, riesgos y controles", &["Políticas", "Riesgos", "Controles", "Auditorías", "Hallazgos"]),
];
