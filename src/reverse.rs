//! Lectura de clases escritas en Kotlin, Go, Rust, Visual Basic y Delphi. No compila el código: reconoce sus declaraciones.
use crate::codegen::Found;
use crate::model::*;

#[derive(Clone, PartialEq, Debug)]
enum T { W(String), S(String), P(char), N }
use T::{N, P, S, W};
#[derive(Clone, Copy, PartialEq)]
enum L { Kotlin, Go, Rust, Basic, Pascal }

/// Parte el texto en palabras, textos entre comillas, signos y saltos de línea, sin los comentarios.
fn lex(src: &str, l: L) -> Vec<T> {
    let b: Vec<char> = src.trim_start_matches('\u{feff}').chars().collect();
    let at = |i: usize, s: &str| s.chars().enumerate().all(|(k, c)| b.get(i + k) == Some(&c));
    let mut o = vec![];
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == '\n' { o.push(N); i += 1; continue }
        if c.is_whitespace() { i += 1; continue }
        if (l != L::Basic && at(i, "//")) || (l == L::Basic && c == '\'') { while i < b.len() && b[i] != '\n' { i += 1 } continue }
        let block = match l { L::Pascal if at(i, "(*") => Some("*)"), L::Pascal if c == '{' => Some("}"), L::Kotlin | L::Go | L::Rust if at(i, "/*") => Some("*/"), _ => None };
        if let Some(e) = block { i += 1; while i < b.len() && !at(i, e) { i += 1 } i += e.len(); continue }
        if l == L::Basic && c == '_' && b.get(i + 1).is_none_or(|c| c.is_whitespace()) { while i < b.len() && b[i] != '\n' { i += 1 } i += 1; continue }
        // En Rust 'a es un tiempo de vida, no un texto.
        if l == L::Rust && c == '\'' && b.get(i + 1).is_some_and(|c| c.is_alphabetic() || *c == '_') && b.get(i + 2) != Some(&'\'') { i += 1; while i < b.len() && (b[i].is_alphanumeric() || b[i] == '_') { i += 1 } continue }
        let quote = match l { L::Pascal => c == '\'', L::Basic => c == '"', L::Go => matches!(c, '"' | '`' | '\''), _ => matches!(c, '"' | '\'') };
        if quote {
            let q = if at(i, "\"\"\"") { "\"\"\"".to_string() } else { c.to_string() };
            let raw = q.len() > 1 || c == '`' || matches!(l, L::Basic | L::Pascal);
            let s = i;
            i += q.len();
            while i < b.len() && !at(i, &q) { if b[i] == '\\' && !raw { i += 1 } i += 1 }
            i = (i + q.len()).min(b.len());
            o.push(S(b[s..i].iter().collect()));
            continue;
        }
        if c.is_alphanumeric() || c == '_' { let s = i; while i < b.len() && (b[i].is_alphanumeric() || b[i] == '_') { i += 1 } o.push(W(b[s..i].iter().collect())); continue }
        o.push(P(c));
        i += 1;
    }
    o.push(N);
    o
}
fn w(t: Option<&T>) -> &str { if let Some(W(s)) = t { s } else { "" } }
fn is(t: Option<&T>, c: char) -> bool { t == Some(&P(c)) }
/// Trozo de la lista; si el código está incompleto devuelve lo que haya.
fn inn(t: &[T], a: usize, z: usize) -> &[T] { let z = z.min(t.len()); &t[a.min(z)..z] }
fn lines(t: &[T], mut i: usize) -> usize { while t.get(i) == Some(&N) { i += 1 } i }
/// Posición siguiente al signo que cierra el que está en `i`. Una flecha `->` no cierra un `<`.
fn skip(t: &[T], i: usize) -> usize {
    let Some(P(a)) = t.get(i) else { return i + 1 };
    let z = match a { '(' => ')', '[' => ']', '{' => '}', '<' => '>', _ => return i + 1 };
    let (mut d, mut j) = (0, i);
    while j < t.len() {
        match &t[j] { P(c) if c == a => d += 1, P(c) if *c == z && !(z == '>' && matches!(t.get(j.wrapping_sub(1)), Some(P('-' | '=')))) => { d -= 1; if d == 0 { return j + 1 } } _ => {} }
        j += 1;
    }
    t.len()
}
/// Separa por un signo sin entrar en paréntesis, corchetes ni tipos genéricos.
fn split(t: &[T], by: char) -> Vec<&[T]> {
    let (mut v, mut s, mut i) = (vec![], 0, 0);
    while i < t.len() {
        if is(t.get(i), by) { v.push(inn(&t, s, i)); s = i + 1; i += 1 } else if matches!(t[i], P('(' | '[' | '{' | '<')) { i = skip(t, i) } else { i += 1 }
    }
    if inn(&t, s.min(t.len()), usize::MAX).iter().any(|x| *x != N) { v.push(inn(&t, s, usize::MAX)) }
    v
}
/// Vuelve a escribir los signos como texto, con espacios solo donde hacen falta.
fn text(t: &[T]) -> String {
    let mut o = String::new();
    let mut word = false;
    for x in t {
        let (s, k) = match x { W(s) | S(s) => (s.clone(), true), P(c) => (c.to_string(), false), N => continue };
        if k && (word || o.ends_with(',')) || matches!(x, P('=')) && !o.ends_with([' ', '-', '=']) { o.push(' ') }
        o.push_str(&s);
        word = k;
    }
    o.replace("->", " -> ").trim().to_string()
}
/// Hasta el fin de la instrucción: un salto de línea fuera de paréntesis, o uno de los signos dados.
fn until(t: &[T], mut i: usize, stop: &[char]) -> usize {
    while i < t.len() && t[i] != N && !matches!(&t[i], P(c) if stop.contains(c)) { i = if matches!(t[i], P('(' | '[' | '{')) || (is(t.get(i), '<') && !stop.contains(&'<')) { skip(t, i) } else { i + 1 } }
    i.min(t.len())
}
fn attr(f: &mut Found, name: &str, ty: String, vis: Vis, stat: bool, default: String) {
    if !name.is_empty() && f.attrs.iter().all(|a| a.name != name) { f.attrs.push(Attribute { name: name.into(), ty, vis, is_static: stat, default, ..Default::default() }) }
}
fn oper(f: &mut Found, o: Operation) { if !o.name.is_empty() && f.ops.iter().all(|x| x.name != o.name || x.params != o.params) { f.ops.push(o) } }
fn last_word(t: &[T]) -> String { let e = t.iter().position(|x| matches!(x, P('<' | '('))).unwrap_or(t.len()); t[..e].iter().rev().find_map(|x| if let W(s) = x { Some(s.clone()) } else { None }).unwrap_or_default() }

