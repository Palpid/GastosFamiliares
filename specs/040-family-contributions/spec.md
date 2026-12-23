# Feature Specification: Entidad familiar — aportaciones y atribución del gasto

**Feature Branch**: `040-family-contributions`

**Created**: 2026-08-31

**Status**: Draft

## Clarifications

### Session 2026-08-31

- Q: ¿Existe ya (o debe crearse) el concepto de una cuenta marcada explícitamente como "cuenta
  familiar", distinta de las personales, o se determina de otra forma (p. ej. cualquier cuenta
  compartida por todos los miembros activos)? → A: Cuenta marcada explícitamente como "familiar"
  — un campo/flag nuevo en el modelo de cuenta, no inferido de sus miembros compartidos.
- Q: Cuando un miembro paga un gasto familiar directamente desde su cuenta personal, ¿el sistema
  debe proponerlo automáticamente como aportación al confirmar el gasto, o debe ser siempre una
  acción explícita sin sugerencia previa? → A: Se propone automáticamente, con confirmación del
  usuario antes de contarlo como aportación (nunca se acepta en silencio).
- Q: Cuando dinero ya contado como aportación se devuelve de la cuenta familiar a la personal de
  quien lo aportó, ¿debe revertir el histórico del periodo original, o registrarse como
  aportación negativa nueva en el periodo de la devolución? → A: Aportación negativa nueva en el
  periodo de la devolución — el histórico de periodos ya consultados nunca cambia
  retroactivamente.

**Input**: User description: "Entidad familiar, aportaciones y atribución del gasto por línea
(Capacidad C de la entrada maestra de evolución): la familia se analiza como una entidad
económica virtual aunque sus miembros usen cuentas separadas — el sistema debe distinguir quién
recibe un ingreso, quién aporta dinero a la familia, quién paga materialmente, y a quién se
atribuye/beneficia el gasto. Informe de aportaciones (importe aportado, % de aportación,
participación en ingresos, gasto atribuido, % de gasto atribuido, evolución mensual/anual) sin
calcular ni recomendar compensaciones económicas entre miembros. Reparto porcentual actual a
nivel de ticket se conserva; evolución futura permite atribuir líneas individuales del ticket a
uno o varios miembros, con las líneas sin atribución individual usando el reparto porcentual del
ticket." — extraído de la entrada maestra de evolución de Gastos Familiares (Capacidad C),
sección "Fase 2 — Informes familiares".

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Comparar aportación y gasto familiar sin calcular deudas (Priority: P1)

Un miembro de la familia quiere entender, para un periodo dado, cuánto ha aportado cada persona a
la economía familiar frente a cuánto gasto familiar se le atribuye — para tener una foto clara de
equilibrio, sin que el sistema le diga "fulano debe X euros a mengano".

**Why this priority**: Es el valor central de esta capacidad y el que ya existe parcialmente hoy
(informe "Aportación vs Gasto") — sin esto no hay nada que entregar.

**Independent Test**: Con datos de varios meses ya registrados (ingresos, aportaciones y gastos
de al menos dos miembros), el usuario abre el informe de aportaciones para un periodo — ve, por
miembro, el importe aportado, su porcentaje sobre el total aportado, su participación en los
ingresos familiares, el gasto familiar atribuido, y su porcentaje sobre el gasto total — sin
ningún saldo de "quién debe a quién".

**Acceptance Scenarios**:

1. **Given** dos miembros con ingresos, aportaciones y gastos ya registrados en un mes, **When**
   el usuario consulta el informe de aportaciones de ese mes, **Then** ve para cada miembro:
   importe aportado, % de aportación, participación en ingresos, gasto atribuido, % de gasto
   atribuido.
2. **Given** el mismo informe, **When** el usuario lo revisa completo, **Then** en ningún lugar
   aparece un cálculo de compensación, saldo pendiente entre miembros, ni sugerencia de quién
   debe transferir dinero a quién.
3. **Given** varios meses de histórico, **When** el usuario consulta la evolución, **Then** puede
   ver cómo cambian aportación y gasto atribuido de cada miembro mes a mes y año a año.

---

### User Story 2 - Registrar qué cuenta como aportación familiar (Priority: P1)

