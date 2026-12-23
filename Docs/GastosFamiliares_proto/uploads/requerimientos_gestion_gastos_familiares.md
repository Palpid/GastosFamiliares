# Documento de requerimientos — Aplicación de gestión de gastos familiares

## 1. Introducción

Este documento recoge los requerimientos funcionales y no funcionales de una aplicación web local para la gestión avanzada de gastos familiares. El objetivo principal del producto es registrar, clasificar, analizar y repartir gastos domésticos a partir del detalle real de los tickets, no únicamente desde movimientos bancarios agregados.

La propuesta diferencial del sistema es el uso de modelos de visión/IA para interpretar fotografías de tickets, extraer sus líneas de detalle, normalizar productos, clasificar gastos y permitir análisis posteriores sobre consumo, categorías, proveedores, aportaciones y esfuerzo económico relativo entre miembros de la familia.

El sistema estará orientado inicialmente a uso doméstico/local, instalado en un entorno privado, aunque se contempla una posible evolución futura hacia acceso remoto o integraciones externas.

---

## 2. Objetivos del producto

### 2.1 Objetivo principal

Construir una aplicación web que permita a una familia registrar y analizar sus gastos reales a partir del detalle de los tickets, incluyendo productos, cantidades, importes, tipos de IVA, locales, proveedores, miembros participantes, aportaciones y repartos.

### 2.2 Objetivos específicos

- Capturar tickets de forma sencilla mediante Telegram.
- Procesar imágenes de tickets con IA de visión, evitando depender exclusivamente de OCR tradicional.
- Extraer datos de cabecera del ticket, líneas de producto, impuestos e importes.
- Guardar la imagen original del ticket para futuras revisiones.
- Validar rápidamente desde Telegram si el ticket ha sido correctamente interpretado.
- Permitir revisión y corrección posterior desde backoffice web.
- Normalizar productos leídos a artículos genéricos estándar.
- Clasificar locales, proveedores y tickets por tipología de gasto.
- Agrupar diferentes locales o direcciones bajo un mismo proveedor comercial.
- Registrar quién ha realizado el gasto y quién lo ha pagado.
- Permitir reparto del gasto y de la aportación entre varios miembros.
- Gestionar gastos manuales y periódicos.
- Generar análisis sobre gasto, consumo, aportaciones, esfuerzo relativo y evolución temporal.
- Detectar gastos hormiga y patrones de consumo.
- Sentar las bases para futuras integraciones con extractos bancarios, impuestos y comparadores de precios.

---

## 3. Alcance del sistema

### 3.1 Incluido en el alcance inicial

El sistema deberá incluir:

- Aplicación web local con frontend en React.
- Backend en ASP.NET Core / C#.
- Publicación del frontend React como static files desde el backend ASP.NET Core.
- Servicio o aplicación de consola en C# para escucha y procesamiento de mensajes de Telegram.
- Configuración posterior como servicio de Windows mediante NSSM u otra herramienta equivalente.
- Captura de tickets mediante uno o varios bots/canales de Telegram.
- Procesamiento asíncrono de imágenes de tickets.
- Validación rápida del resultado desde Telegram mediante botones.
- Backoffice web para revisión, edición, reparto, análisis y mantenimiento de datos.
- Registro manual de gastos desde Telegram y desde la aplicación web.
- Gestión de miembros familiares.
- Gestión de tickets, locales, proveedores, productos, artículos genéricos, categorías, IVAs, importes, pagos y repartos.
- Pantallas de análisis, grids filtrables y gráficos básicos.
- Instalador sencillo tipo “siguiente, siguiente”.

### 3.2 Fuera del alcance inicial

No forman parte del MVP inicial, aunque se contemplan como evolución:

- Publicación pública en internet.
- Acceso remoto desde fuera de la red local.
- Conciliación bancaria completa.
- Importación automática de extractos bancarios.
- Generación avanzada de impuestos.
- Integración con comparadores de supermercados como SoySuper.
- Generación automática de listas de compra optimizadas por precio.
- Sistema multi-familia o SaaS.
- Cumplimiento normativo avanzado orientado a terceros.

---

## 4. Perfiles y roles de usuario

### 4.1 Administrador del sistema

Perfil con permisos completos sobre la aplicación.

Responsabilidades:

- Gestionar miembros de la familia.
- Configurar identificadores de Telegram autorizados.
- Revisar tickets pendientes o con errores.
- Editar datos de tickets, líneas, productos, proveedores y locales.
- Crear, modificar o consolidar artículos genéricos.
- Crear, modificar o consolidar categorías estándar.
- Gestionar reglas de clasificación y normalización.
- Definir gastos periódicos.
- Configurar repartos de gasto y aportaciones.
- Consultar todos los informes y estadísticas.
- Eliminar tickets duplicados o erróneos.

### 4.2 Miembro adulto de la familia

Usuario final adulto que participa en el registro y gestión de gastos.

Capacidades esperadas:

- Enviar tickets por Telegram.
- Registrar gastos manuales.
- Validar tickets desde Telegram.
- Consultar gastos propios y familiares, según permisos.
- Participar en repartos de gastos y aportaciones.
- Editar o corregir gastos desde backoffice si tiene permisos asignados.

### 4.3 Miembro menor / niño

Usuario familiar menor de edad.

Capacidades esperadas:

