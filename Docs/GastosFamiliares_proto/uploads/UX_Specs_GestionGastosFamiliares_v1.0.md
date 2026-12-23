# UX Specs — Aplicación de Gestión de Gastos Familiares
**Versión:** 1.0  
**Estado:** Borrador  
**Fecha:** Mayo 2026  
**Referencia:** PRD v1.0

---

## 1. Arquitectura de información

### 1.1 Principios generales

- El backoffice es **exclusivamente de escritorio**. No se contempla diseño responsive para móvil.
- La interfaz principal de captura y validación rápida es **Telegram** (especificada en sección separada).
- La navegación principal es una **sidebar izquierda colapsable** con acceso a todas las secciones.
- El patrón de edición estándar en todo el backoffice es **drawer lateral derecho** — no páginas nuevas ni modales, salvo excepciones explicitadas.
- El patrón de listado estándar es **grid con panel de filtros lateral colapsable**.

### 1.2 Mapa de pantallas

```
Backoffice Web
├── Dashboard
├── Tickets
│   ├── Todos los tickets
│   ├── Pendientes de revisión (filtro preactivado)
│   ├── Gastos manuales (filtro preactivado)
│   └── Detalle de ticket
├── Catálogos
│   ├── Artículos genéricos
│   ├── Categorías
│   └── Proveedores y locales
│       ├── Detalle de proveedor
│       └── Detalle de local
│           └── Artículos específicos del local
├── Informes
│   ├── Aportación vs gasto
│   ├── Esfuerzo económico
│   ├── Evolución temporal
│   ├── Top productos
│   ├── Top categorías
│   └── Consumo por artículo genérico
└── Configuración
    ├── Miembros familiares
    ├── Gastos periódicos
    ├── Configuración Telegram
    └── Ajustes generales
```

### 1.3 Estructura de navegación

#### Sidebar principal

```
┌─────────────────────┐
│ [Logo / Nombre app] │  ← Cabecera sidebar
│ [≡ Colapsar]        │
├─────────────────────┤
│ 🏠 Dashboard        │
├─────────────────────┤
│ 🧾 Tickets          │
│   Todos             │
│   Pendientes        │
│   Gastos manuales   │
├─────────────────────┤
│ 📦 Catálogos        │
│   Artículos         │
│   Categorías        │
│   Proveedores       │
├─────────────────────┤
│ 📊 Informes         │
│   Aportación/Gasto  │
│   Esfuerzo          │
│   Evolución         │
│   Top productos     │
│   Top categorías    │
│   Consumo artículo  │
├─────────────────────┤
│ ⚙️ Configuración    │
│   Miembros          │
│   Gastos periódicos │
│   Telegram          │
│   Ajustes           │
└─────────────────────┘
```

**Comportamiento sidebar:**
- Expandida por defecto: muestra icono + etiqueta de texto.
- Colapsada: muestra solo iconos con tooltip al hover.
- El estado colapsado/expandido persiste en sesión.
- El ítem activo queda resaltado visualmente.
- Los grupos (Tickets, Catálogos, Informes, Configuración) son colapsables individualmente dentro de la sidebar.

### 1.4 Layout general de pantalla

```
┌──────────┬────────────────────────────────────────────┐
│          │  [Cabecera / Breadcrumb / Acciones]        │
│ Sidebar  ├────────────────────────────────────────────┤
│          │                                            │
│          │  Contenido principal                       │
│          │                                            │
│          │                                            │
└──────────┴────────────────────────────────────────────┘
```

- **Cabecera de página:** breadcrumb a la izquierda, acciones principales (botones) a la derecha.
- **Contenido principal:** ocupa el espacio restante.
- **Drawer:** se superpone al contenido principal deslizando desde la derecha, con overlay oscuro detrás.

---

## 2. Flujos de usuario principales

### 2.1 Flujo de captura y validación de ticket (Telegram)

