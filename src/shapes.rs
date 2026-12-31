//! Cómo se dibuja cada elemento y cada conector.
use crate::kinds::{self, End, Shape};
use crate::model::*;
use crate::scene::{Face, Scene};
use egui::{pos2, vec2, Color32, Pos2, Rect, Stroke, Vec2};
use std::collections::HashMap;

pub const INK: Color32 = Color32::from_rgb(38, 38, 42);
pub const SOFT: Color32 = Color32::from_rgb(110, 106, 100);
const FS: f32 = 12.5;
pub const HEAD: f32 = 46.0;
pub const ACTIVE: Color32 = Color32::from_rgb(196, 116, 28);

pub fn node_rect(n: &Node) -> Rect {
    Rect::from_min_size(pos2(n.x, n.y), vec2(n.w, n.h))
}
fn dark(c: Color32) -> bool {
    c.r() as u32 * 3 + c.g() as u32 * 6 + (c.b() as u32) < 1150
}
pub fn fill_of(e: &Element) -> Color32 {
    let f = e.fill.unwrap_or(kinds::kind(&e.kind).fill);
    Color32::from_rgb(f[0], f[1], f[2])
}

pub fn attr_text(e: &Element, a: &Attribute) -> String {
    if kinds::is_table(&e.kind) {
        let mark = if a.pk { "PK " } else { "" };
        return format!("{mark}{}: {}{}", a.name, a.ty, if a.not_null && !a.pk { " *" } else { "" });
    }
    if e.kind == "Enumeration" { return a.name.clone() }
    let mut s = format!("{} {}", a.vis.sign(), a.name);
    if !a.ty.is_empty() { s += &format!(": {}", a.ty) }
    if !a.default.is_empty() { s += &format!(" = {}", a.default) }
    s
}

/// Tamaño mínimo para que se lea todo el contenido.
pub fn natural_size(sc: &Scene, e: &Element, n: &Node) -> Vec2 {
    let k = kinds::kind(&e.kind);
    let name_w = sc.width(&e.name, FS, Face::Bold);
    match k.shape {
        Shape::Class | Shape::Object => {
            let mut w = name_w.max(90.0);
            let mut h = 30.0;
            if !stereo(e).is_empty() { h += 15.0 }
            let lh = FS * 1.36;
            if !n.hide_attrs && !e.attrs.is_empty() {
                for a in &e.attrs { w = w.max(sc.width(&attr_text(e, a), FS, Face::Regular) + 4.0) }
                h += e.attrs.len() as f32 * lh + 9.0;
            }
            if !n.hide_ops && !e.ops.is_empty() {
                for o in &e.ops { w = w.max(sc.width(&format!("+ {}", o.signature()), FS, Face::Regular) + 4.0) }
                h += e.ops.len() as f32 * lh + 9.0;
            }
            if e.attrs.is_empty() && e.ops.is_empty() { h += 18.0 }
            vec2((w + 24.0).min(420.0).ceil(), h.ceil())
        }
        Shape::Actor | Shape::Initial | Shape::Final | Shape::FlowFinal | Shape::Diamond | Shape::Bar | Shape::Lifeline | Shape::Frame
        | Shape::Pool | Shape::EvStart | Shape::EvMid | Shape::EvEnd | Shape::GwX | Shape::GwO | Shape::GwPlus | Shape::Port | Shape::Timer
        | Shape::Boundary | Shape::Control | Shape::Entity | Shape::Doc | Shape::Window => vec2(k.w, k.h),
        Shape::UseCase => vec2((name_w + 46.0).clamp(k.w, 230.0), k.h),
        Shape::Note => {
            let l = sc.wrap(if e.notes.is_empty() { &e.name } else { &e.notes }, FS, Face::Regular, 170.0);
            vec2(k.w.max(192.0), (l.len() as f32 * FS * 1.32 + 24.0).max(48.0))
        }
        Shape::Box | Shape::Para | Shape::Hex | Shape::Trap | Shape::SubProc | Shape::Action | Shape::State | Shape::Topic | Shape::Archi | Shape::Requirement | Shape::Issue | Shape::Component | Shape::Artifact | Shape::Chevron | Shape::Clip | Shape::Wave | Shape::FrameRef => vec2((name_w + 44.0).max(k.w).min(k.w.max(240.0)), k.h),
        _ => vec2(k.w, k.h),
    }
}

fn stereo(e: &Element) -> String {
    let k = kinds::kind(&e.kind);
    let s = if e.stereotype.is_empty() { k.stereo } else { &e.stereotype };
    if s.is_empty() { String::new() } else { format!("«{s}»") }
}

