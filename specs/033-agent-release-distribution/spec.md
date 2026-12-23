# Feature Specification: Publicación y distribución de versiones del agente

**Feature Branch**: `033-agent-release-distribution`

**Created**: 2026-08-25

**Status**: Draft

**Input**: User description: "Pipeline de publicación de versión que, al hacer `git tag vX.Y.Z && git push --tags` en GitHub, automáticamente (1) despliega la página estática del Worker/Cloudflare actualizada y (2) compila y publica el ejecutable del agente para Windows, Linux y macOS como descarga directa. La landing del Worker cambia de comportamiento: cuando la URL no incluye un InstanceId, en vez de mostrar el login se muestra una landing page pública con enlace de descarga del agente (según plataforma), el número de versión publicado al lado, y una explicación de qué es el agente y cómo configurarlo (primer arranque, conexión al control plane, contraseña inicial). Cuando la URL sí incluye un InstanceId, se mantiene el comportamiento actual (pantalla de login). La versión mostrada y usada para nombrar los binarios publicados proviene del tag de git, no de Cargo.toml. Requiere conectar el repo local a un remoto de GitHub (hoy no existe) y extender el workflow existente agent-build.yml con un job de release/deploy."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Publicar una versión con una sola acción (Priority: P1)

Como responsable del proyecto, quiero publicar una nueva versión etiquetando el repositorio (`git tag vX.Y.Z && git push --tags`) y que, automáticamente, se compile el agente para las tres plataformas soportadas y se despliegue la página del Worker actualizada — sin tener que compilar, subir ni desplegar nada a mano.

**Why this priority**: Es el corazón de la petición: sin esto, todo lo demás (landing, descargas) hay que mantenerlo manualmente en cada versión, lo cual es exactamente lo que se quiere evitar.

**Independent Test**: Se puede probar de forma aislada empujando un tag de prueba (`v0.1.0-test`) a un repo con el workflow ya configurado y comprobando que, sin ninguna otra acción manual, el Worker queda desplegado con esa versión y los tres binarios quedan descargables.

**Acceptance Scenarios**:

1. **Given** el repo está conectado a GitHub con el workflow de release configurado, **When** se empuja un tag `vX.Y.Z`, **Then** se compilan los binarios de Windows, Linux y macOS, se publican en el Worker como descarga directa y se despliega el Worker actualizado — todo sin intervención manual.
2. **Given** el build de alguna de las tres plataformas falla, **When** se ejecuta el workflow disparado por el tag, **Then** el release se marca como fallido y ni el número de versión anunciado ni los binarios publicados se actualizan (no queda un release a medias visible públicamente).

---

### User Story 2 - Landing pública para quien no tiene una instancia (Priority: P1)

Como visitante que llega a la URL del Worker sin especificar un InstanceId (por ejemplo, alguien a quien se le ha compartido el enlace general del proyecto), quiero ver una página que me explique qué es el agente y me deje descargarlo, en vez de un formulario de login que no tiene sentido sin una instancia concreta.

**Why this priority**: Es el segundo objetivo explícito de la petición y depende directamente de que exista una versión publicada (User Story 1); sin esta landing, la única forma de distribuir el agente sería manual.

**Independent Test**: Se puede probar visitando la URL raíz del Worker (sin InstanceId en la ruta) y verificando que se muestra la landing con la información y los enlaces esperados, en vez del login.

**Acceptance Scenarios**:

1. **Given** un usuario visita la URL raíz del Worker sin InstanceId, **When** carga la página, **Then** ve una landing con una explicación de qué hace el agente, enlaces de descarga por plataforma, el número de versión publicada, e instrucciones de configuración inicial (primer arranque, cómo indicar el control plane, contraseña inicial por defecto).
2. **Given** un usuario visita una URL que sí incluye un InstanceId válido, **When** carga la página, **Then** ve el formulario de login existente, sin cambios de comportamiento.
3. **Given** todavía no se ha publicado ninguna versión, **When** un usuario visita la landing, **Then** la página lo indica claramente en vez de mostrar un enlace de descarga rot o vacío.

---

### User Story 3 - Descarga también accesible desde el login (Priority: P2)

Como usuario que ya tiene una instancia y necesita reinstalar o actualizar el agente, quiero encontrar el enlace de descarga también en la propia pantalla de login, sin tener que salir a la landing pública ni recordar la URL raíz del Worker.

**Why this priority**: Es una comodidad para usuarios existentes; el flujo funciona igualmente sin ella (podrían ir a la landing pública a mano), así que tiene menor prioridad que las dos anteriores.

**Independent Test**: Se puede probar entrando a la URL de login de una instancia existente y comprobando que hay un enlace de descarga visible con la versión actual, sin que interfiera con el formulario de login.

**Acceptance Scenarios**:

1. **Given** un usuario está en la pantalla de login de una instancia, **When** busca la opción de descarga, **Then** encuentra un enlace visible (pero secundario respecto al formulario de login) a los binarios publicados, con su número de versión.

---

### Edge Cases

