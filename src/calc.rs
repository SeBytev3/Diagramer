//! Tablas de decisión, simulación de procesos con tiempos y costos, y ecuaciones.
use crate::model::*;
use std::collections::{BTreeMap, BinaryHeap, HashMap};

// ---- Tablas de decisión ----
fn number(s: &str) -> Option<f64> { s.trim().replace(',', ".").parse().ok() }
/// ¿El valor cumple la condición de la celda? Acepta «-», comparaciones, rangos [1..5] y listas.
pub fn cell(cond: &str, val: &str) -> bool {
    let c = cond.trim();
    if c.is_empty() || c == "-" { return true }
    let v = val.trim().trim_matches('"');
    if let (Some(a), Some(b)) = (c.chars().next(), c.chars().last()) {
        if matches!(a, '[' | '(' | ']') && matches!(b, ']' | ')' | '[') {
            if let Some((x, y)) = c[1..c.len() - 1].split_once("..") {
                let (Some(x), Some(y), Some(n)) = (number(x), number(y), number(v)) else { return false };
                return (if a == '[' { n >= x } else { n > x }) && (if b == ']' { n <= y } else { n < y });
            }
        }
    }
    for op in ["<=", ">=", "!=", "<", ">", "="] {
        if let Some(r) = c.strip_prefix(op) {
            let r = r.trim().trim_matches('"');
            return match (number(v), number(r)) {
                (Some(a), Some(b)) => match op { "<=" => a <= b, ">=" => a >= b, "!=" => a != b, "<" => a < b, ">" => a > b, _ => a == b },
                _ => match op { "!=" => !v.eq_ignore_ascii_case(r), "=" => v.to_lowercase() == r.to_lowercase(), _ => false },
            };
        }
    }
    if let Some(r) = c.strip_prefix("no(").and_then(|x| x.strip_suffix(')')) { return !cell(r, v) }
    if c.contains(';') { return c.split(';').any(|x| cell(x, v)) }
    let c = c.trim_matches('"');
    match (number(v), number(c)) { (Some(a), Some(b)) => a == b, _ => v.to_lowercase() == c.to_lowercase() }
}
/// Filas que se cumplen: solo la primera, o todas si la tabla lo pide.
pub fn decide(d: &Decision, vals: &[String]) -> Vec<usize> {
    let mut v = vec![];
    for (i, r) in d.rows.iter().enumerate() {
        if (0..d.inputs.len()).all(|k| cell(r.get(k).map(|s| s.as_str()).unwrap_or(""), vals.get(k).map(|s| s.as_str()).unwrap_or(""))) { v.push(i); if !d.all { break } }
    }
    v
}
/// Reglas que nunca se alcanzan porque otra anterior es idéntica o más general.
pub fn hidden(d: &Decision) -> Vec<usize> {
    let any = |s: Option<&String>| s.is_none_or(|s| matches!(s.trim(), "" | "-"));
    (0..d.rows.len()).filter(|i| !d.all && d.rows[..*i].iter().any(|a| (0..d.inputs.len()).all(|k| any(a.get(k)) || a.get(k).map(|s| s.trim()) == d.rows[*i].get(k).map(|s| s.trim())))).collect()
}

// ---- Procesos ----
pub struct Rng(u64);
impl Rng {
    pub fn new(s: u64) -> Rng { Rng(s.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1) }
    pub fn next(&mut self) -> f64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 11) as f64 / (1u64 << 53) as f64 }
}
#[derive(Default, Clone)]
pub struct Row { pub id: Id, pub times: usize, pub work: f64, pub wait: f64, pub cost: f64, pub busy: f64 }
#[derive(Default, Clone)]
pub struct Outcome { pub cases: usize, pub avg: f64, pub min: f64, pub max: f64, pub p90: f64, pub cost: f64, pub rows: Vec<Row>, pub unfinished: usize, pub series: Vec<f64> }
const FLOWS: &[&str] = &["Flow", "SequenceFlow", "ObjectFlow", "Transition"];

