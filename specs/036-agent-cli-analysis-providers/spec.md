# Feature Specification: Análisis real de tickets vía proveedores CLI (visión)

**Feature Branch**: `036-agent-cli-analysis-providers`

**Created**: 2026-08-27

**Status**: Draft

**Input**: User description: "Análisis real de tickets y extractos bancarios vía proveedores de
IA por línea de comandos (CLI) en el agente Rust, sustituyendo el simple 'probar conexión' actual
(que solo comprueba que el ejecutable existe) por el uso real del proveedor para leer un ticket o
interpretar un extracto. Dos proveedores: (1) Claude Code CLI — puerto directo de
`ClaudeCodeCliVisionAdapter.cs` y `ClaudeCodeCliStatementFormatAdapter.cs` de la versión .NET, que
ya invocan el comando `claude` instalado localmente para leer tickets y extractos; (2) Codex CLI —
proveedor nuevo, sin precedente en la versión .NET, análogo en diseño al de Claude Code CLI pero
invocando el comando `codex` en su lugar. Ambos son transporte 'Cli' en el catálogo ya existente
de `specs/030-agent-ai-vision-text-services` — esta spec conecta el análisis real
(`specs/031-agent-ticket-capture-vision` para tickets, interpretación de extractos bancarios para
texto) a ese transporte CLI en vez de dejarlo solo con el test-connection. Debe seguir el mismo
contrato de resultado que el adaptador HTTP existente para que el resto del pipeline (revisión,
clasificación, duplicados) no tenga que distinguir de dónde vino el análisis."

## Nota de alcance real, encontrada durante la investigación de esta spec

El lado de **Texto** (interpretación de extractos bancarios por IA) descrito en la petición
original **no tiene consumidor en el agente Rust todavía**: `specs/007-bank-statement-import` (la
interpretación por IA del formato de un extracto) nunca se portó — hoy la importación bancaria
usa siempre el CSV fijo de 3-4 columnas (`domain::bank_statements`, sin ningún adaptador de IA),
igual para HTTP que para CLI. Conectar un proveedor CLI de texto a un consumidor que no existe no
es posible en esta ronda. Por eso esta spec se centra en **Visión** (lectura de tickets, que sí
tiene consumidor real — `specs/031-agent-ticket-capture-vision`); el catálogo de proveedores de
Texto sigue existiendo y su "Probar conexión" sigue funcionando (ya cubierto por `specs/030`),
pero su análisis real queda fuera de esta spec, pendiente de que exista una spec propia que porte
la interpretación de extractos por IA — no se documenta aquí como comportamiento nuevo para no
prometer una capacidad sin base real que la sostenga (mismo principio de transparencia ya aplicado
en la landing pública).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Leer un ticket con Claude Code CLI en vez de una API de pago (Priority: P1)

Como responsable del proyecto con una suscripción propia a Claude Code, quiero que elegir "Claude
Code CLI" como proveedor de visión realmente lea y clasifique mis tickets, no solo que confirme
que el comando existe, para poder usar mi suscripción ya pagada en vez de una API key de pago
adicional.

**Why this priority**: Es la promesa ya publicada en la landing pública y el motivo original de
tener este proveedor en el catálogo — sin el análisis real, la entrada "Claude Code CLI" es una
opción visible pero inútil.

**Independent Test**: Con "Claude Code CLI" activo como proveedor de visión y el comando `claude`
autenticado en la máquina del agente, procesar una foto de ticket real y comprobar que el
resultado (comercio, fecha, líneas, importes) llega con la misma forma y calidad que hoy con Groq.

**Acceptance Scenarios**:

1. **Given** "Claude Code CLI" activo como proveedor de visión, **When** se procesa la foto de un
   ticket, **Then** el resultado (comercio, fecha, líneas con artículo/cantidad/precio) llega en
   el mismo formato que ya produce el proveedor HTTP, y el ticket pasa a estado `Completed` o
   `Failed` igual que con cualquier otro proveedor.
2. **Given** el comando `claude` no está autenticado o falla al invocarlo, **When** se intenta
   procesar un ticket o extracto con este proveedor, **Then** el ticket/lote termina en `Failed`
   con un mensaje de error claro, nunca en un estado indefinido ni con un fallo no controlado.

### User Story 2 - Elegir Codex CLI como alternativa (Priority: P2)

Como responsable del proyecto con acceso a Codex CLI, quiero poder elegir Codex como proveedor de
visión igual que Claude Code CLI, para tener una segunda alternativa de coste marginal cero
basada en una CLI ya instalada.

**Why this priority**: Es una capacidad nueva pedida explícitamente, pero sin la urgencia de la
Historia 1 — no hay ningún usuario esperando ya esta opción (a diferencia de Claude Code CLI, que
ya aparece en el catálogo y la landing como "en desarrollo").

**Independent Test**: Con "Codex CLI" añadido al catálogo y activo como proveedor de visión,
procesar un ticket real y comprobar el mismo resultado y comportamiento ante fallo que la
Historia 1.

**Acceptance Scenarios**:

1. **Given** "Codex CLI" añadido al catálogo de proveedores de visión, **When** se consulta el
   catálogo desde Ajustes, **Then** aparece como una entrada más, con su propio botón "Probar
   conexión" (comprobando el comando `codex`).
2. **Given** "Codex CLI" activo como proveedor de visión, **When** se procesa un ticket, **Then**
   el resultado llega en el mismo formato que los demás proveedores, con el mismo comportamiento
   ante fallo descrito en la Historia 1.

### Edge Cases

- ¿Qué pasa si el proceso CLI tarda demasiado (cuelgue, entrada interactiva inesperada)? Debe
  existir un límite de tiempo de espera que garantice que el ticket/lote termina en `Failed` en
  vez de quedar `Processing` indefinidamente — mismo principio que el timeout ya existente del
  test-connection (10s), aunque el de análisis real puede necesitar uno mayor por ser una
  operación más larga.
