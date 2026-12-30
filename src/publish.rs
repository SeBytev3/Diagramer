//! Documentos PDF y Word (DOCX) escritos sin programas externos.
use crate::kinds;
use crate::model::*;
use crate::report::{diagram_scene, relations, Options};
use crate::scene::{esc, svg_to_png};
use std::fmt::Write as _;
use std::io::Write as _;

pub enum Block { Title(usize, String), Text(String), Small(String), Image(Vec<u8>, u32, u32, String), Table(Vec<Vec<String>>), Break }

pub fn blocks(ctx: &egui::Context, m: &Model, root: Id, op: &Options) -> Vec<Block> {
    let mut v = vec![];
    let k = m.children_index();
    fn walk(k: &Children, id: Id, d: usize, v: &mut Vec<(Id, usize)>) { v.push((id, d)); for c in k.packages.get(&id).into_iter().flatten() { walk(k, *c, d + 1, v) } }
    let mut ps = vec![];
    walk(&k, root, 1, &mut ps);
    for (p, d) in ps {
        let Some(pk) = m.packages.get(&p) else { continue };
        v.push(Block::Title(d.min(4), pk.name.clone()));
        if !pk.notes.is_empty() { v.push(Block::Text(pk.notes.clone())) }
        if op.diagrams { for g in m.diagrams.values().filter(|g| m.package_of(g.parent) == p && !g.nodes.is_empty()) {
            if let Ok(png) = svg_to_png(&diagram_scene(ctx, m, g).to_svg(&g.name), 1.8) {
                if let Ok(i) = image::load_from_memory(&png) { v.push(Block::Image(png, i.width(), i.height(), format!("{} ({})", g.name, kinds::diagram(&g.kind).label))) }
            }
            if !g.notes.is_empty() { v.push(Block::Text(g.notes.clone())) }
        } }
        if !op.details { continue }
        for e in m.elements.values().filter(|e| m.package_of(e.parent) == p && !e.name.is_empty() && !matches!(e.kind.as_str(), "Initial" | "ActivityFinal" | "FlowFinal" | "Fork" | "Note")) {
            v.push(Block::Title(5, e.name.clone()));
            v.push(Block::Small(format!("{} · {} · versión {}{}", kinds::label(&e.kind), e.status, e.version, if e.author.is_empty() { String::new() } else { format!(" · {}", e.author) })));
            for t in [&e.notes, &e.doc] { if !t.is_empty() { v.push(Block::Text(t.clone())) } }
            let mut t = |h: &[&str], rows: Vec<Vec<String>>| if !rows.is_empty() { v.push(Block::Table([h.iter().map(|s| s.to_string()).collect()].into_iter().chain(rows).collect())) };
            t(&["Atributo", "Tipo", "Notas"], e.attrs.iter().map(|a| vec![format!("{} {}", a.vis.sign(), a.name), a.ty.clone(), a.notes.clone()]).collect());
            t(&["Operación", "Notas"], e.ops.iter().map(|a| vec![format!("{} {}", a.vis.sign(), a.signature()), a.notes.clone()]).collect());
            t(&["Regla", "Tipo", "Estado", "Descripción"], e.rules.iter().map(|r| vec![r.name.clone(), r.kind.clone(), r.state.clone(), r.text.clone()]).collect());
            t(&["Escenario", "Pasos"], e.scenarios.iter().map(|s| vec![s.name.clone(), s.steps.iter().enumerate().map(|(i, x)| format!("{}. {}{}", i + 1, x.text, if x.branch.is_empty() { String::new() } else { format!(" (si no: {})", x.branch) })).collect::<Vec<_>>().join("\n")]).collect());
            t(&["Prueba", "Entrada", "Esperado", "Resultado"], m.tests.iter().filter(|x| x.element == e.id).map(|x| vec![x.name.clone(), x.input.clone(), x.expected.clone(), x.result.clone()]).collect());
            t(&["Relación", "Con"], relations(m, e.id).into_iter().map(|r| vec![r.0, r.1]).collect());
        }
    }
    if op.glossary && !m.glossary.is_empty() { v.push(Block::Title(1, "Glosario".into())); v.push(Block::Table([vec!["Término".into(), "Significado".into()]].into_iter().chain(m.glossary.iter().map(|t| vec![t.term.clone(), t.meaning.clone()])).collect())) }
    if op.management && !m.tasks.is_empty() { v.push(Block::Title(1, "Gestión del proyecto".into())); v.push(Block::Table([["Título", "Tipo", "Estado", "Responsable", "Avance"].map(|s| s.to_string()).to_vec()].into_iter().chain(m.tasks.iter().map(|t| vec![t.title.clone(), t.kind.clone(), t.state.clone(), t.owner.clone(), format!("{} %", t.percent)])).collect())) }
    v
}

