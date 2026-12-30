//! Trabajo compartido: archivo que usan varias personas, historial con Git, auditoría y programas externos.
use crate::db::quiet;
use crate::model::*;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::sync::mpsc::{channel, Receiver};

pub type Stamp = Option<(std::time::SystemTime, u64)>;
pub fn stamp(p: &Path) -> Stamp { std::fs::metadata(p).ok().and_then(|m| Some((m.modified().ok()?, m.len()))) }
pub fn read(p: &Path) -> Result<Model, String> { crate::xmi::read_text(p).and_then(|s| Model::from_json(&s)) }

/// Anota en la auditoría lo que cambió desde la última vez que se guardó.
fn note(base: &Model, mine: &mut Model, who: &str) {
    if !mine.audit_on { return }
    let when = now_text();
    let v: Vec<Audit> = Model::diff(base, mine).into_iter().map(|(a, k, n)| Audit { when: when.clone(), who: who.into(), action: a.into(), kind: k, name: n }).collect();
    mine.audit.extend(v);
    let extra = mine.audit.len().saturating_sub(5000);
    mine.audit.drain(..extra);
}
/// Guarda uniendo lo que otra persona o programa haya escrito mientras tanto. Devuelve el modelo unido y los choques.
pub fn save_merged(path: &Path, base: &Model, mine: &Model, who: &str, replace: bool) -> Result<(Model, Vec<String>), String> {
    let mut mine = mine.clone();
    note(base, &mut mine, who);
    let lock = path.with_extension("dgm.lock");
    // Un candado breve evita que dos programas escriban en el mismo instante.
    let mut held = None;
    for _ in 0..60 {
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&lock) {
            Ok(f) => { held = Some(f); break }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                // Un candado viejo quedó de un cierre inesperado.
                if std::fs::metadata(&lock).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() > 10) { let _ = std::fs::remove_file(&lock); }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            Err(_) => break, // Carpeta sin permiso para el candado: el guardado mismo dirá qué pasa.
        }
    }
    let r = (|| {
        let (out, clash) = match read(path) {
            Ok(d) if !replace && d.to_json() != base.to_json() => Model::merge(base, &mine, &d),
            _ => (mine.clone(), vec![]),
        };
        let tmp = path.with_extension("dgm.tmp");
        // Primero a un archivo aparte: si algo falla, el proyecto anterior queda intacto.
        std::fs::write(&tmp, out.to_json()).and_then(|_| std::fs::rename(&tmp, path)).map_err(|e| { let _ = std::fs::remove_file(&tmp); format!("No se pudo guardar: {e}") })?;
        Ok((out, clash))
    })();
    if held.is_some() { drop(held); let _ = std::fs::remove_file(&lock); }
    r
}

