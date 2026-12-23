# Feature Specification: Conciliación bancaria avanzada

**Feature Branch**: `039-advanced-bank-reconciliation`

**Created**: 2026-08-30

**Status**: Draft

## Clarifications

### Session 2026-08-30

- Q: ¿La familia siempre tendrá un extracto detallado de tarjeta (compra a compra) además del
  cargo agregado en la cuenta bancaria, o a veces solo se dispondrá del cargo agregado de la
  liquidación? → A: Ambos casos son posibles, coexistiendo — el sistema debe soportar los dos
  modos.
- Q: ¿La conciliación N:M/de tarjeta de crédito debe seguir exactamente la misma regla que
  `specs/038` (toda conciliación requiere confirmación explícita), o puede haber un caso de
  confianza muy alta donde el sistema la proponga ya pre-aceptada? → A: Misma regla que
  `specs/038` — siempre confirmación explícita, sin excepción.
- Q: Cuando un movimiento provisional se sustituye por su confirmación con un importe distinto,
  ¿se actualiza automáticamente el hecho económico ya conciliado, o se marca como discrepancia
  pendiente de revisión manual? → A: Se marca como discrepancia pendiente de revisión manual —
  nunca se ajusta en silencio un importe ya conciliado.

**Input**: User description: "Conciliación bancaria avanzada (extiende specs/038-bank-reconciliation):
tarjetas de débito y crédito como cuentas con saldo pendiente y liquidaciones periódicas,
transferencias internas entre cuentas propias, conciliación N:M (uno a muchos, muchos a uno,
parcial) entre movimientos financieros y hechos económicos (tickets/gastos), estados ricos de
conciliación con explicabilidad de las coincidencias propuestas, y distinción de tipos económicos
(gasto/ingreso/devolución/transferencia) y estados de movimiento (pendiente/confirmado/anulado/
sustituido)." — extraído de la entrada maestra de evolución de Gastos Familiares (Capacidades A y
B), sección "Fase 1 — Fiabilidad financiera".

## User Scenarios & Testing *(mandatory)*

`specs/038-bank-reconciliation` ya resuelve la conciliación simple 1:1 (movimiento de cuenta
corriente ↔ ticket, o movimiento ↔ ocurrencia de gasto periódico). Esta spec generaliza ese
modelo para los casos que 038 dejó fuera de alcance a propósito: tarjetas de crédito, transferencias
entre cuentas propias, y conciliaciones que no son estrictamente 1:1.

### User Story 1 - Controlar una tarjeta de crédito sin duplicar el gasto (Priority: P1)

Un miembro de la familia paga con tarjeta de crédito. Quiere ver el gasto reflejado en el momento
de la compra (con su categoría y detalle, como cualquier otro ticket) y, cuando llega la
liquidación mensual del banco, quiere que el sistema reconozca que ese cargo es el pago de la
deuda ya contabilizada — no un gasto nuevo — para no ver su gasto mensual duplicado ni su ahorro
distorsionado.

**Why this priority**: Es el caso de duplicación más habitual y más dañino que queda sin resolver
tras `specs/038` — hoy cualquier familia que use tarjeta de crédito, si importa tanto los tickets
como el extracto bancario, ve su gasto multiplicado.

**Independent Test**: Con varias compras registradas por tarjeta de crédito y su liquidación
mensual importada desde el extracto de la cuenta bancaria vinculada, el usuario relaciona la
liquidación con las compras — el informe de gasto del mes muestra el importe de las compras una
sola vez, y el cargo de la liquidación en la cuenta bancaria no aparece como gasto adicional.

**Acceptance Scenarios**:

1. **Given** varias compras con tarjeta de crédito registradas como tickets, **When** se
   confirma cada una, **Then** el saldo pendiente de la tarjeta aumenta con cada compra y el
   gasto queda fechado en la fecha real de la compra.
2. **Given** una liquidación mensual importada en la cuenta bancaria vinculada a la tarjeta,
   **When** el usuario la relaciona con el conjunto de compras del periodo, **Then** el saldo
   pendiente de la tarjeta se reduce en el importe liquidado y el cargo bancario no genera un
   gasto adicional en los informes.