```
Usuario fotografía ticket
        │
        ▼
Envía imagen al bot de Telegram
        │
        ▼
Bot confirma recepción inmediata
("Ticket recibido, procesando...")
        │
        ▼
[Procesamiento asíncrono IA de visión]
        │
        ├─── Éxito ────────────────────────────────────────┐
        │                                                  │
        ▼                                                  ▼
Bot devuelve resumen:                          Bot notifica error:
- Proveedor                                   "No se ha podido procesar
- Fecha                                        el ticket. Puedes revisarlo
- Total                                        en el backoffice."
- Nº líneas detectadas                                     │
- Botones: ✅ Confirmar                                    ▼
           ❌ Rechazar                         Ticket queda en estado
           🔄 Revisar después                  "Error" → cola backoffice
        │
        ├─── ✅ Confirmar ──► Ticket → estado "Validado"
        │
        ├─── ❌ Rechazar ───► Ticket → estado "Rechazado" → cola backoffice
        │
        └─── 🔄 Revisar ────► Ticket → estado "Pendiente revisión" → cola backoffice
```

### 2.2 Flujo de revisión y corrección en backoffice

```
Usuario accede a Tickets > Pendientes de revisión
        │
        ▼
Selecciona ticket de la lista
        │
        ▼
Pantalla de detalle de ticket
        │
        ├── Revisa imagen original (izquierda)
        ├── Revisa cabecera (proveedor, fecha, total)
        ├── Revisa líneas (productos, cantidades, importes)
        │       │
        │       ▼
        │   Por cada línea con producto no reconocido:
        │   Combobox de búsqueda → selecciona artículo específico
        │   → que ya tiene genérico asignado
        │   O bien: escribe nuevo artículo específico
        │           → asigna artículo genérico (combobox)
        │           → opción "Crear nuevo genérico" si no existe
        │
        ├── Ajusta repartos si es necesario (sección expandible)
        │
        ▼
Guarda cambios → Ticket → estado "Validado"
```

### 2.3 Flujo de registro manual de gasto

**Desde Telegram:**
```
Usuario envía comando /gasto al bot
        │
        ▼
Bot solicita datos de forma guiada:
1. Importe
2. Fecha (por defecto hoy)
3. Descripción / proveedor
4. Categoría (lista de opciones)
        │
        ▼
Bot confirma el registro
        │
        ▼
Gasto queda en estado "Validado" (manual)
con indicador "Entrada manual - Telegram"
```

**Desde backoffice:**
```
Tickets > Todos > [+ Nuevo gasto manual]
        │
        ▼
Drawer lateral con formulario:
- Importe *
- Fecha *
- Descripción
- Proveedor (combobox)
- Categoría (combobox)
- Miembro registrador *
        │
        ▼
Guardar → aparece en el grid como gasto manual validado
```

### 2.4 Flujo de normalización de artículo nuevo

```
En detalle de ticket, línea con texto no reconocido
        │
        ▼
Campo "Artículo específico" vacío o con sugerencia de baja confianza
        │
        ▼
Usuario abre combobox → escribe texto
        │
        ├── Encuentra artículo específico existente → lo selecciona
        │   → genérico asignado automáticamente
        │
        └── No encuentra → escribe nombre del artículo específico
                │
                ▼
            Campo "Artículo genérico" (combobox):
            ├── Busca genérico existente → lo selecciona
            └── No existe → "Crear nuevo artículo genérico"
                    │
                    ▼
                Mini-formulario inline:
                - Nombre del genérico *
                - Categoría *
                    │
                    ▼
                Genérico creado y asignado
                Artículo específico vinculado al local del ticket
                Equivalencia guardada para futuros tickets
```

### 2.5 Flujo de configuración de reparto

```
En detalle de ticket > Sección "Repartos" (expandible)
        │
        ▼
Dos subsecciones independientes:
┌─────────────────────┐  ┌─────────────────────┐
│     GASTO           │  │    APORTACIÓN        │
│  (quién consume)    │  │   (quién paga)       │
└─────────────────────┘  └─────────────────────┘
        │                          │
        ▼                          ▼
Tabla de miembros con:     Tabla de miembros con:
- Nombre miembro           - Nombre miembro
- % o importe              - % o importe
- Toggle %/€               - Toggle %/€
        │                          │
        ▼                          ▼
Validación en tiempo real: suma debe ser 100% / total ticket
        │
        ▼
Guardar repartos
```

---

## 3. Especificaciones de pantallas

### 3.1 Dashboard

#### Layout