- ¿Qué pasa si la CLI devuelve una respuesta que no se puede interpretar como el formato esperado
  (salida inesperada, JSON roto)? Se trata como un fallo de análisis — `Failed` con mensaje de
  error, igual que un fallo del proveedor HTTP con una respuesta inválida.
- ¿Qué pasa si dos análisis CLI se disparan a la vez (dos tickets procesándose en paralelo)? Cada
  invocación es un proceso independiente — no hay estado compartido entre invocaciones más allá
  del ya existente para cualquier proveedor.
- ¿Qué pasa con el coste/cuota de la suscripción del usuario a la CLI? Fuera del alcance de esta
  spec — se asume que el usuario gestiona su propia suscripción; el agente no impone límites de
  uso adicionales.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Para un proveedor de **visión** de transporte `"Cli"` activo (Claude Code CLI o
  Codex CLI), el sistema MUST usar ese proveedor para el análisis real de un ticket, no solo para
  la prueba de conexión ya existente. (El catálogo de **texto** de transporte `"Cli"` queda fuera
  de esta spec — ver "Nota de alcance real" arriba; su "Probar conexión" sigue funcionando sin
  cambios, sin análisis real conectado.)
- **FR-002**: El resultado de un análisis de ticket vía CLI MUST tener la misma forma que el
  resultado del proveedor HTTP ya existente (mismos campos: comercio/fecha/líneas/importes) — el
  resto del pipeline (clasificación de artículos, cálculo de IVA, detección de duplicados) MUST
  funcionar sin cambios sobre ese resultado, sin necesidad de saber si vino de HTTP o de CLI.
- **FR-003**: Un fallo del proceso CLI (comando no encontrado, no autenticado, timeout, salida
  inválida) MUST traducirse siempre a un ticket/lote en estado `Failed` con un mensaje de error
  comprensible — nunca a un error no controlado ni a un estado `Processing` indefinido.
- **FR-004**: El sistema MUST permitir un tiempo de espera máximo para la invocación real de
  análisis (distinto y mayor que el del test-connection, por tratarse de una operación de más
  duración) — superado ese tiempo, se trata como un fallo (FR-003).
- **FR-005**: El catálogo de proveedores de visión MUST incluir una entrada nueva para Codex CLI
  (transporte `"Cli"`, comando `codex`), visible y seleccionable en Ajustes igual que Claude Code
  CLI. (El catálogo de texto no se toca en esta spec — sigue con sus entradas actuales.)
- **FR-006**: Codex CLI MUST comportarse igual que Claude Code CLI en todos los aspectos de esta
  spec (FR-001 a FR-004) — mismo contrato de resultado, mismo tratamiento de fallos, mismo tipo de
  timeout — sin ninguna capacidad adicional ni distinta salvo el propio comando invocado.
- **FR-007**: Un proveedor CLI activo pero sin el comando correspondiente instalado o autenticado
  en la máquina del agente MUST fallar de forma clara y segura (FR-003) — el sistema no MUST
  intentar instalarlo, autenticarlo ni configurarlo por su cuenta.

### Key Entities

Esta spec no introduce entidades de datos nuevas — reutiliza el contrato de resultado ya definido
por el análisis vía HTTP de tickets (`specs/031-agent-ticket-capture-vision`,
`FiscalExtractionResult`/`FiscalLineExtraction`) y el catálogo de proveedores ya existente
(`specs/030-agent-ai-vision-text-services`), al que solo añade una entrada de visión más (Codex
CLI).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Con Claude Code CLI activo y autenticado, el 100% de los tickets procesados terminan
  en `Completed` o `Failed` — nunca quedan indefinidamente en `Processing` — con la misma tasa de
  campos rellenos (artículo genérico, IVA, unidad) que hoy con un proveedor HTTP.
- **SC-002**: Con Codex CLI activo y autenticado, el mismo resultado que SC-001.
- **SC-003**: Un fallo de cualquier proveedor CLI (comando ausente, timeout, salida inválida)
  nunca deja el agente en un estado inconsistente ni afecta al procesado de otros tickets — se
  verifica reintentando el mismo ticket tras corregir el problema (p. ej. autenticar la CLI) y
  comprobando que sí se completa.
- **SC-004**: El tiempo desde que se dispara el análisis hasta que el ticket queda `Completed` o
  `Failed` vía CLI es predecible y acotado (nunca indefinido), verificado por el límite de tiempo
  de espera de FR-004.

## Assumptions

- El comando de cada CLI (`claude`, `codex`) ya está instalado y autenticado por el propio usuario
  en la máquina donde corre el agente — esta spec no cubre su instalación ni autenticación, igual
  que ya asume el test-connection existente de `specs/030`.
- El formato exacto de invocación de cada CLI para pedir un análisis estructurado (flags,
  variables de entorno, formato de prompt/salida) es una decisión técnica de la fase de plan, no
  de esta spec — el contrato observable es el resultado (FR-002), no el mecanismo de invocación.
- Codex CLI se diseña por analogía directa con Claude Code CLI (mismo contrato, mismo
  comportamiento) al no existir un adaptador de referencia en la versión .NET — cualquier
  diferencia real de comportamiento entre ambas CLIs que aparezca durante la implementación se
  documentará como decisión explícita, no como una reinterpretación silenciosa de esta spec.
- El límite de tiempo de espera exacto (FR-004) es una decisión técnica de la fase de plan; esta
  spec solo exige que exista y que sea mayor que el del test-connection (10s), por tratarse de una
  operación de más duración (leer y analizar contenido real, no solo comprobar que el comando
  arranca).