- ¿Qué pasa si todavía no se ha publicado ninguna versión (repo recién conectado, sin tags)? La landing y el login deben indicarlo explícitamente en vez de ofrecer un enlace de descarga roto.
- ¿Qué pasa si el build de una plataforma falla durante el release? El release es todo o nada: el Worker nunca debe anunciar una versión de la que falte algún binario.
- ¿Qué pasa si el visitante usa una plataforma no reconocida automáticamente (p. ej. Linux en ARM)? Las tres descargas están siempre visibles y el usuario elige manualmente; no es obligatorio detectar el sistema operativo, aunque se puede resaltar la opción más probable.
- ¿Qué pasa con versiones publicadas anteriormente? Solo se mantiene descargable la última versión; no se requiere conservar un histórico de versiones anteriores en esta primera iteración.
- ¿Qué pasa si se empuja un tag que no sigue el formato `vX.Y.Z`? El workflow no debe interpretarlo como una publicación válida ni disparar el release.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El sistema MUST permitir publicar una nueva versión etiquetando el repositorio en git con el formato `vX.Y.Z` y empujando ese tag a GitHub.
- **FR-002**: Al publicarse un tag válido, el sistema MUST compilar automáticamente el ejecutable del agente para Windows, Linux y macOS, reutilizando el proceso de compilación ya existente para esas tres plataformas.
- **FR-003**: Al publicarse un tag válido, el sistema MUST desplegar automáticamente la página estática/Worker actualizada, sin ningún paso manual.
- **FR-004**: El sistema MUST publicar los tres binarios compilados en una ubicación descargable directamente desde el navegador, sin requerir autenticación.
- **FR-005**: El release MUST ser atómico: si falla la compilación de cualquiera de las tres plataformas, ni el número de versión anunciado ni ninguno de los binarios publicados se actualiza.
- **FR-006**: Cuando la URL del Worker no incluye un InstanceId, el sistema MUST mostrar una landing page pública en vez del formulario de login.
- **FR-007**: La landing page MUST mostrar, como mínimo: una explicación de qué es el agente y para qué sirve, un enlace de descarga por cada plataforma soportada, el número de versión actualmente publicada, e instrucciones de configuración inicial (primer arranque, cómo indicar la URL del control plane, contraseña inicial por defecto).
- **FR-008**: Cuando la URL del Worker sí incluye un InstanceId, el sistema MUST mantener el comportamiento actual (pantalla de login), sin verse afectado por este cambio.
- **FR-009**: La pantalla de login MUST incluir también un enlace de descarga del agente con su número de versión, visible pero secundario respecto al formulario de login.
- **FR-010**: El número de versión mostrado en la landing y en el login, y el usado para nombrar los binarios publicados, MUST provenir del tag de git publicado — nunca de un valor mantenido a mano en el código fuente (p. ej. `Cargo.toml`).
- **FR-011**: Si todavía no se ha publicado ninguna versión, la landing MUST comunicarlo con claridad en vez de mostrar un enlace de descarga roto o vacío.
- **FR-012**: El sistema MUST extender el mecanismo de compilación multiplataforma ya existente en vez de duplicar esa lógica en un pipeline paralelo.
- **FR-013**: El sistema MUST rechazar (no disparar publicación) cualquier tag que no siga el formato de versión `vX.Y.Z`.

### Key Entities *(include if feature involves data)*

- **Versión publicada (release)**: una versión etiquetada del agente lista para distribución. Atributos: número de versión (semver, tomado del tag), fecha de publicación, estado (completa o fallida), binarios asociados.
- **Binario del agente**: ejecutable compilado para una plataforma concreta (Windows, Linux o macOS), asociado a una versión publicada, descargable públicamente sin autenticación.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Publicar una nueva versión requiere una sola acción por parte del responsable del proyecto (etiquetar y empujar el tag) — cero pasos manuales adicionales de compilación, subida de binarios o despliegue.
- **SC-002**: Un visitante nuevo que llega a la landing sin InstanceId puede identificar qué es el agente, descargar el binario de su plataforma y localizar las instrucciones de primer arranque en menos de 1 minuto, sin ayuda externa.
- **SC-003**: El número de versión mostrado en la landing y en el login coincide siempre al 100% con el contenido real de los binarios descargables en ese momento — no hay desincronización entre lo anunciado y lo publicado.
- **SC-004**: Ningún release que falle en alguna de las tres plataformas queda visible públicamente como versión disponible — 0 releases parciales o rotos anunciados en el sitio.

## Assumptions

- El repositorio local se conecta a un remoto nuevo en GitHub (hoy no existe ninguno); puede ser público o privado según prefiera el usuario, pero debe soportar GitHub Actions con runners de Windows, Linux y macOS (ya usados por `agent-build.yml`).
- Solo se mantiene descargable la última versión publicada; no se requiere un histórico navegable de versiones anteriores en esta primera iteración.
- La landing pública no requiere autenticación ni expone información sensible — cualquiera con el enlace del Worker puede llegar a ella y descargar el agente.
- Las instrucciones de configuración de la landing reutilizan y adaptan (a un lenguaje no técnico) la información ya documentada en `agent/install/README.md` y el manual de usuario existente, en vez de redactarse desde cero.
- El workflow de CI existente (`agent-build.yml`), que ya compila las tres plataformas en cada push, se extiende con un job de release/despliegue en vez de crearse un pipeline paralelo.
- El despliegue del Worker (`wrangler deploy`) se ejecuta con credenciales/secretos de Cloudflare gestionados como secretos del repositorio de GitHub, siguiendo el mismo patrón que otros secretos ya documentados en el proyecto (p. ej. `ADMIN_SECRET`).
