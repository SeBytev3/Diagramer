<p align="center"><img src="assets/spider.png" width="140" alt="Araña de Diagramer"></p>

# Diagramer

Herramienta libre de modelado visual: diagramas UML, BPMN, SysML, ArchiMate, requisitos, bases de datos y código. Funciona sin conexión y sin registro.

## Qué incluye

- 60 tipos de diagrama, con orden automático y simulación.
- Requisitos, trazabilidad, matrices, pruebas, tareas, cronograma y líneas base.
- Generación e importación de código y de SQL, transformaciones entre modelos, XSD y XMI.
- Documentos en PDF, Word, HTML y RTF.
- Lectura de proyectos `.qea`, `.qeax`, `.eap` y `.eapx`.
- Servidor MCP propio, para que un asistente de IA lea y edite los proyectos.

## Compilar

Se necesita [Rust](https://rustup.rs).

```sh
cargo run --release   # abre la aplicación
cargo test            # ejecuta las pruebas
```

## Usarlo con un asistente de IA

```sh
diagramer --mcp proyecto.dgm
```

También se puede agregar desde la aplicación, en **Especializar › Asistente de IA (MCP)**.

## Iconos

Los iconos de `assets/icons` son de [Font Awesome Pro](https://fontawesome.com/license) y conservan su licencia comercial: la licencia MIT de este repositorio no los cubre.

## Versiones

Se usa [versionado semántico](https://semver.org/lang/es/). Los cambios están en [CHANGELOG.md](CHANGELOG.md).

## Licencia

[MIT](LICENSE) para el código. Los iconos no están incluidos en ella.
