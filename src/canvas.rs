//! El lienzo: ver, seleccionar, mover, conectar y editar un diagrama.
use crate::app::{Act, App, Drop, Tab};
use crate::kinds::{self, Shape};
use crate::model::*;
use crate::scene::{Scene, View};
use crate::shapes::{self, node_rect};
use crate::ui::pal;
use egui::{pos2, vec2, Align2, Color32, CursorIcon, FontId, Key, PointerButton, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::collections::HashSet;

#[derive(Clone, Default)]
pub enum Tool {
    #[default]
    Select,
    Element(String),
    Conn(String),
}
#[derive(Default)]
pub enum Drag {
    #[default]
    None,
    Pan,
    Marquee(Pos2),
    Move { from: Pos2, orig: Vec<(Id, f32, f32)>, bends: Vec<(Id, Vec<(f32, f32)>)>, moved: bool },
    Resize { el: Id, h: usize, orig: Rect },
    Connect { src: Id, kind: Option<String> },
    Bend { conn: Id, i: usize, fresh: bool },
    Message { conn: Id },
}
pub struct Pending { pub src: Id, pub dst: Option<Id>, pub at: Pos2, pub screen: Pos2, pub opened: f64 }
#[derive(Default)]
pub struct CanvasState {
    pub tool: Tool,
    pub drag: Drag,
    pub rename: Option<(Id, String, bool)>,
    pub pending: Option<Pending>,
    pub menu_at: Pos2,
    pub menu_hit: Option<Hit>,
    pub guides: Vec<[Pos2; 2]>,
    pub rect: Option<Rect>,
    pub fit: bool,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Hit { Node(Id), Conn(Id) }

const HANDLES: [(f32, f32); 8] = [(0.0, 0.0), (0.5, 0.0), (1.0, 0.0), (1.0, 0.5), (1.0, 1.0), (0.5, 1.0), (0.0, 1.0), (0.0, 0.5)];

fn hit(m: &Model, d: &Diagram, p: Pos2, z: f32) -> Option<Hit> {
    let body = |container: bool| d.nodes.iter().rev().find(|n| {
        m.el(n.el).is_some_and(|e| {
            let r = node_rect(n);
            if kinds::is_container(&e.kind) != container { return false }
            if kinds::kind(&e.kind).shape == Shape::Lifeline {
                return Rect::from_min_size(r.min, vec2(r.width(), shapes::HEAD)).contains(p) || (r.contains(p) && (p.x - r.center().x).abs() < 9.0);
            }
            r.expand(if r.height() < 14.0 { 5.0 } else { 0.0 }).contains(p)
        })
    }).map(|n| Hit::Node(n.el));
    let idx = shapes::index(d);
    let link = || d.links.iter().filter(|l| !l.hidden).filter_map(|l| shapes::path(m, d, &idx, l).map(|q| (shapes::dist_to_path(&q, p), l.conn)))
        .filter(|x| x.0 < 6.0 / z.min(1.5)).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| Hit::Conn(x.1));
    if d.kind == "Sequence" { link().or_else(|| body(false)).or_else(|| body(true)) } else { body(false).or_else(link).or_else(|| body(true)) }
}

impl App {
    fn snap_v(&self, p: Pos2) -> Pos2 {
        if self.cfg.snap { pos2((p.x / 10.0).round() * 10.0, (p.y / 10.0).round() * 10.0) } else { pos2(p.x.round(), p.y.round()) }
    }
    pub fn zoom_to_fit(&mut self, ctx: &egui::Context, did: Id) {
        let (Some(d), Some(r)) = (self.m.diagrams.get(&did), self.cv.rect) else { return };
        let b = crate::report::diagram_scene(ctx, &self.m, d).bounds();
        let z = ((r.width() - 70.0) / b.width()).min((r.height() - 70.0) / b.height()).clamp(0.1, 1.25);
        self.views.insert(did, (r.size() / 2.0 - b.center().to_vec2() * z, z));
    }
    pub fn place_new(&mut self, ctx: &egui::Context, did: Id, kind: &str, at: Pos2) -> Id {
        // Un estereotipo propio se crea a partir de su figura base.
        if let Some(s) = kind.strip_prefix('@') {
            let s = self.m.stereos.iter().find(|x| x.name == s).cloned().unwrap_or(Stereo { name: s.into(), base: "Class".into(), ..Default::default() });
            let id = self.place_new(ctx, did, &s.base, at);
            let e = self.m.elements.get_mut(&id).unwrap();
            e.stereotype = s.name.clone();
            e.fill = Some(s.fill);
            e.tags.extend(s.tags.split(',').map(|t| t.trim()).filter(|t| !t.is_empty()).map(|t| { let (a, b) = t.split_once('=').unwrap_or((t, "")); (a.trim().to_string(), b.trim().to_string()) }));
            return id;
        }
        let k = kinds::kind(kind);
        let parent = self.m.diagrams[&did].parent;
        let name = match k.shape {
            Shape::Initial => "Inicio".into(), Shape::Final => "Fin".into(), Shape::Bar | Shape::FlowFinal | Shape::Diamond | Shape::Note | Shape::Port => String::new(),
            Shape::GwO | Shape::GwPlus | Shape::GwX | Shape::EvMid | Shape::Timer => String::new(),
            _ if kind == "Fragment" => "condición".into(),
            _ => self.m.unique_name(&k.label.split(" (").next().unwrap_or("Elemento").replace(" / ", " ")),
        };
        let id = self.m.add_element(kind, &name, parent);
        if kind == "Table" { self.m.elements.get_mut(&id).unwrap().attrs.push(Attribute { name: "id".into(), ty: "INTEGER".into(), pk: true, not_null: true, ..Default::default() }) }
        self.m.elements.get_mut(&id).unwrap().attrs.extend(crate::shapes2::starter(kind));
        let mut n = Node { el: id, x: at.x, y: at.y, w: k.w, h: k.h, ..Default::default() };
        let s = shapes::natural_size(&Scene::new(ctx), &self.m.elements[&id], &n);
        n.w = n.w.max(s.x);
        if k.shape == Shape::Lifeline {
            n.y = self.m.diagrams[&did].nodes.iter().filter(|o| self.m.el(o.el).is_some_and(|e| kinds::kind(&e.kind).shape == Shape::Lifeline)).map(|o| o.y).next().unwrap_or(n.y);
        }
        self.m.diagrams.get_mut(&did).unwrap().nodes.push(n);
        id
    }
    /// Agrega a un diagrama un elemento que ya existe, con las relaciones que tenga con los demás.
    pub fn place_existing(&mut self, ctx: &egui::Context, did: Id, el: Id, at: Pos2) {
        let Some(e) = self.m.el(el).cloned() else { return };
        let d = &self.m.diagrams[&did];
        if d.nodes.iter().any(|n| n.el == el) { self.toast("Ese elemento ya está en el diagrama"); return }
        let k = kinds::kind(&e.kind);
        let mut n = Node { el, x: at.x, y: at.y, w: k.w, h: k.h, ..Default::default() };
        let s = shapes::natural_size(&Scene::new(ctx), &e, &n);
        (n.w, n.h) = (n.w.max(s.x), n.h.max(s.y));
        let here: HashSet<Id> = d.nodes.iter().map(|n| n.el).chain([el]).collect();
        let links: Vec<LinkView> = self.m.connectors.values().filter(|c| c.seq_diagram == 0 && (c.src == el || c.dst == el) && here.contains(&c.src) && here.contains(&c.dst) && !d.links.iter().any(|l| l.conn == c.id))
            .map(|c| LinkView { conn: c.id, route: self.route, ..Default::default() }).collect();
        let d = self.m.diagrams.get_mut(&did).unwrap();
        d.nodes.push(n);
        d.links.extend(links);
    }
    pub fn connect(&mut self, did: Id, kind: &str, src: Id, dst: Id, y: f32) -> Id {
        let id = self.m.add_connector(kind, src, dst);
        let d = self.m.diagrams.get_mut(&did).unwrap();
        d.links.push(LinkView { conn: id, route: self.route, ..Default::default() });
        if d.kind == "Sequence" && kinds::is_message(kind) {
            let c = self.m.connectors.get_mut(&id).unwrap();
            c.seq_diagram = did;
            c.seq_y = y;
            c.name = "mensaje()".into();
            // Las líneas de vida crecen para que quepa el mensaje nuevo.
            let life: HashSet<Id> = d.nodes.iter().map(|n| n.el).filter(|i| self.m.elements.get(i).is_some_and(|e| kinds::kind(&e.kind).shape == Shape::Lifeline)).collect();
            for n in d.nodes.iter_mut().filter(|n| life.contains(&n.el)) { if n.y + n.h < y + 50.0 { n.h = y + 50.0 - n.y } }
        }
        id
    }

    pub fn canvas(&mut self, ui: &mut Ui, did: Id) {
        let p = pal(ui);
        let rect = ui.available_rect_before_wrap();
        self.cv.rect = Some(rect);
        let resp = ui.allocate_rect(rect, Sense::click_and_drag());
        let ctx = ui.ctx().clone();
        // Un guion antiguo pudo dejar cajas sin medida, que no se veían.
        if self.m.diagrams.get(&did).is_some_and(|d| d.nodes.iter().any(|n| !(n.w > 0.0 && n.h > 0.0))) && !self.m.is_locked(did) { crate::layout::heal(&mut self.m, did, &Self::sizer(&ctx)) }
        if self.cv.fit || !self.views.contains_key(&did) { self.cv.fit = false; self.zoom_to_fit(&ctx, did) }
        let (pan, zoom) = self.views[&did];
        let mut v = View { origin: rect.min, pan, zoom };
        let mouse = ctx.input(|i| i.pointer.latest_pos()).unwrap_or(rect.center());

        // Desplazar y ampliar
        if resp.hovered() {
            let (scroll, zd) = ctx.input(|i| (i.smooth_scroll_delta(), i.zoom_delta()));
            if zd != 1.0 {
                let w = v.to_world(mouse);
                v.zoom = (v.zoom * zd).clamp(0.1, 5.0);
                v.pan = mouse - rect.min - w.to_vec2() * v.zoom;
            }
            v.pan += scroll;
        }
        if resp.dragged_by(PointerButton::Middle) || matches!(self.cv.drag, Drag::Pan) { v.pan += ctx.input(|i| i.pointer.delta()) }

        let w = v.to_world(mouse);
        self.canvas_input(ui, &resp, did, &v, w, mouse);
        self.views.insert(did, (v.pan, v.zoom));
        let Some(d) = self.m.diagrams.get(&did) else { return };

        // Fondo y cuadrícula
        let pt = ui.painter_at(rect);
        pt.rect_filled(rect, 0, p.canvas);
        if self.cfg.grid && v.zoom > 0.35 {
            let step = 20.0 * v.zoom;
            let (mut x, y0) = (rect.left() + v.pan.x.rem_euclid(step), rect.top() + v.pan.y.rem_euclid(step));
            while x < rect.right() {
                let mut y = y0;
                while y < rect.bottom() { pt.rect_filled(Rect::from_center_size(pos2(x, y), Vec2::splat(1.5)), 0, p.grid); y += step }
                x += step;
            }
        }
        let mut sc = Scene::new(&ctx);
        let sim = (self.sim.diagram == did).then_some(&self.sim);
        let on = |i: Id| sim.is_some_and(|s| s.active.contains(&i) || s.conn == Some(i));
        shapes::draw_diagram(&mut sc, &self.m, d, &on, self.sel_conn);
        sc.paint(&pt, &v);
        let accent = crate::ui::pal(ui).pick;
        if d.nodes.is_empty() {
            pt.text(rect.center() - vec2(0.0, 14.0), Align2::CENTER_CENTER, "Este diagrama está vacío", crate::ui::bold(17.0), shapes::INK);
            pt.text(rect.center() + vec2(0.0, 12.0), Align2::CENTER_CENTER, "Arrastra una figura desde las herramientas de la izquierda", FontId::proportional(13.0), shapes::SOFT);
        }

        // Selección
        for id in &self.sel {
            if let Some(n) = d.nodes.iter().find(|n| n.el == *id) {
                let r = v.rect(node_rect(n)).expand(3.0);
                pt.extend(egui::Shape::dashed_line(&[r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()], Stroke::new(1.2, accent), 5.0, 3.0));
                if self.sel.len() == 1 {
                    for h in HANDLES { pt.rect(Rect::from_center_size(handle(r, h), Vec2::splat(7.0)), 1, Color32::WHITE, Stroke::new(1.2, accent), StrokeKind::Middle); }
                    let q = linker(r);
                    pt.circle(q, 9.0, accent, Stroke::new(1.5, Color32::WHITE));
                    pt.arrow(q - vec2(4.0, 0.0), vec2(8.5, 0.0), Stroke::new(1.6, Color32::WHITE));
                }
            }
        }
        if let Some(l) = self.sel_conn.and_then(|c| d.links.iter().find(|l| l.conn == c)) {
            for b in &l.bends { pt.rect(Rect::from_center_size(v.to_screen(pos2(b.0, b.1)), Vec2::splat(8.0)), 1, Color32::WHITE, Stroke::new(1.3, accent), StrokeKind::Middle); }
        }
        for g in &self.cv.guides { pt.line_segment([v.to_screen(g[0]), v.to_screen(g[1])], Stroke::new(1.0, Color32::from_rgb(66, 122, 161))); }
        match &self.cv.drag {
            Drag::Marquee(a) => { pt.rect(Rect::from_two_pos(v.to_screen(*a), mouse), 0, accent.gamma_multiply(0.12), Stroke::new(1.0, accent), StrokeKind::Middle); }
            Drag::Connect { src, .. } => if let Some(n) = d.nodes.iter().find(|n| n.el == *src) {
                let r = v.rect(node_rect(n));
                let from = if d.kind == "Sequence" { pos2(r.center().x, mouse.y) } else { r.center() };
                pt.line_segment([from, mouse], Stroke::new(1.8, accent));
                if let Some(Hit::Node(t)) = hit(&self.m, d, w, v.zoom) { if let Some(n) = d.nodes.iter().find(|n| n.el == t) { pt.rect_stroke(v.rect(node_rect(n)).expand(4.0), 4, Stroke::new(2.0, accent), StrokeKind::Middle); } }
            },
            _ => {}
        }
        // Vista previa de lo que se va a colocar
        let ghost = match &self.cv.tool { Tool::Element(k) if resp.hovered() => Some(k.clone()), _ => resp.dnd_hover_payload::<Drop>().and_then(|x| match &*x { Drop::Tool(k) => Some(k.clone()), _ => None }) };
        if let Some(k) = ghost {
            let k = kinds::kind(&k);
            pt.rect(Rect::from_center_size(mouse, vec2(k.w, k.h) * v.zoom), 3, accent.gamma_multiply(0.12), Stroke::new(1.2, accent), StrokeKind::Middle);
        }
        // Puntos de pausa de la simulación
        for n in d.nodes.iter().filter(|n| self.sim.stops.contains(&n.el)) { pt.circle(v.rect(node_rect(n)).left_top(), 5.5, Color32::from_rgb(196, 56, 44), Stroke::new(1.5, Color32::WHITE)); }
        if self.cfg.minimap && !d.nodes.is_empty() { self.minimap(ui, did, rect, &v, &sc) }
        self.rename_box(ui, did, &v);
        self.pending_menu(ui, did);
        // Barra de ampliación
        let bar = Rect::from_min_size(pos2(rect.left() + 10.0, rect.bottom() - 40.0), vec2(149.0, 31.0));
        ui.painter().rect(bar, 6, p.ribbon, Stroke::new(1.0, p.line), StrokeKind::Middle);
        ui.scope_builder(egui::UiBuilder::new().max_rect(bar.shrink2(vec2(4.0, 3.0))).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let z = self.views[&did].1;
            if crate::ui::icon_button(ui, "magnifying-glass-minus", "Alejar", false).clicked() { self.zoom_by(did, 1.0 / 1.2) }
            if ui.add(egui::Button::new(format!("{:.0} %", z * 100.0)).frame(false).min_size(vec2(56.0, 24.0))).on_hover_text("Volver al 100 %").clicked() { self.zoom_by(did, 1.0 / z) }
            if crate::ui::icon_button(ui, "magnifying-glass-plus", "Acercar", false).clicked() { self.zoom_by(did, 1.2) }
            if crate::ui::icon_button(ui, "expand", "Ver todo el diagrama", false).clicked() { self.cv.fit = true }
        });
    }
    pub fn zoom_by(&mut self, did: Id, k: f32) {
        if let (Some((pan, z)), Some(r)) = (self.views.get_mut(&did), self.cv.rect) {
            let c = r.size() / 2.0;
            let w = (c - *pan) / *z;
            *z = (*z * k).clamp(0.1, 5.0);
            *pan = c - w * *z;
        }
    }

    fn canvas_input(&mut self, ui: &mut Ui, resp: &egui::Response, did: Id, v: &View, w: Pos2, mouse: Pos2) {
        let ctx = ui.ctx().clone();
        let (pressed, released, dbl, ctrl, shift, space, now) = ctx.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_released(), i.pointer.button_double_clicked(PointerButton::Primary), i.modifiers.command, i.modifiers.shift, i.key_down(Key::Space), i.time));
        let Some(d) = self.m.diagrams.get(&did).cloned() else { return };
        let over = hit(&self.m, &d, w, v.zoom);

        if let Some(x) = resp.dnd_release_payload::<Drop>() {
            self.snap();
            match &*x {
                Drop::Tool(k) => {
                    let s = kinds::kind(k);
                    let at = self.snap_v(w - vec2(s.w, s.h) / 2.0);
                    let id = self.place_new(&ctx, did, k, at);
                    self.select_one(id);
                    self.start_rename(id);
                }
                Drop::Item(Item::Element(e)) => { let at = self.snap_v(w - vec2(60.0, 30.0)); self.place_existing(&ctx, did, *e, at); self.select_one(*e) }
                Drop::Item(Item::Package(k)) => {
                    let mut at = self.snap_v(w);
                    for e in self.m.elements.values().filter(|e| e.parent == *k).map(|e| e.id).collect::<Vec<_>>() { self.place_existing(&ctx, did, e, at); at += vec2(30.0, 30.0) }
                }
                _ => {}
            }
            return;
        }
        // Cursor
        if resp.hovered() {
            let mut c = match (&self.cv.tool, over) { (Tool::Element(_), _) | (Tool::Conn(_), _) => CursorIcon::Crosshair, (_, Some(_)) => CursorIcon::PointingHand, _ => CursorIcon::Default };
            if space { c = CursorIcon::Grab }
            if let Some(n) = self.single(&d) {
                let r = v.rect(node_rect(n)).expand(3.0);
                if let Some(i) = HANDLES.iter().position(|h| handle(r, *h).distance(mouse) < 7.0) { c = [CursorIcon::ResizeNwSe, CursorIcon::ResizeVertical, CursorIcon::ResizeNeSw, CursorIcon::ResizeHorizontal][i % 4] }
                if linker(r).distance(mouse) < 11.0 { c = CursorIcon::Crosshair }
            }
            ctx.set_cursor_icon(c);
        }

        if pressed && resp.hovered() {
            if self.cv.rename.is_some() { self.finish_rename() }
            if self.cv.pending.as_ref().is_some_and(|q| now - q.opened > 0.2) { self.cv.pending = None }
            ctx.memory_mut(|m| if let Some(f) = m.focused() { m.surrender_focus(f) });
            if space { self.cv.drag = Drag::Pan; return }
            match self.cv.tool.clone() {
                Tool::Element(k) => {
                    self.snap();
                    let s = kinds::kind(&k);
                    let at = self.snap_v(w - vec2(s.w, s.h) / 2.0);
                    let id = self.place_new(&ctx, did, &k, at);
                    if !shift { self.cv.tool = Tool::Select }
                    self.select_one(id);
                    self.start_rename(id);
                    return;
                }
                Tool::Conn(k) => { if let Some(Hit::Node(s)) = over { self.cv.drag = Drag::Connect { src: s, kind: Some(k) } } return }
                Tool::Select => {}
            }
            if let Some(n) = self.single(&d) {
                let r = v.rect(node_rect(n)).expand(3.0);
                if linker(r).distance(mouse) < 11.0 { self.cv.drag = Drag::Connect { src: n.el, kind: None }; return }
                if let Some(h) = HANDLES.iter().position(|h| handle(r, *h).distance(mouse) < 7.0) {
                    self.snap();
                    self.cv.drag = Drag::Resize { el: n.el, h, orig: node_rect(n) };
                    return;
                }
            }
            if let Some(l) = self.sel_conn.and_then(|c| d.links.iter().find(|l| l.conn == c)) {
                if let Some(i) = l.bends.iter().position(|b| v.to_screen(pos2(b.0, b.1)).distance(mouse) < 8.0) {
                    if ctrl { self.snap(); self.m.diagrams.get_mut(&did).unwrap().links.iter_mut().find(|x| x.conn == l.conn).unwrap().bends.remove(i); return }
                    self.snap();
                    self.cv.drag = Drag::Bend { conn: l.conn, i, fresh: false };
                    return;
                }
            }
            match over {
                Some(Hit::Node(id)) => {
                    if ctrl || shift { if let Some(i) = self.sel.iter().position(|x| *x == id) { self.sel.remove(i); } else { self.sel.push(id) } self.sel_conn = None }
                    else if !self.sel.contains(&id) { self.select_one(id) }
                    // Un contenedor lleva consigo lo que tiene dentro.
                    let mut ids: HashSet<Id> = self.sel.iter().copied().collect();
                    for s in &self.sel {
                        if let Some(n) = d.nodes.iter().find(|n| n.el == *s).filter(|_| self.m.el(*s).is_some_and(|e| kinds::is_container(&e.kind))) {
                            let r = node_rect(n);
                            ids.extend(d.nodes.iter().filter(|o| r.contains_rect(node_rect(o))).map(|o| o.el));
                        }
                    }
                    let orig = d.nodes.iter().filter(|n| ids.contains(&n.el)).map(|n| (n.el, n.x, n.y)).collect();
                    let bends = d.links.iter().filter(|l| !l.bends.is_empty() && self.m.connectors.get(&l.conn).is_some_and(|c| ids.contains(&c.src) && ids.contains(&c.dst))).map(|l| (l.conn, l.bends.clone())).collect();
                    self.cv.drag = Drag::Move { from: w, orig, bends, moved: false };
                }
                Some(Hit::Conn(c)) => {
                    let was = self.sel_conn == Some(c);
                    self.sel.clear();
                    self.sel_conn = Some(c);
                    self.focus_item = Some(Item::Connector(c));
                    if self.m.connectors.get(&c).is_some_and(|k| k.seq_diagram != 0) { self.snap(); self.cv.drag = Drag::Message { conn: c } }
                    else if was && !dbl { self.cv.drag = Drag::Bend { conn: c, i: usize::MAX, fresh: true } }
                }
                None => {
                    if !ctrl && !shift { self.sel.clear(); self.sel_conn = None; self.focus_item = Some(Item::Diagram(did)) }
                    self.cv.drag = Drag::Marquee(w);
                }
            }
        }

        // Arrastre en curso
        let moving = ctx.input(|i| i.pointer.primary_down() && i.pointer.delta() != Vec2::ZERO);
        let mut drag = std::mem::take(&mut self.cv.drag);
        match &mut drag {
            Drag::Move { from, orig, bends, moved } if moving || *moved => {
                let mut dl = w - *from;
                if !*moved && dl.length() * v.zoom > 4.0 { self.snap(); *moved = true }
                if *moved {
                    self.cv.guides.clear();
                    if shift { if dl.x.abs() > dl.y.abs() { dl.y = 0.0 } else { dl.x = 0.0 } }
                    if let Some(f) = orig.first() { let q = self.snap_v(pos2(f.1 + dl.x, f.2 + dl.y)); dl = q - pos2(f.1, f.2) }
                    // Guías: alinea el centro o los bordes con otro elemento cercano.
                    if let (1, Some(n)) = (orig.len(), orig.first().and_then(|o| d.nodes.iter().find(|n| n.el == o.0))) {
                        let r = Rect::from_min_size(pos2(orig[0].1, orig[0].2) + dl, vec2(n.w, n.h));
                        let near = 6.0 / v.zoom;
                        let others: Vec<Rect> = d.nodes.iter().filter(|o| o.el != n.el).map(node_rect).collect();
                        if let Some((o, k)) = others.iter().flat_map(|o| [(o, o.center().x - r.center().x), (o, o.left() - r.left())]).filter(|x| x.1.abs() < near).min_by(|a, b| a.1.abs().total_cmp(&b.1.abs())) {
                            dl.x += k;
                            let x = if (o.center().x - r.center().x - k).abs() < 0.1 { o.center().x } else { o.left() };
                            self.cv.guides.push([pos2(x, r.top().min(o.top())), pos2(x, r.bottom().max(o.bottom()))]);
                        }
                        if let Some((o, k)) = others.iter().flat_map(|o| [(o, o.center().y - r.center().y), (o, o.top() - r.top())]).filter(|x| x.1.abs() < near).min_by(|a, b| a.1.abs().total_cmp(&b.1.abs())) {
                            dl.y += k;
                            let y = if (o.center().y - r.center().y - k).abs() < 0.1 { o.center().y } else { o.top() };
                            self.cv.guides.push([pos2(r.left().min(o.left()), y), pos2(r.right().max(o.right()), y)]);
                        }
                    }
                    let g = self.m.diagrams.get_mut(&did).unwrap();
                    for (id, x, y) in orig.iter() { if let Some(n) = g.nodes.iter_mut().find(|n| n.el == *id) { n.x = x + dl.x; n.y = y + dl.y } }
                    for (c, b) in bends.iter() { if let Some(l) = g.links.iter_mut().find(|l| l.conn == *c) { l.bends = b.iter().map(|p| (p.0 + dl.x, p.1 + dl.y)).collect() } }
                }
            }
            Drag::Resize { el, h, orig } => {
                let q = self.snap_v(w);
                let (hx, hy) = HANDLES[*h];
                let mut r = *orig;
                let bar = self.m.el(*el).is_some_and(|e| kinds::kind(&e.kind).shape == Shape::Bar);
                let least = if bar { 6.0 } else { 20.0 };
                if hx == 0.0 { r.min.x = q.x.min(r.max.x - least) } else if hx == 1.0 { r.max.x = q.x.max(r.min.x + least) }
                if hy == 0.0 { r.min.y = q.y.min(r.max.y - least) } else if hy == 1.0 { r.max.y = q.y.max(r.min.y + least) }
                if let Some(n) = self.m.diagrams.get_mut(&did).unwrap().nodes.iter_mut().find(|n| n.el == *el) { (n.x, n.y, n.w, n.h) = (r.min.x, r.min.y, r.width(), r.height()) }
            }
            Drag::Bend { conn, i, fresh } if moving => {
                if *fresh {
                    // Se inserta el punto en el tramo más cercano al cursor.
                    let idx = shapes::index(&d);
                    if let Some(l) = d.links.iter().find(|l| l.conn == *conn) {
                        let mut pts: Vec<Pos2> = vec![];
                        if let Some(q) = shapes::path(&self.m, &d, &idx, l) { pts.push(q[0]); pts.extend(l.bends.iter().map(|b| pos2(b.0, b.1))); pts.push(*q.last().unwrap()) }
                        let at = pts.windows(2).enumerate().min_by(|a, b| shapes::dist_to_path(a.1, w).total_cmp(&shapes::dist_to_path(b.1, w))).map(|x| x.0).unwrap_or(0);
                        self.snap();
                        self.m.diagrams.get_mut(&did).unwrap().links.iter_mut().find(|l| l.conn == *conn).unwrap().bends.insert(at, (w.x, w.y));
                        *i = at;
                        *fresh = false;
                    }
                }
                let q = self.snap_v(w);
                if let Some(b) = self.m.diagrams.get_mut(&did).unwrap().links.iter_mut().find(|l| l.conn == *conn).and_then(|l| l.bends.get_mut(*i)) { *b = (q.x, q.y) }
            }
            Drag::Message { conn } if moving => { if let Some(c) = self.m.connectors.get_mut(conn) { c.seq_y = (w.y / 5.0).round() * 5.0 } self.dirty = true }
            _ => {}
        }
        if !released && ctx.input(|i| i.pointer.primary_down()) { self.cv.drag = drag } else {
            self.cv.guides.clear();
            match drag {
                Drag::Marquee(a) => {
                    let r = Rect::from_two_pos(a, w);
                    if r.width() + r.height() > 6.0 {
                        for n in &d.nodes { if r.contains_rect(node_rect(n)) && !self.sel.contains(&n.el) { self.sel.push(n.el) } }
                        if self.sel.len() == 1 { self.focus_item = Some(Item::Element(self.sel[0])) }
                    }
                }
                Drag::Move { moved: false, .. } => if let (Some(Hit::Node(id)), false) = (over, ctrl || shift) { if self.sel.len() > 1 && resp.clicked() { self.select_one(id) } },
                Drag::Connect { src, kind } => {
                    let dst = match over { Some(Hit::Node(t)) => Some(t), _ => None };
                    match (dst, kind) {
                        (Some(t), Some(k)) if t != src || d.nodes.iter().find(|n| n.el == src).is_some_and(|n| node_rect(n).contains(w)) => {
                            self.snap();
                            let id = self.connect(did, &k, src, t, w.y);
                            if !shift { self.cv.tool = Tool::Select }
                            self.sel.clear();
                            self.sel_conn = Some(id);
                            self.focus_item = Some(Item::Connector(id));
                        }
                        (t, None) if t != Some(src) => self.cv.pending = Some(Pending { src, dst: t, at: w, screen: mouse, opened: now }),
                        _ => {}
                    }
                }
                _ => {}
            }
        }

        if resp.double_clicked() {
            match over {
                Some(Hit::Node(id)) => self.start_rename(id),
                Some(Hit::Conn(_)) => { self.cfg.props = true; self.prop_tab = 0 }
                None => {}
            }
        }
        if resp.secondary_clicked() {
            self.cv.menu_at = w;
            self.cv.menu_hit = over;
            match over {
                Some(Hit::Node(id)) if !self.sel.contains(&id) => self.select_one(id),
                Some(Hit::Conn(c)) => { self.sel.clear(); self.sel_conn = Some(c); self.focus_item = Some(Item::Connector(c)) }
                _ => {}
            }
        }
        let mut act = None;
        resp.context_menu(|ui| act = self.canvas_menu(ui, did));
        if let Some(a) = act { self.run(&ctx, a) }
    }

    fn single<'a>(&self, d: &'a Diagram) -> Option<&'a Node> {
        if self.sel.len() == 1 { d.nodes.iter().find(|n| n.el == self.sel[0]) } else { None }
    }

    fn canvas_menu(&mut self, ui: &mut Ui, did: Id) -> Option<Act> {
        let mut act = None;
        ui.set_min_width(210.0);
        let mut item = |ui: &mut Ui, t: &str, k: &str, a: Act| { if ui.add(egui::Button::new(t).shortcut_text(k.to_string())).clicked() { act = Some(a) } };
        match self.cv.menu_hit {
            Some(Hit::Node(id)) => {
                item(ui, "Cambiar nombre", "F2", Act::Rename);
                item(ui, "Propiedades", "Alt+Enter", Act::ShowProps(0));
                if self.m.el(id).is_some_and(|e| kinds::has_features(&e.kind)) { item(ui, "Atributos", "F9", Act::ShowProps(1)); item(ui, "Operaciones", "F10", Act::ShowProps(1)); }
                item(ui, "Buscar en el explorador", "Alt+G", Act::Reveal(id));
                item(ui, "Ver trazabilidad", "", Act::Open(Tab::Trace));
                item(ui, if self.m.is_locked(id) { "Desbloquear" } else { "Bloquear" }, "", Act::Lock);
                item(ui, "Marcar como favorito", "", Act::Favorite);
                item(ui, "Punto de pausa", "", Act::Break);
                ui.separator();
                let kids: Vec<(Id, String)> = self.m.diagrams.values().filter(|d| d.parent == id).map(|d| (d.id, d.name.clone())).collect();
                for (k, n) in kids { item(ui, &format!("Abrir «{n}»"), "", Act::Open(Tab::Diagram(k))) }
                item(ui, "Agregar diagrama dentro…", "", Act::NewDiagram(Some(id)));
                item(ui, "Agregar elementos relacionados", "", Act::InsertRelated);
                if self.m.el(id).is_some_and(crate::codegen::is_code) { item(ui, "Generar código", "F11", Act::Open(Tab::Code)); }
                if self.m.el(id).is_some_and(|e| kinds::has_features(&e.kind)) {
                    let n = self.m.diagrams[&did].nodes.iter().find(|n| n.el == id).cloned().unwrap_or_default();
                    item(ui, if n.hide_attrs { "Mostrar atributos" } else { "Ocultar atributos" }, "", Act::ToggleFeatures(true));
                    item(ui, if n.hide_ops { "Mostrar operaciones" } else { "Ocultar operaciones" }, "", Act::ToggleFeatures(false));
                }
                ui.separator();
                item(ui, "Ajustar al contenido", "", Act::FitSize);
                item(ui, "Traer al frente", "", Act::Order(true));
                item(ui, "Enviar al fondo", "", Act::Order(false));
                ui.separator();
                item(ui, "Copiar", "Ctrl+C", Act::Copy);
                item(ui, "Duplicar", "Ctrl+D", Act::Duplicate);
                item(ui, "Quitar del diagrama", "Supr", Act::Remove);
                item(ui, "Eliminar del modelo", "Ctrl+Supr", Act::DeleteModel);
            }
            Some(Hit::Conn(_)) => {
                item(ui, "Propiedades", "", Act::ShowProps(0));
                item(ui, "Invertir dirección", "", Act::Reverse);
                ui.separator();
                item(ui, "Línea directa", "", Act::SetRoute(Route::Direct));
                item(ui, "Línea en ángulo recto", "", Act::SetRoute(Route::Ortho));
                item(ui, "Línea curva", "", Act::SetRoute(Route::Curve));
                item(ui, "Quitar dobleces", "", Act::Straighten);
                ui.separator();
                item(ui, "Ocultar en este diagrama", "", Act::HideConn);
                item(ui, "Eliminar del modelo", "Supr", Act::DeleteModel);
            }
            None => {
                let kind = self.m.diagrams.get(&did).map(|d| d.kind.clone()).unwrap_or_default();
                let mut add = None;
                ui.menu_button("Agregar", |ui| for k in kinds::diagram(&kind).elements { if ui.button(kinds::label(k)).clicked() { add = Some(k.to_string()) } });
                item(ui, "Pegar", "Ctrl+V", Act::Paste);
                item(ui, "Seleccionar todo", "Ctrl+A", Act::SelectAll);
                ui.separator();
                item(ui, "Ordenar automáticamente", "", Act::Layout(crate::layout::Style::Layers));
                item(ui, "Mostrar conectores ocultos", "", Act::ShowConns);
                item(ui, "Ver todo el diagrama", "Ctrl+0", Act::Fit);
                ui.separator();
                item(ui, "Guardar como imagen…", "", Act::ExportPng);
                item(ui, "Copiar como imagen", "", Act::CopyImage);
                item(ui, "Propiedades del diagrama", "", Act::ShowProps(0));
                if let Some(k) = add { act = Some(Act::AddAt(k)) }
            }
        }
        act
    }

    pub fn start_rename(&mut self, id: Id) {
        if let Some(e) = self.m.el(id) { self.cv.rename = Some((id, if e.kind == "Note" { e.notes.clone() } else { e.name.clone() }, true)) }
    }
    pub fn finish_rename(&mut self) {
        if let Some((id, t, _)) = self.cv.rename.take() {
            let Some(e) = self.m.el(id) else { return };
            let note = e.kind == "Note";
            if (if note { &e.notes } else { &e.name }) != &t {
                self.snap();
                let e = self.m.elements.get_mut(&id).unwrap();
                if note { e.notes = t } else { e.name = t.trim().to_string() }
            }
        }
    }
    fn rename_box(&mut self, ui: &mut Ui, did: Id, v: &View) {
        let Some((id, mut t, mut first)) = self.cv.rename.clone() else { return };
        let Some(n) = self.m.diagrams.get(&did).and_then(|d| d.nodes.iter().find(|n| n.el == id)) else { self.cv.rename = None; return };
        let r = v.rect(node_rect(n));
        let note = self.m.el(id).is_some_and(|e| e.kind == "Note");
        let w = r.width().max(160.0);
        let at = if note { r.min } else { pos2(r.center().x - w / 2.0, (r.center().y - 13.0).min(r.top() + 40.0)) };
        let mut done = false;
        egui::Area::new(egui::Id::unique("rename")).fixed_pos(at).order(egui::Order::Foreground).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).inner_margin(2).show(ui, |ui| {
                let te = if note { egui::TextEdit::multiline(&mut t).desired_rows(3) } else { egui::TextEdit::singleline(&mut t) };
                let mut o = te.id(egui::Id::unique(("rename-text", id))).desired_width(w).show(ui);
                let f = o.response.response.clone();
                if first {
                    f.request_focus();
                    o.state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(t.chars().count()))));
                    o.state.store(ui.ctx(), f.id);
                    // Se espera a que suelte el botón: el clic que colocó la figura no debe cerrar el cuadro.
                    first = ui.input(|i| i.pointer.any_down() || i.pointer.any_released());
                } else if f.lost_focus() { done = true }
            });
        });
        let esc = ui.input(|i| i.key_pressed(Key::Escape));
        self.cv.rename = Some((id, t, first));
        if esc { self.cv.rename = None } else if done { self.finish_rename() }
    }

    /// Menú que aparece al soltar un conector nuevo: elige la relación o crea el elemento del otro extremo.
    fn pending_menu(&mut self, ui: &mut Ui, did: Id) {
        let Some(q) = &self.cv.pending else { return };
        let (src, dst, at, screen, opened) = (q.src, q.dst, q.at, q.screen, q.opened);
        let kind = self.m.diagrams.get(&did).map(|d| d.kind.clone()).unwrap_or_default();
        let dk = kinds::diagram(&kind);
        let mut pick: Option<(String, Option<String>)> = None;
        let a = egui::Area::new(egui::Id::unique("quick-link")).fixed_pos(screen).constrain(true).order(egui::Order::Foreground).show(ui.ctx(), |ui| {
            egui::Frame::menu(ui.style()).show(ui, |ui| {
                ui.set_width(200.0);
                crate::ui::panel_title(ui, if dst.is_some() { "Conectar con" } else { "Crear y conectar" });
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                        if dst.is_some() {
                            for c in dk.conns { if ui.add(egui::Button::new(kinds::conn_label(c)).frame(false)).clicked() { pick = Some((c.to_string(), None)) } }
                        } else {
                            for e in dk.elements { if ui.add(egui::Button::new(kinds::label(e)).frame(false)).clicked() { let c = if *e == "Note" { "NoteLink" } else { dk.conns[0] }; pick = Some((c.to_string(), Some(e.to_string()))) } }
                        }
                    });
                });
            });
        });
        let ctx = ui.ctx().clone();
        if let Some((c, e)) = pick {
            self.snap();
            let t = match (dst, e) { (Some(t), _) => t, (None, Some(e)) => { let k = kinds::kind(&e); let p = self.snap_v(at - vec2(k.w, k.h) / 2.0); let id = self.place_new(&ctx, did, &e, p); self.start_rename(id); id } _ => return };
            let id = self.connect(did, &c, src, t, at.y);
            self.sel_conn = Some(id);
            self.sel.clear();
            self.focus_item = Some(Item::Connector(id));
            self.cv.pending = None;
        } else if ctx.input(|i| i.key_pressed(Key::Escape) || (i.pointer.any_pressed() && i.time - opened > 0.2)) && !a.response.contains_pointer() { self.cv.pending = None }
    }

    fn minimap(&mut self, ui: &mut Ui, did: Id, rect: Rect, v: &View, sc: &Scene) {
        let p = pal(ui);
        let size = vec2(190.0, 130.0);
        let r = Rect::from_min_size(rect.max - size - vec2(12.0, 12.0), size);
        let b = sc.bounds();
        // Solo ayuda cuando parte del diagrama queda fuera de la vista.
        if rect.width() < 520.0 || rect.contains_rect(v.rect(b)) { return }
        let b = b.expand(30.0);
        let z = (size.x / b.width()).min(size.y / b.height());
        let o = View { origin: r.center() - b.center().to_vec2() * z, pan: Vec2::ZERO, zoom: z };
        let resp = ui.interact(r, ui.scope_id().with("mini"), Sense::click_and_drag());
        let pt = ui.painter_at(r);
        pt.rect(r, 4, Color32::WHITE, Stroke::NONE, StrokeKind::Inside);
        sc.paint(&pt, &o);
        let seen = Rect::from_min_max(v.to_world(rect.min), v.to_world(rect.max));
        pt.rect(o.rect(seen).intersect(r.shrink(1.0)), 0, p.accent.gamma_multiply(0.10), Stroke::new(1.3, crate::ui::pal(ui).pick), StrokeKind::Inside);
        pt.rect_stroke(r, 4, Stroke::new(1.0, p.line), StrokeKind::Inside);
        if let Some(q) = resp.interact_pointer_pos() { self.views.insert(did, (rect.size() / 2.0 - o.to_world(q).to_vec2() * v.zoom, v.zoom)); }
    }
}
fn handle(r: Rect, h: (f32, f32)) -> Pos2 { pos2(r.left() + r.width() * h.0, r.top() + r.height() * h.1) }
fn linker(r: Rect) -> Pos2 { pos2(r.right() + 17.0, r.top() + 9.0) }