```
┌─────────────────────────────────────────────────────────┐
│  Dashboard          [← Mayo 2026 →]          [⚙ Editar] │
├─────────────────────────────────────────────────────────┤
│  ┌──────────┐ ┌──────────┐ ┌──────────┐ ┌──────────┐   │
│  │ Widget 1 │ │ Widget 2 │ │ Widget 3 │ │ Widget 4 │   │
│  └──────────┘ └──────────┘ └──────────┘ └──────────┘   │
│  ┌──────────────────────┐ ┌──────────────────────────┐  │
│  │      Widget 5        │ │        Widget 6           │  │
│  └──────────────────────┘ └──────────────────────────┘  │
│  ┌──────────────────────────────────────────────────┐   │
│  │                    Widget 7                       │   │
│  └──────────────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────┘
```

#### Selector de periodo
- Texto con mes y año en el centro.
- Flechas `←` / `→` para navegar al mes anterior/siguiente.
- El mes actual es el periodo por defecto al cargar.

#### Modo edición (icono ⚙ esquina superior derecha)
- Al activarlo, los widgets muestran:
  - Icono de arrastre (⠿) para reordenar.
  - Icono de ojo (👁) para mostrar/ocultar.
- Los cambios se guardan automáticamente al salir del modo edición.
- Los widgets ocultos se muestran en una lista "Widgets disponibles" debajo del grid para poder reactivarlos.

#### Catálogo de widgets

| Widget | Tipo de visualización | Tamaño por defecto |
|--------|-----------------------|--------------------|
| Gasto total del periodo | KPI + comparativa vs mes anterior | Pequeño (1 columna) |
| Tickets pendientes de revisión | Contador + enlace directo | Pequeño (1 columna) |
| Posibles duplicados | Contador + enlace directo | Pequeño (1 columna) |
| Gasto por categoría | Gráfico de tarta | Mediano (2 columnas) |
| Aportación vs gasto por miembro | Barras agrupadas | Mediano (2 columnas) |
| Top productos | Lista top 10 con importe | Mediano (2 columnas) |
| Evolución temporal | Gráfico de línea | Grande (ancho completo) |
| Gasto por proveedor | Barras horizontales top 10 | Grande (ancho completo) |

#### Estados
- **Cargando:** skeleton placeholders en cada widget.
- **Sin datos en el periodo:** cada widget muestra mensaje "Sin datos para este periodo".
- **Error de carga:** widget muestra icono de error con opción de reintentar.

---

### 3.2 Lista de tickets

#### Layout

```
┌──────────────────────────────────────────────────────────┐
│  Tickets > Todos                    [+ Nuevo gasto manual]│
├────────────┬─────────────────────────────────────────────┤
│            │  🔍 Búsqueda libre                          │
│  FILTROS   ├─────────────────────────────────────────────┤
│            │  ┌──────────────────────────────────────┐  │
│  Fecha     │  │ Fecha │ Proveedor │ Total │ Estado │ … │  │
│  [desde]   │  ├──────────────────────────────────────┤  │
│  [hasta]   │  │ row 1                                 │  │
│            │  │ row 2                                 │  │
│  Proveedor │  │ row 3                                 │  │
│  [combo]   │  │ ...                                   │  │
│            │  └──────────────────────────────────────┘  │
│  Local     │  Mostrando X de Y tickets   [< 1 2 3 ... >] │
│  [combo]   │                                             │
│            │                                             │
│  Categoría │                                             │
│  [combo]   │                                             │
│            │                                             │
│  Artículo  │                                             │
│  [combo]   │                                             │
│            │                                             │
│  Miembro   │                                             │
│  [combo]   │                                             │
│            │                                             │
│  Estado    │                                             │
│  [multi]   │                                             │
│            │                                             │
│  [Limpiar] │                                             │
└────────────┴─────────────────────────────────────────────┘
```

#### Columnas del grid

| Columna | Ordenable | Notas |
|---------|-----------|-------|
| Fecha ticket | Sí | Formato dd/mm/yyyy |
| Proveedor | Sí | Nombre del proveedor agrupado |
| Local | No | Nombre del establecimiento concreto |
| Total | Sí | Importe con símbolo € |
| Miembro | No | Quien registró |
| Método | No | Icono: Telegram / Web |
| Estado | Sí | Badge de color: Pendiente / Validado / Rechazado / Anulado / Duplicado |
| Acciones | No | Icono de abrir detalle |

#### Badges de estado

| Estado | Color |
|--------|-------|
| Pendiente revisión | Naranja |
| Validado | Verde |
| Rechazado | Rojo |
| Anulado | Gris |
| Posible duplicado | Amarillo |

