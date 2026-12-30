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