// ---------- Kotlin ----------

pub fn kotlin(src: &str) -> Vec<Found> {
    let mut out = vec![];
    kt(&lex(src, L::Kotlin), None, false, &mut out);
    out
}
fn kt_param(p: &[T]) -> Option<(Vec<&str>, Param, String)> {
    let c = p.iter().position(|x| *x == P(':'))?;
    let words: Vec<&str> = p[..c].iter().filter_map(|x| if let W(s) = x { Some(s.as_str()) } else { None }).collect();
    let e = c + 1 + inn(&p, c + 1, usize::MAX).iter().position(|x| *x == P('=')).unwrap_or(p.len() - c - 1);
    Some((words.clone(), Param { name: words.last()?.to_string(), ty: text(inn(&p, c + 1, e)) }, text(p.get(e + 1..).unwrap_or(&[]))))
}
fn kt(t: &[T], own: Option<usize>, stat: bool, out: &mut Vec<Found>) {
    let see = |m: &[&str]| if m.contains(&"private") { Vis::Private } else if m.contains(&"protected") { Vis::Protected } else if m.contains(&"internal") { Vis::Package } else { Vis::Public };
    let mut mods: Vec<&str> = vec![];
    let mut i = 0;
    while i < t.len() {
        match &t[i] {
            P('@') => { i += 2; while is(t.get(i), '.') || is(t.get(i), ':') { i += 2 } if is(t.get(i), '(') { i = skip(t, i) } }
            W(k) if matches!(k.as_str(), "class" | "interface" | "object") && t.get(i + 1).is_some_and(|x| matches!(x, W(_)) || (mods.contains(&"companion"))) => {
                let companion = mods.contains(&"companion");
                let named = matches!(t.get(i + 1), Some(W(_)));
                let mut f = Found { name: w(t.get(i + 1)).into(), kind: if k == "interface" { "Interface" } else if mods.contains(&"enum") { "Enumeration" } else { "Class" }, abst: mods.contains(&"abstract") || mods.contains(&"sealed"), ..Default::default() };
                i += if named { 2 } else { 1 };
                if is(t.get(i), '<') { i = skip(t, i) }
                while matches!(w(t.get(i)), "private" | "protected" | "internal" | "constructor") { i += 1 }
                let j = lines(t, i);
                if is(t.get(j), '(') {
                    let e = skip(t, j);
                    for p in split(inn(&t, j + 1, e - 1), ',') { if let Some((m, p, d)) = kt_param(p) { if m.iter().any(|x| *x == "val" || *x == "var") { attr(&mut f, &p.name, p.ty.trim_end_matches('?').into(), see(&m), false, d) } } }
                    i = e;
                }
                let j = lines(t, i);
                if is(t.get(j), ':') {
                    // La lista sigue en otra línea solo después de una coma.
                    let (s, mut e) = (j + 1, lines(t, j + 1));
                    while e < t.len() && !is(t.get(e), '{') && (t[e] != N || is(t.get(e.wrapping_sub(1)), ',')) { e = if matches!(t[e], P('(' | '<')) { skip(t, e) } else { e + 1 } }
                    f.sup = split(inn(&t, s, e), ',').into_iter().map(|p| last_word(&p[..p.iter().position(|x| w(Some(x)) == "by").unwrap_or(p.len())])).filter(|s| !s.is_empty()).collect();
                    i = e;
                }
                let j = lines(t, i);
                let mut body: &[T] = &[];
                if is(t.get(j), '{') { i = skip(t, j); body = inn(&t, j + 1, i - 1) }
                mods.clear();
                if companion { kt(body, own, true, out); continue }
                if f.kind == "Enumeration" {
                    f.attrs.clear();
                    let e = until_semicolon(body);
                    for v in split(inn(&body, 0, e), ',') { let n = v.iter().find_map(|x| if let W(s) = x { Some(s.clone()) } else { None }).unwrap_or_default(); attr(&mut f, &n, String::new(), Vis::Public, false, String::new()) }
                    body = body.get(e + 1..).unwrap_or(&[]);
                }
                let object = k == "object";
                out.push(f);
                let me = out.len() - 1;
                kt(body, Some(me), object, out);
            }
            W(k) if k == "fun" => {
                i += 1;
                if is(t.get(i), '<') { i = skip(t, i) }
                if w(t.get(i)) == "interface" { continue }
                let s = i;
                while i < t.len() && !is(t.get(i), '(') && t[i] != N { i = if is(t.get(i), '<') { skip(t, i) } else { i + 1 } }
                if !is(t.get(i), '(') { mods.clear(); continue }
                let (name, ext) = (last_word(inn(&t, s, i)), t[s..i].contains(&P('.')));
                let e = skip(t, i);
                let params = split(inn(&t, i + 1, e - 1), ',').into_iter().filter_map(|p| kt_param(p).map(|x| x.1)).collect();
                i = e;
                let mut ret = String::new();
                if is(t.get(lines(t, i)), ':') { let s = lines(t, i) + 1; i = until(t, s, &['{', '=', ';']); ret = text(inn(&t, s, i)); if ret == "Unit" { ret.clear() } }
                let mut block = false;
                if is(t.get(lines(t, i)), '{') { i = skip(t, lines(t, i)); block = true } else if is(t.get(lines(t, i)), '=') { i = kt_value(t, lines(t, i) + 1); block = true }
                if let (Some(f), false) = (own.map(|o| &mut out[o]), ext) { let abst = mods.contains(&"abstract") || (f.kind == "Interface" && !block); let a = abst && f.kind != "Interface"; oper(f, Operation { name, ret, params, vis: see(&mods), is_static: stat, is_abstract: a, ..Default::default() }) }
                mods.clear();
            }
            W(k) if k == "val" || k == "var" => {
                i += 1;
                if is(t.get(i), '<') { i = skip(t, i) }
                let s = i;
                while matches!(t.get(i), Some(W(_) | P('.'))) { i += 1 }
                let (name, ext) = (last_word(inn(&t, s, i)), t[s..i].contains(&P('.')));
                let (mut ty, mut def) = (String::new(), String::new());
                if is(t.get(i), ':') { let s = i + 1; i = s; while i < t.len() && !matches!(t[i], N | P('=' | '{' | ';')) && w(t.get(i)) != "by" { i = if matches!(t[i], P('(' | '<')) { skip(t, i) } else { i + 1 } } ty = text(inn(&t, s, i)).trim_end_matches('?').to_string() }
                if is(t.get(i), '=') { let s = i + 1; i = kt_value(t, s); def = text(inn(&t, s, i)) } else if w(t.get(i)) == "by" { i = kt_value(t, i + 1) }
                if ty.is_empty() { if let Some(W(c)) = lex(&def, L::Kotlin).first() { if c.starts_with(|c: char| c.is_uppercase()) { ty = c.clone() } else if c.chars().all(|c| c.is_ascii_digit()) { ty = "Int".into() } else if c == "true" || c == "false" { ty = "Boolean".into() } } else if def.starts_with('"') { ty = "String".into() } }
                if let (Some(f), false) = (own.map(|o| &mut out[o]), ext) { attr(f, &name, ty, see(&mods), stat, def) }
                mods.clear();
            }
            W(k) if matches!(k.as_str(), "init" | "constructor" | "get" | "set") => {
                i += 1;
                if is(t.get(i), '(') { i = skip(t, i) }
                if is(t.get(lines(t, i)), ':') { i = until(t, lines(t, i) + 1, &['{']) }
                if is(t.get(lines(t, i)), '{') { i = skip(t, lines(t, i)) } else if is(t.get(i), '=') { i = kt_value(t, i + 1) }
                mods.clear();
            }
            W(k) if matches!(k.as_str(), "import" | "package" | "typealias") => { while i < t.len() && t[i] != N { i += 1 } mods.clear() }
            W(k) => { mods.push(k); i += 1 }
            P('{' | '(') => { i = skip(t, i); mods.clear() }
            N => i += 1,
            _ => { mods.clear(); i += 1 }
        }
    }
}
fn until_semicolon(t: &[T]) -> usize { let mut i = 0; while i < t.len() && !is(t.get(i), ';') { i = if matches!(t[i], P('(' | '{')) { skip(t, i) } else { i + 1 } } i.min(t.len()) }
/// Una expresión puede seguir en la línea siguiente si esa línea empieza con un punto o un operador.
fn kt_value(t: &[T], i: usize) -> usize {
    let mut e = until(t, lines(t, i), &[';', '<']);
    while is(t.get(e), '<') { e = until(t, e + 1, &[';', '<']) }
    let j = lines(t, e);
    if matches!(t.get(j), Some(P('.' | '?' | '&' | '|'))) { kt_value(t, j + 1) } else { e }
}