3. **Given** una liquidación que no cubre todo el saldo pendiente (liquidación parcial), **When**
   se relaciona con las compras del periodo, **Then** el sistema reduce el saldo pendiente en el
   importe liquidado y dej a visible qué parte del saldo sigue pendiente de una liquidación futura.
4. **Given** una devolución de una compra ya cargada en la tarjeta, **When** se registra, **Then**
   reduce el saldo pendiente y el gasto relacionado sin perder la operación de compra original.

---

### User Story 2 - Transferencias entre cuentas propias no cuentan como gasto ni ingreso (Priority: P1)

Un miembro mueve dinero entre dos cuentas que controla la familia (por ejemplo, de su cuenta
personal a la cuenta familiar, o entre dos cuentas bancarias propias). Quiere que ese movimiento
no se contabilice como un gasto en la cuenta de origen ni como un ingreso en la de destino, porque
no es dinero que entre o salga de la familia, solo cambia de sitio.

**Why this priority**: Sin esto, cualquier familia que mueva dinero entre sus propias cuentas ve
sus totales de ingresos y gastos inflados artificialmente, lo que rompe la fiabilidad de todos
los informes económicos — el mismo problema central de duplicación que motiva esta spec, aplicado
a transferencias en vez de a compras.

**Independent Test**: Con dos cuentas propias de la familia y un movimiento bancario en cada una
que representa la misma transferencia (uno de salida, uno de entrada), el usuario los marca como
transferencia interna relacionada — ningún informe de ingresos e gastos los incluye, pero ambos
movimientos siguen siendo consultables en el detalle de sus cuentas.

**Acceptance Scenarios**:

1. **Given** un movimiento de salida en una cuenta propia y un movimiento de entrada de importe
   compatible en otra cuenta propia, **When** el usuario los marca como la misma transferencia
   interna, **Then** ninguno de los dos aparece en los totales de ingresos ni de gastos, pero
   ambos permanecen consultables en el histórico de su cuenta.
2. **Given** una liquidación de tarjeta de crédito ya relacionada con sus compras (Historia 1),
   **When** se consulta el informe de gasto, **Then** el cargo de la liquidación en la cuenta
   bancaria se trata igual que una transferencia interna — no genera un segundo gasto.

---

### User Story 3 - Conciliar cuando la relación no es uno a uno (Priority: P2)

Un miembro revisa movimientos que no encajan en el caso simple de `specs/038`: un único cargo
bancario que en realidad paga varios tickets (compra agrupada), un ticket pagado repartiendo el
importe entre dos movimientos o medios de pago, o una pequeña diferencia por propina, comisión o
redondeo. Quiere poder relacionarlos igualmente sin que el sistema le obligue a forzar una
correspondencia exacta 1:1 que no existe en la realidad.

**Why this priority**: Menos frecuente que los casos 1:1 de las Historias 1 y `specs/038`, pero
sin esto esos movimientos quedan permanentemente sin conciliar o fuerzan al usuario a una
solución artificial (dividir tickets, ignorar diferencias) que rompe la trazabilidad.

**Independent Test**: Con un movimiento bancario cuyo importe coincide con la suma de dos tickets
ya existentes, el usuario los relaciona los tres juntos — el movimiento queda conciliado, ambos
tickets muestran el mismo movimiento vinculado, y la suma de sus importes coincide con el importe
del movimiento (o la diferencia, si la hay, queda visible y explicada).

**Acceptance Scenarios**:

1. **Given** un movimiento bancario y dos o más tickets cuya suma de importes coincide con el
   movimiento, **When** el usuario los relaciona todos, **Then** el movimiento queda conciliado
   contra el conjunto, cada ticket muestra el vínculo, y el informe de gasto sigue contando cada
   ticket una sola vez.
2. **Given** un ticket pagado repartiendo su importe entre dos movimientos bancarios, **When** el
   usuario los relaciona, **Then** el ticket queda conciliado contra ambos, con el importe
   aplicado de cada uno visible.
