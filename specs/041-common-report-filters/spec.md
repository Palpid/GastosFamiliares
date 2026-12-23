# Feature Specification: Informes oficiales y filtros comunes

**Feature Branch**: `041-common-report-filters`

**Created**: 2026-08-31

**Status**: Draft

## Clarifications

### Session 2026-08-31

- Q: ¿Cuántas apariciones consecutivas con el mismo importe aproximado y periodicidad bastan
  para proponer un gasto como recurrente, y cuánto tiempo de ausencia antes de señalarlo "ha
  dejado de aparecer"? → A: 3 apariciones consecutivas; ausencia = 1 periodo completo sin
  aparecer tras la fecha esperada (umbral conservador, pocos falsos positivos).
- Q: ¿La preferencia de periodo de un informe se recuerda entre visitas, o siempre vuelve al mes
  actual por defecto? → A: Siempre mes actual — no se recuerda ninguna preferencia entre visitas.

**Input**: User description: "Informes oficiales y filtros comunes (Capacidad D de la entrada
maestra de evolución, secciones 10.1/10.2/10.5/10.6/10.7): barra de filtros coherente y visible
en todas las pantallas de informes (periodo con mes actual por defecto, intervalo personalizado,
tipo de movimiento, pagador, receptor de ingreso, beneficiario del gasto, categoría/subárbol,
artículo genérico, producto, establecimiento, tipo de establecimiento y contexto,
cuenta/instrumento de pago, origen, estado de validación/conciliación/duplicidad, agrupación
temporal) con filtros activos siempre visibles, restablecer, navegación coherente entre informes,
indicación explícita de 'sin datos', y acceso desde un total agregado al detalle que lo compone.
Informe de ingresos/gastos/ahorro por periodo con comparación al periodo anterior e interanual,
excluyendo transferencias internas y liquidaciones de tarjeta (specs/039). Ampliación de los
informes ya existentes de categorías/artículos/proveedores con evolución temporal y comparación
de precios. Identificación de gastos recurrentes (suscripciones, cuotas, cambios de precio,
cobros inesperados) como propuesta validable por el usuario, nunca aplicada en silencio. No
incluye la vista de calidad/conciliación (ya cubierta por specs/039) ni la gestión de
presupuestos (NEEDS CLARIFICATION si existe ya)." — extraído de la entrada maestra de evolución
de Gastos Familiares (Capacidad D), sección "Fase 2 — Informes familiares".

`specs/026-agent-reports` ya implementa 5 tipos de informe (Aportación vs Gasto, Evolución
Temporal, Top Productos, Top Categorías, Consumo por Artículo) pero con un filtro mínimo
(solo periodo y artículo) — esta spec generaliza los filtros a todos los informes y añade el
informe de ingresos/gastos/ahorro y la detección de recurrentes.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Aplicar los mismos filtros en cualquier informe (Priority: P1)

Un miembro de la familia quiere poder acotar cualquier informe (no solo uno) por periodo,
persona, categoría, establecimiento, cuenta o estado — con los mismos controles en todas las
pantallas, para entender exactamente qué datos componen cada resultado sin tener que adivinar
qué se incluyó y qué no.

**Why this priority**: Es el problema concreto que motiva esta spec — hoy los informes ya
existen pero con muy pocos filtros, y cada pantalla es distinta. Sin esto, ninguna de las demás
historias tiene una base coherente sobre la que construirse.

**Independent Test**: Con datos de varios miembros, categorías y cuentas ya registrados, el
usuario aplica un filtro (p. ej. un miembro concreto y un rango de fechas) en un informe — ve el
resultado acotado, el filtro activo visible, y puede restablecerlo con una acción — y al cambiar
a otro informe compatible, el mismo filtro sigue aplicado sin tener que volver a configurarlo.

**Acceptance Scenarios**:

1. **Given** cualquier pantalla de informe, **When** el usuario la abre, **Then** ve una barra de
   filtros con, como mínimo: periodo (mes actual por defecto), tipo de movimiento, pagador,
   receptor de ingreso, beneficiario del gasto, categoría, artículo genérico, establecimiento,
   cuenta/instrumento de pago, origen, y estado de validación/conciliación/duplicidad.
2. **Given** un filtro aplicado, **When** el usuario lo consulta, **Then** el filtro activo es
   visible de forma permanente (no oculto en un menú que hay que reabrir), y existe una acción
   para restablecer todos los filtros de una vez.
