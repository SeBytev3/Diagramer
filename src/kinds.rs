//! Catálogo de tipos de elemento, conector y diagrama.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shape {
    Class, Object, Package, Component, Node3d, Artifact, Actor, UseCase, Note, Action, Initial, Final, FlowFinal,
    Diamond, Bar, State, Lifeline, Boundary, Control, Entity, Requirement, Frame, EvStart, EvMid, EvEnd, GwX, GwPlus, GwO,
    Pool, Doc, Cylinder, Topic, Archi, Window, Button, Field, List, Check, SendSig, RecvSig, Port, Timer, Issue,
    Box, DoubleBox, Square, Timing, FrameRef, Hourglass, DiamondText, Para, Wave, Trap, Hex, SubProc, Circle, CircleSoft, OpenBox, DashFrame, Clip, Banded, Chevron, Triangle, Burst,
    ListCard, Flag, KanbanCol, Chart, Legend, Phone, Radio, Combo, Tabs, TabsBar, TableUi, ImageUi, LabelUi, SliderUi,
}

pub struct Kind {
    pub key: &'static str,
    pub label: &'static str,
    pub shape: Shape,
    pub w: f32,
    pub h: f32,
    pub fill: [u8; 3],
    /// Estereotipo que se muestra aunque el elemento no tenga uno propio.
    pub stereo: &'static str,
}

const CREAM: [u8; 3] = [253, 246, 232];
const WHITE: [u8; 3] = [255, 255, 255];
const SAND: [u8; 3] = [246, 229, 200];
const SAGE: [u8; 3] = [226, 236, 220];
const SKY: [u8; 3] = [222, 234, 243];
const ROSE: [u8; 3] = [246, 224, 218];
const YEL: [u8; 3] = [255, 247, 201];
const INK: [u8; 3] = [38, 38, 42];
const LILAC: [u8; 3] = [233, 228, 243];

