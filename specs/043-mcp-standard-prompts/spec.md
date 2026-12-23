# Feature Specification: Prompts MCP estándar

**Feature Branch**: `043-mcp-standard-prompts`

**Created**: 2026-09-03

**Status**: Draft

## Clarifications

### Session 2026-09-03

- Q: El contenido devuelto al invocar un prompt, ¿es texto instructivo estático que guía al LLM a
  usar las tools ya expuestas, o el sistema debe inyectar datos ya calculados del periodo
  directamente en el texto? → A: El contenido de un prompt es exactamente lo que se define en el
  backoffice (de fábrica o por el usuario) — se publica tal cual mediante la funcionalidad
  estándar de "prompts" del protocolo MCP; el sistema no calcula ni inyecta datos del periodo por
  su cuenta, si un prompt necesita cifras reales cuenta con que el LLM invoque las tools ya
  expuestas.
- Q: ¿El alcance incluye crear prompts completamente nuevos, o solo editar/activar los de fábrica?
  → A: Editar, activar/desactivar, y crear prompts nuevos — las tres capacidades entran en el
  alcance.
- Q: Si se edita un prompt de fábrica, ¿hace falta poder restaurarlo a su contenido original? →
  A: Sí.

**Input**: User description: "Prompts MCP estándar (Capacidad F de la entrada maestra de evolución): los servidores MCP tienen la capacidad de publicar al LLM una serie de prompts configurados — una funcionalidad del protocolo MCP distinta de las tools ya expuestas (gastos_get_report, etc.). El sistema debe poder publicar esos prompts a través de mcp-gateway. Los prompts se mantienen y son editables desde el propio producto (backoffice del agente, sección de Configuración) — se puede elegir cuáles están públicos (visibles vía MCP) y cuáles no. El producto incluye un seed de prompts estándar ya distribuidos de fábrica, por ejemplo uno para hacer el cierre de mes y otro para evaluar los gastos del periodo."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Usar un prompt estándar desde el cliente de IA (Priority: P1)

Un miembro de la familia, conectado a su agente desde un cliente de IA compatible con MCP (p. ej.
Claude Desktop/Code), quiere hacer el cierre de mes sin tener que recordar qué informes consultar
ni en qué orden — abre la lista de prompts de su cliente, ve "Cierre de mes" entre las opciones, lo
selecciona, y el LLM queda guiado para revisar lo pendiente y presentar un resumen del periodo.

**Why this priority**: Es el problema concreto que motiva esta capacidad — sin poder publicar
prompts, cada tarea recurrente exige que el usuario sepa de antemano qué tools invocar y en qué
secuencia; un prompt es la diferencia entre "el LLM sabe hacerlo si se lo explicas bien" y "el
sistema ya se lo ofrece hecho".

**Independent Test**: Con el MCP activado y al menos un prompt público, conectar un cliente de IA
compatible y verificar que el prompt aparece en su lista y, al invocarlo, el LLM recibe una
instrucción coherente que lo guía a usar las tools ya existentes.

**Acceptance Scenarios**:

1. **Given** un prompt marcado como público, **When** un cliente de IA compatible con MCP consulta
   la lista de prompts disponibles, **Then** ese prompt aparece con su nombre y descripción.
2. **Given** un prompt marcado como privado, **When** el mismo cliente consulta la lista, **Then**
   ese prompt no aparece.
3. **Given** un prompt público invocado desde el cliente, **When** el LLM lo ejecuta, **Then**
   recibe el contenido configurado del prompt, listo para guiar la conversación.

---

### User Story 2 - Elegir qué prompts son públicos desde el backoffice (Priority: P1)

Un miembro con acceso a la configuración del agente quiere decidir qué prompts se ofrecen a
cualquier cliente de IA conectado y cuáles se quedan solo como referencia interna — entra a la
sección de Configuración, ve la lista de prompts disponibles, y activa o desactiva su visibilidad
pública una por una.

**Why this priority**: Sin este control, publicar un prompt nuevo o uno mal probado quedaría
expuesto a cualquier cliente conectado sin posibilidad de retirarlo de forma simple — es el
mecanismo de gobernanza que hace segura la Historia 1.