// ---- PDF ----
const HELV: [u16; 95] = [278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584];
/// Letra equivalente en la codificación occidental que usan las fuentes estándar de PDF.
fn ansi(c: char) -> u8 {
    match c { ' '..='~' | '\u{a0}'..='\u{ff}' => c as u32 as u8, '–' => 0x96, '—' => 0x97, '‘' => 0x91, '’' => 0x92, '“' => 0x93, '”' => 0x94, '•' => 0x95, '…' => 0x85, '€' => 0x80, '→' => b'>', '←' => b'<', '›' => 0x9b, '\t' => b' ', _ => b'?' }
}
fn width(s: &str, size: f32, bold: bool) -> f32 {
    s.chars().map(|c| {
        let b = match c { 'á' | 'à' | 'ä' | 'â' => 'a', 'é' | 'è' | 'ë' | 'ê' => 'e', 'í' | 'ì' | 'ï' => 'i', 'ó' | 'ò' | 'ö' | 'ô' => 'o', 'ú' | 'ù' | 'ü' => 'u', 'ñ' => 'n', 'Á' => 'A', 'É' => 'E', 'Í' => 'I', 'Ó' => 'O', 'Ú' => 'U', 'Ñ' => 'N', c => c };
        if (' '..='~').contains(&b) { HELV[b as usize - 32] as f32 } else { 600.0 }
    }).sum::<f32>() * size / 1000.0 * if bold { 1.06 } else { 1.0 }
}
fn wrap(s: &str, size: f32, bold: bool, max: f32) -> Vec<String> {
    let mut out = vec![];
    for p in s.lines() {
        let mut l = String::new();
        for w in p.split_whitespace() {
            let mut w = w.to_string();
            // Una palabra más ancha que la columna se parte.
            while width(&w, size, bold) > max && w.chars().count() > 1 {
                if !l.is_empty() { out.push(std::mem::take(&mut l)) }
                let mut n = w.chars().count();
                while n > 1 && width(&w.chars().take(n).collect::<String>(), size, bold) > max { n -= 1 }
                out.push(w.chars().take(n).collect());
                w = w.chars().skip(n).collect();
            }
            let t = if l.is_empty() { w.clone() } else { format!("{l} {w}") };
            if width(&t, size, bold) > max && !l.is_empty() { out.push(std::mem::replace(&mut l, w)) } else { l = t }
        }
        out.push(l);
    }
    if out.is_empty() { out.push(String::new()) }
    out
}
struct Pdf { objs: Vec<Vec<u8>>, pages: Vec<(Vec<u8>, Vec<usize>)>, y: f32, marks: Vec<(usize, String, usize, f32)> }
const W: f32 = 595.0;
const H: f32 = 842.0;
const M: f32 = 56.0;
impl Pdf {
    fn obj(&mut self, b: Vec<u8>) -> usize { self.objs.push(b); self.objs.len() }
    fn stream(&mut self, dict: &str, data: &[u8]) -> usize {
        let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
        let _ = z.write_all(data);
        let z = z.finish().unwrap_or_default();
        let mut b = format!("<< {dict} /Filter /FlateDecode /Length {} >>\nstream\n", z.len()).into_bytes();
        b.extend(z);
        b.extend(b"\nendstream");
        self.obj(b)
    }
    fn page(&mut self) { self.pages.push((vec![], vec![])); self.y = H - M }
    fn need(&mut self, h: f32) { if self.y - h < M { self.page() } }
    fn cmd(&mut self, s: &str) { let p = self.pages.last_mut().unwrap(); p.0.extend(s.as_bytes()); p.0.push(b'\n') }
    fn text(&mut self, x: f32, y: f32, s: &str, size: f32, bold: bool, gray: f32) {
        let mut b = format!("BT /{} {size} Tf {gray} g {x:.1} {y:.1} Td (", if bold { "F2" } else { "F1" }).into_bytes();
        for c in s.chars() { let c = ansi(c); if matches!(c, b'(' | b')' | b'\\') { b.push(b'\\') } b.push(c) }
        b.extend(b") Tj ET\n");
        self.pages.last_mut().unwrap().0.extend(b);
    }
    fn para(&mut self, s: &str, size: f32, bold: bool, gray: f32) {
        for l in wrap(s, size, bold, W - 2.0 * M) { self.need(size * 1.45); self.y -= size * 1.45; let y = self.y; self.text(M, y, &l, size, bold, gray) }
    }
}
pub fn pdf(m: &Model, bs: &[Block]) -> Vec<u8> {
    let mut p = Pdf { objs: vec![vec![], vec![], b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec(), b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>".to_vec()], pages: vec![], y: 0.0, marks: vec![] };
    p.page();
    p.y = H * 0.62;
    p.para(&m.name, 30.0, true, 0.12);
    p.y -= 8.0;
    p.para(&format!("{} elementos · {} diagramas", m.elements.len(), m.diagrams.len()), 12.0, false, 0.4);
    if !m.author.is_empty() { p.para(&m.author, 12.0, false, 0.4) }
    p.para(&now_text(), 12.0, false, 0.4);
    p.page();
    for b in bs {
        match b {
            Block::Break => p.page(),
            Block::Title(l, t) => {
                let z = [22.0, 20.0, 17.0, 15.0, 13.5, 12.0][(*l).min(5)];
                // Un título nunca queda solo al pie de la página.
                p.need(z * 1.4 + 90.0);
                p.y -= if *l == 5 { 10.0 } else { 16.0 };
                let (n, y) = (p.pages.len() - 1, p.y);
                p.marks.push(((*l).max(1), t.clone(), n, y));
                p.para(t, z, true, 0.1);
                if *l < 3 { let y = p.y - 5.0; p.cmd(&format!("0.13 0.38 0.66 RG 1.2 w {M} {y:.1} m {:.1} {y:.1} l S", W - M)); p.y -= 8.0 }
            }
            Block::Text(t) => { p.para(t, 10.5, false, 0.15); p.y -= 4.0 }
            Block::Small(t) => p.para(t, 9.0, false, 0.45),
            Block::Image(png, w, h, cap) => {
                let Ok(i) = image::load_from_memory(png) else { continue };
                // El fondo transparente pasa a blanco.
                let rgb: Vec<u8> = i.to_rgba8().pixels().flat_map(|q| { let a = q[3] as u32; [0, 1, 2].map(|k| ((q[k] as u32 * a + 255 * (255 - a)) / 255) as u8) }).collect();
                let id = p.stream(&format!("/Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8"), &rgb);
                let k = ((W - 2.0 * M) / *w as f32).min((H - 2.0 * M - 40.0) / *h as f32).min(0.5);
                let (iw, ih) = (*w as f32 * k, *h as f32 * k);
                p.need(ih + 26.0);
                p.y -= ih + 6.0;
                let y = p.y;
                p.pages.last_mut().unwrap().1.push(id);
                p.cmd(&format!("q {iw:.1} 0 0 {ih:.1} {:.1} {y:.1} cm /I{id} Do Q", (W - iw) / 2.0));
                p.y -= 13.0;
                let y = p.y;
                p.text((W - width(cap, 9.0, false)) / 2.0, y, cap, 9.0, false, 0.45);
                p.y -= 8.0;
            }
            Block::Table(rows) => {
                let n = rows.iter().map(|r| r.len()).max().unwrap_or(1);
                // Cada columna recibe ancho según el texto que lleva.
                let need: Vec<f32> = (0..n).map(|c| rows.iter().map(|r| r.get(c).map(|s| s.lines().map(|l| width(l, 9.0, false)).fold(0.0, f32::max)).unwrap_or(0.0)).fold(40.0, f32::max).min(260.0) + 10.0).collect();
                let sum: f32 = need.iter().sum();
                let ws: Vec<f32> = need.iter().map(|x| x / sum * (W - 2.0 * M)).collect();
                p.y -= 6.0;
                for (i, r) in rows.iter().enumerate() {
                    let cells: Vec<Vec<String>> = (0..n).map(|c| wrap(r.get(c).map(|s| s.as_str()).unwrap_or(""), 9.0, i == 0, ws[c] - 8.0)).collect();
                    let mut from = 0;
                    let all = cells.iter().map(|c| c.len()).max().unwrap_or(1);
                    // El encabezado nunca queda solo al final de una página.
                    if i == 0 { p.need(all as f32 * 12.0 + 30.0) }
                    // Una fila larguísima continúa en la página siguiente.
                    while from < all {
                        p.need(18.0);
                        let fit = (((p.y - M - 6.0) / 12.0) as usize).clamp(1, all - from);
                        let h = fit as f32 * 12.0 + 6.0;
                        p.y -= h;
                        let y = p.y;
                        if i == 0 { p.cmd(&format!("0.9 0.94 0.98 rg {M} {y:.1} {:.1} {h:.1} re f", W - 2.0 * M)) }
                        let mut x = M;
                        for (c, ls) in cells.iter().enumerate() {
                            p.cmd(&format!("0.78 0.82 0.87 RG 0.6 w {x:.1} {y:.1} {:.1} {h:.1} re S", ws[c]));
                            for (j, l) in ls.iter().skip(from).take(fit).enumerate() { p.text(x + 4.0, y + h - 12.0 - j as f32 * 12.0, l, 9.0, i == 0, 0.15) }
                            x += ws[c];
                        }
                        from += fit;
                    }
                }
                p.y -= 8.0;
            }
        }
    }
    let total = p.pages.len();
    let first = p.objs.len() + 1;
    // Por cada página: contenido y luego la página.
    for i in 0..total {
        let (mut c, imgs) = std::mem::take(&mut p.pages[i]);
        if i > 0 { let t = format!("{} / {total}", i + 1); c.extend(format!("BT /F1 9 Tf 0.5 g {:.1} 30 Td ({t}) Tj ET\n", W - M - width(&t, 9.0, false)).as_bytes()) }
        let id = p.stream("", &c);
        let x: String = imgs.iter().map(|i| format!("/I{i} {i} 0 R ")).collect();
        p.obj(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {W} {H}] /Contents {id} 0 R /Resources << /Font << /F1 3 0 R /F2 4 0 R >> /XObject << {x}>> >> >>").into_bytes());
    }
    let page = |i: usize| first + i * 2 + 1;
    let kids: String = (0..total).map(|i| format!("{} 0 R ", page(i))).collect();
    p.objs[1] = format!("<< /Type /Pages /Count {total} /Kids [{kids}] >>").into_bytes();
    // Marcadores para saltar entre secciones: un solo nivel, con sangría en el texto.
    let marks: Vec<_> = std::mem::take(&mut p.marks).into_iter().filter(|k| k.0 < 5).collect();
    let out = p.objs.len() + 1;
    if !marks.is_empty() {
        p.obj(format!("<< /Type /Outlines /First {} 0 R /Last {} 0 R /Count {} >>", out + 1, out + marks.len(), marks.len()).into_bytes());
        for (i, (l, t, pg, y)) in marks.iter().enumerate() {
            let hex: String = format!("{}{t}", "   ".repeat(l - 1)).encode_utf16().map(|u| format!("{u:04X}")).collect();
            let mut s = format!("<< /Title <FEFF{hex}> /Parent {out} 0 R /Dest [{} 0 R /XYZ 0 {:.0} 0]", page(*pg), y + 4.0);
            if i > 0 { let _ = write!(s, " /Prev {} 0 R", out + i); }
            if i + 1 < marks.len() { let _ = write!(s, " /Next {} 0 R", out + i + 2); }
            p.obj((s + " >>").into_bytes());
        }
    }
    p.objs[0] = format!("<< /Type /Catalog /Pages 2 0 R /Lang (es){} >>", if marks.is_empty() { String::new() } else { format!(" /Outlines {out} 0 R /PageMode /UseOutlines") }).into_bytes();
    let mut o = b"%PDF-1.5\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut at = vec![];
    for (i, b) in p.objs.iter().enumerate() { at.push(o.len()); o.extend(format!("{} 0 obj\n", i + 1).as_bytes()); o.extend(b); o.extend(b"\nendobj\n") }
    let x = o.len();
    o.extend(format!("xref\n0 {}\n0000000000 65535 f \n", at.len() + 1).as_bytes());
    for a in &at { o.extend(format!("{a:010} 00000 n \n").as_bytes()) }
    o.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{x}\n%%EOF\n", at.len() + 1).as_bytes());
    o
}

// ---- DOCX ----
pub fn zip(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let (mut o, mut dir) = (vec![], vec![]);
    for (n, d) in files {
        let mut c = flate2::Crc::new();
        c.update(d);
        let mut z = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::default());
        let _ = z.write_all(d);
        let z = z.finish().unwrap_or_default();
        let at = o.len() as u32;
        // Fecha fija: 1 de enero de 1980, la mínima que admite el formato.
        let mut h = vec![];
        for v in [20u16, 0x800, 8, 0, 0x21] { h.extend(v.to_le_bytes()) }
        for v in [c.sum(), z.len() as u32, d.len() as u32] { h.extend(v.to_le_bytes()) }
        h.extend((n.len() as u16).to_le_bytes());
        h.extend(0u16.to_le_bytes());
        o.extend(b"PK\x03\x04"); o.extend(&h); o.extend(n.as_bytes()); o.extend(z);
        dir.extend(b"PK\x01\x02"); dir.extend(20u16.to_le_bytes()); dir.extend(&h);
        dir.extend([0u8; 10]); dir.extend(at.to_le_bytes()); dir.extend(n.as_bytes());
    }
    let at = o.len() as u32;
    o.extend(&dir);
    o.extend(b"PK\x05\x06\0\0\0\0");
    for _ in 0..2 { o.extend((files.len() as u16).to_le_bytes()) }
    o.extend((dir.len() as u32).to_le_bytes()); o.extend(at.to_le_bytes()); o.extend(0u16.to_le_bytes());
    o
}
pub fn docx(m: &Model, bs: &[Block]) -> Vec<u8> {
    let run = |t: &str, pr: &str| -> String { t.split('\n').enumerate().map(|(i, l)| format!("<w:r>{}{}<w:t xml:space=\"preserve\">{}</w:t></w:r>", if pr.is_empty() { String::new() } else { format!("<w:rPr>{pr}</w:rPr>") }, if i > 0 { "<w:br/>" } else { "" }, esc(&l.chars().filter(|c| !c.is_control()).collect::<String>()))).collect() };
    let para = |st: &str, t: &str| format!("<w:p><w:pPr><w:pStyle w:val=\"{st}\"/></w:pPr>{}</w:p>", run(t, ""));
    let mut b = para("Title", &m.name) + &para("Subtitle", &format!("{} · {} elementos · {} diagramas", now_text(), m.elements.len(), m.diagrams.len()));
    b += "<w:p><w:r><w:fldChar w:fldCharType=\"begin\" w:dirty=\"true\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> TOC \\o \"1-3\" \\h \\z </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>Índice: haz clic derecho aquí y elige Actualizar campos</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r></w:p>";
    let mut files = vec![];
    let mut rels = String::new();
    for x in bs {
        match x {
            Block::Title(l, t) => b += &para(&format!("Heading{}", (*l).clamp(1, 5)), t),
            Block::Text(t) => b += &para("Normal", t),
            Block::Small(t) => b += &para("Small", t),
            Block::Break => b += "<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>",
            Block::Image(png, w, h, cap) => {
                let n = files.len() + 1;
                files.push((format!("word/media/image{n}.png"), png.clone()));
                let _ = write!(rels, "<Relationship Id=\"img{n}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/image{n}.png\"/>");
                // 6 pulgadas de ancho útil y 7,8 de alto como máximo.
                let k = (5_486_400.0 / *w as f64).min(7_132_320.0 / *h as f64).min(5000.0);
                let (cx, cy) = ((*w as f64 * k) as u64, (*h as f64 * k) as u64);
                let _ = write!(b, "<w:p><w:pPr><w:jc w:val=\"center\"/></w:pPr><w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:docPr id=\"{n}\" name=\"Diagrama {n}\" descr=\"{0}\"/><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic><pic:nvPicPr><pic:cNvPr id=\"{n}\" name=\"{0}\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"img{n}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>", esc(cap));
                b += &para("Caption", cap);
            }
            Block::Table(rows) => {
                let n = rows.iter().map(|r| r.len()).max().unwrap_or(1);
                b += "<w:tbl><w:tblPr><w:tblW w:w=\"5000\" w:type=\"pct\"/><w:tblBorders>";
                for s in ["top", "left", "bottom", "right", "insideH", "insideV"] { let _ = write!(b, "<w:{s} w:val=\"single\" w:sz=\"4\" w:color=\"C8D0DB\"/>"); }
                b += "</w:tblBorders></w:tblPr><w:tblGrid>";
                for _ in 0..n { let _ = write!(b, "<w:gridCol w:w=\"{}\"/>", 9000 / n); }
                b += "</w:tblGrid>";
                for (i, r) in rows.iter().enumerate() {
                    b += "<w:tr>";
                    for c in 0..n { let _ = write!(b, "<w:tc><w:tcPr>{}</w:tcPr><w:p><w:pPr><w:pStyle w:val=\"Cell\"/></w:pPr>{}</w:p></w:tc>", if i == 0 { "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"E6EEF7\"/>" } else { "" }, run(r.get(c).map(|s| s.as_str()).unwrap_or(""), if i == 0 { "<w:b/>" } else { "" })); }
                    b += "</w:tr>";
                }
                b += "</w:tbl><w:p><w:pPr><w:pStyle w:val=\"Small\"/></w:pPr></w:p>";
            }
        }
    }
    const X: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
    let doc = format!("{X}<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><w:body>{b}<w:sectPr><w:pgSz w:w=\"12240\" w:h=\"15840\"/><w:pgMar w:top=\"1300\" w:right=\"1300\" w:bottom=\"1300\" w:left=\"1300\" w:header=\"600\" w:footer=\"600\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>");
    let mut st = String::from("<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Segoe UI\" w:hAnsi=\"Segoe UI\" w:cs=\"Segoe UI\"/><w:sz w:val=\"21\"/><w:lang w:val=\"es-419\"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after=\"100\"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style>");
    for (id, name, ppr, rpr) in [("Title", "Title", "<w:spacing w:before=\"2400\" w:after=\"120\"/>", "<w:b/><w:sz w:val=\"60\"/>"), ("Subtitle", "Subtitle", "<w:spacing w:after=\"600\"/>", "<w:color w:val=\"6A7380\"/>"), ("Caption", "caption", "<w:jc w:val=\"center\"/>", "<w:color w:val=\"6A7380\"/><w:sz w:val=\"18\"/>"), ("Small", "Small", "<w:spacing w:after=\"40\"/>", "<w:color w:val=\"6A7380\"/><w:sz w:val=\"18\"/>"), ("Cell", "Cell", "<w:spacing w:after=\"0\"/>", "<w:sz w:val=\"18\"/>")] { let _ = write!(st, "<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/><w:basedOn w:val=\"Normal\"/><w:pPr>{ppr}</w:pPr><w:rPr>{rpr}</w:rPr></w:style>"); }
    for i in 1..=5 { let _ = write!(st, "<w:style w:type=\"paragraph\" w:styleId=\"Heading{i}\"><w:name w:val=\"heading {i}\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:pPr><w:keepNext/><w:spacing w:before=\"{}\" w:after=\"80\"/><w:outlineLvl w:val=\"{}\"/></w:pPr><w:rPr><w:b/><w:color w:val=\"{}\"/><w:sz w:val=\"{}\"/></w:rPr></w:style>", 400 - i * 40, i - 1, if i < 3 { "20619F" } else { "26303C" }, 40 - i * 3); }
    let styles = format!("{X}<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">{st}</w:styles>");
    let mut v: Vec<(String, Vec<u8>)> = vec![
        ("[Content_Types].xml".into(), format!("{X}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"png\" ContentType=\"image/png\"/><Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/><Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/></Types>").into_bytes()),
        ("_rels/.rels".into(), format!("{X}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/></Relationships>").into_bytes()),
        ("word/document.xml".into(), doc.into_bytes()), ("word/styles.xml".into(), styles.into_bytes()),
        ("word/_rels/document.xml.rels".into(), format!("{X}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"st\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>{rels}</Relationships>").into_bytes()),
    ];
    v.extend(files);
    zip(&v)
}