3. **Given** una conciliación donde la suma de los importes relacionados difiere ligeramente del
   importe total (propina, comisión, redondeo), **When** el usuario la confirma, **Then** el
   sistema la acepta pero muestra la diferencia de forma explícita, sin ajustar en silencio el
   importe original del ticket.

---

### User Story 4 - Entender por qué el sistema propone una coincidencia (Priority: P3)

Al revisar una sugerencia automática de conciliación (heredada de `specs/038` y ampliada aquí a
tarjetas de crédito y conciliaciones N:M), un miembro quiere saber por qué el sistema la propone
— qué datos coincidieron (importe, fecha, comercio, cuenta) — para poder confiar en aceptarla sin
tener que verificar manualmente cada dato uno por uno.

**Why this priority**: Mejora la confianza y velocidad de revisión sobre lo que ya funciona con
las Historias 1-3 y con `specs/038` — no es indispensable para el valor central, pero reduce el
riesgo de aceptar una sugerencia equivocada a ciegas.

**Independent Test**: Al abrir una sugerencia automática de conciliación, el usuario ve, sin
tener que consultar otra pantalla, qué criterios coincidieron (por ejemplo "mismo importe, fecha
a 1 día de diferencia, mismo comercio") y puede decidir aceptarla o descartarla con esa
información visible.

**Acceptance Scenarios**:

1. **Given** una sugerencia automática de conciliación, **When** el usuario la revisa, **Then**
   ve los criterios concretos que motivaron la propuesta, no solo el resultado.
2. **Given** una vista de calidad y pendientes, **When** el usuario la consulta, **Then**
   distingue claramente los movimientos sin conciliar, las conciliaciones parciales, los posibles
   duplicados, y las liquidaciones de tarjeta con diferencias — cada categoría por separado.

---

### Edge Cases

- Ticket sin ningún movimiento bancario relacionado (pagado en efectivo, o el extracto aún no ha
  llegado) — debe seguir siendo un gasto válido y visible en los informes, sin bloquear ni marcar
  como error la ausencia de conciliación.
- Movimiento bancario sin ticket asociado (gasto no capturado, o compra pequeña sin ticket
  registrado) — debe seguir siendo consultable y quedar visible en la vista de pendientes sin
  forzar al usuario a crear un ticket para poder continuar.
- Compra anulada por el establecimiento antes de que el movimiento se confirme en el banco — el
  ticket y el movimiento provisional correspondiente deben poder anularse o excluirse sin dejar
  un gasto fantasma en los informes.
- Movimiento de tarjeta de crédito contabilizado por el banco en un periodo distinto al de la
  compra (p. ej. compra el día 30, contabilizada el día 2 del mes siguiente) — la fecha económica
  del gasto (fecha de compra) y la fecha de liquidación son conceptos distintos y ambas deben
  quedar visibles.
- Reimportación del mismo extracto bancario o de tarjeta con descripciones o estados actualizados
  respecto a la importación anterior — no debe generar movimientos duplicados; los cambios
  respecto a la versión anterior deben quedar explicados.
- Una cuenta de tarjeta de crédito sin ninguna liquidación importada todavía — el saldo pendiente
  debe seguir siendo consultable como la suma de las compras registradas, marcado como
  "pendiente de liquidar" en vez de como un error.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El sistema DEBE permitir registrar una cuenta como cuenta de tarjeta de crédito,
  distinta de una cuenta corriente o de débito, que acumula un saldo pendiente en vez de un saldo
  disponible inmediato.
- **FR-002**: Cada compra registrada con tarjeta de crédito DEBE aumentar el saldo pendiente de
  esa cuenta y quedar fechada en la fecha económica real de la compra, no en la fecha de la
  liquidación.
- **FR-003**: El sistema DEBE permitir relacionar una liquidación de tarjeta de crédito
  (movimiento bancario que paga total o parcialmente el saldo pendiente) con el conjunto de
  compras que cubre, reduciendo el saldo pendiente en el importe liquidado. Esta relación DEBE
  soportar dos modos según lo que la familia tenga disponible (Clarifications): contra registros
  individuales de tarjeta importados (cuando exista extracto detallado, compra a compra) o
  directamente contra el conjunto de tickets del periodo (cuando solo exista el cargo agregado de
  la liquidación en la cuenta bancaria) — ambos coexisten, no es una elección única por familia.
- **FR-004**: Una liquidación de tarjeta de crédito relacionada con sus compras NO DEBE generar
  un gasto adicional en los informes — se trata como el movimiento de pago de una deuda ya
  contabilizada.
- **FR-005**: El sistema DEBE permitir una liquidación parcial (que no cubre todo el saldo
  pendiente), dejando visible qué importe sigue pendiente de liquidar.
- **FR-006**: Una devolución sobre una compra con tarjeta de crédito DEBE reducir el saldo
  pendiente y el gasto relacionado, conservando la compra original.
- **FR-007**: El sistema DEBE permitir marcar dos movimientos (uno de salida y uno de entrada) en
  cuentas propias de la familia como la misma transferencia interna.
- **FR-008**: Una transferencia interna confirmada NO DEBE contabilizarse como ingreso ni como
  gasto en ningún informe económico, pero SÍ DEBE seguir siendo consultable en el histórico de
  cada cuenta implicada.
- **FR-009**: El sistema DEBE permitir conciliar un único movimiento bancario contra varios
  tickets (uno a muchos) cuando su suma de importes sea compatible.
- **FR-010**: El sistema DEBE permitir conciliar un único ticket contra varios movimientos
  bancarios (muchos a uno) cuando el pago se repartió entre varios cargos o medios de pago.
- **FR-011**: En cualquier conciliación con varios elementos relacionados, el sistema DEBE
  conservar el importe aplicado de cada elemento a la relación, no solo el vínculo.
- **FR-012**: Cuando la suma de los importes relacionados en una conciliación difiera del importe
  total (propina, comisión, redondeo), el sistema DEBE aceptar la conciliación pero mostrar esa
  diferencia de forma explícita, sin ajustar en silencio el importe original de ningún elemento.
- **FR-013**: El sistema DEBE distinguir, para cada movimiento y ticket, los siguientes estados de
  conciliación como mínimo: sin conciliar, coincidencia propuesta, parcialmente conciliado,
  conciliado, y excluido/ignorado justificadamente.
- **FR-014**: El sistema DEBE distinguir el estado de conciliación del estado de posible
  duplicado — un movimiento puede estar simultáneamente "sin conciliar" y "marcado como posible
  duplicado", y ambos estados deben poder consultarse y resolverse por separado.
- **FR-015**: Toda sugerencia automática de conciliación (simple, de tarjeta de crédito, o N:M)
  DEBE mostrar al usuario los criterios concretos que la motivaron (por ejemplo qué de importe,
  fecha, comercio o cuenta coincidió), no solo el resultado propuesto.
- **FR-016**: El sistema DEBE ofrecer una vista que agrupe, por separado, los movimientos sin
  conciliar, las conciliaciones parciales, los posibles duplicados, y las liquidaciones de
  tarjeta con diferencias pendientes de revisar.
- **FR-017**: El sistema DEBE permitir distinguir, para cada movimiento financiero importado,
  entre gasto, ingreso, devolución y transferencia interna.
- **FR-018**: Cuando el origen del movimiento lo permita, el sistema DEBE representar su estado
  como pendiente/provisional, confirmado, anulado, o sustituido por una versión definitiva.
- **FR-019**: Un movimiento provisional y su posterior movimiento confirmado que representen la
  misma operación NO DEBEN contabilizarse como dos hechos económicos distintos — el sistema DEBE
  relacionarlos conservando la trazabilidad de ambos. Si el movimiento confirmado difiere en
  importe del provisional y ese hecho económico ya estaba conciliado, el sistema NO DEBE ajustar
  automáticamente el importe conciliado (Clarifications) — DEBE marcar la conciliación como
  discrepancia pendiente de revisión manual (mismo tratamiento que FR-012).
- **FR-020**: Ningún registro importado (movimiento o liquidación) DEBE eliminarse por el simple
  hecho de quedar conciliado o relacionado con otro — la conciliación es una relación, no una
  sustitución de datos.

### Key Entities

- **Cuenta de tarjeta de crédito**: extiende el concepto de cuenta bancaria ya existente
  (`specs/024`) con un saldo pendiente acumulado por las compras y reducido por las
  liquidaciones, en vez de un saldo disponible inmediato.
- **Liquidación**: movimiento (o agrupación de movimientos) que cancela total o parcialmente el
  saldo pendiente de una cuenta de tarjeta de crédito; se relaciona con el conjunto de compras
  que cubre.
- **Transferencia interna**: movimiento entre dos cuentas controladas por la familia o sus
  miembros; no es un ingreso ni un gasto familiar, pero conserva su propia trazabilidad en cada
  cuenta.
- **Conciliación (generalizada)**: extiende el modelo 1:1 de `specs/038-bank-reconciliation` a
  relaciones uno a muchos, muchos a uno y parciales entre movimientos financieros y hechos
  económicos (tickets, ocurrencias de gasto periódico), conservando el importe aplicado de cada
  elemento y, cuando la conciliación fue propuesta automáticamente, los criterios que la
  motivaron.
- **Movimiento financiero**: extiende el registro de movimiento bancario/tarjeta ya existente con
  un tipo económico (gasto/ingreso/devolución/transferencia) y un estado de ciclo de vida
  (pendiente/confirmado/anulado/sustituido).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: En una familia con tarjeta de crédito, el gasto mensual mostrado en los informes
  coincide con el total real de sus compras, sin que la liquidación bancaria lo duplique — en el
  100% de las liquidaciones relacionadas.
- **SC-002**: Una transferencia entre dos cuentas propias de la familia queda excluida de los
  totales de ingresos y gastos en el 100% de los casos marcados como tales, sin perder su
  consulta individual en el histórico de cuenta.
- **SC-003**: Un usuario puede conciliar un movimiento agrupado contra sus tickets componentes (o
  un ticket dividido entre varios movimientos) sin tener que editar manualmente ningún importe
  original.
- **SC-004**: Un usuario puede identificar, desde una única vista, todos los movimientos y
  liquidaciones pendientes de revisión (sin conciliar, parciales, posibles duplicados, con
  diferencias) sin tener que recorrer manualmente el histórico completo.
- **SC-005**: Reimportar el mismo extracto bancario o de tarjeta no incrementa el número de
  movimientos ni el gasto total reportado.

## Assumptions

- Esta spec extiende el modelo de datos y las rutas de `specs/038-bank-reconciliation`
  (conciliación 1:1 simple) en vez de sustituirlo — toda conciliación 1:1 ya existente sigue
  siendo válida como caso particular del modelo generalizado.
- El detalle de "instrumento de pago" (qué tarjeta física o virtual se usó) se modela como
  atributo de la cuenta de tarjeta de crédito, no como una entidad separada, salvo que
  `specs/038`/`specs/024` ya distingan varias tarjetas sobre la misma cuenta — en ese caso se
  reutiliza esa distinción existente en vez de crear una nueva.
- No se incluye en esta spec la gestión completa de presupuestos ni de propiedad compartida de
  cuentas entre miembros con permisos diferenciados — quedan para specs posteriores (`Docs/
  EspecificacionesFuncionalesReconstruidas.md` u otras futuras) si se confirma que no existen ya.
- Los criterios de explicabilidad (FR-015) se limitan a mostrar qué datos coincidieron, no a
  justificar con lenguaje generado por IA — esta spec es de cálculo determinista, coherente con
  el principio de que los informes financieros oficiales no dependen de IA.
- Ninguna conciliación (1:1, N:M, o de tarjeta de crédito) se acepta automáticamente sin
  confirmación explícita del usuario, sin excepción por nivel de confianza (Clarifications) —
  misma regla que `specs/038`, extendida aquí sin relajarla.
