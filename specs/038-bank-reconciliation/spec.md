# Feature Specification: Conciliación bancaria explícita

**Feature Branch**: `038-bank-reconciliation`

**Created**: 2026-08-30

**Status**: Draft

**Input**: User description: "Conciliación bancaria explícita (F17): hoy el vínculo entre un movimiento de extracto bancario importado y un gasto es 1:1 directo (Ticket.BankStatementRecordId vía la creación de un ticket nuevo). Necesitamos un modelo de conciliación más rico que permita, al revisar un movimiento bancario importado: (a) vincularlo a un Ticket ya existente en vez de crear uno nuevo, (b) vincularlo a un gasto periódico (PeriodicExpense) ya existente marcando esa ocurrencia como pagada/conciliada, en vez de generar siempre un ticket nuevo, y (c) registrar el tipo de match (automático por importe+fecha, manual) y opcionalmente un nivel de confianza cuando el sistema proponga el match automáticamente. El objetivo es evitar duplicados cuando un gasto ya se había registrado por otra vía (manual, Telegram, IA visión) y luego aparece también en el extracto bancario."

## Clarifications

### Session 2026-08-30

- Q: ¿A partir de qué diferencia de importe debe el sistema mostrar el aviso de "importe no coincide" al conciliar manualmente (FR-009)? → A: Umbral relativo: más del 10% de diferencia sobre el importe del movimiento.
- Q: ¿La búsqueda manual y las sugerencias automáticas de tickets candidatos deben limitarse a los tickets registrados por los miembros que comparten la cuenta bancaria de ese movimiento, o abarcar todos los tickets de la familia? → A: Toda la familia, sin restringir por cuenta bancaria compartida — consistente con el resto del sistema, que no tiene restricciones de visibilidad entre miembros.

### Reincorporación 2026-08-30 (post-planificación)

La primera redacción de esta spec omitió la parte (b) de la petición original — vincular un
movimiento a un gasto periódico (`PeriodicExpense`) ya existente en vez de a un ticket. Se
reincorpora aquí como Historia de Usuario 4 y FR-012 a FR-015, antes de generar tareas.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Vincular un movimiento a un gasto ya registrado (Priority: P1)

Al revisar un extracto bancario importado, un miembro de la familia se encuentra con un
movimiento que corresponde a un gasto que ya había registrado por otra vía (un ticket
capturado por foto, uno introducido manualmente, o uno recibido por Telegram). Hoy la única
opción al confirmar ese registro es crear un ticket nuevo — lo que produce un duplicado. Con
esta historia, puede en su lugar elegir un ticket ya existente de la familia y vincular el
movimiento bancario a él, sin crear nada nuevo.

**Why this priority**: Es el problema concreto que motiva la feature — evitar duplicados es el
valor central. Sin esta historia, F17 no aporta nada sobre el comportamiento actual.

**Independent Test**: Con un ticket ya existente (de cualquier origen) y un movimiento bancario
importado sin conciliar, el usuario elige "vincular a ticket existente", selecciona ese ticket,
y confirma — el movimiento queda marcado como conciliado contra ese ticket, y no aparece ningún
ticket nuevo en el listado.

**Acceptance Scenarios**:

1. **Given** un movimiento bancario pendiente de revisión y un ticket ya existente de importe y
   fecha compatibles, **When** el usuario elige vincularlo a ese ticket, **Then** el movimiento
   queda conciliado contra el ticket elegido, sin crear un ticket nuevo.
2. **Given** un movimiento ya conciliado contra un ticket, **When** el usuario consulta ese
   ticket, **Then** ve indicado que tiene un movimiento bancario conciliado y puede navegar a él.
3. **Given** un ticket que ya está conciliado contra otro movimiento bancario, **When** el
   usuario intenta vincularlo también a un segundo movimiento, **Then** el sistema lo rechaza con
   un mensaje explícito (un ticket solo puede conciliarse contra un movimiento).

---

### User Story 2 - El sistema sugiere posibles coincidencias (Priority: P2)