// ---------- Go ----------

fn go_vis(n: &str) -> Vis { if n.starts_with(|c: char| c.is_uppercase()) { Vis::Public } else { Vis::Private } }
/// Parámetros de Go: «a, b int» comparte el tipo y «(int, string)» no lleva nombres.
fn go_params(t: &[T]) -> Vec<Param> {
    let v: Vec<Vec<T>> = split(t, ',').into_iter().map(|p| p.iter().filter(|x| **x != N).cloned().collect()).collect();
    let named = |p: &[T]| p.len() > 1 && matches!(p[0], W(_)) && !is(p.get(1), '.') && !matches!(w(p.first()), "func" | "map" | "chan" | "interface" | "struct");
    if !v.iter().any(|p| named(p)) { return v.iter().enumerate().map(|(i, p)| Param { name: format!("arg{}", i + 1), ty: text(p) }).collect() }
    let mut out: Vec<Param> = vec![];
    let mut ty = String::new();
    for p in v.iter().rev() { if named(p) { ty = text(inn(&p, 1, usize::MAX)) } out.push(Param { name: w(p.first()).into(), ty: ty.clone() }) }
    out.reverse();
    out
}
fn go_ret(t: &[T]) -> String { let s = text(t); s.strip_prefix('(').and_then(|x| x.strip_suffix(')')).map(|x| x.to_string()).unwrap_or(s) }
pub fn go(src: &str) -> Vec<Found> {
    let t = lex(src, L::Go);
    let mut out: Vec<Found> = vec![];
    let mut ops: Vec<(String, Operation)> = vec![];
    let mut enums: Vec<String> = vec![];
    let mut consts: Vec<(String, String)> = vec![];
    let one = |t: &[T], out: &mut Vec<Found>, enums: &mut Vec<String>| -> usize {
        // Nombre [parámetros de tipo] struct | interface | otro tipo
        let name = w(t.first()).to_string();
        let mut i = 1;
        if is(t.get(1), '[') && !is(t.get(2), ']') { i = skip(t, 1) }
        let k = w(t.get(i)).to_string();
        if (k == "struct" || k == "interface") && is(t.get(i + 1), '{') {
            let e = skip(t, i + 1);
            let mut f = Found { name, kind: if k == "struct" { "Class" } else { "Interface" }, ..Default::default() };
            for l in rows(inn(&t, i + 2, e - 1)) {
                if k == "interface" {
                    if is(l.get(1), '(') { let z = skip(l, 1); oper(&mut f, Operation { name: w(l.first()).into(), params: go_params(inn(&l, 2, z - 1)), ret: go_ret(inn(&l, z, usize::MAX)), vis: Vis::Public, ..Default::default() }) } else { f.sup.push(last_word(l)) }
                    continue;
                }
                let l = if let Some(S(_)) = l.last() { inn(&l, 0, l.len() - 1) } else { l };
                // Un campo sin nombre es un tipo incluido: lo más parecido a una herencia.
                if l.len() == 1 || is(l.first(), '*') || (is(l.get(1), '.') && l.len() == 3) { f.sup.push(last_word(l)); continue }
                let mut n = 1;
                while is(l.get(n), ',') { n += 2 }
                let ty = text(inn(&l, n, usize::MAX));
                for x in l[..n].iter().step_by(2) { attr(&mut f, w(Some(x)), ty.clone(), go_vis(w(Some(x))), false, String::new()) }
            }
            out.push(f);
            return e;
        }
        if matches!(k.as_str(), "int" | "string" | "uint" | "uint8" | "int8" | "int16" | "int32" | "int64" | "byte" | "uint16" | "uint32" | "uint64") { enums.push(name) }
        until(t, i, &[])
    };
    let mut i = 0;
    while i < t.len() {
        match w(t.get(i)) {
            "type" if is(t.get(i + 1), '(') => { let e = skip(&t, i + 1); let mut j = lines(&t, i + 2); while j < e - 1 { j += one(inn(&t, j, e - 1), &mut out, &mut enums).max(1); j = lines(&t, j) } i = e }
            "type" => i += 1 + one(inn(&t, i + 1, usize::MAX), &mut out, &mut enums).max(1),
            "const" => {
                let e = if is(t.get(i + 1), '(') { skip(&t, i + 1) } else { until(&t, i, &[]) };
                let b = if is(t.get(i + 1), '(') { inn(&t, i + 2, e - 1) } else { inn(&t, i + 1, e) };
                let mut ty = String::new();
                for l in rows(b) { if let Some(W(s)) = l.get(1) { ty = s.clone() } else if l.len() > 1 { ty.clear() } consts.push((ty.clone(), w(l.first()).into())) }
                i = e;
            }
            "func" => {
                let mut own = String::new();
                i += 1;
                if is(t.get(i), '(') { let e = skip(&t, i); own = inn(&t, i + 1, e - 1).iter().take_while(|x| **x != P('[')).filter_map(|x| if let W(s) = x { Some(s.clone()) } else { None }).last().unwrap_or_default(); i = e }
                let name = w(t.get(i)).to_string();
                i += 1;
                if is(t.get(i), '[') { i = skip(&t, i) }
                if !is(t.get(i), '(') { continue }
                let e = skip(&t, i);
                let params = go_params(inn(&t, i + 1, e - 1));
                i = until(&t, e, &['{']);
                if !own.is_empty() { ops.push((own, Operation { vis: go_vis(&name), name, params, ret: go_ret(inn(&t, e, i)), ..Default::default() })) }
                if is(t.get(i), '{') { i = skip(&t, i) }
            }
            _ => i = if matches!(t[i], P('(' | '{')) { skip(&t, i) } else { i + 1 },
        }
    }
    for e in enums {
        let v: Vec<&String> = consts.iter().filter(|c| c.0 == e && c.1 != "_").map(|c| &c.1).collect();
        if v.is_empty() { continue }
        // Los valores suelen repetir el nombre del tipo por delante.
        let cut = v.iter().all(|x| x.len() > e.len() && x.starts_with(&e));
        let mut f = Found { name: e.clone(), kind: "Enumeration", ..Default::default() };
        for x in v { attr(&mut f, if cut { x[e.len()..].trim_start_matches('_') } else { x }, String::new(), Vis::Public, false, String::new()) }
        out.push(f);
    }
    for (o, p) in ops { if let Some(f) = out.iter_mut().find(|f| f.name == o) { oper(f, p) } }
    // En Go una clase cumple una interfaz con solo tener sus funciones.
    let faces: Vec<(String, Vec<String>)> = out.iter().filter(|f| f.kind == "Interface" && !f.ops.is_empty()).map(|f| (f.name.clone(), f.ops.iter().map(|o| o.name.clone()).collect())).collect();
    for f in out.iter_mut().filter(|f| f.kind == "Class") { for (n, v) in &faces { if !f.sup.contains(n) && v.iter().all(|x| f.ops.iter().any(|o| o.name == *x)) { f.sup.push(n.clone()) } } }
    out
}
/// Instrucciones separadas por saltos de línea o punto y coma.
fn rows(t: &[T]) -> Vec<&[T]> {
    let (mut v, mut i) = (vec![], 0);
    while i < t.len() { let e = until(t, i, &[';', '<']); let mut e = e; while is(t.get(e), '<') { e = until(t, e + 1, &[';', '<']) } if e > i { v.push(inn(&t, i, e)) } i = e + 1 }
    v
}

