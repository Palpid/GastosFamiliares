# Feature Specification: Evolución de precios e IPC personal

**Feature Branch**: `042-personal-price-index`

**Created**: 2026-08-31

**Status**: Draft

## Clarifications

### Session 2026-08-31

- Q: ¿El IPC personal se calcula como media simple de variación de precio unitario, o como un
  índice ponderado tipo Laspeyres (cesta fija del periodo base, valorada a precios actuales)? →
  A: Índice ponderado tipo Laspeyres — pondera cada artículo por cuánto pesa realmente en el
  gasto de la cesta del periodo base.
- Q: ¿El periodo base es fijo, o el índice se recalcula siempre respecto al periodo
  inmediatamente anterior (encadenado, sin base fija)? → A: Base fija — permite responder "cuánto
  ha subido desde que empecé a usar la app".
- Q: Cuando un artículo desaparece y otro de la misma familia empieza a comprarse en su lugar,
  ¿se tratan como sustitución dentro del mismo índice, o como artículos independientes sin
  continuidad? → A: Tratar como sustitución — el catálogo ya tiene códigos de artículo genérico
  por familia/categoría (existente, `specs/006`), así que identificar sustituciones dentro de la
  misma familia es viable sin inventar un mecanismo nuevo de correspondencia.

**Input**: User description: "042" — continuación de la secuencia acordada de specs derivadas de
la entrada maestra de evolución de Gastos Familiares (Capacidad E, sección 11: "Evolución de
precios e IPC personal"), "Fase 3 — Precios e IPC personal". Contenido completo de esa capacidad:
separación conceptual entre evolución del gasto (afectada por cantidad, hábitos, calidad,
sustitución y precio) y evolución de precios (cambio del precio de productos/servicios
comparables), y un IPC personal/familiar como índice ponderado de la cesta realmente consumida.
Normalización necesaria para comparar precios: artículo genérico, variante/presentación,
cantidad, unidad normalizada, contenido del envase, precio unitario normalizado,
establecimiento, contexto, moneda/impuestos, fecha — con ejemplos: refrescos por litro y por
envase, carne por kilogramo, productos unitarios por unidad, servicios (yoga, aeróbic) por
clase/hora/sesión/mensualidad. Informes: evolución del precio unitario por artículo; precio
mínimo/medio/máximo/último pagado; comparación entre establecimientos y contextos; variación por
familia de productos; productos que más contribuyen al incremento del índice; índice total y por
categorías; selección de un periodo base; identificación de productos sin comparación válida. La
metodología del índice debe ser reproducible y explicable, documentando cómo trata productos
nuevos, desaparecidos, cambios de presentación, sustituciones y periodos sin compra.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Ver la evolución real del precio de un artículo (Priority: P1)

Un miembro de la familia quiere saber si un producto concreto que compra habitualmente se ha
encarecido de verdad, comparando su precio por unidad normalizada (por litro, por kilogramo, por
unidad, por sesión...) a lo largo del tiempo — no solo cuánto ha gastado en él en total.

**Why this priority**: Es el problema concreto que motiva esta capacidad — sin poder ver el
precio unitario normalizado, cualquier comparación de precio es engañosa (comprar el doble no es
lo mismo que pagar el doble por lo mismo).

**Independent Test**: Con varias compras del mismo artículo genérico en fechas distintas y
cantidades distintas, el usuario consulta su evolución de precio — ve el precio por unidad
normalizada de cada compra (no el importe total de la línea), y puede identificar si subió,
bajó o se mantuvo.

**Acceptance Scenarios**:

1. **Given** varias compras de un mismo artículo genérico con distinta cantidad cada vez,
   **When** el usuario consulta su evolución de precio, **Then** ve el precio por unidad
   normalizada (p. ej. €/litro, €/kg, €/unidad) de cada compra, no el importe total pagado.
2. **Given** esa evolución, **When** el usuario la revisa, **Then** ve también el precio mínimo,
   medio, máximo, y el último precio pagado por esa unidad normalizada.
3. **Given** un artículo cuya unidad no puede normalizarse con los datos disponibles (p. ej. sin
   cantidad ni presentación registrada), **When** el usuario consulta su evolución, **Then** el
   sistema lo señala explícitamente como "sin comparación válida" en vez de mostrar un precio
   unitario incorrecto o inventado.

---

### User Story 2 - Distinguir "he gastado más" de "ha subido el precio" (Priority: P1)

Un miembro compara dos periodos y ve que ha gastado más en una categoría — quiere saber si es
porque compró más cantidad, cambió de hábitos, o porque los precios subieron de verdad, en vez de
asumir automáticamente que "todo está más caro".

**Why this priority**: Es la aplicación práctica directa de la Historia 1 al nivel de categoría o
del conjunto de la cesta — sin esta distinción, la Historia 1 (precio de un artículo suelto) no
se traduce en una respuesta útil a nivel de gasto familiar completo.

**Independent Test**: Con una familia que compra el doble de unidades de un artículo al mismo
precio unitario entre dos periodos, el usuario consulta la comparación — ve que el gasto total
aumentó, pero que el precio unitario del artículo no cambió, explícitamente etiquetado como
aumento por cantidad, no por precio.

**Acceptance Scenarios**:

1. **Given** una familia que compra el doble de unidades de un artículo al mismo precio unitario,
   **When** consulta la comparación entre dos periodos, **Then** el gasto total sube pero el
   sistema NO presenta ese incremento como una subida del precio del artículo.
2. **Given** un artículo cuyo precio unitario sí ha subido entre dos periodos, **When** se
   consulta la comparación, **Then** el sistema lo distingue explícitamente como variación de
   precio, no de cantidad.
3. **Given** una categoría completa en dos periodos, **When** se consulta su evolución, **Then**
   el informe distingue qué parte del cambio de gasto se explica por precio y qué parte por
   cantidad/hábitos, para esa categoría.

---

### User Story 3 - Consultar el IPC personal de la familia (Priority: P2)

Un miembro quiere ver un único índice que resuma cuánto han subido de media los precios de lo que
su familia realmente compra — su propia inflación personal, no la media nacional — con un
periodo base que pueda entender y comparar.

**Why this priority**: Agrega el valor de las Historias 1 y 2 en una única cifra fácil de seguir
en el tiempo — valiosa pero construida sobre lo que ya aportan las dos primeras historias.

**Independent Test**: Con histórico de precios normalizados de varios artículos ya disponible
(Historia 1), el usuario consulta el índice de un periodo — ve un número agregado, con el
periodo base claramente indicado, y puede ver qué productos contribuyen más al incremento.

**Acceptance Scenarios**:

1. **Given** histórico de precios normalizados de varios artículos, **When** el usuario consulta
   el índice de un periodo, **Then** ve un valor agregado con el periodo base indicado
   explícitamente.
2. **Given** el índice de un periodo, **When** el usuario quiere entender qué lo compone,
   **Then** puede ver qué productos concretos contribuyen más al incremento (o descenso).
3. **Given** el índice calculado, **When** el usuario consulta cómo se calculó, **Then** el
   sistema documenta de forma accesible su metodología, periodo base, y qué exclusiones aplicó
   (Assumptions/Clarifications).

---

### User Story 4 - Comparar precios entre establecimientos y contextos (Priority: P3)

Un miembro quiere saber si un artículo concreto sale más barato en un establecimiento que en
otro, o si el mismo tipo de producto cuesta distinto según el contexto de consumo (comprado para
casa frente a consumido fuera) — para decidir dónde comprar.

**Why this priority**: Mejora la utilidad de la normalización ya construida en la Historia 1 —
valioso pero no bloqueante para el valor central de entender la evolución de precios en el
tiempo.

**Independent Test**: Con el mismo artículo genérico comprado en dos establecimientos distintos,
el usuario consulta la comparación — ve el precio unitario normalizado de cada uno, uno al lado
del otro.

**Acceptance Scenarios**:

1. **Given** el mismo artículo genérico comprado en dos establecimientos, **When** el usuario
   consulta la comparación, **Then** ve el precio unitario normalizado de cada establecimiento.
2. **Given** un mismo tipo de artículo con distintos contextos de consumo ya distinguibles en el
   sistema, **When** el usuario consulta la comparación por contexto, **Then** ve el precio
   unitario normalizado de cada contexto por separado.

---

### Edge Cases

- Un producto nuevo que aparece por primera vez en un periodo — no tiene precio anterior con el
  que compararse; el sistema debe indicarlo como "sin histórico" en vez de mostrar una variación
  inventada o ausente sin explicación.
- Un producto que deja de comprarse — su ausencia en un periodo no debe presentarse como una
  bajada de precio a cero; simplemente no participa en el cálculo de ese periodo.
- Un cambio de presentación del mismo artículo (p. ej. de botella de 1,5L a botella de 2L) — el
  precio unitario normalizado (€/litro) debe seguir siendo comparable si la unidad de medida es
  la misma, aunque cambie el tamaño del envase.
- Un periodo sin ninguna compra de un artículo que sí tiene histórico en otros periodos — el
  índice de ese periodo no debe tratarlo como una caída de gasto a cero atribuible al precio.
- Dos variantes del mismo artículo genérico con unidades de medida distintas (p. ej. un producto
  vendido a veces por peso y a veces por unidad) — deben tratarse como comparaciones separadas,
  no mezclarse en un único precio unitario incoherente.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El sistema DEBE distinguir conceptualmente evolución del gasto (importe total
  pagado), evolución de precios (precio unitario normalizado de un artículo comparable), e IPC
  personal (índice agregado y ponderado de la cesta realmente consumida por la familia).
- **FR-002**: El sistema DEBE calcular un precio unitario normalizado para cada línea de compra
  cuando la cantidad y la unidad de medida estén disponibles — por litro/kilogramo/unidad, o por
  la unidad comparable propia del tipo de servicio (clase, hora, sesión, mensualidad).
- **FR-003**: Cuando una línea no tenga datos suficientes para normalizar su unidad, el sistema
  DEBE señalarla explícitamente como "sin comparación válida", nunca mostrar un precio unitario
  inventado o aproximado sin advertencia.
- **FR-004**: El sistema DEBE mostrar, para un artículo genérico, la evolución de su precio
  unitario normalizado a lo largo del tiempo, junto con el precio mínimo, medio, máximo, y el
  último precio pagado.
- **FR-005**: El sistema DEBE distinguir, al comparar dos periodos, qué parte de la variación del
  gasto se explica por cambio de cantidad/hábitos y qué parte por cambio real de precio unitario.
- **FR-006**: Comprar más unidades de un artículo al mismo precio unitario NO DEBE presentarse
  como una subida de precio de ese artículo.
- **FR-007**: El sistema DEBE calcular un índice agregado (IPC personal/familiar) tipo Laspeyres
  (Clarifications) — la cesta y las cantidades del periodo base se fijan, y cada periodo
  posterior se valora aplicando los precios unitarios normalizados vigentes en ese periodo a esa
  misma cesta fija, ponderando así cada artículo por su peso real en el gasto del periodo base.
- **FR-007a**: El periodo base DEBE ser fijo (Clarifications) — no se recalcula ni se desplaza
  automáticamente con el tiempo; el sistema DEBE indicar explícitamente cuál es el periodo base
  vigente en cualquier consulta del índice.
- **FR-008**: El sistema DEBE permitir consultar qué artículos concretos contribuyen más al
  incremento (o descenso) del índice en un periodo.
- **FR-009**: La metodología del índice (fórmula Laspeyres, periodo base fijo, tratamiento de
  exclusiones y sustituciones) DEBE quedar documentada de forma accesible al usuario, no ser una
  caja negra.
- **FR-010**: El sistema DEBE permitir comparar el precio unitario normalizado de un mismo
  artículo genérico entre distintos establecimientos.
- **FR-011**: Cuando el sistema ya distinga contexto de consumo para un artículo, DEBE permitir
  comparar su precio unitario normalizado entre esos contextos.
- **FR-012**: Un producto sin histórico previo (primera aparición) NO DEBE generar una variación
  de precio calculada — se señala como "sin histórico" en el periodo en que aparece.
- **FR-013**: La ausencia de compra de un artículo en un periodo NO DEBE tratarse como una caída
  de precio o de gasto atribuible a ese artículo en ese periodo — simplemente no participa en el
  cálculo de ese periodo.
- **FR-014**: Cuando un artículo de la cesta base deja de comprarse y otro artículo genérico de
  la misma familia/categoría (catálogo existente, `specs/006`) empieza a comprarse en su lugar,
  el sistema DEBE tratarlo como una sustitución dentro del mismo índice (Clarifications) —
  continuando el seguimiento de esa posición de la cesta con el artículo sustituto, en vez de
  presentarlo como una caída a cero seguida de un artículo nuevo sin relación.
- **FR-015**: Una sustitución (FR-014) DEBE quedar señalada explícitamente en el detalle del
  índice — el usuario debe poder ver qué artículo sustituyó a cuál y desde qué periodo, no una
  continuidad silenciosa indistinguible de una compra ininterrumpida del mismo artículo.

### Key Entities

- **Precio unitario normalizado**: importe pagado por línea de compra dividido por su cantidad en
  la unidad de medida normalizada correspondiente a ese tipo de artículo (litro, kilogramo,
  unidad, u otra unidad propia de un servicio) — la magnitud comparable entre compras distintas,
  no el importe total de la línea.
- **Índice de precios personal (IPC)**: valor agregado tipo Laspeyres (Clarifications) que resume
  la variación de los precios unitarios normalizados de la cesta fija de artículos consumidos por
  la familia en un periodo base explícito, valorada a los precios de cada periodo posterior.
- **Sustitución de artículo**: relación entre una posición de la cesta base y el artículo genérico
  de la misma familia/categoría que la sustituyó cuando el original dejó de comprarse — mantiene
  la continuidad del índice para esa posición sin mezclar artículos no relacionados.
- **Comparación de gasto vs precio**: descomposición de la variación del gasto de un periodo a
  otro en la parte explicada por cantidad/hábitos y la parte explicada por variación real de
  precio unitario.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Un usuario puede ver la evolución del precio unitario normalizado de cualquier
  artículo con datos suficientes, sin tener que calcular manualmente precio por cantidad.
- **SC-002**: Cuando una familia compra más cantidad de un artículo al mismo precio unitario, el
  sistema nunca lo presenta como inflación de ese artículo — verificable en el 100% de los casos
  de prueba.
- **SC-003**: Un usuario puede consultar el IPC personal de un periodo y entender, sin ayuda
  externa, qué productos más contribuyeron a su variación.
- **SC-004**: Todo artículo sin datos suficientes para normalizar su precio queda señalado como
  tal, nunca oculto ni mostrado con un precio unitario inventado.
- **SC-005**: Un usuario puede comparar el precio unitario normalizado del mismo artículo entre
  dos establecimientos sin tener que hacer el cálculo a mano.

## Assumptions

- Esta spec depende de que exista un artículo genérico ya normalizado por categoría/familia de
  producto (catálogo ya existente en el sistema, `specs/006`/histórico) — no introduce un
  catálogo nuevo, reutiliza el ya existente.
- La comparación de precios entre establecimientos de la Historia 4 (FR-010) sustituye, con
  normalización real por unidad, a la comparación más simple ya prevista en
  `specs/041-common-report-filters` (FR-013 de esa spec) — esta spec es la que aporta la
  normalización de verdad; `specs/041` puede haberse construido antes con una comparación más
  básica (precio de línea sin normalizar), que esta spec mejora sin romper.
- El "contexto de consumo" (Historia 4, FR-011) sigue sin capturarse en el sistema (mismo
  Assumption ya registrado en `specs/041`) — esta spec solo lo compara SI esa captura llega a
  implementarse en el futuro; mientras tanto, la comparación por contexto de esta spec no tiene
  ningún dato con el que operar y queda inactiva sin error.
- La unidad canónica de conversión para cada tipo de producto o servicio (p. ej. litros para
  líquidos, kilogramos para productos por peso) es una decisión de catálogo que puede requerir
  revisión caso por caso — esta spec asume que existe una unidad canónica por artículo genérico,
  sin definir aquí el proceso completo de gobernanza de ese catálogo (posible spec aparte si
  resulta insuficiente en el uso real).