#### Panel de filtros
- Ancho fijo ~240px, colapsable con botón `[◀ Filtros]`.
- Al colapsar, el grid ocupa todo el ancho disponible.
- Botón "Limpiar filtros" al pie del panel.
- Los filtros de combo tienen búsqueda incremental por texto.
- El filtro de estado es multiselección (checkboxes).

#### Variantes preactivadas
- **Pendientes de revisión:** estado preactivado en "Pendiente revisión".
- **Gastos manuales:** método preactivado en "Manual".

#### Paginación
- 25 registros por página por defecto.
- Contador "Mostrando X de Y tickets".
- Navegación numérica con primera/última página.

---

### 3.3 Detalle de ticket

#### Layout

```
┌──────────────────────────────────────────────────────────────┐
│  Tickets > Todos > Detalle          [Validar] [Anular] [←→]  │
├───────────────────┬──────────────────────────────────────────┤
│                   │  CABECERA                                 │
│                   │  Proveedor: ________  Fecha: __/__/____   │
│  Imagen original  │  Local: ____________  Nº ticket: ______   │
│  del ticket       │  Base imp.: _______   IVA: ____________   │
│                   │  Total: ___________   Método: _________   │
│  (scroll si       │  Estado: [badge]      Registrado por: __  │
│   necesario)      │                                           │
│                   ├──────────────────────────────────────────┤
│                   │  LÍNEAS DE TICKET                         │
│                   │  ┌────────────────────────────────────┐  │
│                   │  │ Texto │ Artículo │ Categ │ Qty │ € │  │
│                   │  ├────────────────────────────────────┤  │
│                   │  │ ...                                │  │
│                   │  └────────────────────────────────────┘  │
│                   │  [+ Añadir línea]                         │
│                   ├──────────────────────────────────────────┤
│                   │  ▼ REPARTOS (expandible)                  │
└───────────────────┴──────────────────────────────────────────┘
```

#### Cabecera del ticket
- Todos los campos son editables en línea (click para editar).
- El campo Proveedor es un combobox con búsqueda incremental.
- El campo Local es un combobox dependiente del proveedor seleccionado.
- El estado se muestra como badge y se puede cambiar mediante los botones de acción de la cabecera.
- Navegación entre tickets con flechas `←` `→` (anterior/siguiente en el grid actual).

#### Tabla de líneas
- Estilo albarán: filas compactas con bordes.
- Columnas: Texto original (solo lectura) | Artículo específico (combobox editable) | Artículo genérico (asignado automáticamente, editable) | Categoría (asignada automáticamente, editable) | Cantidad | Precio unitario | Importe total | IVA | Confianza (icono).
- El campo "Artículo específico" implementa el combobox con búsqueda incremental y creación inline descrito en el flujo 2.4.
- Al asignar un artículo específico ya conocido, los campos genérico y categoría se rellenan automáticamente.
- Icono de confianza por línea: verde (alta) / naranja (media) / rojo (baja) — si el modelo lo proporciona.
- Botón `[+ Añadir línea]` al pie de la tabla para añadir líneas manualmente.
- Cada línea tiene icono de borrado al final.

#### Combobox de artículo específico / genérico
- Campo de texto con búsqueda incremental desde 2 caracteres.
- Lista desplegable filtrada en tiempo real.
- Última opción siempre: **"＋ Crear nuevo..."** si no hay coincidencia exacta.
- Al crear nuevo artículo genérico desde aquí: mini-formulario inline con nombre y categoría. No abre pantalla nueva.

#### Sección de repartos (expandible)
- Colapsada por defecto. Header clickable con resumen: "Gasto: 100% David · Aportación: 100% David".
- Al expandir, muestra dos bloques en paralelo:

```
┌─────────────────────────┐  ┌─────────────────────────┐
│  GASTO (quién consume)  │  │ APORTACIÓN (quién paga) │
├─────────────────────────┤  ├─────────────────────────┤
│ Miembro   %    €        │  │ Miembro   %    €        │
│ David     80%  45,60€   │  │ David    100% 57,00€   │
│ Ana       20%  11,40€   │  │ Ana        0%   0,00€  │
├─────────────────────────┤  ├─────────────────────────┤
│ Total:   100%  57,00€   │  │ Total:   100%  57,00€  │
└─────────────────────────┘  └─────────────────────────┘
```

- Toggle `%` / `€` por bloque para introducir por porcentaje o importe.
- Validación en tiempo real: si la suma no cuadra, aparece aviso en rojo.
- Por defecto: 100% asignado al miembro registrador en ambos bloques.

