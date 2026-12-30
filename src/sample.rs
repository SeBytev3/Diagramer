//! Proyecto de ejemplo: una tienda en línea, con un diagrama de cada familia importante.
use crate::kinds;
use crate::model::*;

struct B { m: Model }
impl B {
    fn n(&mut self, d: Id, el: Id, x: f32, y: f32, w: f32, h: f32) {
        self.m.diagrams.get_mut(&d).unwrap().nodes.push(Node { el, x, y, w, h, ..Default::default() })
    }
    /// Elemento nuevo ya colocado en un diagrama.
    fn e(&mut self, d: Id, kind: &str, name: &str, p: Id, x: f32, y: f32) -> Id {
        let k = kinds::kind(kind);
        self.es(d, kind, name, p, x, y, k.w, k.h)
    }
    #[allow(clippy::too_many_arguments)]
    fn es(&mut self, d: Id, kind: &str, name: &str, p: Id, x: f32, y: f32, w: f32, h: f32) -> Id {
        let id = self.m.add_element(kind, name, p);
        self.n(d, id, x, y, w, h);
        id
    }
    fn c(&mut self, d: Id, kind: &str, a: Id, b: Id, route: Route) -> Id {
        let id = self.m.add_connector(kind, a, b);
        self.m.diagrams.get_mut(&d).unwrap().links.push(LinkView { conn: id, route, ..Default::default() });
        id
    }
    fn cn(&mut self, d: Id, kind: &str, a: Id, b: Id, name: &str) -> Id {
        let id = self.c(d, kind, a, b, Route::Direct);
        self.m.connectors.get_mut(&id).unwrap().name = name.into();
        id
    }
    fn mult(&mut self, c: Id, a: &str, b: &str) {
        let c = self.m.connectors.get_mut(&c).unwrap();
        c.src_mult = a.into();
        c.dst_mult = b.into();
    }
    fn msg(&mut self, d: Id, kind: &str, a: Id, b: Id, y: f32, t: &str) {
        let id = self.cn(d, kind, a, b, t);
        let c = self.m.connectors.get_mut(&id).unwrap();
        c.seq_diagram = d;
        c.seq_y = y;
    }
    fn note(&mut self, id: Id, t: &str) {
        self.m.elements.get_mut(&id).unwrap().notes = t.into()
    }
    fn attrs(&mut self, id: Id, v: &[(&str, &str)]) {
        self.m.elements.get_mut(&id).unwrap().attrs = v.iter().map(|(n, t)| Attribute { name: n.to_string(), ty: t.to_string(), vis: Vis::Private, ..Default::default() }).collect();
    }
    fn ops(&mut self, id: Id, v: &[(&str, &str, &str)]) {
        self.m.elements.get_mut(&id).unwrap().ops = v.iter().map(|(n, p, r)| Operation { name: n.to_string(), params: Operation::parse_params(p), ret: r.to_string(), ..Default::default() }).collect();
    }
    fn cols(&mut self, id: Id, v: &[(&str, &str, &str)]) {
        self.m.elements.get_mut(&id).unwrap().attrs = v.iter().map(|(n, t, f)| Attribute { name: n.to_string(), ty: t.to_string(), pk: f.contains('p'), not_null: f.contains('n') || f.contains('p'), unique: f.contains('u'), ..Default::default() }).collect();
    }
}

