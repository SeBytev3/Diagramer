//! La araña de Diagramer. Se dibuja desde el SVG a la medida exacta en que se va a ver, para que quede nítida en cualquier pantalla.
use image::RgbaImage;
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg;
use std::sync::OnceLock;

const SVG: &str = include_str!("../assets/arana.svg");

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Part {
    /// Solo la araña, para los tamaños chicos.
    Spider,
    /// Con la telaraña y los símbolos UML.
    Full,
}
fn tree() -> &'static usvg::Tree {
    static T: OnceLock<usvg::Tree> = OnceLock::new();
    T.get_or_init(|| usvg::Tree::from_str(SVG, &usvg::Options::default()).expect("araña incluida"))
}
/// Tinta de cada punto (0 a 255). La araña suelta llena el cuadro; dentro del dibujo completo queda en su lugar.
fn ink(n: u32, only: bool, part: Part) -> Vec<u8> {
    let mut map = Pixmap::new(n, n).expect("medida válida");
    let (t, k) = (tree(), n as f32);
    if only {
        let g = t.node_by_id("arana").expect("capa de la araña");
        let b = g.abs_layer_bounding_box().expect("la araña ocupa lugar");
        // `render_node` coloca la esquina del dibujo en el origen.
        let (s, x, y) = if part == Part::Full { let s = k / t.size().width(); (s, b.x() * s, b.y() * s) } else { let s = k * 0.98 / b.width().max(b.height()); (s, (k - b.width() * s) / 2.0, (k - b.height() * s) / 2.0) };
        resvg::render_node(g, Transform::from_scale(s, s).post_translate(x, y), &mut map.as_mut());
    } else {
        resvg::render(t, Transform::from_scale(k / t.size().width(), k / t.size().height()), &mut map.as_mut());
    }
    map.pixels().iter().map(|p| p.alpha()).collect()
}
/// Marca también los vecinos hasta `r` puntos de distancia, primero a lo ancho y después a lo alto.
fn spread(v: &[bool], n: usize, r: usize) -> Vec<bool> {
    let mut a = vec![false; v.len()];
    let mut b = vec![false; v.len()];
    for i in 0..v.len() { if v[i] { let (x, y) = (i % n, i / n); a[y * n + x.saturating_sub(r)..=y * n + (x + r).min(n - 1)].fill(true) } }
    for i in 0..a.len() { if a[i] { let (x, y) = (i % n, i / n); for q in y.saturating_sub(r)..=(y + r).min(n - 1) { b[q * n + x] = true } } }
    b
}
/// Interior de la silueta: lo que no se alcanza desde el borde sin cruzar el trazo.
fn body(ink: &[u8], n: usize) -> Vec<bool> {
    let r = (n / 110).max(1);
    let wall = spread(&ink.iter().map(|a| *a > 70).collect::<Vec<_>>(), n, r);
    let mut out = vec![false; wall.len()];
    let mut todo: Vec<usize> = (0..n).flat_map(|i| [i, (n - 1) * n + i, i * n, i * n + n - 1]).filter(|i| !wall[*i]).collect();
    while let Some(i) = todo.pop() {
        if out[i] || wall[i] { continue }
        out[i] = true;
        let (x, y) = (i % n, i / n);
        if x > 0 { todo.push(i - 1) }
        if x + 1 < n { todo.push(i + 1) }
        if y > 0 { todo.push(i - n) }
        if y + 1 < n { todo.push(i + n) }
    }
    spread(&out, n, r + 1).into_iter().map(|o| !o).collect()
}
/// Dibuja la araña en un cuadrado de `px` puntos sobre fondo transparente: negra con el cuerpo claro, o blanca para fondos oscuros.
pub fn draw(part: Part, px: u32, white: bool) -> RgbaImage {
    let px = px.clamp(8, 2048);
    // Se dibuja en grande y se promedia: así los pelos y la trama finos no se amontonan en tamaños chicos.
    let k = 448u32.div_ceil(px);
    let n = (px * k) as usize;
    let line = ink(n as u32, part == Part::Spider, part);
    let fill = if white { vec![] } else if part == Part::Full { body(&ink(n as u32, true, part), n) } else { body(&line, n) };
    let area = (k * k) as f32 * 255.0;
    RgbaImage::from_fn(px, px, |x, y| {
        let (mut a, mut l) = (0u32, 0u32);
        for j in y * k..(y + 1) * k { for i in x * k..(x + 1) * k {
            let q = j as usize * n + i as usize;
            let v = line[q] as u32;
            a += if !white && fill[q] { 255 } else { v };
            // Luz del punto: blanco del cuerpo donde no hay tinta.
            if !white && fill[q] { l += 255 - v }
        } }
        if white { image::Rgba([255, 255, 255, ((a as f32 / area).powf(if px <= 40 { 0.6 } else if px < 100 { 0.75 } else { 1.0 }) * 255.0).round() as u8]) }
        else { let c = if a > 0 { ((l as f32 / a as f32).powf(if px <= 40 { 1.5 } else { 1.0 }) * 250.0) as u8 } else { 0 }; image::Rgba([c, c, c, (a as f32 / area * 255.0).round() as u8]) }
    })
}