Al revisar un lote de movimientos importados, en vez de buscar manualmente cuál ticket ya
existente corresponde a cada uno, el sistema le muestra al usuario, para cada movimiento sin
conciliar, si hay algún ticket existente candidato con importe y fecha cercanos — para que solo
tenga que confirmar la sugerencia en vez de buscarla.

**Why this priority**: Reduce el esfuerzo de la Historia 1 de "buscar entre todos los tickets" a
"confirmar una sugerencia" — mejora la experiencia pero no es indispensable para el valor
central (la Historia 1 ya funciona sin esto, solo que a mano).

**Independent Test**: Con un ticket existente cuyo importe coincide exactamente con un
movimiento bancario y cuya fecha está dentro de una ventana razonable, al abrir la revisión de
ese movimiento el sistema ya presenta ese ticket como sugerencia, sin que el usuario tenga que
buscarlo.

**Acceptance Scenarios**:

1. **Given** un ticket existente con el mismo importe (dentro de una tolerancia mínima por
   redondeo) y una fecha dentro de los ±3 días del movimiento bancario, **When** el usuario abre
   la revisión de ese movimiento, **Then** ve ese ticket propuesto como posible coincidencia,
   marcado como sugerencia automática.
2. **Given** varios tickets candidatos para el mismo movimiento, **When** el usuario ve las
   sugerencias, **Then** aparecen ordenadas de más a menos probable (más cercanas en importe y
   fecha primero).
3. **Given** ningún ticket existente coincide razonablemente, **When** el usuario abre la
   revisión, **Then** no se muestra ninguna sugerencia y las opciones siguen siendo crear un
   ticket nuevo o buscar manualmente entre todos los tickets.

---

### User Story 3 - Distinguir conciliaciones automáticas de manuales (Priority: P3)

Un miembro que revisa el histórico de conciliaciones quiere poder distinguir cuáles se
resolvieron aceptando una sugerencia automática del sistema y cuáles se vincularon a mano
buscando entre todos los tickets — para poder confiar más o menos en cada una, o revisar primero
las manuales por si hubo un error humano.

**Why this priority**: Es información de auditoría/confianza sobre algo que ya funciona con las
Historias 1 y 2 — útil pero no bloqueante para el valor central.

**Independent Test**: Tras conciliar un movimiento aceptando una sugerencia automática, y otro
buscando manualmente un ticket sin que hubiera sugerencia, ambas conciliaciones son visibles y
distinguibles por su origen (automática vs manual) al consultarlas.

**Acceptance Scenarios**:

1. **Given** una conciliación resuelta aceptando la sugerencia automática del sistema, **When**
   el usuario consulta esa conciliación, **Then** ve que su origen es "automática" y, si estaba
   disponible, el nivel de confianza de la sugerencia.
2. **Given** una conciliación resuelta buscando y eligiendo un ticket a mano (sin usar ninguna
   sugerencia, o descartando la sugerencia propuesta), **When** el usuario la consulta, **Then**
   ve que su origen es "manual".

---

### User Story 4 - Vincular un movimiento a un gasto periódico ya existente (Priority: P1)

Al revisar un movimiento bancario importado, un miembro de la familia reconoce que corresponde
a un gasto periódico ya configurado (alquiler, suscripción, cuota) cuya ocurrencia todavía no se
había generado como ticket — porque la fecha de vencimiento configurada aún no ha llegado, o el
proceso diario de generación automática todavía no ha corrido. En vez de esperar a que el
sistema genere un ticket por su cuenta (que luego habría que conciliar con la Historia 1), el
usuario vincula el movimiento directamente al gasto periódico: el sistema genera el ticket de
esa ocurrencia con la fecha e importe reales del movimiento, lo concilia automáticamente, y
avanza la próxima fecha de vencimiento del gasto periódico para que la generación automática
diaria no vuelva a crear un ticket duplicado para esa misma ocurrencia.