- Enviar tickets por Telegram.
- Registrar gastos, si está autorizado.
- Quedar identificado como persona que registra el gasto.
- Tener permisos limitados en backoffice, si se decide habilitar acceso.

Restricciones recomendadas:

- No debería poder modificar configuraciones globales.
- No debería poder eliminar tickets.
- No debería poder alterar reglas de clasificación, proveedores o repartos globales sin supervisión.

---

## 5. Modelo conceptual de datos

### 5.1 Miembro familiar

Representa a una persona de la familia.

Datos mínimos:

- Identificador interno.
- Nombre visible.
- Tipo de miembro: adulto / niño.
- Identificador de Telegram.
- Estado: activo / inactivo.
- Permisos asignados.
- Ingresos mensuales, si se desea usar informes de esfuerzo económico.

### 5.2 Ticket

Representa un justificante de compra o consumo.

Datos mínimos:

- Identificador interno.
- Imagen original del ticket.
- Fecha y hora del ticket.
- Fecha y hora de recepción.
- Persona que registró el ticket.
- Estado de procesamiento.
- Estado de validación.
- Proveedor comercial agrupado.
- Local o establecimiento concreto.
- Dirección del local, si se puede extraer.
- Tipo de local o ticket: restaurante, bar, supermercado, ocio, compra diaria, etc.
- Número o identificador del ticket, si existe.
- Camarero u otros datos adicionales si aparecen y son detectables.
- Base imponible total.
- IVA total.
- Total del ticket.
- Método de entrada: Telegram / manual web / manual Telegram.
- Indicador de posible duplicado.

### 5.3 Línea de ticket

Representa cada producto o concepto leído dentro de un ticket.

Datos mínimos:

- Ticket asociado.
- Texto original leído.
- Producto normalizado o artículo genérico.
- Categoría asociada.
- Cantidad.
- Precio unitario, si se puede extraer.
- Importe total de línea.
- Tipo de IVA de la línea, si se puede extraer.
- Base imponible de línea, si se puede calcular.
- Nivel de confianza de la lectura, si el modelo lo proporciona.
- Marca o proveedor del producto, si se puede inferir.

### 5.4 Artículo genérico normalizado

Representa una equivalencia estándar para productos similares.

Ejemplos:

- “Coca-Cola”, “Coca”, “Fanta” → “Refresco”.
- “Agua Bezoya”, “Agua Font Vella”, “Agua mineral” → “Agua mineral embotellada”.
- “Vino botella supermercado”, “Copa de vino bar” → “Alcohol / vino”, con posible diferenciación por contexto si se requiere.

Datos mínimos:

- Identificador.
- Nombre estándar.
- Sinónimos o equivalencias conocidas.
- Categoría asociada.
- Estado: activo / inactivo.
- Fecha de creación.
- Origen: predefinido / creado por sugerencia / creado manualmente.

### 5.5 Categoría de gasto

Representa agrupaciones superiores de análisis.

Ejemplos:

- Alimentación.
- Limpieza.
- Ocio.
- Restaurantes.
- Bebidas.
- Alcohol.
- Productos para casa.
- Compra diaria.

Datos mínimos:

- Identificador.
- Nombre.
- Descripción.
- Categoría padre, si se desea jerarquía.
- Estado activo / inactivo.

### 5.6 Proveedor comercial agrupado

Representa una entidad comercial común bajo la que se agrupan distintos locales o direcciones.

Ejemplos:

- Mercadona.
- El Corte Inglés.
- Consum.
- Caprabo.

Datos mínimos:

- Identificador.
- Nombre comercial agrupado.
- Alias o variantes detectadas.
- Tipo principal de proveedor.
- Locales asociados.

### 5.7 Local o establecimiento

Representa una ubicación concreta de un proveedor.

Ejemplos:

- El Corte Inglés Valencia.
- El Corte Inglés Barcelona.
- Mercadona Calle X.

Datos mínimos:

- Identificador.
- Nombre leído en ticket.
- Dirección.
- Ciudad.
- Proveedor comercial agrupado.
- Tipo de local: supermercado, restaurante, bar, ocio, etc.
- Estado activo / inactivo.

### 5.8 Reparto de gasto

Define quién asume el consumo o gasto final.

Datos mínimos:

- Ticket o gasto asociado.
- Miembro familiar.
- Porcentaje asignado.
- Importe asignado.

Regla general:

- Al registrar un ticket, el 100% del gasto se asigna por defecto a la persona que lo ha introducido.
- El reparto se modificará posteriormente desde backoffice.
- El reparto deberá poder indicarse por porcentaje o por importe fijo.

### 5.9 Reparto de aportación / pago

Define quién ha pagado o aportado dinero para cubrir el gasto.

Datos mínimos:

- Ticket o gasto asociado.
- Miembro familiar.
- Porcentaje aportado.
- Importe aportado.

Regla general:

- Por defecto, el 100% de la aportación se asigna a la persona que registró el ticket.
- El sistema deberá permitir distribuir el pago entre varias personas.
- La lógica será equivalente al reparto de gasto, pero conceptualmente separada.

### 5.10 Gasto periódico

Representa gastos recurrentes definidos manualmente.

Datos mínimos:

- Nombre del gasto.
- Descripción.
- Importe.
- Periodicidad.
- Fecha prevista de cargo.
- Categoría.
- Persona o personas que asumen el gasto.
- Persona o personas que realizan la aportación.
- Reparto por porcentaje o importe.
- Estado activo / inactivo.

---