// ---------- Rust ----------

pub fn rust(src: &str) -> Vec<Found> {
    let mut out = vec![];
    let mut more = vec![];
    rs(&lex(src, L::Rust), &mut out, &mut more);
    for (own, face, ops) in more { if let Some(f) = out.iter_mut().find(|f: &&mut Found| f.name == own) { if !face.is_empty() && !f.sup.contains(&face) { f.sup.push(face) } for o in ops { oper(f, o) } } }
    out
}
type Impl = (String, String, Vec<Operation>);
fn rs_vis(t: &[T], i: &mut usize) -> Vis { if w(t.get(*i)) != "pub" { return Vis::Private } *i += 1; if is(t.get(*i), '(') { *i = skip(t, *i); Vis::Package } else { Vis::Public } }
fn rs_clean(t: &[T]) -> Vec<T> {
    // Sin atributos #[...] ni saltos de línea.
    let (mut o, mut i) = (vec![], 0);
    while i < t.len() { if is(t.get(i), '#') { i = skip(t, i + if is(t.get(i + 1), '!') { 2 } else { 1 }) } else { if t[i] != N { o.push(t[i].clone()) } i += 1 } }
    o
}
fn rs_fields(t: &[T], f: &mut Found, tuple: bool) {
    let t = rs_clean(t);
    for (n, p) in split(&t, ',').into_iter().enumerate() {
        let mut i = 0;
        let vis = rs_vis(p, &mut i);
        if tuple { attr(f, &format!("campo{}", n + 1), text(inn(&p, i, usize::MAX)), vis, false, String::new()) } else if is(p.get(i + 1), ':') { attr(f, w(p.get(i)), text(inn(&p, i + 2, usize::MAX)), vis, false, String::new()) }
    }
}
fn rs_fns(t: &[T], all: Option<Vis>) -> Vec<Operation> {
    let t = rs_clean(t);
    let (mut v, mut i, mut vis) = (vec![], 0, Vis::Private);
    while i < t.len() {
        match w(t.get(i)) {
            "pub" => vis = rs_vis(&t, &mut i),
            "fn" => {
                let name = w(t.get(i + 1)).to_string();
                i += 2;
                if is(t.get(i), '<') { i = skip(&t, i) }
                if !is(t.get(i), '(') { continue }
                let e = skip(&t, i);
                let ps = split(inn(&t, i + 1, e - 1), ',');
                let me = ps.first().is_some_and(|p| p.iter().any(|x| w(Some(x)) == "self"));
                let params = ps.into_iter().skip(me as usize).filter_map(|p| { let c = p.iter().position(|x| *x == P(':'))?; Some(Param { name: last_word(inn(&p, 0, c)), ty: text(inn(&p, c + 1, usize::MAX)) }) }).collect();
                i = e;
                let mut ret = String::new();
                if is(t.get(i), '-') { let s = i + 2; i = s; while i < t.len() && !matches!(t[i], P('{' | ';')) && w(t.get(i)) != "where" { i = if matches!(t[i], P('(' | '[' | '<')) { skip(&t, i) } else { i + 1 } } ret = text(inn(&t, s, i)) }
                while i < t.len() && !matches!(t[i], P('{' | ';')) { i += 1 }
                v.push(Operation { name, ret, params, vis: all.unwrap_or(vis), is_static: !me, ..Default::default() });
                vis = Vis::Private;
                i = skip(&t, i);
            }
            _ => { let end = matches!(t[i], P(';' | '{')); i = skip(&t, i); if end { vis = Vis::Private } }
        }
    }
    v
}
fn rs(t: &[T], out: &mut Vec<Found>, more: &mut Vec<Impl>) {
    let mut i = 0;
    while i < t.len() {
        let k = w(t.get(i)).to_string();
        let name = w(t.get(i + 1)).to_string();
        // Donde empieza el cuerpo, pasando genéricos y condiciones.
        let head = |mut j: usize, stop: &[char]| { while j < t.len() && !matches!(&t[j], P(c) if stop.contains(c)) { j = if is(t.get(j), '<') { skip(t, j) } else { j + 1 } } j };
        match k.as_str() {
            "struct" if !name.is_empty() => {
                let mut f = Found { name, kind: "Class", ..Default::default() };
                let b = head(i + 2, &['{', '(', ';']);
                i = skip(t, b);
                if b < t.len() && !is(t.get(b), ';') { rs_fields(inn(&t, b + 1, i - 1), &mut f, is(t.get(b), '(')) }
                out.push(f);
            }
            "enum" if !name.is_empty() => {
                let mut f = Found { name, kind: "Enumeration", ..Default::default() };
                let b = head(i + 2, &['{', ';']);
                i = skip(t, b);
                if b < t.len() { let c = rs_clean(inn(&t, b + 1, i - 1)); for p in split(&c, ',') { attr(&mut f, w(p.first()), String::new(), Vis::Public, false, String::new()) } }
                out.push(f);
            }
            "trait" if !name.is_empty() => {
                let b = head(i + 2, &['{', ';']);
                let c = i + 2 + inn(&t, i + 2, b).iter().position(|x| *x == P(':')).unwrap_or(b - i - 2);
                let sup = split(t.get(c + 1..b).unwrap_or(&[]), '+').into_iter().map(last_word).filter(|s| !s.is_empty()).collect();
                i = skip(t, b);
                out.push(Found { name, kind: "Interface", sup, ops: if b < t.len() { rs_fns(inn(&t, b + 1, i - 1), Some(Vis::Public)) } else { vec![] }, ..Default::default() });
            }
            "impl" => {
                let mut s = i + 1;
                if is(t.get(s), '<') { s = skip(t, s) }
                let b = head(s, &['{', ';']);
                let e = inn(&t, s, b).iter().position(|x| w(Some(x)) == "where").map(|x| s + x).unwrap_or(b);
                let f = inn(&t, s, e).iter().position(|x| w(Some(x)) == "for").map(|x| s + x);
                i = skip(t, b);
                if b < t.len() { more.push((last_word(inn(&t, f.map(|f| f + 1).unwrap_or(s), e)), f.map(|f| last_word(inn(&t, s, f))).unwrap_or_default(), rs_fns(inn(&t, b + 1, i - 1), f.map(|_| Vis::Public)))) }
            }
            "mod" if is(t.get(i + 2), '{') => { let e = skip(t, i + 2); if name != "tests" && name != "test" { rs(inn(&t, i + 3, e - 1), out, more) } i = e }
            _ => i = if matches!(t[i], P('(' | '{' | '[')) { skip(t, i) } else { i + 1 },
        }
    }
}