**Independent Test**: Desde Configuración, cambiar el estado público/privado de un prompt y
verificar que ese cambio se refleja inmediatamente en lo que un cliente MCP ve al volver a
consultar la lista de prompts.

**Acceptance Scenarios**:

1. **Given** la lista de prompts en Configuración, **When** el usuario cambia uno de público a
   privado, **Then** ese prompt deja de aparecer en la lista que ve cualquier cliente MCP.
2. **Given** un prompt recién marcado como público, **When** un cliente MCP vuelve a pedir la
   lista de prompts, **Then** el prompt aparece sin necesidad de reiniciar nada.
3. **Given** la sección de Configuración, **When** el usuario crea un prompt nuevo con nombre,
   descripción y contenido propios, **Then** ese prompt queda disponible en el catálogo con el
   mismo tratamiento que uno de fábrica (editable, activable/desactivable).
4. **Given** un prompt de fábrica ya editado, **When** el usuario pide restaurarlo, **Then**
   recupera exactamente el contenido original de fábrica, descartando la edición.

---

### User Story 3 - Empezar a usar prompts sin configurar nada (Priority: P2)

Una familia que activa el MCP por primera vez quiere tener utilidad inmediata sin tener que crear
sus propios prompts desde cero — el producto ya trae un cierre de mes y una evaluación de gastos
del periodo listos para usar.

**Why this priority**: Refuerza el valor de las Historias 1 y 2 con contenido de fábrica, pero no
bloquea el mecanismo de publicación en sí — una familia podría, en teoría, funcionar solo con
prompts propios si esta historia no existiera.

**Independent Test**: En una instalación nueva del agente, sin ninguna acción manual sobre
prompts, verificar que "Cierre de mes" y "Evaluación de gastos del periodo" ya existen y están
marcados como públicos por defecto.

**Acceptance Scenarios**:

1. **Given** una instalación nueva del agente, **When** se consulta el catálogo de prompts,
   **Then** ya existen al menos los dos prompts estándar de fábrica.
2. **Given** esos prompts de fábrica, **When** se consultan sin ninguna edición previa, **Then**
   están marcados como públicos (visibles vía MCP) desde el primer arranque.

---

### Edge Cases

- Un cliente MCP consulta la lista de prompts cuando ninguno está marcado como público — el
  sistema DEBE devolver una lista vacía, nunca un error.
- Dos prompts con el mismo nombre — el sistema DEBE impedirlo o resolverlo de forma explícita, no
  dejar que un cliente MCP reciba dos entradas indistinguibles.
- Un prompt público se marca como privado mientras un cliente de IA ya tiene su conversación en
  curso usándolo — la conversación ya iniciada no se ve afectada; solo las consultas nuevas de la
  lista dejan de mostrarlo.
- El MCP de una familia está desactivado por completo (spec 046) — ningún prompt, público o no,
  se expone, igual que ya ocurre hoy con las tools.
- Se pide restaurar un prompt creado por el usuario (no de fábrica) — no existe ningún original de
  fábrica al que volver; el sistema DEBE dejarlo claro (p. ej. sin ofrecer la opción de restaurar
  para ese prompt) en vez de restaurarlo a un contenido vacío o inventado.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El sistema DEBE exponer, a través de `mcp-gateway`, la funcionalidad de "prompts"
  del protocolo MCP — distinta de las tools ya expuestas — a cualquier cliente de IA conectado a
  la instancia de la familia.
- **FR-002**: El sistema DEBE listar únicamente los prompts marcados como públicos cuando un
  cliente MCP solicita el catálogo de prompts disponibles.
- **FR-003**: El sistema DEBE permitir invocar (obtener el contenido de) cualquier prompt público
  desde un cliente MCP conectado.
- **FR-004**: El sistema DEBE permitir gestionar los prompts desde la sección de Configuración del
  backoffice del agente — ver el catálogo completo (públicos y privados), crear prompts nuevos,
  editar los existentes, y cambiar el estado de cada uno entre público y privado.