/// Devuelve el modelo y el diagrama que conviene abrir primero.
pub fn build() -> (Model, Id) {
    let mut b = B { m: Model::new("Tienda en línea") };
    b.m.author = "Equipo".into();
    let root = b.m.root();
    let req = b.m.add_package("Requisitos", root);
    let uc = b.m.add_package("Casos de uso", root);
    let dom = b.m.add_package("Dominio", root);
    let beh = b.m.add_package("Comportamiento", root);
    let biz = b.m.add_package("Procesos de negocio", root);
    let arq = b.m.add_package("Arquitectura", root);
    let dat = b.m.add_package("Base de datos", root);

    // --- Clases ---
    let d = b.m.add_diagram("Class", "Dominio de la tienda", dom);
    let first = d;
    let pagable = b.es(d, "Interface", "Pagable", dom, 50.0, 50.0, 210.0, 78.0);
    b.ops(pagable, &[("pagar", "monto: Decimal", "Boolean")]);
    let persona = b.es(d, "Class", "Persona", dom, 50.0, 210.0, 210.0, 118.0);
    b.m.elements.get_mut(&persona).unwrap().is_abstract = true;
    b.attrs(persona, &[("nombre", "String"), ("correo", "String")]);
    b.ops(persona, &[("validarCorreo", "", "Boolean")]);
    let cliente = b.es(d, "Class", "Cliente", dom, 50.0, 420.0, 210.0, 118.0);
    b.attrs(cliente, &[("puntos", "Integer"), ("direccion", "String")]);
    b.ops(cliente, &[("sumarPuntos", "cantidad: Integer", "")]);
    let pedido = b.es(d, "Class", "Pedido", dom, 395.0, 210.0, 220.0, 170.0);
    b.attrs(pedido, &[("numero", "Integer"), ("fecha", "Date"), ("estado", "EstadoPedido")]);
    b.ops(pedido, &[("agregar", "p: Producto, n: Integer", ""), ("total", "", "Decimal"), ("confirmar", "", "Boolean")]);
    let linea = b.es(d, "Class", "LineaPedido", dom, 410.0, 470.0, 190.0, 100.0);
    b.attrs(linea, &[("cantidad", "Integer"), ("precio", "Decimal")]);
    b.ops(linea, &[("subtotal", "", "Decimal")]);
    let producto = b.es(d, "Class", "Producto", dom, 740.0, 460.0, 190.0, 118.0);
    b.attrs(producto, &[("codigo", "String"), ("nombre", "String"), ("precio", "Decimal")]);
    b.ops(producto, &[("hayExistencias", "", "Boolean")]);
    let estado = b.es(d, "Enumeration", "EstadoPedido", dom, 740.0, 210.0, 170.0, 122.0);
    b.attrs(estado, &[("Borrador", ""), ("Confirmado", ""), ("Enviado", ""), ("Entregado", "")]);
    let tarjeta = b.es(d, "Class", "PagoTarjeta", dom, 395.0, 50.0, 220.0, 78.0);
    b.ops(tarjeta, &[("pagar", "monto: Decimal", "Boolean")]);
    let nota = b.es(d, "Note", "", dom, 740.0, 56.0, 200.0, 66.0);
    b.note(nota, "Un pedido confirmado ya no se puede modificar.");
    b.c(d, "Realization", tarjeta, pagable, Route::Ortho);
    b.c(d, "Generalization", cliente, persona, Route::Ortho);
    let c = b.c(d, "Association", cliente, pedido, Route::Ortho);
    b.mult(c, "1", "0..*");
    let c = b.c(d, "Composition", linea, pedido, Route::Ortho);
    b.mult(c, "1..*", "1");
    let c = b.c(d, "DirectedAssociation", linea, producto, Route::Ortho);
    b.mult(c, "0..*", "1");
    b.c(d, "Dependency", pedido, estado, Route::Ortho);
    b.c(d, "Usage", pedido, tarjeta, Route::Ortho);
    b.c(d, "NoteLink", nota, pedido, Route::Direct);

    // --- Requisitos ---
    let d = b.m.add_diagram("Requirements", "Requisitos principales", req);
    let f1 = b.e(d, "Feature", "Compra en línea", req, 330.0, 50.0);
    let r1 = b.e(d, "FunctionalReq", "Registrar un pedido con varios productos", req, 60.0, 180.0);
    let r2 = b.e(d, "FunctionalReq", "Pagar con tarjeta", req, 325.0, 180.0);
    let r3 = b.e(d, "NonFunctionalReq", "Responder en menos de 2 segundos", req, 590.0, 180.0);
    let rk = b.e(d, "Risk", "Caída del proveedor de pagos", req, 340.0, 330.0);
    for (r, s, p, n) in [(f1, "Aprobado", "Alta", "Los clientes compran sin ir a la tienda."), (r1, "Implementado", "Alta", "El cliente agrega productos y confirma."), (r2, "En desarrollo", "Alta", "Se aceptan tarjetas de crédito y débito."), (r3, "Propuesto", "Media", "Medido con 200 usuarios simultáneos.")] {
        let e = b.m.elements.get_mut(&r).unwrap();
        e.status = s.into();
        e.priority = p.into();
        e.notes = n.into();
    }
    for r in [r1, r2, r3] { b.c(d, "Aggregation", r, f1, Route::Ortho); }
    b.c(d, "Trace", rk, r2, Route::Direct);

    // --- Casos de uso ---
    let d = b.m.add_diagram("UseCase", "Compras", uc);
    b.es(d, "Boundary", "Tienda en línea", uc, 220.0, 40.0, 470.0, 420.0);
    let cli = b.e(d, "Actor", "Cliente", uc, 70.0, 190.0);
    let prov = b.e(d, "Actor", "Proveedor de pagos", uc, 790.0, 190.0);
    let u1 = b.e(d, "UseCase", "Buscar productos", uc, 260.0, 90.0);
    let u2 = b.e(d, "UseCase", "Realizar pedido", uc, 260.0, 210.0);
    let u3 = b.e(d, "UseCase", "Pagar pedido", uc, 510.0, 210.0);
    let u4 = b.e(d, "UseCase", "Aplicar cupón", uc, 260.0, 350.0);
    let u5 = b.e(d, "UseCase", "Consultar envío", uc, 510.0, 350.0);
    for u in [u1, u2, u4] { b.c(d, "Association", cli, u, Route::Direct); }
    b.c(d, "Association", prov, u3, Route::Direct);
    b.c(d, "Include", u2, u3, Route::Direct);
    b.c(d, "Extend", u4, u2, Route::Direct);
    b.c(d, "Extend", u5, u2, Route::Direct);
    for (u, r) in [(u2, r1), (u3, r2)] { b.m.add_connector("Realization", u, r); }
    b.m.add_connector("Realization", pedido, r1);
    b.m.add_connector("Realization", tarjeta, r2);

    // --- Secuencia ---
    let d = b.m.add_diagram("Sequence", "Confirmar pedido", beh);
    let l0 = b.es(d, "ActorLifeline", "Cliente", beh, 60.0, 50.0, 100.0, 430.0);
    let l1 = b.es(d, "Lifeline", ":Pantalla", beh, 230.0, 50.0, 130.0, 430.0);
    let l2 = b.es(d, "Lifeline", ":Pedido", beh, 430.0, 50.0, 130.0, 430.0);
    let l3 = b.es(d, "Lifeline", ":PagoTarjeta", beh, 640.0, 50.0, 130.0, 430.0);
    let fr = b.es(d, "Fragment", "pago aceptado", beh, 200.0, 350.0, 420.0, 96.0);
    let _ = fr;
    b.msg(d, "Message", l0, l1, 130.0, "confirmar()");
    b.msg(d, "Message", l1, l2, 165.0, "confirmar()");
    b.msg(d, "Message", l2, l2, 200.0, "total()");
    b.msg(d, "Message", l2, l3, 260.0, "pagar(monto)");
    b.msg(d, "Reply", l3, l2, 310.0, "aceptado");
    b.msg(d, "Reply", l2, l1, 400.0, "pedido confirmado");
    b.msg(d, "Reply", l1, l0, 430.0, "comprobante");

    // --- Actividad ---
    let d = b.m.add_diagram("Activity", "Preparar un envío", beh);
    let a0 = b.e(d, "Initial", "Inicio", beh, 113.0, 40.0);
    let a1 = b.e(d, "Action", "Recibir pedido", beh, 60.0, 110.0);
    let a2 = b.e(d, "Decision", "¿Hay existencias?", beh, 102.0, 220.0);
    let a3 = b.e(d, "Action", "Empacar productos", beh, 60.0, 340.0);
    let a4 = b.e(d, "Action", "Pedir al proveedor", beh, 330.0, 216.0);
    let a5 = b.e(d, "Action", "Entregar al transportista", beh, 60.0, 450.0);
    let a6 = b.e(d, "ActivityFinal", "Fin", beh, 111.0, 555.0);
    for (x, y) in [(a0, a1), (a1, a2), (a3, a5), (a5, a6)] { b.c(d, "Flow", x, y, Route::Ortho); }
    for (x, y, g) in [(a2, a3, "sí"), (a2, a4, "no")] { let c = b.c(d, "Flow", x, y, Route::Ortho); b.m.connectors.get_mut(&c).unwrap().guard = g.into() }
    let c = b.c(d, "Flow", a4, a1, Route::Ortho);
    b.m.diagrams.get_mut(&d).unwrap().links.iter_mut().find(|l| l.conn == c).unwrap().bends = vec![(395.0, 137.0)];

    // --- Estados ---
    let d = b.m.add_diagram("State", "Vida de un pedido", beh);
    let s0 = b.e(d, "Initial", "Inicio", beh, 60.0, 118.0);
    let s1 = b.e(d, "State", "Borrador", beh, 160.0, 100.0);
    let s2 = b.e(d, "State", "Confirmado", beh, 410.0, 100.0);
    let s3 = b.e(d, "State", "Enviado", beh, 660.0, 100.0);
    let s4 = b.e(d, "State", "Entregado", beh, 660.0, 270.0);
    let s5 = b.e(d, "State", "Cancelado", beh, 285.0, 270.0);
    let s6 = b.e(d, "ActivityFinal", "Fin", beh, 510.0, 286.0);
    b.c(d, "Transition", s0, s1, Route::Direct);
    for (x, y, n) in [(s1, s2, "confirmar"), (s2, s3, "despachar"), (s3, s4, "entregar"), (s1, s5, "cancelar"), (s2, s5, "cancelar")] { b.cn(d, "Transition", x, y, n); }
    b.c(d, "Transition", s4, s6, Route::Direct);
    b.c(d, "Transition", s5, s6, Route::Direct);

    // --- BPMN ---
    let d = b.m.add_diagram("Bpmn", "Atender una devolución", biz);
    b.es(d, "Pool", "Atención al cliente", biz, 40.0, 50.0, 900.0, 170.0);
    b.es(d, "Pool", "Almacén", biz, 40.0, 240.0, 900.0, 170.0);
    let p0 = b.e(d, "BpmnStart", "Solicitud", biz, 70.0, 115.0);
    let p1 = b.e(d, "BpmnUserTask", "Revisar la solicitud", biz, 150.0, 100.0);
    let p2 = b.e(d, "GatewayX", "¿Procede?", biz, 340.0, 109.0);
    let p3 = b.e(d, "BpmnTask", "Avisar rechazo", biz, 470.0, 100.0);
    let p4 = b.e(d, "BpmnEnd", "Cerrada", biz, 870.0, 115.0);
    let p5 = b.e(d, "BpmnTask", "Recibir el producto", biz, 298.0, 300.0);
    let p6 = b.e(d, "BpmnServiceTask", "Reembolsar el pago", biz, 560.0, 300.0);
    for (x, y) in [(p0, p1), (p1, p2), (p3, p4), (p5, p6), (p6, p4)] { b.c(d, "SequenceFlow", x, y, Route::Ortho); }
    for (x, y, g) in [(p2, p3, "no"), (p2, p5, "sí")] { let c = b.c(d, "SequenceFlow", x, y, Route::Ortho); b.m.connectors.get_mut(&c).unwrap().guard = g.into() }
    let last = b.m.connectors.values().find(|c| c.src == p6 && c.dst == p4).unwrap().id;
    b.m.diagrams.get_mut(&d).unwrap().links.iter_mut().find(|l| l.conn == last).unwrap().bends = vec![(922.0, 332.0), (922.0, 132.0)];

    // --- Componentes y despliegue ---
    let d = b.m.add_diagram("Component", "Componentes", arq);
    let k1 = b.e(d, "Component", "Sitio web", arq, 60.0, 120.0);
    let k2 = b.e(d, "Component", "Servicio de pedidos", arq, 330.0, 60.0);
    let k3 = b.e(d, "Component", "Servicio de catálogo", arq, 330.0, 200.0);
    let k4 = b.e(d, "Component", "Pasarela de pagos", arq, 610.0, 60.0);
    for (x, y) in [(k1, k2), (k1, k3), (k2, k4)] { b.c(d, "Usage", x, y, Route::Direct); }
    let d = b.m.add_diagram("Deployment", "Servidores", arq);
    let n1 = b.e(d, "Device", "Navegador del cliente", arq, 60.0, 100.0);
    let n2 = b.e(d, "Node", "Servidor web", arq, 340.0, 100.0);
    let n3 = b.e(d, "DataStore", "Base de datos", arq, 640.0, 113.0);
    b.cn(d, "CommunicationPath", n1, n2, "HTTPS");
    b.cn(d, "CommunicationPath", n2, n3, "SQL");

    // --- Datos ---
    let d = b.m.add_diagram("Database", "Tablas de la tienda", dat);
    let t1 = b.es(d, "Table", "cliente", dat, 60.0, 60.0, 200.0, 122.0);
    b.cols(t1, &[("id_cliente", "INTEGER", "p"), ("nombre", "VARCHAR(120)", "n"), ("correo", "VARCHAR(160)", "nu"), ("puntos", "INTEGER", "")]);
    let t2 = b.es(d, "Table", "pedido", dat, 380.0, 60.0, 200.0, 122.0);
    b.cols(t2, &[("id_pedido", "INTEGER", "p"), ("id_cliente", "INTEGER", "n"), ("fecha", "DATE", "n"), ("estado", "VARCHAR(20)", "n")]);
    let t3 = b.es(d, "Table", "linea_pedido", dat, 380.0, 280.0, 200.0, 122.0);
    b.cols(t3, &[("id_linea", "INTEGER", "p"), ("id_pedido", "INTEGER", "n"), ("id_producto", "INTEGER", "n"), ("cantidad", "INTEGER", "n")]);
    let t4 = b.es(d, "Table", "producto", dat, 60.0, 280.0, 200.0, 122.0);
    b.cols(t4, &[("id_producto", "INTEGER", "p"), ("codigo", "VARCHAR(30)", "nu"), ("nombre", "VARCHAR(120)", "n"), ("precio", "DECIMAL(10,2)", "n")]);
    for (x, y, col) in [(t2, t1, "id_cliente"), (t3, t2, "id_pedido"), (t3, t4, "id_producto")] { let c = b.c(d, "ForeignKey", x, y, Route::Ortho); let c = b.m.connectors.get_mut(&c).unwrap(); c.src_role = col.into(); }

    // --- Gestión ---
    for (t, k, s, o, p, pc, el, st, dy) in [
        ("Definir el modelo del dominio", "Tarea", "Terminada", "Ana", "Alta", 100u8, pedido, 0, 5),
        ("Programar el registro de pedidos", "Tarea", "En curso", "Luis", "Alta", 60, pedido, 5, 8),
        ("Conectar la pasarela de pagos", "Tarea", "En curso", "Ana", "Alta", 30, tarjeta, 9, 7),
        ("El total no suma el descuento", "Defecto", "Pendiente", "Luis", "Media", 0, linea, 13, 2),
        ("Prueba de carga", "Tarea", "Pendiente", "Eva", "Media", 0, r3, 16, 4),
        ("Retraso del proveedor de pagos", "Riesgo", "Bloqueada", "Eva", "Alta", 0, rk, 12, 3),
    ] {
        let id = b.m.fresh();
        b.m.tasks.push(Task { id, title: t.into(), kind: k.into(), state: s.into(), owner: o.into(), priority: p.into(), percent: pc, element: el, start: st, days: dy, notes: String::new() });
    }
    for (el, n, i, x, r) in [(pedido, "Total con dos líneas", "2 × 10.00 y 1 × 5.00", "25.00", "Aprobada"), (pedido, "Confirmar un pedido vacío", "Sin líneas", "Se rechaza", "Fallida"), (tarjeta, "Tarjeta vencida", "Vence ayer", "Pago rechazado", "Sin ejecutar")] {
        let id = b.m.fresh();
        b.m.tests.push(TestCase { id, element: el, name: n.into(), input: i.into(), expected: x.into(), result: r.into(), ..Default::default() });
    }
    for (t, s) in [("Pedido", "Conjunto de productos que un cliente quiere comprar."), ("Línea de pedido", "Un producto y su cantidad dentro de un pedido."), ("Puntos", "Recompensa que acumula un cliente por sus compras.")] {
        b.m.glossary.push(Term { term: t.into(), meaning: s.into() });
    }
    (b.m, first)
}