## 6. Requerimientos funcionales

## RF-01. Captura de tickets mediante Telegram

El sistema deberá permitir que los usuarios autorizados envíen fotografías de tickets mediante Telegram.

### Detalle funcional

- El usuario toma una foto del ticket después de realizar una compra o consumo.
- La foto se envía a un bot o canal de Telegram configurado.
- El sistema identifica al usuario a partir de su identificador de Telegram.
- Solo se aceptarán mensajes de usuarios registrados y autorizados.
- El ticket quedará registrado en el sistema en estado pendiente de procesamiento.
- La imagen original deberá almacenarse para futuras revisiones.
- El procesamiento no tiene que ser inmediato, pero deberá realizarse lo antes posible.

### Criterios de aceptación

- Un usuario autorizado puede enviar una imagen de ticket por Telegram.
- La imagen queda guardada en el sistema.
- El ticket queda asociado al usuario que lo envió.
- Un usuario no autorizado no puede registrar tickets.
- El sistema puede soportar uno o varios bots/canales de Telegram configurados.

---

## RF-02. Procesamiento asíncrono de tickets con IA

El sistema deberá procesar las imágenes de tickets mediante modelos de visión/LLM, no únicamente OCR tradicional.

### Detalle funcional

El procesamiento deberá intentar extraer:

- Datos del local o comercio.
- Dirección del local, si está disponible.
- Fecha y hora del ticket.
- Número o identificador del ticket.
- Camarero u otros datos si aparecen en el ticket.
- Líneas de producto.
- Texto original de cada línea.
- Cantidades.
- Precios unitarios.
- Importes de línea.
- Tipos de IVA por línea, si son detectables.
- Bases imponibles, si son detectables.
- Totales del ticket.
- Desglose de impuestos.

### Precisión esperada

Según pruebas previas con modelos de visión/LLM, se espera una precisión aproximada variable entre el 60% y el 90%, dependiendo de la calidad de la imagen, el formato del ticket y la complejidad del contenido.

### Criterios de aceptación

- El sistema procesa tickets de forma asíncrona.
- El resultado queda almacenado aunque requiera revisión.
- Se conserva el texto original leído.
- Se conserva la imagen original.
- El sistema marca tickets con baja confianza o errores como pendientes de revisión.

---

## RF-03. Validación rápida desde Telegram

Una vez procesado el ticket, el sistema deberá devolver al usuario un resumen de lo interpretado y permitir su validación desde Telegram.

### Detalle funcional

- El bot enviará al usuario un resumen del ticket procesado.
- El resumen deberá incluir, al menos:
  - Proveedor/local identificado.
  - Fecha del ticket.
  - Total del ticket.
  - Principales líneas o resumen de líneas.
  - Estado de clasificación.
- El usuario podrá responder mediante botones de Telegram.
- Botones mínimos:
  - “OK” / “Validar”.
  - “Con errores” / “Revisar”.
- Si el usuario pulsa OK, el ticket queda validado.
- Si el usuario indica errores, el ticket queda pendiente para revisión en backoffice.

### Criterios de aceptación

- El usuario recibe confirmación del ticket procesado en Telegram.
- Puede validar el ticket sin entrar en la web.
- Puede marcar el ticket como incorrecto o pendiente.
- El estado del ticket se actualiza en la base de datos.

---

## RF-04. Revisión y edición de tickets en backoffice

El sistema deberá permitir revisar y corregir tickets desde la aplicación web.

### Detalle funcional

La pantalla de revisión deberá mostrar:

- Imagen original del ticket en una zona visible, preferiblemente a la izquierda.
- Datos de cabecera en la parte superior.
- Líneas del ticket en formato tabla, similar a un albarán.
- Campos editables para corregir lecturas erróneas.
- Producto original leído.
- Artículo genérico normalizado.
- Categoría.
- Cantidad.
- Precio.
- IVA.
- Total de línea.
- Total general.

### Estados posibles del ticket

- Pendiente de procesamiento.
- Procesado pendiente de validación.
- Validado.
- Con errores / pendiente de revisión.
- Corregido.
- Posible duplicado.
- Eliminado o anulado.

### Criterios de aceptación

- El usuario puede ver la imagen original y los datos extraídos en la misma pantalla.
- El usuario puede editar cabecera y líneas.
- El usuario puede guardar correcciones.
- Las correcciones quedan reflejadas en los análisis posteriores.

---

## RF-05. Alta manual de tickets y gastos

El sistema deberá permitir registrar gastos manualmente.

### Canales de alta manual

- Desde Telegram.
- Desde la aplicación web.

### Detalle funcional

- El usuario podrá crear un gasto sin imagen de ticket.
- El gasto podrá tener cabecera y líneas manuales.
- Se deberá poder asignar proveedor, local, categoría, artículo genérico, fecha, importe y repartos.
- Los gastos manuales deberán participar en los informes igual que los tickets procesados.

### Criterios de aceptación

- Un usuario autorizado puede crear gastos manuales desde la web.
- Un usuario autorizado puede crear gastos manuales desde Telegram, al menos en formato simplificado.
- Los gastos manuales pueden repartirse y analizarse.

---

## RF-06. Detección de tickets duplicados

El sistema deberá intentar detectar posibles tickets duplicados.

### Detalle funcional

La detección podrá basarse en:

- Identificador del ticket leído.
- Proveedor/local.
- Fecha y hora.
- Importe total.
- Usuario que lo registró.
- Imagen similar, si se implementa en el futuro.

