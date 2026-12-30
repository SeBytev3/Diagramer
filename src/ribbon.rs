//! Barra superior, cinta de opciones y buscador de órdenes.
use crate::app::{Act, App, Dialog, Tab};
use crate::kinds;
use crate::layout::Style as Arrange;
use crate::model::Route;
use crate::ui::{self, bold, pal, ribbon_button, small_button};
use egui::{pos2, vec2, Align2, Color32, FontId, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

pub const RIBBON: &[&str] = &["Inicio", "Diseño", "Disposición", "Desarrollar", "Publicar", "Simular", "Especializar", "Construir", "Ejecutar", "Configurar"];
/// Un botón de la cinta: los grandes van solos y los pequeños se apilan de tres en tres.
pub struct B { pub icon: &'static str, pub label: &'static str, pub tip: &'static str, pub on: bool, pub en: bool, pub act: Act, pub big: bool }
fn big(icon: &'static str, label: &'static str, tip: &'static str, act: Act) -> B { B { icon, label, tip, on: false, en: true, act, big: true } }
fn low(icon: &'static str, label: &'static str, tip: &'static str, act: Act) -> B { B { icon, label, tip, on: false, en: true, act, big: false } }
impl B {
    fn on(mut self, x: bool) -> B { self.on = x; self }
    fn en(mut self, x: bool) -> B { self.en = x; self }
}

impl App {
    /// Botones para elegir el color y el modo. El primero muestra el modo que está activo.
    fn styles(&self) -> Vec<B> {
        let mut v = vec![if self.cfg.dark { big("moon", "Modo oscuro", "El modo oscuro está activo; haz clic para pasar al claro", Act::Theme) } else { big("sun", "Modo claro", "El modo claro está activo; haz clic para pasar al oscuro", Act::Theme) }];
        v.extend(ui::STYLES.iter().enumerate().map(|(i, s)| low(s.1, s.0, s.2, Act::Style(i)).on(self.cfg.style == i)));
        v
    }
    /// Botones para elegir cómo se reparte la parte de arriba de la ventana.
    fn layouts(&self) -> Vec<B> { ui::LAYOUTS.iter().enumerate().map(|(i, s)| low(s.1, s.0, s.2, Act::Arrangement(i)).on(self.layout() == i)).collect() }
    pub fn groups(&self, tab: usize) -> Vec<(&'static str, Vec<B>)> {
        let dia = self.current().is_some();
        let some = !self.sel.is_empty();
        let c = &self.cfg;
        let run = self.sim.running;
        let o = |t: Tab| Act::Open(t);
        match tab {
            0 => vec![
                ("Proyecto", vec![big("file-plus", "Nuevo", "Crear un proyecto (Ctrl+N)", Act::New), big("folder-open", "Abrir", "Abrir un proyecto (Ctrl+O)", Act::OpenFile), big("floppy-disk", "Guardar", "Guardar (Ctrl+S)", Act::Save), low("floppy-disk-pen", "Guardar como", "Guardar con otro nombre (Ctrl+Mayús+S)", Act::SaveAs), low("house", "Página inicial", "Proyectos recientes y plantillas", o(Tab::Start)), low("spider", "Proyecto de ejemplo", "Abre un proyecto ya hecho para explorar", Act::Sample)]),
                ("Edición", vec![big("paste", "Pegar", "Ctrl+V", Act::Paste).en(self.has_clip() && dia), low("scissors", "Cortar", "Ctrl+X", Act::Cut).en(some), low("copy", "Copiar", "Ctrl+C", Act::Copy).en(some), low("shapes", "Duplicar", "Ctrl+D", Act::Duplicate).en(some)]),
                ("Explorar", vec![big("magnifying-glass", "Buscar", "Busca en el modelo y entre las órdenes (Ctrl+F)", Act::Find), low("folder-tree", "Explorador", "Muestra u oculta el árbol del proyecto", Act::TogglePanel(1)).on(c.browser), low("sliders", "Propiedades", "Muestra u oculta las propiedades", Act::TogglePanel(2)).on(c.props), low("toolbox", "Herramientas", "Muestra u oculta las figuras", Act::TogglePanel(0)).on(c.toolbox), low("rectangle-terminal", "Salida", "Notas, revisión, simulación y registro", Act::TogglePanel(3)).on(c.output), low("star", "Favoritos", "Lo que marcaste con una estrella", Act::BrowseTab(2)), low("magnifying-glass-chart", "Buscar con SQL", "Preguntas detalladas sobre el modelo", o(Tab::Query))]),
                ("Colaborar", vec![big("comments", "Conversación", "Comentarios y revisiones de los elementos", o(Tab::Reviews)), low("share-nodes", "Compartir", "Trabajo en equipo e historial de versiones", o(Tab::Team)), low("calendar-days", "Calendario", "Tareas por fecha", o(Tab::Calendar)), low("robot", "Asistente de IA", "Conecta un asistente por MCP", o(Tab::Ai))]),
                ("Estilo", self.styles()),
                ("Distribución", self.layouts()),
                ("Ayuda", vec![low("keyboard", "Atajos", "F1", Act::Keys), low("circle-question", "Acerca de", "", Act::About)]),
            ],
            1 => vec![
                ("Crear", vec![big("folder-plus", "Paquete", "Nuevo paquete", Act::NewPackage(None)), big("diagram-project", "Diagrama", "Nuevo diagrama de cualquiera de los tipos", Act::NewDiagram(None)), big("shapes", "Elemento", "Nuevo elemento sin dibujarlo", Act::NewElement(None)), low("terminal", "Desde texto", "Escribe el diagrama con palabras y flechas", o(Tab::Text)), low("puzzle-piece", "Patrones", "Patrones de diseño y marcos de trabajo", o(Tab::Patterns)), low("wand-magic-sparkles", "Transformar", "Convierte elementos en código, tablas, pruebas y más", o(Tab::Transform))]),
                ("Elemento", vec![big("sliders", "Propiedades", "Datos generales de lo elegido", Act::ShowProps(0)), low("list-ul", "Atributos", "Atributos y operaciones (F9)", Act::ShowProps(1)), low("link", "Relaciones", "Con qué se conecta", Act::ShowProps(2)), low("tags", "Etiquetas", "Valores etiquetados", Act::ShowProps(3)), low("file-contract", "Reglas", "Restricciones y condiciones", Act::ShowProps(5)), low("list-check", "Escenarios", "Pasos de un caso de uso", Act::ShowProps(6)), low("paperclip", "Archivos", "Archivos relacionados", Act::ShowProps(7)), low("file-lines", "Documento", "Texto largo del elemento", Act::ShowProps(9)), low("lock", "Bloquear", "Evita cambios en lo elegido", Act::Lock).on(self.focus_locked()), low("star", "Favorito", "Marca lo elegido", Act::Favorite).on(self.focus_fav())]),
                ("Análisis", vec![big("route", "Trazabilidad", "De dónde viene y qué depende de cada elemento", o(Tab::Trace)), big("table-cells", "Matriz de relaciones", "Cruza dos tipos de elementos", o(Tab::Matrix)), low("table-list", "Lista", "Todos los elementos de un paquete en una tabla", o(Tab::List)), low("code-compare", "Brechas", "Compara la situación actual con la deseada", o(Tab::Gaps)), low("circle-check", "Revisar modelo", "Busca errores (F7)", Act::Validate), low("book-open", "Glosario", "Palabras del proyecto", o(Tab::Glossary)), low("scale-balanced", "Decisiones", "Tablas de decisión", o(Tab::Decide)), low("calculator", "Ecuaciones", "Resuelve relaciones entre valores", o(Tab::Math))]),
            ],
            2 => vec![
                ("Alinear", vec![low("objects-align-left", "Izquierda", "Alinea a la izquierda del primero", Act::Align(0)).en(some), low("objects-align-center-horizontal", "Centro", "", Act::Align(1)).en(some), low("objects-align-right", "Derecha", "", Act::Align(2)).en(some), low("objects-align-top", "Arriba", "", Act::Align(3)).en(some), low("objects-align-bottom", "Abajo", "", Act::Align(5)).en(some), low("objects-column", "Igualar tamaño", "", Act::SameSize).en(some), low("distribute-spacing-horizontal", "Repartir a lo ancho", "", Act::Distribute(true)).en(some), low("distribute-spacing-vertical", "Repartir a lo alto", "", Act::Distribute(false)).en(some), low("compress", "Ajustar al contenido", "", Act::FitSize).en(some)]),
                ("Orden automático", vec![big("sitemap", "En capas", "", Act::Layout(Arrange::Layers)).en(dia), low("arrow-progress", "De lado", "Capas de izquierda a derecha", Act::Layout(Arrange::LayersH)).en(dia), low("circle-nodes", "Círculo", "", Act::Layout(Arrange::Circle)).en(dia), low("grid-2", "Cuadrícula", "", Act::Layout(Arrange::Grid)).en(dia)]),
                ("Líneas y color", vec![]),
                ("Aspecto", vec![low("arrow-up", "Traer al frente", "", Act::Order(true)).en(some), low("arrow-down", "Enviar al fondo", "", Act::Order(false)).en(some), low("pen-ruler", "Trazo a mano", "Dibuja el diagrama como un boceto", Act::Hand).en(dia).on(self.current().is_some_and(|d| self.m.diagrams[&d].hand)), low("eye", "Mostrar ocultas", "Vuelve a mostrar las relaciones escondidas", Act::ShowConns).en(dia), low("diagram-nested", "Agregar relacionados", "Trae lo que se conecta con lo elegido", Act::InsertRelated).en(some), low("lock", "Bloquear", "Evita cambios en lo elegido", Act::Lock).on(self.focus_locked())]),
                ("Vista", vec![big("expand", "Ver todo", "Ctrl+0", Act::Fit).en(dia), low("border-all", "Puntos guía", "", Act::TogglePanel(4)).on(c.grid), low("magnet", "Ajustar a la guía", "", Act::TogglePanel(5)).on(c.snap), low("map", "Mapa pequeño", "", Act::TogglePanel(6)).on(c.minimap)]),
            ],
            3 => vec![
                ("Código fuente", vec![big("file-code", "Generar código", "Java, C#, C++, Python, TypeScript y más (F11)", o(Tab::Code)), big("file-import", "Importar código", "Crea clases a partir de archivos de código", Act::ImportCode), low("brackets-curly", "Plantillas de código", "Decide cómo se escribe el código", o(Tab::Templates)), low("diagram-project", "Estados a código", "Tabla de cambios y código de una máquina de estados", o(Tab::States)), low("wand-magic-sparkles", "Transformar", "Convierte elementos en otro modelo", o(Tab::Transform))]),
                ("Datos", vec![big("database", "Generar SQL", "PostgreSQL, MySQL, SQL Server, SQLite y Oracle", o(Tab::Sql)), low("file-arrow-up", "Importar SQL", "Crea tablas a partir de un archivo SQL", Act::ImportSql), low("table-tree", "Clases a tablas", "", Act::ToTables), low("plug", "Conectar una base", "Lee, compara y consulta una base real", o(Tab::DbLink))]),
                ("Esquemas y servicios", vec![big("file-xml", "Esquemas", "XSD, JSON, WSDL, PlantUML y Mermaid", o(Tab::Schemas)), low("file-import", "Importar XSD", "Crea clases desde un esquema XML", Act::ImportXsd), low("terminal", "Diagrama desde texto", "Escribe el diagrama con palabras y flechas", o(Tab::Text))]),
            ],
            4 => vec![
                ("Documentos", vec![big("file-pdf", "Crear documento", "PDF, Word o página web con todo el modelo", Act::Report), big("print", "Imprimir", "Prepara el diagrama abierto para imprimir", Act::Print).en(dia), low("file-lines", "Documento del elemento", "Texto largo de lo elegido", Act::ShowProps(9)), low("book-open", "Glosario", "", o(Tab::Glossary))]),
                ("Imagen del diagrama", vec![big("image", "Guardar imagen", "PNG", Act::ExportPng).en(dia), low("bezier-curve", "Guardar SVG", "Se amplía sin perder calidad", Act::ExportSvg).en(dia), low("copy", "Copiar imagen", "", Act::CopyImage).en(dia)]),
                ("Intercambio", vec![big("file-export", "Exportar XMI", "Estándar que leen otras herramientas UML", Act::ExportXmi), big("file-import", "Importar XMI", "Trae modelos de otras herramientas UML", Act::ImportXmi), low("file-csv", "Exportar lista", "Hoja de cálculo CSV", Act::ExportCsv), low("file-spreadsheet", "Importar lista", "Hoja de cálculo CSV", Act::ImportCsv), low("file-xml", "Esquemas y texto", "XSD, JSON, WSDL, PlantUML y Mermaid", o(Tab::Schemas))]),
            ],
            5 => vec![
                ("Ejecutar el modelo", vec![big("play", "Iniciar", "F5", Act::SimStart).on(run).en(dia), low("forward-step", "Paso", "F6", Act::SimStep).en(dia), low(if self.sim.auto && run { "pause" } else { "forward-fast" }, "Automático", "Avanza sola y elige los caminos", Act::SimAuto).on(self.sim.auto && run).en(dia), low("stop", "Detener", "", Act::SimStop).en(run), low("flag", "Punto de pausa", "La simulación automática se detiene en lo elegido", Act::Break).en(some).on(self.sel.first().is_some_and(|s| self.sim.stops.contains(s))), low("rectangle-terminal", "Ver el avance", "", Act::ShowOut(2))]),
                ("Velocidad", vec![]),
                ("Análisis de procesos", vec![big("stopwatch", "Tiempos y costos", "Repite el proceso cientos de veces con duraciones y personas", o(Tab::Process)), big("scale-balanced", "Tablas de decisión", "Reglas de negocio que se pueden probar", o(Tab::Decide)), big("function", "Ecuaciones", "Resuelve modelos paramétricos y dibuja la gráfica", o(Tab::Math))]),
            ],
            6 => vec![
                ("Automatizar", vec![big("scroll", "Guiones", "Programa cambios en JavaScript", o(Tab::Scripts)), big("brackets-curly", "Plantillas de código", "", o(Tab::Templates)), big("hammer", "Programas", "Ejecuta herramientas externas", o(Tab::Commands))]),
                ("Extensiones", vec![big("robot", "Asistente de IA (MCP)", "Un asistente puede leer y cambiar tus modelos", o(Tab::Ai)), big("palette", "Estereotipos propios", "Agrega tus figuras a las herramientas", o(Tab::Stereos)), big("puzzle-piece", "Patrones y marcos", "Patrones de diseño y estructuras de proyecto", o(Tab::Patterns)), low("magnifying-glass-chart", "Búsquedas propias", "", o(Tab::Query)), low("hashtag", "Numeración", "Números automáticos por tipo", o(Tab::Setup))]),
            ],
            7 => vec![
                ("Trabajo", vec![big("square-kanban", "Tablero", "Tareas, defectos y riesgos", o(Tab::Board)), big("chart-gantt", "Cronograma", "", o(Tab::Gantt)), low("calendar-days", "Calendario", "", o(Tab::Calendar)), low("users", "Personas", "Quién participa y cuánto trabajo tiene", o(Tab::People)), low("plus", "Nueva tarea", "", Act::NewTask)]),
                ("Calidad", vec![big("flask", "Pruebas", "Todas las pruebas del modelo", o(Tab::Tests)), low("circle-check", "Revisar modelo", "F7", Act::Validate), low("comments", "Revisiones", "Comentarios pendientes", o(Tab::Reviews)), low("route", "Trazabilidad", "", o(Tab::Trace))]),
                ("Control de cambios", vec![big("clock-rotate-left", "Líneas base", "Guarda y compara versiones del modelo", o(Tab::Baselines)), low("file-shield", "Auditoría", "Quién cambió qué y cuándo", o(Tab::Audit)), low("code-branch", "Historial con Git", "", o(Tab::Team)), low("chart-column", "Indicadores", "", o(Tab::Stats))]),
            ],
            8 => vec![
                ("Programa", vec![big("hammer", "Compilar", "Ejecuta la orden «Compilar» de este proyecto", Act::RunCommand("Compilar")), big("play", "Ejecutar", "Ejecuta la orden «Ejecutar» de este proyecto", Act::RunCommand("Ejecutar")), low("flask", "Probar", "Ejecuta la orden «Probar» de este proyecto", Act::RunCommand("Probar")), low("stop", "Detener", "", Act::StopJob).en(self.job.as_ref().is_some_and(|j| j.can_stop())), low("terminal", "Configurar programas", "", o(Tab::Commands))]),
                ("Código", vec![big("file-code", "Código", "F11", o(Tab::Code)), low("file-import", "Traer código", "Actualiza el modelo con el código", Act::ImportCode), low("diagram-project", "Estados a código", "", o(Tab::States))]),
                ("Datos", vec![big("database", "Base de datos", "Consulta y compara una base real", o(Tab::DbLink)), low("terminal", "Secuencia desde un registro", "Pega líneas «A -> B: mensaje»", o(Tab::Text))]),
            ],
            _ => vec![
                ("Proyecto", vec![big("gear", "Datos del proyecto", "Nombre, autor, inicio y numeración", o(Tab::Setup)), low("users", "Personas", "", o(Tab::People)), low("book-open", "Glosario", "", o(Tab::Glossary)), low("palette", "Estereotipos", "", o(Tab::Stereos)), low("file-shield", "Auditoría", "", o(Tab::Audit)), low("share-nodes", "Compartir", "", o(Tab::Team)), low("robot", "Asistente de IA", "", o(Tab::Ai))]),
                ("Paneles", vec![low("toolbox", "Herramientas", "", Act::TogglePanel(0)).on(c.toolbox), low("folder-tree", "Explorador", "", Act::TogglePanel(1)).on(c.browser), low("sliders", "Propiedades", "", Act::TogglePanel(2)).on(c.props), low("rectangle-terminal", "Salida", "", Act::TogglePanel(3)).on(c.output), low("arrows-rotate", "Mostrar todos", "Vuelve a la distribución inicial", Act::ResetPanels)]),
                ("Estilo", self.styles()),
                ("Distribución", self.layouts()),
                ("Diagrama", vec![low("border-all", "Puntos guía", "", Act::TogglePanel(4)).on(c.grid), low("magnet", "Ajustar a la guía", "", Act::TogglePanel(5)).on(c.snap), low("map", "Mapa pequeño", "", Act::TogglePanel(6)).on(c.minimap)]),
            ],
        }
    }

    pub fn title_bar(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        if ui::compact(ui) { return self.compact_bar(ui) }
        let mut act = None;
        // Acceso rápido, nombre del proyecto y perspectiva.
        egui::Panel::top("title").exact_size(32.0).frame(egui::Frame::new().fill(p.bar).inner_margin(egui::Margin::symmetric(8, 0))).show_separator_line(false).show(ui, |ui| ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            let (r, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
            // De día va negra dentro de un círculo; en oscuro va blanca y sin fondo.
            if !self.cfg.dark { ui.painter().circle_filled(r.center(), 13.0, p.tile); }
            ui.painter().image(self.logo(), if self.cfg.dark { r } else { r.shrink(2.0) }, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            ui.add_space(4.0);
            for (i, t, a, on) in [("file-plus", "Nuevo (Ctrl+N)", Act::New, true), ("folder-open", "Abrir (Ctrl+O)", Act::OpenFile, true), ("floppy-disk", "Guardar (Ctrl+S)", Act::Save, true), ("rotate-left", "Deshacer (Ctrl+Z)", Act::Undo, self.can_undo()), ("rotate-right", "Rehacer (Ctrl+Y)", Act::Redo, self.can_redo()), ("print", "Imprimir el diagrama", Act::Print, self.current().is_some())] {
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(25.0), if on { Sense::click() } else { Sense::hover() });
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, t));
                if on && (resp.hovered() || resp.has_focus()) { ui.painter().rect_filled(r, 4, p.bar_hover); }
                ui::icon(ui.painter(), r.center(), i, 13.5, if on { p.bar_text } else { p.bar_text.gamma_multiply(0.35) });
                if resp.on_hover_text(t).clicked() { act = Some(a) }
            }
            let mid = ui.max_rect().center();
            let t = format!("{}{} — Diagramer", self.m.name, if self.dirty { " •" } else { "" });
            ui.painter().text(mid, Align2::CENTER_CENTER, t.chars().take(70).collect::<String>(), FontId::proportional(13.0), p.bar_text);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let now = perspective(self.cfg.perspective);
                let r = ui.menu_button(egui::RichText::new(format!("{now}  ▾")).color(p.text).size(12.5), |ui| perspectives(ui, self.cfg.perspective, &mut act));
                r.response.on_hover_text("Muestra solo los tipos de diagrama de un área");
            });
        }));
        // Pestañas de la cinta y buscador de órdenes.
        egui::Panel::top("ribbon-tabs").exact_size(30.0).frame(egui::Frame::new().fill(p.tabs).inner_margin(egui::Margin { left: 6, right: 8, top: 2, bottom: 0 })).show_separator_line(false).show(ui, |ui| ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 1.0;
            for (i, t) in RIBBON.iter().enumerate() {
                let on = self.ribbon == i;
                let g = ui.painter().layout_no_wrap(t.to_string(), if on { bold(13.0) } else { FontId::proportional(13.0) }, p.text);
                let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 20.0, 28.0), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, *t));
                let cr = egui::CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 };
                if on { ui.painter().rect_filled(r, cr, p.ribbon); ui.painter().hline(r.x_range().shrink(3.0), r.top() + 1.0, Stroke::new(2.0, p.accent)); } else if resp.hovered() || resp.has_focus() { ui.painter().rect_filled(r, cr, p.hover); }
                ui.painter().galley_with_override_text_color(r.center() - g.size() / 2.0, g, if on { p.accent } else { p.text });
                if resp.clicked() { self.ribbon = i }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (r, resp) = ui.allocate_exact_size(vec2(210.0, 23.0), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Buscar orden o elemento"));
                ui.painter().rect(r, 3, p.card, Stroke::new(1.0, if resp.hovered() { p.accent } else { p.line }), StrokeKind::Inside);
                ui::icon(ui.painter(), r.left_center() + vec2(13.0, 0.0), "magnifying-glass", 11.0, p.soft);
                ui.painter().text(r.left_center() + vec2(26.0, 0.0), Align2::LEFT_CENTER, "Buscar orden o elemento…", FontId::proportional(12.0), p.soft);
                if resp.on_hover_text("Ctrl+F").clicked() { act = Some(Act::Find) }
            });
        }));
        if let Some(a) = act { self.run(&ui.ctx().clone(), a) }
    }

    /// Barra de la distribución compacta: accesos, pestañas y buscador en una sola franja.
    fn compact_bar(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        let mut act = None;
        egui::Panel::top("title").exact_size(38.0).frame(egui::Frame::new().fill(p.bar).inner_margin(egui::Margin::symmetric(8, 0))).show_separator_line(false).show(ui, |ui| ui.horizontal_centered(|ui| {
            let w = ui.available_width();
            ui.spacing_mut().item_spacing.x = 4.0;
            let (r, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
            // Negra sobre un recuadro claro; en oscuro, blanca y sin fondo.
            if !self.cfg.dark { ui.painter().rect_filled(r.shrink(1.0), 6, p.tile); }
            ui.painter().image(self.logo(), r.shrink(1.0), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            let button = |ui: &mut Ui, i: &str, t: &str, on: bool| {
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(27.0), if on { Sense::click() } else { Sense::hover() });
                ui::mark(ui, t, r);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, t));
                if on && (resp.hovered() || resp.has_focus()) { ui.painter().rect_filled(r, 4, p.bar_hover); }
                ui::icon(ui.painter(), r.center(), i, 14.0, if on { p.bar_text } else { p.bar_text.gamma_multiply(0.35) });
                resp.on_hover_text(t)
            };
            for (i, t, a, on) in [("floppy-disk", "Guardar (Ctrl+S)", Act::Save, true), ("rotate-left", "Deshacer (Ctrl+Z)", Act::Undo, self.can_undo()), ("rotate-right", "Rehacer (Ctrl+Y)", Act::Redo, self.can_redo())] { if button(ui, i, t, on).clicked() { act = Some(a) } }
            ui.add_space(4.0);
            // Las pestañas se aprietan si la ventana es angosta y, si aún no caben, se desplazan.
            let gs: Vec<_> = RIBBON.iter().map(|t| ui.painter().layout_no_wrap(t.to_string(), FontId::proportional(13.0), p.bar_text)).collect();
            let sum: f32 = gs.iter().map(|g| g.size().x).sum();
            let room = w - 140.0 - 76.0;
            let pad = ((room - sum) / RIBBON.len() as f32).clamp(10.0, 22.0);
            let area = Rect::from_min_size(pos2(ui.cursor().left(), ui.max_rect().top()), vec2(room.min(sum + pad * RIBBON.len() as f32), 38.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(area).layout(egui::Layout::left_to_right(egui::Align::Min)), |ui| egui::ScrollArea::horizontal().id_salt("pestañas-cinta").max_width(room).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for (i, g) in gs.into_iter().enumerate() {
                    let on = self.ribbon == i;
                    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + pad, 38.0), Sense::click());
                    ui::mark(ui, RIBBON[i], r);
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, RIBBON[i]));
                    let q = Rect::from_min_max(r.min + vec2(0.0, 6.0), r.max);
                    let cr = egui::CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 };
                    if on { ui.painter().rect_filled(q, cr, p.ribbon); } else if resp.hovered() || resp.has_focus() { ui.painter().rect_filled(q, cr, p.bar_hover); }
                    ui.painter().galley_with_override_text_color(pos2(r.center().x - g.size().x / 2.0, r.center().y + 2.0 - g.size().y / 2.0), g, if on { p.accent } else { p.bar_text });
                    if resp.clicked() { self.ribbon = i }
                }
            })));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.available_width() > 215.0 {
                    let (r, resp) = ui.allocate_exact_size(vec2(170.0, 25.0), Sense::click());
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Buscar orden o elemento"));
                    ui.painter().rect_filled(r, 5, if resp.hovered() || resp.has_focus() { p.bar_hover } else { p.bar_text.gamma_multiply(0.1) });
                    ui::icon(ui.painter(), r.left_center() + vec2(15.0, 0.0), "magnifying-glass", 12.0, p.bar_text);
                    ui.painter().text(r.left_center() + vec2(29.0, 0.0), Align2::LEFT_CENTER, "Buscar (Ctrl+F)", FontId::proportional(12.5), p.bar_text.gamma_multiply(0.8));
                    if resp.on_hover_text("Busca en el modelo y entre las órdenes").clicked() { act = Some(Act::Find) }
                } else if button(ui, "magnifying-glass", "Buscar (Ctrl+F)", true).clicked() { act = Some(Act::Find) }
                let resp = button(ui, "layer-group", &format!("Perspectiva: {}", perspective(self.cfg.perspective)), true);
                egui::Popup::menu(&resp).show(|ui| perspectives(ui, self.cfg.perspective, &mut act));
                ui.add_space(4.0);
                if ui.available_width() > 60.0 { ui.add(egui::Label::new(egui::RichText::new(format!("{}{}", self.m.name, if self.dirty { " •" } else { "" })).color(p.bar_text.gamma_multiply(0.85))).truncate()); }
            });
        }));
        if let Some(a) = act { self.run(&ui.ctx().clone(), a) }
    }

    pub fn ribbon_ui(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        let mut act: Option<Act> = None;
        let groups = self.groups(self.ribbon);
        egui::Panel::top("ribbon").exact_size(94.0).frame(egui::Frame::new().fill(p.ribbon).inner_margin(egui::Margin { left: 8, right: 8, top: 3, bottom: 2 })).show(ui, |ui| {
            egui::ScrollArea::horizontal().id_salt(("cinta", self.ribbon)).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (name, items) in groups {
                    let g = ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.set_height(70.0);
                        ui.horizontal_top(|ui| {
                            match name {
                                "Líneas y color" => { for (t, k, r) in [("Directa", 0, Route::Direct), ("En ángulo", 1, Route::Ortho), ("Curva", 2, Route::Curve)] { if route_button(ui, t, k, self.route == r, self.current().is_some()) { act = Some(Act::SetRoute(r)) } } color_button(ui, !self.sel.is_empty(), &mut act); }
                                "Velocidad" => { ui.vertical(|ui| { ui.set_width(130.0); ui.add_space(6.0); if self.sim.speed == 0.0 { self.sim.speed = 1.0 } ui.spacing_mut().slider_width = 120.0; let line = crate::ui::pal(ui).line; ui.visuals_mut().widgets.inactive.bg_fill = line; ui.add(egui::Slider::new(&mut self.sim.speed, 0.3..=4.0).show_value(false)).on_hover_text("Más lento a la izquierda, más rápido a la derecha"); ui.add_space(6.0); ui.add(egui::TextEdit::singleline(&mut self.sim.setup).hint_text("saldo = 100").desired_width(120.0)).on_hover_text("Valores iniciales para las condiciones, por ejemplo: saldo = 100; vip = true"); }); }
                                _ => {}
                            }
                            let mut it = items.into_iter().peekable();
                            while let Some(b) = it.next() {
                                if b.big { if ribbon_button(ui, b.icon, b.label, b.tip, b.on, b.en) { act = Some(b.act) } continue }
                                ui.vertical(|ui| {
                                    let mut one = Some(b);
                                    for _ in 0..3 { let Some(b) = one.take() else { break }; if small_button(ui, b.icon, b.label, b.tip, b.on, b.en) { act = Some(b.act) } one = it.next_if(|n| !n.big) }
                                    // El cuarto pequeño abre otra columna.
                                    if let Some(b) = one { it = std::iter::once(b).chain(it.by_ref().collect::<Vec<_>>()).collect::<Vec<_>>().into_iter().peekable() }
                                });
                            }
                        });
                    }).response.rect;
                    ui.painter().text(pos2(g.center().x, g.top() + 79.0), Align2::CENTER_CENTER, name, FontId::proportional(10.5), p.soft);
                    ui.add_space(4.0);
                    let x = ui.cursor().left();
                    ui.painter().vline(x, g.top() + 3.0..=g.top() + 84.0, Stroke::new(1.0, p.line));
                    ui.add_space(6.0);
                }
            }));
        });
        if let Some(a) = act { self.run(&ui.ctx().clone(), a) }
    }
    /// Órdenes que coinciden con lo escrito: (icono, nombre, dónde está, acción).
    pub fn find_commands(&self, q: &str) -> Vec<(&'static str, &'static str, String, Act)> {
        let mut v: Vec<(&str, &str, String, Act)> = vec![];
        for (i, t) in RIBBON.iter().enumerate() { for (g, bs) in self.groups(i) { for b in bs { if b.en && (b.label.to_lowercase().contains(q) || b.tip.to_lowercase().contains(q)) && !v.iter().any(|x| x.3 == b.act) { v.push((b.icon, b.label, format!("{t} › {g}"), b.act)) } } } }
        v.sort_by_key(|x| !x.1.to_lowercase().contains(q));
        v.truncate(8);
        v
    }
    pub fn command(&mut self, name: &str) {
        match self.m.commands.iter().find(|c| c.name == name).cloned() {
            Some(c) => self.start_job(&c),
            None => { self.dialog = None; self.open(Tab::Commands); self.toast(format!("Escribe primero qué programa usa «{name}»")) }
        }
    }
    pub fn new_task(&mut self) { self.dialog = Some(Dialog::Task(Default::default(), true)) }
}