#### Acciones de cabecera
- **Validar:** cambia estado a "Validado". Disponible cuando el ticket está en Pendiente.
- **Anular:** cambia estado a "Anulado" con confirmación. Disponible siempre.
- **Marcar como duplicado:** disponible desde menú de acciones secundarias (⋯).
- Los cambios en campos y líneas se guardan con botón `[Guardar]` o auto-guardado con indicador.

---

### 3.4 Catálogo de artículos genéricos

#### Layout
Grid con panel de filtros lateral (mismo patrón que tickets).

#### Columnas del grid

| Columna | Notas |
|---------|-------|
| Nombre genérico | |
| Categoría | |
| Nº equivalencias | Cuántos artículos específicos apuntan a este genérico |
| Origen | Predefinido / Sugerido por IA / Manual |
| Estado | Activo / Inactivo |
| Acciones | Editar / Desactivar |

#### Drawer de edición
- Nombre estándar
- Categoría (combobox)
- Sinónimos / equivalencias conocidas (lista editable de tags)
- Estado activo/inactivo
- Lista de artículos específicos vinculados (solo lectura, con enlace a su local)

---

### 3.5 Categorías

#### Layout
Grid simple (sin filtros laterales — volumen reducido).

#### Columnas del grid

| Columna | Notas |
|---------|-------|
| Nombre | |
| Categoría padre | Vacío si es raíz |
| Nº artículos genéricos | |
| Estado | Activo / Inactivo |
| Acciones | Editar / Desactivar |

#### Drawer de edición
- Nombre
- Descripción
- Categoría padre (combobox, opcional)
- Estado activo/inactivo

---

### 3.6 Proveedores y locales

#### Nivel 1 — Lista de proveedores
Grid con búsqueda libre. Columnas: nombre comercial, tipo principal, nº locales, acciones.

#### Nivel 2 — Detalle de proveedor

```
┌──────────────────────────────────────────────────────┐
│  Catálogos > Proveedores > Mercadona      [Editar]   │
├──────────────────────────────────────────────────────┤
│  Nombre: Mercadona                                    │
│  Tipo: Supermercado                                   │
│  Alias detectados: Mercadona S.A., MERCADONA          │
├──────────────────────────────────────────────────────┤
│  LOCALES ASOCIADOS                    [+ Nuevo local] │
│  ┌────────────────────────────────────────────────┐  │
│  │ Nombre local │ Dirección │ Nº artículos │ Acc. │  │
│  └────────────────────────────────────────────────┘  │
└──────────────────────────────────────────────────────┘
```

#### Nivel 3 — Detalle de local

```
┌──────────────────────────────────────────────────────────┐
│  Proveedores > Mercadona > Local Terrassa    [Editar]    │
├──────────────────────────────────────────────────────────┤
│  Nombre: Mercadona Terrassa Centre                        │
│  Dirección: Carrer de..., Terrassa                        │
│  Tipo: Supermercado                                       │
├──────────────────────────────────────────────────────────┤
│  ARTÍCULOS ESPECÍFICOS DE ESTE LOCAL  [+ Nuevo artículo] │
│  ┌──────────────────────────────────────────────────┐   │
│  │ Texto original │ Artículo específico │ Genérico  │   │
│  │ Lomo ibérico.. │ Lomo ibérico 100g   │ Embutido  │   │
│  │ Agua Font Ve.. │ Agua Font Vella 1.5 │ Agua min. │   │
│  └──────────────────────────────────────────────────┘   │
└──────────────────────────────────────────────────────────┘
```

- El campo "Artículo genérico" en esta tabla es editable mediante el mismo combobox con búsqueda incremental y creación inline.
- El campo "Artículo específico" es editable en línea.

---

### 3.7 Informes

#### Layout común a todos los informes

```
┌──────────────────────────────────────────────────────────┐
│  Informes > [Nombre informe]          [Exportar CSV]     │
├────────────┬─────────────────────────────────────────────┤
│            │  [← Mayo 2026 →]                            │
│  FILTROS   ├─────────────────────────────────────────────┤
│            │                                             │
│  (filtros  │  Visualización principal (gráfico)          │
│  propios   │                                             │
│  de cada   ├─────────────────────────────────────────────┤
│  informe)  │  Tabla de datos detallada                   │
│            │                                             │
└────────────┴─────────────────────────────────────────────┘
```

