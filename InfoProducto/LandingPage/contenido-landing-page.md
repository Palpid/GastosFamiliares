# Contenido para la landing page — Gastos Familiares (agente)

Definición completa: estructura de secciones + copy real para cada una, en el mismo tono que ya
usa la página actual (`frontend/src/pages/LandingPage.tsx`). Pensada como página "semiestática" —
server-rendered/simple, sin routing, mismo patrón que la tarjeta de descargas que ya existe.

---

## 0. Notas para quien la maquete

- **Tono**: cercano, en español, tuteando al lector — igual que el texto actual ("descarga el
  binario de tu plataforma y ejecútalo").
- **Público**: una sola persona o familia técnicamente competente (no es una landing de SaaS con
  conversión — es más bien una "página de producto interno" honesta).
- **Longitud**: puede ser una página larga de una sola columna con anclas de navegación (tipo
  README bonito), no necesita ser corta tipo landing comercial.
- Todo lo aquí escrito está **verificado contra el código actual** (no aspiracional) — cuando algo
  es una limitación real, o algo aún no funciona, se dice tal cual (ver secciones 3, 11 y 12, y el
  resumen completo en la sección 14).

---

## 1. Hero

**H1**: Gastos Familiares — Agente

**Subtítulo** (ya existe, se mantiene):
> El agente es un pequeño programa que instalas en tu propio ordenador. Guarda todos tus datos
> (tickets, gastos, cuentas) localmente, en tu máquina — nunca en la nube — y se conecta a este
> portal para que puedas consultarlos y gestionarlos desde el navegador, desde donde quieras.

**CTA primario**: botones de descarga (sección 6, se puede subir visualmente al hero).

**Nav de anclas sugerida**: Qué es · Modelos de IA · Extractos bancarios · Cómo funciona ·
Descargar · Instalación · Tus datos · Configuración · Parámetros · Varias instancias · Copias de
seguridad · Preguntas frecuentes · Qué falta por implementar

---

## 2. Qué es Gastos Familiares

**Intro**:
> Gastos Familiares es una aplicación de gestión de gastos domésticos: capturas un ticket con el
> móvil, una IA lo lee y lo clasifica, y tu familia consulta el resultado desde un panel web. Todo
> vive en tu propio ordenador — el "agente" — nunca en un servidor de terceros.

**Bloques de funcionalidad** (grid de tarjetas o lista, agrupadas):

**Captura y clasificación**
- **Bot de Telegram**: envías la foto de un ticket al bot y en segundos aparece extraído —
  comercio, fecha, líneas, importes.
- **Extracción por IA**: un modelo de visión lee el ticket y clasifica cada línea — tú eliges qué
  proveedor de IA usa (ver sección 3, "Modelos de IA soportados").
- **Revisión y edición**: cada ticket pasa por una pantalla de revisión antes de darse por bueno —
  corriges lo que la IA no acertó.
- **Catálogo de artículos**: los productos se agrupan en un catálogo genérico (con IVA, categoría)
  para que los informes tengan sentido más allá del texto literal de cada línea de ticket.

**Cuentas y bancos**
- **Reparto de gastos**: cada ticket se puede dividir entre los miembros de la familia (splits), y
  llevar la cuenta de quién ha pagado y quién debe.
- **Importación de extractos bancarios**: subes un CSV de tu banco y el agente detecta duplicados
  y genera los gastos/ingresos correspondientes al confirmarlo — ver sección 4 para el detalle
  exacto del formato y del flujo.
- **Gastos periódicos**: recibos recurrentes (alquiler, suministros, suscripciones) se generan
  solos en su fecha.

**Gestión familiar**
- **Miembros**: cada persona de la familia tiene su propio usuario, con permisos.
- **Dashboard e informes**: gráficas de gasto por categoría/periodo/miembro, y exportación a CSV.
- **Ajustes**: proveedores de IA, catálogo, configuración general — todo editable desde el propio
  panel, sin tocar ficheros.

**Copias de seguridad**
- Copia de seguridad diaria automática con retención configurable. También puedes restaurar
  enviándole al bot de Telegram un fichero de copia por chat (ver sección 12).

---

## 3. Modelos de IA soportados

> El agente separa dos servicios de IA independientes, cada uno configurable por su cuenta desde
> Ajustes: **Visión** (lee la foto del ticket) y **Texto** (interpreta datos en formato texto). Los
> dos hablan el protocolo estándar de OpenAI (`POST /chat/completions`) — por eso cualquier
> proveedor compatible con ese protocolo funciona, no solo los de la lista.

### Visión (lectura de tickets)

| Proveedor | Modelo por defecto | Coste |
|---|---|---|
| **Groq** (recomendado, es el que viene activo de fábrica) | Llama 4 Scout (`meta-llama/llama-4-scout-17b-16e-instruct`) | Gratis en capa de uso razonable, de pago si se supera |
| **GLM-4V** (ZhipuAI) | `glm-4v` | Según tarifa del proveedor |
| **Cualquier otro compatible con OpenAI** — OpenAI (`gpt-4o`), Azure OpenAI, OpenRouter, Together, Fireworks, un Ollama local con visión, etc. | El que tú indiques | Según proveedor |

### Texto (interpretación de extractos y similares)

| Proveedor | Modelo por defecto |
|---|---|
| **Groq** (activo de fábrica) | Llama 3.3 70B (`llama-3.3-70b-versatile`) |
| **Cualquier otro compatible con OpenAI** | El que tú indiques |

### Cómo se elige el modelo

No hace falta tocar ningún fichero de configuración ni recompilar nada. Desde **Ajustes** en el
panel:
1. Eliges el proveedor (o escribes uno "custom").
2. Pegas tu API key.
3. Opcionalmente sobreescribes el modelo o la URL del endpoint — si los dejas en blanco, se usan
   los valores por defecto de la tabla de arriba.
4. Botón **Probar conexión** antes de guardar, para confirmar que la clave y el modelo funcionan.

Sin API key configurada, ese servicio queda simplemente desactivado — el resto de la aplicación
sigue funcionando con normalidad (solo falla si intentas procesar un ticket/extracto sin IA
configurada).

### Groq — por qué es el que viene por defecto

Groq es el proveedor recomendado para empezar: tiene una capa gratuita generosa, es muy rápido, y
sus modelos (Llama 4 Scout para visión, Llama 3.3 70B para texto) dan buenos resultados con
tickets en español. Para usarlo:
1. Crea una cuenta en [console.groq.com](https://console.groq.com).
2. Genera una API key.
3. Pégala en Ajustes, en el proveedor "Groq" (visión y/o texto).

No hace falta tarjeta de crédito para la capa gratuita en el momento de escribir esto — revisa las
condiciones actuales de Groq, que pueden cambiar.

### Modelos vía CLI (Claude Code, Codex…) — estado real, no aspiracional

Existe un tercer tipo de proveedor pensado para quien ya tiene una suscripción a una CLI de IA
(coste marginal cero, sin API key propia): el catálogo incluye una entrada **"Claude Code CLI"**
que ejecuta el comando `claude` ya instalado y autenticado en tu máquina.

**Estado a día de hoy, sin adornarlo**:
- El botón "Probar conexión" para "Claude Code CLI" **sí funciona** — comprueba que el comando
  `claude` está instalado y en el `PATH`.
- El **uso real** de esa CLI para leer un ticket o interpretar un extracto **todavía no está
  conectado** en el agente que descargas de esta página — hoy, el procesamiento real de tickets
  solo funciona con los proveedores HTTP de la tabla de arriba (Groq, GLM-4V, o un compatible con
  OpenAI). Es una capacidad portada a medias, pendiente de terminar.
- **Codex no existe todavía como proveedor** — ni en el catálogo, ni en ningún punto del código;
  solo se ha mencionado como idea futura. No lo ofrezcas como opción disponible hasta que exista.

*(Nota para Claude Design: esta sección debe quedar claramente diferenciada visualmente como
"función parcial/en desarrollo" — no presentarla al mismo nivel que Groq/GLM-4V, que sí procesan
tickets reales hoy.)*

---

## 4. Importación de extractos bancarios — cómo funciona

> Sirve para no tener que dar de alta a mano cada movimiento del banco: subes el extracto una vez
> y el agente convierte cada línea en un gasto o ingreso, ya repartido entre los miembros de la
> cuenta.

**Flujo, paso a paso**:

1. **Da de alta un banco y una cuenta bancaria** (una vez), indicando qué miembros de la familia
   la comparten.
2. **Sube el extracto** de esa cuenta — un fichero **CSV** con esta forma exacta:
   ```
   fecha,descripcion,importe[,saldo]
   ```
   - Primera fila = cabecera (se descarta, puedes poner los nombres que quieras).
   - Una fila por movimiento: fecha, descripción (puede ir vacía), importe (negativo = gasto,
     positivo = ingreso), y opcionalmente el saldo tras ese movimiento.
   - Cualquier fila con menos de 3 columnas o con un importe no numérico se rechaza con un mensaje
     claro — el lote entero se marca como fallido en vez de importar datos a medias.
3. **Revisión**: el agente te muestra todos los movimientos del lote, marcando automáticamente
   como **duplicado** cualquiera que coincida (misma fecha + descripción + importe) con uno ya
   importado antes en otra subida — para no contar dos veces el mismo movimiento si subes el mismo
   extracto sin querer, o un mes con solape de fechas.
4. **Confirmar**: eliges qué movimientos aceptar y cuáles rechazar. Al confirmar:
   - Cada movimiento **negativo** genera un ticket de tipo **Gasto**, repartido a partes iguales
     entre los miembros de la cuenta.
   - Cada movimiento **positivo** (ingreso) se reparte al 100% a quien subió el extracto (si sigue
     siendo miembro de la cuenta), o si no, a partes iguales entre los miembros actuales.
5. Los tickets generados aparecen igual que cualquier otro ticket — en el dashboard, en informes,
   editable después si hace falta.

**Lo que aún NO hace** (para no prometerlo): no hay detección automática por IA del formato de
extracto de tu banco concreto (eso identificaría solo columnas de un PDF/formato propietario) —
hoy el formato de entrada es siempre el CSV de 3-4 columnas de arriba. Si tu banco exporta en otro
formato, tienes que convertirlo a ese CSV antes de subirlo.

---

## 5. Cómo funciona (arquitectura, explicada sin jerga)

> Hay dos piezas:
>
> 1. **El agente** — un único programa que instalas en tu ordenador (Windows, Linux o macOS). Aquí
>    vive todo: tu base de datos, tus tickets, tus fotos, tus copias de seguridad. No necesita
>    instalar nada más (ni una base de datos aparte, ni Docker) — es un solo fichero.
> 2. **El portal** (esta misma página web) — solo hace de "puente": tu navegador y tu agente
>    hablan directamente entre sí, cifrado de extremo a extremo, a través del portal. El portal
>    nunca ve tus datos en claro, ni los guarda.
>
> El agente se conecta al portal por su cuenta, en cuanto arranca (conexión saliente) — no hace
> falta abrir puertos en tu router ni configurar nada en tu red.

*(Nota para Claude Design: esto puede ir con un diagrama simple de dos cajas — "Tu ordenador
(agente + datos)" ↔ "Portal (relay cifrado)" ↔ "Tu navegador, desde donde quieras".)*

---

## 6. Descargar el agente

Se mantiene tal cual está hoy: tarjeta con la versión publicada y un botón de descarga por
plataforma disponible (Windows / Linux / macOS Apple Silicon — macOS Intel no se publica
actualmente).

---

## 7. Instalación

**Intro**: Puedes ejecutar el agente directamente (para probarlo) o instalarlo como servicio del
sistema (para que arranque solo y se recupere ante un fallo, recomendado para uso normal).

### Windows
```powershell
# Como Administrador, con NSSM instalado (https://nssm.cc/) y en el PATH
.\install-service.ps1 -ControlPlaneUrl "wss://<tu-portal>/agent-connect"

# Para desinstalar:
.\uninstall-service.ps1
```
Datos en `%ProgramData%\GastosFamiliaresAgent`; logs en `...\logs\stdout.log` / `stderr.log`
(rotan a 10 MB).

### Linux (systemd)
```bash
sudo ./install-systemd.sh --control-plane wss://<tu-portal>/agent-connect
sudo ./uninstall-systemd.sh   # para desinstalar
```
Corre con un usuario de servicio dedicado sin privilegios (`gastos-agent`), aislado del resto del
sistema. Datos en `/var/lib/gastos-agent`. Logs: `journalctl -u gastos-agent -f`.

### macOS (launchd)
```bash
sudo ./install-launchd.sh --control-plane wss://<tu-portal>/agent-connect
sudo ./uninstall-launchd.sh   # para desinstalar
```
Se instala como demonio del sistema (arranca sin sesión de usuario iniciada). Datos en
`/usr/local/var/gastos-agent`.

### Ejecutar sin instalar como servicio (pruebas rápidas)
```
gastos-agent --control-plane wss://<tu-portal>/agent-connect
```
Válido para probarlo, pero se detiene si cierras la terminal o reinicias el ordenador — para uso
diario, instala el servicio.

---

## 8. Dónde están tus datos

> Todo — tu base de datos, tu identidad, tus copias de seguridad — vive en una única carpeta en tu
> ordenador, la carpeta de datos del agente. Nunca sale de ahí salvo que tú actives la copia de
> seguridad a Telegram (sección 8).

| Plataforma | Carpeta por defecto |
|---|---|
| Windows (servicio) | `%ProgramData%\GastosFamiliaresAgent` |
| Windows (ejecución manual) | `.\data` (junto al ejecutable, salvo que indiques otra con `--data-dir`) |
| Linux | `/var/lib/gastos-agent` |
| macOS | `/usr/local/var/gastos-agent` |

**Qué hay dentro**:
- `gastos-agent.sqlite` — toda tu base de datos (tickets, cuentas, miembros, ajustes…).
- `identity.key` — la identidad criptográfica del agente (no la copies ni la compartas: es lo que
  te identifica ante el portal).
- `session.key` — secreto local de sesión.
- `logs/` — registro de actividad, útil para diagnosticar problemas.

**Copia de seguridad de verdad**: si cambias de ordenador, basta con copiar esta carpeta entera al
nuevo equipo antes del primer arranque del agente ahí.

---

## 9. Configuración inicial

1. Descarga y ejecuta el agente para tu plataforma (sección 5).
2. La primera vez te pedirá la dirección de este portal — usa esta misma URL cambiando `https://`
   por `wss://` y añadiendo `/agent-connect`. Por ejemplo, si accedes aquí en
   `https://gastos.example.com`, la dirección es `wss://gastos.example.com/agent-connect`.
3. Al arrancar por primera vez, el agente crea un usuario **admin** con la contraseña por defecto
   `admin123` — **cámbiala nada más entrar**, desde Ajustes → Miembros.
4. El agente muestra un **código de instancia** (por ejemplo `ABCD-1234`) en su log/consola — es
   tu identificador único ante el portal. Entra en `https://<este-portal>/<tu-código>/login` para
   acceder a tus datos.
5. Guarda ese código: lo necesitas cada vez que quieras entrar desde un navegador nuevo.

---

## 10. Parámetros del agente (línea de comandos)

| Parámetro | Obligatorio | Por defecto | Qué hace |
|---|---|---|---|
| `--control-plane` | Sí | — | URL del portal al que se conecta el agente (`wss://.../agent-connect`). |
| `--data-dir` | No | `./data` | Carpeta donde el agente guarda su base de datos, identidad y logs. Cambiarla es lo que te permite tener varias instancias independientes (sección 9). |
| `--initial-admin-password` | No | `admin123` | Contraseña del usuario admin creado en el primer arranque — solo tiene efecto si la carpeta de datos está vacía. Cámbiala después desde Ajustes en cualquier caso. |

Con la instalación como servicio (NSSM/systemd/launchd), estos mismos parámetros se fijan una vez
al instalar — para cambiarlos, reinstala el servicio con los nuevos valores.

---

## 11. Varias instancias en la misma máquina

> Puedes correr más de un agente en el mismo ordenador — por ejemplo, uno para tu propia familia y
> otro para gestionar la contabilidad de otra. Cada instancia es completamente independiente: su
> propia base de datos, su propio código de instancia, su propio login.

**Cómo**: arranca cada agente con una carpeta de datos distinta:
```
gastos-agent --control-plane wss://<portal>/agent-connect --data-dir ./data-familia1
gastos-agent --control-plane wss://<portal>/agent-connect --data-dir ./data-familia2
```
No hay conflicto de puertos: el agente no abre ningún puerto local, solo se conecta hacia fuera —
puedes tener tantas instancias como carpetas de datos distintas les des.

**Límite conocido actual**: el script de instalación como servicio de Windows
(`install-service.ps1`) instala siempre bajo el mismo nombre de servicio
(`GastosFamiliaresAgent`) — instalar una segunda instancia como servicio en Windows sobrescribiría
la primera. Mientras eso no tenga su propio parámetro `-ServiceName`, la forma de tener dos
instancias como servicio en Windows es registrar tú mismo un segundo servicio NSSM con otro
nombre, apuntando al mismo `.exe` con su propio `--data-dir`. En Linux/macOS no hay esta
limitación (basta con duplicar la unidad de systemd/el plist con otro nombre y otro `--data-dir`).

*(Nota: esto es honesto sobre una limitación real del proyecto — no lo suavices en el copy final.
Se puede abrir esa mejora del script como tarea aparte si se quiere resolver.)*

---

## 12. Copias de seguridad y seguridad de los datos

- **Copia de seguridad automática diaria**, guardada localmente en tu carpeta de datos (con
  retención configurable — las copias más antiguas que el número de días fijado se borran solas).
- **Restaurar desde Telegram**: puedes enviarle al bot un fichero `backup_*.zip` por chat y el
  agente lo guarda en su carpeta de copias, listo para restaurar.
- **Subida automática de la copia diaria a un canal de Telegram — todavía NO implementada**: existe
  un ajuste para indicar el canal (`Backup:TelegramChannelId`), pero hoy no tiene ningún efecto —
  el agente no envía la copia a ningún sitio, solo la guarda en local. No lo ofrezcas como
  funcionalidad disponible hasta que se implemente.
- **Cifrado de extremo a extremo**: la comunicación entre tu navegador y tu agente (a través del
  portal) viaja cifrada de forma que ni el propio portal puede leer el contenido — solo transporta
  bytes cifrados.
- **Autenticación del agente**: cada agente se identifica ante el portal con su propia clave
  criptográfica (no con una contraseña) — nadie puede hacerse pasar por tu agente sin esa clave
  (el fichero `identity.key`).

---

## 13. Preguntas frecuentes

**¿Puedo acceder desde el móvil?**
Sí — el portal es una web normal, sin nada que instalar en el móvil. Solo necesitas tu código de
instancia.

**He perdido mi código de instancia, ¿cómo lo recupero?**
Está en el log del agente al arrancar (`stdout.log` en la carpeta de logs). También puedes verlo
en la consola si lo ejecutas manualmente.

**¿Cómo actualizo el agente a una versión nueva?**
Descarga el nuevo binario de esta misma página y sustituye el anterior (mismo `--data-dir`, tus
datos no se tocan). Si lo tienes como servicio, reinstala el servicio con el binario nuevo.

**¿Qué pasa si apago mi ordenador?**
El agente deja de estar disponible mientras el ordenador esté apagado — es una aplicación local,
no un servicio en la nube. El portal seguirá ahí; en cuanto vuelvas a encender el ordenador y el
agente arranque, tu acceso se restablece solo.

**¿Mis datos pasan por el portal?**
No en claro. El portal solo retransmite bytes ya cifrados entre tu navegador y tu agente — no
puede leerlos ni los almacena.

**¿Puedo usar Claude Code o Codex como modelo de IA?**
Claude Code CLI aparece como opción y su conexión se puede probar, pero el procesamiento real de
tickets con esa vía todavía no está terminado (ver sección 3) — hoy en día usa Groq, GLM-4V, o
cualquier otro proveedor compatible con OpenAI. Codex no está disponible todavía.

**¿Puedo importar el extracto en PDF directamente?**
No por ahora — tiene que ser un CSV con el formato de la sección 4. Conviértelo antes de subirlo.

---

## 14. Qué no está implementado todavía (sección de transparencia)

> Este proyecto está en migración activa de un sistema `.NET` a un agente en Rust — no todo se ha
> portado aún. Aquí lo que falta, sin adornarlo, para que nadie se lleve una sorpresa:

- **Procesado real de tickets/extractos vía CLI de IA** (Claude Code) — el proveedor aparece en la
  lista y su conexión se puede probar, pero el análisis real de un ticket con él **no está
  conectado todavía**; usa Groq/GLM-4V/OpenAI-compatible mientras tanto (sección 3). Codex no
  existe como proveedor en ningún punto del código.
- **Subida automática de la copia de seguridad diaria a Telegram** — el ajuste existe, pero no
  hace nada todavía. Recibir un backup por Telegram para restaurar sí funciona (sección 12).
- **Detección automática por IA del formato de extracto bancario de cada banco** — la importación
  usa siempre el mismo CSV fijo de 3-4 columnas (sección 4); no hay "aprendizaje" de formatos
  propietarios todavía.
- **Varias instancias como servicio de Windows** — limitación de script conocida, ver sección 11.
- **Conciliación bancaria explícita con score de confianza** (vincular un movimiento a un gasto
  periódico ya existente, o con distintos niveles de coincidencia) — esto ni siquiera llegó a
  construirse en la aplicación original; hoy la única conciliación es la directa 1:1 de la
  sección 4.

*(Nota para Claude Design: esta sección puede ir como un bloque discreto tipo "roadmap/estado
actual", no tiene que ser protagonista — pero debe estar, para que la página no prometa de más.)*

---

## 15. Footer

- Enlace al repositorio (si es público) o nota de contacto/soporte.
- Versión del portal / del agente (ya disponible vía `version.json`).

---

## Siguiente paso

Este contenido se pasa a Claude Design (skill `design`) para maquetarlo. El resultado de esa
maqueta se trae de vuelta para integrarlo en `frontend/src/pages/LandingPage.tsx` — la
constitución del proyecto prohíbe introducir Tailwind u otro framework CSS, hay que mantener el
CSS propio del proyecto y la convención de dark mode vía `data-theme`.