pub fn draw_element(sc: &mut Scene, m: &Model, n: &Node, e: &Element, active: bool) {
    let k = kinds::kind(&e.kind);
    let r = node_rect(n);
    let fill = fill_of(e);
    let tx = if dark(fill) { Color32::from_rgb(250, 247, 240) } else { INK };
    let st = if active { Stroke::new(3.0, ACTIVE) } else { Stroke::new(1.1, INK) };
    let none = Color32::TRANSPARENT;
    let c = r.center();
    let name_face = if e.is_abstract { Face::Italic } else { Face::Bold };
    let ster = stereo(e);
    let below = |sc: &mut Scene, y: f32| {
        let mut y = y;
        for l in sc.wrap(&e.name, FS, Face::Regular, 150.0).into_iter().take(3) {
            sc.text_c(c.x, y, l, FS, Face::Regular, INK);
            y += FS * 1.3;
        }
    };
    match k.shape {
        Shape::Class | Shape::Object => {
            sc.rect(r, 1.0, fill, st);
            let mut y = r.top() + 6.0;
            if !ster.is_empty() {
                sc.text_c(c.x, y, &ster, 10.5, Face::Regular, if dark(fill) { tx } else { SOFT });
                y += 14.0;
            }
            let nm = sc.fit(&e.name, FS, name_face, r.width() - 10.0);
            sc.text_c(c.x, y, &nm, FS, name_face, tx);
            if k.shape == Shape::Object {
                let w = sc.width(&nm, FS, name_face);
                sc.seg(pos2(c.x - w / 2.0, y + 17.0), pos2(c.x + w / 2.0, y + 17.0), Stroke::new(1.0, tx));
            }
            y += 22.0;
            let lh = FS * 1.36;
            let thin = Stroke::new(1.0, INK);
            let mut section = |sc: &mut Scene, rows: Vec<(String, Face, bool)>| {
                if y > r.bottom() - 6.0 { return }
                sc.seg(pos2(r.left(), y), pos2(r.right(), y), thin);
                y += 4.0;
                let total = rows.len();
                for (i, (t, f, u)) in rows.into_iter().enumerate() {
                    if y + lh > r.bottom() + 1.0 { break }
                    let more = y + 2.0 * lh > r.bottom() + 1.0 && i + 1 < total;
                    let t = if more { format!("… {} más", total - i) } else { sc.fit(&t, FS, f, r.width() - 14.0) };
                    if u && !more {
                        let w = sc.width(&t, FS, f);
                        sc.seg(pos2(r.left() + 7.0, y + 16.0), pos2(r.left() + 7.0 + w, y + 16.0), Stroke::new(0.8, tx));
                    }
                    sc.text(pos2(r.left() + 7.0, y), t, FS, f, tx);
                    y += lh;
                    if more { break }
                }
                y += 5.0;
            };
            if !n.hide_attrs && !e.attrs.is_empty() {
                section(sc, e.attrs.iter().map(|a| (attr_text(e, a), if a.pk { Face::Bold } else { Face::Regular }, a.is_static)).collect());
            }
            if !n.hide_ops && !e.ops.is_empty() {
                section(sc, e.ops.iter().map(|o| (format!("{} {}", o.vis.sign(), o.signature()), if o.is_abstract { Face::Italic } else { Face::Regular }, o.is_static)).collect());
            }
        }
        Shape::Package => {
            let tab = Rect::from_min_size(r.min, vec2((r.width() * 0.45).max(50.0).min(r.width()), 16.0));
            sc.rect(tab, 1.0, fill, st);
            let body = Rect::from_min_max(pos2(r.left(), r.top() + 16.0), r.max);
            sc.rect(body, 1.0, fill, st);
            let kids: Vec<String> = m.elements.values().filter(|x| x.parent == e.id).take(6).map(|x| format!("+ {}", x.name)).collect();
            if kids.is_empty() {
                sc.para_c(body.shrink(8.0), &e.name, FS, Face::Bold, tx);
            } else {
                sc.text_c(c.x, body.top() + 6.0, &e.name, FS, Face::Bold, tx);
                for (i, t) in kids.iter().enumerate() {
                    let y = body.top() + 26.0 + i as f32 * 15.0;
                    if y + 14.0 < r.bottom() { let t = sc.fit(t, 11.0, Face::Regular, r.width() - 16.0); sc.text(pos2(r.left() + 8.0, y), t, 11.0, Face::Regular, tx) }
                }
            }
        }
        Shape::Component => {
            sc.rect(r, 1.0, fill, st);
            let i = Rect::from_min_size(pos2(r.right() - 24.0, r.top() + 7.0), vec2(14.0, 16.0));
            let s1 = Stroke::new(1.0, INK);
            sc.rect(i, 0.0, fill, s1);
            for dy in [3.0, 9.0] { sc.rect(Rect::from_min_size(pos2(i.left() - 4.0, i.top() + dy), vec2(8.0, 4.0)), 0.0, fill, s1) }
            label(sc, r.shrink2(vec2(14.0, 6.0)), &ster, &e.name, name_face, tx);
        }
        Shape::Node3d => {
            let d = 12.0;
            let f = Rect::from_min_max(pos2(r.left(), r.top() + d), pos2(r.right() - d, r.bottom()));
            sc.poly(vec![f.left_top(), pos2(r.left() + d, r.top()), r.right_top(), f.right_top()], mix(fill, Color32::WHITE, 0.45), st);
            sc.poly(vec![f.right_top(), r.right_top(), pos2(r.right(), r.bottom() - d), f.right_bottom()], mix(fill, INK, 0.14), st);
            sc.rect(f, 0.0, fill, st);
            let mut y = f.top() + 6.0;
            if !ster.is_empty() { sc.text_c(f.center().x, y, &ster, 10.5, Face::Regular, SOFT); y += 14.0 }
            let nm = sc.fit(&e.name, FS, name_face, f.width() - 8.0);
            sc.text_c(f.center().x, y, nm, FS, name_face, tx);
        }
        Shape::Artifact | Shape::Doc => {
            let f = 12.0;
            sc.poly(vec![r.left_top(), pos2(r.right() - f, r.top()), pos2(r.right(), r.top() + f), r.right_bottom(), r.left_bottom()], fill, st);
            sc.line(vec![pos2(r.right() - f, r.top()), pos2(r.right() - f, r.top() + f), pos2(r.right(), r.top() + f)], st, false);
            if k.shape == Shape::Doc { below(sc, r.bottom() + 4.0) } else { label(sc, r.shrink(8.0), &ster, &e.name, name_face, tx) }
        }
        Shape::Actor => {
            let h = (r.height() - 20.0).max(20.0);
            let hr = h * 0.15;
            let s = if active { st } else { Stroke::new(1.5, INK) };
            sc.ellipse(pos2(c.x, r.top() + hr + 1.0), hr, hr, fill, s);
            let neck = r.top() + 2.0 * hr + 1.0;
            let hip = r.top() + h * 0.66;
            let arm = h * 0.27;
            sc.seg(pos2(c.x, neck), pos2(c.x, hip), s);
            sc.seg(pos2(c.x - arm, neck + h * 0.12), pos2(c.x + arm, neck + h * 0.12), s);
            sc.seg(pos2(c.x, hip), pos2(c.x - arm * 0.85, r.top() + h), s);
            sc.seg(pos2(c.x, hip), pos2(c.x + arm * 0.85, r.top() + h), s);
            below(sc, r.top() + h + 3.0);
        }
        Shape::UseCase => {
            if e.kind == "Collaboration" {
                sc.ellipse(c, r.width() / 2.0, r.height() / 2.0, fill, Stroke::new(st.width, mix(INK, Color32::WHITE, 0.25)));
            } else {
                sc.ellipse(c, r.width() / 2.0, r.height() / 2.0, fill, st);
            }
            label(sc, r.shrink2(vec2(r.width() * 0.12, r.height() * 0.14)), "", &e.name, if e.is_abstract { Face::Italic } else { Face::Regular }, tx);
        }
        Shape::Note => {
            let f = 13.0;
            sc.poly(vec![r.left_top(), pos2(r.right() - f, r.top()), pos2(r.right(), r.top() + f), r.right_bottom(), r.left_bottom()], fill, Stroke::new(1.0, SOFT));
            sc.line(vec![pos2(r.right() - f, r.top()), pos2(r.right() - f, r.top() + f), pos2(r.right(), r.top() + f)], Stroke::new(1.0, SOFT), false);
            let t = if e.notes.is_empty() { &e.name } else { &e.notes };
            let mut y = r.top() + 9.0;
            for l in sc.wrap(t, FS, Face::Regular, r.width() - 22.0) {
                if y + 14.0 > r.bottom() { break }
                sc.text(pos2(r.left() + 9.0, y), l, FS, Face::Regular, tx);
                y += FS * 1.32;
            }
        }
        Shape::Action | Shape::State => {
            sc.rect(r, 11.0, fill, st);
            if k.shape == Shape::State && !e.ops.is_empty() {
                let nm = sc.fit(&e.name, FS, Face::Bold, r.width() - 14.0);
                sc.text_c(c.x, r.top() + 6.0, nm, FS, Face::Bold, tx);
                sc.seg(pos2(r.left(), r.top() + 26.0), pos2(r.right(), r.top() + 26.0), Stroke::new(1.0, INK));
                for (i, o) in e.ops.iter().enumerate() {
                    let y = r.top() + 30.0 + i as f32 * 15.0;
                    if y + 14.0 < r.bottom() { let t = sc.fit(&o.name, 11.0, Face::Regular, r.width() - 16.0); sc.text(pos2(r.left() + 8.0, y), t, 11.0, Face::Regular, tx) }
                }
            } else {
                if e.kind == "BpmnUserTask" {
                    let p = r.min + vec2(13.0, 11.0);
                    sc.ellipse(p, 3.2, 3.2, none, Stroke::new(1.0, INK));
                    sc.line(vec![p + vec2(-6.0, 11.0), p + vec2(-4.0, 5.0), p + vec2(4.0, 5.0), p + vec2(6.0, 11.0)], Stroke::new(1.0, INK), false);
                } else if e.kind == "BpmnServiceTask" {
                    let p = r.min + vec2(14.0, 14.0);
                    sc.ellipse(p, 5.0, 5.0, none, Stroke::new(1.2, INK));
                    sc.ellipse(p, 1.8, 1.8, none, Stroke::new(1.0, INK));
                    for i in 0..8 { let a = i as f32 * std::f32::consts::TAU / 8.0; let d = Vec2::angled(a); sc.seg(p + d * 5.0, p + d * 7.5, Stroke::new(1.4, INK)) }
                }
                let s = if e.stereotype.is_empty() { String::new() } else { ster };
                label(sc, r.shrink2(vec2(if e.kind.starts_with("Bpmn") { 18.0 } else { 9.0 }, 5.0)), &s, &e.name, Face::Regular, tx);
            }
        }
        Shape::Initial => {
            let q = r.width().min(r.height()) / 2.0;
            sc.ellipse(c, q, q, if active { ACTIVE } else { fill }, st);
            if e.name != "Inicio" { below(sc, r.bottom() + 3.0) }
        }
        Shape::Final => {
            let q = r.width().min(r.height()) / 2.0;
            sc.ellipse(c, q, q, fill, st);
            sc.ellipse(c, q * 0.6, q * 0.6, if active { ACTIVE } else { INK }, Stroke::NONE);
            if e.name != "Fin" { below(sc, r.bottom() + 3.0) }
        }
        Shape::FlowFinal => {
            let q = r.width().min(r.height()) / 2.0;
            sc.ellipse(c, q, q, fill, st);
            let d = q * 0.7;
            sc.seg(c - vec2(d, d), c + vec2(d, d), st);
            sc.seg(c + vec2(-d, d), c + vec2(d, -d), st);
        }
        Shape::Diamond | Shape::GwX | Shape::GwO | Shape::GwPlus => {
            sc.poly(vec![pos2(c.x, r.top()), pos2(r.right(), c.y), pos2(c.x, r.bottom()), pos2(r.left(), c.y)], fill, st);
            let d = r.width() * 0.17;
            let b = Stroke::new(2.6, INK);
            match k.shape {
                Shape::GwX => { sc.seg(c - vec2(d, d), c + vec2(d, d), b); sc.seg(c + vec2(-d, d), c + vec2(d, -d), b) }
                Shape::GwPlus => { let d = d * 1.35; sc.seg(c - vec2(d, 0.0), c + vec2(d, 0.0), b); sc.seg(c - vec2(0.0, d), c + vec2(0.0, d), b) }
                Shape::GwO => sc.ellipse(c, d * 1.3, d * 1.3, none, b),
                _ => {}
            }
            below(sc, r.bottom() + 3.0);
        }
        Shape::Bar => sc.rect(r, 1.0, if active { ACTIVE } else { fill }, Stroke::NONE),
        Shape::Lifeline => {
            let head = Rect::from_min_size(r.min, vec2(r.width(), HEAD));
            sc.line(vec![pos2(c.x, head.bottom()), pos2(c.x, r.bottom())], Stroke::new(1.0, SOFT), true);
            if e.kind == "ActorLifeline" {
                let s = Stroke::new(1.4, INK);
                let t = head.top();
                sc.ellipse(pos2(c.x, t + 5.0), 5.0, 5.0, fill, s);
                sc.seg(pos2(c.x, t + 10.0), pos2(c.x, t + 20.0), s);
                sc.seg(pos2(c.x - 8.0, t + 13.0), pos2(c.x + 8.0, t + 13.0), s);
                sc.seg(pos2(c.x, t + 20.0), pos2(c.x - 7.0, t + 28.0), s);
                sc.seg(pos2(c.x, t + 20.0), pos2(c.x + 7.0, t + 28.0), s);
                let w = sc.width(&e.name, FS, Face::Bold);
                sc.rect(Rect::from_min_size(pos2(c.x - w / 2.0 - 2.0, t + 29.0), vec2(w + 4.0, 17.0)), 0.0, Color32::WHITE, Stroke::NONE);
                sc.text_c(c.x, t + 29.0, &e.name, FS, Face::Bold, INK);
            } else {
                sc.rect(head, 1.0, fill, st);
                label(sc, head.shrink(5.0), &ster, &e.name, Face::Bold, tx);
            }
        }
        Shape::Boundary | Shape::Control | Shape::Entity => {
            let q = (r.height() - 22.0).min(r.width()) / 2.0;
            let p = pos2(c.x, r.top() + q + 2.0);
            let q = q - 2.0;
            sc.ellipse(p, q, q, fill, st);
            match k.shape {
                Shape::Boundary => { let x = p.x - q - 11.0; sc.seg(pos2(x, p.y - q * 0.75), pos2(x, p.y + q * 0.75), st); sc.seg(pos2(x, p.y), pos2(p.x - q, p.y), st) }
                Shape::Control => { let t = pos2(p.x - 2.0, p.y - q); sc.seg(t, t + vec2(8.0, -5.0), st); sc.seg(t, t + vec2(8.0, 6.0), st) }
                _ => sc.seg(pos2(p.x - q, p.y + q), pos2(p.x + q, p.y + q), st),
            }
            below(sc, p.y + q + 4.0);
        }
        Shape::Requirement | Shape::Issue => {
            sc.rect(r, 1.0, fill, st);
            let bar = Rect::from_min_size(r.min, vec2(6.0, r.height()));
            sc.rect(bar, 0.0, status_color(&e.status), Stroke::NONE);
            let mut y = r.top() + 6.0;
            if !ster.is_empty() { sc.text(pos2(r.left() + 14.0, y), &ster, 10.0, Face::Regular, SOFT); y += 13.0 }
            let room = (((r.bottom() - 18.0 - y) / 16.0).floor() as usize).max(1);
            let ls = sc.wrap(&e.name, FS, Face::Bold, r.width() - 24.0);
            let cut = ls.len() > room;
            for (i, l) in ls.into_iter().take(room).enumerate() {
                let l = if cut && i + 1 == room { sc.fit(&format!("{l} …"), FS, Face::Bold, r.width() - 20.0) } else { l };
                sc.text(pos2(r.left() + 14.0, y), l, FS, Face::Bold, tx);
                y += 16.0;
            }
            if r.height() > 54.0 {
                let t = sc.fit(&format!("{} · Prioridad {}", e.status, e.priority.to_lowercase()), 10.0, Face::Regular, r.width() - 20.0);
                sc.text(pos2(r.left() + 14.0, r.bottom() - 17.0), t, 10.0, Face::Regular, SOFT);
            }
        }
        Shape::Frame => {
            let f = Color32::from_rgba_unmultiplied(fill.r(), fill.g(), fill.b(), if e.fill.is_some() { 200 } else { 0 });
            if e.kind == "Fragment" {
                sc.rect(r, 0.0, f, st);
                let t = if e.stereotype.is_empty() { "alt" } else { &e.stereotype };
                let w = sc.width(t, 11.5, Face::Bold) + 22.0;
                sc.poly(vec![r.left_top(), pos2(r.left() + w, r.top()), pos2(r.left() + w, r.top() + 12.0), pos2(r.left() + w - 8.0, r.top() + 20.0), pos2(r.left(), r.top() + 20.0)], Color32::from_rgb(246, 229, 200), st);
                sc.text(pos2(r.left() + 7.0, r.top() + 2.0), t, 11.5, Face::Bold, INK);
                sc.text(pos2(r.left() + w + 8.0, r.top() + 3.0), format!("[{}]", e.name), 11.5, Face::Regular, INK);
            } else {
                sc.rect(r, 3.0, f, st);
                sc.text_c(c.x, r.top() + 7.0, &e.name, FS, Face::Bold, INK);
            }
        }
        Shape::Pool => {
            sc.rect(r, 0.0, if e.fill.is_some() { fill } else { Color32::from_rgb(253, 252, 249) }, st);
            sc.rect(Rect::from_min_size(r.min, vec2(r.width(), 24.0)), 0.0, Color32::from_rgb(240, 234, 223), st);
            sc.text(pos2(r.left() + 10.0, r.top() + 4.0), &e.name, FS, Face::Bold, INK);
        }
        Shape::EvStart | Shape::EvMid | Shape::EvEnd | Shape::Timer => {
            let q = r.width().min(r.height()) / 2.0;
            let w = if k.shape == Shape::EvEnd { 3.2 } else { st.width };
            sc.ellipse(c, q, q, fill, Stroke::new(w.max(st.width), st.color));
            if matches!(k.shape, Shape::EvMid | Shape::Timer) && e.kind != "History" { sc.ellipse(c, q - 3.0, q - 3.0, none, Stroke::new(1.0, INK)) }
            if e.kind == "History" { sc.text_c(c.x, c.y - 9.0, "H", 13.0, Face::Bold, INK) }
            if k.shape == Shape::Timer { sc.seg(c, c + vec2(0.0, -q * 0.5), Stroke::new(1.4, INK)); sc.seg(c, c + vec2(q * 0.36, q * 0.16), Stroke::new(1.4, INK)) }
            if e.kind != "History" { below(sc, r.bottom() + 3.0) }
        }
        Shape::Port => {
            let q = r.width().min(r.height()) / 2.0;
            sc.ellipse(c, q, q, fill, st);
            below(sc, r.bottom() + 3.0);
        }
        Shape::Cylinder => {
            let ry = (r.height() * 0.13).min(12.0);
            let mut pts = vec![];
            for i in 0..=16 { let a = std::f32::consts::PI * (1.0 + i as f32 / 16.0); pts.push(pos2(c.x + r.width() / 2.0 * a.cos(), r.top() + ry + ry * a.sin())) }
            for i in 0..=16 { let a = std::f32::consts::PI * (i as f32 / 16.0); pts.push(pos2(c.x + r.width() / 2.0 * a.cos(), r.bottom() - ry + ry * a.sin())) }
            sc.poly(pts, fill, st);
            sc.ellipse(pos2(c.x, r.top() + ry), r.width() / 2.0, ry, mix(fill, Color32::WHITE, 0.4), st);
            label(sc, Rect::from_min_max(pos2(r.left() + 6.0, r.top() + 2.0 * ry), pos2(r.right() - 6.0, r.bottom() - 3.0)), "", &e.name, Face::Regular, tx);
        }
        Shape::Topic => {
            sc.rect(r, r.height() / 2.0, fill, if e.kind == "MainTopic" && !active { Stroke::new(2.0, INK) } else { st });
            label(sc, r.shrink2(vec2(14.0, 4.0)), "", &e.name, if e.kind == "MainTopic" { Face::Bold } else { Face::Regular }, tx);
        }
        Shape::Archi => {
            let rad = if e.kind.ends_with("Service") || e.kind.ends_with("Process") || e.kind == "Capability" { 12.0 } else { 0.0 };
            sc.rect(r, rad, fill, st);
            sc.text(pos2(r.right() - 20.0, r.top() + 4.0), match e.kind.as_str() { "BizActor" => "☺", "Goal" => "◎", x if x.ends_with("Process") => "➡", x if x.ends_with("Service") => "◯", _ => "▣" }, 11.0, Face::Regular, tx);
            label(sc, r.shrink2(vec2(12.0, 8.0)), "", &e.name, Face::Regular, tx);
        }
        Shape::SendSig => {
            sc.poly(vec![r.left_top(), pos2(r.right() - 16.0, r.top()), pos2(r.right(), c.y), pos2(r.right() - 16.0, r.bottom()), r.left_bottom()], fill, st);
            label(sc, r.shrink2(vec2(14.0, 5.0)), "", &e.name, Face::Regular, tx);
        }
        Shape::RecvSig => {
            // Dos piezas: el relleno solo admite figuras convexas.
            let q = 16.0;
            sc.poly(vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), pos2(r.left() + q, c.y)], none, st);
            sc.poly(vec![r.left_top() + vec2(1.0, 0.5), pos2(r.right() - 0.6, r.top() + 0.5), pos2(r.right() - 0.6, c.y), pos2(r.left() + q, c.y)], fill, Stroke::NONE);
            sc.poly(vec![pos2(r.left() + q, c.y), pos2(r.right() - 0.6, c.y), pos2(r.right() - 0.6, r.bottom() - 0.5), r.left_bottom() + vec2(1.0, -0.5)], fill, Stroke::NONE);
            label(sc, Rect::from_min_max(pos2(r.left() + q, r.top() + 5.0), r.max - vec2(6.0, 5.0)), "", &e.name, Face::Regular, tx);
        }
        Shape::Window => {
            sc.rect(r, 5.0, fill, st);
            sc.rect(Rect::from_min_size(r.min, vec2(r.width(), 26.0)), 5.0, Color32::from_rgb(240, 234, 223), st);
            sc.text(pos2(r.left() + 10.0, r.top() + 5.0), &e.name, FS, Face::Bold, INK);
            for i in 0..3 { sc.ellipse(pos2(r.right() - 14.0 - i as f32 * 14.0, r.top() + 13.0), 4.0, 4.0, Color32::WHITE, Stroke::new(1.0, SOFT)) }
        }
        Shape::Button => { sc.rect(r, 5.0, fill, st); label(sc, r.shrink(4.0), "", &e.name, Face::Bold, tx) }
        Shape::Field => {
            sc.text(r.min, &e.name, 11.0, Face::Regular, INK);
            sc.rect(Rect::from_min_max(pos2(r.left(), r.top() + 18.0), r.max), 3.0, fill, Stroke::new(st.width, if active { ACTIVE } else { SOFT }));
        }
        Shape::List => {
            sc.rect(r, 3.0, fill, st);
            sc.text(r.min + vec2(8.0, 4.0), &e.name, 11.5, Face::Bold, INK);
            let mut y = r.top() + 24.0;
            while y < r.bottom() - 4.0 {
                sc.seg(pos2(r.left(), y), pos2(r.right(), y), Stroke::new(0.8, Color32::from_rgb(205, 200, 190)));
                if y + 11.0 < r.bottom() { sc.rect(Rect::from_min_size(pos2(r.left() + 8.0, y + 7.0), vec2(r.width() * 0.55, 5.0)), 2.0, Color32::from_rgb(222, 217, 207), Stroke::NONE) }
                y += 20.0;
            }
        }
        Shape::Check => {
            let b = Rect::from_min_size(pos2(r.left(), c.y - 7.0), vec2(14.0, 14.0));
            sc.rect(b, 2.0, fill, st);
            sc.line(vec![b.min + vec2(3.0, 7.0), b.min + vec2(6.0, 10.5), b.min + vec2(11.5, 3.5)], Stroke::new(1.6, INK), false);
            sc.text(pos2(r.left() + 21.0, c.y - 9.0), &e.name, FS, Face::Regular, INK);
        }
        s => crate::shapes2::draw(sc, s, r, e, st, tx, &ster),
    }
    marks(sc, m, e, r);
}
/// Señales pequeñas en la esquina: protegido, conversación abierta o defecto pendiente.
fn marks(sc: &mut Scene, m: &Model, e: &Element, r: Rect) {
    let mut x = r.right() - 8.0;
    let y = r.top() - 2.0;
    if e.locked { sc.rect(Rect::from_center_size(pos2(x, y + 1.0), vec2(10.0, 8.0)), 1.5, Color32::from_rgb(120, 126, 136), Stroke::NONE); sc.ellipse(pos2(x, y - 4.0), 3.2, 3.2, Color32::TRANSPARENT, Stroke::new(1.6, Color32::from_rgb(120, 126, 136))); x -= 15.0 }
    if e.talk.iter().any(|t| !t.done) { sc.ellipse(pos2(x, y), 5.5, 5.0, Color32::from_rgb(66, 122, 170), Stroke::new(1.0, Color32::WHITE)); x -= 15.0 }
    if m.tasks.iter().any(|t| t.element == e.id && t.kind == "Defecto" && t.state != "Terminada") { sc.ellipse(pos2(x, y), 5.0, 5.0, Color32::from_rgb(196, 70, 54), Stroke::new(1.0, Color32::WHITE)) }
}