fn perspective(i: usize) -> &'static str { if i == 0 { "Todas las perspectivas" } else { kinds::GROUPS[i - 1] } }
/// Lista para mostrar solo los tipos de diagrama de un área.
fn perspectives(ui: &mut Ui, now: usize, act: &mut Option<Act>) {
    ui.set_min_width(230.0);
    for i in 0..=kinds::GROUPS.len() { if ui.selectable_label(now == i, perspective(i)).clicked() { *act = Some(Act::Perspective(i)) } }
}
fn color_button(ui: &mut Ui, on: bool, act: &mut Option<Act>) {
    ui.vertical(|ui| {
        ui.add_space(1.0);
        ui.spacing_mut().item_spacing.y = 3.0;
        let cols: [[u8; 3]; 14] = [[253, 246, 232], [246, 229, 200], [255, 247, 201], [226, 236, 220], [222, 234, 243], [246, 224, 218], [233, 228, 243], [255, 255, 255], [232, 172, 96], [146, 180, 130], [128, 170, 200], [214, 134, 116], [160, 146, 190], [62, 62, 68]];
        for row in cols.chunks(7) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                ui.spacing_mut().interact_size.y = 17.0;
                for c in row {
                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(17.0), Sense::click());
                    let k = Color32::from_rgb(c[0], c[1], c[2]);
                    ui.painter().rect(r, 2, if on { k } else { k.gamma_multiply(0.5) }, Stroke::new(if resp.hovered() { 2.0 } else { 1.0 }, if resp.hovered() { pal(ui).accent } else { pal(ui).line }), StrokeKind::Inside);
                    if resp.on_hover_text("Color de relleno").clicked() { *act = Some(Act::Color(Some(*c))) }
                }
            });
        }
        ui.spacing_mut().interact_size.y = 17.0;
        ui.spacing_mut().button_padding.y = 0.0;
        if ui.add_enabled(on, egui::Button::new(egui::RichText::new("Color original").size(11.5)).small()).clicked() { *act = Some(Act::Color(None)) }
    });
}
fn route_button(ui: &mut Ui, t: &str, k: usize, on: bool, en: bool) -> bool {
    let p = pal(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(56.0, 68.0), if en { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, en, t));
    if on || (en && resp.hovered()) { ui.painter().rect_filled(r, 4, if on { p.tint } else { p.hover }); }
    let s = Stroke::new(1.8, if en { p.accent } else { p.soft.gamma_multiply(0.5) });
    let (a, b) = (pos2(r.center().x - 11.0, r.top() + 30.0), pos2(r.center().x + 11.0, r.top() + 12.0));
    match k {
        0 => { ui.painter().line_segment([a, b], s); }
        1 => { ui.painter().line(vec![a, pos2(r.center().x, a.y), pos2(r.center().x, b.y), b], s); }
        _ => { ui.painter().line((0..=16).map(|i| { let t = i as f32 / 16.0; pos2(a.x + 22.0 * t, a.y - 18.0 * (t * t * (3.0 - 2.0 * t))) }).collect(), s); }
    }
    for q in [a, b] { ui.painter().circle_filled(q, 2.6, s.color); }
    ui.painter().text(pos2(r.center().x, r.top() + 45.0), Align2::CENTER_CENTER, t, FontId::proportional(11.5), if en { p.text } else { p.soft.gamma_multiply(0.55) });
    resp.clicked() && en
}