Si se detectan dos tickets con el mismo identificador de negocio o datos coincidentes, el sistema deberá marcarlos como posible duplicado para evaluación manual.

### Criterios de aceptación

- El sistema marca tickets potencialmente duplicados.
- El usuario puede revisar duplicados en backoffice.
- El usuario puede eliminar o anular duplicados.

---

## RF-07. Normalización de productos a artículos genéricos

El sistema deberá traducir los productos leídos en el ticket a artículos genéricos estándar.

### Detalle funcional

- Se conservará siempre el texto original leído.
- Se asignará un artículo genérico normalizado.
- El sistema deberá usar equivalencias conocidas.
- Si no encuentra una equivalencia clara, deberá proponer una nueva.
- Una vez aceptada una nueva equivalencia o artículo genérico, deberá formar parte del catálogo estándar para futuros tickets.

### Ejemplos

- “Coca-Cola”, “Coca”, “Fanta” → “Refresco”.
- “Agua Bezoya”, “Agua Font Vella”, “Agua mineral” → “Agua mineral embotellada”.
- “Botella vino”, “Copa vino”, “Vino cocina” → “Alcohol / vino”, con posible detalle contextual.

### Criterios de aceptación

- El sistema mantiene texto original y valor normalizado.
- El sistema puede aprender nuevas equivalencias confirmadas.
- Las nuevas equivalencias se usan en futuros escaneos.
- Los informes pueden agrupar por artículo genérico.

---

## RF-08. Clasificación de categorías

El sistema deberá clasificar productos, tickets, locales y proveedores en categorías estándar.

### Detalle funcional

Deberán existir categorías predefinidas.

El sistema deberá intentar ubicar cada producto o ticket en una categoría existente.

Si no encuentra una categoría adecuada, podrá sugerir una nueva categoría.

Una nueva categoría aceptada pasará a formar parte del catálogo estándar.

### Criterios de aceptación

- Existen categorías predefinidas.
- El sistema sugiere categoría automáticamente.
- El usuario puede modificar la categoría.
- El sistema puede añadir nuevas categorías confirmadas.

---

## RF-09. Gestión de proveedores comerciales y locales

El sistema deberá distinguir entre proveedor comercial agrupado y local concreto.

### Detalle funcional

- Un mismo proveedor puede tener múltiples locales.
- El sistema deberá identificar cadenas o proveedores conocidos.
- La dirección del ticket deberá ayudar a diferenciar locales.
- Ejemplos:
  - El Corte Inglés Valencia y El Corte Inglés Barcelona deberán agruparse bajo “El Corte Inglés”.
  - Diferentes Mercadona deberán agruparse bajo “Mercadona”.
- El sistema deberá permitir corregir manualmente la agrupación.

### Criterios de aceptación

- Un ticket puede asociarse a un local concreto.
- Un local concreto puede asociarse a un proveedor agrupado.
- Los informes pueden agrupar por local o por proveedor.
- El usuario puede corregir asociaciones erróneas.

---

## RF-10. Clasificación de locales y tickets

El sistema deberá clasificar el tipo de local y/o ticket.

### Ejemplos de clasificación

- Restaurante.
- Bar.
- Supermercado.
- Ocio.
- Compra diaria.
- Productos para casa.

### Detalle funcional

- Si el sistema detecta que el ticket corresponde a un restaurante, deberá marcar el ticket y el local como tal.
- Si detecta un supermercado, deberá clasificarlo como compra diaria o supermercado.
- El usuario podrá corregir la clasificación.

### Criterios de aceptación

- El sistema propone tipo de local/ticket.
- El usuario puede editarlo.
- La clasificación se reutiliza en tickets futuros del mismo local o proveedor.

---

## RF-11. Asignación inicial del gasto

El sistema deberá asignar por defecto el gasto a la persona que introduce el ticket.

### Regla funcional

- Si David escanea el ticket, el gasto queda asignado inicialmente al 100% a David.
- Si Loli escanea el ticket, queda asignado inicialmente al 100% a Loli.
- Lo mismo aplica para cualquier otro miembro registrado.

### Criterios de aceptación

- Todo ticket queda asociado al usuario que lo registró.
- El reparto de gasto inicial es 100% para ese usuario.
- El reparto puede modificarse posteriormente en backoffice.

---

## RF-12. Reparto del gasto entre miembros

El sistema deberá permitir repartir el gasto entre varios miembros familiares.

### Detalle funcional

- El reparto se gestionará desde backoffice.
- Se podrá repartir por porcentaje.
- Se podrá repartir por importe fijo.
- El sistema deberá mantener coherencia entre porcentaje e importe.
- El total repartido deberá cuadrar con el total del gasto.

### Ejemplos

Ticket de 100 €:

- Persona 1: 100% → 100 €.
- Persona 1: 50%, Persona 2: 50% → 50 € cada una.
- Persona 1: 50 €, Persona 2: 50 € → 50% cada una.

### Criterios de aceptación

- El usuario puede repartir un gasto entre varias personas.
- Puede introducir porcentajes o importes.
- El sistema calcula la equivalencia restante.
- El sistema avisa si el reparto no suma el total.

---

## RF-13. Reparto de aportaciones o pagos

El sistema deberá permitir definir quién ha pagado o aportado el dinero para un gasto.

### Detalle funcional