#### Especificaciones por informe

| Informe | Gráfico | Filtros específicos |
|---------|---------|---------------------|
| Aportación vs gasto por miembro | Barras agrupadas por miembro | Miembro |
| Esfuerzo económico relativo | Barras con % sobre ingresos declarados | Miembro |
| Evolución temporal | Línea mes a mes | Categoría, Miembro |
| Top 10 productos | Barras horizontales ordenadas por importe | Categoría, Miembro |
| Top 10 categorías | Barras horizontales + tarta opcional | Miembro |
| Consumo por artículo genérico | Tabla con columnas mensuales | Artículo genérico, Categoría |

- Selector de periodo: mes actual por defecto con flechas anterior/siguiente. Todos los informes comparten el mismo patrón.
- Exportar CSV: descarga los datos de la tabla visible con los filtros aplicados.

---

### 3.8 Configuración — Miembros familiares

#### Lista de miembros
Grid simple. Columnas: nombre, tipo (adulto/niño), Telegram vinculado (sí/no), ingresos declarados, estado (activo/inactivo), acciones.

#### Drawer de edición de miembro
- Nombre visible *
- Tipo: adulto / niño (selector)
- Identificador de Telegram (campo texto, opcional — si no tiene, no puede usar el bot)
- Ingresos mensuales (numérico, opcional — para informes de esfuerzo económico)
- Permisos (lista de checkboxes configurables por el administrador)
- Estado: activo / inactivo

---

### 3.9 Configuración — Gastos periódicos

#### Lista de gastos periódicos
Grid simple. Columnas: descripción, importe, periodicidad, próxima fecha prevista, estado (activo/inactivo), acciones.

#### Drawer de edición
- Descripción *
- Importe *
- Periodicidad: mensual / trimestral / anual / personalizada (selector)
- Fecha prevista próxima generación *
- Categoría (combobox)
- Estado: activo / inactivo
- Sección de repartos: mismo patrón que detalle de ticket (gasto y aportación independientes)

#### Instancias generadas
Las instancias de cada periodo aparecen en la lista general de Tickets con:
- Indicador visual "Gasto periódico — pendiente de confirmar"
- Estado inicial: "Pendiente revisión"
- El usuario las confirma desde el detalle del ticket como cualquier otro ticket

---

### 3.10 Configuración — Telegram

Pantalla simple de formulario (sin grid, sin drawer).

Campos:
- Token del bot de Telegram * (campo texto con enmascaramiento)
- Botón `[Verificar conexión]` — comprueba que el token es válido y muestra estado

Nota informativa: "Los usuarios autorizados para usar el bot se configuran en Miembros familiares, asignando su identificador de Telegram a cada miembro."

---

### 3.11 Configuración — Ajustes generales

Pantalla de formulario agrupado por secciones.

**Almacenamiento:**
- Ruta de carpeta de imágenes de tickets (campo texto + botón explorar)

**IA de visión:**
- Proveedor activo (selector entre adaptadores disponibles: OpenAI, Claude, Gemini, etc.)
- Clave de API del proveedor seleccionado (campo enmascarado)
- Botón `[Verificar conexión]`

**Logging:**
- Tabla editable de configuración de niveles por namespace:

| Namespace | Nivel |
|-----------|-------|
| GastosFamiliares.Domain | Information |
| GastosFamiliares.Infrastructure.Vision | Debug |
| GastosFamiliares.Infrastructure.Telegram | Warning |

- Selector de nivel: Verbose / Debug / Information / Warning / Error / Fatal
- Botón `[+ Añadir namespace]`
- Nota: "Los cambios de nivel de log se aplican sin necesidad de reiniciar la aplicación."

---

## 4. Patrones de interacción globales

### 4.1 Combobox con búsqueda incremental y creación inline

Componente reutilizado en: artículo específico, artículo genérico, proveedor, local, categoría.

**Comportamiento:**
1. Click en el campo → abre desplegable con todos los elementos.
2. El usuario escribe → filtra en tiempo real desde 1 carácter.
3. Si hay resultados → los muestra ordenados por relevancia.
4. Si no hay resultados exactos → muestra "＋ Crear '[texto introducido]'" como última opción.
5. Al seleccionar creación → mini-formulario inline bajo el campo con los campos mínimos necesarios.
6. Confirmar creación → el nuevo elemento queda seleccionado en el campo.
7. Escape → cierra sin cambios.

