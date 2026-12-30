//! Simulación paso a paso de estados, actividades, procesos y secuencias.
use crate::model::*;
use std::collections::HashSet;

#[derive(Default)]
pub struct Sim {
    pub diagram: Id,
    /// Elementos activos (fichas); en una secuencia, los participantes del mensaje.
    pub active: Vec<Id>,
    pub conn: Option<Id>,
    pub visited: HashSet<Id>,
    pub log: Vec<String>,
    pub running: bool,
    pub auto: bool,
    pub speed: f32,
    pub next_at: f64,
    /// Fichas que llegaron a una unión y esperan a las demás: (unión, conector).
    waiting: Vec<(Id, Id)>,
    seq: usize,
    /// Valores iniciales que escribe la persona (JavaScript) y motor que los recuerda.
    pub setup: String,
    js: Option<crate::script::Js>,
    /// Elementos donde la simulación automática se detiene.
    pub stops: HashSet<Id>,
}

const FLOWS: &[&str] = &["Transition", "Flow", "ObjectFlow", "SequenceFlow"];
pub fn can_run(kind: &str) -> bool {
    matches!(kind, "State" | "Activity" | "Bpmn" | "Sequence" | "InteractionOverview" | "Flowchart")
}

impl Sim {
    pub fn start(&mut self, m: &Model, d: Id) -> Result<(), String> {
        let Some(g) = m.diagrams.get(&d) else { return Err("Abre un diagrama primero.".into()) };
        if !can_run(&g.kind) { return Err("Se pueden simular diagramas de estados, actividades, secuencia y procesos BPMN.".into()) }
        let speed = if self.speed == 0.0 { 1.0 } else { self.speed };
        let mut js = crate::script::Js::new();
        js.eval(&self.setup).map_err(|e| format!("Revisa los valores iniciales: {e}"))?;
        *self = Sim { diagram: d, running: true, speed, setup: std::mem::take(&mut self.setup), stops: std::mem::take(&mut self.stops), js: Some(js), ..Default::default() };
        self.log.push(format!("Inicio de la simulación de «{}»", g.name));
        if g.kind == "Sequence" { return Ok(()) }
        self.active = g.nodes.iter().filter(|n| m.el(n.el).is_some_and(|e| matches!(e.kind.as_str(), "Initial" | "BpmnStart"))).map(|n| n.el).collect();
        // Sin un inicio dibujado, se empieza por lo que tiene salida y a lo que nada llega.
        if self.active.is_empty() {
            let cs: Vec<_> = g.links.iter().filter_map(|l| m.connectors.get(&l.conn)).collect();
            self.active = g.nodes.iter().map(|n| n.el).filter(|i| cs.iter().any(|c| c.src == *i) && !cs.iter().any(|c| c.dst == *i)).collect();
        }
        if self.active.is_empty() { self.running = false; return Err("El diagrama necesita un punto de inicio para simularse.".into()) }
        self.visited.extend(&self.active);
        Ok(())
    }
    pub fn stop(&mut self) {
        *self = Sim { speed: self.speed, log: std::mem::take(&mut self.log), setup: std::mem::take(&mut self.setup), stops: std::mem::take(&mut self.stops), ..Default::default() };
    }
    /// Camino que se cumple según las condiciones; `None` si alguna no se puede calcular.
    fn by_guard(&mut self, m: &Model, o: &[Id]) -> Option<Id> {
        let js = self.js.as_mut()?;
        let mut other = None;
        for c in o {
            let g = m.connectors.get(c)?.guard.trim().to_string();
            if matches!(g.to_lowercase().as_str(), "else" | "sino" | "si no" | "en otro caso") { other = Some(*c); continue }
            if g.is_empty() { return None }
            if js.test(&g)? { return Some(*c) }
        }
        other
    }
    /// Valor actual de una variable o expresión.
    pub fn value(&mut self, e: &str) -> String { match &mut self.js { Some(j) => j.eval(e).unwrap_or_else(|_| "sin valor".into()), None => "sin valor".into() } }
    fn outs<'a>(&self, m: &'a Model, id: Id) -> Vec<&'a Connector> {
        let Some(g) = m.diagrams.get(&self.diagram) else { return vec![] };
        g.links.iter().filter_map(|l| m.connectors.get(&l.conn)).filter(|c| c.src == id && FLOWS.contains(&c.kind.as_str())).collect()
    }
    fn is_split(m: &Model, id: Id) -> bool {
        m.el(id).is_some_and(|e| matches!(e.kind.as_str(), "Fork" | "GatewayPlus"))
    }
    /// Caminos que la persona puede elegir ahora: (conector, texto).
    pub fn choices(&self, m: &Model) -> Vec<(Id, String)> {
        self.active.iter().filter(|a| !Self::is_split(m, **a)).flat_map(|a| {
            let o = self.outs(m, *a);
            if o.len() < 2 { return vec![] }
            o.into_iter().map(|c| {
                let t = crate::shapes::conn_text(c);
                (c.id, format!("{} → {}{}", m.name_of(c.src), m.name_of(c.dst), if t.is_empty() { String::new() } else { format!("  ({t})") }))
            }).collect::<Vec<_>>()
        }).collect()
    }
    fn follow(&mut self, m: &Model, c: Id) {
        let Some(k) = m.connectors.get(&c) else { return };
        self.conn = Some(c);
        let t = crate::shapes::conn_text(k);
        self.log.push(format!("{} → {}{}", m.name_of(k.src), m.name_of(k.dst), if t.is_empty() { String::new() } else { format!("  {t}") }));
        if !k.effect.trim().is_empty() { if let Some(Err(e)) = self.js.as_mut().map(|j| j.eval(&k.effect)) { self.log.push(format!("No se pudo ejecutar «{}»: {e}", k.effect)) } }
        if self.stops.contains(&k.dst) && self.auto { self.auto = false; self.log.push(format!("Pausa en {}", m.name_of(k.dst))) }
        if Self::is_split(m, k.dst) {
            let need = m.diagrams.get(&self.diagram).map(|g| g.links.iter().filter_map(|l| m.connectors.get(&l.conn)).filter(|x| x.dst == k.dst && FLOWS.contains(&x.kind.as_str())).count()).unwrap_or(1);
            if !self.waiting.contains(&(k.dst, c)) { self.waiting.push((k.dst, c)) }
            if self.waiting.iter().filter(|w| w.0 == k.dst).count() < need { return }
            self.waiting.retain(|w| w.0 != k.dst);
        }
        self.visited.insert(k.dst);
        if !self.active.contains(&k.dst) { self.active.push(k.dst) }
    }
    pub fn choose(&mut self, m: &Model, c: Id) {
        if let Some(k) = m.connectors.get(&c) { self.active.retain(|a| *a != k.src); self.follow(m, c) }
        self.check_end(m);
    }
    /// Avanza todo lo que no necesite una decisión. Con `decide` toma también el primer camino menos visitado.
    pub fn step(&mut self, m: &Model, decide: bool) {
        if !self.running { return }
        let Some(g) = m.diagrams.get(&self.diagram) else { self.running = false; return };
        if g.kind == "Sequence" {
            let mut v: Vec<&Connector> = m.connectors.values().filter(|c| c.seq_diagram == g.id).collect();
            v.sort_by(|a, b| a.seq_y.total_cmp(&b.seq_y));
            match v.get(self.seq) {
                Some(c) => { self.conn = Some(c.id); self.active = vec![c.src, c.dst]; self.seq += 1; self.log.push(format!("{} → {}: {}", m.name_of(c.src), m.name_of(c.dst), crate::shapes::conn_text(c))) }
                None => { self.log.push("Fin de la simulación".into()); self.running = false; self.active.clear(); self.conn = None }
            }
            return;
        }
        for a in self.active.clone() {
            let o: Vec<Id> = self.outs(m, a).iter().map(|c| c.id).collect();
            if o.is_empty() { continue }
            if o.len() > 1 && !Self::is_split(m, a) {
                let rule = self.by_guard(m, &o);
                if rule.is_none() && !decide { continue }
                let pick = rule.unwrap_or_else(|| *o.iter().find(|c| m.connectors.get(c).is_some_and(|k| !self.visited.contains(&k.dst))).unwrap_or(&o[0]));
                self.active.retain(|x| *x != a);
                self.follow(m, pick);
            } else {
                self.active.retain(|x| *x != a);
                for c in o { self.follow(m, c) }
            }
        }
        self.check_end(m);
    }
    fn check_end(&mut self, m: &Model) {
        if self.active.iter().any(|a| m.el(*a).is_some_and(|e| e.kind == "ActivityFinal")) || self.active.iter().all(|a| self.outs(m, *a).is_empty()) {
            self.running = false;
            self.log.push(if self.active.is_empty() { "Detenida: una unión espera un camino que no llegará".into() } else { "Fin de la simulación".into() });
        }
    }
    /// Porcentaje de elementos del diagrama visitados.
    pub fn coverage(&self, m: &Model) -> f32 {
        let Some(g) = m.diagrams.get(&self.diagram) else { return 0.0 };
        let c: HashSet<Id> = g.links.iter().filter_map(|l| m.connectors.get(&l.conn)).flat_map(|c| [c.src, c.dst]).collect();
        if c.is_empty() { 0.0 } else { self.visited.intersection(&c).count() as f32 / c.len() as f32 }
    }
}