// ---- Git ----
pub fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let o = quiet("git").arg("-C").arg(dir).args(args).output().map_err(|_| "Git no está instalado en esta computadora.".to_string())?;
    let t = |b: &[u8]| String::from_utf8_lossy(b).trim_end().to_string();
    if o.status.success() { Ok(t(&o.stdout)) } else { let e = t(&o.stderr); Err(if e.is_empty() { t(&o.stdout) } else { e }) }
}
#[derive(Clone, Debug)]
pub struct Version { pub hash: String, pub when: String, pub who: String, pub text: String }
fn split(p: &Path) -> Result<(&Path, String), String> { Ok((p.parent().ok_or("Guarda el proyecto primero.")?, p.file_name().ok_or("Guarda el proyecto primero.")?.to_string_lossy().to_string())) }
pub fn has_repo(p: &Path) -> bool { split(p).is_ok_and(|(d, _)| git(d, &["rev-parse", "--is-inside-work-tree"]).is_ok_and(|s| s == "true")) }
pub fn versions(p: &Path) -> Result<Vec<Version>, String> {
    let (d, f) = split(p)?;
    if git(d, &["rev-parse", "--verify", "HEAD"]).is_err() { return Ok(vec![]) }
    Ok(git(d, &["log", "-n", "100", "--format=%H%x1f%ad%x1f%an%x1f%s", "--date=format:%Y-%m-%d %H:%M", "--", &f])?.lines().filter_map(|l| { let v: Vec<&str> = l.split('\u{1f}').collect(); (v.len() == 4).then(|| Version { hash: v[0].into(), when: v[1].into(), who: v[2].into(), text: v[3].into() }) }).collect())
}
/// Guarda en el historial solo el archivo del proyecto.
pub fn commit(p: &Path, text: &str, who: &str) -> Result<(), String> {
    let (d, f) = split(p)?;
    git(d, &["add", "--", &f])?;
    let mut a: Vec<String> = vec![];
    // Sin datos configurados en Git se firma con un nombre genérico, solo en esta versión.
    if git(d, &["config", "user.email"]).is_err() { a.extend(["-c".into(), format!("user.name={}", if who.trim().is_empty() { "Diagramer" } else { who.trim() }), "-c".into(), "user.email=diagramer@localhost".into()]) }
    a.extend(["commit".into(), "-m".into(), text.into(), "--".into(), f]);
    git(d, &a.iter().map(|s| s.as_str()).collect::<Vec<_>>()).map(|_| ()).map_err(|e| if e.contains("nothing to commit") || e.contains("nada para hacer commit") { "No hay cambios desde la última versión.".into() } else { e })
}
pub fn old(p: &Path, hash: &str) -> Result<Model, String> { let (d, f) = split(p)?; Model::from_json(&git(d, &["show", &format!("{hash}:./{f}")])?) }

// ---- Programas externos ----
pub enum Out { Line(String), End(bool), Table(Result<crate::db::Table, String>), Schema(Result<crate::db::Schema, String>), Text(Result<String, String>) }
pub struct Job { pub name: String, pub rx: Receiver<Out>, pid: Option<u32> }
impl Job {
    /// Ejecuta algo lento sin congelar la ventana.
    pub fn work(name: &str, f: impl FnOnce() -> Out + Send + 'static) -> Job {
        let (tx, rx) = channel();
        std::thread::spawn(move || { let _ = tx.send(f()); });
        Job { name: name.into(), rx, pid: None }
    }
    pub fn command(name: &str, line: &str, dir: &str) -> Result<Job, String> {
        let mut c = if cfg!(windows) { let mut c = quiet("cmd.exe"); #[cfg(windows)] { use std::os::windows::process::CommandExt; c.raw_arg(format!("/D /S /C \"chcp 65001>nul & {line}\"")); } c } else { let mut c = quiet("sh"); c.arg("-c").arg(line); c };
        if !dir.trim().is_empty() { if !Path::new(dir).is_dir() { return Err("Esa carpeta no existe.".into()) } c.current_dir(dir); }
        let mut p = c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().map_err(|e| format!("No arrancó: {e}"))?;
        let pid = p.id();
        let (o, e) = (p.stdout.take().unwrap(), p.stderr.take().unwrap());
        let (tx, rx) = channel();
        fn read(r: impl std::io::Read, tx: &std::sync::mpsc::Sender<Out>) {
            let mut r = BufReader::new(r);
            let mut b = vec![];
            while r.read_until(b'\n', &mut b).is_ok_and(|n| n > 0) { if tx.send(Out::Line(String::from_utf8_lossy(&b).trim_end().to_string())).is_err() { break } b.clear() }
        }
        std::thread::spawn(move || {
            // Los avisos de error se leen a la vez que lo demás, así ninguno se pierde ni frena al programa.
            let t2 = tx.clone();
            let h = std::thread::spawn(move || read(e, &t2));
            read(o, &tx);
            let _ = h.join();
            let _ = tx.send(Out::End(p.wait().is_ok_and(|s| s.success())));
        });
        Ok(Job { name: name.into(), rx, pid: Some(pid) })
    }
    pub fn can_stop(&self) -> bool { self.pid.is_some() }
    pub fn stop(&self) {
        let Some(p) = self.pid.map(|p| p.to_string()) else { return };
        // Se detiene solo lo que esta orden inició, con sus programas hijos.
        let _ = if cfg!(windows) { quiet("taskkill").args(["/T", "/F", "/PID", &p]).output() } else { quiet("kill").arg(&p).output() };
    }
}