Al mover dinero hacia la economía familiar (transferir de una cuenta personal a la familiar,
pagar un gasto familiar directamente desde una cuenta personal), un miembro quiere que ese
movimiento se registre y se compute como su aportación — para que el informe de la Historia 1 sea
correcto, no solo el resultado final.

**Why this priority**: Sin datos de entrada correctos, el informe de la Historia 1 mostraría
números vacíos o erróneos — es la mitad "de entrada" del mismo problema, igual de indispensable.

**Independent Test**: Con una transferencia de una cuenta personal a la cuenta familiar ya
registrada (o conciliada, si viene de un extracto bancario — ver `specs/038`/`specs/039`), el
usuario consulta el informe de aportaciones del periodo correspondiente y ve esa transferencia
reflejada como aportación de quien la hizo.

**Acceptance Scenarios**:

1. **Given** una transferencia de una cuenta personal de un miembro a la cuenta familiar,
   **When** se registra, **Then** cuenta como aportación de ese miembro en el periodo
   correspondiente.
2. **Given** un gasto familiar pagado directamente desde la cuenta personal de un miembro (sin
   pasar por la cuenta familiar), **When** se registra, **Then** el sistema permite contarlo como
   aportación directa de ese miembro (mismo importe que el gasto, sin doble cómputo).
3. **Given** un gasto familiar ya pagado desde la cuenta familiar con dinero previamente
   transferido por un miembro, **When** se consulta el informe, **Then** esa aportación se cuenta
   una sola vez — el gasto posterior pagado con ese dinero no genera una segunda aportación.
4. **Given** el ingreso mensual (nómina) de un miembro registrado pero no transferido ni usado
   para pagar nada familiar todavía, **When** se consulta el informe de aportaciones, **Then** ese
   ingreso NO cuenta como aportación — solo aparece en su participación en ingresos, no en su
   aportación.

---

### User Story 3 - Atribuir líneas de un ticket a miembros concretos (Priority: P2)

Al revisar un ticket con varias líneas de compra, un miembro quiere poder asignar líneas
concretas (por ejemplo, la ropa de un hijo, o un artículo de uso exclusivamente personal) a uno o
varios miembros específicos, en vez de que todo el ticket se reparta con el mismo porcentaje
familiar general — para que el gasto atribuido de la Historia 1 refleje quién se beneficia
realmente de cada compra, no solo un reparto agregado por ticket.

**Why this priority**: Mejora la precisión de la atribución de gasto sobre lo que ya funciona con
las Historias 1 y 2 (reparto por ticket completo) — valioso pero no bloqueante; el reparto actual
por ticket sigue siendo una atribución válida mientras tanto.

**Independent Test**: Con un ticket de varias líneas, el usuario atribuye una línea concreta a un
miembro — al consultar el informe de gasto atribuido de ese miembro, esa línea aparece contada
para él según su atribución individual, y el resto del ticket sigue repartiéndose según el
reparto porcentual general del ticket.

**Acceptance Scenarios**:

1. **Given** un ticket con varias líneas y su reparto porcentual general ya definido, **When** el
   usuario atribuye una línea concreta a un único miembro, **Then** el gasto atribuido de esa
   línea pasa a ser 100% de ese miembro, y el resto de líneas sin atribución individual sigue
   usando el reparto porcentual general del ticket.
2. **Given** una línea atribuida a varios miembros a la vez, **When** se consulta el informe,
   **Then** el importe de esa línea se reparte entre esos miembros según se haya indicado (a
   partes iguales por defecto, si no se especifica otra proporción).
3. **Given** un ticket sin ninguna línea atribuida individualmente, **When** se consulta el
   informe de gasto atribuido, **Then** se comporta exactamente igual que hoy — el reparto
   porcentual general del ticket completo, sin cambios.
4. **Given** las atribuciones de línea de un ticket, **When** se suman todas (individuales +
   las que quedan en el reparto general), **Then** cubren el 100% del importe del ticket, salvo
   un importe que el usuario haya marcado explícitamente como excluido o pendiente de asignar.

---

### Edge Cases

