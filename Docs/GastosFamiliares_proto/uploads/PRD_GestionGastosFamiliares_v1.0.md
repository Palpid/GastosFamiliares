# PRD — Aplicación de Gestión de Gastos Familiares
**Versión:** 1.0  
**Estado:** Borrador  
**Fecha:** Mayo 2026  

---

## 1. Introducción / Visión general

La aplicación de gestión de gastos familiares es un sistema local instalable en entorno doméstico privado que permite registrar, clasificar, analizar y repartir gastos familiares a partir del detalle real de los tickets de compra.

La propuesta diferencial del producto es el uso de modelos de visión/IA para interpretar fotografías de tickets, extraer sus líneas de detalle, normalizar productos y clasificar gastos. A diferencia de soluciones basadas en movimientos bancarios agregados, este sistema entiende el consumo real: qué productos se compran, en qué cantidades, a qué precios, en qué establecimientos y con qué reparto entre miembros de la familia.

La interfaz principal de captura es Telegram. El backoffice web (React) permite revisión, corrección, configuración y análisis. El backend está construido en ASP.NET Core / C# con arquitectura hexagonal, agnóstica del modelo de IA de visión utilizado.

---

## 2. Objetivos / Metas

### 2.1 Objetivo principal

Construir una aplicación web local que permita a una familia registrar y analizar sus gastos reales a partir del detalle de los tickets, incluyendo productos, cantidades, importes, tipos de IVA, locales, proveedores, miembros participantes, aportaciones y repartos.

### 2.2 Objetivos SMART

| # | Objetivo | Métrica | Plazo |
|---|----------|---------|-------|
| O1 | Procesar tickets automáticamente con alta precisión | ≥ 90% de tickets procesados correctamente sin necesidad de corrección manual | Desde v1.0 en producción |
| O2 | Cubrir el volumen familiar real de uso | Soportar ≥ 50 tickets semanales sin degradación de rendimiento | Desde v1.0 en producción |
| O3 | Reducir el tiempo de registro de un ticket | Validación desde Telegram en < 60 segundos desde el envío de la foto | Desde v1.0 en producción |
| O4 | Consolidar el ciclo completo de valor | 100% del flujo captura → procesamiento → validación → corrección → reparto → informe operativo | MVP |
| O5 | Adopción familiar completa | Todos los miembros adultos registrando tickets activamente en ≤ 4 semanas desde instalación | Post-lanzamiento |

### 2.3 Objetivos secundarios

- Normalizar productos leídos en artículos genéricos reutilizables entre tickets.
- Clasificar locales, proveedores y tickets por tipología de gasto de forma consistente.
- Separar claramente el concepto de gasto (quién consume) del concepto de aportación (quién paga).
- Sentar las bases técnicas para futuras integraciones con extractos bancarios, impuestos y comparadores de precios.

---

## 3. Público objetivo / Personas de usuario

### 3.1 Contexto de uso

El sistema está diseñado para uso doméstico privado. No es un producto SaaS ni multiempresa. Todos los usuarios pertenecen a la misma unidad familiar y comparten la misma instalación local.

### 3.2 Personas

#### Persona A — Administrador del sistema

**Perfil:** Miembro adulto con rol técnico o de gestión dentro del hogar. Configurador principal del sistema.

**Motivación:** Tener visibilidad y control total sobre los gastos familiares, normalizar el catálogo de productos y proveedores, y gestionar los repartos entre miembros.

**Capacidades:**
- Gestión completa de miembros, tickets, proveedores, locales, productos, categorías y repartos.
- Configuración del sistema: identificadores Telegram autorizados, artículos genéricos, categorías iniciales, reglas de normalización.
- Acceso a todos los informes y estadísticas.
- Gestión de gastos periódicos.
- Revisión y eliminación de tickets duplicados o erróneos.

**Frustraciones actuales:** No sabe exactamente en qué gasta la familia ni quién aporta más. Las herramientas actuales (hojas de cálculo, apps bancarias) no ofrecen el nivel de detalle que necesita.

---

#### Persona B — Miembro adulto de la familia

**Perfil:** Adulto que convive en el hogar y realiza compras regularmente.

**Motivación:** Registrar sus compras con el mínimo esfuerzo posible y conocer su participación en el gasto familiar.

