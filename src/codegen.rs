//! Generación e importación de código fuente y de esquemas de base de datos.
use crate::kinds;
use crate::model::*;
use std::collections::HashMap;
use std::fmt::Write;

pub const LANGS: &[(&str, &str)] = &[("Java", "java"), ("C#", "cs"), ("C++", "h"), ("Python", "py"), ("TypeScript", "ts"), ("JavaScript", "js"), ("PHP", "php"), ("Go", "go"), ("Rust", "rs"), ("Kotlin", "kt"), ("Visual Basic", "vb"), ("Delphi", "pas")];
pub const DBS: &[&str] = &["PostgreSQL", "MySQL", "SQL Server", "SQLite", "Oracle"];

pub fn is_code(e: &Element) -> bool {
    matches!(e.kind.as_str(), "Class" | "Interface" | "Enumeration" | "DataType" | "Block" | "EntityClass" | "ControlClass" | "BoundaryClass")
}
pub fn ext(lang: &str) -> &'static str {
    LANGS.iter().find(|l| l.0 == lang).map(|l| l.1).unwrap_or("txt")
}
/// Nombre válido como identificador.
pub fn ident(s: &str) -> String {
    let mut o = String::new();
    let mut up = false;
    for c in s.trim().chars() {
        if c.is_alphanumeric() || c == '_' { if up { o.extend(c.to_uppercase()) } else { o.push(c) } up = false } else { up = !o.is_empty() }
    }
    if o.is_empty() { "SinNombre".into() } else if o.starts_with(|c: char| c.is_ascii_digit()) { format!("_{o}") } else { o }
}
pub fn snake(s: &str) -> String {
    let mut o = String::new();
    let mut low = false;
    for c in ident(s).chars() {
        if c.is_uppercase() && low { o.push('_') }
        low = c.is_lowercase() || c.is_ascii_digit();
        o.extend(c.to_lowercase());
    }
    o
}
pub fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Traduce un tipo neutro al lenguaje. Lo desconocido se deja igual: suele ser otra clase.
pub fn ty(lang: &str, t: &str) -> String {
    let t = t.trim();
    if let Some(inner) = t.strip_suffix("[]").or_else(|| t.strip_prefix("List<").and_then(|x| x.strip_suffix('>'))) {
        let i = ty(lang, inner);
        return match lang { "Java" => format!("List<{}>", boxed(&i)), "C#" | "Kotlin" => format!("List<{i}>"), "C++" => format!("std::vector<{i}>"), "Python" => format!("list[{i}]"), "TypeScript" => format!("{i}[]"), "Go" => format!("[]{i}"), "Rust" => format!("Vec<{i}>"), "PHP" => "array".into(), "Visual Basic" => format!("List(Of {i})"), "Delphi" => format!("TArray<{i}>"), _ => i };
    }
    let k = match t.to_lowercase().as_str() {
        "string" | "str" | "texto" | "text" => 0,
        "integer" | "int" | "entero" | "int32" | "i32" | "number" => 1,
        "long" | "int64" | "i64" => 2,
        "decimal" | "bigdecimal" | "money" => 3,
        "double" | "float" | "real" | "f64" => 4,
        "boolean" | "bool" | "booleano" => 5,
        "date" | "fecha" | "datetime" | "localdate" => 6,
        "" | "void" => 7,
        _ => return ident_type(t),
    };
    let row: [&str; 8] = match lang {
        "Java" => ["String", "int", "long", "BigDecimal", "double", "boolean", "LocalDate", "void"],
        "C#" => ["string", "int", "long", "decimal", "double", "bool", "DateTime", "void"],
        "C++" => ["std::string", "int", "long long", "double", "double", "bool", "std::string", "void"],
        "Python" => ["str", "int", "int", "Decimal", "float", "bool", "date", "None"],
        "TypeScript" => ["string", "number", "number", "number", "number", "boolean", "Date", "void"],
        "PHP" => ["string", "int", "int", "float", "float", "bool", "\\DateTime", "void"],
        "Go" => ["string", "int", "int64", "float64", "float64", "bool", "time.Time", ""],
        "Rust" => ["String", "i32", "i64", "f64", "f64", "bool", "String", "()"],
        "Kotlin" => ["String", "Int", "Long", "BigDecimal", "Double", "Boolean", "LocalDate", "Unit"],
        "Visual Basic" => ["String", "Integer", "Long", "Decimal", "Double", "Boolean", "Date", ""],
        "Delphi" => ["string", "Integer", "Int64", "Currency", "Double", "Boolean", "TDate", ""],
        _ => ["", "", "", "", "", "", "", ""],
    };
    row[k].to_string()
}
fn ident_type(t: &str) -> String {
    t.chars().filter(|c| c.is_alphanumeric() || "_<>,.[] :*&?".contains(*c)).collect()
}
fn boxed(t: &str) -> String {
    match t { "int" => "Integer", "long" => "Long", "double" => "Double", "boolean" => "Boolean", x => x }.into()
}
fn comment(o: &mut String, lang: &str, ind: &str, text: &str) {
    if text.trim().is_empty() { return }
    let p = match lang { "Python" => "#", "Visual Basic" => "'''", "Rust" => "///", _ => "//" };
    for l in text.lines() { let _ = writeln!(o, "{ind}{p} {l}"); }
}
fn is_many(m: &str) -> bool { m.contains('*') || m.ends_with("n") }

pub struct Field { pub name: String, pub ty: String, pub vis: Vis, pub stat: bool, pub def: String, pub notes: String }

/// Atributos propios más los que nacen de asociaciones, agregaciones y composiciones.
pub fn fields(m: &Model, e: &Element) -> Vec<Field> {
    let mut v: Vec<Field> = e.attrs.iter().map(|a| Field { name: ident(&a.name), ty: a.ty.clone(), vis: a.vis, stat: a.is_static, def: a.default.clone(), notes: a.notes.clone() }).collect();
    let mut push = |id: Id, role: &str, mult: &str| {
        let Some(t) = m.el(id).filter(|t| is_code(t)) else { return };
        let tn = ident(&t.name);
        let base = { let mut c = tn.chars(); c.next().map(|f| f.to_lowercase().collect::<String>() + c.as_str()).unwrap_or_default() };
        let many = is_many(mult);
        let name = if !role.is_empty() { ident(role) } else if many { format!("{base}s") } else { base };
        if v.iter().all(|f| f.name != name) { v.push(Field { name, ty: if many { format!("{tn}[]") } else { tn }, vis: Vis::Private, stat: false, def: String::new(), notes: String::new() }) }
    };
    for c in m.connectors.values().filter(|c| c.src != c.dst) {
        match c.kind.as_str() {
            "Association" | "DirectedAssociation" if c.src == e.id => push(c.dst, &c.dst_role, &c.dst_mult),
            // El rombo está en el destino: el todo guarda sus partes.
            "Aggregation" | "Composition" if c.dst == e.id => push(c.src, &c.src_role, &c.src_mult),
            _ => {}
        }
    }
    v
}