- Un miembro sin cuenta personal propia, que solo recibe/gasta a través de la cuenta familiar —
  toda la aportación de esa persona a través de esa cuenta debe seguir siendo atribuible a ella,
  no perderse por no tener cuenta separada.
- Un reintegro o transferencia posterior de la cuenta familiar de vuelta a la cuenta personal de
  un miembro (p. ej. un adelanto que se devuelve) — se registra como aportación negativa en el
  periodo de la devolución (FR-018), nunca revirtiendo el periodo original.
- Un mismo importe de dinero transferido y usado para pagar un gasto no debe aparecer contado dos
  veces (ni como doble aportación, ni como aportación más gasto atribuido sin la aportación
  correspondiente).
- Un miembro con ingresos pero sin ninguna aportación ni gasto atribuido en un periodo — debe
  seguir apareciendo en el informe con sus columnas en cero, no desaparecer de la lista.
- Un periodo sin datos suficientes de ningún miembro — el informe debe indicarlo explícitamente
  en vez de mostrar una tabla vacía sin explicación.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El sistema DEBE distinguir, para cada movimiento económico, estas dimensiones por
  separado: quién recibe un ingreso, quién aporta dinero a la economía familiar, quién realiza
  materialmente el pago, y a quién se atribuye o beneficia el gasto.
- **FR-002**: El sistema DEBE calcular, para cada miembro y periodo (mes, año), el importe total
  aportado a la familia y su porcentaje sobre el total aportado por todos los miembros.
- **FR-003**: El sistema DEBE calcular, para cada miembro y periodo, su participación en los
  ingresos familiares totales.
- **FR-004**: El sistema DEBE calcular, para cada miembro y periodo, el gasto familiar que se le
  atribuye y su porcentaje sobre el gasto familiar total.
- **FR-005**: El informe de aportaciones DEBE mostrar la evolución mensual y anual de aportación,
  participación en ingresos, y gasto atribuido de cada miembro.
- **FR-006**: El sistema NO DEBE calcular ni mostrar compensaciones, saldos pendientes, ni
  sugerencias de transferencia entre miembros en ningún informe de esta capacidad.
- **FR-007**: El sistema DEBE permitir marcar explícitamente una cuenta como "cuenta familiar"
  (Clarifications) — un atributo propio de la cuenta, no inferido de qué miembros la comparten.
  Una transferencia desde la cuenta personal de un miembro a una cuenta marcada como familiar
  DEBE contar como aportación de ese miembro en el periodo en que se produce.
- **FR-008**: Cuando un gasto familiar se paga directamente desde la cuenta personal de un
  miembro (sin pasar por la cuenta familiar), el sistema DEBE proponer automáticamente contarlo
  como aportación directa de ese miembro por el mismo importe, pendiente de confirmación
  explícita del usuario antes de aplicarse (Clarifications) — nunca se acepta en silencio.
- **FR-009**: Un gasto familiar pagado desde la cuenta familiar con dinero ya aportado
  anteriormente por un miembro NO DEBE generar una segunda aportación — la aportación se cuenta
  una sola vez, en el momento de la transferencia original.
- **FR-010**: Un ingreso personal (nómina, sueldo) NO DEBE contarse como aportación familiar
  mientras no se destine explícitamente a la familia (transferencia) o se use directamente para
  pagar un gasto familiar (FR-007/FR-008) — aparece en la participación de ingresos (FR-003) pero
  no en la aportación (FR-002) hasta entonces.
- **FR-011**: El sistema DEBE seguir soportando el reparto porcentual actual a nivel de ticket
  completo (comportamiento existente, sin cambios) para todo ticket sin atribuciones de línea
  individuales.
- **FR-012**: El sistema DEBE permitir atribuir una línea concreta de un ticket a uno o varios
  miembros específicos, como alternativa al reparto porcentual general de ese ticket.
- **FR-013**: Cuando una línea se atribuye a varios miembros sin indicar una proporción explícita,
  el sistema DEBE repartirla a partes iguales entre ellos.
- **FR-014**: Las líneas de un ticket sin atribución individual DEBEN seguir usando el reparto
  porcentual general del ticket, sin requerir que el usuario las atribuya una a una.
