//! Paneles laterales: herramientas, explorador, propiedades y salida.
use crate::app::{Act, App, Drop, Tab};
use crate::canvas::Tool;
use crate::kinds;
use crate::model::*;
use crate::report::Level;
use crate::ui::{self, combo, field, pal, panel_title};
use egui::{pos2, vec2, Align2, Color32, FontId, Key, Rect, Sense, Stroke, Ui, Vec2};

const SEV: [Color32; 3] = [Color32::from_rgb(190, 60, 44), Color32::from_rgb(200, 130, 20), Color32::from_rgb(66, 122, 161)];

impl App {
    pub fn toolbox(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        let dk = self.box_kind.clone().or_else(|| self.current().map(|d| self.m.diagrams[&d].kind.clone())).unwrap_or_else(|| "Class".into());
        if ui::caption(ui, "Herramientas") { self.cfg.toolbox = false }
        let cur = kinds::diagram(&dk);
        egui::ComboBox::from_id_salt("caja").width(ui.available_width()).height(420.0).selected_text(cur.label).show_ui(ui, |ui| {
            let mut g = "";
            for d in kinds::DIAGRAMS.iter().filter(|d| self.cfg.perspective == 0 || d.group == kinds::GROUPS[self.cfg.perspective - 1] || d.key == dk) {
                if d.group != g { g = d.group; panel_title(ui, g) }
                if ui.selectable_label(d.key == dk, d.label).clicked() { self.box_kind = Some(d.key.into()) }
            }
        });
        field(ui, &mut self.box_filter, "Buscar en todas");
        ui.add_space(2.0);
        let f = self.box_filter.trim().to_lowercase();
        let (els, cons): (Vec<&str>, Vec<&str>) = if f.is_empty() {
            (cur.elements.to_vec(), cur.conns.to_vec())
        } else {
            (kinds::KINDS.iter().filter(|k| k.label.to_lowercase().contains(&f)).map(|k| k.key).collect(), kinds::CONNS.iter().filter(|k| k.label.to_lowercase().contains(&f)).map(|k| k.key).collect())
        };
        let own: Vec<(String, String)> = self.m.stereos.iter().filter(|s| f.is_empty() || s.name.to_lowercase().contains(&f)).map(|s| (format!("@{}", s.name), s.base.clone())).collect();
        let open = self.current().is_some();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            let mut section = |ui: &mut Ui, title: &str, keys: &[&str], conn: bool| {
                if keys.is_empty() { return }
                panel_title(ui, title);
                for k in keys {
                    let on = match &self.cv.tool { Tool::Element(t) => !conn && t == k, Tool::Conn(t) => conn && t == k, _ => false };
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), if conn { Sense::click() } else { Sense::click_and_drag() });
                    let label = if let Some(o) = k.strip_prefix('@') { o } else if conn { kinds::conn_label(k) } else { kinds::label(k) };
                    ui::mark(ui, label, r);
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
                    if on || resp.hovered() { ui.painter().rect_filled(r, 4, if on { p.tint } else { p.hover }); }
                    let i = Rect::from_center_size(pos2(r.left() + 17.0, r.center().y), Vec2::splat(16.0));
                    if conn { ui::mini_conn(ui.painter(), i.expand2(vec2(3.0, 0.0)), k, p.text) } else { ui::mini(ui.painter(), i, own.iter().find(|o| o.0 == *k).map(|o| o.1.as_str()).unwrap_or(k), if ui.visuals().dark_mode { Color32::from_rgb(150, 160, 175) } else { p.text }) }
                    ui.painter().with_clip_rect(r).text(pos2(r.left() + 35.0, r.center().y), Align2::LEFT_CENTER, label, FontId::proportional(12.5), p.text);
                    if !conn { resp.dnd_set_drag_payload(Drop::Tool(k.to_string())); }
                    if resp.clicked() {
                        if !open { self.toast = Some(("Crea o abre un diagrama primero".into(), self.time + 3.0)) }
                        else if on { self.cv.tool = Tool::Select }
                        else { self.cv.tool = if conn { Tool::Conn(k.to_string()) } else { Tool::Element(k.to_string()) } }
                    }
                }
                ui.add_space(5.0);
            };
            section(ui, "Elementos", &els, false);
            section(ui, "Relaciones", &cons, true);
            if f.is_empty() { let c: Vec<&str> = kinds::COMMON_CONNS.iter().copied().filter(|c| !cons.contains(c)).collect(); section(ui, "Comunes", &c, true) }
            section(ui, "Estereotipos propios", &own.iter().map(|o| o.0.as_str()).collect::<Vec<_>>(), false);
        });
    }

    // ---- Explorador ----
    pub fn browser(&mut self, ui: &mut Ui) {
        let mut act = None;
        if ui::caption(ui, "Explorador") { self.cfg.browser = false }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 1.0;
            for (i, t) in ["Proyecto", "Diagrama", "Favoritos"].iter().enumerate() { if tab_button(ui, t, self.browse == i) { self.browse = i } }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                if ui::icon_button(ui, "trash-can", "Eliminar del modelo", false).clicked() { if let Some(i) = self.focus_item { act = Some(Act::DeleteItem(i)) } }
                if ui::icon_button(ui, "shapes", "Nuevo elemento", false).clicked() { act = Some(Act::NewElement(None)) }
                if ui::icon_button(ui, "diagram-project", "Nuevo diagrama", false).clicked() { act = Some(Act::NewDiagram(None)) }
                if ui::icon_button(ui, "folder-plus", "Nuevo paquete", false).clicked() { act = Some(Act::NewPackage(None)) }
            });
        });
        field(ui, &mut self.tree_filter, "Filtrar");
        let kids = self.m.children_index();
        let f = self.tree_filter.trim().to_lowercase();
        let reveal = self.reveal.take();
        // Ramas que hay que abrir para que se vea lo buscado.
        let mut open: Vec<Id> = vec![];
        if let Some(r) = reveal {
            let mut c = r;
            for _ in 0..64 {
                let up = self.m.elements.get(&c).map(|e| e.parent).or(self.m.packages.get(&c).map(|p| p.parent)).or(self.m.diagrams.get(&c).map(|d| d.parent)).unwrap_or(0);
                if up == 0 { break }
                open.push(up);
                c = up;
            }
        }
        egui::ScrollArea::both().id_salt("arbol").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if !f.is_empty() {
                let mut v: Vec<Item> = self.m.packages.values().filter(|x| x.name.to_lowercase().contains(&f)).map(|x| Item::Package(x.id)).collect();
                v.extend(self.m.diagrams.values().filter(|x| x.name.to_lowercase().contains(&f)).map(|x| Item::Diagram(x.id)));
                v.extend(self.m.elements.values().filter(|x| x.name.to_lowercase().contains(&f)).map(|x| Item::Element(x.id)));
                if v.is_empty() { ui.label(egui::RichText::new("Sin resultados").color(pal(ui).soft)); }
                for i in v.into_iter().take(300) { self.row(ui, i, 0, None, false, &mut act); }
            } else if self.browse == 1 {
                match self.current() {
                    Some(d) => { let mut v: Vec<Id> = self.m.diagrams[&d].nodes.iter().map(|n| n.el).collect(); v.sort_by_key(|i| self.m.name_of(*i).to_lowercase()); self.row(ui, Item::Diagram(d), 0, None, false, &mut act); for e in v { self.row(ui, Item::Element(e), 1, None, false, &mut act); } }
                    None => { ui.label(egui::RichText::new("Abre un diagrama para ver lo que contiene.").color(pal(ui).soft)); }
                }
            } else if self.browse == 2 {
                if self.m.favorites.is_empty() { ui.label(egui::RichText::new("Elige algo y pulsa Favorito en la pestaña Diseño.").color(pal(ui).soft)); }
                for i in self.m.favorites.clone() { let it = if self.m.elements.contains_key(&i) { Item::Element(i) } else if self.m.diagrams.contains_key(&i) { Item::Diagram(i) } else { Item::Package(i) }; self.row(ui, it, 0, None, false, &mut act); }
            } else {
                for r in kids.packages.get(&0).cloned().unwrap_or_default() { self.branch(ui, &kids, Item::Package(r), 0, &open, reveal, &mut act) }
            }
        });
        if let Some(a) = act { self.run(&ui.ctx().clone(), a) }
    }
    fn branch(&mut self, ui: &mut Ui, k: &Children, it: Item, depth: usize, open: &[Id], reveal: Option<Id>, act: &mut Option<Act>) {
        let id = match it { Item::Package(i) | Item::Element(i) | Item::Diagram(i) | Item::Connector(i) => i };
        let has = k.packages.contains_key(&id) || k.elements.contains_key(&id) || k.diagrams.contains_key(&id);
        let key = egui::Id::unique(("rama", id));
        let mut on = ui.data_mut(|d| *d.get_persisted_mut_or(key, depth == 0));
        if open.contains(&id) { on = true }
        if self.row(ui, it, depth, has.then_some(on), reveal == Some(id), act) { on = !on }
        ui.data_mut(|d| d.insert_persisted(key, on));
        if on && has {
            for d in k.diagrams.get(&id).into_iter().flatten() { self.branch(ui, k, Item::Diagram(*d), depth + 1, open, reveal, act) }
            for p in k.packages.get(&id).into_iter().flatten() { self.branch(ui, k, Item::Package(*p), depth + 1, open, reveal, act) }
            for e in k.elements.get(&id).into_iter().flatten() { self.branch(ui, k, Item::Element(*e), depth + 1, open, reveal, act) }
        }
    }
    /// Una fila del árbol. Devuelve verdadero si hay que abrir o cerrar la rama.
    fn row(&mut self, ui: &mut Ui, it: Item, depth: usize, open: Option<bool>, show: bool, act: &mut Option<Act>) -> bool {
        let p = pal(ui);
        let id = match it { Item::Package(i) | Item::Element(i) | Item::Diagram(i) | Item::Connector(i) => i };
        let mut toggle = false;
        let x0 = depth as f32 * 15.0;
        if self.tree_rename.as_ref().is_some_and(|t| t.0 == it) {
            ui.horizontal(|ui| {
                ui.add_space(x0 + 34.0);
                let (_, t, first) = self.tree_rename.as_mut().unwrap();
                let r = ui.add(egui::TextEdit::singleline(t).id(egui::Id::unique(("tree-edit", id))).desired_width(170.0));
                if *first { r.request_focus(); r.scroll_to_me(None); *first = false } else if r.lost_focus() {
                    let (_, t, _) = self.tree_rename.take().unwrap();
                    let t = t.trim().to_string();
                    if !ui.input(|i| i.key_pressed(Key::Escape)) && !t.is_empty() && t != self.m.name_of(id) {
                        self.snap();
                        match it { Item::Package(i) => self.m.packages.get_mut(&i).unwrap().name = t, Item::Element(i) => self.m.elements.get_mut(&i).unwrap().name = t, Item::Diagram(i) => self.m.diagrams.get_mut(&i).unwrap().name = t, _ => {} }
                    }
                }
            });
            return false;
        }
        let name = self.m.name_of(id);
        let st = match it { Item::Element(i) => self.m.el(i).map(|e| e.stereotype.clone()).filter(|s| !s.is_empty()).map(|s| format!("«{s}» ")).unwrap_or_default(), _ => String::new() };
        let g = ui.painter().layout_no_wrap(format!("{st}{name}"), if matches!(it, Item::Package(_)) { ui::bold(12.5) } else { FontId::proportional(12.5) }, p.text);
        let (r, resp) = ui.allocate_exact_size(vec2((x0 + 46.0 + g.size().x).max(ui.available_width()), 23.0), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
        let sel = self.focus_item == Some(it);
        if sel || resp.hovered() { ui.painter().rect_filled(r, 3, if sel { p.tint } else { p.hover }); }
        if show { ui.scroll_to_rect(r, None) }
        if let Some(o) = open {
            let c = pos2(r.left() + x0 + 8.0, r.center().y);
            ui::icon(ui.painter(), c, if o { "chevron-down" } else { "chevron-right" }, 8.5, p.soft);
        }
        let i = Rect::from_center_size(pos2(r.left() + x0 + 25.0, r.center().y), Vec2::splat(15.0));
        let line = if ui.visuals().dark_mode { Color32::from_rgb(150, 160, 175) } else { p.text };
        if self.m.is_locked(id) { ui::icon(ui.painter(), pos2(r.left() + x0 + 46.0 + g.size().x, r.center().y), "lock", 9.0, p.soft); }
        match it {
            Item::Package(_) => { ui::icon(ui.painter(), i.center(), if open == Some(true) { "duo-folder-open" } else { "duo-folder" }, 14.0, if ui.visuals().dark_mode { Color32::from_rgb(236, 190, 110) } else { Color32::from_rgb(206, 140, 30) }); }
            Item::Diagram(_) => {
                let b = i.shrink(1.0);
                ui.painter().rect(b, 2, p.card, Stroke::new(1.0, p.accent), egui::StrokeKind::Middle);
                ui.painter().line(vec![b.min + vec2(3.0, 9.5), b.min + vec2(5.5, 4.0), b.min + vec2(9.5, 9.0)], Stroke::new(1.2, p.accent));
            }
            _ => ui::mini(ui.painter(), i, self.m.el(id).map(|e| e.kind.as_str()).unwrap_or("Class"), line),
        }
        ui.painter().galley(pos2(r.left() + x0 + 38.0, r.center().y - g.size().y / 2.0), g, p.text);

        if resp.clicked() {
            if open.is_some() && resp.interact_pointer_pos().is_some_and(|q| q.x < r.left() + x0 + 17.0) { toggle = true } else {
                self.focus_item = Some(it);
                self.sel_conn = None;
                self.sel.clear();
                if let (Item::Element(e), Some(d)) = (it, self.current()) { if self.m.diagrams[&d].nodes.iter().any(|n| n.el == e) { self.sel = vec![e] } }
            }
        }
        if resp.double_clicked() { match it { Item::Diagram(d) => *act = Some(Act::Open(Tab::Diagram(d))), Item::Element(_) => self.goto(it), _ => toggle = true } }
        resp.dnd_set_drag_payload(Drop::Item(it));
        if let Some(d) = resp.dnd_hover_payload::<Drop>() { if matches!(&*d, Drop::Item(x) if *x != it) && !matches!(it, Item::Diagram(_)) { ui.painter().rect_stroke(r, 3, Stroke::new(1.5, p.accent), egui::StrokeKind::Inside); } }
        if let Some(d) = resp.dnd_release_payload::<Drop>() {
            if let (Drop::Item(x), false) = (&*d, matches!(it, Item::Diagram(_))) { if *x != it { self.snap(); if !self.m.move_into(*x, id) { self.toast("Eso no se puede mover ahí") } } }
        }
        resp.context_menu(|ui| {
            ui.set_min_width(190.0);
            self.focus_item = Some(it);
            let mut b = |ui: &mut Ui, t: &str, a: Act| if ui.button(t).clicked() { *act = Some(a) };
            if let Item::Diagram(d) = it { b(ui, "Abrir", Act::Open(Tab::Diagram(d))) } else {
                if matches!(it, Item::Package(_)) { b(ui, "Nuevo paquete", Act::NewPackage(Some(id))) }
                b(ui, "Nuevo diagrama…", Act::NewDiagram(Some(id)));
                b(ui, "Nuevo elemento…", Act::NewElement(Some(id)));
                if matches!(it, Item::Package(_)) { b(ui, "Ver como lista", Act::Open(Tab::List)); b(ui, "Generar código", Act::Open(Tab::Code)); b(ui, "Generar SQL", Act::Open(Tab::Sql)); }
            }
            ui.separator();
            if ui.button("Cambiar nombre").clicked() { self.tree_rename = Some((it, name.clone(), true)) }
            b(ui, "Eliminar del modelo", Act::DeleteItem(it));
        });
        toggle
    }

    // ---- Propiedades ----
    pub fn props(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        if ui::caption(ui, "Propiedades") { self.cfg.props = false }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(1.0, 1.0);
            let feats = matches!(self.focus_item, Some(Item::Element(e)) if self.m.el(e).is_some_and(|e| kinds::has_features(&e.kind) || e.kind == "State"));
            // Si lo elegido no tiene la pestaña abierta, se ve y se marca General.
            let shown = if !matches!(self.focus_item, Some(Item::Element(_))) || (self.prop_tab == 1 && !feats) { 0 } else { self.prop_tab };
            for (i, t) in ["General", "Contenido", "Relaciones", "Etiquetas", "Pruebas", "Reglas", "Escenarios", "Archivos", "Conversación", "Documento"].iter().enumerate() {
                if i == 1 && !feats { continue }
                if i > 0 && !matches!(self.focus_item, Some(Item::Element(_))) { continue }
                let n = match self.focus_item { Some(Item::Element(e)) => self.m.el(e).map(|e| match i { 3 => e.tags.len(), 4 => self.m.tests.iter().filter(|t| t.element == e.id).count(), 5 => e.rules.len(), 6 => e.scenarios.len(), 7 => e.files.len(), 8 => e.talk.len(), _ => 0 }).unwrap_or(0), _ => 0 };
                if tab_button(ui, &if n > 0 { format!("{t} {n}") } else { t.to_string() }, shown == i) { self.prop_tab = i }
            }
        });
        ui.separator();
        if self.focus_locked() { ui.horizontal(|ui| { ui::icon(ui.painter(), ui.cursor().left_center() + vec2(8.0, 0.0), "lock", 12.0, p.accent); ui.add_space(20.0); ui.label("Bloqueado"); if ui.small_button("Desbloquear").clicked() { self.run(&ui.ctx().clone(), Act::Lock) } }); }
        egui::ScrollArea::vertical().id_salt(("props", self.prop_tab)).auto_shrink([false, false]).show(ui, |ui| { ui.set_max_width(ui.available_width() - 14.0); match self.focus_item {
            Some(Item::Element(id)) if self.m.elements.contains_key(&id) => self.props_element(ui, id),
            Some(Item::Connector(id)) if self.m.connectors.contains_key(&id) => self.props_conn(ui, id),
            Some(Item::Diagram(id)) if self.m.diagrams.contains_key(&id) => {
                let mut d = self.m.diagrams[&id].clone();
                grid(ui, "pd", |ui| {
                    row(ui, "Nombre", |ui| { field(ui, &mut d.name, ""); });
                    row(ui, "Tipo", |ui| { ui.label(kinds::diagram(&d.kind).label); });
                    row(ui, "Elementos", |ui| { ui.label(d.nodes.len().to_string()); });
                });
                panel_title(ui, "Notas");
                ui.add(egui::TextEdit::multiline(&mut d.notes).desired_rows(4).desired_width(f32::INFINITY));
                let o = &self.m.diagrams[&id];
                ui.checkbox(&mut d.hand, "Trazo a mano");
                if d.name != o.name || d.notes != o.notes || d.hand != o.hand { self.snap_key(&format!("d{id}")); self.m.diagrams.insert(id, d); }
            }
            Some(Item::Package(id)) if self.m.packages.contains_key(&id) => {
                let mut d = self.m.packages[&id].clone();
                grid(ui, "pp", |ui| {
                    row(ui, "Nombre", |ui| { field(ui, &mut d.name, ""); });
                    row(ui, "Contiene", |ui| { ui.label(format!("{} elementos", self.m.elements.values().filter(|e| e.parent == id).count())); });
                });
                if d.parent == 0 {
                    let (mut n, mut a) = (self.m.name.clone(), self.m.author.clone());
                    grid(ui, "pr", |ui| { row(ui, "Proyecto", |ui| { field(ui, &mut n, ""); }); row(ui, "Autor", |ui| { field(ui, &mut a, "Se pone en lo nuevo"); }); });
                    if n != self.m.name || a != self.m.author { self.snap_key("proy"); self.m.name = n; self.m.author = a }
                }
                panel_title(ui, "Notas");
                ui.add(egui::TextEdit::multiline(&mut d.notes).desired_rows(4).desired_width(f32::INFINITY));
                if d != self.m.packages[&id] { self.snap_key(&format!("p{id}")); self.m.packages.insert(id, d); }
            }
            _ => { ui.label(egui::RichText::new("Elige algo en el diagrama o en el explorador para ver sus propiedades.").color(p.soft)); }
        }});
    }

    fn props_element(&mut self, ui: &mut Ui, id: Id) {
        let p = pal(ui);
        let old = self.m.elements[&id].clone();
        let mut e = old.clone();
        let feats = kinds::has_features(&e.kind) || e.kind == "State";
        let tab = if self.prop_tab == 1 && !feats { 0 } else { self.prop_tab };
        match tab {
            0 => {
                grid(ui, "pe", |ui| {
                    row(ui, "Nombre", |ui| { field(ui, &mut e.name, ""); });
                    row(ui, "Tipo", |ui| {
                        egui::ComboBox::from_id_salt("tipo").width(ui.available_width()).height(380.0).selected_text(kinds::label(&e.kind)).show_ui(ui, |ui| for k in kinds::KINDS { ui.selectable_value(&mut e.kind, k.key.to_string(), k.label); });
                    });
                    row(ui, "Estereotipo", |ui| { field(ui, &mut e.stereotype, kinds::kind(&old.kind).stereo); });
                    row(ui, "Estado", |ui| { let w = ui.available_width(); combo(ui, "est", &mut e.status, kinds::STATUSES, w); });
                    row(ui, "Prioridad", |ui| { let w = ui.available_width(); combo(ui, "pri", &mut e.priority, kinds::LEVELS, w); });
                    row(ui, "Dificultad", |ui| { let w = ui.available_width(); combo(ui, "dif", &mut e.difficulty, kinds::LEVELS, w); });
                    row(ui, "Autor", |ui| { field(ui, &mut e.author, ""); });
                    row(ui, "Versión", |ui| { field(ui, &mut e.version, ""); });
                    row(ui, "Fase", |ui| { field(ui, &mut e.phase, ""); });
                    row(ui, "Alias", |ui| { field(ui, &mut e.alias, "Otro nombre"); });
                    row(ui, "Palabras", |ui| { field(ui, &mut e.keywords, "Palabras clave"); });
                    if crate::codegen::is_code(&e) { row(ui, "Lenguaje", |ui| { let w = ui.available_width(); let l: Vec<&str> = crate::codegen::LANGS.iter().map(|l| l.0).collect(); combo(ui, "len", &mut e.language, &l, w); }); }
                });
                ui.checkbox(&mut e.is_abstract, "Abstracto");
                panel_title(ui, "Notas");
                ui.add(egui::TextEdit::multiline(&mut e.notes).desired_rows(4).desired_width(f32::INFINITY));
            }
            1 => self.features(ui, &mut e),
            2 => {
                let rel = crate::report::relations(&self.m, id);
                if rel.is_empty() { ui.label(egui::RichText::new("Sin relaciones todavía.").color(p.soft)); }
                for (k, n, o) in rel { ui.horizontal(|ui| { ui.label(egui::RichText::new(k).color(p.soft)); if ui.link(n).clicked() { self.goto(Item::Element(o)) } }); }
                panel_title(ui, "Aparece en");
                let v: Vec<(Id, String)> = self.m.diagrams.values().filter(|d| d.nodes.iter().any(|n| n.el == id)).map(|d| (d.id, d.name.clone())).collect();
                if v.is_empty() { ui.label(egui::RichText::new("Ningún diagrama").color(p.soft)); }
                for (d, n) in v { if ui.link(n).clicked() { self.open(Tab::Diagram(d)); self.select_one(id) } }
            }
            3 => {
                let mut gone = None;
                for (i, t) in e.tags.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        let w = (ui.available_width() - 40.0) / 2.0;
                        ui.add(egui::TextEdit::singleline(&mut t.0).hint_text("Etiqueta").desired_width(w - 8.0));
                        ui.add(egui::TextEdit::singleline(&mut t.1).hint_text("Valor").desired_width(w - 8.0));
                        if ui::icon_button(ui, "xmark", "Quitar", false).clicked() { gone = Some(i) }
                    });
                }
                if let Some(i) = gone { e.tags.remove(i); }
                if ui.button("Agregar etiqueta").clicked() { e.tags.push(Default::default()) }
            }
            4 => crate::views::tests_of(self, ui, id),
            t => self.more_props(ui, &mut e, t),
        }
        if e != old && self.m.elements.contains_key(&id) {
            self.snap_key(&format!("e{id}"));
            let grew = e.attrs.len() != old.attrs.len() || e.ops.len() != old.ops.len();
            self.m.elements.insert(id, e.clone());
            if grew {
                // El recuadro crece solo; nunca se encoge si la persona lo hizo más grande.
                let sc = crate::scene::Scene::new(ui.ctx());
                for d in self.m.diagrams.values_mut() { for n in d.nodes.iter_mut().filter(|n| n.el == id) { let s = crate::shapes::natural_size(&sc, &e, n); if kinds::has_features(&e.kind) { n.w = n.w.max(s.x); n.h = n.h.max(s.y) } } }
            }
        }
    }

    fn features(&mut self, ui: &mut Ui, e: &mut Element) {
        let p = pal(ui);
        let table = kinds::is_table(&e.kind);
        let en = e.kind == "Enumeration";
        let (mut del, mut up) = (None, None);
        if e.kind != "State" {
            panel_title(ui, if table { "Columnas" } else if en { "Valores" } else { "Atributos" });
            for (i, a) in e.attrs.iter_mut().enumerate() {
                ui.push_id(("a", i), |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        if !table && !en { vis_button(ui, &mut a.vis) }
                        if table && ui.add(egui::Button::new("PK").selected(a.pk).min_size(vec2(28.0, 22.0))).on_hover_text("Clave primaria").clicked() { a.pk = !a.pk; a.not_null |= a.pk }
                        let w = ui.available_width() - 56.0;
                        ui.add(egui::TextEdit::singleline(&mut a.name).hint_text("nombre").desired_width(if en { w - 8.0 } else { w * 0.52 - 8.0 }));
                        if !en { ui.add(egui::TextEdit::singleline(&mut a.ty).hint_text("tipo").desired_width(w * 0.48 - 8.0)); }
                        if ui::icon_button(ui, "arrow-up", "Subir", false).clicked() { up = Some(i) }
                        if ui::icon_button(ui, "xmark", "Quitar", false).clicked() { del = Some(i) }
                    });
                    if !en {
                        ui.horizontal(|ui| {
                            ui.add_space(26.0);
                            if table { ui.checkbox(&mut a.not_null, "Obligatoria"); ui.checkbox(&mut a.unique, "Única"); } else { ui.checkbox(&mut a.is_static, "Estático"); }
                            ui.add(egui::TextEdit::singleline(&mut a.default).hint_text("valor inicial").desired_width(ui.available_width() - 10.0));
                        });
                    }
                });
            }
            if let Some(i) = del { e.attrs.remove(i); }
            if let Some(i) = up.filter(|i| *i > 0) { e.attrs.swap(i, i - 1) }
            if ui.button(if table { "Agregar columna" } else if en { "Agregar valor" } else { "Agregar atributo" }).clicked() {
                let n = format!("{}{}", if table { "columna" } else if en { "Valor" } else { "atributo" }, e.attrs.len() + 1);
                e.attrs.push(Attribute { name: n, ty: if table { "VARCHAR(100)".into() } else if en { String::new() } else { "String".into() }, vis: if en || table { Vis::Public } else { Vis::Private }, ..Default::default() })
            }
        }
        if table || en { return }
        ui.add_space(6.0);
        let state = e.kind == "State";
        panel_title(ui, if state { "Acciones del estado" } else { "Operaciones" });
        let (mut del, mut up) = (None, None);
        for (i, o) in e.ops.iter_mut().enumerate() {
            ui.push_id(("o", i), |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    if !state { vis_button(ui, &mut o.vis) }
                    let w = ui.available_width() - 56.0;
                    ui.add(egui::TextEdit::singleline(&mut o.name).hint_text(if state { "entry / acción" } else { "nombre" }).desired_width(if state { w - 8.0 } else { w * 0.56 - 8.0 }));
                    if !state { ui.add(egui::TextEdit::singleline(&mut o.ret).hint_text("devuelve").desired_width(w * 0.44 - 8.0)); }
                    if ui::icon_button(ui, "arrow-up", "Subir", false).clicked() { up = Some(i) }
                    if ui::icon_button(ui, "xmark", "Quitar", false).clicked() { del = Some(i) }
                });
                if !state {
                    ui.horizontal(|ui| {
                        ui.add_space(26.0);
                        // El texto se guarda aparte mientras se escribe, para no perder comas ni espacios a medias.
                        let k = ui.scope_id().with(("par", e.id));
                        let mut t = ui.data(|d| d.get_temp::<String>(k)).unwrap_or_else(|| o.params_text());
                        let r = ui.add(egui::TextEdit::singleline(&mut t).hint_text("parámetros: a: Tipo, b: Tipo").desired_width(ui.available_width() - 10.0));
                        if r.changed() { o.params = Operation::parse_params(&t); }
                        if r.has_focus() { ui.data_mut(|d| d.insert_temp(k, t)); } else { ui.data_mut(|d| d.remove::<String>(k)) }
                    });
                    ui.horizontal(|ui| { ui.add_space(26.0); ui.checkbox(&mut o.is_static, "Estática"); ui.checkbox(&mut o.is_abstract, "Abstracta"); });
                }
            });
        }
        if let Some(i) = del { e.ops.remove(i); }
        if let Some(i) = up.filter(|i| *i > 0) { e.ops.swap(i, i - 1) }
        if ui.button(if state { "Agregar acción" } else { "Agregar operación" }).clicked() { let n = if state { "entry / ".into() } else { format!("operacion{}", e.ops.len() + 1) }; e.ops.push(Operation { name: n, ..Default::default() }) }
        let _ = p;
    }

    fn props_conn(&mut self, ui: &mut Ui, id: Id) {
        let mut c = self.m.connectors[&id].clone();
        let mut act = None;
        grid(ui, "pc", |ui| {
            row(ui, "Tipo", |ui| { egui::ComboBox::from_id_salt("ctipo").width(ui.available_width()).height(380.0).selected_text(kinds::conn_label(&c.kind)).show_ui(ui, |ui| for k in kinds::CONNS { ui.selectable_value(&mut c.kind, k.key.to_string(), k.label); }); });
            row(ui, "Nombre", |ui| { field(ui, &mut c.name, ""); });
            row(ui, "Estereotipo", |ui| { field(ui, &mut c.stereotype, ""); });
            if matches!(c.kind.as_str(), "Flow" | "ObjectFlow" | "Transition" | "SequenceFlow" | "Message" | "AsyncMessage") { row(ui, "Condición", |ui| { field(ui, &mut c.guard, "monto > 100"); }).on_hover_text("Se muestra entre corchetes. En la simulación decide el camino, por ejemplo: monto > 100, o la palabra sino"); row(ui, "Al pasar", |ui| { field(ui, &mut c.effect, "monto = monto - 1"); }); }
        });
        if !kinds::is_message(&c.kind) {
            let (a, b) = (self.m.name_of(c.src), self.m.name_of(c.dst));
            for (t, m, r) in [(a, &mut c.src_mult, &mut c.src_role), (b, &mut c.dst_mult, &mut c.dst_role)] {
                panel_title(ui, &format!("Extremo en {t}"));
                grid(ui, &t, |ui| {
                    row(ui, "Cantidad", |ui| { ui.horizontal(|ui| { ui.add(egui::TextEdit::singleline(m).desired_width(60.0)); for v in ["1", "0..1", "0..*", "1..*"] { if ui.small_button(v).clicked() { *m = v.into() } } }); });
                    row(ui, "Rol", |ui| { field(ui, r, ""); });
                });
            }
        }
        panel_title(ui, "Notas");
        ui.add(egui::TextEdit::multiline(&mut c.notes).desired_rows(3).desired_width(f32::INFINITY));
        if ui.button("Invertir dirección").clicked() { act = Some(Act::Reverse) }
        if c != self.m.connectors[&id] { self.snap_key(&format!("c{id}")); self.m.connectors.insert(id, c); }
        if let Some(a) = act { self.sel_conn = Some(id); self.run(&ui.ctx().clone(), a) }
    }

    // ---- Salida ----
    pub fn output(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        if ui::caption(ui, "Salida") { self.cfg.output = false }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 1.0;
            for (i, t) in ["Notas", "Revisión", "Simulación", "Registro", "Programa"].iter().enumerate() {
                let t = if i == 1 && !self.issues.is_empty() { format!("{t} ({})", self.issues.len()) } else { t.to_string() };
                if tab_button(ui, &t, self.out_tab == i) { self.out_tab = i }
            }
        });
        let ctx = ui.ctx().clone();
        egui::ScrollArea::vertical().id_salt(("salida", self.out_tab)).auto_shrink([false, false]).stick_to_bottom(self.out_tab >= 2).show(ui, |ui| match self.out_tab {
            0 => {
                let (id, mut t) = match self.focus_item {
                    Some(Item::Element(i)) => (i, self.m.el(i).map(|e| e.notes.clone())), Some(Item::Package(i)) => (i, self.m.packages.get(&i).map(|e| e.notes.clone())),
                    Some(Item::Diagram(i)) => (i, self.m.diagrams.get(&i).map(|e| e.notes.clone())), Some(Item::Connector(i)) => (i, self.m.connectors.get(&i).map(|e| e.notes.clone())), None => (0, None),
                };
                let Some(n) = &mut t else { ui.label(egui::RichText::new("Elige un elemento para escribir sus notas.").color(p.soft)); return };
                let h = ui.available_height().max(60.0);
                let r = ui.add_sized([ui.available_width(), h - 4.0], egui::TextEdit::multiline(n).id(egui::Id::unique(("nota", id))).hint_text("Escribe aquí las notas de lo que está elegido"));
                if r.changed() {
                    self.snap_key(&format!("n{id}"));
                    let n = n.clone();
                    match self.focus_item { Some(Item::Element(i)) => self.m.elements.get_mut(&i).unwrap().notes = n, Some(Item::Package(i)) => self.m.packages.get_mut(&i).unwrap().notes = n, Some(Item::Diagram(i)) => self.m.diagrams.get_mut(&i).unwrap().notes = n, Some(Item::Connector(i)) => self.m.connectors.get_mut(&i).unwrap().notes = n, None => {} }
                }
            }
            1 => {
                if ui.button("Revisar de nuevo").clicked() { self.run(&ctx, Act::Validate) }
                if self.issues.is_empty() { ui.label("No se encontraron problemas."); }
                let mut go = None;
                for (l, t, i) in &self.issues {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 4.5, SEV[match l { Level::Error => 0, Level::Warn => 1, Level::Info => 2 }]);
                        if ui.add(egui::Label::new(t).sense(Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { go = Some(*i) }
                    });
                }
                if let Some(i) = go { self.goto(i) }
            }
            2 => {
                if self.sim.log.is_empty() { ui.label(egui::RichText::new("Abre un diagrama de estados, actividades, secuencia o BPMN y pulsa Iniciar en la pestaña Simular.").color(p.soft)); return }
                for l in &self.sim.log { ui.label(l); }
                if self.sim.running && !self.sim.setup.trim().is_empty() {
                    let names: Vec<String> = self.sim.setup.split([';', '\n']).filter_map(|s| s.split_once('=')).map(|s| s.0.trim().trim_start_matches("let ").trim_start_matches("var ").to_string()).filter(|s| !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || c == '_')).collect();
                    let t: Vec<String> = names.iter().map(|n| format!("{n} = {}", self.sim.value(n))).collect();
                    if !t.is_empty() { ui.label(egui::RichText::new(t.join("   ")).monospace().color(p.accent)); }
                }
                if self.sim.running {
                    let c = self.sim.choices(&self.m);
                    if !c.is_empty() { ui.label(ui::strong("Elige un camino:")); ui.horizontal_wrapped(|ui| for (id, t) in c { if ui.button(t).clicked() { self.sim.choose(&self.m, id) } }); }
                    else if !self.sim.auto && ui.button("Siguiente paso (F6)").clicked() { self.run(&ctx, Act::SimStep) }
                } else if !self.sim.visited.is_empty() { ui.label(format!("Cobertura: {:.0} % de los elementos conectados", self.sim.coverage(&self.m) * 100.0)); }
            }
            3 => for l in &self.log { ui.label(l); },
            _ => { if self.job_out.is_empty() { ui.label(egui::RichText::new("Aquí verás lo que respondan los programas de la pestaña Ejecutar.").color(p.soft)); } for l in &self.job_out { ui.label(egui::RichText::new(l).monospace()); } }
        });
    }
}
fn vis_button(ui: &mut Ui, v: &mut Vis) {
    let r = ui.add(egui::Button::new(egui::RichText::new(v.sign()).font(FontId::monospace(13.0))).min_size(vec2(23.0, 22.0))).on_hover_text(v.label());
    if r.clicked() { let i = Vis::ALL.iter().position(|x| x == v).unwrap_or(0); *v = Vis::ALL[(i + 1) % 4] }
}
fn grid(ui: &mut Ui, id: &str, f: impl FnOnce(&mut Ui)) {
    ui.push_id(id, |ui| f(ui));
}
fn tab_button(ui: &mut Ui, t: &str, on: bool) -> bool {
    let p = pal(ui);
    ui.spacing_mut().button_padding.x = 7.0;
    ui.add(egui::Button::new(egui::RichText::new(t).size(12.0).color(if on { p.accent } else { p.text })).fill(if on { p.tint } else { Color32::TRANSPARENT }).stroke(Stroke::NONE)).clicked()
}
fn row(ui: &mut Ui, t: &str, f: impl FnOnce(&mut Ui)) -> egui::Response {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(82.0, 24.0), Sense::hover());
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, t, FontId::proportional(12.5), pal(ui).soft);
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), f);
    }).response
}