fn label(sc: &mut Scene, r: Rect, ster: &str, name: &str, face: Face, tx: Color32) {
    if ster.is_empty() {
        sc.para_c(r, name, FS, face, tx);
    } else {
        sc.text_c(r.center().x, r.top() + 1.0, ster, 10.5, Face::Regular, if dark(tx) { SOFT } else { tx });
        sc.para_c(Rect::from_min_max(pos2(r.left(), r.top() + 14.0), r.max), name, FS, face, tx);
    }
}
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}
pub fn status_color(s: &str) -> Color32 {
    match s {
        "Aprobado" => Color32::from_rgb(66, 122, 161),
        "En desarrollo" => Color32::from_rgb(214, 146, 40),
        "Implementado" => Color32::from_rgb(92, 140, 78),
        "Validado" => Color32::from_rgb(40, 104, 72),
        "Obsoleto" => Color32::from_rgb(150, 146, 140),
        _ => Color32::from_rgb(196, 98, 70),
    }
}

// ---------- Conectores ----------

pub type NodeIndex<'a> = HashMap<Id, &'a Node>;
pub fn index(d: &Diagram) -> NodeIndex<'_> {
    d.nodes.iter().map(|n| (n.el, n)).collect()
}

/// Punto donde la recta del centro hacia `to` corta el borde del elemento.
fn border(shape: Shape, r: Rect, to: Pos2) -> Pos2 {
    let c = r.center();
    let d = to - c;
    if d.length() < 0.01 { return c }
    let (hw, hh) = (r.width() / 2.0, r.height() / 2.0);
    let t = match shape {
        Shape::UseCase | Shape::Initial | Shape::Final | Shape::FlowFinal | Shape::EvStart | Shape::EvMid | Shape::EvEnd | Shape::Timer | Shape::Port | Shape::Circle | Shape::CircleSoft =>
            1.0 / ((d.x / hw).powi(2) + (d.y / hh).powi(2)).sqrt(),
        Shape::Diamond | Shape::DiamondText | Shape::GwX | Shape::GwO | Shape::GwPlus => 1.0 / (d.x.abs() / hw + d.y.abs() / hh),
        _ => (hw / d.x.abs().max(1e-4)).min(hh / d.y.abs().max(1e-4)),
    };
    c + d * t.min(1.0)
}