- Por defecto, el 100% de la aportación se asigna a quien registra el ticket.
- Se podrá modificar desde backoffice.
- Se podrá repartir entre varias personas.
- Se podrá definir por porcentaje o por importe.
- Esta información deberá estar separada conceptualmente del reparto de gasto/consumo.

### Ejemplo

Un ticket de 100 € puede tener:

- Gasto consumido: 50 € David, 50 € Loli.
- Pago realizado: 100 € David.

Esto permitiría calcular saldos entre miembros.

### Criterios de aceptación

- El sistema distingue entre quién consume/asume el gasto y quién paga/aporta.
- Ambos repartos pueden ser distintos.
- Los informes pueden comparar aportación contra gasto asignado.

---

## RF-14. Gestión de gastos periódicos

El sistema deberá permitir registrar gastos recurrentes.

### Detalle funcional

- El usuario podrá crear gastos periódicos.
- Cada gasto periódico tendrá una fecha prevista.
- Se podrá definir su periodicidad.
- Se podrá asignar categoría, proveedor y descripción.
- Se podrá definir reparto de gasto.
- Se podrá definir reparto de aportación.
- El reparto se podrá indicar por porcentaje o por importe.

### Criterios de aceptación

- El usuario puede crear un gasto periódico.
- El sistema genera o propone el gasto en la fecha correspondiente.
- El gasto periódico participa en informes.
- Los repartos quedan definidos desde la configuración del gasto periódico.

---

## RF-15. Registro de ingresos

El sistema deberá permitir registrar ingresos de miembros familiares para calcular esfuerzo relativo.

### Detalle funcional

- Se podrán registrar ingresos por miembro.
- Los ingresos podrán ser mensuales o asociados a periodos.
- Se usarán para comparar aportación y gasto proporcional.

### Criterios de aceptación

- Se puede informar el ingreso de cada miembro.
- Los informes pueden calcular porcentaje de ingreso sobre el total familiar.
- Los informes pueden comparar ese porcentaje con aportaciones y gastos.

---

## RF-16. Informes de aportación contra gasto

El sistema deberá permitir comparar cuánto aporta cada persona frente a cuánto gasto tiene asignado.

### Detalle funcional

El informe deberá mostrar:

- Total aportado por persona.
- Total de gasto asignado por persona.
- Diferencia o saldo.
- Periodo seleccionado.
- Filtros por fecha, categoría, proveedor o miembro.

### Criterios de aceptación

- Se puede consultar aportación contra gasto por periodo.
- El sistema calcula saldos entre personas.
- Se puede filtrar la información.

---

## RF-17. Informe de esfuerzo relativo según ingresos

El sistema deberá permitir analizar si las aportaciones son proporcionales a los ingresos.

### Detalle funcional

Ejemplo:

- Persona A ingresa 2.000 €.
- Persona B ingresa 1.000 €.
- Total ingresos: 3.000 €.
- Persona A representa el 66,67% de los ingresos.
- Persona B representa el 33,33% de los ingresos.

El sistema deberá comparar:

- Porcentaje de ingresos de cada persona.
- Porcentaje de aportación real.
- Porcentaje de gasto asignado.
- Desviación entre lo esperado y lo real.

### Criterios de aceptación

- El sistema calcula peso relativo de ingresos.
- El sistema compara ingresos, aportaciones y gasto.
- El sistema muestra si una persona está aportando proporcionalmente más o menos.

---

## RF-18. Comparativa temporal de gastos

El sistema deberá permitir comparar gastos entre periodos.

### Detalle funcional

- Comparar mes actual contra mes anterior.
- Comparar periodos personalizados.
- Mostrar incremento o reducción absoluta.
- Mostrar incremento o reducción porcentual.
- Analizar por producto, artículo genérico, categoría, proveedor o local.

### Análisis deseado

El sistema deberá ayudar a diferenciar si el incremento de gasto se debe a:

- Subida de precios.
- Mayor cantidad comprada.
- Mayor consumo de productos no esenciales o caprichos.
- Cambio en lugares de compra.

### Criterios de aceptación

- El usuario puede seleccionar periodos a comparar.
- El sistema muestra variación de gasto.
- El sistema puede desglosar variaciones por cantidad y precio cuando los datos lo permitan.

---

## RF-19. Top 10 de productos

El sistema deberá mostrar un ranking de productos o artículos genéricos con mayor gasto.

### Detalle funcional

- Top 10 por importe total.
- Filtro por periodo.
- Filtro por proveedor/local.
- Filtro por miembro.
- Filtro por categoría.

### Criterios de aceptación

- El usuario puede ver los 10 artículos genéricos con mayor gasto.
- El ranking se actualiza según filtros.

---

## RF-20. Top 10 de categorías

El sistema deberá mostrar un ranking de categorías con mayor gasto.

### Detalle funcional

- Top 10 por importe total.
- Filtro por periodo.
- Filtro por miembro.
- Filtro por proveedor/local.

### Criterios de aceptación

- El usuario puede ver las categorías con mayor gasto.
- El ranking se actualiza según filtros.

---

## RF-21. Grid filtrable de tickets y líneas

El sistema deberá disponer de una pantalla tipo grid para consultar tickets y líneas escaneadas.

### Filtros requeridos

- Artículo genérico.
- Rango de fechas: desde / hasta.
- Local: desde / hasta o selección de local.
- Proveedor comercial agrupado.
- Persona que registró el ticket.
- Categoría.
- Estado del ticket.
- Posibles duplicados.