**Why this priority**: Es la otra mitad del problema central de duplicados que motiva F17 —
igual de fundamental que la Historia 1, solo que el origen del duplicado es la generación
automática de gastos periódicos en vez de un registro manual/Telegram/IA visión.

**Independent Test**: Con un gasto periódico activo cuya próxima fecha de vencimiento aún no ha
llegado, y un movimiento bancario sin conciliar de importe y fecha compatibles, el usuario elige
"vincular a gasto periódico", lo selecciona, y confirma — aparece un ticket nuevo ya conciliado
contra ese movimiento, y la próxima fecha de vencimiento del gasto periódico queda avanzada un
periodo (no vuelve a generarse un ticket automático para esa misma ocurrencia).

**Acceptance Scenarios**:

1. **Given** un gasto periódico activo y un movimiento bancario sin conciliar de importe y fecha
   compatibles, **When** el usuario lo vincula a ese gasto periódico, **Then** se crea un ticket
   con la fecha e importe del movimiento (mismos repartos que la generación automática del gasto
   periódico), queda conciliado contra el movimiento, y la próxima fecha de vencimiento del
   gasto periódico avanza un periodo.
2. **Given** un gasto periódico cuya ocurrencia ya se había generado automáticamente como ticket
   (comportamiento existente de generación diaria) antes de revisar el movimiento, **When** el
   usuario revisa ese movimiento, **Then** el sistema lo trata como un ticket normal disponible
   para la Historia 1 (vincular a ticket existente) — no se ofrece la opción de "vincular a
   gasto periódico" para una ocurrencia que ya tiene ticket, para no generar un segundo ticket
   para la misma ocurrencia.
3. **Given** un ticket generado automáticamente por un gasto periódico vencido, **When** ese
   ticket se concilia contra un movimiento bancario (Historia 1 o esta Historia 4), **Then** se
   comporta exactamente igual que cualquier otro ticket conciliado (FR-010) — sin modelo de
   datos ni flujo distintos.

---

### Edge Cases

- ¿Qué pasa si el usuario vincula un movimiento a un ticket cuyo importe no coincide en absoluto
  con el del movimiento (p. ej. una diferencia de varios cientos de euros)? El sistema debe
  permitirlo (puede haber gastos parciales, pagos agrupados, o correcciones), pero mostrando una
  advertencia explícita antes de confirmar, no bloqueando la acción.
- ¿Qué pasa si dos movimientos bancarios distintos, del mismo importe y fecha muy cercana,
  compiten por la misma sugerencia de ticket? El sistema debe sugerir el ticket para ambos si
  ambos son candidatos razonables, pero solo dejar que uno de los dos efectivamente lo concilie —
  el segundo, al confirmar, se encuentra con que el ticket ya no está disponible (ver Escenario 3
  de la Historia 1) y debe elegir otro candidato o crear uno nuevo.
- ¿Qué pasa si se deshace la conciliación de un movimiento ya vinculado (p. ej. se vinculó al
  ticket equivocado por error)? Debe poder desvincularse, dejando tanto el movimiento como el
  ticket disponibles de nuevo para una nueva conciliación (el ticket no se borra, solo se rompe el
  vínculo).
- ¿Qué pasa si el proceso de generación automática diaria de gastos periódicos vencidos corre
  entre el momento en que el usuario abre la revisión de un movimiento y el momento en que
  confirma "vincular a gasto periódico"? El sistema debe rechazar la vinculación si para
  entonces ya existe un ticket generado para esa ocurrencia (mismo mensaje que si el gasto
  periódico ya no tiene una ocurrencia pendiente de vincular), y el usuario debe usar en su
  lugar la Historia 1 sobre el ticket recién generado.
- ¿Qué pasa con un movimiento que ya tenía la conciliación "clásica" (ticket creado directamente
  al confirmar la importación, comportamiento actual)? Debe seguir siendo equivalente a una
  conciliación manual — mismo modelo, sin migración de datos necesaria, solo una forma más de
  llegar al mismo estado final (movimiento↔ticket vinculados).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Al revisar un movimiento bancario importado sin conciliar, el sistema DEBE ofrecer
  la opción de vincularlo a un ticket ya existente en lugar de crear uno nuevo.