/// Línea en ángulo recto más simple entre dos cajas, sin mirar lo que haya en medio.
fn elbow(ra: Rect, rb: Rect, off: f32) -> Vec<Pos2> {
    let v;
    let gap_x = (rb.left() - ra.right()).max(ra.left() - rb.right());
    let gap_y = (rb.top() - ra.bottom()).max(ra.top() - rb.bottom());
    let (ca, cb) = (ra.center(), rb.center());
    if gap_y >= gap_x {
        let s = if cb.y > ca.y { 1.0 } else { -1.0 };
        let y0 = if s > 0.0 { ra.bottom() } else { ra.top() };
        let y1 = if s > 0.0 { rb.top() } else { rb.bottom() };
        if (ca.x - cb.x).abs() < 3.0 { v = vec![pos2(cb.x + off, y0), pos2(cb.x + off, y1)] }
        else { let my = (y0 + y1) / 2.0 + off; v = vec![pos2(ca.x + off, y0), pos2(ca.x + off, my), pos2(cb.x + off, my), pos2(cb.x + off, y1)] }
    } else {
        let s = if cb.x > ca.x { 1.0 } else { -1.0 };
        let x0 = if s > 0.0 { ra.right() } else { ra.left() };
        let x1 = if s > 0.0 { rb.left() } else { rb.right() };
        if (ca.y - cb.y).abs() < 3.0 { v = vec![pos2(x0, cb.y + off), pos2(x1, cb.y + off)] }
        else { let mx = (x0 + x1) / 2.0 + off; v = vec![pos2(x0, ca.y + off), pos2(mx, ca.y + off), pos2(mx, cb.y + off), pos2(x1, cb.y + off)] }
    }
    v
}
/// Separación de una línea entre las que unen los mismos dos elementos, para que no se tapen.
fn twin(m: &Model, d: &Diagram, c: &Connector) -> f32 {
    let mut twins: Vec<Id> = d.links.iter().filter(|o| !o.hidden).filter_map(|o| m.connectors.get(&o.conn))
        .filter(|o| (o.src == c.src && o.dst == c.dst) || (o.src == c.dst && o.dst == c.src)).map(|o| o.id).collect();
    twins.sort();
    (twins.iter().position(|i| *i == c.id).unwrap_or(0) as f32 - (twins.len().max(1) - 1) as f32 / 2.0) * 20.0
}
type Plan = std::rc::Rc<HashMap<Id, Vec<Pos2>>>;
thread_local! { static PLANS: std::cell::RefCell<HashMap<u64, Plan>> = std::cell::RefCell::new(HashMap::new()); }
/// Caminos de todas las líneas en ángulo recto de un diagrama. Las que pasarían por detrás de otra caja la rodean,
/// y las que se montarían sobre otra línea toman su propio carril.
fn plan(m: &Model, d: &Diagram, idx: &NodeIndex) -> Plan {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for n in &d.nodes { (n.el, n.x.to_bits(), n.y.to_bits(), n.w.to_bits(), n.h.to_bits(), m.el(n.el).is_some_and(|e| kinds::is_container(&e.kind))).hash(&mut h) }
    for l in d.links.iter().filter(|l| !l.hidden) { if let Some(c) = m.connectors.get(&l.conn) { (c.id, c.src, c.dst, &c.kind, l.route as u8, l.bends.iter().map(|b| (b.0.to_bits(), b.1.to_bits())).collect::<Vec<_>>()).hash(&mut h) } }
    let key = h.finish();
    if let Some(p) = PLANS.with(|p| p.borrow().get(&key).cloned()) { return p }
    let walls: Vec<(Id, Rect)> = d.nodes.iter().filter(|n| n.w > 0.0 && n.h > 0.0 && m.el(n.el).is_some_and(|e| !kinds::is_container(&e.kind))).map(|n| (n.el, node_rect(n))).collect();
    let mut todo: Vec<(&Connector, Rect, Rect, f32, Vec<Pos2>)> = vec![];
    let mut done: Vec<(&Connector, Vec<Pos2>)> = vec![];
    for l in d.links.iter().filter(|l| !l.hidden && l.route == Route::Ortho) {
        let Some(c) = m.connectors.get(&l.conn) else { continue };
        let (Some(a), Some(b)) = (idx.get(&c.src), idx.get(&c.dst)) else { continue };
        if !l.bends.is_empty() { if let Some(p) = path(m, d, idx, l) { done.push((c, p)) } continue }
        if c.src == c.dst { continue }
        let (ra, rb, off) = (node_rect(a), node_rect(b), twin(m, d, c));
        todo.push((c, ra, rb, off, elbow(ra, rb, off)));
    }
    // Las rectas y cortas primero: son las que mejor se leen donde están.
    todo.sort_by(|a, b| { let f = |v: &[Pos2]| v.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>() + v.len() as f32 * 100.0; f(&a.4).total_cmp(&f(&b.4)).then(a.0.id.cmp(&b.0.id)) });
    // En diagramas enormes solo se rodean cajas; separar además cada línea tardaría demasiado.
    let fine = todo.len() <= 120;
    let mut out = HashMap::new();
    for (i, (c, ra, rb, off, v)) in todo.into_iter().enumerate() {
        let near = ra.union(rb).expand(300.0);
        let wall: Vec<Rect> = walls.iter().filter(|w| w.0 != c.src && w.0 != c.dst && near.intersects(w.1) && !w.1.intersects(ra) && !w.1.intersects(rb)).map(|w| w.1).collect();
        // Varias herencias o partes hacia el mismo elemento sí pueden juntarse, como un árbol.
        let others: Vec<&[Pos2]> = if fine { done.iter().filter(|o| !(o.0.kind == c.kind && (o.0.dst == c.dst || o.0.src == c.src))).map(|o| o.1.as_slice()).collect() } else { vec![] };
        let bad = wall.iter().any(|r| crate::route::crosses(&v, r.expand(2.0))) || others.iter().any(|o| crate::route::clash(&v, o) > 0.0);
        let p = if bad && !ra.intersects(rb) { crate::route::around(ra, rb, &wall, off, [20.0, 26.0, 14.0][i % 3], &others).unwrap_or(v) } else { v };
        done.push((c, p.clone()));
        out.insert(c.id, p);
    }
    let out = std::rc::Rc::new(out);
    PLANS.with(|p| { let mut p = p.borrow_mut(); if p.len() > 60 { p.clear() } p.insert(key, out.clone()) });
    out
}