**Capacidades:**
- Enviar tickets por Telegram y validar el resultado rápidamente.
- Registrar gastos manuales desde Telegram y desde el backoffice.
- Consultar sus propios gastos y los familiares según permisos.
- Participar en repartos de gastos y aportaciones.
- Editar o corregir gastos desde el backoffice si tiene permisos asignados.

**Frustraciones actuales:** Registrar gastos es tedioso y acaba sin hacerse. No hay forma clara de ver quién paga qué dentro del hogar.

---

#### Persona C — Miembro menor / niño

**Perfil:** Menor de edad que convive en el hogar y puede realizar compras ocasionales.

**Motivación:** Registrar un gasto de forma simple cuando se le pide.

**Capacidades:**
- Enviar tickets por Telegram (si está autorizado).
- Registrar gastos básicos si el administrador lo habilita.
- Quedar identificado como persona que realiza el gasto.

**Restricciones:**
- Sin acceso a configuraciones globales.
- Sin capacidad de eliminar tickets.
- Sin capacidad de modificar reglas de clasificación, proveedores o repartos sin supervisión.

---

## 4. Historias de usuario principales

### HU-01 — Captura de ticket por Telegram
**Como** miembro familiar autorizado,  
**quiero** fotografiar un ticket y enviarlo por Telegram,  
**para** que el sistema lo procese automáticamente sin que yo tenga que introducir los datos manualmente.

**Criterios de aceptación:**
- El bot acepta la imagen y confirma la recepción inmediatamente.
- El procesamiento ocurre de forma asíncrona.
- El resultado se devuelve al usuario vía Telegram con un resumen y botones de validación.
- Si el ticket es rechazado o no se puede procesar, se notifica al usuario.

---

### HU-02 — Validación rápida desde Telegram
**Como** miembro familiar,  
**quiero** confirmar o rechazar el resultado del procesamiento de un ticket desde Telegram,  
**para** no tener que acceder al backoffice web para tickets correctamente leídos.

**Criterios de aceptación:**
- El bot presenta un resumen del ticket procesado: proveedor, fecha, total, número de líneas.
- El usuario puede confirmar (✅), rechazar (❌) o marcar para revisión posterior (🔄).
- Los tickets confirmados quedan en estado "validado".
- Los tickets rechazados o pendientes quedan encolados para revisión en el backoffice.

---

### HU-03 — Revisión y corrección en backoffice
**Como** administrador o miembro con permisos,  
**quiero** revisar y corregir los datos de un ticket desde el backoffice web,  
**para** asegurar que la información procesada es correcta antes de que participe en informes.

**Criterios de aceptación:**
- La pantalla de detalle muestra la imagen original del ticket junto a los datos extraídos.
- Todos los campos son editables: cabecera, líneas, productos, cantidades, importes, IVA.
- Los cambios se guardan correctamente y se reflejan en los informes.
- Se puede asociar un producto leído a un artículo genérico existente o crear uno nuevo.

---

### HU-04 — Registro manual de gasto
**Como** miembro familiar,  
**quiero** registrar un gasto manualmente (sin ticket físico),  
**para** cubrir situaciones donde no hay imagen disponible (gastos en efectivo, servicios, etc.).

**Criterios de aceptación:**
- El gasto manual se puede registrar desde Telegram (comando o flujo guiado) y desde el backoffice.
- Campos mínimos: importe, fecha, proveedor o descripción, categoría, miembro registrador.
- El gasto manual queda claramente identificado como tal en el sistema.

---

### HU-05 — Reparto de gasto y aportación
**Como** administrador,  
**quiero** definir quién asume cada gasto y quién lo paga efectivamente,  
**para** tener una visión real del esfuerzo económico de cada miembro familiar.

**Criterios de aceptación:**
- Para cada ticket se pueden definir dos repartos independientes: gasto (quién consume) y aportación (quién paga).
- El reparto puede ser por porcentaje o por importe absoluto.
- El sistema valida que los repartos cuadran con el total del ticket.
- Por defecto, el 100% del gasto y la aportación se asigna al miembro que registra el ticket.

---

### HU-06 — Normalización de productos
**Como** administrador,  
**quiero** asociar los productos leídos en tickets a artículos genéricos estándar,  
**para** poder comparar el consumo de un mismo tipo de producto entre distintos proveedores y periodos.