pub fn generate(m: &Model, e: &Element, lang: &str) -> String {
    let mut o = String::new();
    let name = ident(&e.name);
    let sup: Vec<String> = m.parents_by(e.id, "Generalization").iter().map(|i| ident(&m.name_of(*i))).collect();
    let imp: Vec<String> = m.parents_by(e.id, "Realization").iter().filter(|i| m.el(**i).is_some_and(|x| x.kind == "Interface")).map(|i| ident(&m.name_of(*i))).collect();
    let iface = e.kind == "Interface";
    let en = e.kind == "Enumeration";
    let fs = if en { vec![] } else { fields(m, e) };
    let vals: Vec<String> = e.attrs.iter().map(|a| ident(&a.name)).collect();
    let pkg = ident(&m.name_of(m.package_of(e.id)));
    let v3 = |v: Vis| match v { Vis::Public => "public", Vis::Private => "private", Vis::Protected => "protected", Vis::Package => "" };
    let sp = |s: &str| if s.is_empty() { String::new() } else { format!("{s} ") };
    let params = |op: &Operation, f: &dyn Fn(&str, String) -> String| op.params.iter().map(|p| f(&ident(&p.name), ty(lang, if p.ty.is_empty() { "String" } else { &p.ty }))).collect::<Vec<_>>().join(", ");
    let types: Vec<String> = fs.iter().map(|f| ty(lang, &f.ty)).chain(e.ops.iter().flat_map(|p| p.params.iter().map(|q| ty(lang, &q.ty)).chain([ty(lang, &p.ret)]))).collect();
    let uses = |t: &str| types.iter().any(|x| x.contains(t));
    match lang {
        "Java" => {
            let _ = writeln!(o, "package {};\n", snake(&pkg));
            for (t, i) in [("BigDecimal", "java.math.BigDecimal"), ("LocalDate", "java.time.LocalDate"), ("List<", "java.util.List")] { if uses(t) { let _ = writeln!(o, "import {i};"); } }
            if o.contains("import") { o.push('\n') }
            comment(&mut o, lang, "", &e.notes);
            if en { let _ = writeln!(o, "public enum {name} {{\n    {}\n}}", vals.join(",\n    ")); return o }
            let ext = if iface { let a: Vec<_> = sup.iter().chain(&imp).cloned().collect(); if a.is_empty() { String::new() } else { format!(" extends {}", a.join(", ")) } } else {
                format!("{}{}", sup.first().map(|s| format!(" extends {s}")).unwrap_or_default(), if imp.is_empty() { String::new() } else { format!(" implements {}", imp.join(", ")) }) };
            let _ = writeln!(o, "public {}{} {name}{ext} {{", if e.is_abstract && !iface { "abstract " } else { "" }, if iface { "interface" } else { "class" });
            for f in &fs { comment(&mut o, lang, "    ", &f.notes); let _ = writeln!(o, "    {}{}{} {}{};", sp(v3(f.vis)), if f.stat { "static " } else { "" }, ty(lang, if f.ty.is_empty() { "String" } else { &f.ty }), f.name, if f.def.is_empty() { String::new() } else { format!(" = {}", f.def) }); }
            for p in &e.ops {
                o.push('\n');
                comment(&mut o, lang, "    ", &p.notes);
                let sig = format!("{} {}({})", ty(lang, &p.ret), ident(&p.name), params(p, &|n, t| format!("{t} {n}")));
                if iface { let _ = writeln!(o, "    {sig};"); }
                else if p.is_abstract { let _ = writeln!(o, "    {}abstract {sig};", sp(v3(p.vis))); }
                else { let _ = writeln!(o, "    {}{}{sig} {{\n        throw new UnsupportedOperationException();\n    }}", sp(v3(p.vis)), if p.is_static { "static " } else { "" }); }
            }
            for f in fs.iter().filter(|f| f.vis == Vis::Private && !f.stat && !iface) {
                let (t, n) = (ty(lang, if f.ty.is_empty() { "String" } else { &f.ty }), &f.name);
                let _ = write!(o, "\n    public {t} get{0}() {{\n        return {n};\n    }}\n\n    public void set{0}({t} {n}) {{\n        this.{n} = {n};\n    }}\n", cap(n));
            }
            o.push_str("}\n");
        }
        "C#" => {
            o.push_str("using System;\nusing System.Collections.Generic;\n\n");
            let _ = writeln!(o, "namespace {}\n{{", cap(&pkg));
            comment(&mut o, lang, "    ", &e.notes);
            if en { let _ = writeln!(o, "    public enum {name}\n    {{\n        {}\n    }}\n}}", vals.join(",\n        ")); return o }
            let all: Vec<_> = sup.iter().chain(&imp).cloned().collect();
            let _ = writeln!(o, "    public {}{} {name}{}\n    {{", if e.is_abstract && !iface { "abstract " } else { "" }, if iface { "interface" } else { "class" }, if all.is_empty() { String::new() } else { format!(" : {}", all.join(", ")) });
            for f in &fs { let _ = writeln!(o, "        public {}{} {} {{ get; set; }}{}", if f.stat { "static " } else { "" }, ty(lang, if f.ty.is_empty() { "string" } else { &f.ty }), cap(&f.name), if f.def.is_empty() { String::new() } else { format!(" = {};", f.def) }); }
            for p in &e.ops {
                let sig = format!("{} {}({})", ty(lang, &p.ret), cap(&ident(&p.name)), params(p, &|n, t| format!("{t} {n}")));
                let v = match p.vis { Vis::Package => "internal", x => v3(x) };
                if iface { let _ = writeln!(o, "        {sig};"); }
                else if p.is_abstract { let _ = writeln!(o, "\n        {v} abstract {sig};"); }
                else { let _ = writeln!(o, "\n        {v} {}{sig}\n        {{\n            throw new NotImplementedException();\n        }}", if p.is_static { "static " } else { "" }); }
            }
            o.push_str("    }\n}\n");
        }
        "C++" => {
            o.push_str("#pragma once\n#include <string>\n#include <vector>\n");
            for s in sup.iter().chain(&imp) { let _ = writeln!(o, "#include \"{s}.h\""); }
            o.push('\n');
            comment(&mut o, lang, "", &e.notes);
            if en { let _ = writeln!(o, "enum class {name} {{\n    {}\n}};", vals.join(",\n    ")); return o }
            let all: Vec<_> = sup.iter().chain(&imp).map(|s| format!("public {s}")).collect();
            let _ = writeln!(o, "class {name}{} {{", if all.is_empty() { String::new() } else { format!(" : {}", all.join(", ")) });
            let _ = writeln!(o, "public:\n    virtual ~{name}() = default;");
            for (v, t) in [(Vis::Public, "public"), (Vis::Protected, "protected"), (Vis::Private, "private")] {
                let ops: Vec<_> = e.ops.iter().filter(|p| p.vis == v || (v == Vis::Public && p.vis == Vis::Package)).collect();
                let fl: Vec<_> = fs.iter().filter(|f| f.vis == v || (v == Vis::Public && f.vis == Vis::Package)).collect();
                if ops.is_empty() && fl.is_empty() { continue }
                if v != Vis::Public { let _ = writeln!(o, "\n{t}:"); }
                for p in ops { let _ = writeln!(o, "    {}{} {}({}){};", if p.is_static { "static " } else if iface || p.is_abstract { "virtual " } else { "" }, ty(lang, &p.ret), ident(&p.name), params(p, &|n, t| format!("{t} {n}")), if iface || p.is_abstract { " = 0" } else { "" }); }
                for f in fl { let _ = writeln!(o, "    {}{} {}{};", if f.stat { "static " } else { "" }, ty(lang, if f.ty.is_empty() { "String" } else { &f.ty }), f.name, if f.def.is_empty() || f.stat { String::new() } else { format!(" = {}", f.def) }); }
            }
            o.push_str("};\n");
        }
        "Python" => {
            o.push_str("from __future__ import annotations\n");
            if en { o.push_str("from enum import Enum, auto\n") }
            if e.is_abstract || iface { o.push_str("from abc import ABC, abstractmethod\n") }
            if uses("Decimal") { o.push_str("from decimal import Decimal\n") }
            if types.iter().any(|t| t == "date") { o.push_str("from datetime import date\n") }
            for s in sup.iter().chain(&imp) { let _ = writeln!(o, "from {} import {s}", snake(s)); }
            o.push_str("\n\n");
            let mut base: Vec<String> = sup.iter().chain(&imp).cloned().collect();
            if en { base = vec!["Enum".into()] } else if (e.is_abstract || iface) && base.is_empty() { base.push("ABC".into()) }
            let _ = writeln!(o, "class {name}{}:", if base.is_empty() { String::new() } else { format!("({})", base.join(", ")) });
            if !e.notes.is_empty() { let _ = writeln!(o, "    \"\"\"{}\"\"\"\n", e.notes.replace('"', "'")); }
            if en { for v in &vals { let _ = writeln!(o, "    {} = auto()", snake(v).to_uppercase()); } if vals.is_empty() { o.push_str("    pass\n") } return o }
            for f in fs.iter().filter(|f| f.stat) { let _ = writeln!(o, "    {}: {} = {}", snake(&f.name), ty(lang, &f.ty), if f.def.is_empty() { "None" } else { &f.def }); }
            let inst: Vec<_> = fs.iter().filter(|f| !f.stat).collect();
            if !inst.is_empty() {
                o.push_str("    def __init__(self) -> None:\n");
                if !sup.is_empty() { o.push_str("        super().__init__()\n") }
                for f in inst {
                    let pre = match f.vis { Vis::Private => "_", _ => "" };
                    let t = ty(lang, if f.ty.is_empty() { "String" } else { &f.ty });
                    if t.starts_with("list[") { let _ = writeln!(o, "        self.{pre}{}: {t} = []", snake(&f.name)); }
                    else { let _ = writeln!(o, "        self.{pre}{}: {t} | None = {}", snake(&f.name), if f.def.is_empty() { "None" } else { &f.def }); }
                }
            }
            for p in &e.ops {
                o.push('\n');
                if p.is_static { o.push_str("    @staticmethod\n") } else if p.is_abstract || iface { o.push_str("    @abstractmethod\n") }
                let ps = params(p, &|n, t| format!("{}: {t}", snake(n)));
                let s = if p.is_static { ps } else if ps.is_empty() { "self".into() } else { format!("self, {ps}") };
                let _ = writeln!(o, "    def {}({s}) -> {}:\n        raise NotImplementedError", snake(&p.name), ty(lang, &p.ret));
            }
            if fs.is_empty() && e.ops.is_empty() { o.push_str("    pass\n") }
        }
        "TypeScript" | "JavaScript" => {
            let ts = lang == "TypeScript";
            comment(&mut o, lang, "", &e.notes);
            if en {
                if ts { let _ = writeln!(o, "export enum {name} {{\n  {}\n}}", vals.iter().map(|v| format!("{v} = \"{v}\"")).collect::<Vec<_>>().join(",\n  ")); }
                else { let _ = writeln!(o, "export const {name} = Object.freeze({{\n  {}\n}});", vals.iter().map(|v| format!("{v}: \"{v}\"")).collect::<Vec<_>>().join(",\n  ")); }
                return o;
            }
            let ext = if iface { let a: Vec<_> = sup.iter().chain(&imp).cloned().collect(); if a.is_empty() || !ts { String::new() } else { format!(" extends {}", a.join(", ")) } } else {
                format!("{}{}", sup.first().map(|s| format!(" extends {s}")).unwrap_or_default(), if imp.is_empty() || !ts { String::new() } else { format!(" implements {}", imp.join(", ")) }) };
            let _ = writeln!(o, "export {}{} {name}{ext} {{", if e.is_abstract && !iface && ts { "abstract " } else { "" }, if iface && ts { "interface" } else { "class" });
            for f in &fs {
                if ts { let _ = writeln!(o, "  {}{}{}{}: {}{};", if iface { String::new() } else { sp(v3(f.vis)) }, if f.stat { "static " } else { "" }, f.name, if f.def.is_empty() && !iface { "!" } else { "" }, ty(lang, if f.ty.is_empty() { "String" } else { &f.ty }), if f.def.is_empty() || iface { String::new() } else { format!(" = {}", f.def) }); }
                else { let _ = writeln!(o, "  {}{}{};", if f.stat { "static " } else { "" }, f.name, if f.def.is_empty() { " = null".into() } else { format!(" = {}", f.def) }); }
            }
            for p in &e.ops {
                if ts {
                    let sig = format!("{}({}): {}", ident(&p.name), params(p, &|n, t| format!("{n}: {t}")), ty(lang, &p.ret));
                    if iface { let _ = writeln!(o, "  {sig};"); }
                    else if p.is_abstract { let _ = writeln!(o, "\n  {}abstract {sig};", sp(v3(p.vis))); }
                    else { let _ = writeln!(o, "\n  {}{}{sig} {{\n    throw new Error(\"Sin implementar\");\n  }}", sp(v3(p.vis)), if p.is_static { "static " } else { "" }); }
                } else { let _ = writeln!(o, "\n  {}{}({}) {{\n    throw new Error(\"Sin implementar\");\n  }}", if p.is_static { "static " } else { "" }, ident(&p.name), params(p, &|n, _| n.to_string())); }
            }
            o.push_str("}\n");
        }
        "PHP" => {
            let _ = writeln!(o, "<?php\n\nnamespace {};\n", cap(&pkg));
            comment(&mut o, lang, "", &e.notes);
            if en { let _ = writeln!(o, "enum {name}\n{{"); for v in &vals { let _ = writeln!(o, "    case {v};"); } o.push_str("}\n"); return o }
            let _ = writeln!(o, "{}{} {name}{}{}\n{{", if e.is_abstract && !iface { "abstract " } else { "" }, if iface { "interface" } else { "class" }, sup.first().map(|s| format!(" extends {s}")).unwrap_or_default(), if imp.is_empty() { String::new() } else { format!(" {} {}", if iface { "extends" } else { "implements" }, imp.join(", ")) });
            if !iface { for f in &fs { let _ = writeln!(o, "    {}{}{} ${}{};", sp(if f.vis == Vis::Package { "public" } else { v3(f.vis) }), if f.stat { "static " } else { "" }, ty(lang, if f.ty.is_empty() { "String" } else { &f.ty }), f.name, if f.def.is_empty() { String::new() } else { format!(" = {}", f.def) }); } }
            for p in &e.ops {
                let sig = format!("function {}({}): {}", ident(&p.name), params(p, &|n, t| format!("{t} ${n}")), ty(lang, &p.ret));
                let v = if p.vis == Vis::Package { "public" } else { v3(p.vis) };
                if iface { let _ = writeln!(o, "    public {sig};"); } else if p.is_abstract { let _ = writeln!(o, "    abstract {v} {sig};"); }
                else { let _ = writeln!(o, "\n    {v} {}{sig}\n    {{\n        throw new \\LogicException('Sin implementar');\n    }}", if p.is_static { "static " } else { "" }); }
            }
            o.push_str("}\n");
        }
        "Go" => {
            let _ = writeln!(o, "package {}\n", snake(&pkg).replace('_', ""));
            if uses("time.Time") { o.push_str("import \"time\"\n\n") }
            comment(&mut o, lang, "", &e.notes);
            let gt = |t: &str| { let x = ty(lang, t); if m.elements.values().any(|k| k.kind == "Class" && ident(&k.name) == x) { format!("*{x}") } else { x } };
            if en { let _ = writeln!(o, "type {name} int\n\nconst ("); for (i, v) in vals.iter().enumerate() { let _ = writeln!(o, "\t{name}{v}{}", if i == 0 { format!(" {name} = iota") } else { String::new() }); } o.push_str(")\n"); return o }
            if iface { let _ = writeln!(o, "type {name} interface {{"); for p in &e.ops { let _ = writeln!(o, "\t{}({}) {}", cap(&ident(&p.name)), params(p, &|n, t| format!("{n} {t}")), gt(&p.ret)); } o.push_str("}\n"); return o }
            let _ = writeln!(o, "type {name} struct {{");
            for s in &sup { let _ = writeln!(o, "\t{s}"); }
            for f in &fs { let _ = writeln!(o, "\t{} {}", if f.vis == Vis::Private { f.name.clone() } else { cap(&f.name) }, gt(if f.ty.is_empty() { "String" } else { &f.ty })); }
            o.push_str("}\n");
            for p in &e.ops { let r = gt(&p.ret); let _ = writeln!(o, "\nfunc (s *{name}) {}({}) {}{{\n\tpanic(\"sin implementar\")\n}}", if p.vis == Vis::Private { ident(&p.name) } else { cap(&ident(&p.name)) }, params(p, &|n, t| format!("{n} {t}")), sp(&r)); }
        }
        "Rust" => {
            comment(&mut o, lang, "", &e.notes);
            if en { let _ = writeln!(o, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub enum {name} {{"); for v in &vals { let _ = writeln!(o, "    {},", cap(v)); } o.push_str("}\n"); return o }
            let sig = |p: &Operation| { let ps = params(p, &|n, t| format!("{}: {t}", snake(n))); let r = ty(lang, &p.ret); format!("fn {}({}{}){}", snake(&p.name), if p.is_static { "" } else if ps.is_empty() { "&mut self" } else { "&mut self, " }, ps, if r == "()" { String::new() } else { format!(" -> {r}") }) };
            if iface { let _ = writeln!(o, "pub trait {name} {{"); for p in &e.ops { let _ = writeln!(o, "    {};", sig(p)); } o.push_str("}\n"); return o }
            let _ = writeln!(o, "#[derive(Debug, Clone)]\npub struct {name} {{");
            for s in &sup { let _ = writeln!(o, "    pub {}: {s},", snake(s)); }
            for f in &fs { let _ = writeln!(o, "    {}{}: {},", if f.vis == Vis::Private { "" } else { "pub " }, snake(&f.name), ty(lang, if f.ty.is_empty() { "String" } else { &f.ty })); }
            o.push_str("}\n");
            let from: Vec<(String, String)> = m.parents_by(e.id, "Realization").iter().filter_map(|i| m.el(*i)).flat_map(|t| t.ops.iter().map(|p| (p.name.clone(), ident(&t.name))).collect::<Vec<_>>()).collect();
            let own: Vec<_> = e.ops.iter().filter(|p| !from.iter().any(|f| f.0 == p.name)).collect();
            if !own.is_empty() { let _ = writeln!(o, "\nimpl {name} {{"); for p in own { let _ = writeln!(o, "    {}{} {{\n        todo!()\n    }}", if p.vis == Vis::Private { "" } else { "pub " }, sig(p)); } o.push_str("}\n") }
            for t in &imp {
                let _ = writeln!(o, "\nimpl {t} for {name} {{");
                if let Some(i) = m.elements.values().find(|x| x.kind == "Interface" && ident(&x.name) == *t) { for p in &i.ops { let _ = writeln!(o, "    {} {{\n        todo!()\n    }}", sig(p)); } }
                o.push_str("}\n");
            }
        }
        "Kotlin" => {
            let _ = writeln!(o, "package {}\n", snake(&pkg));
            if uses("BigDecimal") { o.push_str("import java.math.BigDecimal\n") }
            if uses("LocalDate") { o.push_str("import java.time.LocalDate\n") }
            comment(&mut o, lang, "", &e.notes);
            if en { let _ = writeln!(o, "enum class {name} {{\n    {}\n}}", vals.join(",\n    ")); return o }
            let all: Vec<String> = sup.iter().map(|s| if iface { s.clone() } else { format!("{s}()") }).chain(imp.iter().cloned()).collect();
            let _ = writeln!(o, "{} {name}{} {{", if iface { "interface" } else if e.is_abstract { "abstract class" } else { "open class" }, if all.is_empty() { String::new() } else { format!(" : {}", all.join(", ")) });
            for f in &fs { let t = ty(lang, if f.ty.is_empty() { "String" } else { &f.ty }); let v = if f.vis == Vis::Package { "internal" } else { v3(f.vis) }; let _ = writeln!(o, "    {v} var {}: {}", f.name, if iface { t } else if t.starts_with("List<") { format!("{t} = emptyList()") } else { format!("{t}? = {}", if f.def.is_empty() { "null" } else { &f.def }) }); }
            let from: Vec<String> = m.parents_by(e.id, "Realization").iter().filter_map(|i| m.el(*i)).flat_map(|t| t.ops.iter().map(|p| p.name.clone())).collect();
            for p in &e.ops { let sig = format!("fun {}({}): {}", ident(&p.name), params(p, &|n, t| format!("{n}: {t}")), ty(lang, &p.ret)); if iface { let _ = writeln!(o, "    {sig}"); } else if p.is_abstract { let _ = writeln!(o, "    abstract {sig}"); } else { let _ = writeln!(o, "\n    {}{sig} {{\n        TODO()\n    }}", if from.contains(&p.name) { "override " } else { "" }); } }
            o.push_str("}\n");
        }
        "Visual Basic" => {
            comment(&mut o, lang, "", &e.notes);
            if en { let _ = writeln!(o, "Public Enum {name}\n    {}\nEnd Enum", vals.join("\n    ")); return o }
            let w = if iface { "Interface" } else { "Class" };
            let _ = writeln!(o, "Public {}{w} {name}", if e.is_abstract && !iface { "MustInherit " } else { "" });
            if let Some(s) = sup.first() { let _ = writeln!(o, "    Inherits {s}"); }
            if !imp.is_empty() { let _ = writeln!(o, "    Implements {}", imp.join(", ")); }
            for f in &fs { let _ = writeln!(o, "    Public Property {} As {}", cap(&f.name), ty(lang, if f.ty.is_empty() { "String" } else { &f.ty })); }
            for p in &e.ops {
                let r = ty(lang, &p.ret);
                let kw = if r.is_empty() { "Sub" } else { "Function" };
                let v = match p.vis { Vis::Package => "Friend", Vis::Private => "Private", Vis::Protected => "Protected", _ => "Public" };
                let sig = format!("{kw} {}({}){}", cap(&ident(&p.name)), params(p, &|n, t| format!("{n} As {t}")), if r.is_empty() { String::new() } else { format!(" As {r}") });
                let im = m.parents_by(e.id, "Realization").iter().filter_map(|i| m.el(*i)).find(|t| t.ops.iter().any(|q| q.name == p.name)).map(|t| format!(" Implements {}.{}", ident(&t.name), cap(&ident(&p.name)))).unwrap_or_default();
                if iface { let _ = writeln!(o, "    {sig}"); } else if p.is_abstract { let _ = writeln!(o, "    {v} MustOverride {sig}"); } else { let _ = writeln!(o, "\n    {v} {sig}{im}\n        Throw New NotImplementedException()\n    End {kw}"); }
            }
            let _ = writeln!(o, "End {w}");
        }
        _ => {
            let _ = writeln!(o, "unit {name};\n\ninterface\n\ntype");
            if en { let _ = writeln!(o, "  T{name} = ({});\n\nimplementation\n\nend.", vals.join(", ")); return o }
            let base = sup.iter().chain(&imp).map(|s| format!("T{s}")).collect::<Vec<_>>().join(", ");
            let _ = writeln!(o, "  T{name} = {}{}", if iface { "interface" } else { "class" }, if base.is_empty() { String::new() } else { format!("({base})") });
            let sig = |p: &Operation, own: &str| { let r = ty(lang, &p.ret); let ps = p.params.iter().map(|q| format!("{}: {}", ident(&q.name), ty(lang, &q.ty))).collect::<Vec<_>>().join("; "); format!("{} {own}{}({ps}){};", if r.is_empty() { "procedure" } else { "function" }, cap(&ident(&p.name)), if r.is_empty() { String::new() } else { format!(": {r}") }) };
            if !iface { o.push_str("  private\n"); for f in &fs { let _ = writeln!(o, "    F{}: {};", cap(&f.name), ty(lang, if f.ty.is_empty() { "String" } else { &f.ty })); } o.push_str("  public\n") }
            for p in &e.ops { let _ = writeln!(o, "    {}{}", sig(p, ""), if p.is_abstract { " virtual; abstract;" } else { "" }); }
            if !iface { for f in &fs { let c = cap(&f.name); let _ = writeln!(o, "    property {c}: {} read F{c} write F{c};", ty(lang, if f.ty.is_empty() { "String" } else { &f.ty })); } }
            o.push_str("  end;\n\nimplementation\n");
            if !iface { for p in e.ops.iter().filter(|p| !p.is_abstract) { let _ = writeln!(o, "\n{}\nbegin\n  raise Exception.Create('Sin implementar');\nend;", sig(p, &format!("T{name}."))); } }
            o.push_str("\nend.\n");
        }
    }
    o
}

// ---------- Base de datos ----------

pub fn sql_type(db: &str, t: &str) -> String {
    let u = t.trim().to_uppercase();
    let (base, arg) = match u.split_once('(') { Some((b, a)) => (b.trim().to_string(), format!("({a}")), None => (u.clone(), String::new()) };
    let len = |d: &str| if arg.is_empty() { d.to_string() } else { arg.clone() };
    match (db, base.as_str()) {
        (_, "") => sql_type(db, "VARCHAR(100)"),
        ("Oracle", "VARCHAR" | "STRING") => format!("VARCHAR2{}", len("(255)")),
        ("Oracle", "INTEGER" | "INT" | "BIGINT") => "NUMBER(19)".into(),
        ("Oracle", "TEXT") => "CLOB".into(),
        ("Oracle", "BOOLEAN") => "NUMBER(1)".into(),
        ("Oracle", "DECIMAL") => format!("NUMBER{}", len("(18,2)")),
        ("SQL Server", "VARCHAR" | "STRING") => format!("NVARCHAR{}", len("(255)")),
        ("SQL Server", "TEXT") => "NVARCHAR(MAX)".into(),
        ("SQL Server", "BOOLEAN") => "BIT".into(),
        ("SQL Server", "TIMESTAMP") => "DATETIME2".into(),
        ("SQLite", "VARCHAR" | "STRING" | "DATE" | "TIMESTAMP") => "TEXT".into(),
        ("SQLite", "DECIMAL") => "NUMERIC".into(),
        ("SQLite", "BOOLEAN" | "BIGINT" | "INT") => "INTEGER".into(),
        (_, "STRING") => format!("VARCHAR{}", len("(255)")),
        _ => u,
    }
}
pub fn quote(db: &str, n: &str) -> String {
    let n: String = n.trim().chars().filter(|c| !"\"`[];".contains(*c)).collect();
    match db { "MySQL" => format!("`{n}`"), "SQL Server" => format!("[{n}]"), "Oracle" => format!("\"{}\"", n.to_uppercase()), _ => format!("\"{n}\"") }
}

pub fn ddl(m: &Model, tables: &[Id], db: &str) -> String {
    let mut o = format!("-- Esquema para {db}\n-- Generado con Diagramer\n\n");
    let q = |n: &str| quote(db, n);
    for t in tables.iter().filter_map(|i| m.el(*i)).filter(|e| e.kind == "Table") {
        comment_sql(&mut o, &t.notes);
        let _ = writeln!(o, "CREATE TABLE {} (", q(&t.name));
        let mut rows: Vec<String> = t.attrs.iter().map(|a| format!("    {} {}{}{}{}", q(&a.name), sql_type(db, &a.ty),
            if a.default.is_empty() { String::new() } else { format!(" DEFAULT {}", a.default) }, if a.not_null || a.pk { " NOT NULL" } else { "" }, if a.unique && !a.pk { " UNIQUE" } else { "" })).collect();
        let pk: Vec<String> = t.attrs.iter().filter(|a| a.pk).map(|a| q(&a.name)).collect();
        if !pk.is_empty() { rows.push(format!("    CONSTRAINT {} PRIMARY KEY ({})", q(&format!("pk_{}", t.name)), pk.join(", "))) }
        if db == "SQLite" { for f in fks(m, t.id) { rows.push(format!("    FOREIGN KEY ({}) REFERENCES {} ({})", q(&f.0), q(&f.1), q(&f.2))) } }
        let _ = writeln!(o, "{}\n);\n", rows.join(",\n"));
    }
    if db != "SQLite" {
        for t in tables.iter().filter_map(|i| m.el(*i)).filter(|e| e.kind == "Table") {
            for f in fks(m, t.id) {
                let _ = writeln!(o, "ALTER TABLE {} ADD CONSTRAINT {} FOREIGN KEY ({}) REFERENCES {} ({});", q(&t.name), q(&format!("fk_{}_{}", t.name, f.0)), q(&f.0), q(&f.1), q(&f.2));
            }
        }
    }
    for v in tables.iter().filter_map(|i| m.el(*i)).filter(|e| e.kind == "View") {
        let body = if v.notes.to_uppercase().contains("SELECT") { v.notes.trim().trim_end_matches(';').to_string() } else {
            format!("SELECT {}", if v.attrs.is_empty() { "1 AS x".into() } else { v.attrs.iter().map(|a| format!("NULL AS {}", q(&a.name))).collect::<Vec<_>>().join(", ") }) };
        let _ = writeln!(o, "\nCREATE VIEW {} AS\n{body};", q(&v.name));
    }
    o
}
fn comment_sql(o: &mut String, t: &str) {
    for l in t.lines() { let _ = writeln!(o, "-- {l}"); }
}
/// Claves foráneas de una tabla: (columna, tabla destino, columna destino).
pub fn fks(m: &Model, id: Id) -> Vec<(String, String, String)> {
    m.connectors.values().filter(|c| c.src == id && c.kind == "ForeignKey").filter_map(|c| {
        let (a, b) = (m.el(c.src)?, m.el(c.dst)?);
        let pk = b.attrs.iter().find(|a| a.pk).map(|a| a.name.clone()).unwrap_or_else(|| "id".into());
        let col = if !c.src_role.is_empty() { c.src_role.clone() }
            else if a.attrs.iter().any(|x| x.name == pk) { pk.clone() }
            else { a.attrs.iter().find(|x| x.name.to_lowercase().contains(&b.name.to_lowercase())).map(|x| x.name.clone()).unwrap_or_else(|| format!("id_{}", b.name)) };
        Some((col, b.name.clone(), pk))
    }).collect()
}

/// Lee sentencias CREATE TABLE y ALTER TABLE; devuelve cuántas tablas agregó.
pub fn import_ddl(m: &mut Model, sql: &str, pkg: Id) -> Vec<Id> {
    let clean = strip_comments(sql, "--");
    let unq = |s: &str| s.trim().trim_matches(|c| "\"`[]".contains(c)).rsplit('.').next().unwrap_or("").trim_matches(|c| "\"`[]".contains(c)).to_string();
    let mut made: HashMap<String, Id> = HashMap::new();
    let mut order = vec![];
    let mut links: Vec<(Id, String, String)> = vec![];
    let up = |s: &str| s.to_ascii_uppercase();
    for st in split_top(&clean, ';') {
        let st = st.trim();
        let u = up(st);
        if u.starts_with("CREATE") && u.contains("TABLE") && st.contains('(') {
            let open = st.find('(').unwrap();
            let name = unq(st[..open].split_whitespace().last().unwrap_or("tabla"));
            let close = st.rfind(')').unwrap_or(st.len()).max(open + 1);
            let id = m.add_element("Table", &name, pkg);
            made.insert(name.to_lowercase(), id);
            order.push(id);
            let mut attrs: Vec<Attribute> = vec![];
            for part in split_top(&st[open + 1..close], ',') {
                let p = part.trim();
                let pu = up(p);
                let inside = |from: usize| -> Vec<String> { let r = &p[from..]; match (r.find('('), r.find(')')) { (Some(a), Some(b)) if b > a => r[a + 1..b].split(',').map(|s| unq(s.split_whitespace().next().unwrap_or(""))).collect(), _ => vec![] } };
                let first = pu.split(|c: char| c.is_whitespace() || c == '(').next().unwrap_or("").to_string();
                if ["CONSTRAINT", "PRIMARY", "FOREIGN", "UNIQUE", "CHECK", "KEY", "INDEX"].contains(&first.as_str()) {
                    if let Some(i) = pu.find("PRIMARY KEY") { for c in inside(i) { for a in &mut attrs { if a.name.eq_ignore_ascii_case(&c) { a.pk = true; a.not_null = true } } } }
                    else if let (Some(i), Some(r)) = (pu.find("FOREIGN KEY"), pu.find("REFERENCES")) {
                        let t = p[r + 10..].trim().split(|c: char| c.is_whitespace() || c == '(').next().unwrap_or("").to_string();
                        for c in inside(i).into_iter().take(1) { links.push((id, c, unq(&t).to_lowercase())) }
                    } else if pu.contains("UNIQUE") { let i = pu.find("UNIQUE").unwrap(); for c in inside(i) { for a in &mut attrs { if a.name.eq_ignore_ascii_case(&c) { a.unique = true } } } }
                    continue;
                }
                let mut it = p.splitn(2, char::is_whitespace);
                let (Some(n), Some(rest)) = (it.next(), it.next()) else { continue };
                let rest = rest.trim();
                // El tipo llega hasta el cierre del paréntesis o hasta el primer espacio.
                let end = match (rest.find('('), rest.find(char::is_whitespace)) { (Some(a), w) if w.is_none_or(|w| a <= w + 1) => rest.find(')').map(|x| x + 1).unwrap_or(rest.len()), (_, Some(w)) => w, _ => rest.len() };
                let ru = up(&rest[end..]);
                let default = ru.find("DEFAULT ").map(|i| rest[end + i + 8..].split_whitespace().next().unwrap_or("").to_string()).unwrap_or_default();
                attrs.push(Attribute { name: unq(n), ty: rest[..end].to_uppercase(), pk: ru.contains("PRIMARY KEY"), not_null: ru.contains("NOT NULL") || ru.contains("PRIMARY KEY"), unique: ru.contains("UNIQUE"), default, ..Default::default() });
                if let Some(r) = ru.find("REFERENCES") {
                    let t = rest[end + r + 10..].trim().split(|c: char| c.is_whitespace() || c == '(').next().unwrap_or("").to_string();
                    links.push((id, unq(n), unq(&t).to_lowercase()));
                }
            }
            m.elements.get_mut(&id).unwrap().attrs = attrs;
        } else if u.starts_with("ALTER TABLE") {
            if let (Some(i), Some(r)) = (u.find("FOREIGN KEY"), u.find("REFERENCES")) {
                let w: Vec<&str> = st.split_whitespace().collect();
                let t = w.get(2).map(|x| if up(x) == "ONLY" { w.get(3).copied().unwrap_or("") } else { x }).unwrap_or("");
                let col = st[i..].find('(').and_then(|a| st[i + a..].find(')').map(|b| unq(&st[i + a + 1..i + a + b]))).unwrap_or_default();
                let to = st[r + 10..].trim().split(|c: char| c.is_whitespace() || c == '(').next().unwrap_or("").to_string();
                if let Some(id) = made.get(&unq(t).to_lowercase()) { links.push((*id, col, unq(&to).to_lowercase())) }
            }
        }
    }
    for (a, col, to) in links {
        if let Some(b) = made.get(&to) { let c = m.add_connector("ForeignKey", a, *b); m.connectors.get_mut(&c).unwrap().src_role = col }
    }
    order
}

fn split_top(s: &str, sep: char) -> Vec<&str> {
    let (mut d, mut last, mut q, mut out) = (0i32, 0, false, vec![]);
    for (i, c) in s.char_indices() {
        match c {
            '\'' => q = !q,
            _ if q => {}
            '(' | '<' | '[' | '{' => d += 1,
            ')' | '>' | ']' | '}' => d -= 1,
            _ if c == sep && d <= 0 => { out.push(&s[last..i]); last = i + c.len_utf8() }
            _ => {}
        }
    }
    if !s[last..].trim().is_empty() { out.push(&s[last..]) }
    out
}
fn strip_comments(s: &str, line: &str) -> String {
    let mut o = String::with_capacity(s.len());
    let mut r = s;
    while !r.is_empty() {
        if r.starts_with(line) { r = r.find('\n').map(|i| &r[i..]).unwrap_or("") }
        else if r.starts_with("/*") { r = r.find("*/").map(|i| &r[i + 2..]).unwrap_or(""); o.push(' ') }
        else { let c = r.chars().next().unwrap(); o.push(c); r = &r[c.len_utf8()..] }
    }
    o
}

// ---------- Ingeniería inversa ----------

#[derive(Default, Debug)]
pub struct Found { pub name: String, pub kind: &'static str, pub abst: bool, pub attrs: Vec<Attribute>, pub ops: Vec<Operation>, pub sup: Vec<String> }

/// Extensiones de código que se pueden importar.
pub const SOURCES: &[&str] = &["java", "cs", "py", "ts", "tsx", "js", "h", "hpp", "cpp", "cc", "php", "kt", "go", "rs", "vb", "pas"];

/// Lee clases de un archivo de código y las agrega al paquete.
pub fn import_code(m: &mut Model, files: &[(String, String)], pkg: Id) -> Vec<Id> {
    let mut found: Vec<(Found, &'static str)> = vec![];
    // En Go y Rust los métodos pueden estar en otro archivo que su tipo: se leen todos juntos.
    let joined = |x: &str| files.iter().filter(|f| f.0.to_lowercase().ends_with(x)).map(|f| f.1.as_str()).collect::<Vec<_>>().join("\n");
    found.extend(crate::reverse::go(&joined(".go")).into_iter().map(|f| (f, "Go")));
    found.extend(crate::reverse::rust(&joined(".rs")).into_iter().map(|f| (f, "Rust")));
    found.extend(crate::reverse::pascal(&files.iter().filter(|f| f.0.to_lowercase().ends_with(".pas")).map(|f| f.1.as_str()).collect::<Vec<_>>()).into_iter().map(|f| (f, "Delphi")));
    for (name, text) in files {
        let e = name.rsplit('.').next().unwrap_or("").to_lowercase();
        let (lang, list) = match e.as_str() {
            "py" => ("Python", parse_py(text)),
            "java" => ("Java", parse_braces(text, "java")),
            "cs" => ("C#", parse_braces(text, "cs")),
            "ts" | "tsx" => ("TypeScript", parse_braces(text, "ts")),
            "js" => ("JavaScript", parse_braces(text, "ts")),
            "h" | "hpp" | "cpp" | "cc" => ("C++", parse_braces(text, "cpp")),
            "php" => ("PHP", parse_braces(text, "php")),
            "kt" => ("Kotlin", crate::reverse::kotlin(text)),
            "vb" => ("Visual Basic", crate::reverse::basic(text)),
            _ => continue,
        };
        found.extend(list.into_iter().map(|f| (f, lang)));
    }
    let mut ids = HashMap::new();
    let mut order = vec![];
    for (f, lang) in &found {
        let id = m.add_element(f.kind, &f.name, pkg);
        let e = m.elements.get_mut(&id).unwrap();
        e.attrs = f.attrs.clone();
        e.ops = f.ops.clone();
        e.is_abstract = f.abst;
        e.language = lang.to_string();
        ids.insert(f.name.clone(), id);
        order.push(id);
    }
    for (f, _) in &found {
        let a = ids[&f.name];
        for s in &f.sup {
            if let Some(b) = ids.get(s) {
                let real = m.el(*b).is_some_and(|x| x.kind == "Interface") && f.kind != "Interface";
                m.add_connector(if real { "Realization" } else { "Generalization" }, a, *b);
            }
        }
        for at in &f.attrs {
            let many = at.ty.contains('[') || at.ty.contains('<');
            let t = at.ty.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|x| !x.is_empty()).find(|x| ids.contains_key(*x));
            if let Some(t) = t {
                if ids[t] != a { let c = m.add_connector("DirectedAssociation", a, ids[t]); let c = m.connectors.get_mut(&c).unwrap(); c.dst_role = at.name.clone(); c.dst_mult = if many { "0..*" } else { "1" }.into() }
            }
        }
    }
    order
}

fn parse_braces(src: &str, lang: &str) -> Vec<Found> {
    let src = strip_comments(src, "//");
    let b: Vec<char> = src.chars().collect();
    let text = |a: usize, z: usize| b[a..z.min(b.len())].iter().collect::<String>();
    // Devuelve la posición de la llave que cierra la abierta en `i`, sin contar las de los textos.
    let close = |i: usize| -> usize {
        let (mut d, mut j, mut q) = (0, i, None::<char>);
        while j < b.len() {
            let c = b[j];
            match q { Some(x) => { if c == '\\' { j += 1 } else if c == x || c == '\n' { q = None } }
                None => match c { '"' | '\'' | '`' => q = Some(c), '{' => d += 1, '}' => { d -= 1; if d == 0 { return j } } _ => {} } }
            j += 1;
        }
        b.len()
    };
    let mut out = vec![];
    let mut i = 0;
    let mut start = 0;
    while i < b.len() {
        match b[i] {
            ';' | '}' => { start = i + 1; i += 1 }
            '{' => {
                let head = text(start, i);
                let words: Vec<&str> = head.split(|c: char| c.is_whitespace()).filter(|w| !w.is_empty()).collect();
                let k = words.iter().position(|w| matches!(*w, "class" | "interface" | "enum" | "struct" | "record"));
                if let Some(k) = k {
                    let mut n = k + 1;
                    if words.get(n) == Some(&"class") { n += 1 }
                    let name: String = words.get(n).map(|s| s.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect()).unwrap_or_default();
                    let end = close(i);
                    if !name.is_empty() {
                        let mut f = Found { name, kind: match words[k] { "interface" => "Interface", "enum" => "Enumeration", _ => "Class" }, abst: words[..k].contains(&"abstract"), ..Default::default() };
                        let rest = words[n..].join(" ");
                        let tail = rest.find([':']).map(|p| rest[p + 1..].to_string()).or_else(|| rest.find("extends ").or(rest.find("implements ")).map(|p| rest[p..].to_string())).unwrap_or_default();
                        for w in tail.split(|c: char| c == ',' || c.is_whitespace()) {
                            let w: String = w.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                            if !w.is_empty() && !["extends", "implements", "public", "private", "protected", "virtual"].contains(&w.as_str()) && w.chars().next().is_some_and(|c| c.is_alphabetic()) { f.sup.push(w) }
                        }
                        members(&text(i + 1, end), lang, &mut f);
                        out.push(f);
                    }
                    i = end + 1;
                    start = i;
                } else { i += 1; start = i }
            }
            _ => i += 1,
        }
    }
    out
}

fn members(body: &str, lang: &str, f: &mut Found) {
    if f.kind == "Enumeration" {
        for v in split_top(body.split(';').next().unwrap_or(""), ',') {
            let n: String = v.trim().trim_start_matches("case ").chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            if !n.is_empty() { f.attrs.push(Attribute { name: n, ..Default::default() }) }
        }
        return;
    }
    let mut cur = match (lang, f.kind) { ("cpp", _) | ("java" | "cs", "Class") => if lang == "java" { Vis::Package } else { Vis::Private }, _ => Vis::Public };
    let mut depth = 0;
    let mut buf = String::new();
    let mut stmts: Vec<String> = vec![];
    for c in body.chars() {
        match c {
            '{' => { if depth == 0 { buf.push('{'); stmts.push(std::mem::take(&mut buf)) } depth += 1 }
            '}' => { depth -= 1; if depth == 0 { buf.clear() } }
            ';' if depth == 0 => stmts.push(std::mem::take(&mut buf)),
            _ if depth == 0 => buf.push(c),
            _ => {}
        }
    }
    for s in stmts {
        let mut s = s.split_whitespace().collect::<Vec<_>>().join(" ");
        if lang == "cpp" {
            for (w, v) in [("public:", Vis::Public), ("private:", Vis::Private), ("protected:", Vis::Protected)] { if let Some(p) = s.rfind(w) { cur = v; s = s[p + w.len()..].trim().to_string() } }
        }
        while s.starts_with('@') || (s.starts_with('[') && lang == "cs") {
            let cut = if s.starts_with('[') { s.find(']').map(|x| x + 1) } else { let w = s.find(' ').unwrap_or(s.len()); let p = s.find('(').filter(|p| *p < w); p.and_then(|_| s.find(')').map(|x| x + 1)).or(Some(w)) };
            s = s[cut.unwrap_or(s.len())..].trim().to_string();
        }
        let block = s.ends_with('{');
        let s = s.trim_end_matches('{').trim();
        if s.is_empty() || s.starts_with('~') { continue }
        let (mut vis, mut stat, mut abst) = (cur, false, f.kind == "Interface");
        let mut words: Vec<&str> = s.split(' ').collect();
        while let Some(w) = words.first() {
            match *w {
                "public" => vis = Vis::Public, "private" => vis = Vis::Private, "protected" => vis = Vis::Protected, "internal" => vis = Vis::Package,
                "static" => stat = true, "abstract" => abst = true,
                "final" | "readonly" | "override" | "virtual" | "async" | "const" | "volatile" | "transient" | "synchronized" | "sealed" | "function" | "default" | "inline" | "explicit" | "var" | "val" | "fun" | "open" | "partial" | "required" | "get" | "set" | "new" => {}
                _ => break,
            }
            words.remove(0);
        }
        let s = words.join(" ");
        let head = s.split(" = ").next().unwrap_or(&s).split("=>").next().unwrap_or("").trim();
        if let Some(p) = head.find('(') {
            let (before, ps) = (head[..p].trim(), head[p + 1..].rsplit_once(')').map(|x| x.0).unwrap_or(&head[p + 1..]));
            let after = head.rsplit_once(')').map(|x| x.1.trim()).unwrap_or("");
            let (ret, name) = if matches!(lang, "ts" | "php") { (after.trim_start_matches(':').trim().to_string(), before.to_string()) } else { before.rsplit_once(' ').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or((String::new(), before.to_string())) };
            let name = name.trim_start_matches(['*', '&', '#']).to_string();
            if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') || ["if", "for", "while", "switch", "catch", "return", "constructor"].contains(&name.as_str()) || name == f.name { continue }
            let params = split_top(ps, ',').iter().filter_map(|x| {
                let x = x.split('=').next().unwrap_or("").trim();
                if x.is_empty() { return None }
                Some(if lang == "ts" { let (n, t) = x.split_once(':').unwrap_or((x, "")); Param { name: n.trim().trim_end_matches('?').into(), ty: t.trim().into() } }
                    else { let (t, n) = x.rsplit_once(' ').unwrap_or(("", x)); Param { name: n.trim_start_matches(['$', '&', '*']).into(), ty: t.trim_start_matches("final ").trim_start_matches("const ").trim_end_matches('&').into() } })
            }).collect();
            if f.ops.iter().all(|o| o.name != name) { f.ops.push(Operation { name, ret: if ret == "void" { String::new() } else { ret }, params, vis, is_static: stat, is_abstract: abst && f.kind != "Interface", ..Default::default() }) }
        } else if !block || lang == "cs" {
            let def = s.split_once(" = ").map(|x| x.1.trim().to_string()).unwrap_or_default();
            let (name, ty) = if lang == "ts" { let (n, t) = head.split_once(':').unwrap_or((head, "")); (n.trim().trim_end_matches(['?', '!']).to_string(), t.trim().to_string()) }
                else { let (t, n) = head.rsplit_once(' ').unwrap_or(("", head)); (n.trim_start_matches(['$', '*', '&']).to_string(), t.to_string()) };
            if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_') && !["return", "using", "import", "break"].contains(&name.as_str()) && !ty.starts_with("using") && !ty.starts_with("friend") {
                f.attrs.push(Attribute { name, ty, vis, is_static: stat, default: def, ..Default::default() })
            }
        }
    }
}

fn parse_py(src: &str) -> Vec<Found> {
    let mut out: Vec<Found> = vec![];
    let mut ind = 0usize;
    let mut stat = false;
    let mut abst = false;
    for raw in src.lines() {
        let l = raw.split(" #").next().unwrap_or("");
        let t = l.trim();
        if t.is_empty() || t.starts_with('#') { continue }
        let i = l.len() - l.trim_start().len();
        if let Some(r) = t.strip_prefix("class ") {
            ind = i;
            let name: String = r.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            let sup: Vec<String> = r.find('(').and_then(|a| r.rfind(')').filter(|b| *b > a).map(|b| r[a + 1..b].split(',').map(|s| s.trim().rsplit('.').next().unwrap_or("").to_string()).collect())).unwrap_or_default();
            let en = sup.iter().any(|s| s.contains("Enum"));
            out.push(Found { name, kind: if en { "Enumeration" } else { "Class" }, abst: sup.iter().any(|s| s == "ABC"), sup, ..Default::default() });
            continue;
        }
        let Some(f) = out.last_mut() else { continue };
        if i <= ind { continue }
        let vis = |n: &str| if n.starts_with('_') { Vis::Private } else { Vis::Public };
        if t.starts_with('@') { stat = t.contains("static") || t.contains("classmethod"); abst = t.contains("abstract"); continue }
        if let Some(r) = t.strip_prefix("def ").or(t.strip_prefix("async def ")) {
            let name: String = r.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            if !name.starts_with("__") {
                let ps = r.find('(').and_then(|a| r.rfind(')').filter(|b| *b > a).map(|b| &r[a + 1..b])).unwrap_or("");
                let params = split_top(ps, ',').iter().map(|p| p.split('=').next().unwrap_or("").trim()).filter(|p| !["self", "cls", "", "*", "/"].contains(p)).map(|p| { let (n, t) = p.split_once(':').unwrap_or((p, "")); Param { name: n.trim().into(), ty: t.trim().into() } }).collect();
                let ret = r.split_once("->").map(|x| x.1.trim().trim_end_matches(':').trim().to_string()).filter(|x| x != "None").unwrap_or_default();
                f.ops.push(Operation { vis: vis(&name), name, ret, params, is_static: stat, is_abstract: abst, ..Default::default() });
            }
            stat = false;
            abst = false;
            continue;
        }
        let (inst, body) = match t.strip_prefix("self.") { Some(b) => (true, b), None => (false, t) };
        if !inst && i > ind + 4 { continue }
        let left = body.split('=').next().unwrap_or("").trim();
        let has_eq = body.contains('=') && !body.contains("==");
        let (n, ty) = left.split_once(':').map(|(a, b)| (a.trim(), b.trim())).unwrap_or((left, ""));
        if (has_eq || (!inst && !ty.is_empty())) && !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '_') && f.attrs.iter().all(|a| a.name != n) {
            f.attrs.push(Attribute { name: n.into(), ty: ty.trim_end_matches("| None").trim().into(), vis: vis(n), ..Default::default() })
        }
    }
    // En Python una interfaz es una clase con todo por hacer.
    for f in &mut out { if f.abst && f.attrs.is_empty() && !f.ops.is_empty() && f.ops.iter().all(|o| o.is_abstract) { f.kind = "Interface"; f.abst = false; for o in &mut f.ops { o.is_abstract = false } } }
    out
}

/// Coloca elementos recién importados en un diagrama nuevo, con sus relaciones.
pub fn diagram_for(m: &mut Model, ids: &[Id], pkg: Id, name: &str, kind: &str, size: impl Fn(&Element, &Node) -> (f32, f32)) -> Id {
    let d = m.add_diagram(kind, name, pkg);
    let mut nodes = vec![];
    for i in ids {
        let e = &m.elements[i];
        let mut n = Node { el: *i, ..Default::default() };
        (n.w, n.h) = size(e, &n);
        nodes.push(n);
    }
    let links = m.connectors.values().filter(|c| c.seq_diagram == 0 && ids.contains(&c.src) && ids.contains(&c.dst)).map(|c| LinkView { conn: c.id, route: Route::Ortho, ..Default::default() }).collect();
    let dg = m.diagrams.get_mut(&d).unwrap();
    dg.nodes = nodes;
    dg.links = links;
    crate::layout::arrange(m, d, crate::layout::Style::Layers);
    d
}

/// Convierte clases en tablas dentro de un paquete nuevo (transformación de modelos).
pub fn classes_to_tables(m: &mut Model, classes: &[Id], pkg: Id) -> Vec<Id> {
    let mut map = HashMap::new();
    let mut out = vec![];
    for c in classes {
        let Some(e) = m.el(*c).cloned() else { continue };
        if !matches!(e.kind.as_str(), "Class" | "EntityClass" | "Block") { continue }
        let tn = snake(&e.name);
        let id = m.add_element("Table", &tn, pkg);
        let mut cols = vec![Attribute { name: format!("id_{tn}"), ty: "INTEGER".into(), pk: true, not_null: true, ..Default::default() }];
        for a in &e.attrs {
            let t = match a.ty.to_lowercase().as_str() { "integer" | "int" => "INTEGER", "long" => "BIGINT", "decimal" | "double" | "float" => "DECIMAL(12,2)", "boolean" | "bool" => "BOOLEAN", "date" => "DATE", "datetime" => "TIMESTAMP", _ => "VARCHAR(120)" };
            let n = snake(&a.name);
            if cols.iter().all(|c| c.name != n) { cols.push(Attribute { name: n, ty: t.into(), ..Default::default() }) }
        }
        m.elements.get_mut(&id).unwrap().attrs = cols;
        map.insert(*c, id);
        out.push(id);
        m.add_connector("Trace", id, *c);
    }
    let rel: Vec<Connector> = m.connectors.values().filter(|c| map.contains_key(&c.src) && map.contains_key(&c.dst) && c.src != c.dst && matches!(c.kind.as_str(), "Association" | "DirectedAssociation" | "Aggregation" | "Composition" | "Generalization")).cloned().collect();
    for c in rel {
        // La clave foránea va del lado «muchos».
        let (from, to) = if c.kind == "Generalization" || !is_many(&c.dst_mult) { (map[&c.src], map[&c.dst]) } else { (map[&c.dst], map[&c.src]) };
        let col = format!("id_{}", m.name_of(to));
        let e = m.elements.get_mut(&from).unwrap();
        if e.attrs.iter().all(|a| a.name != col) { e.attrs.push(Attribute { name: col.clone(), ty: "INTEGER".into(), ..Default::default() }) }
        let k = m.add_connector("ForeignKey", from, to);
        m.connectors.get_mut(&k).unwrap().src_role = col;
    }
    let _ = kinds::label("Table");
    out
}