macro_rules! kinds { ($($k:literal $l:literal $s:ident $w:literal $h:literal $f:ident $st:literal;)*) => {
    pub static KINDS: &[Kind] = &[$(Kind { key: $k, label: $l, shape: Shape::$s, w: $w as f32, h: $h as f32, fill: $f, stereo: $st }),*];
} }
kinds! {
    "Class" "Clase" Class 150 80 CREAM "";
    "Interface" "Interfaz" Class 150 70 SKY "interface";
    "Enumeration" "Enumeración" Class 140 80 SAGE "enumeration";
    "DataType" "Tipo de dato" Class 130 60 CREAM "dataType";
    "Signal" "Señal" Class 130 60 CREAM "signal";
    "Object" "Objeto" Object 140 56 CREAM "";
    "Package" "Paquete" Package 160 100 SAND "";
    "Component" "Componente" Component 160 80 CREAM "";
    "ProvidedInterface" "Interfaz expuesta" Port 30 30 WHITE "";
    "Node" "Nodo" Node3d 160 100 SKY "";
    "Device" "Dispositivo" Node3d 160 100 SKY "device";
    "ExecutionEnvironment" "Entorno de ejecución" Node3d 170 100 SAGE "executionEnvironment";
    "Artifact" "Artefacto" Artifact 150 64 CREAM "artifact";
    "Actor" "Actor" Actor 60 96 WHITE "";
    "UseCase" "Caso de uso" UseCase 150 66 CREAM "";
    "Collaboration" "Colaboración" UseCase 150 66 LILAC "collaboration";
    "Boundary" "Límite del sistema" Frame 320 260 WHITE "";
    "Note" "Nota" Note 150 70 YEL "";
    "Action" "Acción" Action 130 54 CREAM "";
    "Activity" "Actividad" Action 150 64 SAND "";
    "Initial" "Inicio" Initial 24 24 INK "";
    "ActivityFinal" "Fin" Final 28 28 WHITE "";
    "FlowFinal" "Fin de flujo" FlowFinal 28 28 WHITE "";
    "Decision" "Decisión" Diamond 46 46 WHITE "";
    "Fork" "Bifurcación / unión" Bar 130 8 INK "";
    "SendSignal" "Enviar señal" SendSig 130 50 CREAM "";
    "ReceiveSignal" "Recibir señal" RecvSig 130 50 CREAM "";
    "DataStore" "Almacén de datos" Cylinder 110 74 SKY "";
    "Partition" "Carril" Pool 460 160 WHITE "";
    "State" "Estado" State 130 60 CREAM "";
    "History" "Historia" EvMid 30 30 WHITE "";
    "Lifeline" "Línea de vida" Lifeline 130 420 CREAM "";
    "ActorLifeline" "Actor (secuencia)" Lifeline 100 420 WHITE "actor";
    "Fragment" "Fragmento" Frame 360 160 WHITE "alt";
    "BoundaryClass" "Pantalla (límite)" Boundary 70 80 SKY "";
    "ControlClass" "Control" Control 60 80 SAGE "";
    "EntityClass" "Entidad" Entity 60 80 SAND "";
    "Requirement" "Requisito" Requirement 190 82 SAGE "";
    "FunctionalReq" "Requisito funcional" Requirement 190 82 SAGE "functional";
    "NonFunctionalReq" "Requisito no funcional" Requirement 190 82 SKY "nonFunctional";
    "Feature" "Característica" Requirement 190 66 SAND "feature";
    "Issue" "Problema" Issue 180 82 ROSE "issue";
    "Change" "Cambio" Issue 180 82 YEL "change";
    "Risk" "Riesgo" Issue 180 82 ROSE "risk";
    "BpmnTask" "Tarea" Action 130 64 SKY "";
    "BpmnUserTask" "Tarea de usuario" Action 130 64 SKY "user";
    "BpmnServiceTask" "Tarea de servicio" Action 130 64 SAGE "service";
    "BpmnStart" "Evento de inicio" EvStart 34 34 SAGE "";
    "BpmnMid" "Evento intermedio" EvMid 34 34 YEL "";
    "BpmnTimer" "Temporizador" Timer 34 34 YEL "";
    "BpmnEnd" "Evento de fin" EvEnd 34 34 ROSE "";
    "GatewayX" "Compuerta exclusiva" GwX 46 46 YEL "";
    "GatewayPlus" "Compuerta paralela" GwPlus 46 46 YEL "";
    "GatewayO" "Compuerta inclusiva" GwO 46 46 YEL "";
    "Pool" "Piscina / carril" Pool 620 170 WHITE "";
    "DataObject" "Objeto de datos" Doc 60 74 WHITE "";
    "Table" "Tabla" Class 180 100 SKY "table";
    "View" "Vista" Class 170 80 SAGE "view";
    "Procedure" "Procedimiento" Class 170 60 SAND "procedure";
    "Topic" "Idea" Topic 140 44 SAND "";
    "MainTopic" "Idea central" Topic 180 60 YEL "";
    "Block" "Bloque" Class 160 80 CREAM "block";
    "ConstraintBlock" "Bloque de restricción" Class 160 70 SAGE "constraint";
    "ValueType" "Tipo de valor" Class 140 60 SKY "valueType";
    "SysReq" "Requisito (SysML)" Requirement 190 82 SAGE "requirement";
    "BizActor" "Actor de negocio" Archi 140 60 YEL "";
    "BizProcess" "Proceso de negocio" Archi 140 60 YEL "";
    "BizService" "Servicio de negocio" Archi 140 60 YEL "";
    "AppComponent" "Componente de aplicación" Archi 150 60 SKY "";
    "AppService" "Servicio de aplicación" Archi 150 60 SKY "";
    "TechNode" "Nodo tecnológico" Archi 140 60 SAGE "";
    "TechService" "Servicio tecnológico" Archi 140 60 SAGE "";
    "Capability" "Capacidad" Archi 140 60 SAND "";
    "Goal" "Objetivo" Archi 140 60 LILAC "";
    "UiWindow" "Ventana" Window 340 260 WHITE "";
    "UiButton" "Botón" Button 100 32 SAND "";
    "UiField" "Campo de texto" Field 180 46 WHITE "";
    "UiList" "Lista" List 180 110 WHITE "";
    "UiCheck" "Casilla" Check 150 24 WHITE "";
    // Estructura compuesta, perfiles, tiempo e interacción
    "Part" "Parte" Class 130 60 CREAM "part";
    "PortSquare" "Puerto" Square 18 18 WHITE "";
    "Stereotype" "Estereotipo" Class 150 70 LILAC "stereotype";
    "Metaclass" "Metaclase" Class 150 60 WHITE "metaclass";
    "TimingLine" "Línea de tiempo" Timing 480 130 CREAM "";
    "InteractionUse" "Uso de interacción" FrameRef 180 70 WHITE "ref";
    "Region" "Región" Frame 300 180 WHITE "";
    "EntryPoint" "Punto de entrada" Port 20 20 WHITE "";
    "ExitPoint" "Punto de salida" FlowFinal 22 22 WHITE "";
    "TimeSignal" "Señal de tiempo" Hourglass 30 40 WHITE "";
    // Diagramas de flujo y de datos
    "FcTerminal" "Inicio o fin" Topic 130 44 SAGE "";
    "FcProcess" "Proceso" Box 140 56 CREAM "";
    "FcDecision" "Pregunta" DiamondText 130 86 YEL "";
    "FcData" "Entrada o salida" Para 140 54 SKY "";
    "FcDocument" "Documento" Wave 130 64 WHITE "";
    "FcManual" "Operación manual" Trap 140 54 SAND "";
    "FcPrep" "Preparación" Hex 140 54 LILAC "";
    "FcSub" "Subproceso" SubProc 140 56 CREAM "";
    "FcLink" "Conector" Circle 40 40 WHITE "";
    "DfProcess" "Proceso de datos" Circle 104 104 CREAM "";
    "DfStore" "Almacén de datos (flujo)" OpenBox 160 44 SKY "";
    "DfExternal" "Entidad externa" Box 130 60 SAND "";
    "DfGate" "Transportador" GwPlus 40 40 YEL "";
    // Modelos de amenazas
    "TmBoundary" "Límite de confianza" DashFrame 320 220 WHITE "";
    "Threat" "Amenaza" Issue 190 82 ROSE "threat";
    "Mitigation" "Mitigación" Issue 190 82 SAGE "mitigation";
    // Datos: conceptual, documentos y grafos
    "ErEntity" "Entidad (ER)" Box 130 54 SKY "";
    "ErWeak" "Entidad débil" DoubleBox 130 54 SKY "";
    "ErAttr" "Atributo (ER)" UseCase 110 44 CREAM "";
    "ErKey" "Atributo clave" UseCase 110 44 YEL "";
    "ErRel" "Relación (ER)" DiamondText 130 74 ROSE "";
    "DbCollection" "Colección de documentos" Class 170 90 SAGE "collection";
    "Sequence" "Secuencia de números" Class 150 60 SAND "sequence";
    "DbFunction" "Función de base de datos" Class 170 60 SAND "function";
    "DbTrigger" "Disparador" Class 160 60 ROSE "trigger";
    "DbPackage" "Paquete de base de datos" Class 160 60 LILAC "dbpackage";
    // XML y servicios
    "XsdComplex" "Tipo complejo" Class 160 80 CREAM "XSDcomplexType";
    "XsdSimple" "Tipo simple" Class 150 60 SAGE "XSDsimpleType";
    "XsdElement" "Elemento XML" Class 160 60 SKY "XSDtopLevelElement";
    "XsdGroup" "Grupo XML" Class 150 60 LILAC "XSDgroup";
    "WsService" "Servicio web" Class 170 70 SKY "WSDLservice";
    "WsPort" "Tipo de puerto" Class 170 80 CREAM "WSDLportType";
    "WsMessage" "Mensaje de servicio" Class 160 70 SAND "WSDLmessage";
    "WsBinding" "Enlace de servicio" Class 160 60 SAGE "WSDLbinding";
    // Decisiones
    "DmnDecision" "Decisión de negocio" Box 160 64 YEL "";
    "DmnInput" "Dato de entrada" Topic 150 46 SKY "";
    "DmnKnowledge" "Conocimiento de negocio" Clip 160 60 SAGE "";
    "DmnSource" "Fuente de conocimiento" Wave 150 64 WHITE "";
    "DmnService" "Servicio de decisión" Frame 320 200 WHITE "";
    // BPMN: más piezas
    "BpmnManual" "Tarea manual" Action 130 64 SKY "manual";
    "BpmnScript" "Tarea de guion" Action 130 64 SKY "script";
    "BpmnRule" "Tarea de regla de negocio" Action 130 64 SKY "businessRule";
    "BpmnSend" "Tarea de envío" Action 130 64 SKY "send";
    "BpmnReceive" "Tarea de recepción" Action 130 64 SKY "receive";
    "BpmnSub" "Subproceso BPMN" Action 170 84 SKY "subProcess";
    "BpmnCall" "Actividad de llamada" Action 150 70 SKY "callActivity";
    "BpmnMessage" "Evento de mensaje" EvMid 34 34 YEL "";
    "BpmnError" "Evento de error" EvEnd 34 34 ROSE "";
    "GatewayEvent" "Compuerta de eventos" GwO 46 46 YEL "";
    "Choreography" "Tarea de coreografía" Banded 160 90 SKY "";
    "Conversation" "Conversación" Hex 120 60 SAND "";
    "Participant" "Participante" Box 140 70 CREAM "";
    "BpmnGroup" "Grupo" DashFrame 300 180 WHITE "";
    // Gestión de casos
    "CmCase" "Caso" Frame 420 280 WHITE "";
    "CmTask" "Tarea de caso" Action 130 60 CREAM "";
    "CmStage" "Etapa" DashFrame 300 180 WHITE "";
    "CmMilestone" "Hito" Topic 130 40 YEL "";
    "CmFile" "Expediente" Doc 56 70 WHITE "";
    "CmSentry" "Condición de entrada" Diamond 24 30 WHITE "";
    // Cadena de procesos y negocio
    "EpcEvent" "Evento (EPC)" Hex 150 56 ROSE "";
    "EpcFunction" "Función (EPC)" Action 150 56 SAGE "";
    "EpcOrg" "Unidad organizativa" UseCase 150 56 YEL "";
    "EpcInfo" "Recurso de información" Box 140 50 SKY "";
    "BpProcess" "Proceso empresarial" Chevron 190 74 SAND "";
    "BpGoal" "Meta" Class 130 60 LILAC "goal";
    "BpResource" "Recurso" Class 130 60 CREAM "resource";
    "ValueStage" "Etapa de valor" Chevron 170 66 SKY "";
    "VsProcess" "Paso de producción" Banded 150 90 CREAM "";
    "VsInventory" "Inventario" Triangle 60 60 YEL "";
    "VsKaizen" "Mejora" Burst 110 80 ROSE "";
    // Estrategia
    "OrgUnit" "Puesto o área" Box 160 58 SKY "";
    "Perspective" "Perspectiva" Pool 620 130 WHITE "";
    "StratGoal" "Objetivo estratégico" UseCase 160 62 SAGE "";
    "Strength" "Fortalezas" ListCard 230 150 SAGE "";
    "Weakness" "Debilidades" ListCard 230 150 ROSE "";
    "Opportunity" "Oportunidades" ListCard 230 150 SKY "";
    "ThreatCard" "Amenazas" ListCard 230 150 YEL "";
    "Persona" "Persona" ListCard 230 160 SAND "";
    "CanvasBlock" "Bloque de lienzo" ListCard 200 150 CREAM "";
    "VennSet" "Conjunto" CircleSoft 200 200 SKY "";
    "RmLane" "Franja" Pool 700 90 WHITE "";
    "RmItem" "Iniciativa" Topic 170 38 SKY "";
    "RmMilestone" "Hito (hoja de ruta)" Diamond 26 26 YEL "";
    "TlEvent" "Acontecimiento" Flag 150 60 SAND "";
    "KbColumn" "Columna" KanbanCol 210 420 WHITE "";
    "KbCard" "Tarjeta" ListCard 180 84 YEL "";
    "Cause" "Causa" Topic 140 38 ROSE "";
    "Effect" "Efecto" Chevron 180 70 YEL "";
    // Gráficos
    "BarChart" "Gráfico de barras" Chart 280 180 WHITE "";
    "PieChart" "Gráfico circular" Chart 220 200 WHITE "";
    "LineChart" "Gráfico de líneas" Chart 280 180 WHITE "";
    "Legend" "Leyenda" Legend 170 140 WHITE "";
    // SysML
    "SysPart" "Propiedad (parte)" Class 140 60 CREAM "part";
    "FlowPort" "Puerto de flujo" Square 20 20 SKY "";
    "ConstraintProp" "Restricción" Action 170 74 SAGE "constraint";
    "SysParam" "Parámetro" Square 18 18 WHITE "";
    "Viewpoint" "Punto de vista" Class 160 70 LILAC "viewpoint";
    // Arquitectura empresarial completa
    "BizRole" "Rol de negocio" Archi 140 60 YEL "";
    "BizCollab" "Colaboración de negocio" Archi 150 60 YEL "";
    "BizInterface" "Interfaz de negocio" Archi 140 60 YEL "";
    "BizFunction" "Función de negocio" Archi 140 60 YEL "";
    "BizInteraction" "Interacción de negocio" Archi 150 60 YEL "";
    "BizEvent" "Suceso de negocio" Archi 140 60 YEL "";
    "BizObject" "Objeto de negocio" Archi 140 60 YEL "";
    "BizContract" "Contrato" Archi 140 60 YEL "";
    "BizRepresentation" "Representación" Archi 140 60 YEL "";
    "BizProduct" "Producto" Archi 140 60 YEL "";
    "AppCollab" "Colaboración de aplicación" Archi 150 60 SKY "";
    "AppInterface" "Interfaz de aplicación" Archi 150 60 SKY "";
    "AppFunction" "Función de aplicación" Archi 150 60 SKY "";
    "AppInteraction" "Interacción de aplicación" Archi 150 60 SKY "";
    "AppProcess" "Proceso de aplicación" Archi 150 60 SKY "";
    "AppEvent" "Suceso de aplicación" Archi 150 60 SKY "";
    "AppData" "Objeto de datos (aplicación)" Archi 150 60 SKY "";
    "TechDevice" "Dispositivo tecnológico" Archi 150 60 SAGE "";
    "TechSoftware" "Software de sistema" Archi 150 60 SAGE "";
    "TechInterface" "Interfaz tecnológica" Archi 150 60 SAGE "";
    "TechPath" "Ruta tecnológica" Archi 140 60 SAGE "";
    "TechNetwork" "Red de comunicación" Archi 150 60 SAGE "";
    "TechFunction" "Función tecnológica" Archi 150 60 SAGE "";
    "TechProcess" "Proceso tecnológico" Archi 150 60 SAGE "";
    "TechEvent" "Suceso tecnológico" Archi 150 60 SAGE "";
    "TechArtifact" "Artefacto tecnológico" Archi 150 60 SAGE "";
    "PhyEquipment" "Equipo" Archi 140 60 SAGE "";
    "PhyFacility" "Instalación" Archi 140 60 SAGE "";
    "PhyDistribution" "Red de distribución" Archi 150 60 SAGE "";
    "PhyMaterial" "Material" Archi 140 60 SAGE "";
    "MotStakeholder" "Interesado" Archi 140 60 LILAC "";
    "MotDriver" "Motivador" Archi 140 60 LILAC "";
    "MotAssessment" "Evaluación" Archi 140 60 LILAC "";
    "MotOutcome" "Resultado" Archi 140 60 LILAC "";
    "MotPrinciple" "Principio" Archi 140 60 LILAC "";
    "MotRequirement" "Requisito (motivación)" Archi 150 60 LILAC "";
    "MotConstraint" "Restricción (motivación)" Archi 150 60 LILAC "";
    "MotMeaning" "Significado" Archi 140 60 LILAC "";
    "MotValue" "Valor" Archi 140 60 LILAC "";
    "StrResource" "Recurso estratégico" Archi 150 60 SAND "";
    "StrValueStream" "Flujo de valor" Archi 150 60 SAND "";
    "StrCourse" "Curso de acción" Archi 150 60 SAND "";
    "ImpWork" "Paquete de trabajo" Archi 150 60 ROSE "";
    "ImpDeliverable" "Entregable" Archi 140 60 ROSE "";
    "ImpEvent" "Suceso de implementación" Archi 150 60 ROSE "";
    "ImpPlateau" "Meseta" Archi 140 60 ROSE "";
    "ImpGap" "Brecha" Archi 140 60 ROSE "";
    // Marcos y dominios
    "UafCapability" "Capacidad (UAF)" Class 170 70 SAND "Capability";
    "UafPerformer" "Ejecutante operativo" Class 170 70 YEL "OperationalPerformer";
    "UafSystem" "Sistema" Class 160 70 SKY "System";
    "UafService" "Especificación de servicio" Class 170 70 SAGE "ServiceSpecification";
    "UafProject" "Proyecto (UAF)" Class 150 60 ROSE "Project";
    "UafStandard" "Norma" Class 150 60 LILAC "Standard";
    "SoaParticipant" "Participante de servicio" Component 170 80 SKY "participant";
    "SoaInterface" "Interfaz de servicio" Class 170 80 SAGE "serviceInterface";
    "SoaContract" "Contrato de servicio" UseCase 170 66 LILAC "serviceContract";
    "SpRole" "Rol de proceso" Actor 60 96 WHITE "";
    "SpTask" "Definición de tarea" Action 140 60 CREAM "task";
    "SpWork" "Producto de trabajo" Artifact 150 64 SKY "workProduct";
    "SpPhase" "Fase" Chevron 170 66 SAND "";
    "OwlClass" "Clase de ontología" UseCase 150 56 YEL "";
    "OwlProperty" "Propiedad de ontología" Box 150 46 SKY "";
    "OwlIndividual" "Individuo" DiamondText 150 70 LILAC "";
    "GmlFeature" "Tipo geográfico" Class 160 80 SAGE "FeatureType";
    "GmlGeometry" "Geometría" Class 150 60 SKY "Geometry";
    "TestSuite" "Conjunto de pruebas" Class 160 70 SAGE "testContext";
    "TestCaseEl" "Caso de prueba" Action 150 60 SAGE "testcase";
    "WebPage" "Página web" Window 340 240 WHITE "";
    "WebForm" "Formulario" DashFrame 280 180 WHITE "";
    "ClientPage" "Página de cliente" Class 150 70 CREAM "client page";
    "ServerPage" "Página de servidor" Class 150 70 SKY "server page";
    // Más controles de pantalla
    "UiPhone" "Teléfono" Phone 220 400 WHITE "";
    "UiRadio" "Opción" Radio 150 24 WHITE "";
    "UiCombo" "Lista desplegable" Combo 180 46 WHITE "";
    "UiTabs" "Pestañas" Tabs 260 160 WHITE "";
    "UiTable" "Tabla de datos" TableUi 280 140 WHITE "";
    "UiImage" "Imagen" ImageUi 140 100 WHITE "";
    "UiLabel" "Texto" LabelUi 140 24 WHITE "";
    "UiSlider" "Deslizador" SliderUi 180 30 WHITE "";
    "UiMenu" "Menú" TabsBar 320 28 WHITE "";
}