### Detalle funcional

- La pantalla podrá servir tanto para consulta como para navegación hacia el detalle del ticket.
- Deberá permitir localizar compras de un artículo genérico por meses.
- Deberá permitir identificar dónde se compran determinados productos.
- Deberá permitir detectar patrones de gasto.

### Criterios de aceptación

- El usuario puede consultar tickets y líneas en formato tabla.
- El usuario puede aplicar filtros combinados.
- El usuario puede abrir un ticket desde el grid.

---

## RF-22. Gráficos y estadísticas

La aplicación web deberá incluir visualizaciones para entender el gasto.

### Visualizaciones iniciales recomendadas

- Gasto por día.
- Gasto por mes.
- Gasto por categoría.
- Gasto por proveedor.
- Gasto por artículo genérico.
- Evolución mensual de gasto.
- Comparativa entre periodos.
- Aportación vs gasto por persona.
- Esfuerzo relativo según ingresos.

### Criterios de aceptación

- El usuario puede consultar gráficos desde la web.
- Los gráficos respetan filtros de periodo y categoría cuando aplique.
- Los gráficos se basan en los datos corregidos y validados.

---

## RF-23. Control de acceso por Telegram

El sistema deberá restringir el uso de Telegram a usuarios registrados.

### Detalle funcional

- Cada miembro tendrá asociado un identificador de Telegram.
- El bot solo procesará mensajes de identificadores autorizados.
- Los mensajes de usuarios no autorizados deberán ignorarse o responderse con un mensaje de rechazo.
- Deberá existir configuración de uno o varios bots/canales.

### Criterios de aceptación

- Los usuarios no registrados no pueden crear tickets.
- Los usuarios registrados quedan correctamente identificados.
- Cada ticket queda asociado a la persona correcta.

---

## RF-24. Eliminación y anulación de tickets

El sistema deberá permitir eliminar o anular tickets.

### Detalle funcional

- Un ticket podrá marcarse como eliminado/anulado.
- La eliminación física podrá reservarse para administradores.
- Los tickets eliminados no deberán participar en informes.
- Se deberá poder usar esta función para gestionar dobles lecturas o errores.

### Criterios de aceptación

- El administrador puede eliminar o anular tickets.
- Un ticket eliminado queda excluido de cálculos.
- El sistema conserva trazabilidad mínima si se decide no borrar físicamente.

---

## 7. Requerimientos no funcionales

## RNF-01. Arquitectura local

La aplicación se instalará inicialmente en un entorno local/privado.

### Detalle

- No se publicará inicialmente en internet.
- El acceso será desde la red local o entorno controlado.
- Se deberá dejar abierta la posibilidad técnica de exponerla en el futuro.

---

## RNF-02. Stack tecnológico

### Backend

- Lenguaje: C#.
- Framework: ASP.NET Core.
- El backend servirá también los static files generados por React.

### Frontend

- React.
- Interfaz separada conceptualmente entre frontend y backoffice.
- El backoffice será la zona principal de gestión, edición, revisión y análisis.

### Servicio de procesamiento

- Aplicación de consola en C#.
- Ejecución continua en bucle de escucha/procesamiento.
- Conversión a servicio de Windows mediante NSSM o herramienta equivalente.

---

## RNF-03. Instalación

El sistema deberá poder instalarse de forma sencilla.

### Detalle

- Instalador tipo “siguiente, siguiente”.
- Configuración mínima guiada.
- Configuración de bot(s) de Telegram.
- Configuración de usuarios autorizados.
- Configuración de rutas de almacenamiento.
- Configuración de base de datos.

---

## RNF-04. Rendimiento

No existen requisitos estrictos de tiempo real.

### Detalle

- El procesamiento de tickets puede ser asíncrono.
- La respuesta no tiene que ser inmediata.
- Las pantallas web deberán tener tiempos de respuesta razonables para uso doméstico.
- Los grids deberán permitir filtros sin degradación excesiva con varios meses de datos.

---

## RNF-05. Seguridad básica

Aunque el sistema es local, deberá tener controles mínimos.

### Detalle

- Solo usuarios autorizados podrán interactuar con Telegram.
- El backoffice deberá requerir autenticación si se expone a más de un usuario.
- Se deberán proteger los tokens de Telegram y credenciales de servicios externos.
- Se deberá evitar que mensajes no autorizados creen datos en el sistema.

---

## RNF-06. Privacidad y cumplimiento

El sistema está pensado para uso privado/familiar.

### Detalle

- No se plantea inicialmente como producto SaaS ni servicio público.
- No se requiere un cumplimiento normativo avanzado en el MVP.
- Aun así, se recomienda mantener buenas prácticas de almacenamiento y acceso a datos personales.

---

## RNF-07. Mantenibilidad

El sistema deberá diseñarse de forma modular para facilitar evolución.

### Módulos recomendados

- Captura Telegram.
- Procesamiento IA.
- Gestión de tickets.
- Normalización de productos.
- Clasificación de categorías.
- Gestión de proveedores/locales.
- Repartos y aportaciones.
- Gastos periódicos.
- Informes y gráficos.
- Administración/configuración.

---

## 8. MVP propuesto

El MVP debería centrarse en validar el flujo principal de valor: capturar tickets, procesarlos, corregirlos, clasificarlos y analizarlos.

### 8.1 Funcionalidades incluidas en MVP