- **FR-002**: El sistema DEBE permitir buscar entre TODOS los tickets existentes de la familia
  (por importe, fecha, proveedor o descripción) al vincular manualmente un movimiento, sin
  restringir la búsqueda a los miembros que comparten la cuenta bancaria de ese movimiento.
- **FR-003**: Un ticket solo puede estar conciliado contra un movimiento bancario a la vez — el
  sistema DEBE rechazar vincular un movimiento a un ticket que ya tiene otra conciliación activa,
  con un mensaje explícito.
- **FR-004**: El sistema DEBE proponer automáticamente, para cada movimiento sin conciliar,
  los tickets existentes candidatos (de cualquier miembro de la familia, sin restringir por
  cuenta bancaria compartida) cuyo importe coincida (dentro de una tolerancia mínima por
  redondeo) y cuya fecha esté dentro de una ventana de ±3 días respecto a la fecha del movimiento.
- **FR-005**: Cuando existan varios candidatos para un mismo movimiento, el sistema DEBE
  ordenarlos de más a menos probable (proximidad de importe y luego de fecha).
- **FR-006**: El sistema DEBE registrar, para cada conciliación, si se resolvió aceptando una
  sugerencia automática o buscando manualmente, y en el primer caso qué candidato concreto se
  propuso.
- **FR-007**: El sistema DEBE seguir soportando la creación de un ticket nuevo al confirmar un
  movimiento sin conciliar (comportamiento actual, sin cambios) como alternativa a vincularlo a
  uno existente.
- **FR-008**: El sistema DEBE permitir deshacer una conciliación ya hecha, dejando el movimiento
  bancario y el ticket disponibles de nuevo, sin borrar ni el uno ni el otro.
- **FR-009**: El sistema DEBE avisar explícitamente (sin bloquear) cuando el usuario intente
  conciliar un movimiento con un ticket cuyo importe difiera en más de un 10% del importe del
  movimiento.
- **FR-010**: Un ticket generado automáticamente por un gasto periódico vencido (comportamiento
  ya existente) DEBE poder conciliarse contra un movimiento bancario exactamente igual que
  cualquier otro ticket — no requiere un modelo de datos ni un flujo distintos.
- **FR-011**: Al consultar un ticket que está conciliado, el sistema DEBE mostrar de forma visible
  que tiene un movimiento bancario vinculado, con acceso directo a ese movimiento.
- **FR-012**: Al revisar un movimiento bancario importado sin conciliar, el sistema DEBE ofrecer
  también la opción de vincularlo a un gasto periódico activo ya existente, como alternativa a
  vincularlo a un ticket (FR-001) o a crear uno nuevo (FR-007).
- **FR-013**: Al vincular un movimiento a un gasto periódico, el sistema DEBE: generar el ticket
  de esa ocurrencia con la fecha e importe del movimiento (mismos repartos que la generación
  automática diaria existente), conciliarlo automáticamente contra el movimiento (misma relación
  1:1 de FR-003), y avanzar la próxima fecha de vencimiento del gasto periódico — para que la
  generación automática diaria no cree un ticket duplicado para esa misma ocurrencia.
- **FR-014**: El sistema DEBE rechazar vincular un movimiento a un gasto periódico cuya ocurrencia
  ya tiene un ticket generado (automática o manualmente) para la fecha de vencimiento vigente en
  ese momento, con un mensaje explícito — la Historia 1 (vincular a ese ticket) es la vía correcta
  en ese caso.
- **FR-015**: El sistema DEBE proponer también gastos periódicos activos como candidatos de
  sugerencia automática (junto a los tickets de FR-004), cuando su importe coincida (tolerancia de
  redondeo) y su próxima fecha de vencimiento esté dentro de la ventana de ±3 días respecto a la
  fecha del movimiento.

### Key Entities

