//! Líneas en ángulo recto que rodean las cajas que encuentran en el camino.
use egui::{pos2, vec2, Pos2, Rect};
use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::hash::{Hash, Hasher};

/// ¿Alguno de los tramos toca el recuadro?
pub fn crosses(p: &[Pos2], r: Rect) -> bool { p.windows(2).any(|w| Rect::from_two_pos(w[0], w[1]).intersects(r)) }

thread_local! { static DONE: RefCell<HashMap<u64, Option<Vec<Pos2>>>> = RefCell::new(HashMap::new()); }
/// Cuánto comparten dos caminos: tramos que van uno encima del otro y harían creer que son la misma línea.
pub fn clash(p: &[Pos2], q: &[Pos2]) -> f32 { p.windows(2).map(|w| q.windows(2).map(|u| over(w[0], w[1], u[0], u[1])).sum::<f32>()).sum() }
fn over(a: Pos2, b: Pos2, c: Pos2, d: Pos2) -> f32 {
    let along = |a0: f32, a1: f32, b0: f32, b1: f32| (a0.max(a1).min(b0.max(b1)) - a0.min(a1).max(b0.min(b1))).max(0.0);
    let flat = |p: Pos2, q: Pos2| (p.y - q.y).abs() < 0.2;
    let up = |p: Pos2, q: Pos2| (p.x - q.x).abs() < 0.2;
    let l = if flat(a, b) && flat(c, d) && (a.y - c.y).abs() < 6.0 { along(a.x, b.x, c.x, d.x) } else if up(a, b) && up(c, d) && (a.x - c.x).abs() < 6.0 { along(a.y, b.y, c.y, d.y) } else { 0.0 };
    if l > 3.0 { l } else { 0.0 }
}
/// Camino de `a` a `b` sin pasar por `walls` ni encima de los caminos ya puestos. `off` separa líneas gemelas y `lane` la distancia a las cajas.
pub fn around(a: Rect, b: Rect, walls: &[Rect], off: f32, lane: f32, placed: &[&[Pos2]]) -> Option<Vec<Pos2>> {
    // El dibujo se repite muchas veces por segundo: cada camino se calcula una sola vez.
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for r in [a, b].iter().chain(walls) { for v in [r.min.x, r.min.y, r.max.x, r.max.y] { v.to_bits().hash(&mut h) } }
    for p in placed { p.len().hash(&mut h); for q in *p { (q.x.to_bits(), q.y.to_bits()).hash(&mut h) } }
    (off.to_bits(), lane.to_bits()).hash(&mut h);
    let k = h.finish();
    if let Some(p) = DONE.with(|d| d.borrow().get(&k).cloned()) { return p }
    // Si el camino hallado se monta en otro, se abren carriles junto a ese otro y se busca de nuevo.
    let p = [lane, 12.0, 7.0].into_iter().find_map(|l| {
        let mut near: Vec<usize> = (0..placed.len()).filter(|i| { let e = placed[*i]; e.first().into_iter().chain(e.last()).any(|q| a.expand(1.0).contains(*q) || b.expand(1.0).contains(*q)) }).collect();
        let mut best = find(a, b, walls, off, l, placed, &near)?;
        for _ in 0..3 {
            let hit: Vec<usize> = (0..placed.len()).filter(|i| !near.contains(i) && clash(&best, placed[*i]) > 0.0).collect();
            if hit.is_empty() { break }
            near.extend(hit);
            best = find(a, b, walls, off, l, placed, &near)?;
        }
        Some(best)
    });
    DONE.with(|d| { let mut d = d.borrow_mut(); if d.len() > 4000 { d.clear() } d.insert(k, p.clone()) });
    p
}