- Gestión básica de miembros familiares.
- Asociación de miembros con identificador de Telegram.
- Captura de tickets por Telegram.
- Procesamiento asíncrono mediante IA de visión/LLM.
- Almacenamiento de imagen original.
- Extracción de cabecera y líneas.
- Validación rápida desde Telegram con botones.
- Pantalla backoffice de revisión de tickets.
- Edición manual de cabecera y líneas.
- Normalización básica de productos a artículos genéricos.
- Categorías estándar iniciales.
- Creación de nuevos artículos genéricos/categorías a partir de sugerencias.
- Gestión de proveedores agrupados y locales.
- Alta manual de gastos desde web.
- Asignación inicial del gasto al usuario que registra.
- Reparto de gasto por porcentaje o importe.
- Reparto de aportación por porcentaje o importe.
- Detección básica de duplicados.
- Grid filtrable de tickets/líneas.
- Informes básicos:
  - Gasto por periodo.
  - Top 10 productos/artículos genéricos.
  - Top 10 categorías.
  - Aportación vs gasto.

### 8.2 Funcionalidades que pueden quedar fuera del MVP

- Gastos periódicos avanzados.
- Registro de ingresos y cálculo de esfuerzo relativo.
- Comparativa avanzada entre periodos con análisis precio/cantidad.
- Importación de extractos bancarios.
- Generación de impuestos.
- Integración SoySuper.
- Listas de compra optimizadas.
- Acceso remoto.

---

## 9. Fase 2 / evolución futura

### 9.1 Conciliación bancaria

Posible importación de extractos bancarios para comprobar que todos los gastos registrados están conciliados con movimientos bancarios.

Objetivo:

- Verificar que los gastos escaneados coinciden con cargos bancarios.
- Detectar movimientos sin ticket asociado.
- Detectar tickets sin movimiento asociado.

### 9.2 Generación de impuestos

Posible generación de informes fiscales o de impuestos si se considera necesario.

Objetivo:

- Agrupar bases imponibles e IVAs.
- Generar informes por tipo de IVA.
- Exportar información para uso fiscal o contable.

### 9.3 Listas de compra inteligentes

El sistema podría generar listas de compra a partir del histórico de consumo.

Objetivo:

- Saber qué productos se consumen mensualmente.
- Estimar cantidades necesarias.
- Detectar productos recurrentes.
- Sugerir compras por volumen para obtener descuentos.

### 9.4 Integración con SoySuper u otros comparadores

El sistema podría integrarse con SoySuper u otras fuentes para comparar precios de supermercados.

Objetivo:

- Consultar dónde comprar más barato.
- Comparar precios por supermercado.
- Optimizar listas de compra.
- Recomendar proveedores en función de precio y consumo histórico.

### 9.5 Acceso remoto

Aunque inicialmente será local, se podría evolucionar para acceso externo.

Consideraciones:

- Autenticación reforzada.
- HTTPS.
- Gestión de usuarios más robusta.
- Seguridad de API.
- Copias de seguridad.

---

## 10. Pantallas principales previstas

### 10.1 Dashboard

Vista general de gasto y métricas clave.

Elementos posibles:

- Gasto total del periodo.
- Gasto por categoría.
- Gasto por proveedor.
- Evolución temporal.
- Tickets pendientes de revisión.
- Posibles duplicados.
- Top productos.

### 10.2 Gestión de tickets

Pantalla tipo grid con filtros y acceso al detalle.

Funciones:

- Buscar tickets.
- Filtrar por fecha, local, proveedor, categoría, artículo genérico, usuario registrador y estado.
- Abrir detalle.
- Ver posibles duplicados.

### 10.3 Detalle de ticket

Pantalla de revisión y edición.

Diseño deseado:

- Imagen original a la izquierda.
- Cabecera arriba.
- Líneas en tabla estilo albarán.
- Campos editables.
- Estado de validación.
- Repartos de gasto y aportación.

### 10.4 Catálogo de artículos genéricos

Pantalla para gestionar productos normalizados.

Funciones:

- Crear artículos genéricos.
- Editar nombre estándar.
- Gestionar equivalencias/sinónimos.
- Asociar categoría.
- Revisar sugerencias pendientes.

### 10.5 Categorías

Pantalla para gestionar categorías de gasto.

Funciones:

- Crear categorías.
- Editar categorías.
- Activar/desactivar.
- Definir jerarquía si se implementa.

### 10.6 Proveedores y locales

Pantalla para gestionar agrupaciones comerciales.

Funciones:

- Ver proveedores agrupados.
- Ver locales asociados.
- Fusionar locales bajo un proveedor.
- Corregir nombres o direcciones.
- Clasificar tipo de local.

### 10.7 Repartos

Puede estar integrada en el detalle del ticket o como pantalla específica.

Funciones:

- Repartir gasto por persona.
- Repartir aportación por persona.
- Introducir porcentajes o importes.
- Validar que el reparto cuadra.

### 10.8 Gastos periódicos

Pantalla para gestionar recurrencias.

Funciones:

- Crear gasto periódico.
- Definir periodicidad y fecha prevista.
- Definir repartos de gasto y aportación.
- Activar/desactivar.

### 10.9 Informes y análisis

Pantallas o secciones de análisis.

Informes mínimos:

- Aportación vs gasto.
- Esfuerzo relativo según ingresos.
- Comparativa temporal.
- Top 10 productos.
- Top 10 categorías.
- Consumo mensual por artículo genérico.