- **FR-005**: Un cambio de visibilidad de un prompt DEBE reflejarse en la siguiente consulta que
  haga cualquier cliente MCP, sin requerir reiniciar el agente ni la conexión.
- **FR-006**: El sistema DEBE incluir de fábrica, ya sembrados en cualquier instalación nueva, al
  menos dos prompts estándar: uno para guiar el cierre de mes y otro para guiar una evaluación de
  los gastos del periodo — ambos marcados como públicos por defecto.
- **FR-007**: El sistema DEBE impedir que dos prompts activos compartan el mismo nombre.
- **FR-008**: El catálogo de prompts (público o privado) DEBE ser propio de cada instancia de
  agente/familia — ninguna familia ve ni puede modificar los prompts de otra.
- **FR-009**: Cuando el MCP de una familia está desactivado, el sistema NO DEBE exponer ningún
  prompt, público o no, igual que ya ocurre con las tools existentes.
- **FR-010**: El sistema DEBE permitir editar el nombre, la descripción y el contenido/plantilla
  de cualquier prompt (de fábrica o creado por el usuario) desde Configuración.
- **FR-010a**: Un prompt de fábrica editado DEBE poder restaurarse a su contenido original de
  fábrica (Clarifications) — el sistema conserva ese original aparte de la versión editada.
- **FR-011**: El sistema DEBE permitir crear prompts completamente nuevos desde Configuración,
  además de editar y activar/desactivar los de fábrica (Clarifications).
- **FR-012**: El contenido de un prompt DEBE ser exactamente el texto (y argumentos, si el prompt
  los define) configurado en Configuración — de fábrica o creado por el usuario — publicado tal
  cual mediante la funcionalidad estándar de "prompts" del protocolo MCP (Clarifications). El
  sistema NO DEBE calcular ni inyectar datos del periodo por su cuenta en ese texto; un prompt que
  necesite cifras reales se apoya en que el LLM invoque las tools ya expuestas tras recibirlo.

### Key Entities

- **Prompt MCP**: definición de un prompt publicable — nombre único, descripción, contenido/
  plantilla, estado público/privado, y si es un prompt de fábrica (sembrado) o creado por el
  usuario. Un prompt de fábrica conserva además su contenido original de fábrica, aparte del
  contenido vigente (editado o no), para poder restaurarse (FR-010a).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Un cliente de IA compatible con MCP conectado a una instancia con al menos un
  prompt público lo ve en su lista de prompts sin ninguna configuración adicional en el propio
  cliente.
- **SC-002**: Cambiar la visibilidad de un prompt desde Configuración tarda menos de lo que tarda
  el cliente MCP en volver a consultar la lista — sin ningún paso de despliegue o reinicio.
- **SC-003**: Una instalación nueva del agente ofrece, sin ninguna acción manual, al menos 2
  prompts estándar ya utilizables desde cualquier cliente MCP conectado.
- **SC-004**: El 100% de los prompts marcados como privados quedan invisibles para cualquier
  cliente MCP, verificable en cada consulta de catálogo.

## Assumptions

- "El portal" mencionado en el pedido original se interpreta como el backoffice del propio agente
  (sección de Configuración, mismo lugar que ya gestiona ajustes generales, specs/022) — no el
  portal/control plane autoalojado (specs/034), que no tiene ningún concepto de negocio propio de
  Gastos Familiares.
- Los prompts son un catálogo por instancia de agente (familia), con el mismo criterio de
  aislamiento ya usado por el resto de datos de negocio — no hay ningún prompt "global" compartido
  entre instalaciones distintas más allá del contenido de fábrica que cada instalación siembra por
  su cuenta al arrancar.
- El control de acceso a la sección de Configuración donde se gestionan los prompts es el mismo ya
  existente para el resto de ajustes del backoffice — esta spec no introduce un modelo de permisos
  nuevo específico para prompts.
- Un prompt público es visible para cualquier cliente MCP ya autorizado a conectarse a esa
  instancia (mismo modelo de activación de MCP por Member, specs/046) — "público/privado" regula
  la visibilidad del prompt dentro de esa conexión ya autenticada, no introduce un nivel de acceso
  anónimo nuevo.