### 4.2 Drawer lateral de edición

**Comportamiento:**
- Se desliza desde la derecha sobre el contenido principal con overlay oscuro detrás.
- Ancho: ~480px para formularios simples, ~640px para formularios complejos (con repartos).
- Cabecera del drawer: título de la acción + botón cerrar (✕).
- Pie del drawer: botones `[Cancelar]` y `[Guardar]`.
- Al guardar con éxito: drawer se cierra y el grid se actualiza.
- Cambios no guardados al cerrar: confirmación "¿Descartar cambios?".

### 4.3 Notificaciones y feedback

- **Éxito:** toast verde en esquina inferior derecha, desaparece en 3 segundos.
- **Error:** toast rojo, persiste hasta que el usuario lo cierra.
- **Advertencia:** toast amarillo, persiste hasta que el usuario lo cierra.
- **Confirmaciones destructivas** (anular ticket, desactivar miembro): modal de confirmación con texto explícito de la acción y botón de confirmación en rojo.

### 4.4 Estados de carga

- Listas y grids: skeleton rows durante la carga inicial.
- Widgets del dashboard: skeleton placeholder por widget.
- Drawer: spinner centrado si carga datos antes de mostrarse.
- Botones de acción: spinner inline + deshabilitado mientras procesa.

### 4.5 Estados vacíos

- Grid sin resultados con filtros activos: "No se encontraron tickets con los filtros aplicados. [Limpiar filtros]"
- Grid sin datos: "Aún no hay tickets registrados. [+ Nuevo gasto manual]"
- Dashboard sin datos en el periodo: mensaje por widget.

---

## 5. Interfaz Telegram (bot)

### 5.1 Flujo de captura de ticket

| Paso | Acción usuario | Respuesta bot |
|------|---------------|---------------|
| 1 | Envía foto del ticket | "📸 Ticket recibido. Procesando..." (respuesta inmediata) |
| 2 | — | [Procesamiento asíncrono] |
| 3 | — | Resumen + botones (ver 5.2) |
| 4 | Pulsa botón | Confirmación del estado resultante |

### 5.2 Mensaje de resultado de procesamiento

```
✅ Ticket procesado

🏪 Mercadona — Terrassa Centre
📅 03/05/2026
💶 Total: 57,00 €
📦 12 productos detectados

¿Es correcto?
[✅ Confirmar] [❌ Rechazar] [🔄 Revisar después]
```

### 5.3 Registro manual desde Telegram

Comando `/gasto` inicia un flujo guiado paso a paso:

```
Bot: ¿Cuál es el importe?
Usuario: 45.50
Bot: ¿Fecha? (escribe la fecha o "hoy")
Usuario: hoy
Bot: ¿Descripción o proveedor?
Usuario: Gasolinera autopista
Bot: ¿Categoría? 
     1. Transporte  2. Alimentación  3. Ocio  4. Otro
Usuario: 1
Bot: ✅ Gasto registrado: 45,50€ · Gasolinera autopista · Transporte · 03/05/2026
```

### 5.4 Mensajes de error Telegram

| Situación | Mensaje |
|-----------|---------|
| Usuario no autorizado | "No tienes acceso a este bot." |
| Error de procesamiento | "❌ No he podido leer el ticket. Puedes revisarlo manualmente en el backoffice." |
| Imagen no legible | "❌ La imagen no es suficientemente clara. Intenta con mejor iluminación." |
| Posible duplicado detectado | "⚠️ Este ticket podría ser un duplicado del [fecha] en [proveedor]. Revísalo en el backoffice." |

---

## 6. Notas de implementación frontend

| Aspecto | Decisión |
|---------|----------|
| Plataforma | Desktop only. Sin diseño responsive para móvil. |
| Framework | React + TypeScript |
| Servido por | ASP.NET Core (static files) |
| Gráficos | Por definir — recharts o similar compatible con React |
| Drag & drop widgets dashboard | Por definir — react-dnd o dnd-kit |
| Combobox | Componente propio o librería headless (Downshift, Radix) |
| Tablas/grids | Por definir — TanStack Table o similar |
| Notificaciones toast | Por definir — react-hot-toast o similar |

---

*Documento generado a partir de PRD v1.0 y sesión de definición de UX — Mayo 2026.*