/// Recorre el proceso muchas veces con duraciones al azar, personas limitadas y colas.
pub fn process(m: &Model, did: Id, cases: usize, every: f64, seed: u64) -> Result<Outcome, String> {
    let d = m.diagrams.get(&did).ok_or("Abre un diagrama de proceso primero.")?;
    let start: Vec<Id> = d.nodes.iter().map(|n| n.el).filter(|i| m.el(*i).is_some_and(|e| matches!(e.kind.as_str(), "Initial" | "BpmnStart"))).collect();
    if start.is_empty() { return Err("El diagrama necesita un punto de inicio.".into()) }
    let mut outs: HashMap<Id, Vec<&Connector>> = HashMap::new();
    let mut ins: HashMap<Id, usize> = HashMap::new();
    for c in d.links.iter().filter_map(|l| m.connectors.get(&l.conn)).filter(|c| FLOWS.contains(&c.kind.as_str())) { outs.entry(c.src).or_default().push(c); *ins.entry(c.dst).or_default() += 1 }
    #[derive(PartialEq)]
    struct Ev(f64, u64, usize, Id);
    impl Eq for Ev {}
    impl PartialOrd for Ev { fn partial_cmp(&self, o: &Ev) -> Option<std::cmp::Ordering> { Some(self.cmp(o)) } }
    impl Ord for Ev { fn cmp(&self, o: &Ev) -> std::cmp::Ordering { o.0.total_cmp(&self.0).then(o.1.cmp(&self.1)) } }
    let mut rng = Rng::new(seed + 7);
    let mut q = BinaryHeap::new();
    let mut n = 0u64;
    let begin: Vec<f64> = (0..cases).map(|i| i as f64 * every).collect();
    for (i, t) in begin.iter().enumerate() { for s in &start { q.push(Ev(*t, n, i, *s)); n += 1 } }
    let mut tokens = vec![start.len(); cases];
    let mut end = vec![0.0f64; cases];
    let mut cost = 0.0;
    let mut join: HashMap<(usize, Id), usize> = HashMap::new();
    let mut free: HashMap<Id, Vec<f64>> = HashMap::new();
    let mut rows: BTreeMap<Id, Row> = BTreeMap::new();
    let mut hops = 0usize;
    while let Some(Ev(t, _, k, id)) = q.pop() {
        hops += 1;
        if hops > 400 * cases.max(1) * (d.nodes.len().max(4) / 4) { break }
        let split = m.el(id).is_some_and(|e| matches!(e.kind.as_str(), "Fork" | "GatewayPlus"));
        let need = ins.get(&id).copied().unwrap_or(1);
        if split && need > 1 {
            let j = join.entry((k, id)).or_default();
            *j += 1;
            if *j < need { tokens[k] -= 1; continue }
            *j = 0;
        }
        let w = m.process.get(&id).cloned().unwrap_or_default();
        let mut done = t;
        if w.max > 0.0 || w.min > 0.0 || w.cost > 0.0 {
            let (a, b) = (w.min.min(w.max.max(w.min)) as f64, w.max.max(w.min) as f64);
            // Distribución triangular: lo habitual queda cerca del centro.
            let dur = a + (b - a) * (rng.next() + rng.next()) / 2.0;
            let mut at = t;
            if w.people > 0 {
                let f = free.entry(id).or_insert_with(|| vec![0.0; w.people as usize]);
                let i = (0..f.len()).min_by(|x, y| f[*x].total_cmp(&f[*y])).unwrap();
                at = t.max(f[i]);
                f[i] = at + dur;
            }
            done = at + dur;
            cost += w.cost as f64;
            let r = rows.entry(id).or_insert_with(|| Row { id, ..Default::default() });
            r.times += 1; r.work += dur; r.wait += at - t; r.cost += w.cost as f64;
        }
        end[k] = end[k].max(done);
        let o = outs.get(&id).cloned().unwrap_or_default();
        if o.is_empty() { tokens[k] -= 1; continue }
        let go: Vec<Id> = if split || o.len() == 1 { o.iter().map(|c| c.dst).collect() } else {
            // Sin porcentajes, todos los caminos valen lo mismo.
            let p: Vec<f64> = o.iter().map(|c| m.process.get(&c.id).map(|w| w.chance as f64).unwrap_or(0.0)).collect();
            let sum: f64 = p.iter().sum();
            let mut x = rng.next() * if sum > 0.0 { sum } else { o.len() as f64 };
            let mut pick = o.len() - 1;
            for (i, v) in p.iter().enumerate() { x -= if sum > 0.0 { *v } else { 1.0 }; if x < 0.0 { pick = i; break } }
            vec![o[pick].dst]
        };
        tokens[k] = tokens[k] + go.len() - 1;
        for g in go { q.push(Ev(done, n, k, g)); n += 1 }
    }
    let mut v: Vec<f64> = (0..cases).filter(|k| tokens[*k] == 0).map(|k| end[k] - begin[k]).collect();
    let span = end.iter().copied().fold(0.0, f64::max).max(1e-9);
    let series = v.clone();
    v.sort_by(|a, b| a.total_cmp(b));
    let mut rows: Vec<Row> = rows.into_values().collect();
    for r in &mut rows { let p = m.process.get(&r.id).map(|w| w.people.max(1)).unwrap_or(1) as f64; r.busy = if m.process.get(&r.id).is_some_and(|w| w.people > 0) { r.work / (span * p) } else { 0.0 } }
    rows.sort_by(|a, b| (b.wait + b.work).total_cmp(&(a.wait + a.work)));
    let c = v.len().max(1) as f64;
    Ok(Outcome { cases, avg: v.iter().sum::<f64>() / c, min: v.first().copied().unwrap_or(0.0), max: v.last().copied().unwrap_or(0.0), p90: v.get(((v.len() as f64 * 0.9).ceil() as usize).saturating_sub(1)).copied().unwrap_or(0.0), cost: cost / cases.max(1) as f64, rows, unfinished: cases - v.len(), series })
}

