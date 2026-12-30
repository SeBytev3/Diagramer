//! Guiones en JavaScript para automatizar el modelo, y expresiones para las simulaciones.
//! El motor no puede tocar archivos ni la red: solo ve una copia del modelo.
use crate::model::*;
use boa_engine::{js_string, property::Attribute as Prop, Context, JsString, Source};

pub struct Js(Context);
impl Js {
    pub fn new() -> Js {
        let mut c = Context::default();
        c.runtime_limits_mut().set_loop_iteration_limit(5_000_000);
        c.runtime_limits_mut().set_recursion_limit(400);
        Js(c)
    }
    pub fn eval(&mut self, src: &str) -> Result<String, String> {
        let v = self.0.eval(Source::from_bytes(src)).map_err(|e| e.to_string())?;
        if v.is_undefined() { return Ok(String::new()) }
        v.to_string(&mut self.0).map(|s| s.to_std_string_escaped()).map_err(|e| e.to_string())
    }
    /// Verdadero o falso; `None` si el texto no es una expresión que se pueda evaluar.
    pub fn test(&mut self, src: &str) -> Option<bool> {
        self.0.eval(Source::from_bytes(&format!("!!({src})"))).ok().map(|v| v.to_boolean())
    }
}

const PRELUDE: &str = r#"
const __log=[];
const __txt=x=>typeof x==='object'&&x!==null?JSON.stringify(x):String(x);
const console={log:(...a)=>{__log.push(a.map(__txt).join(' '))}};console.warn=console.error=console.info=console.log;
const escribir=console.log;
const M=JSON.parse(__datos);
const __new=()=>++M.next;
const __ref=x=>typeof x==='object'&&x!==null?x.id:x;
const modelo={
 datos:M, elegido:M.elements[__elegido]||null,
 elementos:t=>Object.values(M.elements).filter(e=>!t||e.kind===t||e.stereotype===t),
 paquetes:()=>Object.values(M.packages), diagramas:()=>Object.values(M.diagrams), relaciones:()=>Object.values(M.connectors),
 elemento:i=>M.elements[i]||null, buscar:n=>Object.values(M.elements).find(e=>e.name===n)||Object.values(M.packages).find(e=>e.name===n)||Object.values(M.diagrams).find(e=>e.name===n)||null,
 raiz:()=>Object.values(M.packages).find(p=>p.parent===0),
 crearPaquete(n,p){const i=__new();return M.packages[i]={id:i,name:n,parent:__ref(p)||modelo.raiz().id,notes:''}},
 crearElemento(t,n,p){const i=__new();return M.elements[i]={id:i,kind:t,name:n,parent:__ref(p)||modelo.raiz().id,notes:'',stereotype:'',attrs:[],ops:[],tags:[],rules:[],scenarios:[],files:[],talk:[]}},
 crearDiagrama(t,n,p){const i=__new();return M.diagrams[i]={id:i,kind:t,name:n,parent:__ref(p)||modelo.raiz().id,notes:'',nodes:[],links:[]}},
 relacionar(t,a,b,n){const i=__new();return M.connectors[i]={id:i,kind:t,src:__ref(a),dst:__ref(b),name:n||''}},
 atributo(e,n,t,v){const a={name:n,ty:t||'',default:v||''};e.attrs.push(a);return a},
 operacion(e,n,r){const o={name:n,ret:r||'',params:[]};e.ops.push(o);return o},
 mostrar(d,e,x,y,w,h){d.nodes.push({el:__ref(e),x:x||40,y:y||40,w:w||0,h:h||0})},
 eliminar(x){const i=__ref(x);delete M.elements[i];delete M.packages[i];delete M.connectors[i];delete M.diagrams[i]}
};
"#;

/// Ejecuta un guion sobre una copia. Devuelve el modelo resultante y lo que escribió.
pub fn run(m: &Model, src: &str, picked: Id) -> Result<(Model, Vec<String>), String> {
    let mut js = Js::new();
    // Las líneas base pesan mucho y un guion no las necesita.
    let mut light = m.clone();
    let bases = std::mem::take(&mut light.baselines);
    let data = serde_json::to_string(&light).map_err(|e| e.to_string())?;
    js.0.register_global_property(js_string!("__datos"), JsString::from(data.as_str()), Prop::all()).map_err(|e| e.to_string())?;
    js.0.register_global_property(js_string!("__elegido"), picked as f64, Prop::all()).map_err(|e| e.to_string())?;
    js.eval(PRELUDE)?;
    let last = js.eval(src);
    let log: Vec<String> = serde_json::from_str(&js.eval("JSON.stringify(__log)")?).unwrap_or_default();
    let last = last.map_err(|e| if log.is_empty() { e } else { format!("{}\n{e}", log.join("\n")) })?;
    let mut out = Model::from_json(&js.eval("JSON.stringify(M)")?).map_err(|e| format!("El guion dejó datos que no son válidos. {e}"))?;
    out.baselines = bases;
    // Lo bloqueado no se toca, tampoco desde un guion.
    if let Some(n) = m.elements.keys().chain(m.packages.keys()).chain(m.diagrams.keys()).filter(|i| m.is_locked(**i)).find(|i| m.elements.get(i) != out.elements.get(i) || m.packages.get(i) != out.packages.get(i) || m.diagrams.get(i) != out.diagrams.get(i)) { return Err(format!("«{}» está bloqueado y el guion intentó cambiarlo.", m.name_of(*n))) }
    let mut log = log;
    if !last.is_empty() && last != "[object Object]" { log.push(format!("= {last}")) }
    Ok((out, log))
}

pub const SAMPLES: &[(&str, &str)] = &[
    ("Contar por tipo", "const n = {};\nfor (const e of modelo.elementos()) n[e.kind] = (n[e.kind] || 0) + 1;\nfor (const k in n) escribir(k + ': ' + n[k]);"),
    ("Agregar identificador a las clases", "for (const c of modelo.elementos('Class'))\n  if (!c.attrs.some(a => a.name === 'id')) { modelo.atributo(c, 'id', 'Long'); escribir('Listo: ' + c.name); }"),
    ("Clases sin notas", "for (const c of modelo.elementos('Class'))\n  if (!c.notes) escribir(c.name + ' no tiene notas');"),
    ("Crear tres clases relacionadas", "const p = modelo.crearPaquete('Desde un guion');\nconst d = modelo.crearDiagrama('Class', 'Creado por un guion', p);\nconst v = ['Cuenta', 'Movimiento', 'Titular'].map((n, i) => {\n  const c = modelo.crearElemento('Class', n, p);\n  modelo.mostrar(d, c, 60 + i * 220, 80);\n  return c;\n});\nmodelo.relacionar('Association', v[0], v[1]);\nmodelo.relacionar('Association', v[2], v[0]);"),
];