pub fn path(m: &Model, d: &Diagram, idx: &NodeIndex, l: &LinkView) -> Option<Vec<Pos2>> {
    let c = m.connectors.get(&l.conn)?;
    let (a, b) = (idx.get(&c.src)?, idx.get(&c.dst)?);
    let (ra, rb) = (node_rect(a), node_rect(b));
    if d.kind == "Sequence" && kinds::is_message(&c.kind) {
        let y = c.seq_y;
        if c.src == c.dst {
            let x = ra.center().x + 5.0;
            return Some(vec![pos2(x, y), pos2(x + 42.0, y), pos2(x + 42.0, y + 22.0), pos2(x, y + 22.0)]);
        }
        let s = (rb.center().x - ra.center().x).signum();
        return Some(vec![pos2(ra.center().x + 5.0 * s, y), pos2(rb.center().x - 5.0 * s, y)]);
    }
    let (sa, sb) = (kinds::kind(&m.elements.get(&c.src)?.kind).shape, kinds::kind(&m.elements.get(&c.dst)?.kind).shape);
    // En un diagrama de secuencia, el enlace a un participante llega a su encabezado o a su línea, no al hueco que la rodea.
    let slim = |r: Rect, s: Shape, o: Rect| if d.kind != "Sequence" || s != Shape::Lifeline { r } else if o.center().y <= r.top() + HEAD { Rect::from_min_size(r.min, vec2(r.width(), HEAD)) } else { Rect::from_center_size(pos2(r.center().x, o.center().y.clamp(r.top() + HEAD, r.bottom())), vec2(2.0, 2.0)) };
    let (ra, rb) = (slim(ra, sa, rb), slim(rb, sb, ra));
    let bends: Vec<Pos2> = l.bends.iter().map(|p| pos2(p.0, p.1)).collect();
    if c.src == c.dst && bends.is_empty() {
        let (x, y) = (ra.right(), ra.top());
        return Some(vec![pos2(x, y + 22.0), pos2(x + 30.0, y + 22.0), pos2(x + 30.0, y - 20.0), pos2(x - 30.0, y - 20.0), pos2(x - 30.0, y)]);
    }
    // Conectores repetidos entre los mismos elementos: se separan para que no se tapen.
    let off = twin(m, d, c);
    match l.route {
        Route::Direct | Route::Curve => {
            let dir = (rb.center() - ra.center()) * if c.src < c.dst { 1.0 } else { -1.0 };
            let nrm = if dir.length() > 0.1 { dir.normalized().rot90() * off } else { Vec2::ZERO };
            let first = bends.first().copied().unwrap_or(rb.center());
            let last = bends.last().copied().unwrap_or(ra.center());
            let p0 = border(sa, ra, first) + if bends.is_empty() { nrm } else { Vec2::ZERO };
            let p1 = border(sb, rb, last) + if bends.is_empty() { nrm } else { Vec2::ZERO };
            let mut v = vec![p0];
            v.extend(bends.iter().copied());
            v.push(p1);
            if l.route == Route::Curve { v = smooth(&v) }
            Some(v)
        }
        Route::Ortho => {
            let mut v;
            if bends.is_empty() {
                v = if d.kind == "Sequence" { elbow(ra, rb, off) } else { plan(m, d, idx).get(&l.conn).cloned().unwrap_or_else(|| elbow(ra, rb, off)) };
            } else {
                let side = |r: Rect, sh: Shape, to: Pos2| -> Pos2 {
                    if to.x > r.left() + 4.0 && to.x < r.right() - 4.0 && !matches!(sh, Shape::Diamond) { pos2(to.x, if to.y > r.center().y { r.bottom() } else { r.top() }) }
                    else if to.y > r.top() + 4.0 && to.y < r.bottom() - 4.0 && !matches!(sh, Shape::Diamond) { pos2(if to.x > r.center().x { r.right() } else { r.left() }, to.y) }
                    else if (to.x - r.center().x).abs() > (to.y - r.center().y).abs() { pos2(if to.x > r.center().x { r.right() } else { r.left() }, r.center().y) }
                    else { pos2(r.center().x, if to.y > r.center().y { r.bottom() } else { r.top() }) }
                };
                v = vec![side(ra, sa, bends[0])];
                for p in bends.iter().copied().chain([side(rb, sb, *bends.last().unwrap())]) {
                    let q = *v.last().unwrap();
                    if (q.x - p.x).abs() > 1.0 && (q.y - p.y).abs() > 1.0 { v.push(pos2(p.x, q.y)) }
                    v.push(p);
                }
            }
            Some(v)
        }
    }
}

