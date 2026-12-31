# Historial de cambios

El formato sigue [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/) y las versiones siguen el [versionado semántico](https://semver.org/lang/es/).

## [Sin publicar]

### Añadido

- Compilación automática para Windows: cada versión publicada incluye el programa listo para descargar.

## [1.1.0] - 2026-12-30

### Añadido

- Distribución de la ventana a elección, independiente del color: Compacta (una sola fila arriba) y Amplia (accesos rápidos arriba y pestañas debajo).
- Tercer color, Jade, en claro y en oscuro.
- Ocho herramientas MCP: `update_relation`, `update_diagram`, `update_package`, `move_in_diagram`, `remove_from_diagram`, `list_tasks`, `update_task` y `delete_task`. Ya son 38.
- Importación de código de Go, Rust, Visual Basic y Delphi.

### Cambiado

- El botón de modo muestra el que está activo: sol y «Modo claro», o luna y «Modo oscuro».
- Los colores Ámbar y Cielo ya no imponen una distribución.
- En Cielo claro, la araña del encabezado va sobre un fondo azul en lugar de blanco.
- Araña nueva, dibujada desde un archivo vectorial a la medida exacta de cada pantalla.
- El servidor MCP rechaza, y explica, los nombres vacíos, los valores que no existen, los datos desconocidos y los números de elementos inexistentes.

### Corregido

- Las cajas crecen cuando el asistente o un guion les agrega atributos, y corren lo que quede debajo. Ordenar un diagrama también corrige las que quedaron chicas.
- Las líneas en ángulo recto rodean las demás cajas y, en diagramas de hasta 120 líneas, no se montan una sobre otra.
- No se puede eliminar un paquete que contiene algo bloqueado, ni ordenar un diagrama bloqueado, ni cambiar las relaciones de un elemento bloqueado.
- `modelo.mostrar` sin medidas crea cajas visibles, y `modelo.eliminar` elimina también lo que contiene un paquete.
- En los diagramas de secuencia los mensajes ya no estiran las notas, y los enlaces a notas aparecen al crearlos.
- Las clases de Kotlin se importan con su contenido.
- Si el archivo indicado al iniciar el servidor MCP no se puede abrir, se avisa desde el principio y no se aceptan cambios que se perderían.

## [1.0.0] - 2026-12-30

Primera versión publicada.

### Añadido

- 60 tipos de diagrama UML, BPMN, SysML, ArchiMate, de datos, de estrategia y de análisis, con orden automático.
- Explorador, propiedades, herramientas, salida, buscador de órdenes y perspectivas.
- Requisitos, escenarios, reglas, archivos, conversación, revisiones, trazabilidad, brechas y matriz de relaciones.
- Tablero, cronograma, calendario, personas, pruebas, indicadores, líneas base y auditoría.
- Generación e importación de código y SQL, plantillas de código, transformaciones, XSD, WSDL, JSON Schema, PlantUML y Mermaid.
- Simulación de diagramas, tiempos y costos de procesos, tablas de decisión y ecuaciones.
- Guiones en JavaScript, búsquedas con SQL, patrones, estereotipos propios y ejecución de programas externos.
- Documentos en PDF, Word, HTML y RTF; imágenes PNG y SVG; intercambio por XMI y CSV.
- Lectura de proyectos `.qea`, `.qeax`, `.eap` y `.eapx`.
- Trabajo de varias personas en el mismo archivo e historial con Git.
- Servidor MCP con 30 herramientas para asistentes de IA.
- Estilos Ámbar y Cielo, los dos con modo oscuro.

[Sin publicar]: https://github.com/SeBytev3/Diagramer/compare/v1.1.0...HEAD
[1.1.0]: https://github.com/SeBytev3/Diagramer/compare/v1.0.0...v1.1.0
[1.0.0]: https://github.com/SeBytev3/Diagramer/releases/tag/v1.0.0
