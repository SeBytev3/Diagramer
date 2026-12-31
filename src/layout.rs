//! Acomodo automático de diagramas.
use crate::kinds;
use crate::model::*;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq)]
pub enum Style { Layers, LayersH, Circle, Grid }

pub fn arrange(m: &mut Model, did: Id, style: Style) {
    let Some(d) = m.diagrams.get(&did) else { return };
    if d.kind == "Sequence" { return sequence(m, did) }
    // Los contenedores no se mueven: lo suyo es agrupar a mano.
    let ids: Vec<Id> = d.nodes.iter().filter(|n| m.el(n.el).is_some_and(|e| !kinds::is_container(&e.kind))).map(|n| n.el).collect();
    if ids.is_empty() { return }
    let size: HashMap<Id, (f32, f32)> = d.nodes.iter().map(|n| (n.el, (n.w, n.h))).collect();
    let set: HashSet<Id> = ids.iter().copied().collect();
    let edges: Vec<(Id, Id)> = d.links.iter().filter(|l| !l.hidden).filter_map(|l| m.connectors.get(&l.conn))
        .filter(|c| c.src != c.dst && set.contains(&c.src) && set.contains(&c.dst))
        // El padre de una herencia va arriba aunque la flecha salga del hijo.
        .map(|c| if matches!(c.kind.as_str(), "Generalization" | "Realization" | "Nesting" | "ForeignKey") { (c.dst, c.src) } else { (c.src, c.dst) }).collect();
    let (x0, y0) = (60.0, 60.0);
    let mut pos: HashMap<Id, (f32, f32)> = HashMap::new();
    match style {
        Style::Circle => {
            let n = ids.len() as f32;
            let w = size.values().map(|s| s.0.max(s.1)).fold(0.0, f32::max) + 40.0;
            let r = (n * w / std::f32::consts::TAU).max(w);
            for (i, id) in ids.iter().enumerate() {
                let a = i as f32 / n * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                let s = size[id];
                pos.insert(*id, (x0 + r + w / 2.0 + r * a.cos() - s.0 / 2.0, y0 + r + w / 2.0 + r * a.sin() - s.1 / 2.0));
            }
        }
        Style::Grid => {
            let cols = (ids.len() as f32).sqrt().ceil() as usize;
            let (mut y, mut i) = (y0, 0);
            while i < ids.len() {
                let row = &ids[i..(i + cols).min(ids.len())];
                let mut x = x0;
                for id in row { pos.insert(*id, (x, y)); x += size[id].0 + 50.0 }
                y += row.iter().map(|i| size[i].1).fold(0.0, f32::max) + 50.0;
                i += cols;
            }
        }
        Style::Layers | Style::LayersH => {
            let horiz = style == Style::LayersH;
            // Rango por camino más largo, ignorando las aristas que cierran ciclos.
            let mut out: HashMap<Id, Vec<Id>> = HashMap::new();
            for (a, b) in &edges { out.entry(*a).or_default().push(*b) }
            let mut state: HashMap<Id, u8> = HashMap::new();
            let mut order = vec![];
            let mut dag: Vec<(Id, Id)> = vec![];
            let has_in: HashSet<Id> = edges.iter().map(|e| e.1).collect();
            let mut starts: Vec<Id> = ids.iter().copied().filter(|i| !has_in.contains(i)).collect();
            starts.extend(ids.iter().copied());
            for s in starts {
                if state.contains_key(&s) { continue }
                let mut st = vec![(s, 0usize)];
                state.insert(s, 1);
                while let Some((v, i)) = st.pop() {
                    match out.get(&v).and_then(|o| o.get(i)) {
                        Some(&w) => {
                            st.push((v, i + 1));
                            match state.get(&w) {
                                None => { state.insert(w, 1); dag.push((v, w)); st.push((w, 0)) }
                                Some(1) => {}
                                _ => dag.push((v, w)),
                            }
                        }
                        None => { state.insert(v, 2); order.push(v) }
                    }
                }
            }
            order.reverse();
            let mut rank: HashMap<Id, usize> = ids.iter().map(|i| (*i, 0)).collect();
            for v in &order { for (a, b) in dag.iter().filter(|e| e.0 == *v) { let r = rank[a] + 1; if rank[b] < r { rank.insert(*b, r); } } }
            let max = rank.values().max().copied().unwrap_or(0);
            let mut layers: Vec<Vec<Id>> = vec![vec![]; max + 1];
            for v in &order { layers[rank[v]].push(*v) }
            // Baricentro: cada elemento se acerca al promedio de sus vecinos.
            for pass in 0..8 {
                let at: HashMap<Id, f32> = layers.iter().flat_map(|l| l.iter().enumerate().map(|(i, v)| (*v, i as f32 - l.len() as f32 / 2.0))).collect();
                let it: Vec<usize> = if pass % 2 == 0 { (0..layers.len()).collect() } else { (0..layers.len()).rev().collect() };
                for r in it {
                    layers[r].sort_by(|a, b| {
                        let f = |v: &Id| { let n: Vec<f32> = dag.iter().filter_map(|(x, y)| if x == v { Some(at[y]) } else if y == v { Some(at[x]) } else { None }).collect(); if n.is_empty() { at[v] } else { n.iter().sum::<f32>() / n.len() as f32 } };
                        f(a).total_cmp(&f(b))
                    });
                }
            }
            let len = |v: &Id| if horiz { size[v].1 } else { size[v].0 };
            let dep = |v: &Id| if horiz { size[v].0 } else { size[v].1 };
            let gap = 46.0;
            let widest = layers.iter().map(|l| l.iter().map(|v| len(v) + gap).sum::<f32>()).fold(0.0, f32::max);
            let mut y = 0.0;
            for l in &layers {
                let total: f32 = l.iter().map(|v| len(v) + gap).sum();
                let deep = l.iter().map(dep).fold(0.0, f32::max);
                let mut x = (widest - total) / 2.0;
                for v in l {
                    let o = y + (deep - dep(v)) / 2.0;
                    pos.insert(*v, if horiz { (x0 + o, y0 + x) } else { (x0 + x, y0 + o) });
                    x += len(v) + gap;
                }
                y += deep + 72.0;
            }
        }
    }
    if let Some(d) = m.diagrams.get_mut(&did) {
        for n in &mut d.nodes { if let Some(p) = pos.get(&n.el) { n.x = p.0.round(); n.y = p.1.round() } }
        for l in &mut d.links { l.bends.clear() }
    }
}