fn smooth(p: &[Pos2]) -> Vec<Pos2> {
    let mut out = vec![];
    if p.len() == 2 {
        let d = p[1] - p[0];
        let (c1, c2) = if d.x.abs() > d.y.abs() { (p[0] + vec2(d.x * 0.5, 0.0), p[1] - vec2(d.x * 0.5, 0.0)) } else { (p[0] + vec2(0.0, d.y * 0.5), p[1] - vec2(0.0, d.y * 0.5)) };
        for i in 0..=24 {
            let t = i as f32 / 24.0;
            let u = 1.0 - t;
            out.push((p[0].to_vec2() * u * u * u + c1.to_vec2() * 3.0 * u * u * t + c2.to_vec2() * 3.0 * u * t * t + p[1].to_vec2() * t * t * t).to_pos2());
        }
        return out;
    }
    for i in 0..p.len() - 1 {
        let g = |k: i32| p[k.clamp(0, p.len() as i32 - 1) as usize].to_vec2();
        let (a, b, c, d) = (g(i as i32 - 1), g(i as i32), g(i as i32 + 1), g(i as i32 + 2));
        for j in 0..12 {
            let t = j as f32 / 12.0;
            out.push(((b * 2.0 + (c - a) * t + (a * 2.0 - b * 5.0 + c * 4.0 - d) * t * t + (b * 3.0 - a - c * 3.0 + d) * t * t * t) * 0.5).to_pos2());
        }
    }
    out.push(*p.last().unwrap());
    out
}