- **Conciliación bancaria**: vínculo entre un movimiento de extracto bancario importado y un
  ticket ya existente. Atributos: el movimiento, el ticket, el origen (automática/manual), y —
  solo si el origen es automático — el nivel de confianza o la proximidad de importe/fecha que
  motivó la sugerencia. Relación 1:1 en ambos sentidos (un movimiento concilia como mucho un
  ticket; un ticket se concilia como mucho contra un movimiento).
- **Movimiento bancario importado**: ya existente en el sistema (registro de un extracto
  bancario) — pasa a poder estar en estado "conciliado contra un ticket" además de sus estados
  actuales (pendiente, confirmado con ticket nuevo, rechazado, duplicado).
- **Ticket**: ya existente en el sistema (gasto registrado, de cualquier origen: manual, foto,
  Telegram, o generado automáticamente por un gasto periódico vencido) — pasa a poder tener, como
  mucho, una conciliación bancaria asociada.
- **Gasto periódico (`PeriodicExpense`)**: ya existente en el sistema — pasa a poder ser destino
  directo de una conciliación (Historia 4): vincular un movimiento a él genera el ticket de la
  ocurrencia vigente (con la fecha/importe reales del movimiento) y avanza su próxima fecha de
  vencimiento, en vez de esperar a la generación automática diaria. No se introduce una entidad
  de "ocurrencia" separada — la ocurrencia vigente es siempre la que marca `next_date` en cada
  momento.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Un usuario puede conciliar un movimiento bancario contra un ticket ya existente sin
  crear ningún duplicado, en menos de 30 segundos desde que abre la revisión del movimiento.
- **SC-002**: Cuando existe un ticket candidato razonable (mismo importe, fecha cercana), el
  sistema lo propone como sugerencia en el 100% de los casos, sin que el usuario tenga que
  buscarlo manualmente.
- **SC-003**: El número de tickets duplicados creados por movimientos que ya tenían un gasto
  registrado por otra vía se reduce a cero en el flujo normal de revisión (frente al 100% de
  duplicación forzosa del comportamiento actual, donde confirmar siempre crea un ticket nuevo).
- **SC-004**: Un usuario puede distinguir, para cualquier conciliación ya hecha, si fue automática
  o manual, sin tener que consultar ningún otro dato adicional.
- **SC-005**: Un usuario puede conciliar un movimiento contra un gasto periódico ya existente sin
  esperar a la generación automática diaria, y esa ocurrencia nunca vuelve a generar un ticket
  automático duplicado.

## Assumptions

- La ventana de tolerancia de fecha para sugerir candidatos automáticos es de ±3 días (motivado
  por el desfase habitual entre la fecha del gasto y la fecha de liquidación bancaria) y la
  tolerancia de importe es solo por redondeo de centavos — ambos son valores iniciales
  razonables, ajustables si en el uso real resultan demasiado estrictos o laxos.
- La conciliación es exclusivamente 1:1 (un movimiento con un ticket) — no se contempla en esta
  spec agrupar varios movimientos contra un ticket ni un movimiento contra varios tickets
  (p. ej. una compra pagada en dos partes). Si apareciera esa necesidad, sería una spec aparte.
  Vincular a un gasto periódico (Historia 4) no es una excepción a esto: internamente genera un
  ticket normal y concilia contra él, así que sigue siendo 1:1 movimiento↔ticket.
- No se contempla conciliación automática silenciosa (aceptar una sugerencia sin que el usuario
  la confirme explícitamente) — todas las conciliaciones, automáticas o manuales, requieren una
  acción explícita del usuario que las confirme.
- El comportamiento actual (confirmar un movimiento crea siempre un ticket nuevo) se mantiene
  disponible sin cambios — esta spec añade una alternativa, no sustituye la existente.
- No existen datos previos que migrar: la placeholder `BankReconciliations` del sistema .NET
  legacy nunca se usó (tabla vacía sin filas), así que esta feature parte de cero en el sistema
  actual (agente Rust), sin arrastrar ningún dato del sistema anterior.