const DIRS: [(f32, f32); 4] = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)];
struct Port { at: Pos2, out: Pos2, dir: usize, cost: f32 }
fn find(a: Rect, b: Rect, walls: &[Rect], off: f32, lane: f32, placed: &[&[Pos2]], near: &[usize]) -> Option<Vec<Pos2>> {
    const TURN: f32 = 45.0;
    const SHARED: f32 = 8.0;
    let extra = |p: Pos2, q: Pos2| placed.iter().map(|o| clash(&[p, q], o)).sum::<f32>() * SHARED;
    // Salida por el centro de cada lado, o un poco corrida si el centro ya está ocupado.
    let ports = |r: Rect| -> Vec<Port> { DIRS.iter().enumerate().flat_map(|(dir, (x, y))| {
        let half = if *x != 0.0 { r.height() / 2.0 } else { r.width() / 2.0 };
        let shifts: &[f32] = if near.is_empty() || half < 20.0 { &[0.0] } else { &[0.0, -0.45, 0.45] };
        shifts.iter().map(move |s| {
            let o = (off + s * half).clamp(-(half - 3.0).max(0.0), (half - 3.0).max(0.0));
            let at = r.center() + vec2(x * r.width() / 2.0, y * r.height() / 2.0) + if *x != 0.0 { vec2(0.0, o) } else { vec2(o, 0.0) };
            Port { at, out: at + vec2(x * lane, y * lane), dir, cost: s.abs() * 20.0 }
        })
    }).collect() };
    let (pa, pb) = (ports(a), ports(b));
    let solid: Vec<Rect> = walls.iter().chain([&a, &b]).map(|r| r.expand(4.0)).collect();
    let (mut xs, mut ys): (Vec<f32>, Vec<f32>) = pa.iter().chain(&pb).map(|p| (p.out.x, p.out.y)).unzip();
    for r in walls.iter().chain([&a, &b]) { xs.extend([r.left() - lane, r.right() + lane]); ys.extend([r.top() - lane, r.bottom() + lane]) }
    for w in near.iter().flat_map(|i| placed[*i].windows(2)) { if (w[0].x - w[1].x).abs() < 0.2 { xs.extend([w[0].x - 9.0, w[0].x + 9.0]) } else { ys.extend([w[0].y - 9.0, w[0].y + 9.0]) } }
    for v in [&mut xs, &mut ys] { v.sort_by(f32::total_cmp); v.dedup_by(|p, q| (*p - *q).abs() < 0.05) }
    let (w, h) = (xs.len(), ys.len());
    let line = |v: &[f32], x: f32| v.iter().position(|q| (q - x).abs() < 0.06).unwrap_or(0);
    // Tramos prohibidos entre puntos vecinos de la cuadrícula.
    let (mut hz, mut vt) = (vec![false; w * h], vec![false; w * h]);
    for r in &solid {
        for y in 0..h { if ys[y] > r.top() && ys[y] < r.bottom() { for x in 0..w - 1 { if xs[x + 1] > r.left() && xs[x] < r.right() { hz[y * w + x] = true } } } }
        for x in 0..w { if xs[x] > r.left() && xs[x] < r.right() { for y in 0..h - 1 { if ys[y + 1] > r.top() && ys[y] < r.bottom() { vt[y * w + x] = true } } } }
    }
    // Ir por encima de otra línea se puede, pero sale caro.
    let (mut hc, mut vc) = (vec![0.0f32; w * h], vec![0.0f32; w * h]);
    for s in placed.iter().flat_map(|p| p.windows(2)) {
        let (p, q) = (s[0].min(s[1]), s[0].max(s[1]));
        if q.y - p.y < 0.2 { for y in 0..h { if (ys[y] - p.y).abs() < 6.0 { for x in 0..w - 1 { let l = xs[x + 1].min(q.x) - xs[x].max(p.x); if l > 0.0 { hc[y * w + x] += l * SHARED } } } } }
        if q.x - p.x < 0.2 { for x in 0..w { if (xs[x] - p.x).abs() < 6.0 { for y in 0..h - 1 { let l = ys[y + 1].min(q.y) - ys[y].max(p.y); if l > 0.0 { vc[y * w + x] += l * SHARED } } } } }
    }
    let free = |p: &Port| !walls.iter().any(|r| r.expand(4.0).contains(p.out) || crosses(&[p.at, p.out], r.expand(1.0))) && !solid.iter().rev().take(2).any(|r| r.shrink(0.5).contains(p.out));
    let mut best = vec![f32::MAX; w * h * 4];
    let mut from = vec![usize::MAX; w * h * 4];
    let mut q: BinaryHeap<Reverse<(u64, usize)>> = BinaryHeap::new();
    let cell_of = |p: &Port| line(&ys, p.out.y) * w + line(&xs, p.out.x);
    for p in pa.iter().filter(|p| free(p)) {
        let (i, c) = (cell_of(p) * 4 + p.dir, p.cost + extra(p.at, p.out));
        if c < best[i] { best[i] = c; q.push(Reverse(((c * 16.0) as u64, i))) }
    }
    let goals: Vec<(usize, usize, f32)> = pb.iter().enumerate().filter(|(_, p)| free(p)).map(|(k, p)| (cell_of(p), k, p.cost + extra(p.at, p.out))).collect();
    let mut end: Option<(f32, usize, usize)> = None;
    while let Some(Reverse((c, s))) = q.pop() {
        let cost = c as f32 / 16.0;
        if cost > best[s] + 0.5 { continue }
        if end.is_some_and(|e| e.0 <= cost) { break }
        let (cell, dir) = (s / 4, s % 4);
        for (g, k, c) in &goals {
            // Se llega de frente al lado elegido; volver sobre sí mismo no vale.
            let turn = match (dir + 6 - pb[*k].dir) % 4 { 0 => 0.0, 2 => continue, _ => TURN } + c;
            if cell == *g && end.is_none_or(|e| cost + turn < e.0) { end = Some((cost + turn, s, *k)) }
        }
        let (x, y) = (cell % w, cell / w);
        for nd in 0..4 {
            if nd == (dir + 2) % 4 { continue }
            let (to, step) = match nd {
                0 if x + 1 < w && !hz[cell] => (cell + 1, xs[x + 1] - xs[x] + hc[cell]),
                1 if y + 1 < h && !vt[cell] => (cell + w, ys[y + 1] - ys[y] + vc[cell]),
                2 if x > 0 && !hz[cell - 1] => (cell - 1, xs[x] - xs[x - 1] + hc[cell - 1]),
                3 if y > 0 && !vt[cell - w] => (cell - w, ys[y] - ys[y - 1] + vc[cell - w]),
                _ => continue,
            };
            let (c, t) = (cost + step + if nd == dir { 0.0 } else { TURN }, to * 4 + nd);
            if c + 0.01 < best[t] { best[t] = c; from[t] = s; q.push(Reverse(((c * 16.0) as u64, t))) }
        }
    }
    let (_, mut s, d) = end?;
    let mut v = vec![pb[d].at, pb[d].out];
    loop {
        v.push(pos2(xs[s / 4 % w], ys[s / 4 / w]));
        if from[s] == usize::MAX { break }
        s = from[s];
    }
    // La salida es la que lleva a ese primer punto en esa dirección.
    v.push(pa.iter().filter(|p| free(p) && cell_of(p) * 4 + p.dir == s).min_by(|x, y| x.cost.total_cmp(&y.cost))?.at);
    v.reverse();
    // Se quitan los puntos repetidos y los que están en medio de un tramo recto.
    let mut out: Vec<Pos2> = vec![];
    for p in v {
        if out.last().is_some_and(|q| q.distance(p) < 0.1) { continue }
        if let [.., a, b] = out[..] { if ((a.x - b.x).abs() < 0.1 && (b.x - p.x).abs() < 0.1) || ((a.y - b.y).abs() < 0.1 && (b.y - p.y).abs() < 0.1) { out.pop(); } }
        out.push(p);
    }
    (out.len() > 1).then_some(out)
}