fn marker(sc: &mut Scene, tip: Pos2, from: Pos2, e: End, col: Color32) {
    let d = tip - from;
    if d.length() < 0.5 { return }
    let u = d.normalized();
    let n = u.rot90();
    let st = Stroke::new(1.2, col);
    match e {
        End::None => {}
        End::Open => sc.line(vec![tip - u * 11.0 + n * 5.0, tip, tip - u * 11.0 - n * 5.0], st, false),
        End::Filled => sc.poly(vec![tip, tip - u * 11.0 + n * 4.5, tip - u * 11.0 - n * 4.5], col, st),
        End::Triangle => sc.poly(vec![tip, tip - u * 14.0 + n * 8.0, tip - u * 14.0 - n * 8.0], Color32::WHITE, st),
        End::Diamond | End::FilledDiamond => sc.poly(vec![tip, tip - u * 9.0 + n * 5.5, tip - u * 18.0, tip - u * 9.0 - n * 5.5], if e == End::Diamond { Color32::WHITE } else { col }, st),
        End::Crow => {
            let b = tip - u * 13.0;
            sc.seg(b, tip + n * 6.0, st);
            sc.seg(b, tip - n * 6.0, st);
            sc.seg(b - u * 2.0 + n * 6.0, b - u * 2.0 - n * 6.0, st);
        }
        End::One => { for k in [6.0, 10.0] { sc.seg(tip - u * k + n * 6.0, tip - u * k - n * 6.0, st) } }
        End::Circle => sc.ellipse(tip - u * 5.0, 5.0, 5.0, Color32::WHITE, st),
        End::Nested => {
            let c = tip - u * 8.0;
            sc.ellipse(c, 8.0, 8.0, Color32::WHITE, st);
            sc.seg(c - u * 8.0, c + u * 8.0, st);
            sc.seg(c - n * 8.0, c + n * 8.0, st);
        }
    }
}