pub fn kind(key: &str) -> &'static Kind {
    KINDS.iter().find(|k| k.key == key).unwrap_or(&KINDS[0])
}
pub fn label(key: &str) -> &'static str {
    kind(key).label
}
/// Elementos con atributos y operaciones.
pub fn has_features(key: &str) -> bool {
    matches!(kind(key).shape, Shape::Class | Shape::Object | Shape::Component | Shape::Entity | Shape::Boundary | Shape::Control | Shape::Timing | Shape::Chart | Shape::ListCard | Shape::Banded | Shape::TableUi | Shape::Tabs | Shape::TabsBar) || key == "Actor"
}
/// Contenedores: se dibujan detrás y arrastran lo que tienen encima.
pub fn is_container(key: &str) -> bool {
    matches!(kind(key).shape, Shape::Frame | Shape::Pool | Shape::Window | Shape::DashFrame | Shape::KanbanCol | Shape::Phone | Shape::CircleSoft | Shape::Tabs)
}
pub fn is_table(key: &str) -> bool {
    matches!(key, "Table" | "View")
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum End { None, Open, Filled, Triangle, Diamond, FilledDiamond, Crow, One, Circle, Nested }

pub struct ConnKind {
    pub key: &'static str,
    pub label: &'static str,
    pub dashed: bool,
    pub src: End,
    pub dst: End,
    pub text: &'static str,
}
macro_rules! conns { ($($k:literal $l:literal $d:literal $a:ident $b:ident $t:literal;)*) => {
    pub static CONNS: &[ConnKind] = &[$(ConnKind { key: $k, label: $l, dashed: $d, src: End::$a, dst: End::$b, text: $t }),*];
} }
conns! {
    "Association" "Asociación" false None None "";
    "DirectedAssociation" "Asociación dirigida" false None Open "";
    "Generalization" "Generalización" false None Triangle "";
    "Realization" "Realización" true None Triangle "";
    "Aggregation" "Agregación" false None Diamond "";
    "Composition" "Composición" false None FilledDiamond "";
    "Dependency" "Dependencia" true None Open "";
    "Usage" "Uso" true None Open "«use»";
    "Include" "Inclusión" true None Open "«include»";
    "Extend" "Extensión" true None Open "«extend»";
    "Trace" "Trazabilidad" true None Open "«trace»";
    "Satisfy" "Satisface" true None Open "«satisfy»";
    "Verify" "Verifica" true None Open "«verify»";
    "NoteLink" "Enlace a nota" true None None "";
    "Nesting" "Anidamiento" false None Nested "";
    "Flow" "Flujo de control" false None Open "";
    "ObjectFlow" "Flujo de objeto" true None Open "";
    "Transition" "Transición" false None Open "";
    "Message" "Mensaje" false None Filled "";
    "AsyncMessage" "Mensaje asíncrono" false None Open "";
    "Reply" "Respuesta" true None Open "";
    "SequenceFlow" "Flujo de secuencia" false None Filled "";
    "MessageFlow" "Flujo de mensaje" true Circle Open "";
    "ForeignKey" "Clave foránea" false Crow One "";
    "Assembly" "Ensamblado" false None Circle "";
    "Deployment" "Despliegue" true None Open "«deploy»";
    "CommunicationPath" "Ruta de comunicación" false None None "";
    "Branch" "Rama" false None None "";
    "Serving" "Sirve a" false None Open "";
    "Assignment" "Asignación" false Circle Filled "";
    "Access" "Acceso" true None Open "";
    "Influence" "Influencia" true None Open "";
    "Triggering" "Desencadena" false None Filled "";
    "Specialization" "Especialización" false None Triangle "";
    "InformationFlow" "Flujo de información" true None Filled "«flow»";
    "Binding" "Vinculación" false None None "«equal»";
    "ItemFlow" "Flujo de elementos" false None Filled "";
    "ExtensionMeta" "Extensión de metaclase" false None Filled "";
    "InfoRequirement" "Necesita información" false None Filled "";
    "KnowledgeRequirement" "Necesita conocimiento" true None Open "";
    "AuthorityRequirement" "Autoridad" true None Circle "";
    "DeriveReqt" "Deriva" true None Open "«deriveReqt»";
    "Refine" "Refina" true None Open "«refine»";
    "Copy" "Copia" true None Open "«copy»";
    "Mitigates" "Mitiga" true None Open "«mitigate»";
    "Threatens" "Amenaza a" true None Open "«threaten»";
    "Merge" "Fusión de paquetes" true None Open "«merge»";
    "Import" "Importación de paquetes" true None Open "«import»";
    "Invokes" "Invoca" true None Open "«invokes»";
    "Precedes" "Precede" true None Open "«precedes»";
    "OwlObject" "Propiedad de objeto" false None Open "";
    "ReportsTo" "Depende de" false None None "";
    "Overlap" "Causa y efecto" false None Filled "";
}
pub fn conn(key: &str) -> &'static ConnKind {
    CONNS.iter().find(|k| k.key == key).unwrap_or(&CONNS[0])
}
pub fn conn_label(key: &str) -> &'static str {
    conn(key).label
}
pub fn is_message(key: &str) -> bool {
    matches!(key, "Message" | "AsyncMessage" | "Reply")
}