3. **Given** una combinación de filtros sin ningún dato que la cumpla, **When** el usuario la
   aplica, **Then** el informe indica explícitamente que no hay datos para esa selección, en vez
   de mostrar una tabla o gráfica vacía sin explicación.
4. **Given** un total agregado en cualquier informe (p. ej. el gasto total de una categoría),
   **When** el usuario interactúa con él, **Then** puede acceder al detalle de los movimientos
   que lo componen.
5. **Given** los filtros de pagador y de beneficiario del gasto, **When** el usuario los
   configura, **Then** son controles independientes — nunca un único campo combinado que mezcle
   ambos conceptos.

---

### User Story 2 - Consultar ingresos, gastos y ahorro con comparación (Priority: P1)

Un miembro quiere ver, para un periodo, el total de ingresos, gastos y ahorro de la familia, y
compararlo con el periodo anterior y con el mismo periodo del año anterior — para saber si están
ahorrando más o menos que antes, sin que transferencias internas o liquidaciones de tarjeta
distorsionen la cifra.

**Why this priority**: Es el informe financiero más básico que falta — sin él, ninguna
comparación temporal fiable es posible, y es la puerta de entrada habitual a cualquier revisión
económica familiar.

**Independent Test**: Con datos de al menos dos periodos consecutivos y una transferencia interna
ya marcada como tal (`specs/039`), el usuario consulta el informe de un periodo — ve ingresos,
gastos, ahorro neto, % de ahorro, comparación con el periodo anterior, y la transferencia interna
no aparece ni en ingresos ni en gastos.

**Acceptance Scenarios**:

1. **Given** ingresos y gastos registrados en un mes, **When** el usuario consulta el informe de
   ese mes, **Then** ve ingresos totales, gastos totales, ahorro neto, y % de ahorro.
2. **Given** datos del mes anterior también disponibles, **When** el usuario consulta el
   informe, **Then** ve la comparación (variación absoluta y porcentual) con el periodo anterior.
3. **Given** datos del mismo mes del año anterior también disponibles, **When** el usuario
   consulta el informe, **Then** ve también la comparación interanual; si no hay datos
   suficientes para esa comparación, el informe lo indica en vez de mostrar una cifra engañosa.
4. **Given** una transferencia interna y una liquidación de tarjeta de crédito ya conciliadas
   (`specs/039`), **When** el usuario consulta el informe, **Then** ninguna de las dos aparece en
   los totales de ingresos ni de gastos.

---

### User Story 3 - Explorar categorías, artículos y proveedores en detalle (Priority: P2)

Un miembro quiere ver la evolución temporal del gasto por categoría, por artículo genérico y por
proveedor/establecimiento, y comparar el precio de un mismo artículo entre distintos
establecimientos — para entender no solo cuánto se gasta, sino dónde y cómo cambia con el tiempo.

**Why this priority**: Amplía informes que ya existen (`specs/026`) con más profundidad —
valioso pero no bloqueante, ya hay algo que funciona hoy en su forma actual.

**Independent Test**: Con compras del mismo artículo genérico en dos establecimientos distintos
en fechas distintas, el usuario consulta el informe de ese artículo — ve su evolución temporal de
gasto y la comparación de precio entre los dos establecimientos.

**Acceptance Scenarios**:

1. **Given** compras de una categoría en varios meses, **When** el usuario consulta su informe,
   **Then** ve la evolución temporal del gasto de esa categoría, no solo un total del periodo.
2. **Given** el mismo artículo genérico comprado en dos establecimientos distintos, **When** el
   usuario consulta su informe, **Then** ve una comparación de precio entre ambos.
3. **Given** un proveedor/establecimiento, **When** el usuario consulta su informe, **Then** ve
   gasto total, número de compras, importe medio, y las categorías/artículos comprados ahí.

---

### User Story 4 - Detectar gastos recurrentes sin aplicarlos en silencio (Priority: P3)

Un miembro quiere que el sistema le señale qué gastos parecen recurrentes (suscripciones, cuotas)
y le avise si uno ha cambiado de precio o ha dejado de aparecer — para no tener que revisar el
histórico entero a mano, sin que el sistema decida por él qué es o no una suscripción.

**Why this priority**: Mejora la experiencia sobre lo que ya funciona con las Historias 1-3 —
información útil pero no indispensable para el valor central de esta spec.

**Independent Test**: Con un gasto del mismo importe apareciendo el mismo día de varios meses
consecutivos, el usuario consulta la vista de recurrentes — ve ese gasto propuesto como
recurrente, marcado como propuesta, sin que se haya aplicado ninguna clasificación automática que
el usuario no haya visto.