**Criterios de aceptación:**
- El sistema sugiere automáticamente un artículo genérico para cada producto leído.
- El administrador puede aceptar, modificar o crear un nuevo artículo genérico.
- Las equivalencias confirmadas se reutilizan automáticamente en futuros tickets.
- El catálogo de artículos genéricos es gestionable desde el backoffice.

---

### HU-07 — Gastos periódicos
**Como** administrador,  
**quiero** definir gastos recurrentes (alquiler, suscripciones, suministros),  
**para** que el sistema los contemple en los informes sin necesidad de registrarlos manualmente cada mes.

**Criterios de aceptación:**
- Se puede definir un gasto periódico con: descripción, importe, periodicidad, fecha prevista, categoría, reparto.
- Los gastos periódicos se generan como entradas pendientes de confirmación en cada periodo.
- Se pueden activar o desactivar individualmente.

---

### HU-08 — Consulta de informes y análisis
**Como** miembro familiar con permisos de consulta,  
**quiero** ver resúmenes visuales del gasto familiar,  
**para** entender en qué se gasta el dinero, quién aporta más y cómo evoluciona el consumo.

**Criterios de aceptación:**
- Los informes muestran datos basados en tickets validados.
- Se puede filtrar por periodo, miembro, categoría y proveedor.
- Se visualizan al menos: gasto total, gasto por categoría, aportación vs gasto por miembro, evolución temporal, top productos y top categorías.

---

## 5. Requisitos funcionales

### 5.1 Módulo Telegram