fn sequence(m: &mut Model, did: Id) {
    let mut msgs: Vec<(Id, f32)> = m.connectors.values().filter(|c| c.seq_diagram == did).map(|c| (c.id, c.seq_y)).collect();
    msgs.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut y = 150.0;
    for (id, _) in &msgs {
        if let Some(c) = m.connectors.get_mut(id) { c.seq_y = y; y += if c.src == c.dst { 52.0 } else { 38.0 } }
    }
    let life: HashSet<Id> = m.elements.values().filter(|e| kinds::kind(&e.kind).shape == kinds::Shape::Lifeline).map(|e| e.id).collect();
    if let Some(d) = m.diagrams.get_mut(&did) {
        let mut v: Vec<&mut Node> = d.nodes.iter_mut().filter(|n| life.contains(&n.el)).collect();
        v.sort_by(|a, b| a.x.total_cmp(&b.x));
        let mut x = 60.0;
        for n in v { n.x = x; n.y = 60.0; n.h = (y - 30.0).max(200.0); x += n.w + 60.0 }
    }
}

// ---- Cajas y relaciones que siguen al modelo ----

/// Mide lo que necesita un elemento para que se lea todo.
pub type Sizer<'a> = &'a dyn Fn(&Element, &Node) -> (f32, f32);
/// Figuras que esconden contenido si quedan chicas; las demás conservan la medida que les dieron.
fn hides(e: &Element) -> bool { matches!(kinds::kind(&e.kind).shape, kinds::Shape::Class | kinds::Shape::Object | kinds::Shape::Note) }
fn is_life(m: &Model, i: Id) -> bool { m.el(i).is_some_and(|e| kinds::kind(&e.kind).shape == kinds::Shape::Lifeline) }