**Acceptance Scenarios**:

1. **Given** un gasto similar (mismo importe aproximado, misma periodicidad) repetido varias
   veces consecutivas, **When** el usuario consulta la vista de recurrentes, **Then** lo ve
   propuesto como recurrente, con un estado de "propuesta" claramente distinguible de una
   clasificación ya confirmada.
2. **Given** un gasto recurrente ya identificado cuyo importe cambia en una aparición posterior,
   **When** el usuario consulta la vista, **Then** ve señalado ese cambio de precio.
3. **Given** un gasto recurrente que llevaba apareciendo regularmente y deja de hacerlo, **When**
   el usuario consulta la vista, **Then** lo ve señalado como "ha dejado de aparecer" tras superar
   la ventana esperada de aparición.
4. **Given** cualquier propuesta de recurrente, **When** el sistema la genera, **Then** no
   modifica ningún dato del gasto ni lo reclasifica — es una vista de solo lectura hasta que el
   usuario la confirme explícitamente.

---

### Edge Cases

- Un filtro combinado que no tiene sentido para un informe concreto (p. ej. un filtro de
  "artículo genérico" en el informe de ingresos/gastos/ahorro, que no aplica a nivel de línea) —
  el informe debe ignorarlo o deshabilitarlo explícitamente, no fallar ni mostrar un error.