pub struct DiagramKind {
    pub key: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    pub about: &'static str,
    pub elements: &'static [&'static str],
    pub conns: &'static [&'static str],
}
pub static DIAGRAMS: &[DiagramKind] = &[
    DiagramKind { key: "Class", label: "Clases", group: "UML estructural", about: "Clases, interfaces y sus relaciones",
        elements: &["Class", "Interface", "Enumeration", "DataType", "Signal", "Package", "Note"],
        conns: &["Association", "DirectedAssociation", "Generalization", "Realization", "Aggregation", "Composition", "Dependency", "Nesting", "NoteLink"] },
    DiagramKind { key: "Object", label: "Objetos", group: "UML estructural", about: "Instancias concretas y sus enlaces",
        elements: &["Object", "Actor", "Note"], conns: &["Association", "Dependency", "NoteLink"] },
    DiagramKind { key: "Package", label: "Paquetes", group: "UML estructural", about: "Organización del sistema en paquetes",
        elements: &["Package", "Class", "Note"], conns: &["Dependency", "Usage", "Import", "Merge", "Nesting", "NoteLink"] },
    DiagramKind { key: "Component", label: "Componentes", group: "UML estructural", about: "Piezas de software e interfaces",
        elements: &["Component", "ProvidedInterface", "Interface", "Artifact", "Package", "Boundary", "Note"],
        conns: &["Dependency", "Usage", "Realization", "Assembly", "Association", "NoteLink"] },
    DiagramKind { key: "Deployment", label: "Despliegue", group: "UML estructural", about: "Servidores, dispositivos y artefactos",
        elements: &["Node", "Device", "ExecutionEnvironment", "Artifact", "Component", "DataStore", "Note"],
        conns: &["CommunicationPath", "Deployment", "Dependency", "NoteLink"] },
    DiagramKind { key: "Composite", label: "Estructura compuesta", group: "UML estructural", about: "Partes internas y puertos de una clase",
        elements: &["Class", "Part", "PortSquare", "Interface", "ProvidedInterface", "Collaboration", "Note"], conns: &["Assembly", "Association", "Dependency", "Realization", "NoteLink"] },
    DiagramKind { key: "Profile", label: "Perfil UML", group: "UML estructural", about: "Estereotipos propios y lo que amplían",
        elements: &["Stereotype", "Metaclass", "Enumeration", "Package", "Note"], conns: &["ExtensionMeta", "Generalization", "Association", "Import", "NoteLink"] },
    DiagramKind { key: "UseCase", label: "Casos de uso", group: "UML de comportamiento", about: "Qué puede hacer cada actor",
        elements: &["Actor", "UseCase", "Collaboration", "Boundary", "Package", "Note"],
        conns: &["Association", "Include", "Extend", "Generalization", "Realization", "Invokes", "Precedes", "NoteLink"] },
    DiagramKind { key: "Activity", label: "Actividades", group: "UML de comportamiento", about: "Pasos, decisiones y flujos",
        elements: &["Initial", "Action", "Activity", "Decision", "Fork", "SendSignal", "ReceiveSignal", "DataStore", "Object", "Partition", "ActivityFinal", "FlowFinal", "Note"],
        conns: &["Flow", "ObjectFlow", "Dependency", "NoteLink"] },
    DiagramKind { key: "State", label: "Máquina de estados", group: "UML de comportamiento", about: "Estados y transiciones",
        elements: &["Initial", "State", "Region", "Decision", "Fork", "History", "EntryPoint", "ExitPoint", "ActivityFinal", "Note"], conns: &["Transition", "NoteLink"] },
    DiagramKind { key: "Sequence", label: "Secuencia", group: "UML de interacción", about: "Mensajes en el tiempo",
        elements: &["ActorLifeline", "Lifeline", "Fragment", "Note"], conns: &["Message", "AsyncMessage", "Reply", "NoteLink"] },
    DiagramKind { key: "Communication", label: "Comunicación", group: "UML de interacción", about: "Objetos que colaboran",
        elements: &["Object", "Actor", "BoundaryClass", "ControlClass", "EntityClass", "Note"], conns: &["Association", "DirectedAssociation", "NoteLink"] },
    DiagramKind { key: "Timing", label: "Tiempos", group: "UML de interacción", about: "Cómo cambia cada participante con el tiempo",
        elements: &["TimingLine", "Note"], conns: &["AsyncMessage", "NoteLink"] },
    DiagramKind { key: "InteractionOverview", label: "Vista global de interacción", group: "UML de interacción", about: "Interacciones enlazadas como una actividad",
        elements: &["Initial", "InteractionUse", "Fragment", "Decision", "Fork", "ActivityFinal", "Note"], conns: &["Flow", "NoteLink"] },
    DiagramKind { key: "Requirements", label: "Requisitos", group: "Análisis", about: "Requisitos y su trazabilidad",
        elements: &["Requirement", "FunctionalReq", "NonFunctionalReq", "Feature", "Issue", "Change", "Risk", "UseCase", "Class", "Note"],
        conns: &["Trace", "Realization", "Satisfy", "Verify", "Aggregation", "Dependency", "NoteLink"] },
    DiagramKind { key: "MindMap", label: "Mapa mental", group: "Análisis", about: "Ideas conectadas",
        elements: &["MainTopic", "Topic", "Note"], conns: &["Branch", "NoteLink"] },
    DiagramKind { key: "Robustness", label: "Robustez", group: "Análisis", about: "Pantallas, controles y entidades",
        elements: &["Actor", "BoundaryClass", "ControlClass", "EntityClass", "Note"], conns: &["Association", "DirectedAssociation", "NoteLink"] },
    DiagramKind { key: "Flowchart", label: "Diagrama de flujo", group: "Análisis", about: "Pasos y decisiones con símbolos clásicos",
        elements: &["FcTerminal", "FcProcess", "FcDecision", "FcData", "FcDocument", "FcManual", "FcPrep", "FcSub", "FcLink", "Note"], conns: &["Flow", "NoteLink"] },
    DiagramKind { key: "DataFlow", label: "Flujo de datos", group: "Análisis", about: "De dónde vienen los datos y a dónde van",
        elements: &["DfProcess", "DfStore", "DfExternal", "DfGate", "Note"], conns: &["ObjectFlow", "Flow", "NoteLink"] },
    DiagramKind { key: "ThreatModel", label: "Modelo de amenazas", group: "Análisis", about: "Riesgos de seguridad y cómo se mitigan",
        elements: &["DfProcess", "DfStore", "DfExternal", "TmBoundary", "Threat", "Mitigation", "Note"], conns: &["ObjectFlow", "Threatens", "Mitigates", "NoteLink"] },
    DiagramKind { key: "Cause", label: "Causa y efecto", group: "Análisis", about: "Causas que llevan a un problema",
        elements: &["Effect", "Cause", "Note"], conns: &["Overlap", "Branch", "NoteLink"] },
    DiagramKind { key: "Testing", label: "Pruebas del sistema", group: "Análisis", about: "Conjuntos y casos de prueba",
        elements: &["TestSuite", "TestCaseEl", "Requirement", "Class", "Issue", "Note"], conns: &["Verify", "Dependency", "Aggregation", "Trace", "NoteLink"] },
    DiagramKind { key: "Bpmn", label: "Proceso BPMN", group: "Negocio y arquitectura", about: "Procesos de negocio",
        elements: &["BpmnStart", "BpmnTask", "BpmnUserTask", "BpmnServiceTask", "GatewayX", "GatewayPlus", "GatewayO", "BpmnMid", "BpmnTimer", "BpmnEnd", "Pool", "DataObject", "DataStore", "Note"],
        conns: &["SequenceFlow", "MessageFlow", "ObjectFlow", "NoteLink"] },
    DiagramKind { key: "Archi", label: "Arquitectura empresarial", group: "Negocio y arquitectura", about: "Negocio, aplicaciones y tecnología",
        elements: &["BizActor", "BizProcess", "BizService", "AppComponent", "AppService", "TechNode", "TechService", "Capability", "Goal", "Boundary", "Note"],
        conns: &["Serving", "Assignment", "Realization", "Composition", "Association", "Flow", "NoteLink"] },
    DiagramKind { key: "BpmnCollab", label: "Colaboración BPMN", group: "Negocio y arquitectura", about: "Procesos de varias organizaciones que se envían mensajes",
        elements: &["Pool", "BpmnStart", "BpmnTask", "BpmnSend", "BpmnReceive", "BpmnManual", "BpmnScript", "BpmnRule", "BpmnSub", "BpmnCall", "BpmnMessage", "BpmnError", "GatewayX", "GatewayPlus", "GatewayEvent", "BpmnEnd", "BpmnGroup", "DataObject", "Note"], conns: &["SequenceFlow", "MessageFlow", "ObjectFlow", "NoteLink"] },
    DiagramKind { key: "BpmnChoreo", label: "Coreografía y conversación", group: "Negocio y arquitectura", about: "Quién habla con quién y en qué orden",
        elements: &["BpmnStart", "Choreography", "GatewayX", "GatewayPlus", "BpmnEnd", "Conversation", "Participant", "Note"], conns: &["SequenceFlow", "Association", "MessageFlow", "NoteLink"] },
    DiagramKind { key: "Dmn", label: "Decisiones (DMN)", group: "Negocio y arquitectura", about: "Decisiones, datos de entrada y reglas",
        elements: &["DmnDecision", "DmnInput", "DmnKnowledge", "DmnSource", "DmnService", "Note"], conns: &["InfoRequirement", "KnowledgeRequirement", "AuthorityRequirement", "NoteLink"] },
    DiagramKind { key: "Cmmn", label: "Gestión de casos (CMMN)", group: "Negocio y arquitectura", about: "Trabajo que no sigue un orden fijo",
        elements: &["CmCase", "CmStage", "CmTask", "CmMilestone", "CmFile", "CmSentry", "Note"], conns: &["Dependency", "NoteLink"] },
    DiagramKind { key: "Epc", label: "Cadena de procesos (EPC)", group: "Negocio y arquitectura", about: "Eventos y funciones encadenados",
        elements: &["EpcEvent", "EpcFunction", "EpcOrg", "EpcInfo", "GatewayX", "GatewayPlus", "GatewayO", "Note"], conns: &["Flow", "Association", "ObjectFlow", "NoteLink"] },
    DiagramKind { key: "BusinessProcess", label: "Proceso de negocio con metas", group: "Negocio y arquitectura", about: "Procesos con sus metas, recursos y resultados",
        elements: &["BpProcess", "BpGoal", "BpResource", "Actor", "Object", "Note"], conns: &["Flow", "ObjectFlow", "Dependency", "NoteLink"] },
    DiagramKind { key: "ArchiFull", label: "Arquitectura por capas (completa)", group: "Negocio y arquitectura", about: "Estrategia, motivación, negocio, aplicación, tecnología, física e implantación",
        elements: &["StrResource", "StrValueStream", "StrCourse", "Capability", "MotStakeholder", "MotDriver", "MotAssessment", "Goal", "MotOutcome", "MotPrinciple", "MotRequirement", "MotConstraint", "MotMeaning", "MotValue",
            "BizActor", "BizRole", "BizCollab", "BizInterface", "BizProcess", "BizFunction", "BizInteraction", "BizEvent", "BizService", "BizObject", "BizContract", "BizRepresentation", "BizProduct",
            "AppComponent", "AppCollab", "AppInterface", "AppFunction", "AppInteraction", "AppProcess", "AppEvent", "AppService", "AppData",
            "TechNode", "TechDevice", "TechSoftware", "TechInterface", "TechPath", "TechNetwork", "TechFunction", "TechProcess", "TechEvent", "TechService", "TechArtifact", "PhyEquipment", "PhyFacility", "PhyDistribution", "PhyMaterial",
            "ImpWork", "ImpDeliverable", "ImpEvent", "ImpPlateau", "ImpGap", "Boundary", "Note"],
        conns: &["Serving", "Access", "Influence", "Triggering", "Flow", "Assignment", "Realization", "Specialization", "Composition", "Aggregation", "Association", "NoteLink"] },
    DiagramKind { key: "OrgChart", label: "Organigrama", group: "Estrategia", about: "Puestos y áreas",
        elements: &["OrgUnit", "Note"], conns: &["ReportsTo", "NoteLink"] },
    DiagramKind { key: "ValueChain", label: "Cadena de valor", group: "Estrategia", about: "Etapas que agregan valor",
        elements: &["ValueStage", "BpGoal", "Note"], conns: &["Flow", "Dependency", "NoteLink"] },
    DiagramKind { key: "ValueStream", label: "Mapa de flujo de valor", group: "Estrategia", about: "Producción, inventarios y mejoras",
        elements: &["VsProcess", "VsInventory", "VsKaizen", "DfExternal", "Note"], conns: &["Flow", "InformationFlow", "NoteLink"] },
    DiagramKind { key: "Strategy", label: "Mapa estratégico", group: "Estrategia", about: "Objetivos por perspectiva",
        elements: &["Perspective", "StratGoal", "Note"], conns: &["Influence", "Flow", "NoteLink"] },
    DiagramKind { key: "Swot", label: "Análisis FODA", group: "Estrategia", about: "Fortalezas, oportunidades, debilidades y amenazas",
        elements: &["Strength", "Weakness", "Opportunity", "ThreatCard", "Note"], conns: &["NoteLink"] },
    DiagramKind { key: "Canvas", label: "Lienzo de negocio", group: "Estrategia", about: "Bloques del modelo de negocio y personas",
        elements: &["CanvasBlock", "Persona", "Note"], conns: &["Association", "NoteLink"] },
    DiagramKind { key: "Venn", label: "Diagrama de Venn", group: "Estrategia", about: "Conjuntos que se cruzan",
        elements: &["VennSet", "Note"], conns: &["NoteLink"] },
    DiagramKind { key: "Roadmap", label: "Hoja de ruta", group: "Estrategia", about: "Iniciativas e hitos en el tiempo",
        elements: &["RmLane", "RmItem", "RmMilestone", "TlEvent", "Note"], conns: &["Dependency", "NoteLink"] },
    DiagramKind { key: "Kanban", label: "Tablero Kanban", group: "Estrategia", about: "Tarjetas en columnas",
        elements: &["KbColumn", "KbCard", "Note"], conns: &["Dependency", "NoteLink"] },
    DiagramKind { key: "Dashboard", label: "Gráficos y tableros", group: "Estrategia", about: "Barras, líneas y círculos con tus datos",
        elements: &["BarChart", "LineChart", "PieChart", "Legend", "Note"], conns: &["NoteLink"] },
    DiagramKind { key: "Database", label: "Modelo de datos", group: "Bases de datos", about: "Tablas, columnas y claves",
        elements: &["Table", "View", "Procedure", "Note"], conns: &["ForeignKey", "Dependency", "NoteLink"] },
    DiagramKind { key: "Erd", label: "Entidad-relación", group: "Bases de datos", about: "Modelo conceptual de los datos",
        elements: &["ErEntity", "ErWeak", "ErAttr", "ErKey", "ErRel", "Note"], conns: &["Association", "Generalization", "NoteLink"] },
    DiagramKind { key: "DbObjects", label: "Objetos de base de datos", group: "Bases de datos", about: "Funciones, disparadores, secuencias y colecciones",
        elements: &["Table", "View", "Procedure", "DbFunction", "DbTrigger", "Sequence", "DbPackage", "DbCollection", "Note"], conns: &["ForeignKey", "Dependency", "NoteLink"] },
    DiagramKind { key: "Xsd", label: "Esquema XML", group: "Servicios y esquemas", about: "Tipos y elementos de un esquema XSD",
        elements: &["XsdElement", "XsdComplex", "XsdSimple", "XsdGroup", "Enumeration", "Note"], conns: &["Association", "Aggregation", "Generalization", "NoteLink"] },
    DiagramKind { key: "Wsdl", label: "Servicio web (WSDL)", group: "Servicios y esquemas", about: "Servicios, puertos y mensajes",
        elements: &["WsService", "WsBinding", "WsPort", "WsMessage", "Note"], conns: &["Dependency", "Realization", "Association", "NoteLink"] },
    DiagramKind { key: "Soa", label: "Arquitectura de servicios", group: "Servicios y esquemas", about: "Participantes, contratos e interfaces",
        elements: &["SoaParticipant", "SoaInterface", "SoaContract", "PortSquare", "WsMessage", "Capability", "Note"], conns: &["Realization", "Usage", "Assembly", "Dependency", "NoteLink"] },
    DiagramKind { key: "Ontology", label: "Ontología", group: "Servicios y esquemas", about: "Conceptos, propiedades e individuos",
        elements: &["OwlClass", "OwlProperty", "OwlIndividual", "Note"], conns: &["Generalization", "OwlObject", "Dependency", "NoteLink"] },
    DiagramKind { key: "Geo", label: "Modelo geográfico (GML)", group: "Servicios y esquemas", about: "Tipos geográficos y su geometría",
        elements: &["GmlFeature", "GmlGeometry", "Enumeration", "DataType", "Note"], conns: &["Association", "Aggregation", "Generalization", "NoteLink"] },
    DiagramKind { key: "SysmlBlock", label: "Bloques SysML", group: "Ingeniería de sistemas", about: "Bloques, valores y restricciones",
        elements: &["Block", "ConstraintBlock", "ValueType", "Interface", "Actor", "Note"],
        conns: &["Association", "Composition", "Aggregation", "Generalization", "Dependency", "NoteLink"] },
    DiagramKind { key: "SysmlReq", label: "Requisitos SysML", group: "Ingeniería de sistemas", about: "Requisitos verificables",
        elements: &["SysReq", "Block", "UseCase", "TestCaseEl", "Note"], conns: &["Satisfy", "Verify", "DeriveReqt", "Refine", "Copy", "Trace", "Nesting", "NoteLink"] },
    DiagramKind { key: "SysmlIbd", label: "Bloques internos SysML", group: "Ingeniería de sistemas", about: "Partes de un bloque y cómo se conectan",
        elements: &["SysPart", "FlowPort", "PortSquare", "Block", "Note"], conns: &["Assembly", "ItemFlow", "Binding", "NoteLink"] },
    DiagramKind { key: "SysmlPar", label: "Paramétrico SysML", group: "Ingeniería de sistemas", about: "Ecuaciones que unen valores; se pueden calcular",
        elements: &["ConstraintProp", "SysParam", "SysPart", "ValueType", "Note"], conns: &["Binding", "NoteLink"] },
    DiagramKind { key: "SysmlView", label: "Paquetes y vistas SysML", group: "Ingeniería de sistemas", about: "Organización y puntos de vista",
        elements: &["Package", "Viewpoint", "View", "Block", "Note"], conns: &["Dependency", "Import", "Realization", "NoteLink"] },
    DiagramKind { key: "Uaf", label: "Marco de defensa e industria (UAF)", group: "Ingeniería de sistemas", about: "Capacidades, ejecutantes, sistemas y normas",
        elements: &["UafCapability", "UafPerformer", "UafSystem", "UafService", "UafProject", "UafStandard", "Note"], conns: &["Realization", "InformationFlow", "Dependency", "Composition", "NoteLink"] },
    DiagramKind { key: "Spem", label: "Proceso de desarrollo (SPEM)", group: "Ingeniería de sistemas", about: "Roles, tareas y productos de trabajo",
        elements: &["SpPhase", "SpRole", "SpTask", "SpWork", "Note"], conns: &["Association", "Flow", "Dependency", "NoteLink"] },
    DiagramKind { key: "Wireframe", label: "Boceto de pantalla", group: "Interfaz de usuario", about: "Ventanas, botones y campos",
        elements: &["UiWindow", "UiButton", "UiField", "UiCombo", "UiList", "UiCheck", "UiRadio", "UiTabs", "UiTable", "UiImage", "UiLabel", "UiSlider", "UiMenu", "Note"], conns: &["DirectedAssociation", "NoteLink"] },
    DiagramKind { key: "Mobile", label: "Pantallas de teléfono", group: "Interfaz de usuario", about: "Bocetos para teléfonos y tabletas",
        elements: &["UiPhone", "UiLabel", "UiButton", "UiField", "UiList", "UiImage", "UiRadio", "UiCheck", "UiSlider", "Note"], conns: &["DirectedAssociation", "NoteLink"] },
    DiagramKind { key: "Web", label: "Sitio web", group: "Interfaz de usuario", about: "Páginas, formularios y navegación",
        elements: &["WebPage", "WebForm", "ClientPage", "ServerPage", "UiMenu", "UiButton", "UiField", "UiCombo", "UiImage", "UiTable", "UiTabs", "Note"], conns: &["DirectedAssociation", "Dependency", "NoteLink"] },
    DiagramKind { key: "Whiteboard", label: "Pizarra", group: "Interfaz de usuario", about: "Dibujo libre a mano",
        elements: &["FcProcess", "FcDecision", "FcLink", "VennSet", "UiLabel", "Topic", "KbCard", "Actor", "Note"], conns: &["Flow", "Association", "Branch", "NoteLink"] },
];
pub const GROUPS: &[&str] = &["UML estructural", "UML de comportamiento", "UML de interacción", "Análisis", "Negocio y arquitectura", "Estrategia", "Bases de datos", "Servicios y esquemas", "Ingeniería de sistemas", "Interfaz de usuario"];
pub fn diagram(key: &str) -> &'static DiagramKind {
    DIAGRAMS.iter().find(|k| k.key == key).unwrap_or(&DIAGRAMS[0])
}
pub const COMMON_CONNS: &[&str] = &["Association", "Dependency", "Trace", "Realization", "NoteLink"];

pub const STATUSES: &[&str] = &["Propuesto", "Aprobado", "En desarrollo", "Implementado", "Validado", "Obsoleto"];
pub const LEVELS: &[&str] = &["Alta", "Media", "Baja"];