// ---------- Visual Basic ----------

pub fn basic(src: &str) -> Vec<Found> {
    let t = lex(src, L::Basic);
    let v: Vec<&[T]> = t.split(|x| *x == N).filter(|l| !l.is_empty()).collect();
    let low = |x: Option<&T>| w(x).to_lowercase();
    let find = |l: &[T], k: &str| l.iter().position(|x| w(Some(x)).eq_ignore_ascii_case(k));
    // «nombre As Tipo = valor»
    let decl = |l: &[T]| -> (String, String, String) {
        let q = l.iter().position(|x| *x == P('='));
        let e = q.unwrap_or(l.len());
        let ty = find(inn(&l, 0, e), "as").map(|a| { let mut s = a + 1; if low(l.get(s)) == "new" { s += 1 } text(inn(&l, s, e)) }).unwrap_or_default();
        let many = is(l.get(1), '(') && is(l.get(2), ')');
        (w(l.first()).trim_matches(['[', ']']).to_string(), if many { format!("{ty}()") } else { ty }, q.map(|q| text(inn(&l, q + 1, usize::MAX))).unwrap_or_default())
    };
    let mut out: Vec<Found> = vec![];
    let mut open: Vec<usize> = vec![];
    let mut i = 0;
    while i < v.len() {
        let mut l = v[i];
        i += 1;
        while is(l.first(), '<') { l = inn(&l, skip(l, 0), usize::MAX) }
        let (mut vis, mut stat, mut abst, mut plain) = (None, false, false, false);
        loop {
            match low(l.first()).as_str() {
                "public" => vis = Some(Vis::Public), "private" => vis = Some(Vis::Private), "protected" => vis = Some(Vis::Protected), "friend" => vis = Some(vis.unwrap_or(Vis::Package)),
                "shared" => stat = true, "mustinherit" | "mustoverride" => abst = true, "const" => { stat = true; plain = true } "dim" => { vis = Some(vis.unwrap_or(Vis::Private)); plain = true }
                "partial" | "notinheritable" | "overrides" | "overridable" | "notoverridable" | "overloads" | "shadows" | "readonly" | "writeonly" | "default" | "withevents" | "async" | "iterator" | "narrowing" | "widening" => {}
                _ => break,
            }
            l = inn(&l, 1, usize::MAX);
        }
        let k = low(l.first());
        let me = open.last().copied();
        match k.as_str() {
            "end" => { if matches!(low(l.get(1)).as_str(), "class" | "interface" | "enum" | "structure" | "module") { open.pop(); } }
            "class" | "interface" | "structure" | "module" | "enum" => { out.push(Found { name: w(l.get(1)).into(), kind: match k.as_str() { "interface" => "Interface", "enum" => "Enumeration", _ => "Class" }, abst, ..Default::default() }); open.push(out.len() - 1) }
            _ if me.is_none() => {}
            "inherits" | "implements" => { let s = split(inn(&l, 1, usize::MAX), ',').into_iter().map(last_word).collect::<Vec<_>>(); out[me.unwrap()].sup.extend(s) }
            _ if out[me.unwrap()].kind == "Enumeration" => attr(&mut out[me.unwrap()], w(l.first()), String::new(), Vis::Public, false, String::new()),
            "sub" | "function" | "operator" => {
                let f = &mut out[me.unwrap()];
                let name = w(l.get(1)).to_string();
                let b = l.iter().position(|x| *x == P('(')).unwrap_or(l.len());
                // Un tipo genérico «(Of T)» va antes de los parámetros.
                let b = if low(l.get(b + 1)) == "of" { skip(l, b) } else { b };
                let e = if is(l.get(b), '(') { skip(l, b) } else { b.min(l.len()) };
                let params = if e > b { split(inn(&l, b + 1, e - 1), ',').into_iter().map(|p| { let s = p.iter().position(|x| !matches!(w(Some(x)).to_lowercase().as_str(), "byval" | "byref" | "optional" | "paramarray")).unwrap_or(0); let d = decl(inn(&p, s, usize::MAX)); Param { name: d.0, ty: d.1 } }).collect() } else { vec![] };
                let ret = if low(l.get(e)) == "as" { let z = inn(&l, e, usize::MAX).iter().position(|x| matches!(w(Some(x)).to_lowercase().as_str(), "implements" | "handles")).map(|z| z + e).unwrap_or(l.len()); text(inn(&l, e + 1, z)) } else { String::new() };
                let face = f.kind == "Interface";
                if !name.eq_ignore_ascii_case("new") && k != "operator" { oper(f, Operation { name, ret, params, vis: vis.unwrap_or(Vis::Public), is_static: stat, is_abstract: abst, ..Default::default() }) }
                if !abst && !face { while i < v.len() && !(low(v[i].first()) == "end" && low(v[i].get(1)) == k) { i += 1 } i += 1 }
            }
            "property" => {
                let (n, mut ty, d) = decl(inn(&l, 1, usize::MAX));
                if let Some(p) = ty.to_lowercase().find(" implements ") { ty.truncate(p) }
                let f = &mut out[me.unwrap()];
                attr(f, &n, ty.trim_end_matches("()").to_string() + if ty.ends_with("()") && !is(l.get(2), '(') { "()" } else { "" }, vis.unwrap_or(Vis::Public), stat, d);
                // Una propiedad con Get y Set ocupa varias líneas.
                let next = v.get(i).map(|x| x.iter().map(|q| w(Some(q)).to_lowercase()).find(|q| !matches!(q.as_str(), "private" | "protected" | "friend" | "public")).unwrap_or_default()).unwrap_or_default();
                if f.kind != "Interface" && !abst && (next == "get" || next == "set") { while i < v.len() && !(low(v[i].first()) == "end" && low(v[i].get(1)) == "property") { i += 1 } i += 1 }
            }
            "event" | "delegate" | "declare" | "imports" | "option" | "namespace" | "custom" => {}
            _ if (vis.is_some() || plain || stat) && find(l, "as").or(l.iter().position(|x| *x == P('='))).is_some() => {
                let parts = split(l, ',');
                let ty = parts.last().map(|p| decl(p).1).unwrap_or_default();
                for p in parts { let d = decl(p); attr(&mut out[me.unwrap()], &d.0, if d.1.is_empty() { ty.clone() } else { d.1 }, vis.unwrap_or(Vis::Private), stat, d.2) }
            }
            _ => {}
        }
    }
    out
}