---

## 11. Reglas de negocio principales

1. Solo usuarios registrados pueden interactuar con el bot de Telegram.
2. Cada usuario registrado debe tener un identificador de Telegram asociado.
3. Todo ticket enviado por Telegram se asigna inicialmente al usuario que lo envía.
4. La imagen original del ticket debe conservarse.
5. El texto original leído de cada línea debe conservarse.
6. El producto leído debe poder asociarse a un artículo genérico normalizado.
7. Las nuevas normalizaciones confirmadas se convierten en estándar para futuros tickets.
8. Las nuevas categorías confirmadas se convierten en estándar para futuros tickets.
9. El gasto y la aportación son conceptos separados.
10. Por defecto, gasto y aportación se asignan al 100% a quien registra el ticket.
11. El reparto de gasto puede modificarse por porcentaje o importe.
12. El reparto de aportación puede modificarse por porcentaje o importe.
13. Los repartos se gestionan desde backoffice.
14. Los tickets marcados como eliminados/anulados no participan en informes.
15. Los tickets duplicados deben marcarse para revisión antes de su eliminación.
16. Los informes deben basarse en datos corregidos y validados siempre que sea posible.

---

## 12. Riesgos y consideraciones

### 12.1 Precisión de lectura

La precisión esperada con modelos de visión/LLM puede variar entre el 60% y el 90%.

Riesgo:

- Algunos tickets requerirán corrección manual.

Mitigación:

- Validación rápida por Telegram.
- Backoffice de revisión eficiente.
- Conservación de imagen original.
- Uso de niveles de confianza si están disponibles.

### 12.2 Normalización inconsistente

Riesgo:

- El mismo producto puede clasificarse de varias formas si no se controlan las equivalencias.

Mitigación:

- Catálogo de artículos genéricos.
- Reglas de equivalencia reutilizables.
- Revisión de sugerencias nuevas.

### 12.3 Duplicados

Riesgo:

- Un ticket puede escanearse dos veces.

Mitigación:

- Detección por identificador de ticket, proveedor, fecha e importe.
- Marcado como posible duplicado.
- Revisión manual.

### 12.4 Complejidad del modelo de reparto

Riesgo:

- Separar gasto y aportación puede generar confusión si la UI no es clara.

Mitigación:

- Diseñar una interfaz visual clara.
- Explicar “quién consume/asume” frente a “quién paga/aporta”.
- Mostrar saldos calculados.

### 12.5 Dependencia de Telegram

Riesgo:

- Cambios en API, tokens o disponibilidad pueden afectar la captura.

Mitigación:

- Encapsular integración Telegram en módulo separado.
- Permitir alta manual desde web como alternativa.

---

## 13. Preguntas abiertas

Las siguientes decisiones pueden cerrarse en fase de PRD o diseño técnico:

1. ¿Qué base de datos se utilizará inicialmente?
2. ¿Se requiere autenticación en backoffice desde la primera versión?
3. ¿Qué proveedor/modelo de IA de visión se usará?
4. ¿Dónde se almacenarán las imágenes originales?
5. ¿Se necesita backup automático?
6. ¿Qué categorías iniciales se cargarán por defecto?
7. ¿Qué artículos genéricos iniciales se cargarán por defecto?
8. ¿Los niños tendrán acceso al backoffice o solo podrán registrar por Telegram?
9. ¿Los repartos se aplican siempre a nivel de ticket completo o también se permitirá reparto por línea?
10. ¿Los gastos periódicos se generarán automáticamente o quedarán como previsiones pendientes de confirmar?
11. ¿Qué formato de importación bancaria se contemplará en fase 2?
12. ¿La integración con SoySuper será mediante API, scraping, exportación manual u otro mecanismo?

---

## 14. Próximos pasos recomendados

1. Convertir este documento en un PRD formal.
2. Definir el MVP exacto y priorizar funcionalidades.
3. Diseñar el modelo de datos inicial.
4. Crear wireframes de:
   - Captura/validación Telegram.
   - Gestión de tickets.
   - Detalle de ticket.
   - Repartos.
   - Dashboard e informes.
5. Definir categorías y artículos genéricos iniciales.
6. Seleccionar modelo/proveedor de IA de visión.
7. Diseñar arquitectura técnica C# / ASP.NET Core / React.
8. Definir estrategia de instalación local.
9. Construir un prototipo de lectura de tickets y validación Telegram.
10. Iterar sobre precisión, corrección manual y normalización de productos.

---

## 15. Resumen ejecutivo

La aplicación propuesta es un sistema local de gestión avanzada de gastos familiares basado en la captura de tickets mediante Telegram y procesamiento con IA de visión. A diferencia de soluciones centradas en movimientos bancarios, el producto busca entender el detalle real del consumo: productos, cantidades, precios, IVAs, locales, proveedores y categorías.

El sistema permitirá validar tickets desde Telegram, corregirlos desde un backoffice React, normalizar productos a artículos genéricos, clasificar gastos, repartir consumo y pagos entre miembros familiares, gestionar gastos periódicos y generar informes sobre gasto, aportaciones, esfuerzo económico y evolución temporal.

El MVP debe enfocarse en el ciclo principal de valor: captura, procesamiento, validación, corrección, normalización, reparto e informes básicos. Las integraciones con bancos, impuestos, listas de compra y comparadores como SoySuper se contemplan como fases posteriores.