pub fn midpoint(p: &[Pos2]) -> (Pos2, Vec2) {
    let total: f32 = p.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut left = total / 2.0;
    for w in p.windows(2) {
        let l = w[0].distance(w[1]);
        if left <= l && l > 0.0 { return (w[0] + (w[1] - w[0]) * (left / l), (w[1] - w[0]) / l) }
        left -= l;
    }
    (p[0], vec2(1.0, 0.0))
}

fn tagged(sc: &mut Scene, c: Pos2, t: &str, size: f32, face: Face, col: Color32) {
    let w = sc.width(t, size, face);
    sc.rect(Rect::from_center_size(c, vec2(w + 6.0, size * 1.35)), 2.0, Color32::from_rgba_unmultiplied(255, 255, 255, 225), Stroke::NONE);
    sc.text(pos2(c.x - w / 2.0, c.y - size * 0.67), t, size, face, col);
}

pub fn conn_text(c: &Connector) -> String {
    let k = kinds::conn(&c.kind);
    let mut parts = vec![];
    if !c.stereotype.is_empty() { parts.push(format!("«{}»", c.stereotype)) } else if !k.text.is_empty() { parts.push(k.text.to_string()) }
    if !c.name.is_empty() { parts.push(c.name.clone()) }
    if !c.guard.is_empty() { parts.push(format!("[{}]", c.guard)) }
    parts.join(" ")
}

pub fn draw_link(sc: &mut Scene, m: &Model, d: &Diagram, c: &Connector, p: &[Pos2], active: bool, sel: bool) {
    let k = kinds::conn(&c.kind);
    let col = if active || sel { ACTIVE } else { INK };
    let w = if active { 2.6 } else if sel { 1.8 } else { 1.2 };
    sc.line(p.to_vec(), Stroke::new(w, col), k.dashed);
    let n = p.len();
    marker(sc, p[n - 1], p[n - 2], k.dst, col);
    marker(sc, p[0], p[1], k.src, col);
    let t = conn_text(c);
    let seq = d.kind == "Sequence" && kinds::is_message(&c.kind);
    if !t.is_empty() {
        if seq {
            let t = if c.src == c.dst { t } else { format!("{}: {t}", seq_number(m, d, c)) };
            let at = if c.src == c.dst { pos2(p[1].x + 8.0, p[1].y + 2.0) } else { let w = sc.width(&t, 11.5, Face::Regular); pos2((p[0].x + p[1].x - w) / 2.0, p[0].y - 17.0) };
            sc.text(at, t, 11.5, Face::Regular, INK);
        } else {
            let (q, u) = midpoint(p);
            let q = if u.x.abs() > 0.8 { q - vec2(0.0, 10.0) } else { q };
            tagged(sc, q, &t, 11.0, Face::Regular, INK);
        }
    }
    let ends = [(p[0], p[1], &c.src_mult, &c.src_role), (p[n - 1], p[n - 2], &c.dst_mult, &c.dst_role)];
    for (a, b, mult, role) in ends {
        if mult.is_empty() && role.is_empty() { continue }
        let dv = b - a;
        if dv.length() < 1.0 { continue }
        let u = dv.normalized();
                let put = |sc: &mut Scene, t: &str, side: f32| {
            let w = sc.width(t, 11.0, Face::Regular);
            // El texto se aparta de la línea lo que ocupa de ancho o de alto.
            let base = a + u * (20.0 + u.x.abs() * (w / 2.0 - 4.0).max(0.0));
            let nv = u.rot90() * side;
            let q = base + vec2(nv.x * (w / 2.0 + 5.0), nv.y * 10.0);
            sc.text(pos2(q.x - w / 2.0, q.y - 7.5), t, 11.0, Face::Regular, INK);
        };
        if !mult.is_empty() { put(sc, mult, 1.0) }
        if !role.is_empty() { put(sc, role, -1.0) }
    }
}

fn seq_number(m: &Model, d: &Diagram, c: &Connector) -> usize {
    1 + m.connectors.values().filter(|o| o.seq_diagram == d.id && o.src != o.dst && (o.seq_y < c.seq_y || (o.seq_y == c.seq_y && o.id < c.id))).count()
}

/// Dibuja un diagrama completo.
pub fn draw_diagram(sc: &mut Scene, m: &Model, d: &Diagram, active: &dyn Fn(Id) -> bool, sel_conn: Option<Id>) {
    let idx = index(d);
    for pass in 0..2 {
        for n in &d.nodes {
            if let Some(e) = m.elements.get(&n.el) {
                if kinds::is_container(&e.kind) == (pass == 0) { draw_element(sc, m, n, e, active(e.id)) }
            }
        }
        if pass == 0 && d.kind != "Sequence" { links(sc, m, d, &idx, active, sel_conn) }
    }
    if d.kind == "Sequence" {
        let mut msgs: Vec<&Connector> = m.connectors.values().filter(|c| c.seq_diagram == d.id).collect();
        msgs.sort_by(|a, b| a.seq_y.total_cmp(&b.seq_y));
        // Un actor normal también puede participar: se le dibuja su línea de vida.
        let low = msgs.last().map(|c| c.seq_y + 30.0).unwrap_or(0.0);
        for n in &d.nodes { if m.el(n.el).is_some_and(|e| e.kind == "Actor") { let r = node_rect(n); if low > r.bottom() { sc.line(vec![pos2(r.center().x, r.bottom() + 6.0), pos2(r.center().x, low)], Stroke::new(1.0, SOFT), true) } } }
        for (i, c) in msgs.iter().enumerate() {
            if c.kind != "Message" || c.src == c.dst { continue }
            let end = msgs[i + 1..].iter().find(|r| r.kind == "Reply" && r.src == c.dst && r.dst == c.src).map(|r| r.seq_y).unwrap_or(c.seq_y + 30.0);
            if let Some(n) = idx.get(&c.dst) {
                let x = n.x + n.w / 2.0;
                sc.rect(Rect::from_min_max(pos2(x - 5.0, c.seq_y), pos2(x + 5.0, end)), 0.0, Color32::from_rgb(246, 229, 200), Stroke::new(1.0, INK));
            }
        }
        links(sc, m, d, &idx, active, sel_conn);
    }
    if d.hand { sc.sketch() }
}
fn links(sc: &mut Scene, m: &Model, d: &Diagram, idx: &NodeIndex, active: &dyn Fn(Id) -> bool, sel: Option<Id>) {
    for l in d.links.iter().filter(|l| !l.hidden) {
        if let (Some(c), Some(p)) = (m.connectors.get(&l.conn), path(m, d, idx, l)) {
            draw_link(sc, m, d, c, &p, active(c.id), sel == Some(c.id));
        }
    }
}

pub fn dist_to_path(p: &[Pos2], q: Pos2) -> f32 {
    p.windows(2).map(|w| {
        let d = w[1] - w[0];
        let t = if d.length_sq() > 0.0 { ((q - w[0]).dot(d) / d.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
        q.distance(w[0] + d * t)
    }).fold(f32::MAX, f32::min)
}