// ---- Ecuaciones ----
pub type Vals = BTreeMap<String, f64>;
struct P<'a> { s: Vec<char>, i: usize, v: &'a Vals, miss: Vec<String> }
impl P<'_> {
    fn sp(&mut self) { while self.s.get(self.i).is_some_and(|c| c.is_whitespace()) { self.i += 1 } }
    fn eat(&mut self, c: char) -> bool { self.sp(); if self.s.get(self.i) == Some(&c) { self.i += 1; true } else { false } }
    fn sum(&mut self) -> Result<f64, String> { let mut a = self.mul()?; loop { if self.eat('+') { a += self.mul()? } else if self.eat('-') { a -= self.mul()? } else { return Ok(a) } } }
    fn mul(&mut self) -> Result<f64, String> { let mut a = self.un()?; loop { if self.eat('*') { a *= self.un()? } else if self.eat('/') { a /= self.un()? } else { return Ok(a) } } }
    fn un(&mut self) -> Result<f64, String> { if self.eat('-') { return Ok(-self.un()?) } let a = self.atom()?; if self.eat('^') { return Ok(a.powf(self.un()?)) } Ok(a) }
    fn atom(&mut self) -> Result<f64, String> {
        self.sp();
        if self.eat('(') { let a = self.sum()?; return if self.eat(')') { Ok(a) } else { Err("Falta cerrar un paréntesis".into()) } }
        let st = self.i;
        while self.s.get(self.i).is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '.')) { self.i += 1 }
        let w: String = self.s[st..self.i].iter().collect();
        if w.is_empty() { return Err(match self.s.get(self.i) { Some(c) => format!("No se entiende «{c}»"), None => "La expresión está incompleta".into() }) }
        if w.starts_with(|c: char| c.is_ascii_digit()) {
            // 1e5 y 1e-5 también son números.
            let mut w = w;
            if w.ends_with(['e', 'E']) && matches!(self.s.get(self.i), Some('-' | '+')) { w.push(self.s[self.i]); self.i += 1; while self.s.get(self.i).is_some_and(|c| c.is_ascii_digit()) { w.push(self.s[self.i]); self.i += 1 } }
            return w.parse().map_err(|_| format!("«{w}» no es un número"));
        }
        if self.eat('(') {
            let mut a = vec![self.sum()?];
            while self.eat(',') || self.eat(';') { a.push(self.sum()?) }
            if !self.eat(')') { return Err("Falta cerrar un paréntesis".into()) }
            let x = a[0];
            return Ok(match w.to_lowercase().as_str() { "sin" | "sen" => x.sin(), "cos" => x.cos(), "tan" => x.tan(), "sqrt" | "raiz" | "raíz" => x.sqrt(), "abs" => x.abs(), "ln" | "log" => x.ln(), "log10" => x.log10(), "exp" => x.exp(), "min" => a.iter().copied().fold(f64::MAX, f64::min), "max" => a.iter().copied().fold(f64::MIN, f64::max), "pow" => x.powf(*a.get(1).unwrap_or(&1.0)), _ => return Err(format!("No existe la función «{w}»")) });
        }
        if w.eq_ignore_ascii_case("pi") && !self.v.contains_key(&w) { return Ok(std::f64::consts::PI) }
        match self.v.get(&w) { Some(x) => Ok(*x), None => { if !self.miss.contains(&w) { self.miss.push(w) } Ok(1.0) } }
    }
}
/// Valor de una expresión y las variables que faltan.
pub fn eval(s: &str, v: &Vals) -> Result<(f64, Vec<String>), String> {
    let mut p = P { s: s.chars().collect(), i: 0, v, miss: vec![] };
    let r = p.sum()?;
    p.sp();
    if p.i < p.s.len() { return Err(format!("No se entiende «{}»", p.s[p.i..].iter().collect::<String>())) }
    Ok((r, p.miss))
}
/// Resuelve ecuaciones «a = b» una por una, despejando la única variable que falte en cada una.
pub fn solve(eqs: &[String], known: &Vals) -> Result<(Vals, Vec<String>), String> {
    let mut v = known.clone();
    let mut left: Vec<&String> = eqs.iter().filter(|e| !e.trim().is_empty()).collect();
    let mut notes = vec![];
    loop {
        let mut moved = false;
        let mut rest = vec![];
        for e in left {
            let (a, b) = e.split_once('=').ok_or(format!("Falta el signo = en «{e}»"))?;
            let f = |v: &Vals| -> Result<(f64, Vec<String>), String> { let (x, mut m) = eval(a, v)?; let (y, n) = eval(b, v)?; for k in n { if !m.contains(&k) { m.push(k) } } Ok((x - y, m)) };
            let (r, miss) = f(&v)?;
            match miss.len() {
                0 => { moved = true; if r.abs() > 1e-6 * (1.0 + eval(a, &v)?.0.abs()) { notes.push(format!("No se cumple: {}", e.trim())) } }
                1 => {
                    let k = miss[0].clone();
                    let g = |x: f64| { let mut w = v.clone(); w.insert(k.clone(), x); f(&w).map(|r| r.0).unwrap_or(f64::NAN) };
                    match root(&g) { Some(x) => { v.insert(k, x); moved = true } None => { notes.push(format!("No se pudo despejar {k} en: {}", e.trim())); moved = true } }
                }
                _ => rest.push(e),
            }
        }
        left = rest;
        if !moved || left.is_empty() { break }
    }
    for e in left { notes.push(format!("Faltan datos para: {}", e.trim())) }
    Ok((v, notes))
}
fn root(g: &dyn Fn(f64) -> f64) -> Option<f64> {
    for s in [1.0, 0.0, 10.0, -1.0, 0.1, 100.0, 1e4, -100.0, 1e-3, 1e6] {
        let (mut x, mut h) = (s, 1e-4 * (1.0 + f64::abs(s)));
        for _ in 0..80 {
            let y = g(x);
            if !y.is_finite() { break }
            let d = (g(x + h) - g(x - h)) / (2.0 * h);
            if y.abs() < 1e-12 { return Some(tidy(x)) }
            if !d.is_finite() || d.abs() < 1e-300 { break }
            let n = x - y / d;
            if (n - x).abs() < 1e-11 * (1.0 + n.abs()) { return g(n).is_finite().then_some(tidy(n)) }
            x = n;
            h = 1e-6 * (1.0 + x.abs());
        }
    }
    None
}
fn tidy(x: f64) -> f64 { let r = (x * 1e9).round() / 1e9; if (r - x).abs() < 1e-8 * (1.0 + x.abs()) && x.abs() < 1e9 { r } else { x } }