/// ¿Esta relación se dibuja en ese diagrama? En los de secuencia solo van sus mensajes y los enlaces a notas y marcos.
pub fn shows(m: &Model, d: &Diagram, c: &Connector) -> bool {
    if c.seq_diagram != 0 { return c.seq_diagram == d.id }
    d.kind != "Sequence" || (!kinds::is_message(&c.kind) && (c.kind == "NoteLink" || [c.src, c.dst].iter().any(|i| !is_life(m, *i) && m.el(*i).is_some_and(|e| e.kind != "Actor"))))
}
/// Da medida a las cajas que quedaron sin ella.
pub fn heal(m: &mut Model, did: Id, size: Sizer) {
    let Some(d) = m.diagrams.get_mut(&did) else { return };
    for n in d.nodes.iter_mut().filter(|n| !(n.w > 0.0 && n.h > 0.0)) {
        if let Some(e) = m.elements.get(&n.el) { let (w, h) = size(e, n); if !(n.w > 0.0) { n.w = w } if !(n.h > 0.0) { n.h = h } }
    }
}
/// Agranda las cajas cuyo contenido ya no cabe y corre lo que quede debajo o a la derecha.
pub fn grow(m: &mut Model, did: Id, which: &dyn Fn(Id) -> bool, wide: bool, size: Sizer) {
    let Some(mut g) = m.diagrams.get(&did).cloned() else { return };
    let boxes: HashSet<Id> = g.nodes.iter().map(|n| n.el).filter(|i| m.el(*i).is_some_and(|e| kinds::is_container(&e.kind))).collect();
    for i in 0..g.nodes.len() {
        let Some(e) = m.el(g.nodes[i].el).filter(|e| which(e.id) && hides(e)) else { continue };
        let (w, h) = size(e, &g.nodes[i]);
        let (dw, dh) = (if wide { w - g.nodes[i].w } else { 0.0 }, h - g.nodes[i].h);
        if dh > 0.5 { stretch(&mut g, i, dh, true, &boxes) }
        if dw > 0.5 { stretch(&mut g, i, dw, false, &boxes) }
    }
    m.diagrams.insert(did, g);
}
fn stretch(g: &mut Diagram, i: usize, by: f32, down: bool, boxes: &HashSet<Id>) {
    use crate::shapes::node_rect;
    let old = node_rect(&g.nodes[i]);
    let new = egui::Rect::from_min_max(old.min, old.max + if down { egui::vec2(0.0, by) } else { egui::vec2(by, 0.0) });
    let push = g.nodes.iter().enumerate().any(|(j, n)| j != i && !boxes.contains(&n.el) && { let r = node_rect(n); new.expand(10.0).intersects(r) && !old.expand(1.0).intersects(r) });
    let (edge, limit) = if down { (old.bottom(), new.bottom()) } else { (old.right(), new.right()) };
    for (j, n) in g.nodes.iter_mut().enumerate() {
        let r = node_rect(n);
        let (from, to) = if down { (r.top(), r.bottom()) } else { (r.left(), r.right()) };
        let (at, len) = if down { (&mut n.y, &mut n.h) } else { (&mut n.x, &mut n.w) };
        if j == i { *len += by }
        else if push && from >= edge - 1.0 { *at += by }
        else if boxes.contains(&n.el) {
            // Un marco crece con lo que tiene dentro.
            if push && to > edge { *len += by } else if r.contains_rect(old) && to < limit + 12.0 { *len = limit + 12.0 - from }
        }
    }
    if push { for b in g.links.iter_mut().flat_map(|l| &mut l.bends) { let v = if down { &mut b.1 } else { &mut b.0 }; if *v >= edge { *v += by } } }
}
/// Pone un mensaje al final de un diagrama de secuencia y alarga solo las líneas de vida.
pub fn message(m: &mut Model, did: Id, conn: Id) {
    let last = m.connectors.values().filter(|c| c.seq_diagram == did && c.id != conn).map(|c| c.seq_y).reduce(f32::max);
    let life: HashSet<Id> = m.elements.keys().copied().filter(|i| is_life(m, *i)).collect();
    let Some(d) = m.diagrams.get_mut(&did) else { return };
    let top = d.nodes.iter().filter(|n| life.contains(&n.el)).map(|n| n.y).fold(60.0, f32::max);
    let y = last.map(|y| y + 40.0).unwrap_or(top + crate::shapes::HEAD + 40.0);
    if d.links.iter().all(|l| l.conn != conn) { d.links.push(LinkView { conn, route: Route::Ortho, ..Default::default() }) }
    if d.kind == "Sequence" { for n in d.nodes.iter_mut().filter(|n| life.contains(&n.el)) { n.h = n.h.max(y + 50.0 - n.y) } }
    if let Some(c) = m.connectors.get_mut(&conn) { c.seq_diagram = did; c.seq_y = y }
}
/// Después de un cambio hecho sin mirar los diagramas (asistente o guion), los deja mostrando lo que dice el modelo.
/// Devuelve los diagramas bloqueados que no se pudieron ajustar.
pub fn settle(before: &Model, m: &mut Model, size: Sizer) -> Vec<Id> {
    let edited: HashSet<Id> = m.elements.values().filter(|e| before.el(e.id).is_some_and(|o| (&o.kind, &o.name, &o.stereotype, &o.notes, &o.attrs, &o.ops) != (&e.kind, &e.name, &e.stereotype, &e.notes, &e.attrs, &e.ops))).map(|e| e.id).collect();
    // Un mensaje sin diagrama va al primero de secuencia que tenga sus dos puntas.
    let loose: Vec<Connector> = m.connectors.values().filter(|c| c.seq_diagram == 0 && kinds::is_message(&c.kind) && !before.connectors.contains_key(&c.id)).cloned().collect();
    for c in loose {
        let d = m.diagrams.values().find(|d| d.kind == "Sequence" && !m.is_locked(d.id) && [c.src, c.dst].iter().all(|i| d.nodes.iter().any(|n| n.el == *i))).map(|d| d.id);
        if let Some(d) = d { message(m, d, c.id) }
    }
    let mut stuck = vec![];
    for did in m.diagrams.keys().copied().collect::<Vec<_>>() {
        if m.is_locked(did) {
            if m.diagrams[&did].nodes.iter().any(|n| edited.contains(&n.el) && m.el(n.el).is_some_and(|e| { let s = size(e, n); hides(e) && (s.0 > n.w + 0.5 || s.1 > n.h + 0.5) })) { stuck.push(did) }
            continue;
        }
        heal(m, did, size);
        if m.diagrams[&did].nodes.iter().any(|n| edited.contains(&n.el)) { grow(m, did, &|i| edited.contains(&i), true, size) }
        let d = &m.diagrams[&did];
        let here: HashSet<Id> = d.nodes.iter().map(|n| n.el).collect();
        let was: HashSet<Id> = before.diagrams.get(&did).map(|d| d.nodes.iter().map(|n| n.el).collect()).unwrap_or_default();
        let drawn: HashSet<Id> = d.links.iter().map(|l| l.conn).collect();
        let add: Vec<LinkView> = m.connectors.values().filter(|c| here.contains(&c.src) && here.contains(&c.dst) && !drawn.contains(&c.id))
            .filter(|c| !was.contains(&c.src) || !was.contains(&c.dst) || before.connectors.get(&c.id).is_none_or(|o| (o.src, o.dst) != (c.src, c.dst)))
            .filter(|c| shows(m, d, c)).map(|c| LinkView { conn: c.id, route: Route::Ortho, ..Default::default() }).collect();
        let gone: HashSet<Id> = drawn.into_iter().filter(|l| m.connectors.get(l).is_none_or(|c| !here.contains(&c.src) || !here.contains(&c.dst))).collect();
        if add.is_empty() && gone.is_empty() { continue }
        let d = m.diagrams.get_mut(&did).unwrap();
        d.links.retain(|l| !gone.contains(&l.conn));
        d.links.extend(add);
    }
    stuck
}