- **FR-015**: La suma de las atribuciones de un ticket (líneas individuales + reparto general del
  resto) DEBE cubrir el 100% del importe familiar del ticket, salvo un importe que el usuario
  marque explícitamente como excluido o pendiente de asignar.
- **FR-016**: El sistema DEBE distinguir, para cualquier gasto, si es personal (atribuido en su
  totalidad a un único miembro) o compartido familiar (atribuido a varios miembros o a la
  familia como conjunto).
- **FR-017**: Un miembro con ingresos, aportación o gasto atribuido en cero durante un periodo
  DEBE seguir apareciendo en el informe de ese periodo con esas columnas en cero, no omitirse de
  la lista.
- **FR-018**: Cuando dinero ya contado como aportación se devuelve de la cuenta familiar a la
  cuenta personal de quien lo aportó, el sistema DEBE registrarlo como una aportación negativa
  nueva en el periodo en que ocurre la devolución (Clarifications) — NUNCA DEBE modificar el
  importe de aportación ya mostrado para el periodo original.

### Key Entities

- **Cuenta familiar**: cuenta marcada explícitamente con un atributo propio que la distingue de
  una cuenta personal (Clarifications) — determina qué transferencias cuentan como aportación
  (FR-007), no se infiere de qué miembros la comparten.
- **Aportación**: registro de que un movimiento (transferencia a la cuenta familiar, pago directo
  de un gasto familiar desde una cuenta personal, o una devolución posterior como aportación
  negativa) cuenta como contribución económica de un miembro a la familia, con su importe, fecha,
  miembro aportante, y origen (transferencia, pago directo, o reintegro).
- **Atribución de línea de ticket**: relación entre una línea concreta de un ticket y uno o varios
  miembros específicos, con la proporción de esa línea que corresponde a cada uno — coexiste con
  el reparto porcentual general ya existente a nivel de ticket completo (`specs/002`/histórico),
  que sigue aplicándose a toda línea sin atribución individual propia.
- **Informe de aportaciones**: vista periódica (mensual/anual) que compara, por miembro, importe
  aportado, % de aportación, participación en ingresos, gasto atribuido y % de gasto atribuido —
  sin ningún cálculo de compensación entre miembros.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Un usuario puede ver, para cualquier periodo con datos, la aportación y el gasto
  atribuido de cada miembro de la familia en una sola pantalla, sin tener que sumar manualmente
  transferencias ni tickets.
- **SC-002**: Ningún informe de esta capacidad muestra jamás una cifra de "quién debe a quién" —
  verificable en el 100% de las combinaciones de datos de prueba.
- **SC-003**: Una transferencia de una cuenta personal a la familiar, y un gasto familiar pagado
  después con ese mismo dinero, se reflejan como una única aportación — nunca como dos, ni como
  cero.
- **SC-004**: Un usuario puede atribuir una línea de un ticket a un miembro concreto sin afectar
  al reparto del resto de líneas de ese mismo ticket.
- **SC-005**: Un ingreso personal no transferido ni usado para un gasto familiar nunca aparece
  contado como aportación en el informe, en el 100% de los casos de prueba.

## Assumptions

- Esta spec depende de que existan movimientos de transferencia identificables entre cuentas
  personales y la cuenta familiar — se apoya en el modelo de transferencias internas de
  `specs/039-advanced-bank-reconciliation` (FR-007/FR-008 de esa spec) cuando el origen es un
  movimiento bancario importado; un registro manual de aportación (sin extracto bancario de por
  medio) también debe ser posible, sin depender de que exista un movimiento importado.
- El reparto porcentual general de un ticket (ya existente) y la atribución de línea individual
  (nueva, Historia 3) son dos mecanismos que coexisten — no se sustituye uno por otro, y ningún
  ticket existente pierde su reparto actual por el simple hecho de introducir esta capacidad.
- No se incluye en esta spec ningún cálculo, sugerencia o flujo de compensación/transferencia
  entre miembros — es una decisión de diseño explícita (FR-006), no una omisión.
- La gestión de presupuestos por categoría (mencionada en la entrada maestra como capacidad
  relacionada de informes) queda fuera de esta spec — pertenece a `specs/041` (informes oficiales
  y filtros) si se confirma que no existe ya.