| ID | Requisito |
|----|-----------|
| RF-T01 | El bot de Telegram solo acepta mensajes de identificadores de usuario previamente autorizados. |
| RF-T02 | El bot acepta imágenes de tickets y confirma la recepción inmediatamente. |
| RF-T03 | El procesamiento de la imagen es asíncrono: no bloquea la respuesta de confirmación. |
| RF-T04 | El bot devuelve un resumen del ticket procesado con botones de validación (confirmar / rechazar / revisar). |
| RF-T05 | El bot permite registrar gastos manuales mediante comando o flujo guiado. |
| RF-T06 | Los tickets rechazados o con baja confianza quedan encolados para revisión en backoffice. |
| RF-T07 | El bot notifica al usuario si el procesamiento falla o el ticket no puede interpretarse. |
| RF-T08 | El componente Telegram se ejecuta como servicio independiente (consola C#) configurable como servicio de Windows. |

### 5.2 Procesamiento de tickets (IA de visión)

| ID | Requisito |
|----|-----------|
| RF-P01 | El sistema utiliza un adaptador de visión agnóstico del modelo, implementando el puerto correspondiente en arquitectura hexagonal. |
| RF-P02 | Se pueden registrar múltiples proveedores de visión (OpenAI, Claude, Gemini u otros) sin cambiar la lógica de negocio. |
| RF-P03 | El sistema extrae de cada ticket: proveedor/local, fecha, número de ticket, total, base imponible, IVA y líneas de producto. |
| RF-P04 | Por cada línea se extrae: texto original, cantidad, precio unitario, importe total y tipo de IVA (cuando disponibles). |
| RF-P05 | El texto original de cada línea se conserva siempre, independientemente de la normalización posterior. |
| RF-P06 | La imagen original del ticket se almacena en disco local junto a la aplicación. |
| RF-P07 | El sistema almacena el nivel de confianza de la lectura si el modelo lo proporciona. |
| RF-P08 | El sistema detecta posibles tickets duplicados por combinación de proveedor, fecha e importe total. |

### 5.3 Gestión de tickets

| ID | Requisito |
|----|-----------|
| RF-TK01 | Cada ticket tiene un estado de procesamiento (pendiente / procesado / error) y un estado de validación (pendiente / validado / rechazado / anulado). |
| RF-TK02 | Los tickets anulados o duplicados no participan en los informes. |
| RF-TK03 | El backoffice permite buscar y filtrar tickets por fecha, proveedor, local, categoría, artículo genérico, miembro registrador y estado. |
| RF-TK04 | El detalle de ticket muestra la imagen original y permite editar todos los campos de cabecera y líneas. |
| RF-TK05 | El método de entrada queda registrado: Telegram / manual web / manual Telegram. |
| RF-TK06 | Los posibles duplicados se marcan para revisión antes de cualquier eliminación. |

### 5.4 Normalización y catálogo

| ID | Requisito |
|----|-----------|
| RF-N01 | El sistema sugiere un artículo genérico para cada producto leído, basándose en el catálogo de equivalencias. |
| RF-N02 | Las equivalencias confirmadas se aplican automáticamente a futuros tickets con el mismo texto de producto. |
| RF-N03 | El administrador puede crear, editar, fusionar y desactivar artículos genéricos desde el backoffice. |
| RF-N04 | El administrador puede crear, editar, activar y desactivar categorías de gasto desde el backoffice. |
| RF-N05 | Las categorías admiten jerarquía opcional (categoría padre / categoría hija). |
| RF-N06 | El administrador puede crear y gestionar proveedores comerciales agrupados y sus locales asociados. |
| RF-N07 | Distintos locales o direcciones del mismo proveedor pueden fusionarse bajo un proveedor comercial único. |

### 5.5 Repartos

| ID | Requisito |
|----|-----------|
| RF-R01 | Gasto y aportación son dos conceptos separados e independientes por ticket. |
| RF-R02 | Por defecto, el 100% del gasto y la aportación se asigna al miembro que registra el ticket. |
| RF-R03 | Los repartos se gestionan desde el backoffice, en la pantalla de detalle del ticket. |
| RF-R04 | El reparto puede definirse por porcentaje o por importe absoluto, con validación de cuadre. |
| RF-R05 | Los repartos aplican a nivel de ticket completo (el reparto por línea queda fuera del alcance del MVP). |

### 5.6 Gastos manuales y periódicos

| ID | Requisito |
|----|-----------|
| RF-M01 | Se pueden registrar gastos manuales desde Telegram y desde el backoffice. |
| RF-M02 | Los gastos manuales quedan identificados como tales en el sistema. |
| RF-M03 | Se pueden definir gastos periódicos con: descripción, importe, periodicidad, fecha prevista, categoría y reparto. |
| RF-M04 | Los gastos periódicos generan entradas pendientes de confirmación en cada periodo (no se generan automáticamente sin confirmación). |
| RF-M05 | Los gastos periódicos se pueden activar y desactivar individualmente. |

### 5.7 Informes y análisis

| ID | Requisito |
|----|-----------|
| RF-I01 | Los informes se basan siempre en datos de tickets validados. |
| RF-I02 | Todos los informes son filtrables por periodo, miembro, categoría y proveedor. |
| RF-I03 | El sistema proporciona informe de aportación vs gasto por miembro. |
| RF-I04 | El sistema proporciona informe de esfuerzo económico relativo según ingresos declarados. |
| RF-I05 | El sistema proporciona comparativa temporal de gasto (mensual / trimestral). |
| RF-I06 | El sistema proporciona top 10 productos y top 10 categorías por periodo. |
| RF-I07 | El sistema proporciona consumo mensual por artículo genérico. |
| RF-I08 | El dashboard muestra: gasto total del periodo, gasto por categoría, tickets pendientes de revisión y posibles duplicados. |

### 5.8 Gestión de usuarios y acceso

| ID | Requisito |
|----|-----------|
| RF-U01 | El backoffice requiere autenticación desde la primera versión. |
| RF-U02 | Cada miembro familiar tiene un perfil con: nombre, tipo (adulto/niño), identificador Telegram, estado y permisos. |
| RF-U03 | Los permisos son configurables por el administrador a nivel de miembro. |
| RF-U04 | Solo los identificadores de Telegram registrados pueden interactuar con el bot. |
| RF-U05 | El administrador puede registrar ingresos mensuales por miembro para los informes de esfuerzo económico. |

---

## 6. Requisitos no funcionales

### 6.1 Arquitectura

| ID | Requisito |
|----|-----------|
| RNF-A01 | El backend se implementa con arquitectura hexagonal (puertos y adaptadores), separando la lógica de dominio de las integraciones externas. |
| RNF-A02 | La integración con modelos de IA de visión se implementa mediante un puerto de dominio, con adaptadores intercambiables por proveedor. |
| RNF-A03 | La integración con Telegram se implementa como módulo encapsulado e independiente. |
| RNF-A04 | El frontend React se publica como static files servidos desde el backend ASP.NET Core. |

### 6.2 Rendimiento

| ID | Requisito |
|----|-----------|
| RNF-P01 | El sistema soporta ≥ 50 tickets semanales sin degradación de rendimiento. |
| RNF-P02 | El tiempo de respuesta de la UI en operaciones de consulta es < 2 segundos en condiciones normales de uso. |
| RNF-P03 | El procesamiento de tickets es asíncrono y no bloquea la interfaz ni la respuesta del bot. |

### 6.3 Almacenamiento

| ID | Requisito |
|----|-----------|
| RNF-S01 | La base de datos es SQLite, almacenada localmente junto a la aplicación. |
| RNF-S02 | Las imágenes originales de los tickets se almacenan en disco local, en una carpeta configurable junto a la aplicación. |
| RNF-S03 | Las imágenes originales se conservan indefinidamente (no se eliminan aunque se anule el ticket). |

### 6.4 Seguridad

| ID | Requisito |
|----|-----------|
| RNF-SEC01 | El backoffice requiere autenticación de usuario con credenciales. |
| RNF-SEC02 | El bot de Telegram tiene whitelist de identificadores de usuario autorizados. |
| RNF-SEC03 | Las credenciales de acceso a servicios externos (tokens Telegram, claves de API de modelos de visión) se almacenan en fichero de configuración protegido, no en código fuente. |

### 6.5 Instalación y despliegue

| ID | Requisito |
|----|-----------|
| RNF-D01 | El sistema se instala mediante un instalador sencillo tipo "siguiente, siguiente" en entorno Windows local. |
| RNF-D02 | El servicio de escucha de Telegram se configura como servicio de Windows (mediante NSSM u equivalente). |
| RNF-D03 | El sistema no requiere conexión a internet salvo para las llamadas a la API del modelo de visión y al bot de Telegram. |

### 6.6 Logging

| ID | Requisito |
|----|-----------|
| RNF-L01 | El sistema utiliza Serilog como framework de logging en backend y servicio Telegram. |
| RNF-L02 | La configuración de Serilog se define íntegramente en `appsettings.json`, sin configuración hardcoded en código. |
| RNF-L03 | Los niveles de log son configurables por namespace, permitiendo granularidad fina por módulo o capa sin redespliegue. |
| RNF-L04 | Los sinks (destinos de log: consola, fichero, etc.) son configurables desde `appsettings.json`. |

### 6.7 Testing y calidad

| ID | Requisito |
|----|-----------|
| RNF-T01 | El desarrollo backend sigue metodología TDD: los tests se escriben antes que la implementación. |
| RNF-T02 | El framework de testing es xUnit para todos los proyectos de test del backend. |
| RNF-T03 | Los dobles de test (mocks y stubs) se implementan con NSubstitute. |
| RNF-T04 | Los tests cubren la lógica de dominio y los casos de uso de aplicación como prioridad. |
| RNF-T05 | Los adaptadores externos (IA de visión, Telegram, SQLite) se testean mediante tests de integración separados de los tests unitarios de dominio. |

### 6.8 Mantenibilidad

| ID | Requisito |
|----|-----------|
| RNF-M01 | El código sigue las convenciones de nomenclatura y estructura de arquitectura hexagonal. |
| RNF-M02 | Los adaptadores de modelos de visión son intercambiables sin modificar la lógica de dominio. |
| RNF-M03 | La estructura del proyecto contempla extensión futura hacia acceso remoto e integraciones bancarias. |

---

## 7. Consideraciones de diseño

### 7.1 Pantallas principales

| Pantalla | Descripción |
|----------|-------------|
| Dashboard | Vista general con gasto del periodo, gasto por categoría, tickets pendientes y posibles duplicados. |
| Gestión de tickets | Grid filtrable por fecha, proveedor, local, categoría, artículo genérico, miembro y estado. |
| Detalle de ticket | Imagen original a la izquierda, cabecera arriba, líneas en tabla tipo albarán, campos editables, estado de validación y repartos. |
| Catálogo de artículos genéricos | Gestión de productos normalizados, equivalencias y sugerencias pendientes de revisión. |
| Categorías | Creación, edición y activación de categorías con jerarquía opcional. |
| Proveedores y locales | Gestión de proveedores agrupados, locales asociados, fusión y clasificación. |
| Repartos | Integrado en el detalle del ticket: reparto de gasto y aportación por porcentaje o importe. |
| Gastos periódicos | Creación y gestión de recurrencias con definición de periodicidad y repartos. |
| Informes y análisis | Conjunto de vistas analíticas filtrables por periodo, miembro, categoría y proveedor. |
| Gestión de miembros | Alta, edición y configuración de permisos de miembros familiares. |

### 7.2 Principios de diseño

- La pantalla de detalle de ticket debe mostrar siempre la imagen original visible junto a los datos: es la referencia de validación principal.
- El modelo de reparto (gasto vs aportación) debe explicarse visualmente con claridad: "quién consume / asume" frente a "quién paga / aporta".
- Los estados de los tickets deben ser visibles en todo momento: pendiente, validado, rechazado, anulado, posible duplicado.
- La interacción con Telegram debe ser lo más simple posible: foto → respuesta con resumen → un botón de confirmación.

---

## 8. Métricas de éxito

| Métrica | Objetivo | Plazo de medición |
|---------|----------|-------------------|
| Tasa de procesamiento correcto sin corrección manual | ≥ 90% | Primeras 4 semanas de uso |
| Volumen de tickets soportado sin degradación | ≥ 50 tickets/semana | Continuo |
| Tiempo de validación desde Telegram | < 60 segundos desde envío de foto | Continuo |
| Adopción de miembros adultos | 100% registrando tickets activamente | ≤ 4 semanas post-instalación |
| Cobertura del ciclo de valor completo | Flujo captura → informe 100% operativo | MVP |
| Tasa de duplicados detectados correctamente | ≥ 80% de duplicados reales detectados y marcados | Primeras 4 semanas de uso |

---

## 9. Preguntas abiertas / Consideraciones futuras

### 9.1 Decisiones pendientes de cierre

| # | Pregunta | Impacto |
|---|----------|---------|
| P01 | ¿Qué proveedor/modelo de visión se utilizará como primera implementación? | Primer adaptador a desarrollar |
| P02 | ¿Qué categorías iniciales de gasto se cargarán por defecto en la instalación? | Datos seed de la aplicación |
| P03 | ¿Qué artículos genéricos iniciales se cargarán por defecto? | Datos seed de la aplicación |
| P04 | ¿Los menores tendrán acceso al backoffice o solo podrán registrar por Telegram? | Gestión de permisos |
| P05 | ¿Qué mecanismo de autenticación se usa en el backoffice? (usuario/contraseña local, Windows Auth, otro) | Módulo de seguridad |

### 9.2 Fuera del alcance inicial (roadmap futuro)

- Publicación pública en internet o acceso remoto desde fuera de la red local.
- Conciliación bancaria completa e importación automática de extractos.
- Generación avanzada de informes fiscales o tributarios.
- Integración con comparadores de supermercados (SoySuper u equivalente).
- Generación automática de listas de compra optimizadas por precio.
- Sistema multi-familia o arquitectura SaaS.
- Reparto de gasto y aportación a nivel de línea de ticket (nivel de detalle adicional).
- Generación automática de gastos periódicos sin confirmación manual.

---

## 10. Stack tecnológico

| Componente | Tecnología |
|------------|------------|
| Frontend | React + TypeScript |
| Backend | ASP.NET Core / C# (.NET 8) |
| Arquitectura backend | Hexagonal (puertos y adaptadores) |
| Base de datos | SQLite |
| Servicio Telegram | Consola C# independiente (NSSM como servicio Windows) |
| IA de visión | Agnóstico — adaptadores intercambiables por proveedor |
| Almacenamiento de imágenes | Disco local, carpeta configurable junto a la aplicación |
| Logging | Serilog — configurable desde `appsettings.json`, con niveles por namespace |
| Testing backend | xUnit + NSubstitute |
| Metodología de desarrollo | TDD (Test-Driven Development) |
| Autenticación backoffice | Por definir (P05) |
| Instalación | Instalador Windows tipo "siguiente, siguiente" |

---

*Documento generado a partir del documento de requerimientos iniciales v0.1 y las decisiones tomadas en sesión de refinamiento — Mayo 2026.*