// ---------- Delphi ----------

pub fn pascal(files: &[&str]) -> Vec<Found> {
    let mut out: Vec<Found> = vec![];
    for s in files { pas(&lex(s, L::Pascal), &mut out) }
    // En Delphi los tipos llevan una T por delante; aquí se quita, y se vuelve a poner al generar.
    let short: Vec<(String, String)> = out.iter().filter(|f| { let mut c = f.name.chars(); c.next() == Some('T') && c.next().is_some_and(|c| c.is_uppercase()) }).map(|f| (f.name.clone(), f.name[1..].to_string())).collect();
    let fix = |s: &mut String| { if short.is_empty() { return } *s = text(&lex(s, L::Pascal).into_iter().map(|x| if let W(q) = &x { short.iter().find(|p| p.0.eq_ignore_ascii_case(q)).map(|p| W(p.1.clone())).unwrap_or(x) } else { x }).collect::<Vec<_>>()) };
    for f in &mut out {
        fix(&mut f.name);
        for s in &mut f.sup { fix(s) }
        for a in &mut f.attrs { fix(&mut a.ty) }
        for o in &mut f.ops { fix(&mut o.ret); for p in &mut o.params { fix(&mut p.ty) } }
    }
    out
}
fn pas(t: &[T], out: &mut Vec<Found>) {
    let t: Vec<T> = t.iter().filter(|x| **x != N).cloned().collect();
    let low = |i: usize| w(t.get(i)).to_lowercase();
    // Fin de la instrucción: punto y coma fuera de paréntesis.
    let stop = |mut i: usize| { while i < t.len() && !is(t.get(i), ';') { i = if matches!(t[i], P('(' | '[')) { skip(&t, i) } else { i + 1 } } i.min(t.len()) };
    let mut types = false;
    let mut i = 0;
    while i < t.len() {
        match low(i).as_str() { "implementation" => return, "type" => { types = true; i += 1; continue } "const" | "var" | "resourcestring" | "threadvar" => { types = false; i += 1; continue } _ => {} }
        if !types || !matches!(t.get(i), Some(W(_))) { i += 1; continue }
        let name = w(t.get(i)).to_string();
        let mut j = i + 1;
        if is(t.get(j), '<') { j = skip(&t, j) }
        if !is(t.get(j), '=') { i += 1; continue }
        j += 1;
        if low(j) == "packed" { j += 1 }
        let k = low(j);
        if is(t.get(j), '(') {
            let e = skip(&t, j);
            let mut f = Found { name, kind: "Enumeration", ..Default::default() };
            for v in split(inn(&t, j + 1, e - 1), ',') { attr(&mut f, w(v.first()), String::new(), Vis::Public, false, String::new()) }
            out.push(f);
            i = stop(e) + 1;
            continue;
        }
        if !matches!(k.as_str(), "class" | "interface" | "record" | "dispinterface") || low(j + 1) == "of" || is(t.get(j + 1), ';') { i = stop(j) + 1; continue }
        let mut f = Found { name, kind: if k.contains("interface") { "Interface" } else { "Class" }, ..Default::default() };
        j += 1;
        while matches!(low(j).as_str(), "abstract" | "sealed" | "helper") { if low(j) == "abstract" { f.abst = true } j += 1 }
        if is(t.get(j), '(') { let e = skip(&t, j); f.sup = split(inn(&t, j + 1, e - 1), ',').into_iter().map(last_word).collect(); j = e }
        if low(j) == "for" { j += 2 }
        if is(t.get(j), '[') { j = skip(&t, j) }
        if is(t.get(j), ';') { out.push(f); i = j + 1; continue }
        let (mut vis, mut stat, mut skip_type) = (Vis::Public, false, false);
        let mut hidden: Vec<String> = vec![];
        while j < t.len() && low(j) != "end" {
            match low(j).as_str() {
                "strict" | "var" => { j += 1; skip_type = false }
                "private" => { vis = Vis::Private; j += 1 } "protected" => { vis = Vis::Protected; j += 1 } "public" | "published" | "automated" => { vis = Vis::Public; j += 1 }
                "const" | "type" => { skip_type = true; j += 1 }
                "class" => { stat = true; j += 1 }
                "constructor" | "destructor" | "procedure" | "function" | "operator" => {
                    skip_type = false;
                    let kind = low(j);
                    let name = w(t.get(j + 1)).to_string();
                    j += 2;
                    if is(t.get(j), '<') { j = skip(&t, j) }
                    let mut params = vec![];
                    if is(t.get(j), '(') {
                        let e = skip(&t, j);
                        for g in split(inn(&t, j + 1, e - 1), ';') {
                            let c = g.iter().position(|x| *x == P(':')).unwrap_or(g.len());
                            let z = g.iter().position(|x| *x == P('=')).unwrap_or(g.len());
                            let ty = text(g.get(c + 1..z).unwrap_or(&[]));
                            for p in split(inn(&g, 0, c), ',') { params.push(Param { name: last_word(p), ty: ty.clone() }) }
                        }
                        j = e;
                    }
                    let mut ret = String::new();
                    let e = stop(j);
                    if is(t.get(j), ':') { ret = text(inn(&t, j + 1, e)) }
                    j = e + 1;
                    let mut abst = false;
                    while matches!(low(j).as_str(), "virtual" | "abstract" | "override" | "overload" | "dynamic" | "reintroduce" | "stdcall" | "cdecl" | "safecall" | "static" | "inline" | "final" | "deprecated" | "message" | "dispid") { if low(j) == "abstract" { abst = true } j = stop(j) + 1 }
                    if kind == "procedure" || kind == "function" { let a = abst && f.kind != "Interface"; oper(&mut f, Operation { name, ret, params, vis, is_static: stat, is_abstract: a, ..Default::default() }) }
                    stat = false;
                }
                "property" => {
                    let e = stop(j);
                    let name = w(t.get(j + 1)).to_string();
                    let mut c = j + 2;
                    if is(t.get(c), '[') { c = skip(&t, c) }
                    let z = (c..e).find(|q| matches!(low(*q).as_str(), "read" | "write" | "default" | "stored" | "index")).unwrap_or(e);
                    if is(t.get(c), ':') {
                        // El campo que guarda la propiedad es un detalle: se muestra solo la propiedad.
                        for q in c..e { if matches!(low(q).as_str(), "read" | "write") { hidden.push(low(q + 1)) } }
                        attr(&mut f, &name, text(inn(&t, c + 1, z)), vis, stat, String::new());
                    }
                    j = e + 1;
                    if low(j) == "default" { j = stop(j) + 1 }
                    stat = false;
                }
                _ => {
                    let e = stop(j);
                    let c = (j..e).find(|q| is(t.get(*q), ':'));
                    if let (Some(c), false) = (c, skip_type) { let ty = text(inn(&t, c + 1, e)); for p in split(inn(&t, j, c), ',') { attr(&mut f, w(p.first()), ty.clone(), vis, stat, String::new()) } }
                    j = e + 1;
                    stat = false;
                }
            }
        }
        f.attrs.retain(|a| !hidden.contains(&a.name.to_lowercase()));
        out.push(f);
        i = stop(j) + 1;
    }
}
