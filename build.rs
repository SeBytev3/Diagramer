use std::fmt::Write;
fn main() {
    println!("cargo:rerun-if-changed=assets");
    // Reúne los iconos en el programa para que no dependa de archivos sueltos.
    let mut o = String::from("pub static ICON_FILES: &[(&str, &str)] = &[\n");
    let mut v: Vec<_> = std::fs::read_dir("assets/icons").expect("assets/icons").flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "svg")).collect();
    v.sort();
    for p in v {
        let full = std::fs::canonicalize(&p).unwrap();
        let _ = writeln!(o, "({:?}, include_str!({:?})),", p.file_stem().unwrap().to_string_lossy(), full.to_string_lossy());
    }
    o.push_str("];\n");
    std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("icons.rs"), o).unwrap();
    #[cfg(windows)]
    {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/icon.ico").set("ProductName", "Diagramer").set("FileDescription", "Diagramer");
        if let Err(e) = r.compile() { println!("cargo:warning=No se pudo incluir el icono: {e}"); }
    }
}