- Navegar de un informe a otro con un filtro que no existe en el destino (p. ej. "artículo
  genérico" no aplica al informe de proveedores) — el filtro compatible se conserva, el que no
  aplica se descarta sin romper la navegación.
- Un periodo comparado (anterior o interanual) sin ningún dato — el informe indica la ausencia de
  comparación en vez de mostrar 0% o infinito como variación.
- Dos establecimientos con el mismo nombre pero distintos (cadenas con varias sucursales) — la
  comparación de precios y el informe de proveedores deben poder distinguirlos si el sistema ya
  los diferencia como registros distintos.
- Un gasto que aparece de forma recurrente pero con importes muy distintos cada vez (p. ej. la
  factura de la luz) — debe poder proponerse como recurrente por periodicidad aunque el importe
  varíe, distinguiendo "recurrente con importe variable" de "cambio de precio inesperado".

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Toda pantalla de informe DEBE mostrar una barra de filtros común con, como mínimo:
  periodo (con intervalo personalizado), tipo de movimiento, persona pagadora, persona receptora
  de ingreso, persona a la que se atribuye el gasto, categoría (y su subárbol), artículo
  genérico, producto/descripción original, establecimiento, tipo de establecimiento, cuenta o
  instrumento de pago, origen (ticket manual/foto/Telegram/extracto bancario), estado de
  validación, estado de conciliación, y agrupación temporal (diaria/semanal/mensual/anual). Sin
  filtro de "estado de posible duplicado" — investigado en `research.md` (Decisión 3): ningún
  movimiento marcado como duplicado llega nunca a convertirse en ticket
  (`bank_import.rs::confirm_one` los rechaza antes), así que no hay ningún ticket que ese filtro
  pudiera acotar; coherente con que la vista de calidad/duplicados ya la cubre `specs/039` (ver
  Assumptions).
- **FR-002**: El periodo DEBE tener siempre como valor inicial el mes actual — el sistema NO DEBE
  recordar ni aplicar una preferencia de periodo de una visita anterior (Clarifications).
- **FR-003**: Los filtros activos DEBEN ser siempre visibles en la pantalla del informe, sin
  requerir abrir un menú o panel oculto para verlos.
- **FR-004**: El sistema DEBE ofrecer una acción para restablecer todos los filtros de un informe
  de una sola vez.
- **FR-005**: Al navegar de un informe a otro compatible, los filtros aplicables DEBEN
  mantenerse; un filtro no aplicable al informe destino se descarta sin producir un error.
- **FR-006**: Cuando una combinación de filtros no arroja ningún dato, el informe DEBE indicarlo
  explícitamente, no mostrar una tabla o gráfica vacía sin explicación.
- **FR-007**: El sistema DEBE permitir acceder, desde cualquier total agregado de un informe, al
  detalle de los movimientos que lo componen.
- **FR-008**: Los filtros de "persona pagadora" y "persona a la que se atribuye el gasto" DEBEN
  ser controles independientes, nunca combinados en un único campo.
- **FR-009**: El sistema DEBE calcular, por periodo, ingresos totales, gastos totales, ahorro
  neto, y porcentaje de ahorro.
- **FR-010**: El informe de ingresos/gastos/ahorro DEBE mostrar la comparación con el periodo
  anterior y, cuando existan datos suficientes, la comparación interanual — indicando
  explícitamente cuándo una comparación no es posible por falta de datos.
- **FR-011**: Las transferencias internas y las liquidaciones de tarjeta de crédito (`specs/039`)
  NO DEBEN incluirse en los totales de ingresos ni de gastos de ningún informe de esta spec.
- **FR-012**: El sistema DEBE mostrar la evolución temporal del gasto por categoría, no solo un
  total agregado del periodo.
- **FR-013**: El sistema DEBE permitir comparar el precio de un mismo artículo genérico entre
  distintos establecimientos.
- **FR-014**: El informe de proveedor/establecimiento DEBE mostrar gasto total, número de
  compras, importe medio, y las categorías/artículos comprados ahí.
- **FR-015**: El sistema DEBE proponer un gasto como recurrente tras detectar 3 apariciones
  consecutivas con el mismo importe aproximado y la misma periodicidad (Clarifications) — como
  propuesta visible, distinguible de una clasificación confirmada, sin aplicar ningún cambio a
  los datos del gasto original.
- **FR-016**: El sistema DEBE señalar cuando un gasto recurrente ya identificado cambia de
  importe, o deja de aparecer tras pasar un periodo completo desde su fecha esperada sin volver a
  registrarse (Clarifications).
- **FR-017**: Ninguna propuesta de recurrente DEBE aplicarse, confirmarse o reclasificar un gasto
  automáticamente — siempre requiere una acción explícita del usuario.

### Key Entities

- **Filtro de informe**: conjunto de criterios (periodo, personas, categoría, artículo,
  establecimiento, cuenta, origen, estados) aplicable de forma consistente a cualquier informe
  que soporte cada criterio concreto.
- **Informe de ingresos/gastos/ahorro**: vista periódica que resume ingresos, gastos, ahorro neto
  y % de ahorro, con comparación al periodo anterior e interanual, excluyendo transferencias
  internas y liquidaciones de tarjeta.
- **Propuesta de gasto recurrente**: agrupación de gastos similares (importe aproximado,
  periodicidad) detectada por el sistema, con un estado de "propuesta" hasta que el usuario la
  confirma o descarta — nunca aplicada por sí sola.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Un usuario puede aplicar el mismo filtro (p. ej. un miembro y un periodo) en
  cualquier informe de la aplicación sin tener que volver a aprender un control distinto por
  pantalla.
- **SC-002**: El 100% de las pantallas de informe muestran sus filtros activos de forma visible y
  ofrecen restablecerlos con una sola acción.
- **SC-003**: Un usuario puede llegar del gasto total de una categoría a la lista de movimientos
  que lo componen en un único paso.
- **SC-004**: El informe de ingresos/gastos/ahorro nunca incluye una transferencia interna ni una
  liquidación de tarjeta en sus totales — verificable en el 100% de los casos de prueba.
- **SC-005**: Un usuario puede identificar sus gastos recurrentes probables sin tener que revisar
  manualmente el histórico completo, y ninguna propuesta de recurrente cambia datos sin
  confirmación explícita.

## Assumptions

- La gestión de presupuestos por categoría (mencionada en la entrada maestra como capacidad
  relacionada) queda fuera de esta spec — se confirmó que no existe ningún concepto de
  presupuesto en el código actual (ni en el agente Rust ni en el sistema .NET histórico), así que
  no hay nada que "ampliar"; sería una spec nueva y separada si se decide construirla.
- La "vista de calidad y pendientes" (tickets sin validar, movimientos sin conciliar, posibles
  duplicados) ya quedó cubierta por `specs/039-advanced-bank-reconciliation` (FR-016 de esa
  spec) — esta spec no la duplica.
- El "contexto de consumo" (doméstico/restauración/ocio) mencionado en la entrada maestra como
  filtro no existe todavía como dato capturado en ningún ticket — queda fuera de esta spec como
  filtro por ahora (Assumptions), ya que introducirlo exige antes decidir dónde y cómo se captura
  ese dato (revisión manual, detección por IA, o ambas), que es una decisión de producto propia,
  no de esta ronda de informes.
- Esta spec reutiliza y extiende el sistema de informes ya existente (`specs/026-agent-reports`)
  en vez de sustituirlo — los 5 tipos de informe actuales (Aportación vs Gasto, Evolución
  Temporal, Top Productos, Top Categorías, Consumo por Artículo) siguen funcionando, ampliados
  con los filtros comunes de esta spec.
