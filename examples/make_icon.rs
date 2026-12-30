//! Prepara el icono: quita el papel blanco de la imagen y conserva la araña.
//! Uso: cargo run --example make_icon -- <imagen.png> <carpeta-destino>
use image::{imageops, Rgba, RgbaImage};

fn premul(img: &RgbaImage) -> image::Rgba32FImage {
    image::Rgba32FImage::from_fn(img.width(), img.height(), |x, y| {
        let p = img.get_pixel(x, y).0;
        let a = p[3] as f32 / 255.0;
        Rgba([p[0] as f32 / 255.0 * a, p[1] as f32 / 255.0 * a, p[2] as f32 / 255.0 * a, a])
    })
}
fn resize(img: &RgbaImage, s: u32) -> RgbaImage {
    let r = imageops::resize(&premul(img), s, s, imageops::FilterType::CatmullRom);
    RgbaImage::from_fn(s, s, |x, y| {
        let p = r.get_pixel(x, y).0;
        let a = p[3].clamp(0.0, 1.0);
        let c = |v: f32| if a <= 0.001 { 0 } else { (v / a * 255.0).clamp(0.0, 255.0) as u8 };
        Rgba([c(p[0]), c(p[1]), c(p[2]), (a * 255.0) as u8])
    })
}
fn flood(w: usize, h: usize, seeds: Vec<usize>, pass: impl Fn(usize) -> bool) -> Vec<bool> {
    let mut seen = vec![false; w * h];
    let mut st = Vec::new();
    for s in seeds { if pass(s) && !seen[s] { seen[s] = true; st.push(s) } }
    while let Some(i) = st.pop() {
        let (x, y) = (i % w, i / w);
        let mut go = |j: usize| if !seen[j] && pass(j) { seen[j] = true; st.push(j) };
        if x > 0 { go(i - 1) }
        if x + 1 < w { go(i + 1) }
        if y > 0 { go(i - w) }
        if y + 1 < h { go(i + w) }
    }
    seen
}
/// Fracción de píxeles marcados en una caja de radio r.
fn density(v: &[f32], w: usize, h: usize, r: i64) -> Vec<f32> {
    let mut s = vec![0f64; (w + 1) * (h + 1)];
    for y in 0..h { for x in 0..w {
        s[(y + 1) * (w + 1) + x + 1] = v[y * w + x] as f64 + s[y * (w + 1) + x + 1] + s[(y + 1) * (w + 1) + x] - s[y * (w + 1) + x];
    } }
    let mut o = vec![0f32; w * h];
    for y in 0..h as i64 { for x in 0..w as i64 {
        let (x0, x1) = ((x - r).max(0) as usize, (x + r + 1).min(w as i64) as usize);
        let (y0, y1) = ((y - r).max(0) as usize, (y + r + 1).min(h as i64) as usize);
        let t = s[y1 * (w + 1) + x1] - s[y0 * (w + 1) + x1] - s[y1 * (w + 1) + x0] + s[y0 * (w + 1) + x0];
        o[y as usize * w + x as usize] = (t / ((x1 - x0) * (y1 - y0)) as f64) as f32;
    } }
    o
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let src = image::open(&a[1]).expect("imagen").to_luma8();
    let out = std::path::Path::new(&a[2]);
    let (w, h) = (src.width() as usize, src.height() as usize);
    let lum: Vec<u8> = src.pixels().map(|p| p.0[0]).collect();
    let ink: Vec<f32> = lum.iter().map(|l| 1.0 - *l as f32 / 255.0).collect();
    let border: Vec<usize> = (0..w).flat_map(|x| [x, (h - 1) * w + x]).chain((0..h).flat_map(|y| [y * w, y * w + w - 1])).collect();
    let dens = density(&ink, w, h, 7);
    let bg = flood(w, h, border, |i| dens[i] < 0.17);
    // Solo la pieza más grande: la araña, sin las cajitas de la red
    let mut left: Vec<bool> = bg.iter().map(|b| !*b).collect();
    let mut best: Vec<bool> = vec![];
    let mut best_n = 0;
    for i in 0..w * h { if left[i] {
        let c = flood(w, h, vec![i], |j| left[j]);
        let n = c.iter().filter(|b| **b).count();
        for (l, b) in left.iter_mut().zip(&c) { if *b { *l = false } }
        if n > best_n { best_n = n; best = c }
    } }
    let body: Vec<f32> = best.iter().map(|b| if *b { 1.0 } else { 0.0 }).collect();
    let near = density(&body, w, h, 9);
    let core: Vec<bool> = near.iter().map(|d| *d > 0.985).collect();
    let halo: Vec<bool> = density(&body, w, h, 12).iter().map(|d| *d > 0.02).collect();
    let seeds: Vec<usize> = (0..w * h).filter(|i| bg[*i]).collect();
    let outside = flood(w, h, seeds, |i| lum[i] > 190 && !core[i]);
    let outv: Vec<f32> = outside.iter().map(|b| if *b { 1.0 } else { 0.0 }).collect();
    let edge = density(&outv, w, h, 1);
    let make = |web: bool| RgbaImage::from_fn(w as u32, h as u32, |x, y| {
        let i = y as usize * w + x as usize;
        if !web && !halo[i] { return Rgba([0, 0, 0, 0]) }
        if !halo[i] || (edge[i] > 0.0 && !core[i]) {
            let k = ((ink[i] - 0.05) / 0.95).clamp(0.0, 1.0);
            Rgba([18, 18, 20, (k * 255.0) as u8])
        } else { Rgba([lum[i], lum[i], lum[i], 255]) }
    });
    let (full, solo) = (make(true), make(false));
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for i in 0..w * h { if best[i] { x0 = x0.min(i % w); x1 = x1.max(i % w); y0 = y0.min(i / w); y1 = y1.max(i / w) } }
    let side = (x1 - x0).max(y1 - y0) + 30;
    let (cx, cy) = ((x0 + x1) / 2, (y0 + y1) / 2);
    let mut sq = RgbaImage::new(side as u32, side as u32);
    imageops::overlay(&mut sq, &solo, side as i64 / 2 - cx as i64, side as i64 / 2 - cy as i64);
    let solo = sq;
    resize(&full, 640).save(out.join("spider-web.png")).unwrap();
    resize(&solo, 256).save(out.join("spider.png")).unwrap();
    let frames: Vec<_> = [16u32, 20, 24, 32, 40, 48, 64, 128, 256].iter().map(|s| {
        let im = resize(if *s >= 128 { &full } else { &solo }, *s);
        image::codecs::ico::IcoFrame::as_png(im.as_raw(), *s, *s, image::ExtendedColorType::Rgba8).unwrap()
    }).collect();
    image::codecs::ico::IcoEncoder::new(std::fs::File::create(out.join("icon.ico")).unwrap()).encode_images(&frames).unwrap();
    // Vista previa sobre fondos claro, oscuro y de color
    let mut pv = RgbaImage::new(1200, 420);
    for (k, bgc) in [[250u8, 250, 250], [32, 32, 36], [196, 132, 52]].iter().enumerate() {
        let ox = k as i64 * 400;
        for y in 0..420 { for x in 0..400 { pv.put_pixel(ox as u32 + x, y, Rgba([bgc[0], bgc[1], bgc[2], 255])) } }
        imageops::overlay(&mut pv, &resize(&full, 300), ox + 5, 5);
        let mut px = ox + 5;
        for s in [16u32, 24, 32, 48, 64, 96] { imageops::overlay(&mut pv, &resize(&solo, s), px, 315); px += s as i64 + 8 }
    }
    if let Some(p) = a.get(3) { pv.save(p).unwrap() }
}
